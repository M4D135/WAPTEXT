'use strict';
// Articulation simulée entre Annuaire (widgets AD sur filtres sauvegardés +
// sondes d’inventaire sur liste fermée) et Parc -> Supervision + Présentation 16:9.
// Données 100 % fictives, zéro réseau, zéro identifiant dans la composition ni les exports.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium}=require('playwright');
const goToPage=require('./navigation');

function source(){
 const packed=path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html');
 if(!process.env.WX_DEV&&!process.env.WX_DEV_ROOT&&fs.existsSync(packed))return fs.readFileSync(packed,'utf8');
 const root=process.env.WX_DEV_ROOT||path.resolve(__dirname,'../Rust');
 const read=file=>fs.readFileSync(path.join(root,file),'utf8');
 const manifest=read('src/bin/assembler.rs').match(/const MODULES:[^=]+=\s*&\[([\s\S]*?)\];/)[1];
 const scripts=[...manifest.matchAll(/"([a-z0-9_-]+)"/g)].map(m=>read('interface/'+m[1]+'.js')).join('\n');
 return read('interface/index.html').replace('/* NAVIGATION */',()=>read('interface/nav.css')).replace('</body>',()=>'<script>'+scripts+'</script></body>');
}

function bridge(){
 const handlers=[],server='https://wapt.example.invalid',windowsUser='demo';
 window.requests=[];window.saved=null;window.report=null;
 let revision=0,supervision=null;
 const nowSec=Math.floor(Date.now()/1000);
 const adPayload={
  adWidgets:[
   {
    id:'adw-1',title:'Alertes comptes',section:'Supervision AD',type:'bar',
    metricLabel:'Alertes de comptes',scope:'Unité ciblée · Sous-unités incluses · Utilisateurs',
    ttlMinutes:60,threshold:2,at:nowSec-120,expiresAt:nowSec+3480,partial:false,total:40,value:4,
    rows:[{label:'Verrouillés',value:2},{label:'Désactivés',value:2}],
    history:[{label:'30/12/2026 · 08:00 UTC',value:3},{label:'30/12/2026 · 09:00 UTC',value:4}]
   },
   {
    id:'adw-2',title:'Inactifs 90 j',section:'Supervision AD',type:'number',
    metricLabel:'Inactivité AD ≥ 90 j',scope:'Racine du profil · Sous-unités incluses · Tous les objets',
    ttlMinutes:30,threshold:null,at:nowSec-7200,expiresAt:nowSec-3600,partial:true,total:50,value:7,
    rows:[],history:[{label:'30/12/2026 · 07:00 UTC',value:7}]
   }
  ],
  probes:[
   {
    id:'probe-1',title:'Erreurs WAPT par système',section:'Sondes WAPT',type:'line',
    metricLabel:'Postes WAPT en erreur',sourceLabel:'Inventaire WAPT chargé',scope:'Périmètre complet',
    ttlMinutes:60,threshold:3,at:nowSec-60,expiresAt:nowSec+3540,partial:false,total:24,value:4,
    delta:1,min:2,max:4,samples:3,
    rows:[{label:'Windows 11',value:3},{label:'Windows 10',value:1}],
    history:[
     {label:'30/12/2026 · 07:00 UTC',value:2},
     {label:'30/12/2026 · 08:00 UTC',value:3},
     {label:'30/12/2026 · 09:00 UTC',value:4}
    ]
   }
  ]
 };
 const hosts=Array.from({length:24},(_,i)=>({
  name:'POSTE-'+i,uuid:'00000000-0000-4000-8000-'+String(i).padStart(12,'0'),
  site:['Nord','Sud'][i%2],reachable:i%4!==0,status:i%6===0?'ERROR':'OK',
  version:'2.6.1',model:'Station 15',os:i%3===0?'Windows 10':'Windows 11',
  contact:'2026-12-28T08:00:00',audit:'OK'
 }));
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')handlers.push(fn)},
  postMessage(v){
   const {action,op}=v;window.requests.push(op||action);
   const answer=(data={},ok=true)=>setTimeout(()=>handlers.forEach(fn=>fn({data:{action,data,ok,error:ok?'':'Erreur simulée'}})),8);
   if(action==='Init')return answer({api:true,page:'Supervision',accounts:[],active:'',portableSave:true,style:{theme:'light'},connection:{server,windowsUser}});
   if(action==='Api'&&op==='probe')return answer({server,windowsUser});
   if(action==='Api'&&(op==='connect'||op==='hosts'))return answer({server,user:windowsUser,hosts,stamp:'30/12/2026 09:00',revision:++revision,supervision,supervisionBridge:adPayload});
   if(action==='ApiLogout')return answer();
   if(action==='Studio'&&v.module==='Annuaire'){
    return answer({module:'Annuaire',revision,html:'<section class="card ad-desk"><h2>Espace local</h2></section>',supervisionBridge:adPayload})
   }
   if(action==='RefreshAdMetrics'){
    if(v.revision!==revision||!['widgets','probes'].includes(v.family))return answer({},false);
    (window.refreshes??=[]).push(v.family);return answer({supervisionBridge:adPayload,message:'Relevé terminé'})
   }
   if(action==='SaveSupervision'){
    supervision=structuredClone(v.supervision);window.saved=supervision;return answer({supervision})
   }
   if(action==='ExportPresentation'){
    window.report=structuredClone(v.report);return answer({bytes:3072,path:'Supervision-AD.'+v.format})
   }
   answer({},false)
  }
 }
}

