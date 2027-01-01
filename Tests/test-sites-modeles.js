'use strict';
// Cause et lots d’un site, Analyse et Requêtes sous une entrée, paquets en régression, liste de correctifs,
// tableaux tout prêts et copie d’un widget. Les vues de la carte viennent de Rust (Tests/vues.json), les calculs
// de site y sont éprouvés dans studio/terrain/tests.rs.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require('playwright');
const {park,desk,widget,COUNT}=require('./jours-fictifs.js');
const vues=JSON.parse(fs.readFileSync(path.join(__dirname,'vues.json'),'utf8')),flat=s=>s.replace(/\s+/g,' ').trim();
const card=(t,id)=>t.page.locator('#Supervision [data-wid="'+id+'"]');
const cut=(t,keys)=>t.page.evaluate(keys=>{dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:keys}}))},keys);
const asked=async t=>(await t.calls('Studio')).at(-1).form;
const wide=async(t,list)=>{
 await t.page.waitForFunction(()=>natif.waiting.some(q=>q.op==='extended'));
 await t.page.evaluate(list=>{const i=natif.waiting.findIndex(q=>q.op==='extended'),q=natif.waiting.splice(i,1)[0],s=wxSource.current();
  natif.reply(q,{revision:s.revision,extended:{matched:s.hosts.length,missing:0,rows:s.hosts.map((h,i)=>({uuid:h.uuid,failing:i in list?list[i]:[]}))}})},list);
 await t.settle()
};

