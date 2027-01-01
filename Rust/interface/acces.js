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
 '#accessError,#accessIssue{white-space:normal;overflow-wrap:anywhere;line-height:1.55;font-size:13px;color:var(--danger);padding:10px 12px;border-radius:10px;background:var(--wx-red,#fff1f4)}',
 '#accessPrivileges,#accessScopes details,#accessWaptRights{font-size:13px;overflow-wrap:anywhere;min-width:0}',
 '#accessPrivileges{display:grid;gap:8px;padding:12px 14px;background:var(--wx-soft);border-radius:12px}',
 '#accessPrivileges .ac-facts{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(150px,100%),1fr));gap:10px}',
 '#accessPrivileges .ac-facts>div{display:grid;gap:3px}#accessPrivileges small,#accessScopes details p,#accessWaptRights small{font-size:12px;color:var(--secondary)}',
 '#accessScopes details,#accessWaptRights{margin-top:7px}#accessScopes summary,#accessWaptRights summary{color:var(--wx-accent);font-weight:550;cursor:pointer}',
 '#accessScopes summary:focus-visible,#accessWaptRights summary:focus-visible{outline:2px solid currentColor;outline-offset:3px;border-radius:4px}',
 '#accessScopes .ac-title{display:flex;align-items:center;gap:8px}#accessWho p{font-size:12.5px;color:var(--secondary)}',
 '#accessScopes .ac-assignment:has(details[open]){border-top-color:var(--wx-accent)}',
 '#accessScopes .ac-blocked,#accessBar .ac-blocked{color:var(--danger)}',
 '#accessWaptRights .ac-list{max-height:36vh;overflow:auto;scrollbar-width:thin;margin-block:8px;overscroll-behavior:contain}',
 '#accessWaptRights .ac-item{display:flex;align-items:center;justify-content:space-between;gap:12px;padding:9px 5px;border-bottom:1px solid var(--line)}',
 '#accessWaptRights .ac-item>div{display:grid;gap:3px;min-width:0}#accessWaptRights .ac-item .tag{flex:none;max-width:45%}',
 '#accessWaptRead{align-items:center}#accessWaptRead>div{flex:1 1 300px;min-width:0}#accessWaptRead h3{margin:0}',
 '#accessWaptRights .ac-item b{font-weight:550}#accessWaptRights small{display:block;margin-block:5px}',
 '#accessBar button#accessRights{padding:7px;min-width:33px;color:var(--wx-accent);border-radius:10px;background:var(--wx-hover)}#accessRights span{display:none}'
 ].join('\n')));
 // Changer de compte abandonne les aperçus prêts à confirmer. Rust les nomme par type et
 // refuse le changement si la liste a bougé entre la question et l’accord.
 function guard(action,params,run,ask){
  send(action,{...params,preview:true},{direct:true,preview:true,prompt:'Recherche des aperçus en attente…',reply(r){
   notice();
   if(!r.ok){notice(r.error||'Vérification impossible. Rien n’a changé.','error');return}
   const waiting=arr(r.data?.waiting),go=()=>run(waiting.length?{abandon:waiting}:{});
   if(ask)ask(r.data||{},waiting,go);
   else if(!waiting.length)go();
   else confirmBox('Changer de compte ?','Des aperçus attendent votre accord. Le changement de compte les abandonne.','Changer de compte',go,true,'',
    {effects:waiting.map(w=>'Abandonner : '+w+'.'),untouched:['Rien n’est envoyé à WAPT ni à l’annuaire.','Annuler garde le compte et ces aperçus.']})
  }})
 }
 const change=(action,params)=>guard(action,params,more=>send(action,{...params,...more}));
 const remove=a=>guard('DeleteAccount',{id:a.id},()=>{},(seen,waiting)=>{
  const usages=arr(seen.usages);
  confirmBox('Supprimer le profil ?','« '+(a.label||a.user)+' » sera retiré de WAPTEXT.'+(usages.length?'':' Aucun usage ne l’emploie.'),'Supprimer',
   ()=>send('DeleteAccount',{id:a.id,seal:seen.seal,...(waiting.length?{abandon:waiting}:{})}),true,'',
   {effects:[...usages.map(u=>u.name+' : '+u.kind.toLowerCase()+' retiré. Remplacé par : '+u.next+'.'),
     ...seen.default?['Plus aucun profil par défaut au prochain lancement.']:[],'Le mot de passe enregistré sur ce PC est effacé.',...waiting.map(w=>'Abandonner l’aperçu : '+w+'.')],
    untouched:['Le compte du domaine et son mot de passe ne changent pas.','La connexion au serveur WAPT reste ouverte.']})
 });
 const head=el('h3'),hint=el('small','ac-hint'),error=node('div','accessError');error.setAttribute('role','alert');error.hidden=true;
 const select=node('select','accessSelect');select.setAttribute('aria-label','Profil Windows pour les outils distants');
 const use=cmd('accessUse','Utiliser','ok','outline',()=>{
  const id=select.value;
  if(assignment(scope())){change('UseAccount',{id,scope:scope()});return}
  if(id==='session')return;
  change('UseAccount',{id,...($('accessDefault').checked?{makeDefault:true}:{})})
 });
 const defaultLabel=tick('accessDefault','Par défaut au lancement');
 const manage=cmd('accessProfiles','Gérer','settings','link',()=>show('Compte'));
 const login=cmd('accessLogin','Se connecter','user','gradient',begin);
 const controls=box('ac-choose',select,defaultLabel,use,login,manage);
 const assignments=box('card',box('title-row',box('icon-box',icon('shield')),el('h2','','Usages Windows d’assistance')),el('p','','Un compte dédié remplace le compte commun pour les tâches choisies, y compris au prochain lancement. La connexion au serveur WAPT reste indépendante.'));
 assignments.id='accessScopes';$('apiAccount').closest('.card').after(assignments);
 // Le jeton du processus local ne décrit jamais les autorisations d’un
 // profil d’assistance, même si les deux noms d’utilisateur coïncident.
 let token={};
 const privileges=node('section','accessPrivileges');
 privileges.setAttribute('aria-label','Privilèges locaux');
 const requirements={
  remote:'Vérifiez sur le poste les autorisations utiles à l’opération choisie. L’accès à un partage, la lecture WMI, le pilotage du service et le redémarrage sont distincts.',
  directory:'Vérifiez la délégation sur l’objet et les unités concernés. Consulter une fiche ne confirme pas le droit de déplacer, de renommer ou de dépanner un compte.',
  laps:'Vérifiez la délégation de lecture du mot de passe géré sur le poste concerné. Elle dépend du périmètre défini dans l’annuaire.'
 };
 const picks={},usageDetails={},stateTags={};
 const blocked=usage=>token.bookUnreadable===true?'Carnet de comptes illisible':
  !assignment(usage)&&token.commonBlocked===true?'Profil commun indisponible':'';
 const commonName=()=>accounts.find(a=>a.id===active)?.user||
  (active==='session'?temporary||'Compte temporaire':active?'Profil Windows':'Session Windows');
 function renderToken(){
  const facts=box('ac-facts');
  for(const [key,title,yes,no] of [
   ['elevated','Exécution de WAPTEXT','Élevée','Non élevée'],
   ['localAdmin','Groupe Administrateurs local','Présent','Absent du jeton'],
   ['adminEnabled','Groupe actif dans la session','Oui','Non']
  ]){
   const fact=box('',el('small','',title),el('strong','',token[key]===true?yes:token[key]===false?no:'Indéterminé'));
   fact.dataset.fact=key;facts.append(fact)
  }
  const name=typeof token.user==='string'&&token.user.trim();
  privileges.replaceChildren(el('h3','','Session Windows locale · '+(name||'Utilisateur non communiqué')),facts,
   el('small','','Ces privilèges concernent la console sur ce PC. Les accès distants et les délégations dans l’annuaire se vérifient séparément.'));
  if(token.bookUnreadable===true||token.commonBlocked===true)privileges.append(el('strong','ac-blocked',
   token.bookUnreadable===true?'Carnet illisible. Les trois usages Windows sont bloqués.':'Profil commun indisponible. Les usages sans profil dédié sont bloqués.'))
 }
 // Qui fait quoi : un usage par ligne, avec le compte qui servira et ce qui le bloque déjà.
 const whoCard=box('card');whoCard.id='accessWho';assignments.after(whoCard);
 // Vérifications de mot de passe faites dans cette fenêtre, par profil. Tout changement de profil ou d’usage les efface.
 const tests=new Map();
 function renderWho(){
  const snap=window.wxSource?.current(),alive=snap&&!window.wxCoupure?.stale();
  const rows=[{use:'Serveur WAPT',user:snap?.user||'–',kind:'Session WAPT',
   issue:snap?(alive?'Aucun connu':'Hors session. Consultation seule.'):'Non connecté'}];
  for(const [usage,[label]] of Object.entries(scopes)){
   const own=assignment(usage),issue=blocked(usage),id=own?.id??active,at=tests.get(id);
   rows.push({use:label,user:issue&&!own?'–':own?.user||(active?commonName():token.user||'–'),
    kind:own?'Dédié':active==='session'?'Temporaire':active?'Commun':'Session Windows',issue:issue||'Aucun connu',at})
  }
  rows.push({use:'WAPTEXT sur ce PC',user:token.user||'–',kind:'Session Windows',issue:'Aucun connu'});
  whoCard.replaceChildren(el('h2','','Qui fait quoi'),
   el('p','','« Aucun connu » ne prouve pas un droit : chaque accès se vérifie sur la ressource visée.'),
   window.wxPanneau.list({caption:'Compte employé par usage',rows,columns:[{title:'Usage',cell:r=>r.use},{title:'Compte',cell:r=>r.user},{title:'Type',cell:r=>r.kind},
    {title:'Blocage connu',cell:r=>r.issue},{title:'Mot de passe vérifié',cell:r=>r.at?window.wxFormat.readNode(r.at):'–'}]}))
 }
 for(const event of ['wxData','wxClear','wxLogout','wxStale'])window.addEventListener(event,()=>queueMicrotask(renderWho));
 // Une relecture à la demande, datée. En échec, les droits de la connexion restent affichés.
 const waptRights=node('details','accessWaptRights'),waptRead=box('between',box('',el('h3','','Droits déclarés'),window.wxDroits.status()),window.wxDroits.button());
 waptRead.id='accessWaptRead';$('apiAccount').closest('.card').append(waptRead,waptRights);
 function renderWapt(snapshot){
  waptRights.replaceChildren();waptRead.hidden=waptRights.hidden=!snapshot;
  if(!snapshot){waptRights.open=false;return}
  const acl=window.wxDroits.acl,rows=Array.isArray(acl?.rows)?acl.rows:[];
  const summary=el('summary','',rows.length?'Droits de la session WAPT · '+rows.length+' entrées':'Droits WAPT non déterminés');
  waptRights.append(summary);
  // La projection native a déjà masqué les empreintes et écarté les champs
  // inconnus. La compatibilité en écriture du serveur n’est pas un droit.
  if(rows.length){
   const list=box('ac-list');list.tabIndex=0;
   list.setAttribute('role','region');list.setAttribute('aria-label','Droits déclarés par WAPT');
   for(const r of rows){
    const status=typeof r?.status==='string'&&r.status||'Indéterminé';
    const badge=el('span','tag'+(status==='Autorisé'?' ok':status==='Restreint'?' blue':''),status);
    const code=status==='Non accordé'&&window.wxDroits.can?.rights?.find(x=>String(r.name).endsWith(' · '+x.code))?.code;
    list.append(box('ac-item',box('',el('b','',r?.name||'Droit inconnu'),el('small','',r?.scope||'Périmètre inconnu'),...code?[window.wxDroits.link([code],r.name)]:[]),badge))
   }
   waptRights.append(list)
  }
  waptRights.append(el('small','',acl?.warning||'Les droits absents de ce relevé restent indéterminés. Chaque accès est contrôlé par WAPT.'),
   cmd('accessWaptAudit','Examiner les droits','shield','link',()=>show('acl')))
 }
 let shown=null;
 window.addEventListener('wxData',e=>{waptRights.open=false;renderWapt(shown=e.detail)});
 // Une relecture réussie montre sa liste.
 window.addEventListener('wxRights',()=>{if(!shown)return;if(window.wxDroits.fresh)waptRights.open=true;renderWapt(shown)});
 for(const event of ['wxClear','wxLogout'])window.addEventListener(event,()=>renderWapt(shown=null));
 renderWapt(null);
 for(const [usage,[label,info]] of Object.entries(scopes)){
  const pick=node('select','accessFor-'+usage);pick.setAttribute('aria-label','Compte dédié · '+label);
  const state=el('span','tag');state.dataset.usage=usage;stateTags[usage]=state;
  const apply=cmd('accessApply-'+usage,'Appliquer','ok','soft',()=>change('UseAccount',{id:pick.value,scope:usage}));
  pick.onchange=()=>{apply.disabled=pick.value===(assignment(usage)?.id||'')};
  const details=node('details','accessUsage-'+usage);
  details.append(el('summary'),el('p','',requirements[usage]));usageDetails[usage]=details;
  assignments.append(box('ac-assignment',box('fill',box('ac-title',el('h3','',label),state),el('p','',info),details),pick,apply));picks[usage]=[pick,apply]
 }
 assignments.append(privileges);
 function renderAssignments(){
  renderToken();
  for(const [usage,[pick,apply]] of Object.entries(picks)){
   const assigned=assignment(usage),issue=blocked(usage),summary=usageDetails[usage].firstChild;
   const origin=assigned?'Compte dédié':active==='session'?'Compte temporaire':active?'Profil commun':'Session Windows';
   summary.textContent=issue||[origin,assigned?.user||(active?commonName():token.user),'Droits non vérifiés'].filter(Boolean).join(' · ');
   summary.classList.toggle('ac-blocked',!!issue);
   // Dédié : profil propre à cet usage. Par défaut : profil commun retenu au lancement.
   const common=!assigned&&!issue&&accounts.find(a=>a.id===active&&a.default),tag=stateTags[usage];
   tag.textContent=assigned?'Dédié':common?'Par défaut':'–';tag.className='tag'+(assigned?' ok':common?' blue':'');
   tag.setAttribute('aria-label','État : '+(assigned?'profil dédié':common?'profil par défaut':'aucun profil retenu'));
   pick.replaceChildren(new Option('Compte commun · '+(token.commonBlocked===true?'Indisponible':commonName()),''));
   for(const a of accounts)pick.add(new Option(a.label===a.user?a.label:a.label+' · '+a.user,a.id));
   pick.value=assignment(usage)?.id||'';pick.disabled=!accounts.length;apply.disabled=true
  }
  renderWho()
 }
 const rights=cmd('accessRights','Voir les privilèges','shield','link',()=>{
  const details=usageDetails[scope()];
  show('Compte');details.open=true;details.firstChild.focus({preventScroll:true});details.scrollIntoView({block:'nearest'})
 });
 const bar=box('card tint',box('ac-line',box('ac-main',rights,box('fill',head,hint)),controls),error);bar.id='accessBar';bar.hidden=true;document.body.append(bar);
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
  const own=!!assignment(scope()),snap=window.wxSource?.current();
  context.textContent=own?'Ce groupe de tâches utilise un profil dédié. Pour revenir à un compte temporaire, sélectionnez « Reprendre le compte commun » dans la barre du poste puis cliquez sur « Utiliser ».':
   choice.hidden?'':'Windows vérifiera les identifiants avant de les enregistrer dans votre profil. Les droits sur chaque ressource restent nécessaires.';
  context.hidden=!context.textContent;
  // Deux connexions sans lien : ce qui est saisi ici ne touche jamais celle de WAPT.
  sides.replaceChildren(window.wxPanneau.facts([
   ['Cette fenêtre · Windows et annuaire',own?'Profil dédié à cet usage':choice.hidden?'Compte commun temporaire':'Profil enregistré','Sert aux outils Windows et à l’annuaire'+(choice.hidden?', jusqu’à la fermeture de WAPTEXT.':'.')],
   ['Connexion WAPT',snap?.user||'Non connectée','Indépendante. Rien ne change ici.']]))
 }
 remember.firstChild.onchange=showUsage;
 const submit=cmd('accessSubmit','Se connecter','shield','gradient',authorize);
 const cancel=cmd('accessCancel','Annuler','','outline',()=>dialog.close());
 const context=el('p'),sides=el('div');sides.id='accessSides';
 dialog.append(box('dialog-content stack',box('title-row',box('icon-box',icon('windows')),node('h2','accessHeading','','Compte d’assistance Windows')),
  sides,context,field('Compte du domaine',user),field('Mot de passe',password),remember,choice,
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
  guard(save?'SaveAccount':'SessionAccount',{},abandon=>{
   if(!dialog.open||!password.value)return;
   pendingName=name;
   const request={user:name,password:password.value,...abandon};
   password.value='';
   if(save)Object.assign(request,{id:'',label:name,isDefault:!usageChoice.value,...(usageChoice.value?{scope:usageChoice.value}:{})});
   try{if(!send(save?'SaveAccount':'SessionAccount',request))fail('La demande n’a pas pu être envoyée.')}
   finally{request.password=''}
  })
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
  const issue=blocked(scope());
  rights.title='Voir les privilèges · '+scopes[scope()][0];
  rights.setAttribute('aria-label',rights.title);rights.setAttribute('aria-controls',usageDetails[scope()].id);
  head.textContent=issue||saved?.user||commonName();
  hint.textContent=saved?.default?'Profil Windows par défaut · Outils distants':active==='session'?'Compte temporaire · Cette fenêtre':active?'Profil Windows actif · Outils distants':'Accès distant · Utilisez un compte habilité';
  hint.textContent=assigned?'Compte dédié · '+scopes[scope()][0]:scopes[scope()][0]+' · '+hint.textContent;
  if(issue)hint.textContent=scopes[scope()][0]+' · Accès bloqué';
  hint.classList.toggle('ac-blocked',!!issue);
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
 function result(action,r,asked){
  if(asked?.context.preview)return;
  if(r.ok&&action==='TestAccount'&&asked?.context.profile)tests.set(asked.context.profile,Date.now());
  if(r.ok&&['UseAccount','SaveAccount','DeleteAccount'].includes(action))tests.clear();
  if(r.ok&&['Init','UseAccount','SaveAccount','SessionAccount','DeleteAccount','TestAccount'].includes(action)){
   const t=r.data?.windowsToken;
   token={user:typeof t?.user==='string'?t.user:'',elevated:t?.elevated,localAdmin:t?.localAdmin,adminEnabled:t?.adminEnabled,
    bookUnreadable:t?.bookUnreadable,commonBlocked:t?.commonBlocked};
   if(action==='TestAccount'){renderToken();renderWho()}
  }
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
   if(!r.ok&&action==='Service'){set('serviceState','Non vérifié');set('serviceMode','Non vérifié');set('servicePath','–')}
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
 window.wxAccess={pageChanged:place,profiles,result,identity,guard,change,remove};
 place()
})();
