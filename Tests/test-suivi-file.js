'use strict';
// File de l’agent dans la page assemblée : gel, points relus, annulation, en-têtes, lignes masquées,
// file inaccessible et petits écrans. Le natif est simulé, les postes et les paquets sont fictifs.
const assert=require('node:assert/strict'),{chromium}=require('playwright');
const {start}=require('./natif-lectures');
const UID='00000000-0000-4000-8000-000000000001',NOW=Date.parse('2026-10-12T08:00:00'),iso=ago=>new Date(NOW-ago*60000).toISOString().replace('Z','+00:00');
const task=(id,more={})=>({id,kind:'Installation',package:'demo-agenda',progress:40,created:iso(41),started:iso(40),finished:null,journal:{lines:['Installing demo-agenda 2.0-1'],omitted:3,truncated:false},...more});
const queue=(more={})=>({uuid:UID,running:task(81),pending:[task(82,{package:'demo-lecteur',progress:null,started:null,journal:null})],errors:[],done:[],cancelled:[],counts:{pending:1,errors:0,done:0,cancelled:0},truncated:false,...more});
const output=lines=>({lines,omitted:2,truncated:false}),packages=[
 {name:'demo-agenda',version:'2.0-1',status:'ERROR',date:iso(60),audit:'OK',installOutput:output(['Installing demo-agenda 2.0-1','exit code: 1618']),cause:{key:'busy',certain:true}},
 {name:'demo-lecteur',version:'1-0',status:'OK',date:iso(90),audit:'WARNING',auditDate:iso(30),auditOutput:output(['Audit: WARNING'])},
 {name:'demo-calcul',version:'3-0',status:'OK',date:iso(95),installOutput:{lines:[],omitted:4,truncated:false}}];
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  const t=await start(browser,{count:3,clock:true,viewport:{width:1366,height:900}}),{page}=t;
  const text=async id=>(await page.locator('#track'+id).innerText()).replace(/\s+/g,' ').trim(),calls=name=>t.calls(name);
  const prefs=detail=>page.evaluate(detail=>dispatchEvent(new CustomEvent('wxPrefs',{detail})),detail);
  const lire=async(file=queue())=>{await t.answer('tasks',file);await t.answer('tracking',{uuid:UID,packages});await page.waitForFunction(()=>!document.querySelector('#trackRefresh').disabled)};
  const ouvrir=pkg=>page.evaluate(pkg=>wxTracking.open([{uuid:wxSource.current().hosts[0].uuid,name:wxSource.current().hosts[0].name,package:pkg}]),pkg||'');
  const quitter=async()=>{await t.click('#trackClose');if(await page.locator('#confirmDialog[open]').count())await t.click('#approve');await page.locator('#trackDialog').waitFor({state:'hidden'})};

  await prefs({disabled:[],enabled:['cancelTask']});
  // Tâche commencée il y a quarante minutes : constat, type, contact, aucun geste de purge.
  assert(await ouvrir());await lire();
  const gel=await text('Stall');
  assert.match(await page.locator('#trackTarget option').first().innerText(),/PC-LAB-0001 · tâche en cours$/);
  assert.match(gel,/File gelée probable/);assert.match(gel,/en cours depuis 40 min/);assert.match(gel,/Type : Installation/);assert.match(gel,/Dernier contact du poste : \d/);
  assert.deepEqual(await page.locator('#trackStall button').allInnerTexts(),['Voir la tâche','Vérifier la file']);
  assert.doesNotMatch(await page.locator('#trackDialog').innerText(),/purge/i);
  await t.shot('suivi-gel');
  // La tâche reste atteignable même si un filtre la cachait.
  await page.locator('#trackStamp button',{hasText:'En attente'}).click();assert.doesNotMatch(await text('Tasks'),/#81/);
  await page.locator('#trackStall button',{hasText:'Voir la tâche'}).click();
  assert.match(await page.evaluate(()=>document.activeElement.textContent),/#81/);

  // En-têtes : comptes, heure, filtre au clic, et l’en-tête reste en vue pendant le défilement.
  assert.match(await text('Stamp'),/^Agent interrogé le .*En cours · 1 En attente · 1 En erreur · 0 Terminées · 0 Annulées · 0 Avertissements · 0/);
  assert.match(await text('Summary'),/^3 sur 3 lignes de paquets · lu (à|le) \d/);
  assert.deepEqual(await page.locator('#trackKinds button').allInnerTexts(),['Paquets · 3','Avertissements · 1','Erreurs · 1']);
  await page.locator('#trackKinds button',{hasText:'Erreurs'}).click();
  assert.match(await text('Logs'),/demo-agenda/);assert.doesNotMatch(await text('Logs'),/demo-lecteur|demo-calcul/);
  assert.equal(await page.locator('#trackKinds button',{hasText:'Erreurs'}).getAttribute('aria-pressed'),'true');
  await t.shot('suivi-erreur');
  await page.locator('#trackKinds button',{hasText:'Avertissements'}).click();assert.match(await text('Logs'),/demo-lecteur/);assert.doesNotMatch(await text('Logs'),/demo-agenda/);
  await page.locator('#trackKinds button',{hasText:'Paquets'}).click();
  // Un extrait entièrement masqué se dit tel quel.
  await page.locator('#trackLogs summary',{hasText:'demo-calcul'}).click();
  assert.match(await page.locator('#trackLogs details[open] .tr-install').last().innerText(),/Extrait présent, non publiable\. Son contenu reste inconnu\.[\s\S]*4 lignes masquées par sécurité · début /);
  await page.locator('#trackLogs summary',{hasText:'demo-calcul'}).click();
  // Une ligne masquée mène au détail de son paquet, avec son début et son âge.
  const masque=page.locator('#trackTasks details[open] .tr-hidden').first();assert.match((await masque.innerText()).replace(/\s+/g,' '),/3 lignes masquées par sécurité · début .*il y a 40 min/);
  await masque.getByRole('button',{name:'Voir le détail'}).click();assert.equal(await page.inputValue('#trackSearch'),'demo-agenda');

  // Diagnostic : aperçu d’abord, identifiant et adresse décochés, lignes masquées seulement comptées à l’écran.
  assert.equal((await calls('Copy')).length,0);
  await page.locator('#trackLogs details[open] .ec-digest').click();
  const apercu=()=>page.locator('#ecDigestText').innerText();
  assert.match(await apercu(),/^Poste : PC-LAB-0001\nPaquet : demo-agenda 2\.0-1\nÉtat : .*\nDate : .*\nCause probable : Autre installation en cours\nLignes reconnues :\n- Installing demo-agenda 2\.0-1\n- exit code: 1618$/);
  assert.deepEqual([await page.isChecked('#ecDigest-uuid'),await page.isChecked('#ecDigest-ip'),(await calls('Copy')).length],[false,false,0]);
  await t.shot('suivi-diagnostic');
  await page.check('#ecDigest-uuid');assert.match(await apercu(),new RegExp('UUID : '+UID));
  await page.uncheck('#ecDigest-uuid');await t.click('#ecDigestCopy');await page.locator('#ecDigest').waitFor({state:'hidden'});
  const copie=(await calls('Copy')).at(-1).text;assert.match(copie,/exit code: 1618/);assert.doesNotMatch(copie,/00000000|192\.0\.2|masqu/);
  // Sous une erreur, trois points à vérifier au plus, repliés, et aucune relance.
  const aide=page.locator('#trackLogs details[open] .ec-verify');assert.equal(await aide.evaluate(n=>n.open),false);await aide.locator('summary').click();
  assert.match(await aide.innerText(),/Relisez la file du poste avant toute nouvelle demande/);

  // Six points relus à la demande. Une lecture refusée laisse sa ligne inconnue.
  const avant=(await calls('Api')).length;
  await page.locator('#trackStall button',{hasText:'Vérifier la file'}).click();
  await t.answer('inventory',{uuid:UID,contact:iso(3),tree:{wapt:{reachable:'OK'}}});
  await t.answer('Service',{state:'Arrêté',mode:'Automatique'});
  await t.answer('tasks',queue());
  await t.answer('catalog',{},{ok:false,error:'Lecture refusée.'});
  await t.answer('Capabilities',{available:true,actions:['install']});
  await page.locator('#trackCheckList li').first().waitFor();
  assert.deepEqual((await page.locator('#trackCheckList li').allInnerTexts()).map(x=>x.replace(/\s+/g,' ')).slice(0,6),[
   'OK Poste joignable Joignable','OK Contact de moins de 24 heures Il y a 3 min','Non Service WAPT du poste Arrêté','OK File de l’agent Lue','Inconnu Paquet au catalogue · demo-agenda Non lu','OK Client WAPT de ce PC Prêt']);
  assert.match(await text('CheckList'),/Le service de l’agent est arrêté.*Ouvrir Service WAPT/);
  assert.equal((await calls('Api')).length,avant+3);
  await t.shot('suivi-points');
  // Un arrêt demandé n’enchaîne pas les lectures suivantes.
  const lus=(await calls('Service')).length;await t.click('#trackCheckRead');await t.waiting('inventory');
  await page.evaluate(()=>{const q=natif.waiting.find(q=>q.op==='inventory');wxReads.stop(q.rid)});
  await t.answer('inventory',{},{ok:false,error:'Lecture arrêtée.'});await page.locator('#trackCheckList li').first().waitFor();
  assert.equal((await calls('Service')).length,lus);assert.equal(await page.locator('#trackCheckList .tag',{hasText:'Inconnu'}).count(),6);
  // L’aide d’une ligne de paquet montre la file déjà ouverte. Une autre page demande d’abord un accord.
  await page.locator('#trackLogs summary',{hasText:'demo-agenda'}).first().evaluate(n=>{n.parentElement.open=true});
  const guide=page.locator('#trackLogs .ec-verify').first();await guide.evaluate(n=>{n.open=true});
  await guide.getByRole('button',{name:'Ouvrir la file du poste'}).click();assert(await page.isVisible('#trackDialog'));
  assert.equal(await page.evaluate(()=>document.activeElement.id),'trackQueueFold');
  await guide.getByRole('button',{name:'Ouvrir l’inventaire'}).click();assert.match(await page.innerText('#confirmText'),/continue sur le poste/);
  await t.click('#cancelConfirm');assert(await page.isVisible('#trackDialog'));

  // Annulation : un refus de la confirmation n’envoie rien, une réponse incertaine interdit tout nouvel envoi.
  const bouton=page.locator('#trackTasks details[data-ref^="task:81:"] .tr-cancel'),annuler=async()=>{await bouton.click();await t.waiting('cancelTask')};
  await annuler();let q=(await calls('cancelTask')).at(-1);assert.deepEqual([q.uuid,q.task,q.created,q.revision],[UID,81,iso(41),1]);
  await t.asked('cancelTask');await t.decide(false);await t.answer('cancelTask',{},{ok:false,error:'Annulée avant envoi.',decision:'cancelled',effect:'none'});
  assert(await bouton.isEnabled());assert.equal(await page.locator('.tr-cancel.tr-note').count(),0);
  await annuler();await t.answer('cancelTask',{},{ok:false,error:'Le serveur a refusé l’annulation.',effect:'refused'});assert(await bouton.isEnabled());
  await annuler();await t.answer('cancelTask',{},{ok:false,error:'Le serveur ne confirme pas la transmission.',effect:'uncertain'});await lire();
  assert.match(await bouton.innerText(),/Résultat inconnu.*ne sera pas renvoyée/);assert.equal(await page.locator('button.tr-cancel').count(),1,'La tâche en attente garde le sien');
  await t.shot('suivi-incertain');
  const n=(await calls('cancelTask')).length;await quitter();assert(await ouvrir());await lire();
  assert.match(await bouton.innerText(),/Résultat inconnu/);assert.equal((await calls('cancelTask')).length,n,'Rouvrir la fenêtre ne redonne pas le bouton');
  // Acceptée : la file relue tranche.
  const autre=page.locator('#trackTasks details[data-ref^="task:82:"]');await autre.locator('summary').click();await autre.locator('button.tr-cancel').click();
  await t.answer('cancelTask',{sent:true,verified:true,message:'Tâche n° 82 annulée. File relue.'});
  await lire(queue({pending:[],cancelled:[task(82,{package:'demo-lecteur'})],counts:{pending:0,errors:0,done:0,cancelled:1}}));
  assert.match(await text('Stamp'),/Annulées · 1/);
  // Coupée dans les réglages : le bouton part, et la page ne peut plus la demander.
  await prefs({disabled:[],enabled:[]});await t.click('#trackRefresh');await lire();assert.equal(await page.locator('button.tr-cancel').count(),0);
  await prefs({disabled:['queueStall','failureHelp'],enabled:[]});await t.click('#trackRefresh');await lire();
  assert(await page.isHidden('#trackStall'));assert(await page.isHidden('#trackCheck'));assert.equal(await page.locator('.ec-digest').count(),0);
  await prefs({disabled:[],enabled:[]});

  // Sans heure de poste sûre, deux lectures identiques à dix minutes d’écart suffisent.
  const nue=()=>queue({running:task(90,{started:'2026-10-12T07:59:00',created:'2026-10-12T07:59:00'})});
  await t.click('#trackRefresh');await lire(nue());assert(await page.isHidden('#trackStall'));await t.click('#trackPause');
  await page.clock.fastForward(11*60000);await t.click('#trackRefresh');await lire(nue());assert.match(await text('Stall'),/aucun progrès observé depuis 11 min/);

  // File muette : une action tout de suite, une carte orange après dix minutes.
  const muette=async()=>{await t.answer('tasks',{},{ok:false,error:'Agent muet.'});await t.answer('inventory',{uuid:UID,tree:{wapt:{status_updated_on:iso(5)}}});await t.answer('tracking',{uuid:UID,packages});await page.waitForFunction(()=>!document.querySelector('#trackRefresh').disabled)};
  await t.click('#trackRefresh');await muette();
  assert.match(await text('Stamp'),/File en direct inaccessible\..*Relire la file/);assert.equal(await page.locator('#trackStamp.tr-late').count(),0);
  await page.clock.fastForward(10*60000);await page.locator('#trackStamp button',{hasText:'Relire la file'}).click();await muette();
  assert.match(await text('Stamp'),/^Aucune lecture de la file n’a abouti depuis 10 min/);assert.equal(await page.locator('#trackStamp.tr-late').count(),1);
  await t.shot('suivi-muette');
  await page.locator('#trackStamp button',{hasText:'Relire la file'}).click();await lire(queue({running:null}));assert.equal(await page.locator('#trackStamp.tr-late').count(),0);
  await quitter();await t.end();

  // Sous 800 px de hauteur, les deux parties s’ouvrent repliées. Leur en-tête garde les comptes.
  for(const theme of ['light','dark']){
   const p=await start(browser,{count:3,clock:true,viewport:{width:900,height:600},theme}),lu=async id=>(await p.page.locator('#track'+id).innerText()).replace(/\s+/g,' ');
   await p.page.evaluate(theme=>{document.documentElement.dataset.theme=theme;const h=wxSource.current().hosts[0];wxTracking.open([{uuid:h.uuid,name:h.name}])},theme);
   await p.answer('tasks',queue());await p.answer('tracking',{uuid:UID,packages});await p.page.waitForFunction(()=>!document.querySelector('#trackRefresh').disabled);
   for(const part of ['Queue','Packages']){assert(await p.page.isHidden('#track'+part+'Part'));assert.equal(await p.page.getAttribute('#track'+part+'Fold','aria-expanded'),'false')}
   assert.match(await lu('Stamp'),/En erreur · 0/);assert.match(await lu('Kinds'),/Erreurs · 1/);assert(await p.page.isVisible('#trackStall'));
   await p.shot('suivi-replie-'+theme);
   await p.page.locator('#trackKinds button',{hasText:'Erreurs'}).click();assert(await p.page.isVisible('#trackPackagesPart'));assert.match(await lu('Logs'),/demo-agenda/);
   assert(await p.page.locator('#trackDialog').evaluate(n=>n.scrollWidth<=n.clientWidth));
   // L’en-tête reste collé en haut pendant le défilement.
   const place=await p.page.evaluate(()=>{const d=document.querySelector('#trackDialog');d.scrollTop=d.scrollHeight;return document.querySelector('#trackPackagesFold').getBoundingClientRect().top-d.getBoundingClientRect().top});
   assert(place>=0&&place<620,String(place));
   await p.page.setViewportSize({width:900,height:360});await p.page.click('#trackQueueFold');
   const colle=await p.page.evaluate(()=>{const d=document.querySelector('#trackDialog'),h=document.querySelector('#trackQueueFold').parentElement;d.scrollTop=0;const libre=h.getBoundingClientRect().top-d.getBoundingClientRect().top;d.scrollTop=libre+60;return [libre,d.scrollTop,h.getBoundingClientRect().top-d.getBoundingClientRect().top]});
   assert(colle[1]>colle[0]&&colle[2]>=0&&colle[2]<4,'En-tête collé : '+colle);await p.page.setViewportSize({width:900,height:600});await p.shot('suivi-deplie-'+theme);await p.end()
  }
  console.log('File de l’agent : gel, points relus, annulation, en-têtes, lignes masquées, file muette et petits écrans OK.')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
