'use strict';
const goToPage=require('./navigation');
const {chromium}=require('playwright'),fs=require('fs'),path=require('path'),assert=require('assert').strict;
(async()=>{
const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
try{
 const page=await browser.newPage({viewport:{width:1580,height:960},locale:'fr-FR'});
 const problems=[];
 page.on('pageerror',err=>{problems.push(err.message);console.log(String(err),err.stack)});
 const html=fs.readFileSync(path.join(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf-8');
 await page.addInitScript(()=>{
   const callbacks=[];
   window.chrome=window.chrome||{};
   const server='https://wapt.exemple.invalid',user='Démo',stamp='28/12/2026 10:45:00';
   const hosts=Array.from({length:2843},(_,i)=>{
    // Répartition inégale, fixe et entièrement fictive.
    const group=[9,15,20,23,25].findIndex(x=>i%25<x);
    const site=['Centre','Est','Ouest','Nord','Sud'][group];
    const name='PC-'+['CE','ES','OU','NO','SU'][group]+'-'+String(i+1).padStart(4,'0');
    const contact=Date.UTC(2026,11,28,10,44)-(i%28===2?42:0)*86400000-1000*60*i;
    return {name,fqdn:name.toLowerCase()+'.exemple.invalid',uuid:'00000000-0000-4000-8000-'+String(i).padStart(12,'0'),
     site,user:'Utilisateur '+(i+1),ip:'192.0.2.'+(i%249+1),model:i%4?'Portable':'Bureau',
     audit:i%37?'OK':'WARNING',ou:'OU='+site,os:i%21?'Windows 11 Pro':'Windows 10 Pro',
     status:i%31===4?'ERROR':i%9===1?'TO-UPGRADE':'OK',version:i%12===1?'2.5.5':i%5===0?'2.6.0':'2.6.1',
     reachable:i%8?'OK':'DISCONNECTED',contact:new Date(contact).toISOString().slice(0,16).replace('T',' '),
     inventory:new Date(contact-3600000).toISOString().slice(0,10)}
    });
   window.calls=[];
   window.chrome.webview={
     addEventListener(event,fn){if(event==='message')callbacks.push(fn)},
     postMessage({action,op,arg,pins,text,seq}){let data={},ok=true;window.calls.push([action,op,arg]);
      if(action==='Init')data={api:true,views:[],pins:JSON.parse(sessionStorage.getItem('mockPins')||'[]'),page:'Parc',accounts:[],active:'',message:'Données fictives.',target:'',local:'PILOTE'};
      if(action==='SavePins'){window.captured=pins;data={pins:pins.map(p=>({...p,server,user}))};sessionStorage.setItem('mockPins',JSON.stringify(data.pins))}
      if(action==='Convert'){const parts=text.split('\n');data={seq,count:parts.length,value:parts.join('|')}}
      if(action==='Api'){
       data={server,user,stamp};
       if(op==='connect'||op==='hosts')data={...data,hosts:window.changed?hosts.map((h,i)=>i?h:{...h,site:'Est'}):hosts};
       if(op==='report')throw Error('Appel de rapport inattendu '+arg);
       if(['catalog','host','software','updates'].includes(op))data={...data,packages:[{name:'exemple-bureautique',version:'24.0-2',status:'OK'},{name:'exemple-navigateur',version:'2.0-7',status:'OK'}]};
       if(op==='package')data={...data,rows:hosts.map(h=>({name:h.name,uuid:h.uuid,version:'24.0-2',package:arg,status:'OK'}))};
       if(op==='server')data={...data,health:{version:'2.6.1',agent:'2.6.1'},sites:['Est','Ouest'],ous:['OU=Nord'],checks:[]};
      }
      setTimeout(()=>callbacks.forEach(fn=>fn({data:{action,ok,data}})),16)
     }
   };
 });
 await page.route('**/*',route=>{
   if(route.request().url()==='https://waptext.invalid/index.html')return route.fulfill({contentType:'text/html; charset=utf-8',body:html});
   problems.push('Requête imprévue '+route.request().url());route.abort()
 });
 page.setDefaultTimeout(4800);
 await page.goto('https://waptext.invalid/index.html');
 const ready=async()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
 await page.waitForFunction(()=>window.calls.some(c=>c[1]==='probe'));await ready();
 const screen=async n=>{if(process.env.WX_SCREENS){fs.mkdirSync(process.env.WX_SCREENS,{recursive:true});await page.waitForTimeout(180);await page.screenshot({path:path.join(process.env.WX_SCREENS,n+'.png')})}};
 const click=async s=>page.locator(s).first().click();
 const nav=async name=>goToPage(page,name);
 const login=async()=>{await click('#dash-refresh');await page.fill('#apiUser','demo');await page.fill('#apiPass','Test-fictif');await click('#apiSubmit');await ready();await page.waitForSelector('.db-grid:visible').catch(async e=>{console.log(await page.evaluate(()=>[window.calls,document.getElementById('apiMsg').textContent,document.getElementById('status').textContent]));throw e})};
 await login();
 const count=async selector=>Number(await page.getAttribute(selector,'data-count'));
 const matched=async n=>assert.equal(await count('.db-count'),n);
 const amount=op=>page.evaluate(op=>window.calls.filter(([action,k])=>action==='Api'&&k===op).length,op);
 const card=id=>'[data-pin-id="'+id+'"]';
 const save=async(type,field,name,id,photo=false)=>{
  await click('[data-chart-type="'+type+'"]');
  await page.selectOption('#q-chart-group',field);
  await page.waitForSelector('#q-chart .wx-graph');
  if(photo){
   await page.locator('#q-chart').evaluate(el=>el.scrollIntoView({block:'center'}));
   await screen('Epingler')
  }
  await click('#q-pin');
  await page.fill('#pinTitle',name);
  await click('#pinSave');await ready();
  await page.waitForSelector(card(id)+' .wx-graph')
 };
 const launch=async kind=>{
  await click('#pinAdd');
  const src='#widgetCatalogue .ca-sources [data-source]';
  assert.deepEqual(await page.locator(src).evaluateAll(els=>els.map(e=>e.dataset.source)),['hosts','catalog','package','host']);
  await click(src+'[data-source="'+kind+'"]');await ready();
  assert.equal(await page.getAttribute('[data-query-op="'+kind+'"]','aria-pressed'),'true');
 };
 const refresh=async id=>{await click(card(id)+' [data-pin-read]');await ready()};
 const graphCount=async n=>assert.equal(await page.locator('#pinGrid .wx-graph').count(),n);
 await nav('Requetes');await click('[data-query-op="hosts"]');await click('#q-run');await ready();
 await save('pie','Site AD','Répartition du parc par site','hosts-1',true);
 await launch('hosts');
 await save('bar','Agent','Versions des agents WAPT','hosts-2');
 await graphCount(2);
 assert.equal(await page.locator(card('hosts-1')+' .wc-item').count(),5);
 assert.equal(await page.locator(card('hosts-2')+' .wc-chart').count(),1);
 const centre=card('hosts-1')+' .wc-item:has-text("Centre")';
 assert.equal(await page.getAttribute(centre,'data-value'),'1026');
 await click(centre);await matched(1026);
 await page.locator('#pins').evaluate(el=>el.scrollIntoView({block:'start'}));
 await screen('MesWidgets');
 await click('#dash-group-open');
 assert.equal(await count('#machineCount'),1026);assert.equal(await count('#machineSelected'),0);
 await nav('Parc');await matched(1026);
 const east=card('hosts-1')+' .wc-item:has(span:text-is("Est"))';
 await page.press(east,'Enter');await matched(1710);
 await page.press(east,'Space');await matched(1026);
 await click(centre);await matched(2843);
 const before=await amount('hosts');
 await page.evaluate(()=>window.changed=true);
 await refresh('hosts-2');assert.equal(await amount('hosts'),before+1);
 await graphCount(2);assert.equal(await page.getAttribute(centre,'data-value'),'1025');
 await click(centre);await matched(1025);assert(await page.isHidden('#dash-group-resume'),'Aucun filtre à reprendre');await click('#dash-group-all');await matched(2843);
 await launch('catalog');
 await save('pie','Version','Versions du catalogue','catalog-1');
 assert(await page.isDisabled('#pinCheck-catalog-1'));
 await launch('package');
 assert.equal(await amount('package'),0);
 const pkg='exemple-bureautique';
 await page.fill('#q-argument',pkg);await click('#q-run');await ready();
 await save('bar','État','État du paquet bureautique','package-1');
 await click('#pinCheck-package-1');await matched(2843);await click('#dash-group-all');
 await launch('host');assert.equal(await amount('host'),0);
 const uuid='00000000-0000-4000-8000-000000000001';
 await page.fill('#q-argument',uuid);await click('#q-run');await ready();
 await save('pie','Installation','Paquets du poste témoin','host-1');
 await click('#pinCheck-host-1');await matched(1);await click('#dash-group-all');
 await graphCount(5);
 // Chaque widget dit ce qu’il compte, ce qu’il écarte, ce que fait le clic et d’où il vient.
 const dit=async id=>{
  await page.locator(card(id)+' .df-ask').focus();await page.keyboard.press('Enter');
  const lu=await page.$$eval('#wxBulle dl>*',l=>l.map(n=>n.textContent.replace(/\s+/g,' ')));await page.keyboard.press('Escape');
  return Object.fromEntries(Array.from({length:lu.length/2},(_,i)=>[lu[2*i],lu[2*i+1]]))
 };
 const lecture=', dernière lecture le 28/12/2026 à 10:45:00.',tout='Sans effet. Ce widget porte sur tout son résultat, soit ';
 assert.deepEqual(await dit('hosts-2'),{'Compté':'Le nombre de lignes pour chaque valeur de « Agent ».',Exclu:'Aucune ligne. Une valeur vide est comptée dans « Sans valeur ».',
  Filtres:tout+'2 843 lignes.',Clic:'Sur une catégorie : ajoute ou retire son filtre.',Source:'Inventaire'+lecture});
 assert.equal((await dit('catalog-1')).Clic,'Aucun effet. Ces lignes ne désignent pas de poste.');
 assert.deepEqual([(await dit('host-1')).Clic,(await dit('host-1')).Source],['Aucun effet. Ce widget décrit un seul poste.','Par poste'+lecture]);
 // Un chiffre clé ouvre les postes qu’il compte, sans en cocher.
 await click('#pinArrange');
 for(const id of ['host-1','catalog-1','hosts-1']){await page.selectOption(card(id)+' select[aria-label="Présentation"]','count');await ready()}
 await click('#pinArrange');
 assert.equal((await page.locator(card('host-1')+' .pw-num').innerText()).replace(/\s+/g,' '),'1 poste distinct');
 const un=await dit('host-1');assert.deepEqual([un['Compté'],un.Exclu,un.Clic],['Les postes différents cités dans le résultat.','Les lignes sans poste reconnu et les répétitions. Leur nombre est sous le widget.','Ouvre ces postes dans Postes. Aucun n’est coché.']);
 assert.equal(await page.locator(card('catalog-1')+' .pw-num button').count(),0);assert.equal((await dit('catalog-1')).Clic,'Aucun effet. Ces lignes ne désignent pas de poste.');
 assert.equal((await dit('hosts-1'))['Compté'],'Toutes les fiches du dernier relevé WAPT, même sans nom.');
 for(const [id,n] of [['host-1',1],['hosts-1',2843]]){
  await page.locator(card(id)+' .pw-num button').focus();await page.keyboard.press('Enter');await page.waitForSelector('#Postes:visible');
  assert.deepEqual([await count('#machineCount'),await count('#machineSelected')],[n,0],id);await nav('Parc')
 }
 for(let i=0;i<3;i++){await click('#pinUndo');await ready()}
 await graphCount(5);
 const saved=await page.evaluate(()=>window.captured);
 assert.deepEqual(saved.map(p=>p.id),['hosts-1','hosts-2','catalog-1','package-1','host-1']);
 assert.equal(saved[3].param,pkg);assert.equal(saved[4].param,uuid);
 assert(!JSON.stringify(saved).includes('PC-'));assert(!JSON.stringify(saved).includes('checked'));
 assert.equal(await amount('report'),0);
 await click('#apiOpen');await click('#apiLogout');await ready();
 assert.equal(await page.locator('#pinGrid .card').count(),0);
 await login();
 assert.equal(await page.locator('#pinGrid .card').count(),5);
 await graphCount(2);
 assert.equal(await page.locator('#pinGrid input:checked').count(),0);
 for(const op of ['catalog','package','host']){
  const n=await amount(op);
  await refresh(op+'-1');assert.equal(await amount(op),n+1)
 }
 await graphCount(5);
 assert.equal(await amount('report'),0);
 assert(await page.isDisabled('#pinCheck-catalog-1'));
 assert.equal(await page.evaluate(()=>window.calls.filter(c=>c[1]==='host').at(-1)[2]),uuid);
 assert.equal(await page.evaluate(()=>window.calls.filter(c=>c[1]==='package').at(-1)[2]),pkg);
 // Nouvelle WebView, préférences restituées par le faux Init.
 await page.reload();await page.waitForFunction(()=>window.calls.some(c=>c[1]==='probe'));await ready();await login();
 assert.equal(await page.locator('#pinGrid .card').count(),5);await graphCount(2);
 assert.equal(await amount('report'),0);
 assert.deepEqual(problems,[]);
 console.log('2 843 fiches fictives. Deux graphiques d’inventaire, légende, Postes, actualisation, quatre sources, déconnexion et relecture des préférences validés.')
}finally{await browser.close()}
})().catch(err=>{console.error(err);process.exit(1)})
