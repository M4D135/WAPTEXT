'use strict';
// Page Serveur : ce que le compte peut faire, puis les contrôles lus à la demande. Moteur simulé, données fictives.
const assert=require('node:assert/strict'),{chromium}=require('playwright'),{start}=require('./natif-lectures.js');
const NAMES=['clock','licences','cabs','sync','settings','logons','admins'];
const now=Date.now(),iso=(h=0)=>new Date(now-h*3600000).toISOString().slice(0,19)+'Z';
const can=(...states)=>({at:iso(2),rows:['view','act','upgrade','accounts','images'].map((key,i)=>({key,title:['Consulter le parc','Agir sur un poste ou installer un paquet','Lancer les mises à jour en attente','Gérer les droits des comptes','Préparer un déploiement d’image'][i],state:states[i],needs:[]}))});
const FULL={
 clock:{server:'2026-12-30T17:24:12Z',console:'2026-12-30T17:24:00Z',offset:12000,margin:40,level:'ok'},
 licences:{rows:[{product:'WAPT Enterprise',count:100,from:iso(9000).slice(0,10),until:iso(-4800).slice(0,10),left:200,level:'ok',active:true},{product:null,count:null,from:null,until:null,left:null,level:'unknown',active:false}]},
 cabs:{catalog:{state:'ok',at:iso(48),size:734003200,partial:null,partialSize:null},missing:{state:'ok',count:2}},
 sync:{version:14,file:true,running:false,progress:null},
 settings:{rows:[{label:'Connexion Windows',value:'Activé'},{label:'Rapports',value:null}]},
 logons:{total:3,undated:1,limited:true,rows:[{user:'lecteur',count:2,last:iso(1)},{user:'',count:1,last:iso(3)}]},
 admins:{lasting:1,dated:1,expired:0,unknown:0,generic:1,roles:0,rows:[{name:'pilote',until:null,level:'lasting'},{name:'renfort',until:iso(-720).slice(0,10),level:'dated'}]}
};
const settle=t=>t.page.evaluate(()=>new Promise(done=>setTimeout(done,40)));
const card=n=>'#sv-cards [data-card='+n+']';
const park=(t,more)=>t.page.evaluate(more=>dispatchEvent(new CustomEvent('wxData',{detail:{...wxSource.current(),...more}})),more);
const asks=async t=>(await t.calls('serverCard')).map(q=>q.arg);
const reply=async(t,name,data={},extra)=>{await t.answer('serverCard',data&&{card:name,state:'ok',...data},extra);await settle(t)};
const read=async(t,name)=>{await t.page.locator(card(name)+' > .between button').click();await t.waiting('serverCard')};

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME});
 try{
  // --- 1. Les cinq lignes, leur date et leurs limites. Rien ne se lit de soi-même.
  let t=await start(browser,{page:'Parc',viewport:{width:1366,height:768}});const {page}=t;
  await page.evaluate(()=>show('Serveur'));await park(t,{sessionCan:can('yes','scope','no','yes','unknown'),writable:false});await settle(t);
  const lines=await page.locator('#sv-can li').allInnerTexts();
  assert.equal(lines.length,5);for(const l of lines)assert.match(l,/Déclaré à la connexion, .*il y a 2 h/);
  assert.match(lines[0],/Autorisé/);assert.match(lines[1],/Sur une partie du parc/);assert.match(lines[2],/Ce droit manque à votre compte[^]*Non accordé/);
  assert.match(lines[3],/Cette version de WAPT se consulte seulement/);assert.match(lines[4],/Inconnu/);
  assert.equal(await page.locator('#sv-can li button:not(.rights-link)').count(),3);assert.equal(await page.locator('#sv-can [data-can=upgrade] .rights-link').count(),1);
  assert.equal(await page.evaluate(()=>document.querySelector('#serverDesk>.card').id),'sv-can');
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxReadOnly',{detail:true})));
  assert.doesNotMatch(await t.text('#sv-can [data-can=view]'),/lecture seule/i);assert.match(await t.text('#sv-can [data-can=act]'),/La lecture seule est activée/);
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxReadOnly',{detail:false})));
  assert.deepEqual(await asks(t),[]);
  // --- 2. « Tout lire » : une lecture à la fois, dans l’ordre, au clavier.
  await page.focus('#sv-all');await page.keyboard.press('Enter');
  for(const n of NAMES){await t.waiting('serverCard');assert.equal((await asks(t)).at(-1),n);assert.equal(await page.isDisabled('#sv-all'),true);await reply(t,n,FULL[n])}
  assert.deepEqual(await asks(t),NAMES);assert.equal(await page.isDisabled('#sv-all'),false);
  const said=async n=>(await page.locator(card(n)).innerText()).replace(/\s+/g,' ');
  assert.match(await said('clock'),/Lu à .*Le serveur avance de 12 s.*30\/12\/2026 17:24:12 UTC.*± 1 s/);
  // Comparer la date complète du jeu simulé, y compris les jours 20 à 31.
  const expiration=FULL.licences.rows[0].until.split('-').reverse().join('/');
  const licences=await said('licences');
  assert(licences.includes('WAPT Enterprise ✓ Valide '+expiration+' · dans 200 j 100 – ? Échéance inconnue – –'),licences);
  assert.match(licences,/1 licence sans activation indiquée/);
  const tableau=page.locator(card('licences')+' .tw-holder').first();
  assert(await tableau.evaluate(n=>n.scrollWidth<=n.clientWidth+1),'Les colonnes des licences doivent tenir à 1 366 px');
  assert.match(await said('cabs'),/Fichiers CAB manquants 2 .*700 Mio/);
  assert.match(await said('sync'),/Version sur le serveur 14 Synchronisation en cours Non/);
  assert.match(await said('settings'),/Connexion Windows Activé Rapports –/);
  assert.match(await said('logons'),/lecteur 2 .*Sans nom 1 .*200 refus les plus récents.*1 refus sans date/);
  assert.match(await said('admins'),/Sans date d’expiration 1.*Un seul administrateur sans expiration.*pilote.*renfort.*1 règle générique/);
  await t.shot('serveur-1366');
  // --- 3. Refus : la carte disparaît et peut revenir. Absence et panne ne se confondent pas avec lui.
  await read(t,'licences');await reply(t,'licences',{state:'denied'});
  assert.equal(await page.isVisible(card('licences')),false);assert.match(await t.text('#sv-cards .note'),/WAPT a refusé : Licences déclarées\./);
  await page.getByRole('button',{name:'Réessayer'}).click();await reply(t,'licences',{rows:[]});
  assert.match(await said('licences'),/ne déclare aucune licence/);assert.equal(await page.isVisible('#sv-cards>.note'),false);
  await read(t,'sync');await reply(t,'sync',{state:'absent'});assert.match(await said('sync'),/ne propose pas ce contrôle/);assert.doesNotMatch(await said('sync'),/Version sur le serveur 14\b/);
  await read(t,'cabs');await t.answer('serverCard',{error:'La requête WAPT a échoué (HTTP 500).',closed:false});await settle(t);
  assert.match(await said('cabs'),/700 Mio.*HTTP 500.*Aucun nouvel essai automatique/);
  // Valeurs absentes, jamais zéro.
  await read(t,'cabs');await reply(t,'cabs',{catalog:{state:'ok',absent:true,at:null,size:null,partial:iso(1),partialSize:null},missing:{state:'denied'}});
  assert.match(await said('cabs'),/manquants Lecture refusée Catalogue du Absent du serveur Taille – .*en cours ou s’est interrompu/);assert.doesNotMatch(await said('cabs'),/HTTP 500/);
  await read(t,'clock');await reply(t,'clock',{server:null,console:'2026-12-30T17:24:00Z',offset:null,margin:null,level:null});assert.match(await said('clock'),/Écart –/);
  await read(t,'clock');await reply(t,'clock',{...FULL.clock,offset:-400000,level:'bad'});assert.match(await said('clock'),/retarde de 6 min 40 s.*Au-delà de 5 minutes/);
  await read(t,'logons');await reply(t,'logons',{total:0,undated:0,limited:false,rows:[]});assert.match(await said('logons'),/Aucun refus dans les dernières 24 heures/);
  // --- 4. Une réponse arrivée après la fermeture de la session ne s’affiche pas.
  await read(t,'admins');await page.evaluate(()=>dispatchEvent(new CustomEvent('wxClear')));await reply(t,'admins',FULL.admins);
  assert.doesNotMatch(await said('admins'),/pilote/);assert.match(await t.text('#sv-can'),/Connectez-vous à WAPT/);
  assert.equal(await page.isDisabled('#sv-all'),false);
  // --- 5. Coupées dans les réglages, les deux cartes disparaissent et rien ne part.
  const before=(await asks(t)).length;
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['serverCan','serverCards']}})));
  assert.deepEqual([await page.isVisible('#sv-can'),await page.isVisible('#sv-cards')],[false,false]);
  await page.evaluate(()=>send('Api',{op:'serverCard',arg:'licences'}));assert.equal((await asks(t)).length,before);
  await t.end();
  // --- 6. Petite fenêtre sombre : rien ne déborde.
  t=await start(browser,{page:'Parc',viewport:{width:900,height:600},theme:'dark'});
  await t.page.evaluate(()=>show('Serveur'));await park(t,{sessionCan:can('yes','scope','no','yes','unknown')});
  await t.page.click('#sv-all');for(const n of NAMES)await reply(t,n,FULL[n]);
  await t.page.evaluate(()=>document.querySelector('#sv-can').scrollIntoView());await t.shot('serveur-900-droits');await t.page.locator('#sv-cards').scrollIntoViewIfNeeded();
  assert.deepEqual(await t.page.evaluate(()=>[...document.querySelectorAll('#serverDesk>.card,#sv-cards .srv-card')].filter(n=>n.scrollWidth>n.clientWidth+1).map(n=>n.id||n.dataset.card)),[]);
  await t.page.evaluate(()=>document.querySelector('#sv-cards').scrollIntoView());await t.shot('serveur-900');
  await t.end();
  console.log('Page Serveur OK · droits, contrôles à la demande, refus, absences et session')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
