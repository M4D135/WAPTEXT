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
  deskTicket:'deskTicket',deskNote:'deskNote',deskSettings:'deskPolicy',deskQueue:'deskQueue',
  deskLibrary:'deskLibrary',deskBundleExport:'deskBundleExport',deskBundleImport:'deskBundleImport',deskBundleApply:'deskBundleApply',deskShareExport:'deskShareExport',deskShareImport:'deskShareImport',
  deskShareImportApply:'deskShareImportApply',deskMigration:'deskMigration',
  deskBackupCreate:'deskBackupCreate',deskBackupCreateApply:'deskBackupCreateApply',deskBackupRestore:'deskBackupRestore',
  deskProcedures:'deskProcedures',deskProcedureTemplate:'deskProcedurePreview',
  deskProcedureApply:'deskProcedureSaved',deskProcedureUse:'deskProcedureRun',
  deskProcedureBefore:'deskProcedureBefore',deskProcedureAfter:'deskProcedureAfter',
  deskProcedureFinish:'deskProcedureDone',
  deskSupervision:'deskSupervision',deskWidgetCreate:'deskWidgetPreview',
  deskWidgetApply:'deskWidgetSaved',deskWidgetRefresh:'deskWidgetRefreshed',
  deskProbes:'deskProbes',deskProbeCreate:'deskProbePreview',
  deskProbeApply:'deskProbeSaved',deskProbeRun:'deskProbeRun'};
 const callbacks=[];
 const respond=(action,data,ok=true)=>setTimeout(()=>callbacks.forEach(f=>f({data:{action,data,ok,error:ok?'':'Annulé'}})),10);
 const studio=html=>respond('Studio',{...users,html});
 const list=()=>{
  const t=document.createElement('template');t.innerHTML=users.html;
  const pre=t.content.querySelector('pre.wx-sheet'),sheet=JSON.parse(pre.textContent);
  sheet.rows.find(r=>r.k==='0').p=true;pre.textContent=JSON.stringify(sheet);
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
   if(form.op==='deskProcedureStep')return respond('Studio',views[form.key==='1'?'deskProcedureReady':'deskProcedureStep']);
   if(Object.hasOwn(deskViews,form.op))return respond('Studio',views[deskViews[form.op]]);
   switch(form.op){
    case 'open':case 'search':case 'adColumnsSave':case 'adDismiss':return studio(users.html);
    case 'deskBundleSave':return respond('Studio',{...views.deskLibrary,exportReceipt:{path:'C:\\Exemple\\WAPTEXT-Annuaire.json',bytes:1200}});
    case 'adReport':{
     if(req.selected.length)throw new Error('Données de postes inattendues');
     const exportReceipt=window.missingReceipt?{}:{path:'C:\\Exemple\\Bilan.'+form.format,bytes:4800};
     return respond('Studio',{...users,exportReceipt})
    }
    case 'deskWidgetExport':case 'deskProbeExport':{
     if(req.selected.length)throw new Error('Données de postes inattendues');
     const base=form.op==='deskWidgetExport'?views.deskWidgetRefreshed:views.deskProbeRun;
     const exportReceipt={path:'C:\\Exemple\\'+form.op+'.'+form.format,bytes:3200};
     return respond('Studio',{...base,exportReceipt})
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
  const box=n=>app.locator('.ad-results tbody tr').nth(n).locator('input[type=checkbox]');
  await box(0).waitFor();
  await prefs(['adSelection','adColumns','adSummary','adReport']);
  assert.equal(await app.locator('.ad-results table input[type=checkbox]').count(),0);
  assert(await app.locator('.ad-columns').isHidden());
  assert(await app.locator('.ad-summary.actions').count()>0);
  assert.equal(await app.locator('.ad-summary:visible').count(),0);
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
  await command({op:'adColumnsSave',c2:'1',c4:'1',c8:'1',c64:'1',title:''});
  // La liste relue garde son tri, son filtre et sa ligne. La case attend la réponse de Rust.
  await app.locator('.ad-results .tw-sort').first().click();
  assert.equal(await box(0).isChecked(),false);
  await app.locator('.ad-results [data-op=peek][data-key="0"]').locator('xpath=ancestor::tr').locator('input[type=checkbox]').click();
  await page.waitForFunction(()=>!wxBusy());
  assert.deepEqual((await calls()).at(-1),{op:'adPick',key:'+0'});
  const line=app.locator('.ad-results tr:has([data-op=peek][data-key="0"])');
  assert.equal(await line.getAttribute('aria-selected'),'true');
  assert(await line.evaluate(n=>n===document.activeElement));
  // Le clavier parti ailleurs pendant la relecture n’est pas repris par la liste.
  await line.locator('input[type=checkbox]').click();
  await page.evaluate(()=>{document.activeElement.blur();const i=document.body.appendChild(document.createElement('input'));i.id='ailleurs';i.focus()});
  await page.waitForFunction(()=>!wxBusy());await page.waitForTimeout(30);
  assert.equal(await page.evaluate(()=>{const id=document.activeElement.id;document.getElementById('ailleurs').remove();return id}),'ailleurs');
  assert.equal(await app.locator('.ad-results th[aria-sort=ascending]').count(),1);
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
  assert.equal(await app.locator('.ad-results tbody input[type=checkbox]').count(),3);
  const start=(await calls()).length,desk=app.locator('.ad-desk');
  const blocked=async (key,ops)=>{
   await prefs([key]);
   for(const op of ops){
    assert(await action(op).isHidden());
    assert.equal(await page.evaluate(op=>send('Studio',{module:'Annuaire',form:{op}}),op),false)
   }
   await prefs([])
  };
  for(const key of ['adSelection','adSeries','adDesk'])await blocked(key,['adCheckpointStart','adCheckpointReview','adCheckpointRecall','adCheckpointForget']);
  await blocked('adDesk',['desk','deskSave','deskQueue']);
  await command({op:'desk'});
  assert(await desk.isVisible());
  for(const [key,ops] of [
   ['adIndex',['deskIndex','deskAudit']],['adTicket',['deskTicket']],['adProcedures',['deskProcedures']],
   ['adCollect',['deskCampaign']],['adAssignments',['deskAssignments','deskLinksExport','deskLinksOpen','deskLinksSave']],['adMaintenance',['deskSettings']],
   ['adLibrary',['deskLibrary']],['ldapSearch',['deskLibrary']],
   ['adIndex',['deskMigration','deskCensusStart','deskMigrationApply']],['adMigration',['deskMigration']]
  ])await blocked(key,ops);
  await command({op:'search'});
  await command({op:'deskSave'});
  assert.equal(await action('deskItem').count(),2);
  assert.equal(await action('accountEnable').count(),0);
  assert.equal(await action('accountUnlock').count(),0);
  await blocked('adRetire',['adRetireDisable','adRetireUndo']);
  await blocked('ouDelete',['adRetireUndo']);
  await blocked('leafDelete',['adRetireLeaf','leafDelete']);
  await blocked('adRetire',['adRetireLeaf','leafDelete']);
  await blocked('adHealth',['adHealthLive']);
  await blocked('adHealthLive',['adHealthLive']);
  await blocked('accountDisable',['adRetireDisable']);
  for(const key of ['adIndex','adDesk','objectHistory'])await blocked(key,['adTimeline']);
  await blocked('adPerformance',['adTimingsClear','adTimingsExport']);
  await blocked('adHealth',['adHealth','adHealthCompare']);
  await blocked('adPolicy',['adPolicy','adPolicyCompare']);
  await blocked('adRecycle',['adRecycle','adRecycleRead','prepareRecycleRestore','recycleRestore']);
  await blocked('recycleRestore',['prepareRecycleRestore','recycleRestore']);
  await blocked('adUnitPolicy',['adUnitPolicy','adUnitCompare']);
  await blocked('accountHarden',['prepareAccountHarden','accountHarden']);
  await blocked('accountEnforceExpiry',['prepareAccountEnforceExpiry','accountEnforceExpiry']);
  await blocked('groupMove',['prepareGroupMove','groupMove']);
  await blocked('adMaintenance',['deskBackupTrim','deskBackupTrimApply']);
  for (const key of ['adIndex','adCensus'])await blocked(key,['deskCensusExport','deskCensusExportSave','deskCensusOpen','deskCensusPlan','deskCensusPlanApply','deskCensusNext','deskCensusStop','deskCensusStopApply']);
  await blocked('adCensus',['deskCensusStart','deskCensusSaveApply','deskCensusResume']);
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
  await prefs(['adPolicy']);
  assert(await desk.locator('select.ad-presets').isVisible());
  await prefs([]);
  const preset=desk.locator('select.ad-presets');
  const currentBatch=await desk.locator('[name=batch]').inputValue();
  await desk.locator('[name=probeStart]').fill('2');
  await preset.selectOption('light');
  assert.equal(await desk.locator('[name=batch]').inputValue(),'2');
  assert.equal(await desk.locator('[name=probeStart]').inputValue(),'2');
  assert.equal(await desk.locator('[name=userMinutes]').inputValue(),'120');
  await preset.selectOption('saved');
  assert.equal(await desk.locator('[name=batch]').inputValue(),currentBatch);
  assert.equal(await desk.locator('[name=probeStart]').inputValue(),'0');
  await blocked('adMaintenance',['deskPolicy','deskPurge','deskBackupCreate','deskBackupSettings','deskBackupRestoreApply']);
  await command({op:'search'});
  await command({op:'deskQueue'});
  assert.equal(await desk.locator('progress').getAttribute('value'),'0');
  assert.equal(await desk.locator('progress').getAttribute('max'),'2');
  assert.equal(await action('deskCollect').count(),1);
  assert.equal(await action('deskSkip').count(),1);
  await blocked('adCollect',['deskCollect','deskSkip','deskCampaignName','deskCampaignSwitch','deskCampaignPage','deskCampaignRemove','deskCampaignRemoveApply']);
  await blocked('adDefault',['deskScopeArchive','deskScopeCopy','deskScopeRead','deskScopeApply','deskScopeCensus']);
  await blocked('adSummary',['deskScopeArchive','deskScopeCopy','deskScopeRead','deskScopeApply']);
  await blocked('adCensus',['deskScopeCensus']);
  await blocked('adIndex',['deskScopeCopy','deskScopeRead','deskScopeApply','deskScopeCensus']);
  assert.deepEqual((await calls()).slice(start).map(f=>f.op),[
   'desk','search','deskSave','deskFilter','deskTicket','deskNote','deskSettings','search','deskQueue'
  ]);
  await page.evaluate(()=>document.getElementById('wxFeatures').open=true);
  await page.waitForFunction(()=>document.querySelector('[data-feature=adProcedures]'));
  assert.equal(await page.locator('[data-feature=adProcedures]').count(),1);
  const procStart=(await calls()).length;
  await command({op:'deskProcedures'});
  await prefs(['adProcedures']);
  assert(await desk.locator('.ad-section-procedures').isHidden());
  assert(await action('deskProcedures').isHidden());
  assert(await action('deskTicket').isVisible());
  for(const op of [
   'deskProcedures','deskProcedureTemplate','deskProcedureApply','deskProcedureRestore',
   'deskProcedureUse','deskProcedureFocus','deskProcedureStep','deskProcedureNote',
   'deskProcedureBefore','deskProcedureAfter','deskProcedureFinish'
  ])assert.equal(await page.evaluate(op=>send('Studio',{module:'Annuaire',revision:0,selected:[],form:{op}}),op),false);
  await prefs([]);
  assert(await desk.locator('.ad-section-procedures').isVisible());
  const editor=desk.locator('.ad-procedure-editor');
  await editor.locator(':scope > summary').click();
  const helper=editor.locator('.ad-step-helper');
  await helper.getByLabel('Phase de l’étape').selectOption('diagnostic');
  await helper.getByLabel('Libellé d’étape à insérer').fill('Relire la fiche et épingler le constat avant');
  await helper.getByRole('button',{name:'Insérer l’étape'}).click();
  await helper.getByLabel('Phase de l’étape').selectOption('controle');
  await helper.getByLabel('Libellé d’étape à insérer').fill('Relire la fiche et vérifier l’évolution');
  await helper.getByRole('button',{name:'Insérer l’étape'}).click();
  const stepsText='diagnostic;Relire la fiche et épingler le constat avant\ncontrole;Relire la fiche et vérifier l’évolution';
  assert.equal(await editor.locator('[name=steps]').inputValue(),stepsText);
  await editor.locator('[name=title]').fill('Revue d’accès');
  await editor.locator('[name=goal]').fill('Contrôler les groupes avant et après');
  await command({op:'deskProcedureTemplate',title:'Revue d’accès',goal:'Contrôler les groupes avant et après',steps:stepsText});
  assert.equal(await page.evaluate(()=>document.activeElement?.dataset.op),'deskCancel');
  await command({op:'deskProcedureApply'});
  assert.match(await desk.textContent(),/Revue d’accès · v1/);
  const savedTemplate=desk.locator('details').filter({hasText:'Revue d’accès · v1'});
  await savedTemplate.locator(':scope > summary').click();
  await savedTemplate.locator('[name=subject]').fill('Ticket 2026-042');
  await command({op:'deskProcedureUse',key:'0',subject:'Ticket 2026-042'});
  assert(await action('deskProcedureFinish').isDisabled());
  assert.equal(await page.evaluate(()=>send('Studio',{module:'Annuaire',revision:0,selected:[],form:{op:'deskProcedureBefore'}})),true);
  await page.waitForFunction(n=>sent.length>n&&!wxBusy(),procStart+4);
  assert.match(await desk.textContent(),/Constat avant/);
  await command({op:'deskProcedureStep',key:'0'});
  assert.equal(await page.evaluate(()=>send('Studio',{module:'Annuaire',revision:0,selected:[],form:{op:'deskProcedureAfter'}})),true);
  await page.waitForFunction(n=>sent.length>n&&!wxBusy(),procStart+6);
  assert.match(await desk.textContent(),/Comparaison avant → après/);
  assert.match(await desk.textContent(),/Groupe ajouté/);
  assert.match(await desk.textContent(),/Groupe retiré/);
  assert(await action('deskProcedureFinish').isDisabled());
  await command({op:'deskProcedureStep',key:'1'});
  assert(await action('deskProcedureFinish').isEnabled());
  await command({op:'deskProcedureFinish',key:'0'});
  const reportText=await desk.locator('textarea[readonly]').inputValue();
  assert(reportText.includes('Revue d’accès'));
  assert(reportText.includes('Ticket 2026-042'));
  assert(reportText.includes('Actif · non → oui'));
  assert(reportText.includes('Groupes ajoutés'));
  assert(reportText.includes('Groupes retirés'));
  assert(reportText.includes('Terminée'));
  for(const width of [510,800,1366]){
   await page.setViewportSize({width,height:850});
   assert(await desk.evaluate(n=>n.scrollWidth<=n.clientWidth+1),'Procédures déborde à '+width)
  }
  await page.setViewportSize({width:1366,height:850});
  assert.deepEqual((await calls()).slice(procStart).map(f=>f.op),[
   'deskProcedures','deskProcedureTemplate','deskProcedureApply','deskProcedureUse',
   'deskProcedureBefore','deskProcedureStep','deskProcedureAfter','deskProcedureStep','deskProcedureFinish'
  ]);

  // Lot 2 : Supervision AD (widgets sur filtres sauvegardés) et Sondes d’inventaire (liste fermée).
  assert.equal(await page.locator('[data-feature=adSupervision]').count(),1);
  assert.equal(await page.locator('[data-feature=adProbes]').count(),1);
  const supStart=(await calls()).length;
  await command({op:'deskSupervision'});
  await prefs(['adSupervision']);
  assert(await desk.locator('.ad-section-supervision').isHidden());
  assert(await action('deskSupervision').isHidden());
  assert(await action('deskProbes').isVisible());
  for(const op of [
   'deskSupervision','deskWidgetCreate','deskWidgetApply','deskWidgetRefresh',
   'deskWidgetRefreshAll','deskWidgetDelete','deskWidgetDeleteApply','deskWidgetOpen','deskWidgetExport'
  ])assert.equal(await page.evaluate(op=>send('Studio',{module:'Annuaire',revision:0,selected:[],form:{op}}),op),false);
  await prefs(['ldapSearch']);
  assert(await desk.locator('.ad-section-supervision').isHidden());
  assert(await action('deskSupervision').isHidden());
  assert(await action('deskProbes').isVisible());
  assert.equal(await page.evaluate(()=>send('Studio',{module:'Annuaire',revision:0,selected:[],form:{op:'deskWidgetRefresh'}})),false);
  await prefs([]);
  assert(await desk.locator('.ad-section-supervision').isVisible());
  const widgetForm=desk.locator('.ad-widget-editor');
  await widgetForm.locator('[name=template]').selectOption('0');
  await widgetForm.locator('[name=scope]').selectOption('root');
  await widgetForm.locator('[name=title]').fill('Alertes comptes');
  await widgetForm.locator('[name=section]').fill('Supervision AD');
  await widgetForm.locator('[name=metric]').selectOption('alerts');
  await widgetForm.locator('[name=kind]').selectOption('user');
  await widgetForm.locator('[name=chart]').selectOption('bar');
  await widgetForm.locator('[name=ttl]').fill('60');
  await widgetForm.locator('[name=threshold]').fill('1');
  await command({
   op:'deskWidgetCreate',template:'0',scope:'root',title:'Alertes comptes',section:'Supervision AD',
   metric:'alerts',kind:'user',chart:'bar',ttl:'60',threshold:'1',recursive:'1'
  });
  assert.equal(await page.evaluate(()=>document.activeElement?.dataset.op),'deskCancel');
  await command({op:'deskWidgetApply'});
  assert.match(await desk.textContent(),/Alertes comptes/);
  await command({op:'deskWidgetRefresh',key:'0'});
  assert.match(await desk.textContent(),/Seuil d’alerte atteint/);
  assert.match(await desk.textContent(),/Valide · expire dans/);
  const supExport=desk.locator('.ad-supervision-export');
  await supExport.locator(':scope > summary').click();
  await supExport.locator('select[name=format]').selectOption('pptx');
  await command({op:'deskWidgetExport',format:'pptx'});
  assert.equal(await app.locator('.export-receipt code').textContent(),'C:\\Exemple\\deskWidgetExport.pptx');
  await command({op:'revealExport'});
  for(const width of [510,800,1366]){
   await page.setViewportSize({width,height:850});
   assert(await desk.evaluate(n=>n.scrollWidth<=n.clientWidth+1),'Supervision AD déborde à '+width)
  }
  await page.setViewportSize({width:1366,height:850});

  await command({op:'deskProbes'});
  await prefs(['adProbes']);
  assert(await desk.locator('.ad-section-probes').isHidden());
  assert(await action('deskProbes').isHidden());
  assert(await action('deskSupervision').isVisible());
  for(const op of [
   'deskProbes','deskProbeCreate','deskProbePreset','deskProbeApply',
   'deskProbeRun','deskProbeRunAll','deskProbeDelete','deskProbeDeleteApply','deskProbeExport'
  ])assert.equal(await page.evaluate(op=>send('Studio',{module:'Annuaire',revision:0,selected:[],form:{op}}),op),false);
  await prefs([]);
  assert(await desk.locator('.ad-section-probes').isVisible());
  const probeForm=desk.locator('.ad-probe-editor');
  await probeForm.locator(':scope > summary').click();
  await probeForm.locator('[name=metric]').selectOption('ad_copy_locked');
  assert(await probeForm.locator('[name=siteFilter]').isDisabled());
  assert(await probeForm.locator('[name=days]').isDisabled());
  await probeForm.locator('[name=metric]').selectOption('wapt_stale_contact');
  assert(await probeForm.locator('[name=days]').isEnabled());
  await probeForm.locator('[name=scope]').selectOption('site');
  assert(await probeForm.locator('[name=siteFilter]').isEnabled());
  await probeForm.locator('[name=scope]').selectOption('all');
  assert(await probeForm.locator('[name=siteFilter]').isDisabled());
  await probeForm.locator('[name=metric]').selectOption('wapt_errors');
  await probeForm.locator('[name=title]').fill('Erreurs WAPT par système');
  await probeForm.locator('[name=section]').fill('Sondes WAPT');
  await probeForm.locator('[name=groupBy]').selectOption('os');
  await probeForm.locator('[name=chart]').selectOption('bar');
  await probeForm.locator('[name=ttl]').fill('60');
  await probeForm.locator('[name=threshold]').fill('1');
  await command({
   op:'deskProbeCreate',title:'Erreurs WAPT par système',section:'Sondes WAPT',
   metric:'wapt_errors',scope:'all',groupBy:'os',chart:'bar',ttl:'60',threshold:'1'
  });
  assert.equal(await page.evaluate(()=>document.activeElement?.dataset.op),'deskCancel');
  await command({op:'deskProbeApply'});
  await command({op:'deskProbeRun',key:'0'});
  assert.match(await desk.textContent(),/Erreurs WAPT par système/);
  assert.match(await desk.textContent(),/Seuil d’alerte atteint/);
  assert.match(await desk.textContent(),/Historique/);
  const probeExport=desk.locator('.ad-probes-export');
  await probeExport.locator(':scope > summary').click();
  await probeExport.locator('select[name=format]').selectOption('pdf');
  await command({op:'deskProbeExport',format:'pdf'});
  assert.equal(await app.locator('.export-receipt code').textContent(),'C:\\Exemple\\deskProbeExport.pdf');
  await command({op:'revealExport'});
  for(const width of [510,800,1366]){
   await page.setViewportSize({width,height:850});
   assert(await desk.evaluate(n=>n.scrollWidth<=n.clientWidth+1),'Sondes déborde à '+width)
  }
  await page.setViewportSize({width:1366,height:850});
  assert.deepEqual((await calls()).slice(supStart).map(f=>f.op),[
   'deskSupervision','deskWidgetCreate','deskWidgetApply','deskWidgetRefresh','deskWidgetExport','revealExport',
   'deskProbes','deskProbeCreate','deskProbeApply','deskProbeRun','deskProbeExport','revealExport'
  ]);
  assert.equal(await page.locator('#confirmDialog[open]').count(),0);
  await command({op:'deskLibrary'});
  await desk.locator('details.ad-bundle summary').click();
  for(const key of ['adMaintenance','adColumns','adShare','ldapSearch','adLibrary'])await blocked(key,['deskBundleExport','deskBundleImport','deskBundleApply','deskBundleSave','deskBundleFollow','deskBundleFollowApply','deskBundleCheck','deskBundleStop']);
  await command({op:'deskBundleExport'});
  const bundle=JSON.parse(await desk.locator('.ad-share textarea[readonly]').inputValue());
  assert.equal(bundle.format,'waptext-ad-library');
  assert.equal('snapshots' in bundle,false);
  await command({op:'deskBundleSave'});
  assert.match(await app.locator('.export-receipt code').textContent(),/WAPTEXT-Annuaire.json$/);
  await desk.locator('details.ad-bundle summary').click();
  await command({op:'deskBundleImport'});
  assert.equal(await page.evaluate(()=>document.activeElement?.dataset.op),'deskCancel');
  await command({op:'deskBundleApply'});
  await desk.locator('details:has([data-op=deskShareExport])').first().locator('summary').click();
  for(const key of ['adShare','ldapSearch','adLibrary'])await blocked(key,['deskShareExport','deskShareImport','deskShareImportApply']);
  await command({op:'deskShareExport',key:'0'});
  const exported=JSON.parse(await desk.locator('.ad-share textarea[readonly]').inputValue());
  assert.deepEqual(Object.keys(exported).sort(),['format','ldap','name','v','version']);
  await desk.locator('details.ad-share:not(.ad-bundle) summary').click();
  const share=JSON.stringify({...exported,name:'Postes',v:1,ldap:'(objectCategory=computer)'});
  await desk.locator('[name=share]').fill(share);
  await command({op:'deskShareImport',share});
  assert.equal(await page.evaluate(()=>document.activeElement?.dataset.op),'deskCancel');
  assert.match(await desk.textContent(),/Aucune recherche lancée/);
  await command({op:'deskShareImportApply'});
  assert.match(await desk.textContent(),/Postes · v1/);
  await command({op:'deskMigration'});
  await blocked('adMigration',['deskMigrationToggle','deskMigrationPreview','deskMigrationApply']);
  await command({op:'deskSettings'});
  await command({op:'deskBackupCreate'});
  assert.equal(await page.evaluate(()=>document.activeElement?.dataset.op),'deskCancel');
  await command({op:'deskBackupCreateApply'});
  await command({op:'deskBackupRestore',key:'0'});
  assert.equal(await page.evaluate(()=>document.activeElement?.dataset.op),'deskCancel');
  await blocked('adMaintenance',['deskBackupRestoreApply']);
  // Filtrer une colonne ne réduit que la liste. Les commandes de la recherche gardent tous ses résultats, et l’écran le dit.
  const sheets=await browser.newPage({viewport:{width:1366,height:768},locale:'fr-FR'});sheets.on('pageerror',e=>errors.push(e.message));
  await sheets.addInitScript(bridge,views);
  await sheets.route('**/*',r=>r.request().url()===url?r.fulfill({contentType:'text/html; charset=utf-8',body:html}):r.abort());
  await sheets.goto(url);const told=sheets.getByText(/^Les filtres de colonnes changent seulement cette liste/);
  await sheets.locator('#ad-resultatsTable').waitFor();assert.equal(await told.isVisible(),false);
  await sheets.locator('#ad-resultatsTable .tw-funnel').first().click();await sheets.fill('#wxTableFilter input[type=search]','a');await sheets.keyboard.press('Enter');
  assert.equal(await told.isVisible(),true);await sheets.locator('#ad-resultatsClear').click();assert.equal(await told.isVisible(),false);await sheets.close();
  // La fiche d’un autre compte repart sans filtre : ses groupes ne paraissent pas absents. Les boutons ne partent pas dans la copie.
  const cards=await browser.newPage({viewport:{width:1366,height:768},locale:'fr-FR'});cards.on('pageerror',e=>errors.push(e.message));
  const names=(who,n)=>{
   const html=views.userCard.html.replace(/CN=Exemple,/g,'CN='+who+',');
   assert(html.includes('CN='+who+','));
   return html.replace(/(<table class="ad-names" aria-label="Groupes directs">.*?<tbody>)(.*?)(<\/tbody>)/s,(_,a,b,c)=>{
    const row=b.match(/<tr.*?<\/tr>/s)[0].replace(/ data-object="[^"]*"/,'');
    return a+Array.from({length:n},(_,i)=>row.replace(/<summary>[^<]*<small>[^<]*/,'<summary>Groupe '+i+' <small>Essais').replace(/(<code class="ad-path">)[^<]*/,'$1CN=Groupe '+i)).join('')+c
   })
  };
  await cards.addInitScript(({first,second})=>{
   const back=[];window.sent=[];let html=first;window.chrome=window.chrome||{};
   window.chrome.webview={addEventListener(e,f){if(e==='message')back.push(f)},postMessage(r){
    window.sent.push(r);if(r.form?.op==='findGroup')html=second;
    const data=r.action==='Init'?{page:'Annuaire',accounts:[],active:'',local:'LAB',target:''}:r.action==='Studio'?{module:'Annuaire',revision:r.revision,html}:{};
    setTimeout(()=>back.forEach(f=>f({data:{action:r.action,rid:r.rid,data,ok:true}})),5)
   }}
  },{first:names('Alice',14),second:names('Bob',12)});
  await cards.route('**/*',r=>r.request().url()===url?r.fulfill({contentType:'text/html; charset=utf-8',body:html}):r.abort());
  await cards.goto(url);
  const groups=cards.locator('#Annuaire .tw').filter({has:cards.locator('table[aria-label="Groupes directs"]')}),said=groups.locator('.tw-tools [role=status]');
  await cards.click('#adTab-liens');await groups.waitFor();assert.equal(await groups.locator('.tw-funnel').count(),1);
  await groups.locator('.tw-funnel').click();await cards.fill('#wxTableFilter input[type=search]','Groupe 13');await cards.keyboard.press('Enter');
  assert.equal(await said.textContent(),'1 sur 14 lignes');
  await groups.getByRole('button',{name:/^Copier/}).click();await cards.waitForFunction(()=>sent.some(r=>r.action==='Copy')&&!wxBusy());
  assert.equal(await cards.evaluate(()=>sent.find(r=>r.action==='Copy').text),'Nom, unité et chemin\r\nGroupe 13 Essais CN=Groupe 13');
  await groups.locator('[data-op=findGroup]:visible').first().click();
  await cards.waitForFunction(()=>document.querySelector('#Annuaire .ad-card')?.textContent.includes('CN=Bob')&&!wxBusy());
  assert.equal(await said.textContent(),'12 lignes');await cards.close();
  assert.deepEqual(errors,[]);
  console.log('Annuaire · sélection, colonnes, bilan agrégé, confirmations individuelles, espace local, procédures guidées, supervision AD et sondes validés sur données simulées.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
