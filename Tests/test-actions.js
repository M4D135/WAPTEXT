'use strict';
// WebView simulée. La sélection est pilotée par de vrais clics sur les cases.
// Les requêtes réseau et les actions hors scénario font échouer le test.
const goToPage=require('./navigation');
const assert=require('node:assert/strict');
const path=require('node:path');
const fs=require('node:fs');
const {chromium}=require('playwright');

function load(){
 const packed=path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html');
 if(!process.env.WX_DEV&&fs.existsSync(packed))return fs.readFileSync(packed,'utf8');
 const src=path.resolve(__dirname,'../../v333'),project=fs.existsSync(src)?src:path.resolve(__dirname,'../Rust');
 const read=file=>fs.readFileSync(path.join(project,'interface',file),'utf8');
 // En mode développement, reproduire l’ordre exact des modules de l’assembleur Rust.
 const assembler=fs.readFileSync(path.join(project,'src/bin/assembler.rs'),'utf8');
 const list=assembler.match(/const MODULES:[^=]+=\s*&\[([\s\S]*?)\];/);
 assert(list,'Manifeste des modules de la WebView');
 const modules=Array.from(list[1].matchAll(/"([a-z0-9_-]+)"/g),m=>m[1]);
 assert(modules.includes('source')&&modules.includes('postes'));
 return read('index.html').replace('</body>',()=>'<script>'+modules.map(m=>read(m+'.js')).join('\n')+'</script></body>');
}

