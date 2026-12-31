;(()=>{
 'use strict';
 // Une seule cible interrogée à la fois, uniquement tant que le suivi est visible. La même vue sert
 // l’onglet de la fiche, pour un poste, et la fenêtre, pour un paquet ou plusieurs postes.
 const text=v=>String(v??'').trim(),key=v=>text(v).toLowerCase();
 const node=(tag,id,cls='',value='')=>{const n=el(tag,cls,value);n.id='track'+id;return n};
 const box=(cls,...children)=>{const n=el('div',cls);n.append(...children);return n};
 const cmd=(id,title,img,run,cls='outline')=>{const b=button(title,img,cls,run);b.id='track'+id;return b};
 const clock=()=>new Date().toLocaleTimeString('fr-FR');
 // L’écran montre des dates et des états vivants. Le journal des changements garde du texte.
 const {dateNode,readNode,stateNode,sentence,word,plural}=wxFormat,can=key=>window.wxFeatures?.can(key)!==false,time=value=>text(value)&&dateNode(value);
 const panel=node('dialog','Dialog'),title=node('h2','Title','','File et journaux WAPT');
 panel.setAttribute('aria-labelledby',title.id);
 const close=cmd('Close','Fermer','close',()=>leave(clear),'link'),refresh=cmd('Refresh','Actualiser','rotate',()=>read(true),'soft');
 const pause=cmd('Pause','Pause','',()=>toggle(!state?.paused));
 const schedule=node('select','Interval'),target=node('select','Target'),filter=node('input','Search');
 const audit=node('select','Audit');
 audit.setAttribute('aria-label','Filtrer par dernier audit');
 for(const [code,label] of [['','Tous les audits'],...['ERROR','WARNING','OK'].map(code=>[code,'Audit · '+word(code,'audit')]),['output','Extrait d’audit disponible']])audit.add(new Option(label,code));
 for(const n of [10,20,30,60])schedule.add(new Option('Toutes les '+n+' s',n));
 filter.type='search';filter.placeholder='Filtrer les paquets…';
 for(const [n,label] of [[target,'Poste suivi'],[filter,'Filtre de paquet'],[schedule,'Actualisation automatique']])n.setAttribute('aria-label',label);
 const identity=node('small','Identity'),stamp=node('div','Stamp'),hint=node('small','Hint'),message=node('div','Message');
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
 // Chaque partie a son en-tête, qui reste en vue et la replie. Les comptes de l’en-tête filtrent la liste.
 const stall=node('div','Stall'),check=node('details','Check','tr-check'),checkList=node('div','CheckList');
 stall.setAttribute('role','status');stall.hidden=true;
 const kinds=node('div','Kinds','tr-counts'),folds={};
 function part(name,label,line,content){
  const inner=box('stack tr-part',...content),toggle=cmd(name+'Fold',label,'down',()=>fold(name,!inner.hidden),'tr-fold');inner.id='track'+name+'Part';
  toggle.setAttribute('aria-controls',inner.id);folds[name]={inner,toggle};fold(name,false);
  return [box('tr-head',toggle,...line),inner]
 }
 function fold(name,closed){folds[name].inner.hidden=closed;folds[name].toggle.setAttribute('aria-expanded',String(!closed))}
 check.append(el('summary','','Pourquoi la file est bloquée'),box('stack',el('small','','Six points relus à votre demande. Rien n’est modifié, ni sur le poste ni sur le serveur.'),
  box('actions',cmd('CheckRead','Vérifier ces points','scan',()=>inspect(),'soft')),checkList));
 const body=box('dialog-content stack tr-body',heading,
  box('between',target,box('actions',schedule,pause,refresh)),identity,approval,stall,
  ...part('Queue','File de l’agent',[stamp],[tasks,hint,box('between',check,repair)]),
  ...part('Packages','Journaux d’installation et d’audit',[summary,kinds],[box('actions',filter,audit),message,logs]),changes);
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
 '.tr-head{position:sticky;top:0;z-index:2;display:flex;flex-wrap:wrap;align-items:center;gap:5px 12px;padding:7px 0;background:var(--surface);border-bottom:1px solid var(--line);font-size:13px}.tr-body .tr-fold{background:none;border:0;box-shadow:none;color:var(--ink);font-size:15.5px;font-weight:600;padding:3px 4px;min-height:30px;gap:7px}.tr-fold svg{transition:transform .15s}.tr-fold[aria-expanded=false] svg{transform:rotate(-90deg)}',
 '.tr-part[hidden]{display:none}.tr-counts{display:inline-flex;flex-wrap:wrap;gap:5px}.tr-body .tr-count{min-height:26px;padding:2px 9px;font-size:12px;border-radius:13px}.tr-body .tr-count[aria-pressed=true]{border-color:var(--blue);color:var(--blue);box-shadow:inset 0 0 0 1px var(--blue)}.tr-check{flex:1 1 300px}.tr-check[open]{flex-basis:100%}',
 '#trackStall,#trackStamp.tr-late{display:grid;gap:7px;border-left:4px solid var(--wx-4,#d38a1c);background:var(--wx-amber,#fff4d9);color:var(--wx-warn,#85540a);border-radius:9px;padding:10px 13px;font-size:13px;line-height:1.5}#trackStall[hidden]{display:none}#trackStall strong{font-size:14.5px}#trackStall button,#trackStamp button:not(.tr-count){min-height:28px;padding:3px 10px;font-size:12.5px}#trackStamp.tr-late{flex:1 1 100%}',
 '#trackCheckList ul{list-style:none;margin:0;padding:0;display:grid;gap:6px;font-size:13px}#trackCheckList li{display:flex;flex-wrap:wrap;gap:4px 9px;align-items:center}.tr-hidden button{min-height:22px;padding:1px 7px;font-size:12px}',
 '.tr-body .tr-row{display:flex;align-items:center;gap:8px;flex-wrap:wrap}.tr-body .tr-row small{margin-left:auto}',
 '.tr-body .tr-pair{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(260px,100%),1fr));gap:12px;padding-top:7px}.tr-body .tr-pair>div{min-width:0}.tr-body .tr-pair b{font-size:12px;color:var(--secondary)}',
 '.tr-body pre{padding:12px;background:var(--wx-soft);border-radius:8px;color:var(--ink);font:13px/1.6 Consolas,monospace;white-space:pre-wrap;overflow-wrap:anywhere;user-select:text;max-height:23vh;overflow:auto}',
 '.tr-body progress{accent-color:var(--blue);flex:1;min-width:76px;max-width:170px;height:12px}.tr-body .tr-note{color:var(--wx-warn,#975200)}',
 '.tr-body .tr-metrics{display:grid;grid-template-columns:repeat(auto-fit,minmax(115px,1fr));gap:5px}.tr-body .rp-tile{background:var(--wx-soft);padding:9px;border-radius:9px}.tr-body .rp-tile strong{display:block;font-size:13px}',
 '.tr-body :is(.tr-tasks,.tr-logs,#trackStamp,#trackMessage,p,small):empty{display:none}#trackTimeline{font:12px/1.6 Consolas,monospace;white-space:pre-wrap;max-height:160px;overflow:auto;user-select:text}',
 '#pkgRows button.wx-package-log{display:inline-flex;font-size:12px;min-height:24px;padding:2px 6px;margin-left:6px}',
 '@media(max-width:600px){#trackDialog .dialog-content{padding:12px;gap:8px}.tr-body button{font-size:12px;padding:7px 9px}.tr-body .actions{gap:4px}}',
 '#fcFile .tr-body{padding:0;gap:12px;overflow-wrap:anywhere}'
 ].join('\n')));
 let state=null,timer,shownTarget=0;
 const current=()=>state?.items[target.selectedIndex];
 // Gardés d’une lecture à l’autre, et si la fenêtre est rouverte : depuis quand rien ne bouge, depuis quand
 // la file ne répond plus, et les annulations déjà demandées. Une session fermée les efface.
 const marks=new Map(),mute=new Map(),asked=new Map();
 const taskRef=row=>'task:'+row.id+':'+text(row.created);
 function valid(s){
  if(!s||s!==state||!shown())return false;
  const snap=wxSource.current();
  if(snap!==s.snapshot||snap?.revision!==s.revision||snap?.server!==s.server||snap?.user!==s.user){clear();return false}
  return true
 }
 function reset(){
  clearTimeout(timer);
  for(const n of [tasks,logs,stamp,hint,summary,message,identity,timeline])n.replaceChildren();
  changes.open=check.open=false;checkList.replaceChildren();kinds.replaceChildren();stall.replaceChildren();stall.hidden=true;stamp.className='';
  changesTitle.textContent='Changements observés';filter.value='';audit.value='';
  if(state){state.records=[];state.readAt='';state.last=new Map();state.events=[];state.waiting='';state.partial=false;state.failure='';state.limit=150;state.queue=null;state.part=state.kind=''}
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
 // Une tâche en cours est encore suivie : quitter demande un accord. Elle continue sur le poste.
 function leave(done){
  if(!state?.queue?.running||state.paused||locked())return done();
  const s=state;
  confirmBox('Arrêter le suivi de '+(current().host.name||'ce poste')+' ?','Une tâche est en cours. Elle continue sur le poste, seul le suivi à l’écran s’arrête.','Arrêter le suivi',()=>{if(state===s)done()},false)
 }
 // Ouvrir une autre page quitte la fenêtre. Dans la fiche, le suivi s’arrête avec elle.
 const quit=done=>leave(()=>{if(!docked)clear();done()});
 panel.oncancel=e=>{if(e.target!==panel)return;e.preventDefault();leave(clear)};
 panel.onclose=()=>{if(!panel.open)clear()};
 for(const event of ['wxCredentialsChanged','wxData','wxClear','wxLogout'])window.addEventListener(event,clear);
 for(const event of ['wxCredentialsChanged','wxLogout'])window.addEventListener(event,()=>{marks.clear();mute.clear();asked.clear()});
 function history(s,id,value){
  if(s.last.get(id)===value)return;
  s.last.set(id,value);s.events.unshift(clock()+'  '+value);
  if(s.events.length>80)s.events.pop();
  if(s.last.size>1200)s.last.delete(s.last.keys().next().value);
  timeline.textContent=s.events.join('\n');
  changesTitle.textContent='Changements observés depuis l’ouverture · '+s.events.length
 }
 // `about` : où lire le détail d’une ligne masquée, et depuis quand elle est là.
 function log(output,about={}){
  const area=el('div');
  if(Array.isArray(output?.lines)&&output.lines.length){
   const code=el('pre','',output.lines.join('\n'));code.tabIndex=0;area.append(code)
  }else area.append(el('small','',output?.omitted?'Extrait présent, non publiable. Son contenu reste inconnu.':'Aucune sortie publiable dans ce relevé.'));
  if(output?.omitted||output?.truncated){
   const n=sentence(el('small','tr-note tr-hidden'),output.omitted?plural(output.omitted,'ligne masquée','lignes masquées')+' par sécurité':'',output.omitted&&about.at&&['début ',dateNode(about.at)],output.truncated?'Extrait limité':'');
   if(output.omitted&&about.open)n.append(' ',button('Voir le détail','','link',about.open));
   area.append(n)
  }
  return area
 }
 function replace(area,build){
  const old=area.scrollTop,open=new Map();
  const pane=el=>el.closest('.tr-audit')?'audit':'install';
  for(const n of area.querySelectorAll('details'))open.set(n.dataset.ref,{open:n.open,y:new Map(Array.from(n.querySelectorAll('pre'),p=>[pane(p),p.scrollTop]))});
  const fragment=document.createDocumentFragment();
  function line(ref,label,content,expanded=false){
   const row=el('details');row.dataset.ref=ref;row.open=open.get(ref)?.open??expanded;
   row.append(sentence(el('summary'),...label),content);fragment.append(row)
  }
  build(fragment,line);
  for(const n of fragment.querySelectorAll('.ec-verify[data-ref]'))n.open=!!open.get(n.dataset.ref)?.open;
  area.replaceChildren(fragment);area.scrollTop=old;
  for(const el of area.querySelectorAll('details[open] pre'))el.scrollTop=open.get(el.closest('details').dataset.ref)?.y.get(pane(el))||0
 }
 const sections=[['running','En cours'],['pending','En attente'],['errors','En erreur'],['done','Terminées'],['cancelled','Annulées']];
 const warned=output=>!!output?.lines?.some(l=>/\bwarning\b/i.test(l));
 // Un compte cliquable. Un second clic retire le filtre.
 function count(label,n,on,pick){
  const b=button(label+' · '+n,'','outline tr-count',pick);b.type='button';b.setAttribute('aria-pressed',String(on));b.title=on?'Tout afficher':'N’afficher que ces lignes';return b
 }
 // Le sélecteur dit quel poste a encore une tâche en cours, avant d’en changer.
 function followed(){for(const o of target.options)o.text=o.dataset.name+(o.selected&&state?.queue?.running?' · tâche en cours':'')}
 function renderTasks(s,data){
  const counts=data.counts||{},running=data.running?[data.running]:[],rows=k=>k==='running'?running:data[k]||[];
  const total=k=>k==='running'?running.length:counts[k]??'–',totals=sections.map(([k,label])=>label+' · '+total(k));
  history(s,'tasks',totals.join('  /  '));s.queue=data;followed();
  stamp.className='';
  const warnings=sections.flatMap(([k])=>rows(k)).filter(t=>warned(t.journal)).length;
  const chips=[...sections.map(([k,label])=>[k,label,total(k)]),['warn','Avertissements',warnings]].map(([k,label,n])=>count(label,n,s.part===k,()=>{s.part=s.part===k?'':k;fold('Queue',false);renderTasks(s,data)}));
  stamp.replaceChildren('Agent interrogé le ',dateNode(s.queueAt,{relative:false}),'  ',...chips.flatMap(b=>[b,' ']));
  const quiet=window.wxAttente.read(null,{uuid:data.uuid,at:s.queueAt,...data}).unpublished;
  hint.textContent=(data.truncated?'Historique de l’agent partiel. Les totaux incluent les tâches non affichées.':'Les tâches concernent le poste entier. Seuls les noms de paquets reconnus sont associés.')+
   (quiet?' '+plural(quiet,'extrait reçu mais non publiable','extraits reçus mais non publiables')+' : contenu inconnu.':'');
  replace(tasks,(fragment,line)=>{
   for(const [k,label] of sections){
    if(s.part&&s.part!=='warn'&&s.part!==k)continue;
    for(const row of rows(k)){
     if(s.part==='warn'&&!warned(row.journal))continue;
     const name=[label,'#'+row.id,row.kind,row.package].filter(Boolean).join(' · ');
     const dates=[['Création ',row.created],['Début ',row.started],['Fin ',row.finished]].filter(([,v])=>v).map(([label,v])=>[label,dateNode(v)]);
     const bar=box('tr-row'),progress=Number.isFinite(row.progress)?Math.max(0,Math.min(row.progress,100)):null;
     if(progress!==null){
      const meter=el('progress');meter.max=100;meter.value=progress;meter.setAttribute('aria-label',name);
      bar.append(meter)
     }
     if(dates.length)bar.append(sentence(el('small'),...dates));
     const reveal=()=>{filter.value=row.package;audit.value='';s.kind='';fold('Packages',false);renderLogs(s);const all=logs.querySelectorAll(':scope>details');if(all.length===1)all[0].open=true;logs.scrollIntoView({block:'nearest'})};
     if(row.package)bar.append(button('Voir le paquet','','link',reveal));
     if(['running','pending'].includes(k)&&can('cancelTask'))bar.append(...cancelling(s,row));
     const caption=name+(progress===null?'':' · '+progress+' %');
     const ref=taskRef(row);
     if(k==='running'||k==='pending'||s.last.has(ref)||key(row.package)&&key(row.package)===key(current().pkg))history(s,ref,caption);
     line(ref,[caption],box('',bar,log(row.journal,{at:row.started||row.created,open:row.package?reveal:files})),k==='running')
    }
   }
   if(!fragment.childElementCount&&s.part)fragment.append(el('small','','Aucune tâche affichée dans ce cas.'))
  })
 }
 // Les lignes masquées se lisent dans les fichiers du poste, avec les droits Windows du technicien.
 function files(){
  const {host}=current();if(!can('Journaux'))return window.wxFeatures.deny();
  quit(()=>{if(wxSource.selectTarget(host))show('Journaux')})
 }
 // File qui n’avance plus : un constat et deux lectures. Aucune purge ne part d’ici.
 function frozen(s,data){
  const id=key(data.uuid),got=window.wxAttente.read(marks.get(id),{uuid:data.uuid,at:s.queueAt,...data}),task=got.task||data.pending?.[0];
  marks.set(id,got.mark);
  stall.hidden=got.state!=='frozen'||!can('queueStall');
  if(stall.hidden){stall.replaceChildren();return}
  const contact=current().host.contact,see=button('Voir la tâche','logs','outline',()=>{
   s.part='';fold('Queue',false);renderTasks(s,data);
   const row=[...tasks.children].find(n=>n.dataset.ref===taskRef(task));if(!row)return;
   row.open=true;row.scrollIntoView({block:'center'});row.querySelector('summary').focus({preventScroll:true})
  });
  stall.replaceChildren(el('strong','',got.title),el('span','',got.detail),sentence(el('span'),'Type : '+(text(task?.kind)||'inconnu'),['Dernier contact du poste : ',contact?dateNode(contact):'inconnu']),
   box('actions',...(task?[see]:[]),button('Vérifier la file','scan','outline',()=>{fold('Queue',false);check.open=true;inspect();check.scrollIntoView({block:'nearest'})})))
 }
 // Six lectures à la suite. Une lecture refusée laisse sa ligne inconnue et n’arrête pas les autres.
 async function inspect(){
  const s=state;if(!valid(s)||s.waiting||locked())return;
  if(!can('queueStall'))return window.wxFeatures.deny();
  const {host,pkg}=current(),name=pkg||text(s.queue?.running?.package||s.queue?.pending?.[0]?.package),got={};let stopped=false;
  clearTimeout(timer);s.waiting='check';working(true);
  const ask=(action,params)=>new Promise(done=>{
   if(!valid(s)||!send(action,params,{direct:true,quiet:true,own:true,drop(){stopped=true;done(null)},reply(r,q){
    // Un arrêt demandé vaut pour la suite : les points non lus restent inconnus.
    if(q?.stopping)stopped=true;
    const d=r.data||{};if(r.closed===true||d.closed===true){done(null);wxSource.expire(r);return}
    done(r.ok&&!d.error?d:null)
   }}))done(null)
  });
  const api=(op,more={})=>ask('Api',{op,arg:host.uuid,revision:s.revision,...more});
  const points=[
   ['réponse du serveur sur ce poste',async()=>{const d=await api('inventory'),w=d?.tree?.wapt;if(!d)return;const reach=wxFormat.state(w?.reachable??host.reachable,'reach');got.reachable=reach.known?reach.tone==='ok':null;got.contact=wxFormat.instant(d.contact||host.contact)?.time}],
   ['service WAPT du poste',async()=>{const d=wxSource.isLocal()?null:await ask('Service',{target:host.fqdn||host.name}),v=key(d?.state);got.service=v==='en cours d’exécution'||(/arrêté/.test(v)?false:null)}],
   ['file de l’agent',async()=>{const d=await api('tasks',{signed:signed.checked});got.file=key(d?.uuid)===key(host.uuid)}],
   ['catalogue',async()=>{const d=name&&await api('catalog',{arg:''});got.catalog=Array.isArray(d?.packages)?d.packages.some(p=>key(p.name)===key(name)):null}],
   ['client WAPT de ce PC',async()=>{const d=await ask('Admin',{op:'Capabilities'});got.client=typeof d?.available==='boolean'?d.available:null}]
  ];
  for(const [label,run] of points){
   if(stopped)break;
   if(!valid(s)||s.waiting!=='check')return;
   checkList.replaceChildren(el('small','','Lecture · '+label+'…'));await run()
  }
  if(!valid(s)||s.waiting!=='check')return;
  s.waiting='';working(false);
  const list=el('ul');
  for(const r of wxAttente.checklist(got)){
   const li=el('li');li.append(el('span','tag'+({ok:' ok',no:' bad'}[r.state]||''),{ok:'OK',no:'Non'}[r.state]||'Inconnu'),el('strong','',r.title+(r.key==='catalog'&&name?' · '+name:'')),el('span','',r.key==='catalog'&&!name?'Aucun paquet à chercher':r.text));list.append(li)
  }
  checkList.replaceChildren(readNode(Date.now()),list,window.wxEchecs?.steps(advise(got),{host,pkg:name,leave:quit})||'');next()
 }
 // Où agir selon le premier point qui bloque. La réparation garde son propre écran et sa confirmation.
 function advise(got){
  const go=(text,view,label)=>({text,go:{view,label}});
  return [got.reachable===false&&go('Le poste ne répond pas au serveur. Vérifiez sa connexion.','Ping','Ouvrir Ping'),got.service===false&&go('Le service de l’agent est arrêté. Son démarrage se confirme dans sa page.','Service','Ouvrir Service WAPT'),
   got.catalog===false&&go('Ce paquet n’est plus au catalogue. L’agent ne peut pas le télécharger.','Depot','Ouvrir le dépôt'),got.client===false&&go('Le client WAPT de ce PC est à vérifier avant tout envoi.','ClientWapt','Ouvrir Client WAPT'),
   got.file===false&&go('La file reste illisible. Lisez les journaux sur le poste.','Journaux','Ouvrir les journaux')].filter(Boolean)
 }
 // Une seule demande par tâche. Rust relit la file avant l’envoi et refuse aussi une seconde demande.
 function cancelling(s,row){
  const uuid=current().host.uuid,id=key(uuid)+' '+taskRef(row),told=asked.get(id);
  if(told)return [el('small','tr-cancel tr-note',told)];
  const b=button('Annuler cette tâche…','close','outline tr-cancel',()=>{
   if(!valid(s)||s.waiting||locked()||asked.has(id))return;
   if(!can('cancelTask'))return window.wxFeatures.deny();
   clearTimeout(timer);
   const mark=(text,again)=>{asked.set(id,text);if(state===s&&s.queue)renderTasks(s,s.queue);if(again&&valid(s))read(true)};
   if(!send('Admin',{op:'cancelTask',uuid,revision:s.revision,task:row.id,created:row.created},{direct:true,prompt:'Contrôle de la tâche n° '+row.id+'…',drop:next,reply(r){
    const d=r.data||{},said=text(r.ok?d.message:r.error)||'Annulation non terminée.';
    if(r.closed===true||d.closed===true){wxSource.expire(r);return}
    if(state===s)history(s,'cancel:'+id,said);
    if(r.ok){notice(said,d.verified?'ok':'warn');mark(d.verified?'Annulée, file relue.':'Annulation demandée à '+clock()+'. '+said,true);return}
    // Rien n’est parti, ou le serveur a refusé : une nouvelle demande reste possible.
    if(['none','refused'].includes(r.effect)||r.decision==='cancelled'){if(r.decision!=='cancelled')notice(said,'error');next();return}
    notice(said,'warn');mark('Résultat inconnu à '+clock()+'. Cette annulation ne sera pas renvoyée. '+said,true)
   }}))next()
  });
  b.type='button';b.dataset.write='';
  if(!Number.isSafeInteger(row.id)||!text(row.created)){b.disabled=true;b.dataset.why='Cette tâche n’a pas de numéro et de date sûrs.'}
  return [b]
 }
 const judged={error:row=>row.status==='ERROR'||row.audit==='ERROR',warn:row=>row.audit==='WARNING'||warned(row.installOutput)||warned(row.auditOutput)};
 // La tâche de ce paquet dans la file, sinon les fichiers du poste.
 function origin(s,name){
  const tasksOf=[s.queue?.running,...['errors','pending','done','cancelled'].flatMap(k=>s.queue?.[k]||[])],row=tasksOf.find(t=>t&&key(t.package)===key(name));
  if(!row)return files();
  s.part='';fold('Queue',false);renderTasks(s,s.queue);
  const line=[...tasks.children].find(n=>n.dataset.ref===taskRef(row));if(line){line.open=true;line.scrollIntoView({block:'nearest'});line.querySelector('summary').focus({preventScroll:true})}
 }
 function renderLogs(s){
  // Sans relevé, un filtre n’a rien à trier. Le motif de l’échec reste seul à l’écran.
  if(!s.readAt)return;
  const q=key(filter.value);
  const items=s.records.filter(row=>(!q||key(row.name).includes(q))&&(!audit.value||
   (audit.value==='output'?row.auditOutput?.lines?.length:row.audit===audit.value))&&(!s.kind||judged[s.kind](row)));
  kinds.replaceChildren(...[['','Paquets'],['warn','Avertissements'],['error','Erreurs']].map(([k,label])=>count(label,k?s.records.filter(judged[k]).length:s.records.length,!!k&&s.kind===k,()=>{
   s.kind=s.kind===k?'':k;if(!k){filter.value='';audit.value=''}fold('Packages',false);renderLogs(s)})));
  sentence(summary,items.length+' sur '+s.records.length+' lignes de paquets',s.readAt&&['lu le ',dateNode(s.readAt)]);
  replace(logs,(fragment,line)=>{
   if(!items.length)fragment.append(el('small','','Aucun paquet correspondant dans ce relevé. Une absence ne confirme aucun résultat.'));
   const seen=new Map();
   for(const row of items.slice(0,s.limit)){
    const name=text(row.name)||'Nom absent';
    const id=JSON.stringify([key(name),row.version]),index=seen.get(id)||0;seen.set(id,index+1);
    const exact=q&&key(name)===q;
    const label=[name,row.version,row.status?stateNode(row.status,'package'):'État absent',time(row.date),row.audit&&['Audit ',stateNode(row.audit,'audit')]];
    const content=box('tr-pair',box('tr-install',el('b','','Installation'),log(row.installOutput,{at:row.date,open:()=>origin(s,name)})));
    if(row.audit||row.auditDate||row.auditOutput){
     content.append(box('tr-audit',sentence(el('b'),'Dernier audit',row.audit&&stateNode(row.audit,'audit'),time(row.auditDate)),log(row.auditOutput,{at:row.auditDate,open:files})))
    }
    const failed=row.status==='ERROR'||row.audit==='ERROR',host=current().host,sheet={package:name,version:row.version,date:wxFormat.instant(row.date)?.time,read:true,cause:row.cause,status:word(row.status,'package'),audit:row.audit?word(row.audit,'audit'):''};
    const bottom=box('actions',...(can('failureHelp')?[button('Copier le diagnostic…','copy','outline ec-digest',()=>window.wxEchecs.digest(host,sheet,(row.installOutput?.lines?.length?row.installOutput:row.auditOutput)?.lines||[]))]:[]));
    content.append(bottom);
    const help=failed&&window.wxEchecs?.verify(window.wxErreurs.advice(row.cause?.key||'unknown'),{host,pkg:name,leave:quit,queue:()=>{s.part='';fold('Queue',false);if(s.queue)renderTasks(s,s.queue);folds.Queue.toggle.scrollIntoView({block:'nearest'});folds.Queue.toggle.focus({preventScroll:true})}});
    if(help){help.dataset.ref='verify '+id+index;content.append(help)}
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
 const LATE=600000;
 // Un échec met le suivi en pause. Le dernier relevé reste, et un clic relance.
 function halt(area,reason){
  working(false);toggle(true);area.className='tr-note';
  window.wxCoupure.failure(area,reason,()=>toggle(false))
 }
 // Sans serveur, la lecture suivante échouerait aussi. Un agent muet a son propre repli.
 const unreachable=new Set(['session','limited','network','dns','tls']);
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
  const finish=s.finish;s.waiting='';s[q.op==='tasks'?'failure':'reason']=text(q.error);
  if(q.status==='cancel'){working(false);toggle(true);stamp.textContent='Lecture interrompue. Relevé non actualisé.';return}
  if(unreachable.has(q.cause)){halt(stamp,q.error);return}
  // Laisser le gestionnaire de session traiter une éventuelle déconnexion.
  setTimeout(()=>{if(valid(s)&&s.finish===finish)finish(null)},0)
 });
 function read(manual){
  const s=state;
  if(!valid(s)||s.waiting||!manual&&(s.paused||document.hidden))return;
  if(locked()){next();return}
  if(window.wxCoupure.lost()){halt(stamp,'Le suivi demande une session WAPT.');return}
  clearTimeout(timer);working(true);s.reason='';stamp.className='';stamp.textContent='Interrogation de l’agent…';
  const {host,pkg}=current();
  function packages(){
   load(s,'tracking',data=>{
    if(data&&Array.isArray(data.packages)){
     s.records=data.packages;s.readAt=Date.now();
     message.className='';message.textContent=data.warning||'';
     for(const row of s.records){
      if(pkg&&key(row.name)!==key(pkg))continue;
      if(!pkg&&!['RUNNING','ERROR','PENDING'].includes(row.status)&&!s.last.has('pkg:'+key(row.name)))continue;
      history(s,'pkg:'+key(row.name),[row.name,row.version,word(row.status,'package'),row.date&&wxFormat.date(row.date,{relative:false})].filter(Boolean).join(' · '))
     }
     renderLogs(s)
    }else{
     halt(message,['Lecture des journaux impossible.',s.reason,s.records.length?'Dernier relevé conservé.':''].filter(Boolean).join(' '));return
    }
    working(false);next()
   })
  }
  function inventory(){
   load(s,'inventory',data=>{
    const id=key(host.uuid);if(!mute.has(id))mute.set(id,Date.now());
    const since=Date.now()-mute.get(id),late=since>=LATE;
    s.queue=null;followed();stall.hidden=true;tasks.replaceChildren();stamp.className='tr-note'+(late?' tr-late':'');
    stamp.replaceChildren('File en direct inaccessible. '+(s.failure?s.failure+' ':'')+(!signed.checked?'Certains agents exigent la signature du client WAPT. ':'')+(data?'Dernier relevé du serveur · ':'Activité inconnue.'),
     data?time(data.tree?.wapt?.status_updated_on)||'date inconnue':'');
    if(late)stamp.prepend(el('strong','','Aucune lecture de la file n’a abouti depuis '+window.wxAttente.span(since)));
    // Le suivi relit le relevé du serveur. Un clic retente la file elle-même.
    stamp.append(box('actions',button('Relire la file','rotate','outline',()=>read(true)),...(can('queueStall')?[button('Vérifier les causes','scan','outline',()=>{fold('Queue',false);check.open=true;inspect();check.scrollIntoView({block:'nearest'})})]:[])));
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
   s.queueAt=Date.now();s.partial=false;mute.delete(key(host.uuid));renderTasks(s,data);frozen(s,data);packages()
  })
 }
 function choose(){
  reset();const {host,pkg}=current();
  identity.textContent=[host.fqdn||host.name,'UUID '+host.uuid,pkg].filter(Boolean).join(' · ');
  filter.value=pkg;if(!docked)panel.scrollTop=0;
  // Sur un petit écran, les deux parties s’ouvrent repliées : leur en-tête donne déjà les comptes.
  const small=innerHeight<800;fold('Queue',small);fold('Packages',small&&!pkg);
  shownTarget=target.selectedIndex;followed();read(true)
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
  for(const [i,{host,pkg}] of items.entries()){const o=new Option((i+1)+' / '+items.length+' · '+(host.name||host.fqdn||host.uuid)+(pkg?' · '+pkg:''),i);o.dataset.name=o.text;target.add(o)}
  pause.lastElementChild.textContent='Pause';pause.setAttribute('aria-pressed','false');
  return true
 }
 signed.onchange=()=>read(true);target.onchange=()=>{const wanted=target.selectedIndex;target.selectedIndex=shownTarget;leave(()=>{target.selectedIndex=wanted;choose()})};schedule.onchange=next;audit.onchange=filter.oninput=()=>{if(state)renderLogs(state)};
 document.addEventListener('visibilitychange',next);
 window.wxTracking={open,dock,docked:()=>!!docked};
 for(const [id,anchor] of [['Logs',$('openLogs')],['Service',document.querySelector('[data-job="Service"]')]]){
  const b=cmd('From'+id,'File et journaux','logs',()=>open(wxSource.findHost().length===1?wxSource.findHost():[]),'outline');
  b.dataset.pc='';anchor?.after(b)
 }
})();
