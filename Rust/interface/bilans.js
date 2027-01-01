;(()=>{
 'use strict';
 // Analyses du parc : une carte par sujet, au-dessus de l’explorateur de l’écran Analyse. Chaque ligne
 // donne un nombre, sa source, sa date et son seuil, puis ouvre ces postes dans Postes sans les cocher.
 // Un nombre inconnu s’écrit « – ». Aucun conseil, aucun envoi, aucun relevé lancé tout seul.
 const root=document.getElementById('Analyse'),P=window.wxParc,A=window.wxAnalyses;
 if(!root||!P||window.wxBilans)return;
 const F=window.wxFormat,{node,box,action,num}=window.wxFiltres.ui,clean=v=>String(v??'').trim();
 const can=()=>['Analyse','analyses'].every(k=>window.wxFeatures?.can(k)!==false),screen=()=>window.wxPostes.screen,NONE='Non renseigné';
 const quoted=v=>v===NONE?'[absent]':'"'+v.replaceAll('"','""')+'"';
 document.head.append(node('style','',[
  '#bilans{gap:12px}#bilans[hidden]{display:none}#bilans .bl-head{align-items:center;gap:8px 14px;flex-wrap:wrap}#bilans .bl-head h2{margin:0}#bilans .bl-head small{color:var(--secondary);font-size:12px}',
  '#bilans .bl-grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(min(100%,290px),1fr));gap:10px;align-items:stretch}',
  '#bilans .bl-card{border:1px solid var(--line);border-radius:12px;padding:11px 12px;display:flex;flex-direction:column;gap:7px;min-width:0;background:var(--surface)}#bilans .bl-card[aria-current=true]{border-color:var(--blue);box-shadow:inset 0 0 0 1px var(--blue)}',
  '#bilans .bl-card h3{margin:0;font-size:14px;flex:1;min-width:0}#bilans .bl-top{display:flex;align-items:center;gap:7px}#bilans .bl-top select{width:auto;min-height:28px;padding:2px 6px;font-size:12px}#bilans .bl-card p{margin:0;font-size:12px;line-height:1.45;color:var(--ink);overflow-wrap:anywhere}',
  '#bilans .bl-lines{display:grid;gap:1px}#bilans .bl-line{display:flex;align-items:baseline;gap:8px;width:100%;min-height:27px;padding:3px 7px;border:0;border-radius:7px;background:none;box-shadow:none;color:var(--ink);font-size:12.5px;font-weight:500;text-align:left;justify-content:flex-start}',
  '#bilans .bl-line span{flex:1;min-width:0;overflow-wrap:anywhere}#bilans .bl-line b{font-variant-numeric:tabular-nums;color:var(--blue)}#bilans .bl-line:is(div,:disabled){opacity:1;color:var(--secondary)}#bilans .bl-line:is(div,:disabled) b{color:var(--secondary)}#bilans button.bl-line:enabled:hover{background:var(--wx-hover)}',
  '#bilans .bl-foot{display:flex;align-items:center;flex-wrap:wrap;gap:6px 10px;margin-top:auto}#bilans .bl-foot small{flex:1 1 150px;min-width:0;font-size:11.5px;line-height:1.4;color:var(--secondary);overflow-wrap:anywhere}#bilans .bl-foot button{min-height:28px;padding:3px 9px;font-size:12px}',
  '#bilansDetail{border-top:1px solid var(--line);padding-top:11px;gap:9px;--tw-height:min(52vh,460px)}#bilansDetail[hidden]{display:none}#bilansDetail h3{margin:0}#bilansDetail .bl-tools{display:flex;align-items:center;flex-wrap:wrap;gap:8px}#bilansDetail .bl-tools small{flex:1 1 200px;min-width:0;color:var(--secondary);font-size:12px}#bilansDetail select{width:auto;font-size:12px;padding:5px 8px}#bilansDetail tbody tr{cursor:pointer}'
 ].join('\n')));

 const select=(title,options,value,change)=>{const s=node('select');s.setAttribute('aria-label',title);for(const [k,t] of options)s.add(new Option(t,String(k)));s.value=String(value);s.onchange=()=>change(s.value);return s};
 // Ouvre la recherche si elle dit exactement ces postes, sinon le groupe exact. Rien n’est coché.
 const open=(query,rows,label)=>{if(rows?.length&&!locked())window.wxCriteres.ouvrir(query?{recherche:query}:null,rows.map(r=>r.host),'Analyses du parc · '+label)};
 const wide=()=>window.wxEtendu?.at?{get:id=>window.wxEtendu.data(id)}:null;
 const listed=(id,label)=>{const l=P.of(id),{rows,error}=P.read(l.query);return {label:label||l.name,query:l.query,rows,why:error,help:l.help}};
 const searched=(label,query,help='')=>{const {rows,error}=P.read(query);return {label,query,rows,why:error,help}};
 const measured=()=>window.wxEtendu?.at?'Relevé étendu du '+F.date(window.wxEtendu.at,{relative:false})+(window.wxEtendu.warnings?' · '+window.wxEtendu.warnings:''):'Relevé étendu non lu. Les nombres restent inconnus.';
 const dated=()=>'Relevé WAPT du '+(clean(screen().snapshot()?.stamp)||'parc affiché');
 const number=(title,value,key=title)=>({key,title,value,text:r=>{const v=value(r);return typeof v==='number'?num(v):'–'}});
 const date=(key,title,value)=>({key,title,value,text:r=>{const v=value(r);return typeof v==='number'?F.date(v,{relative:false}):'–'}});

 let silence=window.wxSeuils.contact,uptime=30,cut='model';
 const levels={ended:'Dépassée',d30:'30 jours au plus',d90:'31 à 90 jours',d180:'91 à 180 jours',later:'Plus de 180 jours',unknown:'Inconnue'};
 const editions={pro:'Famille ou Pro',enterprise:'Entreprise ou Éducation',ltsc:'Longue durée',server:'Server'};
 const withSupport=rows=>rows.map(r=>{const w=screen().champs.measure(r);return {row:r,os:clean(w?.os)||r.os,osVersion:w?.osVersion,osRelease:w?.osRelease}});
 // Deux relevés étendus de la même session : qui avait déjà ce paquet en erreur, qui ne l’avait pas, qui n’a pas répondu.
 const canPackages=()=>window.wxFeatures?.can('packageTrend')!==false;
 let errors=null,errorsBefore=null,fresh=false;
 function keepErrors(){
  const at=window.wxEtendu?.at,snap=screen().snapshot();if(!at||!snap||errors?.at===at)return;
  const mine=errors&&errors.server===snap.server&&errors.user===snap.user;errorsBefore=mine?errors:null;
  errors={at,server:snap.server,user:snap.user,lists:new Map(screen().rows().filter(r=>!screen().issue(r)).map(r=>[wxUuid.key(r.host),window.wxEtendu.data(r.host.uuid)?.failing??null]))}
 }
 function packages(){
  if(!window.wxEtendu?.at||!errors)return null;
  const by=new Map(),unknown=[],hit=[],low=list=>list?.map(n=>n.toLowerCase());
  for(const r of screen().rows()){
   const id=wxUuid.key(r.host),list=screen().issue(r)?null:errors.lists.get(id);if(!list){unknown.push(r);continue}
   if(list.length)hit.push(r);
   const old=low(errorsBefore?.lists.get(id));
   for(const name of list){
    const k=name.toLowerCase(),p=by.get(k)||{name,rows:[],added:[],blind:0,solved:0};by.set(k,p);p.rows.push(r);
    if(errorsBefore)if(!old)p.blind++;else if(!old.includes(k))p.added.push(r)
   }
   const now=low(list);for(const [i,k] of (old||[]).entries())if(!now.includes(k)){const p=by.get(k)||{name:errorsBefore.lists.get(id)[i],rows:[],added:[],blind:0,solved:0};by.set(k,p);p.solved++}
  }
  return {list:[...by.values()].sort((a,b)=>b.rows.length-a.rows.length||a.name.localeCompare(b.name,'fr')),unknown,hit,all:screen().rows().length}
 }
 const subjects=[
  {id:'paquets',title:'Paquets en erreur',wide:true,can:canPackages,
   card(){
    const p=packages(),read=p&&p.unknown.length<p.all,added=read&&errorsBefore?p.list.reduce((s,x)=>s+x.added.length,0):null;
    return {say:!p?'Les paquets en erreur se lisent avec le relevé étendu.':!read?'WAPT ne donne pas les paquets en erreur de ces postes.':F.plural(p.hit.length,'poste')+' avec un paquet en erreur. '+(added===null?'Relisez le relevé étendu pour voir les nouvelles erreurs.':added?F.plural(added,'nouvelle erreur','nouvelles erreurs')+' depuis le '+F.date(errorsBefore.at,{relative:false})+'.':'Aucune nouvelle erreur depuis le '+F.date(errorsBefore.at,{relative:false})+'.'),
     source:measured(),lines:[...(read?p.list.filter(x=>x.rows.length).slice(0,4).map(x=>({label:x.name,rows:x.rows})):[]),{label:'Paquets inconnus',rows:p?p.unknown:null,why:'Relevé étendu non lu.'}]}
   },
   choice:()=>select('Postes à ouvrir',[['all','Tous les postes'],['added','Nouvelles erreurs']],fresh?'added':'all',v=>{fresh=v==='added';draw()}),
   detail(){
    const p=packages(),before=!!errorsBefore,only=fresh&&before;
    return {note:(before?'Comparé au relevé étendu du '+F.date(errorsBefore.at,{relative:false})+'. Un poste sans réponse à cette date est « non comparé ». ':'Un seul relevé étendu dans cette session : rien à comparer. ')+measured(),sort:{key:before?'added':'count',order:-1},
     columns:[{key:'name',title:'Paquet',pinned:true,value:r=>r.name},number('Postes en erreur',r=>r.count,'count'),number('Nouveaux',r=>before?r.added.length:null,'added'),number('Corrigés',r=>before?r.solved:null,'solved'),number('Non comparés',r=>before?r.blind:null,'blind')],
     data:(p?.list||[]).map(x=>({...x,count:x.rows.length,rows:only?x.added:x.rows})),name:r=>r.name+(only?' · nouvelles erreurs':'')}
   }},
  {id:'agents',title:'Agents WAPT',
   card(){
    const ref=P.reference();
    return {say:ref.version?['Référence '+ref.version+'.',ref.short].filter(Boolean).join(' '):'Aucune version de référence. '+ref.why,
     source:ref.version?ref.source+(ref.at?' · '+ref.at:''):'Chargez le dépôt pour connaître la version de l’agent à atteindre.',
     lines:[listed('agent','À mettre à jour'),searched('Version non communiquée','agent:[absent]')],
     more:action('','Lire le dépôt','box','link',()=>window.wxSource.catalog(()=>{}))}
   },
   detail(rows){
    const ref=P.reference(),found=A.agents(rows,ref.version),late=new Set(found.late),same=new Set(found.same);
    return {note:ref.version?'Comparé à '+ref.version+' · '+ref.source+(ref.at?' · '+ref.at:'')+(ref.short?'. '+ref.short:''):'Sans version de référence, aucun agent n’est classé.',sort:{key:'version',order:-1},
     columns:[{key:'version',title:'Version',pinned:true,value:r=>r.known?r.version:null,text:r=>r.version},number('Postes',r=>r.rows.length,'count'),{key:'state',title:'Face à la référence',value:r=>r.state}],
     data:[...found.versions.map(v=>({version:v.version,known:true,rows:v.rows,query:'agent:="'+v.version+'"',state:!found.reference?'–':late.has(v.rows[0])?'À mettre à jour':same.has(v.rows[0])?'À jour':'Plus récente'})),
      ...found.unknown.length?[{version:'Non communiquée',rows:found.unknown,query:'agent:[absent]',state:'–'}]:[]],name:r=>r.version}
   }},
  {id:'support',title:'Fin de support de Windows',wide:true,
   card:()=>({say:'Dates publiées par Microsoft, relues le '+window.wxSupport.checked.split('-').reverse().join('/')+'. Aucune recherche en ligne.',source:measured(),
    lines:[['depasse','Dépassée'],['30j','Dans 30 jours au plus'],['90j','Dans 31 à 90 jours'],['180j','Dans 91 à 180 jours'],['inconnu','Version inconnue, non classée']].map(([k,t])=>listed('support-'+k,t))}),
   detail(rows){
    const found=window.wxSupport.report(withSupport(rows));
    return {note:window.wxSupport.note+' '+measured(),sort:{key:'end',order:1},
     columns:[{key:'label',title:'Version de Windows',pinned:true,value:r=>r.label},{key:'edition',title:'Édition',value:r=>r.edition},
      {key:'end',title:'Fin de support',value:r=>r.level==='unknown'?null:r.end??0,text:r=>r.end?F.date(r.end,{relative:false}).slice(0,10):r.level==='ended'?'Terminée':'–'},
      {key:'level',title:'Échéance',value:r=>r.due},number('Postes',r=>r.rows.length,'count'),{key:'reason',title:'Remarque',value:r=>r.reason}],
     data:found.releases.map(r=>({...r,edition:editions[r.edition]||'–',due:levels[r.level],rows:r.rows.map(x=>x.row),query:''})),name:r=>r.label+(r.edition==='–'?'':' · '+r.edition)}
   }},
  {id:'materiel',title:'Matériel du parc',wide:true,
   card(){
    const l=A.limits,rows=screen().rows(),{unknown}=A.hardware(rows,wide()),lost=wide()?' · '+[['disque',unknown.disk],['mémoire',unknown.memory],['âge',unknown.age]].map(([t,n])=>t+' inconnu'+(t==='mémoire'?'e':'')+' '+num(n)).join(', '):'';
    return {say:'Champs lus : place libre sur le disque système, mémoire vive, plus ancienne date du BIOS ou d’installation de Windows.',source:measured()+lost,
     lines:[listed('disque','Disque : moins de '+l.diskPercent+' % ou '+l.diskGib+' Gio libres'),listed('memoire','Mémoire : moins de '+l.memoryGib+' Gio'),listed('age','Âge estimé : '+l.ageYears+' ans et plus'),
      {label:'Batterie usée',rows:null,why:'Le relevé WAPT ne donne pas l’état des batteries.'}]}
   },
   choice:()=>select('Répartition',[['model','Par modèle'],['age','Par âge estimé'],['memory','Par mémoire'],['disk','Par place libre']],cut,v=>{cut=v;draw()}),
   detail(rows){
    if(cut==='model'){
     const range=m=>m.known?F.bytes(m.min)+(m.max>m.min?' à '+F.bytes(m.max):''):'–',full=new Set(A.hardware(rows,wide()).disk.map(d=>d.row)),blind=new Set(A.spread(rows,wide(),'disk').unknown);
     return {note:measured(),sort:{key:'count',order:-1},columns:[{key:'model',title:'Modèle',pinned:true,value:r=>r.model},number('Postes',r=>r.rows.length,'count'),
      {key:'memory',title:'Mémoire',value:r=>r.memory.max,text:r=>range(r.memory)},{key:'oldest',title:'BIOS le plus ancien',value:r=>r.oldest,text:r=>r.oldest===null?'–':F.date(r.oldest,{relative:false}).slice(0,10)},
      number('Disque presque plein',r=>r.rows.every(x=>blind.has(x))?null:r.rows.filter(x=>full.has(x)).length,'full')],
      data:A.models(rows,wide()).map(m=>({...m,query:'modele:'+(m.model===NONE?'[absent]':'='+quoted(m.model))})),name:r=>r.model}
    }
    // Une mesure que personne ne donne laisse chaque tranche inconnue, pas vide.
    const {bands,unknown}=A.spread(rows,wide(),cut),lost=unknown.length===rows.length,list=[...bands.map((b,i)=>({...b,rank:i,lost})),{label:'Inconnu',rows:unknown,rank:null}];
    return {note:(cut==='age'?'La date du BIOS avance avec ses mises à jour : l’âge réel peut être plus grand. ':'')+measured(),sort:{key:'label',order:1},
     columns:[{key:'label',title:{age:'Âge estimé',memory:'Mémoire vive',disk:'Place libre'}[cut],pinned:true,value:r=>r.rank,text:r=>r.label},number('Postes',r=>r.lost?null:r.rows.length,'count')],data:list,name:r=>r.label}
   }},
  {id:'redemarrages',title:'Postes à redémarrer',wide:true,
   card:()=>({say:'Dernier démarrage lu par l’agent. Un poste sans date n’est jamais compté comme ancien.',source:measured(),
    lines:[...[15,30,60].map(d=>listed('demarrage-'+d+'j','Démarré il y a plus de '+d+' jours')),searched('Date inconnue','demarrage:[absent]'),listed('windowsupdate','Windows Update attend un redémarrage'),listed('redemarrage','Redémarrage attendu, tous motifs'),searched('Attente de redémarrage inconnue','redemarrage:[absent]','L’agent ne dit pas si un redémarrage est attendu. WAPT 2.7 le donne.')]}),
   choice:()=>select('Seuil du dernier démarrage',[15,30,60].map(d=>[d,'Plus de '+d+' jours']),uptime,v=>{uptime=Number(v);draw()}),
   detail(rows){
    const hit=q=>{const {rows}=P.read(q);return rows&&new Set(rows)},late=hit('demarrage:>'+uptime+'j'),blind=hit('demarrage:[absent]'),wu=hit('redemarrage:[windowsupdate]'),mute=hit('redemarrage:[absent]');
    const n=(list,set)=>set?list.filter(r=>set.has(r)).length:null;
    return {note:'Cliquer sur un site ouvre ses postes démarrés il y a plus de '+uptime+' jours. '+measured(),sort:{key:'late',order:-1},
     columns:[{key:'site',title:'Site',pinned:true,value:r=>r.site},number('Effectif',r=>r.all.length,'total'),number('Plus de '+uptime+' jours',r=>n(r.all,late),'late'),number('Date inconnue',r=>n(r.all,blind),'blind'),number('Attente Windows Update',r=>n(r.all,wu),'wu'),number('Attente inconnue',r=>n(r.all,mute),'mute')],
     data:bySite(rows).map(g=>({...g,lost:!late,rows:late?g.all.filter(r=>late.has(r)):[],query:'site:'+quoted(g.site)+' demarrage:>'+uptime+'j'})),name:r=>r.site}
   }},
  {id:'silencieux',title:'Silencieux par site',
   card(){
    const groups=A.silent(screen().rows(),silence),n=groups.reduce((s,g)=>s+g.rows.length,0),unknown=groups.reduce((s,g)=>s+g.unknown,0),worst=groups.filter(g=>g.rows.length).slice(0,4);
    return {say:F.plural(n,'poste')+' sans contact depuis plus de '+silence+' jours, sur '+num(screen().rows().length)+'. '+(unknown?F.plural(unknown,'date')+' de contact inconnue'+(unknown>1?'s':'')+'.':'Toutes les dates de contact sont connues.'),source:dated(),
     lines:worst.map(g=>({label:g.site+' · effectif '+num(g.total)+(g.unknown?' · '+num(g.unknown)+' inconnu'+(g.unknown>1?'s':''):''),query:silentQuery(g.site),rows:g.rows,help:'Plus ancien contact : '+F.date(g.oldest,{relative:false})}))}
   },
   choice:()=>select('Seuil sans contact',[...new Set([7,15,30,60,90,window.wxSeuils.contact])].sort((a,b)=>a-b).map(d=>[d,'Plus de '+d+' jours']),silence,v=>{silence=Number(v);draw()}),
   detail:rows=>({note:'Un site se juge avec son effectif : 3 postes silencieux sur 4 et 3 sur 200 ne disent pas la même chose. '+dated(),sort:{key:'silent',order:-1},
    columns:[{key:'site',title:'Site',pinned:true,value:r=>r.site},number('Effectif',r=>r.total,'total'),number('Plus de '+silence+' jours',r=>r.rows.length,'silent'),number('Contact inconnu',r=>r.unknown,'unknown'),date('oldest','Plus ancien contact',r=>r.oldest)],
    data:A.silent(rows,silence).map(g=>({...g,query:silentQuery(g.site)})),name:r=>r.site})}
 ];
 const silentQuery=site=>'site:'+quoted(site)+' contact:>'+silence+'j';
 function bySite(rows){const by=new Map();for(const r of rows){const k=clean(r.site)||NONE;if(by.has(k))by.get(k).push(r);else by.set(k,[r])}return [...by].map(([site,all])=>({site,all}))}

 const stamp=node('small'),grid=box('bl-grid'),detail=box('stack');detail.id='bilansDetail';detail.hidden=true;detail.setAttribute('role','region');
 const wideButton=window.wxEtendu.button(),host=box('card stack',box('between bl-head',box('',node('h2','','Analyses du parc'),stamp),wideButton),grid,detail);host.id='bilans';host.hidden=true;root.prepend(host);
 let shown='',due=true,table=null,drawn='';
 function line({label,query,rows,why,help}){
  const known=Array.isArray(rows),usable=known&&rows.length>0,n=node(usable?'button':'div','bl-line');if(usable)n.type='button';
  n.append(node('span','',label),node('b','',known?num(rows.length):'–'));
  n.title=[known?help:why,usable&&'Ouvrir dans Postes, sans cocher.'].filter(Boolean).join('\n');n.setAttribute('aria-label',label+' · '+(known?F.plural(rows.length,'poste'):'nombre inconnu'));
  if(query)n.dataset.query=query;if(usable)n.onclick=()=>open(query,rows,label);return n
 }
 function draw(){
  const park=screen().snapshot();host.hidden=!can()||!park;
  if(host.hidden||document.body.dataset.page!=='Analyse'){due=true;return}
  due=false;stamp.textContent=dated()+' · '+F.plural(screen().rows().length,'poste');
  const at=host.contains(document.activeElement)&&grid.contains(document.activeElement)?document.activeElement.dataset.focus:'';
  keepErrors();
  grid.replaceChildren(...subjects.filter(s=>s.can?.()!==false).map(s=>{
   const c=s.card(),foot=box('bl-foot',node('small','',c.source)),b=action('',shown===s.id?'Fermer le détail':'Détail','scan','outline',()=>toggle(s.id));
   b.dataset.focus=s.id+'-detail';b.setAttribute('aria-expanded',String(shown===s.id));b.setAttribute('aria-controls',detail.id);b.setAttribute('aria-label',b.textContent+' · '+s.title);
   if(c.more){c.more.dataset.focus=s.id+'-more';foot.append(c.more)}foot.append(b);
   const choice=s.choice?.();if(choice)choice.dataset.focus=s.id+'-choice';
   const top=box('bl-top',node('h3','',s.title),...(choice?[choice]:[])),lines=box('bl-lines',...c.lines.map(line));
   const n=box('bl-card',top,node('p','',c.say),lines,foot);n.dataset.bilan=s.id;n.setAttribute('role','group');n.setAttribute('aria-label',s.title);n.setAttribute('aria-current',String(shown===s.id));return n
  }));
  if(at)grid.querySelector('[data-focus="'+at+'"]')?.focus({preventScroll:true});
  unfold()
 }
 function unfold(){
  const s=subjects.find(x=>x.id===shown&&x.can?.()!==false);detail.hidden=!s;if(!s){detail.replaceChildren();table=null;return}
  // Le relevé du parc se relit parfois seul : le tri, la position et le clavier restent où ils étaient.
  const on=document.activeElement,view=s.id+' '+cut,same=table&&drawn===view,held=same&&detail.contains(on)?on.closest('.bl-tools')?on.id:'table':'',sort=same&&table.layout.sort,top=same?table.root.querySelector('.tw-holder').scrollTop:0;drawn=view;
  const d=s.detail(screen().rows()),tools=box('bl-tools');
  // Les colonnes calculent sur le relevé du moment : le tableau se refait avec elles.
  const heading=node('h3','',s.title),note=node('small','',d.note),csv=action('','Exporter en CSV','download','outline',()=>{if(window.wxFeatures?.can('tableExport')===false)return window.wxFeatures.deny();send('ExportTable',table.matrix())});
  csv.id='bilansExport';
  table=window.wxTableau.create({id:'bilan',label:s.title,tie:d.columns[0].key,sort:d.columns.some(c=>c.key===sort?.key)?sort:d.sort,columns:d.columns.map(c=>({text:r=>clean(c.value(r)),...c})),rowLabel:r=>d.name(r),empty:()=>node('span','','Aucune ligne.'),
    open:r=>{if(r.rows.length)open(r.query,r.rows,s.title+' · '+d.name(r));else notice(r.lost?'Nombre inconnu. Cette mesure n’a pas été lue.':'Aucun poste dans cette ligne.','info')}});
  const close=action('','Fermer','close','link',()=>toggle(shown));close.id='bilansClose';tools.append(heading,note,csv,close);detail.replaceChildren(tools,table.root);detail.setAttribute('aria-label',s.title);table.setData(d.data);
  table.root.querySelector('.tw-holder').scrollTop=top;if(held==='table')table.focus();else if(held)document.getElementById(held)?.focus({preventScroll:true})
 }
 function toggle(id){shown=shown===id?'':id;draw();if(shown){detail.scrollIntoView({block:'nearest'});table?.focus()}else grid.querySelector('[data-focus="'+id+'-detail"]')?.focus()}
 window.addEventListener('wxThresholds',({detail})=>{if(silence===detail.contact)silence=window.wxSeuils.contact});
 for(const event of ['wxData','wxExtended','wxReference','wxThresholds','wxSitesChanged','wxFeaturesChanged'])window.addEventListener(event,()=>queueMicrotask(draw));
 window.addEventListener('wxExtended',keepErrors);
 window.addEventListener('wxClear',()=>{errors=errorsBefore=null;shown='';table=null;detail.replaceChildren();draw()});
 window.addEventListener('wxPage',e=>{if(e.detail==='Analyse'&&due)queueMicrotask(draw)});
 // Ctrl + K, Postes et le reste de la console ouvrent un sujet par son nom.
 window.wxBilans=Object.freeze({list:()=>can()&&screen().snapshot()?subjects.filter(s=>s.can?.()!==false).map(({id,title})=>({id,title})):[],open(id){
  if(!can())return window.wxFeatures.deny();
  const subject=subjects.find(s=>s.id===id);if(!subject||locked())return false;
  if(subject.can?.()===false)return window.wxFeatures.deny();
  shown=id;due=true;window.show('Analyse');draw();detail.scrollIntoView({block:'nearest'});return true
 }})
})();
