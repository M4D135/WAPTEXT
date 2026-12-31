'use strict';
// Coupure du serveur WAPT. L’écran, la sélection et les filtres survivent à une lecture
// ratée comme à une session expirée. Les envois attendent, et rien ne repart sans un clic.
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const go=require('./navigation.js'),{start}=require('./natif-lectures.js');

const PERIME='Relevé périmé. Relisez le parc avant d’agir.';
const STAMP='12/10/2026 07:58:00';
// Réponses de Rust. La session reste ouverte après une lecture ratée, pas après un 401.
const refus=(error,cause,wait)=>({error,closed:false,cause,...(wait?{retryAfter:wait}:{}),
 stale:{stamp:STAMP,reason:error,open:true,cause,...(wait?{retryAfter:wait}:{})}});
const REFUS=[
 ['denied','WAPT a refusé cette lecture (HTTP 403).'],['limited','Le serveur WAPT limite les demandes (HTTP 429).'],
 ['server','Le serveur WAPT a répondu en erreur (HTTP 500).'],['network','Le serveur WAPT ne répond pas.']
];
const EXPIREE='Session WAPT expirée (HTTP 401). Reconnectez-vous.';
const perdue={ok:false,closed:true,next:'connect',error:EXPIREE,data:undefined,
 stale:{stamp:STAMP,reason:EXPIREE,open:false,cause:'session'}};

const bandeau=t=>t.text('#wxCoupure');
const absent=t=>t.page.waitForFunction(()=>!document.querySelector('#wxCoupure'));
const relire=t=>t.page.locator('#wxCoupure button').filter({hasText:'Relire'});
const bouton=(t,nom)=>t.page.locator('#wxCoupure').getByRole('button',{name:nom,exact:true});
const actif=t=>t.page.evaluate(()=>{const n=document.activeElement;return n===document.body?'':n.id||n.textContent.trim()});
const etat=t=>t.page.evaluate(()=>({hosts:wxSource.current()?.hosts.length,revision:wxSource.current()?.revision,
 checked:wxPostes.checked(),query:$('machineQuery').value,rows:document.querySelectorAll('#machineTable tbody tr.cx-host').length,page:document.body.dataset.page}));
async function preparer(t){
 await go(t.page,'Postes');
 await t.page.fill('#machineQuery','pc-lab-000');
 await t.page.waitForFunction(()=>document.querySelectorAll('#machineTable tbody tr.cx-host').length===9);
 for(const n of [0,2,4])await t.page.locator('#machineTable tbody tr.cx-host input[type=checkbox]').nth(n).click();
 const avant=await etat(t);
 assert.deepEqual([avant.hosts,avant.checked,avant.rows],[40,3,9]);
 return avant
}