(async()=>{
 const html=source();
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 const page=await browser.newPage({viewport:{width:1366,height:900},locale:'fr-FR'});
 const errors=[];
 try{
  page.setDefaultTimeout(5000);
  page.on('pageerror',e=>{errors.push(e.message);console.error(e.message)});
  const url='https://waptext.invalid/index.html';
  await page.route('**/*',r=>r.request().url()===url?r.fulfill({contentType:'text/html; charset=utf-8',body:html}):r.abort());
  await page.addInitScript(bridge);
  await page.goto(url);
  const ready=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  const button=(name,where='#Supervision')=>page.locator(where).getByRole('button',{name,exact:true});
  const prefs=disabled=>page.evaluate(async disabled=>{dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled}}));await Promise.resolve()},disabled);

  await ready();
  await button('Charger le parc').click();await ready();
  await page.click('#apiSubmit');await ready();
  await page.waitForSelector('#sv-present');

  // Le catalogue doit être prêt dès le premier inventaire, avant toute ouverture de l’annuaire.
  assert.equal(await page.evaluate(()=>window.requests.includes('Studio')),false);

  await button('Relire les widgets AD expirés').click();await ready();
  await button('Recalculer les sondes').click();await ready();
  assert.deepEqual(await page.evaluate(()=>window.refreshes),['widgets','probes']);
  assert.equal(await page.getAttribute('#sv-ad-auto','aria-pressed'),'false');
  await page.click('#sv-ad-auto');
  assert.equal(await page.getAttribute('#sv-ad-auto','aria-pressed'),'true');
  await prefs(['ldapSearch','adProbes']);
  assert.equal(await button('Relire les widgets AD expirés').count(),0);
  assert.equal(await button('Recalculer les sondes').count(),0);
  await prefs([]);
  assert.equal(await page.getAttribute('#sv-ad-auto','aria-pressed'),'false');
  // Personnaliser le tableau et ajouter les widgets AD (valide + expiré) et la sonde d’inventaire.
  await page.click('#sv-edit');
  for(const [metric,expectedTitle] of [
   ['adw-1','Alertes comptes'],
   ['adw-2','Inactifs 90 j'],
   ['probe-1','Erreurs WAPT par système']
  ]){
   await button('Ajouter un widget').click();
   const picker=page.locator('.sv-modal [aria-label="Indicateur"]');
   assert.equal(await picker.locator('option[value="'+metric+'"]').count(),1,'Indicateur absent: '+metric);
   await picker.selectOption(metric);
   assert.equal(await page.locator('.sv-modal input').first().inputValue(),expectedTitle);
   await button('Enregistrer','.sv-modal').click();await ready()
  }
  await page.click('#sv-edit');

  // Vérifier le rendu des cartes AD et sonde : alertes, fraîcheur/expiration, zéro bouton de ciblage WAPT (.sv-go).
  const adCard=page.locator('#Supervision .sv-card').filter({hasText:'Alertes comptes'});
  const expCard=page.locator('#Supervision .sv-card').filter({hasText:'Inactifs 90 j'});
  const probeCard=page.locator('#Supervision .sv-card').filter({hasText:'Erreurs WAPT par système'});
  assert.equal(await adCard.getAttribute('data-alert'),'true');
  assert.equal(await adCard.locator('.sv-go').count(),0);
  assert.equal(await expCard.locator('.sv-stale').count(),1);
  assert.match(await expCard.locator('.sv-stale').textContent(),/Validité dépassée/);
  assert.equal(await probeCard.getAttribute('data-alert'),'true');
  assert.equal(await probeCard.locator('.sv-chart[data-type=line] svg polyline').count(),1);
  assert.equal(await probeCard.locator('.sv-go').count(),0);

  // Vérifier l’indépendance des interrupteurs dans Parc -> Supervision.
  await prefs(['adSupervision']);
  assert.match(await adCard.locator('.sv-caption').textContent(),/Widgets AD désactivés/);
  assert.equal(await probeCard.locator('.sv-chart[data-type=line] svg polyline').count(),1);
  await prefs(['ldapSearch']);
  assert.match(await adCard.locator('.sv-caption').textContent(),/Widgets AD désactivés/);
  assert.equal(await probeCard.locator('.sv-chart[data-type=line] svg polyline').count(),1);
  await prefs(['adProbes']);
  assert.match(await probeCard.locator('.sv-caption').textContent(),/Sondes d’inventaire désactivées/);
  assert.equal(await adCard.getAttribute('data-alert'),'true');
  await prefs([]);

  // Vérifier la présentation 16:9 et l’export anonyme (pptx + html).
  await page.click('#sv-present');await page.waitForSelector('#wxPresentation');
  const editor='#wxPresentation';
  for(const fmt of ['pptx','html']){
   await page.selectOption(editor+' [aria-label="Format d’export"]',fmt);
   await button('Exporter',editor).click();
   // Première demande : la mesure expirée et les petits effectifs se lisent, puis la même réserve ne revient pas.
   if(fmt==='pptx'){
    const lines=await page.locator(editor+' .pr-found').innerText();assert.match(lines,/Inactifs 90 j : mesure expirée|Alertes comptes : moins de 5 postes/);
    await page.getByRole('checkbox',{name:'Continuer malgré tout'}).check();await button('Exporter malgré tout',editor).click()
   }
   await ready();
   await page.waitForFunction(ext=>document.querySelector('#wxPresentation').textContent.includes('Supervision-AD.'+ext),fmt)
  }
  const state=await page.evaluate(()=>({saved:window.saved,report:window.report}));
  const savedText=JSON.stringify(state.saved);
  const reportText=JSON.stringify(state.report);
  assert(savedText.includes('"metric":"adw-1"'));
  assert(savedText.includes('"metric":"probe-1"'));
  assert(reportText.includes('Alertes comptes'));
  assert(reportText.includes('Erreurs WAPT par système'));
  for(const forbidden of ['POSTE-','example.invalid','DC=','OU=','objectCategory','00000000-0000-4000']){
   assert(!savedText.includes(forbidden),'Fuite composition: '+forbidden);
   assert(!reportText.includes(forbidden),'Fuite présentation: '+forbidden)
  }
  await button('Retour à la supervision',editor).click();
  await button('Quitter sans enregistrer',editor).click();
  await page.waitForSelector(editor,{state:'detached'});

  // Vérifier le responsive sans débordement horizontal.
  for(const width of [510,980,1366]){
   await page.setViewportSize({width,height:850});
   assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1),'Débordement à '+width)
  }

  // Le retour de l’espace local recharge également les derniers relevés.
  await goToPage(page,'Annuaire');
  await page.waitForSelector('#Annuaire .ad-desk');await ready();
  await goToPage(page,'Supervision');
  await page.waitForSelector('#sv-present');await ready();
  assert.equal(await adCard.getAttribute('data-alert'),'true');

  // Vérifier le nettoyage à la déconnexion / changement d’identifiants.
  await page.evaluate(()=>window.dispatchEvent(new Event('wxCredentialsChanged')));
  await page.waitForFunction(()=>document.querySelector('#Supervision').textContent.includes('Relisez ce widget dans Annuaire'));
  assert.deepEqual(errors,[]);
  console.log('Supervision AD + Sondes d’inventaire · pont Parc -> Supervision, fraîcheur, interrupteurs, présentation 16:9 et exports anonymes OK.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
