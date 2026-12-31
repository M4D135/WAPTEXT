'use strict';
// Panneaux d’un poste : services, agent vu par WAPT, sessions, impressions, domaine, administrateurs, stratégies. Tout est fictif.
const {chromium}=require('playwright'),assert=require('node:assert/strict'),{start}=require('./natif-lectures.js');
const HOST='pc-lab-0001.wxdemo.local',OTHER='pc-lab-0002.wxdemo.local';
const NAMES={Spooler:'Impression',wuauserv:'Windows Update',BITS:'Transfert en arrière-plan',UsoSvc:'Orchestrateur de mises à jour',W32Time:'Horloge Windows'};
const service=(name,state,why='')=>({name,title:NAMES[name],state,stateLabel:{Running:'En cours',Stopped:'Arrêté','Start Pending':'Démarrage en cours'}[state],modeLabel:why?'Désactivé':'Automatique',
 steps:why?[]:state==='Running'?['restart','stop']:['start'],why});
const five=(changes={})=>Object.keys(NAMES).map(n=>service(n,...(changes[n]||['Running'])));
const KEY={id:3,user:'LABO\\demo1',logon:'20261012070000.000000+120'};
const SESSIONS=[
 {key:KEY,id:3,user:'LABO\\demo1',place:'Écran du poste',state:'Active',disconnected:false,opened:60,idle:4,left:null},
 {key:{...KEY,id:5,user:'LABO\\demo7'},id:5,user:'LABO\\demo7',place:'Bureau à distance',state:'Déconnectée',disconnected:true,opened:4400,idle:null,left:2900},
 {key:{...KEY,id:6,user:'LABO\\demo8'},id:6,user:'LABO\\demo8',place:'Bureau à distance',state:'Déconnectée',disconnected:true,opened:null,idle:null,left:30,why:'Heure d’ouverture non fournie par le poste.'}];
const TRUST={domain:'wxdemo.local',at:'12/10/2026 08:02',lines:[
 {key:'last',title:'Dernier échange avec le domaine',state:'ok',value:'Approbation valide',controller:'srv-demo1.wxdemo.local'},
 {key:'now',title:'Vérification à l’instant',state:'unknown',value:'Inconnu',detail:'Approbation : Accès refusé par le poste. (5)'}]};
const ADMINS={group:'Administrateurs',complete:false,warning:'Liste incomplète. Le poste n’a pas tout rendu.',at:'12/10/2026 08:03',members:[
 {name:'WXDEMO\\Admins du domaine',sid:'S-1-5-21-1-2-3-512',origin:'Compte du domaine',kind:'Groupe',builtin:false},
 {name:'PC-LAB-0002\\Support',sid:'S-1-5-21-9-9-9-500',origin:'Compte du poste',kind:'Compte',builtin:true}]};
