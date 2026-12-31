'use strict';
// WebView simulée. Toutes les adresses sont interceptées, sans appel au SDK.
const {chromium}=require('playwright'),fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
function html(){
 const file=path.join(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html');
 if(fs.existsSync(file))return fs.readFileSync(file,'utf8');
 const dev=path.join(__dirname,'../../v31/interface');
 const read=name=>fs.readFileSync(path.join(dev,name),'utf8');
 const modules=['source','dashboard','graphiques','requetes','atelier','console','postes','serveur','pilotage','imaging'];
 return read('index.html').replace('</body>','<script>'+modules.map(m=>read(m+'.js')).join('\n')+'</script></body>')
}
function bridge(){
 window.hit=[];window.nt=2000;window.state='new';
 const listeners=[];
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener:(event,f)=>{if(event==='message')listeners.push(f)},
  postMessage:({action,op,uuids,token,answer,mode,configId,image})=>{
   const send=(data,ok=true)=>setTimeout(()=>listeners.forEach(f=>f({data:{action,data,ok,error:ok?'':'Lecture simulée impossible.'}})),8);
   if(action==='Init')return send({page:'wads',accounts:[],active:'',api:false});
   if(action!=='Admin')throw Error('Action inattendue '+action);
   hit.push({op,count:uuids?.length,token,answer,mode,configId,image});
   const config='Windows <img src=x>',iso='Win11.iso';
   const targets=()=>uuids.map((uuid,i)=>({uuid,name:'TEST'+i,state:window.after?window.after[i]:window.state,needsMac:!!window.bare?.includes(i),mac:'02:00:11:22:33:44',config:state==='new'?'':config}));
   switch(op){
    case 'ImagingList':return window.error?send({},false):send({configs:[{id:7,name:config,iso,image:window.image||null}],images:window.images||[],winpe:window.winpe,total:2000,waiting:10,targets:targets()});
    case 'ImagingPrepare':window.mode=mode;return send({token:'test',count:uuids.length,config,iso,mode,answer:(mode==='schedule'?'REINSTALLER ':'ANNULER ')+uuids.length+' TEST',targets:targets(),expires:120});
    case 'ImagingDiscard':return send({});
    case 'ImagingConfirm':
     if(token!=='test'||!answer.endsWith(' TEST'))throw Error('Validation manquante');
     window.state=window.unknown?'unknown':window.mode==='schedule'?'waiting':'idle';
     return send({confirmed:!window.unknown,targets:targets(),last:{mode:window.mode,confirmed:!window.unknown,time:1234567,total:uuids.length,verified:window.unknown?0:uuids.length,message:window.unknown?'Relecture ambiguë.':'Attente vérifiée. Démarrez sur PXE ou WinPE.'}});
    default:throw Error('Commande inattendue '+op)
   }
  }
 }
}
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||(fs.existsSync('/usr/bin/chromium')?'/usr/bin/chromium':undefined),headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1250,height:890}}),errors=[];
  page.on('pageerror',e=>errors.push(e.message));page.setDefaultTimeout(5000);
  const local='https://waptext.invalid/index.html',body=html();
  await page.addInitScript(bridge);
  await page.route('**/*',r=>{if(r.request().url()===local)return r.fulfill({contentType:'text/html; charset=utf-8',body});errors.push(r.request().url());return r.abort()});
  await page.goto(local);await page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  const $=n=>page.locator('#imaging-'+n);
  const click=async n=>{await $(n).click();await page.waitForFunction(()=>!window.wxBusy())};
  const calls=()=>page.evaluate(()=>hit.filter(x=>x.op==='ImagingConfirm').length);
  await page.evaluate(()=>{
   window.wxGetSelection=()=>Array.from({length:nt},(_,i)=>({uuid:'00000000-0000-4000-8000-'+String(i+1).padStart(12,'0'),name:'TEST'+i}));
   window.dispatchEvent(new Event('wxSelection'));
  });
  assert(await $('schedule').isDisabled());await click('load');
  // Les deux mille postes sont dans la liste, seules les lignes visibles sont dessinées.
  assert.equal(await $('results').locator('table').getAttribute('aria-rowcount'),'2001');
  assert(await $('results').locator('tbody tr').count()<60);
  await $('results').locator('input[type=search]').fill('TEST1999');
  assert.equal(await $('results').locator('tbody tr').count(),1);
  assert(await $('schedule').isDisabled());await $('config').selectOption('7');
  assert(await $('cancel').isDisabled());
  // Sans image inspectée, rien ne se prépare. Le fichier reconnu ou désigné débloque.
  const checked=async()=>(await $('checks').locator('>div').evaluateAll(l=>l.map(n=>n.dataset.state))).join(' ');
  const why=()=>$('schedule').getAttribute('data-why');
  assert(await $('schedule').isDisabled());assert.match(await why(),/non inspectée/);assert.equal(await checked(),'stop unknown ok');
  assert(!(await $('image').isVisible()));
  await page.evaluate(()=>window.dispatchEvent(new CustomEvent('wxWadsInspected',{detail:{files:[{path:'WADS/autre.iso',kind:'iso',status:'OK'},{path:'WADS/casse.iso',kind:'iso',status:'WARN'}],matches:{}}})));
  assert(await $('schedule').isDisabled());assert.deepEqual(await $('image').locator('option').allTextContents(),['Choisir le fichier…','WADS/autre.iso']);
  await $('image').selectOption('WADS/autre.iso');assert(!(await $('schedule').isDisabled()));
  await click('schedule');assert.equal(await page.evaluate(()=>hit.at(-1).image),'WADS/autre.iso');await page.keyboard.press('Escape');await page.waitForFunction(()=>!window.wxBusy());
  await page.evaluate(()=>{window.image='WADS/Win11.iso';window.winpe=false;window.bare=[1,3]});await click('load');
  assert.equal(await checked(),'ok warn warn');assert(!(await $('image').isVisible()));assert.match(await $('checks').innerText(),/Absent du serveur[\s\S]*2 postes sans adresse MAC/);
  await page.evaluate(()=>{window.winpe=true;window.bare=[]});await click('load');assert.equal(await checked(),'ok ok ok');
  for(const width of [1150,770,510]){
   await page.setViewportSize({width,height:820});
   assert(await page.locator('#imaging').evaluate(n=>n.scrollWidth<=n.clientWidth+1),'Débordement '+width)
  }
  await click('schedule');assert(await $('confirm').isVisible());
  assert.equal(await $('confirm').locator('img').count(),0);
  assert(await $('submit').isDisabled());await $('check').check();await $('answer').fill('REINSTALLER 1 TEST');
  assert(await $('submit').isDisabled());
  await page.keyboard.press('Escape');await page.waitForFunction(()=>!window.wxBusy());assert.equal(await calls(),0);
  await click('schedule');await $('answer').fill('REINSTALLER 2000 TEST');assert(await $('submit').isDisabled());
  await $('check').check();await click('submit');assert.equal(await calls(),1);
  const tint=()=>page.locator('#footer').getAttribute('data-kind');
  assert.equal(await tint(),'ok');
  assert.match(await $('last').textContent(),/PXE/);assert(await $('schedule').isDisabled());
  await click('cancel');
  await page.evaluate(()=>{window.nt=1;window.dispatchEvent(new Event('wxSelection'))});
  assert(!(await $('confirm').isVisible()));assert.equal(await calls(),1);assert(await $('cancel').isDisabled());
  await click('load');await click('cancel');await $('check').check();await $('answer').fill('ANNULER 1 TEST');
  await page.evaluate(()=>window.unknown=true);await click('submit');
  assert.equal(await calls(),2);assert.match(await $('last').textContent(),/ambiguë/);
  assert.equal(await tint(),'warn','Pied de page vert sur une réinstallation non confirmée');
  assert(await $('schedule').isDisabled());assert(await $('cancel').isDisabled());
  // La comparaison est un geste : elle relit et classe chaque poste, sans rien envoyer.
  const diff=()=>$('diff').locator('strong').first().innerText(),flat=s=>s.replace(/\s/g,' ');
  assert(!(await $('diff').isVisible()));await page.evaluate(()=>window.after=['idle']);await click('compare');
  assert.equal(flat(await diff()),'1 retirée · 0 toujours en attente · 0 inconnue');assert.equal(await $('diff').locator('time').count(),2);
  await page.evaluate(()=>window.after=['waiting']);await click('compare');assert.match(await diff(),/1 toujours en attente/);
  await page.evaluate(()=>window.after=['blocked']);await click('compare');assert.match(await diff(),/1 inconnue/);
  assert.equal(await calls(),2);
  await page.evaluate(()=>window.error=true);await click('load');
  assert.match(await $('last').textContent(),/ambiguë/);
  await page.evaluate(()=>window.dispatchEvent(new Event('wxClear')));
  assert(!(await $('compare').isVisible()));assert(!(await $('diff').isVisible()));assert(!(await $('last').isVisible()));assert.equal(await $('results').locator('tr').count(),0);
  assert.deepEqual(errors,[]);console.log('WADS OK · 2 000 postes, confirmation, annulation et relecture simulées.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
