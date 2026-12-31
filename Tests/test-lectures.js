'use strict';
// La page reste utilisable pendant les lectures. Chaque réponse retrouve la demande,
// la vue et le poste qui l’attendent, dans n’importe quel ordre.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium}=require('playwright');
const go=require('./navigation.js'),{start}=require('./natif-lectures.js');

const host=n=>'PC-LAB-'+String(n).padStart(4,'0'),fqdn=n=>host(n).toLowerCase()+'.wxdemo.local';
// Une vue Annuaire réduite à ce que la suite observe. L’opération suit le bouton choisi.
const directory=(text,extra='')=>'<form class="ad-query"><label>Recherche<input name="query" value=""></label>'+
 '<button type="button" data-op="search">Rechercher</button><button type="button" data-op="adHealth">État</button></form><p class="resultat">'+text+'</p>'+extra;
const studio=(module,html,revision,extra={})=>({module,html,revision,...extra});

const suites={
 // Un parc lent. Le technicien change de vue, cherche, trie et ouvre une fiche.
 async naviguer(browser){
  const t=await start(browser),{page}=t;
  await t.click('#dash-refresh');await t.waiting('hosts');
  const state=()=>page.evaluate(()=>({locked:locked(),busy:wxBusy(),revision:wxSource.current().revision,count:wxSource.current().hosts.length,
   inert:[...document.querySelectorAll('aside,header,main,.page:not([hidden])')].some(n=>n.inert),aria:$('main').getAttribute('aria-busy')}));
  const free={locked:false,busy:true,revision:1,count:40,inert:false,aria:'false'};
  assert.deepEqual(await state(),free);
  const [read]=await t.reads();
  assert.deepEqual([read.action,read.op,read.lane,read.page,read.label,read.canStop],['Api','hosts','wapt','Parc','Postes du parc',true]);
  await go(page,'Postes');
  await page.fill('#machineQuery','pc-lab-003');
  await page.waitForFunction(()=>document.querySelectorAll('#machineTable tbody tr').length===10);
  const names=()=>page.locator('#machineTable tbody tr td:nth-child(2) button').allTextContents();
  const before=await names();
  await page.locator('#machineTable thead th:nth-child(2) button.link').click();
  await page.waitForFunction(first=>document.querySelector('#machineTable tbody td:nth-child(2) button').textContent!==first,before[0]);
  assert.deepEqual(await names(),[...before].reverse());
  await page.locator('#machineTable tbody td:nth-child(2) button').first().click();
  assert.equal(await t.on(),'Accueil');
  const target=await page.inputValue('#target');
  assert.match(target,/^pc-lab-003\d\.wxdemo\.local$/);
  assert.match(await t.text('#hostDetails'),/2\.6\.1/);
  assert.deepEqual(await state(),free);
  assert.equal((await t.calls('hosts')).length,1);
  await t.shot('lectures-fiche-pendant');

  // Rust prépare le relevé. La page le demande, puis reste sur la fiche ouverte.
  await t.answer('hosts',{ready:true,count:44,stamp:'31/12/2026 08:00:00'});
  await t.apply(44);
  const [apply]=await t.calls('apply');
  assert.equal(apply.staged,read.rid);
  assert.equal(await t.on(),'Accueil');assert.equal(await page.inputValue('#target'),target);
  assert.equal(await t.status(),'Relevé du parc affiché · 44 postes.');
  assert.deepEqual(await t.reads(),[]);
  await t.end()
 },

 // Deux lectures partent ensemble et reviennent dans le désordre.
 async desordre(browser){
  const t=await start(browser),{page}=t;
  await go(page,'Depot');await t.click('#depotRefresh');
  await go(page,'Serveur');await t.click('#sv-load');
  assert.deepEqual((await t.reads()).map(r=>r.op),['catalog','server']);
  await t.answer('server',{server:'https://wapt.exemple.invalid',stamp:'31/12/2026 08:01:00',health:{version:'2.6.1 fictive'},checks:[]});
  assert.match(await t.text('#serverDesk'),/2\.6\.1 fictive/);
  assert.deepEqual((await t.reads()).map(r=>r.op),['catalog']);
  assert.equal(await t.status(),'Serveur WAPT · Informations du serveur reçues.');
  await t.answer('catalog',{packages:[{name:'demo-alpha',version:'1.0-1'},{name:'demo-beta',version:'2.0-1'}]});
  assert.equal(await t.on(),'Serveur');
  assert.match(await t.status(),/^Dépôt WAPT · Lecture terminée · 2 lignes\.$/);
  // Le résultat attend dans la vue qui l’a demandé.
  await t.click('#footerAction');
  assert.equal(await t.on(),'Depot');
  assert.match(await t.text('#depotContent'),/demo-alpha.*demo-beta/);

  // Deux listes du même poste. Chaque onglet garde la sienne, quel que soit l’ordre des réponses.
  await page.evaluate(n=>wxSource.open(wxSource.current().hosts[n]),0);
  await t.click('#hostPackages');await t.click('#hostSoftware');
  assert.deepEqual((await t.reads()).map(r=>r.op),['host','software']);
  await t.answer('software',{packages:[{name:'Logiciel fictif',version:'4.2'}]});
  await t.answer('host',{packages:[{name:'paquet-en-retard',version:'1'}]});
  assert.match(await t.text('#hostApps'),/Logiciel fictif/);
  assert.doesNotMatch(await t.text('#hostApps'),/paquet-en-retard/);
  assert.equal(await t.status(),'Paquets du poste · PC-LAB-0001 · Lecture terminée · 1 ligne.');
  await t.click('#hostPackages');assert.match(await t.text('#hostApps'),/paquet-en-retard/);assert.equal((await t.calls('host')).length,1);

  // La même lecture demandée deux fois n’interroge le serveur qu’une fois et sert les deux.
  await page.evaluate(()=>{window.seen=[];wxSource.catalog(()=>seen.push('a'));wxSource.catalog(()=>seen.push('b'))});
  assert.equal((await t.calls('catalog')).length,2);
  await t.answer('catalog',{packages:[]});
  assert.deepEqual(await page.evaluate(()=>seen),['a','b']);

  // Un résultat qui ouvrirait sa vue attend un clic quand une autre est affichée.
  await go(page,'Parc');await page.evaluate(()=>wxSource.server(()=>show('Serveur')));
  await go(page,'Postes');await t.answer('server',{health:{version:'3'},checks:[]});
  assert.equal(await t.on(),'Postes');
  assert.equal(await t.status(),'Serveur WAPT · Résultat prêt dans Serveur.');
  await t.click('#footerAction');assert.equal(await t.on(),'Serveur');
  await t.end()
 },

 // Un ancien natif ne numérote pas. La réponse va à la plus ancienne demande de la même action.
 async sansNumero(browser){
  const t=await start(browser,{rid:false}),{page}=t;
  await page.evaluate(()=>{window.seen=[];wxSource.catalog(d=>seen.push(['catalog',d.packages.length]));wxSource.server(d=>seen.push(['server',d.health.version]))});
  await t.answer('catalog',{packages:[{name:'demo',version:'1'}]});
  await t.answer('server',{health:{version:'2'},checks:[]});
  assert.deepEqual(await page.evaluate(()=>seen),[['catalog',1],['server','2']]);
  // Sans numéro, le relevé complet s’applique directement, sans « apply ».
  await t.click('#dash-refresh');
  await t.waiting('hosts');
  await page.evaluate(()=>{const q=natif.take('hosts');natif.revision++;natif.count=41;natif.reply(q,natif.park())});
  assert.equal(await page.evaluate(()=>wxSource.current().hosts.length),41);
  assert.equal((await t.calls('apply')).length,0);
  await t.end()
 },

 // Arrêter une lecture laisse l’autre se terminer.
 async arreter(browser){
  const t=await start(browser),{page}=t;
  await page.evaluate(()=>{window.seen=[];wxSource.catalog(()=>seen.push('catalog'));wxSource.server(()=>seen.push('server'))});
  const [catalog,server]=await t.reads();
  const stop=page.locator('.bar-read[data-rid="'+catalog.rid+'"] .bar-stop');
  await stop.click();await stop.evaluate(n=>n.click());
  assert.equal(await page.evaluate(rid=>wxReads.stop(rid),catalog.rid),false);
  assert.deepEqual((await t.calls('Stop')).map(q=>[q.action,q.rid]),[['Stop',catalog.rid]]);
  assert.equal(await stop.getAttribute('aria-disabled'),'true');
  assert.deepEqual((await t.reads()).map(r=>[r.rid,r.stopping,r.canStop]),[[catalog.rid,true,false],[server.rid,false,true]]);
  await t.answer('catalog',{error:'Opération arrêtée.',closed:false,stopped:true});
  assert.equal(await t.status(),'Dépôt WAPT · Opération arrêtée.');assert.equal(await t.kind(),'warn');
  assert.deepEqual((await t.reads()).map(r=>r.rid),[server.rid]);
  await t.answer('server',{health:{version:'2'},checks:[]});
  assert.deepEqual(await page.evaluate(()=>seen),['server']);
  assert(await page.evaluate(()=>!!wxSource.current()),'Arrêter une lecture ne ferme pas la session');
  await t.end()
 },

 // Une lecture ratée ne modifie ni l’écran ni la sélection.
 async echec(browser){
  const t=await start(browser),{page}=t;
  await go(page,'Postes');
  await page.fill('#machineQuery','PC-LAB-000');
  await page.waitForFunction(()=>document.querySelectorAll('#machineTable tbody tr').length===9);
  for(const n of [1,4])await page.locator('#machineTable tbody tr input[type=checkbox]').nth(n).check();
  await page.evaluate(()=>{window.before=wxSource.current()});
  const kept=()=>page.evaluate(()=>[document.body.dataset.page,wxSource.current()===before,wxPostes.selected().map(h=>h.name),$('machineQuery').value,
   document.querySelectorAll('#machineTable tbody tr').length]);
  const expected=['Postes',true,[host(2),host(5)],'PC-LAB-000',9];
  assert.deepEqual(await kept(),expected);
  for(const [data,extra,text] of [[{error:'Serveur injoignable.',closed:false},{},'Relevé du parc non terminé. Serveur injoignable.'],
   [{},{ok:false,error:'Lecture refusée.'},'Relevé du parc non terminé. Lecture refusée.']]){
   await t.click('#machineRefresh');
   await t.answer('hosts',data,extra);
   assert.deepEqual(await kept(),expected);
   assert.equal(await t.status(),text);assert.equal(await t.kind(),'error');
   assert.deepEqual(await t.reads(),[])
  }
  // Le relevé préparé a disparu côté Rust. L’ancien reste entier.
  await t.click('#machineRefresh');await t.answer('hosts',{ready:true,count:40,stamp:'31/12/2026 08:00:00'});
  await t.waiting('apply');await t.answer('apply',{error:'Ce relevé n’est plus disponible.',closed:false});
  assert.deepEqual(await kept(),expected);
  assert.equal(await t.status(),'Le nouveau relevé ne s’affiche pas. Ce relevé n’est plus disponible. Le précédent reste en place.');

  // Seule une vraie fermeture vide l’écran. Les autres lectures s’arrêtent avec elle.
  await page.evaluate(()=>{window.seen=[];wxSource.catalog(()=>seen.push('catalog'))});
  const [catalog]=await t.reads();
  await t.click('#machineRefresh');
  await t.answer('hosts',{},{ok:false,error:'Session WAPT expirée.',closed:true});
  assert.equal(await page.evaluate(()=>wxSource.current()),null);
  assert.deepEqual(await t.reads(),[]);
  assert(await page.evaluate(rid=>natif.calls.some(q=>q.action==='Stop'&&q.rid===rid),catalog.rid));
  await t.answer('catalog',{packages:[]});
  assert.deepEqual(await page.evaluate(()=>seen),[],'Un résultat de l’ancienne session est jeté');
  await t.end()
 },

 // L’annuaire répond pendant que le technicien travaille ailleurs.
 async annuaire(browser){
  const t=await start(browser),{page}=t;
  await go(page,'Annuaire');
  await t.answer('open',studio('Annuaire',directory('Accueil de l’annuaire'),1));
  await page.locator('#Annuaire [name=query]').fill('demo');
  await page.locator('#Annuaire [data-op=search]').click();
  // Seule la vue qui attend le résultat est figée.
  const inert=()=>page.evaluate(()=>[...document.querySelectorAll('[inert]')].map(n=>n.id||n.dataset.studio||n.parentElement.id));
  assert.deepEqual(await inert(),[await page.evaluate(()=>{const n=document.querySelector('#Annuaire [data-studio]');return n.id||n.dataset.studio||n.parentElement.id})]);
  assert.equal(await page.getAttribute('#Annuaire [data-studio]','aria-busy'),'true');
  await go(page,'Postes');
  await page.fill('#machineQuery','PC-LAB-0012');
  await t.answer('search',studio('Annuaire',directory('Trois comptes fictifs'),1,{message:'3 comptes trouvés.'}));
  assert.equal(await t.on(),'Postes');
  assert.equal(await page.inputValue('#machineQuery'),'PC-LAB-0012');
  assert(await page.evaluate(()=>document.activeElement===$('machineQuery')),'Le focus reste dans la recherche');
  assert.equal(await t.status(),'Annuaire · 3 comptes trouvés.');
  assert.equal(await page.textContent('#Annuaire .resultat'),'Trois comptes fictifs');
  assert.deepEqual(await inert(),[]);
  const count=(await t.calls('Studio')).length;
  await t.click('#footerAction');
  assert.equal(await t.on(),'Annuaire');
  assert.equal(await t.text('#Annuaire .resultat'),'Trois comptes fictifs');
  assert.equal((await t.calls('Studio')).length,count,'Ouvrir ne relance aucune lecture');

  // Un échec revient aussi sans déplacer l’écran ni vider la vue.
  await page.locator('#Annuaire [data-op=search]').click();
  await go(page,'Parc');
  await t.answer('search',{},{ok:false,error:'Contrôleur fictif injoignable.'});
  assert.equal(await t.on(),'Parc');assert.equal(await t.kind(),'error');
  assert.equal(await t.status(),'Annuaire · Lecture de l’annuaire non terminée. Contrôleur fictif injoignable.');
  assert.equal(await page.textContent('#Annuaire .resultat'),'Trois comptes fictifs');
  // Vue affichée, le clavier retrouve le bouton utilisé.
  await go(page,'Annuaire');await t.answer('open',studio('Annuaire',directory('Trois comptes fictifs'),1));
  await page.focus('#Annuaire [data-op=search]');await page.keyboard.press('Enter');
  await page.waitForFunction(()=>document.activeElement===document.body);
  await t.answer('search',{},{ok:false,error:'Contrôleur fictif injoignable.'});
  assert.equal(await page.evaluate(()=>document.activeElement.dataset.op),'search');
  await go(page,'Parc');

  // Un transfert vers Postes remplacerait la sélection en cours. Il attend un clic.
  await go(page,'Annuaire');await t.answer('open',studio('Annuaire',directory('Retour'),1));
  await page.locator('#Annuaire [data-op=search]').click();
  await go(page,'Postes');await page.fill('#machineQuery','');
  await page.locator('#machineTable tbody tr input[type=checkbox]').nth(6).check();
  await t.answer('search',studio('Annuaire',directory('Lot'),1,{focus:[2,3],label:'Lot fictif'}));
  assert.deepEqual(await page.evaluate(()=>wxPostes.selected().map(h=>h.name)),[host(7)]);
  assert.equal(await t.status(),'Annuaire · Lot fictif · 2 postes trouvés.');
  await t.click('#footerAction');
  await page.waitForFunction(()=>document.querySelectorAll('#machineTable tbody tr').length===2);
  assert.equal(await t.on(),'Postes');
  await t.end()
 },

 // Une lecture de l’annuaire retient le relevé. Son résultat n’est pas perdu.
 async annuaireEtReleve(browser){
  const t=await start(browser),{page}=t;
  await go(page,'Annuaire');
  await t.answer('open',studio('Annuaire',directory('Accueil de l’annuaire'),1));
  await page.locator('#Annuaire [data-op=search]').click();
  await page.evaluate(()=>wxSource.hosts(()=>{},true));
  await t.answer('hosts',{ready:true,count:42,stamp:'31/12/2026 08:00:00'});
  await page.locator('#barStaged button').waitFor();
  assert.equal(await t.text('#barStaged'),'Nouveau relevé prêt Lecture en cours · Annuaire. Afficher');
  // Afficher ne coupe pas la lecture.
  await t.click('#barStaged button');
  assert.match(await t.status(),/^Le nouveau relevé s’affichera ensuite\. Lecture en cours · Annuaire\.$/);
  assert.equal((await t.calls('apply')).length,0);
  await t.answer('search',studio('Annuaire',directory('Résultat gardé'),1));
  await t.apply(42);
  assert.equal(await page.evaluate(()=>wxSource.current().revision),2);
  await t.end()
 },

 // Une confirmation garde son relevé jusqu’à la réponse.
 async confirmation(browser){
  const t=await start(browser),{page}=t;
  await page.evaluate(n=>wxSource.open(wxSource.current().hosts[n]),4);
  await t.click('#hostLoad');await t.waiting('hosts');
  await page.evaluate(()=>{show('Reboot');$('restart').click()});
  await t.waiting('Restart');
  await page.evaluate(()=>{
   const q=natif.waiting.find(q=>q.action==='Restart');
   natif.emit({action:'Confirmation',ok:true,rid:q.rid,data:{operation:'Restart',token:'jeton-fictif',question:'Redémarrer ce poste fictif ?'}})
  });
  await page.locator('#confirmDialog[open]').waitFor();
  await t.answer('hosts',{ready:true,count:43,stamp:'31/12/2026 08:00:00'});
  await page.waitForTimeout(900);
  assert.equal((await t.calls('apply')).length,0,'Aucun relevé ne change sous une confirmation');
  assert.equal(await page.evaluate(()=>wxSource.staged().reason),'Une fenêtre attend votre réponse.');
  assert.equal(await page.evaluate(()=>wxSource.current().revision),1);
  assert.equal(await t.text('#confirmText'),'Redémarrer ce poste fictif ?');
  // La fenêtre se ferme, puis la page répond : deux tours de boucle.
  await t.click('#cancelConfirm');await page.waitForFunction(()=>natif.calls.some(q=>q.action==='Decision'));
  assert.deepEqual((await t.calls('Decision')).map(q=>[q.token,q.approved]),[['jeton-fictif',false]]);
  await t.answer('Restart',{},{ok:false,error:'Action annulée.'});
  await t.apply(43);
  assert.equal(await t.on(),'Reboot');
  assert.equal(await page.inputValue('#target'),fqdn(5));
  await t.end()
 },

 // Le poste change pendant la lecture de sa fiche.
 async posteChange(browser){
  const t=await start(browser),{page}=t;
  const target=n=>page.evaluate(n=>wxSource.open(wxSource.current().hosts[n]),n-1);
  await target(1);
  await t.click('#hostPackages');
  await target(2);
  await t.answer('host',{packages:[{name:'paquet-du-premier',version:'1'}]});
  assert.equal(await page.inputValue('#target'),fqdn(2));
  assert(await page.isHidden('#hostApps'));
  assert.doesNotMatch(await page.textContent('#Accueil'),/paquet-du-premier/);
  assert.equal(await t.status(),'La cible ou le relevé a changé pendant la lecture. Résultat écarté.');assert.equal(await t.kind(),'warn');

  // Même règle pour un contrôle direct du poste.
  await page.evaluate(()=>{show('Service');send('Service')});
  assert.equal(await page.evaluate(()=>$('Service').inert),true);
  await target(3);
  assert.equal(await page.evaluate(()=>$('Service').inert),false,'La vue du nouveau poste redevient libre');
  await t.answer('Service',{state:'État du deuxième poste',mode:'',path:''});
  assert.doesNotMatch(await page.textContent('#Service'),/État du deuxième poste/);
  assert.equal(await t.status(),'Service WAPT · '+fqdn(2)+' · La cible a changé pendant la lecture. Résultat écarté.');
  await t.end()
 },

 // À la main, le relevé remplace le travail visible au clic, pas celui commencé ensuite.
 async deuxTemps(browser){
  const t=await start(browser),{page}=t;
  const list=async n=>{
   await page.evaluate(n=>wxSource.open(wxSource.current().hosts[n]),n);
   await t.click('#hostPackages');await t.answer('host',{packages:[{name:'paquet-fictif',version:'1'}]});
   assert(await page.isVisible('#hostApps'))
  };
  const ready=count=>t.answer('hosts',{ready:true,count,stamp:'31/12/2026 08:00:00'});
  await list(0);
  await t.click('#hostLoad');await ready(41);await t.apply(41);
  assert(await page.isHidden('#hostApps'),'La liste affichée avant le clic a été remplacée');
  // La même liste, ouverte après le clic, retient le relevé.
  await t.click('#hostLoad');await list(1);const first=await ready(42);
  await page.locator('#barWork').waitFor();
  assert.equal(await t.text('#barStaged'),'Nouveau relevé prêt La liste d’un poste est affichée. Voir le travail Afficher');
  assert.equal(await page.evaluate(()=>wxSource.current().hosts.length),41);
  assert(await page.isVisible('#hostApps'));
  await t.shot('lectures-releve-pret');
  // Le bouton ne disparaît pas sous un clic, même le temps d’un contrôle.
  await page.evaluate(()=>{window.gone=0;new MutationObserver(()=>{if(!$('barStaged').childElementCount)gone++}).observe($('barStaged'),{childList:true})});
  await t.click('#title');await page.waitForTimeout(500);await t.click('#title');await page.waitForTimeout(500);
  assert.equal(await page.evaluate(()=>gone),0);
  // Un second relevé remplace le premier. Un seul s’affiche.
  await page.evaluate(()=>wxSource.hosts(()=>{},true,true));const second=await ready(43);
  await page.waitForTimeout(500);
  assert.equal((await t.calls('apply')).length,1);
  await t.click('#barStaged button:last-child');await t.apply(43);
  assert.deepEqual((await t.calls('apply')).map(q=>q.staged).slice(1),[second]);assert.notEqual(first,second);
  assert.equal(await page.locator('#barStaged').innerText(),'');
  // Sans travail en cours, il s’affiche seul dès que la liste se ferme.
  await list(2);await page.evaluate(()=>wxSource.hosts(()=>{},true,true));await ready(44);
  await page.locator('#barWork').waitFor();
  await go(page,'Parc');await t.apply(44);
  // Une session fermée emporte le relevé préparé.
  await list(3);await page.evaluate(()=>wxSource.hosts(()=>{},true,true));await ready(45);
  await page.locator('#barWork').waitFor();
  const applied=(await t.calls('apply')).length;
  await page.evaluate(()=>wxSource.expire());
  assert.equal(await page.evaluate(()=>wxSource.staged()),null);
  await page.waitForTimeout(900);
  assert.equal((await t.calls('apply')).length,applied);
  await t.end()
 },

 // Une saisie commencée après la demande garde sa place et sa sélection.
 async saisie(browser){
  const t=await start(browser),{page}=t;
  await go(page,'Annuaire');
  await t.answer('open',studio('Annuaire',directory('Accueil de l’annuaire'),1));
  await page.evaluate(()=>wxSource.hosts(()=>{},true));
  await page.locator('#Annuaire [name=query]').fill('compte en cours de saisie');
  await t.answer('hosts',{ready:true,count:42,stamp:'31/12/2026 08:00:00'});
  await page.locator('#barWork').waitFor();
  assert.equal(await t.text('#barStaged > span'),'Une saisie n’est pas envoyée.');
  assert.equal(await page.inputValue('#Annuaire [name=query]'),'compte en cours de saisie');
  await page.locator('#Annuaire [name=query]').fill('');
  await t.apply(42);
  // La vue ouverte se relit avec le nouveau relevé.
  await t.answer('open',studio('Annuaire',directory('Vue relue'),2));
  assert.equal(await t.text('#Annuaire .resultat'),'Vue relue');
  // La recherche de Postes survit au relevé, curseur compris.
  await go(page,'Postes');await page.evaluate(()=>wxSource.hosts(()=>{},true));
  await page.fill('#machineQuery','PC-LAB-001');
  await page.evaluate(()=>$('machineQuery').setSelectionRange(2,5));
  await t.answer('hosts',{ready:true,count:42,stamp:'31/12/2026 08:00:00'});
  await t.apply();await page.waitForFunction(()=>wxSource.current().revision===3&&!locked());
  await page.waitForFunction(()=>document.activeElement===$('machineQuery'));
  assert.deepEqual(await page.evaluate(()=>[$('machineQuery').selectionStart,$('machineQuery').selectionEnd]),[2,5]);
  // Un relevé n’arrive pas au milieu d’un glissement.
  const applied=(await t.calls('apply')).length;
  await page.evaluate(()=>wxSource.hosts(()=>{},true));
  await page.locator('#title').hover();await page.mouse.down();
  await t.answer('hosts',{ready:true,count:42,stamp:'31/12/2026 08:00:00'});
  await page.waitForTimeout(1300);assert.equal((await t.calls('apply')).length,applied);
  await page.mouse.up();await t.apply();
  await t.end()
 },

 // L’actualisation automatique prépare son relevé sans gêner le travail en cours.
 async automatique(browser){
  const t=await start(browser,{clock:true}),{page}=t;
  // D’autres pages reconnaissent une lecture que personne n’a demandée à cet événement.
  await page.evaluate(()=>{
   window.signs=[];
   addEventListener('wxAutoRefresh',e=>signs.push(e.detail.ready?'relevé prêt':'automatique'));
   addEventListener('wxReads',e=>{if(e.detail.some(r=>r.op==='hosts'))signs.push('lecture')})
  });
  await page.evaluate(()=>show('Postes'));
  const box=page.locator('#machineTable tbody tr input[type=checkbox]').nth(2);await box.check();
  await page.evaluate(()=>{$('autoRefresh').value='5';$('autoRefresh').onchange()});
  await page.clock.fastForward(5*60000);await page.clock.runFor(500);
  assert.deepEqual(await page.evaluate(()=>signs.slice(0,2)),['automatique','lecture']);
  assert.equal((await t.calls('hosts')).length,1);assert.doesNotMatch(await t.status(),/reportée/);
  await page.evaluate(()=>natif.reply(natif.take('hosts'),{ready:true,count:41,stamp:natif.stamp()}));
  await page.clock.runFor(2000);
  assert.equal(await t.text('#barStaged'),'Nouveau relevé prêt Des postes sont cochés. Voir le travail Afficher');
  assert.equal(await box.isChecked(),true);assert.equal((await t.calls('apply')).length,0);
  await box.uncheck();await page.clock.runFor(1500);
  assert.equal((await t.calls('apply')).length,1);
  await page.evaluate(()=>{const q=natif.take('apply');natif.revision++;natif.count=41;natif.reply(q,natif.park());signs.length=0});
  await page.clock.runFor(50);
  assert.equal(await page.evaluate(()=>wxSource.current().hosts.length),41);
  await page.evaluate(()=>$('machineRefresh').click());
  assert.equal(await page.evaluate(()=>signs[0]),'lecture','Une lecture demandée à la main n’est pas automatique');
  await t.end()
 },

 // Ce qui disparaîtrait avec l’ancien relevé le retient. Chaque attente dit pourquoi
 // et finit avec ce qu’elle protège.
 async attentes(browser){
  const t=await start(browser),{page}=t;let applied=0;
  // Un relevé que personne n’a demandé à la main ne connaît rien de ce qui est ouvert.
  const prepare=async()=>{
   await page.evaluate(()=>wxSource.hosts(()=>{},true,true));
   await t.answer('hosts',{ready:true,count:41,stamp:'31/12/2026 08:00:00'})
  };
  const held=async reason=>{
   await page.waitForFunction(reason=>wxSource.staged()?.reason===reason,reason);
   assert.equal((await t.calls('apply')).length,applied,reason)
  };
  const free=async run=>{
   await run();await t.apply(41);await page.waitForFunction(()=>!locked()&&!wxSource.staged());
   assert.equal((await t.calls('apply')).length,++applied)
  };
  const at=async n=>{await page.evaluate(n=>wxSource.open(wxSource.current().hosts[n]),n)};

  // Une sélection nommée ne vaut que pour son relevé.
  await go(page,'Postes');await page.locator('#machineTable tbody input[type=checkbox]').first().check();
  await go(page,'Lots');await page.locator('#machineGroups > summary').click();
  await page.fill('#machineGroupName','Pilote fictif');await t.click('#machineGroupSave');
  await go(page,'Postes');await page.locator('#machineTable tbody input[type=checkbox]').first().uncheck();
  await prepare();await held('Des sélections nommées seraient perdues.');
  // La lecture est finie : la barre annonce le relevé prêt et n’annonce plus la lecture.
  assert.equal(await t.status(),'Prêt.');assert.match(await t.text('#barStaged'),/^Nouveau relevé prêt/);
  await free(async()=>{await go(page,'Lots');await t.click('#machineGroupRemove')});

  // Un groupe ouvert depuis une autre vue.
  await page.evaluate(()=>wxPostes.focus(wxSource.current().hosts.slice(0,3),'Lot fictif'));
  await prepare();await held('Un groupe de postes est ouvert.');
  assert.equal(await page.locator('#machineTable tbody tr').count(),3);
  await free(()=>t.click('#machineAllHosts'));

  // Une liste arrivée vue masquée attend d’être vue, puis d’être quittée.
  await at(0);await t.click('#hostSoftware');await go(page,'Depot');
  await prepare();await held('Lecture en cours · Logiciels · '+host(1)+'.');
  await t.answer('software',{uuid:'00000000-0000-4000-8000-000000000001',packages:[{name:'Logiciel fictif',version:'1'}]});
  await held('Un résultat attend votre lecture · Logiciels · '+host(1)+'.');
  await page.evaluate(()=>show('Accueil'));await held('La liste d’un poste est affichée.');
  assert.match(await t.text('#pkgRows'),/Logiciel fictif/);
  await free(()=>go(page,'Depot'));

  // Le relevé de l’agent a échoué : seul le matériel WMI et DMI reste à protéger.
  await at(0);await page.evaluate(()=>show('Inventaire'));await t.answer('inventory',{},{ok:false,error:'Relevé fictif illisible.'});
  await t.click('#hostEquipment');
  await t.answer('equipment',{groups:[{section:'Carte',title:'Carte fictive',rows:[{label:'Série',value:'FICTIVE'}]}]});
  await prepare();await held('Le matériel d’un poste est affiché.');
  await free(()=>go(page,'Depot'));

  await at(0);await page.evaluate(()=>wxFiche.open(null,'Annuaire'));await t.click('#fcRead');
  await t.answer('DirectoryCard',{Name:host(1),DNS:fqdn(1),Enabled:true,OS:'Windows 11',DN:'CN='+host(1)+',OU=Est,DC=wxdemo,DC=local',Groups:[]});
  await prepare();await held('Une fiche Active Directory est affichée.');
  await free(()=>go(page,'Depot'));

  await at(0);await page.evaluate(()=>show('Inventaire'));
  await t.answer('inventory',{uuid:'00000000-0000-4000-8000-000000000001',text:'Synthèse fictive',tree:{}});
  await prepare();await held('L’inventaire d’un poste est affiché.');
  await free(()=>go(page,'Depot'));

  // Un diagnostic ponctuel de l’annuaire ne se retrouve pas en rouvrant la vue.
  const revision=()=>page.evaluate(()=>wxSource.current().revision);
  const once='<button data-op="adHealth">État</button><p class="resultat">Contrôleurs fictifs</p>';
  await go(page,'Annuaire');await t.answer('open',studio('Annuaire',once,await revision()));
  await page.locator('#Annuaire [data-op=adHealth]').click();await go(page,'Depot');
  await t.answer('adHealth',studio('Annuaire',once,await revision()));
  await prepare();await held('Un résultat de l’annuaire attend votre lecture.');
  await go(page,'Annuaire');await held('Un résultat ponctuel de l’annuaire est affiché.');
  assert.equal(await t.text('#Annuaire .resultat'),'Contrôleurs fictifs');
  await free(()=>go(page,'Depot'));
  await t.end()
 },

 // Les indicateurs de l’annuaire se lisent pendant que le tableau se modifie.
 async indicateurs(browser){
  const t=await start(browser),{page}=t;
  const probe=value=>({adWidgets:[],probes:[{id:'probe-1',title:'Sonde fictive',section:'Sondes WAPT',type:'number',metricLabel:'Postes en erreur',
   sourceLabel:'Inventaire WAPT chargé',scope:'Périmètre complet',ttlMinutes:60,threshold:null,at:Math.floor(Date.now()/1000),expiresAt:Math.floor(Date.now()/1000)+3600,
   partial:false,total:40,value,rows:[],history:[]}]});
  await go(page,'Supervision');
  await page.evaluate(d=>dispatchEvent(new CustomEvent('wxAdSupervision',{detail:d})),probe(4));
  const button=name=>page.locator('#Supervision').getByRole('button',{name,exact:true});
  await button('Recalculer les sondes').click();
  assert.deepEqual((await t.reads()).map(r=>[r.action,r.lane,r.label]),[['RefreshAdMetrics','annuaire','Indicateurs de l’annuaire']]);
  await t.click('#sv-edit');assert.equal(await page.getAttribute('#sv-edit','aria-pressed'),'true');
  // Une deuxième demande ne part pas. La première répond pour les deux.
  await button('Recalculer les sondes').click();
  assert.equal(await t.status(),'Les indicateurs de l’annuaire sont déjà en cours de lecture.');
  assert.equal((await t.calls('RefreshAdMetrics')).length,1);
  await t.answer('RefreshAdMetrics',{supervisionBridge:probe(9),message:'Sondes fictives recalculées.'});
  assert.equal(await t.status(),'Sondes fictives recalculées.');
  assert.equal(await page.getAttribute('#sv-edit','aria-pressed'),'true','La modification en cours continue');
  // Un échec garde les dernières valeurs et permet de recommencer.
  await button('Recalculer les sondes').click();
  await t.answer('RefreshAdMetrics',{},{ok:false,error:'Contrôleur fictif injoignable.'});
  assert.equal(await t.kind(),'error');assert.equal(await t.status(),'Relevé de l’annuaire non terminé. Contrôleur fictif injoignable.');
  await button('Recalculer les sondes').click();
  assert.equal((await t.calls('RefreshAdMetrics')).length,3);
  await t.answer('RefreshAdMetrics',{supervisionBridge:probe(9),message:'Sondes fictives recalculées.'});
  await t.end()
 },

 // Le résultat affiché reste consultable jusqu’à l’arrivée du suivant.
 async requetes(browser){
  const t=await start(browser),{page}=t,rows=()=>t.text('#q-rows');
  const list=name=>({packages:[{name,version:'1.0-1'}]});
  await go(page,'Requetes');
  await t.click('[data-query-op=catalog]');await t.click('#q-run');await t.answer('catalog',list('demo-premier'));
  assert.match(await rows(),/demo-premier/);assert(await page.isHidden('#q-later'));
  await t.click('#q-run');
  assert.equal(await t.text('#q-later'),'Lecture en cours · Catalogue. Le résultat précédent reste affiché.');
  assert.match(await rows(),/demo-premier/);
  await page.fill('#q-search','introuvable');await page.waitForFunction(()=>!$('q-rows').textContent.includes('demo-premier'));
  await page.fill('#q-search','');await page.waitForFunction(()=>$('q-rows').textContent.includes('demo-premier'));
  await t.answer('catalog',{error:'Dépôt fictif injoignable.',closed:false});
  assert.match(await t.text('#q-error'),/^Dépôt fictif injoignable\. Le résultat précédent reste affiché\. Échec à /);
  assert.match(await rows(),/demo-premier/);assert(await page.isHidden('#q-later'));
  // Deux requêtes à la suite. Seule la dernière remplit le tableau.
  await t.click('#q-run');await t.click('[data-query-op=package]');
  await page.fill('#q-argument','demo-second');await t.click('#q-run');
  await t.answer('package',{rows:[{name:host(1),version:'2.0-1',package:'demo-second',status:'OK'}]});
  await t.answer('catalog',list('demo-en-retard'));
  assert.match(await rows(),/PC-LAB-0001/);assert.doesNotMatch(await rows(),/demo-en-retard/);
  assert.equal(await t.status(),'Catalogue · Une autre requête a été lancée ensuite. Résultat écarté.');
  await t.end()
 },

 // Les contrôles du poste attendent le technicien dans leur vue.
 async controles(browser){
  const t=await start(browser),{page}=t;
  await page.evaluate(n=>wxSource.open(wxSource.current().hosts[n]),0);
  // Diagnostic. Le compte rendu se dessine dans Outils, même vue masquée.
  await page.evaluate(()=>show('Toolbox'));
  await page.locator('#Toolbox [data-kind]').first().click();
  assert.deepEqual((await t.reads()).map(r=>[r.action,r.lane,r.page]),[['Diagnostic','poste','Toolbox']]);
  await go(page,'Postes');
  await t.answer('Diagnostic',{text:'Compte rendu fictif'});
  assert.equal(await t.on(),'Postes');assert.equal(await t.status(),'Diagnostic · '+fqdn(1)+' · Compte rendu disponible.');
  await t.click('#footerAction');assert.equal(await t.on(),'Toolbox');
  assert.match(await t.text('#Toolbox'),/Compte rendu fictif/);
  await page.locator('#Toolbox [data-kind]').nth(1).click();
  await t.answer('Diagnostic',{},{ok:false,error:'Poste fictif éteint.'});
  assert.match(await t.text('#Toolbox'),/Compte rendu fictif/);
  assert.match(await t.text('#Toolbox'),/Poste fictif éteint\. Le compte rendu précédent reste affiché\./);

  // Fiche Active Directory. Un échec garde la lecture précédente.
  await page.evaluate(()=>{show('Accueil');wxFiche.open(null,'Annuaire')});
  const card={Name:host(1),DNS:fqdn(1),Enabled:true,OS:'Windows 11',DN:'CN='+host(1)+',OU=Est,DC=wxdemo,DC=local',Groups:[]};
  await t.click('#fcRead');await go(page,'Parc');await t.answer('DirectoryCard',card);
  assert.equal(await t.on(),'Parc');assert.match(await t.status(),/^Fiche Active Directory · pc-lab-0001/);
  await t.click('#footerAction');assert(await page.isVisible('#fcDirectoryResult'));
  await t.click('#fcRead');await t.answer('DirectoryCard',{},{ok:false,error:'Contrôleur fictif injoignable.'});
  assert(await page.isVisible('#fcDirectoryResult'));
  assert.equal(await t.text('#fcMessage'),'Contrôleur fictif injoignable. La lecture précédente reste affichée.');
  // La même fiche arrive pour un autre poste.
  await t.click('#fcRead');await page.evaluate(n=>wxSource.open(wxSource.current().hosts[n]),1);
  await t.answer('DirectoryCard',card);
  assert(await page.isHidden('#fcDirectoryResult'));assert.equal(await t.kind(),'warn');

  // Matériel WMI et DMI du relevé, demandé puis changement de poste.
  await page.evaluate(()=>show('Inventaire'));
  await t.waiting('inventory');await t.answer('inventory',{uuid:'00000000-0000-4000-8000-000000000002',text:'Synthèse fictive',tree:{}});
  await t.click('#hostEquipment');await t.waiting('equipment');
  await page.evaluate(n=>wxSource.open(wxSource.current().hosts[n]),2);
  await t.answer('equipment',{groups:[{section:'Carte',title:'Matériel du deuxième poste',rows:[{label:'Série',value:'FICTIVE'}]}]});
  assert.doesNotMatch(await page.textContent('#Accueil')+await page.textContent('#Inventaire'),/Matériel du deuxième poste/);
  assert.match(await t.status(),/^Matériel WMI et DMI · PC-LAB-0002 · La cible ou le relevé a changé pendant la lecture\. Résultat écarté\.$/);

  // Lecture directe de Windows. Elle attend le retour dans Inventaire.
  await page.evaluate(()=>show('Inventaire'));
  await t.waiting('inventory');await t.answer('inventory',{uuid:'00000000-0000-4000-8000-000000000003',text:'Synthèse fictive',tree:{}});
  await page.locator('#ivLive > summary').click();await t.click('#ivLiveRead');
  const [live]=await t.calls('LiveHardware');
  await go(page,'Postes');await page.fill('#machineQuery','PC-LAB-0003');
  await t.answer('LiveHardware',{target:live.target,uuid:live.uuid,revision:live.revision,stamp:'31/12/2026 08:00:00',os:'Windows fictif direct',processors:[],volumes:[]});
  assert.equal(await t.on(),'Postes');
  await go(page,'Inventaire');
  assert.match(await t.text('#ivLiveFacts'),/Windows fictif direct/);
  await t.end()
 },

 // Le bilan Windows dure des minutes. Il ne retient que son onglet du tableau de bord.
 async bilan(browser){
  const t=await start(browser),{page}=t,rows=()=>page.locator('#fleetRows tr').count();
  const run=async()=>{await t.click('#viewWindows');await page.fill('#fleetInput',fqdn(1)+'\n'+fqdn(2));await t.click('#fleetStart');await t.waiting('Fleet')};
  const answer={message:'Bilan terminé.',rows:[{name:fqdn(1),status:'OK',os:'Windows 11'},{name:fqdn(2),status:'Alerte',os:'Windows 11'}]};
  await run();
  assert.deepEqual(await page.evaluate(()=>[locked(),$('Parc').inert,$('desktopChecks').inert]),[false,false,true]);
  await t.click('#viewServer');
  await page.locator('#dashboard input[type=search]').first().fill('PC-LAB-0004');
  await page.waitForFunction(()=>document.querySelector('#dashboard .db-count').dataset.count==='1');
  await t.progress('Fleet',{status:'Inventaire Windows en lecture seule',stats:'1 / 2 · 50 %',canStop:true});
  // L’onglet est masqué. Le résultat s’annonce et s’ouvre au bon endroit.
  await t.answer('Fleet',answer);
  assert(await page.isVisible('#dashboard'));assert(await page.isHidden('#desktopChecks'));
  assert.equal(await t.status(),'Bilan Windows · Bilan terminé.');
  await t.click('#footerAction');
  assert(await page.isVisible('#desktopChecks'));assert.equal(await rows(),2);
  // Depuis la barre d’état, la lecture s’ouvre aussi sur son onglet.
  await run();await go(page,'Postes');
  await page.locator('.bar-read .bar-name').click();
  assert.equal(await t.on(),'Parc');assert(await page.isVisible('#desktopChecks'));
  // Affiché, il ne propose rien à ouvrir. Un échec rend le clavier au bouton utilisé.
  await t.answer('Fleet',{},{ok:false,error:'Accès refusé par le poste fictif.'});
  assert.equal(await t.status(),'Bilan des postes non terminé. Accès refusé par le poste fictif.');assert(await page.isHidden('#footerAction'));
  await page.focus('#fleetStart');await page.keyboard.press('Enter');
  await page.waitForFunction(()=>document.activeElement===document.body);
  await t.answer('Fleet',{},{ok:false,error:'Accès refusé par le poste fictif.'});
  assert.equal(await page.evaluate(()=>document.activeElement.id),'fleetStart');
  // La liste a changé pendant le bilan. Son résultat parlerait d’autres postes.
  await t.click('#fleetStart');await t.waiting('Fleet');
  await page.evaluate(()=>wxSource.prepare([wxSource.current().hosts[4].name]));
  await t.answer('Fleet',answer);
  assert.equal(await rows(),0);assert.match(await t.status(),/La liste a changé pendant le bilan\. Résultat écarté\.$/);
  await t.end()
 },

 // Deux widgets de rapport lisent leurs données ensemble, chacun garde les siennes.
 async widgets(browser){
  const server='https://wapt.exemple.invalid',user='technicien';
  const pins=['24','10'].map(id=>({id,title:'Rapport fictif '+id,config:{type:'bar',group:'etat',value:'',metric:'count',period:'value',limit:10},server,user}));
  const t=await start(browser,{pins}),{page}=t,widget=id=>page.locator('[data-pin-id="'+id+'"]');
  const report=n=>({server,user,columns:['computer_name','etat'],values:[1,2,3].slice(0,n).map(i=>[host(i),'État '+n])});
  await widget('24').getByRole('button',{name:'Charger'}).click();
  await widget('10').getByRole('button',{name:'Charger'}).click();
  assert.deepEqual((await t.reads()).map(r=>r.op),['report','report']);
  const second=await page.evaluate(()=>natif.waiting.find(q=>q.arg==='10').rid);
  await page.evaluate(([rid,data])=>{const i=natif.waiting.findIndex(q=>q.rid===rid);natif.reply(natif.waiting.splice(i,1)[0],data)},[second,report(3)]);
  await t.answer('report',report(2));
  assert.match(await widget('10').innerText(),/État 3/);assert.doesNotMatch(await widget('10').innerText(),/État 2/);
  // Lu une fois, le widget propose de le relire et dit quand il l’a été.
  assert.equal(await widget('24').getByRole('button',{name:'Relire'}).count(),1);
  assert.match(await widget('24').innerText(),/État 2/);assert.doesNotMatch(await widget('24').innerText(),/État 3/);
  await t.end()
 },

 // Un relevé qui arrive garde la page consultée et sa hauteur.
 async position(browser){
  const t=await start(browser,{count:180}),{page}=t;
  await go(page,'Postes');await page.evaluate(()=>wxSource.hosts(()=>{},true));
  await page.selectOption('#machineSize','50');await t.click('#machineNext');
  const place=()=>page.evaluate(()=>[document.querySelector('#machineTable tbody td:nth-child(2) button').textContent,Math.round($('machineTable').parentElement.scrollTop)]);
  assert.equal((await place())[0],host(51));
  await page.evaluate(()=>{$('machineTable').parentElement.scrollTop=300});
  const before=await place();assert(before[1]>100);
  await t.answer('hosts',{ready:true,count:180,stamp:'31/12/2026 08:00:00'});
  await t.apply();await page.waitForFunction(()=>wxSource.current().revision===2);
  assert.deepEqual(await place(),before);
  await t.end()
 },

 // Changer de compte jette les lectures lancées avec l’ancien.
 async compte(browser){
  const t=await start(browser,{accounts:[{id:'a1',label:'Compte fictif',user:'LABO\\demo'}]}),{page}=t;
  await go(page,'Annuaire');
  await t.answer('open',studio('Annuaire',directory('Vue de l’ancien compte'),1));
  await page.locator('#Annuaire [data-op=search]').click();
  await page.evaluate(()=>{window.seen=[];wxSource.catalog(()=>seen.push('catalog'))});
  const rids=(await t.reads()).map(r=>r.rid);
  await page.evaluate(()=>{send('UseAccount',{id:'a1'})});
  await t.answer('UseAccount',{accounts:[],active:'a1'});
  assert.deepEqual((await t.calls('Stop')).map(q=>q.rid),rids);
  assert(!(await t.reads()).some(r=>rids.includes(r.rid)));
  await t.answer('search',studio('Annuaire',directory('Comptes vus par l’ancien compte'),1));
  await t.answer('catalog',{packages:[]});
  assert.doesNotMatch(await page.textContent('#Annuaire'),/ancien compte/);
  assert.deepEqual(await page.evaluate(()=>seen),[]);
  // Rust jette aussi la lecture qu’il n’a pas pu arrêter à temps.
  await page.evaluate(()=>{wxSource.server(()=>seen.push('server'))});
  await t.answer('server',{error:'Lecture abandonnée. La session ou le compte a changé.',closed:false,dropped:true});
  assert.equal(await t.status(),'Serveur WAPT · Lecture abandonnée. La session ou le compte a changé.');
  assert.equal(await t.kind(),'info','Une lecture jetée n’est pas une erreur');
  assert.deepEqual(await page.evaluate(()=>seen),[]);
  await t.end()
 },

 // L’interrupteur rend l’ancien fonctionnement, une opération à la fois.
 async interrupteur(browser){
  const t=await start(browser,{style:{disabled:['backgroundReads']}}),{page}=t;
  await t.click('#dash-refresh');await t.waiting('hosts');
  assert.deepEqual(await page.evaluate(()=>[locked(),$('main').inert,document.querySelector('aside').inert,wxReads.list().length,wxReads.staged()]),[true,true,true,0,false]);
  assert.equal(await page.evaluate(()=>wxSource.catalog(()=>{})),false);
  assert(await page.isVisible('#stop')||await page.isHidden('#stop'));
  await page.evaluate(()=>{const q=natif.take('hosts');natif.revision++;natif.count=41;natif.reply(q,natif.park())});
  await page.waitForFunction(()=>!locked()&&wxSource.current().hosts.length===41);
  assert.equal((await t.calls('apply')).length,0);
  await t.end()
 },

 // La page et Rust rangent les mêmes opérations dans les mêmes voies.
 async voies(browser){
  const t=await start(browser),{page}=t;
  const root=path.resolve(__dirname,'../Rust'),shared=path.join(root,'interface/voies.json');
  const listed=await page.evaluate(()=>lanes),sorted=list=>[...list].sort();
  const expected=fs.existsSync(shared)?JSON.parse(fs.readFileSync(shared,'utf8')):null;
  if(expected){
   for(const lane of ['wapt','poste'])assert.deepEqual(sorted(listed[lane]),sorted(expected[lane]),lane);
   for(const kind of ['actions','confirmations','fichiers'])assert.deepEqual(sorted(listed.annuaire[kind]),sorted(expected.annuaire[kind]),kind)
  }
  // Chaque opération confirmée par Rust reste exclusive dans la page.
  const rust=fs.readFileSync(path.join(root,'src/controller.rs'),'utf8');
  const block=rust.match(/v\["module"\] == "Annuaire"\s*&& matches!\(\s*string\(&v\["form"\]\["op"\]\),([^)]*)\)/);
  const confirmed=block?[...block[1].matchAll(/"([A-Za-z]+)"/g)].map(m=>m[1]):expected.annuaire.confirmations;
  assert(confirmed.length>15);assert.deepEqual(sorted(listed.annuaire.confirmations),sorted(confirmed));
  const lane=(action,params)=>page.evaluate(([action,params])=>laneOf(action,params),[action,params||{}]);
  for(const op of confirmed)assert.equal(await lane('Studio',{module:'Annuaire',form:{op}}),'',op);
  for(const [action,params,name] of [['Api',{op:'hosts'},'wapt'],['Api',{op:'apply'},''],['Api',{op:'connect'},''],['Api',{op:'probe'},''],
   ['Studio',{module:'Annuaire',form:{op:'search'}},'annuaire'],['Studio',{module:'Pack',form:{op:'open'}},''],['Studio',{module:'Annuaire',form:{op:'adReport'}},''],
   ['RefreshAdMetrics',{},'annuaire'],['Ping',{},'poste'],['Restart',{},''],['Rename',{},''],['Admin',{},''],['UseAccount',{},'']])assert.equal(await lane(action,params),name,action+' '+JSON.stringify(params));
  // locked() garde les gestes. wxBusy() compte aussi les lectures et les gèlerait toutes.
  // L’annonce vocale est la seule exception : elle attend la fin des lectures et ne garde aucun geste.
  for(const file of fs.readdirSync(path.join(root,'interface')).filter(f=>f.endsWith('.js')&&f!=='clavier.js'))
   assert.doesNotMatch(fs.readFileSync(path.join(root,'interface',file),'utf8'),/wxBusy/,file);
  await t.end()
 }
};

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true}),only=process.argv.slice(2);
 try{
  for(const [name,run] of Object.entries(suites)){
   if(only.length&&!only.includes(name))continue;
   try{await run(browser)}catch(error){error.message=name+' · '+error.message;throw error}
  }
  console.log('PASS lectures · navigation pendant une lecture, réponses dans le désordre, arrêt, échec, annuaire masqué, relevé en deux temps, voies')
 }finally{await browser.close()}
})().catch(error=>{console.error(error);process.exit(1)});
