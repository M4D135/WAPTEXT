'use strict';
// Âge et provenance des chiffres, travail qui retient un relevé, modifications non enregistrées et
// tableaux changés dans deux fenêtres. Le parc, les comptes et les réponses sont fictifs.
const {chromium}=require('playwright'),assert=require('node:assert/strict'),{start}=require('./natif-lectures.js');
const MIN=60000,plain=s=>s.replace(/[\u00a0\u202f]/g,' ').replace(/\s+/g,' ').trim();
const badge=(t,id='dashFresh')=>t.page.$eval('#'+id,n=>[n.dataset.state,...[...n.children].map(c=>c.textContent).filter(Boolean)]);
const ages=(t,at)=>t.page.$$eval(at+' .wx-age',list=>list.filter(n=>n.checkVisibility()).map(n=>[n.textContent,n.hasAttribute('data-old')]));
// Lignes « nom, valeur » de l’encadré ouvert.
const facts=t=>t.page.$$eval('#wxBulle dl>*',list=>Object.fromEntries(list.filter(n=>n.tagName==='DT').map(n=>[n.textContent,n.nextElementSibling.textContent])));
const go=(t,page)=>t.page.evaluate(p=>show(p),page);
const read=t=>t.page.evaluate(()=>{wxSource.hosts(()=>{},true)});
// Une autre fenêtre du même compte répond à la place du support.
const saved=(t,data)=>t.answer('SaveSupervision',data);
const boards=(...titles)=>({active:'b1',boards:titles.map((title,i)=>({id:'b'+(i+1),title,widgets:[{id:'w1',metric:'total',title:'Postes du parc',section:'Chiffres clés',type:'number',size:'compact',filter:'all',limit:6,threshold:null}],slides:[]}))});

