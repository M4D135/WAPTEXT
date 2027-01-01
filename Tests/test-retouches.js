'use strict';
// Retouches de la carte, des lieux et de Supervision, geste par geste. Les vues de la carte viennent de Rust
// (Tests/vues.json) : les calculs y sont éprouvés dans studio/terrain/tests.rs et studio/locations.rs.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require('playwright');
const {park,desk,widget}=require('./jours-fictifs.js');
const vues=JSON.parse(fs.readFileSync(path.join(__dirname,'vues.json'),'utf8')),flat=s=>s.replace(/\s+/g,' ').trim();
const cut=(t,keys)=>t.page.evaluate(keys=>{dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:keys}}))},keys);
const card=(t,id)=>t.page.locator('#Supervision [data-wid="'+id+'"]');
const active=t=>t.page.evaluate(()=>document.activeElement.closest('[data-map-pin]')?.dataset.key||'');
const small=async t=>{await t.page.setViewportSize({width:900,height:600});await t.page.evaluate(()=>{document.documentElement.dataset.theme='dark'})};
const large=async t=>{await t.page.setViewportSize({width:1366,height:768});await t.page.evaluate(()=>{document.documentElement.dataset.theme='light'})};
const boards=()=>[{id:'b1',title:'Atelier principal',slides:[],widgets:[{...widget('a','os'),title:'Zèbres'},{...widget('b','total'),title:'Abeilles',threshold:1},{...widget('c','reach'),title:'Connexion'}]},
 {id:'b2',title:'Direction',slides:[],widgets:[widget('d','total')]}];

