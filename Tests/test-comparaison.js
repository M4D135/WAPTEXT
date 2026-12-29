'use strict';
// Parcours hors ligne sur l'interface assemblée. Le faux contrôleur n'autorise
// que l'initialisation et le chargement explicite de la liste des postes.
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
   window.calls.push(v.action);
   if(v.action==='Init')setTimeout(()=>listeners.forEach(f=>f({data:{action:'Init',ok:true,data:{api:false,page:'Postes',target:'',accounts:[]}}})),10);
  }
 };
}
function simulate(){
 const data=()=>({stamp:'28/12/2026 10:11',server:'serveur.invalide',user:'Test',hosts:
  Array.from({length:2843},(_,i)=>{
   const name='PC'+String(i+1).padStart(4,'0');
   return {name,fqdn:name.toLowerCase()+'.wxdemo.local',uuid:'id-'+i,
    site:i%2?'AB':'AA',os:i%3?'Windows 11':'Windows 10',ou:'Direction informatique',
    ip:'192.0.2.'+(i+1),version:i===1?'2.6.1':'2.7.2',reachable:i!==1,
    user:i<4?'Émilie Martin':'Technicien',model:i===1?'<img src=x>':'Portable',
    status:i===1?'ERROR':'OK',audit:'OK',contact:'2026-12-01T10:11:12',inventory:i===1?'':'2026-12-01T10:00:00'};
  })});
 window.emit=(name,detail)=>window.dispatchEvent(new CustomEvent(name,{detail}));
 window.renew=()=>{
  const d=data();d.hosts[2842].name=d.hosts[100].name;d.hosts[2842].fqdn=d.hosts[100].fqdn;
  window.sample=d.hosts;emit('wxData',d);return d
 };
 window.wxSource={...window.wxSource,
  hosts(done,fresh){if(!fresh)throw Error('Actualisation attendue');done(renew())},
  open(h){if(!sample.includes(h))throw Error('Fiche inattendue');calls.push('ouvrir '+h.uuid)}
 };
 const current=window.wxActions;
 window.bindings=new WeakMap();
 window.wxActions={...current,bind(tr,host){bindings.set(tr,host);current?.bind?.(tr,host)}};
}
(async()=>{
 const file=path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html');
 const html=fs.readFileSync(file,'utf8');
 assert(html.includes('window.wxPostes='),'Assembler l’interface avant le test');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try {
  const page=await browser.newPage({viewport:{width:1366,height:850},locale:'fr-FR'});
  const faults=[];
  page.on('pageerror',e=>faults.push(e.message));
  page.on('request',r=>faults.push('Requête imprévue '+r.url()));
  await page.route('**/*',r=>r.abort());
  page.setDefaultTimeout(5000);
  await page.setContent(html.replace('<script>',()=>'<script>('+bridge.toString()+')()</script><script>'));
  await page.waitForFunction(()=>window.wxPostes&&window.wxBusy&&!window.wxBusy()&&document.body.dataset.page==='Postes');
  await page.evaluate(simulate);
  const el=id=>page.locator('#machine'+id),click=id=>el(id).click();
  const amount=async (id='Count')=>Number(await el(id).getAttribute('data-count'));
  const check=(i,value=true)=>el('Table').locator('tbody input').nth(i).setChecked(value);
  const filter=async(text,n)=>{await el('Query').fill(text);assert.equal(await amount(),n,text)};
  const shot=async label=>{if(process.env.WX_SCREENS)await page.screenshot({path:path.join(process.env.WX_SCREENS,label+'.png')})};
  const moveFocus=indices=>page.evaluate(ids=>wxPostes.focus(ids.map(i=>sample[i]),'État WAPT · <img src=x>'),indices);
  const selected=()=>page.evaluate(()=>wxPostes.selected().map(h=>sample.indexOf(h)));
  await click('Refresh');assert.equal(await amount(),2843);
  assert(await page.evaluate(()=>bindings.get(document.querySelector('#machineTable tbody tr'))===sample[0]));
  await filter('site:AA utilisateur:"Emilie Martin" -os:"Windows 10"',1);
  assert.equal(await el('Table').locator('tbody button').first().textContent(),'PC0003');
  await filter('ip:192.0.2.1',1);
  await filter('connexion:"hors ligne" statut:erreur',1);
  await filter('PC0001 | PC0003 | PC0004 -site:ab',2);
  await filter('os:"Windows 11',0);
  assert(await el('QueryHint').isVisible());assert(await el('All').isDisabled());
  await click('Reset');
  await click('Criteria');assert.equal(await el('Criteria').getAttribute('aria-expanded'),'true');
  await el('Field').selectOption('utilisateur');await el('Term').fill('Émilie Martin');await el('Term').press('Enter');
  assert.equal(await el('Query').inputValue(),'utilisateur:"Émilie Martin"');assert.equal(await amount(),4);
  await el('Field').selectOption('os');await el('Mode').selectOption('-');await el('Term').fill('Windows 10');
  await click('AddTerm');assert.equal(await amount(),2);await shot('criteres');
  await el('Term').press('Escape');assert(await el('Guide').isHidden());
  await el('Site').selectOption('AA');assert.equal(await amount(),1);await click('Reset');
  await check(0);assert(await el('Compare').isDisabled());
  await check(1);await click('Compare');assert(await el('Comparison').isVisible());
  assert.equal(await el('CompareTable').locator('thead button').count(),2);
  await page.keyboard.press('Escape');assert(await el('Comparison').isHidden());
  await check(2);await check(3);await check(4);assert(await el('Compare').isDisabled());
  await check(4,false);assert.deepEqual(await selected(),[0,1,2,3]);
  await click('Compare');const matrix=el('CompareTable');
  assert.equal(await matrix.locator('thead button').count(),4);
  assert.equal(await matrix.locator('tr[data-field=version] td.pc-delta').count(),1);
  assert.equal(await matrix.locator('tr[data-field=version] td.pc-delta').innerText(),'2.6.1');
  assert.equal(await matrix.locator('tr[data-field=audit] td.pc-delta').count(),0);
  assert.equal(await matrix.locator('img').count(),0);
  assert.equal(await matrix.locator('tr[data-field=model] td').nth(1).innerText(),'<img src=x>');
  assert(await matrix.locator('tr[data-field=audit]').isVisible());
  await el('Differences').check();assert(await matrix.locator('tr[data-field=audit]').isHidden());
  assert(await matrix.locator('tr[data-field=version]').isVisible());
  await shot('comparaison');
  await page.evaluate(()=>emit('wxPrefs',{theme:'dark'}));
  await page.waitForFunction(()=>document.documentElement.dataset.theme==='dark');
  const colors=await matrix.evaluate(t=>[...t.querySelectorAll('tr[data-field=version] td')].map(td=>getComputedStyle(td).backgroundColor));
  assert.notEqual(colors[0],colors[1],'Les écarts restent visibles en mode sombre');
  await shot('comparaison-sombre');
  for(const width of [1366,920,540,405]){
   await page.setViewportSize({width,height:820});
   assert(await el('Comparison').evaluate(n=>n.scrollWidth<=n.clientWidth+1),'Débordement de la comparaison à '+width+' px');
   assert(await page.locator('#machines').evaluate(n=>n.scrollWidth<=n.clientWidth+1),'Débordement de Postes à '+width+' px')
  }
  await page.setViewportSize({width:1366,height:850});
  await click('CompareClose');assert(await el('Comparison').isHidden());
  assert.deepEqual(await page.evaluate(()=>calls),['Init']);
  await click('Compare');await matrix.locator('thead button').nth(1).click();
  assert(await el('Comparison').isHidden());assert.deepEqual(await page.evaluate(()=>calls),['Init','ouvrir id-1']);
  await filter('site:AA',1422);assert.deepEqual(await selected(),[]);
  assert(await el('Compare').isDisabled());assert(await el('Reveal').isVisible());
  await click('Reveal');await click('Clear');await el('Site').selectOption('AA');await check(0);
  assert.equal(await page.inputValue('#target'),'pc0001.wxdemo.local');
  await page.evaluate(()=>show('Parc'));
  // Même nom et FQDN pour deux fiches, seule l’identité de l'objet tranche.
  assert(await moveFocus([2842,1,1]));
  assert(await page.isVisible('#Postes'));assert.equal(await amount(),2);assert.deepEqual(await selected(),[]);
  assert.equal(await page.inputValue('#target'),'');assert.equal(await el('Site').inputValue(),'');
  assert.equal(await el('Query').inputValue(),'');assert.equal(await el('ScopeName').innerText(),'État WAPT · <img src=x>');
  assert.equal(await el('Scope').locator('img').count(),0);
  await shot('groupe');
  await page.evaluate(()=>emit('wxPrefs',{theme:'light'}));
  await click('All');assert.deepEqual(await selected(),[1,2842]);
  await filter('poste:PC0002',1);assert.deepEqual(await selected(),[]);
  await click('Reveal');assert.equal(await amount(),2);
  await click('AllHosts');assert.equal(await amount(),2843);assert.equal(await amount('Selected'),0);
  assert(!await page.evaluate(()=>wxPostes.focus([{...sample[0]}],'Copie')));
  assert.equal(await amount(),2843);
  assert(await moveFocus([0,2,4]));await check(0);await page.evaluate(()=>window.stale=sample[0]);
  await click('Refresh');assert.equal(await amount(),0);
  assert(await el('Scope').isVisible());assert.deepEqual(await selected(),[]);
  await click('AllHosts');assert.equal(await amount(),2843);assert(await el('Scope').isHidden());
  assert(!await page.evaluate(()=>wxPostes.focus([stale],'Périmé')));
  assert(await moveFocus([1,2]));await click('All');await click('Compare');await page.evaluate(()=>emit('wxClear'));
  assert(await el('Comparison').isHidden());assert(await el('Scope').isHidden());assert.equal(await amount(),0);
  assert.equal(await el('CompareGrid').innerText(),'');assert.deepEqual(await selected(),[]);
  assert(!await moveFocus([1,2]));assert.deepEqual(await page.evaluate(()=>calls),['Init','ouvrir id-1']);
  assert.deepEqual(faults,[]);
  console.log('Postes · 2 843 fiches, recherche assistée, comparaison 2 à 4, écarts, groupe exact, synchronisation des sélections et déconnexion OK.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err.stack);process.exitCode=1});
