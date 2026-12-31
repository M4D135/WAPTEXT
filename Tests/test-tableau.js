'use strict';
// Tableau commun seul, dans une page vide. Aucune fiche réelle, aucun pont natif.
const {chromium}=require('playwright');
const assert=require('node:assert/strict');
const fs=require('node:fs'),path=require('node:path');
const source=fs.readFileSync(path.resolve(__dirname,'../Rust/interface/tableau.js'),'utf8');
const page_=`<!doctype html><html lang="fr"><head><meta charset="utf-8"><style>
:root{--line:#d9e3f3;--surface:#fff;--ink:#123;--secondary:#567;--blue:#145ad4;--wx-soft:#f1f7ff;--wx-hover:#dbeaff;--wx-raised:#eaf1fe}
body{margin:0;font:13px sans-serif}button{font:inherit}</style></head><body><button id="avant">avant</button><div id="lieu" style="--tw-height:420px;width:900px"></div><button id="apres">après</button></body></html>`;
function prepare(){
 const jour=86400000,debut=Date.UTC(2026,0,1);
 window.lignes=Array.from({length:10000},(_,i)=>({nom:'PC-'+i,site:['AA','BB','','Évreux'][i%4],taille:i%7?i*3%1000:null,
  vu:i%5?debut+(i*37%400)*jour:null,note:i===3?'une\tligne\nen deux':'note '+i,libre:i!==5}));
 window.coches=new Set();window.journal=[];
 window.monter=(o={})=>{
  document.getElementById('lieu').replaceChildren();coches.clear();journal.length=0;
  window.t=wxTableau.create({id:'essai',label:'Essai',tie:'nom',groups:[{key:'site',title:'Site',value:r=>r.site}],
   columns:[{key:'nom',title:'Poste',pinned:true,value:r=>r.nom},{key:'site',title:'Site',value:r=>r.site},
    {key:'taille',title:'Taille',type:'number',value:r=>r.taille},{key:'vu',title:'Contact',value:r=>r.vu,text:r=>r.vu===null?'':new Date(r.vu).toISOString().slice(0,10)},
    {key:'note',title:'Note',value:r=>r.note},{key:'cache',title:'Cachée',hidden:true,value:()=> 'secret'}],
   check:{allowed:r=>r.libre,has:r=>coches.has(r),change(list,on){for(const r of list)on?coches.add(r):coches.delete(r);journal.push(['cases',list.length,on]);t.refresh()}},
   rowLabel:r=>r.nom,open:r=>journal.push(['ouvrir',r.nom]),onAside:(r,on)=>journal.push(['volet',r.nom,on]),
   onCopy:r=>journal.push(['copie',r.length]),onLayout:l=>journal.push(['forme',l]),onPosition:p=>{window.place=p},
   empty:()=> 'Rien ici.',...o});
  document.getElementById('lieu').append(t.pager(),t.root,t.columnPanel());t.setData(lignes);return t
 }
}
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1100,height:900},locale:'fr-FR'}),faults=[];
  page.setDefaultTimeout(5000);page.on('pageerror',e=>faults.push(e.message));
  await page.setContent(page_);await page.evaluate(source);await page.evaluate(prepare);
  const rows='#essaiTable tbody tr:not(.tw-space)',ev=(f,a)=>page.evaluate(f,a);
  const noms=()=>ev(()=>t.view.slice(0,5).map(r=>r.nom));
  const dessin=()=>page.locator(rows).count();
  const frame=()=>ev(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))));
  const actif=()=>ev(()=>document.activeElement.closest?.('tbody tr')?.children[1]?.textContent||document.activeElement.id);

  // Dix mille lignes, quelques dizaines dans la page.
  const cout=await ev(()=>{const a=performance.now();monter();return performance.now()-a});
  assert(cout<900,'Ouverture de 10 000 lignes en '+Math.round(cout)+' ms');
  assert(await dessin()<60,'Seules les lignes visibles sont dessinées');
  assert.equal(await page.getAttribute('#essaiTable','aria-rowcount'),'10001');
  assert.deepEqual(await ev(()=>[place.first,place.total]),[1,10000]);
  assert.deepEqual(await noms(),['PC-0','PC-1','PC-2','PC-3','PC-4']);
  await ev(()=>{t.holder.scrollTop=t.holder.scrollHeight});await frame();
  assert.equal(await page.locator(rows).last().locator('td').nth(1).textContent(),'PC-9999','La fin est atteinte');
  assert.equal(await ev(()=>place.last),10000);
  assert(await dessin()<60);
  await ev(()=>{t.holder.scrollTop=t.holder.scrollHeight/2});await frame();
  const milieu=await ev(()=>({p:place,rang:Number(document.querySelector('#essaiTable tbody tr:not(.tw-space)').getAttribute('aria-rowindex'))}));
  assert(Math.abs(milieu.p.first-5000)<30&&milieu.p.last>milieu.p.first&&milieu.p.last-milieu.p.first<25,JSON.stringify(milieu));
  assert(milieu.rang<milieu.p.first+2&&milieu.rang>milieu.p.first-20);
  const lent=await ev(()=>{const h=t.holder;let pire=0;for(let i=0;i<60;i++){const a=performance.now();h.scrollTop=i*4000;h.dispatchEvent(new Event('scroll'));t.go(1);pire+=performance.now()-a}return pire/60});
  assert(lent<40,'Un dessin complet prend '+lent.toFixed(1)+' ms');

  // Tri : nombres, dates, accents, absents toujours à la fin, égalités par nom.
  const tri=(k,o)=>ev(([k,o])=>{const a=performance.now();t.sort(k,o);return performance.now()-a},[k,o]);
  assert(await tri('taille',1)<500);
  assert.deepEqual(await ev(()=>{const v=t.view.map(r=>r.taille),n=v.indexOf(null);return [v.slice(0,n).every((x,i,a)=>!i||x>=a[i-1]),v.slice(n).every(x=>x===null)]}),[true,true]);
  await tri('taille',-1);
  assert.deepEqual(await ev(()=>{const v=t.view.map(r=>r.taille),n=v.indexOf(null);return [v.slice(0,n).every((x,i,a)=>!i||x<=a[i-1]),v.slice(n).every(x=>x===null),n]}),[true,true,8571]);
  await tri('site',1);
  assert.deepEqual(await ev(()=>[...new Set(t.view.map(r=>r.site))]),['AA','BB','Évreux','']);
  assert.deepEqual(await noms(),['PC-0','PC-4','PC-8','PC-12','PC-16'],'Égalité départagée par nom, en ordre naturel');
  assert.equal(await page.getAttribute('#essaiTable th[data-column=site]','aria-sort'),'ascending');
  await page.click('#essaiTable th[data-column=site] .tw-sort');
  assert.equal(await page.getAttribute('#essaiTable th[data-column=site]','aria-sort'),'descending');
  assert.equal(await page.locator('#essaiTable th[aria-sort]').count(),1);
  const vite=await ev(()=>{t.sort('vu',1);const a=performance.now();t.sort('vu',-1);return performance.now()-a});
  assert(vite<250,'Second tri en '+Math.round(vite)+' ms');

  // Clavier.
  await ev(()=>monter());
  await page.focus('#essaiHolder');await page.keyboard.press('ArrowDown');
  assert.equal(await actif(),'PC-0');
  await page.keyboard.press('ArrowDown');assert.equal(await actif(),'PC-1');
  await page.keyboard.press('Enter');await page.keyboard.press('ArrowRight');await page.keyboard.press('ArrowLeft');
  assert.deepEqual(await ev(()=>journal),[['ouvrir','PC-1'],['volet','PC-1',true],['volet','PC-1',false]]);
  await page.keyboard.press('End');assert.equal(await actif(),'PC-9999');
  await page.keyboard.press('PageUp');const saut=Number((await actif()).slice(3));assert(saut<9999&&saut>9970,'Page haut : '+saut);
  await page.keyboard.press('Home');assert.equal(await actif(),'PC-0');
  await page.keyboard.press('Space');assert.deepEqual(await ev(()=>[...coches].map(r=>r.nom)),['PC-0']);
  for(let i=0;i<6;i++)await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Shift+Space');
  assert.deepEqual(await ev(()=>[...coches].map(r=>r.nom)),['PC-0','PC-1','PC-2','PC-3','PC-4','PC-6'],'Une ligne non cochable reste décochée');
  await page.keyboard.press('Shift+ArrowDown');assert(await ev(()=>coches.has(lignes[7])));
  await page.keyboard.press('Control+c');assert.deepEqual(await ev(()=>journal.at(-1)),['copie',7]);
  await page.keyboard.press('Control+a');assert.equal(await ev(()=>coches.size),9999);
  assert.equal(await page.isChecked('#essaiPageToggle'),true);
  assert.equal(await page.locator(rows+'[tabindex="0"]').count(),1,'Une seule ligne dans le parcours de tabulation');
  await page.keyboard.press('Tab');assert.equal(await ev(()=>document.querySelector('#essaiTable').contains(document.activeElement)),false,'Tab sort du tableau');
  await ev(()=>t.focus(lignes[0]));
  await ev(()=>{t.holder.scrollTop=90000});await frame();
  assert.equal(await actif(),'essaiHolder','Le curseur reste dans le tableau quand sa ligne disparaît');
  await page.keyboard.press('ArrowDown');assert.equal(await actif(),'PC-1','Les flèches repartent de la ligne quittée');
  // Un menu qui se ferme rend le curseur à sa ligne. Les touches visent alors celle-là, pas la précédente.
  await ev(()=>{monter();t.focus(lignes[0])});await page.locator(rows).nth(3).evaluate(tr=>tr.focus());
  await page.keyboard.press('ArrowRight');assert.deepEqual(await ev(()=>journal.at(-1)),['volet','PC-3',true]);
  await page.keyboard.press('Space');assert.deepEqual(await ev(()=>[...coches].map(r=>r.nom)),['PC-3']);assert.equal(await page.locator(rows+'[tabindex="0"]').count(),1);
  await page.keyboard.press('ArrowDown');assert.equal(await actif(),'PC-4');
  // Le clic droit désigne la ligne, comme le clic. Redessinée, elle reste marquée.
  const marque=()=>page.locator('#essaiTable tr.tw-active').evaluateAll(l=>l.map(tr=>tr.children[1].textContent));
  await page.locator(rows).nth(5).click({button:'right'});assert.deepEqual(await marque(),['PC-5']);
  await ev(()=>{t.holder.scrollTop=90000});await frame();assert.deepEqual(await marque(),[]);await ev(()=>{t.holder.scrollTop=0});await frame();assert.deepEqual(await marque(),['PC-5']);
  await ev(()=>t.update());assert.deepEqual(await marque(),['PC-5']);
  // L’ordre change : le curseur suit sa ligne, il ne reste pas au même rang sur une autre. Un jeu relu la retrouve aussi.
  await ev(()=>{t.focus(lignes[2]);t.setView(lignes.slice(0,9),{keep:true});t.sort('nom',-1)});assert.equal(await actif(),'PC-2');assert.deepEqual(await marque(),['PC-2']);
  await ev(()=>{const neuves=lignes.slice(0,9).map(r=>({...r}));t.setData(neuves,{keep:true,twin:r=>neuves.find(n=>n.nom===r.nom)})});assert.equal(await actif(),'PC-2');await page.keyboard.press('ArrowDown');assert.equal(await actif(),'PC-1');
  await ev(()=>t.setData(lignes.slice(3,9),{keep:true}));assert.equal(await actif(),'essaiHolder','La ligne n’est plus là, le curseur reste dans le tableau');assert.deepEqual(await marque(),[]);

  // Souris : extension par Maj, y compris sur des lignes jamais dessinées.
  await ev(()=>monter());
  await page.locator(rows).nth(1).locator('input').click();
  await ev(()=>{t.holder.scrollTop=30*600});await frame();
  const loin=await page.locator(rows).nth(14).locator('td').nth(1).textContent();
  await page.locator(rows).nth(14).locator('input').click({modifiers:['Shift']});
  assert.equal(await ev(()=>coches.size),Number(loin.slice(3))-1,'De PC-1 à '+loin+' sauf PC-5');
  assert(!(await ev(()=>journal.some(j=>j[0]==='ouvrir'))),'Cocher n’ouvre pas');
  await page.locator(rows).nth(14).locator('td').nth(2).click();
  assert.deepEqual(await ev(()=>journal.at(-1)),['ouvrir',loin]);

  // Colonnes : présentation enregistrée relue avec prudence, masquer, déplacer, élargir.
  const titres=()=>page.locator('#essaiTable th[data-column]').evaluateAll(n=>n.map(x=>x.dataset.column).join());
  await ev(()=>monter({layout:{order:['vu','inconnue','vu','nom'],hidden:['note','nom','inconnue'],widths:{vu:5000,site:'x',nom:80},sort:{key:'note',order:-1},group:'zz',size:33}}));
  assert.equal(await titres(),'nom,vu,site,taille','Inconnues et doublons retirés, colonne fixe en tête, oubliées remises à leur place, une colonne facultative ajoutée depuis reste masquée');
  const forme=await ev(()=>t.layout);
  assert.deepEqual([forme.widths,forme.sort,forme.group,forme.size],[{vu:1600,nom:80},{key:'nom',order:1},'',0]);
  await ev(()=>monter());assert.equal(await titres(),'nom,site,taille,vu,note');
  assert.equal(await ev(()=>t.showColumn('nom',false)),false,'La colonne fixe ne se masque pas');
  await page.locator('#essaiColumns li[data-column=cache] input').check();assert.equal(await titres(),'nom,site,taille,vu,note,cache');
  await page.locator('#essaiColumns li[data-column=vu] [data-move="-1"]').click();assert.equal(await titres(),'nom,site,vu,taille,note,cache');
  assert.equal(await ev(()=>document.activeElement.dataset.move),'-1','Le curseur reste sur le bouton');
  await page.focus('#essaiTable th[data-column=vu] .tw-sort');await page.keyboard.press('Alt+ArrowRight');
  assert.equal(await titres(),'nom,site,taille,vu,note,cache');
  assert.equal(await ev(()=>document.activeElement.closest('th').dataset.column),'vu');
  const largeur=()=>ev(()=>Math.round(document.querySelector('#essaiTable th[data-column=vu]').getBoundingClientRect().width));
  const avant=await largeur();await page.keyboard.press('Alt+Shift+ArrowRight');assert.equal(await largeur(),avant+16);
  const total=()=>ev(()=>{const w=[...document.querySelectorAll('#essaiTable th')].map(n=>n.getBoundingClientRect().width);return Math.round(w.reduce((a,b)=>a+b,0))});
  await ev(()=>t.resetWidths());
  assert.equal(await total(),await ev(()=>t.holder.clientWidth),'Sans réglage, les colonnes remplissent la largeur');
  await ev(()=>{document.getElementById('lieu').style.width='1050px'});await frame();
  assert.equal(await total(),await ev(()=>t.holder.clientWidth),'La largeur suit la fenêtre');
  await ev(()=>{document.getElementById('lieu').style.width='900px'});await frame();
  await page.focus('#essaiTable th[data-column=vu] .tw-sort');await page.keyboard.press('Alt+Shift+ArrowRight');
  const tirer=async(de,vers,y)=>{await page.mouse.move(de,y);await page.mouse.down();await page.mouse.move((de+vers)/2,y,{steps:4});await page.mouse.move(vers,y,{steps:4});await page.mouse.up()};
  const cadre=k=>page.locator('#essaiTable th[data-column='+k+']').boundingBox();
  let b=await cadre('vu');await tirer(b.x+b.width-3,b.x+b.width+57,b.y+8);
  assert(Math.abs(await largeur()-(avant+76))<=2,'Largeur suivie à la souris');
  assert.equal(await page.locator('#essaiTable th[aria-sort]').getAttribute('data-column'),'nom','Élargir ne trie pas');
  b=await cadre('vu');await page.mouse.dblclick(b.x+b.width-3,b.y+8);
  assert.deepEqual(await ev(()=>{const td=document.querySelector('#essaiTable tbody tr[data-index="1"]').children[4];return [td.textContent,td.scrollWidth<=td.clientWidth,td.offsetWidth<110]}),['2026-02-07',true,true],'Double-clic : largeur du contenu');
  const de=await cadre('note'),vers=await cadre('site');await tirer(de.x+20,vers.x+6,de.y+10);
  assert.equal(await titres(),'nom,note,site,taille,vu,cache','Colonne glissée');
  assert.equal(await page.locator('#essaiTable th[aria-sort]').getAttribute('data-column'),'nom','Glisser ne trie pas');
  assert((await ev(()=>journal.filter(j=>j[0]==='forme').length))>=6,'Chaque changement est rendu à l’écran appelant');
  await page.click('#essaiTable th[data-column=note] .tw-sort');
  assert.equal(await page.getAttribute('#essaiTable th[data-column=note]','aria-sort'),'ascending','Le clic simple trie encore');
  await page.locator('#essaiColumns li[data-column=note] input').uncheck();
  assert.equal(await page.locator('#essaiTable th[aria-sort]').getAttribute('data-column'),'nom','Masquer la colonne triée revient au tri de départ');

  // Le curseur reste sur la case cochée. Un déplacement sans effet le dit et ne s’enregistre pas.
  await ev(()=>monter());await page.locator('#essaiColumns li[data-column=cache] input').check();
  assert.deepEqual(await ev(()=>[document.activeElement.type,document.activeElement.closest('li')?.dataset.column]),['checkbox','cache']);
  const formes=()=>ev(()=>journal.filter(j=>j[0]==='forme').length),notees=await formes();
  assert.equal(await ev(()=>t.moveColumn('site','nom',false)),false);assert.equal(await formes(),notees);
  // Un geste interrompu par le système rend sa largeur à la colonne.
  const large=await largeur();
  await ev(()=>{const g=document.querySelector('#essaiTable th[data-column=vu] .tw-grip');g.setPointerCapture=()=>{};
   for(const [type,x] of [['pointerdown',100],['pointermove',160],['pointercancel',160]])g.dispatchEvent(new PointerEvent(type,{bubbles:true,button:0,clientX:x,pointerId:1}))});
  assert.equal(await largeur(),large);assert.equal(await formes(),notees);
  // Une colonne de départage inconnue s’ignore. À égalité, une valeur absente reste la dernière.
  await ev(()=>monter({tie:'absente'}));assert.deepEqual(await noms(),['PC-0','PC-1','PC-2','PC-3','PC-4']);
  await ev(()=>{monter({tie:'taille'});t.sort('site',1)});
  assert.deepEqual(await ev(()=>{const v=t.view.filter(r=>r.site==='AA').map(r=>r.taille),n=v.indexOf(null);return [n>0,v.slice(n).every(x=>x===null)]}),[true,true]);
  // Le sens de départ ne vaut que pour sa colonne.
  assert.deepEqual(await ev(()=>[{hidden:['site']},{}].map(l=>monter({sort:{key:'site',order:-1},layout:{...l,sort:{key:'inconnue',order:1}}}).layout.sort)),[{key:'nom',order:1},{key:'site',order:-1}]);

  // Une colonne de passage trie le temps d’être là. Partie, elle rend le tri d’avant, et lui seul s’enregistre.
  await ev(()=>{window.visite=true;monter({columns:[{key:'nom',title:'Poste',pinned:true,value:r=>r.nom},{key:'site',title:'Site',value:r=>r.site},{key:'note',title:'Note',value:r=>r.note},{key:'motif',title:'Motif',only:()=>visite,value:r=>r.taille}]});
   t.sort('site',-1);t.sort('motif',1);t.showColumn('note',false);t.sort('motif',-1)});
  assert.equal(await page.getAttribute('#essaiTable th[data-column=motif]','aria-sort'),'descending');
  assert.deepEqual(await ev(()=>journal.filter(j=>j[0]==='forme').at(-1)[1].sort),{key:'site',order:-1});
  await ev(()=>{visite=false;t.setView(lignes)});
  assert.equal(await page.getAttribute('#essaiTable th[data-column=site]','aria-sort'),'descending');
  assert.deepEqual(await ev(()=>[t.layout.sort,[...new Set(t.view.map(r=>r.site))]]),[{key:'site',order:-1},['Évreux','BB','AA','']]);

  // L’écran peut couper le choix des colonnes : ni souris, ni clavier, ni groupe. Le tri reste, et tout revient ensuite.
  await ev(()=>{window.reglable=false;monter({tunable:()=>reglable,layout:{group:'site'}})});
  const fige=await titres();assert.equal(await page.locator('#essaiTable .tw-group').count(),0);assert.equal(await page.locator('#essaiTable .tw-grip').count(),0);
  const titre=page.locator('#essaiTable th[data-column=taille] .tw-sort');assert.equal(await titre.getAttribute('aria-keyshortcuts'),null);assert.doesNotMatch(await titre.getAttribute('title'),/Glissez/);
  await titre.focus();for(const k of ['Alt+ArrowRight','Alt+Shift+ArrowRight'])await page.keyboard.press(k);
  const depuis=await cadre('taille'),jusque=await cadre('note');await tirer(depuis.x+20,jusque.x+jusque.width-20,depuis.y+10);
  assert.deepEqual(await ev(()=>[t.layout.widths,journal.filter(j=>j[0]==='forme').length]),[{},0]);assert.equal(await titres(),fige);
  await titre.click();assert.equal(await page.getAttribute('#essaiTable th[data-column=taille]','aria-sort'),'ascending');
  await ev(()=>{reglable=true;t.update()});assert(await page.locator('#essaiTable .tw-group').count()>0);assert(await page.locator('#essaiTable .tw-grip').count()>4);

  // Copie et export : colonnes visibles, une ligne par fiche.
  await ev(()=>monter());
  assert.deepEqual(await ev(()=>t.matrix([lignes[3],lignes[0]])),{columns:['Poste','Site','Taille','Contact','Note'],rows:[['PC-3','Évreux','9','2026-04-22','une ligne en deux'],['PC-0','AA','','','note 0']]});
  assert.equal(await ev(()=>t.text([lignes[0]])),'Poste\tSite\tTaille\tContact\tNote\r\nPC-0\tAA\t\t\tnote 0');

  // Groupes.
  await ev(()=>t.groupBy('site'));
  assert.match(await page.locator('#essaiTable .tw-group').first().textContent(),/AA · 2.500/);
  const caseAA=page.locator('#essaiTable .tw-group input').first();
  await caseAA.check();assert.equal(await ev(()=>coches.size),2500);
  await ev(()=>{coches.delete(lignes[0]);t.refresh()});
  assert.equal(await caseAA.evaluate(n=>n.indeterminate),true);
  await page.locator('#essaiTable .tw-group button').first().click();
  assert.equal(await page.locator('#essaiTable .tw-group button').first().getAttribute('aria-expanded'),'false');
  await page.locator('#essaiTable .tw-group button').nth(1).click();await page.locator('#essaiTable .tw-group button').nth(2).click();
  assert.match(await page.locator('#essaiTable .tw-group').nth(3).textContent(),/Non renseigné · 2.500/,'Sans valeur en dernier');
  await ev(()=>t.focus());await page.keyboard.press('ArrowRight');
  assert.equal(await page.locator('#essaiTable .tw-group button').first().getAttribute('aria-expanded'),'true','Flèche droite ouvre le groupe');
  // La position se calcule sur la hauteur d’une fiche, pas sur celle d’un titre de groupe.
  await page.addStyleTag({content:'.tw .tw-group td{height:44px}'});
  await ev(()=>{monter();t.groupBy('site')});await frame();await ev(()=>{t.holder.scrollTop=30000});await frame();
  assert.deepEqual(await ev(()=>{const all=[...document.querySelectorAll('#essaiTable tbody tr')],line=all.find(x=>!x.classList.contains('tw-group')&&!x.classList.contains('tw-space'));
   return [all[0].classList.contains('tw-space'),Math.abs(all[0].getBoundingClientRect().height-(Number(line.getAttribute('aria-rowindex'))-2)*line.getBoundingClientRect().height)<2]}),[true,true]);
  // Un nombre illisible n’a pas de groupe à lui.
  await ev(()=>{monter({groups:[{key:'site',title:'Site',value:r=>r.site||NaN}]});t.groupBy('site')});
  for(let i=0;i<3;i++)await page.locator('#essaiTable .tw-group button').nth(i).click();
  assert.match(await page.locator('#essaiTable .tw-group').nth(3).textContent(),/Non renseigné · 2.500/);

  // Pages.
  await ev(()=>monter());await page.selectOption('#essaiSize','25');
  assert.equal(await dessin(),25);assert.equal(await page.isVisible('#essaiNext'),true);
  await page.click('#essaiNext');assert.equal(await page.locator(rows).first().locator('td').nth(1).textContent(),'PC-25');
  await page.fill('#essaiPage','400');await page.press('#essaiPage','Enter');assert.equal(await page.locator(rows).first().locator('td').nth(1).textContent(),'PC-9975');
  assert(await page.isDisabled('#essaiNext'));
  await page.check('#essaiPageToggle');assert.equal(await ev(()=>coches.size),25,'La case d’en-tête suit la page');
  await ev(()=>t.focus(lignes[9975]));await page.keyboard.press('ArrowUp');
  assert.equal(await actif(),'PC-9974');assert.equal(await page.inputValue('#essaiPage'),'399','Les flèches changent de page');
  await page.selectOption('#essaiSize','0');assert.equal(await page.isHidden('#essaiNext'),true);

  // Filtre, relevé vide, relevé changé.
  await ev(()=>t.setView(lignes.slice(10,13)));assert.equal(await dessin(),3);
  assert.equal(await page.locator('#essaiTable .tw-space').count(),0,'Pas de ligne de remplissage pour une liste courte');
  await ev(()=>t.setView([]));assert.equal(await page.textContent('#essai .tw-empty, .tw-empty'),'Rien ici.');assert(await page.isHidden('#essaiTable'));
  assert.equal(await ev(()=>t.focus()),false,'Sans ligne, rien ne prend le curseur');
  await ev(()=>{t.setView(lignes);t.focus(lignes[42]);t.setView(lignes.slice(40,50),{keep:true})});
  assert.equal(await ev(()=>t.active.nom),'PC-42','La ligne active suit sa fiche');
  await ev(()=>{lignes[42].nom='ZZ';t.update();t.sort('nom',-1)});assert.equal(await ev(()=>t.view[0].nom),'ZZ');
  assert.deepEqual(faults,[]);
  console.log('Tableau commun vérifié · 10 000 lignes en '+Math.round(cout)+' ms, dessin '+lent.toFixed(1)+' ms, tri, clavier, cases, colonnes, groupes, pages et copie.')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
