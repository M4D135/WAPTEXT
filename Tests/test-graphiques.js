'use strict';
// Lecture du HTML livré avec les contrôleurs WAPT et d'épinglage simulés après l'initialisation.
const fs=require('node:fs'),path=require('node:path');
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
(async()=>{
 const root=path.join(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web');
 const html=fs.readFileSync(path.join(root,'index.html'),'utf8');
 assert.ok(html.includes('window.wxChart='),'Le module de graphiques manque au fichier index.html assemblé.');
 function mock(){
  const listeners=[];
  window.chrome=window.chrome||{};
  window.chrome.webview={
   addEventListener(key,fn){if(key==='message')listeners.push(fn)},
   postMessage({action}){
    if(action==='Init')setTimeout(()=>listeners.forEach(fn=>fn({data:{action,ok:true,data:{page:'Requetes',accounts:[],active:'',target:''}}})),15)
   }
  }
 }
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1180,height:840}});
  const failures=[];page.setDefaultTimeout(7500);
  page.on('pageerror',err=>failures.push(err.message));
  page.on('request',req=>failures.push(req.url()));
  await page.setContent(html.replace('<script>',()=>'<script>('+mock.toString()+')()</script><script>'));
  await page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  await page.evaluate(()=>{
   const values=Array.from({length:2137},(_,i)=>['PC-'+i,i%2?'2026-12-27T23:39:46-04:00':'28/12/2026 10:39:46','Bureau-'+i%12,i%2?'1,5':'2']);
   window.wxSource={...window.wxSource,
    report(id,done){done({columns:['computer_name','last_seen_on','Site','Quantité'],values})},
    catalog(done){done({packages:[{name:'Exemple',version:'2.0.1'}]})}
   };
   window.wxPins={pin(id,config,columns,rows){window.pinned={id,config,columns,rows}}}
  });
  const click=s=>page.locator(s).click(),mode=t=>click('[data-chart-type="'+t+'"]');
  const select=(key,v)=>page.selectOption('#q-chart-'+key,v);
  const query=async id=>{await click('[data-query-op=report]');await page.fill('#q-argument',id);await click('#q-run')};
  const text=s=>page.locator('#q-chart '+s).innerText();
  const values=()=>page.locator('#q-chart .wc-item').evaluateAll(ns=>ns.map(n=>+n.dataset.value));
  const graph=page.locator('#q-chart .wx-graph');
  const filter=async s=>{await page.fill('#q-search',s);await page.press('#q-search','Enter')};
  await query('19');assert.equal(await graph.count(),0);
  await mode('pie');assert.equal(await graph.getAttribute('data-lines'),'2137');
  assert.equal(await page.inputValue('#q-chart-group'),'last_seen_on');
  assert.equal(await page.inputValue('#q-chart-period'),'day');
  assert.deepEqual(await values(),[1069,1068]);
  await page.locator('#q-chart .wc-item').last().focus();assert.match(await text('.wc-tip'),/27\/12\/2026/);
  await select('period','month');assert.deepEqual(await values(),[2137]);
  await select('period','year');assert.deepEqual(await values(),[2137]);
  await select('period','day');await select('metric','sum');await select('value','Quantité');
  assert.deepEqual(await values(),[2138,1602]);await select('metric','avg');assert.deepEqual(await values(),[2,1.5]);
  await select('metric','count');await select('group','Site');await select('limit','3');
  const pie=await values();assert.equal(pie.length,4);assert.equal(pie.reduce((a,b)=>a+b),2137);
  assert.match(await text('.wc-legend'),/Autres \(9\)/);
  await filter('Bureau-11');assert.equal(await graph.getAttribute('data-lines'),'178');
  await click('#q-pin');
  assert.deepEqual(await page.evaluate(()=>[pinned.id,pinned.config,pinned.rows.length]),['19',{type:'pie',group:'Site',metric:'count',period:'value',value:'',limit:3},2137]);
  // L’annexe de supervision garde les douze catégories, même si le camembert en montre trois.
  assert.equal(await page.evaluate(()=>wxChart.aggregate(pinned.columns,pinned.rows,pinned.config,{groupOther:false}).points.length),12);
  await filter('');await mode('line');await select('group','last_seen_on');
  assert.match(await text('.wc-tip'),/27\/12\/2026/);
  await page.locator('#q-chart [role=slider]').press('End');assert.match(await text('.wc-tip'),/28\/12\/2026/);
  await select('group','computer_name');await page.locator('#q-chart [role=slider]').press('End');
  assert.match(await text('.wc-tip'),/PC-2136/);
  await mode('bar');await click('#q-chart .wc-pager button:last-child');assert.match(await text('.wc-tip'),/PC-24/);
  for(const width of [1180,800,540]){
   await page.setViewportSize({width,height:820});
   for(const type of ['pie','line','bar']){
    await mode(type);
    assert.equal(await graph.evaluate(n=>n.scrollWidth>n.clientWidth+1),false)
   }
  }
  await query('20');assert.equal(await graph.count(),0);
  await query('19');assert.equal(await graph.getAttribute('data-type'),'bar');
  await click('[data-query-op=catalog]');await click('#q-run');await mode('pie');
  assert.ok(await page.locator('#q-pin').isVisible());
  await page.evaluate(()=>{
   const box=document.createElement('div');box.id='independent';document.body.append(box);
   window.testChart=(rows,config)=>window.wxChart.render(box,['Site','Quantité'],rows,{...pinned.config,...config})
  });
  assert.equal(await page.evaluate(()=>testChart([['<img src=x>',1],['A',3]],{metric:'sum',value:'Quantité'})),true);
  assert.equal(await page.locator('#independent img').count(),0);
  assert.equal(await page.evaluate(()=>testChart([['B',-1]],{metric:'sum',value:'Quantité'})),false);
  assert.equal(await page.evaluate(()=>testChart([['B',1]],{group:'Colonne absente'})),false);
  assert.equal(await page.evaluate(()=>testChart([['31/02/2026',1]],{period:'day'})),false);
  assert.equal(await page.evaluate(()=>testChart([],{})),false);
  await page.evaluate(()=>window.dispatchEvent(new Event('wxLogout')));
  await query('19');assert.equal(await graph.count(),0);
  assert.deepEqual(failures,[]);
  console.log('Graphiques OK. Affichage facultatif, 2 137 lignes, dates FR et ISO, calculs, filtres, regroupements, navigation au clavier, épinglage simulé et déconnexion.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err.stack);process.exitCode=1});
