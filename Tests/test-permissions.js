'use strict';
// WebView simulée. La page est servie depuis le HTML livré. Aucun échange WAPT.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict'),{chromium}=require('playwright');
function fake(){
 const listeners=[];
 const emit=(action,data,ok=true,error='')=>queueMicrotask(()=>listeners.forEach(f=>f({data:{action,data,ok,error}})));
 const users=[
  {id:1,name:'moi',locked:'Compte de la session protégé',rights:{admin:'allow'},scopes:{}},
  {id:2,name:'Alice',locked:'',local:true,otp:true,certificate:true,rights:{view:'allow',edit_base_package:'scope'},scopes:{edit_base_package:2}},
  {id:3,name:'<img src=x>',locked:'Lecture seule',rights:{},scopes:{}}
 ];
 const rights=[['view','Consulter le parc'],['admin','Administrer WAPT'],['edit_base_package','Modifier les paquets de base']];
 window.calls=[];
 window.chrome=window.chrome||{};
 window.chrome.webview={
   addEventListener(event,fn){if(event==='message')listeners.push(fn)},
   postMessage({action,target,op,rid,...params}){
    if(!(Number.isInteger(rid)&&rid>0))throw new Error('Demande sans numéro '+action);
    if(action==='Init')return setTimeout(()=>emit('Init',{target:'DEMO01',page:'acl',accounts:[],active:''}),15);
    if(action!=='Admin')throw new Error('Action inattendue '+action);
    window.calls.push([op,params]);
    switch(op){
     case 'PermissionsList':return emit(action,{accounts:users,rights});
     case 'PermissionsPreview':return emit(action,{name:'Alice',token:'jeton',admins:3,diff:[{code:'view',title:'Consulter le parc',before:'allow',after:'deny'}]});
     case 'PermissionsApply':
      if(window.conflict)return emit(action,{},false,'Conflit de modification.');
      users[1].rights.view='deny';
      return emit(action,{accounts:users,rights,message:'Droits vérifiés sur le serveur.'});
     default:throw new Error('Commande inconnue '+op)
    }
   }
 }
}
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try {
  const page=await browser.newPage({viewport:{width:1250,height:940},locale:'fr-FR'});
  const html=fs.readFileSync(path.join(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
  const url='https://waptext.invalid/index.html',errors=[];
  page.setDefaultTimeout(7500);
  page.on('pageerror',e=>errors.push(e.message));await page.addInitScript(fake);
  await page.route('**/*',r=>{
   if(r.request().url()===url)return r.fulfill({contentType:'text/html; charset=utf-8',body:html});
   errors.push(r.request().url());return r.abort()
  });
  const click=key=>page.locator('#perm-'+key).click();
  const disabled=key=>page.locator('#perm-'+key).isDisabled();
  const last=()=>page.evaluate(()=>window.calls.at(-1));
  await page.goto(url);await page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  assert.deepEqual(errors,[]);
  await click('load');assert.deepEqual(await last(),['PermissionsList',{}]);
  assert.equal(await page.locator('#perm-accounts button').count(),3);
  assert.equal(await page.locator('#perm-panel img').count(),0);
  await page.locator('[data-account="1"]').click();
  assert.equal(await page.locator('#perm-detail select').count(),0);
  await page.fill('#perm-search','alIcE');
  assert.equal(await page.locator('#perm-accounts button').count(),1);
  assert.equal(await page.locator('#perm-right-edit_base_package').count(),0);
  assert.match(await page.locator('#perm-detail').innerText(),/Périmètres · 2/);
  assert.ok(await disabled('preview'));
  for(const width of [1240,880,520]){
   await page.setViewportSize({width,height:820});
   assert.ok(await page.locator('#perm-panel').evaluate(n=>n.scrollWidth<=n.clientWidth+1),'Débordement '+width)
  }
  await page.setViewportSize({width:1250,height:940});
  // Un nouveau relevé vide ce panneau. L’actualisation automatique attend donc la fin de la modification.
  const auto=()=>page.evaluate(()=>{
   const e=new CustomEvent('wxAutoRefresh',{cancelable:true,detail:{}});
   return [window.dispatchEvent(e),e.detail.reason||'']
  });
  assert.deepEqual(await auto(),[true,'']);
  await page.selectOption('#perm-right-view','deny');assert.ok(await disabled('filter'));
  assert.deepEqual(await auto(),[false,'Des autorisations sont en cours de modification.']);
  await click('reset');assert.equal(await page.inputValue('#perm-right-view'),'allow');
  await page.selectOption('#perm-right-view','deny');await click('preview');
  assert.deepEqual(await last(),['PermissionsPreview',{id:2,changes:{view:false}}]);
  // Le nom à recopier se lit avec sa casse exacte, même sous une étiquette en capitales.
  assert.match(await page.locator('#perm-confirm label').innerText(),/\bAlice\b/);
  assert.equal(await page.locator('#perm-confirm .per-admins').innerText(),'Autres administrateurs nominatifs sans expiration : 3');
  assert.ok(await disabled('apply'));await page.fill('#perm-answer','alice');assert.ok(await disabled('apply'));
  await page.keyboard.press('Escape');assert.equal((await last())[0],'PermissionsPreview');
  await click('preview');await page.fill('#perm-answer','Alice');await page.evaluate(()=>window.conflict=true);
  await click('apply');assert.match(await page.locator('#perm-status').innerText(),/Conflit/);assert.ok(!await disabled('load'));
  await page.evaluate(()=>window.conflict=false);await click('load');
  await page.selectOption('#perm-right-view','deny');await click('preview');await page.fill('#perm-answer','Alice');await click('apply');
  assert.deepEqual(await last(),['PermissionsApply',{token:'jeton',answer:'Alice'}]);
  assert.equal(await page.inputValue('#perm-right-view'),'deny');
  assert.match(await page.locator('#perm-status').innerText(),/vérifiés/);
  await page.selectOption('#perm-right-view','allow');await click('preview');
  await page.evaluate(()=>window.dispatchEvent(new Event('wxClear')));
  assert.equal(await page.locator('#perm-confirm').isVisible(),false);
  assert.equal(await page.locator('#perm-accounts button').count(),0);
  assert.ok(!await disabled('load'));
  assert.doesNotMatch(await page.locator('#perm-panel').innerText(),/Alice/);
  assert.deepEqual(errors,[]);
  console.log('ACL OK · sélection, restrictions, annulation, conflit, confirmation et effacement vérifiés.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err.message.slice(0,600),err.stack.slice(-240));process.exitCode=1});
