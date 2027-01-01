'use strict';
// WebView, annuaire et décisions simulés. Aucun accès au réseau ou au domaine.
const goToPage=require('./navigation');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const {chromium}=require('playwright');

function bridge(libre){
 const SiteDetails=[
  ['AA','Centre • AA','DEMO',['001','1B9','808']],
  ['BB','Fabrique • BB','Annexe',['001','851','ZE1']],
  ['BB','Annexe • BB','DEMO',['999']],
  ['PR','Staging','Préproduction',['808']],
  ['PR','Préproduction • PR','DEMO',['151','808']],
 ].map(([Code,Name,Area,Services])=>({Code,Name,Area,Services,DN:'OU='+Name+',OU='+Area+',DC=demo,DC=invalid'}));
 let accounts=[{id:'a',label:'Assistance',user:'DEMO\\technicien',default:true,scopes:[]},
  {id:'b',label:'Annuaire',user:'DEMO\\annuaire',default:false,scopes:[]}],active='a';
 const target='P990001AA001001.wxdemo.local';
 window.parc={name:'P990001AA001001',dn:SiteDetails[0].DN,fault:'',replaced:''};
 const parts=n=>[n,...(/^([PSV])(990001)(..)(...)(...)$/.exec(n)||[]).slice(1)];
 const subs=[];
 let CurrentPlan={},op='';
 window.calls=[];window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')subs.push(fn)},
  postMessage(v){
   window.calls.push(v);
   const send=(data={},error='',action=v.action)=>setTimeout(()=>subs.forEach(fn=>fn({data:{action,data,ok:!error,error}})),12);
   if(v.action==='Init')return send({...(libre?{enterprise:{label:'DEMO',lab0:false,parent:'OU=Postes,DC=demo,DC=invalid',scope:'DC=demo,DC=invalid',netbios:'DEMO',domain:'demo.invalid'}}:{}),api:false,page:'Renommer',target,local:'PILOTE',accounts,active,style:{theme:'light'}});
   if(v.action==='SaveStyle')return send();
   if(v.action==='UseAccount'){
    if(v.scope==='directory')accounts=accounts.map(a=>({...a,scopes:a.id===v.id?['directory']:[]}));
    else active=v.id;
    return send({accounts,active})
   }
   if(v.action==='Names')return send({Generic:!!libre,SiteDetails:libre?SiteDetails.map(x=>({...x,Code:'',Services:[]})):SiteDetails,Sites:['AA','BB','PR'],Services:['001','1B9','808','851','ZE1','999','151'],PreprodService:'808'});
   if(v.action==='FindName'||v.action==='FindOU'){
    const rename=v.action==='FindName';
    if(v.site==='YY')return send({},'Site introuvable.');
    if(parc.fault==='read'){parc.fault='';return send({},'Annuaire injoignable.')}
    const asked=v.target.split('.')[0].toUpperCase();if(asked!==parc.name)Object.assign(parc,{name:asked,dn:SiteDetails[0].DN});
    if(rename&&v.newName==='POSTE-PRIS')return send({},'Ce nom existe déjà dans l’annuaire.');
    const CurrentDN='CN='+parc.name+','+parc.dn;
    const NewName=rename?(v.manual?v.newName:v.kind+'990001'+v.site+v.service+'013'):'';
    const TargetDN=!rename||v.moveOnRename?v.siteDN:parc.dn,TargetId='id-'+TargetDN+parc.replaced;
    const AlreadyThere=!rename&&TargetDN===parc.dn;
    const Parts=rename?['Nom du poste','Type','Numéro','Site','Service','Série'].map((label,i)=>({label,before:parts(parc.name)[i]||'–',after:parts(NewName)[i]||'–'})):[];
    const MoveAfterRename=!!v.moveOnRename;
    const Reason=AlreadyThere?'Déjà dans cette unité.':MoveAfterRename?'Changement de site. Déplacement après vérification.':rename?'Renommage seul.':'Destination vérifiée.';
    CurrentPlan={CurrentDN,TargetId,Parts,TargetDN,NewName,MoveAfterRename,AlreadyThere,Reason};
    return send(CurrentPlan)
   }
   if(v.action==='Move'||v.action==='Rename'){
    op=v.action;return send({operation:op,token:'simulation',question:'Confirmer '+op+' vers '+(CurrentPlan.NewName||CurrentPlan.TargetDN)+' ?'},'','Confirmation')
   }
   if(v.action==='Decision'){
    if(!v.approved)return send({},'Opération annulée.',op);
    if(op==='Move'){parc.dn=CurrentPlan.TargetDN;return send({message:'Poste déplacé.'},'',op)}
    if(parc.fault==='lost'){parc.fault='';return send({},'Résultat inconnu. Ne relancez pas.',op)}
    if(parc.fault==='pending'){parc.fault='';return send({Confirmed:false,Moved:false,Partial:true,NewName:CurrentPlan.NewName,message:'Nouvelle identité non confirmée.'},'',op)}
    parc.name=CurrentPlan.NewName;
    if(parc.fault==='replaced'){parc.fault='';parc.replaced='-autre'}
    return send({Confirmed:true,Moved:false,Partial:false,NewName:CurrentPlan.NewName,message:'Nom confirmé.'},'',op)
   }
   throw new Error('Commande inattendue '+v.action)
  }
 }
}
(async()=>{
 const html=fs.readFileSync(path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1440,height:1040},locale:'fr-FR'});
  const faults=[];
  page.setDefaultTimeout(4500);page.on('pageerror',err=>{faults.push(err.message);console.error(err.message)});
  await page.clock.install();
  await page.addInitScript(bridge);
  const url='https://waptext.invalid/index.html';
  await page.route('**/*',r=>{
   if(r.request().url()===url)return r.fulfill({contentType:'text/html; charset=utf-8',body:html});
   faults.push('Appel réseau inattendu');return r.abort()
  });
  const click=q=>page.locator(q).click();
  const ready=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  const run=async q=>{await click(q);await ready()};
  const last=()=>page.evaluate(()=>window.calls.at(-1));
  const shot=async label=>{
   if(!process.env.WX_SCREENS)return;
   await page.screenshot({animations:'disabled',path:path.join(process.env.WX_SCREENS,label+'.png')})
  };
  const confirmation=async(q,op,approved)=>{
   await click(q);await page.waitForSelector('#confirmDialog[open]');
   assert.match(await page.innerText('#confirmText'),new RegExp(op));
   assert.deepEqual(Object.keys(await last()).sort(),['action','rid','target']);
   assert(await page.isDisabled('#approve'));
   assert.equal(await page.evaluate(()=>document.activeElement.id),'cancelConfirm');
   if(approved)await page.check('#confirmReviewed');
   await run(approved?'#approve':'#cancelConfirm');
   assert.deepEqual(await last(),{action:'Decision',approved,token:'simulation'})
  };
  await page.goto(url);await ready();
  const legacy=/\b(?:Pesto|Domenia|GLPI)\b/i;
  for(const id of ['#Renommer','#Ou','#machinePesto','#pageModes [data-mode-page=Interventions]']){
   assert.doesNotMatch(await page.locator(id).textContent(),legacy,id)
  }
  assert.match(await page.locator('#machinePesto').textContent(),/Renommage par lot/);
  assert.equal(await page.locator('#nav [data-go="Interventions"], #nav [data-go="Ou"]').count(),0);
  assert.deepEqual(await page.locator('#pageModes button').allTextContents(),['Un poste','Par lot','Rangement OU']);
  assert.equal(await page.getAttribute('#nav [data-go=Renommer]','aria-current'),'page');
  assert(await page.isVisible('#Renommer #accessBar'));
  assert.equal(await page.inputValue('#site'),'AA');
  assert.equal(await page.inputValue('#service'),'001');
  assert.equal(await page.getAttribute('#peTypes [data-code="P"]','aria-pressed'),'true');
  await run('#Renommer [data-job="Names"]');
  await click('#peAreas [data-area="Annexe"]');await page.fill('#peSearch','fabrique');
  assert.equal(await page.locator('#peSites button').count(),1);
  await click('#peSites button');await page.fill('#peFilter','ze');
  assert.equal(await page.locator('#peServices button').count(),1);
  await click('#peServices button');await click('#peTypes [data-code="S"]');
  assert.equal(await page.inputValue('#service'),'ZE1');
  assert(!await page.isChecked('#moveOnRename'));
  await page.check('#moveOnRename');await run('#findName');
  const first=await last();
  assert.equal(first.action,'FindName');assert.equal(first.kind,'S');
  // Le déplacement ne part jamais avec le nom. La destination a été lue juste avant.
  assert.equal(first.site,'BB');assert.equal(first.service,'ZE1');assert.equal(first.moveOnRename,false);
  assert.equal((await page.evaluate(()=>calls.at(-2))).action,'FindOU');
  assert.match(first.siteDN,/Annexe/);assert.match(await page.innerText('#proposed'),/S990001BBZE1013/);
  assert.deepEqual(await page.locator('#peChanges tbody th').allTextContents(),['Nom du poste','Type','Numéro','Site','Service','Série','Unité']);
  assert.match(await page.innerText('#peRead'),/Destination · Lu/);
  assert(await page.isVisible('#peStep2'));assert(await page.isDisabled('#peMove'));
  assert.equal(await page.innerText('#peNew'),first.siteDN);
  assert(await page.isEnabled('#rename'));await shot('Pesto');
  await page.fill('#service','851');assert(await page.isDisabled('#rename'));
  await click('#pePreprod');await click('#peTypes [data-code="V"]');
  assert.equal(await page.inputValue('#site'),'PR');assert.equal(await page.inputValue('#service'),'808');
  await page.check('#moveOnRename');await run('#findName');
  assert.equal((await last()).kind,'V');assert.match((await last()).siteDN,/Staging/);
  await confirmation('#rename','Rename',false);assert(await page.isDisabled('#rename'));
  const moves=()=>page.evaluate(()=>calls.filter(v=>v.action==='Move').length);
  // Nom non confirmé ou réponse perdue : le parcours s’arrête, sans lecture ni déplacement.
  for(const fault of ['pending','lost']){
   await run('#findName');await page.evaluate(f=>{parc.fault=f},fault);
   await click('#rename');await page.waitForSelector('#confirmDialog[open]');
   await page.check('#confirmReviewed');await run('#approve');
   assert.equal((await last()).action,'Decision',fault);
   assert.match(await page.innerText('#peUnit'),/Parcours arrêté/,fault);
   assert(await page.isDisabled('#peMove'));assert(await page.isHidden('#peAgain'))
  }
  // Destination remplacée entre les deux lectures : le nom reste, l’unité ne bouge pas.
  await run('#findName');await page.evaluate(()=>{parc.fault='replaced'});
  await click('#rename');await page.waitForSelector('#confirmDialog[open]');
  await page.check('#confirmReviewed');await run('#approve');
  assert.match(await page.innerText('#peUnit'),/a changé depuis/);assert(await page.isDisabled('#peMove'));
  assert.equal(await moves(),0);
  await page.evaluate(()=>{parc.replaced='';parc.name='P990001AA001001'});
  // Nom confirmé, mais deux fiches WAPT possibles : le texte ne dit pas que le nom a échoué.
  await page.fill('#target','P990001AA001001.wxdemo.local');await click('#pePreprod');await page.check('#moveOnRename');await run('#findName');
  await page.evaluate(()=>{const lire=()=>({hosts:[]}),h={name:'P990001AA001001',fqdn:'',uuid:'U1'};wxSource={...wxSource,current:()=>({hosts:[h,{...h,uuid:'U2'}]})};window.rendre=()=>{wxSource={...wxSource,current:lire}}});
  await click('#rename');await page.waitForSelector('#confirmDialog[open]');await page.check('#confirmReviewed');await run('#approve');
  assert.match(await page.innerText('#peUnit'),/^Nom confirmé, parcours arrêté\. Plusieurs fiches WAPT/);assert(await page.isDisabled('#peMove'));
  await page.evaluate(()=>{rendre();parc.name='P990001AA001001'});assert.equal(await moves(),0);
  // Parcours entier : le nom relu ouvre l’aperçu du rangement, avec sa propre confirmation.
  const again=async()=>{
   await page.fill('#target','P990001AA001001.wxdemo.local');await click('#pePreprod');
   await click('#peTypes [data-code="V"]');await page.check('#moveOnRename');await run('#findName')
  };
  await again();
  await click('#rename');await page.waitForSelector('#confirmDialog[open]');
  await page.check('#confirmReviewed');await run('#approve');
  let v=await last();
  assert.deepEqual([v.action,v.target,/Staging/.test(v.siteDN)],['FindOU','V990001PR808013',true]);
  assert.equal(await page.inputValue('#target'),'V990001PR808013');
  assert(await page.isEnabled('#peMove'));await shot('Parcours-unite');
  const clavier=()=>page.evaluate(()=>document.activeElement.id);
  assert.equal(await clavier(),'peMove','le clavier suit l’étape qui s’ouvre');
  assert(await page.locator('#peNew wbr').count(),'un chemin se coupe après une virgule');
  // Un relevé du parc qui arrive entre les deux temps ne fait pas oublier l’unité à ranger.
  // Ce faux natif n’a pas de parc : les vues qui en attendent un le signalent, sans rapport avec ce parcours.
  const avant=faults.length;await page.evaluate(()=>window.dispatchEvent(new CustomEvent('wxData')));faults.length=avant;
  assert(await page.isVisible('#peStep2'));assert(await page.isEnabled('#peMove'));
  // Une vérification expirée garde le nom et demande une nouvelle lecture.
  await page.clock.fastForward(121000);
  assert(await page.isDisabled('#peMove'));assert.match(await page.innerText('#peUnit'),/expirée/);
  assert.equal(await clavier(),'peAgain');
  await page.evaluate(()=>{parc.fault='read'});await run('#peAgain');
  assert.match(await page.innerText('#peUnit'),/injoignable/);
  await run('#peAgain');assert(await page.isEnabled('#peMove'));
  await confirmation('#peMove','Move',true);
  assert.match(await page.innerText('#peUnit'),/déplacé/);assert(await page.isDisabled('#peMove'));
  assert.equal(await moves(),1);
  await page.evaluate(()=>{parc.name='P990001AA001001';parc.dn='OU=Centre • AA,OU=DEMO,DC=demo,DC=invalid'});
  await page.fill('#target','P990001AA001001.wxdemo.local');
  // Un nom déjà pris n’affiche ni aperçu ni bouton.
  await click('#manualMode');await page.fill('#newName','poste-pris');await run('#findName');
  assert.match(await page.innerText('#peInfo'),/existe déjà/);assert(await page.isDisabled('#rename'));
  // Sans rangement demandé, seul le contrôle de l’unité est proposé.
  await click('#autoMode');await click('#pePreprod');await click('#peTypes [data-code="V"]');await page.uncheck('#moveOnRename');await run('#findName');
  await confirmation('#rename','Rename',true);
  assert(await page.isHidden('#peStep2'));
  assert(await page.isVisible('#peVerifyOu'));
  await page.evaluate(()=>{parc.name='P990001AA001001'});
  const original=await page.inputValue('#target'),count=await page.evaluate(()=>calls.length);
  await click('#peVerifyOu');
  assert.equal(await page.evaluate(()=>calls.length),count);
  assert(await page.isVisible('#Ou'));assert(await page.isDisabled('#move'));
  assert.equal(await page.inputValue('#target'),'V990001'+(await page.inputValue('#ouSite'))+'808013');
  await page.fill('#target',original);await goToPage(page,'Renommer');
  assert(await page.isHidden('#peVerifyOu'));
  await click('#manualMode');await page.fill('#newName','poste-test');await run('#findName');
  assert.equal((await last()).newName,'POSTE-TEST');assert.equal((await last()).moveOnRename,false);
  await goToPage(page,'Ou');
  assert(await page.isVisible('#Ou #accessBar'));await run('[data-job="FindOU"]');
  assert(await page.isDisabled('#rename'));assert(await page.isDisabled('#move'));
  await page.fill('#ouSite','BB');
  await run('[data-job="FindOU"]');assert.match(await page.innerText('#ouInfo'),/exacte/);
  await click('#ouAreas [data-area="Annexe"]');await click('#ouSites button');await run('[data-job="FindOU"]');
  assert(await page.isEnabled('#move'));assert.equal(await page.innerText('#newOU'),first.siteDN);
  await page.evaluate(()=>document.documentElement.dataset.theme='dark');
  await shot('Pesto-OU-sombre');
  await click('#ouRestore');assert(await page.isDisabled('#move'));
  await click('#ouPreprod');await run('[data-job="FindOU"]');
  assert.match((await last()).siteDN,/Staging/);await confirmation('#move','Move',true);
  assert(await page.isDisabled('#move'));assert.match(await page.innerText('#ouInfo'),/déplacé/);
  await page.fill('#ouSite','YY');await run('[data-job="FindOU"]');
  assert.match(await page.innerText('#ouInfo'),/introuvable/);
  await click('#ouPreprod');await run('[data-job="FindOU"]');
  await page.fill('#target','v990001vvb7z002.wxdemo.local');assert(await page.isDisabled('#move'));
  await goToPage(page,'Renommer');await click('#autoMode');
  assert.equal(await page.inputValue('#service'),'B7Z');
  assert.equal(await page.getAttribute('#peTypes [data-code="V"]','aria-pressed'),'true');
  await page.selectOption('#accessSelect','');await run('#accessUse');
  assert.equal(await page.locator('#peSites button').count(),0);
  // Sans compte explicite, l’aperçu reste en lecture seule.
  await click('#manualMode');await page.fill('#newName','poste-test');await run('#findName');
  assert(await page.isDisabled('#rename'));
  assert.match(await page.innerText('#peInfo'),/compte de domaine/);
  // Affecter le profil annuaire via le carnet sans modifier le compte commun.
  await click('#accountBtn');await page.selectOption('#accessFor-directory','b');await run('#accessApply-directory');
  assert.equal((await last()).scope,'directory');
  await goToPage(page,'Renommer');
  assert.equal(await page.inputValue('#accessSelect'),'b');
  assert.deepEqual(await page.evaluate(()=>['remote','directory'].map(u=>window.wxAccess.identity(u))),['','b']);
  await click('#manualMode');await page.fill('#newName','poste-test');
  await run('#findName');assert(await page.isEnabled('#rename'));
  await page.selectOption('#accessSelect','a');await run('#accessUse');
  assert.equal((await last()).scope,'directory');assert(await page.isDisabled('#rename'));
  await page.selectOption('#accessSelect','');await run('#accessUse');
  assert.equal((await last()).scope,'directory');assert.equal((await last()).id,'');
  assert.equal(await page.evaluate(()=>window.wxAccess.identity('directory')),'');
  await click('#autoMode');
  await page.setViewportSize({width:830,height:760});
  assert(await page.locator('#main').evaluate(n=>n.scrollWidth<=n.clientWidth+1));
  assert.deepEqual(await page.evaluate(()=>window.calls.filter(v=>['Rename','Move','Decision','Restart'].includes(v.action)).map(v=>v.action)),['Rename','Decision','Rename','Decision','Rename','Decision','Rename','Decision','Rename','Decision','Rename','Decision','Move','Decision','Rename','Decision','Move','Decision']);
  // Profil aux noms libres : même parcours, l’unité se choisit dans la liste.
  const libre=await browser.newPage({viewport:{width:1366,height:768},locale:'fr-FR'});
  libre.setDefaultTimeout(4500);libre.on('pageerror',err=>faults.push(err.message));
  await libre.addInitScript(bridge,true);
  await libre.route('**/*',r=>r.request().url()===url?r.fulfill({contentType:'text/html; charset=utf-8',body:html}):r.abort());
  await libre.goto(url);
  const calme=()=>libre.waitForFunction(()=>window.wxBusy&&!window.wxBusy()),agir=async q=>{await libre.click(q);await calme()};
  await calme();await libre.fill('#target','PC-SUD');
  assert(await libre.isHidden('#peCatalogue'));await libre.check('#moveOnRename');
  await agir('#Renommer [data-job="Names"]');await libre.fill('#newName','pc-nord');await agir('#findName');
  assert.match(await libre.innerText('#peInfo'),/Choisissez l’unité de destination/);
  await libre.locator('#peSites button').nth(1).click();await agir('#findName');
  await libre.click('#rename');await libre.check('#confirmReviewed');await agir('#approve');
  assert.deepEqual(await libre.evaluate(()=>{const {rid,...v}=calls.at(-1);return v}),{action:'FindOU',target:'PC-NORD',siteDN:first.siteDN});
  assert(await libre.isEnabled('#peMove'));
  assert.deepEqual(faults,[]);
  console.log('Renommage et déplacement OK · sites et services, types, PR/808, homonymes, contrôles et confirmations, changement de compte, clair/sombre.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
