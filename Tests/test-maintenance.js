'use strict';
// Maintenance d’un poste : ligne commune, cache, journaux, file, horaires repliés, constats après un
// redémarrage, noms proposés. Tout est fictif, aucune demande ne sort de la page.
const assert=require('node:assert/strict'),{chromium}=require('playwright'),{start}=require('./natif-lectures');
const NOW=Date.parse('2026-10-12T08:00:00'),MIN=60000,DAY=86400000,MIO=2**20,GIO=2**30;
const A='pc-lab-0001.wxdemo.local',B='pc-lab-0002.wxdemo.local',UUID='00000000-0000-4000-8000-000000000001';
const DIR='\\\\'+A+'\\c$\\WXDEMOAPP\\wapt\\private\\cache',LOGS='\\\\'+A+'\\c$\\WXDEMOAPP\\wapt\\log';
const PACKS=[{name:'demo-suite_3.1-2_x64_PROD.wapt',size:4*GIO,at:NOW-2*DAY},{name:'demo-outil_1.0-1_all_PROD.wapt',size:0,at:NOW-40*DAY},
 {name:'demo-suite_3.0-9_x64_PROD.wapt',size:2*GIO,at:NOW-90*DAY},{name:'demo-cassé_1.0-1_all_PROD.wapt',size:null,at:null}];
