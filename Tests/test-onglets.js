'use strict';
// Fiche du poste : un seul jeu d’onglets, ce qui cloche en tête et la note pour ticket. Parc fictif.
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const go=require('./navigation.js'),{start}=require('./natif-lectures.js');

const TABS=['Résumé','Paquets','File et journaux','Matériel','Logiciels','Windows Update','Annuaire','Utilisateurs','Historique'];
const uuid=n=>'00000000-0000-4000-8000-'+String(n).padStart(12,'0');
// Le relevé fictif, avec les écarts voulus sur certains postes. Les dates sont en heures d’ancienneté.
async function sheet(browser,edits={},options={}){
 const t=await start(browser,{count:12,...options}),{page}=t;
 await page.evaluate(([edits,ago])=>{
  natif.ago=ago;const park=natif.park;
  natif.park=()=>{
   const data=park();
   for(const [i,{ages={},...row}] of Object.entries(edits)){
    Object.assign(data.hosts[i],row);
    for(const [key,hours] of Object.entries(ages))data.hosts[i][key]=hours===null?null:new Date(Date.now()-hours*3600000).toISOString()
   }
   return data
  };
  wxSource.hosts(()=>{},true)
 },[edits,options.ago||0]);
 await t.answer('hosts',{ready:true,count:12,stamp:'31/12/2026 08:00:00'});await t.apply(12);
 t.open=(n,name)=>page.evaluate(([n,name])=>wxFiche.open(wxSource.current().hosts[n],name),[n,name]);
 t.sent=()=>page.evaluate(()=>natif.calls.filter(q=>!['SaveStyle','Taskbar'].includes(q.action)).length);
 t.copied=()=>page.evaluate(()=>natif.calls.filter(q=>q.action==='Copy').at(-1)?.text);
 t.tab=()=>page.locator('#hostCard [role=tab][aria-selected=true]').innerText();
 t.focused=()=>page.evaluate(()=>document.activeElement.id);
 t.rows=()=>page.locator('#fcWatch .rs-row').evaluateAll(l=>l.map(n=>[n.dataset.check,n.dataset.state]));
 t.selected=()=>page.evaluate(()=>wxPostes.selected().length);
 // Un nouveau relevé demandé par la page, reçu puis affiché.
 t.again=async(stamp,edits={})=>{
  // Une copie en cours refuserait la demande.
  await page.waitForFunction(()=>!locked());
  await page.evaluate(edits=>{const park=natif.park;natif.park=()=>{const d=park();for(const [i,row] of Object.entries(edits))Object.assign(d.hosts[i],row);return d};wxSource.hosts(()=>{},true)},edits);
  await t.answer('hosts',{ready:true,count:12,stamp});await t.apply(12)
 };
 // Le clavier revient sur ce bouton une fois le relevé affiché. Avant, la page est figée et rien n’a le focus.
 t.regains=id=>page.waitForFunction(id=>!document.querySelector('main').inert&&document.activeElement.id===id,id);
 t.names=()=>page.locator('#hostIds button').evaluateAll(l=>l.map(n=>[n.title,n.innerText.trim()]));
 return t
}
const tree=(over={})=>({host_info:{},host_metrics:{physical_memory:17179869184,last_bootup_time:null,local_drives:{C:{Size:255e9,FreeSpace:120e9,DriveType:3}}},wapt:{},...over});

