'use strict';
const goToPage=require('./navigation');
const fs=require('node:fs'),path=require('node:path');
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
(async()=>{
 // Le fichier de la livraison contient déjà les scripts et la mise en page de l’application.
 const root=path.join(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web');
 const html=fs.readFileSync(path.join(root,'index.html'),'utf8');
 assert.ok(html.includes('window.wxSource='),'Le contrôleur WAPT manque au fichier index.html assemblé.');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1140,height:800}});
  const failures=[];page.setDefaultTimeout(7500);
  page.on('pageerror',e=>failures.push(e.message));
  page.on('request',r=>failures.push(r.url()));
  function bridge(){
   const listeners=[];
   window.chrome=window.chrome||{};
   window.chrome.webview={
    addEventListener(event,fn){if(event==='message')listeners.push(fn)},
    postMessage({action}){
     if(action!=='Init')return;
     setTimeout(()=>listeners.forEach(f=>f({data:{action:'Init',ok:true,data:{target:'PC001',page:'Requetes',accounts:[],active:''}}})),2)
    }
   }
  }
  await page.setContent(html.replace('<script>',()=>'<script>('+bridge.toString()+')()</script><script>'));
  await page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  assert.ok(await page.locator('#Requetes').isVisible());
  await page.evaluate(()=>{
   let seq=0;window.trace=[];window.names=[];
   const hosts=Array.from({length:2137},(_,i)=>({name:'PC'+i,uuid:'UUID-'+i,status:i%2?'OK':'ERROR',version:'2.7',ip:'192.0.2.1',inventory:'2026-12-28',contact:'2026-12-28'}));
   const records=hosts.map((h,i)=>[h.name,i%2?'Créteil':'Aix',h.uuid]);
   const common={server:'wapt.example.invalid',stamp:'2026-12-28 11:15',warning:'Démonstration <img src=x>'};
   window.eventQuery=detail=>window.dispatchEvent(new CustomEvent('wxQuery',{detail}));
   function invoke(op,arg,done,data){
    window.trace.push({op,arg});
    const id=++seq,time='11:15:42';
    window.eventQuery({id,op,arg,status:'running',time});
    if(op==='hosts')window.dispatchEvent(new Event('wxClear'));
    if(window.defer){window.resume=()=>done(data);return}
    const status=window.state||'ok',count=(data.values||data.rows||data.packages||data.hosts||[]).length;
    window.eventQuery({id,op,arg,status,time,ms:1288,count,error:status==='error'?'Accès refusé <img src=x>':''});
    if(status==='ok'&&op==='hosts')window.dispatchEvent(new CustomEvent('wxData',{detail:{...common,...data}}));
    if(status==='ok')done({...common,...data})
   }
   window.wxSource={...window.wxSource,
    hosts(done,refresh){window.fresh=refresh;invoke('hosts','',done,{hosts})},
    host(arg,done){invoke('host',arg,done,{uuid:arg,packages:[{name:'outil',version:'2',status:'OK',date:'2026-12-28',audit:'WARNING'}]})},
    catalog(done){if(window.offline)return false;invoke('catalog','',done,{packages:[{name:'outil',version:'2'},{name:'outil-suivant',version:'3.2'},{name:'outil-suivant',version:'2.0'}]})},
    package(arg,done){invoke('package',arg,done,{rows:[{name:arg==='outil-suivant'?'PC15':'WX01',uuid:arg==='outil-suivant'?'UUID-15':'',package:arg,version:'1',status:'ERROR'}]})},
    report(arg,done){
     const rows={
      '24':{columns:['computer_name','host_id (uuid)','host_status','install_date','last_seen_on','name','version'],values:[
       ['PC3','UUID-3','OK','','','PC8','1'],
       ['PC3','uuid-3','OK','','','Autre','2'],
       ['PC4','UUID-3','OK','','','Conflit','3'],
       ['PC5','inconnu','OK','','','Absent','4']
      ]},
      '25':{columns:['host_id (uuid)','name'],values:[['UUID-44','Logiciel stocké']]},
      '19':{columns:['computer_name','Site','UUID'],values:records},
      '20':{columns:['nom','Service'],values:[['WX01','Dsi']]},
      '21':{columns:['Poste','computer_fqdn'],values:[['PC01','PC01.example.invalid'],['pc01','pc01.example.invalid'],['x|y','<img src=x>']]},
      '22':{columns:['Poste'],values:[]},'23':{columns:['Poste'],values:[['PC01','surplus']]}
     };
     invoke('report',arg,done,rows[arg]||{})
    },
    prepare(ns){window.names=ns;window.last='prepare'}
   }
  });
  const click=selector=>page.locator(selector).click();
  const mode=op=>click('[data-query-op="'+op+'"]');
  const query=async(op,arg)=>{await mode(op);if(arg!==undefined)await page.fill('#q-argument',arg);await click('#q-run')};
  const text=selector=>page.locator(selector).innerText();
  const ids=async()=>page.evaluate(()=>window.names);
  const recent=async()=>page.evaluate(()=>window.trace.at(-1));
  assert.equal(await page.locator('#q-rows tr').count(),0);
  const view=page.locator('#q-postes');
  const scope=async expected=>{
   const before=await page.evaluate(()=>trace.length);
   await view.click();
   assert.ok(await page.locator('#Postes').isVisible());
   assert.equal((await text('#machineScope small')).replace(/\s/g,''),expected+'sur2137postes');
   assert.equal(await page.evaluate(()=>trace.length),before);
   await goToPage(page,'Requetes')
  };
  await query('hosts');
  await scope(2137);
  assert.equal(await page.evaluate(()=>window.fresh),true);
  assert.equal(await page.getAttribute('#q-hostsTable','aria-rowcount'),'2138');assert(await page.locator('#q-rows tr').count()<60,'Seules les lignes visibles sont dessinées');
  assert.equal(await page.locator('#q-history [data-query-id]').count(),1);
  assert.match(await text('#q-history'),/Terminée/);assert.match(await text('#q-history'),/\d\d\/\d\d\/\d{4} \d\d:\d\d · à l’instant/);
  assert.match(await text('#q-history'),/1,29 s/);
  await page.focus('#q-hostsHolder');for(let i=0;i<51;i++)await page.keyboard.press('ArrowDown');
  assert.equal(await text('#q-rows tr:focus td:first-of-type'),'PC50');
  await click('#q-rows tr:focus button');
  assert.deepEqual(await recent(),{op:'host',arg:'UUID-50'});
  assert.match(await text('#q-rows'),/Avertissement/);
  await click('#q-history [data-query-id="2"] button');
  assert.deepEqual(await recent(),{op:'host',arg:'UUID-50'});
  await page.evaluate(()=>window.offline=true);
  await query('catalog');assert.match(await text('#q-empty'),/non lancée/);
  await page.evaluate(()=>window.offline=false);
  await query('catalog');
  assert.equal(await page.locator('#q-list').count(),0);
  assert.equal(await page.locator('#q-prepare').isVisible(),false);
  const packages=page.locator('#query-package-list'),openCatalog=page.locator('#q-packages');
  const called=()=>page.evaluate(()=>trace.length);
  const initialCalls=await called();
  assert.ok(await openCatalog.isHidden());
  await mode('package');
  assert.equal(await called(),initialCalls);
  assert.ok(await openCatalog.isVisible());assert.ok(await packages.isHidden());
  await page.fill('#q-argument','nom-manuel');
  await page.evaluate(()=>window.offline=true);
  await openCatalog.click();assert.match(await text('#q-error'),/indisponible/);
  assert.equal(await page.inputValue('#q-argument'),'nom-manuel');
  await page.evaluate(()=>window.offline=false);
  await openCatalog.click();
  assert.deepEqual(await recent(),{op:'catalog',arg:''});
  assert.equal(await called(),initialCalls+1);assert.ok(await packages.isVisible());
  assert.equal(await page.inputValue('#q-argument'),'nom-manuel');
  const item=packages.locator('[data-package="outil-suivant"]');
  assert.equal(await item.count(),1);
  assert.match(await item.innerText(),/3.2.*2.0/);
  await item.click();
  assert.equal(await item.getAttribute('aria-selected'),'true');
  assert.equal(await page.inputValue('#q-argument'),'outil-suivant');
  assert.equal(await called(),initialCalls+1);
  assert.match(await text('#q-rows'),/outil-suivant/);
  await mode('report');assert.equal(await page.inputValue('#q-argument'),'');
  assert.ok(await openCatalog.isHidden());assert.ok(await packages.isHidden());
  await mode('package');assert.equal(await page.inputValue('#q-argument'),'outil-suivant');
  assert.equal(await called(),initialCalls+1);
  await click('#q-run');
  assert.deepEqual(await recent(),{op:'package',arg:'outil-suivant'});
  await scope(1);
  await page.fill('#q-argument','autre-manuel');
  assert.equal(await item.getAttribute('aria-selected'),'false');
  await query('package','outil');assert.ok(await view.isDisabled());
  assert.deepEqual(await recent(),{op:'package',arg:'outil'});
  assert.match(await text('#q-rows'),/WX01/);
  await click('#q-prepare');assert.deepEqual(await ids(),['WX01']);
  for(const arg of ['0','-4','1.1','19&test','SELECT * FROM test','99999999999999999999999999999999999999']){
   await query('report',arg);
   assert.match(await text('#q-error'),/entier positif/);assert.deepEqual(await recent(),{op:'package',arg:'outil'})
  }
  await query('report','19');
  assert.deepEqual(await recent(),{op:'report',arg:'19'});
  await click('#q-prepare');
  assert.equal((await ids()).length,2137);assert.equal(await page.evaluate(()=>window.last),'prepare');
  // Un filtre de colonne compte comme la recherche : le bilan et Postes reçoivent ces lignes, et rien d’autre.
  await page.focus('#q-reportHolder');await page.keyboard.press('End');
  assert.equal(await page.locator('#q-rows tr:focus').getAttribute('aria-rowindex'),'2138');
  await click('#q-reportTable th:first-of-type .tw-funnel');await page.fill('#wxTableFilter input[type=search]','PC213');await page.keyboard.press('Enter');
  assert.equal((await text('#q-count')).replace(/\s/g,''),'8/2137lignes');
  await click('#q-prepare');assert.equal((await ids()).length,8);await scope(8);
  await click('#q-reportClear');
  await page.fill('#q-search','creteil');await page.press('#q-search','Enter');
  await scope(1068);
  await click('#q-prepare');assert.equal((await ids()).length,1068);
  assert.equal((await ids())[0],'PC1');
  await page.fill('#q-search','pas-de-resultat');await page.press('#q-search','Enter');
  assert.match(await text('#q-reportHolder'),/filtre/);assert.ok(await page.locator('#q-prepare').isDisabled());
  assert.ok(await view.isDisabled());
  await query('report','24');
  assert.match(await text('#q-match-summary'),/1 poste du parc.*1 doublon.*1 sans correspondance.*1 ligne ambiguë/s);
  await scope(1);
  await query('report','25');assert.ok(await page.locator('#q-prepare').isHidden());await scope(1);
  await query('report','20');assert.ok(await view.isHidden());assert.equal(await page.locator('#q-prepare').isVisible(),false);
  await query('report','21');await click('#q-prepare');assert.deepEqual(await ids(),['PC01']);
  await page.selectOption('#q-name-column','1');await click('#q-prepare');assert.deepEqual(await ids(),['PC01.EXAMPLE.INVALID']);
  assert.equal(await page.locator('#queries img').count(),0);
  await query('report','22');assert.match(await text('#q-empty'),/aucune ligne/);
  await query('report','23');assert.match(await text('#q-empty'),/non exploitable/);
  await page.evaluate(()=>window.state='error');await query('report','19');
  assert.match(await text('#q-empty'),/refusé/);assert.match(await text('#q-history'),/Erreur/);
  assert.equal(await page.locator('#queries img').count(),0);
  await page.evaluate(()=>window.state='cancel');await query('catalog');
  assert.match(await text('#q-empty'),/annulée/);
  await page.evaluate(()=>{window.state='ok';window.eventQuery({id:900,op:'host',arg:'',status:'ok',ms:601,count:0})});
  assert.ok(await page.locator('[data-query-id="900"] button').isDisabled());
  await query('report','19');
  for(const width of [780,840,1140]){
   await page.setViewportSize({width,height:720});
   assert.equal(await page.locator('#queries').evaluate(n=>n.scrollWidth>n.clientWidth+1),false)
  }
  await page.evaluate(()=>window.dispatchEvent(new Event('wxClear')));
  assert.equal(await page.locator('#q-rows tr').count(),0);
  assert.equal(await page.inputValue('#q-argument'),'19');
  assert.match(await text('#q-history'),/Rapport/);
  await page.evaluate(()=>window.defer=true);await query('report','19');
  assert.match(await text('#q-history'),/En cours/);
  await page.evaluate(()=>{window.dispatchEvent(new Event('wxLogout'));window.resume()});
  assert.equal(await page.locator('#q-rows tr').count(),0);
  assert.equal(await page.locator('#q-history [data-query-id]').count(),0);
  await mode('report');assert.equal(await page.inputValue('#q-argument'),'');
  await mode('package');assert.equal(await page.inputValue('#q-argument'),'');
  assert.ok(await packages.isHidden());
  await openCatalog.click();
  await page.evaluate(()=>{window.dispatchEvent(new Event('wxLogout'));window.resume()});
  await mode('package');assert.ok(await packages.isHidden());
  assert.equal(await page.inputValue('#q-argument'),'');
  assert.equal(await page.locator('#q-history [data-query-id]').count(),0);
  assert.deepEqual(failures,[]);
  console.log('Requêtes OK. Cinq lectures simulées, choix explicite du paquet, saisie manuelle, rapprochement du parc, historique, relance, autorisations, pagination, filtrage, transfert de 2 137 postes, annulation et déconnexion. Aucune requête réseau.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err.message.slice(0,320),err.stack.slice(-240));process.exitCode=1});

