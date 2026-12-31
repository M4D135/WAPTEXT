'use strict';
// Remplacer un poste : choix dans Postes, comparaison, étapes. Le parc est fictif et contient un homonyme.
// Les règles de comparaison sont éprouvées dans test-remplacer.js.
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const {start}=require('./natif-lectures.js');

const uuid=n=>'00000000-0000-4000-8000-'+String(n).padStart(12,'0'),NEW='pc-lab-0005.wxdemo.local';
const lots=(...rows)=>rows.map(([name,version,over={}])=>({name,version,status:'OK',audit:'OK',...over}));
const LISTS={
 1:{host:lots(['pc-lab-0001.wxdemo.local','4'],['demo-navigateur','120.0-1'],['demo-lecteur','3.2-1'],['demo-agent','2.7-4']),
  software:lots(['VLC media player','3.0.20',{status:'VideoLAN'}],['Mozilla Navigateur (x64 fr)','120.0',{status:'Mozilla',package:'demo-navigateur'}])},
 5:{host:lots([NEW,'1'],['demo-agent','2.7-4'],['demo-navigateur','121.0-1']),software:lots(['Mozilla Navigateur (x64 fr)','121.0',{status:'Mozilla',package:'demo-navigateur'}])}
};
const card=(n,ou,...groups)=>({Name:'PC-LAB-000'+n,DNS:'pc-lab-000'+n+'.wxdemo.local',DN:'CN=PC-LAB-000'+n+','+ou+',DC=wxdemo,DC=local',Enabled:true,OS:'Windows 11',Groups:groups.map(g=>'CN='+g+',OU=Groupes,DC=wxdemo,DC=local'),GroupsPartial:false});

async function desk(browser,options={}){
 const t=await start(browser,{count:12,clock:true,...options}),{page}=t;
 // PC-LAB-0001 est l’ancien poste. La fiche 9 porte le même nom court que PC-LAB-0005, dans un autre domaine.
 t.reread=async(edits={},count=12)=>{
  await page.evaluate(edits=>{
   natif.base??=natif.park;
   natif.park=()=>{const d=natif.base();for(const [i,row] of Object.entries(edits))if(d.hosts[i])Object.assign(d.hosts[i],row);return d};
   wxSource.hosts(()=>{},true)
  },{0:{ou:'OU=Postes,OU=Ouest,DC=wxdemo,DC=local',site:'OU'},8:{name:'PC-LAB-0005',fqdn:'pc-lab-0005.autre.local'},...edits});
  await t.answer('hosts',{ready:true,count,stamp:'12/10/2026 08:00:00'});await t.apply(count)
 };
 await t.reread();
 t.host=n=>page.evaluate(n=>wxSource.current().hosts[n-1].uuid,n);
 // Cocher dans Postes, comme le technicien.
 t.tick=async(...ns)=>{await page.evaluate(ns=>{
  const {hosts,revision}=wxSource.current();wxPostes.focus(ns.map(n=>hosts[n-1]),'Essai');wxPostes.useBatch(ns.map(n=>wxSource.hostIndex(hosts[n-1])),revision)
 },ns)};
 t.gesture=(n,id='replace')=>page.evaluate(([n,id])=>{const g=wxGestes.of('host',wxSource.current().hosts[n-1]).find(g=>g.id===id);return g&&{reason:g.reason||''}},[n,id]);
 t.begin=async()=>{
  await page.evaluate(()=>wxFiche.open(wxSource.current().hosts[0],'Résumé'));
  await t.click('#hostAct');await page.locator('button:visible',{hasText:'Remplacer par…'}).click();assert.equal(await t.on(),'Postes')
 };
 // Chaque liste arrive avec l’UUID du poste demandé, dans l’ordre des demandes.
 t.lists=async(over={})=>{
  for(let i=0;i<4;i++){
   await page.waitForFunction(()=>natif.waiting.some(q=>['host','software'].includes(q.op)));
   const q=await page.evaluate(()=>{const {op,arg}=natif.waiting.find(q=>['host','software'].includes(q.op));return {op,arg}}),n=Number(q.arg.slice(-2));
   await t.answer(q.op,over[n+q.op]||{uuid:q.arg,packages:LISTS[n][q.op]})
  }
 };
 t.compare=async()=>{await t.begin();await t.tick(5);await t.click('#rpGo');assert.equal(await t.on(),'Remplacement')};
 t.step=async key=>{const n=page.locator('[data-step='+key+']');return [await n.getAttribute('data-state'),(await n.innerText()).replace(/\s+/g,' ')]};
 // Tout ce que la page a demandé, hors relevé du parc et réglages d’affichage.
 t.sent=()=>page.evaluate(()=>natif.calls.filter(q=>!['SaveStyle','Taskbar','Init','SavePins'].includes(q.action)&&!['probe','connect','hosts','apply'].includes(q.op)).map(q=>[q.op||q.action,q.arg||q.target]));
 return t
}

