'use strict';
// Aperçu d’un poste à droite de la liste, et sa référence en une ligne. Il ne lit que le relevé déjà reçu :
// aucune demande ne part en changeant de poste, même pendant une autre lecture. Parc fictif, aucun accès réseau.
const {chromium}=require('playwright');
const assert=require('node:assert/strict');
const {start}=require('./natif-lectures.js'),{parc}=require('./parc-postes.js');
const hosts=parc(2844),view={width:1366,height:900},named=n=>hosts.find(h=>h.name===n);
const title=p=>p.locator('#machineAside h3').innerText();
// Chaque ligne du volet, « Connexion » → « Joignable ».
const facts=p=>p.evaluate(()=>Object.fromEntries([...document.querySelectorAll('#machineAside dt')].map(n=>[n.textContent,n.nextElementSibling.innerText.replace(/\s+/g,' ').trim()])));
const active=p=>p.evaluate(()=>document.activeElement.closest('#machineTable tr')?.querySelector('.pc-name')?.textContent||document.activeElement.id||document.activeElement.dataset.part);
// Ce que la page a demandé au natif, hors préférence d’affichage.
const asked=p=>p.evaluate(()=>natif.calls.filter(q=>q.action!=='SaveStyle').length);
const only=async(p,text)=>{await p.fill('#machineQuery',text);await p.waitForFunction(()=>document.querySelectorAll('#machineTable tbody tr.cx-host').length===1)};
const scenarios={
 // Flèche droite, haut, bas, Entrée, Échap : tout au clavier, y compris pendant une lecture du parc.
 async clavier(browser){
  const t=await start(browser,{hosts,page:'Postes',viewport:view}),{page}=t,aside=page.locator('#machineAside');
  assert(await aside.isHidden());assert.equal(await page.getAttribute('#machinePeek','aria-expanded'),'false');
  await page.focus('#machineQuery');await page.keyboard.press('ArrowDown');const before=await asked(page);
  await page.keyboard.press('ArrowRight');await aside.waitFor();
  assert.equal(await title(page),'AAP000001');assert.equal(await active(page),'AAP000001','Le tableau garde la main');
  assert.equal(await page.getAttribute('#machinePeek','aria-expanded'),'true');
  for(const [key,name] of [['ArrowDown','AAP000041'],['ArrowDown','AAP000081'],['ArrowUp','AAP000041'],['End','BNP002840'],['Home','AAP000001']]){await page.keyboard.press(key);assert.equal(await title(page),name)}
  assert.equal(await asked(page),before,'Changer de poste ne demande rien');
  // Une actualisation est en cours : l’aperçu continue de suivre la ligne.
  await page.evaluate(()=>document.getElementById('machineRefresh').click());await t.waiting('hosts');const during=await asked(page);
  await page.keyboard.press('ArrowDown');assert.equal(await title(page),'AAP000041');await page.keyboard.press('ArrowDown');assert.equal(await title(page),'AAP000081');
  assert.equal(await asked(page),during);assert(await page.evaluate(()=>natif.waiting.length)===1,'La lecture suit son cours');
  // Le nouveau relevé arrive : même poste, valeurs neuves. La date du volet suit.
  await page.evaluate(()=>{const park=natif.park;natif.park=()=>{const p=park();p.stamp='31/12/2026 09:30:00';p.hosts.find(h=>h.name==='AAP000081').os='Windows 11 relu';p.hosts.reverse();return p}});
  await t.answer('hosts',{ready:true,count:2844,stamp:'31/12/2026 09:30:00'});await t.apply(2844);
  await page.waitForFunction(()=>/Windows 11 relu/.test(document.getElementById('machineAside').textContent));
  assert.equal(await title(page),'AAP000081');assert.match(await t.text('#machineAside .pa-foot small'),/Relevé du 31\/12\/2026 09:30:00\. Rien n’est relu ici\./);
  // Le curseur retrouve son poste dans le nouveau relevé : les flèches continuent de là.
  assert.equal(await active(page),'AAP000081');for(const [key,name] of [['ArrowDown','AAP000121'],['ArrowUp','AAP000081']]){await page.keyboard.press(key);assert.equal(await title(page),name)}
  // Échap ferme et rend la ligne. Le raccourci vaut depuis le volet comme depuis le tableau.
  await page.focus('#machineAside .pa-body');await page.keyboard.press('Escape');assert(await aside.isHidden());assert.equal(await active(page),'AAP000081');
  await page.keyboard.press('ArrowRight');await aside.waitFor();await page.keyboard.press('ArrowLeft');assert(await aside.isHidden(),'Flèche gauche referme');
  // Entrée ouvre la fiche complète.
  await page.keyboard.press('ArrowRight');await page.keyboard.press('Enter');assert.equal(await t.on(),'Accueil');assert.equal(await page.inputValue('#target'),'aap000081.exemple.invalid');
  // Un UUID partagé ne désigne personne : si l’un des deux postes disparaît, l’aperçu ne passe pas à l’autre en silence.
  const twin=hosts.find((h,i)=>i%997===200),other=hosts.find(h=>h.uuid===twin.uuid&&h!==twin);assert(other);await page.evaluate(()=>show('Postes'));
  await only(page,'nom:'+twin.name);await page.focus('#machineQuery');await page.keyboard.press('ArrowDown');assert.equal(await title(page),twin.name);await page.fill('#machineQuery','');
  await page.evaluate(name=>{const park=natif.park;natif.park=()=>{const p=park();p.hosts=p.hosts.filter(h=>h.name!==name);return p}},twin.name);
  await page.evaluate(()=>document.getElementById('machineRefresh').click());await t.answer('hosts',{ready:true,count:2843,stamp:'31/12/2026 10:00:00'});await t.apply();await page.waitForFunction(()=>wxSource.current().hosts.length===2843);
  assert.equal(await title(page),'Aperçu du poste');await t.end()
 },

 // La souris : la ligne montre, le nom et le double-clic ouvrent. Volet fermé, la ligne ouvre comme avant.
 async souris(browser){
  const t=await start(browser,{hosts,page:'Postes',viewport:view}),{page}=t,row=n=>page.locator('#machineTable tbody tr.cx-host').nth(n);
  await t.click('#machinePeek');assert.match(await t.text('#machineAside'),/Choisissez une ligne du tableau/);
  await row(2).locator('td').nth(4).click();assert.equal(await title(page),'AAP000081');assert.equal(await t.on(),'Postes');
  assert.equal(await page.getAttribute('#machineSelected','data-count'),'0','Montrer ne coche pas');
  await row(1).locator('td').nth(4).dblclick();assert.equal(await t.on(),'Accueil');assert.equal(await page.inputValue('#target'),'aap000041.exemple.invalid');
  await page.evaluate(()=>show('Postes'));await row(0).locator('.pc-name').click();assert.equal(await t.on(),'Accueil');assert.equal(await page.inputValue('#target'),'aap000001.exemple.invalid');
  await page.evaluate(()=>show('Postes'));await row(3).locator('td').nth(4).click();await t.click('#machineAsideOpen');assert.equal(await page.inputValue('#target'),'aap000121.exemple.invalid');
  await page.evaluate(()=>show('Postes'));await page.locator('#machineAside [data-part=close]').click();
  await row(4).locator('td').nth(4).click();assert.equal(await t.on(),'Accueil');await t.end()
 },

 // Ce qui s’affiche : valeurs du relevé, absentes, douteuses, et rien d’inventé.
 async contenu(browser){
  const t=await start(browser,{hosts,page:'Postes',viewport:view}),{page}=t;await t.click('#machinePeek');
  const see=async h=>{await only(page,'nom:'+h.name);await page.focus('#machineQuery');await page.keyboard.press('ArrowDown');assert.equal(await title(page),h.name);return facts(page)};
  const plain=hosts.find(h=>h.status==='ERROR'&&h.reachable==='OK'&&h.version&&h.inventory&&!h.siteIssue),f=await see(plain);
  assert.equal(f.Connexion,'Joignable');assert.match(f['Dernier contact'],/^\d\d\/\d\d\/\d{4} \d\d:\d\d · /);assert.match(f['État WAPT'],/Erreur.*Le détail des paquets est dans la fiche\./);
  assert.equal(f.Utilisateur,plain.user);assert.equal(f.Système,plain.os);assert.match(f.Site,new RegExp('^'+plain.businessSite+' · Lieu '+plain.businessSite));assert.match(f['Adresse IP'],new RegExp('^'+plain.ip.replaceAll('.','\\.')));assert.equal(f.UUID,plain.uuid);
  const bare=await see(hosts.find(h=>!h.inventory&&!h.reachable));assert.equal(bare.Connexion,'Inconnue');assert.match(bare.Inventaire,/^– /);
  const old=await see(hosts.find(h=>h.version==='2.5.5.15697'));assert.match(old.Agent,/En retard sur 2\.6\.1 · Version du serveur WAPT\./);
  const clash=await see(hosts.find((h,i)=>i%61===8));assert.match(clash.Utilisateur,/Aussi vu : .*Comptes différents selon le relevé\./);
  const odd=await see(hosts.find((h,i)=>i%97===13&&h.reachable));assert.match(odd['Adresse IP'],/Hors du réseau habituel du site, \d+\.\d+\.\d+/);
  const gap=await see(hosts.find(h=>h.siteIssue));assert(gap.Site.length>10);
  // Le relevé étendu n’a pas été lu : ses lignes n’existent pas, plutôt que d’afficher un zéro.
  assert(!('Disque système' in f)&&!('Redémarrage' in f));
  await page.evaluate(()=>{const G=2**30;window.wxEtendu={at:'2026-10-12T08:15:00',data:()=>({drives:[{name:'D:',size:9*G,free:G},{name:'C:',size:200*G,free:5*G}],boot:'2026-10-01T07:00:00',pending:['Windows Update']})};dispatchEvent(new Event('wxExtended'))});
  const more=await see(plain);assert.match(more['Disque système'],/^5\s?Gio libres sur 200\s?Gio Relevé étendu du 12\/10\/2026 08:15/);assert.match(more.Redémarrage,/^Attendu Windows Update/);assert.match(more.Démarré,/^01\/10\/2026 07:00/);
  // Masquées dans le tableau, les données personnelles le restent ici.
  await t.click('#machineMask');const hidden=await facts(page);assert.deepEqual([hidden.Utilisateur,hidden['Adresse IP']],['Masqué','Masqué']);
  const text=await page.locator('#machineAside').evaluate(n=>n.outerHTML);assert(!text.includes(plain.ip)&&!text.includes(plain.user.split('\\')[1]),'Ni affiché ni caché dans la page');
  // Déconnexion : le volet se vide avec le relevé.
  await t.click('#apiOpen');await t.click('#apiLogout');await page.waitForFunction(()=>!wxSource.current());
  assert(!(await page.locator('#machineAside').evaluate(n=>n.textContent)).includes(plain.name));await t.end()
 },

 // Largeur au clavier et à la souris, retenue. Petite fenêtre : replié, puis par-dessus la liste. Fonction coupée.
 async taille(browser){
  const t=await start(browser,{hosts:hosts.slice(0,200),page:'Postes',viewport:view}),{page}=t,width=async p=>Math.round((await p.locator('#machineAside').boundingBox()).width);
  await t.click('#machinePeek');assert.equal(await width(page),320);
  await page.focus('#machineAside .pa-grip');for(let i=0;i<3;i++)await page.keyboard.press('ArrowLeft');assert.equal(await width(page),368);assert.equal(await page.getAttribute('#machineAside .pa-grip','aria-valuenow'),'368');
  const g=await page.locator('#machineAside .pa-grip').boundingBox();await page.mouse.move(g.x+4,g.y+90);await page.mouse.down();await page.mouse.move(g.x-56,g.y+90,{steps:4});await page.mouse.up();assert.equal(await width(page),428);
  await page.mouse.move(g.x-56,g.y+90);await page.mouse.down();await page.mouse.move(2,g.y+90,{steps:4});await page.mouse.up();
  const room=await page.evaluate(()=>document.querySelector('#machines .pc-split').clientWidth);assert.equal(await width(page),room-400,'Le tableau garde sa place');
  await page.waitForFunction(w=>natif.calls.filter(q=>q.action==='SaveStyle').at(-1)?.style.tables?.machine?.aside?.width===w,room-400);
  const style=await page.evaluate(()=>natif.calls.filter(q=>q.action==='SaveStyle').at(-1).style);assert.deepEqual(style.tables.machine.aside,{width:room-400,open:true});assert.doesNotMatch(JSON.stringify(style.tables),/exemple|\d+\.\d+\.\d+/i);
  await page.locator('#machineAside .pa-grip').dblclick();assert.equal(await width(page),320);await t.end();
  const again=await start(browser,{hosts:hosts.slice(0,200),page:'Postes',viewport:view,style:{tables:{machine:{aside:{width:460,open:true}}}}}),b=again.page;
  assert.equal(await width(b),460,'Ouvert et à sa largeur au lancement suivant');
  // La fenêtre rétrécit : le volet se replie sans oublier. À la demande il passe devant, sans pousser le tableau.
  const table=()=>b.evaluate(()=>Math.round(document.getElementById('machineHolder').getBoundingClientRect().width));
  await b.setViewportSize({width:900,height:600});await b.locator('#machineAside').waitFor({state:'hidden'});const full=await table();
  await b.focus('#machineHolder');await b.keyboard.press('ArrowDown');await b.keyboard.press('ArrowRight');await b.locator('#machineAside[data-over]').waitFor();
  assert.equal(await table(),full);const box=await b.locator('#machineAside').boundingBox();assert(box.x>=0&&box.x+box.width<=900&&box.y+box.height<=600);await again.shot('Apercu-900');
  // Le tableau dépasse du bas de l’écran : la page a suivi, la ligne parcourue et le volet se voient en entier.
  const seen=()=>b.evaluate(()=>{const m=document.getElementById('main').getBoundingClientRect();return ['#machineTable tr.tw-active','#machineAside'].map(q=>{const r=document.querySelector(q).getBoundingClientRect();return r.height>0&&r.top>=m.top-1&&r.bottom<=m.bottom+1})});
  assert.deepEqual(await seen(),[true,true]);for(let i=0;i<9;i++)await b.keyboard.press('ArrowDown');assert.deepEqual(await seen(),[true,true]);
  await b.keyboard.press('Escape');assert(await b.locator('#machineAside').isHidden());await b.setViewportSize(view);await b.locator('#machineAside').waitFor();assert.equal(await width(b),460);
  // Coupée, elle disparaît avec son bouton, son raccourci et sa place.
  await b.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['hostPreview']}})));await b.locator('#machineAside').waitFor({state:'hidden'});assert(await b.locator('#machinePeek').isHidden());
  await b.focus('#machineHolder');await b.keyboard.press('ArrowDown');await b.keyboard.press('ArrowRight');assert(await b.locator('#machineAside').isHidden());await again.end()
 },

 // Le volet ouvre le menu du clic droit pour le poste qu’il montre. Rien ne quitte la liste, ni la souris ni le clavier.
 async outils(browser){
  const t=await start(browser,{hosts:hosts.slice(0,200),page:'Postes',viewport:view}),{page}=t,menu=page.locator('#wxMenu'),orders=()=>menu.locator('[data-command]').evaluateAll(l=>l.map(b=>b.dataset.command));
  const row=page.locator('#machineTable tbody tr.cx-host',{hasText:'AAP000041'}),tools=page.getByRole('button',{name:'Outils de AAP000041'});
  await row.click({button:'right'});const usual=await orders();assert(usual.length>10);await page.keyboard.press('Escape');
  // Un geste choisi au clavier rend la main à la ligne : les flèches continuent d’où l’on était.
  // La page est inerte le temps de la copie : le curseur revient avec la réponse.
  const back=()=>page.waitForFunction(()=>!locked()&&document.activeElement!==document.body);
  await row.focus();await page.keyboard.press('Shift+F10');await menu.locator('[data-command=copy]').focus();await page.keyboard.press('Enter');
  await back();assert.equal(await active(page),'AAP000041');await page.keyboard.press('ArrowRight');assert.equal(await title(page),'AAP000041');
  await tools.click();assert.deepEqual(await orders(),usual);assert.match(await menu.innerText(),/^aap000041\.exemple\.invalid/);
  const at=await menu.boundingBox();assert(at.x>=0&&at.x+at.width<=view.width&&at.y>=0&&at.y+at.height<=view.height);
  // Échap ferme le menu seul, le bouton garde la main. Le geste vise le poste montré.
  await page.keyboard.press('Escape');assert(await menu.isHidden());assert.equal(await title(page),'AAP000041');assert.equal(await active(page),'machineAsideTools');
  await page.keyboard.press('Enter');await menu.locator('[data-command=copy]').click();await back();assert.equal((await t.calls('Copy')).at(-1).text,'aap000041.exemple.invalid');assert.equal(await active(page),'machineAsideTools');
  assert.equal(await t.on(),'Postes');assert.equal(await page.getAttribute('#machineSelected','data-count'),'0');
  await t.click('#machineAsideReference');assert.equal((await t.calls('Copy')).at(-1).text,await page.evaluate(()=>wxReference.text(wxSource.current().hosts.find(h=>h.name==='AAP000041'))));
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['context']}})));assert.equal(await tools.count(),0);assert(await page.locator('#machineAsideOpen').isVisible());await t.end()
 },

 // « Nom · UUID · Site AA ». Un identifiant absent ou partagé ne se présente jamais comme sûr.
 async reference(browser){
  const t=await start(browser,{hosts,page:'Postes',viewport:view}),{page}=t,copied=async()=>(await t.calls('Copy')).at(-1).text;
  // La réponse du presse-papiers arrive après la demande : attendre le message, pas la demande.
  const said=text=>page.waitForFunction(v=>document.getElementById('status').textContent.replace(/\s+/g,' ').trim()===v,text);
  const plain=hosts[0],bare=hosts.find(h=>!h.uuid),twin=hosts.find((h,i)=>i%997===200),line=(h,id)=>[h.name,id,'Site '+h.businessSite].join(' · ');
  assert.deepEqual(await page.evaluate(l=>l.map(n=>wxReference.text(wxSource.current().hosts.find(h=>h.name===n))),[plain.name,bare.name,twin.name]),[line(plain,plain.uuid),line(bare,'UUID à vérifier'),line(twin,'UUID à vérifier')]);
  // Menu de la ligne, volet, puis fiche : le même texte, sans adresse, compte ni annuaire.
  await page.locator('#machineTable tbody tr.cx-host').first().click({button:'right'});await t.click('#wxMenu [data-command=reference]');await page.waitForFunction(()=>natif.calls.some(q=>q.action==='Copy'));
  assert.equal(await copied(),line(plain,plain.uuid));await said('Référence copiée.');
  for(const secret of [plain.ip,plain.user,'OU=','DC='])assert(!(await copied()).includes(secret));
  await t.click('#machinePeek');await only(page,'nom:'+twin.name);await page.focus('#machineQuery');await page.keyboard.press('ArrowDown');await t.click('#machineAsideReference');
  await page.waitForFunction(()=>natif.calls.filter(q=>q.action==='Copy').length===2);assert.equal(await copied(),line(twin,'UUID à vérifier'));await said('Référence copiée. UUID à vérifier.');assert.equal(await t.kind(),'warn');
  await t.click('#machineReset');await page.locator('#machineTable tbody .pc-name').first().click();await t.click('#hostReference');
  await page.waitForFunction(()=>natif.calls.filter(q=>q.action==='Copy').length===3);assert.equal(await copied(),line(plain,plain.uuid));await said('Référence copiée.');
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['hostReference']}})));assert(await page.locator('#hostReference').isHidden());
  await page.evaluate(()=>show('Postes'));assert(await page.locator('#machineAsideReference').isHidden());assert.equal(await page.evaluate(()=>wxGestes.of('host',wxSource.current().hosts[0]).some(g=>g.id==='reference')),false);
  await page.evaluate(()=>wxReference.copy(wxSource.current().hosts[0]));assert.equal((await t.calls('Copy')).length,3,'Coupée, elle ne copie plus par aucun chemin');await t.end()
 }
};
(async()=>{
 const only=process.argv.slice(2),browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{for(const [name,run] of Object.entries(scenarios))if(!only.length||only.includes(name))try{await run(browser)}catch(e){process.exitCode=1;console.error(name+' · '+e.stack)}}finally{await browser.close()}
 if(!process.exitCode)console.log('Aperçu de Postes vérifié · clavier, souris, lecture en cours, valeurs absentes ou masquées, largeur retenue, petite fenêtre, référence et fonction coupée sur 2 844 postes fictifs.')
})().catch(e=>{console.error(e);process.exitCode=1});
