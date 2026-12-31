'use strict';
// Même geste sur dix postes au plus, depuis la sélection de Postes. Parc, états et sessions fictifs.
const {chromium}=require('playwright'),assert=require('node:assert/strict'),{start}=require('./natif-lectures.js');
const fqdn=n=>'pc-lab-'+String(n).padStart(4,'0')+'.wxdemo.local';
const AT=Date.parse('2026-10-12T08:01:00');
const running=n=>({name:fqdn(n),at:AT,state:'done',service:'Spooler',value:'Running',text:'En cours',ready:true,why:''});
const stopped=n=>({...running(n),value:'Stopped',text:'Arrêté'}),disabled=n=>({...stopped(n),ready:false,why:'Service désactivé. Son mode de démarrage est conservé.'});
const failed=(n,text,more={})=>({name:fqdn(n),at:AT,state:'failed',text,...more});
const done=n=>({name:fqdn(n),at:AT,state:'done',service:'Spooler',value:'Running',text:'Redémarrage confirmé'});
const skipped=n=>({name:fqdn(n),at:AT,state:'skipped',text:'Série arrêtée avant ce poste, qui n’a pas été touché.'});
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME,headless:true});
 try{
  // Rangs 2 à 5 : hors ligne, UUID partagé, identité incomplète, joignabilité inconnue.
  const codes={2:'offline',3:'ambiguous',4:'invalid',5:'unknown'};
  const t=await start(browser,{viewport:{width:1366,height:768},clock:true,codes}),{page}=t;
  const settle=()=>page.clock.runFor(120),rows=page.locator('#pn-serie .pn-list tbody tr');
  const cell=async(r,c)=>(await rows.nth(r).locator('td').nth(c).innerText()).replace(/\s+/g,' ').trim();
  const table=async()=>{const out=[];for(let i=0;i<await rows.count();i++)out.push(await cell(i,1));return out};
  const excluded=async()=>(await page.locator('#pn-serie .se-out li').allInnerTexts()).map(s=>s.replace(/\s+/g,' ').trim());
  const head=()=>t.text('#pn-serie .pn-body>.between strong');
  const check=async list=>{assert(await page.evaluate(list=>wxPostes.useBatch(list,wxSource.current().revision),list));await settle()};
  const open=async list=>{await page.evaluate(()=>show('Postes'));if(list)await check(list);await t.click('#machineSeries');await settle();assert.equal(await t.on(),'Toolbox')};
  const last=async name=>(await t.calls(name)).at(-1);
  const cut=async list=>{await page.evaluate(list=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:list}})),list);await settle()};
  const ask=async(list,down=[])=>{
   const names=l=>l.map(fqdn).join(', ')+'.';
   const q=await t.asked('SeriesRestart',{challenge:String(list.length),label:'Relancer un par un',
    question:'Relancer le service Impression sur '+list.length+' postes ? En marche, à redémarrer : '+names(list.filter(n=>!down.includes(n)))+(down.length?' Arrêté, à démarrer : '+names(down):''),
    effects:['Le service est relancé sur ces postes, un par un, puis relu.',...(down.length?['Là où il est arrêté, il est seulement démarré.']:[]),'La série s’arrête au premier échec.','Un travail en cours dans ce service peut s’interrompre.'],
    untouched:['Un poste dont l’état a changé depuis l’aperçu n’est pas touché.','Les postes écartés ne reçoivent rien.','Aucun redémarrage de Windows n’est demandé.','Le mode de démarrage du service n’est pas modifié.']});
   await settle();return q
  };
  await page.evaluate(()=>{window.gestes=[];addEventListener('wxWritten',e=>gestes.push(e.detail))});

  // --- Sans case cochée, rien n’est proposé ni envoyé.
  assert(!await page.locator('#machineSeries').isVisible());
  await page.evaluate(()=>wxPanneau.open('serie'));await settle();
  assert.equal(await head(),'Cochez d’abord des postes dans Postes.');
  assert(await page.isDisabled('#serieRead')&&await page.isDisabled('#serieRestart'));

  // --- Seize postes cochés : quatre douteux ou éteints et deux de trop, chacun nommé avec sa raison.
  await open(Array.from({length:16},(_,i)=>i));
  assert.equal(await head(),'10 postes retenus · 6 exclus');assert.equal(await rows.count(),10);
  assert.deepEqual(await excluded(),['Hors ligne · 1 '+fqdn(3),'UUID partagé · 1 '+fqdn(4),'Identité incomplète · 1 '+fqdn(5),'Joignabilité inconnue · 1 '+fqdn(6),'Au-delà de dix postes · 2 '+fqdn(15)+', '+fqdn(16)]);
  assert.match(await page.evaluate(()=>wxMessages.reason(document.querySelector('#serieRestart'))),/^Lisez d’abord l’état/);assert(await page.isDisabled('#serieRestart'));
  // Un poste mis de côté pour la session n’entre pas non plus dans une série.
  await page.evaluate(()=>{const h=wxSource.current().hosts[0];wxGestes.of('host',h).find(g=>g.id==='setAside').run(h)});await page.fill('#avAsideWhy','Direction');await t.click('#avAsideGo');
  const hold=(await last('SetAside')).uuids[0];await t.answer('SetAside',{aside:[{uuid:hold,name:'PC-LAB-0001',reason:'Direction'}]});await settle();
  assert((await excluded()).includes('Mis de côté pour la session · 1 '+fqdn(1)));assert.equal(await rows.count(),10);
  await page.evaluate(()=>{const h=wxSource.current().hosts[0];wxGestes.of('host',h).find(g=>g.id==='giveBack').run(h)});await settle();await t.answer('SetAside',{aside:[]});await settle();
  assert.equal((await excluded()).length,5);
  // Retirer un poste ne fait entrer aucun autre à sa place.
  await page.getByRole('button',{name:'Retirer '+fqdn(14)}).click();await settle();
  assert.equal(await head(),'9 postes retenus · 7 exclus');assert((await excluded()).includes('Retirés à la main · 1 '+fqdn(14)));
  // Rouvrir sans changer la sélection garde ce choix. Reprendre la sélection repart de Postes.
  await open();assert.equal(await rows.count(),9);
  await page.getByRole('button',{name:'Reprendre la sélection'}).click();await settle();assert.equal(await rows.count(),10);

  // --- L’aperçu : un état par poste, au fil de la lecture. Le reste de la fenêtre reste utilisable.
  await open([0,1,6,7,8,9]);const six=[1,2,7,8,9,10];
  await t.click('#serieRead');await settle();
  let q=await last('SeriesStates');
  assert.deepEqual([q.service,q.targets],['Spooler',six.map(n=>({name:fqdn(n)}))]);
  assert.deepEqual(await page.evaluate(()=>[document.getElementById('pn-serie').inert,document.getElementById('Toolbox').inert]),[true,false]);
  await t.progress('SeriesStates',{status:fqdn(7)+' : demande en cours…',stats:'3 / 6',canStop:true,rows:[running(1),disabled(2)]});await settle();
  assert.equal(await t.text('#pn-serie .actions>small'),'3 / 6 · '+fqdn(7)+' : demande en cours…');
  assert.match((await table()).join('|'),/^En cours Relu à 08:01:00\|Arrêté Service désactivé[^|]+\|Pas encore lu\|/);
  await t.answer('SeriesStates',{rows:[running(1),disabled(2),running(7),running(8),failed(9,'Accès refusé.'),stopped(10)],done:5,failed:1,skipped:0,message:'5 postes sur 6 traités, 1 en échec.'});await settle();
  assert.equal(await cell(4,1),'Échec Accès refusé.');assert.equal(await t.kind(),'warn');
  // Le service tombé d’une salle se relance aussi : il est démarré, et l’aperçu le distingue.
  assert.equal(await cell(5,1),'Arrêté Relu à 08:01:00, à démarrer');assert.equal(await page.locator('#pn-serie .tag.ok').count(),3);
  assert.equal(await t.text('#serieRestart'),'Relancer sur 4 postes…');assert.match(await t.text('#pn-serie'),/Rien ne partira vers les 2 autres postes\./);
  await t.shot('serie-apercu');

  // --- La question nomme les postes et demande leur nombre. Un nombre faux ne passe pas, annuler n’envoie rien.
  await t.click('#serieRestart');await settle();q=await ask([1,7,8,10],[10]);
  assert.deepEqual(q.targets,[1,7,8,10].map(n=>({name:fqdn(n),seen:n===10?'Stopped':'Running'})));assert.equal(q.service,'Spooler');
  assert.match(await t.text('#confirmGroupText'),/^Recopiez le nombre de postes$/i);
  await page.check('#confirmReviewed');assert(await page.isDisabled('#approve'));
  await page.fill('#confirmGroupInput','5');assert(await page.isDisabled('#approve'));
  await t.shot('serie-question');
  assert.equal((await t.decide(false)).approved,false);await settle();
  await t.answer('SeriesRestart',{},{ok:false,error:'Opération annulée.',effect:'none'});await settle();
  assert.equal(await t.text('#serieRestart'),'Relancer sur 4 postes…');assert.equal(await cell(0,1),'En cours Relu à 08:01:00');
  assert.deepEqual(await page.evaluate(()=>gestes),[]);

  // --- Échec au milieu : les suivants restent intacts, et chacun garde sa réponse.
  await t.click('#serieRestart');await settle();await ask([1,7,8,10],[10]);
  q=await t.decide(true,'4');await settle();assert.deepEqual([q.approved,q.challenge],[true,'4']);
  await t.progress('SeriesRestart',{status:fqdn(7)+' : demande en cours…',stats:'2 / 4',canStop:true,rows:[done(1)]});await settle();
  assert.match(await cell(0,1),/^Redémarrage confirmé Relu à/);assert.match(await cell(2,1),/^En cours/);
  await t.answer('SeriesRestart',{rows:[done(1),failed(7,'Service arrêté, redémarrage non confirmé.',{effect:'partial'}),skipped(8),skipped(10)],done:1,failed:1,skipped:2,message:'1 poste sur 4 traité, 1 en échec, 2 non touchés.',incomplete:true},{effect:'partial'});await settle();
  const after=await table();
  assert.match(after[0],/^Redémarrage confirmé/);assert.match(after[1],/^Arrêté/);assert.equal(after[2],'Échec Service arrêté, redémarrage non confirmé.');
  assert.match(after[3],/^Non touché Série arrêtée avant ce poste/);assert.match(after[5],/^Non touché/);
  // Rien ne repart sans relire. Le poste choisi en haut de la fenêtre n’a rien reçu.
  assert(await page.isDisabled('#serieRestart'));assert.equal((await t.calls('SeriesRestart')).length,2);
  assert.deepEqual(await page.evaluate(()=>gestes.map(g=>[g.target,g.ok,g.effect,g.name])),[[fqdn(1),true,'','Relance du service Impression'],[fqdn(7),false,'partial','Relance du service Impression']]);
  await t.shot('serie-echec');
  await page.getByRole('button',{name:'Garder les postes restants'}).click();await settle();
  assert.equal(await rows.count(),5);assert((await excluded()).includes('Déjà traités · 1 '+fqdn(1)));

  // --- Réponse perdue : résultat inconnu sur chaque poste demandé, aucun nouvel envoi.
  const two=[disabled(2),running(7),running(8),disabled(9),disabled(10)];
  await t.click('#serieRead');await t.answer('SeriesStates',{rows:two,done:5,failed:0,skipped:0,message:'5 postes sur 5 traités.'});await settle();
  await t.click('#serieRestart');await settle();await ask([7,8]);await t.decide(true,'2');await settle();
  await t.answer('SeriesRestart',{},{ok:false,error:'Réponse perdue.',effect:'uncertain'});await settle();
  assert.deepEqual([await cell(1,1),await cell(2,1)],Array(2).fill('Échec Résultat inconnu. Relisez l’état du service.'));assert.match(await cell(0,1),/^Arrêté/);
  assert.equal((await t.calls('SeriesRestart')).length,3);assert(await page.isDisabled('#serieRestart'));
  // Un poste refusé avant tout envoi n’a reçu aucun geste.
  await page.evaluate(()=>gestes.splice(0));
  await t.click('#serieRead');await t.answer('SeriesStates',{rows:two,done:5,failed:0,skipped:0,message:'5 postes sur 5 traités.'});await settle();
  await t.click('#serieRestart');await settle();await ask([7,8]);await t.decide(true,'2');await settle();
  await t.answer('SeriesRestart',{rows:[failed(7,'L’état a changé.',{effect:'none'}),skipped(8)],done:0,failed:1,skipped:1,message:'0 poste sur 2 traité, 1 en échec, 1 non touché.',incomplete:true},{effect:'none'});await settle();
  assert.equal(await cell(1,1),'Échec L’état a changé.');assert.deepEqual(await page.evaluate(()=>gestes),[]);
  await t.click('#serieRead');await t.answer('SeriesStates',{rows:[2,7,8,9,10].map(disabled),done:5,failed:0,skipped:0,message:'5 postes sur 5 traités.'});await settle();
  assert.equal(await page.evaluate(()=>wxMessages.reason(document.querySelector('#serieRestart'))),'Aucun service à relancer.');

  // --- Sessions : la même lecture sur chaque poste, sans aucun bouton d’envoi.
  await page.selectOption('#pn-serie select >> nth=0','sessions');await settle();
  assert.equal(await page.locator('#pn-serie [data-write]:visible').count(),0);assert.equal(await cell(0,1),'Pas encore lu');
  await t.click('#serieRead');q=await last('SeriesSessions');assert.deepEqual(Object.keys(q).sort(),['action','rid','target','targets']);
  await t.answer('SeriesSessions',{rows:[{name:fqdn(2),at:AT,state:'done',detail:true,sessions:[{user:'LABO\\demo2',place:'Écran du poste',state:'Active',disconnected:false},{user:'LABO\\demo7',place:'Bureau à distance',state:'Déconnectée',disconnected:true,left:2900}]},
   {name:fqdn(7),at:AT,state:'done',detail:true,sessions:[]},{name:fqdn(8),at:AT,state:'done',detail:false,warning:'Seules les personnes vues par Windows sont affichées.',sessions:[{user:'LABO\\demo8'}]},
   {name:fqdn(9),at:AT,state:'done',detail:false,warning:'Détail refusé.',sessions:[]},failed(10,'Accès refusé.')],done:4,failed:1,skipped:0,message:'4 postes sur 5 traités, 1 en échec.'});await settle();
  // Un poste qui refuse le détail ne se dit pas sans session.
  assert.deepEqual(await table(),['LABO\\demo2 · Écran du poste Active LABO\\demo7 · Bureau à distance Déconnectée depuis 2 jours','Aucune session ouverte','LABO\\demo8 Seules les personnes vues par Windows sont affichées.','Aucune personne vue par Windows Détail refusé.','Échec Accès refusé.']);
  await t.shot('serie-sessions');

  // --- Sélection en partie masquée : les postes cachés sont écartés et nommés.
  await page.evaluate(()=>show('Postes'));await check([0,1,6,7]);
  await page.fill('#machineQuery','PC-LAB-0007');await page.clock.runFor(500);
  await t.click('#machineSeries');await settle();
  assert.equal(await head(),'1 poste retenu · 3 exclus');assert.equal(await cell(0,0),fqdn(7));
  assert.deepEqual(await excluded(),['Masqués par un filtre · 3 '+[1,2,8].map(fqdn).join(', ')]);
  await t.shot('serie-masques');
  // Tous masqués : rien à lire, et les quatre postes restent nommés.
  await page.evaluate(()=>show('Postes'));await page.fill('#machineQuery','aucun-poste');await page.clock.runFor(500);
  await t.click('#machineSeries');await settle();
  assert.equal(await head(),'0 poste retenu · 4 exclus');assert.deepEqual(await excluded(),['Masqués par un filtre · 4 '+[1,2,7,8].map(fqdn).join(', ')]);
  assert(await page.isDisabled('#serieRead'));

  // --- Le clic droit le propose avec la sélection, jamais sur un poste seul. Le poste choisi ne change pas.
  await page.evaluate(()=>show('Postes'));await page.fill('#machineQuery','');await page.clock.runFor(500);await check([0,1]);
  const offered=i=>page.evaluate(i=>{const g=wxGestes.of('host',wxSource.current().hosts[i]).find(g=>g.id==='serie');return g?.group??null},i);
  assert.equal(await offered(0),'Sélection · 2 postes');assert.equal(await offered(4),null);
  const target=await page.inputValue('#target');
  await page.evaluate(()=>{const h=wxSource.current().hosts[0];wxGestes.of('host',h).find(g=>g.id==='serie').run(h)});await settle();
  assert.equal(await page.inputValue('#target'),target);assert.equal(await rows.count(),2);
  await check([0]);assert.equal(await offered(0),null);

  // --- Un relevé plus récent : la liste préparée ne sert plus, les réponses restent lisibles.
  await open([0,1]);await page.selectOption('#pn-serie select >> nth=0','service');
  await t.click('#serieRead');await t.answer('SeriesStates',{rows:[running(1),running(2)],done:2,failed:0,skipped:0,message:'2 postes sur 2 traités.'});await settle();
  assert(await page.isEnabled('#serieRestart'));
  await page.evaluate(()=>{wxSource.hosts(()=>{},true)});await t.waiting('hosts');
  await page.evaluate(()=>{const q=natif.take('hosts');natif.revision++;natif.reply(q,natif.park())});await settle();
  assert.match(await cell(0,1),/^En cours/);assert(await page.isDisabled('#serieRestart')&&await page.isDisabled('#serieRead'));
  assert.equal(await t.text('#pn-serie .pn-body .note.warning'),'Le relevé a changé. Reprenez la sélection.');

  // --- Fonctions coupées, puis lecture seule.
  await open([0,1]);
  await cut(['restartService']);assert(!(await page.locator('#pn-serie select >> nth=1').innerText()).includes('Agent WAPT'));
  await cut(['restartService','serviceChange']);assert.deepEqual(await page.locator('#pn-serie select >> nth=0').locator('option').allInnerTexts(),['Lire les sessions']);
  await cut(['sessions']);assert.deepEqual(await page.locator('#pn-serie select >> nth=0').locator('option').allInnerTexts(),['Relancer un service']);
  await cut(['series']);assert(!await page.locator('#machineSeries').isVisible()&&!await page.locator('#pn-serie').isVisible());assert.equal(await offered(0),null);
  await cut([]);await open([0,1]);await page.selectOption('#pn-serie select >> nth=0','service');
  await t.click('#serieRead');await t.answer('SeriesStates',{rows:[running(1),running(2)],done:2,failed:0,skipped:0,message:'2 postes sur 2 traités.'});await settle();
  await t.click('#wxReadOnly');await t.answer('ReadOnly',{on:true});await settle();const sent=(await t.calls('SeriesRestart')).length;
  await page.locator('#serieRestart').click({force:true});await settle();assert.equal((await t.calls('SeriesRestart')).length,sent);assert.match(await t.status(),/Lecture seule/);
  await page.evaluate(()=>send('ReadOnly',{on:false}));await t.answer('ReadOnly',{on:false});await settle();
  // Déconnexion : plus aucun poste retenu.
  await page.evaluate(()=>window.dispatchEvent(new Event('wxClear')));await settle();assert.equal(await rows.count(),0);
  await t.end();

  for(const [name,options] of [['serie-petit',{viewport:{width:900,height:600}}],['serie-sombre',{viewport:{width:1366,height:768},theme:'dark'}]]){
   const u=await start(browser,{...options,clock:true,codes});
   await u.page.evaluate(()=>{show('Postes');wxPostes.useBatch([0,1,2,6,7],wxSource.current().revision)});await u.page.clock.runFor(120);
   await u.shot(name+'-postes');
   await u.click('#machineSeries');await u.page.clock.runFor(120);await u.click('#serieRead');
   await u.answer('SeriesStates',{rows:[running(1),running(2),stopped(7),failed(8,'Accès refusé.')],done:3,failed:1,skipped:0,message:'3 postes sur 4 traités, 1 en échec.'});await u.page.clock.runFor(120);
   assert(await u.page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),'Défilement horizontal · '+name);
   await u.shot(name);await u.end()
  }
  console.log('Même geste sur dix postes : aperçu, nombre, arrêt au premier échec, exclusions · correct')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
