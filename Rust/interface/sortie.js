;(()=>{
 'use strict';
 // Avant de sortir un poste du parc : ce qui a été lu, et ce qui montre qu’il sert encore.
 // Lecture seule : le module ne conclut jamais qu’un poste peut être supprimé.
 const HOUR=3600000,DAY=24*HOUR,FRESH=7*DAY,PRIVATE='Fichier privé : contient le nom du poste et de la personne';
 const clean=v=>typeof v==='string'||typeof v==='number'?String(v).replace(/[\u0000-\u001f\u007f-\u009f]/g,' ').trim():'';
 const time=v=>typeof v==='number'?(Number.isFinite(v)?v:null):clean(v)?(n=>Number.isFinite(n)?n:null)(window.wxFormat?window.wxFormat.instant(v)?.time??NaN:Date.parse(v)):null;
 const several=(n,word)=>n.toLocaleString('fr-FR')+' '+word+(n<2?'':'s');
 const ago=(now,t)=>{const h=Math.floor((now-t)/HOUR);return h<1?'il y a moins d’une heure':h<48?'il y a '+several(h,'heure'):'il y a '+several(Math.floor(h/24),'jour')};
 const full=t=>new Date(t).toLocaleString('fr-FR',{dateStyle:'short',timeStyle:'short'});
 const day=t=>new Date(t).toLocaleDateString('fr-FR',{day:'numeric',month:'long',year:'numeric'});

 function build({host=null,hardware=null,ad=null,adError='',queue=null,warranty,note}={},{now=Date.now()}={}){
  const h=host||{},rows=[],warnings=[];
  // Une donnée absente se lit « Inconnu » et se compte.
  const add=(key,label,value,state='ok',{hint='',view=null}={})=>rows.push(Object.freeze({key,label,value:value||'Inconnu',state:value?state:'unknown',hint,view}));
  const warn=text=>warnings.push(text);

  const name=clean(h.name)||clean(h.fqdn);
  add('name','Nom',name||'Inconnu',name?'ok':'unknown',{view:'Postes'});
  const dns=clean(h.fqdn),other=clean(ad?.DNS),differ=dns&&other&&dns.toLowerCase()!==other.toLowerCase();
  add('dns','Nom DNS',dns||other,differ?'warn':'ok',{hint:differ?'L’annuaire indique '+other:'',view:'Annuaire'});
  if(!clean(h.uuid)||h.uuidIssue){add('uuid','UUID',clean(h.uuid)||'Absent','warn',{hint:'Absent, invalide ou présent sur plusieurs fiches',view:'Postes'});warn('Identité à vérifier : ce poste ne peut pas être visé avec certitude')}
  else add('uuid','UUID',clean(h.uuid),'ok',{view:'Postes'});

  const contact=time(h.contact),inventory=time(h.inventory),age=contact===null?null:now-contact;
  if(age===null)add('contact','Dernier contact','Inconnu','unknown',{hint:'Aucune date reçue',view:'Résumé'});
  else if(age<-10*60000)add('contact','Dernier contact','Date dans le futur','unknown',{hint:'L’horloge du poste ou du serveur est à vérifier',view:'Résumé'});
  else{add('contact','Dernier contact',ago(now,contact),age<FRESH?'warn':'ok',{hint:full(contact),view:'Résumé'});if(age<FRESH)warn('Ce poste sert encore : dernier contact '+ago(now,contact))}
  add('inventory','Dernier inventaire',inventory===null?'Inconnu':ago(now,Math.min(now,inventory)),inventory===null?'unknown':'ok',{hint:inventory===null?'':full(inventory),view:'Matériel'});
  // Sans relevé matériel lu, le modèle vient du relevé du parc.
  add('model','Modèle',[clean(hardware?.system_manufacturer),clean(hardware?.system_productname)||clean(h.model)].filter(Boolean).join(' '),'ok',{view:'Matériel'});
  add('serial','Numéro de série',clean(hardware?.serial_nr),'ok',{hint:hardware?'':'Inventaire du poste non lu',view:'Matériel'});
  add('status','État WAPT',!clean(h.status)?'':window.wxFormat?window.wxFormat.state(h.status,'host').text:clean(h.status),'ok',{view:'Paquets'});

  if(!queue)add('queue','File de l’agent','','unknown',{hint:'Relevé incomplet ou non lu',view:'File et journaux'});
  else{
   const {running=0,pending=0,errors=0}=queue;
   add('queue','File de l’agent',[running?several(running,'tâche')+' en cours':'',pending?several(pending,'tâche')+' en attente':'',errors?several(errors,'erreur'):''].filter(Boolean).join(' · ')||'Vide',running||pending?'warn':'ok',{hint:'Vue du serveur WAPT',view:'File et journaux'});
   if(running||pending)warn('Des tâches WAPT attendent encore sur ce poste')
  }

  const user=clean(h.user),open=user&&h.reachable===true;
  add('user','Dernier utilisateur observé',user&&user+' · relevé WAPT',open?'warn':'ok',{view:'Utilisateurs'});
  if(open)warn('Le poste répond encore. Dernier utilisateur observé : '+user);

  const read={hint:'',view:'Annuaire'};
  if(!ad)add('directory','Objet d’annuaire','','unknown',{...read,hint:clean(adError)||'Annuaire non lu'});
  else if(ad.Enabled===true){add('directory','Objet d’annuaire','Actif','warn',{...read,hint:clean(ad.DN)});warn('Le compte du poste est encore actif dans l’annuaire')}
  else if(ad.Enabled===false)add('directory','Objet d’annuaire','Désactivé','ok',{...read,hint:clean(ad.DN)});
  else add('directory','Objet d’annuaire','','unknown',{...read,hint:ad.Partial?'Lecture partielle':'État non lu'});

  // La date seule. Un champ vide ne prouve pas l’absence de LAPS : le compte n’a peut-être pas le droit de la voir.
  const until=time(ad?.LapsExpires);
  add('laps','Mot de passe LAPS',until===null?'':(until>now?'Expire le ':'Expiré depuis le ')+day(until),'ok',{hint:until!==null?'Date seule. Le mot de passe ne se lit pas ici.':ad?.LegacyLapsExpires?'Ancien LAPS seulement, expiration le '+day(time(ad.LegacyLapsExpires))+'. Ancien format, lecture seule.':ad?'Aucune date LAPS visible avec ce compte':'Annuaire non lu',view:'Laps'});

  // Le dernier jour compte, comme dans le registre. « undefined » : registre non lu.
  const end=time(warranty?.end),runs=end!==null&&end+DAY>now;
  add('warranty','Garantie',!warranty?'Inconnue':[end===null?'Fin inconnue':runs?'Jusqu’au '+day(end):'Terminée depuis le '+day(end),clean(warranty.serial)].filter(Boolean).join(' · '),!warranty||end===null?'unknown':runs?'warn':'ok',{hint:warranty?'Registre tenu sur ce PC'+(warranty.linked?', retrouvée par l’UUID de la fiche':''):warranty===undefined?'Registre des garanties non lu':clean(hardware?.serial_nr)?'Rien dans le registre des garanties':hardware?'Numéro de série absent de l’inventaire':'Numéro de série non lu',view:'Matériel'});
  if(runs)warn('La garantie court jusqu’au '+day(end));
  add('note','Note',note===undefined?'Inconnue':note?[clean(note.label),clean(note.text)].filter(Boolean).join(' · '):'Aucune',note===undefined?'unknown':'ok',{view:'Résumé'});

  const unread=rows.filter(r=>r.state==='unknown').length,ready=!unread&&!warnings.length;
  return {title:'Dossier de sortie · '+(name||'poste inconnu'),rows,warnings,unread,ready,
   verdict:ready?'Rien de ce qui a été lu ne montre que ce poste sert encore.':[warnings.length?several(warnings.length,'point')+' à vérifier':'',unread?several(unread,'donnée')+(unread>1?' inconnues':' inconnue'):''].filter(Boolean).join(' · ')}
 }
 const states={ok:'Lu',warn:'À vérifier',unknown:'Inconnu'};
 const table=f=>[[PRIVATE,'','',''],['Donnée','Valeur','État','Remarque'],...f.rows.map(r=>[r.label,r.value,states[r.state],r.hint]),...f.warnings.map(w=>['Avertissement',w,states.warn,''])];
 window.wxSortie=Object.freeze({build,table,states,PRIVATE})
})();
