'use strict';
// Le contenu des quatre écrans vient du moteur Rust (studio::tests::ecrans_synthetiques).
// Seul le transport WebView est simulé. Aucun appel Windows, LDAP ou WAPT.
const goToPage=require('./navigation');
const {chromium}=require('playwright');
const fs=require('node:fs'),path=require('node:path');
const assert=require('node:assert/strict');

function mock(views){
 const callbacks=[];
 const accounts=[
  {id:'tech',user:'DEMO\\assistance',label:'Assistance',default:true,scopes:[]},
  {id:'directory',user:'DEMO\\annuaire',label:'Annuaire',default:false,scopes:['directory']}
 ];
 const hosts=Array.from({length:2844},(_,i)=>{
  const n=i+1,site=['VA','AM','CE','NO'][n%4];
  const name='P990001'+site+'0'+String(Math.floor(n/1000)+1).padStart(2,'0')+String(n%1000).padStart(3,'0');
  return {name,fqdn:name,site,uuid:'00000000-0000-4000-8000-'+String(n).padStart(12,'0'),
   model:n%3===0?'Portable 14':'Station 15',contact:'2026-12-28T07:15:12',os:'Windows 11 Pro',reachable:n%3!==0,
   version:n%14===0?'2.6.0':'2.6.1',status:n%8===0?'ERROR':'OK',audit:n%12===0?'ERROR':'OK'}
 });
 const connection={server:'https://wapt.example.invalid',user:'Démonstration',stamp:'28/12/2026 10:45:00'};
 window.calls=[];
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')callbacks.push(fn)},
  postMessage(v){
   const {action,module,revision,selected,form}=v;
   const reply=(data={})=>setTimeout(()=>callbacks.forEach(fn=>fn({data:{action,data,ok:true}})),12);
   window.calls.push({action,op:v.op,module,revision,selected,form});
   if(action==='Init')return reply({api:true,views:[],pins:[],page:'Parc',local:'PILOTE',target:'',
      style:{theme:'light'},active:'tech',accounts});
   if(action==='Api'&&v.op==='probe')return reply(connection);
   if(action==='Api'&&v.op==='connect')return reply({...connection,hosts,revision:7});
   if(action==='SaveStyle'||action==='Convert'||action==='ApiLogout')return reply();
   if(action==='Studio'){
    const view=views[module+'-'+form.op+(form.op==='preview'&&form.source==='selection'?'-selection':'')]||views[module+'-open'];
    if(!view||view.module!==module)throw new Error('Vue Rust absente pour '+module);
    // Les opérations dont la lecture AD est facultative répondent avec
    // le formulaire initial. Les tests contrôlent la demande exacte.
    return reply(view)
   }
   throw new Error('Commande non prévue '+action)
  }
 }
}

