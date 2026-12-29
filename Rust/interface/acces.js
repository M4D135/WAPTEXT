;(()=>{
 'use strict';
 // La page ne reçoit jamais les mots de passe enregistrés. Le carnet et
 // l’authentification Windows sont traités exclusivement par le moteur natif.
 const node=(type,id,cls='',text='')=>{const n=el(type,cls,text);if(id)n.id=id;return n};
 const box=(cls,...nodes)=>{const n=el('div',cls);n.append(...nodes);return n};
 const cmd=(key,title,symbol,cls,fn)=>{const n=button(title,symbol,cls,()=>{if(!locked())fn()});n.id=key;return n};
 const field=(title,n)=>{const label=el('label','field');label.append(el('span','',title),n);return label};
 const tick=(id,title)=>{const n=node('input',id);n.type='checkbox';const label=el('label','check');label.append(n,el('span','',title));return label};
 const tools=new Set(['Annuaire','Accueil','Partage','Service','Cache','Journaux','Reboot','Laps','Ou','Renommer','Parc','Toolbox']);
 const scopes={remote:['Postes distants','C$, cache, journaux, service, redémarrage, diagnostics et bilan Windows'],directory:['Annuaire','Explorateur, dépannage des comptes, déplacement, renommage et recherche des sites et services'],laps:['Windows LAPS','Consultation d’un compte géré dans l’annuaire']};
 const scope=()=>page==='Laps'?'laps':['Annuaire','Accueil','Renommer','Ou'].includes(page)?'directory':'remote';
 const assignment=usage=>accounts.find(a=>Array.isArray(a.scopes)&&a.scopes.includes(usage));
 const identity=usage=>assignment(usage)?.id??active;
 const supported=new Set(['DirectoryCard','Share','Service','Cache','OpenCache','Journaux','OpenLogs','StartService','RestartService','FindName','FindOU','Move','Rename','Names','Laps','Restart','Diagnostic','Fleet']);
 document.head.append(el('style','',[
 '#accessScopes .ac-assignment{display:grid;grid-template-columns:minmax(0,1.3fr) minmax(0,1fr) max-content;gap:12px;align-items:center;padding-top:12px;border-top:1px solid var(--line)}#accessScopes .ac-assignment p{font-size:12px;margin-top:3px}#accessScopes select{font-size:13px;width:100%;min-width:0}#accessScopes h3{font-size:14px}#accessScopes .ac-assignment button{min-height:33px;font-size:13px}',
 '@media(max-width:980px){#accessScopes .ac-assignment{grid-template-columns:minmax(0,1fr) auto}#accessScopes .ac-assignment>div:first-child{grid-column:1/-1}}',
 '#accessDialog .ac-option{display:grid;gap:7px}#accessDialog .ac-option small{font-size:12px;color:var(--secondary)}#accessDialog select{width:100%;font-size:13px}',
 '#accessBar{padding:13px 17px;gap:11px;min-width:0}#accessBar .ac-choose,#accessBar .ac-line{display:flex;align-items:center;gap:10px;flex-wrap:wrap;min-width:0}',
 '#accessBar .ac-main{display:flex;align-items:center;min-width:0;gap:11px;flex:1 0 min(260px,100%)}#accessBar h3{font-size:14px;overflow-wrap:anywhere}',
 '#accessBar select{font-size:13px;width:auto;min-width:165px;max-width:min(100%,345px)}#accessBar .ac-choose{max-width:100%}#accessBar button{font-size:12.5px;min-height:33px;padding:7px 10px}',
 '#accessBar small,#accessBar .check{font-size:12px;color:var(--secondary)}#accessBar .check input{width:15px;height:15px}#accessBar .ac-hint{margin-top:3px;display:block;overflow-wrap:anywhere}',
 '#accessDialog{width:min(482px,calc(100vw - 24px))}#accessDialog .field input{width:100%;font-size:14px}#accessDialog .check{align-items:flex-start;font-weight:600;line-height:1.55}',
 '#accessDialog .ac-protect{line-height:1.55;color:var(--secondary);font-size:12px;padding:10px 12px;border-radius:10px;background:var(--wx-soft)}',
 '#accessError,#accessIssue{white-space:normal;overflow-wrap:anywhere;line-height:1.55;font-size:13px;color:var(--danger);padding:10px 12px;border-radius:10px;background:var(--wx-red,#fff1f4)}'
 ].join('\n')));
 const head=el('h3'),hint=el('small','ac-hint'),error=node('div','accessError');error.setAttribute('role','alert');error.hidden=true;
 const select=node('select','accessSelect');select.setAttribute('aria-label','Profil Windows pour les outils distants');
 const use=cmd('accessUse','Utiliser','ok','outline',()=>{
  const id=select.value;
  if(assignment(scope())){send('UseAccount',{id,scope:scope()});return}
  if(id==='session')return;
  send('UseAccount',{id,...($('accessDefault').checked?{makeDefault:true}:{})})
 });
 const defaultLabel=tick('accessDefault','Par défaut au lancement');
 const manage=cmd('accessProfiles','Gérer','settings','link',()=>show('Compte'));
 const login=cmd('accessLogin','Se connecter','user','gradient',begin);
 const controls=box('ac-choose',select,defaultLabel,use,login,manage);
 const assignments=box('card',box('title-row',box('icon-box',icon('shield')),el('h2','','Comptes par usage')),el('p','','Un compte dédié remplace le compte commun pour les tâches choisies, y compris au prochain lancement. La connexion au serveur WAPT reste indépendante.'));
 assignments.id='accessScopes';$('profiles').before(assignments);
 const picks={};
 for(const [usage,[label,info]] of Object.entries(scopes)){
  const pick=node('select','accessFor-'+usage);pick.setAttribute('aria-label','Compte dédié · '+label);
  const apply=cmd('accessApply-'+usage,'Appliquer','ok','soft',()=>send('UseAccount',{id:pick.value,scope:usage}));
  pick.onchange=()=>{apply.disabled=pick.value===(assignment(usage)?.id||'')};
  assignments.append(box('ac-assignment',box('fill',el('h3','',label),el('p','',info)),pick,apply));picks[usage]=[pick,apply]
 }
 function renderAssignments(){
  const common=accounts.find(a=>a.id===active)?.user||(active==='session'?temporary||'Compte temporaire':'Session Windows');
  for(const [usage,[pick,apply]] of Object.entries(picks)){
   pick.replaceChildren(new Option('Compte commun · '+common,''));
   for(const a of accounts)pick.add(new Option(a.label===a.user?a.label:a.label+' · '+a.user,a.id));
   pick.value=assignment(usage)?.id||'';pick.disabled=!accounts.length;apply.disabled=true
  }
 }
 const bar=box('card tint',box('ac-line',box('ac-main',box('icon-box',icon('shield')),box('fill',head,hint)),controls),error);bar.id='accessBar';bar.hidden=true;document.body.append(bar);
 const dialog=node('dialog','accessDialog'),user=node('input','accessUser'),password=node('input','accessPassword');
 dialog.setAttribute('aria-labelledby','accessHeading');
 for(const n of [user,password]){n.autocomplete='off';n.spellcheck=false;n.autocapitalize='off'}
 user.maxLength=255;user.placeholder='DOMAINE\\identifiant ou identifiant@domaine';
 password.type='password';password.placeholder='Mot de passe Windows';password.maxLength=4096;
 const issue=node('div','accessIssue');issue.setAttribute('role','alert');issue.hidden=true;
 const remember=tick('accessRemember','Mémoriser le login et le mot de passe sur ce PC');
 const usageChoice=node('select','accessUsage');
 const choice=box('ac-option',field('Utiliser ce profil au prochain lancement',usageChoice),el('small','','Un profil dédié ne modifie pas le compte commun.'));
 choice.hidden=true;
 $('accountBtn').setAttribute('aria-label','Comptes et accès par usage');
 function showUsage(){
  choice.hidden=!remember.firstChild.checked;submit.disabled=!!assignment(scope())&&choice.hidden;
  if(assignment(scope())){
   context.textContent='Ce groupe de tâches utilise un profil dédié. Pour revenir à un compte temporaire, sélectionnez « Reprendre le compte commun » dans la barre du poste puis cliquez sur « Utiliser ».'
  }else context.textContent=choice.hidden?'Compte commun temporaire pour les outils Windows et l’annuaire de cette fenêtre, sauf si un profil dédié est déjà affecté. La connexion WAPT reste indépendante.':'Windows vérifiera les identifiants avant de les enregistrer dans votre profil. Les droits sur chaque ressource restent nécessaires.'
 }
 remember.firstChild.onchange=showUsage;
 const submit=cmd('accessSubmit','Se connecter','shield','gradient',authorize);
 const cancel=cmd('accessCancel','Annuler','','outline',()=>dialog.close());
 const context=el('p');
 dialog.append(box('dialog-content stack',box('title-row',box('icon-box',icon('windows')),node('h2','accessHeading','','Compte d’assistance Windows')),
  context,field('Compte du domaine',user),field('Mot de passe',password),remember,choice,
  el('div','ac-protect','Sans mémorisation, le compte reste actif dans cette fenêtre. Si vous cochez la case, Windows chiffre le mot de passe dans votre profil avec DPAPI. Utilisez cette option uniquement sur un poste de confiance.'),
  issue,box('actions',submit,cancel)));
 document.body.append(dialog);
 let temporary='',pendingName='';
 function clear(){password.value='';user.value='';$('accessRemember').checked=false;issue.hidden=true;issue.textContent='';context.textContent='';pendingName=''}
 function begin(){
  clear();
  usageChoice.replaceChildren();
  if(!assignment(scope()))usageChoice.add(new Option('Compte commun par défaut',''));
  usageChoice.add(new Option('Seulement pour cet usage · '+scopes[scope()][0],scope()));
  showUsage();
  if(!assignment(scope())&&active==='session')user.value=temporary;
  dialog.showModal();(user.value?password:user).focus()
 }
 function authorize(){
  if(locked()||!dialog.open||submit.disabled)return;
  const name=user.value.trim(),save=$('accessRemember').checked;
  issue.hidden=true;
  const fail=text=>{issue.textContent=text;issue.hidden=false};
  if(!name||!password.value){fail('Saisissez le compte et son mot de passe.');(name?password:user).focus();return}
  if(save&&name.length>100){fail('Pour un identifiant long, créez un profil avec un libellé court dans Comptes.');password.value='';return}
  const normalize=x=>(/[\\@]/.test(x)?x:(window.wxEnterprise?.netbios??'WXDEMO')+'\\'+x).toLowerCase();
  const existing=accounts.filter(a=>normalize(a.user)===normalize(name));
  if(save&&existing.length){
   password.value='';fail('Ce compte est déjà enregistré. Sélectionnez son profil ou modifiez son mot de passe dans Comptes.');return
  }
  pendingName=name;
  const request={user:name,password:password.value};
  password.value='';
  if(save)Object.assign(request,{id:'',label:name,isDefault:!usageChoice.value,...(usageChoice.value?{scope:usageChoice.value}:{})});
  try{if(!send(save?'SaveAccount':'SessionAccount',request))fail('La demande n’a pas pu être envoyée.')}
  finally{request.password=''}
 }
 dialog.addEventListener('keydown',e=>{if(e.key==='Enter'&&e.target.matches('input:not([type=checkbox])')){e.preventDefault();authorize()}});
 dialog.oncancel=e=>{if(locked())e.preventDefault();else clear()};
 dialog.onclose=clear;window.addEventListener('pagehide',clear);
 function adjust(){
  const session=select.value==='session',request=$('accessDefault');
  if(assignment(scope())){
   defaultLabel.hidden=true;request.disabled=true;use.disabled=select.value===identity(scope());return
  }
  defaultLabel.hidden=session;request.disabled=session;
  use.disabled=session||select.value===active&&!request.checked;
  request.parentElement.lastElementChild.textContent=select.value?'Par défaut au lancement':'Retirer le profil par défaut';
  if(!select.value&&!accounts.some(a=>a.default)){defaultLabel.hidden=true;request.checked=false}
 }
 select.onchange=()=>{$('accessDefault').checked=false;adjust()};$('accessDefault').onchange=adjust;
 function describe(){
  const assigned=assignment(scope()),saved=assigned||accounts.find(a=>a.id===active);
  head.textContent=saved?.user||(active==='session'?temporary||'Compte temporaire':'Session Windows');
  hint.textContent=saved?.default?'Profil Windows par défaut · Outils distants':active==='session'?'Compte temporaire · Cette fenêtre':active?'Profil Windows actif · Outils distants':'Accès distant · Utilisez un compte habilité';
  hint.textContent=assigned?'Compte dédié · '+scopes[scope()][0]:scopes[scope()][0]+' · '+hint.textContent;
  login.lastElementChild.textContent=assigned?'Nouveau profil':active?'Autre compte':'Se connecter';
  login.title='Choisir un compte d’assistance Windows';
  select.replaceChildren(new Option(assigned?'Reprendre le compte commun':'Session Windows',''));
  if(!assigned&&active==='session')select.add(new Option('Compte temporaire','session'));
  for(const a of accounts)select.add(new Option((a.default?'★ ':'')+a.label+(a.label!==a.user?' · '+a.user:''),a.id));
  select.value=identity(scope());select.hidden=use.hidden=!active&&!accounts.length;
  $('accessDefault').checked=false;adjust()
 }
 function place(){
  error.hidden=true;error.textContent='';
  const fleet=page==='Parc',root=fleet?$('desktopChecks'):page==='Accueil'?$('fcAnnuaire'):page==='Toolbox'?$('at-diagnostic'):$(page);
  bar.hidden=!root||!tools.has(page)||(page==='Accueil'&&root.hidden)||page!=='Annuaire'&&!fleet&&!!window.wxSource?.isLocal();
  if(bar.hidden)return;
  if(root.firstElementChild!==bar)root.prepend(bar);
  describe()
 }
 function result(action,r){
  if(!dialog.open&&action==='SessionAccount'&&r.ok)temporary=$('user').value.trim();
  if(dialog.open&&['SessionAccount','SaveAccount'].includes(action)){
   password.value='';
   if(!r.ok){issue.textContent=r.error||'Connexion refusée. Vérifiez le compte et les droits.';issue.hidden=false;pendingName='';setTimeout(()=>{if(dialog.open)password.focus()},0);return}
   if(action==='SessionAccount')temporary=pendingName;
   dialog.close();clear()
  }
  if(supported.has(action)&&!bar.hidden){
   error.textContent=r.ok?r.data?.warning||'':(r.error||'Accès distant impossible.');
   error.hidden=!error.textContent;
   if(!error.hidden)bar.scrollIntoView({block:'nearest'});
   if(!r.ok&&action==='Service'){set('serviceState','Non vérifié');set('serviceMode','Non vérifié');set('servicePath','—')}
  }
 }
 function profiles(){
  if(active!=='session')temporary='';
  error.hidden=true;error.textContent='';renderAssignments();describe();
  if(page==='Ou'||page==='Renommer'){resetOU();resetName()}
 }
 let firstSession=true;
 window.addEventListener('wxData',()=>{
  if(!firstSession)return;
  firstSession=false;
  if(window.wxEnterprise?.ask&&!active&&!assignment(scope())){
   setTimeout(()=>{if(!locked()&&!document.querySelector('dialog[open]')&&window.wxSource?.current())begin()},0)
  }
 });
 window.wxAccess={pageChanged:place,profiles,result,identity};
 place()
})();
