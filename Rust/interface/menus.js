;(()=>{
 'use strict';
 // Clic droit sur un compte, un groupe, une unité, un site ou un paquet. Chaque ligne dit quel objet
 // elle porte (`data-object`) et les gestes sont les boutons déjà présents dans ces vues. Aucun ne
 // modifie quoi que ce soit : il lit, prépare un aperçu ou montre le bouton dans la fiche.
 const txt=v=>String(v??'').trim(),low=v=>txt(v).toLowerCase();
 const park=()=>window.wxSource?.current?.()?.hosts||[];
 document.head.append(el('style','','.mn-shown{outline:3px solid var(--wx-accent,#2767ed);outline-offset:4px;border-radius:9px}'));

 // Chemin d’annuaire lu comme un emplacement, sans le domaine : Sites › Est › Postes.
 const plain=s=>s.replace(/(?:\\[\da-f]{2})+/gi,x=>{try{return decodeURIComponent(x.replaceAll('\\','%'))}catch{return x}}).replace(/\\(.)/g,'$1');
 const pieces=dn=>(txt(dn).match(/(?:\\.|[^,\\])+/g)||[]).map(p=>p.trim());
 const steps=dn=>pieces(dn).filter(p=>!/^dc=/i.test(p)).map(p=>plain(p.replace(/^[^=]*=/,'')));
 const place=dn=>steps(dn).slice(1).reverse().join(' › ');

 // Postes du parc chargé rattachés à l’objet. Une unité comprend ses sous-unités.
 const unit=dn=>'\n'+pieces(dn).map(p=>low(plain(p))).join('\n');
 const members=o=>o.ad!==undefined?park().filter(h=>low(h.site)===low(o.ad)):
  o.code?park().filter(h=>low(h.businessSite??h.site)===low(o.code)):
  o.dn?park().filter(h=>unit(h.ou).endsWith(unit(o.dn))):[];
 const without=(o,why)=>members(o).length?'':park().length?why:'Chargez d’abord le parc dans Postes.';
 // Un site métier s’écrit comme un critère : la recherche reste modifiable et son lien se copie.
 const bySite=code=>{if(window.wxPostes?.open('site:"'+txt(code).replace(/"/g,'')+'"')===false)notice('Actualisez le parc avant d’ouvrir ces postes.','warn')};
 const focus=(o,label)=>{if(!window.wxPostes?.focus(members(o),label+' · '+o.name))notice('Actualisez le parc avant d’ouvrir ces postes.','warn')};

 // Seules demandes qui partent d’un menu. Elles lisent, filtrent ou préparent un aperçu.
 const asks=Object.freeze({
  Annuaire:Object.freeze(['peek','archiveRow','detail','focusRow','observed','prefillUser','findGroup','findMember','findManager','nestedGroups','adTeam','adGroupUse','departureRead','alignOpen','lockouts','lastLogons','adChanges',
   'branch','tree','list','pin','adUnitPolicy','deskItem','deskLive','manageRelation','adRetireAccount','adRetireUnit','prepareAccountDisable','prepareAccountForceChange','prepareAccountEnforceExpiry','prepareGroupDelete']),
  Terrain:Object.freeze(['open','site','focus','focusFlags','focusCause','lots','lotsFlags','sheet']),Lieux:Object.freeze(['copyPlace','deletePlace'])});
 // Une étape attend la réponse de la précédente. Un refus ou un changement de vue arrête la suite.
 function ask(view,[step,...rest],then){
  if(!step)return then?.();
  const [op,key]=step,next=()=>ask(view,rest,then);
  if(!asks[view].includes(op))return;
  if(page===view)studioView.run(op,key,next);else show(view,{op,...(key==null?{}:{key}),next})
 }
 const directory=()=>$('Annuaire').querySelector('[data-studio]');
 // Amener un volet sous les yeux. Le focus reste sur le volet : Entrée ne presse aucun bouton.
 function look(selector,mark=false){
  const n=directory(),at=n.querySelector(selector);
  for(const old of n.querySelectorAll('.mn-shown'))old.classList.remove('mn-shown');
  if(!at)return false;
  window.wxVolets?.reveal(at);
  for(let d=at.closest('details');d;d=d.parentElement.closest('details'))d.open=true;
  if(mark)at.classList.add('mn-shown');
  if(!focusFree(n))return true;
  const panel=at.closest('details')?.querySelector('summary')||(at.matches('button')?at.closest('.card,.actions'):at);
  if(panel.tagName!=='SUMMARY')panel.tabIndex=-1;
  panel.focus({preventScroll:true});at.scrollIntoView({block:mark?'center':'start'});return true
 }
 // Une unité vide garde le bilan de la recherche, sans tableau.
 const results=()=>directory().querySelector('.ad-has-card')?look('.ad-card'):look('.ad-results')||look('.card:has(>.between [data-op=refresh])');
 const name=title=>title.replace(/…$/,'');
 // Le geste manque sur cette fiche. Le tableau des actions possibles donne le motif lu par Rust,
 // sinon `why` est la règle du geste.
 function explain(title,why){
  const line=/^ad-/.test(why)&&'.ad-gestures .'+why,row=line&&directory().querySelector(line);
  if(row)look(line,true);
  notice(name(title)+' · '+(row?row.querySelector('strong').textContent+'. '+row.querySelector('small').textContent:
   directory().querySelector('.ad-closed')?.textContent||!line&&why||'Absent de cette fiche. Vérifiez le type de l’objet et vos droits.'),'warn')
 }
 const card=o=>o.open?[o.open,['detail']]:[];
 // Lire la fiche, puis lancer une lecture et montrer sa réponse.
 const read=(op,key,panel)=>o=>ask('Annuaire',[...card(o),[op,key]],()=>look(panel));
 // Montrer le bouton ou la saisie. Rien ne part.
 const reveal=(title,selector,why,from=card)=>o=>ask('Annuaire',from(o),()=>{
  if(!look(selector,true))return explain(title,why);
  notice(name(title)+' · Vérifiez la fiche, puis utilisez l’élément encadré. Rien n’est envoyé.','ok')
 });
 // Préparer l’aperçu quand la fiche le permet. L’envoi garde son bouton et sa confirmation.
 const preview=(title,op,why,panel,from=card)=>o=>ask('Annuaire',from(o),()=>{
  const b=directory().querySelector('[data-op='+op+']');
  if(!b)explain(title,why);
  else if(b.disabled){look('[data-op='+op+']',true);notice(name(title)+' · '+b.nextElementSibling.textContent,'warn')}
  else ask('Annuaire',[[op,b.dataset.key]],()=>panel&&look(panel))
 });

 const user=o=>o.card&&o.type==='user',live=o=>!!o.key&&o.live,inside=o=>live(o)&&o.type!=='root',branch=o=>[['branch',o.key]];
 const copy=(id,title,key)=>[id,title,'copy',o=>send('Copy',{text:o[key]}),{shown:o=>!!o[key]}];
 // Une fiche ou un paquet se consulte en lecture seule. Ce qui mène à un envoi attend sa levée.
 const guarded=()=>window.wxGarde?.readOnly()?'Lecture seule activée. Désactivez-la en haut de l’écran.':'';
 const edits=(on,list)=>[on,'Depuis la fiche',list.map(([id,title,icon,how,feature,shown,reason=guarded])=>[id,title,icon,how(title),{feature:['Annuaire'].concat(feature),shown,reason,danger:true}])];
 // Un lieu sans code WAPT n’a pas zéro poste. Ils ne sont pas connus.
 const uncoded=o=>o.map?o.hosts==null:!!o.place&&!o.code,bare=o=>uncoded(o)?'Aucun code WAPT n’est associé à ce lieu.':'';
 const empty=o=>o.hosts?'':'Aucun poste sur ce site avec le filtre de la carte.';
 const stored={feature:['Annuaire','adDesk','adIndex'],shown:o=>!!o.copy};
 const changed=['ad-changed','Qui l’a modifié','rotate',read('adChanges','7','.ad-changes'),{feature:['Annuaire','adChanges'],shown:o=>!!o.card}];
 for(const [on,group,gestures] of [
  ...[['account','Lire la fiche et les groupes'],['group','Lire la fiche et les membres']].map(([on,title])=>[on,'',[
   ['ad-card',title,'tree',o=>ask('Annuaire',[...(o.open?[o.open]:[]),['detail']],()=>look('.ad-card')),{feature:'Annuaire',shown:o=>!!o.card}],
   ['ad-find','Rechercher dans l’annuaire','scan',o=>ask('Annuaire',[o.find],()=>o.find[0]==='prefillUser'?look('.ad-query'):results()),{feature:'Annuaire',shown:o=>!!o.find}],
   ['ad-stored','Ouvrir la copie locale','box',o=>ask('Annuaire',[['deskItem',o.copy]]),stored],
   ['ad-live','Relire dans l’annuaire','rotate',o=>ask('Annuaire',[['deskItem',o.copy],['deskLive',o.copy]],()=>look('.ad-card')),stored]]]),
  ['account','',[
   ['ad-hosts','Voir dans Postes','monitor',o=>ask('Annuaire',[...(o.open?[o.open]:[]),['focusRow']]),{feature:['Annuaire','Postes'],shown:o=>o.hosts>0}],
   ['ad-seen','Toutes les observations','fleet',o=>ask('Annuaire',[['observed',o.login]],()=>look('[data-op=observeFilter]')),{feature:'Annuaire',shown:o=>o.seen>0&&!!o.login}]]],
  ['account','Diagnostic',[
   ['ad-nested','Groupes imbriqués','tree',read('nestedGroups','groups','[data-op=nestedGroups]:not(.ad-incident *)'),{feature:['Annuaire','nestedGroups'],shown:o=>!!o.card}],
   ['ad-team','Voir l’équipe','user',read('adTeam',undefined,'.ad-team'),{feature:['Annuaire','adTeam'],shown:user}],
   ['ad-logon','Dernière connexion par contrôleur','network',read('lastLogons',undefined,'.ad-logons'),{feature:['Annuaire','lastLogons'],shown:user}],
   ['ad-locks','Diagnostic des verrouillages','lock',read('lockouts',undefined,'.ad-lockouts'),{feature:['Annuaire','lockouts'],shown:user}],
   ['ad-incident','Incident de sécurité','alert',o=>ask('Annuaire',card(o),()=>look('.ad-incident>dl')),{feature:['Annuaire','adIncident'],shown:user}],
   changed]],
  ['group','Diagnostic',[
   ['ad-nested','Membres imbriqués','tree',read('nestedGroups','members','[data-op=nestedGroups]:not(.ad-incident *)'),{feature:['Annuaire','nestedGroups'],shown:o=>!!o.card}],
   ['ad-use','À quoi sert ce groupe','scan',read('adGroupUse',undefined,'.ad-group-use'),{feature:['Annuaire','adGroupUse'],shown:o=>!!o.card}],
   changed]],
  edits('account',[
   ['ad-unlock','Déverrouiller…','lock',t=>reveal(t,'[data-op=accountUnlock]','ad-can-unlock'),'unlockAccount',o=>user(o)&&o.locked!==false],
   ['ad-reset','Réinitialiser le mot de passe…','key',t=>reveal(t,'[data-op=passwordReset]','ad-can-reset'),'passwordReset',user],
   ['ad-renew','Exiger un nouveau mot de passe…','key',t=>preview(t,'prepareAccountForceChange','ad-accountForceChange'),'accountForceChange',user],
   ['ad-lapse','Rétablir l’expiration du mot de passe…','key',t=>preview(t,'prepareAccountEnforceExpiry','ad-accountEnforceExpiry'),'accountEnforceExpiry',o=>user(o)&&o.forever===true],
   ['ad-expiry','Modifier l’échéance…','edit',t=>reveal(t,'details.ad-accountExpiry','ad-accountExpiry'),'accountExpiry',user],
   ['ad-join','Ajouter à un groupe…','plus',t=>reveal(t,'details.ad-membership'),'groupAdd',o=>!!o.card],
   ['ad-edit','Corriger la fiche…','edit',t=>reveal(t,'details.ad-directoryEdit'),'directoryEdit',o=>!!o.card],
   ['ad-move','Déplacer…','move',t=>reveal(t,'details.ad-userMove'),'userMove',user],
   ['ad-enable','Réactiver…','ok',t=>reveal(t,'[data-op=accountEnable]','ad-can-enable'),'enableAccount',o=>o.card&&o.enabled===false],
   ['ad-disable','Désactiver…','stop',t=>preview(t,'prepareAccountDisable','ad-accountDisable'),'accountDisable',o=>o.card&&o.enabled!==false],
   ['ad-options','Options de sécurité…','settings',t=>reveal(t,'details.ad-accountHarden'),'accountHarden',user,()=>''],
   ['ad-align','Aligner ses groupes…','user',()=>read('alignOpen',undefined,'.ad-align'),['groupAlign','nestedGroups'],user,()=>''],
   ['ad-leave','Préparer un départ…','user',()=>read('departureRead',undefined,'.ad-departure'),['accountDeparture','nestedGroups','adTeam'],user,()=>''],
   ['ad-retire','Examiner avant retrait…','alert',t=>preview(t,'adRetireAccount','','.ad-retire[open]'),'adRetire',o=>!!o.card,()=>'']]),
  edits('group',[
   ['ad-join','Ajouter un membre…','plus',t=>reveal(t,'details.ad-membership'),'groupAdd',o=>!!o.card],
   ['ad-edit','Corriger la fiche…','edit',t=>reveal(t,'details.ad-directoryEdit'),'directoryEdit',o=>!!o.card],
   ['ad-move','Déplacer…','move',t=>reveal(t,'details.ad-groupMove','Réservé aux groupes sans appartenance, sans compte principal et sans protection.'),'groupMove',o=>!!o.card],
   ['ad-delete','Supprimer le groupe vide…','trash',t=>preview(t,'prepareGroupDelete'),'groupDelete',o=>!!o.card]]),
  ...[['account','Retirer ce membre du groupe…'],['group','Retirer le compte de ce groupe…']].map(([on,title])=>edits(on,[
   ['ad-unlink',title,'close',()=>o=>ask('Annuaire',[o.drop],()=>look('.ad-membership')),'groupRemove',o=>!!o.drop]])),
  ...['account','group'].map(on=>[on,'Copier',[copy('ad-login','Copier l’identifiant','login'),copy('ad-path','Copier le chemin','dn')]]),
  ['ou','',[
   ['ou-list','Afficher le contenu','list',o=>ask('Annuaire',branch(o),()=>{
    // Le type de la recherche précédente cacherait une partie de l’unité.
    const type=directory().querySelector('.ad-query [name=kind]');if(type)type.value='all';
    ask('Annuaire',[['list']],results)
   }),{feature:'Annuaire',shown:live}],
   ['ou-tree','Charger les sous-unités','tree',o=>ask('Annuaire',[...branch(o),['tree']]),{feature:'Annuaire',shown:live}],
   ['ou-hosts','Voir les postes','monitor',o=>focus(o,'Unité'),{feature:'Postes',shown:o=>!!o.dn,reason:o=>without(o,'Aucun poste du relevé n’indique cette unité.')}],
   ['ou-policy','Stratégies liées','settings',o=>ask('Annuaire',[...branch(o),['adUnitPolicy']],()=>look('.ad-unit-policy')),{feature:['Annuaire','adUnitPolicy'],shown:o=>inside(o)&&o.type==='unit'}],
   ['ou-pin','Garder en favori','plus',o=>ask('Annuaire',[...branch(o),['pin']]),{feature:'Annuaire',shown:o=>inside(o)&&!o.pinned}],
   ['ou-unpin','Retirer des favoris','close',o=>ask('Annuaire',[...branch(o),['pin']]),{feature:'Annuaire',shown:o=>inside(o)&&o.pinned}]]],
  ['ou','Depuis cette unité',[
   ['ou-new','Créer une sous-unité…','plus','details.ad-ouCreate','ouCreate'],
   ['ou-user','Créer un compte…','plus','details.ad-account-create','accountCreate'],
   ['ou-group','Créer un groupe…','plus','details.ad-group-create','groupCreate'],
   ['ou-retire','Examiner avant retrait…','alert','','adRetire']].map(([id,title,icon,panel,feature])=>[id,title,icon,
    panel?reveal(title,panel,'',branch):preview(title,'adRetireUnit','','.ad-retire[open]',branch),
    {feature:['Annuaire',feature],shown:o=>o.create&&(panel?live:inside)(o),reason:()=>panel&&guarded(),danger:true}])],
  ['ou','Copier',[copy('ou-name','Copier le nom','name'),copy('ou-path','Copier le chemin','dn')]],
  ['site','',[
   ['site-hosts','Voir dans Postes','monitor',o=>o.map?ask('Terrain',[['focus',o.code]]):o.ad===undefined?bySite(o.code):focus(o,'Site AD'),{feature:'Postes',words:['postes de'],
    shown:o=>o.map||o.code||o.ad!==undefined,reason:o=>o.map?bare(o)||empty(o):without(o,'Aucun poste du relevé n’indique ce site.')}],
   ['site-flags','Examiner les signaux','alert',o=>ask('Terrain',[['focusFlags',o.code]]),{feature:'Postes',shown:o=>!!o.map,reason:o=>bare(o)||(o.signals?'':'Aucun signal sur ce site.')}],
   ['site-lot','Préparer un lot','list',o=>ask('Terrain',[['lots',o.code]]),{feature:'Lots',shown:o=>!!o.map,reason:o=>bare(o)||empty(o)}],
   ['site-lot-signals','Préparer un lot des postes en signal','list',o=>ask('Terrain',[['lotsFlags',o.code]]),{feature:['Lots','signalLot'],words:['lot signal seul'],shown:o=>!!o.map,reason:o=>bare(o)||(o.signals?'':'Aucun signal sur ce site.')}],
   ['site-map','Voir dans Sites et carte','location',o=>ask('Terrain',[['open'],['site',o.code]]),{feature:'Terrain',words:['carte'],shown:o=>!!o.code&&!o.map}],
   ['site-print','Imprimer la fiche…','print',o=>ask('Terrain',[...(o.map?[]:[['open']]),['sheet',o.code]]),{feature:['Terrain','print'],shown:o=>!!o.code}]]],
  ['site','Lieu',[
   ['site-edit','Modifier…','edit',editPlace,{feature:'Lieux',shown:o=>!!o.place}],
   ['site-twin','Dupliquer…','copy',o=>ask('Lieux',[['copyPlace',o.place]]),{feature:'Lieux',shown:o=>!!o.place}],
   ['site-drop','Supprimer…','trash',o=>ask('Lieux',[['deletePlace',o.place]]),{feature:['Lieux','removeSite'],shown:o=>!!o.place,reason:o=>o.held?wxFormat.plural(o.held,'poste')+' encore sur ce lieu. Donnez-leur un autre site d’abord.':'',danger:true}]]],
  ['site','Copier',[copy('site-name','Copier le nom','name')]],
  ['package','',[
   ['pkg-card','Fiche du paquet','box',o=>window.wxDepot.open(o.name),{effect:'read',feature:['Depot','packageCard'],words:['versions','retour','version d’avant']}],
   ['pkg-hosts','Installations','list',o=>window.wxDepot.launch('package',o.name,true),{feature:'Requetes',words:['installations']}],
   ['pkg-follow','Suivre cette version','wave',o=>window.wxDepot.follow(o),{feature:'Toolbox',shown:o=>!!o.version&&!window.wxDepot.followed(o)}],
   ['pkg-unfollow','Arrêter le suivi','stop',()=>window.wxDepot.unfollow(),{feature:'Toolbox',shown:o=>window.wxDepot.followed(o)}],
   ['pkg-deploy','Préparer une installation…','fleet',o=>installPackage(o.name),{feature:['deploiement','deploy.install','send'],words:['installer'],reason:guarded,danger:true}]]],
  ['package','Copier',[
   copy('pkg-name','Copier le nom','name'),
   ['pkg-version','Copier le nom et la version','copy',o=>send('Copy',{text:o.name+' '+o.version}),{shown:o=>!!o.version}]]]
 ])for(const [id,title,icon,run,more] of gestures)window.wxGestes.add(on,id,{title,icon,group,run,...more});

 // L’éditeur du lieu est déjà dans la ligne. Ses valeurs partent vers un aperçu.
 function editPlace(o){
  const b=$('Lieux').querySelector('[data-op=deletePlace][data-key="'+o.place+'"]'),fold=b?.closest('details'),row=b?.closest('tr');
  const enter=()=>$('Lieux').querySelector('.place-detail:has([data-op=deletePlace][data-key="'+o.place+'"]) [name=label]')?.focus();
  if(fold){fold.addEventListener('toggle',enter,{once:true});fold.open=true}else if(row){row.scrollIntoView({block:'nearest'});enter()}
 }

 // Ce que le menu écrit en haut, sous le nom de la cible.
 const kinds={user:'Utilisateur',computer:'Poste dans l’annuaire',group:'Groupe',member:'Membre du groupe',indirect:'Membre indirect',root:'Racine de l’annuaire',container:'Conteneur',unit:'Unité d’organisation'};
 const {plural}=wxFormat,line=(...a)=>a.filter(Boolean).join(' · ');
 function notes(on,o){
  if(on==='package')return [line('Paquet',o.version&&'version '+o.version)];
  if(on==='site')return [line(o.ad===undefined?'Site':'Site Active Directory',uncoded(o)?'sans code WAPT':o.map?plural(o.hosts,'poste'):(o.code||o.ad)&&park().length&&plural(members(o).length,'poste'),
   o.signals&&plural(o.signals,'poste')+' à examiner')];
  return [line(kinds[o.type]||(on==='ou'?kinds.unit:kinds[on]||'Compte'),low(o.login)!==low(o.name)&&o.login,o.enabled===false&&'désactivé',o.locked===true&&'verrouillé'),place(o.dn)]
 }
 // Répartition du tableau de bord ou de Supervision : un site métier, un site AD ou une unité.
 function category(row){
  let id,label;
  try{[id,label]=JSON.parse((row.dataset.category?row:row.querySelector('[data-category]')).dataset.category)}catch{return null}
  const o={site:{on:'site',code:label,name:label},rawSite:{on:'site',ad:label,name:label},ou:{on:'ou',dn:label,name:steps(label)[0]||label}}[id];
  return o&&members(o).length?o:null
 }
 const byId=uuid=>{const list=uuid?park().filter(h=>low(h.uuid)===low(uuid)):[];return list.length===1?list[0]:null};
 // Objet de la ligne touchée. Le plus proche l’emporte : un compte dans un tableau de postes.
 function find(node){
  const row=node.closest('[data-object],[data-host],.pa-option,.sv-entry[data-category]');
  if(!row)return null;
  let o;
  if(row.dataset.host)o={on:'host',host:park()[Number(row.dataset.host)]};
  else if(row.dataset.object){try{o=JSON.parse(row.dataset.object)}catch{return null}}
  else o=category(row);
  if(!o||!Object.hasOwn(window.wxGestes.kinds,o.on))return null;
  if(o.on==='host'||o.on==='installed'){
   const host=o.host||byId(o.uuid),title=host&&window.wxActions.called(host);
   if(host)return o.on==='host'?{row,on:'host',target:host,...title}:{row,on:'installed',target:{host,package:o.name},name:title.name,heads:[...title.heads,o.name]};
   // Poste absent du relevé. Le paquet garde ses propres gestes.
   if(o.on==='host')return null;
   o.on='package'
  }
  o.name=txt(o.name)||steps(o.dn)[0]||'';
  return {row,on:o.on,target:o,name:o.name,notes:notes(o.on,o)}
 }
 window.wxActions.delegate($('main'),find);
 // Dans la fiche, un renvoi montre le volet où le geste se prépare. Rien n’est envoyé.
 $('main').addEventListener('click',event=>{
  const to=event.target.closest?.('#Annuaire .ad-incident :is(.ad-show-options,.ad-show-groups)'),options=to?.matches('.ad-show-options');
  if(to&&!look(options?'details.ad-accountHarden':'[data-op=manageRelation]',true))explain(to.textContent,options?'ad-accountHarden':'Aucun lien direct ne se retire depuis cette fiche.')
 });
 window.wxMenus=Object.freeze({asks,path:steps})
})();
