'use strict';
// Le pont simule uniquement les réponses du contrôleur local et un relevé fictif.
const {chromium}=require('playwright');
const assert=require('node:assert/strict');
const fs=require('node:fs'),path=require('node:path');
const goToPage=require('./navigation');

function bridge(){
 const callbacks=[],server='https://wapt.example.invalid',windowsUser='demo';
 const hosts=['ZZ','ZZ','YX','QQ'].map((code,i)=>({
  name:'PC-'+i,uuid:'00000000-0000-4000-8000-'+String(i+1).padStart(12,'0'),
  site:'AD-'+i,businessSite:code,nameSite:code,siteOrigin:'Nom du poste',
  siteName:i<2?'Ancienne agence':'',siteTown:'',reachable:true,status:'OK',version:'2.6.1',
  siteIssue:i===2?'Écart nom / OU':''
 }));
 const portablePins=[{id:'hosts-1',title:'Répartition',config:{type:'pie',group:'Site métier',value:'',metric:'count',period:'value',limit:10}}];
 window.calls=[];window.changes=[];
 window.addEventListener('wxData',({detail})=>{window.initial=detail;window.originalHosts=[...detail.hosts]});
 window.addEventListener('wxSiteCodesChanged',({detail})=>window.changes.push([...detail]));
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')callbacks.push(fn)},
  postMessage({action,op,module,form,revision}){
   const reply=data=>setTimeout(()=>callbacks.forEach(fn=>fn({data:{action,data,ok:true}})),8);
   window.calls.push(op||form?.op||action);
   if(action==='Init')return reply({api:true,page:'Requetes',accounts:[],active:'',portableSave:true,pins:[],portablePins,connection:{server,windowsUser}});
   if(action==='Api'&&op==='probe')return reply({server,windowsUser});
   if(action==='Api'&&op==='connect')return reply({server,user:windowsUser,hosts,revision:7,stamp:'01/02/2026 10:00'});
   if(action==='Studio'&&['Lieux','Pack'].includes(module)){
    const apply=module==='Lieux'?'applyPlaces':'applyPortable';
    const data={module,revision,html:'<form><button data-op="'+apply+'">Appliquer</button></form>'};
    if(form.op===apply){
     data.siteChanges=[0,1].map(i=>module==='Lieux'?[i,'YX','Rattachement ZZ → YX','Nouvelle agence','Rivage']:[i,'ZZ','Nom du poste','','']);
     // Nom YX dans l’OU ZZ : le code ne change pas, seul l’écart est réglé puis rétabli.
     data.siteChanges.push([2,'YX','Nom du poste','','',module==='Lieux'?'':'Écart nom / OU']);
     if(module==='Pack')data.prefs={pins:[],portablePins};
     if(window.stale)data.revision--
    }
    return reply(data)
   }
   throw Error('Commande inattendue '+action+' '+op)
  }
 }
}

