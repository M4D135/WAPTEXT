'use strict';
// Parc synthétique de 2 843 postes. Seuls Init et le calcul local des vagues sont simulés.
const fs=require('node:fs'),path=require('node:path');
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
function mock(){
 const listeners=[];
 window.chrome=window.chrome||{};
 window.requests=[];
 window.chrome.webview={
  addEventListener(key,fn){if(key==='message')listeners.push(fn)},
  postMessage({action,op,revision,indices,mode,online,pilot,size}){
   if(action==='Init')return setTimeout(()=>listeners.forEach(f=>f({data:{action,ok:true,data:{page:'Postes',accounts:[],active:'',target:''}}})),10);
   if(action==='Waves'){
    window.waveRequest={revision,indices,mode,online,pilot,size};
    const data={revision,total:5,excluded:[12],offline:[1],waves:[
     {title:'Pilote',sites:1,online:1,indices:[0]},
     {title:'Vague 1',sites:1,online:2,indices:[4,8]}
    ]};
    if(window.invalid==='stale')data.revision--;
    if(window.invalid==='duplicate')data.offline.push(4);
    if(window.invalid==='missing')data.excluded=[];
    if(window.invalid==='none'){data.waves=[];data.offline=[0,1,4,8]}
    return setTimeout(()=>listeners.forEach(f=>f({data:{action,ok:true,data}})),16)
   }
   if(action!=='SaveStyle')requests.push([action,op])
  }
 }
}
function fixture(){
 window.sample={revision:61,hosts:Array.from({length:2843},(_,i)=>({
  name:'PC'+String(i+1).padStart(4,'0'),site:i%2?'AB':'AA',uuid:'id-'+i,
  reachable:i%4===0?true:i%4===1?false:'UNKNOWN',status:'OK',os:'Windows 11 Pro'
 }))};
 sample.hosts[12].uuid='';
 window.wxSource={...window.wxSource,current:()=>sample};
 window.loadFixture=()=>window.dispatchEvent(new CustomEvent('wxData',{detail:sample}));
 window.loadFixture()
}
(async()=>{
 const root=path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web');
 const html=fs.readFileSync(path.join(root,'index.html'),'utf8').replace('<script>',()=>'<script>('+mock.toString()+')()</script><script>');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try {
  const page=await browser.newPage({viewport:{width:1460,height:910}}),failures=[];
  page.on('pageerror',err=>failures.push(err.message));
  await page.route('**/*',r=>{failures.push('Requête imprévue');return r.abort()});
  page.setDefaultTimeout(4500);
  await page.setContent(html);
  await page.waitForFunction(()=>window.wxPostes&&!window.wxBusy?.()&&document.querySelector('#machines[data-ready]'));
  await page.evaluate(fixture);
  const ui=id=>page.locator('#machine'+id),click=id=>ui(id).click();
  const amount=async n=>assert.equal(await ui('Selected').getAttribute('data-count'),String(n));
  const info=()=>page.evaluate(()=>wxPostes.batchInfo());
  const use=(indices,revision=61)=>page.evaluate(([i,r])=>wxPostes.useBatch(i,r),[indices,revision]);
  const tick=(i,shift=false)=>ui('Table').locator('tbody input').nth(i).click({modifiers:shift?['Shift']:[]});
  assert(await ui('BatchPanel').isHidden());await click('Batches');await amount(0);
  assert.equal(await ui('Waves').count(),1);assert(await ui('Undo').isDisabled());
  const wave=id=>page.locator('#wave'+id);
  assert(await wave('Build').isVisible());assert(await wave('Build').isDisabled());
  assert(await use([0,1,4,8,12]));
  await wave('Mode').selectOption('order');await wave('Pilot').fill('1');await wave('Size').fill('2');
  // Sans poste à répartir, ni volet sans titre ni vague à choisir.
  await page.evaluate(()=>window.invalid='none');await wave('Build').click();await wave('Offline').waitFor();
  assert(await wave('Plan').locator('details').isHidden());
  assert.match(await page.locator('#status').innerText(),/^Aucune vague\./);
  await wave('Offline').click();assert.equal(await wave('Names').innerText(),'PC0001\nPC0002\nPC0005\nPC0009');
  for(const scenario of ['stale','duplicate','missing','ok']){
   await page.evaluate(v=>window.invalid=v,scenario);
   await wave('Build').click();await page.waitForFunction(()=>window.waveRequest&&!window.wxBusy?.());
   assert.deepEqual(await page.evaluate(()=>window.waveRequest),{revision:61,indices:[0,1,4,8,12],mode:'order',online:true,pilot:1,size:2});
   assert.equal(await wave('Choose').isVisible(),scenario==='ok');
   await amount(5)
  }
  await wave('Excluded').click();assert.equal(await wave('Names').innerText(),'PC0013');
  await wave('Offline').click();assert.equal(await wave('Names').innerText(),'PC0002');
  await wave('Choose').click();assert.deepEqual((await info()).indices,[0]);
  await wave('Number').selectOption('1');assert.equal(await wave('Names').innerText(),'PC0005\nPC0009');
  if(process.env.WX_SCREENS)await page.screenshot({path:path.join(process.env.WX_SCREENS,'Vagues.png')});
  await wave('Choose').click();assert.deepEqual((await info()).indices,[4,8]);
  await ui('Site').selectOption('AA');await wave('Restore').click();await amount(2);
  await click('Reset');await wave('Restore').click();await amount(5);
  await wave('Discard').click();assert.equal(await wave('Plan').innerText(),'');
  await click('Clear');
  // Maj + clic étend le choix depuis la dernière case, même défilée hors de l’écran.
  await tick(1);const far=ui('Table').locator('input[aria-label="Sélectionner PC0054"]');assert.equal(await far.count(),0);
  await ui('Table').evaluate(t=>{t.parentElement.scrollTop=1600});await far.click({modifiers:['Shift']});await amount(53);
  assert.deepEqual(await info(),{revision:61,indices:Array.from({length:53},(_,i)=>i+1)});
  await ui('Site').selectOption('AA');await amount(53);
  assert(await wave('Build').isDisabled());
  assert.deepEqual((await info()).indices,[]);
  for(const id of ['List','Windows','Pesto','Deploy','Wads'])assert(await ui(id).isDisabled());
  assert.equal(await use([2]),false);
  await click('Review');assert.match(await ui('ReviewList').innerText(),/Hors filtre/);
  await ui('ReviewFind').fill('PC0002');assert.equal(await ui('ReviewList').locator('button').count(),1);
  await ui('ReviewList').locator('button').click();await amount(52);await click('Undo');await amount(53);
  await ui('ReviewFind').fill('');await click('ReviewNext');assert.equal(await ui('ReviewList').locator('button').count(),3);
  await click('Review');await click('Keep');await amount(26);
  assert(!(await ui('Deploy').isDisabled()));await click('Undo');await amount(53);
  await click('Subtract');await amount(27);await click('Undo');await amount(53);
  await click('Invert');await amount(1422-26+27);await click('Undo');await amount(53);
  await click('Online');await amount(13);assert((await info()).indices.every(i=>i%4===0));
  for(const bad of [[],[1],[2,1],[2,2],[9999],[-1],['2'],[0.5],null])assert.equal(await use(bad),false);
  assert.equal(await use([0],62),false);await amount(13);
  assert.equal(await use([42,2,100]),true);assert.deepEqual((await info()).indices,[2,42,100]);
  await page.getByRole('button',{name:'Trier par Poste',exact:true}).click();
  assert.deepEqual((await info()).indices,[100,42,2]);
  await click('Reset');await click('All');await amount(2843);await click('Review');
  for(const [theme,width] of [['dark',745],['light',1310]]){
   await page.evaluate(t=>document.documentElement.dataset.theme=t,theme);
   await page.setViewportSize({width,height:820});
   assert(await ui('BatchPanel').evaluate(n=>n.scrollWidth<=n.clientWidth+1),'Débordement '+width)
  }
  await click('Clear');await amount(0);await click('Undo');await amount(2843);
  await page.evaluate(()=>wxPostes.focus(sample.hosts.slice(0,2),'Groupe'));
  await amount(0);assert(await ui('Undo').isDisabled());assert.equal(await use([2]),false);
  assert.equal(await use([0]),true);
  await page.evaluate(()=>{sample={...sample,revision:62};loadFixture()});
  await amount(0);assert(await ui('Undo').isDisabled());assert.equal(await use([0]),false);
  await page.evaluate(()=>window.dispatchEvent(new Event('wxClear')));
  assert.equal(await use([0],62),false);assert.equal(await ui('ReviewList').innerText(),'');
  assert.deepEqual(await page.evaluate(()=>requests),[]);assert.deepEqual(failures,[]);
  console.log('Lots sur 2 843 fiches, plage multipage, masqués, ensembles, révision, retour arrière, deux thèmes, aucun appel distant.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
