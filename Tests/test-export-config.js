'use strict';
// WebView hors ligne, réponses du contrôleur simulées. Aucun fichier exporté.
const {chromium}=require('playwright');
const fs=require('node:fs'),path=require('node:path');
const assert=require('node:assert/strict');

function mock(){
 const callbacks=[];
 const pages={
  Pack:'<form><button data-op="exportPortable">Exporter</button><button data-op="applyPortable">Appliquer</button><button data-op="preview">Préparer le ZIP</button><button data-op="loadMap">Importer</button></form>',
  Reglages:'<form><button data-op="export">Exporter le profil</button></form>',
  Lieux:'<form><button data-op="importPlaces">Importer des sites</button><button data-op="exportPlaces">Exporter les sites</button></form><table><tbody></tbody></table>'
 };
 window.calls=[];window.outcome='ok';
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')callbacks.push(fn)},
  postMessage(v){
   const {action,module,revision,form}=v;
   const reply=(data,error)=>setTimeout(()=>callbacks.forEach(fn=>fn({data:{action,data,error,ok:!error}})),10);
   if(action==='Init')return reply({api:true,page:'Pack',accounts:[],active:'',target:''});
   if(action!=='Studio')return reply({});
   window.calls.push(structuredClone(v));
   const data={module,revision,html:pages[module]};
   if(form.op==='open')return reply(data);
   if(form.op==='importPlaces')return reply({...data,html:data.html.replace('<tbody>','<tbody><tr><td>Atelier</td></tr>')});
   if(['preview','exportPortable'].includes(form.op)){window.kind=form.op;return reply({...data,html:data.html+'<button data-op="save" data-key="1">Créer</button>'})}
   if(form.op==='applyPortable')return reply({...data,message:'Configuration mise à jour.',html:'<div class="ws-alert">Configuration mise à jour.</div>'+data.html});
   const outcome=window.outcome;
   if(outcome==='cancel')return reply(null,'Sélection annulée.');
   if(outcome==='fail')return reply(null,'Écriture impossible. <img src=x>');
   if(form.op==='revealExport')return reply({module,revision,revealed:outcome==='ok',message:'Dossier ouvert.'});
   const filename={save:window.kind==='preview'?'WAPTEXT-Configuration.zip':'WAPTEXT-Master.json',export:'WAPTEXT-Affichage.json',exportPlaces:'WAPTEXT-Sites.json'}[form.op];
   const receipt={path:'C:\\Données test & essais\\'+filename,bytes:12345};
   data.message='Export enregistré.';
   if(outcome==='stale')data.revision++;
   if(outcome==='zero')receipt.bytes=0;
   if(outcome==='invalid')receipt.path='relatif.txt';
   if(outcome==='missing')return reply({...data,html:'<div>FAUX SUCCÈS</div>'});
   if(outcome==='hold'){window.release=()=>reply(null,'Sélection annulée.');return}
   return reply({...data,exportReceipt:receipt})
  }
 }
}
(async()=>{
 const html=fs.readFileSync(path.join(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 const failures=[];
 try{
  const page=await browser.newPage({viewport:{width:1280,height:768},locale:'fr-FR'});
  page.setDefaultTimeout(5000);
  page.on('pageerror',err=>failures.push(err.message));
  await page.addInitScript(mock);
  const url='https://waptext.invalid/index.html';
  await page.route('**/*',route=>{
   if(route.request().url()===url)return route.fulfill({contentType:'text/html; charset=utf-8',body:html});
   failures.push('Requête imprévue');return route.abort()
  });
  const ready=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  const current=page.locator('.page:visible [data-studio]');
  const receipt=current.locator('.export-receipt'),error=current.locator('.export-error');
  const op=key=>current.locator('[data-op="'+key+'"]');
  const run=async(key,outcome='ok')=>{
   await page.evaluate(value=>window.outcome=value,outcome);
   await op(key).click();
   if(outcome!=='hold')await ready()
  };
  const check=async name=>{
   assert.equal(await receipt.locator('code').textContent(),'C:\\Données test & essais\\'+name);
   assert.match(await receipt.innerText(),/12\s345 octets/);
   assert.equal(await receipt.locator('code').evaluate(e=>getComputedStyle(e).userSelect),'text');
   assert.equal(await error.count(),0);assert(await op('revealExport').isVisible())
  };
  const rejected=async pattern=>{
   assert.equal(await receipt.count(),0);assert(await error.isVisible());
   assert.match(await error.innerText(),pattern);assert.equal(await current.locator('img').count(),0);
   assert.equal(await page.getAttribute('#footer','data-kind'),'error');
   assert.doesNotMatch(await current.innerText(),/FAUX SUCCÈS/)
  };
  // Le contenu s’affiche d’abord. Seule sa confirmation écrit un fichier.
  const copy=async outcome=>{await run('exportPortable');assert.equal(await receipt.count(),0);await run('save',outcome)};
  await page.goto(url);await op('exportPortable').waitFor();
  await copy();await check('WAPTEXT-Master.json');
  await run('revealExport');await check('WAPTEXT-Master.json');
  assert.deepEqual(await page.evaluate(()=>window.calls.at(-1).form),{op:'revealExport'});
  assert.equal(await page.evaluate(()=>JSON.stringify(window.calls.at(-1)).includes('Données test')),false);
  await run('revealExport','invalid');assert(await error.isVisible());assert(await receipt.isVisible());
  await copy('hold');
  await page.waitForFunction(()=>typeof window.release==='function');
  assert.equal(await receipt.count(),0);assert.equal(await error.count(),0);
  await page.evaluate(()=>window.release());await ready();await rejected(/annulée/);
  for(const [outcome,pattern] of [['fail',/Écriture/],['missing',/non confirmé/],['zero',/non confirmé/],['invalid',/non confirmé/],['stale',/modifié/]]){
   await copy(outcome);await rejected(pattern)
  }
  await run('applyPortable');assert.equal(await receipt.count(),0);assert.equal(await error.count(),0);
  await copy('cancel');await rejected(/annulée/);
  assert.doesNotMatch(await current.innerText(),/Configuration mise à jour/);
  await run('preview');await run('save');await check('WAPTEXT-Configuration.zip');
  await run('loadMap','cancel');await rejected(/annulée/);
  for(const [module,key,filename] of [['Reglages','export','WAPTEXT-Affichage.json'],['Lieux','exportPlaces','WAPTEXT-Sites.json']]){
   await page.evaluate(id=>window.show(id),module);await op(key).waitFor();
   await run(key);await check(filename);await run('revealExport');await check(filename);
   await run(key,'cancel');await rejected(/annulée/)
  }
  const tip=current.locator('#placesImportHelp');
  assert.equal(await op('importPlaces').getAttribute('aria-describedby'),'placesImportHelp');
  assert.match(await tip.innerText(),/lieux puis les codes, ou l’inverse, dans la même session.*Configuration portable/);
  await run('importPlaces');
  assert.equal(await tip.count(),0);
  assert.equal(await op('importPlaces').getAttribute('aria-describedby'),null);
  assert.deepEqual(failures,[]);
  console.log('Exports de configuration, ZIP, profil et sites. Chemin, taille, ouverture du dossier, annulation et refus des confirmations invalides vérifiés hors ligne.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err.stack);process.exitCode=1});
