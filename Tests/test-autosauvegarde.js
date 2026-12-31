'use strict';
// Vérifie la sauvegarde directe en mode portable (WAPTEXT-Master.json),
// la mise en file des écritures d’apparence et le retour arrière complet en cas d’erreur.
const goToPage=require('./navigation');
const {chromium}=require('playwright');
const fs=require('node:fs'),path=require('node:path');
const assert=require('node:assert/strict');

function mock(){
 const callbacks=[];
 const server='https://wapt.example.invalid';
 let user='DEMO\\operateur';
 const hosts=Array.from({length:12},(_,i)=>({
  name:'WX-'+String(i+1).padStart(3,'0'),fqdn:'WX-'+String(i+1).padStart(3,'0')+'.example.invalid',
  site:i%2?'AB':'AA',uuid:'00000000-0000-4000-8000-'+String(i+1).padStart(12,'0'),
  status:i%3===0?'ERROR':'OK',audit:'OK',version:'2.6.1',reachable:true,
  contact:'2026-12-28T09:00:00',inventory:'2026-12-28T08:30:00',model:'Portable 14',os:'Windows 11 Pro'
 }));
 window.failNext={style:false,views:false,pins:false};
 window.saved={style:{theme:'light',pane:'none'},views:[],pins:[]};
 window.calls=[];
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')callbacks.push(fn)},
  postMessage(v){
   const {action,rid}=v;
   window.calls.push(structuredClone(v));
   const emit=(ok,payload)=>setTimeout(()=>callbacks.forEach(fn=>fn({
    data:ok?{action,rid,ok:true,data:payload}:{action,rid,ok:false,error:payload}
   })),12);
   if(action==='Init'){
    return emit(true,{
     api:true,portableSave:true,views:[],pins:[],
     portablePins:[{id:'hosts-1',title:'Inventaire · État',size:'normal',config:{type:'bar',metric:'count',period:'value',value:'',group:'État',limit:10}}],
     page:'Parc',local:'PORTABLE',target:'',style:{theme:'light',pane:'none'},active:'',accounts:[],
     ...(window.refused?{masterRefused:window.refused}:{})
    });
   }
   if(action==='Api'&&v.op==='probe')return emit(true,{server,user,stamp:'28/12/2026 11:00:00'});
   if(action==='Api'&&v.op==='connect'){
    user='DEMO\\'+v.user;
    return emit(true,{server,user,stamp:'28/12/2026 11:00:05',hosts,revision:3});
   }
   if(action==='SaveStyle'){
    if(window.failNext.style){window.failNext.style=false;return emit(false,'Support en lecture seule.')}
    window.saved.style={...window.saved.style,...v.style};
    return emit(true,{style:window.saved.style});
   }
   if(action==='SaveViews'){
    if(window.failNext.views){window.failNext.views=false;return emit(false,'Support en lecture seule.')}
    // Un filtre du Tableau de bord s’enregistre comme une vue de Postes.
    if(v.postes){
     const kept=window.saved.hostViews||{list:[],last:'',taken:[]},news=v.postes.adopt||v.postes.put||[];
     window.saved.hostViews={list:[...kept.list,...news],last:'',taken:[...kept.taken,...v.postes.adopt||[]]};
     return emit(true,{hostViews:window.saved.hostViews,message:'Vue enregistrée dans votre profil Windows.'})
    }
    window.saved.views=(v.views||[]).map(x=>({...x,title:x.scope==='error'?'En erreur':'Tous',query:'',site:''}));
    return emit(true,{views:window.saved.views,message:'Filtres enregistrés dans WAPTEXT-Master.json.'});
   }
   if(action==='SavePins'){
    if(window.failNext.pins){window.failNext.pins=false;return emit(false,'Support en lecture seule.')}
    window.saved.pins=structuredClone(v.pins||[]);
    return emit(true,{pins:window.saved.pins.map(p=>({...p,server,user})),portablePins:window.saved.pins,message:'Widgets enregistrés dans WAPTEXT-Master.json.'});
   }
   if(action==='Studio'&&v.module==='Pack'){
    if(v.form?.op==='applyPortable'){
     window.saved.style={theme:'dark',pane:'charts'};
     window.saved.views=[{title:'Hors ligne',scope:'offline',days:30,status:'',version:'',query:'',site:''}];
     return emit(true,{
      module:'Pack',revision:3,message:'WAPTEXT-Master.json mis à jour à côté de WAPTEXT.exe.',
      html:'<section class="card"><h2>Configuration en un seul fichier</h2><p>Enregistré.</p><button class="gradient" data-op="applyPortable">Enregistrer dans ce dossier portable</button></section>',
      prefs:{style:window.saved.style,views:window.saved.views,pins:[],portablePins:window.saved.pins,portableSave:true}
     });
    }
    return emit(true,{
     module:'Pack',revision:3,
     html:'<section class="card"><h2>Configuration en un seul fichier</h2><form><button class="gradient" data-op="applyPortable">Enregistrer dans ce dossier portable</button></form></section>'
    });
   }
   if(action==='Studio'&&v.module==='Reglages'){
    const data={module:'Reglages',revision:3,html:'<section class="card"><form><button data-op="apply">Appliquer les réglages</button></form></section>'};
    if(v.form?.op==='apply'){
     // Une fermeture voulue porte sa liste de graphiques. Sans elle, rien n’a été choisi et ils s’ouvrent.
     window.saved={style:{theme:'light',pane:'none',charts:[{id:'status',type:'ring'}]},views:[],pins:[]};
     data.prefs={style:window.saved.style,views:[],pins:[],portablePins:[],portableSave:true};
    }
    return emit(true,data);
   }
   return emit(true,{});
  }
 };
}

