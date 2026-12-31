'use strict';
// Matériel d’un poste : disque système, file, âge d’après le BIOS, agent, copie masquée et onglet retrouvé. Données fictives.
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const {start}=require('./natif-lectures.js');
const GIB=1024**3,uuid=n=>'00000000-0000-4000-8000-'+String(n).padStart(12,'0');
const queue=(over={})=>({running_tasks_count:1,pending_install_count:2,pending_install_complete:true,pending_remove_count:0,pending_upgrade_count:3,errors_count:1,...over});
const stock=(n,{drives,bios='2022-03-15',wapt={},text}={})=>({uuid:uuid(n),inventory:'2026-10-12T06:00:00Z',contact:'2026-10-12T07:00:00Z',
 text:text??'Dernier inventaire WAPT  ·  PC-LAB-000'+n+'\n\nMatériel\nModèle  ·  Portable SN-DEMO-77 bis\nN° de série  ·  SN-DEMO-77\nCarte réseau  ·  Adaptateur de test\nAdresses MAC  ·  02:00:00:00:00:01',
 tree:{host_info:{computer_name:'PC-LAB-000'+n,serial_nr:'SN-DEMO-77',...(bios?{bios_date:bios}:{})},host_metrics:{physical_memory:16*GIB,...(drives?{local_drives:drives}:{})},wapt:{wapt_version:'2.6.1',...wapt}}});
