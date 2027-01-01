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
 const callbacks=[],steps=['open','root','expand','collapse','again','choose','pin','fold','filter','reveal','leaf','locked',
  'users','combined','peekUser','userCard','audit','nested','searchSaved','cardSaved','records'];
 // Doubles des boutons natifs. Aucune saisie de mot de passe dans la WebView.
 const labels={groupAdd:'Ajouter au groupe',groupRemove:'Retirer du groupe',passwordChange:'Changer le mot de passe',passwordReset:'Réinitialiser le mot de passe',
  groupCreate:'Créer le groupe',groupDelete:'Supprimer le groupe'};
 let groupView='groupOu';
 const advanced={...views.open,html:views.open.html+`
  <section class="ad-test card">
   <div class="ad-membership"><form><label class="field">Objet<input name="lookup" value="Exemple"></label>
    <select name="targetKind"><option value="user">Utilisateur</option></select>
    <button data-op="groupLookup">Rechercher le membre</button></form>
    <button data-op="groupAdd">Ajouter</button><button data-op="groupRemove">Retirer</button>
   </div>
   <button data-op="manageRelation" data-key="0">Préparer le retrait</button>
   <button data-op="passwordChange">Changer</button><button data-op="passwordReset">Réinitialiser</button>
   <button data-op="refresh" data-ldap="1">Relire</button>
   <button data-op="saveSearch" data-ldap="1">Mémoriser</button>
   <button data-op="historyItem" data-key="0" data-ldap="1">Historique LDAP</button>
   <button data-op="reopenSearch" data-key="1" data-ldap="1">Reprendre LDAP</button>
  </section>`};
 window.sent=[];window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')callbacks.push(fn)},
  // Le numéro relie la réponse à sa demande. Il est vérifié ici, puis retiré des comparaisons.
  postMessage({rid,...req}){
   const {action,module,revision,form}=req;
   if(!['SaveStyle','Decision'].includes(action)&&!(Number.isInteger(rid)&&rid>0))throw new Error('Demande sans numéro '+action);
   function reply(data){setTimeout(()=>callbacks.forEach(f=>f({data:{action,data,ok:true}})),8)}
   if(action==='Init')return reply({api:false,page:'Annuaire',accounts:[],active:'',local:'LAB',target:''});
   if(action==='SaveStyle')return reply({style:req.style});
   if(action==='Copy'){window.attributeText=req.text;return reply({})}
   if(action==='Studio'&&module==='Annuaire'){
    if(views.groupTest&&!Object.hasOwn(labels,form.op)){
     const next={open:'groupOu',prepareGroupCreate:'groupCreatePlan',prepareGroupDelete:'groupDeletePlan',
      cancelGroupPlan:groupView==='groupCreatePlan'?'groupOu':'groupCard'}[form.op];
     if(!next)throw new Error('Lecture inattendue de groupe');
     groupView=next;window.sent.push(form);return reply(views[next])
    }
    if(form.op==='ldapSearch'||form.op==='groupLookup'){window.sent.push(form);return reply(advanced)}
    if(form.op==='historyItem'){window.sent.push(form);return reply(views.open)}
    if(Object.hasOwn(labels,form.op)){
     window.sent.push(form);
     return setTimeout(()=>callbacks.forEach(f=>f({data:{action:'Confirmation',ok:true,
      data:{operation:'Studio',token:'test-'+form.op,question:'Vérifiez la fiche de démonstration.',label:labels[form.op],
       challenge:form.op==='groupDelete'&&!window.missingChallenge?'g-lecture':undefined}}})),8)
    }
   }
   if(action==='FindOU'&&req.resumeReceipt){
    window.sent.push(req);
    return reply({CurrentDN:'CN=EXEMPLE-4,OU=Ancien,DC=example,DC=test',TargetDN:'OU=Sud,DC=example,DC=test',NewName:'',AlreadyThere:false})
   }
   if(action==='Studio'&&module==='Annuaire'&&form.op==='accountUnlock'){
    window.sent.push(form);
    return setTimeout(()=>callbacks.forEach(f=>f({data:{action:'Confirmation',ok:true,
     data:{operation:'Studio',token:'test',question:'Déverrouiller le compte utilisateur « exemple » ?'}}})),8)
   }
   if(action==='Move'){
    window.sent.push(req);
    return setTimeout(()=>callbacks.forEach(f=>f({data:{action:'Confirmation',ok:true,
     data:{operation:'Move',token:'move-check',question:'Déplacer EXEMPLE-4 dans OU=Sud ?'}}})),8)
   }
   if(action==='Decision'&&req.token==='move-check'){
    window.sent.push(req);
    return setTimeout(()=>callbacks.forEach(f=>f({data:{action:'Move',ok:false,error:'Opération annulée.'}})),8)
   }
   if(action==='Decision'){
    window.sent.push(req);
    if(views.groupTest&&req.approved)groupView=req.token==='test-groupCreate'?'groupCard':'groupOu';
    return setTimeout(()=>callbacks.forEach(f=>f({data:{action:'Studio',ok:req.approved,
     error:'Opération annulée.',data:views.groupTest?views[groupView]:{...views.open,verified:false,message:'État à vérifier.'}}})),8)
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
  let blocked=0;
  await page.route('**/*',r=>{
   if(r.request().url()===url)return r.fulfill({contentType:'text/html; charset=utf-8',body:html});
   blocked++;return r.abort()
  });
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
  const query=page.locator('#Annuaire .ad-query'),ldap=query.locator('details.ad-ldap');
  const examples=ldap.locator('.ad-ldap-examples'),expression=ldap.locator('textarea[name=ldap]');
  const builder=ldap.locator('details.ad-builder'),syntax=ldap.locator('details:not(.ad-builder)');
  const rules=builder.locator('.ad-builder-rules > div'),mode=builder.getByLabel('Combiner les conditions');
  await ldap.locator(':scope > summary').click();
  assert.equal(await ldap.locator('[data-op=ldapSearch]').getAttribute('aria-keyshortcuts'),'Control+Enter');
  assert.equal(await examples.locator('option').count(),6);
  const [sample]=await examples.selectOption({index:5});
  assert.equal(await expression.inputValue(),sample);
  assert.match(sample,/objectCategory=group/);
  await builder.locator('summary').click();
  await rules.first().getByLabel('Propriété').selectOption('cn');
  await rules.first().getByLabel('Opérateur').selectOption('prefix');
  const literal=rules.first().getByLabel('Valeur de la condition');
  await literal.fill('X');await literal.press('Enter');
  assert.match(await builder.getByRole('status').textContent(),/deux caractères/);
  assert.equal(await expression.inputValue(),sample);
  await literal.fill('Ex(*)\\');
  await builder.getByRole('button',{name:'Ajouter une condition'}).click();
  await rules.last().getByLabel('Propriété').selectOption('department');
  await rules.last().getByLabel('Opérateur').selectOption('empty');
  assert(await rules.last().locator('input').isDisabled());
  await mode.selectOption('|');
  await literal.press('Enter');
  const prepared=String.raw`(|(cn=Ex\28\2a\29\5c*)(!(department=*)))`;
  assert.equal(await expression.inputValue(),prepared);
  assert.equal(await examples.inputValue(),'');
  await examples.selectOption({index:5});
  assert.equal(await page.evaluate(()=>sent.length),1);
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
  assert(await expression.isVisible());
  assert.equal(await examples.inputValue(),sample);
  assert.equal(await expression.inputValue(),sample);
  assert.equal(await rules.count(),2);
  assert(await literal.isVisible());
  assert.equal(await mode.inputValue(),'|');
  assert.equal(await syntax.getAttribute('open'),null);
  assert(await rules.last().locator('input').isDisabled());
  await builder.getByRole('button',{name:'Préparer le filtre'}).click();
  assert.equal(await expression.inputValue(),prepared);
  await rules.last().getByRole('button',{name:'Retirer'}).click();
  assert.equal(await rules.count(),1);
  await builder.locator('summary').click();
  await ldap.locator(':scope > summary').click();
  await button('pin');
  assert.match(await page.textContent('#Annuaire .ad-pins'),/Équipe\+1 · Centre, Nord/);
  await page.click('#Annuaire .ad-query > details:not(.ad-ldap) > summary');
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
  await ldap.locator(':scope > summary').click();
  await syntax.locator('summary').click();await layout();
  await builder.locator('summary').click();await layout();
  await ldap.locator(':scope > summary').click();
  await tree.evaluate(n=>n.scrollIntoView({block:'center'}));await shot('compact');
  assert.equal(await page.evaluate(()=>sent.length),11);
  await button('tree');
  await page.setViewportSize({width:1366,height:900});
  const unlock=page.locator('#Annuaire [data-op=accountUnlock]');
  assert.equal(await unlock.count(),1);
  const fields=page.locator('#Annuaire .ad-attributes');
  const editForm=fields.locator('xpath=..');
  for(const name of ['description','phone','mail']){
   await editForm.locator('[name=field]').selectOption(name,{force:true});
   const shown=fields.locator('[data-attr]:not([hidden])');
   assert.equal(await shown.count(),1);
   assert.equal(await shown.getAttribute('data-attr'),name);
   assert.equal(await editForm.locator('[name=value]').getAttribute('maxlength'),await shown.getAttribute('data-limit'))
  }
  // Les attributs sont dans Détails, la correction dans Actions : « Corriger » change d’onglet.
  const onglet=nom=>page.click('#adTab-'+nom);
  const tech=page.locator('#Annuaire .ad-technical');
  await onglet('details');
  await tech.locator('summary').click();
  const attrSort=tech.locator('thead th').first();
  for(const order of ['ascending','descending']){
   await attrSort.locator('.tw-sort').click();
   assert.equal(await attrSort.getAttribute('aria-sort'),order)
  }
  await tech.locator('input[type=search]').fill('otherMobile');
  assert.equal(await tech.locator('tbody tr:visible').count(),1);
  await tech.locator('#ad-technicalCopy').click();
  await page.waitForFunction(()=>window.attributeText&&!wxBusy());
  assert.match(await page.evaluate(()=>attributeText),/^Attribut LDAP\tChamp\tValeur observée\tLimite de saisie\r\notherMobile\t/);
  assert.doesNotMatch(await page.evaluate(()=>attributeText),/Corriger|objectGUID/);
  await tech.getByRole('button',{name:'Corriger otherMobile'}).click();
  assert.equal(await editForm.locator('[name=field]').inputValue(),'otherMobile');
  assert(await editForm.locator('[name=value]').evaluate(n=>n.maxLength>256&&n===document.activeElement));
  assert.equal(await page.locator('#adTab-actions').getAttribute('aria-selected'),'true');
  assert.equal(await page.locator('#Annuaire .ad-accountHarden dt').count(),9);
  assert.equal(await page.locator('#Annuaire .ad-accountHarden input[name=sensitive]').count(),1);
  assert.equal(await page.locator('#Annuaire .ad-accountHarden input[name=preauth]').count(),0);
  await onglet('details');await tech.locator('summary').click();
  await onglet('actions');await editForm.locator('xpath=..').locator(':scope > summary').click();await onglet('etat');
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
  // À partir de la fiche suivante, chaque lecture doit rester volontaire.
  // Seul le double Rust conserve les deux relevés dans son vecteur en mémoire.
  const network=blocked;
  // La synthèse d’incident reprend certains boutons de la fiche.
  const action=op=>page.locator('#Annuaire [data-op="'+op+'"]:not(.ad-incident *)');
  const read=op=>call({op},()=>action(op).click());
  const prefs=disabled=>page.evaluate(disabled=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled}})),disabled);
  // L’aide des droits est autonome, filtre et copie les seules lignes affichées.
  const matrix=page.locator('#Annuaire .ad-rights');
  const matrixCalls=await page.evaluate(()=>sent.length);
  await matrix.locator(':scope > summary').click();
  const gateRow=matrix.locator('tbody tr[data-key="adHealth adHealthLive"]');
  await prefs(['adHealth']);
  assert.equal(await gateRow.locator('td').last().textContent(),'Masquée');
  await prefs([]);
  assert.equal(await gateRow.locator('td').last().textContent(),'Activée');
  await matrix.locator('#ad-rightsSearch').fill('replication');
  assert.equal(await matrix.locator('tbody tr:visible').count(),1);
  await matrix.locator('#ad-rightsCopy').click();
  await page.waitForFunction(()=>window.attributeText?.includes('réplication')&&!wxBusy());
  const csv=await page.evaluate(()=>attributeText);
  assert.equal(csv.split('\r\n').length,2);
  assert(csv.startsWith('Opération\tFamille\tEffet'));
  assert(csv.includes('NTDS')&&!csv.includes('Désactiver un compte'));
  await matrix.locator('#ad-rightsClear').click();
  for(const [column,value] of [['Famille','Annuaire'],['Effet','Suppression']]){
   await matrix.locator('.tw-funnel[aria-label="Filtrer '+column+'"]').click();
   await page.locator('#wxTableFilter .tw-values label').filter({hasText:value}).first().click();
   await page.locator('#wxTableFilter button[type=submit]').click()
  }
  assert(await matrix.locator('tbody tr:visible').count()>=3);
  assert(await matrix.locator('tbody tr:visible').evaluateAll(list=>list.every(r=>r.cells[2].textContent==='Suppression')));
  await matrix.locator('thead th').first().locator('.tw-sort').click();
  assert.equal(await matrix.locator('thead th').first().getAttribute('aria-sort'),'ascending');
  await matrix.locator('#ad-rightsSearch').fill('aucune opération correspondante');
  assert(await matrix.locator('#ad-rightsCopy').isDisabled());
  await prefs(['adRights']);
  assert(await matrix.isHidden());
  await prefs([]);
  await matrix.locator(':scope > summary').click();
  assert.equal(await page.evaluate(()=>sent.length),matrixCalls);
  const switches=['ldapSearch','groupAdd','groupRemove','passwordChange','passwordReset'];
  await page.evaluate(()=>document.getElementById('wxFeatures').open=true);
  await page.waitForFunction(()=>document.querySelector('[data-feature=ldapSearch]'));
  const total=await page.locator('#wxFeatures [data-feature]').count();
  for(const key of [...switches,'groupCreate','groupDelete','objectHistory'])assert.equal(await page.locator('[data-feature="'+key+'"]').count(),1);
  await query.locator('[name=query]').fill('Ce champ ne part pas avec LDAP');
  await query.locator('[name=kind]').selectOption('computer');
  await query.locator('[name=recursive]').check();
  await ldap.locator(':scope > summary').click();
  await prefs(['adBuilder']);
  assert(await builder.isHidden());assert(await expression.isVisible());
  await prefs([]);
  const [systems]=await examples.selectOption({index:1});
  await expression.press('End');
  const typed=await page.evaluate(()=>sent.length);
  await expression.press('Enter');
  assert.equal(await expression.inputValue(),systems+'\n');
  assert.equal(await examples.inputValue(),'');
  assert.equal(await page.evaluate(()=>sent.length),typed);
  await expression.fill(systems);
  await call({op:'ldapSearch',kind:'computer',recursive:'1',ldap:systems},()=>expression.press('Control+Enter'));
  const panel=page.locator('#Annuaire .ad-test');
  const command=op=>panel.locator('[data-op="'+op+'"]');
  const forced=op=>command(op).evaluate(b=>b.click());
  const guarded=await page.evaluate(()=>sent.length);
  await prefs(switches);
  assert.match(await page.textContent('#wxFeatures summary small'),/5 désactivées/);
  assert(await ldap.isHidden());assert(await panel.locator('.ad-membership').isHidden());
  assert.equal(await panel.locator('[data-ldap="1"]').count(),4);
  assert.equal(await page.evaluate(()=>send('Studio',{module:'Annuaire',form:{op:'historyItem',key:'0'}})),false);
  await action('ldapSearch').evaluate(b=>b.click());
  for(const op of ['historyItem','reopenSearch','refresh','saveSearch','groupLookup','manageRelation',...switches.slice(1)]){
   assert(await command(op).isHidden());await forced(op)
  }
  assert.equal(await page.evaluate(()=>sent.length),guarded);
  await prefs(['groupRemove']);
  assert(await command('groupAdd').isVisible());assert(await command('manageRelation').isHidden());
  await call({op:'groupLookup',lookup:'Exemple',targetKind:'user'},()=>command('groupLookup').click());
  await prefs(['groupAdd']);
  assert(await command('groupRemove').isVisible());assert(await command('groupAdd').isHidden());
  assert(await command('manageRelation').isVisible());
  await prefs([]);
  assert.match(await page.textContent('#wxFeatures summary small'),/Tout activé/);
  const verbs=['Ajouter au groupe','Retirer du groupe','Changer le mot de passe','Réinitialiser le mot de passe'];
  for(const [i,op] of switches.slice(1).entries()){
   await command(op).click();await page.waitForSelector('#confirmDialog[open]');
   assert.deepEqual(await page.evaluate(()=>sent.at(-1)),{op});
   assert.equal(await page.textContent('#approve'),verbs[i]);
   assert(await page.isDisabled('#approve'));assert(await page.locator('#stop').isHidden());
   await page.click('#cancelConfirm');await page.waitForFunction(()=>!wxBusy());
   assert.deepEqual(await page.evaluate(()=>sent.at(-1)),{action:'Decision',token:'test-'+op,approved:false})
  }
  await call({op:'historyItem',key:'0'},()=>command('historyItem').click());
  const before=await page.evaluate(()=>sent.length);
  await query.locator('[name=query]').fill('');
  await query.locator('[name=kind]').selectOption('user');
  await query.locator('[name=match]').selectOption('exact');
  await query.locator('[name=recursive]').uncheck();
  await call({op:'list',kind:'user',query:'',match:'exact'},()=>action('list').click());
  assert.equal(await action('peek').count(),3);
  assert.equal(await action('lockouts').count(),0);
  const filters=page.locator('#Annuaire form:has([data-op=filter])');
  const control=name=>filters.locator('[name="'+name+'"]');
  // Sans critère, les filtres sont repliés : les lignes viennent d’abord.
  const repli=page.locator('#Annuaire .ad-refine');
  assert.equal(await repli.evaluate(n=>n.open),false);await repli.locator(':scope>summary').click();
  await control('column').selectOption('account');
  await control('filter').fill('exemple');
  await filters.locator('summary').click();
  await control('state').selectOption('enabled');
  assert.equal(await control('activity').count(),0);
  assert.equal(await control('userActivity').locator('option[value=userInactive90]').count(),1);
  assert.equal(await control('userActivity').locator('option[value=userUndated]').count(),1);
  assert.equal(await control('passwordState').locator('option[value=pwdSoon]').count(),1);
  await control('lock').selectOption('locked');
  await control('passwordState').selectOption('pwdNever');
  await call({op:'filter',column:'account',filter:'exemple',sort:'name',state:'enabled',
   lock:'locked',expiry:'',passwordState:'pwdNever',userActivity:'',presence:'',modified:'',changes:''},
   ()=>control('filter').press('Enter'));
  assert.equal(await action('peek').count(),1);
  assert.equal(await action('peek').textContent(),'Exemple');
  assert.equal(await control('lock').inputValue(),'locked');
  assert.equal(await filters.locator('details[open]').count(),1);
  await call({op:'peek',key:'0'},()=>action('peek').click());
  assert.equal(await action('nestedGroups').count(),0);
  assert.equal(await action('lockouts').count(),0);
  await read('detail');
  assert.equal(await action('lockouts').count(),1);
  assert.equal(await action('nestedGroups').count(),1);
  const card=page.locator('#Annuaire section.card.tint');
  const history=card.locator('.ad-object-history');
  await onglet('details');
  assert(await history.isVisible());
  await prefs(['objectHistory']);assert(await history.isHidden());
  await history.locator('[data-op=archiveRow]').evaluateAll(nodes=>nodes.forEach(n=>n.click()));
  await prefs([]);assert(await history.isVisible());await onglet('etat');
  assert.doesNotMatch(await card.textContent(),/PC-TEMOIN|Équipe indirecte/);
  await call({op:'lockouts',key:'1'},()=>action('lockouts').click());
  assert.match(await card.textContent(),/10:42:00 UTC.*PC-TEMOIN/s);
  assert.doesNotMatch(await card.textContent(),/Équipe indirecte/);
  await onglet('liens');
  await call({op:'nestedGroups',key:'groups'},()=>action('nestedGroups').click());
  assert.match(await card.textContent(),/Groupes imbriqués · 1/);
  const chain=card.locator('details').filter({hasText:'Équipe indirecte'});
  await chain.locator('summary').click();
  assert.equal(await chain.locator('ol li').count(),2);
  assert.match(await chain.locator('ol li').first().textContent(),/Lecture directe/);
  assert.match(await chain.locator('ol li').last().textContent(),/Équipe indirecte/);
  assert.match(await card.textContent(),/PC-TEMOIN/);
  await read('saveSearch');
  await onglet('actions');await read('saveCard');
  await call({op:'records'},()=>card.locator('[data-op=records]').click());
  const records=page.locator('#Annuaire section.card').filter({hasText:'Relevés et interventions'});
  assert.equal(await records.locator('tbody tr').count(),3);
  assert.equal(await records.locator('[data-op=reopenSearch]').count(),1);
  assert.equal(await records.locator('[data-op=recordA]').count(),1);
  assert.doesNotMatch(await records.textContent(),/PC-TEMOIN|Équipe indirecte/);
  assert.deepEqual(await page.evaluate(n=>sent.slice(n).map(q=>q.op),before),
   ['list','filter','peek','detail','lockouts','nestedGroups','saveSearch','saveCard','records']);
  assert.equal(await page.locator('#confirmDialog[open]').count(),0);
  const resume=records.getByRole('button',{name:'Vérifier le déplacement restant'});
  for(const key of ['records','Ou','move']){
   await prefs([key]);
   assert.equal(await resume.count(),0);
   await page.evaluate(()=>document.querySelector('#Annuaire [data-view=Ou][data-key]').click());
   assert.equal(await page.inputValue('#target'),'')
  }
  await prefs([]);
  await resume.click();
  await page.waitForSelector('#Ou:not([hidden])');
  assert.equal(await page.inputValue('#target'),'EXEMPLE-4');
  assert.equal(await page.textContent('#newOU'),'OU=Sud,DC=example,DC=test');
  assert.deepEqual(await page.evaluate(n=>sent.slice(n),before+9),
   [{action:'FindOU',target:'EXEMPLE-4',resumeReceipt:'abcdefghijklmnopqrstuv'}]);
  assert.equal(await page.locator('#confirmDialog[open]').count(),0);
  await page.click('#move');
  await page.waitForSelector('#confirmDialog[open]');
  assert.match(await page.textContent('#confirmText'),/Déplacer EXEMPLE-4.*Sud/);
  assert(await page.isDisabled('#approve'));
  await page.click('#cancelConfirm');
  await page.waitForFunction(()=>!wxBusy());
  assert.deepEqual(await page.evaluate(()=>sent.slice(-2)),[
   {action:'Move',target:'EXEMPLE-4'},{action:'Decision',token:'move-check',approved:false}]);
  assert(await page.isDisabled('#move'));
  await groupLifecycle(browser,views,html,url,errors);
  assert.equal(blocked,network);
  assert.deepEqual(errors,[]);
  console.log('Explorateur AD simulé, arbre, clavier, filtres combinés et LDAP, confirmations, groupes, relevés et '+total+' fonctions OK.');
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});

