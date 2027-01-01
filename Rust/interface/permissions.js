;(()=>{
 'use strict';
 const host=document.getElementById('acl');
 if(!host||document.getElementById('perm-panel'))return;
 const el=(tag,cls='',text='')=>{const n=document.createElement(tag);n.className=cls;n.textContent=text;return n};
 function box(cls,...children){const n=el('div',cls);n.append(...children);return n}
 function id(n,key){n.id='perm-'+key;return n}
 function button(key,label,cls,onClick){
  const n=id(el('button',cls,label),key);n.type='button';n.onclick=()=>{if(!locked())onClick()};return n
 }
 function input(key,label,type='text'){
  const n=id(el('input'),key);n.type=type;n.placeholder=label;n.setAttribute('aria-label',label);
  n.autocomplete='off';n.spellcheck=false;return n
 }
 const number=n=>Number(n).toLocaleString('fr-FR');
 const labels={allow:'Autorisé',deny:'Refusé',unset:'Non défini',scope:'Restreint',opaque:'Format protégé'};
 const color=s=>s==='allow'?'ok':s==='deny'?'bad':s==='scope'?'warn':'blue';
 const tag=(label,kind='blue')=>el('span','tag '+kind,label);
 const css=el('style','',`
 #perm-panel{padding:17px 19px;gap:14px;min-width:0}
 #perm-panel h2{margin-bottom:3px}
 #perm-panel .per-head{display:flex;align-items:center;gap:10px;flex-wrap:wrap}
 #perm-panel .per-head>.fill{min-width:min(100%,180px)}
 #perm-panel .per-head small{display:block;line-height:1.55}
 #perm-panel .per-body{display:grid;grid-template-columns:minmax(188px,25%) minmax(0,1fr);align-items:start;gap:14px}
 #perm-panel .per-body>*{min-width:0;gap:10px}
 #perm-panel .per-sidebar{padding:10px;border:1px solid #d5e1f3;border-radius:12px;background:#f4f8ff}
 #perm-panel .per-people{display:flex;flex-direction:column;max-height:46vh;min-height:110px;gap:4px;overflow:auto;scrollbar-width:thin}
 #perm-panel .per-person{display:flex;flex-direction:column;align-items:flex-start;flex:none;text-align:left;background:#fff;color:#203e6e;border:1px solid #e6ecf7;padding:9px 10px;white-space:normal;gap:4px;min-width:0}
 #perm-panel .per-person[aria-pressed=true]{background:linear-gradient(115deg,#e1f0ff,#eceaff);border-color:#7da9ff}
 #perm-panel .per-person:hover{border-color:#3979da}
 #perm-panel .per-person strong{font-size:13px;overflow-wrap:anywhere;max-width:100%}
 #perm-panel .per-person small{font-weight:500;line-height:1.45;font-size:11px}
 #perm-panel .per-grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,285px),1fr));gap:7px;max-height:43vh;overflow:auto;padding:2px;scrollbar-width:thin}
 #perm-panel .per-line{display:flex;align-items:center;justify-content:space-between;gap:7px;background:#fff;padding:9px 10px;border:1px solid #dde7f5;border-radius:9px;font-size:12px;color:#213d6a;margin:0}
 #perm-panel .per-line.is-changed{background:#fffaed;border-color:#e0bb68}
 #perm-panel .per-line strong{font-size:12px;line-height:1.4}
 #perm-panel .per-line small{display:block;color:#647894;font-size:11px;font-weight:400;margin-top:3px}
 #perm-panel .per-line select{flex:0 0 116px;width:116px;font-size:12px;min-height:31px;padding:4px 6px}
 #perm-panel :is(input,select){min-width:0;width:100%;font-size:13px}
 #perm-panel .per-tags,#perm-confirm .per-tags{display:flex;align-items:center;gap:6px;flex-wrap:wrap}
 #perm-confirm{width:min(625px,calc(100vw - 30px))}
 #perm-confirm .per-diff{display:flex;flex-direction:column;max-height:32vh;overflow:auto;gap:7px}
 #perm-confirm .per-diff>div{border:1px solid #dfe7f3;border-radius:9px;padding:10px;font-size:13px}
 #perm-confirm .per-diff strong{font-size:13px;line-height:1.4}
 #perm-confirm .per-diff .tag{font-size:11px}
 #perm-confirm .field code{font-size:14px;letter-spacing:normal;text-transform:none;color:var(--ink);user-select:text;overflow-wrap:anywhere}
 @media(max-width:980px){#perm-panel .per-body{grid-template-columns:minmax(0,1fr)}#perm-panel .per-people{max-height:178px;min-height:0}#perm-panel{padding:12px}}
 @media(max-width:520px){#perm-panel .per-line{flex-wrap:wrap}#perm-panel .per-line select{flex:1 1 118px}}
 `);
 document.head.append(css);
 const load=button('load','Charger les comptes','pa-main',loadAccounts);
 const search=input('search','Rechercher un compte','search');
 const filter=id(el('select'),'filter');filter.setAttribute('aria-label','Filtrer les comptes');
 for(const [code,label] of [['all','Tous les comptes'],['edit','Modifiables'],['admin','Administrateurs'],['local','Comptes locaux'],['restricted','Droits restreints']])filter.add(new Option(label,code));
 const people=id(box('per-people'),'accounts'),counter=el('small'),detail=id(box('stack'),'detail');
 const body=box('per-body',box('per-sidebar stack',search,filter,counter,people),detail);body.hidden=true;
 const status=id(el('div','note'),'status');status.setAttribute('role','status');status.hidden=true;
 const panel=id(box('card pa-card',
   box('per-head',box('icon-box',window.icon('shield')),box('fill',el('h2','','Droits des utilisateurs'),
      el('small','','WAPT Enterprise 2.6.1 · Accès administrateur. Sélectionnez un compte existant pour consulter ou modifier ses droits directs. Avec WAPT 2.7, la liste se consulte seulement.')),load),
   status,body),'panel');
 host.prepend(panel);
 const dialog=id(el('dialog','pa-admin'),'confirm');dialog.setAttribute('aria-labelledby','perm-title');dialog.setAttribute('aria-describedby','perm-facts');document.body.append(dialog);
 let generation=0,accounts=[],rights=[],current=null,draft={},editing=false,delay=null;
 function notice(message='',warning=false){
  status.className='note'+(warning?' warning':'');status.textContent=message;status.hidden=!message
 }
 function clear(){
  generation++;dialog.close();dialog.replaceChildren();
  people.replaceChildren();detail.replaceChildren();body.hidden=true;load.textContent='Charger les comptes';
  load.disabled=filter.disabled=search.disabled=false;
  counter.textContent='';search.value='';filter.value='all';current=null;draft={};editing=false;accounts=[];rights=[];notice()
 }
 window.addEventListener('wxClear',clear);
 window.addEventListener('wxLogout',clear);
 window.addEventListener('wxData',clear);
 window.addEventListener('wxAutoRefresh',e=>{
  if(!editing)return;
  e.preventDefault();e.detail.reason='Des autorisations sont en cours de modification.';
  e.detail.mark=JSON.stringify([current?.id,draft])
 });
 const call=(op,params,done,onerror)=>{
  const epoch=generation;
  if(!window.wxAdmin?.call){notice('Ouvrez WAPTEXT avec le lanceur Windows.',true);return}
  window.wxAdmin.call('Permissions'+op,params,data=>{if(generation===epoch)done(data)},
   error=>{if(generation!==epoch)return;if(onerror)onerror();notice(window.wxMessages.shape(error||'Demande de droits refusée.','error').text,true)})
 };
 function loadAccounts(){
  if(editing||locked())return;
  clear();notice('Lecture des comptes et des droits…');call('List',{},data=>show(data))
 }
 function show(data,selectedId){
  clear();
  if(!Array.isArray(data?.accounts)||!Array.isArray(data.rights)||!data.rights.length){notice('Format des droits non reconnu.',true);return}
  if(!data.accounts.length){notice('Aucun compte dans la réponse du serveur.');return}
  accounts=data.accounts;rights=data.rights;
  current=accounts.find(a=>a.id===selectedId)||accounts.find(a=>!a.locked)||accounts[0];
  notice(data.message||(data.roles?'Présence de rôles. Ces comptes sont consultables en lecture seule.':''),!!data.roles);
  load.textContent='Actualiser les comptes';body.hidden=false;list();renderDetails()
 }
 function filtered(){
  const q=search.value.trim().toLowerCase();
  return accounts.filter(a=>a.name.toLowerCase().includes(q)&&(
   filter.value==='all'||filter.value==='admin'&&a.rights.admin==='allow'||filter.value==='local'&&a.local||
   filter.value==='edit'&&!a.locked||filter.value==='restricted'&&Object.keys(a.scopes).length))
 }
 function list(){
  const matches=filtered();
  counter.textContent=number(matches.length)+' sur '+number(accounts.length)+' comptes';
  people.replaceChildren();
  if(!matches.length){people.append(el('div','pa-empty','Aucun compte trouvé.'));return}
  const group=document.createDocumentFragment();
  for(const a of matches){
   const b=el('button','per-person');b.type='button';b.dataset.account=a.id;
   b.setAttribute('aria-pressed',String(current?.id===a.id));b.disabled=editing;
   b.append(el('strong','',a.name),el('small','',[
    a.rights.admin==='allow'?'Administrateur':a.local?'Compte local':'Compte WAPT',
    a.locked?'Lecture seule':''].filter(Boolean).join(' · ')));
   b.onclick=()=>{if(editing||current===a)return;current=a;notice();renderDetails();
    for(const n of people.children)n.setAttribute('aria-pressed',String(n===b))};
   group.append(b)
  }
  people.append(group)
 }
 function updateFilter(){
  if(editing)return;
  const found=filtered();
  if(!found.includes(current)){current=found[0]||null;renderDetails()}
  list()
 }
 search.oninput=filter.onchange=updateFilter;
 function renderDetails(){
  draft={};editing=false;load.disabled=search.disabled=filter.disabled=false;
  detail.replaceChildren();
  if(!current)return;
  const a=current;
  const summary=box('per-tags',tag(a.local?'Local':'Compte WAPT'),tag(a.otp?'OTP configuré':'OTP non indiqué',a.otp?'ok':'blue'),
                  tag(a.certificate?'Certificat associé':'Sans certificat associé'));
  if(a.expires){const end=tag('Échéance ','warn');end.append(wxFormat.dateNode(a.expires));summary.append(end)}
  if(a.hidden)summary.append(tag(number(a.hidden)+' droits supplémentaires préservés'));
  const grid=box('per-grid');
  const review=button('preview','Vérifier les changements','pa-main',preview);
  const reset=button('reset','Annuler les changements','outline',()=>{renderDetails();list();notice()});
  const count=el('small','fill');
  function track(){
   const n=Object.keys(draft).length;
   editing=n>0;reset.hidden=!editing;review.disabled=!editing;count.textContent=n===0?'Aucun changement':number(n)+(n===1?' modification':' modifications');
   load.disabled=filter.disabled=search.disabled=editing;
   for(const b of people.querySelectorAll('button'))b.disabled=editing
  }
  for(const [code,title] of rights){
   const state=a.rights[code]||'unset';
   const text=box('fill',el('strong','',title),el('small','',code));
   const row=el('label','per-line');row.append(text);
   if(a.locked||state==='scope'||state==='opaque'){
    row.append(tag(state==='scope'?'Périmètres · '+number(a.scopes[code]):labels[state],color(state)))
   }else{
    const select=id(el('select'),'right-'+code);select.setAttribute('aria-label',title);
    if(state==='unset')select.add(new Option('Non défini','unset'));
    select.add(new Option('Autorisé','allow'));select.add(new Option('Refusé','deny'));select.value=state;
    select.onchange=()=>{
     if(select.value===state)delete draft[code];else draft[code]=select.value==='allow';
     row.classList.toggle('is-changed',select.value!==state);track();notice()
    };
    row.append(select)
   }
   grid.append(row)
  }
  detail.append(el('h2','',a.name),summary);
  if(a.locked)detail.append(el('div','note',a.locked));
  detail.append(grid,el('small','','Les autorisations générales couvrent tous les périmètres. Les restrictions existantes restent intactes. Les droits hérités peuvent encore donner accès à une action.'));
  if(!a.locked){detail.append(box('per-head',count,reset,review));track()}
 }
 function preview(){
  if(!editing||!current||current.locked)return;
  const account=current;
  call('Preview',{id:account.id,changes:{...draft}},data=>{
   if(account!==current||data.name!==account.name||!data.token||!Array.isArray(data.diff)||!data.diff.length){notice('La prévisualisation est incomplète. Vérifiez le compte.',true);return}
   const diff=box('per-diff');
   for(const change of data.diff){
    diff.append(box('between',el('strong','',change.title),box('per-tags',tag(labels[change.before],color(change.before)),el('span','','→'),tag(labels[change.after],color(change.after)))))
   }
   const answer=input('answer','Nom exact du compte');
   const cancel=button('cancel','Annuler','outline',()=>dialog.close());
   // Rust décrit la modification et fixe sa durée. À zéro, la fenêtre se ferme sans rien envoyer.
   const facts=window.wxMessages.facts(data);
   const expire=text=>{dialog.close();notice(text,true);window.wxNotice?.(text,'warn')};
   const apply=button('apply','Appliquer les droits','danger',()=>{
     if(!dialog.open||answer.value!==account.name||account!==current)return;
     if(delay?.over())return delay.expire();
     const params={token:data.token,answer:answer.value};
     dialog.close();notice('Vérification du compte puis enregistrement…');
     call('Apply',params,result=>show(result,account.id),clear)
   });
   apply.disabled=true;answer.oninput=()=>{apply.disabled=answer.value!==account.name};
   // L’étiquette s’affiche en capitales. Le nom à recopier garde sa casse, que la réponse doit respecter.
   const verify=el('label','field'),wording=el('span','','Recopiez exactement le nom du compte ');
   wording.append(el('code','',account.name));verify.append(wording,answer);
   const inner=box('dialog-content stack',id(el('h2','','Modifier les droits de '+account.name),'title'),diff);
   if(data.diff.some(c=>c.code==='admin'&&c.after==='allow'))inner.append(el('div','note warning','Le compte obtiendra les droits d’administration sur tout le serveur.'));
   if(Number.isSafeInteger(data.admins))inner.append(el('p','per-admins','Autres administrateurs nominatifs sans expiration : '+number(data.admins)));
   delay?.stop();delay=window.wxMessages.limit(data,expire);
   inner.append(facts.length?id(box('wx-facts',...facts),'facts'):el('small','','Le serveur sera relu avant et après l’enregistrement. La confirmation expire après trois minutes.'),
    verify,box('between',...delay?[delay.node,delay.voice]:[],cancel,apply));
   dialog.replaceChildren(inner);dialog.showModal();cancel.focus();dialog.scrollTop=0
  })
 }
 dialog.onclose=()=>{if(!dialog.open){delay?.stop();delay=null;dialog.replaceChildren()}};
})();
