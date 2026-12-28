'use strict';
// Prototype hors produit. Agent, service Windows et décision humaine simulés.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium}=require('playwright');
function pageSource(){
 const root=process.env.WX_DEV_ROOT||[path.resolve(__dirname,'../../Rust')].find(p=>fs.existsSync(path.join(p,'interface/actions.js')));
 const file=p=>fs.readFileSync(path.join(root,p),'utf8');
 const manifest=file('src/bin/assembler.rs').match(/const MODULES:[^=]+=\s*&\[([\s\S]*?)\];/)[1];
 const scripts=[...manifest.matchAll(/"([a-z0-9_-]+)"/g)].map(m=>file('interface/'+m[1]+'.js')).join('\n');
 let markup=file('interface/index.html');
 if(!markup.includes("action==='RepairHost'"))markup=markup.replace("if(action==='Studio'){","if(action==='RepairHost'){try{window.wxRepair?.result(response)}finally{sync()}return}if(action==='Studio'){");
 return markup.replace('</body>',()=>'<script>'+scripts+'</script></body>');
}
function simulate(){
 const hosts=['pc-local','pc-atelier','pc-autre'].map((name,i)=>({name,fqdn:name+'.example.invalid',uuid:'UUID-'+i,reachable:true,status:'OK',contact:'2026-10-12T10:11:12'}));
 const channels=[],server='https://wapt.example.invalid',windowsUser='test';
 const emit=(action,data,ok=true)=>setTimeout(()=>channels.forEach(f=>f({data:{action,data,ok,error:ok?'':'Contrôle refusé.'}})),4);
 window.calls=[];window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(name,fn){if(name==='message')channels.push(fn)},
  postMessage(req){
   window.calls.push(structuredClone(req));
   const {action,op}=req;
   if(action==='Init')return emit(action,{api:true,page:'Postes',accounts:[],active:'',target:'',local:hosts[0].name,connection:{server,windowsUser}});
   if(action==='Api'&&op==='probe')return emit(action,{server,windowsUser});
   if(action==='Api'&&op==='connect')return emit(action,{server,user:windowsUser,hosts,revision:7});
   if(action==='Api'&&op==='host')return emit(action,{packages:[{name:'test-app',version:'1.0',status:'ERROR'}]});
   if(action==='Api'&&op==='inventory')return emit(action,{uuid:req.arg,tree:{wapt:{running_tasks_count:0,errors_count:3}}});
   if(action==='Service')return emit(action,{state:'En cours d’exécution',mode:'Manuel'});
   if(action==='RestartService')return emit('Confirmation',{operation:action,question:'Confirmer ?',token:'TEST'});
   if(action==='Decision')return emit('RestartService',{},req.approved);
   if(action==='RepairHost'){
    if(window.refuse)return emit(action,{},false);
    const term='test-app (>=1.2)';
    if(op==='read')return emit(action,{state:'ready',stamp:'version-1',dependencies:[term,'autre','<img src=x>']});
    if(op==='detach')return emit(action,{state:'detached',stamp:'version-2',term});
    if(op==='restore')return emit(action,{state:'restored',term})
   }
   if(action==='SaveStyle')return emit(action,{style:req.style});
   throw new Error('Action imprévue '+action)
  }
 }
}
(async()=>{
 const html=pageSource(),browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try {
  const page=await browser.newPage({viewport:{width:1280,height:840}}),failures=[];
  page.setDefaultTimeout(4000);
  page.on('pageerror',err=>{failures.push(err.message);console.error(err.message)});
  await page.addInitScript(simulate);
  const url='https://waptext.invalid/index.html';
  await page.route('**/*',r=>r.request().url()===url?r.fulfill({contentType:'text/html; charset=utf-8',body:html}):r.abort());
  await page.goto(url);
  const ready=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  const click=async selector=>{await page.locator(selector).first().click();await ready()};
  const last=()=>page.evaluate(()=>calls.at(-1));
  await page.waitForFunction(()=>window.calls.some(q=>q.op==='probe'));await ready();
  await click('#apiOpen');await click('#apiSubmit');
  const row=s=>page.locator('#machineTable tr.cx-host').filter({hasText:s}).first();
  await row('pc-local').locator('input').first().check();
  await row('pc-atelier').click({button:'right'});
  assert.equal((await last()).op,'connect');
  await click('#wxMenu [data-command=repair]');
  assert(await page.isVisible('#wxRepair'));
  assert.equal((await last()).op,'connect');
  assert.deepEqual(await page.evaluate(()=>wxAdmin.targets().map(h=>h.uuid)),['UUID-0']);
  await click('#repairInventory');assert.match(await page.textContent('#wxRepair'),/Erreurs3/);
  await click('#repairService');assert(await page.isDisabled('#repairRestart'));
  await click('#repairVerified');
  await page.click('#repairRestart');await click('#cancelConfirm');assert.equal((await last()).approved,false);
  await click('#repairClose');await click('nav [data-go=Accueil]');await click('#hostPackages');
  await page.locator('#pkgRows strong').first().click({button:'right'});
  assert.equal((await last()).op,'host');
  await click('#wxMenu [data-command=repair]');await click('#repairRead');
  assert.equal((await last()).term,'');
  assert.equal(await page.locator('#wxRepair input[type=radio]:checked').count(),1);
  assert.equal(await page.locator('#wxRepair img').count(),0);
  await page.fill('#repairFilter','autre');assert(await page.isDisabled('#repairDetach'));
  await page.fill('#repairFilter','test');await page.locator('#wxRepair input[type=radio]').first().check();
  await click('#repairDetach');
  assert.deepEqual(await last(),{action:'RepairHost',op:'detach',term:'test-app (>=1.2)',stamp:'version-1',revision:7,target:'pc-atelier.example.invalid',uuid:'UUID-1'});
  await click('#repairRestore');assert.equal((await last()).stamp,'version-2');assert(await page.isHidden('#repairRestore'));
  await click('#repairRead');await page.evaluate(()=>{window.refuse=true});await click('#repairRead');
  assert(await page.isHidden('#repairDetach'));assert.match(await page.textContent('#wxRepair'),/Relisez/);
  await page.evaluate(()=>window.dispatchEvent(new Event('wxCredentialsChanged')));assert(await page.isHidden('#wxRepair'));
  await click('#repairFromHost');
  await page.evaluate(()=>wxSource.selectTarget(wxSource.current().hosts[2]));assert(await page.isHidden('#wxRepair'));
  await page.evaluate(()=>{wxSource.current().hosts[1].uuid='UUID-2'});await click('#repairFromHost');assert(await page.isHidden('#wxRepair'));
  assert.deepEqual(failures,[]);console.log('Déblocage simulé, lecture, redémarrage annulé, dépendance exacte, relecture et invalidation OK.');
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
