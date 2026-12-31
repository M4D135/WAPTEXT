'use strict';
// Parc et annuaire fictifs. Toute opération hors consultation doit faire échouer le scénario.
const assert=require('node:assert/strict');
const fs=require('node:fs'),path=require('node:path');
const {chromium}=require('playwright');

function bridge(){
 const callbacks=[],server='https://wapt.example.invalid',stamp='2026-03-17T10:00:00Z';
 const hosts=['01','02','03','04'].map((suffix,i)=>{
  const name='PC-LAB-'+suffix;
  return {name,fqdn:name.toLowerCase()+'.wxdemo.local',uuid:'00000000-0000-4000-8000-0000000000'+suffix,
   user:'demo1',relationUsers:[{account:'demo1',login:'demo1',source:'connected',stamp}],
   status:'OK',reachable:true,version:'2.6.1',os:'Windows 11 Pro',model:'Portable de test',audit:'OK',site:'Centre',ip:'192.0.2.'+(i+1),contact:stamp,inventory:stamp}
 });
 hosts[0].relationUsers.push({account:'demo2',login:'demo2',source:'last',stamp:''},
  {account:'AUTRE\\demo1',source:'connected',stamp});
 hosts[2].uuid='{'+hosts[3].uuid+'}';
 window.sent=[];window.scenario='normal';window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')callbacks.push(fn)},
  postMessage(q){
   const {action,op,arg,module,form,selected,revision}=q;
   window.sent.push({action,op,arg,module,form,selected,revision});
   const send=data=>setTimeout(()=>callbacks.forEach(fn=>fn({data:{action,data,ok:true}})),10);
   if(action==='Init')return send({api:true,views:[],pins:[],page:'Parc',accounts:[],local:'LAB',target:''});
   if(action==='SaveStyle'||action==='ApiLogout')return send({});
   if(action==='Api'&&op==='probe')return send({server,savedUser:'demo'});
   if(action==='Api'&&['connect','hosts'].includes(op))return send({server,user:'demo',hosts:structuredClone(hosts),revision:op==='hosts'?9:8});
   if(action==='Api'&&op==='agentUsers'){
    const data={uuid:arg,revision,relationUsers:[{source:'wmi',account:'demo3',login:'demo3',stamp}]};
    if(scenario==='wrong')data.uuid=hosts[1].uuid;
    if(scenario==='old')data.revision--;
    if(scenario==='empty')data.relationUsers=[];
    if(scenario==='malformed')data.relationUsers[0].source='connected';
    if(scenario==='denied')return send({error:'Lecture refusée',closed:false});
    return send(data)
   }
   if(action==='Studio'&&module==='Annuaire'&&['open','observed','prefillUser','prefillComputer'].includes(form.op)){
    return send({module,revision,html:'<button data-view="agentUsers" data-host="0">Lire WMI</button><button data-view="prepareOne" data-host="0">Préparer</button>'})
   }
   if(action==='Studio'&&module==='Interventions'&&form.op==='prepareHost'){
    return send({module,revision,html:'<form class="pe-host-draft" data-key="0"><input name="target" type="text"></form>'})
   }
   throw Error('Opération inattendue '+action+' / '+(op||form?.op))
  }
 }
}

(async()=>{
 const html=fs.readFileSync(path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1440,height:940},locale:'fr-FR'}),errors=[];
  page.on('pageerror',e=>{errors.push(e.message);console.error(e.message)});
  page.setDefaultTimeout(7500);
  await page.addInitScript(bridge);
  const url='https://waptext.invalid/index.html';
  await page.route('**/*',r=>r.request().url()===url?r.fulfill({contentType:'text/html; charset=utf-8',body:html}):r.abort());
  const ready=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  const click=async selector=>{await page.click(selector);await ready()};
  const last=()=>page.evaluate(()=>sent.at(-1));
  const wmi=async mode=>{await page.evaluate(m=>window.scenario=m,mode);await click('#fcAgentUsers')};
  const items=()=>page.evaluate(()=>wxSource.current().hosts[0].relationUsers);
  const back=async()=>{await page.evaluate(()=>show('Accueil'));await ready()};
  const open=async(text,i=0)=>{
   const b=page.locator('#fcObservations > div').nth(i).getByRole('button',{name:text});
   await b.click();await ready()
  };
  await page.goto(url);
  await page.waitForFunction(()=>window.wxSource?.current()?.revision===8);await ready();
  assert.match(await page.innerText('.brand'),/Parc WAPT & AD/);
  await click('nav [data-go="Postes"]');
  const rows=page.locator('#machineTable tbody tr');
  await rows.nth(1).locator('input[type=checkbox]').check();
  await rows.nth(0).locator('.pc-account').click();await ready();
  assert.equal(await page.inputValue('#target'),'pc-lab-01.wxdemo.local');
  assert.match(await page.innerText('#hostFacts'),/Joignable/);
  assert.match(await page.innerText('#fcUsers'),/Dernier compte connu/i);
  assert.equal(await page.locator('#fcObservations > div').nth(2).locator('button').count(),0);
  assert.equal(await page.evaluate(()=>sent.some(q=>q.op==='agentUsers')),false);
  for(const mode of ['old','wrong','malformed','denied']){
   await wmi(mode);assert.equal((await items()).length,3)
  }
  await wmi('normal');
  assert.match(await page.innerText('#fcUserInfo'),/différents/);
  assert.equal(await page.evaluate(()=>wxSource.current().hosts[0].user),'demo1');
  assert.equal((await last()).arg,'00000000-0000-4000-8000-000000000001');
  assert.equal((await last()).revision,8);
  await wmi('normal');assert.equal((await items()).length,4);
  if(process.env.WX_SCREENS)await page.screenshot({path:path.join(process.env.WX_SCREENS,'Fiche-utilisateurs.png')});
  await open('Rechercher dans l’annuaire',1);
  assert.deepEqual((await last()).form,{op:'prefillUser',key:'demo2'});
  assert.deepEqual((await last()).selected,[1]);
  await back();await open('Voir les observations',3);
  assert.deepEqual((await last()).form,{op:'observed',key:'demo3'});
  await page.evaluate(()=>window.scenario='empty');
  await click('#Annuaire [data-view=agentUsers]');
  assert.equal((await last()).form.op,'open');
  assert.equal((await items()).length,3);
  await click('#Annuaire [data-view=prepareOne]');
  assert.deepEqual((await last()).form,{op:'prepareHost',key:'0'});
  await page.fill('.pe-host-draft input','proposition');
  await back();await click('#fcTabAnnuaire');await click('#fcComputer');
  assert.deepEqual((await last()).form,{op:'prefillComputer',key:'0'});
  await back();await click('#hostAct');await click('#wxMenu [data-command=prepare]');
  assert.equal(await page.inputValue('.pe-host-draft input'),'proposition');
  assert.deepEqual((await last()).selected,[1]);
  assert.equal(await page.evaluate(()=>wxSource.hostIndex(wxSource.current().hosts[3])),-1);
  await back();await click('#fcTabUsers');await wmi('normal');
  const stale=await page.evaluateHandle(()=>wxSource.current().hosts[0]);
  await page.evaluate(()=>{wxSource.hosts(()=>{},true)});await ready();
  assert.equal(await page.evaluate(h=>wxSource.agentUsers(h),stale),false);
  assert.equal((await items()).length,3);
  assert.deepEqual(errors,[]);
  console.log('Fiche, sources, profils, annuaire, brouillon et sélection indépendante OK')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
