'use strict';
// Redémarrage annoncé : délai tenu par le poste, annulation visible partout, relecture avant de conclure. Tout est fictif.
const {chromium}=require('playwright'),assert=require('node:assert/strict'),{start}=require('./natif-lectures.js');
const HOST='pc-lab-0001.wxdemo.local',OTHER='pc-lab-0002.wxdemo.local';
const SESSIONS=[{key:{id:1,user:'LABO\\demo1',logon:'1'},id:1,user:'LABO\\demo1',place:'Écran du poste',state:'Active',disconnected:false,opened:60,idle:4,left:null},
 {key:{id:2,user:'LABO\\demo7',logon:'2'},id:2,user:'LABO\\demo7',place:'Bureau à distance',state:'Déconnectée',disconnected:true,opened:4400,idle:null,left:2900}];
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME,headless:true});
 try{
  const t=await start(browser,{viewport:{width:1366,height:768},clock:true}),{page}=t;
  const settle=(ms=120)=>page.clock.runFor(ms),bar=page.locator('#wxDepart'),line=n=>page.locator('#wxDepart>div').nth(n);
  const said=async n=>(await line(n).innerText()).replace(/\s+/g,' ').trim();
  const decide=async(action,approve=true)=>{const q=await t.asked(action);await t.decide(approve);await settle();return q};
  await page.evaluate(()=>show('Reboot'));await settle();
  assert.equal(await page.isDisabled('#planRestart'),true);assert.equal(await bar.isVisible(),false);
  await page.fill('#target',HOST);await settle();
  // L’annonce est proposée avant l’ordre immédiat, qui garde sa propre confirmation.
  assert.deepEqual(await page.locator('#Reboot h2').allInnerTexts(),['Prévenir puis redémarrer','Redémarrer tout de suite']);
  assert.deepEqual(await page.locator('#planCard option').evaluateAll(n=>n.map(o=>o.value)),['5','10','15','30','60']);
  assert.match(await t.text('#Reboot .note.warning'),/part aussitôt.*ne s’annule pas/);

  // Qui serait coupé, lu sur demande depuis cette vue.
  assert.match(await t.text('#planCard .inset'),/Sessions non lues/);
  await page.getByRole('button',{name:'Lire les sessions'}).last().click();await t.answer('Sessions',{detail:true,at:'',sessions:SESSIONS});await settle();
  assert.equal(await t.on(),'Reboot');
  assert.match(await t.text('#planCard .inset'),/2 sessions seraient fermées, selon la lecture de 08:00.*demo1 · Écran du poste · Active.*demo7 · Bureau à distance · Déconnectée depuis 2 jours/);
  await t.shot('depart-pret');
  // Une durée inconnue ne s’écrit pas « depuis – ».
  const again=async data=>{await page.getByRole('button',{name:'Relire les sessions'}).last().click();await t.answer('Sessions',{at:'',...data});await settle()},who=()=>t.text('#planCard .inset');
  await again({detail:true,sessions:[{...SESSIONS[1],left:null}]});assert.match(await who(),/^1 session serait fermée, .*Bureau à distance · Déconnectée$/);
  // Détail refusé par le poste : des personnes vues, jamais « aucune session ouverte ».
  await again({detail:false,warning:'Détail refusé.',sessions:[{user:'LABO\\demo1'},{user:'LABO\\demo2'}]});assert.match(await who(),/^2 personnes vues par Windows à 08:00\. Relire les sessions LABO\\demo1 LABO\\demo2 Détail refusé\.$/);
  await again({detail:false,warning:'Détail refusé.',sessions:[]});assert.match(await who(),/^Aucune personne vue par Windows à 08:00\. Relire les sessions Détail refusé\.$/);
  await again({detail:true,sessions:[]});assert.match(await who(),/^Aucune session ouverte à 08:00\./);
  await again({detail:true,sessions:SESSIONS});

  // Annuler la question n’annonce rien.
  await page.selectOption('#planCard select','10');await t.click('#planRestart');await settle();
  let q=await decide('PlanRestart',false);await t.answer('PlanRestart',{},{ok:false,error:'Opération annulée.',effect:'none'});await settle();
  assert.equal(await bar.isVisible(),false);
  await page.check('#planCard input[type=checkbox]');await t.click('#planRestart');await settle();
  q=await decide('PlanRestart');assert.deepEqual([q.target,q.delay,q.force,Object.keys(q).sort()],[HOST,10,true,['action','delay','force','rid','target']]);
  await t.answer('PlanRestart',{minutes:10,message:'Redémarrage prévu dans 10 minutes.'});await settle(1000);
  assert.match(await said(0),/^pc-lab-0001\.wxdemo\.local redémarre dans 9 min 5\d s Annuler…$/);
  // Le bandeau suit le technicien sur toutes les vues et garde le nom du poste, même si la cible change.
  await page.fill('#target',OTHER);
  for(const view of ['Postes','Accueil','Toolbox','Ping','Service']){await page.evaluate(v=>show(v),view);await settle();assert.equal(await bar.isVisible(),true,view)}
  await page.evaluate(()=>{const m=document.getElementById('main');show('Service');m.scrollTop=m.scrollHeight});await settle(1100);
  const place=await bar.boundingBox(),main=await page.locator('#main').boundingBox();
  assert.ok(place.y>=main.y-1&&place.y<main.y+60,'Bandeau hors de vue après défilement');
  assert.match(await said(0),/9 min 5\d s/);
  await page.evaluate(()=>show('Postes'));await settle();await t.shot('depart-bandeau');

  // Une réponse perdue reste annulable et se dit incertaine.
  await page.evaluate(()=>show('Reboot'));await t.click('#planRestart');await settle();await decide('PlanRestart');
  await t.answer('PlanRestart',{},{ok:false,error:'Le poste n’a pas confirmé la commande. (1726)',effect:'uncertain'});await settle();
  assert.equal(await page.locator('#wxDepart>div').count(),2);assert.match(await said(1),/^pc-lab-0002\.wxdemo\.local : envoi non confirmé/);
  // Deux lignes se touchent : le texte qui défile dessous ne se lit pas entre elles.
  const [above,below]=[await line(0).boundingBox(),await line(1).boundingBox()];assert.ok(below.y-above.y-above.height<=1,'Jour entre deux lignes du bandeau');
  // Un refus certain n’ajoute aucun compte à rebours.
  await page.fill('#target','pc-lab-0003.wxdemo.local');await t.click('#planRestart');await settle();await decide('PlanRestart');
  await t.answer('PlanRestart',{},{ok:false,error:'Un redémarrage est déjà prévu sur ce poste.',effect:'refused'});await settle();
  assert.equal(await page.locator('#wxDepart>div').count(),2);

  // Annuler vise le poste de sa ligne, pas celui de la cible.
  await line(1).getByRole('button').click();await settle();q=await decide('CancelRestart');
  assert.deepEqual([q.target,Object.keys(q).sort()],[OTHER,['action','rid','target']]);
  await t.answer('CancelRestart',{},{ok:false,error:'Accès refusé.',effect:'refused'});await settle();
  // Une annulation refusée laisse le compte à rebours affiché.
  assert.equal(await page.locator('#wxDepart>div').count(),2);
  await line(1).getByRole('button').click();await settle();await decide('CancelRestart');await t.answer('CancelRestart',{message:'Redémarrage annulé.'});await settle();
  assert.equal(await page.locator('#wxDepart>div').count(),1);
  // Un poste annoncé depuis une autre fenêtre s’annule par son nom.
  await t.click('#planCancel');await settle();q=await decide('CancelRestart');assert.equal(q.target,'pc-lab-0003.wxdemo.local');
  await t.answer('CancelRestart',{message:'Aucun redémarrage n’est en attente sur ce poste.'});await settle();

  // Délai passé : rien n’est conclu sans relire le poste.
  await page.clock.runFor(10*60000);await settle();
  assert.match(await said(0),/^pc-lab-0001\.wxdemo\.local : délai écoulé\. Relisez le poste avant de conclure\. Relire le poste Masquer$/);
  assert.match(await t.status(),/Délai écoulé sur pc-lab-0001/);
  await t.shot('depart-ecoule');
  const read=()=>line(0).getByRole('button',{name:'Relire le poste'}).click();
  await read();q=(await t.calls('LastStart')).at(-1);
  assert.equal(q.target,HOST);assert.ok(q.since>0&&Number.isInteger(q.since));
  // La vue ouverte reste utilisable pendant cette lecture, et changer de cible ne la perd pas.
  assert.equal(await page.evaluate(()=>document.getElementById('Reboot').inert),false);assert.match(await said(0),/^pc-lab-0001\.wxdemo\.local : lecture du dernier démarrage… /);
  await read();assert.equal((await t.calls('LastStart')).length,1,'une seule lecture à la fois');
  // Un autre poste s’annonce et s’annule pendant qu’on attend celui-ci.
  await page.fill('#target',OTHER);await t.click('#planRestart');await settle();await decide('PlanRestart');await t.answer('PlanRestart',{minutes:10,message:'Prévu.'});await settle();
  await line(1).getByRole('button').click();await settle();assert.equal((await decide('CancelRestart')).target,OTHER);await t.answer('CancelRestart',{message:'Redémarrage annulé.'});await settle();
  assert.equal(await page.locator('#wxDepart>div').count(),1);
  await t.answer('LastStart',{},{ok:false,error:'Poste injoignable.'});await settle();assert.match(await said(0),/poste pas encore relu\. Poste injoignable/);
  await read();await t.answer('LastStart',{boot:'12/10/2026 07:00',restarted:false,message:'Aucun redémarrage depuis l’annonce. Dernier démarrage le 12/10/2026 07:00.'});await settle();
  assert.match(await said(0),/Aucun redémarrage depuis l’annonce/);assert.equal(await t.kind(),'warn');
  await read();await t.answer('LastStart',{boot:'12/10/2026 08:11',restarted:true,message:'Redémarrage confirmé par Windows.'});await settle();
  assert.equal(await bar.isVisible(),false);assert.match(await t.status(),/Redémarrage confirmé/);
  // Le poste est annoncé de nouveau pendant une lecture lente : la réponse à l’ancienne annonce n’efface pas la nouvelle.
  const plan=async(host,minutes)=>{await page.fill('#target',host);await page.selectOption('#planCard select',String(minutes));await t.click('#planRestart');await settle();await decide('PlanRestart');await t.answer('PlanRestart',{minutes,message:'Prévu.'});await settle()};
  // Le compte à rebours avance d’une seconde à l’autre : une de plus, et il est écoulé à coup sûr.
  await plan(HOST,5);await page.clock.runFor(5*60000+1000);await read();await plan(HOST,30);
  await t.answer('LastStart',{boot:'12/10/2026 08:11',restarted:true,message:'Redémarrage confirmé par Windows.'});await settle();
  assert.match(await said(0),/redémarre dans (30 min 00|29 min 5\d) s Annuler…$/);assert.match(await t.status(),/annoncé de nouveau pendant la lecture\. Résultat écarté/);assert.equal(await t.kind(),'warn');
  // Le délai d’un poste se termine : la ligne d’un autre se redessine sans prendre le clavier.
  await plan(OTHER,5);await line(0).getByRole('button').focus();const at=()=>page.evaluate(()=>document.activeElement.getAttribute('aria-label')||document.activeElement.textContent.trim());
  await page.clock.runFor(5*60000+1000);await settle();assert.match(await said(1),/délai écoulé/);assert.equal(await at(),'Annuler le redémarrage de '+HOST+'…');
  await line(1).getByRole('button',{name:'Relire le poste'}).focus();await page.keyboard.press('Enter');await settle();assert.match(await at(),/^Relire le poste/);
  await t.answer('LastStart',{},{ok:false,error:'Poste injoignable.'});await settle();assert.match(await at(),/^Relire le poste/);
  await line(1).getByRole('button',{name:'Masquer'}).click();await line(0).getByRole('button').click();await settle();await decide('CancelRestart');await t.answer('CancelRestart',{message:'Annulé.'});await settle();assert.equal(await bar.isVisible(),false);

  // Deux délais échus au même instant : la phrase nomme les deux postes.
  await plan(HOST,5);await plan(OTHER,5);await page.clock.fastForward(5*60000+5000);await settle();
  assert.match(await t.status(),/Délai écoulé sur pc-lab-0001\.wxdemo\.local, pc-lab-0002\.wxdemo\.local\. Relisez ces postes avant de conclure\./);
  for(let i=0;i<2;i++)await line(0).getByRole('button',{name:'Masquer'}).click();
  assert.equal(await bar.isVisible(),false);

  // Un ordre immédiat pendant le délai met fin au compte à rebours affiché.
  await page.fill('#target',HOST);await t.click('#planRestart');await settle();await decide('PlanRestart');await t.answer('PlanRestart',{minutes:10,message:'Prévu.'});await settle();
  await t.click('#restart');await settle();await decide('Restart');await t.answer('Restart',{message:'Demande envoyée.'},{effect:'uncertain'});await settle();
  assert.match(await said(0),/redémarrage immédiat demandé pendant le délai/);
  await line(0).getByRole('button',{name:'Masquer'}).click();assert.equal(await bar.isVisible(),false);

  // Fonction coupée : la carte et le geste disparaissent, un compte à rebours lancé reste annulable.
  await t.click('#planRestart');await settle();await decide('PlanRestart');await t.answer('PlanRestart',{minutes:10,message:'Prévu.'});await settle();
  await page.evaluate(()=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['planRestart']}})));await settle();
  assert.equal(await page.isVisible('#planCard'),false);
  assert.equal(await page.evaluate(()=>wxGestes.of('host',wxSource.current().hosts[0]).some(g=>g.id==='planRestart')),false);
  await line(0).getByRole('button').click();await settle();await decide('CancelRestart');await t.answer('CancelRestart',{message:'Annulé.'});await settle();
  assert.equal(await bar.isVisible(),false);
  await page.evaluate(()=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:[]}})));await settle();
  // Depuis la liste des postes : la vue s’ouvre, rien ne part.
  const sent=(await t.calls('PlanRestart')).length;
  await page.evaluate(()=>{show('Postes');wxGestes.of('host',wxSource.current().hosts[0]).find(g=>g.id==='planRestart').run(wxSource.current().hosts[0])});await settle();
  assert.equal(await t.on(),'Reboot');assert.equal((await t.calls('PlanRestart')).length,sent);
  await t.end();

  for(const [size,theme,name] of [[{width:900,height:600},'light','petit'],[{width:1366,height:768},'dark','sombre']]){
   const u=await start(browser,{viewport:size,theme,clock:true}),p=u.page;
   await p.evaluate(()=>show('Reboot'));await p.fill('#target',HOST);await p.clock.runFor(120);
   await p.click('#planRestart');await p.clock.runFor(120);await u.answer('PlanRestart',{minutes:15,message:'Prévu.'});await p.clock.runFor(120);
   await u.shot('depart-'+name);
   // Au clavier, rien de ce qui reçoit le focus ne reste caché sous le bandeau.
   await p.evaluate(()=>{const h=wxSource.current().hosts[0];wxGestes.of('host',h).find(g=>g.id==='services').run(h)});
   await u.answer('Services',{services:['Spooler','wuauserv','BITS','UsoSvc','W32Time'].map(n=>({name:n,title:n,state:'Running',stateLabel:'En cours',modeLabel:'Automatique',steps:['restart','stop'],why:''}))});await p.clock.runFor(120);
   await p.evaluate(()=>{const m=document.getElementById('main');m.scrollTop=m.scrollHeight;[...document.querySelectorAll('#pn-services button')].at(-1).focus()});
   for(let i=0;i<24;i++){
    const [who,top,edge]=await p.evaluate(()=>{const a=document.activeElement,b=document.getElementById('wxDepart');return [b.contains(a)||!document.getElementById('main').contains(a)?'':a.textContent.trim(),a.getBoundingClientRect().top,b.getBoundingClientRect().bottom]});
    if(who)assert.ok(top>=edge,name+' · '+who+' caché sous le bandeau');
    await p.keyboard.press('Shift+Tab');await p.clock.runFor(60)
   }
   assert.equal(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth&&document.getElementById('main').scrollWidth<=document.getElementById('main').clientWidth),true);
   await u.end()
  }
  console.log('OK : redémarrage annoncé, annulation visible partout, relecture avant conclusion')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
