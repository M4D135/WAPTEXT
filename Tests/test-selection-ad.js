'use strict';
// Parcours WebView du relevé synthétique produit par Rust. Toutes les
// réponses sont locales, y compris les décisions de confirmation.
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
 const {users}=views;
 const deskViews={desk:'deskHome',deskSave:'deskSaved',deskIndex:'deskSaved',deskFilter:'deskFilter',
  deskTicket:'deskTicket',deskNote:'deskNote',deskSettings:'deskPolicy',deskQueue:'deskQueue'};
 const callbacks=[];
 const respond=(action,data,ok=true)=>setTimeout(()=>callbacks.forEach(f=>f({data:{action,data,ok,error:ok?'':'Annulé'}})),10);
 const studio=html=>respond('Studio',{...users,html});
 const list=()=>{
  const t=document.createElement('template');t.innerHTML=users.html;
  t.content.querySelector('[data-op=adPick][data-key="0"]').setAttribute('aria-pressed','true');
  t.content.querySelector('.ad-selection.actions').insertAdjacentHTML('beforeend',
   '<div class="ad-series"><button data-op="adPlanUnlock">Préparer</button></div>');
  return t.innerHTML
 };
 const queue=op=>'<section class="ad-queue card"><h2>Déverrouillage d’utilisateurs</h2>'+
   '<button class="ad-series" data-op="'+op+'">Action</button><button data-op="adStop">Arrêter</button></section>';
 window.sent=[];window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')callbacks.push(fn)},
  postMessage(req){
   const {action,form}=req;
   if(action==='Init')return respond('Init',{api:false,page:'Annuaire',accounts:[],active:'',local:'LAB',target:''});
   if(action==='SaveStyle')return respond(action,{style:req.style});
   if(action==='Decision'){
    window.sent.push(req);
    return req.approved?studio(queue('adDismiss')):respond('Studio',{},false)
   }
   if(action!=='Studio'||req.module!=='Annuaire'||req.revision!==0)throw new Error('Opération inattendue');
   window.sent.push(form);
   if(Object.hasOwn(deskViews,form.op))return respond('Studio',views[deskViews[form.op]]);
   switch(form.op){
    case 'open':case 'search':case 'adColumnsSave':case 'adDismiss':return studio(users.html);
    case 'adReport':{
     if(req.selected.length)throw new Error('Données de postes inattendues');
     const exportReceipt=window.missingReceipt?{}:{path:'C:\\Exemple\\Bilan.'+form.format,bytes:4800};
     return respond('Studio',{...users,exportReceipt})
    }
    case 'revealExport':return respond('Studio',{module:'Annuaire',revision:0,revealed:true});
    case 'adPick':return studio(list());
    case 'adPlanUnlock':return studio(queue('adReviewNext'));
    case 'adReviewNext':return studio(queue('accountUnlock'));
    case 'accountUnlock':return respond('Confirmation',{operation:'Studio',token:'unitaire',question:'Déverrouiller le compte utilisateur de démonstration ?'});
    default:throw new Error('Commande inattendue')
   }
  }
 }
}

