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
  // Le tableau des postes vit dans Postes. Un compteur l’ouvre sur ses postes, critère écrit, sans rien cocher.
  const postes=()=>page.evaluate(()=>({page:document.body.dataset.page,recherche:machineQuery.value,n:Number(machineCount.dataset.count),
   coches:wxPostes.checked(),groupe:machineScope.hidden?'':machineScopeName.textContent}));
  const back=()=>page.evaluate(()=>show('Parc'));
  const opens=async(node,n,recherche,libelle)=>{
   const avant=await count();await node.click();const vue=await postes();
   assert.equal(vue.page,'Postes');assert.equal(vue.n,n,'Postes montre le nombre cliqué · '+libelle);assert.equal(vue.coches,0);
   assert.ok(vue.recherche===recherche&&!vue.groupe||!vue.recherche&&vue.groupe===libelle,JSON.stringify(vue));
   await back();assert.equal(await count(),avant,'Le clic ne change pas les filtres de cet écran')
  };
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
  await click('Se connecter');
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
  assert.match(await scope('error').locator('.db-share').textContent(),/^sur 2\s057 · 25\s*%$/);
  assert.equal(await page.evaluate(()=>meterStarts),6);
  assert.equal(await total('offline'),514);
  await scope('offline').focus();await page.keyboard.press('Enter');
  assert.deepEqual(await postes(),{page:'Postes',recherche:'connexion:"hors ligne"',n:514,coches:0,groupe:''},'Entrée vaut le clic');
  await back();
  await opens(quick('anomaly'),1508,'','Anomalies');
  await opens(quick('unknown'),514,'connexion:[absent]','Connexion non renseignée');
  assert.equal(await page.evaluate(()=>meterStarts),6,'Un aller-retour ne relance pas les animations');
  assert.equal(await page.evaluate(()=>ringStarts),1);
  assert.equal(await db.locator('tbody tr').count(),0,'Un seul tableau de postes : celui de Postes');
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
    return {width:main.clientWidth-parseFloat(css.paddingLeft)-parseFloat(css.paddingRight)-r.width,
     lines:new Set([...d.querySelectorAll('.db-metric')].map(n=>n.offsetTop)).size,inside:main.scrollHeight===main.clientHeight,
     charts:[...d.querySelectorAll('.pa-grid>.card')].filter(n=>n.getBoundingClientRect().bottom<=main.getBoundingClientRect().bottom).length}
   });
   assert(Math.abs(box.width)<2&&box.lines===1&&box.inside&&box.charts===3,JSON.stringify(box))
  }
  await load(2057);
  await page.setViewportSize({width:1366,height:768});
  assert(await db.locator('.pa-grid .card h3').first().evaluate(n=>n.getBoundingClientRect().bottom<=document.querySelector('#main').getBoundingClientRect().bottom),'Les graphiques commencent sous les yeux dès l’ouverture');
  await db.locator('.db-versions summary').press('Enter');
  assert(await db.locator('.db-version-keys').isVisible());
  for(const width of [1180,1060,1031,925,820,806,780,610,440]){
   await page.setViewportSize({width,height:820});
   assert.equal(await db.evaluate(n=>n.scrollWidth>n.clientWidth+1),false,'Débordement, largeur '+width);
   assert.equal(await page.locator('#main').evaluate(n=>n.scrollWidth>n.clientWidth+1),false,'Débordement global, largeur '+width)
  }
  await page.setViewportSize({width:1180,height:820});
  assert.equal(await db.getByRole('button',{name:'Vers Liste WAPT'}).count(),0);
  await click('Préparer le bilan Windows');
  const [type,names]=await last();
  assert.equal(type,'prepare');assert.equal(names.length,2057);assert.equal(names.at(-1),'WX-2057');
  await opens(scope('error'),514,'statut:erreur','En erreur');
  await opens(scope('upgrade'),514,'statut:"à mettre à jour"','À mettre à jour');
  await opens(scope('online'),1029,'connexion:joignable','Joignables');
  await opens(scope('stale'),548,'contact:>30j','Contact de plus de 30 jours');
  await opens(scope('all'),2057,'','Total');
  await opens(db.locator('[data-version="2.6.1"]'),1028,'agent:2.6.1','Agent · 2.6.1');
  // Le filtre rapide de cet écran garde ses comptes. Il s’ouvre dans Postes avec le même texte.
  for(const [key,n] of [['error',514],['upgrade',514],['online',1029],['offline',514],['stale',548]]){
   await page.selectOption('#dash-scope',key);assert.equal(await count(),n,key)
  }
  await page.fill('#dash-days','90');await page.press('#dash-days','Enter');assert.equal(await count(),0);
  assert(await db.getByRole('button',{name:'Préparer le bilan Windows'}).isDisabled());
  await db.locator('.db-empty').getByRole('button',{name:'Effacer les filtres'}).click();
  assert.equal(await count(),2057);await page.fill('#dash-days','30');await page.press('#dash-days','Enter');
  await page.selectOption('#dash-version','2.6.1');assert.equal(await count(),1028);
  await opens(page.locator('#dash-postes'),1028,'agent:2.6.1','Tableau de bord · Agent 2.6.1');
  await page.selectOption('#dash-site','AA');assert.equal(await count(),0);
  await page.selectOption('#dash-version','2.7.2');assert.equal(await count(),1029);
  await page.selectOption('#dash-status','OK');assert.equal(await count(),515);
  await page.fill('#dash-query','192.0.2.1 ecole WX-0001');assert.equal(await count(),1);
  await click('Ouvrir la fiche');assert.equal((await last())[1].uuid,'id-0');
  // Sans les vues de Postes, le filtre reste sur cet écran.
  await page.evaluate(()=>{window.wxVues=undefined});
  await click('Mémoriser');await page.fill('#dash-title','Vérifications');await click('Enregistrer');
  const [action,items]=await last();
  assert.equal(action,'views');assert.equal(items.length,1);
  assert.deepEqual(Object.keys(items[0]).sort(),['days','query','scope','site','status','title','version']);
  await click('Effacer les filtres');assert.equal(await count(),1,'Plus de deux filtres : l’effacement les détaille d’abord');
  assert.equal(await page.locator('#wxBulle .db-active').count(),4);await page.locator('#wxBulle').getByRole('button',{name:'Tout effacer'}).click();assert.equal(await count(),2057);
  assert(await db.locator('#dash-open-one').isHidden());
  await click('Vérifications');assert.equal(await count(),1);
  assert.equal((await postes()).page,'Postes','Un filtre mémorisé ouvre ses postes');assert.equal((await postes()).n,1);await back();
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
  // Quand Postes sait enregistrer des vues, les filtres d’ici y passent une seule fois.
  await page.evaluate(()=>{
   const vue=(title,o)=>({title,query:'',site:'',version:'',status:'',scope:'all',days:30,...o});
   window.imports=[];window.sort=async()=>false;window.wxVues={importer:(l,once)=>{imports.push(l);window.once=once;return sort()}};
   window.anciens=[vue('Erreurs du AA',{scope:'error',site:'AA'}),vue('Anomalies',{scope:'anomaly'}),vue('Anciens',{scope:'stale',days:60})];
   calls.length=0;emit('wxViews',anciens)
  });
  await page.waitForFunction(()=>imports.length);const vues=()=>db.locator('.db-view').count();
  assert.equal(await vues(),3,'Occupé : tout reste en place');
  // Un nom déjà pris garde les filtres, donne la raison une fois et n’insiste pas.
  await page.evaluate(()=>{sort=async()=>{throw new Error('Une vue de Postes s’appelle déjà « Anciens ».')};emit('wxReads')});
  await page.waitForFunction(()=>document.querySelector('#status').textContent==='Vos filtres restent sur le Tableau de bord. Une vue de Postes s’appelle déjà « Anciens ».');
  const essais=await page.evaluate(()=>imports.length);await page.evaluate(async()=>{emit('wxReads');await new Promise(done=>setTimeout(done,30))});
  assert.deepEqual([await vues(),await page.evaluate(()=>[imports.length,calls.length])],[3,[essais,0]]);
  // Le transfert réussi retire les filtres de cette liste, sur le support aussi.
  await page.evaluate(()=>{sort=async()=>true;emit('wxViews',[...anciens,{...anciens[0],title:'Erreurs, encore'}])});
  await page.waitForFunction(()=>document.querySelectorAll('.db-view').length===1);
  assert.deepEqual(await page.evaluate(()=>imports.at(-1)),[{nom:'Erreurs du AA',recherche:'statut:erreur site:AA'},{nom:'Anciens',recherche:'contact:>60j'},{nom:'Erreurs, encore',recherche:'statut:erreur site:AA'}]);
  assert.deepEqual(await page.evaluate(()=>calls.map(([a,l])=>[a,l.map(v=>v.title)])),[['views',['Anomalies']]]);
  assert.match(await page.locator('#status').innerText(),/^Vos 3 filtres enregistrés sont maintenant des vues de Postes\.$/);
  assert.equal(await db.locator('.db-view').innerText(),'Anomalies','Le filtre qui ne s’écrit pas reste ici');
  // Postes répond 0 quand il a déjà repris ces filtres, même si la vue a été supprimée depuis. Rien n’est
  // annoncé une seconde fois, et un support qui refuse l’écriture ne donne pas d’erreur à chaque ouverture.
  await page.evaluate(()=>{sort=async()=>0;calls.length=0;notice('Prêt.');emit('wxViews',anciens)});
  await page.waitForFunction(()=>calls.length&&document.querySelectorAll('.db-view').length===1);
  assert.deepEqual(await page.evaluate(()=>[once,calls.map(([a,l])=>[a,l.map(v=>v.title)]),document.querySelector('#status').textContent]),[true,[['views',['Anomalies']]],'Prêt.']);
  await page.evaluate(()=>{const {saveViews}=wxSource;wxSource.saveViews=()=>{wxSource.saveViews=saveViews;setTimeout(()=>wxDashboard.viewsResult({ok:false,error:'Support en lecture seule.'}))};emit('wxViews',[...anciens])});
  await page.evaluate(()=>new Promise(done=>setTimeout(done,60)));
  assert.deepEqual([await vues(),await page.locator('#status').textContent()],[3,'Prêt.']);
  await page.evaluate(()=>{delete window.wxVues});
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
  for(const key of ['online','offline','error','upgrade','stale']){
   assert.equal(await scope(key).locator('strong').textContent(),'–',key);
   assert.equal(await scope(key).locator('.db-share').textContent(),'–',key);
   assert.match(await scope(key).getAttribute('title'),/Donnée absente du relevé WAPT/)
  }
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
  assert.equal(await page.evaluate(()=>meterStarts),played+6);
  await page.evaluate(()=>{show('Postes');show('Parc')});
  assert.equal(await page.evaluate(()=>meterStarts),played+6);
  assert.deepEqual(failures,[]);
  console.log('Tableau WAPT OK. 2 000 et 2 057 lignes, indicateurs et versions ouverts dans Postes, filtres, transferts complets, favoris, déconnexion, 9 largeurs, aucun accès réseau.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err.stack);process.exitCode=1});
