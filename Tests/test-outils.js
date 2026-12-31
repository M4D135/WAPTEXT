'use strict';
// Panneaux d’un poste : contrôle rapide, protection, profils, plantages, aide à distance, réveil, recherche
// Windows Update et retrait d’une fiche. Tout est fictif, aucune demande ne sort de la page.
const {chromium}=require('playwright'),assert=require('node:assert/strict'),{start}=require('./natif-lectures.js');
const A='pc-lab-0001.wxdemo.local',B='pc-lab-0002.wxdemo.local',UUID='00000000-0000-4000-8000-000000000001',NOW=Date.parse('2026-10-12T08:00:00');
const TITLES={ping:'Réponse au ping',service:'Service WAPT',disks:'Disques',memory:'Mémoire',clock:'Horloge',boot:'Dernier démarrage'};
const TEXTS={ping:'192.0.2.10 · 3 ms',service:'Démarré · Automatique',disks:'C: 120,4 Gio libres sur 237,9',memory:'9,1 Gio libres sur 15,8 (57 %)',clock:'2 s de retard sur ce PC',boot:'10/10/2026 07:41 · il y a 2 jours'};
const check=(over={},at=NOW)=>({maker:'Exemple',model:'Portable 14',rows:Object.keys(TITLES).map((key,i)=>({key,title:TITLES[key],state:'ok',text:TEXTS[key],at:at+i*1000,
 values:{disks:{'C:':120.4},memory:{libre:9.1},boot:{'démarrage':1791603660}}[key]||{},...over[key]}))});
