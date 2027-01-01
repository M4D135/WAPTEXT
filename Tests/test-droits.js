'use strict';
// Droits déclarés relus à la demande, leur lien avec le répertoire des opérations WAPT, et rôles de la 2.7.
// Moteur simulé, données fictives.
const assert=require('node:assert/strict'),{chromium}=require('playwright'),{start}=require('./natif-lectures.js');
const now=Date.now(),iso=(h=0)=>new Date(now-h*3600000).toISOString().slice(0,19)+'Z';
const TITLES={admin:'Administration',view:'Consultation du parc',run_report:'Exécution des rapports',edit_report:'Modification des rapports',manage_accounts:'Gestion de comptes',trigger_host_action:'Actions distantes sur les postes'};
const can=(states,at=iso(2),reread=false)=>({at,reread,
 rows:[['view','Consulter le parc',['view']],['accounts','Gérer les droits des comptes',['manage_accounts']],['images','Préparer un déploiement d’image',['wads_host_deploy','wads_admin']]]
  .map(([key,title,needs])=>({key,title,needs,state:needs.some(c=>states[c]==='yes')?'yes':'no'})),
 rights:['admin','view','run_report','edit_report','manage_accounts','trigger_host_action','wads_admin','wads_host_deploy'].map(code=>({code,title:TITLES[code]||code,state:states[code]||'no'}))});
