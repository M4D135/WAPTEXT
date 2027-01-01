'use strict';
// Un logiciel, un correctif et des valeurs d’audit dans tout le parc. Moteur simulé, données fictives.
const assert=require('node:assert/strict'),{chromium}=require('playwright'),{start}=require('./natif-lectures.js');
const uuid=n=>'00000000-0000-4000-8000-'+String(n).padStart(12,'0'),SITES=['Atelier Nord','Atelier Sud','Dépôt Est'];
const host=(n,more={})=>({name:'PC-DEMO-'+String(n).padStart(3,'0'),fqdn:'pc-demo-'+String(n).padStart(3,'0')+'.wxdemo.local',uuid:uuid(n),site:SITES[n%3],user:'',ip:'192.0.2.'+n,status:'OK',version:'2.6.1',reachable:'OK',audit:'OK',
 model:'Portable',os:'Windows 11',ou:'OU=Demo,DC=wxdemo,DC=local',relationUsers:[],inventory:'2026-12-30T08:00:00',contact:'2026-12-30T08:00:00',...more});
// 48 fiches : 45 sûres, deux qui partagent un UUID, une sans UUID.
const hosts=[...Array.from({length:45},(_,i)=>host(i+1)),host(46),host(47,{uuid:uuid(46)}),host(48,{uuid:''})];
const NAME='Archiveur Demo',soft=(n,version,name=NAME)=>({uuid:uuid(n),name,version});
// 1 à 20 en 24.8, 21 à 30 en 23.1, 31 et 32 en 9.20, 33 sans version. 34 à 40 lus sans lui. 41 à 45 jamais lus.
const rows=[...Array.from({length:20},(_,i)=>soft(i+1,'24.8')),...Array.from({length:10},(_,i)=>soft(i+21,'23.1')),soft(31,'9.20'),soft(32,'9.20'),soft(33,''),soft(1,'2.0','Archiveur Demo Pro')];
const ids=(from,to)=>Array.from({length:to-from+1},(_,i)=>uuid(from+i));
const READ={software:ids(1,40),updates:ids(1,40),dates:{[uuid(1)]:new Date().toISOString(),[uuid(2)]:new Date(Date.now()-40*864e5).toISOString()},groups:Object.fromEntries(ids(1,10).map(u=>[u,['wxdemo-bureau']])),truncated:false};
const ANSWER={name:'archiveur',names:3,rows,stray:0,truncated:false};
const settle=t=>t.page.evaluate(()=>new Promise(done=>setTimeout(done,30)));
const grid=(t,id)=>t.page.evaluate(id=>[...document.querySelectorAll('[id="lg.'+id+'Table"] tbody tr')].map(tr=>[...tr.children].map(td=>td.innerText.trim())).filter(r=>r.some(Boolean)),id);
const scope=t=>t.page.evaluate(()=>({page:document.body.dataset.page,shown:wxPostes.visible().map(h=>h.name),checked:wxPostes.checked()}));
const pressed=(t,name)=>t.page.locator('#Applications [data-tab='+name+']').click();
const go=async t=>{await t.page.evaluate(()=>show('Applications'));await settle(t)};

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME});
 try{
  // --- 1. Un logiciel : comptes, versions, retard et ouverture dans Postes sans rien cocher.
  let t=await start(browser,{hosts,page:'Parc'});const {page}=t;
  await page.evaluate(()=>show('Applications'));await settle(t);
  assert.deepEqual(await page.evaluate(()=>[...document.querySelectorAll('[data-mode-page=Analyse],[data-mode-page=Requetes],[data-mode-page=Applications]')].filter(b=>b.offsetParent).map(b=>b.innerText)),['Parc chargé','Requêtes serveur','Logiciels et correctifs']);
  assert.equal(await t.text('#title'),'Analyse du parc');
  await page.fill('#lgSoftware','go');await page.click('#lgFind');await settle(t);
  assert.match(await t.text('#lgFindNote'),/trop court.*trois caractères/);assert.equal((await t.calls('fleetSoftware')).length,0);
  await page.fill('#lgSoftware','archiveur');await page.press('#lgSoftware','Enter');
  await t.answer('fleetRead',READ);assert.equal(await page.isDisabled('#lgFind'),true);
  await t.answer('fleetSoftware',ANSWER);await settle(t);
  assert.equal((await t.calls('fleetSoftware'))[0].arg,'archiveur');
  assert.match(await t.text('#lgFindNote'),/^2 logiciels trouvés pour « archiveur »\. Lu à \d\d:\d\d$/);
  const found=await grid(t,'groups');
  assert.deepEqual(found[0].slice(0,7),[NAME,'3','33','24.8','24.8','12','1']);assert.deepEqual(found[1].slice(0,4),[NAME+' Pro','1','1','2.0']);
  await page.locator('[id="lg.groupsTable"] tbody button').first().click();await settle(t);
  const versions=await grid(t,'versions');
  assert.deepEqual(versions.map(r=>r.slice(0,3)),[['24.8','20','La plus récente'],['23.1','10','En retard'],['9.20','2','En retard']]);
  const acts=(await t.text('#lgSoftwareActions'));
  assert.match(acts,/^Ouvrir dans Postes · 33 Préparer un lot · 12 en retard Version inconnue · 1 Sans ce logiciel · 7 Inconnu · 8 Ajouter/,'Jamais lu et identité douteuse restent inconnus');
  await t.shot('app-logiciel');
  await page.click('#lgSoftwareExport');const csv=(await t.calls('ExportTable')).at(-1);assert.deepEqual([csv.columns,csv.rows[0]],[['Version','Postes','Par rapport à la plus récente'],['24.8','20','La plus récente']]);await t.answer('ExportTable',{message:'Fichier enregistré.'});
  // Le lot ouvre exactement ces postes, aucun coché, aucun envoi.
  const sent=(await page.evaluate(()=>natif.calls.length));
  await page.click('#lgPrepare');await settle(t);
  let s=await scope(t);assert.equal(s.page,'Postes');assert.equal(s.checked,0);assert.deepEqual(s.shown.sort(),hosts.slice(20,32).map(h=>h.name));
  assert.deepEqual(await page.evaluate(n=>natif.calls.slice(n).filter(q=>!['SaveStyle','LastView'].includes(q.action)).map(q=>q.action),sent),[]);
  await go(t);await page.locator('[id="lg.versionsTable"] tbody button').nth(2).click();await settle(t);
  assert.deepEqual((await scope(t)).shown,['PC-DEMO-031','PC-DEMO-032']);
  // La couverture n’est lue qu’une fois par relevé. Une réponse coupée ne dit plus « sans ce logiciel ».
  await go(t);await page.click('#lgFind');await t.answer('fleetSoftware',{...ANSWER,rows:rows.slice(0,25),truncated:true,stray:2});await settle(t);
  assert.equal((await t.calls('fleetRead')).length,1);
  assert.match(await t.text('#lgFindNote'),/coupée.*restent inconnus.*2 lignes écartées/);
  assert.doesNotMatch(await t.text('#lgSoftwareActions'),/Sans ce logiciel/);assert.match(await t.text('#lgSoftwareActions'),/Inconnu · 23/);
  // Rien trouvé, refus, arrêt.
  await page.fill('#lgSoftware','introuvable');await page.click('#lgFind');await t.answer('fleetSoftware',{name:'introuvable',names:0,rows:[],truncated:false});await settle(t);
  assert.match(await t.text('#lgFindNote'),/WAPT ne connaît aucun logiciel nommé « introuvable »/);assert.equal(await page.isVisible('#lgSoftwareDetail'),false);
  await page.click('#lgFind');await t.answer('fleetSoftware',{error:'WAPT a refusé cette lecture (403). Il faut le droit de lecture.',closed:false});await settle(t);
  assert.match(await t.text('#lgFindNote'),/refusé cette lecture \(403\).*Toujours affiché : « introuvable »\. Lu à/);assert.equal(await page.isDisabled('#lgFind'),false);
  await page.click('#lgFind');await t.waiting('fleetSoftware');await page.click('#lgFindStop');
  assert.equal((await t.calls('Stop')).length,1);await t.answer('fleetSoftware',null,{ok:false,error:'Opération arrêtée.'});await settle(t);
  assert.match(await t.text('#lgFindNote'),/Lecture arrêtée/);assert.equal(await page.isVisible('#lgFindStop'),false);

  // Aucune version lisible : le retard est inconnu, pas nul, et le lot ne s’ouvre pas.
  await page.fill('#lgSoftware','edition');await page.click('#lgFind');await t.answer('fleetSoftware',{name:'edition',names:1,rows:[soft(1,'','Edition Demo'),soft(2,'edition x','Edition Demo')],truncated:false});await settle(t);
  assert.deepEqual((await grid(t,'groups'))[0].slice(0,7),['Edition Demo','–','2','–','–','–','2']);assert.equal(await t.text('#lgPrepare'),'Préparer un lot · –');
  assert.equal(await page.isDisabled('#lgPrepare'),true);assert.match(await page.getAttribute('#lgPrepare','data-why'),/retard est inconnu/);

  // Fiche d’un poste : les nombres du parc, à la demande, et le même lot.
  await page.evaluate(()=>wxSource.open(wxSource.current().hosts[24]));await settle(t);
  await page.evaluate(()=>document.getElementById('hostSoftware').click());
  await t.answer('software',{uuid:uuid(25),packages:[{name:NAME+' 23.1 (x64)',version:'23.1',normalized:NAME,status:'Éditeur Demo'},{name:'Outil seul',version:'1'}]});await settle(t);
  const line=page.locator('#pkgRows [data-lg=software]').first();await line.evaluate(n=>n.click());
  await t.answer('fleetSoftware',ANSWER);await settle(t);
  assert.match((await page.locator('#pkgRows > .lg-fleet').textContent()),/3 versions dans le parc · la plus fréquente : 24\.8 · 12 postes en retard · version inconnue sur 1 poste/);
  await page.locator('.lg-fleet button').first().evaluate(n=>n.click());await settle(t);
  s=await scope(t);assert.deepEqual([s.page,s.shown.length,s.checked],['Postes',12,0]);
  // Un critère « logiciel: » écrit dans Postes mène à la recherche du même nom.
  await page.evaluate(()=>wxPostes.open('logiciel:"archiveur demo"'));await settle(t);await page.locator('#machines button',{hasText:'Le chercher dans tout le parc'}).click();await t.answer('fleetSoftware',ANSWER);await settle(t);
  assert.equal(await t.on(),'Applications');assert.equal((await t.calls('fleetSoftware')).at(-1).arg,'archiveur demo');assert.equal(await page.inputValue('#lgSoftware'),'archiveur demo');
  // Ctrl + K ouvre le bon volet avec les mots du métier.
  for(const [word,name] of [['KB','updates'],['secure boot','audit'],['interdits','rules']]){
   await page.evaluate(()=>show('Parc'));await page.keyboard.press('Control+k');await page.fill('#quickInput',word);await page.locator('#quickRows button',{hasText:'Logiciels et correctifs'}).first().click();await settle(t);
   assert.deepEqual([await t.on(),await page.getAttribute('#Applications [data-tab='+name+']','aria-pressed')],['Applications','true'],word)
  }
  await t.end();

  // --- 2. Attendus et interdits : la liste suit les réglages, « inconnu » n’est jamais « absent ».
  const list=[{name:'Archivage à jour',kind:'expected',software:NAME,minimum:'24.8'},{name:'Pas de Pro',kind:'forbidden',software:NAME+' Pro'},{name:'Bureau',kind:'expected',software:NAME,groups:['wxdemo-bureau']},{name:'Nord',kind:'expected',software:NAME,sites:['atelier nord']}];
  t=await start(browser,{hosts,page:'Applications',style:{software:list}});{const {page}=t;
   await pressed(t,'rules');assert.equal((await grid(t,'rules')).length,4);assert.match(await t.text('#lgRulesNote'),/n’installe rien/);
   assert.equal((await t.calls('Api')).filter(q=>q.op.startsWith('fleet')).length,0,'Aucune lecture sans demande');
   // Avant toute comparaison, le widget ne dit pas zéro.
   assert.equal(await page.evaluate(()=>wxApplications.gaps()),null);
   await page.click('#lgCompare');await t.answer('fleetRead',READ);for(let i=0;i<4;i++)await t.answer('fleetSoftware',ANSWER);await settle(t);
   const by=Object.fromEntries((await grid(t,'rules')).map(r=>[r[0],r.slice(1,4)]));
   // 20 à jour, 12 anciens et 7 absents. Inconnus : 1 version illisible et 5 jamais lus.
   assert.deepEqual(by,{'Archivage à jour':['19','6','20'],'Pas de Pro':['1','5','39'],'Bureau':['0','0','10'],'Nord':['2','2','11']});
   assert.match(await t.text('#lgRulesNote'),/^20 postes avec un écart, 6 postes inconnus\. 3 postes avec une identité à vérifier, hors comparaison\. Lu à \d\d:\d\d$/);
   assert.doesNotMatch(await t.text('#lgRulesNote'),/exactement ce nom/);
   await page.selectOption('#lgGapRule','Archivage à jour');await page.selectOption('#lgGapReason','absent');
   const gaps=await grid(t,'gaps');assert.equal(gaps.length,7);assert.deepEqual(gaps[0],['PC-DEMO-034','Atelier Sud','Archivage à jour',NAME,'Absent','–']);
   await t.shot('app-regles');
   await page.click('#lgGapExport');const file=(await t.calls('ExportTable')).at(-1);
   assert.deepEqual(file.columns,['Poste','Site','Règle','Logiciel','Écart','Version vue']);assert.equal(file.rows.length,7);await t.answer('ExportTable',{message:'Fichier enregistré.'});
   await page.click('#lgGapOpen');await settle(t);assert.deepEqual([(await scope(t)).shown.length,(await scope(t)).checked],[7,0]);
   // Supervision : même nombre, même poste, et l’inconnu à part.
   const widget=await page.evaluate(()=>wxApplications.gaps());assert.deepEqual([widget.unknown,widget.lines.map(l=>l.hosts.length)],[6,[19,1,0,2]]);
   // Ajouter, refuser une saisie fausse, puis retirer.
   await go(t);await page.click('#lgAdd');await page.fill('#lgRuleName','ARCHIVAGE À JOUR');await page.fill('#lgRuleSoftware','Lecteur Demo');await page.click('#lgRuleSave');
   assert.match(await t.text('#lgRuleError'),/porte déjà ce nom/);await page.fill('#lgRuleName','Lecteur');await page.fill('#lgRuleMinimum','récente');await page.click('#lgRuleSave');assert.match(await t.text('#lgRuleError'),/Version minimale invalide/);
   await page.fill('#lgRuleMinimum','3.1');await page.selectOption('#lgRuleSites',['Dépôt Est']);await page.selectOption('#lgRuleGroups',['wxdemo-bureau']);await t.shot('app-regle');await page.press('#lgRuleMinimum','Enter');await settle(t);assert.equal(await page.isVisible('#lgRule'),false,'Entrée enregistre');
   assert.deepEqual((await t.calls('SaveStyle')).filter(q=>q.style.software).at(-1).style.software.at(-1),{name:'Lecteur',kind:'expected',software:'Lecteur Demo',minimum:'3.1',sites:['Dépôt Est'],groups:['wxdemo-bureau']});
   assert.match(await t.text('#lgRulesNote'),/1 règle modifiée depuis la lecture/);
   await page.locator('[id="lg.rulesTable"] tbody tr',{hasText:'Lecteur Demo'}).getByRole('button',{name:'Modifier…'}).click();await page.click('#lgRuleRemove');await page.locator('#confirmDialog[open]').waitFor();
   if(await page.isVisible('#confirmReviewed'))await page.check('#confirmReviewed');await page.click('#approve');await settle(t);
   assert.equal((await t.calls('SaveStyle')).filter(q=>q.style.software).at(-1).style.software.length,4);
   // Sans groupes rendus par WAPT, la règle par groupe reste inconnue partout.
   await page.evaluate(()=>{natif.revision++;wxSource.hosts(()=>{},true)});
   await t.waiting('hosts');await page.evaluate(()=>{const q=natif.take('hosts');natif.reply(q,natif.park())});await settle(t);
   await page.click('#lgCompare');await t.answer('fleetRead',{...READ,groups:null});for(let i=0;i<4;i++)await t.answer('fleetSoftware',ANSWER);await settle(t);
   assert.deepEqual((await grid(t,'rules')).find(r=>r[0]==='Bureau').slice(1,4),['0','45','0']);assert.match(await t.text('#lgRulesNote'),/ne donne pas les groupes/);
   // Widget dans un tableau de Supervision.
   await page.evaluate(()=>show('Supervision'));await settle(t)
  }await t.end();
  t=await start(browser,{hosts,page:'Applications',style:{software:[{name:'Approché',kind:'forbidden',software:'Archiveur'}]}});{const {page}=t;
   await pressed(t,'rules');await page.click('#lgCompare');await t.answer('fleetRead',READ);await t.answer('fleetSoftware',ANSWER);await settle(t);
   assert.match(await t.text('#lgRulesNote'),/Règle « Approché » : aucun logiciel ne porte exactement ce nom\. Vus : Archiveur Demo, Archiveur Demo Pro/);assert.equal(await page.evaluate(()=>wxApplications.gaps().doubt),1);
   // Un nom mal écrit ne laisse pas croire que tout est conforme.
   await page.click('#lgCompare');await t.answer('fleetSoftware',{name:'x',names:0,rows:[],truncated:false});await settle(t);
   assert.match(await t.text('#lgRulesNote'),/Règle « Approché » : aucun logiciel de ce nom n’a été trouvé dans le parc\. Vérifiez l’orthographe/);
   await page.click('#lgCompare');await t.waiting('fleetSoftware');await page.click('#lgCompareStop');await t.answer('fleetSoftware',null,{ok:false,error:'Opération arrêtée.'});await settle(t);
   assert.match(await t.text('#lgRulesNote'),/^Lecture arrêtée\. Toujours affiché : la comparaison précédente\. Lu à/)
  }await t.end();
  const board={active:'b1',boards:[{id:'b1',title:'Logiciels',widgets:[{id:'w1',metric:'software-gaps',title:'Écarts de logiciels',section:'Logiciels',type:'number',size:'compact',filter:'all',limit:6,threshold:null}],slides:[]}]};
  t=await start(browser,{hosts,page:'Parc',style:{software:list.slice(0,2)}});{const {page}=t;
   await page.evaluate(board=>{const park=natif.park;natif.park=()=>({...park(),supervision:board});natif.revision++;wxSource.hosts(()=>{},true)},board);
   await t.waiting('hosts');await page.evaluate(()=>{const q=natif.take('hosts');natif.reply(q,natif.park())});await settle(t);
   await page.evaluate(()=>show('Supervision'));await page.waitForTimeout(250);assert.match(await t.text('#Supervision'),/Comparez d’abord la liste dans Logiciels et correctifs/,'Rien de comparé n’est pas zéro');
   await page.evaluate(()=>show('Applications'));await settle(t);await pressed(t,'rules');await page.click('#lgCompare');await t.answer('fleetRead',READ);for(let i=0;i<2;i++)await t.answer('fleetSoftware',ANSWER);await settle(t);
   const picked=await page.evaluate(()=>{show('Supervision');return wxApplications.gaps().lines.map(l=>l.hosts.length)});assert.deepEqual(picked,[19,1]);await page.waitForTimeout(250);
   assert.match(await t.text('#Supervision'),/Écarts de logiciels 20 /);await t.shot('app-supervision');
   // Le nombre du tableau ouvre exactement ces postes.
   await page.locator('[data-wid=w1] .sv-go').click();await settle(t);const seen=await scope(t);assert.deepEqual([seen.page,seen.shown.length,seen.checked],['Postes',20,0])
  }await t.end();

  // --- 3. Un correctif : seule la réponse de WAPT dit « manquant ».
  const updates=[{kb:'KB5062553',titles:['Mise à jour cumulative 2026-12'],product:'Windows 11',severity:'Critical'},{kb:'KB5000001',titles:['Outil de suppression'],product:'Windows 11',severity:''}];
  const line2=(n,status)=>({uuid:uuid(n),kb:'KB5062553',title:'Mise à jour cumulative 2026-12',status,date:status==='OK'?'2026-12-12T09:00:00':''});
  t=await start(browser,{hosts,page:'Applications'});{const {page}=t;
   await pressed(t,'updates');await page.fill('#lgUpdate','cumulative');await page.click('#lgUpdateFind');
   await t.answer('fleetUpdates',{updates,unnumbered:4,truncated:false});await t.answer('fleetRead',READ);
   await t.answer('fleetUpdate',{kb:'KB5062553',known:true,rows:[...ids(1,20).map((_,i)=>line2(i+1,'OK')),line2(21,'MISSING'),line2(22,'MISSING'),line2(23,'PENDING_REBOOT'),line2(24,'BIDULE')],stray:0,truncated:false});await settle(t);
   assert.equal((await t.calls('fleetUpdate'))[0].arg,'KB5062553');
   assert.equal(await t.text('#lgUpdateActions'),'Installé · 20 Manquant · 2 Redémarrage attendu · 1 État non reconnu · 1 Non cité · 16 Inconnu · 8 Exporter les postes');
   assert.match(await t.text('#lgUpdateNote'),/1 analyse de plus de 30 jours/);
   // Les cases de sélection et les colonnes déplacées ne changent pas le sens des cellules.
   const updatesGrid=page.locator('[id="lg.updatesTable"]');
   for(const [key,value] of [['product','Windows 11'],['severity','Critique']]){
    const column=await updatesGrid.locator('th[data-column="'+key+'"]').evaluate(th=>th.cellIndex);
    assert.equal((await grid(t,'updates'))[0][column],value,key)
   }
   await t.shot('app-correctif');
   // L’export garde les 48 fiches, même les trois dont l’identité est douteuse.
   await page.click('#lgUpdateExport');const file=(await t.calls('ExportTable')).at(-1);await t.answer('ExportTable',{message:'Fichier enregistré.'});assert.deepEqual([file.rows.length,file.rows.filter(r=>r[2]==='Inconnu').length],[48,8]);
   await page.click('#lgUpdateActions [data-state=missing]');await settle(t);assert.deepEqual((await scope(t)).shown,['PC-DEMO-021','PC-DEMO-022']);
   await go(t);await page.fill('#lgUpdate','KB7777777');await page.click('#lgUpdateFind');await settle(t);
   assert.match(await t.text('#lgUpdateNote'),/WAPT ne connaît pas « KB7777777 »\. Cela ne dit pas qu’il manque.*4 correctifs sans numéro KB ne se cherchent pas ici/);assert.equal(await page.isVisible('#lgUpdateDetail'),false);
   assert.deepEqual([(await t.calls('fleetUpdates')).length,(await t.calls('fleetUpdate')).length],[1,1])
  }await t.end();
  t=await start(browser,{hosts,page:'Applications'});{const {page}=t;
   await pressed(t,'updates');await page.fill('#lgUpdate','KB5062553');await page.click('#lgUpdateFind');
   await t.answer('fleetUpdates',{error:'WAPT a refusé cette lecture (403). Soit WAPT Windows Update est arrêté sur ce serveur, soit votre compte ou la licence ne le permet pas.',closed:false});await settle(t);
   assert.match(await t.text('#lgUpdateNote'),/Windows Update est arrêté/);assert.equal((await t.calls('fleetRead')).length,0)
  }await t.end();

  // Le redémarrage se lit par poste. Sans réponse de WAPT, il est inconnu et non nul.
  for(const [reboot,said,shown] of [[{[uuid(1)]:true,[uuid(2)]:false,[uuid(3)]:true,[uuid(30)]:true},'Redémarrage attendu · 2',['PC-DEMO-001','PC-DEMO-003']],[null,'Redémarrage attendu · –',null]]){
   t=await start(browser,{hosts,page:'Applications'});const {page}=t,button=page.locator('#lgUpdateActions [data-state=reboot]');
   await pressed(t,'updates');await page.fill('#lgUpdate','5062553');await page.click('#lgUpdateFind');await t.answer('fleetUpdates',{updates,truncated:false});await t.answer('fleetRead',{...READ,reboot});
   await t.answer('fleetUpdate',{kb:'KB5062553',known:true,rows:[line2(1,'OK'),line2(2,'OK'),line2(3,'MISSING'),line2(4,'OK')],stray:0,truncated:false});await settle(t);
   assert.equal(await button.innerText(),said);assert.deepEqual((await grid(t,'patch')).slice(0,4).map(r=>r[3]),reboot?['Attendu','Non','Attendu','–']:['–','–','–','–']);
   if(shown){await button.click();await settle(t);assert.deepEqual((await scope(t)).shown,shown)}else assert.match(await button.getAttribute('data-why'),/ne dit pas/);
   await t.end()
  }

  // --- 4. Des valeurs d’audit : sélection visible, lots de vingt, arrêt, refus.
  t=await start(browser,{hosts,page:'Applications'});{const {page}=t;
   await pressed(t,'audit');assert.equal(await page.isDisabled('#lgAuditRead'),true);assert.match(await t.text('#lgAuditNote'),/Cochez des postes dans Postes/);
   await page.evaluate(()=>{show('Postes');wxPostes.recheck(wxSource.current().hosts)});await settle(t);
   await page.click('#machineFleetAudit');await settle(t);assert.equal(await t.on(),'Applications');
   assert.match(await t.text('#lgAuditNote'),/3 postes cochés avec une identité à vérifier\. Ils ne seront pas lus/);assert.equal(await t.text('#lgAuditRead'),'Lire 45 postes');
   assert.match(await t.text('#Applications [data-pane=audit]'),/Aucune clé confirmée ne donne encore l’état du démarrage sécurisé/);
   const columns=['UEFI','Constructeur du BIOS','Version du BIOS','Date du BIOS','Modèle'];
   const lot=async(more={})=>{await t.waiting('fleetAudit');const q=(await t.calls('fleetAudit')).at(-1);await t.answer('fleetAudit',{preset:'secureBoot',columns,truncated:false,rows:q.arg.uuids.map((u,i)=>({uuid:u,read:true,date:'2026-12-30T08:00:00',values:i?['Pris en charge','Fabricant Demo','1.7','2024-03-21','Portable']:['','','','','']})),...more});return q.arg};
   await page.click('#lgAuditRead');assert.equal(await page.isDisabled('#lgAudit'),true,'Le choix attend la fin de la lecture');const sizes=[];for(let i=0;i<3;i++)sizes.push((await lot({truncated:i===1})).uuids.length);await settle(t);
   assert.deepEqual(sizes,[20,20,5]);assert.match(await t.text('#lgAuditNote'),/^45 postes lus\..*Limite atteinte dans 1 lot.*Lu à \d\d:\d\d$/);
   const cells=await grid(t,'audit');assert.deepEqual(cells.find(r=>r[0]==='PC-DEMO-001').slice(2,3),['–']);assert(cells.some(r=>r[1]==='Date du BIOS'&&r[2]==='21/03/2024'));await t.shot('app-audit');
   // Un filtre retrouve les postes d’une valeur, et ouvre ceux-là seulement.
   assert.equal(await page.isDisabled('#lgAudit'),false);await page.fill('#lgAuditFilter','uefi –');assert.equal(await t.text('#lgAuditOpen'),'Ouvrir dans Postes · 3');
   await page.click('#lgAuditOpen');await settle(t);assert.deepEqual((await scope(t)).shown,['PC-DEMO-001','PC-DEMO-021','PC-DEMO-041']);await go(t);await pressed(t,'audit');
   // Des postes cochés mais cachés par un filtre ne se lisent pas, et le bouton dit pourquoi.
   await page.evaluate(()=>{wxPostes.open('');wxPostes.recheck(wxSource.current().hosts)});await page.fill('#machineQuery','PC-DEMO-00');await page.waitForFunction(()=>wxPostes.visible().length<20);await go(t);
   assert.match(await page.getAttribute('#lgAuditRead','data-why'),/masquée par le filtre/);
   await page.evaluate(()=>{show('Postes')});await page.fill('#machineQuery','');await page.waitForFunction(()=>wxPostes.visible().length===48);await go(t);
   // Arrêter garde ce qui est lu et dit ce qui manque.
   await page.click('#lgAuditRead');await lot();await t.waiting('fleetAudit');await page.click('#lgAuditStop');await t.answer('fleetAudit',null,{ok:false,error:'Opération arrêtée.'});await settle(t);
   assert.match(await t.text('#lgAuditNote'),/^20 postes lus.*Lecture arrêtée\. 25 postes non lus/);assert.equal((await t.calls('fleetAudit')).length,5);
   for(const code of ['refusé cette lecture (403)','n’existe pas sur ce serveur WAPT (404)']){
    await page.click('#lgAuditRead');await t.answer('fleetAudit',{error:'Cette lecture · '+code+'.',closed:false});await settle(t);
    assert((await t.text('#lgAuditNote')).includes(code)&&/45 postes non lus/.test(await t.text('#lgAuditNote')))
   }
   // Les clés présentes se lisent sans valeur.
   await page.selectOption('#lgAudit','keys');await page.click('#lgAuditRead');for(let i=0;i<3;i++)await t.answer('fleetAudit',{preset:'keys',columns:null,rows:i?[]:[{uuid:uuid(1),section:'demo',key:'etat',date:''}],truncated:false});await settle(t);
   assert.deepEqual((await grid(t,'audit'))[0],['PC-DEMO-001','demo / etat','Non lue','–']);
   // Un poste sans aucune clé garde sa ligne.
   assert.deepEqual((await grid(t,'audit'))[1],['PC-DEMO-002','–','–','–']);assert.match(await t.text('#lgAuditNote'),/^45 postes lus\. « – » : aucune clé reçue/);
   // Un autre compte ne retrouve rien, même d’une lecture partie avant lui.
   await pressed(t,'software');await page.fill('#lgSoftware','archiveur');await page.click('#lgFind');await t.waiting('fleetRead');
   await page.evaluate(()=>{const s=wxSource.current();window.dispatchEvent(new CustomEvent('wxData',{detail:{...s,user:'autre'}}))});
   await t.answer('fleetRead',READ);await settle(t);assert.equal((await t.calls('fleetSoftware')).length,0);assert.equal(await t.text('#lgFindNote'),'');
   await page.evaluate(()=>window.dispatchEvent(new Event('wxLogout')));await settle(t);assert.equal(await page.isVisible('#Applications .segment'),false)
  }await t.end();

  // --- 5. Chaque case coupe son écran, ses raccourcis et sa demande.
  for(const [off,shown] of [[['fleetSoftware'],['updates','audit']],[['softwareRules'],['software','updates','audit']],[['fleetUpdate'],['software','rules','audit']],[['fleetAudit'],['software','rules','updates']]]){
   t=await start(browser,{hosts,page:'Applications',style:{disabled:off}});
   assert.deepEqual(await t.page.evaluate(()=>[...document.querySelectorAll('#Applications [data-tab]')].filter(b=>b.offsetParent).map(b=>b.dataset.tab)),shown,off[0]);
   if(off[0]==='fleetAudit'){await t.page.evaluate(()=>{show('Postes');wxPostes.recheck(wxSource.current().hosts.slice(0,2))});await settle(t);assert.equal(await t.page.isVisible('#machineFleetAudit'),false);assert.equal(await t.page.evaluate(()=>send('Api',{op:'fleetAudit',arg:{}})),false)}
   await t.end()
  }
  t=await start(browser,{hosts,page:'Parc',style:{disabled:['Applications']}});
  assert.equal(await t.page.evaluate(()=>{wxApplications.open('audit');return document.body.dataset.page}),'Parc');
  for(const op of ['fleetRead','fleetSoftware','fleetUpdates','fleetUpdate','fleetAudit'])await t.page.evaluate(op=>send('Api',{op}),op);
  await t.end();

  // --- 6. Petite et grande fenêtres, clair et sombre : rien ne déborde.
  for(const theme of ['light','dark'])for(const [width,height] of [[1366,768],[900,600]]){
   t=await start(browser,{hosts,page:'Applications',theme,viewport:{width,height},style:{software:list}});const {page}=t,shot=name=>t.shot(['app',name,theme,width].join('-'));
   const flat=async name=>{const over=await page.evaluate(()=>{const m=document.getElementById('main');return m.scrollWidth-m.clientWidth});assert(over<=1,name+' déborde de '+over+' px en '+width);await shot(name)};
   await page.fill('#lgSoftware','archiveur');await page.click('#lgFind');await t.answer('fleetRead',READ);await t.answer('fleetSoftware',ANSWER);await settle(t);
   await page.locator('[id="lg.groupsTable"] tbody button').first().click();await settle(t);await flat('logiciel');
   await pressed(t,'rules');await page.click('#lgCompare');for(let i=0;i<4;i++)await t.answer('fleetSoftware',ANSWER);await settle(t);await flat('regles');
   await page.click('#lgAdd');await settle(t);await flat('regle');await page.click('#lgRuleCancel');
   await pressed(t,'updates');await page.fill('#lgUpdate','cumulative');await page.click('#lgUpdateFind');await t.answer('fleetUpdates',{updates});await t.answer('fleetUpdate',{kb:'KB5062553',rows:[line2(1,'OK'),line2(2,'MISSING')]});await settle(t);await flat('correctif');
   await page.evaluate(()=>{show('Postes');wxPostes.recheck(wxSource.current().hosts.slice(0,3))});await settle(t);await shot('postes');await page.click('#machineFleetAudit');await settle(t);await page.click('#lgAuditRead');
   await t.answer('fleetAudit',{columns:['UEFI','Date du BIOS'],rows:ids(1,3).map(u=>({uuid:u,values:['','2024-03-21'],date:'2026-12-30T08:00:00'}))});await settle(t);await flat('audit');
   await t.end()
  }
  console.log('OK  logiciel, attendus et interdits, correctif et valeurs d’audit dans tout le parc')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
