'use strict';
// Dossier de sortie d’un poste : lectures, liens, export et absence de toute action d’écriture. Données fictives.
// Les règles de chaque ligne sont éprouvées dans test-sortie.js.
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const {start}=require('./natif-lectures.js');
const uuid=n=>'00000000-0000-4000-8000-'+String(n).padStart(12,'0');
const stock=(n,wapt={})=>({uuid:uuid(n),text:'Fictif',inventory:'2026-10-12T06:00:00Z',contact:'2026-10-12T07:00:00Z',tree:{host_info:{system_manufacturer:'Exemple',system_productname:'Portable A',serial_nr:'SN-0001'},host_metrics:{},
 wapt:{running_tasks_count:0,pending_install_count:2,pending_install_complete:true,pending_remove_count:0,pending_upgrade_count:0,errors_count:1,...wapt}}});
const card={Name:'PC-LAB-0001',DNS:'pc-lab-0001.wxdemo.local',DN:'CN=PC-LAB-0001,OU=Est,DC=wxdemo,DC=local',Enabled:true,OS:'Windows 11',Changed:'2026-10-01T08:00:00Z',LapsExpires:'2026-11-02T10:00:00Z',Groups:[]};
async function desk(browser,options={}){
 const t=await start(browser,{count:12,clock:true,init:{notes:true},...options}),{page}=t;
 await t.answer('notes',{revision:1,rows:[{kind:'host',id:uuid(1),name:'PC-LAB-0001',label:'stock',text:'Rendu',reminder:'',created:'2026-10-01',updated:'2026-10-01'}]});
 await t.answer('warranties',{revision:1,rows:[{serial:'SN-0001',bought:'2023-10-20',end:'2026-10-20',supplier:'Fournisseur Essai',note:'',uuid:uuid(1),created:'2026-10-01',updated:'2026-10-01'}]});
 t.row=async key=>(await page.locator('#soSheet tr[data-key='+key+'] td').first().innerText()).replace(/\s+/g,' ');
 t.gesture=n=>page.evaluate(n=>{const h=wxSource.current().hosts[n-1],g=wxGestes.of('host',h).find(g=>g.id==='exitFolder');if(!g)return 'absent';if(g.reason)return g.reason;g.run(h);return ''},n);
 return t
}
const suites={
 async complet(browser){
  const t=await desk(browser),{page}=t;
  await page.evaluate(()=>wxFiche.open(wxSource.current().hosts[0],'Résumé'));await t.click('#hostAct');await page.locator('button:visible',{hasText:'Préparer un retrait…'}).click();
  // Un nom d’image inconnu se dessine comme « info » sans rien dire.
  assert.deepEqual(await page.evaluate(()=>{const info=icon('info').innerHTML,h=wxSource.current().hosts[0];return [...wxGestes.of('host',h).filter(g=>['exitFolder','compareSite','warranty'].includes(g.id)).map(g=>icon(g.icon)),...document.querySelectorAll(':is(#soDialog,#waDialog,#waImport,#cmDialog,#ivCopy) button svg')].filter(n=>n.innerHTML===info).length}),0);
  assert.equal(await t.text('#soTitle'),'Dossier de sortie · PC-LAB-0001');assert.match(await t.row('serial'),/^Inconnu Inventaire du poste non lu/);assert.match(await t.row('directory'),/^Inconnu Annuaire non lu/);
  await t.answer('inventory',stock(1));assert.equal(await t.row('serial'),'SN-0001');assert.match(await t.row('queue'),/^2 tâches en attente · 1 erreur/);assert.match(await t.row('warranty'),/^Jusqu’au 20 octobre 2026 · SN-0001/);assert.equal(await t.row('note'),'En stock · Rendu');
  await t.click('#soCard');await t.answer('DirectoryCard',card);assert.match(await t.row('directory'),/^Actif CN=PC-LAB-0001/);assert.match(await t.row('laps'),/^Expire le 2 novembre 2026 Date seule/);
  assert.match(await t.text('#soSaid'),/points à vérifier/);await t.shot('dossier');
  // Une relecture refusée garde la première et dit pourquoi.
  await t.click('#soCard');await t.answer('DirectoryCard',{},{ok:false,error:'Accès refusé.'});assert.match(await t.row('directory'),/^Actif/);assert.match(await t.text('#soSaid'),/Annuaire · Accès refusé/);
  // L’export porte l’avertissement en première ligne et ce qui se lit à l’écran.
  assert.match(await t.text('#soDialog'),/Fichier privé : contient le nom du poste et de la personne/);
  await t.click('#soSave');await t.waiting('ExportTable');const q=(await t.calls('ExportTable')).at(-1);
  assert.match(q.columns[0],/^Fichier privé/);assert(q.rows.every(r=>r.length===q.columns.length));assert.deepEqual(q.rows[0],['Donnée','Valeur','État','Remarque']);assert(q.rows.some(r=>r[0]==='Numéro de série'&&r[1]==='SN-0001'));assert.doesNotMatch(JSON.stringify(q),/supprim/i);
  await t.answer('ExportTable',{message:'20 lignes enregistrées dans dossier.csv.'});assert.match(await t.text('#soTold'),/20 lignes/);
  // Aucun bouton d’écriture. Tout ce qui est parti est une lecture ou l’export.
  const names=await page.locator('#soDialog button:visible').allInnerTexts();assert(!names.some(n=>/supprim|retirer|désactiv|effacer|renommer/i.test(n)),names.join());assert.equal(await page.locator('#soDialog [data-write]').count(),0);
  const sent=await page.evaluate(()=>natif.calls.filter(q=>!['Init','SaveStyle','LastView','Taskbar'].includes(q.action)).map(q=>q.op||q.action));
  assert.deepEqual([...new Set(sent)].filter(v=>!['probe','connect','notes','warranties','inventory','DirectoryCard','ExportTable'].includes(v)),[]);
  // Chaque ligne mène à son écran, sur ce poste.
  for(const [key,view] of [['name','Postes'],['contact','Accueil'],['serial','Inventaire'],['directory','Accueil'],['laps','Laps']]){
   await page.locator('#soSheet tr[data-key='+key+'] button').click();assert(await page.isHidden('#soDialog'));assert.equal(await t.on(),view,key);if(key!=='name')assert.equal(await page.inputValue('#target'),'pc-lab-0001.wxdemo.local');
   await page.waitForFunction(()=>!document.getElementById('soSheet').textContent);assert.equal(await t.gesture(1),'')
  }
  assert.equal(await page.evaluate(()=>wxPostes.selected().length),0);assert.match(await t.row('directory'),/^Actif/,'Ce qui est lu reste lu');
  await t.end()
 },
 async incomplet(browser){
  const t=await desk(browser,{hosts:Array.from({length:6},(_,i)=>({name:'PC-LAB-000'+(i+1),fqdn:'pc-lab-000'+(i+1)+'.wxdemo.local',uuid:uuid(i>3?5:i+1),site:'Est',user:i?'':'LABO\\demo',ip:'',status:'',version:'',reachable:'',audit:'',model:'',os:'',ou:'',relationUsers:[],inventory:'',contact:''}))}),{page}=t;
  assert.equal(await t.gesture(2),'');await t.answer('inventory',{},{ok:false,error:'Aucun relevé disponible dans WAPT.'});
  for(const key of ['contact','inventory','model','serial','status','queue','user','directory','laps','warranty'])assert.match(await t.row(key),/^Inconnue?\b/,key);
  assert.equal(await t.row('note'),'Aucune');assert.match(await t.text('#soSaid'),/^10 données inconnues · Inventaire · Aucun relevé disponible/);await t.shot('dossier-inconnu');
  // Une réponse d’un poste quitté ne remplit pas le dossier d’un autre.
  await t.click('#soStock');await page.keyboard.press('Escape');assert.equal(await t.gesture(3),'');
  await page.waitForFunction(()=>natif.waiting.filter(q=>q.op==='inventory').length===2);
  await page.evaluate(()=>{const late=n=>natif.waiting.find(q=>q.op==='inventory'&&q.arg.endsWith(n)),say=(q,serial)=>natif.reply(q,{uuid:q.arg,tree:{host_info:{serial_nr:serial},wapt:{}}});say(late('3'),'SN-0003');say(late('2'),'SN-AUTRE')});await page.clock.runFor(50);
  assert.equal(await t.text('#soTitle'),'Dossier de sortie · PC-LAB-0003');assert.equal(await t.row('serial'),'SN-0003');assert.doesNotMatch(await t.text('#soSaid'),/autre fiche|en cours/);
  await page.keyboard.press('Escape');assert.match(await t.gesture(5),/UUID à vérifier/);assert.equal(await page.evaluate(()=>wxDossier.open(wxSource.current().hosts[4])),false);
  // Masqué, le compte ne sort ni à l’écran ni dans le fichier. Coupée, la fonction disparaît.
  await page.evaluate(()=>show('Postes'));await t.click('#machineMask');assert.equal(await t.gesture(1),'');assert.match(await t.row('user'),/^Masqué/);
  await t.click('#soSave');await t.waiting('ExportTable');assert.doesNotMatch(JSON.stringify((await t.calls('ExportTable')).at(-1)),/LABO/);await t.answer('ExportTable',{},{ok:false,error:'Enregistrement annulé.'});assert.match(await t.text('#soTold'),/annulé/);
  await page.keyboard.press('Escape');await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['exitFolder']}})));assert.equal(await t.gesture(1),'absent');assert.equal(await page.evaluate(()=>wxDossier.open(wxSource.current().hosts[0])),false);
  // Un nouveau relevé ou une déconnexion oublie le dossier.
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:[]}})));assert.equal(await t.gesture(1),'');await page.evaluate(()=>dispatchEvent(new CustomEvent('wxClear')));assert(await page.isHidden('#soDialog'));
  await t.end()
 },
 // Le relevé du parc peut dater. Ce que la lecture vient d’apprendre passe avant lui.
 async frais(browser){
  const old='2026-08-01T06:00:00Z',hosts=[1,2,3].map(n=>({name:'PC-LAB-000'+n,fqdn:'pc-lab-000'+n+'.wxdemo.local',uuid:uuid(n),site:'Est',user:'LABO\\demo',ip:'',status:'OK',version:'',reachable:'DISCONNECTED',audit:'',model:'',os:'',ou:'',relationUsers:[],inventory:old,contact:old}));
  const t=await desk(browser,{hosts}),{page}=t;
  assert.equal(await t.gesture(1),'');assert.match(await t.row('contact'),/^il y a 72 jours/);
  // Garantie notée avec cette fiche : elle se voit avant même la lecture du numéro de série.
  assert.match(await t.row('warranty'),/^Jusqu’au 20 octobre 2026 · SN-0001 .*UUID/);
  await t.answer('inventory',{...stock(1,{last_seen_on:'2026-10-12T05:30:00Z',reachable:'OK'}),inventory:'2026-10-02T06:00:00Z',contact:'2026-10-12T05:00:00Z'});
  assert.match(await t.row('contact'),/heure/,'Le contact lu à l’instant');assert.match(await t.row('inventory'),/^il y a (9|10) jours/,'La date de l’inventaire, pas celle de la lecture');
  assert.match(await t.text('#soSaid'),/^4 points à vérifier/);await page.keyboard.press('Escape');
  // La fiche ouverte a déjà lu ce poste : même règle.
  await page.evaluate(()=>wxFiche.open(wxSource.current().hosts[1],'Matériel'));await page.clock.runFor(400);await t.answer('inventory',{...stock(2,{last_seen_on:'2026-10-12T05:30:00Z'}),contact:'',inventory:'2026-10-02T06:00:00Z'});
  assert.equal(await t.gesture(2),'');assert.match(await t.row('contact'),/heure/);assert.match(await t.row('inventory'),/^il y a (9|10) jours/);
  // Un numéro lu et absent du registre se dit ainsi. Un registre non lu ne se dit pas vide.
  await page.keyboard.press('Escape');assert.equal(await t.gesture(3),'');assert.match(await t.row('warranty'),/^Inconnue Numéro de série non lu/);await t.answer('inventory',{...stock(3),tree:{host_info:{serial_nr:'SN-0003'},wapt:{}}});assert.match(await t.row('warranty'),/^Inconnue Rien dans le registre/);
  await page.keyboard.press('Escape');await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['Garanties']}})));assert.equal(await t.gesture(3),'');assert.match(await t.row('warranty'),/^Inconnue Registre des garanties non lu/);
  await t.end()
 },
 async tailles(browser){
  for(const [theme,viewport] of [['light',{width:1366,height:768}],['dark',{width:900,height:600}]]){
   const t=await desk(browser,{theme,viewport}),{page}=t;await t.gesture(1);await t.answer('inventory',stock(1));
   assert(await page.locator('#soDialog').evaluate(n=>n.scrollWidth<=n.clientWidth+1&&n.scrollHeight<=n.clientHeight+1));await t.shot('dossier-'+viewport.width+'-'+theme);await t.end()
  }
 }
};
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{const only=process.argv.slice(2);for(const [name,run] of Object.entries(suites))if(!only.length||only.includes(name)){await run(browser);console.log('ok '+name)}console.log('Dossier de sortie · réussi')}finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