// Les quatre vues proviennent des mêmes fiches que le moteur Rust.
// Seul le transport est doublé. Aucun compte de domaine n’est nécessaire.
async function groupLifecycle(browser,views,html,url,errors){
 const page=await browser.newPage({viewport:{width:800,height:780},locale:'fr-FR'});
 page.setDefaultTimeout(5000);
 page.on('pageerror',err=>errors.push(err.message));
 await page.addInitScript(bridge,{...views,groupTest:true});
 await page.route('**/*',r=>{
  if(r.request().url()===url)return r.fulfill({contentType:'text/html; charset=utf-8',body:html});
  errors.push('Accès réseau inattendu');return r.abort()
 });
 await page.goto(url);
 const panel=page.locator('#Annuaire'),box=page.locator('#confirmDialog');
 const button=op=>panel.locator('[data-op="'+op+'"]');
 const sent=()=>page.evaluate(()=>sent.at(-1)),idle=()=>page.waitForFunction(()=>!wxBusy());
 const prefs=disabled=>page.evaluate(disabled=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled}})),disabled);
 const form=panel.locator('.ad-group-create'),plan=panel.locator('.ad-group-plan');
 const fits=async n=>assert(await n.evaluate(x=>x.scrollWidth<=x.clientWidth+1&&document.documentElement.scrollWidth<=innerWidth));
 const disabled=async(op,key)=>{
  const count=await page.evaluate(()=>sent.length);
  await prefs([key]);
  assert(await button(op).isHidden());
  if(op==='prepareGroupDelete')assert(await panel.locator('.ad-group-delete').isHidden());
  assert.equal(await page.evaluate(op=>send('Studio',{module:'Annuaire',form:{op}}),op),false);
  assert.equal(await page.evaluate(()=>sent.length),count);
  await prefs([])
 };
 await form.waitFor();await disabled('prepareGroupCreate','groupCreate');
 const draft={name:'Lecture',account:'g-lecture',scope:'global',category:'security',description:'Accès en lecture'};
 const prepare=async()=>{
  if(!await form.evaluate(n=>n.open))await form.locator(':scope > summary').click();
  for(const [key,value] of Object.entries(draft)){
   const input=form.locator('[name="'+key+'"]');
   if(key==='scope'||key==='category')await input.selectOption(value);else await input.fill(value)
  }
  await fits(form);
  await form.locator('[name=account]').press('Enter');
  await plan.waitFor();await idle();
  assert.deepEqual(await sent(),{op:'prepareGroupCreate',...draft});
  assert.equal(await box.isVisible(),false);
  assert(await button('cancelGroupPlan').evaluate(n=>n===document.activeElement));
  await fits(plan)
 };
 await prepare();
 await disabled('groupCreate','groupCreate');
 await button('cancelGroupPlan').click();await form.waitFor();
 assert.deepEqual(await sent(),{op:'cancelGroupPlan'});
 await prepare();
 await button('groupCreate').click();await box.waitFor();
 assert.deepEqual(await sent(),{op:'groupCreate'});
 assert(await page.isHidden('#confirmGroup'));assert(await page.isDisabled('#approve'));
 await page.check('#confirmReviewed');await page.click('#approve');await idle();
 assert.deepEqual(await sent(),{action:'Decision',token:'test-groupCreate',approved:true});
 await disabled('prepareGroupDelete','groupDelete');
 await page.click('#adTab-actions');await button('prepareGroupDelete').click();await plan.waitFor();await idle();
 assert.deepEqual(await sent(),{op:'prepareGroupDelete'});
 await disabled('groupDelete','groupDelete');
 await page.evaluate(()=>{window.missingChallenge=true});
 await button('groupDelete').click();await idle();
 const cancel={action:'Decision',token:'test-groupDelete',approved:false};
 assert.deepEqual(await sent(),cancel);assert(await box.isHidden());
 await page.evaluate(()=>{window.missingChallenge=false});
 const field=page.locator('#confirmGroupInput');
 for(const approve of [false,true]){
  await button('groupDelete').click();await box.waitFor();
  assert.deepEqual(await sent(),{op:'groupDelete'});
  assert.equal(await field.inputValue(),'');
  assert.equal(await page.textContent('#confirmGroupId'),'g-lecture');
  assert(await page.isDisabled('#approve'));assert(await page.isHidden('#stop'));
  assert.equal(await page.evaluate(()=>document.activeElement.id),'cancelConfirm');
  await field.fill('g-lecture');assert(await page.isDisabled('#approve'));
  await page.check('#confirmReviewed');assert(await page.isEnabled('#approve'));
  for(const wrong of ['G-lecture','g-lecture ','g-lectur','']){
   await field.fill(wrong);assert(await page.isDisabled('#approve'))
  }
  await page.evaluate(()=>{const b=document.getElementById('approve');b.disabled=false;b.click()});
  assert(await box.isVisible());
  await field.fill('g-lecture');
  if(process.env.WX_SCREENS&&approve)await page.screenshot({path:path.join(process.env.WX_SCREENS,'Annuaire-suppression.png')});
  if(approve)await page.click('#approve');else await page.keyboard.press('Escape');
  await idle();
  assert.deepEqual(await sent(),approve?{...cancel,approved:true,challenge:'g-lecture'}:cancel)
 }
 await form.waitFor();await page.close()
}
