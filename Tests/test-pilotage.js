'use strict';
// Pilotage de l’interface livrée, sans accès réseau ni action sur un poste.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict'),{chromium}=require('playwright');
const fake=()=>{
 const listeners=[];
 const emit=(action,data,ok=true,error='')=>queueMicrotask(()=>listeners.forEach(f=>f({data:{action,data,ok,error}})));
 window.chrome=window.chrome||{};
 window.chrome.webview={
   addEventListener(event,fn){if(event==='message')listeners.push(fn)},
   postMessage({action,target,op,rid,...params}){
    if(action==='Init')return setTimeout(()=>emit('Init',{target:'DEMO01',page:'Postes',accounts:[],active:''}),15);
    if(action==='Admin')return window.simulateAdmin(op,params,data=>emit('Admin',data),reason=>emit('Admin',{},false,reason),data=>emit('Progress',data));
    if(action==='Stop'){emit('Stop',{});window.cancelAdmin();return}
    // Le Suivi, ouvert après chaque envoi, lit le journal de la session.
    if(action==='Studio')return emit('Studio',{module:params.module,revision:params.revision,html:'<p>Journal fictif</p>'});
    throw new Error('Action inattendue '+action)
   }
 }
};
const mock=()=>{
 // Par l’entrée du menu, puis par l’onglet quand l’écran en réunit plusieurs.
 window.switchAdmin=id=>{
  document.querySelector('nav [data-go="'+menuPage(id)+'"]').click();
  if(menuPage(id)!==id)document.querySelector('[data-mode-page="'+id+'"]').click()
 };
 window.hits=[];window.nt=2000;window.catalogReads=0;
 window.wxSource={...window.wxSource,catalog:done=>{
  window.catalogReads++;
  const packages=[
   {name:'tis-7zip',version:'24.08-1',architecture:'x64',description:'Compression <img src=x>'},
   {name:'tis-7zip',version:'25.01-1',architecture:'x86'},
   {name:'tis-7zip',version:'25.01-1',architecture:'x64'},
   {name:'tis-second',version:'2.0-1',description:'Deuxième paquet'}
  ];
  const reply=()=>done({packages:window.emptyCatalog?[]:packages});
  if(window.deferCatalog)window.replyCatalog=reply;else queueMicrotask(reply)
 }};
 window.wxGetSelection=()=>Array.from({length:window.nt},(_,i)=>({uuid:'00000000-0000-4000-8000-'+String(i+1).padStart(12,'0'),name:'DEMO'+i,fqdn:'demo'+i+'.t.invalid'}));
 window.simulateAdmin=(op,params,done,fail,progress)=>{
  const targets=window.wxAdmin.targets(),count=targets.length;
  hits.push([op,params]);
  if(window.bad){fail('Erreur simulée');return}
  switch(op){
  case 'Capabilities':done({available:!window.unavailable,actions:['install','remove','auditPackage','audit','update','upgrade'],version:'2.7.0.18000',reason:'Client incompatible'});break;
  case 'Deploy':
   if(window.mismatch)targets[0].uuid='inattendu';
   done({op:params.operation,targets,package:params.package,count,question:'Déployer le paquet demandé sur '+count+' postes ?',token:'token'});break;
  case 'DeployConfirm':progress({done:0,total:count,status:'En cours',stats:'0/'+count,canStop:true});
   if(window.defer){
    window.cancelAdmin=()=>{window.stopped=true;done({op:'audit',sent:0,skipped:count,failed:0,unknown:0,cancelled:true,rows:[]})};
    break
   }
   done({op:'install',package:'tis-7zip',sent:count-1,skipped:0,unknown:1,failed:0,rows:targets.map((h,i)=>({...h,status:i===123?'unknown':'sent',detail:'Demande <img src=x>'}))});break;
  case 'WadsPrepare':done({total:count,valid:window.invalid?count-1:count,issues:window.invalid?[{row:7,name:'DEMO7',reason:'MAC incorrecte'}]:[],csv:window.invalid?'':'hostname;mac_addresses\nDEMO01;00:11:22:33:44:55\n',warning:'Prévisualisation'});break;
  case 'WadsSave':done({bytes:2048,total:count,valid:count,message:'Fichier enregistré'});break;
  case 'WadsInspect':done({total:22,bytes:102400,skipped:0,counts:{iso:2,wim:3,boot:5},files:[{path:'Test/gros.iso',kind:'iso',bytes:12582912,status:'OK',detail:''},{path:'Test/moyen.iso',kind:'iso',bytes:921600,status:'OK',detail:''},{path:'Test/boot.wim',kind:'wim',bytes:4400,status:'OK',detail:'Vérifiez la version.'}],checks:[{name:'WinPE',status:'WARN',detail:'Contrôle en cours'}],warning:'Résultat indicatif.'});break;
  case 'Acl':case 'AclFile':done({source:op==='Acl'?'Session WAPT':'waptserver.ini',profile:params.profile,summary:'Droits identifiés par périmètre',warning:'Revue locale',rows:[{scope:'Global',name:'Administration · admin',status:'Mentionné dans les ACL',level:'high',advice:'Vérifier le compte.'}],recommendations:['Contrôler les habilitations']});break;
  }
 };window.switchAdmin('deploiement');window.dispatchEvent(new Event('wxSelection'))
};
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
 const page=await browser.newPage({viewport:{width:1250,height:900}}),errors=[];
 page.setDefaultTimeout(7500);
 page.on('pageerror',e=>errors.push(e.message));
 const html=fs.readFileSync(path.join(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 await page.addInitScript(fake);
 const url='https://waptext.invalid/index.html';
 await page.route('**/*',r=>{
  if(r.request().url()===url)return r.fulfill({contentType:'text/html; charset=utf-8',body:html});
  errors.push(r.request().url());return r.abort()
 });
 await page.goto(url);
 await page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
 await page.evaluate(mock);
 assert.equal(await page.locator("#deploy-check").count(),1);
 const click=s=>page.locator(s).click(),last=()=>page.evaluate(()=>hits.at(-1)),visible=s=>page.locator(s).isVisible(),disabled=s=>page.locator(s).isDisabled();
 const switchTab=id=>page.evaluate(id=>window.switchAdmin(id),id);
 const change=n=>page.evaluate(n=>{window.nt=n;window.dispatchEvent(new Event('wxSelection'))},n);
 const widths=async id=>{for(const width of [1250,900,520]){await page.setViewportSize({width,height:800});assert.ok(await page.locator('#'+id).evaluate(n=>n.scrollWidth<=n.clientWidth+1),id+' déborde '+width)}await page.setViewportSize({width:1250,height:900})};
 assert.deepEqual(errors,[]);
 await page.evaluate(()=>window.unavailable=true);await click('#deploy-check');
 assert.ok(await disabled('#deploy-prepare'));
 await page.evaluate(()=>window.unavailable=false);await click('#deploy-check');
 await page.fill('#deploy-package','paquet avec espaces');await click('#deploy-prepare');
 assert.equal((await last())[0],'Capabilities');
 const catalog=page.locator('#deploy-catalog'),rows=catalog.locator('.pk-hit');
 const search=catalog.locator('input[type=search]'),load=page.locator('#deploiement').getByRole('button',{name:'Charger le catalogue'});
 const chosen=()=>catalog.locator('.pk-hit[aria-selected=true]').evaluateAll(lines=>lines.map(n=>n.dataset.package));
 const before=await page.evaluate(()=>hits.length);
 assert.equal(await page.locator('#deploiement datalist,#deploy-package[list]').count(),0);
 assert.ok(await catalog.isHidden());
 await page.fill('#deploy-package','tis-second');await load.click();
 assert.equal(await rows.count(),2);assert.deepEqual(await chosen(),['tis-second']);
 const zip=rows.filter({hasText:'tis-7zip'});
 assert.match(await zip.innerText(),/25\.01-1.*24\.08-1/);
 assert.equal(await catalog.locator('img').count(),0);
 await zip.click();
 assert.equal(await page.inputValue('#deploy-package'),'tis-7zip');
 assert.deepEqual(await chosen(),['tis-7zip']);
 await page.fill('#deploy-package','tis-manuel');assert.deepEqual(await chosen(),[]);
 await search.fill('deuxieme');await search.press('Enter');
 assert.equal(await page.inputValue('#deploy-package'),'tis-second');
 await search.fill('24.08');assert.equal(await rows.count(),1);
 await search.press('ArrowDown');await page.keyboard.press('Enter');
 assert.equal(await page.inputValue('#deploy-package'),'tis-7zip');
 await search.fill('');
 for(const op of ['remove','auditPackage','audit','update','upgrade','install']){
  await click('[data-deploy-op='+op+']');
  assert.equal(await catalog.isVisible(),['remove','auditPackage','install'].includes(op))
 }
 assert.equal(await page.evaluate(()=>hits.length),before);
 assert.equal(await page.evaluate(()=>catalogReads),1);
 assert.ok(!await visible('#deploy-confirm'));
 await page.evaluate(()=>window.mismatch=true);await click('#deploy-prepare');assert.ok(!await visible('#deploy-confirm'));
 assert.equal((await last())[1].package,'tis-7zip');
 await page.evaluate(()=>window.mismatch=false);
 await widths('deploiement');await click('#deploy-prepare');
 assert.equal((await last())[1].uuids.length,2000);
 assert.ok(await visible('#deploy-confirm'));assert.ok(await disabled('#deploy-send'));
 await page.fill('#deploy-number','3');assert.ok(await disabled('#deploy-send'));
 await page.fill('#deploy-number','2000');assert.ok(!await disabled('#deploy-send'));
 await change(1999);assert.ok(!await visible('#deploy-confirm'));assert.equal((await last())[0],'Deploy');
 await change(2000);await click('#deploy-prepare');await page.fill('#deploy-number','2000');await click('#deploy-send');
 assert.deepEqual(await last(),['DeployConfirm',{token:'token',answer:'Déployer le paquet demandé sur 2000 postes ?'}]);
 // Le résultat s’affiche dans le Suivi.
 await page.waitForFunction(()=>document.body.dataset.page==='Operations'&&!wxBusy());
 const results=page.locator('#deploy-outcome .tw tbody'),total=()=>page.locator('#deploy-outcome .tw table').getAttribute('aria-rowcount');
 assert.equal(await total(),'2001');assert(await results.locator('tr').count()<60);
 await page.selectOption('#deploy-outcome .tw-tools select','unknown');assert.equal(await total(),'2');assert.equal(await results.locator('tr').count(),1);
 assert.notEqual(await page.locator('#footer').getAttribute('data-kind'),'ok','Pied de page vert avec une demande sans confirmation');
 // Une demande déjà acceptée ne repart jamais sans avertissement.
 await switchTab('deploiement');await click('#deploy-prepare');
 assert.match(await page.locator('#deploy-confirm').innerText(),/déjà accepté/i,'1 999 postes déjà acceptés repartent sans avertissement');
 await page.keyboard.press('Escape');
 assert.equal(await page.locator('#deploiement img,#deploy-outcome img').count(),0);
 await change(1);await click('[data-deploy-op=audit]');await click('#deploy-prepare');
 assert.ok(await disabled('#deploy-send'));assert.equal((await last())[1].package,'');await page.keyboard.press('Escape');
 assert.equal((await last())[0],'Deploy');
 await page.evaluate(()=>window.defer=true);await click('#deploy-prepare');assert.ok(await disabled('#deploy-send'));await page.fill('#deploy-number','1');await click('#deploy-send');
 assert.ok(await visible('#deploiement progress'));
 assert.ok(await visible('#stop'));
 await click('#stop');
 assert.equal(await page.evaluate(()=>window.stopped),true);
 assert.match(await page.locator('#Operations').innerText(),/Envoi interrompu/);
 await switchTab('wads');await page.evaluate(()=>window.invalid=true);await click('#wads-prepare');assert.ok(await disabled('#wads-save'));
 await page.evaluate(()=>window.invalid=false);await click('#wads-prepare');assert.ok(!await disabled('#wads-save'));
 await click('#wads-save');assert.equal((await last())[0],'WadsSave');
 await click('#wads-inspect');await widths('wads');
 // Une taille se trie par ses octets. Le contrôle long se lit en entier.
 const files=page.locator('table[aria-label="Fichiers inspectés"]');await page.locator('summary',{hasText:'Fichiers inspectés'}).click();
 await files.getByRole('button',{name:'Trier par Taille'}).click();
 assert.deepEqual(await files.locator('tbody td:first-child').allTextContents(),['Test/boot.wim','Test/moyen.iso','Test/gros.iso']);
 await change(2);assert.ok(await disabled('#wads-save'));
 await switchTab('acl');await page.selectOption('#acl-profile','reports');await click('#acl-review');
 assert.deepEqual(await last(),['Acl',{profile:'reports'}]);await click('#acl-file');assert.deepEqual(await last(),['AclFile',{}]);await widths('acl');
 await page.evaluate(()=>window.bad=true);await click('#acl-review');assert.match(await page.locator('#acl').innerText(),/Erreur simulée/);
 await switchTab('deploiement');await click('[data-deploy-op=install]');
 await page.evaluate(()=>window.emptyCatalog=true);await load.click();
 assert.ok(await catalog.isHidden());assert.equal(await rows.count(),0);
 assert.equal(await page.inputValue('#deploy-package'),'tis-7zip');
 await page.evaluate(()=>{window.emptyCatalog=false;window.deferCatalog=true});
 await load.click();
 await page.evaluate(()=>{window.dispatchEvent(new Event('wxClear'));window.replyCatalog()});
 assert.equal(await page.inputValue('#deploy-package'),'');
 assert.ok(await catalog.isHidden());assert.equal(await rows.count(),0);
 assert.ok(await disabled('#wads-save'));assert.ok(await disabled('#deploy-prepare'));
 assert.equal(await page.locator('.pa-admin tbody tr').count(),0);
 assert.deepEqual(errors,[]);console.log('Pilotage OK, 2 000 postes, catalogue sans envoi, confirmation, sélection modifiée, déploiement simulé, annulation, WADS, ACL, effacement et trois largeurs.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err.message.slice(0,320),err.stack.slice(-240));process.exitCode=1});
