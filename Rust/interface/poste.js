;(()=>{
 'use strict';
 // Lectures et gestes en direct sur un seul poste. Rust lit, contrôle la demande et pose la question.
 // La page montre sa réponse et renvoie la clé de la ligne choisie, telle qu’elle l’a reçue.
 const P=window.wxPanneau,F=window.wxFormat,text=v=>v==null?'':String(v).trim(),list=v=>Array.isArray(v)?v:[];
 const can=key=>window.wxFeatures?.can(key)!==false;
 const tag=(label,tone='')=>el('span','tag'+(tone?' '+tone:''),label);
 // Une ligne sous-titrée dans une cellule.
 const pair=(title,help)=>{const n=el('div');n.append(el('strong','',title||'–'));if(help)n.append(el('small','',help));return n};
 const bar=(...buttons)=>{const n=el('div','actions');n.append(...buttons);return n};
 // Une durée mesurée par le poste, en minutes. Absente, elle reste inconnue.
 function span(minutes){
  if(typeof minutes!=='number'||!Number.isFinite(minutes)||minutes<0)return '–';
  if(minutes<1)return 'Moins d’une minute';
  if(minutes<60)return minutes+' min';
  if(minutes<1440)return Math.floor(minutes/60)+' h'+(minutes%60?' '+String(minutes%60).padStart(2,'0')+' min':'');
  return F.plural(Math.floor(minutes/1440),'jour')
 }
 document.head.append(el('style','',[
  '.pn-list td small{display:block;font-weight:400}.pn-list td.do .actions{justify-content:flex-end;flex-wrap:nowrap}',
  '.ps-message{display:grid;gap:9px}#pn-sessions .ps-message textarea{min-height:64px;height:76px}',
  '#agentCard .pn-facts{margin-top:2px}'
 ].join('\n')));

 // Services Windows. La liste, les états et les demandes possibles viennent de Rust.
 const STEPS={start:['Démarrer…','play'],stop:['Arrêter…','stop'],restart:['Redémarrer…','rotate']},UPDATE=['UsoSvc','wuauserv','BITS'];
 P.add({id:'services',title:'Services Windows',icon:'settings',feature:'services',label:'Lire les services',action:'Services',menu:true,
  gesture:'Relancer un service…',words:['relancer','relancer un service','redémarrer un service'],
  help:'Impression, Windows Update, transfert en arrière-plan, orchestrateur de mises à jour et horloge. Cette liste ne change pas.',
  draw(data,body,p){
   const rows=list(data.services),row=name=>rows.find(r=>r.name===name);
   const ask=(service,step,names)=>p.act('ChangeService',{service,step,seen:Object.fromEntries(names.map(n=>[n,text(row(n)?.state)]))},{after:d=>{if(d.services)p.put(d)}});
   const buttons=r=>list(r.steps).length?bar(...r.steps.filter(s=>STEPS[s]).map(s=>P.write(STEPS[s][0],STEPS[s][1],()=>ask(r.name,s,[r.name]),{cls:s==='stop'?'outline':'soft'}))):el('small','',r.why);
   body.append(P.list({caption:'Services Windows du poste',empty:'Aucun service lu.',rows,columns:[
    {title:'Service',cell:r=>pair(r.title,r.name)},
    {title:'État',cell:r=>tag(r.stateLabel||'Inconnu',r.state==='Running'?'ok':r.state==='Stopped'?'':'warn')},
    {title:'Démarrage',cell:r=>r.modeLabel},{title:'',act:true,cell:buttons}]}));
   if(!rows.length)return;
   const trio=UPDATE.map(row),blocked=trio.find(r=>!r||r.why);
   const reason=trio.includes(undefined)?'Un des trois services n’a pas été lu.':blocked?blocked.title+' : '+blocked.why:trio.every(r=>r.state==='Stopped')?'Ces trois services sont au repos. Il n’y a rien à relancer.':'';
   const update=el('div','between');
   update.append(el('p','','Windows Update repose sur trois services. Ils se relancent l’un après l’autre, sans chercher ni installer de mise à jour.'),
    P.write('Relancer Windows Update…','windows',()=>ask('WindowsUpdate','restart',UPDATE),{reason}));
   body.append(update)
  }});

 // Sessions ouvertes. Une session se désigne par son numéro, sa personne et son heure d’ouverture.
 // Déconnectée depuis plus d’un jour, elle ressort.
 const LONG=1440,state=r=>r.disconnected?tag(r.left>=LONG?'Déconnectée depuis '+span(r.left):'Déconnectée',r.left>=LONG?'warn':''):tag(r.state||'Inconnu',r.state==='Active'?'ok':'');
 // Un poste peut refuser le détail. Windows donne alors des personnes vues, sans dire si leur session est ouverte.
 function seated(data){
  const n=list(data.sessions).length;
  if(data.detail===false)return (n?F.plural(n,'personne vue','personnes vues'):'Aucune personne vue')+' par Windows';
  return n?F.plural(n,'session ouverte','sessions ouvertes'):'Aucune session ouverte'
 }
 const sessions=P.add({id:'sessions',title:'Sessions ouvertes',icon:'user',feature:'sessions',label:'Lire les sessions',action:'Sessions',menu:true,
  words:['sessions','voir les sessions'],help:'Qui est connecté, depuis quand, sur place ou à distance.',
  done:data=>seated(data)+(data.detail===false?'.':' sur ce poste.'),
  draw(data,body,p){
   const rows=list(data.sessions);
   window.dispatchEvent(new Event('wxSessions'));
   if(!data.detail){
    body.append(P.list({caption:'Personnes vues par Windows',empty:seated(data)+'.',rows,columns:[{title:'Personne',cell:r=>r.user}]}));return
   }
   const form=el('div','inset ps-message');form.hidden=true;
   body.append(P.list({caption:'Sessions ouvertes sur le poste',empty:'Aucune session ouverte.',rows,columns:[
    {title:'Personne',cell:r=>r.user},{title:'Type',cell:r=>r.place},{title:'État',cell:state},{title:'Ouverte depuis',cell:r=>span(r.opened)},
    {title:'Sans activité depuis',cell:r=>span(r.disconnected?r.left:r.idle)},
    {title:'',act:true,cell:r=>bar(P.write('Écrire…','edit',()=>write(r),{reason:r.why}),P.write('Fermer…','close',()=>p.act('CloseSession',{key:r.key},{after:()=>p.read()}),{cls:'outline',reason:r.why}))}]}),form);
   if(rows.length)body.append(el('small','','Fermer une session arrête ses applications sans rien enregistrer. Une seule session se ferme à la fois.'));
   function write(r){
    // Le formulaire fermé rend le clavier à la ligne d’où il vient.
    const from=document.activeElement,end=()=>{form.hidden=true;form.replaceChildren();from.focus()};
    const area=el('textarea'),count=el('small'),label=el('label','field'),line=el('div','between');
    area.maxLength=240;area.placeholder='Exemple : pouvez-vous enregistrer votre travail ?';
    const say=()=>{count.textContent=area.value.length+' / 240'};
    area.oninput=say;say();
    label.append(el('span','','Message à '+r.user),area);
    const send=P.write('Envoyer…','external',()=>{
     if(!area.value.trim()){notice('Écrivez d’abord le message.','warn');area.focus();return}
     p.act('SessionMessage',{key:r.key,text:area.value},{after:()=>queueMicrotask(end)})
    },{cls:''}),close=button('Annuler','','link',end);
    line.append(bar(send,close),count);
    form.replaceChildren(label,line);form.hidden=false;area.focus()
   }
  }});

 // File d’impression. Le nom des documents n’est ni lu ni affiché. Rust dit ce qui manque à la liste.
 const none=data=>data.warning?'Aucun travail identifiable en file.':'Aucun travail en file.';
 P.add({id:'impressions',title:'File d’impression',icon:'logs',feature:'printJobs',label:'Lire la file',action:'PrintJobs',
  gesture:'Débloquer une impression…',words:['imprimante','débloquer une impression'],
  help:'Les travaux en attente, un par un. Le nom des documents n’est ni lu ni affiché.',
  done:data=>list(data.jobs).length?F.plural(list(data.jobs).length,'travail','travaux')+' en file.':none(data),
  draw(data,body,p){
   const rows=list(data.jobs);
   body.append(P.list({caption:'Travaux d’impression en file',empty:none(data),rows,columns:[
    {title:'Travail',cell:r=>pair('N° '+r.id,r.printer)},{title:'Personne',cell:r=>r.owner},
    {title:'Envoyé',cell:r=>pair(r.sent,r.minutes==null?'':'il y a '+span(r.minutes).toLowerCase())},
    {title:'État',cell:r=>tag(r.state||'Inconnu',r.stuck?'warn':'')},
    {title:'Pages',num:true,cell:r=>r.pages==null?null:(r.printed??'–')+' / '+r.pages},{title:'Taille',num:true,cell:r=>F.bytes(r.size)},
    {title:'',act:true,cell:r=>P.write('Supprimer…','trash',()=>p.act('DropPrintJob',{key:r.key},{after:()=>p.read()}),{cls:'outline'})}]}));
   if(rows.length)body.append(el('small','','Un travail supprimé est perdu : la personne devra imprimer de nouveau. Un seul travail se supprime à la fois.'))
  }});

 // Approbation du domaine et administrateurs locaux : deux constats, aucune réparation.
 const TONES={ok:'ok',warn:'warn',bad:'warn'};
 P.add({id:'approbation',title:'Approbation du domaine',icon:'shield',feature:'trust',label:'Lire l’approbation du domaine',action:'Trust',
  words:['approbation','lire l’approbation'],help:'Ce que le poste dit de son lien avec le domaine. Rien n’est réparé d’ici.',done:data=>text(data.warning),
  draw(data,body){
   body.append(P.facts([['Domaine',data.domain],...list(data.lines).map(r=>[r.title,r.state==='unknown'&&!r.controller&&r.detail?null:tag(r.value||'Inconnu',TONES[r.state]),[r.controller&&'Contrôleur '+r.controller,r.detail].filter(Boolean).join(' · ')]),['Lu le',data.at]]),
    el('small','','Ces deux réponses viennent du poste et peuvent différer. Aucune conclusion n’en est tirée.'))
  }});
 P.add({id:'administrateurs',title:'Administrateurs locaux',icon:'key',feature:'localAdmins',label:'Lire les administrateurs locaux',action:'Admins',
  words:['administrateurs'],help:'Les membres du groupe Administrateurs du poste, trouvé par son identifiant Windows. Lecture seule.',
  done:data=>data.complete===true?F.plural(list(data.members).length,'membre')+'.':F.plural(list(data.members).length,'membre lu','membres lus')+'. Liste incomplète.',
  draw(data,body){
   body.append(P.facts([['Groupe',data.group],['Membres',list(data.members).length+(data.complete===true?'':' au moins')],['Lu le',data.at]]),
    P.list({caption:'Administrateurs locaux du poste',empty:data.complete===true?'Aucun membre.':'Aucun membre lu.',rows:list(data.members),columns:[
     {title:'Compte',cell:r=>pair(r.name,r.sid===r.name?'':r.sid)},{title:'Origine',cell:r=>r.origin},{title:'Nature',cell:r=>r.builtin?'Compte intégré de Windows':r.kind}]}))
  }});

 // Stratégies traitées par le poste, puis rapprochées des liens de ses unités par Rust.
 // `asked` : demande acceptée sans traitement observé. Sa réponse reste écrite après la relecture.
 let asked=null;
 function compared(data){
  // Sans aucune trace de traitement, une liste vide ne dit pas « aucune stratégie ». Rust l’écrit au-dessus.
  const mute=!data.processed&&!list(data.applied).length&&!list(data.skipped).length,links=data.links||{};
  return {mute,links,lost:mute?'Rien à comparer':links.unavailable||!data.links?'Liens de l’annuaire non lus':'',gaps:list(links.rows).filter(r=>r.gap)}
 }
 const policies=P.add({id:'strategies',title:'Stratégies appliquées',icon:'list',feature:'appliedPolicies',label:'Lire les stratégies',action:'Policies',
  words:['stratégies','actualiser les stratégies'],help:'Ce que le poste a réellement traité, comparé aux liens de l’annuaire.',
  controls:[P.write('Demander un traitement…','rotate',()=>policies.act('RefreshPolicies',{},{after:d=>{asked=d.verified===false?{host:policies.host,said:text(d.message)}:null;policies.read()}}))],
  done(data){
   const {lost,gaps}=compared(data);
   return text(data.warning)||F.plural(list(data.applied).length,'stratégie appliquée','stratégies appliquées')+(data.truncated?' au moins':'')+'.'+(lost?' '+lost+'.':gaps.length?' '+F.plural(gaps.length,'écart')+' à vérifier.':'')
  },
  draw(data,body,p){
   if(asked?.host===p.host)p.warn(data.warning=[text(data.warning),asked.said].filter(Boolean).join(' '));
   asked=null;
   const {mute,links,lost,gaps}=compared(data),errors=list(data.errors);
   body.append(P.facts([['Dernier traitement',data.processed,'selon le poste'],['Appliquées',mute?null:list(data.applied).length+(data.truncated?' au moins':'')],
    ['Écarts avec l’annuaire',lost?null:gaps.length?tag(F.plural(gaps.length,'écart')+' à vérifier','warn'):links.partial?'Aucun dans les unités lues':'Aucun',lost||(links.at?'Liens lus le '+links.at:'')]]));
   if(lost)body.append(...(mute?[]:[el('div','note warning',[lost+'.',links.unavailable].filter(Boolean).join(' '))]));
   else if(links.partial)body.append(el('div','note warning','Une partie des unités n’a pas pu être lue. Un lien peut manquer dans la comparaison.'));
   if(gaps.length)body.append(el('h3','','Écarts à vérifier'),P.list({caption:'Écarts entre le poste et l’annuaire',rows:gaps,columns:[
    {title:'Stratégie',cell:r=>r.name},{title:'Sur le poste',cell:r=>r.applied?'Appliquée':'Non appliquée'},{title:'Dans l’annuaire',cell:r=>r.link||'Aucun lien vu'},{title:'À vérifier',cell:r=>r.note}]}));
   if(!mute)body.append(el('h3','','Appliquées par le poste'),P.list({caption:'Stratégies appliquées',empty:'Aucune stratégie d’ordinateur appliquée.',rows:list(data.applied),columns:[
    {title:'Ordre',num:true,cell:r=>r.order},{title:'Stratégie',cell:r=>r.name},{title:'Lien',cell:r=>r.enforced?'Appliqué de force':'Normal'}]}));
   if(list(data.skipped).length)body.append(el('h3','','Écartées par le poste'),P.list({caption:'Stratégies écartées',rows:data.skipped,columns:[{title:'Stratégie',cell:r=>r.name},{title:'Raison',cell:r=>r.why}]}));
   if(errors.length)body.append(el('div','note warning','Extensions en erreur au dernier traitement : '+errors.map(r=>r.name+' ('+r.code+')').join(', ')+'.'));
   body.append(el('small','','Le traitement demandé suit la commande normale de Windows, sans forcer. Un résultat incertain n’est jamais redemandé tout seul.'))
  }});

 // Une fiche relue sur le serveur WAPT sans rien changer aux autres vues. `done(data,refus,demande)`.
 function wapt(op,host,done,prompt,drop){
  if(!host?.uuid||window.wxSource.hostIndex(host)<0){notice('Choisissez une fiche WAPT unique dans Postes.','warn');return false}
  return send('Api',{op,arg:host.uuid},{direct:true,prompt,drop,reply(r,asked){
   const data=r.data||{},why=r.ok?text(data.error):text(r.error)||'Lecture WAPT impossible.';
   if(r.closed===true||data.closed===true){
    window.wxSource.expire(r);
    // Le relevé reste, périmé : la demande se termine avec sa raison, sinon elle resterait « en cours ».
    if(window.wxSource.current())done(null,why||'Session WAPT fermée.',asked);else notice(why||'Session WAPT fermée.','error');
    return
   }
   done(why?null:data,why,asked)
  }})
 }

 // Le service répond à Windows, l’agent répond à WAPT. Deux réponses côte à côte, jamais l’une pour l’autre.
 // Cette carte remplace dans Maintenance celle du relevé, qui reste dans Cache et Journaux.
 const agent=(()=>{
  const card=el('section','card stack'),top=el('div','between'),title=el('div','title-row'),box=el('span','icon-box'),facts=el('div');
  const ask=button('Vérifier l’agent dans WAPT','scan','',()=>{if(!locked())read()});
  let windows=null,known=null;
  card.id='agentCard';ask.id='agentRead';ask.type='button';ask.dataset.pc='';facts.setAttribute('role','status');
  box.append(icon('wave'));title.append(box,el('h2','','L’agent vu par WAPT'));top.append(title,ask);
  card.append(top,el('p','','Un service en marche ne prouve pas que l’agent répond au serveur. Cette lecture ne contacte pas le poste.'),facts);
  $('Service').prepend(card);
  const at=time=>'Lu à '+new Date(time).toLocaleTimeString('fr-FR',{hour:'2-digit',minute:'2-digit'});
  // Les comptes que l’agent a donnés. Absent ou incomplet, un compte ne devient pas zéro.
  const COUNTS=[['running_tasks_count','tâche en cours','tâches en cours'],['errors_count','en erreur'],['upgrades_count','à mettre à jour'],['pending_install_count','à installer'],['pending_remove_count','à retirer']];
  const counted=w=>COUNTS.filter(([key])=>Number.isFinite(w[key])&&(key!=='pending_install_count'||w.pending_install_complete!==false)).map(([key,one,many=one])=>F.plural(w[key],one,many));
  const reach=value=>{const s=F.state(value,'reach'),on=s.tone==='ok';return s.known?tag(on?'Agent connecté au serveur':'Agent non connecté au serveur',on?'ok':'warn'):tag('État de l’agent non fourni')};
  // Avant la lecture, ou après un refus, la fiche du relevé déjà chargé, avec l’heure de ce relevé.
  function draw(){
   const rows=window.wxSource.findHost(),host=rows.length===1?rows[0]:null,read=known?.data,w=read?.tree?.wapt||{};
   const from=read?at(known.at)+(windows?.changed>known.at?', avant la relance du service':''):host?'Relevé du parc · '+(text(window.wxSource.current()?.stamp)||'heure inconnue'):'Pas encore lu';
   const contact=read?read.contact:host?.contact,status=read?w.host_status:host?.status;
   facts.replaceChildren(P.facts([
    ['Service Windows',windows?.state,windows?windows.changed?'Relisez le service pour connaître son état':at(windows.at):'Pas encore lu'],
    ['Réponse WAPT',known?.why?tag('Réponse WAPT inconnue','warn'):read||host?reach(read?w.reachable:host.reachable):null,known?.why||from],
    ['Dernier contact',contact?F.dateNode(contact):null,from],
    ['Version de l’agent',read?w.wapt_version||w['wapt-exe-version']:host?.version,[Number.isFinite(w.waptservice_port)&&'Port '+w.waptservice_port,from].filter(Boolean).join(' · ')],
    ['État des paquets',status?F.stateNode(status,'host'):null,[...counted(w),from].join(' · ')],
    ...(w.last_operation_on?[['Dernière opération',F.dateNode(w.last_operation_on),from]]:[])
   ]))
  }
  function reset(){windows=known=null;draw()}
  function read(){
   if(!can('agentCheck')){window.wxFeatures.deny();return false}
   if(!window.wxSource.current()){window.wxSource.hosts(()=>{});return false}
   const found=window.wxSource.findHost();
   if(found.length!==1){notice(pc()?'Aucune fiche WAPT unique ne correspond à ce poste.':'Renseignez le poste en haut de la fenêtre.','warn');return false}
   const host=found[0],name=pc();
   return wapt('inventory',host,(data,why)=>{
    if(pc()!==name){notice('La cible a changé pendant la lecture. Résultat écarté.','warn');return}
    known={data,why,at:Date.now()};draw();P.raise(card);
    notice(why?'Réponse WAPT inconnue. '+why:'Réponse du serveur WAPT reçue. Le poste n’a pas été contacté.',why?'warn':'ok')
   },'Lecture de l’agent dans WAPT · '+name+'…')
  }
  for(const event of ['wxTarget','wxCredentialsChanged','wxClear'])window.addEventListener(event,reset);
  // Une relance interrompue a pu laisser le service arrêté. L’état lu avant ne vaut plus rien.
  window.addEventListener('wxWritten',e=>{
   const d=e.detail;
   if(d.ok||d.effect==='refused'||d.target!==pc()||!['StartService','RestartService'].includes(d.key))return;
   windows={state:'',at:Date.now(),changed:Date.now()};set('serviceState','À actualiser');draw()
  });
  window.addEventListener('wxData',draw);
  window.wxGestes.add('host','agentCheck',{title:'Vérifier l’agent dans WAPT',icon:'wave',group:'Contrôler et intervenir',effect:'read',menu:false,
   feature:['agentCheck','Service','Inventaire'],words:['vérifier l’agent'],shown:host=>!!host.uuid,run:host=>{if(window.wxSource.selectTarget(host)){show('Service');read()}}});
  draw();
  return {
   read,
   // Ce que Windows vient de répondre sur le service WAPT de ce poste.
   service(action,data){
    windows=action==='Service'?{state:text(data?.state),at:Date.now()}:{state:action==='StartService'?'Démarrage confirmé':'Redémarrage confirmé',at:Date.now(),changed:Date.now()};
    draw()
   }
  }
 })();
 window.wxPoste=Object.freeze({span,state,seated,wapt,sessions,agent})
})();