(async()=>{
 const html=fs.readFileSync(path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1440,height:940},locale:'fr-FR'});
  const errors=[];
  page.setDefaultTimeout(6000);
  page.on('pageerror',err=>errors.push(err.message));
  await page.route('**/*',r=>{errors.push('Requête imprévue');return r.abort()});
  await page.setContent(html.replace('<script>',()=>'<script>('+bridge.toString()+')()</script><script>'));
  const ready=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  const nav=async id=>{await goToPage(page,id);await ready()};
  const apply=async op=>{await page.click('[data-op="'+op+'"]:visible');await ready()};
  const count=async(id,n)=>assert.equal(await page.getAttribute(id,'data-count'),String(n),id);
  const gaps=async n=>{
   const old=await page.inputValue('#machineSite');
   await page.selectOption('#machineSite','');await page.fill('#machineQuery','ecart:nom');await count('#machineCount',n);
   await page.fill('#machineQuery','');await page.selectOption('#machineSite',old)
  };
  const batch=async indices=>assert.deepEqual(await page.evaluate(()=>wxPostes.batchInfo()),{revision:7,indices});
  await page.waitForFunction(()=>window.calls.includes('probe'));await ready();
  await page.click('#q-run');await ready();await page.click('#apiSubmit');await ready();
  await page.waitForSelector('#q-rows tr');
  await page.fill('#q-search','Ancienne');await page.waitForFunction(()=>document.querySelectorAll('#q-rows tr').length===2);
  await nav('Parc');await page.click('#pinGrid .wc-item:has(span:text-is("ZZ"))');
  await page.selectOption('#dash-site','ZZ');await count('.db-count',2);
  await nav('Postes');await gaps(1);await page.selectOption('#machineSite','ZZ');await page.click('#machineAll');await batch([0,1]);
  // Une réponse d’un relevé précédent ne modifie aucune fiche.
  await nav('Lieux');await page.evaluate(()=>window.stale=true);await apply('applyPlaces');
  await batch([0,1]);assert.equal(await page.evaluate(()=>initial.hosts[0].businessSite),'ZZ');
  await page.evaluate(()=>window.stale=false);await apply('applyPlaces');
  // Le filtre devenu vide reste actif. Les coches masquées ne deviennent pas des cibles.
  await count('#machineSelected',2);await count('#machineCount',0);await batch([]);
  await count('.db-count',0);assert.equal(await page.inputValue('#dash-site'),'ZZ');
  assert.equal(await page.inputValue('#machineSite'),'ZZ');
  assert.equal(await page.locator('#q-rows tr').count(),0);
  await nav('Supervision');assert.equal(await page.textContent('[data-wid="w1"] .sv-number'),'0');
  // La catégorie cochée reste limitée aux deux fiches, même après fusion avec un troisième poste.
  await nav('Parc');await page.selectOption('#dash-site','YX');await count('.db-count',2);
  assert.equal(await page.getAttribute('#pinGrid .wc-item:has(span:text-is("YX"))','data-value'),'3');
  await page.click('#dash-group-all');await page.selectOption('#dash-site','YX');await count('.db-count',3);
  await nav('Requetes');await page.fill('#q-search','Rivage');await page.waitForSelector('#q-rows tr');
  assert.equal(await page.locator('#q-rows tr').count(),2);
  await nav('Postes');await gaps(0);await page.selectOption('#machineSite','YX');await count('#machineCount',3);await batch([0,1]);
  // Le lot contient deux fiches du site. Le transfert doit conserver ce sous-ensemble.
  await nav('Lots');await page.click('#machinePicked');await count('#machineCount',2);
  await page.selectOption('#machineSite','YX');await batch([0,1]);
  await nav('Pack');await apply('applyPortable');
  await count('#machineSelected',2);await count('#machineCount',0);await batch([]);
  await count('.db-count',1);assert.equal(await page.locator('#q-rows tr').count(),0);
  await nav('Postes');await page.selectOption('#machineSite','');await count('#machineCount',2);await batch([0,1]);
  assert.equal(await page.evaluate(()=>initial.hosts[2].siteIssue),'Écart nom / OU','Écart rétabli avec le retrait du lien');
  await page.fill('#machineQuery','site:ZZ');await count('#machineCount',2);
  await page.fill('#machineQuery','ville:Rivage');await count('#machineCount',0);await batch([]);
  assert(await page.evaluate(()=>initial===wxSource.current()&&originalHosts.every((h,i)=>h===initial.hosts[i]&&h.site==='AD-'+i)));
  assert.deepEqual(await page.evaluate(()=>changes),[[0,1],[0,1]]);
  assert.equal(await page.evaluate(()=>calls.filter(s=>s==='connect'||s==='hosts').length),1);
  assert.deepEqual(errors,[]);
  console.log('Rattachements locaux, filtres, épingles, requêtes, supervision et périmètre du lot vérifiés.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exit(1)});
