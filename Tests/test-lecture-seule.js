'use strict';
// Lecture seule vue depuis la page. Rust refuse lui-même toute écriture, ses
// essais parcourent chaque action et test-recette-ad.js relie les deux. Ici, la
// page ne doit envoyer aucune écriture, dire pourquoi et rendre la main en un clic.
const {chromium}=require('playwright'),fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const URL_PAGE='https://waptext.invalid/index.html';
const REFUS='Lecture seule activée. Rien n’a été envoyé.',RAISON=/^Lecture seule activée\. Désactivez-la en haut de l’écran/;
const html=fs.readFileSync(path.join(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
// La liste de la page, comparée à celle de Rust par un essai Rust.
const refus=JSON.parse(html.split('/*refus*/')[1]);

function hote(options){
 const suivis=[];let actif=!!options.style?.readOnly;
 window.calls=[];window.evenements=[];window.suite={};
 window.addEventListener('wxReadOnly',e=>evenements.push(e.detail));
 window.dire=(action,data={},ok=true,error='')=>suivis.forEach(f=>f({data:{action,ok,error,data}}));
 const fiche=[
  '<section class="ws-card"><h2>Fiche fictive</h2>',
  '<form><label class="field"><span>Service</span><input name="value" value="Avant"></label>',
  '<button class="primary" data-op="prepareDirectoryEdit" title="Préparer la correction">Vérifier</button></form>',
  '<button data-op="detail">Actualiser la fiche</button><button data-op="accountDisable">Désactiver le compte</button></section>'
 ].join('');
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(type,f){if(type==='message')suivis.push(f)},
  postMessage(v){
   calls.push(structuredClone(v));
   let data={},ok=true,error='';
   if(v.action==='Init')data={page:'Parc',engine:'Rust test',api:true,active:'a1',target:'POSTE-1',
    accounts:[{id:'a1',user:'EXEMPLE\\technicien',label:'Atelier'}],style:options.style};
   if(v.action==='ReadOnly'){
    if(suite.refus){ok=false;error=suite.refus}
    else{actif=v.on;data={on:v.on,refresh:suite.refresh||[],...suite.alerte&&{warning:suite.alerte}}}
   }
   if(v.action==='SaveStyle')data={style:{...v.style,readOnly:actif}};
   if(v.action==='Studio')data={module:v.module,revision:v.revision,html:v.module==='Annuaire'?fiche:'<p>Vue fictive</p>'};
   if(v.action==='Admin'&&v.op==='PermissionsList')data={accounts:[{id:'7',name:'lecteur-test',local:true,rights:{edit:'deny'},scopes:{}}],rights:[['edit','Modifier']]};
   if(v.action==='Laps')data={account:'admin-fictif',expiry:'31/12/2026'};
   if(v.action==='Console'&&v.line!=='help'){ok=false;error='Lecture seule activée. Rien n’a été envoyé.'}
   if(v.action==='Console'&&v.line==='help')data={commands:[{name:'help',summary:'Aide'}],outputs:[{text:'Aide fictive'}]};
   setTimeout(()=>dire(v.action,data,ok,error),4)
  }
 }
}

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 const erreurs=[];
 async function ouvrir(style={},viewport={width:1440,height:900}){
  const page=await browser.newPage({viewport,locale:'fr-FR'});
  page.setDefaultTimeout(8000);page.on('pageerror',e=>erreurs.push(e.message));
  await page.route('**/*',r=>r.request().url()===URL_PAGE?r.fulfill({contentType:'text/html; charset=utf-8',body:html}):(erreurs.push(r.request().url()),r.abort()));
  // Les deux fonctions livrées éteintes sont allumées : la lecture seule doit suffire à les retenir.
  await page.addInitScript(hote,{style:{enabled:['cachePurge','removeHost','cancelTask'],...style}});
  await page.goto(URL_PAGE);
  const prete=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  await prete();
  const s={page,prete,
   bouton:page.locator('#wxReadOnly'),bandeau:page.locator('#wxReadOnlyBar'),question:page.locator('#confirmDialog'),
   statut:()=>page.locator('#status').textContent(),
   vider:()=>page.evaluate(()=>{calls.length=0}),
   appels:()=>page.evaluate(()=>calls.splice(0)),
   aller:async id=>{await page.evaluate(id=>show(id),id);await page.waitForTimeout(0);await prete()},
   activer:async()=>{await s.bouton.click();await prete()}
  };
  return s
 }
 try{
  // Aucun message de plus au démarrage. L’interrupteur est sur chaque écran.
  let s=await ouvrir();
  assert.equal(await s.page.evaluate(()=>calls.some(v=>['ReadOnly','Mask','SaveStyle'].includes(v.action))),false);
  assert.equal(await s.bouton.getAttribute('aria-pressed'),'false');
  assert.equal(await s.bandeau.count(),0);assert.equal(await s.page.locator('[data-garde]').count(),0);
  const ecrans=await s.page.evaluate(()=>Object.keys(pages));
  assert(ecrans.length>30);
  const titre=await s.page.locator('#restart').getAttribute('title');
  const mission=await s.page.locator('[data-job=Share]').getAttribute('title');

  // Un clic suffit pour protéger. Le bandeau apparaît, le clavier reste en place.
  await s.vider();await s.bouton.focus();await s.page.keyboard.press('Enter');await s.prete();
  assert.deepEqual((await s.appels()).filter(v=>v.action!=='Studio').map(({action,on})=>({action,on})),[{action:'ReadOnly',on:true}]);
  assert.equal(await s.bouton.getAttribute('aria-pressed'),'true');
  assert.match(await s.bandeau.innerText(),/^Lecture seule activée\. Vous pouvez tout consulter, aucune modification ne part\.\s+Désactiver$/);
  assert.match(await s.statut(),/Les lectures restent possibles/);
  assert.equal(await s.page.evaluate(()=>document.activeElement.id),'wxReadOnly');
  assert.deepEqual(await s.page.evaluate(()=>[evenements.splice(0),wxGarde.readOnly()]),[[true],true]);
  for(const id of ecrans){
   await s.aller(id);
   assert(await s.bouton.isVisible(),id);assert(await s.bandeau.isVisible(),id);
   assert(await s.page.evaluate(()=>{const bas=q=>Math.round(document.querySelector(q).getBoundingClientRect().bottom);return bas('#wxBar')===innerHeight&&bas('#footer')<=innerHeight}),'barre d’état hors de l’écran · '+id)
  }

  // Chaque commande d’écriture est grisée avec la raison et ne part pas.
  const commandes=[['Reboot','#restart'],['Partage','[data-job=Share]'],['Service','[data-job=StartService]'],['Service','[data-job=RestartService]'],
   ['Service','#hrsSign'],['Cache','[data-job=OpenCache]'],['Journaux','#openLogs'],['Menu','#applyMenu'],['Menu','#restoreMenu'],
   ['Compte','#addProfile'],['Compte','#profiles .profile .divider>button:first-child'],['Compte','#profiles .profile button.red'],
   ['Depot','[data-package-action=build]'],['Depot','[data-package-action=sign]'],['Depot','[data-package-action=upload]']];
  for(const [ecran,cible] of commandes){
   await s.aller(ecran);
   const n=s.page.locator(cible).first();
   await n.evaluate(n=>{for(let p=n.parentElement;p;p=p.parentElement)if(p.tagName==='DETAILS')p.open=true;else if(p.id==='hrsBody'||p.matches('.dp-step'))p.hidden=false});
   assert.equal(await n.getAttribute('aria-disabled'),'true',cible);assert.match(await n.getAttribute('title'),RAISON,cible);
   assert.equal(await n.evaluate(n=>getComputedStyle(n).cursor),'not-allowed',cible);
   await s.page.evaluate(()=>notice());await s.vider();
   // Playwright n’actionne pas une commande annoncée indisponible. La souris, si.
   await n.click({force:true});
   assert.deepEqual(await s.appels(),[],cible);assert.equal(await s.statut(),REFUS,cible);
   await s.page.evaluate(()=>notice());await n.focus();await s.page.keyboard.press('Enter');
   assert.deepEqual(await s.appels(),[],cible+' au clavier');assert.equal(await s.statut(),REFUS,cible+' au clavier');
   assert.equal(await s.page.locator('dialog[open]').count(),0,cible)
  }
  for(const cible of ['#move','#rename','#hrsCreate','#repairRestart','#tlsSave','#deploy-prepare','#wads-save','#imaging-schedule','#imaging-cancel','#accessApply-remote','#accessDefault','#accessRemember'])
   assert(await s.page.locator(cible+'[data-garde]').count(),cible);
  // Une case à cocher garde son état.
  assert.equal(await s.page.evaluate(()=>{const n=document.querySelector('#accessRemember'),avant=n.checked;n.click();return n.checked===avant}),true);

  // Une vue composée ensuite par Rust suit la même règle. Les lectures restent.
  await s.aller('Annuaire');
  const annuaire=s.page.locator('#Annuaire');
  await s.page.waitForFunction(()=>document.querySelector('#Annuaire [data-op=accountDisable][data-garde]'));
  assert.equal(await annuaire.locator('[data-op=prepareDirectoryEdit]').getAttribute('aria-disabled'),'true');
  assert.equal(await annuaire.locator('[data-op=detail]').getAttribute('aria-disabled'),null);
  await s.vider();await annuaire.locator('[name=value]').fill('Après');await s.page.keyboard.press('Enter');
  assert.deepEqual(await s.appels(),[]);assert.equal(await s.statut(),REFUS);
  assert.equal(await annuaire.locator('[name=value]').inputValue(),'Après','la saisie ne doit pas être perdue');
  await annuaire.locator('[data-op=detail]').click();await s.prete();
  assert.deepEqual((await s.appels()).map(v=>v.form?.op),['detail']);
  await s.aller('acl');
  await s.page.locator('#acl button',{hasText:'Charger les comptes'}).click();await s.prete();
  await s.page.locator('#perm-right-edit').selectOption('allow');
  assert.equal(await s.page.locator('#perm-preview').getAttribute('aria-disabled'),'true');
  await s.vider();await s.page.locator('#perm-preview').click({force:true});
  assert.deepEqual(await s.appels(),[]);assert.equal(await s.statut(),REFUS);

  // L’appel direct de la page suit la même liste, sans exception.
  const essais=[...refus.actions.map(a=>[a,{}]),...refus.Admin.map(op=>['Admin',{op}]),
   ...Object.entries(refus.Studio).flatMap(([module,ops])=>ops.map(op=>['Studio',{module,form:{op}}])),
   ['UseAccount',{id:'a1',scope:'remote'}],['UseAccount',{id:'a1',makeDefault:true}]];
  assert(essais.length>70);
  const partis=await s.page.evaluate(essais=>{
   calls.length=0;
   return essais.filter(([action,params])=>{notice();const envoye=send(action,params);
    return envoye!==false||calls.length||document.querySelector('#status').textContent!=='Lecture seule activée. Rien n’a été envoyé.'})
  },essais);
  assert.deepEqual(partis,[]);
  for(const [action,params] of [['Network',{}],['Laps',{}],['Service',{}],['CopyLaps',{}],['UseAccount',{id:'a1'}],['UseAccount',{id:'a1',makeDefault:false}],
   ['Api',{op:'hosts'}],['Admin',{op:'CampaignPreview'}],['Studio',{module:'Annuaire',form:{op:'adFieldRead'}}],['Studio',{module:'Reglages',form:{op:'apply'}}],['SaveSupervision',{}]]){
   assert.equal(await s.page.evaluate(([a,p])=>send(a,p),[action,params]),true,action);
   await s.page.evaluate(a=>{if(wxBusy())dire(a)},action);await s.prete()
  }
  // Aucune commande de la console n’écrit aujourd’hui. Si l’une arrivait, Rust la
  // refuserait et la raison s’afficherait dans la console.
  await s.aller('Console');await s.page.locator('#consoleLine').fill('exemple.modifier("POSTE-1")');await s.page.locator('#consoleRun').click();await s.prete();
  assert.match(await s.page.locator('#consoleOutput').innerText(),/Lecture seule activée\. Rien n’a été envoyé\./);
  // L’affichage se règle toujours.
  await s.vider();await s.page.evaluate(()=>wxSaveStyle({theme:'dark'}));
  await s.page.waitForFunction(()=>calls.length);assert.deepEqual((await s.appels()).map(v=>v.style),[{theme:'dark'}]);
  assert.equal(await s.page.evaluate(()=>wxGarde.readOnly()),true);

  // Débloquer demande une confirmation simple. Annuler ne change rien.
  for(const depart of ['#wxReadOnly','#wxReadOnlyBar button']){
   await s.vider();await s.page.locator(depart).click();
   assert.match(await s.question.innerText(),/Désactiver la lecture seule \?/);
   assert(await s.question.locator('#approve').isEnabled());assert.equal(await s.question.locator('#confirmCheck').isVisible(),false);
   await s.question.locator('#cancelConfirm').click();await s.question.waitFor({state:'hidden'});
   assert.deepEqual(await s.appels(),[]);assert.equal(await s.bouton.getAttribute('aria-pressed'),'true')
  }
  await s.page.locator('#wxReadOnlyBar button').click();await s.question.locator('#approve').click();await s.prete();
  assert.deepEqual((await s.appels()).map(({action,on})=>({action,on})),[{action:'ReadOnly',on:false}]);
  assert.equal(await s.bandeau.count(),0);assert.equal(await s.page.locator('[data-garde],[aria-disabled=true]').count(),0);
  assert.equal(await s.page.locator('#restart').getAttribute('title'),titre);
  assert.equal(await s.page.locator('[data-job=Share]').getAttribute('title'),mission);
  assert.deepEqual(await s.page.evaluate(()=>evenements.splice(0)),[false]);
  await s.aller('Partage');await s.vider();await s.page.locator('[data-job=Share]').click();await s.prete();
  assert.deepEqual((await s.appels()).map(v=>v.action),['Share']);

  // Un refus de Rust ne change rien. Un choix non enregistré se lit dans le bandeau.
  await s.page.evaluate(()=>{suite={refus:'Fonction désactivée dans la configuration.'}});await s.activer();
  assert.equal(await s.bandeau.count(),0);assert.match(await s.statut(),/Fonction désactivée/);
  await s.page.evaluate(()=>{suite={alerte:'Choix valable jusqu’à la fermeture de cette fenêtre. Dossier protégé.'}});await s.activer();
  assert.match(await s.bandeau.innerText(),/ne part\. Choix valable jusqu’à la fermeture de cette fenêtre\. Dossier protégé\./);
  // La vue ouverte se relit quand Rust a annulé son aperçu, les autres attendent.
  const desactiver=async()=>{await s.page.evaluate(()=>{suite={};send('ReadOnly',{on:false})});await s.prete()};
  await s.aller('Annuaire');
  for(const [refresh,attendu] of [[['Annuaire'],['open']],[['Lieux'],[]]]){
   await desactiver();await s.page.evaluate(refresh=>{suite={refresh}},refresh);
   await s.vider();await s.activer();await s.page.waitForTimeout(60);await s.prete();
   assert.deepEqual((await s.appels()).filter(v=>v.action==='Studio').map(v=>v.form.op),attendu)
  }
  // Un renommage ou un déplacement prêt à envoyer se referme. Une lecture LAPS reste.
  await desactiver();await s.page.evaluate(()=>{canRename=canMove=true;sync();send('Laps')});await s.prete();
  await s.activer();
  assert.deepEqual(await s.page.evaluate(()=>['rename','move','copyLaps'].map(id=>document.getElementById(id).disabled)),[true,true,false]);
  assert.equal(await s.page.locator('#localAdmin').textContent(),'admin-fictif');
  await s.page.close();

  // Une session lancée en lecture seule l’est dès le premier écran, sans message.
  s=await ouvrir({readOnly:true});
  assert.equal(await s.bouton.getAttribute('aria-pressed'),'true');assert(await s.bandeau.isVisible());
  assert.equal(await s.page.locator('#restart').getAttribute('aria-disabled'),'true');
  assert.equal(await s.page.evaluate(()=>calls.some(v=>v.action==='ReadOnly')),false);
  assert.deepEqual(await s.page.evaluate(()=>evenements),[true]);
  // Un profil d’affichage sans cette valeur ne lève pas la protection.
  await s.page.evaluate(()=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{theme:'light'}})));
  assert.equal(await s.bouton.getAttribute('aria-pressed'),'true');
  await s.page.close();

  // Couper la fonction retire l’interrupteur, jamais une protection active.
  s=await ouvrir({disabled:['readOnly']});
  assert.equal(await s.bouton.isVisible(),false);await s.vider();
  await s.page.evaluate(()=>document.querySelector('#wxReadOnly').click());await s.page.waitForTimeout(30);
  assert.deepEqual((await s.appels()).filter(v=>v.action==='ReadOnly'),[]);
  await s.page.close();
  s=await ouvrir({disabled:['readOnly'],readOnly:true});
  assert(await s.bouton.isVisible());await s.bouton.click();await s.question.locator('#approve').click();await s.prete();
  assert.equal(await s.bandeau.count(),0);assert.equal(await s.bouton.isVisible(),false);
  await s.page.close();

  // Bandeau lisible dans les deux thèmes, rien ne déborde aux petites largeurs.
  for(const theme of ['light','dark']){
   s=await ouvrir({readOnly:true,theme});
   await s.page.waitForFunction(()=>!document.documentElement.classList.contains('wx-switching')&&!document.getAnimations().some(a=>a instanceof CSSTransition));
   for(const cible of ['#wxReadOnlyBar','#wxReadOnlyBar button','#wxReadOnly']){
    const contraste=await s.page.locator(cible).evaluate(n=>{
     const encre=document.createElement('canvas').getContext('2d');
     const lum=color=>{
      encre.clearRect(0,0,1,1);encre.fillStyle=color;encre.fillRect(0,0,1,1);
      return [...encre.getImageData(0,0,1,1).data].slice(0,3).map(x=>x/255).map(x=>x<=.04045?x/12.92:((x+.055)/1.055)**2.4).reduce((t,x,i)=>t+x*[.2126,.7152,.0722][i],0)
     };
     let fond=n;while(getComputedStyle(fond).backgroundColor==='rgba(0, 0, 0, 0)')fond=fond.parentElement;
     const a=lum(getComputedStyle(n).color),b=lum(getComputedStyle(fond).backgroundColor);return (Math.max(a,b)+.05)/(Math.min(a,b)+.05)
    });
    assert(contraste>4.5,theme+' · '+cible+' · '+contraste.toFixed(2))
   }
   for(const width of [1920,1440,1331,1280,1121,900,715,540,410,320]){
    await s.page.setViewportSize({width,height:640});
    // Sous 700 pixels, Lecture seule, Thème et Compte s’ouvrent par « Autres commandes ». Le bandeau, lui, reste en vue.
    const serre=width<=700;assert.equal(await s.page.locator('#headMore').isVisible(),serre,String(width));
    if(serre){assert.equal(await s.page.locator('#wxReadOnlyBar button').isVisible(),true);await s.page.locator('#headMore').press('Enter')}
    const mesure=await s.page.evaluate(()=>{
     const tete=document.querySelector('body>header'),dans=n=>{const r=n.getBoundingClientRect();return r.width>0&&r.left>=0&&r.right<=innerWidth+.5&&r.bottom<=innerHeight+.5};
     return {page:document.documentElement.scrollWidth<=innerWidth,tete:tete.scrollWidth<=tete.clientWidth,
      visibles:['#wxReadOnly','#wxReadOnlyBar button','#accountBtn','#wxTheme','#wxMaskButton','#footer'].every(q=>dans(document.querySelector(q))),
      contenu:document.querySelector('main').clientHeight>240}
    });
    assert.deepEqual(mesure,{page:true,tete:true,visibles:true,contenu:true},theme+' · '+width);
    if(serre)await s.page.keyboard.press('Escape')
   }
   if(process.env.WX_SCREENS){await s.page.setViewportSize({width:1366,height:800});await s.aller('Reboot');await s.page.screenshot({path:path.join(process.env.WX_SCREENS,'Lecture-seule-'+theme+'.png')})}
   await s.page.close()
  }
  assert.deepEqual(erreurs,[]);
  console.log('Lecture seule · '+commandes.length+' commandes grisées, '+essais.length+' écritures refusées par la page, lectures et déblocage vérifiés.')
 }finally{await browser.close()}
})().catch(error=>{console.error(error);process.exit(1)});
