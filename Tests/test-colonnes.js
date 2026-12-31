'use strict';
// Parc fictif entièrement local. Le clic droit utilise le vrai tableau assemblé.
const fs=require('node:fs'),path=require('node:path');
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
function bridge(){
 const listeners=[];
 window.calls=[];
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')listeners.push(fn)},
  postMessage(v){
   calls.push(v.action);
   if(v.action==='Init')setTimeout(()=>listeners.forEach(fn=>fn({data:{action:'Init',ok:true,data:{page:'Postes',target:'',accounts:[],style:{tables:{machine:{hidden:[]}}}}}})),10)
  }
 }
}
function setup(){
 window.emit=(name,detail)=>window.dispatchEvent(new CustomEvent(name,{detail}));
 window.renew=()=>{
  const hosts=Array.from({length:2000},(_,i)=>{
   const site=i%4===2?'AB':'VA';
   const name=(i%4===3?'S':'P')+'990001'+site+String(i+1).padStart(6,'0');
   return {name,site,fqdn:name.toLowerCase()+'.wxdemo.local',uuid:'test-'+i,
    status:['OK','ERROR','TO-UPGRADE','OK','OK'][i%5],version:i%2?'2.6.10':'2.6.2',
    reachable:i%3===0,ip:'192.0.2.'+(i%250+1),user:i%5===0?'Équipe Nord':'Support',
    model:i===0?'PC.7+[L]':i===1?'<img src=x>':i%3?'Portable':'Bureau',
    os:'Windows 11',audit:i%13?'OK':'WARNING',ou:'OU=Postes,DC=exemple',
    inventory:i%4?'2026-12-10T10:11:12':'',contact:i%4?'2026-12-0'+(i%4)+'T22:15:12':''}
  });
  window.sample=hosts;emit('wxData',{server:'https://wapt.exemple.invalid',user:'Recette',stamp:'28/12/2026 10:11',hosts})
 };
 renew()
}
(async()=>{
 const file=path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html');
 const html=fs.readFileSync(file,'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try {
  const page=await browser.newPage({viewport:{width:1450,height:900},locale:'fr-FR'});
  const faults=[];
  page.on('pageerror',e=>faults.push(e.message));
  page.on('request',r=>faults.push('Requête imprévue '+r.url()));
  await page.route('**/*',r=>r.abort());page.setDefaultTimeout(5000);
  await page.setContent(html.replace('<script>',()=>'<script>('+bridge.toString()+')()</script><script>'));
  await page.waitForFunction(()=>window.wxPostes&&window.wxBusy&&!window.wxBusy()&&document.body.dataset.page==='Postes');
  await page.evaluate(setup);
  const el=id=>page.locator('#machine'+id),click=id=>el(id).click();
  const amount=async (id='Count')=>Number(await el(id).getAttribute('data-count'));
  const funnel=key=>el('Table').locator('.pc-funnel[data-column="'+key+'"]');
  const dialog=el('ColumnDialog'),sort=el('Table').getByRole('button',{name:'Trier par Poste',exact:true});
  const open=async key=>{await funnel(key).click();assert.equal(await dialog.getAttribute('data-key'),key)};
  const rule=async(n,op,value)=>{
   await el('Rule'+n).selectOption(op);
   if(value!=null)await el('Value'+n).fill(value)
  };
  const apply=async(n)=>{
   await click('ColumnApply');assert(await dialog.isHidden());assert.equal(await amount(),n)
  };
  const single=async(key,op,value,n)=>{
   await open(key);await rule(1,op,value);await apply(n);await click('Reset')
  };
  const selected=()=>page.evaluate(()=>wxPostes.selected().length);
  assert.equal(await amount(),2000);assert.equal(await el('Table').locator('.pc-funnel').count(),23);
  // Ouverture sur le texte du tri, sans tri involontaire.
  await sort.locator('span').click({button:'right'});
  assert(await dialog.isVisible());assert.equal(await dialog.getAttribute('data-key'),'name');
  assert.equal(await el('Rule1').inputValue(),'pattern');assert(await el('ColumnApply').isDisabled());
  assert.equal(await el('Table').locator('th[aria-sort]').getAttribute('aria-sort'),'ascending');
  await el('Value1').fill('P990001VA*');await rule(2,'pattern','S990001VA*');await click('Or');
  assert.match((await el('ColumnCount').textContent()).replace(/\s/g,''),/^1500\/2000/);
  if(process.env.WX_SCREENS){
   await page.mouse.move(10,10);
   await page.screenshot({path:path.join(process.env.WX_SCREENS,'Colonnes.png')})
  }
  await apply(1500);assert.equal(await funnel('name').getAttribute('aria-pressed'),'true');
  await sort.focus();await sort.press('Shift+F10');assert(await dialog.isVisible());
  // La condition se relit telle qu’elle agit : un astérisque final veut dire « commence par ».
  assert.deepEqual([await el('Rule1').inputValue(),await el('Value1').inputValue()],['starts','P990001VA']);
  await click('And');await apply(0);
  assert(await el('All').isDisabled());assert(await funnel('name').isVisible());
  await open('name');await click('ColumnClear');assert.equal(await amount(),2000);
  await sort.press('Shift+F10');await el('Value1').fill('test');await page.keyboard.press('Escape');
  assert(await dialog.isHidden());assert.equal(await amount(),2000);assert(await sort.evaluate(n=>document.activeElement===n));
  // Astérisques successifs et intermédiaires, ?, points et métacaractères littéraux.
  for(const [key,expr,n] of [['name','P**990*VA*',1000],['name','*VA??????',1500],['name','*0?1',20],
    ['model','PC.7+[L]',1],['model','PCx7+[L]',0],['model','*[L]',1],['user','*equipe*',400],
    ['contact','*',2000],['inventory','?*',1500]])await single(key,'pattern',expr,n);
  await single('status','eq','erreur',400);await single('status','ne','ERROR',1600);
  await single('version','gt','2.6.2',1000);await single('version','lt','2.6.10',1000);
  await single('os','ends','11',2000);await single('name','starts','S',500);
  await single('user','has','éQuiPe',400);await single('user','not','Support',400);
  await single('inventory','empty',null,500);await single('contact','filled',null,1500);
  await single('contact','eq','2026-12-02',500);await single('contact','gt','2026-12-02',500);
  await open('contact');await rule(1,'ge','2026-12-01');await rule(2,'le','2026-12-02');await apply(1000);
  await open('site');await click('ColumnValues');await el('ColumnList').getByText('AB',{exact:true}).click();
  await apply(500);assert.deepEqual(await el('ColumnTags').locator('[data-column]').evaluateAll(l=>l.map(n=>n.dataset.column)),['contact','contact','site'],'Une pastille par critère');
  assert.equal(await el('Query').inputValue(),'contact:>=01/12/2026 contact:<=02/12/2026 site:AB');
  await el('Query').fill(await el('Query').inputValue()+' utilisateur:equipe');assert.equal(await amount(),100);
  await el('ColumnTags').locator('[data-column="site"] button').last().click();assert.equal(await amount(),200);
  await open('contact');await click('ColumnClearAll');assert.equal(await amount(),2000);assert.equal(await el('Query').inputValue(),'');
  // Une sélection cachée ne peut pas être transférée sans retirer le filtre.
  await el('Table').locator('tbody input').first().check();
  await open('name');await el('Value1').fill('S990001*');await el('Value1').press('Enter');
  assert.equal(await amount(),500);assert.equal(await amount('Selected'),1);assert.equal(await selected(),0);
  assert(await el('Deploy').isDisabled());assert(await el('List').isDisabled());assert(await el('Reveal').isVisible());
  await click('Reveal');assert.equal(await selected(),1);await click('Clear');
  await open('name');await click('ColumnValues');assert.equal(await el('ColumnList').locator('input').count(),80);
  await click('ColumnMore');assert.equal(await el('ColumnList').locator('input').count(),160);
  await el('ColumnSearch').fill('P990001VA');await click('ColumnCheck');await apply(1000);
  await click('All');assert.equal(await selected(),1000);
  // Le nouveau périmètre efface les anciennes conditions, puis les contraint au groupe.
  await page.evaluate(()=>wxPostes.focus(sample.slice(0,40),'Groupe de test'));
  assert.equal(await amount(),40);assert.equal(await selected(),0);assert(await el('ColumnTags').isHidden());
  await open('name');await el('Value1').fill('P990001VA*');await apply(20);
  await open('site');await click('ColumnHide');assert.equal(await funnel('site').count(),0);assert.equal(await amount(),20);
  await open('name');assert(await el('ColumnHide').isHidden(),'Le nom reste affiché');await click('ColumnSetup');
  assert(await dialog.isHidden());assert(await el('Columns').locator('[data-column=name] input').isDisabled());
  await el('Columns').locator('[data-column=site] input').check();assert(await funnel('site').isVisible());
  await click('Layout');assert(await el('LayoutPanel').isHidden());await click('Reset');assert.equal(await amount(),40);await click('AllHosts');
  assert.equal(await amount(),2000);
  await open('model');await click('ColumnValues');assert.equal(await dialog.locator('img').count(),0);
  assert(await el('ColumnList').getByText('<img src=x>',{exact:true}).isVisible());
  await click('ColumnCancel');
  for(const width of [1450,820,460,380]){
   await page.setViewportSize({width,height:710});
   await open('name');
   for(const action of ['ColumnRules','ColumnValues']){
    await click(action);
    assert(await dialog.evaluate(d=>{
     const r=d.getBoundingClientRect();
     return d.scrollWidth<=d.clientWidth+1&&r.left>=0&&r.right<=innerWidth+1&&r.top>=0&&r.bottom<=innerHeight+1
    }),'Débordement de '+action+' à '+width+' px')
   }
   await page.keyboard.press('Escape');
   assert(await el('Table').evaluate(n=>n.closest('#machines').scrollWidth<=n.closest('#machines').clientWidth+1));
  }
  await open('name');await el('Value1').fill('P*');await apply(1500);
  await open('version');await page.evaluate(()=>renew());assert(await dialog.isHidden());assert.equal(await amount(),1500);
  await open('user');await page.evaluate(()=>emit('wxClear'));assert(await dialog.isHidden());assert.equal(await dialog.textContent(),'');
  assert.deepEqual(await page.evaluate(()=>calls.filter(c=>c!=='SaveStyle')),['Init']);assert.deepEqual(faults,[]);
  console.log('Filtres de colonnes OK. 2 000 postes, clic droit et clavier, expressions *, ?, ET/OU, dates, valeurs, sélection, groupes, visibilité et 4 largeurs hors ligne.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err.stack);process.exitCode=1});