const C=(free,size=500)=>({Size:size*GIB,FreeSpace:free*GIB});
const suites={
 async cartes(browser){
  const t=await start(browser,{count:8,clock:true}),{page}=t;
  const open=async(n,data)=>{await page.evaluate(n=>wxFiche.open(wxSource.current().hosts[n-1],'Matériel'),n);await page.clock.runFor(400);await t.answer('inventory',data)};
  const cards=()=>page.locator('#ivMetrics .iv-key').allInnerTexts().then(list=>list.map(v=>v.replace(/\s+/g,' ').trim()));
  const card=async name=>(await cards()).find(v=>v.toLowerCase().startsWith(name.toLowerCase()));
  // Un seul volume, file complète, agent reconnu.
  await open(1,stock(1,{drives:{'C:':C(125)},wapt:{...queue(),waptservice_port:8088,waptservice_protocol:'https',wapt_edition:'enterprise',status_updated_on:'2026-10-12T07:00:00Z'}}));
  assert.match(await card('Disque système'),/^Disque système C: 25 % libres 125 Gio libres sur 500 Gio$/i);assert.equal(await page.getAttribute('#ivDisk','data-tone'),'ok');
  assert.match(await card('File WAPT'),/En cours 1 À installer 2 À retirer 0 À mettre à jour 3 Erreurs 1/);assert.match(await card('File WAPT'),/État du/);
  assert.match(await card('Âge estimé'),/^Âge estimé Environ 4 ans D’après le BIOS du 15\/03\/2022$/i);
  assert.match(await card('Agent WAPT'),/2\.6\.1 Port 8088 · HTTPS · Enterprise$/);
  await t.shot('materiel');
  await t.click('#ivDisk');
  assert.equal(await page.inputValue('#ivSearch'),'local_drives');assert.match(await t.text('#ivTree'),/Size 500 Gio/);assert.doesNotMatch(await t.text('#ivTree'),/physical_memory|serial_nr/);
  await t.shot('materiel-volumes');
  // Plusieurs volumes : C: seul est jugé, au même seuil que la fiche.
  const asked=(await t.calls('inventory')).length;
  await open(2,stock(2,{drives:{'D:':C(400),'C:':C(9),'E:':C(1)},bios:'2025-10-13',wapt:{...queue({pending_install_complete:false})}}));
  assert.match(await card('Disque système'),/C: 1 % libres 9 Gio libres sur 500 Gio Et 2 autres volumes$/);assert.equal(await page.getAttribute('#ivDisk','data-tone'),'bad');
  assert.match(await card('Âge estimé'),/Moins d’un an D’après le BIOS du 13\/10\/2025/);
  assert.match(await card('File WAPT'),/^File WAPT Non lue$/i,'Une liste partielle ne se compte pas');assert.doesNotMatch(await card('Agent WAPT'),/Port|–/);
  await open(3,stock(3,{drives:{'C:':C(9.5,50)},bios:'2025-10-12',wapt:{...queue({errors_count:undefined}),waptservice_port:8088}}));
  assert.equal(await page.getAttribute('#ivDisk','data-tone'),'warn');assert.match(await card('Âge estimé'),/Environ 1 an D’après/);
  assert.match(await card('File WAPT'),/^File WAPT Non lue$/i);assert.match(await card('Agent WAPT'),/Port 8088 · Protocole – · Édition –$/);
  // Sans C:, aucun autre volume ne passe pour le disque système. Une date absente ou future ne donne pas d’âge.
  await open(4,stock(4,{drives:{'D:':C(400)},bios:'',wapt:queue({running_tasks_count:0,pending_install_count:0,pending_upgrade_count:0,errors_count:0})}));
  assert.match(await card('Disque système'),/^Disque système Non mesuré 1 volume$/i);assert.match(await card('Âge estimé'),/^Âge estimé Inconnu Date du BIOS absente$/i);
  assert.match(await card('File WAPT'),/En cours 0 À installer 0 À retirer 0 À mettre à jour 0 Erreurs 0/);
  await open(5,stock(5,{bios:'2027-01-01'}));
  assert.match(await card('Disque système'),/^Disque système –$/i);assert.match(await card('Âge estimé'),/^Âge estimé Inconnu/i);assert.match(await card('File WAPT'),/Non lue$/);
  assert.equal((await t.calls('inventory')).length,asked+4,'Une lecture par poste, aucune de plus');
  await t.end()
 },
 // Ce qui part est ce qui se lit. Annuler ne copie rien.
 async copie(browser){
  const t=await start(browser,{count:8,clock:true}),{page}=t;
  const open=async(n,data)=>{await page.evaluate(n=>wxFiche.open(wxSource.current().hosts[n-1],'Matériel'),n);await page.clock.runFor(400);await t.answer('inventory',data)};
  await open(1,stock(1));await t.click('#copyInventory');
  const shown=()=>page.locator('#ivCopyText').innerText();
  assert(await page.isChecked('#ivMask'));assert.match(await shown(),/N° de série  ·  –/);assert.doesNotMatch(await shown(),/SN-DEMO-77/);
  assert.match(await shown(),/Portable – bis/,'Le même numéro répété ailleurs disparaît aussi');assert.match(await shown(),/Carte réseau  ·  Adaptateur de test/);assert.match(await t.text('#ivCopy'),/1 numéro de série remplacé par un tiret/);
  await t.shot('materiel-copie');
  await t.click('#ivCopy button:has-text("Annuler")');assert.equal((await t.calls('Copy')).length,0);await page.waitForFunction(()=>!document.getElementById('ivCopyText').textContent);
  await t.click('#copyInventory');await t.click('#ivCopySend');await page.clock.runFor(50);
  let sent=(await t.calls('Copy')).at(-1).text;assert.doesNotMatch(sent,/SN-DEMO-77/);assert.match(sent,/N° de série  ·  –/);
  await t.click('#copyInventory');assert(await page.isChecked('#ivMask'),'Le masque revient à chaque copie');await page.uncheck('#ivMask');assert.match(await shown(),/N° de série  ·  SN-DEMO-77/);await t.click('#ivCopySend');await page.clock.runFor(50);
  sent=(await t.calls('Copy')).at(-1).text;assert.match(sent,/N° de série  ·  SN-DEMO-77/);assert.equal((await t.calls('Copy')).length,2);
  // Changer de poste ferme l’aperçu du précédent.
  await t.click('#copyInventory');await page.evaluate(()=>wxSource.selectTarget(wxSource.current().hosts[1]));assert(await page.locator('#ivCopy').isHidden());
  // Sans numéro, rien à masquer. Un texte d’équipement suit la même règle.
  assert.deepEqual(await page.evaluate(()=>['Bios\nNuméro de série · ABCDE12','Nom · PC','N° de série · 0\nVolume · 100 Gio'].map(v=>wxInventory.masked(v))),
   [{text:'Bios\r\nNuméro de série · –',count:1},{text:'Nom · PC',count:0},{text:'N° de série · –\r\nVolume · 100 Gio',count:1}]);
  await t.end()
 },
 // L’onglet laissé revient pour le poste suivant, sauf s’il est vide.
 async onglet(browser){
  const t=await start(browser,{count:8,clock:true}),{page}=t;
  const open=async(n,data)=>{await page.evaluate(n=>wxFiche.open(wxSource.current().hosts[n-1],'Matériel'),n);await page.clock.runFor(400);await t.answer('inventory',data)};
  await open(1,stock(1));assert(await page.isVisible('#ivTree'));await t.click('#ivSummary');assert(await page.isVisible('#inventory'));
  await open(2,stock(2));assert(await page.isVisible('#inventory'),'Synthèse retrouvée');assert(await page.isHidden('#ivTree'));
  await open(3,stock(3,{text:''}));assert(await page.isVisible('#ivTree'),'Synthèse vide');assert(await page.isDisabled('#ivSummary'));
  await open(4,stock(4,{drives:{'C:':C(125)}}));assert(await page.isVisible('#inventory'));await t.click('#ivDisk');assert(await page.isVisible('#ivTree'));
  await open(5,stock(5));assert(await page.isVisible('#inventory'),'Voir les volumes ne change pas l’onglet choisi');
  await t.end()
 }
};
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{const only=process.argv.slice(2);for(const [name,run] of Object.entries(suites))if(!only.length||only.includes(name)){await run(browser);console.log('ok '+name)}console.log('Matériel d’un poste · réussi')}finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
