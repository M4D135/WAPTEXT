;(()=>{
 'use strict';
 // Chronologie d’un poste : ce que la console sait dater, dans l’ordre, chaque ligne avec sa source.
 // Rien ne se lit tout seul. Une source jamais lue, refusée ou partielle le dit à l’écran et dans le bilan.
 const F=window.wxFormat,C=window.wxChronologie,DAY=86400000,PAGE=150;
 const clean=v=>typeof v==='string'||typeof v==='number'?String(v).trim():'',list=v=>Array.isArray(v)?v:[];
 const id=h=>clean(h?.uuid).toLowerCase(),dns=v=>clean(v).toLowerCase().replace(/\.$/,''),nameOf=h=>clean(h?.name)||clean(h?.fqdn);
 const can=key=>window.wxFeatures?.can(key)!==false,hosts=()=>list(window.wxSource?.current()?.hosts);
 const box=(css,...nodes)=>{const n=el('div',css);n.append(...nodes);return n};
 const act=(label,img,cls,run)=>{const b=button(label,img,cls,()=>{if(!locked())run()});b.type='button';return b};
 // Les dates de WAPT arrivent en texte. Une date illisible compte comme absente.
 const when=raw=>{const got=F.instant(raw);return Number.isFinite(got?.time)?{date:got.time,dayOnly:got.dayOnly}:{date:null}};
 document.head.append(el('style','',[
  '.hs-sources{display:flex;flex-wrap:wrap;gap:6px}.hs-sources>*{min-height:0;padding:5px 10px;border:1px solid var(--line);border-radius:9px;background:var(--wx-raised);color:var(--ink);font-size:12px;font-weight:500}',
  '.hs-sources [data-state=missing],.hs-sources [data-state=denied]{border-style:dashed;color:var(--secondary)}.hs-sources button:hover{background:var(--wx-hover);color:var(--blue)}.hs-sources svg{width:13px;height:13px}',
  '.hs-notes{margin:0;padding:0;list-style:none;display:grid;gap:3px;font-size:12px;color:var(--secondary)}.hs-notes [data-fault]{color:var(--wx-warn)}.hs-notes:empty{display:none}',
  '.hs-days h3{margin:13px 0 5px;font-size:13.5px}.hs-days h3:first-child{margin-top:0}.hs-days ul{margin:0;padding:0;list-style:none}',
  '.hs-line{display:grid;grid-template-columns:42px 9px minmax(0,1fr) auto;gap:3px 11px;align-items:baseline;padding:7px 0;border-top:1px solid var(--wx-grid);font-size:13px}',
  '.hs-line time{font-size:12px;color:var(--secondary);font-variant-numeric:tabular-nums}.hs-line i{align-self:center;width:8px;height:8px;border-radius:50%;background:var(--wx-accent)}',
  '.hs-line i[data-level=ok]{background:var(--teal)}.hs-line i[data-level=warn]{background:var(--wx-warn)}.hs-line i[data-level=bad]{background:var(--danger)}',
  '.hs-line>div{min-width:0;overflow-wrap:anywhere}.hs-line .link{min-height:0;padding:0;font-size:12px}.hs-draft textarea{min-height:190px;font-size:12.5px}',
  '.pn .hs-top h2{display:none}@media(max-width:900px){.hs-line{grid-template-columns:42px 9px minmax(0,1fr)}.hs-line>:last-child{grid-column:3;justify-self:start}}'
 ].join('\n')));

 // --- Changements d’un relevé au suivant, poste par poste, chacun avec ses deux dates. Un UUID partagé ne prouve rien.
 let last=null,prior=null;const moved=new Map();
 const doubtful=(h,data=window.wxSource?.current())=>!!data&&window.wxUuid.audit(data).reasons.has(h);
 function compare(data){
  const at=when(data?.stamp).date??Date.now(),rows=new Map();
  for(const h of list(data?.hosts))if(id(h)&&!doubtful(h,data))rows.set(id(h),h);
  for(const [key,h] of last?rows:[]){
   const old=last.rows.get(key);
   if(old&&C.changes(old,h).length)moved.set(key,[...(moved.get(key)||[]).slice(-19),{at:last.at,row:old,next:h,read:at}])
  }
  prior=last&&{at:last.at,known:new Set(last.rows.keys())};last={at,rows}
 }
 const changes=h=>moved.get(id(h))||(prior?.known.has(id(h))?[{at:prior.at,row:h}]:[]);

 // --- Gestes faits depuis cette fenêtre. Le journal des interventions ne nomme aucun poste : rien ne
 // revient d’une ouverture précédente. Un résultat perdu reste « à vérifier ». Sans fiche unique au moment
 // du geste, la ligne garde le nom visé.
 const made=[];
 function keep(row){made.push({at:Date.now(),...row});if(made.length>2000)made.shift()}
 // Un message ou un délai transmis au poste n’est pas encore un fait constaté.
 const SENT=['SessionMessage','PlanRestart'];
 const outcome=d=>d.ok?d.effect==='uncertain'||!d.effect&&SENT.includes(d.key)?'accepted':d.effect?'unknown':'verified':d.effect==='refused'?'refused':'unknown';
 function wrote(d){
  const data=d.data||{},action=clean(d.name).replace(/\*$/,''),state=outcome(d),detail=clean(d.said);
  if(d.key==='DeployConfirm'){
   // Seuls les postes vers lesquels une demande est vraiment partie.
   for(const r of list(data.rows))if(r?.emitted===true)keep({uuid:id(r),action:[clean(data.label)||action,clean(data.package)].filter(Boolean).join(' '),state:{sent:'accepted',failed:'refused'}[r.status]||'unknown',detail:clean(r.detail)})
  }else if(d.key==='ImagingConfirm'){for(const uuid of list(d.uuids))keep({uuid:clean(uuid).toLowerCase(),action,state:data.confirmed===true?'verified':'unknown',detail})}
  else if(dns(d.target)){
   const found=hosts().filter(h=>[h.fqdn,h.name].some(n=>dns(n)===dns(d.target)));
   keep({...(found.length===1?{uuid:id(found[0])}:{target:dns(d.target)}),action,state,detail})
  }
 }
 const gestures=h=>made.filter(g=>g.uuid?g.uuid===id(h):[h.fqdn,h.name].some(n=>dns(n)&&dns(n)===g.target));

 // --- Lectures à la demande, pour le poste affiché seulement.
 let place=null,host=null,got={},busy=new Set(),since=30,only=false,limit=PAGE,shown=null;
 const WINDOWS={crash:[1000,'Application Error'],hang:[1002,'Application Hang']};
 // Un programme tient en une ligne : sa dernière heure et son nombre. Le journal Système peut manquer à part.
 function windows(data){
  const apps=list(data.rows).map(r=>({at:r.last,code:WINDOWS[r.kind]?.[0],source:WINDOWS[r.kind]?.[1],
   label:[clean(r.name)+(r.version?' '+clean(r.version):''),r.module&&'module '+clean(r.module),r.count>1&&F.number(r.count)+' fois en '+data.days+' jours'].filter(Boolean).join(' · ')}));
  return {rows:[...apps,...list(data.events)],note:[data.days?'les '+data.days+' derniers jours seulement.':'',clean(data.warning)].filter(Boolean).join(' '),partial:!!clean(data.warning)}
 }
 const wapt=op=>(h,done,drop)=>window.wxPoste.wapt(op,h,(data,why)=>done(data&&{rows:list(data.packages),note:clean(data.warning),partial:!!clean(data.warning)},why),(op==='host'?'Lecture des paquets · ':'Lecture de Windows Update · ')+nameOf(h)+'…',drop);
 // Un poste met parfois longtemps à répondre. Rien d’autre que la pastille n’attend sa lecture.
 const READ={
  packages:{feature:'packages',run:wapt('host')},updates:{feature:'updates',run:wapt('updates')},
  events:{feature:'history',run:(h,done,drop)=>send('Crashes',{target:clean(h.fqdn)||nameOf(h)},{direct:true,holds:el('span'),drop,prompt:'Lecture des journaux Windows · '+nameOf(h)+'…',
   reply(r){const data=r.data||{},why=r.ok?clean(data.error):clean(r.error)||'Lecture interrompue.';done(why?null:windows(data),why)}})}
 };
 function read(key,title){
  const h=host,mine=busy;
  if(!h||mine.has(key))return;
  mine.add(key);
  const end=()=>{mine.delete(key);draw()};
  const done=(data,why)=>{
   if(busy!==mine){notice('Le poste a changé pendant la lecture. Résultat écarté.','warn');return}
   // Un échec garde ce qui était lu, et le dit.
   got[key]=data?{...data,at:Date.now()}:{...got[key],fault:why||'Lecture interrompue.'};end();
   notice(title+' · '+(data?F.plural(data.rows.length,'ligne lue','lignes lues')+'.'+(data.note?' '+upper(data.note):''):why),data&&!data.partial?'ok':'warn')
  };
  if(READ[key].run(h,done,end)===false)mine.delete(key);
  draw()
 }
 const upper=s=>s.charAt(0).toUpperCase()+s.slice(1);
 // La fiche a pu lire la même source. La lecture la plus récente compte.
 const newest=(key,sheet)=>{const a=got[key],b=sheet?.[key];return b?.rows&&!(a?.at>b.at)?{rows:b.rows,at:b.at,note:clean(b.warning)}:a};
 const noted=s=>s&&{...s,note:s.fault?s.fault+(s.rows?' La lecture de '+hour(s.at)+' reste affichée.':''):s.note,...(!s.rows&&/acc[èe]s refus/i.test(s.fault||'')?{state:'denied'}:{})};
 const hour=at=>new Date(at).toLocaleTimeString('fr-FR',{hour:'2-digit',minute:'2-digit'});
 const dated=s=>s?.rows?{...s,rows:s.rows.map(r=>({...r,...when(r.date),...(r.audit?{audit:F.state(r.audit,'audit').text}:{})}))}:s;
 // Un correctif proposé mais pas installé n’est pas un événement.
 const installed=u=>!!clean(u.date)||/^(ok|installed|installée)$/i.test(clean(u.status))||/^(error|failed)$/i.test(clean(u.status));
 function gather(sheet){
  const live=sheet?.live||host,reach=F.state(live.reachable,'reach'),contact=when(live.contact),inventory=when(live.inventory),packages=noted(newest('packages',sheet)),updates=noted(newest('updates',sheet)),card=sheet?.card;
  return C.build({host:{...live,uuid:host.uuid,contact:contact.date,contactDay:contact.dayOnly,inventory:inventory.date,inventoryDay:inventory.dayOnly,reachable:reach.known?reach.text:''},
   packages:dated(packages),updates:dated(updates?.rows?{...updates,rows:updates.rows.filter(installed)}:updates),events:noted(got.events),
   journal:{rows:gestures(host)},previous:changes(host),card:card&&{Created:when(card.Created).date,Changed:when(card.Changed).date},read:last?.at})
 }

 // --- Écran. Les commandes restent en place d’un dessin à l’autre : le focus et le bilan en cours aussi.
 const complete=act('Lire ce qui manque','scan','',()=>{for(const s of lacking())read(s.key,s.title)}),prepare=act('Préparer un bilan…','paste','outline',compose);
 const top=box('between hs-top',box('fill',el('h2','','Historique'),el('p','','Tout ce que la console sait dater pour ce poste. Une date proche n’est pas une cause prouvée.')),box('actions',complete,prepare));
 const chips=box('hs-sources'),notes=el('ul','hs-notes'),days=box('hs-days'),said=el('small'),more=act('','','outline',()=>{if(limit<shown.total)limit+=PAGE;else since=0;draw()}),end=el('small');
 const period=box('segment',...[[7,'7 jours'],[30,'30 jours'],[0,'Tout']].map(([n,label])=>{const b=act(label,'','',()=>{since=n;limit=PAGE;draw()});b.dataset.jours=n;return b}));
 const doubt=el('input'),pick=el('label','row small'),area=el('textarea'),draft=box('inset stack hs-draft');
 complete.id='hsRead';prepare.id='hsBilan';said.setAttribute('role','status');chips.setAttribute('role','group');chips.setAttribute('aria-label','Sources');period.setAttribute('role','group');period.setAttribute('aria-label','Période');
 doubt.type='checkbox';doubt.id='hsDoubt';doubt.onchange=()=>{only=doubt.checked;limit=PAGE;draw()};pick.append(doubt,'À vérifier seulement');
 const field=el('label','field'),close=()=>{draft.hidden=true;area.value=''};
 field.append(el('span','','Bilan pour le ticket'),area);area.spellcheck=false;
 draft.append(field,el('small','','Relisez, retirez ce qui ne doit pas sortir, puis copiez. Rien ne part tout seul.'),
  box('actions',act('Copier','copy','',()=>{if(area.value.trim())send('Copy',{text:area.value.replace(/\r?\n/g,'\r\n')})}),act('Fermer','','link',()=>{close();prepare.focus()})));
 const root=box('stack hs',top,chips,notes,draft,box('between',box('row',period,pick),said),days,more,end);close();
 end.textContent='Les gestes sont ceux de cette fenêtre, depuis son ouverture. Un changement se voit d’un relevé WAPT au suivant.';

 let sources=[];
 const lacking=()=>sources.filter(s=>READ[s.key]&&can(READ[s.key].feature)&&!busy.has(s.key)&&s.state!=='read');
 const absent=el('p');
 function chip(s){
  const src=READ[s.key],ask=src&&can(src.feature),none={journal:'aucun',previous:s.state==='read'?'aucun changement':'aucun'}[s.key];
  const text=s.title+' · '+(busy.has(s.key)?'lecture…':s.count?F.plural(s.count,'ligne'):none||(s.state==='read'?'aucune ligne':s.state==='denied'?'accès refusé':'non lu'));
  const n=ask?act(text,s.state==='read'?'rotate':'scan','',()=>read(s.key,s.title)):el('span','',text);
  n.dataset.source=s.key;n.dataset.state=s.state==='missing'&&none?'read':s.state;
  if(ask){n.setAttribute('aria-busy',String(busy.has(s.key)));n.title=(s.state==='read'?'Relire':'Lire')+' · '+s.title;n.setAttribute('aria-label',text+' · '+(s.state==='read'?'relire':'lire'))}
  return n
 }
 // L’écran qui porte la source de la ligne. Une vue coupée laisse la source en simple texte.
 const gesture=key=>window.wxGestes.of('host',host).find(g=>g.id===key);
 const WAYS={
  tracking:r=>can('tracking')&&(()=>window.wxTracking.open([{...host,package:r.pkg||''}])),
  diagnostic:r=>can('Toolbox')&&(()=>window.wxSource.selectTarget(host)&&window.wxDiagnostic.open(r.go.kind)),
  Postes:()=>can('Postes')&&(()=>window.wxPostes.focus([host],'Historique · '+nameOf(host))),
  Operations:()=>can('Operations')&&(()=>show('Operations')),
  Ping:()=>{const g=gesture('Ping');return g&&(()=>g.run(host))},Annuaire:()=>{const g=gesture('directory');return g&&(()=>g.run(host))}
 };
 // `loose` : ligne sans titre de jour, elle donne donc sa date elle-même.
 function line(r,loose){
  const li=el('li','hs-line'),time=el('time','',r.dayOnly?'–':hour(r.at)),dot=el('i'),way=WAYS[r.go.view]?.(r);
  const what=box('',el('strong','',r.title+(r.times>1?' ×'+r.times:'')),r.detail?' · '+r.detail:'',loose?' · daté du '+new Date(r.at).toLocaleDateString('fr-FR'):'');
  time.dateTime=new Date(r.at).toISOString();time.title=r.dayOnly?'Heure non fournie':new Date(r.at).toLocaleString('fr-FR');
  dot.dataset.level=r.level;dot.setAttribute('aria-hidden','true');
  const from=way?act(r.source,'','link',way):el('small','',r.source);
  if(way){from.title=r.go.label;from.setAttribute('aria-label',r.source+' · '+r.go.label+' · '+r.title)}
  li.append(time,dot,what,from);return li
 }
 function draw(){
  if(!place)return;
  for(const n of root.children)if(n!==draft)n.hidden=!host;
  absent.hidden=!!host;
  if(!host)return;
  const now=Date.now(),sheet=window.wxFiche?.data?.(),mine=sheet?.host===host?sheet:null,all=gather(mine);
  sources=all.sources.filter(s=>s.key!=='card'||mine);
  shown=C.filter(all,{since:since?now-since*DAY:null,levels:only?['warn','bad']:null});
  const at=document.activeElement?.closest?.('.hs-sources>button')?.dataset.source;
  chips.replaceChildren(...sources.map(chip));if(at)chips.querySelector('button[data-source='+at+']')?.focus({preventScroll:true});
  notes.replaceChildren(...sources.filter(s=>s.note).map(s=>{const li=el('li','',s.title+' : '+s.note);li.toggleAttribute('data-fault',s.state!=='read'||!!got[s.key]?.fault||!!got[s.key]?.partial);return li}));
  // Le bouton se retire dès que tout est demandé. Le clavier passe alors à la première source.
  const held=document.activeElement===complete;complete.hidden=!lacking().length;
  if(held&&complete.hidden)chips.querySelector('button').focus({preventScroll:true});
  for(const b of period.children)b.setAttribute('aria-pressed',String(+b.dataset.jours===since));
  let left=limit;
  const parts=shown.days.map(d=>{const rows=d.rows.slice(0,Math.max(0,left));left-=rows.length;if(!rows.length)return [];const ul=el('ul');ul.append(...rows.map(r=>line(r,d.start===null)));return [el('h3','',upper(d.title)),ul]}).flat();
  const other=all.total-shown.total,undated=all.undated?F.plural(all.undated,'ligne')+' sans date, non placée'+(all.undated<2?'':'s'):'';
  days.replaceChildren(...(parts.length?parts:[el('p','',all.total?'Rien à afficher avec ce filtre.':'Aucune ligne datée dans ce qui a été lu.')]));
  said.textContent=[F.plural(shown.total,'ligne'),other&&F.plural(other,'autre')+' hors du filtre',undated].filter(Boolean).join(' · ');
  const rest=shown.total>limit,older=!rest&&since&&!only&&other>0;
  more.hidden=!rest&&!older;more.lastElementChild.textContent=rest?'Afficher la suite':'Afficher aussi le plus ancien';
  prepare.disabled=!shown.total;prepare.dataset.why='Aucune ligne à reprendre.'
 }
 // Le bilan reprend ce qui est affiché. Il se relit et se corrige avant d’être copié.
 function compose(){
  area.value=['Chronologie de '+nameOf(host)+' · '+(since?since+' derniers jours':'toutes les dates lues')+(only?', à vérifier seulement':'')+' · préparée le '+F.date(Date.now(),{relative:false}),C.text(shown)].join('\n');
  draft.hidden=false;area.focus();area.setSelectionRange(0,0);area.scrollTop=0
 }
 function dessiner(container,target){
  // Un UUID absent ou partagé mêlerait deux postes.
  const next=target&&id(target)&&!doubtful(target)?target:null;
  absent.textContent=target&&!next?'Cette fiche n’a pas d’UUID à elle seule. Vérifiez son identité dans Postes.':'Choisissez une fiche WAPT unique dans Postes.';
  if(id(next)!==id(host)){got={};busy=new Set();limit=PAGE;close()}
  host=next;place=container;
  if(root.parentNode!==container)container.replaceChildren(absent,root);
  draw()
 }
 // Un relevé plus récent rend un nouvel objet pour le même poste.
 function again(){if(host&&place?.isConnected)dessiner(place,hosts().find(h=>h===host||id(h)===id(host))||null)}
 window.addEventListener('wxData',e=>{compare(e.detail);again()});
 window.addEventListener('wxWritten',e=>{wrote(e.detail||{});again()});
 window.addEventListener('wxFeaturesChanged',again);
 window.addEventListener('wxClear',()=>{last=prior=null;moved.clear();if(place)dessiner(place,null)});
 window.wxHistorique=Object.freeze({dessiner});

 // La fiche du poste porte l’onglet. Sans elle, la chronologie s’ouvre dans la Boîte à outils.
 const words=['chronologie','historique'],title='Chronologie du poste';
 if($('fcTabHistorique'))window.wxGestes.add('host','history',{title,icon:'history',group:'Contrôler et intervenir',effect:'read',menu:false,words,feature:['history','Accueil'],shown:h=>!!h.uuid,run:h=>window.wxFiche.open(h,'Historique')});
 else window.wxPanneau.add({id:'history',title,icon:'history',feature:'history',reads:false,words,shown:h=>!!h.uuid,
  help:'Contacts, paquets, correctifs, arrêts, plantages, changements et gestes, dans l’ordre.',
  draw(_,body){const found=window.wxSource?.current()?window.wxSource.findHost():[];dessiner(body,found.length===1?found[0]:null)}})
})();