const suites={
 // 131. Cause, voisin au clavier, lot des signaux, aperçu des sites filtrés, relevé étendu depuis le site.
 async sites(browser){
  const t=await desk(browser,{hosts:park()}),{page}=t,map=page.locator('#Terrain'),studio=name=>t.answer('Studio',{...vues[name],revision:1});
  await page.evaluate(()=>show('Terrain'));await studio('Terrain-site');await t.settle();
  assert.match(flat(await map.locator('.geo-cause').innerText()),/Cause dominante Erreur WAPT · 27 postes.*Voir ces 27 postes.*Paquets en erreur non lus/i);
  assert.match(await map.locator('.geo-trend').innerText(),/^Tendance : –/);
  await t.shot('sites-cause');
  await map.locator('[data-op=step][data-key=next]').press('Enter');assert.deepEqual({op:(await asked(t)).op,key:(await asked(t)).key},{op:'step',key:'next'});
  await studio('Terrain-step');await t.settle();assert.equal(await page.evaluate(()=>document.activeElement.dataset.key),'next','Le clavier reste sur le même bouton');
  // Le relevé étendu se lit ici, et le site se recalcule.
  await map.locator('.geo-cause').getByRole('button',{name:'Relevé étendu'}).click();await wide(t,{});
  await page.waitForFunction(()=>natif.waiting.some(q=>q.action==='Studio'));assert.equal((await asked(t)).op,'open');await studio('Terrain-site');await t.settle();
  // Le motif seul s’ouvre dans Postes, sans rien cocher.
  await map.locator('[data-op=focusCause]').click();await studio('Terrain-focusCause');await t.settle();
  assert.deepEqual(await page.evaluate(()=>[document.body.dataset.page,document.getElementById('machineCount').dataset.count,wxPostes.selected().length]),['Postes','27',0]);
  // Le lot remplace la sélection en cours et dit ce qu’il écarte.
  await page.evaluate(()=>{wxPostes.focus(wxSource.current().hosts.slice(0,5),'Essai');document.getElementById('machineAll').click()});assert.equal(await page.evaluate(()=>wxPostes.selected().length),5);
  await page.evaluate(()=>show('Terrain'));await studio('Terrain-site');await t.settle();
  await map.getByRole('button',{name:'Lot signal seul'}).click();await studio('Terrain-lotsFlags');await t.settle();
  assert.deepEqual(await page.evaluate(()=>[document.body.dataset.page,wxPostes.selected().length]),['Lots',90]);
  assert.match(await page.locator('#status').innerText(),/90 postes dans le lot, 128 écartés sans signal/);
  // Aperçu : rien ne part avant la confirmation.
  await page.evaluate(()=>show('Terrain'));await studio('Terrain-open');await t.settle();
  await map.getByRole('button',{name:'Lot sur ces sites…'}).click();await studio('Terrain-batch');await t.settle();assert.equal(await page.evaluate(()=>document.activeElement.dataset.key),'signals');
  assert.match(await map.locator('.geo-batch').innerText(),/aperçu[\s\S]*1185 postes dans le lot, 1659 écartés/);assert.equal(await page.evaluate(()=>wxPostes.selected().length),90);
  await t.shot('sites-lot');await page.setViewportSize({width:900,height:600});await page.emulateMedia({colorScheme:'dark'});await page.evaluate(()=>{document.documentElement.dataset.theme='dark'});
  assert.equal(await map.evaluate(n=>n.scrollWidth<=n.clientWidth+1),true,'Rien ne déborde à 900 × 600');await t.shot('sites-lot-petit');await page.setViewportSize({width:1366,height:900});
  await map.locator('.geo-batch').getByRole('button',{name:'Préparer ce lot'}).click();assert.equal((await asked(t)).op,'batchGo');await studio('Terrain-batchGo');await t.settle();
  assert.deepEqual(await page.evaluate(()=>[document.body.dataset.page,wxPostes.selected().length]),['Lots',1185]);
  // Deux relevés complets : la base part avec trois mesures par site.
  await t.load(park(i=>i<9?{status:'ERROR'}:null),'31/12/2026 20:05:00');await page.evaluate(()=>show('Terrain'));await page.waitForFunction(()=>natif.waiting.some(q=>q.action==='Studio'));
  const {base}=await asked(t);assert(base.sites.length&&base.sites.every(s=>s.length===5&&s.slice(1).every(Number.isInteger)));
  await studio('Terrain-site');await t.settle();await cut(t,['siteCauses','signalLot','siteHeat']);
  for(const css of ['.geo-cause','.geo-trend','.geo-step','[data-op=lotsFlags]','[data-op=batch]'])assert.equal(await map.locator(css).first().isVisible(),false,css);
  assert.equal(await page.evaluate(()=>wxJours.base()),null);await t.end()
 },
 // 132. Une entrée, des modes visibles, aucune lecture à l’ouverture, résumé copié avec sa date.
 async modes(browser){
  const t=await desk(browser,{hosts:park()}),{page}=t;
  assert.equal(await page.locator('nav [data-go=Requetes]').count(),0);await page.evaluate(()=>show('Analyse'));await t.answer('Studio',{...vues['Analyse-open'],revision:1});await t.settle();
  const reads=(await t.calls('Api')).length,tab=name=>page.getByRole('button',{name,exact:true}).or(page.getByRole('tab',{name,exact:true})).first();
  await tab('Requêtes serveur').click();await t.settle();assert.equal(await page.evaluate(()=>document.body.dataset.page),'Requetes');
  assert.equal(await page.locator('nav [aria-current=page]').getAttribute('data-go'),'Analyse');assert(await page.locator('#queries').isVisible());assert.equal((await t.calls('Api')).length,reads,'Ouvrir un mode ne lit rien');
  await t.shot('analyse-modes');
  await tab('Parc chargé').click();await t.answer('Studio',{...vues['Analyse-field'],revision:1});await t.settle();
  await page.locator('#Analyse [data-op=summary]').click();await t.answer('Studio',{...vues['Analyse-field'],revision:1,copy:'Analyse du parc · Code site\nEffectif : 2844 sur 2844\nPérimètre : Parc chargé'});await t.settle();
  assert.match((await t.calls('Copy')).at(-1).text,/^Analyse du parc · Code site\nEffectif : 2844 sur 2844\nPérimètre : Parc chargé\nRelevé WAPT du \d\d\/\d\d\/\d{4} \d\d:\d\d:\d\d$/);await t.end()
 },
 // 132. Nouvelles erreurs, erreurs corrigées, postes non comparés. Une seule lecture ne compare rien.
 async paquets(browser){
  const t=await desk(browser,{hosts:park()}),{page}=t,box=page.locator('#bilans [data-bilan=paquets]');
  await page.evaluate(()=>show('Analyse'));await t.answer('Studio',{...vues['Analyse-open'],revision:1});await t.settle();
  assert.match(flat(await box.innerText()),/se lisent avec le relevé étendu.*Paquets inconnus –/);
  await page.evaluate(()=>wxEtendu.ask());await wide(t,{0:['demo-outil'],1:['demo-outil','demo-socle'],2:null});
  assert.match(flat(await box.innerText()),/2 postes avec un paquet en erreur\. Relisez.*demo-outil 2 demo-socle 1 Paquets inconnus 1/);
  await box.getByRole('button',{name:/Détail/}).click();const table=page.locator('#bilansDetail');
  assert.match(flat(await table.innerText()),/Un seul relevé étendu.*demo-outil 2 – – –/);
  await page.evaluate(()=>wxEtendu.ask());await wide(t,{0:['demo-outil'],2:['demo-outil'],3:['Demo-Outil'],4:null});
  assert.match(flat(await box.innerText()),/3 postes avec un paquet en erreur\. 1 nouvelle erreur depuis le/);
  assert.match(flat(await table.innerText()),/demo-outil 3 1 1 1.*demo-socle 0 0 1 0/);await t.shot('analyse-paquets');
  await box.getByLabel('Postes à ouvrir').selectOption('added');await table.locator('tbody tr').filter({hasText:'demo-outil'}).dblclick();await t.settle();
  assert.deepEqual(await page.evaluate(()=>[document.body.dataset.page,document.getElementById('machineCount').dataset.count]),['Postes','1']);
  await cut(t,['packageTrend']);await page.evaluate(()=>show('Analyse'));assert.equal(await box.count()&&await box.isVisible(),0===await box.count()?0:false);assert.equal(await page.evaluate(()=>wxBilans.list().some(b=>b.id==='paquets')),false);await t.end()
 },
 // 132. Vingt correctifs au plus, d’une recherche à l’autre.
 async correctifs(browser){
  const t=await desk(browser,{hosts:park()}),{page}=t,updates=Array.from({length:24},(_,i)=>({kb:'KB50000'+(10+i),ids:['abcdef00-'+i],titles:['Mise à jour '+i],severity:'',product:''}));
  await page.evaluate(()=>show('Applications'));await page.locator('[data-tab=updates]').click();await page.fill('#lgUpdate','Mise');await page.click('#lgUpdateFind');await t.answer('fleetUpdates',{updates,unnumbered:0,truncated:false});await t.settle();
  const copy=page.locator('#lgUpdatePick');assert.equal(await copy.isVisible(),false);
  await page.locator('#Applications').getByLabel('Sélectionner KB5000010',{exact:true}).click();assert.equal(flat(await copy.innerText()),'Copier les identifiants · 1 sur 20');
  await page.locator('#Applications th.tw-tick input:visible').first().click();assert.match(await copy.innerText(),/20 sur 20/);assert.match(await page.locator('#status').innerText(),/4 correctifs non ajoutés/);
  await t.shot('correctifs');await copy.click();const text=(await t.calls('Copy')).at(-1).text.split('\n');
  assert.equal(text.length,21);assert.match(text[0],/^20 correctifs préparés · lus dans WAPT le \d\d\/\d\d\/\d{4}/);assert(text.includes('KB5000010\tabcdef00-0\tMise à jour 0'));
  assert.equal((await t.calls('Copy')).at(-1).op,'updateBatch');
  const first=page.locator('#Applications').getByLabel('Sélectionner KB5000010',{exact:true});
  await t.settle();await cut(t,['updateBatch']);assert(await first.isDisabled());assert(await copy.isHidden());
  assert.equal(await page.evaluate(()=>send('Copy',{op:'updateBatch',text:'Fictif'})),false);
  await cut(t,[]);assert(await first.isEnabled());assert(!await first.isChecked());assert(await copy.isHidden());
  await first.click();assert(await copy.isVisible());await t.load(park());assert(await copy.isHidden());
  assert.equal((await t.calls('Copy')).length,1);await t.end()
 },
 // 133. Trois tableaux en un clic. L’annuaire donne sa date et sa validité, ou « – ».
 async modeles(browser){
  const t=await desk(browser,{hosts:park()}),{page}=t,at=Math.floor(Date.now()/1000);
  const make=async name=>{await page.getByRole('button',{name:'Nouveau tableau'}).first().click();await page.locator('.sv-models').getByRole('button',{name}).click();await t.settle();return page.evaluate(()=>{const d=natif.saves.at(-1);return d.boards.find(b=>b.id===d.active)})};
  const safe=await make('Sécurité');assert.equal(safe.title,'Sécurité');
  assert.equal(await page.evaluate(()=>natif.saves.at(-1).version),2,'Les nouveaux indicateurs protègent leur tableau');
  // Le parc fictif a des audits en échec et aucune erreur WAPT. Les barres doivent retrouver les mêmes postes que le compteur.
  const audits=await page.evaluate(()=>wxSupervision.vues.current().filter(w=>w.title==='Audits en erreur par site'||w.metric==='auditError'&&w.type==='number')
   .map(w=>({type:w.type,total:w.value,hosts:w.points.flatMap(p=>p.hosts.map(h=>h.name)).sort()})));
  const failed=park().filter(h=>h.audit==='ERROR').map(h=>h.name).sort();
  assert.deepEqual(audits,['number','bar'].map(type=>({type,total:failed.length,hosts:failed})));
  const lock=safe.widgets.find(w=>w.metric==='adw-locked').id;assert.match(flat(await card(t,lock).innerText()),/^Utilisateurs verrouillés – À créer dans Supervision AD : mesure « Utilisateurs verrouillés »/);
  const item=(id,when,value)=>({id,metric:'locked',title:'Verrous '+id,type:'number',at:when,expiresAt:when+3600,ttlMinutes:60,total:90,value,rows:[{label:'Verrouillé',value}],scope:'Unité fictive',sourceLabel:'Annuaire'});
  const bridge=list=>page.evaluate(list=>dispatchEvent(new CustomEvent('wxAdSupervision',{detail:{adWidgets:list,probes:[]}})),list);
  await bridge([item('adw-1',at-9000,8),item('adw-2',at,3)]);await t.settle();assert.match(flat(await card(t,lock).innerText()),/Utilisateurs verrouillés.*3.*Valide/);await t.shot('modele-securite');
  await bridge([item('adw-1',at-9000,8)]);await t.settle();assert.match(flat(await card(t,lock).innerText()),/Validité dépassée/);
  const units=await make('Unités d’organisation');
  assert(units.widgets.some(w=>w.metric==='conf-site'&&w.title==='Écarts de site'));
  assert.equal(units.widgets.filter(w=>w.metric==='ou').length,5);assert.deepEqual([...new Set(units.widgets.map(w=>w.filter))],['all','error','upgrade','offline','stale']);await t.shot('modele-unites');
  const top=await make('Direction');assert(top.widgets.some(w=>w.metric==='site'&&w.size==='wide'));await t.shot('modele-direction');
  assert.equal((await make('Direction')).title,'Direction 2');
  await cut(t,['boardModels']);await page.getByRole('button',{name:'Nouveau tableau'}).first().click();assert.equal(await page.locator('.sv-models').count(),0);
  const choices=page.locator('dialog.sv-modal select option');
  assert.equal(await choices.filter({hasText:'Sécurité'}).count(),0);assert.equal(await choices.filter({hasText:'Maintenance'}).count(),1);
  await page.keyboard.press('Escape');await t.vue('reunion');
  const offered=await page.getByLabel('Tableau de la réunion').locator('option').evaluateAll(nodes=>nodes.map(o=>o.value));
  assert(offered.includes('t:action')&&offered.includes('b:'+safe.id),'Les tableaux enregistrés restent disponibles');
  for(const key of ['security','units','direction']){
   assert(!offered.includes('t:'+key));
   assert.equal(await page.evaluate(k=>wxSupervision.vues.use('',k).then(()=>true,()=>false),key),false)
  }
  await t.end()
 },
 // 133. La copie s’ouvre sur son périmètre, garde sa section, et l’original ne bouge pas.
 async variante(browser){
  const t=await desk(browser,{hosts:park(i=>i<7?{status:'ERROR'}:null)}),{page}=t,dialog=page.locator('dialog.sv-modal');
  const start={active:'b1',boards:[{id:'b1',title:'Essai',slides:[],widgets:[{...widget('a','os'),section:'Atelier'},{...widget('b','total'),section:'Fin'}]}]};
  await t.setDoc(start.boards);await t.load(park(i=>i<7?{status:'ERROR'}:null),'31/12/2026 20:05:00');await t.settle();
  await page.locator('#sv-edit').click();const copy=()=>card(t,'a').getByRole('button',{name:'Dupliquer avec variante'}).click();await copy();
  assert.equal(await page.evaluate(()=>document.activeElement.closest('label')?.textContent.startsWith('Périmètre du widget')),true);
  const title=await dialog.getByLabel('Titre du widget').inputValue();assert.match(title,/ · variante$/);
  await dialog.getByRole('button',{name:'Annuler'}).click();assert.equal(await page.evaluate(()=>natif.saves.length),0);
  await copy();await dialog.getByLabel('Périmètre du widget').selectOption('error');await dialog.locator('button[type=submit]').click();await dialog.waitFor({state:'detached'});await t.settle();
  const [a,b,c]=await page.evaluate(()=>natif.saves.at(-1).boards[0].widgets);
  assert.deepEqual([a.id,a.filter,c.id],['a','all','b']);assert.deepEqual({...b,id:a.id,title:a.title,filter:'all'},a);assert.equal(b.filter,'error');assert.equal(b.title,title);assert.notEqual(b.id,a.id);
  assert.match(flat(await card(t,b.id).innerText()),/\b7\b/);
  await copy();assert.match(await dialog.getByLabel('Titre du widget').inputValue(),/ · variante 2$/);await dialog.getByRole('button',{name:'Annuler'}).click();
  await card(t,b.id).getByRole('button',{name:'Retirer'}).click();await dialog.locator('button[type=submit]').click();await t.settle();assert.deepEqual(await page.evaluate(()=>natif.saves.at(-1).boards[0].widgets.map(w=>w.id)),['a','b']);
  await cut(t,['boardModels']);assert.equal(await card(t,'a').getByRole('button',{name:'Dupliquer avec variante'}).count(),0);await t.end()
 }
};
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME,headless:true}),only=process.argv.slice(2);let bad=0;
 for(const [name,run] of Object.entries(suites)){
  if(only.length&&!only.includes(name))continue;
  try{await run(browser)}catch(e){bad++;console.error('ÉCHEC '+name+' · '+String(e.stack||e).split('\n').slice(0,9).join('\n'));for(const c of browser.contexts())await c.close()}
 }
 await browser.close();if(bad)process.exit(1);
 console.log('Sites, modes d’analyse, paquets, correctifs, tableaux tout prêts et variantes OK.')
})();
