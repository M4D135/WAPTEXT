'use strict';
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium}=require('playwright');
function fixture(){
 const callbacks=[],server='https://wapt.example.invalid',windowsUser='Démo';
 const hosts=Array.from({length:2000},(_,i)=>({name:'POSTE-'+String(i+1).padStart(4,'0'),uuid:'ID-'+i,
  version:'2.6.1',status:i%2?'OK':'ERROR',reachable:i%3===0?'OK':'DISCONNECTED',site:i%4?'VA':'AB',os:'Windows 11',audit:i%10?'OK':'ERROR'}));
 const emit=(action,data)=>setTimeout(()=>callbacks.forEach(f=>f({data:{action,data,ok:true}})),20);
 window.calls=[];window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')callbacks.push(fn)},
  postMessage(req){
   const {action,op}=req;window.calls.push(op||action);
   if(action==='Init')return emit(action,{api:true,page:'Requetes',accounts:[],active:'',target:'',connection:{server,windowsUser}});
   if(action==='Api'&&op==='probe')return emit(action,{server,windowsUser});
   if(action==='Api'&&op==='connect')return emit(action,{server,user:windowsUser,hosts,revision:7});
   if(action==='Api'&&op==='reports')return emit(action,{reports:[{id:'73',name:'Logiciels des postes'},{id:'805',name:'Paquets en retard'},{id:'0',name:'Ancien'}]});
   if(action==='Api'&&op==='report')return emit(action,{columns:['host_uuid','Incidents'],values:[['ID-3','7'],['ID-4','18'],['ID-5','11']]});
   if(action==='ApiLogout')return emit(action,{});
   throw new Error('Appel non attendu '+action+'/'+op)
  }
 }
}
(async()=>{
 const html=fs.readFileSync(path.join(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1366,height:920},locale:'fr-FR'});
  const errors=[];page.on('pageerror',err=>errors.push(err.message));
  page.setDefaultTimeout(6000);await page.route('**/*',r=>{errors.push('Requête imprévue');return r.abort()});
  await page.setContent(html.replace('<script>',()=>'<script>('+fixture.toString()+')()</script><script>'));
  const ready=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  const id=k=>page.locator('#'+k),click=async k=>{await id(k).click();await ready()};
  const shot=async n=>{if(process.env.WX_SCREENS)await page.screenshot({path:path.join(process.env.WX_SCREENS,n+'.png')})};
  await page.waitForFunction(()=>window.calls.includes('probe'));await ready();
  await click('apiOpen');await click('apiSubmit');
  await click('qbCatalogue');
  assert.equal(await id('qbApiRows').locator('details').count(),await page.evaluate(()=>wxApiCatalog.length));
  await id('qbMethod').selectOption('GET');await id('qbApiSearch').fill('reporting_list');
  assert.equal(await id('qbApiRows').locator('details').count(),1);
  await id('qbApiRows').locator('summary').click();
  assert.deepEqual(await page.evaluate(()=>calls),['Init','probe','connect']);
  await click('qbCreate');await id('qbTemplate').selectOption('error');await click('qbAdd');
  const rule=id('qbRules').locator('.qb-rule').nth(1);
  await rule.locator('select').first().selectOption('14');await rule.locator('input').fill('AB');
  await id('qbSort').selectOption('0');await id('qbOrder').selectOption('desc');await click('qbApply');
  assert.match((await id('q-count').innerText()).replace(/\s/g,''),/^500\/2000/);
  assert.match(await id('q-rows').locator('tr').first().innerText(),/POSTE-1997/);
  assert(await id('qbCopySql').isDisabled());
  await id('qbName').fill('Postes à reprendre');await click('qbSave');
  await id('qbMode').selectOption('any');await click('qbApply');
  assert.match((await id('q-count').innerText()).replace(/\s/g,''),/^1000\/2000/);
  await rule.locator('select').first().selectOption('9');await rule.locator('input').fill("O'Neil");
  assert.match(await id('qbCode').textContent(),/h\.computer_ad_site.*E'O''Neil'/);
  await id('qbSaved').selectOption('');await id('qbSaved').selectOption('1');await click('qbApply');
  // Le serveur WAPT répond « OK » ou « DISCONNECTED ». Même résultat que le tableau de bord.
  await id('qbTemplate').selectOption('offline');await click('qbApply');
  assert.match((await id('q-count').innerText()).replace(/\s/g,''),/^1333\/2000/,'Exemple « Postes hors ligne »');
  await id('qbSaved').selectOption('');await id('qbSaved').selectOption('1');await click('qbApply');
  await page.evaluate(()=>document.getElementById('main').scrollTop=0);await shot('Assistant');
  for(const width of [1366,800,540]){
   await page.setViewportSize({width,height:900});
   assert(await id('main').evaluate(el=>el.scrollWidth<=el.clientWidth+1),'Débordement '+width)
  }
  await page.setViewportSize({width:1366,height:920});
  await click('q-postes');assert.equal(await id('machineCount').getAttribute('data-count'),'500');
  await require('./navigation')(page,'Requetes');await click('qbCatalogue');await click('qbServerReports');
  assert.deepEqual(await page.evaluate(()=>calls),['Init','probe','connect','reports']);
  assert.equal(await id('repSelect').locator('option').count(),4);assert(await id('repSelect').locator('option[value="0"]').isDisabled());
  await id('repSearch').fill('paquets');await id('repSelect').selectOption('805');
  assert.equal(await id('q-argument').inputValue(),'805');
  await click('q-run');await click('qbCreate');await click('qbAdd');
  const row=id('qbRules').locator('.qb-rule').first();
  await row.locator('select').first().selectOption('1');await row.locator('select').last().selectOption('gt');
  await row.locator('input').fill('10');await click('qbApply');
  assert.equal(await id('q-rows').locator('tr').count(),2);assert(await id('qbSql').isHidden());
  await click('apiOpen');await click('apiLogout');
  assert.equal(await id('qbSaved').locator('option').count(),1);assert.equal(await id('repSelect').locator('option[value="805"]').count(),0);
  assert.deepEqual(errors,[]);console.log('Assistant · choix des rapports autorisés, répertoire sans appel, 2 000 lignes, ET/OU, SQL, modèles, critères numériques, passage dans Postes et déconnexion.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exit(1)});
