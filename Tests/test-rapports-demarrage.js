'use strict';
// Pont simulé. La seule opération de reporting autorisée ici est la liste des titres.
const assert=require('node:assert/strict');
const fs=require('node:fs'),path=require('node:path');
const {chromium}=require('playwright');
const goToPage=require('./navigation');

function bridge(scenario){
 const callbacks=[],server='https://wapt.example.invalid',windowsUser='Démo';
 const portable=scenario==='portable';
 const pin={id:'817',title:'Rapport 817',size:'compact',summary:true,config:{type:'bar',group:'Lignes',period:'value',metric:'count',value:'',limit:10}};
 const hosts=[{name:'PC-01',uuid:'00000000-0000-4000-8000-000000000001',status:'OK',reachable:true}];
 window.calls=[];window.alerts=[];window.lists=0;
 // Conserver aussi les alertes remplacées immédiatement par un message de succès.
 const footer=document.getElementById('footer');
 new MutationObserver(records=>{
  for(const kind of [...records.map(r=>r.oldValue),footer.dataset.kind])
   if(kind==='warn'||kind==='error')alerts.push(kind)
 }).observe(footer,{attributes:true,attributeFilter:['data-kind'],attributeOldValue:true});
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')callbacks.push(fn)},
  postMessage({action,op,pins}){
   const reply=data=>setTimeout(()=>{
    callbacks.forEach(fn=>fn({data:{action,data,ok:true}}));
    if(op==='reports')lists++
   },12);
   calls.push(op||action);
   if(action==='Init')return reply({api:true,reportDirectory:true,page:'Requetes',accounts:[],active:'',pins:[],portableSave:portable,portablePins:portable?[pin]:[],connection:{server,windowsUser}});
   if(action==='ApiLogout')return reply({});
   if(action==='SavePins')return reply({pins:pins.map(p=>({...p,server,user:windowsUser}))});
   if(action==='Api'&&op==='probe')return reply({server,windowsUser});
   if(action==='Api'&&op==='connect')return reply({server,user:windowsUser,hosts,revision:7});
   if(action==='Api'&&op==='reports'){
    if(!lists&&scenario==='refus')return reply({error:'Accès refusé par WAPT (403).',closed:false});
    if(!lists)return reply({reports:[{id:'817',name:'Parc des terminaux'},{id:'99',name:'Rapport 99',titleStatus:'missing'}],warning:'1 sans titre'});
    return reply({reports:[{id:'817',name:'Terminaux portables'}],warning:''})
   }
   throw Error('Commande imprévue '+action+' '+op)
  }
 }
}

(async()=>{
 const html=fs.readFileSync(path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  for(const scenario of ['connexion','refus','manuel','portable']){
   const page=await browser.newPage({viewport:{width:1420,height:940},locale:'fr-FR'});
   const errors=[];
   page.setDefaultTimeout(6000);
   page.on('pageerror',err=>errors.push(err.message));
   await page.route('**/*',r=>{errors.push('Requête imprévue');return r.abort()});
   await page.setContent(html.replace('<script>',()=>'<script>('+bridge.toString()+')('+JSON.stringify(scenario)+')</script><script>'));
   const ready=()=>page.waitForFunction(()=>window.wxBusy&&!wxBusy());
   const click=async selector=>{await page.click(selector);await ready()};
   const read=async n=>{
    await page.waitForFunction(n=>lists>=n,n);await ready();
    assert.equal(await page.evaluate(()=>calls.filter(v=>v==='reports').length),n,scenario)
   };
   const option=page.locator('#repSelect option[value="817"]');
   await page.waitForFunction(()=>calls.includes('probe'));await ready();
   assert.deepEqual(await page.evaluate(()=>calls),['Init','probe']);
   if(scenario==='manuel'){
    await click('[data-query-op="report"]');await click('#repLoad')
   }else await click('#apiOpen');
   await click('#apiSubmit');await read(1);
   assert.deepEqual(await page.evaluate(()=>calls),['Init','probe','connect','reports']);
   assert.deepEqual(await page.evaluate(()=>alerts),[],scenario);
   assert.equal(await page.evaluate(()=>wxSource.current()?.revision),7);
   if(scenario!=='manuel')await click('[data-query-op="report"]');
   if(scenario==='refus'){
    assert.equal(await option.count(),0);
    assert.match(await page.textContent('#repInfo'),/403/);
    await click('#repLoad');await read(2);
    assert.match(await option.textContent(),/Terminaux portables/)
   }else{
    assert.match(await option.textContent(),/Parc des terminaux/);
    assert.match(await page.textContent('#repInfo'),/sans titre/i);
    await page.fill('#repSearch','terminaux');await page.selectOption('#repSelect','817');
    assert.equal(await page.inputValue('#q-argument'),'817')
   }
   if(scenario==='portable'){
    await goToPage(page,'Parc');
    const heading=page.locator('#pinGrid [data-pin-id="817"] h3');
    assert.equal(await heading.textContent(),'Parc des terminaux');
    await click('#pinAdd');await page.fill('#widgetSearch','terminaux');
    await click('#widgetReportsLoad');await read(2);
    assert.equal(await page.inputValue('#widgetSearch'),'terminaux');
    assert.equal(await page.textContent('#widgetCatalogue [data-report-id="817"] h3'),'Terminaux portables');
    await page.keyboard.press('Escape');
    assert.equal(await heading.textContent(),'Terminaux portables');
    assert.deepEqual(await page.evaluate(()=>calls),['Init','probe','connect','reports','reports']);
    await goToPage(page,'Requetes')
   }
   if(scenario==='connexion'){
    await goToPage(page,'Parc');await click('#pinAdd');
    assert.equal(await page.textContent('#widgetCatalogue [data-report-id="99"] h3'),'Rapport 99');
    await page.fill('#widgetSearch','#817');
    assert.equal(await page.textContent('#widgetCatalogue [data-report-id="817"] h3'),'Parc des terminaux');
    await click('#widgetCatalogue [data-add="817"]');
    assert.equal(await page.textContent('#pinGrid [data-pin-id="817"] h3'),'Parc des terminaux');
    await goToPage(page,'Supervision');await click('#sv-edit');
    await page.locator('#Supervision').getByRole('button',{name:'Ajouter un widget',exact:true}).first().click();
    assert.match(await page.textContent('.sv-modal [aria-label="Indicateur"] option[value="pin-817"]'),/Parc des terminaux/);
    await page.keyboard.press('Escape');
    await goToPage(page,'Requetes');
    assert.deepEqual(await page.evaluate(()=>calls),['Init','probe','connect','reports','SavePins']);
    await click('#repLoad');await read(2);
    assert.match(await option.textContent(),/Terminaux portables/);
    await goToPage(page,'Parc');await click('#pinAdd');
    assert.equal(await page.textContent('#widgetCatalogue [data-report-id="817"] h3'),'Terminaux portables');
    await page.keyboard.press('Escape');
    await goToPage(page,'Requetes')
   }
   await click('#apiOpen');await click('#apiLogout');
   assert.equal(await option.count(),0);
   assert.equal(await page.inputValue('#repSearch'),'');
   assert.equal(await page.evaluate(()=>wxSource.current()),null);
   assert.equal(await page.evaluate(()=>wxReports.list()),null);
   assert.equal(await page.evaluate(()=>calls.includes('report')),false);
   await read(scenario==='manuel'?1:2);
   assert.deepEqual(errors,[],scenario);
   await page.close()
  }
  console.log('Titres des rapports au démarrage, épingle et supervision, relance, refus, connexion depuis les rapports et déconnexion vérifiés sans exécution.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exit(1)});
