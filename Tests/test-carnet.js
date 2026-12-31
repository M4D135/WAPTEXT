'use strict';
// Notes, étiquettes et rappels : la fiche, la liste À traiter, l’annuaire et l’export. Parc et comptes fictifs.
// Les règles d’écriture et le carnet de chaque compte sont éprouvés dans carnet.rs.
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const go=require('./navigation.js'),{start}=require('./natif-lectures.js');

const uuid=n=>'00000000-0000-4000-8000-'+String(n).padStart(12,'0'),guid='11111111-2222-4333-8444-555555555555';
// L’horloge des essais est arrêtée au 12 octobre 2026.
const note=(over={})=>({kind:'host',id:uuid(1),name:'PC-LAB-0001',label:'',text:'',reminder:'',created:'2026-10-01',updated:'2026-10-02',...over});
const FOUR=[
 note({label:'pret',text:'Prêté à l’accueil\nÀ rendre avec sa sacoche',reminder:'2026-10-10'}),
 note({kind:'user',id:guid,name:'Dupont Camille',text:'Rappeler pour le téléphone',reminder:'2026-10-12'}),
 note({id:uuid(3),name:'PC-LAB-0003',label:'reparation',reminder:'2026-10-20'}),
 note({id:uuid(900),name:'PC-PARTI',label:'suivre',text:'Vérifier la sauvegarde'})
];
async function desk(browser,rows=FOUR,options={}){
 const t=await start(browser,{count:12,clock:true,init:{notes:true},...options}),{page}=t;
 t.revision=rows?.length?4:0;
 t.book=(list,revision=t.revision)=>t.answer('notes',{revision,rows:list});
 if(rows)await t.book(rows);
 // Répondre comme Rust : la demande, puis le registre relu.
 t.write=async(list,extra)=>{
  await t.waiting('Notes');const q=await page.evaluate(()=>natif.waiting.find(q=>q.action==='Notes'));
  await t.answer('Notes',extra?{}:{revision:++t.revision,rows:list},extra);const {op,revision,row}=q;return {op,revision,row}
 };
 t.asked=()=>page.evaluate(()=>natif.calls.filter(q=>q.action==='Notes'||q.op==='notes').length);
 t.sent=()=>page.evaluate(()=>natif.calls.filter(q=>!['SaveStyle','Taskbar'].includes(q.action)&&q.op!=='notes').length);
 t.names=()=>page.locator('#ntListTable tbody tr:not(.tw-space) td:nth-child(2)').allInnerTexts();
 t.checked=()=>page.evaluate(()=>[wxPostes.selected().length,document.querySelectorAll('#ntListTable tbody input:checked').length]);
 // Un nouveau relevé du parc, avec les valeurs voulues sur certains postes.
 t.reread=async edits=>{
  await page.evaluate(edits=>{const park=natif.park;natif.park=()=>{const d=park();for(const [i,row] of Object.entries(edits))Object.assign(d.hosts[i],row);return d};wxSource.hosts(()=>{},true)},edits);
  await t.answer('hosts',{ready:true,count:12,stamp:'12/10/2026 08:00:00'});await t.apply(12)
 };
 t.row=name=>page.locator('#ntListTable tbody tr',{hasText:name});
 return t
}
const suites={
 // À l’ouverture, les rappels échus se présentent. Rien n’est coché, rien n’est envoyé.
 async ouverture(browser){
  const t=await desk(browser),{page}=t,before=await t.sent();
  assert.equal(await t.asked(),1,'Le carnet se lit une fois');
  assert.match(await t.text('#ntDue'),/^2 rappels échus PC-LAB-0001, Dupont Camille/);
  await t.shot('rappels');
  await page.locator('#ntDue button',{hasText:'Plus tard'}).click();assert(await page.locator('#ntDue').isHidden());
  await go(page,'Postes');assert(await page.locator('#ntDue').isHidden(),'« Plus tard » vaut pour la journée');
  // Le lendemain, la fenêtre restée ouverte le propose de nouveau.
  await page.clock.setFixedTime(new Date('2026-10-13T08:00:00'));await go(page,'Parc');
  assert.match(await t.text('#ntDue'),/^2 rappels échus/);
  await page.locator('#ntDue button',{hasText:'Voir À traiter'}).click();
  assert.equal(await t.on(),'Traiter');assert(await page.locator('#ntDue').isHidden());
  await t.book(FOUR);
  assert.deepEqual(await t.names(),['PC-LAB-0001','Dupont Camille']);
  assert.deepEqual(await t.checked(),[0,0]);assert.equal(await t.sent(),before);
  await t.end()
 },
 // Une seule liste pour les postes et les comptes. Ouvrir une ligne retrouve la fiche, sans cocher ni envoyer.
 async liste(browser){
  const t=await desk(browser),{page}=t;
  await go(page,'Traiter');await t.book(FOUR);
  assert.deepEqual(await t.names(),['PC-LAB-0001','Dupont Camille','PC-LAB-0003','PC-PARTI'],'Rappel le plus ancien d’abord, sans rappel à la fin');
  assert.equal(await t.text('#ntCount'),'4 sur 4 notes · 2 rappels échus');
  const cells=(await t.row('PC-LAB-0001').locator('td').allInnerTexts()).map(s=>s.replace(/\s+/g,' '));
  assert.deepEqual(cells.slice(1,4),['PC-LAB-0001','Poste','… En prêt']);assert.match(cells[4],/^✕ 10\/10\/2026 · il y a 2 j/);
  await t.shot('a-traiter');
  await page.selectOption('#ntByLabel','reparation');assert.deepEqual(await t.names(),['PC-LAB-0003']);
  await page.selectOption('#ntByLabel','*');await page.selectOption('#ntByDate','none');assert.deepEqual(await t.names(),['PC-PARTI']);
  await page.selectOption('#ntByDate','');await page.fill('#ntSearch','telephone dupont');assert.deepEqual(await t.names(),['Dupont Camille']);
  await page.fill('#ntSearch','introuvable');assert.match(await t.text('#ntListHolder'),/Aucune ligne avec ces filtres/);
  await page.fill('#ntSearch','');
  const before=await t.sent();
  await t.row('PC-LAB-0003').locator('td').nth(1).click();
  assert.equal(await t.on(),'Accueil');assert.equal(await t.text('#title'),'PC-LAB-0003');
  assert.match(await t.text('#hostFacts'),/En réparation/);assert.match(await t.text('#fcNote'),/^Note Modifier… ! En réparation Rappel 20\/10\/2026 · dans 8 j/);
  assert.deepEqual(await t.checked(),[0,0]);assert.equal(await t.sent(),before);
  // Un poste sorti du relevé garde sa note et le dit.
  await go(page,'Traiter');await t.book(FOUR);await t.row('PC-PARTI').locator('td').nth(1).click();
  assert.equal(await t.on(),'Traiter');assert.match(await t.status(),/PC-PARTI · Absent du parc visible/);
  // Deux fiches au même UUID : le poste n’est pas absent, il reste à départager.
  const hint=()=>t.row('PC-LAB-0003').locator('td').nth(1).getAttribute('title');
  await t.reread({2:{uuid:uuid(40)}});assert.match(await hint(),/^Absent du parc visible/);
  await t.reread({7:{uuid:uuid(3)},8:{uuid:uuid(3)}});assert.match(await hint(),/^UUID partagé par plusieurs fiches/);
  await t.row('PC-LAB-0003').locator('td').nth(1).click();
  assert.equal(await t.on(),'Traiter');assert.match(await t.status(),/PC-LAB-0003 · UUID partagé par plusieurs fiches/);
  // Un compte se rouvre par son identifiant dans l’annuaire. Aucun nom ne part.
  await t.row('Dupont').locator('td').nth(1).click();
  await t.waiting('noteOpen');const {form}=(await t.calls('noteOpen'))[0];
  assert.deepEqual(form,{op:'noteOpen',key:'user:'+guid});
  assert.deepEqual(await t.checked(),[0,0]);
  await t.end()
 },
 // Écrire une note depuis Intervenir : le contenu envoyé, puis ce que la fiche en montre.
 async saisie(browser){
  const t=await desk(browser,[]),{page}=t;
  assert(await page.locator('#ntDue').isHidden());
  await page.evaluate(()=>wxFiche.open(wxSource.current().hosts[1],'Résumé'));
  assert.match(await t.text('#fcNote'),/Aucune note, étiquette ni rappel/);
  await t.click('#hostAct');await t.click('#wxMenu [data-command=note]');
  assert.equal(await t.text('#ntTitle'),'Nouvelle note · PC-LAB-0002');assert(await page.locator('#ntClose').isHidden());
  assert.equal(await page.evaluate(()=>document.activeElement.id),'ntText');
  await page.fill('#ntText','Écran à changer');await page.selectOption('#ntLabel','stock');
  await page.locator('#ntDialog button',{hasText:'Dans 7 jours'}).click();assert.equal(await page.inputValue('#ntDay'),'2026-10-19');
  await t.shot('note');
  // Échap ferme sans écrire. La saisie se retrouve à la prochaine ouverture.
  await page.keyboard.press('Escape');assert(await page.locator('#ntDialog').isHidden());assert.equal((await t.calls('Notes')).length,0);
  await t.click('#fcNoteEdit');assert.equal(await page.inputValue('#ntText'),'Écran à changer');assert.match(await t.text('#ntSaid'),/n’était pas enregistrée/);
  await t.click('#ntSave');
  // Refus : une autre fenêtre a écrit. La saisie reste, l’autre version se montre, rien ne repart seul.
  const other=note({id:uuid(2),name:'PC-LAB-0002',text:'Déjà réservé',updated:'2026-10-12'});
  assert.deepEqual(await t.write(null,{ok:false,error:'Le carnet a changé dans une autre fenêtre. Relisez-le, puis recommencez. Rien n’a été écrit.'}),
   {op:'set',revision:0,row:{label:'stock',text:'Écran à changer',reminder:'2026-10-19',kind:'host',id:uuid(2),name:'PC-LAB-0002'}});
  t.revision=1;await t.book([other]);
  assert.match(await t.text('#ntSaid'),/changé dans une autre fenêtre/);assert.match(await t.text('#ntSaved'),/Déjà réservé/);
  assert.equal(await page.inputValue('#ntText'),'Écran à changer');assert.equal((await t.calls('Notes')).length,1);
  await t.click('#ntSave');
  const mine={...other,label:'stock',text:'Écran à changer',reminder:'2026-10-19'};
  assert.equal((await t.write([mine])).revision,1);
  assert(await page.locator('#ntDialog').isHidden());assert.match(await t.status(),/PC-LAB-0002 · Note enregistrée sur ce PC\. Rappel le 19\/10\/2026/);
  assert.match(await t.text('#hostFacts'),/En stock/);assert.match(await t.text('#fcNote'),/Écran à changer/);
  // La liste du menu Annuler ne laisse pas de brouillon.
  await t.click('#fcNoteEdit');assert.equal(await t.text('#ntTitle'),'Note · PC-LAB-0002');await page.fill('#ntText','essai');await t.click('#ntCancel');
  await t.click('#fcNoteEdit');assert.equal(await page.inputValue('#ntText'),'Écran à changer');await t.click('#ntCancel');
  await t.end()
 },
 // Reporter et clore. Rien ne s’écrit avant « Enregistrer », une clôture se confirme, et annuler n’envoie rien.
 async suites(browser){
  const t=await desk(browser),{page}=t,at=()=>page.evaluate(()=>document.activeElement.closest('#ntListTable tr')?.innerText.match(/PC-LAB-\d+|PC-PARTI|Dupont/)?.[0]||document.activeElement.tagName);
  await go(page,'Traiter');await t.book(FOUR);
  // Une lettre ou une flèche dans une liste fermée écrirait tout de suite. Les lignes n’en ont donc pas.
  assert.equal(await page.locator('#ntListTable tbody select').count(),0);
  const later=name=>t.row(name).locator('button[title=Reporter]');
  await later('PC-LAB-0001').focus();await page.keyboard.press('Enter');
  assert.equal(await page.evaluate(()=>document.activeElement.id),'ntDay');assert.equal(await t.text('#ntTitle'),'Note · PC-LAB-0001');
  await page.locator('#ntDialog button',{hasText:'Dans 30 jours'}).click();assert.equal((await t.calls('Notes')).length,0,'Choisir une date n’écrit rien');
  await t.click('#ntSave');
  const {op,row}=await t.write([{...FOUR[0],reminder:'2026-11-11'},...FOUR.slice(1)]);
  assert.deepEqual([op,row.id,row.reminder,row.text,row.label],['set',uuid(1),'2026-11-11',FOUR[0].text,'pret'],'Le report garde la note et l’étiquette');
  assert.match(await t.status(),/PC-LAB-0001 · Note enregistrée sur ce PC\. Rappel le 11\/11\/2026/);assert.equal(await t.on(),'Traiter');
  assert.deepEqual(await t.names(),['Dupont Camille','PC-LAB-0003','PC-LAB-0001','PC-PARTI']);
  assert.equal(await at(),'PC-LAB-0001','Le clavier reste sur la ligne enregistrée');
  await later('Dupont').click();await t.click('#ntCancel');assert.equal(await at(),'Dupont');
  const close=t.row('Dupont').locator('button[title=Clore]');
  await close.click();assert.match(await t.text('#confirmDialog'),/Clore la note de Dupont Camille .*effacés de ce PC\. Rien ne change dans WAPT ni dans l’annuaire/);
  await t.click('#cancelConfirm');assert.equal((await t.calls('Notes')).length,1);
  await close.click();await t.click('#approve');
  assert.deepEqual(await t.write([FOUR[2],FOUR[3]]),{op:'remove',revision:5,row:{kind:'user',id:guid}});
  assert.match(await t.status(),/Dupont Camille · Note close/);assert.equal((await t.names()).length,2);
  assert.equal(await at(),'PC-LAB-0003','La ligne suivante prend la place de celle qui est close');
  // Réponse perdue : rien n’est renvoyé, la liste et la saisie restent.
  await later('PC-LAB-0003').click();await page.locator('#ntDialog button',{hasText:'Demain'}).click();await t.click('#ntSave');
  await t.write(null,{ok:false,error:'Écriture impossible.'});await t.book([FOUR[2],FOUR[3]]);
  assert.match(await t.text('#ntSaid'),/Écriture impossible/);assert.equal(await page.inputValue('#ntDay'),'2026-10-13');
  assert.equal((await t.names()).length,2);assert.equal((await t.calls('Notes')).length,3);
  await t.end()
 },
 // Un nouveau relevé du parc laisse la liste, la ligne active et le défilement en place.
 async place(browser){
  const rows=Array.from({length:60},(_,i)=>note({id:uuid(i+1),name:'PC-LAB-'+String(i+1).padStart(4,'0'),text:'Texte '+i,reminder:'2027-01-'+String(1+i%28).padStart(2,'0')}));
  const t=await desk(browser,rows),{page}=t,at=()=>page.evaluate(()=>[document.activeElement.dataset.index,document.activeElement.innerText.match(/PC-LAB-\d+/)?.[0],document.getElementById('ntListHolder').scrollTop]);
  await go(page,'Traiter');await t.book(rows);
  await page.locator('#ntListTable tbody tr').first().focus();for(let i=0;i<31;i++)await page.keyboard.press('ArrowDown');
  const before=await at();assert.equal(before[0],'31','La flèche part de la ligne qui a le clavier');assert(before[2]>100);
  await t.reread({});assert.deepEqual(await at(),before);
  // Un poste renommé dans le parc redessine la liste. La ligne et le clavier restent.
  await t.reread({3:{name:'PC-LAB-9999'}});assert.equal(await t.row('PC-LAB-9999').count(),1);assert.deepEqual((await at()).slice(0,2),before.slice(0,2));
  // Une note changée ailleurs redessine la liste sans perdre la ligne.
  const moved=rows.map((r,i)=>i?r:{...r,text:'Modifié ailleurs'});
  await go(page,'Traiter');await page.evaluate(n=>{const tr=document.querySelector('#ntListTable tr[data-index="'+n+'"]');tr.focus();tr.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowDown',bubbles:true}))},29);
  const again=await at();await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPage',{detail:'Traiter'})));await t.book(moved,5);
  assert.deepEqual((await at()).slice(0,2),again.slice(0,2));
  await t.end()
 },
 // L’export se limite aux lignes cochées, après aperçu, sans identifiant.
 async export(browser){
  const t=await desk(browser),{page}=t;
  await go(page,'Traiter');await t.book(FOUR);
  assert(await page.locator('#ntShare').isDisabled());
  for(const name of ['PC-LAB-0001','Dupont'])await t.row(name).locator('input[type=checkbox]').check();
  assert.equal(await t.on(),'Traiter','Cocher n’ouvre pas la fiche');
  await t.click('#ntShare');assert.equal(await t.text('#ntExportTitle'),'Exporter 2 notes');await t.shot('note-export');
  const shown=await t.text('#ntPreview');assert.match(shown,/PC-LAB-0001 Poste En prêt .*sacoche.*Dupont Camille Compte/);assert.doesNotMatch(shown,/PC-LAB-0003|PC-PARTI|0000-|1111/);
  await t.click('#ntExportCopy');const copied=(await t.calls('Copy')).at(-1).text;
  assert.equal(copied.split('\r\n').length,3);assert.match(copied,/^Cible\tType\tÉtiquette\tNote\tRappel\tNotée le\r\n/);assert.doesNotMatch(copied,/0000-|1111-/);
  await t.click('#ntExportSave');await t.waiting('ExportTable');
  const {columns,rows}=(await t.calls('ExportTable'))[0];assert.equal(columns.length,6);assert.deepEqual(rows.map(r=>r[0]),['PC-LAB-0001','Dupont Camille']);assert(rows.every(r=>r.length===6&&r.every(v=>typeof v==='string')));
  await t.answer('ExportTable',{message:'2 lignes enregistrées dans notes.csv.'});assert.match(await t.text('#ntExportSaid'),/2 lignes enregistrées/);
  await t.end()
 },
 // Un poste en prêt, en réparation ou en stock peut sortir des postes silencieux. « À suivre » ne l’excuse pas.
 async silencieux(browser){
  const rows=[...FOUR,note({id:uuid(4),name:'PC-LAB-0004',label:'suivre'})],t=await desk(browser,rows),{page}=t;
  const old={contact:'2026-08-01T08:00:00'};await t.reread({0:old,2:old,3:old,4:old,5:{contact:null},6:{contact:'hier'}});
  assert.equal(await t.asked(),1,'Un nouveau relevé garde le carnet lu');
  await go(page,'Traiter');await t.book(rows);
  assert.equal(await t.text('#ntSilent'),'4 postes sans contact depuis plus de 30 jours, dont 2 en prêt, en réparation ou en stock. 2 postes sans date de contact, non comptés.');
  assert.equal(await t.text('#ntReach'),'Ouvrir 2 postes dans Postes');
  await t.click('#ntReach');assert.equal(await t.on(),'Postes');
  assert.deepEqual(await page.locator('#machineTable tbody tr').evaluateAll(l=>l.map(n=>n.innerText.match(/PC-LAB-\d+/)[0])),['PC-LAB-0004','PC-LAB-0005']);
  assert.equal((await t.checked())[0],0);
  assert.deepEqual(await page.evaluate(()=>[0,3,4].map(i=>wxCarnet.away(wxSource.current().hosts[i]))),['En prêt','','']);
  await go(page,'Traiter');await t.book(rows);await page.uncheck('#ntLess');assert.equal(await t.text('#ntReach'),'Ouvrir 4 postes dans Postes');
  // Un relevé sans aucune date ne vaut pas « 0 poste silencieux ».
  await t.reread(Object.fromEntries(Array.from({length:12},(_,i)=>[i,{contact:''}])));
  assert.equal(await t.text('#ntSilent'),'Le relevé ne donne la date de dernier contact d’aucun poste.');
  assert.equal(await t.text('#ntReach'),'Ouvrir dans Postes');assert(await page.isDisabled('#ntReach'));assert.equal(await page.getAttribute('#ntReach','data-why'),'Aucune date de contact dans ce relevé.');
  await t.end()
 },
 // La fiche de l’annuaire montre la note de son objet et ouvre la même saisie.
 async annuaire(browser){
  const t=await desk(browser),{page}=t;
  await page.evaluate(()=>show('Annuaire'));await t.waiting('open');
  const card=(name,keys)=>({revision:1,module:'Annuaire',html:'<section class="card tint"><div class="between"><h2>'+name+'</h2></div><div class="actions"><button class="outline" data-view="Traiter" '+keys+'>Note et rappel…</button></div></section>'});
  await t.answer('open',card('Dupont Camille','data-key="user:'+guid.toUpperCase()+'"'));
  assert.match(await t.text('.nt-seen'),/Rappel échu · 12\/10\/2026 · aujourd’hui Rappeler pour le téléphone/);await t.shot('note-annuaire');
  await page.locator('#Annuaire [data-view=Traiter]').click();
  assert.equal(await t.text('#ntTitle'),'Note · Dupont Camille');assert.equal(await page.inputValue('#ntText'),'Rappeler pour le téléphone');
  await page.selectOption('#ntLabel','suivre');await t.click('#ntSave');
  const {row}=await t.write([{...FOUR[1],label:'suivre'}]);assert.deepEqual([row.kind,row.id.toLowerCase()],['user',guid]);
  assert.match(await t.text('.nt-seen'),/^… À suivre/);assert.equal(await t.on(),'Annuaire');
  // Une note prise sur l’ordinateur avant son arrivée dans WAPT reste sur sa fiche, et se modifie là.
  const early=note({kind:'computer',id:'33333333-4444-5555-6666-777777777777',name:'PC-LAB-0007',text:'À préparer'});
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPage',{detail:'Traiter'})));await t.book([early],7);
  await page.evaluate(()=>show('Annuaire',{op:'openObject',key:'computer:33333333-4444-5555-6666-777777777777'}));
  await t.answer('openObject',card('PC-LAB-0007','data-key="host:'+uuid(7)+'" data-also="computer:33333333-4444-5555-6666-777777777777"'));
  assert.match(await t.text('.nt-seen'),/^À préparer/);await page.locator('#Annuaire [data-view=Traiter]').click();
  assert.equal(await page.inputValue('#ntText'),'À préparer');await page.fill('#ntText','Prêt à livrer');await t.click('#ntSave');
  const {row:again}=await t.write([{...early,text:'Prêt à livrer'}]);assert.deepEqual([again.kind,again.id],['computer',early.id]);
  await t.end()
 },
 // Fonction coupée, natif sans carnet, carnet illisible, autre compte, UUID douteux.
 async limites(browser){
  let t=await desk(browser,null,{init:{}});
  assert.equal(await t.asked(),0,'Un natif sans carnet n’est jamais interrogé');
  await t.page.evaluate(()=>wxFiche.open(wxSource.current().hosts[0],'Résumé'));
  assert(await t.page.locator('#fcNote').isHidden());assert.equal(await t.page.evaluate(()=>wxGestes.of('host',wxSource.current().hosts[0]).some(g=>g.id==='note')),false);
  await t.end();

  t=await desk(browser,null);
  await t.answer('notes',{error:'Carnet illisible. Effacez-le dans Réglages pour repartir.',closed:false});
  await go(t.page,'Traiter');await t.answer('notes',{error:'Carnet illisible. Effacez-le dans Réglages pour repartir.',closed:false});
  assert.match(await t.text('#ntProblem'),/^Carnet illisible/);assert.doesNotMatch(await t.text('#Traiter'),/Rien à traiter/,'Illisible ne veut pas dire vide');
  // Relire reste possible quand rien n’a encore été lu.
  await t.click('#ntAgain');await t.answer('notes',{error:'Lecture interrompue. Relisez le carnet.',closed:false});assert.match(await t.text('#ntProblem'),/^Lecture interrompue/);
  await t.page.evaluate(()=>wxFiche.open(wxSource.current().hosts[0],'Résumé'));
  assert(await t.page.locator('#fcNoteEdit').isDisabled());assert.equal(await t.page.evaluate(()=>wxCarnet.open({kind:'host',id:'x',name:'x'})),false);
  assert.equal(await t.page.evaluate(()=>!!wxSource.current()),true,'La session reste ouverte');
  await t.end();

  t=await desk(browser);
  const {page}=t;
  await page.evaluate(()=>{wxFiche.open(wxSource.current().hosts[0],'Résumé');dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['Traiter','Garanties']}}))});
  for(const q of ['#fcNote','#ntDue','#nav [data-go=Traiter]'])assert(await page.locator(q).isHidden(),q);
  assert.doesNotMatch(await t.text('#hostFacts'),/En prêt/);
  assert.equal(await page.evaluate(()=>wxGestes.of('host',wxSource.current().hosts[0]).some(g=>g.id==='note')),false);
  const asked=await t.asked();await page.evaluate(()=>{wxCarnet.open({kind:'host',id:'00000000',name:'x'});send('Notes',{op:'set'});send('Api',{op:'notes'})});assert.equal(await t.asked(),asked);
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:[]}})));assert.match(await t.text('#hostFacts'),/En prêt/);
  // Un UUID partagé ne reçoit pas de note.
  await t.reread({5:{uuid:uuid(5)}});
  const reason=await page.evaluate(()=>wxGestes.of('host',wxSource.current().hosts[5]).find(g=>g.id==='note').reason);assert.match(reason,/UUID à vérifier/);
  // La note d’un poste ne s’affiche sur aucune des deux fiches qui portent son UUID, et n’en retire aucune des silencieux.
  await t.reread({5:{uuid:uuid(6)},6:{uuid:uuid(1)}});
  for(const i of [0,6]){
   await page.evaluate(i=>wxFiche.open(wxSource.current().hosts[i],'Résumé'),i);
   assert.doesNotMatch(await t.text('#hostFacts'),/En prêt|Rappel échu/);assert.match(await t.text('#fcNote'),/^Note Ajouter… UUID à vérifier dans Postes\./);assert(await page.isDisabled('#fcNoteEdit'));
   assert.equal(await page.evaluate(i=>wxCarnet.away(wxSource.current().hosts[i]),i),'')
  }
  await t.reread({6:{uuid:uuid(7)}});await page.evaluate(()=>wxFiche.open(wxSource.current().hosts[0],'Résumé'));assert.match(await t.text('#hostFacts'),/En prêt/);
  // Un autre compte retrouve ses notes, jamais celles du précédent.
  await page.evaluate(()=>{const s=wxSource.current();s.user='second';dispatchEvent(new CustomEvent('wxData',{detail:s}))});
  await t.waiting('notes');assert.equal(await page.evaluate(()=>wxCarnet.of('host',wxSource.current().hosts[0].uuid)),null);
  assert.deepEqual(await page.evaluate(()=>['Rappeler pour le téléphone','PC-PARTI','Dupont Camille'].filter(v=>document.body.textContent.includes(v)||[...document.querySelectorAll('input,textarea')].some(n=>n.value.includes(v)))),[],'Rien ne reste dans la page');
  await t.book([],0);await go(page,'Traiter');await t.book([],0);assert.match(await t.text('#Traiter'),/Rien à traiter/);await t.shot('a-traiter-vide');
  await t.end()
 }
};
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true}),wanted=process.argv.slice(2);
 try{for(const [name,run] of Object.entries(suites))if(!wanted.length||wanted.includes(name)){await run(browser);console.log('ok',name)}}
 finally{await browser.close()}
 console.log('Notes, étiquettes et rappels · réussi')
})().catch(e=>{console.error(e);process.exitCode=1});
