'use strict';
// Vues enregistrées de Postes sur un parc fictif : enregistrer, fermer, rouvrir, appliquer, supprimer,
// les vues fournies, le relevé étendu absent puis lu. Le faux natif tient la liste comme Rust.
const {chromium}=require('playwright');
const assert=require('node:assert/strict');
const {start}=require('./natif-lectures.js'),{parc}=require('./parc-postes.js');
const NOW=Date.now(),DAY=86400000,hosts=parc(2844,NOW),one=s=>s.replace(/\s+/g,' ').trim();
const view={width:1366,height:900},usual='name,site,status,version,reachable,contact,user,ip,os,audit,ou,model,inventory';
const older=(raw,days)=>!!raw&&NOW-new Date(raw)>days*DAY,later=(raw,days)=>!raw||older(raw,days);
const chip=(page,key)=>page.locator('#machineChips [data-view="'+key+'"]'),press=(page,key)=>chip(page,key).locator('button').first();
const number=async(page,key)=>one(await chip(page,key).locator('strong').innerText()).replace(/\s/g,'');
const count=page=>page.getAttribute('#machineCount','data-count').then(Number);
const columns=page=>page.locator('#machineTable thead th[data-column]').evaluateAll(l=>l.map(n=>n.dataset.column).join());
const ready=page=>page.waitForFunction(()=>[...document.querySelectorAll('#machineChips strong')].length>7&&[...document.querySelectorAll('#machineChips strong')].every(n=>n.textContent));
const views=t=>t.calls('SaveViews').then(l=>l.map(q=>q.postes));
// Le moteur retient la dernière vue peu après son emploi. Rien d’autre ne se demande entre-temps.
const kept=(page,last)=>page.waitForFunction(last=>natif.hostViews.last===last&&!locked(),last);
const scenarios={
 // Une vue s’enregistre avec sa recherche, ses colonnes, son tri et sa taille de page, et rien du parc.
 async enregistrer(browser){
  const t=await start(browser,{hosts,page:'Postes',viewport:view}),{page}=t;
  await t.click('#machineLayout');await page.getByRole('button',{name:'Réseau',exact:true}).click();await t.click('#machineLayout');
  await page.fill('#machineQuery','site:AA|AB statut:erreur');await page.getByRole('button',{name:'Trier par Dernier contact'}).click();await page.selectOption('#machineSize','50');
  const names=await page.evaluate(()=>wxPostes.visible().map(h=>h.name));assert(names.length>3);
  await page.locator('#machineTable tbody input').nth(1).check();
  await t.click('#machineViewSave');
  assert(await page.locator('#machineViewConfirm').isDisabled());assert.equal(await page.getAttribute('#machineViewConfirm','title'),'Donnez un nom à la vue.');
  await page.fill('#machineViewName','Mon agence');
  assert.equal(await t.text('#machineViewRecap'),'Recherche : Site métier · AA ou AB / État WAPT · Erreur. 7 colonnes, tri par Dernier contact, 50 lignes par page. Aucun poste n’est retenu.');
  await t.shot('Vues-enregistrer');await page.keyboard.press('Enter');
  await chip(page,'perso:Mon agence').waitFor();
  assert.equal(await t.status(),'Vue « Mon agence » enregistrée dans votre profil Windows.');assert(await page.locator('#machineViewForm').isHidden());
  const [sent]=await views(t);
  assert.deepEqual(Object.keys(sent),['put','over']);assert.equal(sent.over,false);assert.deepEqual(Object.keys(sent.put[0]),['name','query','layout']);
  const {name,query,layout}=sent.put[0];assert.deepEqual([name,query],['Mon agence','site:AA|AB statut:erreur']);
  assert.deepEqual([layout.sort,layout.size,layout.group,Object.keys(layout).sort().join()],[{key:'contact',order:1},50,'','group,hidden,order,size,sort,widths']);
  // Aucune donnée du relevé n’est conservée : ni nom, ni adresse, ni compte, ni identifiant, ni nombre.
  const text=JSON.stringify(sent);
  for(const h of hosts.filter(h=>names.includes(h.name)))for(const v of [h.name,h.fqdn,h.uuid,h.ip,h.user])assert(!v||!text.includes(v),v);
  assert.equal(await press(page,'perso:Mon agence').getAttribute('aria-pressed'),'true');assert.equal(await number(page,'perso:Mon agence'),String(names.length));
  assert.equal(await page.getAttribute('#machineSelected','data-count'),'1','Enregistrer ne touche pas aux cases');
  // Même nom, autre recherche : la console le dit, demande, et annuler ne change rien.
  await kept(page,'perso:Mon agence');await page.fill('#machineQuery','site:AC');await t.click('#machineViewSave');await page.fill('#machineViewName','MON AGENCE');
  assert.equal(await t.text('#machineViewConfirm'),'Remplacer');await t.click('#machineViewConfirm');
  assert.match(await t.text('dialog[open]'),/Remplacer la vue « Mon agence » \?/);
  const before=(await views(t)).length;await page.keyboard.press('Escape');assert.equal((await views(t)).length,before,'Annuler n’envoie rien');
  await t.click('#machineViewConfirm');await page.locator('dialog[open]').getByRole('button',{name:'Remplacer',exact:true}).click();
  await page.waitForFunction(()=>natif.hostViews.list.length===1&&natif.hostViews.list[0].query==='site:AC');
  assert.equal((await views(t)).filter(q=>q.put).at(-1).over,true);
  // Un refus du moteur se lit dans le formulaire, qui garde la saisie.
  await kept(page,'perso:MON AGENCE');await page.evaluate(()=>{natif.holdViews=true});
  await t.click('#machineViewSave');await page.fill('#machineViewName','Autre vue');await t.click('#machineViewConfirm');
  await t.answer('SaveViews',null,{ok:false,error:'Vues enregistrées illisibles. Aucun changement enregistré.'});
  assert.equal(await t.text('#machineViewError'),'Vues enregistrées illisibles. Aucun changement enregistré.');assert.equal(await t.kind(),'error');
  assert.equal(await page.inputValue('#machineViewName'),'Autre vue');assert.equal(await chip(page,'perso:Autre vue').count(),0);
  await page.keyboard.press('Escape');await t.end()
 },

 // Ce que le moteur refuserait ou comprendrait autrement se dit avant l’envoi.
 async limites(browser){
  const list=[{name:'Équipe',query:'site:AA'}],t=await start(browser,{hosts:hosts.slice(0,200),page:'Postes',viewport:view,init:{hostViews:{list,last:''}}}),{page}=t,verb=()=>t.text('#machineViewConfirm'),why=()=>page.getAttribute('#machineViewConfirm','title');
  await ready(page);await t.click('#machineViewSave');
  // Un accent fait un autre nom, comme pour le moteur. Une majuscule ou deux espaces, non.
  for(const [name,want] of [['equipe','Enregistrer'],['ÉQUIPE','Remplacer'],['  équipe ','Remplacer']]){await page.fill('#machineViewName',name);assert.equal(await verb(),want,name)}
  await page.fill('#machineViewName','equipe');await t.click('#machineViewConfirm');await chip(page,'perso:equipe').waitFor();assert.equal(await chip(page,'perso:Équipe').count(),1);
  // Une longue liste collée dépasse ce qu’une vue peut retenir. Le bouton le dit, le moteur n’est pas sollicité.
  await kept(page,'perso:equipe');const long=hosts.slice(0,120).map(h=>h.name).join('|');assert(long.length>1000);
  await page.fill('#machineQuery',long);await t.click('#machineViewSave');await page.fill('#machineViewName','Longue liste');
  assert(await page.locator('#machineViewConfirm').isDisabled());assert.equal(await why(),'Recherche trop longue pour une vue : mille caractères au plus.');
  await page.fill('#machineQuery',long.slice(0,900));assert(await page.locator('#machineViewConfirm').isEnabled());
  // Une tabulation collée d’un tableur devient une espace : le moteur refuse les caractères de contrôle.
  const n=(await views(t)).length;await page.evaluate(()=>wxPostes.screen.filters.set('site:AA\tstatut:erreur'));await t.click('#machineViewConfirm');await chip(page,'perso:Longue liste').waitFor();
  assert.equal((await views(t))[n].put[0].query,'site:AA statut:erreur');assert.equal(await press(page,'perso:Longue liste').getAttribute('aria-pressed'),'true');await t.end()
 },

 // Au lancement suivant, la dernière vue se propose. Rien ne s’applique sans un clic.
 async rouvrir(browser){
  const layout={order:usual.split(','),hidden:['audit','ou','model','inventory','os','fqdn','uuid','adsite','siteName','siteTown','serviceCode','ouSite','siteOrigin','siteIssue','nameSite'],widths:{ip:170},sort:{key:'contact',order:-1},group:'',size:25};
  const list=[{name:'Mon agence',query:'site:AA|AB statut:erreur',layout},{name:'Sans colonnes',query:'connexion:"hors ligne"'}];
  // Sans la carte du lancement, qui propose déjà l’écran entier.
  const t=await start(browser,{hosts,page:'Postes',viewport:view,style:{disabled:['resume']},init:{hostViews:{list,last:'perso:Mon agence'}}}),{page}=t;await ready(page);
  const wanted=hosts.filter(h=>['AA','AB'].includes(h.businessSite)&&h.status==='ERROR').length;
  assert.equal(await t.text('#machineLastView'),'Dernière vue utilisée : Mon agence · '+wanted+' postes dans ce relevé. Reprendre cette vue');
  assert.deepEqual([await page.inputValue('#machineQuery'),await count(page),await columns(page)],['',2844,usual],'Proposée, pas appliquée');
  await t.shot('Vues-reprendre');
  await page.locator('#machineTable tbody input').nth(2).check();
  await t.click('#machineLastOpen');
  assert(await page.locator('#machineLastView').isHidden());assert.equal(await count(page),wanted);
  assert.equal(await columns(page),'name,site,status,version,reachable,contact,user,ip');assert.equal(await page.inputValue('#machineSize'),'25');
  assert.equal(await page.getAttribute('#machineTable th[data-column=contact]','aria-sort'),'descending');
  assert.equal(await page.evaluate(()=>Math.round(document.querySelector('#machineTable th[data-column=ip]').getBoundingClientRect().width)),170);
  assert.equal(await page.getAttribute('#machineSelected','data-count'),'1','Une vue ne coche ni ne décoche rien');
  // Affiner garde les colonnes de la vue. Les quitter rend à chacun les siennes, qui n’ont jamais été écrites par la vue.
  await page.fill('#machineQuery','site:AA|AB statut:erreur connexion:joignable');assert.equal(await page.inputValue('#machineSize'),'25');
  assert.equal(await press(page,'perso:Mon agence').getAttribute('aria-pressed'),'true');
  await page.locator('#machineColumnTags [data-column=status] button').last().click();
  assert.deepEqual([await columns(page),await page.inputValue('#machineSize')],[usual,'0']);assert.equal(await press(page,'perso:Mon agence').getAttribute('aria-pressed'),'false');
  assert.equal((await t.calls('SaveStyle')).filter(q=>q.style.tables?.machine).length,0,'Une vue ne remplace pas la présentation de l’utilisateur');
  // Une vue sans colonnes garde celles de l’écran. Un second clic la retire.
  await press(page,'perso:Sans colonnes').click();assert.equal(await columns(page),usual);assert.equal(await count(page),hosts.filter(h=>h.reachable==='DISCONNECTED').length);
  await press(page,'perso:Sans colonnes').click();assert.deepEqual([await count(page),await page.inputValue('#machineQuery')],[2844,'']);
  // Supprimer se confirme et nomme la vue.
  await kept(page,'perso:Sans colonnes');
  const drop=chip(page,'perso:Sans colonnes').locator('.pc-drop');assert.equal(await drop.getAttribute('aria-label'),'Supprimer la vue Sans colonnes');await drop.click();
  assert.match(await t.text('dialog[open]'),/Supprimer la vue « Sans colonnes » \?/);await page.keyboard.press('Escape');assert.equal(await chip(page,'perso:Sans colonnes').count(),1);
  await drop.click();await page.locator('dialog[open]').getByRole('button',{name:'Supprimer',exact:true}).click();
  await chip(page,'perso:Sans colonnes').waitFor({state:'detached'});
  assert.deepEqual((await views(t)).at(-1),{remove:'Sans colonnes'});assert.equal(await t.status(),'Vue « Sans colonnes » supprimée.');
  assert.equal(await page.evaluate(()=>natif.hostViews.last),'','Une vue supprimée ne sera plus proposée');
  await t.end();
  // Sans dernière vue, ou avec une recherche déjà posée, aucun bandeau.
  const none=await start(browser,{hosts:hosts.slice(0,60),page:'Postes'});await ready(none.page);assert(await none.page.locator('#machineLastView').isHidden());await none.end();
  // Des vues illisibles se disent. Elles ne valent pas « aucune vue » et rien ne s’écrit par-dessus.
  const bad=await start(browser,{hosts:hosts.slice(0,60),page:'Postes',init:{hostViews:{list:[],last:'',unreadable:true}}});
  await bad.click('#machineViewSave');await bad.page.fill('#machineViewName','Essai');assert(await bad.page.locator('#machineViewConfirm').isDisabled());
  assert.match(await bad.page.getAttribute('#machineViewConfirm','title'),/illisibles/);await bad.end()
 },

 // Une commande occupe la page au moment de retenir la vue : la vue se retient après elle, au lieu de se perdre.
 async occupe(browser){
  const t=await start(browser,{hosts:hosts.slice(0,120),page:'Postes',viewport:view}),{page}=t;await ready(page);
  await press(page,'livree:erreurs').click();await t.click('#machineExport');await t.waiting('ExportTable');await page.waitForTimeout(1200);
  assert.deepEqual(await views(t),[]);await t.answer('ExportTable',{});
  await kept(page,'livree:erreurs');assert.deepEqual(await views(t),[{last:'livree:erreurs'}]);await t.end()
 },

 // Douze pastilles fournies. Chaque nombre se recalcule sur le relevé affiché, et se vérifie ici sans la page.
 async fournies(browser){
  const t=await start(browser,{hosts,page:'Postes',viewport:view}),{page}=t;await ready(page);
  const rules={erreurs:h=>h.status==='ERROR'&&h.reachable==='OK',contact:h=>older(h.contact,30),agent:h=>!!h.version&&h.version!=='2.6.1.17705',inventaire:h=>!h.inventory,ecarts:h=>!!h.siteIssue};
  assert.deepEqual(await page.evaluate(()=>[...document.querySelectorAll('#machineChips [data-view^=livree]')].map(n=>n.querySelector('button').firstElementChild.textContent)),
   ['Erreurs joignables','Contact ancien','Agent en retard','Sans inventaire','Inventaire ancien','Fin de support','Disque presque plein','Mémoire faible','Matériel ancien','Dernier démarrage','Redémarrage Windows Update','Redémarrage en attente','Écarts de site']);
  if(await page.locator('#machineViewsMore').isVisible())await t.click('#machineViewsMore');
  await page.locator('#machineTable tbody input').nth(0).check();
  for(const [id,rule] of Object.entries(rules)){
   const n=hosts.filter(rule).length;assert(n>0,id);assert.equal(await number(page,'livree:'+id),String(n),id);
   await press(page,'livree:'+id).click();assert.equal(await count(page),n,id);assert.equal(await press(page,'livree:'+id).getAttribute('aria-pressed'),'true');
   assert.deepEqual(new Set(await page.evaluate(()=>wxPostes.visible().map(h=>h.name))),new Set(hosts.filter(rule).map(h=>h.name)),id)
  }
  assert.equal(await page.getAttribute('#machineSelected','data-count'),'1');
  // Relevé étendu non lu : les deux vues le disent, sans nombre et sans vider la liste en silence.
  for(const id of ['disque','redemarrage']){
   assert.equal(await number(page,'livree:'+id),'–');assert.match(await press(page,'livree:'+id).getAttribute('title'),/relevé étendu du parc, qui n’a pas été lu/);
   await press(page,'livree:'+id).click();assert.match(await t.text('#machineQueryHint'),/relevé étendu du parc, qui n’a pas été lu/);
   assert.match(await t.text('#machineBlank, .pc-blank'),/Recherche à corriger|relevé étendu/)
  }
  // Une fois lu, elles comptent et portent sa date, qui n’est pas celle du relevé affiché.
  await page.evaluate(()=>{const G=2**30;window.wxEtendu={at:'2026-10-12T08:15:00',data(uuid){const n=+uuid.slice(-6);return n>400?null:{drives:[{name:'C:',size:200*G,free:n%50===0?5*G:90*G,system:true}],pending:n%80===0?['Windows Update']:[]}}};window.dispatchEvent(new Event('wxExtended'))});
  await page.waitForFunction(()=>['disque','redemarrage'].every(id=>/\d/.test(document.querySelector('#machineChips [data-view="livree:'+id+'"] strong').textContent)));
  assert.deepEqual([await number(page,'livree:disque'),await number(page,'livree:redemarrage')],['8','5']);
  await press(page,'livree:disque').click();assert.equal(await count(page),8);assert.equal(await t.text('#machineViewNote'),'Mesures du 12/10/2026 08:15');
  assert.match(await press(page,'livree:disque').getAttribute('title'),/Relevé étendu du 12\/10\/2026 08:15/);await t.shot('Vues-disque');
  // Le parc change : chaque nombre suit le nouveau relevé.
  await page.evaluate(()=>{const park=natif.park;natif.park=()=>{const p=park();for(const h of p.hosts)h.status=h.name.startsWith('AA')&&h.reachable==='OK'?'ERROR':'OK';return p}});
  await kept(page,'livree:disque');await t.click('#machineRefresh');await t.answer('hosts',{ready:true,count:2844,stamp:'31/12/2026 08:00:00'});await t.apply(2844);
  const n=hosts.filter(h=>h.businessSite==='AA'&&h.reachable==='OK').length;
  await page.waitForFunction(n=>document.querySelector('#machineChips [data-view="livree:erreurs"] strong').textContent===String(n),n);
  await t.end()
 },

 // Fonction coupée, repli sur une ligne, accès depuis un autre écran et reprise des filtres du tableau de bord.
 async autour(browser){
  const list=[{name:'Zone nord',query:'site:AC'}],t=await start(browser,{hosts,page:'Parc',viewport:{width:1100,height:760},init:{hostViews:{list,last:''}}}),{page}=t;
  assert.deepEqual(await page.evaluate(()=>wxVues.list().slice(0,2).map(v=>[v.key,v.name,v.query])),[['perso:Zone nord','Zone nord','site:AC'],['livree:erreurs','Erreurs joignables','statut:erreur connexion:joignable']]);
  assert.equal(await page.evaluate(()=>wxVues.open('perso:Zone nord')),true);assert.equal(await t.on(),'Postes');assert.equal(await count(page),hosts.filter(h=>h.businessSite==='AC').length);
  assert.equal(await page.evaluate(()=>wxVues.open('perso:Absente')),false);
  // Un identifiant ne désigne qu’un élément : un doublon viserait le mauvais bouton.
  assert.deepEqual(await page.evaluate(()=>{const seen=new Set();return [...document.querySelectorAll('[id]')].map(n=>n.id).filter(id=>seen.has(id)||!seen.add(id))}),[]);
  // Une seule ligne : le reste se déplie, et la vue en place reste toujours en vue.
  await ready(page);const seen=()=>page.locator('#machineChips>div:visible').count(),folded=await seen();assert(folded<14);assert.equal(await page.getAttribute('#machineViewsMore','aria-expanded'),'false');
  await t.click('#machineViewsMore');assert.equal(await seen(),15);await t.click('#machineViewsMore');assert.equal(await seen(),folded);
  await page.evaluate(()=>wxVues.open('livree:ecarts'));assert(await chip(page,'livree:ecarts').isVisible());
  // Filtres repris d’un autre écran : une seule fois, et jamais par-dessus une vue différente.
  const take=(l,once)=>page.evaluate(([l,once])=>Promise.resolve(wxVues.importer(l,once)).catch(e=>e.message),[l,once]);await kept(page,'livree:ecarts');
  assert.equal(await take([{nom:'Repris',recherche:'statut:erreur'}],true),1);const n=(await views(t)).length;
  assert.deepEqual((await views(t)).at(-1),{adopt:[{name:'Repris',query:'statut:erreur'}]});
  assert.equal(await take([{nom:'Repris',recherche:'statut:erreur'}],true),0);assert.equal((await views(t)).length,n,'Déjà repris : rien à envoyer');
  // Supprimée, une vue reprise ne revient pas au lancement suivant. Demandée à la main, elle revient.
  await page.evaluate(()=>new Promise(done=>send('SaveViews',{postes:{remove:'Repris'}},{direct:true,quiet:true,reply:done})));
  await page.evaluate(()=>wxVues.init(structuredClone(natif.hostViews)));assert.equal(await chip(page,'perso:Repris').count(),0);
  assert.equal(await take([{nom:'Repris',recherche:'statut:erreur'}],true),0);assert.equal(await chip(page,'perso:Repris').count(),0);
  assert.equal(await take([{nom:'Repris',recherche:'statut:erreur'}]),1);
  assert.equal(await take([{nom:'Zone nord',recherche:'site:AD'}]),'Une vue de Postes s’appelle déjà « Zone nord ».');assert.equal(await take([]),false);
  assert.equal(await chip(page,'perso:Repris').count(),1);await t.end();
  const off=await start(browser,{hosts:hosts.slice(0,80),page:'Postes',style:{disabled:['hostViews']},init:{hostViews:{list,last:'perso:Zone nord'}}}),p=off.page;
  assert.equal(await p.locator('#machineChips [data-view^=perso],#machineChips [data-view^=livree]').count(),0);
  for(const id of ['ViewSave','ViewForm','LastView'])assert(await p.locator('#machine'+id).isHidden(),id);
  assert.deepEqual(await p.evaluate(()=>[wxVues.list(),wxVues.open('perso:Zone nord'),wxVues.importer([{nom:'X',recherche:'site:AA'}])]),[[],false,false]);
  assert.equal((await views(off)).length,0);await off.end()
 }
};
(async()=>{
 const only=process.argv.slice(2),browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 // Un scénario en échec n’empêche pas les suivants de dire ce qu’ils ont trouvé.
 try{for(const [name,run] of Object.entries(scenarios))if(!only.length||only.includes(name))try{await run(browser)}catch(e){process.exitCode=1;console.error(name+' · '+e.stack)}}finally{await browser.close()}
 if(!process.exitCode)console.log('Vues de Postes vérifiées · enregistrer, fermer, rouvrir, appliquer, supprimer, vues fournies, relevé étendu, refus et fonction coupée sur 2 844 postes fictifs.')
})().catch(e=>{console.error(e);process.exitCode=1});