const suites={
 // Un seul jeu d’onglets et un seul bouton Intervenir, dans toutes les vues de la fiche.
 async onglets(browser){
  const t=await sheet(browser),{page}=t;
  assert.equal(await t.open(3),true);assert.equal(await t.on(),'Accueil');
  const visible=page.locator('#hostCard [role=tab]:visible');
  assert.deepEqual(await visible.evaluateAll(l=>l.map(n=>n.innerText.trim())),TABS);
  for(const name of TABS){
   assert.equal(await t.open(null,name),true,name);assert.equal((await t.tab()).trim(),name);
   assert.equal(await t.text('#title'),'PC-LAB-0004');
   assert.equal(await page.locator('main [role=tablist]:visible').count(),1,name);
   assert.equal(await page.locator('main button:visible',{hasText:/^\s*Intervenir\s*$/}).count(),1,name);
   assert.equal(await page.locator('[role=tabpanel]:visible').count(),1,name);
   const [tab,panel]=await page.evaluate(()=>{const b=document.querySelector('#hostCard [aria-selected=true]');return [b.id,document.getElementById(b.getAttribute('aria-controls'))]?.map?.((v,i)=>i?!!v&&!v.hidden&&v.getAttribute('aria-labelledby')===b.id:v)});
   assert(tab&&panel,name+' · onglet relié à son panneau')
  }
  assert.equal(await t.open(null,'Onglet inventé'),false);
  // La navigation latérale garde une seule entrée pour la fiche.
  assert.equal(await page.locator('nav [data-go=Accueil]').count(),1);assert.equal(await page.locator('nav [data-go=Inventaire]').count(),0);
  // Une fonction coupée retire son onglet, et un accès direct le refuse.
  await page.evaluate(()=>{wxFiche.open(null,'Historique');dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['history','software','Inventaire']}}))});
  assert.deepEqual(await visible.evaluateAll(l=>l.map(n=>n.innerText.trim())),TABS.filter(n=>!['Historique','Logiciels','Matériel'].includes(n)));
  assert.equal((await t.tab()).trim(),'Résumé');
  assert.equal(await t.open(null,'Logiciels'),false);
  // La vue du poste coupée, il reste Matériel seul. Aucun onglet ne mène à une page refusée.
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['Accueil']}})));await go(page,'Postes');
  assert.equal(await t.open(3,'Matériel'),true);assert.equal(await t.on(),'Inventaire');
  assert.deepEqual(await visible.evaluateAll(l=>l.map(n=>n.innerText.trim())),['Matériel']);
  assert.equal(await t.open(null,'Paquets'),false);assert.equal(await t.on(),'Inventaire');assert.equal((await t.tab()).trim(),'Matériel');
  await t.end()
 },

 // Entrer dans la fiche par Matériel, par deux fiches jumelles ou depuis la cible.
 async voisins(browser){
  const t=await sheet(browser,{5:{name:'PC-LAB-0005',fqdn:'pc-lab-0005.wxdemo.local'}}),{page}=t,place=async()=>[await t.text('#title'),await t.text('#hostPlace')];
  // Deux fiches au même nom DNS n’en ouvrent aucune, mais la flèche continue depuis cette place, dans les deux sens.
  await t.open(3,'Résumé');const seen=[];
  for(const key of ['ArrowDown','ArrowDown','ArrowDown','ArrowUp','ArrowUp','ArrowUp']){await page.keyboard.press('Alt+'+key);seen.push(await place())}
  const twin='pc-lab-0005.wxdemo.local';
  assert.deepEqual(seen,[[twin,'5 sur 12'],[twin,'6 sur 12'],['PC-LAB-0007','7 sur 12'],[twin,'6 sur 12'],[twin,'5 sur 12'],['PC-LAB-0004','4 sur 12']]);
  await page.keyboard.press('Alt+ArrowDown');assert.match(await t.text('#hostStatus'),/Plusieurs fiches portent ce nom\. Départagez-les dans Postes\./);
  assert(await page.isDisabled('#fcTicket'));assert.match(await page.getAttribute('#fcTicket','data-why'),/Plusieurs fiches portent ce nom/);
  // Le résumé le dit en grand, l’en-tête ne le répète pas. Le bouton montre ces deux fiches, sans rien cocher.
  assert(await page.isHidden('#hostStatus'));assert.match(await t.text('#fcFindings'),/Départagez-les dans Postes\. Voir ces 2 fiches$/);
  await t.open(null,'Paquets');assert(await page.isVisible('#hostStatus'));await t.open(null,'Résumé');
  await t.click('#fcFindings button');assert.equal(await t.on(),'Postes');assert.equal(await page.locator('#machineTable tr.cx-host').count(),2);assert.equal(await t.selected(),0);
  await go(page,'Accueil');
  // Un nom hors du parc n’est pas « le premier poste ».
  await page.fill('#target','srv-inconnu.wxdemo.local');
  assert.deepEqual([await page.isDisabled('#hostPrev'),await page.getAttribute('#hostPrev','data-why')],[true,'Ce poste n’est pas dans la liste.']);
  // Ouvrir un autre poste par Matériel ne rouvre pas ensuite l’onglet du précédent, et ne lit rien pour lui.
  await t.open(2,'Logiciels');await t.answer('software',{uuid:uuid(3),packages:[]});await go(page,'Postes');
  await page.evaluate(()=>{wxSource.selectTarget(wxSource.current().hosts[8]);show('Inventaire')});
  assert.equal(await t.text('#title'),'PC-LAB-0009');await page.locator('nav [data-go=Accueil]').evaluate(n=>n.click());
  assert.equal((await t.tab()).trim(),'Résumé');await page.waitForTimeout(450);assert.deepEqual((await t.calls('software')).map(q=>q.arg),[uuid(3)]);
  // Entrée dans la cible contrôle le réseau là où le résultat s’affiche, pas ailleurs.
  await t.open(null,'Paquets');await t.answer('host',{uuid:uuid(9),packages:[]});
  await page.locator('#target').focus();await page.keyboard.press('Enter');assert.equal((await t.calls('Network')).length,0);
  await t.open(null,'Résumé');await page.locator('#target').focus();await page.keyboard.press('Enter');assert.equal((await t.calls('Network')).length,1);
  await t.end()
 },

 // Au clavier, l’élément atteint ne reste jamais sous l’en-tête collé en haut.
 async masque(browser){
  for(const viewport of [{width:1366,height:768},{width:900,height:600}]){
   const t=await sheet(browser,{0:{status:'ERROR',audit:'WARNING',version:'2.5.0',ages:{contact:3,inventory:80}}},{viewport}),{page}=t;
   await t.open(0,'Résumé');
   await page.evaluate(()=>{const m=document.querySelector('main');m.scrollTop=m.scrollHeight;[...document.querySelectorAll('#Accueil button')].filter(b=>b.offsetParent&&!b.disabled).at(-1).focus({preventScroll:true})});
   let met=0;
   for(let i=0;i<14;i++){
    await page.keyboard.press('Shift+Tab');
    const seen=await page.evaluate(()=>{const n=document.activeElement;return n.closest('#Accueil')&&{text:n.innerText.trim(),top:n.getBoundingClientRect().top,head:document.getElementById('hostCard').getBoundingClientRect().bottom}});
    if(seen){met++;assert(seen.top>=seen.head-1,viewport.width+' · '+JSON.stringify(seen))}
   }
   assert(met>5,'Boutons parcourus · '+met);await t.end()
  }
 },

 // Parcourir les onglets et les postes au clavier. Une flèche ne lit rien, Entrée ouvre.
 async clavier(browser){
  const t=await sheet(browser),{page}=t;
  await t.open(3);await page.locator('#fcTabResume').focus();
  const before=await t.sent();
  for(const [key,want] of [['ArrowRight','hostPackages'],['End','fcTabHistorique'],['ArrowRight','fcTabResume'],['ArrowLeft','fcTabHistorique'],['Home','fcTabResume'],['ArrowRight','hostPackages']]){
   await page.keyboard.press(key);assert.equal(await t.focused(),want)
  }
  assert.equal(await t.sent(),before,'Le parcours des onglets ne lit rien');assert.equal((await t.tab()).trim(),'Résumé');
  await page.keyboard.press('Enter');await t.waiting('host');assert.equal((await t.calls('host')).length,1);assert.equal(await t.focused(),'hostPackages');
  await t.answer('host',{uuid:uuid(4),packages:[{name:'demo-lecteur',version:'1.0-1',status:'OK'}]});
  assert.match(await t.text('#pkgRows'),/demo-lecteur/);

  // Alt et une flèche passent au poste voisin. L’onglet reste, les lectures du premier disparaissent.
  assert.equal(await t.text('#hostPlace'),'4 sur 12');
  await page.keyboard.press('Alt+ArrowDown');
  assert.equal(await t.text('#title'),'PC-LAB-0005');assert.equal(await page.inputValue('#target'),'pc-lab-0005.wxdemo.local');
  assert.equal((await t.tab()).trim(),'Paquets');assert(await page.isHidden('#hostApps'));assert.doesNotMatch(await page.textContent('#Accueil'),/demo-lecteur/);
  // Traverser plusieurs postes ne lit que celui où l’on s’arrête.
  await page.keyboard.press('Alt+ArrowDown');await page.keyboard.press('Alt+ArrowDown');
  await t.waiting('host');await page.waitForTimeout(450);
  assert.deepEqual((await t.calls('host')).map(q=>q.arg),[uuid(4),uuid(7)]);
  await t.answer('host',{uuid:uuid(7),packages:[]});assert.match(await t.text('#pkgRows'),/Aucune ligne communiquée/);
  await page.keyboard.press('Alt+ArrowUp');assert.equal(await t.text('#title'),'PC-LAB-0006');
  assert.equal(await t.selected(),0,'Changer de poste ne coche rien');

  // Aux deux bouts, la flèche s’arrête et dit pourquoi. Dans une liste déroulante, elle garde son rôle.
  await t.open(0,'Résumé');assert(await page.isDisabled('#hostPrev'));assert.equal(await page.getAttribute('#hostPrev','data-why'),'Premier poste de la liste.');
  await page.keyboard.press('Alt+ArrowUp');assert.equal(await t.text('#title'),'PC-LAB-0001');
  await t.open(11);assert(await page.isDisabled('#hostNext'));assert.equal(await t.text('#hostPlace'),'12 sur 12');
  await t.end()
 },

 // Nom court, nom DNS et UUID en un clic. Un UUID douteux ne se copie pas et dit pourquoi.
 async copie(browser){
  const t=await sheet(browser,{5:{uuid:uuid(5)},7:{uuid:''},8:{uuid:'FFFFFFFF-FFFF-FFFF-FFFF-FFFFFFFFFFFF'}}),{page}=t,ids=()=>page.locator('#hostIds button').allInnerTexts();
  await t.open(1);
  assert.deepEqual((await ids()).map(v=>v.trim()),['PC-LAB-0002','pc-lab-0002.wxdemo.local',uuid(2)]);
  for(const [i,value] of ['PC-LAB-0002','pc-lab-0002.wxdemo.local',uuid(2)].entries()){
   await page.locator('#hostIds button').nth(i).click();assert.equal(await t.copied(),value)
  }
  // Copier au clavier, puis un nouveau relevé ou le poste suivant : le clavier reste sur le même bouton.
  await page.locator('#hostIds button').nth(2).focus();const title=()=>page.evaluate(()=>document.activeElement.title);assert.equal(await title(),'Copier l’UUID');
  await t.again('31/12/2026 09:00:00');await t.regains(await page.locator('#hostIds button').nth(2).getAttribute('id'));
  await page.keyboard.press('Alt+ArrowDown');assert.equal(await title(),'Copier l’UUID');await page.keyboard.press('Enter');assert.equal(await t.copied(),uuid(3));
  for(const [n,why] of [[4,/UUID partagé par plusieurs fiches/],[7,/UUID absent/],[8,/UUID invalide/]]){
   await t.open(n);assert.equal((await ids()).length,2,'Ni copie ni lecture pour le poste '+n);assert.match(await t.text('#hostIds'),why);
   // La note pour ticket peut le donner, avec sa réserve.
   await t.click('#fcTicket');await page.check('#tkWith-uuid');assert.match(await page.textContent('#tkNote'),n===7?/^UUID · –$/m:/^UUID · [0-9A-F-]{36} · à vérifier$/m);await t.click('#tkClose');
   await t.open(null,'Paquets');assert.equal((await t.calls('host')).length,0);assert(await page.isDisabled('#fcListRead'));assert.match(await t.text('#fcListState'),/UUID/)
  }
  // Un poste absent de WAPT : le nom court est le début du nom DNS. Une adresse n’est pas un nom.
  for(const [typed,want] of [['srv-inconnu.wxdemo.local',[['Copier le nom court','srv-inconnu'],['Copier le nom DNS','srv-inconnu.wxdemo.local']]],['srv-inconnu',[['Copier le nom court','srv-inconnu']]],['192.0.2.77',[['Copier l’adresse','192.0.2.77']]]]){
   await page.fill('#target',typed);assert.deepEqual(await t.names(),want)
  }
  await t.end()
 },

 // Chaque onglet garde sa date. Une donnée absente s’affiche « – », jamais zéro.
 async dates(browser){
  const t=await sheet(browser,{2:{user:'',model:'',ip:'',version:'',status:'',ages:{contact:null,inventory:30}}}),{page}=t;
  await t.open(2);
  assert.match(await t.text('#hostFacts'),/Dernier contact –.*Paquets.*Utilisateur –/);
  assert.match(await t.text('#hostDetails'),/Modèle –.*Agent WAPT –.*Adresse IP –/i);
  await t.click('#hostUpdates');assert.match(await t.text('#fcListState'),/Lecture en cours/);
  await t.answer('updates',{uuid:uuid(3),packages:[{name:'Correctif cumulatif',version:'KB5000001',status:'Non installée'},{name:'Correctif de sécurité',version:'KB5000002',status:'Installée'},{name:'Pilote',version:'',status:'?'}]});
  assert.match(await t.text('#fcListState'),/^Lu à \d\d:\d\d · inventaire du \d\d\/\d\d\/\d{4} \d\d:\d\d$/);
  assert.match(await t.text('#fcPatches'),/En attente 1 Installés 1 Inconnus 1 Dernier démarrage – Redémarrage attendu Non communiqué par WAPT/i);
  assert.match(await t.text('#pkgRows'),/Pilote – .*Inconnu/);
  // Relire un autre onglet ne touche pas à cette lecture, et y revenir ne relit pas.
  await t.click('#hostSoftware');await t.answer('software',{uuid:uuid(3),packages:[{name:'Logiciel fictif',version:'4.2',status:'Éditeur fictif'}]});
  await t.click('#hostUpdates');assert.equal(await page.inputValue('#hostSearch'),'');assert.match(await t.text('#pkgRows'),/Correctif cumulatif/);
  assert.equal((await t.calls('updates')).length,1);
  // Un échec garde la lecture précédente, avec sa date.
  await t.click('#fcListRead');await t.answer('updates',{},{ok:false,error:'Serveur fictif arrêté.'});
  assert.match(await t.text('#fcListState'),/Serveur fictif arrêté\. La lecture précédente reste affichée · lue à \d\d:\d\d/);assert.match(await t.text('#pkgRows'),/Correctif cumulatif/);
  // Une réponse d’un autre poste ne s’affiche jamais ici.
  await t.click('#fcListRead');await t.answer('updates',{uuid:uuid(9),packages:[{name:'Autre poste',version:'1'}]});
  assert.doesNotMatch(await t.text('#pkgRows'),/Autre poste/);
  // Relire garde le filtre et le tri choisis.
  await page.fill('#hostSearch','correctif');await t.click('#pkgRows th[data-column=version] .tw-sort');await t.click('#pkgRows th[data-column=version] .tw-sort');
  const names=()=>page.locator('#pkgRows strong').allInnerTexts();assert.deepEqual(await names(),['Correctif de sécurité','Correctif cumulatif']);
  await t.click('#fcListRead');await t.answer('updates',{uuid:uuid(3),packages:[{name:'Correctif cumulatif',version:'KB5000001',status:'Installée'},{name:'Correctif de sécurité',version:'KB5000002',status:'Installée'},{name:'Pilote',version:'',status:'?'}]});
  assert.equal(await page.inputValue('#hostSearch'),'correctif');assert.deepEqual(await names(),['Correctif de sécurité','Correctif cumulatif']);
  // Le filtre d’une colonne tient aussi, et la copie suit ce qui est affiché.
  await t.click('#pkgRows th[data-column=name] .tw-funnel');await page.fill('#wxTableFilter input[type=text],#wxTableFilter input:not([type=checkbox])','sécurité');await t.click('#wxTableFilter button[type=submit]');
  await t.click('#fcListRead');await t.answer('updates',{uuid:uuid(3),packages:[{name:'Correctif cumulatif',version:'KB5000001',status:'Installée'},{name:'Correctif de sécurité',version:'KB5000002',status:'Installée'}]});
  assert.deepEqual(await names(),['Correctif de sécurité']);
  await t.click('#fc-updatesCopy');assert.equal((await t.calls('Copy')).at(-1).text?.split('\r\n').length,2);await t.click('#fc-updatesClear');
  // Grisé le temps de lire, « Relire » reprend ensuite le clavier, même après un refus.
  await page.locator('#fcListRead').focus();await page.keyboard.press('Enter');await t.waiting('updates');await page.waitForFunction(()=>document.activeElement===document.body);
  await t.answer('updates',{},{ok:false,error:'Serveur fictif arrêté.'});assert.equal(await t.focused(),'fcListRead');
  // Un relevé automatique attend, et chaque nouvelle lecture change ce qu’il doit laisser à l’écran.
  const kept=()=>page.evaluate(()=>{const e=new CustomEvent('wxAutoRefresh',{cancelable:true,detail:{ready:true}});dispatchEvent(e);return [e.defaultPrevented,e.detail.reason,e.detail.mark]});
  const first=await kept();assert.deepEqual(first.slice(0,2),[true,'La liste d’un poste est affichée.']);
  await page.waitForTimeout(5);await t.click('#fcListRead');await t.answer('updates',{uuid:uuid(3),packages:[]});assert.notEqual((await kept())[2],first[2]);
  // Une liste vide ne dit pas « zéro en attente » : WAPT n’a rien communiqué.
  assert.match(await t.text('#fcPatches'),/En attente – Installés – Inconnus –/i);
  // Préparer un redémarrage ouvre l’écran existant, sans rien envoyer.
  const sent=await t.sent();await t.click('#fcPatches button');assert.equal(await t.on(),'Reboot');assert.equal(await page.inputValue('#target'),'pc-lab-0003.wxdemo.local');assert.equal(await t.sent(),sent);
  // La carte mère vient d’une autre lecture. Pas lue, la fiche dit laquelle faire. Lue sans réponse, « – ».
  await t.open(null,'Matériel');await t.answer('inventory',{uuid:uuid(3),text:'Synthèse',tree:tree()});assert.match(await t.text('#ivMetrics'),/Carte mère À lire avec WMI et DMI/i);
  for(const [rows,want] of [[[{label:'Constructeur',value:'Constructeur fictif'},{label:'Produit',value:'Carte 1'}],/Carte mère Constructeur fictif Carte 1/i],[[],/Carte mère –/i]]){
   await t.click('#hostEquipment');await t.answer('equipment',{groups:[{section:'DMI',title:'Carte mère',rows}]});assert.match(await t.text('#ivMetrics'),want)
  }
  // Sans relevé ou sans poste, la fiche dit quoi faire et ne montre aucun chiffre.
  await page.fill('#target','');await go(page,'Accueil');
  assert.match(await t.text('#fcFindings'),/Aucun poste choisi.*Ouvrir Postes/);assert(await page.isHidden('#hostFacts'));
  for(const at of ['#hostAct','#fcTicket'])assert.deepEqual([await page.isDisabled(at),await page.getAttribute(at,'data-why')],[true,'Sélectionnez un poste.'],at);
  await t.click('#fcFindings button');assert.equal(await t.on(),'Postes');
  await t.end()
 },

 // La session se ferme pendant une lecture : la raison s’affiche, la liste d’avant reste et rien n’est « en cours ».
 async ferme(browser){
  const t=await sheet(browser),{page}=t,lost={ok:false,closed:true,next:'connect',error:'Session WAPT expirée. Reconnectez-vous.',data:undefined};
  await t.open(2,'Windows Update');await t.answer('updates',{uuid:uuid(3),packages:[{name:'Correctif cumulatif',version:'KB5000001',status:'Installée'}]});
  await t.click('#fcListRead');await t.answer('updates',undefined,{...lost,stale:{stamp:'12/10/2026 08:00:00',reason:'session',open:false,cause:'session'}});
  const state=await t.text('#fcListState');assert.doesNotMatch(state,/en cours/);assert.match(state,/La lecture précédente reste affichée · lue à \d\d:\d\d/);
  assert.match(await t.text('#pkgRows'),/Correctif cumulatif/);assert.notEqual(await page.getAttribute('#fcListRead','data-why'),'La lecture est en cours.');
  await t.end()
 },

 // Intervenir montre la liste commune, rien d’autre. Un geste impossible reste visible avec sa raison.
 async intervenir(browser){
  const t=await sheet(browser,{6:{uuid:'',ip:''}}),{page}=t;
  await page.evaluate(()=>{
   window.done=[];
   wxGestes.add('host','essai',{title:'Geste d’une autre piste…',icon:'tools',group:'Outils du poste',run:h=>done.push(h.name)});
   wxGestes.add('host','refus',{title:'Geste impossible',icon:'tools',group:'Nouveau groupe',reason:h=>'Poste '+h.name+' éteint.',run:()=>done.push('refus')})
  });
  await t.open(1);const sent=await t.sent();
  await t.click('#hostAct');
  const shown=()=>page.locator('#wxMenu button').evaluateAll(l=>l.map(n=>n.dataset.command).sort());
  const known=n=>page.evaluate(n=>wxGestes.of('host',wxSource.current().hosts[n]).map(g=>g.id).sort(),n);
  assert.deepEqual(await shown(),await known(1));assert((await shown()).includes('prepare'),'Un geste absent du clic droit reste ici');
  assert.deepEqual(await page.locator('#wxMenu .cx-group').allInnerTexts().then(l=>[l.at(-1).toLowerCase(),new Set(l).size===l.length]),['ouvrir un onglet',true]);
  const no=page.locator('#wxMenu [data-command=refus]');assert(await no.isDisabled());assert.equal(await no.getAttribute('data-why'),'Poste PC-LAB-0002 éteint.');
  await page.keyboard.press('Escape');assert.equal(await t.focused(),'hostAct');
  await t.click('#hostAct');await t.click('#wxMenu [data-command=essai]');
  assert.deepEqual(await page.evaluate(()=>done),['PC-LAB-0002']);assert.equal(await t.sent(),sent,'Ouvrir la liste n’envoie rien');
  // Un raccourci ouvre l’onglet voulu, pour le bon poste.
  await go(page,'Postes');await page.locator('#machineTable tr.cx-host').nth(4).click({button:'right'});await t.click('#wxMenu [data-command=updates]');
  await t.waiting('updates');assert.equal((await t.tab()).trim(),'Windows Update');assert.equal(await t.text('#title'),'PC-LAB-0005');assert.equal((await t.calls('updates'))[0].arg,uuid(5));
  await t.answer('updates',{uuid:uuid(5),packages:[]});
  // Une fiche sans UUID garde les gestes qui n’en ont pas besoin.
  await t.open(6);await t.click('#hostAct');assert.deepEqual(await shown(),await known(6));assert(!(await shown()).includes('ticket'));
  await page.keyboard.press('Escape');
  // Le menu du clic droit coupé, le bouton de la fiche garde la liste.
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['context','Ping']}})));
  await t.open(1);await t.click('#hostAct');assert(await page.isVisible('#wxMenu [data-command=Reboot]'));assert.equal(await page.locator('#wxMenu [data-command=Ping]').count(),0);assert(await page.isHidden('#hostCard [data-go=Ping]'));
  await page.keyboard.press('Escape');await t.end()
 },

 // Ce qui cloche : gravité, source, geste, et le seuil de vingt-quatre heures.
 async constats(browser){
  const t=await sheet(browser,{0:{status:'OK',ages:{contact:23.9,inventory:23.9}},1:{status:'OK',ages:{contact:24.1,inventory:24.1}},
   2:{status:'ERROR',audit:'WARNING',version:'2.5.0',ages:{contact:3,inventory:80}},3:{status:'',audit:'',reachable:null,ages:{contact:null,inventory:null}}}),{page}=t;
  const check=async key=>page.locator('#fcFindings [data-check='+key+']').evaluate(n=>[n.dataset.state,n.innerText.replace(/\s+/g,' ').trim()]);

  // Fiche concordante : aucun constat, chaque règle vérifiée une par une avec sa source, sans note globale.
  await t.open(0);assert.deepEqual(await t.rows(),[]);assert.match(await t.text('#fcWatch'),/Rien à signaler dans ce qui a été lu\./);
  assert.match((await check('contact')).join(' '),/^ok .*Vérifié Dernier contact · il y a 23 heures Relevé WAPT · /);
  assert.deepEqual((await check('updates'))[0],'unknown','Non lu ne vaut pas en ordre');assert.deepEqual((await check('disk'))[0],'unknown');
  await t.click('#fcCompareRead');await t.answer('DirectoryCard',{Name:'PC-LAB-0001',DNS:'pc-lab-0001.wxdemo.local',DN:'CN=PC-LAB-0001,OU=Est,DC=wxdemo,DC=local',Enabled:true,OS:'Windows 11',Changed:new Date().toISOString(),Groups:[]});
  assert.equal(await page.getAttribute('#fcCompare table','aria-label'),'WAPT et annuaire');
  const compared=()=>page.locator('#fcCompare tbody tr').evaluateAll(l=>l.map(n=>[n.dataset.compare,n.lastElementChild.innerText.trim()]));
  assert.deepEqual((await compared()).map(([k,v])=>[k,v.replace(/^\S\s*(?=[A-ZÀ-Ý])/,'')]),[['name','Identique'],['unit','Identique'],['system','Identique'],['active','Cohérent'],['changed','Pour information']]);
  assert.deepEqual(await t.rows(),[]);

  // Un nouveau relevé redessine la fiche. Le clavier reste sur le même bouton.
  await t.open(1);await page.locator('#fcComplete').focus();await t.again('31/12/2026 09:00:00');await t.regains('fcComplete');

  // Une heure de plus que vingt-quatre : le contact n’est plus « vérifié ».
  await t.open(1);assert.equal((await check('contact'))[0],'info');assert.match((await check('contact'))[1],/À savoir Dernier contact · il y a 24 heures/);

  // Fiche discordante : le grave d’abord, un seul bouton principal, et un geste qui ne coche rien.
  await t.open(2);
  assert.deepEqual(await t.rows(),[['status','bad'],['audit','warn'],['inventory','warn'],['agent','warn']]);
  assert.equal(await page.locator('#fcWatch button.gradient').count(),1);assert.equal(await page.locator('#fcWatch .rs-row').first().locator('button.gradient').count(),1);
  for(const row of await page.locator('#fcWatch .rs-row').all())assert.match(await row.innerText(),/(Relevé WAPT|Inventaire de l’agent)/);
  await page.locator('#fcComplete').focus();await page.keyboard.press('Enter');
  await t.answer('inventory',{uuid:uuid(3),text:'Synthèse',tree:tree({host_metrics:{last_bootup_time:new Date(Date.now()-41*86400000).toISOString(),local_drives:{C:{Size:255e9,FreeSpace:5e9,DriveType:3}}}}),inventory:new Date(Date.now()-80*3600000).toISOString()});
  await t.answer('updates',{uuid:uuid(3),packages:[{name:'Correctif',version:'KB1',status:'Non installée'}]});
  await t.answer('host',{uuid:uuid(3),packages:[{name:'demo-outil',version:'1.0-1',status:'ERROR'},{name:'demo-lecteur',version:'1.0-1',status:'OK'}]});
  assert.deepEqual(await t.rows(),[['status','bad'],['disk','bad'],['audit','warn'],['inventory','warn'],['agent','warn'],['boot','warn'],['updates','warn']]);
  assert.match(await t.text('#fcWatch [data-check=status]'),/Grave État WAPT · .*demo-outil/);assert.match(await t.text('#fcWatch [data-check=disk]'),/Inventaire de l’agent/);
  assert.equal(await page.locator('#fcWatch button.gradient').count(),1,'Un seul geste mis en avant');assert.equal(await page.locator('#fcComplete').count(),0);
  assert.equal(await t.focused(),'fcWatch','Le bouton n’est plus utile, le clavier reste sur sa carte');
  assert.match(await t.text('#hostFacts'),/1 erreur/);
  await page.locator('#fcCompareRead').focus();await page.keyboard.press('Enter');await t.answer('DirectoryCard',{},{ok:false,error:'Accès refusé par l’annuaire fictif.'});
  assert.equal(await t.focused(),'fcCompareRead','Après un refus, le clavier reste sur le bouton redessiné');await page.keyboard.press('Enter');await t.answer('DirectoryCard',{Name:'PC-LAB-0003',DNS:'pc-lab-0003.wxdemo.local',DN:'CN=PC-LAB-0003,OU=Ouest,DC=wxdemo,DC=local',Enabled:false,OS:'Windows 10',Changed:'',Groups:[]});
  assert.deepEqual((await t.rows()).slice(0,3),[['status','bad'],['disk','bad'],['directory','bad']]);
  assert.deepEqual((await compared()).map(([k,v])=>[k,v.replace(/^\S\s*(?=[A-ZÀ-Ý])/,'')]),[['name','Identique'],['unit','Différent'],['system','Différent'],['active','À vérifier'],['changed','Pour information']]);
  assert.match(await t.text('#fcCompare [data-compare=unit]'),/OU=Est,DC=wxdemo,DC=local OU=Ouest,DC=wxdemo,DC=local/);
  assert.match(await t.text('#fcCompare [data-compare=changed]'),/^Modification Inventaire · .* – Pour information$/,'La date de WAPT est celle de l’inventaire');
  assert.equal(await t.focused(),'fcCompare');
  // Le premier geste grave ouvre l’outil existant sur ce poste.
  await t.click('#fcWatch button.gradient');assert.equal((await t.tab()).trim(),'File et journaux');assert.equal(await page.inputValue('#target'),'pc-lab-0003.wxdemo.local');assert.equal(await t.selected(),0);
  await page.evaluate(()=>natif.waiting.length=0);

  // Fiche incomplète : inconnu, jamais en ordre.
  await t.open(3,'Résumé');
  assert.deepEqual(await t.rows(),[['status','unknown'],['contact','unknown'],['inventory','unknown']]);
  assert.equal(await page.locator('#fcWatch button.gradient').count(),0);assert.match(await t.text('#fcWatch'),/Inconnu Dernier contact · /);assert.equal((await check('audit'))[0],'unknown');assert.equal((await check('reachable'))[0],'unknown');
  // Même valeur dans Postes : un filtre, aucune case cochée.
  await t.click('#fcLinks [data-link=site]');assert.equal(await t.on(),'Postes');assert.equal(await t.selected(),0);assert.equal(await page.locator('#machineTable tbody input:checked').count(),0);
  // La fonction se coupe sans emporter la fiche.
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['findings']}})));await t.open(2);
  assert(await page.isHidden('#fcWatch'));assert(await page.isVisible('#fcIdentity'));
  await t.end()
 },

 // Historique : compléter au clavier garde le clavier dans l’onglet, même quand une lecture est refusée.
 async historique(browser){
  const t=await sheet(browser,{8:{uuid:uuid(8),user:'LABO\\autre'}}),{page}=t,inside=()=>page.evaluate(()=>!!document.activeElement.closest('#fcHistorique'));
  await t.open(0,'Historique');await page.locator('#hsRead').focus();await page.keyboard.press('Enter');assert(await inside(),'Le bouton se retire dès la demande');
  await t.answer('updates',{},{ok:false,error:'Accès refusé au compte fictif.'});assert(await inside());
  await t.answer('host',{uuid:uuid(1),packages:[{name:'demo-lecteur',version:'1.0-1',status:'OK',date:'2026-12-30T10:00:00'}]});assert(await inside());
  await t.answer('Crashes',{days:30,rows:[],events:[]});
  assert.match(await t.text('#fcHistorique'),/demo-lecteur/);assert(await inside());
  // Un nouveau relevé redessine l’onglet deux fois pendant que la page est figée.
  await t.open(1,'Historique');await page.locator('#fcHistorique button').first().focus();const button=await t.focused();assert(button);
  await t.again('31/12/2026 09:00:00');await t.regains(button);
  // Ce qui change d’un relevé au suivant se voit sur ce poste. Deux fiches au même UUID ne se racontent rien.
  await t.again('31/12/2026 09:30:00',{1:{user:'LABO\\remplaçant'}});assert.match(await t.text('#fcHistorique'),/Utilisateur modifié · LABO\\demo2 → LABO\\remplaçant/);
  await t.open(7,'Historique');await t.again('31/12/2026 10:00:00');await t.open(8,'Historique');
  assert.match(await t.text('#fcHistorique'),/^Cette fiche n’a pas d’UUID à elle seule\. Vérifiez son identité dans Postes\.$/);
  await t.end()
 },

 // Note pour ticket : aperçu, exclusions par défaut, copie de ce qui est affiché et rien d’autre.
 async ticket(browser){
  const t=await sheet(browser,{2:{status:'ERROR',ages:{contact:3,inventory:3}}},{ago:4*3600000}),{page}=t;
  await t.open(2);const sent=await t.sent(),note=()=>page.textContent('#tkNote');
  await t.click('#fcTicket');assert(await page.isVisible('#fcTicketDialog'));assert.equal(await t.focused(),'tkClose');
  assert.deepEqual(await page.locator('#tkChoices label').allInnerTexts().then(l=>l.map(v=>v.trim())),['Nom du poste','Utilisateur','Adresse IP','UUID','Unité d’annuaire','Détail du contrôle']);
  assert.equal(await page.locator('#tkChoices input:checked').count(),0);
  assert.equal((await note()).split('\n')[0],'WAPT · relevé du '+(await page.evaluate(()=>wxSource.current().stamp)).slice(0,16),'L’heure du relevé, pas celle de la note');
  assert.match(await note(),/État · Erreur/);assert.match(await note(),/Dernier contact · \d\d\/\d\d\/\d{4}/);assert.match(await note(),/À regarder · 1\nÉtat WAPT · grave\n/);assert.match(await note(),/Annuaire · non lu/);assert.match(await note(),/Service WAPT · non lu/);
  assert.doesNotMatch(await note(),/PC-LAB|demo3|192\.0\.2|00000000|OU=/i);
  assert.equal(await t.sent(),sent,'Ouvrir la note ne lit rien');
  // Le service et l’annuaire se lisent d’ici, à la demande.
  await t.click('#tkReadService');assert.deepEqual((await t.calls('Service')).map(q=>q.target),['pc-lab-0003.wxdemo.local']);assert(await page.isDisabled('#tkReadService'));
  await t.answer('Service',{state:'Arrêté',mode:'Automatique',path:'C:\\Program Files\\fictif'});
  assert.match(await note(),/Service WAPT · lu le .*\nÉtat · Arrêté\nDémarrage · Automatique$/);assert.doesNotMatch(await note(),/Program Files/);
  await t.click('#tkReadCard');await t.answer('DirectoryCard',{Name:'PC-LAB-0003',DNS:'pc-lab-0003.wxdemo.local',DN:'CN=PC-LAB-0003,OU=Est,DC=wxdemo,DC=local',Enabled:true,OS:'Windows 11',Changed:'',Groups:['GG-Fictif']});
  assert.match(await note(),/Annuaire · lu le .*\nCompte ordinateur · actif\nSystème · Windows 11\nModifié · –\nPar rapport à WAPT · nom identique, unité identique, système identique/);assert.doesNotMatch(await note(),/OU=|GG-Fictif/);
  assert.match(await t.text('.tk-reads'),/^Annuaire · lu à \d\d:\d\d Relire/);
  // Un refus se lit dans la fenêtre, et la lecture précédente reste avec son heure.
  // Le bouton est grisé le temps de lire : le clavier attend sur « Fermer », puis lui revient.
  for(const [button,name,error,want] of [['tkReadCard','DirectoryCard','Accès refusé par l’annuaire fictif.',/Annuaire · lu à \d\d:\d\d · Accès refusé par l’annuaire fictif\. Relire/],['tkReadService','Service','Service fictif injoignable.',/Service WAPT · lu à \d\d:\d\d · Service fictif injoignable\. Relire/]]){
   await page.locator('#'+button).focus();await page.keyboard.press('Enter');await t.waiting(name);await page.waitForFunction(()=>document.activeElement.id==='tkClose');
   await t.answer(name,{},{ok:false,error});assert.match(await t.text('.tk-reads'),want);assert(!await page.isDisabled('#'+button));assert.equal(await t.focused(),button)
  }
  assert.match(await note(),/État · Arrêté/);
  // Chaque case ajoute sa seule donnée.
  for(const [key,rule] of Object.entries({ip:/Adresse IP · 192\.0\.2\.3/,uuid:/UUID · 00000000-0000-4000-8000-000000000003/,user:/Utilisateur · LABO\\demo3/,ou:/Unité · OU=Est,DC=wxdemo,DC=local/,name:/Poste · pc-lab-0003\.wxdemo\.local/})){
   assert.doesNotMatch(await note(),rule);await page.check('#tkWith-'+key);assert.match(await note(),rule);
   await t.click('#tkCopy');assert.equal(await t.copied(),await note());await page.uncheck('#tkWith-'+key);assert.doesNotMatch(await note(),rule)
  }
  await page.check('#tkWith-name');await page.keyboard.press('Escape');assert(await page.isHidden('#fcTicketDialog'));
  // Le choix ne passe ni à la note suivante, ni au poste suivant. Le service lu non plus.
  await t.open(4);await t.click('#hostAct');await t.click('#wxMenu [data-command=ticket]');
  assert.equal(await page.locator('#tkChoices input:checked').count(),0);assert.match(await note(),/Service WAPT · non lu/);assert.match(await note(),/Annuaire · non lu/);
  // Une réponse en retard ne remplit pas la note d’un autre poste.
  await t.click('#tkReadService');await t.click('#tkClose');await t.open(5);await t.click('#fcTicket');
  assert(!await page.isDisabled('#tkReadService'),'La lecture de l’autre poste ne bloque pas celui-ci');
  await t.answer('Service',{state:'Arrêté',mode:'Manuel'});assert.match(await note(),/Service WAPT · non lu/);
  // Fermée puis rouverte pour le même poste, la note retrouve la lecture partie.
  await t.click('#tkReadService');await t.click('#tkClose');await t.click('#fcTicket');
  assert.match(await t.text('.tk-reads'),/Service WAPT · lecture en cours…/);assert(await page.isDisabled('#tkReadService'));
  await t.answer('Service',{state:'Démarré',mode:'Manuel'});assert.match(await note(),/État · Démarré\nDémarrage · Manuel$/);assert(!await page.isDisabled('#tkReadService'));
  // Une réponse arrivée fenêtre fermée ne laisse pas le bouton bloqué.
  await t.click('#tkReadService');await t.click('#tkClose');await t.answer('Service',{state:'Démarré',mode:'Manuel'});assert.match(await t.status(),/Résultat écarté\.$/);await t.click('#fcTicket');
  assert(!await page.isDisabled('#tkReadService'));assert.match(await note(),/Service WAPT · non lu/);
  await t.click('#tkClose');
  // L’annuaire est déjà demandé depuis la fiche : la note suit cette lecture, sans en lancer une autre.
  const asked=(await t.calls('DirectoryCard')).length;await t.click('#fcCompareRead');await t.waiting('DirectoryCard');await t.click('#fcTicket');await t.click('#tkReadCard');
  assert.match(await t.text('.tk-reads'),/^Annuaire · lecture en cours… Lire/);await t.answer('DirectoryCard',{},{ok:false,error:'Accès refusé par l’annuaire fictif.'});
  assert.match(await t.text('.tk-reads'),/^Annuaire · Accès refusé par l’annuaire fictif\. Lire/);assert.equal((await t.calls('DirectoryCard')).length,asked+1);
  await t.click('#tkClose');
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['ticket']}})));
  assert(await page.isHidden('#fcTicket'));assert.notEqual(await page.evaluate(()=>wxTicket.open()),true);assert(await page.isHidden('#fcTicketDialog'));
  await t.end()
 }
};

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true}),only=process.argv.slice(2);
 try{
  for(const [name,run] of Object.entries(suites))if(!only.length||only.includes(name)){
   try{await run(browser)}catch(err){console.error('Échec · '+name);throw err}
  }
  console.log('Fiche en onglets, constats et note pour ticket OK')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
