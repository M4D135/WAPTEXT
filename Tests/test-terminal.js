'use strict';
// WebView réelle, transport natif simulé. Le parseur et le périmètre des
// commandes sont couverts séparément par les tests du moteur Rust.
const goToPage=require('./navigation');
const {chromium}=require('playwright');
const fs=require('node:fs'),path=require('node:path');
const assert=require('node:assert/strict');

function bridge(commands){
 const release='3.5-32';
 const handlers=[];
 const owner={server:'https://wapt.example.invalid',user:'Démo',stamp:'28/12/2026 10:45:00'};
 const hosts=Array.from({length:2843},(_,i)=>{
  const name='PC-'+String(i+1).padStart(4,'0'),site=['VA','NO','CE','AM'][i%4];
  return {name,fqdn:name.toLowerCase()+'.example.invalid',site,businessSite:site,user:'Utilisateur '+(i+1),
   uuid:'00000000-0000-4000-8000-'+String(i+1).padStart(12,'0'),
   version:i%19?'2.6.1':'2.6.0',os:'Windows 11 Pro',contact:'2026-12-28T10:00:00',
   reachable:i%4!==1,status:i%23?'OK':'ERROR',audit:'OK'};
 });
 const find=commands.find(c=>c.name==='hosts.find');
 const inert='<img src="https://invalid.invalid/test" onerror="window.injection=1">';
 // Champs annoncés par le moteur. Une valeur propre à un poste ne se propose pas.
 const fields=[['name','name',false],['uuid','uuid',false],['site','businessSite',true],['service','serviceCode',true],
  ['os','os',true],['status','status',true],['contact','contact',false]].map(([name,key,values])=>({name,key,values}));
 fields.splice(6,0,{name:'online',choices:['Joignable','Hors ligne']});
 // Historique gardé par Windows. Il survit à la déconnexion, pas à la case décochée.
 window.kept=null;window.calls=[];
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')handlers.push(fn)},
  postMessage(v){
   const {action,line,op,arg,revision,rid,auto}=v;
   window.calls.push({action,line,op,arg,revision,auto});
   const respond=(data={},error='')=>setTimeout(()=>handlers.forEach(fn=>fn({
    data:{action,ok:!error,data,error,rid}
   })),18);
   if(action==='ConsoleHistory'){
    if(window.refuse)return respond({},'Le dossier des données locales est refusé.');
    if(op==='on')window.kept=window.kept||[];
    if(op==='off')window.kept=null;
    if(op==='clear'&&window.kept)window.kept=[];
    return respond({on:!!window.kept,lines:window.kept});
   }
   if(action==='Init')return respond({api:true,views:[],pins:[],page:'Parc',local:'PILOTE',
    accounts:[],active:'',target:'',style:{theme:'light'}});
   if(action==='Api'&&op==='probe')return respond(owner);
   if(action==='Api'&&['connect','hosts'].includes(op))return respond({...owner,hosts,revision:7});
   if(action==='Api'&&op==='report'&&arg==='24')return respond({...owner,
    columns:['computer_name','host_id'],values:hosts.slice(4,7).map(h=>[h.name,h.uuid])});
   if(['ApiLogout','SaveStyle','Convert'].includes(action))return respond();
   if(action!=='Console')throw Error('Action inattendue '+action+' '+op);
   if(window.kept&&!auto)window.kept.push(line);
   const answer=(output,rev=7)=>respond({commands,fields,outputs:[output],revision:rev,...window.unkept});
   const text=(name,text,more)=>answer({name,text,kind:'text',...more});
   switch(line){
    case 'help':return text('help','Aide WAPTEXT · '+commands.length+' commandes disponibles');
    case 'help hosts.find':return text('help',find.usage+' · '+find.summary);
    case 'version':return text('version','WAPTEXT '+release);
    case 'hosts.find("name","P*");':return text('hosts.find','PC-0001  ·  VA  ·  Windows 11 Pro');
    case 'hosts.find("os","*");':return answer({name:'hosts.find',kind:'text',count:2843,total:2843,
      rows:hosts.slice(0,50).map((h,i)=>({name:h.name,site:h.businessSite,status:i%9?h.status:inert,online:h.reachable,contact:h.contact,uuid:h.uuid,town:''})),
      text:['2843 / 2843 fiches',...hosts.slice(0,50).map(h=>h.name),'Aperçu de 50 fiches. Utilisez hosts.filter.'].join('\n')});
    case 'fields.empty':{
     // Tel que commands/parc.rs le rend.
     const rows=['name','fqdn','uuid','site','ad','origin','issue','ou','service','agent'].map((field,i)=>({field,missing:i*7,total:2843})).concat({field:'town',missing:null,total:2843});
     return text('fields.empty',['2843 / 2843 fiches',...rows.map(r=>r.field+(r.missing===null?' absent du relevé':' '+r.missing+' vides'))].join('\n'),{rows})
    }
    case 'hosts.count':return text('hosts.count','2 843 postes dans le relevé WAPT');
    case 'hosts.find("test");':return text('hosts.find',inert);
    case 'hosts.filter("site", "VA");':return answer({name:'hosts.filter',kind:'filter',text:'Site VA',
      indices:hosts.flatMap((h,i)=>h.site==='VA'?[i]:[])});
    case 'hosts.filter("site", "CE");':return answer({name:'hosts.filter',kind:'filter',text:'Ancien relevé',indices:[0]},6);
    case 'open("Postes");':return answer({name:'open',kind:'open',text:'Postes',page:'Postes'});
    case 'report("24");':return answer({name:'report',kind:'report',text:'Rapport 24',arg:'24'});
    case 'clear':return answer({name:'clear',kind:'clear',text:''});
    case 'inconnue':return respond({},'Commande refusée · '+inert);
    default:throw Error('Commande non prévue par la simulation')
   }
  }
 };
}

