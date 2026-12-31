;(()=>{
 'use strict';
 // Une seule cible interrogée à la fois, uniquement tant que le suivi est visible. La même vue sert
 // l’onglet de la fiche, pour un poste, et la fenêtre, pour un paquet ou plusieurs postes.
 const text=v=>String(v??'').trim(),key=v=>text(v).toLowerCase();
 const node=(tag,id,cls='',value='')=>{const n=el(tag,cls,value);n.id='track'+id;return n};
 const box=(cls,...children)=>{const n=el('div',cls);n.append(...children);return n};
 const cmd=(id,title,img,run,cls='outline')=>{const b=button(title,img,cls,run);b.id='track'+id;return b};
 const clock=()=>new Date().toLocaleTimeString('fr-FR');
 const time=value=>text(value).replace('T',' ').replace(/(\d\d:\d\d:\d\d)\.\d+/,'$1');
 const panel=node('dialog','Dialog'),title=node('h2','Title','','File et journaux WAPT');
 panel.setAttribute('aria-labelledby',title.id);
 const close=cmd('Close','Fermer','close',clear,'link'),refresh=cmd('Refresh','Actualiser','rotate',()=>read(true),'soft');
 const pause=cmd('Pause','Pause','',()=>toggle(!state?.paused));
 const schedule=node('select','Interval'),target=node('select','Target'),filter=node('input','Search');
 const audit=node('select','Audit');
 audit.setAttribute('aria-label','Filtrer par dernier audit');
 for(const [code,label] of [['','Tous les audits'],['ERROR','Audit en erreur'],['WARNING','Audit en alerte'],['OK','Audit OK'],['output','Extrait d’audit disponible']])audit.add(new Option(label,code));
 for(const n of [10,20,30,60])schedule.add(new Option('Toutes les '+n+' s',n));
 filter.type='search';filter.placeholder='Filtrer les paquets…';
 for(const [n,label] of [[target,'Poste suivi'],[filter,'Filtre de paquet'],[schedule,'Actualisation automatique']])n.setAttribute('aria-label',label);
 const identity=node('small','Identity'),stamp=node('p','Stamp'),hint=node('small','Hint'),message=node('p','Message');
 stamp.setAttribute('role','status');message.setAttribute('role','status');
 const tasks=node('div','Tasks','tr-tasks'),logs=node('div','Logs','tr-logs'),summary=node('strong','Summary');
 const timeline=node('div','Timeline'),changes=node('details','Changes');
 const changesTitle=el('summary','','Changements observés');
 changes.append(changesTitle,timeline);
 const repair=cmd('Repair','Débloquer…','settings',()=>{
  const item=current();if(!item||locked())return;
  clear();wxRepair.open(item.host,item.pkg)
 },'link');
 const signed=node('input','Signed');signed.type='checkbox';
 const approval=el('label','check');approval.append(signed,el('span','','Signer les lectures de file avec mon client WAPT pour ce suivi'));
 const heading=box('between',title,close);
 const body=box('dialog-content stack tr-body',heading,
  box('between',target,box('actions',schedule,pause,refresh)),identity,approval,
  box('between',el('h3','','File de l’agent'),repair),stamp,tasks,hint,
  box('between',el('h3','','Journaux d’installation et d’audit'),box('actions',filter,audit)),summary,message,logs,changes);
 panel.append(body);document.body.append(panel);
 let docked=null;
 const shown=()=>docked?body.isConnected&&!docked.hidden&&page==='Accueil':panel.open;
 document.head.append(el('style','',[
 '#trackDialog{width:min(920px,calc(100vw - 20px));max-height:calc(100vh - 26px);overflow:auto;overscroll-behavior:contain;border-radius:20px}',
 '#trackDialog .dialog-content{padding:18px 22px;gap:12px;overflow-wrap:anywhere}',
 '.tr-body :is(.between,.actions){gap:8px;flex-wrap:wrap}.tr-body :is(select,input){width:auto;min-width:0;max-width:100%;font-size:13px;padding:8px 11px}#trackTarget{flex:1;min-width:min(260px,100%)!important}',
 '.tr-body :is(h2,h3,p){margin:0}.tr-body h2{font-size:21px}.tr-body h3{font-size:16px}',
 '.tr-body .tr-logs,.tr-body .tr-tasks{max-height:32vh;overflow:auto;scrollbar-width:thin}.tr-body .tr-tasks{max-height:29vh}',
 '.tr-body summary{cursor:pointer;font-size:13px;font-weight:600;line-height:1.55}.tr-body details+details{border-top:1px solid var(--line)}.tr-body details{padding:8px 4px}',
 '.tr-body .tr-row{display:flex;align-items:center;gap:8px;flex-wrap:wrap}.tr-body .tr-row small{margin-left:auto}',
 '.tr-body .tr-pair{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(260px,100%),1fr));gap:12px;padding-top:7px}.tr-body .tr-pair>div{min-width:0}.tr-body .tr-pair b{font-size:12px;color:var(--secondary)}',
 '.tr-body pre{padding:12px;background:var(--wx-soft);border-radius:8px;color:var(--ink);font:13px/1.6 Consolas,monospace;white-space:pre-wrap;overflow-wrap:anywhere;user-select:text;max-height:23vh;overflow:auto}',
 '.tr-body progress{accent-color:var(--blue);flex:1;min-width:76px;max-width:170px;height:12px}.tr-body .tr-note{color:var(--wx-warn,#975200)}',
 '.tr-body .tr-metrics{display:grid;grid-template-columns:repeat(auto-fit,minmax(115px,1fr));gap:5px}.tr-body .rp-tile{background:var(--wx-soft);padding:9px;border-radius:9px}.tr-body .rp-tile strong{display:block;font-size:13px}',
 '.tr-body :is(.tr-tasks,.tr-logs,p,small):empty{display:none}#trackTimeline{font:12px/1.6 Consolas,monospace;white-space:pre-wrap;max-height:160px;overflow:auto;user-select:text}',
 '#pkgRows button.wx-package-log{display:inline-flex;font-size:12px;min-height:24px;padding:2px 6px;margin-left:6px}',
 '@media(max-width:600px){#trackDialog .dialog-content{padding:12px;gap:8px}.tr-body button{font-size:12px;padding:7px 9px}.tr-body .actions{gap:4px}}',
 '#fcFile .tr-body{padding:0;gap:12px;overflow-wrap:anywhere}'
 ].join('\n')));
 let state=null,timer;
 const current=()=>state?.items[target.selectedIndex];
 function valid(s){
  if(!s||s!==state||!shown())return false;
  const snap=wxSource.current();
  if(snap!==s.snapshot||snap?.revision!==s.revision||snap?.server!==s.server||snap?.user!==s.user){clear();return false}
  return true
 }
 function reset(){
  clearTimeout(timer);
  for(const n of [tasks,logs,stamp,hint,summary,message,identity,timeline])n.replaceChildren();
  changes.open=false;changesTitle.textContent='Changements observés';filter.value='';audit.value='';
  if(state){state.records=[];state.last=new Map();state.events=[];state.waiting='';state.partial=false;state.failure='';state.limit=150}
 }
 function clear(){
  reset();signed.checked=false;state=null;target.replaceChildren();if(panel.open)panel.close()
 }
 // Le suivi d’un poste s’affiche dans la fiche. Sans conteneur, il s’arrête et la fenêtre reprend sa vue.
 function dock(container,host){
  if(docked&&container&&state?.items[0].host===host&&valid(state))return true;
  if(docked){clear();docked=null;panel.append(body);heading.hidden=target.hidden=false}
  if(!container||!host||panel.open||window.wxFeatures?.can('tracking')===false||!follow([{uuid:host.uuid,name:host.name}]))return false;
  docked=container;container.replaceChildren(body);heading.hidden=target.hidden=true;choose();return true
 }
 panel.oncancel=e=>{e.preventDefault();clear()};
 panel.onclose=()=>{if(!panel.open)clear()};
 for(const event of ['wxCredentialsChanged','wxData','wxClear','wxLogout'])window.addEventListener(event,clear);
 function history(s,id,value){
  if(s.last.get(id)===value)return;
  s.last.set(id,value);s.events.unshift(clock()+'  '+value);
  if(s.events.length>80)s.events.pop();
  if(s.last.size>1200)s.last.delete(s.last.keys().next().value);
  timeline.textContent=s.events.join('\n');
  changesTitle.textContent='Changements observés depuis l’ouverture · '+s.events.length
 }
 function log(output){
  const area=el('div');
  if(Array.isArray(output?.lines)&&output.lines.length){
   const code=el('pre','',output.lines.join('\n'));code.tabIndex=0;area.append(code)
  }else area.append(el('small','','Aucune sortie publiable dans ce relevé.'));
  if(output?.omitted||output?.truncated)area.append(el('small','tr-note',[
   output.omitted?output.omitted+' ligne(s) masquée(s)':'',output.truncated?'Extrait limité':''
  ].filter(Boolean).join(' · ')));
  return area
 }
 function replace(area,build){
  const old=area.scrollTop,open=new Map();
  const pane=el=>el.closest('.tr-audit')?'audit':'install';
  for(const n of area.querySelectorAll('details'))open.set(n.dataset.ref,{open:n.open,y:new Map(Array.from(n.querySelectorAll('pre'),p=>[pane(p),p.scrollTop]))});
  const fragment=document.createDocumentFragment();
  function line(ref,label,content,expanded=false){
   const row=el('details');row.dataset.ref=ref;row.open=open.get(ref)?.open??expanded;
   row.append(el('summary','',label),content);fragment.append(row)
  }
  build(fragment,line);area.replaceChildren(fragment);area.scrollTop=old;
  for(const el of area.querySelectorAll('details[open] pre'))el.scrollTop=open.get(el.closest('details').dataset.ref)?.y.get(pane(el))||0
 }
 const sections=[['running','En cours'],['pending','En attente'],['errors','En erreur'],['done','Terminées'],['cancelled','Annulées']];
 function renderTasks(s,data){
  const counts=data.counts||{},running=data.running?[data.running]:[];
  const totals=sections.map(([k,label])=>label+' · '+(k==='running'?running.length:counts[k]??'—'));
  history(s,'tasks',totals.join('  /  '));
  stamp.className='';stamp.textContent='Agent interrogé à '+clock()+'  ·  '+totals.join('   ');
  hint.textContent=data.truncated?'Historique de l’agent partiel. Les totaux incluent les tâches non affichées.':'Les tâches concernent le poste entier. Seuls les noms de paquets reconnus sont associés.';
  replace(tasks,(fragment,line)=>{
   for(const [k,label] of sections){
    const rows=k==='running'?running:data[k]||[];
    for(const row of rows){
     const name=[label,'#'+row.id,row.kind,row.package].filter(Boolean).join(' · ');
     const date=[['Création',row.created],['Début',row.started],['Fin',row.finished]].filter(([,v])=>v).map(([l,v])=>l+' '+time(v)).join('  ·  ');
     const bar=box('tr-row'),progress=Number.isFinite(row.progress)?Math.max(0,Math.min(row.progress,100)):null;
     if(progress!==null){
      const meter=el('progress');meter.max=100;meter.value=progress;meter.setAttribute('aria-label',name);
      bar.append(meter)
     }
     if(date)bar.append(el('small','',date));
     if(row.package)bar.append(button('Voir le paquet','','link',()=>{filter.value=row.package;audit.value='';renderLogs(s)}));
     const caption=name+(progress===null?'':' · '+progress+' %');
     const ref='task:'+row.id+':'+text(row.created);
     if(k==='running'||k==='pending'||s.last.has(ref)||key(row.package)&&key(row.package)===key(current().pkg))history(s,ref,caption);
     line(ref,caption,box('',bar,log(row.journal)),k==='running')
    }
   }
  })
 }
 function renderLogs(s){
  const q=key(filter.value);
  const items=s.records.filter(row=>(!q||key(row.name).includes(q))&&(!audit.value||
   (audit.value==='output'?row.auditOutput?.lines?.length:row.audit===audit.value)));
  summary.textContent=items.length+' sur '+s.records.length+' lignes de paquets · '+s.readAt;
  replace(logs,(fragment,line)=>{
   if(!items.length)fragment.append(el('small','','Aucun paquet correspondant dans ce relevé. Une absence ne confirme aucun résultat.'));
   const seen=new Map();
   for(const row of items.slice(0,s.limit)){
    const name=text(row.name)||'Nom absent',status=text(row.status)||'État absent';
    const id=JSON.stringify([key(name),row.version]),index=seen.get(id)||0;seen.set(id,index+1);
    const exact=q&&key(name)===q;
    const label=[name,row.version,status,time(row.date),row.audit?'Audit '+row.audit:''].filter(Boolean).join(' · ');
    const content=box('tr-pair',box('tr-install',el('b','','Installation'),log(row.installOutput)));
    if(row.audit||row.auditDate||row.auditOutput){
     const title=['Dernier audit',row.audit,time(row.auditDate)].filter(Boolean).join(' · ');
     content.append(box('tr-audit',el('b','',title),log(row.auditOutput)))
    }
    line(id+index,label,content,items.length===1||!!exact)
   }
   if(items.length>s.limit)fragment.append(button('Afficher 150 lignes de plus','plus','outline',()=>{s.limit+=150;renderLogs(s)}))
  })
 }
 function next(){
  clearTimeout(timer);
  if(state&&!state.paused&&!document.hidden&&!state.waiting)timer=setTimeout(()=>read(false),Number(schedule.value)*1000)
 }
 function toggle(paused){
  if(!state)return;
  state.paused=paused;pause.lastElementChild.textContent=paused?'Reprendre':'Pause';pause.setAttribute('aria-pressed',String(paused));
  if(!paused&&!state.waiting)read(true);else next()
 }
 function working(busy){
  target.disabled=refresh.disabled=repair.disabled=signed.disabled=busy;
  audit.disabled=filter.disabled=busy&&state?.records.length===0
 }
 function load(s,op,done){
  if(!valid(s))return;
  const uuid=current().host.uuid;
  s.waiting=op;s.finish=done;
  if(!wxSource[op](uuid,data=>{
   if(!valid(s)||s.waiting!==op)return;
   if(data.uuid!==uuid||data.server&&data.server!==s.server||data.user&&data.user!==s.user){
    clear();notice('Réponse d’une autre fiche. Rouvrez le suivi.','warn');return
   }
   s.waiting='';done(data)
  },op==='tasks'&&signed.checked)){
   s.waiting='';done(null)
  }
 }
 window.addEventListener('wxQuery',({detail:q})=>{
  const s=state;
  if(!valid(s)||s.waiting!==q.op||q.arg!==current().host.uuid||!['cancel','error'].includes(q.status))return;
  const finish=s.finish;s.waiting='';if(q.op==='tasks')s.failure=text(q.error);
  if(q.status==='cancel'){working(false);toggle(true);stamp.textContent='Lecture interrompue. Relevé non actualisé.';return}
  // Laisser le gestionnaire de session traiter une éventuelle déconnexion.
  setTimeout(()=>{if(valid(s)&&s.finish===finish)finish(null)},0)
 });
 function read(manual){
  const s=state;
  if(!valid(s)||s.waiting||!manual&&(s.paused||document.hidden))return;
  if(locked()){next();return}
  clearTimeout(timer);working(true);stamp.textContent='Interrogation de l’agent…';
  const {host,pkg}=current();
  function packages(){
   load(s,'tracking',data=>{
    if(data&&Array.isArray(data.packages)){
     s.records=data.packages;s.readAt='lu à '+clock();
     message.className='';message.textContent=data.warning||'';
     for(const row of s.records){
      if(pkg&&key(row.name)!==key(pkg))continue;
      if(!pkg&&!['RUNNING','ERROR','PENDING'].includes(row.status)&&!s.last.has('pkg:'+key(row.name)))continue;
      history(s,'pkg:'+key(row.name),[row.name,row.version,row.status,time(row.date)].filter(Boolean).join(' · '))
     }
     renderLogs(s)
    }else{
     message.className='tr-note';message.textContent='Lecture des journaux impossible. '+(s.records.length?'Dernier relevé conservé.':'');
    }
    working(false);next()
   })
  }
  function inventory(){
   load(s,'inventory',data=>{
    tasks.replaceChildren();stamp.className='tr-note';
    stamp.textContent='File en direct inaccessible. '+(s.failure?s.failure+' ':'')+(!signed.checked?'Certains agents exigent la signature du client WAPT. ':'')+(data?'Dernier relevé du serveur · '+(time(data.tree?.wapt?.status_updated_on)||'date inconnue'):'Activité inconnue.');
    hint.textContent=data?.queue?.message||'Vérifiez la connexion de l’agent, les droits et la compatibilité du serveur.';
    if(data){
     const metrics=box('tr-metrics');wxRepair.drawQueue(metrics,data,host);tasks.append(metrics);
     for(const [k,label] of [['running','En cours'],['install','À installer'],['upgrade','À mettre à jour'],['remove','À retirer'],['errors','Erreurs']]){
      const names=data.queue?.packages?.[k];if(names?.length)tasks.append(el('p','',label+' · '+names.join(', ')))
     }
    }
    packages()
   })
  }
  if(manual)s.partial=false;
  if(s.partial){inventory();return}
  load(s,'tasks',data=>{
   if(!data){s.partial=true;history(s,'tasks','File en direct indisponible');inventory();return}
   renderTasks(s,data);packages()
  })
 }
 function choose(){
  reset();const {host,pkg}=current();
  identity.textContent=[host.fqdn||host.name,'UUID '+host.uuid,pkg].filter(Boolean).join(' · ');
  filter.value=pkg;if(!docked)panel.scrollTop=0;read(true)
 }
 function open(entries){
  if(window.wxFeatures?.can('tracking')===false)return window.wxFeatures.deny();
  if(locked()||panel.open||document.querySelector('dialog[open]'))return false;
  dock(null);
  if(!follow(entries))return false;
  panel.showModal();choose();close.focus({preventScroll:true});return true
 }
 function follow(entries){
  const snapshot=wxSource.current(),ids=new Map();
  for(const h of snapshot?.hosts||[]){const id=key(h.uuid);if(id)ids.set(id,ids.has(id)?null:h)}
  const items=[];
  if(Array.isArray(entries)&&entries.length<=1000)for(const e of entries){
   const host=ids.get(key(e?.uuid));
   if(!host||e.name&&key(e.name)!==key(host.name)&&key(e.name)!==key(host.fqdn))break;
   items.push({host,pkg:text(e.package)})
  }
  if(!items.length||items.length!==entries.length||!Number.isSafeInteger(snapshot.revision)){
   notice('Choisissez une fiche WAPT unique dans le relevé actuel.','warn');return false
  }
  state={snapshot,revision:snapshot.revision,server:snapshot.server,user:snapshot.user,items,paused:false};
  for(const [i,{host,pkg}] of items.entries())target.add(new Option((i+1)+' / '+items.length+' · '+(host.name||host.fqdn||host.uuid)+(pkg?' · '+pkg:''),i));
  pause.lastElementChild.textContent='Pause';pause.setAttribute('aria-pressed','false');
  return true
 }
 signed.onchange=()=>read(true);target.onchange=choose;schedule.onchange=next;audit.onchange=filter.oninput=()=>{if(state)renderLogs(state)};
 document.addEventListener('visibilitychange',next);
 window.wxTracking={open,dock,docked:()=>!!docked};
 for(const [id,anchor] of [['Logs',$('openLogs')],['Service',document.querySelector('[data-job="Service"]')]]){
  const b=cmd('From'+id,'File et journaux','logs',()=>open(wxSource.findHost().length===1?wxSource.findHost():[]),'outline');
  b.dataset.pc='';anchor?.after(b)
 }
})();
