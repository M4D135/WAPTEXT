'use strict';
// Registre des garanties : fiche, liste, saisie avec aperçu, import CSV et suppression. Données fictives.
// Les règles d’écriture, la lecture du CSV et le registre de chaque compte sont éprouvés dans carnet.rs.
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const go=require('./navigation.js'),{start}=require('./natif-lectures.js');
const uuid=n=>'00000000-0000-4000-8000-'+String(n).padStart(12,'0');
// L’horloge des essais est arrêtée au 12 octobre 2026.
const line=(serial,over={})=>({serial,bought:'2023-10-20',end:'2026-10-20',supplier:'Fournisseur Essai',note:'',uuid:'',created:'2026-10-01',updated:'2026-10-01',...over});
const FOUR=[line('SN-0001',{uuid:uuid(1)}),line('SN-0002',{uuid:uuid(2),end:'2026-09-12',note:'Écran remplacé'}),line('SN-0003',{uuid:uuid(900),end:'',supplier:'',bought:''}),line('SN-0004',{end:'2030-01-31'})];
const stock=(n,serial)=>({uuid:uuid(n),text:'Inventaire fictif',inventory:'2026-10-12T06:00:00Z',contact:'2026-10-12T07:00:00Z',tree:{host_info:{computer_name:'PC-LAB-000'+n,...(serial?{serial_nr:serial}:{})},host_metrics:{},wapt:{}}});
async function desk(browser,rows=FOUR,options={}){
 const t=await start(browser,{count:12,clock:true,init:{notes:true},...options}),{page}=t;
 t.revision=rows?.length?4:0;
 t.book=(list,revision=t.revision)=>t.answer('warranties',{revision,rows:list});
 await t.answer('notes',{revision:0,rows:[]});
 if(rows)await t.book(rows);
 t.reply=async(data,extra)=>{
  await t.waiting('Warranties');const q=await page.evaluate(()=>natif.waiting.find(q=>q.action==='Warranties'));
  await t.answer('Warranties',data,extra);const {op,revision,row,token}=q;return {op,revision,row,token}
 };
 t.write=list=>t.reply({revision:++t.revision,rows:list});
 t.wrote=()=>page.evaluate(()=>natif.calls.filter(q=>q.action==='Warranties').length);
 t.names=()=>page.locator('#waListTable tbody tr:not(.tw-space) td:nth-child(1)').allInnerTexts();
 t.row=name=>page.locator('#waListTable tbody tr',{hasText:name});
 t.host=async(n,serial)=>{
  await page.evaluate(n=>wxFiche.open(wxSource.current().hosts[n-1],'Matériel'),n);await page.clock.runFor(400);
  if(serial!==undefined)await t.answer('inventory',stock(n,serial))
 };
 return t
}
const suites={
 // La liste se trie par échéance et dit « Inconnu » pour ce qui manque.
 async liste(browser){
  const t=await desk(browser),{page}=t;
  await go(page,'Garanties');await t.book(FOUR);
  assert.deepEqual(await t.names(),['SN-0002','SN-0001','SN-0004','SN-0003']);assert.equal(await t.text('#waCount'),'4 sur 4 garanties · 1 terminée');
  const cells=async name=>(await t.row(name).locator('td').allInnerTexts()).map(v=>v.trim());
  assert.deepEqual((await cells('SN-0002')).slice(1,4),['PC-LAB-0002','12/09/2026','Terminée depuis 30 jours']);
  assert.deepEqual((await cells('SN-0001')).slice(3,4).concat((await cells('SN-0001')).slice(5,7)),['Encore 8 jours','20/10/2023','Fournisseur Essai']);
  assert.deepEqual((await cells('SN-0003')).filter((_,i)=>[1,2,3,5,6].includes(i)),['–','Inconnu','Inconnu','Inconnu','Inconnu']);
  assert.equal((await cells('SN-0001'))[8],uuid(1),'L’UUID reste affiché');
  await t.shot('garanties');
  for(const [value,names] of [['past',['SN-0002']],['30',['SN-0001']],['180',['SN-0001']],['none',['SN-0003']],['orphan',['SN-0004','SN-0003']],['',['SN-0002','SN-0001','SN-0004','SN-0003']]]){await page.selectOption('#waByEnd',value);assert.deepEqual(await t.names(),names,value)}
  await page.fill('#waSearch','ecran lab-0002');assert.deepEqual(await t.names(),['SN-0002']);await page.fill('#waSearch','');
  await t.row('SN-0003').locator('td').first().click();assert.equal(await t.on(),'Garanties');assert.match(await t.status(),/SN-0003 · Aucun poste du parc visible/);
  await t.row('SN-0002').locator('td').first().click();assert.equal(await t.on(),'Inventaire');assert.equal(await t.text('#title'),'PC-LAB-0002');
  assert.equal(await page.evaluate(()=>wxPostes.selected().length),0);assert.equal(await t.wrote(),0);
  await t.end()
 },
 // Une saisie passe par l’aperçu. Rien ne part avant la confirmation, ni en annulant.
 async saisie(browser){
  const t=await desk(browser,[]),{page}=t;
  await t.host(1,' sn 0001 ');
  assert.match(await t.text('#ivWarranty'),/^Garantie Renseigner… NUMÉRO DE SÉRIE SN0001 FIN DE GARANTIE Inconnu RESTE Inconnu ACHAT Inconnu FOURNISSEUR Inconnu NOTE Inconnu UUID WAPT NOTÉ Inconnu Aucune garantie notée/i);
  await t.click('#ivWarranty [data-warranty=edit]');
  assert.equal(await page.inputValue('#waSerial'),'SN0001');assert.equal(await page.getAttribute('#waSerial','readonly'),'');assert.match(await t.text('#waUuid'),new RegExp(uuid(1)));
  await t.click('#waNext');assert.match(await t.text('#waSaid'),/au moins une date/);
  await page.fill('#waBought','2026-10-01');await page.fill('#waEnd','2026-09-30');await t.click('#waNext');assert.match(await t.text('#waSaid'),/précède la date d’achat/);assert(await page.locator('#waSave').isHidden());
  await page.fill('#waEnd','2029-10-01');await page.fill('#waSupplier','Fournisseur Essai');await t.click('#waNext');
  assert.match(await t.text('#waPreview'),/Date d’achat 01\/10\/2026 Fin de garantie 01\/10\/2029 Fournisseur Fournisseur Essai Note – UUID WAPT/);await t.shot('garantie-apercu');
  await t.click('#waBack');assert.equal(await page.inputValue('#waEnd'),'2029-10-01');await t.click('#waNext');
  await t.click('#waCancel');assert.equal(await t.wrote(),0,'Annuler n’envoie rien');
  await t.click('#ivWarranty [data-warranty=edit]');await page.fill('#waEnd','2029-10-01');await t.click('#waNext');await t.click('#waSave');
  const kept=line('SN0001',{uuid:uuid(1),bought:'',supplier:'',end:'2029-10-01'});
  assert.deepEqual(await t.write([kept]),{op:'set',revision:0,row:{serial:'SN0001',bought:'',end:'2029-10-01',supplier:'',note:'',uuid:uuid(1)},token:undefined});
  assert.match(await t.status(),/SN0001 · Garantie enregistrée sur ce PC/);assert.match(await t.text('#ivWarranty'),/01\/10\/2029 RESTE Encore/i);await t.shot('garantie-materiel');
  // La fiche Résumé reprend la même garantie.
  await page.evaluate(()=>wxFiche.open(null,'Résumé'));assert.match(await t.text('#fcWarranty'),/SN0001.*01\/10\/2029/);
  // Refus : l’autre version se relit, la saisie reste et l’aperçu est exigé de nouveau.
  await t.click('#fcWarranty [data-warranty=edit]');await page.fill('#waNote','Pile changée');await t.click('#waNext');
  assert.match(await t.text('#waPreview'),/Enregistré Nouveau/);assert.equal(await page.locator('#waPreview .wa-new').count(),1);
  await t.click('#waSave');await t.reply(null,{ok:false,error:'Le carnet a changé dans une autre fenêtre. Relisez-le, puis recommencez. Rien n’a été écrit.'});
  await t.book([{...kept,note:'Autre note'}],7);assert.match(await t.text('#waSaid'),/autre fenêtre/);
  const sent=await t.wrote();await t.click('#waSave');assert.equal(await t.wrote(),sent,'Un aperçu dépassé ne part pas');assert.match(await t.text('#waPreview'),/Autre note Pile changée/);
  await t.click('#waSave');t.revision=7;assert.equal((await t.write([{...kept,note:'Pile changée'}])).revision,7);
  // Sans changement, rien à enregistrer.
  await t.click('#fcWarranty [data-warranty=edit]');await t.click('#waNext');assert(await page.locator('#waSave').isDisabled());assert.equal(await page.evaluate(()=>document.activeElement.id),'waBack','Le clavier reste sur un bouton actif');await t.click('#waCancel');
  await t.end()
 },
 // Le modèle ne dit rien. Une série réutilisée, une fiche changée et un numéro absent s’affichent comme tels.
 async series(browser){
  const t=await desk(browser),{page}=t;
  await t.host(1);assert.match(await t.text('#ivWarranty'),/SN-0001.*Retrouvée par l’UUID/);
  await t.answer('inventory',stock(1,'SN-0001'));assert.match(await t.text('#ivWarranty'),/20\/10\/2026 RESTE Encore 8 jours/i);assert.equal(await page.locator('#ivWarranty .note').count(),0);
  // Le même numéro sur une autre fiche : la garantie se montre, avec le doute.
  await t.host(5,'SN-0001');assert.match(await t.text('#ivWarranty'),/notée avec une autre fiche WAPT/);await t.shot('garantie-doute');
  await t.click('#ivWarranty [data-warranty=edit]');await t.click('#waNext');assert.match(await t.text('#waSaid'),/autre fiche WAPT. Enregistrer le relie à celle-ci/);await t.click('#waCancel');
  // La fiche 2 porte une nouvelle machine : l’ancienne garantie ne lui est pas attribuée.
  await t.host(2,'SN-9999');const swapped=await t.text('#ivWarranty');assert.match(swapped,/SN-9999.*Aucune garantie notée.*notée pour SN-0002/);assert.doesNotMatch(swapped,/12\/09\/2026/);
  await t.host(6,'');assert.match(await t.text('#ivWarranty'),/^Garantie Numéro de série absent de l’inventaire/);assert.equal(await page.locator('#ivWarranty button').count(),0);
  // À la main, un numéro déjà noté remplace : l’aperçu le dit.
  await go(page,'Garanties');await t.book(FOUR);await t.click('#waAdd');await page.fill('#waSerial','sn-0002');await page.fill('#waEnd','2027-01-31');await t.click('#waNext');
  assert.match(await t.text('#waSaid'),/autre fiche|existe déjà/);assert.match(await t.text('#waPreview'),/12\/09\/2026 31\/01\/2027/);await t.click('#waCancel');
  // Une suppression se confirme, une seule ligne à la fois.
  await t.row('SN-0004').locator('button[title=Supprimer]').click();assert.match(await t.text('#confirmText'),/31\/01\/2030.*effacée de ce PC/);
  await t.click('#cancelConfirm');assert.equal(await t.wrote(),0);
  await t.row('SN-0004').locator('button[title=Supprimer]').click();await t.click('#approve');
  assert.deepEqual(await t.write(FOUR.slice(0,3)),{op:'remove',revision:4,row:{serial:'SN-0004'},token:undefined});assert.equal((await t.names()).length,3);
  await t.end()
 },
 // Le fichier se montre avant de s’enregistrer. Une seule ligne fausse retient tout.
 async import(browser){
  const t=await desk(browser),{page}=t;
  await go(page,'Garanties');await t.book(FOUR);
  await t.click('#waPick');assert.deepEqual(await t.reply(null,{ok:false,error:'Sélection annulée.'}),{op:'preview',revision:4,row:undefined,token:undefined});assert(await page.locator('#waImport').isHidden());
  await t.click('#waPick');await t.reply({file:'essai.csv',added:1,updated:0,same:0,errorCount:22,errors:[{line:3,message:'date illisible « 31/13/2027 »'}],sample:[line('SN-0010')],applied:false});
  assert.match(await t.text('#waImport'),/22 lignes à corriger.*Ligne 3 : date illisible.*Et 21 autres lignes/);assert(await page.locator('#waApply').isHidden());await t.shot('garanties-csv-faux');await t.click('#waImportCancel');
  await t.click('#waPick');await t.reply({file:'essai.csv',added:7,updated:1,same:2,errorCount:0,errors:[],sample:[line('SN-0001',{end:'2028-01-31'}),line('SN-0010')],applied:false,token:12});
  assert.match(await t.text('#waImport'),/Garanties du fichier essai.csv 7 garanties à ajouter · 1 garantie à modifier · 2 lignes identiques.*SN-0001 Modifiée 20\/10\/2023 31\/01\/2028 \(avant : 20\/10\/2026\).*SN-0010 Ajoutée.*2 premières lignes sur 8/);await t.shot('garanties-csv');
  const before=await t.wrote();await t.click('#waImportCancel');assert.equal(await t.wrote(),before);
  await t.click('#waPick');await t.reply({file:'essai.csv',added:1,updated:0,same:0,errorCount:0,errors:[],sample:[line('SN-0010')],token:13});
  await t.click('#waApply');const list=[...FOUR,line('SN-0010')];
  assert.deepEqual(await t.reply({added:1,updated:0,applied:true,warranties:{revision:5,rows:list}}),{op:'apply',revision:undefined,row:undefined,token:13});
  assert.equal((await t.names()).length,5);assert.match(await t.status(),/1 garantie ajoutée sur ce PC/);
  await t.end()
 },
 // Lecture seule permise, fonction coupée, compte changé, registre illisible.
 async limites(browser){
  const t=await desk(browser,null,{style:{readOnly:true}}),{page}=t;
  await t.answer('warranties',{},{ok:false,error:'Carnet illisible. Effacez-le dans Réglages pour repartir.'});
  await go(page,'Garanties');await t.answer('warranties',{},{ok:false,error:'Carnet illisible. Effacez-le dans Réglages pour repartir.'});
  assert.match(await t.text('#waProblem'),/Carnet illisible/);assert(await page.locator('#waAdd').isDisabled());assert.doesNotMatch(await t.text('#Garanties'),/Aucune garantie notée/);
  await go(page,'Traiter');await go(page,'Garanties');await t.book(FOUR,4);assert.equal((await t.names()).length,4);
  await t.click('#waAdd');await page.fill('#waSerial','SN-0020');await page.fill('#waEnd','2027-01-31');await t.click('#waNext');await t.click('#waSave');t.revision=4;await t.write([...FOUR,line('SN-0020')]);assert.equal((await t.names()).length,5,'La lecture seule protège le parc, pas ce registre');
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['Garanties']}})));
  await t.host(1);assert(await page.locator('#ivWarranty').isHidden());assert.equal(await page.evaluate(()=>wxGestes.of('host',wxSource.current().hosts[0]).some(g=>g.id==='warranty')),false);
  const n=await t.wrote();await page.evaluate(()=>{wxGaranties.open();send('Warranties',{op:'set'});send('Api',{op:'warranties'})});assert.equal(await t.wrote(),n);
  await page.evaluate(()=>dispatchEvent(new Event('wxLogout')));assert.equal(await page.evaluate(()=>document.querySelector('#waListTable tbody').innerText.trim()+document.querySelector('#ivWarranty').innerText),'');
  await t.end()
 }
};
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME,headless:true}),only=process.argv[2];
 try{for(const [name,run] of Object.entries(suites))if(!only||only===name)try{await run(browser)}catch(e){e.message=name+' · '+e.message;throw e}}finally{await browser.close()}
 console.log('Registre des garanties · réussi')
})().catch(e=>{console.error(e);process.exit(1)});
