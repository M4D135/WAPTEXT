'use strict';
// Recette hors ligne de la WebView assemblée. Le pont, les 3 000 postes et le
// calcul des vagues sont synthétiques. Le navigateur mesure uniquement la page.
const fs=require('node:fs'),path=require('node:path'),os=require('node:os');
const assert=require('node:assert/strict'),{chromium}=require('playwright');
const source=path.resolve(__dirname,process.argv[2]||'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html');
const cycles=20;
function bridge(){
 const callbacks=[],server='https://wapt.example.invalid',windowsUser='session-fictive';
 const b=window.benchVues={revision:0,counts:{},events:{},issues:[]};
 const hosts=Array.from({length:3000},(_,i)=>{
  const name='PC-'+String(i+1).padStart(4,'0'),site=['AA','AB','AC','AD','AE'][i%5];
  return {name,site,businessSite:site,fqdn:name.toLowerCase()+'.example.invalid',status:i%9?'OK':'TO-UPGRADE',
   version:'2.6.1',reachable:true,audit:'OK',os:i%8?'Windows 11':'Windows 10',model:i%3?'Bureau':'Portable',
   ip:'192.0.2.'+(i%249+1),ou:'OU='+site,inventory:'2026-12-01T10:11:12',contact:'2026-12-28T10:11:12'}
 });
 const hit=(obj,k)=>obj[k]=(obj[k]||0)+1;
 for(const ev of ['wxData','wxClear','wxLogout','wxSelection','wxPage'])window.addEventListener(ev,()=>hit(b.events,ev));
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')callbacks.push(fn)},
  postMessage(q){
   const {action,op}=q,k=action==='Api'?op:action;
   hit(b.counts,k);
   const send=data=>setTimeout(()=>{
    if(k==='connect')b.received=performance.now();
    callbacks.forEach(fn=>fn({data:{action,data,ok:true}}))
   },0);
   if(k==='Init')return send({api:true,views:[],pins:[],page:'Postes',accounts:[],active:'',target:'',
    connection:{server,source:'Simulation',windowsUser}});
   if(k==='probe')return send({server,windowsUser});
   if(k==='connect'){
    if(!q.sso)b.issues.push('Connexion inattendue');
    const revision=++b.revision;
    return send({revision,user:windowsUser,server,stamp:'28/12/2026 10:11',hosts:hosts.map((h,i)=>({...h,
     uuid:'00000000-0000-4000-8000-'+String(revision*10000+i).padStart(12,'0')}))})
   }
   if(k==='ApiLogout')return send({});
   if(k==='SaveStyle')return send({style:q.style});
   if(k==='Waves'){
    const {revision,indices,pilot,size}=q;
    if(revision!==b.revision||indices.length!==3000||indices.some((v,i)=>i!==v)||pilot!==5||size!==50||q.mode!=='order')
     b.issues.push('Périmètre des vagues incohérent');
    const waves=[];
    for(let i=0;i<indices.length;){
     const rows=indices.slice(i,i+(i?50:5));
     waves.push({title:i?'Vague '+waves.length:'Pilote',sites:5,online:rows.length,indices:rows});
     i+=rows.length
    }
    return send({revision,total:indices.length,excluded:[],offline:[],waves})
   }
   b.issues.push('Demande inattendue '+k);send({})
  }
 }
}
async function runCycle(i){
 const b=window.benchVues,metrics={},events={...b.events},$=id=>document.getElementById(id);
 const check=(v,what)=>{if(!v)throw Error('Cycle '+i+' · '+what+' · '+JSON.stringify([b.counts,b.events,b.issues]))};
 const click=id=>{const el=$(id);check(el&&!el.disabled&&el.getClientRects().length,id+' inaccessible');el.click()};
 const count=id=>+$(id).dataset.count;
 const rows=()=>document.querySelectorAll('#machineTable tbody tr.cx-host');
 const first=()=>rows()[0]?.querySelector('button').textContent.trim();
 const now=()=>performance.now(),round=n=>+n.toFixed(2);
 const frame=()=>new Promise(resolve=>requestAnimationFrame(resolve));
 // Deux cadres successifs conformes après l'action, dont un rendu entre eux.
 async function measure(name,run,ready){
  const t=now();run();let stable=0;
  while(stable<2){
   await frame();
   stable=!wxBusy()&&ready()?stable+1:0;
   check(now()-t<7000,'attente '+name)
  }
  metrics[name]=round(now()-t)
 }
 async function login(revision){
  const start=now();click('apiOpen');await frame();
  while(wxBusy()){check(now()-start<10000,'attente du dialogue');await frame()}
  await measure('connexion',()=>click('apiSubmit'),()=>wxSource.current()?.revision===revision&&count('machineCount')===3000&&rows().length===50&&first()==='PC-0001');
  metrics.receptionTableau=round(now()-b.received);
  check(!count('machineSelected')&&!wxPostes.selected().length&&!$('machineQuery').value,'sélection ou filtre conservé');
  const ids=new Set(wxSource.current().hosts.map(h=>h.uuid));
  check(ids.size===3000&&ids.has('00000000-0000-4000-8000-'+String(revision*10000).padStart(12,'0')),'doublon ou réponse périmée')
 }
 // Mêmes conditions qu’aux mesures publiées : des pages de cinquante lignes, pas le défilement continu.
 if(!i){const size=$('machineSize');size.value='50';size.dispatchEvent(new Event('change'));await login(1);return metrics}
 check(wxSource.current().revision===i,'révision de début');
 const filter=$('machineQuery');
 await measure('filtre',()=>{filter.value='poste:PC-01';filter.dispatchEvent(new Event('input',{bubbles:true}))},
  ()=>count('machineCount')===100&&first()==='PC-0100'&&rows().length===50);
 await measure('page',()=>click('machineNext'),()=>first()==='PC-0150'&&$('machinePage').value==='2'&&rows().length===50);
 check(new Set([...rows()].map(r=>r.querySelector('button').title)).size===50,'doublon dans la page');
 await measure('fiche',()=>rows()[0].querySelector('button').click(),()=>$('target').value==='pc-0150.example.invalid'&&$('fcScope').textContent.includes('PC-0150')&&$('fcScope').getClientRects().length);
 window.show('Postes');click('machineReset');click('machineAll');
 check(count('machineSelected')===3000&&wxPostes.batchInfo().indices.length===3000,'sélection des postes');
 window.show('Lots');$('waveMode').value='order';$('waveMode').dispatchEvent(new Event('change'));
 await measure('simulationVagues',()=>click('waveBuild'),()=>$('waveNumber')?.options.length===61&&$('waveNames').textContent.split('\n').length===5);
 await measure('abandon',()=>click('waveDiscard'),()=>!$('wavePlan').textContent&&!$('waveNumber'));
 window.show('Postes');click('apiOpen');
 await measure('deconnexion',()=>click('apiLogout'),()=>!wxSource.current()&&!rows().length&&!count('machineSelected')&&!wxAdmin.targets().length);
 check(!$('target').value&&!$('wavePlan').textContent&&!$('machineQuery').value,'état conservé après déconnexion');
 await login(i+1);
 for(const k of ['connect','probe','ApiLogout','Waves'])check(b.counts[k]===i+Number(k==='connect'||k==='probe'),'compteur '+k);
 const delta=Object.fromEntries(Object.entries(b.events).map(([k,n])=>[k,n-(events[k]||0)]));
 for(const k of ['wxData','wxLogout','wxClear'])check(delta[k]===1,'événement '+k);
 for(const id of ['machineTable','machineQuery','cart','waveBuild','fcScope','apiDialog'])check(document.querySelectorAll('#'+id).length===1,'doublon '+id);
 check(!b.issues.length,'pont simulé');
 return {cycle:i,metrics,events:delta}
}
(async()=>{
 const html=fs.readFileSync(source,'utf8').replace('<script>',()=>'<script>('+bridge.toString()+')()</script><script>');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 const issues=[],raw=[];
 try{
  const page=await browser.newPage({viewport:{width:1460,height:910},locale:'fr-FR'});
  page.on('pageerror',err=>issues.push(err.message));
  await page.route('**/*',r=>{issues.push('Accès réseau imprévu');return r.abort()});
  page.setDefaultTimeout(7500);
  const cdp=await page.context().newCDPSession(page);
  await cdp.send('Performance.enable');
  await page.setContent(html);
  await page.waitForFunction(()=>window.benchVues?.counts.probe&&!window.wxBusy?.()&&window.wxPostes);
  const initial=await page.evaluate(runCycle,0);
  for(let i=1;i<=cycles;i++){
   const row=await page.evaluate(runCycle,i);
   await cdp.send('HeapProfiler.collectGarbage');
   const {metrics}=await cdp.send('Performance.getMetrics');
   row.heapBytes=metrics.find(x=>x.name==='JSHeapUsedSize').value;
   row.dom=await cdp.send('Memory.getDOMCounters');
   assert.deepEqual(issues,[]);
   if(raw.length)assert.deepEqual(row.events,raw[0].events,'variation du nombre d’événements');
   raw.push(row)
  }
  const summary={};
  for(const name of Object.keys(raw[0].metrics)){
   const values=raw.map(r=>r.metrics[name]).sort((a,b)=>a-b);
   summary[name]={p50:values[9],p95:values[18],max:values[19]}
  }
  const counts=await page.evaluate(()=>benchVues.counts);
  console.log(JSON.stringify({os:os.platform(),release:os.release(),arch:os.arch(),chrome:browser.version(),node:process.version,
   scenario:'3 000 postes synthétiques, pont et calcul des vagues simulés. Chromium headless hors ligne, deux cadres conformes, tas JS après GC hors chronométrage.',
   unit:'ms',percentiles:'rang supérieur',cycles,errors:0,counts,initial,summary,raw},null,2))
 }catch(err){
  console.error(JSON.stringify({completed:raw.length,error:String(err),issues}));process.exitCode=1
 }finally{await browser.close()}
})().catch(err=>{console.error(err.message);process.exitCode=1});
