'use strict';
const goToPage=require('./navigation');
const {chromium}=require('playwright'),fs=require('fs'),path=require('path'),assert=require('assert').strict;
(async()=>{
const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
try{
 const page=await browser.newPage({viewport:{width:1440,height:1080},locale:'fr-FR'});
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
     postMessage({action,op,arg}){let data={},ok=true;window.calls.push([action,op,arg]);
      if(action==='Init')data={api:true,views:[],pins:[],page:'Parc',accounts:[],active:'',message:'Données fictives.',target:'',local:'PILOTE',connection:{server,windowsUser:user}};
      if(action==='Api'){
       data={server,user,stamp};
       if(op==='connect'||op==='hosts')data={...data,hosts};
       if(op==='probe')data.windowsUser=user;
       if(op==='inventory'){
        const h=hosts.find(item=>item.uuid===arg);
        const first=h.name==='PC-ES-0002',serial=first?'DEMO-ES-0002':'DEMO-OU-0003';
        const inventory='2026-12-28T10:42:00',contact='2026-12-28T10:44:00';
        const model=first?'Portable 14 pouces':'Portable <b>Démo</b> & écran';
        // La fiche générale indique OK. Le dernier relevé est plus récent.
        const tree={
         host_info:{
          os_name:h.os,profiles_users:['DEMO\\Support','DEMO\\Accueil'],
          serial_nr:serial,local_administrators:['DEMO\\Assistance'],
          local_groups:{Utilisateurs:['DEMO\\Accueil'],Administrateurs:['DEMO\\Assistance'],
           'Utilisateurs du Bureau à distance':['DEMO\\Référents']},
          system_productname:model,computer_name:h.name,computer_fqdn:h.fqdn,
          computer_ad_site:h.site,domain_name:'wxdemo.local',os_architecture:'x64',updated_on:inventory
         },
         host_metrics:{physical_memory:17179869184,last_bootup_time:'2026-12-24T08:30:00',
          local_drives:{C:{Size:549755813888,FreeSpace:193273528320,DriveType:3,FileSystem:'NTFS'}}},
         host_networking:{connected_ips:[h.ip],gateways:['192.0.2.254'],dns_servers:['192.0.2.53']},
         wapt:{wapt_version:'2.6.1',wapt_version_full:'2.6.1.17765',waptservice_port:8088,reachable:!first,
          host_status:'OK',last_seen_on:contact,last_inventory_on:inventory,last_operation_on:inventory,
          running_tasks_count:0,errors_count:0,upgrades_count:0,pending_install_count:first?3:1,pending_remove_count:0}
        };
        data={...data,tree,uuid:arg,inventory,contact,text:[h.name,h.os,model,serial,'16 Gio de mémoire'].join('\n')}
       }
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
 const login=async()=>{await click('#dash-refresh');assert(await page.isHidden('#apiPass'));await click('#apiSubmit');await ready();await page.waitForSelector('.db-grid:visible').catch(async e=>{console.log(await page.evaluate(()=>[window.calls,document.getElementById('apiMsg').textContent,document.getElementById('status').textContent]));throw e})};
 await login();
 // Aucun Windows interrogé. La WebView n’a accès qu’à l'inventaire simulé.
 const first='pc-es-0002.wxdemo.local',second='pc-ou-0003.wxdemo.local';
 const uuid=i=>'00000000-0000-4000-8000-'+String(i).padStart(12,'0');
 const width=async (w,...ids)=>{
  await page.setViewportSize({width:w,height:w>1000?1080:850});
  const oversized=await page.evaluate(keys=>keys.filter(key=>{
   const n=document.querySelector(key),r=n.getBoundingClientRect();
   return r.left<0||r.right>innerWidth+1||n.scrollWidth>n.clientWidth+1
  }),['html','#main',...ids]);
  assert.deepEqual(oversized,[],'Débordement horizontal à '+w+' px')
 };
 const read=async n=>{
  await page.waitForFunction(count=>window.calls.filter(v=>v[1]==='inventory').length>=count,n);
  await ready()
 };
 await page.fill('#target',first);await nav('Inventaire');await read(1);
 assert.match(await page.textContent('#hostIds'),new RegExp(first));
 assert.equal(await page.locator('#ivTree .iv-group').count(),4);
 assert.match(await page.textContent('#hostFacts'),/Hors ligne/);
 assert.match(await page.textContent('#ivMetrics'),/16 Gio/);
 assert(await page.isVisible('#ivTree'));assert(await page.isHidden('#inventory'));
 await click('#ivExpand');
 assert.equal(await page.locator('#ivTree details:not([open])').count(),0);
 const visible=async()=>page.innerText('#ivTree');
 assert.match(await visible(),/512 Gio/);assert.match(await visible(),/192\.0\.2\.53/);
 assert.match(await visible(),/Référents/);
 await width(1440,'#ivPanel','#ivTree','#ivTop');
 await screen('Inventaire');
 await click('#ivFold');
 assert.equal(await page.locator('#ivTree details[open]').count(),0);
 assert(!(await page.getByText('DEMO-ES-0002',{exact:true}).last().isVisible()));
 await click('#ivTree summary');
 assert.equal(await page.locator('#ivTree details[open]').count(),1);
 assert.match(await visible(),/DEMO-ES-0002/);
 // Tous les termes doivent correspondre sur le chemin ou la valeur, sans accents.
 await page.fill('#ivSearch','LOCAL_GROUPS bureau referents');
 assert.equal(await page.locator('#ivTree .iv-value').count(),1);
 assert.equal(await page.textContent('#ivTree .iv-value'),'DEMO\\Référents');
 assert.doesNotMatch(await page.textContent('#ivTree'),/serial_nr|local_administrators|host_metrics/);
 await page.fill('#ivSearch','absent-de-toutes-les-fiches');
 assert(await page.isVisible('#ivTree .iv-none'));
 await page.fill('#ivSearch','');
 assert.equal(await page.locator('#ivTree .iv-group').count(),4);
 assert.equal(await page.locator('#ivTree details[open]').count(),1);
 await click('#ivSummary');
 assert(await page.isHidden('#ivTree'));assert(await page.isHidden('#ivTools'));
 assert(await page.isVisible('#inventory'));assert.match(await page.innerText('#inventory'),/DEMO-ES-0002/);
 await click('#ivProperties');await click('#ivExpand');
 await width(780,'#ivPanel','#ivTools','#ivTree','#ivTop');
 await nav('Cache');
 assert(await page.isVisible('#Cache #ivActivityRead'));
 await click('#ivActivityRead');await read(2);
 assert.match(await page.textContent('#ivActivity'),/Hors ligne/);
 assert.doesNotMatch(await page.textContent('#ivActivity'),/Joignable/);
 assert.equal(await page.locator('#ivActivity .iv-key').filter({hasText:'À installer'}).locator('strong').innerText(),'3');
 await width(780,'#ivActivity','#accessBar');
 await page.fill('#target',second);
 assert.equal(await page.textContent('#inventory'),'');
 assert.equal(await page.textContent('#ivTree'),'');
 assert(await page.isHidden('#ivPanel'));assert(await page.isDisabled('#copyInventory'));
 assert.doesNotMatch(await page.textContent('#ivActivity'),/PC-ES-0002|Hors ligne|À installer/);
 assert.match(await page.textContent('#ivActivity'),/PC-OU-0003/);
 await nav('Inventaire');await read(3);
 assert.doesNotMatch(await page.textContent('#Inventaire'),/DEMO-ES-0002/);
 assert.match(await page.textContent('#ivTree'),/Portable <b>Démo<\/b> & écran/);
 await click('#ivSummary');
 assert.match(await page.innerText('#inventory'),/Portable <b>Démo<\/b> & écran/);
 assert.equal(await page.locator('#ivTree b,#ivMetrics b,#inventory b').count(),0);
 await width(1440,'#ivPanel','#ivTop');
 await nav('Service');await click('#accessLogin');
 assert(await page.isVisible('#accessDialog'));
 assert.equal(await page.inputValue('#accessUser'),'');
 assert.equal(await page.inputValue('#accessPassword'),'');
 assert(!(await page.isChecked('#accessRemember')));
 await screen('Acces');await page.keyboard.press('Escape');
 assert.deepEqual(await page.evaluate(()=>window.calls.map(([action,op,arg])=>[action,op||'',arg||''])),[
  ['Init','',''],['Api','probe',''],['Api','connect',''],
  ['Api','inventory',uuid(1)],['Api','inventory',uuid(1)],['Api','inventory',uuid(2)]
 ],'Aucune commande Windows, aucun appel supplémentaire');
 assert.deepEqual(problems,[]);
 console.log('Inventaire WAPT simulé. Arbre et synthèse, filtrage multi-termes, échappement, actualisation, changement de poste, 780 et 1440 px, aucune commande Windows.')
}finally{await browser.close()}
})().catch(err=>{console.error(err);process.exit(1)})
