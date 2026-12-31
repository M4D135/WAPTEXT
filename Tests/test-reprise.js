'use strict';
// Dernière vue : retenue pendant le travail, proposée au lancement suivant, ouverte sur un clic.
// Rust la chiffre et en contrôle le format. Une cible, des cases ou une saisie n’y entrent pas.
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const go=require('./navigation.js'),{start}=require('./natif-lectures.js');

const SERVEUR='https://wapt.exemple.invalid',STAMP='11/10/2026 17:42:00';
// Groupes du menu dépliés d’office.
const MENU=['Parc','Déploiement'];
const POSTES={page:'Postes',groups:['Parc','Déploiement','Annuaire'],top:0,list:{query:'pc-lab',fields:{site:'Centre',status:'OK'},
 columns:[{key:'os',join:'and',rules:[{op:'pattern',value:'*11*'},{op:'filled',value:''}]},{key:'ou',join:'or',rules:[{op:'is',value:'OU=Est,DC=wxdemo,DC=local'}]}],
 sort:{key:'user',order:-1},row:57}};
const reprise=(view,plus={})=>({resume:{view,stamp:STAMP,server:SERVEUR,...plus}});
const HORS={connect:false,profile:true};

const present=t=>t.page.locator('#wxReprise').isVisible();
const texte=t=>t.text('#wxReprise .fill');
const presser=(t,nom)=>t.page.locator('#wxReprise').getByRole('button',{name:nom,exact:true}).click();
const vues=async t=>(await t.calls('LastView')).filter(q=>q.view).map(q=>q.view);
// Quitter la page du pointeur retient la vue sans attendre.
const retenue=async t=>{await t.page.evaluate(()=>document.documentElement.dispatchEvent(new MouseEvent('mouseleave')));return (await vues(t)).at(-1)};
const deplies=t=>t.page.locator('#nav .wx-disclosure[aria-expanded=true]').evaluateAll(l=>l.map(b=>b.getAttribute('aria-label')));
async function connecter(t){
 await t.page.fill('#apiUser','technicien');await t.page.fill('#apiPass','motfictif');await t.click('#apiSubmit');
 await t.page.waitForFunction(()=>wxSource.current()&&!locked())
}
const postes=t=>t.page.evaluate(()=>{
 const tete=[...document.querySelectorAll('#machineTable thead th[aria-sort]')].map(th=>th.innerText.trim()+' '+th.getAttribute('aria-sort'));
 const area=document.querySelector('.pc-holder'),haut=document.querySelector('#machineTable thead').offsetHeight;
 const lignes=[...document.querySelectorAll('#machineTable tbody tr')],k=lignes.findIndex(r=>r.offsetTop+r.offsetHeight>area.scrollTop+haut);
 return {query:$('machineQuery').value,site:$('machineSite').value,status:$('machineStatus').value,tete,page:$('machinePage').value,ligne:lignes[k]?.querySelector('button').textContent,
  colonnes:[...document.querySelectorAll('#machineColumnTags>div')].map(n=>n.innerText.trim()),nombre:$('machineCount').innerText,cases:wxPostes.checked(),cible:$('target').value}
});

