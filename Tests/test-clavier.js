'use strict';
// Tout au clavier, sur toutes les vues fictives : lien d’évitement, curseur rendu après une fenêtre,
// annonces, tableaux nommés, commandes atteignables et nommées, états lisibles sans la couleur.
const assert=require('node:assert/strict'),{chromium}=require('playwright'),{start}=require('./natif-lectures.js'),nativeViews=require('./vues-rust.js');

// Installé dans la page : ce qui se clique, ce que Tab atteint, et ce qui manque à une vue.
// lost : jamais atteint. mute : sans nom. loose : se clique sans pouvoir recevoir le curseur.
// plain : état dit par la couleur seule. tables, heads : tableau sans nom, titre sans portée.
// tall : la fenêtre entière défile.
const watch=()=>{
 const seen=n=>n.checkVisibility({visibilityProperty:true})&&n.getClientRects().length>0;
 const focusable='button,input,select,textarea,a[href],summary,[tabindex]';
 const short=n=>n.localName+(n.id?'#'+n.id:'')+[...n.classList].slice(0,3).map(c=>'.'+c).join('')+' «'+(n.getAttribute('aria-label')||n.textContent||n.placeholder||'').trim().replace(/\s+/g,' ').slice(0,36)+'»';
 const reached=new Set();
 document.addEventListener('focusin',e=>reached.add(e.target));
 const text=n=>(n?.textContent||'').trim();
 function named(n){
  const by=(n.getAttribute('aria-labelledby')||'').split(' ').some(id=>id&&text(document.getElementById(id)));
  const label=n.labels&&[...n.labels].some(l=>[...l.childNodes].some(c=>c!==n&&text(c)));
  return !!((n.getAttribute('aria-label')||'').trim()||by||label||n.title.trim()||(!/^(input|select|textarea)$/.test(n.localName)&&text(n)))
 }
 // Une série se parcourt aux flèches : un seul de ses éléments reçoit Tab.
 const series=n=>n.type==='radio'?[...document.getElementsByName(n.name)]:n.tabIndex>=0?[]:[...n.closest('[role=tablist],[role=tree],[role=listbox],[role=menu],[role=group],[role=toolbar],[role=radiogroup],nav,table')?.querySelectorAll(focusable)||[]];
 window.clavier={
  open(){reached.clear();for(const d of document.querySelectorAll('main details'))d.open=true},
  // Un rendu de Rust posé dans son écran, comme le fait la page. Il est lu sans être parcouru.
  draw(id,html){
   if(page!==id)show(id);
   const n=$(id);n.innerHTML=html;wxFormat.fill(n);wxClavier.rendered(n);return clavier.read(n)
  },
  read(n){
   for(const d of n.querySelectorAll('details'))d.open=true;
   for(const c of n.querySelectorAll(focusable))if(c.tabIndex>=0)reached.add(c);
   return clavier.report(n)
  },
  // Une fenêtre ouverte, son nom et ses commandes. L’écran masqué se rouvre d’un clic ou d’une touche, où que ce soit.
  box(d){
   const got=clavier.read(d),name=d.getAttribute('aria-label')||text(document.getElementById(d.getAttribute('aria-labelledby')));
   if(getComputedStyle(d).cursor==='pointer')got.loose=[];
   return {...got,unnamed:name?[]:[d.id||short(d)]}
  },
  report(root,without=''){
   const mine=[...root.querySelectorAll('*')].filter(n=>seen(n)&&!(without&&n.closest(without)));
   const all=mine.filter(n=>n.matches(focusable)&&!n.disabled&&!n.closest('[inert],[aria-disabled=true]'));
   // Le texte du pied de page ouvre les messages à la souris. La cloche fait la même chose au clavier.
   const loose=mine.filter(n=>getComputedStyle(n).cursor==='pointer'&&n.id!=='status'&&!n.closest(focusable+',label,svg')&&!n.querySelector(focusable));
   const signs=/[✓!✕…○?]/,colored=mine.filter(n=>n.matches('.tag:is(.ok,.warn,.bad,.db-error,.ad-fresh,.ad-expired),.wx-state'));
   const tables=mine.filter(n=>n.localName==='table');
   // Un titre ou une carte qui reçoit le curseur par programme n’est pas une commande.
   const quiet=n=>n.tabIndex<0&&!n.matches('button,input,select,textarea,a,summary,[role=button],[role=tab],[role=treeitem]');
   return {
    count:all.length,
    // Un texte masqué hors de sa zone défilante allonge la fenêtre : l’en-tête part avec le premier défilement.
    tall:document.scrollingElement.scrollHeight>innerHeight||document.body.scrollHeight>innerHeight?['+'+(Math.max(document.scrollingElement.scrollHeight,document.body.scrollHeight)-innerHeight)+' px']:[],
    lost:all.filter(n=>!reached.has(n)&&!quiet(n)&&!series(n).some(m=>m!==n&&reached.has(m))).map(short),
    mute:all.filter(n=>!quiet(n)&&!named(n)).map(short),
    loose:loose.filter(n=>!loose.includes(n.parentElement)).map(short),
    plain:colored.filter(n=>!signs.test(getComputedStyle(n,'::before').content+(n.querySelector('i')?.textContent||''))).map(short),
    tables:tables.filter(n=>!(text(n.caption)||n.getAttribute('aria-label')||text(document.getElementById(n.getAttribute('aria-labelledby'))))).map(short),
    heads:tables.flatMap(n=>[...n.querySelectorAll('th')]).filter(n=>!n.scope).map(short)
   }
  }
 }
};

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  // Le carnet du poste et sa note fictive : la liste À traiter et ses fenêtres sont lues remplies.
  const kept={kind:'host',id:'00000000-0000-4000-8000-000000000001',name:'PC-LAB-0001',label:'pret',text:'À rendre avec sa sacoche',reminder:'2026-10-10',created:'2026-10-01',updated:'2026-10-02'};
  const t=await start(browser,{count:12,init:{notes:true}}),p=t.page,go=await nativeViews(t,{hosts:{},notes:{revision:1,rows:[kept]}},{treeToggle:'expand'});
  await p.evaluate(watch);
  const eval_=(fn,arg)=>p.evaluate(fn,arg),press=key=>p.keyboard.press(key),until=(fn,arg)=>p.waitForFunction(fn,arg);
  const at=()=>eval_(()=>document.activeElement.id||document.activeElement.dataset.op||document.activeElement.className||document.activeElement.localName);

  // Le premier Tab propose de passer le menu et l’en-tête. Entrée mène au titre, Tab entre dans l’écran.
  await go('Postes');await eval_(()=>{document.body.tabIndex=-1;document.body.focus();document.body.removeAttribute('tabindex')});
  await press('Tab');assert.equal(await at(),'wxSkip');
  const link=await p.locator('#wxSkip').boundingBox();assert(link.y>=0&&link.width>90,'Lien invisible sous le curseur');await t.shot('clavier-lien');
  await press('Enter');assert.equal(await at(),'title');assert((await p.locator('#wxSkip').boundingBox()).y<0);
  await press('Tab');assert(await eval_(()=>!!document.activeElement.closest('main')));

  // Chaque écran, parcouru avec Tab, tous volets ouverts.
  const faults=[],views=await eval_(()=>Object.keys(pages));let total=0;
  // Un volet ouvert peut lancer une lecture, reprise plus tard si la page est occupée. Elle fige l’écran et
  // prend le curseur : attendre que tout soit calme.
  const calm=()=>eval_(()=>new Promise(done=>{let still=0;const look=()=>{still=wxBusy()?0:still+1;if(still>4)done();else setTimeout(look,50)};look()}));
  const note=(place,got)=>{for(const kind of Object.keys(got))if(got[kind].length)faults.push(place+' · '+kind+' · '+[...new Set(got[kind])].slice(0,8).join(' ; '))};
  for(const view of views){
   await go(view);await eval_(()=>clavier.open());await calm();await p.focus('#title');
   let steps=0,inside=true;
   // La position est relue une fois sur dix : une centaine de lignes demande plusieurs centaines de Tab.
   while(inside&&steps<700){for(let i=0;i<10;i++)await press('Tab');steps+=10;inside=await eval_(()=>!!document.activeElement.closest('main'))}
   if(inside)faults.push(view+' · curseur pris · '+await at());
   const {count,...got}=await eval_(()=>clavier.report(document.getElementById(page)));total+=count;note(view,got)
  }
  // Le cadre commun, puis chaque état fictif rendu par Rust, dans son écran.
  await eval_(()=>clavier.open());const ajouts=await p.locator('#wxDesk button:visible,#deskTree button:visible,#deskTree summary:visible').count();for(let i=0;i<90+ajouts;i++)await press('Tab');
  {const {count,...got}=await eval_(()=>clavier.report(document.body,'main,dialog'));total+=count;note('cadre',got)}
  const states=[...Object.entries(nativeViews.views),...Object.entries(nativeViews.tree).map(([k,v])=>['Annuaire-'+k,v])].filter(([,v])=>v.html);
  assert.ok(states.length>90);
  for(const [name,view] of states){
   const {count,...got}=await eval_(([id,html])=>clavier.draw(id,html),[name.split('-')[0],view.html]);
   total+=count;note(name,got)
  }
  assert.deepEqual(faults,[]);
  // Tout tableau commun porte un nom, y compris ceux qui n’existent qu’avec leurs lignes. Les points du tableau de bord ont trois formes.
  assert.deepEqual(await eval_(()=>[document.querySelector('#machineTable').caption?.textContent.trim(),wxTableau.create({id:'essai',label:'Bilan Windows des postes',columns:[{key:'a',title:'A'}]}).table.getAttribute('aria-label')]),
   ['Postes WAPT','Bilan Windows des postes']);
  assert.equal(new Set(await eval_(()=>['ok','off','unknown'].map(kind=>{
   const n=document.createElement('i');n.className='db-dot '+kind;$('dashboard').append(n);
   const s=getComputedStyle(n),shape=[s.height,s.borderTopWidth,s.backgroundColor==='rgba(0, 0, 0, 0)'].join();n.remove();return shape
  }))).size,3);

  // Toute fenêtre rend le curseur au bouton d’origine et porte un nom.
  await go('Postes');
  const boxes=await eval_(()=>document.querySelectorAll('dialog').length);assert.ok(boxes>8);
  for(let i=0;i<boxes;i++){
   await p.focus('#finder');const got=await eval_(i=>{
    const d=document.querySelectorAll('dialog')[i],ready=d.childElementCount&&!['confirmDialog','wxPrint','fcTicketDialog','ntDialog','ntExport'].includes(d.id);
    d.showModal();const got=ready&&clavier.box(d);d.close();return got
   },i);
   // Le filtre d’une colonne, la confirmation, l’aperçu avant impression et les notes se remplissent à l’ouverture. Ils sont lus plus bas.
   if(got){const {count,...rest}=got;total+=count;note('fenêtre '+i,rest)}
   await until(()=>document.activeElement.id==='finder')
  }
  assert.deepEqual(faults,[]);
  // Le filtre d’une colonne se construit à l’ouverture.
  await p.locator('#Postes thead th button').nth(1).focus();await press('Shift+F10');
  {const {count,...got}=await eval_(()=>clavier.box(document.querySelector('dialog[open]')));total+=count;note('filtre de colonne',got);assert.deepEqual(faults,[])}
  await press('Escape');await until(()=>document.activeElement.closest('#Postes thead'));
  // L’aperçu avant impression aussi, et il rend le curseur à son bouton.
  await p.focus('#machinePrint');await press('Enter');await p.locator('#wxPrint').waitFor();
  {const {count,...got}=await eval_(()=>clavier.box($('wxPrint')));total+=count;note('aperçu avant impression',got);assert.deepEqual(faults,[])}
  await press('Escape');await until(()=>document.activeElement.id==='machinePrint');
  // La note pour ticket, la note d’un poste et l’export de la liste, ouverts comme par leur bouton.
  await go('Traiter');await p.locator('#ntListTable tbody input[type=checkbox]').first().check();
  for(const [id,open] of Object.entries({fcTicketDialog:()=>wxTicket.open(wxSource.current().hosts[0]),ntDialog:()=>wxCarnet.open({kind:'host',id:wxSource.current().hosts[0].uuid,name:'PC-LAB-0001'}),ntExport:()=>$('ntShare').click()})){
   await p.focus('#finder');await eval_(open);await p.locator('#'+id).waitFor();
   {const {count,...got}=await eval_(id=>clavier.box($(id)),id);total+=count;note(id,got)}
   await press('Escape');await until(()=>document.activeElement.id==='finder')
  }
  assert.deepEqual(faults,[]);await go('Postes');
  // Ouverte depuis un menu déjà refermé, elle le rend à la ligne.
  await p.locator('#Postes tr.cx-host').nth(2).focus();await press('Shift+F10');
  await p.locator('#wxMenu button').filter({hasText:'Débloquer'}).click();await p.locator('#wxRepair').waitFor();
  await press('Escape');await until(()=>document.activeElement===document.querySelectorAll('#Postes tr.cx-host')[2]);
  // La vue est redessinée pendant que la fenêtre est ouverte : même commande, même rang.
  await go('Terrain');await p.locator('#Terrain [data-op=site]').nth(3).focus();
  const key=await eval_(()=>document.activeElement.dataset.key);
  await press('?');await eval_(()=>{const n=$('Terrain');n.replaceChildren(...[...n.childNodes].map(c=>c.cloneNode(true)))});await press('Escape');
  await until(key=>document.activeElement.dataset.key===key&&document.activeElement.dataset.op==='site',key);
  // Le bouton a disparu avec son écran : retour au titre, jamais en haut de page.
  await press('?');await eval_(()=>$('Terrain').replaceChildren());await press('Escape');await until(()=>document.activeElement.id==='title');
  // Dans une fenêtre, un clic sur du texte ne ramène pas le curseur au dernier bouton.
  await p.focus('#title');await press('?');await p.locator('#wxKeys h3').first().click();await p.waitForTimeout(60);
  assert.notEqual(await eval_(()=>document.activeElement.localName),'button');await press('Escape');await until(()=>document.activeElement.id==='title');

  // Une seule annonce par changement de cible, de lot ou de sélection. Rien pendant la saisie.
  await eval_(()=>{window.said=[];new MutationObserver(()=>said.push($('wxSay').textContent)).observe($('wxSay'),{childList:true})});
  const heard=async()=>{await p.waitForTimeout(700);return eval_(()=>said.splice(0))};
  await heard();await p.fill('#target','PC-LAB-0004');assert.deepEqual(await heard(),[]);
  await go('Postes');await heard();await p.locator('#Postes tr.cx-host').first().focus();await press('Enter');assert.deepEqual(await heard(),['Poste cible pc-lab-0001.wxdemo.local']);
  await go('Postes');await p.locator('#Postes tbody input[type=checkbox]').first().check();
  assert.equal(await t.text('#machineSelected'),'1 sélectionné');assert.deepEqual(await heard(),['Sélection, 1 poste']);assert.equal(await p.locator('#Postes :is(#machineSelected,#machineBatchSummary)[aria-live]').count(),0,'Le compteur ne le redit pas');
  await go('Terrain');await eval_(()=>{wxPostes.useBatch([0,1,2],wxSource.current().revision);wxPostes.useBatch([0,1,2,3],wxSource.current().revision)});
  // Deux sélections de suite, une cible vidée : une seule phrase, sur l’état final.
  assert.deepEqual(await heard(),['Aucun poste cible. Sélection, 4 postes']);
  await go('Annuaire');await heard();
  await eval_(html=>clavier.draw('Annuaire',html),nativeViews.tree.users.html);assert.deepEqual(await heard(),[],'Première liste');
  for(const [n,text] of [['3','Annuaire, 3 sur 100 sélectionnés'],['0','Annuaire, 0 sur 100 sélectionnés']]){
   await eval_(html=>clavier.draw('Annuaire',html),nativeViews.tree.users.html.replace('0 / 100 sélectionnés',n+' / 100 sélectionnés'));assert.deepEqual(await heard(),[text])
  }
  // La vue suivante n’a plus de sélection avant la fin de l’annonce : rien à dire, pas même « Annuaire ».
  await eval_(html=>{clavier.draw('Annuaire',html);clavier.draw('Annuaire','<p>Vue fictive sans sélection</p>')},nativeViews.tree.users.html.replace('0 / 100 sélectionnés','3 / 100 sélectionnés'));assert.deepEqual(await heard(),[]);
  assert.deepEqual(t.faults,[]);await p.context().close();

  // L’opération confirmée fige l’écran. Le bouton retrouve le curseur à la réponse, au clavier de bout en bout.
  for(const answer of ['approve','cancelConfirm']){
   const c=await start(browser,{count:3}),q=c.page,on=()=>q.evaluate(()=>document.activeElement.id);
   await q.evaluate(watch);await q.evaluate(()=>show('Reboot'));await q.fill('#target','PC-LAB-0002');await q.focus('#restart');await q.keyboard.press('Enter');await c.waiting('Restart');
   await q.evaluate(()=>{const {rid}=natif.waiting.find(q=>q.action==='Restart');natif.emit({action:'Confirmation',ok:true,rid,data:{operation:'Restart',token:'jeton',question:'Redémarrer le poste fictif ?',changes:[{label:'Session ouverte',before:'Oui',after:'Fermée'}]}})});
   await q.locator('#confirmDialog').waitFor();assert.equal(await on(),'cancelConfirm');
   {const {count,...got}=await q.evaluate(()=>clavier.box($('confirmDialog')));total+=count;note('confirmation',got);assert.deepEqual(faults,[])}
   await q.focus('#confirmReviewed');await q.keyboard.press('Space');await q.focus('#'+answer);await q.keyboard.press('Enter');
   await q.waitForFunction(()=>natif.calls.some(q=>q.action==='Decision'));assert(!await q.locator('#confirmDialog').isVisible());await q.waitForTimeout(300);
   assert(await q.evaluate(()=>locked()));await c.answer('Restart',{status:'Demande fictive traitée'},answer==='approve'?{}:{ok:false,error:'Opération annulée.'});
   await q.waitForFunction(()=>!locked()&&document.activeElement.id==='restart');assert.deepEqual(c.faults,[]);await q.context().close()
  }

  // Pendant une lecture, l’annonce attend la fin. Coupée dans Réglages, elle se tait.
  for(const mute of [false,true]){
   const u=await start(browser,{count:12,style:mute?{disabled:['speak']}:{}});
   await u.page.evaluate(()=>{window.said=[];new MutationObserver(()=>said.push($('wxSay').textContent)).observe($('wxSay'),{childList:true})});
   await u.page.evaluate(()=>{show('Terrain');wxPostes.useBatch([0,1],wxSource.current().revision)});await u.waiting('Studio');await u.page.waitForTimeout(1100);
   assert.deepEqual(await u.page.evaluate(()=>said),[]);
   await u.answer('Studio',{module:'Terrain',html:'<p>Vue fictive</p>',revision:1});await u.page.waitForTimeout(1100);
   assert.deepEqual(await u.page.evaluate(()=>said),mute?[]:['Sélection, 2 postes']);
   assert.deepEqual(u.faults,[]);await u.page.context().close()
  }
  console.log('PASS clavier · '+total+' commandes atteintes et nommées, '+views.length+' écrans et '+states.length+' états, curseur, annonces, états sans couleur')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
