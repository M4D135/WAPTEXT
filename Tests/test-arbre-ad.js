'use strict';
// Vues réellement produites par le test Rust arbre_synthetique.
// Les lectures de l’annuaire et le transport WebView sont intégralement simulés.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium}=require('playwright');

function pageSource(){
 const packed=path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html');
 if(!process.env.WX_DEV&&!process.env.WX_DEV_ROOT&&fs.existsSync(packed))return fs.readFileSync(packed,'utf8');
 const root=process.env.WX_DEV_ROOT||path.resolve(__dirname,'../Rust');
 const file=p=>fs.readFileSync(path.join(root,p),'utf8');
 const manifest=file('src/bin/assembler.rs').match(/const MODULES:[^=]+=\s*&\[([\s\S]*?)\];/)[1];
 const scripts=[...manifest.matchAll(/"([a-z0-9_-]+)"/g)].map(m=>file('interface/'+m[1]+'.js')).join('\n');
 return file('interface/index.html').replace('/* NAVIGATION */',()=>file('interface/nav.css')).replace('</body>',()=>'<script>'+scripts+'</script></body>');
}

function bridge(views){
 const callbacks=[],steps=['open','root','expand','collapse','again','choose','pin','fold','filter','reveal','leaf','locked'];
 window.sent=[];window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')callbacks.push(fn)},
  postMessage(req){
   const {action,module,revision,form}=req;
   function reply(data){setTimeout(()=>callbacks.forEach(f=>f({data:{action,data,ok:true}})),8)}
   if(action==='Init')return reply({api:false,page:'Annuaire',accounts:[],active:'',local:'LAB',target:''});
   if(action==='SaveStyle')return reply({style:req.style});
   if(action==='Studio'&&module==='Annuaire'&&form.op==='accountUnlock'){
    window.sent.push(form);
    return setTimeout(()=>callbacks.forEach(f=>f({data:{action:'Confirmation',ok:true,
     data:{operation:'Studio',token:'test',question:'Déverrouiller le compte utilisateur « exemple » ?'}}})),8)
   }
   if(action==='Decision'){
    window.sent.push(req);
    return setTimeout(()=>callbacks.forEach(f=>f({data:{action:'Studio',ok:req.approved,
     error:'Opération annulée.',data:{...views.open,verified:false,message:'État à vérifier.'}}})),8)
   }
   if(action!=='Studio'||module!=='Annuaire'||revision!==0||!steps.length)throw new Error('Lecture inattendue');
   window.sent.push(form);reply(views[steps.shift()])
  }
 }
}

