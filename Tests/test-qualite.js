'use strict';
// Parc WAPT fictif. Aucun outil Windows ou service externe n'est appelé.
const goToPage=require('./navigation');
const {chromium}=require('playwright');
const assert=require('node:assert/strict');
const fs=require('node:fs'),path=require('node:path');
function bridge(){
 const callbacks=[],server='https://wapt.exemple.invalid',user='Démo';
 const hosts=Array.from({length:2843},(_,i)=>{
  const name='PC-'+String(i).padStart(4,'0');
  return {name,fqdn:name.toLowerCase()+'.wxdemo.local',uuid:'abcd1234-0000-4000-8000-'+String(i).padStart(12,'0'),
   site:['Centre','Est','Ouest'][i%3],version:'2.6.1',status:'OK',reachable:i%2?'OK':'DISCONNECTED',
   contact:'2024-12-24T09:30:46.924102Z',inventory:'24/12/2024 09:00:00'}
 });
 const clean=structuredClone(hosts.slice(-100));
 hosts[1].uuid=' {'+hosts[0].uuid.toUpperCase()+'} ';hosts[2].uuid=hosts[0].uuid;
 hosts[3].uuid=hosts[4].uuid='poste-ancien';
 hosts[6].name='';hosts[6].fqdn=hosts[5].fqdn.toUpperCase()+'.';
 hosts[8].name=hosts[7].name.toLowerCase();hosts[8].fqdn=hosts[8].name+'.autre.wxdemo.local';
 hosts[9].uuid='';hosts[10].uuid='00000000-0000-0000-0000-000000000000';
 hosts[10].name=hosts[10].fqdn='';hosts[11].name=hosts[11].fqdn;
 hosts[12].fqdn='autre-nom.wxdemo.local';
 hosts[13].contact='31/02/2024 10:31:00';hosts[14].inventory=new Date(Date.now()+3*86400000).toISOString();
 hosts[15].inventory='2024-12-26 10:01:00+01:00';
 // Horodatages valides et cas limites, sans signalement intempestif.
 hosts[16].contact='2024-12-24T09:30Z';hosts[16].inventory='2024-12-25T10:30:00+01';
 hosts[17].contact='29/02/2024';hosts[17].inventory='2024-03-01 08:42:00';
 hosts[18].contact='';hosts[18].inventory=null;
 hosts[19].contact=1700000000;hosts[19].inventory='1700000000000';
 hosts[0].version=null;
 for(let i=20;i<90;i++)hosts[i].version=i%2?' ':'Non renseigné';
 let refresh=0;
 window.calls=[];window.errors=[];
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(type,fn){if(type==='message')callbacks.push(fn)},
  postMessage({action,op,sso}){
   window.calls.push(op||action);
   const send=data=>setTimeout(()=>callbacks.forEach(fn=>fn({data:{action,data,ok:true}})),12);
   if(action==='Init')return send({api:true,page:'Serveur',accounts:[],active:'',connection:{server,windowsUser:user}});
   if(action==='Api'&&op==='probe')return send({server,windowsUser:user});
   if(action==='Api'&&op==='connect'&&sso)return send({server,user,hosts,stamp:'28/12/2026 10:45:00'});
   if(action==='Api'&&op==='hosts'){
    if(++refresh===1){
     const current=structuredClone(clean);
     // Un UUID masqué car incohérent doit conserver le motif fourni par le lecteur.
     Object.assign(current[1],{name:'---',uuid:'',uuidIssue:'invalid'});
     for(const i of [3,67])Object.assign(current[i],{uuid:'paire',uuidIssue:'shared'});
     Object.assign(current[83],{uuid:'',uuidIssue:'missing'});
     return send({server,user,hosts:current,revision:2,warning:'Alerte UUID et autres signaux.',warningWithoutUuid:'Autre signal <em>texte</em>'})
    }
    return send({server,user,hosts:refresh===2?clean:[],revision:refresh+1})
   }
   if(action==='ApiLogout')return send({});
   window.errors.push(op||action);send({})
  }
 }
}
(async()=>{
 const html=fs.readFileSync(path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1440,height:1080},locale:'fr-FR'});
  const faults=[];
  page.setDefaultTimeout(5800);
  page.on('pageerror',err=>faults.push(err.message));
  await page.addInitScript(bridge);
  const url='https://waptext.invalid/index.html';
  await page.route('**/*',r=>{
   if(r.request().url()===url)return r.fulfill({contentType:'text/html; charset=utf-8',body:html});
   faults.push('Requête imprévue');return r.abort()
  });
  const click=key=>page.locator(key).click();
  const go=id=>goToPage(page,id);
  const ready=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  const count=async selector=>Number(await page.getAttribute(selector,'data-count'));
  const check=async (key,n)=>{
   await click('#qualityShow-'+key);
   assert(await page.isVisible('#Postes'));
   assert.match(await page.textContent('#machineScopeName'),/Qualité du parc/);
   assert.equal(await count('#machineCount'),n,key+' · toutes les fiches du contrôle');
   assert.equal(await count('#machineSelected'),0);
   assert.deepEqual(await page.evaluate(()=>wxAdmin.targets()),[]);
   assert.equal(await page.inputValue('#target'),'');
   assert.equal(await page.getAttribute('#machineTable','aria-rowcount'),String(n+1))
  };
  await page.goto(url);await page.waitForFunction(()=>window.calls.includes('probe'));await ready();
  assert(await page.isVisible('#serverDesk > #sv-can:first-of-type + #qualityDesk'));
  assert(await page.isHidden('#qualityBody'));await click('#qualityDesk summary');
  assert.match(await page.textContent('#qualityBody'),/Chargez/);
  assert.deepEqual(await page.evaluate(()=>window.calls),['Init','probe']);
  await click('#apiOpen');await click('#apiSubmit');await ready();
  assert.deepEqual(await page.evaluate(()=>{
   const hosts=['0'.repeat(32),'ffffffff-ffff-ffff-ffff-ffffffffffff','---',42,' {ID} ','id','ok'].map(uuid=>({uuid}));
   const report=wxUuid.audit({hosts});
   return hosts.map(h=>report.reasons.get(h)||'ok')
  }),['missing','invalid','invalid','invalid','shared','shared','ok']);
  assert.equal(await count('#qualityStatus'),85,'Un seul décompte par fiche');
  const checks={uuid:5,dns:2,short:4,missingId:2,invalidId:0,missingName:1,mismatch:1,agent:71,dates:2,order:1};
  for(const [key,n] of Object.entries(checks))assert.equal(await count('#qualityGrid [data-check="'+key+'"]'),n,key);
  assert.match(await page.textContent('#qualityGrid [data-check=uuid] small'),/2 groupes/);
  assert.match(await page.textContent('#qualityGrid [data-check=dns] small'),/1 groupe/);
  if(process.env.WX_SCREENS)await page.screenshot({path:path.join(process.env.WX_SCREENS,'Qualite.png')});
  await page.setViewportSize({width:780,height:850});
  assert(await page.evaluate(()=>['qualityDesk','qualityGrid','main'].every(id=>{
   const n=document.getElementById(id);return n.scrollWidth<=n.clientWidth+1
  })),'La carte doit tenir à 780 px');
  await click('#qualityDesk summary');assert(await page.isHidden('#qualityGrid'));
  await click('#qualityDesk summary');await page.setViewportSize({width:1440,height:1080});
  await check('all',85);
  await page.locator('#machineTable tbody input[type=checkbox]').first().check();
  for(const [key,n] of Object.entries(checks)){
   if(!n)continue;
   await go('Serveur');await check(key,n);
   if(key==='agent'){
    await page.fill('#machineQuery','PC-0089');assert.equal(await count('#machineCount'),1)
   }
  }
  assert.deepEqual(await page.evaluate(()=>window.calls),['Init','probe','connect']);
  await page.evaluate(()=>{window.previousQuality=document.getElementById('qualityShow-uuid')});
  await click('#machineRefresh');await ready();
  for(const [id,root] of [['Parc','#dashboard'],['Supervision','#Supervision'],['Postes','#Postes']]){
   await go(id);
   const alert=page.locator(root+' .uuid-alert');
   assert.equal(await alert.count(),1);
   const text=await alert.evaluate(n=>n.parentNode.textContent);
   assert.match(text,/Autre signal <em>texte<\/em>/);
   assert(!text.includes('Alerte UUID et autres signaux.'));
   const all=alert.locator('[data-uuid-filter=all]');
   assert.match(await all.textContent(),/4 fiches/);await all.click();
   assert(await page.isVisible('#Postes'));
   assert.equal(await count('#machineCount'),4);
   assert.equal(await count('#machineSelected'),0);
   assert.deepEqual(await page.evaluate(()=>wxAdmin.targets()),[]);
   assert.equal(await page.inputValue('#target'),'');
   assert.match(await page.textContent('#Postes .uuid-help'),/Actualisez le parc après correction/);
   const issues=await page.locator('#machineTable tbody tr').evaluateAll(rows=>rows.map(r=>r.dataset.uuidIssue));
   assert.deepEqual(issues,['invalid','shared','shared','missing']);
   assert.match(await page.textContent('#machineTable tr[data-uuid-issue=invalid] .pc-uuid-issue'),/\.wxdemo\.local/);
   await click('#machineAllHosts');assert.equal(await count('#machineCount'),100)
  }
  await go('Serveur');
  await check('invalidId',1);
  for(const [issue,label,n] of [['missing','manquant',1],['invalid','invalide',1],['shared','partagé',2]]){
   await click('#Postes [data-uuid-filter='+issue+']');
   assert.equal(await count('#machineCount'),n);
   assert.equal(await page.locator('#machineTable tbody tr[data-uuid-issue='+issue+']').count(),n);
   assert.match(await page.locator('#machineTable tbody .pc-uuid-issue').first().textContent(),new RegExp('UUID '+label));
   assert.equal(await page.getAttribute('#Postes [data-uuid-filter='+issue+']','aria-pressed'),'true');
  }
  await page.evaluate(()=>{window.oldUuid=document.querySelector('#dashboard [data-uuid-filter=all]')});
  await click('#machineRefresh');await ready();
  assert.equal(await count('#machineCount'),0,'Le contrôle résolu ne doit pas élargir le périmètre.');
  assert.equal(await page.locator('#Postes .uuid-alert').count(),0);
  await click('#machineAllHosts');assert.equal(await count('#machineCount'),100);
  await go('Serveur');
  await page.evaluate(()=>window.oldUuid.click());
  assert(await page.isVisible('#Serveur'),'Une ancienne alerte doit rester sans effet.');
  assert.equal(await count('#qualityStatus'),0);
  assert(await page.isDisabled('#qualityShow-all'));
  // Plus rien à ouvrir : seule reste la lecture qui donnerait les numéros de série.
  assert.deepEqual(await page.locator('#qualityGrid button').allInnerTexts(),['Lire le relevé étendu']);
  await page.evaluate(()=>window.previousQuality.click());
  assert(await page.isVisible('#Serveur'),'Une ancienne action ne doit pas viser le parc suivant');
  await go('Postes');await click('#machineRefresh');await ready();await go('Serveur');
  assert.match(await page.textContent('#qualityStatus'),/Parc vide/);
  assert.equal(await page.locator('#qualityBody button').count(),0);
  await click('#apiOpen');await click('#apiLogout');await ready();
  assert(await page.isHidden('#qualityBody'));
  assert.match(await page.textContent('#qualityStatus'),/En attente/);
  assert.deepEqual(await page.evaluate(()=>window.calls),['Init','probe','connect','hosts','hosts','hosts','ApiLogout']);
  assert.deepEqual(await page.evaluate(()=>window.errors),[]);assert.deepEqual(faults,[]);
  console.log('Qualité du parc · 2 843 fiches, dix contrôles, 85 fiches distinctes, homonymes, dates, filtres UUID dans les trois vues, changement de parc et déconnexion vérifiés.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
