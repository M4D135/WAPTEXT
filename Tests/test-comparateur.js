'use strict';
// Comparateur : deux à quatre postes, un poste et son site, deux fiches au même UUID. Données fictives.
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const {start}=require('./natif-lectures.js');
const GIB=1024**3,uuid=n=>'00000000-0000-4000-8000-'+String(n).padStart(12,'0');
const host=(n,over={})=>({name:'PC-LAB-'+String(n).padStart(4,'0'),fqdn:'pc-lab-'+String(n).padStart(4,'0')+'.wxdemo.local',uuid:uuid(n),site:'Centre',user:'LABO\\demo'+n,ip:'192.0.2.'+n,status:'OK',version:'2.6.1',reachable:'OK',
 audit:'OK',model:'Portable A',os:'Windows 11',ou:'OU=Est,DC=wxdemo,DC=local',relationUsers:[],inventory:'2026-10-12T06:00:00Z',contact:'2026-10-12T07:00:00Z',...over});
// 1 et 2 identiques, 3 différent, 4 et 5 au même UUID, 6 à 14 du même site, 20 seul sur le sien.
const HOSTS=[host(1),host(2,{inventory:'2026-09-01T06:00:00Z'}),host(3,{model:'<img src=x>',os:'Windows 10',version:'2.7.2',status:'ERROR'}),host(4,{uuid:uuid(4),user:'LABO\\clone'}),host(5,{uuid:uuid(4)}),
 ...Array.from({length:9},(_,i)=>host(6+i)),host(20,{site:'Nord'})];
