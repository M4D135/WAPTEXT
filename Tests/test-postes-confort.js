'use strict';
// Gestes du quotidien dans Postes : rejets d’un import, identifiants manquants, clic droit rangé, masquage annoncé,
// favoris de la session, postes à recontacter et pleine largeur. Parc fictif, natif simulé, aucun accès réseau.
const {chromium}=require('playwright');
const assert=require('node:assert/strict');
const {start}=require('./natif-lectures.js'),{parc}=require('./parc-postes.js');
const hosts=parc(2844),view={width:1366,height:900},DAY=864e5;
const names=p=>p.locator('#machineTable tbody tr.cx-host .pc-name').allInnerTexts(),count=async p=>Number(await p.getAttribute('#machineCount','data-count'));
const chip=(p,key)=>p.locator('#machineChips [data-view="'+key+'"]'),cut=(p,...keys)=>p.evaluate(k=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:k}})),keys);
const row=(p,name)=>p.locator('#machineTable tbody tr.cx-host').filter({has:p.locator('.pc-name',{hasText:name})});
const find=async(p,h)=>{await p.fill('#machineQuery','nom:'+h.name);await row(p,h.name).waitFor()};
const scenarios={
 // Chaque entrée refusée garde sa ligne, son texte et son motif, même quand rien d’autre n’est lisible.
 async rejets(browser){
  const t=await start(browser,{hosts:hosts.slice(0,60),page:'Postes',viewport:view}),{page}=t,box=page.locator('#listRejects');
  const answer=data=>page.evaluate(data=>{const q=natif.take('Convert');natif.reply(q,{seq:q.seq,column:'',...data});return q},data);
  const counts=async()=>(await t.text('#Liste .counts')).replace(/ Colonne.*/,'');
  await t.click('#machineImport');assert(await box.isHidden());
  // Chaque case dit ce qu’elle change, y compris au lecteur d’écran.
  assert.deepEqual(await page.evaluate(()=>['detect','dedupe','short','upper','sort'].map(id=>document.getElementById(document.getElementById(id).getAttribute('aria-describedby')).textContent)),
   ['Excel : la colonne des noms','PC01, pc01 → PC01','pc01.exemple.fr → pc01','pc01 → PC01','PC02, PC01 → PC01, PC02']);
  await page.fill('#raw','AAP000001\nPC_02\n\nposte a\nAAP000001');await t.waiting('Convert');
  const rejects=[{line:2,text:'PC_02',why:'Caractère « _ » non admis. Lettres, chiffres et tirets seulement.'},{line:4,text:'poste a <b>',why:'Espace dans le nom. Mettez un seul nom par ligne.'}];
  let q=await answer({value:'AAP000001',count:1,duplicates:1,invalid:2,rejects});assert.deepEqual([q.dedupe,q.short],[true,false]);
  assert.equal(await counts(),'1 poste 1 doublon 2 rejets');assert.equal(await box.locator('summary').innerText(),'2 entrées refusées');
  assert.deepEqual(await box.locator('li').evaluateAll(l=>l.map(n=>[...n.children].map(c=>c.textContent))),rejects.map(r=>['Ligne '+r.line,r.text,r.why]));
  // La ligne se montre dans la source, sans la modifier.
  await box.getByRole('button',{name:'Ligne 4'}).click();
  assert.equal(await page.evaluate(()=>{const n=document.getElementById('raw');return document.activeElement===n&&n.value.slice(n.selectionStart,n.selectionEnd)}),'poste a');
  await box.getByRole('button',{name:'Copier les rejets'}).click();
  assert.equal((await t.calls('Copy')).at(-1).text,'Ligne\tEntrée\tMotif\r\n2\tPC_02\t'+rejects[0].why+'\r\n4\tposte a <b>\t'+rejects[1].why);await t.shot('Import-rejets');
  // Une case recalcule le bilan. Entre-temps l’ancien reste, grisé, et la liste ne peut plus servir.
  await page.check('#short');assert.equal(await box.getAttribute('aria-busy'),'true');assert.equal(await counts(),'1 poste 1 doublon 2 rejets');assert(await page.isDisabled('#listPostes'));
  await t.waiting('Convert');q=await answer({value:'',count:0,duplicates:0,invalid:260,rejects:Array.from({length:200},(_,i)=>({line:i+1,text:'PC_'+i,why:'Refus'}))});assert.equal(q.short,true);
  assert.equal(await counts(),'0 postes 0 doublons 260 rejets');assert.match(await box.innerText(),/260 entrées refusées[\s\S]*Et 60 autres\./);assert.equal(await box.getAttribute('aria-busy'),null);
  assert.equal(await t.text('#listMatch'),'Aucun nom valable Corrigez les entrées refusées.');
  // Rust refuse toute la liste. L’ancien bilan disparaît, un zéro ne le remplace pas, et la raison se lit sur place.
  const refuse=()=>page.evaluate(()=>natif.reply(natif.take('Convert'),null,{ok:false,error:'Colonne de postes ambiguë. Vérifiez la ligne des en-têtes.'}));
  await page.fill('#raw','hostname;hostname\nAAP000001;AAP000002');await t.waiting('Convert');await refuse();
  assert.equal(await counts(),'– postes – doublons – rejets');assert(await box.isHidden(),'Les rejets d’une autre liste ne se copient plus');assert.equal(await page.getAttribute('#Liste .counts','data-wait'),null);
  assert.equal(await t.text('#listMatch'),'Liste non lue Colonne de postes ambiguë. Vérifiez la ligne des en-têtes.');assert.equal(await page.getAttribute('#listMatch','data-warn'),'true');
  assert(await page.isDisabled('#listPostes'));assert(await page.isDisabled('#copyList'));assert.equal(await t.kind(),'error');await t.shot('Import-refuse');
  // Le texte a changé pendant ce refus : c’est le nouveau qui se lit, sans rien retoucher.
  await page.fill('#raw','hostname;hostname');await t.waiting('Convert');await page.fill('#raw','AAP000041');await page.waitForTimeout(260);
  assert.equal(await page.evaluate(()=>natif.waiting.filter(q=>q.action==='Convert').length),1);await refuse();await t.waiting('Convert');
  q=await answer({value:'AAP000041',count:1,duplicates:0,invalid:0,rejects:[]});assert.equal(q.text,'AAP000041');assert.equal(await counts(),'1 poste 0 doublons 0 rejets');assert.match(await t.text('#listMatch'),/^1 poste trouvé/);
  // Une commande occupe la page quand le bilan doit partir : il part après elle, au lieu de rester en attente.
  await page.evaluate(()=>{const n=$('raw');n.value='AAP000081';n.dispatchEvent(new Event('input',{bubbles:true}));$('machineExport').click()});
  await t.waiting('ExportTable');await page.waitForTimeout(500);assert.equal(await page.evaluate(()=>natif.waiting.filter(q=>q.action==='Convert').length),0);
  await t.answer('ExportTable',{});await t.waiting('Convert');q=await answer({value:'AAP000081',count:1,duplicates:0,invalid:0,rejects:[]});assert.equal(q.text,'AAP000081');assert.equal(await counts(),'1 poste 0 doublons 0 rejets');
  await page.fill('#raw','');assert(await box.isHidden());assert.equal(await counts(),'0 postes 0 doublons 0 rejets');assert.match(await t.text('#listMatch'),/^Correspondances WAPT/);await t.end()
 },

 // Le bandeau nomme les postes sans identifiant et ouvre leur fiche.
 async identifiants(browser){
  const t=await start(browser,{hosts,page:'Postes',viewport:view}),{page}=t,missing=hosts.filter(h=>!h.uuid).map(h=>h.name).sort();
  const shown=page.locator('#Postes [data-missing]');assert.equal(missing.length,6);
  const listed=await shown.allInnerTexts();assert.equal(listed.length,3);assert(listed.every(n=>missing.includes(n)));
  assert.match(await t.text('#Postes'),/Sans identifiant : .* et 3 autres/);
  await shown.first().click();assert.equal(await t.on(),'Accueil');assert.equal(await page.inputValue('#target'),listed[0].toLowerCase()+'.exemple.invalid');
  await t.end()
 },

 // Lire, modifier, danger : trois titres. Les derniers gestes en tête, jamais le plus risqué.
 async menu(browser){
  const t=await start(browser,{hosts,page:'Postes',viewport:view}),{page}=t,host=hosts[0],menu=page.locator('#wxMenu');
  const open=async()=>{await page.locator('#machineTable tbody tr.cx-host').first().click({button:'right'});await menu.waitFor()},groups=()=>menu.locator('.cx-group').allInnerTexts().then(l=>l.map(s=>s.toLowerCase()));
  const under=()=>page.evaluate(()=>{const o={};let g='';for(const n of document.getElementById('wxMenu').children)if(n.className==='cx-group')o[g=n.textContent]=[];else if(n.matches('button'))o[g].push(n.dataset.command||n.dataset.recent);return o});
  await open();assert.deepEqual(await groups(),['lecture','modification','danger']);
  const first=await under();assert.deepEqual(first.Danger,['Reboot']);assert.deepEqual(first.Modification,['panels','repair','Ou','Renommer','replace'].filter(id=>first.Modification.includes(id)));assert(first.Lecture.includes('inventory')&&!first.Lecture.includes('Reboot'));
  // L’en-tête complet : nom, site, connexion, dernier contact et compte.
  const head=await menu.locator('.cx-head').evaluate(n=>[n.firstChild.textContent,...[...n.querySelectorAll('.cx-sub')].map(s=>s.textContent)]);
  assert.deepEqual([head[0],head[1],head[3]],[host.fqdn,'Site AA · Lieu AA',host.user]);assert.match(head[2],/^Joignable · contact \d\d\/\d\d\/\d{4} \d\d:\d\d · /);
  await page.keyboard.press('Escape');
  // Deux gestes employés reviennent en tête, le dernier d’abord, et gardent leur place dans la liste.
  for(const id of ['copy','ip']){await open();await menu.locator('[data-command='+id+']').click()}
  await page.evaluate(()=>{const h=wxSource.current().hosts[0];const g=wxGestes.of('host',h).find(g=>g.id==='Reboot');g.run(h);show('Postes')});
  await open();const again=await under();assert.deepEqual(again['Récemment utilisés'],['ip','copy'],'Un geste risqué ne vient jamais sous la souris');
  assert.deepEqual((await groups())[0],'récemment utilisés');assert(again.Lecture.includes('ip')&&again.Lecture.includes('copy'));
  assert.equal(await menu.locator('[data-command=ip]').count(),1);const sent=(await t.calls('Copy')).length;await menu.locator('[data-recent=copy]').click();
  assert.equal((await t.calls('Copy')).length,sent+1);assert.equal((await t.calls('Copy')).at(-1).text,host.fqdn);await t.shot('Menu-recent');
  // Coupé, le raccourci disparaît. Un compte masqué ne reparaît pas dans l’en-tête.
  await cut(page,'menuRecent');await open();assert.deepEqual(await groups(),['lecture','modification','danger']);await page.keyboard.press('Escape');await cut(page);
  await t.click('#machineMask');await open();assert(!(await menu.innerText()).includes(host.user));
  // L’adresse masquée ne part pas non plus dans le presse-papiers.
  assert(await menu.locator('[data-command=ip]').isDisabled());assert.match(await menu.locator('[data-command=ip]').getAttribute('title'),/masquées/);
  await page.keyboard.press('Escape');await t.end()
 },

 // Masquées, les adresses et les comptes ne sortent plus : ni tableau, ni copie, ni fichier, ni impression.
 async masque(browser){
  const t=await start(browser,{hosts:hosts.slice(0,120),page:'Postes',viewport:view}),{page}=t,h=hosts[0],leaks=s=>/10\.\d+\.\d+\.\d+|169\.254|compte\d{4}/.test(s);
  const table=()=>page.locator('#machineTable tbody').evaluate(n=>n.innerHTML);assert(leaks(await table()));assert(await page.locator('#machineHushed').isHidden());
  await t.click('#machineMask');assert.equal(await page.getAttribute('#machineMask','aria-pressed'),'true');
  assert.match(await t.text('#machineHushed'),/^Adresses et utilisateurs masqués/);assert(!leaks(await table()),'Ni affiché ni laissé dans la page');
  await t.click('#machineCopy');assert(!leaks((await t.calls('Copy')).at(-1).text));assert.match((await t.calls('Copy')).at(-1).text,/Masqué/);
  await t.click('#machineExport');await t.waiting('ExportTable');assert(!leaks(JSON.stringify((await t.calls('ExportTable')).at(-1))));await t.answer('ExportTable',{},{ok:false,error:'Enregistrement annulé.'});
  await t.click('#machinePrint');const papier=await page.locator('#wxPrint .pr-sheet').evaluate(n=>n.outerHTML);assert(papier.includes('Masqué')&&!leaks(papier));await t.click('#prClose');
  // La comparaison garde l’écart sans montrer les valeurs.
  for(const i of [0,1])await page.locator('#machineTable tbody input').nth(i).check();await t.click('#machineCompare');
  const ip=page.locator('#machineCompareTable tr[data-field=ip]');assert.deepEqual(await ip.locator('td').allInnerTexts(),['Masqué','Masqué']);assert.match(await ip.getAttribute('class'),/pc-different/);
  assert(!leaks(await page.locator('#machineComparison').evaluate(n=>n.innerHTML)));await t.click('#machineCompareClose');await t.click('#machineClear');
  // La mention reste tant que le masque reste, même après une relecture et un changement d’écran.
  await page.evaluate(()=>{show('Parc');show('Postes')});await t.click('#machineRefresh');await t.answer('hosts',{ready:true,count:120,stamp:'31/12/2026 08:00:00'});await t.apply(120);
  assert(await page.locator('#machineHushed').isVisible());assert(!leaks(await table()));await t.shot('Postes-masques');
  await t.click('#machineUnmask');assert(await page.locator('#machineHushed').isHidden());assert((await table()).includes(h.ip));
  await cut(page,'hostPrivacy');assert(await page.locator('#machineMask').isHidden());await t.end()
 },

 // Les favoris restent en haut, quel que soit le tri, et se retrouvent par leur UUID après une relecture.
 async favoris(browser){
  const t=await start(browser,{hosts,page:'Postes',viewport:view}),{page}=t,picked=['BAP000027','ACP000003'],menu=page.locator('#wxMenu');
  for(const n of picked){await find(page,{name:n});await row(page,n).click({button:'right'});await menu.locator('[data-command=star]').click()}
  assert.equal(await t.status(),'ACP000003 ajouté aux favoris de la session.');await t.click('#machineReset');
  const top=async()=>(await names(page)).slice(0,3);assert.deepEqual(await top(),['ACP000003','BAP000027','AAP000001']);
  assert.equal(await chip(page,'favoris').locator('strong').innerText(),'2');assert.equal(await page.getAttribute('#machineSelected','data-count'),'0');
  await page.getByRole('button',{name:'Trier par Poste'}).click();assert.deepEqual((await names(page)).slice(0,2),['BAP000027','ACP000003'],'Le tri vaut entre favoris, qui restent devant');
  await page.getByRole('button',{name:'Trier par Poste'}).click();
  // Relecture : d’autres objets, un autre ordre, et l’un des deux perd son UUID.
  await page.evaluate(()=>{const park=natif.park;natif.park=()=>{const p=park();p.hosts.find(h=>h.name==='BAP000027').uuid='';p.hosts.reverse();return p}});
  await t.click('#machineRefresh');await t.answer('hosts',{ready:true,count:2844,stamp:'31/12/2026 08:00:00'});await t.apply(2844);
  await page.waitForFunction(()=>document.querySelector('#machineChips [data-view=favoris] strong').textContent==='1');assert.deepEqual((await top()).slice(0,2),['ACP000003','AAP000001']);
  await chip(page,'favoris').locator('button').click();assert.deepEqual(await names(page),['ACP000003']);await chip(page,'favoris').locator('button').click();assert.equal(await count(page),2844);
  // Ouvrir les favoris garde les cases. Un favori retiré quitte la liste ouverte, le dernier la referme.
  await find(page,{name:'AAP000041'});await row(page,'AAP000041').locator('input').check();await row(page,'AAP000041').click({button:'right'});await menu.locator('[data-command=star]').click();
  await find(page,{name:'AAP000081'});await row(page,'AAP000081').locator('input').check();await t.click('#machineReset');
  const ticked=()=>page.evaluate(()=>[...document.querySelectorAll('#machineSelected')].map(n=>n.dataset.count)[0]);assert.equal(await ticked(),'2');
  await chip(page,'favoris').locator('button').click();assert.deepEqual(new Set(await names(page)),new Set(['AAP000041','ACP000003']));assert.equal(await ticked(),'2');
  assert.match(await t.text('#machines .pc-hint >> visible=true'),/^1 hors filtre/);await t.shot('Favoris-ouverts');
  await row(page,'ACP000003').click({button:'right'});await menu.locator('[data-command=unstar]').click();assert.deepEqual(await names(page),['AAP000041']);assert.equal(await count(page),1);
  // « Retirer les filtres » montre toute la sélection, même quand c’est le groupe ouvert qui la cache.
  await t.click('#machineReveal');assert.equal(await count(page),2844);assert.equal(await ticked(),'2');assert(await page.locator('#machineScope').isHidden());assert(await page.locator('#machineReveal').isHidden());
  await chip(page,'favoris').locator('button').click();await row(page,'AAP000041').click({button:'right'});await menu.locator('[data-command=unstar]').click();
  assert.equal(await count(page),2844);assert(await page.locator('#machineScope').isHidden());assert.equal(await chip(page,'favoris').count(),0);assert.equal(await ticked(),'2');
  await t.click('#machineClear');await find(page,{name:'ACP000003'});await row(page,'ACP000003').click({button:'right'});await menu.locator('[data-command=star]').click();
  // Sans UUID, rien ne désignerait ce poste après une actualisation : le geste le dit.
  await find(page,{name:'BAP000027'});await row(page,'BAP000027').click({button:'right'});const no=menu.locator('[data-command=star]');assert(await no.isDisabled());assert.match(await no.getAttribute('title'),/UUID à vérifier/);await page.keyboard.press('Escape');
  await t.click('#machineReset');await cut(page,'hostFavorites');assert.equal(await chip(page,'favoris').count(),0);assert.deepEqual((await names(page)).slice(0,1),['AAP000001']);
  await cut(page);assert.equal(await chip(page,'favoris').count(),0,'Une fonction coupée ne garde rien en réserve');await t.end()
 },

 // Hors ligne, contact plus vieux que le seuil, inventaire absent ou aussi vieux. Rien n’est coché.
 async recontacter(browser){
  const t=await start(browser,{hosts,page:'Postes',viewport:view}),{page}=t,now=Date.now(),older=(v,d)=>now-Date.parse(v)>d*DAY;
  const due=d=>hosts.filter(h=>h.reachable==='DISCONNECTED'&&older(h.contact,d)&&(!h.inventory||older(h.inventory,d)));
  if(await page.locator('#machineViewsMore').isVisible())await t.click('#machineViewsMore');
  await page.waitForFunction(()=>document.querySelector('#machineChips [data-view=recontacter] strong')?.textContent);
  assert.deepEqual(await page.locator('#machineFollowDays option').allInnerTexts(),['7 jours','30 jours','90 jours']);assert.equal(await page.inputValue('#machineFollowDays'),'30');
  await chip(page,'recontacter').locator('button').click();
  for(const d of [30,7,90]){
   await page.selectOption('#machineFollowDays',String(d));const want=due(d).map(h=>h.name);assert(want.length>0,d);
   assert.equal(await count(page),want.length,d+' jours');assert.equal(Number((await chip(page,'recontacter').locator('strong').innerText()).replace(/\D/g,'')),want.length);
   assert.deepEqual(new Set(await page.evaluate(()=>wxPostes.visible().map(h=>h.name))),new Set(want))
  }
  assert(due(7).length>=due(30).length&&due(30).length>due(90).length,'Le jeu fictif distingue les seuils');
  // Le motif de chaque poste, puis sa fiche d’un clic.
  await page.selectOption('#machineFollowDays','30');assert.match(await t.text('#machineTable thead'),/Motif/);
  const bare=due(30).find(h=>!h.inventory)||null,line=await t.text('#machineTable tbody tr.cx-host >> nth=0');assert.match(line,/Hors ligne · contact il y a .+ · (inventaire il y a|aucun inventaire)/);
  if(bare){await page.locator('#machineQuery').evaluate((n,v)=>{n.value+=v;n.dispatchEvent(new Event('input',{bubbles:true}))},' nom:'+bare.name);await row(page,bare.name).waitFor();assert.match(await t.text('#machineTable tbody'),/aucun inventaire/)}
  assert.equal(await page.getAttribute('#machineSelected','data-count'),'0');const name=(await names(page))[0];
  await page.locator('#machineTable tbody tr.cx-host').first().locator('td').nth(2).click();assert.equal(await t.on(),'Accueil');assert.equal(await page.inputValue('#target'),name.toLowerCase()+'.exemple.invalid');
  await page.evaluate(()=>show('Postes'));await t.click('#machineReset');assert.doesNotMatch(await t.text('#machineTable thead'),/Motif/);
  // Trier par motif ne remplace pas le tri choisi : il revient quand la colonne s’en va, et reste celui qu’on retient.
  const sorted=()=>page.locator('#machineTable th[aria-sort]').evaluateAll(l=>l.map(n=>n.dataset.column+' '+n.getAttribute('aria-sort')));
  for(let i=0;i<2;i++)await page.getByRole('button',{name:'Trier par Utilisateur'}).click();
   const leading=async()=>(await names(page)).slice(0,10),usual=await leading();assert.equal(usual.length,10);
  await chip(page,'recontacter').locator('button').click();await page.getByRole('button',{name:'Trier par Motif'}).click();assert.deepEqual(await sorted(),['follow ascending']);
  await t.click('#machineViewSave');await page.fill('#machineViewName','À rappeler');assert.match(await t.text('#machineViewRecap'),/tri par Utilisateur/);await page.keyboard.press('Escape');
  await page.waitForTimeout(600);assert.deepEqual(await page.evaluate(()=>natif.calls.filter(q=>q.action==='SaveStyle'&&q.style.tables).at(-1).style.tables.machine.sort),{key:'user',order:-1});
  await chip(page,'recontacter').locator('button').click();assert.deepEqual(await sorted(),['user descending']);assert.deepEqual(await leading(),usual);
  await cut(page,'hostFollow');assert.equal(await chip(page,'recontacter').count(),0);await t.end();
  // Un relevé sans aucun inventaire ne permet pas de conclure : ni nombre, ni motif prêté à un poste joignable.
  const u=await start(browser,{hosts:hosts.slice(0,60).map(({inventory,...h})=>h),page:'Postes',viewport:view});
  if(await u.page.locator('#machineViewsMore').isVisible())await u.click('#machineViewsMore');
  await u.page.waitForFunction(()=>document.querySelector('#machineChips [data-view=recontacter] strong')?.textContent==='–');
  assert.match(await chip(u.page,'recontacter').locator('button').getAttribute('title'),/aucune valeur pour « Inventaire »\. On ne peut rien en conclure/);
  assert.doesNotMatch(await u.text('#machineTable thead'),/Motif/);await u.end()
 },

 // Quatre écrans, un seul choix. Filtre, tri et sélection restent.
 async largeur(browser){
  const t=await start(browser,{hosts:hosts.slice(0,300),page:'Postes',viewport:view}),{page}=t,wide=()=>page.evaluate(()=>[document.body.classList.contains('wide'),document.body.classList.contains('nav-hidden')]);
  const size=()=>page.evaluate(()=>document.getElementById('machineHolder').clientWidth),button=page.locator('#wideView');
  await page.fill('#machineQuery','site:AA|AB');await page.getByRole('button',{name:'Trier par Dernier contact'}).click();await page.locator('#machineTable tbody input').first().check();
  const kept=()=>page.evaluate(()=>[document.getElementById('machineQuery').value,document.getElementById('machineSelected').dataset.count,wxPostes.visible().map(h=>h.name).join()]),before=await kept(),narrow=await size();
  await button.click();assert.deepEqual(await wide(),[true,true]);assert.equal(await button.getAttribute('aria-pressed'),'true');assert(await size()>narrow+180);assert.deepEqual(await kept(),before);
  for(const id of ['Parc','Supervision','Terrain','Postes']){await page.evaluate(id=>show(id),id);if(id==='Terrain')await t.answer('open',{},{ok:false,error:'Carte fictive absente.'});assert(await button.isVisible(),id);assert.deepEqual(await wide(),[true,true],id);assert(await page.evaluate(()=>document.getElementById('main').scrollWidth<=document.getElementById('main').clientWidth+1),id+' déborde')}
  // Ailleurs, l’écran reprend sa largeur et son menu. Le choix attend le retour.
  await page.evaluate(()=>show('Accueil'));assert(await button.isHidden());assert.deepEqual(await wide(),[false,false]);await page.evaluate(()=>show('Postes'));assert.deepEqual(await wide(),[true,true]);
  await t.click('#toggleNav');assert.deepEqual(await wide(),[false,false],'Rouvrir le menu quitte la pleine largeur');assert.equal(await size(),narrow);
  await t.click('#toggleNav');await button.click();await button.click();assert.deepEqual(await wide(),[false,true],'Un menu fermé à la main le reste');assert.deepEqual(await kept(),before);
  await button.click();await cut(page,'wideView');assert(await button.isHidden());assert.equal((await wide())[0],false);await t.end()
 },

 // Le thème et la connexion se lisent, sans deviner une icône.
 async libelles(browser){
  const t=await start(browser,{hosts:hosts.slice(0,40),page:'Postes',viewport:{width:1600,height:900}}),{page}=t;
  assert.equal(await t.text('#wxTheme'),'Thème Windows');assert.equal(await page.getAttribute('#wxTheme','aria-label'),'Thème de l’interface');
  for(const [mode,label] of [['dark','Thème sombre'],['light','Thème clair']]){await t.click('#wxTheme');await t.click('[data-theme-choice='+mode+']');assert.equal(await t.text('#wxTheme'),label)}
  assert.equal(await t.text('#apiBadge'),'WAPT connecté');
  // L’adresse cède la place au nom. « Ce poste » avertit que la cible est ce PC : il reste.
  const info=page.locator('#targetInfo');await page.setViewportSize({width:1366,height:768});assert(await info.isHidden());
  await page.fill('#target','localhost');assert.equal(await page.evaluate(()=>wxSource.isLocal()),true);assert.equal(await info.innerText(),'Ce poste');assert(await info.isVisible());await page.fill('#target','');
  await page.setViewportSize({width:1280,height:720});assert.equal(await page.locator('#wxTheme span').first().isVisible(),false);assert.match(await page.getAttribute('#wxTheme','title'),/Clair/);
  await t.end()
 },

 // Le nom du poste visé dit où part une action : il se lit dans chaque état de la connexion, à toutes les largeurs. Son adresse,
 // le rappel du raccourci, le nom de la recherche rapide et un long nom de compte cèdent la place avant lui.
 async bandeau(browser){
  for(const state of ['avant connexion','connecté','certificat']){
   const t=await start(browser,{hosts:hosts.slice(0,40),page:'Postes',connect:state!=='avant connexion',viewport:view}),{page}=t;
   if(state==='certificat'){
    await page.evaluate(()=>{const park=natif.park;natif.park=()=>({...park(),mtls:true})});
    await t.click('#machineRefresh');await t.answer('hosts',{ready:true,count:40,stamp:'31/12/2026 08:00:00'});await t.apply(40)
   }
   assert.equal(await t.text('#apiBadge'),state==='avant connexion'?'Connexion WAPT':'WAPT connecté');
   assert.match(await page.locator('#apiState').textContent(),{'avant connexion':/^WAPT non connecté · lecture locale uniquement$/,'connecté':/^$/,certificat:/^Certificat de session présent$/}[state]);
   await page.fill('#target','DESKTOP-W4PT135.exemple.invalid');
   for(const [account,ip] of [['Session Windows',''],['EXEMPLE\\technicien.support','192.0.2.115']]){
    await page.evaluate(([account,ip])=>{set('active',account);set('targetInfo',ip)},[account,ip]);
    for(const [width,theme] of [[760,''],[900,''],[1024,''],[1121,''],[1200,''],[1280,''],[1281,''],[1365,''],[1366,'Thème'],[1440,'Thème'],[1499,'Thème'],[1500,'Thème'],[1536,'Thème'],[1599,'Thème'],[1600,'Thème Windows'],[1680,'Thème Windows'],[1920,'Thème Windows']]){
     await page.setViewportSize({width,height:768});await page.waitForTimeout(60);const where=[state,account,width+' px'].join(', ');
     assert.equal((await page.locator('#wxTheme').innerText()).trim(),theme,where);
     // Les points de suspension prennent la place d’une lettre : ils comptent dans la mesure.
     const cut=await page.evaluate(()=>{
      const over=s=>{const n=document.querySelector(s);return n.scrollWidth>n.clientWidth},input=$('target'),pen=document.createElement('canvas').getContext('2d');pen.font=getComputedStyle(input).font;
      return {cible:pen.measureText('DESKTOP-W4PT135…').width>input.clientWidth,entete:over('header'),recherche:over('#finder span'),compte:over('#active')}
     });
     assert.deepEqual({cible:cut.cible,entete:cut.entete},{cible:false,entete:false},where);
     if(width>1280)assert.deepEqual({recherche:cut.recherche,compte:!ip&&cut.compte},{recherche:false,compte:false},where);
     assert.equal(await page.locator('#finder span').isVisible(),width>830&&!(state==='avant connexion'&&width>1280&&width<1500),where)
    }
   }
   await t.end()
  }
 }
};
(async()=>{
 const only=process.argv.slice(2),browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{for(const [name,run] of Object.entries(scenarios))if(!only.length||only.includes(name))try{await run(browser)}catch(e){process.exitCode=1;console.error(name+' · '+e.stack)}}finally{await browser.close()}
 if(!process.exitCode)console.log('Confort de Postes vérifié · rejets motivés, identifiants, menu rangé, masquage, favoris, à recontacter, pleine largeur, libellés et bandeau du haut sur 2 844 postes fictifs.')
})().catch(e=>{console.error(e);process.exitCode=1});
