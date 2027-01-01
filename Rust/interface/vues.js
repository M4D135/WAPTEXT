;(()=>{
 'use strict';
 // Raccourcis de Postes sur une ligne : favoris de la session, vues enregistrées, vues fournies, postes à recontacter.
 // Tous écrivent dans la même recherche. Une vue retient une recherche et des colonnes, jamais un poste :
 // son nombre se recompte sur le relevé affiché.
 const screen=window.wxPostes?.screen;if(!screen)return;
 const {champs,filters,grid,starred,identity}=screen,{engine}=champs,{node,box,identified,action,input,compare,num}=window.wxFiltres.ui;
 const format=window.wxFormat,clean=v=>String(v??'').trim();
 const can=key=>window.wxFeatures?.can(key)!==false,hosts=n=>format.plural(n,'poste');
 const LIMIT=20,LONGEST=1000,S=window.wxSeuils;
 const listed=()=>window.wxParc.lists;
 document.head.append(node('style','',[
  '#machineViews{flex-wrap:nowrap;align-items:flex-start;gap:7px}#machineChips{display:flex;flex-wrap:wrap;gap:6px;flex:1;min-width:0}#machineViews>button{flex:none}',
  '#machines .pc-chip{display:inline-flex;align-items:stretch;border:1px solid var(--line);border-radius:8px;background:var(--surface);min-width:0;max-width:100%}#machines .pc-chip[hidden]{display:none}',
  '#machines .pc-chip>button{border:0;background:none;box-shadow:none;color:var(--ink);min-height:27px;padding:2px 9px;font-weight:550;gap:7px;border-radius:7px;min-width:0}#machines .pc-chip>button span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}',
  '#machines .pc-chip strong{color:var(--blue);font-variant-numeric:tabular-nums;font-size:12px}#machines .pc-chip.pc-away strong,#machines .pc-chip.pc-away>button{color:var(--secondary);font-weight:500}',
  '#machines .pc-chip:has([aria-pressed=true]){background:var(--wx-hover,#deedff);border-color:var(--blue)}#machines .pc-chip>button[aria-pressed=true]{color:var(--blue)}',
  '#machines .pc-chip>.pc-drop{padding:0 6px;color:var(--secondary)}#machines .pc-chip>.pc-drop svg{width:12px;height:12px}#machines .pc-chip select{width:auto;border:0;background:none;min-height:27px;padding:2px 2px 2px 0;color:var(--secondary)}',
  '#machines .pc-chip.pc-star button svg{width:14px;height:14px;color:var(--wx-4,#c98a12)}#machineViewNote{align-self:center;color:var(--secondary);font-size:12px;white-space:nowrap;min-width:0;max-width:min(420px,30vw);overflow:hidden;text-overflow:ellipsis}',
  '#machineViewForm{border:1px solid var(--line);border-radius:10px;background:var(--wx-soft,#f1f7ff);padding:10px 12px;gap:8px}#machineViewForm input[type=text]{flex:1 1 200px;min-width:0;max-width:340px;font-size:12px;padding:7px 10px}#machineViewForm small{color:var(--secondary);font-size:12px;line-height:1.5}#machineViewError{color:var(--danger,#b3274e)}#machineViewError:empty{display:none}',
  '#machineLastView{padding:4px 6px 4px 11px;border-radius:8px;background:var(--wx-soft,#eff6ff);border:1px solid var(--line);font-size:12px;gap:8px}#machineLastView span{flex:1;min-width:160px}'
 ].join('\n')));

 // last : repère gardé de la dernière vue employée. current : la vue en place, colonnes comprises.
 let mine=[],taken=[],last='',unreadable=false,current=null,offered=false,days=S.contact,every=false,ticket=0;
 const counts=new Map();
 // Une liste à plusieurs seuils n’occupe qu’une pastille : le seuil choisi, ou celui de la vue en place.
 const picked=new Map(),ready=()=>listed().filter(v=>!v.pick||v.id===(current?.pick===v.pick?current.id:picked.get(v.pick)||listed().find(x=>x.pick===v.pick&&x.first).id));
 function variant(v){
  const choice=identified(node('select'),'','Seuil de « '+v.group+' »');
  for(const x of listed())if(x.pick===v.pick)choice.add(new Option(x.choice,x.id));choice.value=v.id;
  choice.onchange=()=>{const next=listed().find(x=>x.id===choice.value),on=active(v);picked.set(v.pick,next.id);if(on)apply(next);else draw()};
  return choice
 }
 const all=()=>[...mine,...listed()],stored=()=>screen.snapshot()!==null;
 const wide=()=>window.wxEtendu?.at||null;

 // --- Nombres. Un relevé de dix mille postes ne doit pas attendre : ils se comptent dans les temps morts.
 function count(view){
  const {conditions,need,error}=engine.read(view.query);
  return error?{n:null,need,error}:{n:view.query?screen.rows().filter(engine.matcher(conditions)).length:screen.rows().length,extended:conditions.some(c=>champs.fields.find(f=>f.key===c.key)?.extended)}
 }
 function recount(){
  const run=++ticket,left=[...all(),follow()];
  const step=idle=>{
   if(run!==ticket||!stored())return;
   do{const v=left.shift();if(v)counts.set(v.key,count(v))}while(left.length&&idle?.timeRemaining()>4);
   if(left.length)later(step);draw()
  };
  later(step)
 }
 const later=fn=>window.requestIdleCallback?requestIdleCallback(fn,{timeout:400}):setTimeout(fn,0);

 // --- La ligne
 const chips=identified(box(''),'Chips');chips.setAttribute('role','group');chips.setAttribute('aria-label','Raccourcis de Postes');
 const more=action('ViewsMore','','down','link',()=>{every=!every;fit()}),note=identified(node('span'),'ViewNote');
 const save=action('ViewSave','Enregistrer la vue','plus','link',()=>form.hidden?openForm():closeForm());
 save.title='Enregistrer la vue';
 const analyses=identified(action('','Analyses','wave','link',()=>window.wxBilans.open('silencieux')),'Bilans');analyses.title='Agents, fin de support, matériel, redémarrages et silencieux par site';
 const row=identified(box('pc-bar',chips,more,note,analyses,save),'Views');
 function chip(view,{image='',extra=[],run=()=>toggle(view)}={}){
  const known=counts.get(view.key),b=action('',view.group||view.name,image,'',run),n=node('strong','',known?.n===undefined?'':known.n===null?'–':num(known.n));
  b.append(n);b.setAttribute('aria-pressed',String(active(view)));
  const lines=[view.help||(view.query?'Recherche · '+view.query:'Tout le parc')];
  if(view.layout)lines.push('Avec ses colonnes et son tri.');
  if(known?.n===null)lines.push(known.error);
  else if(known?.extended&&wide())lines.push('Relevé étendu du '+format.date(wide(),{relative:false})+'.');
  b.title=lines.join('\n');b.setAttribute('aria-label',view.name+(known?.n===undefined?'':known.n===null?' · nombre inconnu':' · '+hosts(known.n)));
  const c=box('pc-chip'+(known?.n===null?' pc-away':''),b,...extra);c.dataset.view=view.key;return c
 }
 function draw(){
  if(!stored())return;
  const held=chips.contains(document.activeElement)?document.activeElement.closest('[data-view]')?.dataset.view:null,part=held&&document.activeElement.className;
  const list=[];
  if(starred.size&&can('hostFavorites'))list.push(Object.assign(chip({key:'favoris',name:'Favoris',help:'Postes marqués pendant cette session. Ils restent en haut de la liste.'},{image:'star',run:openStarred})));
  if(can('hostViews'))for(const v of mine)list.push(chip(v,{extra:[identified(action('','','close','link pc-drop',()=>drop(v)),'','Supprimer la vue '+v.name)]}));
  if(can('hostViews'))for(const v of ready())list.push(chip(v,{extra:v.pick?[variant(v)]:[]}));
  if(can('hostFollow'))list.push(followChip());
  const star=list[0]?.dataset.view==='favoris'?list[0]:null;
  if(star){star.classList.add('pc-star');star.querySelector('strong').textContent=num(starred.size);star.firstChild.setAttribute('aria-pressed',String(screen.scope()?.label===STARRED))}
  chips.replaceChildren(...list);row.hidden=!list.length&&!window.wxBilans?.list().length;save.hidden=!can('hostViews');
  // Une mesure du relevé étendu ne date pas du relevé affiché.
  const measured=filters.result.conditions.some(c=>champs.fields.find(f=>f.key===c.key)?.extended)&&wide();
  // Un agent en retard l’est sur une version précise : elle se lit à côté du nombre, avec sa source et sa date.
  const ref=filters.result.conditions.some(c=>c.key==='version')&&window.wxParc.reference(),base=ref&&(ref.version?'Référence '+ref.version+' · '+ref.source+(ref.at?' · '+ref.at:''):ref.why);
  note.textContent=[measured&&'Mesures du '+format.date(wide(),{relative:false}),base].filter(Boolean).join(' · ');note.hidden=!note.textContent;note.title=note.textContent;
  fit();
  if(held){const c=chips.querySelector('[data-view="'+CSS.escape(held)+'"]');((part.includes('pc-drop')?c?.querySelector('.pc-drop'):c?.querySelector('button'))||chips.querySelector('button'))?.focus({preventScroll:true})}
 }
 // Ce qui dépasse la première ligne se replie. Une vue en place reste toujours visible.
 function fit(){
  const list=[...chips.children];if(!list.length||!row.offsetParent)return;
  more.hidden=false;for(const c of list)c.hidden=false;
  const top=list[0].offsetTop,over=list.filter(c=>c.offsetTop>top);
  if(!every)for(const c of over)c.hidden=!c.querySelector('[aria-pressed=true]');
  more.hidden=!over.length;more.lastElementChild.textContent=every?'Réduire':'+ '+over.length;
  more.title=every?'Revenir à une seule ligne':'Afficher les '+over.length+' autres raccourcis';more.setAttribute('aria-label',more.title);
  more.setAttribute('aria-expanded',String(every));more.firstElementChild.style.transform=every?'rotate(180deg)':''
 }
 // Seule la largeur décide, et le repli attend l’image suivante : il change la hauteur de la ligne observée.
 let span=0;new ResizeObserver(([e])=>{const w=e.contentRect.width;if(w===span)return;span=w;requestAnimationFrame(fit)}).observe(row);

 // --- Appliquer, quitter
 const active=view=>current?current.key===view.key:!!view.query&&!screen.scope()&&filters.text.trim()===view.query;
 const go=text=>{if(screen.scope())screen.whole(text);else filters.set(text)};
 function toggle(view){
  if(active(view)){current=null;grid.lend(null);go('');draw();return}
  apply(view)
 }
 function apply(view){
  // La vue se pose avant sa recherche : c’est ce changement qui la ferait quitter.
  current=view;offer.hidden=true;offered=true;go(view.query);
  grid.lend(view.layout||null);draw();remember(view.key)
 }
 // Affiner une vue garde ses colonnes. Retirer un de ses critères la quitte, et chacun retrouve les siennes.
 function follows(){if(current&&(screen.scope()||!filters.contains(current.query))){current=null;grid.lend(null)}}

 // --- À recontacter : hors ligne, contact ancien, inventaire absent ou ancien
 const follow=()=>({key:'recontacter',name:'À recontacter',query:window.wxChamps.followQuery(days),help:'Hors ligne, sans contact depuis plus de '+days+' jours, inventaire absent ou aussi ancien.'});
 function followChip(){
  const view=follow(),choice=identified(node('select'),'FollowDays','Seuil des postes à recontacter');
  for(const d of window.wxChamps.followDays)choice.add(new Option(d+' jours',String(d)));choice.value=String(days);
  choice.onchange=()=>{const on=active(view);days=Number(choice.value);counts.set('recontacter',count(follow()));if(on){current=follow();filters.set(current.query)}draw()};
  return chip(view,{extra:[choice]})
 }

 // --- Favoris de la session
 const STARRED='Favoris de la session';
 let kept=new Set();
 const safe=r=>!!identity(r)&&!screen.issue(r);
 function openStarred(){
  if(screen.scope()?.label===STARRED)screen.whole('');else screen.group([...starred],STARRED)
 }
 function star(r,on=!starred.has(r)){
  if(!can('hostFavorites')||on&&!safe(r))return false;
  if(on){starred.add(r);kept.add(identity(r))}else{starred.delete(r);kept.delete(identity(r))}
  // La liste des favoris, ouverte, suit la marque qu’on retire. Vide, elle se referme.
  if(screen.scope()?.label!==STARRED)screen.again();else if(starred.size)screen.regroup([...starred]);else screen.whole(filters.text);
  draw();screen.tell({star:true});return true
 }
 // Après une relecture, seul un UUID présent et unique désigne encore le même poste.
 function restar(){starred.clear();if(kept.size)for(const r of screen.rows())if(kept.has(identity(r))&&safe(r))starred.add(r)}
 const target=host=>screen.rows().find(r=>r.host===host),marked=host=>starred.has(target(host));
 for(const [id,title,on] of [['star','Ajouter aux favoris',true],['unstar','Retirer des favoris',false]])
  window.wxGestes.add('host',id,{title,icon:'star',group:'',effect:'read',feature:'hostFavorites',words:on?['favori']:[],shown:host=>!!target(host)&&marked(host)!==on,
   reason:host=>on&&!safe(target(host))?'UUID à vérifier. Un favori se retrouve par son UUID après une actualisation.':'',run:host=>{const r=target(host);if(r&&star(r,on))notice(r.name+(on?' ajouté aux favoris de la session.':' retiré des favoris.'),'ok')}});

 // --- Enregistrer
 const name=input('ViewName','text','Nom de la vue'),withLayout=input('ViewLayout','checkbox','Garder aussi les colonnes, le tri et le nombre de lignes'),recap=identified(node('small'),'ViewRecap');
 name.maxLength=60;name.placeholder='Nom de la vue';withLayout.checked=true;
 const confirm=action('ViewConfirm','Enregistrer','ok','',submit),error=identified(node('small'),'ViewError');error.setAttribute('role','alert');
 const check=node('label','check');check.append(withLayout,'Avec les colonnes et le tri');
 const form=identified(box('stack',box('pc-bar',name,check,confirm,action('ViewCancel','Annuler','','link',()=>closeForm(true))),recap,error),'ViewForm');form.hidden=true;
 // Mêmes règles que le moteur : la casse ne fait pas deux noms, un accent si.
 const titled=()=>clean(name.value).replace(/\s+/g,' '),twin=()=>mine.find(v=>v.name.toLowerCase()===titled().toLowerCase());
 const asked=()=>filters.text.replace(/[\u0000-\u001f]+/g,' ').trim();
 function draft(){
  const {order,hidden,widths,sort,group,size}=grid.layout,layout={order,hidden,widths,sort:sort.back||sort,group,size};
  return {name:titled(),query:asked(),...(withLayout.checked?{layout}:{})}
 }
 function describe(){
  const {conditions,error:wrong,need}=filters.result,{order,hidden,sort:by,size}=grid.layout,shown=order.length-hidden.length,sort=grid.columns.find(c=>c.key===(by.back||by).key)?.title;
  recap.textContent=[wrong?'':conditions.length?'Recherche : '+conditions.map(filters.label).join(' / ')+'.':'Aucun critère : tout le parc.',
   withLayout.checked?format.plural(shown,'colonne')+(sort?', tri par '+sort:'')+(size?', '+size+' lignes par page.':', défilement continu.'):'',
   screen.scope()?'Le groupe ouvert ne fait pas partie de la vue.':'','Aucun poste n’est retenu.'].filter(Boolean).join(' ');
  confirm.lastElementChild.textContent=twin()?'Remplacer':'Enregistrer';
  const why=wrong?need?wrong:'Corrigez la recherche avant de l’enregistrer.':!clean(name.value)?'Donnez un nom à la vue.':asked().length>LONGEST?'Recherche trop longue pour une vue : mille caractères au plus.':!twin()&&mine.length>=LIMIT?'Vingt vues au plus. Supprimez-en une avant d’en ajouter.':unreadable?'Vos vues enregistrées sont illisibles. Rien n’est écrit par-dessus.':'';
  confirm.disabled=!!why;confirm.title=confirm.dataset.why=why
 }
 function openForm(){
  form.hidden=false;save.setAttribute('aria-expanded','true');name.value=current&&mine.includes(current)?current.name:'';withLayout.checked=true;error.textContent='';describe();name.focus()
 }
 function closeForm(back=false){form.hidden=true;save.setAttribute('aria-expanded','false');name.value=error.textContent='';if(back===true)save.focus()}
 save.setAttribute('aria-expanded','false');save.setAttribute('aria-controls',form.id);
 name.oninput=withLayout.onchange=()=>{error.textContent='';describe()};
 form.onkeydown=e=>{if(e.key==='Escape'){e.preventDefault();closeForm(true)}else if(e.key==='Enter'&&e.target===name&&!confirm.disabled){e.preventDefault();confirm.click()}};
 function submit(){
  const view=draft(),old=twin(),store=()=>send('SaveViews',{postes:{put:[view],over:!!old}},{direct:true,reply(r){
   if(!r.ok){error.textContent=r.error||'Vue non enregistrée.';notice(error.textContent,'error');return}
   take(r.data);closeForm();notice(r.data.message,'ok');
   const kept=mine.find(v=>v.name===view.name);if(kept){current=kept;draw();remember(kept.key)}
  }});
  if(old)confirmBox('Remplacer la vue « '+old.name+' » ?','Sa recherche et ses colonnes prennent celles qui sont affichées. Aucun poste n’est modifié.','Remplacer',store,false);else store()
 }
 function drop(view){
  confirmBox('Supprimer la vue « '+view.name+' » ?','Sa recherche et ses colonnes sont oubliées. Aucun poste n’est modifié.','Supprimer',()=>
   send('SaveViews',{postes:{remove:view.name}},{direct:true,reply(r){
    if(!r.ok){notice(r.error||'Vue non supprimée.','error');return}
    if(current?.key===view.key){current=null;grid.lend(null)}
    take(r.data);notice(r.data.message,'ok')
   }}),false)
 }
 // Rust rend toujours la liste entière : une seconde fenêtre a pu y ajouter les siennes.
 function take(data){
  const kept=data?.hostViews||{};
  unreadable=kept.unreadable===true;last=clean(kept.last);taken=Array.isArray(kept.taken)?kept.taken:[];
  mine=(Array.isArray(kept.list)?kept.list:[]).map(v=>({...v,key:'perso:'+v.name})).sort((a,b)=>compare(a.name,b.name));
  if(current)current=all().find(v=>v.key===current.key)||null;
  if(stored()){recount();draw()}
 }
 // Retenir la dernière vue est un confort : un refus se tait, il ne change rien à l’écran.
 let timer=0;
 function remember(key){
  if(key===last||!can('hostViews')||!/^(livree|perso):/.test(key))return;
  clearTimeout(timer);
  // Si une commande occupe la page, la vue se retient après elle.
  timer=setTimeout(()=>{if(locked())remember(key);else send('SaveViews',{postes:{last:key}},{direct:true,quiet:true,reply(r){if(r.ok)last=key}})},900)
 }

 // --- Au lancement, la dernière vue se propose sans s’appliquer
 const offerText=node('span'),offer=identified(box('pc-bar',window.icon('history'),offerText,
  action('LastOpen','Reprendre cette vue','','outline',()=>{const v=all().find(x=>x.key===last);if(v)apply(v)}),
  identified(action('LastIgnore','','close','link',()=>{offer.hidden=true;filters.query.focus()}),'LastIgnore','Ignorer')),'LastView');
 offer.hidden=true;offer.setAttribute('role','status');
 function propose(){
  // La carte du lancement propose déjà l’écran entier, cette vue comprise.
  if(offered||!can('hostViews')||can('resume'))return;
  offered=true;
  const view=all().find(v=>v.key===last);
  if(!view||filters.text.trim()||screen.scope())return;
  const {n,need}=count(view);
  offerText.textContent='Dernière vue utilisée : '+view.name+' · '+(n!==null?hosts(n)+' dans ce relevé':need==='extended'?'relevé étendu à lire':'nombre inconnu')+'.';offer.hidden=false
 }

 filters.root.after(offer,row,form);
 for(const n of [offer,row,form])screen.above(n);
 screen.watch(what=>{
  if(what.clear){ticket++;counts.clear();current=null;grid.lend(null);starred.clear();kept.clear();offer.hidden=row.hidden=true;closeForm();return}
  if(what.load){restar();if(starred.size)screen.again();recount();propose()}
  if(what.filter){
   follows();
   if(!offer.hidden&&filters.text.trim())offer.hidden=true;
   if(!form.hidden)describe()
  }
  if(what.load||what.filter)draw()
 });
 row.hidden=true;
 // Une vue ouverte garde sa recherche écrite. Les raccourcis, eux, prennent le nouveau seuil.
 window.addEventListener('wxThresholds',({detail})=>{if(days===detail.contact)days=S.contact;recount();draw()});
 window.addEventListener('wxFeaturesChanged',()=>{
  if(!can('hostViews')){closeForm();offer.hidden=true;if(current){current=null;grid.lend(null)}}
  if(!can('hostFavorites')&&starred.size){starred.clear();kept.clear();screen.again()}
  draw()
 });

 window.wxVues={
  init:data=>{if(data)take({hostViews:data})},
  // Vues que Ctrl + K et les autres écrans peuvent ouvrir. Le nombre est vide tant qu’il n’a pas été compté.
  list:()=>can('hostViews')?all().map(v=>({key:v.key,name:v.name,query:v.query,count:counts.get(v.key)?.n??null})):[],
  open(key){
   const view=all().find(v=>v.key===key);
   if(!view||!stored()||locked())return false;
   if(!can('hostViews'))return window.wxFeatures.deny();
   window.show('Postes');apply(view);return true
  },
  // Des filtres d’un autre écran deviennent des vues. Même nom, autre recherche : refus, avec sa raison.
  // Rien n’est repris à moitié. `once` : une reprise au lancement, que supprimer la vue n’annule pas.
  // Rend le nombre de vues ajoutées, ou false si rien n’a pu être demandé.
  importer(list,once=false){
   if(!can('hostViews')||locked()||!Array.isArray(list)||!list.length)return false;
   const put=list.map(v=>({name:clean(v?.nom),query:clean(v?.recherche)})).filter(v=>![...mine,...once?taken:[]].some(m=>m.name===v.name&&m.query===v.query));
   if(!put.length)return 0;
   return new Promise((done,fail)=>{
    const sent=send('SaveViews',{postes:{[once?'adopt':'put']:put}},{direct:true,quiet:true,reply(r){if(r.ok){take(r.data);done(put.length)}else fail(new Error(r.error||'Vue non enregistrée.'))},drop:()=>done(false)});
    if(!sent)done(false)
   })
  },
  star:(host,on)=>{const r=target(host);return !!r&&star(r,on)},starred:host=>marked(host)
 }
})();
