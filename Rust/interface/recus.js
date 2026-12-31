;(()=>{
 'use strict';
 // Reçus des envois directs. Rust les écrit avant l’envoi, les relit et les
 // retire. La page montre le dernier état rendu. Elle ne garde ni sélection ni
 // demande à rejouer : rien ne repart d’ici.
 const deploy=$('deploiement'),action=$('deploy-prepare')?.closest('.card');
 if(!deploy||!action)return;
 const list=v=>Array.isArray(v)?v:[],num=n=>Number(n).toLocaleString('fr-FR');
 const count=(n,one,many)=>num(n)+' '+(n===1?one:many);
 const box=(cls,...children)=>{const n=el('div',cls);n.append(...children);return n};
 const act=(id,title,img,run,cls='outline')=>{const b=button(title,img,cls,()=>{if(!locked())run()});if(id)b.id=id;return b};
 document.head.append(el('style','',`
 #sends-card,#sends-banner{gap:11px}
 #sends-card .se-list{display:grid;gap:9px;margin:0;padding:0;list-style:none}
 #sends-card .se-item{display:flex;align-items:center;gap:12px;flex-wrap:wrap;border:1px solid var(--line);border-radius:11px;padding:11px 13px}
 #sends-card .se-item>div:first-child{flex:1 1 260px;min-width:0;overflow-wrap:anywhere}
 #sends-card .se-item small{display:block;margin-top:3px;line-height:1.5}
 #sends-card .se-tags{display:flex;gap:6px;flex-wrap:wrap;margin-top:6px}
 #sends-card .note{align-items:center;flex-wrap:wrap}
 #sends-banner{border-left:3px solid var(--wx-4,#d38a1c);margin-bottom:14px}
 #sends-banner p{margin:0;line-height:1.55;font-size:13px}
 `));
 const card=el('div','card');card.id='sends-card';card.hidden=true;action.before(card);
 const banner=el('div','card');banner.id='sends-banner';banner.hidden=true;banner.setAttribute('role','status');
 document.querySelector('main > .content').prepend(banner);
 let state=null,later='';
 const what=i=>[i.label,i.package].filter(Boolean).join(' ');
 // Fin inconnue tant que personne n’a relu, reçu périmé ou profil illisible.
 const urgent=()=>list(state?.items).filter(i=>i.interrupted&&!i.read||i.expired);
 // « Plus tard » vaut pour ces reçus. Un nouveau cas affiche de nouveau le bandeau.
 const reason=()=>[state?.unreadable?'illisible':'',...urgent().map(i=>i.id)].join('|');
 function row(i){
  const tags=box('se-tags'),names=list(i.names),others=i.left-names.length-(i.missing||0);
  const tag=(text,cls='')=>tags.append(wxFormat.sentence(el('span','tag '+cls),text));
  if(i.live)tag('En cours dans une autre fenêtre','blue');
  if(i.interrupted)tag('Fin inconnue','warn');
  if(i.expired)tag('Périmé, plus de sept jours','warn');
  if(i.read)tag([i.mute?'Sans réponse de WAPT le ':'Relu le ',wxFormat.dateNode(i.read)]);
  if(i.missing)tag(count(i.missing,'poste absent du parc','postes absents du parc'),'warn');
  const remove=act('','Retirer le reçu','trash',()=>purge({ids:[i.id]},'Retirer ce reçu ?'));
  remove.dataset.send=i.id;remove.disabled=!i.removable;
  remove.title=i.live?'Attendez la fin de cet envoi.':i.removable?'Une confirmation est demandée.':'Relisez d’abord les états de cet envoi.';
  const n=el('li','se-item');
  n.append(box('',el('strong','',what(i)),wxFormat.sentence(el('small'),i.date&&wxFormat.dateNode(i.date),count(i.left,'poste à vérifier','postes à vérifier')+' sur '+num(i.total),
   names.length?names.join(', ')+(others>0?' et '+count(others,'autre','autres'):''):''),tags),remove);
  return n
 }
 // Paquets dont une installation vient d’être vérifiée. La suite possible est sur leur fiche, jamais envoyée d’ici.
 let verified=[];
 const installs=()=>list(state?.items).filter(i=>i.op==='install'&&i.package).map(i=>i.package);
 function settled(name){
  const n=el('li','se-item');
  n.append(box('',el('strong','','Installation vérifiée · '+name),el('small','','La version vue avant l’envoi est gardée trente jours sur ce PC.')),
   act('','Revenir à la version d’avant…','history',()=>window.wxDepot.open(name,true)));
  return n
 }
 function warning(text,...buttons){return box('note warning',box('fill',text),...buttons)}
 function draw(){
  const items=list(state?.items),off=!state,done=window.wxDepot&&window.wxFeatures?.can('rollback')!==false&&window.wxFeatures?.can('packageCard')!==false?verified:[];
  card.replaceChildren();banner.replaceChildren();
  card.hidden=off||!items.length&&!done.length&&!state.unreadable&&!state.unavailable&&!state.foreign;
  if(!card.hidden){
   const read=act('sends-read','Relire les états','rotate',()=>api.read(),'gradient');
   read.disabled=!items.some(i=>i.checkable&&!i.live);
   card.append(box('title-row',box('icon-box',icon('shield')),box('fill',el('h2','',items.length||!done.length?'Envois à vérifier':'Envois vérifiés'),
    el('small','','WAPTEXT note chaque envoi avant de le lancer. Un même paquet ne repart pas sur ces postes sans relecture.')),...(items.length?[read]:[])));
   if(items.length){const lines=el('ul','se-list');lines.append(...items.map(row));card.append(lines)}
   if(done.length){const lines=el('ul','se-list');lines.append(...done.map(settled));card.append(lines)}
   if(state.unreadable)card.append(warning('Les reçus d’envoi de ce profil Windows sont illisibles. Les envois directs restent bloqués. Contrôlez les dernières demandes dans WAPT, puis retirez ces reçus.',
    act('sends-drop','Retirer les reçus illisibles','trash',()=>purge({unreadable:true},'Retirer les reçus illisibles ?'))));
   if(state.unavailable)card.append(warning('Les reçus d’envoi sont inaccessibles dans ce profil Windows. Les envois directs sont refusés tant qu’un reçu ne peut pas s’écrire.'));
   if(state.foreign)card.append(warning(count(state.foreign,'reçu périmé d’un autre compte ou d’un autre serveur.','reçus périmés d’un autre compte ou d’un autre serveur.'),
    act('sends-foreign','Retirer','trash',()=>purge({foreign:true},'Retirer ces reçus périmés ?'))))
  }
  const waiting=urgent();
  banner.hidden=off||later===reason()||!waiting.length&&!state.unreadable;
  if(banner.hidden)return;
  const cut=waiting.filter(i=>i.interrupted&&!i.read),first=(cut.length?cut:waiting)[0];
  banner.append(el('strong','',state.unreadable?'Des reçus d’envoi sont illisibles':
    cut.length>1?count(cut.length,'envoi n’a pas','envois n’ont pas')+' de fin connue':cut.length?'Un envoi n’a pas de fin connue':
    waiting.length>1?count(waiting.length,'reçu d’envoi','reçus d’envoi')+' de plus de sept jours':'Un reçu d’envoi a plus de sept jours'),
   wxFormat.sentence(el('p'),...(state.unreadable?['Les envois directs restent bloqués. Ouvrez Actions à distance pour les retirer.']:
    [what(first),first.date&&wxFormat.dateNode(first.date),count(first.left,'poste à vérifier','postes à vérifier')+
    '. Rechargez le parc et relisez les états avant tout nouvel envoi. Rien ne repart tout seul.'])),
   box('actions',...(state.unreadable?[]:[act('sends-reload','Recharger et relire','rotate',()=>wxSource.hosts(()=>api.read(),true),'gradient')]),
    act('sends-see','Voir les envois','right',()=>{show('deploiement');card.scrollIntoView({block:'nearest'})}),
    act('sends-later','Plus tard','',()=>{later=reason();draw()},'link')))
 }
 function update(next){
  // Une réponse sans reçus ne dit rien : garder le dernier état connu.
  if(next===undefined)return;
  state=next&&typeof next==='object'?next:null;draw()
 }
 function purge(request,title){
  wxAdmin.call('SendsPurge',request,d=>{
   if(!d.token||!d.question)return;
   confirmBox(title,d.question,'Retirer',()=>wxAdmin.call('SendsPurgeConfirm',{token:d.token,answer:d.question},r=>update(r.sends)),false)
  })
 }
 const api=window.wxSends={
  // `done` reçoit le nombre de postes encore à vérifier.
  read(done){
   const before=installs();
   return wxAdmin.call('SendsRead',{},d=>{
    const left=new Set(list(d.sends?.items).filter(i=>i.op==='install').map(i=>i.package));
    verified=[...new Set([...verified,...before])].filter(name=>!left.has(name));update(d.sends);done?.(d.left+(d.unread||0))})
  },
  state:()=>state,
  show(){show('deploiement');if(!card.hidden)card.scrollIntoView({block:'nearest'})}
 };
 window.addEventListener('wxData',e=>update(e.detail?.sends??null));
 window.addEventListener('wxSent',e=>{if(e.detail)update(e.detail.sends)});
 for(const name of ['wxLogout','wxClear'])window.addEventListener(name,()=>{later='';verified=[];update(null)})
})();
