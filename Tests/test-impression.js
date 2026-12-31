'use strict';
// Aperçu avant impression : tableau, fiche de poste, fiche de site. La feuille porte son titre, ses dates,
// son périmètre et ses totaux. Rien n’est demandé au serveur, rien ne s’imprime sans le bouton.
// Page assemblée, fiche de site produite par Rust, parc fictif.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict'),{chromium}=require('playwright');
const {start}=require('./natif-lectures');
const vues=JSON.parse(fs.readFileSync(path.join(__dirname,'vues.json'),'utf8'));
const net=s=>s.replace(/\s+/g,' ').trim();

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined});
 try{
  for(const [theme,viewport] of [['light',{width:1366,height:768}],['dark',{width:900,height:600}]]){
   const t=await start(browser,{theme,style:{theme},viewport,count:120}),{page}=t,suffix='-'+theme;
   const panel=page.locator('#wxPrint'),sheet=panel.locator('.pr-sheet');
   const aller=async vue=>{await page.waitForFunction(()=>!locked());await page.evaluate(vue=>show(vue),vue)};
   const sent=()=>page.evaluate(()=>natif.calls.length),prints=()=>page.evaluate(()=>window.prints);
   const pairs=q=>sheet.locator(q+' > div').evaluateAll(list=>Object.fromEntries(list.map(n=>[...n.children].map(c=>c.textContent.replace(/\s+/g,' ').trim())).map(([k,...v])=>[k,v.join(' / ')])));
   const lines=(n=0)=>sheet.locator('table').nth(n).locator('tbody tr').evaluateAll(list=>list.map(r=>[...r.cells].map(c=>c.textContent)));
   const heads=(n=0)=>sheet.locator('table').nth(n).locator('th').allTextContents();
   // La fermeture prévient juste après avoir caché la fenêtre. La feuille se vide à ce moment.
   const vide=()=>page.waitForFunction(()=>!document.querySelector('#wxPrint .pr-sheet').hasChildNodes());
   const title=()=>sheet.locator('h1').textContent(),close=async()=>{await page.click('#prClose');assert(await panel.isHidden())};
   const off=keys=>page.evaluate(keys=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:keys}})),keys);
   const minute=raw=>page.evaluate(raw=>wxFormat.date(raw,{relative:false}),raw);
   await page.evaluate(()=>{
    window.prints=0;window.print=()=>{window.prints++};
    const d=wxSource.current();
    d.hosts.forEach((h,i)=>Object.assign(h,{status:['OK','OK','TO-UPGRADE','ERROR'][i%4],audit:'',reachable:['OK','UNREACHABLE',''][i%3],businessSite:['VA','LY'][i%2],siteName:['Véga Atelier','Lyra Dépôt'][i%2],
     model:i%2?'Portable 14':'',contact:'2026-12-28T07:15:12',ou:'OU=Atelier\\, Nord,OU=Postes,DC=wxdemo,DC=local'}));
    d.hosts[4].name='PC <img src=x onerror=alert(1)>';d.warning='Relevé partiel. Dix postes manquent.';
    dispatchEvent(new CustomEvent('wxData',{detail:d}))
   });
   const stamp=await minute(await page.evaluate(()=>wxSource.current().stamp));

   // Postes : la vue, ses colonnes et ses totaux. Un état absent de toute la liste n’est pas zéro.
   await aller('Postes');
   let before=await sent();
   await page.click('#machinePrint');await panel.waitFor();
   assert.equal(await title(),'Postes');
   let id=await pairs('.pr-id');
   assert.equal(id['Périmètre'],'Parc complet');assert.equal(id['Relevé du'],net(stamp));assert.match(id['Édité le'],/^\d\d\/\d\d\/\d{4} \d\d:\d\d$/);
   assert.deepEqual(await pairs('.pr-totals'),{'Postes':'120','Joignables':'40 / sur 80 renseignés','Hors ligne':'40 / sur 80 renseignés','À mettre à jour':'30','Erreur WAPT':'30','Erreur d’audit':'–'},
    'Un total dit sur combien de postes il porte');
   assert(net(await sheet.innerText()).includes('Relevé partiel. Dix postes manquent.'),'La réserve du relevé suit la feuille');
   assert.deepEqual(await heads(),['Poste','Site métier','État WAPT','Agent','Connexion','Dernier contact','Utilisateur','Adresse IP','Système','Audit']);
   let rows=await lines();
   assert.equal(rows.length,120);
   assert.deepEqual(rows.find(r=>r[0]==='PC-LAB-0003'),['PC-LAB-0003','VA','À mettre à jour','2.6.1','–','28/12/2026 07:15','LABO\\demo3','192.0.2.3','Windows 11','–']);
   assert(rows.some(r=>r[0]==='PC <img src=x onerror=alert(1)>')&&!await sheet.locator('img').count());
   assert.match(await t.text('#prCount'),/^Environ \d+ pages A4$/);
   await t.shot('Impression-postes'+suffix);
   // Dix colonnes au départ. Les autres se cochent, la feuille nomme celles qui manquent, la dernière reste.
   assert.match(net(await sheet.innerText()),/Colonnes non imprimées · Unité d’organisation, Modèle, Inventaire/);
   await page.click('#prColumns summary');await t.shot('Impression-colonnes'+suffix);
   const tick=nom=>panel.locator('.pr-list label',{has:page.getByText(nom,{exact:true})}).locator('input');
   await tick('Modèle').check();assert.equal((await heads()).at(-1),'Modèle');assert.equal(await t.text('#prColumns summary'),'Colonnes · 11 sur 13');
   assert.equal((await lines())[0].at(-1),'–');
   for(const nom of await heads())await tick(nom).click();
   assert.deepEqual(await heads(),['Modèle']);assert(await tick('Modèle').isChecked());
   // Échap referme d’abord la liste, puis l’aperçu, et la feuille est vidée.
   await page.keyboard.press('Escape');assert(await panel.isVisible());assert.equal(await page.locator('#prColumns').getAttribute('open'),null);
   assert.equal(await sent(),before,'Un aperçu ne demande rien');assert.equal(await prints(),0,'Ouvrir n’imprime pas');
   await page.click('#prGo');assert.equal(await prints(),1);
   await page.keyboard.press('Escape');assert(await panel.isHidden());await vide();
   assert.equal(await page.evaluate(()=>[...document.querySelectorAll('style')].filter(n=>n.textContent.startsWith('@page{size:A4')).length),0);

   // Une recherche et des cases cochées réduisent la feuille, qui le dit.
   await page.fill('#machineQuery','PC-LAB-001');await page.waitForFunction(()=>document.querySelector('#machineCount').dataset.count==='10');
   await page.locator('#machineTable tbody input[type=checkbox]').nth(0).check();await page.locator('#machineTable tbody input[type=checkbox]').nth(1).check();
   await page.keyboard.press('Control+p');await panel.waitFor();
   assert.equal((await pairs('.pr-id'))['Périmètre'],'Postes cochés / Texte · PC-LAB-001');
   assert.equal((await pairs('.pr-totals'))['Postes'],'2 / sur 120');assert.deepEqual((await lines()).map(r=>r[0]),['PC-LAB-0010','PC-LAB-0011']);
   // Ctrl + P imprime ce qui est affiché. Maintenir la touche ne le refait pas.
   await page.evaluate(()=>document.dispatchEvent(new KeyboardEvent('keydown',{key:'p',ctrlKey:true,repeat:true,bubbles:true})));assert.equal(await prints(),1);
   await page.keyboard.press('Control+p');assert.equal(await prints(),2);await close();

   // Fiche de poste : la ligne du relevé et ce qui a déjà été lu.
   await page.evaluate(()=>wxSource.open(wxSource.current().hosts[3]));
   before=await sent();
   await page.locator('#hostNames .wx-print').click();await panel.waitFor();
   assert.equal(await title(),'PC-LAB-0004');assert.equal((await pairs('.pr-id'))['Périmètre'],'Un poste · LY · Lyra Dépôt');
   assert.deepEqual(await pairs('.pr-totals'),{'État WAPT':'Erreur','Audit':'–','Connexion':'Joignable','Agent WAPT':'2.6.1'});
   let faits=await pairs('.pr-facts');
   assert.equal(faits['Unité'],'Postes › Atelier, Nord');assert.equal(faits['Dernier contact'],'28/12/2026 07:15');assert.equal(faits['Modèle'],'Portable 14');
   assert.match(net(await sheet.locator('ul').innerText()),/^État WAPT · Erreur$/);assert(!/Annuaire/.test(await sheet.innerText()),'Un annuaire non lu ne s’imprime pas vide');
   assert.equal(await sent(),before);await close();
   await page.click('#fcTabAnnuaire');await page.click('#fcRead');
   await t.answer('DirectoryCard',{Name:'PC-LAB-0004',DNS:'pc-lab-0004.wxdemo.local',Enabled:false,OS:'Windows 11 Pro',DN:'CN=PC-LAB-0004,OU=Atelier\\, Nord,OU=Postes,DC=wxdemo,DC=local',Changed:'2026-12-20T10:00:00Z',
    Groups:['CN=GG-Postes,OU=Groupes,DC=wxdemo,DC=local','CN=GG-Atelier,OU=Groupes,DC=wxdemo,DC=local'],GroupsPartial:true});
   await page.locator('#hostNames .wx-print').click();await panel.waitFor();
   const imprime=net(await sheet.innerText());
   assert.match(imprime,/Annuaire Lu le \d\d\/\d\d\/\d{4} \d\d:\d\d Compte Désactivé/);assert(imprime.includes('Emplacement Postes › Atelier, Nord'));
   assert(imprime.includes('Liste partielle. D’autres groupes peuvent exister. GG-Atelier GG-Postes'));assert(!/DC=|CN=/.test(imprime));
   await t.shot('Impression-poste'+suffix);await close();
   // Le clic droit imprime le poste de la ligne, sans mélanger l’annuaire lu pour un autre.
   await aller('Postes');await page.fill('#machineQuery','PC-LAB-0007');
   await page.locator('#machineTable tbody tr').first().click({button:'right'});
   await page.locator('#wxMenu').getByRole('menuitem',{name:'Imprimer la fiche…'}).click();await panel.waitFor();
   assert.equal(await title(),'PC-LAB-0007');assert(!/Annuaire|GG-|À regarder/.test(await sheet.innerText()));await close();
   // Une adresse et un compte masqués dans Postes le restent sur la fiche. Une absence reste une absence.
   await page.evaluate(()=>{const vrai=wxPostes.masked;wxPostes.masked=()=>true;wxImpression.host({...wxSource.current().hosts[6],ip:''});wxPostes.masked=vrai});
   faits=await pairs('.pr-facts');assert.equal(faits['Utilisateur'],'Masqué');assert.equal(faits['Adresse IP'],'–');assert(!/LABO|192\.0/.test(await sheet.innerText()));
   await close();

   // Supervision : les chiffres du tableau affiché, une source absente garde « – » et sa raison.
   await aller('Supervision');await page.waitForSelector('#sv-present');
   before=await sent();
   await page.locator('#Supervision .wx-print').click();await panel.waitFor();
   assert.equal(await title(),'Vue d’ensemble');
   id=await pairs('.pr-totals');
   const ecran=await page.locator('#Supervision .sv-card:has(.sv-key)').evaluateAll(list=>Object.fromEntries(list.map(n=>[n.querySelector('h3').textContent,[n.querySelector('.sv-number'),n.querySelector('.sv-caption')].map(c=>c.textContent.replace(/\s+/g,' ').trim()).join(' / ')])));
   assert.deepEqual(id,ecran);assert.equal(id['Joignables'].split(' / ')[0],'40');
   const sections=await sheet.locator('.pr-body section').evaluateAll(list=>Object.fromEntries(list.map(n=>[n.querySelector('h2').textContent,[...n.querySelectorAll('tbody tr')].map(r=>[...r.cells].map(c=>c.textContent.replace(/\s+/g,' ')))])));
   assert.deepEqual(sections['Connexion'],[['Hors ligne','40','33,3 %'],['Joignable','40','33,3 %'],['Non renseignée','40','33,3 %']]);
   assert.equal(await sent(),before);await t.shot('Impression-supervision'+suffix);await close();
   await page.locator('#Supervision .sv-expand').first().click();await page.locator('.sv-inspector .wx-print').click();await panel.waitFor();
   assert.equal((await pairs('.pr-totals'))['Total'],'120 / 120 postes');assert.deepEqual((await lines()).map(r=>r.slice(0,2)),[['LY','60'],['VA','60']]);await close();
   assert(await page.locator('.sv-inspector').isVisible(),'Le détail reste ouvert dessous');await page.keyboard.press('Escape');
   await page.evaluate(()=>{const d=wxSource.current();for(const h of d.hosts)h.reachable='';dispatchEvent(new CustomEvent('wxData',{detail:d}))});
   await page.locator('#Supervision .wx-print').click();await panel.waitFor();
   id=await pairs('.pr-totals');assert.match(id['Joignables'],/^– \/ .{8}/,'Une source absente donne sa raison');assert.equal(id['Postes du parc'],'120 / 120 postes');await close();

   // Requêtes : toutes les pages du filtre. Une liste trop longue se refuse au lieu d’être coupée.
   await aller('Requetes');await page.locator('[data-query-op=package]').click();await page.fill('#q-argument','demo-outil');await page.click('#q-run');
   await t.answer('package',{server:'https://wapt.exemple.invalid',stamp:'30/12/2026 18:05:00',rows:Array.from({length:70},(_,i)=>({name:'PC-LAB-'+String(i+1).padStart(4,'0'),package:'demo-outil',version:i%2?'4.2':'',status:'OK',uuid:'u'+i}))});
   await page.fill('#q-search','4.2');await page.locator('#queries .wx-print').click();await panel.waitFor();
   id=await pairs('.pr-id');
   assert.equal(await title(),'Déploiement · demo-outil');assert.equal(id['Relevé du'],'30/12/2026 18:05');assert.equal(id['Périmètre'],'Recherche « 4.2 »');
   assert.equal((await pairs('.pr-totals'))['Lignes'],'35 / sur 70');assert.equal((await lines()).length,35);
   await panel.getByRole('button',{name:'Paysage'}).click();assert.equal(await panel.getByRole('button',{name:'Paysage'}).getAttribute('aria-pressed'),'true');await close();
   assert.equal(await page.evaluate(()=>wxImpression.open({title:'Trop long',sections:[{columns:['A'],rows:Array.from({length:5001},(_,i)=>[i])}]})),false);
   assert(await panel.isHidden());assert.match(await t.status(),/^5 001 lignes à imprimer\. Filtrez la liste/);

   // Fiche de site : demandée à Rust avec le site actif.
   await aller('Terrain');await t.answer('open',{...vues['Terrain-site'],revision:1});
   await page.keyboard.press('Control+p');
   assert.deepEqual((await t.calls('sheet')).at(-1).form,{op:'sheet',key:'VA'});
   await t.answer('sheet',{...vues['Terrain-sheet'],revision:1});await panel.waitFor();
   const fiche=vues['Terrain-sheet'].sheet,totaux=await pairs('.pr-totals');
   assert.equal(await title(),fiche.title);assert.equal((await pairs('.pr-id'))['Périmètre'],'Tous les postes du site');
   for(const [nom,n,sur] of fiche.totals)assert.equal(totaux[nom],(n===null?'–':String(n))+(sur?' / '+sur:''),nom);
   assert.equal((await lines()).length,fiche.sections[0].rows.length);assert.deepEqual(await heads(),['Poste','Service','Motifs','Dernier contact','Modèle','Système']);
   assert.deepEqual(await sheet.locator('h2').evaluateAll(list=>list.map(n=>n.firstChild.data)),['Postes à examiner','Services','Modèles','Systèmes']);
   assert.match((await pairs('.pr-facts'))['Coordonnées'],/^43\.\d{5}° · 5\.\d{5}°$/);assert(!/itinéraire|LABO|192\.0/i.test(await sheet.innerText()));
   await t.shot('Impression-site'+suffix);
   // Ce qui part à l’imprimante : la feuille seule, entière, en-têtes répétés, au format annoncé.
   await page.emulateMedia({media:'print'});
   assert.deepEqual(await page.evaluate(()=>[...document.body.children].filter(n=>n.getClientRects().length).map(n=>n.id)),['wxPrint']);
   assert(await panel.locator('.pr-bar').isHidden());
   assert.deepEqual(await sheet.evaluate(n=>[getComputedStyle(n.querySelector('thead')).display,getComputedStyle(n).zoom,getComputedStyle(n.querySelector('h1')).color,getComputedStyle(document.documentElement).overflowY]),['table-header-group','1','rgb(20, 33, 58)','visible']);
   await page.emulateMedia({media:null});
   const pdf=(await page.pdf({preferCSSPageSize:true})).toString('latin1'),feuilles=(pdf.match(/\/Type\s*\/Page[^s]/g)||[]).length;
   assert.equal(await t.text('#prCount'),'Environ '+feuilles+' pages A4');assert.match(pdf,/\/MediaBox\s*\[0 0 59[45][.\d]* 84[12][.\d]*\]/);
   await close();

   // Un titre ne sort ni de la feuille ni de la règle de page. Le tableau commun s’imprime tel quel.
   await page.evaluate(()=>{
    const list=[{nom:'Un',vu:'2026-12-01'},{nom:'Deux',vu:''}],grid=wxTableau.create({id:'essai',label:'Essai',columns:[{key:'nom',title:'Nom',value:r=>r.nom},{key:'vu',title:'Vu',value:r=>r.vu}]});
    grid.setData(list);wxImpression.open({title:'A"}body{display:none} \\ </style><b>B</b>',stamp:'',sections:[grid.matrix()]})
   });
   assert.equal(await title(),'A"}body{display:none} \\ </style><b>B</b>');assert(await sheet.isVisible());assert.equal((await pairs('.pr-id'))['Relevé du'],'–');
   assert.equal(await page.evaluate(()=>[...document.styleSheets].find(s=>s.cssRules[0] instanceof CSSPageRule).cssRules.length),1);
   assert.deepEqual([await heads(),await lines()],[['Nom','Vu'],[['Deux','–'],['Un','2026-12-01']]]);
   // Masquer l’écran efface la feuille. Une fiche attendue à ce moment ne passe pas devant le rideau.
   await page.evaluate(()=>wxGarde.mask());assert(await panel.isHidden());await vide();
   await page.waitForTimeout(600);await page.keyboard.press('Enter');assert(await page.locator('#wxMask').isHidden());
   await page.locator('#Terrain [data-op=sheet]').click();await page.evaluate(()=>wxGarde.mask());
   await t.answer('sheet',{...vues['Terrain-sheet'],revision:1});assert(await panel.isHidden());await vide();
   assert.deepEqual(t.faults,[]);await page.context().close()
  }

  // Coupée dans Réglages, l’impression disparaît partout. En lecture seule elle reste permise.
  const t=await start(browser),{page}=t,panel=page.locator('#wxPrint');
  const off=keys=>page.evaluate(keys=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:keys}})),keys);
  await page.evaluate(()=>show('Parc'));await page.keyboard.press('Control+p');assert(await panel.isHidden());assert.match(await t.status(),/^Cet écran ne s’imprime pas/);
  await page.evaluate(()=>{show('Postes');wxPostes.open('introuvable')});await page.keyboard.press('Control+p');
  assert(await panel.isHidden());assert.match(await t.status(),/^Rien à imprimer/);await page.evaluate(()=>wxPostes.open(''));
  await off(['print']);
  assert(await page.locator('#machinePrint').isHidden());await page.keyboard.press('Control+p');assert.match(await t.status(),/^Fonction désactivée/);
  assert.equal(await page.evaluate(()=>!!wxImpression.open({title:'Essai'})),false);assert.equal(await page.evaluate(()=>!!wxImpression.host(wxSource.current().hosts[0])),false);assert(await panel.isHidden());
  assert.equal(await page.evaluate(()=>wxGestes.of('host',wxSource.current().hosts[0]).some(g=>g.id==='print')),false);
  await page.evaluate(()=>show('Terrain'));await t.answer('open',{...vues['Terrain-site'],revision:1});
  assert(await page.locator('#Terrain [data-op=sheet]').isHidden());
  await page.evaluate(()=>studioView.run('sheet','VA'));assert.match(await t.status(),/^Fonction désactivée/);assert.equal((await t.calls('sheet')).length,0);
  await off([]);await t.click('#wxReadOnly');await t.answer('ReadOnly',{on:true});
  await page.locator('#Terrain [data-op=sheet]').click();await t.answer('sheet',{...vues['Terrain-sheet'],revision:1});await panel.waitFor();
  // Une déconnexion ferme la feuille : elle porte des données du serveur.
  await page.evaluate(()=>dispatchEvent(new Event('wxLogout')));assert(await panel.isHidden());
  assert.deepEqual(t.faults,[]);await page.context().close();
  console.log('Aperçu avant impression : postes, fiche, site, supervision et requêtes, totaux, absences, colonnes, pages, réglage et masquage OK.')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
