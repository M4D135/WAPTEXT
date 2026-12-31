'use strict';
// Le vrai tableau de Postes sur un parc fictif : défilement, sélection, colonnes, groupes, clavier,
// copie, export et impression. Aucun accès réseau, aucun fichier écrit.
const {chromium}=require('playwright');
const assert=require('node:assert/strict');
const {start}=require('./natif-lectures.js'),{parc}=require('./parc-postes.js');
const hosts=parc(2844),one=s=>s.replace(/\s+/g,' ').trim();
const scenarios={
 // Tout le parc dans une seule liste, quelques lignes dessinées, la position toujours annoncée.
 async defilement(browser){
  const t=await start(browser,{hosts,page:'Postes',viewport:{width:1366,height:768}}),{page}=t;
  const rows=page.locator('#machineTable tbody tr.cx-host'),place=()=>t.text('#machinePosition');
  assert((await page.locator('#machineTable').boundingBox()).y<355);
  assert(await rows.count()<60);assert.equal(await page.getAttribute('#machineTable','aria-rowcount'),'2845');
  assert.match(await place(),/^1 à \d+ sur 2 844$/);
  await page.evaluate(()=>{const h=$('machineHolder');h.scrollTop=119*document.querySelector('#machineTable tbody tr.cx-host').getBoundingClientRect().height});
  await page.waitForFunction(()=>/^12\d à/.test($('machinePosition').textContent));
  assert.match(await place(),/^12\d à 1[23]\d sur 2 844$/);assert(await rows.count()<60);
  // L’en-tête reste en haut du tableau, ses boutons aussi.
  const head=await page.locator('#machineTable thead th').nth(2).boundingBox(),holder=await page.locator('#machineHolder').boundingBox();
  assert(Math.abs(head.y-holder.y)<3,'En-tête visible en défilant');
  await page.evaluate(()=>{$('machineHolder').scrollTop=1e7});
  await page.waitForFunction(()=>/ à 2.844 sur 2.844$/.test($('machinePosition').textContent));
  // Le tableau occupe la fenêtre : la page elle-même n’a rien à faire défiler.
  assert(await page.evaluate(()=>$('main').scrollHeight<=$('main').clientHeight+1),'Une seule barre de défilement');
  // Cocher, filtrer, puis lire la barre : elle distingue ce qui répond, ce qui ne répond pas et ce qu’on ignore.
  await page.fill('#machineQuery','site:AF|AJ connexion:"hors ligne"|[absent]|joignable');
  await t.click('#machineAll');
  const states=await page.evaluate(()=>{const l=wxPostes.selected(),n=v=>l.filter(h=>h.reachable===v).length;return [n('OK'),n('DISCONNECTED'),n('')]});
  assert(states.every(n=>n>0),'Le jeu fictif couvre les trois cas : '+states);
  assert.equal(await t.text('#machineSelectedStates'),states[0]+' joignables · '+states[1]+' hors ligne · '+states[2]+' inconnu'+(states[2]>1?'s':''));
  assert.deepEqual(await rows.evaluateAll(l=>[...new Set(l.map(tr=>tr.getAttribute('aria-selected')+tr.querySelector('input').checked))]),['truetrue']);
  await rows.nth(1).locator('input').click();
  assert.deepEqual(await rows.nth(1).evaluate(tr=>[tr.getAttribute('aria-selected'),tr.classList.contains('tw-on')]),['false',false]);
  // Une petite fenêtre et un panneau ouvert : la barre de sélection et l’en-tête restent visibles en bas de page.
  await page.setViewportSize({width:900,height:600});
  assert.equal(new Set(await page.locator('.pc-tools button:visible').evaluateAll(l=>l.map(b=>Math.round(b.getBoundingClientRect().top)))).size,1,'Les gestes du lot tiennent sur une ligne');
  await t.click('#machineLayout');
  await page.evaluate(()=>{$('main').scrollTop=1e6});await page.waitForTimeout(80);
  const top=await page.evaluate(()=>$('main').getBoundingClientRect().top);
  for(const id of ['#machineSelected','#machineTable thead th:nth-child(2)']){const b=await page.locator(id).boundingBox();assert(b.y>=top-1&&b.y+b.height<600,id+' sorti de l’écran')}
  await t.shot('Postes-selection-900');await t.end()
 },

 // Cocher, viser un poste, filtrer ou arriver au bout de la liste ne fait pas passer une barre sur deux rangées :
 // le tableau bougerait sous la souris et le clic suivant viserait une autre ligne.
 async barres(browser){
  const t=await start(browser,{hosts,page:'Postes',viewport:{width:1366,height:768}}),{page}=t,box=i=>page.locator('#machineTable tbody input').nth(i);
  const ranks=q=>page.locator(q).evaluate(n=>{let k=0,low=-1;for(const b of [...n.children].map(c=>c.getBoundingClientRect()).filter(b=>b.height).sort((a,b)=>a.top-b.top)){if(b.top>=low-2)k++;low=Math.max(low,b.bottom)}return k});
  const top=()=>page.evaluate(()=>Math.round($('machineHolder').getBoundingClientRect().top+$('main').scrollTop)),scroll=y=>page.evaluate(y=>{$('machineHolder').scrollTop=y},y);
  const whole=hosts.length,others=hosts.filter(h=>!h.name.startsWith('AA')).length;
  for(const wide of [false,true]){
   if(wide){await page.setViewportSize({width:1366,height:768});await t.click('#wideView')}
   for(const [width,height] of [[900,600],[1024,700],[1152,700],[1280,720],[1366,768],[1536,864],[1680,900],[1920,1080]]){
    await page.setViewportSize({width,height});const at=(wide?'pleine largeur ':'')+width;
    for(const text of ['','-site:AA']){
     await page.fill('#machineQuery',text);await page.waitForFunction(n=>+$('machineCount').textContent.replace(/\s(?=\d)/g,'').match(/\d+/)[0]===n,text?others:whole);
     await scroll(1e7);await page.waitForFunction(()=>/ à (\S+) sur \1$/.test($('machinePosition').textContent.replace(/(\d)\s(?=\d)/g,'$1')));
     assert.equal(await ranks('#machines .pc-line'),1,'Résultats, '+at+' '+text);await scroll(0)
    }
    await page.waitForTimeout(60);const bare=await top();await box(1).click();await page.waitForTimeout(60);assert(await page.locator('#machineTarget').isVisible());const one=await top();
    assert(one-bare>0&&one-bare<=50,'Seule la barre de sélection s’ajoute, '+at+' : '+(one-bare));
    for(const i of [2,3,4,5]){await box(i).click();await page.waitForTimeout(40);assert.equal(await top(),one,at+', case '+i);assert.equal(await ranks('#machines .pc-tools'),1,'Sélection, '+at)}
    await t.click('#machineClear')
   }
  }
  // Par pages aussi, à la largeur la plus courante. Un nom caché reste dit au survol et au lecteur d’écran.
  await t.click('#wideView');await page.setViewportSize({width:1366,height:768});await page.selectOption('#machineSize','50');assert.equal(await ranks('#machines .pc-line'),1);
  await page.selectOption('#machineSize','0');await page.setViewportSize({width:900,height:600});
  for(const name of ['Tout sélectionner','Lots et sélections','Colonnes · 13 sur 23'])assert(await page.getByRole('button',{name,exact:true}).isVisible(),name);
  await t.shot('Postes-barres-900');
  // Noms masqués : le rappel allonge le bandeau, qui garde pourtant sa rangée quand la cible s’y ajoute.
  await t.click('#machineMask');
  for(const [width,height] of [[900,600],[1024,700],[1152,700],[1366,768]]){
   await page.setViewportSize({width,height});await page.waitForTimeout(60);const bare=await top();await box(1).click();await page.waitForTimeout(60);
   assert(await page.getByRole('button',{name:/^Cible · /}).isVisible());assert.equal(await ranks('#machines .pc-source'),1,'Bandeau, '+width);assert(await top()-bare<=50,'Bandeau, '+width);
   if(width===900)await t.shot('Postes-barres-900-masque');await t.click('#machineClear')
  }
  await t.end()
 },

 // Clair ou sombre, la ligne cochée, la ligne courante et le titre d’un groupe se distinguent des autres lignes.
 async reperes(browser){
  for(const theme of ['light','dark']){
   const t=await start(browser,{hosts:hosts.slice(0,60),page:'Postes',theme}),{page}=t,row=n=>page.locator('#machineTable tbody tr.cx-host').nth(n);
   assert.equal(await page.evaluate(()=>document.documentElement.dataset.theme),theme);
   const look=l=>l.evaluate(tr=>[tr.lastElementChild,tr.firstElementChild].map((n,i)=>getComputedStyle(n)[i?'boxShadow':'backgroundColor']));
   await row(2).locator('input').check();await page.focus('#machineHolder');await page.keyboard.press('ArrowDown');
   const [fond,bord]=await look(row(4));assert.notEqual((await look(row(2)))[0],fond,theme+' : ligne cochée');assert.notEqual((await look(row(0)))[1],bord,theme+' : ligne courante');
   await page.focus('#machineQuery');assert.notEqual((await look(row(0)))[1],bord,theme+' : ligne courante, sans le curseur');
   await page.mouse.move(2,2);await page.evaluate(()=>wxPostes.screen.grid.groupBy('site'));assert.notEqual((await look(page.locator('#machineTable .tw-group').first()))[0],fond,theme+' : titre de groupe');
   await t.shot('Postes-reperes-'+theme);await t.end()
  }
 },

 // Colonnes affichées, ordre, largeur, tri et pages reviennent au lancement suivant.
 async presentation(browser){
  const t=await start(browser,{hosts,page:'Postes',viewport:{width:1366,height:900}}),{page}=t;
  const titles=p=>p.locator('#machineTable thead th[data-column]').evaluateAll(l=>l.map(n=>n.dataset.column).join());
  const usual='name,site,status,version,reachable,contact,user,ip,os,audit,ou,model,inventory';
  assert.equal(await titles(page),usual);assert.equal(await t.text('#machineLayout'),'Colonnes · 13 sur 23');
  await t.click('#machineLayout');await page.getByRole('button',{name:'Réseau',exact:true}).click();
  assert.equal(await titles(page),'name,ip,site,reachable,contact,fqdn,adsite');assert.equal(await t.text('#machineLayout'),'Colonnes · 7 sur 23');
  assert.equal(await page.getByRole('button',{name:'Réseau',exact:true}).getAttribute('aria-pressed'),'true');
  await page.locator('#machineColumns li[data-column=adsite] input').uncheck();
  await page.locator('#machineColumns li[data-column=reachable] [data-move="-1"]').click();
  assert.equal(await titles(page),'name,ip,reachable,site,contact,fqdn');
  assert(await page.locator('#machineColumns li[data-column=name] input').isDisabled(),'Le nom reste affiché');
  await page.focus('#machineTable th[data-column=ip] .tw-sort');await page.keyboard.press('Alt+Shift+ArrowRight');
  const width=()=>page.evaluate(()=>Math.round(document.querySelector('#machineTable th[data-column=ip]').getBoundingClientRect().width));
  const wide=await width();
  await page.getByRole('button',{name:'Trier par Dernier contact'}).click();await page.selectOption('#machineSize','100');
  const order=await page.evaluate(()=>wxPostes.visible().slice(0,4).map(h=>h.name));
  await page.waitForFunction(()=>natif.calls.some(q=>q.action==='SaveStyle'&&q.style.tables?.machine?.size===100));
  const style=await page.evaluate(()=>natif.calls.filter(q=>q.action==='SaveStyle').at(-1).style);
  assert.deepEqual([style.tables.machine.sort,style.tables.machine.group,style.tables.machine.widths.ip],[{key:'contact',order:1},'',wide]);
  assert.doesNotMatch(JSON.stringify(style.tables),/exemple|EXEMPLE|10\.\d/,'Aucune donnée du relevé dans les préférences');
  await t.end();
  const again=await start(browser,{hosts,page:'Postes',viewport:{width:1366,height:900},style:{tables:style.tables}}),b=again.page;
  assert.equal(await titles(b),'name,ip,reachable,site,contact,fqdn');
  assert.deepEqual([await b.inputValue('#machineSize'),await b.locator('#machineTable tbody tr.cx-host').count()],['100',100]);
  assert.deepEqual(await b.evaluate(()=>wxPostes.visible().slice(0,4).map(h=>h.name)),order);
  assert.equal(await b.evaluate(()=>Math.round(document.querySelector('#machineTable th[data-column=ip]').getBoundingClientRect().width)),wide);
  await again.click('#machineLayout');await again.click('#machineWidths');assert(await b.locator('#machineWidths').isHidden());
  await b.getByRole('button',{name:'Rétablir les colonnes'}).click();
  assert.equal(await titles(b),usual);assert.equal(await b.inputValue('#machineSize'),'100');
  await again.end();
  // Couper la fonction retire le bouton, le clavier et la souris. Les colonnes choisies restent, le groupe attend.
  const off=await start(browser,{hosts:hosts.slice(0,40),page:'Postes',style:{disabled:['tableLayout','tableExport','print'],tables:{machine:{...style.tables.machine,group:'model'}}}}),c=off.page;
  assert.equal(await titles(c),'name,ip,reachable,site,contact,fqdn');
  for(const id of ['Layout','Export','Print'])assert(await c.locator('#machine'+id).isHidden(),id);
  assert(await c.locator('#machineCopy').isVisible());assert.equal(await c.locator('#machineTable .tw-group,#machineTable .tw-grip').count(),0);
  await c.focus('#machineTable th[data-column=ip] .tw-sort');for(const k of ['Alt+ArrowRight','Alt+Shift+ArrowRight'])await c.keyboard.press(k);
  assert.equal(await titles(c),'name,ip,reachable,site,contact,fqdn');assert.equal((await off.calls('SaveStyle')).length,0);
  const on=keys=>c.evaluate(k=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:k}})),keys);
  await on([]);assert(await c.locator('#machineTable .tw-group').count()>1,'Le groupe revient avec la fonction');
  // La copie se coupe aussi, bouton et Ctrl + C.
  await on(['tableCopy']);assert(await c.locator('#machineCopy').isHidden());
  await c.focus('#machineHolder');for(const k of ['ArrowDown','ArrowDown','Control+c'])await c.keyboard.press(k);
  assert.match(await off.status(),/Fonctionnalités|réglages|désactivé/i);assert.equal((await off.calls('Copy')).length,0);await off.end()
 },

 // Un groupe par site, unité ou modèle, avec son nombre. Replier ne retire rien de la vue.
 async groupes(browser){
  const t=await start(browser,{hosts,page:'Postes',viewport:{width:1366,height:900}}),{page}=t;
  await t.click('#machineLayout');await page.selectOption('#machineGroupBy','site');await t.click('#machineLayout');
  const heads=page.locator('#machineTable tbody tr.tw-group'),in_=s=>hosts.filter(h=>h.businessSite===s).length;
  assert.equal(one(await heads.first().innerText()),'▾ AA · Lieu AA · '+in_('AA'));
  assert.equal(await page.getAttribute('#machineCount','data-count'),'2844');
  await heads.first().locator('button').click();
  assert.equal(one(await heads.first().innerText()),'▸ AA · Lieu AA · '+in_('AA'));assert.equal(one(await heads.nth(1).innerText()),'▾ AB · Lieu AB · '+in_('AB'));
  assert.equal(await page.getAttribute('#machineCount','data-count'),'2844','Replier ne filtre pas');
  await heads.first().locator('input').check();
  assert.deepEqual(await page.evaluate(()=>[...new Set(wxPostes.selected().map(h=>h.businessSite))]),['AA']);
  assert.equal(await page.getAttribute('#machineSelected','data-count'),String(in_('AA')));
  await t.click('#machineLayout');
  for(const [key,sample] of [['model','Bureau 400 G9'],['ou','OU=Postes,OU=AA,OU=Sites,DC=exemple,DC=invalid']]){
   await page.selectOption('#machineGroupBy',key);
   assert(one(await heads.first().innerText()).startsWith('▾ '+sample+' · '),key+' '+await heads.first().innerText())
  }
  assert.equal(await page.getAttribute('#machineSelected','data-count'),String(in_('AA')),'Grouper ne touche pas aux cases');
  await t.shot('Postes-groupes');await t.end()
 },

 // Tout le tableau se parcourt sans souris.
 async clavier(browser){
  const t=await start(browser,{hosts,page:'Postes',viewport:{width:1366,height:900}}),{page}=t;
  const active=()=>page.evaluate(()=>document.activeElement.closest('tr')?.querySelector('button')?.textContent||document.activeElement.id);
  await page.focus('#machineQuery');await page.keyboard.press('ArrowDown');assert.equal(await active(),'AAP000001','La recherche mène à la liste');
  await page.keyboard.press('ArrowDown');await page.keyboard.press('Space');await page.keyboard.press('Shift+ArrowDown');
  assert.deepEqual(await page.evaluate(()=>wxPostes.selected().map(h=>h.name)),['AAP000041','AAP000081']);
  await page.keyboard.press('End');assert.equal(await active(),'BNP002840');
  // Fenêtre agrandie, puis un cran de molette : le bas de la liste reste en place, avec le curseur.
  const height=()=>page.evaluate(()=>$('machineHolder').clientHeight),low=await height();
  await page.setViewportSize({width:1366,height:1000});await page.waitForFunction(low=>$('machineHolder').clientHeight>low,low);
  await page.waitForFunction(()=>/ à 2 844 sur 2 844$/.test($('machinePosition').textContent.replace(/\s/g,' ')));assert.equal(await active(),'BNP002840');
  await page.hover('#machineHolder');await page.mouse.wheel(0,-120);
  await page.waitForFunction(()=>/^2 8\d\d à 2 84[0-3] /.test($('machinePosition').textContent.replace(/\s/g,' ')));assert.equal(await active(),'BNP002840');
  await page.setViewportSize({width:1366,height:900});
  await page.keyboard.press('Home');await page.keyboard.press('Enter');
  assert.equal(await t.on(),'Accueil');assert.equal(await page.inputValue('#target'),'aap000001.exemple.invalid');
  // Une seule ouverture par appui, même avec le menu contextuel branché sur la ligne.
  await page.evaluate(()=>show('Postes'));await page.keyboard.press('Escape');
  await page.focus('#machineHolder');await page.keyboard.press('ArrowDown');await page.keyboard.press('Shift+F10');
  assert(await page.locator('#wxMenu').isVisible(),'Maj + F10 ouvre le menu de la ligne');await page.keyboard.press('Escape');
  await t.end()
 },

 // Copie, export et impression : mêmes lignes et mêmes colonnes que l’écran, cases cochées d’abord.
 async sorties(browser){
  const t=await start(browser,{hosts,page:'Postes',viewport:{width:1366,height:900}}),{page}=t;
  await t.click('#machineLayout');await page.getByRole('button',{name:'Essentiel',exact:true}).click();await t.click('#machineLayout');
  await page.fill('#machineQuery','site:AC');
  const seen=await page.evaluate(()=>({titles:[...document.querySelectorAll('#machineTable thead .tw-sort')].map(b=>b.getAttribute('aria-label').slice(10)),names:wxPostes.visible().map(h=>h.name)}));
  assert.deepEqual(seen.titles,['Poste','Site métier','État WAPT','Connexion','Dernier contact','Utilisateur','Adresse IP','Agent']);
  await t.click('#machineCopy');
  let [copy]=await t.calls('Copy');const lines=copy.text.split('\r\n').map(l=>l.split('\t'));
  assert.deepEqual(lines[0],seen.titles);assert.deepEqual(lines.slice(1).map(l=>l[0]),seen.names);
  const h=hosts.find(x=>x.name===seen.names[0]);
  assert.deepEqual([lines[1][2],lines[1][3],lines[1][5],lines[1][6],lines[1][7]],[{OK:'OK',ERROR:'Erreur','TO-UPGRADE':'À mettre à jour'}[h.status],'Joignable',h.user,h.ip,h.version]);assert.match(lines[1][4],/^\d\d\/\d\d\/\d{4} \d\d:\d\d$/);
  await page.waitForFunction(v=>document.getElementById('status').textContent.replace(/\s+/g,' ').trim()===v,seen.names.length+' lignes copiées avec les colonnes affichées.');
  // Des cases cochées réduisent la copie, dans l’ordre du tableau.
  const box=n=>page.locator('#machineTable tbody input').nth(n);await box(4).check();await box(1).check();
  await page.focus('#machineHolder');await page.keyboard.press('ArrowDown');await page.keyboard.press('Control+c');
  copy=(await t.calls('Copy')).at(-1);assert.deepEqual(copy.text.split('\r\n').slice(1).map(l=>l.split('\t')[0]),[seen.names[1],seen.names[4]]);
  // La ligne garde la main après la copie : la flèche suivante repart de là, pas du haut de la page.
  const at=()=>page.evaluate(()=>{const n=document.activeElement;return n.matches('tr')?n.querySelector('.pc-name').textContent:n.id||n.tagName});
  await page.waitForFunction(()=>/^2 lignes copiées/.test($('status').textContent));assert.equal(await at(),seen.names[0]);await page.keyboard.press('ArrowDown');assert.equal(await at(),seen.names[1]);
  // Export : le moteur choisit le fichier. Un refus d’écraser se lit, rien ne se dit enregistré.
  await t.click('#machineExport');await t.waiting('ExportTable');
  let [sent]=await t.calls('ExportTable');assert.deepEqual([sent.columns,sent.rows.map(r=>r[0])],[seen.titles,[seen.names[1],seen.names[4]]]);
  await t.answer('ExportTable',{},{ok:false,error:'Fichier déjà présent ou dossier inaccessible. Choisissez un autre nom.'});
  assert.equal(await t.kind(),'error');assert.match(await t.status(),/Fichier déjà présent/);assert.equal(await at(),'machineExport');
  await t.click('#machineClear');await t.click('#machineExport');
  await t.answer('ExportTable',{rows:seen.names.length,path:'C:\\Exemple\\Postes.csv',message:seen.names.length+' lignes enregistrées dans Postes.csv.'});
  assert.match(await t.status(),/lignes enregistrées dans Postes\.csv/);
  sent=(await t.calls('ExportTable')).at(-1);assert.equal(sent.rows.length,seen.names.length);
  // Impression : l’aperçu reprend les colonnes, l’ordre et les critères affichés. Rien ne part sans second clic.
  await page.evaluate(()=>{window.prints=0;window.print=()=>{prints++}});
  const feuille=()=>page.locator('#wxPrint .pr-sheet').evaluate(n=>({titre:n.querySelector('h1').textContent,perimetre:n.querySelector('.pr-id dd').textContent,colonnes:[...n.querySelectorAll('th')].map(x=>x.textContent),lignes:n.querySelectorAll('tbody tr').length}));
  await t.click('#machinePrint');
  let papier=await feuille();assert.deepEqual([papier.titre,papier.colonnes,papier.lignes],['Postes',seen.titles.slice(0,10),seen.names.length]);
  assert.match(papier.perimetre,/Site métier · AC/);await t.click('#prClose');
  await t.click('#machineReset');await t.click('#machinePrint');papier=await feuille();
  assert.deepEqual([papier.perimetre,papier.lignes],['Parc complet',2844]);await page.keyboard.press('Escape');
  assert.equal(await page.evaluate(()=>prints),0,'Fermer l’aperçu n’imprime rien');
  // Vue vide : les trois gestes se grisent et disent pourquoi.
  await page.fill('#machineQuery','introuvable');for(const id of ['Copy','Export','Print'])assert(await page.locator('#machine'+id).isDisabled(),id);
  await t.end()
 },

 // La cible du bandeau se retrouve et se centre. Elle ne se coche pas.
 async cible(browser){
  const t=await start(browser,{hosts,page:'Postes',viewport:{width:1366,height:900}}),{page}=t;
  assert(await page.locator('#machineTarget').isHidden());
  await page.fill('#target','bap001067.exemple.invalid');
  await page.locator('#machineTarget').waitFor();assert.equal(await t.text('#machineTarget'),'Cible · BAP001067');
  await t.click('#machineTarget');
  const row=page.locator('#machineTable tr[data-target]');await row.waitFor();assert.equal(await row.locator('button').first().innerText(),'BAP001067');
  const b=await row.boundingBox(),h=await page.locator('#machineHolder').boundingBox();
  assert(Math.abs(b.y+b.height/2-(h.y+h.height/2))<45,'La ligne se place au milieu');
  assert.equal(await page.getAttribute('#machineSelected','data-count'),'0');
  await page.fill('#machineQuery','site:AA');assert.match(await page.getAttribute('#machineTarget','title'),/Hors du filtre/);
  await t.click('#machineTarget');await row.waitFor();assert.equal(await page.inputValue('#machineQuery'),'');
  // Dans un groupe replié, l’ouvrir suffit : la recherche reste. Hors du groupe ouvert depuis un autre écran, retour au parc.
  await page.fill('#machineQuery','site:BA');await page.evaluate(()=>{const s=document.getElementById('machineGroupBy');s.value='site';s.dispatchEvent(new Event('change'))});
  await t.click('#machineTarget');await page.locator('#machineTable .tw-group button',{hasText:'BA'}).click();await row.waitFor({state:'detached'});
  await t.click('#machineTarget');await row.waitFor();assert.equal(await page.inputValue('#machineQuery'),'site:BA');
  await page.evaluate(()=>wxPostes.focus(wxSource.current().hosts.slice(0,3),'Groupe d’essai'));assert.match(await page.getAttribute('#machineTarget','title'),/Hors du groupe ouvert/);
  await t.click('#machineTarget');await row.waitFor();assert(await page.locator('#machineScope').isHidden());assert.equal(await page.getAttribute('#machineCount','data-count'),String(hosts.length));
  assert.equal(await page.getAttribute('#machineSelected','data-count'),'0');
  await page.fill('#target','inconnu.exemple.invalid');await page.locator('#machineTarget').waitFor({state:'hidden'});
  await t.end()
 }
};
(async()=>{
 const only=process.argv.slice(2),browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{for(const [name,run] of Object.entries(scenarios))if(!only.length||only.includes(name))try{await run(browser)}catch(e){e.message=name+' · '+e.message;throw e}}finally{await browser.close()}
 console.log('Tableau de Postes vérifié · défilement continu, sélection, présentation retenue, groupes, clavier, copie, export, impression et cible sur 2 844 postes fictifs.')
})().catch(e=>{console.error(e);process.exitCode=1});
