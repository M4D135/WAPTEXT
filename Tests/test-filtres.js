'use strict';
// Références de poste et groupes fictifs, sans accès réseau ni opération WAPT.
const fs=require('node:fs'),path=require('node:path');
const assert=require('node:assert/strict');
const {chromium}=require('playwright');

function bridge(){
 window.calls=[];window.network=[];window.resets=0;
 const listeners=[];
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')listeners.push(fn)},
  postMessage(v){
   if(v.action!=='Init'){network.push(v.action);return}
   setTimeout(()=>listeners.forEach(fn=>fn({data:{ok:true,action:'Init',data:{page:'Parc',active:'',accounts:[],target:''}}})),10)
  }
 };
}
function setup(){
 const render=wxPanorama.render;
 wxPanorama.render=(data,rows,days)=>{window.standard=rows.length;render(data,rows,days)};
 window.wxSource={...wxSource,list:names=>calls.push(['list',names]),prepare:names=>calls.push(['prepare',names]),open:h=>calls.push(['open',h.uuid])};
 window.emit=(name,detail)=>window.dispatchEvent(new CustomEvent(name,{detail}));
 window.addEventListener('wxGroupsReset',()=>resets++);
 window.load=()=>{
  const now=Date.now();
  const hosts=Array.from({length:2000},(_,i)=>Object.freeze({
   uuid:'test-'+i,name:'PC-'+String(i+1).padStart(4,'0'),site:i%2?'Sud':'Nord',status:i%3?'OK':'ERROR',
   version:'2.6.1',reachable:i%2===0,contact:new Date(now-(i%5?2:60)*86400000).toISOString()
  }));
  window.data={hosts:Object.freeze(hosts),server:'https://test.invalid',user:'Test'};
  window.a={id:'a',title:'Groupe A',hosts:hosts.slice(0,120)};
  window.b={id:'b',title:'Groupe B',hosts:[...hosts.slice(80,200),hosts[80],{...hosts[204]}]};
  emit('wxData',data)
 };
 load();resets=0;
}
(async()=>{
 const file=path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html');
 const html=fs.readFileSync(file,'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try {
  const page=await browser.newPage({viewport:{width:1250,height:920},locale:'fr-FR'});
  const faults=[];
  page.on('pageerror',err=>faults.push(err.message));
  page.on('request',req=>faults.push('Requête imprévue '+req.url()));
  await page.route('**/*',r=>r.abort());page.setDefaultTimeout(6000);
  await page.setContent(html.replace('<script>',()=>'<script>('+bridge.toString()+')()</script><script>'));
  await page.waitForFunction(()=>window.wxDashboard?.setGroups&&!window.wxBusy?.());
  await page.evaluate(setup);
  const db=page.locator('#dashboard'),banner=db.locator('#dash-groups');
  const run=fn=>page.evaluate(fn);
  const count=async()=>Number(await db.locator('.db-count').getAttribute('data-count'));
  const click=name=>db.getByRole('button',{name,exact:true}).click();
  const rows=db.locator('.db-table tbody tr');
  const query=page.locator('#dash-query'),scope=page.locator('#dash-scope'),site=page.locator('#dash-site');
  const clear='Effacer les filtres',remove='Retirer le filtre des widgets';
  const postes=async(n,title)=>{
   await click('Afficher dans Postes');
   assert(await page.isVisible('#Postes'));
   assert.equal(Number(await page.getAttribute('#machineCount','data-count')),n);
   assert.match(await page.textContent('#machineScopeName'),title);
   assert.deepEqual(await run(()=>wxPostes.selected()),[]);
   assert.equal(Number(await page.getAttribute('#machineSelected','data-count')),0);
   await page.locator('nav [data-go="Parc"]').click()
  };
  assert.equal(await count(),2000);assert(await banner.isHidden());
  // Conserver une sélection Postes indépendante de la table du tableau de bord.
  await run(()=>document.querySelector('#machines tbody input[type=checkbox]').click());
  const posted=await run(()=>wxPostes.selected().map(h=>h.uuid));
  assert.equal(posted.length,1);
  await query.fill('PC-');await site.selectOption('Nord');await scope.selectOption('stale');
  assert.equal(await count(),200);
  await run(()=>wxDashboard.setGroups([a],'union'));
  assert.equal(await query.inputValue(),'');assert.equal(await site.inputValue(),'');assert.equal(await scope.inputValue(),'all');
  assert.equal(await count(),120);assert.equal(await rows.count(),50);assert.equal(await run(()=>standard),2000);
  assert(await banner.isVisible());assert.match(await banner.innerText(),/Groupe A/);
  assert(await db.getByRole('button',{name:'Mémoriser'}).isDisabled());
  await run(()=>wxDashboard.setGroups([a,b],'union'));
  assert.match(await banner.innerText(),/Union/);assert.match(await banner.innerText(),/200 postes/);
  assert.equal(await count(),200);assert.equal(await page.getAttribute('#dash-page','max'),'4');
  await click('Page suivante');assert.equal(await rows.first().locator('button').innerText(),'PC-0051');
  await click('Vers Liste WAPT');assert.deepEqual(await run(()=>calls.at(-1)),['list',Array.from({length:200},(_,i)=>'PC-'+String(i+1).padStart(4,'0'))]);
  await site.selectOption('Sud');
  assert.equal(await count(),100);assert.equal(await run(()=>standard),1000);
  await run(()=>wxDashboard.setGroups([a,b],'intersection'));
  assert.equal(await count(),20);assert.equal(await site.inputValue(),'Sud');
  assert.match(await banner.innerText(),/Intersection/);assert.match(await banner.innerText(),/40 postes/);
  assert.equal(await page.inputValue('#dash-page'),'1');
  await click('Préparer le bilan Windows');
  assert.deepEqual(await run(()=>calls.at(-1)),['prepare',Array.from({length:20},(_,i)=>'PC-'+String(82+2*i).padStart(4,'0'))]);
  await rows.first().click();assert.deepEqual(await run(()=>calls.at(-1)),['open','test-81']);
  assert.deepEqual(await run(()=>wxPostes.selected().map(h=>h.uuid)),posted);
  assert.equal(await run(()=>data.hosts.length),2000);
  await postes(20,/Groupe A ∩ Groupe B.*Site Sud/);
  await site.selectOption('');await run(()=>wxDashboard.setGroups([a,b],'union'));
  await click('Page suivante');await postes(200,/Groupe A ∪ Groupe B/);
  await click(remove);assert.equal(await run(()=>resets),1);
  assert.equal(await query.inputValue(),'PC-');assert.equal(await site.inputValue(),'Nord');assert.equal(await scope.inputValue(),'stale');
  assert.equal(await count(),200);assert(await banner.isHidden());
  await postes(200,/Contact ancien.*Site Nord/);
  await run(()=>wxDashboard.setGroups([b],'union'));await run(()=>wxDashboard.setGroups([],'intersection'));
  assert.equal(await count(),200);assert.equal(await run(()=>resets),1);
  await run(()=>wxDashboard.setGroups([a,{id:'vide',title:'Groupe vide',hosts:[]}],'intersection'));
  assert.equal(await count(),0);assert(await db.getByRole('button',{name:'Vers Liste WAPT'}).isDisabled());
  assert(await db.getByRole('button',{name:'Afficher dans Postes'}).isDisabled());
  assert(await db.getByRole('button',{name:'Préparer le bilan Windows'}).isDisabled());
  await click(clear);assert.equal(await count(),2000);assert.equal(await run(()=>resets),2);assert(await banner.isHidden());
  assert.equal(await scope.inputValue(),'all');assert.equal(await site.inputValue(),'');
  await postes(2000,/Tableau de bord/);
  await run(()=>wxDashboard.setGroups([{...a,title:'<img src=x>'+'É'.repeat(160)}],'union'));
  assert.equal(await banner.locator('img').count(),0);
  for(const width of [1250,840,610,440]){
   await page.setViewportSize({width,height:900});
   assert(await db.evaluate(n=>n.scrollWidth<=n.clientWidth+1),'Débordement du filtre à '+width+' px')
  }
  await run(()=>{window.oldGroup=a;load()});assert(await banner.isHidden());assert.equal(await run(()=>resets),3);
  assert.equal(await count(),2000);
  await run(()=>wxDashboard.setGroups([oldGroup],'union'));assert.equal(await count(),0);
  await run(()=>wxDashboard.setGroups([a],'union'));assert.equal(await count(),120);
  await run(()=>{emit('wxLogout');emit('wxClear')});
  assert.equal(await run(()=>resets),4);assert.equal(await count(),0);assert.equal(await rows.count(),0);
  assert(await banner.isHidden());assert(!((await banner.textContent()).includes('Groupe A')));
  assert.deepEqual(await run(()=>network),[]);assert.deepEqual(faults,[]);
  console.log('Filtres du tableau de bord OK. 2 000 postes, union, intersection, affinement, restauration, pages, transferts, sélection indépendante, actualisation et déconnexion.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err.stack);process.exitCode=1});