const suites={
 // Fermer puis relancer. Tout ce qui se dit dans la carte revient, et rien d’autre.
 async relance(browser){
  let t=await start(browser,{count:900,resume:{}}),{page}=t;
  await page.locator('#nav .wx-disclosure[aria-label=Annuaire]').click();
  await go(page,'Postes');
  await page.fill('#machineQuery','pc-lab');await page.selectOption('#machineSite','Centre');
  await t.click('#machineFilters');await page.selectOption('#machineStatus','OK');
  await page.locator('#machineTable .pc-funnel[data-column=os]').click();
  await page.fill('#machineValue1','*11*');await page.selectOption('#machineRule2','filled');await t.click('#machineColumnApply');
  await page.locator('#machineTable .pc-funnel[data-column=ou]').click();
  await t.click('#machineColumnValues');await page.locator('#machineColumnList input').first().check();await t.click('#machineColumnApply');
  const trier=page.getByRole('button',{name:'Trier par Utilisateur'});await trier.click();await trier.click();
  await t.click('#machineNext');
  await page.evaluate(()=>{const area=document.querySelector('.pc-holder'),r=document.querySelectorAll('#machineTable tbody tr')[7];area.scrollTop=r.offsetTop-document.querySelector('#machineTable thead').offsetHeight});
  // Une case cochée désigne aussi le poste cible. Ni l’une ni l’autre ne sont retenues.
  await page.locator('#machineTable tbody input').nth(9).check();
  const avant=await postes(t);assert.equal(avant.cases,1);assert.match(avant.cible,/^pc-lab-/);
  await page.waitForFunction(()=>natif.calls.some(q=>q.action==='LastView'&&q.view.list?.row===57),null,{timeout:9000});
  assert.deepEqual(await retenue(t),POSTES);
  const parties=JSON.stringify(await t.calls('LastView'));
  assert.doesNotMatch(parties,/PC-LAB-\d|target|selected|uuid|password/i);
  await t.end();

  t=await start(browser,{count:900,...HORS,...reprise(POSTES)});({page}=t);
  assert.equal(await texte(t),'Reprendre : Postes Vue du '+await page.evaluate(s=>wxFormat.date(s),STAMP)+' « pc-lab » · Site métier : Centre · État WAPT : OK · Système : Expression personnalisée *11* ET N’est pas vide · Unité d’organisation : OU=Est,DC=wxdemo,DC=local · tri par Utilisateur, décroissant · à partir de la ligne 58 · menu Annuaire déplié');
  // Avant l’accord, rien n’est ouvert, ni lu, ni déplié.
  assert.equal(await t.on(),'Parc');assert.deepEqual(await deplies(t),MENU);
  assert.deepEqual((await page.evaluate(()=>natif.calls)).map(q=>q.op||q.action),['Init','probe']);
  await t.shot('reprise-carte');
  await presser(t,'Reprendre');
  assert.equal(await t.on(),'Postes');assert.deepEqual(await deplies(t),[...MENU,'Annuaire']);assert.equal(await present(t),false);
  assert.equal(await page.evaluate(()=>$('apiDialog').open),true);assert.equal((await t.calls('connect')).length,0);
  await connecter(t);
  const apres=await postes(t);
  assert.deepEqual(apres,{...avant,cases:0,cible:''});
  await t.shot('reprise-postes');
  // La vue reprise redevient la dernière, à l’identique.
  await t.click('#machineCount');assert.deepEqual(await retenue(t),POSTES);
  await t.end()
 },

 // Refuser ne touche à rien et efface la vue. Ouvrir un autre écran répond aussi.
 async refus(browser){
  let t=await start(browser,{...HORS,...reprise(POSTES)}),{page}=t;
  await presser(t,'Non merci');
  assert.equal(await present(t),false);assert.equal(await t.on(),'Parc');assert.deepEqual(await deplies(t),MENU);
  assert.deepEqual((await t.calls('LastView')).map(({forget,view})=>({forget,view})),[{forget:true,view:undefined}]);
  assert.equal(await page.evaluate(()=>document.activeElement.id),'title');
  await t.click('#apiOpen');await connecter(t);await go(page,'Postes');
  assert.deepEqual(await postes(t).then(p=>[p.query,p.site,p.colonnes]),['','',[]]);
  await t.end();

  // Un relevé chargé après l’accord d’un autre écran ne rapporte pas les filtres.
  t=await start(browser,{...HORS,...reprise(POSTES)});({page}=t);
  await go(page,'Requetes');assert.equal(await present(t),false);await go(page,'Parc');assert.equal(await present(t),false);
  await t.click('#apiOpen');await connecter(t);await go(page,'Postes');assert.equal((await postes(t)).query,'');
  await t.end();

  // Illisible : le dire, puis effacer. Un échec de l’effacement se dit aussi.
  t=await start(browser,{...HORS,resume:{error:'Données locales illisibles sur ce PC.'}});({page}=t);
  assert.equal(await texte(t),'La dernière vue gardée sur ce PC ne s’ouvre pas. Données locales illisibles sur ce PC.');
  assert.deepEqual(await page.locator('#wxReprise button:visible').allTextContents(),['Effacer']);
  await t.shot('reprise-illisible');
  await page.evaluate(()=>{const {webview}=window.chrome,dire=webview.postMessage;webview.postMessage=q=>{if(q.forget){natif.calls.push(q);setTimeout(()=>natif.emit({action:'LastView',ok:false,error:'Effacement impossible.'}))}else dire(q)}});
  await presser(t,'Effacer');
  await page.waitForFunction(()=>$('status').textContent.includes('pas effacée'));
  assert.equal(await t.status(),'La dernière vue n’est pas effacée. Effacement impossible.');
  await t.end()
 },

 // Ce qui ne mérite pas de question, et ce qu’une fonction coupée en retire.
 async silence(browser){
  const vide={page:'Parc',groups:[...MENU,'Annuaire'],top:0};
  for(const [nom,options] of Object.entries({
   'rien de gardé':{},'écran du lancement':reprise(vide),'écran inconnu':reprise({...POSTES,page:'Ailleurs'}),
   'écran coupé':{...reprise(POSTES),style:{disabled:['Postes']}},'fonction coupée':{...reprise(POSTES),style:{disabled:['resume']}}})){
   const t=await start(browser,{...HORS,...options});assert.equal(await present(t),false,nom);await t.end()
  }
  // Une fenêtre lancée pour un poste a déjà son travail.
  let t=await start(browser,{...HORS,...reprise(POSTES),page:'Accueil',target:'PC-LAB-0001'});
  assert.equal(await present(t),false);await t.end();
  const coupe=['Annuaire','Interventions','Renommer','Ou','Laps'];
  t=await start(browser,{...HORS,...reprise(POSTES),style:{disabled:coupe}});
  assert.doesNotMatch(await texte(t),/menu/);
  // Couper la fonction ou l’écran pendant la question la retire.
  await t.page.evaluate(d=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:d}})),[...coupe,'Postes']);
  assert.equal(await present(t),false);await t.end();
  t=await start(browser,{resume:{},style:{disabled:['resume']}});
  await go(t.page,'Postes');await t.page.fill('#machineQuery','erreur');
  await t.page.waitForTimeout(2800);assert.equal(await retenue(t),undefined);
  // Réactivée, elle retient sans attendre un autre lancement.
  await t.page.evaluate(()=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:[]}})));
  assert.equal((await retenue(t)).list.query,'erreur');await t.end()
 },

 // Les filtres du parc valent pour le Tableau de bord et la Supervision, sur le même serveur.
 async tableau(browser){
  const vue={page:'Supervision',groups:MENU,top:0,list:{query:'portable',fields:{site:'Est',status:'TO-UPGRADE',scope:'stale',days:'45'}}};
  let t=await start(browser,{resume:{}}),{page}=t;
  await page.evaluate(()=>wxDashboard.run({query:'portable',site:'Est',status:'TO-UPGRADE',scope:'stale',days:45}));
  await go(page,'Supervision');assert.deepEqual(await retenue(t),vue);await t.end();
  const criteres=t=>t.page.evaluate(()=>wxDashboard.scope().criteria);
  t=await start(browser,{...HORS,...reprise(vue)});({page}=t);
  assert.match(await texte(t),/ « portable » · Site métier : Est · État WAPT : À mettre à jour · sans contact depuis 45 jours$/);
  await presser(t,'Reprendre');assert.equal(await t.on(),'Supervision');
  // Un mot de passe refusé ne fait pas oublier la vue acceptée.
  await page.evaluate(()=>{natif.manual=true});await page.fill('#apiUser','technicien');await page.fill('#apiPass','faux');await t.click('#apiSubmit');
  await t.answer('connect',undefined,{op:'connect',ok:false,closed:true,cause:'password',error:'Compte ou mot de passe refusé.'});
  await page.waitForFunction(()=>!locked());await page.evaluate(()=>{natif.manual=false});await connecter(t);
  assert.deepEqual(await criteres(t),{query:'portable',site:'Est',version:'',status:'TO-UPGRADE',scope:'stale',days:45});
  await t.end();
  // Le parc d’un autre serveur s’affiche sans ces filtres.
  t=await start(browser,{...HORS,...reprise(vue,{server:'https://autre.exemple.invalid'})});({page}=t);
  await presser(t,'Reprendre');await connecter(t);assert.equal((await criteres(t)).query,'');await t.end();
  // Déjà connecté : la vue s’ouvre tout de suite, sans relire le parc.
  t=await start(browser,reprise({...vue,page:'Parc'}));({page}=t);
  await presser(t,'Reprendre');assert.equal((await criteres(t)).query,'portable');assert.equal((await t.calls('hosts')).length,0);await t.end()
 },

 // Ce qui dépend d’un poste ou d’un groupe ne remplace pas la dernière vue de travail.
 async prive(browser){
  const t=await start(browser,{count:60,...reprise({page:'Terrain',groups:MENU,top:0})}),{page}=t;
  // Tant que la question attend, un simple défilement n’y répond pas.
  await page.evaluate(()=>{$('main').scrollTop=60});assert.equal(await retenue(t),undefined);assert.equal(await present(t),true);
  await go(page,'Postes');await page.fill('#machineQuery','0012');
  // Aller aussitôt vers la fiche garde la recherche qui vient d’être tapée.
  await page.locator('#machineTable tbody tr').first().click();await page.waitForFunction(()=>document.body.dataset.page==='Accueil');
  const recherche={page:'Postes',groups:MENU,top:0,list:{query:'0012',fields:{},columns:[],sort:{key:'name',order:1},row:0}};
  assert.deepEqual(await retenue(t),recherche);
  const n=(await vues(t)).length;
  await page.evaluate(()=>{const {hosts}=wxSource.current();wxPostes.focus(hosts.slice(0,3),'Groupe d’essai')});
  await page.waitForTimeout(2800);await retenue(t);assert.equal((await vues(t)).length,n);
  // Se déconnecter vide l’écran, pas la vue retenue.
  await page.evaluate(()=>{wxPostes.open('0012')});await retenue(t);
  await page.evaluate(()=>{$('apiOpen').click()});await t.click('#apiLogout');await page.waitForFunction(()=>!wxSource.current()&&!locked());
  await retenue(t);assert.deepEqual((await vues(t)).at(-1),recherche);
  await t.end()
 },

 // La hauteur revient quand le contenu arrive, sauf si le technicien a déjà bougé.
 async hauteur(browser){
  for(const bouge of [false,true]){
   const t=await start(browser,{...HORS,...reprise({page:'Reglages',groups:MENU,top:300}),viewport:{width:1100,height:620}}),{page}=t;
   assert.match(await texte(t),/^Reprendre : Réglages et transferts Vue du .* à la même hauteur de page$/);
   await presser(t,'Reprendre');assert.equal(await t.on(),'Reglages');
   if(bouge)await page.keyboard.press('Shift');
   const avant=await page.evaluate(()=>$('main').scrollTop);assert.ok(avant<300);
   await t.answer('Studio',{module:'Reglages',revision:0,html:'<p>Réglage fictif</p>'.repeat(120)});
   await page.waitForTimeout(150);assert.equal(await page.evaluate(()=>$('main').scrollTop),bouge?avant:300);
   await t.end()
  }
 },

 // Rien ne déborde, clair et sombre, sur un petit écran.
 async petit(browser){
  const longue={...POSTES,list:{...POSTES.list,query:Array.from({length:400},(_,i)=>'PC-LAB-'+i).join('|')}};
  for(const theme of ['light','dark'])for(const [nom,viewport] of [['petit',{width:900,height:600}],['large',{width:1366,height:768}]]){
   const t=await start(browser,{theme,viewport,...HORS,...reprise(nom==='petit'?longue:POSTES)}),{page}=t;
   assert.equal(await page.locator('#wxReprise').evaluate(n=>{const r=n.getBoundingClientRect();return r.left>=0&&r.right<=innerWidth&&n.scrollWidth<=n.clientWidth+1&&r.height<230}),true);
   await t.shot('reprise-'+nom+'-'+theme);await t.end()
  }
 }
};
(async()=>{
 const wanted=process.argv.slice(2),browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  for(const [name,run] of Object.entries(suites)){
   if(wanted.length&&!wanted.includes(name))continue;
   try{await run(browser)}catch(e){e.message=name+' · '+e.message;throw e}
   console.log('ok '+name)
  }
 }finally{await browser.close()}
 console.log('Dernière vue : retenue sans cible ni sélection, proposée puis ouverte sur un clic.')
})().catch(e=>{console.error(e);process.exitCode=1});
