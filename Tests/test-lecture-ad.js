'use strict';
// Relire un champ technique puis choisir de le corriger, ou non. Les pages
// viennent du test Rust arbre_synthetique, les réponses sont toutes locales.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium}=require('playwright');

function source(){
 const packed=path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html');
 if(!process.env.WX_DEV&&!process.env.WX_DEV_ROOT&&fs.existsSync(packed))return fs.readFileSync(packed,'utf8');
 const root=process.env.WX_DEV_ROOT||path.resolve(__dirname,'../Rust');
 const read=file=>fs.readFileSync(path.join(root,file),'utf8');
 const manifest=read('src/bin/assembler.rs').match(/const MODULES:[^=]+=\s*&\[([\s\S]*?)\];/)[1];
 const scripts=[...manifest.matchAll(/"([a-z0-9_-]+)"/g)].map(m=>read('interface/'+m[1]+'.js')).join('\n');
 return read('interface/index.html').replace('/* NAVIGATION */',()=>read('interface/nav.css')).replace('</body>',()=>'<script>'+scripts+'</script></body>');
}

function bridge(views){
 const callbacks=[];
 const respond=(action,data)=>setTimeout(()=>callbacks.forEach(f=>f({data:{action,data,ok:true}})),8);
 window.sent=[];window.copied=[];window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')callbacks.push(fn)},
  postMessage(req){
   const {action,form}=req;
   if(action==='Init')return respond(action,{api:false,page:'Annuaire',accounts:[],active:'',local:'LAB',target:''});
   if(action==='SaveStyle')return respond(action,{style:req.style});
   if(action==='Copy'){window.copied.push(req.text);return respond(action,{})}
   if(action!=='Studio'||req.module!=='Annuaire')throw new Error('Demande imprévue '+action);
   window.sent.push(form);
   if(window.refus)return void setTimeout(()=>callbacks.forEach(f=>f({data:{action,ok:false,error:'Refus fictif.'}})),8);
   const view={open:'fieldCard',cancelEditPlan:'fieldCard',adFieldRead:'field:'+form.field,
    prepareDirectoryEdit:form.field==='title'?'titlePlan':'fieldPlan',prepareAccountHarden:'optionsPlan'}[form.op];
   if(!views[view])throw new Error('Demande imprévue '+form.op);
   respond('Studio',{...views[view],revision:req.revision})
  }
 }
}

