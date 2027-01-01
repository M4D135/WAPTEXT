'use strict';
// Parc synthétique et pont sans accès au réseau. Aucun appel de déploiement.
const assert=require('node:assert/strict');
const fs=require('node:fs'),path=require('node:path');
const {chromium}=require('playwright');

function bridge(){
 const handlers=[];
 window.chrome=window.chrome||{};
 window.calls=[];
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')handlers.push(fn)},
  postMessage({action}){
   calls.push(action);
   if(action==='Init')setTimeout(()=>handlers.forEach(fn=>fn({data:{action,ok:true,data:{page:'Postes',accounts:[],active:'',target:''}}})),10)
  }
 };
 window.reloadSample=n=>{
  const hosts=Array.from({length:n},(_,i)=>({
   uuid:'00000000-0000-4000-8000-'+String(i+1).padStart(12,'0'),
   name:'PC-'+String(i+1).padStart(5,'0'),site:i%2?'AB':'VA',businessSite:i%2?'AB':'VA',
   fqdn:'pc-'+String(i+1).padStart(5,'0')+'.example.invalid',reachable:i%3!==0,status:'OK'
  }));
  const detail={hosts,server:'demo.example.invalid',user:'Démo',revision:n+1,stamp:'28/12/2026 10:11',
   eligibility:hosts.map(h=>h.reachable?'ready':'offline')};
  window.wxSource={...window.wxSource,current:()=>detail};
  window.dispatchEvent(new CustomEvent('wxData',{detail}))
 }
}
(async()=>{
 const html=fs.readFileSync(path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1366,height:850},locale:'fr-FR'});
  const errors=[];
  page.on('pageerror',err=>errors.push(err.message));
  await page.route('**/*',r=>{errors.push('Requête imprévue');return r.abort()});
  page.setDefaultTimeout(7500);
  await page.setContent(html.replace('<script>',()=>'<script>('+bridge.toString()+')()</script><script>'));
  await page.waitForFunction(()=>window.wxPostes&&!window.wxBusy?.()&&document.body.dataset.page==='Postes');
  const id=k=>page.locator('#machine'+k),click=k=>id(k).click();
  const amount=async (k,n)=>assert.equal(await id(k).getAttribute('data-count'),String(n));
  const lots=()=>page.locator('#openLots').click();
  const fixture=n=>page.evaluate(n=>window.reloadSample(n),n);
  for(const n of [0,1,48,99,100,101,2000,2843,2844,10000]){
   await fixture(n);await amount('Count',n);await amount('Selected',0);
   if(!n){assert(await id('All').isDisabled());continue}
   await click('All');await amount('Selected',n);
   if(n===1)await id('Size').selectOption('50');
   await id('Page').fill(String(Math.ceil(n/50)));await id('Page').press('Enter');
   assert.equal(await id('Table').locator('tbody tr').count(),n%50||50);
   assert.equal(await page.evaluate(()=>wxPostes.batchInfo().indices.length),n)
  }
  await fixture(2844);await click('All');await id('Site').selectOption('VA');
  await lots();assert(await page.isVisible('#Lots'));
  assert.equal(await page.locator('#machineBatchPanel,#waveMode,#cart').count(),3);
  assert.equal(await page.locator('#Lots #waveMode').count(),1);
  const number=async k=>Number((await id(k).locator('strong').innerText()).replace(/\D/g,''));
  assert.deepEqual(await Promise.all(['Total','View','Picked','Masked','Eligible'].map(number)),[2844,1422,2844,1422,1896]);
  assert(await page.isDisabled('#waveBuild'));
  await id('Groups').locator('summary').click();await id('GroupName').fill('Pilote <b>Nord</b>');
  await click('GroupSave');assert.equal(await id('GroupSource').locator('b').count(),0);
  await click('Keep');await amount('Selected',1422);
  assert.match((await id('GroupPreview').innerText()).replace(/\s/g,''),/2844.*\+1422/);
  await id('GroupOp').selectOption('remove');await click('GroupApply');await amount('Selected',0);
  await click('Undo');await amount('Selected',1422);await click('Undo');await amount('Selected',2844);
  await id('GroupOp').selectOption('common');assert(await id('GroupApply').isDisabled());
  await page.locator('#waveSize').fill('75');
  await click('Masked');await amount('Count',1422);await amount('Selected',2844);
  await lots();await click('Picked');await amount('Count',2844);await amount('Selected',2844);
  await lots();assert.equal(await page.inputValue('#waveSize'),'75');
  await click('Eligible');await amount('Count',1896);await amount('Selected',2844);
  await lots();await click('Keep');await amount('Selected',1896);
  await click('Total');await amount('Count',2844);await amount('Selected',1896);
  await lots();
  await id('GroupSource').selectOption('');await id('Groups').locator('summary').click();
  const menu=page.locator('#nav .wx-disclosure');
  assert.deepEqual(await menu.evaluateAll(nodes=>nodes.map(n=>[n.getAttribute('aria-label'),n.getAttribute('aria-controls').split(' ').length])),
   [['Parc',5],['Déploiement',2],['Analyse',2],['Poste Windows',4],['Agent WAPT',2],['Annuaire',3],['Serveur WAPT',3],['Configuration',5]]);
  assert.equal(await page.locator('#nav [data-go="Supervision"]').count(),1);
  assert.equal(await page.locator('#nav .wx-disclosure[aria-expanded=true]').count(),2);
  const shots=process.env.WX_SCREENS;
  if(shots)fs.mkdirSync(shots,{recursive:true});
  for(const [theme,width,height] of [['light',1366,920],['dark',1280,900],['light',768,820],['dark',600,740],['light',1920,1080]]){
   await page.evaluate(t=>document.documentElement.dataset.theme=t,theme);
   await page.setViewportSize({width,height});
   for(const name of ['#main','#Lots','#lotsPanel','#machineBatchPanel','header']){
    assert(await page.locator(name).evaluate(n=>n.scrollWidth<=n.clientWidth+1),name+' déborde à '+width)
   }
   if(shots)await page.screenshot({path:path.join(shots,'Lots-'+width+'.png'),animations:'disabled'})
  }
  await page.setViewportSize({width:1366,height:900});
  const group=page.locator('#nav .wx-disclosure[aria-label="Déploiement"]');
  await group.focus();await group.press('ArrowLeft');assert.equal(await group.getAttribute('aria-expanded'),'false');
  assert(await page.isVisible('nav [data-go="Lots"]'));
  await group.press('ArrowRight');assert.equal(await page.evaluate(()=>document.activeElement.dataset.go),'Lots');
  await click('Picked');await click('AllHosts');await amount('Selected',1896);
  await id('Query').fill('"');await lots();await id('Groups').locator('summary').click();
  await id('GroupOp').selectOption('replace');assert(await id('GroupApply').isDisabled());
  await amount('Selected',1896);
  await fixture(48);await amount('Selected',0);assert(await id('Undo').isDisabled());
  assert.equal(await id('GroupSource').locator('option').count(),1);assert.equal(await id('GroupName').inputValue(),'');
  // Une destination désactivée ne doit modifier ni le lot, ni les filtres, ni la cible.
  const disable=(...disabled)=>page.evaluate(disabled=>displayState.restore({disabled}),disabled);
  const transfer=lot=>page.evaluate(lot=>wxPostes.focus(wxSource.current().hosts.slice(0,3),'Exemple',lot),lot);
  await page.evaluate(()=>{
   const detail=wxSource.current();
   detail.hosts[0].relationUsers=[{account:'demo',source:'last',stamp:''}];
   window.dispatchEvent(new CustomEvent('wxData',{detail}));show('Postes')
  });
  await id('Query').fill('');
  await page.locator('#target').fill('PC-CIBLE');
  for(const key of ['Accueil','relations']){
   await disable(key);
   await id('Table').locator('.pc-account').click();
   assert.equal(await page.inputValue('#target'),'PC-CIBLE');
   assert(await page.isVisible('#Postes'))
  }
  await disable('Lots','windows','wads');
  await id('Site').selectOption('AB');await click('All');
  const before=await page.evaluate(()=>wxPostes.batchInfo());
  assert.equal(before.indices.length,24);
  assert(await id('Windows').isHidden());assert(await id('Wads').isHidden());
  // Vue désactivée : la cause est déjà affichée, l’appelant n’accuse pas le relevé.
  assert.equal(await transfer(true),'denied');
  assert.deepEqual(await page.evaluate(()=>wxPostes.batchInfo()),before);
  assert.equal(await id('Site').inputValue(),'AB');await amount('Selected',24);
  await disable();await lots();await disable('Postes');
  await click('Total');assert.equal(await transfer(false),'denied');
  assert(await page.isVisible('#Lots'));assert.equal(await id('Site').inputValue(),'AB');
  assert.deepEqual(await page.evaluate(()=>wxPostes.batchInfo()),before);
  await disable();assert.equal(await transfer(true),true);await amount('Selected',3);
  assert.deepEqual(await page.evaluate(()=>calls.filter(c=>c!=='SaveStyle')),['Init']);assert.deepEqual(errors,[]);
  console.log('Lots et vagues · 10 effectifs de 0 à 10 000, périmètres, annulations, navigation, 5 largeurs et deux thèmes.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exit(1)});