const HIDDEN='1 travail non identifiable, absent de la liste.';
// Ce que l’agent a dit de ses paquets à son dernier contact.
const WAPT={reachable:'DISCONNECTED',wapt_version:'2.6.1.17567',host_status:'TO-UPGRADE',waptservice_port:8088,running_tasks_count:2,errors_count:1,upgrades_count:3,pending_install_count:4,pending_install_complete:true,pending_remove_count:0,last_operation_on:'2026-10-11T17:30:00'};
const JOB={printer:'Accueil laser',id:12,submitted:'20261012074500.000000+120'};
const JOBS=[{key:JOB,id:12,printer:'Accueil laser',owner:'demo1',state:'Plus de papier',stuck:true,sent:'12/10/2026 07:45',minutes:15,pages:12,printed:0,size:2097152},
 {key:{...JOB,id:13},id:13,printer:'Accueil laser',owner:'demo2',state:'En attente',stuck:false,sent:'12/10/2026 07:50',minutes:10,pages:null,printed:null,size:null}];
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME,headless:true});
 try{
  const t=await start(browser,{viewport:{width:1366,height:768},clock:true}),{page}=t;
  const settle=()=>page.clock.runFor(120),card=(id,q)=>t.text('#pn-'+id+' '+q),rows=id=>page.locator('#pn-'+id+' tbody tr');
  const cell=async(id,r,c)=>(await rows(id).nth(r).locator('td').nth(c).innerText()).replace(/\s+/g,' ').trim();
  const run=(id,name=HOST)=>page.evaluate(([id,name])=>{const h=wxSource.current().hosts.find(h=>h.fqdn===name);wxGestes.of('host',h).find(g=>g.id===id).run(h)},[id,name]);
  const offered=id=>page.evaluate(id=>{const h=wxSource.current().hosts[0];return wxGestes.of('host',h).some(g=>g.id===id)},id);
  const cut=async list=>{await page.evaluate(list=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:list}})),list);await settle()};
  // La question de Rust, puis la réponse de l’opérateur. Rend la demande partie.
  const decide=async(action,approve=true)=>{const q=await t.asked(action);await t.decide(approve);await settle();return q};

  // --- Services : depuis la fiche du poste, une seule demande, sans aucun paramètre libre.
  await page.evaluate(()=>show('Postes'));await run('services');await settle();
  assert.equal(await t.on(),'Toolbox');
  const first=(await t.calls('Services')).at(-1);
  assert.deepEqual(Object.keys(first).sort(),['action','rid','target']);assert.equal(first.target,HOST);
  await t.answer('Services',{services:five({BITS:['Stopped'],W32Time:['Stopped','Service désactivé.']})});await settle();
  assert.equal(await rows('services').count(),5);
  assert.deepEqual([await cell('services',0,0),await cell('services',0,1),await cell('services',0,3)],['Impression Spooler','En cours','Redémarrer… Arrêter…']);
  // Un service arrêté se démarre. Un service désactivé ne propose rien et dit pourquoi.
  assert.equal(await cell('services',2,3),'Démarrer…');assert.equal(await cell('services',4,3),'Service désactivé.');
  await t.shot('services');
  await rows('services').nth(0).getByRole('button',{name:'Redémarrer…'}).click();await settle();
  // L’état montré part avec la demande : Rust refuse s’il a changé.
  let q=await decide('ChangeService');
  assert.deepEqual([q.target,q.service,q.step,q.seen],[HOST,'Spooler','restart',{Spooler:'Running'}]);
  await t.answer('ChangeService',{message:'Impression en cours d’exécution.',services:five()});await settle();
  assert.equal(await cell('services',2,1),'En cours');assert.match(await card('services','.between small'),/^Lu à \d\d:\d\d/);
  // Réponse perdue : l’affichage est donné comme ancien, rien ne repart.
  await rows('services').nth(1).getByRole('button',{name:'Arrêter…'}).click();await settle();await decide('ChangeService');
  await t.answer('ChangeService',{},{ok:false,error:'Réponse perdue.',effect:'uncertain'});await settle();
  assert.match(await card('services','.between small'),/avant votre dernière action/);assert.equal((await t.calls('ChangeService')).length,2);
  // Annuler n’envoie rien et n’abîme pas la lecture.
  await t.click('[data-lire=services]');await t.answer('Services',{services:five()});await settle();
  await rows('services').nth(1).getByRole('button',{name:'Arrêter…'}).click();await settle();await decide('ChangeService',false);
  await t.answer('ChangeService',{},{ok:false,error:'Opération annulée.',effect:'none'});await settle();
  assert.match(await card('services','.between small'),/^Lu à \d\d:\d\d/);
  // Windows Update : les trois services ensemble, avec leurs trois états.
  const update=page.getByRole('button',{name:'Relancer Windows Update…'});
  await update.click();await settle();q=await decide('ChangeService');
  assert.deepEqual([q.service,q.step,q.seen],['WindowsUpdate','restart',{UsoSvc:'Running',wuauserv:'Running',BITS:'Running'}]);
  await t.answer('ChangeService',{message:'Trois services relancés.',services:five({wuauserv:['Start Pending','Service en cours de changement. Relisez dans un instant.']})});await settle();
  assert.equal(await update.isDisabled(),true);assert.match(await update.getAttribute('data-why'),/^Windows Update : Service en cours de changement/);
  await t.click('[data-lire=services]');await t.answer('Services',{services:five({wuauserv:['Stopped'],BITS:['Stopped'],UsoSvc:['Stopped']})});await settle();
  assert.match(await update.getAttribute('data-why'),/au repos/);

  // --- Agent vu par WAPT, à côté du service Windows.
  await page.evaluate(()=>show('Service'));await settle();
  const fact=n=>page.locator('#agentCard dd').nth(n).innerText().then(s=>s.replace(/\s+/g,' ').trim());
  // Avant toute lecture, le relevé déjà chargé, avec son heure. Une seule carte parle de l’agent dans cette vue.
  const RELEVE=/Relevé du parc · \d\d\/\d\d\/\d{4} \d\d:\d\d:\d\d$/;
  assert.equal(await fact(0),'– Pas encore lu');assert.match(await fact(1),/^Agent connecté au serveur Relevé du parc · /);
  for(const n of [1,2,3,4])assert.match(await fact(n),RELEVE);
  assert.equal(await fact(3).then(s=>s.split(' ')[0]),'2.6.1');assert.equal(await page.locator('#ivActivity').count(),0);
  await page.evaluate(()=>send('Service'));await t.answer('Service',{state:'En cours d’exécution',mode:'Automatique',path:'C:\\Program Files\\wapt\\waptservice.exe'});await settle();
  assert.match(await fact(0),/^En cours d’exécution Lu à \d\d:\d\d$/);assert.match(await fact(1),RELEVE);
  await t.click('#agentRead');await settle();
  q=(await t.calls('inventory')).at(-1);assert.deepEqual([q.action,q.op,q.arg],['Api','inventory','00000000-0000-4000-8000-000000000001']);
  await t.answer('inventory',{uuid:q.arg,contact:'2026-10-11T18:00:00',tree:{wapt:WAPT}});await settle();
  // Service en marche et agent muet : les deux réponses restent affichées, aucune ne corrige l’autre.
  assert.match(await fact(0),/^En cours d’exécution/);assert.match(await fact(1),/^Agent non connecté au serveur/);assert.match(await fact(2),/11\/10\/2026 18:00/);assert.match(await fact(3),/^2\.6\.1\.17567 Port 8088 · Lu à \d\d:\d\d$/);
  assert.match(await fact(4),/À mettre à jour 2 tâches en cours · 1 en erreur · 3 à mettre à jour · 4 à installer · 0 à retirer · Lu à \d\d:\d\d$/);
  assert.match(await fact(5),/^11\/10\/2026 17:30/);assert.equal(await page.locator('#agentCard dd').count(),6);
  await t.shot('agent');
  // Après une relance, la réponse de WAPT est donnée comme plus ancienne.
  await page.clock.runFor(1000);await page.evaluate(()=>send('RestartService'));await decide('RestartService');await t.answer('RestartService',{message:'Service relancé.'});await settle();
  assert.match(await fact(0),/Redémarrage confirmé/);assert.match(await fact(1),/avant la relance du service/);
  // Un refus certain n’a rien changé. Une relance interrompue a pu laisser le service arrêté : l’état lu avant ne vaut plus.
  const relaunch=async(error,effect)=>{await page.evaluate(()=>send('RestartService'));await decide('RestartService');await t.answer('RestartService',{},{ok:false,error,effect});await settle()};
  await relaunch('Accès refusé.','refused');assert.match(await fact(0),/^Redémarrage confirmé/);
  await relaunch('Service arrêté, redémarrage non confirmé.','partial');
  assert.equal(await fact(0),'– Relisez le service pour connaître son état');assert.equal(await t.text('#serviceState'),'À actualiser');
  // Un compte absent ou incomplet ne devient pas zéro.
  await t.click('#agentRead');await t.answer('inventory',{uuid:q.arg,contact:'',tree:{wapt:{host_status:'OK',pending_install_count:0,pending_install_complete:false,upgrades_count:0}}});await settle();
  assert.match(await fact(4),/OK 0 à mettre à jour · Lu à/);assert.equal(await page.locator('#agentCard dd').count(),5);
  // Un refus ne vaut pas un agent arrêté.
  await t.click('#agentRead');await t.answer('inventory',{},{ok:false,error:'Droit de lecture refusé.'});await settle();
  assert.match(await fact(1),/^Réponse WAPT inconnue Droit de lecture refusé\.$/);for(const n of [2,3,4])assert.match(await fact(n),RELEVE);
  assert.equal((await t.calls('Service')).length,1);
  // Changer de poste efface les deux réponses.
  await page.fill('#target',OTHER);await settle();assert.equal(await fact(0),'– Pas encore lu');assert.match(await fact(1),/^Agent connecté au serveur Relevé du parc/);
  await page.fill('#target','pc-inconnu');await settle();for(const n of [1,2,3,4])assert.equal(await fact(n),'– Pas encore lu');
  assert.equal(await page.isDisabled('#agentRead'),false);await page.fill('#target','');await settle();
  assert.equal(await page.isDisabled('#agentRead'),true);assert.match(await page.evaluate(()=>wxMessages.reason($('agentRead'))),/poste/i);
  await page.fill('#target',OTHER);await settle();

  // --- Sessions.
  await run('sessions',OTHER);await settle();await t.answer('Sessions',{detail:true,at:'12/10/2026 08:00',sessions:SESSIONS});await settle();
  assert.deepEqual([await cell('sessions',0,1),await cell('sessions',0,2),await cell('sessions',0,3),await cell('sessions',0,4)],['Écran du poste','Active','1 h','4 min']);
  // La session oubliée depuis deux jours ressort, celle d’une demi-heure non.
  assert.equal(await page.locator('#pn-sessions .tag.warn').count(),1);assert.equal(await cell('sessions',1,2),'Déconnectée depuis 2 jours');
  assert.equal(await cell('sessions',2,3),'–');
  // Sans heure d’ouverture, une session remplacée ne se verrait pas : ses deux gestes disent pourquoi ils sont grisés.
  assert.deepEqual(await rows('sessions').nth(2).locator('button').evaluateAll(n=>n.map(b=>[b.disabled,wxMessages.reason(b)])),Array(2).fill([true,'Heure d’ouverture non fournie par le poste.']));
  await t.shot('sessions');
  const area=page.locator('#pn-sessions textarea'),line=n=>rows('sessions').nth(n);
  // Au clavier : le message se rouvre, s’abandonne et s’envoie sans perdre la ligne.
  const at=()=>page.evaluate(()=>document.activeElement.closest('tr')?.rowIndex+' '+document.activeElement.textContent.trim());
  await line(0).getByRole('button',{name:'Écrire…'}).focus();await page.keyboard.press('Enter');assert.equal(await page.evaluate(()=>document.activeElement.tagName),'TEXTAREA');
  await page.keyboard.press('Tab');await page.keyboard.press('Tab');await page.keyboard.press('Enter');assert.equal(await area.isVisible(),false);assert.equal(await at(),'1 Écrire…');
  await line(0).getByRole('button',{name:'Écrire…'}).click();
  await page.locator('#pn-sessions').getByRole('button',{name:'Envoyer…'}).click();await settle();
  assert.equal((await t.calls('SessionMessage')).length,0);assert.match(await t.status(),/Écrivez d’abord/);
  await area.fill('Bonjour, pouvez-vous enregistrer ?');assert.equal(await card('sessions','.ps-message .between small'),'34 / 240');
  await t.shot('message');
  await page.locator('#pn-sessions').getByRole('button',{name:'Envoyer…'}).click();await settle();
  q=await decide('SessionMessage');assert.deepEqual([q.target,q.key,q.text],[OTHER,KEY,'Bonjour, pouvez-vous enregistrer ?']);
  // Un échec garde le texte tapé.
  await t.answer('SessionMessage',{},{ok:false,error:'Accès refusé.',effect:'none'});await settle();
  assert.equal(await area.inputValue(),'Bonjour, pouvez-vous enregistrer ?');
  await page.locator('#pn-sessions').getByRole('button',{name:'Envoyer…'}).click();await settle();await decide('SessionMessage');
  await t.answer('SessionMessage',{message:'Message affiché sur le poste.'});await settle();assert.equal(await area.isVisible(),false);assert.equal(await at(),'1 Écrire…');
  // Fermer une session, puis relire la liste. Une seule clé part.
  await line(1).getByRole('button',{name:'Fermer…'}).click();await settle();q=await decide('CloseSession');
  assert.deepEqual([q.key.id,q.key.user,q.text],[5,'LABO\\demo7',undefined]);
  const reads=(await t.calls('Sessions')).length;
  await t.answer('CloseSession',{message:'Session fermée.'});await settle();assert.equal((await t.calls('Sessions')).length,reads+1);
  // Lecture de repli : les personnes seules, aucun geste.
  await t.answer('Sessions',{detail:false,at:'12/10/2026 08:01',warning:'Détail refusé par le poste. Personnes connectées seulement.',sessions:[{user:'LABO\\demo1'}]});await settle();
  assert.equal(await rows('sessions').count(),1);assert.equal(await page.locator('#pn-sessions [data-write]').count(),0);assert.match(await card('sessions','.note'),/Détail refusé/);
  assert.equal(await t.status(),'1 personne vue par Windows.');
  await t.click('[data-lire=sessions]');await t.answer('Sessions',{detail:false,at:'',warning:'Détail refusé par le poste.',sessions:[]});await settle();
  assert.deepEqual([await t.status(),await t.kind()],['Aucune personne vue par Windows.','warn']);assert.equal(await card('sessions','.pn-body'),'Aucune personne vue par Windows.');

  // --- Impressions, depuis le diagnostic.
  const suites=async kind=>{await t.click('#at-diagnostic-tab');await t.click('[data-kind='+kind+']');await t.answer('Diagnostic',{text:'Relevé fictif.'});await settle();return page.locator('[data-suite]').evaluateAll(l=>l.map(n=>n.dataset.suite))};
  // Une horloge fausse ou une file bloquée mène au service en cause. Un geste coupé n’est pas proposé.
  assert.deepEqual([await suites('Horloge'),await suites('Batterie')],[['services'],[]]);
  await cut(['services']);assert.deepEqual(await suites('Impression'),['impressions']);await cut([]);assert.deepEqual(await suites('Impression'),['impressions','services']);
  await t.click('[data-suite=impressions]');await settle();
  await t.answer('PrintJobs',{jobs:JOBS,warning:HIDDEN});await settle();assert.deepEqual([await t.status(),await t.kind()],['2 travaux en file.','warn']);
  assert.deepEqual([await cell('impressions',0,0),await cell('impressions',0,2),await cell('impressions',0,3),await cell('impressions',0,4),await cell('impressions',0,5)],
   ['N° 12 Accueil laser','12/10/2026 07:45 il y a 15 min','Plus de papier','0 / 12','2 Mio']);
  assert.deepEqual([await cell('impressions',1,4),await cell('impressions',1,5)],['–','–']);
  assert.match(await card('impressions','.note'),/1 travail non identifiable, absent de la liste/);
  await t.shot('impressions');
  await rows('impressions').nth(0).getByRole('button',{name:'Supprimer…'}).click();await settle();q=await decide('DropPrintJob');
  assert.deepEqual(q.key,JOB);await t.answer('DropPrintJob',{message:'Travail 12 supprimé.'});await settle();
  await t.answer('PrintJobs',{jobs:[],warning:HIDDEN});await settle();
  // Une file partielle ne se dit pas vide.
  assert.deepEqual([await card('impressions','.pn-body'),await t.status(),await t.kind()],['Aucun travail identifiable en file.','Aucun travail identifiable en file.','warn']);
  await t.click('[data-lire=impressions]');await t.answer('PrintJobs',{jobs:[]});await settle();
  assert.deepEqual([await card('impressions','.pn-body'),await t.status(),await t.kind()],['Aucun travail en file.','Aucun travail en file.','ok']);

  // --- Approbation : deux constats séparés, aucun bouton d’envoi.
  await t.click('[data-panneau=approbation]');await t.answer('Trust',TRUST);await settle();
  const facts=await page.locator('#pn-approbation dd').allInnerTexts();
  assert.equal(facts[1].replace(/\s+/g,' '),'Approbation valide Contrôleur srv-demo1.wxdemo.local');assert.match(facts[2],/^–/);assert.match(facts[2],/Accès refusé/);
  assert.equal(await page.locator('#pn-approbation [data-write]').count(),0);
  await t.shot('approbation');
  // Aucune des deux réponses n’est exploitable : la barre le dit, sans coche verte.
  const DEAF='Aucune réponse exploitable du poste. L’approbation reste inconnue.';
  await t.click('[data-lire=approbation]');await t.answer('Trust',{...TRUST,warning:DEAF,lines:TRUST.lines.map(r=>({...r,controller:'',state:'unknown',value:'Inconnu',detail:'Refusé.'}))});await settle();
  assert.deepEqual([await card('approbation','.note'),await t.status(),await t.kind()],[DEAF,DEAF,'warn']);
  await t.click('[data-panneau=administrateurs]');await t.answer('Admins',ADMINS);await settle();
  assert.match(await card('administrateurs','.note'),/^Liste incomplète/);assert.deepEqual([await t.status(),await t.kind()],['2 membres lus. Liste incomplète.','warn']);
  assert.deepEqual([await cell('administrateurs',0,1),await cell('administrateurs',1,1),await cell('administrateurs',1,2)],['Compte du domaine','Compte du poste','Compte intégré de Windows']);
  assert.equal(await page.locator('#pn-administrateurs [data-write]').count(),0);
  await t.shot('administrateurs');

  // --- Stratégies : écarts à vérifier, puis demande et relecture.
  const policies={processed:'12/10/2026 07:30',errors:[],truncated:false,applied:[{guid:'a',name:'Demo Impression',order:1,enforced:false}],skipped:[{guid:'b',name:'Demo Bureau',why:'Écartée par le filtre WMI'}],
   links:{at:'12/10/2026 08:04',partial:false,rows:[{name:'Demo Impression',applied:true,link:'Lien direct actif',gap:false,note:''},{name:'Demo Énergie',applied:false,link:'Héritage possible',gap:true,note:'Liée, mais absente du dernier traitement.'}]}};
  await t.click('[data-panneau=strategies]');await t.answer('Policies',policies);await settle();
  assert.match(await card('strategies','.pn-facts'),/Dernier traitement 12\/10\/2026 07:30.*1 écart à vérifier/i);
  assert.match(await card('strategies','.pn-body'),/Demo Énergie Non appliquée Héritage possible/);
  await t.shot('strategies');
  const ask=page.locator('#pn-strategies').getByRole('button',{name:'Demander un traitement…'});
  await ask.click();await settle();q=await decide('RefreshPolicies');
  assert.deepEqual(Object.keys(q).sort(),['action','rid','target']);
  const PENDING='Demande acceptée. Aucun nouveau traitement observé en 90 secondes.';
  await t.answer('RefreshPolicies',{verified:false,message:PENDING});await settle();
  // Le poste est relu une fois. La demande n’est pas répétée, et la relecture n’efface pas son résultat.
  await t.answer('Policies',{...policies,links:{unavailable:'Lecture de l’annuaire refusée.'}});await settle();
  assert.equal((await t.calls('RefreshPolicies')).length,1);
  assert.deepEqual([await card('strategies','.note.warning >> nth=0'),await t.status(),await t.kind()],[PENDING,PENDING,'warn']);
  assert.match(await card('strategies','.note.warning >> nth=1'),/Liens de l’annuaire non lus\. Lecture de l’annuaire refusée\./);
  assert.match(await card('strategies','.pn-facts'),/Écarts avec l’annuaire –/i);
  // Une lecture demandée ensuite repart sans cette réponse. Ce qui n’a pas été lu se dit aussi dans la barre.
  await t.click('[data-lire=strategies]');await t.answer('Policies',{...policies,links:{unavailable:'Lecture de l’annuaire refusée.'}});await settle();
  assert.equal(await page.locator('#pn-strategies .note:visible').count(),1);assert.equal(await t.status(),'1 stratégie appliquée. Liens de l’annuaire non lus.');
  await t.click('[data-lire=strategies]');await t.answer('Policies',policies);await settle();assert.equal(await t.status(),'1 stratégie appliquée. 1 écart à vérifier.');
  // Sans trace de traitement, une liste vide ne dit pas « aucune stratégie » et rien ne se compare.
  await t.click('[data-lire=strategies]');
  await t.answer('Policies',{processed:null,errors:[],truncated:false,applied:[],skipped:[],warning:'Le poste ne garde la trace d’aucun traitement. Rien ne dit quelles stratégies s’y appliquent.',links:{at:'12/10/2026 08:06',unavailable:'Rien à comparer.'}});await settle();
  assert.match(await card('strategies','.pn-facts'),/^Dernier traitement – selon le poste Appliquées – Écarts avec l’annuaire – Rien à comparer$/i);
  assert.equal(await page.locator('#pn-strategies .note:visible').count(),1);assert(!(await card('strategies','.pn-body')).includes('Aucune stratégie'));assert.equal(await t.kind(),'warn');
  await t.shot('strategies-sans-trace');

  // --- Interrupteurs et lecture seule.
  await cut(['serviceChange','sessionActions','printDrop','policyRefresh']);
  assert.equal(await ask.isVisible(),false);
  await run('services',OTHER);await settle();await t.answer('Services',{services:five()});await settle();
  assert.equal(await page.locator('#pn-services [data-write]:visible').count(),0);
  await cut(['services','sessions','printJobs','trust','localAdmins','appliedPolicies','agentCheck']);
  for(const id of ['services','sessions','impressions','approbation','administrateurs','strategies','agentCheck'])assert.equal(await offered(id),false,id);
  await page.evaluate(()=>show('Service'));assert.equal(await page.isVisible('#agentCard'),false);
  // La carte coupée rend sa place à celle du relevé.
  assert.equal(await page.isVisible('#Service #ivActivityRead'),true);
  await cut([]);
  assert.equal(await offered('services'),true);
  await t.click('#wxReadOnly');await t.answer('ReadOnly',{on:true});await settle();
  await run('sessions',OTHER);await t.click('[data-lire=sessions]');await t.answer('Sessions',{detail:true,at:'',sessions:SESSIONS});await settle();
  assert.equal(await page.locator('#pn-sessions tbody [data-write]').first().isDisabled(),true);
  // Session fermée pendant une lecture : le relevé reste, périmé, et la carte dit pourquoi.
  const gone='Session WAPT expirée (HTTP 401). Reconnectez-vous.';
  await run('agentCheck',OTHER);await t.answer('inventory',{},{ok:false,closed:true,error:gone,stale:{stamp:'12/10/2026 07:58:00',reason:gone,open:false,cause:'session'}});await settle();
  assert.equal(await fact(1),'Réponse WAPT inconnue '+gone);assert.match(await t.text('#wxCoupure'),/^Relevé périmé\. /);
  await t.end();

  // --- Petite fenêtre et thème sombre, même contenu.
  for(const [size,theme] of [[{width:900,height:600},'light'],[{width:1366,height:768},'dark']]){
   const u=await start(browser,{viewport:size,theme,clock:true}),p=u.page,name=theme==='dark'?'sombre':'petit';
   const go=async(id,action,data)=>{await p.evaluate(id=>{const h=wxSource.current().hosts[0];wxGestes.of('host',h).find(g=>g.id===id).run(h)},id);await p.clock.runFor(120);await u.answer(action,data);await p.clock.runFor(120);await u.shot(id+'-'+name)};
   await go('services','Services',{services:five({BITS:['Stopped']})});
   await go('sessions','Sessions',{detail:true,at:'',sessions:SESSIONS});
   await go('impressions','PrintJobs',{jobs:JOBS,warning:HIDDEN});
   await go('approbation','Trust',TRUST);
   await go('administrateurs','Admins',ADMINS);
   await go('strategies','Policies',policies);
   assert.equal(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
   await go('agentCheck','inventory',{uuid:'00000000-0000-4000-8000-000000000001',contact:'2026-10-11T18:00:00',tree:{wapt:WAPT}});
   assert.equal(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
   // La réponse se lit sans défiler.
   const seen=await p.locator('#agentCard .pn-facts').boundingBox(),floor=(await p.locator('footer').first().boundingBox()).y;assert(seen.y>0&&seen.y+seen.height<=floor,'réponse sous le pli '+JSON.stringify([seen,floor]));
   await u.end()
  }
  console.log('OK : services, agent, sessions, impressions, approbation, administrateurs et stratégies d’un poste')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