(async()=>{
 const views=JSON.parse(fs.readFileSync(path.join(__dirname,'arbre-ad.json'),'utf8'));
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try {
  const page=await browser.newPage({viewport:{width:1366,height:850},locale:'fr-FR'});
  page.setDefaultTimeout(5000);
  const errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  await page.addInitScript(bridge,views);
  const url='https://waptext.invalid/index.html',html=source();
  await page.route('**/*',r=>r.request().url()===url?r.fulfill({contentType:'text/html; charset=utf-8',body:html}):r.abort());
  await page.goto(url);
  const app=page.locator('#Annuaire'),action=op=>app.locator('[data-op="'+op+'"]');
  const prefs=disabled=>page.evaluate(disabled=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled}})),disabled);
  const calls=()=>page.evaluate(()=>sent);
  const command=async form=>{
   const n=(await calls()).length;
   await (form.key?app.locator('[data-op="'+form.op+'"][data-key="'+form.key+'"]'):action(form.op).first()).click();
   await page.waitForFunction(n=>sent.length>n&&!wxBusy(),n);
   const forms=await calls();
   assert.equal(forms.length,n+1);
   assert.deepEqual(forms.at(-1),form)
  };
  await action('adPick').first().waitFor();
  await prefs(['adSelection','adColumns','adSummary','adReport']);
  assert(await action('adPick').first().isHidden());
  assert(await app.locator('.ad-columns').isHidden());
  assert(await app.locator('.ad-summary').isHidden());
  assert(await app.locator('.ad-report').isHidden());
  assert.equal(await page.evaluate(()=>send('Studio',{module:'Annuaire',form:{op:'adReport'}})),false);
  await prefs([]);
  const report=app.locator('.ad-report'),format=report.locator('select[name=format]');
  for(const key of ['html','pdf','pptx']){
   await report.locator('summary').click();
   if(key==='html')assert.equal(await format.inputValue(),'html');
   await format.selectOption(key);
   await command({op:'adReport',format:key});
   assert.equal(await app.locator('.export-receipt code').textContent(),'C:\\Exemple\\Bilan.'+key);
   await command({op:'revealExport'})
  }
  await page.evaluate(()=>window.missingReceipt=true);
  await report.locator('summary').click();
  await command({op:'adReport',format:'html'});
  assert.equal(await app.locator('.export-receipt').count(),0);
  assert.match(await app.locator('.export-error').textContent(),/non confirmé/);
  await app.locator('.ad-columns summary').click();
  await app.locator('.ad-columns input[name=c64]').check();
  await command({op:'adColumnsSave',c2:'1',c4:'1',c8:'1',c64:'1'});
  await command({op:'adPick',key:'0'});
  assert.equal(await app.locator('[data-op=adPick][data-key="0"]').getAttribute('aria-pressed'),'true');
  assert(await app.locator('[data-op=adPick][data-key="0"]').evaluate(n=>n===document.activeElement));
  for(const key of ['adSeries','unlockAccount']){
   await prefs([key]);
   assert(await action('adPlanUnlock').isHidden());
   assert.equal(await page.evaluate(()=>send('Studio',{module:'Annuaire',form:{op:'adPlanUnlock'}})),false)
  }
  await prefs([]);
  await command({op:'adPlanUnlock'});
  await command({op:'adReviewNext'});
  assert.equal(await page.evaluate(()=>document.activeElement.tagName),'H2');
  await prefs(['adSeries']);
  assert(await action('accountUnlock').isHidden());
  assert(await action('adStop').isVisible());
  await prefs([]);
  for(const approved of [false,true]){
   await action('accountUnlock').click();
   await page.waitForSelector('#confirmDialog[open]');
   assert.deepEqual((await calls()).at(-1),{op:'accountUnlock'});
   assert(await page.isDisabled('#approve'));
   if(approved)await page.check('#confirmReviewed');
   await page.click(approved?'#approve':'#cancelConfirm');
   await page.waitForFunction(()=>!wxBusy());
   assert.deepEqual((await calls()).at(-1),{action:'Decision',token:'unitaire',approved})
  }
  await command({op:'adDismiss'});
  assert.equal(await action('adPick').count(),3);
  const start=(await calls()).length,desk=app.locator('.ad-desk');
  const blocked=async (key,ops)=>{
   await prefs([key]);
   for(const op of ops){
    assert(await action(op).isHidden());
    assert.equal(await page.evaluate(op=>send('Studio',{module:'Annuaire',form:{op}}),op),false)
   }
   await prefs([])
  };
  await blocked('adDesk',['desk','deskSave','deskQueue']);
  await command({op:'desk'});
  assert(await desk.isVisible());
  for(const [key,ops] of [
   ['adIndex',['deskIndex','deskAudit']],['adTicket',['deskTicket']],['adCollect',['deskCampaign']],
   ['adAssignments',['deskAssignments']],['adMaintenance',['deskSettings']],
   ['adLibrary',['deskLibrary']],['ldapSearch',['deskLibrary']]
  ])await blocked(key,ops);
  await command({op:'search'});
  await command({op:'deskSave'});
  assert.equal(await action('deskItem').count(),2);
  assert.equal(await action('accountEnable').count(),0);
  assert.equal(await action('accountUnlock').count(),0);
  const term=desk.locator('input[name=term]');
  await term.fill('usertest');
  await command({op:'deskFilter',term:'usertest'});
  assert.equal(await term.inputValue(),'usertest');
  assert.equal(await action('deskItem').count(),1);
  assert.doesNotMatch(await desk.textContent(),/Client01/);
  await command({op:'deskTicket'});
  await blocked('adTicket',['deskNote']);
  const note='Vérification terminée';
  await desk.locator('[name=phase]').selectOption('controle');
  await desk.locator('[name=note]').fill(note);
  await command({op:'deskNote',phase:'controle',note});
  assert((await desk.locator('textarea[readonly]').inputValue()).includes(note));
  assert.equal(await desk.locator('[name=note]').inputValue(),'');
  await command({op:'deskSettings'});
  assert.equal(await desk.locator('[name=batch]').getAttribute('max'),'20');
  await blocked('adMaintenance',['deskPolicy','deskPurge']);
  await command({op:'search'});
  await command({op:'deskQueue'});
  assert.equal(await desk.locator('progress').getAttribute('value'),'0');
  assert.equal(await desk.locator('progress').getAttribute('max'),'2');
  assert.equal(await action('deskCollect').count(),1);
  assert.equal(await action('deskSkip').count(),1);
  await blocked('adCollect',['deskCollect','deskSkip']);
  assert.deepEqual((await calls()).slice(start).map(f=>f.op),[
   'desk','search','deskSave','deskFilter','deskTicket','deskNote','deskSettings','search','deskQueue'
  ]);
  assert.equal(await page.locator('#confirmDialog[open]').count(),0);
  assert.deepEqual(errors,[]);
  console.log('Annuaire · sélection, colonnes, bilan agrégé, confirmations individuelles et espace local validés sur données simulées.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
