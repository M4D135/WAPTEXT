'use strict';
// Prise d’appel sur la page assemblée, natif simulé, parc et annuaire fictifs. Compte verrouillé, poste
// hors ligne, homonymes, absence, refus par bloc, réponse tardive, déverrouillage sur place, note et clavier.
const assert=require('node:assert/strict'),{chromium}=require('playwright');
const {start}=require('./natif-lectures');
const id=n=>'11111111-0000-4000-8000-'+String(n).padStart(12,'0'),uuid=n=>'00000000-0000-4000-8000-'+String(n).padStart(12,'0');
const person=(n,o={})=>({id:id(n),kind:'user',name:'Camille Exemple',display:'Camille Exemple',account:'LABO\\camille.exemple',login:'camille.exemple',title:'Accueil',department:'Accueil',mail:'camille.exemple@exemple.test',phones:['01 99 00 45 12'],enabled:true,locked:true,unit:'Utilisateurs › Accueil',...o});
const other=person(2,{name:'Camille Essai',display:'Camille Essai',account:'LABO\\camille.essai',login:'camille.essai',mail:'camille.essai@exemple.test',phones:[],enabled:false,locked:false});
const found=(rows,o={})=>({op:'find',kind:'user',near:false,total:rows.length,warning:'',rows,...o});
const card=(who,o={})=>({...who,op:'card',office:'B12',upn:who.mail,mustChange:false,pwdNever:false,pwdExpiry:'future',pwdExpired:false,pwdSetAt:'2026-10-01T08:00:00Z',pwdUntil:'2026-12-30T08:00:00Z',accountExpiry:'never',accountUntil:'',
 lastLogonApprox:'2026-10-09T08:00:00Z',lastLogonDays:3,groups:['GG Accueil','GG Mobile'],groupsPartial:false,groupsDoubt:null,lockedAt:who.locked?'2026-10-12T05:30:00Z':'',pwdDays:11,reasons:{accountUnlock:who.locked?null:'Ce compte n’est pas verrouillé.',accountEnable:null,passwordReset:null},warning:'',hostsTotal:1,
 hosts:[{name:'PC-LAB-0001',uuid:uuid(1),source:'Connexion relevée par WAPT',past:false,stamp:'2026-10-12T05:00:00',conflict:false}],...o});
