'use strict';
// Panneau commun des gestes sur un poste : lecture datée, envoi confirmé, registre des gestes. Tout est fictif.
const {chromium}=require('playwright'),assert=require('node:assert/strict'),{start}=require('./natif-lectures.js');
const HOST='pc-lab-0001.wxdemo.local',OTHER='pc-lab-0002.wxdemo.local';
// Les panneaux livrés sont éteints par leurs cases : l’essai ne porte que sur ceux déclarés ici.
const quiet=page=>page.evaluate(()=>{
 const own=wxGestes.all().filter(g=>wxPanneau.panels().includes(g.id)).flatMap(g=>g.features).filter(key=>key!=='Toolbox');
 window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:[...new Set(own)]}}))
});
// Un geste de démonstration : il lit des services et en relance un.
const declare=page=>page.evaluate(()=>{
 const P=wxPanneau;
 P.add({id:'essai',title:'Services Windows',icon:'settings',help:'Lit cinq services du poste.',label:'Lire les services',
  action:'Diagnostic',params:()=>({kind:'Materiel'}),words:['relancer'],menu:true,gesture:'Relancer un service…',
  draw(data,body,p){
   body.append(P.facts([['Poste',p.host],['Réponse',null],['Durée','12 ms','mesure unique']]),
    P.list({caption:'Services du poste',columns:[{title:'Service',cell:r=>r.name},{title:'Âge',num:true,cell:r=>r.age},
     {title:'',act:true,cell:r=>P.write('Relancer…','rotate',()=>p.act('RestartService',{service:r.name},{after:d=>d.services&&p.put({services:d.services})}),{reason:r.why||''})}],
     rows:data.services,empty:'Aucun service lu.'}))
  }});
 P.add({id:'autre',title:'Sessions ouvertes',icon:'user',help:'Lit les sessions du poste.',action:'Diagnostic',params:()=>({kind:'Profils'}),draw(data,body){body.append(P.list({caption:'Sessions',columns:[{title:'Personne',cell:r=>r.user}],rows:data.sessions||[],empty:'Aucune session ouverte.'}))}})
});
const SERVICES=[{name:'Spooler',age:3},{name:'W32Time',age:null,why:'Ce service est désactivé.'}];
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME,headless:true});
 try{
  const t=await start(browser,{viewport:{width:1366,height:768},clock:true}),{page}=t;
  const settle=()=>page.clock.runFor(120),card=q=>t.text('#pn-essai '+q);
  // Sans aucun panneau allumé, ni onglet ni entrée de menu.
  await page.evaluate(()=>show('Toolbox'));await quiet(page);await settle();
  assert.equal(await page.isVisible('#at-poste-tab'),false);
  assert.equal(await page.evaluate(()=>wxGestes.of('host',{name:'X'}).some(g=>g.id==='panels')),false);
  await declare(page);await settle();
  assert.equal(await page.isVisible('#at-poste-tab'),true);
  await page.focus('#at-diagnostic-tab');await page.keyboard.press('ArrowRight');
  assert.equal(await page.getAttribute('#at-poste-tab','aria-selected'),'true');
  assert.deepEqual(await page.locator('.pn-grid button:visible').allInnerTexts(),['Services Windows','Sessions ouvertes']);

  // Sans poste, rien ne part.
  await t.click('[data-panneau=essai]');await settle();
  assert.equal((await t.calls('Diagnostic')).length,0);assert.match(await t.status(),/Renseignez le poste/);
  assert.equal(await card('.between small'),'Pas encore lu');

  // Depuis le registre : le poste est choisi, le panneau s’ouvre et lit.
  const run=(id,name)=>page.evaluate(([id,name])=>wxGestes.of('host',wxSource.current().hosts.find(h=>h.fqdn===name)).find(g=>g.id===id).run(wxSource.current().hosts.find(h=>h.fqdn===name)),[id,name]);
  await page.evaluate(()=>show('Postes'));await run('essai',HOST);await settle();
  assert.equal(await t.on(),'Toolbox');
  const first=(await t.calls('Diagnostic')).at(-1);assert.deepEqual([first.target,first.kind],[HOST,'Materiel']);
  await t.answer('Diagnostic',{services:SERVICES});await settle();
  assert.match(await card('.between small'),/^Lu à \d\d:\d\d$/);
  // Une valeur absente se lit « – », dans les faits comme dans le tableau.
  assert.deepEqual(await page.locator('#pn-essai .pn-facts dd').allInnerTexts(),[HOST,'–','12 ms\nmesure unique']);
  assert.deepEqual(await page.locator('#pn-essai tbody td.num').allInnerTexts(),['3','–']);
  assert.equal(await page.locator('#pn-essai caption').innerText(),'Services du poste');
  assert.deepEqual(await page.locator('#pn-essai thead th').evaluateAll(n=>n.map(x=>x.scope)),['col','col','col']);
  const write=page.locator('#pn-essai [data-write]');
  assert.equal(await write.nth(1).isDisabled(),true);assert.equal(await write.nth(1).getAttribute('data-why'),'Ce service est désactivé.');
  await t.shot('panneau-lu');

  // Un échec garde la lecture précédente et le dit.
  await t.click('[data-lire=essai]');await t.answer('Diagnostic',{},{ok:false,error:'Accès WMI refusé.'});await settle();
  assert.match(await card('.note'),/Accès WMI refusé\. La lecture précédente reste affichée\./);
  assert.equal(await page.locator('#pn-essai tbody tr').count(),2);

  // Envoi : confirmation de Rust, libellé du bouton donné par Rust, une seule demande.
  const ask=async approve=>{
   await write.first().click();await settle();
   const q=(await t.calls('RestartService')).at(-1);assert.deepEqual([q.target,q.service],[HOST,'Spooler']);
   await page.evaluate(q=>natif.emit({action:'Confirmation',ok:true,rid:q.rid,data:{operation:'RestartService',token:'jeton',question:'Relancer Spooler ?',label:'Relancer Spooler',effects:['Le service s’arrête.'],untouched:['Le poste ne redémarre pas.']}}),q);
   await settle();
   assert.equal(await t.text('#approve'),'Relancer Spooler');
   if(approve)await page.check('#confirmReviewed');
   await t.click(approve?'#approve':'#cancelConfirm');await settle();
   await page.waitForFunction(()=>natif.calls.some(q=>q.action==='Decision'))
  };
  await ask(false);await t.answer('RestartService',{},{ok:false,error:'Opération annulée.',effect:'none'});await settle();
  // Rien n’est parti : la lecture affichée n’a pas vieilli.
  assert.match(await card('.between small'),/^Lu à \d\d:\d\d$/);
  await ask(true);await t.answer('RestartService',{},{ok:false,error:'Réponse perdue.',effect:'uncertain'});await settle();
  assert.match(await card('.between small'),/avant votre dernière action/);
  await ask(true);await t.answer('RestartService',{message:'Impression : redémarrage confirmé.',services:[{name:'Spooler',age:0}]},{effect:'done'});await settle();
  assert.match(await card('.between small'),/^Lu à \d\d:\d\d$/);assert.equal(await page.locator('#pn-essai tbody tr').count(),1);
  assert.match(await t.status(),/redémarrage confirmé/);

  // Changer de panneau garde la lecture. Changer de poste l’efface.
  await t.click('[data-panneau=autre]');await t.answer('Diagnostic',{sessions:[]});await settle();
  assert.equal(await page.isVisible('#pn-essai'),false);assert.match(await t.text('#pn-autre .pn-body'),/Aucune session ouverte/);
  await t.click('[data-panneau=essai]');await settle();
  assert.equal(await page.locator('#pn-essai tbody tr').count(),1);assert.equal((await t.calls('Diagnostic')).length,3);
  await run('autre',OTHER);await settle();
  assert.equal(await page.locator('#pn-essai tbody tr').count(),0);assert.equal((await t.calls('Diagnostic')).at(-1).target,OTHER);
  // Réponse d’un poste quitté entre-temps : écartée.
  await page.evaluate(name=>{const n=document.getElementById('target');n.value=name;n.dispatchEvent(new Event('input',{bubbles:true}))},HOST);
  await t.answer('Diagnostic',{sessions:[{user:'LABO\\demo2'}]});await settle();
  assert.equal(await page.locator('#pn-autre tbody tr').count(),0);assert.match(await t.status(),/La cible a changé/);
  // Sans lecture de ce poste, aucun envoi.
  assert.equal(await page.evaluate(()=>wxPanneau.open('essai')),true);await settle();
  const sent=(await t.calls('RestartService')).length;
  await t.answer('Diagnostic',{services:SERVICES});await settle();
  await page.evaluate(()=>window.dispatchEvent(new Event('wxCredentialsChanged')));await settle();
  assert.equal(await page.locator('#pn-essai tbody tr').count(),0);assert.equal((await t.calls('RestartService')).length,sent);

  // Le menu contextuel ne reçoit que les gestes marqués, et l’entrée commune.
  await page.evaluate(()=>show('Postes'));await settle();
  await page.locator('#machineTable tbody tr').first().click({button:'right'});await settle();
  const entries=await page.locator('#wxMenu [data-command]').evaluateAll(n=>n.map(x=>x.dataset.command));
  assert.ok(entries.includes('panels')&&entries.includes('essai')&&!entries.includes('autre'),entries.join());
  await page.locator('#wxMenu [data-command=panels]').click();await settle();
  assert.equal(await t.on(),'Toolbox');assert.equal(await page.getAttribute('#at-poste-tab','aria-selected'),'true');

  // Lecture seule : le bouton d’envoi est neutralisé et dit pourquoi.
  await t.click('[data-panneau=essai]');await t.answer('Diagnostic',{services:SERVICES});await settle();
  await t.click('#wxReadOnly');await t.answer('ReadOnly',{on:true});await settle();
  assert.equal(await write.first().getAttribute('aria-disabled'),'true');
  await write.first().click({force:true});await settle();assert.equal((await t.calls('RestartService')).length,sent);
  assert.match(await t.status(),/Lecture seule activée/);
  // Seule une demande WAPT parle de la session. Fermée, elle laisse le relevé affiché, périmé.
  const gone='Session WAPT expirée (HTTP 401). Reconnectez-vous.';
  assert.deepEqual(await page.evaluate(r=>[wxPanneau.closed('Diagnostic',r),wxPanneau.closed('Api',r),!!wxSource.current()],{ok:false,closed:true,error:gone,stale:{stamp:'12/10/2026 07:58:00',reason:gone,open:false,cause:'session'}}),[false,true,true]);
  await settle();assert.match(await t.text('#wxCoupure'),/^Relevé périmé\. /);assert.equal(await t.status(),gone);
  // Boîte à outils coupée : plus d’onglet, plus de geste, plus d’ouverture indirecte.
  const reads=(await t.calls('Diagnostic')).length;
  await page.evaluate(()=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['Toolbox']}})));await settle();
  assert.equal(await page.evaluate(()=>wxPanneau.open('essai')),false);
  assert.equal(await page.evaluate(()=>wxGestes.of('host',{name:'X'}).some(g=>['panels','essai','autre'].includes(g.id))),false);
  assert.equal((await t.calls('Diagnostic')).length,reads);
  await t.end();

  for(const [name,options] of [['petit-sombre',{viewport:{width:900,height:600},theme:'dark',style:{theme:'dark'}}],['petit-clair',{viewport:{width:900,height:600}}]]){
   const s=await start(browser,options);await quiet(s.page);await declare(s.page);
   await s.page.evaluate(name=>wxPanneau.open('essai',wxSource.current().hosts.find(h=>h.fqdn===name)),HOST);
   await s.answer('Diagnostic',{services:SERVICES});
   assert.equal(await s.page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true,name);
   await s.shot('panneau-'+name);await s.end()
  }
  console.log('Panneau commun OK · lecture datée, envoi confirmé, cible, lecture seule, interrupteurs')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