(async()=>{
 const index=fs.readFileSync(path.join(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 const failures=[];
 try{
  const page=await browser.newPage({viewport:{width:1280,height:860},locale:'fr-FR'});
  page.setDefaultTimeout(6000);
  page.on('pageerror',err=>failures.push(err.message));
  await page.addInitScript(mock);
  const url='https://waptext.invalid/index.html';
  await page.route('**/*',route=>{
   if(route.request().url()===url)return route.fulfill({contentType:'text/html; charset=utf-8',body:index});
   failures.push('Requête externe '+route.request().url());return route.abort()
  });
  const ready=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  await page.goto(url);
  await page.waitForFunction(()=>window.calls.some(c=>c.op==='probe'));
  await ready();
  assert.equal(await page.evaluate(()=>window.wxPortableSave),true);

  // 1. Changement de thème accepté, puis refusé avec retour arrière automatique.
  const setTheme=async mode=>{
   await page.getByRole('button',{name:'Thème de l’interface',exact:true}).click();
   await page.locator('#wxThemeMenu [data-theme-choice="'+mode+'"]').click();
  };
  await setTheme('dark');
  await page.waitForFunction(()=>window.saved.style.theme==='dark'&&document.documentElement.dataset.theme==='dark');
  await page.evaluate(()=>{window.failNext.style=true});
  await setTheme('light');
  await page.waitForFunction(()=>document.documentElement.dataset.theme==='dark');
  assert.equal(await page.evaluate(()=>window.saved.style.theme),'dark');

  // 2. Connexion simulée, sauvegarde de filtre refusée puis acceptée avec titre normalisé.
  const login=async user=>{
   await page.locator('#dash-refresh').click();
   await page.fill('#apiUser',user);await page.fill('#apiPass','simulation');
   await page.locator('#apiSubmit').click();await ready();
  };
  await login('operateur');
  // Un fichier refusé ne referme plus la vue consultée. Le thème reste transactionnel.
  for(const name of ['priority','changes','charts']){
   await page.evaluate(()=>window.failNext.style=true);
   await page.locator('#pa-'+name).click();
   await page.waitForFunction(()=>!window.failNext.style&&!document.getElementById('pa-retry').hidden&&document.getElementById('status').textContent.includes('cette session'));
   assert.equal(await page.locator('#pa-'+name).getAttribute('aria-pressed'),'true');
   assert(await page.isVisible('#dashboard .pa-panel'));
   assert.notEqual(await page.evaluate(()=>window.saved.style.pane),name);
  }
  await page.locator('#pa-retry').click();
  await page.waitForFunction(()=>window.saved.style.pane==='charts'&&document.getElementById('pa-retry').hidden);
  await page.locator('#pa-charts').click();
  await page.waitForFunction(()=>window.saved.style.pane==='none');

  await page.selectOption('#dash-scope','error');
  await page.locator('#dashboard').getByRole('button',{name:'Mémoriser',exact:true}).click();
  await page.fill('#dash-title','Temporaire');
  await page.evaluate(()=>{window.failNext.views=true});
  await page.locator('#dashboard .db-create').getByRole('button',{name:'Enregistrer',exact:true}).click();
  await page.waitForFunction(()=>document.querySelector('#dashboard .db-create small[role="status"]')?.textContent.toLowerCase().includes('lecture seule'));
  assert.equal(await page.evaluate(()=>wxVues.list().some(v=>v.name==='Temporaire')),false);
  await page.locator('#dashboard .db-create').getByRole('button',{name:'Enregistrer',exact:true}).click();
  await page.waitForFunction(()=>wxVues.list().some(v=>v.name==='Temporaire'));
  assert.equal(await page.locator('#dashboard .db-view').count(),0);

  // 3. Widgets portables : refus avec conservation de la largeur, puis acceptation.
  await page.locator('#pinArrange').click();
  const widthSelect=page.locator('#pinGrid select[aria-label="Largeur du widget"]').first();
  assert.equal(await widthSelect.inputValue(),'normal');
  await page.evaluate(()=>{window.failNext.pins=true});
  await widthSelect.selectOption('wide');
  await ready();
  assert.equal(await widthSelect.inputValue(),'normal');
  await widthSelect.selectOption('wide');
  await page.waitForFunction(()=>window.saved.pins[0]?.size==='wide');
  await ready();
  assert.equal(await widthSelect.inputValue(),'wide');
  assert.equal(await page.locator('#pinUndo').isVisible(),true);
  await page.locator('#apiOpen').click();await page.locator('#apiLogout').click();await ready();
  assert.equal(await page.locator('#pinGrid .card').count(),0);
  await login('second');
  assert.equal(await page.evaluate(()=>window.wxSource.current().user),'DEMO\\second');
  const widget=page.locator('#pinGrid [data-pin-id="hosts-1"]');
  assert.equal(await widget.getAttribute('data-size'),'wide');
  assert.equal(await page.locator('#pinUndo').isHidden(),true);

  // 4. Application directe dans Configuration portable : synchronisation immédiate de la session.
  await setTheme('light');
  await page.waitForFunction(()=>window.saved.style.theme==='light'&&document.documentElement.dataset.theme==='light');
  const writes=()=>page.evaluate(()=>window.calls.filter(c=>['SaveStyle','SaveViews','SavePins'].includes(c.action)).length);
  const before=await writes();
  await goToPage(page,'Pack');await ready();
  await page.locator('#Pack [data-op=applyPortable]').click();await ready();
  await page.waitForFunction(()=>document.documentElement.dataset.theme==='dark');
  assert.equal(await page.locator('#pa-charts').getAttribute('aria-pressed'),'true');
  // Le filtre reçu devient une vue de Postes : un seul endroit où le retrouver.
  await page.waitForFunction(()=>wxVues.list().some(v=>v.name==='Hors ligne'));
  assert.deepEqual(await page.evaluate(()=>window.calls.filter(c=>c.action==='SaveViews').at(-1).postes),{adopt:[{name:'Hors ligne',query:'connexion:"hors ligne"'}]});
  assert.deepEqual(await page.evaluate(()=>window.wxDashboard.saved()),[]);
  assert.equal(await widget.getAttribute('data-size'),'wide');

  // 5. Réglages peut aussi vider les widgets et les filtres sans réécriture en retour.
  await goToPage(page,'Reglages');await ready();
  await page.locator('#Reglages [data-op=apply]').click();await ready();
  await page.waitForFunction(()=>document.documentElement.dataset.theme==='light');
  assert.equal(await page.locator('#pa-charts').getAttribute('aria-pressed'),'false');
  assert.deepEqual(await page.evaluate(()=>window.wxDashboard.saved()),[]);
  assert.equal(await page.locator('#pinGrid .card').count(),0);
  assert.equal(await writes(),before+1,'Seule la reprise du filtre a écrit');

  // 6. Un fichier refusé est signalé dès l’ouverture. L’alerte reste après la détection.
  await page.addInitScript(()=>{window.refused='Configuration refusée (portable · WAPTEXT-Master.json). <img src=x>'});
  await page.reload();
  await page.waitForFunction(()=>window.calls.some(c=>c.op==='probe'));await ready();
  await goToPage(page,'Postes');await ready();
  const alert=page.getByRole('alert').filter({hasText:'Configuration refusée'});
  assert(await alert.isVisible());assert.equal(await alert.locator('img').count(),0);

  assert.deepEqual(failures,[]);
  console.log('Autosauvegarde portable validée pour le thème, les filtres et les widgets, avec reconnexion, synchronisation, retour arrière sur erreur et fichier refusé signalé.');
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exit(1)});
