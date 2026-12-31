'use strict';
// WebView simulée. Aucun accès Windows ou réseau. Les identifiants sont fictifs.
const goToPage=require('./navigation');
const {chromium}=require('playwright');
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
function mock(){
 const callbacks=[];
 const server='https://wapt.example.invalid',user='Démo',stamp='28/12/2026 10:45:00';
 const hosts=['PC-A','PC-B','PC-LOCAL'].map((name,i)=>({name,fqdn:name.toLowerCase()+'.example.invalid',
  uuid:'00000000-0000-4000-8000-'+String(i+1).padStart(12,'0'),site:'Centre',os:'Windows 11 Pro',reachable:true,status:'OK',version:'2.6.1'}));
 window.eventsSeen=[];window.errorsSeen=[];window.remoteReads=[];
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(type,fn){if(type==='message')callbacks.push(fn)},
  postMessage(v){
   const {action,op,arg,target,uuid,revision}=v;
   const reply=(data,error='')=>setTimeout(()=>callbacks.forEach(f=>f({data:{action,data,ok:!error,error}})),20);
   eventsSeen.push(op||action);
   if(action==='Init')return reply({api:true,page:'Parc',views:[],pins:[],local:'PC-LOCAL',connection:{server,windowsUser:user},
    active:'default',accounts:[{id:'default',label:'Commun',user:'Commun'},{id:'remote',label:'Support',user:'Compte assistance',scopes:['remote']}]});
   if(action==='Api'&&op==='probe')return reply({server,user,stamp,windowsUser:user});
   if(action==='Api'&&op==='connect')return reply({server,user,stamp,hosts,revision:7});
   if(action==='Api'&&op==='inventory')return reply({server,user,uuid:arg,text:'SYNTHÈSE WAPT',tree:{host_info:{serial_nr:'WAPT '+hosts.find(h=>h.uuid===arg).name}}});
   if(action==='LiveHardware'){
    remoteReads.push(v);
    if(window.scenario==='denied')return reply({},'Accès WMI refusé.');
    return reply({target,uuid,revision:window.scenario==='stale'?6:revision,stamp,os:'Windows 11 Pro',build:'26100',boot:stamp,
     manufacturer:'Fabricant exemple',model:'PC de test',physical:17179869184,visible:15032385536,available:5368709120,
     processors:[{name:'CPU <b>TEST</b>',cores:4,threads:8}],volumes:[{drive:'C:',size:536870912000,free:0,system:true}]});
   }
   errorsSeen.push(action);return reply({},'Commande inattendue')
  }
 }
}
(async()=>{
 const html=fs.readFileSync(path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try {
  const page=await browser.newPage({viewport:{width:1360,height:910},locale:'fr-FR'});
  const faults=[];
  page.setDefaultTimeout(5000);
  page.on('pageerror',err=>faults.push(err.message));
  await page.addInitScript(mock);
  const url='https://waptext.invalid/index.html';
  await page.route('**/*',r=>{
   if(r.request().url()===url)return r.fulfill({contentType:'text/html; charset=utf-8',body:html});
   faults.push('Requête imprévue');return r.abort()
  });
  const click=q=>page.locator(q).click();
  const ready=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  const count=()=>page.evaluate(()=>remoteReads.length);
  const facts=()=>page.textContent('#ivLiveFacts');
  const read=async s=>{
   const n=await count();
   await page.evaluate(v=>window.scenario=v,s);await click('#ivLiveRead');await ready();assert.equal(await count(),n+1)
  };
  await page.goto(url);await page.waitForFunction(()=>eventsSeen.includes('probe'));await ready();
  await click('#dash-refresh');await click('#apiSubmit');await ready();await page.waitForSelector('.db-grid:visible');
  await goToPage(page,'Postes');await click('#machineTable tbody tr:first-child input');
  await goToPage(page,'Inventaire');await page.waitForSelector('#ivTree:visible');await ready();
  await click('#ivLive summary');assert.match(await page.textContent('#ivLiveProfile'),/Compte assistance/);
  await click('#ivLiveLogin');assert(await page.isVisible('#accessDialog'));
  assert(!(await page.isChecked('#accessRemember')));await page.check('#accessRemember');
  assert.equal(await page.inputValue('#accessUsage'),'remote');
  await page.keyboard.press('Escape');
  assert.deepEqual(await page.evaluate(()=>eventsSeen),['Init','probe','connect','inventory']);
  await read('denied');assert.match(await page.innerText('#ivLiveNote'),/refusé/);
  assert.match(await page.textContent('#ivTree'),/WAPT PC-A/);
  await read('stale');assert.equal(await facts(),'');assert.match(await page.innerText('#ivLiveNote'),/Recommencez/);
  await read('ok');assert.match(await facts(),/16 Gio/);assert.match(await facts(),/Libre · 0 octet sur 500 Gio/);
  assert.match(await facts(),/CPU <b>TEST<\/b>/);assert.equal(await page.locator('#ivLiveFacts b').count(),0);
  assert.equal(await page.textContent('#inventory'),'SYNTHÈSE WAPT');
  for(const {rid,...payload} of await page.evaluate(()=>remoteReads)){
   assert(Number.isInteger(rid)&&rid>0);
   assert.deepEqual(payload,{action:'LiveHardware',target:'pc-a.example.invalid',uuid:'00000000-0000-4000-8000-000000000001',revision:7});
  }
  await page.evaluate(()=>document.documentElement.dataset.theme='dark');await page.setViewportSize({width:720,height:840});
  assert(await page.locator('#ivLive').evaluate(n=>n.scrollWidth<=n.clientWidth+1));
  await page.evaluate(()=>dispatchEvent(new Event('wxCredentialsChanged')));assert.equal(await facts(),'');
  await page.fill('#target','pc-b.example.invalid');assert(await page.isDisabled('#ivLiveRead'));
  await page.fill('#target','pc-local.example.invalid');assert(await page.isDisabled('#ivLiveRead'));
  await page.fill('#target','pc-autre.example.invalid');assert(await page.isDisabled('#ivLiveRead'));
  assert.equal(await count(),3);assert.deepEqual(await page.evaluate(()=>errorsSeen),[]);assert.deepEqual(faults,[]);
  console.log('Inventaire direct simulé. WAPT prioritaire, profil dédié, lecture explicite, refus, données périmées, unité, changement de compte, cibles invalides et thème sombre.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
