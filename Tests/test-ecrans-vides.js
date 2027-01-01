'use strict';
// Une page vide dit pourquoi elle l’est et propose le bon geste.
// Relevé absent, relevé à zéro, filtres trop stricts et groupe fermé restent distincts.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const goToPage=require('./navigation');
const {chromium}=require('playwright');
function bridge(){
 const handlers=[],server='https://wapt.example.invalid',windowsUser='demo';
 let revision=0;
 window.requests=[];window.faults=[];
 window.addEventListener('error',e=>window.faults.push(e.message));
 window.fleet=Array.from({length:6},(_,i)=>({name:'POSTE-'+(i+1),fqdn:'poste-'+(i+1)+'.wxdemo.invalid',
  uuid:'00000000-0000-4000-8000-00000000000'+(i+1),site:i%2?'Sud':'Nord',reachable:'OK',status:'OK',version:'2.6.1',os:'Windows 11'}));
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')handlers.push(fn)},
  postMessage(v){
   const {action,op}=v;window.requests.push(op||action);
   const reply=(data={},error='')=>setTimeout(()=>handlers.forEach(fn=>fn({data:{action,data,ok:!error,error}})),5);
   if(action==='Init')return reply({api:true,page:'Postes',accounts:[],active:'',style:{theme:'light'},connection:{server,windowsUser}});
   if(action==='SaveStyle')return reply();
   if(action==='Api'&&op==='probe')return reply({server,windowsUser});
   if(action==='Api'&&(op==='connect'||op==='hosts'))
    return reply({server,user:windowsUser,stamp:'31/12/2026 08:00',revision:++revision,hosts:structuredClone(window.fleet)});
   if(action==='ApiLogout')return reply();
   if(action==='SupervisionDemo')return reply({hosts:structuredClone(window.fleet)});
   window.faults.push('Demande inattendue '+(op||action));reply({},'Demande inattendue.')
  }
 }
}
(async()=>{
 const html=fs.readFileSync(path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 const faults=[];
 try{
  const page=await browser.newPage({viewport:{width:1366,height:860},locale:'fr-FR'});
  page.setDefaultTimeout(15000);page.on('pageerror',e=>faults.push(e.message));
  page.on('request',r=>faults.push('Appel réseau '+r.url()));await page.route('**/*',r=>r.abort());
  await page.setContent(html.replace('<script>',()=>'<script>('+bridge.toString()+')()</script><script>'));
  const ready=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  const at=id=>page.locator({Postes:'#machines',Parc:'#dashboard',Supervision:'#Supervision'}[id]);
  const cards=id=>at(id).locator('.wx-vide:visible');
  const title=id=>cards(id).locator('h2').innerText(),body=id=>cards(id).locator('p').innerText();
  const labels=id=>cards(id).locator('.actions button:visible').allInnerTexts();
  const press=(id,name)=>cards(id).getByRole('button',{name,exact:true}).click();
  const status=()=>page.innerText('#status'),kind=()=>page.getAttribute('#footer','data-kind');
  const names=()=>page.locator('#machineTable tbody tr').evaluateAll(rows=>rows.map(r=>r.textContent.match(/POSTE-\d+/)?.[0]).sort());
  const requests=()=>page.evaluate(()=>window.requests);
  const features=disabled=>page.evaluate(disabled=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled}})),disabled);
  const shot=async name=>{if(process.env.WX_SCREENS)await page.screenshot({animations:'disabled',path:path.join(process.env.WX_SCREENS,name+'.png')})};
  const absent='Aucun relevé chargé pour l’instant',demo='Essayer la démonstration';
  await page.waitForFunction(()=>window.requests.includes('Init'));await ready();

  // Rien n’est chargé : la même carte sur les trois pages, jamais « 0 poste ».
  for(const id of ['Postes','Parc','Supervision']){
   await goToPage(page,id);await ready();
   assert.equal(await cards(id).count(),1,id);
   assert.equal(await title(id),absent,id);
   assert.deepEqual(await labels(id),['Charger le parc',...(id==='Supervision'?['Préparer la réunion']:[]),demo],id);
   assert.equal(await at(id).getByRole('button',{name:'Charger le parc'}).count(),1,id+' ne propose qu’un chargement');
   assert.doesNotMatch(await at(id).innerText(),/(?:^|\D)0\s/,id+' n’affiche aucun zéro');
   await shot('Vide-'+id)
  }
  assert.equal(await page.locator('#machines .wx-vide #machineRefresh').count(),1);
  assert.equal(await page.locator('#dashboard .wx-vide #dash-refresh').count(),1);

  // Lots : un compte inconnu s’affiche « – ». Un zéro ferait croire à un parc vide.
  await goToPage(page,'Lots');
  const counters=()=>page.locator('#machineSummary strong').allInnerTexts();
  assert.deepEqual(await counters(),['–','–','–','–','–']);

  // Une page coupée emporte ses raccourcis, pas le chargement.
  await features(['Supervision']);
  for(const id of ['Postes','Parc']){
   await goToPage(page,id);
   assert.deepEqual(await labels(id),['Charger le parc'],id);
   assert.doesNotMatch(await cards(id).innerText(),/démonstration/,id)
  }
  await features([]);

  // La démonstration s’ouvre dans Supervision et ne vaut pas un relevé.
  await goToPage(page,'Postes');await press('Postes',demo);await ready();
  await page.waitForSelector('#sv-board');
  assert.equal(await page.evaluate(()=>page),'Supervision');
  assert.equal((await requests()).filter(x=>x==='SupervisionDemo').length,1);
  for(const id of ['Postes','Parc']){await goToPage(page,id);assert.equal(await title(id),absent,id)}

  // Chargement depuis la carte. Le même bouton rejoint le bandeau.
  await goToPage(page,'Postes');await press('Postes','Charger le parc');await ready();
  if(await page.isVisible('#apiDialog'))await page.click('#apiSubmit');
  await page.waitForSelector('#machineTable tbody tr');await ready();
  assert.equal(await cards('Postes').count(),0);
  assert.equal(await page.innerText('.pc-source #machineRefresh'),'Actualiser');
  assert.equal((await names()).length,6);
  await goToPage(page,'Parc');assert.equal(await cards('Parc').count(),0);
  assert.equal(await page.innerText('.db-banner #dash-refresh'),'Actualiser');

  // Filtres trop stricts. Les postes existent, la carte le dit.
  const refresh=async()=>{await page.click('#machineRefresh');await ready()};
  await goToPage(page,'Postes');await page.fill('#machineQuery','introuvable');
  await page.waitForFunction(()=>!document.querySelector('#machineTable tbody tr'));
  assert.equal(await title('Postes'),'Aucun poste ne correspond aux filtres');
  assert.equal(await body('Postes'),'6 postes sont masqués par la recherche ou les filtres.');
  assert.deepEqual(await labels('Postes'),['Effacer les filtres']);await shot('Vide-filtres');
  // La carte reste en place pendant la frappe. Un bouton atteint au clavier garde son focus.
  await cards('Postes').getByRole('button').focus();
  await page.evaluate(()=>{const q=document.querySelector('#machineQuery');q.value='toujours introuvable';q.dispatchEvent(new Event('input'))});
  assert.equal(await page.evaluate(()=>document.activeElement.textContent),'Effacer les filtres');
  await page.keyboard.press('Enter');
  assert.equal(await page.evaluate(()=>document.activeElement.id),'machineQuery');
  assert.equal(await page.inputValue('#machineQuery'),'');assert.equal((await names()).length,6);
  // Recherche mal écrite : la carte reprend l’explication du champ.
  await page.fill('#machineQuery','site:');
  assert.equal(await title('Postes'),'Recherche à corriger');
  assert.equal(await body('Postes'),'Ajoutez une valeur après le nom du champ.');
  await page.fill('#machineQuery','');assert.equal(await cards('Postes').count(),0);
  await goToPage(page,'Parc');await page.fill('#dashboard input[type=search]','introuvable');
  await page.waitForFunction(()=>document.querySelector('#dashboard .db-empty .wx-vide'));
  assert.equal(await title('Parc'),'Aucun poste ne correspond aux critères');
  assert.deepEqual(await labels('Parc'),['Effacer les filtres']);
  assert.equal(await at('Parc').getByRole('button',{name:'Effacer les filtres'}).count(),1,'Un seul bouton par geste');
  await press('Parc','Effacer les filtres');assert.equal(await cards('Parc').count(),0);
  assert.equal(await page.evaluate(()=>document.activeElement.type),'search','Le focus revient à la recherche');
  assert.equal(await page.inputValue('#dashboard input[type=search]'),'');
  // Un groupe de widgets se ferme au relevé suivant. Sa carte ne parle pas de filtres trop stricts.
  await page.evaluate(()=>window.wxDashboard.setGroups([{title:'Deux postes',hosts:window.wxSource.current().hosts.slice(0,2)}]));
  assert.equal(await page.evaluate(()=>window.wxDashboard.scope().rows.length),2);
  await page.click('#dash-refresh');await ready();
  assert.equal(await title('Parc'),'Groupe fermé après l’actualisation');
  assert.deepEqual(await labels('Parc'),['Revenir au parc complet']);await press('Parc','Revenir au parc complet');
  assert.equal(await cards('Parc').count(),0);assert.equal(await page.evaluate(()=>window.wxDashboard.scope().rows.length),6);

  // Groupe de quatre postes. Au relevé suivant, l’un a quitté le parc, l’UUID d’un
  // autre est partagé et un nouveau poste reprend un nom du groupe.
  await goToPage(page,'Postes');
  const open=(...ids)=>page.evaluate(ids=>window.wxPostes.focus(window.wxSource.current().hosts.filter(h=>ids.includes(h.name)),'Groupe de recette'),ids);
  assert.equal(await open('POSTE-1','POSTE-2','POSTE-3','POSTE-4'),true);
  assert.deepEqual(await names(),['POSTE-1','POSTE-2','POSTE-3','POSTE-4']);
  await page.evaluate(()=>{
   window.initial=structuredClone(window.fleet);
   window.fleet=window.fleet.filter(h=>h.name!=='POSTE-3');
   window.fleet.find(h=>h.name==='POSTE-1').status='ERROR';
   window.fleet.find(h=>h.name==='POSTE-6').uuid=window.fleet.find(h=>h.name==='POSTE-4').uuid;
   window.fleet.push({...window.fleet[0],name:'POSTE-3',fqdn:'poste-3.autre.invalid',uuid:'00000000-0000-4000-8000-000000000099'})
  });
  await refresh();
  assert.equal(await title('Postes'),'Groupe fermé après l’actualisation');
  assert.deepEqual(await labels('Postes'),['Rouvrir le groupe','Revenir au parc complet']);
  assert.deepEqual(await names(),[],'Le groupe reste fermé tant que personne ne le rouvre');
  assert.equal(await page.innerText('#machineScopeName'),'Groupe de recette · fermé après l’actualisation');await shot('Vide-groupe');
  // Un second relevé ne fait pas oublier le groupe.
  await refresh();assert.equal(await title('Postes'),'Groupe fermé après l’actualisation');
  await press('Postes','Rouvrir le groupe');
  assert.deepEqual(await names(),['POSTE-1','POSTE-2'],'Ni homonyme, ni UUID partagé');
  assert.match(await status(),/2 sur 4 retrouvés/);assert.equal(await kind(),'warn');
  assert.equal(await page.innerText('#machineScopeName'),'Groupe de recette · groupe rouvert');
  assert.equal(await page.locator('#machineTable tbody input:checked').count(),0,'Aucune case recochée');
  assert.equal(await page.evaluate(()=>window.wxGetSelection().length),0);
  assert.match(await page.locator('#machineTable tbody tr').first().innerText(),/Erreur/,'Valeurs du relevé actuel');
  // Le groupe rouvert se rouvre encore, sans empiler son intitulé.
  await refresh();await press('Postes','Rouvrir le groupe');
  assert.equal(await page.innerText('#machineScopeName'),'Groupe de recette · groupe rouvert');
  assert.match(await status(),/2 sur 2 retrouvés/);assert.equal(await kind(),'ok');
  await refresh();await press('Postes','Revenir au parc complet');
  assert.equal((await names()).length,6);assert.equal(await cards('Postes').count(),0);
  // Aucun poste retrouvé : la page le dit et ne montre pas le parc à la place.
  assert.equal(await open('POSTE-2'),true);
  await page.evaluate(()=>window.fleet=window.fleet.filter(h=>h.name!=='POSTE-2'));
  await refresh();await press('Postes','Rouvrir le groupe');
  assert.match(await status(),/Aucun poste de ce groupe retrouvé/);
  assert.deepEqual(await names(),[]);assert.equal(await title('Postes'),'Groupe fermé après l’actualisation');
  // Un groupe composé seulement de fiches sans UUID sûr ne se rouvre pas.
  await press('Postes','Revenir au parc complet');
  assert.equal(await open('POSTE-4','POSTE-6'),true);await refresh();
  assert.deepEqual(await labels('Postes'),['Revenir au parc complet']);

  // Le défaut d’UUID disparaît : la liste vide est une bonne nouvelle.
  await press('Postes','Revenir au parc complet');
  assert.equal(await page.evaluate(()=>window.wxPostes.focusUuid(window.wxSource.current(),'shared')),true);
  assert.deepEqual(await names(),['POSTE-4','POSTE-6']);
  await page.evaluate(()=>window.fleet=structuredClone(window.initial));await refresh();
  assert.equal(await title('Postes'),'Aucune fiche concernée');
  assert.deepEqual(await labels('Postes'),['Revenir au parc complet']);await press('Postes','Revenir au parc complet');

  // Relevé reçu avec zéro poste : distinct d’un relevé absent, sans conclure sur les droits.
  await page.evaluate(()=>window.fleet=[]);await refresh();
  for(const id of ['Postes','Parc']){
   await goToPage(page,id);
   assert.equal(await title(id),'Relevé chargé, aucun poste visible',id);
   assert.deepEqual(await labels(id),['Vérifier le compte','Actualiser'],id);
   assert.doesNotMatch(await cards(id).innerText(),/droit|autoris|interdit|refus/i,id)
  }
  await shot('Vide-zero');
  await goToPage(page,'Lots');assert.deepEqual((await counters()).slice(0,4),['0','0','0','0'],'Un parc vide a répondu');
  await goToPage(page,'Supervision');assert.equal(await cards('Supervision').count(),0,'Un relevé à zéro reste un relevé');
  await goToPage(page,'Postes');await press('Postes','Vérifier le compte');
  assert.ok(await page.isVisible('#apiDialog'));
  // La déconnexion efface le relevé et la mémoire du groupe.
  await page.click('#apiLogout');await ready();
  if(await page.isVisible('#apiDialog'))await page.keyboard.press('Escape');
  for(const id of ['Postes','Parc','Supervision']){
   await goToPage(page,id);await ready();assert.equal(await title(id),absent,id);
   assert.deepEqual(await labels(id),['Charger le parc',...(id==='Supervision'?['Préparer la réunion']:[]),demo],id+' retrouve son bouton')
  }
  assert.deepEqual(await page.evaluate(()=>window.faults),[]);assert.deepEqual(faults,[]);
  console.log('Écrans vides · relevé absent, relevé à zéro, filtres, groupe fermé et UUID.')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
