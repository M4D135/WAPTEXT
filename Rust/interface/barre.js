;(()=>{
 'use strict';
 // Barre d’état permanente et messages de la session. Tout reste en mémoire et part
 // avec la fenêtre. Une valeur inconnue s’affiche « – », jamais zéro.
 const DASH='–',LIMIT=200;
 const kinds={info:['Information','info'],ok:['Terminé','ok'],warn:['À vérifier','alert'],error:['Erreur','alert']};
 const can=key=>window.wxFeatures?.can(key)!==false;
 const clean=v=>String(v??'').trim(),num=n=>n.toLocaleString('fr-FR'),two=n=>String(n).padStart(2,'0');
 const footer=$('footer'),bar=el('div'),panel=el('div');

 // Une horloge en retard ne donne jamais de durée négative.
 function spent(ms){
  const s=Math.max(0,Math.floor(ms/1000)),m=Math.floor(s/60);
  return s<60?s+' s':m<60?m+' min '+two(s%60)+' s':Math.floor(m/60)+' h '+two(m%60)+' min'
 }
 function age(ms){
  const m=Math.max(0,Math.floor(ms/60000)),h=Math.floor(m/60);
  return m<1?'à l’instant':m<60?'il y a '+m+' min':h<24?'il y a '+h+' h '+two(m%60):'il y a '+Math.floor(h/24)+' j'
 }
 function moment(stamp){
  const d=clean(stamp).match(/^(\d{2})\/(\d{2})\/(\d{4})[ T](\d{2}):(\d{2})(?::(\d{2}))?/);
  return d?+new Date(+d[3],d[2]-1,+d[1],+d[4],+d[5],+(d[6]||0)):Date.parse(clean(stamp))
 }

 // 1. Barre
 bar.id='wxBar';bar.setAttribute('role','region');bar.setAttribute('aria-label','Barre d’état');
 function field(id,label,img,run){
  const n=el(run?'button':'div','bar-item'),value=el('span','bar-value',DASH);
  n.id=id;n.append(icon(img),el('small','',label),value);
  // Un raccourci ne passe jamais devant l’opération exclusive.
  if(run)n.onclick=()=>{if(!locked())run()};
  return {n,write(text,title){value.textContent=text;n.title=title;if(run)n.setAttribute('aria-label',label+' · '+title)}}
 }
 const server=field('barServer','Serveur','network',()=>$('apiOpen').click()),taken=field('barAge','Relevé','history',()=>window.wxFraicheur.open(taken.n));
 // Un signe et un mot, pas seulement une couleur.
 const old=el('b','bar-old','▲ à relire');old.hidden=true;old.title='Relevé de plus de trente minutes.';taken.n.append(old);
 const picked=field('barChecked','Cochés','monitor',()=>show('Postes'));
 const running=el('div'),more=button('','','bar-more',()=>open(more)),waiting=el('div');
 const bell=button('Messages','bell','bar-item',()=>toggle(bell)),badge=el('b','bar-badge');
 running.id='barReads';running.setAttribute('role','group');running.setAttribute('aria-label','Lectures en cours');
 // La zone existe avant son texte. Un lecteur d’écran annonce alors le nouveau relevé.
 waiting.id='barStaged';waiting.setAttribute('role','status');
 more.id='barMore';more.hidden=true;
 bell.id='barBell';bell.append(badge);
 bar.append(server.n,taken.n,picked.n,running,more,waiting,bell);
 // Un bouton qui disparaît rend le focus à la barre, pas au début de la page.
 const refuge=()=>(can('messageLog')?bell:server.n).focus({preventScroll:true});

 // Une lecture garde le même élément jusqu’à sa fin. Un clic ou le focus ne se perdent
 // donc pas à chaque seconde.
 function lane(root,full){
  const nodes=new Map();
  function create(r){
   const n=el('div',full?'bar-line':'bar-read'),step=el('span','bar-step'),time=el('span','bar-time');
   const go=button(r.label,'','link bar-name',()=>{if(locked())return;close();reopen(r)});
   const halt=button('Arrêter','stop','link red bar-stop',()=>{if(halt.getAttribute('aria-disabled')!=='true')window.wxReads.stop(r.rid)});
   go.title=r.label+' · Ouvrir '+(pages[r.page]?.[1]||r.page);go.setAttribute('aria-label',go.title);
   halt.setAttribute('aria-label','Arrêter · '+r.label);
   n.dataset.rid=r.rid;if(!full)n.append(icon('rotate'));n.append(go,step,time,halt);root.append(n);
   return {n,halt,write(now){
    const p=now.progress,at=p&&(Number.isFinite(p.done)&&p.total>0?[p.done,p.total]:p.stats.match(/^(\d+) \/ ([1-9]\d*)/)?.slice(1).map(Number));
    const said=[p?.status,p?.stats].filter(Boolean).join(' · ');
    n.toggleAttribute('data-waiting',!!p?.waiting);
    if(at)n.style.setProperty('--done',Math.min(1,at[0]/at[1]));else n.style.removeProperty('--done');
    step.textContent=now.stopping?'Arrêt demandé':full?said:p?.waiting?'En attente':at?num(at[0])+' / '+num(at[1]):'';step.title=said;
    time.textContent=spent(Date.now()-now.since);
    halt.hidden=!now.canStop&&!now.stopping;halt.setAttribute('aria-disabled',String(!!now.stopping))
   }}
  }
  return list=>{
   for(const [rid,line] of nodes)if(!list.some(r=>r.rid===rid)){
    const held=line.n.contains(document.activeElement);
    nodes.delete(rid);line.n.remove();
    if(held){const next=[...nodes.values()].find(o=>!o.halt.hidden);if(next)next.halt.focus();else if(full)panel.focus();else refuge()}
   }
   for(const r of list){if(!nodes.has(r.rid))nodes.set(r.rid,create(r));nodes.get(r.rid).write(r)}
  }
 }
 const chips=lane(running,false);
 // Les lectures qui ne tiennent pas sur la ligne passent derrière « +2 ». La hauteur de
 // la barre ne change pas à chaque lecture et la page ne bouge pas sous la souris.
 function fit(){
  const all=[...running.children],below=()=>all.filter(n=>n.offsetTop>all[0].offsetTop);
  const write=n=>{
   const label=n===1?'1 autre lecture en cours':n+' autres lectures en cours';
   more.lastElementChild.textContent='+'+n;more.title=label;more.setAttribute('aria-label',label+'. Ouvrir la liste')
  };
  more.hidden=true;
  let over=below();
  if(over.length){more.hidden=false;write(over.length);over=below();write(over.length)}
  for(const n of all)n.toggleAttribute('data-over',over.includes(n))
 }
 let stale=null,clock=0;
 function facts(){
  const data=window.wxSource?.current?.(),checked=window.wxPostes?.checked?.();
  const who=[clean(data?.server).replace(/^https?:\/\//i,'').replace(/\/+$/,''),clean(data?.user)].filter(Boolean).join(' · ');
  const lost=!!stale&&!stale.open;
  server.write(lost?stale.kept?'Non connecté':'Session fermée':who||DASH,[stale?.reason,who||'Aucune session WAPT','Gérer la connexion'].filter(Boolean).join(' · '));
  const at=data?moment(data.stamp):NaN;
  // Un relevé périmé ou hors session le dit déjà en toutes lettres.
  old.hidden=!!stale||!(Date.now()-at>=window.wxFraicheur.limits.parc);
  taken.write((Number.isNaN(at)?DASH:age(Date.now()-at))+(!stale||!data?'':lost?' · hors session':' · périmé'),
   data?'Relevé du parc · '+(clean(data.stamp)||'heure inconnue'):'Aucun relevé du parc');
  const known=Number.isInteger(checked);
  picked.write(known?num(checked):DASH,(known?checked===1?'1 poste coché':num(checked)+' postes cochés':'Aucun relevé du parc')+' · Ouvrir Postes');
  server.n.toggleAttribute('data-stale',lost);taken.n.toggleAttribute('data-stale',!!stale)
 }
 const ready=el('strong','','Nouveau relevé prêt'),why=el('span'),reveal=button('Afficher','','link',()=>window.wxSource.reveal());
 const see=button('Voir le travail','','link',()=>window.wxFraicheur.reveal(why.textContent));
 see.id='barWork';see.title='Aller au travail en cours, sans le fermer ni l’envoyer';
 reveal.setAttribute('aria-label','Afficher le nouveau relevé');
 function staged(){
  const state=window.wxSource?.staged?.();
  if(!state?.reason){
   const held=waiting.contains(document.activeElement);
   if(waiting.childElementCount)waiting.replaceChildren();
   if(held)refuge();
   return
  }
  ready.title=[Number.isInteger(state.count)?num(state.count)+' postes':'',state.stamp].filter(Boolean).join(' · ');
  const fresh=!waiting.childElementCount;
  if(fresh)waiting.append(ready,why,reveal);
  if(!fresh&&why.textContent===state.reason)return;
  why.textContent=state.reason;
  // Une fenêtre ou une lecture se voit déjà. Seul un travail posé sur une page a une adresse.
  if(window.wxFraicheur.blocked(state.reason))reveal.before(see);else see.remove()
 }
 function reading(){
  const list=window.wxReads.list();
  if(!bar.hidden){staged();chips(list);fit()}
  if(!panel.hidden)drawReads(list);
  if(list.length&&!clock)clock=setInterval(()=>{if(!document.hidden)reading()},1000);
  if(!list.length&&clock){clearInterval(clock);clock=0}
 }
 function update(){
  bar.hidden=!can('statusBar');
  // Un seul accès à l’historique. Sans barre d’état, le pied de page le garde.
  bell.hidden=!can('messageLog');past.hidden=bell.hidden||!bar.hidden;
  footer.toggleAttribute('data-log',can('messageLog'));
  if(!can('messageLog')){forget();close()}
  facts();reading()
 }

 // 2. Messages de la session
 let log=[],opener=null;
 // Aucun message de WAPTEXT ne porte de secret. Ce filtre protège d’un texte repris d’un
 // serveur ou d’une commande. Il s’applique avant toute conservation.
 const safe=text=>clean(text)
  .replace(/\b(mot de passe|password|passwd|passphrase|pwd|secret|jeton|token|api[ _-]?key|cl[ée] api|code temporaire|otp)\b(["'»]?\s*[:=]\s*)("[^"]*"|'[^']*'|[^\s,;]+)/gi,'$1$2•••')
  .replace(/\b(bearer|basic|negotiate)\s+[\w+/.=~-]{8,}/gi,'$1 •••').replace(/([a-z][\w+.-]*:\/\/)[^\s/@]+@/gi,'$1•••@');
 const usable=action=>!!action&&typeof action.run==='function'&&action.ready?.()!==false;
 function perform(action){
  if(!usable(action)){notice('Cette action n’est plus disponible.','warn');return}
  if(locked())return;
  close();action.run();
  // Le bouton utilisé vient souvent de disparaître. Le clavier repart du titre de la vue.
  if(!document.activeElement?.offsetParent&&!document.querySelector('dialog[open]'))$('title').focus({preventScroll:true})
 }
 // notice() appelle cette fonction à chaque message. Une opération en cours change de
 // texte à chaque poste. Seul son résultat entre dans l’historique.
 function record(message,kind,action){
  const text=safe(message),next=usable(action)?action:null,from=delivering&&!delivering.away&&!text.startsWith(delivering.label)?delivering.label||'':'';
  follow.hidden=!next;follow.onclick=()=>perform(next);
  if(next){follow.lastElementChild.textContent=follow.title=next.label;follow.setAttribute('aria-label',next.label+' · '+text)}
  if(kind==='busy'||!text||text==='Prêt.'||!can('messageLog'))return;
  if(!Object.hasOwn(kinds,kind))kind='info';
  const last=log.at(-1),seen=!panel.hidden,same=last?.text===text&&last.kind===kind&&last.from===from;
  // Un message répété garde une seule ligne, avec sa dernière heure.
  if(same)Object.assign(last,{at:Date.now(),times:last.times+1,action:next,seen});
  else{log.push({at:Date.now(),times:1,kind,text,from,action:next,seen});if(log.length>LIMIT)log.shift()}
  if(seen){
   // Ajouter une ligne laisse le focus et la lecture des autres en place.
   if(same)list.firstElementChild?.replaceWith(line(last));else list.prepend(line(log.at(-1)));
   while(list.childElementCount>LIMIT)list.lastElementChild.remove();
   summary()
  }
  count()
 }
 function count(){
  const waiting=log.filter(m=>!m.seen),n=waiting.length,has=kind=>waiting.some(m=>m.kind===kind);
  badge.hidden=!n;badge.textContent=n>99?'99+':String(n);badge.dataset.kind=has('error')?'error':has('warn')?'warn':'info';
  const label='Messages de la session'+(n?' · '+n+(n>1?' non lus':' non lu'):'');
  for(const b of [bell,past]){b.setAttribute('aria-label',label);b.title=label}
 }
 function forget(){
  log=[];follow.hidden=true;count();if(!panel.hidden)draw()
 }

 panel.id='barPanel';panel.hidden=true;panel.tabIndex=-1;
 panel.setAttribute('role','dialog');panel.setAttribute('aria-labelledby','barTitle');
 const title=el('h2','','Messages de la session'),total=el('small'),empty=el('p','','Aucun message pour le moment.');
 const wipe=button('Tout effacer','trash','link',()=>{forget();panel.focus()}),shut=button('Fermer','close','link square',()=>close(true));
 const head=el('div','bar-head'),now=el('section'),nowTitle=el('h3','','Lectures en cours'),nowList=el('div'),list=el('ol');
 title.id='barTitle';wipe.id='barClear';shut.id='barClose';shut.lastElementChild.remove();shut.setAttribute('aria-label','Fermer');
 now.id='barRunning';nowTitle.id='barRunningTitle';now.setAttribute('aria-labelledby','barRunningTitle');now.append(nowTitle,nowList);
 list.id='barLog';list.setAttribute('aria-labelledby','barTitle');
 head.append(title,total,wipe,shut);
 panel.append(head,now,empty,list,el('p','bar-foot','Gardés en mémoire jusqu’à la fermeture de WAPTEXT, '+LIMIT+' au plus.'));
 const lines=lane(nowList,true);
 function drawReads(reads){now.hidden=!reads.length;lines(reads)}
 function summary(){total.textContent=log.length?num(log.length):'';wipe.disabled=!log.length;empty.hidden=!!log.length}
 function line(m){
  const n=el('li'),body=el('div'),when=el('time','',new Date(m.at).toLocaleTimeString('fr-FR')),[name,img]=kinds[m.kind];
  n.dataset.kind=m.kind;n.toggleAttribute('data-new',!m.seen);
  when.dateTime=new Date(m.at).toISOString();when.title=new Date(m.at).toLocaleString('fr-FR');
  const meta=el('small');meta.append(when,' · '+[name,m.from,m.times>1?m.times+' fois':''].filter(Boolean).join(' · '));
  body.append(meta,el('p','',m.text));n.append(icon(img),body);
  if(usable(m.action)){const b=button(m.action.label,'','outline',()=>perform(m.action));b.setAttribute('aria-label',m.action.label+' · '+m.text);n.append(b)}
  return n
 }
 function draw(){
  const held=list.contains(document.activeElement);
  list.replaceChildren(...log.map(line).reverse());summary();
  if(held)panel.focus({preventScroll:true})
 }
 function place(){
  const limit=footer.getBoundingClientRect().top;
  panel.style.bottom=innerHeight-limit+6+'px';panel.style.maxHeight=Math.max(160,Math.min(limit-12,560))+'px'
 }
 function open(from){
  if(!can('messageLog'))return false;
  opener=from?.isConnected?from:null;panel.hidden=false;
  for(const n of [bell,past])n.setAttribute('aria-expanded','true');
  drawReads(window.wxReads.list());draw();place();panel.scrollTop=0;panel.focus({preventScroll:true});
  // Le repère des nouveaux messages reste visible jusqu’à la prochaine ouverture.
  for(const m of log)m.seen=true;
  count();return true
 }
 function close(back=false){
  if(panel.hidden)return;
  const inside=panel.contains(document.activeElement);
  panel.hidden=true;list.replaceChildren();
  for(const n of [bell,past])n.setAttribute('aria-expanded','false');
  if(back||inside)[opener,bell,past].find(n=>n?.offsetParent)?.focus({preventScroll:true});
  opener=null
 }
 const toggle=from=>panel.hidden?open(from):close(true);
 for(const n of [panel,bar,footer])n.addEventListener('keydown',e=>{if(e.key==='Escape'&&!panel.hidden){e.preventDefault();e.stopPropagation();close(true)}});
 document.addEventListener('pointerdown',e=>{if(![panel,bar,footer].some(n=>n.contains(e.target)))close()},true);

 // 3. Pied de page. Il montre le dernier message, son action et ouvre le même historique.
 const follow=button('','','link',()=>{}),past=button('','history','link square',()=>toggle(past));
 follow.id='footerAction';follow.hidden=true;past.id='footerLog';past.lastElementChild.remove();
 $('stop').before(follow);footer.append(past);
 for(const n of [bell,past]){n.setAttribute('aria-haspopup','dialog');n.setAttribute('aria-controls','barPanel');n.setAttribute('aria-expanded','false')}
 $('status').addEventListener('click',()=>{if(can('messageLog')&&!String(getSelection()))toggle(past)});
 footer.after(bar,panel);

 window.wxBar={
  message:(text,kind='info',action=null)=>notice(text,kind,action),
  history:()=>log.map(m=>({at:m.at,kind:m.kind,text:m.text,from:m.from,times:m.times,seen:m.seen,action:usable(m.action)?m.action.label:''})),
  open:()=>open(),close:()=>close(),record,forget,shown:()=>!bar.hidden
 };
 for(const event of ['wxReads','wxStaged'])window.addEventListener(event,reading);
 // Les autres écouteurs remplacent le relevé et la sélection. Lire leur résultat ensuite.
 for(const event of ['wxSelection','wxData','wxClear'])window.addEventListener(event,()=>{
  if(event!=='wxSelection')stale=null;
  queueMicrotask(facts)
 });
 window.addEventListener('wxStale',e=>{stale={reason:clean(e.detail?.reason),open:e.detail?.open===true,kept:e.detail?.cause==='kept'};facts()});
 // Une session fermée emporte ses résultats. Leurs messages restent, sans action.
 window.addEventListener('wxLogout',()=>{for(const m of log)m.action=null;follow.hidden=true;if(!panel.hidden)draw()});
 // Une action devenue impossible ne garde pas l’ancien relevé en mémoire.
 window.addEventListener('wxData',()=>{for(const m of log)if(!usable(m.action))m.action=null});
 window.addEventListener('wxMask',()=>close());
 window.addEventListener('wxFeaturesChanged',()=>{update();sync()});
 setInterval(()=>{if(!document.hidden)facts()},20000);
 document.addEventListener('visibilitychange',()=>{if(!document.hidden){facts();reading()}});
 // Mesurer au tour suivant. Modifier la barre pendant l’observation la relancerait aussitôt.
 let planned=0;
 const sizes=new ResizeObserver(()=>{planned||=requestAnimationFrame(()=>{planned=0;fit();if(!panel.hidden)place()})});
 for(const n of [running,footer])sizes.observe(n);
 count();update();

 document.head.append(el('style','',`
 #wxBar{grid-column:1/-1;display:flex;flex-wrap:wrap;align-items:center;gap:2px 5px;min-width:0;min-height:33px;padding:3px 10px;background:var(--surface);
  color:var(--secondary);border-top:1px solid var(--line);font-size:12px;font-variant-numeric:tabular-nums}
 #wxBar svg{width:15px;height:15px}
 #wxBar :is(button,.bar-item){min-height:26px;padding:3px 7px;gap:6px;border-radius:7px;font-size:12px;white-space:nowrap}
 #wxBar button:focus-visible,#barPanel button:focus-visible,#footerLog:focus-visible,#footerAction:focus-visible{outline:2px solid var(--wx-accent);outline-offset:-1px}
 .bar-item{display:inline-flex;align-items:center;min-width:0}
 #wxBar button.bar-item{background:transparent;color:inherit;font-weight:450}
 #wxBar button.bar-item:hover,#barBell[aria-expanded=true]{background:var(--wx-hover);color:var(--wx-accent)}
 .bar-item small{font-size:12px;color:inherit}
 .bar-value{overflow:hidden;text-overflow:ellipsis;font-weight:600;color:var(--ink)}
 #barServer{flex:0 1 auto;max-width:min(46ch,34vw)}
 #wxBar .bar-item[data-stale]{color:var(--wx-warn)}
 #wxBar .bar-item[data-stale] .bar-value{color:inherit}
 #barReads{flex:1 1 0;min-width:0;height:26px;overflow:hidden;display:flex;flex-wrap:wrap;align-items:center;gap:4px 6px}
 #barReads:not(:empty){min-width:148px}
 .bar-read{position:relative;display:flex;align-items:center;gap:6px;min-width:0;max-width:min(100%,330px);height:26px;padding-left:8px;overflow:hidden;
  border:1px solid var(--line);border-radius:7px;background:var(--wx-soft);color:var(--ink)}
 .bar-read[data-over]{visibility:hidden}
 .bar-read>svg{color:var(--wx-accent)}
 .bar-read:not([data-waiting])>svg{animation:spin 1.6s linear infinite}
 .bar-read::after{content:'';position:absolute;inset:auto auto 0 0;height:2px;width:calc(var(--done,0)*100%);background:var(--wx-accent)}
 #wxBar .bar-name{display:block;min-width:0;overflow:hidden;text-overflow:ellipsis;padding-inline:2px;min-height:24px;color:var(--ink);font-weight:600}
 .bar-read .bar-step,.bar-time{white-space:nowrap}
 .bar-time{color:var(--secondary);font-size:12px}
 #wxBar .bar-read .bar-stop{flex:none;padding:0 6px;min-height:24px}
 .bar-read .bar-stop span{display:none}
 .bar-stop[aria-disabled=true]{opacity:.5;cursor:default}
 #wxBar .bar-more{flex:none;background:var(--wx-hover);color:var(--wx-accent)}
 #barStaged{display:flex;flex-wrap:wrap;align-items:center;gap:2px 7px;min-width:0;color:var(--secondary)}
 #barStaged:not(:empty){padding:0 2px 0 9px;border-radius:7px;background:var(--teal-soft)}
 #barStaged strong{color:var(--teal)}
 #barStaged span{color:var(--ink)}
 #barStaged button{color:var(--wx-accent);text-decoration:underline;text-underline-offset:3px}
 #barStaged button span{color:inherit}
 #barBell{margin-left:auto;flex:none}
 .bar-badge{min-width:17px;padding:0 5px;border-radius:9px;font-size:11px;line-height:17px;text-align:center;color:#fff;background:#4a617e}
 .bar-badge[data-kind=warn]{background:#8c4a0b}
 .bar-badge[data-kind=error]{background:#a62339}
 #barPanel{position:fixed;z-index:900;right:10px;width:min(480px,calc(100vw - 20px));overflow:auto;overscroll-behavior:contain;padding:0 16px 12px;
  background:var(--wx-raised);color:var(--ink);border:1px solid var(--line);border-radius:13px;box-shadow:var(--wx-popup-shadow);outline:none}
 .bar-head{position:sticky;top:0;z-index:1;display:flex;align-items:center;gap:8px;padding:11px 0 8px;background:var(--wx-raised)}
 .bar-head small{margin-right:auto}
 #barPanel h2{font-size:15px}
 #barPanel h3{font-size:12px;color:var(--secondary);margin:4px 0 5px}
 #barPanel>p{font-size:12.5px;padding:8px 0}
 #barPanel>.bar-foot{font-size:12px;padding-bottom:0}
 #barRunning{padding-bottom:9px;border-bottom:1px solid var(--line)}
 .bar-line{position:relative;display:grid;grid-template-columns:minmax(0,1fr) auto auto;align-items:center;gap:0 8px;font-size:12.5px;padding:2px 0}
 .bar-line .bar-name{justify-content:flex-start;text-align:left;padding-left:0;overflow-wrap:anywhere}
 .bar-line .bar-step{grid-area:2/1/auto/-1;color:var(--secondary);font-size:12px;overflow-wrap:anywhere}
 .bar-line .bar-step:empty{display:none}
 #barLog{list-style:none;margin:0;padding:0}
 #barLog li{display:grid;grid-template-columns:auto minmax(0,1fr) auto;align-items:start;gap:3px 10px;padding:9px 0;border-bottom:1px solid var(--line)}
 #barLog li>svg{width:16px;height:16px;margin-top:2px;color:var(--wx-accent)}
 #barLog li p{font-size:13px;color:var(--ink);white-space:pre-wrap;overflow-wrap:anywhere}
 #barLog li small{font-variant-numeric:tabular-nums}
 #barLog li button{min-height:28px;padding:4px 10px;font-size:12.5px}
 #barLog li[data-kind=ok]>svg{color:var(--teal)}
 #barLog li[data-kind=warn] :is(small,svg),#barLog li[data-kind=warn]>svg{color:var(--wx-warn)}
 #barLog li[data-kind=error] :is(small,svg),#barLog li[data-kind=error]>svg{color:var(--danger)}
 #barLog li[data-new] small::before{content:'Nouveau · ';font-weight:650}
 #footer[data-log] #status{cursor:pointer;display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:3;overflow:hidden}
 #footerAction{padding:2px 9px;min-height:26px;font-size:12px;flex:none;text-decoration:underline;text-underline-offset:3px}
 #footerLog{flex:none;padding:4px;min-height:26px;background:transparent}
 #footer[data-kind] #footerLog svg{color:var(--secondary);animation:none}
 #footerLog:hover{background:var(--wx-hover)}
 /* Pendant une opération exclusive, ces raccourcis attendent comme le reste de la page. */
 main[aria-busy=true]~:is(#wxBar,#barPanel) :is(.bar-name,#barServer,#barChecked,#barLog button){opacity:.55;pointer-events:none;transition:opacity 0s .3s}
 @media(max-width:1180px){#barStaged:not(:empty){order:9;flex-basis:100%;padding-block:3px}}
 @media(max-width:980px){#wxBar .bar-item small{display:none}}
 @media(max-width:860px){#barBell>span{display:none}}
 @media(max-width:700px){#wxBar{padding-inline:6px;gap:2px}#barServer{max-width:27vw}#wxBar :is(button,.bar-item){padding-inline:5px}
  #barStaged:not(:empty){flex:1 1 60%}}
 @media(max-width:560px){#barServer>svg,#barAge>svg{display:none}#barReads:not(:empty){min-width:112px}}
 @media screen and (prefers-reduced-motion:no-preference){.bar-read{animation:bar-in .14s .28s both}#barPanel{animation:wx-detail .16s var(--wx-ease)}@keyframes bar-in{from{opacity:0}}}
 @media(forced-colors:active){.bar-read::after{background:Highlight}.bar-badge{border:1px solid ButtonText}#barStaged:not(:empty){border:1px solid Highlight}}
 @media print{#wxBar,#barPanel{display:none!important}}
 `))
})();
