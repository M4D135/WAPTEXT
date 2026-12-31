'use strict';
// Interface assemblée, projection WAPT, réponses Rust et service Windows simulés.
const goToPage=require('./navigation');
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium}=require('playwright');
function pageSource(){
 const packed=path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html');
 if(!process.env.WX_DEV&&!process.env.WX_DEV_ROOT&&fs.existsSync(packed))return fs.readFileSync(packed,'utf8');
 const root=process.env.WX_DEV_ROOT||path.resolve(__dirname,'../Rust');
 const file=p=>fs.readFileSync(path.join(root,p),'utf8');
 const manifest=file('src/bin/assembler.rs').match(/const MODULES:[^=]+=\s*&\[([\s\S]*?)\];/)[1];
 const scripts=[...manifest.matchAll(/"([a-z0-9_-]+)"/g)].map(m=>file('interface/'+m[1]+'.js')).join('\n');
 return file('interface/index.html').replace('</body>',()=>'<script>'+scripts+'</script></body>');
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
   if(action==='Api'&&op==='inventory')return emit(action,{uuid:req.arg,tree:{wapt:{running_tasks_count:0,errors_count:3,pending_install_count:0,
    pending_install_complete:true,pending_upgrade_count:0,pending_remove_count:0}},
    queue:window.queue||{state:'quiet',message:'Aucune tâche au dernier relevé.',ageSeconds:30}});
   if(action==='Service')return emit(action,{state:'En cours d’exécution',mode:'Manuel'});
   if(action==='RestartService')return emit('Confirmation',{operation:action,question:'Confirmer ?',token:'TEST'});
   if(action==='Decision'&&window.outcome)return setTimeout(()=>channels.forEach(f=>f({data:{action:'RestartService',data:{},ok:false,...window.outcome}})),4);
   if(action==='Decision')return emit('RestartService',{},req.approved);
   if(action==='RepairHost'){
    if(window.refuse)return emit(action,{},false);
    const mode='simulation',term='demo-outil (>= 1.2-3)',dependencies=['base',term,'<img src=x>'];
    const previews=dependencies.map(t=>({term:t,detached:dependencies.filter(x=>x!==t),restored:dependencies}));
    if(op==='read')return emit(action,{state:'ready',stamp:'version-1',dependencies,previews,mode});
    if(op==='detach')return emit(action,{state:'detached',stamp:'version-2',term,mode});
    if(op==='restore')return emit(action,{state:'restored',term,mode})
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
  const shot=async label=>{if(process.env.WX_SCREENS)await page.screenshot({path:path.join(process.env.WX_SCREENS,'Debloquer-'+label+'.png')})};
  const click=async selector=>{await page.locator(selector).first().click();await ready()};
  // Le numéro relie la réponse à sa demande. Seule une décision n’en porte pas.
  const last=async()=>{
   const {rid,...asked}=await page.evaluate(()=>calls.at(-1));
   assert(asked.action==='Decision'||Number.isInteger(rid)&&rid>0);return asked
  };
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
  assert.match(await page.textContent('#wxRepair'),/pc-atelier.example.invalid · UUID UUID-1/);
  assert(await page.isDisabled('#repairVerified'));
  await click('#repairInventory');assert.match(await page.textContent('#wxRepair'),/Erreurs3/);
  await click('#repairService');assert(await page.isDisabled('#repairRestart'));
  for(const state of ['incomplete','busy','pending','stale']){
   await page.evaluate(state=>{window.queue={state,message:state,ageSeconds:1}},state);
   await click('#repairInventory');assert(await page.isDisabled('#repairVerified'));
   assert(await page.isDisabled('#repairRestart'));
  }
  await page.evaluate(()=>{window.queue=null});
  await click('#repairInventory');await click('#repairVerified');
  await shot('file');
  assert(await page.locator('#wxRepair').evaluate(n=>n.scrollHeight===n.clientHeight));
  await page.click('#repairRestart');
  assert.deepEqual(await last(),{action:'RestartService',target:'pc-atelier.example.invalid',uuid:'UUID-1',revision:7,repair:true,verified:true});
  await click('#cancelConfirm');assert.equal((await last()).approved,false);
  // Le panneau reprend la phrase de la barre. Un doute ne devient jamais une absence d’envoi.
  const restarted=async outcome=>{
   await page.evaluate(outcome=>{window.outcome=outcome},outcome);
   await click('#repairInventory');await click('#repairService');await click('#repairVerified');await page.click('#repairRestart');
   // La case garde sa coche jusqu’à la question suivante. Attendre la fenêtre avant de la lire.
   await page.waitForSelector('#confirmDialog[open]');await page.check('#confirmReviewed');await click('#approve');
   return (await page.locator('#wxRepair [role=status]').allInnerTexts()).filter(t=>/^Redémarrage/.test(t))
  };
  assert.deepEqual(await restarted({error:'Liaison perdue. Rien n’a été envoyé.',effect:'uncertain'}),['Redémarrage du service à vérifier. Liaison perdue.']);
  assert.deepEqual(await restarted({error:'La file a changé.',effect:'none'}),['Redémarrage du service non effectué, rien n’a été envoyé. La file a changé.']);
  await page.evaluate(()=>{window.outcome=null});
  await click('#repairClose');await goToPage(page,'Accueil');await click('#hostPackages');
  await page.locator('#pkgRows strong').first().click({button:'right'});
  assert.equal((await last()).op,'host');
  await click('#wxMenu [data-command=repair]');
  assert.match(await page.textContent('#wxRepair'),/test-app/);
  assert(await page.isVisible('#repairInventory'));
  await click('#repairDeps');await click('#repairRead');
  assert.equal((await last()).term,'');
  assert.equal(await page.locator('#wxRepair input[type=radio]:checked').count(),0);
  assert.equal(await page.locator('#wxRepair img').count(),0);
  await page.locator('#wxRepair input[type=radio]').nth(1).check();
  assert.match(await page.textContent('#wxRepair'),/Retrait 1.0-2 · base, <img src=x>/);
  assert.match(await page.textContent('#wxRepair'),/Retour 1.0-3 · base, demo-outil/);
  assert.equal(await page.locator('#wxRepair img').count(),0);
  await page.fill('#repairFilter','base');assert(await page.isDisabled('#repairDetach'));
  await page.fill('#repairFilter','demo');await page.locator('#wxRepair input[type=radio]').first().check();
  await page.evaluate(()=>document.documentElement.dataset.theme='dark');
  await page.setViewportSize({width:800,height:530});
  await page.locator('#repairDetach').scrollIntoViewIfNeeded();
  await shot('simulation');
  assert(await page.locator('#wxRepair').evaluate(n=>n.scrollWidth===n.clientWidth&&n.clientHeight<innerHeight));
  await click('#repairDetach');
  assert.deepEqual(await last(),{action:'RepairHost',mode:'simulation',op:'detach',term:'demo-outil (>= 1.2-3)',stamp:'version-1',revision:7,target:'pc-atelier.example.invalid',uuid:'UUID-1'});
  await click('#repairRestore');assert.equal((await last()).stamp,'version-2');assert(await page.isHidden('#repairRestore'));
  await click('#repairRead');await page.evaluate(()=>{window.refuse=true});await click('#repairRead');
  assert(await page.isHidden('#repairDetach'));assert.match(await page.textContent('#wxRepair'),/Rechargez/);
  await page.evaluate(()=>window.dispatchEvent(new Event('wxCredentialsChanged')));assert(await page.isHidden('#wxRepair'));
  await page.setViewportSize({width:1280,height:840});
  await click('#hostAct');await click('#wxMenu [data-command=repair]');assert(await page.isVisible('#wxRepair'));
  await page.evaluate(()=>wxSource.selectTarget(wxSource.current().hosts[2]));assert(await page.isHidden('#wxRepair'));
  await page.evaluate(()=>{wxSource.current().hosts[1].uuid='UUID-2'});await click('#hostAct');await click('#wxMenu [data-command=repair]');assert(await page.isHidden('#wxRepair'));
  assert.deepEqual(failures,[]);console.log('Déblocage simulé, lecture, redémarrage annulé, dépendance exacte, relecture et invalidation OK.');
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