const acl=rows=>({rows:rows.map(([code,status])=>({name:TITLES[code]+' · '+code,scope:'Aucun',status})),warning:'Instantané.'});
const settle=t=>t.page.evaluate(()=>new Promise(done=>setTimeout(done,40)));
const park=(t,more)=>t.page.evaluate(more=>dispatchEvent(new CustomEvent('wxData',{detail:{...wxSource.current(),...more}})),more);
const LOGIN={sessionCan:can({view:'yes',trigger_host_action:'scope'}),sessionAcl:acl([['view','Autorisé'],['run_report','Non accordé']])};
const ask=async t=>{await t.waiting('myRights')};
const answer=async(t,data,extra)=>{await t.answer('myRights',data,extra);await settle(t)};
const prefs=(t,...disabled)=>t.page.evaluate(d=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:d}})),disabled);

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME});
 try{
  let t=await start(browser,{page:'Parc',viewport:{width:1366,height:768}});const {page}=t;
  // --- 1. Comptes : liste datée, jamais présentée comme effective. Rien ne part sans un clic.
  await page.evaluate(()=>show('Compte'));await park(t,LOGIN);await settle(t);
  const box='#accessWaptRead',said=()=>t.text(box);
  assert.match(await said(),/Droits déclarés à la connexion, .*il y a 2 h/);assert.doesNotMatch(await page.innerText('#Compte'),/effectif/i);
  assert.equal((await t.calls('myRights')).length,0);
  // --- 2. Refus, route absente, réponse vide, panne : non relu, droits de la connexion gardés.
  const button=page.locator(box+' .rights-read');
  for(const [data,why] of [[{state:'denied',...LOGIN},/WAPT a refusé/],[{state:'absent',...LOGIN},/ne propose pas cette lecture/],[{state:'unreadable',...LOGIN},/aucun droit lisible/],
   [{error:'La requête WAPT a échoué (HTTP 500).',closed:false},/HTTP 500/]]){
   await button.focus();await page.keyboard.press('Enter');await ask(t);assert.equal(await button.isDisabled(),true);await answer(t,data);
   assert.match(await said(),why);assert.match(await said(),/Non relu/);assert.match(await said(),/à la connexion, .*il y a 2 h/);assert.match(await said(),/n’ont pas changé/);
   assert.equal(await button.isDisabled(),false);assert.equal(await page.locator('#accessWaptRights .ac-item').count(),2)
  }
  await t.shot('droits-comptes');
  // --- 3. Relecture réussie : date et liste changent partout, l’échec disparaît.
  const later={view:'yes',run_report:'yes',trigger_host_action:'scope'};
  await button.click();await ask(t);await answer(t,{state:'ok',sessionCan:can(later,iso(0),true),sessionAcl:acl([['view','Autorisé'],['run_report','Autorisé'],['edit_report','Non accordé']])});
  assert.match(await said(),/Droits déclarés, relus /);assert.doesNotMatch(await said(),/Non relu|à la connexion/);
  assert.equal(await page.locator('#accessWaptRights[open] .ac-item').count(),3);assert.equal(await page.locator('#accessWaptRights .rights-link').isVisible(),true);
  // --- 4. D’un droit refusé aux opérations du répertoire.
  await page.click('#accessWaptRights .rights-link');
  const rows=page.locator('#qbApiRows details'),count=()=>page.innerText('#qbApiCount');
  assert.deepEqual([await page.evaluate(()=>window.wxDroits.can.rights.length),await page.inputValue('#qbRight'),await page.inputValue('#qbMine')],[8,'edit_report','no']);
  assert.equal(await page.isVisible('#Requetes'),true);
  const expected=await page.evaluate(()=>wxApiCatalog.filter(e=>e.versions.includes('2.6.1')&&/edit_report/.test(e.rights)&&!/view|run_report/.test(e.rights)).length);
  assert.ok(expected>0);assert.equal(await rows.count(),expected);
  assert.match(await rows.first().locator('summary').innerText(),/Droit manquant/);
  await rows.first().locator('summary').click();assert.match(await rows.first().innerText(),/Il manque à votre compte · .*Modification des rapports \(edit_report\)/);
  assert.match(await page.innerText('#qbBasis'),/relus .*WAPT garde la décision.*Aucune opération ne part d’ici$/);
  await t.shot('droits-repertoire');
  // Les états : permis, partiel, à vérifier, absent de cette version. Chaque ligne en porte un seul.
  const of=(method,path)=>page.evaluate(([m,p])=>wxDroits.verdict(wxApiCatalog.find(e=>e.method===m&&e.path===p)).state,[method,path]);
  assert.deepEqual([await of('GET','/api/v3/usage_statistics'),await of('GET','/api/v3/reporting_exec'),await of('GET','/api/v3/licences'),await of('GET','/api/v3/connected_wol_relays'),
   await of('GET','/api/v3/get_user_acls'),await of('GET','/api/v3/user_infos'),await of('GET','/api/v3/hosts_for_package')],['yes','yes','no','scope','gone','check','check']);
  await page.selectOption('#qbRight','');const sizes=[];
  for(const kind of ['yes','no','check','gone']){await page.selectOption('#qbMine',kind);sizes.push(await rows.count())}
  assert.equal(sizes.reduce((a,b)=>a+b),250);assert.ok(sizes.every(n=>n>0));assert.equal(sizes[3],14);
  // Sur une 2.7, le droit de gérer les comptes suffit là où la 2.6.1 voulait l’administration.
  await park(t,{...LOGIN,serverVersion:'2.6.1.17765',sessionCan:can({manage_accounts:'yes'})});assert.equal(await of('GET','/api/v3/users_acls'),'no');
  await park(t,{...LOGIN,serverVersion:'2.7.0.19718',sessionCan:can({manage_accounts:'yes'})});assert.equal(await of('GET','/api/v3/users_acls'),'yes');
  // Une version que le répertoire ne connaît pas : rien n’est affirmé.
  await park(t,{...LOGIN,serverVersion:'2.8.0.1'});assert.equal(await of('GET','/api/v3/hosts'),'check');
  // --- 5. Page Serveur : même relecture, lien vers deux droits à la fois.
  await park(t,{...LOGIN,serverVersion:'2.6.1.17765'});await page.evaluate(()=>show('Serveur'));
  assert.match(await t.text('#sv-can [data-can=view]'),/Déclaré à la connexion, .*il y a 2 h/);
  await page.click('#sv-can .rights-read');await ask(t);await answer(t,{state:'denied',...LOGIN});assert.match(await t.text('#sv-can'),/Non relu WAPT a refusé/);
  await page.click('#sv-can [data-can=images] .rights-link');assert.equal(await page.inputValue('#qbRight'),'wads_host_deploy wads_admin');assert.ok(await rows.count()>5);
  assert.equal(await page.evaluate(()=>[...document.querySelectorAll('#qbApiRows code')].every(n=>/wads_(host_deploy|admin)/.test(wxApiCatalog.find(e=>e.method+' '+e.path===n.textContent).rights))),true);
  // --- 6. Une réponse d’une autre session ne remplace rien.
  await page.evaluate(()=>show('Compte'));await button.click();await ask(t);
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxClear')));await park(t,LOGIN);
  await answer(t,{state:'ok',sessionCan:can({admin:'yes'},iso(0),true),sessionAcl:acl([['admin','Autorisé']])});
  assert.match(await said(),/à la connexion/);assert.equal(await page.evaluate(()=>wxDroits.can.reread),false);
  // --- 7. Hors session, le répertoire reste utilisable et ne juge rien.
  await page.evaluate(()=>{dispatchEvent(new CustomEvent('wxClear'));wxOperations.open()});assert.equal(await rows.count(),250);assert.match(await page.innerText('#qbBasis'),/Connectez-vous à WAPT pour comparer/);
  assert.equal(await page.locator('#qbApiRows details[data-right=no],#qbApiRows details[data-right=yes]').count(),0);assert.ok(await page.locator('#qbApiRows details[data-right=check]').count()>0);
  // --- 8. Coupées, ni bouton, ni demande, ni comparaison.
  await park(t,LOGIN);await page.selectOption('#qbMine','no');await prefs(t,'rightsRead','rightsLink','waptRoles');
  assert.equal(await page.isVisible('#qbRights'),false);assert.equal(await rows.count(),250);assert.match(await page.innerText('#qbBasis'),/ne vérifie pas les droits/);
  const before=(await t.calls('myRights')).length;await page.evaluate(()=>{wxDroits.read();show('Compte')});assert.equal((await t.calls('myRights')).length,before);
  assert.equal(await button.isVisible(),false);await page.evaluate(()=>show('acl'));assert.equal(await page.isVisible('#acl-roles'),false);
  await page.evaluate(()=>send('Api',{op:'roles'}));assert.equal((await t.calls('roles')).length,0);
  await prefs(t,'acl');await page.evaluate(()=>send('Api',{op:'roles'}));assert.equal((await t.calls('roles')).length,0);await prefs(t);
  // --- 9. Rôles : lecture à la demande, au clavier. Aucun bouton d’écriture.
  await page.evaluate(()=>show('acl'));const roles='#acl-roles',text=()=>t.text(roles),load=page.locator(roles+' .between button');
  const FULL={state:'ok',entire:true,unnamed:1,mine:['equipe-nord','Techniciens@demo.invalid'],rows:[
   {name:'equipe-nord',level:'defined',until:null,rights:[{title:'Consultation du parc',scope:2},{title:'Exécution des rapports',scope:null}],accounts:2,mine:true,notes:[]},
   {name:'equipe-parc',level:'defined',until:null,rights:[],accounts:0,mine:false,notes:['Il porte le droit d’administration, que WAPT 2.7 ne transmet pas par un rôle.']},
   {name:'renfort',level:'expired',until:iso(2000).slice(0,10),rights:null,accounts:1,mine:false,notes:['Il a expiré : WAPT ne l’applique plus.']},
   {name:'<b>retiré</b>',level:'undefined',until:null,rights:null,accounts:1,mine:null,notes:['Un compte porte ce rôle, mais le serveur ne le définit pas.']}]};
  await load.focus();await page.keyboard.press('Enter');await t.waiting('roles');await t.answer('roles',FULL);await settle(t);
  const line=n=>page.locator(roles+' tbody tr').nth(n).innerText();
  assert.match(await text(),/Lecture seule/);assert.match(await text(),/Rôles de ma session : equipe-nord, Techniciens@demo\.invalid\./);
  assert.match(await line(0),/Reconnu[^]*Oui[^]*2[^]*Consultation du parc \(2 périmètres\), Exécution des rapports/);assert.match(await line(1),/Aucun[^]*ne transmet pas/);
  assert.match(await line(2),/Expiré[^]*Inconnus[^]*ne l’applique plus/);assert.match(await line(3),/<b>retiré<\/b>[^]*Non reconnu[^]*–/);
  assert.match(await text(),/1 rôle sans nom lisible/);assert.equal(await page.locator(roles+' [data-write]').count(),0);
  await page.locator(roles).scrollIntoViewIfNeeded();await t.shot('roles-1366');
  // Un échec garde la lecture précédente. Un refus la remplace et dit quel droit manque.
  await load.click();await t.waiting('roles');await t.answer('roles',{error:'La requête WAPT a échoué (HTTP 500).',closed:false});await settle(t);
  assert.match(await text(),/HTTP 500/);assert.match(await text(),/equipe-parc/);
  await load.click();await t.waiting('roles');await t.answer('roles',{state:'denied',mine:null,entire:false});await settle(t);
  assert.match(await text(),/WAPT a refusé la liste des rôles/);assert.match(await text(),/ma session : non communiqués par le serveur/);assert.doesNotMatch(await text(),/equipe-parc|HTTP 500/);
  await load.click();await t.waiting('roles');await t.answer('roles',{state:'old',rows:[],mine:[],entire:true});await settle(t);assert.match(await text(),/arrivent avec WAPT 2\.7/);assert.match(await text(),/aucun reçu à la connexion/);
  await load.click();await t.waiting('roles');await page.evaluate(()=>dispatchEvent(new CustomEvent('wxClear')));await t.answer('roles',FULL);await settle(t);assert.doesNotMatch(await text(),/equipe-nord/);
  await t.end();
  // --- 10. Petite fenêtre sombre : rien ne déborde.
  t=await start(browser,{page:'Parc',viewport:{width:900,height:600},theme:'dark'});await t.page.evaluate(()=>show('acl'));await park(t,LOGIN);
  await t.page.click(roles+' .between button');await t.waiting('roles');await t.answer('roles',FULL);await settle(t);
  const wide=s=>t.page.evaluate(s=>{const n=document.querySelector(s);return n.scrollWidth>n.clientWidth+1},s);
  await t.page.evaluate(()=>document.querySelector('#acl-roles').scrollIntoView());await t.shot('roles-900');assert.equal(await wide(roles),false);
  await t.page.evaluate(()=>wxOperations.open({codes:['admin'],mine:'no'}));await t.shot('repertoire-900');assert.equal(await wide('#qbDirectory'),false);
  await t.end();
  console.log('Droits déclarés OK · relecture, refus, répertoire WAPT et rôles 2.7')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
