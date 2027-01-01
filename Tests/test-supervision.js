'use strict';
// Parc fictif, vérification des échanges natifs et de l’absence de collecte en projection.
const {chromium}=require('playwright');
const assert=require('node:assert/strict');
const fs=require('node:fs'),path=require('node:path');
function bridge(){
 const handlers=[],server='https://wapt.example.invalid',windowsUser='demo';
 window.requests=[];window.report=null;let revision=0,supervision=null;
 const sample=()=>{
  const hosts=Array.from({length:384},(_,i)=>({name:'POSTE-'+i,uuid:'demo-'+i,
   site:['Nord','Sud','Atelier','Ouest','Centre'][i%5],reachable:i%5!==2,status:i%12===0?'ERROR':i%7===0?'TO-UPGRADE':'OK',
   version:i%6===0?'2.6.1':i%4===0?'2.5.7':'2.6.2',model:'Modèle '+i%3,os:'Windows 11',
   contact:new Date(Date.now()-86400000*(i%73)).toISOString(),audit:i%18?'OK':'ERROR'}));
  if(window.noReach)hosts.forEach(h=>h.reachable='');
  if(window.noAudit)hosts.forEach(h=>h.audit='');
  if(window.newer)return {server,user:windowsUser,hosts,stamp:'01/06/2026 10:30',revision:++revision,supervisionIssue:window.newer};
  const data={server,user:windowsUser,hosts,warning:'UUID partagé sur 2 fiches.',stamp:'01/06/2026 10:30',revision:++revision,supervision};
  if(window.testCategories){
   hosts.forEach((h,i)=>h.contact=i%2?null:i%4?'2026-06-02':'2026-06-01');
   data.insights={history:[{time:1000,total:950},{time:2000,total:384}]};
   const list=supervision.boards[1].widgets;
   if(!list.some(w=>w.id==='contacts'))list.push(
    {...list[0],id:'contacts',title:'Contacts datés',metric:'pin-hosts-1',type:'bar'},
    {...list[0],id:'whole',title:'Dates complètes',metric:'pin-hosts-1',type:'ring',limit:2},
    {...list[0],id:'partial',title:'Une date',metric:'pin-hosts-1',type:'ring',limit:1},
    {...list[0],id:'trend',title:'Relevés',metric:'trend-total',type:'ring'},
    {...list[0],id:'evolution',title:'Évolution',metric:'trend-total',type:'line'})
  }
  return data
 };
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')handlers.push(fn)},
  postMessage(v){
   const {action,op}=v;requests.push(op||action);
   const answer=(data={},ok=true)=>setTimeout(()=>handlers.forEach(fn=>fn({data:{action,data,ok,error:ok?'':'Modification concurrente.'}})),8);
   if(action==='Init')return answer({api:true,page:'Supervision',accounts:[],active:'',portableSave:true,style:{theme:'light'},connection:{server,windowsUser}});
   if(action==='SupervisionDemo')return answer({hosts:sample().hosts});
   if(action==='Api'&&op==='probe')return answer({server,windowsUser});
   if(action==='Api'&&(op==='connect'||op==='hosts'))return answer(sample());
   if(action==='ApiLogout')return answer();
   if(action==='SaveSupervision'){
    if(window.reject||v.revision!==revision||JSON.stringify(supervision)!==JSON.stringify(v.previous))return answer({},false);
    supervision=structuredClone(v.supervision);window.saved=supervision;return answer({supervision})
   }
   if(action==='ExportPresentation'){
    window.report=structuredClone(v.report);return answer({bytes:2048,path:'Supervision.'+v.format})
   }
   window.unexpected=action;answer({},false)
  }
 }
}
(async()=>{
 const html=fs.readFileSync(path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 const page=await browser.newPage({viewport:{width:1440,height:960},locale:'fr-FR'});
 const errors=[];
 try{
  page.setDefaultTimeout(4500);page.on('pageerror',e=>{errors.push(e.message);console.error(e.message)});
  page.on('request',req=>errors.push(req.url()));await page.route('**/*',r=>r.abort());
  await page.setContent(html.replace('<script>',()=>'<script>('+bridge.toString()+')()</script><script>'));
  const ready=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  const shot=async n=>{if(process.env.WX_SCREENS){await page.mouse.move(1,1);await page.screenshot({path:path.join(process.env.WX_SCREENS,n+'.png')})}};
  const button=(name,where='#Supervision')=>page.locator(where).getByRole('button',{name,exact:true});
  const number=async id=>Number((await page.locator('#Supervision [data-wid="'+id+'"] .sv-number').textContent()).replace(/\s/g,''));
  await page.waitForFunction(()=>window.requests.includes('Init'));await ready();
  await button('Essayer la démonstration').click();await ready();
  await page.waitForSelector('#sv-board');
  assert.equal(await number('w1'),384);
  assert.equal(await page.locator('#Supervision .sv-needle,#Supervision .sv-dial').count(),0);
  assert.deepEqual(await page.evaluate(()=>requests),['Init','SupervisionDemo']);
  await button('Quitter la démo').click();
  await button('Charger le parc').click();await ready();await page.click('#apiSubmit');await ready();
  await page.waitForSelector('#sv-present');
  assert.equal(await number('w3'),32);await shot('Supervision');
  assert.equal(await page.locator('#Supervision .sv-grid:not(.sv-enter)').count(),0,'Le premier rendu ne doit pas être remplacé');
  assert.equal((await page.locator('#Supervision').innerText()).split('UUID partagé').length,2);
  await page.setViewportSize({width:3440,height:1440});
  assert(await page.locator('#Supervision').evaluate(n=>n.clientWidth>3000&&n.scrollWidth===n.clientWidth&&
   n.querySelector('.sv-card .sv-frame:not(:has(.sv-key))').clientHeight>=300));
  await page.setViewportSize({width:1440,height:960});
  const tiny=await page.evaluate(()=>{
   const rows=[{label:'Groupe A',value:2999},{label:'Groupe B',value:1}];
   const chart=wxSupervision.render({type:'bar',caption:'Par site',color:'#245bda',value:3000,rows},null,true);
   return chart.querySelector('.sv-entry:last-child .sv-share').textContent
  });
  assert.equal(tiny,'< 0,1 %');
  const dial=page.locator('#Supervision [data-wid=w2] .sv-dial');
  assert.equal(await dial.getAttribute('title'),'307 sur 384 dans le périmètre');
  const rail=page.locator('#Supervision [data-wid=w7] .sv-entry i').first();
  const motion=()=>rail.evaluate(n=>getComputedStyle(n,'::before').animationName);
  await page.emulateMedia({reducedMotion:'no-preference'});
  assert.equal(await motion(),'sv-bar');
  const expand=page.locator('#Supervision [data-wid=w6] .sv-expand');
  const panel=page.locator('dialog.sv-inspector[open]');
  const localStart=await page.evaluate(()=>requests.length);
  await page.emulateMedia({reducedMotion:'reduce'});
  assert.equal(await motion(),'none');
  await expand.focus();await page.keyboard.press('Enter');await panel.waitFor();
  const values=panel.locator('.tw tbody tr');
  assert.equal(await panel.locator('.sv-ring').evaluate(n=>getComputedStyle(n).animationName),'none');
  assert.equal(await values.count(),2);
  const needle=panel.locator('.sv-needle'),entries=panel.locator('.sv-entry');
  await entries.first().focus();
  assert(await needle.isVisible());
  const angle=await needle.evaluate(n=>n.style.transform);
  await page.keyboard.press('ArrowDown');
  assert.notEqual(await needle.evaluate(n=>n.style.transform),angle);
  assert.match(await panel.locator('.sv-entry.sv-hot:focus').getAttribute('aria-label'),/^Hors ligne · 77/);
  await page.keyboard.press('Home');assert(await entries.first().evaluate(n=>n===document.activeElement));
  await panel.getByRole('searchbox').fill('hors');
  assert(await needle.isHidden());
  assert.equal(await values.count(),1);
  assert.deepEqual(await values.locator('td').allTextContents(),['Hors ligne','77','20,1 %']);
  assert.equal(await panel.locator('.sv-entry').count(),2);
  await shot('Supervision-detail');
  await page.keyboard.press('Escape');await panel.waitFor({state:'hidden'});
  assert(await expand.evaluate(n=>document.activeElement===n));
  assert.equal(await page.evaluate(()=>requests.length),localStart);
  await page.emulateMedia({reducedMotion:'no-preference'});
  await expand.click();await panel.waitFor();
  // Le même tableau qu’ailleurs : tri par nombre, puis Entrée ouvre les postes de la ligne.
  await panel.locator('th[data-column=value] .tw-sort').click();
  assert.deepEqual(await values.locator('.tw-num:nth-child(2)').allTextContents(),['77','307']);
  await values.filter({hasText:'Hors ligne'}).focus();await page.keyboard.press('Enter');
  await page.waitForSelector('#Postes:visible');
  assert.equal(await page.getAttribute('#machineCount','data-count'),'77');
  await page.locator('nav [data-go="Supervision"]').click();
  await page.locator('.sv-filters summary').click();await page.selectOption('#dash-site','Nord');
  assert.equal(await number('w1'),77);
  await page.locator('#Supervision [data-wid=w3] .sv-frame').click();
  await page.waitForSelector('#Postes:visible');assert.equal(await page.getAttribute('#machineCount','data-count'),'7');
  await page.locator('nav [data-go="Supervision"]').click();await button('Effacer les filtres').click();
  assert.equal(await number('w1'),384);
  const shown=id=>page.textContent('#Supervision [data-wid='+id+'] .sv-number');
  const north=()=>page.evaluate(()=>{
   const {snapshot}=wxDashboard.scope();
   wxDashboard.setGroups([{title:'Sites métier · Nord',hosts:snapshot.hosts.filter(h=>h.site==='Nord')}])
  });
  // L’actualisation automatique attend un groupe coché ou une personnalisation en cours.
  await page.clock.install();await page.selectOption('#autoRefresh','5');
  const tick=async()=>{
   const reads=()=>page.evaluate(()=>requests.filter(v=>v==='hosts').length),before=await reads();
   await page.clock.runFor(301000);await ready();return await reads()-before
  };
  await north();assert.equal(await tick(),0,'Groupe perdu');assert.equal(await number('w1'),77);
  assert.match(await page.textContent('#status'),/reportée\. Un groupe est coché/);
  await page.click('#Supervision #dash-group-all');await page.click('#sv-edit');
  assert.equal(await tick(),0,'Personnalisation interrompue');
  assert.equal(await page.getAttribute('#sv-edit','aria-pressed'),'true');
  assert.match(await page.textContent('#status'),/reportée\. Un tableau est en cours de modification/);
  // Couper la personnalisation pendant l’édition retire aussi ses commandes.
  const features=disabled=>page.evaluate(disabled=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled}})),disabled);
  assert.notEqual(await page.locator('.sv-card .sv-edit').count(),0);
  await features(['editBoard']);await page.waitForFunction(()=>!document.querySelector('.sv-card .sv-edit'));
  assert.equal(await button('Ajouter un widget').count(),0);await features([]);
  assert.equal(await tick(),1);await page.selectOption('#autoRefresh','0');
  // Un groupe appartient à son relevé. Après une lecture demandée, la mesure est inconnue, pas nulle.
  await north();assert.equal(await number('w1'),77);
  await button('Actualiser le parc').click();await ready();
  assert.equal(await shown('w1'),'–','Groupe expiré affiché comme une mesure nulle');
  assert.match(await page.locator('#Supervision [data-wid=w1]').innerText(),/Groupe du relevé précédent/);
  await page.click('#Supervision #dash-group-all');assert.equal(await number('w1'),384);
  // Sans état de connexion dans le relevé, « Joignables » est inconnu, pas nul.
  await page.evaluate(()=>window.noReach=true);await button('Actualiser le parc').click();await ready();
  assert.equal(await shown('w2'),'–','Joignabilité absente affichée comme zéro');
  await page.evaluate(()=>window.noReach=false);await button('Actualiser le parc').click();await ready();
  assert.equal(await number('w2'),307);
  await page.locator('.sv-filters summary').click();
  await button('Nouveau tableau').click();
  await page.locator('.sv-modal input').first().fill('Exploitation');await page.selectOption('.sv-modal select','action');
  await button('Créer','.sv-modal').click();await ready();
  assert.equal(await page.locator('#sv-board option').count(),2);
  for(const id of ['b1','b2']){
   await page.focus('#sv-board');await page.selectOption('#sv-board',id);await ready();
   assert.equal(await page.inputValue('#sv-board'),id);
   assert.equal(await page.locator('#sv-board:focus').count(),1)
  }
  // Un parc sans audit compte zéro audit en erreur. Son bilan reste exportable.
  await page.evaluate(()=>window.noAudit=true);await button('Actualiser le parc').click();await ready();
  assert.equal(await number('w3'),0,'Parc sans audit présenté comme une source absente');
  await page.evaluate(()=>window.noAudit=false);await button('Actualiser le parc').click();await ready();
  await page.click('#sv-edit');await button('Ajouter un widget').click();
  await page.selectOption('.sv-modal [aria-label="Indicateur"]','total');
  await page.selectOption('.sv-modal [aria-label="Périmètre du widget"]','error');
  await page.locator('.sv-modal input[type=number]').last().fill('30');
  await shot('Widget');await button('Enregistrer','.sv-modal').click();await ready();
  assert.equal(await page.locator('[data-alert=true]').count(),1);
  await button('1 seuil atteint').click();assert.equal(await page.locator('.sv-card[data-alert=true]:focus').count(),1);
  await button('Annuler').click();await ready();assert.equal(await page.locator('[data-alert=true]').count(),0);
  await button('Rétablir').click();await ready();await page.click('#sv-edit');
  await page.click('#sv-present');await page.waitForSelector('#wxPresentation');
  await shot('Presentation');const editor='#wxPresentation';
  const before=await page.evaluate(()=>requests.filter(v=>v==='hosts'||v==='connect').length);
  // La couverture se propose sans retenir. Le relevé de juin est ancien : le contrôle le dit avant la salle.
  assert(await button('Insérer la couverture',editor).isVisible());
  await button('Présenter',editor).click();await ready();
  const review=page.locator('#wxPresentation .pr-review');
  assert.match(await review.innerText(),/Relevé du 01\/06\/2026/);assert(await button('Présenter malgré tout',editor).isDisabled());
  await shot('Controle');await review.getByRole('checkbox',{name:'Continuer malgré tout'}).check();await button('Présenter malgré tout',editor).click();
  await page.waitForSelector('#wxPresentation .pr-read:visible');await shot('Projection');
  assert.match(await page.locator('#wxPresentation .pr-read .pr-caution').innerText(),/À vérifier : relevé ancien/);
  assert.equal(await page.locator('#wxPresentation :is(.sv-live,.sv-needle,.sv-dial,[data-point])').count(),0);
  await page.keyboard.press('ArrowRight');assert.equal(await page.locator('#wxPresentation .pr-caution').count(),0);await page.keyboard.press('Escape');
  await page.waitForSelector('#wxPresentation [aria-label="Format d’export"]:visible');
  for(const key of ['pptx','pdf','html','csv','xlsx']){
   await page.selectOption('#wxPresentation [aria-label="Format d’export"]',key);
   await button('Exporter',editor).click();await ready();
   await page.waitForFunction(ext=>document.querySelector('#wxPresentation').textContent.includes('Supervision.'+ext),key)
  }
  const state=await page.evaluate(()=>({saved,report,requests,unexpected:window.unexpected}));
  assert.equal(state.report.context.split('UUID partagé').length,2);
  // Réserve acceptée une fois, écrite dans chaque fichier. Rien d’interne à la page ne part vers Rust.
  assert.match(state.report.warning,/^À vérifier : relevé ancien/);assert(!/"(info|places|metric|slot)":/.test(JSON.stringify(state.report)));
  assert(!state.unexpected);assert(!state.report.context.includes('false'));assert(state.saved.boards[1].slides.length>=2);
  assert(!/demo-|POSTE-|example.invalid|hosts|caption/.test(JSON.stringify(state.saved)));
  assert(!/POSTE-|demo-|example.invalid/.test(JSON.stringify(state.report)));
  assert.equal(state.requests.filter(v=>v==='hosts'||v==='connect').length,before);
  assert.equal(state.requests.filter(v=>v==='ExportPresentation').length,5);
  if(process.env.WX_SCREENS)fs.writeFileSync(path.join(process.env.WX_SCREENS,'Donnees-fictives.json'),JSON.stringify(state.report));
  await button('Retour à la supervision',editor).click();
  await page.setViewportSize({width:980,height:780});await shot('Supervision-compacte');
  await page.locator('nav [data-go="Parc"]').click();assert.equal(await page.locator('#dashboard #dash-site').count(),1);
  await page.locator('nav [data-go="Supervision"]').click();
  await page.evaluate(()=>{
   window.testCategories=true;
   wxPins.init([],[{id:'hosts-1',title:'Contacts datés',config:{group:'Dernier contact',period:'day',type:'bar',metric:'count',limit:6}}])
  });
  await button('Actualiser le parc').click();await ready();
  assert.equal(await page.locator('[data-wid=whole] .sv-ring').count(),1);
  for(const id of ['partial','trend']){
   const widget=page.locator('#Supervision [data-wid='+id+']');
   assert.equal(await widget.locator('.sv-ring').count(),0);
   assert.equal(await widget.locator('.sv-chart[data-type=bar]').count(),1);
   assert.match(await widget.locator('.sv-caption').textContent(),/^Barres · /);
   assert.equal(await widget.locator('.sv-share').count(),0)
  }
  await page.locator('[data-wid=partial] .sv-expand').click();await panel.waitFor();
  assert.equal(await panel.locator('.sv-entry').count(),1);
  assert.equal(await values.count(),2);
  await page.keyboard.press('Escape');await panel.waitFor({state:'hidden'});
  const contacts=page.locator('#Supervision [data-wid=contacts]');
  for(const [target,step] of [[contacts.locator('button.sv-entry').filter({hasText:'01/06/2026'}),4],[contacts.locator('.sv-go'),2]]){
   await target.click();await page.click('#machineAll');
   const ids=await page.evaluate(()=>wxPostes.selected().map(h=>Number(h.name.split('-')[1])).sort((a,b)=>a-b));
   assert.deepEqual(ids,Array.from({length:384/step},(_,i)=>i*step));
   await page.locator('nav [data-go="Supervision"]').click()
  }
  const history=page.locator('#Supervision [data-wid=evolution]');
  assert.equal(await history.locator('.sv-entry').count(),2);
  await history.locator('.sv-expand').click();await panel.waitFor();
  assert.equal(await panel.locator('.sv-chart svg').evaluate(n=>getComputedStyle(n).animationName),'sv-rise');
  await panel.locator('circle').first().dispatchEvent('pointerover');
  assert.equal(await panel.locator('.sv-entry.sv-hot').getAttribute('data-point'),'0');
  await entries.first().focus();await page.keyboard.press('ArrowRight');
  assert.equal(await panel.locator('circle.sv-hot').getAttribute('data-point'),'1');
  assert.equal(await panel.locator('.sv-entry.sv-hot:focus').getAttribute('data-point'),'1');
  assert.equal(await values.count(),2);
  assert.equal(await values.locator('button').count()+await panel.locator('.sv-share').count(),0);
  await page.keyboard.press('Escape');await panel.waitFor({state:'hidden'});
  await page.locator('.sv-filters summary').click();await page.fill('#dash-query','Windows');
  assert.equal(await page.evaluate(()=>wxDashboard.scope().rows.length),384);
  assert.equal(await history.locator('.sv-entry').count(),0);
  await button('Effacer les filtres').click();assert.equal(await history.locator('.sv-entry').count(),2);
  await page.evaluate(()=>window.reject=true);
  await page.focus('#sv-board');await page.selectOption('#sv-board','b1');await ready();
  assert.equal(await page.inputValue('#sv-board'),'b1','Un refus d’écriture empêche de consulter un autre tableau');
  assert.equal(await number('w3'),32);assert.match(await page.textContent('#status'),/pour cette session/);
  assert.equal(await page.locator('#sv-board:focus').count(),1);
  await button('Actualiser le parc').click();await ready();
  assert.equal(await page.inputValue('#sv-board'),'b1','Tableau perdu à la lecture suivante, alors qu’il est annoncé pour la session');
  // Un enregistrement accepté ensuite remplace ce choix de session.
  await page.evaluate(()=>window.reject=false);await button('Nouveau tableau').click();
  await page.locator('.sv-modal input').first().fill('Équipement');await button('Créer','.sv-modal').click();await ready();
  assert.equal(await page.inputValue('#sv-board'),'b3');
  await button('Actualiser le parc').click();await ready();
  assert.equal(await page.inputValue('#sv-board'),'b3','Le tableau refusé auparavant remplace le tableau enregistré');
  // Des tableaux que cette version ne sait pas lire ne passent pas pour absents.
  await page.evaluate(()=>window.newer='Ces tableaux viennent d’une version plus récente de WAPTEXT.');
  await button('Actualiser le parc').click();await ready();
  assert.match(await page.textContent('#status'),/d’une version plus récente/);
  assert.equal(await page.locator('#sv-board option').count(),1);
  await page.evaluate(()=>window.newer='');await button('Actualiser le parc').click();await ready();
  assert.equal(await page.inputValue('#sv-board'),'b3');
  await page.click('#sv-present');await page.evaluate(()=>window.dispatchEvent(new Event('wxClear')));
  assert.equal(await page.locator('#wxPresentation,.sv-card').count(),0);assert.deepEqual(errors,[]);
  console.log('Supervision, démo isolée, filtres, postes, seuil, historique, projection, cinq exports, conflit et déconnexion OK.')
 }catch(err){if(process.env.WX_SCREENS)await page.screenshot({path:path.join(process.env.WX_SCREENS,'erreur.png')});throw err}
 finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
