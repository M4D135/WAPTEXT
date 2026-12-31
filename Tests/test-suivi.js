'use strict';
// WebView assemblée. Le pont local ne fait que relayer des projections synthétiques.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium}=require('playwright');
const goToPage=require('./navigation');
function pageSource(){
 const packed=path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html');
 if(!process.env.WX_DEV&&!process.env.WX_DEV_ROOT&&fs.existsSync(packed))return fs.readFileSync(packed,'utf8');
 const root=process.env.WX_DEV_ROOT||path.resolve(__dirname,'../Rust');
 const file=p=>fs.readFileSync(path.join(root,p),'utf8');
 const manifest=file('src/bin/assembler.rs').match(/const MODULES:[^=]+=\s*&\[([\s\S]*?)\];/)[1];
 const scripts=[...manifest.matchAll(/"([a-z0-9_-]+)"/g)].map(m=>file('interface/'+m[1]+'.js')).join('\n');
 return file('interface/index.html').replace('/* NAVIGATION */',()=>file('interface/nav.css')).replace('</body>',()=>'<script>'+scripts+'</script></body>');
}
function simulate(){
 const hosts=['pc-local','pc-atelier','pc-labo'].map((name,i)=>({name,fqdn:name+'.example.invalid',uuid:'UUID-'+i,reachable:true,status:'OK',contact:'2026-10-12T10:11:12'}));
 const channels=[],server='https://wapt.example.invalid',windowsUser='test';
 const fixture=window.fixture={calls:[],queries:[],finished:false,refuse:false,hold:'',private:'NE-PAS-AFFICHER'};
 window.addEventListener('wxQuery',e=>fixture.queries.push(e.detail));
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(name,fn){if(name==='message')channels.push(fn)},
  postMessage(req){
   fixture.calls.push(structuredClone(req));
   const {action,op,arg:uuid}=req;
   function emit(data){
    const send=()=>setTimeout(()=>channels.forEach(f=>f({data:{action,data,ok:true}})),4);
    if(fixture.hold===op){fixture.hold='';fixture.release=send;return}
    send()
   }
   if(action==='Init')return emit({api:true,page:'Postes',accounts:[],active:'',target:'',local:hosts[0].name,connection:{server,windowsUser}});
   if(action==='SaveStyle')return emit({style:req.style});
   if(action!=='Api')throw new Error('Action imprévue '+action);
   if(op==='probe')return emit({server,windowsUser});
   if(op==='connect')return emit({server,user:windowsUser,hosts,revision:7});
   const name=uuid==='UUID-2'?'demo-calcul':'demo-archive',finished=fixture.finished;
   const packet={name,version:'4.2-1',status:finished?'OK':'RUNNING',date:'2026-10-12T10:11:10'};
   const other={name:'demo-lecteur',version:'2.0-3',status:'PENDING'};
   if(op==='host')return emit({uuid,packages:[packet,other]});
   if(op==='tasks'){
    if(fixture.refuse&&!req.signed)return emit({error:'Lecture refusée.',closed:false});
    const task={id:81,kind:'Installation',package:name,progress:finished?100:64,created:'2026-10-12T10:10:50',
     started:packet.date,finished:finished?'2026-10-12T10:11:48':null,created_by:fixture.private,
     journal:{lines:['Installation de '+name],omitted:1,truncated:false}};
    const pending={id:82,kind:'Installation',package:other.name,created:'2026-10-12T10:10:52'};
    return emit({uuid,running:finished?null:task,pending:[pending],errors:[],cancelled:[],done:finished?[task]:[],
     counts:{pending:1,errors:0,done:finished?1:0,cancelled:0},truncated:false})
   }
   if(op==='inventory')return emit({uuid,tree:{wapt:{status_updated_on:'2026-10-12T10:10:33',running_tasks_count:1,errors_count:0,
    pending_install_count:1,pending_install_complete:true,pending_upgrade_count:0,pending_remove_count:0}},
    queue:{state:'busy',message:'Tâche active au dernier relevé.',ageSeconds:Math.floor((Date.now()-Date.parse('2026-10-12T10:10:33'))/1000),
     packages:{running:[name],install:[other.name]}}});
   if(op==='tracking'){
    if(fixture.noLogs)return emit({error:'Journaux indisponibles.',closed:false});
    const lines=['Installing '+name+' 4.2-1'];
    if(finished)lines.push('Exit code: 0','Installation réussie');
    if(fixture.html)lines.push('<img src=x onerror=alert(1)>');
    return emit({uuid:fixture.wrong?'UUID-99':uuid,packages:[
     {...packet,installOutput:{lines,omitted:2,truncated:true},install_params:fixture.private,last_audit_output:fixture.private,
      audit:'WARNING',auditDate:'2026-10-11T08:02:30',auditOutput:{lines:['Audit: WARNING'],omitted:1,truncated:false}},
     {...other,install_output:fixture.private,audit:'OK',last_audit_output:fixture.private}
    ]})
   }
   throw new Error('Requête imprévue '+op)
  }
 }
}
(async()=>{
 const html=pageSource(),browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try {
  const page=await browser.newPage({viewport:{width:1366,height:980},timezoneId:'Europe/Paris'}),failures=[];
  page.setDefaultTimeout(5000);
  page.on('pageerror',err=>{failures.push(err.message);console.error(err.message)});
  await page.clock.install({time:new Date('2026-10-12T08:11:20Z')});
  await page.addInitScript(simulate);
  const url='https://waptext.invalid/index.html';
  await page.route('**/*',r=>r.request().url()===url?r.fulfill({contentType:'text/html; charset=utf-8',body:html}):r.abort());
  await page.goto(url);
  const ready=()=>page.waitForFunction(()=>{const b=document.querySelector('#trackRefresh');return window.wxBusy&&!window.wxBusy()&&(!b?.offsetParent||!b.disabled)});
  const shot=async label=>{if(process.env.WX_SCREENS)await page.screenshot({path:path.join(process.env.WX_SCREENS,'Suivi-'+label+'.png')})};
  const click=async selector=>{await page.locator(selector).first().click();await ready()};
  const advance=async ms=>{await page.clock.fastForward(ms);await ready()};
  const calls=()=>page.evaluate(()=>fixture.calls.filter(q=>q.action==='Api'));
  const check=async expected=>assert.deepEqual((await calls()).slice(-expected.length).map(q=>q.op),expected);
  const count=async()=> (await calls()).length;
  const set=data=>page.evaluate(data=>{Object.assign(fixture,data)},data);
  const content=id=>page.textContent('#track'+id);
  const open=ids=>page.evaluate(ids=>wxTracking.open(ids.map(i=>({...wxSource.current().hosts[i],package:i===1?'demo-archive':'demo-calcul'}))),ids);
  // Une tâche en cours est encore suivie : la quitter demande un accord. Annuler garde le suivi.
  const quit=async leave=>{
   await leave();await page.locator('#confirmDialog[open]').waitFor();assert.match(await page.innerText('#confirmText'),/continue sur le poste/);
   await page.click('#cancelConfirm');await page.locator('#confirmDialog').waitFor({state:'hidden'});assert(await content('Identity'));
   await leave();await page.click('#approve')
  };
  async function cleared(){
   assert(await page.isHidden('#trackDialog'));
   assert.equal(await page.inputValue('#trackSearch'),'');
   assert.equal(await page.inputValue('#trackAudit'),'');
   assert.equal(await page.locator('#trackTarget option').count(),0);
   assert.equal(await page.isChecked('#trackSigned'),false);
   for(const id of ['Identity','Logs','Timeline','Tasks','Stamp','Message','Summary'])assert.equal(await content(id),'')
  }
  await page.waitForFunction(()=>fixture.calls.some(q=>q.op==='probe'));await ready();
  await click('#apiOpen');await click('#apiSubmit');
  const row=page.locator('#machineTable tr.cx-host').filter({hasText:'pc-atelier'}).first();
  await row.click({button:'right'});await click('#wxMenu [data-command=tracking]');
  // Depuis un poste, le suivi remplit l’onglet de sa fiche. Quitter l’onglet arrête l’interrogation.
  assert(await page.isHidden('#trackDialog'));assert(await page.isVisible('#fcFile .tr-body'));
  assert.equal(await page.getAttribute('#trackFromHost','aria-selected'),'true');
  assert(await page.isHidden('#trackTarget'));assert(await page.isHidden('#trackClose'));
  await check(['connect','tasks','tracking']);assert.match(await content('Identity'),/UUID-1/);
  await shot('onglet');
  let kept=await count();await advance(10500);assert.equal(await count(),kept+2);
  await click('#fcTabResume');await cleared();kept=await count();await advance(65000);assert.equal(await count(),kept);
  // La fenêtre emprunte la vue de l’onglet et la rend en se fermant.
  await click('#trackFromHost');await check(['tasks','tracking']);
  assert(await page.evaluate(()=>wxTracking.open([wxSource.current().hosts[2]])));await ready();
  assert(await page.isVisible('#trackDialog #trackIdentity'));assert(await page.isVisible('#trackTarget'));assert.match(await content('Identity'),/UUID-2/);
  // L’événement « close » part après la touche : attendre la vue rendue à l’onglet, puis sa lecture.
  await quit(()=>page.keyboard.press('Escape'));await page.locator('#fcFile #trackIdentity').waitFor();await ready();
  assert(await page.isHidden('#trackDialog'));assert.match(await content('Identity'),/UUID-1/);
  await click('#fcTabResume');await cleared();
  assert(await page.evaluate(()=>wxTracking.open([wxSource.current().hosts[1]])));await ready();
  assert(await page.isVisible('#trackDialog'));
  await check(['tasks','tracking']);
  const first=(await calls()).at(-2);
  assert.deepEqual([first.arg,first.revision,first.signed],['UUID-1',7,false]);
  assert.match(await content('Identity'),/pc-atelier.example.invalid · UUID UUID-1/);
  assert.match(await content('Stamp'),/En cours · 1.*En attente · 1/);
  assert.match(await content('Tasks'),/#81.*demo-archive.*64 %.*#82.*demo-lecteur/);
  assert.equal(await page.locator('#trackTasks progress').first().getAttribute('value'),'64');
  await click('#trackLogs summary');
  assert.match(await content('Logs'),/Installing demo-archive 4.2-1.*2 ligne.*masquée.*Extrait limité/);
  assert.match(await page.textContent('#trackLogs details[open] .tr-audit'),/Dernier audit · ! Avertissement · 11\/10\/2026 08:02 · [^·]*Audit: WARNING.*1 ligne/);
  assert.doesNotMatch(await content('Dialog'),/NE-PAS-AFFICHER/);
  await shot('direct');

  // Nouvelle réponse automatique, sans perdre les lignes ouvertes ni le contexte du paquet.
  let n=await count();await set({finished:true});await advance(10500);
  assert.equal(await count(),n+2);await check(['tasks','tracking']);
  assert.match(await content('Stamp'),/En cours · 0.*Terminées · 1/);
  assert.match(await content('Timeline'),/Terminées · #81/);
  assert.match(await content('Timeline'),/En cours · #81/);
  assert.match(await page.innerText('#trackLogs details[open] .tr-install pre'),/Exit code: 0\nInstallation réussie/);
  assert.equal(await page.innerText('#trackLogs details[open] .tr-audit pre'),'Audit: WARNING');
  n=await count();
  await page.selectOption('#trackAudit','OK');
  assert.match(await content('Logs'),/demo-lecteur/);
  assert.doesNotMatch(await content('Logs'),/demo-archive|NE-PAS-AFFICHER/);
  await page.selectOption('#trackAudit','output');
  assert.match(await content('Logs'),/demo-archive/);
  assert.doesNotMatch(await content('Logs'),/demo-lecteur/);
  await page.selectOption('#trackAudit','');
  assert.equal(await count(),n);
  await click('#trackPause');assert.equal(await page.getAttribute('#trackPause','aria-pressed'),'true');
  n=await count();await advance(65000);assert.equal(await count(),n);
  await set({noLogs:true});await click('#trackRefresh');
  assert.match(await content('Message'),/Dernier relevé conservé/);assert.match(await content('Logs'),/Installation réussie/);
  await set({noLogs:false});await click('#trackPause');assert.equal(await page.getAttribute('#trackPause','aria-pressed'),'false');
  await check(['tasks','tracking']);assert.equal(await content('Message'),'');
  await page.selectOption('#trackInterval','30');
  n=await count();await advance(15000);assert.equal(await count(),n);
  await advance(16000);assert.equal(await count(),n+2);
  await page.selectOption('#trackInterval','10');
  await click('#trackClose');await cleared();
  n=await count();await advance(65000);assert.equal(await count(),n);

  // Repli sans signature et sans boucle de tentatives. Une signature demande une action explicite.
  await set({refuse:true,finished:false});
  assert(await open([1,2]));await ready();await check(['tasks','inventory','tracking']);
  assert.match(await content('Stamp'),/File en direct inaccessible.*signature.*12\/10\/2026 10:10 · il y a \d min/);
  assert.match(await content('Tasks'),/En cours · demo-archive.*À installer · demo-lecteur/);
  assert.equal(await page.inputValue('#trackSearch'),'demo-archive');
  await shot('repli');
  n=await count();await advance(10500);assert.equal(await count(),n+2);await check(['inventory','tracking']);
  await click('#trackSigned');await check(['tasks','tracking']);
  assert.equal((await calls()).at(-2).signed,true);assert.match(await content('Stamp'),/Agent interrogé/);
  await quit(()=>page.selectOption('#trackTarget','1'));await ready();
  assert.match(await content('Identity'),/UUID-2/);
  assert.match(await content('Logs'),/demo-calcul/);
  for(const id of ['Timeline','Tasks','Logs'])assert.doesNotMatch(await content(id),/demo-archive/);
  assert((await calls()).slice(-2).every(q=>q.arg==='UUID-2'));
  await page.setViewportSize({width:490,height:620});
  await page.evaluate(()=>document.documentElement.dataset.theme='dark');
  assert(await page.locator('#trackDialog').evaluate(n=>n.scrollWidth===n.clientWidth&&n.clientHeight<=innerHeight));
  await shot('compact');
  await quit(()=>page.keyboard.press('Escape'));await cleared();
  await page.setViewportSize({width:1366,height:980});
  await page.evaluate(()=>document.documentElement.dataset.theme='light');

  // Sans relevé des paquets, un filtre n’annonce ni total ni absence. Seul le motif reste.
  await set({refuse:false,noLogs:true});assert(await open([1]));await ready();
  assert.match(await content('Message'),/Lecture des journaux impossible/);
  await page.selectOption('#trackAudit','OK');await page.fill('#trackSearch','demo');
  for(const id of ['Summary','Logs'])assert.equal(await content(id),'');
  await set({noLogs:false});await click('#trackRefresh');
  assert.match(await content('Summary'),/^1 sur 2 lignes de paquets · lu (à|le) \d/);
  await click('#trackClose');await cleared();

  // Le bouton du paquet cible son propre UUID. Les champs libres ne doivent pas devenir du HTML.
  await set({refuse:false,html:true});
  await page.evaluate(()=>wxSource.selectTarget(wxSource.current().hosts[1]));
  await goToPage(page,'Accueil');await click('#hostPackages');
  await click('#pkgRows .wx-package-log[aria-label="Journal du paquet demo-archive"]');
  await check(['host','tasks','tracking']);assert.equal((await calls()).at(-2).signed,false);
  assert.equal(await page.inputValue('#trackSearch'),'demo-archive');
  assert.equal(await page.locator('#trackLogs details').count(),1);
  assert.match(await content('Logs'),/<img src=x/);assert.equal(await page.locator('#trackDialog img').count(),0);
  assert.doesNotMatch(await content('Dialog'),/NE-PAS-AFFICHER/);
  await page.fill('#trackSearch','demo-lecteur');assert.match(await content('Logs'),/Aucune sortie publiable/);
  await page.fill('#trackSearch','inexistant');assert.match(await content('Logs'),/Aucun paquet correspondant/);
  await quit(()=>page.click('#trackClose'));await cleared();

  // Une réponse tardive ou d'une autre cible ne repeuple jamais le dialogue.
  await set({html:false,hold:'tracking'});assert(await open([1]));
  await page.waitForFunction(()=>!!fixture.release);await quit(()=>page.click('#trackClose'));await cleared();
  await page.evaluate(()=>fixture.release());await ready();await cleared();
  await set({wrong:true});assert(await open([1]));await ready();await cleared();
  await set({wrong:false});assert(await open([1]));await ready();
  await page.evaluate(()=>window.dispatchEvent(new Event('wxCredentialsChanged')));await cleared();
  assert(await open([1]));await ready();n=await count();
  await click('#trackRepair');await cleared();assert.match(await page.textContent('#wxRepair'),/UUID-1 · demo-archive/);
  await advance(65000);assert.equal(await count(),n);await click('#repairClose');
  n=await count();
  await page.evaluate(()=>wxSource.current().hosts[2].uuid='uuid-1');
  assert.equal(await open([1]),false);assert.equal(await count(),n);
  await cleared();
  const api=await calls();
  assert(api.every(q=>['probe','connect','host','tasks','tracking','inventory'].includes(q.op)));
  assert(api.filter(q=>q.op==='tracking'||q.op==='tasks').every(q=>q.revision===7));
  assert(api.filter(q=>q.signed).every(q=>q.op==='tasks'));
  assert.deepEqual(await page.evaluate(()=>fixture.calls.filter(q=>!['Init','SaveStyle','Api'].includes(q.action))),[]);
  assert.doesNotMatch(await page.evaluate(()=>JSON.stringify(fixture.queries)),/NE-PAS-AFFICHER|demo-archive|Installing|Installation réussie|installOutput|auditOutput|Audit: WARNING|<img/);
  assert.deepEqual(failures,[]);console.log('Suivi WAPT simulé, progression, journaux, pause, repli, signature volontaire, changement de poste et invalidation OK.');
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
