;(()=>{
 'use strict';
 // La fiche, jamais son nom ou son UUID, est la référence pour ouvrir un
 // diagnostic. Les regroupements ne sont valables que pour ce relevé.
 const labels={all:'UUID à vérifier',missing:'UUID manquant',shared:'UUID partagé',invalid:'UUID invalide'};
 const advice={
  missing:'Contrôlez l’enregistrement de l’agent et la remontée de son UUID dans WAPT.',
  shared:'Comparez les noms DNS et les derniers contacts, puis vérifiez l’identité de chaque agent dans WAPT.',
  invalid:'Vérifiez la valeur de l’identifiant et sa cohérence dans la fiche WAPT.'
 };
 const cache=new WeakMap(),num=n=>n.toLocaleString('fr-FR');
 const key=h=>String(h?.uuid??'').trim().toLowerCase().replace(/^\{(.*)\}$/,'$1').trim();
 function audit(data){
  if(cache.has(data))return cache.get(data);
  const hosts=data.hosts.filter(h=>h&&typeof h==='object'&&!Array.isArray(h));
  const result={all:[],missing:[],shared:[],invalid:[],reasons:new Map(),groups:new Map()};
  // Les réponses natives portent le verdict du lecteur. Sur un relevé plus
  // ancien, reconstituer les groupes sans accepter une cible supplémentaire.
  const native=typeof data.warningWithoutUuid==='string'||hosts.some(h=>h.uuidIssue);
  const counts=new Map();
  if(!native)for(const h of hosts){const id=key(h);counts.set(id,(counts.get(id)||0)+1)}
  for(const h of hosts){
   const id=key(h),raw=String(h.uuid??'').trim();
   const issue=native?h.uuidIssue:
    h.uuid!=null&&typeof h.uuid!=='string'?'invalid':
    !id||id==='00000000-0000-0000-0000-000000000000'||id==='00000000000000000000000000000000'?'missing':
    counts.get(id)>1?'shared':
    id==='ffffffff-ffff-ffff-ffff-ffffffffffff'||Array.from(raw).length>255||!/^[\p{L}\p{N}_.:-]+$/u.test(raw)||!/[\p{L}\p{N}]/u.test(raw)?'invalid':'';
   if(!Object.hasOwn(advice,issue))continue;
   result.reasons.set(h,issue);result[issue].push(h);result.all.push(h);
   if(issue==='shared'&&!result.groups.has(id))result.groups.set(id,result.groups.size+1)
  }
  cache.set(data,result);return result
 }
 function banner(out,data,view,current=''){
  out.replaceChildren();
  const report=audit(data),n=report.all.length;
  const text=String((n?data.warningWithoutUuid:null)??data.warning??'').trim();
  out.hidden=!text&&!n;
  if(text)out.append(document.createTextNode(text));
  if(!n)return;
  const bar=el('div','uuid-alert'),multiple=n>1;
  const choose=(reason,title)=>{
   const b=el('button','link',title);
   b.type='button';b.dataset.uuidFilter=reason;
   b.title=reason==='all'?'Afficher uniquement les fiches concernées dans Postes':advice[reason];
   if(view==='postes')b.setAttribute('aria-pressed',String(current===reason));
   b.disabled=window.wxFeatures?.can('Postes')===false;
   b.onclick=()=>{
    if(locked())return;
    if(!window.wxPostes?.focusUuid?.(data,reason))window.wxNotice?.('Le relevé a changé. Consultez le dernier contrôle dans Postes.','warn')
   };
   bar.append(b)
  };
  choose('all','Voir '+(multiple?'les '+num(n)+' fiches':'la fiche')+' avec UUID à vérifier');
  if(view==='postes'){
   for(const issue of Object.keys(advice))if(report[issue].length)choose(issue,labels[issue]+' · '+num(report[issue].length));
  }else{
   const counts=Object.keys(advice).filter(k=>report[k].length).map(k=>{
    const amount=report[k].length;
    return num(amount)+' '+labels[k].slice(5)+(amount>1?'s':'')
   });
   bar.append(el('span','',counts.join(' · ')))
  }
  out.append(bar);
  if(view==='postes'&&current){
   const help=Object.keys(advice).filter(k=>report[k].length&&(current==='all'||current===k)).map(k=>advice[k]);
   out.append(el('small','uuid-help',help.join(' ')+' Actualisez le parc après correction. Les détails par UUID restent bloqués sur ces fiches.'))
  }
 }
 function describe(report,h){
  const reason=report.reasons.get(h);
  return reason?labels[reason]+(reason==='shared'&&report.groups.size>1?' · groupe '+report.groups.get(key(h)):''):''
 }
 // Suivre des fiches d’un relevé au suivant. Une identité absente, invalide ou partagée,
 // avant comme après, viserait peut-être un autre poste : elle ne se suit pas.
 const named=h=>String(h?.name||h?.fqdn||'').trim();
 function trace(data,hosts){
  const {reasons}=audit(data);
  return hosts.map(h=>({id:key(h),name:named(h),site:String(h.businessSite??h.site??'').trim(),reason:reasons.get(h)||''}))
 }
 function follow(traces,data){
  const {reasons}=audit(data),known=new Map(traces.map(t=>[t.id,[]])),short=s=>s.toLowerCase().split('.')[0],names=new Set();
  for(const h of data.hosts)if(h&&typeof h==='object'){known.get(key(h))?.push(h);names.add(short(named(h)))}
  return traces.map(t=>{
   const now=t.reason==='missing'||t.reason==='invalid'?[]:known.get(t.id),name=named(now[0]);
   const twice=t.reason==='shared'||now.length>1||reasons.get(now[0])==='shared',unsafe=t.reason||reasons.get(now[0]);
   // Un même identifiant sous un autre nom peut désigner un clone, et l’inverse un agent réinstallé.
   const state=twice?'shared':unsafe||!t.name||now.length&&!name?'unsafe':now.length&&short(name)===short(t.name)?'found':now.length||names.has(short(t.name))?'changed':'gone';
   return {...t,state,now,host:twice||unsafe||!now.length?null:now[0]}
  })
 }
 window.wxUuid={audit,banner,describe,labels,trace,follow,key};
 document.head.append(el('style','',[
  '.uuid-alert{display:flex;flex-wrap:wrap;align-items:center;gap:3px 12px;max-width:100%;font-size:12px}',
  '.uuid-alert button.link{min-height:26px;padding:2px 6px;white-space:normal;font-size:12px;text-align:left}',
  '.uuid-alert button.link[aria-pressed=true]{background:var(--wx-soft,#eff6ff);box-shadow:inset 0 0 0 1px currentColor}',
  '.uuid-help{display:block;font-size:12px;line-height:1.5;margin-top:3px;white-space:normal}',
  '#machines .pc-uuid-issue{font-weight:600;color:var(--wx-warn,#90530c)}#machines .pc-uuid-issue small{display:block;max-width:26em;font-weight:400;white-space:normal;overflow-wrap:anywhere;color:var(--ink)}'
 ].join('\n')))
})();
;(()=>{
 'use strict';
 if(window.wxSource)return;
 let connection=null,sso=false,nativeAction=null;
 window.wxAdmin={
  targets:()=>window.wxGetSelection?.()||[],
  call(op,params={},done,onerror){
   if(locked()){onerror?.('Une opération est déjà en cours.');return false}
   nativeAction={op,done,onerror};
   if(send('Admin',{op,...params})){
    if(dlg.open){$('tlsSettings').inert=true;$('logPane').inert=true;}
    return true
   }
   nativeAction=null;onerror?.('Commande indisponible.');return false
  },
  result(response){
   const q=nativeAction;nativeAction=null;
   $('tlsSettings').inert=false;$('logPane').inert=false;
   if(!q)return;
   if(response.closed){interrupted(response);if(response.ok)notice('Session fermée. Vérifiez le résultat de votre dernière action.','warn')}
   if(!response.ok){
    const reason=response.error||'Opération impossible.';
    notice(reason,'error');q.onerror?.(reason,response.effect);return
   }
   const d=response.data||{};
   // Un fichier ignoré à la lecture d’un support n’est pas un envoi incomplet.
   const doubt=d.failed||d.unknown||d.confirmed===false||q.op==='DeployConfirm'&&d.skipped;
   notice(d.message||'Opération terminée.',doubt?'warn':'ok');q.done?.(d)
  }
 };
 let info=null,snapshot=null,afterLogin=null,local='',serial=0,auto=0,probed=false;
 let reportDirectory=false,reportsDue=false;
 let hostType='host',hostRows=[],hostAsk=0,initDone=false,readyToProbe=false,firstVisit=true;
 const dlg=$('apiDialog'),quick=$('searchBox');
 const emit=(event,detail)=>window.dispatchEvent(new CustomEvent(event,{detail}));
 const clean=x=>String(x??'').trim();
 const lower=x=>clean(x).toLowerCase();
 const byName=()=>snapshot?.hosts||[];
 const name=h=>clean(h.name)||clean(h.fqdn);
 const asTime=s=>{if(!s)return 'Non communiqué';const d=new Date(s);return isNaN(+d)?String(s):d.toLocaleString('fr-FR')};
 const count=d=>(d.groups||d.rows||d.packages||d.values||d.hosts||d.reports||d.relationUsers||[]).length;
 function pingHistory(q,status,data={},error=''){
  if(!q||q.op==='probe'||q.op==='kept')return;
  emit('wxQuery',{op:q.op==='connect'?'hosts':q.op,arg:q.arg,id:q.id,status,time:q.time,error,cause:clean(data.cause),
    count:count(data),ms:Math.round((q.end||performance.now())-q.start)})
 }
 const waits={server:'Lecture du serveur…',probe:'Détection du serveur…',connect:'Connexion au serveur WAPT…',kept:'Ouverture du relevé gardé sur ce PC…',hosts:'Lecture des postes…',agentUsers:'Lecture du relevé WMI conservé par le serveur WAPT…',equipment:'Lecture des inventaires matériels WMI et DMI…',inventory:'Lecture du dernier inventaire WAPT…',reports:'Lecture des rapports disponibles…',tasks:'Lecture de la file active…',tracking:'Lecture des journaux de déploiement…',host:'Paquets du poste…',software:'Logiciels du poste…',updates:'Mises à jour du poste…',catalog:'Chargement du dépôt…',package:'Lecture des installations…',report:'Lecture du rapport…'};
 // Plusieurs lectures se chevauchent. La même demande n’interroge le serveur qu’une
 // fois et sert tous ceux qui l’attendent.
 const running=new Map();
 function request(op,arg,done,params={},automatic=false){
  if(locked())return false;
  if(op==='reports')reportsDue=false;
  // Le mot de passe d’une connexion n’entre dans aucune clé.
  const key=lanes.wapt.includes(op)?JSON.stringify([op,clean(arg),params]):op,same=running.get(key);
  if(same&&reads.has(same.rid)&&!reads.get(same.rid).stopping){
   if(done)same.done.push(done);
   // Une demande à la main remplace la lecture discrète déjà partie.
   if(!automatic){
    if(same.quiet)notice(waits[op],'busy');
    same.quiet=false;if(op==='hosts')same.known=works()
   }
   pingHistory(same,'running');return true
  }
  const q={op,arg:clean(arg),id:++serial,done:done?[done]:[],time:new Date().toLocaleTimeString('fr-FR'),start:performance.now(),
   key,page,quiet:automatic&&op==='reports',known:new Set()};
  running.set(key,q);
  const context={q,quiet:q.quiet,prompt:waits[op],drop:()=>forget(q)};
  if(!send('Api',{op,arg:q.arg,...params},context)){running.delete(key);return false}
  q.rid=context.rid;
  // Après l’envoi, pour qu’aucune page ne prenne cette lecture pour une actualisation automatique.
  if(op==='hosts'&&!automatic)q.known=works();
  // Les faux natifs peuvent répondre pendant l’envoi. Rien ne tourne alors plus.
  if(running.get(key)===q)pingHistory(q,'running');
  if(dlg.open)formState();
  return true
 }
 function forget(q){
  if(running.get(q.key)===q)running.delete(q.key);
  pingHistory(q,'cancel',{},'Session modifiée pendant la lecture.')
 }
 // Un relevé arrive en deux temps. Rust le garde prêt et l’ancien reste valable partout.
 // Il s’affiche dès que rien ne dépend plus de l’ancien.
 let staged=null,stagedTimer=0,touched=0;
 for(const event of ['keydown','pointerdown','input','wheel'])
  document.addEventListener(event,()=>{touched=performance.now()},{capture:true,passive:true});
 // Chaque page qui a un travail en cours répond à wxAutoRefresh. Son empreinte change
 // avec ce travail et distingue celui d’avant la demande de celui commencé depuis.
 function working(ready){
  const found=[];
  const detail={ready,get reason(){return found.at(-1)?.reason},set reason(reason){found.push({reason,mark:''})},
   set mark(mark){if(found.length)found.at(-1).mark=String(mark??'')}};
  if(!window.dispatchEvent(new CustomEvent('wxAutoRefresh',{cancelable:true,detail}))&&!found.length)found.push({reason:'Un travail est en cours.',mark:''});
  return found
 }
 const signature=w=>w.reason+'\n'+w.mark,works=()=>new Set(working(true).map(signature));
 // Rien ne passe outre ces attentes, même Afficher. Une confirmation garde son relevé,
 // et une lecture liée à la révision serait perdue.
 function obstacle(){
  if(document.querySelector('dialog[open]'))return 'Une fenêtre attend votre réponse.';
  if($('wxMenu')?.hidden===false)return 'Un menu est ouvert.';
  if(locked())return 'Une opération est en cours.';
  // Le serveur, le dépôt et la liste des rapports ne dépendent d’aucun relevé.
  const read=[...reads.values()].find(r=>r.lane==='annuaire'||r.lane==='wapt'&&!['hosts','server','catalog','reports'].includes(r.op)||['DirectoryCard','LiveHardware'].includes(r.action));
  return read?'Lecture en cours · '+read.label+'.':null
 }
 const stagedState=()=>staged&&{count:staged.count,stamp:staged.stamp,reason:staged.reason};
 function settle(now){
  clearTimeout(stagedTimer);
  if(!staged)return;
  // Sans autre raison, laisser finir un glissement, un clic ou une frappe avant de
  // changer ce que le technicien a sous la main.
  const moving=!now&&(!!document.querySelector(':active')||touched>staged.q.start&&performance.now()-touched<700);
  const reason=obstacle()??working(true).find(w=>!staged.q.known.has(signature(w)))?.reason??(moving?'':undefined);
  if(reason===undefined){install();return}
  if(reason!==staged.reason){
   staged.reason=reason;emit('wxStaged',stagedState());
   // Sans barre d’état, le pied de page porte le bouton. Avec elle, l’invite de la lecture finie se retire.
   if(reason&&window.wxBar?.shown?.()!==true)notice('Nouveau relevé prêt. '+reason,'info',{label:'Afficher',run:reveal,ready:()=>!!staged});
   else if(reason&&$('footer').dataset.kind==='busy'&&$('status').textContent.startsWith('Lecture des postes'))notice()
  }
  stagedTimer=setTimeout(settle,400)
 }
 function install(){
  const {rid,q}=staged,at=document.activeElement;
  // Le champ en cours de saisie garde sa place et sa sélection.
  const caret=at?.matches?.('input[type=search],input[type=text],input:not([type]),textarea')?[at.selectionStart,at.selectionEnd]:null;
  const back=()=>{
   if(!at?.isConnected||at===document.body||document.activeElement!==document.body||document.querySelector('dialog[open]'))return;
   at.focus({preventScroll:true});if(caret)at.setSelectionRange(...caret)
  };
  discard();
  if(!send('Api',{op:'apply',staged:rid},{q,applying:true,back,prompt:'Affichage du nouveau relevé…'}))release(q,'Relevé préparé perdu.')
 }
 function release(q,reason){pingHistory(q,'cancel',{},reason)}
 function discard(){
  if(!staged)return;
  clearTimeout(stagedTimer);staged=null;emit('wxStaged',null)
 }
 function stage(q,asked,data){
  q.end=performance.now();
  // Rust ne garde que le dernier relevé. Il sert aussi ceux qui attendaient le précédent.
  if(staged){q.done.unshift(...staged.q.done);release(staged.q,'Remplacé par un relevé plus récent.')}
  staged={rid:asked.rid,q,count:Number.isFinite(data.count)?data.count:null,stamp:clean(data.stamp),reason:''};
  settle()
 }
 // Le travail visible au clic peut être remplacé. Une fenêtre ou une lecture garde la priorité.
 function reveal(){
  if(!staged)return false;
  staged.q.known=works();settle(true);
  if(staged)notice('Le nouveau relevé s’affichera ensuite. '+staged.reason,'warn');
  return true
 }
 window.addEventListener('wxReads',()=>{if(staged){clearTimeout(stagedTimer);stagedTimer=setTimeout(settle,0)}});
 function connectionInfo(data){
  connection=data||null;
  if(!connection)return;
  $('tlsServer').value=connection.server||'';
  $('tlsCert').value=connection.certificate||'';
  setPersonal(connection.personal||'',connection.personalRemote);
  sso=!!connection.windowsUser;
  $('apiSource').title=connection.certificate||'';
  set('apiSource',[connection.source||'Profil WAPTEXT',authority(connection),connection.personalRemote?'Signature sur partage':connection.personal?'Signature configurée':''].filter(Boolean).join('  ·  '))
 }
 function problem(message,quiet){
  set('apiMsg',message);$('apiMsg').dataset.kind='error';
  if(!quiet)$('apiMsg').scrollIntoView({block:'nearest'})
 }
 function formState(){
  const busy=connecting(),on=online();$('logPane').inert=busy;
  $('apiMsg').dataset.kind='';
  hide('apiFields',on||!info?.server);hide('apiLogout',!on||busy);
  hide('tlsSettings',on||!connection);$('tlsSettings').inert=busy;
  hide('apiModeBar',!connection?.windowsUser||on||!info?.server||$('tlsSettings').open);$('apiModeBar').inert=busy;
  $('apiSso').setAttribute('aria-pressed',String(sso));$('apiManual').setAttribute('aria-pressed',String(!sso));
  $('apiUser').readOnly=sso;hide('apiSecret',sso);
  set('apiUserLabel',sso?'Session Windows · Kerberos':'Compte WAPT');
  if(sso)$('apiUser').value=connection.windowsUser;
  hide('apiForget',busy||!info?.savedUser);
  hide('apiSubmit',busy||on||!!connection&&$('tlsSettings').open);
  hide('apiSaved',busy||on||sso||!info?.savedUser||$('tlsSettings').open);
  hide('apiCancel',!busy);
  hide('apiFields',on||!info?.server||$('tlsSettings').open);
  $('apiFields').inert=busy||$('tlsSettings').open;$('closeApi').disabled=busy;
  set('apiTitle',on?'Session WAPT':'Connexion WAPT');
  set('apiServer',info?.server||connection?.server||'Aucun serveur détecté');
  set('apiSubmit',info?.server?'Se connecter':'Détecter le serveur');
  set('apiMsg',busy?'Lecture en cours…':on?'Compte actif · '+snapshot.user+'  ·  '+snapshot.hosts.length+' postes'+authBadge():sso?'WAPTEXT utilise votre session Windows et le ticket Kerberos. Aucun mot de passe à saisir.':info?.savedUser?'Compte mémorisé · '+info.savedUser+'. Ajoutez le code temporaire si nécessaire.':'Utilisez les identifiants de votre compte WAPT. Le code temporaire reste en mémoire pour cette connexion uniquement.');
  steps()
 }
 // Connexion en trois étapes. Rust donne la cause d’un refus. La page l’explique
 // et propose un geste. Rien ne repart sans un clic, même après une attente.
 let refusal=null,found=null,panel=null,back=0,testing='',ticker=0;
 // Relevé gardé après une coupure, et vrai si sa session est perdue.
 let stale=null,lost=false;
 const tests=new Map(),pauses=new Map();
 const online=()=>!!snapshot&&!lost;
 // Une ouverture occupe la fenêtre. Une simple lecture WAPT ne la bloque pas.
 const connecting=()=>pending==='Api';
 const current=()=>info?.server||connection?.server||'';
 // Réglages ouverts : le test et l’attente portent sur l’adresse saisie.
 const editing=()=>!!connection&&!online()&&$('tlsSettings').open;
 const active=()=>editing()?typed():current();
 // Horloge continue : changer l’heure de Windows n’allonge pas l’attente.
 const left=server=>Math.max(0,Math.ceil(((pauses.get(server)||0)-performance.now())/1000));
 const keyOf=(server,certificate)=>server+'\n'+(certificate||'');
 const can=id=>window.wxFeatures?.can(id)!==false;
 // Étape à revoir, explication, gestes proposés dans l’ordre.
 const causes={
  otp:[3,'Ce compte demande un code temporaire. Saisissez-le avec le mot de passe.','code'],
  password:[3,'Vérifiez l’identifiant, le mot de passe et le code. Plusieurs refus peuvent verrouiller le compte.','password'],
  kerberos:[2,'La session Windows n’a pas été acceptée. Vérifiez le VPN, le domaine et le nom complet du serveur. Le mot de passe reste un autre choix.','manual test'],
  denied:[3,'Le serveur répond, mais refuse ce compte ou ses droits. Utilisez un compte autorisé dans WAPT.','account'],
  limited:[3,'Le serveur reçoit trop de demandes.',''],
  tls:[1,'Le certificat du serveur est refusé. Vérifiez le fichier CA et l’adresse.','ca address'],
  ca:[1,'Le fichier CA de ce réglage est inaccessible ou non valide. Choisissez de nouveau le certificat public.','ca found'],
  dns:[1,'Windows ne trouve pas ce nom. Vérifiez l’adresse, le VPN et le DNS.','address test'],
  timeout:[1,'Le serveur n’a pas répondu à temps. Vérifiez le VPN et le pare-feu.','test address'],
  network:[1,'Le serveur est injoignable. Vérifiez le VPN, le pare-feu et l’adresse.','test address'],
  address:[1,'Cette adresse ne mène pas au service WAPT. Indiquez l’adresse finale du serveur.','address found'],
  server:[1,'Le serveur répond, mais WAPT n’est pas disponible pour le moment.','test logs'],
  session:[3,'Le serveur n’a pas confirmé la session. Aucune session n’est ouverte.','logs'],
  unreadable:[3,'La réponse du serveur est incomplète. Aucune session n’est ouverte.','logs'],
  profile:[1,'Le profil enregistré par WAPTEXT est à vérifier. Contrôlez l’adresse, puis enregistrez-la.','address found'],
  missing:[1,'Choisissez un réglage trouvé sur ce PC ou indiquez l’adresse du serveur.','address found']
 };
 const issues={
  name:['Le certificat ne correspond pas à cette adresse. Indiquez le nom complet prévu par le certificat.','address'],
  date:['Le certificat n’est pas valide à la date de ce PC. Vérifiez l’heure de Windows, puis le certificat du serveur.','test'],
  issuer:['Ce PC ne reconnaît pas l’autorité de ce certificat. Choisissez le fichier CA public du serveur.','ca found']
 };
 const gestures={
  code:['Saisir le code temporaire',()=>{const stored=info?.savedUser;if(sso)mode(false);$(stored&&stored===val('apiUser')?'apiOtp':'apiPass').focus()}],
  password:['Ressaisir le mot de passe',()=>{if(sso)mode(false);$('apiPass').focus()}],
  manual:['Utiliser un mot de passe',()=>mode(false)],
  account:['Utiliser un autre compte',()=>{if(sso)mode(false);$('apiUser').value='';$('apiUser').focus()}],
  ca:['Choisir le fichier CA…',()=>{settings();$('tlsPick').click()}],
  address:['Corriger l’adresse',()=>{settings();$('tlsServer').focus();$('tlsServer').select()}],
  found:['Voir les réglages trouvés',()=>{panel=true;steps();$('cnFound').querySelector('button')?.focus()}],
  test:['Tester la lecture',()=>retry()],
  logs:['Voir le diagnostic',()=>{$('logPane').open=true;$('logRead').focus();logs('LogsRead')}]
 };
 function authority(c){
  return c.certificateImported?'CA réseau importée':c.certificateRemote?'Fichier CA sur un partage':c.certificate?'Fichier CA configuré':'Autorités Windows'
 }
 // Redessiner sans effacer l’erreur affichée.
 function refresh(){
  const error=$('apiMsg').dataset.kind==='error'?$('apiMsg').textContent:'';
  formState();if(error)problem(error,true)
 }
 function settings(open=true){
  if(locked())return;
  back=0;$('tlsSettings').open=open;refresh()
 }
 // Un test ne concerne que le serveur, même quand il échoue comme une connexion.
 const failedStep=()=>refusal?.step||causes[refusal?.cause]?.[0]||0;
 // Un refus reste expliqué tant que son étape existe à l’écran.
 const reason=()=>causes[refusal?.cause]&&!online()&&!connecting()&&(failedStep()===1||info?.server)?causes[refusal.cause]:null;
 // L’action proposée ne doit pas rester sous les boutons du bas.
 function showHelp(){
  const box=$('apiHelp');
  if(!dlg.open||box.hidden)return;
  // Sans serveur enregistré, les réglages trouvés se lisent en premier.
  if(refusal?.cause==='missing'&&!$('cnFound').hidden){$('cnFound').focus({preventScroll:true});dlg.scrollTop=0;return}
  box.focus({preventScroll:true});box.scrollIntoView({block:'nearest'})
 }
 // L’adresse ou le certificat vient de changer. L’ancien refus ne les concerne plus.
 function revised(){
  if(failedStep()===1)refusal=null;
  steps()
 }
 function typed(){
  const server=val('tlsServer');
  return !server||server.includes('://')?server:'https://'+server
 }
 function hold(server,seconds){
  if(!server||!(seconds>0))return;
  pauses.set(server,performance.now()+seconds*1000);
  ticker||=setInterval(()=>{
   for(const s of pauses.keys())if(!left(s))pauses.delete(s);
   if(!pauses.size){clearInterval(ticker);ticker=0}
   gates()
  },1000)
 }
 // Le compte à rebours ouvre les boutons. Il n’envoie rien.
 function gates(){
  const why=reason(),n=left(active())||(why?left(current()):0);
  const text=n?'Nouvel essai possible dans '+window.wxMessages.span(n)+'.':why&&refusal.wait?'L’attente est terminée. Vous pouvez recommencer.':
   why&&refusal.cause==='limited'?'Le serveur n’indique pas de délai. Attendez quelques minutes avant de recommencer.':'';
  set('cnWait',text);hide('cnWait',!text);
  $('apiSubmit').disabled=$('apiSaved').disabled=!!testing||!!info?.server&&left(info.server)>0;
  $('apiTest').disabled=left(current())>0;$('tlsTest').disabled=left(typed())>0;
  for(const b of dlg.querySelectorAll('[data-server]'))b.disabled=left(b.dataset.server)>0;
  hide('apiHelp',online()||connecting()||!n&&!why)
 }
 // Un résultat identique n’est ni redessiné ni relu par un lecteur d’écran.
 function redraw(id,value,build){
  const box=$(id),mark=JSON.stringify(value);
  if(box.wxMark===mark)return;
  box.wxMark=mark;
  const at=box.contains(document.activeElement)?document.activeElement.dataset.at:'';
  box.replaceChildren(...build().filter(Boolean));
  if(at)[...box.querySelectorAll('[data-at]')].find(b=>b.dataset.at===at)?.focus()
 }
 function verdict(server,certificate){
  const key=keyOf(server,certificate),t=tests.get(key);
  if(testing===key)return el('small','cn-test','Test de lecture en cours…');
  if(!t)return null;
  const box=el('div','cn-test '+(t.failed?'is-bad':'is-ok'));
  box.append(el('span','',t.message));
  if(t.certificate)box.append(el('small','',[t.name,'Version '+(t.version||'–'),
   {accepted:'Certificat accepté',refused:'Certificat refusé'}[t.certificate]||'Certificat non reçu',
   t.status?'HTTP '+t.status:'Aucune réponse HTTP',t.ms+' ms'].join(' · ')));
  box.append(el('small','','Dernier test à '+t.time+'.'));
  return box
 }
 // Un clic, un appel. Le résultat reste dans cette page et n’ouvre rien.
 function trial(server,certificate,main){
  if(!server||locked()||left(server))return;
  certificate||='';
  const key=keyOf(server,certificate);
  const finish=d=>{
   const asked=$('apiHelp').contains(document.activeElement);
   testing='';
   tests.set(key,{...d,time:new Date().toLocaleTimeString('fr-FR',{hour:'2-digit',minute:'2-digit'})});
   if(d.retryAfter)hold(server,d.retryAfter);
   if(main&&d.failed&&causes[d.cause]){refusal={cause:d.cause,issue:d.issue,wait:!!d.retryAfter,step:1};steps();showHelp();return}
   // Le serveur répond : une erreur d’adresse ou de certificat n’a plus cours.
   if(main&&!d.failed&&failedStep()===1){refusal=null;formState()}else steps();
   if(asked&&$('apiHelp').hidden)$(editing()?'tlsTest':'apiTest').focus()
  };
  if(window.wxAdmin.call('TestServer',{server,certificate},d=>{
   finish(d);
   // Même réussi, ce test ne doit pas ressembler à une connexion.
   notice(d.message,d.failed?'warn':'info')
  },reason=>finish({failed:true,message:reason}))){testing=key;steps()}
 }
 // Le test du serveur affiché, ou de l’adresse saisie quand les réglages sont ouverts.
 function retry(){
  if(!active()){problem('Indiquez le nom DNS du serveur.');return}
  if(editing())trial(typed(),val('tlsCert'),true);else trial(current(),connection?.certificate,true)
 }
 // Enregistrer un réglage relit le profil. Aucune connexion n’est lancée.
 function adopt(params){
  window.wxAdmin.call('SetupTLS',params,d=>{
   $('apiPass').value='';$('apiOtp').value='';$('apiRemember').checked=false;
   info=null;firstVisit=false;panel=null;connectionInfo(d);$('tlsSettings').open=false;probe(true)
  },problem)
 }
 function card(c,own){
  const box=el('div','cn-card'),row=el('div','actions'),ready=c.ready!==false;
  const kind=el('small','',ready?authority(c):'Fichier CA à choisir');kind.title=c.certificate||'';
  box.append(el('strong','',c.source),el('div','mono',c.server),kind);
  if(c.origin)box.append(el('small','',c.origin));
  if(c.note)box.append(el('small','cn-note',c.note));
  const seen=verdict(c.server,c.certificate)||ready&&can('serverTest')&&el('small','','Pas encore testé.');
  if(seen)box.append(seen);
  if(own)return box;
  if(ready&&can('serverTest')){
   const b=button('Tester la lecture','','outline',()=>trial(c.server,c.certificate));
   b.dataset.server=c.server;b.dataset.at='test '+keyOf(c.server,c.certificate);row.append(b)
  }
  const b=ready?button('Utiliser ce serveur','','outline',()=>adopt({server:c.server,certificate:c.certificate})):
   button('Choisir le fichier CA…','','outline',()=>{$('tlsServer').value=c.server;$('tlsCert').value='';settings();$('tlsPick').click()});
  b.dataset.at='use '+keyOf(c.server,c.certificate);row.append(b);box.append(row);
  return box
 }
 function candidates(){
  const shown=online()?null:found,list=shown?shown.list:[];
  const used=list.find(c=>c.used&&c.server===connection?.server&&c.certificate===(connection.certificate||''));
  const others=list.filter(c=>c!==used),open=panel??(!connecting()&&!info?.server&&others.length>0);
  set('cnOrigin',used?.origin||'');hide('cnOrigin',!used?.origin);
  hide('cnMore',!shown);hide('cnFound',!shown||!open);$('cnMore').setAttribute('aria-expanded',String(!!open));
  set('cnMore',others.length?'Autres réglages trouvés · '+others.length:'Réglages trouvés sur ce PC');
  const about=shown?.client,missing=about&&about.state!=='found',page=can('ClientWapt');
  hide('cnClient',!missing);
  redraw('cnClient',[missing,about,page],()=>missing?[el('small','',about.text),
   page&&button('Choisir le client…','','link',()=>{dlg.close();show('ClientWapt')})]:[]);
  redraw('cnFound',[used,others,shown?.notes,about,others.map(c=>[tests.get(keyOf(c.server,c.certificate)),testing===keyOf(c.server,c.certificate)]),can('serverTest')],()=>[
   el('small','',others.length?'Utiliser un réglage remplace l’adresse enregistrée par WAPTEXT. Aucune connexion n’est lancée.':
    used?'Aucun autre serveur trouvé sur ce PC.':'Aucun serveur trouvé sur ce PC. Indiquez son adresse dans « Serveur et certificat ».'),
   ...others.map(c=>card(c)),...arr(shown?.notes).map(t=>el('small','cn-note',t)),about?.state==='found'&&el('small','',about.text)])
 }
 function steps(){
  const on=online(),known=!!info?.server,busy=connecting()||!!testing,open=editing();
  const why=reason(),fix=why?failedStep():0;
  const now=on?0:!known||open?1:fix||back||3;
  const words={done:'Fait',now:'En cours',fix:'À vérifier',next:'À faire'};
  for(const n of [1,2,3]){
   const li=$('cnStep'+n),state=on?'done':n===fix?'fix':n===now?'now':n<now?'done':'next',b=li.querySelector('.cn-title button');
   li.dataset.state=state;li.querySelector('.cn-title small').textContent=words[state];
   if(n===now)li.setAttribute('aria-current','step');else li.removeAttribute('aria-current');
   b.disabled=on||busy||(n>1?!known:!connection)
  }
  const manual=!on&&known&&!open&&!connection?.windowsUser;
  hide('cnMode',!on&&!manual);set('cnMode',on?sessionMode()||'Compte WAPT':manual?'Compte WAPT avec mot de passe.':'');
  const seal=on?sessionSeal():'';hide('cnCert',!seal);set('cnCert',seal&&seal+'.');
  const server=current(),certificate=connection?.certificate||'';
  hide('apiTest',on||open||!server||!connection);
  redraw('cnTest',[server,certificate,on,open,testing,tests.get(keyOf(server,certificate))],()=>on||open||!server?[]:[verdict(server,certificate)]);
  // L’adresse saisie devient une carte dès qu’elle a été testée.
  const entry=typed(),authorities=val('tlsCert'),tried=entry&&(testing===keyOf(entry,authorities)||tests.has(keyOf(entry,authorities)));
  redraw('cnTyped',[entry,authorities,testing,tests.get(keyOf(entry,authorities))],()=>tried?[card({source:'Adresse saisie',server:entry,certificate:authorities},true)]:[]);
  candidates();
  const [text,wanted]=why?refusal.cause==='tls'&&issues[refusal.issue]||why.slice(1):['',''];
  const usable=wanted.split(' ').filter(id=>id&&(!['ca','address'].includes(id)||connection)&&(id!=='test'||connection&&active()&&can('serverTest'))&&
   (id!=='found'||can('serverList')&&found?.list.some(c=>!c.used)));
  set('cnWhy',text);
  redraw('cnActions',[usable,active()],()=>usable.map(id=>{
   const b=button(id==='address'&&!active()?'Indiquer l’adresse':gestures[id][0],'','outline',()=>{if(!locked())gestures[id][1]()});
   b.dataset.at=id;if(id==='test')b.dataset.server=active();return b
  }));
  gates()
 }
 $('cnStep1').querySelector('button').onclick=()=>{settings();$('tlsServer').focus()};
 $('cnStep2').querySelector('button').onclick=()=>{settings(false);back=2;steps();$(sso?'apiSso':'apiManual').focus()};
 $('cnStep3').querySelector('button').onclick=()=>{settings(false);$(sso?'apiSubmit':info?.savedUser===val('apiUser')?'apiOtp':'apiUser').focus()};
 $('cnStep3').addEventListener('focusin',()=>{if(back){back=0;steps()}});
 $('apiTest').onclick=$('tlsTest').onclick=retry;
 $('tlsServer').addEventListener('input',revised);
 $('cnMore').onclick=()=>{panel=$('cnFound').hidden;steps()};
 // Lecture passive des réponses natives. Le message d’erreur et la session restent
 // traités par result, avant ou après ce relevé.
 bridge?.addEventListener('message',event=>{
  const r=event.data||{};
  if(Array.isArray(r.servers?.list))found=r.servers;
  else if(!['connect','probe'].includes(r.op))return;
  const refused=r.ok===false&&!!r.cause;
  if(refused){refusal={cause:r.cause,issue:r.issue,wait:!!r.retryAfter};hold(current(),r.retryAfter)}
  if(dlg.open){steps();if(refused)showHelp()}
 });
 // Le relevé affiché survit à la session : l’en-tête ne se dit plus connecté.
 window.addEventListener('wxStale',e=>{stale=e.detail||{};lost=stale.open!==true;badge();if(dlg.open&&!locked())refresh()});
 for(const event of ['wxData','wxClear'])window.addEventListener(event,()=>{stale=null;if(lost){lost=false;badge()}});
 window.addEventListener('wxMask',()=>{$('apiPass').value='';$('apiOtp').value=''});
 function mode(isSSO){
  if(locked())return;
  refusal=null;back=0;
  sso=isSSO&&!!connection?.windowsUser;
  $('apiPass').value='';$('apiOtp').value='';$('apiRemember').checked=false;
  $('apiUser').value=sso?connection.windowsUser:(info?.savedUser||connection?.windowsUser||'');
  formState();$(sso?'apiSubmit':'apiUser').focus()
 }
 $('apiSso').onclick=()=>mode(true);
 $('apiManual').onclick=()=>mode(false);
 $('tlsSettings').ontoggle=()=>{
  if(dlg.open&&!locked())refresh()
 };
 $('tlsDiscover').onclick=()=>window.wxAdmin.call('DiscoverTLS',{},d=>{
  $('tlsServer').value=d.server||'';$('tlsCert').value=d.certificate||'';setPersonal(d.personal||'',d.personalRemote);
  $('apiMsg').dataset.kind='';
  set('apiMsg',(d.source||'WAPT')+' · Vérifiez le serveur et le fichier CA avant d’enregistrer.');revised()
 },problem);
 $('tlsPick').onclick=()=>window.wxAdmin.call('Certificate',{},d=>{$('tlsCert').value=d.certificate;revised()},problem);
 $('tlsDefault').onclick=()=>{$('tlsCert').value='';revised()};
 const sessionMode=()=>['kerb','kerberos'].includes(snapshot?.method)?'Kerberos':snapshot?.method?'Compte WAPT':'';
 // Présent, absent ou non communiqué. Seul le moteur le sait.
 const sessionSeal=()=>typeof snapshot?.mtls==='boolean'?'Certificat de session '+(snapshot.mtls?'présent':'absent'):'';
 function authBadge(){
  if(!online())return '';
  return [sessionMode(),sessionSeal(),snapshot.serverVersion?'WAPT '+snapshot.serverVersion:'',snapshot.writable===false?'ACL et WADS en lecture seule':''].filter(Boolean).map(s=>' · '+s).join('')
 }
 function setPersonal(path,remote){
  $('tlsPersonal').value=path;
  $('personalCheck').disabled=!path;$('personalClear').disabled=!path;
  set('personalState',path?(path===connection?.personal?(remote?'Partage réseau · ':'')+'Testez la lecture et la validité du certificat public.':'Testez l’accès à ce fichier public avant d’enregistrer le profil.'):'La connexion Windows fonctionne indépendamment du certificat de signature.')
 }
 $('personalPick').onclick=()=>window.wxAdmin.call('PersonalCertificate',{},d=>setPersonal(d.personal||'',d.personalRemote),problem);
 $('personalClear').onclick=()=>setPersonal('');
 $('personalCheck').onclick=()=>{
  set('personalState','Test du certificat avec votre session Windows…');
  window.wxAdmin.call('CheckPersonal',{personal:val('tlsPersonal')},d=>set('personalState',d.message),reason=>set('personalState',reason))
 };
 function logs(op){
  if(locked())return;
  set('logsHint','Lecture du journal…');
  window.wxAdmin.call(op,{},d=>{
   if(op==='LogsRead'){
    const box=$('logsText');box.value=d.text||'Aucun événement.';hide('logsText',false);
    box.scrollTop=box.scrollHeight;box.scrollIntoView({block:'nearest'});set('logRead','Actualiser');set('logsHint','')
   }else if(op==='LogsExport'){
    set('logsHint','Fichier créé · '+d.path+' — Cliquez sur Dossier pour le retrouver.')
   }else set('logsHint',d.message||'Dossier ouvert.')
  },e=>set('logsHint',e))
 }
 $('logRead').onclick=()=>logs('LogsRead');
 $('logExport').onclick=()=>logs('LogsExport');
 $('logFolder').onclick=()=>logs('LogsFolder');
 dlg.addEventListener('close',()=>{$('logsText').value='';hide('logsText',true);$('logPane').open=false;set('logsHint','');set('logRead','Afficher')});
 $('tlsSave').onclick=()=>{
  if(locked())return;
  const server=typed();
  if(!server){problem('Indiquez le nom DNS du serveur.');return}
  adopt({server,certificate:val('tlsCert'),personal:val('tlsPersonal')})
 };
 function badge(){
  const on=online(),state=on?sessionSeal():'WAPT non connecté';
  $('apiOpen').classList.toggle('is-online',on);
  set('apiBadge',on?'WAPT connecté':'Connexion WAPT');
  set('apiState',state);hide('apiState',!state);
  if(!on)$('apiState').append(el('span','wide',' · lecture locale uniquement'));
  $('apiOpen').setAttribute('aria-label',$('apiBadge').textContent+(state?'. '+$('apiState').textContent:''));
  set('apiAccount',on?snapshot.user+' · '+snapshot.server+authBadge():connection?.windowsUser?'Session Windows ou identifiants du serveur WAPT.':'Identifiants du serveur WAPT.');
  $('apiOpen').title=on?[snapshot.user,snapshot.server,snapshot.stamp].join(' · '):'Gérer la connexion WAPT · Lecture locale uniquement'
 }
 function dialog(){
  formState();if(!dlg.open)dlg.showModal();
  if(!online()&&!connecting()){$('apiUser').value=sso?connection.windowsUser:(info?.savedUser||connection?.windowsUser||'');$(sso&&info?.server?'apiSubmit':info?.savedUser?'apiOtp':'apiUser').focus()}
 }
 function probe(visible=true){
  probed=true;
  if(visible)dialog();
  const sent=request('probe','',data=>{
   info=data;
   if(connection&&data.windowsUser){
    // L’origine et le certificat viennent du profil relu. Le mode choisi reste en place.
    const mode=connection.windowsUser?sso:true;
    connectionInfo({...connection,...data});sso=mode
   }
   if(visible)dialog();
   else if(!connection&&data.savedUser&&firstVisit){
    firstVisit=false;
    login(true,true)
   }else if(!snapshot)notice('Serveur WAPT détecté. Connectez-vous pour charger les postes.')
  });
  if(sent){refusal=null;if(dlg.open)steps()}
 }
 function manage(){
  if(locked())return;
  if(info||online())dialog();else probe(true)
 }
 function login(saved,automatic=false){
  // Un test ou une lecture en cours ne doit pas effacer le mot de passe saisi.
  if(locked())return;
  if(!info?.server){probe(true);return}
  if(left(info.server)){gates();return}
  const fields=sso?{user:connection.windowsUser,server:info.server,sso:true}:{server:info.server,user:saved?info.savedUser:val('apiUser'),password:saved?'':$('apiPass').value,
    otp:automatic?'':val('apiOtp'),saved,remember:!saved&&check('apiRemember')};
  if(!sso&&!saved&&(!fields.user||!fields.password)){set('apiMsg','Saisissez un compte WAPT et son mot de passe.');return}
  $('apiPass').value='';$('apiOtp').value='';
  const remember=saved||fields.remember;
  const stored=info.savedUser;
  try{
   const sent=request('connect','',data=>{
    info={server:data.server,savedUser:sso?stored:remember?data.user:''};
    if(dlg.open)dlg.close();
    const next=afterLogin;afterLogin=null;
    reportsDue=reportDirectory&&window.wxFeatures?.can('reports')!==false;
    if(next)next(data)
   },fields);
   if(sent){refusal=null;back=0;if(dlg.open)steps()}
  }finally{fields.password='';fields.otp=''}
 }
 function clearSession(){
  info=null;afterLogin=null;firstVisit=false;probed=false;
  if(dlg.open)dlg.close();$('apiUser').value='';$('apiPass').value='';$('apiOtp').value='';
  $('apiRemember').checked=false;
  clearFleet()
 }
 // Le relevé et tout ce qui en vient. La fenêtre de connexion ouverte reste en place.
 function clearFleet(){
  dropReads();
  if(staged){const {q}=staged;discard();release(q,'Session fermée.')}
  snapshot=null;reportsDue=false;
  clearInterval(auto);auto=0;$('autoRefresh').value='0';
  if(quick.open)quick.close();$('quickRows').replaceChildren();$('quickInput').value='';
  emit('wxLogout');$('fleetInput').value='';resetFleet();$('raw').value='';scheduleConvert();
  $('target').value='';updateTarget();initialTarget='';initialIP='';
  emit('wxClear');hide('homeLinks',!$('desktopChecks').hidden);targetChanged();badge()
 }
 // Coupure. Rust garde les fiches affichées, datées, et refuse tout envoi qui en part.
 // L’annuaire et les postes ne passent pas par cette session et continuent.
 function suspend(state){
  if(state.open===false&&staged){const {q}=staged;discard();release(q,'Session fermée.')}
  emit('wxStale',state)
 }
 function interrupted(response){
  const state=response?.stale||response?.data?.stale;
  if(state&&snapshot)suspend(state);else clearSession()
 }
 // Compte et serveur du relevé affiché. Un autre compte ne reprend rien de son écran.
 const owner=data=>clean(data?.server)+'\n'+lower(data?.user);
 function result(response,asked){
  if(response.action==='ApiLogout'){
   // Se déconnecter vide aussi l’historique. Une session expirée le garde, pour comprendre.
   clearSession();
   // Fermer un relevé périmé ne ferme aucune session. L’historique dit encore ce qui s’est passé.
   if(asked?.context?.closing){notice(response.ok?'Relevé fermé.':response.error,response.ok?'ok':'error');return}
   window.wxBar?.forget?.();notice(response.ok?'Déconnexion de WAPT.':response.error,response.ok?'ok':'error');return
  }
  const {q,applying,back}=asked.context,stopping=asked.stopping;
  if(!q)return;
  // Ces deux opérations sont exclusives. L’historique dit quand même de quoi il parle.
  asked.label||=q.op==='connect'?'Connexion WAPT':applying?readNames.hosts:'';
  // Un serveur muet peut laisser un relevé gardé sur ce PC. Une autre issue retire l’offre.
  if(q.op==='connect'||q.op==='probe'||q.op==='kept'&&!response.ok)window.wxConserve?.propose(response.kept,q.op==='probe'&&response.data?.server);
  if(running.get(q.key)===q)running.delete(q.key);
  const data=response.data||{},error=response.ok?data.error:(response.error||'Connexion WAPT impossible.');
  // Avec une autre lecture en cours, un message seul ne dirait pas de laquelle il parle.
  const named=text=>!asked.away&&!applying&&asked.label&&(stopping||reads.size)?asked.label+' · '+text:text;
  // Ouvrir une session arrête les lectures de la précédente.
  if(q.op==='connect')dropReads();
  if(data.retryAfter)window.wxCoupure?.hold(data.retryAfter);
  if(error){
   pingHistory(q,stopping?'cancel':'error',{cause:data.cause||response.stale?.cause},error);
   if(q.op==='connect'||q.op==='probe'){
    // Rust n’a plus ce relevé : le profil ou le compte a changé.
    if(snapshot&&response.closed===true&&!response.stale)clearFleet();
    if(q.op==='probe'||!connection||data.closed)info=null;firstVisit=false;
    if(dlg.open){if(q.op==='probe'&&connection)$('tlsSettings').open=true;formState();problem(error)}
    afterLogin=null
   // Une lecture ratée laisse le relevé, la sélection et l’écran en place.
   }else if(response.closed===true||data.closed===true){interrupted(response)}
   else if(q.op==='kept'){if(dlg.open){formState();problem(error)}}
   else if(data.stale&&snapshot)suspend(data.stale);
   else if(q.quiet&&!stopping)return;
   else if(applying){notice('Le nouveau relevé ne s’affiche pas. '+error+' Le précédent reste en place.','error');return}
   notice(named(error),stopping?'warn':'error');return
  }
  if(q.op==='probe'&&snapshot&&response.closed===true)clearFleet();
  if(q.op==='hosts'&&data.ready===true&&!applying){stage(q,asked,data);return}
  if(['connect','hosts','kept'].includes(q.op)){
   if(!Array.isArray(data.hosts)){
    pingHistory(q,'error',{},'La réponse WAPT est incomplète.');notice('La réponse WAPT est incomplète.','error');return
   }
   discard();
   if(snapshot&&owner(snapshot)!==owner(data))clearFleet();
   if(back)queueMicrotask(back);
   snapshot=data;
   if(q.op==='connect'&&reportDirectory&&window.wxFeatures?.can('reports')!==false)emit('wxReportsPending');
   hide('homeLinks',true);badge();window.wxRetour?.hold();emit('wxData',snapshot);targetChanged();
   // Lu avant le dernier échec : plus récent que l’écran, mais toujours à relire.
   if(data.stale)suspend(data.stale);
  }
  if(q.op==='package')data.hosts=byName();
  if(q.op==='report')emit('wxReport',{id:q.arg,data});
  pingHistory(q,'ok',data);
  // Le relevé vaut pour toute la fenêtre, pas pour la seule vue qui l’a demandé.
  if(q.op==='hosts')asked.away=false;
  const n=count(data),total=n.toLocaleString('fr-FR');
  const told={inventory:'Dernier inventaire WAPT reçu.',server:'Informations du serveur reçues.',hosts:'Relevé du parc affiché · '+total+(n>1?' postes.':' poste.'),
   kept:'Relevé gardé ouvert en consultation seule · '+total+(n>1?' postes.':' poste.')};
  if(q.op==='reports'){if(!q.quiet)notice(total+' rapports dans le répertoire.','ok')}
  else if(q.op!=='probe')notice(named(data.warning||told[q.op==='connect'?'hosts':q.op]||'Lecture terminée · '+total+(n>1?' lignes.':' ligne.')),data.warning?'warn':'ok');
  if(q.op==='kept'){dlg.close();queueMicrotask(()=>$('title').focus({preventScroll:true}))}
  if(dlg.open)formState();
  if(q.op==='hosts')Object.assign(asked,{page:q.page,label:readNames.hosts,away:q.page!==page});
  for(const done of q.done)done(data)
 }
 function run(op,arg,done,refresh=false,automatic=false){
  if(locked())return false;
  if(op==='hosts'&&!refresh&&snapshot){done?.(snapshot);return true}
  if(!online()){
   if(automatic)return false;
   // La demande faite sur l’ancien relevé vise une fiche qui ne sera plus la bonne.
   const kept=!!snapshot;
   afterLogin=data=>{if(op==='hosts')done?.(data);else if(kept)notice('Parc relu. Relancez la lecture demandée.');else request(op,arg,done)};
   manage();return true
  }
  return request(op,arg,done,{},automatic)
 }
 const hosts=(callback,refresh=false,automatic=false)=>run('hosts','',callback,refresh,automatic);
 function livePanel(windows){
  hide('homeLinks',windows||!!snapshot);hide('desktopChecks',!windows);hide('dashboard',windows);hide('autoLabel',windows);
  setChoice('viewServer','viewWindows',windows)
 }
 function valid(n){
  return n.length>0&&n.length<=253&&n.split('.').every(p=>/^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/i.test(p))&&!/^\d+$/.test(n.split('.')[0])&&(n.includes('.')||n.length<=15)
 }
 function prepare(names){
  if(window.wxFeatures&&(!wxFeatures.can('Parc')||!wxFeatures.can('windows')))return wxFeatures.deny();
  let skipped=0;const chosen=new Map(),index=new Map(),ambiguous=new Set();
  for(const h of byName()){
   const key=lower(name(h)).split('.')[0];
   if(index.has(key))ambiguous.add(key);else index.set(key,h)
  }
  for(const value of names){
   let n=clean(value).replace(/\.$/,'');
   const key=lower(n).split('.')[0],h=index.get(key);
   if(h&&h.fqdn&&lower(h.fqdn).split('.')[0]===key&&!n.includes('.'))n=clean(h.fqdn);
   if(!valid(n)||['localhost','localhost6','ip6-localhost'].includes(key)||ambiguous.has(key)||
     (n.includes('.')&&!(window.wxEnterprise?window.wxEnterprise.domain&&lower(n).endsWith('.'+lower(window.wxEnterprise.domain)):/\.wxdemo\.local$/i.test(n)))||/^([a-z][a-z0-9-]*?)\d+-(?:\1)?\d+$/i.test(key)||
     (h&&h.fqdn&&lower(h.fqdn)!==lower(n))){skipped++;continue}
   chosen.set(key,n)
  }
  show('Parc');livePanel(true);$('fleetInput').value=[...chosen.values()].join('\n');resetFleet();
  hide('fleetNote',!skipped);set('fleetNote',skipped+' entrée(s) écartée(s) du contrôle Windows. Vérifiez les doublons, les noms, les alias et le domaine.');
  notice(chosen.size.toLocaleString('fr-FR')+' postes préparés. Le bilan démarre uniquement sur demande.',skipped?'warn':'ok')
 }
 function list(names){
  if(window.wxFeatures&&(!wxFeatures.can('Postes')||!wxFeatures.can('names')))return wxFeatures.deny();
  const values=names.map(clean).filter(valid);
  $('raw').value=values.join('\n');scheduleConvert();show('Liste');
  if(values.length!==names.length)notice('Certaines fiches ne contiennent pas de nom utilisable.','warn')
 }
 function isLocal(){
  const short=n=>lower(n).split('.')[0];
  return ['localhost','localhost6','ip6-localhost'].includes(short(pc()))||!!short(local)&&short(pc())===short(local)
 }
 function findHost(){
  const dns=v=>lower(v).replace(/\.$/,'');
  const key=dns(pc());if(!key||!snapshot)return [];
  return byName().filter(h=>key===dns(h.fqdn)||key===dns(h.name))
 }
 function targetChanged(){
  window.wxRepair?.invalidate();
  window.wxEquipment?.reset();hostRows=[];$('hostDetails').replaceChildren();hide('hostDetails',true);
  $('pkgRows').replaceChildren();hide('hostApps',true);$('hostSearch').value='';
  const match=findHost();
  window.wxInventory?.changed();window.wxFiche?.reset();
  if(match.length!==1){
   set('hostStatus',!snapshot?'Chargez les données du serveur WAPT.':!pc()?'Sélectionnez un poste.':match.length?'Plusieurs fiches correspondent au nom. Sélectionnez le FQDN exact.':'Ce nom est absent du parc visible.');return
  }
  const h=match[0];set('hostStatus',[name(h),h.status||'État absent',window.wxPostes?.reach(h.reachable)||'Joignabilité inconnue'].join(' · '));
  for(const [label,value] of [['Agent WAPT',h.version],['Dernier contact',asTime(h.contact)],['Adresse IP',h.ip],['Système',h.os],['Modèle',h.model],['Utilisateur',h.user],['Site AD',h.site],['Audit',h.audit],['UUID',h.uuid]]){
   const cell=el('div');cell.append(el('dt','',label),el('dd','',value||'—'));$('hostDetails').append(cell)
  }
  hide('hostDetails',false)
 }
 let selectedTarget='';
 $('target').addEventListener('input',()=>{selectedTarget=''});
 function selectTarget(h){
  const n=h?(clean(h.fqdn).replace(/\.$/,'')||name(h)):'';
  const safe=n&&valid(n)&&(!h.name||lower(n).split('.')[0]===lower(h.name).split('.')[0]);
  if(!safe){
   if(h||selectedTarget&&pc()===selectedTarget){$('target').value='';updateTarget()}
   selectedTarget='';
   if(h)notice('Nom DNS et nom de poste incohérents. Vérifiez la fiche WAPT.','warn');
   return false
  }
  selectedTarget=n;
  if(pc()!==n){$('target').value=n;updateTarget()}
  return true
 }
 function open(h){
  if(window.wxFeatures?.can('Accueil')===false)return window.wxFeatures.deny();
  if(selectTarget(h))show('Accueil')
 }
 let sortKey='name',sortSign=1;
 const orderText=new Intl.Collator('fr',{numeric:true,sensitivity:'base'});
 const hostCopy=button('Copier les résultats','copy','outline',()=>send('Copy',{text:hostResults().map(r=>[r.name,r.version,r.status,r.date,r.package,r.audit].filter(Boolean).join(' · ')).join('\r\n')}));
 hostCopy.id='hostCopy';$('hostSearch').after(hostCopy);
 function hostResults(){
  const terms=foldSearch(val('hostSearch')).split(/\s+/).filter(Boolean);
  return hostRows.filter(row=>{
   const haystack=foldSearch([row.name,row.version,row.status,row.date,row.package,row.normalized,row.audit].filter(Boolean).join(' '));
   return terms.every(t=>haystack.includes(t))
  }).sort((a,b)=>sortSign*orderText.compare(a[sortKey]||'',b[sortKey]||''))
 }
 function drawHost(){
  const r=hostResults();
  $('pkgRows').replaceChildren();hostCopy.disabled=!r.length;
  const [label,version,status]=({software:['Logiciels','Version','Éditeur'],updates:['Windows Update','KB','État'],host:['Paquets WAPT','Version','État']})[hostType];
  set('hostAppsCount',label+' · '+r.length+' sur '+hostRows.length);
  $('hostSearch').placeholder=hostType==='software'?'Nom, version, éditeur, paquet…':'Nom, version ou état…';
  const headers=el('div','between');
  for(const [field,title] of [['name','Nom'],['version',version],['status',status]]){
   const b=button(title+(sortKey===field?sortSign>0?' ↑':' ↓':''),'','link eq-sort',()=>{
    sortSign=field===sortKey?-sortSign:1;sortKey=field;drawHost()
   });b.dataset.key=field;headers.append(b)
  }
  $('pkgRows').append(headers);
  if(!r.length)$('pkgRows').append(el('p','note',hostRows.length?'Aucun résultat pour cette recherche.':hostType==='software'?'Aucun logiciel communiqué dans le dernier inventaire WAPT.':'Aucune ligne communiquée par WAPT.'));
  const fragment=document.createDocumentFragment();
  for(const item of r){
   const line=el('div','between'),left=el('div');left.append(el('strong','',item.name||'Sans nom'));
   const pieces=[item.normalized&&item.normalized!==item.name?item.normalized:'',item.package?'Paquet · '+item.package:'',item.date?'Installation · '+item.date:'',item.audit?'Audit · '+item.audit:''].filter(Boolean);
   if(pieces.length)left.append(el('span','eq-sub',pieces.join('  /  ')));
   line.append(left,el('span','mono',item.version||'—'),el('span','tag '+(hostType==='software'?'blue':item.status==='OK'?'ok':item.status==='ERROR'?'warn':''),item.status||'—'));
   if(hostType==='host'&&item.name)window.wxRepair?.bindPackage(line,item.name);
   fragment.append(line)
  }
  $('pkgRows').append(fragment);$('pkgRows').scrollTop=0;hide('hostApps',false)
 }
 function pageChanged(id){
  window.wxInventory?.visit(id);
  if(id==='Parc')livePanel(false);
  if(!initDone||!readyToProbe||probed||snapshot||locked())return;
  if(['Parc','Postes','Depot','Serveur','Requetes','Toolbox','Accueil','acl','wads','deploiement','Inventaire'].includes(id)){
   probed=true;queueMicrotask(()=>{if(!locked()&&!info&&!snapshot)probe(false)})
  }
 }
 $('finder').onclick=()=>{if(!locked()&&window.wxFeatures?.can('quick')!==false){quick.showModal();$('quickInput').value='';search();$('quickInput').focus()}};
 document.addEventListener('keydown',e=>{if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='k'&&!document.querySelector('dialog[open]')){e.preventDefault();$('finder').click()}});
 $('closeSearch').onclick=()=>quick.close();
 // Les raccourcis utilisent uniquement les identifiants des vues de cette
 // session. Aucun nom de machine ou de compte dans les accès récents.
 const foldSearch=value=>lower(value).normalize('NFD').replace(/\p{M}/gu,'');
 function search(){
  const query=foldSearch(val('quickInput')).trim();
  const terms=query.split(/\s+/);
  const items=[],output=$('quickRows'),used=new Set();
  let total=0;
  function tool(key){
   const [section,title,ic]=pages[key],modes=modeSet(key);
   const label=modes?modes.title+' · '+modes.modes[key]:title;
   const b=button(label,ic,'link',()=>{quick.close();show(key)});
   b.dataset.route=key;b.append(el('small','',section));items.push(b);
   used.add(key);total++
  }
  if(!query){
   for(let i=recentPages.length-1;i>=0&&used.size<4;i--){
    const key=recentPages[i];
    if(key===page||used.has(key)||window.wxFeatures?.can(key)===false)continue;
    if(!used.size)items.push(el('h3','','Vues récentes'));
    tool(key)
   }
  }
  let tools=0;
  for(const [key,[section,title]] of Object.entries(pages)){
   if(window.wxFeatures?.can(key)===false||used.has(key)||(!query&&menuPage(key)!==key&&window.wxFeatures?.can(menuPage(key))!==false))continue;
   const modes=modeSet(key);
   const text=foldSearch([title,section,modes?.title,modes?.modes[key]].join(' '));
   if(!terms.every(t=>text.includes(t)))continue;
   if(!tools++)items.push(el('h3','','Outils'));
   tool(key)
  }
  let hosts=0,limited=false;
  if(query&&window.wxFeatures?.can('Accueil')!==false)for(const h of byName()){
   const text=foldSearch([h.name,h.fqdn,h.ip,h.user].join(' '));
   if(!terms.every(t=>text.includes(t)))continue;
   if(total===65){limited=true;break}
   if(!hosts++)items.push(el('h3','','Postes'));
   items.push(button(name(h)+' · '+(h.user||h.ip||h.os||'WAPT'),'monitor','link',()=>{quick.close();open(h)}));
   total++
  }
  output.replaceChildren(...(total?items:[el('p','','Aucun résultat dans les outils et le parc chargé.')]));
  output.scrollTop=0;
  $('quickCount').textContent=limited?'65 premiers résultats · Affinez la recherche':total+(total===1?' résultat':' résultats')
 }
 function clearSearch(){
  $('quickInput').value='';$('quickRows').replaceChildren();$('quickCount').textContent=''
 }
 quick.onclose=()=>{if(!quick.open)clearSearch()};
 window.addEventListener('wxClear',()=>{quick.close();clearSearch()});
 $('quickInput').oninput=search;
 quick.onkeydown=e=>{
  if(e.isComposing||e.altKey||e.ctrlKey||e.metaKey)return;
  const input=$('quickInput');
  if(e.key==='Enter'&&e.target===input){
   e.preventDefault();$('quickRows').querySelector('button')?.click();return
  }
  if(e.key!=='ArrowDown'&&e.key!=='ArrowUp')return;
  const bs=[...$('quickRows').querySelectorAll('button')],i=bs.indexOf(e.target);
  if(!bs.length)return;
  e.preventDefault();
  const next=e.key==='ArrowDown'?i+1:i<0?bs.length-1:i-1;
  (bs[next]||input).focus()
 };
 $('apiOpen').onclick=$('manageApi').onclick=manage;
 $('apiSubmit').onclick=()=>login(false);
 $('apiSaved').onclick=()=>login(true);
 $('apiLogout').onclick=()=>{dlg.close();send('ApiLogout',{forget:false})};
 $('apiForget').onclick=()=>{dlg.close();send('ApiLogout',{forget:true})};
 $('closeApi').onclick=()=>dlg.close();
 $('apiCancel').onclick=()=>$('stop').click();
 dlg.oncancel=e=>{if(locked())e.preventDefault()};
 dlg.onclose=()=>{refusal=null;panel=null;back=0;$('tlsSettings').open=false;$('apiPass').value='';$('apiOtp').value='';afterLogin=null};
 dlg.onkeydown=e=>{if(!locked()&&e.key==='Enter'&&e.target.tagName==='INPUT'){e.preventDefault();if($('tlsSettings').open){$('tlsSave').click();return}login(!sso&&!val('apiPass')&&!!info?.savedUser&&info.savedUser===val('apiUser'))}};
 $('viewServer').onclick=()=>livePanel(false);$('viewWindows').onclick=()=>livePanel(true);
 $('autoRefresh').onchange=()=>{
  clearInterval(auto);auto=0;
  const minutes=Number(val('autoRefresh'));
  if(!minutes)return;
  auto=setInterval(()=>{
   // Après une coupure, seul le technicien relance. Le bandeau dit que cette lecture attend.
   if(!snapshot||stale||locked()||document.querySelector('dialog[open]'))return;
   // Un nouveau relevé vide la sélection et ferme la campagne. Préparé à part, il attend
   // la fin du travail en cours. Sinon la lecture est refusée avec le motif de la page.
   const work=working(false);
   if(!work.length||window.wxReads.staged())hosts(()=>{},true,true);
   else notice('Actualisation automatique reportée. '+work.at(-1).reason,'warn')
  },minutes*60000);
  if(!snapshot)hosts(()=>{})
 };
 $('allNames').onclick=()=>hosts(data=>list(data.hosts.map(name)));
 $('fleetWapt').onclick=()=>hosts(data=>prepare(data.hosts.map(name)));
 $('fleetInput').addEventListener('input',()=>hide('fleetNote',true));
 $('hostLoad').onclick=()=>hosts(()=>{},true);
 $('hostSearch').oninput=drawHost;
 for(const [id,type] of Object.entries({hostPackages:'host',hostSoftware:'software',hostUpdates:'updates'})) $(id).onclick=()=>hosts(()=>{
  const match=findHost();
  if(match.length!==1||!match[0].uuid){notice('Sélectionnez une fiche WAPT unique disposant d’un UUID.','warn');return}
  if(wxUuid.audit(snapshot).reasons.has(match[0])){notice('UUID à vérifier dans Postes. La lecture par UUID reste bloquée.','warn');return}
  const expected=match[0],source=snapshot,ask=++hostAsk;
  run(type,expected.uuid,data=>{
   if(!asked(ask))return;
   const current=findHost();
   if(snapshot!==source||current.length!==1||current[0]!==expected||(data.uuid&&data.uuid!==expected.uuid)){
    notice('La cible ou le relevé a changé pendant la lecture. Résultat écarté.','warn');return
   }
   // La liste précédente reste affichée jusqu’à l’arrivée d’une liste lisible.
   let list=data.packages||[];
   if(type==='software'&&list.length){
    const total=list.length;
    list=list.filter(row=>String(row?.name||'').trim());
    // Le relevé est bien arrivé, sans rien d’exploitable. L’ancienne liste ne vaut plus.
    if(!list.length){hostRows=[];$('pkgRows').replaceChildren();hide('hostApps',true);notice('Inventaire logiciel illisible. WAPT n’a fourni aucun nom exploitable.','error');return}
    if(total!==list.length)notice('Inventaire logiciel partiel. Certaines lignes n’ont aucun nom exploitable.','warn')
   }
   window.wxEquipment?.reset();
   $('hostSearch').value='';hostType=type;sortKey='name';sortSign=1;hostRows=list;
   drawHost()
  })
 });
 // Un nouveau relevé vide les listes du poste affiché.
 window.addEventListener('wxAutoRefresh',e=>{
  if(!e.detail.ready||page!=='Accueil'||$('hostApps').hidden)return;
  e.preventDefault();e.detail.reason='La liste d’un poste est affichée.';e.detail.mark=hostType+' '+pc()+' '+hostRows.length
 });
 // Paquets, logiciels et matériel partagent un emplacement. La dernière demande le garde,
 // quel que soit l’ordre des réponses.
 function asked(ask){
  if(ask===hostAsk)return true;
  notice('Une autre liste a été demandée ensuite. Résultat écarté.');return false
 }
 const uuidKey=value=>lower(value).replace(/^\{(.+)\}$/,'$1');
 function hostIndex(host){
  const key=uuidKey(host?.uuid),rows=byName();
  if(!key||key==='00000000-0000-0000-0000-000000000000'||!snapshot?.revision||wxUuid.audit(snapshot).reasons.has(host))return -1;
  const i=rows.indexOf(host);
  return i>=0&&!rows.some((h,j)=>i!==j&&uuidKey(h.uuid)===key)?i:-1
 }
 function agentUsers(host,done){
  const current=snapshot,index=hostIndex(host);
  if(index<0||!Array.isArray(host.relationUsers)){notice('Fiche absente ou ambiguë. Actualisez le parc.','warn');return false}
  const {revision}=current,uuid=host.uuid;
  return request('agentUsers',uuid,data=>{
   const rows=data.relationUsers;
   if(snapshot!==current||snapshot.revision!==revision||host.uuid!==uuid||hostIndex(host)!==index||
     data.revision!==revision||uuidKey(data.uuid)!==uuidKey(uuid)||!Array.isArray(rows)||rows.length>1||
     rows.some(r=>r?.source!=='wmi'||typeof r.account!=='string'||!clean(r.account)||typeof r.stamp!=='string'||
      !clean(r.stamp)||r.login!=null&&(typeof r.login!=='string'||!clean(r.login)))){
    notice('Relevé de l’agent incompatible avec la fiche. Actualisez le parc.','warn');return
   }
   host.relationUsers=host.relationUsers.filter(r=>r.source!=='wmi').concat(rows);
   host.agentUsersRead=true;
   emit('wxAgentUsers',host);
   if(!data.warning)notice(rows.length?'Relevé WMI de l’agent consulté.':'Aucun compte de console dans le relevé WMI.',rows.length?'ok':'warn');
   done?.(data)
  },{revision})
 }
 window.wxSource={
  agentUsers,hostIndex,expire:interrupted,staged:stagedState,reveal,ask:()=>++hostAsk,asked,
  // Le diagnostic garde son emplacement, dans la fenêtre de connexion.
  diagnostic(){if(locked())return;dialog();gestures.logs[1]()},
  // Relevé gardé pour ce serveur et ce compte. Rust le relit et vérifie les deux.
  reopen:({server,user})=>request('kept','',null,{server,user}),
  hosts,prepare,list,open,result,pageChanged,targetChanged,selectTarget,isLocal,findHost,
  inventory:(uuid,fn)=>run('inventory',uuid,fn),
  // La commande qui a demandé la connexion reste prioritaire sur le répertoire.
  // Le pont est séquentiel. Une lecture manuelle consomme aussi la demande en attente.
  idle(){
   // Les vues qui viennent de recevoir wxData programment leur propre
   // rendu. Leur laisser le pont, puis reprendre au prochain retour au repos.
   if(reportsDue)queueMicrotask(()=>{
    if(reportsDue&&snapshot&&!locked()){reportsDue=false;window.wxReports.load(true)}
   })
  },
  reports:(fn,automatic)=>automatic?online()&&request('reports','',fn,{},true):run('reports','',fn),
  tasks:(uuid,fn,signed=false)=>!!snapshot&&request('tasks',uuid,fn,{revision:snapshot.revision,signed}),
  tracking:(uuid,fn)=>!!snapshot&&request('tracking',uuid,fn,{revision:snapshot.revision}),
  current:()=>snapshot,
  equipment:(uuid,fn)=>run('equipment',uuid,fn),
  package:(name,fn)=>run('package',name,fn),catalog:fn=>run('catalog','',fn),
   server:fn=>run('server','',fn),host:(uuid,fn)=>run('host',uuid,fn),report:(id,fn)=>run('report',id,fn),
  saveViews:views=>send('SaveViews',{views}),
  init(data){connectionInfo(data.connection);initDone=true;local=data.local||'';updateTarget();readyToProbe=!!data.api;reportDirectory=data.reportDirectory===true;emit('wxViews',data.views||[]);badge();pageChanged(page)}
 }
})();
