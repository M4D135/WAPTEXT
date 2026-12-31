'use strict';
// Connexion WAPT en trois étapes. Serveurs fictifs, aucune requête réseau.
const {chromium}=require('playwright'),fs=require('fs'),path=require('path'),assert=require('assert').strict;
const html=fs.readFileSync(path.join(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf-8');
const SECRET='mot-de-passe-fictif',CODE='004217';
const APART=['WAPT non connecté · lecture locale uniquement','WAPT non connecté'];
function bridge(options){
 // Un seul nom global : la page a aussi les siens, et une fonction y remplacerait celle de l’essai.
 window.essai={};
 const handlers=[],server='https://alpha.exemple.invalid',windowsUser='EXEMPLE\\technicien',certificate='C:\\Profil\\serveur-1.pem';
 const card=(source,address,more)=>({source,server:address,certificate:'',certificateRemote:false,certificateImported:false,used:false,ready:true,origin:'',note:'',...more});
 essai.found={list:[
  card('Profil WAPTEXT',server,{used:true,certificate,certificateImported:true,origin:'Enregistré par WAPTEXT dans ce profil Windows.'}),
  card('Console WAPT',server,{certificate:'\\\\fichiers.exemple.invalid\\ca\\racine.pem',certificateRemote:true,origin:'Réglage de la console WAPT dans ce profil Windows.'}),
  card('Agent WAPT','https://beta.exemple.invalid',{origin:'Client WAPT installé dans D:\\Outils divers\\WAPT, trouvé par le service Windows.',note:'Ce réglage coupe la vérification HTTPS. WAPTEXT la garde active.'}),
  card('Configuration du poste','https://gamma.exemple.invalid',{ready:false,certificate:'C:\\Perdu\\ca.pem',origin:'WAPTEXT-Master.json, déposé sur ce PC pour tous les comptes.',note:'Le fichier CA de ce réglage n’est pas utilisable ici.'})],
  notes:['La console et le client WAPT n’indiquent pas le même serveur.'],
  client:{state:'found',text:'Client WAPT trouvé par le service Windows : D:\\Outils divers\\WAPT.'},...options.found};
 const profile={server,source:'Profil WAPTEXT',certificate,certificateImported:true,windowsUser:options.manual?'':windowsUser};
 essai.calls=[];essai.held=null;
 // Réponses préparées par l’essai, une seule fois chacune.
 essai.next={...options.next};
 essai.good={name:'alpha.exemple.invalid',version:'2.7.0.19718',certificate:'accepted',status:200,cause:'',issue:'',retryAfter:null,failed:false,ms:84,message:'Test de lecture. Le serveur WAPT répond et son certificat est accepté. Aucune session n’est ouverte.'};
 essai.session={mtls:true};
 essai.deliver=r=>handlers.forEach(fn=>fn({data:structuredClone(r)}));
 window.chrome=window.chrome||{};
 window.chrome.webview={addEventListener:(event,fn)=>{if(event==='message')handlers.push(fn)},postMessage(v){
  const {action,op}=v;essai.calls.push(structuredClone(v));
  let r={action,ok:true,error:'',closed:false,data:{}};
  if(action==='Init')r.data={api:true,engine:'Rust test',page:'Parc',style:{theme:options.theme||'light',disabled:options.disabled||[]},connection:options.blank?{source:'Configuration HTTPS requise',server:'',certificate:'',windowsUser}:profile};
  if(action==='Api'&&op==='probe')r={...r,op,servers:essai.found,data:{...profile,savedUser:options.saved||''}};
  if(action==='Api'&&op==='connect')r={...r,op,data:{server,user:v.user,method:v.sso?'kerberos':'passwd',stamp:'31/12/2026 08:00:00',hosts:[{name:'POSTE-1',uuid:'11111111-1111-4111-8111-111111111111',fqdn:'poste-1.exemple.invalid',status:'OK'}],...essai.session}};
  if(action==='Admin'&&op==='TestServer')r.data=essai.good;
  if(action==='Admin'&&op==='Certificate')r.data={certificate:'C:\\Profil\\autorite.crt'};
  if(action==='Admin'&&op==='SetupTLS')r.data={...profile,server:v.server,certificate:v.certificate,message:'Profil enregistré.'};
  if(action==='Admin'&&op==='LogsRead')r.data={text:'connect denied 401'};
  if(options.old&&action==='Api'){delete r.op;delete r.servers}
  Object.assign(r,essai.next[op]);delete essai.next[op];
  const answer=()=>essai.deliver(r);
  // L’essai peut retenir une réponse pour agir pendant une lecture.
  if(essai.held&&essai.held.op===op)essai.held.list.push(answer);else setTimeout(answer,12)
 }}
}
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true}),faults=[];
 async function open(options={}){
  const p=await browser.newPage({viewport:options.size||{width:1366,height:768},locale:'fr-FR'});
  p.setDefaultTimeout(15000);
  p.on('pageerror',e=>faults.push(String(e)));
  p.on('console',m=>{if(m.text().includes(SECRET)||m.text().includes(CODE))faults.push('Secret dans la console')});
  await p.addInitScript(bridge,options);
  await p.route('**/*',r=>{if(r.request().url()==='https://waptext.invalid/index.html')return r.fulfill({contentType:'text/html; charset=utf-8',body:html});faults.push(r.request().url());return r.abort()});
  if(options.clock)await p.clock.install();
  await p.goto('https://waptext.invalid/index.html');
  await p.waitForFunction(()=>essai.calls.some(v=>v.op==='probe'),null,{timeout:60000});
  const page={p,
   ready:()=>p.waitForFunction(()=>window.wxBusy&&!window.wxBusy()),
   click:s=>p.locator(s).first().click(),
   text:async s=>(await p.locator(s).first().innerText()).replace(/\s+/g,' ').trim(),
   seen:s=>p.locator(s).first().isVisible(),
   ops:()=>p.evaluate(()=>essai.calls.map(v=>v.op||v.action)),
   // Le numéro d’une demande appartient au transport. Il ne dit rien de son contenu.
   sent:op=>p.evaluate(o=>essai.calls.filter(v=>v.op===o).map(({rid,...v})=>v),op),
   next:(op,answer)=>p.evaluate(([o,a])=>{essai.next[o]=a},[op,answer]),
   // Vrai si l’élément se lit au centre de sa zone, sans être couvert.
   reach:s=>p.locator(s).first().evaluate(n=>{const r=n.getBoundingClientRect(),e=document.elementFromPoint(r.x+r.width/2,r.y+r.height/2);return n===e||n.contains(e)}),
   hold:op=>p.evaluate(o=>{essai.held={op:o,list:[]}},op),
   release:async()=>{await p.waitForFunction(()=>essai.held.list.length);await p.evaluate(()=>{const {list}=essai.held;essai.held=null;list.forEach(fn=>fn())});await page.ready()},
   focus:()=>p.evaluate(()=>document.activeElement?.id||document.activeElement?.className||''),
   // État sans session, sur écran large puis à 1366 px. Là, la fin du texte laisse sa place au champ « Poste cible ».
   apart:async()=>{
    await p.setViewportSize({width:1440,height:768});const wide=await page.text('#apiState');await p.setViewportSize({width:1366,height:768});
    assert.ok(await p.locator('#target').evaluate(n=>n.getBoundingClientRect().width)>=130);return [wide,await page.text('#apiState')]
   },
   // État affiché de chaque étape, puis celle que la page annonce comme active.
   steps:()=>p.evaluate(()=>[...document.querySelectorAll('#cnSteps>li')].map(li=>li.querySelector('.cn-title small').textContent+(li.getAttribute('aria-current')==='step'?' *':''))),
   actions:()=>p.evaluate(()=>document.getElementById('apiHelp').hidden?[]:[...document.querySelectorAll('#cnActions button')].map(b=>b.textContent)),
   // Un délai après chaque refus : une relance automatique aurait le temps de partir.
   still:()=>p.waitForTimeout(140),
   dialog:async()=>{await p.locator('#apiOpen').click();await page.ready()},
   refuse:async(cause,more={})=>{
    await page.next('connect',{ok:false,error:'Refus fictif '+cause+'.',data:null,cause,...more});
    await page.click('#apiSubmit');await page.ready()
   }
  };
  await page.ready();return page
 }
 try{
  {
   // Tout est réglé : ouvrir, Entrée. Aucun clic ni message de plus qu’avant.
   const t=await open();
   assert.deepEqual(await t.ops(),['Init','probe']);
   assert.equal(await t.text('#apiBadge'),'Connexion WAPT');
   assert.deepEqual(await t.apart(),APART);
   assert.match(await t.p.getAttribute('#apiOpen','aria-label'),/WAPT non connecté · lecture locale uniquement/);
   await t.dialog();
   assert.deepEqual(await t.p.evaluate(()=>[...document.querySelectorAll('#cnSteps .cn-title button')].map(b=>b.textContent)),['Serveur trouvé','Mode de connexion','Connexion']);
   assert.deepEqual(await t.steps(),['Fait','Fait','En cours *']);
   assert.equal(await t.focus(),'apiSubmit');
   assert.equal(await t.seen('#cnFound'),false);assert.deepEqual(await t.actions(),[]);
   assert.deepEqual(await t.ops(),['Init','probe']);
   await t.p.keyboard.press('Enter');await t.ready();
   assert.deepEqual((await t.ops()).slice(0,3),['Init','probe','connect']);
   assert.equal((await t.sent('connect'))[0].sso,true);
   assert.equal(await t.text('#apiBadge'),'WAPT connecté');
   assert.equal(await t.text('#apiState'),'Certificat de session présent');
   await t.dialog();
   assert.deepEqual(await t.steps(),['Fait','Fait','Fait']);
   assert.equal(await t.text('#cnMode'),'Kerberos');assert.equal(await t.text('#cnCert'),'Certificat de session présent.');
   assert.equal(await t.seen('#apiTest'),false);assert.equal(await t.seen('#cnMore'),false);
   await t.p.close()
  }
  {
   // Le certificat de session est présent, absent, ou non communiqué par le moteur.
   const t=await open();
   for(const [mtls,label] of [[false,'Certificat de session absent'],[undefined,'']]){
    await t.p.evaluate(v=>{essai.session={mtls:v}},mtls);
    await t.dialog();await t.click('#apiSubmit');await t.ready();
    assert.equal(await t.text('#apiBadge'),'WAPT connecté');
    assert.equal(await t.seen('#apiState'),!!label);if(label)assert.equal(await t.text('#apiState'),label);
    assert.doesNotMatch(await t.p.getAttribute('#apiOpen','aria-label'),/local/);
    await t.dialog();assert.equal(await t.seen('#cnCert'),!!label);
    await t.click('#apiLogout');await t.ready();
    assert.deepEqual(await t.apart(),APART)
   }
   // Le relevé reste affiché, la session est perdue : l’en-tête ne se dit plus connecté.
   await t.dialog();await t.click('#apiSubmit');await t.ready();
   await t.p.evaluate(()=>window.dispatchEvent(new CustomEvent('wxStale',{detail:{stamp:'31/12/2026 08:00:00',reason:'Session expirée.'}})));
   assert.equal(await t.text('#apiBadge'),'Connexion WAPT');
   assert.match(await t.text('#apiState'),/^WAPT non connecté/);
   assert.doesNotMatch(await t.text('#apiAccount'),/Certificat|Kerberos/);
   await t.dialog();assert.deepEqual(await t.steps(),['Fait','Fait','En cours *']);
   await t.click('#apiSubmit');await t.ready();assert.equal(await t.text('#apiBadge'),'WAPT connecté');
   await t.p.close()
  }
  {
   // Une carte par réglage trouvé, avec son origine. L’ouverture n’envoie rien.
   const t=await open();await t.dialog();
   assert.equal(await t.text('#apiServer'),'https://alpha.exemple.invalid');
   assert.match(await t.text('#apiSource'),/^Profil WAPTEXT · CA réseau importée/);
   assert.equal(await t.text('#cnOrigin'),'Enregistré par WAPTEXT dans ce profil Windows.');
   assert.equal(await t.text('#cnMore'),'Autres réglages trouvés · 3');
   await t.click('#cnMore');assert.equal(await t.p.getAttribute('#cnMore','aria-expanded'),'true');
   const cards=(await t.p.locator('#cnFound .cn-card').allInnerTexts()).map(s=>s.replace(/\s+/g,' '));
   assert.equal(cards.length,3);
   assert.match(cards[0],/^Console WAPT https:\/\/alpha\.exemple\.invalid Fichier CA sur un partage Réglage de la console WAPT dans ce profil Windows\. Pas encore testé\. Tester la lecture Utiliser ce serveur$/);
   assert.match(cards[1],/^Agent WAPT https:\/\/beta\.exemple\.invalid Autorités Windows Client WAPT installé dans D:\\Outils divers\\WAPT, trouvé par le service Windows\. Ce réglage coupe la vérification HTTPS\. WAPTEXT la garde active\./);
   assert.match(cards[2],/^Configuration du poste https:\/\/gamma\.exemple\.invalid Fichier CA à choisir WAPTEXT-Master\.json, déposé sur ce PC/);
   assert.doesNotMatch(cards[2],/Utiliser ce serveur|Tester la lecture/);
   assert.match(await t.text('#cnFound'),/n’indiquent pas le même serveur\..*Client WAPT trouvé par le service Windows/);
   assert.deepEqual(await t.ops(),['Init','probe']);

   // Un test : un message, sans session ni secret. Il ne ressemble pas à une connexion.
   await t.click('#apiManual');await t.p.fill('#apiPass',SECRET);await t.p.fill('#apiOtp',CODE);
   await t.p.evaluate(()=>{essai.good={...essai.good,name:'beta.exemple.invalid',version:'',ms:31}});
   await t.click('#cnFound .cn-card:nth-of-type(2) button:has-text("Tester la lecture")');await t.ready();await t.still();
   assert.deepEqual(await t.sent('TestServer'),[{action:'Admin',target:'',op:'TestServer',server:'https://beta.exemple.invalid',certificate:''}]);
   assert.match(await t.text('#cnFound .cn-card:nth-of-type(2) .cn-test'),/^Test de lecture\. Le serveur WAPT répond et son certificat est accepté\. Aucune session n’est ouverte\. beta\.exemple\.invalid · Version – · Certificat accepté · HTTP 200 · 31 ms Dernier test à \d\d:\d\d\.$/);
   assert.equal(await t.p.locator('#cnFound .cn-test').count(),1);
   assert.equal(await t.p.locator('#cnTest .cn-test').count(),0);
   assert.equal(await t.p.getAttribute('#footer','data-kind'),'info');
   assert.equal(await t.text('#apiBadge'),'Connexion WAPT');assert.equal(await t.p.evaluate(()=>wxSource.current()),null);
   assert.deepEqual(await t.steps(),['Fait','Fait','En cours *']);assert(await t.seen('#apiSubmit'));
   assert.equal(await t.p.inputValue('#apiPass'),SECRET,'Le test a effacé la saisie');

   // Utiliser un réglage l’enregistre et relit le profil. La connexion attend un clic.
   await t.hold('probe');
   await t.click('#cnFound .cn-card:nth-of-type(2) button:has-text("Utiliser ce serveur")');
   await t.p.waitForFunction(()=>essai.held.list.length);
   assert.equal(await t.seen('#cnFound'),false,'Liste rouverte pendant la relecture du profil');
   await t.release();await t.still();
   assert.deepEqual(await t.sent('SetupTLS'),[{action:'Admin',target:'',op:'SetupTLS',server:'https://beta.exemple.invalid',certificate:''}]);
   assert.deepEqual(await t.sent('connect'),[]);
   assert.equal(await t.p.inputValue('#apiPass'),'');assert.equal(await t.p.inputValue('#apiOtp'),'');
   assert.equal(await t.seen('#cnFound'),false);

   // Fichier CA perdu : l’adresse est reprise, le fichier se choisit, rien n’est enregistré.
   await t.click('#cnMore');await t.click('#cnFound button:has-text("Choisir le fichier CA…")');await t.ready();
   assert.equal(await t.p.inputValue('#tlsServer'),'https://gamma.exemple.invalid');
   assert.equal(await t.p.inputValue('#tlsCert'),'C:\\Profil\\autorite.crt');
   assert.equal((await t.sent('Certificate')).length,1);assert.equal((await t.sent('SetupTLS')).length,1);
   await t.p.close()
  }
  {
   // Client WAPT absent : c’est dit, avec le chemin pour le choisir.
   const t=await open({found:{client:{state:'absent',text:'Aucun client WAPT trouvé sur ce PC. La connexion reste possible, mais les déploiements en ont besoin.'},notes:[],list:[]}});
   await t.dialog();
   assert.match(await t.text('#cnClient'),/^Aucun client WAPT trouvé sur ce PC\..*Choisir le client…$/);
   assert.equal(await t.text('#cnMore'),'Réglages trouvés sur ce PC');
   await t.click('#cnMore');assert.match(await t.text('#cnFound'),/^Aucun serveur trouvé sur ce PC\./);
   await t.click('#cnClient button');
   assert.equal(await t.seen('#apiDialog'),false);assert.equal(await t.p.getAttribute('body','data-page'),'ClientWapt');
   assert.deepEqual((await t.ops()).filter(op=>['TestServer','SetupTLS','connect'].includes(op)),[]);
   await t.p.close()
  }
  {
   // Premier lancement avec une configuration portable : les réglages trouvés d’abord.
   const missing={ok:false,data:null,error:'Aucun serveur détecté.',cause:'missing'};
   const t=await open({blank:true,next:{probe:missing}});
   await t.next('probe',missing);await t.dialog();
   assert.deepEqual(await t.steps(),['À vérifier *','À faire','À faire']);
   assert(await t.seen('#cnFound'));assert.equal(await t.focus(),'cnFound');
   assert.equal(await t.p.evaluate(()=>document.getElementById('apiDialog').scrollTop),0);
   assert.deepEqual(await t.actions(),['Indiquer l’adresse','Voir les réglages trouvés']);
   assert.equal(await t.text('#apiMsg'),'Aucun serveur détecté.');
   assert.deepEqual(await t.p.locator('#cnSteps .cn-title button').evaluateAll(l=>l.map(b=>b.disabled)),[false,true,true]);
   await t.click('#cnActions button');assert.equal(await t.focus(),'tlsServer');
   assert.deepEqual([...new Set(await t.ops())],['Init','probe']);
   await t.p.close()
  }
  {
   // Chaque refus a son étape, son explication et ses gestes. Rien ne repart seul.
   const t=await open(),at=n=>[1,2,3].map(i=>i===n?'À vérifier *':i<n?'Fait':'À faire');
   const after={
    'Saisir le code temporaire':[[],async()=>assert.equal(await t.focus(),'apiPass')],
    'Ressaisir le mot de passe':[[],async()=>assert.equal(await t.focus(),'apiPass')],
    'Utiliser un autre compte':[[],async()=>{assert.equal(await t.focus(),'apiUser');assert.equal(await t.p.inputValue('#apiUser'),'')}],
    'Utiliser un mot de passe':[[],async()=>{assert.equal(await t.p.getAttribute('#apiManual','aria-pressed'),'true');assert.deepEqual(await t.steps(),['Fait','Fait','En cours *'])}],
    'Corriger l’adresse':[[],async()=>assert.equal(await t.focus(),'tlsServer')],
    'Choisir le fichier CA…':[['Certificate'],async()=>assert.equal(await t.p.inputValue('#tlsCert'),'C:\\Profil\\autorite.crt')],
    'Voir les réglages trouvés':[[],async()=>assert(await t.seen('#cnFound'))],
    'Tester la lecture':[['TestServer'],async()=>assert.equal((await t.sent('TestServer')).at(-1).server,'https://alpha.exemple.invalid')],
    'Voir le diagnostic':[['LogsRead'],async()=>{assert.match(await t.p.inputValue('#logsText'),/denied 401/);assert(await t.reach('#logsText'),'Journal caché')}]
   };
   for(const [cause,issue,step,words,labels,password] of [
    ['otp','',3,/code temporaire/,['Saisir le code temporaire'],true],
    ['password','',3,/verrouiller le compte/,['Ressaisir le mot de passe'],true],
    ['denied','',3,/refuse ce compte/,['Utiliser un autre compte'],true],
    ['kerberos','',2,/session Windows/,['Utiliser un mot de passe','Tester la lecture']],
    ['tls','name',1,/ne correspond pas à cette adresse/,['Corriger l’adresse']],
    ['tls','date',1,/heure de Windows/,['Tester la lecture']],
    ['tls','issuer',1,/autorité de ce certificat/,['Choisir le fichier CA…','Voir les réglages trouvés']],
    ['tls','certificate',1,/certificat du serveur est refusé/,['Choisir le fichier CA…','Corriger l’adresse']],
    ['ca','',1,/fichier CA/,['Choisir le fichier CA…','Voir les réglages trouvés']],
    ['dns','',1,/ne trouve pas ce nom/,['Corriger l’adresse','Tester la lecture']],
    ['timeout','',1,/pas répondu à temps/,['Tester la lecture','Corriger l’adresse']],
    ['network','',1,/injoignable/,['Tester la lecture','Corriger l’adresse']],
    ['address','',1,/service WAPT/,['Corriger l’adresse','Voir les réglages trouvés']],
    ['server','',1,/pas disponible/,['Tester la lecture','Voir le diagnostic']],
    ['session','',3,/pas confirmé la session/,['Voir le diagnostic']],
    ['unreadable','',3,/incomplète/,['Voir le diagnostic']],
    ['profile','',1,/profil enregistré/,['Corriger l’adresse','Voir les réglages trouvés']],
    ['limited','',3,/trop de demandes.*n’indique pas de délai/,[]],
    // Cause inconnue, ou lecture arrêtée par le technicien : le message seul.
    [undefined,'',3,null,[]],['inventée','',3,null,[]]
   ])for(let i=0;i<Math.max(1,labels.length);i++){
    const name=[cause,issue,labels[i]].join(' ');
    await t.dialog();assert.equal(await t.seen('#apiHelp'),false,'Refus précédent encore affiché');
    await t.click(password?'#apiManual':'#apiSso');
    if(password){await t.p.fill('#apiUser','pilote');await t.p.fill('#apiPass',SECRET);await t.p.fill('#apiOtp',CODE)}
    const start=(await t.ops()).length;
    await t.refuse(cause,{issue});await t.still();
    assert.equal(await t.text('#apiMsg'),'Refus fictif '+cause+'.',name);
    assert.deepEqual(await t.steps(),words?at(step):['Fait','Fait','En cours *'],name);
    assert.deepEqual(await t.actions(),labels,name);assert.equal(await t.seen('#apiHelp'),!!words,name);
    if(words){assert.match(await t.text('#apiHelp'),words,name);assert.equal(await t.focus(),'apiHelp',name)}
    // Refus reçu : un seul envoi, aucune session, et le bouton attend le technicien.
    assert.deepEqual((await t.ops()).slice(start),['connect'],name);
    assert.equal(await t.text('#apiBadge'),'Connexion WAPT',name);assert.equal(await t.p.isEnabled('#apiSubmit'),true,name);
    assert.equal(await t.p.inputValue('#apiPass'),'',name);
    if(labels[i]){
     // Un geste prépare la suite. Aucun ne se connecte.
     const [sent,check]=after[labels[i]];
     await t.click('#cnActions button >> nth='+i);await t.ready();await t.still();
     assert.deepEqual((await t.ops()).slice(start+1),sent,name);await check()
    }
    await t.click('#closeApi')
   }
   await t.p.close()
  }
  {
   // Compte mémorisé : seul le code manque. Le geste va droit au code.
   const t=await open({manual:true,saved:'memorise'});await t.dialog();
   assert.equal(await t.text('#cnMode'),'Compte WAPT avec mot de passe.');assert.equal(await t.seen('#apiModeBar'),false);
   await t.next('connect',{ok:false,data:null,error:'Un code temporaire est requis.',cause:'otp'});
   await t.click('#apiSaved');await t.ready();await t.click('#cnActions button');
   assert.equal(await t.focus(),'apiOtp');
   await t.p.fill('#apiOtp',CODE);await t.p.keyboard.press('Enter');await t.ready();
   const [first,second]=await t.sent('connect');
   assert.deepEqual([first.saved,first.otp,second.saved,second.otp],[true,'',true,CODE]);
   assert.equal(await t.text('#apiBadge'),'WAPT connecté');
   await t.p.close()
  }
  {
   // Trop de demandes : le délai du serveur s’affiche et retient les envois.
   const t=await open({clock:true});await t.dialog();await t.click('#apiManual');
   await t.p.fill('#apiUser','pilote');await t.p.fill('#apiPass',SECRET);
   await t.refuse('limited',{retryAfter:95});
   assert.match(await t.text('#cnWait'),/^Nouvel essai possible dans 1 min [0-3]\d s\.$/);
   assert.equal(await t.p.isDisabled('#apiSubmit'),true);assert.equal(await t.p.isDisabled('#apiTest'),true);
   const before=await t.ops();
   await t.p.fill('#apiPass',SECRET);await t.p.press('#apiPass','Enter');await t.still();
   assert.deepEqual(await t.ops(),before);assert.equal(await t.p.inputValue('#apiPass'),SECRET,'Saisie effacée pendant l’attente');
   // Une autre adresse se teste pendant ce temps. Celle-ci attend.
   await t.click('#cnStep1 .cn-title button');assert.equal(await t.p.isDisabled('#tlsTest'),true);
   await t.p.fill('#tlsServer','beta.exemple.invalid');assert.equal(await t.p.isEnabled('#tlsTest'),true);
   assert.match(await t.text('#cnWait'),/^Nouvel essai possible/,'Attente dite terminée trop tôt');
   await t.click('#cnStep3 .cn-title button');assert.equal(await t.p.isDisabled('#apiSubmit'),true);
   await t.p.clock.fastForward(60000);assert.match(await t.text('#cnWait'),/dans \d+ s\.$/);
   assert.equal(await t.p.isDisabled('#apiSubmit'),true);
   await t.p.clock.fastForward(36000);
   assert.equal(await t.text('#cnWait'),'L’attente est terminée. Vous pouvez recommencer.');
   assert.equal(await t.p.isEnabled('#apiSubmit'),true);
   await t.p.clock.fastForward(600000);await t.ready();
   assert.deepEqual(await t.ops(),before,'Un essai est reparti sans clic');
   // Fermer la fenêtre n’efface pas l’attente.
   await t.p.fill('#apiPass',SECRET);await t.refuse('limited',{retryAfter:50});
   await t.click('#closeApi');await t.dialog();
   assert.equal(await t.p.isDisabled('#apiSubmit'),true);assert.match(await t.text('#apiHelp'),/^Nouvel essai possible dans \d+ s\.$/);
   await t.p.clock.fastForward(51000);
   assert.equal(await t.p.isEnabled('#apiSubmit'),true);assert.equal(await t.seen('#apiHelp'),false);
   await t.p.close()
  }
  {
   // Adresse saisie : testée avant d’être enregistrée, puis corrigée.
   const t=await open();await t.dialog();await t.click('#cnStep1 .cn-title button');
   assert.deepEqual(await t.steps(),['En cours *','À faire','À faire']);assert.equal(await t.focus(),'tlsServer');
   assert.equal(await t.seen('#apiTest'),false);
   await t.p.fill('#tlsServer','');await t.click('#tlsTest');
   assert.equal(await t.text('#apiMsg'),'Indiquez le nom DNS du serveur.');assert.deepEqual(await t.sent('TestServer'),[]);
   await t.p.fill('#tlsServer','delta.exemple.invalid');await t.click('#tlsDefault');
   await t.next('TestServer',{data:{name:'delta.exemple.invalid',version:'',certificate:'unknown',status:null,cause:'dns',issue:'',retryAfter:null,failed:true,ms:9,message:'Test de lecture. Windows ne trouve pas ce nom.'}});
   await t.click('#tlsTest');await t.ready();
   assert.deepEqual(await t.sent('TestServer'),[{action:'Admin',target:'',op:'TestServer',server:'https://delta.exemple.invalid',certificate:''}]);
   assert.match(await t.text('#cnTyped'),/^Adresse saisie https:\/\/delta\.exemple\.invalid Autorités Windows Test de lecture\. Windows ne trouve pas ce nom\. delta\.exemple\.invalid · Version – · Certificat non reçu · Aucune réponse HTTP · 9 ms/);
   assert.deepEqual(await t.steps(),['À vérifier *','À faire','À faire']);
   assert.deepEqual(await t.actions(),['Corriger l’adresse','Tester la lecture']);
   assert.equal(await t.p.getAttribute('#footer','data-kind'),'warn');
   // Le geste reteste l’adresse saisie, pas celle du profil.
   await t.click('#cnActions button:has-text("Tester la lecture")');await t.ready();
   assert.deepEqual((await t.sent('TestServer')).map(v=>v.server),Array(2).fill('https://delta.exemple.invalid'));
   assert.deepEqual(await t.steps(),['En cours *','À faire','À faire']);assert.deepEqual(await t.actions(),[]);
   assert.equal(await t.focus(),'tlsTest','Le geste a disparu avec le focus');
   // Corriger l’adresse retire l’ancien refus et l’ancienne carte.
   await t.next('TestServer',{data:{name:'delta.exemple.invalid',version:'',certificate:'refused',status:null,cause:'tls',issue:'name',retryAfter:null,failed:true,ms:9,message:'Test de lecture. Le certificat ne correspond pas à ce serveur.'}});
   await t.click('#tlsTest');await t.ready();assert.match(await t.text('#cnTyped'),/Certificat refusé/);
   await t.p.fill('#tlsServer','https://epsilon.exemple.invalid');
   assert.deepEqual(await t.actions(),[]);assert.equal(await t.text('#cnTyped'),'');
   // Un test limité vise le serveur, pas le compte. L’attente s’affiche ici aussi.
   await t.next('TestServer',{data:{name:'epsilon.exemple.invalid',version:'',certificate:'accepted',status:429,cause:'limited',issue:'',retryAfter:300,failed:true,ms:9,message:'Test de lecture. Le serveur limite les demandes (HTTP 429).'}});
   await t.click('#tlsTest');await t.ready();
   assert.deepEqual(await t.steps(),['À vérifier *','À faire','À faire']);assert.equal(await t.p.isDisabled('#tlsTest'),true);
   assert.match(await t.text('#apiHelp'),/^Le serveur reçoit trop de demandes\. Nouvel essai possible dans \d min \d\d s\.$/);
   await t.p.fill('#tlsServer','https://zeta.exemple.invalid');assert.equal(await t.p.isEnabled('#tlsTest'),true);
   assert.equal(await t.seen('#apiHelp'),false);
   // Rust peut refuser le test lui-même. Le motif reste sur la carte.
   await t.next('TestServer',{ok:false,data:null,error:'Choisissez de nouveau le fichier CA.'});
   await t.click('#tlsTest');await t.ready();
   assert.match(await t.text('#cnTyped'),/Choisissez de nouveau le fichier CA\. Dernier test à/);
   assert.deepEqual((await t.ops()).filter(op=>['SetupTLS','connect'].includes(op)),[]);
   await t.p.close()
  }
  {
   // Un test réussi n’efface que les refus d’adresse ou de certificat.
   const t=await open();await t.dialog();
   await t.refuse('tls',{issue:'date'});await t.click('#apiTest');await t.ready();
   assert.deepEqual(await t.steps(),['Fait','Fait','En cours *']);assert.doesNotMatch(await t.text('#apiMsg'),/Refus fictif/);
   assert.match(await t.text('#cnTest'),/^Test de lecture\..*Version 2\.7\.0\.19718 · Certificat accepté · HTTP 200 · 84 ms/);
   await t.refuse('kerberos');await t.click('#apiTest');await t.ready();
   assert.deepEqual(await t.steps(),['Fait','À vérifier *','À faire']);assert.equal(await t.text('#apiMsg'),'Refus fictif kerberos.');
   // Pendant un test, Entrée ne part pas et n’efface pas le mot de passe.
   await t.click('#apiManual');await t.hold('TestServer');
   const before=(await t.ops()).length;
   await t.click('#apiTest');assert.equal(await t.text('#cnTest'),'Test de lecture en cours…');
   assert.equal(await t.p.isDisabled('#apiSubmit'),true);
   await t.p.fill('#apiPass',SECRET);await t.p.press('#apiPass','Enter');await t.click('#apiTest');await t.release();
   assert.deepEqual((await t.ops()).slice(before),['TestServer']);
   assert.equal(await t.p.inputValue('#apiPass'),SECRET);assert.equal(await t.p.isEnabled('#apiSubmit'),true);
   // Même règle pendant une autre lecture, ici le diagnostic.
   await t.hold('LogsRead');await t.click('#logPane summary');await t.click('#logRead');await t.click('#apiSubmit');await t.release();
   assert.equal(await t.p.inputValue('#apiPass'),SECRET,'Mot de passe effacé sans envoi');assert.equal((await t.sent('connect')).length,2);
   // Écran masqué : les secrets saisis disparaissent.
   await t.p.fill('#apiOtp',CODE);await t.p.evaluate(()=>window.dispatchEvent(new Event('wxMask')));
   assert.equal(await t.p.inputValue('#apiPass'),'');assert.equal(await t.p.inputValue('#apiOtp'),'');
   await t.p.close()
  }
  {
   // Revenir en arrière, puis avancer. Aucun message n’est envoyé.
   const t=await open();await t.dialog();const before=await t.ops();
   await t.click('#cnStep2 .cn-title button');
   assert.deepEqual(await t.steps(),['Fait','En cours *','À faire']);assert.equal(await t.focus(),'apiSso');
   await t.click('#cnStep1 .cn-title button');
   assert.deepEqual(await t.steps(),['En cours *','À faire','À faire']);assert(await t.seen('#tlsServer'));
   assert.equal(await t.seen('#apiModeBar'),false);assert.equal(await t.seen('#apiSubmit'),false);
   await t.click('#cnStep2 .cn-title button');await t.still();
   assert.deepEqual(await t.steps(),['Fait','En cours *','À faire']);assert.equal(await t.seen('#tlsServer'),false);
   await t.click('#apiManual');assert.deepEqual(await t.steps(),['Fait','Fait','En cours *']);
   await t.click('#cnStep2 .cn-title button');await t.click('#apiPass');
   assert.deepEqual(await t.steps(),['Fait','Fait','En cours *']);
   await t.click('#cnStep3 .cn-title button');assert.equal(await t.focus(),'apiUser');
   assert.deepEqual(await t.ops(),before);
   await t.p.close()
  }
  {
   // Fonctions coupées : ni bouton, ni carte, ni envoi.
   const t=await open({disabled:['serverTest','serverList']});await t.dialog();
   for(const id of ['#apiTest','#cnMore','#cnOrigin','#cnFound'])assert.equal(await t.seen(id),false,id);
   await t.refuse('dns');assert.deepEqual(await t.actions(),['Corriger l’adresse']);
   await t.refuse('address');assert.deepEqual(await t.actions(),['Corriger l’adresse']);
   assert.equal(await t.p.evaluate(()=>wxAdmin.call('TestServer',{server:'https://alpha.exemple.invalid'})),false);
   assert.deepEqual(await t.sent('TestServer'),[]);
   await t.p.close();
   const only=await open({disabled:['serverTest']});await only.dialog();await only.click('#cnMore');
   assert.equal(await only.p.locator('#cnFound button:has-text("Tester la lecture")').count(),0);
   assert.doesNotMatch(await only.text('#cnFound'),/Pas encore testé/);assert.match(await only.text('#cnFound'),/Utiliser ce serveur/);
   await only.p.close()
  }
  {
   // Réponses sans cause ni liste : le message habituel suffit.
   const t=await open({old:true});await t.dialog();
   assert.equal(await t.seen('#cnMore'),false);assert.equal(await t.seen('#cnOrigin'),false);
   await t.refuse(undefined);assert.equal(await t.text('#apiMsg'),'Refus fictif undefined.');assert.deepEqual(await t.actions(),[]);
   // Une autre lecture WAPT peut porter une cause. Ce n’est pas un refus de connexion.
   for(const r of [{action:'Api',rid:7},{action:'Api',op:'hosts'},{action:'Admin'}])await t.p.evaluate(v=>essai.deliver({ok:false,data:null,error:'HTTP 403',cause:'denied',retryAfter:30,...v}),r);
   assert.equal(await t.seen('#apiHelp'),false);assert.equal(await t.p.isEnabled('#apiSubmit'),true);
   assert.deepEqual(await t.steps(),['Fait','Fait','En cours *']);
   await t.p.close()
  }
  {
   // Petite fenêtre, thème sombre, échelle de 150 % : le geste reste lisible et atteignable.
   for(const [theme,width,height] of [['light',1366,768],['dark',1366,768],['light',910,512],['dark',390,720]]){
    const name=theme+' '+width,t=await open({theme,size:{width,height}});
    await t.dialog();await t.click('#cnMore');
    const fits=()=>t.p.evaluate(()=>{const d=document.getElementById('apiDialog');return d.scrollWidth<=d.clientWidth&&document.documentElement.scrollWidth<=innerWidth});
    assert(await fits(),'Débordement '+name);await t.click('#cnMore');
    await t.click('#apiManual');await t.p.fill('#apiPass',SECRET);
    await t.refuse('kerberos');
    assert(await t.reach('#cnActions button'),'Geste caché '+name);assert(await fits(),'Débordement '+name);
    await t.click('#apiSso');await t.click('#apiTest');await t.ready();
    const pale=await t.p.evaluate(()=>{
     const light=c=>{const v=c.map(n=>{n/=255;return n<=.04045?n/12.92:((n+.055)/1.055)**2.4});return .2126*v[0]+.7152*v[1]+.0722*v[2]};
     const parts=c=>c.match(/[\d.]+/g).map(Number);
     return [...document.querySelectorAll('#cnSteps .cn-title button,#cnSteps small,#cnTest span')].filter(n=>n.offsetParent&&n.textContent).map(n=>{
      let bg=n;while(bg&&(parts(getComputedStyle(bg).backgroundColor)[3]??1)<1)bg=bg.parentElement;
      const a=light(parts(getComputedStyle(n).color).slice(0,3)),b=light(parts(getComputedStyle(bg).backgroundColor).slice(0,3));
      return [n.textContent,(Math.max(a,b)+.05)/(Math.min(a,b)+.05)]
     }).filter(([,ratio])=>ratio<4.5)
    });
    assert.deepEqual(pale,[],'Contraste '+name);
    await t.p.close()
   }
  }
  assert.deepEqual(faults,[]);
  console.log('Connexion en trois étapes OK.')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
