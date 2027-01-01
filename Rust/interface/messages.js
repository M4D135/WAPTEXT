;(()=>{
 'use strict';
 // Une seule forme pour les erreurs, les confirmations, les boutons grisés et
 // les écrans vides. Rust dit ce qui est parti. La page ne le devine jamais.
 if(window.wxMessages)return;
 const clean=v=>typeof v==='string'?v.trim():'';
 const lines=v=>Array.isArray(v)?v.map(clean).filter(Boolean):[];
 const fold=s=>s.normalize('NFD').replace(/\p{M}/gu,'').toLowerCase();
 const can=key=>window.wxFeatures?.can(key)!==false;
 // Les secondes gardent deux chiffres après une minute. La ligne ne bouge pas.
 const span=s=>s>=3600?Math.floor(s/3600)+' h '+String(Math.floor(s%3600/60)).padStart(2,'0'):s<60?s+' s':Math.floor(s/60)+' min '+String(s%60).padStart(2,'0')+' s';
 const EXPIRED='Confirmation expirée. Relancez la demande.',FAILED='Opération impossible.';

 // Écritures suivies par Rust, dans l’ordre de effects.rs. L’astérisque accorde
 // la suite de la phrase au féminin.
 const writes={
  accountEnable:'Réactivation du compte*',accountUnlock:'Déverrouillage du compte',
  groupAdd:'Ajout au groupe',groupRemove:'Retrait du groupe',
  userMove:'Déplacement du compte',groupMove:'Déplacement du groupe',
  accountHarden:'Renforcement du compte',accountEnforceExpiry:'Rétablissement de l’expiration',
  directoryEdit:'Correction de la fiche*',accountDisable:'Désactivation du compte*',
  accountExpiry:'Changement d’échéance',accountForceChange:'Demande de nouveau mot de passe*',
  ouCreate:'Création de l’unité*',ouDelete:'Suppression de l’unité*',leafDelete:'Suppression*',recycleRestore:'Restauration de l’objet*',
  groupCreate:'Création du groupe*',accountCreate:'Création du compte*',groupDelete:'Suppression du groupe*',
  passwordChange:'Changement du mot de passe',passwordReset:'Réinitialisation du mot de passe*',
  Move:'Déplacement du poste',Rename:'Renommage',Restart:'Redémarrage',
  StartService:'Démarrage du service',RestartService:'Redémarrage du service',
  ChangeService:'Changement du service',
  SessionMessage:'Envoi du message',CloseSession:'Fermeture de la session*',
  PlanRestart:'Annonce du redémarrage*',CancelRestart:'Annulation du redémarrage*',
  RefreshPolicies:'Actualisation des stratégies*',SeriesRestart:'Relance en série*',
  DeployConfirm:'Envoi',PermissionsApply:'Modification des droits*',ImagingConfirm:'Demande WADS*',
  PurgeCache:'Vidage du cache',wake:'Réveil du poste',wuaScan:'Recherche Windows Update*',removeHost:'Retrait de la fiche',cancelTask:'Annulation de la tâche*'
 };
 // Gestes sur une seule fiche : le serveur les reçoit, Rust les fait confirmer lui-même.
 const gestures=['wake','wuaScan','removeHost','cancelTask'];
 // Les autres demandes n’ont pas d’état. « Non terminé » reste vrai dans tous
 // les cas, même si une partie du travail a été faite.
 const reads={
  Network:'Vérification du réseau non terminée',System:'Lecture de Windows non terminée',Ping:'Mesure du réseau non terminée',
  Laps:'Lecture du compte géré non terminée',FindOU:'Recherche de la destination non terminée',FindName:'Vérification du nom non terminée',
  Names:'Chargement des sites non terminé',Service:'Lecture du service non terminée',Cache:'Analyse du cache non terminée',
  Journaux:'Lecture des journaux non terminée',Fleet:'Bilan des postes non terminé',LiveHardware:'Lecture du matériel non terminée',
  DirectoryCard:'Lecture de la fiche non terminée',DirectoryAccount:'Lecture de l’annuaire non terminée',Services:'Lecture des services non terminée',
  Sessions:'Lecture des sessions non terminée',
  Trust:'Lecture de l’approbation non terminée',Admins:'Lecture des administrateurs non terminée',
  Policies:'Lecture des stratégies non terminée',Crashes:'Lecture des événements non terminée',LastStart:'Lecture du dernier démarrage non terminée',
  SeriesStates:'Lecture des postes non terminée',SeriesSessions:'Lecture des sessions non terminée',TestAccount:'Vérification du compte non terminée',
  RefreshAdMetrics:'Relevé de l’annuaire non terminé',SupervisionDemo:'Chargement de la démonstration non terminé',
  Capabilities:'Contrôle du client WAPT non terminé',Deploy:'Contrôle avant envoi non terminé',CampaignPrepare:'Contrôle avant envoi non terminé',
  SetAside:'Mise de côté non enregistrée',CampaignPreview:'Simulation de la campagne non terminée',CampaignKeep:'Campagne non gardée',CampaignRestore:'Reprise de la campagne non terminée',
  CampaignForget:'Campagne gardée non effacée',CampaignDecide:'Choix non enregistré',CampaignRetry:'Reprise du poste non terminée',
  PermissionsList:'Lecture des droits non terminée',
  PermissionsPreview:'Contrôle avant modification non terminé',ImagingList:'Lecture de WADS non terminée',ImagingPrepare:'Contrôle avant envoi non terminé',
  KeptFleet:'Lecture du relevé gardé non terminée',LocalState:'Lecture des données gardées non terminée',Summaries:'Résumés du parc non lus',
  CheckPersonal:'Contrôle du certificat non terminé',DiscoverTLS:'Recherche du serveur non terminée',LogsRead:'Lecture du journal non terminée',
  QuickCheck:'Contrôle rapide non terminé',BitLocker:'Lecture des clés BitLocker non terminée',BitLockerKey:'Lecture de la clé BitLocker non terminée',Protection:'Lecture de la protection non terminée',AppState:'État de WAPTEXT non relu',Profiles:'Lecture des profils non terminée',
  PingBatch:'Test de connexion non terminé'
 };
 const api={
  hosts:'Relevé du parc non terminé',kept:'Ouverture du relevé gardé non terminée',connect:'Connexion à WAPT non terminée',probe:'Recherche du serveur non terminée',
  catalog:'Lecture du dépôt non terminée',package:'Lecture du paquet non terminée',host:'Lecture des paquets du poste non terminée',
  inventory:'Lecture de l’inventaire non terminée',tracking:'Lecture du suivi non terminée',tasks:'Lecture de la file non terminée',
  reports:'Lecture des rapports non terminée',report:'Lecture du rapport non terminée',equipment:'Lecture du matériel non terminée',
  agentUsers:'Lecture des utilisateurs non terminée',server:'Lecture du serveur non terminée',
  software:'Lecture des logiciels non terminée',updates:'Lecture des mises à jour non terminée',notes:'Lecture des notes non terminée',warranties:'Lecture des garanties non terminée',
  wakeInfo:'Lecture des adresses de réveil non terminée',extended:'Relevé étendu non terminé',
   fleetRead:'Lecture des relevés du parc non terminée',fleetSoftware:'Recherche du logiciel non terminée',
  fleetUpdates:'Lecture des correctifs non terminée',fleetUpdate:'Recherche du correctif non terminée',fleetAudit:'Lecture des audits non terminée',
  depot:'Contrôle du dépôt non terminé',packageCard:'Lecture de la fiche du paquet non terminée',
  fleetErrors:'Lecture des erreurs non terminée',fleetCauses:'Lecture des causes non terminée',
  serverCard:'Contrôle du serveur non terminé',
  myRights:'Droits déclarés non relus',roles:'Lecture des rôles non terminée'
 };
 const saves={
  SaveAccount:'Enregistrement du profil non terminé',SaveViews:'Enregistrement des vues non terminé',SavePins:'Enregistrement des widgets non terminé',
  ConsoleHistory:'Historique de la console non enregistré',
  SaveSupervision:'Enregistrement du tableau non terminé',SetupTLS:'Enregistrement de la connexion non terminé',
  ExportPresentation:'Export de la présentation non terminé',BoardMemory:'Versions du tableau non lues',ExportFleet:'Export du bilan non terminé',ExportTable:'Export du tableau non terminé',LocalKeep:'Réglage de la conservation non terminé',CreateHours:'Création du paquet non terminée',
  Notes:'Enregistrement de la note non terminé',Warranties:'Enregistrement des garanties non terminé',Solutions:'Enregistrement de la solution non terminé',HostCopy:'Copie de la fiche non terminée'
 };
 // Actes locaux ou outils externes. Ni lecture ni écriture suivie.
 const others={
  UseAccount:'Changement de compte non terminé',SessionAccount:'Ouverture de la session non terminée',DeleteAccount:'Suppression du profil non terminée',
  ApplyMenu:'Remplacement du menu non terminé',RestoreMenu:'Restauration du menu non terminée',
  PreviewMenu:'Comparaison du menu non terminée',
  Share:'Ouverture du partage non terminée',OpenCache:'Ouverture du dossier non terminée',OpenLogs:'Ouverture du dossier non terminée',OpenMaster:'Ouverture du dossier non terminée',OpenGuide:'Ouverture du guide non terminée',NewsSeen:'Fermeture des nouveautés non enregistrée',
  RemoteDesktop:'Ouverture du Bureau à distance non terminée',
  LocalErase:'Effacement des données gardées non terminé',LocalPreview:'Aperçu de l’effacement non terminé',LocalClear:'Effacement de la catégorie non terminé',Copy:'Copie non terminée',CopyLaps:'Copie non terminée',CopyBitLocker:'Copie non terminée',Waves:'Préparation des vagues non terminée'
 };
 const own=(table,key)=>Object.hasOwn(table,key)?table[key]:'';
 function describe(action,params={}){
  const directory=action==='Studio'&&params.module==='Annuaire';
  const op=clean(action==='Studio'?params.form?.op:params.op);
  if(action==='Api')return {action,kind:'Lecture',failure:own(api,op)};
  const key=directory||action==='Admin'?op:action==='Studio'?'':action;
  if(own(writes,key))return {action,key,name:writes[key],kind:'Écriture',asks:action!=='Admin'||gestures.includes(key)};
  if(own(reads,key))return {action,kind:'Lecture',failure:reads[key]};
  if(own(saves,key))return {action,kind:'Enregistrement',failure:saves[key]};
  if(directory&&/^(?:prepare|undoRecord|adPrepare|adPlan|departure(?:Disable|Groups)|alignPrepare|adRetire(?!Export))/.test(op))return {action,kind:'Lecture',failure:'Contrôle avant modification non terminé'};
  if(directory&&/^(?:tree|list|find\w*|search|ldapSearch|detail|refresh|open|openObject|groupLookup|manageRelation|nestedGroups|compareNested|explainGroup|lockouts|lastLogons|adChanges|adHygiene\w*|adAccountReview|adFieldRead|adTeam|adGroupUse|departureRead|departureOpen|align(?:Open|Pair|Read)|adList(?:Read|Recall|Book)|adCardBack|adDelegation|adPolicy|adRecycleRead|adUnitPolicy|adUnitCompare|adHealth\w*|adGaps\w*)$/.test(op))
   return {action,kind:'Lecture',failure:'Lecture de l’annuaire non terminée'};
  return {action,kind:action==='Studio'&&op==='open'?'Lecture':'Opération',failure:own(others,key)}
 }

 // Phrase d’erreur : ce qui n’est pas fait, ce qui est établi, la cause.
 const states={
  none:['non effectué','non effectuée','rien n’a été envoyé'],refused:['refusé','refusée','rien n’a été modifié'],
  partial:['fait en partie','faite en partie',''],uncertain:['à vérifier','à vérifier','']
 };
 // Une cause ne promet jamais elle-même qu’il ne s’est rien passé. Seul l’état
 // fourni par Rust permet de l’écrire.
 const promise=/(?:^|\s)rien n’(?:a|est) (?:été )?(?:envoyé|transmis|parti|changé|modifié)|(?:^|\s)aucune? (?:commande|demande|modification|écriture|opération|changement|envoi)(?: n’(?:a|est)(?: été)?)?(?: (?:envoyée?|transmise?|partie?|appliquée?|effectuée?|faite?))?[.!]?$/i;
 const sentences=s=>s.match(/\S.*?(?:[.!?…]+(?=\s|$)|$)/gs)||[];
 const kept=reason=>sentences(reason).filter(s=>!promise.test(s.trim())).join(' ');
 const upper=s=>s.charAt(0).toUpperCase()+s.slice(1);
 const same=(cause,title)=>fold(cause).startsWith(fold(title).split(' ')[0]);
 function phrase({name,failure},effect,reason){
  if(!name){
   if(!failure||reason===FAILED)return failure?failure+'.':reason;
   return same(reason,failure)?reason:failure+'. '+reason
  }
  const state=own(states,effect);
  if(!state)return reason;
  const cause=reason===FAILED?'':kept(reason),title=name.replace('*',''),proof=state[2];
  // Une cause qui nomme déjà l’opération ne reçoit pas un second titre.
  if(cause&&same(cause,title))return cause+(proof?' '+upper(proof)+'.':'');
  return title+' '+state[name.endsWith('*')?1:0]+(proof?', '+proof:'')+'.'+(cause?' '+cause:'')
 }

 // Prochaine action. Rust nomme la famille, la page ouvre l’écran existant.
 // Sans correspondance, aucun bouton.
 const steps={
  feature:()=>({label:'Ouvrir les réglages',run(){show('Reglages');const panel=$('wxFeatures');if(panel){panel.open=true;panel.scrollIntoView({block:'start'});panel.querySelector('summary').focus({preventScroll:true})}}}),
  connect:()=>({label:'Ouvrir la connexion',run:()=>$('apiOpen').click()}),
  reload:()=>window.wxSource?{label:window.wxSource.current()?'Actualiser le parc':'Charger le parc',run:()=>window.wxSource.hosts(()=>{},true)}:null,
  account:()=>can('Compte')?{label:'Ouvrir Comptes',run:()=>show('Compte')}:null,
  plan:request=>{
   const search={Move:'FindOU',Rename:'FindName'}[request?.key];
   return search&&window.wxPesto?{label:'Relancer la vérification',run:()=>window.wxPesto.prepare(search)}:null
  },
  read:()=>{
   const again=()=>page==='Annuaire'&&document.querySelector('#Annuaire [data-studio] button[data-op=refresh]:not(:disabled)');
   return again()?.checkVisibility()?{label:'Relire la fiche',run:()=>again()?.click()}:null
  },
  work:(request,text)=>can('showWork')&&window.wxFraicheur?.blocked(text)?{label:'Voir le travail',run:()=>window.wxFraicheur.reveal(text)}:null
 };
 // Les messages écrits par la page suivent les mêmes familles.
 const families=[['work',/^Actualisation automatique reportée\./],['feature',/^Fonction désactivée|désactivée dans la configuration/],['connect',/(?:^|\s)(?:Rec|C)onnectez-vous/],
  ['reload',/Actualisez (?:le parc|le relevé|Postes)|Relisez le parc/]];
 const family=text=>families.find(([,pattern])=>pattern.test(text))?.[0];
 const step=(name,request,text)=>name&&Object.hasOwn(steps,name)?steps[name](request,text):null;

 const asked=new Map();
 let last=null,shown=null,expired=false,job=null,clock=0;
 function sent(action,params={}){
  // Une série, l’annuaire et l’administration nomment eux-mêmes ce qu’ils visent. Le poste choisi en haut n’y est peut-être pas.
  const request={...describe(action,params),target:params.targets||['Studio','Admin'].includes(action)?'':clean(params.target),uuids:params.uuids,rid:params.rid};
  last=null;asked.set(params.rid||action,request);
  if(locked()){expired=false;start(request)}
 }
 // À appeler avant de distribuer la réponse. Les vues lisent ensuite la même cause.
 function heard(response){
  const action=response?.action;
  if(typeof response?.ok!=='boolean'||['Confirmation','Progress','Stop','SaveStyle'].includes(action))return;
  // Une réponse sans numéro vaut pour la plus ancienne demande de la même action.
  const key=response.rid??[...asked].find(([,r])=>r.action===action)?.[0],request=asked.get(key);
  if(!request)return;
  asked.delete(key);
  // Un envoi WAPT nomme ses postes dans sa réponse, une demande WADS dans la sienne. Une série les annonce elle-même.
  if(request.name&&(request.target||request.uuids||request.key==='DeployConfirm')&&response.effect!=='none')window.dispatchEvent(new CustomEvent('wxWritten',{detail:{...request,ok:response.ok,effect:clean(response.effect),said:clean(response.ok?response.data?.message:response.error),data:response.data}}));
  // Une lecture en tâche de fond peut finir pendant une écriture ou sa question. Elle n’en ferme aucune.
  if(job&&(response.rid==null?job.action===action:job.rid===response.rid)){
   stop();
   if(expired&&!response.ok){response.error=EXPIRED;response.decision='expired'}
   expired=false
  }
  // Une lecture WAPT peut échouer en gardant sa session. L’erreur est alors dans ses données.
  const soft=response.ok&&action==='Api'?clean(response.data?.error):'',ok=response.ok&&!soft;
  const reason=clean(ok?response.data?.message:soft||response.error)||(ok?'':FAILED);
  last=ok&&!response.effect?null:{ok,reason,request,effect:response.effect,decision:response.decision,
   next:response.closed===true||response.data?.closed===true?'connect':response.next}
 }
 function shape(message,kind){
  const text=clean(message)||'Prêt.';
  if(kind==='busy')return {text,kind,action:null};
  // Une lecture automatique remet la phrase précédente. Elle retrouve son bouton.
  if(!last||text!==last.reason)return shown=shown?.text===text?{...shown,kind}:{text,kind,action:step(family(text),null,text)};
  const {ok,request,effect,decision,next}=last,doubt=effect==='partial'||effect==='uncertain';
  // Annuler est un choix. Laisser passer le délai n’est pas une panne.
  if(decision)return shown={text,kind:decision==='cancelled'?'info':'warn',action:null};
  return shown={text:ok?(doubt?kept(text)||text:text):phrase(request,effect,text),kind:ok||doubt?'warn':kind,
   action:step(next||family(text),request)}
 }

 // Phrase d’une écriture dans sa propre vue. Un arrêt certain dispense du contrôle proposé.
 function verdict(message,effect,check){
  const said=shape(message,'error').text;
  return ['none','refused'].includes(effect)?said:said+' '+check
 }

 // Barre du bas : nature et durée du travail, aide d’un bouton grisé. L’action
 // proposée passe par notice(), avec celle des autres messages.
 const bar=$('footer'),work=el('small'),hint=el('span');
 work.id='statusWork';hint.id='statusHint';
 work.hidden=hint.hidden=true;hint.setAttribute('aria-hidden','true');
 $('status').after(work);bar.append(hint);
 // Avant l’accord, une écriture n’est encore qu’un contrôle.
 function tick(){
  if(!job||!locked()){stop();return}
  const seconds=Math.floor((performance.now()-job.since)/1000);
  work.hidden=seconds<1;
  work.textContent=decision?'En attente de votre accord':(job.asks?'Contrôle':job.kind)+' · '+span(seconds)
 }
 function start(request){job={...request,since:performance.now()};work.hidden=true;clearInterval(clock);clock=setInterval(tick,250)}
 function stop(){job=null;clearInterval(clock);clock=0;work.hidden=true}
 function approved(){
  delay?.stop();expired=false;
  if(job){job.asks=false;job.since=performance.now();tick()}
 }

 // Confirmation native : avant et après, compte utilisé, deux listes et un délai, tous écrits par Rust.
 function facts(data){
  const blocks=[],rows=(Array.isArray(data?.changes)?data.changes:[]).filter(r=>['label','before','after'].every(k=>clean(r?.[k])));
  if(rows.length){
   const table=el('table','wx-changes'),head=el('tr'),body=el('tbody'),top=el('thead');table.setAttribute('aria-label','Ce qui change');
   const cell=(tag,text,scope)=>{const node=el(tag,'',text);if(scope)node.scope=scope;return node};
   head.append(...['Élément','Avant','Après'].map(text=>cell('th',text,'col')));top.append(head);
   body.append(...rows.map(r=>{const line=el('tr');line.append(cell('th',r.label,'row'),cell('td',r.before),cell('td',r.after));return line}));
   table.append(top,body);
   const frame=el('div','ws-scroll');frame.append(table);blocks.push(frame)
  }
  if(clean(data?.operator))blocks.push(el('p','wx-who','Compte utilisé · '+clean(data.operator)));
  for(const [title,list,name] of [['Ce qui va se passer',lines(data?.effects),'does'],['Ce qui ne se fera pas',lines(data?.untouched),'spares']]){
   if(!list.length)continue;
   const items=el('ul'),block=el('div','wx-fact');
   block.dataset.fact=name;items.append(...list.map(line=>el('li','',line)));
   block.append(el('h3','',title),items);blocks.push(block)
  }
  return blocks
 }
 const calls=[[60,'Il reste une minute.'],[30,'Il reste 30 secondes.'],[10,'Il reste 10 secondes.']];
 // Sans durée native, aucun compte à rebours : une confirmation locale n’expire pas.
 function limit(data,end){
  const seconds=data?.expires;
  if(!Number.isInteger(seconds)||seconds<0)return null;
  const node=el('small','wx-delay'),voice=el('span','wx-sr'),wall=Date.now(),steady=performance.now();
  node.setAttribute('role','timer');voice.setAttribute('role','status');
  // La veille arrête une horloge, un réglage de l’heure décale l’autre. La plus avancée décide.
  const left=()=>Math.max(0,Math.ceil(seconds-Math.max(Date.now()-wall,performance.now()-steady)/1000));
  let before=Infinity,timer=0;
  const draw=()=>{
   const now=left();
   if(now===before)return;
   node.textContent='Expire dans '+span(now);node.dataset.soon=String(now<=30);
   // Trois annonces suffisent. Lire chaque seconde couvrirait la question.
   if(before!==Infinity)for(const [at,text] of calls)if(before>at&&now<=at)voice.textContent=text;
   before=now
  };
  // À zéro, end reçoit la phrase commune. expire sert aussi à un accord cliqué trop tard.
  const halt=()=>{clearInterval(timer);timer=0},expire=()=>{halt();end(EXPIRED)};
  timer=setInterval(()=>{draw();if(!left())expire()},250);draw();
  return {node,voice,over:()=>!left(),stop:halt,expire}
 }
 const dialog=$('confirmDialog');
 let delay=null;
 function finish(){if(dialog.open){expired=true;dialog.close()}}
 // Préparer la fenêtre commune. Vrai si Rust a décrit les effets.
 function ask(data){
  delay?.stop();
  const blocks=facts(data);
  delay=limit(data,finish);
  $('confirmFacts').replaceChildren(...blocks);hide('confirmFacts',!blocks.length);
  $('confirmTime').replaceChildren(...(delay?[delay.node,delay.voice]:[]));hide('confirmTime',!delay);
  return blocks.length>0
 }
 // Un minuteur peut prendre du retard. L’échéance est relue au moment du clic.
 function late(){
  if(!delay?.over())return false;
  finish();return true
 }
 dialog.addEventListener('close',()=>{if(!dialog.open){delay?.stop();delay=null}});

 // Un bouton grisé garde son état natif. Le survol et la tabulation disent ce
 // qui lui manque, sans le rendre actif. Une vue peut poser data-why elle-même.
 const REMOTE='Cette commande est réservée à un poste distant.',HOST='Indiquez d’abord un poste en haut de la fenêtre.';
 const PARC='Chargez d’abord le parc.',LOT='Cochez d’abord des postes dans la liste.',NONE='Aucun poste dans cette vue.';
 const AWAY='Des postes cochés sont hors du filtre. Affichez d’abord toute la sélection.';
 const RECORD='Sélectionnez une seule fiche WAPT avec un UUID unique.',COLUMNS='Exécutez d’abord une lecture pour obtenir ses colonnes.';
 const text=id=>clean($(id)?.textContent);
 const label=b=>clean(b.getAttribute('aria-label'))||clean(b.labels?.[0]?.textContent)||clean(b.textContent)||b.title;
 const named=table=>b=>own(table,label(b));
 const parc=()=>window.wxSource?.current()?'':PARC;
 const lot=()=>parc()||(Number($('machineSelected')?.dataset.count)?'':LOT);
 // La première phrase trouvée sert. Les cas précis passent avant les noms communs.
 const why=[
  // Fenêtres de confirmation.
  ['#approve',()=>!$('confirmCheck').hidden&&!$('confirmReviewed').checked?'Cochez d’abord la case de vérification.':'Recopiez d’abord la valeur affichée.'],
  ['#deploy-send','Saisissez d’abord le nombre de postes.'],
  ['#perm-apply','Recopiez d’abord le nom du compte.'],
  ['#imaging-submit','Cochez la case et recopiez la phrase affichée.'],
  ['#stop','L’arrêt est déjà demandé.'],
  // Poste indiqué en haut de la fenêtre.
  ['[data-pc]',b=>b.title===REMOTE?REMOTE:HOST],
  ['#startPing',HOST],
  ['#useIP','Aucune adresse IP connue pour ce poste.'],
  ['#follow',REMOTE],
  ['#copyPing,#pgExport','Lancez d’abord une mesure.'],
  ['#copyInventory,#ivProperties,#ivSummary','Lisez d’abord l’inventaire du poste.'],
  ['#copyLaps','Consultez d’abord LAPS. Une seule copie est possible, pendant une minute.'],
  ['#move','Vérifiez d’abord la destination.'],
  ['#rename','Vérifiez d’abord la disponibilité du nom.'],
  ['#eqResults button,.tw-tools button','Aucun résultat à copier.'],
  ['#hostAct',HOST],['#fcTicket',()=>pc()?RECORD:HOST],
  ['#fcComputer,#fcRead,#fcCompareRead,#tkReadCard',()=>!pc()?HOST:window.wxSource.isLocal()?REMOTE:RECORD],
  ['#fcAgentUsers',()=>text('fcUserInfo')],
  ['#inventoryWapt',()=>text('ivNotice')||(pc()?RECORD:HOST)],
  ['#ivActivityRead',()=>clean($('ivActivity').querySelector('p')?.textContent)],
  ['#ivLiveRead',()=>text('ivLiveNote')],
  ['#repairRead',PARC],
  ['#repairVerified,#repairRestart',b=>window.wxSource.isLocal()?REMOTE:b.id==='repairRestart'&&!$('repairVerified').disabled?'Cochez d’abord la case de vérification.':'Lisez d’abord la file et le service du poste.'],
  ['#repairDetach,#repairRestore','Choisissez d’abord une dépendance.'],
  ['#Operations [data-op=journalErase]','Le journal est déjà vide.'],
  // Liste de noms et bilan Windows.
  ['#copyList,#copyLines,#saveList,#toFleet,#useList',()=>locked()?'Attendez la fin de la conversion.':'Ajoutez d’abord des noms de postes.'],
  ['#listPostes',b=>/^Aucun/.test(b.title)?b.title:'Ajoutez d’abord des noms de postes.'],
  ['#fleetStart','Ajoutez d’abord les postes à contrôler.'],
  ['#fleetExport','Lancez d’abord le bilan.'],
  ['.at-selection button','Aucun poste dans cette sélection.'],
  // Postes et Lots.
  ['#machineAll',()=>Number($('machineCount').dataset.count)?'Tous les postes de cette vue sont déjà cochés.':NONE],
  ['#machineTotal,#machineView,#machineInvert,#machinePageToggle',()=>parc()||NONE],
  ['#machineMasked',()=>lot()||'Tous les postes cochés sont dans la vue.'],
  ['#machineEligible',b=>lot()||(b.firstElementChild.textContent==='–'?'Ce relevé ne précise pas les postes éligibles.':'Aucun poste coché n’est joignable avec une identité unique.')],
  ['#machineKeep',()=>lot()||($('machineQueryHint')?.hidden===false?'Corrigez d’abord la recherche.':'Tous les postes cochés sont déjà dans le filtre.')],
  ['#machineSubtract',()=>lot()||'Aucun poste coché dans le filtre.'],
  ['#machineOnline',()=>lot()||'Tous les postes cochés sont déjà joignables.'],
  ['#machineUndo','Aucune modification à annuler.'],
  ['#machineCompare',b=>b.title],
  ['#machineFleetAudit',()=>lot()||AWAY],
  ['#machinePing',()=>lot()||(Number($('machineSelected').dataset.count)>100?'Cent postes au plus.':AWAY)],
  ['#machineAddTerm','Saisissez d’abord une valeur, sans guillemets.'],
  ['#machineTable tbody input','Cette fiche n’a pas de nom.'],
  ['#machineGroupSave',PARC],
  ['#machineGroupApply',()=>parc()||'Ce choix ne change aucune case.'],
  ['#machineGroupRemove','Choisissez d’abord un ensemble.'],
  ['#machineColumnApply',()=>text('machineColumnCount')],
  ['#machineColumnCheck','Aucune valeur dans la liste.'],
  ['#machineColumnUncheck','Aucune valeur cochée.'],
  ['#machineColumnClear','Aucun filtre sur cette colonne.'],
  ['#machineColumnClearAll','Aucun filtre à effacer.'],
  ['.tw-columns input',b=>b.checked?'Cette colonne reste affichée.':''],
  ['.tw-columns button','Cette colonne ne va pas plus loin.'],
  ['#machineCopy,#machineExport,#machinePrint',NONE],
  ['#machineValue1,#machineValue2','Cette condition ne demande pas de valeur.'],
  ['#machinePicked,#machineReview,#machineList,#machineWindows,#machinePesto,#machineDeploy,#machineWads,#waveBuild,#waveUrgent,#deploy-prepare,#cart-simulate,#wads-prepare,#imaging-schedule,#imaging-cancel',()=>lot()||AWAY],
  // Déploiement, WADS et droits WAPT.
  ['[data-deploy-op]','Ce client WAPT ne propose pas cette action.'],
  ['#cart-add,#waveMode,#wavePilot,#waveSize,#waveOnline','Fermez d’abord la simulation en cours.'],
  ['#cart-prepare,#cart-read,[data-step-track]',()=>$('cart-restore')?.hidden===false?'La sélection a changé. Rétablissez la sélection initiale.':'Vérifiez d’abord le client WAPT.'],
  ['.pa-track',b=>b.title],
  ['#wads-save',()=>lot()||'Vérifiez d’abord la sélection.'],
  ['#perm-preview','Aucun changement à vérifier.'],
  ['#perm-load,#perm-search,#perm-filter,.per-person','Vérifiez ou annulez d’abord les changements en cours.'],
  // Tableau de bord, requêtes et Supervision.
  ['#dash-postes,#dash-group-open','Aucun poste ne correspond aux filtres.'],
  ['#dashboard button',named({'Préparer le bilan Windows':'Aucun poste ne correspond aux filtres.','Effacer les filtres':'Aucun filtre actif.'})],
  ['.pa-task','Aucun poste concerné.'],
  ['[id^=pinCheck-]','Ce widget ne donne pas la liste de ses postes.'],
  ['[id^=qualityShow-]','Aucune fiche concernée.'],
  ['[data-uuid-filter]','La page Postes est masquée dans les réglages.'],
  ['#q-postes',()=>parc()||'Aucun poste du parc dans ce résultat.'],
  ['#q-prepare','Aucun nom de poste dans ce résultat.'],
  ['#q-pin','Ce graphique n’affiche aucune donnée.'],
  ['#q-clear-history','L’historique est vide.'],
  ['.q-recent button','Cette demande ne peut pas être rejouée.'],
  ['#qbAdd',()=>document.querySelectorAll('#qbRules>.qb-rule').length<12?COLUMNS:'Douze critères au maximum.'],
  ['#qbApply,#qbSave',COLUMNS],
  ['#qbCopySql',()=>text('qbCode')||COLUMNS],
  ['#qbForget','Choisissez d’abord un modèle.'],
  ['#qbOrder','Choisissez d’abord la colonne de tri.'],
  ['.qb-rule input','Cette comparaison ne demande pas de valeur.'],
  ['#sv-present','Ajoutez d’abord un widget.'],
  ['#Supervision button',named({'Nouveau tableau':'Huit tableaux au maximum.',Dupliquer:'Huit tableaux au maximum.',Supprimer:'Gardez au moins un tableau.','Ajouter un widget':'Quarante widgets au maximum.'})],
  ['.pr-shell button',named({'Ajouter une diapo':'Quarante diapos au maximum.','Dupliquer la diapo':'La présentation a atteint sa taille maximale.',
   'Répartir les widgets':'Cette diapo ne contient aucun widget.','Composer automatiquement':'Aucun widget disponible.',Enregistrer:'Aucune modification à enregistrer.',
   Exporter:'L’export n’est pas disponible ici.','Premier plan':'Ce widget est déjà au premier plan.','Arrière-plan':'Ce widget est déjà à l’arrière-plan.'})],
  // Annuaire. Ces boutons sont écrits par Rust.
  ['#Annuaire [data-op=branch],#Annuaire [data-op=find],#Annuaire [data-op=list],#Annuaire [data-op^=ldap]','Cette unité ne figure plus dans le dernier relevé. Relisez son parent.'],
  ['#Annuaire [data-op=saveSearch]','Seule la liste d’une unité peut être mémorisée.'],
  ['#Annuaire [data-op=saveList]','Aucun résultat à enregistrer.'],
  ['#Annuaire [data-op=focus]','Aucun de ces objets ne correspond à une fiche WAPT.'],
  ['#Annuaire [data-op=focusObservations]','Aucun poste identifié avec certitude.'],
  ['#Annuaire [data-op=prefillUser]','Aucun poste du parc ne signale ce compte.'],
  ['#Annuaire [data-op=prepareUserMove],#Annuaire [data-op=prepareGroupMove]','Dépliez d’abord l’unité de destination dans l’arborescence.'],
  ['#Annuaire [data-op=adUnitCompare]','Dépliez d’abord une autre unité dans l’arborescence.'],
  ['#Annuaire [data-op=prepareGroupDelete]',b=>clean(b.nextElementSibling?.textContent)],
  ['#Annuaire [data-op=deskProcedureBefore],#Annuaire [data-op=deskProcedureAfter]','Ce constat n’est pas attendu à cette étape du suivi.'],
  ['#Annuaire [data-op=deskProcedureStep]','Ce suivi est clôturé.'],
  ['#Annuaire [data-op=deskProcedureFinish]','Cochez d’abord toutes les étapes après vérification.'],
  ['#Annuaire [data-op=deskWidgetRefreshAll],#Annuaire [data-op=deskProbeRunAll]','Aucun relevé expiré.'],
  // Comptes, connexion et réglages.
  ['#windowsProfile','La session Windows est déjà utilisée.'],
  ['[id^=accessFor-],[id^=accessApply-]',()=>accounts.length?'Ce compte est déjà utilisé.':'Aucun profil enregistré. Créez d’abord un profil.'],
  ['#accessUse','Ce compte est déjà utilisé.'],
  ['#accessSubmit','Ces tâches utilisent un profil dédié. Mémorisez ce compte pour le remplacer.'],
  ['#personalCheck,#personalClear','Choisissez d’abord un certificat public.'],
  ['#wxFeatures button',named({Appliquer:'Aucun changement à appliquer.'})],
  ['#Reglages input[name=widgets]','Connectez-vous d’abord à WAPT pour transférer les widgets.'],
  // Horaires.
  ['#hrsCreate',()=>text('hrsExplain')],
  ['#hrsAdd','Douze plages au maximum.'],
  ['#hrsEditor .hrsTime button','Gardez au moins une plage.'],
  // Noms communs à plusieurs écrans.
  ['button',b=>[[/^(?:page )?précédente?$/i,'Vous êtes sur la première page.'],[/^(?:page )?suivante?$/i,'Vous êtes sur la dernière page.'],
   [/^(?:monter|reculer|widget précédent)(?: |$)/i,'Déjà en première position.'],[/^(?:descendre|avancer|widget suivant)(?: |$)/i,'Déjà en dernière position.'],
   [/^annuler$/i,'Aucune modification à annuler.'],[/^rétablir$/i,'Aucune modification à rétablir.']].find(([name])=>name.test(label(b)))?.[1]]
 ];
 function reason(b){
  const said=clean(b.dataset.why);
  if(said)return said;
  for(const [selector,cause] of why)if(b.matches(selector)){
   const found=typeof cause==='function'?cause(b):cause;
   if(found)return found
  }
  return ''
 }
 const greyed='button:disabled,input:disabled,select:disabled';
 const tip=el('div','wx-tip');
 tip.setAttribute('popover','manual');tip.setAttribute('aria-hidden','true');document.body.append(tip);
 function tell(message,near=null){
  // Une fenêtre recouvre la barre du bas. L’aide reste alors près du bouton.
  hint.textContent=message;hint.hidden=!message;
  if(tip.matches(':popover-open'))tip.hidePopover();
  if(!message||!near)return;
  tip.textContent=message;tip.showPopover();
  const spot=near.getBoundingClientRect(),size=tip.getBoundingClientRect();
  tip.style.left=Math.max(8,Math.min(spot.left,innerWidth-size.width-8))+'px';
  tip.style.top=(spot.top>size.height+14?spot.top-size.height-8:spot.bottom+8)+'px'
 }
 let hovered=null;
 function leave(){
  if(!hovered)return;
  const {node,title,said}=hovered;hovered=null;
  // La vue a pu changer l’infobulle entre-temps. Ne reprendre que la nôtre.
  if(node.title===said){if(title===null)node.removeAttribute('title');else node.setAttribute('title',title)}
  if(!proxy)tell('')
 }
 document.addEventListener('pointermove',e=>{
  // Le libellé d’une case grisée compte aussi. Il est plus large que la case.
  const line=e.target.closest?.('label'),node=e.target.closest?.(greyed)||(line?.control?.matches(greyed)?line:null);
  const cause=node===line?line?.control:node;
  if(node===hovered?.node&&(!node||reason(cause)===hovered.said))return;
  leave();
  const said=node&&can('hints')?reason(cause):'';
  if(!said)return;
  hovered={node,title:node.getAttribute('title'),said};node.title=said;tell(said)
 },{passive:true});
 document.documentElement.addEventListener('pointerleave',leave);

 // Tab saute un bouton grisé. Un repère temporaire prend sa place le temps de
 // lire l’explication, puis disparaît. L’ordre des autres contrôles ne change pas.
 const stops='a[href],button,input,select,textarea,summary,[tabindex],[contenteditable]';
 const seen=n=>n.checkVisibility({visibilityProperty:true})&&!n.closest('[inert]');
 const scrolls=n=>(n.scrollHeight>n.clientHeight+1||n.scrollWidth>n.clientWidth+1)&&
  /auto|scroll/.test(getComputedStyle(n).overflow)&&!n.querySelector(stops)&&seen(n);
 const closed=n=>n.hidden||n.inert||n.tagName==='DIALOG'&&!n.open;
 let proxy=null,owner=null;
 function blocked(from,back){
  const root=from.closest('dialog[open]')||document.body;
  const walk=document.createTreeWalker(root,NodeFilter.SHOW_ELEMENT,n=>closed(n)?NodeFilter.FILTER_REJECT:NodeFilter.FILTER_ACCEPT);
  walk.currentNode=from;
  while(back?walk.previousNode():walk.nextNode()){
   const n=walk.currentNode;
   if(n===owner&&from===proxy||n===root)continue;
   if(!n.matches(stops)){if(scrolls(n))return null;continue}
   if(n.matches(':disabled')){if(n.matches(greyed)&&reason(n)&&seen(n))return n;continue}
   if(n.tabIndex>=0&&seen(n))return null
  }
  return null
 }
 function explain(b){
  const mark=el('span','wx-why'),message=reason(b);
  proxy=mark;owner=b;mark.tabIndex=0;
  mark.setAttribute('role','button');mark.setAttribute('aria-disabled','true');mark.setAttribute('aria-description',message);
  mark.setAttribute('aria-label',label(b));
  mark.addEventListener('focusout',()=>{
   if(proxy===mark){proxy=owner=null;tell('')}
   queueMicrotask(()=>mark.remove())
  });
  mark.addEventListener('keydown',e=>{
   if(!['Enter',' '].includes(e.key))return;
   e.preventDefault();e.stopPropagation();
   // Le bouton a pu se débloquer pendant la lecture. Il ne part jamais tout seul.
   if(!b.disabled)b.focus()
  });
  b.after(mark);mark.focus();tell(message,b)
 }
 document.addEventListener('keydown',e=>{
  if(e.key!=='Tab'||e.defaultPrevented||e.ctrlKey||e.altKey||e.metaKey||!can('hints'))return;
  const from=document.activeElement;
  if(!from||from===document.body)return;
  const target=blocked(from,e.shiftKey);
  if(target){e.preventDefault();explain(target)}
 });

 // Écran vide : la cause, puis les boutons utiles. Un nœud déjà prêt se glisse tel quel.
 window.wxVide=({title,text:body='',actions=[],image='inventory',note=''})=>{
  const card=el('div','wx-vide'),buttons=el('div','actions');
  card.append(icon(image),el('h2','',title));
  if(body)card.append(el('p','',body));
  for(const item of actions){
   if(!item)continue;
   if(item instanceof Node){buttons.append(item);continue}
   const b=button(item.label,item.image,item.main?'gradient':'outline',()=>{if(!locked())item.run()});
   // Le réglage d’une page masque aussi les raccourcis qui y mènent.
   b.type='button';if(item.view)b.dataset.view=item.view;
   buttons.append(b)
  }
  if(buttons.childElementCount)card.append(buttons);
  if(note)card.append(el('small','',note));
  return card
 };
 Object.assign(window.wxVide,{
  load:()=>({label:'Charger le parc',image:'rotate',main:true,run:()=>window.wxSource?.hosts(()=>{},true)}),
  demo:()=>({label:'Essayer la démonstration',image:'play',view:'Supervision',run(){show('Supervision');window.wxSupervision?.demo?.()}}),
  // Aucun relevé : rien n’a été lu. Ne jamais l’écrire « zéro poste ».
  absent(text,...actions){
   const card=window.wxVide({title:'Aucun relevé chargé pour l’instant',text,actions,note:'La démonstration utilise des postes fictifs et ne modifie rien.'});
   card.lastElementChild.dataset.view='Supervision';
   // Sans serveur, un relevé gardé sur ce PC se propose ici.
   card.dataset.absent='';return card
  },
  // Relevé lu, sans poste. La cause n’est pas connue : proposer une vérification.
  none:()=>({title:'Relevé chargé, aucun poste visible',image:'fleet',
   text:'Le serveur WAPT a répondu sans aucun poste pour ce compte. Vérifiez le compte utilisé et les postes attendus.',
   actions:[{label:'Vérifier le compte',image:'user',main:true,run:()=>$('apiOpen').click()},{label:'Actualiser',image:'rotate',run:()=>window.wxSource?.hosts(()=>{},true)}]}),
  // Une carte inchangée reste en place. La refaire enlèverait le focus posé sur son bouton.
  into(holder,card){
   const key=card?[card.title,card.text,...card.actions.filter(Boolean).map(a=>a.label||a.textContent)].join('\n'):'';
   if((holder.dataset.vide||'')===key)return;
   const held=holder.contains(document.activeElement)?document.activeElement.textContent:'';
   holder.dataset.vide=key;holder.replaceChildren(...card?[window.wxVide(card)]:[]);
   if(held)[...holder.querySelectorAll('button')].find(b=>b.textContent===held)?.focus({preventScroll:true})
  }
 });

 document.head.append(el('style','',`
 #statusWork{flex:none;font-variant-numeric:tabular-nums;white-space:nowrap}
 #statusHint{position:absolute;inset:0;padding:6px var(--pad);display:flex;align-items:center;background:var(--surface);color:var(--ink);overflow:hidden;pointer-events:none}
 .wx-sr,.wx-why{position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%);white-space:nowrap}
 :disabled:has(+.wx-why:focus){outline:3px solid var(--wx-accent);outline-offset:3px;opacity:.75}
 .wx-tip{position:fixed;inset:auto;margin:0;max-width:min(340px,calc(100vw - 16px));padding:8px 11px;border:1px solid var(--line);border-radius:9px;
  background:var(--wx-raised);color:var(--ink);box-shadow:var(--wx-popup-shadow);font-size:12.5px;line-height:1.45}
 .wx-facts{display:grid;gap:10px}
 .wx-fact{border:1px solid var(--line);border-left:4px solid var(--wx-accent);border-radius:9px;padding:10px 13px;background:var(--wx-soft)}
 .wx-fact[data-fact=spares]{border-left-color:var(--wx-axis)}
 .wx-fact h3{font-size:13px}
 .wx-fact ul{margin:5px 0 0;padding-left:17px;display:grid;gap:3px;font-size:13px;line-height:1.45;color:var(--ink)}
 .wx-changes{width:100%;font-size:13px}
 .wx-changes :is(th,td){vertical-align:top;text-align:left;white-space:pre-line;overflow-wrap:anywhere}
 .wx-changes tbody th{font-weight:600;overflow-wrap:break-word}
 .wx-changes td{min-width:76px}
 .wx-changes td:last-child{font-weight:650}
 .wx-who{margin:0;font-size:12.5px;color:var(--secondary)}
 .wx-delay{font-variant-numeric:tabular-nums;margin-right:auto;align-self:center}
 /* Dans une petite fenêtre, la question défile. Le délai et les boutons restent sous les yeux, sans cacher le champ actif. */
 dialog:has(.wx-delay) :is(input,summary){scroll-margin-bottom:64px}
 dialog :is(.actions,.between,.pa-dialog-controls):has(.wx-delay){position:sticky;bottom:0;z-index:1;margin-block:-10px -12px;padding-block:10px 12px;background:var(--surface)}
 .wx-delay[data-soon=true]{color:var(--wx-warn);font-weight:650}
 .wx-vide{display:flex;flex-direction:column;align-items:center;gap:11px;text-align:center;padding:clamp(18px,5vh,46px) 20px}
 .wx-vide>svg{width:38px;height:38px;color:var(--wx-accent)}
 .wx-vide h2{color:var(--ink)}
 .wx-vide p{max-width:54ch;font-size:13px}
 .wx-vide .actions{justify-content:center}
 `));
 window.wxMessages={sent,heard,shape,verdict,approved,ask,late,facts,limit,reason,span}
})();
