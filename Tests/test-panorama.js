'use strict';
// WebView hors ligne. Les relevés WAPT, agrégats et changements sont fictifs.
// Toute requête réseau, opération d’administration ou sélection implicite échoue.
const fs=require('node:fs'),path=require('node:path');
const assert=require('node:assert/strict');
const {chromium}=require('playwright');

function bridge(){
 const server='https://wapt.exemple.invalid',windowsUser='technicien-test';
 const handlers=[],history=[],now=Date.now(),day=86400000;
 const sites=['Centre','Nord','Sud','Est','Ouest','Annexe A','Annexe B','Atelier'];
 const sample=()=>{
  const number=history.length+1,time=now-(3-number)*15*60000;
  const hosts=Array.from({length:2843},(_,i)=>{
   const name='PC-'+String(i+1).padStart(4,'0'),serial=i%100;
   const contact=i%29===0?null:new Date(now-day*[0.25,4,18,40,120][i%5]).toISOString();
   return {name,fqdn:name.toLowerCase()+'.wxdemo.local',uuid:'wx-'+i,
    site:sites[i%sites.length],siteIssue:i%31===0?'Écart de site':'',user:'Technicien',ou:'OU=Postes',
    version:i%113===0?'':i%4===0?'2.6.1.17765':'2.6.1.17766',
    audit:i%37===0?'ERROR':'OK',reachable:i%10!==1&&i%10!==6,
    contact,inventory:i%57===0?null:new Date(time-day).toISOString(),
    status:serial<[0,13,7,10][number]?'ERROR':serial<28?'TO-UPGRADE':'OK',
    model:i%2?'Bureau':'Portable',os:i%8?'Windows 11':'Windows 10'}
  });
  const n=fn=>hosts.filter(fn).length;
  history.push({time,total:hosts.length,online:n(h=>h.reachable),offline:n(h=>!h.reachable),error:n(h=>h.status==='ERROR'),upgrade:n(h=>h.status==='TO-UPGRADE'),audit:n(h=>h.audit==='ERROR')});
  const changes=number===1?[]:hosts.filter((_,i)=>number===2?i%100>=7&&i%100<13:i%100>=7&&i%100<10)
   .map(h=>({kind:'change',name:h.name,id:h.uuid,fields:[{label:'État WAPT',before:number===2?'Erreur':'Mise à jour',after:number===2?'Mise à jour':'Erreur'}]}));
  if(number===2){
   changes.push({kind:'new',name:hosts.at(-1).name,id:hosts.at(-1).uuid,fields:[]});
   changes.push({kind:'missing',name:'PC-ARCHIVE',id:'wx-retire',fields:[]})
  }
  window.lastSample={server,user:windowsUser,hosts,stamp:new Date(time).toLocaleString('fr-FR'),insights:{initial:number===1,history:[...history],changes}};
  return window.lastSample
 };
 window.calls=[];window.saved=[];window.rejected=[];
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')handlers.push(fn)},
  postMessage(v){
   const {action,op}=v;window.calls.push(op||action);
   const send=(data,ok=true)=>setTimeout(()=>handlers.forEach(fn=>fn({data:{action,data,ok,error:ok?'':'Commande imprévue.'}})),12);
   if(action==='Init')return send({api:true,page:'Parc',engine:'Rust test',accounts:[],active:'',style:{theme:'light'},connection:{server,windowsUser,source:'Console WAPT'}});
   if(action==='Api'&&op==='probe')return send({server,windowsUser});
   if(action==='Api'&&op==='connect'&&v.sso===true||action==='Api'&&op==='hosts')return send(sample());
   if(action==='ApiLogout')return send({});
   if(action==='SaveStyle'){saved.push(structuredClone(v.style));return send({})}
   rejected.push([action,op]);return send({},false)
  }
 };
}
(async()=>{
 const file=path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html');
 const html=fs.readFileSync(file,'utf8');
 assert(html.includes('window.wxPanorama='),'Assemblez l’interface avant le test');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try {
  const page=await browser.newPage({viewport:{width:1490,height:1010},locale:'fr-FR',colorScheme:'light'});
  const faults=[];
  page.on('pageerror',err=>faults.push(err.message));
  page.on('request',req=>faults.push('Requête imprévue '+req.url()));
  await page.route('**/*',r=>r.abort());page.setDefaultTimeout(6000);
  await page.setContent(html.replace('<script>',()=>'<script>('+bridge.toString()+')()</script><script>'));
  const ready=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  const click=id=>page.locator('#'+id).click();
  const panel=page.locator('#dashboard .pa-panel'),widget=id=>panel.locator('[data-widget="'+id+'"]');
  const chart=id=>widget(id).locator('.pa-chart');
  const total=async id=>Number(await page.locator('#'+id).getAttribute('data-count'));
  const digits=s=>Number(s.replace(/\s/g,''));
  const sum=async id=>(await chart(id).locator('button strong').allTextContents()).map(digits).reduce((a,b)=>a+b,0);
  const number=async id=>Number(await page.locator('[data-scope="'+id+'"] strong').getAttribute('data-count'));
  const shot=async(name,scroll=0)=>{
   if(!process.env.WX_SCREENS)return;
   await page.mouse.move(1,1);
   await page.locator('#main').evaluate((n,y)=>n.scrollTop=y,scroll);
   await page.screenshot({path:path.join(process.env.WX_SCREENS,name+'.png')})
  };
  // Le critère s’écrit dans la recherche quand elle le comprend. Sinon le groupe porte son nom.
  const subset=async (n,title,texte)=>{
   assert(await page.isVisible('#Postes'));
   assert.equal(await total('machineCount'),n);
   assert.equal(await total('machineSelected'),0);
   assert.deepEqual(await page.evaluate(()=>wxPostes.selected()),[]);
   assert.equal(await page.inputValue('#target'),'');
   const vue=await page.evaluate(()=>({recherche:machineQuery.value,groupe:machineScope.hidden?'':machineScopeName.textContent}));
   if(texte&&vue.recherche)assert.deepEqual(vue,{recherche:texte,groupe:''});else assert.match(vue.groupe,title);
   await page.locator('nav [data-go="Parc"]').click()
  };
  await page.waitForFunction(()=>window.calls.some(v=>v==='probe'));await ready();
  assert(await page.isHidden('#pa-charts'));await click('apiOpen');await click('apiSubmit');await ready();
  assert.equal(await number('all'),2843);
  assert(await panel.isVisible(),'Les graphiques s’ouvrent tant que rien n’a été choisi');assert.equal(await page.getAttribute('#pa-charts','aria-pressed'),'true');
  assert.equal(await panel.locator('[data-widget]').count(),3);
  for(const name of ['status','age','site'])assert.equal(await sum(name),2843);
  assert.equal(await chart('status').locator('.pa-svg circle').count(),4);
  assert.equal(await chart('age').locator('.pa-col').count(),6);
  assert.equal(await chart('site').locator('.pa-row').count(),6);
  const remainder=chart('site').locator('button').filter({hasText:'Autres'});
  assert.equal(digits(await remainder.locator('strong').innerText()),1065);
  await shot('panorama');
  await remainder.click();await subset(1065,/Sites métier.*Autres/);
  const failed=chart('status').locator('button').filter({hasText:'Erreur'});
  await failed.focus();assert.match(await page.locator('.bu-tip:popover-open').innerText(),/^Erreur\n[\d\s]+postes · [\d,]+ %\nClic ou Entrée : ouvrir dans Postes$/);
  const errors=await number('error');await failed.click();await subset(errors,/État WAPT.*Erreur/,'statut:erreur');
  // La vue Postes désactivée est nommée. Le relevé n’est pas en cause.
  const features=disabled=>page.evaluate(disabled=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled}})),disabled);
  await features(['Postes']);await failed.click();
  assert.match(await page.textContent('#status'),/^Fonction désactivée/);await features([]);
  // Un poste compté « Contact > 30 j » ne figure pas dans « 8 à 30 j ».
  assert.deepEqual(await page.evaluate(()=>[.5,1.5,7.5,30.5,90.5].map(d=>wxPanorama.definitions.age[1]({contact:Date.now()-d*86400000}))),
   ['24 h','1 à 7 j','8 à 30 j','31 à 90 j','> 90 j']);
  await page.selectOption('#dash-site','Centre');
  const siteCount=await page.evaluate(()=>lastSample.hosts.filter(h=>h.site==='Centre').length);
  for(const id of ['status','age','site'])assert.equal(await sum(id),siteCount);
  await chart('site').locator('button').first().click();await subset(siteCount,/Sites métier.*Centre/,'site:Centre');
  await page.selectOption('#dash-site','');
  await click('pa-priority');
  assert.equal(await panel.locator('.pa-task').count(),7);
  const task=title=>panel.locator('.pa-task').filter({hasText:title});
  const priorities=await page.evaluate(()=>{
   const count=fn=>lastSample.hosts.filter(fn).length;
   return [
    count(h=>(h.status==='ERROR'||h.audit==='ERROR')&&h.reachable),
    count(h=>(h.status==='ERROR'||h.audit==='ERROR')&&!h.reachable),
    count(h=>h.status==='TO-UPGRADE'&&h.reachable),
    count(h=>!h.contact||Date.parse(h.contact)<Date.now()-30*86400000),
    count(h=>!h.version||!h.inventory),
    count(h=>h.audit==='ERROR'),count(h=>!!h.siteIssue)
   ]
  });
  const titles=['Incidents joignables','Incidents à recontacter','Mises à jour en attente','Contact à vérifier','Inventaire incomplet','Audits à vérifier','Sites à vérifier'];
  assert.deepEqual(await Promise.all(titles.map(async t=>digits(await task(t).locator('strong').innerText()))),priorities);
  await shot('priorites');
  await task('Incidents joignables').click();await subset(priorities[0],/Incidents joignables/);
  await page.fill('#dash-days','90');await page.press('#dash-days','Enter');
  assert(digits(await task('Contact à vérifier').locator('strong').innerText())<priorities[3]);
  await page.fill('#dash-query','AUCUN-POSTE');
  assert.equal(await panel.locator('.pa-task:disabled').count(),7);
  await page.fill('#dash-query','');
  await click('pa-charts');
  await widget('status').locator('select').selectOption('column');
  assert.equal(await chart('status').locator('.pa-col').count(),3);
  await click('pa-edit');assert.equal(await panel.locator('[data-indicator]').count(),14);
  for(const box of await panel.locator('[data-indicator]').all())await box.uncheck();
  await click('pa-apply');assert.match(await page.textContent('#status'),/au moins un indicateur/);
  for(const id of ['status','agent','reach','history'])await panel.locator('[data-indicator="'+id+'"]').check();
  await click('pa-apply');
  assert.equal(await panel.locator('[data-widget]').count(),4);
  assert.match(await widget('history').innerText(),/deux relevés/);
  assert.equal(await widget('history').locator('.pa-line').count(),0);
  assert.equal(await sum('reach'),2843);
  assert.equal(await sum('agent'),2843);
  assert.deepEqual((await page.evaluate(()=>saved.at(-1))).charts.map(c=>c.id),['status','reach','agent','history']);
  await click('pa-changes');assert.match(await panel.innerText(),/seconde fois/);
  await click('dash-refresh');await ready();
  const changes=panel.locator('.pa-change .pa-move'),scope=panel.locator('select'),input=panel.locator('input[type=search]');
  // Une ligne par transition et par site : huit sites changent d’état, un poste apparaît, un autre sort.
  assert.equal(await changes.count(),10);
  const sizes=await changes.locator('summary>span:last-child').allTextContents();
  assert.equal(sizes.reduce((n,t)=>n+(t==='Cas unique'?1:digits(t.replace(/\D/g,''))),0),await page.evaluate(()=>lastSample.insights.changes.length));
  await scope.selectOption('missing');assert.equal(await changes.count(),1);
  assert.match(await changes.first().innerText(),/PC-ARCHIVE/);await changes.first().locator('summary').click();assert.equal(await changes.locator('button').count(),0);
  await scope.selectOption('new');assert.equal(await changes.count(),1);assert.match(await changes.first().innerText(),/Apparition/);
  await scope.selectOption('change');await input.fill('PC-0008');assert.equal(await changes.count(),1);assert.match(await changes.first().innerText(),/Erreur.*Mise à jour.*PC-0008/);
  await changes.first().locator('summary').click();const opened=changes.first().locator('.pa-who button');await opened.first().waitFor();assert.equal(await opened.count(),1);
  await shot('changements');
  await opened.click();assert.equal(await page.inputValue('#target'),'pc-0008.wxdemo.local');
  await page.locator('nav [data-go="Parc"]').click();
  await click('pa-charts');
  const history=widget('history'),points=history.locator('.pa-line span');
  assert.equal(await points.count(),2);
  await click('dash-refresh');await ready();assert.equal(await points.count(),3);
  const last=await page.evaluate(()=>lastSample.insights.history.at(-1));
  assert.equal(last.error,await number('error'));
  assert.equal(digits((await history.locator('.pa-reading').innerText()).split('·')[0]),last.error);
  assert(!(await history.locator('polyline').getAttribute('points')).includes('NaN'));
  await shot('courbe',193);
  await history.locator('select').selectOption('online');
  assert.equal(digits((await history.locator('.pa-reading').innerText()).split('·')[0]),last.online);
  await history.locator('summary').click();assert.equal(await history.locator('details .pa-note').count(),3);
  await page.selectOption('#dash-site','Nord');
  assert((await sum('reach'))<2843);
  assert.equal(digits((await history.locator('.pa-reading').innerText()).split('·')[0]),last.online);
  for(const width of [1220,955,720,480]){
   await page.setViewportSize({width,height:820});
   assert(await panel.evaluate(n=>n.scrollWidth<=n.clientWidth+1),'Débordement du panneau à '+width+' px')
  }
  await page.setViewportSize({width:1490,height:1010});
  await click('pa-charts');assert(await panel.isHidden());
  assert.deepEqual(await page.evaluate(()=>[saved.at(-1).pane,saved.at(-1).charts.length]),['none',4],'Une fermeture voulue s’enregistre avec sa liste');
  // Au redémarrage, elle est respectée. Sans choix enregistré, les graphiques s’ouvrent.
  await page.evaluate(()=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:saved.at(-1)})));assert(await panel.isHidden());
  await page.evaluate(()=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{pane:'none',charts:null}})));assert(await panel.isVisible());
  await click('apiOpen');await click('apiLogout');await ready();
  assert(await panel.isHidden());assert(await page.isHidden('#pa-priority'));
  assert.equal(await panel.locator('svg,tr,button').count(),0);
  assert.equal(await total('machineCount'),0);
  assert.deepEqual(await page.evaluate(()=>rejected),[]);
  assert.deepEqual(await page.evaluate(()=>calls.filter(k=>k!=='SaveStyle')),['Init','probe','connect','hosts','hosts','ApiLogout']);
  assert.deepEqual(faults,[]);
  console.log('Panorama · 2 843 postes · 3 relevés, graphiques et filtres, groupes sans sélection, priorités, changements, évolution et déconnexion OK.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err.stack);process.exitCode=1});
