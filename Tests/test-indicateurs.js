'use strict';
// « Nouvelle règle » et widgets de conformité de Supervision, sur 2 844 postes fictifs. Les bornes de Rust sont
// éprouvées dans prefs/supervision.rs, les lectures WAPT sur le banc dans test-recette-parc.js (conformite).
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const {park,desk,widget,COUNT}=require('./jours-fictifs.js');
const board=(id,widgets)=>({id,title:id,widgets,slides:[]}),old=ago=>new Date(Date.now()-ago*864e5).toISOString();
const flat=s=>s.replace(/\s+/g,' ').trim(),digits=s=>/\d/.test(s)?Number(s.replace(/\D/g,'')):s.trim();
const card=(t,id)=>t.page.locator('#Supervision [data-wid="'+id+'"]'),value=async(t,id)=>digits(await card(t,id).locator('.sv-number').innerText());
const said=async(t,id)=>flat(await card(t,id).innerText());
const list=t=>t.page.evaluate(()=>({page:document.body.dataset.page,count:Number(document.getElementById('machineCount').dataset.count),picked:wxPostes.selected().length}));
const back=async t=>{await t.page.evaluate(()=>show('Supervision'));await t.settle()};
const open=async(t,node)=>{await node.click();await t.settle();const got=await list(t);assert.equal(got.page,'Postes');assert.equal(got.picked,0,'Ouvrir ne coche rien');await back(t);return got.count};
const counts=async t=>Object.fromEntries(await t.page.locator('#svRulePreview .sv-count').evaluateAll(l=>l.map(n=>[n.dataset.count,n.firstChild.textContent])).then(l=>l.map(([k,v])=>[k,digits(v)])));
const cut=(t,keys)=>t.page.evaluate(keys=>{dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:keys}}))},keys);
const load=async(t,boards,hosts,stamp='31/12/2026 20:05:00')=>{await t.setDoc(boards);await t.load(hosts,stamp)};

