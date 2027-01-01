;(()=>{
 'use strict';
 // La fiche d’un poste : un en-tête et un seul jeu d’onglets, communs aux vues Accueil et Inventaire.
 // Un onglet lit à la demande et garde sa date. Changer de poste ou de relevé efface ce qui a été lu.
 const clean=v=>String(v??'').trim();
 const lower=v=>clean(v).toLowerCase();
 const dns=v=>lower(v).replace(/\.$/,'');
 const {date,number,plural,state:word,stateNode,dateNode}=window.wxFormat;
 const box=(css,...nodes)=>{const n=el('div',css);n.append(...nodes);return n};
 const id=(key,n)=>{n.id=key;return n};
 const run=(text,im,fn,css='outline')=>button(text,im,css,()=>{if(!locked())fn()});
 const labelled=(label,value)=>{const n=value?.tagName==='STRONG'?value:el('strong');if(n!==value)n.append(value instanceof Node?value:clean(value)||'–');return box('fc-value',el('span','caps',label),n)};
 const clock=at=>new Date(at).toLocaleTimeString('fr-FR',{hour:'2-digit',minute:'2-digit'});
 const DOUBT='UUID à vérifier dans Postes. La lecture par UUID reste bloquée.';
 document.head.append(el('style','',[
 '#hostCard{position:sticky;top:-13px;z-index:6;gap:9px;padding:10px 14px;margin-bottom:15px}#hostCard button,#hostNames button,.fc-panel button{min-height:32px;font-size:12.5px;padding:6px 10px}body:is([data-page=Accueil],[data-page=Inventaire]) main{scroll-padding-top:var(--fc-head,170px)}',
 '.fc-line{display:flex;flex-wrap:wrap;gap:8px 14px;align-items:center;justify-content:space-between}#hostCard .actions{gap:7px;flex-wrap:wrap}.fc-facts{display:flex;flex-wrap:wrap;gap:5px 18px;align-items:center;min-width:0;font-size:13px}.fc-facts>span{display:inline-flex;gap:6px;align-items:center;min-width:0;overflow-wrap:anywhere}.fc-facts small{font-size:12px}.fc-facts b{font-weight:600}',
 '.fc-names{display:flex;flex-wrap:wrap;gap:6px 14px;align-items:center;justify-content:space-between;margin:-3px 0 10px}.fc-ids{display:flex;flex-wrap:wrap;gap:4px;min-width:0}.fc-names .fc-ids button{padding:3px 8px;min-height:26px;font:12px Consolas,monospace;color:var(--secondary);overflow-wrap:anywhere;text-align:left}.fc-names .fc-ids svg{width:13px;height:13px}.fc-ids .tag{font-size:12px}.fc-walk{display:flex;gap:6px;align-items:center}.fc-walk small{font-variant-numeric:tabular-nums;white-space:nowrap}#hostPrev svg{transform:rotate(-90deg)}#hostNext svg{transform:rotate(90deg)}#hostPrev,#hostNext{width:32px;padding:0}',
 '.fc-tabs{display:flex;flex-wrap:wrap;gap:3px;padding:3px;border-radius:10px;background:var(--wx-soft);border:1px solid var(--wx-grid)}#hostCard .fc-tabs button{border:0;background:transparent;color:var(--secondary);box-shadow:none;padding:5px 10px;min-height:30px}#hostCard .fc-tabs button[aria-selected=true]{color:var(--wx-accent);background:var(--wx-raised);box-shadow:0 1px 5px #47699f29;font-weight:650}#hostCard .fc-tabs button:hover{color:var(--wx-accent)}#hostCard .fc-tabs button[data-read]:after{content:"";width:5px;height:5px;border-radius:50%;background:var(--teal);margin-left:1px}',
 '.fc-panel{min-width:0;gap:13px}.fc-panel h2{font-size:16px}.fc-panel .between{flex-wrap:wrap;gap:9px}.fc-panel small{font-size:12px;line-height:1.55;overflow-wrap:anywhere}.fc-columns{display:grid;grid-template-columns:minmax(0,1.45fr) minmax(0,1fr);gap:15px;align-items:start}.fc-columns>*{min-width:0}@media(max-width:1060px){.fc-columns{grid-template-columns:minmax(0,1fr)}}',
 '.fc-context{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(224px,100%),1fr));gap:12px;align-items:stretch}.fc-context>div,.fc-result{border-radius:12px;border:1px solid var(--wx-grid);padding:13px;min-width:0;gap:10px;display:flex;flex-direction:column}.fc-context h3{font-size:14px;overflow-wrap:anywhere}.fc-context p{font-size:12px;line-height:1.55}.fc-context .actions{gap:6px;margin-top:auto}',
 '.fc-flag{border-radius:10px;padding:9px 13px;line-height:1.5;font-size:12.5px;color:var(--wx-accent);background:var(--wx-soft);overflow-wrap:anywhere}.fc-flag.attention{color:var(--wx-warn);background:var(--wx-amber,#fff4df)}',
 '.fc-grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(170px,100%),1fr));gap:10px 15px}.fc-value{display:grid;gap:4px;align-content:start}.fc-value strong{font-size:13px;font-weight:600;user-select:text;overflow-wrap:anywhere}.fc-panel dd{font-size:13px;user-select:text}',
 '#fcGroups{max-height:200px;overflow:auto;overscroll-behavior:contain}#fcGroups div{padding:7px;border-top:1px solid var(--wx-grid);user-select:text;font:12px/1.5 Consolas,monospace;overflow-wrap:anywhere}#fcGroupSearch{height:32px;font-size:13px;width:min(270px,100%)}#fcAnnuaire #accessBar{background:var(--wx-soft);box-shadow:none;border:0;border-radius:11px}',
 '#pkgRows{--tw-height:46vh;display:grid;gap:8px;max-height:none;overflow:visible}#fcPatches{padding:12px 14px;border:1px solid var(--wx-grid);border-radius:11px}#fcPatches .fc-grid{flex:1;grid-template-columns:repeat(auto-fit,minmax(118px,1fr))}@media(max-width:1000px){#hostCard .fc-tabs{gap:1px}#hostCard .fc-tabs button{padding-inline:7px;font-size:12px}}'
 ].join('\n')));

 // Onglets annuaire et utilisateurs. Leur contenu est composé ici, les autres le sont par leur module.
 const panel=key=>{const n=id('fc'+key,box('fc-panel card'));n.hidden=true;$('Accueil').append(n);return n};
 const annuaire=panel('Annuaire'),utilisateurs=panel('Users'),historique=panel('Historique');
 // clé, bouton, panneau, nom, fonction qui permet de le couper
 const TABS=[
  ['Resume','fcTabResume',$('fcResume'),'Résumé',''],
  ['host','hostPackages',$('fcListe'),'Paquets','packages'],
  ['File','trackFromHost',$('fcFile'),'File et journaux','tracking'],
  ['Materiel','hostInventory',$('Inventaire'),'Matériel','Inventaire'],
  ['software','hostSoftware',$('fcListe'),'Logiciels','software'],
  ['updates','hostUpdates',$('fcListe'),'Windows Update','updates'],
  ['Annuaire','fcTabAnnuaire',annuaire,'Annuaire','Annuaire'],
  ['Users','fcTabUsers',utilisateurs,'Utilisateurs','relations'],
  ['Historique','fcTabHistorique',historique,'Historique','history']
 ].map(([key,b,panel,name,feature])=>({key,button:$(b),panel,name,feature}));
 const LISTS={
  host:{title:'Paquets WAPT',columns:['Version','État'],wait:'Lecture des paquets du poste…',from:'contact',said:'état au dernier contact'},
  software:{title:'Logiciels',columns:['Version','Éditeur'],wait:'Lecture des logiciels du poste…',from:'inventory',said:'inventaire'},
  updates:{title:'Windows Update',columns:['KB','État'],wait:'Lecture des mises à jour du poste…',from:'inventory',said:'inventaire'}
 };
 // Un onglet demande sa fonction et la vue qui le porte. Matériel est une vue à part.
 const usable=t=>[t.feature,t.key==='Materiel'?'Inventaire':'Accueil'].every(k=>!k||window.wxFeatures?.can(k)!==false);
 const at=()=>page==='Accueil'||page==='Inventaire';
 let mode='Resume',kept='Resume',here=false,seen=null,generation=0,timer=0,asked=0;
 let host=null,request=null,ad=null,groupRows=[],lists={},rest=[];
 const changed=()=>window.dispatchEvent(new CustomEvent('wxFiche'));
 // L’en-tête reste collé en haut et change de hauteur. Un élément atteint au clavier s’arrête dessous.
 new ResizeObserver(()=>document.documentElement.style.setProperty('--fc-head',$('hostCard').offsetHeight+'px')).observe($('hostCard'));

 // --- Onglets
 function paint(){
  const shown=at();
  $('hostCard').hidden=$('hostNames').hidden=!shown;
  if(!usable(TABS.find(t=>t.key===mode)))mode='Resume';
  const current=TABS.find(t=>t.key===mode);
  for(const t of TABS){
   const on=t===current;
   t.button.setAttribute('aria-selected',String(on));t.button.tabIndex=on?0:-1;t.button.setAttribute('aria-controls',t.panel.id);
   t.button.toggleAttribute('data-read',!!lists[t.key]?.rows||t.key==='Annuaire'&&!!ad||t.key==='Materiel'&&!!window.wxInventory?.data());
   // Matériel est une vue à part : son affichage suit la navigation.
   t.panel.setAttribute('role','tabpanel');if(t.key!=='Materiel')t.panel.hidden=t.panel!==current.panel
  }
  current.panel.setAttribute('aria-labelledby',current.button.id);hush();
  if(LISTS[mode])drawList();else $('hostApps').hidden=true;
  if(mode==='Historique'&&shown)hold(historique,()=>window.wxHistorique.dessiner(historique,host));
  // Le suivi interroge l’agent tant qu’il est affiché, jamais derrière un autre onglet.
  if(mode!=='File'||page!=='Accueil')window.wxTracking?.dock(null);
  else if(!window.wxTracking.docked())$('fcFile').replaceChildren(el('p','',blocked()||'Ouverture du suivi…'));
  window.wxAccess?.pageChanged()
 }
 function tab(key,read=true){
  const t=TABS.find(t=>t.key===key);
  if(!usable(t))return window.wxFeatures.deny();
  // Entrer par Matériel sur un autre poste ne rouvre pas ensuite l’onglet du précédent.
  if(key!=='Materiel')kept=key;else if(!here&&seen!==pc())kept='Resume';
  mode=key;seen=pc();
  const view=key==='Materiel'?'Inventaire':'Accueil';
  if(page!==view)show(view);else{paint();$('main').scrollTop=0}
  if(read)load()
 }
 // Le menu, un raccourci ou une autre vue changent de page : l’onglet suit. Un autre poste
 // s’ouvre sur son résumé, le même poste retrouve l’onglet laissé.
 window.addEventListener('wxPage',({detail})=>{
  const before=here;here=at();
  if(here&&!before&&seen!==pc())kept='Resume';
  if(detail==='Inventaire')mode='Materiel';else if(here)mode=kept;
  if(here)seen=pc();
  paint();
  if(here&&mode==='File')load()
 });
 // Rester sur un onglet en changeant de poste demande la même lecture pour le suivant. Le délai
 // évite une lecture par poste traversé au clavier.
 function load(delay=0){
  clearTimeout(timer);
  if(page!=='Accueil')return;
  const token=generation,key=mode;
  const go=()=>{
   if(token!==generation||key!==mode||page!=='Accueil'||document.querySelector('dialog[open]'))return;
   if(LISTS[key]){if(host&&!blocked()&&!lists[key])fetchList(key)}
   else if(key==='File'&&host&&!blocked())window.wxTracking.dock($('fcFile'),host)
  };
  if(delay)timer=setTimeout(go,delay);else go()
 }
 for(const t of TABS)t.button.onclick=()=>{if(!locked())tab(t.key)};
 $('hostCard').querySelector('[role=tablist]').onkeydown=e=>{
  if(e.altKey||e.ctrlKey||e.metaKey)return;
  const list=TABS.filter(usable).map(t=>t.button),i=list.indexOf(e.target),n=list.length;
  const next={ArrowRight:(i+1)%n,ArrowLeft:(i+n-1)%n,Home:0,End:n-1}[e.key];
  if(i<0||!Number.isInteger(next))return;
  // La flèche déplace, Entrée ou Espace ouvre : parcourir les onglets n’interroge pas le serveur.
  e.preventDefault();list[next].focus()
 };
 const fold=s=>lower(s).normalize('NFD').replace(/\p{M}/gu,'');
 function open(target,name){
  if(target&&!wxSource.selectTarget(target))return false;
  const wanted=fold(name),t=name?TABS.find(t=>[t.key,t.name].some(v=>fold(v)===wanted)):TABS.find(t=>t.key===kept);
  if(!t)return false;
  tab(t.key);return mode===t.key&&at()
 }

 // --- En-tête : identité, faits, actions
 const copyOf=(key,label,value)=>{const b=id('hostId'+key,run(value,'copy',()=>send('Copy',{text:value}),'link'));b.title='Copier '+label;b.setAttribute('aria-label',b.title+' · '+value);return b};
 // Une zone redessinée garde le clavier. Au tout premier dessin, le résumé n’est pas encore chargé.
 const hold=(root,redraw)=>window.wxFicheResume?window.wxFicheResume.hold(root,redraw):redraw();
 function names(){
  const row=[],typed=host?'':pc(),address=/^\d+(\.\d+){3}$|:/.test(typed),short=clean(host?.name)||dns(host?.fqdn).split('.')[0]||(address?typed:typed.split('.')[0]),full=clean(host?host.fqdn:typed.includes('.')&&!address?typed:'').replace(/\.$/,'');
  if(short)row.push(copyOf('Name',address?'l’adresse':'le nom court',short));
  if(full&&lower(full)!==lower(short))row.push(copyOf('Dns','le nom DNS',full));
  if(host){
   const doubt=wxUuid.audit(wxSource.current()).reasons.get(host);
   if(!doubt&&clean(host.uuid))row.push(copyOf('Uuid','l’UUID',clean(host.uuid)));
   else row.push(el('span','tag warn',{missing:'UUID absent',shared:'UUID partagé par plusieurs fiches',invalid:'UUID invalide'}[doubt]||'UUID absent'))
  }
  hold($('hostIds'),()=>$('hostIds').replaceChildren(...row))
 }
 function facts(){
  const w=window.wxInventory?.data()?.tree?.wapt||{},packs=lists.host?.rows,live=fresh();
  const fact=(label,...value)=>{const n=el('span');n.append(el('small','',label),...value);return n};
  // Un compte d’erreurs vient d’une lecture. Sans elle, seul l’état du relevé est connu.
  const errors=packs?packs.filter(r=>word(r.status,'package').tone==='bad').length:Number.isSafeInteger(w.errors_count)?w.errors_count:null;
  const status=stateNode(errors?'ERROR':live?.status,'host');
  if(errors)status.lastChild.data=' '+plural(errors,'erreur');
  $('hostFacts').replaceChildren(...(host?[stateNode(live.reachable,'reach'),fact('Dernier contact',dateNode(live.contact)),fact('Paquets',status),fact('Utilisateur',el('b','',clean(host.user)||'–')),...(window.wxCarnet?.chips('host',host.uuid)||[])]:[]));
  $('hostFacts').hidden=!host
 }
 // L’inventaire relu est plus récent que la ligne du parc : ses valeurs la complètent.
 function fresh(){
  const read=window.wxInventory?.data(),w=read?.tree?.wapt;
  return !host||!w?host:{...host,status:w.host_status||host.status,audit:w.audit_status||host.audit,version:w.wapt_version||host.version,
   reachable:w.reachable??host.reachable,contact:w.last_seen_on||host.contact,inventory:read.at||host.inventory}
 }
 // Sans fiche, le résumé dit la même chose en grand. L’en-tête ne la répète pas.
 const hush=()=>{$('hostStatus').hidden=!$('hostStatus').textContent||!host&&mode==='Resume'&&page==='Accueil'};
 function status(){
  const found=wxSource.findHost(),snapshot=wxSource.current();
  const twins=found.length>1&&found.every(h=>(dns(h.fqdn)||dns(h.name))===dns(pc()));
  const why=host?wxUuid.audit(snapshot).reasons.has(host)?DOUBT:'':!snapshot?'Chargez les données du serveur WAPT pour ouvrir la fiche.':!pc()?'Sélectionnez un poste.':
   twins?'Plusieurs fiches portent ce nom. Départagez-les dans Postes.':found.length?'Plusieurs fiches correspondent au nom. Sélectionnez le nom DNS exact.':'Ce nom est absent du parc visible.';
  $('hostStatus').textContent=why;hush();
  $('hostAct').disabled=!pc();$('fcTicket').disabled=!host;$('hostAct').dataset.why=$('fcTicket').dataset.why=why
 }
 // Un poste absent de WAPT garde les gestes qui n’ont besoin que de son nom.
 const subject=()=>host||(pc()?{name:pc().split('.')[0],fqdn:pc().includes('.')?pc():''}:null);
 $('hostAct').onclick=()=>{const h=subject();if(h&&!locked())window.wxActions.menu($('hostAct'),'host',h,clean(h.name)||clean(h.fqdn))};

 // --- Poste précédent et suivant, dans l’ordre de la liste affichée par Postes si elle le donne.
 const collator=new Intl.Collator('fr',{numeric:true,sensitivity:'base'});
 let order=[],orderOf=null,stood=null;
 function neighbours(){
  const snapshot=wxSource.current(),listed=window.wxPostes?.visible?.();
  if(Array.isArray(listed)&&listed.length)return listed;
  if(orderOf!==snapshot){
   orderOf=snapshot;const label=h=>clean(h.name)||clean(h.fqdn);
   order=(snapshot?.hosts||[]).filter(h=>label(h)&&(!clean(h.fqdn)||!clean(h.name)||dns(h.fqdn).split('.')[0]===dns(h.name).split('.')[0])).sort((a,b)=>collator.compare(label(a),label(b)))
  }
  return order
 }
 // Deux fiches au même nom DNS n’en ouvrent aucune. La place atteinte sert encore à continuer.
 const spot=list=>list.indexOf(host||(stood&&dns(stood.fqdn||stood.name)===dns(pc())?stood:null));
 function place(){
  const list=neighbours(),i=spot(list);
  $('hostPlace').textContent=list.length?(i<0?'–':number(i+1))+' sur '+number(list.length):'';
  for(const [key,off,why] of [['hostPrev',i<=0,i<0?'Ce poste n’est pas dans la liste.':'Premier poste de la liste.'],['hostNext',!list.length||i===list.length-1,'Dernier poste de la liste.']]){
   const b=$(key);b.disabled=off;if(off)b.dataset.why=list.length?why:'Chargez d’abord le parc.';else delete b.dataset.why
  }
 }
 function walk(step){
  const list=neighbours(),i=spot(list),next=list[i<0?(step>0?0:-1):i+step];
  if(!next||locked())return;
  // La cible d’une fiche jumelle ne change pas : la place se recalcule quand même.
  stood=next;wxSource.selectTarget(next);place();notice((clean(next.name)||clean(next.fqdn))+' · '+$('hostPlace').textContent+'.')
 }
 $('hostPrev').onclick=()=>walk(-1);$('hostNext').onclick=()=>walk(1);
 document.addEventListener('keydown',e=>{
  if(!at()||!e.altKey||e.ctrlKey||e.metaKey||e.shiftKey||e.defaultPrevented||!['ArrowUp','ArrowDown'].includes(e.key))return;
  if(e.target.closest?.('select,textarea,[role=menu]')||document.querySelector('dialog[open]')||!$('wxMenu').hidden)return;
  e.preventDefault();walk(e.key==='ArrowDown'?1:-1)
 });

 // --- Paquets, logiciels et Windows Update : une lecture par onglet
 function blocked(){
  if(!wxSource.current())return 'Connectez-vous au serveur WAPT pour lire cet onglet.';
  if(!pc())return 'Sélectionnez un poste.';
  if(!clean(host?.uuid))return 'Sélectionnez une fiche WAPT unique disposant d’un UUID.';
  return wxUuid.audit(wxSource.current()).reasons.has(host)?DOUBT:''
 }
 // Une liste WAPT d’un poste, pour cette fiche ou pour une autre vue. « done » reçoit la liste,
 // ou null avec sa raison. « mine » dit si l’appelant attend encore cette réponse.
 // take : ce que la réponse contient d’exploitable, ou la raison pour laquelle elle ne vaut rien.
 function readWapt(op,h,prompt,take,done,mine){
  const source=wxSource.current(),start=performance.now(),q={op,arg:h.uuid,id:1e9+ ++asked,time:new Date().toLocaleTimeString('fr-FR')};
  const tell=(status,count=0,error='')=>window.dispatchEvent(new CustomEvent('wxQuery',{detail:{...q,status,error,count,ms:Math.round(performance.now()-start)}}));
  const fail=(status,kind,why,read,said=why)=>{tell(status,0,said);done(null,why,{kind,read})};
  const sent=send('Api',{op,arg:h.uuid},{direct:true,prompt,drop(){fail('cancel','drop','Lecture interrompue.',null,'Session modifiée pendant la lecture.')},reply(r,read){
   const data=r.data||{},error=r.ok?clean(data.error):clean(r.error)||'Lecture impossible.';
   if(r.closed===true||data.closed===true){const why=error||'Session interrompue. Reconnectez-vous.';fail('error','drop',why,read);wxSource.expire(r);notice(why,'error');return}
   if(!mine()||wxSource.current()!==source||data.uuid&&data.uuid!==h.uuid)return fail('cancel','other','Le poste ou le relevé a changé pendant la lecture. Recommencez.',read,'Cible modifiée pendant la lecture.');
   if(error)return fail(read.stopping?'cancel':'error',read.stopping?'stop':'error',error,read);
   const {got,count,why}=take(data);
   // Le relevé est bien arrivé, sans rien d’exploitable. L’ancienne liste ne vaut plus.
   if(why)return fail('error','void',why,read);
   tell('ok',count);done({...got,at:Date.now()},'',{kind:'ok',read})
  }});
  if(sent)tell('running');
  return sent
 }
 function readList(kind,h,done,mine=()=>true){
  return readWapt(kind,h,LISTS[kind].wait,data=>{
   let rows=arr(data.packages),warning=clean(data.warning);const total=rows.length;
   if(kind==='software')rows=rows.filter(row=>clean(row?.name));
   if(total&&!rows.length)return {why:'Inventaire logiciel illisible. WAPT n’a fourni aucun nom exploitable.'};
   if(rows.length!==total)warning='Inventaire logiciel partiel. Certaines lignes n’ont aucun nom exploitable.';
   return {got:{rows,warning},count:rows.length}
  },done,mine)
 }
 const readInventory=(h,done,mine=()=>true)=>readWapt('inventory',h,'Lecture de l’inventaire du poste…',data=>data.tree&&Object.keys(data.tree).length
  ?{got:{tree:data.tree,queue:data.queue||null,inventory:data.inventory||null,contact:data.contact||null,warning:clean(data.warning)},count:1}:{why:'Aucun inventaire disponible dans WAPT.'},done,mine);
 function fetchList(kind){
  const why=blocked();
  if(!wxSource.current()){wxSource.hosts(()=>{if(mode===kind)load()});return}
  if(why){notice(why,'warn');return}
  if(locked()||lists[kind]?.pending)return;
  const token=generation,list=lists[kind]={...lists[kind],pending:true},read=$('fcListRead'),held=document.activeElement===read;
  // Un poste ou un relevé remplacé entre-temps ne reçoit pas cette réponse.
  const mine=()=>token===generation&&lists[kind]===list;
  const sent=readList(kind,host,(got,error,{kind:end,read:asked})=>{
   // Avec une autre lecture en cours ou un autre onglet ouvert, le message dit de laquelle il parle.
   const named=text=>!asked.away&&(asked.stopping||reads.size||mode!==kind)?asked.label+' · '+text:text;
   // Grisé le temps de lire, « Relire » a perdu le clavier.
   const back=()=>{if(held&&mode===kind&&read.offsetParent&&!read.disabled&&document.activeElement===document.body)read.focus({preventScroll:true})};
   if(got){
    lists[kind]={...got,query:list.query??''};paint();facts();changed();back();
    notice(named(got.warning||'Lecture terminée · '+plural(got.rows.length,'ligne')+'.'),got.warning?'warn':'ok');return
   }
   if(mine()){
    if(end==='void')lists[kind]={error};else{list.pending=false;list.error=error}
    paint();back()
   }
   if(end==='other')notice('La cible ou le relevé a changé pendant la lecture. Résultat écarté.','warn');
   else if(end!=='drop')notice(end==='void'?error:named(error),end==='stop'?'warn':'error')
  },mine);
  if(!sent){delete lists[kind];return}
  paint()
 }
 // Un tableau par sorte de lecture : chacun garde ses colonnes et son tri.
 const grids=new Map();
 function gridOf(kind){
  if(grids.has(kind))return grids.get(kind);
  const L=LISTS[kind],shown=item=>kind==='host'?word(item.status,'package').text:kind==='updates'?PATCH[window.wxConstats.patch(item.status)][0]:'';
  const day=raw=>{const t=raw?wxFormat.instant(raw)?.time:NaN;return Number.isFinite(t)?t:raw||null};
  const fleet=el('div');fleet.hidden=true;fleet.setAttribute('role','status');
  const grid=window.wxTableau.create({id:'fc-'+kind,label:L.title+' du poste',filter:true,tie:'name',sort:{key:'name',order:1},remember:true,columns:[
   {key:'name',title:'Nom',pinned:true,min:170,extra:kind==='host'?86:10,value:r=>r.name||'Sans nom',cell(r,td){td.title=r.name||'';td.append(el('strong','',r.name||'Sans nom'))}},
   {key:'version',title:L.columns[0],value:r=>r.version},
   {key:'status',title:L.columns[1],value:r=>shown(r)||r.status,shown:r=>shown(r)||r.status,text:r=>r.status,cell(r,td){td.append(kind==='host'?stateNode(r.status,'package'):kind==='updates'?patchNode(r.status):r.status||'–')}},
   {key:'date',title:'Installation',value:r=>day(r.date),text:r=>dateText(r.date),cell(r,td){td.append(r.date?dateNode(r.date):'–')}},
   ...(kind==='host'?[{key:'audit',title:'Audit',value:r=>r.audit&&word(r.audit,'audit').text,shown:r=>r.audit&&word(r.audit,'audit').text,text:r=>r.audit,cell(r,td){td.append(r.audit?stateNode(r.audit,'audit'):'–')}}]:[]),
   ...(kind==='software'?[{key:'package',title:'Paquet WAPT',value:r=>r.package},{key:'normalized',title:'Nom retenu',hidden:true,value:r=>r.normalized},{key:'fleet',title:'Dans le parc',act:true,filter:false,min:112,value:()=>'',cell(r,td){window.wxApplications?.bind(td,r,fleet)}}]:[])
  ],empty:()=>lists[kind]?.rows?.length?'Aucun résultat pour cette recherche.':kind==='software'?'Aucun logiciel communiqué dans le dernier inventaire WAPT.':'Aucune ligne communiquée par WAPT.',
  decorate(r,tr){if(kind==='host'&&r.name)window.wxRepair?.bindPackage(tr,r.name)},
  onView(view){const all=lists[kind]?.rows?.length||0;if(mode===kind)$('hostAppsCount').textContent=number(view.length)+' sur '+plural(all,'ligne')}});
  const made={grid,rows:null,fleet,parts:[grid.tools({count:()=>''}),fleet,grid.root]};grids.set(kind,made);return made
 }
 function results(){
  const {rows=[],query=''}=lists[mode]||{},terms=fold(query).split(/\s+/).filter(Boolean);
  if(!terms.length)return rows;
  return rows.filter(r=>{const all=fold([r.name,r.version,r.status,r.date,r.package,r.normalized,r.audit].filter(Boolean).join(' '));return terms.every(t=>all.includes(t))})
 }
 function drawList(){
  const list=lists[mode]||{},L=LISTS[mode],why=blocked(),read=$('fcListRead'),offline=!wxSource.current();
  $('fcListTitle').textContent=L.title;
  const from=host&&dateText(host[L.from]);
  $('fcListState').textContent=list.pending?'Lecture en cours…':[why||(list.error||''),list.rows?(why||list.error?'La lecture précédente reste affichée · lue':'Lu')+' à '+clock(list.at)+(from?' · '+L.said+' du '+from:''):why||list.error?'':'Pas encore lu.',list.warning||''].filter(Boolean).join(' ');
  read.lastElementChild.textContent=offline?'Connexion WAPT':list.rows?'Relire':'Lire';read.disabled=!!list.pending||!offline&&!!why;
  read.dataset.why=list.pending?'La lecture est en cours.':why;
  $('hostApps').hidden=!list.rows||page!=='Accueil';
  if(!list.rows){$('pkgRows').replaceChildren();return}
  if($('hostSearch').value!==list.query)$('hostSearch').value=list.query;
  $('hostSearch').placeholder=mode==='software'?'Nom, version, éditeur, paquet…':'Nom, version ou état…';
  $('fcPatches')?.remove();if(mode==='updates')$('hostApps').prepend(patches(list));
  const made=gridOf(mode);
  // Le tableau se mesure une fois dans la page.
  if($('pkgRows').firstChild!==made.parts[0])$('pkgRows').replaceChildren(...made.parts);
  // Un autre poste repart sans filtre de colonne. Relire le même, ou revenir sur l’onglet, garde la place, les filtres et le tri.
  if(made.rows!==list.rows){const keep=made.of===generation;made.of=generation;if(!keep){made.fleet.hidden=true;made.fleet.replaceChildren()}made.rows=list.rows;made.query=list.query;made.grid.setData(list.rows,{view:results(),keep,twin:r=>list.rows.find(n=>n.name===r.name&&n.version===r.version)})}
  else if(made.query!==list.query){made.query=list.query;made.grid.setView(results())}
  else made.grid.update()
 }
 // Le même classement que les totaux, avec le code d’origine au survol.
 const PATCH={pending:['En attente','PENDING'],installed:['Installé','OK'],error:['Erreur','ERROR'],discarded:['Écarté','CANCELED'],unknown:['Inconnu','UNKNOWN']};
 function patchNode(raw){
  const [text,code]=PATCH[window.wxConstats.patch(raw)],n=stateNode(code,'package');
  n.lastChild.data=' '+text;n.title=clean(raw)?'Relevé WAPT · '+clean(raw):'État absent du relevé';return n
 }
 // Avant de redémarrer, savoir ce qui attend, ce qui est posé et ce que WAPT ne dit pas.
 function patches(list){
  const n=window.wxConstats.updates(list.rows),known=value=>n.total?number(value):'',boot=window.wxInventory?.data()?.boot,go=run('Préparer un redémarrage','power',()=>show('Reboot'));
  go.dataset.go='Reboot';
  const tiles=box('fc-grid',...[['En attente',n.pending],['Installés',n.installed],['Inconnus',n.unknown],...(n.error?[['En erreur',n.error]]:[]),...(n.discarded?[['Écartés',n.discarded]]:[])].map(([label,value])=>labelled(label,known(value))),
   labelled('Dernier démarrage',boot?dateNode(boot):''),labelled('Redémarrage attendu','Non communiqué par WAPT'));
  return id('fcPatches',box('between',tiles,go))
 }
 const dateText=raw=>raw?date(raw,{relative:false}):'';
 // Relevés WAPT encore à lire pour ce poste. Sans lectures parallèles, la suivante attend la précédente.
 const missing=()=>host&&!blocked()?['Materiel','updates','host'].filter(k=>usable(TABS.find(t=>t.key===k))&&!(k==='Materiel'?window.wxInventory.data():lists[k]?.rows)):[];
 function more(){
  while(rest.length&&!locked()){const k=rest.shift();if(!missing().includes(k))continue;if(k==='Materiel')window.wxInventory.read();else fetchList(k)}
 }
 window.addEventListener('wxReads',()=>{if(rest.length)setTimeout(more)});
 $('fcListRead').onclick=()=>{if(!locked()&&LISTS[mode])fetchList(mode)};
 $('hostSearch').oninput=()=>{if(lists[mode]?.rows){lists[mode].query=$('hostSearch').value;drawList()}};

 // --- Annuaire : le seul objet ordinateur de ce poste, avec le compte choisi dans la ligne d’accès
 const query=id('fcRead',run('Lire Active Directory','rotate',readCard,'gradient')),info=id('fcMessage',el('p'));
 info.setAttribute('role','status');
 const search=id('fcGroupSearch',el('input'));search.placeholder='Filtrer les groupes directs…';search.setAttribute('aria-label',search.placeholder);search.type='search';
 const groupCount=el('h3'),groupList=id('fcGroups',box('')),part=el('small'),values=box('fc-grid'),diff=id('fcDiff',el('div','fc-flag')),placement=box('stack');
 const result=id('fcDirectoryResult',box('fc-result',diff,values,placement,box('between',groupCount,search),groupList,part));
 const computer=id('fcComputer',run('Rechercher le poste dans l’annuaire','tree',()=>studioView.link('prefillComputer',host)));
 annuaire.append(box('between',box('fill',el('h2','','Active Directory'),info),query),result,box('actions',computer));
 function groups(){
  const q=lower(search.value),list=groupRows.filter(v=>lower(v).includes(q));
  groupCount.textContent='Groupes directs · '+number(list.length)+' / '+number(groupRows.length);
  groupList.replaceChildren(...list.map(v=>{const row=el('div','',v);row.dataset.object=JSON.stringify({on:'group',dn:v});return row}));window.wxActions?.rove(groupList);groupList.hidden=!list.length;
  search.hidden=groupRows.length===0;
  part.textContent=!groupRows.length?'Aucun groupe renvoyé ou lecture non autorisée.':ad?.GroupsPartial?'Liste partielle. Vérifiez les droits et les groupes supplémentaires dans l’annuaire.':'Seules les appartenances directes renvoyées par l’annuaire sont affichées.'
 }
 search.oninput=groups;
 function eraseCard(){
  ad=null;groupRows=[];values.replaceChildren();placement.replaceChildren();groupList.replaceChildren();search.value='';diff.textContent='';result.hidden=true
 }
 function canRead(){
  const uuid=lower(host?.uuid),q=dns(pc());
  return !!host&&!!uuid&&!wxSource.isLocal()&&!!q&&q.split('.')[0]===dns(host.name||host.fqdn).split('.')[0]&&
   (!host.fqdn||dns(host.fqdn).split('.')[0]===q.split('.')[0])&&wxSource.current().hosts.filter(h=>lower(h.uuid)===uuid).length===1
 }
 // L’objet ordinateur d’un poste, pour cette fiche ou pour une autre vue. Seul un objet dont le nom
 // DNS est celui de la fiche WAPT est rendu : un homonyme n’est jamais pris pour le poste.
 function readObject(h,target,view,done,mine=()=>true){
  const profile=wxAccess.identity('directory');
  return send('DirectoryCard',{target},{direct:true,view,drop(){done(null,'Lecture interrompue. Recommencez.',{kind:'drop'})},reply(response,read){
   if(!mine()||profile!==wxAccess.identity('directory'))return done(null,'Le poste, le profil ou le relevé a changé pendant la lecture. Résultat écarté.',{kind:'other',read});
   if(!response.ok)return done(null,response.error||'Fiche annuaire indisponible.',{kind:'error',read});
   const data=response.data||{},address=dns(data.DNS),fqdn=dns(h.fqdn);
   if(!address||dns(data.Name)!==target.split('.')[0]||address.split('.')[0]!==dns(data.Name)||
    (target.includes('.')&&target!==address)||(fqdn.includes('.')&&fqdn!==address))
    return done(null,'Le nom DNS de l’objet AD diffère de la fiche WAPT. Vérifiez la cible avant toute intervention.',{kind:'void',read});
   done({...data,at:Date.now()},'',{kind:'ok',read})
  }})
 }
 // « done » reçoit toujours une fin : la raison d’un échec, ou rien. Demandée deux fois, la même lecture répond aux deux.
 function readCard(done=()=>{}){
  if(!canRead()||locked())return done('Lecture impossible pour ce poste.');
  if(request){request.ends.push(done);return}
  const ref=request={generation,target:dns(pc()),uuid:host.uuid,ends:[done]},end=reason=>{for(const fn of ref.ends)fn(reason)};
  info.textContent='Lecture de l’objet ordinateur…';
  const mine=()=>generation===ref.generation&&ref.target===dns(pc())&&ref.uuid===host?.uuid;
  const sent=readObject(host,ref.target,annuaire,(data,reason,{kind,read})=>{
   if(request===ref)request=null;
   // Même poste, autre compte ou session coupée : la ligne d’état ne reste pas sur « Lecture ».
   if(['drop','other'].includes(kind)&&mine())info.textContent=reason;
   if(kind!=='drop')receive(data,reason,kind,read);
   end(reason)
  },mine);
  if(!sent){request=null;end(info.textContent='La lecture n’a pas pu démarrer.')}
 }
 function receive(data,reason,kind,read){
  if(kind==='other'){notice('Fiche Active Directory · '+reason,'warn');return}
  if(!data){
   // La fiche déjà lue reste affichée après une coupure. Un autre objet AD l’efface.
   if(kind==='void'){eraseCard();paint();changed()}
   info.textContent=reason+(ad?' La lecture précédente reste affichée.':'');notice(reason,read.stopping?'warn':'error');return
  }
  const fqdn=dns(host.fqdn);
  search.value='';ad=data;info.textContent='Lu à '+clock(ad.at)+(ad.Partial?' · Lecture partielle':'');
  values.replaceChildren(labelled('Nom DNS',ad.DNS),labelled('Compte ordinateur',ad.Enabled===true?'Activé':ad.Enabled===false?'Désactivé':''),labelled('Système AD',ad.OS),labelled('Modification AD',dateNode(ad.Changed)),
   ...(ad.LapsExpires?[labelled('Windows LAPS · expiration',dateNode(ad.LapsExpires))]:[]),
   ...(ad.LegacyLapsExpires?[labelled('Ancien LAPS · expiration',dateNode(ad.LegacyLapsExpires)),labelled('Ancien LAPS · compte','Non indiqué dans l’annuaire'),labelled('Ancien LAPS · usage','Ancien format, lecture seule')]:[]));
  placement.replaceChildren(labelled('Unité selon WAPT',host.ou),labelled('Objet dans Active Directory',ad.DN));
  // Le même rapprochement que dans le résumé, en une ligne.
  const same=Object.fromEntries(window.wxConstats.list({host,card:ad}).compare.map(c=>[c.key,c.same]));
  const notices=[fqdn.includes('.')?'DNS concordant':'Nom court concordant',same.unit?'Unité concordante':same.unit===false?'Unités différentes à vérifier':'Unité non comparable'];
  if(ad.Enabled===false)notices.push('Compte ordinateur désactivé');
  if(same.system===false)notices.push('Libellés système différents');
  diff.textContent=notices.join('   ·   ');diff.classList.toggle('attention',!same.unit||notices.length>2);
  groupRows=[...new Set((Array.isArray(ad.Groups)?ad.Groups:[]).filter(s=>typeof s==='string'))].sort((a,b)=>a.localeCompare(b,'fr'));
  groups();result.hidden=false;paint();changed();notice('Fiche Active Directory consultée.','ok')
 }

 // --- Utilisateurs
 const wmi=id('fcAgentUsers',run('Lire le relevé WMI','rotate',()=>wxSource.agentUsers(host),'soft'));
 const userInfo=id('fcUserInfo',el('p')),observations=id('fcObservations',box('fc-context'));
 userInfo.setAttribute('role','status');
 wmi.title='Lecture du dernier inventaire de l’agent sur le serveur, sans contact direct avec le poste.';
 utilisateurs.append(box('between',box('fill',el('h2','','Utilisateurs observés'),userInfo),wmi),observations,el('small','','Ces relevés proviennent du serveur WAPT. Leur date ne prouve ni l’heure de connexion ni la présence actuelle de la personne.'));
 function users(){
  observations.replaceChildren();userInfo.className='';
  const current=host,available=wxSource.hostIndex(current)>=0;
  computer.disabled=!available||wxSource.isLocal();
  wmi.disabled=!available||!Array.isArray(current?.relationUsers);
  if(wmi.disabled){userInfo.textContent='Sélectionnez une fiche unique dans le parc actualisé.';return}
  const labels={connected:'Session signalée par WAPT',last:'Dernier compte connu',wmi:'Console Windows · WMI'};
  const grouped=new Map();
  for(const row of current.relationUsers){
   if(!row?.account||!Object.hasOwn(labels,row.source))continue;
   const key=row.login?'ad:'+row.login:'raw:'+lower(row.account);
   if(!grouped.has(key))grouped.set(key,[]);
   grouped.get(key).push(row)
  }
  const live=current.relationUsers.filter(r=>r.source==='connected'),wmiRow=current.relationUsers.find(r=>r.source==='wmi');
  const conflict=wmiRow&&live.length&&live.some(r=>!r.login||r.login!==wmiRow.login);
  if(conflict)userInfo.className='fc-flag attention';
  userInfo.textContent=[grouped.size?plural(grouped.size,'compte observé','comptes observés'):'Aucun compte observé',
   conflict?'WAPT et WMI indiquent des comptes différents':current.agentUsersRead?wmiRow?'Relevé WMI consulté':'Aucun compte dans le relevé WMI':'WMI à la demande'].join(' · ');
  for(const rows of grouped.values()){
   const {login,account}=rows[0],details=box('stack'),links=[];
   for(const r of rows){
    const stamp=clean(r.stamp),value=el('strong');
    value.append((r.account!==account?r.account+' · ':''),stamp?dateNode(stamp):'Date indisponible');
    details.append(labelled(labels[r.source],value))
   }
   if(login){
    links.push(run('Rechercher dans l’annuaire','tree',()=>studioView.link('prefillUser',current,login),'soft'));
    links.push(run('Voir les observations','fleet',()=>studioView.link('observed',current,login)))
   }else details.append(el('small','','Rattachement au domaine non établi.'));
   const block=box('',el('h3','',account),details,box('actions',...links));
   if(login)block.dataset.object=JSON.stringify({on:'account',type:'user',name:account,login,seen:rows.length,find:['prefillUser',login]});
   observations.append(block)
  }
 }
 window.addEventListener('wxAgentUsers',e=>{if(e.detail===host)users()});

 function reset(){
  generation++;request=null;lists={};rest=[];clearTimeout(timer);eraseCard();window.wxTracking?.dock(null);
  const matches=wxSource.findHost();host=matches.length===1?matches[0]:null;
  if(at()){if(mode==='Materiel'&&seen!==pc())kept='Resume';seen=pc()}
  const valid=canRead();query.disabled=!valid;
  info.textContent=valid?'Lecture à la demande du seul objet ordinateur sélectionné.':'Sélectionnez un poste distant nommé, avec une seule fiche WAPT et un UUID unique.';
  names();facts();place();users();paint();
  // wxSource écrit encore sa ligne d’état et ses propres champs après cet appel. Les nôtres les remplacent.
  queueMicrotask(()=>{status();changed()});
  if(at())$('title').textContent=name(page)||modeSet(page).title;
  load(350)
 }
 const name=view=>view==='Accueil'||view==='Inventaire'?clean(host?.name)||dns(host?.fqdn).split('.')[0]||pc():'';
 // Ce qui a été lu pour le poste affiché. null : pas lu. Une liste vide a été lue et ne contient rien.
 const data=()=>({host,live:fresh(),card:ad,packages:lists.host?.rows?lists.host:null,software:lists.software?.rows?lists.software:null,updates:lists.updates?.rows?lists.updates:null,inventory:window.wxInventory?.data()||null});
 window.wxFiche=Object.freeze({
  reset,open,name,data,showUsers:()=>tab('Users'),
  // Les lectures WAPT qui complètent le résumé. L’annuaire garde son compte et son propre bouton.
  missing,complete(){rest=missing();more()},readCard,canRead,readList,readInventory,readObject
 });
 window.addEventListener('wxFiche',()=>{facts();paint();if(rest.length)setTimeout(more)});
 window.addEventListener('wxNotes',facts);
 window.addEventListener('wxFeaturesChanged',()=>{paint();changed()});
 window.addEventListener('wxClear',()=>{kept='Resume';if(mode!=='Materiel')mode='Resume';reset()});
 // Un nouveau relevé efface tout ce qui a été lu pour ce poste. La vue Inventaire a son propre motif.
 window.addEventListener('wxAutoRefresh',e=>{
  if(!e.detail.ready||page!=='Accueil')return;
  const list=Object.keys(lists).filter(k=>lists[k].rows),following=mode==='File'&&window.wxTracking.docked();
  if(!list.length&&!ad&&!following)return;
  e.preventDefault();e.detail.reason=lists[mode]?.rows?'La liste d’un poste est affichée.':following?'Le suivi d’un poste est affiché.':mode==='Annuaire'&&ad?'Une fiche Active Directory est affichée.':'Des lectures de ce poste sont affichées.';
  e.detail.mark=[pc(),ad?.at,...list.map(k=>lists[k].at)].join(' ')
 });
 // La fenêtre de suivi emprunte la vue de l’onglet. Elle la rend en se fermant.
 $('trackDialog').addEventListener('close',()=>{if(mode==='File')load()});
 for(const t of TABS)t.button.type='button';
 reset()
})();