const cache=(more={})=>({path:DIR,rows:PACKS.slice(0,3),count:3,bytes:6*GIO,oldest:NOW-90*DAY,unread:0,...more});
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  let t=await start(browser,{viewport:{width:1366,height:768},clock:true}),{page}=t;
  let settle=()=>page.clock.runFor(150);
  const to=(name,view)=>page.evaluate(([name,view])=>{wxSource.selectTarget(wxSource.current().hosts.find(h=>h.fqdn===name));show(view)},[name,view]);
  const facts=q=>page.locator(q+' .pn-facts>div').evaluateAll(l=>l.map(n=>[...n.children].map(x=>x.innerText.replace(/\s+/g,' ').trim())));
  const rows=id=>page.locator('#'+id+'Table tbody tr:not(.tw-space)').evaluateAll(l=>l.map(r=>[...r.cells].map(c=>c.innerText.replace(/\s+/g,' ').trim())));
  const line=async()=>Object.fromEntries((await facts('#mtLine')).map(([k,v])=>[k.toLowerCase(),v]));

  // Une seule ligne pour les trois vues : poste, agent, contact et heure de chaque lecture.
  await to(A,'Service');await settle();
  assert.deepEqual(await line(),{poste:'PC-LAB-0001','agent wapt':'2.6.1','dernier contact':'12/10/2026 08:00 · à l’instant',service:'Pas encore lu',cache:'Pas encore lu',journaux:'Pas encore lu'});
  // Service manuel puis automatique, chacun avec son heure.
  for(const mode of ['Manuel','Automatique']){
   await t.click('[data-job=Service]');await t.answer('Service',{state:'En cours d’exécution',mode,path:'C:\\WXDEMOAPP\\wapt\\waptservice.exe'});await settle();
   assert.equal(await page.textContent('#serviceMode'),mode);assert.equal((await line()).service,'Lu à 08:00')
  }

  // La file avertit. Elle ne bloque jamais le redémarrage du service.
  const restart=page.locator('[data-job=RestartService]');
  assert.match(await t.text('#svcNote'),/File WAPT non vérifiée/);assert(await restart.isEnabled());
  await t.click('#svcQueue');await t.answer('inventory',{uuid:UUID,queue:{state:'busy',ageSeconds:65,message:'Deux tâches en cours au dernier relevé.'}});await settle();
  assert.match(await t.text('#svcNote'),/Deux tâches en cours au dernier relevé\. Relevé de 1 min au moment de la lecture\. Un redémarrage du service peut interrompre une installation\. Lu à 08:00/);
  assert.match(await page.getAttribute('#svcNote','class'),/warning/);assert(await restart.isEnabled());await t.shot('service-occupe');
  await t.click('#svcQueue');await t.answer('inventory',{uuid:UUID,queue:{state:'quiet',ageSeconds:30,message:'Aucune tâche au dernier relevé.'}});await settle();
  assert.match(await t.text('#svcNote'),/Aucune tâche au dernier relevé\..*Une tâche peut commencer après la lecture\./);assert.doesNotMatch(await page.getAttribute('#svcNote','class'),/warning/);
  await page.clock.runFor(121000);assert.match(await t.text('#svcNote'),/File WAPT non vérifiée/);assert(await restart.isEnabled());
  await t.click('#svcQueue');await t.answer('inventory',{},{ok:false,error:'Accès refusé par WAPT (403).'});await settle();
  assert.match(await t.text('#svcNote'),/non vérifiée/);assert.match(await t.status(),/403/);

  // Horaires repliés, avec le mode, la durée et la révision en cours.
  assert(await page.isHidden('#hrsBody'));assert.equal(await page.getAttribute('#hrsFold','aria-expanded'),'false');
  assert.equal(await t.text('#hrsBrief'),'Par créneaux · 14 h / semaine · révision 1');await t.shot('service-replie');
  await t.click('#hrsFold');assert(await page.isVisible('#hrsEditor'));assert.equal(await t.text('#hrsFold'),'Replier');
  await page.fill('#hrsRelease','7');await t.click('#hrsAlways');await t.click('#hrsFold');
  assert.equal(await t.text('#hrsBrief'),'Toujours actif · 168 h / semaine · révision 7');assert(await page.isHidden('#hrsBody'));

  // Cache : le dossier s’ouvre avant toute analyse, et l’écran le dit.
  await page.evaluate(()=>show('Cache'));await settle();
  assert.equal(await t.text('#cacheFirst'),'Sans analyse préalable');assert.match(await t.text('#cacheFiles'),/Aucune lecture de ce dossier/);
  assert(await page.isHidden('#cachePurge').catch(()=>true));assert.equal(await page.locator('#cachePurge').count(),0,'Le vidage est livré éteint');
  assert.equal(await page.evaluate(()=>send('PurgeCache',{seen:{}})),false);
  await t.click('[data-job=OpenCache]');await t.answer('OpenCache',{message:'Ouverture demandée dans l’Explorateur.'});await settle();assert.equal((await t.calls('Cache')).length,0);
  await t.click('[data-job=Cache]');await t.answer('Cache',cache({rows:PACKS,count:4,unread:1}));await settle();
  assert(await page.isHidden('#cacheFirst'));assert.equal(await page.textContent('#cachePath'),DIR);
  // Une taille non lue reste un tiret et finit la liste dans les deux sens. Zéro octet est une vraie taille.
  const names=async()=>(await rows('cacheList')).map(r=>r[0].split('_')[0]+' '+r[0].split('_')[1]);
  assert.deepEqual(await names(),['demo-suite 3.1-2','demo-outil 1.0-1','demo-suite 3.0-9','demo-cassé 1.0-1']);
  let list=await rows('cacheList');assert.deepEqual(list[3].slice(1),['–','–','–']);assert.deepEqual([list[1][1],list[1][3]],['0 octet','Vide']);
  assert.match(await t.text('#cacheFiles'),/Un fichier n’a pas donné sa taille|1 fichier n’a pas donné sa taille/);assert.match((await facts('#cacheFiles'))[0][1],/^Au moins 6 Gio À vérifier$/);
  const sort=key=>page.locator('#cacheListTable th[data-column='+key+'] .tw-sort').click();
  await sort('size');assert.deepEqual(await names(),['demo-outil 1.0-1','demo-suite 3.0-9','demo-suite 3.1-2','demo-cassé 1.0-1']);
  await sort('size');assert.deepEqual(await names(),['demo-suite 3.1-2','demo-suite 3.0-9','demo-outil 1.0-1','demo-cassé 1.0-1']);
  await sort('name');assert.equal((await names())[0],'demo-cassé 1.0-1');await sort('at');assert.equal((await names()).at(-1),'demo-cassé 1.0-1');
  assert.equal((await t.calls('Cache')).length,1,'Trier ne relit rien');
  await t.click('[data-job=Cache]');await t.answer('Cache',cache());await settle();
  list=await rows('cacheList');assert.match(list.find(r=>r[0].includes('3.1-2'))[3],/^67 % du volume · 2 fichiers de ce paquet$/);
  assert.deepEqual((await facts('#cacheFiles')).slice(0,3).map(f=>f[1]),['6 Gio À vérifier','3','14/07/2026 08:00 · il y a 2 mois']);await t.shot('cache');
  // Le seuil choisi s’enregistre et le clavier reste sur la liste.
  await page.focus('#cacheLimit');await page.selectOption('#cacheLimit','10');await settle();
  assert.deepEqual((await t.calls('SaveStyle')).at(-1).style,{cacheLimit:10});assert.equal((await facts('#cacheFiles'))[0][1],'6 Gio');
  assert.equal(await page.evaluate(()=>document.activeElement.id),'cacheLimit');

  // Journaux : les deux sources restent, par poste et par source.
  await page.evaluate(()=>show('Journaux'));await settle();
  await t.click('#readLogs');await t.answer('Journaux',{path:LOGS,rows:[{name:'waptservice.log',size:5*MIO,at:NOW-MIN},{name:'waptservice.log.1',size:3*MIO,at:NOW-5*DAY}],count:2,bytes:8*MIO,oldest:NOW-5*DAY,unread:0});await settle();
  assert.match((await rows('logsList'))[0].at(-1),/^63 % du volume · Écrit récemment$/);await t.shot('journaux-agent');
  await t.click('#logsWxq');await settle();assert.match(await t.text('#logsFiles'),/Aucune lecture/);assert.equal(await t.text('#logsFirst'),'Sans analyse préalable');
  await t.click('#readLogs');assert.equal((await t.calls('Journaux')).at(-1).wxq,true);
  await t.answer('Journaux',{path:'\\\\'+A+'\\c$\\WXQ\\WXLOGS',rows:[{name:'rapport.log',size:2048,at:NOW-3*DAY}],count:1,bytes:2048,oldest:NOW-3*DAY,unread:0});await settle();
  assert.deepEqual((await rows('logsList')).map(r=>r[0]),['rapport.log']);assert.equal((await line())['rapports wxq'],'Lu à 08:02');
  await t.click('#logsWapt');await settle();assert.deepEqual((await rows('logsList')).map(r=>r[0]),['waptservice.log','waptservice.log.1']);
  await to(B,'Journaux');await settle();assert.match(await t.text('#logsFiles'),/Aucune lecture/);assert.equal(await page.textContent('#logsPath'),'');
  await page.clock.runFor(11*MIN);await to(A,'Journaux');await settle();
  // Relevé vieux : la liste revient, avec sa vraie heure.
  assert.deepEqual((await rows('logsList')).map(r=>r[0]),['waptservice.log','waptservice.log.1']);assert.equal((await line()).journaux,'Lu à 08:02 · ancien');
  assert.equal((await t.calls('Journaux')).length,2);await t.shot('journaux-ancien');
  await page.evaluate(()=>window.dispatchEvent(new Event('wxCredentialsChanged')));await settle();assert.match(await t.text('#logsFiles'),/Aucune lecture/);

  // Après un redémarrage, deux constats séparés.
  await page.evaluate(()=>show('Reboot'));await settle();
  const proof=async()=>(await facts('#rebootProof')).map(f=>f[1]);
  assert.deepEqual(await proof(),['– Non observé dans cette fenêtre.','– Non lu dans cette fenêtre.']);
  await t.click('#restart');const q=(await t.calls('Restart')).at(-1);
  await page.evaluate(q=>natif.emit({action:'Confirmation',ok:true,rid:q.rid,data:{operation:'Restart',token:'jeton',question:'Forcer le redémarrage ?',effects:['Le poste redémarre.'],untouched:['Rien d’autre.']}}),q);await settle();
  await page.check('#confirmReviewed');await t.click('#approve');await settle();
  await page.clock.runFor(3*MIN);const back=await page.evaluate(()=>Date.now());
  await t.answer('Restart',{verified:false,message:'Retour réseau observé. Nouveau démarrage Windows non confirmé.',back},{effect:'uncertain'});await settle();
  let said=await proof();assert.match(said[0],/^12\/10\/2026 08:\d\d · à l’instant Observé pendant le suivi\.$/);assert.equal(said[1],'– Non lu dans cette fenêtre.');
  // Le retour observé reste, mais un essai raté ensuite dit pourquoi au même endroit.
  await t.click('#rebootNet');await t.answer('Network',{},{ok:false,error:'Réseau indisponible.'});await settle();
  assert.match((await proof())[0],/Observé pendant le suivi\. Dernier essai : Réseau indisponible\.$/);
  const known=async(at,mots)=>{
   await t.click('#checkBoot');await t.answer('inventory',{uuid:UUID,inventory:'2026-10-12T08:20:00',tree:{host_metrics:at?{last_bootup_time:at}:{}}});await settle();said=await proof();assert.match(said[1],mots)
  };
  await known('2026-10-11T07:00:00',/11\/10\/2026 07:00 · hier Avant votre demande Relevé WAPT du 12\/10\/2026 08:20/);
  await known('',/^– Date absente du relevé WAPT\.$/);
  // Le démarrage vient des mesures du poste. Elles sont souvent plus fraîches que l’inventaire complet.
  await t.click('#checkBoot');await t.answer('inventory',{uuid:UUID,inventory:'2026-10-05T09:00:00',tree:{host_metrics:{last_bootup_time:'2026-10-12T06:30:00',updated_on:'2026-10-12T07:50:00'}}});await settle();
  assert.match((await proof())[1],/^12\/10\/2026 06:30 .* Relevé WAPT du 12\/10\/2026 07:50$/);
  // Deux minutes avant la demande : l’écart d’horloge suffit à l’expliquer.
  await known(new Date(back-5*MIN).toISOString(),/Trop proche de votre demande pour conclure/);await t.shot('redemarrage-proche');
  await known(new Date(back-30000).toISOString(),/Après votre demande/);assert.match(said[0],/Observé pendant le suivi/);await t.shot('redemarrage');
  await t.click('#rebootNet');await t.answer('Network',{DNS:'192.0.2.1',Ping:'3 ms',Warning:''});await settle();assert.match((await proof())[0],/^3 ms Lu à 08:\d\d$/);assert.equal(await t.kind(),'ok');
  // Un nom introuvable, ou une autre adresse, ne passe pas pour un retour du poste.
  for(const [answer,want] of [[{DNS:'Non résolu',Ping:'Non testé',Warning:'Nom non résolu. Vérifiez le nom du poste, le réseau ou le VPN.'},/^Non testé Lu à 08:\d\d · Nom non résolu\./],[{DNS:'192.0.2.77',Ping:'3 ms',Warning:''},/^3 ms Lu à 08:\d\d · L’adresse 192\.0\.2\.77 n’est pas celle de l’inventaire WAPT \(192\.0\.2\.1\)\. Vérifiez qu’il s’agit du bon poste\.$/]]){
   await t.click('#rebootNet');await t.answer('Network',answer);await settle();assert.match((await proof())[0],want);assert.equal(await t.kind(),'warn')
  }
  await t.shot('redemarrage-doute');
  await to(B,'Reboot');await settle();assert.deepEqual(await proof(),['– Non observé dans cette fenêtre.','– Non lu dans cette fenêtre.']);

  // Noms proposés : huit au plus, avec site et état, entièrement au clavier. Aucune lecture ne part.
  await page.evaluate(()=>show('Accueil'));await settle();
  const before=(await page.evaluate(()=>natif.calls.length)),options=()=>page.locator('#tgList [role=option]').allInnerTexts().then(l=>l.map(v=>v.replace(/\s+/g,' ').trim()));
  await page.fill('#target','lab-00');assert.equal((await options()).length,8);assert.equal((await options())[0],'PC-LAB-0001 Centre · Joignable · À mettre à jour');
  assert.match(await t.text('#tgList'),/Encore 32 postes\. Continuez à écrire\./);await t.shot('noms');
  await page.keyboard.press('ArrowDown');await page.keyboard.press('ArrowDown');
  assert.equal(await page.getAttribute('#target','aria-activedescendant'),'tgOption1');assert.equal(await page.locator('#tgOption1').getAttribute('aria-selected'),'true');
  await page.keyboard.press('Enter');assert.equal(await page.inputValue('#target'),B);assert(await page.isHidden('#tgList'));
  assert.equal(await page.evaluate(()=>natif.calls.length),before,'Choisir un nom ne lit rien');
  await page.fill('#target','PC-LAB-0003');assert(await page.isHidden('#tgList'),'Nom complet : rien à proposer');
  await page.fill('#target','0004');await page.keyboard.press('Escape');assert(await page.isHidden('#tgList'));assert.equal(await page.inputValue('#target'),'0004');
  await page.keyboard.press('ArrowUp');await page.keyboard.press('Enter');assert.equal(await page.inputValue('#target'),'pc-lab-0004.wxdemo.local');
  await page.fill('#target','192.0.2.7');assert.equal((await options())[0].split(' ')[0],'PC-LAB-0007');await page.locator('#tgOption0').click();assert.equal(await page.inputValue('#target'),'pc-lab-0007.wxdemo.local');
  await page.fill('#target','introuvable');assert(await page.isHidden('#tgList'));
  // Sans choix, Entrée garde son rôle d’avant.
  const tests=(await t.calls('Network')).length;
  await page.fill('#target','lab-00');await page.keyboard.press('Enter');assert(await page.isHidden('#tgList'));assert.equal((await t.calls('Network')).length,tests+1);await t.answer('Network',{DNS:'Non résolu',Ping:'Non testé',Warning:''});
  await t.end();

  // Vidage allumé par le réglage : inventaire d’abord, question de Rust, volume relu.
  t=await start(browser,{viewport:{width:1366,height:768},clock:true,style:{enabled:['cachePurge'],cacheLimit:2,disabled:['targetHints','queueCheck']}});page=t.page;settle=()=>page.clock.runFor(150);
  await to(A,'Cache');await settle();
  const purge=page.locator('#cachePurge');assert(await purge.isDisabled());assert.match(await purge.getAttribute('data-why'),/Analysez d’abord/);assert.equal(await page.inputValue('#cacheLimit'),'2');
  const read=async data=>{await t.click('[data-job=Cache]');await t.answer('Cache',data);await settle()};
  await read(cache({unread:1}));assert.match(await purge.getAttribute('data-why'),/n’a pas été lue/);
  await read(cache({rows:[],count:0,bytes:0,oldest:null}));assert.match(await purge.getAttribute('data-why'),/déjà vide/);assert.match(await t.text('#cacheFiles'),/Aucun paquet dans ce dossier/);
  await read(cache());assert(await purge.isEnabled());
  const wipe=async approve=>{
   await purge.click();await settle();const q=(await t.calls('PurgeCache')).at(-1);
   assert.deepEqual([q.target,q.seen],[A,{path:DIR,count:3,bytes:6*GIO}]);
   await page.evaluate(q=>natif.emit({action:'Confirmation',ok:true,rid:q.rid,data:{operation:'PurgeCache',token:'jeton-'+q.rid,question:'Vider le cache WAPT de '+q.target+' ? 3 paquets, 6,0 Gio dans '+q.seen.path+'.',label:'Vider le cache',effects:['Les paquets .wapt du dossier affiché sont supprimés, un par un.','L’agent peut les télécharger de nouveau en cas de besoin.'],untouched:['Les logiciels installés ne sont pas retirés.']}}),q);await settle();
   if(approve){await page.check('#confirmReviewed');await t.shot('vidage')}
   await t.click(approve?'#approve':'#cancelConfirm');await settle()
  };
  await wipe(false);await t.answer('PurgeCache',{},{ok:false,error:'Opération annulée.',effect:'none'});await settle();assert.equal((await rows('cacheList')).length,3,'Annuler garde l’inventaire');
  await wipe(true);await t.answer('PurgeCache',{removed:1,freed:4*GIO,complete:false,Confirmed:true,Partial:true,message:'Arrêt sur demo-suite_3.0-9_x64_PROD.wapt : suppression refusée, fichier peut-être utilisé par l’agent. 1 paquet sur 3 supprimé, 4,0 Gio libérés.',left:{count:2,bytes:2*GIO,oldest:NOW-90*DAY}},{effect:'partial'});await settle();
  assert.match(await t.status(),/Arrêt sur demo-suite_3\.0-9.*Volume relu : 2 Gio\./);assert.equal(await t.kind(),'warn');
  assert.deepEqual((await facts('#cacheFiles')).slice(0,2).map(f=>f[1]),['2 Gio','2']);assert.match(await t.text('#cacheFiles'),/Relancez l’analyse pour voir les fichiers restants/);assert.match(await purge.getAttribute('data-why'),/Relancez l’analyse avant/);assert.equal((await rows('cacheList')).length*await page.locator('#cacheListTable').isVisible(),0);await t.shot('vidage-partiel');
  // Une réponse perdue laisse le cache inconnu. Rien ne repart.
  await read(cache());await wipe(true);await t.answer('PurgeCache',{},{ok:false,error:'Liaison perdue. Relisez le cache.',effect:'uncertain'});await settle();
  assert.match(await purge.getAttribute('data-why'),/Analysez d’abord/);assert.equal((await t.calls('PurgeCache')).length,3);
  // Déblocage : l’âge du relevé avance à l’écran et l’accord tombe après deux minutes, ou à la cinquième minute du relevé WAPT.
  const age=()=>page.locator('#wxRepair .rp-metrics .rp-tile').nth(3).locator('strong').innerText(),agreed=page.locator('#repairVerified'),go=page.locator('#repairRestart');
  const fresh=async seconds=>{
   await t.click('#repairInventory');await t.answer('inventory',{uuid:UUID,tree:{wapt:{host_status:'TO-UPGRADE'}},queue:{state:'quiet',ageSeconds:seconds,message:'Aucune tâche au dernier relevé.'}});await settle();
   await t.click('#repairService');await t.answer('Service',{state:'En cours d’exécution',mode:'Automatique',path:''});await settle();
   assert(await agreed.isEnabled());await agreed.check();assert(await go.isEnabled())
  };
  await page.evaluate(name=>{const h=wxSource.current().hosts.find(h=>h.fqdn===name);wxGestes.of('host',h).find(g=>g.id==='repair').run(h)},A);
  await fresh(30);assert.match(await page.locator('#wxRepair .rp-metrics .rp-tile').nth(2).innerText(),/À mettre à jour$/,'Aucun code interne');
  await page.clock.runFor(61000);assert.equal(await age(),'1 min');assert(await agreed.isChecked());await t.shot('deblocage-frais');
  await page.clock.runFor(60000);assert(!await agreed.isChecked());assert(await agreed.isDisabled());assert(await go.isDisabled());
  assert.match(await t.text('#wxRepair'),/Relevé lu il y a plus de deux minutes\. Relisez la file\./);await t.shot('deblocage-vieux');
  await fresh(250);await page.clock.runFor(52000);assert(!await agreed.isChecked());assert.match(await t.text('#wxRepair'),/Relevé WAPT de plus de cinq minutes\. Relisez la file\./);
  assert.equal((await t.calls('RestartService')).length,0);await t.click('#repairClose');
  // Fonctions coupées : ni noms proposés, ni vérification de la file.
  await page.fill('#target','lab-00');assert(await page.isHidden('#tgList'));await to(A,'Service');await settle();assert(await page.isHidden('#svcQueue'));assert.match(await t.text('#svcNote'),/non vérifiée/);
  await t.end();

  // Deux connexions sans lien dans la fenêtre de compte.
  t=await start(browser,{viewport:{width:1366,height:768}});page=t.page;await to(A,'Service');
  await page.locator('#accessLogin').click();
  let sides=await facts('#accessSides');assert.deepEqual(sides.map(s=>s[1]),['Compte commun temporaire Sert aux outils Windows et à l’annuaire, jusqu’à la fermeture de WAPTEXT.','technicien Indépendante. Rien ne change ici.']);await t.shot('compte');
  await page.check('#accessRemember');assert.match((await facts('#accessSides'))[0][1],/^Profil enregistré/);await t.click('#accessCancel');await t.end();

  for(const [name,options] of [['petit-sombre',{viewport:{width:900,height:600},theme:'dark',style:{theme:'dark',enabled:['cachePurge']}}],['petit-clair',{viewport:{width:900,height:600}}],['grand-sombre',{viewport:{width:1366,height:768},theme:'dark',style:{theme:'dark'}}]]){
   const s=await start(browser,options),p=s.page;
   const fits=async why=>assert.equal(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth&&document.documentElement.scrollHeight<=innerHeight&&document.querySelector('main').scrollWidth<=document.querySelector('main').clientWidth),true,name+' '+why);
   await p.evaluate(name=>{wxSource.selectTarget(wxSource.current().hosts.find(h=>h.fqdn===name));show('Cache')},A);
   const now=await p.evaluate(()=>Date.now()),fresh=cache({rows:PACKS.slice(0,3).map(r=>({...r,at:r.at-NOW+now})),oldest:now-90*DAY});
   await s.click('[data-job=Cache]');await s.answer('Cache',fresh);await fits('cache');await s.shot('cache-'+name);
   await p.evaluate(()=>show('Service'));await fits('service');await s.shot('service-'+name);
   await p.evaluate(()=>show('Reboot'));await fits('redémarrage');await s.shot('redemarrage-'+name);
   await p.fill('#target','lab-00');await s.shot('noms-'+name);await s.end()
  }
 }finally{await browser.close()}
 console.log('Maintenance OK · ligne commune, cache, vidage, journaux, file, horaires, redémarrage, noms proposés')
})().catch(e=>{console.error(e);process.exit(1)});
