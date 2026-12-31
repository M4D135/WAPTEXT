'use strict';
const fs=require('node:fs'),path=require('node:path');
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
function mock(){
 const listeners=[];
 window.chrome=window.chrome||{};
 window.requests=[];
 window.chrome.webview={
   addEventListener(key,fn){if(key==='message')listeners.push(fn)},
   postMessage(msg){
    window.requests.push(msg);
    let data=msg.action==='Init'?{page:'Service',accounts:[],active:'',target:''}:{message:'Paquet de simulation créé.'};
    setTimeout(()=>listeners.forEach(f=>f({data:{action:msg.action,ok:true,data}})),10)
   }
 }
}
(async()=>{
 const root=path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web');
 const html=fs.readFileSync(path.join(root,'index.html'),'utf8').replace('<script>',()=>'<script>('+mock.toString()+')()</script><script>');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try {
  const page=await browser.newPage({viewport:{width:1460,height:1010}}),failures=[];
  page.on('pageerror',err=>failures.push(err.message));
  await page.route('**/*',r=>{failures.push('Requête imprévue');return r.abort()});
  page.setDefaultTimeout(4500);await page.setContent(html);
  const x=id=>page.locator('#hrs'+id),click=id=>x(id).click(),input=page.locator('#hrsEditor input');
  await page.waitForSelector('#hoursDesk');
  // Repliés au départ : le résumé suffit pour savoir ce qui est préparé.
  assert.match(await x('Brief').textContent(),/^Par créneaux · 14 h .*révision 1$/);assert(await x('Week').isHidden());await click('Fold');
  assert.match(await x('Total').textContent(),/^14 h/);
  await page.locator('#hoursDesk').scrollIntoViewIfNeeded();
  if(process.env.WX_SCREENS)await page.screenshot({path:path.join(process.env.WX_SCREENS,'Horaires.png')});
  await click('Week');assert.match(await x('Total').textContent(),/^11 h 15/);
  await click('Morning');await click('Add');assert.match(await x('Total').textContent(),/^19 h/);
  await input.nth(2).fill('08:00');await input.nth(3).fill('10:00');assert.match(await x('Total').textContent(),/^19 h/);
  await input.nth(3).fill('08:00');assert(await x('Create').isDisabled());
  await input.nth(2).fill('23:00');await input.nth(3).fill('01:00');assert.match(await x('Total').textContent(),/^24 h/);
  await x('Release').fill('0');assert(await x('Create').isDisabled());await x('Release').fill('7');await click('Create');
  await page.waitForFunction(()=>!window.wxBusy());
  const get=()=>page.evaluate(()=>requests.filter(m=>m.action==='CreateHours').at(-1));
  assert.equal((await get()).release,7);assert.equal((await get()).policy.windows.length,2);
  await click('Always');assert.match(await x('Total').textContent(),/^168 h/);await click('Create');await page.waitForFunction(()=>!window.wxBusy());
  assert.deepEqual((await get()).policy,{schema:1,mode:'always',windows:[]});
  await click('Windows');await click('Deploy');
  assert.equal(await page.locator('#deploy-package').inputValue(),'local-waptext-horaires');
  await page.evaluate(()=>{window.wxSource.catalog=cb=>cb({packages:[{name:'demo-bilan',description:'Script Python'},{name:'demo-exe',description:'EXE'},{name:'local-waptext-horaires'}]})});
  const section=page.locator('#deploiement');
  const btn=t=>section.getByRole('button',{name:t,exact:true});
  await btn('Charger le catalogue').click();await btn('Scripts').click();
  assert.equal(await section.locator('.pk-hit').count(),1);
  await section.locator('.pk-hit').first().click();await btn('Épingler pour la session').click();
  await btn('EXE / MSI').click();assert.equal(await section.locator('.pk-hit').count(),1);
  await btn('demo-bilan').click();assert.equal(await page.locator('#deploy-package').inputValue(),'demo-bilan');
  await page.evaluate(()=>show('Console'));await page.locator('#recipeToggle').click();
  const recipes=page.locator('#recipeGrid button');assert.equal(await recipes.count(),16);
  await recipes.last().click();assert.match(await page.locator('#consoleLine').inputValue(),/waves\.plan/);
  assert.deepEqual(await page.evaluate(()=>requests.map(m=>m.action).filter(s=>!['Init','CreateHours','Console'].includes(s))),[]);
  await page.evaluate(()=>show('Service'));
  for(const width of [930,1230,1920]){
   await page.setViewportSize({width,height:820});
   assert(await page.evaluate(()=>document.querySelector('#hoursDesk').scrollWidth<=document.querySelector('#hoursDesk').clientWidth+1))
  }
  assert.deepEqual(failures,[]);console.log('Horaires · semaine, nuit, recouvrement, activation permanente, paquet simulé, lanceur, console, 3 largeurs, aucun envoi.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exit(1)});
