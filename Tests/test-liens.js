'use strict';
// Liens copiés et ouverts sur la page assemblée. Le natif simulé joue Rust : il écrit le lien, relit la cible
// et refuse. La page n’ouvre que ce qu’il a vérifié sur le relevé affiché. Parc et annuaire fictifs.
const assert=require('node:assert/strict'),{chromium}=require('playwright');
const {start}=require('./natif-lectures');
const guid='11111111-0000-4000-8000-000000000001';
// Le bouton d’une fiche, tel que l’écrit Rust/src/lien.rs. test-recette-ad.js le rejoue avec le vrai contrôleur.
const fiche={module:'Annuaire',revision:1,html:'<section class="card"><button class="outline ad-link" data-key="user:'+guid+'">Copier le lien</button></section>'};

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined});
 const open=async(o={})=>{
  const t=await start(browser,{viewport:{width:1366,height:768},...o}),{page}=t;
  t.links=async()=>(await t.calls('Link')).map(({op,on,index,revision,text,id})=>Object.fromEntries(Object.entries({op,on,index,revision,text,id}).filter(x=>x[1]!==undefined)));
  t.copied=async()=>(await t.calls('Copy')).map(q=>q.text);
  t.paste=async text=>{await page.waitForFunction(()=>!locked());await page.keyboard.press('Control+k');await page.fill('#quickInput',text);assert.equal(await page.locator('#quickRows button span').first().textContent(),'Ouvrir ce lien');await page.keyboard.press('Enter')};
  // La réponse de Rust au démarrage, avec le lien donné par WAPTEXT.exe --open.
  t.launch=link=>page.evaluate(link=>{const plain=natif.reply;natif.reply=(q,d,x)=>plain(q,q.action==='Init'?{...d,link}:d,x);send('Init')},link);
  return t
 };
 try{
  let t=await open(),{page}=t;
  // Un poste, depuis son menu. La page donne un rang du relevé affiché, jamais un nom à recopier.
  await page.evaluate(()=>show('Postes'));await page.locator('#machineTable tbody tr').nth(4).click({button:'right'});
  await page.locator('#wxMenu [data-command=link]').click();
  assert.deepEqual(await t.links(),[{op:'copy',on:'host',index:4,revision:1}]);assert.deepEqual(await t.copied(),[]);
  await t.answer('copy',{text:'waptext-cli.exe open poste pc-lab-0005.wxdemo.local'});
  assert.deepEqual(await t.copied(),['waptext-cli.exe open poste pc-lab-0005.wxdemo.local']);
  await page.waitForFunction(()=>/^Lien copié\./.test(document.getElementById('status').textContent));assert.equal(await t.kind(),'ok');
  // Deux postes au même nom : Rust refuse, rien n’arrive dans le presse-papiers.
  await page.locator('#machineTable tbody tr').nth(5).click({button:'right'});await page.locator('#wxMenu [data-command=link]').click();
  await t.answer('copy',{},{ok:false,error:'Aucun nom ne désigne ce poste seul dans le relevé. Un lien ouvrirait peut-être un autre poste.'});
  assert.equal((await t.copied()).length,1);assert.match(await t.status(),/^Aucun nom ne désigne ce poste seul/);

  // Une recherche porte tous les filtres, menus compris. Ce que le lien ne sait pas reprendre se dit.
  await page.fill('#machineQuery','-statut:ok');await page.selectOption('#machineSite','Centre');await page.click('#machineLink');
  assert.deepEqual((await t.links()).at(-1),{op:'copy',on:'search',text:'-statut:ok site:Centre'});
  await t.answer('copy',{text:'waptext-cli.exe open recherche -statut~3Aok+site~3A~22Centre~22'});await page.waitForFunction(()=>/^Lien copié\./.test(document.getElementById('status').textContent));
  assert.doesNotMatch(await t.status(),/ne reprend pas/);await t.shot('Lien-recherche');
  // Le texte donné au lien retrouve bien les mêmes postes.
  const shown=await page.getAttribute('#machineCount','data-count');assert.equal(await page.evaluate(()=>wxPostes.open('-statut:ok site:Centre')),true);assert.equal(await page.getAttribute('#machineCount','data-count'),shown);assert(Number(shown)>0);
  await page.evaluate(()=>wxPostes.focus(wxSource.current().hosts.slice(0,3),'Groupe d’essai'));await page.click('#machineLink');await t.answer('copy',{text:'waptext-cli.exe open recherche x'});
  await page.waitForFunction(()=>/ne reprend pas le groupe ouvert/.test(document.getElementById('status').textContent));assert.equal(await t.kind(),'warn');
  await page.evaluate(()=>wxPostes.open(''));await page.click('#machineLink');
  assert.deepEqual((await t.links()).at(-1),{op:'copy',on:'search',text:''});await t.answer('copy',{},{ok:false,error:'Écrivez une recherche avant de copier son lien.'});

  // Une fiche de l’explorateur AD : la page filtre le HTML de Rust. Son bouton doit garder de quoi copier.
  await page.evaluate(()=>show('Annuaire'));await t.answer('open',fiche);
  await page.locator('#Annuaire').getByRole('button',{name:'Copier le lien'}).click();
  assert.deepEqual((await t.links()).at(-1),{op:'copy',on:'user',id:guid});await t.answer('copy',{text:'waptext-cli.exe open fiche compte '+guid});
  assert.equal((await t.copied()).at(-1),'waptext-cli.exe open fiche compte '+guid);
  // Les raccourcis « même unité, même modèle » d’un poste portent un autre data-link. Ils ouvrent Postes, sans lien.
  const before=(await t.links()).length;await page.evaluate(()=>wxSource.open(wxSource.current().hosts[3]));
  await page.locator('#fcLinks [data-link=ou]').click();assert.equal(await t.on(),'Postes');assert.equal((await t.links()).length,before);

  // Un lien collé dans Ctrl + K. Rust le relit, la page montre la cible vérifiée.
  await page.evaluate(()=>show('Parc'));
  const text='waptext-cli.exe open poste pc-lab-0009.wxdemo.local';await t.paste(text);
  assert.deepEqual((await t.links()).at(-1),{op:'open',text});assert.equal(await t.on(),'Parc','Rien ne s’ouvre avant la réponse');
  await t.answer('open',{kind:'host',index:8,revision:1});assert.equal(await t.on(),'Accueil');assert.equal(await page.inputValue('#target'),'pc-lab-0009.wxdemo.local');
  // Absent, en double ou relevé changé entre-temps : un message, l’écran et la cible ne bougent pas.
  await page.evaluate(()=>show('Parc'));
  for(const error of ['Aucun poste de ce relevé ne répond à pc-lab-0009.wxdemo.local. Il a été retiré, renommé, ou votre compte WAPT ne le voit pas. Rien ne s’est ouvert.','2 postes répondent à pc-lab-0009.wxdemo.local dans ce relevé. Demandez un lien copié depuis la bonne fiche. Rien ne s’est ouvert.']){
   await t.paste(text);await t.answer('open',{},{ok:false,error});assert.equal(await t.status(),error);assert.equal(await t.on(),'Parc')
  }
  await t.paste(text);await t.answer('open',{kind:'host',index:3,revision:9});assert.match(await t.status(),/Le relevé WAPT a changé/);assert.equal(await t.on(),'Parc');
  await t.paste('open recherche site~3AEst');await t.answer('open',{kind:'search',text:'site:Est'});assert.equal(await t.on(),'Postes');assert.equal(await page.inputValue('#machineQuery'),'site:Est');
  await t.paste('WAPTEXT.exe --open fiche compte '+guid);await t.answer('open',{kind:'card',key:'user:'+guid});assert.equal(await t.on(),'Annuaire');
  assert.equal((await t.calls('openObject')).at(-1).form.key,'user:'+guid);
  await page.evaluate(()=>{for(const q of natif.waiting.splice(0))natif.reply(q,{module:'Annuaire',html:'<p>Fiche</p>',revision:1})});
  await t.paste('open poste Depot');await t.answer('open',{kind:'page',page:'Depot'});assert.equal(await t.on(),'Depot');
  // La console comprend la même commande. Elle passe par la même relecture.
  await page.evaluate(()=>show('Console'));await t.answer('Console',{commands:[],outputs:[]});await t.answer('ConsoleHistory',{on:false,lines:[]});await page.fill('#consoleLine','open poste PC-LAB-0002');await page.press('#consoleLine','Enter');
  await t.answer('Console',{outputs:[{kind:'link',link:'poste PC-LAB-0002',text:'Ouvrir poste PC-LAB-0002'}],revision:1});await t.waiting('open');
  assert.deepEqual((await t.links()).at(-1),{op:'open',text:'open poste PC-LAB-0002'});await t.answer('open',{kind:'host',index:1,revision:1});assert.equal(await page.inputValue('#target'),'pc-lab-0002.wxdemo.local');await t.end();

  // Lien donné au lancement, avant le parc : il attend un relevé, s’ouvre une fois, puis s’oublie.
  t=await open({connect:false});({page}=t);
  await t.launch('poste pc-lab-0004.wxdemo.local');await t.waiting('open');assert.deepEqual(await t.links(),[{op:'open',text:'poste pc-lab-0004.wxdemo.local'}]);
  await t.answer('open',{kind:'wait'});assert.match(await t.status(),/après le chargement du parc/);await t.shot('Lien-attente');
  const load=async()=>{await page.evaluate(()=>{const data=natif.park();data.revision=++natif.revision;window.dispatchEvent(new CustomEvent('wxData',{detail:data}))})};
  await load();await t.waiting('open');assert.equal((await t.links()).length,2);
  await t.answer('open',{},{ok:false,error:'Aucun poste de ce relevé ne répond à pc-lab-0004.wxdemo.local.'});await load();
  assert.equal((await t.links()).length,2,'Un lien refusé ne revient pas au relevé suivant');
  await page.evaluate(()=>wxLiens.open('open poste x'));await t.answer('open',{kind:'wait'});await page.evaluate(()=>window.dispatchEvent(new CustomEvent('wxLogout')));await load();
  assert.equal((await t.links()).length,3,'Se déconnecter oublie le lien en attente');
  // De même quand il n’attendait que la fin d’une opération, et un second lien remplace le premier.
  await page.evaluate(()=>{send('Restart',{});wxLiens.start('open poste perdu');window.dispatchEvent(new CustomEvent('wxLogout'))});
  await page.waitForTimeout(150);await t.answer('Restart',{},{ok:false,error:'Arrêt fictif.'});await page.waitForFunction(()=>!locked());await page.waitForTimeout(150);
  assert.equal((await t.links()).length,3,'Un lien retenu par une opération ne revient pas après une déconnexion');
  await page.evaluate(()=>{send('Restart',{});wxLiens.start('open poste premier');wxLiens.start('open poste second')});
  await page.waitForTimeout(150);await t.answer('Restart',{},{ok:false,error:'Arrêt fictif.'});await t.waiting('open');await page.waitForTimeout(150);
  assert.deepEqual((await t.links()).slice(3),[{op:'open',text:'open poste second'}]);await t.end();

  // Fonction coupée : plus de bouton, plus de geste, et rien ne part, même au lancement.
  t=await open({style:{disabled:['links']}});({page}=t);await t.launch('poste pc-lab-0004.wxdemo.local');await page.waitForFunction(()=>!locked()&&/désactivée/.test(document.getElementById('status').textContent));
  await page.evaluate(()=>show('Postes'));assert(await page.isHidden('#machineLink'));
  assert.deepEqual(await page.evaluate(()=>['host','account','group'].flatMap(on=>wxGestes.of(on,on==='host'?wxSource.current().hosts[0]:{id:'x'}).filter(g=>g.id==='link'))),[]);
  await page.keyboard.press('Control+k');await page.fill('#quickInput','open poste x');assert(!(await page.locator('#quickRows button span').allTextContents()).includes('Ouvrir ce lien'));
  await page.keyboard.press('Escape');await page.evaluate(()=>show('Annuaire'));await t.answer('open',fiche);
  assert.equal(await page.locator('#Annuaire .ad-link').count(),1);assert(await page.isHidden('#Annuaire .ad-link'));
  assert.deepEqual(await t.links(),[]);await t.end();
  console.log('Liens OK · poste, recherche, fiche, lancement, attente du parc, console, cible absente ou en double, relevé changé et fonction coupée')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
