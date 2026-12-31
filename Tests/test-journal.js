'use strict';
// Journal des interventions dans l’écran « Suivi des opérations ». Les vues
// viennent du rendu Rust sur des lignes fictives. Aucun réseau.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict'),{chromium}=require('playwright');
function bridge(views){
 const handlers=[];window.messages=[];
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')handlers.push(fn)},
  postMessage(v){
   const {action}=v;messages.push(structuredClone(v));
   const answer=(data={},ok=true,error='')=>setTimeout(()=>handlers.forEach(fn=>fn({data:{action,data:structuredClone(data),ok,error}})),5);
   if(action==='Init')return answer({page:'Operations',accounts:[],active:'',style:{theme:'light'}});
   if(action==='SaveStyle')return answer({style:v.style});
   if(action!=='Studio'||v.module!=='Operations'){window.unexpected=action+' '+v.module;return answer({},false,'Demande imprévue')}
   const view=views[v.form.op==='journalErase'?'Operations-effacer':'Operations-journal'];
   answer({...view,revision:v.revision,...(v.form.op==='journalExport'?{message:'Fichier enregistré.'}:{})})
  }
 }
}
(async()=>{
 const views=JSON.parse(fs.readFileSync(path.join(__dirname,'vues.json'),'utf8'));
 for(const key of ['Operations-journal','Operations-effacer'])assert(views[key]?.html,'Vue absente. Lancez les tests Rust : '+key);
 const html=fs.readFileSync(path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true}),errors=[];
 try{
  const page=await browser.newPage({viewport:{width:1366,height:900},locale:'fr-FR'});
  page.setDefaultTimeout(5000);page.on('pageerror',e=>errors.push(e.message));
  await page.route('**/*',r=>{errors.push(r.request().url());return r.abort()});
  await page.setContent(html.replace('<script>',()=>'<script>('+bridge.toString()+')('+JSON.stringify(views).replaceAll('<','\\u003c')+')</script><script>'));
  const journal=page.locator('#Operations .op-journal'),idle=()=>page.waitForFunction(()=>messages.length>1&&!window.wxBusy());
  await idle();await journal.waitFor();
  const last=()=>page.evaluate(()=>messages.at(-1).form);
  const click=async op=>{const n=await page.evaluate(()=>messages.length);await journal.locator('[data-op="'+op+'"]').first().click();await page.waitForFunction(n=>messages.length>n&&!window.wxBusy(),n)};

  // Le journal suit les reçus de la session. Il ne remplace ni ne masque rien.
  assert.match(await page.locator('#Operations .card').first().innerText(),/Opérations de cette session/);
  assert.equal(await page.locator('#Operations .card').count(),3);
  assert.equal(await journal.locator('tbody tr').count(),25);
  assert.deepEqual(await journal.locator('th').allInnerTexts(),['Heure de la demande','Famille','Opération','Postes','Décision','Résultat','Motif']);
  assert.match(await journal.locator('tbody tr').first().innerText(),/\d\d\/\d\d\/\d{4} \d\d:\d\d/);
  const cells=await journal.locator('tbody tr').evaluateAll(l=>l.slice(0,6).map(r=>[...r.cells].slice(1).map(c=>c.textContent)));
  assert.deepEqual(cells[0],['WAPT','Installer le paquet','24','Confirmée','Transmis','–']);
  assert.deepEqual(cells[3],['Windows','Redémarrage du poste','1','Annulée','–','Annulée par l’utilisateur']);
  assert.deepEqual(cells[5].slice(3),['Confirmée','Fin inconnue','–']);

  // Pastilles, durée, pages et export partent avec leurs seuls champs.
  const chips=journal.locator('[data-op=journalFamily]');
  assert.deepEqual(await chips.allInnerTexts(),['Toutes · 60','Annuaire · 20','WAPT · 30','Windows · 10']);
  assert.deepEqual(await chips.evaluateAll(l=>l.map(b=>b.getAttribute('aria-pressed'))),['true','false','false','false']);
  await chips.nth(1).click();await idle();assert.deepEqual(await last(),{op:'journalFamily',key:'directory'});
  await click('journalNext');assert.deepEqual(await last(),{op:'journalNext'});
  assert.equal(await journal.locator('[name=days]').inputValue(),'30');
  await journal.locator('[name=days]').selectOption('90');
  await click('journalKeep');assert.deepEqual(await last(),{op:'journalKeep',days:'90'});
  await click('journalExport');assert.deepEqual(await last(),{op:'journalExport'});
  // Le filtre des reçus de session garde son message d’origine.
  await page.click('#Operations [data-op=filter]');await idle();
  assert.deepEqual(await last(),{op:'filter',area:'',status:''});

  // Effacer pose une question. Tant qu’elle est ouverte, rien ne rafraîchit l’écran.
  const refresh=()=>page.evaluate(()=>!window.dispatchEvent(new CustomEvent('wxAutoRefresh',{cancelable:true,detail:{}})));
  assert.equal(await refresh(),false);
  await click('journalErase');
  assert.match(await journal.locator('.ws-alert').innerText(),/Effacer définitivement 60 lignes \? Les opérations déjà faites ne changent pas/);
  assert.equal(await refresh(),true,'Question effacée par un rafraîchissement');
  await click('cancelJournal');assert.deepEqual(await last(),{op:'cancelJournal'});
  assert.equal(await journal.locator('.ws-alert').count(),0);
  assert(!(await page.evaluate(()=>messages.map(m=>m.form?.op))).includes('journalApply'));

  // Un texte passe à la ligne entre deux mots, jamais au milieu d’un mot.
  const cut=()=>journal.locator('td').evaluateAll(cells=>{
   const range=document.createRange(),found=new Set();
   for(const cell of cells)for(let walk=document.createTreeWalker(cell,NodeFilter.SHOW_TEXT),text;text=walk.nextNode();)
    for(const m of text.data.matchAll(/\S+/g)){range.setStart(text,m.index);range.setEnd(text,m.index+m[0].length);if(range.getClientRects().length>1)found.add(m[0])}
   return [...found]
  });
  for(const theme of ['light','dark']){
   await page.evaluate(t=>{document.documentElement.dataset.theme=t},theme);
   for(const width of [1366,900,780,510]){
    await page.setViewportSize({width,height:900});
    assert.ok(await journal.evaluate(n=>n.scrollWidth<=n.clientWidth+1),'Journal trop large à '+width);
    assert.deepEqual(await cut(),[],'Mot coupé à '+width)
   }
   if(process.env.WX_SCREENS){await page.setViewportSize({width:1366,height:1000});await journal.scrollIntoViewIfNeeded();await page.screenshot({path:path.join(process.env.WX_SCREENS,'Journal-'+theme+'.png')})}
  }

  // Fonction coupée : le journal disparaît, le reste de l’écran demeure.
  await page.setViewportSize({width:1366,height:900});
  await page.evaluate(()=>window.wxSaveStyle({disabled:['operationJournal']}));
  await page.evaluate(()=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['operationJournal']}})));
  assert(await journal.isHidden()&&await page.locator('#Operations [name=status]').isVisible());
  const before=await page.evaluate(()=>messages.length);
  assert.equal(await page.evaluate(()=>send('Studio',{module:'Operations',revision:0,selected:[],form:{op:'journalExport'}})),false);
  assert.equal(await page.evaluate(()=>messages.length),before);
  assert.equal(await page.evaluate(()=>window.unexpected),undefined);assert.deepEqual(errors,[]);
  console.log('Journal des interventions OK : lignes, pastilles, durée, effacement confirmé, quatre largeurs, fonction coupée.')
 }finally{await browser.close()}
})().catch(e=>{console.error(e.message.slice(0,600),e.stack.slice(-300));process.exitCode=1});
