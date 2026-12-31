'use strict';
// Parc en mémoire. Aucun serveur, partage ou poste Windows n'est contacté.
const assert=require('node:assert/strict');
const path=require('node:path');
const fs=require('node:fs');
const {chromium}=require('playwright');

function bridge(size){
 const listeners=[],server='https://wapt.exemple.invalid',windowsUser='Démo';
 const hosts=Array.from({length:size},(_,i)=>{
  const name=i<2?'DOUBLE':'PC-'+String(i).padStart(4,'0');
  return {name,fqdn:name.toLowerCase()+'.'+(i===0?'a':'b')+'.wxdemo.local',uuid:'TEST-'+i,reachable:i%2===0,site:'ZZ',status:'OK',os:'Windows 11'}
 });
 window.testCalls=[];window.testErrors=[];
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')listeners.push(fn)},
  postMessage(v){
   const {action,op,seq}=v;
   window.testCalls.push(op||action);
   const send=(data,ms=12,ok=true)=>setTimeout(()=>listeners.forEach(f=>f({data:{action,data,ok}})),ms);
   if(action==='Init')return send({api:true,page:'Liste',accounts:[],active:'',connection:{server,windowsUser}});
   if(action==='Api'&&op==='probe')return send({server,windowsUser});
   if(action==='Api'&&op==='connect'&&v.sso===true)return send({server,user:windowsUser,hosts});
   if(action==='Api'&&op==='hosts')return send({server,user:windowsUser,hosts:hosts.slice(4)});
   if(action==='ApiLogout')return send({});
   if(action==='Convert'){
    // La réponse de la conversion est la seule source du rapprochement.
    const raw=v.text.trim().split(/[|\r\n]+/).filter(Boolean);
    const valid=raw.filter(t=>!t.includes('!')).map(t=>v.short?t.split('.')[0]:t);
    const entries=v.dedupe?[...new Set(valid)]:valid;
    return send({seq,value:entries.join('|'),count:entries.length,invalid:raw.length-valid.length,duplicates:valid.length-entries.length},window.slow?340:10)
   }
   if(action==='Copy'){window.copied=v.text;return send({})}
   window.testErrors.push(action);return send({},10,false)
  }
 };
}
(async()=>{
 const n=2843;
 const html=fs.readFileSync(path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1366,height:840},locale:'fr-FR'});
  const faults=[];
  page.setDefaultTimeout(7500);
  page.on('pageerror',err=>faults.push(err.message));
  await page.addInitScript(bridge,n);
  const url='https://waptext.invalid/index.html';
  await page.route('**/*',r=>{
   if(r.request().url()===url)return r.fulfill({contentType:'text/html; charset=utf-8',body:html});
   faults.push('Requête imprévue');return r.abort()
  });
  const click=selector=>page.locator(selector).click();
  const ready=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  const openImport=()=>click('#machineImport');
  const converted=async text=>{
   await page.waitForFunction(expected=>document.getElementById('result').value===expected,text);
   await ready()
  };
  const filter=async(raw,value=raw.replace(/\n/g,'|'))=>{
   // Mesurer au traitement de l’événement. Un aller-retour Playwright sous
   // charge peut durer plus longtemps que le délai de conversion.
   const blocked=await page.locator('#raw').evaluate((node,value)=>{
    node.value=value;
    node.dispatchEvent(new Event('input',{bubbles:true}));
    return document.getElementById('listPostes').disabled
   },raw);
   assert(blocked,'Un résultat précédent ne peut pas être utilisé pendant la saisie');
   await converted(value)
  };
  const verify=async expected=>{
   await page.waitForSelector('#Postes:visible');
   await page.waitForSelector('#Liste',{state:'hidden'});
   assert.match(await page.textContent('#machineScopeName'),/Noms importés/);
   assert.equal(Number(await page.getAttribute('#machineCount','data-count')),expected);
   assert.equal(Number(await page.getAttribute('#machineSelected','data-count')),0);
   assert.deepEqual(await page.evaluate(()=>wxAdmin.targets()),[]);
   assert.equal(await page.inputValue('#target'),'')
  };
  await page.goto(url);await page.waitForFunction(()=>window.testCalls.includes('probe'));await ready();
  assert.equal(await page.locator('nav [data-go="Liste"]').count(),0);
  assert.equal(await page.locator('.page:visible').getAttribute('id'),'Postes');
  assert(await page.isVisible('#Postes #Liste'));
  await click('#closeList');assert(await page.isHidden('#Liste'));
  assert.equal(await page.getAttribute('#machineImport','aria-expanded'),'false');
  await openImport();assert.equal(await page.getAttribute('#machineImport','aria-expanded'),'true');
  assert(await page.isDisabled('#listPostes'));
  await filter('PC-0002\nPC-0003');
  assert.deepEqual(await page.evaluate(()=>window.testCalls),['Init','probe','Convert']);
  await click('#copyList');await ready();assert.equal(await page.evaluate(()=>window.copied),'PC-0002|PC-0003');
  await click('#listPostes');assert(await page.isVisible('#apiDialog'));
  await page.keyboard.press('Escape');await page.waitForSelector('#apiDialog',{state:'hidden'});
  assert(await page.isVisible('#Liste'));assert.equal(await page.inputValue('#result'),'PC-0002|PC-0003');
  assert.deepEqual(await page.evaluate(()=>window.testCalls),['Init','probe','Convert','Copy']);
  await click('#listPostes');assert(await page.isVisible('#apiDialog'));
  await click('#apiSubmit');await ready();await verify(2);
  await page.locator('#machineTable tbody input[type=checkbox]').first().check();
  await openImport();
  const mixed='double\ndouble.a.wxdemo.local\npc-0002\nPC-0002.b.wxdemo.local\nPC-0003.faux.invalid\nabsent\n!';
  await filter(mixed,mixed.split('\n').slice(0,-1).join('|'));
  const summary=await page.textContent('#listMatch');
  assert.match(summary,/2 postes trouvés/);assert.match(summary,/1 nom ambigu/);
  assert.match(summary,/2 sans correspondance/);assert.match(summary,/1 correspondance répétée/);
  assert.equal(await page.textContent('#invalid'),'1');
  if(process.env.WX_SCREENS)await page.screenshot({path:path.join(process.env.WX_SCREENS,'Liste-WAPT.png')});
  await click('#listPostes');await verify(2);
  assert.deepEqual(await page.locator('#machineTable tbody tr').evaluateAll(rows=>rows.map(r=>r.querySelector('input').getAttribute('aria-label'))),['Sélectionner DOUBLE','Sélectionner PC-0002']);
  await openImport();await filter('DOUBLE\nabsent');assert(await page.isDisabled('#listPostes'));
  await filter('double.b.wxdemo.local');assert(await page.isEnabled('#listPostes'));
  await page.check('#short');await converted('double');
  assert(await page.isDisabled('#listPostes'),'Un nom court ambigu ne doit pas viser le premier poste');
  await page.uncheck('#short');await converted('double.b.wxdemo.local');
  await page.evaluate(()=>{window.slow=true});await page.fill('#raw','PC-0005');
  await page.waitForFunction(()=>window.wxBusy());await page.fill('#raw','PC-0006');
  await converted('PC-0006');await page.evaluate(()=>{window.slow=false});
  await click('#listPostes');await verify(1);
  assert.match(await page.textContent('#machineTable tbody'),/PC-0006/);
  await openImport();
  const all=Array.from({length:n-2},(_,i)=>'PC-'+String(i+2).padStart(4,'0'));
  await filter(all.join('\n'));await click('#listPostes');await verify(n-2);
  assert.equal(await page.getAttribute('#machineTable','aria-rowcount'),String(n-1),'Toute la liste dans un défilement continu');
  await page.fill('#machineQuery','PC-2842');assert.equal(await page.getAttribute('#machineCount','data-count'),'1');
  await openImport();await filter('PC-0002\nPC-0003');
  await page.evaluate(()=>{window.wxSource.hosts(()=>{},true)});await ready();
  assert(await page.isDisabled('#listPostes'));assert.match(await page.textContent('#listMatch'),/2 sans correspondance/);
  await filter('PC-0004\nPC-0005');await click('#copyLines');await ready();
  assert.equal(await page.evaluate(()=>window.copied),'PC-0004\r\nPC-0005');
  await click('#clearList');assert(await page.isDisabled('#listPostes'));
  await filter('PC-0004');await click('#apiOpen');await click('#apiLogout');await ready();
  assert(await page.isDisabled('#listPostes'));assert.equal(await page.inputValue('#raw'),'');assert.equal(await page.inputValue('#result'),'');
  assert.deepEqual(await page.evaluate(()=>window.testErrors),[]);assert.deepEqual(faults,[]);
  console.log('Import de noms dans Postes. Connexion explicite, 2 841 fiches sur toutes les pages, résultats partiels, doublons, homonymes, arrivée tardive, effacement et déconnexion vérifiés.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
