'use strict';
// Masquage de l’écran, à la demande ou après inactivité. Rien ne reste lisible,
// une question en attente se ferme sans effet, un envoi déjà parti continue.
const {chromium}=require('playwright'),fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const URL_PAGE='https://waptext.invalid/index.html',MINUTE=60000;
const html=fs.readFileSync(path.join(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');

// Une réponse retenue par « tenir » retient les suivantes. Une lecture de fond gardée par « seule » laisse passer les autres.
function hote(options){
 const suivis=[],file=[];let question='',numero=0,retenu=false,gardee;
 Object.assign(window,{souris:null,calls:[],evenements:[],tenir:'',seule:'',refresh:[],muet:false,refus:'',questions:0});
 for(const nom of ['wxMask','wxUnmask'])window.addEventListener(nom,()=>evenements.push(nom));
 window.dire=(action,data={},ok=true,error='')=>suivis.forEach(f=>f({data:{action,ok,error,data}}));
 window.lacher=()=>{retenu=false;for(const envoi of file.splice(0))envoi()};
 window.rendre=()=>gardee();
 const hosts=[1,2,3].map(n=>({name:'POSTE-FICTIF-'+n,fqdn:'poste-fictif-'+n+'.exemple.invalid',uuid:'0000000'+n+'-0000-4000-8000-000000000000',status:'OK',reachable:true,contact:'2026-12-30T10:00:00'}));
 const fiche='<section class="ws-card"><h2>Fiche fictive</h2><div class="ad-read-result"><span>Valeur relue</span><strong>VALEUR-SECRETE</strong></div><button data-op="detail">Actualiser la fiche</button></section>';
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(type,f){if(type==='message')suivis.push(f)},
  postMessage(v){
   calls.push(structuredClone(v));
   const repondre=(action,data={},ok=true,error='')=>{
    const envoi=()=>dire(action,data,ok,error);
    if(v.action===seule){seule='';gardee=envoi;return}
    if([v.action,v.op].includes(tenir)){tenir='';retenu=true}
    setTimeout(()=>{if(retenu)file.push(envoi);else envoi()},3)
   };
   switch(v.action){
    case 'Init':return repondre('Init',{page:'Postes',engine:'Rust test',api:true,accounts:[],active:'',target:'POSTE-FICTIF-1',style:options.style,connection:{server:'https://wapt.exemple.invalid',windowsUser:'technicien'}});
    case 'SaveStyle':return refus?repondre('SaveStyle',{},false,refus):repondre('SaveStyle',{style:v.style});
    case 'Restart':question='Restart';questions++;return repondre('Confirmation',{operation:'Restart',token:'jeton-'+(++numero),question:'Redémarrer POSTE-FICTIF-1 ?'});
    case 'Decision':{
     if(!question)return repondre('Decision',{},false,'Aucune opération en attente.');
     const action=question;question='';
     return v.approved?repondre(action,{message:'Demande envoyée.'}):repondre(action,{},false,'Opération annulée.')
    }
    case 'Mask':question='';return muet?undefined:repondre('Mask',{refresh});
    case 'Laps':return repondre('Laps',{account:'admin-fictif',expiry:'31/12/2026',message:'Mot de passe disponible pour une copie.'});
    case 'Studio':return repondre('Studio',{module:v.module,revision:v.revision,html:v.module==='Annuaire'?fiche:'<p>Vue fictive</p>'});
    case 'Api':
     if(v.op==='connect')return repondre('Api',{server:'https://wapt.exemple.invalid',user:'technicien',hosts,revision:3});
     if(['tasks','tracking'].includes(v.op))return repondre('Api',{uuid:v.arg,packages:[],running:null,pending:[],errors:[],cancelled:[],done:[],counts:{pending:0,errors:0,done:0,cancelled:0},truncated:false});
     return repondre('Api',{server:'https://wapt.exemple.invalid',windowsUser:'technicien',uuid:v.arg});
    case 'Admin':{
     const targets=hosts.filter(h=>v.uuids?.includes(h.uuid));
     if(v.op==='Capabilities')return repondre('Admin',{available:true,actions:['audit'],version:'2.7.0'});
     if(v.op==='Deploy')return repondre('Admin',{op:'audit',package:'',targets,count:targets.length,token:'plan-'+(++numero),question:'Auditer 1 poste ?'});
     if(v.op==='DeployConfirm')return repondre('Admin',{op:'audit',package:'',sent:1,failed:0,unknown:0,skipped:0,rows:[{...hosts[0],status:'sent',detail:'Demande fictive'}],message:'Envoi terminé.'});
     return repondre('Admin',{})
    }
    default:return repondre(v.action,{message:'Terminé.'})
   }
  }
 }
}

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 const erreurs=[];
 async function ouvrir({style={},horloge=false,relie=true,viewport={width:1300,height:860}}={}){
  const page=await browser.newPage({viewport,locale:'fr-FR'});
  page.setDefaultTimeout(8000);page.on('pageerror',e=>erreurs.push(e.stack));
  // Arrêtée, elle n’avance que sur demande. La charge de la machine ne compte pas.
  if(horloge){await page.clock.install({time:new Date('2026-12-31T08:00:00')});await page.clock.pauseAt(new Date('2026-12-31T08:00:01'))}
  await page.route('**/*',r=>r.request().url()===URL_PAGE?r.fulfill({contentType:'text/html; charset=utf-8',body:html}):r.abort());
  await page.addInitScript(hote,{style});
  await page.goto(URL_PAGE);
  // Avec une horloge simulée, chaque attente fait aussi avancer les réponses.
  const passer=async ms=>{if(horloge)await page.clock.runFor(ms);else await page.waitForTimeout(ms)};
  const s={page,passer,rideau:page.locator('#wxMask'),bouton:page.locator('#wxMaskButton'),question:page.locator('#confirmDialog'),
   prete:async()=>{for(let n=0;n<200;n++){await passer(horloge?20:10);if(await page.evaluate(()=>!!window.wxBusy&&!wxBusy()))return}throw new Error('Opération sans fin')},
   aller:async id=>{await page.evaluate(id=>show(id),id);await s.prete()},
   vider:()=>page.evaluate(()=>{calls.length=0}),
   appels:()=>page.evaluate(()=>calls.splice(0)),
   noms:async()=>(await s.appels()).map(v=>v.op||v.form?.op||v.action),
   masque:()=>page.evaluate(()=>[document.querySelector('#wxMask').open,wxGarde.masked(),document.documentElement.classList.contains('wx-masked')]),
   couvert:async()=>assert.deepEqual(await s.masque(),[true,true,true]),
   leve:async()=>assert.deepEqual(await s.masque(),[false,false,false]),
   masquer:async()=>{await page.keyboard.press('Control+Shift+M');await s.couvert();await passer(560)},
   lacher:async()=>{await page.evaluate(()=>lacher());await s.prete()},
   // Playwright n’attend ni la molette ni le survol. L’horloge avancerait avant eux.
   recevoir:async(type,geste)=>{
    await page.evaluate(type=>{recu=new Promise(fini=>addEventListener(type,()=>fini(),{once:true}))},type);
    await geste();await page.evaluate(()=>recu)
   },
   reprendre:async()=>{await page.keyboard.press('Enter');await s.leve()},
   statut:()=>page.locator('#status').textContent(),
   // Ouvrir la fiche fictive puis laisser finir les lectures de l’écran.
   relier:async()=>{await page.evaluate(()=>wxSource.connect?.()||document.querySelector('#apiOpen').click());await s.prete()}
  };
  await s.prete();
  if(relie){
   await page.locator('#apiOpen').click();await s.prete();await page.locator('#apiSubmit').click();await s.prete();
   assert.equal(await page.evaluate(()=>wxSource.current()?.hosts.length),3)
  }
  await s.vider();
  return s
 }
 try{
  // Rien au démarrage, puis tout disparaît et tout revient à l’identique.
  let s=await ouvrir();
  assert.equal(await s.page.evaluate(()=>calls.some(v=>v.action==='Mask')),false);await s.leve();
  await s.aller('Postes');
  await s.page.locator('#machines tbody input[type=checkbox]').nth(1).check();
  await s.page.locator('#machines input[type=search]').first().fill('fictif');
  await s.page.locator('#target').focus();
  const releve=()=>s.page.evaluate(()=>({choix:wxPostes.selected().map(h=>h.name),filtre:document.querySelector('#machines input[type=search]').value,
   lignes:document.querySelectorAll('#machines tbody tr').length,page,cible:document.querySelector('#target').value,defile:document.querySelector('main').scrollTop,revision:wxSource.current().revision}));
  const avant=await releve();assert.deepEqual(avant.choix,['POSTE-FICTIF-2']);
  // L’anneau du clavier dépend du dernier geste, pas du contenu couvert.
  await s.page.addStyleTag({content:'#wxMask button{outline:0!important;box-shadow:none!important}'});
  const images=[];
  for(const ecran of ['Postes','Parc']){
   await s.aller(ecran);await s.vider();await s.page.mouse.move(3,3);
   await s.bouton.click();await s.couvert();
   assert.deepEqual(await s.appels(),[{action:'Mask'}]);
   const etat=await s.page.evaluate(()=>{
    const rideau=document.querySelector('#wxMask'),dehors=[...document.body.querySelectorAll('*')].filter(n=>n!==rideau&&!rideau.contains(n));
    document.querySelector('#target').focus();document.querySelector('#finder').focus();
    return {total:dehors.length>500,lisibles:dehors.filter(n=>getComputedStyle(n).visibility!=='hidden').length,
     focus:rideau.contains(document.activeElement),trouve:window.find('POSTE-FICTIF'),texte:document.querySelector('main').innerText.trim()}
   });
   assert.deepEqual(etat,{total:true,lisibles:0,focus:true,trouve:false,texte:''},ecran);
   const cdp=await s.page.context().newCDPSession(s.page);await cdp.send('Accessibility.enable');
   const lus=(await cdp.send('Accessibility.getFullAXTree')).nodes.filter(n=>!n.ignored).map(n=>n.name?.value).filter(Boolean);
   await cdp.detach();
   assert(lus.includes('Écran masqué')&&lus.includes('Reprendre'),ecran);
   assert.deepEqual(lus.filter(t=>/POSTE|Recherche|Tableau de bord|Lecture seule|Connexion|technicien/.test(t)),[],ecran);
   assert.match(await s.rideau.innerText(),/^Écran masqué\s+Cliquez ou appuyez sur une touche pour reprendre\.\s+Reprendre\s+Ce n’est pas un verrou\. En quittant votre poste, verrouillez la session avec Windows \+ L\.$/);
   images.push(await s.page.screenshot());
   if(process.env.WX_SCREENS)await s.page.screenshot({path:path.join(process.env.WX_SCREENS,'Masque-'+ecran+'.png')});
   await s.passer(560);await s.reprendre();
   assert.deepEqual(await s.page.evaluate(()=>evenements.splice(0)),['wxMask','wxUnmask'])
  }
  assert(images[0].equals(images[1]),'deux écrans différents doivent donner la même image');
  await s.aller('Postes');assert.deepEqual(await releve(),avant);

  // Un texte sélectionné ne l’est plus. Le rideau fermé par le navigateur reprend aussi.
  await s.page.evaluate(()=>getSelection().selectAllChildren(document.querySelector('#title')));
  await s.masquer();await s.rideau.evaluate(n=>n.requestClose());await s.leve();
  assert.equal(await s.page.evaluate(()=>getSelection().toString()),'');

  // Une touche d’état ne reprend rien. La touche qui reprend n’agit pas derrière.
  await s.page.locator('#target').focus();await s.masquer();
  for(const touche of ['Shift','Control','Alt','CapsLock','Alt+F4','Alt+Tab'])await s.page.keyboard.press(touche);
  await s.couvert();
  await s.page.keyboard.press('a');await s.leve();
  assert.deepEqual(await releve(),avant,'la lettre ne doit pas être saisie');
  assert.equal(await s.page.evaluate(()=>document.activeElement.id),'target');
  await s.aller('Reboot');
  for(const touche of ['Enter','Space']){
   await s.page.locator('#restart').focus();await s.masquer();await s.vider();
   await s.page.keyboard.down(touche);await s.leve();
   assert.equal(await s.page.evaluate(()=>document.activeElement.id),'restart');
   await s.page.keyboard.down(touche);await s.page.keyboard.down(touche);await s.page.keyboard.up(touche);await s.passer(40);
   assert.deepEqual(await s.appels(),[],touche);assert.equal(await s.question.isVisible(),false)
  }
  // Un double clic ne traverse ni à l’aller ni au retour.
  await s.bouton.dblclick();await s.couvert();await s.passer(560);await s.reprendre();
  await s.bouton.dblclick({delay:300});await s.couvert();await s.passer(560);await s.vider();
  const place=await s.page.locator('#restart').evaluate(n=>{const r=n.getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]});
  await s.page.mouse.dblclick(...place,{delay:300});await s.leve();await s.passer(40);
  assert.deepEqual(await s.appels(),[]);assert.equal(await s.question.isVisible(),false);
  // Le clic suivant, distinct, agit normalement.

  // Question ouverte : refus, puis masquage, dans cet ordre. Rien ne part.
  await s.page.mouse.click(...place);await s.question.waitFor();
  await s.question.locator('#confirmReviewed').check();assert(await s.question.locator('#approve').isEnabled());
  await s.vider();await s.masquer();await s.passer(30);
  assert.deepEqual(await s.appels(),[{action:'Decision',token:'jeton-1',approved:false},{action:'Mask'}]);
  assert.equal(await s.page.evaluate(()=>document.querySelector('#confirmDialog').open||wxBusy()),false);
  await s.reprendre();
  assert.match(await s.statut(),/Le masquage a annulé la demande en attente\. Rien n’a été envoyé\. Refaites l’aperçu\./);
  assert.equal(await s.question.isVisible(),false);await s.passer(560);
  // La suite repose une nouvelle question, avec un nouveau jeton et une case vide.
  await s.page.locator('#restart').click();await s.question.waitFor();
  assert.equal(await s.question.locator('#approve').isEnabled(),false);await s.question.locator('#confirmReviewed').check();
  await s.vider();await s.question.locator('#approve').click();await s.prete();
  assert.deepEqual(await s.appels(),[{action:'Decision',token:'jeton-2',approved:true}]);

  // Question arrivée derrière le rideau. L’en-tête est inerte, pas la barre d’état.
  await s.page.evaluate(()=>{tenir='Restart'});await s.page.locator('#restart').click();
  assert.equal(await s.page.evaluate(()=>wxBusy()&&document.querySelector('header').inert),true);
  await s.vider();await s.bouton.click();await s.couvert();
  assert.equal(await s.page.locator('#wxMaskState').innerText(),'Une opération est en cours. Elle continue.');
  await s.lacher();
  assert.deepEqual((await s.appels()).map(v=>[v.action,v.approved]),[['Mask',undefined],['Decision',false]]);
  assert.deepEqual(await s.page.evaluate(()=>[document.querySelector('#confirmDialog').open,wxBusy()]),[false,false]);
  assert.equal(await s.page.locator('#wxMaskState').innerText(),'L’opération est terminée. Son résultat vous attend.');
  await s.passer(560);await s.reprendre();assert.match(await s.statut(),/Le masquage a annulé la demande en attente/);

  // Un aperçu de déploiement se ferme. Il faut le refaire pour envoyer.
  await s.aller('deploiement');
  await s.page.locator('#deploy-check').click();await s.prete();
  await s.page.locator('[data-deploy-op=audit]').click();
  const plan=s.page.locator('#deploy-confirm');
  const preparer=()=>s.page.locator('#deploy-prepare').click();
  await preparer();await plan.waitFor();await plan.locator('#deploy-number').fill('1');assert(await plan.locator('#deploy-send').isEnabled());
  await s.vider();await s.masquer();await s.reprendre();
  assert.deepEqual(await s.noms(),['Mask']);assert.equal(await plan.isVisible(),false);assert.equal(await plan.locator('*').count(),0);
  assert.match(await s.statut(),/Refaites l’aperçu/);
  await s.page.evaluate(()=>{tenir='Deploy'});await preparer();await s.masquer();
  await s.lacher();assert.equal(await s.page.evaluate(()=>document.querySelector('#deploy-confirm').open),false);
  await s.reprendre();assert.equal(await plan.isVisible(),false);assert.match(await s.statut(),/Refaites l’aperçu/);

  // Un envoi déjà transmis continue derrière le rideau, sans arrêt ni renvoi.
  await preparer();await plan.waitFor();await plan.locator('#deploy-number').fill('1');
  await s.page.evaluate(()=>{tenir='DeployConfirm'});await s.vider();await plan.locator('#deploy-send').click();await s.passer(20);
  await s.page.evaluate(()=>dire('Progress',{done:0,total:1,status:'Envoi en cours',canStop:true}));
  await s.masquer();
  assert.equal(await s.page.locator('#wxMaskState').innerText(),'Une opération est en cours. Elle continue.');
  await s.page.evaluate(()=>dire('Progress',{done:1,total:1,status:'Contrôle du résultat',canStop:true}));
  assert.equal(await s.page.evaluate(()=>document.querySelector('#deploiement progress').value),1);
  // Revenir pendant l’envoi montre son avancement. Repartir ne l’arrête pas non plus.
  await s.reprendre();assert.match(await s.statut(),/Contrôle du résultat/);assert(await s.page.locator('#stop').isVisible());
  await s.masquer();await s.lacher();await s.reprendre();
  // La fin de l’envoi ouvre le Suivi, qui lit son journal. Aucune autre demande n’est partie.
  await s.prete();assert.deepEqual(await s.noms(),['DeployConfirm','Mask','Mask','open']);
  assert.match(await s.page.locator('#Operations').innerText(),/Dernier envoi[\s\S]*Demande fictive/);
  // Le message de fin revient une fois ce journal lu.
  await s.passer(100);assert.match(await s.statut(),/Envoi terminé/);

  // Secrets : accès LAPS, valeur relue, mots de passe saisis.
  await s.aller('Laps');
  const laps=()=>s.page.evaluate(()=>['localAdmin','expiry','lapsTime'].map(id=>document.getElementById(id).textContent).concat(document.querySelector('#copyLaps').disabled));
  await s.page.locator('[data-job=Laps]').click();await s.prete();assert.equal((await laps())[0],'admin-fictif');assert.equal((await laps())[3],false);
  await s.masquer();assert.deepEqual(await laps(),['Non consulté','–','',true]);await s.reprendre();assert.deepEqual(await laps(),['Non consulté','–','',true]);
  await s.page.evaluate(()=>{tenir='Laps'});await s.page.locator('[data-job=Laps]').click();await s.masquer();await s.lacher();
  await s.reprendre();assert.deepEqual(await laps(),['Non consulté','–','',true],'accès arrivé pendant le masquage');
  await s.aller('Annuaire');assert.equal(await s.page.locator('.ad-read-result').count(),1);
  await s.vider();await s.masquer();await s.passer(300);
  assert.equal(await s.page.locator('.ad-read-result').count(),0);assert.deepEqual(await s.noms(),['Mask']);
  await s.reprendre();assert.doesNotMatch(await s.statut(),/annulé/);
  // Une fiche arrivée derrière le rideau garde son texte, sans la valeur relue.
  await s.page.evaluate(()=>{seule='Studio'});await s.page.locator('#Annuaire [data-op=detail]').click();await s.masquer();
  assert.deepEqual(await s.noms(),['detail','Mask']);await s.page.evaluate(()=>rendre());
  assert.equal(await s.page.locator('.ad-read-result').count(),1,'valeur arrivée pendant le masquage');
  await s.reprendre();assert.equal(await s.page.locator('.ad-read-result').count(),0);
  assert(await s.page.locator('#Annuaire').getByText('Fiche fictive').isVisible());
  // Rust a annulé un aperçu de cet écran. Il se relit tout de suite, sans attendre le retour.
  await s.page.evaluate(()=>{refresh=['Annuaire']});await s.vider();await s.masquer();await s.passer(40);
  assert.deepEqual(await s.noms(),['Mask','open']);await s.reprendre();assert.match(await s.statut(),/Refaites l’aperçu/);
  await s.page.evaluate(()=>{refresh=['Lieux']});await s.vider();await s.masquer();await s.passer(40);assert.deepEqual(await s.noms(),['Mask']);await s.reprendre();
  await s.page.evaluate(()=>{refresh=[]});
  // L’aperçu préparé pendant le masquage arrive après le retour. Il disparaît et l’écran le dit.
  await s.page.evaluate(()=>notice('Rien à signaler.','ok'));
  await s.masquer();await s.reprendre();await s.vider();assert.equal(await s.statut(),'Rien à signaler.');
  await s.page.evaluate(()=>dire('Mask',{refresh:['Annuaire']}));await s.passer(200);
  assert.deepEqual(await s.noms(),['open']);assert.match(await s.statut(),/a annulé l’aperçu en préparation\. Rien n’a été envoyé/);
  // Déjà dit : un autre masquage ne le répète pas.
  await s.page.evaluate(()=>notice('Rien à signaler.','ok'));
  await s.masquer();await s.reprendre();assert.equal(await s.statut(),'Rien à signaler.');
  await s.aller('Compte');await s.page.locator('#addProfile').click();
  await s.page.locator('#user').fill('EXEMPLE\\technicien');await s.page.locator('#password').fill('valeur-fictive');
  await s.masquer();
  assert.deepEqual(await s.page.evaluate(()=>[document.querySelector('#accountDialog').open,...['user','password','apiPass','apiOtp','accessPassword'].map(id=>document.getElementById(id).value)]),[false,'','','','','']);
  await s.reprendre();assert.equal(await s.page.locator('#accountDialog').isVisible(),false);
  // Une fenêtre qui attend sa réponse reste ouverte, sans le mot de passe saisi.
  await s.page.locator('#addProfile').click();await s.page.locator('#user').fill('EXEMPLE\\technicien');await s.page.locator('#password').fill('valeur-fictive');
  await s.page.evaluate(()=>{tenir='TestAccount';send('TestAccount',{user:'EXEMPLE\\technicien'})});await s.masquer();
  assert.deepEqual(await s.page.evaluate(()=>[document.querySelector('#accountDialog').open,document.querySelector('#user').value,document.querySelector('#password').value]),[true,'EXEMPLE\\technicien','']);
  await s.lacher();await s.reprendre();
  assert(await s.page.locator('#accountDialog').isVisible());assert.match(await s.statut(),/Terminé/);await s.page.locator('#closeProfile').click();
  // Un aperçu de renommage ou de déplacement ne reste pas prêt à envoyer.
  await s.page.evaluate(()=>{canRename=canMove=true;sync()});await s.masquer();
  assert.deepEqual(await s.page.evaluate(()=>['rename','move'].map(id=>document.getElementById(id).disabled)),[true,true]);await s.reprendre();

  // Recherche et menus se ferment. Le suivi des paquets reste et continue de lire.
  await s.page.keyboard.press('Control+k');assert(await s.page.locator('#searchBox').isVisible());
  await s.masquer();await s.reprendre();assert.equal(await s.page.locator('#searchBox').isVisible(),false);
  await s.page.locator('#wxTheme').click();assert(await s.page.locator('#wxThemeMenu').isVisible());
  await s.masquer();await s.reprendre();assert.equal(await s.page.locator('#wxThemeMenu').isVisible(),false);
  await s.aller('Postes');await s.page.locator('#machines tbody tr').first().click({button:'right'});assert(await s.page.locator('#wxMenu').isVisible());
  await s.masquer();await s.reprendre();assert.equal(await s.page.locator('#wxMenu').isVisible(),false);
  await s.page.evaluate(()=>wxTracking.open([{...wxSource.current().hosts[0],package:'demo-archive'}]));await s.prete();
  await s.masquer();await s.vider();await s.page.evaluate(()=>document.querySelector('#trackRefresh').click());await s.prete();
  assert((await s.noms()).some(op=>['tasks','tracking'].includes(op)),'la lecture suivie doit continuer');
  assert.equal(await s.page.locator('#trackDialog').evaluate(n=>getComputedStyle(n).visibility),'hidden');
  await s.page.keyboard.press('Escape');await s.leve();
  assert(await s.page.locator('#trackDialog').isVisible());await s.page.locator('#trackClose').click();

  // Une composition non enregistrée reste aussi.
  await s.page.evaluate(()=>wxPresentation.open({title:'Essai',widgets:[{id:'a',title:'États',section:'Parc',type:'ring',value:8,caption:'8 postes',color:'#245bda',rows:[{label:'OK',value:8}]}]}));
  await s.masquer();await s.reprendre();assert(await s.page.locator('#wxPresentation').isVisible());
  await s.page.evaluate(()=>wxPresentation.close());

  // WAPTEXT muet : l’écran se couvre et se découvre quand même.
  await s.page.evaluate(()=>{muet=true});await s.vider();await s.masquer();await s.reprendre();assert.deepEqual(await s.noms(),['Mask']);
  assert.equal(await s.page.evaluate(()=>wxBusy()),false);
  await s.page.close();

  // Connexion en cours : la fenêtre attend sa réponse et la montre au retour.
  s=await ouvrir({relie:false});
  await s.page.locator('#apiOpen').click();await s.prete();await s.page.evaluate(()=>{tenir='connect'});await s.page.locator('#apiSubmit').click();
  await s.masquer();assert.equal(await s.page.evaluate(()=>document.querySelector('#apiDialog').open),true);
  await s.lacher();await s.reprendre();
  assert.equal(await s.page.evaluate(()=>wxSource.current().hosts.length),3);assert.equal(await s.page.locator('#apiDialog').isVisible(),false);
  await s.page.close();

  // Délai désactivé par défaut. Une journée ne masque rien.
  s=await ouvrir({horloge:true});
  assert.equal(await s.page.evaluate(()=>document.querySelector('#wxMaskDelay').value),'0');
  await s.page.clock.fastForward(8*60*MINUTE);await s.leve();
  // Le choix s’enregistre et vaut tout de suite. Bouger la souris repart de zéro.
  await s.aller('Reglages');const choix=s.page.locator('#wxMaskDelay');
  assert.deepEqual(await choix.locator('option').allInnerTexts(),['Désactivé','5 minutes','10 minutes','15 minutes','30 minutes']);
  assert.match(await s.page.locator('#wxMaskCard').innerText(),/Un envoi déjà parti continue\. Ce n’est pas un verrou, Windows garde ce rôle\./);
  if(process.env.WX_SCREENS){await choix.scrollIntoViewIfNeeded();await s.page.screenshot({path:path.join(process.env.WX_SCREENS,'Masque-reglage.png')})}
  await s.vider();await choix.selectOption('5');await s.prete();assert.deepEqual(await s.appels(),[{action:'SaveStyle',style:{mask:5}}]);
  await s.page.evaluate(()=>addEventListener('pointermove',e=>{souris={screenX:e.screenX,screenY:e.screenY}}));
  await s.page.clock.fastForward(4.5*MINUTE);await s.leve();await s.recevoir('pointermove',()=>s.page.mouse.move(200,300));
  await s.page.clock.fastForward(4.9*MINUTE);await s.leve();
  // Le survol rejoué par le navigateur sous une souris immobile ne compte pas.
  await s.page.evaluate(()=>dispatchEvent(new PointerEvent('pointermove',souris)));
  await s.vider();await s.page.clock.fastForward(.2*MINUTE);await s.couvert();assert.deepEqual(await s.appels(),[{action:'Mask'}]);
  // Le geste fait au moment où l’écran se couvre ne le découvre pas.
  await s.passer(400);await s.page.keyboard.press('a');await s.page.mouse.click(210,300);await s.couvert();
  // La sélection et les lectures sont là au retour, et le délai repart.
  await s.passer(160);await s.page.mouse.move(210,310);await s.couvert();await s.page.mouse.click(210,310);await s.leve();
  assert.equal(await s.page.evaluate(()=>wxSource.current().hosts.length),3);
  for(const geste of [()=>s.page.keyboard.press('F2'),()=>s.recevoir('wheel',()=>s.page.mouse.wheel(0,40)),()=>s.page.mouse.click(600,5)]){
   await s.page.clock.fastForward(4.5*MINUTE);await geste();await s.leve()
  }
  await s.page.clock.fastForward(4.9*MINUTE);await s.leve();await s.page.clock.fastForward(.2*MINUTE);await s.couvert();await s.passer(560);await s.reprendre();

  // Retour de veille : le premier geste couvre l’écran, il n’actionne rien.
  await s.aller('Reboot');await s.page.locator('#restart').focus();await s.vider();
  await s.page.clock.setSystemTime(new Date('2027-01-01T09:00:00'));await s.page.keyboard.press('Enter');
  await s.couvert();assert.deepEqual(await s.appels(),[{action:'Mask'}]);await s.passer(560);await s.reprendre();
  // Une horloge reculée ne prolonge pas le délai de plusieurs heures.
  await s.page.clock.setSystemTime(new Date('2026-12-31T20:00:00'));await s.passer(5*MINUTE);await s.passer(5.1*MINUTE);await s.couvert();await s.reprendre();
  // Le délai échoit pendant une opération : elle continue, son résultat attend.
  await s.aller('Accueil');await s.page.evaluate(()=>{tenir='Network'});await s.vider();await s.page.evaluate(()=>send('Network'));
  await s.page.clock.fastForward(5.1*MINUTE);await s.couvert();assert.equal(await s.page.evaluate(()=>wxBusy()),true);
  assert.deepEqual(await s.noms(),['Network','Mask']);await s.lacher();await s.passer(560);await s.reprendre();
  assert.match(await s.statut(),/Terminé/);
  // Une projection en plein écran reste affichée. Le délai repart à la sortie.
  await s.page.evaluate(()=>{Object.defineProperty(document,'fullscreenElement',{configurable:true,get:()=>document.body})});
  await s.page.clock.fastForward(60*MINUTE);await s.leve();await s.page.clock.fastForward(3*MINUTE);await s.leve();
  await s.page.evaluate(()=>{delete document.fullscreenElement;document.dispatchEvent(new Event('fullscreenchange'))});
  await s.page.clock.fastForward(4.8*MINUTE);await s.leve();await s.page.clock.fastForward(5*MINUTE);await s.couvert();await s.passer(560);await s.reprendre();
  // Un enregistrement refusé remet l’ancien choix et l’ancien délai.
  await s.aller('Reglages');await s.page.evaluate(()=>{refus='Dossier protégé.'});await choix.selectOption('0');await s.prete();
  assert.equal(await choix.inputValue(),'5');assert.match(await s.statut(),/Affichage non enregistré/);
  await s.page.clock.fastForward(5.1*MINUTE);await s.couvert();await s.passer(560);await s.reprendre();
  // Un profil importé sans délai le désactive, comme à l’ouverture.
  await s.page.evaluate(()=>{refus='';displayState.restore({theme:'light'})});assert.equal(await choix.inputValue(),'0');
  await s.page.clock.fastForward(60*MINUTE);await s.leve();
  await choix.selectOption('5');await s.prete();await choix.selectOption('0');await s.prete();
  await s.page.clock.fastForward(60*MINUTE);await s.leve();
  await s.page.close();

  // Le délai enregistré vaut dès l’ouverture. Couper la fonction retire tout.
  s=await ouvrir({horloge:true,style:{mask:10}});assert.equal(await s.page.evaluate(()=>document.querySelector('#wxMaskDelay').value),'10');
  await s.page.clock.fastForward(9.9*MINUTE);await s.leve();await s.page.clock.fastForward(.3*MINUTE);await s.couvert();await s.page.close();
  s=await ouvrir({horloge:true,style:{mask:5,disabled:['mask']}});
  assert.equal(await s.bouton.isVisible(),false);await s.vider();await s.page.keyboard.press('Control+Shift+M');await s.page.evaluate(()=>wxGarde.mask());
  await s.page.clock.fastForward(60*MINUTE);await s.leve();await s.page.keyboard.press('Control+Shift+M');await s.leve();assert.deepEqual(await s.appels(),[]);
  await s.aller('Reglages');assert.equal(await s.page.locator('#wxMaskCard').isVisible(),false);await s.page.close();

  // Lisible dans les deux thèmes et à toutes les tailles, sans animation.
  for(const theme of ['light','dark']){
   s=await ouvrir({style:{theme},relie:false});await s.masquer();
   for(const [width,height] of [[1920,1000],[900,640],[520,340],[320,480]]){
    await s.page.setViewportSize({width,height});
    assert.deepEqual(await s.rideau.evaluate(n=>{
     const r=n.getBoundingClientRect(),b=n.querySelector('button').getBoundingClientRect();
     return [Math.round(r.width)===innerWidth&&Math.round(r.height)===innerHeight,b.top>=0&&b.bottom<=innerHeight&&b.right<=innerWidth,getComputedStyle(n).animationName]
    }),[true,true,'none'],theme+' '+width)
   }
   const contrastes=await s.rideau.evaluate(n=>{
    const encre=document.createElement('canvas').getContext('2d'),lum=c=>{encre.fillStyle=c;encre.fillRect(0,0,1,1);
     return [...encre.getImageData(0,0,1,1).data].slice(0,3).map(x=>x/255).map(x=>x<=.04045?x/12.92:((x+.055)/1.055)**2.4).reduce((t,x,i)=>t+x*[.2126,.7152,.0722][i],0)};
    const fond=lum(getComputedStyle(n).backgroundColor);
    return [...n.querySelectorAll('h2,p,small')].map(t=>{const a=lum(getComputedStyle(t).color);return (Math.max(a,fond)+.05)/(Math.min(a,fond)+.05)})
   });
   assert(contrastes.every(c=>c>4.5),theme+' · '+contrastes);
   if(process.env.WX_SCREENS){await s.page.setViewportSize({width:1100,height:700});await s.page.screenshot({path:path.join(process.env.WX_SCREENS,'Masque-'+theme+'.png')})}
   await s.page.close()
  }
  assert.deepEqual(erreurs,[]);
  console.log('Masquage · contenu illisible, question annulée, envoi conservé, secrets effacés, reprise et délai vérifiés.')
 }finally{await browser.close()}
})().catch(error=>{console.error(error);process.exit(1)});