const suites={
 // Un module qui lit lui-même une réponse la remet entière : sans son relevé périmé, tout l’écran se viderait.
 async appels(){
  const fs=require('node:fs'),dir=require('node:path').join(__dirname,'../Rust/interface');
  for(const file of fs.readdirSync(dir))if(/\.(?:js|html)$/.test(file))
   assert.doesNotMatch(fs.readFileSync(dir+'/'+file,'utf8'),/wxSource\??\.expire(?:\?\.)?\(\)/,file+' : wxSource.expire attend la réponse')
 },
 // Chaque refus garde tout, dit sa cause et son heure, et rend les envois impossibles.
 async refus(browser){
  const t=await start(browser,{clock:true}),{page}=t,avant=await preparer(t);
  for(const [cause,error] of REFUS){
   await t.click('#machineRefresh');await t.answer('hosts',refus(error,cause));
   assert.deepEqual(await etat(t),avant);
   assert.equal(await bandeau(t).then(s=>s.replace(/ Relire Ouvrir le diagnostic$/,'')),
    'Relevé périmé. Lu le 12/10/2026 07:58, 40 postes. Les modifications attendent une relecture. '+error+' Constaté à 08:00.');
   assert.equal(await relire(t).isEnabled(),true);assert.equal(await bouton(t,'Fermer le relevé').count(),0);
   assert.match(await t.text('#barAge'),/périmé/);assert.doesNotMatch(await t.text('#barServer'),/fermée/);
   assert.equal(await t.status(),'Relevé du parc non terminé. '+error)
  }
  await t.shot('coupure-postes');
  // Rien ne repart seul, même longtemps après.
  const partis=(await t.calls('hosts')).length;
  await page.clock.runFor(1800000);
  assert.equal((await t.calls('hosts')).length,partis);
  // Le bandeau suit le technicien sur chaque écran du relevé.
  for(const vue of ['Parc','Supervision','Requetes','deploiement']){
   await go(page,vue);assert.match(await bandeau(t),/^Relevé périmé\. /,vue);
   assert.equal(await page.evaluate(()=>{const b=document.querySelector('#wxCoupure').getBoundingClientRect(),m=$('main').getBoundingClientRect();return b.bottom<=m.top+1&&m.height>300}),true,vue);
   await t.shot('coupure-'+vue.toLowerCase())
  }
  // Un clic relit. Une seconde demande ne part pas pendant la première.
  await relire(t).click();await t.waiting('hosts');
  assert.equal((await t.calls('hosts')).length,partis+1);
  assert.equal(await relire(t).isDisabled(),true);
  assert.equal(await relire(t).getAttribute('data-why'),'La relecture est en cours.');
  await t.answer('hosts',{ready:true,count:41,stamp:'12/10/2026 08:31:00'});await t.apply(41);
  await absent(t);assert.doesNotMatch(await t.text('#barAge'),/périmé/);
  await t.end()
 },

 // Un délai demandé par le serveur bloque Relire, puis rend le bouton sans rien envoyer.
 async delai(browser){
  const t=await start(browser,{clock:true}),{page}=t;await preparer(t);
  await t.click('#machineRefresh');await t.answer('hosts',refus('Trop de demandes (HTTP 429).','limited',75));
  assert.match(await bandeau(t),/Nouvel essai possible dans 1 min 1[45] s\./);
  assert.equal(await relire(t).isDisabled(),true);
  assert.equal(await relire(t).getAttribute('data-why'),'Le serveur WAPT demande d’attendre.');
  const partis=(await t.calls('hosts')).length;
  // Le décompte avance seul. Un lecteur d’écran ne relit pas la cause quatre fois par seconde.
  await page.evaluate(()=>{window.relus=0;new MutationObserver(l=>{relus+=l.length}).observe(document.querySelector('#wxCoupure p'),{subtree:true,childList:true,characterData:true,attributes:true})});
  await page.clock.runFor(60000);assert.match(await bandeau(t),/dans 1[3-6] s\./);
  assert.equal(await page.evaluate(()=>relus),0);
  await t.shot('coupure-attente');
  await page.clock.runFor(16000);
  assert.match(await bandeau(t),/L’attente est terminée\. Vous pouvez relire\./);
  assert.equal(await relire(t).isEnabled(),true);assert.equal((await t.calls('hosts')).length,partis);
  // Sans délai annoncé, aucun compte à rebours n’est inventé.
  await relire(t).click();await t.answer('hosts',refus('Trop de demandes (HTTP 429).','limited'));
  assert.doesNotMatch(await bandeau(t),/Nouvel essai/);assert.equal(await relire(t).isEnabled(),true);
  // Une autre lecture peut apprendre la limite. Le bandeau l’applique aussi.
  await go(page,'Depot');await t.click('#depotRefresh');
  await t.answer('catalog',{error:'Trop de demandes (HTTP 429).',closed:false,cause:'limited',retryAfter:30});
  assert.match(await bandeau(t),/dans (?:30|29) s\./);assert.equal(await relire(t).isDisabled(),true);
  await t.end()
 },

 // Au clavier, Entrée sur Relire puis encore Entrée : le bouton reprend sa place après
 // chaque échec et chaque attente, sauf si le technicien est parti ailleurs.
 async clavier(browser){
  const t=await start(browser,{clock:true}),{page}=t,entree=()=>page.keyboard.press('Enter');
  await go(page,'Postes');await t.click('#machineRefresh');await t.answer('hosts',refus(...REFUS[3].toReversed()));
  await relire(t).focus();await entree();await t.waiting('hosts');await page.clock.runFor(50);
  assert.equal(await relire(t).isDisabled(),true);
  await t.answer('hosts',refus('Trop de demandes (HTTP 429).','limited',5));await page.clock.runFor(50);
  assert.equal(await relire(t).isDisabled(),true);await page.clock.runFor(6000);
  assert.equal(await actif(t),'Relire');
  await entree();await t.waiting('hosts');await page.clock.runFor(50);await page.locator('#machineQuery').focus();
  await t.answer('hosts',refus(...REFUS[3].toReversed()));assert.equal(await actif(t),'machineQuery');
  await relire(t).focus();await entree();await t.answer('hosts',{ready:true,count:40,stamp:'12/10/2026 08:31:00'});
  await t.apply();await absent(t);assert.equal(await actif(t),'title');
  // Une lecture ratée écrite dans un écran suit la même règle.
  await go(page,'Requetes');await t.click('[data-query-op=report]');await page.fill('#q-argument','24');await t.click('#q-run');
  for(const suite of ['premier','second']){
   await t.answer('report',{error:'Le serveur WAPT ne répond pas.',closed:false,cause:'network'});
   if(suite==='premier')await page.locator('#q-empty').getByRole('button',{name:'Relire'}).focus();
   assert.equal(await actif(t),'Relire',suite);await entree();await t.waiting('report');await page.clock.runFor(50)
  }
  await t.end()
 },

 // Une session expirée laisse le relevé. Les envois et les préparations sont grisés, pas l’annuaire.
 async expiration(browser){
  const t=await start(browser,{clock:true}),{page}=t,avant=await preparer(t);
  await page.locator('#machineTable tbody td:nth-child(2) button').first().click();
  const cible=await page.inputValue('#target');assert.match(cible,/^pc-lab-0001/);
  await go(page,'Depot');await t.click('#depotRefresh');await t.answer('catalog',undefined,perdue);
  assert.deepEqual({...await etat(t),page:''},{...avant,page:''});assert.equal(await page.inputValue('#target'),cible);
  assert.match(await bandeau(t),/Session WAPT expirée \(HTTP 401\)\. Reconnectez-vous\. Constaté à 08:00\. Se reconnecter Ouvrir le diagnostic Fermer le relevé$/);
  assert.equal(await t.text('#barServer'),'Serveur Session fermée');assert.match(await t.text('#apiOpen'),/^Connexion WAPT/);
  await t.shot('coupure-session');
  const gris=q=>page.locator(q).first().evaluate(n=>[n.dataset.garde,n.getAttribute('aria-disabled'),n.title]);
  for(const [vue,q] of [['Reboot','#restart'],['Renommer','#rename'],['deploiement','#deploy-prepare'],['Lots','#waveBuild']]){
   await go(page,vue);assert.deepEqual(await gris(q),['stale','true',PERIME],q)
  }
  await page.locator('#waveBuild').dispatchEvent('click');assert.equal(await t.status(),PERIME);
  assert.equal((await t.calls('Waves')).length,0);
  for(const q of ['#openLogs','#hrsCreate','[data-job=OpenCache]'])assert.equal(await page.locator(q).first().getAttribute('aria-disabled'),null,q);
  // Une lecture du serveur demande une connexion. Fermer la fenêtre garde l’écran.
  await go(page,'Depot');await t.click('#depotRefresh');
  assert.equal(await page.evaluate(()=>$('apiDialog').open),true);assert.equal((await t.calls('catalog')).length,1);
  await page.keyboard.press('Escape');assert.equal((await etat(t)).hosts,40);
  await bouton(t,'Se reconnecter').click();
  assert.equal(await page.evaluate(()=>$('apiDialog').open),true);
  await t.click('#apiSaved');await absent(t);
  assert.equal(await page.inputValue('#target'),cible);assert.equal((await t.calls('ApiLogout')).length,0);
  assert.equal(await page.locator('#restart').getAttribute('data-garde'),null);
  await t.end()
 },

 // Fermer le relevé vide l’écran. Un autre compte ne voit jamais celui du précédent.
 async fermer(browser){
  const t=await start(browser,{clock:true}),{page}=t;await preparer(t);
  await t.click('#machineRefresh');await t.answer('hosts',undefined,perdue);
  await bouton(t,'Fermer le relevé').click();await absent(t);
  assert.equal((await etat(t)).hosts,undefined);assert.equal((await t.calls('ApiLogout')).length,1);
  assert.deepEqual([await t.status(),await actif(t)],['Relevé fermé.','title']);
  // L’historique des messages dit encore pourquoi.
  await t.click('#barBell');assert.match(await t.text('#barLog'),/Session WAPT expirée/);await t.click('#barClose');
  await t.click('#apiOpen');await t.click('#apiSaved');await page.waitForFunction(()=>wxSource.current()&&!locked());
  await preparer(t);await t.click('#machineRefresh');await t.answer('hosts',undefined,perdue);
  const vus=await page.evaluate(()=>{
   const vus=[];for(const e of ['wxClear','wxLogout','wxData'])addEventListener(e,()=>vus.push(e+' '+(wxSource.current()?.user||'rien')));
   const park=natif.park;natif.park=()=>({...park(),user:'renfort',revision:9});window.vus=vus;return vus
  });
  assert.deepEqual(vus,[]);
  await bouton(t,'Se reconnecter').click();await t.click('#apiSaved');await absent(t);
  assert.deepEqual(await page.evaluate(()=>window.vus),['wxLogout rien','wxClear rien','wxData renfort']);
  assert.deepEqual([(await etat(t)).checked,await page.inputValue('#machineQuery')],[0,'']);
  await t.end()
 },

 // L’actualisation automatique attend et le dit. Elle reprend après une relecture.
 async automatique(browser){
  const t=await start(browser,{clock:true}),{page}=t;
  await page.selectOption('#autoRefresh','5');
  await page.clock.runFor(301000);await t.waiting('hosts');
  await t.answer('hosts',refus('Le serveur WAPT ne répond pas.','network'));
  assert.match(await bandeau(t),/L’actualisation automatique attend aussi\./);
  await page.clock.runFor(1200000);
  assert.equal((await t.calls('hosts')).length,1);assert.equal(await page.inputValue('#autoRefresh'),'5');
  await relire(t).click();await t.answer('hosts',{ready:true,count:40,stamp:'12/10/2026 08:26:00'});await t.apply();
  await absent(t);await page.clock.runFor(301000);await t.waiting('hosts');
  assert.equal((await t.calls('hosts')).length,3);
  await t.end()
 },

 // Requêtes WAPT et suivi : l’échec reste écrit avec son heure, et un clic rejoue la même lecture.
 async lectures(browser){
  const t=await start(browser,{clock:true}),{page}=t;
  await go(page,'Requetes');await t.click('[data-query-op=report]');await page.fill('#q-argument','24');
  await t.click('#q-run');await t.answer('report',{error:'Le serveur WAPT ne répond pas.',closed:false,cause:'network'});
  assert.match(await t.text('#q-empty'),/^Le serveur WAPT ne répond pas\. Échec à 08:0\d\. Aucun nouvel essai automatique\. Relire Ouvrir le diagnostic$/);
  await t.shot('coupure-requete');
  await page.locator('#q-empty').getByRole('button',{name:'Relire'}).click();await t.waiting('report');
  assert.deepEqual((await t.calls('report')).map(q=>q.arg),['24','24']);
  await t.answer('report',{columns:['Nom'],values:[['PC-LAB-0001']],stamp:STAMP});
  await page.waitForFunction(()=>document.querySelectorAll('#q-rows tr').length===1);
  await t.click('#q-run');await t.answer('report',{error:'Trop de demandes (HTTP 429).',closed:false,cause:'limited',retryAfter:20});
  assert.match(await t.text('#q-error'),/Le résultat précédent reste affiché\. Échec à 08:0\d\..*dans (?:20|19) s\./);
  assert.equal(await page.locator('#q-rows tr').count(),1);
  assert.equal(await page.locator('#q-error').getByRole('button',{name:'Relire'}).isDisabled(),true);
  await page.clock.runFor(21000);assert.equal(await page.locator('#q-error').getByRole('button',{name:'Relire'}).isEnabled(),true);
  await page.locator('#q-error').getByRole('button',{name:'Ouvrir le diagnostic'}).click();
  await t.answer('LogsRead',{text:'Diagnostic fictif'});
  assert.deepEqual(await page.evaluate(()=>[$('apiDialog').open,$('logPane').open,$('logsText').value]),[true,true,'Diagnostic fictif']);
  await t.shot('coupure-diagnostic');await page.keyboard.press('Escape');
  // Actions à distance : le catalogue déjà lu reste, l’échec s’écrit au-dessous.
  await go(page,'deploiement');await t.click('#deploiement [data-deploy-op=install]');
  const charger=page.locator('#deploiement').getByRole('button',{name:'Charger le catalogue'}),echec=page.locator('#deploiement .cp-failure');
  await charger.click();await t.answer('catalog',{packages:[{name:'demo-outil',version:'1.0-1'}]});
  await page.waitForFunction(()=>/demo-outil/.test($('deploy-catalog').textContent));
  await charger.click();await t.answer('catalog',{error:'Le serveur WAPT ne répond pas.',closed:false,cause:'network'});
  assert.match((await echec.innerText()).replace(/\s+/g,' '),/^Le serveur WAPT ne répond pas\. Échec à .* Aucun nouvel essai automatique\. Relire Ouvrir le diagnostic$/);
  assert.match(await t.text('#deploy-catalog'),/demo-outil/);await echec.scrollIntoViewIfNeeded();await t.shot('coupure-catalogue');
  await echec.getByRole('button',{name:'Relire'}).click();await t.waiting('catalog');assert.equal(await echec.count(),0);
  await t.answer('catalog',{packages:[{name:'demo-suite',version:'2.0-1'}]});
  await page.waitForFunction(()=>/demo-suite/.test($('deploy-catalog').textContent));
  assert.equal((await t.calls('catalog')).length,3);assert.equal(await echec.count(),0);
  // Le suivi se met en pause au lieu de relancer toutes les dix secondes.
  await page.evaluate(()=>wxTracking.open([{...wxSource.current().hosts[0],package:''}]));
  await t.answer('tasks',{error:'Le serveur WAPT ne répond pas.',closed:false,cause:'network'});
  assert.match(await t.text('#trackStamp'),/ne répond pas\. Échec à /);assert.equal(await page.getAttribute('#trackPause','aria-pressed'),'true');
  await page.clock.runFor(120000);assert.equal((await t.calls('tasks')).length,1);
  await t.shot('coupure-suivi');
  await page.locator('#trackStamp').getByRole('button',{name:'Relire'}).click();await t.answer('tasks',undefined,perdue);
  assert.equal(await page.locator('#trackStamp').getByRole('button',{name:'Se reconnecter'}).isEnabled(),true);
  await page.clock.runFor(60000);await t.click('#trackPause');
  assert.match(await t.text('#trackStamp'),/^Le suivi demande une session WAPT\./);assert.equal((await t.calls('tasks')).length,2);
  await t.end()
 },

 // Un widget dont la lecture échoue garde ses données et explique l’échec sur place.
 async widget(browser){
  const pins=[{id:'24',title:'Rapport fictif',config:{type:'bar',group:'etat',value:'',metric:'count',period:'value',limit:10},server:'https://wapt.exemple.invalid',user:'technicien'}];
  const t=await start(browser,{pins}),carte=t.page.locator('[data-pin-id="24"]'),echec=carte.locator('.pw-trouble');
  await carte.getByRole('button',{name:'Charger'}).click();
  await t.answer('report',{columns:['etat'],values:[['OK'],['OK'],['ERROR']],stamp:STAMP});
  await t.page.waitForFunction(()=>/3 ligne/.test(document.querySelector('[data-pin-id="24"]').textContent));
  assert.equal((await echec.innerText()).trim(),'');
  await carte.locator('[data-pin-read="24"]').click();
  await t.answer('report',{error:'Le serveur WAPT ne répond pas.',closed:false,cause:'network'});
  assert.match((await echec.innerText()).replace(/\s+/g,' '),/^Le serveur WAPT ne répond pas\. Échec à .* Relire Ouvrir le diagnostic$/);
  assert.match(await carte.innerText(),/3 ligne/);await carte.scrollIntoViewIfNeeded();await t.shot('coupure-widget');
  await echec.getByRole('button',{name:'Relire'}).click();
  await t.answer('report',{columns:['etat'],values:[['OK']],stamp:STAMP});
  await t.page.waitForFunction(()=>/1 ligne/.test(document.querySelector('[data-pin-id="24"]').textContent));
  assert.equal((await echec.innerText()).trim(),'');
  await t.end()
 },

 // Coupée dans Rust, la fonction rend le comportement précédent : une expiration vide l’écran.
 async coupee(browser){
  const t=await start(browser,{style:{disabled:['keepScreen']}});await preparer(t);
  await t.click('#machineRefresh');
  await t.answer('hosts',undefined,{ok:false,closed:true,next:'connect',error:EXPIREE,data:undefined});
  assert.equal((await etat(t)).hosts,undefined);assert.equal(await t.page.locator('#wxCoupure').count(),0);
  await t.end()
 },

 // Sans session, l’en-tête garde un champ « Poste cible » lisible à toutes les largeurs.
 async entete(browser){
  const t=await start(browser),{page}=t;await go(page,'Postes');
  await t.click('#machineRefresh');await t.answer('hosts',undefined,perdue);
  for(const width of [1920,1440,1421,1420,1366,1281,1280,1024,900]){
   await page.setViewportSize({width,height:768});
   const large=await page.locator('#target').evaluate(n=>n.getBoundingClientRect().width);
   assert.ok(large>=130,width+' px : '+Math.round(large));
   if(width===1366)await t.shot('coupure-entete')
  }
  await t.end()
 },

 // Lecture seule et relevé périmé ensemble, clair et sombre, sur un petit écran.
 async petit(browser){
  for(const theme of ['light','dark']){
   const t=await start(browser,{theme,viewport:{width:900,height:600},style:{readOnly:true}}),{page}=t;
   await go(page,'Postes');await t.click('#machineRefresh');await t.answer('hosts',refus('Trop de demandes (HTTP 429).','limited',90));
   const boxes=await page.evaluate(()=>['#wxReadOnlyBar','#wxCoupure','main','#footer'].map(q=>{const r=document.querySelector(q).getBoundingClientRect();return [Math.round(r.top),Math.round(r.bottom),r.right<=innerWidth]}));
   for(const [i,[top,,fits]] of boxes.entries()){assert.equal(fits,true);if(i)assert.ok(top>=boxes[i-1][1]-1,JSON.stringify(boxes))}
   assert.ok(boxes[2][1]-boxes[2][0]>250,JSON.stringify(boxes));
   await page.evaluate(()=>new Promise(requestAnimationFrame));
   assert.match(await page.getAttribute('#restart','title'),/^Lecture seule activée/);
   await t.shot('coupure-petit-'+theme);await t.end()
  }
 }
};
(async()=>{
 const wanted=process.argv.slice(2),browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  for(const [name,run] of Object.entries(suites)){
   if(wanted.length&&!wanted.includes(name))continue;
   try{await run(browser)}catch(e){e.message=name+' · '+e.message;throw e}
   console.log('ok '+name)
  }
 }finally{await browser.close()}
 console.log('Coupure : écran gardé, envois retenus, délais respectés.')
})().catch(e=>{console.error(e);process.exitCode=1});
