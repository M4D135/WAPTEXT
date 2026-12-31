;(()=>{
 'use strict';
 const box=(c,...nodes)=>{const n=el('div',c);n.append(...nodes);return n};
 const btn=(label,symbol,cls,fn)=>button(label,symbol,cls,()=>{if(!locked())fn()});
 const format=n=>Number(n).toLocaleString('fr-FR');
 const css=el('style','',[
 '#pinGrid{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(445px,100%),1fr));gap:13px}',
 '#pinGrid h3,.dp-list strong{overflow-wrap:anywhere}',
 '#pinGrid .card{padding:14px;gap:12px}',
 '#pinGrid .actions button,.dp-list button{font-size:12px;padding:5px 8px;min-height:31px}',
 '#pinGrid .wx-graph{padding:10px}',
 '#pins{gap:10px}',
 '#pins h2{font-size:16px}',
 '#pins .card:only-child .wx-graph{max-width:825px;margin-inline:auto;width:100%}',
 '#pins .card:only-child .wc-wheel{grid-template-columns:minmax(0,1.1fr) minmax(0,2fr)}',
 '#repSelect{max-width:100%;font-size:13px}',
 '#repLookup{gap:5px;flex:1;min-width:190px}',
 '#repLookup span{display:block;color:var(--secondary);font-size:10px;font-weight:650;letter-spacing:.55px;text-transform:uppercase;margin-bottom:5px}',
 '.dp-list{gap:0;max-height:53vh;overflow:auto;scrollbar-width:thin}',
 '.dp-list>div{border-bottom:1px solid #e1e9f4;padding:9px 3px;gap:8px;font-size:13px}',
 '.dp-list .tag{font-variant-numeric:tabular-nums}',
 '.dp-list strong{min-width:min(200px,100%);flex:1}',
 '.dp-head{gap:11px}',
 '#dpSearch{max-width:400px}',
 '#delta{padding:9px 13px;border-radius:10px;background:#e9f3ff;color:#335989;line-height:1.55;border:1px solid #d5e4ff}',
 '@media(max-width:670px){#repLookup{min-width:100%}#pins .card:only-child .wc-wheel{grid-template-columns:1fr}}'
 ].join('\n'));
 document.head.append(css);
 // Numéros génériques pour la démonstration. Aucune exécution à l'ouverture.
 const shortcuts=Array.from({length:50},(_,i)=>[String(i+1),'Rapport '+(i+1)]),reports=new Map(shortcuts);
 const lookup=el('label');lookup.id='repLookup';
 const select=el('select');select.id='repSelect';
 select.add(new Option('Choisir un rapport ou saisir son ID…',''));
 for(const [k,v] of reports)select.add(new Option(k+' · '+v,k));
 lookup.append(el('span','','Raccourcis locaux · à vérifier sur ce serveur'),select);
 const param=$('q-argument'),report=$('queries').querySelector('[data-query-op="report"]');
 param.closest('label').before(lookup);
 const syncReport=()=>{
  lookup.hidden=report.getAttribute('aria-pressed')!=='true';
  select.value=reports.has(param.value)?param.value:''
 };
 new MutationObserver(syncReport).observe(report,{attributes:true,attributeFilter:['aria-pressed']});
 param.addEventListener('input',syncReport);syncReport();
 select.onchange=()=>{param.value=select.value;param.dispatchEvent(new Event('input'))};
 {
 const load=btn('Rapports du serveur','rotate','outline',loadReports);load.id='repLoad';
 const find=el('input');find.type='search';find.id='repSearch';find.placeholder='Filtrer par ID ou titre…';find.setAttribute('aria-label',find.placeholder);
 const info=el('small');info.id='repInfo';info.setAttribute('role','status');
 const bar=box('q-actions',load,find,info);bar.hidden=true;lookup.parentNode.after(bar);
 new MutationObserver(()=>{bar.hidden=lookup.hidden}).observe(lookup,{attributes:true,attributeFilter:['hidden']});
 let directory=null,message='',reading=false;
 const norm=s=>s.normalize('NFD').replace(/\p{M}/gu,'').toLowerCase();
 function render(){
  const q=norm(find.value.trim());select.replaceChildren(new Option('Choisir un rapport ou saisir son ID…',''));
  for(const {id,name:title,titleStatus} of directory??shortcuts.map(([id,name])=>({id,name}))){
   if(!reports.has(id))continue;
   if(q&&!norm(id+' '+title).includes(q))continue;
   const label=titleStatus==='missing'?'Titre absent':titleStatus==='masked'?'Titre masqué':title;
   const o=new Option(id+' · '+label,id);o.disabled=!/^[1-9]\d{0,8}$/.test(id);select.add(o)
  }
  info.textContent=[reports.size?(select.options.length-1)+' / '+reports.size:'',message].filter(Boolean).join(' · ');
  lookup.firstElementChild.textContent=directory||!reports.size?'Rapports du serveur':'Raccourcis locaux · à vérifier sur ce serveur';syncReport()
 }
 function publish(text){
  message=text;render();window.dispatchEvent(new Event('wxReportsChanged'))
 }
 function reset(local){
  directory=null;reading=false;find.value='';reports.clear();
  if(local)for(const [id,title] of shortcuts)reports.set(id,title);
  publish(local?'Raccourcis non vérifiés.':'Lecture du répertoire autorisé…')
 }
 function loadReports(automatic=false){
  // Demandée à la main, la lecture discrète déjà partie s’annonce.
  if(reading&&automatic||locked())return false;
  return wxSource.reports(data=>{
   reading=false;
   if(!Array.isArray(data.reports)){publish('Réponse incomplète. Actualisez le répertoire.');return}
   reports.clear();
   directory=data.reports.map(({id,name,titleStatus})=>({id:String(id),name,titleStatus}));
   for(const r of directory)reports.set(r.id,r.name);
   publish(data.warning||(directory.length?'':'Aucun rapport visible pour ce compte.'))
  },automatic)
 }
 find.oninput=render;
 window.addEventListener('wxLogout',()=>reset(true));
 window.addEventListener('wxReportsPending',()=>reset(false));
 window.addEventListener('wxQuery',({detail:q})=>{
  if(q.op!=='reports')return;
  if(q.status==='running'){reading=true;publish('Lecture du répertoire autorisé…')}
  else if(q.status==='error'||q.status==='cancel'){
   reading=false;
   const refused=/\b403\b/.test(q.error);
   if(refused){directory=null;reports.clear()}
   publish(refused?'Accès aux rapports refusé par WAPT (403).':q.status==='cancel'?'Lecture annulée.':'Liste non actualisée. Vérifiez le module Reporting et vos droits.')
  }
 });
 window.wxReports={load:loadReports,list:()=>directory,status:()=>message};
 }
 function launch(kind,value,execute=false){
  if(window.wxFeatures&&(!wxFeatures.can('Requetes')||kind==='report'&&!wxFeatures.can('reports')))return wxFeatures.deny();
  show('Requetes');document.querySelector('[data-query-op="'+kind+'"]').click();param.value=value;
  param.dispatchEvent(new Event('input'));syncReport();if(execute)$('q-run').click()
 }
 const dashboard=$('dashboard'),grid=box('');grid.id='pinGrid';
 document.head.append(el('style','',`
 #pins{container-type:inline-size;min-width:0;gap:11px;scroll-margin-top:12px}
 #pins #pinGrid{display:flex;flex-direction:column;gap:14px}
 .pw-section{display:grid;grid-template-columns:repeat(12,minmax(0,1fr));gap:12px;min-width:0}
 .pw-section>.card{grid-column:span 6;container-type:inline-size;min-width:0;transition:border-color .15s,box-shadow .15s}
 .pw-section>.card[data-size=wide]{grid-column:span 12}
 .pw-section>.card[data-size=compact]{grid-column:span 4}
 #pins .pw-section>.card:only-child .wx-graph{max-width:none}
 #pinGrid .pw-section .pw-body{flex:1;min-width:0;display:grid;align-content:center}
 #pinGrid .pw-section .wx-graph{width:100%;margin:auto}
 #pinGrid .pw-section .card[data-on=true]{border-color:var(--wx-1);box-shadow:0 0 0 1px var(--wx-1),var(--shadow)}
 #pinGrid .pw-section .card.pw-over{border-style:dashed;outline:2px solid var(--wx-accent)}
 #pins button{font-size:12px;padding:6px 9px;min-height:31px}
 #pins .pw-check{display:inline-flex;align-items:center;gap:8px;font-size:12px;font-weight:650;cursor:pointer;color:var(--wx-accent)}
 #pins .pw-check input{width:16px;height:16px;accent-color:var(--wx-1);margin:0;flex-shrink:0}
 #pins .pw-check:has(input:disabled){color:var(--secondary);cursor:default}
 #pins .pw-match{display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:8px;border-block-start:1px solid var(--wx-grid);padding-top:10px}
 #pins .pw-match small{font-size:12px;line-height:1.55;overflow-wrap:anywhere}
 #pins .pw-strip{display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:8px}
 #pinCategories button{max-width:100%;overflow-wrap:anywhere;white-space:normal;text-align:left}
 #pins .pw-tools{display:flex;align-items:center;gap:6px;flex-wrap:wrap}
 #pins .pw-mode{display:flex;gap:3px;padding:3px;background:var(--wx-soft);border-radius:10px;border:1px solid var(--wx-grid)}
 #pins .pw-mode button{border:0;background:transparent;color:var(--secondary);box-shadow:none;padding-block:4px;min-height:26px}
 #pins .pw-mode button[aria-pressed=true]{color:white;background:linear-gradient(112deg,#0964df,#6154ea)}
 #pins .pw-total{font-weight:650;font-size:12px;color:var(--wx-accent)}
 #pins .pw-num{display:flex;gap:14px;align-items:center;border-radius:12px;padding:14px 18px;background:var(--wx-soft);overflow-wrap:anywhere}
 #pins .pw-num strong{font-size:30px;color:var(--wx-accent);font-variant-numeric:tabular-nums}
 #pins .pw-head{font-size:13px;font-weight:700;color:var(--ink);overflow-wrap:anywhere}
 #pins .pw-section-label{grid-column:1/-1;display:flex;align-items:center;gap:8px}
 #pins .pw-section-label:after{content:'';flex:1;height:1px;background:var(--wx-grid)}
 #pins .pw-handle{cursor:grab;color:var(--wx-accent);padding:4px;font-size:12px}
 #pins .pw-arrange{padding:9px 10px;background:var(--wx-soft);border-radius:10px}
 #pins .pw-arrange select{font-size:12px;max-width:100%;width:auto;min-height:30px;padding:4px 8px}
 #pins .pw-actions{margin-top:-4px;gap:5px}
 #pins .pw-actions .red{margin-left:auto}
 #pins .pw-headrow{align-items:flex-start}
 #pins .pw-headrow h3{line-height:1.35;font-size:15px;flex:1 1 175px}
 #pins .pw-headrow small{font-size:11.5px}
 #pins .pw-table summary{cursor:pointer;color:var(--wx-accent);font-size:12px;font-weight:650}
 #pins .pw-table .ws-scroll{max-height:300px;overflow:auto;max-width:100%;margin-block:8px}
 #pins .pw-table :is(td,th){max-width:280px;overflow-wrap:anywhere;white-space:normal;padding:6px 8px}
 #pins .pw-trouble:empty{display:none}#pins .pw-trouble{color:var(--wx-warn);background:var(--wx-soft);border-radius:10px;padding:10px 13px}
 #pins .pw-empty{min-height:68px;padding:12px 15px;border-radius:10px;background:var(--wx-soft);line-height:1.5;color:var(--secondary);font-size:13px}
 #pins .pw-tools button[aria-pressed=true].outline{background:var(--wx-hover);color:var(--wx-accent)}
 @container(max-width:1210px){.pw-section>.card[data-size=compact]{grid-column:span 6}}
 @container(max-width:820px){#pinGrid .pw-section>.card{grid-column:span 12}}
 @container(max-width:420px){#pins .pw-section .card .wx-graph .wc-wheel{grid-template-columns:minmax(0,1fr)}}
 `));
 let allPins=[],portablePins=[],active=null,nextData=null,hostIndex=null,editing=false,dragId='',mode='union';
 // Plusieurs widgets peuvent lire leurs données en même temps. Chaque rapport garde la
 // session de sa demande, et waiting ceux qui filtreront les postes à leur arrivée.
 const waiting=new Set(),reportReads=new Map();
 const outdated=title=>queueMicrotask(()=>notice(title+' · Le relevé a changé pendant la lecture. Actualisez ce widget.','warn'));
 const cache=new Map(),matches=new Map(),checked=new Set(),categories=new Map();
 const organize=btn('Organiser','menu','outline',()=>{editing=!editing;draw()});organize.id='pinArrange';
 const add=btn('Ajouter un widget','plus','outline',()=>window.wxCatalogue.open({
  reports,items:current(),sources:{hosts:'Inventaire',catalog:'Catalogue',package:'Déploiement',host:'Par poste'},
  launch:(id,kind='report')=>launch(kind,id,!['package','host'].includes(kind)),
  add:(id,title)=>{
   if(current().some(p=>p.id===id))return;
   store([...current(),{id,title,summary:true,size:'compact',config:{type:'bar',group:'Lignes',period:'value',metric:'count',value:'',limit:10}}])
  }
 }));add.id='pinAdd';
 const badge=el('span','tag blue');
 const pins=box('stack');pins.id='pins';pins.hidden=true;
 const modeNav=box('pw-mode');modeNav.setAttribute('role','group');modeNav.setAttribute('aria-label','Combiner les widgets cochés');
 for(const [id,label,help] of [['union','Au moins un','Tous les postes des widgets cochés, sans doublons'],['intersection','Tous','Uniquement les postes communs aux widgets cochés']]){
  const b=btn(label,'','',()=>{mode=id;update()});b.dataset.combine=id;b.title=help;modeNav.append(b)
 }
 const total=el('span','pw-total');total.setAttribute('aria-live','polite');
 const remove=btn('Décocher','close','link',()=>{checked.clear();categories.clear();update()});remove.id='pinClear';
 const open=btn('Afficher dans Postes','monitor','gradient',()=>$('dash-postes').click());open.id='pinPostes';
 const options=box('pw-strip',box('pw-tools',modeNav,total),box('pw-tools',remove,open));
 const undo=[],redo=[];
 let pendingLayout=null;
 const back=btn('Annuler','','outline',()=>store(undo.at(-1),null,'back'));back.id='pinUndo';
 const forward=btn('Rétablir','','outline',()=>store(redo.at(-1),null,'forward'));forward.id='pinRedo';
 back.title='Annuler le dernier changement de disposition';
 forward.title='Rétablir le changement de disposition';
 const controls=box('pw-tools',back,forward,organize,add);
 const heading=box('pw-strip',box('pw-tools',el('h2','','Mes widgets'),badge),controls);
 const instructions=el('small');
 const categoriesBar=box('pw-tools');categoriesBar.id='pinCategories';
 pins.append(heading,instructions,options,categoriesBar,grid);
 const delta=el('small');delta.id='delta';delta.hidden=true;
 const tools=dashboard.querySelector('.db-tools');
 dashboard.querySelector('.db-explorer').after(delta,pins);
 function setPins(list,portable){
  // En mode portable, la disposition validée reste commune aux reconnexions.
  // Les résultats et l’historique restent propres à la session.
  portablePins=Array.isArray(portable)?portable:[];
  allPins=Array.isArray(list)&&!(window.wxPortableSave&&Array.isArray(portable))?list:[]
 }
 function current(){
  if(!active)return [];
  const owned=allPins.filter(p=>p.server===active.server&&p.user===active.user);
  return owned.length?owned:portablePins.slice()
 }
 // Une épingle portable ne garde que le numéro et le groupement. Le titre
 // du serveur suit la session, sans modifier la disposition ni un titre choisi.
 function pinHeading(p){
  const base='Rapport '+p.id,title=reports.get(p.id);
  if(!title||title===base)return p.title;
  if(p.title===base)return title;
  return p.title===base+' · '+p.config.group?title+' · '+p.config.group:p.title
 }
 window.addEventListener('wxReportsChanged',()=>{
  const titles=new Map(current().map(p=>[p.id,pinHeading(p)]));
  for(const card of grid.querySelectorAll('[data-pin-id]')){
   const title=titles.get(card.dataset.pinId);
   if(title)card.querySelector('h3').textContent=title
  }
 });
 // Historique de la seule disposition du compte en cours. Les tableaux de
 // résultats et les groupes de postes ne sont jamais réinjectés par Annuler.
 const layout=items=>items.map(({id,title,config,section,size,summary,param})=>({id,title,config,...(param?{param}:{}),...(section?{section}:{}),...(size?{size}:{}),...(summary?{summary:true}:{})}));
 function store(items,pending=null,direction=''){
  if(!active||!items||pendingLayout)return;
  if(items.length>40){notice('40 widgets déjà présents. Retirez un widget pour en ajouter un autre.','warn');return}
  pendingLayout={before:layout(current()),owner:active,direction};
  nextData=pending;
  if(!send('SavePins',{pins:layout(items)})){nextData=null;pendingLayout=null}
 }
 function clearHistory(){
  undo.length=redo.length=0;pendingLayout=nextData=null;reportReads.clear()
 }
 function tableFor(data,title){
  const details=el('details','pw-table'),caption=el('summary','','Voir les données · '+format(data.values.length)+' ligne(s)');
  const table=el('table'),head=el('tr'),body=el('tbody'),scroll=box('ws-scroll',table),counter=el('small');
  table.setAttribute('aria-label',title);scroll.tabIndex=0;
  let page=0;
  const previous=btn('Précédente','','link',()=>{page--;drawPage()});
  const next=btn('Suivante','','link',()=>{page++;drawPage()});
  const size=20,pages=Math.max(1,Math.ceil(data.values.length/size));
  function drawPage(){
   if(!head.childElementCount){
    for(const name of data.columns){const th=el('th','',String(name));th.scope='col';head.append(th)}
   }
   body.replaceChildren(...data.values.slice(page*size,(page+1)*size).map(row=>{
    const tr=el('tr');
    for(const value of row)tr.append(el('td','',String(value??'—')));
    return tr
   }));
   previous.disabled=!page;next.disabled=page+1>=pages;
   counter.textContent='Page '+(page+1)+' sur '+format(pages);scroll.scrollTop=0
  }
  const headers=el('thead');headers.append(head);table.append(headers,body);
  details.append(caption,scroll,box('pw-tools',previous,counter,next));
  details.ontoggle=()=>{if(details.open)drawPage();else body.replaceChildren()};
  return details
 }
 function update(sync=true){
  const groups=[...categories.values()];
  options.hidden=!current().length&&!categories.size;
  pins.hidden=!active||options.hidden;
  if(sync){
   categoriesBar.hidden=!categories.size;
   categoriesBar.replaceChildren(...groups.map(g=>{
    const b=btn(g.title+' · '+format(g.hosts.length),'close','soft',()=>{categories.delete(g.id);update()});
    b.title='Retirer la catégorie · '+g.title;return b
   }))
  }
  for(const p of current()){
   const m=matches.get(p.id);
   if(!m?.supported)checked.delete(p.id);
   if(checked.has(p.id))groups.push({id:p.id,title:p.title,hosts:m.hosts})
  }
  for(const item of grid.querySelectorAll('[data-pin-id]')){
   const on=checked.has(item.dataset.pinId);
   item.dataset.on=String(on);item.querySelector('.pw-check input').checked=on
  }
  for(const b of modeNav.children)b.setAttribute('aria-pressed',String(mode===b.dataset.combine));
  if(sync)window.wxDashboard.setGroups(groups,mode);
  const n=groups.length,found=Number(dashboard.querySelector('.db-count')?.dataset.count)||0;
  total.textContent=n?n+' filtre'+(n>1?'s':'')+' · '+format(found)+' poste'+(found>1?'s':'')+' retenu'+(found>1?'s':''):'Cochez des widgets pour filtrer les postes.';
  open.hidden=remove.hidden=!n;open.disabled=!found
 }
 // Les critères de site, d’état ou de recherche peuvent ensuite réduire la combinaison.
 new MutationObserver(()=>{if(checked.size||categories.size)update(false)}).observe(dashboard.querySelector('.db-count'),{attributes:true,attributeFilter:['data-count']});
 window.addEventListener('wxGroupsReset',()=>{checked.clear();categories.clear();categoriesBar.replaceChildren();categoriesBar.hidden=true;waiting.clear();update(false)});
 // Chaque catégorie cochée garde les références exactes du relevé affiché.
 window.wxCategories={
  count:id=>categories.get(id)?.hosts.length,
  set(id,title,hosts,on){
   if(on)categories.set(id,{id,title,hosts});else categories.delete(id);
   update()
  }
 };
 const titleEdit=el('input'),sectionEdit=el('input'),sections=el('datalist'),editDlg=el('dialog');
 sections.id='pinSections';sectionEdit.setAttribute('list',sections.id);sectionEdit.maxLength=40;
 titleEdit.id='pinEditTitle';sectionEdit.id='pinEditSection';titleEdit.maxLength=110;
 const field=(s,input)=>{const label=el('label','field');label.append(el('span','',s),input);return label};
 let editId='';
 function applyEdits(){
  if(locked()||!editId)return;
  if(!titleEdit.value.trim()){titleEdit.focus();return}
  const items=current().map(p=>p.id!==editId?p:{...p,title:titleEdit.value.trim(),section:sectionEdit.value.trim()||undefined});
  editDlg.close();store(ordered(items))
 }
 const portableNote=el('small','','Dans le fichier portable, les titres sont automatiques et les sections sont numérotées.');
 editDlg.append(box('dialog-content stack',el('h2','','Modifier le widget'),field('Titre',titleEdit),field('Section existante ou nouvelle',sectionEdit),sections,portableNote,
  box('actions',btn('Enregistrer','ok','gradient',applyEdits),btn('Annuler','','link',()=>editDlg.close()))));
 document.body.append(editDlg);
 editDlg.onkeydown=e=>{if(e.key==='Enter'){e.preventDefault();applyEdits()}};
 editDlg.onclose=()=>{editId='';titleEdit.value=sectionEdit.value='';sections.replaceChildren()};
 function edit(p){
  editId=p.id;titleEdit.value=p.title;sectionEdit.value=p.section||'';
  titleEdit.readOnly=!!window.wxPortableSave;portableNote.hidden=!titleEdit.readOnly;
  sections.replaceChildren(...Array.from(new Set(current().map(i=>i.section).filter(Boolean)),s=>new Option(s,s)));
  editDlg.showModal();(titleEdit.readOnly?sectionEdit:titleEdit).select()
 }
 function bySection(items){
  const groups=new Map();
  for(const item of items){const name=item.section||'';if(!groups.has(name))groups.set(name,[]);groups.get(name).push(item)}
  return groups
 }
 function ordered(items){return [...bySection(items).values()].flat()}
 function change(p,props){store(current().map(x=>x===p?{...p,...props}:x))}
 function choice(name,opts,value,fn){
  const sel=el('select');sel.setAttribute('aria-label',name);
  for(const [k,v] of opts)sel.add(new Option(v,k));
  sel.value=value;
  // La valeur affichée reste celle validée par Rust jusqu’au prochain rendu.
  sel.onchange=()=>{const proposed=sel.value;sel.value=value;fn(proposed)};
  return sel
 }
 function arrange(card,p,items){
  const i=items.indexOf(p);
  const move=(from,to)=>{
   if(from===to||from<0||to<0||to>=items.length||from>=items.length)return;
   const next=items.slice(),[item]=next.splice(from,1);
   next.splice(to,0,{...item,section:items[to].section});store(next)
  };
  const handle=el('strong','pw-handle','⠿ Déplacer');handle.draggable=true;
  handle.ondragstart=e=>{dragId=p.id;e.dataTransfer.setData('text/plain',p.id);e.dataTransfer.effectAllowed='move'};
  handle.ondragend=()=>{dragId='';grid.querySelectorAll('.pw-over').forEach(n=>n.classList.remove('pw-over'))};
  card.ondragover=e=>{if(dragId&&dragId!==p.id){e.preventDefault();card.classList.add('pw-over')}};
  card.ondragleave=e=>{if(!card.contains(e.relatedTarget))card.classList.remove('pw-over')};
  card.ondrop=e=>{if(!dragId)return;e.preventDefault();card.classList.remove('pw-over');move(items.findIndex(x=>x.id===dragId),i);dragId=''};
  const prev=btn('←','','outline',()=>move(i,i-1)),next=btn('→','','outline',()=>move(i,i+1));
  prev.title='Widget précédent';next.title='Widget suivant';prev.disabled=i===0;next.disabled=i===items.length-1;
  const size=choice('Largeur du widget',[['compact','Compact'],['normal','Demi-largeur'],['wide','Pleine largeur']],p.size||'normal',size=>change(p,{size}));
  const display=choice('Présentation',[['count','Chiffre clé'],['pie','Camembert'],['bar','Histogramme'],['line','Courbe']],p.summary?'count':p.config.type,type=>{
   if(type==='count'){change(p,{summary:true});return}
   if(p.config.group==='Lignes'&&!cache.get(p.id)?.columns?.includes('Lignes')){
    const cols=cache.get(p.id)?.columns||[];
    const group=cols.find(k=>/^(last_seen_on|dernier contact|[ée]tat|statut|site|status)$/i.test(k))||cols[0];
    if(!group){display.value='count';notice('Actualisez le widget avant de choisir un graphique.','warn');return}
    const period=/^(last_seen_on|dernier contact)$/i.test(group)?'day':'value';
    change(p,{summary:false,config:{...p.config,type,group,period}});return
   }
   change(p,{summary:false,config:{...p.config,type}})
  });
  return box('pw-tools pw-arrange',handle,prev,next,size,display,btn('Modifier','','outline',()=>edit(p)))
 }
 const sourceOf=id=>id.includes('-')?id.split('-')[0]:'report';
 function loadWidget(p,apply){
  const api=window.wxSource,kind=sourceOf(p.id);
  if(kind==='report'){
   if(apply)waiting.add(p.id);
   if(!api.report(p.id,()=>{}))waiting.delete(p.id);
   return
  }
  if(kind==='hosts'){api.hosts(()=>{},true);return}
  const owner=active;
  const done=data=>{
   if(active!==owner){if(active)outdated('« '+p.title+' »');return}
   if(!current().some(x=>x.id===p.id))return;
   cache.set(p.id,window.wxProjection.dataset(kind,data));matches.delete(p.id);
   if(apply)checked.add(p.id);
   draw()
  };
  if(kind==='catalog')api.catalog(done);
  if(kind==='package')api.package(p.param,done);
  if(kind==='host')api.host(p.param,done)
 }
 // Une ligne d’inventaire et sa fiche partagent la même position.
 // Les autres sources passent par les identifiants reconnus du rapport.
 function categoryResolver(kind,data,snapshot){
  if(kind!=='hosts')return rows=>window.wxMatch.report(hostIndex,data.columns,rows).hosts;
  const byRow=new Map(data.values.map((row,i)=>[row,snapshot.hosts[i]]));
  return rows=>rows.map(row=>byRow.get(row)).filter(Boolean)
 }
 function draw(keepGroups=false){
  if(!keepGroups)for(const [k,g] of categories)if(g.widget)categories.delete(k);
  let inventoryData;
  grid.replaceChildren();
  const views=ordered(current()),grouped=bySection(views);
  back.hidden=!undo.length;forward.hidden=!redo.length;
  const place=views.length?heading:tools;
  if(controls.parentNode!==place)place.append(controls);
  heading.hidden=grid.hidden=organize.hidden=!views.length;instructions.hidden=!editing||!views.length;
  instructions.textContent='Déplacez les widgets avec la poignée ou les flèches. '+(window.wxPortableSave?'« Modifier » permet de les regrouper par section. Les titres sont automatiques.':'« Modifier » permet de les renommer et de les ranger par section.');
  organize.setAttribute('aria-pressed',String(editing));organize.lastElementChild.textContent=editing?'Terminer':'Organiser';
  badge.textContent=format(views.length);
  for(const id of checked)if(!views.some(p=>p.id===id))checked.delete(id);
  for(const id of matches.keys())if(!views.some(p=>p.id===id))matches.delete(id);
  for(const [name,items] of grouped){
   const section=box('pw-section');grid.append(section);
   if(name||grouped.size>1){
    const labels=box('pw-section-label',el('span','pw-head',name||'Sans section'),el('small','',format(items.length)));
    if(editing&&grouped.size>1){
     const groups=[...grouped.values()],pos=groups.indexOf(items);
     for(const [step,label] of [[-1,'Monter'],[1,'Descendre']]){
      const b=btn(label,'','link',()=>{const copy=groups.slice();copy.splice(pos,1);copy.splice(pos+step,0,items);store(copy.flat())});
      b.disabled=!groups[pos+step];labels.append(b)
     }
    }
    section.append(labels)
   }
   for(const p of items){
    const kind=sourceOf(p.id),snapshot=window.wxSource.current();
    const isInventory=kind==='hosts';
    if(isInventory&&snapshot){
     inventoryData??=window.wxProjection.dataset(kind,snapshot);
     cache.set(p.id,inventoryData);
     matches.set(p.id,{supported:true,hosts:snapshot.hosts,column:'position dans le relevé WAPT'})
    }
    const data=cache.get(p.id);
    if(data&&!matches.has(p.id)){
     if(kind==='host'){
      const hosts=(snapshot?.hosts||[]).filter(h=>h.uuid===p.param);
      matches.set(p.id,{supported:hosts.length===1,hosts,column:'UUID du poste'})
     }else matches.set(p.id,window.wxMatch.report(hostIndex,data.columns,data.values))
    }
    const m=matches.get(p.id);
    const area=box('pw-body'),source=kind==='report'?'Rapport '+p.id:window.wxProjection.label(kind),meta=el('small','',source+(data?'':' · À charger'));
    const card=box('card',box('between pw-headrow',el('h3','',pinHeading(p)),meta));
    card.dataset.pinId=p.id;card.dataset.size=p.size||'normal';
    if(editing)card.append(arrange(card,p,views));
    card.append(area);
    if(data){
     if(p.summary)area.append(box('pw-num',el('strong','',format(m.supported?m.hosts.length:data.values.length)),el('span','',m.supported?'postes distincts':'lignes du rapport')));
     else{
      let resolve;
      const select=m.supported&&kind!=='host'?b=>{
       if(locked())return;
       const id='widget/'+p.id+'/'+JSON.stringify([b.key??null,b.label]);
       if(categories.has(id)){categories.delete(id);update();return}
       resolve??=categoryResolver(kind,data,snapshot);
       const hosts=resolve(b.rows);
       if(!hosts?.length){notice('Aucun poste identifié pour cette catégorie.','warn');return}
       checked.delete(p.id);
       categories.set(id,{widget:true,id,title:p.title+' · '+b.label,hosts});update()
      }:null;
      const drawn=window.wxChart.render(area,data.columns,data.values,p.config,select);
      if(drawn&&select)area.append(el('small','','Cliquez sur une catégorie pour ajouter ou retirer son filtre.'))
     }
    }else area.append(el('div','pw-empty','Actualisez ce widget pour charger ses données avec votre compte WAPT.'));
    card.append(el('div','pw-trouble'));
    const check=el('input');check.type='checkbox';check.id='pinCheck-'+p.id;
    check.setAttribute('aria-label','Filtrer les postes · '+p.title);
    const label=el('label','pw-check');label.append(check,'Filtrer les postes');
    check.disabled=!!data&&!m.supported;
    const desc=el('small');
    if(m){
     desc.textContent=m.supported?[format(m.hosts.length)+' poste'+(m.hosts.length>1?'s':''),m.duplicates?format(m.duplicates)+' doublon'+(m.duplicates>1?'s':''):'',m.unmatched?format(m.unmatched)+' sans correspondance':'',m.ambiguous?format(m.ambiguous)+' ambigu'+(m.ambiguous>1?'s':''):''].filter(Boolean).join(' · '):'Ce rapport ne contient ni identifiant ni nom de poste reconnu.';
     if(m.supported)desc.title='Rapprochement par '+m.column+' sur '+format(data.values.length)+' lignes'
    }
    check.onchange=()=>{
     if(locked()){check.checked=checked.has(p.id);return}
     if(check.checked&&!data){
      check.checked=false;loadWidget(p,true);
      return
     }
     if(check.checked)checked.add(p.id);else checked.delete(p.id);
     update()
    };
    if(data)card.append(tableFor(data,p.title),window.wxFraicheur.note({source,time:window.wxFormat.instant(data.stamp)?.time??NaN,
     scope:m.supported?window.wxFormat.plural(m.hosts.length,'poste'):window.wxFormat.plural(data.values.length,'ligne')}));
    card.append(box('pw-match',label,desc),box('actions pw-actions',
     btn('Actualiser','rotate','outline',()=>loadWidget(p,false)),
     btn(kind==='report'?'Ouvrir le rapport':'Ouvrir la requête','logs','link',()=>launch(kind,kind==='report'?p.id:p.param||'',true)),
     btn('Retirer','trash','link red',()=>store(views.filter(x=>x!==p)))));
    section.append(card)
   }
  }
  update(!keepGroups)
 }
 window.addEventListener('wxQuery',({detail:q})=>{
  if(q.op!=='report')return;
  if(q.status==='running')reportReads.set(q.arg,active);
  else{waiting.delete(q.arg);reportReads.delete(q.arg)}
  // Les données précédentes restent. L’échec s’écrit sur le widget jusqu’à la lecture suivante.
  const place=[...grid.querySelectorAll('[data-pin-id]')].find(n=>n.dataset.pinId===q.arg)?.querySelector('.pw-trouble');
  if(!place)return;
  if(q.status==='error')window.wxCoupure.failure(place,q.error,()=>loadWidget({id:q.arg},false));else place.replaceChildren()
 });

 const modal=el('dialog'),title=el('input');title.id='pinTitle';title.maxLength=110;
 const caption=el('label','field');caption.append(el('span','','Titre du graphique'),title);
 const submit=btn('Épingler','ok','gradient',()=>commit());submit.id='pinSave';
 const description=el('p');
 const body=box('dialog-content stack',el('h2','','Ajouter au tableau de bord'),caption,description,

  box('actions',submit,btn('Annuler','','link',()=>modal.close())));
 modal.append(body);document.body.append(modal);
 let proposed=null;
 modal.onclose=()=>{proposed=null;title.value=''};
 title.addEventListener('keydown',e=>{if(e.key==='Enter')commit()});
 function commit(){
  if(!proposed||locked())return;
  if(!title.value.trim()){title.focus();return}
  const {id,config,columns,values,param}=proposed;
  const items=current(),i=items.findIndex(p=>p.id===id);
  const updated={id,title:title.value.trim(),config,...(param?{param}:{})};
  if(i<0)items.push(updated);else items[i]={...items[i],...updated,summary:false};
  modal.close();store(items,{id,columns,values,stamp:new Date().toLocaleString('fr-FR')})
 }
 window.wxPins={
  categoryResolver,
  supervision:()=>current().map(p=>({pin:p,data:cache.get(p.id),match:matches.get(p.id),kind:sourceOf(p.id)})),
  init(list,portable){
   const previous=current();
   setPins(list,portable);
   if(!active||JSON.stringify(previous)===JSON.stringify(current()))return;
   clearHistory();cache.clear();matches.clear();checked.clear();waiting.clear();editing=false;draw()
  },
  pin(arg,config,columns,values,kind='report'){
   if(!active)return;
   if(window.wxPortableSave&&kind==='host'){notice('Les widgets liés à un poste précis ne peuvent pas être enregistrés dans le fichier portable.','warn');return}
   const param=['host','package'].includes(kind)?String(arg):'';
   const items=current();
   // Un identifiant supprimé peut encore être la source d'un autre tableau.
   const used=new Set(items.map(p=>p.id));
   for(const b of window.wxSource.current()?.supervision?.boards||[])
    for(const w of b.widgets)if(w.metric.startsWith('pin-'))used.add(w.metric.slice(4));
   const id=kind==='report'?String(arg):Array.from({length:40},(_,i)=>kind+'-'+(i+1)).find(k=>!used.has(k));
   if(!id){notice('Retirez un widget inutilisé du tableau de bord et de la supervision.','warn');return}
   const old=items.find(p=>p.id===id);
   title.readOnly=!!window.wxPortableSave;
   description.textContent=(title.readOnly?'Le titre est automatique. Le widget sera enregistré dans WAPTEXT-Master.json':'Le widget sera enregistré dans le profil Windows')+(param?' avec la référence '+param:'')+'. '+(kind==='hosts'?'Le graphique suivra chaque actualisation du parc.':'Rechargement à la demande après reconnexion.')+' Les résultats restent en mémoire.';
   proposed={id,config,columns,values,param};
   title.value=old?.title||Array.from(reports.get(id)||(kind==='report'?'Rapport '+id:window.wxProjection.label(kind)+' · '+config.group+(kind==='package'?' · '+param:''))).slice(0,110).join('');
   submit.lastElementChild.textContent=old?'Remplacer ce graphique':'Épingler';
   modal.showModal();title.select()
  },
  saved(r){
   const change=pendingLayout;pendingLayout=null;
   if(!change||change.owner!==active){nextData=null;return}
   if(r.ok){
    if(change.direction==='back'){undo.pop();redo.push(change.before)}
    else{
     if(change.direction==='forward')redo.pop();else redo.length=0;
     undo.push(change.before);if(undo.length>20)undo.shift()
    }
    setPins(r.data?.pins,r.data?.portablePins);
    if(nextData){cache.set(nextData.id,nextData);matches.delete(nextData.id)}
    for(const k of cache.keys())if(!current().some(p=>p.id===k))cache.delete(k);
    draw();
    if(nextData){show('Parc');$('viewServer').click();pins.scrollIntoView({block:'nearest'})}
    notice(r.data?.message||'Tableau de bord enregistré.','ok')
   }else notice('Widgets non enregistrés. '+(r.error||'Vérifiez les droits d’écriture.'),'error');
   nextData=null
  }
 };
 window.addEventListener('wxData',e=>{
  const d=e.detail;
  if(active&&(active.server!==d.server||active.user!==d.user)){clearHistory();editing=false;mode='union'}
  // Une nouvelle lecture du parc renouvelle la correspondance des identités.
  cache.clear();
  checked.clear();categories.clear();waiting.clear();matches.clear();hostIndex=window.wxMatch.index(d.hosts);
  active={server:d.server,user:d.user};
  const v=d.delta;delta.hidden=!v||v.initial;
  delta.textContent=delta.hidden?'':'Depuis la dernière lecture   ·   '+format(v.added)+' nouveaux UUID   ·   '+format(v.removed)+' sortis du périmètre   ·   '+format(v.changed)+' changements d’état ou de version';
  draw()
 });
 window.addEventListener('wxSitesChanged',({detail})=>{
  // Les catégories déjà cochées restent attachées aux fiches choisies.
  if(active&&detail===window.wxSource.current()&&current().some(p=>sourceOf(p.id)==='hosts'))draw(true)
 });
 window.addEventListener('wxReport',e=>{
  const {id,data}=e.detail;
  const owner=reportReads.get(id);
  if(!active||!owner||!current().some(p=>p.id===id))return;
  reportReads.delete(id);
  if(owner!==active){outdated('Rapport '+id);return}
  if((data?.server&&data.server!==active.server)||(data?.user&&data.user!==active.user))return;
  if(!Array.isArray(data?.columns)||!Array.isArray(data?.values))return;
  cache.set(id,data);matches.delete(id);
  if(waiting.delete(id))checked.add(id);
  draw()
 });
 const root=$('depotContent'),search=el('input'),list=box('stack dp-list'),summary=el('small'),pager=box('actions');
 let pkgs=[],pg=1,loaded=false;
 search.id='dpSearch';search.type='search';search.placeholder='Rechercher un paquet ou une version…';search.setAttribute('aria-label','Rechercher un paquet');
 const load=btn('Charger le dépôt','rotate','',()=>window.wxSource.catalog(data=>{
   loaded=true;pkgs=data.packages||[];pg=1;load.lastElementChild.textContent='Actualiser';
   pkgs.sort((a,b)=>a.name.localeCompare(b.name,'fr',{numeric:true})||b.version.localeCompare(a.version,'fr',{numeric:true}));render()
 }));
 load.id='depotRefresh';
 function tab(t){show('Toolbox');$('at-'+t+'-tab').click()}
 function follow(p){
  tab('suivi');
  for(const [id,value] of [['package',p.name],['version',p.version]]){
    const n=$('at-wapt-'+id);n.value=value;n.dispatchEvent(new Event('input'))
  }
 }
 // Les deux suites d’un paquet du dépôt, reprises par le clic droit.
 window.wxDepot=Object.freeze({launch,follow});
 function render(){
  const q=search.value.toLowerCase().trim();
  const rows=pkgs.filter(p=>(p.name+' '+p.version).toLowerCase().includes(q));
  summary.textContent=loaded?format(new Set(rows.map(r=>r.name)).size)+' paquets · '+format(rows.length)+' versions':'Catalogue à charger avec votre compte WAPT';
  list.replaceChildren();pager.replaceChildren();
  if(loaded&&!rows.length)list.append(el('p','','Aucun paquet pour cette recherche.'));
  list.hidden=!loaded;
  for(const p of rows.slice(40*(pg-1),40*pg)){
   const row=box('between',el('strong','',p.name),el('span','tag blue',p.version||'Sans version'),
    btn('Installations','list','outline',()=>launch('package',p.name,true)),btn('Suivre cette version','wave','link',()=>follow(p)));
   row.dataset.object=JSON.stringify({on:'package',name:p.name,version:p.version});list.append(row)
  }
  const last=Math.ceil(rows.length/40);pager.hidden=last<2;
  for(const [n,t] of [[-1,'Précédent'],[1,'Suivant']]){
   const b=btn(t,'','outline',()=>{pg+=n;render();list.scrollTop=0});
   b.disabled=n===1?pg>=last:pg<=1;
   if(n===1)pager.append(el('small','','Page '+pg+' sur '+last));
   pager.append(b)
  }
 }
 search.oninput=()=>{pg=1;render()};
 const author=box('card',box('between',box('title-row',box('icon-box',icon('shield')),el('h2','','Atelier de paquets')),el('span','tag blue','wapt-get')),
  el('p','','Sélectionnez une source ou une archive locale de confiance. WAPT demandera les secrets nécessaires dans sa fenêtre de commande. Vérifiez le résultat dans cette fenêtre.'),
  box('actions',btn('Inspecter','scan','outline',()=>tab('paquet')),btn('Construire et signer','box','gradient',()=>send('BuildWapt')),
  btn('Signer une archive','shield','outline',()=>send('SignWapt')),btn('Publier une archive…','upload','outline',()=>send('UploadWapt'))),
  el('small','','Pour une publication, vérifiez l’URL du dépôt dans la confirmation Windows. La configuration de publication peut différer du serveur consulté ici.'));
 root.append(box('card tint dp-head',box('between',box('title-row',box('icon-box',icon('box')),el('h2','','Catalogue WAPT')),load),
   box('between',search,summary),list,pager),author);
 const actions=author.querySelectorAll('button');
 ['inspect','build','sign','upload'].forEach((key,i)=>actions[i].dataset.packageAction=key);
 $('native').onclick=()=>{if(locked())return;show('Depot');author.scrollIntoView({block:'nearest'})};
 render();
 window.addEventListener('wxClear',()=>{
  active=null;clearHistory();cache.clear();matches.clear();checked.clear();categories.clear();waiting.clear();mode='union';editing=false;hostIndex=null;
  editDlg.close();modal.close();draw();delta.hidden=true;delta.textContent='';nextData=proposed=null;
  pkgs=[];loaded=false;search.value='';pg=1;load.lastElementChild.textContent='Charger le dépôt';render();syncReport()
 });
})();
