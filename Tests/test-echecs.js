'use strict';
// Erreurs de paquets du parc dans la page assemblée, puis panneau « Que vérifier » après un envoi.
// Le natif est simulé : postes, paquets, journaux et solutions sont fictifs.
const assert=require('node:assert/strict'),{chromium}=require('playwright');
const {start}=require('./natif-lectures');
const uid=i=>'00000000-0000-4000-8000-'+String(i).padStart(12,'0'),nom=i=>'PC-LAB-'+String(i).padStart(4,'0');
const FAILED=40,rang=u=>Number(u.slice(-12));
// Quarante postes en erreur sur un paquet, trois causes : 22, 12 et 6 postes.
const cause=i=>i<=22?'busy':i<=34?'disk':'unknown',line={busy:'exit code: 1618',disk:'Not enough space',unknown:''};
const date=i=>'2026-10-'+String(1+i%9).padStart(2,'0')+'T10:00:00+00:00';
const causes=uuids=>({rows:uuids.map(u=>({uuid:u,package:'demo-agenda',version:'2.0-1',date:date(rang(u)),audit:'OK',cause:{key:cause(rang(u)),certain:rang(u)!==3},line:line[cause(rang(u))]})),failed:[],partial:[]});
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  const t=await start(browser,{count:200,viewport:{width:1366,height:768}}),{page}=t;
  const prefs=detail=>page.evaluate(detail=>dispatchEvent(new CustomEvent('wxPrefs',{detail})),detail);
  const lire=q=>page.locator(q).innerText().then(x=>x.replace(/\s+/g,' ').trim()),lignes=()=>page.locator('#ecPane [role=row],#ecPane tbody tr').count();
  const last=async name=>(await t.calls(name)).at(-1);
  // Ouvert directement, l’onglet laisse le journal de la page se lire, puis demande les solutions.
  await page.evaluate(()=>wxEchecs.open());await t.answer('Studio',{module:'Operations',revision:1,html:'<p>Journal fictif</p>'});await t.answer('Solutions',{revision:'r1',rows:[]});
  await page.locator('#ecTabs button',{hasText:'Opérations'}).click();assert.match(await lire('#Operations [data-studio]'),/Journal fictif/);
  await page.locator('#ecTabs button',{hasText:'Erreurs'}).click();
  assert(await page.isVisible('#ecPane'));assert(await page.isHidden('#Operations [data-studio]'));
  assert.equal((await t.calls('Api')).filter(q=>q.op.startsWith('fleet')).length,0,'Aucune lecture sans clic');

  // Deux lots de postes, puis les causes par vingt. Aucune action d’envoi n’est demandée.
  await t.click('#ecRead');await t.waiting('fleetErrors');
  const premier=await last('fleetErrors');assert.deepEqual([premier.arg.uuids.length,premier.arg.uuids[0]],[150,uid(1)]);
  await t.answer('fleetErrors',{rows:[{package:'demo-agenda',version:'2.0-1',uuids:Array.from({length:FAILED},(_,i)=>uid(i+1))}],stray:1,silent:0,truncated:false,source:'server'});
  await t.waiting('fleetErrors');assert.equal((await last('fleetErrors')).arg.uuids.length,50);
  await t.answer('fleetErrors',{rows:[],stray:0,silent:0,truncated:false,source:'server'});
  await t.waiting('fleetCauses');
  // Avant les journaux, la cause est dite non lue. Elle n’est pas devinée.
  assert.match(await lire('#ecPane'),/Journal non lu/);assert(await page.isVisible('#ecStop'));
  await t.answer('fleetCauses',causes((await last('fleetCauses')).arg.uuids));await t.waiting('fleetCauses');
  // Arrêt à mi-parcours : ce qui est lu reste, le reste se reprend.
  await t.click('#ecStop');const q=await page.evaluate(()=>natif.take('fleetCauses'));await page.evaluate(q=>natif.reply(q,{},{ok:false,error:'Lecture arrêtée.'}),q);
  await page.waitForFunction(()=>document.querySelector('#ecStop').hidden);
  assert.match(await lire('#ecNote'),/Lecture arrêtée\..*40 postes avec au moins un paquet en erreur, sur 200 postes lus/);
  assert.match(await lire('#ecRest'),/Lire les causes restantes · 20 postes/);assert.equal(await lire('#ecLimits'),'1 ligne écartée : poste ou paquet non reconnu');
  // Une note se tape pendant la lecture : la suite des causes ne prend ni le texte ni le curseur.
  await page.locator('#ecPane .tw-holder >> nth=0').getByRole('row').filter({hasText:'Autre installation'}).getByRole('button',{name:'Détail'}).click();
  await page.focus('#ecSolution');await page.keyboard.type('Avant');
  await t.click('#ecRest');await page.focus('#ecSolution');await t.answer('fleetCauses',causes((await t.calls('fleetCauses')).at(-1).arg.uuids));
  await page.waitForFunction(()=>document.querySelector('#ecStop').hidden);assert(await page.isHidden('#ecRest'));
  await page.keyboard.type(' après');assert.equal(await page.inputValue('#ecSolution'),'Avant après');await page.fill('#ecSolution','');
  const table=await lire('#ecPane .tw-holder >> nth=0');
  for(const attendu of [/Autre installation en cours \(à confirmer\) 22/,/Espace disque insuffisant 12/,/Cause non reconnue 6/])assert.match(table,attendu);
  assert.doesNotMatch(table,/Journal non lu/);
  await t.shot('erreurs-parc');

  // Détail : dates, exemple, vérifications, ouverture des seuls postes du groupe.
  await page.locator('#ecPane .tw-holder >> nth=0').getByRole('button',{name:'Détail'}).first().click();
  const detail=await lire('#ecDetail');assert.match(detail,/demo-agenda · Autre installation en cours/);assert.match(detail,/Dernière ligne reconnue sur PC-LAB-\d{4} exit code: 1618/);assert.match(detail,/Relisez la file du poste/);
  // Une solution se note par paquet et par cause, puis revient d’une ouverture à l’autre.
  await t.click('#ecSolutionSave');assert.equal((await t.calls('Solutions')).length,1,'Un texte vide ne part pas');
  await page.fill('#ecSolution','Attendre la fin de Windows Update.');await page.fill('#ecFind','agenda');
  assert.equal(await page.inputValue('#ecSolution'),'Attendre la fin de Windows Update.','Le filtre ne perd pas la saisie');
  await t.click('#ecSolutionSave');await t.waiting('Solutions');const note=await last('Solutions');
  assert.deepEqual([note.op,note.revision,note.row],['set','r1',{package:'demo-agenda',cause:'busy',text:'Attendre la fin de Windows Update.'}]);
  const gardee=[{package:'demo-agenda',cause:'busy',text:'Attendre la fin de Windows Update.',created:'2026-10-12',updated:'2026-10-12'}];
  await t.answer('Solutions',{revision:'r2',rows:gardee});
  assert.equal(await page.inputValue('#ecSolution'),gardee[0].text);assert(await page.isVisible('#ecSolutionDrop'));
  await t.shot('erreurs-detail');
  // Vérifier la file d’un poste ouvre le suivi de ce poste et de ce paquet, sans autre demande.
  await page.locator('#ecDetail').getByRole('button',{name:'Vérifier la file'}).first().click();await t.waiting('tasks');
  assert.equal(await page.inputValue('#trackSearch'),'demo-agenda');await t.answer('tasks',{uuid:uid(1),running:null,pending:[],errors:[],done:[],cancelled:[],counts:{pending:0,errors:0,done:0,cancelled:0}});
  await t.answer('tracking',{uuid:(await last('tracking')).arg,packages:[]});await t.click('#trackClose');
  await t.click('#ecOpen');assert.equal(await t.on(),'Postes');
  assert.match(await lire('#machineScope'),/demo-agenda · Autre installation en cours/);assert.equal(await page.evaluate(()=>wxPostes.selected().length),0,'Aucun poste coché');

  // Repli annoncé, poste non lu nommé et échec disparu compté à part.
  // La page Suivi des opérations relit son journal à chaque visite.
  await page.evaluate(()=>wxEchecs.open());await t.answer('Studio',{html:''});await t.click('#ecRead');
  await t.answer('fleetErrors',{rows:[{package:'demo-agenda',version:'',uuids:[uid(1),uid(2),uid(3)]}],stray:0,silent:4,truncated:true,source:'agent'});await t.answer('fleetErrors',{rows:[],source:'agent'});
  await t.answer('fleetCauses',{...causes([uid(1)]),failed:[uid(2)]});await page.waitForFunction(()=>document.querySelector('#ecStop').hidden);
  assert.match(await lire('#ecLimits'),/dernier relevé de chaque agent.*4 postes sans relevé d’erreurs : état inconnu.*coupée.*Journal non lu pour 1 poste.*1 échec absent du journal relu, non compté/);
  assert.match(await lire('#ecNote'),/^2 postes avec/);
  // Le journal qui n’a pas répondu se relit sans reprendre tout le parc.
  assert.match(await lire('#ecRest'),/1 poste$/);await t.click('#ecRest');await t.waiting('fleetCauses');
  assert.deepEqual((await last('fleetCauses')).arg.uuids,[uid(2)]);await t.answer('fleetCauses',{...causes([]),failed:[uid(2)]});
  await page.waitForFunction(()=>document.querySelector('#ecStop').hidden);assert(await page.isVisible('#ecRest'));
  // Un refus garde la dernière liste et la nomme. Rien n’est retenté.
  await t.click('#ecRead');await t.answer('fleetErrors',{},{ok:false,error:'Droits insuffisants (403).'});
  assert.match(await lire('#ecNote'),/Droits insuffisants.*2 postes avec/);assert.equal((await t.calls('fleetErrors')).length,5);
  await prefs({disabled:['packageErrors']});assert(await page.isHidden('#ecPane'));assert(await page.isHidden('#ecTabs'));
  assert.deepEqual(await page.evaluate(()=>wxEchecs.views(['erreurs'])),[]);await prefs({disabled:[]});
  assert.equal(await page.evaluate(()=>wxEchecs.views(['erreurs']).length),1);
  assert.deepEqual((await t.calls('Admin')),[]);await t.end();

  // Après un envoi : trois points selon le message, sans nouvel essai. Une demande retrouvée dans la file est dite reçue.
  const AUTH='Vérifiez la session WAPT, les ACL, les certificats et l’accès à la clé de signature.',NO_MATCH='Le serveur ne confirme pas une seule fiche avec cet UUID et ce nom DNS. Aucune action envoyée à ce poste.';
  for(const [status,detail,vues,theme] of [['failed',AUTH,['Ouvrir Client WAPT','Ouvrir Serveur','Ouvrir Postes'],'light'],['failed',NO_MATCH,['Ouvrir Postes','Ouvrir Serveur','Ouvrir Client WAPT'],'dark'],['unknown','Sans confirmation du serveur.',null,'light'],['unknown','Sans confirmation du serveur.',false,'light']]){
   const p=await start(browser,{count:4,page:'deploiement',viewport:{width:900,height:600},theme}),{page}=p;
   await page.evaluate(theme=>{document.documentElement.dataset.theme=theme;wxPostes.useBatch([0],wxSource.current().revision);show('deploiement')},theme);
   await p.click('#deploy-check');await p.answer('Capabilities',{available:true,version:'2.7.0',actions:['install']});
   await page.locator('[data-deploy-op=install]').click();await page.fill('#deploy-package','demo-agenda');await p.click('#deploy-prepare');
   await p.answer('Deploy',{token:'jeton',op:'install',package:'demo-agenda',count:1,question:'Installer demo-agenda sur 1 poste ?',targets:[{uuid:uid(1),name:nom(1),fqdn:nom(1).toLowerCase()+'.wxdemo.local'}]});
   await page.fill('#deploy-number','1');await p.click('#deploy-send');
   await p.answer('DeployConfirm',{op:'install',package:'demo-agenda',sent:0,failed:status==='failed'?1:0,unknown:status==='unknown'?1:0,skipped:0,message:'Envoi terminé.',rows:[{uuid:uid(1),name:nom(1),fqdn:nom(1).toLowerCase()+'.wxdemo.local',status,detail}]});
   // Le résultat s’affiche dans le Suivi, au-dessus de son journal.
   await p.answer('Studio',{module:'Operations',revision:1,html:'<p>Journal fictif</p>'});
   const aide=page.locator('#Operations .ec-verify');
   if(vues){
    assert.equal(await aide.evaluate(n=>n.open),false,'Replié');await aide.locator('summary').click();
    assert.deepEqual(await aide.locator('button').allInnerTexts(),vues);await p.shot('envoi-'+theme);
    await aide.locator('button').first().click();assert.equal(await p.on(),vues[0]==='Ouvrir Postes'?'Postes':'ClientWapt')
   }else{
    await p.waiting('tasks');const vide={uuid:uid(1),running:null,errors:[],done:[],cancelled:[],counts:{}},age=vues===false?-3600000:5000;
    await p.answer('tasks',{...vide,pending:[{id:12,kind:'Installation',package:'demo-agenda',created:new Date(Date.now()+age).toISOString()}]});
    const bilan=(await page.locator('#deploy-outcome').innerText()).replace(/\s+/g,' ');
    if(vues===false){assert.match(bilan,/n’a pas montré cette demande/);assert.doesNotMatch(bilan,/Reçue par le poste/)}
    else assert.match(bilan,/Reçue par le poste/)
   }
   assert.equal((await p.calls('DeployConfirm')).length,1);assert((await p.calls('tasks')).length<=1,'Une seule relecture');await p.end()
  }
  // La file d’un premier envoi, lue en retard, ne remplace pas le bilan du suivant.
  {const p=await start(browser,{count:4,page:'deploiement'}),{page}=p;
   await page.evaluate(()=>{wxPostes.useBatch([0],wxSource.current().revision);show('deploiement')});
   await p.click('#deploy-check');await p.answer('Capabilities',{available:true,version:'2.7.0',actions:['install']});
   await page.locator('[data-deploy-op=install]').click();
   const envoi=async(paquet,status)=>{
    await page.evaluate(()=>show('deploiement'));await page.fill('#deploy-package',paquet);await p.click('#deploy-prepare');
    await p.answer('Deploy',{token:'jeton',op:'install',package:paquet,count:1,question:'Installer '+paquet+' sur 1 poste ?',targets:[{uuid:uid(1),name:nom(1),fqdn:nom(1).toLowerCase()+'.wxdemo.local'}]});
    await page.fill('#deploy-number','1');await p.click('#deploy-send');
    await p.answer('DeployConfirm',{op:'install',package:paquet,sent:status==='sent'?1:0,failed:0,unknown:status==='unknown'?1:0,skipped:0,message:'Envoi terminé.',rows:[{uuid:uid(1),name:nom(1),fqdn:nom(1).toLowerCase()+'.wxdemo.local',status,detail:''}]});
    await p.answer('Studio',{module:'Operations',revision:1,html:'<p>Journal fictif</p>'})
   };
   await envoi('demo-agenda','unknown');await p.waiting('tasks');await envoi('demo-lecteur','sent');
   const bilan=async()=>(await page.locator('#deploy-outcome').innerText()).replace(/\s+/g,' ');
   assert.match(await bilan(),/Installer · demo-lecteur/);
   await p.answer('tasks',{uuid:uid(1),running:null,pending:[],errors:[],done:[],cancelled:[],counts:{}});
   assert.match(await bilan(),/Installer · demo-lecteur/);assert.doesNotMatch(await bilan(),/Installer · demo-agenda/);await p.end()}
  console.log('Erreurs du parc OK · 40 postes, trois causes, reprise, solutions, repli, panneau après envoi et file relue')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
