'use strict';
// Confirmations, délai et erreurs. Le poste, le serveur et les réponses natives sont fictifs.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const goToPage=require('./navigation');
const {chromium}=require('playwright');
const target='P990001AA001001.wxdemo.invalid';
function bridge(target){
 const handlers=[];let op='';
 window.calls=[];window.faults=[];
 // next décrit la prochaine réponse native. held retient les réponses jusqu’à release().
 window.next=null;window.held=false;const waiting=[];
 window.release=()=>{window.held=false;waiting.splice(0).forEach(f=>f())};
 window.emit=data=>handlers.forEach(fn=>fn({data}));
 window.addEventListener('error',e=>window.faults.push(e.message));
 window.question=(operation,extra={})=>({operation,token:'jeton-'+operation,question:'Confirmer '+operation+' sur '+target+' ?',
  effects:['Première conséquence de '+operation+'.','Seconde conséquence.'],untouched:['Aucun autre poste n’est modifié.'],expires:119,...extra});
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')handlers.push(fn)},
  postMessage(v){
   window.calls.push(structuredClone(v));
   const given=v.action==='Init'||v.action==='SaveStyle'?null:window.next;
   if(given)window.next=null;
   const reply=(data={},rest={})=>{
    const send=()=>handlers.forEach(fn=>fn({data:{action:v.action,data,ok:!rest.error,error:'',...rest}}));
    if(window.held)waiting.push(send);else queueMicrotask(send)
   };
   if(given)return reply(given.data||{},{action:v.action==='Decision'?op:v.action,...given});
   const account=(id,label)=>({id,label,user:'DEMO\\'+label.toLowerCase(),default:id==='a',scopes:[]});
   switch(v.action){
    case 'Init':return reply({api:false,page:'Renommer',target,local:'PILOTE',accounts:[account('a','Assistance'),account('b','Annuaire')],active:'a',style:{theme:'light'}});
    case 'SaveStyle':case 'Copy':case 'Stop':return reply();
    case 'Taskbar':return;
    case 'FindName':return reply({CurrentDN:'CN=POSTE,OU=Demo,DC=wxdemo,DC=invalid',TargetDN:'OU=Demo,DC=wxdemo,DC=invalid',NewName:'P990001AA001013',MoveAfterRename:false,AlreadyThere:false,Reason:'Renommage seul.'});
    case 'Rename':case 'Move':case 'Restart':case 'StartService':case 'RestartService':
     op=v.action;return reply(window.question(op,window.extra||{}),{action:'Confirmation'});
    case 'Decision':
     if(!v.approved)return reply({},{action:op,error:'Opération annulée. Rien n’a été envoyé.',decision:'cancelled',effect:'none'});
     return reply({message:'Demande acceptée.',Confirmed:true,NewName:'P990001AA001013'},{action:op});
    case 'Service':return reply({state:'En cours',mode:'Automatique',path:'C:\\Demo\\service.exe'});
    case 'DeleteAccount':
     if(v.preview){window.calls.pop();return reply({waiting:[],usages:[{name:'Annuaire',kind:'Compte dédié',next:'Compte commun · DEMO\\\\assistance'}],seal:'e1'})}
     return reply({message:'Profil supprimé.',accounts:[account('a','Assistance')],active:'a'});
    // Les vues composées par Rust ne servent pas ici.
    case 'Studio':return reply({},{error:'Vue absente du banc.'});
    case 'Admin':return window.admin(v,reply)
   }
   window.faults.push('Demande inattendue '+v.action);reply({},{error:'Demande inattendue.'})
  }
 }
}
(async()=>{
 const html=fs.readFileSync(path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 const faults=[];
 try{
  const page=await browser.newPage({viewport:{width:1366,height:900},locale:'fr-FR'});
  page.setDefaultTimeout(15000);page.on('pageerror',e=>faults.push(e.message));
  page.on('request',r=>faults.push('Appel réseau '+r.url()));await page.route('**/*',r=>r.abort());
  // Horloge pilotée : le délai se vérifie sans attendre deux minutes.
  await page.clock.install({time:new Date('2026-12-31T08:00:00')});
  await page.setContent(html.replace('<script>',()=>'<script>('+bridge.toString()+')('+JSON.stringify(target)+')</script><script>'));
  const ready=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  const text=q=>page.innerText(q),seen=q=>page.isVisible(q);
  const status=()=>text('#status'),kind=()=>page.getAttribute('#footer','data-kind');
  const calls=()=>page.evaluate(()=>window.calls),last=async()=>(await calls()).at(-1);
  const decisions=async()=>(await calls()).filter(c=>c.action==='Decision').map(({approved,token})=>[token,approved]);
  const reset=()=>page.evaluate(()=>{window.calls.length=0;window.next=null;window.extra=null});
  const next=value=>page.evaluate(value=>{window.next=value},value);
  const lines=name=>page.locator('#confirmFacts [data-fact='+name+'] li').allInnerTexts();
  const shot=async name=>{if(process.env.WX_SCREENS)await page.screenshot({animations:'disabled',path:path.join(process.env.WX_SCREENS,name+'.png')})};
  const ask=async(where,button,extra={})=>{
   await reset();await page.evaluate(extra=>{window.extra=extra},extra);
   await goToPage(page,where);await page.click(button);await page.waitForSelector('#confirmDialog[open]')
  };
  const restart=extra=>ask('Reboot','#restart',extra);
  const approve=async()=>{await page.check('#confirmReviewed');await page.click('#approve')};
  // Horloge arrêtée : seul run() fait avancer le temps, même sur une machine chargée.
  const freeze=async()=>page.clock.pauseAt(await page.evaluate(()=>Date.now())+1000);
  const run=ms=>page.clock.runFor(ms);
  await ready();await freeze();

  // Les deux blocs viennent de Rust. Le rappel général de la page s’efface.
  await restart();
  assert.deepEqual(await page.locator('#confirmFacts h3').allInnerTexts(),['Ce qui va se passer','Ce qui ne se fera pas']);
  assert.deepEqual(await lines('does'),['Première conséquence de Restart.','Seconde conséquence.']);
  assert.deepEqual(await lines('spares'),['Aucun autre poste n’est modifié.']);
  assert.ok(!await seen('#confirmImpact'));
  assert.match(await page.getAttribute('#confirmDialog','aria-describedby'),/\bconfirmFacts\b/);
  assert.equal(await page.evaluate(()=>document.activeElement.id),'cancelConfirm','Annuler garde le focus');
  await shot('Confirmation');

  // Le délai avance chaque seconde. Trois annonces au plus pour un lecteur d’écran.
  const delay=()=>text('#confirmTime .wx-delay');
  assert.equal(await delay(),'Expire dans 1 min 59 s');
  assert.equal(await page.getAttribute('#confirmTime .wx-delay','role'),'timer');
  await page.evaluate(()=>{
   window.voices=[];const node=document.querySelector('#confirmTime [role=status]');
   new MutationObserver(()=>window.voices.push(node.textContent)).observe(node,{childList:true,characterData:true,subtree:true})
  });
  for(let left=118;left>0;left--){
   await run(1000);
   assert.equal(await delay(),'Expire dans '+(left<60?left+' s':'1 min '+String(left-60).padStart(2,'0')+' s'));
   if(left===31)assert.equal(await page.getAttribute('#confirmTime .wx-delay','data-soon'),'false')
  }
  assert.deepEqual(await page.evaluate(()=>window.voices),['Il reste une minute.','Il reste 30 secondes.','Il reste 10 secondes.']);
  assert.equal(await page.getAttribute('#confirmTime .wx-delay','data-soon'),'true');
  assert.deepEqual(await decisions(),[]);assert.ok(await seen('#confirmDialog'));
  // À zéro : fermeture, une seule réponse négative et une phrase claire.
  await run(1000);await ready();
  assert.ok(!await seen('#confirmDialog'));assert.deepEqual(await decisions(),[['jeton-Restart',false]]);
  assert.equal(await status(),'Confirmation expirée. Relancez la demande.');assert.equal(await kind(),'warn');
  await run(300000);assert.equal((await decisions()).length,1);

  // Un minuteur en retard ne laisse pas partir un accord périmé.
  await restart();await page.check('#confirmReviewed');
  await page.evaluate(()=>{
   const clock=Date.now,now=clock();Date.now=()=>now+130000;
   document.querySelector('#approve').click();Date.now=clock
  });
  await ready();assert.deepEqual(await decisions(),[['jeton-Restart',false]]);
  assert.equal(await status(),'Confirmation expirée. Relancez la demande.');
  // Un accord donné à temps part une seule fois. L’échéance passée ensuite ne change rien.
  await restart();await approve();await ready();await run(130000);
  assert.deepEqual(await decisions(),[['jeton-Restart',true]]);
  assert.equal(await status(),'Demande acceptée.');assert.equal(await kind(),'ok');

  // Une confirmation locale n’expire pas et garde son rappel.
  await goToPage(page,'Compte');await page.locator('#profiles').getByRole('button',{name:'Supprimer'}).last().click();
  await page.waitForSelector('#confirmDialog[open]');
  assert.ok(await seen('#confirmFacts'));assert.ok(!await seen('#confirmTime'));
  assert.match((await page.textContent('#confirmFacts')).replace(/\s+/g,' '),/Annuaire : compte dédié retiré\. Remplacé par : Compte commun · DEMO/);
  assert.equal(await page.locator('#confirmTime *').count(),0,'Rien ne reste de la confirmation précédente');
  await run(600000);assert.ok(await seen('#confirmDialog'));
  await reset();await approve();await ready();
  assert.deepEqual((await calls()).map(c=>c.action),['DeleteAccount']);
  // Une confirmation native sans durée garde son fonctionnement précédent.
  await restart({expires:undefined,effects:undefined,untouched:undefined});
  assert.ok(await seen('#confirmImpact'));assert.ok(!await seen('#confirmTime'));
  await run(200000);assert.ok(await seen('#confirmDialog'));

  // Annuler est un choix : ton neutre, aucun bouton.
  await page.click('#cancelConfirm');await ready();
  assert.deepEqual(await decisions(),[['jeton-Restart',false]]);
  assert.equal(await status(),'Opération annulée. Rien n’a été envoyé.');assert.equal(await kind(),'info');
  assert.ok(!await seen('#footerAction'));

  // Avant et après, puis le compte utilisé : tout vient de Rust, rien n’est complété par la page.
  const cells=()=>page.locator('#confirmFacts .wx-changes tbody tr').evaluateAll(rows=>rows.map(r=>[...r.cells].map(c=>c.textContent)));
  await restart({operator:'EXEMPLE\\c.martin · session Windows',changes:[{label:'Unité',before:'Achats\nOU=Achats,DC=exemple',after:'<b>Études</b>'},
   {label:'Nom',before:'PC-01'},{label:'',before:'a',after:'b'},null]});
  assert.deepEqual(await cells(),[['Unité','Achats\nOU=Achats,DC=exemple','<b>Études</b>']]);
  assert.equal(await text('#confirmFacts .wx-who'),'Compte utilisé · EXEMPLE\\c.martin · session Windows');
  assert.deepEqual(await lines('does'),['Première conséquence de Restart.','Seconde conséquence.']);
  assert.ok(await page.locator('#confirmFacts td').first().evaluate(n=>n.getClientRects()[0].height>parseFloat(getComputedStyle(n).fontSize)*2),'Le chemin passe à la ligne sous le nom');
  await shot('confirmation-avant-apres');await page.click('#cancelConfirm');await ready();
  await restart();assert.deepEqual(await cells(),[]);assert.equal(await page.locator('#confirmFacts .wx-who').count(),0);await page.click('#cancelConfirm');await ready();

  // La phrase suit l’état fourni par Rust, jamais la cause seule.
  const failed=async(effect,error,extra={})=>{
   await restart();await page.check('#confirmReviewed');await next({error,effect,...extra});
   await page.click('#approve');await ready();return [await status(),await kind()]
  };
  assert.deepEqual(await failed('none','Le poste ne répond pas.'),['Redémarrage non effectué, rien n’a été envoyé. Le poste ne répond pas.','error']);
  assert.deepEqual(await failed('refused','Accès refusé par Windows.'),['Redémarrage refusé, rien n’a été modifié. Accès refusé par Windows.','error']);
  assert.deepEqual(await failed('partial','Le suivi s’est arrêté.'),['Redémarrage fait en partie. Le suivi s’est arrêté.','warn']);
  for(const promise of ['Rien n’a été envoyé.','Aucune modification envoyée.','Aucune commande n’a été envoyée.','Rien n’a été modifié.']){
   const [said,tone]=await failed('uncertain','Liaison perdue. '+promise);
   assert.equal(said,'Redémarrage à vérifier. Liaison perdue.',promise);assert.equal(tone,'warn')
  }
  // Le suivi affiché dans la page reprend la phrase de la barre. Sans demande, il ne promet rien.
  assert.equal(await text('#rebootStatus'),'Redémarrage à vérifier. Liaison perdue.');
  await page.fill('#target','autre-poste.wxdemo.invalid');
  assert.equal(await text('#rebootStatus'),'Aucune demande suivie.');await page.fill('#target',target);
  // Sans état, la page n’ajoute aucune promesse.
  assert.deepEqual(await failed(undefined,'Réponse inattendue du poste.'),['Réponse inattendue du poste.','error']);
  // Une cause qui nomme déjà l’opération ne reçoit pas un second titre.
  assert.deepEqual(await failed('none','Redémarrage impossible sur le poste local.'),['Redémarrage impossible sur le poste local. Rien n’a été envoyé.','error']);
  // Réussite incomplète : le poste a répondu, le résultat reste à relire.
  await restart();await page.check('#confirmReviewed');
  await next({data:{message:'Demande acceptée. Le poste n’a pas confirmé son retour.'},effect:'partial'});
  await page.click('#approve');await ready();assert.equal(await kind(),'warn');
  assert.equal(await status(),'Demande acceptée. Le poste n’a pas confirmé son retour.');

  // Rust n’a plus la demande : sa réponse libère la page, qui ne conclut rien sur l’effet.
  const lost='Aucune opération en attente de confirmation. Relisez l’état avant de recommencer.';
  assert.deepEqual(await failed(undefined,lost,{action:'Decision'}),[lost,'error']);
  assert.ok(!await page.evaluate(()=>window.wxBusy()));
  // Reçue hors de toute confirmation, la même réponse ne ferme pas une lecture en cours.
  await goToPage(page,'Service');await page.evaluate(()=>{window.held=true});await page.click('[data-job=Service]');
  await page.evaluate(error=>window.emit({action:'Decision',ok:false,data:{},error}),lost);
  assert.ok(await page.evaluate(()=>window.wxBusy()));
  await page.evaluate(()=>window.release());await ready();assert.equal(await text('#serviceState'),'En cours');

  // Lectures : ce qui n’a pas abouti, puis la cause.
  await goToPage(page,'Service');await next({error:'Accès refusé par Windows.'});await page.click('[data-job=Service]');await ready();
  assert.equal(await status(),'Lecture du service non terminée. Accès refusé par Windows.');assert.equal(await kind(),'error');

  // La prochaine action ouvre l’écran existant. Sans famille connue, aucun bouton.
  assert.ok(!await seen('#footerAction'));
  const offered=async(next,label)=>{
   await failed('none','Cause fictive.',{next});
   assert.equal(await text('#footerAction'),label,next);await page.click('#footerAction')
  };
  await offered('feature','Ouvrir les réglages');
  assert.ok(await page.locator('#wxFeatures').evaluate(n=>n.open&&n.checkVisibility()));
  await offered('account','Ouvrir Comptes');assert.ok(await seen('#Compte'));
  await failed('none','Cause fictive.',{next:'inconnue'});assert.ok(!await seen('#footerAction'));
  // Nom ou destination modifiés entre-temps : la vérification repart, pas l’écriture.
  await goToPage(page,'Renommer');await page.click('#findName');await ready();
  await page.click('#rename');await page.waitForSelector('#confirmDialog[open]');await page.check('#confirmReviewed');
  await next({error:'Le nom proposé a changé.',effect:'none',next:'plan'});await page.click('#approve');await ready();
  assert.equal(await text('#peInfo'),await status(),'La vue et la barre disent la même chose');
  assert.equal(await status(),'Renommage non effectué, rien n’a été envoyé. Le nom proposé a changé.');
  assert.equal(await text('#footerAction'),'Relancer la vérification');await reset();
  await page.click('#footerAction');await ready();
  assert.deepEqual((await calls()).map(c=>c.action),['FindName']);assert.ok(!await seen('#confirmDialog'));

  // Pendant le travail, la barre dit la nature de l’opération et le temps écoulé.
  const work=()=>text('#statusWork');
  // Une lecture en tâche de fond montre sa durée dans la barre d’état, pas ici.
  await goToPage(page,'Service');await page.evaluate(()=>{window.held=true});await page.click('[data-job=Service]');
  await run(3300);assert.ok(!await seen('#statusWork'));assert.match(await text('#barReads'),/3 s/);
  await page.evaluate(()=>window.release());await ready();
  await goToPage(page,'Renommer');await page.evaluate(()=>{window.held=true});await page.click('#findName');
  assert.ok(!await seen('#statusWork'),'Rien pour une réponse immédiate');
  await run(3300);assert.equal(await work(),'Lecture · 3 s');
  await run(62000);assert.equal(await work(),'Lecture · 1 min 05 s');
  await page.evaluate(()=>window.release());await ready();assert.ok(!await seen('#statusWork'));
  await goToPage(page,'Reboot');await page.evaluate(()=>{window.held=true});await page.click('#restart');
  await run(700);assert.ok(!await seen('#statusWork'),'Rien avant une seconde');
  await run(1600);assert.equal(await work(),'Contrôle · 2 s','Rien ne part avant l’accord');
  await page.evaluate(()=>window.release());await page.waitForSelector('#confirmDialog[open]');
  await run(1000);assert.equal(await page.textContent('#statusWork'),'En attente de votre accord');
  await page.check('#confirmReviewed');await page.evaluate(()=>{window.held=true});await page.click('#approve');
  await run(4300);assert.equal(await work(),'Écriture · 4 s');
  await page.evaluate(()=>window.release());await ready();assert.ok(!await seen('#statusWork'));

  // Déploiement : même forme et même délai dans sa propre fenêtre.
  await page.evaluate(()=>{
   const hosts=[1,2,3].map(i=>({uuid:'00000000-0000-4000-8000-00000000000'+i,name:'DEMO'+i,fqdn:'demo'+i+'.wxdemo.invalid'}));
   window.wxGetSelection=()=>hosts;
   window.admin=(v,reply)=>{
    if(v.op==='Capabilities')return reply({available:true,actions:['install','remove','auditPackage','audit','update','upgrade'],version:'2.7.0'});
    if(v.op==='Deploy')return reply({op:v.operation,package:v.package,targets:hosts,count:3,question:'Installer demo-outil sur 3 postes ?',token:'lot',
     effects:['L’installation est demandée aux agents des 3 postes.'],untouched:['Aucun poste hors de cette liste ne reçoit de demande.'],...window.extra||{expires:180}});
    if(v.op==='DeployConfirm')return reply({op:'install',package:'demo-outil',sent:3,skipped:0,unknown:0,failed:0,rows:hosts.map(h=>({...h,status:'sent'}))})
   };
   window.dispatchEvent(new Event('wxSelection'))
  });
  await reset();await goToPage(page,'deploiement');await page.click('#deploy-check');await ready();
  const prepare=async(extra=null)=>{
   await reset();await page.evaluate(extra=>{window.extra=extra},extra);await page.fill('#deploy-package','demo-outil');
   await page.click('#deploy-prepare');await page.waitForSelector('#deploy-confirm[open]')
  };
  const sent=async()=>(await calls()).filter(c=>c.op==='DeployConfirm').length,area='#deploiement';
  const lot='#deploy-confirm ';
  await prepare();
  assert.deepEqual(await page.locator(lot+'.wx-fact h3').allInnerTexts(),['Ce qui va se passer','Ce qui ne se fera pas']);
  assert.deepEqual(await page.locator(lot+'.wx-fact li').allInnerTexts(),['L’installation est demandée aux agents des 3 postes.','Aucun poste hors de cette liste ne reçoit de demande.']);
  assert.doesNotMatch(await text('#deploy-confirm'),/Envoi réel à l’agent/);
  assert.equal(await text(lot+'.wx-delay'),'Expire dans 3 min 00 s');await shot('Confirmation-lot');
  await page.fill('#deploy-number','3');await run(179000);assert.equal(await text(lot+'.wx-delay'),'Expire dans 1 s');
  await run(1000);assert.ok(!await seen('#deploy-confirm'));assert.equal(await sent(),0);
  assert.equal(await status(),'Confirmation expirée. Relancez la demande.');assert.equal(await kind(),'warn');
  assert.match(await text(area),/Confirmation expirée\. Relancez la demande\./);
  // Le minuteur s’arrête avec la fenêtre.
  await prepare();await page.locator('#deploy-confirm').getByRole('button',{name:'Annuler'}).click();
  await page.evaluate(()=>window.wxNotice('Message suivant.','ok'));await run(400000);
  assert.equal(await status(),'Message suivant.');assert.equal(await sent(),0);
  // Accord cliqué après l’échéance, minuteur en retard : aucun envoi.
  await prepare();await page.fill('#deploy-number','3');
  await page.evaluate(()=>{
   const clock=Date.now,now=clock();Date.now=()=>now+181000;
   document.querySelector('#deploy-send').click();Date.now=clock
  });
  assert.ok(!await seen('#deploy-confirm'));assert.equal(await sent(),0);
  assert.equal(await status(),'Confirmation expirée. Relancez la demande.');
  // Un échec avant l’envoi ne renvoie pas au journal. Un doute y renvoie toujours.
  const refused=async(effect,error)=>{
   await prepare();await page.fill('#deploy-number','3');await next({error,effect});
   await page.click('#deploy-send');await ready();return text(area)
  };
  const journal=/Vérifiez le journal WAPT avant toute relance/;
  let shown=await refused('none','Client WAPT introuvable.');
  assert.match(shown,/Envoi non effectué, rien n’a été envoyé\. Client WAPT introuvable\./);assert.doesNotMatch(shown,journal);
  shown=await refused('uncertain','Liaison perdue. Rien n’a été envoyé.');
  assert.match(shown,journal);assert.match(await status(),/^Envoi à vérifier\. Liaison perdue\.$/);
  assert.doesNotMatch(shown,/rien n’a été envoyé/i);
  shown=await refused(undefined,'Réponse illisible.');assert.match(shown,journal);
  // Sans description native, l’ancien rappel reste affiché.
  await prepare({effects:[],untouched:[]});
  assert.match(await text('#deploy-confirm'),/Envoi réel à l’agent/);assert.equal(await page.locator(lot+'.wx-delay').count(),0);
  await page.keyboard.press('Escape');

  // WADS et droits WAPT confirment dans leur propre fenêtre : même forme, même délai, mêmes phrases.
  await page.evaluate(()=>{
   const told={effects:['Ce qui change.'],untouched:['Ce qui reste.']},before=window.admin;
   const rows=uuids=>uuids.map((uuid,i)=>({uuid,name:'DEMO'+(i+1),mac:'02:00:11:22:33:0'+i,state:'idle',config:''}));
   const accounts=[{id:2,name:'Alice',locked:'',rights:{view:'allow'},scopes:{}}],rights=[['view','Consulter le parc']];
   window.admin=(v,reply)=>{
    if(v.op==='ImagingList')return reply({configs:[{id:7,name:'Socle',iso:'Demo.iso',image:'WADS/Demo.iso'}],winpe:true,images:['WADS/Demo.iso'],total:3,waiting:0,targets:rows(v.uuids)});
    if(v.op==='ImagingPrepare')return reply({token:'wads',mode:v.mode,count:3,config:'Socle',iso:'Demo.iso',answer:'REINSTALLER 3 TEST',targets:rows(v.uuids),expires:119,...window.extra||told});
    if(v.op==='ImagingDiscard')return reply();
    if(v.op==='PermissionsList')return reply({accounts,rights});
    if(v.op==='PermissionsPreview')return reply({name:'Alice',token:'droits',diff:[{code:'view',title:'Consulter le parc',before:'allow',after:'deny'}],expires:119,...window.extra||told});
    before(v,reply)
   }
  });
  const windows=[{name:'WADS',box:'#imaging-confirm',view:'#imaging-status',send:'#imaging-submit',op:'ImagingConfirm',title:'Demande WADS',old:/fiche\(s\) à créer/,
   async open(){
    await goToPage(page,'wads');await page.click('#imaging-load');await ready();
    await page.selectOption('#imaging-config','7');await page.click('#imaging-schedule')
   },
   async agree(){await page.check('#imaging-check');await page.fill('#imaging-answer','REINSTALLER 3 TEST')}
  },{name:'Droits',box:'#perm-confirm',view:'#perm-status',send:'#perm-apply',op:'PermissionsApply',title:'Modification des droits',old:/expire après trois minutes/,
   async open(){
    await goToPage(page,'acl');
    if(await page.isEnabled('#perm-load')){await page.click('#perm-load');await ready();await page.selectOption('#perm-right-view','deny')}
    await page.click('#perm-preview')
   },
   agree:()=>page.fill('#perm-answer','Alice')
  }];
  for(const w of windows){
   const open=async(extra=null)=>{
    await reset();await page.evaluate(extra=>{window.extra=extra},extra);await w.open();await page.waitForSelector(w.box+'[open]')
   };
   const count=async()=>(await calls()).filter(c=>c.op===w.op).length,left=()=>text(w.box+' .wx-delay');
   await open();
   assert.deepEqual(await page.locator(w.box+' .wx-fact li').allInnerTexts(),['Ce qui change.','Ce qui reste.'],w.name);
   assert.doesNotMatch(await text(w.box),w.old);assert.equal(await left(),'Expire dans 1 min 59 s',w.name);await shot('Confirmation-'+w.name);
   assert.ok(await page.evaluate(q=>document.getElementById(document.querySelector(q).getAttribute('aria-describedby'))?.matches('.wx-facts'),w.box),'Listes lues avec la fenêtre');
   await w.agree();await run(118000);assert.equal(await left(),'Expire dans 1 s',w.name);
   await run(1000);assert.ok(!await seen(w.box),w.name);assert.equal(await count(),0,w.name);
   assert.equal(await text(w.view),'Confirmation expirée. Relancez la demande.',w.name);
   assert.equal(await status(),'Confirmation expirée. Relancez la demande.',w.name);assert.equal(await kind(),'warn');
   // Accord cliqué après l’échéance, puis fenêtre annulée : aucun envoi et aucun message en retard.
   await open();await w.agree();
   await page.evaluate(send=>{const clock=Date.now,now=clock();Date.now=()=>now+121000;document.querySelector(send).click();Date.now=clock},w.send);
   assert.ok(!await seen(w.box),w.name);assert.equal(await count(),0,w.name);
   await open();await page.keyboard.press('Escape');await ready();
   await page.evaluate(()=>window.wxNotice('Message suivant.','ok'));await run(200000);
   assert.equal(await status(),'Message suivant.',w.name);assert.equal(await count(),0,w.name);
   // La phrase suit l’état fourni par Rust, dans la vue comme dans la barre.
   for(const [effect,said] of [['uncertain',' à vérifier. Liaison perdue.'],['none',' non effectuée, rien n’a été envoyé. Liaison perdue.']]){
    await open();await w.agree();await next({error:'Liaison perdue. Rien n’a été envoyé.',effect});await page.click(w.send);await ready();
    assert.equal(await count(),1,w.name);assert.equal(await status(),w.title+said,w.name);
    assert.ok((await text(w.view)).startsWith(w.title+said),w.name+' · '+await text(w.view))
   }
   // Sans texte natif, l’ancien rappel reste affiché et la durée aussi.
   await open({});assert.match(await text(w.box),w.old,w.name);assert.equal(await page.locator(w.box+' .wx-fact').count(),0);
   assert.equal(await left(),'Expire dans 1 min 59 s',w.name);await page.keyboard.press('Escape');await ready()
  }

  // Petite fenêtre et textes longs : le titre, le délai et le bouton sont visibles dès l’ouverture.
  await page.setViewportSize({width:800,height:530});
  const long={effects:Array(4).fill('Une conséquence assez longue pour occuper toute la largeur de cette fenêtre.'),
   untouched:Array(4).fill('Un élément laissé en place, décrit lui aussi sur toute la largeur.'),expires:119};
  const framed=(box,send)=>page.evaluate(([box,send])=>{
   const d=document.querySelector(box),frame=d.getBoundingClientRect(),shown=q=>{const r=d.querySelector(q).getBoundingClientRect();return r.top>=frame.top&&r.bottom<=frame.bottom};
   return {defile:d.scrollHeight>d.clientHeight+1,titre:shown('h2'),delai:shown('.wx-delay'),bouton:shown(send)}
  },[box,send]);
  const whole={defile:true,titre:true,delai:true,bouton:true};
  await restart(long);assert.deepEqual(await framed('#confirmDialog','#approve'),whole);await page.keyboard.press('Escape');await ready();
  await goToPage(page,'deploiement');await page.setViewportSize({width:800,height:450});
  await prepare(long);assert.deepEqual(await framed('#deploy-confirm','#deploy-send'),whole);await page.keyboard.press('Escape');
  await page.setViewportSize({width:800,height:530});
  for(const w of windows){
   await reset();await page.evaluate(extra=>{window.extra=extra},long);await w.open();await page.waitForSelector(w.box+'[open]');
   assert.deepEqual(await framed(w.box,w.send),whole,w.name);await shot('Petite-'+w.name);
   // Le champ atteint au clavier ne passe pas sous la ligne des boutons.
   await page.keyboard.press('Shift+Tab');
   assert.ok(await page.evaluate(()=>{const n=document.activeElement,r=n.getBoundingClientRect();return n.matches('input')&&document.elementFromPoint(r.left+r.width/2,r.bottom-3)===n}),w.name);
   await page.keyboard.press('Escape');await ready()
  }
  assert.deepEqual(await page.evaluate(()=>window.faults),[]);assert.deepEqual(faults,[]);
  console.log('Confirmations · effets, délai, accord périmé, erreurs, prochaine action et durée.')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