(async()=>{
 const views=JSON.parse(fs.readFileSync(path.join(__dirname,'arbre-ad.json'),'utf8'));
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1366,height:900},locale:'fr-FR'}),errors=[];
  page.setDefaultTimeout(5000);
  page.on('pageerror',error=>errors.push(error.message));
  await page.addInitScript(bridge,views);
  const url='https://waptext.invalid/index.html',html=source();
  await page.route('**/*',r=>r.request().url()===url?r.fulfill({contentType:'text/html; charset=utf-8',body:html}):r.abort());
  await page.goto(url);
  const app=page.locator('#Annuaire'),panel=app.locator('.ad-field-read'),result=panel.locator('.ad-read-result');
  const action=op=>app.locator('[data-op="'+op+'"]');
  const sent=()=>page.evaluate(()=>sent);
  const prefs=disabled=>page.evaluate(disabled=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled}})),disabled);
  const ton=()=>page.locator('#footer').getAttribute('data-kind');
  const trace=()=>page.evaluate(()=>document.documentElement.outerHTML.includes('opale'));
  const shot=async name=>{if(process.env.WX_SCREENS)await page.screenshot({path:path.join(process.env.WX_SCREENS,'Lecture-'+name+'.png')})};
  const command=async(form,run)=>{
   const before=(await sent()).length;await run();
   await page.waitForFunction(n=>sent.length>n&&!wxBusy(),before);
   const all=await sent();
   assert.equal(all.length,before+1);assert.deepEqual(all.at(-1),form)
  };
  const refused=form=>page.evaluate(form=>send('Studio',{module:'Annuaire',form}),form);
  const onglet=nom=>page.click('#adTab-'+nom);
  const read=async field=>{
   await onglet('details');
   if(await panel.getAttribute('open')===null)await panel.locator('summary').click();
   await panel.locator('select').selectOption(field);
   await command({op:'adFieldRead',field},()=>panel.getByRole('button',{name:'Relire la valeur'}).click())
  };
  await page.locator('#adTab-details').waitFor();await onglet('details');await panel.waitFor();
  assert.deepEqual(await sent(),[{op:'open'}]);
  assert.equal(await panel.locator('select option').count(),18);
  assert.equal(await panel.locator('input,textarea').count(),0);

  // Une lecture ne transmet que l’opération et le nom du champ.
  await read('info');
  assert.equal(await result.locator('pre').textContent(),'Zinc <opale>\nDeuxième ligne');
  assert.match(await result.textContent(),/Champ LDAPinfo.*Texte Unicode, une seule valeur.*1 à 256 unités UTF-16/s);
  assert.match(await result.textContent(),/Plusieurs lignes ou caractères de contrôle/);
  assert(await panel.locator('select').evaluate(n=>n===document.activeElement));
  assert.equal(await panel.locator('select').inputValue(),'info');
  assert.equal(await result.getByRole('button').count(),0);
  assert.doesNotMatch(await page.locator('#status').textContent(),/opale/);
  assert.equal(await ton(),'ok');
  await shot('valeur');

  // Les copies de la fiche ignorent la valeur relue.
  const tech=app.locator('.ad-technical');
  await tech.locator('summary').click();
  await tech.locator('#ad-technicalCopy').click();
  await page.waitForFunction(()=>copied.length===1&&!wxBusy());
  assert.doesNotMatch(await page.evaluate(()=>copied.join()),/opale|info/);

  // La lecture suivante remplace la précédente et chaque état a ses mots.
  // Seule une valeur ou une absence établie donne la coche verte.
  for(const [field,title,detail,offer,kind] of [
   ['employeeID','Valeur absente',/Aucune valeur n’est enregistrée/,1,'ok'],
   ['employeeType','Valeur non accessible',/Une valeur peut exister/,0,'warn'],
   ['extensionAttribute1','Aucune valeur visible',/Ne concluez pas à une absence/,1,'warn'],
   ['extensionAttribute2','Valeur non demandée au serveur',/Champ absent du schéma de cet annuaire/,0,'warn']
  ]){
   await read(field);
   assert.equal(await trace(),false,field);
   assert.equal(await result.locator('dd strong').textContent(),title);
   assert.match(await result.textContent(),detail);
   assert.equal(await result.locator('pre').count(),0);
   assert.equal(await result.getByRole('button',{name:'Corriger ce champ'}).count(),offer,field);
   assert.equal(await ton(),kind,field)
  }
  await shot('absente-du-schema');
  await read('extensionAttribute4');
  assert.match(await result.textContent(),/Lecture sans résultat.*Aucune conclusion possible/s);
  assert.equal(await ton(),'warn');

  // Une commande refusée retire aussi la valeur relue. La copie, elle, la laisse.
  await read('info');assert.equal(await trace(),true);
  await page.evaluate(()=>{window.refus=true});await onglet('actions');
  await app.locator('.ad-directoryEdit > summary').first().click();
  await app.locator('.ad-directoryEdit [name=value]').fill(' x');
  await action('prepareDirectoryEdit').click();
  await page.locator('#status').getByText('Refus fictif.').waitFor();
  assert.equal(await trace(),false);assert.equal(await result.count(),0);
  await page.evaluate(()=>{window.refus=false});await onglet('details');

  // De la lecture à la correction, sans envoi ni valeur recopiée.
  await read('extensionAttribute3');
  assert.equal(await result.locator('pre').textContent(),'Test opale');
  const edit=app.locator('.ad-directoryEdit form'),field=edit.locator('[name=field]'),count=(await sent()).length;
  await result.getByRole('button',{name:'Corriger ce champ'}).click();
  assert.equal(await field.inputValue(),'extensionAttribute3');
  assert.equal(await edit.locator('[name=value]').inputValue(),'');
  assert(await edit.locator('[name=value]').evaluate(n=>n===document.activeElement));
  assert.equal((await sent()).length,count);
  await edit.locator('[name=value]').fill('Nouvelle');
  const prepare={op:'prepareDirectoryEdit',field:'extensionAttribute3',value:'Nouvelle'};
  await command(prepare,()=>action('prepareDirectoryEdit').click());
  assert.deepEqual(await app.locator('.ad-edit-plan .wx-changes tbody td').allTextContents(),['Test opale','Nouvelle']);
  assert(await action('cancelEditPlan').evaluate(n=>n===document.activeElement));

  // L’interrupteur technique ferme aussi un aperçu déjà prêt.
  await prefs(['technicalEdit']);
  assert(await action('directoryEdit').isHidden());
  assert.equal(await refused({op:'directoryEdit'}),false);
  assert(await action('cancelEditPlan').isVisible());
  await command({op:'cancelEditPlan'},()=>action('cancelEditPlan').click());
  assert.equal(await trace(),false);
  assert.equal(await refused(prepare),false);
  assert.equal(await field.locator('option:not(:disabled)').evaluateAll(list=>list.some(o=>o.classList.contains('ad-technical-edit'))),false);
  await command({op:'prepareDirectoryEdit',field:'title',value:'Nouvelle'},async()=>{
   await onglet('actions');await app.locator('.ad-directoryEdit > summary').first().click();
   await field.selectOption('title');await edit.locator('[name=value]').fill('Nouvelle');
   await action('prepareDirectoryEdit').click()
  });
  assert(await action('directoryEdit').isVisible());
  await command({op:'cancelEditPlan'},()=>action('cancelEditPlan').click());
  await prefs([]);
  // Un choix technique en cours est abandonné quand sa fonction disparaît.
  await onglet('actions');await app.locator('.ad-directoryEdit > summary').first().click();
  await field.selectOption('employeeID');await edit.locator('[name=value]').fill('A1');
  await prefs(['technicalEdit']);
  assert.equal(await field.evaluate(n=>n.selectedOptions[0].classList.contains('ad-technical-edit')),false);
  assert.equal(await edit.locator('[name=value]').inputValue(),'');
  // Lire reste possible sans pouvoir corriger.
  await read('extensionAttribute3');
  assert(await result.getByRole('button',{name:'Corriger ce champ',includeHidden:true}).isHidden());
  assert.doesNotMatch(await result.innerText(),/Aucun blocage relevé/);
  // Le motif tiré du schéma ne dépend pas du réglage coupé.
  for(const off of ['technicalEdit','directoryEdit']){
   await prefs([off]);await read('extensionAttribute2');
   assert.match(await result.innerText(),/Champ absent du schéma de cet annuaire/,off)
  }
  await prefs(['adFieldRead']);
  assert(await panel.isHidden());
  assert.equal(await refused({op:'adFieldRead',field:'info'}),false);
  await prefs([]);

  // Changer de page, de profil ou de révision efface la valeur relue.
  await read('info');assert.equal(await trace(),true);
  await page.evaluate(()=>show('Parc'));
  assert.equal(await trace(),false);
  await command({op:'open'},()=>page.evaluate(()=>show('Annuaire')));
  for(const event of ['wxCredentialsChanged','wxData','wxClear']){
   await read('info');assert.equal(await trace(),true);
   await command({op:'open'},()=>page.evaluate(event=>{
    window.dispatchEvent(new CustomEvent(event,{detail:{server:'https://wapt.exemple.invalid',user:'Recette',stamp:'30/12/2026 10:11',hosts:[]}}));
    window.leftover=document.documentElement.outerHTML.includes('opale')
   },event));
   assert.equal(await page.evaluate(()=>leftover),false,event);
   assert.equal(await trace(),false,event)
  }

  // Chaque option et chaque action du compte donne son état et son motif.
  const options=app.locator('details.ad-accountHarden'),gestures=app.locator('.ad-gestures');
  await onglet('actions');await gestures.locator('summary').click();await options.locator(':scope > summary').click();
  assert.equal(await options.locator('dt').count(),9);
  assert.equal(await gestures.locator('dt').count(),7);
  assert.equal(await gestures.getByRole('button').count(),0);
  assert.match(await gestures.textContent(),/Déverrouiller le compteIndisponibleCompte non verrouillé/);
  assert.match(await gestures.textContent(),/Exiger un nouveau mot de passeRefus probable/);
  assert.match(await options.textContent(),/Carte à puce obligatoireNonLecture seule/);
  assert.equal(await options.locator('.ad-choice').count(),2);
  assert.match(await options.locator('.ad-choice',{hasText:'Exiger un mot de passe'}).textContent(),/Mot de passe facultatif · Oui → Non/);
  await options.scrollIntoViewIfNeeded();await shot('options');
  const overflow=()=>app.evaluate(n=>[...n.querySelectorAll('.ad-edit,.ad-choice,.ad-read-result')].filter(x=>x.getClientRects().length&&x.scrollWidth>x.clientWidth+1).map(x=>x.className));
  assert.deepEqual(await overflow(),[]);
  await page.setViewportSize({width:510,height:800});
  await read('info');
  await onglet('actions');await app.locator('.ad-gestures summary').click();await options.locator(':scope > summary').click();
  assert.deepEqual(await overflow(),[]);
  await shot('compact');
  await page.setViewportSize({width:1366,height:900});
  await options.getByLabel('Interdire la délégation du compte').check();
  await options.getByLabel('Exiger un mot de passe').check();
  await command({op:'prepareAccountHarden',sensitive:'1',required:'1'},()=>action('prepareAccountHarden').click());
  assert.match(await app.locator('.ad-edit-plan p').textContent(),/Non → Oui[\s\S]*Oui → Non/);
  assert.equal(await options.locator('input').count(),0);
  assert.match(await options.textContent(),/Un aperçu est en attente/);
  await shot('apercu');
  await prefs(['adGestures']);assert(await gestures.isHidden());
  await prefs(['accountDisable']);
  assert(await gestures.isVisible()&&await gestures.locator('.ad-accountDisable').isHidden());
  assert.deepEqual(errors,[]);
  console.log('Lecture ciblée, corrections techniques et options du compte vérifiées.')
 }finally{await browser.close()}
})().catch(error=>{console.error(error);process.exit(1)});
