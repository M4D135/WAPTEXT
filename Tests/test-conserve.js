'use strict';
// Relevé gardé sur ce PC : la question, l’ouverture sans serveur et l’effacement.
// Rust chiffre, vérifie le compte et refuse les envois. La page montre et demande.
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const go=require('./navigation.js'),{start}=require('./natif-lectures.js');

const STAMP='11/10/2026 18:24:00',SERVEUR='https://wapt.exemple.invalid';
const PERIME='Relevé périmé. Relisez le parc avant d’agir.';
const parc={usage:'parc',label:'Dernier relevé du parc',bytes:3565158,files:1,written:STAMP,hosts:2844};
const veille={usage:'veille',label:'Relevé d’un jour précédent',bytes:3460300,files:2,written:'10/10/2026 17:02:11',problem:'Illisible'};
const vue={usage:'reprise',label:'Dernière vue ouverte',bytes:412,files:1,written:'11/10/2026 18:30:05'};
const etat=(days,entries=[],plus={})=>({choices:[0,1,7,30],entries,days,...plus});

const vide=t=>t.page.locator('.wx-vide[data-absent]:visible');
// L’aide de la connexion et chaque écran sans relevé portent l’offre.
const lieux=async t=>{const n=await t.page.locator('.wx-vide[data-absent]').count();assert.ok(n>1);return 1+n};
const visible=(t,q)=>t.page.locator(q).isVisible();
const pret=t=>t.page.waitForFunction(()=>!locked());
// Un serveur qui ne répond pas, avec ou sans relevé gardé pour ce compte.
async function connecter(t,plus={}){
 await t.page.evaluate(()=>{natif.manual=true});
 if(!await t.page.evaluate(()=>$('apiDialog').open))await t.click('#apiOpen');
 await t.page.fill('#apiUser','technicien');await t.page.fill('#apiPass','motfictif');await t.click('#apiSubmit');
 await t.answer('connect',undefined,{op:'connect',ok:false,closed:false,data:undefined,cause:'network',error:'Le serveur WAPT ne répond pas.',...plus});
 await pret(t)
}
// Le serveur répond de nouveau.
async function reprendre(t){
 await t.page.evaluate(()=>{natif.manual=false;if(!$('apiDialog').open)$('apiOpen').click()});
 await t.page.fill('#apiUser','technicien');await t.page.fill('#apiPass','motfictif');await t.click('#apiSubmit');
 await t.page.waitForFunction(()=>wxSource.current()&&!wxCoupure.stale()&&!locked())
}
const GARDE={kept:{stamp:STAMP,count:2844,server:SERVEUR,user:'technicien'}};
async function ouvrir(t,bouton){
 await bouton.click();await t.waiting('kept');
 const q=(await t.calls('kept')).at(-1);assert.deepEqual([q.server,q.user],[SERVEUR,'technicien']);
 await t.page.evaluate(stamp=>{const q=natif.take('kept');natif.reply(q,{...natif.park(),stamp,stale:{stamp,reason:'',open:false,cause:'kept'}})},STAMP);
 await pret(t);
 // Le bouton a disparu avec l’offre. Le clavier repart du titre de l’écran.
 assert.equal(await t.page.evaluate(()=>document.activeElement.id),'title')
}

async function fermer(t){
 await t.page.locator('#wxCoupure').getByRole('button',{name:'Fermer le relevé'}).click();
 await t.page.waitForFunction(()=>!wxSource.current()&&!locked())
}

// La page Réglages charge son contenu. Le volet lit ensuite ce que ce PC garde.
async function volet(t,donnees){
 await go(t.page,'Reglages');await t.answer('Studio',{});await pret(t);
 assert.equal((await t.calls('LocalState')).length,0);
 await t.page.locator('#wxKept summary').click();await t.answer('LocalState',donnees);await pret(t)
}

