'use strict';
// Relevé étendu et analyses du parc : lecture sur demande, champs absents, refus, parc changé, listes à
// ouvrir et nombres comparés à un calcul refait ici sur les mêmes fiches fictives.
const {chromium}=require('playwright');
const assert=require('node:assert/strict');
const {start}=require('./natif-lectures.js'),{parc,etendu}=require('./parc-postes.js');
const DAY=86400000,GIB=2**30,NOW=new Date('2026-10-12T08:00:00').getTime(),hosts=parc(900,NOW),found=etendu(hosts,NOW),wide=new Map(found.rows.map(r=>[r.uuid,r]));
const view={width:1366,height:768},digits=s=>s.replace(/[^\d–]/g,''),of=h=>wide.get(h.uuid)||null,after=(raw,days)=>!!raw&&NOW+1000-new Date(raw)>days*DAY;
const drive=w=>w?.drives.find(d=>d.name==='C:'),oldest=w=>w&&Math.min(...[w.bios,w.osInstalled].filter(Boolean).map(t=>Date.parse(t)));
// Règles écrites à la main, sans les modules de la page.
const rules={
 disque:h=>{const d=drive(of(h));return !!d&&(d.free<10*GIB||d.free/d.size<.1)},memoire:h=>!!of(h)?.memory&&of(h).memory<7*GIB,
 age:h=>{const t=oldest(of(h));return Number.isFinite(t)&&NOW-t>=5*365.25*DAY},'demarrage-30j':h=>after(of(h)?.boot,30),'demarrage-15j':h=>after(of(h)?.boot,15),'demarrage-60j':h=>after(of(h)?.boot,60),
 windowsupdate:h=>!!of(h)?.pending?.includes('Windows Update'),redemarrage:h=>!!of(h)?.pending?.length,
 'support-depasse':h=>/19045/.test(of(h)?.osVersion),'support-30j':h=>/22631/.test(of(h)?.osVersion),agent:h=>h.version==='2.5.5.15697'
};
const count=page=>page.getAttribute('#machineCount','data-count').then(Number);
const open=(browser,o={})=>start(browser,{hosts,page:'Postes',viewport:view,serverVersion:'2.6.1',clock:true,...o});
const calls=t=>t.calls('extended').then(l=>l.length);
const lire=async(t,data=found,extra={})=>{
 await t.page.evaluate(()=>wxEtendu.ask());await t.waiting('extended');
 const revision=await t.page.evaluate(()=>wxSource.current().revision);
 await t.answer('extended',{revision,warning:'',extended:data,...extra});await t.page.clock.runFor(900)
};
// L’explorateur de l’écran Analyse demande sa vue à Rust à chaque ouverture.
const analyse=async(t,id)=>{await t.page.evaluate(id=>{id?wxBilans.open(id):show('Analyse')},id);await t.answer('Studio',{html:'<p>Explorateur</p>'})};
const line=(page,bilan,text)=>page.locator('#bilans [data-bilan='+bilan+'] .bl-line').filter({hasText:text});
const scenarios={
 // Rien ne part tout seul. Le bouton interroge une fois, date ce qu’il rapporte et remplit les colonnes.
 async lecture(browser){
  const t=await open(browser),{page}=t,button=page.locator('#machines .wx-extended button'),note=page.locator('#machines .wx-extended small');
  await page.clock.runFor(900);assert.equal(await calls(t),0);assert.equal(await note.innerText(),'Non lu');
  assert.equal(await t.text('#machineLayout'),'Colonnes · 13 sur 32','Aucune colonne étendue n’apparaît d’elle-même');
  await t.click('#machineLayout');await page.getByRole('button',{name:'Matériel',exact:true}).click();await t.click('#machineLayout');
  const cell=(row,key)=>page.evaluate(([row,key])=>{const i=[...document.querySelectorAll('#machineTable thead th')].findIndex(n=>n.dataset.column===key);return document.querySelectorAll('#machineTable tbody tr:not(.tw-space)')[row].children[i].textContent.trim()},[row,key]);
  assert.deepEqual([await cell(0,'memory'),await cell(0,'serial'),await cell(0,'disk')],['–','–','–']);
  assert.match(await page.locator('#machineTable tbody td').filter({hasText:'–'}).first().getAttribute('title'),/Relevé étendu non lu/);
  // Une recherche qui en a besoin propose la lecture, sans vider la liste en silence.
  await page.fill('#machineQuery','memoire:<8go');assert.match(await t.text('#machineQueryHint'),/n’a pas été lu/);assert.equal(await calls(t),0);
  await page.locator('#machineReadExtended').click();assert.equal(await calls(t),1);assert(await button.isDisabled());assert.equal(await note.innerText(),'Lecture en cours…');
  assert.equal(await page.evaluate(()=>locked()),false,'La lecture n’arrête rien d’autre');assert.equal(await page.evaluate(()=>wxEtendu.ask()),false,'Pas de seconde lecture en parallèle');
  await t.answer('extended',{revision:1,warning:'',extended:found});await page.clock.runFor(900);
  assert.equal(await count(page),hosts.filter(h=>of(h)?.memory&&of(h).memory<8*GIB).length);
  assert.match(await note.innerText(),new RegExp('^12/10/2026 08:00 · '+found.matched+' sur 900 postes$'));assert.equal(await button.getAttribute('aria-label'),'Relire le relevé étendu');
  await page.fill('#machineQuery','');
  const name=hosts.map(h=>h.name).sort()[0],own=of(hosts.find(h=>h.name===name));
  assert.deepEqual([await cell(0,'serial'),await cell(0,'cpu')],[own.serial,own.cpu]);assert.match(await cell(0,'memory'),/^[\d,]+ Gio$/);assert.match(await cell(0,'disk'),/ Gio sur \d+ Gio$/);
  // Tri : une mesure absente reste en fin de liste dans les deux sens. Entonnoir : des comparaisons, pas des bouts de texte.
  for(let i=0;i<2;i++){await page.getByRole('button',{name:'Trier par Mémoire'}).click();assert.notEqual(await cell(0,'memory'),'–')}
  await page.locator('#machineTable .pc-funnel[data-column=memory]').click();assert(await page.locator('#machineColumnValues').isHidden());
  await page.fill('#machineValue1','8');assert.match(await t.text('#machineColumnCount'),new RegExp('^'+hosts.filter(h=>of(h)?.memory&&of(h).memory<8*GIB).length+' / 900'));await t.shot('Etendu-entonnoir');await page.keyboard.press('Enter');
  assert.equal(await page.inputValue('#machineQuery'),'memoire:<8');assert.equal(await count(page),hosts.filter(h=>of(h)?.memory&&of(h).memory<8*GIB).length);
  await page.fill('#machineQuery','');await page.locator('#machineTable .pc-funnel[data-column=boot]').click();await page.locator('#machineColumnValues').click();await page.keyboard.press('Escape');
  await page.fill('#machineQuery','serie:"'+own.serial+'"');assert.equal(await count(page),1);await page.fill('#machineQuery','memoire:[absent]');
  assert.equal(await count(page),hosts.filter(h=>!of(h)?.memory).length,'Sans mesure : jamais faible, jamais suffisant');
  await page.fill('#machineQuery','');await t.shot('Etendu-postes');await t.end()
 },
 // Refus, avertissement, parc changé, déconnexion : jamais une vieille mesure sur un autre relevé.
 async refus(browser){
  const t=await open(browser),{page}=t,note=page.locator('#machines .wx-extended small');
  await page.evaluate(()=>wxEtendu.ask());await t.answer('extended',{error:'WAPT a refusé la lecture.',closed:false});await page.clock.runFor(200);
  assert.equal(await note.innerText(),'Non lu. WAPT a refusé la lecture.');assert.equal(await page.evaluate(()=>wxEtendu.at),null);assert(await page.locator('#machines .wx-extended button').isEnabled());
  await lire(t,{...found,rows:found.rows.map(r=>({...r,bios:'',osInstalled:'',pending:null}))},{warning:'WAPT a refusé les colonnes détaillées.'});
  assert.match(await page.locator('#machines .wx-extended button').getAttribute('title'),/a refusé les colonnes détaillées/);
  await page.fill('#machineQuery','redemarrage:[windowsupdate]');assert.match(await t.text('#machineQueryHint'),/ne donne pas cette information/,'Champ que personne ne transmet : rien n’est classé');
  await page.fill('#machineQuery','disque:[plein]');assert.equal(await count(page),hosts.filter(rules.disque).length);
  // Une réponse d’un autre relevé est écartée.
  await page.evaluate(()=>wxEtendu.ask());await t.answer('extended',{revision:99,extended:found});assert.match(await note.innerText(),/ne correspond pas au parc affiché/);
  await t.click('#machineRefresh');await t.answer('hosts',{ready:true,count:900,stamp:'12/10/2026 09:00:00'});await page.clock.runFor(900);await t.apply(900);
  assert.equal(await page.evaluate(()=>wxEtendu.at),null,'Un nouveau relevé efface les mesures de l’ancien');assert.equal(await note.innerText(),'Non lu');assert.equal(await calls(t),3,'Aucune relecture sans demande');
  await lire(t);assert(await page.evaluate(()=>wxEtendu.at>0));await page.evaluate(()=>window.dispatchEvent(new CustomEvent('wxClear')));assert.equal(await page.evaluate(()=>wxEtendu.at),null);
  await t.end();
  const off=await open(browser,{style:{disabled:['extended','analyses']}});
  assert(await off.page.locator('#machines .wx-extended').isHidden());assert.equal(await off.page.evaluate(()=>wxEtendu.ask()),false);assert.equal(await calls(off),0);
  assert.equal(await off.page.evaluate(()=>wxBilans.open('agents')),false);assert(await off.page.locator('#machineBilans').isHidden());await off.end()
 },
 // Ce qui tromperait un technicien : lecture jamais partie, date perdue, zéro à la place d’un inconnu.
 async confiance(browser){
  const t=await open(browser),{page}=t,button=page.locator('#machines .wx-extended button'),note=page.locator('#machines .wx-extended small');await lire(t);
  // Relecture ratée : les mesures restent, leur date aussi.
  await page.evaluate(()=>wxEtendu.ask());await t.answer('extended',{error:'WAPT a refusé la lecture.',closed:false});
  assert.match(await note.innerText(),/^12\/10\/2026 08:00 · .* · Relecture échouée\. WAPT a refusé la lecture\.$/);assert(await page.evaluate(()=>wxEtendu.at>0));
  // Tri : la flèche ne coupe pas le titre d’une colonne étroite.
  await t.click('#machineLayout');await page.getByRole('button',{name:'Matériel',exact:true}).click();await t.click('#machineLayout');
  for(const name of ['Mémoire','Âge estimé','N° de série','Dernier démarrage']){
   await page.getByRole('button',{name:'Trier par '+name,exact:true}).click();
   assert.deepEqual(await page.locator('#machineTable thead th[data-column] span').evaluateAll(l=>l.filter(n=>n.clientWidth&&n.scrollWidth>n.clientWidth+1).map(n=>n.textContent)),[],name)
  }
  // Champ que personne ne donne, ou relevé non lu : « – » dans chaque tranche, jamais 0.
  const table=()=>page.locator('#bilansDetail tbody tr:not(.tw-space)').evaluateAll(l=>l.map(r=>[...r.children].map(c=>c.textContent.trim())));
  const blank=async(cuts,site)=>{
   await analyse(t,'materiel');for(const cut of cuts){await page.locator('#bilans [data-bilan=materiel] select').selectOption(cut);const l=await table();assert.deepEqual([...new Set(l.slice(0,-1).map(r=>r[1]))],['–'],cut);assert.deepEqual([l.at(-1)[0],Number(digits(l.at(-1)[1]))],['Inconnu',900],cut)}
   await page.locator('#bilans [data-bilan=materiel] select').selectOption('model');assert((await table()).every(r=>r.at(-1)==='–'),'Disque non mesuré : pas « 0 presque plein »');
   await analyse(t,'redemarrages');assert.deepEqual([...new Set((await table()).map(r=>r.slice(2).join()))],[site])
  };
  await lire(t,{...found,rows:found.rows.map(r=>({...r,bios:'',osInstalled:'',boot:'',drives:[],pending:null}))});await blank(['age','disk'],'–,–,–,–');
  await page.evaluate(()=>wxEtendu.clear());await blank(['age','memory','disk'],'–,–,–,–');
  // Un redémarrage attendu se compte avec ceux dont personne ne sait rien.
  await lire(t);assert.equal(Number(digits(await line(page,'redemarrages','Attente de redémarrage inconnue').locator('b').innerText())),hosts.filter(h=>!of(h)?.pending).length);
  assert.match(await page.locator('#bilans [data-bilan=agents]').innerText(),/tous les agents 2\.6\.1 sont dits à jour/,'Référence sans numéro complet');
  // Le parc se relit pendant qu’on lit le détail : tri et clavier restent en place.
  await analyse(t,'materiel');await page.locator('#bilansDetail').getByRole('button',{name:/Trier par Mémoire/}).click();await page.locator('#bilansDetail .tw-holder').focus();await page.keyboard.press('ArrowDown');
  await page.evaluate(()=>window.dispatchEvent(new Event('wxSitesChanged')));await page.clock.runFor(100);
  assert.deepEqual(await page.evaluate(()=>[document.querySelector('#bilansDetail th[aria-sort]')?.dataset.column,!!document.activeElement.closest('#bilansDetail .tw')]),['memory',true]);
  await page.keyboard.press('ArrowDown');await page.keyboard.press('Enter');assert.equal(await t.on(),'Postes');assert.equal(await count(page),180);
  // Session fermée : la fenêtre de connexion s’ouvre. Annulée, rien n’est parti et le bouton reste utilisable.
  await page.evaluate(()=>wxEtendu.ask());await t.answer('extended',{closed:true,cause:'session',error:'Session WAPT expirée (HTTP 401).',stale:{stamp:'12/10/2026 08:00:00',reason:'Session WAPT expirée.',open:false,cause:'session'}});
  const sent=await calls(t);await button.click();await page.locator('#apiDialog[open]').waitFor();await page.keyboard.press('Escape');await page.locator('#apiDialog').waitFor({state:'hidden'});
  assert.deepEqual([await calls(t),await page.evaluate(()=>wxEtendu.reading),await button.isEnabled()],[sent,false,true]);await t.end();
  // Écran Analyse coupé : aucun bouton ni entrée qui mène à un refus. Vues coupées : « Analyses » reste.
  const off=await open(browser,{style:{disabled:['Analyse']}});assert(await off.page.locator('#machineBilans').isHidden());assert.deepEqual(await off.page.evaluate(()=>wxBilans.list()),[]);await off.end();
  const bare=await open(browser,{style:{disabled:['hostViews','hostFollow']}});assert(await bare.page.locator('#machineBilans').isVisible());await bare.end()
 },
 // Raccourcis de Postes : même nombre que le calcul fait ici, et rien de coché.
 async listes(browser){
  const t=await open(browser),{page}=t;await lire(t);
  for(const [id,rule] of Object.entries(rules)){
   const n=hosts.filter(rule).length;assert(n>0,id);assert.equal(await page.evaluate(id=>wxVues.open('livree:'+id),id),true,id);await page.clock.runFor(50);
   assert.equal(await count(page),n,id);
   const used={agent:'version',disque:'used-disk',memoire:'used-memory',age:'used-age',redemarrage:'used-pending',windowsupdate:'used-pending'}[id]||(id.startsWith('support')?'used-support':'used-boot');
   assert.equal(await page.locator('#machineTable thead th[data-column='+used+']').count(),1,id+' : la mesure utilisée se lit dans la liste');
   assert.deepEqual(new Set(await page.evaluate(()=>wxPostes.visible().map(h=>h.uuid))),new Set(hosts.filter(rule).map(h=>h.uuid)),id)
  }
  assert.equal(await page.evaluate(()=>wxPostes.checked()),0);await page.fill('#machineQuery','');assert.equal(await page.locator('#machineTable thead th[data-column^=used]').count(),0);
  // Une pastille à seuils : changer le seuil d’une vue en place change la liste.
  await page.evaluate(()=>wxVues.open('livree:demarrage-15j'));await page.clock.runFor(900);
  const chip=page.locator('#machineChips [data-view^="livree:demarrage"]');assert.equal(await chip.count(),1);await chip.locator('select').selectOption('demarrage-60j');
  assert.equal(await count(page),hosts.filter(rules['demarrage-60j']).length);assert.equal(await page.inputValue('#machineQuery'),'demarrage:>60j');
  // Tri par fin de support : la plus proche d’abord, une échéance inconnue jamais devant.
  await page.fill('#machineQuery','');await t.click('#machineLayout');await page.getByRole('button',{name:'Windows',exact:true}).click();await t.click('#machineLayout');
  await page.getByRole('button',{name:'Trier par Fin de support',exact:true}).click();
  const order=await page.evaluate(()=>wxPostes.visible().map(h=>wxPostes.screen.champs.support(wxPostes.screen.rows().find(r=>r.host===h)).known)),cut=order.indexOf(false);
  assert(cut>0&&!order.slice(cut).includes(true),'Inconnues en fin de tri');await page.fill('#machineQuery','demarrage:>60j');
  await t.shot('Etendu-raccourcis');
  // Sans version de référence, personne n’est en retard. Le dépôt en donne une plus sûre que le serveur.
  const agent=()=>page.evaluate(()=>[wxParc.reference(),wxParc.read('agent:[retard]').rows?.length??null]);
  assert.deepEqual((await agent())[0].source,'Version du serveur WAPT');
  // La mémorisation de la vue peut encore occuper la file exclusive.
  await page.waitForFunction(()=>pending!=='SaveViews');
  assert.equal(await page.evaluate(()=>wxSource.catalog(()=>{})),true,'Lecture du catalogue acceptée');
  await t.answer('catalog',{stamp:'12/10/2026 08:05:00',packages:[{name:'tis-waptupgrade',version:'2.6.1.17765-12'},{name:'tis-waptupgrade',version:'2.6.0.9-1'},{name:'demo-waptupgrade-extra',version:'9.9.9.9'},{name:'demo-outil',version:'99.0'}]});
  const [ref,late]=await agent();assert.deepEqual([ref.version,ref.source,ref.at],['2.6.1.17765','Dépôt WAPT · paquet tis-waptupgrade','12/10/2026 08:05:00']);assert.equal(late,hosts.filter(h=>h.version).length);
  await t.end();
  // Trois versions autour de la référence : plus ancienne, égale, plus récente. Seule la première est à mettre à jour.
  const three=hosts.slice(0,60).map((h,i)=>({...h,version:['2.5.5.15697','2.6.1.17705','2.7.0.18000',''][i%4]})),mix=await open(browser,{hosts:three,serverVersion:'2.6.1.17705'});
  await mix.page.evaluate(()=>wxVues.open('livree:agent'));assert.equal(await count(mix.page),15);assert.equal(await mix.page.locator('#machineViewNote').getAttribute('title'),'Référence 2.6.1.17705 · Version du serveur WAPT · '+await mix.page.evaluate(()=>wxSource.current().stamp));
  assert.deepEqual([...new Set(await mix.page.evaluate(()=>wxPostes.visible().map(h=>h.version)))],['2.5.5.15697']);
  await analyse(mix,'agents');assert.deepEqual(await mix.page.locator('#bilansDetail tbody tr:not(.tw-space)').evaluateAll(l=>l.map(r=>[...r.children].map(c=>c.textContent.trim()))),
   [['2.7.0.18000','15','Plus récente'],['2.6.1.17705','15','À jour'],['2.5.5.15697','15','À mettre à jour'],['Non communiquée','15','–']]);await mix.shot('Analyses-agents');await mix.end();
  const none=await open(browser,{serverVersion:'inconnue'});assert.deepEqual(await none.page.evaluate(()=>[wxParc.reference().version,wxParc.read('agent:[retard]').rows]),['',null]);
  await none.page.fill('#machineQuery','agent:[retard]');assert.match(await none.text('#machineQueryHint'),/Aucune version de référence/);await none.end()
 },
 // Écran Analyse : six cartes, chaque nombre ouvre exactement ces postes.
 async analyses(browser){
  const t=await open(browser),{page}=t;
  await t.click('#machineBilans');await t.answer('Studio',{html:'<p>Explorateur</p>'});assert.equal(await t.on(),'Analyse');assert.equal(await page.locator('#bilans .bl-card').count(),6);assert(await page.locator('#bilansDetail').isVisible(),'Postes ouvre les silencieux par site');
  for(const text of ['Disque','Mémoire','Âge estimé'])assert.equal(digits(await line(page,'materiel',text).locator('b').innerText()),'–',text+' : inconnu tant que rien n’est lu');
  assert.equal(await line(page,'materiel','Batterie').locator('b').innerText(),'–');assert.equal(await calls(t),0);
  await lire(t);
  const expected={agents:{'À mettre à jour':rules.agent},support:{'Dépassée':rules['support-depasse'],'Dans 30 jours':rules['support-30j']},materiel:{Disque:rules.disque,'Mémoire':rules.memoire,'Âge estimé':rules.age},
   redemarrages:{'plus de 15 jours':rules['demarrage-15j'],'plus de 30 jours':rules['demarrage-30j'],'plus de 60 jours':rules['demarrage-60j'],'Windows Update':rules.windowsupdate,'Date inconnue':h=>!of(h)?.boot}};
  for(const [id,list] of Object.entries(expected))for(const [text,rule] of Object.entries(list)){
   await analyse(t);const n=hosts.filter(rule).length;assert.equal(Number(digits(await line(page,id,text).locator('b').innerText())),n,id+' '+text);
   await line(page,id,text).click();assert.deepEqual([await t.on(),await count(page),await page.evaluate(()=>wxPostes.checked())],['Postes',n,0],id+' '+text)
  }
  // Silencieux par site : effectif, nombre au-delà du seuil et inconnus côte à côte, jamais un pourcentage.
  await analyse(t);const table=()=>page.locator('#bilansDetail tbody tr:not(.tw-space)').evaluateAll(l=>l.map(r=>[...r.children].map(c=>c.textContent.trim())));
  const card=page.locator('#bilans [data-bilan=silencieux]');await card.locator('select').selectOption('60');
  assert.doesNotMatch(await page.locator('#bilansDetail').innerText(),/%/);
  const late=(h,d)=>NOW-Date.parse(h.contact)>d*DAY,rows=await table();assert(rows.length>5);
  for(const [site,all,over] of rows){const mine=hosts.filter(h=>h.businessSite===site);assert.deepEqual([Number(all),Number(over)],[mine.length,mine.filter(h=>late(h,60)).length],site)}
  await t.shot('Analyses-silencieux');
  const [site,,n]=rows[0];assert(Number(n)>0);await page.locator('#bilansDetail tbody tr:not(.tw-space)').first().click();
  assert.deepEqual([await t.on(),await count(page),await page.inputValue('#machineQuery'),await page.evaluate(()=>wxPostes.checked())],['Postes',Number(n),'site:'+site+' contact:>60j',0].map((v,i)=>i===2?'site:"'+site+'" contact:>60j':v));
  // Répartitions : le total des lignes est le parc entier, les inconnus ont la leur.
  await analyse(t,'materiel');
  for(const cut of ['model','age','memory','disk']){
   await page.locator('#bilans [data-bilan=materiel] select').selectOption(cut);const list=await table();assert.equal(list.reduce((s,r)=>s+Number(digits(r[1])),0),900,cut);
   if(cut!=='model')assert.equal(Number(digits(list.at(-1)[1])),{age:hosts.filter(h=>!Number.isFinite(oldest(of(h)))).length,memory:hosts.filter(h=>!of(h)?.memory).length,disk:hosts.filter(h=>!drive(of(h))).length}[cut],cut+' : inconnus')
  }
  await page.locator('#bilans [data-bilan=materiel] select').selectOption('model');await t.shot('Analyses-materiel');
  await page.locator('#bilansDetail tbody tr:not(.tw-space)').first().click();assert.equal(await count(page),180);
  await analyse(t,'support');assert((await table()).some(r=>/99999/.test(r.join(' '))&&/Inconnue/.test(r.join(' '))),'Version absente de la table : inconnue, avec sa raison');await t.shot('Analyses-support');
  await t.click('#bilansExport');const [csv]=await t.calls('ExportTable');assert.deepEqual(csv.columns,['Version de Windows','Édition','Fin de support','Échéance','Postes','Remarque']);assert(csv.rows.length>4);await t.answer('ExportTable',{message:'Fichier enregistré.'});
  // Ctrl + K mène au même sujet.
  await page.keyboard.press('Control+k');await page.fill('#quickInput','silencieux');await page.locator('#quickRows button').filter({hasText:'Silencieux par site'}).click();await t.answer('Studio',{html:'<p>Explorateur</p>'});
  assert.equal(await page.locator('#bilansDetail').getAttribute('aria-label'),'Silencieux par site');
  // Lots et envois : aucune demande au serveur, hors la seule lecture demandée.
  assert.deepEqual(await page.evaluate(()=>[...new Set(natif.calls.filter(q=>!['Init','SaveStyle','LastView','SaveViews','Taskbar','Zoom','Studio','ExportTable'].includes(q.action)).map(q=>q.action+'.'+(q.op||'')))].sort()),['Api.connect','Api.extended','Api.probe']);
  await t.end()
 },
 // Supervision : les mêmes nombres, la même recherche ouverte.
 async supervision(browser){
  const t=await open(browser),{page}=t;await page.evaluate(()=>show('Supervision'));await page.clock.runFor(300);
  const read=(metric,type='number')=>page.evaluate(([metric,type])=>{const p=wxParc.indicator(metric,wxSource.current().hosts);return p.missing||[p.value,p.points.reduce((n,x)=>n+x.value,0),p.note||p.caption]},[metric,type]);
  assert.equal(await read('list-disque'),'Relevé étendu non lu.');await lire(t);
  for(const id of ['disque','memoire','age','demarrage-30j','windowsupdate','agent']){const n=hosts.filter(rules[id]).length,got=await read('list-'+id);assert.deepEqual(got.slice(0,2),[n,n],id);assert.match(got[2],/inconnu/,id)}
  assert.deepEqual((await read('list-support')).slice(0,2),[900,900]);
  await page.locator('#Supervision').getByRole('button',{name:/Personnaliser/}).click();
  await page.locator('#Supervision').getByRole('button',{name:/Nouveau/}).first().click();const box=page.locator('dialog[open]');
  await box.getByLabel('Titre du tableau').fill('Renouvellement');await box.getByLabel('Modèle').selectOption('renewal');await box.getByRole('button',{name:'Créer'}).click();
  await t.waiting('SaveSupervision');const [q]=await t.calls('SaveSupervision');await t.answer('SaveSupervision',{supervision:q.supervision});await page.clock.runFor(300);
  await page.locator('#Supervision').getByRole('button',{name:/Terminer/}).click().catch(()=>{});await page.clock.runFor(300);
  const wid=page.locator('.sv-card').filter({hasText:'Disque presque plein'});assert.equal(Number(digits(await wid.locator('.sv-number').innerText())),hosts.filter(rules.disque).length);
  assert.match(await wid.innerText(),/^\D*\d+\s+88 inconnus · /,'Les inconnus se lisent avant la part, qui peut être coupée');assert.match(await wid.innerText(),/Relevé étendu/);await t.shot('Supervision-renouvellement');
  await wid.locator('.sv-go').click();assert.deepEqual([await t.on(),await page.inputValue('#machineQuery'),await count(page),await page.evaluate(()=>wxPostes.checked())],['Postes','disque:[plein]',hosts.filter(rules.disque).length,0]);
  await t.end()
 },
 async inventaire(browser){
  const t=await open(browser,{page:'Inventaire'}),{page}=t;const b=page.locator('#ivTop .wx-extended button');assert(await b.isVisible());await b.click();assert.equal(await calls(t),1);
  await t.answer('extended',{revision:1,extended:found});assert.match(await page.locator('#ivTop .wx-extended small').innerText(),/sur 900 postes/);await t.end()
 },
 // Tailles et thèmes : rien ne déborde de l’écran.
 async tailles(browser){
  for(const [theme,viewport] of [['light',{width:1366,height:768}],['dark',{width:1366,height:768}],['light',{width:900,height:600}],['dark',{width:900,height:600}]]){
   const t=await open(browser,{theme,viewport}),{page}=t;await lire(t);const tag=theme+'-'+viewport.width;
   await page.evaluate(()=>wxVues.open('livree:support-depasse'));await page.clock.runFor(600);await t.shot('Parc-postes-'+tag);
   await analyse(t,'redemarrages');await page.clock.runFor(300);
   assert(await page.evaluate(()=>[...document.querySelectorAll('#bilans,#bilans *')].every(n=>!n.offsetParent||n.closest('.tw-holder')||n.getBoundingClientRect().right<=innerWidth+1)),tag);
   assert(await page.evaluate(()=>[...document.querySelectorAll('#bilans .bl-line')].every(n=>n.scrollWidth<=n.clientWidth+1)),tag);
   await t.shot('Parc-analyses-'+tag);await page.evaluate(()=>{$('main').scrollTop=0});await t.shot('Parc-analyses-haut-'+tag);await t.end()
  }
 }
};
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true}),only=process.argv.slice(2);
 try{
  for(const [name,run] of Object.entries(scenarios)){if(only.length&&!only.includes(name))continue;try{await run(browser)}catch(error){error.message=name+' · '+error.message;throw error}}
  console.log('PASS relevé étendu · lecture sur demande, refus, inconnus, parc changé, listes prêtes, analyses, supervision, inventaire, tailles')
 }finally{await browser.close()}
})().catch(error=>{console.error(error);process.exit(1)});
