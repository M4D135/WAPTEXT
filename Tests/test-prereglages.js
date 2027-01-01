'use strict';
// Fonctionnalités : préréglages, effets en cascade, aperçu et enregistrement, sur la page assemblée.
const assert=require('node:assert/strict'),{chromium}=require('playwright'),{start}=require('./natif-lectures.js');
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME});
 const saves=t=>t.page.evaluate(()=>natif.calls.filter(q=>q.action==='SaveStyle').map(q=>q.style));
 const open=async(options={})=>{
  const t=await start(browser,{connect:false,viewport:{width:1366,height:768},...options,style:{disabled:[],origin:{disabled:'profile',thresholds:'default'},...options.style}});
  await t.page.evaluate(()=>show('Reglages'));await t.answer('Studio',{module:'Reglages',revision:0,html:'<p>Transferts</p>'});
  assert.doesNotMatch(await t.status(),/Vue indisponible|relevé modifié/);
  await t.click('#wxFeatures > summary');return t
 };
 const box=(t,key)=>t.page.locator('#wxFeatures [data-feature="'+key+'"]'),preset=(t,name)=>t.page.locator('#wxFeatures').getByRole('button',{name,exact:true}).click();
 const off=t=>t.page.evaluate(()=>[...document.querySelectorAll('#wxFeatures [data-feature]:not(:checked)')].map(n=>n.dataset.feature).sort());
 const head=t=>t.text('#wxFeatures > summary small');
 const essais={
  // Le vrai catalogue de la page : une fonction ajoutée sans classement échoue ici.
  async catalogue(){
   const t=await open();
   const r=await t.page.evaluate(()=>{
    const R=wxPrereglages,all=wxFeatures.catalog();
    return {all,known:all.map(f=>f.key),named:R.named,choices:R.presets.map(p=>{const {off,undecided}=R.choose(all,p.key);return [p.key,{off:[...R.effective(all,off)],undecided}]})}
   });
   for(const [key,{undecided}] of r.choices)assert.deepEqual(undecided,[],key+' ne classe pas ces fonctions');
   assert.deepEqual(r.named.filter(k=>!r.known.includes(k)),[],'Nom de fonction disparu');
   const cut=Object.fromEntries(r.choices.map(([k,v])=>[k,new Set(v.off)])),of=kind=>r.all.filter(f=>f.kind===kind).map(f=>f.key);
   assert(of('write').length>45&&of('host').length>8,of('write').length+' '+of('host').length);
   const kept=['operationJournal','sendReceipts'];
   for(const key of of('write'))for(const p of ['read','watch'])assert.equal(cut[p].has(key),!kept.includes(key),p+' '+key);
   for(const key of of('host'))assert(cut.watch.has(key)&&(!cut.read.has(key)||key==='series'),key);
   for(const key of ['restart','groupAdd','passwordReset','deploy.install','accountHarden','technicalEdit','upload','removeHost'])assert(cut.read.has(key),key);
   for(const key of ['Postes','Annuaire','lockouts','Supervision','services','sessions','readOnly'])assert(!cut.read.has(key),key);
   for(const key of ['Parc','Postes','Terrain','map','services','restart','groupAdd','send','deploy.install','tracking','Accueil','bitlocker','guides','news'])assert(!cut.field.has(key),key);
   for(const key of ['Supervision','slides','Analyse','wads','imageWrite','campaign','Depot','build','upload','acl','aclWrite','Menu','menuWrite','campaignRule','slideCheck','boardWall','rightsLink','rightsRead','waptRoles'])assert(cut.field.has(key),key);
   for(const key of ['Supervision','slides','map','analyses','fleetSoftware','Annuaire','Postes','tableExport','summaries','slideCheck','boardWall','serverCards','rightsRead','waptRoles'])assert(!cut.watch.has(key),key);
   for(const key of ['Toolbox','services','Ping','Reboot','send','deploy.install','remoteDesktop'])assert(cut.watch.has(key),key);
   for(const [k,set] of Object.entries(cut))assert(!set.has('readOnly')&&(k!=='all'||!set.size),k);
   await t.end()
  },
  async cascade(){
   const t=await open();
   assert.match(await t.text('#wxFeatures'),/Ces choix viennent de : votre profil Windows/);
   assert.match(await t.text('#wxFeatures label:has([data-feature=send])'),/Masque aussi : Installer/);
   assert.match(await t.text('#wxFeatures label:has([data-feature=removeHost])'),/Éteint au départ/);
   await box(t,'send').uncheck();
   assert.equal(await head(t),'En attente · 1 désactivée · 6 masquées en plus');
   const wait=await t.text('#wxFeatures .wx-pending');
   assert(wait.includes('Rien ne change avant Appliquer')&&wait.includes('Déploiement · 1 désactivée, 6 masquées avec elles')&&wait.includes('Désactivées : Envoi des actions WAPT.'),wait);
   assert.match(await t.text('#wxFeatures label:has([data-feature="deploy.audit"])'),/Masquée avec « Envoi des actions WAPT »/);
   assert(await t.page.evaluate(()=>wxFeatures.can('send')));assert.deepEqual(await saves(t),[]);
   await preset(t,'Annuler');assert.equal(await head(t),'Tout activé');assert(await t.page.locator('#wxFeatures .wx-pending').isHidden());
   await box(t,'send').uncheck();await preset(t,'Appliquer');
   assert.deepEqual(await saves(t),[{disabled:['send']}]);
   assert.deepEqual(await t.page.evaluate(()=>['send','deploy.install','deploiement'].map(wxFeatures.can)),[false,false,true]);
   // Un appel direct suit la même règle que l’écran.
   const count=(await t.calls('Admin')).length;
   assert.equal(await t.page.evaluate(()=>send('Admin',{op:'Deploy',operation:'install'})),false);
   assert.equal((await t.calls('Admin')).length,count);await t.end()
  },
  async prereglages(){
   const t=await open();
   await preset(t,'Terrain');
   assert.match(await t.text('#wxFeatures'),/Terrain\. Garde Postes/);assert.deepEqual(await saves(t),[]);
   assert(await t.page.locator('#nav [data-go=Supervision]').isVisible());
   const folds=t.page.locator('#wxFeatures .wx-pending details');assert(await folds.count()>=4);await t.shot('prereglages-terrain');
   await folds.first().locator('summary').focus();await t.page.keyboard.press('Enter');assert(await folds.first().evaluate(n=>n.open),'L’aperçu s’ouvre au clavier');
   await preset(t,'Annuler');assert.equal((await off(t)).join(),'adCopyManagers,cachePurge,cancelTask,removeHost,secondWindow','Annuler rend les cases d’avant');
   await preset(t,'Terrain');await preset(t,'Appliquer');
   for(const id of ['Supervision','wads','Depot','Analyse'])assert(await t.page.locator('#nav [data-go='+id+']').isHidden(),id);
   // Une rubrique repliée du menu cache ses entrées sans les couper.
   for(const id of ['Postes','Annuaire'])assert.equal(await t.page.locator('#nav [data-go='+id+']').evaluate(n=>n.hidden),false,id);
   assert.equal((await saves(t)).length,1);
   // Un autre préréglage repart de zéro, et le dernier remet tout sauf ce qui est livré éteint.
   await preset(t,'Lecture seule');assert(await box(t,'Supervision').isChecked()&&!await box(t,'restart').isChecked());
   await preset(t,'Tout activé');assert.deepEqual(await off(t),['adCopyManagers','cachePurge','cancelTask','removeHost','secondWindow']);
   await box(t,'removeHost').check();await preset(t,'Tout activé');assert(await box(t,'removeHost').isChecked(),'Une case allumée exprès le reste');
   await preset(t,'Appliquer');assert.deepEqual((await saves(t)).at(-1),{disabled:[],enabled:['removeHost']});await t.end()
  },
  async responsables(){
   const t=await open();
   assert(!await t.page.evaluate(()=>wxFeatures.can('adCopyManagers')));
   const avant=(await t.calls('Studio')).length;
   for(const form of [{manager:'inconnu'},{what:'manager'}])
    assert.equal(await t.page.evaluate(f=>send('Studio',{module:'Annuaire',form:{op:'deskAuditCompare',...f}}),form),false);
   assert.equal((await t.calls('Studio')).length,avant);
   await box(t,'adCopyManagers').check();await preset(t,'Appliquer');
   assert(await t.page.evaluate(()=>wxFeatures.can('adCopyManagers')));
   await box(t,'adTeam').uncheck();await preset(t,'Appliquer');
   assert(!await t.page.evaluate(()=>wxFeatures.can('adCopyManagers')));
   await t.end()
  },
  async copie(){
   const t=await open({style:{disabled:['Toolbox','inconnuePlusTard']}});
   assert.match(await head(t),/^1 désactivée · 16 masquées en plus$/);
   await preset(t,'Copier les fonctions désactivées');
   const text=(await t.calls('Copy')).at(-1).text;
   assert(text.startsWith('Fonctions désactivées de WAPTEXT\r\n')&&text.includes('- Services Windows du poste (masquée avec une autre)')&&text.includes('- Retrait d’une fiche WAPT (livrée éteinte)'),text);
   assert(!/PC-LAB|wapt\.exemple|LABO|inconnuePlusTard/.test(text));
   await box(t,'motion').uncheck();await preset(t,'Appliquer');
   assert((await saves(t))[0].disabled.includes('inconnuePlusTard'),'Une clé plus récente est gardée');await t.end()
  },
  async ecrans(){
   for(const [name,options] of [['petit-sombre',{viewport:{width:900,height:600},theme:'dark'}],['clair',{}]]){
    const t=await open(options);await box(t,'Toolbox').uncheck();await t.page.locator('#wxFeatures').evaluate(n=>n.scrollIntoView());
    await t.shot('prereglages-'+name);
    assert(await t.page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth&&document.querySelector('#wxFeatures').scrollWidth<=document.querySelector('#wxFeatures').clientWidth+1),name);await t.end()
   }
  }
 };
 const wanted=process.argv.slice(2);
 for(const [name,run] of Object.entries(essais))if(!wanted.length||wanted.includes(name)){try{await run()}catch(e){console.error('Échec dans '+name);throw e}}
 await browser.close();console.log('Préréglages OK · '+Object.keys(essais).join(', '))
})().catch(e=>{console.error(e);process.exit(1)});
