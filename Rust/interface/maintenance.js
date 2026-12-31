;(()=>{
 'use strict';
 // Service, cache, journaux et redémarrage d’un même poste : une ligne commune datée, des listes triables,
 // une file vérifiée sans bloquer et des noms proposés pour le poste cible. Rust lit et modifie.
 const F=window.wxFormat,P=window.wxPanneau,O=window.wxOutils;
 const clean=v=>v==null?'':String(v).trim(),can=key=>window.wxFeatures?.can(key)!==false,known=n=>typeof n==='number'&&Number.isFinite(n);
 const small=text=>el('small','',text),tag=(tone,text)=>el('span',('tag '+tone).trim(),text);
 // Redessiner garde le clavier où il était.
 const still=run=>{const id=document.activeElement?.id;run();if(id&&document.activeElement?.id!==id)$(id)?.focus({preventScroll:true})};
 const pair=(...nodes)=>{const box=el('div','mt-pair');box.append(...nodes.filter(Boolean));return box};
 const act=(id,label,img,cls,run)=>{const b=button(label,img,cls,()=>{if(!locked())run()});b.type='button';b.id=id;return b};
 document.head.append(el('style','',[
  '#mtLine{padding:0}#mtLine .pn-facts{display:flex;flex-wrap:wrap;gap:0}#mtLine .pn-facts>div{flex:1 1 108px;background:none;border-radius:0;padding:10px 14px}#mtLine .pn-facts>div:nth-child(3){flex:1.9 1 200px}#mtLine .pn-facts>div+div{border-left:1px solid var(--line)}',
  '#mtLine .pn-facts dd{font-size:13px}.mt-pair{display:flex;flex-wrap:wrap;align-items:center;gap:4px 8px}',
  '.mt-files{--tw-height:min(48vh,460px)}.mt-files .tag{padding:2px 8px;font-size:11px}#cacheLimit{width:auto;min-height:30px;padding:3px 28px 3px 9px}',
  '#svcNote{display:flex;flex-wrap:wrap;align-items:center;gap:8px 12px}#svcNote>div{flex:1 1 260px}#hrsFold{white-space:nowrap}#hoursDesk .title-row p{margin:2px 0 0}',
  '#tgList{position:fixed;z-index:70;padding:5px;border:1px solid var(--line);border-radius:11px;background:var(--wx-raised,var(--surface));box-shadow:0 14px 34px rgb(12 30 60/.2)}#tgList[hidden]{display:none}',
  '#tgList [role=option]{display:flex;justify-content:space-between;gap:4px 14px;padding:7px 10px;border-radius:7px;cursor:pointer;color:var(--ink);font-size:13px}#tgList [role=option] small{color:var(--secondary);text-align:right}',
  '#tgList [aria-selected=true]{background:var(--wx-hover)}#tgList [aria-selected=true] strong{color:var(--blue)}#tgList>small{display:block;padding:6px 10px 3px;color:var(--secondary)}'
 ].join('\n')));

 // Les listes lues restent dans la fenêtre, par poste et par source. Un autre compte Windows les efface.
 const kept=new Map(),me=()=>clean(O.record()?.uuid||pc()).toLowerCase();
 const slot=(id,other)=>id==='Journaux'&&other?'Journaux WXQ':id;
 const reading=id=>kept.get(me())?.[slot(id,wxq)]||null;
 function keep(name,data){
  const key=me(),shelf={...kept.get(key),[name]:data&&{data,at:Date.now()}};
  kept.delete(key);kept.set(key,shelf);while(kept.size>30)kept.delete(kept.keys().next().value)
 }

 // Une ligne pour les trois vues : le poste, son agent, son dernier contact et l’heure de chaque lecture.
 const line=el('section','card');line.id='mtLine';line.setAttribute('aria-label','Poste et lectures de cette page');
 let service=0,limit=5,queue=null,queueTimer=0,home='';
 function strip(){
  const h=O.record(),at={Service:service,Cache:reading('Cache')?.at,Journaux:reading('Journaux')?.at},told=$('ivActivity')?.querySelector('p');
  // Le poste, son agent et son contact ne se lisent qu’une fois par écran.
  if(told)told.hidden=!!h;
  line.replaceChildren(P.facts([['Poste',h?.name||pc()],['Agent WAPT',h?.version],['Dernier contact',h?.contact?F.dateNode(h.contact):''],
   ...[['Service','Service'],['Cache','Cache'],['Journaux',wxq?'Rapports WXQ':'Journaux']].filter(([id])=>can(id)).map(([id,label])=>[label,at[id]?F.readNode(at[id]):'Pas encore lu'])]))
 }
 function place(page){
  if(!['Service','Cache','Journaux'].includes(page))return;
  const access=$('accessBar'),holder=$(page);
  if(access?.parentElement===holder)access.after(line);else holder.prepend(line)
 }

 // Cache et journaux : la même liste, triée ici sur ce qui est déjà lu.
 function shelf(id,prefix,remark,facts){
  const box=$(prefix+'Files'),first=small('Sans analyse préalable'),head=el('div','stack'),foot=el('div','stack');
  first.id=prefix+'First';$(prefix+'Path').parentElement.querySelector(id==='Cache'?'[data-job=OpenCache]':'#openLogs').after(first);
  let item=null,last=null;
  const share=r=>!known(r.size)||item.data.unread||!item.data.bytes?'':r.size/item.data.bytes<.01?'Moins de 1 % du volume':F.number(100*r.size/item.data.bytes)+' % du volume';
  const said=r=>!known(r.size)?'':r.size===0?'Vide':[share(r),remark(r,item)].filter(Boolean).join(' · ');
  const grid=window.wxTableau.create({id:prefix+'List',label:id==='Cache'?'Paquets du cache':'Fichiers journaux',rowLabel:r=>r.name,sort:{key:'at',order:-1},onCopy:rows=>send('Copy',{text:grid.text(rows)}),
   columns:[{key:'name',title:'Fichier',pinned:true,max:460,value:r=>r.name},{key:'size',title:'Taille',type:'number',value:r=>r.size,text:r=>known(r.size)?F.bytes(r.size):'',max:120},
    {key:'at',title:'Modifié',value:r=>r.at,text:r=>known(r.at)?F.date(r.at):'',cell:(r,td)=>td.append(F.dateNode(r.at))},{key:'said',title:'Analyse',value:said}]});
  grid.root.classList.add('mt-files');box.replaceChildren(head,grid.root,foot);
  return function draw(){
   item=reading(id);const d=item?.data,rows=Array.isArray(d?.rows)?d.rows:null;
   set(prefix+'Path',clean(d?.path));first.hidden=!!item||!pc();
   head.replaceChildren(...facts(item));
   if(d?.unread)head.append(el('div','note warning',F.plural(d.unread,'fichier n’a pas donné sa taille','fichiers n’ont pas donné leur taille')+'. Le volume est un minimum.'));
   grid.root.hidden=!rows?.length;if(rows?.length&&rows!==last)grid.setData(rows);last=rows;
   foot.replaceChildren(...(!item?[el('p','',pc()?'Aucune lecture de ce dossier dans cette fenêtre.':'Indiquez d’abord un poste en haut de la fenêtre.')]:
    rows&&!rows.length&&!d.count?[el('p','',id==='Cache'?'Aucun paquet dans ce dossier.':'Aucun fichier dans ce dossier.')]:
    !rows?[el('p','','Relancez l’analyse pour voir les fichiers restants.')]:d.count>rows.length?[small('Les '+F.number(rows.length)+' fichiers les plus récents sur '+F.number(d.count)+' sont affichés.')]:[]))
  }
 }
 const volume=d=>(d.unread?'Au moins ':'')+F.bytes(d.bytes);
 const lone=rows=>{const n=new Map();for(const r of rows||[]){const k=r.name.split('_')[0].toLowerCase();n.set(k,(n.get(k)||0)+1)}return n};
 let twins=new Map();

 // Au-delà du seuil choisi, le cache est à vérifier. Le vidage part seulement de l’inventaire affiché.
 const choice=el('select');choice.id='cacheLimit';choice.setAttribute('aria-label','Volume à partir duquel le cache est à vérifier');
 for(const n of [1,2,5,10,20])choice.add(new Option(n+' Gio',n));
 choice.onchange=()=>{limit=Number(choice.value);window.wxSaveStyle({cacheLimit:limit});draw()};
 function erase(){
  const {data}=reading('Cache');
  send('PurgeCache',{seen:{path:data.path,count:data.count,bytes:data.bytes}},{direct:true,prompt:'Préparation du vidage…',reply(r){
   const left=r.data?.left;
   // Le volume restant vient d’être relu par Rust. La liste des fichiers, elle, ne vaut plus rien.
   if(left)keep('Cache',{path:data.path,...left,rows:left.count?null:[],unread:0});else if(r.effect!=='none')keep('Cache',null);
   draw();
   if(r.ok)notice([clean(r.data.message),left?'Volume relu : '+F.bytes(left.bytes)+'.':clean(r.data.warning)].filter(Boolean).join(' '),r.data.Partial||!left?'warn':'ok');
   else notice(clean(r.error)||'Vidage interrompu.','error')
  }})
 }
 const cache=shelf('Cache','cache',r=>{const n=twins.get(r.name.split('_')[0].toLowerCase());return n>1?n+' fichiers de ce paquet':''},item=>{
  const d=item?.data,why=!d?'Analysez d’abord le cache.':window.wxSource?.isLocal?.()?'Réservé à un poste distant.':d.unread?'Une partie du cache n’a pas été lue. Relancez l’analyse.':!d.count?'Ce cache est déjà vide.':!d.rows?'Relancez l’analyse avant un nouveau vidage.':'';
  const purge=P.write('Vider le cache…','trash',erase,{reason:why,cls:'danger'}),bar=el('div','actions'),mark=el('label','mt-pair');purge.id='cachePurge';
  twins=lone(d?.rows);choice.value=String(limit);mark.append(small('À vérifier au-delà de'),choice);bar.append(...(can('cachePurge')?[purge]:[]),mark);
  const heavy=d&&d.bytes>limit*2**30;
  return [P.facts([['Volume',d?pair(volume(d),heavy&&tag('warn','À vérifier')):''],['Paquets',d?F.number(d.count):''],['Fichier le plus ancien',known(d?.oldest)?F.dateNode(d.oldest):'']]),bar]
 });
 // Un journal modifié peu avant la lecture est sans doute celui que l’agent écrit.
 const logs=shelf('Journaux','logs',(r,item)=>known(r.at)&&item.at-r.at<600000?'Écrit récemment':'',item=>{
  const d=item?.data;return d?[P.facts([['Volume',volume(d)],['Fichiers',F.number(d.count)],['Fichier le plus ancien',known(d.oldest)?F.dateNode(d.oldest):'']])]:[]
 });

 // La file vient du relevé WAPT. Elle avertit avant un redémarrage du service, elle ne l’empêche pas.
 const note=$('svcNote'),mood=el('span'),said=el('div'),check=act('svcQueue','Vérifier la file','list','outline',askQueue);
 function askQueue(){
  O.review('inventory','Lecture de la file WAPT de '+pc()+'…',({queue:q={}},why)=>{
   if(why)return;
   queue={at:Date.now(),quiet:q.state==='quiet',age:q.ageSeconds,text:clean(q.message)||'Activité inconnue.'};
   clearTimeout(queueTimer);queueTimer=setTimeout(()=>{queue=null;drawQueue()},120000);
   drawQueue();notice(queue.text,queue.quiet?'ok':'warn')
  })
 }
 function drawQueue(){
  const age=known(queue?.age)&&queue.age>=0?'Relevé de '+(queue.age<60?queue.age+' s':F.number(Math.floor(queue.age/60))+' min')+' au moment de la lecture. ':'';
  note.classList.toggle('warning',!queue?.quiet);check.hidden=!can('queueCheck')||!can('Inventaire');mood.replaceChildren(icon(queue?.quiet?'ok':'alert'));
  said.replaceChildren(queue?queue.text+' '+age+(queue.quiet?'Une tâche peut commencer après la lecture.':'Un redémarrage du service peut interrompre une installation.'):
   'File WAPT non vérifiée. Vérifiez qu’aucune installation n’est en cours avant de redémarrer le service.');
  if(queue)said.append(' ',F.readNode(queue.at));
  const why=O.blocked();check.disabled=!!why;if(why)check.dataset.why=why;else delete check.dataset.why;
 }
 said.setAttribute('role','status');note.replaceChildren(mood,said,check);

 // Les horaires se replient. Le résumé garde le mode, la durée et la révision préparée.
 const desk=$('hoursDesk'),hours=el('div','stack'),brief=el('p'),fold=act('hrsFold','Afficher','down','outline',()=>open(hours.hidden));
 hours.id='hrsBody';brief.id='hrsBrief';hours.append(...[...desk.children].slice(1));desk.append(hours);
 const corner=el('div','actions');corner.append(desk.querySelector('.tag.blue'),fold);
 fold.setAttribute('aria-controls','hrsBody');desk.firstElementChild.append(corner);desk.querySelector('.title-row p').after(brief);
 function open(on){hours.hidden=!on;fold.setAttribute('aria-expanded',String(on));fold.lastChild.textContent=on?'Replier':'Afficher';plan()}
 function plan(){set('hrsBrief',[$('hrsAlways').getAttribute('aria-pressed')==='true'?'Toujours actif':'Par créneaux',$('hrsTotal').textContent,'révision '+(val('hrsRelease')||'–')].join(' · '))}
 window.addEventListener('wxHours',plan);

 // Redémarrage : le réseau peut revenir sans que WAPT ait revu le poste. Chaque constat garde sa source et son heure.
 const proof=el('div','stack'),net=act('rebootNet','Tester le réseau','wave','outline',()=>O.network((ping,why,doubt)=>{
  const note=small(why||(doubt?' · '+doubt:''));if(!why)note.prepend(F.readNode(Date.now()));
  seen={...seen,net:ping,netNote:note};drawProof()
 }));
 function boot(){
  O.review('inventory','Lecture du dernier démarrage connu de WAPT…',(data,why)=>{
   // Le démarrage arrive avec les mesures du poste, plus souvent que l’inventaire complet.
   const {last_bootup_time,updated_on}=data.tree?.host_metrics||{},raw=clean(last_bootup_time);
   seen={...seen,boot:raw,bootNote:why||(raw?'Relevé WAPT du '+F.date(updated_on||data.inventory||data.contact,{relative:false}):'Date absente du relevé WAPT.')};
   drawProof();if(!why)notice(raw?'Dernier démarrage connu de WAPT lu.':seen.bootNote,raw?'ok':'warn')
  })
 }
 const constat=el('div'),tests=el('div','actions');net.dataset.pc='';tests.append($('checkBoot'),net);
 proof.append(constat,tests,small('Un retour du réseau ne prouve pas un redémarrage. WAPT connaît la date après le prochain contact de l’agent.'));
 let seen={};proof.id='rebootProof';$('rebootStatus').after(proof);
 function drawProof(){
  // L’horloge du poste peut différer de quelques minutes. Juste avant la demande, rien ne se conclut.
  const start=F.instant(seen.boot),gap=seen.since&&start&&!Number.isNaN(start.time)?start.time-seen.since:null;
  const by=n=>n instanceof Node?n:n?small(n):null;
  constat.replaceChildren(P.facts([['Retour du réseau',seen.net?pair(seen.net,by(seen.netNote)):seen.back?pair(F.dateNode(seen.back),small('Observé pendant le suivi.'),seen.netNote&&small('Dernier essai : '+seen.netNote.textContent)):pair('–',by(seen.netNote)||small('Non observé dans cette fenêtre.'))],
   ['Dernier démarrage connu de WAPT',seen.boot?pair(F.dateNode(seen.boot),gap!==null&&tag(gap>0?'ok':'warn',gap>0?'Après votre demande':gap<-300000?'Avant votre demande':'Trop proche de votre demande pour conclure'),by(seen.bootNote)):pair('–',by(seen.bootNote)||small('Non lu dans cette fenêtre.'))]]))
 }

 // Huit noms du relevé au plus. Aucune lecture ne part : le choix remplit le champ, rien d’autre.
 const input=$('target'),list=el('div');list.id='tgList';list.hidden=true;list.setAttribute('role','listbox');list.setAttribute('aria-label','Postes du relevé');
 for(const [k,v] of [['role','combobox'],['aria-autocomplete','list'],['aria-controls','tgList'],['aria-expanded','false']])input.setAttribute(k,v);
 document.body.append(list);
 let offers=[],active=-1;
 const lower=v=>clean(v).toLowerCase();
 function match(text){
  const q=lower(text),ranks=[[],[],[]];let total=0;
  if(!q)return {rows:[],total};
  for(const h of window.wxSource?.current()?.hosts||[]){
   const name=lower(h.name),dns=lower(h.fqdn);if(!name&&!dns)continue;
   const rank=name.startsWith(q)||dns.startsWith(q)?0:name.includes(q)?1:q.length>3&&clean(h.ip).split(/[ ,;|]+/).some(ip=>ip.startsWith(q))?2:-1;
   if(rank<0)continue;
   total++;if(ranks[rank].length<8)ranks[rank].push(h)
  }
  const rows=ranks.flat().slice(0,8);
  // Le nom complet est déjà écrit : il ne reste rien à proposer.
  return total===1&&[lower(rows[0].name),lower(rows[0].fqdn)].includes(q)?{rows:[],total:0}:{rows,total}
 }
 function mark(i){
  active=i;[...list.querySelectorAll('[role=option]')].forEach((n,k)=>n.setAttribute('aria-selected',String(k===i)));
  if(i<0)input.removeAttribute('aria-activedescendant');else input.setAttribute('aria-activedescendant','tgOption'+i)
 }
 function shut(){if(list.hidden)return;list.hidden=true;list.replaceChildren();offers=[];input.setAttribute('aria-expanded','false');mark(-1)}
 function offer(){
  const {rows,total}=can('targetHints')&&!locked()&&document.activeElement===input?match(input.value):{rows:[]};
  if(!rows.length)return shut();
  offers=rows;list.replaceChildren(...rows.map((h,i)=>{
   const n=el('div'),state=F.state(h.reachable,'reach').text;n.id='tgOption'+i;n.setAttribute('role','option');n.title=clean(h.fqdn);
   n.append(el('strong','',clean(h.name)||clean(h.fqdn)),small([clean(h.site)||'Site inconnu',state,F.state(h.status,'host').text].join(' · ')));
   n.onmousedown=e=>e.preventDefault();n.onclick=()=>pick(i);n.onmousemove=()=>{if(active!==i)mark(i)};return n
  }));
  if(total>rows.length){const more=small('Encore '+F.plural(total-rows.length,'poste','postes')+'. Continuez à écrire.');more.setAttribute('role','presentation');list.append(more)}
  const at=input.closest('.target-wrap').getBoundingClientRect(),width=Math.min(innerWidth-16,Math.max(at.width,330));
  Object.assign(list.style,{left:Math.max(8,Math.min(at.left,innerWidth-width-8))+'px',top:at.bottom+5+'px',width:width+'px'});
  list.hidden=false;input.setAttribute('aria-expanded','true');mark(-1)
 }
 function pick(i){const h=offers[i];shut();if(h&&!locked())window.wxSource.selectTarget(h)}
 input.addEventListener('input',offer);input.addEventListener('blur',shut);
 // Avant les autres écouteurs du champ : Entrée choisit le nom surligné au lieu de lancer une lecture.
 input.addEventListener('keydown',e=>{
  if(e.isComposing||e.ctrlKey||e.altKey||e.metaKey)return;
  const step=e.key==='ArrowDown'?1:e.key==='ArrowUp'?-1:0;
  if(step){if(list.hidden)offer();if(list.hidden)return;e.preventDefault();const n=offers.length;mark(active<0?(step>0?0:n-1):(active+step+n)%n)}
  else if(e.key==='Enter'&&active>=0){e.preventDefault();e.stopImmediatePropagation();pick(active)}
  else if(e.key==='Escape'&&!list.hidden){e.preventDefault();e.stopPropagation();shut()}
  else if(e.key==='Enter')shut()
 },true);
 for(const event of ['resize','wxPage'])window.addEventListener(event,shut);

 const draw=()=>still(()=>{strip();cache();logs();drawQueue();drawProof()});
 // Après les autres vues : la carte d’activité se range elle aussi sous le compte.
 window.addEventListener('wxPage',e=>queueMicrotask(()=>{place(e.detail);draw()}));
 window.addEventListener('wxTarget',()=>{
  if(document.activeElement!==input)shut();
  service=0;clearTimeout(queueTimer);queue=null;if(home!==pc().toLowerCase()){home=pc().toLowerCase();seen={}}draw()
 });
 window.addEventListener('wxCredentialsChanged',()=>{kept.clear();service=0;draw()});
 for(const event of ['wxData','wxClear','wxLogout','wxFeaturesChanged'])window.addEventListener(event,()=>queueMicrotask(()=>{if(event!=='wxFeaturesChanged'){clearTimeout(queueTimer);queue=null}draw()}));
 window.addEventListener('wxPrefs',({detail})=>{const n=detail?.cacheLimit;if([1,2,5,10,20].includes(n)){limit=n;draw()}});
 window.wxMaintenance=Object.freeze({draw,boot,
  read(id,data,other){
   if(id==='Service')service=Date.now();else keep(slot(id,other),data);
   draw();if(id!=='Service')P.raise($(id==='Cache'?'cacheFiles':'logsFiles').closest('.card'))
  },
  // Une demande perdue a peut-être atteint le poste : son heure sert encore à comparer le démarrage.
  restarted(r,since){if(r.ok||r.effect==='uncertain')seen={since,back:r.data?.back||0};drawProof()}});
 open(false);draw()
})();
