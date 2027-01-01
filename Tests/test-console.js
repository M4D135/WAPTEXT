'use strict';
const goToPage=require('./navigation');
const {chromium}=require('playwright'),fs=require('fs'),path=require('path'),assert=require('assert').strict;
(async()=>{
const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
try{
 const page=await browser.newPage({viewport:{width:1360,height:910},locale:'fr-FR'});
 const problems=[];
 page.on('pageerror',err=>{problems.push(err.message);console.log(String(err),err.stack)});
 const html=fs.readFileSync(path.join(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf-8');
 await page.addInitScript(vues=>{
   const callbacks=[];
   window.chrome=window.chrome||{};
   const server='https://wapt.exemple.invalid',user='Démo',stamp='28/12/2026 10:45:00';
   const hosts=Array.from({length:2000},(_,i)=>{
    const site=['Centre','Est','Ouest','Nord','Sud'][i%5];
    const name='PC-'+['CE','ES','OU','NO','SU'][i%5]+'-'+String(i+1).padStart(4,'0');
    return {name,fqdn:name.toLowerCase()+'.wxdemo.local',uuid:'00000000-0000-4000-8000-'+String(i).padStart(12,'0'),
     site,user:'Utilisateur '+(i+1),ip:'192.0.2.'+(i%249+1),model:i%4?'Portable':'Bureau',
     audit:i%37?'OK':'WARNING',ou:'OU='+site,os:i%21?'Windows 11 Pro':'Windows 10 Pro',
     status:i%31===4?'ERROR':i%9===1?'TO-UPGRADE':'OK',version:i%12===1?'2.5.5':i%5===0?'2.6.0':'2.6.1',
     reachable:i%8?'OK':'DISCONNECTED',contact:new Date(Date.now()-(i%28===2?42:0)*86400000-1000*60*i).toISOString()}
    });
   window.calls=[];
   window.chrome.webview={
     addEventListener(event,fn){if(event==='message')callbacks.push(fn)},
     postMessage({action,op,arg,pins,text,seq,module,revision,form,line,style}){let data={},ok=true;window.calls.push([action,op,arg]);
      if(action==='Console'){
       if(line!=='help')throw new Error('Une visite ne doit demander que la liste des commandes.');
       data={revision:revision??0,commands:[{name:'help',usage:'help',summary:'Afficher les commandes',example:'help',cli:true}],
        outputs:[{name:'help',text:'Commandes de la console',kind:'text'}]};
      }
      if(action==='Studio'){
       const vue=vues[module+'-'+form.op];
       if(!vue)throw new Error('Vue Rust manquante '+module+' '+form.op);
       data={...vue,revision};
      }
      if(action==='Init')data={api:true,views:[],pins:[],page:'Parc',accounts:[],active:'',message:'Données fictives.',target:'',local:'PILOTE'};
      if(action==='SaveStyle'){
       window.styleSent=style;
       if(window.rejectStyle)ok=false;
       else data={style}
      }
      if(action==='SavePins'){window.captured=pins;data={pins:pins.map(p=>({...p,server,user}))}}
      if(action==='Convert'){const parts=text.split('\n');data={seq,count:parts.length,value:parts.join('|')}}
      if(action==='Api'){
       data={server,user,stamp};
       if(op==='connect'||op==='hosts')data={...data,hosts};
       if(op==='report')data={...data,columns:['computer_name','last_seen_on'],values:hosts.slice(0,171).map((h,i)=>[h.name,String(28-(i*i%15+i%3)).padStart(2,'0')+'/12/2026 10:39:46'])};
       if(['catalog','host','software','updates'].includes(op))data={...data,packages:[{name:'exemple-bureautique',version:'24.0-2',status:'OK'},{name:'exemple-navigateur',version:'2.0-7',status:'OK'}]};
       if(op==='packageCard')data={...data,name:arg,known:true,level:'ready',newest:'24.0-2',whole:true,versions:[],stray:[],rows:[],depends:[],dependents:[],update:[],removal:[],back:[],backIssue:''};
       if(op==='package')data={...data,rows:hosts.map(h=>({name:h.name,version:'24.0-2',package:arg,status:'OK'}))};
       if(op==='server')data={...data,health:{version:'2.6.1',agent:'2.6.1'},sites:['Est','Ouest'],ous:['OU=Nord'],checks:[]};
      }
      setTimeout(()=>callbacks.forEach(fn=>fn({data:{action,ok,data}})),16)
     }
   };
 },JSON.parse(fs.readFileSync(path.join(__dirname,'vues.json'),'utf8')));
 await page.route('**/*',route=>{
   if(route.request().url()==='https://waptext.invalid/index.html')return route.fulfill({contentType:'text/html; charset=utf-8',body:html});
   problems.push('Requête imprévue '+route.request().url());route.abort()
 });
 page.setDefaultTimeout(4800);
 await page.goto('https://waptext.invalid/index.html');
 const ready=async()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
 await page.waitForFunction(()=>window.calls.some(c=>c[1]==='probe'));await ready();
 const screen=async n=>{if(process.env.WX_SCREENS){await page.waitForTimeout(140);await page.screenshot({path:path.join(process.env.WX_SCREENS,n+'.png')})}};
 const click=async s=>page.locator(s).first().click();
 const nav=async name=>goToPage(page,name);
 const login=async()=>{await click('#dash-refresh');await page.fill('#apiUser','demo');await page.fill('#apiPass','Test-fictif');await click('#apiSubmit');await ready();await page.waitForSelector('.db-grid:visible').catch(async e=>{console.log(await page.evaluate(()=>[window.calls,document.getElementById('apiMsg').textContent,document.getElementById('status').textContent]));throw e})};
 await screen('Accueil');await login();await screen('Parc');
 assert.equal(await page.locator('[data-scope=all] strong').getAttribute('data-count'),'2000');
 await click('[data-scope=error]');
 assert.equal(await page.getAttribute('#machineCount','data-count'),'65');
 await click('#machineAll');await click('#machineImport');await click('#machineList');
 await ready();assert.equal((await page.inputValue('#raw')).split('\n').length,65);
 await click('#closeList');
 await nav('Postes');await screen('Postes');
 const main=page.locator('#main'),before=await main.boundingBox();
 const firstRow=page.locator('#machines tbody tr').first();
 // Référence 1360 × 910 avec les deux rangées du bureau et le lot de 65 postes.
 const menus=await page.locator('#deskMenus').boundingBox(),onglets=await page.locator('#deskStrip').boundingBox();
 assert(menus.height>0&&onglets.height>0&&menus.y+menus.height<=onglets.y,'Menus au-dessus des onglets');
 assert.equal((await page.locator('aside').first().boundingBox()).width,214);
 assert.equal(await page.getAttribute('#machineSelected','data-count'),'65');
 const ligne=await firstRow.boundingBox();
 assert(Math.abs(ligne.y-452)<2,'Première ligne à 452 px dans la vue de référence, obtenu '+ligne.y);
 const fin=await page.locator('#machines tbody tr.cx-host').nth(10).boundingBox();
 assert(fin.y+fin.height<=before.y+before.height,'Onze lignes complètes dans la grille');
 // Conserver aussi le budget initial du contenu hors bandeau.
 const bandeau=await page.locator('#wxDesk').boundingBox();
 assert(ligne.y-bandeau.height<420,'La sélection et la recherche laissent la place au tableau');
 await page.locator('#toggleHint').press('Enter');assert(await page.isVisible('#subtitle'));
 await page.locator('#toggleHint').press('Space');assert(await page.isHidden('#subtitle'));
 await page.locator('#toggleNav').press('Enter');assert(await page.isHidden('#nav'));
 assert((await main.boundingBox()).width>before.width+150);
 assert.equal(await page.getAttribute('#machineSelected','data-count'),'65');
 await page.locator('#toggleNav').press('Space');assert(await page.isVisible('#nav'));
 assert.equal(await page.locator('#openLots.has-selection strong').textContent(),'65');
 await page.keyboard.press('Control+k');
 const tools=page.locator('#quickRows [data-route]');
 const keys=await tools.evaluateAll(ns=>ns.map(n=>n.dataset.route));
 assert.equal(new Set(keys).size,keys.length);
 assert.equal(await page.locator('#quickRows h3').first().textContent(),'Vues récentes');
 await screen('Recherche-rapide');
 await page.keyboard.press('ArrowUp');assert(await tools.last().evaluate(n=>n===document.activeElement));
 await page.keyboard.press('ArrowDown');assert.equal(await page.evaluate(()=>document.activeElement.id),'quickInput');
 await page.fill('#quickInput','lot renommage');assert.equal(await tools.count(),1);
 assert.equal(await tools.getAttribute('data-route'),'Interventions');
 await page.fill('#quickInput','Maintenance journaux');assert.equal(await tools.getAttribute('data-route'),'Journaux');
 await page.fill('#quickInput','PC-SU-2000');await click('#quickRows button');
 await page.waitForFunction(()=>!document.getElementById('quickRows').childElementCount);
 assert.equal(await page.locator('.page:visible').getAttribute('id'),'Accueil');
 await click('#hostPackages');await ready();assert.equal(await page.locator('#pkgRows strong').count(),2);await screen('Fiche');
 for(const id of ['hostSoftware','hostUpdates']){await click('#'+id);await ready();assert.equal(await page.locator('#pkgRows strong').count(),2)}
 await nav('Serveur');await click('#sv-load');await ready();
 await nav('Depot');await click('#depotRefresh');await ready();await screen('Depot');
 await click('#depotTable tbody button');await ready();await page.locator('#dpCard').getByRole('button',{name:'Installations',exact:true}).click();await ready();assert.equal(await page.inputValue('#q-argument'),'exemple-bureautique');
 await click('[data-query-op=report]');await page.selectOption('#repSelect','24');await click('#q-run');await ready();
 assert.equal(await page.locator('#q-chart .wx-graph').count(),0);
 await click('[data-chart-type=line]');await screen('Rapport');await click('#q-pin');await click('#pinSave');await ready();
 assert.equal(await page.locator('#pins .wx-graph').getAttribute('data-lines'),'171');
 assert.deepEqual(await page.evaluate(()=>Object.keys(window.captured[0]).sort()),['config','id','title']);
 await page.evaluate(()=>document.getElementById('main').scrollTop=0);await screen('Epingle');
 for(const width of [510,780,1280]){
  await page.setViewportSize({width,height:800});
  const targets=await page.locator('nav [data-go]').evaluateAll(els=>els.map(e=>e.dataset.go));
  assert.equal(targets.length,26);assert.equal(new Set(targets).size,26);assert(targets.includes('Lots')&&!targets.includes('deploiement')&&!targets.includes('Operations'),'Déploiement a une seule entrée');assert(targets.includes('Traiter'));assert(!targets.includes('Inventaire'),'La fiche a une seule entrée');assert(targets.includes('Supervision'));assert(!targets.includes('Liste'));assert(targets.includes('ClientWapt'));assert(targets.includes('Lieux')&&!targets.includes('Pack')&&!targets.includes('Entreprise'));assert(targets.includes('Lots'));assert(targets.includes('Console'));
  if(width<=1010){
   assert.equal(await page.locator('#nav .wx-disclosure:visible').count(),0);
   assert.equal(await page.locator('#nav button[data-go]:visible').count(),26);
   assert(await page.locator('#nav').evaluate(n=>n.scrollWidth<=n.clientWidth+1&&
    Array.from(n.querySelectorAll('button[data-go]')).every(b=>b.title&&b.title===b.getAttribute('aria-label')&&b.getBoundingClientRect().width<=n.clientWidth)));
   const ids=['ClientWapt','Lieux','Reglages','Compte','Menu'];
   const shapes=await page.evaluate(ids=>ids.map(id=>document.querySelector('#nav [data-go="'+id+'"] path').getAttribute('d')),ids);
   assert.equal(new Set(shapes).size,ids.length);
   const client=page.locator('#nav [data-go=ClientWapt]'),hint=page.locator('#wx-nav-hint');
   await client.scrollIntoViewIfNeeded();await client.hover();await hint.waitFor();
   assert.equal(await hint.textContent(),'Client WAPT');
   await client.focus();await page.keyboard.press('ArrowDown');
   assert.equal(await page.evaluate(()=>document.activeElement.dataset.go),'Lieux');
   assert.equal(await hint.textContent(),'Sites et codes');
   for(const [key,target] of [['Home','Parc'],['End','Menu']]){
    await page.keyboard.press(key);
    await page.evaluate(()=>new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(done))));
    assert.equal(await page.evaluate(()=>document.activeElement.dataset.go),target);
    assert(await hint.isVisible());
    assert.equal(await hint.textContent(),await page.locator('#nav [data-go="'+target+'"]').getAttribute('aria-label'));
   }
   await page.keyboard.press('Escape');assert(await hint.isHidden());
  }
  for(const [home,child] of [['Lots','deploiement'],['Lots','Operations'],['Renommer','Interventions'],['Renommer','Ou'],['Service','Journaux'],['Service','Cache']]){
   assert(!targets.includes(child));
   await nav(child);await ready();
   assert.equal(await page.locator('#nav [aria-current=page]').getAttribute('data-go'),home);
   assert.equal(await page.locator('#pageModes [aria-pressed=true]').getAttribute('aria-controls'),child);
   assert.equal(await page.locator('.page:visible').getAttribute('id'),child);
   assert(await page.locator('#main').evaluate(el=>el.scrollWidth<=el.clientWidth+1),child+' '+width)
  }
  await page.locator('#pageModes [aria-pressed=true]').press('ArrowRight');
  assert.equal(await page.locator('.page:visible').getAttribute('id'),'Journaux');
  await page.keyboard.press('Alt+ArrowLeft');
  assert.equal(await page.locator('.page:visible').getAttribute('id'),'Cache');
  await page.emulateMedia({reducedMotion:'reduce'});
  await nav('Renommer');await ready();
  assert.equal(await page.locator('#Renommer').evaluate(el=>getComputedStyle(el).animationName),'none');
  await page.emulateMedia({reducedMotion:'no-preference'});
  await page.focus('#pageModes [aria-pressed=true]');
  for(const [key,mode] of [['ArrowRight','Interventions'],['ArrowRight','Ou'],['ArrowLeft','Interventions'],['Home','Renommer']]){
   await page.keyboard.press(key);await ready();
   assert.equal(await page.locator('.page:visible').getAttribute('id'),mode);
   assert.equal(await page.evaluate(()=>document.activeElement?.dataset.modePage),mode,'Focus clavier sur '+mode)
  }
  await page.keyboard.press('Alt+ArrowLeft');await ready();
  assert.equal(await page.locator('.page:visible').getAttribute('id'),'Interventions');
  assert.equal(await page.evaluate(()=>document.activeElement.id),'title');
  for(const name of width===510?['ClientWapt','Pack','Annuaire']:targets){
   await nav(name);await ready();
   assert.equal(await page.locator('.page:visible').getAttribute('id'),name);
   assert(await page.locator('#main').evaluate(el=>el.scrollWidth<=el.clientWidth+1),name+' '+width);
  }
 }
 await nav('Parc');await click('#apiOpen');await click('#apiLogout');await ready();
 assert.equal(await page.locator('#dashboard tbody tr, #machines tbody tr,#pinGrid .card,#q-rows tr,#pkgRows strong').count(),0);
 await login();assert.equal(await page.locator('#pinGrid .card').count(),1);
 assert.equal(await page.locator('#pins .wx-graph').count(),0);
 await click('#pinGrid .actions button');await ready();assert.equal(await page.locator('#pins .wx-graph').count(),1);
 await click('#pinGrid button.red');await ready();assert.equal(await page.locator('#pinGrid .card').count(),0);
 await nav('Reglages');await ready();
 const settings=page.locator('#wxFeatures');
 await settings.locator('summary').click();
 const feature=key=>settings.locator('[data-feature="'+key+'"]');
 const apply=settings.getByRole('button',{name:'Appliquer',exact:true});
 await feature('Console').waitFor();
 assert(await settings.locator('[data-feature]').count()>=80);
 for(const key of ['Console','Renommer','Ou','motion','unlockAccount','startService','Supervision','quick','send']){
  await feature(key).uncheck()
 }
 await settings.getByRole('searchbox').fill('dEverrouiller');
 assert.equal(await settings.locator('[data-feature]:visible').count(),1);
 await settings.getByRole('searchbox').fill('');
 await screen('Fonctionnalites');
 await apply.click();await page.waitForFunction(()=>window.styleSent?.disabled?.length===9&&!displayState.pending());
 assert(await page.locator('#finder').isHidden());
 assert(await page.locator('nav [data-go="Supervision"]').isHidden());
 await page.keyboard.press('F12');await page.keyboard.press('Control+k');
 assert(await page.locator('#Reglages').isVisible());assert(!await page.locator('#searchBox').isVisible());
 const sentBefore=await page.evaluate(()=>calls.length);
 assert.equal(await page.evaluate(()=>send('Studio',{module:'Annuaire',form:{op:'accountUnlock'}})),false);
 assert.equal(await page.evaluate(()=>send('Admin',{op:'DeployConfirm'})),false);
 assert.equal(await page.evaluate(()=>send('StartService')),false);
 assert.equal(await page.evaluate(()=>calls.length),sentBefore);
 await page.evaluate(()=>show('Renommer'));assert(await page.locator('#Reglages').isVisible());
 await page.evaluate(()=>document.querySelector('nav [data-go=Renommer]').click());await ready();
 assert(await page.locator('#Interventions').isVisible());
 assert.equal(await page.locator('#pageModes button').count(),1);
 assert.equal(await page.locator('#Interventions').evaluate(n=>getComputedStyle(n).animationName),'none');
 await nav('Reglages');await ready();
 await page.evaluate(()=>{window.rejectStyle=true});
 await settings.getByRole('button',{name:'Tout activé'}).click();await apply.click();
 await page.waitForFunction(()=>!displayState.pending());assert(!await feature('Console').isChecked());
 await page.evaluate(()=>{window.rejectStyle=false});
 await settings.getByRole('button',{name:'Tout activé'}).click();await apply.click();
 await page.waitForFunction(()=>!displayState.pending());assert(await feature('Console').isChecked());
 assert(await page.locator('#finder').isVisible());
 assert.deepEqual(await page.evaluate(()=>styleSent.disabled),[]);
 for(const key of ['deploy.install','names','windows','schedule'])await feature(key).uncheck();
 await apply.click();await page.waitForFunction(()=>window.styleSent?.disabled?.length===4&&!displayState.pending());
 assert.equal(await page.locator('[data-deploy-op=install]').getAttribute('aria-pressed'),'false');
 assert.equal(await page.locator('[data-deploy-op=remove]').getAttribute('aria-pressed'),'true');
 assert.deepEqual(await page.evaluate(()=>{
  const before=calls.length,raw=$('raw').value,input=$('fleetInput').value;
  show('Liste');wxSource.list(['TEST01']);wxSource.prepare(['TEST02']);
  return [send('Admin',{op:'Deploy',operation:'install'}),send('Admin',{op:'CampaignPrepare'}),
    send('CreateHours'),calls.length===before,$('raw').value===raw,$('fleetInput').value===input]
 }),[false,false,false,true,true,true]);
 assert(await page.locator('#Reglages').isVisible());
 for(const key of ['remove','auditPackage','audit','update','upgrade'])await feature('deploy.'+key).uncheck();
 await apply.click();await page.waitForFunction(()=>window.styleSent?.disabled?.length===9&&!displayState.pending());
 assert(await page.locator('#deploy-prepare').isDisabled());
 await feature('deploy.remove').check();await apply.click();
 await page.waitForFunction(()=>window.styleSent?.disabled?.length===8&&!displayState.pending());
 await nav('deploiement');await ready();
 assert(await page.locator('#deploy-package').isVisible());
 assert.deepEqual(problems,[]);
 console.log('35 écrans dont Supervision, Lots et Console, menu compact et clavier à 510 px, 2 000 postes, import intégré, fiche, dépôt, rapport 24, épinglage, déconnexion/reconnexion. Aucun accès réseau.');
}finally{await browser.close()}
})().catch(err=>{console.error(err);process.exit(1)})