(async()=>{
 const html=fs.readFileSync(path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 const failures=[];
 try{
  const page=await browser.newPage({viewport:{width:1460,height:940},locale:'fr-FR'});
  page.setDefaultTimeout(5200);
  page.on('pageerror',err=>{failures.push(err.message);console.error(err.message)});
  const registry=JSON.parse(fs.readFileSync(path.join(__dirname,'commandes.json'),'utf8'));
  await page.addInitScript(bridge,registry);
  const url='https://waptext.invalid/index.html';
  await page.route('**/*',r=>{
   if(r.request().url()===url)return r.fulfill({contentType:'text/html; charset=utf-8',body:html});
   failures.push('Accès réseau inattendu');return r.abort()
  });
  const click=q=>page.locator(q).click();
  const ready=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  const term=page.locator('#consoleLine'),log=page.locator('#consoleOutput');
  const current=()=>page.locator('.page:visible').getAttribute('id');
  const calls=()=>page.evaluate(()=>window.calls.filter(v=>v.action==='Console'));
  const check=async(line,fn)=>{
   const n=(await calls()).length;
   await fn();
   await page.waitForFunction(n=>window.calls.filter(v=>v.action==='Console').length>n,n);
   await ready();
   const sent=await calls();
   assert.equal(sent.length,n+1,'Une seule requête Console attendue');
   assert.equal(sent.at(-1).line,line);
   return sent.at(-1);
  };
  const submit=async(line,mouse=false)=>{
   await term.fill(line);return check(line,()=>mouse?click('#consoleRun'):term.press('Enter'));
  };
  const login=async()=>{
   await click('#dash-refresh');await page.fill('#apiUser','demo');await page.fill('#apiPass','Test-fictif');
   await click('#apiSubmit');await ready();await page.waitForSelector('.db-grid:visible')
  };
  const shot=async label=>{
   if(!process.env.WX_SCREENS)return;
   fs.mkdirSync(process.env.WX_SCREENS,{recursive:true});
   await page.screenshot({path:path.join(process.env.WX_SCREENS,label+'.png'),animations:'disabled'})
  };
  const noInjection=async()=>{
   assert.equal(await page.locator('#Console img').count(),0);
   assert.equal(await page.evaluate(()=>window.injection),undefined);
   assert.deepEqual(failures,[])
  };
  await page.goto(url);await page.waitForFunction(()=>window.calls.some(c=>c.op==='probe'));await ready();
  await login();assert.equal((await calls()).length,0);
  await check('help',()=>page.keyboard.press('F12'));
  assert.equal(await current(),'Console');
  assert.match(await log.innerText(),/Aide WAPTEXT/);
  assert.equal(await page.locator('#consoleCatalog [data-command]').count(),registry.length);
  assert(await term.evaluate(el=>document.activeElement===el));
  const helpButton='#consoleCatalog [data-command="hosts.find"]';
  await check('help hosts.find',()=>click(helpButton));
  assert.match(await page.innerText('#consoleUsage'),/hosts\.find/);
  const n=(await calls()).length;
  await click('#consoleExample');
  const example='hosts.find("name","P*");';
  assert.equal(await term.inputValue(),example);
  assert.equal((await calls()).length,n,'L’insertion ne doit rien exécuter');
  await check(example,()=>term.press('Enter'));
  assert.match(await log.innerText(),/PC-0001  ·  VA/);
  await submit('hosts.count',true);
  assert.match(await log.innerText(),/2 843 postes/);
  await shot('Console');

  await term.press('ArrowUp');assert.equal(await term.inputValue(),'hosts.count');
  await term.press('ArrowUp');assert.equal(await term.inputValue(),example);
  await term.press('ArrowDown');assert.equal(await term.inputValue(),'hosts.count');
  await term.press('ArrowDown');assert.equal(await term.inputValue(),'');
  await term.fill('hosts.fin');await term.press('Tab');
  assert.match(await term.inputValue(),/^hosts\.find/);
  await term.press('Escape');assert.equal(await term.inputValue(),'');
  // Une longue réponse se trie et se filtre. Sa première et sa dernière phrase restent, le code HTML reste du texte.
  await submit('hosts.find("os","*");');
  const grid=log.locator('.term-table');
  assert.deepEqual((await grid.locator('th .tw-sort').allInnerTexts()),['Poste','Site','État','Dernier contact']);
  assert.match(await log.innerText(),/2843 \/ 2843 fiches[\s\S]*Aperçu de 50 fiches/);
  assert.equal(await grid.locator('tbody tr').count(),50);
  await grid.locator('input[type=search]').fill('PC-004');assert.equal(await grid.locator('tbody tr').count(),10);
  await grid.locator('.tw-sort').first().click();await grid.locator('.tw-sort').first().click();
  assert.equal(await grid.locator('tbody td').first().innerText(),'PC-0049');
  await noInjection();await shot('console-tableau');
  // Les champs vides gardent leur nom et leur nombre. Un champ absent de tout le relevé reste inconnu, jamais à zéro.
  await submit('fields.empty');
  const blanks=log.locator('.term-table').last();
  assert.deepEqual(await blanks.locator('th .tw-sort').allInnerTexts(),['Champ','Vides','Fiches examinées']);
  const line=async name=>(await blanks.locator('tbody tr').filter({has:page.getByText(name,{exact:true})}).locator('td').allInnerTexts()).slice(0,2);
  assert.deepEqual(await line('name'),['name','0']);
  assert.deepEqual(await line('town'),['town','Absent du relevé']);
  assert.equal(await current(),'Console');
  // Tab propose ensuite un champ, une valeur du relevé ou un choix de la syntaxe.
  const tab=async(typed,...values)=>{
   await term.fill(typed);
   for(const value of values){await term.press('Tab');assert.equal(await term.inputValue(),value)}
  };
  const offer=page.locator('#consoleOffer');
  await tab('hosts.stats s','hosts.stats site','hosts.stats service','hosts.stats status','hosts.stats site');
  assert.equal(await offer.innerText(),'Champs · site · puis service, status (1 sur 3)');
  await tab('hosts.stats status site ','hosts.stats status site CE','hosts.stats status site NO');
  assert.match(await offer.innerText(),/^Valeurs de site · NO · puis VA, AM/);
  await tab('hosts.find("si','hosts.find("site"');
  await tab('hosts.find("site","v','hosts.find("site","VA"');
  await tab('hosts.count online hor','hosts.count online "Hors ligne"');
  await tab('let s="VA"; hosts.count("os",','let s="VA"; hosts.count("os","Windows 11 Pro"');
  await tab('waves.plan 5 50 g','waves.plan 5 50 group');
  await tab('hosts.duplicates f','hosts.duplicates fqdn');
  await tab('help hosts.sh','help hosts.show');
  assert.match(await page.innerText('#consoleUsage'),/hosts\.show/);
  await tab('open Post','open Postes');
  // Ni nom, ni UUID, ni date : une valeur propre à un poste ne se propose jamais.
  for(const typed of ['hosts.find name PC','hosts.find uuid 0','hosts.count contact 2']){
   await term.fill(typed);await term.press('Tab');
   assert.equal(await term.inputValue(),typed);assert.equal(await offer.innerText(),'');
   await term.focus()
  }
  await tab('hosts.stats s','hosts.stats site');await term.press('Backspace');
  assert.equal(await offer.innerText(),'','La proposition disparaît dès la saisie');
  await term.press('Escape');
  await term.press('Escape');assert.equal(await current(),'Parc');
  await page.keyboard.press('Control+Backquote');await ready();assert.equal(await current(),'Console');
  await submit('hosts.find("test");');
  assert.match(await log.innerText(),/<img src=/);await noInjection();
  await submit('inconnue');assert.match(await log.innerText(),/Commande refusée/);await noInjection();
  await term.press('ArrowUp');assert.equal(await term.inputValue(),'hosts.find("test");');
  const before=(await calls()).length;
  for(const field of ['password','token']){
   const raw=field+'=EXEMPLE_CONFIDENTIEL';
   await term.fill(raw);await term.press('Enter');await ready();
   assert.equal((await calls()).length,before,'La saisie doit être écartée avant transport');
   assert(!(await log.textContent()).includes('EXEMPLE_CONFIDENTIEL'));
   await term.fill('');await term.press('ArrowUp');
   assert(!(await term.inputValue()).includes('EXEMPLE_CONFIDENTIEL'))
  }
  await term.fill('');await term.press('Control+l');
  assert(!(await log.innerText()).includes('PC-0001'));
  await term.press('ArrowUp');assert.equal(await term.inputValue(),'');
  await submit('version');await click('#consoleClear');
  assert(!(await log.innerText()).includes('WAPTEXT 3.5-32'));
  await submit('version');await submit('clear');
  assert(!(await log.innerText()).includes('WAPTEXT 3.5-32'));
  await submit('open("Postes");');assert.equal(await current(),'Postes');
  await goToPage(page,'Console');await ready();
  // Garder l’historique est un choix : la case part décochée et rien n’est écrit avant.
  const keep=page.locator('#consoleKeep'),history=()=>page.evaluate(()=>window.calls.filter(c=>c.action==='ConsoleHistory').map(c=>c.op));
  assert.deepEqual(await history(),['read']);assert.equal(await keep.isChecked(),false);
  await submit('version');assert.equal(await page.evaluate(()=>window.kept),null);
  await keep.check();await page.waitForFunction(()=>Array.isArray(window.kept));
  await submit('hosts.count');await submit('version');
  assert.deepEqual(await page.evaluate(()=>window.kept),['hosts.count','version']);
  await page.evaluate(()=>{window.unkept={history:'Historique non gardé. Disque plein.'}});
  await submit('hosts.count');
  assert.match(await log.innerText(),/Historique non gardé\. Disque plein\./);
  await page.evaluate(()=>{window.unkept={};window.kept=['hosts.count','version']});
  await submit('hosts.filter("site", "CE");');assert.equal(await current(),'Console','Un relevé périmé ne peut filtrer Postes');
  await submit('hosts.filter("site", "VA");');assert.equal(await current(),'Postes');
  assert.equal(await page.getAttribute('#machineCount','data-count'),'711');
  assert.equal(await page.getAttribute('#machineSelected','data-count'),'0');
  await page.keyboard.press('F12');await ready();
  await submit('report("24");');
  assert.equal(await current(),'Requetes');
  assert.equal(await page.inputValue('#q-argument'),'24');
  assert.equal(await page.evaluate(()=>window.calls.filter(c=>c.op==='report').length),0);
  await click('#q-run');await ready();await page.waitForSelector('#q-rows tr');
  assert.equal(await page.locator('#q-rows tr').count(),3);
  assert.equal(await page.evaluate(()=>window.calls.filter(c=>c.op==='report'&&c.arg==='24').length),1);

  await page.keyboard.press('F12');await ready();
  await submit(example);
  for(const width of [780,1280]){
   await page.setViewportSize({width,height:820});
   assert(await page.locator('#main').evaluate(el=>el.scrollWidth<=el.clientWidth+1),'Débordement horizontal '+width)
  }
  await goToPage(page,'Parc');await click('#apiOpen');await click('#apiLogout');await ready();
  assert(!(await log.textContent()).includes('PC-0001'));
  assert.equal(await page.locator('#consoleKeepBox').isVisible(),false,'Sans session, aucun compte à qui rattacher un historique');
  await login();await check('help',()=>goToPage(page,'Console'));
  assert(!(await log.textContent()).includes('PC-0001'));
  // Le compte retrouve ses commandes gardées, jamais les résultats.
  await page.waitForFunction(()=>document.getElementById('consoleKeep').checked);
  for(const line of await page.evaluate(()=>window.kept.slice(-2).reverse())){
   await term.press('ArrowUp');assert.equal(await term.inputValue(),line)
  }
  await term.press('Control+l');await page.waitForFunction(()=>window.kept.length===0);
  await term.press('ArrowUp');assert.equal(await term.inputValue(),'');
  await page.evaluate(()=>{window.refuse=true});await keep.click();
  await page.waitForFunction(()=>/dossier des données locales est refusé/.test(document.getElementById('consoleOutput').innerText));
  assert.equal(await keep.isChecked(),true,'Un effacement refusé laisse le fichier : la case reste cochée');
  await page.evaluate(()=>{window.refuse=false});
  await keep.uncheck();await page.waitForFunction(()=>window.kept===null);
  await page.evaluate(()=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['consoleHistory']}})));
  assert.equal(await page.locator('#consoleKeepBox').isVisible(),false);
  await noInjection();
  console.log('Console WebView simulée. Aide, insertion, F12, raccourcis, propositions de Tab, historique gardé, erreurs, filtrage, rapport et déconnexion vérifiés hors ligne.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});