(async()=>{
 const views=JSON.parse(fs.readFileSync(path.join(__dirname,'arbre-ad.json'),'utf8'));
 const html=pageSource(),browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try {
  const page=await browser.newPage({viewport:{width:1366,height:900},locale:'fr-FR'}),errors=[];
  page.setDefaultTimeout(5000);
  page.on('pageerror',err=>{errors.push(err.message);console.error(err.message)});
  await page.addInitScript(bridge,views);
  const url='https://waptext.invalid/index.html';
  await page.route('**/*',r=>r.request().url()===url?r.fulfill({contentType:'text/html; charset=utf-8',body:html}):r.abort());
  await page.goto(url);
  const tree=page.locator('#Annuaire .ad-tree'),item=id=>tree.locator('.ad-unit[data-key="'+id+'"]');
  const menu=op=>page.locator('#Annuaire .ad-browser [data-op="'+op+'"]').first();
  const shot=async label=>{if(process.env.WX_SCREENS)await page.screenshot({path:path.join(process.env.WX_SCREENS,'Annuaire-'+label+'.png')})};
  const layout=async()=>assert(await page.locator('#Annuaire .ad-explorer').evaluate(n=>[n,...n.querySelectorAll('.card,.ad-tree,.ad-path')].every(x=>x.scrollWidth<=x.clientWidth+1)));
  const call=async(form,run)=>{
   const n=await page.evaluate(()=>sent.length);
   await run();
   await page.waitForFunction(n=>sent.length>n&&!wxBusy(),n);
   const forms=await page.evaluate(()=>sent);
   assert.equal(forms.length,n+1);
   assert.deepEqual(forms[n],form)
  };
  const button=op=>call({op},()=>menu(op).click());
  const press=key=>page.keyboard.press(key);
  const toggle=key=>call({op:'treeToggle',key:'1'},()=>press(key));
  const focus=async id=>assert(await item(id).evaluate(node=>node===document.activeElement));
  await tree.waitFor();assert.deepEqual(await page.evaluate(()=>sent),[{op:'open'}]);
  await page.fill('#Annuaire [name=query]','Équipe');
  await page.selectOption('#Annuaire [name=kind]','group');
  await page.check('#Annuaire [name=recursive]');
  await button('tree');await focus(0);
  await press('ArrowDown');await focus(1);
  assert.equal(await item(1).getAttribute('aria-level'),'2');
  await toggle('ArrowRight');await focus(1);
  assert.equal(await item(1).getAttribute('aria-expanded'),'true');
  await press('ArrowRight');await focus(3);await press('ArrowLeft');await focus(1);
  await toggle('ArrowLeft');assert.equal(await item(4).count(),0);
  await toggle('ArrowRight');await press('ArrowDown');await press('ArrowDown');await focus(4);
  assert.equal(await item(4).getAttribute('aria-level'),'3');
  await call({op:'branch',key:'4'},()=>press('Enter'));
  assert.equal(await item(4).getAttribute('aria-selected'),'true');
  assert.match(await page.textContent('#Annuaire .ad-query h2'),/Équipe\+1/);
  assert.equal(await page.inputValue('#Annuaire [name=query]'),'Équipe');
  assert.equal(await page.inputValue('#Annuaire [name=kind]'),'group');
  assert(await page.isChecked('#Annuaire [name=recursive]'));
  await button('pin');
  assert.match(await page.textContent('#Annuaire .ad-pins'),/Équipe\+1 · Centre, Nord/);
  await page.click('#Annuaire .ad-query summary');
  assert.equal(await page.textContent('#Annuaire .ad-path'),String.raw`CN=\C3\89quipe\2B1,OU=Centre\, Nord,OU=Laboratoire,DC=example,DC=invalid`);
  await layout();await shot('arbre');
  await button('treeFold');assert.equal(await item(4).count(),0);
  const filter=page.locator('#Annuaire .ad-filter input');
  await filter.fill('equipe+1');
  await call({op:'treeFilter',filter:'equipe+1'},()=>filter.press('Enter'));
  assert.equal(await item(4).count(),1);assert.equal(await item(3).count(),0);
  assert.equal(await item(1).count(),1);assert.equal(await item(2).count(),0);
  await button('treeReveal');await focus(4);
  assert.equal(await item(3).count(),1);
  await button('tree');assert.match(await page.textContent('#Annuaire .ad-browser'),/Aucune sous-unité visible/);
  assert.equal(await tree.locator('.ad-toggle[data-key="4"]').count(),0);
  assert.equal(await page.locator('#Annuaire .ad-query details[open]').count(),1);
  await page.evaluate(()=>document.documentElement.dataset.theme='dark');
  await page.setViewportSize({width:510,height:800});await layout();
  await tree.evaluate(n=>n.scrollIntoView({block:'center'}));await shot('compact');
  assert.equal(await page.evaluate(()=>sent.length),11);
  await button('tree');
  await page.setViewportSize({width:1366,height:900});
  const unlock=page.locator('#Annuaire [data-op=accountUnlock]');
  assert.equal(await unlock.count(),1);
  assert.equal(await page.locator('#Annuaire [data-op=accountEnable]').count(),0);
  for(const approved of [false,true]){
   await unlock.click();await page.waitForSelector('#confirmDialog[open]');
   assert.match(await page.textContent('#confirmText'),/Déverrouiller.*exemple/);
   assert.deepEqual(await page.evaluate(()=>sent.at(-1)),{op:'accountUnlock'});
   if(!approved)await shot('confirmation');
   assert(await page.isDisabled('#approve'));
   assert.equal(await page.evaluate(()=>document.activeElement.id),'cancelConfirm');
   if(approved)await page.check('#confirmReviewed');
   await page.click(approved?'#approve':'#cancelConfirm');
   await page.waitForFunction(()=>!wxBusy());
   assert.deepEqual(await page.evaluate(()=>sent.at(-1)),{action:'Decision',token:'test',approved})
  }
  assert.equal(await page.locator('#footer').getAttribute('data-kind'),'warn');
  assert.match(await page.textContent('#status'),/vérifier/);
  assert.equal(await unlock.count(),0);assert.deepEqual(errors,[]);
  console.log('Explorateur AD simulé, arbre imbriqué, clavier, sélection, DN échappé, filtre, favori et branche vide OK.');
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
