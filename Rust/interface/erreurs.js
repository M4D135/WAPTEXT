;(()=>{
 'use strict';
 // Échecs de paquets : libellé de la cause reconnue par le cœur natif, regroupement et vérifications utiles.
 // La cause vient de queries/causes.rs, mêmes clés. Le journal brut n’arrive jamais ici.
 // `tracking` désigne la fenêtre « File et journaux WAPT » du poste. Les autres vues sont des pages.
 const clean=v=>typeof v==='string'||typeof v==='number'?String(v).trim():'';
 const isNum=v=>typeof v==='number'&&Number.isFinite(v);
 const list=v=>Array.isArray(v)?v:[];
 const REPO=['Ouvrir le dépôt','Depot'],INV=['Ouvrir l’inventaire','Inventaire'],TRACK=['Ouvrir la file du poste','tracking'],LOGS=['Ouvrir les journaux','Journaux'],
  CACHE=['Ouvrir le cache','Cache'],HOSTS=['Ouvrir Postes','Postes'],SERVER=['Ouvrir Serveur','Serveur'],CLIENT=['Ouvrir Client WAPT','ClientWapt'],BOOT=['Ouvrir Redémarrage','Reboot'],PING=['Ouvrir Ping','Ping'],ACCOUNTS=['Ouvrir Comptes','Compte'],NONE=[];
 const CAUSES={
  depends:['Dépendance introuvable',['Vérifiez que chaque dépendance est publiée au dépôt.',...REPO],['Comparez sa maturité et son architecture au poste.',...INV]],
  conflict:['Conflit avec un paquet installé',['Comparez les paquets du poste aux conflits déclarés.',...INV],['Relisez les conflits du paquet au dépôt.',...REPO]],
  agent:['Agent WAPT trop ancien',['Comparez la version de l’agent à celle publiée par le serveur.',...SERVER],['Listez les postes qui ont la même version d’agent.',...HOSTS]],
  disk:['Espace disque insuffisant',['Lisez l’espace libre du lecteur système.',...INV],['Regardez la taille du cache des paquets.',...CACHE]],
  target:['Paquet non prévu pour ce poste',['Comparez l’architecture, le système et la langue du poste à ceux du paquet.',...INV],['Relisez les conditions déclarées par le paquet.',...REPO]],
  signature:['Signature refusée',['Comparez le signataire aux certificats acceptés par le client.',...CLIENT],['Relisez le signataire et la date de signature au dépôt.',...REPO]],
  corrupt:['Fichier du paquet altéré',['Comparez le fichier du cache à celui du dépôt.',...CACHE],['Relisez le paquet publié.',...REPO]],
  download:['Téléchargement interrompu',['Vérifiez que le serveur répond.',...SERVER],['Vérifiez la connexion du poste.',...PING],['Vérifiez que cette version est encore au dépôt.',...REPO]],
  inuse:['Fichier utilisé par une application',['Vérifiez avec la personne si l’application est ouverte.',...NONE],['Un redémarrage planifié peut libérer le fichier.',...BOOT]],
  busy:['Autre installation en cours',['Relisez la file du poste avant toute nouvelle demande.',...TRACK],['Une mise à jour de Windows peut occuper l’installateur.',...INV]],
  newer:['Version plus récente déjà installée',['Comparez la version installée à celle du paquet.',...INV],['Vérifiez si une version plus récente du paquet existe.',...REPO]],
  package:['Installateur absent ou illisible',['Vérifiez que le paquet contient son installateur.',...REPO],['Comparez le fichier du cache à celui du dépôt.',...CACHE]],
  antivirus:['Bloqué par l’antivirus',['Lisez la détection dans la console de l’antivirus.',...NONE],['Vérifiez l’origine du paquet avant de demander une exclusion.',...REPO]],
  policy:['Interdit par une stratégie',['Vérifiez les stratégies appliquées au poste.',...NONE],['Comparez avec un poste d’une autre unité.',...HOSTS]],
  late:['Durée maximale dépassée',['L’installateur attend peut-être une réponse à l’écran. Testez-le sur un poste d’essai.',...REPO],['Relisez la file du poste.',...TRACK]],
  missing:['Fichier attendu absent',['Vérifiez le contenu du paquet publié.',...REPO],['Vérifiez que le poste atteint le partage utilisé par le script.',...PING]],
  rights:['Droits refusés',['L’agent installe avec le compte du poste, pas avec le vôtre. Vérifiez les partages utilisés par le script.',...REPO],['Vérifiez si une protection bloque le dossier visé.',...LOGS]],
  cancelled:['Annulée sur le poste',['Demandez à la personne si elle a fermé l’installation.',...NONE],['Relisez la file du poste.',...TRACK]],
  proof:['Logiciel non retrouvé après l’installation',['Comparez les logiciels du poste à la clé attendue par le paquet.',...INV],['Relisez la clé déclarée au dépôt.',...REPO]],
  fatal:['Échec général de l’installateur',['Ce code ne donne pas la cause. Lisez le journal sur le poste.',...LOGS],['Vérifiez si un redémarrage est en attente.',...BOOT],['Comparez avec un poste où l’installation a réussi.',...HOSTS]],
  reboot:['Redémarrage demandé',['Ce n’est pas un échec. Prévoyez le redémarrage avec la personne.',...BOOT]],
  script:['Erreur dans le script du paquet',['Testez cette version sur un poste d’essai.',...REPO],['Lisez le journal sur le poste.',...LOGS]],
  unread:['Journal non lu',['Lisez le détail du poste dans le suivi.',...TRACK]],
  unknown:['Cause non reconnue',['Lisez le journal sur le poste. WAPTEXT masque les lignes qu’il ne connaît pas.',...LOGS],['Comparez avec un poste où l’installation a réussi.',...HOSTS]]
 };
 const steps=rows=>rows.map(([text,label,view])=>({text,go:view?{label,view}:null}));
 const known=key=>Object.hasOwn(CAUSES,key)?key:'unknown';
 const title=key=>CAUSES[known(key)][0];
 const advice=key=>steps(CAUSES[known(key)].slice(1));
 // Un refus d’envoi vient de WAPTEXT ou du serveur, pas du poste : les vérifications sont ailleurs.
 // Trois vérifications par message : la plus probable d’abord.
 const SENDING=[
  [/aucune action envoyée|une seule fiche/i,[['Actualisez le parc, puis comparez le nom DNS et l’UUID du poste.',...HOSTS],['Vérifiez que la fiche existe encore sur le serveur.',...SERVER],['Vérifiez que wapt-get vise le même serveur que cette fenêtre.',...CLIENT]]],
  [/confirm|incertain|indétermin|interrompu|non concluante/i,[['La demande a pu partir. Relisez la file du poste avant d’en refaire une.',...TRACK],['Relisez l’état et la connexion du poste.',...HOSTS],['Vérifiez que le serveur répond.',...SERVER]]],
  [/certificat|signature|signataire|mot de passe|clef|clé privée/i,[['Vérifiez le certificat et son mot de passe.',...CLIENT],['Vérifiez que la session WAPT est encore ouverte et que votre compte a ce droit.',...SERVER],['Vérifiez que les postes visés acceptent ce signataire.',...HOSTS]]],
  [/wapt-get|client wapt/i,[['Vérifiez le client WAPT installé sur ce PC.',...CLIENT],['Vérifiez que le serveur répond.',...SERVER],['Relisez l’état du poste avant une nouvelle demande.',...HOSTS]]],
  [/http 40[13]|droit|autoris/i,[['Relisez les droits de votre compte WAPT.',...ACCOUNTS],['Vérifiez que le poste est dans votre périmètre.',...HOSTS],['Vérifiez que votre certificat est accepté.',...CLIENT]]],
  [/uuid|ambigu|identit|inventaire|parc|sélection/i,[['Relisez le parc, puis vérifiez l’identité du poste.',...HOSTS],['Vérifiez que la fiche existe encore sur le serveur.',...SERVER],['Vérifiez que wapt-get vise le même serveur que cette fenêtre.',...CLIENT]]],
  [/http|serveur|réseau|connexion|délai|tls/i,[['Vérifiez que le serveur répond.',...SERVER],['Reconnectez-vous si la session a expiré.',...ACCOUNTS],['Vérifiez que wapt-get vise le bon serveur.',...CLIENT]]]
 ];
 function sending(message){
  const found=SENDING.find(([rule])=>rule.test(clean(message)));
  return steps(found?found[1]:[['Vérifiez que le serveur répond.',...SERVER],['Relisez l’état du poste avant une nouvelle demande.',...HOSTS],['Vérifiez le client WAPT de ce PC.',...CLIENT]])
 }
 const keyOf=row=>row.read===false?'unread':known(row.cause?.key);
 // rows : [{uuid,host,package,version,date,read,cause:{key,certain},line}] pour les seuls paquets en erreur.
 function group(rows){
  const groups=new Map();
  for(const row of list(rows)){
   if(!row||!clean(row.package))continue;
   const key=keyOf(row),id=JSON.stringify([clean(row.package).toLowerCase(),key]);
   let g=groups.get(id);
   if(!g)groups.set(id,g={package:clean(row.package),cause:key,title:title(key),certain:true,rows:[],hosts:new Set(),versions:new Set(),first:null,last:null,sample:null});
   g.rows.push(row);g.hosts.add(clean(row.uuid).toLowerCase()||'?'+clean(row.host));
   if(clean(row.version))g.versions.add(clean(row.version));
   if(row.cause?.certain!==true)g.certain=false;
   if(isNum(row.date)){g.first=g.first===null?row.date:Math.min(g.first,row.date);g.last=g.last===null?row.date:Math.max(g.last,row.date)}
   if(!g.sample&&clean(row.line))g.sample={host:clean(row.host),line:clean(row.line)}
  }
  return [...groups.values()].map(g=>({...g,hosts:g.hosts.size,versions:[...g.versions]}))
   .sort((a,b)=>b.hosts-a.hosts||a.package.localeCompare(b.package,'fr')||a.title.localeCompare(b.title,'fr'))
 }
 // Texte à relire avant copie. L’identifiant et l’adresse n’y figurent que sur demande.
 function digest({host,row,lines,options}={}){
  const h=host||{},r=row||{},on=v=>options?.[v]===true,key=keyOf(r),kept=list(lines).map(clean).filter(Boolean);
  const when=v=>isNum(v)?new Date(v).toLocaleString('fr-FR',{dateStyle:'short',timeStyle:'short'}):'–';
  return ['Poste : '+(clean(h.name)||clean(r.host)||'–'),...(on('uuid')?['UUID : '+(clean(h.uuid)||'–')]:[]),...(on('ip')?['Adresse : '+(clean(h.ip)||'–')]:[]),
   'Paquet : '+(clean(r.package)||'–')+' '+(clean(r.version)||'(version inconnue)'),'État : '+(clean(r.status)||'–')+' · Audit : '+(clean(r.audit)||'–'),'Date : '+when(r.date),
   'Cause probable : '+title(key)+(r.cause?.certain===true||['unread','unknown'].includes(key)?'':' (à confirmer)'),
   ...(kept.length?['Lignes reconnues :',...kept.slice(-10).map(l=>'- '+l)]:['Aucune ligne reconnue dans le journal.']),
   ...(kept.length>10?[kept.length-10===1?'1 ligne plus ancienne omise.':kept.length-10+' lignes plus anciennes omises.']:[])].join('\n')
 }
 window.wxErreurs=Object.freeze({title,advice,sending,group,digest,keys:Object.freeze(Object.keys(CAUSES))})
})();
