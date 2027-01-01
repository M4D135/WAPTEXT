'use strict';
// Sites et codes : trois modes, pastilles, contrôles, dépôt et fichier maître. Les vues viennent
// des essais Rust, sur un parc fictif. Aucun fichier ni réseau.
const {chromium}=require('playwright'),fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {start}=require('./natif-lectures');
const views=JSON.parse(fs.readFileSync(path.join(__dirname,'vues.json'),'utf8'));
const table=[
 {key:'server',title:'Serveur WAPT',now:1,next:null,kept:true,names:[]},
 {key:'sites',title:'Lieux',now:3,next:4,added:2,changed:1,removed:1,names:['Atelier · ajouté','Dépôt · ajouté','Campus · modifié','Ancien · retiré'],more:0},
 {key:'disabled',title:'Fonctions désactivées',now:0,next:2,added:2,changed:0,removed:0,names:[],more:0,off:['geo','cle.inconnue'],on:[]}];
const proposal=(over={})=>({html:'<section class="card pk-proposal"><h2>Comparer avant de remplacer</h2></section>',proposal:{title:'Fichier choisi',rows:table,id:'7',same:false,write:true,whole:false,reopen:true,locks:false,...over}});
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  const ready=t=>t.page.waitForFunction(()=>!locked());
  // Répond avec la vue de Rust, au relevé courant de la page.
  const answer=async(t,op,view,extra={})=>{
   await t.waiting(op);
   await t.page.evaluate(([op,view,extra])=>{const q=natif.take(op);natif.reply(q,view&&{...view,module:q.module,revision:q.revision},extra)},[op,view,extra]);await ready(t)
  };
  const last=async(t,op)=>(await t.calls(op)).at(-1).form;
  const open=async(t,id,view=views[id+'-open'])=>{
   const n=(await t.calls('open')).length;await t.page.evaluate(id=>show(id),id);
   if((await t.calls('open')).length>n||await t.page.evaluate(()=>natif.waiting.some(q=>q.form?.op==='open')))await answer(t,'open',view)
  };
  for(const theme of ['light','dark']){
   const t=await start(browser,{theme,style:{theme},viewport:{width:1366,height:768}}),{page}=t,root=page.locator('#Lieux');
   await open(t,'Lieux');
   // Trois modes d’une seule entrée, chacun gardant son identifiant.
   const modes=page.locator('#pageModes button');
   assert.deepEqual(await modes.evaluateAll(l=>l.map(b=>b.textContent.trim())),['Sites et lieux','Configuration portable','Entreprise']);
   assert.equal(await page.locator('nav [data-go=Pack]:visible, nav [data-go=Entreprise]:visible').count(),0);
   assert.equal(await root.locator('[data-studio] [data-view=Pack]').count(),0,'Un onglet ne se double pas d’un bouton');
   for(const id of ['Pack','Entreprise']){await open(t,id);assert.equal(await t.on(),id)}
   await page.keyboard.press('Alt+ArrowLeft');await page.waitForFunction(()=>document.body.dataset.page==='Pack');
   await page.evaluate(()=>natif.waiting.some(q=>q.form?.op==='open'))&&await answer(t,'open',views['Pack-open']);
   await open(t,'Lieux');

   // Pastilles : les nombres viennent des fiches, la liste suit et l’export suit la liste.
   const facts=views['Lieux-open'].places,chip=k=>root.locator('[data-chip='+k+']');
   assert(facts.length>5,'Vue Rust avec ses lieux');
   for(const [key,test] of [['all',()=>true],['noCode',p=>!p.code],['noPoint',p=>!p.point],['linked',p=>p.linked],['preprod',p=>p.preprod],['empty',p=>p.posts===0]]){
    const n=facts.filter(test).length;assert((await chip(key).innerText()).endsWith('· '+n),key);
    assert.equal(await chip(key).isDisabled(),!n&&key!=='all',key)
   }
   const pick=['empty','noPoint','noCode','linked'].find(k=>facts.filter({empty:p=>p.posts===0,noPoint:p=>!p.point,noCode:p=>!p.code,linked:p=>p.linked}[k]).length);
   if(pick){
    await chip(pick).press('Enter');
    assert.equal(await root.locator('table[data-places] tbody tr:visible').count(),Number((await chip(pick).innerText()).split('· ')[1]));
    assert.equal(await chip(pick).getAttribute('aria-pressed'),'true');await chip('all').click()
   }
   await t.shot('sites-'+theme);
   // Sans accent ni majuscule.
   await root.locator('table[data-places]').evaluate(n=>n.closest('.tw').querySelector('input[type=search]').dataset.essai='1');
   await page.fill('[data-essai]','VEGA');assert.match(await root.locator('table[data-places] tbody tr:visible').first().innerText(),/Véga/);await page.fill('[data-essai]','');

   // Contrôle et doublons, sur des nombres choisis ici.
   const view=structuredClone(views['Lieux-open']);
   view.controle=[{from:'BB',to:'AA',name:'Siège',posts:null,point:null,state:'Destination sans coordonnées'},{from:'CC',to:'AA',name:'Siège',posts:4,point:'48.000000 · 2.000000',state:'Correct'}];
   const card=(key,label,posts)=>({key,label,town:'Ville',code:'A'+key,posts});
   view.doublons={total:1,rows:[{why:'Points à 90 m l’un de l’autre',sure:false,a:card('0','Nord',3),b:card('1','<img src=x> Sud',null)}]};
   view.places=view.places.map(p=>({...p,posts:null}));
   await page.evaluate(()=>studioView.run('open'));await answer(t,'open',view);
   assert.match(await chip('empty').innerText(),/· –$/);assert.match(await chip('empty').getAttribute('data-why'),/Chargez le parc/);
   await root.getByRole('button',{name:'Contrôler les rattachements'}).press('Enter');
   const panel=root.locator('#lxPanel');
   assert.match(await panel.innerText(),/Une ligne à vérifier sur 2/);assert.match(await panel.locator('tbody tr').first().innerText(),/BB[\s\S]*AA · Siège[\s\S]*–[\s\S]*–[\s\S]*Destination sans/);
   await t.shot('sites-controle-'+theme);
   await root.getByRole('button',{name:'Rechercher des doublons'}).click();
   assert.match(await panel.innerText(),/Un doublon possible/);assert.match(await panel.innerText(),/postes inconnus/);assert.equal(await panel.locator('img').count(),0);
   await t.shot('sites-doublons-'+theme);
   await panel.getByRole('button',{name:'Garder « Nord »'}).click();await t.waiting('mergePlaces');
   assert.deepEqual(await last(t,'mergePlaces'),{op:'mergePlaces',key:'0',other:'1'});
   await answer(t,'mergePlaces',views['Lieux-mergePlaces']);
   assert(await root.getByRole('button',{name:'Confirmer la fusion'}).isVisible());assert.equal(await root.locator('.lx-chips,.lx-checks,.lx-zone').count(),0);
   await root.locator('[data-op=cancelPlaces]').first().click();await answer(t,'cancelPlaces',views['Lieux-open']);
   assert.equal((await t.calls('applyPlaces')).length,0);

   // Miniature locale avant la confirmation des coordonnées.
   await page.evaluate(()=>studioView.run('open'));await answer(t,'open',views['Lieux-editPlace']);
   assert(await root.locator('.lx-mini svg .lx-point').isVisible());assert.match(await root.locator('.lx-mini').innerText(),/44\.200000 · 4\.600000/);
   await t.shot('sites-point-'+theme);
   await root.locator('[data-op=cancelPlaces]').first().click();await answer(t,'cancelPlaces',views['Lieux-open']);

   // Dépôt : la zone seule reçoit, un fichier refusé n’envoie rien.
   const drop=(where,files)=>page.evaluate(([where,files])=>{
    const data=new DataTransfer();for(const [name,body] of files)data.items.add(new File([body],name));
    const n=document.querySelector(where),over=new DragEvent('dragover',{bubbles:true,cancelable:true,dataTransfer:data}),e=new DragEvent('drop',{bubbles:true,cancelable:true,dataTransfer:data});
    n.dispatchEvent(over);const lit=!!document.querySelector('.lx-over');n.dispatchEvent(e);
    return {lit,left:!!document.querySelector('.lx-over'),kept:over.defaultPrevented&&e.defaultPrevented}
   },[where,files]);
   assert.deepEqual(await drop('#Lieux table',[['a.csv','Nom']]),{lit:false,left:false,kept:true});
   for(const [files,why] of [[[['a.exe','x']],/Format non pris/],[[['a.csv','']],/vide/],[[['a.csv','x'],['b.csv','y']],/un seul/],[[['a.csv','x'.repeat(1600000)]],/trop volumineux/]]){
    assert.deepEqual(await drop('.lx-zone',files),{lit:true,left:false,kept:true});await page.waitForFunction(w=>new RegExp(w).test(document.querySelector('#status').textContent),why.source)
   }
   assert.equal((await t.calls('dropPlaces')).length,0);
   await drop('.lx-zone strong',[['lieux.csv','Nom;Code\nDépôt;AA']]);await t.waiting('dropPlaces');
   const sent=await last(t,'dropPlaces');assert.equal(sent.name,'lieux.csv');assert.equal(Buffer.from(sent.data,'base64').toString('utf8'),'Nom;Code\nDépôt;AA');
   await answer(t,'dropPlaces',views['Lieux-dropPlaces']);
   assert(await root.locator('select[name=label]').isVisible());assert.equal(await root.locator('select[name=code]').inputValue(),'1');
   await t.shot('sites-depot-'+theme);
   await root.locator('select[name=town]').selectOption('');await root.locator('[data-op=mapPlaces]').click();await t.waiting('mapPlaces');
   assert.deepEqual(await last(t,'mapPlaces'),{op:'mapPlaces',label:'0',aliases:'',code:'1',town:'',lat:'',lon:''});
   await answer(t,'mapPlaces',null,{ok:false,error:'Ligne 2 : nom absent.'});assert.match(await t.status(),/Ligne 2/);

   // Fichier maître : copies, comparaison, accord et annulation.
   const pack={...views['Pack-open'],compare:true,undo:true,copies:{rows:[
    {name:'WAPTEXT-Master-20261231-235959.json',date:'31/12/2026 23:59:59',size:2048,reason:null,places:3,widgets:0},
    {name:'WAPTEXT-Master-20261230-080000.json',date:'30/12/2026 08:00:00',size:12,reason:'Format ou contenu du fichier maître invalide.',places:null,widgets:null}]}};
   await open(t,'Pack',pack);
   if(!await page.locator('.pk-copies').count()){await page.evaluate(()=>studioView.run('open'));await answer(t,'open',pack)}
   const copies=page.locator('.pk-copies');
   assert.match(await copies.locator('tbody tr').nth(0).innerText(),/31\/12\/2026 23:59:59[\s\S]*2 Kio[\s\S]*3[\s\S]*0[\s\S]*Lisible/);
   assert.match(await copies.locator('tbody tr').nth(1).innerText(),/–[\s\S]*–[\s\S]*invalide/);assert(await copies.locator('tbody tr').nth(1).getByRole('button').isDisabled());
   await copies.scrollIntoViewIfNeeded();await t.shot('maitre-copies-'+theme);
   await page.getByRole('button',{name:'Comparer un fichier…'}).click();await answer(t,'compareMaster',proposal());
   const box=page.locator('.pk-proposal'),line=i=>box.locator('tbody tr').nth(i);
   assert.match(await box.innerText(),/4 ajouts · 1 modification · 1 retrait/);
   assert.match(await line(0).innerText(),/1[\s\S]*–[\s\S]*–[\s\S]*inchangée/);
   assert.match(await line(2).innerText(),/Désactivées : .+ et 1 autre fonction/);assert.doesNotMatch(await box.innerText(),/cle\.inconnue|geo\b/);
   await t.shot('maitre-comparaison-'+theme);
   await box.getByRole('button',{name:'Reprendre ces réglages'}).click();
   const ask=page.locator('dialog[open]');assert.match(await ask.innerText(),/copie datée/);
   await ask.getByRole('button',{name:'Annuler'}).click();assert.equal((await t.calls('applyMaster')).length,0);
   await box.getByRole('button',{name:'Reprendre ces réglages'}).click();await page.check('#confirmReviewed');await page.click('#approve');await t.waiting('applyMaster');
   assert.deepEqual(await last(t,'applyMaster'),{op:'applyMaster',key:'7'});await answer(t,'applyMaster',{...pack,message:'Remplacé.'});
   assert.equal((await t.calls('applyMaster')).length,1);
   await page.getByRole('button',{name:'Annuler le dernier réglage…'}).click();await answer(t,'undoMaster',proposal({write:false,whole:true}));
   assert.equal(await box.getByRole('button',{name:'Revenir à cet état'}).count(),0);assert.match(await box.innerText(),/Comparaison seule/);
   await box.getByRole('button',{name:'Fermer'}).click();await answer(t,'open',pack);
   // Avant l’export, le contenu exact. « non inclus » n’est jamais un zéro.
   await page.locator('#Pack [data-op=exportPortable]').first().click();await answer(t,'exportPortable',views['Pack-exportPortable']);
   const recap=page.locator('.pk-recap');assert.match(await recap.innerText(),/Aucun fichier n’est encore écrit/);assert.match(await recap.innerText(),/WAPTEXT-Master\.json · [\d,.\s]+ (Kio|octets)/);assert.doesNotMatch(await recap.innerText(),/\b0 (avec|préprod)|Inconnu/);assert.match(await recap.innerText(),/Serveur WAPT\s+non inclus/i);
   await t.shot('maitre-recapitulatif-'+theme);assert.equal((await t.calls('save')).length,0);
   await recap.getByRole('button',{name:'Annuler'}).click();await answer(t,'open',pack);

   // Ctrl + K ouvre l’onglet, puis pose le curseur sur la commande.
   await open(t,'Entreprise');
   await page.keyboard.press('Control+k');await page.fill('#quickInput','doublons lieux');
   await page.locator('#quickRows button',{hasText:'Rechercher des doublons'}).click();
   if(await page.evaluate(()=>natif.waiting.some(q=>q.form?.op==='open')))await answer(t,'open',views['Lieux-open']);
   await page.waitForFunction(()=>document.activeElement?.dataset.check==='twins');
   // Une commande absente de cet état le dit.
   await page.evaluate(()=>wxLieux.reach(wxLieux.spots().find(s=>s.feature==='masterCopies')));
   if(await page.evaluate(()=>natif.waiting.some(q=>q.form?.op==='open')))await answer(t,'open',views['Pack-open']);
   if(await page.locator('.pk-copies').count()){await page.evaluate(()=>studioView.run('open'));await answer(t,'open',views['Pack-open']);await page.evaluate(()=>wxLieux.reach(wxLieux.spots().find(s=>s.feature==='masterCopies')))}
   await page.waitForFunction(()=>/seulement avec une configuration portable/.test(document.querySelector('#status').textContent),null,{timeout:12000});
   // Aucun débordement à la plus petite taille.
   await page.setViewportSize({width:900,height:600});
   for(const id of ['Lieux','Pack','Entreprise']){await open(t,id);assert(await page.evaluate(()=>document.querySelector('main').scrollWidth<=document.querySelector('main').clientWidth+1),id);await t.shot('petit-'+id+'-'+theme)}
   await t.end()
  }

  // Une fonction coupée retire son contrôle, sa ligne de recherche et le premier mode.
  {
   const t=await start(browser,{style:{disabled:['Lieux','masterCopies','masterCompare']}}),{page}=t;
   assert.deepEqual(await page.evaluate(()=>wxLieux.spots().filter(s=>s.page==='Lieux'||/maître/.test(s.title)).map(s=>s.title)),[]);
   await page.locator('nav [data-go=Lieux]').evaluate(b=>b.click());await answer(t,'open',{...views['Pack-open'],compare:true,copies:{rows:[]}});
   assert.equal(await t.on(),'Pack');assert.equal(await page.locator('.pk-compare,.pk-copies').count(),0);await t.end()
  }
  // Lecture seule : comparer reste permis, remplacer non.
  {
   const t=await start(browser,{style:{readOnly:true}}),{page}=t;
   await open(t,'Pack',{...views['Pack-open'],compare:true});await page.getByRole('button',{name:'Comparer un fichier…'}).click();await answer(t,'compareMaster',proposal());
   const go=page.locator('.pk-proposal [data-write]');await page.locator('.pk-proposal [data-write][aria-disabled=true]').waitFor();
   await go.click({force:true});assert.equal(await page.locator('dialog[open]').count(),0);
   await page.evaluate(()=>studioView.play('applyMaster',{},'7'));assert.equal((await t.calls('applyMaster')).length,0);await t.end()
  }
  console.log('Sites et codes : modes, pastilles, contrôles, fusion, dépôt, miniature, comparaison, copies, export, recherche et lecture seule OK')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
