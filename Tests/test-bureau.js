'use strict';
// Un seul pont fictif pour les onglets et la mosaïque, même après trente répartitions.
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const {start}=require('./natif-lectures.js');
const tab=id=>'#deskTabs [data-tab-key="'+id+'"]';
const nav=async(t,id)=>{await t.click(tab(id));assert.equal(await t.on(),id)};
const actions=t=>t.page.evaluate(()=>natif.calls.map(q=>q.action).filter(a=>!['SaveStyle','Taskbar','LastView'].includes(a)));
const count=t=>t.page.evaluate(()=>wxPostes.screen.view().length);
async function parc(b,n){
 const t=await start(b,{count:n,hosts:n?undefined:[],page:'Postes',viewport:{width:1366,height:768}}),p=t.page;
 try{
  assert.equal(await count(t),n);
  assert(await p.locator('#wxDesk').isVisible());
  if(!n)return;
  await p.waitForFunction(()=>document.querySelector('#machineTable tr.cx-host'));
  await p.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))));
  await p.evaluate(()=>{$('machineHolder').scrollTop=$('machineHolder').scrollHeight});
  await p.waitForFunction(n=>document.querySelector('#machinePosition').textContent.replace(/\s/g,'').includes('à'+n+'sur'+n)||document.querySelectorAll('#machineTable tr.cx-host').length===n,n);
  assert.equal(await p.evaluate(()=>wxPostes.screen.view().at(-1).name),await p.locator('#machineTable tr.cx-host .pc-name').last().textContent());
  if(n!==2844)return;
  await p.evaluate(()=>{$('machineHolder').scrollTop=0});
  await p.waitForFunction(()=>document.querySelector('#machineTable .pc-name')?.textContent==='PC-LAB-0001');
  const cell=i=>p.locator('#machineTable tr.cx-host').nth(i).locator('td').nth(2);
  await cell(1).click({modifiers:[process.platform==='darwin'?'Meta':'Control']});await cell(4).click({modifiers:['Shift']});
  const selected=()=>p.evaluate(()=>wxPostes.screen.checked().map(r=>r.uuid));
  const held=await selected();assert.equal(held.length,4);
  await t.click('#deskTree>details:first-of-type>button[title="Centre"]');
  assert.equal(await count(t),948);assert.deepEqual(await selected(),held);
  await t.click('#deskTree>button');assert.equal(await count(t),n);
  await p.fill('#machineQuery','PC-LAB-00');await p.waitForFunction(()=>wxPostes.screen.view().length<2844);
  const state=()=>p.evaluate(()=>[wxSource.current().revision,wxPostes.screen.view().map(r=>r.uuid),$('machineQuery').value,wxPostes.screen.checked().map(r=>r.uuid)]);
  const before=await state();
  await nav(t,'Depot');await nav(t,'Postes');
  const sent=await actions(t);
  await p.evaluate(()=>{
   for(let i=0;i<30;i++){
    $('deskArrange').click();document.querySelector('[data-place=left]').click();
    if(document.querySelectorAll('.dk-pane').length!==2||!$('Depot').inert||$('Postes').inert)throw Error('Mosaïque');
    $('deskArrange').click();document.querySelector('[data-place=full]').click()
   }
  });
  assert.equal(await p.locator('.dk-pane').count(),0);
  assert.deepEqual(await state(),before);assert.deepEqual(await actions(t),sent);
  await p.locator(tab('Depot')).focus();await p.keyboard.press('Alt+ArrowRight');
  assert.equal(await p.locator('#deskTabs .dk-tab').nth(2).getAttribute('data-tab-id'),'Depot');
  const drag=async(selector,x,y,abort=false)=>{
   const a=await p.locator(selector).boundingBox();await p.mouse.move(a.x+12,a.y+10);await p.mouse.down();
   await p.mouse.move(x,y,{steps:5});assert(await p.locator('#deskHint').isVisible());
   if(abort)await p.keyboard.press('Escape');await p.mouse.up()
  };
  await drag(tab('Depot'),1356,400,true);assert.equal(await p.locator('.dk-pane').count(),0);
  await drag(tab('Depot'),1356,400);assert.equal(await p.locator('.dk-pane').count(),2);
  const title=await p.locator(tab('Postes')).boundingBox();
  await drag('#deskStage [data-tab-key="Depot"]',title.x+4,title.y+8);assert.equal(await p.locator('.dk-pane').count(),0);
  assert.deepEqual(await state(),before);assert.deepEqual(await actions(t),sent);
  assert.deepEqual(await p.evaluate(()=>{
   const ids=[...document.querySelectorAll('[data-family]')].flatMap(b=>{b.click();return [...document.querySelectorAll('#deskPopup [data-dest]')].map(n=>n.dataset.dest)});
   return Object.keys(pages).filter(k=>wxFeatures.can(k)&&!ids.includes(k))
  }),[]);
  await p.keyboard.press('Escape');
 }finally{await t.end()}
}
(async()=>{
 const b=await chromium.launch({executablePath:process.env.CHROME});
 try{
  for(const n of [0,1,100,2844,10000]){await parc(b,n);console.log('Parc fictif',n,'OK')}
  const t=await start(b,{page:'Postes',count:10,style:{disabled:['Depot','hostTree','tiling']}});
  assert.equal(await t.page.locator(tab('Depot')).count(),0);
  for(const q of ['#deskTree','#deskArrange'])assert(await t.page.locator(q).isHidden());
  await t.end();
  const off=await start(b,{page:'Postes',connect:false,style:{disabled:['workspace']}});
  assert(await off.page.locator('#wxDesk').isHidden());assert(await off.page.locator('#nav').isVisible());await off.end();
  console.log('Menus, garde-fous et gestes des onglets vérifiés.')
 }finally{await b.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
