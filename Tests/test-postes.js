'use strict';
// Parcours local Chromium sur la page Postes avec contrôleur WAPT simulé.
const fs=require('node:fs'),path=require('node:path');
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
(async()=>{
 const root=path.resolve(__dirname,process.env.WX_DEV?'../../package/pack/WAPTEXT/Web':'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web');
 let html=fs.readFileSync(path.join(root,'index.html'),'utf8');
 if(process.env.WX_DEV)html=html.replace('</body>',()=>'<script>'+['source','postes'].map(n=>fs.readFileSync(path.join(root,n+'.js'),'utf8')).join('\n')+'</script></body>');
 assert(html.includes('machineRefresh')&&html.includes('window.wxSource='));
 const mock=()=>{
  const listeners=[];
  window.chrome=window.chrome||{};
  window.chrome.webview={
   addEventListener(key,fn){if(key==='message')listeners.push(fn)},
   postMessage({action}){
    if(action==='Init')setTimeout(()=>listeners.forEach(f=>f({data:{action:'Init',ok:true,data:{page:'Postes',accounts:[],active:'',target:''}}})),10)
   }
  }
 };
 const host=()=>{
  window.calls=[];
  window.emit=(name,detail)=>window.dispatchEvent(new CustomEvent(name,{detail}));
  window.fixture=(length=2000)=>({
   stamp:'28/12/2026 10:11',server:'serveur.invalide',user:'Test',warning:'',
   hosts:Array.from({length},(_,i)=>({
    name:'PC'+String(i+1).padStart(4,'0'),site:i%2?'AB':'AA',
    fqdn:'pc'+String(i+1).padStart(4,'0')+'.example.invalid',uuid:'id-'+i,
    status:['OK','ERROR','TO-UPGRADE','OK'][i%4],version:i%2?'2.6.1':'2.7.2',
    ip:'192.0.2.'+(i%250+1),reachable:['OK',false,true,'UNKNOWN'][i%4],
    inventory:'2026-12-01T10:11:12',contact:i%5===0?null:'2026-12-28T10:11:12',
    user:i%5===0?'École':'Support',model:i%7===0?'Portable':'Bureau',os:i%8?'Windows 11':'Windows 10',
    ou:i%4?'OU=Direction':'OU=Technique',audit:i%10?'OK':'WARNING'
   }))
  });
  window.wxSource={...window.wxSource,
   hosts(done,fresh){const data=fixture();calls.push(['hosts',fresh]);emit('wxData',data);done(data)},
   list(names){calls.push(['list',names])},
   prepare(names){calls.push(['prepare',names])},
   open(h){calls.push(['open',h])}
  }
 };
 html=html.replace('<script>',()=>'<script>('+mock.toString()+')()</script><script>');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try {
  const page=await browser.newPage({viewport:{width:1280,height:860}}),failures=[];
  page.on('pageerror',err=>failures.push(err.message));
  page.on('request',req=>failures.push('Requête imprévue '+req.url()));
  page.setDefaultTimeout(5000);
  await page.setContent(html);
  await page.waitForFunction(()=>window.wxSource&&!window.wxBusy?.()&&document.querySelector('#machines[data-ready]'));
  await page.evaluate(host);
  const pc=page.locator('#machines'),ui=id=>pc.locator('#machine'+id),click=id=>ui(id).click();
  const amount=async(id='Count')=>Number(await ui(id).getAttribute('data-count'));
  const check=async(n)=>pc.locator('tbody input').nth(n).check();
  const last=()=>page.evaluate(()=>calls.at(-1)),rows=pc.locator('tbody tr');
  const first=()=>rows.first().locator('button').innerText();
  assert(await pc.isVisible());
  assert(await ui('Query').isHidden());
  await click('Refresh');assert.deepEqual(await last(),['hosts',true]);
  // Défilement continu : quelques lignes dessinées pour tout le parc, avec la position.
  assert.equal(await amount(),2000);assert(await rows.count()<60);assert.match((await ui('Position').innerText()).replace(/\s/g,' '),/^1 à \d+ sur 2 000$/);
  assert(await ui('Next').isHidden());assert.equal(await ui('Table').getAttribute('aria-rowcount'),'2001');
  await ui('Size').selectOption('50');assert.equal(await rows.count(),50);
  assert(await ui('List').isDisabled());assert(await ui('Windows').isDisabled());
  await page.setViewportSize({width:1366,height:768});
  assert((await ui('Table').boundingBox()).y<355,'Le tableau doit laisser au moins dix lignes visibles à 1366 × 768');
  for(const width of [1280,1111,1030,900,820,705,610,440]){
   await page.setViewportSize({width,height:820});
   assert.equal(await pc.evaluate(n=>n.scrollWidth>n.clientWidth+1),false,'Débordement, largeur '+width);
   assert.equal(await page.locator('#main').evaluate(n=>n.scrollWidth>n.clientWidth+1),false,'Débordement global, largeur '+width)
  }
  await page.setViewportSize({width:1280,height:860});
  await check(0);assert.equal(await amount('Selected'),1);assert.deepEqual(await last(),['hosts',true]);
  assert(await ui('PageToggle').evaluate(n=>n.indeterminate));
  await click('Next');assert.equal(await first(),'PC0051');await check(0);
  assert(await ui('List').isHidden());await click('Import');
  await click('List');assert.deepEqual(await last(),['list',['PC0001','PC0051']]);await click('Import');
  await click('Prev');assert(await rows.first().locator('input').isChecked());
  await click('PageToggle');assert.equal(await amount('Selected'),51);
  await click('PageToggle');assert.equal(await amount('Selected'),1);
  await ui('Query').fill('PC0001 | PC0002');assert.equal(await amount(),2);
  assert(await ui('List').isDisabled());assert(await ui('Windows').isDisabled());assert(await ui('Reveal').isVisible());
  await click('Reveal');assert.equal(await amount(),2000);await click('Windows');
  assert.deepEqual(await last(),['prepare',['PC0051']]);
  await click('Clear');assert.equal(await amount('Selected'),0);
  await ui('Query').fill('ecole Portable 192.0.2.1 PC0001');assert.equal(await amount(),1);
  await ui('Query').fill('pc0001.example.invalid|PC0002|pc0001|PC2000');assert.equal(await amount(),3);
  await click('All');await click('Import');await click('List');assert.deepEqual(await last(),['list',['PC0001','PC0002','PC2000']]);await click('Import');
  await click('Clear');await ui('Query').fill('PC01|PC02');assert.equal(await amount(),0);
  assert(await ui('All').isDisabled());await click('Reset');
  assert(await ui('Site').isVisible());assert(await ui('Version').isHidden());
  assert(await ui('Deploy').isHidden());assert(await ui('Clear').isHidden());
  await ui('Filters').press('Enter');assert(await ui('Version').isVisible());
  for(const [key,value] of [['Site','AA'],['Version','2.7.2'],['Status','OK'],['Os','Windows 10'],['Reachable','Joignable'],['Audit','WARNING'],['Ou','OU=Technique']]){
   await ui(key).selectOption(value)
  }
  await ui('Version').press('Escape');assert(await ui('Version').isHidden());
  assert(await ui('Filters').evaluate(n=>n===document.activeElement));
  assert.match(await ui('Filters').innerText(),/6/);assert(await ui('Reset').isVisible());
  assert.equal(await amount(),50);await click('All');assert.equal(await amount('Selected'),50);
  assert(await ui('Deploy').isVisible());assert(await ui('Clear').isVisible());
  await click('Clear');await click('Reset');
  await ui('Size').selectOption('100');assert.equal(await rows.count(),100);
  await ui('Page').fill('20');await ui('Page').press('Enter');assert.equal(await first(),'PC1901');
  await rows.last().locator('td').nth(3).click();
  assert.equal((await last())[1].uuid,'id-1999');
  await pc.getByRole('button',{name:'Trier par Poste'}).click();assert.equal(await first(),'PC2000');
  await click('All');assert.equal(await amount('Selected'),2000);
  await click('Windows');const [op,names]=await last();assert.equal(op,'prepare');assert.equal(new Set(names).size,2000);
  assert.equal(names.at(-1),'PC0001');await click('Refresh');assert.equal(await amount('Selected'),0);
  assert(await ui('List').isDisabled());
  await page.evaluate(()=>{
   const x=fixture(3);x.hosts[0].name='<img src=x>';x.hosts[0].ou='<script>';x.warning='<img src=x>';
   x.hosts[1].name=x.hosts[1].fqdn='';
   emit('wxData',x)
  });
  assert.equal(await pc.locator('img').count(),0);
  await click('All');assert.equal(await amount('Selected'),2);
  await page.evaluate(()=>emit('wxClear'));assert.equal(await rows.count(),0);assert.equal(await amount('Selected'),0);
  assert.equal(await pc.evaluate(n=>n.textContent.includes('serveur.invalide')),false);
  await page.evaluate(()=>{
   const x=fixture(4);
   for(const [i,h] of x.hosts.entries())Object.assign(h,{site:'AA',businessSite:['AA','AA','CC','AAA'][i],nameSite:['AA','BB','CC','AAA'][i]});
   emit('wxData',x);
   window.wxPostes.focus(x.hosts.slice(0,2),'Site · AA')
  });
  assert.equal(await ui('Site').inputValue(),'AA');assert.equal(await amount(),2);
  // Le tri choisi reste après une déconnexion, comme les colonnes.
  assert.equal(await ui('Table').locator('th[aria-sort]').getAttribute('aria-sort'),'descending');
  await pc.getByRole('button',{name:'Trier par Poste'}).click();
  assert.match(await rows.nth(1).innerText(),/AA \(BB\)/);
  await page.evaluate(()=>{
   const x=fixture(4);
   for(const [i,h] of x.hosts.entries())Object.assign(h,{site:'AA',businessSite:['AA','AA','CC','AAA'][i],nameSite:['AA','BB','CC','AAA'][i]});
   emit('wxData',x)
  });
  assert.equal(await amount(),0);assert(await ui('All').isDisabled());
  await click('AllHosts');assert.equal(await amount(),4);assert.equal(await ui('Site').inputValue(),'');
  await ui('Query').fill('site:aa');assert.equal(await amount(),2);
  await ui('Query').fill('site:aa sitenom:bb');assert.equal(await amount(),1);assert.equal(await first(),'PC0002');
  await ui('Query').fill('site:cc');await click('All');assert.equal(await amount('Selected'),1);
  assert.deepEqual(await page.evaluate(()=>wxPostes.selected().map(h=>h.uuid)),['id-2']);
  await page.evaluate(()=>emit('wxClear'));
  await page.evaluate(()=>emit('wxData',fixture(0)));assert.equal(await amount(),0);
  assert(await ui('List').isDisabled());assert.deepEqual(failures,[]);
  console.log('Postes WAPT OK. 2 000 fiches, recherches, 7 filtres combinés, navigation, tri, sélection multi-page, transferts, déconnexion et 8 largeurs hors ligne.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err.stack);process.exitCode=1});
