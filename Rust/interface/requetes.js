;(() => {
 'use strict';
 const root=document.getElementById('queries');
 if(!root||root.dataset.ready)return;
 root.dataset.ready='1';
 const clean=x=>String(x??'').trim();
 const lower=x=>clean(x).normalize('NFD').replace(/[\u0300-\u036f]/g,'').toLowerCase();
 const key=x=>lower(x).replace(/[^a-z0-9]/g,'');
 const count=new Intl.NumberFormat('fr-FR');
 const number=x=>count.format(x);
 const lines=n=>number(n)+' ligne'+(n>1?'s':'');
 const signal=(text,type)=>window.wxNotice?.(text,type);
 const el=(tag,cls='',text='')=>{
  const n=document.createElement(tag);n.className=cls;n.textContent=text;return n
 };
 function box(cls,...children){const n=el('div',cls);n.append(...children);return n}
 function identify(n,id){n.id='q-'+id;return n}
 function label(n,title){n.setAttribute('aria-label',title);return n}
 function button(title,icon,cls,run){
  const n=el('button',cls);n.type='button';
  if(icon&&typeof window.icon==='function')n.append(window.icon(icon));
  if(title)n.append(el('span','',title));
  n.onclick=()=>{if(!locked())run()};
  return n
 }
 function input(id,title,type='text'){
  const n=identify(label(el('input'),title),id);n.autocomplete='off';n.type=type;n.spellcheck=false;return n
 }
 // Ce que l’écran traduit. La copie, le CSV et les graphiques gardent la valeur reçue.
 const shapes={hosts:{1:'date',2:'host',6:'date',12:'audit'},package:{3:'package'},host:{2:'package',3:'date',4:'audit'}};
 const named={host_status:'host',audit_status:'audit',last_audit_status:'audit',install_status:'package',reachable:'reach'};
 const dated=/^\d{4}-\d{2}-\d{2}(?:[T ]\d{2}:\d{2}.*)?$/;
 const shapeOf=(value,i)=>!value?'':kind!=='report'?shapes[kind]?.[i]||'':
  named[lower(headers[i])]||(dated.test(value)&&!/version/i.test(headers[i])?'date':'');
 function cell(text,shape=''){
  const n=el('td','',text||'–');n.title=text;
  if(shape)n.replaceChildren(shape==='date'?wxFormat.dateNode(text):wxFormat.stateNode(text,shape));
  return n
 }
 function options(select,values){select.replaceChildren(...values.map(([value,title])=>new Option(title,String(value))))}
 function tag(title,cls){return el('span','tag '+cls,title)}
 const style=el('style','',[
  '#queries{font-variant-numeric:tabular-nums;gap:12px}',
  '#queries h2,#queries .note,#queries .q-plain{overflow-wrap:anywhere;min-width:0}',
  '#queries .card{padding:16px 18px;gap:12px;scroll-margin-block:14px}',
  '#queries .q-head{border:1px solid transparent;background:radial-gradient(ellipse at 98% 0%,#d4d0ff 0,transparent 42%),radial-gradient(ellipse at 65% 0%,#ffe4f26b,transparent 38%),linear-gradient(125deg,#f6faff,#fff 78%) padding-box,linear-gradient(124deg,#2ac5c7,#7b75ed 75%,#c999fd) border-box}',
  '#queries .q-head .q-title{display:flex;align-items:center;gap:9px;color:#18326a}',
  '#queries .q-head .q-title .icon-box{border-radius:9px;background:linear-gradient(135deg,#086aea,#6a6bfe 60%,#24c7c4);color:white;box-shadow:0 3px 8px #2b69cc32;width:30px;height:30px}',
  '#queries .q-head .q-title svg{width:17px;height:17px}',
  '#queries .q-head .segment{background:#e8eff9ab;gap:3px}',
  '#queries .q-head .segment button{font-size:12px;padding:7px 10px}',
  '#queries .q-head .segment [aria-pressed=true]{color:#145ced;box-shadow:0 1px 5px #1e46742b}',
  '#queries .q-control{display:flex;gap:10px;align-items:center;flex-wrap:wrap}',
  '#queries .q-control .field,#queries .q-control p{flex:1;min-width:145px}',
  '#queries .q-control .field{display:flex;flex-direction:column}',
  '#queries .q-control .field>span{font-size:10px}',
  '#queries .q-control .field:not([hidden])~button{align-self:flex-end}',
  '#queries #q-packages{min-height:38px}',
  '#queries .q-picker:not([hidden]){display:contents}',
  '#queries .pk-board .pk-table .pk-hit[aria-selected=true] td{background:var(--wx-hover,#ebf3ff);color:var(--wx-accent,var(--blue))}',
  '#queries .pk-board .pk-table .pk-hit[aria-selected=true] td:first-child{box-shadow:inset 3px 0 var(--wx-accent,var(--blue))}',
  '#queries #q-run{min-height:38px;box-shadow:0 3px 10px #175cf22e;background:linear-gradient(112deg,#096adf,#5350ee);padding-inline:19px}',
  '#queries #q-run:hover{background:#134ebb}',
  '#queries input,#queries select{font-size:13px;min-height:34px;padding:6px 9px}',
  '#queries select{width:auto;max-width:100%}',
  '#queries .q-meta{overflow-wrap:anywhere;white-space:pre-line;font-size:12px;color:var(--secondary)}',
  '#queries .q-plain{padding:14px;border:1px dashed #d1dff2;border-radius:10px;color:var(--secondary);text-align:center;background:#f8fbff;font-size:13px}',
  '#queries .q-error{color:#ae3248;background:#ffeff1}',
  '#queries .q-plain .cp-failure{justify-items:center}',
  '#queries .q-actions{gap:7px;display:flex;align-items:center;flex-wrap:wrap}',
  '#queries .q-actions button,#queries .q-pager button{font-size:12px;padding:5px 9px;min-height:31px}',
  '#queries .q-actions input[type=search]{flex:1;min-width:135px}',
  '#queries #q-match-summary{display:flex;flex-wrap:wrap;align-items:center;gap:6px 12px;font-size:12px;color:var(--secondary)}',
  '#queries .q-pager{display:flex;gap:8px;align-items:center;flex-wrap:wrap;color:var(--secondary);font-size:12px}',
  '#queries .q-pager input{width:67px}#queries .q-pager .q-prev svg{transform:rotate(180deg)}',
  '#queries .q-wrap{overflow:auto;max-height:42vh;border-radius:10px;border:1px solid var(--line);scrollbar-width:thin}',
  '#queries .q-wrap table{width:100%;border-spacing:0;border-collapse:separate;text-align:left;font-size:12px}',
  '#queries .q-wrap th,#queries .q-wrap td{padding:8px 10px;white-space:nowrap;max-width:28em;overflow:hidden;text-overflow:ellipsis;border-bottom:1px solid #e8eff8;background:white}',
  '#queries .q-wrap th{background:#f2f6fc;color:var(--secondary);position:sticky;top:0;z-index:1}',
  '#queries .q-wrap td:first-child,#queries .q-wrap th:first-child{position:sticky;left:0;box-shadow:1px 0 #e8eff8}',
  '#queries .q-wrap th:first-child{z-index:2}#queries .q-wrap tbody tr:last-child td{border-bottom:0}',
  '#queries .q-wrap tbody tr:hover td{background:#f6faff}',
  '#queries .q-wrap table button{font-size:12px;min-height:25px;padding:1px 4px}',
  '#queries .q-wrap table button:focus-visible{outline-offset:0}',
  '#queries .q-recent{display:grid;grid-template-columns: minmax(0,1fr) auto auto auto auto auto;gap:8px 12px;align-items:center;font-size:12px}',
  '#queries .q-recent+.q-recent{border-top:1px solid #e3ecf8;padding-top:9px}',
  '#queries .q-recent strong{overflow-wrap:anywhere;font-size:13px}',
  '#queries .q-recent .tag{justify-self:start}',
  '#queries .q-recent small{grid-column:1/-1;color:#a82d41;overflow-wrap:anywhere}',
  '#queries .q-recent button{font-size:12px;padding:3px 7px;min-height:29px}',
  '#queries .q-history{gap:9px;overflow:auto;max-height:43vh}',
  '#queries .q-right{color:var(--secondary)}',
  '@media(max-width:980px){#queries .q-recent{grid-template-columns:minmax(0,1fr) auto auto}#queries .q-head .segment button{padding:6px 8px}#queries .q-actions input[type=search]{flex-basis:100%}}',
  '@media(max-width:560px){#queries .q-recent{grid-template-columns:minmax(0,1fr) auto}#queries .q-head .segment button{flex-grow:1}#queries .card{padding:13px}}'
 ].join('\n'));
 // L'interface ne propose qu'un ensemble fermé d'opérations en lecture.
 const operations=new Map([
  ['hosts',{title:'Inventaire',icon:'fleet',hint:'Actualisez les postes visibles dans WAPT et leurs derniers états.'}],
  ['catalog',{title:'Catalogue',icon:'box',hint:'Consultez les noms et versions des paquets du dépôt.'}],
  ['package',{title:'Déploiement',icon:'inventory',field:'Nom exact du paquet',placeholder:'Ex. exemple-outil',hint:'Liste les fiches remontées par WAPT pour ce paquet.'}],
  ['host',{title:'Par poste',icon:'monitor',field:'UUID du poste WAPT',placeholder:'Sélection possible depuis l’inventaire',hint:'Lisez les paquets du poste en cliquant sur son nom dans les résultats d’inventaire.'}],
  ['report',{title:'Rapport',icon:'logs',field:'Numéro du rapport WAPT',placeholder:'Ex. 19',hint:'Exécutez un rapport existant autorisé pour votre compte.'}]
 ]);
 const selector=box('segment'),switches=new Map();
 selector.setAttribute('role','group');label(selector,'Type de requête');
 for(const [op,def] of operations){
  const b=button(def.title,def.icon,'',()=>choose(op));
  b.dataset.queryOp=op;switches.set(op,b);selector.append(b)
 }
 const argument=input('argument','Paramètre'),argLabel=el('span'),field=el('label','field');field.append(argLabel,argument);
 const hint=el('p'),help=el('p','q-meta'),error=identify(el('div','note warning'),'error');error.hidden=true;error.setAttribute('role','alert');
 const run=identify(button('Exécuter','play','',execute),'run');
 const picker=window.wxPackages?.create({id:'query-package-list',versions:false,onPick:name=>{
  if(op!=='package')return;
  argument.value=clean(name);
  argument.dispatchEvent(new Event('input',{bubbles:true}));
 }});
 const catalog=identify(button('Liste des paquets','box','outline',loadPackages),'packages');
 catalog.setAttribute('aria-controls','query-package-list');
 const choices=box('q-picker');
 if(picker)choices.append(picker.root);
 const emblem=box('icon-box');if(typeof window.icon==='function')emblem.append(window.icon('wave'));
 const controls=box('card q-head',box('between',box('q-title',emblem,el('h2','','Interroger WAPT')),tag('Lecture seule','ok')),
  selector,box('q-control',hint,field,catalog,run),help,error,choices);
 const title=identify(el('h2','','Résultats'),'title'),meta=el('div','q-meta'),warn=el('div','note warning');
 const later=identify(el('div','q-meta'),'later');later.hidden=true;later.setAttribute('role','status');
 const empty=identify(el('div','q-plain'),'empty');empty.setAttribute('role','status');
 const search=input('search','Filtrer les résultats','search');search.placeholder='Rechercher dans toutes les colonnes…';
 const nameChoice=label(identify(el('select'),'name-column'),'Colonne des noms de postes');
 const prepare=identify(button('Préparer le bilan','windows','outline',()=>transfer('prepare')),'prepare');
 const postes=identify(button('Afficher dans Postes','fleet','soft',openMatches),'postes');
 const summary=identify(box(''),'match-summary');summary.setAttribute('role','status');
 // Toutes les pages du filtre, avec les réserves du serveur.
 const printer=window.wxImpression?.source('Requetes',()=>{
  if(timer)applyFilter();
  return found.length?{kind:'Requête WAPT',title:title.textContent,stamp,
   scope:[builder?.applied(),search.value.trim()&&'Recherche « '+search.value.trim()+' »'].filter(Boolean).join(' · ')||'Toutes les lignes',
   totals:[['Lignes',found.length,found.length<dataset.length?'sur '+number(dataset.length):'']],notes:[warn.textContent],sections:[{columns:headers,rows:found.map(r=>r.cells)}]}:null
 });
 const actions=box('q-actions',search,nameChoice,postes,prepare,...(printer?[printer]:[]));
 const total=identify(el('span','tag blue'),'count');total.setAttribute('aria-live','polite');
 const foot=identify(el('div','q-meta'),'scope');
 const table=label(el('table'),'Résultats de la requête WAPT'),head=el('thead'),body=identify(el('tbody'),'rows');
 table.append(head,body);const scroll=box('q-wrap',table);scroll.tabIndex=0;
 const prev=label(identify(button('','right','outline q-prev',()=>go(page-1)),'previous'),'Page précédente');
 const next=label(identify(button('','right','outline',()=>go(page+1)),'next'),'Page suivante');
 const pageNum=input('page','Numéro de page','number');pageNum.min='1';
 const size=identify(label(el('select'),'Lignes par page'),'size'),pages=el('span');
 options(size,[25,50,100,250].map(n=>[n,lines(n)]));size.value='50';
 const pager=box('q-pager',size,prev,el('span','','Page'),pageNum,pages,next);
 const tools=box('between',el('span','q-meta','Affichage des résultats'),pager);
 const panel=box('');panel.hidden=true;
 const graphs=window.wxChart?.controls(panel);
 const results=box('card',box('between',title,total),later,meta,warn,actions,summary,foot,panel,scroll,empty,tools);
 const recent=identify(box('stack q-history'),'history'),clearLog=identify(button('Effacer','trash','link',()=>{log.clear();paintLog()}),'clear-history');
 const history=box('card',box('between',el('h2','','Historique de la session'),clearLog),recent);
 root.append(style,controls,results,history);
 const values=new Map(),log=new Map();
 let op='hosts',generation=0,request=0,catalogRequest=0,active=null,latest='';
 let dataset=[],found=[],nameIndexes=[],names=[],page=1,timer,kind='',stamp='';
 let inventory=null,headers=[],matches=[],hostRevision=null,subject='';
 const builder=window.wxQueryBuilder?.attach({head:controls.firstElementChild,controls,operations,choose,apply:applyFilter,
  display(chosen){
   const snap=window.wxSource.current();if(!snap||active&&!chosen)return;
   // Le parc choisi à la main remplace la requête en cours.
   if(active){request++;active=null;latest=''}
   choose('hosts','');reset();display('hosts','',snap)
  }
 });
 function showError(text=''){
  error.hidden=!text;error.textContent=text;
  if(text)signal(text,'warn')
 }
 // Le catalogue ne remplace ni la requête préparée ni le dernier résultat.
 function loadPackages(){
  if(op!=='package'||!picker)return;
  const session=generation,job=++catalogRequest;
  const live=()=>generation===session&&job===catalogRequest&&op==='package';
  const unavailable='Liste des paquets indisponible. Vérifiez la connexion à WAPT ou saisissez le nom du paquet.';
  showError();
  try{
   const started=window.wxSource.catalog(data=>{
    if(!live())return;
    if(!Array.isArray(data?.packages)){showError(unavailable);return}
    picker.load(data.packages);
    picker.reflect(argument.value.trim());
    if(!root.closest('[hidden]')&&(document.activeElement===catalog||focusFree()))picker.search?.focus();
   });
   if(started===false&&live())showError(unavailable);
  }catch{if(live())showError(unavailable)}
 }
 function choose(method,value){
  if(!operations.has(method))return;
  if(method!=='package')catalogRequest++;
  values.set(op,argument.value);op=method;showError();
  const item=operations.get(op);
  for(const [id,b] of switches)b.setAttribute('aria-pressed',String(op===id));
  argument.value=value??values.get(op)??'';field.hidden=!item.field;
  catalog.hidden=choices.hidden=op!=='package'||!picker;
  if(!catalog.hidden)picker.reflect(argument.value.trim());
  argLabel.textContent=item.field||'';label(argument,item.field||'Paramètre');
  argument.placeholder=item.placeholder||'';argument.inputMode=op==='report'?'numeric':'text';
  help.textContent=hint.textContent=item.hint;hint.hidden=!!item.field;help.hidden=!item.field;
  if(item.field&&value===undefined)argument.focus()
 }
 function valid(method,value){
  if(method==='report')return /^[1-9]\d{0,8}$/.test(value)&&Number.isSafeInteger(Number(value));
  if(method==='package')return /^[a-z0-9][a-z0-9_.+-]*$/i.test(value);
  if(method==='host')return /^[a-z0-9][a-z0-9._:-]*$/i.test(value);
  return method==='hosts'||method==='catalog'
 }
 function execute(){
  if(locked())return;
  const method=op,config=operations.get(method),arg=config.field?argument.value.trim():'';
  if(!valid(method,arg)){
   showError(method==='report'?'Indiquez le numéro entier positif d’un rapport WAPT existant.':
    method==='host'?'Sélectionnez un poste de l’inventaire ou indiquez son UUID.':'Indiquez le nom du paquet sans espace ni filtre.');
   argument.focus();return
  }
  const api=window.wxSource;
  if(typeof api?.[method]!=='function'){showError('Connexion WAPT indisponible. Rouvrez l’outil depuis le lanceur Windows.');return}
  const job=++request,session=generation,caption=latest=config.title+(arg?' · '+arg:'');
  showError();
  // Le résultat précédent reste consultable jusqu’à l’arrivée du suivant.
  if(dataset.length){later.hidden=false;later.textContent='Lecture en cours · '+caption+'. Le résultat précédent reste affiché.'}
  else reset('En attente de la réponse du serveur…');
  active={method,arg,id:null};
  const done=data=>{
   if(session!==generation)return;
   if(job!==request){if(caption!==latest)signal(caption+' · Une autre requête a été lancée ensuite. Résultat écarté.','info');return}
   active=null;
   try{display(method,arg,data)}
   catch{fail('Réponse non exploitable. Vérifiez le contenu de la requête WAPT.')}
  };
  try{
   const started=method==='hosts'?api.hosts(done,true):method==='catalog'?api.catalog(done):api[method](arg,done);
   if(started===false&&active&&active.id===null){
    active=null;reset('Requête non lancée. Vérifiez la connexion à WAPT puis réessayez.')
   }
  }catch{active=null;reset('Impossible d’ouvrir la requête WAPT. Vérifiez la connexion.')}
 }
 argument.oninput=()=>{showError();if(op==='package')picker?.reflect(argument.value.trim())};
 argument.onkeydown=e=>{if(e.key==='Enter'){e.preventDefault();execute()}};
 // Une lecture ratée ou annulée laisse le résultat précédent en place. La cause et
 // l’heure de l’échec restent écrites, et seul un clic relance la même requête.
 function fail(message,row){
  const again=row&&(()=>{choose(row.op,row.arg);execute()});
  if(!dataset.length){reset(message);if(again)window.wxCoupure.failure(empty,message,again);return}
  message+=' Le résultat précédent reste affiché.';later.hidden=true;error.hidden=false;
  if(again)window.wxCoupure.failure(error,message,again);else error.textContent=message
 }
 function reset(message='Choisissez une requête et lancez son exécution.'){
  later.hidden=true;later.textContent='';
  builder?.setup('','',[]);headers=[];matches=[];summary.replaceChildren();summary.hidden=postes.hidden=true;postes.disabled=true;
  graphs?.reset();clearTimeout(timer);dataset=[];found=[];names=[];nameIndexes=[];page=1;kind='';hostRevision=null;
  search.value='';nameChoice.replaceChildren();pageNum.value='1';
  head.replaceChildren();body.replaceChildren();title.textContent='Résultats';
  meta.textContent=warn.textContent=foot.textContent=total.textContent='';
  meta.hidden=warn.hidden=foot.hidden=actions.hidden=scroll.hidden=tools.hidden=total.hidden=true;
  empty.hidden=false;empty.textContent=message
 }
 // Les en-têtes génériques comme « nom » ou « utilisateur » ne désignent pas
 // nécessairement une machine. Un transfert exige une colonne explicite.
 const hostHeaders=new Set(['computername','computerfqdn','hostname','fqdn','nomduposte','nommachine','nomdelamachine',
  'nomordinateur','nomdelordinateur','nomdhote','nomdelhote','nomdns','nomdupc','poste','ordinateur','machine','host']);
 function project(method,data){
  if(!data||typeof data!=='object')throw Error('format');
  const spec={
   hosts:['hosts',['Poste','Dernier contact','État','Agent','Système','IP','Inventaire','Domaine complet','UUID','Site AD','Unité d’organisation','Modèle','Audit','Connexion','Site métier','Lieu','Ville','Service','Écart de site','Origine du site'],
    h=>[clean(h.name)||h.fqdn,h.contact,h.status,h.version,h.os,h.ip,h.inventory,h.fqdn,h.uuid,h.site,h.ou,h.model,h.audit,window.wxPostes?.reach(h.reachable)||h.reachable,h.businessSite??h.site,h.siteName,h.siteTown,h.serviceCode,h.siteIssue,h.siteOrigin]],
   package:['rows',['Poste','Paquet','Version','État','UUID du poste'],r=>[clean(r.name)||r.fqdn,r.package,r.version,r.status,r.uuid]],
   catalog:['packages',['Paquet','Version'],p=>[p.name,p.version]],
   host:['packages',['Paquet','Version','Installation','Date','Audit'],p=>[p.name,p.version,p.status,p.date,p.audit]]
  };
  let columns,rows;
  if(method==='report'){
   if(!Array.isArray(data.columns)||!Array.isArray(data.values))throw Error('format');
   columns=data.columns.map(clean);rows=data.values;
   if(rows.some(row=>!Array.isArray(row)||row.length!==columns.length))throw Error('format')
  }else{
   const [field,header,convert]=spec[method];
   if(!Array.isArray(data[field]))throw Error('format');
   columns=header;rows=data[field].map(convert)
  }
  if(rows.length&&!columns.length)throw Error('format');
  return {columns,rows}
 }
 window.wxProjection={
  label:k=>operations.get(k)?.title,
  dataset(method,data){
   const {columns,rows}=project(method,data);
   return {columns,values:rows.map(r=>r.map(clean)),stamp:clean(data.stamp)||new Date().toLocaleString('fr-FR')}
  }
 };
 function display(method,arg,data){
  const {columns,rows}=project(method,data);
  reset();kind=method;subject=arg;
  headers=columns;stamp=clean(data.stamp);
  hostRevision=method==='hosts'?data.revision:null;
  if(method==='hosts'||!inventory&&method==='package'&&Array.isArray(data.hosts))loadInventory(data.hosts);
  title.textContent=operations.get(method).title+(arg?' · '+arg:'');
  wxFormat.sentence(meta,clean(data.server),clean(data.stamp)&&wxFormat.dateNode(clean(data.stamp)));
  meta.hidden=!meta.textContent;
  warn.textContent=clean(data.warning);warn.hidden=!warn.textContent;
  if(!rows.length){empty.textContent='Le serveur n’a renvoyé aucune ligne pour cette requête.';return}
  const header=el('tr');
  columns.forEach((value,i)=>{
   const th=el('th','',value||'Colonne '+(i+1));th.scope='col';th.title=th.textContent;header.append(th);
   if(hostHeaders.has(key(value)))nameIndexes.push(i)
  });
  head.replaceChildren(header);
  options(nameChoice,nameIndexes.map(i=>[i,columns[i]+' · '+(i+1)]));
  nameChoice.hidden=nameIndexes.length<2;
  prepare.hidden=!nameIndexes.length;
  dataset=rows.map(row=>{
   const cells=row.map(clean);
   // On cherche aussi bien le mot affiché que le code WAPT.
   const words=cells.map((v,i)=>{const shape=shapeOf(v,i);return shape&&shape!=='date'?wxFormat.word(v,shape):''});
   return {cells,words,query:lower([...cells,...words].join(' '))}
  });
  builder?.setup(method,arg,columns);graphs?.setup(method,arg,columns,dataset,clean(data.stamp));
  actions.hidden=total.hidden=false;applyFilter();
  if(focusFree(root)&&results.getBoundingClientRect().top+130>(document.getElementById('main')?.getBoundingClientRect().bottom||window.innerHeight))
   results.scrollIntoView({block:'start'})
 }
 function machine(value){
  const v=clean(value).replace(/\.$/,'');
  if(!v||v.length>253||!v.split('.').every(t=>/^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/i.test(t)))return '';
  const short=v.split('.')[0];
  return /^\d+$|^0x[0-9a-f]+$|^localhost$/i.test(short)?'':v.toUpperCase()
 }
 function setNames(){
  names=[];foot.hidden=!nameIndexes.length;
  if(!nameIndexes.length)return;
  const index=Number(nameChoice.value),seen=new Set();let ignored=0;
  if(!nameIndexes.includes(index))return;
  for(const row of found){
   const name=machine(row.cells[index]);if(name)seen.add(name);else ignored++
  }
  names=[...seen];prepare.disabled=!names.length;
  foot.textContent=[number(names.length)+' nom'+(names.length>1?'s':'')+' distinct'+(names.length>1?'s':'')+' pour le bilan, toutes pages du filtre',
   ignored?number(ignored)+' nom'+(ignored>1?'s ignorés':' ignoré'):''].filter(Boolean).join(' · ')
 }
 function transfer(method){
  if(timer)applyFilter();
  if(!names.length)return;
  if(typeof window.wxSource?.[method]!=='function'){showError('Transfert indisponible. Rouvrez WAPTEXT.');return}
  window.wxSource[method]([...names])
 }
 function loadInventory(hosts){
  inventory=Array.isArray(hosts)?window.wxMatch?.index(hosts):null;
  if(dataset.length)matchRows()
 }
 function matchRows(){
  matches=[];summary.replaceChildren();summary.hidden=postes.hidden=true;postes.disabled=true;
  if(!['report','hosts','package'].includes(kind)||!window.wxMatch)return;
  const result=window.wxMatch.report(inventory,headers,found.map(r=>r.cells));
  if(!result.supported)return;
  summary.hidden=postes.hidden=false;
  if(!inventory){summary.textContent='Chargez le parc WAPT pour identifier les postes du résultat.';return}
  matches=result.hosts;postes.disabled=!matches.length;
  const {duplicates,unmatched,ambiguous}=result;
  const counts=[
   duplicates?number(duplicates)+' doublon'+(duplicates>1?'s':''):'',
   unmatched?number(unmatched)+' sans correspondance':'',
   ambiguous?number(ambiguous)+' ligne'+(ambiguous>1?'s ambiguës ou contradictoires':' ambiguë ou contradictoire'):''
  ].filter(Boolean);
  summary.append(tag(number(matches.length)+' poste'+(matches.length>1?'s':'')+' du parc',matches.length?'ok':''),
   el('span','','Toutes les pages du filtre'+(counts.length?' · '+counts.join(' · '):'')));
  summary.title='Correspondance par UUID, nom DNS complet ou nom court unique. Les lignes incertaines sont exclues.'
 }
 function openMatches(){
  if(timer)applyFilter();
  if(!matches.length)return;
  if(!window.wxPostes?.focus?.(matches,title.textContent)){
   showError('La sélection ne correspond plus au parc chargé. Actualisez le parc puis relancez la requête.')
  }
 }
 function applyFilter(){
  clearTimeout(timer);timer=null;
  const terms=lower(search.value).split(/\s+/).filter(Boolean);
  const view=builder?.filter(dataset)||dataset;
  found=terms.length?view.filter(r=>terms.every(t=>r.query.includes(t))):view;
  total.textContent=(found.length===dataset.length?'':number(found.length)+' / ')+lines(dataset.length);
  setNames();matchRows();go(1);graphs?.filter(found)
 }
 // Objet du clic droit. Un poste se retrouve par son UUID, ou par une correspondance unique du rapport.
 function objectOf(cells){
  if(kind==='catalog')return {on:'package',name:cells[0],version:cells[1]};
  if(kind==='package')return {on:'installed',name:cells[1],version:cells[2],uuid:cells[4]};
  if(kind==='host')return {on:'installed',name:cells[0],version:cells[1],uuid:subject};
  if(kind==='hosts')return {on:'host',uuid:cells[8]};
  const found=inventory&&window.wxMatch.report(inventory,headers,[cells]);
  return found?.supported&&found.hosts.length===1&&!found.ambiguous?{on:'host',uuid:found.hosts[0].uuid}:null
 }
 function go(n){
  const batch=Number(size.value),last=Math.max(1,Math.ceil(found.length/batch));
  page=Math.max(1,Math.min(last,Math.trunc(Number(n))||1));
  pageNum.max=String(last);pageNum.value=String(page);
  pages.textContent='sur '+number(last);prev.disabled=page<=1;next.disabled=page>=last;
  scroll.hidden=tools.hidden=!found.length;
  empty.hidden=!!found.length;empty.textContent=found.length?'':'Aucune ligne ne correspond au filtre.';
  const fragment=document.createDocumentFragment();
  for(const row of found.slice((page-1)*batch,page*batch)){
   const tr=el('tr');
   row.cells.forEach((value,i)=>{
    const td=cell(value,shapeOf(value,i));
    if(!i&&kind==='hosts'&&value&&valid('host',row.cells[8])){
     const open=button(value,'','link',()=>{choose('host',row.cells[8]);execute()});
     open.title='Consulter les paquets de '+value;td.replaceChildren(open)
    }
    tr.append(td)
   });
   const object=objectOf(row.cells);
   if(object)tr.dataset.object=JSON.stringify(object);
   fragment.append(tr)
  }
  body.replaceChildren(fragment);window.wxActions?.rove(body);scroll.scrollTop=0;scroll.scrollLeft=0
 }
 nameChoice.onchange=setNames;
 size.onchange=()=>go(1);pageNum.onchange=()=>go(pageNum.value);
 pageNum.onkeydown=e=>{if(e.key==='Enter'){e.preventDefault();go(pageNum.value)}};
 search.oninput=()=>{clearTimeout(timer);timer=setTimeout(applyFilter,100)};
 search.onkeydown=e=>{if(e.key==='Enter'){e.preventDefault();applyFilter()}};
 const statusMap=new Map([['running',['En cours','blue']],['ok',['Terminée','ok']],['error',['Erreur','q-error']],['cancel',['Annulée','warn']]]);
 function paintLog(){
  recent.replaceChildren();clearLog.disabled=!log.size;
  if(!log.size){recent.append(el('p','q-meta','Les requêtes effectuées dans cette fenêtre apparaîtront ici.'));return}
  const fragment=document.createDocumentFragment();
  for(const row of [...log.values()].reverse()){
   const [text,cls]=statusMap.get(row.status);
   const elapsed=row.status==='running'||!Number.isFinite(row.ms)?'–':row.ms<1000?number(row.ms)+' ms':number(Math.round(row.ms/10)/100)+' s';
   const amount=row.status!=='ok'||!Number.isFinite(row.count)?'–':lines(row.count);
   const replay=button('Rejouer','rotate','outline',()=>{
    choose(row.op,row.arg);execute()
   });
   replay.disabled=row.status==='running'||!valid(row.op,row.arg);
   const entry=box('q-recent',el('strong','',operations.get(row.op).title+(row.arg?' · '+row.arg:'')),tag(text,cls),
    box('q-right',wxFormat.dateNode(row.at)),el('span','q-right',elapsed),el('span','q-right',amount),replay);
   entry.dataset.queryId=String(row.id);
   if(row.status==='error'&&row.error)entry.append(el('small','',row.error));
   fragment.append(entry)
  }
  recent.append(fragment)
 }
 window.addEventListener('wxQuery',event=>{
  const d=event.detail;
  if(!d||!Number.isSafeInteger(d.id)||!operations.has(d.op)||!statusMap.has(d.status))return;
  const row={id:d.id,op:d.op,arg:clean(d.arg),at:log.get(d.id)?.at||Date.now(),status:d.status,ms:d.ms,count:d.count,error:clean(d.error)};
  log.set(d.id,row);paintLog();
  if(!active||active.method!==d.op)return;
  // Un widget ou une autre vue peut lire le même type de données au même moment.
  if(d.status==='running'){active.id??=d.id;return}
  if(active.id!==null&&active.id!==d.id)return;
  if(d.status==='error'||d.status==='cancel'){
   request++;active=null;
   if(d.status==='cancel')fail('Requête annulée.');else fail(row.error||'Échec de la requête WAPT.',row)
  }
 });
 window.addEventListener('wxData',event=>loadInventory(event.detail?.hosts));
 window.addEventListener('wxSitesChanged',({detail})=>{
  if(kind!=='hosts'||!detail||detail!==window.wxSource.current()||detail.revision!==hostRevision||dataset.length!==detail.hosts.length)return;
  // Garder les références des cellules utilisées pour épingler le graphique.
  project('hosts',detail).rows.forEach((values,i)=>{
   const row=dataset[i];
   row.cells.splice(0,row.cells.length,...values.map(clean));
   row.query=lower(row.cells.join(' '))
  });
  applyFilter()
 });
 window.addEventListener('wxClear',()=>{
  inventory=null;
  reset(active?'En attente de la réponse du serveur…':'Données actualisées. Relancez une requête pour afficher ses résultats.')
 });
 window.addEventListener('wxLogout',()=>{
  generation++;request++;active=null;clearTimeout(timer);graphs?.logout();builder?.logout();
  picker?.clear();inventory=null;
  argument.value='';values.clear();choose('hosts','');values.clear();
  reset();log.clear();paintLog()
 });
 choose('hosts','');reset();paintLog()
})();
