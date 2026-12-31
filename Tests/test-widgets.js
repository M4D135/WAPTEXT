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
     postMessage({action,op,arg,pins,text,seq}){let data={},ok=true;window.calls.push([action,op,arg]);
      if(action==='Init')data={api:true,views:[],pins:[],page:'Parc',accounts:[],active:'',message:'Données fictives.',target:'',local:'PILOTE'};
      if(action==='SavePins'){window.captured=pins;data={pins:pins.map(p=>({...p,server,user}))}}
      if(action==='Convert'){const parts=text.split('\n');data={seq,count:parts.length,value:parts.join('|')}}
      if(action==='Api'){
       data={server,user,stamp};
       if(op==='connect'||op==='hosts')data={...data,hosts};
       if(op==='report'){
        const [start,end]=arg==='10'?[100,213]:arg==='25'?[135,215]:[0,162];
        const rows=hosts.slice(start,end);
        if(arg==='10')data={...data,columns:['computer_name','host_id','host_status','install_date','last_seen_on','name','version'],
         values:rows.map((h,i)=>[h.name,h.uuid,h.status,'2025-03-10','2026-12-'+String(21+(i*i%15+i%3)%8).padStart(2,'0')+' 10:30:01','Exemple','2.1'])};
        else if(arg==='18')data={...data,columns:['name','total'],values:[['PC-CE-0001',12]]};
        else data={...data,columns:['computer_name','last_seen_on'],values:rows.map((h,i)=>[h.name,'2026-12-'+String(28-(i*i%15+i%3)).padStart(2,'0')+' 10:39:46'])};
       }
       if(['catalog','host','software','updates'].includes(op))data={...data,packages:[{name:'exemple-bureautique',version:'24.0-2',status:'OK'},{name:'exemple-navigateur',version:'2.0-7',status:'OK'}]};
       if(op==='package')data={...data,rows:hosts.map(h=>({name:h.name,version:'24.0-2',package:arg,status:'OK'}))};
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
 const screen=async n=>{if(process.env.WX_SCREENS){await page.waitForTimeout(140);await page.screenshot({path:path.join(process.env.WX_SCREENS,n+'.png')})}};
 const click=async s=>page.locator(s).first().click();
 const nav=async name=>goToPage(page,name);
 const login=async()=>{await click('#dash-refresh');await page.fill('#apiUser','demo');await page.fill('#apiPass','Test-fictif');await click('#apiSubmit');await ready();await page.waitForSelector('.db-grid:visible').catch(async e=>{console.log(await page.evaluate(()=>[window.calls,document.getElementById('apiMsg').textContent,document.getElementById('status').textContent]));throw e})};
 await login();
 const count=async selector=>Number(await page.getAttribute(selector,'data-count'));
 const matched=async n=>assert.equal(await count('.db-count'),n);
 const pin=async (id,type)=>{
  await nav('Requetes');await click('[data-query-op=report]');await page.selectOption('#repSelect',id);
  await click('#q-run');await ready();await click('[data-chart-type='+type+']');
  await click('#q-pin');await click('#pinSave');await ready()
 };
 await pin('24','pie');await pin('10','bar');
 const table='[data-pin-id="24"] .pw-table';
 await page.press(table+' summary','Enter');await page.waitForSelector(table+' tbody tr');
 assert.equal(await page.getAttribute(table+' table','aria-rowcount'),'163');
 await page.fill(table+' input[type=search]','PC-CE-0021');assert.equal(await page.locator(table+' tbody tr').count(),1);
 assert.match(await page.textContent(table+' tbody tr:first-child'),/PC-CE-0021/);
 await page.press(table+' summary','Enter');
 await page.selectOption('#dash-scope','stale');const initial=await count('.db-count');assert(initial>0&&initial<162);
 await click('#pinCheck-24');await matched(162);
 await click('#pinCheck-10');await matched(213);
 assert.equal(await page.inputValue('#dash-scope'),'all');
 const frame=async()=>page.evaluate(()=>{const p=document.querySelector('#pins');p.scrollIntoView({block:'start'})});
 await frame();await screen('Widgets');
 await click('[data-combine=intersection]');await matched(62);
 await click('#dash-group-open');assert.equal(await count('#machineCount'),62);
 assert.equal(await count('#machineSelected'),0);
 await nav('Parc');await matched(62);
 await page.selectOption('#dash-site','Centre');await matched(13);
 await click('#dash-group-open');assert.equal(await count('#machineCount'),13);
 await nav('Parc');await click('#dash-group-resume');await matched(initial);
 assert.equal(await page.inputValue('#dash-scope'),'stale');
 assert.equal(await page.locator('#pinGrid input:checked').count(),0);
 const centre='[data-widget=site] .pa-option:has-text("Centre") input';
 await click(centre);assert(await page.isChecked(centre));await matched(21);
 await click('#pinCheck-24');await matched(1);
 await click('[data-combine=union]');await matched(182);
 await click('.db-group-labels button:has-text("Centre")');await matched(162);assert(!await page.isChecked(centre));
 assert(await page.isHidden('[data-combine=union]'),'Un seul groupe ne se combine pas');
 await click('#dash-group-resume');await matched(initial);
 await click('#pinArrange');await click('[data-pin-id="10"] button[title="Widget précédent"]');await ready();
 assert.equal(await page.locator('[data-pin-id]').first().getAttribute('data-pin-id'),'10');
 await page.selectOption('[data-pin-id="10"] select[aria-label="Largeur du widget"]','wide');await ready();
 await click('[data-pin-id="10"] button:has-text("Modifier")');
 await page.fill('#pinEditSection','Sécurité');await page.press('#pinEditSection','Enter');await ready();
 const saved=await page.evaluate(()=>window.captured);
 assert.equal(saved[0].section,'Sécurité');assert.equal(saved[0].size,'wide');
 await click('#pinUndo');await ready();assert.equal(await page.evaluate(()=>window.captured[0].section),undefined);
 await click('#pinRedo');await ready();assert.equal(await page.evaluate(()=>window.captured[0].section),'Sécurité');
 assert(!JSON.stringify(saved).includes('PC-'));assert(!JSON.stringify(saved).includes('checked'));
 await click('#pinArrange');await click('#pinAdd');
 await page.fill('#widgetSearch','#25');await screen('Catalogue-widgets');await click('[data-add="25"]');await ready();
 assert.equal(await page.evaluate(()=>window.calls.filter(c=>c[1]==='report').length),2);
 await click('#pinCheck-25');await ready();await matched(80);
 assert(await page.isChecked('#pinCheck-25'));
 await click('#pinAdd');await page.fill('#widgetSearch','#18');await click('[data-add="18"]');await ready();
 await click('#pinCheck-18');await ready();
 assert(await page.isDisabled('#pinCheck-18'));assert(!await page.isChecked('#pinCheck-18'));await matched(80);
 await click('#dash-refresh');await ready();assert.equal(await page.locator('#pinGrid input:checked').count(),0);
 // Un rapport reçu après une nouvelle lecture ne peut plus servir de cible.
 await page.evaluate(()=>window.dispatchEvent(new CustomEvent('wxReport',{detail:{id:'24',data:{columns:['computer_name'],values:[['PC-CE-0001']]}}})));
 assert.equal(await page.locator('#pinGrid .pw-table').count(),0);
 for(const width of [780,1050,1440]){
  await page.setViewportSize({width,height:820});
  assert(await page.locator('#main').evaluate(el=>el.scrollWidth<=el.clientWidth+1),'largeur '+width)
 }
 await click('#apiOpen');await click('#apiLogout');await ready();assert.equal(await page.locator('#pinGrid .card').count(),0);
 await login();assert.equal(await page.locator('#pinGrid .card').count(),4);
 assert(await page.isHidden('#pinUndo'));assert(await page.isHidden('#pinRedo'));
 assert.equal(await page.locator('#pinGrid .wx-graph, #pinGrid input:checked').count(),0);
 assert.deepEqual(problems,[]);
 console.log('2 843 postes simulés. 162 + 113, 213 distincts, 62 communs, 13 par site. Filtres restaurés, compteurs, catalogue, organisation et déconnexion vérifiés.')
}finally{await browser.close()}
})().catch(err=>{console.error(err);process.exit(1)})
