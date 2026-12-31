'use strict';
// Mesure de Postes sur un parc fictif : ouverture de la page, réception du relevé, tri, recherche,
// sélection et défilement. node bench-postes.js [page.html] [nombre de postes]
// Le navigateur mesure la page seule. Ni le réseau, ni WebView2, ni Windows ne sont mesurés.
const fs=require('node:fs'),path=require('node:path'),os=require('node:os'),assert=require('node:assert/strict');
const {chromium}=require('playwright'),{parc}=require('./parc-postes');
const source=path.resolve(process.argv[2]||path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'));
const count=Number(process.argv[3])||10000,cycles=Number(process.env.CYCLES)||7;
function bridge(hosts){
 const listeners=[],b=window.banc={hosts,received:0,revision:0,frames:[]};
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')listeners.push(fn)},
  postMessage(q){
   const op=q.op||q.action,emit=data=>setTimeout(()=>{
    if(op==='connect')b.received=performance.now();
    listeners.forEach(fn=>fn({data:{action:q.action,ok:true,data,rid:q.rid}}))
   },0),server='https://wapt.exemple.invalid',windowsUser='technicien';
   if(op==='Init')return emit({api:true,page:'Postes',views:[],pins:[],accounts:[],active:'',target:'',style:{},connection:{server,source:'Simulation',windowsUser}});
   if(op==='probe')return emit({server,windowsUser});
   if(op==='connect')return emit({revision:++b.revision,user:windowsUser,server,stamp:'30/12/2026 18:24:00',hosts:structuredClone(b.hosts)});
   if(q.action==='SaveStyle')return emit({style:q.style});
   emit({})
  }
 }
}
// Exécuté dans la page. Une mesure s’arrête au deuxième cadre conforme.
async function run(cycles){
 const $=id=>document.getElementById(id),now=()=>performance.now(),frame=()=>new Promise(r=>requestAnimationFrame(r));
 const rows=()=>document.querySelectorAll('#machineTable tbody tr:not(.tw-space)').length,total=()=>Number($('machineCount').dataset.count);
 const out={};
 async function measure(name,act,ready){
  const t=now();act();let good=0;
  while(good<2){await frame();good=!wxBusy()&&ready()?good+1:0;if(now()-t>30000)throw Error('attente '+name)}
  (out[name]??=[]).push(now()-t)
 }
 const sort=key=>[...document.querySelectorAll('#machineTable thead button')].find(b=>b.getAttribute('aria-label')==='Trier par '+key);
 const type=text=>{const q=$('machineQuery');q.value=text;q.dispatchEvent(new Event('input',{bubbles:true}))};
 const holder=$('machineTable').closest('.tw-holder,.pc-holder');
 for(let i=0;i<cycles;i++){
  if(!$('apiDialog').open)$('apiOpen').click();
  await frame();while(wxBusy())await frame();
  await measure('connexion',()=>$('apiSubmit').click(),()=>total()===banc.hosts.length&&rows()>0);
  (out.reception??=[]).push(now()-banc.received);
  show('Postes');await frame();
  for(const [name,key] of [['tri nom','Poste'],['tri contact','Dernier contact'],['tri utilisateur','Utilisateur'],['tri utilisateur inverse','Utilisateur']])
   await measure(name,()=>sort(key).click(),()=>!!sort(key).closest('[aria-sort]'));
  await measure('recherche texte',()=>type('compte0042'),()=>total()>0&&total()<100);
  await measure('recherche site et état',()=>type('site:ab statut:erreur'),()=>total()>0&&total()<400);
  await measure('retour au parc',()=>type(''),()=>total()===banc.hosts.length);
  await measure('tout cocher',()=>$('machineAll').click(),()=>Number($('machineSelected').dataset.count)===banc.hosts.length);
  await measure('tout décocher',()=>$('machineClear').click(),()=>Number($('machineSelected').dataset.count)===0);
  // Défilement : soixante pas, un par cadre, sur toute la hauteur de la liste.
  const steps=60,span=holder.scrollHeight-holder.clientHeight;let last=now();holder.scrollTop=0;await frame();last=now();
  for(let k=1;k<=steps;k++){holder.scrollTop=span*k/steps;await frame();const t=now();(out.cadre??=[]).push(t-last);last=t}
  if(!document.querySelector('.tw-holder'))for(let k=0;k<20;k++)await measure('page suivante',()=>$('machineNext').click(),()=>rows()>0);
  if(i<cycles-1){$('apiOpen').click();await frame();$('apiLogout').click();while(wxBusy()||wxSource.current())await frame()}
 }
 return {out,rows:rows(),nodes:$('machines').querySelectorAll('*').length,all:document.querySelectorAll('*').length}
}
(async()=>{
 const hosts=parc(count,Date.parse('2026-12-30T17:24:00Z')),browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 const url='https://waptext.invalid/index.html',body=fs.readFileSync(source,'utf8'),starts=[];
 try{
  let last;
  // Premier affichage : page neuve à chaque fois, sans parc.
  for(let i=0;i<cycles;i++){
   if(last)await last.context().close();
   const context=await browser.newContext({viewport:{width:1366,height:768},locale:'fr-FR'}),page=last=await context.newPage(),faults=[];
   page.on('pageerror',e=>faults.push(e.message));page.setDefaultTimeout(120000);
   await page.addInitScript(bridge,i<cycles-1?[]:hosts);
   await page.route('**/*',r=>r.request().url()===url?r.fulfill({contentType:'text/html; charset=utf-8',body}):r.abort());
   await page.goto(url);await page.waitForFunction(()=>window.wxPostes&&!wxBusy()&&performance.getEntriesByName('first-contentful-paint').length);
   starts.push(await page.evaluate(()=>{const n=performance.getEntriesByType('navigation')[0],p=performance.getEntriesByName('first-contentful-paint')[0];return {scripts:n.domContentLoadedEventEnd-n.responseEnd,affichage:p.startTime-n.responseEnd}}));
   assert.deepEqual(faults,[])
  }
  const cdp=await last.context().newCDPSession(last),r=await last.evaluate(run,cycles);
  await cdp.send('Performance.enable');await cdp.send('HeapProfiler.collectGarbage');
  const heap=(await cdp.send('Performance.getMetrics')).metrics.find(m=>m.name==='JSHeapUsedSize').value;
  const stat=list=>{const v=[...list].sort((a,b)=>a-b),at=q=>+v[Math.min(v.length-1,Math.ceil(q*v.length)-1)].toFixed(1);return {median:at(.5),p95:at(.95),max:at(1)}};
  const summary={'premier affichage':stat(starts.map(s=>s.affichage)),'code de la page':stat(starts.map(s=>s.scripts))};
  for(const [k,v] of Object.entries(r.out))summary[k]=stat(v);
  console.log(JSON.stringify({page:path.basename(source),postes:count,cycles,load:os.loadavg().map(n=>+n.toFixed(1)),lignes:r.rows,noeudsPostes:r.nodes,noeudsPage:r.all,memoireMio:+(heap/1048576).toFixed(1),unite:'ms',summary},null,1))
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
