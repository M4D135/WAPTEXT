'use strict';
// WebView isolée, carnet fictif en mémoire. Aucun accès à Windows ou à WAPT.
const goToPage=require('./navigation');
const assert=require('node:assert/strict');
const path=require('node:path');
const fs=require('node:fs');
const {chromium}=require('playwright');

function bridge({common,remote,directory,laps,secret,target}){
 const subscribers=[];
 const accounts=structuredClone([common,directory,laps]);
 window.calls=[];window.errors=[];
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(type,fn){if(type==='message')subscribers.push(fn)},
  postMessage(v){
   const {action,scope,id}=v;
   const reply=(data={},error='')=>{
    const packet=structuredClone({action,data,ok:!error,error});
    setTimeout(()=>subscribers.forEach(fn=>fn({data:packet})),15)
   };
   const reject=reason=>{window.errors.push(reason);reply({},reason)};
   const profiles=()=>({active:common.id,accounts});
   // Ne jamais recopier l’objet de commande ou le mot de passe dans le journal.
   // L’aperçu vérifie les abandons avant de lire le mot de passe, sans affecter de compte.
   if(v.preview===true){
    if(!['SaveAccount','UseAccount'].includes(action)||'password' in v||JSON.stringify(v).includes(secret))
     return reject('Aperçu de compte inattendu');
    window.calls.push(action+' · aperçu');
    return reply({waiting:[]})
   }
   window.calls.push(action);
   if(action!=='SaveAccount'&&('password' in v||JSON.stringify(v).includes(secret)))return reject('Secret dans une commande ordinaire');
   if(action==='Init')return reply({...profiles(),api:false,page:'Partage',local:'PC-LOCAL',target});
   if(!['remote','directory','laps'].includes(scope))return reject('Commande imprévue ou sans usage');
   if(action==='SaveAccount'){
    if(scope!=='remote'||id!==''||v.isDefault!==false||v.makeDefault||v.label!==remote.user||
       v.user!==remote.user||v.password!==secret)return reject('Création de profil dédié incorrecte');
    accounts.push(structuredClone(remote))
   }else if(action==='UseAccount'){
    if(v.makeDefault||v.isDefault||'user' in v||'label' in v)return reject('Changement du compte commun inattendu');
    if(id!==''&&!accounts.some(a=>a.id===id))return reject('Affectation à un profil absent')
   }else return reject('Aucune action opérationnelle n’est prévue');
   for(const a of accounts){
    a.scopes=a.scopes.filter(s=>s!==scope);
    if(a.id===(action==='SaveAccount'?remote.id:id))a.scopes.push(scope)
   }
   reply(profiles())
  }
 };
}
(async()=>{
 const account=(n,label,name)=>({id:String(n).repeat(32),label,user:'DEMO\\'+name,default:n===1,scopes:[]});
 const common=account(1,'Assistance générale','Assistance');
 const directory=account(2,'Gestion du domaine','Annuaire');
 const laps=account(3,'Support de proximité','SupportLaps');
 const remote=account(4,'DEMO\\Postes','Postes');
 const secret='Essai hors ligne '+require('node:crypto').randomUUID();
 const target='pc-es-0002.wxdemo.local';
 const html=fs.readFileSync(path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1440,height:1080},locale:'fr-FR'});
  const faults=[];
  page.setDefaultTimeout(5000);
  page.on('pageerror',err=>faults.push(err.message.includes(secret)?'Secret dans une erreur':err.message));
  page.on('console',message=>{if(message.text().includes(secret))faults.push('Secret dans la console')});
  await page.addInitScript(bridge,{common,remote,directory,laps,secret,target});
  const url='https://waptext.invalid/index.html';
  await page.route('**/*',r=>{
   if(r.request().url()===url)return r.fulfill({contentType:'text/html; charset=utf-8',body:html});
   faults.push('Requête imprévue');return r.abort()
  });
  const click=selector=>page.locator(selector).click();
  const go=id=>goToPage(page,id);
  const ready=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  const clean=async()=>{
   const leaked=await page.evaluate(secret=>[
    document.body.innerHTML,document.body.innerText,JSON.stringify(localStorage),JSON.stringify(sessionStorage),
    ...Array.from(document.querySelectorAll('input,textarea'),n=>n.value)
   ].some(s=>s.includes(secret)),secret);
   assert(!leaked,'Le mot de passe doit disparaître des contrôles et ne jamais figurer dans le DOM ou les préférences');
   assert.deepEqual(await page.evaluate(()=>window.errors),[]);
   assert.deepEqual(faults,[])
  };
  const expected=['Init'];
  const command=async(button,action)=>{
   await click(button);await ready();expected.push(action+' · aperçu',action);
   await clean();
   assert.deepEqual(await page.evaluate(()=>window.calls),expected);
   assert.equal(await page.textContent('#active'),common.label,'Le compte commun est inchangé')
  };
  const check=async (id,account)=>{
   await go(id);if(id==='Parc')await click('#viewWindows');
   assert(await page.isVisible('#accessBar'),'Barre Windows sur '+id);
   assert.equal(await page.textContent('#accessBar h3'),account.user,'Identité affichée sur '+id);
   assert.equal(await page.inputValue('#accessSelect'),account.id,'Sélection effective sur '+id);
   assert.equal((await page.textContent('#accessBar .ac-hint')).includes('dédié'),account!==common);
   assert.equal(await page.textContent('#active'),common.label);
   if(account!==common)assert(await page.isHidden('#accessDefault'))
  };
  const assign=async (scope,id)=>{
   const pick='#accessFor-'+scope,apply='#accessApply-'+scope;
   assert(await page.isDisabled(apply));
   await page.selectOption(pick,id);
   assert(await page.isEnabled(apply));
   await command(apply,'UseAccount');
   assert.equal(await page.inputValue(pick),id);
   assert(await page.isDisabled(apply))
  };
  await page.goto(url);await page.waitForFunction(()=>window.calls.includes('Init'));await ready();
  await check('Partage',common);await click('#accessLogin');
  assert(await page.isHidden('#accessUsage'));assert(!await page.isChecked('#accessRemember'));
  await page.check('#accessRemember');
  assert(await page.isVisible('#accessUsage'));
  assert.equal(await page.inputValue('#accessUsage'),'');
  await page.selectOption('#accessUsage','remote');
  await page.fill('#accessUser',remote.user);await page.fill('#accessPassword',secret);
  await command('#accessSubmit','SaveAccount');
  assert(await page.isHidden('#accessDialog'));
  // La boîte de connexion est partagée. Une annulation sur la page ayant
  // un profil dédié ne doit pas bloquer l'accès temporaire sur une autre.
  await check('Service',remote);await click('#accessLogin');
  assert(await page.isDisabled('#accessSubmit'));await click('#accessCancel');
  await check('Laps',common);await click('#accessLogin');
  assert(await page.isEnabled('#accessSubmit'),'La connexion temporaire reste accessible');
  await click('#accessCancel');await check('Ou',common);
  await click('#accessProfiles');
  assert.equal(await page.locator('#accessScopes select').count(),3);
  assert.equal(await page.inputValue('#accessFor-remote'),remote.id);
  for(const scope of ['directory','laps'])assert.equal(await page.inputValue('#accessFor-'+scope),'');
  // Une affectation multiple reste en place lorsqu'un seul usage est réattribué.
  await assign('directory',directory.id);await assign('laps',laps.id);await assign('remote',directory.id);
  await check('Cache',directory);await check('Renommer',directory);await check('Laps',laps);
  await go('Compte');await assign('remote',remote.id);
  assert.equal(await page.inputValue('#accessFor-directory'),directory.id);
  assert.equal(await page.inputValue('#accessFor-laps'),laps.id);
  assert.equal(await page.locator('#profiles .profile.selected h2').innerText(),common.label);
  await clean();
  if(process.env.WX_SCREENS){
   await page.evaluate(()=>{document.querySelector('#main').scrollTop=0});
   await page.screenshot({path:path.join(process.env.WX_SCREENS,'Profils.png')})
  }
  for(const id of ['Service','Partage','Cache','Journaux','Reboot','Toolbox','Parc'])await check(id,remote);
  for(const id of ['Ou','Renommer'])await check(id,directory);
  await check('Laps',laps);
  // Rétablir le compte commun seulement pour LAPS depuis la barre locale.
  await page.selectOption('#accessSelect','');await command('#accessUse','UseAccount');
  await check('Laps',common);await check('Partage',remote);await check('Ou',directory);
  await go('Compte');assert.equal(await page.inputValue('#accessFor-laps'),'');
  await assign('directory','');await assign('remote','');
  await check('Service',common);await check('Renommer',common);await check('Laps',common);
  await clean();
  assert.deepEqual(await page.evaluate(()=>window.calls),expected,'Aucune opération automatique');
  console.log('Profils par usage simulés. Création distante, trois affectations dont un profil partagé, réaffectation, retour au compte commun, dix écrans et absence de fuite vérifiés.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
