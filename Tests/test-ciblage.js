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
 // Le nom DNS suffit à choisir la fiche à l’écran, pas à lire le serveur
 // lorsque l’UUID est absent ou partagé par deux fiches.
 hosts[2].uuid='';hosts[4].uuid=hosts[3].uuid;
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
   if(action==='Api'&&op==='hosts')return send({server,user:windowsUser,hosts});
   if(action==='Studio')return send({module:v.module,revision:v.revision,html:v.module==='Lieux'&&v.form.op==='editPlace'?
    '<div class="actions"><button data-op="applyPlaces">Confirmer</button><button data-op="cancelPlaces">Annuler</button></div>':
    v.module==='Pack'&&v.form.op==='preview'?'<button data-op="save" data-key="1">Créer le ZIP…</button><button data-op="open">Retour</button>':
    v.module==='Pack'?'<form><button data-op="preview">Préparer un ZIP avec fichiers séparés</button></form>':
    v.module==='Interventions'?'<form class="pe-batch-draft"><select name="source"><option value="selection">Sélection</option><option value="paste">Liste collée</option></select><textarea name="names"></textarea><select name="mode"><option>Compléter</option><option selected>Garder</option></select><button data-op="plan">Préparer</button></form>':
    '<form data-op="preview"><button data-op="editPlace">Prévisualiser</button></form>'});
   if(action==='Api'&&op==='inventory'){
    const h=hosts.find(x=>x.uuid===v.arg);
    if(!h||h.fqdn!==target){window.rejects.push({action,op,target,uuid:v.arg});return send({},false)}
    if(window.failRead){window.failRead=false;return send({error:'Aucun relevé disponible dans WAPT.'})}
    if(window.staleRead){window.staleRead=false;return send({uuid:hosts[0].uuid,text:'Synthèse étrangère',tree:{host_info:{serial_nr:'AUTRE-POSTE'}}})}
    return send({uuid:h.uuid,inventory:h.inventory,contact:h.contact,text:'Dernier relevé WAPT · '+h.uuid,
     tree:{host_info:{os_name:h.os,system_productname:'Portable de test',serial_nr:'DEMO-123',
      profiles_users:['DEMO\\Utilisateur'],local_administrators:['DEMO\\Support'],local_groups:{Utilisateurs:['DEMO\\Utilisateur']}},
      host_metrics:{physical_memory:17179869184}}})
   }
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
  await page.clock.install();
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
   await click(selector);await ready();
   const newCalls=await page.evaluate(n=>window.calls.slice(n),before);
   assert.equal(newCalls.length,1,'Une seule requête pour '+selector);
   assert.equal(newCalls[0].action,action);
   assert.equal(newCalls[0].target,name,'Mauvaise cible de '+action);
   for(const [key,value] of Object.entries(fields))assert.equal(newCalls[0][key],value,key+' de '+action)
  };
  const inventory=async (name,uuid)=>{
   const before=await page.evaluate(()=>window.calls.length);
   await go('Inventaire');
   await page.waitForFunction(n=>window.calls.length>n,before);await ready();
   const sent=await page.evaluate(n=>window.calls.slice(n).map(({action,op,arg,target})=>[action,op,arg,target]),before);
   assert.deepEqual(sent,[['Api','inventory',uuid,name]],'La lecture automatique utilise uniquement le relevé WAPT du poste sélectionné');
   assert.equal(await page.textContent('#inventory'),'Dernier relevé WAPT · '+uuid);
   assert(await page.isVisible('#inventoryWapt'));
   assert(await page.isHidden('#accessLogin'),'La consultation ne demande pas de profil Windows distant');
   await dispatch('#inventoryWapt','Api',name,{op:'inventory',arg:uuid});
   assert.equal(await page.textContent('#inventory'),'Dernier relevé WAPT · '+uuid)
  };
  const withoutTarget=async()=>{
   const before=await page.evaluate(()=>window.calls.length);
   await go('Inventaire');await ready();
   assert(await page.isVisible('#inventoryWapt'));
   assert(await page.isDisabled('#inventoryWapt'));
   assert(await page.isVisible('#ivNotice'));
   assert((await page.textContent('#ivNotice')).trim(),'Un message doit expliquer pourquoi le relevé ne peut pas être consulté');
   assert.equal(await page.evaluate(()=>window.calls.length),before,'Aucune consultation en l’absence de cible unique');
   assert.doesNotMatch(await page.textContent('#inventory'),/UUID-/);
   await go('Postes')
  };
  await page.goto(url);
  assert.equal(await page.locator('[data-job=Inventaire]').count(),0,'Aucune entrée WMI en direct sur la page Inventaire');
  await page.waitForFunction(()=>window.calls.some(v=>v.op==='probe'));await ready();
  await click('#apiOpen');await click('#apiSubmit');await ready();
  assert.equal(await page.getAttribute('#machineCount','data-count'),String(count));
  assert.equal(await page.getAttribute('#machineTable','aria-rowcount'),String(count+1),'Tout le parc dans un défilement continu');
  await target('',0);await withoutTarget();
  await page.fill('#machineQuery','p990001zz80801');
  assert.equal(await page.getAttribute('#machineCount','data-count'),'2');
  await check(local);await target(local,1);
  await click('#machineWindows');
  assert.equal((await page.inputValue('#fleetInput')).toLowerCase(),local);
  await go('Postes');await target(local,1);
  // L’actualisation automatique attend la fin du travail en cours, puis reprend.
  const reads=()=>page.evaluate(()=>window.calls.filter(v=>v.action==='Api'&&v.op==='hosts').length);
  const wait=async()=>{const before=await reads();await page.clock.fastForward(5*60000+500);await ready();return await reads()-before};
  await go('Parc');await page.selectOption('#autoRefresh','5');await go('Postes');
  assert.equal(await wait(),0);await target(local,1);
  assert.match(await page.textContent('#status'),/reportée\. Des postes sont cochés/);
  await check(local,false);
  await goToPage(page,'Interventions');await page.locator('#Interventions textarea').waitFor();
  await page.fill('#Interventions textarea','PC-001\nPC-002');
  assert.equal(await wait(),0);
  assert.equal(await page.inputValue('#Interventions textarea'),'PC-001\nPC-002');
  assert.match(await page.textContent('#status'),/reportée\. Une saisie n’est pas envoyée/);
  // La liste collée ne désigne aucune fiche du relevé. Une lecture faite depuis une autre page la garde.
  await go('Postes');assert.equal(await wait(),1,'Lecture depuis une autre page');
  await goToPage(page,'Interventions');await page.locator('#Interventions textarea').waitFor();
  assert.equal(await page.inputValue('#Interventions textarea'),'PC-001\nPC-002','Liste collée perdue');
  await page.fill('#Interventions textarea','');await page.selectOption('#Interventions [name=source]','selection');
  await page.selectOption('#Interventions [name=mode]','Compléter');assert.equal(await wait(),0,'Choix perdu');
  await page.selectOption('#Interventions [name=mode]','Garder');
  assert.equal(await wait(),1,'Lecture automatique au repos');
  // Un aperçu à confirmer n’a aucun champ modifié. Quitter la vue l’abandonne et rend la main.
  await goToPage(page,'Lieux');await page.locator('#Lieux [data-op=editPlace]').click();
  await page.locator('#Lieux [data-op=applyPlaces]').waitFor();
  assert.equal(await wait(),0,'Aperçu effacé');assert(await page.isVisible('#Lieux [data-op=applyPlaces]'));
  assert.match(await page.textContent('#status'),/reportée\. Un aperçu attend votre décision/);
  await go('Parc');assert.equal(await wait(),1,'Vue quittée');
  // L’archive de configuration se valide sans bouton d’abandon. Elle attend aussi une décision.
  await goToPage(page,'Pack');await page.locator('#Pack [data-op=preview]').click();
  await page.locator('#Pack [data-op=save]').waitFor();
  assert.equal(await wait(),0,'Aperçu de l’archive effacé');assert(await page.isVisible('#Pack [data-op=save]'));
  await page.locator('#Pack [data-op=open]').click();await page.locator('#Pack [data-op=preview]').waitFor();
  assert.equal(await wait(),1,'Lecture automatique après Retour');
  await go('Parc');await page.selectOption('#autoRefresh','0');await go('Postes');
  await check(local);await target(local,1);
  await inventory(local,'UUID-0');
  if(process.env.WX_SCREENS)await page.screenshot({path:path.join(process.env.WX_SCREENS,'Inventaire.png')});
  await go('Cache');await dispatch('[data-job=Cache]','Cache',local);
  assert.equal(await page.textContent('#cachePath'),'C:\\WXDEMOAPP\\wapt\\private\\cache');
  assert.match(await page.textContent('#cacheFiles'),/exemple\.wapt/);
  if(process.env.WX_SCREENS)await page.screenshot({path:path.join(process.env.WX_SCREENS,'Cache.png')});
  await dispatch('[data-job=OpenCache]','OpenCache',local);
  await go('Service');await dispatch('[data-job=Service]','Service',local);
  assert.equal(await page.textContent('#serviceState'),'Running');
  assert.equal(await page.textContent('#serviceMode'),'Auto');
  assert(await page.isDisabled('[data-job=StartService]'));
  assert(await page.isDisabled('[data-job=RestartService]'));
  assert(await page.isDisabled('#restart'));
  assert.equal(await page.textContent('#sharePath'),'C:\\');
  await go('Journaux');await dispatch('#readLogs','Journaux',local,{wxq:false});
  assert.match(await page.textContent('#logsFiles'),/waptservice\.log/);
  await click('#logsWxq');await dispatch('#readLogs','Journaux',local,{wxq:true});
  assert.equal(await page.textContent('#logsPath'),'C:\\WXQ\\WXLOGS');
  await dispatch('#openLogs','OpenLogs',local,{wxq:true});
  await go('Partage');await dispatch('[data-job=Share]','Share',local);
  await go('Postes');await check(remote);await target('',2);
  await withoutTarget();
  assert.doesNotMatch(await page.textContent('#inventory'),/UUID-0/);
  assert.equal(await page.textContent('#cachePath'),'');
  assert.equal(await page.textContent('#logsPath'),'');
  await check(local,false);await target(remote,1);
  assert(await page.isEnabled('[data-job=StartService]'));
  assert(await page.isEnabled('#restart'));
  assert.equal(await page.textContent('#sharePath'),'\\\\'+remote+'\\c$');
  await inventory(remote,'UUID-1');
  // La machine distante est hors ligne. Une erreur de lecture WAPT ne doit
  // déclencher ni accès WMI ni demande d’identifiants administrateur.
  await page.evaluate(()=>{window.failRead=true});
  await dispatch('#inventoryWapt','Api',remote,{op:'inventory',arg:'UUID-1'});
  assert.equal(await page.locator('dialog[open]').count(),0);
  assert.match(await page.textContent('#ivNotice'),/Aucun relevé disponible.*Le relevé précédent reste affiché/);
  // Une lecture ratée laisse à l’écran le relevé déjà lu pour ce même poste.
  assert(await page.isVisible('#ivPanel'));
  assert.equal(await page.textContent('#inventory'),'Dernier relevé WAPT · UUID-1');
  // Une réponse pour un autre UUID ne doit jamais remplacer le relevé attendu.
  await page.evaluate(()=>{window.staleRead=true});
  await dispatch('#inventoryWapt','Api',remote,{op:'inventory',arg:'UUID-1'});
  assert.match(await page.textContent('#ivNotice'),/identifiant|UUID/i);
  assert.doesNotMatch(await page.textContent('#Inventaire'),/AUTRE-POSTE|Synthèse étrangère/);
  assert(await page.isDisabled('#copyInventory'));
  await dispatch('#inventoryWapt','Api',remote,{op:'inventory',arg:'UUID-1'});
  assert.equal(await page.textContent('#inventory'),'Dernier relevé WAPT · UUID-1');
  await go('Cache');await dispatch('[data-job=Cache]','Cache',remote);
  assert.equal(await page.textContent('#cachePath'),'\\\\'+remote+'\\c$\\WXDEMOAPP\\wapt\\private\\cache');
  await go('Postes');await check(remote,false);await target('',0);
  await check(local);await page.fill('#machineQuery',remote);await target('',0);
  assert(await page.isVisible('#machineReveal'));
  await click('#machineReveal');await target(local,1);
  await click('#machineAll');await target('',count);
  await click('#machineClear');await target('',0);
  for(const name of ['pc-test-0002','pc-test-0003']){
   const dns=name+'.wxdemo.local';
   await page.fill('#machineQuery',name);await check(dns);await target(dns,1);
   await withoutTarget();await check(dns,false);await target('',0)
  }
  assert.deepEqual(await page.evaluate(()=>window.calls.filter(v=>['Inventaire','System','Diagnostic'].includes(v.action))),[],
   'Ces parcours de consultation doivent passer par WAPT uniquement');
  assert.deepEqual(await page.evaluate(()=>window.rejects),[]);
  assert.deepEqual(faults,[]);
  console.log('Ciblage · 2 843 postes · sélection locale et distante, inventaire WAPT automatique et relecture par UUID sans WMI direct, y compris hors ligne, cache, service, journaux WXQ, ouverture simulée, sélection multiple et effacement OK.');
 } finally {await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
