'use strict';
// WebView simulée. La session Windows locale et tous les comptes sont fictifs.
// Jamais de réseau, d'ouverture d'un partage ou de commande de service réelle.
const goToPage=require('./navigation');
const assert=require('node:assert/strict');
const path=require('node:path');
const fs=require('node:fs');
const {chromium}=require('playwright');

function bridge({remote,local,user,secret,savedId}){
 const subscribers=[];
 const server='https://wapt.example.invalid',windowsUser='session-fictive';
 const windowsToken={user:windowsUser,elevated:false,localAdmin:true,adminEnabled:false,bookUnreadable:false,commonBlocked:false};
 let active='',accounts=[],refuseOnce=true;
 window.interactions=[];window.unexpected=[];
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(type,fn){if(type==='message')subscribers.push(fn)},
  postMessage(v){
   const {action,target}=v,account=['SessionAccount','SaveAccount'].includes(action);
   const send=(data={},error='')=>setTimeout(()=>{
    if(['Init','UseAccount','SaveAccount','SessionAccount'].includes(action)&&!error){
     data.windowsToken=window.fixtureToken||windowsToken
    }
    for(const fn of subscribers)fn({data:{action,data,ok:!error,error}})
   },25);
   const invalid=message=>{window.unexpected.push(message);return send({},message)};
   // Question préalable, sans identifiant : ce qu’un changement de compte abandonnerait.
   if(v.preview){
    if('password' in v||'user' in v)return invalid('Secret dans un aperçu');
    return send(action==='DeleteAccount'?{waiting:window.waiting||[],...window.impact}:{waiting:window.waiting||[]})
   }
   if(JSON.stringify(v.abandon)!==(window.waiting?JSON.stringify(window.waiting):undefined)&&['UseAccount','SaveAccount','SessionAccount','DeleteAccount'].includes(action))return invalid('Aperçus en attente non annoncés');
   window.lastAsk=v.password?null:v;
   // Seuls le nom de commande et les résultats des contrôles sont conservés.
   window.interactions.push(action);
   if(!account&&('password' in v||JSON.stringify(v).includes(secret)))return invalid('Secret dans une commande ordinaire');
   if(action==='Init')return send({api:true,connection:{server,windowsUser},page:'Partage',accounts,active,local,target:remote,engine:'Simulation',ip:''});
   if(action==='Api'&&v.op==='probe')return send({server,windowsUser});
   if(action==='Api'&&['connect','hosts'].includes(v.op)){
    const sessionAcl=window.noAcl?undefined:{rows:[
     {name:'Consultation du parc',status:'Autorisé',scope:'Sans restriction déclarée'},
     {name:'Rapports <exemple>',status:'Restreint',scope:'Périmètres déclarés · 2'},
     {name:'Administration',status:'Non accordé',scope:'Aucun'}],
     warning:'Lecture partielle. Données de la connexion.'};
    return send({user:'compte-wapt',server,hosts:[],revision:3,method:'kerberos',writable:true,sessionAcl})
   }
   if(action==='ApiLogout')return send();
   if(action==='Share'||action==='Service'){
    if(target!==remote||'user' in v||'label' in v||'id' in v)return invalid('Cible ou identité incorrecte');
    if(!active)return send({},action==='Share'?'Partage SMB inaccessible. Vérifiez le réseau et vos droits.':'Accès WMI refusé. Vérifiez le compte et ses droits.');
    return send(action==='Share'?{message:'Ouverture simulée.'}:{state:'Running',mode:'Auto',path:'C:\\WXDEMOAPP\\wapt\\waptservice.exe'})
   }
   if(account){
    if(v.user!==user||v.password!==secret)return invalid('Saisie incorrectement transmise');
    if(action==='SessionAccount'){
     if(v.isDefault||v.id)return invalid('Enregistrement temporaire incorrect');
     if(refuseOnce){refuseOnce=false;return send({},'Compte de test refusé.')}
     active='session'
    }else{
     if(v.id!==''||v.isDefault!==true||v.label!==user)return invalid('Profil sauvegardé incorrect');
     active=savedId;accounts=[{id:savedId,user,label:user,default:true}]
    }
    return send({accounts,active})
   }
   if(action==='UseAccount'){
    if(v.scope==='directory'){
     if(v.id!==savedId)return invalid('Compte dédié inattendu');
     accounts[0].scopes=['directory'];return send({accounts,active})
    }
    if(v.id!==''){
     if(!accounts.some(a=>a.id===v.id))return invalid('Profil absent');
     if(window.expectDefault&&v.makeDefault!==true)return invalid('Défaut non transmis')
    }else if(v.makeDefault===true)return invalid('Session Windows enregistrée sans demande');
    active=v.id;return send({accounts,active})
   }
   return invalid('Commande inattendue '+action)
  }
 };
}
(async()=>{
 const options={remote:'pc-demo-13.wxdemo.local',local:'PC-LOCAL',user:'DEMO\\Assistance',
  savedId:'0123456789abcdef0123456789abcdef',secret:'Test hors ligne '+require('node:crypto').randomUUID()};
 const html=fs.readFileSync(path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1366,height:840},locale:'fr-FR'});
  const faults=[];
  page.setDefaultTimeout(5000);
  page.on('pageerror',error=>faults.push(error.message.includes(options.secret)?'Secret dans une erreur':error.message));
  page.on('console',message=>{if(message.text().includes(options.secret))faults.push('Secret dans la console')});
  await page.addInitScript(bridge,options);
  const url='https://waptext.invalid/index.html';
  await page.route('**/*',r=>{
   if(r.request().url()===url)return r.fulfill({contentType:'text/html; charset=utf-8',body:html});
   faults.push('Accès réseau inattendu');return r.abort()
  });
  const click=selector=>page.locator(selector).click();
  const ready=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  const calls=()=>page.evaluate(()=>window.interactions.slice());
  const submit=async(selector,action)=>{
   const n=(await calls()).length;
   await click(selector);await ready();
   assert.deepEqual(await page.evaluate(()=>window.unexpected),[]);
   assert.deepEqual((await calls()).slice(n),[action],'Une seule commande explicite pour '+selector)
  };
  const clean=async()=>{
   await page.waitForFunction(()=>!document.getElementById('accessPassword')?.value);
   const leaked=await page.evaluate(secret=>{
    const stores=[localStorage,sessionStorage].map(s=>JSON.stringify(s));
    return [document.body.innerText,document.body.innerHTML,...stores,...Array.from(document.querySelectorAll('input,textarea'),n=>n.value)].some(s=>s.includes(secret))
   },options.secret);
   assert(!leaked,'Le secret ne doit pas rester dans le DOM ou les préférences WebView');
   assert.deepEqual(faults,[])
  };
  const login=async()=>{
   await click('#accessLogin');
   assert(await page.isVisible('#accessDialog'));
   assert.equal(await page.getAttribute('#accessPassword','type'),'password');
   assert(!await page.isChecked('#accessRemember'),'La mémorisation nécessite une action explicite');
   await clean();
   await page.fill('#accessUser',options.user);
   await page.fill('#accessPassword',options.secret)
  };
  const refused=async action=>{
   await submit('[data-job="'+action+'"]',action);
   assert(await page.isVisible('#accessError'));
   assert.match(await page.textContent('#accessError'),/accès|refus|SMB|droit/i);
   assert(await page.isVisible('#accessLogin'));await clean()
  };
  const navigate=id=>goToPage(page,id);
  await page.goto(url);await page.waitForFunction(()=>window.interactions.includes('Init'));await ready();
  assert.equal(await page.inputValue('#target'),options.remote);
  assert.equal(await page.textContent('#active'),'Session Windows');
  await click('#accessRights');
  assert(await page.isVisible('#Compte #accessPrivileges'));
  assert(await page.locator('#accessUsage-remote[open] summary').evaluate(n=>n===document.activeElement));
  assert.match(await page.textContent('#accessPrivileges'),/session-fictive/);
  for(const [fact,value] of [['elevated','Non élevée'],['localAdmin','Présent'],['adminEnabled','Non']]){
   assert.equal(await page.textContent('#accessPrivileges [data-fact='+fact+'] strong'),value)
  }
  assert(await page.isHidden('#accessWaptRights'));
  await page.keyboard.press('Alt+ArrowLeft');await ready();
  assert.deepEqual(await calls(),['Init']);
  await refused('Share');
  await login();await page.keyboard.press('Escape');
  await page.waitForSelector('#accessDialog',{state:'hidden'});await clean();
  assert.deepEqual(await calls(),['Init','Share'],'Annuler ne transmet aucun identifiant');
  await navigate('Service');await refused('Service');
  await login();await submit('#accessSubmit','SessionAccount');await clean();
  assert.equal(await page.textContent('#active'),'Session Windows');
  assert(await page.isVisible('#accessDialog'));
  assert(await page.isVisible('#accessIssue'));
  assert.match(await page.textContent('#accessIssue'),/refus/i);
  await page.fill('#accessUser',options.user);await page.fill('#accessPassword',options.secret);
  await submit('#accessSubmit','SessionAccount');await clean();
  assert(await page.isHidden('#accessDialog'));
  assert.match(await page.textContent('#active'),/temporaire|assistance/i);
  assert.match(await page.textContent('#accessUsage-remote summary'),/Compte temporaire.*Assistance.*Droits non vérifiés/);
  assert(!(await page.textContent('#accessPrivileges')).includes(options.user));
  await submit('[data-job=Service]','Service');assert.equal(await page.textContent('#serviceState'),'Running');
  await navigate('Partage');await submit('[data-job=Share]','Share');
  await login();await page.check('#accessRemember');
  await submit('#accessSubmit','SaveAccount');await clean();
  assert.equal(await page.textContent('#active'),options.user);
  // Le carnet conserve son profil, même si on tente par erreur de le recréer.
  await login();await page.check('#accessRemember');await click('#accessSubmit');
  assert(await page.isVisible('#accessIssue'));
  assert.match(await page.textContent('#accessIssue'),/déjà enregistré/i);await clean();
  await click('#accessCancel');await page.waitForSelector('#accessDialog',{state:'hidden'});await clean();
  await navigate('Service');assert.equal(await page.inputValue('#accessSelect'),options.savedId);
  await page.selectOption('#accessSelect','');await submit('#accessUse','UseAccount');
  assert.equal(await page.textContent('#active'),'Session Windows');
  await navigate('Partage');assert.equal(await page.inputValue('#accessSelect'),'');
  await page.selectOption('#accessSelect',options.savedId);
  assert(!await page.isChecked('#accessDefault'));
  await page.check('#accessDefault');await page.evaluate(()=>{window.expectDefault=true});
  await submit('#accessUse','UseAccount');await clean();
  assert.equal(await page.textContent('#active'),options.user);
  await navigate('Service');await submit('[data-job=Service]','Service');
  await page.fill('#target',options.local+'.wxdemo.local');
  for(const section of ['Service','Partage']){
   await navigate(section);
   assert(await page.isHidden('#accessLogin'));
   assert(await page.isHidden('#accessSelect'));
   assert(await page.isHidden('#accessUse'));
   assert(await page.isHidden('#accessError'))
  }
  await clean();
  assert.deepEqual(await calls(),['Init','Share','Service','SessionAccount','SessionAccount','Service','Share','SaveAccount','UseAccount','UseAccount','Service'],
   'Aucune relance automatique ou modification du service');
  await navigate('Compte');
  await page.evaluate(()=>window.fixtureToken={user:'session-fictive',localAdmin:null,adminEnabled:null,elevated:null,commonBlocked:true});
  await page.selectOption('#accessFor-directory',options.savedId);await submit('#accessApply-directory','UseAccount');
  assert.equal(await page.locator('#accessPrivileges strong').filter({hasText:'Indéterminé'}).count(),3);
  assert.match(await page.textContent('#accessUsage-directory summary'),/Compte dédié.*Assistance.*Droits non vérifiés/);
  assert.match(await page.textContent('#accessUsage-laps summary'),/indisponible/);
  await submit('#manageApi','Api');await submit('#apiSubmit','Api');
  assert.match(await page.textContent('#apiAccount'),/compte-wapt/);
  const before=await calls();
  await click('#accessWaptRights summary');
  assert.equal(await page.locator('#accessWaptRights .ac-item').count(),3);
  assert.match(await page.innerText('#accessWaptRights'),/Lecture partielle/);
  assert.match(await page.innerText('#accessWaptRights'),/Rapports <exemple>/);
  assert.equal(await page.locator('#accessWaptRights exemple').count(),0);
  assert.equal(await page.locator('#accessWaptRights .ac-item').filter({hasText:'Administration'}).locator('.tag').textContent(),'Non accordé');
  assert.deepEqual(await calls(),before,'Aucun accès supplémentaire pour lire les droits déjà disponibles');
  await page.evaluate(()=>{window.noAcl=true;wxSource.hosts(()=>{},true)});await ready();
  assert.equal(await page.locator('#accessWaptRights .ac-item').count(),0);
  assert.match(await page.textContent('#accessWaptRights summary'),/non déterminés/);
  // Comptes : deux cartes, puis « Qui fait quoi ».
  await page.evaluate(()=>show('Compte'));
  assert.deepEqual(await page.locator('#Compte .card h2').evaluateAll(l=>l.slice(0,3).map(n=>n.textContent)),['Serveur WAPT','Usages Windows d’assistance','Qui fait quoi']);
  const who=()=>page.locator('#accessWho tbody tr').evaluateAll(l=>l.map(r=>[...r.cells].map(c=>c.textContent)));
  let table=await who();
  assert.deepEqual(table.map(r=>r[0]),['Serveur WAPT','Postes distants','Annuaire','Windows LAPS','WAPTEXT sur ce PC']);
  assert.deepEqual(table[0].slice(1,4),['compte-wapt','Session WAPT','Aucun connu']);
  const usages=()=>page.locator('#accessScopes [data-usage]').evaluateAll(l=>l.map(n=>n.textContent));
  assert((await usages()).every(x=>['Par défaut','Dédié','–'].includes(x)));
  // Une vérification de mot de passe se date, puis tombe dès qu’un usage change.
  const profil=await page.evaluate(()=>accounts[0].id);
  await page.evaluate(id=>{const windowsToken={user:'local',elevated:false};wxAccess.result('TestAccount',{ok:true,data:{windowsToken}},{context:{profile:id}});active=id;wxAccess.profiles()},profil);
  assert.match((await who())[1][4],/^Lu à/);
  await page.evaluate(()=>wxAccess.result('UseAccount',{ok:true,data:{}},{context:{preview:true}}));await page.evaluate(()=>wxAccess.profiles());
  assert.match((await who())[1][4],/^Lu à/,'un aperçu n’efface rien');
  await page.evaluate(()=>{wxAccess.result('UseAccount',{ok:true,data:{}},{context:{}});wxAccess.profiles()});
  assert.equal((await who())[1][4],'–');
  // Aperçus en attente : annuler ne change rien, accepter les renvoie par type.
  await page.evaluate(()=>{window.waiting=['Déploiement à confirmer','Déplacement d’un poste']});
  let count=(await calls()).length;
  await page.click('#windowsProfile');await page.waitForSelector('#confirmDialog[open]');
  assert.match(await page.textContent('#confirmFacts'),/Abandonner : Déploiement à confirmer\..*Abandonner : Déplacement d’un poste\./s);
  await page.click('#cancelConfirm');await ready();assert.equal((await calls()).length,count,'annuler n’envoie rien');
  await page.click('#windowsProfile');await page.waitForSelector('#confirmDialog[open]');await page.check('#confirmReviewed');await page.click('#approve');
  await page.waitForFunction(n=>window.interactions.length>n,count);await ready();
  assert.deepEqual(await page.evaluate(()=>[lastAsk.action,lastAsk.abandon]),['UseAccount',['Déploiement à confirmer','Déplacement d’un poste']]);
  await page.evaluate(()=>{delete window.waiting;window.impact={default:true,seal:'empreinte',usages:[{name:'Annuaire',kind:'Compte dédié',next:'Session Windows · local'}]}});
  count=(await calls()).length;
  await page.locator('#profiles').getByRole('button',{name:'Supprimer'}).first().click();await page.waitForSelector('#confirmDialog[open]');
  assert.match(await page.textContent('#confirmFacts'),/Annuaire : compte dédié retiré\. Remplacé par : Session Windows · local\..*Plus aucun profil par défaut/s);
  await page.click('#cancelConfirm');await ready();assert.equal((await calls()).length,count);
  await click('#manageApi');await submit('#apiLogout','ApiLogout');
  assert.equal(await page.textContent('#accessWaptRights'),'');
  assert(!(await page.textContent('#apiAccount')).includes('compte-wapt'));
  await clean();
  console.log('Accès distant simulé. Refus SMB et service, annulation et erreur, session temporaire puis profil enregistré, bascule Windows, contrôle local, absence de fuite et de relance automatique.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
