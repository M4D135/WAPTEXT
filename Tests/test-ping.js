'use strict';
// Vue Ping continu : courbe et résumé, adresses de réveil, test d’une sélection. Mesures et postes fictifs.
const {chromium}=require('playwright'),assert=require('node:assert/strict'),{start}=require('./natif-lectures.js');
const A='pc-lab-0001.wxdemo.local',B='pc-lab-0002.wxdemo.local',NOW=Date.parse('2026-10-12T08:00:00');
const sample=(i,ms,address='192.0.2.1')=>({at:NOW+i*1000,address,ms});
const answers=list=>({lines:list.map(m=>'08:00:'+String((m.at-NOW)/1000).padStart(2,'0')+'    '+m.address+'    '+(m.ms===null?'Sans réponse ICMP':m.ms+' ms')),samples:list,canStop:true,status:'Mesure en cours'});

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME,headless:true});
 try{
  const t=await start(browser,{viewport:{width:1366,height:768},clock:true,count:120}),{page}=t;
  const settle=()=>page.clock.runFor(150),facts=()=>page.locator('#pgStats .pn-facts>div').evaluateAll(n=>Object.fromEntries(n.map(d=>[d.children[0].textContent,d.children[1].textContent])));
  const go=name=>page.evaluate(name=>{wxSource.selectTarget(wxSource.current().hosts.find(h=>h.fqdn===name));show('Ping')},name),last=name=>t.calls(name).then(c=>c.at(-1));
  const NONE={'Réponses':'–',Perte:'–',Minimum:'–',Moyenne:'–',Maximum:'–','Durée':'–'};

  // Avant toute mesure : des tirets, rien à copier.
  await go(A);await settle();
  assert.deepEqual(await facts(),NONE);assert(await page.locator('#pgChart').isHidden());
  assert.deepEqual([await page.isDisabled('#copyPing'),await page.isDisabled('#pgExport')],[true,true]);
  await t.click('#startPing');await settle();
  assert.deepEqual(await last('Ping').then(q=>[q.target,q.ip]),[A,false]);
  // Pendant la mesure, la vue reste utilisable et son bouton devient l’arrêt.
  assert.deepEqual([await page.isVisible('#startPing'),await page.evaluate(()=>[document.activeElement.id,document.getElementById('Ping').inert])],[false,['pgHalt',false]]);
  // Une seule réponse ne donne ni moyenne ni durée.
  await t.progress('Ping',answers([sample(0,12)]));await settle();
  assert.deepEqual(await facts(),{...NONE,'Réponses':'1 sur 1',Perte:'0 · 0 %'});assert.equal(await page.locator('#pgChart .ms-dot').count(),1);
  // Une croix par perte, la courbe s’interrompt. Les compteurs cumulent.
  await t.progress('Ping',answers([sample(1,20),sample(2,null),sample(3,16),sample(4,40),sample(5,null)]));await settle();
  assert.deepEqual(await facts(),{'Réponses':'4 sur 6',Perte:'2 · 33,3 %',Minimum:'12 ms',Moyenne:'22 ms',Maximum:'40 ms','Durée':'5 s'});
  assert.deepEqual([await page.locator('#pgChart .ms-loss').count(),await page.locator('#pgChart .ms-curve').count()],[2,2]);
  assert.match(await page.getAttribute('#pgChart svg','aria-label'),/6 envois, 4 réponses, 2 pertes/);
  assert.match(await t.text('#pingLog'),/08:00:00 192\.0\.2\.1 12 ms/);
  await t.shot('ping-1');
  // Seules quatre-vingts mesures restent dessinées, le résumé garde tout.
  await t.progress('Ping',answers(Array.from({length:90},(_,i)=>sample(6+i,10+i))));await settle();
  assert.equal((await facts())['Réponses'],'94 sur 96');assert.equal((await facts())['Durée'],'1 min 35 s');
  assert.equal((await page.getAttribute('#pgChart .ms-curve','d')).split('L').length,80);
  // La copie commence par le résumé et dit qu’elle s’arrête aux dernières. L’export garde tout, pertes comprises.
  await t.click('#copyPing');await settle();
  const text=(await last('Copy')).text.split('\r\n');
  assert.match(text[0],new RegExp('^Ping de '+A+' du 12/10/2026 08:00:00 au 12/10/2026 08:01:35$'));assert.equal(text[1],'96 envois, 94 réponses, 2 pertes (2,1 %)');assert.match(text[2],/^Minimum 10 ms, moyenne /);assert.equal(text[4],'Les 80 dernières mesures :');assert.equal(text.length,85);
  await t.click('#pgExport');
  const saved=await last('ExportTable');assert.deepEqual(saved.columns,['Heure','Adresse','Latence (ms)','Résultat']);assert.equal(saved.rows.length,96);assert.equal(saved.rows.filter(r=>r[3]==='Sans réponse ICMP').length,2);assert.deepEqual(saved.rows.at(-1),['12/10/2026 08:01:35','192.0.2.1','99','Réponse']);
  await t.answer('ExportTable',{message:'96 lignes enregistrées dans mesures.csv.'});await settle();assert.match(await t.status(),/96 lignes enregistrées/);
  // Un refus d’écraser se lit tel quel, les mesures restent.
  await t.click('#pgExport');await t.answer('ExportTable',{}, {ok:false,error:'Ce fichier existe déjà. Choisissez un autre nom.'});await settle();
  assert.match(await t.status(),/existe déjà/);assert.equal((await facts())['Réponses'],'94 sur 96');
  // Changer de poste efface tout. La mesure de l’ancien n’entre pas dans le nouveau.
  await go(B);await settle();assert.deepEqual(await facts(),NONE);assert(await page.isVisible('#startPing'));
  await t.progress('Ping',answers([sample(100,5)]));await settle();assert.deepEqual(await facts(),NONE);
  await go(A);await settle();await t.click('#pgHalt');assert.equal((await last('Stop')).rid,(await last('Ping')).rid);await settle();assert(await page.isDisabled('#pgHalt'));
  await t.answer('Ping',{message:'Ping arrêté.'});await settle();assert(await page.isVisible('#startPing'));await go(B);await settle();

  // Adresses de réveil : inventaire à part, liste vide et refus se lisent différemment.
  assert.match(await t.text('#pgWake'),/Adresses MAC de l’inventaire –/i);assert.match(await t.text('#pgWake'),/pas encore lues/);
  await t.click('#pgWakeRead');const asked=await last('wakeInfo');assert.equal(asked.arg,'00000000-0000-4000-8000-000000000002');
  await t.answer('wakeInfo',{uuid:asked.arg,broadcast:{'192.0.2.255':['02:00:00:00:00:02']},relays:['PC-LAB-0009']});await settle();
  assert.match(await t.text('#pgWake'),/192\.0\.2\.255 02:00:00:00:00:02/);assert.match(await t.text('#pgWake'),/Relais de réveil connectés : PC-LAB-0009\./);
  await t.shot('ping-2');
  await t.click('#pgWakeRead');await t.answer('wakeInfo',{uuid:asked.arg,broadcast:{},relays:[]});await settle();
  assert.match(await t.text('#pgWake'),/ne connaît aucune adresse de réveil/);assert.match(await t.text('#pgWake'),/Aucun relais de réveil connecté/);
  await t.click('#pgWakeRead');await t.answer('wakeInfo',{uuid:asked.arg,broadcastError:'Droit insuffisant.',relaysError:'Droit insuffisant.'});await settle();
  assert.match(await t.text('#pgWake'),/Adresses non lues\. Droit insuffisant\./);assert.match(await t.text('#pgWake'),/Relais de réveil non lus\. Droit insuffisant\./);assert(!/aucune adresse/i.test(await t.text('#pgWake')));
  await go(A);await settle();assert.match(await t.text('#pgWake'),/pas encore lues/);

  // Test d’une sélection, depuis Postes. Le bouton dit pourquoi il est gris.
  assert.match(await page.getAttribute('#pgRun','data-why'),/Cochez d’abord/);
  await page.evaluate(()=>show('Postes'));assert(await page.locator('#machinePing').isHidden());
  const boxes=page.locator('#machineTable tbody input[type=checkbox]');for(const i of [0,1,2,3])await boxes.nth(i).evaluate(n=>n.click());
  await t.click('#machinePing');await settle();
  assert.equal(await t.on(),'Ping');
  const batch=await last('PingBatch');assert.equal(batch.targets.length,4);assert.deepEqual(batch.targets[0],{key:'00000000-0000-4000-8000-000000000001',name:A,ip:'192.0.2.1'});
  const lot=()=>page.locator('#pgLotTable tbody tr').evaluateAll(n=>n.map(r=>[...r.children].map(c=>c.textContent)));
  assert.deepEqual((await lot()).map(r=>r[4]),Array(4).fill('Non testé'));
  await t.progress('PingBatch',{stats:'2 / 4',done:2,total:4,canStop:true,status:'Test de connexion en cours…',results:[{key:batch.targets[0].key,state:'ok',address:'192.0.2.1',ms:3,detail:''},{key:batch.targets[1].key,state:'silent',address:'198.51.100.7',ms:null,detail:''}]});await settle();
  assert.deepEqual((await lot()).slice(0,2),[['PC-LAB-0001',A,'192.0.2.1','3 ms','Répond','–'],['PC-LAB-0002',B,'198.51.100.7','–','Ne répond pas','Adresse différente de l’inventaire WAPT (192.0.2.2)']]);
  assert.match(await t.text('#pgCounts'),/^2 sur 4 postes testés/);assert(await page.isDisabled('#pgSave'));
  // Un second test ne part pas pendant le premier. L’arrêt laisse les autres « Interrompu ».
  assert.equal(await page.evaluate(()=>wxPing.test(wxPostes.selected())),false);
  await t.click('#pgStop');assert.equal((await last('Stop')).rid,batch.rid);await settle();
  await t.answer('PingBatch',{done:2,total:4,stopped:true,message:'Test interrompu · 2 postes testés sur 4.'});await settle();
  assert.deepEqual((await lot()).map(r=>r[4]),['Répond','Ne répond pas','Interrompu','Interrompu']);assert.equal((await t.calls('PingBatch')).length,1);
  await t.shot('ping-3');
  // L’export est exactement le tableau affiché, dans son ordre.
  await page.locator('#pgLotTable th[data-column=c3] .tw-sort').click();await settle();await page.locator('#pgLotTable th[data-column=c4] .tw-sort').click();await settle();
  await t.click('#pgSave');const sheet=await last('ExportTable');
  assert.deepEqual(sheet.columns,['Poste','Nom DNS','Adresse','Latence','Résultat','Remarque']);assert.deepEqual(sheet.rows,(await lot()).map(r=>r.map((v,i)=>i===5&&v==='–'?'':v)));
  await t.answer('ExportTable',{message:'4 lignes enregistrées dans test.csv.'});await settle();
  // Le résultat ramène à Postes sur les postes concernés, sans rien cocher de plus.
  await page.locator('#pgCounts button',{hasText:'Ne répond pas'}).click();await settle();
  assert.equal(await t.on(),'Postes');assert.equal(await page.locator('#machineTable tbody tr').count(),1);assert.match(await t.text('#machineScope'),/Test de connexion · Ne répond pas/);
  // Cent postes au plus.
  await page.evaluate(()=>{wxPostes.open('');});await settle();await t.click('#machineAll');await settle();
  assert(await page.isDisabled('#machinePing'));await page.evaluate(()=>show('Ping'));await settle();
  assert.match(await page.getAttribute('#pgRun','data-why'),/Cent postes au plus\. 120 sont cochés/);
  // Fermer la session efface les adresses et les noms.
  await page.evaluate(()=>wxSource.expire());await settle();assert(await page.locator('#pgLotBox').isHidden());assert.match(await page.getAttribute('#pgWakeRead','data-why'),/Chargez d’abord le parc/);
  await t.end();

  // Fonctions coupées : aucune entrée ne reste.
  const off=await start(browser,{style:{disabled:['pingBatch','wakeInfo']}});
  await off.page.evaluate(()=>show('Ping'));assert(await off.page.locator('#pgBatch').isHidden());assert(await off.page.locator('#pgWake').isHidden());
  await off.page.evaluate(()=>show('Postes'));await off.page.locator('#machineTable tbody input[type=checkbox]').first().check();assert(await off.page.locator('#machinePing').isHidden());
  await off.end();
  // Le panneau du réveil est dans la Boîte à outils. Sans elle, aucun bouton n’y mène.
  for(const [key,seen] of [['Toolbox',true],['wakeInfo',false]]){
   const shut=await start(browser,{style:{disabled:[key]}});
   await shut.page.evaluate(name=>{wxSource.selectTarget(wxSource.current().hosts.find(h=>h.fqdn===name));show('Ping')},A);
   assert.deepEqual([await shut.page.locator('#pgWake').isVisible(),await shut.page.locator('#pgWakeGo').isVisible()],[seen,false],key);await shut.end()
  }
  for(const [name,options] of [['ping-petit-sombre',{viewport:{width:900,height:600},theme:'dark',style:{theme:'dark'}}],['ping-petit-clair',{viewport:{width:900,height:600}}],['ping-sombre',{viewport:{width:1366,height:768},theme:'dark',style:{theme:'dark'}}]]){
   const s=await start(browser,options);
   await s.page.evaluate(name=>{wxSource.selectTarget(wxSource.current().hosts.find(h=>h.fqdn===name));show('Ping')},A);await s.click('#startPing');
   await s.progress('Ping',answers(Array.from({length:60},(_,i)=>sample(i,i%17===9?null:8+(i*7)%23))));
   assert.equal(await s.page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth&&document.documentElement.scrollHeight<=innerHeight),true,name);await s.shot(name);
   await s.answer('Ping',{message:'Ping arrêté.'});await s.page.evaluate(()=>document.getElementById('pgBatch').scrollIntoView());await s.shot(name+'-bas');await s.end()
  }
 }finally{await browser.close()}
 console.log('Ping OK · courbe, résumé, copie, export, adresses de réveil et test d’une sélection')
})().catch(e=>{console.error(e);process.exit(1)});