(async()=>{
 const views=JSON.parse(fs.readFileSync(path.join(__dirname,'vues.json'),'utf8'));
 const index=fs.readFileSync(path.join(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 const failures=[];
 try{
  const viewport={width:1550,height:1040};
  const page=await browser.newPage({viewport,locale:'fr-FR'});
  page.setDefaultTimeout(5800);
  page.on('pageerror',err=>{failures.push(err.message);console.error(err.message)});
  await page.addInitScript(mock,views);
  const url='https://waptext.invalid/index.html';
  await page.route('**/*',route=>{
   if(route.request().url()===url)return route.fulfill({contentType:'text/html; charset=utf-8',body:index});
   failures.push('Accès réseau inattendu');return route.abort()
  });
  const click=selector=>page.locator(selector).click();
  const ready=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  const studioCalls=()=>page.evaluate(()=>window.calls.filter(v=>v.action==='Studio'));
  const invoke=async(module,action,form)=>{
   const before=(await studioCalls()).length;
   await action();
   await page.waitForFunction(n=>window.calls.filter(v=>v.action==='Studio').length>n,before);
   await ready();
   const calls=await studioCalls();
   assert.equal(calls.length,before+1,'Une seule requête Studio par geste');
   const last=calls.at(-1);
   assert.equal(last.module,module);
   assert.deepEqual(last.selected,[0,1,2]);
   assert.equal(last.revision,7);
   assert.deepEqual(last.form,form);
   assert.equal(await page.locator('#'+module+' [data-studio]').getAttribute('data-revision'),'7');
  };
  const nav=async id=>{await goToPage(page,id);await ready()};
  const open=id=>invoke(id,()=>nav(id),{op:'open'});
  const theme=async mode=>{
   await page.getByRole('button',{name:'Thème de l’interface',exact:true}).click();
   await click('#wxThemeMenu [data-theme-choice="'+mode+'"]');
   await page.waitForFunction(value=>document.documentElement.dataset.theme===value&&!document.documentElement.classList.contains('wx-switching'),mode);
  };
  const top=()=>page.evaluate(()=>document.getElementById('main').scrollTop=0);
  const shot=async label=>{
   if(!process.env.WX_SCREENS)return;
   await top();await page.waitForTimeout(140);
   fs.mkdirSync(process.env.WX_SCREENS,{recursive:true});
   await page.screenshot({path:path.join(process.env.WX_SCREENS,label+'.png'),animations:'disabled'})
  };
  const layout=async(id,width)=>{
   assert.equal(await page.locator('.page:visible').getAttribute('id'),id);
   const widths=await page.locator('#main, .page:visible, .page:visible [data-studio]').evaluateAll(nodes=>
     nodes.map(el=>[el.id||'studio',el.clientWidth,el.scrollWidth]));
   for(const [name,client,scroll] of widths)assert(client>0&&scroll<=client+1,id+' '+width+' '+name+' '+client+' / '+scroll);
   assert.equal(await page.locator('#'+id+' [data-studio] button:visible').count()>0,true);
  };
  const profile=async id=>{
   const access=page.locator('#'+id+' #accessBar');
   assert(await access.isVisible());
   assert.equal(await access.locator('#accessSelect').inputValue(),'directory');
   assert.match(await access.innerText(),/Compte dédié · Annuaire/);
  };
  await page.goto(url);
  await page.waitForFunction(()=>window.calls.some(c=>c.op==='probe'));await ready();
  await click('#dash-refresh');
  await page.fill('#apiUser','demo');await page.fill('#apiPass','simulation');
  await click('#apiSubmit');await ready();await nav('Postes');
  assert.equal(await page.locator('#machineCount').getAttribute('data-count'),'2844');
  const targets=['P990001AM001001','P990001CE001002','P990001NO001003'];
  await page.fill('#machineQuery',targets.join('|'));
  assert.equal(await page.locator('#machineCount').getAttribute('data-count'),'3');
  for(const name of targets){
   const row=page.locator('#machines tbody tr').filter({hasText:name});
   assert.equal(await row.count(),1);
   await row.locator('input[type=checkbox]').check();
  }
  assert.equal(await page.locator('#machineSelected').getAttribute('data-count'),'3');
  assert.deepEqual(await page.evaluate(()=>window.wxPostes.selected().map(v=>v.name)),targets);

  const modules=['Annuaire','Operations','Analyse','Interventions'];
  const styles=new Map();
  for(const mode of ['light','dark']){
   if(mode==='dark')await theme('dark');
   for(const id of modules){
    await open(id);
    await layout(id,viewport.width);
    const card=page.locator('#'+id+' [data-studio] .card').first();
    const color=await card.evaluate(el=>getComputedStyle(el).color);
    if(mode==='light')styles.set(id,color);
    else assert.notEqual(color,styles.get(id),'Couleur de texte inchangée pour '+id);
    switch(id){
     case 'Annuaire':
      await profile(id);
      assert(await page.isVisible('#Annuaire [data-op=tree]'));
      assert(await page.isVisible('#Annuaire [data-op=archive]'));
      break;
     case 'Operations':
      assert.match(await card.innerText(),/Opérations de cette session/);
      assert.match(await page.locator('#Operations').innerText(),/Aucune intervention/);
      break;
     case 'Analyse':
      assert.equal(await page.locator('#Analyse [data-op=recipe]').count(),9);
      assert.equal(await page.locator('#Analyse table tbody tr').count(),25);
      break;
     case 'Interventions':
      assert.match(await card.innerText(),/Sélection WAPT · 3 sur 2844/);
      assert.equal(await page.inputValue('#Interventions [name=source]'),'selection');
      break;
    }
    if(id==='Annuaire'&&mode==='light')await shot('AdmAnnuaire');
    if(id==='Analyse'&&mode==='dark')await shot('AdmAnalyse');
    for(const width of [780,510]){
     await page.setViewportSize({width,height:820});
     await layout(id,width)
    }
    await page.setViewportSize(viewport);
   }
  }
  await theme('light');
  await open('Annuaire');
  await page.fill('#Annuaire [name=query]','Équipe');
  await page.selectOption('#Annuaire [name=kind]','group');
  await page.selectOption('#Annuaire [name=match]','prefix');
  await page.check('#Annuaire [name=recursive]');
  await invoke('Annuaire',()=>page.press('#Annuaire [name=query]','Enter'),
    {op:'find',kind:'group',query:'Équipe',match:'prefix',recursive:'1'});
  await open('Operations');
  await page.selectOption('#Operations [name=area]','directory');
  await page.selectOption('#Operations [name=status]','pending');
  await invoke('Operations',()=>click('#Operations [data-op=filter]'),{op:'filter',area:'directory',status:'pending'});
  await open('Analyse');
  await page.selectOption('#Analyse [name=source]','selected');
  await page.fill('#Analyse [name=days]','45');
  await invoke('Analyse',()=>click('#Analyse button[data-op=scope]'),{op:'scope',source:'selected',days:'45'});
  await invoke('Analyse',()=>click('#Analyse [data-op=recipe][data-key="4"]'),{op:'recipe',key:'4'});
  await nav('Postes');
  assert.equal(await page.locator('#machineSelected').getAttribute('data-count'),'3');
  await open('Interventions');
  await page.selectOption('#Interventions [name=kind]','P');
  await page.fill('#Interventions [name=site]','AA');await page.fill('#Interventions [name=service]','808');
  await page.check('#Interventions [name=renumber]');
  const pasted='P990001NO001003\nP990001CE001002\nP990001CE001002\nP990001YY170001';
  await page.fill('#Interventions [name=names]',pasted);
  assert.equal(await page.inputValue('#Interventions [name=source]'),'paste');
  await invoke('Interventions',()=>click('#Interventions [data-op=preview]'),{
   op:'preview',source:'paste',names:pasted,mode:'rename',kind:'P',site:'AA',service:'808',start:'001',exclude:'',renumber:'1'
  });
  assert.match(await page.innerText('#Interventions .pe-preview'),/Lot inchangé/i);
  assert.equal(await page.locator('#Interventions table tbody tr:not(.pe-holders)').count(),4);
  assert.match(await page.innerText('#Interventions .pe-preview'),/Doublons de la liste · 2/);
  assert.match(await page.innerText('#Interventions .pe-preview'),/4\s*postes[\s\S]*conflits/);
  assert.equal(await page.locator('#Interventions [data-op=appendPreview]').count(),0,'Un conflit bloque la génération');
  assert.equal(await page.locator('#Interventions [data-op=dropConflicts]').count(),1);
  assert.match(await page.locator('#Interventions .pe-holders').first().innerText(),/Dernier contact[\s\S]*Voir ces fiches dans Postes \(\d+\)/);
  await shot('ApercuPreparation');
  await invoke('Interventions',()=>click('#Interventions .pe-preview [data-op=setup]'),{op:'setup'});
  assert.equal(await page.inputValue('#Interventions [name=names]'),pasted);
  await page.fill('#Interventions [name=names]','');
  await page.selectOption('#Interventions [name=source]','selection');
  await invoke('Interventions',()=>click('#Interventions [data-op=preview]'),{
   op:'preview',source:'selection',names:'',mode:'rename',kind:'P',site:'AA',service:'808',start:'001',exclude:'',renumber:'1'
  });
  assert.match(await page.innerText('#Interventions .pe-preview'),/3\s*postes\s*0\s*conflit/);
  assert.match(await page.innerText('#Interventions thead'),/TYPE\s+SITE\s+SERVICE/i);
  await shot('ApercuSelection');
  await invoke('Interventions',()=>click('#Interventions [data-op=appendPreview]'),{op:'appendPreview'});
  assert.equal(await page.locator('#Interventions table tbody tr').count(),3);
  assert.equal(await page.locator('#Interventions [data-view=Renommer]').count(),3);
  await shot('AdmInterventions');
  await page.setViewportSize({width:510,height:800});await layout('Interventions',510);
  await page.setViewportSize(viewport);
  const recorded=await page.evaluate(()=>window.calls.length);
  const button=page.locator('#Interventions [data-view=Renommer][data-host="1"]');
  assert.equal(await button.getAttribute('data-rename'),'P990001AA808002');
  await button.click();await ready();
  await profile('Renommer');
  assert.equal(await page.inputValue('#target'),targets[1]);
  assert.equal(await page.inputValue('#newName'),'P990001AA808002');
  assert(await page.isDisabled('#rename'));
  assert(await page.isEnabled('#findName'));
  assert.equal(await page.evaluate(()=>window.calls.length),recorded,'Le passage à Renommer ne doit rien exécuter');
  assert.deepEqual(failures,[]);
  console.log('Fusion validée sur les vues Rust. 2 844 postes, quatre écrans, trois largeurs, thèmes clair et sombre, trois fiches et renommage prérempli. Aucun accès au réseau ni modification.');
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exit(1)});