const LOST={state:'unknown',text:'Accès WMI refusé',values:{}};
// Une réponse de chaque lecture, reprise plus bas pour les trois tailles d’écran.
const PROTECTION={at:'08:01',unread:2,lines:[{key:'defender',title:'Antivirus Windows',state:'ok',value:'Actif',detail:'Protection en temps réel active'},{key:'signatures',title:'Signatures',state:'warn',value:'Il y a 9 jours',detail:''},
 {key:'encryption',title:'Chiffrement',state:'unknown',value:'C: état inconnu',detail:'Autres volumes : D: non protégé.'},{key:'firewall',title:'Pare-feu',state:'bad',value:'Coupé sur le réseau public',detail:''},{key:'remote',title:'Bureau à distance',state:'unknown',value:'Inconnu',detail:'Accès refusé.'}]},
 PROFILES={total:5,loaded:1,temporary:1,damaged:0,old:1,limit:90,rows:[{name:'demo.ancien',used:NOW-200*86400000,days:200,old:true},{name:'demo.actif',loaded:true,used:NOW},{name:'demo.ferme',loaded:false,used:NOW-3*86400000},{name:'demo.inconnu',used:null},{name:'TEMP',temporary:true,used:NOW-86400000}]},
 CRASHES={days:7,total:4,rows:[{name:'exemple.exe',kind:'crash',count:3,last:NOW-3600000,version:'1.2.0',module:'demo.dll'},{name:'outil.exe',kind:'hang',count:1,last:NOW-86400000,version:'',module:''}]},
 UPDATES={uuid:UUID,packages:[{name:'Correctif de démonstration',version:'KB0000001',status:'PENDING'},{name:'Autre correctif',version:'KB0000002',status:'OK'}]};

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME,headless:true});
 try{
  const t=await start(browser,{viewport:{width:1366,height:768},clock:true}),{page}=t;
  const settle=()=>page.clock.runFor(150),card=id=>t.text('#pn-'+id),rows=id=>page.locator('#pn-'+id+' tbody tr').evaluateAll(n=>n.map(r=>[...r.children].map(c=>c.innerText.replace(/\s+/g,' ').trim())));
  const open=(id,name)=>page.evaluate(([id,name])=>wxPanneau.open(id,wxSource.current().hosts.find(h=>h.fqdn===name)),[id,name]);
  const grid=()=>page.locator('.pn-grid button:not([hidden])').allInnerTexts();
  const last=name=>t.calls(name).then(c=>c.at(-1));

  // Le registre porte chaque geste. Quatre seulement entrent dans le menu court.
  const gestures=await page.evaluate(()=>wxGestes.of('host',wxSource.current().hosts[0]).filter(g=>wxPanneau.panels().includes(g.id)).map(g=>[g.id,g.menu]));
  assert.deepEqual(gestures.filter(g=>g[1]).map(g=>g[0]),['quickCheck','remoteDesktop','services','sessions']);

  // Au clavier : ouvrir un panneau y laisse le curseur, même après la lecture. Tabulation mène à son premier bouton.
  const focus=()=>page.evaluate(()=>{const n=document.activeElement;return n.dataset.lire||n.id||n.tagName}),panels=await page.evaluate(()=>wxPanneau.panels());
  await page.evaluate(name=>{wxSource.selectTarget(wxSource.current().hosts.find(h=>h.fqdn===name));show('Toolbox')},A);await page.focus('#at-poste-tab');await page.keyboard.press('Enter');await settle();
  await page.focus('[data-panneau=crashes]');await page.keyboard.press('Enter');await settle();await t.answer('Crashes',{days:7,total:0,rows:[]});await settle();
  assert.equal(await focus(),'pn-crashes-titre');await page.keyboard.press('Tab');assert.equal(await focus(),'crashes');

  // Contrôle rapide : six lignes datées, dans un ordre fixe. Un refus reste inconnu.
  await open('quickCheck',A);await settle();
  assert.deepEqual(await last('QuickCheck').then(q=>[q.target,Object.keys(q).sort().join()]),[A,'action,rid,target']);
  await t.answer('QuickCheck',check({clock:LOST,service:{state:'bad',text:'Arrêté · Automatique'}}));await settle();
  let lines=await rows('quickCheck');
  assert.deepEqual(lines.map(r=>r[0]),Object.values(TITLES));
  assert.deepEqual(lines.map(r=>r[1]),['Bon','En défaut','Bon','Bon','Inconnu','Bon']);
  assert.match(lines[0][2],/^192\.0\.2\.10 · 3 ms 0?8:00$/);assert.match(lines[4][2],/Accès WMI refusé/);
  assert.match(await card('quickCheck'),/En défaut : Service WAPT/);assert.match(await t.status(),/En défaut : Service WAPT/);
  await t.shot('controle-1');

  // Refaire garde la lecture précédente à côté et marque ce qui a changé.
  await t.click('[data-lire=quickCheck]');
  await t.answer('QuickCheck',check({disks:{text:'C: 100 Gio libres sur 237,9',values:{'C:':100}}},NOW+60000));await settle();
  lines=await rows('quickCheck');
  assert.deepEqual(await page.locator('#pn-quickCheck thead th').allInnerTexts(),['Contrôle','État','Résultat','Lecture précédente','Changement']);
  assert.deepEqual(lines.map(r=>r[4]),['–','en défaut → bon','C: −20,4 Gio','–','Lue cette fois','–']);
  assert.match(await card('quickCheck'),/1 amélioration · 1 valeur changée · 1 ligne lue une seule fois/);
  assert.match(await card('quickCheck'),/Les six lectures sont bonnes/);

  // Une marque se pose et s’enlève. Le texte copié la reprend, sans adresse sauf demande.
  await t.click('#qc-ok');assert.equal(await page.getAttribute('#qc-ok','aria-pressed'),'true');
  await t.click('#qc-todo');assert.deepEqual([await page.getAttribute('#qc-ok','aria-pressed'),await page.getAttribute('#qc-todo','aria-pressed')],['false','true']);
  await t.click('#qc-copy');await settle();
  let text=(await last('Copy')).text;
  assert.match(text,/^Contrôle rapide de PC-LAB-0001 · À revoir\n/);assert.match(text,/Réponse au ping : 3 ms \(bon\)/);assert(!text.includes('192.0.2.10'));
  await page.check('#qc-address');await t.click('#qc-copy');await settle();assert((await last('Copy')).text.includes('192.0.2.10'));
  await t.shot('controle-2');

  // Un autre poste du même modèle, déjà lu et sain, sert de référence.
  await open('quickCheck',B);await settle();
  assert.equal(await page.locator('#pn-quickCheck tbody tr').count(),0);
  await t.answer('QuickCheck',check({memory:{state:'warn',text:'0,9 Gio libres sur 7,8 (11 %)',values:{libre:.9}}}));await settle();
  assert.equal(await page.locator('#pn-quickCheck thead th').last().innerText(),'Même modèle · PC-LAB-0001');
  assert.match((await rows('quickCheck'))[3].at(-1),/9,1 Gio libres/);
  await t.shot('controle-3');
  // Une lecture refusée en entier garde l’ancienne et le dit.
  await t.click('[data-lire=quickCheck]');await t.answer('QuickCheck',{},{ok:false,error:'Le poste ne répond pas.'});await settle();
  assert.match(await card('quickCheck'),/Le poste ne répond pas\. La lecture précédente reste affichée\./);
  // Trois lectures Windows manquées de suite : les deux autres chemins sont proposés.
  for(let i=0;i<2;i++){await t.click('[data-lire=quickCheck]');await t.answer('QuickCheck',{},{ok:false,error:'Le poste ne répond pas.'});await settle()}
  assert.match(await card('quickCheck'),/3 lectures Windows de suite ont échoué sur ce poste\. Essayez le partage C\$ ou le dernier relevé WAPT\./);
  assert.deepEqual(await page.locator('#pn-quickCheck .pn-aside button').allInnerTexts(),['Ouvrir le partage C$','Voir le relevé WAPT']);
  await t.click('[data-lire=quickCheck]');await t.answer('QuickCheck',check());await settle();assert(!/lectures Windows de suite/.test(await card('quickCheck')));
  // Windows refuse tout et une autre adresse répond : rien ne prouve que c’est ce poste. Le ticket le dit, sans l’adresse.
  assert.doesNotMatch(await card('quickCheck'),/n’est pas celle de l’inventaire/);
  await t.click('[data-lire=quickCheck]');await t.answer('QuickCheck',check({ping:{text:'192.0.2.77 · 3 ms'},service:LOST,disks:LOST,memory:LOST,clock:LOST,boot:LOST}));await settle();
  assert.match(await card('quickCheck'),/L’adresse 192\.0\.2\.77 n’est pas celle de l’inventaire WAPT \(192\.0\.2\.2\)\. Vérifiez qu’il s’agit du bon poste\./);
  assert.equal((await rows('quickCheck'))[0][4],'Autre adresse');
  await page.uncheck('#qc-address');await t.click('#qc-copy');await settle();text=(await last('Copy')).text;assert.match(text,/\nL’adresse qui répond n’est pas celle de l’inventaire WAPT\.$/);assert(!text.includes('192.0.2.'));
  await t.shot('controle-doute');await t.click('[data-lire=quickCheck]');await t.answer('QuickCheck',check());await settle();

  // Diagnostic du matériel : version du pilote par carte, écart entre postes du même modèle, heure de la lecture.
  const heading=()=>page.locator('#at-diagnostic h3').last().innerText(),report=()=>page.locator('#at-diagnostic').innerText().then(v=>v.replace(/\s+/g,' '));
  const hardware=async(name,graphics,text='Matériel\nProcesseur fictif')=>{
   await page.evaluate(name=>{wxSource.selectTarget(wxSource.current().hosts.find(h=>h.fqdn===name));show('Toolbox')},name);
   await t.click('#at-diagnostic-tab');await t.click('[data-kind=Materiel]');await t.answer('Diagnostic',text?{text,graphics}:{},text?{}:{ok:false,error:'Accès WMI refusé.'});await settle()
  };
  const C='pc-lab-0003.wxdemo.local',card3=(name,version)=>({name,version}),pilot=()=>page.locator('#at-diagnostic .pn-list tbody tr').evaluateAll(l=>l.map(r=>[...r.cells].map(c=>c.innerText.replace(/\s+/g,' ').trim())));
  await hardware(A,{maker:'Atelier',model:'Station A',cards:[card3('Carte fictive X','31.0.1'),card3('Carte fictive Y','')]});
  assert.deepEqual(await pilot(),[['Carte fictive X','31.0.1','–'],['Carte fictive Y','–','–']]);assert.match(await heading(),/Matériel · pc-lab-0001\.wxdemo\.local · Lu à 08:0\d$/);
  await hardware(B,{maker:'atelier',model:'station a',cards:[card3('Carte fictive X','31.0.1')]});assert.match((await pilot())[0][2],/^Même version sur 1 autre poste$/);
  await hardware(C,{maker:'Atelier',model:'Station A',cards:[card3('Carte fictive X','30.9.0')]});
  assert.match((await pilot())[0][2],/^Écart PC-LAB-0001 · 31\.0\.1 · lu à 08:0\d PC-LAB-0002 · 31\.0\.1/i);await t.shot('pilote');
  // Un autre modèle, ou un modèle inconnu, ne se compare pas.
  await hardware(C,{maker:'Atelier',model:'Station B',cards:[card3('Carte fictive X','30.9.0')]});assert.equal((await pilot())[0][2],'–');
  await hardware(C,{maker:'',model:'',cards:[card3('Carte fictive X','30.9.0')]});assert.equal((await pilot())[0][2],'–');
  // L’heure vieillit à l’écran, puis trois échecs de suite proposent les autres chemins.
  await page.clock.runFor(11*60000);assert.match(await heading(),/· ancien$/);
  for(let i=0;i<3;i++)await hardware(C,null,'');
  assert.match(await report(),/Accès WMI refusé\..*3 lectures Windows de suite ont échoué sur ce poste\./);
  await page.locator('#at-diagnostic [data-view=Partage]').click();assert(await page.locator('#Partage').isVisible());assert.equal((await t.calls('Share')).length,0);

  // Protection : rien avant la demande. Une lecture manquante reste inconnue, jamais bonne.
  await open('protection',A);await settle();
  assert.match(await card('protection'),/Aucune protection lue/);assert.equal((await t.calls('Protection')).length,0);
  await t.shot('protection-vide');
  await t.click('[data-lire=protection]');
  await t.answer('Protection',PROTECTION);await settle();
  lines=await rows('protection');
  assert.deepEqual(lines.map(r=>r[1]),['Bon','À vérifier','Inconnu','En défaut','Inconnu']);
  // Un état inconnu commence par un tiret, puis dit pourquoi.
  assert.deepEqual([lines[2][2],lines[4][2]],['– C: état inconnu Autres volumes : D: non protégé.','– Accès refusé.']);
  assert.match(await card('protection'),/2 lectures manquent\. Elles restent inconnues\./);assert.match(await t.status(),/lue en partie/);
  assert.equal(await page.locator('#pn-protection button').count(),1);
  await t.shot('protection');

  // Vieux profils : lecture seule, aucun bouton d’effacement. Les profils à problème passent devant.
  await open('oldProfiles',A);
  await t.answer('Profiles',PROFILES);await settle();
  lines=await rows('oldProfiles');
  assert.deepEqual(lines.map(r=>[r[0],r[2]]),[['TEMP','Temporaire'],['demo.ancien','Ancien'],['demo.actif','Ouvert'],['demo.ferme','Fermé'],['demo.inconnu','–']]);
  assert.equal(lines[4][1],'–');assert.match(lines[1][1],/^26\/03\/2026/);
  assert.deepEqual(await page.locator('#pn-oldProfiles button').allInnerTexts(),['Lire les profils']);
  await t.shot('profils');
  // Un état ou une date que Windows ne rend pas reste un tiret, jamais zéro.
  await t.click('[data-lire=oldProfiles]');await t.answer('Profiles',{total:1,loaded:null,temporary:null,damaged:null,old:null,limit:90,rows:[{name:'demo.muet',loaded:null,used:null,old:null}]});await settle();
  assert.match(await card('oldProfiles'),/PROFILS 1 OUVERTS EN CE MOMENT – TEMPORAIRES – SANS USAGE DEPUIS 90 JOURS –/i);assert.deepEqual(await rows('oldProfiles'),[['demo.muet','–','–']]);

  // Plantages : un journal vide se distingue d’une lecture incomplète.
  await open('crashes',A);
  await t.answer('Crashes',CRASHES);await settle();
  lines=await rows('crashes');assert.deepEqual(lines.map(r=>r.slice(0,3)),[['exemple.exe','Plantage','3'],['outil.exe','Ne répond plus','1']]);assert.deepEqual(lines[1].slice(4),['–','–']);
  await t.shot('plantages');
  await t.click('[data-lire=crashes]');await t.answer('Crashes',{days:7,total:0,rows:[]});await settle();assert.match(await card('crashes'),/Aucun plantage dans le journal depuis 7 jours/);
  await t.click('[data-lire=crashes]');await t.answer('Crashes',{days:7,total:0,rows:[],warning:'Journal lu en partie.'});await settle();assert.match(await card('crashes'),/La lecture est incomplète\. Aucun plantage dans ce qui a été lu\./);

  // Aide à distance : la fiche vérifiée part avec l’UUID et la révision, sans identité.
  const uuid=UUID;
  for(const [id,action,label] of [['remoteAssist','RemoteAssist','Proposer l’assistance'],['remoteDesktop','RemoteDesktop','Ouvrir le Bureau à distance']]){
   await open(id,A);await settle();const go=page.locator('#pn-'+id+' .pn-body button');
   assert.equal(await go.innerText(),label);await go.click();await settle();
   const q=await last(action);assert.deepEqual([Object.keys(q).sort().join(),q.target,q.uuid,q.revision],['action,revision,rid,target,uuid',A,uuid,1]);
   await t.answer(action,{message:'Fenêtre Windows ouverte pour '+A+'.'});await settle();assert.match(await t.status(),/Fenêtre Windows ouverte/);
  }
  await t.shot('bureau');
  // Un nom hors du parc n’a pas de fiche : le bouton est gris et dit pourquoi.
  const type=name=>page.evaluate(name=>{const n=document.getElementById('target');n.value=name;n.dispatchEvent(new Event('input',{bubbles:true}))},name);
  await type('pc-inconnu.wxdemo.local');await settle();
  const button=page.locator('#pn-remoteDesktop .pn-body button');assert(await button.isDisabled());assert.match(await button.getAttribute('data-why'),/une seule fiche WAPT/);
  assert.equal(await page.evaluate(()=>wxFeatures.can('removeHost')),false);assert(!(await grid()).includes('Retirer la fiche'),'Le retrait est éteint au départ');
  assert.equal(await page.evaluate(()=>wxPanneau.open('removeHost')),false);assert.equal(await page.evaluate(()=>wxGestes.of('host',wxSource.current().hosts[0]).some(g=>g.id==='removeHost')),false);

  // La confirmation vient de Rust. Annuler ne laisse aucune trace d’envoi.
  const decide=async(op,data,approve,typed='')=>{
   const q=await last(op);
   await page.evaluate(([q,data])=>natif.emit({action:'Confirmation',ok:true,rid:q.rid,data:{operation:'Admin',token:'jeton-'+q.rid,...data}}),[q,data]);await settle();
   if(typed)await page.fill('#confirmGroupInput',typed);
   if(approve)await page.check('#confirmReviewed');
   await t.click(approve?'#approve':'#cancelConfirm');await settle();return q
  };
  const WAKE={question:'Réveiller PC-LAB-0001 ? Nom DNS : '+A+'. Adresse de réveil : 02:00:00:00:00:01.',label:'Envoyer le réveil',effects:['Un seul réveil part.'],untouched:['Aucun nouvel essai automatique.']};
  const line=id=>page.locator('#pn-'+id+' .pn-line').last().innerText().then(v=>v.replace(/\s+/g,' ').trim());
  await open('wake',A);await t.answer('wakeInfo',{uuid,broadcastError:'Droit insuffisant.',relays:[]});await settle();
  const wake=page.locator('#pn-wake [data-write]');
  assert(await wake.isDisabled());assert.match(await wake.getAttribute('data-why'),/non lues/);assert.match(await card('wake'),/Adresses non lues\. Droit insuffisant\./);
  await t.click('[data-lire=wake]');await t.answer('wakeInfo',{uuid,broadcast:{},relays:[]});await settle();
  assert(await wake.isDisabled());assert.match(await wake.getAttribute('data-why'),/aucune adresse de réveil/);assert.equal((await t.calls('wake')).length,0);
  await t.click('[data-lire=wake]');await t.answer('wakeInfo',{uuid,broadcast:{'192.0.2.255':['02:00:00:00:00:01']},relays:[]});await settle();
  await wake.click();await settle();await decide('wake',WAKE,false);
  await t.answer('wake',{cancelled:true},{ok:false,error:'Demande annulée. Rien n’a été envoyé.',effect:'none'});await settle();assert.equal(await line('wake'),'Dernier réveil demandé : –');
  await wake.click();await settle();const q=await decide('wake',WAKE,true);assert.deepEqual([q.uuid,q.revision,q.target],[uuid,1,A]);
  await t.answer('wake',{verified:false,message:'Réveil de PC-LAB-0001 demandé une fois. Le serveur ne dit pas si le poste a démarré.'},{effect:'uncertain'});await settle();
  assert.match(await line('wake'),/^Dernier réveil demandé : À vérifier 08:\d\d · Réveil de PC-LAB-0001 demandé une fois/);
  // Rien ne repart seul, même longtemps après. Relire lance deux lectures séparées.
  await page.clock.runFor(180000);assert.equal((await t.calls('wake')).length,2);
  // Un nom repris par une autre machine répond aussi. Un silence ne se lit pas comme un succès.
  for(const [answer,want] of [[{DNS:'192.0.2.77',Ping:'3 ms',Warning:''},/PING 3 ms \d\d:\d\d · L’adresse 192\.0\.2\.77 n’est pas celle de l’inventaire WAPT \(192\.0\.2\.1\)\. Vérifiez qu’il s’agit du bon poste\./i],[{DNS:'Non résolu',Ping:'Non testé',Warning:'Nom non résolu. Vérifiez le nom du poste, le réseau ou le VPN.'},/PING Non testé \d\d:\d\d · Nom non résolu\./i],[{DNS:'192.0.2.1',Ping:'Sans réponse ICMP',Warning:''},/PING Sans réponse ICMP \d\d:\d\d DERNIER/i]]){
   await t.click('#wakeRead');assert.equal((await card('wake')).match(/Lecture en cours…/g).length,2);
   assert(await page.locator('#pn-wake .pn-facts').last().evaluate(n=>n.getBoundingClientRect().bottom-document.querySelector('main').getBoundingClientRect().bottom)<1,'Le résultat est sous l’écran');
   await t.answer('inventory',{contact:'2026-10-12T07:59:00'});await t.answer('Network',answer);await settle();assert.match(await card('wake'),want);assert.equal(await t.kind(),'warn')
  }
  await t.shot('reveil-doute');
  await t.click('#wakeRead');await t.answer('Network',{DNS:'192.0.2.1',Ping:'4 ms',Warning:''});await t.answer('inventory',{},{ok:false,error:'Accès refusé par WAPT (403).'});await settle();
  assert.match(await card('wake'),/RÉPONSE AU PING 4 ms/i);assert.match(await card('wake'),/DERNIER CONTACT WAPT – Accès refusé par WAPT \(403\)\./i);
  assert.equal((await t.calls('wake')).length,2);await t.shot('reveil');
  // Actions à distance mène au même panneau, pour une seule fiche cochée. Rien ne part du raccourci.
  const boxes=page.locator('#machineTable tbody input[type=checkbox]'),short=page.locator('#deployWake'),far=()=>page.evaluate(()=>show('deploiement')),fleet=()=>page.evaluate(()=>show('Postes'));
  await far();assert(await short.isHidden(),'Aucun poste coché');
  await fleet();await boxes.nth(1).check();await far();await settle();assert(await short.isVisible());await t.shot('reveil-raccourci');
  await short.click();await settle();assert.equal(await page.inputValue('#target'),B);assert(await page.locator('#pn-wake').isVisible());
  await t.answer('wakeInfo',{uuid:'00000000-0000-4000-8000-000000000002',broadcast:{},relays:[]});await settle();assert.equal((await t.calls('wake')).length,2);
  await fleet();await boxes.nth(2).check();await far();await settle();assert(await short.isHidden(),'Deux postes cochés');
  await fleet();await boxes.nth(1).uncheck();await boxes.nth(2).uncheck();await settle();

  // Recherche Windows Update : une demande, jamais de succès présumé. Un refus du serveur affiche un tiret.
  const SCAN={question:'Demander à PC-LAB-0001 de chercher les correctifs Windows ? Nom DNS : '+A+'.',label:'Demander la recherche',effects:['L’agent reçoit une demande.'],untouched:['Aucun correctif ne s’installe.']};
  await open('wuaScan',A);await t.answer('updates',UPDATES);await settle();
  assert.match(await card('wuaScan'),/EN ATTENTE D’INSTALLATION 1/i);
  const scan=page.locator('#pn-wuaScan [data-write]');await scan.click();await settle();await decide('wuaScan',SCAN,true);
  await t.answer('wuaScan',{},{ok:false,error:'Votre compte n’a pas le droit de faire cette demande (403). Rien n’a été fait.',effect:'refused'});await settle();
  assert.match(await line('wuaScan'),/^Dernière recherche demandée : – 08:\d\d · Votre compte n’a pas le droit/);
  await scan.click();await settle();await decide('wuaScan',SCAN,true);await t.answer('wuaScan',{},{ok:false,error:'PC-LAB-0001 n’a pas confirmé la demande. Relisez le poste avant toute nouvelle demande.',effect:'uncertain'});await settle();
  assert.match(await line('wuaScan'),/À vérifier/);assert.equal((await t.calls('wuaScan')).length,2);
  await t.shot('recherche');
  // Une liste coupée le dit, avec le vrai total.
  await t.click('[data-lire=wuaScan]');await t.answer('updates',{uuid,packages:Array.from({length:312},(_,i)=>({name:'Correctif '+i,version:'KB'+i,status:i<205?'OK':'PENDING'}))});await settle();
  assert.match(await card('wuaScan'),/CORRECTIFS RELEVÉS 312 EN ATTENTE D’INSTALLATION 107 .*Les 200 premiers sur 312 sont affichés, ceux en attente d’abord\./i);assert.equal((await rows('wuaScan')).filter(r=>/En attente/.test(r[2])).length,107);

  // Lecture seule : les demandes se neutralisent, les lectures restent.
  await t.click('#wxReadOnly');await t.answer('ReadOnly',{on:true});await settle();
  await scan.click({force:true});await settle();assert.equal((await t.calls('wuaScan')).length,2);assert.match(await t.status(),/Lecture seule activée/);
  for(const action of ['RemoteAssist','PurgeCache'])assert.equal(await page.evaluate(action=>wxGarde.allow(action,{}),action),false,action);
  assert.equal(await page.evaluate(()=>wxGarde.allow('Protection',{})),true);
  await t.end();

  // Retrait d’une fiche : allumé par le réglage, copie d’abord, nom à recopier, relecture.
  const r=await start(browser,{viewport:{width:1366,height:768},clock:true,style:{enabled:['removeHost']}}),pause=()=>r.page.clock.runFor(150);
  const GONE={question:'Retirer la fiche de PC-LAB-0001 du serveur WAPT ? Nom DNS : '+A+'. Identifiant : '+uuid+'. Dernier contact il y a 120 jours.',label:'Retirer la fiche',challenge:'PC-LAB-0001',effects:['Sa fiche, son inventaire et son historique sont effacés du serveur.'],untouched:['Le compte du poste dans l’annuaire ne change pas.']};
  await r.page.evaluate(name=>wxPanneau.open('removeHost',wxSource.current().hosts.find(h=>h.fqdn===name)),A);await pause();
  const [copy,remove]=[0,1].map(i=>r.page.locator('#pn-removeHost [data-write]').nth(i)),trace=()=>r.page.locator('#pn-removeHost .pn-line').last().innerText().then(v=>v.replace(/\s+/g,' ').trim());
  assert(await remove.isDisabled());assert.match(await remove.getAttribute('data-why'),/Enregistrez d’abord la copie/);
  assert.match(await r.text('#pn-removeHost'),/certificat peut être révoqué/);assert.match(await r.text('#pn-removeHost'),/compte du poste dans l’annuaire/);
  await r.shot('retrait-1');
  // Une copie qui échoue ne débloque rien.
  await copy.click();await pause();assert.deepEqual(await r.calls('HostCopy').then(c=>[c[0].uuid,c[0].revision]),[uuid,1]);
  await r.answer('HostCopy',{},{ok:false,error:'Inventaire non lu. Aucune copie n’a été enregistrée.',effect:'none'});await pause();assert(await remove.isDisabled());
  // Une copie partielle sert encore, mais son manque reste affiché jusqu’à une copie complète.
  const gap=r.page.locator('#pn-removeHost .note.warning');
  await copy.click();await pause();await r.answer('HostCopy',{message:'Copie enregistrée et relue.',warning:'Copie incomplète (paquets). Réponse partielle du serveur WAPT (4 lignes reçues).'});await pause();
  assert(!await remove.isDisabled());assert.match(await r.text('#pn-removeHost'),/Copie enregistrée à 08:0\d\./);assert.equal(await r.kind(),'warn');assert.match(await gap.innerText(),/^Copie incomplète \(paquets\)\./);await r.shot('retrait-partiel');
  const confirm=async(approve,typed)=>{
   await remove.click();await pause();const q=(await r.calls('removeHost')).at(-1);
   await r.page.evaluate(([q,data])=>natif.emit({action:'Confirmation',ok:true,rid:q.rid,data:{operation:'Admin',token:'jeton-'+q.rid,...data}}),[q,GONE]);await pause();
   if(!approve){await r.click('#cancelConfirm');await pause();return}
   await r.page.check('#confirmReviewed');await r.page.fill('#confirmGroupInput','PC-LAB-0002');await pause();assert(await r.page.isDisabled('#approve'),'Un autre nom ne suffit pas');
   await r.page.fill('#confirmGroupInput',typed);await pause();await r.shot('retrait-2');await r.click('#approve');await pause()
  };
  await confirm(false);await r.answer('removeHost',{cancelled:true},{ok:false,error:'Demande annulée. Rien n’a été envoyé.',effect:'none'});await pause();
  assert.equal(await trace(),'Dernier retrait demandé : –');assert(!await remove.isDisabled(),'Annuler garde la copie');
  // Réponse incertaine : la copie ne sert plus, rien ne repart.
  await confirm(true,'PC-LAB-0001');await r.answer('removeHost',{verified:false,message:'La fiche de PC-LAB-0001 est toujours sur le serveur.'},{effect:'uncertain'});await pause();
  assert.match(await trace(),/À vérifier/);assert(await remove.isDisabled());assert.equal((await r.calls('removeHost')).length,2);
  await copy.click();await pause();await r.answer('HostCopy',{message:'Copie enregistrée et relue.'});await pause();assert(await gap.isHidden(),'Une copie complète efface l’avertissement');
  // Rust n’accepte plus une copie de dix minutes : le bouton se grise au même moment et le dit.
  await r.page.clock.runFor(590000);assert(!await remove.isDisabled());await r.page.clock.runFor(11000);
  assert(await remove.isDisabled());assert.match(await remove.getAttribute('data-why'),/^La copie de 08:\d\d a plus de dix minutes\. Enregistrez-la de nouveau\.$/);assert.doesNotMatch(await r.text('#pn-removeHost'),/Elle vaut dix minutes/);
  await copy.click();await pause();await r.answer('HostCopy',{message:'Copie enregistrée et relue.'});await pause();assert(!await remove.isDisabled());
  await confirm(true,'PC-LAB-0001');await r.answer('removeHost',{verified:true,message:'Fiche de PC-LAB-0001 retirée, relecture faite.'});await pause();assert.equal(await r.kind(),'ok');
  assert.match(await trace(),/Vérifié .*relecture faite/);assert(await remove.isDisabled());assert.match(await remove.getAttribute('data-why'),/déjà retirée/);
  await r.shot('retrait-3');
  // Un nouveau relevé tranche : si la fiche est revenue, l’écran ne la dit plus retirée.
  await r.page.evaluate(()=>{natif.revision=2});await r.page.locator('#pn-removeHost').getByRole('button',{name:'Actualiser le parc'}).click();await pause();
  await r.answer('hosts',await r.page.evaluate(()=>natif.park()));await pause();assert.match(await remove.getAttribute('data-why'),/Enregistrez d’abord la copie/);await r.end();

  // Fonctions coupées : ni bouton, ni registre, ni ouverture indirecte.
  const keys=['quickCheck','protection','oldProfiles','crashes','remoteAssist','remoteDesktop','wakeInfo','wake','wuaScan',
   'services','sessions','printJobs','trust','localAdmins','appliedPolicies','series','history'];
  const off=await start(browser,{style:{disabled:keys}});
  await off.page.evaluate(()=>show('Toolbox'));assert(await off.page.locator('#at-poste-tab').isHidden());
  // « wakeInfo » partage le panneau du réveil, « history » est un onglet de la fiche. Tous les autres ont le leur.
  assert.equal(panels.length,keys.length-2);assert.deepEqual(await off.page.evaluate(()=>wxPanneau.panels()),[]);
  assert.deepEqual(await off.page.evaluate(ids=>ids.filter(id=>wxPanneau.open(id)||wxGestes.of('host',wxSource.current().hosts[0]).some(g=>g.id===id)),panels),[]);
  for(const [action,params] of [['QuickCheck',{}],['Protection',{}],['Profiles',{}],['Crashes',{}],['RemoteAssist',{}],['RemoteDesktop',{}],['Admin',{op:'wake'}],['Admin',{op:'wuaScan'}],['Admin',{op:'removeHost'}],['Admin',{op:'HostCopy'}],['PurgeCache',{}],['Api',{op:'wakeInfo'}]])
   assert.equal(await off.page.evaluate(([a,p])=>send(a,p),[action,params]),false,action+' '+(params.op||''));
  await off.end();
  // Sans Boîte à outils, ou sans les adresses, rien ne mène au réveil. Un autre chemin coupé n’est pas proposé.
  for(const key of ['Toolbox','wakeInfo','wake']){
   const s=await start(browser,{style:{disabled:[key]}});await s.page.evaluate(()=>show('Postes'));await s.page.locator('#machineTable tbody input[type=checkbox]').first().check();
   await s.page.evaluate(()=>show('deploiement'));assert(await s.page.locator('#deployWake').isHidden(),key);await s.end()
  }
  // Une lecture à la fois : le contact attend la fin du ping, au lieu de rester vide.
  const one=await start(browser,{clock:true,style:{disabled:['backgroundReads','Partage']}}),beat=()=>one.page.clock.runFor(150),show1=id=>one.page.evaluate(([id,name])=>wxPanneau.open(id,wxSource.current().hosts.find(h=>h.fqdn===name)),[id,A]);
  await show1('wake');await one.answer('wakeInfo',{uuid,broadcast:{},relays:[]});await beat();await one.click('#wakeRead');await beat();assert.equal((await one.calls('inventory')).length,0);
  await one.answer('Network',{DNS:'192.0.2.1',Ping:'4 ms',Warning:''});await one.answer('inventory',{contact:'2026-10-12T07:59:00'});await beat();
  assert.match(await one.text('#pn-wake'),/PING 4 ms 08:00 DERNIER CONTACT WAPT 12\/10\/2026 07:59 · il y a 1 min lu à 08:00/i);
  await show1('protection');for(let i=0;i<3;i++){await one.click('[data-lire=protection]');await one.answer('Protection',{},{ok:false,error:'Accès WMI refusé.'});await beat()}
  assert.match(await one.text('#pn-protection .pn-aside'),/^3 lectures Windows de suite ont échoué sur ce poste\. Essayez le dernier relevé WAPT\. Voir le relevé WAPT$/);await one.end();

  for(const [name,options] of [['petit-sombre',{viewport:{width:900,height:600},theme:'dark',style:{theme:'dark',enabled:['removeHost']}}],['petit-clair',{viewport:{width:900,height:600},style:{enabled:['removeHost']}}],['grand-sombre',{viewport:{width:1366,height:768},theme:'dark',style:{theme:'dark',enabled:['removeHost']}}]]){
   const s=await start(browser,options),go=id=>s.page.evaluate(([id,name])=>wxPanneau.open(id,wxSource.current().hosts.find(h=>h.fqdn===name)),[id,A]);
   await go('quickCheck');await s.answer('QuickCheck',check({clock:LOST,service:{state:'bad',text:'Arrêté · Automatique'}}));await s.click('[data-lire=quickCheck]');await s.answer('QuickCheck',check());await s.shot('controle-'+name);
   const fits=why=>s.page.evaluate(()=>{const m=document.querySelector('main'),d=document.documentElement;return d.scrollWidth<=innerWidth&&d.scrollHeight<=innerHeight&&m.scrollWidth<=m.clientWidth}).then(ok=>assert(ok,name+' '+why));
   await fits('contrôle');
   for(const [id,ask,data] of [['wake','wakeInfo',{uuid:UUID,broadcast:{'192.0.2.255':['02:00:00:00:00:01']},relays:['PC-LAB-0009']}],['protection','Protection',PROTECTION],['oldProfiles','Profiles',PROFILES],['crashes','Crashes',CRASHES],['wuaScan','updates',UPDATES],['remoteAssist'],['removeHost']]){
    await go(id);if(id==='protection')await s.click('[data-lire=protection]');if(ask)await s.answer(ask,data);await fits(id);await s.shot((id==='wake'?'reveil':id)+'-'+name)
   }
   await s.end()
  }
 }finally{await browser.close()}
 console.log('Outils OK · contrôle rapide, protection, profils, plantages, aide à distance, réveil, recherche et retrait')
})().catch(e=>{console.error(e);process.exit(1)});