const locks=(seen,o={})=>({op:'lockouts',id:id(1),period:'24 h',source:'Émulateur PDC · srv-demo1.exemple.test',notes:[],...(seen?{seen:{count:'2',before:'5',when:'2026-10-12T05:30:00Z',caller:'PC-LAB-0004',callerAt:'',host:{name:'PC-LAB-0004',uuid:uuid(4)},note:'',session:'Aucune relevée sur ce poste.',sessionAt:'',elsewhere:[],more:0,...seen}}:{}),...o});
const inventory=(n,errors=1)=>({uuid:uuid(n),text:'',tree:{wapt:{errors_count:errors,running_tasks_count:0,pending_install_count:2,pending_install_complete:true,host_status:'ERROR'}},contact:'2026-10-12T05:50:00',inventory:'2026-10-12T04:00:00',queue:{state:'quiet',ageSeconds:240,message:'',packages:{}}});
const view={module:'Annuaire',html:'<p>Fiche fictive</p>',revision:1};
const missing='Compte Windows refusé par l’annuaire. Vérifiez la session et les droits de lecture.';

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined});
 const open=async(o={})=>{
  const t=await start(browser,{page:'Appel',clock:true,viewport:{width:1366,height:768},...o}),{page}=t;
  t.ask=async text=>{await page.fill('#apQuery',text);await page.press('#apQuery','Enter')};
  t.shown=selector=>page.locator(selector).evaluateAll(list=>list.filter(n=>n.getClientRects().length).map(n=>n.innerText.replace(/\s+/g,' ').trim()));
  t.sent=async()=>(await t.calls('DirectoryAccount')).map(q=>[q.op,q.id||q.login||q.text]);
  t.command=name=>page.locator('#apUser [data-command='+name+']');
  // Où se trouve le clavier. « BODY » : il s’est perdu quand un bloc s’est redessiné.
  t.at=()=>page.evaluate(()=>{const n=document.activeElement;return n===document.body?'BODY':n.id||n.dataset.command||n.dataset.act||n.textContent.trim()});
  t.press=async(node,key='Enter')=>{await node.focus();await page.keyboard.press(key)};
  return t
 };
 try{
  // Compte verrouillé : la liste d’abord, puis chaque bloc à son rythme.
  let t=await open({page:'Parc'}),{page}=t;
  const first=page.locator('#nav button[data-go]:visible').first();assert.equal(await first.getAttribute('data-go'),'Appel');
  await first.click();assert.equal(await page.evaluate(()=>document.activeElement.id),'apQuery','Le champ est prêt à recevoir la saisie');
  await page.fill('#apQuery','pc-lab-000');await page.clock.runFor(200);
  assert.equal((await t.shown('#apRows [data-kind=host]')).length,8);
  assert.match(await t.text('#apSaid'),/^9 postes dans le relevé\. Entrée cherche aussi/);
  assert.deepEqual(await t.sent(),[],'La frappe ne lit que le relevé déjà chargé');
  await t.ask('camille');await t.answer('find',found([person(1),other]));
  assert.deepEqual(await t.sent(),[['find','camille']],'Entrée ne demande qu’une lecture');
  assert.match(await t.text('#apSaid'),/^2 réponses\. Choisissez la bonne\.$/);
  assert.deepEqual((await t.shown('#apRows [data-kind=user] b')),['Camille Essai','Camille Exemple']);assert(await page.isHidden('#apFile'));
  await t.shot('Appel-liste');
  await t.press(page.locator('#apRows [data-kind=user]',{hasText:'Camille Exemple'}));assert.equal(await t.at(),'Camille Exemple','Le clavier suit la fiche ouverte');
  // Ce que la recherche a donné s’affiche déjà. La fiche suit.
  assert.match(await t.text('#apUser'),/Camille Exemple.*Verrouillé.*Fonction Accueil Téléphone 01 99 00 45 12.*Lecture de la fiche…/);
  await t.answer('card',card(person(1)));assert.equal(await t.at(),'Camille Exemple');
  assert.match(await t.text('#apUser'),/Fiche lue le 12\/10\/2026 08:00 · à l’instant/);
  assert.deepEqual((await t.sent()).slice(1),[['card',id(1)],['lockouts',id(1)]]);
  assert.match(await t.text('#apUser'),/Verrouillé depuis le 12\/10\/2026 .* il y a .*Mot de passe Changé le 01\/10\/2026.*Expire le 30\/12\/2026.*Fin du compte Aucune.*Dernière connexion Vers le 09\/10\/2026.*GG Accueil, GG Mobile/);
  assert.match(await t.text('#apHosts'),/PC-LAB-0001.*Lecture des erreurs et de la file/);
  // Le journal est refusé, les postes arrivent quand même. Le refus reste dans son bloc.
  await t.answer('lockouts',{},{ok:false,error:'Accès refusé au journal Sécurité.'});await t.answer('inventory',inventory(1));
  assert.match(await t.text('[data-block=lockouts]'),/refus.*Réessayer/i);
  assert.match(await t.text('[data-block=host]'),/Erreurs 1 .*À installer 2/);
  assert(await t.command('accountUnlock').isEnabled());
  await t.press(page.locator('[data-block=lockouts]').getByRole('button',{name:'Réessayer'}));assert.equal(await t.at(),'Verrouillages récents','Le bouton a disparu : le titre du bloc, jamais un autre geste');
  await t.answer('lockouts',locks({}));assert.equal(await t.at(),'Verrouillages récents');
  assert.match(await t.text('[data-block=lockouts]'),/Journal lu sur Émulateur PDC · srv-demo1\.exemple\.test le 12\/10\/2026/);
  // Ses erreurs se lisent aussi, après celles du premier poste.
  assert.deepEqual((await t.calls('inventory')).map(q=>q.arg),[uuid(1),uuid(4)]);await t.answer('inventory',inventory(4,0));
  assert.match(await t.text('[data-caller]'),/Erreurs 0 .*Erreurs et file lues le 12\/10\/2026/);
  // Le poste appelant rejoint la colonne de droite, marqué, sans remplacer celui du compte.
  assert.match(await t.text('[data-block=lockouts]'),/Verrouillages 2 .*Échecs juste avant 5 dans les cinq minutes Poste appelant PC-LAB-0004/);
  assert.deepEqual(await page.locator('[data-block=host] h3').allTextContents(),['PC-LAB-0001','PC-LAB-0004']);
  // L’état du bandeau est celui qui vient d’être lu, comme dans les cases et la note. Le relevé disait « OK ».
  assert.match(await t.text('[data-caller]'),/^PC-LAB-0004 Poste appelant \S+ Erreur \S+ Joignable /);
  assert.equal(await page.evaluate(()=>document.querySelector('#main').scrollWidth<=document.querySelector('#main').clientWidth),true);
  await t.shot('Appel-fiche');
  await page.locator('[data-block=lockouts] select').selectOption('7');await t.waiting('lockouts');
  assert.equal((await t.calls('lockouts')).at(-1).days,7);await t.answer('lockouts',locks(null,{period:'7 jours'}));
  assert.match(await t.text('[data-block=lockouts]'),/Aucun verrouillage dans les journaux lus/);
  assert.equal(await page.locator('[data-caller]').count(),0,'Une lecture qui ne nomme plus le poste retire la marque');

  // Réseau contrôlé sur place, sans quitter l’appel ni changer le poste ciblé.
  await t.press(page.locator('[data-block=host] [data-act=network]').first());
  assert.equal((await t.calls('Network')).at(-1).target,'pc-lab-0001.wxdemo.local');
  assert.equal(await t.at(),'network');await page.keyboard.press('Enter');assert.equal((await t.calls('Network')).length,1,'Un contrôle en cours ne se double pas');
  await t.answer('Network',{DNS:'192.0.2.1',Ping:'Aucune réponse',Warning:'Le poste ne répond pas.'});assert.equal(await t.at(),'network');
  assert.match(await t.text('[data-block=host]'),/Réponse au ping Aucune réponse À vérifier Le poste ne répond pas.*Réseau contrôlé le 12\/10\/2026/);assert.equal(await page.inputValue('#target'),'');

  // Sans l’identifiant unique, aucun geste ne prétend relire ou modifier le compte.
  const bare=await page.evaluate(()=>[['account',{name:'Camille Exemple',login:'camille.exemple'}],['group',{name:'GG Accueil'}]].flatMap(x=>wxGestes.of(...x).map(g=>g.id)));
  for(const id of ['call','card','accountUnlock','passwordReset','accountEnable','lockouts','lastLogons','link'])assert(!bare.includes(id),id);

  // La note : rien de personnel sans une case cochée, et ce qui manque se dit.
  const unfold=async()=>{await page.locator('#apNote summary').click();await page.waitForFunction(()=>document.getElementById('apNoteText').textContent)};
  await unfold();let note=await page.locator('#apNoteText').innerText();
  assert.match(note,/^Appel · 12\/10\/2026/);assert.match(note,/Compte · non inclus/);assert.match(note,/Poste 1 · non inclus/);assert.match(note,/Ping · Aucune réponse/);
  for(const secret of ['Camille','camille','99 00','@','PC-LAB'])assert(!note.includes(secret),secret);
  for(const key of ['person','contact','host'])await page.locator('[data-include='+key+']').check();
  note=await page.locator('#apNoteText').innerText();
  for(const said of ['Compte · Camille Exemple (LABO\\camille.exemple)','Téléphone · 01 99 00 45 12','Fiche lue le · 12/10/2026','Poste 1 · PC-LAB-0001','État WAPT · Erreur','Dernier contact · 12/10/2026 05:50','Erreurs et file lues le · 12/10/2026','Erreurs · 1'])assert(note.includes(said),said);
  await page.click('#apNoteCopy');assert.equal((await t.calls('Copy')).at(-1).text,note);await t.shot('Appel-note');

  // Déverrouiller sur place : la fiche est relue, puis l’action vise ce seul compte.
  const writes=async()=>(await t.calls('Studio')).map(q=>q.form.op),confirm=o=>page.evaluate(o=>{
   const q=natif.waiting.find(q=>q.form?.op==='accountUnlock');natif.emit({action:'Confirmation',ok:true,rid:q.rid,data:{operation:'Studio',token:'jeton-fictif',question:'Déverrouiller Camille Exemple ?',label:'Déverrouiller',...o}})
  },o);
  await t.command('accountUnlock').click();
  assert.equal((await t.calls('openObject')).at(-1).form.key,'user:'+id(1));assert.deepEqual(await writes(),['openObject']);
  await t.answer('openObject',view);
  assert.equal((await t.calls('accountUnlock')).at(-1).form.id,id(1));await confirm();
  assert(await page.isVisible('#confirmDialog'));assert.equal(await t.on(),'Appel');
  const decided=async n=>{await page.waitForFunction(n=>natif.calls.filter(q=>q.action==='Decision').length===n,n);return (await t.calls('Decision')).at(-1).approved};
  await page.click('#cancelConfirm');assert.equal(await decided(1),false);
  const reads=(await t.sent()).length;
  await t.answer('accountUnlock',{},{ok:false,error:'Action annulée.',decision:'cancelled'});
  assert.equal((await t.sent()).length,reads,'Une annulation ne relit rien');assert.equal(await t.on(),'Appel');assert.equal(await t.at(),'accountUnlock');
  // La relecture échoue : rien n’est demandé au contrôleur.
  await t.command('accountUnlock').click();await t.answer('openObject',{},{ok:false,error:missing});
  assert.equal((await t.calls('accountUnlock')).length,1);assert.equal((await t.sent()).length,reads);
  // En lecture seule, le bouton dit pourquoi il attend. Rien ne part, même la relecture.
  await page.evaluate(()=>wxGarde.result('ReadOnly',{ok:true,data:{on:true}}));
  assert(await t.command('accountUnlock').isDisabled());assert.match(await t.command('accountUnlock').getAttribute('data-why'),/^Lecture seule activée/);
  await page.evaluate(()=>wxGarde.result('ReadOnly',{ok:true,data:{on:false}}));assert(await t.command('accountUnlock').isEnabled());
  // Confirmé : la fiche dit le nouvel état, lu après l’action.
  await t.command('accountUnlock').click();await t.answer('openObject',view);await confirm();
  await page.check('#confirmReviewed');await page.click('#approve');assert.equal(await decided(2),true);
  await t.answer('accountUnlock',view);
  assert.equal((await t.sent()).length,reads+1);
  await t.answer('card',card(person(1,{locked:false})));
  assert.match(await t.text('#apUser'),/Non verrouillé/);assert(await t.command('accountUnlock').isDisabled());assert.equal(await t.at(),'Camille Exemple','Le geste fait n’est plus possible : le clavier revient au nom, pas au geste voisin');
  assert.equal(await t.command('accountUnlock').getAttribute('data-why'),'Ce compte n’est pas verrouillé.');
  assert.equal((await t.calls('lockouts')).length,3,'Un compte ouvert ne relit pas le journal de lui-même');

  // Retour à la liste, puis une réponse arrivée après un autre appel.
  await page.click('#apBack');assert.deepEqual(await t.shown('#apRows b'),['Camille Essai','Camille Exemple']);assert(await page.isHidden('#apUser'));
  assert.match(await t.at(),/^Camille Exemple/,'Le clavier retrouve la ligne ouverte');
  await page.locator('#apRows [data-kind=user]').first().click();await t.waiting('card');
  await t.ask('LABO\\camille.exemple');await t.answer('find',found([person(1),other]));
  // Deux fiches sont attendues. Celle de l’appel précédent arrive la première.
  await t.answer('card',card(other));assert.match(await t.text('#apUser'),/^Camille Exemple.*Lecture de la fiche…$/,'La fiche précédente ne revient pas');
  await t.answer('card',card(person(1)));
  assert.match(await t.text('#apUser h2'),/Camille Exemple/,'Un identifiant exact ouvre sa fiche');
  const asked=(await t.sent()).length;await page.click('#apNew');
  assert.deepEqual([await page.inputValue('#apQuery'),await page.isHidden('#apFile'),await page.evaluate(()=>document.activeElement.id),(await t.sent()).length],['',true,'apQuery',asked]);assert.match(await t.text('#apSaid'),/^Tapez au moins deux caractères, puis Entrée/);
  await t.ask('camille.exemple');await t.answer('find',found([person(1)]));await t.answer('card',card(person(1)));
  // Le rideau ferme la note. La déconnexion efface tout l’appel.
  await unfold();await page.evaluate(()=>dispatchEvent(new CustomEvent('wxMask')));
  assert.equal(await page.locator('#apNoteText').textContent(),'');assert(await page.isVisible('#apUser'));
  await page.evaluate(()=>wxSource.expire());
  assert(await page.isHidden('#apFile'));assert.equal(await page.inputValue('#apQuery'),'');
  assert.equal(await page.evaluate(()=>document.getElementById('Appel').textContent.includes('Camille')),false);
  assert.match(await t.text('#apSaid'),/Le parc n’est pas chargé/);await t.end();

  // Un poste : hors ligne, puis deux du même nom, puis une adresse.
  t=await open();({page}=t);
  await page.evaluate(()=>{const h=wxSource.current().hosts;Object.assign(h[2],{reachable:'DISCONNECTED',status:'ERROR',relationUsers:[{source:'connected',account:'LABO\\camille.exemple',login:'camille.exemple',stamp:'2026-10-11T08:00:00'},{source:'last',account:'LABO\\camille.essai',login:'camille.essai',stamp:''}]});h[5].name=h[6].name='PC-DOUBLE'});
  await t.ask('PC-LAB-0003');await t.answer('find',found([]));await t.answer('inventory',{},{ok:false,error:'Lecture refusée par le serveur WAPT.'});
  assert.match(await t.text('[data-block=host]'),/PC-LAB-0003 .*Hors ligne.*Dernier contact 12\/10\/2026.*(refus|droit).*Réessayer/i);
  // Deux comptes vus sur ce poste : le technicien choisit qui appelle.
  assert.match(await t.text('#apUser'),/Choisissez la personne.*LABO\\camille\.exemple Session ouverte dans le relevé · 11\/10\/2026.*LABO\\camille\.essai Vu lors d’un relevé précédent$/);assert.equal((await t.calls('card')).length,0);await t.shot('Appel-poste');
  await page.locator('#apUser button').first().click();
  assert.equal((await t.calls('card')).at(-1).login,'LABO\\camille.exemple');
  await t.answer('card',card(person(1,{locked:false}),{hosts:[],hostsTotal:0}));
  assert.match(await t.text('#apHosts'),/PC-LAB-0003/,'Le poste choisi reste à l’écran');
  // La personne se choisit parfois avant l’arrivée de la file. La réponse retrouve sa ligne.
  await t.ask('PC-LAB-0003');await t.answer('find',found([]));await t.waiting('inventory');
  await page.locator('#apUser button').first().click();await t.answer('card',card(person(1,{locked:false}),{hosts:[],hostsTotal:0}));
  assert.match(await t.text('#apHosts'),/Lecture des erreurs et de la file/);await t.answer('inventory',inventory(3));
  assert.match(await t.text('#apHosts'),/PC-LAB-0003 .*Erreurs 1/);assert.doesNotMatch(await t.text('#apHosts'),/Lecture des erreurs/);
  await t.ask('PC-DOUBLE');await t.answer('find',found([]));
  assert.match(await t.text('#apSaid'),/^2 réponses/);assert.equal(await page.locator('#apRows [data-kind=host]').count(),2);assert(await page.isHidden('#apFile'));
  const before=(await t.calls('find')).length;
  await t.ask('192.0.2.9');assert.equal((await t.calls('find')).length,before,'Une adresse IP ne se cherche pas dans l’annuaire');
  assert.match(await t.text('[data-block=host]'),/PC-LAB-0009/);
  await t.ask('192.0.2.250');assert.equal(await t.text('#apSaid'),'Aucune réponse dans le parc.','L’annuaire n’a pas été interrogé, il n’est pas cité');await t.end();

  // Personne ne répond : les proches, sans choisir. L’annuaire refusé laisse le parc répondre.
  t=await open();({page}=t);
  await t.ask('camile exempel');await t.answer('find',found([person(1)],{near:true}));
  assert.match(await t.text('#apSaid'),/^Aucune réponse exacte\. Voici un nom proche\.$/);assert.deepEqual(await t.shown('#apRows h3'),['Noms proches']);assert.equal((await t.calls('card')).length,0);
  await t.shot('Appel-proches');
  await t.ask('zorglub');await page.evaluate(()=>dispatchEvent(new CustomEvent('wxData',{detail:wxSource.current()})));assert.equal(await t.text('#apSaid'),'Lecture de l’annuaire…','La recherche en cours reste annoncée');
  await t.answer('find',found([]));assert.equal(await t.text('#apSaid'),'Aucune réponse dans l’annuaire (périmètre de la console) ni dans le parc.');
  await t.ask('pc-lab-001');await t.answer('find',{},{ok:false,error:missing});
  assert.match(await t.text('#apSaid'),/^10 réponses\. Choisissez la bonne\..*(annuaire|droits)/);
  // Une seule réponse, mais l’annuaire n’a pas pu dire s’il en existe d’autres : la liste reste.
  await t.ask('ab-0040');await t.answer('find',{},{ok:false,error:missing});assert.equal(await page.locator('#apRows [data-kind=host]').count(),1);
  assert(await page.isHidden('#apFile'));
  await t.ask('a');assert.match(await t.text('#apSaid'),/deux caractères/);await t.end();

  // Un nouveau relevé garde l’appel. Les postes se retrouvent par leur UUID et la fiche se relit.
  t=await open({count:12});({page}=t);
  const refresh=async(count,drop=1)=>{await page.evaluate(drop=>{const park=natif.park;natif.park=()=>{const data=park();data.hosts.splice(0,drop);return data};wxSource.hosts(()=>{},true)},drop);await t.answer('hosts',{ready:true,count,stamp:'12/10/2026 08:00:00'});await t.apply();await page.waitForFunction(n=>wxSource.current().hosts.length===n,count)};
  await t.ask('pc-lab-00');await t.answer('find',found([]));assert.match(await t.text('#apSaid'),/^12 réponses/);
  // Une liste affichée suit aussi le relevé. Ses lignes ouvrent les fiches du moment.
  await refresh(11);assert.match(await t.text('#apSaid'),/^11 réponses/);assert.equal((await t.shown('#apRows b'))[0],'PC-LAB-0002');
  await page.locator('#apRows [data-kind=host]').first().click();assert.equal(await page.evaluate(()=>wxPrise.shows(wxSource.current().hosts[0])),true);
  // Un seul compte vu sur ce poste : sa fiche se lit d’elle-même.
  await t.answer('inventory',inventory(2));assert.equal((await t.calls('card')).at(-1).login,'LABO\\demo2');await t.answer('card',card(other,{hosts:[],hostsTotal:0}));
  assert.equal((await t.calls('inventory')).length,1,'Sa file déjà lue ne se relit pas');assert.match(await t.text('#apHosts'),/PC-LAB-0002.*Erreurs 1/);
  await t.ask('camille.exemple');await t.answer('find',found([person(1)]));await t.answer('card',card(person(1),{hosts:[{name:'PC-LAB-0003',uuid:uuid(3),source:'Connexion relevée par WAPT',past:false,stamp:'',conflict:false}]}));
  await t.answer('lockouts',locks({}));await t.answer('inventory',inventory(3));await t.answer('inventory',inventory(4));
  await refresh(9,2);
  assert.match(await t.text('#apHosts'),/PC-LAB-0003 .*Fiche absente ou en double dans le relevé/);
  await t.answer('card',card(person(1),{hosts:[],hostsTotal:0}));
  // Le diagnostic lu reste affiché, avec le poste appelant retrouvé dans le nouveau relevé.
  assert.equal((await t.calls('lockouts')).length,1,'Un relevé actualisé ne relit pas les journaux');
  assert.match(await t.text('[data-block=lockouts]'),/Verrouillages 2/);assert.deepEqual(await page.locator('[data-block=host] h3').allTextContents(),['PC-LAB-0004']);
  // Verrouillé de nouveau : le journal se relit de lui-même. « Relire » le redemande dans tous les cas.
  await t.answer('inventory',inventory(4));await refresh(9,0);await t.answer('card',card(person(1),{hosts:[],hostsTotal:0,lockedAt:'2026-10-12T05:55:00Z'}));
  // Le plus récent ne nomme aucun poste : celui d’avant garde sa date, à l’écran comme dans la note.
  await t.answer('lockouts',locks({count:'3',callerAt:'2026-10-12T04:10:00Z',session:'Relevée par WAPT sur ce poste.',sessionAt:'2026-10-12T05:00:00'}));await t.answer('inventory',inventory(4));
  assert.match(await t.text('[data-block=lockouts]'),/Verrouillages 3 .*Poste appelant PC-LAB-0004 · signalé le 12\/10\/2026 06:10 .*Session Relevée par WAPT sur ce poste\. Relevé du 12\/10\/2026 05:00 .*Le dernier verrouillage ne nomme aucun poste\./);
  await page.locator('#apNote summary').click();await page.locator('#apNote label',{hasText:'poste'}).click();
  assert.match(await t.text('#apNoteText'),/Poste appelant · PC-LAB-0004 \(signalé le 12\/10\/2026 06:10\)/);
  await page.getByRole('button',{name:'Relire',exact:true}).click();await t.answer('card',card(person(1,{locked:false}),{hosts:[],hostsTotal:0}));
  assert.equal((await t.calls('lockouts')).length,3);await t.answer('lockouts',locks({count:'3'}));await t.answer('inventory',inventory(4));
  // Pendant qu’un autre écran s’affiche, un nouveau relevé ne lance aucune lecture pour l’appel. Elle part au retour.
  const tally=async()=>[(await t.sent()).length,(await t.calls('inventory')).length];
  await page.evaluate(()=>show('Postes'));const quiet=await tally();await refresh(9,0);assert.deepEqual(await tally(),quiet);
  await page.evaluate(()=>show('Appel'));await t.answer('card',card(person(1,{locked:false}),{hosts:[],hostsTotal:0}));await t.answer('inventory',inventory(4));
  assert.match(await t.text('[data-block=lockouts]'),/Verrouillages 3/);await page.evaluate(()=>{show('Postes');show('Appel')});assert.deepEqual(await t.reads(),[],'Sans nouveau relevé, le retour ne relit rien');await t.end();

  // Plusieurs postes : leurs erreurs se lisent seules, une à la fois, sur trois au plus. Un poste où ce
  // compte n’a été vu qu’autrefois attend une demande.
  t=await open();({page}=t);
  const several=[1,2,3,4,5].map(n=>({name:'PC-LAB-000'+n,uuid:uuid(n),source:n===1?'Relevé précédent':'Connexion relevée par WAPT',past:n===1,stamp:'',conflict:false}));
  await t.ask('camille.exemple');await t.answer('find',found([person(1,{locked:false})]));await t.answer('card',card(person(1,{locked:false}),{hosts:several,hostsTotal:7}));
  for(const n of [2,3,4]){assert.deepEqual((await t.calls('inventory')).map(q=>q.arg).at(-1),uuid(n));assert.equal((await t.reads()).filter(r=>r.op==='inventory').length,1);await t.answer('inventory',inventory(n,n))}
  assert.equal((await t.calls('inventory')).length,3);assert.match(await t.text('#apHosts'),/PC-LAB-0001 .*Lire les erreurs et la file.*PC-LAB-0002 .*Erreurs 2 .*PC-LAB-0004 .*Erreurs 4 .*PC-LAB-0005 .*Lire les erreurs et la file.*2 autres postes/);
  await page.getByRole('button',{name:'Lire les erreurs et la file'}).last().click();await t.answer('inventory',inventory(5,5));assert.match(await t.text('#apHosts'),/Erreurs 5 /);
  // L’âge d’une date se réécrit seul. Trois heures plus tard, l’écran ne dit plus « à l’instant ».
  assert.match(await t.text('#apUser'),/Fiche lue le 12\/10\/2026 08:00 · à l’instant/);await page.clock.runFor(3.1*3600e3);
  assert.match(await t.text('#apUser'),/Fiche lue le 12\/10\/2026 08:00 · il y a 3 h/);assert.doesNotMatch(await t.text('#apHosts'),/lues le [^·]*· à l’instant/);await t.end();

  // Deux fiches portent le même UUID : la file de l’une ne s’affiche jamais sous le nom de l’autre.
  t=await open();({page}=t);
  await page.evaluate(()=>{const park=natif.park;natif.park=()=>{const data=park();data.hosts[1].uuid=data.hosts[0].uuid;return data};wxSource.hosts(()=>{},true)});
  await t.answer('hosts',{ready:true,count:40,stamp:'12/10/2026 08:00:00'});await t.apply();
  await t.ask('PC-LAB-0002');await t.answer('find',found([]));await t.answer('card',card(other,{hosts:[{name:'PC-LAB-0002',uuid:null,source:'Connexion relevée par WAPT',past:false,stamp:'',conflict:false}]}));
  assert.deepEqual(await t.calls('inventory'),[]);assert.match(await t.text('[data-block=host]:has([data-act])'),/^PC-LAB-0002 .*UUID à vérifier dans Postes/);
  assert.equal(await page.getByRole('button',{name:'Lire les erreurs et la file'}).count(),0);
  // Le journal lu avant ce relevé désigne un UUID devenu commun à deux fiches : aucune n’est dite « poste appelant ».
  await t.ask('camille.exemple');await t.answer('find',found([person(1)]));await t.answer('card',card(person(1),{hosts:[],hostsTotal:0}));
  await t.answer('lockouts',locks({caller:'PC-LAB-0002',host:{name:'PC-LAB-0002',uuid:uuid(1)}}));
  assert.equal(await page.locator('[data-caller]').count(),0);assert.match(await t.text('[data-block=lockouts]'),/Poste appelant PC-LAB-0002/);await t.end();

  // Plus de cinquante comptes : le vrai total, et la saisie à préciser.
  t=await open();({page}=t);
  await t.ask('martin');await t.answer('find',found(Array.from({length:50},(_,i)=>person(100+i,{name:'Martin '+i,display:'Martin '+i,login:'m.martin'+i})),{total:120}));
  assert.equal(await t.text('#apSaid'),'120 réponses, dont 50 affichées. Précisez la saisie.');await t.end();

  // Sans travail pendant une lecture, tout se lit l’un après l’autre. Aucun échec ne s’affiche pour autant.
  t=await open({style:{disabled:['backgroundReads']}});({page}=t);
  await t.ask('PC-LAB-0001');await t.answer('find',found([]));await t.answer('card',card(person(1)));await t.answer('lockouts',locks(null));await t.answer('inventory',inventory(1));
  assert.match(await t.text('#apHosts'),/Erreurs 1 /);assert.doesNotMatch(await t.text('#apFile'),/n’a pas pu démarrer|Réessayer/);await t.end();

  // Une fonction coupée retire son bloc, et sa lecture ne part pas.
  t=await open({style:{disabled:['lockouts','unlockAccount']}});({page}=t);
  await t.ask('camille.exemple');await t.answer('find',found([person(1)]));await t.answer('card',card(person(1)));
  assert.equal(await page.locator('[data-block=lockouts]').count(),0);assert.equal((await t.calls('lockouts')).length,0);assert.equal(await t.command('accountUnlock').count(),0);await t.end();
  t=await open({style:{disabled:['Annuaire']}});({page}=t);
  assert.equal(await t.text('#apSaid'),'Tapez au moins deux caractères.');await page.fill('#apQuery','pc-lab-000');await page.clock.runFor(200);
  assert.equal(await t.text('#apSaid'),'9 postes dans le relevé.');await t.ask('pc-lab-0001');await t.answer('inventory',inventory(1));
  assert.match(await t.text('#apUser'),/L’annuaire est coupé dans Fonctionnalités/);assert.deepEqual(await t.sent(),[]);await t.end();
  t=await open({page:'Parc',style:{disabled:['Appel']}});({page}=t);
  assert(await page.isHidden('#nav [data-go=Appel]'));await page.evaluate(()=>wxPrise.open({text:'camille'}));
  assert.notEqual(await t.on(),'Appel');assert.deepEqual(await t.sent(),[]);await t.end();

  // Petite fenêtre sombre : les deux colonnes se suivent, rien ne déborde.
  t=await open({viewport:{width:900,height:600},theme:'dark',style:{theme:'dark'}});({page}=t);
  await t.ask('camille.exemple');await t.answer('find',found([person(1)]));await t.answer('card',card(person(1)));await t.answer('lockouts',locks({}));
  assert.equal(await page.evaluate(()=>document.querySelector('#main').scrollWidth<=document.querySelector('#main').clientWidth),true);await t.shot('Appel-petite');await t.end();
  console.log('Prise d’appel OK · verrouillé, hors ligne, homonymes, absence, refus par bloc, réponse tardive, déverrouillage sur place, note, relevé, UUID partagé, clavier et fonctions coupées')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
