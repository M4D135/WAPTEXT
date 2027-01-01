;(()=>{
 'use strict';
 // La supervision emprunte le périmètre et les références du tableau de bord.
 // Les relevés, les catégories et les cibles ne sont jamais des préférences.
 const root=$('Supervision'),dash=window.wxDashboard;
 if(!root||!dash)return;
 const box=(cls,...kids)=>{const n=el('div',cls);n.append(...kids);return n};
 const btn=(title,img,fn,cls='outline')=>button(title,img,cls,()=>{if(!locked())fn()});
 const label=(title,node)=>{const n=el('label','field');n.append(el('span','',title),node);return n};
 const select=(title,options,value)=>{
  const n=el('select');n.setAttribute('aria-label',title);
  for(const [key,text] of Object.entries(options))n.add(new Option(text,key));
  n.value=value;return n
 };
 const input=(value,max=64)=>{const n=el('input');n.value=value;n.maxLength=max;n.autocomplete='off';return n};
 const clean=v=>String(v??'').replace(/[\x00-\x1f\x7f]/g,' ').trim();
 const num=v=>v==null?'–':v.toLocaleString('fr-FR',{maximumFractionDigits:2});
 const percentFormat=new Intl.NumberFormat('fr-FR',{style:'percent',maximumFractionDigits:1});
 const pct=(n,total)=>!total?'–':n>0&&n/total<.0005?'< 0,1 %':percentFormat.format(n/total);
 const paint=window.wxPalette,palette=['#245bda','#089385','#8456d6','#dd7516','#c23967','#4669a7','#59952a','#078cbe'];
 // Teinte d’une mesure seule. Un état garde celle qu’il a dans les répartitions.
 const slots={error:4,upgrade:3,online:1,offline:2,auditError:4};
 const types={number:'Chiffre clé',bar:'Barres',ring:'Anneau',column:'Colonnes',line:'Courbe',table:'Tableau'};
 const sizes={compact:'Quart',normal:'Moitié',wide:'Pleine largeur'};
 // Les noms du Tableau de bord. Une mesure garde le même mot d’un écran à l’autre.
 const fieldNames=dash.names,series=window.wxPanorama.mesures;
 const templates={
  overview:['Vue d’ensemble',['total','online','error','upgrade','status','reach','site','agent']],
  coverage:['Implantation',['total','unassigned','stale','undated','site','serviceCode','siteIssue','siteOrigin']],
  action:['Maintenance',['error','upgrade','auditError','offline','audit','age','agent','os']],
  renewal:['Renouvellement et support',['list-support','list-disque','list-memoire','list-age','list-demarrage-30j','list-windowsupdate','list-agent','list-silence']],
  equipment:['Équipement',['total','untagged','model','os','agent','ou']],
  // Un modèle peut donner son périmètre, son titre ou sa forme à un widget.
  security:['Sécurité',['adw-locked','adw-passwordExpiry','adw-accountExpiry','adw-activity','auditError','stale',['audit',{type:'ring'}],['list-support',{type:'bar'}],'list-windowsupdate','conf-errors',['auditError',{title:'Audits en erreur par site',type:'bar',size:'normal',section:'Répartition'}]]],
  units:['Unités d’organisation',['total',['ou',{size:'wide'}],...[['error','en erreur'],['upgrade','à mettre à jour'],['offline','hors ligne'],['stale','sans contact récent']].map(([filter,said])=>['ou',{filter,title:'Unités · postes '+said}]),'siteIssue','conf-site']],
  direction:['Direction',['total','online','error','upgrade',['status',{type:'ring'}],'trend-error',['site',{size:'wide'}],['site',{title:'Sites · postes en erreur',filter:'error'}],'list-support','conf-quality']],
  blank:['Tableau vide',[]]
 };
 const MODELS=['security','units','direction'],canModels=()=>window.wxFeatures?.can('boardModels')!==false;
 // Les listes de création et de réunion utilisent la même sélection de modèles.
 const offered=()=>canModels()?templates:Object.fromEntries(Object.entries(templates).filter(([key])=>!MODELS.includes(key)));
 function templateFor(key){
  const choices=offered();
  if(!Object.hasOwn(choices,key))throw Error('Modèle désactivé ou indisponible.');
  return choices[key]
 }
 // Mesures de l’annuaire du modèle Sécurité. Chacune suit le widget AD de même mesure, relu le plus récemment.
 const DIRECTORY={'adw-locked':'Utilisateurs verrouillés','adw-passwordExpiry':'Échéances de mots de passe','adw-accountExpiry':'Échéances de comptes','adw-activity':'Inactivité AD ≥ 90 j'};
 const defs=window.wxPanorama.definitions;
 // Les listes prêtes de Postes. Leur nom et leur règle viennent du même endroit.
 const canLists=()=>window.wxFeatures?.can('analyses')!==false,GROUPED=['list-support','list-silence'];
 let adBridge={adWidgets:[],probes:[]};
 const canDesk=()=>window.wxFeatures?.can('Annuaire')!==false&&window.wxFeatures?.can('adDesk')!==false;
 const canAdWidgets=()=>canDesk()&&window.wxFeatures?.can('adSupervision')!==false&&window.wxFeatures?.can('ldapSearch')!==false;
 const canProbes=()=>canDesk()&&window.wxFeatures?.can('adProbes')!==false;
 const bridgeItem=metric=>metric.startsWith('adw-')
  ?adBridge.adWidgets.find(x=>x.id===metric)||(Object.hasOwn(DIRECTORY,metric)?adBridge.adWidgets.filter(x=>x.metric===metric.slice(4)).sort((a,b)=>(b.at||0)-(a.at||0))[0]:undefined)
  :metric.startsWith('probe-')?adBridge.probes.find(x=>x.id===metric):null;
 // Écarts à la liste des logiciels attendus et interdits, comparés dans Logiciels et correctifs.
 const GAPS='software-gaps',canGaps=()=>['Applications','fleetSoftware','softwareRules'].every(k=>window.wxFeatures?.can(k)!==false);
 const own=window.wxIndicateurs,canRule=()=>window.wxFeatures?.can('ownRules')!==false;
 const reportId=metric=>/^pin-([1-9]\d{0,8})$/.exec(metric)?.[1];
 function reportLabel(entries,id,custom=''){
  const report=entries.get(id),title=report?.title;
  const extra=custom&&custom!==title&&custom!=='Rapport '+id?custom:'';
  return [title||extra||'Rapport','ID '+id,report?.note,title&&extra].filter(Boolean).join(' · ')
 }
 function available(pins=true){
  const metrics={...fieldNames};
  for(const [id,[title]] of Object.entries(defs))if(id!=='history')metrics[id]=title;
  for(const [id,name] of canLists()?Object.entries(window.wxParc.indicators()):[])metrics[id]='Parc · '+name;
  for(const [id,name] of Object.entries(own.names()))metrics[id]='Conformité · '+name;
  for(const [id,name] of Object.entries(series))metrics['trend-'+id]='Évolution · '+name;
  if(pins&&!demo){
   const entries=window.wxCatalogue.reportEntries();
   for(const {pin} of window.wxPins.supervision()){
    const key='pin-'+pin.id,id=reportId(key);
    metrics[key]='Épinglé · '+(id?reportLabel(entries,id,pin.title):pin.title)
   }
   if(canGaps())metrics[GAPS]='Logiciels · Écarts à la liste';
   if(canAdWidgets()){
    for(const item of adBridge.adWidgets)metrics[item.id]='AD · '+clean(item.title)
   }
   if(canProbes()){
    for(const item of adBridge.probes)metrics[item.id]='Sonde · '+clean(item.title)
   }
  }
  return metrics
 }
 function widget(metric,id,section){
  if(Object.hasOwn(DIRECTORY,metric))return {id,metric,title:DIRECTORY[metric],section:section??'Annuaire',type:'number',size:'compact',filter:'all',limit:6,threshold:null};
  const bridged=bridgeItem(metric);
  if(bridged){
   const type=Object.hasOwn(types,bridged.type)?bridged.type:'bar';
   return {id,metric,title:clean(bridged.title||metric).slice(0,64),
    section:section??(clean(bridged.section).slice(0,40)||(metric.startsWith('adw-')?'Supervision AD':'Sondes d’inventaire')),
    type,size:type==='number'?'compact':'normal',filter:'all',limit:6,
    threshold:Number.isInteger(bridged.threshold)?bridged.threshold:null}
  }
  const kpi=Object.hasOwn(fieldNames,metric)||metric.startsWith('list-')&&!GROUPED.includes(metric);
  if(own.mine(metric))return {id,metric,title:own.title(metric)||'Règle',section:section??'Conformité',type:own.type(metric)||'number',size:'normal',filter:'all',limit:6,threshold:null};
  if(metric===GAPS)return {id,metric,title:'Écarts de logiciels',section:section??'Logiciels',type:'number',size:'compact',filter:'all',limit:6,threshold:null};
  return {id,metric,title:clean(window.wxParc.indicators()[metric]||available(false)[metric]||metric).slice(0,64),section:section??(kpi?'Chiffres clés':'Répartition'),
   type:kpi?'number':metric.startsWith('trend-')?'line':defs[metric]?.[2]||'bar',size:kpi?'compact':'normal',filter:'all',limit:6,threshold:null}
 }
 function preset(type,id){
  const [title,list]=templateFor(type);
  return {id,title,widgets:list.map((entry,i)=>{const [metric,more]=[entry].flat();return {...widget(metric,'w'+(i+1)),...more}}),slides:[]}
 }
 const first=()=>({active:'b1',boards:[preset('overview','b1')]});
 const uid=(prefix,list)=>{let i=1;while(list.some(o=>o.id===prefix+i))i++;return prefix+i};
 const clone=v=>JSON.parse(JSON.stringify(v));
 // Une version antérieure garde les nouvelles mesures et les pages enrichies sans les ouvrir.
 // Seul endroit qui pose ce numéro. Même règle que `check_supervision`.
 const versioned=({version,...d})=>d.boards.some(b=>b.widgets.some(w=>w.rule||w.when||w.package||w.note||own.mine(w.metric)||Object.hasOwn(DIRECTORY,w.metric))||b.slides.some(s=>s.notes||s.items.some(i=>i.kind)))?{...d,version:2}:d;
 // `prior` est la version enregistrée. `shown` retient le tableau consulté quand le support a refusé de
 // l’enregistrer. `apart` signale des tableaux gardés ici alors qu’une autre fenêtre a enregistré les siens.
 let doc=null,prior=null,owner=null,demo=null,busy=null,pending=false,edit=false,visible=false,shown='',apart=false,told='';
 let readings=[],context=null,history=[],future=[];
 const active=()=>doc.boards.find(b=>b.id===doc.active);
 function native(action,args){
  if(busy||locked())return Promise.reject(Error('Une opération est déjà en cours.'));
  return new Promise((resolve,reject)=>{
   busy={action,resolve,reject};
   if(!send(action,args)){busy=null;reject(Error('Commande indisponible.'))}
  })
 }
 // Les indicateurs de l’annuaire se lisent en tâche de fond. Un tableau peut être
 // modifié et enregistré pendant ce temps.
 let metrics=false;
 function readMetrics(args){
  if(locked())return Promise.reject(Error('Une opération est déjà en cours.'));
  return new Promise((resolve,reject)=>{
   metrics=true;
   const context={drop(){metrics=false;resolve(null)},reply(r,asked){
    metrics=false;
    if(r.ok)resolve(r.data||{});else reject(Object.assign(Error(r.error||'Opération interrompue.'),{stopped:asked.stopping}))
   }};
   if(!send('RefreshAdMetrics',args,context)){metrics=false;reject(Error('Commande indisponible.'))}
  })
 }
 function result(reply){
  const request=busy;if(!request||request.action!==reply.action)return;
  busy=null;
  if(reply.ok){notice(reply.data?.path?'Fichier vérifié · '+reply.data.path:'Prêt.','ok');request.resolve(reply.data)}
  else{const error=reply.error||'Opération interrompue.';notice(error,'error');request.reject(Error(error))}
 }
 let autoAD=false,autoTimer;
 function stopAD(){autoAD=false;clearTimeout(autoTimer)}
 function planAD(){
  clearTimeout(autoTimer);
  if(!autoAD)return;
  if(!visible||!owner||demo||!canAdWidgets()||!adBridge.adWidgets.length||window.wxFeatures?.can('auto')===false){stopAD();return}
  autoTimer=setTimeout(()=>{
   if(!autoAD)return;
   if(!visible||demo||!canAdWidgets()){stopAD();return}
   if(document.hidden||pending||busy||locked()||window.wxReads.busy('annuaire')||edit||document.querySelector('dialog[open]')){planAD();return}
   if(adBridge.adWidgets.some(x=>x.expiresAt==null||x.expiresAt*1000<=Date.now()))updateMetrics('widgets');
   else planAD()
  },300000)
 }
 function updateMetrics(family){
  const snap=owner;
  if(!snap||pending||demo)return;
  if(metrics){notice('Les indicateurs de l’annuaire sont déjà en cours de lecture.');return}
  return readMetrics({family,revision:snap.revision}).then(data=>{
   if(!data)return false;
   if(snap!==owner||demo){notice('Indicateurs de l’annuaire · Le relevé a changé pendant la lecture. Relisez-les.','warn');return false}
   loadMetrics(data.supervisionBridge);notice(data.message,'ok');
   // Le détail ouvert se ferme quand le tableau est redessiné. Attendre la fin de sa lecture.
   if(inspector)inspector.addEventListener('close',refresh,{once:true});else refresh();
   return true
  }).catch(err=>{stopAD();if(!inspector)refresh();notice(err.message||'Opération impossible.',err.stopped?'warn':'error');return false}).finally(planAD)
 }
 function fail(e){notice(e.message||'Opération impossible.','error')}
 const remember=board=>{history.push(board);if(history.length>20)history.shift();future=[]};
 // Rend « kept » quand le changement reste dans cette fenêtre et « reloaded » quand il a cédé la place.
 async function commit(next,step='change'){
  const before=doc,snap=owner;next=versioned(next);
  if(pending||!snap)throw Error('Le relevé n’est plus disponible.');
  pending=true;
  try{
   // Des tableaux gardés à part ne remplacent les autres que par « Enregistrer mes tableaux ».
   const local=apart&&step!=='store';
   const data=demo||local?{supervision:next}:await native('SaveSupervision',{previous:prior,supervision:next,revision:snap.revision});
   if(snap!==owner)throw Error('Le relevé a changé.');
   if(data.versionsIssue)notice('Tableau enregistré. Sa version n’a pas pu être gardée. '+data.versionsIssue,'warn');
   if(data.conflict){
    prior=snap.supervision=data.supervision;
    const keep=await collision();
    if(snap!==owner)throw Error('Le relevé a changé.');
    if(!keep){reload(next);return 'reloaded'}
   }
   if(step==='undo'){future.push(before);history.pop()}
   else if(step==='redo'){history.push(before);future.pop()}
   else if(step==='change')remember(before);
   doc=data.conflict?next:data.supervision;apart=local||!!data.conflict;
   if(!demo&&!apart){prior=snap.supervision=doc;shown=''}
   draw();
   return apart?'kept':''
  }finally{pending=false}
 }
 // Rien n’a été écrit. Fermer la fenêtre garde les tableaux affichés, sans rien perdre.
 function collision(){
  return new Promise(resolve=>{
   let keep=true;
   const dialog=el('dialog','sv-modal'),theirs=btn('Recharger','rotate',()=>{keep=false;dialog.close()}),mine=btn('Continuer','ok',()=>dialog.close(),'gradient');
   theirs.id='svTheirs';mine.id='svMine';dialog.setAttribute('aria-label','Tableaux modifiés dans une autre fenêtre');
   dialog.append(box('dialog-content stack',el('h2','','Tableaux modifiés dans une autre fenêtre'),
    el('p','','Votre changement n’est pas enregistré. Les tableaux de l’autre fenêtre sont intacts.'),
    el('p','','Recharger affiche ces tableaux et retire votre changement. « Annuler », dans Personnaliser, le remet.'),
    el('p','','Continuer garde vos tableaux dans cette fenêtre. L’en-tête rappelle qu’ils ne sont pas enregistrés.'),
    box('sv-tools sv-end',theirs,mine)));
   dialog.onclose=()=>{dialog.remove();resolve(keep)};
   document.body.append(dialog);dialog.showModal();mine.focus()
  })
 }
 function reload(mine){
  remember(mine);doc=prior||first();shown='';apart=false;draw();
  notice('Tableaux de l’autre fenêtre affichés. Votre changement n’est pas enregistré.','warn')
 }
 // L’en-tête de toutes les pages rappelle ce qui n’est pas enregistré ici.
 function flag(){
  const go=()=>{show('Supervision');window.wxFraicheur.point(apart?$('sv-apart'):$('sv-board'))};
  window.wxFraicheur.work('supervision',apart?{text:'Les tableaux de Supervision ne sont pas enregistrés.',show:go}:
   shown?{text:'Le tableau affiché dans Supervision n’est pas retenu pour la prochaine session.',show:go}:null)
 }
 function change(fn,done){
  if(pending||!doc)return;
  const next=clone(doc);
  fn(next.boards.find(b=>b.id===next.active),next);
  commit(next).catch(e=>{draw();fail(e)}).finally(()=>done?.())
 }
 const scope=()=>demo||dash.scope();
 const actual=s=>s&&s===owner&&(demo||s===window.wxSource.current());
 function filtered(rows,id,days,now){
  if(id==='total'||id==='all')return rows;
  if(id==='unassigned')return rows.filter(r=>!r.site);
  if(id==='untagged')return rows.filter(r=>!r.version);
  if(id==='auditError')return rows.filter(wxPanorama.auditError);
  return rows.filter(r=>dash.inScope(r,id,days,now))
 }
 function group(rows,key){
  const buckets=new Map();
  for(const r of rows){
   const name=clean(key(r))||'Non renseigné';
   if(!buckets.has(name))buckets.set(name,[]);
   buckets.get(name).push(r.h)
  }
  return [...buckets].map(([label,hosts])=>({label,value:hosts.length,hosts}))
   .sort((a,b)=>b.value-a.value||a.label.localeCompare(b.label,'fr',{numeric:true}))
 }
 function cap(points,n){
  if(points.length<=n)return points;
  const rest=points.slice(n);
  return [...points.slice(0,n),{label:'Autres ('+num(rest.length)+')',value:rest.reduce((v,r)=>v+r.value,0),hosts:rest.flatMap(r=>r.hosts),rest:true}]
 }
 // Ce qu’un widget montre, à l’écran comme dans un fichier : la fin d’une courbe, le début d’un tableau, sinon le reste réuni sur une ligne.
 const brief=(points,w,n)=>w.type==='line'?points.slice(-n):w.raw||w.type==='table'?points.slice(0,n):cap(points,n);
 const partial=(points,w,n)=>(w.type==='table'||w.raw||w.type==='line')&&points.length>n?' · '+n+' sur '+num(points.length):'';
 // Une épingle sans correspondance de poste fiable ne devient jamais une cible.
 function pinData(w,set,scoped){
  const item=window.wxPins.supervision().find(r=>'pin-'+r.pin.id===w.metric);
  if(!item?.data)return {missing:'Rechargez ce widget dans le tableau de bord.'};
  const {pin,data,match,kind}=item;
  let values=data.values;
  const inventory=kind==='hosts';
  if(scoped&&!inventory)return {missing:'Ce rapport porte sur le relevé entier. Retirez les filtres.'};
  if(inventory)values=values.filter((_,i)=>set.has(owner.hosts[i]));
  const hosts=inventory?[...set]:match?.supported?match.hosts:[];
  if(pin.summary||w.type==='number')return {value:match?.supported?hosts.length:values.length,caption:match?.supported?'Postes distincts':'Lignes du rapport',hosts,points:[]};
  const d=window.wxChart.aggregate(data.columns,values,pin.config,{groupOther:false});
  if(d.error)return {missing:d.error};
  const resolve=match?.supported&&kind!=='host'?window.wxPins.categoryResolver(kind,data,owner):()=>[];
  const points=d.points.map(b=>({label:b.label,value:b.y,hosts:resolve(b.rows)}));
  const included=kind==='host'?hosts:[...new Set(points.flatMap(p=>p.hosts))];
  return {value:d.n,caption:clean(pin.config.group)+' · '+num(d.n)+' lignes'+(d.ignored?' · '+num(d.ignored)+' écartées':''),hosts:included,points,raw:true,counts:pin.config.metric==='count'}
 }
 // Ce que le widget valait au relevé précédent : ses postes de la session, sinon le résumé gardé.
 // `why` dit pourquoi il n’y a rien à comparer. Une valeur sans poste vient de sa propre série.
 const POINT={total:'total',online:'online',offline:'offline',error:'error',upgrade:'upgrade',auditError:'auditError',undated:'undated'};
 const others=new Map();
 const PLACE={site:r=>[clean(r.site).toUpperCase(),clean(r.h.siteName)||clean(r.site)],service:r=>[clean(r.h.serviceCode).toUpperCase(),clean(r.h.serviceCode)]};
 function share(rows,hosts,by){
  if(by==='all')return undefined;
  const inside=new Set(hosts),parts=new Map();
  for(const r of rows){const [key,title]=PLACE[by](r),p=parts.get(key)||{title,value:0,total:0};p.total++;if(inside.has(r.h))p.value++;parts.set(key,p)}
  return parts
 }
 // L’annuaire date ses mesures « 30/12/2026 · 08:00 », parfois en UTC. Les rendre comparables au relevé.
 const written=t=>new Date(t).toLocaleString('fr-FR').replace(',','');
 function measured(label){
  const m=/^(\d\d)\/(\d\d)\/(\d{4})\D+(\d\d):(\d\d)(?::\d\d)?( UTC)?/.exec(clean(label));if(!m)return NaN;
  const [,d,mo,y,h,mi]=m.map(Number);return m[6]?Date.UTC(y,mo-1,d,h,mi):new Date(y,mo-1,d,h,mi).getTime()
 }
 function past(w,s,base,by='all'){
  const m=w.metric,ref=window.wxJours?.reference(),c=s.criteria||{};
  if(m.startsWith('trend-'))return base.points.length>1?{value:base.points.at(-2).value,total:null,stamp:base.points.at(-2).label}:{why:'Deux relevés sont nécessaires.'};
  if(m.startsWith('adw-')||m.startsWith('probe-')){
   const list=(bridgeItem(m)?.history||[]).filter(p=>Number.isFinite(p?.value));
   return list.length>1?{value:list.at(-2).value,total:null,at:measured(list.at(-2).label),stamp:clean(list.at(-2).label)}:{why:'Deux mesures sont nécessaires.'}
  }
  const field=Object.hasOwn(fieldNames,m);
  if(!field&&!defs[m]?.[1]){
   // Rapport épinglé, liste prête ou écarts de logiciels : la valeur lue avec le relevé précédent.
   if(s.rows.length!==owner.hosts.length||s.group)return {why:'Filtre de l’écran actif : pas de comparaison.'};
   const id=[m,w.filter,s.days,JSON.stringify(w.when||w.package||'')].join(' '),mark=owner.stamp+' '+(base.from?.time||''),kept=others.get(id);
   if(base.value!==null&&kept?.mark!==mark)others.set(id,{mark,stamp:owner.stamp,value:base.value,total:s.rows.length,prior:kept});
   const prior=others.get(id)?.prior;return prior?{value:prior.value,total:prior.total,stamp:prior.stamp}:{why:'Aucun relevé précédent à comparer.'}
  }
  if(!ref)return {why:'Aucun relevé précédent à comparer.'};
  const now=window.wxJours.current();
  if(now?.partial||now?.stale)return {why:now.partial?'Relevé partiel : pas de comparaison.':'Relevé périmé : pas de comparaison.'};
  if(s.group||c.version||c.status||clean(c.query)||c.scope&&c.scope!=='all')return {why:'Filtre de l’écran actif : pas de comparaison.'};
  if(ref.rows){
   const rows=filtered(c.site?ref.rows.filter(r=>r.site===c.site):ref.rows,w.filter,s.days,ref.at);
   if([m,w.filter].some(key=>!dash.known(key,rows)))return {why:'Donnée absente du relevé précédent.'};
   const hosts=(field?filtered(rows,m,s.days,ref.at):rows).map(r=>r.h);
   return {value:hosts.length,total:rows.length,stamp:ref.stamp,parts:share(rows,hosts,by)}
  }
  const key=m==='stale'&&s.days===30?'stale':POINT[m],R=window.wxResume,site=c.site||null;
  if(!key||w.filter!=='all')return {why:'Le résumé gardé n’a pas cette mesure.'};
  const value=R.value(ref.point,key,site);if(value===null)return {why:'Donnée absente du relevé précédent.'};
  return {value,total:R.value(ref.point,'total',site),stamp:ref.stamp,
   parts:by==='site'?new Map(ref.point.sites.map(([k])=>[k,{value:R.value(ref.point,key,k),total:R.value(ref.point,'total',k)}])):undefined}
 }
 // Variation d’un chiffre clé, avec les deux dates. Null : rien de gardé, donc rien à dire.
 function variation(w){
  if(w.type!=='number'||w.missing||w.value===null||window.wxFeatures?.can('summaries')===false)return null;
  const p=w.past;if(p.why)return window.wxJours?.reference()&&Object.hasOwn(fieldNames,w.metric)?{text:'–',why:p.why}:null;
  if(w.total!==null&&p.total!==null&&Math.abs(w.total-p.total)*5>Math.max(w.total,p.total))return {text:'–',why:'Périmètre différent : '+window.wxFormat.plural(p.total,'poste')+', puis '+num(w.total)+'.'};
  const n=w.value-p.value,J=window.wxJours,from=Number.isFinite(p.at)?written(p.at):p.stamp,to=p.at&&Number.isFinite(w.from.time)?written(w.from.time):owner.stamp,dates=/^\d\d\/\d\d\/\d{4}/.test(from)?'du '+J.short(from)+(demo?' au relevé fictif':' au '+J.short(to)):'depuis '+from;
  return {n,text:n?J.signed(n):'Sans changement',dates,title:'Relevé précédent : '+num(p.value)+'. Relevé affiché : '+num(w.value)+'.',tone:!n||!['error','upgrade','stale','undated','anomaly','auditError','unassigned','untagged'].includes(w.metric)?'':n>0?'bad':'ok'}
 }
 function read(w,s,now){
  const rows=filtered(s.rows,w.filter,s.days,now),m=w.metric;
  const color=({error:'#c13453',upgrade:'#b65d00',online:'#008475',offline:'#7255bd',auditError:'#c13453'})[m]||palette[0];
  const base={...w,color,slot:slots[m]??0,caption:'',value:null,points:[],hosts:[],
   from:{source:demo?'Données fictives':'Relevé WAPT',scope:window.wxFormat.plural(rows.length,'poste'),...(demo?{time:window.wxFormat.instant(owner.stamp)?.time}:{})}};
  const c=s.criteria||{};
  // Le filtre peut garder toutes les fiches du jour et en exclure hier.
  const scoped=rows.length!==owner.hosts.length||w.filter!=='all'||s.group||c.site||c.status||c.version||
   clean(c.query)||(c.scope&&c.scope!=='all');
  if(m.startsWith('adw-')||m.startsWith('probe-')){
   const isAd=m.startsWith('adw-');
   if(demo){
    base.missing='Indisponible en démonstration.'
   }else if(isAd?!canAdWidgets():!canProbes()){
    base.missing=isAd?'Widgets AD désactivés dans les réglages.':'Sondes d’inventaire désactivées dans les réglages.'
   }else{
    const item=bridgeItem(m);
    if(!item||item.at==null||item.value==null){
     base.missing=isAd&&!item&&DIRECTORY[m]?'À créer dans Supervision AD : mesure « '+DIRECTORY[m]+' ». Ouvrez Annuaire → Espace local → Supervision AD, puis relisez-la.':isAd?'Relisez ce widget dans Annuaire → Espace local → Supervision AD.':'Relevez cette sonde dans Annuaire → Espace local → Sondes.'
    }else{
     const expired=Number.isFinite(item.expiresAt)&&now>=item.expiresAt*1000;
     const fresh=expired?'Expiré · à relire':'Valide · '+num(item.ttlMinutes||60)+' min';
     base.color=isAd?'#315ab8':'#087c81';base.slot=isAd?0:1;
     base.expired=expired;
     base.from={source:clean(item.sourceLabel)||(isAd?'Annuaire':'Sonde'),time:item.at*1000,until:item.expiresAt*1000,scope:clean(item.scope)};
     if(w.type==='line'){
      const hist=(item.history||[]).filter(pt=>Number.isFinite(pt?.value))
       .map(pt=>({label:clean(pt.label),value:pt.value,hosts:[]}));
      if(hist.length<2)base.missing='Deux mesures sont nécessaires pour la courbe.';
      else Object.assign(base,{points:hist,raw:true,value:item.value,
       caption:[clean(item.sourceLabel),clean(item.scope),fresh,num(hist.length)+' mesures'].filter(Boolean).join(' · ')})
     }else{
      const pts=(item.rows||[]).filter(pt=>Number.isFinite(pt?.value))
       .map(pt=>({label:clean(pt.label),value:pt.value,hosts:[]}));
      const additive=pts.length>0&&pts.reduce((a,b)=>a+b.value,0)===item.value;
      Object.assign(base,{points:pts,value:item.value,raw:!additive,counts:additive,
       caption:[clean(item.sourceLabel),clean(item.scope),fresh,item.partial?'Lecture partielle':''].filter(Boolean).join(' · ')})
     }
    }
   }
  }
  else if(m===GAPS){
   const seen=demo||!canGaps()?null:window.wxApplications?.gaps();
   if(!seen)base.missing=demo?'Indisponible en démonstration.':canGaps()?'Comparez d’abord la liste dans Logiciels et correctifs.':'Logiciels attendus et interdits désactivés dans les réglages.';
   else if(s.expired)base.missing='Groupe du relevé précédent. Retirez-le ou cochez-le de nouveau.';
   else{
    // Un poste jamais lu reste à part : il n’est compté ni conforme ni en écart.
    const inside=new Set(rows.map(r=>r.h)),points=seen.lines.map(l=>({label:l.name,hosts:l.hosts.filter(h=>inside.has(h))})).map(p=>({...p,value:p.hosts.length}));
    const hosts=[...new Set(points.flatMap(p=>p.hosts))];
    Object.assign(base,{value:hosts.length,hosts,points,raw:true,slot:4,color:'#c13453',caption:(seen.doubt?window.wxFormat.plural(seen.doubt,'nom')+' à vérifier · ':'')+'Postes avec un écart'+(seen.unknown?' · '+window.wxFormat.plural(seen.unknown,'poste inconnu','postes inconnus'):''),from:{source:'Logiciels attendus et interdits',time:seen.time,scope:window.wxFormat.plural(rows.length,'poste')}})
   }
  }
  else if(s.expired)base.missing='Groupe du relevé précédent. Retirez-le ou cochez-le de nouveau.';
  else if([m,w.filter].some(key=>!dash.known(key,s.rows)))base.missing=dash.absent;
  else if(own.mine(m)){
   const {from,...got}=own.read(w,rows,s,{now,demo:!!demo});Object.assign(base,got);
   if(from)base.from={...from,scope:window.wxFormat.plural(rows.length,'poste')}
  }
  else if(m.startsWith('pin-')){
   Object.assign(base,demo?{missing:'Épingle indisponible en démonstration.'}:pinData(w,new Set(rows.map(r=>r.h)),scoped));
   if(!demo){
    const pinned=window.wxPins.supervision().find(p=>'pin-'+p.pin.id===m),stamp=pinned?.data?.stamp;
    if(stamp){
     base.caption+=' · '+clean(stamp);
     base.from={source:pinned.kind==='report'?'Rapport '+pinned.pin.id:window.wxProjection.label(pinned.kind),time:window.wxFormat.instant(stamp)?.time??NaN,scope:base.caption.split(' · ')[0]}
    }
   }
  }
  else if(m.startsWith('trend-')){
   const metric=m.slice(6),releves=owner.insights?.history||[],kept=releves.filter(t=>Number.isFinite(t.time)&&Number.isFinite(t[metric]));
   // Une réponse partielle fait baisser la courbe sans que le parc ait changé. Son point le dit.
   const points=kept.map(t=>({label:new Date(t.time).toLocaleString('fr-FR')+(t.partial?' · partiel':''),value:t[metric],hosts:[]})),part=kept.filter(t=>t.partial).length;
   if(scoped||points.length<2)base.missing=scoped?'L’historique porte sur le parc entier.':releves.length&&!points.length?dash.absent:'Deux relevés sont nécessaires.';
   else Object.assign(base,{points,raw:true,value:points.at(-1).value,caption:num(points.length)+' relevés de la session'+(part?' · '+num(part)+(part>1?' partiels':' partiel'):'')+(kept.at(-1)===releves.at(-1)?'':' · absent du dernier'),from:{source:'Relevés de la session',scope:'parc entier'}})
  }else if(Object.hasOwn(fieldNames,m)||defs[m]?.[1]){
   const count=Object.hasOwn(fieldNames,m);
   const subset=count?filtered(rows,m,s.days,now):rows;
   const by=count?defs.site[1]:defs[m][1];
   base.value=subset.length;base.hosts=subset.map(r=>r.h);
   base.points=group(subset,by);
   if(count&&w.type==='number')base.denominator=m==='total'?s.snapshot.hosts.length:rows.length;
   base.caption=count&&m!=='total'?pct(subset.length,rows.length)+' du périmètre':num(subset.length)+' postes';
   if(m==='stale')base.caption+=' · plus de '+s.days+' j';
   if(count&&w.type!=='number')base.caption+=' · par site'
  }else if(m.startsWith('list-')){
   const got=demo?{missing:'Indisponible en démonstration.'}:!canLists()?{missing:'Analyses du parc désactivées dans les réglages.'}:window.wxParc.indicator(m,rows.map(r=>r.h));
   if(got.missing)Object.assign(base,{missing:got.missing,need:got.need});
   else{
    // La part d’un site dans les silencieux ne dit rien de ce site : son effectif s’affiche, sans pourcentage.
    const {value,points,hosts,denominator,note,from}=got;Object.assign(base,{value,points,hosts},m==='list-silence'?{raw:true,counts:true}:{},w.type==='number'&&denominator!==undefined?{denominator}:{});
    if(from)base.from=from;
    base.caption=got.caption||[note,pct(value,rows.length)+' du périmètre',w.type!=='number'&&'par site'].filter(Boolean).join(' · ')
   }
  }else base.missing='Source de widget manquante.';
  if(w.filter!=='all')base.caption=[dash.scopes[w.filter],base.caption].filter(Boolean).join(' · ');
  const S=window.wxSeuilsWidgets,by=S.ruleOf(w).by,hosted=base.value!==null&&(Object.hasOwn(fieldNames,m)||!!defs[m]?.[1]||base.hosts.length>0||m.startsWith('list-')||own.mine(m));
  // L’effectif d’une épingle ou d’une mesure d’annuaire n’est pas celui du parc.
  base.total=hosted&&!m.startsWith('pin-')?rows.length:m.startsWith('trend-')?owner.hosts.length:null;
  base.past=base.value===null?{why:'Donnée absente.'}:past(w,s,base,by);
  base.verdict=S.judge(w,{value:base.value,total:base.total,parts:hosted&&!base.missing?share(rows,base.hosts,by):undefined},base.past);
  base.alert=base.verdict.alert;
  if(base.alert){base.color='#bd2545';base.slot=4}
  if(w.threshold!==null){
   base.caption+=' · seuil '+base.verdict.text+(base.alert?' atteint':base.verdict.known?'':' · '+base.verdict.why);
   const limit=by==='all'?base.verdict.lines[0]?.limit:null;
   if(w.type==='line'&&limit!==null&&limit!==undefined)base.mark={value:limit,text:'Seuil '+num(limit)}
  }
  if(base.missing)base.caption=base.missing;
  // Le centre d’un anneau représente le total. Un historique, une mesure
  // ou un extrait du rapport ne permettent pas cette lecture.
  if(base.type==='ring'&&base.raw&&(!base.counts||base.points.length>w.limit)){
   base.type='bar';
   base.caption=(base.counts?'Barres · catégories partielles':'Barres · valeurs indépendantes')+' · '+base.caption
  }
  base.rows=base.points.map(({label,value})=>({label,value}));
  return base
 }
 function reportWidget(w){
  const {id,title,section,type,value,caption,color,rows,limit,metric,slot,mark}=w,from=w.from||{};
  // `info` et `places` servent au contrôle, à la page de fin et à la version anonyme. Ils ne sortent pas.
  return {id,title,section,type,value,caption,color,rows,limit,metric,slot,raw:!!w.raw,...(mark?{mark}:{}),places:Object.hasOwn(fieldNames,metric)||metric.startsWith('list-'),
   info:{alert:!!w.alert,threshold:w.threshold,expired:!!w.expired,source:from.source,scope:from.scope,time:Number.isFinite(from.time)?window.wxFormat.date(from.time,{relative:false}):'',reread:/^(adw|probe)-/.test(metric)}}
 }
 // Le fichier reçoit les teintes et les formes affichées. Il ne les choisit pas.
 function exported({metric,slot,info,places,...w}){
  if(!paint.distinct())return w;
  return {...w,color:paint.hex(slot),...(w.type==='ring'?{marks:brief(w.rows,w,w.limit||6).map((r,i)=>paint.slot(metric,r.label,i))}:{})}
 }
 // Le texte cherché peut être un nom. Un fichier exporté dit qu’une recherche filtre, pas laquelle.
 function reportData(s){
  return {title:active().title,source:demo?'Démonstration · données fictives':'Inventaire WAPT',
   date:clean(s.snapshot.stamp)||'Date non communiquée',context:[dash.line(s,true),clean(s.snapshot.warning)].filter(Boolean).join(' · ')}
 }
 // Une légende par graphique. Le repère utilise les angles déjà calculés
 // ou les points existants, sans mesurer la page ni redessiner le tracé.
 function linkLegend(chart,legend,needle,marks){
  const rows=legend.children;
  let active=null;
  function highlight(row){
   if(active===row)return;
   active?.classList.remove('sv-hot');
   marks[active?.dataset.point]?.classList.remove('sv-hot');
   active=row;
   row?.classList.add('sv-hot');
   marks[row?.dataset.point]?.classList.add('sv-hot');
   if(needle){
    needle.hidden=!row?.dataset.angle;
    if(!needle.hidden)needle.style.transform='rotate('+row.dataset.angle+'deg)'
   }
  }
  function entry(target){
   const point=target?.closest?.('[data-point]');
   return point&&chart.contains(point)?rows[point.dataset.point]:null
  }
  legend.setAttribute('role','group');
  legend.setAttribute('aria-label','Légende · parcourir avec les flèches');
  chart.onpointerover=e=>highlight(entry(e.target)||entry(document.activeElement));
  chart.onpointerleave=()=>highlight(entry(document.activeElement));
  legend.addEventListener('focusin',e=>highlight(entry(e.target)));
  legend.addEventListener('focusout',e=>highlight(entry(e.relatedTarget)));
  legend.onkeydown=e=>{
   if(e.altKey||e.ctrlKey||e.metaKey||e.shiftKey)return;
   const i=Number(e.target.dataset.point),n=rows.length;
   const j={ArrowDown:(i+1)%n,ArrowRight:(i+1)%n,ArrowUp:(i+n-1)%n,ArrowLeft:(i+n-1)%n,Home:0,End:n-1}[e.key];
   if(!Number.isInteger(j))return;
   e.preventDefault();rows[j].focus()
  }
 }
 // Les cartes et la projection partagent le rendu. Le mode statique ne
 // contient ni bouton, ni référence de poste, ni action de rafraîchissement.
 function render(w,onPick,showShares=false){
  const view=box('sv-chart');view.dataset.type=w.type;const main=paint.color(w.slot||0,w.color);view.style.setProperty('--tone',main);
  if(showShares)view.classList.add('sv-live');
  const title=el('small','sv-caption',w.caption);title.title=w.caption;
  const number=()=>el('strong','sv-number',num(w.value));
  if(w.type==='number'||!w.rows.length){
   view.classList.add('sv-key');view.append(number(),title);
   if(showShares&&w.denominator){
    const meter=box('sv-dial',icon(({total:'fleet',online:'wave',upgrade:'download',stale:'history',offline:'monitor'})[w.metric]||'alert'));
    meter.style.setProperty('--share',100*w.value/w.denominator+'%');
    meter.setAttribute('aria-hidden','true');
    meter.title=num(w.value)+' sur '+num(w.denominator)+(w.metric==='total'?' dans le parc':' dans le périmètre');
    view.append(meter)
   }
   return view
  }
  const points=w.points||w.rows,n=w.limit||6,display=brief(points,w,n);
  const chart=box('sv-plot'),amount=Math.max(...display.map(p=>Math.abs(p.value)),1);
  const useRing=w.type==='ring'&&display.every(p=>p.value>=0)&&display.some(p=>p.value>0);
  const legends=box('sv-legend'),marks=[],angles=[];
  const linked=showShares&&!edit&&(useRing||w.type==='line'||!!onPick);
  // Les couleurs des états restent stables même si leur ordre change.
  const states=['status','audit','reach'].includes(w.metric),slot=i=>paint.slot(w.metric,display[i].label,i);
  const usual=i=>states?'':palette[slot(i)%8],tone=i=>paint.color(slot(i),usual(i));
  let needle;
  if(useRing){
   const sum=display.reduce((v,r)=>v+r.value,0);
   let pos=0;
   const arcs=display.map(({value},i)=>{
    const start=pos;pos+=100*value/sum;
    if(linked&&value>0)angles[i]=(start+pos)*1.8;
    return tone(i)+' '+start+'% '+pos+'%'
   });
   const ring=box('sv-ring',box('sv-center',number()));
   pos=0;
   for(const [i,{value}] of display.entries()){
    const part=100*value/sum,turn=(pos+part/2)*Math.PI/50;pos+=part;
    if(part<5)continue;
    const m=paint.mark(slot(i));m.classList.add('sv-stamp');m.style.left=50+43.75*Math.sin(turn)+'%';m.style.top=50-43.75*Math.cos(turn)+'%';ring.append(m)
   }
   if(linked){
    needle=box('sv-needle');needle.hidden=true;needle.setAttribute('aria-hidden','true');ring.append(needle)
   }
   ring.style.background='conic-gradient('+arcs.join(',')+')';chart.append(ring)
  }
  if(w.type==='line'){
   const svg=(tag,a)=>{const n=document.createElementNS('http://www.w3.org/2000/svg',tag);for(const [k,v] of Object.entries(a))n.setAttribute(k,v);return n};
   const g=svg('svg',{viewBox:'0 0 480 118',preserveAspectRatio:'none','aria-hidden':'true'});
   const low=Math.min(0,...display.map(p=>p.value)),high=Math.max(1,...display.map(p=>p.value),w.mark?.value||0);
   const path=display.map((p,i)=>[6+i*468/Math.max(1,display.length-1),108-100*(p.value-low)/(high-low)]);
   g.append(svg('polyline',{points:path.join(' '),fill:'none',stroke:main,'stroke-width':3}));
   for(const [i,[cx,cy]] of path.entries()){
    const circle=svg('circle',{cx,cy,r:4,fill:main}),tip=svg('title',{});
    if(linked){circle.dataset.point=i;marks.push(circle)}
    tip.textContent=display[i].label+' · '+num(display[i].value);circle.append(tip);g.append(circle)
   }
   chart.append(g);
   if(w.mark){
    const y=108-100*(w.mark.value-low)/(high-low),tag=el('span','sv-limit',w.mark.text);
    g.append(svg('line',{x1:0,x2:480,y1:y,y2:y,class:'sv-dash','vector-effect':'non-scaling-stroke'}));tag.style.top=67*y/118+'%';chart.append(tag)
   }
  }
  for(const [i,p] of display.entries()){
   const interactive=!!onPick&&p.hosts?.length;
   const row=el(interactive?'button':'div','sv-entry');
   if(interactive)row.onclick=e=>{e.stopPropagation();onPick(p.hosts,p.label,p.rest)};
   // Un site ou une unité garde ici les gestes de son clic droit. « Autres » en réunit plusieurs.
   if(interactive&&!p.rest&&['site','rawSite','ou'].includes(w.metric))row.dataset.category=JSON.stringify([w.metric,p.label]);
   row.title=p.label+' · '+num(p.value);
   row.style.setProperty('--bar',useRing||w.type==='column'?tone(i):main);
   row.style.setProperty('--amount',Math.min(100,100*Math.abs(p.value)/amount)+'%');
   const value=el('b','',num(p.value));
   // Les répartitions d’inventaire seules sont additives. Jamais de part
   // calculée sur une série temporelle ou un rapport WAPT.
   if(showShares&&!w.raw&&w.value>0&&['ring','bar','table'].includes(w.type)){
    const share=pct(p.value,w.value);
    value.append(el('small','sv-share',share));row.title+=' · '+share
   }
   if(linked){
    row.dataset.point=i;
    if(angles[i]!=null)row.dataset.angle=angles[i];
    if(!interactive){row.tabIndex=i===0?0:-1;row.setAttribute('role','group')}
    row.setAttribute('aria-label',row.title+(interactive?' · Ouvrir dans Postes':''))
   }
   // La même infobulle que sur le Tableau de bord. Une projection garde le titre simple.
   if(linked||interactive){
    const lines=row.title.split(' · '),said=[p.label,lines.slice(p.label.split(' · ').length).join(' · '),interactive&&'Clic ou Entrée : ouvrir dans Postes'].filter(Boolean);
    row.removeAttribute('title');window.wxBulle.hint(row,()=>said);if(marks[i])window.wxBulle.hint(marks[i],()=>said)
   }
   const swatch=el('i'),text=el('span','',p.label);
   if(useRing)paint.dress(swatch,slot(i),usual(i));else if(w.type==='column')text.prepend(paint.mark(slot(i)));
   row.append(swatch,text,value);legends.append(row)
  }
  if(linked)linkLegend(chart,legends,needle,marks);
  title.textContent+=partial(points,w,n);
  chart.append(legends);view.append(chart,title);return view
 }
 // Dans une fenêtre, Tab tourne en rond. À la fermeture, le clavier revient sur le bouton d’origine, même redessiné.
 function hold(dialog){
  const from=document.activeElement,wid=from?.closest?.('[data-wid]')?.dataset.wid,id=from?.id,said=n=>n.getAttribute('aria-label')||n.textContent;
  dialog.addEventListener('keydown',e=>{
   if(e.key!=='Tab'||e.altKey||e.ctrlKey)return;
   const all=[...dialog.querySelectorAll('button,input,select,textarea,a[href],[tabindex]')].filter(n=>!n.disabled&&n.tabIndex>=0&&n.getClientRects().length),end=e.shiftKey?all[0]:all.at(-1);
   if(all.length&&(document.activeElement===end||!dialog.contains(document.activeElement))){e.preventDefault();(e.shiftKey?all.at(-1):all[0]).focus()}
  });
  dialog.addEventListener('close',()=>setTimeout(()=>{
   if(!visible||document.querySelector('dialog[open]')||document.activeElement!==document.body)return;
   const card=wid&&stage.querySelector('[data-wid="'+CSS.escape(wid)+'"]');
   const to=from?.isConnected?from:id?$(id):card&&([...card.querySelectorAll('button')].find(n=>said(n)===said(from))||card.querySelector('button'));
   to?.focus({preventScroll:true})
  }),{once:true})
 }
 function modal(title,content,submit,accept='Enregistrer'){
  const dialog=el('dialog','sv-modal'),form=el('form','dialog-content stack'),error=el('p','sv-error');
  dialog.setAttribute('aria-label',title);form.append(el('h2','',title),...content);
  const cancel=btn('Annuler','',()=>dialog.close(),'link');cancel.type='button';
  const ok=button(accept,'','gradient');ok.type='submit';error.setAttribute('role','alert');
  form.append(error,box('sv-tools sv-end',cancel,ok));
  form.onsubmit=async e=>{
   e.preventDefault();if(locked()||pending)return;
   try{ok.disabled=true;await submit();dialog.close()}
   catch(err){error.textContent=err.message;ok.disabled=false}
  };
  dialog.oncancel=e=>{if(locked())e.preventDefault()};
  dialog.onclose=()=>dialog.remove();dialog.append(form);hold(dialog);document.body.append(dialog);dialog.showModal();return dialog
 }
 const privacy=()=>el('small','',demo?'Démonstration temporaire. La fermeture efface les modifications.':
  window.wxPortableSave?'Titres et disposition sont enregistrés dans le fichier portable. N’indiquez aucun secret.':'Disposition enregistrée pour le compte actif. Les résultats restent en mémoire.');
 const required=n=>{if(!n.value.trim())throw Error('Indiquez un titre.');return n.value.trim()};
 function manage(op){
  const b=active(),add=op==='new',copy=op==='copy',remove=op==='delete',rename=op==='rename';
  const name=input(copy?('Copie de '+b.title).slice(0,48):add?'':b.title,48);
  const presetList=select('Modèle',Object.fromEntries(Object.entries(offered()).map(([k,v])=>[k,v[0]])),'overview');
  const controls=remove?[el('p','','Supprimer « '+b.title+' » et sa présentation ?')]:[label('Titre du tableau',name)];
  if(add){
   const hint=el('small','');
   presetList.onchange=()=>{hint.textContent=preset(presetList.value,'b').widgets.map(w=>w.title).join(' · ')||'Choisissez les indicateurs après la création.'};
   presetList.onchange();
   if(canModels()){
    const ready=box('sv-tools sv-models',el('span','','Créer tout de suite'));ready.setAttribute('role','group');ready.setAttribute('aria-label','Tableaux tout prêts');
    for(const key of MODELS){const b=btn(templates[key][0],'plus',()=>{dialog.close();model(key).catch(fail)},'outline');b.type='button';b.dataset.model=key;ready.append(b)}
    controls.unshift(ready)
   }
   controls.push(label('Modèle',presetList),hint)
  }
  controls.push(privacy());
  const dialog=modal(({new:'Nouveau tableau',copy:'Dupliquer le tableau',rename:'Renommer le tableau',delete:'Supprimer le tableau'})[op],controls,()=>{
   const next=clone(doc);
   if(remove){
    next.boards=next.boards.filter(t=>t.id!==b.id);next.active=next.boards[0].id
   }else{
    const title=required(name);
    if(next.boards.some(v=>(!rename||v.id!==b.id)&&v.title.toLocaleLowerCase()===title.toLocaleLowerCase()))throw Error('Ce titre est déjà utilisé.');
    if(rename)next.boards.find(t=>t.id===b.id).title=title;
    else{
     const id=uid('b',next.boards);
     const item=add?preset(presetList.value,id):{...clone(b),id};
     item.title=title;next.active=id;next.boards.push(item)
    }
   }
   return commit(next)
  },remove?'Supprimer':add?'Créer':'Enregistrer')
 }
 // Un tableau tout prêt en un clic. Un titre déjà pris reçoit un numéro.
 async function model(key){
  const next=clone(doc),title=templateFor(key)[0],taken=new Set(next.boards.map(b=>b.title.toLocaleLowerCase()));
  if(next.boards.length>=8)throw Error('Huit tableaux au plus. Supprimez-en un d’abord.');
  let name=title;for(let i=2;taken.has(name.toLocaleLowerCase());i++)name=title+' '+i;
  const id=uid('b',next.boards);next.boards.push({...preset(key,id),title:name});next.active=id;return commit(next)
 }
 // `after` : la copie se range après son original, dans la même section.
 function put(config,old,after){
  const next=clone(doc),list=next.boards.find(b=>b.id===next.active).widgets,at=old?list.findIndex(o=>o.id===old.id):list.length;
  if(at<0)throw Error('Ce widget n’est plus dans le tableau.');
  if(!old&&list.length>=40)throw Error('Quarante widgets au plus par tableau.');
  // Modifier un widget ou ses conditions garde sa note.
  if(old?.note&&!config.note)config={...config,note:old.note};
  const from=after?list.findIndex(o=>o.id===after):-1;
  if(from>=0)list.splice(from+1,0,config);else list[at]=config;return commit(next)
 }
 function editRule(old){
  if(!canRule()){window.wxFeatures.deny();return}
  own.assistant({ui:{modal,label,select,input,box,render,privacy},old,id:old?.id||uid('w',active().widgets),rows:scope().rows,whole:owner.hosts.length,
   read:config=>read(config,scope(),Date.now()),save:config=>put(config,old)})
 }
 function variant(w){
  if(!canModels()){window.wxFeatures.deny();return}
  const list=active().widgets,taken=new Set(list.map(o=>o.title)),base=w.title.replace(/ · variante(?: \d+)?$/,'');
  let title='';for(let i=1;!title||taken.has(title);i++){const end=' · variante'+(i>1?' '+i:'');title=base.slice(0,64-end.length).replace(/[\uD800-\uDBFF]$/,'')+end}
  editWidget(null,{...clone(w),id:uid('w',list),title},w.id)
 }
 function editWidget(old,seed,after){
  const current=active(),sources=available(),w=old||seed||widget('total',uid('w',current.widgets));
  if(w.metric==='rule')sources.rule='Règle composée';
  if(!Object.hasOwn(sources,w.metric))sources[w.metric]=DIRECTORY[w.metric]?'AD · '+DIRECTORY[w.metric]:'Source manquante'+(reportId(w.metric)?' · ID '+reportId(w.metric):'');
  const metric=select('Indicateur',sources,w.metric),title=input(w.title),section=input(w.section,40);
  const type=select('Représentation',types,w.type),size=select('Largeur',sizes,w.size);
  const filter=select('Périmètre du widget',dash.scopes,w.filter);
  const limit=input(w.limit),threshold=input(w.threshold??'');
  limit.type=threshold.type='number';limit.min=1;limit.max=20;limit.required=true;
  threshold.min=0;threshold.max=10000000;threshold.placeholder='Sans alerte';
  const datalist=el('datalist');datalist.id='sv-sections';
  for(const name of new Set(current.widgets.map(r=>r.section).filter(Boolean)))datalist.append(new Option(name,name));
  section.setAttribute('list',datalist.id);
  // La règle vit avec le seuil. « Un nombre », pour tout le widget, reste écrit comme avant.
  const S=window.wxSeuilsWidgets,rule=S.ruleOf(w),kind=select('Type de seuil',S.KINDS,rule.kind),by=select('Seuil calculé pour',S.BY,rule.by),formula=el('small','sv-formula'),advanced=S.can();
  formula.setAttribute('role','status');
  // Le paquet attendu se nomme ici. Ses installations se lisent ensuite, depuis la carte.
  const want=w.package||{name:'',version:'',exact:false},pack=input(want.name,255),version=input(want.version,80),exact=el('input'),strict=el('label','check'),known=el('datalist');
  exact.type='checkbox';exact.checked=want.exact;strict.append(exact,' Exactement cette version');known.id='sv-packages';for(const name of own.packages())known.append(new Option(name,name));
  pack.setAttribute('list',known.id);pack.placeholder='Nom exact du paquet';version.placeholder='Toute version';
  const packed=box('sv-fields sv-want',label('Paquet attendu',pack),label('Version minimale',version),strict,known);
  const conditions=btn('Modifier les conditions','settings',()=>{const kept=configuration();if(seed){notice('Enregistrez d’abord la copie, puis modifiez ses conditions.','info');return}dialog.close();editRule(kept)},'link');conditions.type='button';conditions.id='svRuleEdit';
  const preview=box('sv-frame sv-preview'),lack=el('p','sv-lack');lack.setAttribute('role','status');
  function configuration(){
   return {id:w.id,metric:metric.value,title:title.value.trim(),section:section.value.trim(),type:type.value,size:size.value,filter:filter.value,limit:+limit.value,threshold:threshold.value===''?null:+threshold.value,
    ...(threshold.value!==''&&(kind.value!=='count'||by.value!=='all')?{rule:{kind:kind.value,by:by.value}}:{}),
    ...(metric.value==='rule'?{when:w.when}:metric.value==='conf-package'?{package:{name:pack.value.trim(),version:version.value.trim(),exact:exact.checked}}:{})}
  }
  function update(){
   const config=configuration();
   config.limit=Math.max(1,Math.min(20,Math.floor(config.limit)||6));
   packed.hidden=metric.value!=='conf-package';conditions.hidden=metric.value!=='rule'||!canRule();
   threshold.max=S.MAX[kind.value];threshold.min=kind.value==='count'?0:1;
   const got=read(config,scope(),Date.now()),v=got.verdict;
   formula.textContent=config.threshold===null?'':'Alerte : '+title.value.trim()+' '+v.text+'. '+(v.known?v.lines.filter(l=>l.known).slice(0,3).map(l=>(l.group?l.group+' : ':'')+S.said(l)).join(' ; ')+(v.lines.length>3?' ; et '+(v.lines.length-3)+' autres.':'.'):v.why||got.missing||'');
   preview.replaceChildren(render(got));
   // Ce qui manque se dit avant le clic, à côté du bouton, et sur le champ lui-même.
   const lacks=[],shape=type.value!=='number',bad=(n,wrong,text)=>{n.setAttribute('aria-invalid',String(wrong));if(wrong)lacks.push(text)};
   bad(title,!title.value.trim(),'le titre');
   bad(pack,metric.value==='conf-package'&&!pack.value.trim(),'le nom du paquet');
   bad(limit,!limit.checkValidity(),'le nombre de catégories, de 1 à 20');
   bad(threshold,!threshold.checkValidity(),'un seuil entre '+num(threshold.min)+' et '+num(threshold.max));
   const told=[];
   if(shape&&limit.checkValidity())told.push(limit.value==='1'?'1 catégorie visible, le reste dans « Autres ».':limit.value+' catégories visibles au plus, le reste dans « Autres ».');
   if(threshold.value===''&&threshold.checkValidity())told.push('Aucun seuil, donc aucune alerte.');
   lack.textContent=[...lacks.length?['Il manque ou il faut corriger : '+lacks.join(', ')+'.']:[],...told].join(' ');
   lack.toggleAttribute('data-lack',!!lacks.length)
  }
  metric.onchange=()=>{
   const pin=window.wxPins.supervision().find(p=>'pin-'+p.pin.id===metric.value)?.pin;
   const defaults=widget(metric.value,w.id);
   // Le libellé de session accompagne le choix. Le titre reste celui de l’épingle, modifiable.
   title.value=pin?('Épinglé · '+pin.title).slice(0,64).replace(/[\uD800-\uDBFF]$/,''):defaults.title;size.value=defaults.size;
   type.value=pin?(pin.summary?'number':pin.config.type==='pie'?'ring':pin.config.type):defaults.type;
   if(!old&&!seed){
    section.value=defaults.section;
    if(bridgeItem(metric.value))threshold.value=defaults.threshold??''
   }
   update()
  };
  for(const n of [title,type,filter,limit,threshold,kind,by,pack,version,exact])n.oninput=update;
  update();
  const fields=box('sv-fields',label('Titre du widget',title),label('Section',section),label('Représentation',type),label('Largeur',size),
   label('Périmètre du widget',filter),label('Catégories visibles',limit),label('Alerte à partir de',threshold),...(advanced||w.rule?[label('Type de seuil',kind),label('Seuil calculé pour',by)]:[]));
  const content=[label('Indicateur',metric),conditions,datalist,fields,packed,formula,lack,preview,privacy()];
  const info=el('small');info.id='svReportsInfo';info.setAttribute('role','status');
  const status=()=>window.wxReports?.status?.()||'Les rapports épinglés figurent dans la liste des indicateurs.';
  if(!demo){
   const load=btn('Rapports du serveur','rotate',()=>window.wxReports.load());
   const pin=btn('Épingler depuis le tableau de bord','external',()=>{
    dialog.close();show('Parc');$('pinAdd').click()
   },'link');
   load.type=pin.type='button';load.id='svReportsLoad';pin.id='svReportsPin';
   pin.title='Quitter ce formulaire sans enregistrer et ouvrir le catalogue du tableau de bord.';
   info.textContent=status();
   content.splice(1,0,box('sv-tools',load,pin,info))
  }
  const dialog=modal(old?'Modifier le widget':seed?'Dupliquer avec variante':'Ajouter un widget',content,()=>{
   required(title);const config=configuration();
   if(config.package){
    if(!/^[a-z0-9][a-z0-9_.+-]*$/i.test(config.package.name))throw Error('Indiquez le nom exact d’un seul paquet WAPT.');
    const {errors}=window.wxConformite.check({name:'Paquet attendu',packages:[config.package]});if(errors.length)throw Error(errors[0])
   }
   return put(config,old,after)
  });
  if(seed)filter.focus();
  if(demo)return;
  const updateReports=()=>{
   if(!dialog.open)return;
   const names=available();
   for(const opt of metric.options)if(names[opt.value])opt.textContent=names[opt.value];
   info.textContent=status()
  };
  window.addEventListener('wxReportsChanged',updateReports);
  dialog.addEventListener('close',()=>window.removeEventListener('wxReportsChanged',updateReports),{once:true})
 }
 // Une ligne libre sous le titre. Elle vit avec la composition et ne rejoint ni l’impression ni les exports de chiffres.
 const canNote=()=>window.wxFeatures?.can('widgetNotes')!==false,noted=(id,text)=>board=>{const w=board.widgets.find(o=>o.id===id);if(text)w.note=text;else delete w.note};
 function note(w){
  const text=input(w.note||'',160),left=el('small');left.setAttribute('role','status');
  text.oninput=()=>{left.textContent=text.value.length+' / 160 caractères. Affichée sous le titre, absente des exports.'};text.oninput();
  modal('Note · '+w.title,[label('Note',text),left,privacy()],()=>{
   const said=text.value.trim();if(!said)throw Error('Écrivez une note, ou fermez avec « Annuler ».');
   const next=clone(doc);noted(w.id,said)(next.boards.find(b=>b.id===next.active));return commit(next)
  })
 }
 function removeWidget(w){
  const n=active().slides.filter(s=>s.items.some(i=>i.id===w.id)).length;
  modal('Retirer le widget',[el('p','','Retirer « '+w.title+' » du tableau'+(n?' et de '+n+' diapo(s)':'')+' ?')],()=>{
   const next=clone(doc),b=next.boards.find(o=>o.id===next.active);
   b.widgets=b.widgets.filter(o=>o.id!==w.id);
   for(const s of b.slides)s.items=s.items.filter(i=>i.id!==w.id);
   return commit(next)
  },'Retirer')
 }
 function move(id,to){
  if(id===to)return;
  change(board=>{
   const list=board.widgets,from=list.findIndex(w=>w.id===id),at=list.findIndex(w=>w.id===to);
   const item=list[from];item.section=list[at].section;
   list.splice(from,1);list.splice(at,0,item)
  })
 }
 // Une composition quittée sans enregistrement reste en mémoire, jamais dans le profil ni dans un export.
 const drafts=new Map();
 // `plan` : pages préparées par la réunion. Ses ajouts ne sont pas des widgets du tableau et ne s’enregistrent pas.
 function present(plan){
  const b=active(),kept=drafts.get(b.id);
  if(plan||!kept||window.wxFeatures?.can('boardVersions')===false){compose(null,plan);return}
  const d=window.wxVersions.draft(kept,b,kept.snap===owner?kept.stamp:null);
  if(!d){drafts.delete(b.id);compose();return}
  const dialog=el('dialog','sv-modal'),go=(fn,forget)=>()=>{if(forget)drafts.delete(b.id);dialog.close();fn?.()};
  const again=btn('Reprendre le brouillon','play',go(()=>compose(kept.board.slides)),'gradient'),drop=btn('Abandonner le brouillon','close',go(compose,true));
  again.disabled=!!d.refused;if(d.refused)again.dataset.why=d.refused;
  dialog.setAttribute('aria-label','Brouillon de présentation');
  dialog.append(box('dialog-content stack',el('h2','','Brouillon de présentation'),el('p','','Une composition de « '+b.title+' » n’est pas enregistrée. Relevé du brouillon : '+d.stamp+'. '+window.wxFormat.plural(kept.board.slides.length,'diapo')+'.'),
   ...(d.refused?[el('p','sv-error','Reprise impossible. '+d.refused)]:[]),box('sv-tools sv-end',btn('Annuler','',()=>dialog.close(),'link'),drop,again)));
  dialog.onclose=()=>dialog.remove();document.body.append(dialog);dialog.showModal();(d.refused?drop:again).focus()
 }
 function compose(resume=null,plan=null){
  // Composer et projeter montrent le tableau fini. « Personnaliser » revient tel quel à la fermeture.
  const held=edit;
  if(held){edit=false;draw()}
  const snap=owner,b=active(),extra=new Set((plan?.extra||[]).map(w=>w.id)),data={...context,...(plan?.context?{context:plan.context+' · '+context.context}:{}),widgets:[...readings.map(reportWidget).map(w=>plan?.note?.(w)||w),...plan?.extra||[]]},on=k=>window.wxFeatures?.can(k)!==false,s=scope();
  const check=()=>{if(!actual(snap)||active().id!==b.id)throw Error('Le relevé a changé. Rouvrez la présentation.')};
  // Les postes du périmètre affiché, par leur rang : la carte ne reçoit aucun nom.
  const rank=new Map(owner.hosts.map((h,i)=>[h,i])),selected=s.rows.map(r=>rank.get(r.h)).filter(i=>i!==undefined);
  wxPresentation.open({...data,slides:clone(plan?.slides||b.slides),resume,posts:s.rows.length,readAt:demo?Date.now():window.wxFormat.instant(snap.stamp)?.time??NaN,
   can:{pages:on('slidePages'),check:on('slideCheck'),files:on('slideFiles'),anon:on('slideAnon')},
   clean:text=>window.wxPartage.unnamed(text,snap.hosts),
   figure:!on('Terrain')||!on('map')?null:()=>new Promise((resolve,reject)=>{
    if(demo)throw Error('Carte indisponible en démonstration.');check();
    if(!send('Studio',{module:'Terrain',revision:snap.revision,selected,form:{op:'figure'}},{quiet:true,direct:true,drop:()=>reject(Error('Préparation de la carte interrompue.')),reply:r=>r.ok?resolve(r.data?.figure):reject(Error(r.error||'Carte indisponible.'))}))reject(Error('Carte indisponible pendant une autre opération.'))
   }),
   reread:ids=>reread(ids,snap,b),
   onDraft:slides=>{if(plan||demo&&!owner)return;if(slides)drafts.set(b.id,{board:{...clone(b),slides},stamp:context?.date||data.date,snap});else drafts.delete(b.id)},
   onSave:async slides=>{
   check();const next=clone(doc);
   slides=slides.map(s=>({...s,items:s.items.filter(i=>!extra.has(i.id))})).filter((s,i)=>s.items.length||!plan||!slides[i].items.length&&!plan.blank.includes(s.title));
   next.boards.find(t=>t.id===b.id).slides=slides;
   const end=await commit(next);
   if(!end)drafts.delete(b.id);
   if(end==='reloaded')throw Error('Tableaux rechargés. Cette composition n’est pas enregistrée.');
   return demo?'Composition conservée pour cette démonstration.':end?'Composition conservée dans cette fenêtre. Elle n’est pas enregistrée.':'Présentation enregistrée.'
  },onExport:async(format,slides,{warning='',single=false,sections=false,charts=false,anonymous=false,map=null}={})=>{
   check();
   const ids=new Set(slides.flatMap(s=>s.items.map(i=>i.id)));
   const widgets=data.widgets.filter(w=>ids.has(w.id));
   if(!on('slideCheck')&&widgets.some(w=>w.value===null))throw Error('Une source est indisponible. Rechargez le widget ou retirez-le des diapositives.');
   return write(format,{...data,widgets,slides,...(map?{map}:{}),...(warning?{warning}:{}),...(sections?{sections}:{}),...(charts?{charts}:{})},{snap,single,anonymous})
  },onClose:()=>{if(held&&owner===snap){edit=true;draw()}$(vue==='board'?'sv-present':'lnPresent')?.focus()}})
 }
 // Seul passage vers un fichier : limite de taille, version anonyme et son aperçu, puis Rust.
 async function write(format,report,{snap,single=false,anonymous=false}){
  let letters=null;
  if(anonymous){
   const p=window.wxPartage.prepare(report,snap.hosts);
   if(!await window.wxPartage.preview(p,!!demo))throw Error('Export annulé. Aucun fichier écrit.');
   if(snap!==owner)throw Error('Le relevé a changé. Aucun fichier écrit.');
   ({report,letters}=p)
  }
  report={...report,widgets:report.widgets.map(exported),...(paint.distinct()?{palette:paint.drawn()}:{})};
  if(new TextEncoder().encode(JSON.stringify(report)).length>6*1024*1024)throw Error('Plus de 6 Mio de données. Réduisez le périmètre.');
  const receipt=await native('ExportPresentation',{format,revision:snap.revision,demo:!!demo,report,...(single?{single}:{}),...(letters?{letters}:{})});
  return 'Fichier vérifié · '+receipt.path+' · '+num(receipt.bytes)+' octets'
 }
 // Un widget relu garde sa place. Le résultat de chacun se lit dans le panneau.
 async function reread(ids,snap,b){
  const wanted=b.widgets.filter(w=>ids.includes(w.id)),lines=[];
  for(const [family,start] of [['widgets','adw-'],['probes','probe-']]){
   if(!wanted.some(w=>w.metric.startsWith(start)))continue;
   if(metrics)throw Error('Les indicateurs de l’annuaire sont déjà en cours de lecture.');
   try{const got=await readMetrics({family,revision:snap.revision});if(got&&snap===owner)loadMetrics(got.supervisionBridge)}catch(e){lines.push(e.message)}
   if(snap!==owner)throw Error('Le relevé a changé. Rouvrez la présentation.')
  }
  const s=scope(),widgets=wanted.map(w=>read(w,s,Date.now()));draw();
  return {widgets:widgets.map(reportWidget),lines:[...lines,...widgets.map(w=>w.title+' : '+(w.value===null?'toujours indisponible. '+w.caption:w.expired?'toujours expiré.':'relu, '+num(w.value)+'.'))]}
 }
 const boards=window.wxTableaux.create({board:active,boards:()=>doc.boards,demo:()=>!!demo,context:()=>context,native,
  read:b=>{const s=scope(),now=Date.now();return b.widgets.map(w=>read(w,s,now))},
  known:()=>new Set([...Object.keys(available()),...doc.boards.flatMap(b=>b.widgets.map(w=>w.metric)),
   ...(canRule()?['rule']:[]),...(canAdWidgets()?Object.keys(DIRECTORY):[])]),
  word:(k,v)=>k==='type'?types[v]:k==='size'?sizes[v]:k==='filter'?dash.scopes[v]:k==='metric'?available(false)[v]||available()[v]||'indicateur retiré':v,
  restore:(id,board)=>{const next=clone(doc);next.boards=next.boards.map(b=>b.id===id?clone(board):b);return commit(next)},
  exportBoard:(format,anonymous)=>{
   const snap=owner,own=readings.map(w=>({...reportWidget(w),from:{date:Number.isFinite(w.from?.time)?window.wxFormat.date(w.from.time,{relative:false}):'',source:w.from?.source||'',scope:w.from?.scope||''}}));
   if(!own.length)throw Error('Ajoutez d’abord un widget.');
   return write(format,{...context,widgets:own},{snap,anonymous})
  }});
 // Les critères de l’écran, le filtre du widget, sa mesure et la catégorie ouverte s’écrivent
 // ensemble. Un groupe coché, un rapport ou « Autres » n’a pas d’écriture.
 function criterion(w,category,rest){
  const s=scope(),count=Object.hasOwn(fieldNames,w.metric);
  if(w.metric.startsWith('list-')){
   // Un site ou une échéance s’ajoute à la recherche de la liste. Sans écriture exacte, le groupe exact s’ouvre.
   const list=window.wxParc.of(w.metric.slice(5));if(s.group||rest||GROUPED.includes(w.metric))return null;
   return list&&[s.criteria,{scope:w.filter,days:s.days},{recherche:list.query},category!==undefined&&{site:category}].filter(Boolean)
  }
  if(s.group||rest||!count&&!defs[w.metric])return null;
  return [s.criteria,{scope:w.filter,days:s.days},count&&{scope:w.metric==='total'?'all':w.metric,days:s.days},
   category!==undefined&&{[count?'site':w.metric]:category}].filter(Boolean)
 }
 // Impression : les chiffres affichés, sans recalcul. Un indicateur sans donnée garde « – » et sa raison.
 function printed(w,half){
  const share=!w.raw&&w.value>0,n=w.limit||6,points=half?brief(w.points,w,n):w.points;
  return {title:half?w.title:'',half,note:half?w.caption+partial(w.points,w,n):'',empty:'Aucune valeur.',
   columns:[w.type==='line'?'Date':Object.hasOwn(fieldNames,w.metric)?'Site':'Libellé',{title:w.raw?'Valeur':'Nombre',type:'number'},...(share?[{title:'Part',type:'number'}]:[])],
   rows:points.map(p=>[p.label,p.value,...(share?[pct(p.value,w.value)]:[])])}
 }
 const sheet=(title,more)=>({kind:'Supervision',title,scope:context.source+' · '+context.context,stamp:owner.stamp,...more});
 const printer=window.wxImpression.source('Supervision',()=>{
  if(!owner||!context)return null;
  if(vue!=='board'){const p=vues.get(vue).print?.();return p?.sections?.length?sheet(p.title,{scope:context.source+' · '+window.wxFormat.plural(owner.hosts.length,'poste')+' · parc entier',...p}):null}
  if(!readings.length)return null;
  // Même ordre qu’à l’écran, une section après l’autre.
  const order=[...new Set(readings.map(w=>w.section))],list=[...readings].sort((a,b)=>order.indexOf(a.section)-order.indexOf(b.section)),simple=w=>w.type==='number'||!w.points.length;
  return sheet(context.title,{totals:list.filter(simple).map(w=>[w.title,w.value,w.caption]),
   sections:list.filter(w=>!simple(w)).map(w=>printed(w,true))})
 });
 function drill(hosts,title,filter=null){
  if(!hosts.length||demo||!actual(owner)||locked())return;
  window.wxCriteres.ouvrir(filter,hosts,'Supervision · '+title)
 }
 // Le détail et le graphique se réfèrent au même relevé. La recherche locale
 // réduit uniquement les lignes de lecture, sans recalculer la distribution.
 let inspector=null;
 function inspect(w){
  if(!visible||demo||edit||!actual(owner)||!readings.includes(w))return;
  const dlg=el('dialog','sv-modal sv-inspector'),panel=box('dialog-content stack');
  inspector=dlg;dlg.setAttribute('aria-label',w.title);
  const close=button('Fermer','close','soft',()=>dlg.close());
  const pick=(hosts,name,rest)=>{
   if(locked()||!dlg.open||!readings.includes(w)||!actual(owner))return;
   dlg.close();drill(hosts,w.title+' · '+name,criterion(w,name,rest))
  };
  const copy=btn('Imprimer','print',()=>wxImpression.open(sheet(w.title,{totals:[['Total',w.value,w.caption]],sections:[printed(w)]})),'outline wx-print');
  const heading=box('sv-head',el('h2','',w.title),box('sv-tools',copy,close));
  const scopeText=el('small','sv-scope',[context.source,context.date,context.context].join(' · '));
  const visual=box('sv-frame',render(w,pick,true)),about=window.wxFeatures?.can('definitions')!==false&&(w.about||window.wxDefinitions.compte(w.metric));
  panel.append(heading,scopeText,visual);if(about)scopeText.after(el('small','sv-about','Compté : '+about));
  if(w.points.length){
   const bySite=Object.hasOwn(fieldNames,w.metric),dated=w.type==='line',title=bySite?'Détail par site':'Toutes les valeurs';
   const count=v=>v===null||v===undefined?'–':num(v);
   panel.append(el('h3','',title),window.wxTableau.list({label:title,rows:w.points,search:bySite?'Rechercher un site':'Rechercher une valeur',columns:[
    {key:'label',title:dated?'Date':bySite?'Site':'Libellé',pinned:true,value:p=>dated?w.points.indexOf(p):p.label,text:p=>p.label,cell(p,td){
     if(!p.hosts?.length){td.textContent=td.title=p.label;return}
     const b=el('button','link',p.label);b.type='button';b.title='Ouvrir dans Postes · '+p.label;b.tabIndex=-1;td.append(b)
    }},
    {key:'value',title:w.raw?'Valeur':'Nombre',type:'number',value:p=>p.value,cell(p,td){td.textContent=count(p.value)}},
    ...(!w.raw&&w.value>0?[{key:'share',title:'Part',type:'number',value:p=>p.value,text:p=>pct(p.value,w.value),shown:p=>pct(p.value,w.value)}]:[])
   ],open:p=>{if(p.hosts?.length)pick(p.hosts,p.label)}}).root)
  }
  dlg.onkeydown=e=>{if(e.key==='Escape'&&!e.isComposing){e.preventDefault();e.stopPropagation();dlg.close()}};
  dlg.onclose=()=>{if(inspector===dlg)inspector=null;dlg.remove()};
  dlg.append(panel);hold(dlg);document.body.append(dlg);dlg.showModal()
 }
 // Les autres vues de Supervision. Chacune porte sur le parc entier et se dessine dans `panel`.
 const vues=new Map(),bands=[()=>window.wxSeuilsWidgets.band()],tabs=box('sv-vues'),panel=box('sv-vue'),news=box('sv-news');
 let vue='board';
 tabs.setAttribute('role','group');tabs.setAttribute('aria-label','Vues de Supervision');
 const canVue=id=>vues.has(id)&&window.wxFeatures?.can(vues.get(id).feature)!==false;
 function go(id){
  vue=canVue(id)?id:'board';edit=false;draw();
  tabs.querySelector('[data-vue="'+vue+'"]')?.focus({preventScroll:true})
 }
 function drawTabs(){
  if(vue!=='board'&&!canVue(vue))vue='board';
  const list=[['board',{title:'Tableau',icon:'fleet'}],...[...vues].filter(([id])=>canVue(id))];tabs.hidden=list.length<2;
  const at=tabs.contains(document.activeElement)&&document.activeElement.dataset.vue;
  tabs.replaceChildren(...list.map(([id,v])=>{const b=btn(v.title,v.icon,()=>go(id),'link');b.type='button';b.dataset.vue=id;b.setAttribute('aria-pressed',String(id===vue));return b}));
  // Une réponse redessine la vue : le bouton consulté au clavier garde le focus.
  if(at)tabs.querySelector('[data-vue="'+at+'"]')?.focus({preventScroll:true})
 }
 const stage=box('sv-list'),controls=box('sv-head'),summary=box('sv-summary'),filterBody=box('sv-filter-body');
 const filters=el('details','sv-filters'),filterLabel=el('summary');
 const reset=btn('Effacer les filtres','close',()=>dash.wipe(reset),'link');
 const auto=$('autoLabel'),positions=[dash.groupBar,dash.filters,auto].map(n=>{
  const slot=document.createComment('Emplacement du filtre partagé');n.before(slot);return [n,slot]
 });
 const links=box('sv-tools',btn('Tableau de bord','fleet',()=>show('Parc'),'link'),reset);
 filters.append(filterLabel,filterBody,links);
 // Les tableaux gardés à part attendent un choix explicite, sans gêner la lecture.
 const aside=box('sv-apart note warning',el('span','','Une autre fenêtre a enregistré ses tableaux. Ceux affichés ici ne le sont pas.'),
  btn('Enregistrer mes tableaux','ok',()=>commit(doc,'store').then(end=>{if(!end)notice('Vos tableaux sont enregistrés.','ok')},fail)),
  btn('Recharger','rotate',()=>reload(doc),'link'));
 aside.id='sv-apart';aside.hidden=true;aside.children[1].id='sv-store';aside.children[2].id='sv-reload';
 aside.children[1].title='Remplacer les tableaux enregistrés par ceux de cette fenêtre';aside.children[2].title='Afficher les tableaux enregistrés par l’autre fenêtre';
 const fresh=window.wxFraicheur.badge('svFresh');
 const ready=box('sv-stack',tabs,controls,aside,news,summary,filters,stage,panel),welcome=box('card');
 const reloadHosts=()=>wxSource.hosts(()=>{},true);
 const action=(title,fn,cls='outline')=>btn(title,'',fn,cls);
 async function illustrate(){
  try{
   const data=await native('SupervisionDemo',{});
   if(dash.scope().snapshot||!visible)return;
   const snapshot={...data,revision:0,stamp:new Date().toLocaleString('fr-FR')};
   demo={snapshot,rows:data.hosts.map(dash.normalize),criteria:{},days:window.wxSeuils.contact};window.wxJours?.demo(snapshot,demo.rows);refreshView()
  }catch(e){fail(e)}
 }
 const meeting=btn('Préparer la réunion','copy',()=>{vue='reunion';window.wxSource.hosts(()=>{})},'outline');meeting.type='button';meeting.dataset.vue='reunion';
 welcome.append(window.wxVide({title:'Aucun relevé chargé pour l’instant',
  text:'Retrouvez vos indicateurs et préparez une présentation à partir du même relevé.',
  actions:[window.wxVide.load(),meeting,{label:'Essayer la démonstration',image:'play',run:illustrate}],
  note:'La démonstration utilise 2 844 postes fictifs et conserve les modifications en mémoire uniquement.'}));
 root.append(welcome,ready);
 const hideDialog=()=>{boards.closeWall();window.wxPresentation?.close();document.querySelectorAll('dialog.sv-modal').forEach(n=>n.close())};
 function clear(){
  stopAD();hideDialog();if(demo)window.wxJours?.demo(null);owner=doc=prior=demo=context=null;vue='board';shown='';apart=false;readings=[];history=[];future=[];edit=false;flag();
  delete stage.dataset.board;
  stage.replaceChildren();controls.replaceChildren();summary.replaceChildren();ready.hidden=true;welcome.hidden=false;
  filterLabel.textContent='Filtres'
 }
 function refreshView(){
  const {snapshot}=scope();
  if(!snapshot){clear();return}
  if(snapshot!==owner){
   // Un relevé rapporte la version enregistrée. Il n’efface pas les tableaux gardés à part.
   const mine=apart&&owner.server===snapshot.server&&owner.user===snapshot.user?{doc,history,future}:null;
   hideDialog();owner=snapshot;prior=snapshot.supervision??null;
   doc=prior||first();history=[];future=[];edit=apart=false;
   if(mine&&JSON.stringify(mine.doc)!==JSON.stringify(prior)){({doc,history,future}=mine);apart=true}
   else if(!demo&&doc.boards.some(b=>b.id===shown))doc={...doc,active:shown};
   flag()
  }
  if(visible)draw()
 }
 let drag=null;
 // Au-delà d’une douzaine, une carte se dessine quand elle approche de l’écran. Une carte déjà vue reste dessinée.
 const EAGER=12,drawn=new Set(),later=new Map(),watcher=window.IntersectionObserver&&new IntersectionObserver(list=>{
  for(const e of list)if(e.isIntersecting){watcher.unobserve(e.target);const run=later.get(e.target);later.delete(e.target);run?.()}
 },{rootMargin:'300px'});
 // Chercher et trier pendant la modification change ce qui se voit, jamais la composition.
 let find='',sorting='board';
 const SORTS={board:'Ordre du tableau',title:'Titre',alert:'Alertes d’abord',missing:'Sources indisponibles d’abord'};
 function sift(){
  const fold=s=>s.normalize('NFD').replace(/\p{M}/gu,'').toLowerCase(),wanted=fold(find),names=available(),free=!find&&sorting==='board',by=new Map(readings.map((w,i)=>[w.id,{w,i}]));
  let seen=0;
  for(const grid of stage.querySelectorAll('.sv-grid')){
   const cards=[...grid.children].map(n=>({n,...by.get(n.dataset.wid)}));
   cards.sort((a,b)=>(sorting==='title'?a.w.title.localeCompare(b.w.title,'fr'):sorting==='alert'?Number(!!b.w.alert)-Number(!!a.w.alert):sorting==='missing'?Number(!!b.w.missing)-Number(!!a.w.missing):0)||a.i-b.i);
   let shown=0;
   for(const {n,w} of cards){
    n.hidden=!!find&&!fold([w.title,w.section,names[w.metric]].filter(Boolean).join(' ')).includes(wanted);shown+=!n.hidden;grid.append(n);
    n.draggable=free;
    for(const b of n.querySelectorAll('[data-move]')){b.disabled=!free||b.dataset.move==='end';b.dataset.why=free?'Ce widget est déjà au bout.':'Effacez la recherche et le tri pour déplacer un widget.'}
   }
   grid.hidden=grid.previousElementSibling.hidden=!shown;seen+=shown
  }
  const said=controls.querySelector('.sv-sift [role=status]');
  if(said)said.textContent=free?'':num(seen)+' sur '+num(readings.length)+'. La composition ne change pas.'
 }
 function sifter(){
  const field=input(find,64),order=select('Trier les widgets',SORTS,sorting),said=el('small');field.id='sv-find';field.type='search';field.placeholder='Rechercher un widget…';field.setAttribute('aria-label','Rechercher un widget du tableau');
  order.id='sv-order';said.setAttribute('role','status');field.oninput=()=>{find=field.value.trim();sift()};order.onchange=()=>{sorting=order.value;sift()};
  const bar=box('sv-tools sv-sub sv-sift',field,order,said);bar.setAttribute('role','search');return bar
 }
 // Changer de tableau : la liste, les pastilles et Ctrl + 1 à 8 passent ici.
 function openBoard(id,back='sv-board'){
  const focused=[back,'sv-board'].includes(document.activeElement?.id);
  // Le pont rend la page inerte pendant l’enregistrement.
  if(pending||!doc||id===doc.active)return;
  const next={...clone(doc),active:id},before=doc;
  commit(next).then(()=>{shown=''},e=>{
   if(doc!==before){fail(e);return}
   // Consulter un autre tableau reste possible si le support refuse l’écriture.
   if(!demo)shown=next.active;
   doc=next;draw();notice('Tableau affiché pour cette session. '+e.message,'warn')
  }).finally(()=>{
   if(focused&&visible&&document.activeElement===document.body)($(back)||$('sv-board'))?.focus({preventScroll:true})
  })
 }
 let cursor=0;
 function nextAlert(){
  const cards=stage.querySelectorAll('[data-alert=true]:not([hidden])');
  if(!cards.length){notice('Aucun seuil atteint dans ce tableau.','info');return}
  const n=cards[cursor++%cards.length];n.focus({preventScroll:true});n.scrollIntoView({block:'center'})
 }
 document.addEventListener('keydown',e=>{
  if(!visible||!owner||e.repeat||e.shiftKey||e.isComposing||document.querySelector('dialog[open]')||window.wxFeatures?.can('boardKeys')===false)return;
  // Le rang de la touche, pas son caractère : sur un clavier français, les chiffres sont en majuscule.
  const rank=/^(?:Digit|Numpad)([1-8])$/.exec(e.code)?.[1];
  if(rank&&(e.ctrlKey||e.metaKey)&&!e.altKey){
   e.preventDefault();if(locked())return;const b=doc.boards[rank-1];
   if(!b){notice('Il n’y a pas de tableau '+rank+'.','info');return}
   if(vue!=='board')go('board');openBoard(b.id)
  }else if(e.altKey&&!e.ctrlKey&&!e.metaKey&&e.key.toLowerCase()==='a'&&!e.target.closest?.('input,textarea,select')){
   e.preventDefault();if(vue!=='board')go('board');nextAlert()
  }
 });
 function card(w,list,index,reports){
  const head=box('sv-title',el('h3','',w.title)),body=box('sv-frame');
  const n=box('sv-card',head,body);n.dataset.wid=w.id;n.dataset.width=w.size;
  head.firstChild.title=w.title;
  n.setAttribute('role','group');n.setAttribute('aria-label',w.title);
  const id=reportId(w.metric);
  if(id&&reports){
   const caption=el('small','sv-report',reportLabel(reports,id));
   caption.title=caption.textContent;head.after(caption)
  }
  if(w.alert){n.dataset.alert='true';n.tabIndex=-1;const said=el('small','sv-alarm','Seuil atteint · '+[w.verdict.text,window.wxSeuilsWidgets.names(w.verdict)].filter(Boolean).join(' · '));said.title=w.verdict.on.map(l=>(l.group?l.group+' : ':'')+window.wxSeuilsWidgets.said(l)).join('\n');head.after(said)}
  if(w.expired&&!w.missing){head.after(el('small','sv-stale','Validité dépassée · '+(w.metric.startsWith('adw-')?'relire les widgets AD':'recalculer les sondes')))}
  const link=!demo&&!edit&&w.hosts.length;
  // Le nombre d’inconnus a son propre bouton sous la carte : la légende ne le répète pas.
  const fill=()=>{drawn.add(w.id);body.replaceChildren(render(w.aside&&!edit?{...w,caption:w.caption.replace(w.aside,'')}:w,link?(hosts,label,rest)=>drill(hosts,w.title+' · '+label,criterion(w,label,rest)):null,!demo))};
  if(index<EAGER||drawn.has(w.id)||!watcher)fill();
  else{body.append(el('small','sv-later','Se dessine à l’approche…'));later.set(n,fill);watcher.observe(n)}
  const kept=canNote()&&active().widgets.find(o=>o.id===w.id)?.note;
  if(kept)head.after(el('p','sv-note',kept));
  body.title=w.caption;
  if(!demo&&!edit&&w.points.length){
   const expand=btn('','scan',()=>inspect(w),'link sv-expand');
   expand.title='Agrandir · '+w.title;expand.setAttribute('aria-label',expand.title);
   expand.setAttribute('aria-haspopup','dialog');head.append(expand)
  }
  if(link){
   const go=btn('','right',()=>drill(w.hosts,w.title,criterion(w)),'link sv-go');
   go.title='Ouvrir dans Postes · '+w.title;go.setAttribute('aria-label',go.title);head.append(go);
   if(w.type==='number'){
    body.setAttribute('role','button');body.tabIndex=0;
    body.setAttribute('aria-label',go.title+' · '+num(w.value)+' · '+w.caption);
    body.onclick=()=>drill(w.hosts,w.title,criterion(w));
    body.onkeydown=e=>{if(['Enter',' '].includes(e.key)){e.preventDefault();body.click()}}
   }
  }
  if(w.need==='extended'&&!edit&&window.wxFeatures?.can('extended')!==false)n.append(btn('Lire le relevé étendu','inventory',()=>window.wxEtendu.ask(),'link sv-need'));
  if(w.need==='windows'&&!edit)n.append(btn('Ouvrir le bilan Windows','windows',()=>{show('Parc');$('viewWindows').click()},'link sv-need'));
  if(w.need==='package'&&!edit&&!demo){
   const {name}=w.package,again=btn(own.asking(name)?'Lecture en cours…':w.missing?'Lire ce paquet':'Relire ce paquet','rotate',()=>own.ask(name),'link sv-need sv-read-package');again.title='Lire dans WAPT les installations de '+name;n.append(again)
  }
  if(w.unknown?.length&&!edit){
   const text=window.wxFormat.plural(w.unknown.length,'poste inconnu','postes inconnus');
   if(demo)n.append(el('small','sv-unknown',text));
   else{const b=btn(text,'info',()=>drill(w.unknown,w.title+' · Inconnus'),'link sv-need sv-unknown');b.title='Ouvrir dans Postes · donnée absente ou incertaine';n.append(b)}
  }
  const moved=variation(w);
  if(moved){
   const line=el('small','sv-moved');line.append(el('b','',moved.text),' · '+(moved.why||moved.dates));if(moved.tone)line.dataset.tone=moved.tone;line.title=moved.title||moved.why;n.append(line)
  }
  if(!w.missing)n.append(window.wxFraicheur.note(w.from));
  if(edit){
   n.draggable=true;
   n.ondragstart=e=>{drag=w.id;e.dataTransfer.setData('text/plain',w.id);e.dataTransfer.effectAllowed='move'};
   n.ondragover=e=>{if(drag&&drag!==w.id){e.preventDefault();n.dataset.drop='true'}};
   n.ondragleave=()=>delete n.dataset.drop;
   n.ondrop=e=>{e.preventDefault();delete n.dataset.drop;if(drag)move(drag,w.id);drag=null};
   n.ondragend=()=>{drag=null;stage.querySelectorAll('[data-drop]').forEach(n=>delete n.dataset.drop)};
   const bar=box('sv-tools sv-edit');
   for(const [text,delta] of [['←',-1],['→',1]]){
    const t=list[index+delta];
    const m=action(text,()=>move(w.id,t.id));m.disabled=!t;m.dataset.move=t?'on':'end';
    m.setAttribute('aria-label',(delta<0?'Reculer ':'Avancer ')+w.title);bar.append(m)
   }
   const again=action('Dupliquer avec variante',()=>variant(active().widgets.find(item=>item.id===w.id)));again.classList.add('sv-variant');
   if(canNote()){
    const own=active().widgets.find(o=>o.id===w.id),write=action('Note',()=>note(own));write.classList.add('sv-noted');write.setAttribute('aria-label',(own.note?'Modifier la note · ':'Ajouter une note · ')+w.title);bar.append(write);
    if(own.note){const drop=action('Retirer la note',()=>change(noted(w.id,'')),'link');drop.classList.add('sv-noted');bar.append(drop)}
   }
   bar.append(action('Modifier',()=>editWidget(active().widgets.find(item=>item.id===w.id))),again,action('Retirer',()=>removeWidget(w),'link'));
   n.append(bar)
  }
  return n
 }
 function draw(){
  if(!visible||!owner)return;
  const s=scope(),b=active(),now=Date.now();
  if(s.snapshot!==owner)return;
  // Des tableaux enregistrés mais illisibles ici ne passent pas pour absents.
  if(owner.supervisionIssue&&told!==owner.supervisionIssue){told=owner.supervisionIssue;notice(told,'warn')}
  if(window.wxFeatures?.can('editBoard')===false)edit=false;
  inspector?.close();
  const changed=stage.dataset.board!==b.id,refocus=document.activeElement?.id;
  if(changed){drawn.clear();cursor=0;find='';sorting='board'}
  if(!edit){find='';sorting='board'}
  watcher?.disconnect();later.clear();
  stage.dataset.board=b.id;flag();aside.hidden=!apart;
  drawTabs();const other=vue!=='board';
  ready.hidden=false;welcome.hidden=true;filters.hidden=!!demo||other;for(const n of [controls,summary,stage,news])n.hidden=other;
  panel.hidden=!other;dash.groupBar.classList.toggle('sv-away',other&&visible);
  const board=select('Tableau de supervision',Object.fromEntries(doc.boards.map(b=>[b.id,b.title])),b.id);
  board.id='sv-board';
  board.onchange=()=>openBoard(board.value);
  // Une pastille par tableau : son rang, celui de Ctrl + 1 à 8. Le nom complet vient au survol.
  const pills=box('sv-pills');pills.setAttribute('role','group');pills.setAttribute('aria-label','Tableaux');
  if(doc.boards.length>1&&window.wxFeatures?.can('boardKeys')!==false)for(const [i,t] of doc.boards.slice(0,8).entries()){
   const pill=btn(String(i+1),'',()=>openBoard(t.id,'sv-pill'+(i+1)),'link');pill.type='button';pill.id='sv-pill'+(i+1);pill.title=t.title+' · Ctrl + '+(i+1);
   pill.setAttribute('aria-label',t.title+', tableau '+(i+1));pill.setAttribute('aria-pressed',String(t.id===b.id));pills.append(pill)
  }
  const create=btn('Nouveau tableau','plus',()=>manage('new'));create.disabled=doc.boards.length>=8;
  const compose=btn('Nouvelle règle','list',()=>editRule());compose.id='svRule';compose.title='Composer un indicateur à partir du relevé affiché';compose.disabled=b.widgets.length>=40;compose.dataset.why='Ce tableau a déjà quarante widgets.';
  const configure=btn(edit?'Terminer':'Personnaliser',edit?'ok':'settings',()=>{edit=!edit;draw()},edit?'soft':'outline');
  configure.setAttribute('aria-pressed',String(edit));configure.id='sv-edit';
  const project=btn('Présenter','play',()=>present(),'gradient');project.id='sv-present';project.disabled=!b.widgets.length;
  const more=box('sv-tools',configure,printer,...boards.menu(),project);
  if(!demo){
   if(canAdWidgets()&&adBridge.adWidgets.length){
    const relire=btn('Relire les widgets AD expirés','rotate',()=>updateMetrics('widgets'),'link');
    more.prepend(relire);
    if(window.wxFeatures?.can('auto')!==false){
     const periodic=btn('AD · 5 min','',()=>{autoAD=!autoAD;planAD();draw()},autoAD?'soft':'link');
     periodic.id='sv-ad-auto';periodic.title='Relire uniquement les widgets AD expirés toutes les 5 minutes. Arrêt en quittant Supervision.';
     periodic.setAttribute('aria-pressed',String(autoAD));relire.after(periodic)
    }
   }
   if(canProbes()&&adBridge.probes.length)more.prepend(btn('Recalculer les sondes','rotate',()=>updateMetrics('probes'),'link'));
   const reload=btn('','rotate',reloadHosts);reload.title='Actualiser le parc · '+window.wxFraicheur.last();reload.setAttribute('aria-label','Actualiser le parc');more.prepend(reload)
  }else more.prepend(action('Quitter la démo',clear,'link'));
  controls.replaceChildren(box('sv-tools',board,...(pills.childElementCount?[pills]:[]),create,...(canRule()?[compose]:[])),more);if(other)tabs.append(printer);
  if(edit){
   const undo=action('Annuler',()=>commit(history.at(-1),'undo').catch(fail));undo.disabled=!history.length;
   const redo=action('Rétablir',()=>commit(future.at(-1),'redo').catch(fail));redo.disabled=!future.length;
   const copy=action('Dupliquer',()=>manage('copy'));copy.disabled=create.disabled;
   const del=action('Supprimer',()=>manage('delete'),'link');del.disabled=doc.boards.length<2;
   const add=btn('Ajouter un widget','plus',()=>editWidget(),'gradient');add.disabled=b.widgets.length>=40;
   controls.append(box('sv-tools sv-sub',add,action('Renommer',()=>manage('rename')),copy,del,undo,redo));
   if(b.widgets.length>1&&window.wxFeatures?.can('widgetFind')!==false)controls.append(sifter())
  }
  context=reportData(s);
  readings=b.widgets.map(w=>read(w,s,now));
  if(other){
   const held=panel.contains(document.activeElement)&&document.activeElement.getAttribute('aria-label'),top=document.documentElement.scrollTop;
   panel.replaceChildren();vues.get(vue).draw(panel);
   if(held)[...panel.querySelectorAll('[aria-label]')].find(n=>n.getAttribute('aria-label')===held)?.focus({preventScroll:true});
   if(['sv-board','sv-edit'].includes(refocus))tabs.querySelector('[aria-pressed=true]')?.focus({preventScroll:true});
   document.documentElement.scrollTop=top;return
  }
  news.replaceChildren(...(demo&&edit?[]:bands.map(fn=>fn()).filter(Boolean)));
  const warnings=readings.filter(w=>w.alert).length;
  const source=el('span','sv-source',context.source),date=el('span','sv-date',context.date);
  // Au-delà d’un jour, la date elle-même passe à l’orange, avec son signe et son âge.
  const taken=demo?NaN:window.wxFraicheur.state().at,aged=now-taken>=864e5;
  if(aged){date.dataset.old='';date.textContent='▲ '+context.date+' · '+window.wxFormat.age(taken,now);date.title='Relevé de plus de vingt-quatre heures. Actualisez le parc.'}

  const count=demo?el('span','',num(s.rows.length)+' postes'):action(num(s.rows.length)+' / '+num(owner.hosts.length)+' postes',()=>drill(s.rows.map(r=>r.h),b.title,s.group?null:[s.criteria]),'link');
  const held=document.activeElement===fresh;
  summary.replaceChildren(source,...(demo?[]:[fresh]),date,count);
  if(held)fresh.focus({preventScroll:true});
  if(warnings){
   const jump=btn(warnings===1?'1 seuil atteint':warnings+' seuils atteints','alert',nextAlert,'link sv-alarm');
   jump.title='Aller au prochain indicateur en alerte · Alt + A';summary.append(jump)
  }
  if(!demo){
   const alert=el('div','sv-alarm');
   wxUuid.banner(alert,owner,'supervision');
   if(!alert.hidden)summary.append(alert)
  }
  filterLabel.textContent='Filtres · '+dash.line(s);
  const groups=new Map();
  for(const w of readings){
   if(!groups.has(w.section))groups.set(w.section,[]);
   groups.get(w.section).push(w)
  }
  const list=[...groups.values()].flat();
  const reports=!demo&&list.some(w=>reportId(w.metric))?window.wxCatalogue.reportEntries():null;
  stage.replaceChildren();
  for(const [title,items] of groups){
   const heading=el('h2','sv-section',title||'Indicateurs');
   heading.append(el('small','',num(items.length)));
   const grid=box('sv-grid',...items.map(w=>card(w,list,list.indexOf(w),reports)));
   if(changed)grid.classList.add('sv-enter');
   stage.append(heading,grid)
  }
  if(!list.length)stage.append(box('card sv-welcome',el('h2','','Votre premier indicateur'),btn('Ajouter un widget','plus',()=>editWidget(),'gradient')));
  if(edit){sift();stage.append(privacy())}
  if(/^sv-(board|edit|find|order|pill\d)$/.test(refocus||''))$(refocus)?.focus({preventScroll:true})
 }
 let queued=false;
 function queueRefresh(){
  if(queued)return;
  queued=true;
  queueMicrotask(()=>{queued=false;refreshView()})
 }
 function refresh(){if(visible)queueRefresh()}
 window.addEventListener('wxPage',e=>{
  visible=e.detail==='Supervision';
  for(const [n,slot] of positions){
   if(visible){if(n===dash.groupBar)ready.prepend(n);else(n===auto?links:filterBody).append(n);if(n===auto)auto.hidden=false}
   else if(n.previousSibling!==slot){slot.after(n);if(n===auto)auto.hidden=!$('desktopChecks').hidden}
  }
  if(visible)refreshView();
  else{stopAD();inspector?.close();if(demo)clear()}
 });
 window.addEventListener('wxData',e=>{if(demo){demo=null;window.wxJours?.demo(null)}loadMetrics(e.detail?.supervisionBridge);queueRefresh()});
 window.addEventListener('wxAutoRefresh',e=>{
  if(!visible||!edit)return;
  e.preventDefault();e.detail.reason='Un tableau est en cours de modification.';
  e.detail.mark=[doc?.active,history.length,future.length].join(' ');
  e.detail.montrer=()=>window.wxFraicheur.point($('sv-edit'))
 });
 for(const event of ['wxReportsChanged','wxExtended','wxReference','wxThresholds','wxLogiciels','wxJours','wxIndicators','wxFleetRead'])window.addEventListener(event,refresh);
 window.addEventListener('wxFeaturesChanged',()=>{if(!canAdWidgets()||window.wxFeatures?.can('auto')===false)stopAD();refresh()});
 function loadMetrics(data){
  const d=data||{};
  adBridge={
   adWidgets:Array.isArray(d.adWidgets)?d.adWidgets:[],
   probes:Array.isArray(d.probes)?d.probes:[]
  };
 }
 window.addEventListener('wxAdSupervision',e=>{loadMetrics(e.detail);refresh()});
 const clearBridge=()=>{stopAD();adBridge={adWidgets:[],probes:[]}};
 window.addEventListener('wxClear',()=>{others.clear();clearBridge();clear()});
 window.addEventListener('wxLogout',()=>{clearBridge();clear();drafts.clear()});
 window.addEventListener('wxCredentialsChanged',()=>{clearBridge();refresh()});
 const whole=()=>demo||{snapshot:owner,rows:window.wxJours.current()?.snap===owner?window.wxJours.current().rows:owner.hosts.map(dash.normalize),criteria:{},days:dash.scope().days};
 // Seuils de tous les tableaux, sur le parc entier : changer un filtre de
 // l’écran ne franchit aucun seuil. Une mesure absente ou expirée est omise.
 function alerts(){
  const found=[];
  if(!owner||demo||!doc)return found;
  const now=Date.now();let s=null;
  for(const b of doc.boards)for(const w of b.widgets){
   if(w.threshold===null)continue;
   s=s||whole();
   const r=read(w,s,now),{kind,by}=window.wxSeuilsWidgets.ruleOf(w);
   if(r.value===null||r.expired)continue;
   for(const l of r.verdict.lines)found.push({...l,id:[b.id,w.id,w.metric,w.filter,s.days,w.threshold,kind,by,l.group].join(' '),title:w.title,board:b.title,text:r.verdict.text,at:r.from.time||window.wxFormat.instant(owner.stamp)?.time||now,open:()=>point(b.id,w.id)})
  }
  return found
 }
 // Montrer un widget, au besoin dans un autre tableau. Aucune action distante.
 function point(board,id){
  const aim=()=>{const n=stage.querySelector('[data-wid="'+CSS.escape(id)+'"]');if(!n)return;n.tabIndex=-1;n.focus({preventScroll:true});n.scrollIntoView({block:'center'})};
  if(page!=='Supervision')show('Supervision');
  if(vue!=='board'){vue='board';draw()}
  if(doc?.active===board){aim();return}
  const next={...clone(doc),active:board};
  commit(next,'view').then(aim,()=>{if(!demo)shown=board;doc=next;draw();aim()})
 }
 // Seuils en nombre posés sur une mesure de la courbe, tous tableaux confondus.
 function limits(measure){
  // Le Tableau de bord peut se dessiner avant Supervision : partir du relevé affiché.
  const snap=demo?owner:window.wxSource.current(),held=snap&&(snap===owner?doc:snap.supervision);if(!held)return [];
  const metric=measure==='auditError'?['auditError','trend-audit']:[measure,'trend-'+measure],seen=new Map();
  for(const b of held.boards)for(const w of b.widgets)if(w.threshold!==null&&w.filter==='all'&&metric.includes(w.metric)&&window.wxSeuilsWidgets.ruleOf(w).by==='all'&&['count','percent'].includes(window.wxSeuilsWidgets.ruleOf(w).kind)){
   const value=w.rule?.kind==='percent'?Math.ceil(w.threshold*snap.hosts.length/100):w.threshold;if(!seen.has(value))seen.set(value,{value,title:w.title+' '+window.wxSeuilsWidgets.formula(w)+' · '+b.title})
  }
  return [...seen.values()].slice(0,3)
 }
 const api={
  add(v){vues.set(v.id,v)},band(fn){bands.push(fn)},redraw:()=>{if(visible)queueRefresh()},is:id=>visible&&vue===id,
  scope:whole,snapshot:()=>owner,demo:()=>!!demo,boards:()=>doc?.boards||[],active:()=>doc&&active(),get templates(){return offered()},
  readings:board=>{const s=whole(),now=Date.now();return board.widgets.map(w=>read(w,s,now))},
  reading:config=>read({filter:'all',limit:20,threshold:null,section:'',size:'wide',type:'table',id:'x',title:'',...config},whole(),Date.now()),
  open(hosts,title,filter){drill(hosts,title,filter)},adWidgets:()=>adBridge.adWidgets,measured,
  // Tableau choisi pour la réunion. Un modèle devient un nouveau tableau, visible et modifiable ensuite.
  async use(id,template){
   const next=clone(doc);
   if(template){
    const title='Réunion · '+templateFor(template)[0],kept=next.boards.find(b=>b.title===title);
    if(kept)id=kept.id;else{if(next.boards.length>=8)throw Error('Huit tableaux au plus. Supprimez-en un ou choisissez un tableau existant.');id=uid('b',next.boards);next.boards.push({...preset(template,id),title})}
   }
   if(doc.active===id&&!template)return;
   next.active=id;await commit(next)
  },
  expired:()=>readings.filter(w=>w.expired||w.missing&&w.metric.startsWith('adw-')),refreshAD:()=>updateMetrics('widgets'),current:()=>readings,present,
  // Les filtres de l’écran changeraient les chiffres d’une réunion.
  filtered:()=>!demo&&scope().rows.length!==owner.hosts.length,unfilter:()=>dash.wipe(reset)
 };
 window.wxSupervision={render,refresh,result,alerts,limits,vues:api,demo:illustrate};
 ready.hidden=true;
 document.head.append(el("style","",`
.sv-chart{display:flex;flex-direction:column;justify-content:center;min-height:0;gap:4%;height:100%;width:100%;min-width:0;overflow:hidden;font-variant-numeric:tabular-nums;color:inherit;line-height:1.2}
.sv-chart .sv-caption{display:block;color:inherit;opacity:.78;line-height:1.25;font-size:clamp(9px,min(5cqw,14cqh),15px);overflow:hidden;text-overflow:ellipsis;white-space:nowrap;flex:none}
.sv-chart.sv-key{gap:6%}.sv-chart .sv-number{display:block;letter-spacing:-.045em;line-height:1.07;font-weight:720;color:var(--tone);font-size:clamp(13px,min(18cqw,53cqh),72px)}
.sv-chart .sv-plot{display:flex;align-items:center;gap:5%;width:100%;min-height:0;flex:1}
.sv-chart .sv-legend{min-width:0;display:flex;flex-direction:column;justify-content:space-evenly;flex:1;height:100%;gap:2%;overflow:hidden}
.sv-chart .sv-legend .sv-entry{display:grid;grid-template-columns:minmax(0,1fr) auto;grid-template-rows:minmax(0,1fr);align-items:center;gap:0 6px;border-radius:4px;box-shadow:none;background:none;text-align:left;color:inherit;white-space:nowrap;font-size:clamp(8px,min(4cqw,8cqh),16px);font-weight:500;min-height:0;flex:1;border:0;padding:0 2px;max-height:30%;overflow:hidden}
.sv-chart .sv-legend button.sv-entry:hover{background:#548dff1f;color:inherit}
.sv-chart .sv-entry span,.sv-chart .sv-entry b{text-overflow:ellipsis;min-width:0;overflow:hidden;white-space:nowrap}
.sv-chart .sv-entry i{display:none}.sv-chart[data-type=bar] .sv-entry{grid-template-rows:minmax(0,1fr) 22%}
.sv-chart[data-type=bar] i{display:block;grid-column:1/3;grid-row:2;height:100%;border-radius:8px;background:linear-gradient(to right,var(--bar) var(--amount),#8497ab26 var(--amount))}
.sv-ring{width:min(39%,70cqh);aspect-ratio:1;border-radius:100%;display:grid;place-items:center;flex:none}
.sv-center{display:grid;place-items:center;width:75%;aspect-ratio:1;border-radius:100%;background:var(--sv-paper,var(--surface,#fff));container-type:inline-size}
.sv-center .sv-number{font-size:min(29cqw,36px);color:var(--tone)}
.sv-chart[data-type=ring] .sv-entry{grid-template-columns:8px minmax(0,1fr) auto}
.sv-chart[data-type=ring] i{display:block;background:var(--bar);width:7px;aspect-ratio:1;border-radius:50%}
:root[data-palette=distinct] .sv-chart :is(.sv-number,.sv-center .sv-number){color:inherit}
.sv-chart .sv-ring{position:relative}.sv-chart .sv-ring .sv-stamp{position:absolute;margin:0;width:6.4%;min-width:5px;height:auto;transform:translate(-50%,-50%);--tone:var(--sv-paper,var(--surface))!important}
.sv-chart[data-type=column] .sv-legend{flex-direction:row;align-items:stretch}
.sv-chart[data-type=column] .sv-entry{display:flex;flex-direction:column-reverse;max-height:none;justify-content:flex-start;gap:3%;min-width:0}
.sv-chart[data-type=column] i{display:block;order:1;height:calc(var(--amount) * .68);width:66%;max-width:65px;background:var(--bar);border-radius:6px 6px 0 0}
.sv-chart[data-type=column] b{order:2}.sv-chart[data-type=column] span{max-width:100%;font-size:.88em}
.sv-chart[data-type=line] .sv-plot{flex-direction:column}
.sv-chart[data-type=line] svg{width:100%;height:67%;max-width:none;flex:none;stroke:none;fill:none}
.sv-chart[data-type=line] .sv-legend{flex-direction:row;width:100%;height:23%;gap:1%}
.sv-chart[data-type=line] .sv-entry{display:flex;flex-direction:column-reverse;justify-content:center;font-size:clamp(7px,3cqw,14px);max-height:none;min-width:0}
.sv-chart[data-type=line] span{max-width:100%;direction:rtl}
.sv-chart[data-type=table] .sv-entry{border-bottom:1px solid #939fb933;border-radius:0}
#Supervision,.sv-stack,.sv-list,.sv-vue,.sv-news{display:flex;flex-direction:column;gap:12px;min-width:0}
#Supervision .sv-welcome{align-items:center;text-align:center;padding:clamp(20px,7vw,85px) 25px;gap:14px}
.sv-welcome>svg{width:46px;height:46px;color:var(--wx-accent)}
.sv-tools,.sv-head,.sv-summary{display:flex;align-items:center;gap:8px;flex-wrap:wrap;min-width:0}
.sv-head,.sv-end{justify-content:space-between}
.sv-tools button{font-size:12px}
#Supervision .sv-stack>[hidden],#Supervision .sv-away{display:none}
.sv-vues{display:flex;flex-wrap:wrap;gap:4px;min-width:0;border-bottom:1px solid var(--line);padding-bottom:8px}.sv-vues[hidden]{display:none}
.sv-vues .wx-print{margin-left:auto}.sv-vues button{font-size:12.5px;padding:7px 11px;min-height:32px}#Supervision .sv-vues button[aria-pressed=true]{box-shadow:inset 0 -3px var(--wx-accent);border-top-color:var(--wx-accent);background:var(--wx-hover);color:var(--wx-accent);font-weight:650}
.sv-news:empty{display:none}.sv-news{gap:7px}
.sv-band{display:flex;flex-wrap:wrap;align-items:center;gap:3px 8px;padding:7px 12px;border:1px solid var(--line);border-left:3px solid var(--wx-accent);border-radius:10px;background:var(--surface);font-size:12.5px;min-width:0}
.sv-band[data-tone=bad]{border-left-color:var(--danger)}.sv-band>svg{width:16px;height:16px;flex:none;color:var(--wx-accent)}.sv-band[data-tone=bad]>svg{color:var(--danger)}
.sv-band button{font-size:12.5px;min-height:28px;padding:3px 7px;overflow-wrap:anywhere;white-space:normal;text-align:left}.sv-band>button:last-child{margin-left:auto}
.sv-moved{color:var(--secondary);font-size:12px;line-height:1.35;overflow-wrap:anywhere}.sv-moved b{color:var(--ink);font-variant-numeric:tabular-nums}.sv-moved[data-tone=bad] b{color:var(--danger)}.sv-moved[data-tone=ok] b{color:var(--wx-2)}
.sv-formula{color:var(--secondary);line-height:1.5;overflow-wrap:anywhere}.sv-formula:empty{display:none}
.sv-chart[data-type=line] .sv-plot{position:relative}.sv-dash{stroke:var(--danger,#bd2545);stroke-width:1.5;stroke-dasharray:6 4}
.sv-limit{position:absolute;right:4px;transform:translateY(-115%);font-size:clamp(9px,3cqw,12px);font-weight:650;color:var(--danger,#bd2545);background:var(--sv-paper,var(--surface,#fff));padding:0 4px;border-radius:4px}
.sv-head select{min-width:160px;width:clamp(185px,21vw,290px);font-size:15px;font-weight:650}
.sv-summary{color:var(--secondary);gap:10px;font-size:12px;font-variant-numeric:tabular-nums}
.sv-summary button{min-height:22px;padding:2px 6px}
.sv-date[data-old]{color:var(--wx-warn);font-weight:600}
.sv-pills{display:flex;gap:3px}.sv-pills button{min-width:28px;min-height:28px;padding:0 6px;border-radius:14px;font-variant-numeric:tabular-nums}
#Supervision .sv-pills button[aria-pressed=true]{background:var(--wx-accent);color:var(--surface);font-weight:700}
.sv-card .sv-note{margin:0;font-style:italic;font-size:13px;color:var(--secondary);overflow-wrap:anywhere}
.sv-later{display:grid;place-items:center;min-height:120px;color:var(--secondary)}
.sv-sift input{flex:1 1 200px;max-width:340px}.sv-sift .field{flex:0 1 250px;min-width:0}
.sv-lack{margin:0;font-size:13px;color:var(--secondary)}.sv-lack[data-lack]{color:var(--danger);font-weight:600}.sv-modal [aria-invalid=true]{border-color:var(--danger)}
.sv-source{color:var(--wx-accent);background:var(--wx-hover);padding:5px 9px;border-radius:7px;font-weight:650}
.sv-section{display:flex;align-items:center;gap:8px;font-size:17px;margin:9px 0 0;letter-spacing:-.38px;overflow-wrap:anywhere}
.sv-section small{font-size:11px;font-weight:630;line-height:20px;min-width:20px;padding:0 6px;border-radius:10px;background:var(--wx-hover);color:var(--wx-accent);letter-spacing:0;text-align:center}
.sv-filters{background:var(--surface);border:1px solid var(--line);border-radius:11px;padding:10px 14px;min-width:0}
.sv-filters summary{font-size:12px;font-weight:550;cursor:pointer;overflow-wrap:anywhere;color:var(--secondary)}
.sv-filters summary:hover,.sv-filters[open] summary{color:var(--wx-accent)}
.sv-filters summary:focus-visible,.sv-title button:focus-visible{outline:2px solid var(--wx-accent);outline-offset:3px;border-radius:6px}
.sv-filters .db-controls,.sv-fields{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(150px,100%),1fr));gap:10px;margin:12px 0}
.sv-filters .field,.sv-fields .field,.sv-modal .field{min-width:0}
.sv-filters .field :is(input,select),.sv-modal .field :is(input,select){min-width:0;width:100%;text-overflow:ellipsis}
.sv-filters #autoLabel{margin-left:auto}
.sv-grid{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:14px;min-width:0}
.sv-card{display:flex;flex-direction:column;border:1px solid var(--line);background:var(--surface);padding:12px 16px 15px;min-width:0;border-radius:16px;box-shadow:0 2px 4px #20375805;gap:8px;--sv-paper:var(--surface)}
.sv-card[data-alert=true]{border-color:#e4a4b0;box-shadow:inset 3px 0 #cb3b59}
.sv-alarm,.sv-error{color:var(--danger);font-weight:600;overflow-wrap:anywhere}
.sv-stale{color:var(--wx-warn,#b65d00);font-weight:600;overflow-wrap:anywhere}
.sv-apart{display:flex;align-items:center;flex-wrap:wrap;gap:8px}.sv-apart[hidden]{display:none}.sv-apart span{flex:1 1 260px;min-width:0}.sv-apart button{font-size:12px;min-height:30px}
.sv-card[data-drop]{outline:2px dashed var(--wx-accent)}
.sv-card[data-width=normal]{grid-column:span 2}
.sv-card[data-width=wide]{grid-column:1/-1}
.sv-card .sv-title{display:flex;gap:5px;align-items:center;min-height:26px}
.sv-title h3{margin:0 auto 0 0;min-width:0;overflow:hidden;text-overflow:ellipsis;font-size:14px;white-space:nowrap;letter-spacing:-.15px}
.sv-report{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.sv-title button:is(.sv-go,.sv-expand){padding:4px;width:28px;min-height:28px;flex:none;color:var(--secondary);border-radius:50%}
.sv-title button:is(.sv-go,.sv-expand):is(:hover,:focus-visible){color:var(--wx-accent);background:var(--wx-hover)}
.sv-title button span:empty{display:none}
.sv-card .sv-caption,.sv-inspector .sv-caption{opacity:1;color:var(--secondary);font-size:13px}
.sv-live.sv-key{position:relative}
.sv-dial{display:none}
@container(min-width:196px){
 .sv-live.sv-key:has(.sv-dial){padding-right:clamp(52px,24cqw,68px)}
 .sv-dial{display:grid;place-items:center;position:absolute;inset:0 0 0 auto;margin:auto;height:clamp(42px,20cqw,56px);aspect-ratio:1;border-radius:50%;color:var(--tone);background:radial-gradient(closest-side,var(--sv-paper) 78%,transparent 81%),conic-gradient(currentColor var(--share),var(--wx-soft) 0)}
 .sv-dial svg{width:42%;height:42%}
}
.sv-live .sv-ring{position:relative}
.sv-needle{position:absolute;inset:0;pointer-events:none}
.sv-needle::before{content:'';position:absolute;top:6.25%;left:50%;transform:translate(-50%,-50%);width:5%;aspect-ratio:1;border-radius:50%;border:2px solid #fff;background:#17243a}
.sv-live .sv-entry.sv-hot{background:var(--wx-hover);color:var(--ink)}
.sv-live .sv-entry:focus-visible{outline:2px solid var(--wx-accent);outline-offset:-2px}
.sv-live[data-type=ring] .sv-entry{padding-inline:6px;border-radius:9px}
.sv-live[data-type=ring] .sv-hot i{transform:scale(1.35)}
.sv-live[data-type=bar] i{background:var(--wx-soft)}
.sv-live[data-type=bar] i::before{content:'';display:block;width:var(--amount);height:100%;border-radius:inherit;background:var(--bar);transform-origin:left}
.sv-live[data-type=line] circle{transform-box:fill-box;transform-origin:center;stroke:transparent;stroke-width:6px}
.sv-live[data-type=line] circle.sv-hot{stroke:var(--wx-hover);stroke-width:2px;transform:scale(1.45)}
.sv-live[data-type=line] polyline{stroke-linecap:round;stroke-linejoin:round}
.sv-card .sv-entry b,.sv-inspector .sv-entry b{font-weight:620}
.sv-share{display:inline-block;width:5.7em;color:var(--secondary);font-size:.84em;font-weight:500;text-align:right}
@container (max-width:330px){.sv-share{display:none}}
.sv-summary button.sv-alarm{color:var(--danger);min-height:28px}
.sv-card:focus,.sv-card .sv-frame:focus-visible{outline:2px solid var(--wx-accent);outline-offset:2px}
:is(.sv-card,.sv-inspector) button.sv-entry:focus-visible{outline:2px solid var(--wx-accent);outline-offset:-2px;background:var(--wx-hover)}
.sv-card:has(.sv-expand):hover,.sv-card:focus-within{border-color:color-mix(in srgb,var(--wx-accent) 32%,var(--line));box-shadow:0 6px 18px #20375810}
.sv-card[data-alert=true]:is(:hover,:focus-within){border-color:var(--danger)}
.sv-frame{container-type:size;min-width:0;height:197px}
.sv-frame:has(.sv-key){height:93px}
@media screen and (min-width:1101px){
 #Supervision .sv-card .sv-frame{height:clamp(197px,40vh - 245px,640px)}
 #Supervision .sv-card .sv-frame:has(.sv-key){height:clamp(93px,20vh - 150px,260px)}
}
.sv-frame[role=button],.sv-card[draggable=true]{cursor:pointer}
.sv-frame[role=button]:hover .sv-caption{color:var(--wx-accent)}
.sv-edit{border-top:1px solid var(--line);padding-top:8px;margin-top:auto;gap:4px}
.sv-edit button{font-size:12px;min-height:25px;padding:4px 7px}
.sv-modal{width:min(610px,92vw);max-height:90vh;padding:0;overflow:auto}
.sv-modal .sv-fields{margin:0}
.sv-modal .sv-error:empty{display:none}
.sv-modal.sv-inspector{width:min(840px,93vw);--sv-paper:var(--surface)}
.sv-inspector .dialog-content{gap:12px}
.sv-inspector .sv-head h2{flex:1;min-width:0;overflow-wrap:anywhere;letter-spacing:-.5px}
.sv-inspector .sv-head :is(h2,h3){margin:0}
.sv-inspector .sv-head input{width:min(100%,260px);min-width:0}
.sv-inspector .sv-scope{color:var(--secondary);overflow-wrap:anywhere}
.sv-inspector .sv-frame{height:clamp(245px,35vh,360px)}
.sv-inspector .sv-frame:has(.sv-key){height:115px}
.sv-inspector{--tw-height:27vh}.sv-inspector .tw td button{min-height:22px;padding:0;font-size:12px}
@media screen and (prefers-reduced-motion:no-preference){
 @keyframes sv-arrive{from{opacity:.3;transform:translateY(7px)}}
 @keyframes sv-reveal{from{opacity:.5;transform:scale(.92)}}
 @keyframes sv-bar{from{opacity:.6;transform:scaleX(.25)}}
 @keyframes sv-rise{from{opacity:.6;transform:scaleY(.75)}}
 .sv-enter .sv-card,.sv-inspector[open] .dialog-content{animation:sv-arrive .22s cubic-bezier(.16,1,.3,1)}
 :is(.sv-enter,.sv-inspector) :is(.sv-ring,.sv-dial){animation:sv-reveal .26s ease-out}
 :is(.sv-enter,.sv-inspector) .sv-live[data-type=bar] i::before{animation:sv-bar .3s var(--wx-ease,ease-out)}
 :is(.sv-enter,.sv-inspector) :is(.sv-chart[data-type=column] i,.sv-live[data-type=line] svg){transform-origin:bottom;animation:sv-rise .28s var(--wx-ease,ease-out)}
 .sv-filters[open] .sv-filter-body{animation:sv-arrive .17s ease-out}
 .sv-live[data-type=line] circle,.sv-live[data-type=ring] i,.sv-title button svg,.sv-dial{transition:transform .16s ease-out}
 .sv-title .sv-go:is(:hover,:focus-visible) svg{transform:translateX(2px)}
 .sv-title .sv-expand:is(:hover,:focus-visible) svg,.sv-frame[role=button]:is(:hover,:focus-visible) .sv-dial{transform:scale(1.07)}
}
@media print,(prefers-reduced-motion:reduce){
 #Supervision .sv-card,#Supervision .sv-card *,.sv-inspector,.sv-inspector *{transition:none!important;animation:none!important}
}
@media print{.sv-title button,.sv-dial,.sv-needle{display:none}.sv-live.sv-key:has(.sv-dial){padding-right:0}}
@media(forced-colors:active){.sv-dial,.sv-needle{display:none}.sv-live.sv-key:has(.sv-dial){padding-right:0}.sv-live .sv-entry:focus-visible{outline-color:Highlight}}
:root[data-theme=dark] :is(.sv-live .sv-dial,.sv-number){color:color-mix(in srgb,var(--tone) 53%,white)}
.sv-preview{border-radius:10px;border:1px solid var(--line);padding:10px;height:140px}
:root[data-theme=dark] .sv-card .sv-number{color:var(--blue)}
:root[data-theme=dark] .sv-card[data-alert=true] .sv-number{color:#ffacbf}
@media(max-width:1100px){.sv-grid{grid-template-columns:repeat(2,minmax(0,1fr))}}
@media(max-width:670px){.sv-grid{grid-template-columns:minmax(0,1fr)}.sv-card[data-width=normal]{grid-column:1/-1}.sv-tools{flex-wrap:wrap}.sv-card{padding:11px}}
`));
})();
