'use strict';
const goToPage=require('./navigation');
const fs=require('fs');
const {chromium}=require('playwright');
const assert=require('node:assert/strict');
const path=require('path');
(async()=>{
 // Le fichier de la livraison contient déjà les scripts et la mise en page de l’application.
 const root=path.join(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web');
 const html=fs.readFileSync(path.join(root,'index.html'),'utf8');
 assert.ok(html.includes('window.wxSource='),'Le contrôleur WAPT manque au fichier index.html assemblé.');
 assert.ok(html.includes('window.wxPackages'),'Le sélecteur de paquets manque à l’interface assemblée.');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 const fake=()=>{
  window.calls=[];
  const listeners=[];
  window.chrome=window.chrome||{};
  window.chrome.webview={
   addEventListener(event,fn){if(event==='message')listeners.push(fn)},
   postMessage(payload){
    calls.push(payload);
    const {action,kind}=payload;
    const data=action==='Init'?{page:'Toolbox',target:'WX-01'}:((action==='Diagnostic'||action==='Inspect')?
     {text:(kind||'Inspect')+' <img src=x onerror=alert(1)> & résultat'}:{message:'Transmis.'});
    setTimeout(()=>{
     for(const fn of listeners)fn({data:window.fail?{action,ok:false,error:'Erreur simulée'}:{action,ok:true,data}});
     window.fail=false;
    },5)
   }
  };
 };
 try{
  const page=await browser.newPage({viewport:{width:1140,height:800}});
  const failures=[];
  page.on('pageerror',e=>failures.push(e.message));
  page.on('request',r=>failures.push('Requête imprévue '+r.url()));
  await page.route('**/*',r=>r.abort());
  page.setDefaultTimeout(7500);
  await page.setContent(html.replace('<script>',()=>'<script>('+fake.toString()+')()</script><script>'));
  const ready=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  const last=()=>page.evaluate(()=>calls.at(-1));
  const click=async selector=>{await page.locator(selector).click();await ready()};
  const button=async (tab,name)=>{await page.locator('#at-'+tab).getByRole('button',{name,exact:true}).click();await ready()};
  const overflow=async()=>assert.equal(await page.locator('#atelier').evaluate(n=>n.scrollWidth>n.clientWidth+1),false);
  await ready();
  if(failures.length)throw Error(failures.join('\n'));
  // « Agir sur le poste » reste masqué tant qu’aucun geste n’est déclaré.
  assert.equal(await page.locator('#atelier [role=tab]:visible').count(),await page.evaluate(()=>wxPanneau.panels().length?6:5));
  assert.equal(await page.locator('#atelier [data-kind]').count(),12);
  for(const kind of ['Disques','Batterie','Impression','Correctifs','Pilotes','WindowsUpdate','Memoire','Materiel','Horloge','Profils','Reseau','Fiabilite']){
   await click('#atelier [data-kind="'+kind+'"]');
   // Le numéro relie la réponse à sa demande. Le reste du message ne change pas.
   const {rid,...asked}=await last();assert(Number.isInteger(rid)&&rid>0);
   assert.deepEqual(asked,{action:'Diagnostic',kind,target:'WX-01'})
  }
  assert.equal(await page.locator('#atelier img').count(),0);
  await button('diagnostic','Copier');
  assert.match((await last()).text,/Fiabilite <img/);
  assert.equal((await last()).action,'AtelierCopy');
  await button('diagnostic','Enregistrer…');
  assert.equal((await last()).action,'AtelierSave');
  await page.fill('#target','');
  await click('#atelier [data-kind=Memoire]');
  assert.equal((await last()).action,'AtelierSave');
  // Les gestes proposés pour un poste partent avec son compte rendu, même si le diagnostic du suivant échoue.
  const suites=()=>page.locator('#at-diagnostic [data-suite]').count();
  await page.fill('#target','WX-03');
  await click('#atelier [data-kind=Impression]');
  assert.equal(await suites(),1);
  await page.fill('#target','WX-02');
  assert.equal(await suites(),0);
  await page.evaluate(()=>window.fail=true);
  await click('#atelier [data-kind=Memoire]');
  assert.match(await page.locator('#at-diagnostic').innerText(),/Erreur simulée/);
  assert.equal(await suites(),0);
  await click('#at-paquet-tab');
  await button('paquet','Choisir un fichier .wapt…');
  assert.deepEqual(await last(),{action:'Inspect'});
  await button('paquet','Copier');
  assert.match((await last()).text,/Inspect <img/);
  await click('#at-listes-tab');
  await page.fill('#at-list-a','wx01|WX01|WX02,WX04;wx05');
  await page.fill('#at-list-b','computer_name;site\nWX02;B\nWX04;A\nWX09;B\nWX09;B\n*;B');
  await button('listes','Comparer');
  const filter=tab=>page.locator('#at-filter-at-'+tab).inputValue();
  const choice=async (tab,label)=>page.locator('#at-'+tab+' .at-options button').filter({hasText:label}).first().click();
  assert.equal(await filter('listes'),'WX01|WX05');
  for(const [label,expected] of [['B sans A','WX09'],['En commun','WX02|WX04'],['Doublons de A','WX01'],['Doublons de B','WX09'],['Ensemble','WX01|WX02|WX04|WX05|WX09']]){
   await choice('listes',label);
   assert.equal(await filter('listes'),expected)
  }
  await button('listes','Copier le filtre');
  assert.equal((await last()).text,'WX01|WX02|WX04|WX05|WX09');
  const many=Array.from({length:2137},(_,i)=>'PC'+i);
  await page.locator('#at-list-a').evaluate((n,v)=>{n.value=v;n.dispatchEvent(new Event('input'))},many.join('\n'));
  await page.fill('#at-list-b','');
  await button('listes','Comparer');
  assert.equal(await filter('listes'),many.join('|'));
  await button('listes','Préparer le bilan');
  assert.equal(await page.inputValue('#fleetInput'),many.join('\n'));
  assert.ok(await page.locator('#fleetInput').isVisible());
  assert.notEqual((await last()).action,'Fleet');
  await goToPage(page,'Toolbox');await ready();
  await click('#at-export-tab');
  if(!(await page.locator('#at-export-manual').evaluate(n=>n.open)))await click('#at-export-manual > summary');
  const data = [
   'sep=;',
   'Nom du poste;uuid;Dernier inventaire;host_status;Version WAPT;Description',
   'WX01;{ABC};2020-01-02T03:04:05.321Z;OK;2.5;"test;test"',
   'wx01;DEF;;ERROR;2.5;"ligne 1\nligne 2"',
   'WX02;abc;01/01/2021 16:52;0 erreurs;2.4;"<img src=x>"',
   'WX03;;31/02/2026;FAILED;2.5;"a""b"',
  ].join('\r\n');
  await page.fill('#at-csv',data);
  await button('export','Analyser');
  assert.equal(await filter('export'),'WX01|WX02|WX03');
  for(const [label,expected] of [['UUID répétés','WX01|WX02'],['Noms répétés','WX01'],['Autre version','WX02'],['État en erreur','WX01|WX03'],['Inventaire >','WX01|WX02'],['Inventaire non daté','WX01|WX03']]){
   await choice('export',label);assert.equal(await filter('export'),expected)
  }
  await button('export','Enregistrer le rapport…');
  assert.match((await last()).text,/4 lignes de données/);
  assert.equal((await last()).action,'AtelierSave');
  await page.selectOption('#at-export .at-versions','2.4');
  await choice('export','Autre version');
  assert.equal(await filter('export'),'WX01|WX03');
  assert.equal(await page.locator('#atelier img').count(),0);
  await page.locator('#at-export input[type=file]').setInputFiles({name:'test.tsv',mimeType:'text/plain',buffer:Buffer.from('\ufeffcomputer_fqdn\tlast_seen_on\twapt_version\r\nwx01.wxdemo.local\t2020-01-01\t2.4\r\n','utf16le')});
  await page.waitForFunction(()=>document.querySelector('#at-filter-at-export').value==='WX01.WXDEMO.LOCAL');
  await page.fill('#at-csv','colA,colB\nZ01,2.1\nZ02,2.2');
  await button('export','Analyser');
  await page.locator('#at-export details .trio select').first().selectOption('0');
  assert.equal(await filter('export'),'Z01|Z02');
  // WAPTEXT écrit « – » pour une valeur absente. Deux postes sans UUID n’en partagent pas un.
  await page.fill('#at-csv','computer_name;uuid;wapt_version\nWX01;–;2.5\nWX02;–;–');
  await button('export','Analyser');
  await choice('export','UUID absent');assert.equal(await filter('export'),'WX01|WX02');
  assert.equal(await page.locator('#at-export .at-options button',{hasText:/UUID répétés|Autre version/}).count(),0);
  await page.fill('#at-csv','computer_name;uuid\nA;"B');
  await button('export','Analyser');
  assert.match(await page.locator('#at-export').innerText(),/guillemet/);
  const sample=['computer_name;uuid;last_inventory_on;host_status;wapt_version',...Array.from({length:2000},(_,i)=>'WX'+i+';UUID'+i+';2020-01-01;OK;2.5')].join('\n');
  await page.locator('#at-export input[type=file]').setInputFiles({name:'parc.csv',mimeType:'text/csv',buffer:Buffer.from(sample)});
  await page.waitForFunction(()=>document.querySelector('#at-filter-at-export').value.endsWith('WX1999'));
  assert.equal((await filter('export')).split('|').length,2000);
  await click('#at-suivi-tab');
  if(!(await page.locator('#at-suivi-manual').evaluate(n=>n.open)))await click('#at-suivi-manual > summary');
  await page.fill('#at-deploy-source','poste;paquet;version;statut\nWX01;outil;2;OK\nWX02;outil;1;ERROR\nWX03;outil;1;OK\nWX04;outil;2;PENDING\nWX05;outil;2;OK\nWX06;autre;1;OK\nWX07;outil;2;OK\nWX07;outil;2;Erreur\nWX01;outil;2;OK');
  await page.fill('#at-deploy-expected','WX01|WX02|WX03|WX04|WX06|WX07|WX08');
  await button('suivi','Lire l’export');
  const local=page.locator('#at-local-package-list .pk-hit'),online=page.locator('#at-wapt-package-list .pk-hit');
  assert.equal(await page.locator('#at-suivi datalist,#at-suivi input[list]').count(),0);
  for(const id of ['deploy-package','deploy-version','wapt-package','wapt-version']){
   assert.equal(await page.locator('#at-'+id).evaluate(n=>n.tagName),'INPUT')
  }
  const selected=id=>page.locator('#at-'+id+'-package-list .pk-hit[aria-selected="true"]').evaluateAll(rows=>rows.map(r=>[r.dataset.package,r.dataset.version]));
  assert.equal(await local.count(),3);
  assert.equal(await page.inputValue('#at-deploy-package'),'');
  const beforePick=await page.evaluate(()=>calls.length);
  await local.filter({hasText:'outil'}).filter({hasText:'2'}).click();
  assert.deepEqual(await selected('local'),[['outil','2']]);
  assert.equal(await page.inputValue('#at-deploy-package'),'outil');
  assert.equal(await page.inputValue('#at-deploy-version'),'2');
  assert.equal(await filter('suivi'),'');
  assert.equal(await page.evaluate(()=>calls.length),beforePick);
  await page.fill('#at-deploy-package','autre');
  assert.equal(await page.inputValue('#at-deploy-version'),'1');
  await page.fill('#at-deploy-package','OUTIL');
  assert.equal(await page.inputValue('#at-deploy-version'),'');
  await page.fill('#at-deploy-version','3');
  assert.deepEqual(await selected('local'),[]);
  await button('suivi','Établir le suivi');
  assert.match(await page.locator('#at-suivi').innerText(),/0 sur 7 conformes/);
  await local.filter({hasText:'outil'}).filter({hasText:'2'}).click();
  assert.equal(await filter('suivi'),'');
  await button('suivi','Établir le suivi');
  assert.equal(await filter('suivi'),'WX02|WX03|WX04|WX06|WX07|WX08');
  for(const [label,result] of [['OK','WX01'],['Échecs','WX02'],['Indéterminé','WX04|WX06|WX07'],['Autre version','WX03'],['Conflits','WX07'],['Hors cible','WX05'],['Absents de l’export','WX08']]){
   await choice('suivi',label);assert.equal(await filter('suivi'),result)
  }
  await button('suivi','Préparer le bilan');
  assert.equal(await page.inputValue('#fleetInput'),'WX08');
  await goToPage(page,'Toolbox');await ready();
  await page.fill('#at-deploy-source','poste;package;version;version;install_status\nWX01;test;1;2;OK');
  await page.fill('#at-deploy-expected','');
  await button('suivi','Lire l’export');
  assert.match(await page.locator('#at-suivi').innerText(),/ambigus/);
  assert.equal(await local.count(),0);
  const fields=page.locator('#at-suivi #at-suivi-manual details .cols select');
  await fields.nth(2).selectOption('0');
  assert.match(await page.locator('#at-suivi').innerText(),/en conflit/);
  await fields.nth(2).selectOption('2');
  assert.equal(await page.inputValue('#at-deploy-version'),'1');
  await fields.nth(2).selectOption('3');
  assert.equal(await page.inputValue('#at-deploy-version'),'2');
  await button('suivi','Établir le suivi');
  await choice('suivi','OK');assert.equal(await filter('suivi'),'WX01');
  await page.fill('#at-deploy-source','computer_fqdn\tpackage_name\tpackage_version\tinstall_status\nWX03.wxdemo.local\toutil\t1.1\tINSTALLED\nWX02.wxdemo.local\toutil\t1.1\tUNKNOWN');
  await button('suivi','Lire l’export');
  await button('suivi','Établir le suivi');
  assert.equal(await filter('suivi'),'WX02.WXDEMO.LOCAL');
  await button('suivi','Enregistrer le rapport…');
  assert.equal((await last()).action,'AtelierSave');
  assert.match((await last()).text,/1 sur 2 conformes/);
  // Réponses du contrôleur au format natif, sans construction de CSV intermédiaire.
  await page.evaluate(names=>{
   const hosts=names.map((name,i)=>({name,fqdn:name+'.example.invalid',uuid:'uuid-'+i,inventory:'2020-03-04',contact:'2020-03-05',version:i%2?'2.7':'2.6',status:i<2?'ERROR':'OK'}));
   const meta={server:'wapt.example.invalid',stamp:'2026-12-28T10:52',warning:'Données de démonstration <img src=x>'};
   window.directCalls=[];window.prepared=[];
   const statuses=[
    ['PC0','OK','2.1-1'],['PC1','ERROR','1'],['PC2','OK','2.0-1'],['PC3','PENDING','2.1-1'],
    ['PC4','OK','2.1-1'],['PC4','ERROR','2.1-1'],['PC5.example.invalid','OK','2.1-1'],['PC6','','2.1-1'],
    ['PC7','OK',''],['PC8','OK','2.1-1'],['PC9','OK','2.1-1','autre'],['EXTRA','OK','2.1-1']
   ];
   window.wxSource={...window.wxSource,
    hosts(done,refresh=false){
     window.directCalls.push({op:'hosts',refresh});
     if(refresh)window.dispatchEvent(new Event('wxClear'));
     setTimeout(()=>done({...meta,hosts}),1)
    },
    prepare(names){window.prepared=names},
    catalog(done){
     window.directCalls.push({op:'catalog'});
     setTimeout(()=>done({...meta,packages:[{name:'exemple',version:'2.1-1'},{name:'autre',version:'1'},{name:'autre',version:'2'}]}),1)
    },
    package(name,done){
     window.directCalls.push({op:'package',name});
     const rows=statuses.map(([name,status,version,pkg='exemple'])=>({name,status,version,package:pkg}));
     const data={...meta,hosts:[...hosts,{name:'PC8',uuid:'AUTRE'}],rows};
     if(window.deferred){window.reply=()=>done(data);return}
     setTimeout(()=>done(data),1)
    }
   };
   window.dispatchEvent(new Event('wxClear'))
  },many);
  assert.equal(await filter('suivi'),'');
  assert.equal(await page.inputValue('#at-deploy-source'),'');
  await click('#at-export-tab');
  await click('#at-wapt-hosts');
  await page.waitForFunction(()=>document.querySelector('#at-filter-at-export').value.endsWith('PC2136'));
  assert.equal(await filter('export'),many.join('|'));
  assert.equal(await page.inputValue('#at-csv'),'');
  assert.match(await page.locator('#at-export').innerText(),/wapt\.example\.invalid/);
  assert.equal(await page.locator('#atelier img').count(),0);
  await choice('export','État en erreur');
  assert.equal(await filter('export'),'PC0|PC1');
  await choice('export','Tous les postes');
  await button('export','Préparer le bilan');
  assert.deepEqual(await page.evaluate(()=>window.prepared),many);
  await click('#at-wapt-refresh');
  await page.waitForFunction(()=>document.querySelector('#at-filter-at-export').value.endsWith('PC2136'));
  assert.deepEqual(await page.evaluate(()=>window.directCalls),[{op:'hosts',refresh:false},{op:'hosts',refresh:true}]);
  await click('#at-listes-tab');
  await click('#at-wapt-a');await click('#at-wapt-b');
  await page.waitForFunction(()=>document.querySelector('#at-list-b').value.endsWith('PC2136'));
  assert.equal(await page.inputValue('#at-list-a'),many.join('\n'));
  assert.equal(await page.inputValue('#at-list-b'),many.join('\n'));
  await button('listes','Comparer');await choice('listes','En commun');
  assert.equal(await filter('listes'),many.join('|'));
  await click('#at-suivi-tab');
  await click('#at-wapt-catalog');
  await page.waitForFunction(()=>document.querySelectorAll('#at-wapt-package-list .pk-hit').length===3);
  assert.equal(await local.count(),0);
  const count=()=>page.evaluate(()=>[calls.length,directCalls.length]);
  const before=await count();
  await online.filter({hasText:'autre'}).filter({hasText:'2'}).click();
  assert.equal(await page.inputValue('#at-wapt-package'),'autre');
  assert.equal(await page.inputValue('#at-wapt-version'),'2');
  const search=page.locator('#at-wapt-package-list input[type=search]');
  await search.fill('exemple 2.1');assert.equal(await online.count(),1);
  await search.press('Enter');await search.fill('');
  assert.deepEqual(await selected('wapt'),[['exemple','2.1-1']]);
  assert.equal(await page.inputValue('#at-wapt-package'),'exemple');
  assert.equal(await page.inputValue('#at-wapt-version'),'2.1-1');
  assert.deepEqual(await count(),before);
  assert.equal(await filter('suivi'),'');
  await page.fill('#at-wapt-package','autre');
  assert.equal(await page.inputValue('#at-wapt-version'),'');
  await page.fill('#at-wapt-package','exemple');
  assert.equal(await page.inputValue('#at-wapt-version'),'2.1-1');
  await page.fill('#at-wapt-version','3.0-1');
  assert.deepEqual(await selected('wapt'),[]);
  assert.deepEqual(await count(),before);
  // Le dépôt renseigne la paire via les champs manuels sans lancer le suivi.
  await click('#native');await click('#depotRefresh');
  await page.locator('#Depot .dp-list > div').filter({hasText:'exemple'}).getByRole('button',{name:'Suivre cette version'}).click();
  assert(await page.isVisible('#at-suivi'));
  assert.deepEqual(await selected('wapt'),[['exemple','2.1-1']]);
  assert.equal(await page.inputValue('#at-wapt-package'),'exemple');
  assert.equal(await page.inputValue('#at-wapt-version'),'2.1-1');
  assert.equal(await page.evaluate(()=>directCalls.filter(c=>c.op==='package').length),0);
  await click('#at-wapt-review');
  await page.waitForFunction(()=>document.querySelector('#at-filter-at-suivi').value.endsWith('PC2136'));
  assert.match(await page.locator('#at-suivi').innerText(),/2 sur 2137 conformes · 2135 à vérifier/);
  assert.equal(await page.inputValue('#at-deploy-source'),'');
  for(const [label,result] of [['OK','PC0|PC5'],['Échecs','PC1'],['Indéterminé','PC3|PC4|PC6|PC7|PC8'],['Autre version','PC2'],['Conflits','PC4|PC8'],['Hors cible','EXTRA'],['Paquet non signalé',many.slice(9).join('|')]]){
   await choice('suivi',label);assert.equal(await filter('suivi'),result)
  }
  await page.fill('#at-deploy-expected','PC0|PC6|PC8|HORS-PARC');
  await click('#at-wapt-review');
  await page.waitForFunction(()=>document.querySelector('#at-filter-at-suivi').value.includes('HORS-PARC'));
  await choice('suivi','Absents du parc WAPT');assert.equal(await filter('suivi'),'HORS-PARC');
  assert.equal(await page.locator('#atelier img').count(),0);
  for(const width of [780,840,1140]){
   await page.setViewportSize({width,height:720});
   for(const name of ['suivi','export','listes','paquet','diagnostic']){
    await click('#at-'+name+'-tab');await overflow()
   }
  }
  await click('#at-suivi-tab');
  await page.evaluate(()=>{window.deferred=true});
  await click('#at-wapt-review');
  await page.evaluate(()=>{window.dispatchEvent(new Event('wxClear'));window.reply()});
  assert.equal(await filter('suivi'),'');
  assert.equal(await filter('export'),'');
  assert.equal(await page.inputValue('#at-wapt-package'),'');
  assert.equal(await page.inputValue('#at-list-a'),'');
  assert.equal(await online.count(),0);
  assert.equal(await local.count(),0);
  assert(await page.isHidden('#at-wapt-package-list'));
  assert(await page.isHidden('#at-local-package-list'));
  assert.equal(await page.inputValue('#at-wapt-version'),'');
  assert.equal(await page.locator('#atelier').evaluate(n=>n.textContent.includes('wapt.example.invalid')),false);
  assert.deepEqual(failures,[]);
  console.log('Atelier OK. Diagnostic, fichiers facultatifs, lecture WAPT simulée, rapprochement et transfert de 2 137 postes en une fois, sélection manuelle et listes intégrées, suivi, déconnexion et trois largeurs. Aucune requête réseau.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err.message.slice(0,320),err.stack.slice(-200));process.exitCode=1});
