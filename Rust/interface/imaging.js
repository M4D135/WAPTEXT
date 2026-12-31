;(()=>{
 'use strict';
 const root=document.getElementById('wads');
 if(!root||document.getElementById('imaging'))return;
 const fmt=n=>Number(n).toLocaleString('fr-FR');
 const el=(tag,cls='',text='')=>{const n=document.createElement(tag);n.className=cls;n.textContent=text;return n};
 const box=(cls,...nodes)=>{const n=el('div',cls);n.append(...nodes);return n};
 const id=(n,name)=>{n.id='imaging-'+name;return n};
 const btn=(title,icon,fn,cls='outline')=>{
  const n=el('button',cls);n.type='button';
  if(icon)n.append(window.icon(icon));n.append(el('span','',title));
  n.onclick=()=>{if(!window.wxBusy?.())fn()};return n
 };
 const input=label=>{const n=el('input');n.setAttribute('aria-label',label);n.autocomplete='off';n.spellcheck=false;return n};
 const field=(title,item)=>{const n=el('label','field');n.append(el('span','',title),item);return n};
 const targets=()=>window.wxAdmin?.targets?.()||[];
 const keys=items=>items.map(h=>String(h.uuid||'').trim().toLowerCase());
 const key=()=>JSON.stringify(targets().map(h=>[h.uuid,h.name,h.fqdn]));
 const same=(items,wanted)=>Array.isArray(items)&&JSON.stringify(keys(items))===JSON.stringify(wanted);
 const labels={waiting:['En attente','warn'],new:['À créer','blue'],idle:['Sans attente','ok'],blocked:['Bloqué','bad'],unknown:['À vérifier','warn']};
 const css=el('style','',[
 '#imaging .im-tally{display:flex;flex-wrap:wrap;gap:7px;align-items:center}',
 '#imaging .im-title{display:flex;gap:9px;align-items:center;flex-wrap:wrap}',
 '#imaging .im-head{align-items:center;gap:10px;flex-wrap:wrap}',
 '#imaging .im-help{font-size:12px;line-height:1.55}',
 '#imaging .pa-flow .field{min-width:min(100%,240px);max-width:100%}',
 '#imaging .pa-flow select{max-width:100%;text-overflow:ellipsis}',
 '#imaging .pa-metric{background:#ffffffdb;box-shadow:0 2px 6px #0e345408}',
 '#imaging-confirm{width:min(730px,calc(100vw - 28px))}',
 '#imaging-confirm .pa-holder{max-height:24vh}#imaging-confirm .actions{justify-content:flex-end}',
 '#imaging-confirm code{font:700 15px Consolas,monospace;color:#882b40;letter-spacing:.03em}',
 '#imaging-confirm .im-ask{background:#fff5ee;color:#804222;border:1px solid #f8d4b8;border-radius:11px;padding:12px;line-height:1.6}',
 '#imaging-confirm .dialog-content{gap:13px}#imaging-confirm h2{font-size:19px}',
 '#imaging-confirm .im-check{display:flex;gap:9px;align-items:flex-start;line-height:1.5}',
 '#imaging-confirm .im-check input{flex:0 0 16px;width:16px;min-height:16px;margin-top:2px}',
 '@media(max-width:600px){#imaging-confirm .dialog-content{padding:14px}#imaging .pa-flow button{width:100%}}'
 ].join('\n'));
 document.head.append(css);
 const refresh=id(btn('Consulter WADS','rotate',load,'pa-main'),'load');
 const choose=id(btn('Choisir les postes','fleet',()=>window.show('Postes')),'choose');
 const config=id(el('select'),'config');
 const schedule=id(btn('Préparer la réinstallation','windows',()=>prepare('schedule'),'pa-main'),'schedule');
 const cancel=id(btn('Annuler une attente','close',()=>prepare('cancel')),'cancel');
 const account=el('small'),chips=box('im-tally'),metrics=box('pa-metrics');
 const explain=el('p','im-help'),status=id(el('div'),'status'),trace=id(el('div'),'last');
 const results=id(box('stack'),'results');
 const modal=id(el('dialog','pa-admin'),'confirm');modal.setAttribute('aria-labelledby','imaging-title');modal.setAttribute('aria-describedby','imaging-facts');document.body.append(modal);
 status.setAttribute('role','status');trace.setAttribute('role','status');
 const card=box('card pa-card pa-hero',
  box('between im-head',box('title-row fill',box('icon-box',window.icon('windows')),
   box('fill',box('im-title',el('h2','','Déploiement d’OS'),el('span','tag blue','WADS · serveur')),account)),refresh),
  box('between im-head',chips,choose),metrics,
  box('pa-flow',field('Configuration WADS et image ISO',config),schedule,cancel),explain,status,trace,results);
 card.id='imaging';root.prepend(card);
 let generation=0,fingerprint='',current=null,configs=[],busy=false,context='',delay=null;
 function note(text='',warning=false){
  status.className='note '+(warning?'warning':'');status.textContent=text;status.hidden=!text
 }
 function last(t){
  trace.hidden=!t;trace.replaceChildren();
  if(!t)return;
  trace.className='note '+(t.confirmed?'success':'warning');
  const label=t.mode==='schedule'?'Programmation':'Annulation';
  trace.append(el('strong','',label+' · '+fmt(t.verified)+' / '+fmt(t.total)+' vérifiés · '+
   new Date(t.time*1000).toLocaleTimeString('fr-FR')),el('div','',t.message))
 }
 function metric(label,n,cls=''){return box('pa-metric '+cls,el('span','caps',label),el('strong','',fmt(n)))}
 function options(items){
  const keep=config.value;configs=items;
  config.replaceChildren(new Option(items.length?'Sélectionner une configuration…':'Aucune configuration disponible',''));
  for(const item of items)config.add(new Option(item.name+' · '+item.iso,String(item.id)));
  if(items.some(c=>String(c.id)===keep))config.value=keep
 }
 function update(){
  const n=targets().length,rows=current||[];
  const pending=rows.filter(r=>r.state==='waiting').length;
  const blocked=rows.filter(r=>r.state==='blocked'||r.state==='unknown').length;
  const fresh=rows.filter(r=>r.state==='new').length;
  const ready=!!n&&!busy&&!!current&&same(rows,keys(targets()))&&!blocked;
  refresh.disabled=choose.disabled=busy;
  config.disabled=busy||!configs.length;
  schedule.disabled=!ready||!!pending||!config.value;
  cancel.disabled=!ready||pending!==n;
  chips.replaceChildren(el('strong','',fmt(n)+' poste'+(n>1?'s sélectionnés':' sélectionné')));
  if(current&&n)for(const [v,title,cls] of [[fresh,'à créer','blue'],[pending,'en attente','warn'],[blocked,'à vérifier','bad']]){
   if(v)chips.append(el('span','tag '+cls,fmt(v)+' '+title))
  }
  account.textContent=context||'Connexion WAPT nécessaire · lecture à la demande';
  explain.textContent=!n?'Sélectionnez les postes dans l’inventaire. La consultation du serveur reste possible sans sélection.':
   !current?'Consultez WADS pour comparer les UUID, noms et adresses MAC de démarrage avant de préparer une action.':
   blocked?'Corrigez les conflits ou modifiez la sélection dans Postes, puis relisez les données du serveur.':
   pending&&pending!==n?'La sélection mélange des postes déjà en attente et des postes libres. Séparez ces groupes dans Postes.':
   pending?'Annuler retire l’attente au prochain démarrage. Une réinstallation déjà lancée ne peut pas être interrompue ici.':
   'Les fiches manquantes seront créées après confirmation. Le déploiement attendra un démarrage PXE ou WinPE, sans redémarrage automatique.';
  const why=!ready||pending&&pending!==n?explain.textContent:'';
  config.dataset.why=metrics.hidden?'Consultez d’abord WADS.':'Aucune configuration avec une image ISO sur ce serveur.';
  // Sans poste coché, l’aide commune des boutons grisés donne la cause.
  schedule.dataset.why=n?why||(pending?'Ces postes attendent déjà une réinstallation.':'Choisissez d’abord une configuration.'):'';
  cancel.dataset.why=n?why||'Aucun de ces postes n’attend une réinstallation.':''
 }
 function grid(rows){
  const query=input('Filtrer les postes WADS');query.type='search';query.placeholder='Nom, UUID, MAC, configuration…';
  const filter=el('select');filter.setAttribute('aria-label','État WADS');filter.add(new Option('Tous les états',''));
  for(const [k,[label]] of Object.entries(labels))if(rows.some(r=>r.state===k))filter.add(new Option(label,k));
  const table=el('table');table.setAttribute('aria-label','Vérification des postes WADS');
  const header=el('thead'),titles=el('tr'),body=el('tbody');
  for(const s of ['Poste','MAC de démarrage','État WADS','Configuration ou contrôle'])titles.append(el('th','',s));
  header.append(titles);table.append(header,body);
  const holder=box('pa-holder',table);holder.tabIndex=0;
  let page=1;
  const count=el('small'),prev=btn('Précédent','',()=>draw(page-1)),next=btn('Suivant','',()=>draw(page+1));
  const pageInfo=el('small'),bar=box('actions pa-pages',prev,pageInfo,next);
  const byId=new Map(targets().map(t=>[String(t.uuid).toLowerCase(),t.name]));
  const data=rows.map(r=>{
   const name=r.name||byId.get(r.uuid)||'Sans nom';
   return {r,name,search:[name,r.uuid,r.mac,r.config,r.detail].join(' ').toLowerCase()}
  });
  function draw(n){
   const q=query.value.trim().toLowerCase();
   const filtered=data.filter(x=>(!filter.value||x.r.state===filter.value)&&x.search.includes(q));
   const pages=Math.max(1,Math.ceil(filtered.length/40));
   page=Math.min(pages,Math.max(1,n));
   count.textContent=fmt(filtered.length)+' / '+fmt(data.length);bar.hidden=pages<=1;
   prev.disabled=page===1;next.disabled=page===pages;pageInfo.textContent='Page '+page+' sur '+pages;
   const fragment=document.createDocumentFragment();
   for(const {r,name} of filtered.slice(40*(page-1),40*page)){
    const row=el('tr'),cell=el('td'),state=el('td');
    const [label,cls]=labels[r.state]||labels.unknown;
    state.append(el('span','tag '+cls,label));
    cell.append(el('strong','',name),el('div','small',r.uuid));cell.title=r.uuid;
    row.append(cell,el('td','mono',r.mac||'—'),state,el('td','',r.detail||r.config||'—'));fragment.append(row)
   }
   holder.hidden=!filtered.length;body.replaceChildren(fragment);holder.scrollTop=0
  }
  query.oninput=filter.onchange=()=>draw(1);draw(1);
  return box('pa-list',box('pa-filter',query,filter,count),holder,bar)
 }
 function show(rows){
  current=rows;results.replaceChildren();results.hidden=!rows?.length;
  if(rows?.length)results.append(grid(rows));update()
 }
 function invoke(op,params,done){
  const serial=generation;
  if(!window.wxAdmin?.call){note('Lanceur WAPTEXT requis.',true);return}
  busy=true;update();
  function finish(){
   if(generation!==serial)return false;
   busy=false;update();return true
  }
  window.wxAdmin.call(op,params,data=>{if(finish())done(data)},(message,effect)=>{
   if(!finish())return;
   if(op==='ImagingConfirm')show(null);
   note(op==='ImagingConfirm'?window.wxMessages.verdict(message,effect,'Vérifiez l’état dans WADS avant de réessayer.'):message||'Réponse indisponible.',true)
  })
 }
 function load(){
  const uuids=keys(targets());
  note('Lecture des fiches, des configurations et des images du serveur…');
  invoke('ImagingList',{uuids},data=>{
   if(!same(data.targets,uuids)||key()!==fingerprint){show(null);note('Sélection modifiée. Actualisez WADS.',true);return}
   metrics.replaceChildren(metric('Fiches WADS',data.total),metric('En attente',data.waiting,'warn'),metric('Configurations avec ISO',data.configs.length,'ok'));
   metrics.hidden=false;refresh.lastElementChild.textContent='Actualiser WADS';
   options(data.configs);show(data.targets);
   if(data.last)last(data.last);
   note(data.warning||'',!!data.warning)
  })
 }
 function prepare(mode){
  if(!current||key()!==fingerprint||(mode==='schedule'?schedule:cancel).disabled)return;
  const uuids=keys(targets()),configId=Number(config.value);
  const params={mode,uuids};
  if(mode==='schedule')params.configId=configId;
  note('Nouvelle vérification des cibles avant confirmation…');
  invoke('ImagingPrepare',params,p=>{
   const configChoice=configs.find(c=>c.id===configId);
   if(!p.token||!p.answer||p.mode!==mode||p.count!==uuids.length||!same(p.targets,uuids)||key()!==fingerprint||
     (mode==='schedule'&&(!configChoice||configChoice.name!==p.config||configChoice.iso!==p.iso))){
    note('Configuration ou sélection modifiée. Actualisez WADS.',true);return
   }
   note();confirm(p,uuids)
  })
 }
 function close(){
  delay?.stop();delay=null;
  if(modal.open)modal.close();
  modal.replaceChildren()
 }
 function abandon(){
  close();note('Préparation abandonnée.');
  if(!window.wxBusy?.())invoke('ImagingDiscard',{},()=>{})
 }
 modal.oncancel=e=>{e.preventDefault();abandon()};
 function confirm(p,uuids){
  const active=p.mode==='schedule',serial=generation;
  const title=id(el('h2','',active?'Confirmer la réinstallation':'Confirmer l’annulation de l’attente'),'title');
  const details=el('details');details.append(el('summary','','Vérifier les '+fmt(p.count)+' cibles et leur état actuel'),grid(p.targets));
  const check=el('input');check.type='checkbox';check.id='imaging-check';
  const agree=el('label','im-check');
  agree.append(check,el('span','',active?'J’ai vérifié les cibles, les sauvegardes et la configuration de réinstallation.':'J’ai vérifié les postes pour lesquels retirer l’attente.'));
  // Rust décrit la demande. Sans ses textes, l’ancien rappel reste affiché.
  const caption=el('div','im-ask'),facts=id(box('wx-facts',...window.wxMessages.facts(p)),'facts'),told=facts.childElementCount>0;
  facts.hidden=!told;caption.hidden=told&&!active;
  if(active){
   const creates=p.targets.filter(r=>r.state==='new').length;
   caption.append(el('strong','',p.config+' · '+p.iso));
   if(!told)caption.append(el('div','',fmt(creates)+' fiche(s) à créer. Le prochain démarrage PXE ou WinPE pourra effacer les disques et remplacer le système. Les autres paramètres existants seront conservés. Aucun redémarrage automatique.'))
  }else caption.textContent='Cette demande retire uniquement les attentes sélectionnées. Toute réinstallation déjà démarrée continue.';
  const answer=id(input('Phrase de confirmation WADS'),'answer');
  const phrase=el('div');phrase.append('Recopiez exactement ',el('code','',p.answer));
  const stop=btn('Retour','',abandon);
  const send=id(btn(active?'Programmer dans WADS':'Retirer l’attente','',submit,'danger'),'submit');
  // À zéro, la fenêtre se ferme sans rien envoyer. Le contrôleur refuse aussi un accord tardif.
  const expire=()=>{close();note(window.wxMessages.EXPIRED,true);window.wxNotice?.(window.wxMessages.EXPIRED,'warn')};
  function verify(){send.disabled=!check.checked||answer.value!==p.answer}
  function submit(){
   if(delay?.over())return expire();
   verify();if(send.disabled||!modal.open)return;
   if(generation!==serial||key()!==fingerprint){close();note('Sélection modifiée. Recommencez la préparation.',true);return}
   const params={token:p.token,answer:answer.value,uuids};
   close();note('Transmission à WADS et vérification de l’état enregistré…');
   invoke('ImagingConfirm',params,data=>{
    if(!data.last||!same(data.targets,uuids)){show(null);note('Réponse incomplète. Consultez le serveur avant toute nouvelle demande.',true);return}
    last(data.last);show(data.targets);
    metrics.hidden=true;
    note('Actualisez WADS pour relire les totaux du serveur.',!data.confirmed)
   })
  }
  answer.oninput=check.onchange=verify;verify();
  delay=window.wxMessages.limit({expires:Math.min(120,Math.trunc(p.expires)||120)},expire);
  modal.replaceChildren(box('stack dialog-content',title,el('strong','',fmt(p.count)+' poste(s) · '+(context||'Session WAPT active')),caption,facts,details,agree,phrase,answer,box('actions',delay.node,delay.voice,stop,send)));
  modal.showModal();stop.focus()
 }
 function reset(full){
  const next=key();if(!full&&fingerprint===next)return;
  fingerprint=next;generation++;busy=false;close();note();show(null);
  if(full){context='';options([]);metrics.hidden=true;metrics.replaceChildren();last(null);refresh.lastElementChild.textContent='Consulter WADS'}
  update()
 }
 config.onchange=update;
 window.addEventListener('wxData',e=>{context=[e.detail?.server,e.detail?.user].filter(Boolean).join(' · ');update()});
 window.addEventListener('wxSelection',()=>reset(false));
 for(const name of ['wxClear','wxLogout'])window.addEventListener(name,()=>reset(true));
 reset(true);queueMicrotask(()=>reset(false))
})();
