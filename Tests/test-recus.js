'use strict';
// Reçus des envois directs. Moteur fictif, aucun réseau ni poste réel.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict'),{chromium}=require('playwright');
function bridge(){
 const handlers=[],server='https://essai.exemple.invalid',windowsUser='pilote';
 const uuid=i=>'11111111-2222-4333-a111-'+String(i).padStart(12,'0');
 const hosts=()=>Array.from({length:6},(_,i)=>({name:'POSTE-'+(i+1),fqdn:'poste-'+(i+1)+'.exemple.invalid',uuid:uuid(i+1),reachable:true,status:'OK',os:'Windows 11'}));
 let revision=0;
 window.requests=[];window.messages=[];
 window.item=(more={})=>({id:'1893456000000000001',op:'install',label:'Installer le paquet',package:'outil',date:'30/12/2026 14:05',total:3,left:2,
  names:['POSTE-1','POSTE-2 <img src=x>'],missing:0,live:false,interrupted:true,expired:false,read:null,mute:false,checkable:true,removable:false,...more});
 window.sends=(items=[],more={})=>({items,foreign:0,unreadable:false,unavailable:false,...more});
 window.engine=window.sends([window.item()]);
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')handlers.push(fn)},
  postMessage(v){
   const {action,op,...params}=v;requests.push(op||action);messages.push(structuredClone(v));
   const answer=(data={},ok=true,error='')=>setTimeout(()=>handlers.forEach(fn=>fn({data:{action,data:structuredClone(data),ok,error}})),5);
   if(action==='Init')return answer({api:true,page:'Postes',accounts:[],active:'',style:{theme:'light',disabled:window.off||[]},connection:{server,windowsUser}});
   if(action==='Api'&&op==='probe')return answer({server,windowsUser});
   if(action==='Api'&&(op==='connect'||op==='hosts'))
    return answer({server,user:windowsUser,hosts:hosts(),stamp:'31/12/2026 08:00',revision:++revision,sends:window.engine});
   if(action==='ApiLogout')return answer();
   if(action==='SaveStyle')return answer({style:v.style??{}});
   // Le Suivi lit le journal de la session en s’ouvrant.
   if(action==='Studio')return answer({module:v.module,revision:v.revision,html:'<p>Journal fictif</p>'});
   if(action!=='Admin'){window.unexpected=action;return answer({},false,'Action imprévue')}
   if(op==='Capabilities')return answer({available:true,actions:['install','remove','auditPackage','audit','update','upgrade'],version:'2.6.1.17901'});
   if(op==='Deploy'){
    const held=new Set(engine.items.flatMap(i=>i.left===2?[uuid(1),uuid(2)]:i.left===1?[uuid(2)]:[])),stuck=params.uuids.filter(id=>held.has(id));
    if(stuck.length)return answer({blocked:true,confirmed:false,live:!!window.running,op:params.operation,package:params.package,count:stuck.length,uuids:stuck,
     message:'Un envoi du même paquet attend une relecture sur '+stuck.length+' poste(s). Relisez les états avant de préparer un nouvel envoi. Rien n’a été envoyé.'});
    const targets=hosts().filter(h=>params.uuids.includes(h.uuid));
    return answer({op:params.operation,package:params.package,count:targets.length,targets,question:'Installer outil ?',token:'jeton'})
   }
   if(op==='DeployConfirm'){
    window.engine=window.sends([window.item({id:'7',interrupted:false,total:1,left:1,names:['POSTE-3']})]);
    return answer({op:'install',package:'outil',count:1,sent:1,failed:0,unknown:0,skipped:0,rows:[{...hosts()[2],status:'sent',detail:'ok',emitted:true}],message:'fin',sends:window.engine})
   }
   if(op==='SendsRead'){
    const left=window.leave??1;
    window.engine=left?window.sends([window.item({left,names:['POSTE-2'],read:'31/12/2026 08:01',removable:true})]):window.sends();
    return answer({lifted:2-left,left,failed:0,unread:0,verified:window.proved??['outil'],confirmed:!left,message:(2-left)+' postes confirmés · '+left+' poste encore à vérifier.',sends:window.engine})
   }
   if(op==='SendsPurge')return answer({token:'retrait',question:'Retirer 1 reçu sans résultat confirmé sur 1 poste ?',message:'Vérifiez avant de retirer.'});
   if(op==='SendsPurgeConfirm'){window.engine=window.sends();return answer({message:'Reçus retirés. Aucune demande envoyée.',sends:window.engine})}
   window.unexpected=op;answer({},false,'Demande imprévue')
  }
 }
}
(async()=>{
 const html=fs.readFileSync(path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true}),errors=[];
 async function open(before=()=>{}){
  const page=await browser.newPage({viewport:{width:1250,height:900},locale:'fr-FR'});
  page.setDefaultTimeout(5000);page.on('pageerror',e=>errors.push(e.message));
  await page.route('**/*',r=>{errors.push(r.request().url());return r.abort()});
  await page.setContent(html.replace('<script>',()=>'<script>('+bridge.toString()+')();('+before.toString()+')()</script><script>'));
  await page.waitForFunction(()=>window.wxSends&&requests.includes('probe')&&!window.wxBusy());
  return page
 }
 const login=async page=>{
  await page.evaluate(()=>wxSource.hosts(()=>{}));await page.click('#apiSubmit');
  await page.waitForFunction(()=>window.wxSource.current()?.hosts.length===6&&!window.wxBusy());
 };
 const idle=page=>page.waitForFunction(()=>!window.wxBusy());
 const asked=page=>page.evaluate(()=>requests.filter(r=>!['Init','probe','Studio'].includes(r)));
 try{
  let page=await open();
  const banner=()=>page.locator('#sends-banner'),card=()=>page.locator('#sends-card'),go=async id=>{await page.evaluate(id=>show(id),id);await idle(page)},on=()=>page.evaluate(()=>document.body.dataset.page);
  assert(await banner().isHidden(),'Bandeau avant la connexion');
  await login(page);
  // Fermeture brutale : le bandeau attend le technicien, rien ne part seul.
  assert.match(await banner().innerText(),/Un envoi n’a pas de fin connue/);
  assert.match(await banner().innerText(),/Installer le paquet outil · 30\/12\/2026 14:05 · [^·]+ · 2 postes à vérifier\./);
  assert.match(await banner().innerText(),/Rien ne repart tout seul/);
  assert.deepEqual(await asked(page),['connect']);
  assert.equal(await page.evaluate(()=>wxPostes.selected().length),0,'Sélection restaurée après la coupure');
  await page.click('#sends-later');assert(await banner().isHidden());
  await page.evaluate(()=>wxSource.hosts(()=>{},true));await idle(page);
  assert(await banner().isHidden(),'Bandeau revenu après « Plus tard »');
  // Les reçus sont dans le Suivi, avec leurs états à relire.
  await page.evaluate(()=>wxSends.show());await idle(page);assert.equal(await on(),'Operations');
  assert.match(await card().innerText(),/Fin inconnue/);assert.match(await card().innerText(),/2 postes à vérifier sur 3/);
  assert.equal(await page.locator('#sends-card img').count(),0);
  const remove=page.locator('[data-send]');assert(await remove.isDisabled());assert.match(await remove.getAttribute('title'),/Relisez d’abord/);
  for(const width of [1250,520]){
   await page.setViewportSize({width,height:900});
   assert.ok(await card().evaluate(n=>n.scrollWidth<=n.clientWidth+1),'Carte trop large à '+width);
  }
  await page.setViewportSize({width:1250,height:900});

  // Préparation bloquée pour les mêmes postes : phrase claire, relecture, aucun aperçu.
  await go('deploiement');await page.evaluate(()=>wxPostes.useBatch([0,1,2],wxSource.current().revision));
  await page.click('#deploy-check');await page.fill('#deploy-package','outil');await page.click('#deploy-prepare');await idle(page);
  const note=page.locator('#deploiement .note.warning').filter({hasText:'attend une relecture'});
  assert.match(await note.innerText(),/Rien n’a été envoyé/);
  assert(await page.locator('#deploy-confirm').isHidden());assert(await page.locator('#deploy-read').isVisible());
  await page.click('#deploy-others');
  assert.deepEqual(await page.evaluate(()=>wxPostes.selected().map(h=>h.name)),['POSTE-3']);
  await page.evaluate(()=>wxPostes.useBatch([0,1,2],wxSource.current().revision));
  await page.click('#deploy-prepare');await idle(page);await page.click('#deploy-read');await idle(page);
  // Un poste reste à vérifier : le refus reste affiché, le reçu devient retirable.
  assert(await note.isVisible());assert.match(await card().innerText(),/Relu le\s31\/12\/2026 08:01/);
  assert.equal(await page.locator('#footer').getAttribute('data-kind'),'warn','Pied de page vert avec un poste à vérifier');
  await page.evaluate(()=>window.leave=0);await page.click('#deploy-read');await idle(page);
  // Plus rien à vérifier : la carte propose seulement la suite de l’installation vérifiée.
  assert.match(await card().innerText(),/Envois vérifiés[\s\S]*Installation vérifiée · outil[\s\S]*Revenir à la version d’avant…/);assert.equal(await page.locator('#sends-read').count(),0);
  assert.match(await page.locator('#deploiement .note.success').innerText(),/Envois vérifiés/);
  assert.deepEqual((await asked(page)).slice(2),['Capabilities','Deploy','Deploy','SendsRead','SendsRead'],'Envoi ou reprise non demandé');

  // Envoi accepté : la carte suit le reçu rendu par Rust.
  await page.evaluate(()=>wxPostes.useBatch([2],wxSource.current().revision));
  await page.click('#deploy-prepare');await page.fill('#deploy-number','1');await page.click('#deploy-send');await idle(page);
  assert.equal(await on(),'Operations');assert(await card().isVisible());
  assert.match(await card().innerText(),/POSTE-3/);assert.doesNotMatch(await card().innerText(),/Fin inconnue/);
  assert(await banner().isHidden());

  // Envoi mené par une autre fenêtre : rien à relire, attendre.
  await page.evaluate(()=>{window.running=true;window.engine=window.sends([window.item({live:true,interrupted:false})]);wxSource.hosts(()=>{},true)});await idle(page);
  assert.match(await card().innerText(),/En cours dans une autre fenêtre/);assert(await page.locator('#sends-read').isDisabled());
  await go('deploiement');await page.evaluate(()=>wxPostes.useBatch([0],wxSource.current().revision));
  await page.click('#deploy-prepare');await idle(page);assert(await note.isVisible());
  assert.equal(await page.locator('#deploy-read,#deploy-others').count(),0);

  // Retrait à la main : la question vient de Rust, annuler n’envoie rien.
  await page.evaluate(()=>{window.running=false;window.leave=1;window.engine=window.sends([window.item({id:'9',expired:true,removable:true,interrupted:false})]);wxSource.hosts(()=>{},true)});await idle(page);
  assert.match(await banner().innerText(),/Un reçu d’envoi a plus de sept jours/);await page.click('#sends-see');await idle(page);assert.equal(await on(),'Operations');
  await remove.click();await page.waitForSelector('#confirmDialog[open]');
  assert.match(await page.locator('#confirmText').innerText(),/Retirer 1 reçu sans résultat confirmé/);
  await page.click('#cancelConfirm');assert(await card().isVisible());
  assert(!(await asked(page)).includes('SendsPurgeConfirm'));
  await remove.click();await page.waitForSelector('#confirmDialog[open]');await page.click('#approve');await idle(page);
  // Le numéro et la cible du bandeau accompagnent toute demande de la page.
  const {rid,target,...retrait}=await page.evaluate(()=>messages.at(-1));
  assert.deepEqual(retrait,{action:'Admin',op:'SendsPurgeConfirm',token:'retrait',answer:'Retirer 1 reçu sans résultat confirmé sur 1 poste ?'});
  // La suite d’une installation vérifiée reste affichée, sans rien à vérifier.
  assert.equal(await page.locator('#sends-read').count(),0);assert(await banner().isHidden());

  // Profil illisible, place prise par un autre compte, déconnexion.
  await page.evaluate(()=>{window.engine=window.sends([],{unreadable:true});wxSource.hosts(()=>{},true)});await idle(page);
  assert.match(await banner().innerText(),/illisibles/);assert.equal(await page.locator('#sends-reload').count(),0);
  await page.click('#sends-drop');await page.waitForSelector('#confirmDialog[open]');
  assert.equal(await page.evaluate(()=>messages.at(-1).unreadable),true);await page.click('#cancelConfirm');
  await page.evaluate(()=>{window.engine=window.sends([],{foreign:2});wxSource.hosts(()=>{},true)});await idle(page);
  assert(await banner().isHidden());assert.match(await card().innerText(),/2 reçus périmés d’un autre compte/);
  await page.evaluate(()=>{window.engine=window.sends([],{unavailable:true});wxSource.hosts(()=>{},true)});await idle(page);
  assert.match(await card().innerText(),/envois directs sont refusés/);
  await page.evaluate(()=>window.wxSource.logout?.()??send('ApiLogout'));await idle(page);
  assert(await card().isHidden()&&await banner().isHidden());
  assert.equal(await page.evaluate(()=>window.unexpected),undefined);await page.close();

  // Depuis le bandeau : le parc d’abord, les états ensuite.
  page=await open();await login(page);await page.click('#sends-reload');
  await page.waitForFunction(()=>requests.at(-1)==='SendsRead'&&!window.wxBusy());
  assert.deepEqual(await asked(page),['connect','hosts','SendsRead']);
  assert(await banner().isHidden(),'Bandeau après relecture');
  assert.equal(await page.evaluate(()=>wxPostes.selected().length),0);
  // Un reçu coupé avant tout envoi disparaît à la relecture. Rien n’a été installé, rien n’est dit vérifié.
  await page.evaluate(()=>{window.engine=window.sends([window.item({id:'11'})]);window.leave=0;window.proved=[];wxSource.hosts(()=>{},true)});await idle(page);
  await page.evaluate(()=>window.wxSends.read());await idle(page);
  assert.doesNotMatch(await card().textContent(),/Installation vérifiée/);
  await page.close();

  // Suivi coupé dans les réglages : les reçus restent devant l’action à envoyer.
  page=await open(()=>{window.off=['Operations']});await login(page);await page.click('#sends-see');await idle(page);
  assert.equal(await on(),'deploiement');assert(await page.locator('#deploiement #sends-card').isVisible());await page.close();

  // Fonction coupée : ni carte, ni bandeau, ni demande, même par un appel direct.
  page=await open(()=>{window.off=['sendReceipts']});await login(page);await go('deploiement');
  assert(await card().isHidden()&&await banner().isHidden());
  assert.equal(await page.evaluate(()=>wxSends.read()),false);
  assert.deepEqual(await asked(page),['connect']);
  assert.deepEqual(errors,[]);
  console.log('Reçus directs OK : bandeau, blocage, relecture, retrait confirmé, aucun renvoi, fonction coupée.')
 }finally{await browser.close()}
})().catch(e=>{console.error(e.message.slice(0,600),e.stack.slice(-300));process.exitCode=1});
