'use strict';
// Test Chromium hors réseau du tableau de bord, avec source WAPT simulée.
const fs=require('node:fs'),path=require('node:path');
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
(async()=>{
 // Le fichier de la livraison contient déjà les scripts et la mise en page de l’application.
 const root=path.join(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web');
 const html=fs.readFileSync(path.join(root,'index.html'),'utf8');
 assert.ok(html.includes('window.wxSource='),'Le contrôleur WAPT manque au fichier index.html assemblé.');
 const mock=()=>{
  const listeners=[];
  window.chrome=window.chrome||{};
  window.chrome.webview={
   addEventListener(key,fn){if(key==='message')listeners.push(fn)},
   postMessage({action}){
    if(action!=='Init')return;
    setTimeout(()=>listeners.forEach(f=>f({data:{action:'Init',ok:true,data:{page:'Parc',accounts:[],active:'',target:''}}})),10)
   }
  };
 };
 const host=()=>{
  window.calls=[];
  window.emit=(name,detail)=>window.dispatchEvent(new CustomEvent(name,{detail}));
  window.fixture=(length=2057)=>({
   stamp:'28/12/2026 10:11',server:'serveur.invalide',user:'Test',warning:'',
   hosts:Array.from({length},(_,i)=>({
    name:'WX-'+String(i+1).padStart(4,'0'),site:i%2?'AB':'AA',
    fqdn:'WX-'+String(i+1).padStart(4,'0')+'.example.invalid',uuid:'id-'+i,
    status:['OK','ERROR','TO-UPGRADE','OK'][i%4],version:i%2?'2.6.1':'2.7.2',
    ip:'192.0.2.'+(i%250+1),reachable:['OK',false,true,'UNKNOWN'][i%4],
    inventory:new Date(Date.now()-86400000).toISOString(),
    contact:i%5===0?null:new Date(Date.now()-(i%3===0?65:10)*86400000).toISOString(),
    user:i%5===0?'École':'Support',model:i%7===0?'Portable':'Bureau',os:'Windows 11'
   }))
  });
  window.wxSource={...window.wxSource,
   hosts(done,fresh){
    const sample=fixture();calls.push(['hosts',fresh]);
    emit('wxData',sample);done(sample)
   },
   prepare(names){calls.push(['prepare',names])},
   open(h){calls.push(['open',h])},
   saveViews(views){calls.push(['views',views]);emit('wxViews',views)}
  };
 };
 const archive=html.replace('<script>',()=>'<script>('+mock.toString()+')()</script><script>');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try {
  const page=await browser.newPage({viewport:{width:1180,height:820}});
  const failures=[];
  page.on('pageerror',err=>failures.push(err.message));
  page.on('request',req=>failures.push('Requête imprévue '+req.url()));
  page.setDefaultTimeout(7500);
  await page.setContent(archive);
  await page.waitForFunction(()=>window.wxDashboard&&!window.wxBusy?.());
  await page.evaluate(host);
  const db=page.locator('#dashboard');
  assert.ok(await db.isVisible());
  const scope=key=>db.locator('[data-scope="'+key+'"]');
  const count=async()=>Number(await db.locator('.db-count').getAttribute('data-count'));
  const total=async key=>Number(await scope(key).locator('strong').getAttribute('data-count'));
  const last=()=>page.evaluate(()=>calls.at(-1));
  const click=name=>db.getByRole('button',{name,exact:true}).click();
  const first=()=>db.locator('tbody tr:first-child button').innerText();
  const load=n=>page.evaluate(n=>emit('wxData',fixture(n)),n);
  const quick=key=>db.locator('[data-quick="'+key+'"]');
  await page.emulateMedia({reducedMotion:'no-preference'});
  await page.evaluate(()=>{
   const animate=Element.prototype.animate;
   window.meterStarts=window.ringStarts=0;
   Element.prototype.animate=function(...args){
    if(this.matches('#dashboard .db-meter>div'))window.meterStarts++;
    if(this.matches('#dashboard .db-ring'))window.ringStarts++;
    return animate.apply(this,args)
   }
  });
  assert(await db.locator('.db-grid').isHidden());
  await click('Charger le parc');
  assert.deepEqual(await last(),['hosts',true]);
  assert.equal(await count(),2057);
  assert.equal(await total('all'),2057);
  assert.equal(await total('online'),1029);
  assert.equal(await total('error'),514);
  assert.equal(await total('upgrade'),514);
  assert.equal(await total('stale'),548);
  assert.equal(await scope('all').locator('.db-share').textContent(),'2 sites');
  const health=scope('all').locator('.db-health');
  assert.match(await health.textContent(),/^50\s*% OK$/);
  assert.equal(await scope('all').getAttribute('aria-description'),await health.getAttribute('title'));
  assert.equal(await page.evaluate(()=>ringStarts),1);
  assert.match(await scope('error').locator('.db-share').textContent(),/^25\s*%$/);
  assert.equal(await page.evaluate(()=>meterStarts),5);
  await quick('offline').press('Enter');assert.equal(await count(),514);
  assert.equal(await quick('offline').getAttribute('aria-pressed'),'true');
  await quick('anomaly').click();assert.equal(await count(),1508);
  await quick('anomaly').click();assert.equal(await count(),2057);
  assert.equal(await page.evaluate(()=>meterStarts),5,'Les filtres ne relancent pas les animations');
  assert.equal(await page.evaluate(()=>ringStarts),1);
  assert.equal(await db.locator('tbody tr').count(),50);
  assert.equal(await db.locator('.db-bands > div').count(),2);
  assert(await db.locator('#pins').isHidden());
  assert(await db.getByRole('button',{name:'Ajouter un widget'}).isVisible());
  assert(await db.locator('.db-version-keys').isHidden());
  // En situation connectée, la source retire les raccourcis et peut afficher une alerte.
  await page.evaluate(()=>{document.getElementById('homeLinks').hidden=true;emit('wxData',{...fixture(),warning:'UUID partagé sur 2 fiches.'})});
  for(const [width,height] of [[3440,1440],[3840,2160]]){
   await page.setViewportSize({width,height});
   const box=await db.evaluate(d=>{
    const main=document.getElementById('main'),css=getComputedStyle(main),r=d.getBoundingClientRect();
    const grid=d.querySelector('.db-table'),bottom=grid.getBoundingClientRect().bottom;
    const rows=[...grid.querySelectorAll('tbody tr')].filter(row=>row.getBoundingClientRect().bottom<=bottom).length;
    return {gap:main.getBoundingClientRect().bottom-parseFloat(css.paddingBottom)-bottom,rows,
     width:main.clientWidth-parseFloat(css.paddingLeft)-parseFloat(css.paddingRight)-r.width,
     inside:main.scrollHeight===main.clientHeight&&grid.scrollHeight>grid.clientHeight}
   });
   assert(Math.abs(box.width)<2&&box.gap>=0&&box.gap<20&&box.inside&&box.rows>=(height>2000?39:19),JSON.stringify(box))
  }
  await load(2057);
  await page.setViewportSize({width:1366,height:768});
  assert(await db.locator('tbody tr').nth(2).evaluate(row=>row.getBoundingClientRect().bottom<=document.querySelector('#main').getBoundingClientRect().bottom),'Trois postes visibles dès l’ouverture');
  assert(await db.locator('.db-count small').isVisible());
  await db.locator('.db-versions summary').press('Enter');
  assert(await db.locator('.db-version-keys').isVisible());
  for(const width of [1180,1060,1031,925,820,806,780,610,440]){
   await page.setViewportSize({width,height:820});
   assert.equal(await db.evaluate(n=>n.scrollWidth>n.clientWidth+1),false,'Débordement, largeur '+width);
   assert.equal(await page.locator('#main').evaluate(n=>n.scrollWidth>n.clientWidth+1),false,'Débordement global, largeur '+width)
  }
  await page.setViewportSize({width:1180,height:820});
  await click('Page suivante');assert.equal(await first(),'WX-0051');
  assert.equal(await db.getByRole('button',{name:'Vers Liste WAPT'}).count(),0);
  await click('Préparer le bilan Windows');
  const [type,names]=await last();
  assert.equal(type,'prepare');assert.equal(names.length,2057);assert.equal(names.at(-1),'WX-2057');
  await page.fill('#dash-page','42');await page.press('#dash-page','Enter');
  assert.equal(await db.locator('tbody tr').count(),7);
  await db.locator('tbody tr').last().click();
  assert.equal((await last())[0],'open');assert.equal((await last())[1].uuid,'id-2056');
  await click('Page précédente');assert.equal(await first(),'WX-2001');
  await page.selectOption('#dash-size','100');assert.equal(await db.locator('tbody tr').count(),100);
  await db.locator('th').first().getByRole('button').click();assert.equal(await first(),'WX-2057');
  await scope('error').click();assert.equal(await count(),514);
  await scope('upgrade').click();assert.equal(await count(),514);
  await scope('online').click();assert.equal(await count(),1029);
  await scope('stale').click();assert.equal(await count(),548);
  await page.fill('#dash-days','90');await page.press('#dash-days','Enter');assert.equal(await count(),0);
  assert(await db.getByRole('button',{name:'Préparer le bilan Windows'}).isDisabled());
  await scope('all').click();
  assert.equal(await count(),2057);
  await db.locator('[data-version="2.6.1"]').click();assert.equal(await count(),1028);
  await page.selectOption('#dash-site','AA');assert.equal(await count(),0);
  await page.selectOption('#dash-version','2.7.2');assert.equal(await count(),1029);
  await page.selectOption('#dash-status','OK');assert.equal(await count(),515);
  await page.fill('#dash-query','192.0.2.1 ecole WX-0001');assert.equal(await count(),1);
  await click('Ouvrir la fiche');assert.equal((await last())[1].uuid,'id-0');
  await click('Mémoriser');await page.fill('#dash-title','Vérifications');await click('Enregistrer');
  const [action,items]=await last();
  assert.equal(action,'views');assert.equal(items.length,1);
  assert.deepEqual(Object.keys(items[0]).sort(),['days','query','scope','site','status','title','version']);
  await click('Effacer les filtres');assert.equal(await count(),2057);
  assert(await db.locator('#dash-open-one').isHidden());
  await click('Vérifications');assert.equal(await count(),1);
  await click('Supprimer le filtre Vérifications');assert.equal((await last())[1].length,0);
  await page.evaluate(()=>wxDashboard.run({scope:'offline'}));assert.equal(await count(),514);
  await page.evaluate(()=>wxDashboard.run({scope:'undated'}));assert.equal(await count(),412);
  await page.evaluate(()=>wxDashboard.run({scope:'anomaly'}));assert.equal(await count(),1508);
  await page.evaluate(()=>wxDashboard.run({site:'AB'}));assert.equal(await count(),1028);
  await load(1);assert.equal(await count(),0);assert.equal(await page.inputValue('#dash-site'),'AB');
  await load(2);assert.equal(await count(),1);
  await page.evaluate(()=>wxDashboard.run({site:'inexistant'}));assert.equal(await count(),0);
  await click('Effacer les filtres');
  await page.evaluate(()=>{
   const x=fixture(8);x.warning='Test <img src=x>';x.hosts[0].name='<img src=x onerror=alert(1)>';
   x.hosts[0].status='';
   for(const [i,h] of x.hosts.entries())h.version='2.'+i;
   emit('wxData',x);
   emit('wxViews',Array.from({length:24},(_,i)=>({title:'Filtre '+i,hosts:['non enregistré']})))
  });
  assert.equal(await db.locator('img').count(),0);
  assert.match(await health.textContent(),/^37,5\s*% OK$/);
  assert.deepEqual(await health.locator('i').evaluate(n=>['--ok','--updates','--errors'].map(k=>n.style.getPropertyValue(k))),['37.5%','62.5%','87.5%']);
  assert.equal(await db.locator('.db-bands > div').count(),5);
  assert.equal(await db.locator('.db-view').count(),20);
  assert.equal(await page.evaluate(()=>wxDashboard.saved().some(e=>'hosts' in e)),false);
  await page.evaluate(()=>emit('wxClear'));assert(await db.locator('.db-grid').isHidden());
  assert.equal(await db.locator('tbody tr').count(),0);
  assert.equal(await db.evaluate(n=>n.textContent.includes('serveur.invalide')),false);
  await load(0);assert.equal(await count(),0);assert(await db.locator('.db-empty').isVisible());
  assert(await health.isHidden());assert.equal(await scope('all').getAttribute('aria-description'),null);
  // Un champ absent de tout le relevé est inconnu. Zéro ferait croire à une mesure.
  await page.evaluate(()=>{
   const x=fixture(8);for(const h of x.hosts){h.reachable='';h.status='';h.contact=null}
   emit('wxData',x)
  });
  for(const key of ['online','error','upgrade','stale']){
   assert.equal(await scope(key).locator('strong').textContent(),'—',key);
   assert.equal(await scope(key).locator('.db-share').textContent(),'—',key);
   assert.match(await scope(key).getAttribute('title'),/Donnée absente du relevé WAPT/)
  }
  assert.equal(await quick('offline').locator('b').textContent(),'—');
  assert.equal(await quick('unknown').locator('b').textContent(),'8');
  assert.equal(await total('all'),8);assert(await health.isHidden());
  await load(2000);assert.equal(await count(),2000);
  assert.equal(await total('online'),1000);
  const starts=await page.evaluate(()=>meterStarts);
  const rings=await page.evaluate(()=>ringStarts);
  await page.emulateMedia({reducedMotion:'reduce'});await load(2000);
  await page.emulateMedia({media:'print',reducedMotion:'no-preference'});await load(2000);
  assert.equal(await page.evaluate(()=>meterStarts),starts,'Impression et préférence de mouvement réduit');
  assert.equal(await page.evaluate(()=>ringStarts),rings);
  await page.emulateMedia({media:'screen',reducedMotion:'no-preference'});
  await click('Actualiser');assert.deepEqual(await last(),['hosts',true]);
  assert.equal(await count(),2057);
  const played=await page.evaluate(()=>meterStarts);
  await page.evaluate(()=>show('Postes'));
  await load(3);await load(4);
  assert.equal(await page.evaluate(()=>meterStarts),played);
  await page.evaluate(()=>show('Parc'));
  assert.equal(await page.evaluate(()=>meterStarts),played+5);
  await page.evaluate(()=>{show('Postes');show('Parc')});
  assert.equal(await page.evaluate(()=>meterStarts),played+5);
  assert.deepEqual(failures,[]);
  console.log('Tableau WAPT OK. 2 000 et 2 057 lignes, indicateurs, versions, filtres, pagination, transferts complets, favoris, déconnexion, 9 largeurs, aucun accès réseau.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err.stack);process.exitCode=1});
