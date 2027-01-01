'use strict';
// Un bouton grisé dit ce qui lui manque : au survol, au clavier et dans la barre du bas.
// Il reste inactif. Le parc, les comptes et les réponses natives sont fictifs.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const goToPage=require('./navigation');
const {chromium}=require('playwright');
function bridge(){
 const handlers=[],server='https://wapt.example.invalid',windowsUser='demo';
 let revision=0;
 window.requests=[];window.faults=[];window.client={available:false,reason:'Version du client WAPT non prise en charge.'};
 window.addEventListener('error',e=>window.faults.push(e.message));
 window.fleet=Array.from({length:6},(_,i)=>({name:'POSTE-'+(i+1),fqdn:'poste-'+(i+1)+'.wxdemo.invalid',
  uuid:'00000000-0000-4000-8000-00000000000'+(i+1),site:i%2?'Sud':'Nord',reachable:i<3?'OK':'',status:'OK',version:'2.6.1',os:'Windows 11'}));
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')handlers.push(fn)},
  postMessage(v){
   const {action,op}=v;window.requests.push(op||action);
   const reply=(data={},error='',as=action)=>setTimeout(()=>handlers.forEach(fn=>fn({data:{action:as,data,ok:!error,error}})),5);
   if(action==='Init')return reply({api:true,page:'Ping',local:'PILOTE',accounts:[],active:'',style:{theme:'light'},connection:{server,windowsUser}});
   if(['SaveStyle','ApiLogout','Copy'].includes(action))return reply();
   if(action==='SupervisionDemo')return reply({hosts:structuredClone(window.fleet)});
   if(action==='Api'&&op==='probe')return reply({server,windowsUser});
   if(action==='Api'&&(op==='connect'||op==='hosts'))
    return reply({server,user:windowsUser,stamp:'31/12/2026 08:00',revision:++revision,hosts:structuredClone(window.fleet),eligibility:window.eligibility});
   if(action==='Api'&&op==='inventory')return reply({uuid:v.arg,tree:{wapt:{wapt_version:'2.6.1'}},inventory:'2026-12-30T08:00:00',contact:'2026-12-31T07:30:00'});
   if(action==='Admin'&&op==='Capabilities')return reply(window.client);
   // Ces deux réponses attendent finish().
   if(['Ping','Convert'].includes(action)){window.finish=()=>reply({seq:v.seq},'Mesure arrêtée.');return reply({canStop:true},'','Progress')}
   if(action==='Stop')return reply({message:'Arrêt demandé.'});
   if(action==='Admin'&&op==='ImagingList')
    return reply({configs:window.configs||[],total:6,waiting:0,targets:v.uuids.map(uuid=>({uuid,name:'POSTE',state:window.state||'new',config:'Socle'}))});
   if(action==='Restart')return reply({operation:'Restart',token:'jeton',question:'Redémarrer le poste ?'},'','Confirmation');
   if(action==='Decision')return reply({},'Opération annulée.','Restart');
   // Les vues composées par Rust ne servent pas ici.
   if(['Studio','Console'].includes(action))return reply({},'Vue absente du banc.');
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
  const shot=async name=>{if(process.env.WX_SCREENS)await page.screenshot({animations:'disabled',path:path.join(process.env.WX_SCREENS,name+'.png')})};
  const reason=q=>page.evaluate(q=>{const b=document.querySelector(q);return b.disabled?window.wxMessages.reason(b):'actif'},q);
  const hint=async()=>await page.isVisible('#statusHint')?page.innerText('#statusHint'):'';
  // Playwright refuse de survoler un contrôle inactif. La souris y va quand même.
  const over=async q=>{
   await page.locator(q).scrollIntoViewIfNeeded();
   const r=await page.locator(q).boundingBox();await page.mouse.move(r.x+r.width/2,r.y+r.height/2)
  };
  const away=()=>page.mouse.move(2,2);
  const focused=()=>page.evaluate(()=>{const n=document.activeElement;return n.classList.contains('wx-why')?'repère '+n.getAttribute('aria-label'):n.id||n.textContent.trim()});
  const mark=()=>page.locator('.wx-why');
  const features=disabled=>page.evaluate(disabled=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled}})),disabled);
  const target=value=>page.evaluate(value=>{const t=document.querySelector('#target');t.value=value;t.dispatchEvent(new Event('input',{bubbles:true}))},value);
  const requests=()=>page.evaluate(()=>window.requests);
  await page.waitForFunction(()=>window.requests.includes('Init'));await ready();
  const HOST='Indiquez d’abord un poste en haut de la fenêtre.',PARC='Chargez d’abord le parc.',LOT='Cochez d’abord des postes dans la liste.';
  const AWAY='Des postes cochés sont hors du filtre. Affichez d’abord toute la sélection.',REMOTE='Cette commande est réservée à un poste distant.';

  // Survol : l’infobulle et la barre du bas donnent la même cause, puis tout revient.
  await goToPage(page,'Ping');await away();
  const before=await page.innerText('#status');
  assert.equal(await page.getAttribute('#startPing','title'),null);
  await over('#startPing');
  assert.equal(await page.getAttribute('#startPing','title'),HOST);assert.equal(await hint(),HOST);
  assert.equal(await page.innerText('#status'),before,'Le dernier message reste en place dessous');
  assert.ok(!await page.isVisible('.wx-tip'),'La barre du bas suffit hors d’une fenêtre');await shot('Grise-survol');
  await away();assert.equal(await hint(),'');assert.equal(await page.getAttribute('#startPing','title'),null);
  // Une infobulle existante revient. Celle que la vue change entre-temps reste.
  const own=q=>page.evaluate(q=>{const b=document.querySelector(q);b.title='Mesurer le réseau';return b.title},q);
  await own('#startPing');await over('#startPing');assert.equal(await page.getAttribute('#startPing','title'),HOST);
  await away();assert.equal(await page.getAttribute('#startPing','title'),'Mesurer le réseau');
  await over('#startPing');await page.evaluate(()=>{document.querySelector('#startPing').title='Autre texte'});
  await away();assert.equal(await page.getAttribute('#startPing','title'),'Autre texte');
  // Le libellé d’une case grisée explique aussi. Un bouton actif ne dit rien.
  await over('#ipLabel');assert.equal(await hint(),'Aucune adresse IP connue pour ce poste.');
  await page.click('#nav [data-go=Accueil]');await over('#fcTabUsers');assert.equal(await hint(),'');

  // Tab s’arrête sur l’explication. Entrée ne lance rien et l’ordre des contrôles ne change pas.
  await goToPage(page,'Reboot');await page.focus('#follow');
  const sent=(await requests()).length;
  await page.keyboard.press('Tab');assert.equal(await focused(),'repère Redémarrer…');
  assert.equal(await mark().getAttribute('role'),'button');assert.equal(await mark().getAttribute('aria-disabled'),'true');
  assert.equal(await mark().getAttribute('aria-description'),HOST);assert.equal(await hint(),HOST);
  assert.ok(await page.isVisible('.wx-tip'));assert.equal(await page.innerText('.wx-tip'),HOST);await shot('Grise-clavier');
  await page.keyboard.press('Enter');await page.keyboard.press('Space');
  assert.equal(await focused(),'repère Redémarrer…');
  await page.keyboard.press('Tab');assert.equal(await focused(),'repère Dernier démarrage connu de WAPT');
  assert.equal(await mark().count(),1,'Un seul repère à la fois');
  await page.keyboard.press('Shift+Tab');assert.equal(await focused(),'repère Redémarrer…');
  await page.keyboard.press('Shift+Tab');assert.equal(await focused(),'follow');
  assert.equal(await mark().count(),0);assert.equal(await hint(),'');assert.ok(!await page.isVisible('.wx-tip'));
  assert.equal((await requests()).length,sent,'Aucune demande partie');
  // Le bouton se débloque pendant la lecture : Entrée y mène, sans l’activer.
  await page.keyboard.press('Tab');await page.evaluate(()=>{document.querySelector('#restart').disabled=false});
  await page.keyboard.press('Enter');assert.equal(await focused(),'restart');
  assert.equal((await requests()).length,sent);await page.evaluate(()=>window.wxSource.idle?.());

  // L’aide des écrans se coupe dans les réglages : ni infobulle, ni barre, ni repère.
  await features(['hints']);await goToPage(page,'Ping');await over('#startPing');
  assert.equal(await hint(),'');assert.equal(await page.getAttribute('#startPing','title'),'Autre texte');
  await goToPage(page,'Reboot');await page.focus('#follow');await page.keyboard.press('Tab');
  assert.equal(await mark().count(),0);
  await away();await features([]);

  // Arrêt déjà demandé : l’aide couvre la barre où se trouve ce bouton, sans prendre la souris.
  // Une lecture en tâche de fond a son propre bouton. Celui-ci sert aux opérations qui occupent la fenêtre.
  await features(['backgroundReads']);await target('poste-9.wxdemo.invalid');await goToPage(page,'Ping');await page.click('#startPing');
  await page.click('#stop');assert.equal(await reason('#stop'),'L’arrêt est déjà demandé.');
  for(let i=0;i<3;i++){await over('#stop');assert.equal(await hint(),'L’arrêt est déjà demandé.')}
  await away();assert.equal(await hint(),'');await page.evaluate(()=>window.finish());await ready();await features([]);
  // Conversion en cours : la liste manque encore, mais pas faute de noms.
  await page.evaluate(()=>show('Liste'));assert.equal(await reason('#copyList'),'Ajoutez d’abord des noms de postes.');
  await page.fill('#raw','POSTE-1');await page.waitForFunction(()=>window.requests.includes('Convert'));
  assert.equal(await reason('#copyList'),'Attendez la fin de la conversion.');
  await page.evaluate(()=>window.finish());await ready();await page.fill('#raw','');await page.evaluate(()=>window.finish());await ready();

  // Dans une fenêtre, l’explication s’affiche près du bouton : elle recouvre la barre du bas.
  await target('poste-9.wxdemo.invalid');await goToPage(page,'Reboot');
  assert.equal(await reason('#restart'),'actif');
  await page.click('#restart');await page.waitForSelector('#confirmDialog[open]');
  await page.focus('#cancelConfirm');await page.keyboard.press('Tab');
  assert.equal(await mark().getAttribute('aria-description'),'Cochez d’abord la case de vérification.');
  assert.equal(await page.innerText('.wx-tip'),'Cochez d’abord la case de vérification.');
  const boxes=await page.evaluate(()=>['.wx-tip','#approve'].map(q=>{const r=document.querySelector(q).getBoundingClientRect();return {top:r.top,bottom:r.bottom,left:r.left,right:r.right}}));
  assert.ok(boxes[0].bottom<=boxes[1].top||boxes[0].top>=boxes[1].bottom,'L’aide ne couvre pas le bouton');
  assert.ok(boxes[0].left>=0&&boxes[0].right<=1366&&boxes[0].top>=0&&boxes[0].bottom<=860);await shot('Grise-fenetre');
  assert.equal((await requests()).filter(x=>x==='Decision').length,0);
  await page.keyboard.press('Escape');await ready();assert.equal(await page.locator('.wx-why').count(),0);
  await target('');

  // Les causes suivent l’état réel, dans l’ordre des gestes à faire.
  const check=async(rows,label)=>{for(const [q,text] of rows)assert.equal(await reason(q),text,label+' · '+q)};
  await check([['#machineTotal',PARC],['#machinePicked',PARC],['#machineInvert',PARC],['#waveBuild',PARC],['#deploy-prepare',PARC],
   ['#imaging-schedule',PARC],['#imaging-config','Consultez d’abord WADS.'],['#wads-prepare',PARC],['#machineGroupSave',PARC],
   ['#fcRead',HOST],['#move','Vérifiez d’abord la destination.'],['#rename','Vérifiez d’abord la disponibilité du nom.'],
   ['#accessApply-remote','Aucun profil enregistré. Créez d’abord un profil.'],['#windowsProfile','La session Windows est déjà utilisée.'],
   ['#fleetStart','Ajoutez d’abord les postes à contrôler.'],['#q-clear-history','L’historique est vide.']],'sans relevé');
  await target('PILOTE');await check([['#restart',REMOTE],['#fcRead',REMOTE]],'poste local');
  await target('');

  await page.click('#nav [data-go=Postes]');await page.click('#machineRefresh');await ready();
  if(await page.isVisible('#apiDialog'))await page.click('#apiSubmit');
  await page.waitForSelector('#machineTable tbody tr');await ready();
  await check([['#machinePicked',LOT],['#machineMasked',LOT],['#machineEligible',LOT],['#machineKeep',LOT],['#machineOnline',LOT],
   ['#waveBuild',LOT],['#deploy-prepare',LOT],['#imaging-schedule',LOT],['#wads-prepare',LOT],['#wads-save',LOT],['#machineTotal','actif'],
   ['#machineUndo','Aucune modification à annuler.'],['#machinePrev','Vous êtes sur la première page.'],['#machineNext','Vous êtes sur la dernière page.'],
   ['#machineAll','actif']],'aucun poste coché');
  // Trois postes cochés, puis un filtre qui en cache deux.
  const box=n=>page.locator('#machineTable tbody tr').filter({hasText:'POSTE-'+n}).locator('input').first();
  for(const n of [1,2,3])await box(n).check();
  await check([['#machineMasked','Tous les postes cochés sont dans la vue.'],['#machineEligible','Ce relevé ne précise pas les postes éligibles.'],
   ['#machineKeep','Tous les postes cochés sont déjà dans le filtre.'],['#machineOnline','Tous les postes cochés sont déjà joignables.'],
   ['#deploy-prepare','Lancez d’abord le contrôle avant l’envoi.'],['#wads-save','Vérifiez d’abord la sélection.'],['#wads-prepare','actif'],['#waveBuild','actif']],'trois postes cochés');
  await page.fill('#machineQuery','POSTE-1');
  await page.waitForFunction(()=>document.querySelectorAll('#machineTable tbody tr').length===1);
  await check([['#machineDeploy',AWAY],['#machineList',AWAY],['#waveBuild',AWAY],['#deploy-prepare',AWAY],['#imaging-schedule',AWAY],['#wads-prepare',AWAY],
   ['#machineAll','Tous les postes de cette vue sont déjà cochés.'],['#machineCompare','Affichez les postes hors filtre pour les comparer.']],'postes cochés cachés');
  await page.fill('#machineQuery','site:');
  assert.equal(await reason('#machineKeep'),'Corrigez d’abord la recherche.');assert.equal(await reason('#machineInvert'),'Aucun poste dans cette vue.');
  await page.fill('#machineQuery','POSTE-4');
  await page.waitForFunction(()=>document.querySelector('#machineTable tbody tr')?.textContent.includes('POSTE-4'));
  assert.equal(await reason('#machineSubtract'),'Aucun poste coché dans le filtre.');
  await page.fill('#machineQuery','');
  await page.waitForFunction(()=>document.querySelectorAll('#machineTable tbody tr').length===6);

  // Déploiement : client refusé, puis client qui ne propose pas l’action choisie.
  await goToPage(page,'deploiement');await page.click('#deploy-check');await ready();
  assert.equal(await reason('#deploy-prepare'),await page.evaluate(()=>window.client.reason));
  await page.evaluate(()=>{window.client={available:true,actions:['audit'],version:'2.7.0.18000'}});
  await page.click('#deploy-check');await ready();
  assert.equal(await reason('[data-deploy-op=install]'),'Ce client WAPT ne propose pas cette action.');
  assert.equal(await reason('#deploy-prepare'),'actif','L’action proposée est choisie');
  // WADS : rien de consulté, aucune configuration, puis une configuration à choisir.
  await goToPage(page,'wads');assert.match(await reason('#imaging-schedule'),/^Consultez WADS /);
  await page.click('#imaging-load');await ready();
  assert.equal(await reason('#imaging-config'),'Aucune configuration avec une image ISO sur ce serveur.');
  await page.evaluate(()=>{window.configs=[{id:7,name:'Socle',iso:'Win11.iso'}]});await page.click('#imaging-load');await ready();
  assert.equal(await reason('#imaging-config'),'actif');
  assert.equal(await reason('#imaging-schedule'),'Choisissez d’abord une configuration.');
  assert.equal(await reason('#imaging-cancel'),'Aucun de ces postes n’attend une réinstallation.');
  await page.evaluate(()=>{window.state='waiting'});await page.click('#imaging-load');await ready();
  assert.equal(await reason('#imaging-schedule'),'Ces postes attendent déjà une réinstallation.');assert.equal(await reason('#imaging-cancel'),'actif');

  // Recensement : dans chaque état, aucun contrôle grisé visible ne reste muet.
  const mute=async label=>{
   const found=await page.evaluate(()=>[...document.querySelectorAll('button:disabled,input:disabled,select:disabled,textarea:disabled')]
    .filter(n=>n.checkVisibility({visibilityProperty:true})&&!n.closest('[inert]')&&(n.closest('dialog')||!document.querySelector('dialog[open]')))
    .map(n=>[n.id||(n.closest('[id]')?.id||'')+' '+(n.getAttribute('aria-label')||n.textContent).trim(),window.wxMessages.reason(n)]));
   for(const [name,text] of found){
    assert.ok(text,label+' · '+name+' ne dit pas ce qui lui manque');
    assert.match(text,/^\p{Lu}.{8,}\.$/u,name+' · '+text);assert.ok(text.length<=150,name+' · '+text);
    assert.doesNotMatch(text,/['—]| {2}|undefined|null/,name+' · '+text)
   }
   return Object.fromEntries(found)
  };
  const silent=async label=>{
   for(const id of await page.evaluate(()=>Object.keys(pages))){await page.evaluate(id=>show(id),id);await ready();await mute(label+' · '+id)}
  };
  await silent('trois postes cochés');
  // Panneaux repliés et fenêtres : mêmes règles.
  await page.evaluate(()=>show('Lots'));await page.evaluate(()=>document.querySelectorAll('#Lots details').forEach(d=>{d.open=true}));
  const lots=await mute('ensembles');assert.equal(lots.machineGroupRemove,'Choisissez d’abord un ensemble.');
  await page.evaluate(()=>show('Postes'));await page.locator('#machineTable thead button[aria-haspopup]').first().click();
  const column=await mute('filtre de colonne');assert.equal(column.machineColumnApply,'Saisissez une valeur.');assert.equal(column.machineColumnClear,'Aucun filtre sur cette colonne.');
  await page.click('#machineColumnValues');assert.equal((await mute('valeurs de colonne')).machineColumnApply,'Cochez une valeur.');
  await page.click('#machineColumnCancel');
  await page.evaluate(()=>{show('Reglages');document.querySelector('#wxFeatures').open=true});await ready();
  assert.deepEqual(Object.values(await mute('fonctionnalités')),['Aucune modification à annuler.','Aucun changement à appliquer.','Les valeurs d’origine sont déjà là.','Aucun seuil changé.','Aucun seuil changé.']);
  await page.evaluate(()=>show('Supervision'));await page.click('#sv-edit');
  const board=await mute('tableau de supervision');
  assert.equal(board['Supervision Supprimer'],'Gardez au moins un tableau.');assert.equal(board['Supervision Annuler'],'Aucune modification à annuler.');
  assert.ok(Object.keys(board).some(k=>/Reculer /.test(k)),'Le premier widget ne peut pas reculer');
  await page.click('#sv-edit');await page.click('#sv-present');await page.waitForSelector('.pr-shell');
  const deck=await mute('présentation');assert.equal(Object.entries(deck).find(([k])=>/Monter la diapo/.test(k))[1],'Déjà en première position.');
  await page.keyboard.press('Escape');
  const quit=page.getByRole('button',{name:'Quitter sans enregistrer'});if(await quit.isVisible())await quit.click();
  await page.waitForFunction(()=>!document.querySelector('dialog[open]'));
  await page.evaluate(()=>show('Postes'));await page.click('#machineClear');await box(4).check();await silent('un poste coché');
  assert.equal(await page.evaluate(()=>pc()),'poste-4.wxdemo.invalid');
  await page.evaluate(()=>show('Postes'));await page.click('#machineAll');await silent('tout le parc coché');
  // Une fiche sans UUID se signale. Son raccourci s’explique quand la page Postes est masquée.
  await page.evaluate(()=>{window.fleet[0].uuid='';window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['Postes']}}));show('Parc')});
  await page.click('#dash-refresh');await ready();
  assert.equal(await reason('#dashboard [data-uuid-filter]'),'La page Postes est masquée dans les réglages.');
  await features([]);
  // Un parc vide a répondu. Ce n’est pas un parc absent.
  await page.evaluate(()=>{window.fleet=[];show('Postes')});await page.click('#machineRefresh');await ready();
  assert.equal(await reason('#machineTotal'),'Aucun poste dans cette vue.');assert.equal(await reason('#machineInvert'),'Aucun poste dans cette vue.');
  await silent('parc vide');
  await page.evaluate(()=>send('ApiLogout',{forget:false}));await ready();
  assert.equal(await reason('#machineTotal'),PARC);await silent('session fermée');
  await target('PILOTE');await silent('poste local');

  // Vues écrites par Rust pendant les tests natifs. Leurs boutons grisés suivent la même règle.
  const views=['vues.json','arbre-ad.json'].flatMap(f=>Object.entries(JSON.parse(fs.readFileSync(path.join(__dirname,f),'utf8'))))
   .filter(([,v])=>/ disabled[ >]/.test(v.html||''));
  assert.ok(views.length>20,'Les vues natives contiennent des contrôles grisés');
  const native=await page.evaluate(views=>views.flatMap(([name,v])=>{
   const holder=document.querySelector('#'+v.module+' [data-studio]');holder.innerHTML=v.html;
   const found=[...holder.querySelectorAll('button:disabled,input:disabled,select:disabled')].map(n=>[name+' · '+(n.dataset.op||n.name),window.wxMessages.reason(n)]);
   holder.replaceChildren();return found
  }),views);
  assert.deepEqual(native.filter(([,text])=>!/^\p{Lu}.{8,}\.$/u.test(text)),[]);

  assert.deepEqual(await page.evaluate(()=>window.faults),[]);assert.deepEqual(faults,[]);
  console.log('Boutons grisés : causes, survol, clavier, fenêtres et recensement vérifiés')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