const suites={
 // 127. Composer, voir l’effectif et les exclus, créer, retrouver le même nombre dans Postes, puis modifier.
 async regle(browser){
  // 12 erreurs, 10 états inconnus, et 30 contacts anciens dont 4 parmi les erreurs.
  const hosts=park(i=>i<12?{status:'ERROR',contact:old(i<4?60:0)}:i<22?{status:'',contact:old(0)}:{status:'OK',contact:old(i<48?60:0)});
  const t=await desk(browser,{hosts}),{page}=t,dialog=page.locator('dialog.sv-ruler');
  await page.locator('#svRule').click();await dialog.waitFor();
  assert.deepEqual(await counts(t),{matched:12,excluded:COUNT-22,unknown:10});
  assert.equal(await dialog.locator('.sv-sentence').innerText(),'État WAPT est en erreur.');assert.equal(await dialog.getByLabel('Nom de l’indicateur').inputValue(),'État WAPT est en erreur');
  // Une seconde condition, au clavier : le focus y est déjà.
  await dialog.locator('#svAddCondition').press('Enter');
  assert.equal(await page.evaluate(()=>document.activeElement.closest('.sv-condition')?.getAttribute('aria-label')),'Condition 2');
  const second=dialog.getByRole('group',{name:'Condition 2'});
  // Combinaison refusée : la raison, aucun nombre, rien de créé.
  assert.equal(await second.getByLabel('Champ').inputValue(),'audit','Un autre champ que le premier');
  await second.getByLabel('Champ').selectOption('status');await second.getByLabel('Valeur').selectOption('ok');assert.match(await dialog.locator('#svRuleWrong').innerText(),/aucun poste ne peut remplir/);assert.deepEqual(await counts(t),{});
  await dialog.locator('button[type=submit]').click();assert(await dialog.isVisible());assert.match(await dialog.locator('[role=alert]').innerText(),/aucun poste/);assert.equal(await page.evaluate(()=>natif.saves.length),0);
  await second.getByLabel('Champ').selectOption('contact');await second.getByLabel('Nombre de jours').fill('0');assert.match(await dialog.locator('#svRuleWrong').innerText(),/de 1 à 3 650 jours/);
  await second.getByLabel('Nombre de jours').fill('30');
  // Un contact récent écarte le poste, même si son état est inconnu.
  assert.deepEqual(await counts(t),{matched:4,excluded:COUNT-4,unknown:0});
  await dialog.getByLabel('Afficher').selectOption('bar');await dialog.getByLabel('Répartir par').selectOption('os');await dialog.getByLabel('Nom de l’indicateur').fill('Erreurs sans nouvelles');
  await dialog.locator('button[type=submit]').click();await dialog.waitFor({state:'detached'});await t.settle();
  const saved=await page.evaluate(()=>natif.saves.at(-1));assert.equal(saved.version,2);
  const made=saved.boards[0].widgets.at(-1);assert.deepEqual(made.when,{all:[{field:'status',op:'is',value:'error'},{field:'contact',op:'older',value:30}],split:'os'});assert.equal(made.metric,'rule');assert.equal(made.section,'Mes règles');
  assert.match(await said(t,made.id),/Erreurs sans nouvelles.*Windows 11.*4/);assert.equal(await open(t,card(t,made.id).locator('.sv-go')),4);
  assert.equal((await page.evaluate(()=>natif.waiting.length)),0);
  // Modifier repart des mêmes conditions. Annuler ne change rien.
  await page.locator('#sv-edit').click();await card(t,made.id).getByRole('button',{name:'Modifier'}).click();
  await page.locator('dialog.sv-modal').getByLabel('Titre du widget').fill('Titre en cours');
  assert.equal(await page.locator('dialog.sv-modal').getByLabel('Indicateur',{exact:true}).inputValue(),'rule');await page.locator('#svRuleEdit').click();await dialog.waitFor();
  assert.equal(await dialog.getByLabel('Nom de l’indicateur').inputValue(),'Titre en cours','La saisie du premier formulaire suit');
  assert.equal(await dialog.locator('.sv-condition').count(),2);await dialog.getByRole('button',{name:'Retirer la condition 2'}).click();assert.equal((await counts(t)).matched,12);
  await dialog.getByRole('button',{name:'Annuler'}).click();await t.settle();assert.equal((await page.evaluate(()=>natif.saves.length)),1);
  await t.end()
 },
 // 127. En démonstration, sans serveur : la règle se crée en mémoire, rien n’est lu ni ouvert.
 async demonstration(browser){
  const t=await desk(browser,{connect:false,hosts:park()}),{page}=t,dialog=page.locator('dialog.sv-ruler');
  await page.getByRole('button',{name:'Essayer la démonstration'}).click();await t.answer('SupervisionDemo',{hosts:park(i=>i<60?{status:'ERROR'}:i<65?{status:''}:null),server:'demo',user:'demo'});await t.settle();
  await page.locator('#svRule').click();assert.deepEqual(await counts(t),{matched:60,excluded:COUNT-65,unknown:5});await dialog.locator('button[type=submit]').click();await dialog.waitFor({state:'detached'});await t.settle();
  const made=page.locator('#Supervision .sv-card').last();assert.equal(digits(await made.locator('.sv-number').innerText()),60);assert.match(flat(await made.innerText()),/5 postes inconnus/);assert.equal(await made.locator('button').count(),0);
  assert.equal(await page.evaluate(()=>natif.saves.length),0);assert.equal((await t.calls('Api')).filter(q=>q.op!=='probe').length,0);await t.end()
 },
 // 127. Relevé vide, champ absent, donnée inconnue : « – » et la raison, jamais zéro. Fonction coupée.
 async absences(browser){
  const rule=(id,...all)=>widget(id,'rule',{when:{all,split:''}}),c=(field,op,value)=>({field,op,...(value===undefined?{}:{value})});
  const boards=[board('b1',[rule('w1',c('audit','is','error')),rule('w2',c('model','missing')),rule('w3',c('status','is','error')),rule('w4',c('site','is','Site 01'),c('status','isNot','error'))])];
  const t=await desk(browser,{hosts:park()}),{page}=t;await load(t,boards,park(()=>({audit:'',model:''})));
  for(const id of ['w1','w2']){assert.equal(await value(t,id),'–');assert.match(await said(t,id),/Champ absent du relevé/)}
  assert.equal(await value(t,'w3'),0,'Aucun poste en erreur, donnée connue');assert.equal(await value(t,'w4'),24,'Le nom du site convient autant que son code');
  await cut(t,['ownRules']);await t.settle();assert.equal(await page.locator('#svRule:visible').count(),0);assert.match(await said(t,'w3'),/Règles composées désactivées/);assert.equal(await value(t,'w3'),'–');await cut(t,[]);
  await load(t,boards,[],'31/12/2026 20:10:00');for(const id of ['w1','w3']){assert.equal(await value(t,id),'–');assert.match(await said(t,id),/Relevé vide|absent/)}
  await t.end()
 },
 // 128. Chaque widget compte ses inconnus à part et ouvre exactement les postes annoncés.
 async conformite(browser){
  const twin='00000000-0000-4000-8000-000000000001';
  const hosts=park((i,h)=>({ip:'',siteIssue:i<5?'Écart nom / OU':i<8?'À identifier':'',inventory:i<20?old(45):i<27?'':h.inventory,contact:old(0),user:i<3?'':i<10?'LABO\\a, LABO\\b':h.user,...(i===1?{uuid:twin}:{}),...(i===40||i===41?{name:'PC-DOUBLE'}:{})}));
  const W=['quality','site','inventory','users','errors','windows'].map(k=>widget(k,'conf-'+k)).concat(widget('package','conf-package',{type:'table',package:{name:'demo-outil',version:'2.0',exact:false}}),widget('part','conf-package',{type:'table',filter:'upgrade',package:{name:'demo-outil',version:'2.0',exact:false}}));
  const t=await desk(browser,{hosts:park()}),{page}=t;await load(t,[board('b1',W)],hosts);
  assert.equal(await value(t,'site'),5);assert.match(await said(t,'site'),/3 postes inconnus/);assert.equal(await open(t,card(t,'site').locator('.sv-unknown')),3);assert.equal(await open(t,card(t,'site').locator('.sv-frame')),5);
  assert.equal(await value(t,'inventory'),20);assert.match(await said(t,'inventory'),/7 postes inconnus/);assert.equal(await open(t,card(t,'inventory').locator('.sv-frame')),20);
  assert.equal(await value(t,'users'),COUNT-3);assert.doesNotMatch(await said(t,'users'),/LABO/);
  // Deux fiches au même UUID et deux au même nom sont à vérifier. La qualité reprend les contrôles de l’écran Serveur.
  assert.equal(await value(t,'quality'),4);assert.equal(await open(t,card(t,'quality').locator('.sv-frame')),4);
  // Rien n’est lu sans clic, et rien de non lu ne vaut zéro.
  for(const [id,why] of [['errors',/Relevé étendu non lu/],['windows',/Aucun bilan Windows/],['package',/non lues sur ce relevé/]]){assert.equal(await value(t,id),'–');assert.match(await said(t,id),why)}
  assert.equal((await t.calls('Api')).filter(q=>['package','extended'].includes(q.op)).length,0);
  // Les quatre états d’un paquet, avec une fiche en double toujours inconnue.
  await card(t,'package').locator('.sv-read-package').click();const answer=async(rows,warning='')=>{await page.waitForFunction(()=>natif.waiting.some(q=>q.op==='package'));await page.evaluate(([rows,warning])=>{const i=natif.waiting.findIndex(q=>q.op==='package'),q=natif.waiting.splice(i,1)[0];natif.reply(q,{package:'demo-outil',rows,warning})},[rows,warning]);await t.settle()};
  const line=(i,version,status='OK')=>({name:'PC',package:'demo-outil',uuid:hosts[i].uuid,version,status}),all=hosts.map((_,i)=>i).slice(0,COUNT-6);
  const rows=all.map(i=>line(i,i<12?'1.0':'2.0-3',i===20?'ERROR':i===21?'':'OK'));await answer(rows);
  const states=()=>card(t,'package').locator('.sv-frame').innerText().then(flat);
  // 0 et 1 partagent un UUID : inconnus. 2 à 11 ont une version différente, 20 est en erreur, 21 n’a pas d’état.
  let text=await states();for(const part of [/Version différente 10\b/,/Absent 6\b/,/En erreur 1\b/,/Inconnu 3\b/])assert.match(text,part);assert.match(text,new RegExp('Conforme '+(COUNT-20).toLocaleString('fr-FR').replace(/\s/g,' ')));
  // Le filtre cache l’autre fiche du même UUID : celle qui reste ne devient pas sûre pour autant.
  assert.match(flat(await card(t,'part').locator('.sv-frame').innerText()),/Inconnu 1\b/);
  // Lecture incomplète : les absents deviennent inconnus, et la carte le dit.
  await card(t,'package').locator('.sv-read-package').click();await answer(rows,'Réponse partielle.');text=await states();assert.doesNotMatch(text,/Absent/);assert.match(text,/Inconnu 9\b/);assert.match(text,/lecture incomplète/);
  // Paquets en erreur, depuis le relevé étendu.
  await card(t,'errors').getByRole('button',{name:'Lire le relevé étendu'}).click();await page.waitForFunction(()=>natif.waiting.some(q=>q.op==='extended'));
  await page.evaluate(()=>{const i=natif.waiting.findIndex(q=>q.op==='extended'),q=natif.waiting.splice(i,1)[0],s=wxSource.current();
   natif.reply(q,{revision:s.revision,extended:{matched:s.hosts.length,missing:0,rows:s.hosts.slice(2).map((h,i)=>({uuid:h.uuid,failing:i<3?['demo-outil','demo-socle']:i<5?['demo-outil']:i<9?null:[]}))}})});await t.settle();
  assert.equal(await value(t,'errors'),5,await said(t,'errors'));assert.match(await said(t,'errors'),/2 paquets en erreur sur 5 postes .*6 postes inconnus/);
  // Bilan Windows de la session : un nom rapproché, un nom hors du parc, le reste non interrogé.
  await page.evaluate(names=>{window.wxFleet={at:Date.now(),partial:false,rows:[...names.map((name,i)=>({name,status:i?'OK':'Alerte'})),{name:'AILLEURS',status:'Alerte'},{name:'PC-DOUBLE',status:'Alerte'}]};dispatchEvent(new Event('wxFleetRead'))},[hosts[30].name,hosts[31].fqdn.toUpperCase()]);await t.settle();
  assert.equal(await value(t,'windows'),1);assert.equal(await card(t,'windows').getByRole('button',{name:'Ouvrir le bilan Windows'}).count(),0);assert.match(await said(t,'windows'),/2 postes lus/);assert.equal(await open(t,card(t,'windows').locator('.sv-frame')),1);
  // Un nouveau relevé ne garde pas la lecture d’un paquet faite sur l’ancien.
  await t.load(hosts,'31/12/2026 21:00:00');assert.match(await said(t,'package'),/non lues sur ce relevé/);
  await cut(t,['complianceWidgets']);await t.settle();assert.match(await said(t,'site'),/désactivés dans les réglages/);assert.equal(await value(t,'site'),'–');
  await t.end()
 },
 // Une réponse d’un autre paquet ou d’un ancien parc n’entre pas dans la carte. Le formulaire refuse un nom faux.
 async paquet(browser){
  const t=await desk(browser,{hosts:park()}),{page}=t,dialog=page.locator('dialog.sv-modal');
  await page.locator('#sv-edit').click();await page.getByRole('button',{name:'Ajouter un widget'}).first().click();
  assert.equal(await dialog.getByLabel('Paquet attendu').isVisible(),false);await dialog.getByLabel('Indicateur',{exact:true}).selectOption('conf-package');
  await dialog.locator('button[type=submit]').click();assert.match(await dialog.locator('[role=alert]').innerText(),/nom exact/);
  await dialog.getByLabel('Paquet attendu').fill('demo-outil');await dialog.getByLabel('Version minimale').fill('abc');await dialog.locator('button[type=submit]').click();assert.match(await dialog.locator('[role=alert]').innerText(),/version illisible/);
  await dialog.getByLabel('Version minimale').fill('2.0');await dialog.locator('button[type=submit]').click();await dialog.waitFor({state:'detached'});await t.settle();
  const made=await page.evaluate(()=>natif.saves.at(-1));assert.equal(made.version,2);assert.deepEqual(made.boards[0].widgets.at(-1).package,{name:'demo-outil',version:'2.0',exact:false});
  const id=made.boards[0].widgets.at(-1).id;await page.locator('#sv-edit').click();await card(t,id).locator('.sv-read-package').click();await page.waitForFunction(()=>natif.waiting.some(q=>q.op==='package'));
  await page.evaluate(()=>{const i=natif.waiting.findIndex(q=>q.op==='package'),q=natif.waiting.splice(i,1)[0];natif.reply(q,{package:'autre',rows:[],warning:''})});await t.settle();
  assert.equal(await value(t,id),'–');assert.match(await said(t,id),/ne correspond pas/);await t.end()
 }
};
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME,headless:true}),only=process.argv.slice(2);let bad=0;
 for(const [name,run] of Object.entries(suites)){
  if(only.length&&!only.includes(name))continue;
  try{await run(browser)}catch(e){bad++;console.error('ÉCHEC '+name+' · '+String(e.stack||e).split('\n').slice(0,9).join('\n'));for(const c of browser.contexts())await c.close()}
 }
 await browser.close();if(bad)process.exit(1);
 console.log('Nouvelle règle, absences, widgets de conformité et paquet attendu OK.')
})();