const soft=(...list)=>({packages:list.map(([name,version])=>({name,version,status:'Éditeur'}))});
const stock=(n,over={},drives={'C:':{Size:500*GIB,FreeSpace:100*GIB}})=>({uuid:uuid(n),inventory:'2026-10-12T06:00:00Z',contact:'2026-10-12T07:00:00Z',text:'Fictif',tree:{host_info:{system_productname:'Portable A',os_name:'Windows 11',cpu_name:'Processeur A',serial_nr:'SN-'+n,...over},host_metrics:{physical_memory:16*GIB,local_drives:drives},wapt:{}}});
async function desk(browser,options={}){
 const t=await start(browser,{hosts:HOSTS,clock:true,page:'Postes',...options}),{page}=t;
 t.tick=async names=>{for(const n of names)await page.getByRole('checkbox',{name:'Sélectionner '+n,exact:true}).check()};
 t.picked=()=>page.evaluate(()=>wxPostes.selected().map(h=>h.name));
 // Répond à la lecture d’une fiche précise, dans n’importe quel ordre.
 t.give=async(op,n,data,extra={})=>{
  const arg=uuid(n);await page.waitForFunction(([op,arg])=>natif.waiting.some(q=>q.op===op&&q.arg===arg),[op,arg]);
  await page.evaluate(([op,arg,data,extra])=>{const i=natif.waiting.findIndex(q=>q.op===op&&q.arg===arg);natif.reply(natif.waiting.splice(i,1)[0],{uuid:arg,...data},extra)},[op,arg,data,extra]);await page.clock.runFor(50)
 };
 t.view=name=>t.click('#cmViews [data-view='+name+']');
 t.cells=key=>page.locator('#cmGrid tbody tr[data-field="'+key+'"] td').allInnerTexts();
 t.fields=()=>page.locator('#cmGrid tbody tr[data-field]').evaluateAll(l=>l.map(n=>n.dataset.field+' '+n.dataset.state));
 t.head=i=>page.locator('#cmGrid thead th').nth(i).innerText().then(v=>v.replace(/\s+/g,' '));
 t.gesture=(n,id)=>page.evaluate(([n,id])=>{const h=wxSource.current().hosts[n],g=wxGestes.of('host',h).find(g=>g.id===id);if(!g)return 'absent';if(g.reason)return g.reason;g.run(h);return ''},[n,id]);
 return t
}
const suites={
 // Postes cochés : vues, dates, différences, refus, copie. La sélection ne bouge pas.
 async postes(browser){
  const t=await desk(browser),{page}=t;
  await t.tick(['PC-LAB-0001','PC-LAB-0002']);const target=await page.inputValue('#target');await t.click('#machineCompare');
  assert.match(await t.text('#cmGrid'),/Aucune différence sur 5 valeurs comparées/,'Deux postes identiques');assert(await page.isDisabled('#cmCopy'));assert(await page.isHidden('#cmNotes'));
  assert.match(await t.head(1),/PC-LAB-0001 Dernier contact 12\/10\/2026/);await page.uncheck('#cmOnly');assert.deepEqual(await t.cells('name'),['PC-LAB-0001','PC-LAB-0002']);assert.deepEqual(await t.cells('status'),['OK','OK']);
  assert.equal(await page.locator('#cmGrid td[data-delta]').count(),0);
  assert.equal((await t.calls('Api')).filter(q=>['inventory','software','host','updates'].includes(q.op)).length,0,'Rien ne se lit avant le choix d’une vue');
  await page.keyboard.press('Escape');assert.deepEqual(await t.picked(),['PC-LAB-0001','PC-LAB-0002']);
  await t.tick(['PC-LAB-0003']);await t.click('#machineCompare');
  assert.deepEqual(await t.fields(),['status different','version different']);assert.deepEqual(await t.cells('version'),['2.6.1','2.6.1','2.7.2']);assert.equal(await page.locator('#cmGrid td[data-delta]').count(),2);
  assert.match(await t.text('#cmNotes'),/Modèles différents.*Versions de Windows différentes/);await t.shot('comparer-identite');
  // Logiciels : le troisième poste refuse. Ses cases restent inconnues et les deux autres se comparent.
  await t.view('software');assert.match(await t.text('#cmSaid'),/Lecture en cours/);
  await t.give('software',2,soft(['Atelier','3.1'],['Zephyr','4.0']));await t.give('software',1,soft(['Atelier','3.2'],['Zephyr','4.0'],['Seul','1.0']));await t.give('software',3,{},{ok:false,error:'Lecture refusée par le serveur.'});
  assert.deepEqual(await t.cells('atelier'),['3.2','3.1','Inconnu']);assert.deepEqual(await t.cells('seul'),['1.0','–','Inconnu']);assert.deepEqual(await t.cells('zephyr'),['4.0','4.0','Inconnu']);
  assert.match(await t.head(3),/Lecture refusée par le serveur/);assert.match(await t.head(2),/Inventaire 01\/09\/2026/);assert.match(await t.text('#cmNotes'),/Modèles différents.*ne sont pas des absences/);await t.shot('comparer-logiciels');
  await t.click('#cmCopy');await page.clock.runFor(50);const copied=(await t.calls('Copy')).at(-1).text;
  assert.match(copied,/Date du relevé\t12\/10\/2026 \d\d:\d\d\t/);assert.doesNotMatch(copied,/il y a|dans \d|à l’instant/,'Un âge collé dans un ticket devient faux');assert.match(copied,/Atelier\t3\.2\t3\.1\tInconnu/);assert.match(copied,/Seul\t1\.0\t–\tInconnu/);assert.doesNotMatch(copied,/Zephyr/,'Seules les différences partent');
  // Matériel : le relevé du parc donne déjà modèle et système. Le contenu lu passe en texte.
  await t.view('hardware');await t.give('inventory',1,stock(1));await t.give('inventory',2,stock(2,{cpu_name:'Processeur B'},{'C:':{Size:250*GIB,FreeSpace:10*GIB},'D:':{Size:100*GIB,FreeSpace:1*GIB}}));await t.give('inventory',3,{},{ok:false,error:'Refusé.'});
  assert.deepEqual(await t.cells('model'),['Portable A','Portable A','<img src=x>']);assert.equal(await page.locator('#cmGrid img').count(),0);
  assert.deepEqual(await t.cells('cpu'),['Processeur A','Processeur B','Inconnu']);assert.deepEqual(await t.cells('disk D:'),['–','100 Gio','Inconnu']);assert.deepEqual(await t.cells('serial'),[],'Un numéro de série n’est pas une différence');
  // Revenir sur une vue ne relit rien. Relire est un choix.
  const n=(await t.calls('software')).length;await t.view('software');assert.equal((await t.calls('software')).length,n);
  await t.click('#cmAgain');for(const i of [1,2,3])await t.give('software',i,soft(['Atelier','3.2']));assert.match(await t.text('#cmGrid'),/Aucune différence sur 1 valeur comparée/);
  // Retirer une colonne, en ajouter une autre. Rien de coché ne change.
  await page.getByRole('button',{name:'Retirer PC-LAB-0003 de la comparaison'}).click();assert.equal(await page.locator('#cmGrid thead th').count(),3);
  await page.fill('#cmName','absent');await t.click('#cmPlus');assert.match(await t.text('#cmSaid'),/Aucun poste du relevé/);
  await page.fill('#cmName','pc-lab-0020');await page.keyboard.press('Enter');await t.give('software',20,{...soft(['Atelier','3.2']),warning:'Liste coupée.'});assert.equal(await page.locator('#cmGrid thead th').count(),4);assert.match(await t.head(3),/Liste partielle/);
  await page.keyboard.press('Escape');assert(await page.isHidden('#cmDialog'));await page.waitForFunction(()=>!document.getElementById('cmGrid').textContent);
  assert.deepEqual(await t.picked(),['PC-LAB-0001','PC-LAB-0002','PC-LAB-0003']);assert.equal(await page.inputValue('#target'),target,'La cible ne change pas');
  const kinds=[...new Set((await page.evaluate(()=>natif.calls)).map(q=>q.op||q.action))];assert(!kinds.some(k=>/deploy|Decision|wave|repair|notes$|Warranties/i.test(k)),kinds.join());
  await t.end()
 },
 // Un poste et la majorité de son site.
 async site(browser){
  const t=await desk(browser),{page}=t;
  assert.equal(await t.gesture(14,'compareSite'),'Le site compte trop peu de postes pour une majorité.');
  assert.equal(await t.gesture(2,'compareSite'),'');assert.match(await t.head(2),/Majorité du site Centre 13 autres postes Relevé du/);
  assert.deepEqual(await t.cells('version'),['2.7.2','2.6.1']);assert.deepEqual(await t.cells('status'),['Erreur','OK']);assert.match(await t.text('#cmNotes'),/Modèles différents/);
  await t.view('packages');await t.give('host',3,soft(['demo-outil','1'],['demo-seul','1']));
  assert.deepEqual(await t.cells('demo-outil'),['1 · Éditeur','Inconnu'],'Sans lecture du site, aucune absence');assert(await page.isDisabled('#cmCopy'));
  assert.equal((await t.calls('host')).length,1,'Le site ne se lit que sur demande');
  await t.click('#cmGrid [data-sample]');
  // Deux fiches au même UUID ne servent pas d’échantillon. Une liste refusée ne compte pas.
  const read=[1,2,6,7,8,9,10,11,12,13];
  for(const n of read)await t.give('host',n,n===13?{}:soft(['demo-outil',n===12?'1':'2'],...(n<3?[['demo-rare','1']]:[])),n===13?{ok:false,error:'Refusé.'}:{});
  assert.match(await t.head(2),/9 postes lus sur 13 Lu le/);assert.deepEqual(await t.cells('demo-outil'),['1 · Éditeur','2 · Éditeur']);assert.deepEqual(await t.cells('demo-seul'),['1 · Éditeur','–']);assert.deepEqual(await t.cells('demo-rare'),[]);
  await t.shot('comparer-site');assert.deepEqual(await t.picked(),[]);
  // Un nouveau relevé ferme la comparaison : ses colonnes ne valent plus.
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxData',{detail:wxSource.current()})));assert(await page.isHidden('#cmDialog'));
  await t.end()
 },
 // Deux fiches au même UUID : seul le relevé les distingue, aucune lecture par UUID.
 async jumeaux(browser){
  const t=await desk(browser),{page}=t;
  assert.equal(await t.gesture(0,'compareTwins'),'absent');assert.equal(await t.gesture(4,'compareTwins'),'');
  assert.deepEqual(await t.fields(),['name different','fqdn different','user different','ip different']);assert.deepEqual(await t.cells('user'),['LABO\\demo5','LABO\\clone']);await t.shot('comparer-uuid');
  const before=(await t.calls('Api')).length;for(const v of ['software','packages','updates'])await t.view(v);assert.match(await t.head(1),/UUID partagé : lecture refusée/);
  await t.view('hardware');await page.uncheck('#cmOnly');assert.deepEqual(await t.cells('model'),['Portable A','Portable A']);assert.equal((await t.calls('Api')).length,before,'Aucune lecture par UUID');
  // Plus de quatre fiches : la fenêtre dit combien elle en laisse.
  await page.keyboard.press('Escape');await page.evaluate(()=>{for(const h of wxSource.current().hosts.slice(8,11))h.uuid=wxSource.current().hosts[4].uuid;window.dispatchEvent(new CustomEvent('wxData',{detail:wxSource.current()}))});
  assert.equal(await t.gesture(4,'compareTwins'),'');assert.equal(await page.locator('#cmGrid thead th').count(),5);assert.match(await t.text('#cmNotes'),/Cet UUID figure sur 5 fiches. La comparaison en montre 4\./);
  await page.getByRole('button',{name:/Retirer PC-LAB-0004/}).click();await page.fill('#cmName','PC-LAB-0001');await t.click('#cmPlus');assert(!(await t.fields()).some(f=>f.startsWith('name ')),'Un poste ajouté : le nom redevient une simple identité');assert(await page.isHidden('#cmNotes'));
  await page.keyboard.press('Escape');await page.evaluate(u=>{wxSource.current().hosts.slice(8,11).forEach((h,i)=>{h.uuid=u[i]});window.dispatchEvent(new CustomEvent('wxData',{detail:wxSource.current()}))},[9,10,11].map(uuid));
  // Masqués, les comptes et les adresses gardent leur écart et ne sortent ni à l’écran ni dans la copie.
  await t.click('#machineMask');assert.equal(await t.gesture(4,'compareTwins'),'');assert.deepEqual(await t.cells('user'),['Masqué','Masqué']);assert.equal(await page.locator('#cmGrid tr[data-field=ip] td[data-delta]').count(),1);
  await t.click('#cmCopy');await page.clock.runFor(50);assert.doesNotMatch((await t.calls('Copy')).at(-1).text,/192\.0|LABO/);
  await page.keyboard.press('Escape');await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['compare']}})));
  assert.equal(await t.gesture(4,'compareTwins'),'absent');assert(await page.locator('#machineCompare').isHidden());assert.equal(await page.evaluate(()=>wxComparaison.open(wxSource.current().hosts.slice(0,2))),false);
  await t.end()
 },
 async tailles(browser){
  for(const [theme,viewport] of [['light',{width:1366,height:768}],['dark',{width:900,height:600}]]){
   const t=await desk(browser,{theme,viewport}),{page}=t;await page.evaluate(()=>wxComparaison.open(wxSource.current().hosts.slice(0,4)));await page.uncheck('#cmOnly');
   assert(await page.locator('#cmDialog').evaluate(n=>n.scrollWidth<=n.clientWidth+1));assert.equal(await page.locator('#cmPlus').isDisabled(),true,'Quatre colonnes au plus');await t.shot('comparer-'+viewport.width+'-'+theme);await t.end()
  }
 }
};
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{const only=process.argv.slice(2);for(const [name,run] of Object.entries(suites))if(!only.length||only.includes(name)){await run(browser);console.log('ok '+name)}console.log('Comparateur de postes · réussi')}finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
