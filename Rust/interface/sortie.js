;(()=>{
 'use strict';
 // Avant de sortir un poste du parc : ce qui a été lu, et ce qui montre qu’il sert encore.
 // Lecture seule : le module ne conclut jamais qu’un poste peut être supprimé.
 const HOUR=3600000,DAY=24*HOUR,FRESH=7*DAY,PRIVATE='Fichier privé : contient le nom du poste et de la personne';
 const clean=v=>typeof v==='string'||typeof v==='number'?String(v).replace(/[\u0000-\u001f\u007f-\u009f]/g,' ').trim():'';
 const time=v=>typeof v==='number'?(Number.isFinite(v)?v:null):clean(v)?(n=>Number.isFinite(n)?n:null)(window.wxFormat?window.wxFormat.instant(v)?.time??NaN:Date.parse(v)):null;
 const several=(n,word)=>n.toLocaleString('fr-FR')+' '+word+(n<2?'':'s');
 const ago=(now,t)=>{const h=Math.floor((now-t)/HOUR);return h<1?'il y a moins d’une heure':h<48?'il y a '+several(h,'heure'):'il y a '+several(Math.floor(h/24),'jour')};
 const day=t=>new Date(t).toLocaleDateString('fr-FR',{day:'numeric',month:'long',year:'numeric'});
 const services={running:'En cours',stopped:'Arrêté',paused:'En pause'};

 function build({host=null,ad=null,laps=null,queue=null,service=null,warranty=null,note=null}={},{now=Date.now()}={}){
  const h=host||{},rows=[],warnings=[];
  // « needed » : sans cette donnée, rien ne permet de dire que le poste ne sert plus. Un poste éteint ne donne ni sa
  // file ni son service : leur absence se voit, sans bloquer.
  const add=(key,label,value,state='ok',{hint='',view=null,needed=false}={})=>rows.push(Object.freeze({key,label,value:value||'–',state,hint,view,needed}));
  const warn=text=>warnings.push(text);

  const name=clean(h.name)||clean(h.fqdn);
  add('name','Nom',name||'Inconnu',name?'ok':'unknown',{view:'Postes',needed:true});
  const dns=clean(h.fqdn),other=clean(ad?.DNS),differ=dns&&other&&dns.toLowerCase()!==other.toLowerCase();
  add('dns','Nom DNS',dns||other,differ?'warn':'ok',{hint:differ?'L’annuaire indique '+other:'',view:'Annuaire'});
  if(!clean(h.uuid)||h.uuidIssue){add('uuid','UUID',clean(h.uuid)||'Absent','warn',{hint:'Absent, invalide ou présent sur plusieurs fiches',view:'Postes',needed:true});warn('Identité à vérifier : ce poste ne peut pas être visé avec certitude')}
  else add('uuid','UUID',clean(h.uuid));

  const contact=time(h.contact),inventory=time(h.inventory),age=contact===null?null:now-contact;
  if(age===null)add('contact','Dernier contact','Inconnu','unknown',{hint:'Aucune date reçue',view:'Postes',needed:true});
  else if(age<-10*60000)add('contact','Dernier contact','Date dans le futur','unknown',{hint:'L’horloge du poste ou du serveur est à vérifier',view:'Postes',needed:true});
  else{add('contact','Dernier contact',ago(now,contact),age<FRESH?'warn':'ok');if(age<FRESH)warn('Ce poste sert encore : dernier contact '+ago(now,contact))}
  add('inventory','Dernier inventaire',inventory===null?'Inconnu':ago(now,Math.min(now,inventory)),inventory===null?'unknown':'ok',{view:'Inventaire'});
  add('status','État WAPT',window.wxFormat?window.wxFormat.state(h.status,'host').text:clean(h.status));

  if(!queue)add('queue','File de l’agent','Non lue','unknown',{hint:'Lisible seulement quand le poste répond',view:'tracking'});
  else{
   const waiting=queue.counts?.pending??queue.pending?.length??0,running=!!queue.running,failed=queue.counts?.errors??queue.errors?.length??0;
   add('queue','File de l’agent',[running?'1 tâche en cours':'',waiting?several(waiting,'tâche')+' en attente':'',failed?several(failed,'erreur'):''].filter(Boolean).join(' · ')||'Vide',running||waiting?'warn':'ok',{view:'tracking'});
   if(running||waiting)warn('Des tâches WAPT attendent encore sur ce poste')
  }

  const user=clean(h.user),open=user&&h.reachable===true;
  add('user','Dernier utilisateur observé',user?user+' · relevé WAPT':'Aucun dans le relevé',open?'warn':'ok',{view:'Postes'});
  if(open)warn('Une session semble ouverte : '+user);

  const read={hint:'',view:'Annuaire',needed:true};
  if(!ad)add('directory','Objet d’annuaire','Non lu','unknown',read);
  else if(ad.missing===true)add('directory','Objet d’annuaire','Absent de l’annuaire');
  else if(ad.Enabled===true){add('directory','Objet d’annuaire','Actif','warn',{...read,hint:clean(ad.DN)});warn('Le compte du poste est encore actif dans l’annuaire')}
  else if(ad.Enabled===false)add('directory','Objet d’annuaire','Désactivé','ok',{...read,hint:clean(ad.DN)});
  else add('directory','Objet d’annuaire','État inconnu','unknown',{...read,hint:ad.Partial?'Lecture partielle':'État non lu'});

  // Seuls l’état et la date sont repris. Un autre champ, mot de passe compris, n’entre pas dans le dossier.
  const until=time(laps?.expires),known={known:'Connu'+(until===null?'':', expire le '+day(until)),absent:'Aucun dans l’annuaire'}[laps?.state];
  add('laps','Mot de passe LAPS',known||(laps?.state==='denied'?'Lecture refusée':'Non lu'),known?'ok':'unknown',{hint:known?'':'À vérifier avant de retirer l’objet d’annuaire',view:'Laps',needed:true});

  const at=time(service?.at),running=service?.state==='running';
  add('service','Service WAPT',service?(services[service.state]||'Inconnu')+(at===null?'':', lu '+ago(now,Math.min(now,at))):'Non lu',service&&services[service.state]?(running?'warn':'ok'):'unknown',{view:'Service'});
  if(running)warn('Le poste répond : son service WAPT est en cours');

  const end=time(warranty?.end);
  add('warranty','Garantie',!warranty?'Non renseignée':[end===null?'Fin inconnue':end>now?'Jusqu’au '+day(end):'Terminée depuis le '+day(end),clean(warranty.serial)].filter(Boolean).join(' · '),end>now?'warn':'ok',{view:'Inventaire'});
  if(end>now)warn('La garantie court jusqu’au '+day(end));
  add('note','Note',note?[clean(note.label),clean(note.text)].filter(Boolean).join(' · '):'Aucune','ok',{view:'Postes'});

  const unread=rows.filter(r=>r.needed&&r.state==='unknown').length,ready=!unread&&!warnings.length;
  return {title:'Dossier de sortie · '+(name||'poste inconnu'),rows,warnings,unread,ready,
   verdict:ready?'Rien de ce qui a été lu ne montre que ce poste sert encore.':[warnings.length?several(warnings.length,'point')+' à vérifier':'',unread?several(unread,'donnée')+' à lire':''].filter(Boolean).join(' · ')}
 }
 const states={ok:'Lu',warn:'À vérifier',unknown:'Inconnu'};
 const text=f=>[PRIVATE,'',f.title,f.verdict,'',...f.rows.map(r=>r.label+' : '+r.value+(r.hint?' ('+r.hint+')':'')),...(f.warnings.length?['','À vérifier avant de continuer',...f.warnings.map(w=>'· '+w)]:[])].join('\n');
 const table=f=>[[PRIVATE],['Donnée','Valeur','État','Remarque'],...f.rows.map(r=>[r.label,r.value,states[r.state],r.hint]),...f.warnings.map(w=>['Avertissement',w,states.warn,''])];
 window.wxSortie=Object.freeze({build,text,table})
})();