const suites={
 // La question se pose sur les écrans du parc, une seule fois, et chaque réponse part vers Rust.
 async question(browser){
  for(const [nom,days,reponse,dit] of [
   ['Garder 7 jours',7,etat(7,[parc],{kept:true}),'Relevé gardé 7 jours sur ce PC.'],
   ['Garder 7 jours',7,etat(7,[],{warning:'Écriture locale impossible.'}),'Durée enregistrée, mais le relevé affiché n’est pas gardé. Écriture locale impossible.'],
   ['Garder 7 jours',7,etat(7),'Le prochain relevé complet sera gardé 7 jours.'],
   ['Non merci',0,etat(0),'Aucun relevé ne sera gardé sur ce PC. Ce choix se change dans Réglages.']]){
   const t=await start(browser),{page}=t,demander=()=>page.evaluate(()=>natif.emit({action:'Kept',ok:true,data:{ask:true}}));
   assert.equal(await visible(t,'#wxGarder'),false);
   await demander();await demander();
   assert.equal(await page.locator('#wxGarder').count(),1);
   for(const [vue,oui] of [['Parc',true],['Requetes',false],['Postes',true]]){await go(page,vue);assert.equal(await visible(t,'#wxGarder'),oui,vue)}
   if(days&&reponse.kept)await t.shot('conserve-question');
   assert.equal((await t.calls('LocalKeep')).length,0);
   await page.locator('#wxGarder').getByRole('button',{name:nom}).click();
   await t.answer('LocalKeep',reponse);await pret(t);
   assert.deepEqual((await t.calls('LocalKeep')).map(q=>q.days),[days]);
   assert.equal(await visible(t,'#wxGarder'),false);assert.equal(await t.status(),dit);
   assert.equal(await page.evaluate(()=>document.activeElement.id),'title');
   await t.end()
  }
  // Un refus laisse la question en place. Une coupure la retire. Un échec d’écriture se dit.
  const t=await start(browser),{page}=t;
  await page.evaluate(()=>natif.emit({action:'Kept',ok:true,data:{ask:true}}));
  await page.locator('#wxGarder').getByRole('button',{name:'Garder 7 jours'}).click();
  await t.answer('LocalKeep',undefined,{ok:false,data:undefined,error:'Le réglage n’a pas été enregistré.'});await pret(t);
  assert.equal(await visible(t,'#wxGarder'),true);assert.match(await t.status(),/Le réglage n’a pas été enregistré\.$/);
  await page.evaluate(stamp=>dispatchEvent(new CustomEvent('wxStale',{detail:{stamp,reason:'Le serveur WAPT ne répond pas.',open:true,cause:'network'}})),STAMP);
  assert.equal(await visible(t,'#wxGarder'),false);
  await page.evaluate(()=>natif.emit({action:'Kept',ok:false,error:'Écriture locale impossible. Vérifiez le disque et le dossier du profil.'}));
  assert.equal(await t.status(),'Le relevé n’est pas gardé sur ce PC. Écriture locale impossible. Vérifiez le disque et le dossier du profil.');
  assert.equal(await t.kind(),'warn');
  await t.end()
 },

 // Serveur muet : la fenêtre de connexion et les écrans vides proposent le relevé gardé.
 async ouverture(browser){
  const t=await start(browser,{connect:false,profile:true}),{page}=t;
  await connecter(t,GARDE);
  const aide=page.locator('#apiHelp .kp-offer');
  assert.equal(await t.text('#apiHelp .kp-offer p'),'Un relevé du 11/10/2026 18:24 est gardé sur ce PC, avec 2 844 postes.');
  assert.equal(await aide.getByRole('button',{name:'Ouvrir le relevé conservé'}).isEnabled(),true);
  await t.shot('conserve-connexion');
  await page.keyboard.press('Escape');
  for(const vue of ['Parc','Postes']){
   await go(page,vue);assert.equal(await vide(t).locator('.kp-offer').count(),1,vue);await t.shot('conserve-vide-'+vue.toLowerCase())
  }
  assert.equal((await t.calls('kept')).length,0);
  await ouvrir(t,vide(t).getByRole('button',{name:'Ouvrir le relevé conservé'}));
  assert.equal(await page.locator('#machineTable tbody tr.cx-host').count(),40);
  assert.equal(await t.text('#wxCoupure p'),'Relevé du 11/10/2026 18:24, 40 postes. Consultation seule. Les modifications attendent une connexion.');
  assert.equal(await t.status(),'Relevé gardé ouvert en consultation seule · 40 postes.');
  assert.equal(await page.locator('.kp-offer').count(),0);
  assert.match(await t.text('#barAge'),/hors session$/);assert.match(await t.text('#apiOpen'),/^Connexion WAPT/);
  // Aucune session n’a été ouverte. La barre d’état ne parle donc pas d’une session fermée.
  assert.equal(await t.text('#barServer'),'Serveur Non connecté');
  await t.shot('conserve-postes');await go(page,'Parc');await t.shot('conserve-parc');
  // Aucune écriture ne part de ce relevé.
  await page.evaluate(()=>wxSource.open(wxSource.current().hosts[0]));
  for(const [vue,q] of [['Reboot','#restart'],['Renommer','#rename'],['deploiement','#deploy-prepare']]){
   await go(page,vue);assert.deepEqual(await page.locator(q).evaluate(n=>[n.getAttribute('aria-disabled'),n.title]),['true',PERIME],q)
  }
  await page.locator('#restart').dispatchEvent('click');assert.equal((await t.calls('Restart')).length,0);
  // Fermer le relevé rend l’offre. Le rouvrir la retire de nouveau.
  await fermer(t);assert.equal(await page.locator('.kp-offer').count(),await lieux(t));
  await go(page,'Parc');await ouvrir(t,vide(t).getByRole('button',{name:'Ouvrir le relevé conservé'}));
  assert.equal(await page.locator('.kp-offer').count(),0);
  // Une question arrivée trop tard ne se pose pas sur un relevé déjà gardé.
  await page.evaluate(()=>natif.emit({action:'Kept',ok:true,data:{ask:true}}));assert.equal(await visible(t,'#wxGarder'),false);
  // Se connecter remplace le relevé. Une tentative ratée le laisse en place.
  await page.locator('#wxCoupure').getByRole('button',{name:'Se connecter'}).click();
  await connecter(t,{stale:{stamp:STAMP,reason:'',open:false,cause:'kept'}});
  assert.equal(await page.evaluate(()=>wxSource.current().hosts.length),40);
  assert.match(await t.text('#wxCoupure p'),/^Relevé du 11\/10\/2026 18:24, 40 postes\./);
  await page.fill('#apiPass','motfictif');await t.click('#apiSubmit');await t.waiting('connect');
  await page.evaluate(()=>{natif.count=41;natif.reply(natif.take('connect'),natif.park())});await pret(t);
  assert.equal(await page.locator('#wxCoupure').count(),0);assert.equal(await page.evaluate(()=>wxSource.current().hosts.length),41);
  await t.end()
 },

 // Une réponse du serveur, un autre serveur ou un relevé disparu retirent l’offre.
 async retrait(browser){
  const t=await start(browser,{connect:false,profile:true}),{page}=t,offres=()=>page.locator('.kp-offer').count();
  await connecter(t,GARDE);assert.equal(await offres(),await lieux(t));
  await connecter(t,{cause:'password',error:'Identifiant ou mot de passe refusé.'});assert.equal(await offres(),0);
  await connecter(t,GARDE);
  await page.locator('#apiHelp .kp-offer button').click();
  await t.answer('kept',undefined,{ok:false,closed:false,data:undefined,error:'Aucun relevé gardé sur ce PC pour ce serveur et ce compte.'});await pret(t);
  assert.equal(await offres(),0);assert.match(await t.text('#apiMsg'),/^Aucun relevé gardé sur ce PC/);
  assert.equal(await page.evaluate(()=>wxSource.current()),null);
  // L’adresse du serveur a changé dans Windows. L’offre valait pour l’ancien.
  await connecter(t,GARDE);await page.keyboard.press('Escape');await go(page,'Parc');
  await ouvrir(t,vide(t).getByRole('button',{name:'Ouvrir le relevé conservé'}));await fermer(t);assert.equal(await offres(),await lieux(t));
  await page.evaluate(()=>{const poster=natif.reply;natif.reply=(q,d,x)=>poster(q,q.op==='probe'?{...d,server:'https://autre.exemple.invalid'}:d,x)});
  await go(page,'Postes');await page.waitForFunction(()=>natif.calls.at(-1).op==='probe'&&!locked());assert.equal(await offres(),0);
  // Illisible : le dire, sans proposer de l’ouvrir, et mener à l’effacement.
  await connecter(t,{kept:{error:'Ce fichier local est illisible. Effacez-le dans Réglages pour repartir.'}});
  assert.equal(await t.text('#apiHelp .kp-offer'),'Un relevé est gardé sur ce PC, mais il ne s’ouvre pas. Ce fichier local est illisible. Effacez-le dans Réglages pour repartir. Ouvrir les réglages');
  await page.locator('#apiHelp .kp-offer button').click();
  // La page lit d’abord ses réglages. Le contenu gardé suit, sans autre clic.
  assert.equal((await t.calls('LocalState')).length,0);await t.answer('Studio',{});
  await t.answer('LocalState',etat(7,[{...parc,hosts:undefined,problem:'Illisible'}]));await pret(t);
  assert.deepEqual([await t.on(),await page.evaluate(()=>[$('apiDialog').open,$('wxKept').open])],['Reglages',[false,true]]);
  assert.match(await t.text('#wxKept tbody'),/Illisible/);
  await t.end()
 },

 // Réglages : ce qui est gardé, la durée et l’effacement confirmé.
 async reglages(browser){
  const t=await start(browser),{page}=t;await volet(t,etat(null));
  assert.equal(await page.locator('#wxKeptDays option:checked').textContent(),'Pas encore choisi');
  assert.deepEqual(await page.locator('#wxKeptDays option').allTextContents(),['Pas encore choisi','Ne rien garder','1 jour','7 jours','30 jours']);
  const effacer=page.getByRole('button',{name:'Effacer relevés, notes et fichiers gardés'});
  assert.deepEqual([await effacer.isDisabled(),await effacer.getAttribute('data-why')],[true,'Rien n’est gardé sur ce PC.']);
  await page.selectOption('#wxKeptDays','30');await t.answer('LocalKeep',etat(30,[parc,veille,vue],{kept:true}));await pret(t);
  assert.deepEqual(await page.locator('#wxKept tbody tr').evaluateAll(l=>l.map(r=>[...r.cells].map(c=>c.textContent.replace(/\s/g,' ')).join(' | '))),[
   'Dernier relevé du parc | 11/10/2026 18:24 | 2 844 postes | 3,4 Mio | ',
   'Relevé d’un jour précédent | 10/10/2026 17:02 | Illisible · 2 fichiers | 3,3 Mio | ',
   'Dernière vue ouverte | 11/10/2026 18:30 | – | 412 octets | ']);
  await t.shot('conserve-reglages');
  // Un choix refusé revient à la durée en vigueur.
  await page.selectOption('#wxKeptDays','1');await t.answer('LocalKeep',undefined,{ok:false,data:undefined,error:'Le réglage n’a pas été enregistré.'});await pret(t);
  assert.equal(await page.inputValue('#wxKeptDays'),'30');
  // Annuler n’efface rien.
  await effacer.click();
  assert.match(await t.text('#confirmFacts'),/Ce qui va se passer Effacer « Dernier relevé du parc », 11\/10\/2026 18:24\. Effacer « Relevé d’un jour précédent », 2 fichiers, le dernier du 10\/10\/2026 17:02\. .*Dernière vue ouverte.*Ce qui ne se fera pas Le relevé affiché reste à l’écran\. Les reçus, le journal des interventions et le profil du générateur restent\..*La durée de 30 jours reste choisie/);
  assert.equal(await page.locator('#approve').isDisabled(),true);await t.shot('conserve-effacer');
  await t.click('#cancelConfirm');assert.equal((await t.calls('LocalErase')).length,0);
  await effacer.click();await page.check('#confirmReviewed');await t.click('#approve');
  // Un fichier retenu par une autre fenêtre : dire l’échec, puis relire ce qui reste.
  await t.answer('LocalErase',undefined,{ok:false,data:undefined,error:'Effacement impossible. Fermez les autres fenêtres WAPTEXT.'});
  await t.answer('LocalState',etat(30,[parc]));await pret(t);
  assert.equal(await page.locator('#wxKept tbody tr').count(),1);
  await effacer.click();await page.check('#confirmReviewed');await t.click('#approve');
  await t.answer('LocalErase',etat(30,[],{erased:1}));await pret(t);
  assert.equal(await t.status(),'1 fichier effacé de ce PC.');
  assert.deepEqual([await t.text('#wxKept summary small'),await visible(t,'#wxKept table')],['Rien n’est gardé',false]);
  // Le volet ouvert se relit au retour sur la page.
  await go(page,'Postes');await go(page,'Reglages');await t.answer('Studio',{});await t.answer('LocalState',etat(30,[parc]));await pret(t);
  assert.equal(await page.locator('#wxKept tbody tr').count(),1);
  await t.end()
 },

 // Une catégorie à la fois : aperçu de Rust, accord, puis liste relue.
 async categories(browser){
  const t=await start(browser,{viewport:{width:1366,height:768}}),{page}=t;
  const notes={usage:'carnet',label:'Notes, étiquettes et rappels',bytes:900,files:1,written:STAMP,detail:'12 notes',erase:true};
  const stores=[
   {usage:'envois',label:'Reçus des envois directs',count:3,detail:'3 reçus',bytes:900,written:'11/10/2026 18:24',held:'1 reçu reste : son résultat n’est pas confirmé et une reprise en dépend.',erase:true},
   {usage:'interventions',label:'Journal des interventions',count:0},
   {usage:'recusCampagnes',label:'Reçus des campagnes',count:2,detail:'2 reçus',bytes:120,written:'11/10/2026 18:24',erase:false,why:'Chaque reçu empêche un second envoi.'},
   {usage:'actions',label:'Reçus des modifications d’annuaire',problem:'Inaccessible',erase:false,why:'Le profil Windows refuse la lecture.'}];
  await volet(t,etat(30,[notes],{stores}));
  const lignes=()=>page.locator('#wxKept tbody tr').evaluateAll(l=>l.map(r=>[...r.cells].map(c=>c.textContent.replace(/\s/g,' ')).join(' | ')));
  assert.deepEqual(await lignes(),[
   'Notes, étiquettes et rappels | 11/10/2026 18:24 | 12 notes | 900 octets | Effacer…',
   'Reçus des envois directs | 11/10/2026 18:24 | 3 reçus · 1 reçu reste : son résultat n’est pas confirmé et une reprise en dépend. | 900 octets | Effacer…',
   'Journal des interventions | – | Aucun | – | ',
   'Reçus des campagnes | 11/10/2026 18:24 | 2 reçus | 120 octets | Effacer…',
   'Reçus des modifications d’annuaire | – | Inaccessible | – | Effacer…']);
  const bouton=nom=>page.getByRole('button',{name:'Effacer '+nom,exact:true});
  assert(await bouton('Reçus des campagnes').isDisabled()&&await bouton('Reçus des modifications d’annuaire').isDisabled());
  assert.equal(await bouton('Reçus des campagnes').getAttribute('data-why'),'Chaque reçu empêche un second envoi.');
  await page.locator('#wxKept').evaluate(n=>n.scrollIntoView());await t.shot('local-categories');
  const apercu={part:'envois',label:'Reçus des envois directs',seal:'empreinte-1',effects:['Effacer « Reçus des envois directs » : 2 reçus.'],untouched:['1 reçu reste : son résultat n’est pas confirmé et une reprise en dépend.','Les autres catégories de la liste restent.']};
  await bouton('Reçus des envois directs').focus();await page.keyboard.press('Enter');
  assert.equal((await t.calls('LocalPreview')).at(-1).part,'envois');await t.answer('LocalPreview',apercu);
  assert.match(await t.text('#confirmFacts'),/2 reçus\. Ce qui ne se fera pas 1 reçu reste.*Les autres catégories/);
  assert(await page.locator('#approve').isDisabled());await t.shot('local-apercu');
  await t.click('#cancelConfirm');assert.equal((await t.calls('LocalClear')).length,0);
  await bouton('Reçus des envois directs').click();await t.answer('LocalPreview',apercu);await page.check('#confirmReviewed');await t.click('#approve');
  let q=(await t.calls('LocalClear')).at(-1);assert.deepEqual([q.part,q.seal],['envois','empreinte-1']);
  // Le contenu a changé depuis l’aperçu : rien n’est parti, la liste se relit.
  await t.answer('LocalClear',undefined,{ok:false,data:undefined,error:'Ces données ont changé depuis l’aperçu. Rien n’a été effacé. Recommencez.'});
  await t.answer('LocalState',etat(30,[notes],{stores}));await pret(t);assert.equal((await lignes()).length,5);
  await bouton('Notes, étiquettes et rappels').click();await t.answer('LocalPreview',{part:'carnet',label:notes.label,seal:'e2',effects:['Effacer 12 notes.'],untouched:[]});
  await page.evaluate(()=>addEventListener('wxLocalCleared',e=>{window.cleared=e.detail}));
  await page.check('#confirmReviewed');await t.click('#approve');await t.answer('LocalClear',etat(30,[],{stores,cleared:notes.label}));await pret(t);
  assert.deepEqual([await page.evaluate(()=>cleared),(await lignes()).length,(await t.calls('LocalErase')).length],['carnet',4,0]);
  assert.equal(await t.status(),'« Notes, étiquettes et rappels » : données effacées de ce PC.');
  // Coupée, la fonction retire les lignes du registre et leurs boutons.
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['localData']}})));
  assert(await page.locator('#wxKept table').isHidden());await t.end()
 },

 // Coupée, la fonction ne demande et ne propose rien. L’effacement reste possible.
 async coupee(browser){
  const t=await start(browser,{connect:false,profile:true,style:{disabled:['keepFleet']}}),{page}=t;
  await connecter(t,GARDE);assert.equal(await page.locator('.kp-offer:visible').count(),0);await page.keyboard.press('Escape');
  await volet(t,etat(7,[parc]));
  assert.deepEqual([await page.locator('#wxKeptDays').isDisabled(),await page.getAttribute('#wxKeptDays','data-why')],[true,'La fonction « Relevé du parc gardé sur ce PC » est désactivée.']);
  assert.equal(await page.getByRole('button',{name:'Effacer relevés, notes et fichiers gardés'}).isEnabled(),true);
  assert.equal(await page.evaluate(()=>wxSource.reopen({server:'',user:''})),false);
  await go(page,'Parc');await reprendre(t);
  await page.evaluate(()=>natif.emit({action:'Kept',ok:true,data:{ask:true}}));
  assert.equal(await visible(t,'#wxGarder'),false);
  await t.end()
 },

 // Rien ne déborde, clair et sombre, sur un petit écran.
 async petit(browser){
  for(const theme of ['light','dark']){
   const t=await start(browser,{theme,connect:false,profile:true,viewport:{width:900,height:600}}),{page}=t;
   const tient=q=>page.locator(q).evaluateAll(l=>l.every(n=>{const r=n.getBoundingClientRect();return r.width>0&&r.left>=0&&r.right<=innerWidth&&n.scrollWidth<=n.clientWidth+1}));
   await connecter(t,GARDE);assert.equal(await tient('#apiHelp .kp-offer'),true);await t.shot('conserve-petit-connexion-'+theme);
   await page.keyboard.press('Escape');await go(page,'Postes');await t.shot('conserve-petit-vide-'+theme);
   await ouvrir(t,vide(t).getByRole('button',{name:'Ouvrir le relevé conservé'}));await t.shot('conserve-petit-postes-'+theme);
   await volet(t,etat(7,[parc,veille,vue]));
   assert.equal(await tient('#wxKept'),true);await page.locator('#wxKept').scrollIntoViewIfNeeded();await t.shot('conserve-petit-reglages-'+theme);
   await go(page,'Postes');await reprendre(t);await page.evaluate(()=>natif.emit({action:'Kept',ok:true,data:{ask:true}}));
   assert.equal(await tient('#wxGarder'),true);await t.shot('conserve-petit-question-'+theme);
   await t.end()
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
 console.log('Relevé gardé : accord demandé, consultation sans serveur, effacement confirmé.')
})().catch(e=>{console.error(e);process.exitCode=1});