const suites={
 // Un seul poste coché, reconnu par son UUID et son nom DNS. Rien ne part vers le parc.
 async choix(browser){
  const t=await desk(browser),{page}=t;
  await t.begin();const before=await t.sent();
  assert.match(await t.text('#rpBar'),/^Remplacer PC-LAB-0001 Cochez le nouveau poste, et lui seul/);
  assert(await page.locator('#rpGo').isDisabled());assert.match(await page.getAttribute('#rpGo','data-why'),/Cochez/);
  assert.equal(await page.evaluate(()=>wxPostes.checked()),0,'Rien n’est coché d’avance');
  await t.tick(1);assert.match(await t.text('#rpBar'),/C’est l’ancien poste/);assert(await page.locator('#rpGo').isDisabled());
  await t.tick(5,6);assert.match(await t.text('#rpBar'),/2 postes sont cochés\. Gardez seulement le nouveau/);assert(await page.locator('#rpGo').isDisabled());
  // Deux fiches au même nom court : le nom DNS et l’UUID disent laquelle est cochée.
  await t.tick(9);assert.match(await t.text('#rpBar'),new RegExp('pc-lab-0005\\.autre\\.local · UUID '+uuid(9)));
  await t.tick(5);assert.match(await t.text('#rpBar'),new RegExp(NEW.replaceAll('.','\\.')+' · UUID '+uuid(5)+'.*Comparer avec PC-LAB-0005'));
  await t.shot('remplacer-choix');
  // Ailleurs, le rappel reste et propose de revenir au choix.
  await page.evaluate(()=>show('Parc'));assert(await page.locator('#rpBar button',{hasText:'Ouvrir Postes'}).isVisible());
  await page.locator('#rpBar button',{hasText:'Abandonner'}).click();assert(await page.locator('#rpBar').isHidden());
  assert.deepEqual(await t.sent(),before);
  // Un UUID partagé ou un nom DNS en double bloque, avec sa raison.
  await t.reread({5:{uuid:uuid(7)},10:{fqdn:NEW}});
  assert.match((await t.gesture(6)).reason,/UUID à vérifier/);assert.equal((await t.gesture(1)).reason,'');
  await t.begin();await t.tick(5);assert.match(await t.text('#rpBar'),/Deux fiches portent le nom DNS/);assert(await page.locator('#rpGo').isDisabled());
  await t.end()
 },
 // Les deux colonnes, les listes datées, les absences et ce qui n’a pas pu être lu.
 async comparaison(browser){
  const t=await desk(browser),{page}=t;
  await t.compare();
  assert.deepEqual((await t.sent()).filter(([op])=>['host','software'].includes(op)).sort(),[['host',uuid(1)],['host',uuid(5)],['software',uuid(1)],['software',uuid(5)]],'Chaque liste se lit une fois, par UUID');
  assert.equal((await t.step('packages'))[0],'unread');assert.doesNotMatch((await t.step('packages'))[1],/\b0\b|ne manque/);
  await t.lists();
  assert.match(await t.text('#rpDesk'),new RegExp('Ancien poste PC-LAB-0001 .*'+uuid(1)+'.*Nouveau poste PC-LAB-0005 .*'+uuid(5),'i'));
  let s=await t.step('packages');assert.equal(s[0],'todo');assert.match(s[1],/1 paquet absent du nouveau poste\. demo-lecteur · 3\.2-1/);
  assert.doesNotMatch(s[1],/pc-lab-0001/,'Le paquet propre à l’ancien poste ne se reporte pas');
  s=await t.step('software');assert.match(s[1],/1 logiciel absent.* VLC media player · 3\.0\.20/);assert.doesNotMatch(s[1],/Mozilla/);
  s=await t.step('move');assert.equal(s[0],'todo');assert.match(s[1],/OU=Postes,OU=Ouest,DC=wxdemo,DC=local/);
  assert.deepEqual((await t.step('groups')).map(v=>v.slice(0,42)),['unread','○ Non lu Groupes Active Directory Groupes ']);
  assert.match(await t.status(),/Comparaison à jour/);
  // L’annuaire se lit sur demande, un objet par poste.
  await t.click('#rpDirectory');
  assert.deepEqual((await t.sent()).filter(([op])=>op==='DirectoryCard').map(([,target])=>target),['pc-lab-0001.wxdemo.local',NEW]);
  await t.answer('DirectoryCard',card(1,'OU=Postes,OU=Ouest','Impression accueil','Tous les postes'));
  await t.answer('DirectoryCard',card(5,'OU=Est','Tous les postes'));
  s=await t.step('groups');assert.equal(s[0],'todo');assert.match(s[1],/1 groupe direct absent du nouveau poste\..*Impression accueil/);
  assert.match(await t.text('#rpGrid'),/Dernier contact .* Paquets WAPT 2 écarts · 1 identique · Ancien lu à 08:00, nouveau à 08:00/);
  assert.doesNotMatch(await t.text('#rpGrid'),/TO-UPGRADE|demo-agent/);
  await page.uncheck('#rpGaps');assert.match(await t.text('#rpGrid'),/demo-agent 2\.7-4 2\.7-4 Identique/);assert.equal(await page.evaluate(()=>document.activeElement.id),'rpGaps');
  await t.shot('remplacer');
  // Relecture : un refus garde la liste précédente et le dit. Une liste partielle ne prouve pas une absence.
  await t.click('#rpLists');
  await t.lists({'5host':{error:'Droits insuffisants.',closed:false},'5software':{uuid:uuid(5),packages:LISTS[5].software,warning:'Liste incomplète.'}});
  s=await t.step('packages');assert.equal(s[0],'todo');assert.match(s[1],/Droits insuffisants/);assert.match(s[1],/demo-lecteur/);
  assert.match((await t.step('software'))[1],/Une liste est vide ou partielle/);assert.match(await t.status(),/Comparaison incomplète · Droits insuffisants/);
  // Une réponse d’un autre poste n’entre jamais dans la comparaison.
  await t.click('#rpLists');await t.lists({'5host':{uuid:uuid(9),packages:lots(['demo-lecteur','9'])}});
  assert.match((await t.step('packages'))[1],/demo-lecteur · 3\.2-1/);
  // Une liste vide du nouveau poste : tout paraît absent, et l’étape dit que ce n’est qu’un indice.
  await t.click('#rpLists');await t.lists({'5host':{uuid:uuid(5),packages:[]}});
  assert.match((await t.step('packages'))[1],/3 paquets absents du nouveau poste\. Traitez-les un par un\. .*n’est qu’un indice/);
  await t.end()
 },
 // Chaque étape ouvre un écran existant, avec le nouveau poste pour cible, et n’envoie rien.
 async etapes(browser){
  const t=await desk(browser),{page}=t;
  await t.compare();await t.lists();
  await t.click('#rpDirectory');await t.answer('DirectoryCard',card(1,'OU=Postes,OU=Ouest','Impression accueil'));await t.answer('DirectoryCard',card(5,'OU=Est','Tous les postes'));
  // L’en-tête vise encore l’ancien poste : une étape doit d’abord changer de cible.
  const open=async selector=>{
   await page.evaluate(()=>{show('Remplacement');wxSource.selectTarget(wxSource.current().hosts[0])});
   const before=await t.sent();
   await page.locator(selector).click();
   assert.equal(await page.inputValue('#target'),NEW,selector);assert(await page.locator('#rpBar button',{hasText:'Revenir à la comparaison'}).isVisible());
   return (await t.sent()).slice(before.length)
  };
  assert.deepEqual(await open('[data-step=move] button'),[]);assert.equal(await t.on(),'Ou');
  assert.equal(await page.inputValue('#ouSearch'),'OU=Postes,OU=Ouest,DC=wxdemo,DC=local');assert.equal(await page.inputValue('#ouSite'),'OU');
  // Le filtre posé avant le chargement sert encore quand les unités arrivent. La destination reste à choisir.
  const unit=(Code,Name,DN)=>({Code,Name,Area:'',DN,Services:[]});
  await t.click('#Ou [data-job=Names]');
  await t.answer('Names',{SiteDetails:[unit('OU','Site Ouest','OU=Postes,OU=Ouest,DC=wxdemo,DC=local'),unit('ES','Site Est','OU=Est,DC=wxdemo,DC=local')],Sites:['OU','ES'],Services:['001'],PreprodService:'808'});
  assert.equal(await page.inputValue('#ouSearch'),'OU=Postes,OU=Ouest,DC=wxdemo,DC=local');
  assert.deepEqual(await page.locator('#ouCatalogue button[data-code] span').allInnerTexts(),['Site Ouest']);
  for(const [name,op] of [['Installer…','install'],['Auditer…','auditPackage']]){
   assert.deepEqual(await open('[data-step=packages] li:first-child button:has-text("'+name+'")'),[]);assert.equal(await t.on(),'deploiement');
   assert.equal(await page.inputValue('#deploy-package'),'demo-lecteur');assert.equal(await page.getAttribute('[data-deploy-op='+op+']','aria-pressed'),'true');
   assert.deepEqual(await page.evaluate(()=>wxPostes.selected().map(h=>h.uuid)),[uuid(5)],'Un seul poste, le nouveau')
  }
  assert.deepEqual(await open('[data-step=software] li button'),[]);assert.equal(await t.on(),'Depot');assert.equal(await page.inputValue('#dpSearch'),'vlc');
  // L’Explorateur AD cherche le nouveau poste. C’est une lecture locale du formulaire, sans écriture.
  const link=await open('[data-step=groups] button');assert.equal(await t.on(),'Annuaire');
  assert(link.every(([op])=>['prefillComputer','Studio'].includes(op)),JSON.stringify(link));
  const q=await page.evaluate(()=>natif.calls.findLast(q=>q.action==='Studio').form);assert.equal(Number(q.key),await page.evaluate(()=>wxSource.hostIndex(wxSource.current().hosts[4])));
  await t.answer('Studio',{html:'<p>Essai</p>'});
  assert.deepEqual(await open('#rpRename'),[]);assert.equal(await t.on(),'Renommer');
  await page.evaluate(()=>show('Remplacement'));await t.click('#rpOpen');assert.equal(await t.on(),'Accueil');assert.equal(await page.inputValue('#target'),NEW);
  // D’autres postes cochés : la sélection du technicien n’est pas remplacée.
  await t.tick(2,3);await page.evaluate(()=>show('Remplacement'));
  await page.locator('[data-step=packages] li button').first().click();assert.equal(await t.on(),'Remplacement');assert.match(await t.status(),/D’autres postes sont cochés/);
  assert.deepEqual(await page.evaluate(()=>wxPostes.selected().length),2);
  // Du début à la fin : l’ancien poste n’a reçu que des lectures.
  const old=(await t.sent()).filter(([,at])=>[uuid(1),'pc-lab-0001.wxdemo.local'].includes(at)).map(([op])=>op);
  assert.deepEqual([...new Set(old)].sort(),['DirectoryCard','host','software']);
  await t.end()
 },
 // Nouveau relevé, poste disparu, autre compte, fonction coupée.
 async suite(browser){
  const t=await desk(browser),{page}=t;
  await t.compare();await t.lists();
  await t.reread({4:{version:'2.7.0'}});
  assert.match((await t.step('packages'))[1],/demo-lecteur/,'Un relevé plus récent garde les listes lues');assert.match(await t.text('#rpGrid'),/2\.7\.0/);
  // Son UUID apparaît sur une autre fiche : il n’a pas disparu, il est à départager. Rien ne s’ouvre.
  for(const [at,name] of [[5,'du nouveau poste'],[1,'de l’ancien poste']]){
   await t.reread({6:{uuid:uuid(at)}});assert.match(await t.text('#rpState'),new RegExp('^UUID '+name+' partagé par plusieurs fiches'));
   assert.equal(await page.locator('.rp-step button:enabled').count(),0);assert(await page.isDisabled('#rpLists'))
  }
  // Le nouveau poste sort du relevé : plus aucune étape ne s’ouvre.
  await t.reread({},4);
  assert.match(await t.text('#rpState'),/n’est plus dans le relevé affiché/);
  assert.equal(await page.locator('.rp-step button:enabled').count(),0);await t.click('#rpOpen');assert.equal(await t.on(),'Remplacement');
  await t.reread();assert.match(await t.text('#rpState'),/points à voir/,'Il revient avec son UUID');
  // Coupée dans Fonctionnalités : ni rappel, ni geste, ni page.
  await page.evaluate(()=>{show('Parc');dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['Remplacement']}}))});
  assert(await page.locator('#rpBar').isHidden());assert.equal(await t.gesture(1),undefined);
  await page.evaluate(()=>show('Remplacement'));assert.equal(await t.on(),'Parc');
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:[]}})));assert(await page.locator('#rpBar').isVisible());
  // Un autre compte n’hérite de rien.
  await page.evaluate(()=>{const s=wxSource.current();s.user='second';dispatchEvent(new CustomEvent('wxData',{detail:s}))});
  assert(await page.locator('#rpBar').isHidden());assert.equal(await page.evaluate(()=>document.querySelector('#Remplacement').textContent+document.querySelector('#rpBar').textContent),'');
  await page.evaluate(()=>show('Remplacement'));assert.match(await t.text('#rpDesk'),/Aucun remplacement en cours/);
  await t.end()
 }
};
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true}),wanted=process.argv.slice(2);
 try{for(const [name,run] of Object.entries(suites))if(!wanted.length||wanted.includes(name)){await run(browser);console.log('ok',name)}}
 finally{await browser.close()}
 console.log('Remplacer un poste · réussi')
})().catch(e=>{console.error(e);process.exitCode=1});
