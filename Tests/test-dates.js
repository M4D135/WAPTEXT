'use strict';
// Mêmes dates et mêmes mots partout. Un parc fictif porte chaque code WAPT : l’écran donne le mot
// français, l’infobulle garde le code. Les vues calculées par Rust n’affichent plus de date brute.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium}=require('playwright'),{start}=require('./natif-lectures.js'),nativeViews=require('./vues-rust.js');
const read=file=>JSON.parse(fs.readFileSync(path.join(__dirname,file),'utf8'));
const WORDS={OK:'OK','UP-TO-DATE':'OK','TO-UPGRADE':'À mettre à jour',UPGRADE_NEEDED:'À mettre à jour','TO-UPDATE':'À mettre à jour',WARNING:'Avertissement',RUNNING:'En cours',PENDING:'En attente',
 ERROR:'Erreur',FAILED:'Erreur','INSTALL-ERROR':'Erreur',UNKNOWN:'Inconnu','ETAT-NEUF':'Inconnu'};
const DATE=/^\d\d\/\d\d\/\d{4} \d\d:\d\d · (?:à l’instant|hier|demain|(?:il y a|dans) \d+ (?:min|h|j|mois|ans))$/;
const plain=s=>s.replace(/\s+/g,' ').trim();

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  const t=await start(browser,{}),p=t.page,codes=Object.keys(WORDS);
  await p.evaluate(codes=>{
   show('Requetes');
   const park=natif.park(),day=n=>new Date(Date.now()-n*86400000).toISOString();
   park.revision=++natif.revision;
   park.hosts=park.hosts.slice(0,codes.length+1).map((h,i)=>({...h,status:codes[i]||'',audit:['OK','WARNING','ERROR','UNKNOWN'][i%4],contact:i?day(i):'',inventory:i===1?'date illisible':h.inventory}));
   window.parc=park
  },codes);
  const query=async(op,data=null,arg='')=>{
   await p.locator('#queries [data-query-op='+op+']').click();
   if(arg)await p.fill('#q-argument',arg);
   await p.locator('#q-run').click();await t.waiting(op);
   await p.evaluate(([op,data])=>natif.reply(natif.take(op),data||parc),[op,data]);
   await p.waitForFunction(()=>!wxBusy()&&$('q-rows').childElementCount)
  };
  await query('hosts');
  const rows=await p.$$eval('#q-rows tr',list=>list.map(tr=>[...tr.cells].map(c=>({text:c.textContent,raw:c.title,tip:c.firstElementChild?.title||'',tone:c.firstElementChild?.dataset.tone||''}))));
  assert.equal(rows.length,codes.length+1);
  codes.forEach((code,i)=>{
   const state=rows[i][2];
   assert.equal(plain(state.text).replace(/^\S /,''),WORDS[code],code);
   assert.deepEqual([state.raw,state.tip],[code,'Code WAPT · '+code]);
   assert.match(state.text,/^[✓!✕…○?] /,'Une forme accompagne la couleur');
   if(i)assert.match(rows[i][1].text,DATE)
  });
  assert.equal(rows[0][1].text,'–');assert.equal(rows.at(-1)[2].text,'–');
  assert.match(rows[1][1].tip,/^UTC \d{4}-\d\d-\d\d \d\d:\d\d:\d\d$/);
  assert.deepEqual([rows[1][6].text,rows[1][6].tip],['date illisible','Date illisible · texte d’origine']);
  // On cherche le mot affiché ou le code reçu. Un widget ou un export garde les valeurs de WAPT.
  const found=async term=>{await p.fill('#q-search',term);await p.press('#q-search','Enter');return p.locator('#q-rows tr').count()};
  assert.equal(await found('à mettre à jour'),3);assert.equal(await found('TO-UPGRADE'),1);assert.equal(await found('ETAT-NEUF'),1);
  const raw=await p.evaluate(()=>wxProjection.dataset('hosts',parc).values[2]);
  assert.deepEqual([raw[2],raw[1]],['TO-UPGRADE',await p.evaluate(()=>parc.hosts[2].contact)]);
  // Un rapport du serveur : la colonne donne le sens du code, la valeur donne la date.
  await query('report',{columns:['computer_name','host_status','last_seen_on','version'],values:[['PC-LAB-0001','ERROR','2026-10-11 08:02:30','2026-10-11']]},'19');
  const cells=await p.$$eval('#q-rows td',list=>list.map(c=>c.textContent));
  assert.equal(cells[1],'✕ Erreur');assert.match(cells[2],/^11\/10\/2026 08:02 · /);assert.equal(cells[3],'2026-10-11','Une version n’est pas une date');
  await t.shot('dates-rapport');
  assert.deepEqual(t.faults,[]);await p.context().close();

  // Le relevé matériel : horodatage du serveur et dates WMI. Une date ambiguë, jour ou mois en tête,
  // reste telle quelle. La copie garde les valeurs reçues.
  const m=await start(browser,{}),boot='20260228093000.500000+060';
  await m.page.evaluate(()=>{wxSource.selectTarget(wxSource.current().hosts[0]);show('Inventaire')});
  await m.click('#hostEquipment');
  await m.answer('equipment',{groups:[
   {section:'WMI',title:'Système d’exploitation · Win32_OperatingSystem',date:'2026-03-01T22:15:00Z',rows:[{label:'Dernier démarrage',value:boot,date:true},{label:'Version',value:'10.0.22631'}]},
   {section:'WMI',title:'Correctif · Win32_QuickFixEngineering',date:'',rows:[{label:'Installation',value:'10/11/2026'}]}]});
  const heads=await m.page.$$eval('.eq-sub',list=>list.map(n=>n.textContent)),values=await m.page.$$eval('.eq-field dd',list=>list.map(n=>n.textContent));
  assert.match(heads[0],/^WMI · /);assert.match(heads[0].slice(6),DATE);assert.equal(heads[1],'WMI · –');
  assert.match(values[0],DATE);assert.deepEqual(values.slice(1),['10.0.22631','10/11/2026']);
  await m.shot('dates-materiel');
  await m.click('#eqResults button:has-text("Copier la vue")');await m.click('#ivCopySend');await m.page.waitForFunction(()=>natif.calls.some(q=>q.action==='Copy'));
  const copied=(await m.calls('Copy')).at(-1).text;
  assert.ok(copied.includes('2026-03-01T22:15:00Z')&&copied.includes(boot)&&copied.includes('Date absente'));
  assert.deepEqual(m.faults,[]);await m.page.context().close();

  // Chaque vue que les essais Rust écrivent, sauf les textes à copier, qui gardent leur format.
  const u=await start(browser,{}),views={...read('vues.json'),...read('arbre-ad.json')};
  const go=await nativeViews(u);
  const left=await u.page.evaluate(views=>{
   const box=document.body.appendChild(document.createElement('div')),out=[];
   let dates=0,states=0;
   for(const [name,view] of Object.entries(views))if(view.html){
    box.innerHTML=view.html;
    const received=box.textContent;
    wxFormat.fill(box);
    if(wxFormat.source(box)!==received)out.push([name,'Une copie perdrait le texte reçu']);
    for(const n of box.querySelectorAll('time')){dates++;if(!n.title)out.push([name,'sans infobulle',n.textContent])}
    states+=box.querySelectorAll('.wx-state').length;
    if(box.querySelector('data[value]'))out.push([name,'état brut']);
    const walk=document.createTreeWalker(box,NodeFilter.SHOW_TEXT);
    while(walk.nextNode()){
     const n=walk.currentNode;
     if(n.parentElement.closest('time,textarea,pre,option,svg'))continue;
     const raw=n.data.match(/.{0,30}(?:\d\d\/\d\d(?:\/\d{4})?|\d{4}-\d\d-\d\d) ?(?:·|à|T)? ?\d\d(?: h |:)\d\d.{0,12}/);
     if(raw)out.push([name,raw[0]])
    }
   }
   box.remove();return {out,dates,states}
  },views);
  // Les verrouillages passent à la forme commune avec la piste qui les réécrit.
  assert.deepEqual(left.out.filter(([,text])=>!/Lecture du \d\d\/\d\d · /.test(text)),[]);
  assert.ok(left.dates>100&&left.states>20,JSON.stringify([left.dates,left.states]));
  // Dans une petite fenêtre, une ligne se coupe entre deux mots, jamais dans « Joignable » ni dans une date.
  await u.page.setViewportSize({width:900,height:600});await go('Analyse');
  const cut=await u.page.$$eval('#Analyse td .wx-state,#Analyse td time>span',list=>list.filter(n=>n.checkVisibility()).map(n=>{
   const r=document.createRange();r.selectNodeContents(n.lastChild);
   return [n.textContent,new Set([...r.getClientRects()].map(b=>Math.round(b.top))).size]
  }));
  assert.ok(cut.length>20);assert.deepEqual(cut.filter(([,lines])=>lines>1),[]);
  assert.deepEqual(u.faults,[]);await u.page.context().close();
  console.log('PASS dates · '+codes.length+' codes WAPT, '+left.dates+' dates et '+left.states+' états dans les vues Rust, recherche par mot et par code, valeurs reçues gardées')
 }finally{await browser.close()}
})().catch(error=>{console.error(error);process.exitCode=1});