const suites={
 // Trente minutes pour le parc, une heure pour un widget. Un signe et un mot, jamais la couleur seule.
 async ages(browser){
  const t=await start(browser,{clock:true}),{page}=t;
  assert.deepEqual(await badge(t),['fresh','✓','À jour','à l’instant']);
  assert.match(plain(await page.textContent('.db-banner .small')),/^40 postes · lu le 12\/10\/2026 à 08:00:0\d · relevé n° 1 · https:\/\/wapt\.exemple\.invalid · technicien$/);
  await page.clock.fastForward(29*MIN);await page.clock.runFor(21000);
  assert.deepEqual(await badge(t),['fresh','✓','À jour','il y a 29 min']);assert.equal(await page.isVisible('.bar-old'),false);
  await page.clock.runFor(MIN);
  assert.deepEqual(await badge(t),['old','▲','À relire','il y a 30 min']);
  assert.equal(await t.text('.bar-old'),'▲ à relire');
  for(const [text,old] of await ages(t,'#dashboard')){assert.match(plain(text),/^il y a 30 min · Relevé WAPT$/);assert.equal(old,false)}
  assert.equal((await ages(t,'#dashboard')).length,3);
  await page.clock.fastForward(30*MIN);await page.clock.runFor(21000);
  for(const [text,old] of await ages(t,'#dashboard')){assert.match(plain(text),/^▲ il y a 1 h · à relire · Relevé WAPT$/);assert.equal(old,true)}
  assert.match(plain(await page.getAttribute('#dashboard .wx-age','title')),/^Source : Relevé WAPT · mesuré le 12\/10\/2026 à 08:00:0\d · périmètre : 40 postes · à relire depuis 09:00$/);
  // La Supervision applique la même règle à chacun de ses widgets.
  await go(t,'Supervision');await page.clock.runFor(100);
  assert.deepEqual(await badge(t,'svFresh'),['old','▲','À relire','il y a 1 h']);
  const cards=await page.$$eval('.sv-card',list=>list.map(n=>n.querySelectorAll('.wx-age').length));
  assert(cards.length>=8);assert(cards.every(n=>n===1),'Une seule ligne par widget');
  assert((await ages(t,'#Supervision')).every(([text,old])=>old&&/^▲ il y a 1 h · à relire · Relevé WAPT · (40|0) postes?$/.test(plain(text))));
  // Un filtre change le périmètre annoncé, pas l’heure.
  await go(t,'Parc');await page.selectOption('#dash-site','Centre');
  assert.match(plain(await page.getAttribute('#dashboard .wx-age','title')),/ · périmètre : 14 postes · /);assert((await page.locator('#dashboard .pa-key>span').allTextContents()).every(s=>s.startsWith('Sur 14 postes')));
  // Relire rend l’heure et retire les repères.
  await read(t);await page.clock.runFor(50);assert.deepEqual(await badge(t),['reading','…','Lecture en cours','relevé il y a 1 h']);
  await page.evaluate(()=>{natif.reply(natif.take('hosts'),{ready:true,count:40,stamp:natif.stamp()})});await page.clock.runFor(800);
  await page.evaluate(()=>{const q=natif.take('apply');natif.revision++;natif.reply(q,natif.park())});await page.clock.runFor(100);
  assert.deepEqual(await badge(t),['fresh','✓','À jour','à l’instant']);assert.equal(await page.isVisible('.bar-old'),false);
  assert((await ages(t,'#dashboard')).every(([,old])=>!old));
  await t.end()
 },

 // L’encadré dit le parc lu, sa révision, l’échéance, le serveur et le compte.
 async encadre(browser){
  const t=await start(browser),{page}=t;
  await t.click('#dashFresh');
  let seen=await facts(t);
  assert.deepEqual(Object.keys(seen),['État','Parc lu','Relevé','À relire','Serveur','Compte']);
  assert.deepEqual([seen['État'],plain(seen['Parc lu']),seen.Compte],['À jour','40 postes','technicien']);
  assert.match(seen['Relevé'],/^n° 1, lu le \d\d\/\d\d\/\d{4} à \d\d:\d\d:\d\d$/);assert.match(seen['À relire'],/^après \d\d:\d\d$/);
  assert.match(seen.Serveur,/^wapt\.exemple\.invalid · a répondu à \d\d:\d\d$/);
  assert.equal(await page.getAttribute('#dashFresh','aria-expanded'),'true');
  await page.keyboard.press('Escape');
  assert.equal(await page.isVisible('#wxBulle'),false);assert.equal(await page.evaluate(()=>document.activeElement.id),'dashFresh');
  // Le même encadré s’ouvre depuis la barre du bas, sur tous les écrans.
  await go(t,'Postes');await t.click('#barAge');assert.equal((await facts(t))['État'],'À jour');
  // Un clic ailleurs le ferme. Le titre de la page ne déclenche rien, quel que soit l’écran.
  await t.click('#title');assert.equal(await page.isVisible('#wxBulle'),false);
  await go(t,'Parc');

  // Le serveur peut déclarer plus de postes que le compte n’en voit. Sans ce nombre, rien n’est dit.
  const declare=async n=>{
   await page.evaluate(n=>{const park=natif.base??=natif.park;natif.park=()=>({...park(),...(n===null?{}:{declared:n})})},n);
   await read(t);await t.answer('hosts',{ready:true,count:40,stamp:'31/12/2026 08:00:00'});await t.apply(40);await page.waitForFunction(()=>!locked())
  };
  assert.equal(await page.isVisible('#dashDeclared'),false);
  await declare(52);
  assert.equal(plain(await t.text('#dashDeclared')),'Postes gérés déclarés · 52 déclarés par le serveur, 40 visibles. 12 ne vous sont pas montrés. Cause habituelle : les droits de votre compte WAPT. Le serveur peut aussi avoir limité sa réponse.');
  await t.click('#dashFresh');assert.match(plain((await facts(t))['Postes gérés déclarés']),/^52 déclarés par le serveur, 40 visibles\. 12 ne vous sont pas montrés\./);await page.keyboard.press('Escape');
  await declare(40);
  assert.equal(await page.isVisible('#dashDeclared'),false,'Aucun écart, aucune ligne de plus');
  await t.click('#dashFresh');assert.equal(plain((await facts(t))['Postes gérés déclarés']),'40, tous visibles avec votre compte.');await page.keyboard.press('Escape');
  await declare(41);assert.match(plain(await t.text('#dashDeclared')),/Un poste ne vous est pas montré\./);
  await declare(null);assert.equal(await page.isVisible('#dashDeclared'),false);
  await t.end()
 },

 // Une lecture en échec garde le relevé et le dit. Une session fermée aussi.
 async echec(browser){
  const t=await start(browser),{page}=t;
  await read(t);await t.answer('hosts',{},{ok:false,error:'Serveur fictif injoignable.'});
  assert.deepEqual(await badge(t),['failed','✕','Dernière lecture en échec','relevé à l’instant']);
  assert.equal(await page.evaluate(()=>wxSource.current().hosts.length),40);
  await t.click('#dashFresh');
  assert.match((await facts(t)).Serveur,/^wapt\.exemple\.invalid · lecture en échec à \d\d:\d\d\. .*Serveur fictif injoignable\.$/);
  // L’encadré ouvert suit la nouvelle lecture, puis son résultat.
  await page.locator('#wxBulle .bu-tools button',{hasText:'Actualiser le parc'}).click();
  assert.equal(await page.isVisible('#wxBulle'),false);
  await t.waiting('hosts');await t.click('#barAge');assert.equal((await facts(t))['État'],'Lecture en cours');
  assert.equal(await page.locator('#wxBulle .bu-tools').count(),0);
  await t.answer('hosts',{ready:true,count:40,stamp:'31/12/2026 08:00:00'});await t.apply(40);
  await page.waitForFunction(()=>document.querySelector('#wxBulle dd')?.textContent!=='Lecture en cours');
  assert.notEqual((await badge(t))[0],'failed');await page.keyboard.press('Escape');
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxStale',{detail:{reason:'Session expirée.'}})));
  assert.deepEqual((await badge(t)).slice(0,3),['closed','○','Session fermée']);
  await t.click('#dashFresh');assert.match((await facts(t)).Serveur,/session fermée\. Session expirée\.$/);
  assert.equal(await t.text('#wxBulle .bu-tools'),'Se connecter');
  await page.evaluate(()=>wxSource.expire());
  assert.deepEqual(await badge(t),['none','–','Aucun relevé']);
  await t.end()
 },

 // « Voir le travail » mène au panier, à la saisie ou aux cases. Il ne ferme, n’envoie et n’efface rien.
 async travail(browser){
  const t=await start(browser),{page}=t,ready=()=>t.answer('hosts',{ready:true,count:41,stamp:'31/12/2026 08:00:00'});
  const here=()=>page.$$eval('.wx-here',list=>list.map(n=>n.id));
  await go(t,'Postes');for(const i of [1,3])await page.locator('#machineTable tbody tr input[type=checkbox]').nth(i).check();
  await go(t,'Parc');await page.evaluate(()=>{wxSource.hosts(()=>{},true,true)});await ready();
  await page.locator('#barWork').waitFor();
  assert.equal(await t.text('#barStaged'),'Nouveau relevé prêt Des postes sont cochés. Voir le travail Afficher');
  const sent=(await page.evaluate(()=>natif.calls.length));
  await t.click('#barWork');await page.waitForFunction(()=>document.querySelector('.wx-here'));
  assert.equal(await t.on(),'Postes');assert.deepEqual(await here(),['machineSelected']);
  assert(await page.$eval('#machineSelected',n=>{const r=n.getBoundingClientRect();return r.top>=0&&r.bottom<=innerHeight}),'Le travail est à l’écran');
  assert.equal(await page.evaluate(()=>wxPostes.checked()),2,'La sélection reste');
  assert.equal(await page.evaluate(()=>natif.calls.length),sent,'Aucune demande');
  assert.equal(await page.evaluate(()=>wxSource.staged().reason),'Des postes sont cochés.');
  // L’encadré de fraîcheur propose le même chemin.
  await go(t,'Parc');await t.click('#dashFresh');
  assert.match((await facts(t))['Nouveau relevé'],/^Prêt, 41 postes\. Des postes sont cochés\.$/);
  assert.deepEqual(await page.$$eval('#wxBulle .bu-tools button',l=>l.map(n=>n.textContent)),['Voir le travail','Afficher le nouveau relevé']);
  await page.locator('#wxBulle .bu-tools button').first().click();assert.equal(await t.on(),'Postes');
  await page.evaluate(()=>{for(const n of document.querySelectorAll('#machineTable tbody input:checked'))n.click()});await t.apply(41);

  // Un tableau en cours de modification reste ouvert. Le message du bas porte aussi le bouton.
  await go(t,'Supervision');await t.click('#sv-edit');
  await page.evaluate(()=>notice('Actualisation automatique reportée. Un tableau est en cours de modification.','warn'));
  assert.equal(await t.text('#footerAction'),'Voir le travail');await t.click('#footerAction');
  await page.waitForFunction(()=>document.querySelector('.wx-here')?.id==='sv-edit');
  assert.equal(await page.getAttribute('#sv-edit','aria-pressed'),'true');await t.click('#sv-edit');
  // Sans travail à montrer, aucun bouton ne le promet.
  await page.evaluate(()=>notice('Actualisation automatique reportée. Une fenêtre attend votre réponse.','warn'));
  assert.equal(await page.isVisible('#footerAction'),false);
  assert.equal(await page.evaluate(()=>wxFraicheur.reveal()),false);
  assert.equal(await t.status(),'Aucun travail en cours ne retient le relevé.');

  // Une saisie dans une vue est rejointe avec son texte.
  await go(t,'Annuaire');
  await t.answer('open',{module:'Annuaire',html:'<form><input name="query" value="" aria-label="Recherche"><textarea name="note" aria-label="Note"></textarea></form>',revision:await page.evaluate(()=>wxSource.current().revision)});
  await page.fill('#Annuaire [name=note]','note en cours');
  await page.evaluate(()=>{document.activeElement.blur();notice('Actualisation automatique reportée. Une saisie n’est pas envoyée.','warn')});
  await t.click('#footerAction');await page.waitForFunction(()=>document.activeElement?.name==='note');
  assert.equal(await page.inputValue('#Annuaire [name=note]'),'note en cours');await page.fill('#Annuaire [name=note]','');

  // Chaque écran qui retient un relevé a son adresse : le panier, les autorisations, une fiche.
  for(const [reason,id] of [['Une campagne ou un envoi est en cours.','cart'],['Des autorisations sont en cours de modification.','perm-panel'],
   ['Un groupe de postes est ouvert.','machineScope'],['Des sélections nommées seraient perdues.','machineGroups'],
   ['Une fiche Active Directory est affichée.','fcDirectoryResult'],['La liste d’un poste est affichée.','hostApps']]){
   await go(t,'Parc');
   const found=await page.evaluate(reason=>{
    const hold=e=>{e.preventDefault();e.detail.reason=reason};window.addEventListener('wxAutoRefresh',hold);
    const known=wxFraicheur.blocked(reason);wxFraicheur.reveal(reason);window.removeEventListener('wxAutoRefresh',hold);return known},reason);
   assert(found,reason);await page.waitForFunction(id=>document.querySelector('.wx-here')?.id===id,id).catch(()=>assert.fail(reason+' '+id));
   assert.equal(await t.on(),await page.$eval('#'+id,n=>n.closest('.page').id),reason);assert.notEqual(await t.on(),'Parc')
  }
  await t.end()
 },

 // Deux fenêtres changent les tableaux. Rien ne se remplace en silence et rien ne se perd.
 async deuxFenetres(browser){
  const t=await start(browser),{page}=t,mine=boards('Suivi fictif','Second'),other=boards('Atelier fictif');
  await page.evaluate(doc=>{const park=natif.park;natif.park=()=>({...park(),supervision:doc})},mine);
  await read(t);await t.answer('hosts',{ready:true,count:40,stamp:'31/12/2026 08:00:00'});await t.apply(40);await page.waitForFunction(()=>!locked());
  await go(t,'Supervision');
  const title=()=>page.$$eval('#sv-board option',l=>l.map(o=>o.textContent)),chosen=()=>page.$eval('#sv-board',n=>n.selectedOptions[0].textContent);
  assert.deepEqual(await title(),['Suivi fictif','Second']);assert.equal(await page.isVisible('#wxUnsaved'),false);
  await page.selectOption('#sv-board','b2');
  let call=(await t.calls('SaveSupervision')).at(-1);assert.deepEqual([call.previous,call.supervision.active],[mine,'b2']);
  await saved(t,{conflict:true,supervision:other});
  assert.equal(await t.text('dialog.sv-modal h2'),'Tableaux modifiés dans une autre fenêtre');
  assert.deepEqual(await page.$$eval('dialog.sv-modal button',l=>l.map(n=>n.textContent)),['Recharger','Continuer']);
  await t.shot('fraicheur-conflit');

  // Continuer garde ces tableaux ici, le rappelle partout et n’envoie plus rien tout seul.
  await t.click('#svMine');await page.waitForSelector('#sv-apart',{state:'visible'});
  assert.deepEqual(await title(),['Suivi fictif','Second']);assert.equal(await chosen(),'Second');
  assert.equal(await t.text('#wxUnsaved'),'Modification non enregistrée');
  await page.selectOption('#sv-board','b1');await page.waitForFunction(()=>$('sv-board').value==='b1');
  assert.equal((await t.calls('SaveSupervision')).length,1,'Aucun envoi sans clic');
  await go(t,'Postes');assert(await page.isVisible('#wxUnsaved'));
  // Un nouveau relevé rapporte la version enregistrée. Il ne remplace pas celle de la fenêtre.
  await page.evaluate(doc=>{const park=natif.park;natif.park=()=>({...park(),supervision:doc})},other);
  await read(t);await t.answer('hosts',{ready:true,count:40,stamp:'31/12/2026 08:00:00'});await t.apply(40);await page.waitForFunction(()=>!locked());
  await t.click('#wxUnsaved');assert.equal(await t.on(),'Supervision');assert.deepEqual(await title(),['Suivi fictif','Second']);
  await t.click('#sv-store');
  call=(await t.calls('SaveSupervision')).at(-1);assert.deepEqual([call.previous,call.supervision.boards.map(b=>b.title),call.supervision.active],[other,['Suivi fictif','Second'],'b1']);
  await saved(t,{supervision:call.supervision});
  assert.equal(await t.status(),'Vos tableaux sont enregistrés.');assert.equal(await page.isVisible('#wxUnsaved'),false);assert.equal(await page.isVisible('#sv-apart'),false);

  // Recharger montre l’autre version. « Annuler » rend la sienne.
  await t.click('#sv-edit');await page.locator('.sv-sub button',{hasText:'Renommer'}).click();
  await page.fill('dialog.sv-modal input','Suivi du matin');await page.locator('dialog.sv-modal button',{hasText:'Enregistrer'}).click();
  await saved(t,{conflict:true,supervision:other});await t.click('#svTheirs');
  await page.waitForFunction(()=>!document.querySelector('dialog.sv-modal'));
  assert.deepEqual(await title(),['Atelier fictif']);assert.equal(await page.isVisible('#wxUnsaved'),false);
  assert.equal(await t.status(),'Tableaux de l’autre fenêtre affichés. Votre changement n’est pas enregistré.');
  await page.locator('.sv-sub button',{hasText:'Annuler'}).click();
  call=(await t.calls('SaveSupervision')).at(-1);assert.deepEqual([call.previous,call.supervision.boards.map(b=>b.title)],[other,['Suivi du matin','Second']]);
  await saved(t,{supervision:call.supervision});assert.deepEqual(await title(),['Suivi du matin','Second']);

  // Fermer la question sans choisir garde le travail. Une déconnexion efface tout.
  await page.selectOption('#sv-board','b2');await saved(t,{conflict:true,supervision:other});
  await page.keyboard.press('Escape');await page.waitForFunction(()=>!document.querySelector('dialog.sv-modal'));
  assert.deepEqual(await title(),['Suivi du matin','Second']);assert(await page.isVisible('#wxUnsaved'));
  await page.evaluate(()=>wxSource.expire());assert.equal(await page.isVisible('#wxUnsaved'),false);
  await t.end()
 },

 // Une vraie erreur du support reste une erreur : elle ne propose pas de choisir entre deux versions.
 async nonEnregistre(browser){
  const t=await start(browser),{page}=t;
  await go(t,'Supervision');
  await t.click('#sv-edit');await page.locator('.sv-sub button',{hasText:'Dupliquer'}).click();
  await page.locator('dialog.sv-modal button',{hasText:'Enregistrer'}).click();
  await t.answer('SaveSupervision',{},{ok:false,error:'Support en lecture seule.'});
  assert.equal(await page.locator('#svMine').count(),0);assert.match(await t.text('dialog.sv-modal .sv-error'),/Support en lecture seule\./);
  await page.keyboard.press('Escape');await t.click('#sv-edit');await go(t,'Parc');
  assert.equal(await page.isVisible('#wxUnsaved'),false);
  // Un nom de filtre saisi et un affichage refusé se comptent ensemble. La liste mène à chacun.
  await page.locator('.db-bar button',{hasText:'Mémoriser'}).click();await page.fill('#dash-title','Postes du matin');
  assert.equal(await t.text('#wxUnsaved'),'Modification non enregistrée');
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPanelSaved',{detail:false})));
  assert.equal(await t.text('#wxUnsaved'),'2 modifications non enregistrées');
  await go(t,'Postes');await t.click('#wxUnsaved');
  assert.deepEqual(await page.$$eval('.wx-unsaved-row span',l=>l.map(n=>n.textContent).filter(s=>s!=='Y revenir')),['Le filtre « Postes du matin » n’est pas enregistré.','L’affichage des graphiques n’est pas enregistré.']);
  await page.locator('.wx-unsaved-row button').first().click();
  assert.equal(await t.on(),'Parc');await page.waitForFunction(()=>document.activeElement.id==='dash-title');assert.equal(await page.inputValue('#dash-title'),'Postes du matin');
  await page.locator('.db-create button',{hasText:'Annuler'}).click();assert.equal(await t.text('#wxUnsaved'),'Modification non enregistrée');
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPanelSaved',{detail:true})));assert.equal(await page.isVisible('#wxUnsaved'),false);
  await t.end()
 },

 // Chaque nouveauté se coupe dans Réglages, sans laisser de chemin indirect.
 async coupures(browser){
  const t=await start(browser,{style:{disabled:['freshness','unsaved','showWork']}}),{page}=t;
  assert.equal(await page.isVisible('#dashFresh'),false);assert.equal(await page.locator('.wx-age:visible').count(),0);
  await t.click('#barAge');assert.equal(await page.isVisible('#wxBulle'),false);assert.match(await t.status(),/^Fonction désactivée/);
  await page.evaluate(()=>wxFraicheur.work('essai',{text:'Essai.',show(){}}));assert.equal(await page.isVisible('#wxUnsaved'),false);
  await page.evaluate(()=>{show('Supervision');$('sv-edit').click();notice('Actualisation automatique reportée. Un tableau est en cours de modification.','warn')});
  assert.equal(await page.isVisible('#footerAction'),false);
  await t.end();
  // « Voir le travail » coupé seul : ni la barre, ni l’encadré de fraîcheur ne le proposent encore.
  const seul=await start(browser,{style:{disabled:['showWork']}});await go(seul,'Postes');
  await seul.page.locator('#machineTable tbody tr input[type=checkbox]').first().check();await go(seul,'Parc');
  await seul.page.evaluate(()=>{wxSource.hosts(()=>{},true,true)});await seul.answer('hosts',{ready:true,count:41,stamp:'31/12/2026 08:00:00'});
  await seul.page.waitForFunction(()=>wxSource.staged()?.reason);assert.equal(await seul.page.locator('#barWork:visible').count(),0);
  await seul.click('#dashFresh');assert.match((await facts(seul))['Nouveau relevé'],/Des postes sont cochés\.$/);
  assert.deepEqual(await seul.page.$$eval('#wxBulle .bu-tools button',l=>l.map(n=>n.textContent)),['Afficher le nouveau relevé']);
  await seul.end()
 },

 // Sous la souris, le bouton principal, les pastilles et les légendes restent lisibles, en clair comme en sombre.
 async survol(browser){
  for(const theme of ['light','dark']){
   const t=await start(browser,{theme}),{page}=t;
   await page.evaluate(()=>wxFraicheur.work('essai',{text:'Essai.',show(){}}));
   for(const [ecran,cible] of [['Parc','#dash-refresh'],['Parc','#dashFresh'],['Parc','#wxUnsaved'],['Parc','.pa-row .pa-name'],['Supervision','#svFresh'],['Supervision','button.sv-entry']]){
    await go(t,ecran);const n=page.locator(cible).filter({visible:true}).first();await n.hover();await page.waitForTimeout(300);
    const ratio=await n.evaluate(n=>{
     // Une couleur posée sur les fonds de ses parents, jusqu’au premier fond plein.
     const lire=c=>{const v=c.match(/[\d.]+(?:e-?\d+)?/g).map(Number);if(c.startsWith('color('))for(const i of [0,1,2])v[i]*=255;return [...v.slice(0,3),v[3]??1]};
     const pose=(d,f)=>d.slice(0,3).map((x,i)=>x*d[3]+f[i]*(1-d[3])).concat(1);
     const fond=x=>{const c=x?lire(getComputedStyle(x).backgroundColor):[255,255,255,1];return c[3]>=1?c:pose(c,fond(x.parentElement))};
     const clarte=c=>{const v=c.map(x=>x/255).map(x=>x<=.04045?x/12.92:((x+.055)/1.055)**2.4);return .2126*v[0]+.7152*v[1]+.0722*v[2]};
     return Math.min(...[...n.querySelectorAll('*')].concat(n).filter(x=>[...x.childNodes].some(y=>y.nodeType===3&&y.data.trim())).map(x=>{
      const derriere=fond(x),[a,b]=[clarte(pose(lire(getComputedStyle(x).color),derriere)),clarte(derriere)].sort((p,q)=>q-p);return (a+.05)/(b+.05)}))
    });
    assert(ratio>=4.5,theme+' · '+cible+' au survol · contraste '+ratio.toFixed(2))
   }
   await page.evaluate(()=>wxFraicheur.work('essai'));await t.end()
  }
 }
};
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME,headless:true}),only=process.argv.slice(2);
 try{for(const [name,run] of Object.entries(suites))if(!only.length||only.includes(name)){await run(browser);console.log('fraîcheur · '+name+' OK.')}}
 finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