function bridge({local,remote,count}){
 const server='https://wapt.exemple.invalid',windowsUser='technicien-test';
 const hosts=Array.from({length:count},(_,i)=>{
  const fqdn=i===0?local:i===1?remote:'pc-test-'+String(i).padStart(4,'0')+'.wxdemo.local';
  return {name:fqdn.split('.')[0].toUpperCase(),fqdn,uuid:'UUID-'+i,
          status:'OK',site:'ZZ',os:'Windows 11',version:'2.6.1',reachable:i!==1,
          ip:'192.0.2.'+(1+i%250),contact:'2026-10-12T10:11:12',inventory:'2026-10-11T08:42:00'};
 });
 const listeners=[];
 window.calls=[];window.rejects=[];
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')listeners.push(fn)},
  postMessage(v){
   const {action,op,target}=v;
   window.calls.push(structuredClone(v));
   const send=(data,ok=true)=>setTimeout(()=>listeners.forEach(f=>f({data:{action,data,ok,error:ok?'':'Commande imprévue.'}})),10);
   if(action==='Init')return send({api:true,page:'Postes',engine:'Rust test',accounts:[],active:'',local:hosts[0].name,target:'',ip:'',connection:{server,windowsUser,source:'Console WAPT'}});
   if(action==='Api'&&op==='probe')return send({server,windowsUser});
   if(action==='Api'&&op==='connect'&&v.sso===true)return send({server,user:windowsUser,hosts});
   if(action==='Api'&&op==='inventory'){
    const h=hosts.find(x=>x.uuid===v.arg);
    if(!h||h.fqdn!==target){window.rejects.push({action,op,target,uuid:v.arg});return send({},false)}
    if(window.failRead){window.failRead=false;return send({error:'Aucun relevé disponible dans WAPT.'})}
    return send({uuid:h.uuid,inventory:h.inventory,contact:h.contact,text:'Dernier relevé WAPT · '+h.uuid,
     tree:{host_info:{os_name:h.os,system_productname:'Portable de test',serial_nr:'DEMO-123',
      profiles_users:['DEMO\\Utilisateur'],local_administrators:['DEMO\\Support'],local_groups:{Utilisateurs:['DEMO\\Utilisateur']}},
      host_metrics:{physical_memory:17179869184}}})
   }
   if(action==='SaveStyle')return send({style:v.style});
   if(action==='Api'&&op==='equipment')return send({groups:[
    {section:'WMI',title:'Processeur · Win32_Processor',date:'28/12/2026',rows:[{label:'Modèle',value:'Processeur de test'},{label:'Cœurs',value:'8'}]},
    {section:'WMI',title:'Barrette mémoire · Win32_PhysicalMemory',date:'28/12/2026',rows:[{label:'Capacité',value:'16 Gio'},{label:'Emplacement',value:'DIMM 1'}]},
    {section:'DMI',title:'Carte mère',date:'28/12/2026',rows:[{label:'Produit',value:'Référence de test'},{label:'Version',value:'2.0'}]},
    {section:'WMI',title:'Lecteur logique · Win32_LogicalDisk',date:'28/12/2026',rows:[{label:'Lecteur',value:'C:'},{label:'Espace libre',value:'154 Gio'}]}
   ]});
   if(action==='Api'&&op==='software'&&window.badApps)return send({packages:Array.from({length:180},()=>({name:'',version:'',status:''}))});
   if(action==='Api'&&op==='software')return send({packages:[
    {name:'Zephyr',version:'4.0',status:'Exemple',date:'2026-10-12'},
    {name:'Atelier',version:'3.2',status:'Éditeur',package:'exemple-paquet',date:'2026-11-12'}
   ]});
   if(target===local||target===remote){
    const base=target===local?'C:':'\\\\'+target+'\\c$';
    const dir=action==='Cache'?'\\WXDEMOAPP\\wapt\\private\\cache':v.wxq?'\\WXQ\\WXLOGS':'\\WXDEMOAPP\\wapt\\log';
    if(action==='Service')return send({state:'Running',mode:'Auto',path:'C:\\WXDEMOAPP\\wapt\\waptservice.exe'});
    if(action==='Cache'||action==='Journaux')return send({path:base+dir,rows:[{name:action==='Cache'?'exemple.wapt':v.wxq?'rapport.log':'waptservice.log',size:2048,at:Date.now()-60000}],count:1,bytes:2048,oldest:Date.now()-60000,unread:0});
    if(['OpenCache','OpenLogs','Share'].includes(action))return send({message:'Ouverture simulée.'});
   }
   window.rejects.push({action,op,target});return send({},false)
  }
 };
}
(async()=>{
 const options={local:'p990001zz808010.wxdemo.local',remote:'p990001zz808011.wxdemo.local',count:2843};
 const {local,remote,count}=options;
 const html=load();
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try {
  const page=await browser.newPage({viewport:{width:1366,height:850},locale:'fr-FR'});
  const faults=[];
  page.on('pageerror',err=>faults.push(err.message));
  page.setDefaultTimeout(5000);
  await page.addInitScript(bridge,options);
  const url='https://waptext.invalid/index.html';
  await page.route('**/*',r=>{
   if(r.request().url()===url)return r.fulfill({contentType:'text/html; charset=utf-8',body:html});
   faults.push('Requête imprévue '+r.request().url());return r.abort()
  });
  const click=selector=>page.locator(selector).first().click();
  const go=async key=>{
   await goToPage(page,key);
   assert(await page.isVisible('#'+key),'Section attendue '+key)
  };
  const ready=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  const check=async (fqdn,checked=true)=>{
   const field=page.locator('#machineTable tbody input[aria-label="Sélectionner '+fqdn.split('.')[0].toUpperCase()+'"]');
   await field.setChecked(checked);
   assert.equal(await field.isChecked(),checked)
  };
  const target=async (expected,selected)=>{
   assert.equal(await page.inputValue('#target'),expected,'Cible dans le bandeau');
   assert.equal(await page.evaluate(()=>wxSource.isLocal()),expected===local);
   assert.equal(await page.evaluate(()=>wxAdmin.targets().length),selected,'Sélection transmise');
   if(selected===1)assert.equal(await page.evaluate(()=>wxAdmin.targets()[0].fqdn),expected);
   if(expected===local)assert.match(await page.textContent('#targetInfo'),/ce poste|local/i);
   if(!expected)for(const button of ['[data-job=Cache]','[data-job=Service]','#readLogs'])
    assert(await page.isDisabled(button),'Aucune action unitaire sans cible '+button)
  };
  const dispatch=async(selector,action,name,fields={})=>{
   const before=await page.evaluate(()=>window.calls.length);
   await click(selector);
   await page.waitForFunction(n=>window.calls.length>n,before);await ready();
   const newCalls=await page.evaluate(n=>window.calls.slice(n),before);
   assert.equal(newCalls.length,1,'Une seule requête pour '+selector);
   assert.equal(newCalls[0].action,action);
   assert.equal(newCalls[0].target,name,'Mauvaise cible de '+action);
   for(const [key,value] of Object.entries(fields))assert.equal(newCalls[0][key],value,key+' de '+action)
  };
  await page.goto(url);
  assert.equal(await page.locator('[data-job=Inventaire]').count(),0,'Aucune entrée WMI en direct sur la page Inventaire');
  await page.waitForFunction(()=>window.calls.some(v=>v.op==='probe'));await ready();
  // Le premier rendu peut être lent sur un runner Windows à froid. Attendre
  // le dialogue puis le jeu complet, sans rejouer le clic de connexion.
  const startup={timeout:30000};
  await page.locator('#apiOpen').click(startup);
  await page.locator('#apiDialog').waitFor({state:'visible',...startup});
  await page.locator('#apiSubmit').click(startup);
  await page.waitForFunction(n=>!wxBusy()&&document.getElementById('machineCount').dataset.count===String(n),count,startup);
  assert.equal(await page.evaluate(()=>window.calls.filter(v=>v.op==='connect').length),1);
  assert.equal(await page.getAttribute('#machineCount','data-count'),String(count));
  assert.equal(await page.getAttribute('#machineTable','aria-rowcount'),String(count+1),'Tout le parc dans un défilement continu');
  await target('',0);
  await page.fill('#machineQuery','p990001zz80801');
  await check(local);await target(local,1);
  const remoteRow=page.locator('#machineTable tr.cx-host').filter({hasText:remote.split('.')[0].toUpperCase()}).first();
  const cmd=name=>'#wxMenu [data-command='+name+']';
  const shot=async n=>{if(process.env.WX_SCREENS)await page.screenshot({path:path.join(process.env.WX_SCREENS,n+'.png')})};
  await remoteRow.click({button:'right'});
  assert(await page.isVisible('#wxMenu'));
  assert.equal(await page.locator('#wxMenu .cx-head').evaluate(n=>n.firstChild.textContent),remote);
  assert(await page.isHidden(cmd('fleet')));
  await target(local,1);await shot('Menu');
  await page.keyboard.press('Escape');assert(await page.isHidden('#wxMenu'));
  // Le clic droit vise le poste hors ligne, même si la case cochée est locale.
  await remoteRow.click({button:'right'});
  await dispatch(cmd('inventory'),'Api',remote,{op:'inventory',arg:'UUID-1'});
  assert(await page.isVisible('#Inventaire'));assert(await page.isVisible('#inventoryWapt'));
  assert.equal(await page.textContent('#inventory'),'Dernier relevé WAPT · UUID-1');
  assert.match(await page.textContent('#hostFacts'),/Hors ligne/);
  assert.equal(await page.inputValue('#target'),remote);
  assert.deepEqual(await page.evaluate(()=>wxAdmin.targets().map(h=>h.uuid)),['UUID-0']);
  await go('Postes');
  await remoteRow.focus();await page.keyboard.press('Shift+F10');await page.keyboard.press('End');
  assert(await page.evaluate(()=>document.activeElement===[...document.querySelectorAll('#wxMenu button:enabled')].at(-1)),'Fin va au dernier geste');
  await dispatch(cmd('equipment'),'Api',remote,{op:'equipment',arg:'UUID-1'});
  assert.equal(await page.inputValue('#target'),remote);
  assert(await page.isVisible('#eqResults'));assert.equal(await page.locator('.eq-item').count(),4);
  assert.equal(await page.locator('#eqResults img').count(),0);
  await shot('Materiel');await page.fill('.eq-controls input','memoire');
  assert.equal(await page.locator('.eq-item').count(),1);
  await page.fill('.eq-controls input','');await page.selectOption('.eq-controls select','DMI');
  assert.equal(await page.locator('.eq-item').count(),1);
  await go('Postes');await check(remote);await target('',2);
  assert(await page.isHidden('#eqResults'));
  await remoteRow.click({button:'right'});assert(await page.isVisible(cmd('fleet')));
  await dispatch(cmd('software'),'Api',remote,{op:'software',arg:'UUID-1'});
  assert(await page.isVisible('#hostApps'));assert.match(await page.textContent('#pkgRows'),/exemple-paquet/);
  await click('#fc-softwareTable [data-column=name] .tw-sort');assert.equal(await page.locator('#pkgRows strong').first().innerText(),'Zephyr');
  await page.fill('#hostSearch','atelier 3.2');assert.equal(await page.locator('#pkgRows strong').count(),1);
  await page.fill('#hostSearch','absent-du-relevé');assert.match(await page.textContent('#pkgRows'),/Aucun résultat/);
  await page.fill('#hostSearch','editeur');assert.equal(await page.locator('#pkgRows strong').count(),1,'Recherche de logiciel sans accent');
  await page.evaluate(()=>window.badApps=true);
  await click('#fcListRead');await ready();
  assert(await page.isHidden('#hostApps'));assert.equal(await page.locator('#pkgRows strong').count(),0);
  assert.match(await page.textContent('#status'),/Inventaire logiciel illisible/);
  await page.evaluate(()=>window.badApps=false);
  await click('#fcListRead');await ready();
  assert.equal(await page.locator('#pkgRows strong').count(),2);
  await go('Parc');await click('#wxTheme');await click('[data-theme-choice=dark]');
  await page.waitForFunction(()=>document.documentElement.dataset.theme==='dark');await shot('Sombre');
  await click('[data-scope=all]');await page.locator('#machines .cx-host').first().click({button:'right'});await click(cmd('Cache'));
  assert(await page.isVisible('#Cache'));
  await page.setViewportSize({width:800,height:530});
  await go('Postes');await remoteRow.click({button:'right'});const box=await page.locator('#wxMenu').boundingBox();
  assert(box.x>=0&&box.y>=0&&box.x+box.width<=800&&box.y+box.height<=530);
  await page.keyboard.press('Escape');
  assert.deepEqual(await page.evaluate(()=>window.calls.filter(v=>['Inventaire','System','Diagnostic'].includes(v.action))),[],
   'Ces parcours de consultation doivent passer par WAPT uniquement');
  assert.deepEqual(await page.evaluate(()=>window.rejects),[]);
  assert.deepEqual(faults,[]);
  console.log('Inventaire WAPT par clic droit hors ligne, menus contextuels, clavier, sélection, matériel WMI et DMI, filtre et logiciels, thème sombre, fenêtre étroite OK.');
 } finally {await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