const suites={
 // 142 a, b, d, e, f, g, h, j.
 async carte(browser){
  const t=await desk(browser,{hosts:park()}),{page}=t,map=page.locator('#Terrain'),studio=(name,more={})=>t.answer('Studio',{...vues[name],revision:1,...more});
  const asked=async()=>(await t.calls('Studio')).at(-1).form;
  await large(t);await page.evaluate(()=>show('Terrain'));await studio('Terrain-open');await t.settle();
  // Priorité : rang, formule au survol, tri au clic. Le CSV part avec son périmètre.
  const head=map.locator('.geo-list th').filter({hasText:'Priorité'});
  assert.match(await head.locator('.tw-sort').getAttribute('title'),/le plus de postes avec signal d’abord/);
  const first=()=>map.locator('.geo-list tbody tr td').nth(1).innerText();
  assert.equal(await first(),'1');await head.locator('.tw-sort').click();await head.locator('.tw-sort').click();assert.notEqual(await first(),'1');
  assert.match(await map.locator('.geo-list').innerText(),/Périmètre : Tous les sites/);
  await map.locator('.geo-list input[type=search]').count();await map.locator('.geo-list .tw-export').click();
  const file=(await t.calls('ExportTable')).at(-1);assert.equal(file.perimeter,'Tous les sites');assert(!file.columns.includes('Lot')&&file.columns.includes('Priorité'));await t.answer('ExportTable',{message:'Fichier.'});await t.settle();
  // Postes déjà cochés : liste, panneau et repère.
  assert(await map.locator('.geo-list .geo-picked').count()>0);assert(await map.locator('.geo-badge').count()>0);
  await t.shot('carte-liste');
  // Un service ouvre ses postes.
  const service=map.locator('.geo-service').first(),key=await service.getAttribute('data-key');await service.click();assert.deepEqual({op:(await asked()).op,key:(await asked()).key},{op:'focusService',key});
  await studio('Terrain-focusService');await t.settle();assert.equal(await page.evaluate(()=>document.body.dataset.page),'Postes');
  assert.equal(await page.evaluate(()=>document.getElementById('machineCount').dataset.count),String(vues['Terrain-focusService'].focus.length));
  // Flèches entre repères, Entrée ouvre, le clavier reste sur le repère.
  await page.evaluate(()=>show('Terrain'));await studio('Terrain-open');await t.settle();await map.locator('[data-map-tool=map]').click();
  assert.match(await map.locator('.geo-legend').innerText(),/×4 : 4 lieux regroupés/);
  assert(await map.locator('g[data-map-pin]').evaluateAll(l=>l.every(n=>n.querySelector('title').textContent===n.getAttribute('aria-label')&&n.getAttribute('aria-label').length>4)));
  await map.locator('svg.ws-map[role=group]').focus();await page.keyboard.press('ArrowRight');const start=await active(t);assert(start);
  const calls=(await t.calls('Studio')).length,seen=new Set([start]);
  for(const k of ['ArrowLeft','ArrowLeft','ArrowUp','ArrowRight','ArrowRight','ArrowDown','ArrowDown'])
   {await page.keyboard.press(k);const at=await active(t);assert(at,'Le clavier reste sur un repère');seen.add(at)}
  assert(seen.size>=4);assert.equal((await t.calls('Studio')).length,calls,'Aucune demande en passant d’un repère à l’autre');
  const x=()=>page.evaluate(()=>document.activeElement.querySelector('path').getBoundingClientRect().x),from=await x(),was=await active(t);
  await page.keyboard.press('ArrowRight');if(await active(t)!==was)assert(await x()>from);
  const pin=map.locator('g.geo-site[data-key=VA]');if(await pin.count()){await pin.focus();await page.keyboard.press('Enter');assert.deepEqual([(await asked()).op,(await asked()).key],['site','VA']);await studio('Terrain-site');await t.settle();assert.equal(await active(t),'VA')}
  await t.shot('carte-repères');
  // Vue précédente, seulement après un zoom.
  assert.equal(await map.locator('[data-op=back]').count(),0);
  await map.locator('button[data-op=zoom]').click();await studio('Terrain-zoom');await t.settle();
  await map.locator('[data-op=back]').click();assert.equal((await asked()).op,'back');await studio('Terrain-back');await t.settle();assert.equal(await map.locator('[data-op=back]').count(),0);
  await small(t);assert.equal(await map.evaluate(n=>n.scrollWidth<=n.clientWidth+1),true,'Rien ne déborde à 900 × 600');await t.shot('carte-petite');
  await cut(t,['siteTouches']);for(const css of ['.geo-service','.geo-badge'])assert.equal(await map.locator(css).first().isVisible(),false,css);
  await map.locator('svg.ws-map[role=group]').focus();await page.keyboard.press('ArrowRight');assert.equal(await active(t),'');await t.end()
 },
 // 142 c. Chargement, échec daté, réessai voulu, heure de lecture, demande refusée.
 async fond(browser){
  const t=await desk(browser,{hosts:park()}),{page}=t,map=page.locator('#Terrain'),said=map.locator('.geo-feedback'),studio=(more={})=>t.answer('Studio',{...vues['Terrain-open'],revision:1,...more});
  await page.evaluate(()=>show('Terrain'));await studio();await t.settle();await map.locator('[data-map-tool=map]').click();
  await map.locator('[data-map-tool=photo]').click();await page.locator('#approve').click();
  await page.waitForFunction(()=>natif.waiting.some(q=>q.action==='Studio'));assert.match(await said.innerText(),/Chargement du fond IGN…/);
  await studio({background:null});await t.settle();
  assert.match(await said.innerText(),/Fond IGN indisponible à \d\d:\d\d\. La carte hors ligne reste utilisable/);
  const count=(await t.calls('Studio')).length;await page.waitForTimeout(300);assert.equal((await t.calls('Studio')).length,count,'Aucun essai automatique');
  await said.getByRole('button',{name:'Réessayer'}).click();assert.equal(await page.locator('#confirmDialog').evaluate(n=>n.open),false);
  assert.equal((await t.calls('Studio')).at(-1).form.background,'photo');
  const jpeg=await page.evaluate(()=>{const c=document.createElement('canvas');c.width=16;c.height=10;return c.toDataURL('image/jpeg').split(',')[1]});
  const background={kind:'photo',jpeg,x:0,y:0,width:640,height:400,at:Math.floor(Date.now()/1000)-60};
  await studio({background});await t.settle();assert.match(flat(await said.innerText()),/^Fond IGN · Lu à \d\d:\d\d/);assert.equal(await said.locator('button').count(),0);
  // Un refus au milieu d’un cadrage ne laisse pas « Chargement ».
  await map.locator('button[data-op=zoom]').click();await page.waitForFunction(()=>natif.waiting.some(q=>q.action==='Studio'));assert.match(await said.innerText(),/Chargement/);
  await page.evaluate(()=>natif.reply(natif.waiting.splice(natif.waiting.findIndex(q=>q.action==='Studio'),1)[0],null,{ok:false,error:'Refus fictif.'}));await t.settle();
  assert.match(await said.innerText(),/non rechargé/);assert(await said.getByRole('button',{name:'Réessayer'}).isVisible());
  await map.locator('[data-map-tool=local]').click();assert.equal(await said.innerText(),'');await t.end()
 },
 // 142 i. La liste des lieux proches ne porte aucune commande.
 async proches(browser){
  const t=await desk(browser,{hosts:park()}),{page}=t,box=page.locator('#Lieux .near-places');
  await large(t);await page.evaluate(()=>show('Lieux'));
  const sheet={id:'lieux-proches',label:'Lieux à moins de 200 mètres',columns:[['a','Lieu'],['ca','Code site'],['b','Lieu voisin'],['cb','Code voisin'],['m','Distance (m)']],rows:[{k:'0-1',c:['Arche · Village','AM','Arche bis · Village','AB',{n:85,t:'85'}]}],scope:'',note:''};
  const html=vues['Lieux-open'].html.replace(/<section class="card near-places">[\s\S]*?<\/section>/,'<section class="card near-places"><h3>Lieux à moins de 200 mètres · 1</h3><small>Cette liste ne change rien.</small><pre class="wx-sheet">'+JSON.stringify(sheet)+'</pre></section>');
  assert(html.includes('85'),'La vue de Rust porte la section');await t.answer('Studio',{...vues['Lieux-open'],html,revision:1});await t.settle();
  assert.match(flat(await box.innerText()),/Arche · Village AM Arche bis · Village AB 85/);assert.equal(await box.locator('[data-op]').count(),0);
  // L’export de la liste filtrée dit ce qu’elle couvre.
  const list=page.locator('#Lieux .tw').filter({has:page.locator('table[data-places]')});await list.locator('input[type=search]').fill('Arche');await list.locator('.tw-export').click();
  assert.match((await t.calls('ExportTable')).at(-1).perimeter,/^Sites et lieux · \d+ sur 26 lignes$/);await t.answer('ExportTable',{message:'Fichier.'});await t.settle();
  await box.scrollIntoViewIfNeeded();await t.shot('lieux-proches');await cut(t,['nearPlaces']);assert.equal(await box.isVisible(),false);await t.end()
 },
 // 143 a, b, d, f, g, h et la note.
 async tableau(browser){
  const t=await desk(browser,{hosts:park()}),{page}=t,dialog=page.locator('dialog.sv-modal');await large(t);await t.setDoc(boards());await t.load(park(),'31/12/2026 20:05:00');await t.settle();
  // Fenêtre Connexion : filtre, clavier retenu, retour sur le bouton même redessiné.
  const expand=card(t,'c').getByRole('button',{name:/^Agrandir/});await expand.focus();await page.keyboard.press('Enter');await dialog.waitFor();
  assert(await dialog.locator('input[type=search]').isVisible());
  for(let i=0;i<14;i++){await page.keyboard.press(i<9?'Tab':'Shift+Tab');assert(await page.evaluate(()=>!!document.activeElement.closest('dialog.sv-modal')),'Le clavier sort de la fenêtre au pas '+i)}
  await page.keyboard.press('Escape');await dialog.waitFor({state:'detached'});await page.waitForFunction(()=>/^Agrandir · Connexion/.test(document.activeElement.getAttribute('aria-label')||''));
  // Pastilles et raccourcis.
  const pills=page.locator('.sv-pills button');assert.equal(await pills.count(),2);assert.equal(await pills.nth(1).getAttribute('title'),'Direction · Ctrl + 2');assert.equal(await pills.nth(0).getAttribute('aria-pressed'),'true');
  await page.keyboard.press('Control+2');await t.settle();assert.equal(await page.evaluate(()=>document.querySelector('#sv-board').value),'b2');assert.equal(await pills.nth(1).getAttribute('aria-pressed'),'true');
  await page.keyboard.press('Control+1');await t.settle();await page.locator('#sv-edit').focus();await page.keyboard.press('Alt+a');assert.equal(await page.evaluate(()=>document.activeElement.dataset.wid),'b');
  // Recherche et tri pendant la modification. La composition enregistrée ne bouge pas.
  await page.locator('#sv-edit').click();const saves=await page.evaluate(()=>natif.saves.length),order=()=>page.locator('#Supervision [data-wid]:visible').evaluateAll(l=>l.map(n=>n.dataset.wid).join(''));
  const natural=await order();await page.selectOption('#sv-order','title');assert.notEqual(await order(),natural);
  assert.equal(await card(t,'b').locator('[data-move]:enabled').count(),0);assert.match(await card(t,'b').locator('[data-move]').first().getAttribute('data-why'),/Effacez la recherche/);
  await page.fill('#sv-find','zebre');assert.equal(await order(),'a');assert.match(await page.locator('.sv-sift [role=status]').innerText(),/1 sur 3\. La composition ne change pas/);
  assert.equal(await page.evaluate(()=>natif.saves.length),saves);await t.shot('supervision-tri');await page.fill('#sv-find','');await page.selectOption('#sv-order','board');assert.equal(await order(),natural);
  // Ce qui manque se dit avant le clic.
  await card(t,'a').getByRole('button',{name:'Modifier',exact:true}).click();const lack=dialog.locator('.sv-lack');await dialog.getByLabel('Représentation').selectOption('bar');assert.match(await lack.innerText(),/8 catégories visibles au plus.*Aucun seuil/);
  await dialog.getByLabel('Titre du widget').fill('');await dialog.getByLabel('Catégories visibles').fill('40');assert.match(await lack.innerText(),/corriger : le titre, le nombre de catégories, de 1 à 20/);
  assert.equal(await dialog.getByLabel('Titre du widget').getAttribute('aria-invalid'),'true');await dialog.getByLabel('Catégories visibles').fill('6');await t.shot('supervision-formulaire');await dialog.getByRole('button',{name:'Annuler'}).click();
  // Note : écrite, gardée quand le widget change, lue en consultation, absente des exports, retirée en un clic.
  await card(t,'a').getByRole('button',{name:/^Ajouter une note/}).click();await dialog.getByLabel('Note',{exact:true}).fill('Chiffre relu le lundi.');await dialog.locator('button[type=submit]').click();await dialog.waitFor({state:'detached'});await t.settle();
  let doc=await page.evaluate(()=>natif.saves.at(-1));assert.equal(doc.version,2);assert.equal(doc.boards[0].widgets[0].note,'Chiffre relu le lundi.');
  await card(t,'a').getByRole('button',{name:'Modifier',exact:true}).click();await dialog.getByLabel('Titre du widget').fill('Systèmes');await dialog.locator('button[type=submit]').click();await dialog.waitFor({state:'detached'});await t.settle();
  assert.equal(await page.evaluate(()=>natif.saves.at(-1).boards[0].widgets[0].note),'Chiffre relu le lundi.');
  await page.locator('#sv-edit').click();const note=card(t,'a').locator('.sv-note');assert.equal(await note.innerText(),'Chiffre relu le lundi.');assert.equal(await note.evaluate(n=>getComputedStyle(n).fontStyle),'italic');assert.equal(await card(t,'b').locator('.sv-note').count(),0);
  await t.shot('supervision-note');await small(t);assert.equal(await page.locator('#Supervision').evaluate(n=>n.scrollWidth<=n.clientWidth+1),true);await t.shot('supervision-petite');await large(t);
  await page.locator('#sv-present').click();await page.locator('#wxPresentation').waitFor();await page.locator('#wxPresentation').getByRole('button',{name:'Exporter',exact:true}).click();
  await page.waitForFunction(()=>natif.waiting.some(q=>q.action==='ExportPresentation'));assert(!JSON.stringify((await t.calls('ExportPresentation')).at(-1)).includes('relu le lundi'));
  await page.evaluate(()=>natif.reply(natif.waiting.splice(natif.waiting.findIndex(q=>q.action==='ExportPresentation'),1)[0],null,{ok:false,error:'Refus fictif.'}));await t.settle();
  await page.keyboard.press('Escape');const quit=page.getByRole('button',{name:'Quitter sans enregistrer'});if(await quit.isVisible())await quit.click();await page.locator('#wxPresentation').waitFor({state:'detached'});
  await page.locator('#sv-edit').click();await card(t,'a').getByRole('button',{name:'Retirer la note'}).click();await t.settle();doc=await page.evaluate(()=>natif.saves.at(-1));assert(!('note' in doc.boards[0].widgets[0]));assert(!('version' in doc));
  await cut(t,['widgetNotes','boardKeys','widgetFind']);for(const css of ['.sv-noted','.sv-pills button','.sv-sift'])assert.equal(await page.locator(css).count(),0,css);
  await page.locator('#sv-edit').focus();await page.keyboard.press('Control+2');await t.settle();assert.equal(await page.evaluate(()=>document.querySelector('#sv-board').value),'b1');await t.end()
 },
 // 143 j. Quarante widgets : les cartes hors écran attendent, puis se dessinent en approchant.
 async quarante(browser){
  const t=await desk(browser,{hosts:park()}),{page}=t;await large(t);
  await t.setDoc([{id:'b1',title:'Grand',slides:[],widgets:Array.from({length:40},(_,i)=>widget('w'+i,i%2?'os':'total'))}]);await t.load(park(),'31/12/2026 20:05:00');await t.settle();
  const wait=()=>page.locator('#Supervision .sv-later').count(),before=await wait();assert(before>10,'Des cartes attendent hors de l’écran, '+before);
  await card(t,'w39').scrollIntoViewIfNeeded();await page.waitForFunction(()=>!document.querySelector('[data-wid=w39] .sv-later'));
  assert(await card(t,'w39').locator('.sv-live').count()>0);await page.evaluate(()=>dispatchEvent(new Event('wxJours')));await t.settle();
  assert.equal(await card(t,'w39').locator('.sv-later').count(),0,'Une carte déjà vue reste dessinée');await t.end()
 },
 // 143 c, e, i, j.
 async projection(browser){
  const t=await desk(browser,{hosts:park()}),{page}=t,deck=page.locator('#wxPresentation');await large(t);const list=boards();
  const place=id=>({id,x:0,y:0,w:100,h:100});list[0].slides=[{title:'Ouverture',items:[place('a')]},{title:'Connexions du matin',items:[place('c')]}];
  await t.setDoc(list);await t.load(park(),'31/12/2026 20:05:00');await t.settle();await page.locator('#sv-present').click();await deck.waitFor();
  const minis=deck.locator('.pr-slides .pr-mini');await minis.nth(1).hover();await deck.locator('.pr-peek').waitFor();
  assert.match(await deck.locator('.pr-peek').innerText(),/Connexions du matin[\s\S]*2 \/ 2/);assert.equal(await minis.nth(0).getAttribute('aria-current'),'page');assert.equal(await deck.getByLabel('Titre de la diapo').inputValue(),'Ouverture');
  await t.shot('presentation-aperçu');await deck.getByLabel('Titre de la diapo').hover();await deck.locator('.pr-peek').waitFor({state:'detached'});
  await deck.getByRole('button',{name:'Présenter',exact:true}).click();await deck.locator('.pr-read').waitFor();
  assert.equal(await deck.locator('.pr-after').innerText(),'Ensuite : Connexions du matin');assert(await deck.getByRole('button',{name:'Revenir à la préparation'}).isVisible());
  assert.match(await deck.locator('.pr-clock').innerText(),/^0:0\d$/);assert(await deck.locator('.pr-drive button:visible').evaluateAll(l=>l.every(n=>n.offsetHeight>=44&&n.offsetWidth>=44)));
  const foot=deck.locator('.pr-origin');await foot.click();assert.equal(await foot.getAttribute('aria-expanded'),'true');assert(await deck.locator('.pr-details').isVisible());await t.shot('projection');
  await page.keyboard.press('Escape');assert.equal(await deck.locator('.pr-details').isVisible(),false);assert(await deck.locator('.pr-read').isVisible(),'Échap ferme d’abord le détail');
  await page.keyboard.press('ArrowRight');assert.equal(await deck.locator('.pr-after').innerText(),'Dernière diapo');
  await small(t);assert(await deck.getByRole('button',{name:'Revenir à la préparation'}).isVisible());assert.equal(await deck.evaluate(n=>n.scrollWidth<=n.clientWidth+1),true);await t.shot('projection-petite');
  await page.keyboard.press('Escape');assert.equal(await deck.locator('.pr-read').isVisible(),false);await t.end()
 }
};
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME,headless:true}),only=process.argv.slice(2);let bad=0;
 for(const [name,run] of Object.entries(suites)){
  if(only.length&&!only.includes(name))continue;
  try{await run(browser)}catch(e){bad++;console.error('ÉCHEC '+name+' · '+String(e.stack||e).split('\n').slice(0,7).join('\n'));for(const c of browser.contexts())await c.close()}
 }
 await browser.close();if(bad)process.exit(1);
 console.log('Retouches de la carte, des lieux, de Supervision et de la projection OK.')
})();
