'use strict';
// Chronologie d’un poste : sources concordantes et divergentes, absences, changements, gestes, filtres,
// journaux ouverts depuis une ligne et bilan relu avant copie. Postes et réponses fictifs, aucun accès réseau.
const {chromium}=require('playwright'),assert=require('node:assert/strict'),{start}=require('./natif-lectures.js');
const NOW=new Date(2026,9,12,8,0).getTime(),MIN=60000,HOUR=60*MIN,DAY=24*HOUR,two=n=>String(n).padStart(2,'0');
// Date écrite comme par l’agent, sans fuseau.
const iso=ago=>{const d=new Date(NOW-ago);return d.getFullYear()+'-'+two(d.getMonth()+1)+'-'+two(d.getDate())+'T'+two(d.getHours())+':'+two(d.getMinutes())+':00'};
const fqdn=n=>'pc-lab-'+String(n).padStart(4,'0')+'.wxdemo.local',uuid=n=>'00000000-0000-4000-8000-'+String(n).padStart(12,'0');

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 const t=await start(browser,{clock:true,viewport:{width:1366,height:768}}),{page}=t,settle=()=>page.clock.runFor(120);
 // La chronologie est l’onglet Historique de la fiche du poste.
 const open=n=>page.evaluate(n=>{const h=wxSource.current().hosts[n];wxGestes.of('host',h).find(g=>g.id==='history').run(h)},n);
 const lines=()=>page.locator('.hs-line').evaluateAll(l=>l.map(n=>[...n.children].filter(c=>c.tagName!=='I').map(c=>c.innerText.replace(/\s+/g,' ').trim())));
 const titles=()=>page.locator('.hs-days h3').allInnerTexts(),chips=()=>page.locator('.hs-sources>*').evaluateAll(l=>Object.fromEntries(l.map(n=>[n.dataset.source,n.innerText.trim().split(' · ').at(-1)])));
 const chip=key=>page.locator('.hs-sources [data-source='+key+']'),notes=()=>page.locator('.hs-notes li').allInnerTexts();
 const last=async name=>(await t.calls(name)).at(-1);

 // --- Avant toute lecture : le relevé du parc seul, et chaque absence dite comme telle.
 await open(0);await settle();
 assert.equal(await t.text('#fcHistorique .hs-top h2'),'Historique');assert.match(await t.text('.hs-top p'),/Une date proche n’est pas une cause prouvée/);
 assert.deepEqual(await lines(),[['08:00','Dernier contact · Joignable','Relevé WAPT'],['08:00','Dernier inventaire','Relevé WAPT']]);
 assert.deepEqual(await chips(),{card:'non lu',host:'2 lignes',packages:'non lu',updates:'non lu',events:'non lu',journal:'aucun',previous:'aucun'});
 for(const name of ['Api','Crashes'])assert.equal((await t.calls(name)).filter(q=>q.op!=='connect'&&q.op!=='probe').length,0,'rien ne se lit tout seul');

 // --- « Lire ce qui manque » demande les trois sources de ce poste. La vue reste utilisable.
 await t.click('#hsRead');for(const name of ['host','updates','Crashes'])await t.waiting(name);
 assert.deepEqual([(await last('host')).arg,(await last('updates')).arg,(await last('Crashes')).target],[uuid(1),uuid(1),fqdn(1)]);
 assert.equal(await page.evaluate(()=>!!document.querySelector('.hs').closest('[inert]')),false);assert.equal((await chips()).packages,'lecture…');assert.equal(await chip('packages').getAttribute('aria-busy'),'true');assert(await page.isHidden('#hsRead'));
 await t.answer('host',{uuid:uuid(1),packages:[{name:'outil-a',version:'2.1-3',status:'OK',audit:'WARNING',date:iso(3*HOUR)},{name:'outil-b',version:'1.0-1',status:'ERROR',audit:'',date:iso(26*HOUR)},
  {name:'outil-c',version:'4.0-2',status:'RUNNING',audit:'',date:iso(5*MIN)},{name:'outil-d',version:'0.9-1',status:'OK',audit:'OK',date:''},{name:'outil-e',version:'1.4-1',status:'OK',audit:'OK',date:iso(200*DAY)}]});
 // Deux correctifs : WAPT et Windows sont d’accord sur le premier, pas sur le second. Un troisième attend encore.
 await t.answer('updates',{uuid:uuid(1),packages:[{name:'Mise à jour cumulative fictive',version:'KB5099999',status:'OK',date:iso(4*DAY)},{name:'Correctif fictif du cadriciel',version:'KB5088888',status:'OK',date:'2026-10-07'},{name:'Correctif proposé',version:'KB5077777',status:'PENDING',date:''}]});
 await t.answer('Crashes',{days:7,total:4,rows:[{name:'outil.exe',kind:'crash',count:3,last:NOW-90*MIN,version:'1.3.0.0',module:'module.dll'},{name:'editeur.exe',kind:'hang',count:1,last:NOW-30*HOUR,version:'9.1',module:''}],
  events:[{at:NOW-2*HOUR,code:41,source:'Microsoft-Windows-Kernel-Power',label:''},{at:NOW-4*DAY,code:19,source:'Microsoft-Windows-WindowsUpdateClient',label:'KB5099999'},{at:NOW-5*DAY+3*HOUR,code:20,source:'Microsoft-Windows-WindowsUpdateClient',label:'KB5088888'}],warning:''});await settle();
 assert.deepEqual(await titles(),['Aujourd’hui','Hier','Jeudi 8 octobre','Mercredi 7 octobre']);
 assert.deepEqual(await lines(),[['08:00','Dernier contact · Joignable','Relevé WAPT'],['08:00','Dernier inventaire','Relevé WAPT'],['07:55','Installation en cours · outil-c 4.0-2','Paquets WAPT'],
  ['06:30','Plantage d’une application · outil.exe 1.3.0.0 · module module.dll · 3 fois en 7 jours · événement 1000 · Application Error','Journaux Windows'],
  ['06:00','Arrêt brutal · événement 41 · Microsoft-Windows-Kernel-Power','Journaux Windows'],['05:00','Paquet installé · outil-a 2.1-3 · audit Avertissement','Paquets WAPT'],
  ['06:00','Installation en erreur · outil-b 1.0-1','Paquets WAPT'],['02:00','Application bloquée · editeur.exe 9.1 · événement 1002 · Application Hang','Journaux Windows'],
  ['08:00','Correctif Windows · Mise à jour cumulative fictive · KB5099999 · OK','Windows Update'],['08:00','Correctif installé · KB5099999 · événement 19 · Microsoft-Windows-WindowsUpdateClient','Journaux Windows'],
  ['11:00','Échec d’un correctif · KB5088888 · événement 20 · Microsoft-Windows-WindowsUpdateClient','Journaux Windows'],['–','Correctif Windows · Correctif fictif du cadriciel · KB5088888 · OK','Windows Update']]);
 assert.deepEqual(await chips(),{card:'non lu',host:'2 lignes',packages:'4 lignes',updates:'2 lignes',events:'5 lignes',journal:'aucun',previous:'aucun'});
 assert.equal(await t.text('.hs [role=status]'),'12 lignes · 1 autre hors du filtre · 1 ligne sans date, non placée');
 assert.deepEqual(await notes(),['Journaux Windows : les 7 derniers jours seulement.']);
 await t.shot('historique');

 // --- Une ligne ouvre ce qui la prouve : journaux Windows, journaux de Windows Update, file et journaux du paquet.
 const from=async(text,source)=>{await page.locator('.hs-line',{hasText:text}).getByRole('button',{name:source}).click();await settle()};
 await from('Arrêt brutal','Journaux Windows');
 let q=await last('Diagnostic');assert.deepEqual([q.target,q.kind],[fqdn(1),'Fiabilite']);assert(await page.isVisible('#at-diagnostic'));
 await t.answer('Diagnostic',{text:'Événements ciblés fictifs'});await settle();
 await open(0);await settle();await from('Échec d’un correctif','Journaux Windows');assert.equal((await last('Diagnostic')).kind,'WindowsUpdate');await t.answer('Diagnostic',{text:'Correctifs fictifs'});await settle();
 await open(0);await settle();await from('outil-b','Paquets WAPT');
 assert.deepEqual([await page.inputValue('#trackSearch'),await page.locator('#trackTarget option').allInnerTexts()],['outil-b',['1 / 1 · PC-LAB-0001 · outil-b']]);
 await t.click('#trackClose');await settle();
 await page.evaluate(()=>{for(const q of natif.waiting.splice(0))natif.reply(q,{uuid:q.arg,packages:[]})});await settle();

 // --- Un poste qui refuse n’est pas un poste sans incident. Une relecture ratée garde ce qui était lu.
 await open(1);await settle();
 assert.deepEqual(await chips(),{card:'non lu',host:'2 lignes',packages:'non lu',updates:'non lu',events:'non lu',journal:'aucun',previous:'aucun'},'rien ne passe d’un poste à l’autre');
 // Une seconde demande de la même source attend la première. Le clavier reste sur la pastille.
 await chip('events').focus();await page.keyboard.press('Enter');await t.waiting('Crashes');const sent=(await t.calls('Crashes')).length;await chip('events').click();assert.equal((await t.calls('Crashes')).length,sent);
 await t.answer('Crashes',{},{ok:false,error:'Accès refusé par le poste.'});await settle();assert.equal(await page.evaluate(()=>document.activeElement.dataset.source),'events');
 assert.equal((await chips()).events,'accès refusé');assert.deepEqual(await notes(),['Journaux Windows : Accès refusé par le poste.']);assert.equal(await t.kind(),'warn');
 await chip('events').click();await t.answer('Crashes',{days:7,total:0,rows:[],events:null,warning:'Journal Système non lu. Accès refusé.'});await settle();
 assert.equal((await chips()).events,'aucune ligne');assert.deepEqual(await notes(),['Journaux Windows : les 7 derniers jours seulement. Journal Système non lu. Accès refusé.']);
 assert(await page.locator('.hs-notes [data-fault]').count());assert.equal(await t.kind(),'warn');
 await chip('packages').click();await t.answer('host',{uuid:uuid(2),packages:[{name:'outil-a',version:'2.1-3',status:'OK',audit:'OK',date:iso(HOUR)}]});await settle();
 await chip('packages').click();await t.answer('host',{},{ok:false,error:'Serveur WAPT injoignable.'});await settle();
 assert.equal((await chips()).packages,'1 ligne');assert.match((await notes())[0],/^Paquets WAPT : Serveur WAPT injoignable\. La lecture de 08:0\d reste affichée\.$/);
 assert.equal((await lines()).filter(l=>l[2]==='Paquets WAPT').length,1);

 // --- Changer de poste pendant une lecture : la réponse tardive n’arrive pas sur le mauvais poste.
 await chip('updates').click();await t.waiting('updates');await open(2);await settle();
 await t.answer('updates',{uuid:uuid(2),packages:[{name:'Correctif égaré',version:'KB5066666',status:'OK',date:iso(HOUR)}]});await settle();
 assert(!(await page.innerText('.hs-days')).includes('KB5066666'));assert.match(await t.status(),/Le poste a changé pendant la lecture/);assert.equal((await chips()).updates,'non lu');

 // --- Changements : chacun est daté par les deux relevés qui l’encadrent, et reste après un relevé sans différence.
 const reading=async edit=>{
  await page.evaluate(()=>{wxSource.hosts(()=>{},true)});await t.waiting('hosts');
  await page.evaluate(edit=>{const q=natif.take('hosts'),park=natif.park();natif.revision++;park.revision=natif.revision;Object.assign(park.hosts[2],edit);natif.reply(q,park)},edit);await settle()
 };
 await page.clock.runFor(30*MIN);await reading({ip:'192.0.2.77',user:'LABO\\nouveau'});
 const changed=async()=>(await lines()).filter(l=>l[2]==='Relevé précédent').map(l=>l[1]);
 const first=await changed();
 assert.equal(first.length,2);assert.match(first[0],/^Adresse modifiée · 192\.0\.2\.3 → 192\.0\.2\.77 · constaté entre le 12\/10\/2026 08:0\d et le 12\/10\/2026 08:3\d$/);assert.match(first[1],/^Utilisateur modifié · LABO\\demo3 → LABO\\nouveau · /);
 await page.clock.runFor(30*MIN);await reading({ip:'192.0.2.77',user:'LABO\\nouveau'});assert.deepEqual(await changed(),first);assert.equal((await chips()).previous,'2 lignes');
 await open(1);await settle();assert.equal((await chips()).previous,'aucun changement');
 // Un identifiant partagé par deux fiches ne prouve pas que c’est le même poste.
 await reading({user:'LABO\\autre',uuidIssue:'shared'});await open(2);await settle();
 assert.match(await t.text('#fcHistorique'),/^Cette fiche n’a pas d’UUID à elle seule\. Vérifiez son identité dans Postes\.$/);
 await reading({});await open(2);await settle();assert(!(await changed()).some(l=>l.includes('autre')));

 // --- Gestes : ceux de ce poste, avec ce qui est prouvé. Rien pour l’annuaire ni pour le poste resté en haut.
 await open(0);await settle();
 const direct=(name,params,data,extra)=>page.evaluate(([name,params])=>{send(name,params,{direct:true,reply(){}})},[name,params]).then(()=>t.answer(params.op||params.form?.op||name,data,extra)).then(settle);
 await direct('RestartService',{},{message:'Service relancé et relu.'});
 await direct('Restart',{},{message:'Demande de redémarrage acceptée.'},{effect:'uncertain'});
 await direct('CloseSession',{key:'x'},{},{ok:false,error:'Accès refusé.',effect:'refused'});
 await direct('ChangeService',{service:'Spooler'},{},{ok:false,error:'Opération annulée.',effect:'none'});
 // Un message ou un délai transmis n’est pas un fait constaté.
 await direct('SessionMessage',{key:'x',text:'Bonjour'},{message:'Message transmis au poste.'});
 await direct('PlanRestart',{delay:15,force:false},{minutes:15,message:'Redémarrage prévu dans 15 minutes.'});
 await direct('Studio',{module:'Annuaire',form:{op:'accountDisable'}},{message:'Compte désactivé.'});
 await direct('Admin',{op:'DeployConfirm',token:'jeton'},{op:'install',label:'Installer le paquet',package:'outil-z',message:'Demandes acceptées.',rows:[
  {uuid:uuid(1),name:'PC-LAB-0001',fqdn:fqdn(1),status:'sent',emitted:true,detail:'Demande acceptée par WAPT.'},{uuid:uuid(2),name:'PC-LAB-0002',fqdn:fqdn(2),status:'unknown',emitted:true,detail:'Réponse non concluante.'},{uuid:uuid(3),name:'PC-LAB-0003',fqdn:fqdn(3),status:'skipped',emitted:false,detail:'Arrêt avant l’envoi.'}]});
 await direct('Admin',{op:'ImagingConfirm',uuids:[uuid(2)]},{confirmed:true,message:'Réinstallation planifiée.'});
 const gestes=async()=>(await lines()).filter(l=>l[2]==='Gestes WAPTEXT').map(l=>l[1]);
 assert.deepEqual((await gestes()).sort(),['Annonce du redémarrage · accepté · Redémarrage prévu dans 15 minutes.','Envoi du message · accepté · Message transmis au poste.','Fermeture de la session · refusé · Accès refusé.','Installer le paquet outil-z · accepté · Demande acceptée par WAPT.','Redémarrage du service · vérifié · Service relancé et relu.','Redémarrage · accepté · Demande de redémarrage acceptée.']);
 await open(1);await settle();assert.deepEqual((await gestes()).sort(),['Demande WADS · vérifié · Réinstallation planifiée.','Installer le paquet outil-z · résultat à vérifier · Réponse non concluante.']);
 await open(2);await settle();assert.deepEqual(await gestes(),[]);
 // Deux fiches portent le même nom : la ligne garde le nom visé, faute de savoir laquelle a reçu le geste.
 await page.evaluate(()=>{const h=wxSource.current().hosts;h[7].fqdn=h[6].fqdn});await open(6);await direct('RestartService',{},{message:'Relancé.'});
 for(const n of [6,7]){await page.evaluate(n=>{const h=wxSource.current().hosts[n],place=document.createElement('section');wxHistorique.dessiner(place,h);window.essai=place.innerText||place.textContent},n);assert.match(await page.evaluate(()=>essai),/Redémarrage du service · pc-lab-0007\.wxdemo\.local · vérifié/)}

 // --- Filtres : période, lignes à vérifier, longue liste. Ce qui est caché se compte.
 await open(0);await settle();await chip('packages').click();
 await t.answer('host',{uuid:uuid(1),packages:Array.from({length:400},(_,i)=>({name:'outil-'+i,version:'1.0-1',status:i%50?'OK':'ERROR',audit:'',date:iso(i*HOUR*3)}))});await settle();
 const count=()=>page.locator('.hs-line').count(),more=page.getByRole('button',{name:/^Afficher (la suite|aussi le plus ancien)$/});
 assert.equal(await count(),150);const labels=[];while(await more.isVisible()){labels.push(await more.innerText());await more.click()}
 assert.deepEqual(labels,['Afficher la suite','Afficher aussi le plus ancien','Afficher la suite']);assert(await count()>=400);
 await page.locator('[data-jours="7"]').click();assert(await count()<80);assert.equal(await page.getAttribute('[data-jours="7"]','aria-pressed'),'true');assert.match(await t.text('.hs [role=status]'),/^\d+ lignes · \d+ autres hors du filtre$/);
 await page.locator('[data-jours="0"]').click();await page.check('#hsDoubt');assert.equal(await count(),9);assert.deepEqual([...new Set((await lines()).map(l=>l[1].split(' · ')[0]))],['Fermeture de la session','Installation en erreur']);

 // Une date à venir garde son jour : sans lui, l’heure seule ne dirait rien.
 await page.uncheck('#hsDoubt');await chip('packages').click();
 await t.answer('host',{uuid:uuid(1),packages:[{name:'outil-demain',version:'1.0-1',status:'OK',audit:'',date:iso(-2*DAY-90*MIN)}]});await settle();
 assert.equal((await titles()).at(-1),'Dates à vérifier');assert.deepEqual((await lines()).at(-1),['09:30','Paquet installé · outil-demain 1.0-1 · daté du 14/10/2026','Paquets WAPT']);

 // Rien à reprendre : le bouton le dit au lieu de rester muet.
 await page.evaluate(()=>{const h=wxSource.current().hosts[5];h.contact=h.inventory=''});await page.uncheck('#hsDoubt');await open(5);await settle();
 assert.deepEqual([await lines(),await page.isDisabled('#hsBilan'),await page.evaluate(()=>wxMessages.reason(document.querySelector('#hsBilan')))],[[],true,'Aucune ligne à reprendre.']);
 await open(0);await settle();await chip('packages').click();await t.answer('host',{uuid:uuid(1),packages:[{name:'outil-0',version:'1.0-1',status:'ERROR',audit:'',date:iso(0)}]});await settle();await page.check('#hsDoubt');

 // --- Bilan : repris de l’écran, relu et corrigé avant d’être copié. Une source non lue y figure.
 await page.locator('[data-jours="7"]').click();await t.click('#hsBilan');
 const draft=await page.inputValue('.hs-draft textarea'),rows=draft.split('\n');
 assert.match(rows[0],/^Chronologie de PC-LAB-0001 · 7 derniers jours, à vérifier seulement · préparée le 12\/10\/2026 \d\d:\d\d$/);
 for(const s of ['Windows Update : non lu.','Journaux Windows : non lu.','Des dates proches ne prouvent pas une cause.'])assert(rows.includes(s),s);
 assert.equal((await t.calls('Copy')).length,0);assert.equal(await page.evaluate(()=>document.activeElement.tagName),'TEXTAREA');
 await page.fill('.hs-draft textarea','Ligne relue\nSuite');await page.uncheck('#hsDoubt');assert.equal(await page.inputValue('.hs-draft textarea'),'Ligne relue\nSuite','un nouveau dessin garde le texte corrigé');
 await t.shot('historique-bilan');
 await page.locator('.hs-draft').getByRole('button',{name:'Copier'}).click();await settle();assert.equal((await last('Copy')).text,'Ligne relue\r\nSuite');
 await open(1);await settle();assert(await page.isHidden('.hs-draft'));assert.equal(await page.inputValue('.hs-draft textarea'),'');

 // --- Clic droit, fonctions coupées et session fermée.
 const offered=()=>page.evaluate(()=>wxGestes.of('host',wxSource.current().hosts[0]).find(g=>g.id==='history')?.title??null);
 const prefs=off=>page.evaluate(off=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:off}})),off).then(settle);
 assert.equal(await offered(),'Chronologie du poste');
 await prefs(['packages','tracking']);assert.equal(await chip('packages').evaluate(n=>n.tagName),'SPAN');assert.equal(await page.getByRole('button',{name:/File et journaux du paquet/}).count(),0);
 await prefs(['history']);assert.equal(await offered(),null);assert(await page.isHidden('#fcTabHistorique'));
 // « Plantages », dans la Boîte à outils, lit les mêmes journaux. La lecture se refuse quand les deux sont coupés.
 for(const other of ['crashes','Toolbox']){await prefs(['history',other]);assert.equal(await page.evaluate(()=>send('Crashes',{})),false,other)}
 await prefs([]);await open(1);await settle();
 // Session fermée pendant une lecture : le relevé reste, périmé, et aucune source ne reste « lecture… ».
 const gone='Session WAPT expirée (HTTP 401). Reconnectez-vous.',closed={ok:false,closed:true,error:gone,stale:{stamp:'12/10/2026 07:58:00',reason:gone,open:false,cause:'session'}};
 const source=async key=>[(await chips())[key],await chip(key).getAttribute('aria-busy')];
 await chip('packages').click();await chip('updates').click();
 for(const key of ['packages','updates'])assert.deepEqual(await source(key),['lecture…','true'],key);
 await t.answer('host',{},closed);await settle();
 assert.deepEqual(await source('packages'),['non lu','false']);assert.equal((await notes()).at(0),'Paquets WAPT : '+gone);assert((await lines()).length);
 assert.match(await t.text('#wxCoupure'),/^Relevé périmé\. /);
 // L’autre lecture en route reçoit le même refus, sur le même relevé.
 await t.answer('updates',{},closed);await settle();
 assert.deepEqual(await source('updates'),['non lu','false']);assert.equal(await page.locator('.hs-sources [aria-busy=true]').count(),0);assert((await lines()).length);
 await page.evaluate(()=>dispatchEvent(new Event('wxClear')));await settle();assert.equal(await page.locator('.hs-line:visible').count(),0,'Rien du poste ne reste après la déconnexion');
 await t.end();

 // --- Quand la fiche du poste a déjà lu ses listes, la chronologie les reprend sans rien relire.
 const f=await start(browser,{clock:true,viewport:{width:900,height:600}}),wait=()=>f.page.clock.runFor(120);
 await f.page.evaluate(()=>{const host=wxSource.current().hosts[0];
  window.wxFiche={...window.wxFiche,data:()=>({host,live:{...host,reachable:'DISCONNECTED'},card:{Changed:'2026-10-11T09:30:00'},packages:{rows:[{name:'outil-lu',version:'1.0-1',status:'OK',audit:'OK',date:'2026-10-11T10:00:00'}],at:Date.now()},updates:null})};wxGestes.of('host',host).find(g=>g.id==='history').run(host)});await wait();
 assert.deepEqual(await f.page.locator('.hs-sources>*').allInnerTexts().then(l=>l.map(s=>s.trim())),['Relevé WAPT · 2 lignes','Paquets WAPT · 1 ligne','Windows Update · non lu','Journaux Windows · non lu','Gestes WAPTEXT · aucun','Relevé précédent · aucun','Active Directory · 1 ligne']);
 const text=await f.page.innerText('.hs-days');for(const s of ['Hors ligne','outil-lu 1.0-1','Fiche modifiée dans l’annuaire'])assert(text.includes(s),s);
 assert.equal((await f.calls('host')).length,0);
 assert.equal(await f.page.evaluate(()=>document.documentElement.scrollWidth>innerWidth),false);
 await f.shot('historique-petit');await f.end();
 // Pas de panneau à part : le geste ouvre l’onglet de la fiche, qui se dessine dans sa section.
 const o=await start(browser,{clock:true});
 assert.deepEqual(await o.page.evaluate(()=>{
  const host=wxSource.current().hosts[0],opened=[],place=document.createElement('section');
  window.wxFiche={...window.wxFiche,open:(h,tab)=>opened.push([h.name,tab])};document.getElementById('Accueil').append(place);show('Accueil');
  wxGestes.of('host',host).find(g=>g.id==='history').run(host);wxHistorique.dessiner(place,host);wxHistorique.dessiner(place,host);
  return [opened,wxPanneau.panels().includes('history'),place.querySelectorAll('.hs').length,place.querySelector('h2').offsetHeight>0,place.querySelectorAll('.hs-line').length]
 }),[[['PC-LAB-0001','Historique']],false,1,true,2]);
 await o.end();
 const n=await start(browser,{clock:true,theme:'dark',viewport:{width:1366,height:768}});
 await n.page.evaluate(()=>{const h=wxSource.current().hosts[0];wxGestes.of('host',h).find(g=>g.id==='history').run(h)});await n.page.clock.runFor(120);
 await n.click('.hs-sources [data-source=events]');await n.answer('Crashes',{days:7,total:1,rows:[{name:'outil.exe',kind:'crash',count:1,last:NOW-2*HOUR,version:'1.3.0.0',module:''}],events:null,warning:'Journal Système non lu. Accès refusé.'});await n.page.clock.runFor(120);
 await n.click('#hsBilan');assert.match(await n.page.inputValue('.hs-draft textarea'),/Journaux Windows : les 7 derniers jours seulement\. Journal Système non lu\. Accès refusé\./);
 await n.shot('historique-sombre');await n.end();
 console.log('Historique OK · ordre, dates, sources concordantes ou non, absences, refus, changements, gestes, filtres, journaux, bilan et fonctions coupées');
 await browser.close()
})().catch(e=>{console.error(e);process.exit(1)});
