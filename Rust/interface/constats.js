;(()=>{
 'use strict';
 // « Ce qui cloche » sur un poste, à partir de données déjà lues. Aucun score : chaque constat
 // nomme sa valeur, sa source et sa date, et mène à l’écran qui permet d’agir.
 const HOUR=3600000,DAY=24*HOUR,GIB=1024**3;
 const clean=v=>typeof v==='string'||typeof v==='number'?String(v).trim():'';
 const fold=v=>clean(v).normalize('NFD').replace(/\p{M}/gu,'').toLowerCase().replace(/\s+/g,' ');
 const time=v=>typeof v==='number'?(Number.isFinite(v)?v:null):v?(n=>Number.isFinite(n)?n:null)(window.wxFormat?window.wxFormat.instant(v)?.time??NaN:Date.parse(v)):null;
 const number=n=>n.toLocaleString('fr-FR',{maximumFractionDigits:1});
 const several=(n,word)=>number(n)+' '+word+(n<2?'':'s');
 const when=(now,t)=>{const h=Math.floor((now-t)/HOUR);return h<1?'il y a moins d’une heure':h<48?'il y a '+several(h,'heure'):'il y a '+several(Math.floor(h/24),'jour')};
 const lists={
  bad:['error','erreur','failed','failure','echec'],warn:['warning','avertissement'],late:['to-upgrade','a mettre a jour','mise a jour'],
  busy:['running','pending','init','in-progress','en cours','en attente','upgrading','installing'],ok:['ok','up-to-date','a jour']
 };
 const status=v=>{const s=fold(v).replace(/_/g,'-');return Object.keys(lists).find(k=>lists[k].includes(s))||''};
 // Segment par segment : 2.6.1.9 est plus ancienne que 2.6.1.17765.
 function order(a,b,parts=Infinity){
  const read=v=>/^\d{1,9}(?:\.\d{1,9}){1,5}$/.test(clean(v))?clean(v).split('.').map(Number):null,x=read(a),y=read(b);
  if(!x||!y)return null;
  for(let i=0;i<Math.min(parts,Math.max(x.length,y.length));i++)if((x[i]||0)!==(y[i]||0))return (x[i]||0)<(y[i]||0)?-1:1;
  return 0
 }
 // Une seule règle pour la fiche et la carte du disque.
 const room=d=>{const share=100*d.free/d.size,free=d.free/GIB;return !window.wxSeuils.low(d.free,d.size)?'ok':share<3||free<2?'bad':'warn'};
 const system=drives=>(Array.isArray(drives)?drives:[]).find(d=>d?.system===true)||(Array.isArray(drives)?drives:[]).find(d=>/^c:?$/i.test(clean(d?.name)))||null;

 // Correctifs lus pour un poste, comptés par état. Un code non reconnu reste inconnu, jamais installé.
 // WAPT ne dit pas si un redémarrage est attendu : la réponse reste vide. « total » distingue une liste
 // vide, où WAPT n’a rien communiqué, d’une liste sans rien en attente.
 const patches={installed:['installee','installe','installed','ok','1','true'],pending:['non installee','not installed','missing','pending','available','downloaded','en attente','absente','to-install','running','installing'],
  error:lists.bad,discarded:['discarded','refused','forbidden','hidden','ecartee']};
 const patch=v=>{const s=fold(v).replace(/_/g,'-');return Object.keys(patches).find(k=>patches[k].includes(s))||'unknown'};
 function updates(rows){
  const got={total:rows.length,pending:0,installed:0,unknown:0,error:0,discarded:0,reboot:null};
  for(const row of rows)got[patch(row?.status)]++;
  return got
 }

 // L’annuaire donne l’emplacement du compte. Seule l’unité qui le contient se compare.
 const parent=v=>clean(v).replace(/^cn=(?:\\.|[^,\\])*,\s*(?=(ou|cn|dc)=)/i,'');
 // La virgule échappée d’un nom d’unité n’est pas un séparateur : l’échappement est gardé.
 const unit=v=>fold(v).replace(/\s*(?<!\\),\s*/g,',');
 // Un chemin sans domaine d’un côté ne prouve pas deux emplacements différents.
 const rooted=v=>/(^|,)\s*dc=/i.test(clean(v));
 // true, false, ou null quand on ne peut pas conclure.
 const sameUnit=(a,b)=>!clean(a)||!clean(b)?null:unit(a)===unit(b)||(rooted(a)&&rooted(b)?false:null);

 // failing : paquets en erreur, si leur liste a été lue. reference : version d’agent à atteindre, et d’où elle vient.
 // Sans source, c’est la version la plus répandue.
 function list({host,card=null,extended=null,updates=null,failing=null,reference='',from='',now=Date.now()}){
  const {contact:late,inventory:old}=window.wxSeuils;
  const h=host||{},wapt='Relevé WAPT',wide='Inventaire de l’agent',ad='Active Directory',wu='Windows Update';
  const contact=time(h.contact),inventory=time(h.inventory),seen=contact===null?null:now-contact;
  // Au-delà de dix minutes d’avance, l’horloge du poste est en cause.
  const ahead=t=>t-now>10*60000;
  const online=h.reachable===true||['joignable','ok','true','online','connected'].includes(fold(h.reachable));
  const offline=h.reachable===false||['hors ligne','injoignable','false','offline','disconnected','unreachable'].includes(fold(h.reachable));
  const checks=[],go=(label,view)=>({label,view});
  // « needed » : sans cette valeur, on ne peut pas dire que le poste va bien.
  const add=(key,title,state,value,source,at=null,link=null,needed=true)=>checks.push(Object.freeze({key,title,state,value,source,at,go:link,needed}));

  if(!clean(h.uuid)||h.uuidIssue)add('identity','Identité','bad','UUID à vérifier',wapt,null,go('Voir dans Postes','Postes'));
  else add('identity','Identité','ok','UUID unique',wapt);

  const state=status(h.status),queue=go('Ouvrir la file','tracking');
  const names=(failing||[]).filter(clean),some=names.slice(0,3).join(', ')+(names.length>3?' et '+several(names.length-3,'autre'):'');
  if(state==='bad'||names.length)add('status','État WAPT','bad',names.length?'Erreur sur '+some:'Erreur',wapt,contact,queue);
  else if(state==='warn')add('status','État WAPT','warn','Avertissement',wapt,contact,queue);
  else if(state==='late')add('status','État WAPT','warn','À mettre à jour',wapt,contact,queue);
  else if(state==='busy')add('status','État WAPT','info','En cours ou en attente',wapt,contact,queue);
  else if(state==='ok')add('status','État WAPT','ok','À jour',wapt,contact);
  else add('status','État WAPT','unknown',clean(h.status)?'Code non reconnu : '+clean(h.status):'Inconnu',wapt,null,queue);

  const ping=go('Vérifier la connexion','Ping');
  if(contact===null)add('contact','Dernier contact','unknown','Inconnu',wapt,null,ping);
  else if(ahead(contact))add('contact','Dernier contact','warn','Date dans le futur',wapt,contact,ping);
  else add('contact','Dernier contact',seen<=DAY?'ok':seen<=late*DAY?'info':seen<=3*late*DAY?'warn':'bad',when(now,contact),wapt,contact,seen<=DAY?null:ping);
  // Hors ligne n’est pas une anomalie : un portable éteint l’est aussi.
  add('reachable','Connexion',online?'ok':offline?'info':'unknown',online?'Joignable':offline?'Hors ligne':'Inconnue',wapt,contact,online?null:ping,false);

  const audit=status(h.audit),look=go('Ouvrir l’inventaire','Inventaire'),packs=go('Voir les paquets','packages');
  if(audit==='bad')add('audit','Audit','bad','Erreur',wapt,null,packs);
  else if(audit==='warn'||audit==='late')add('audit','Audit','warn','Avertissement',wapt,null,packs);
  else if(audit==='ok')add('audit','Audit','ok','Conforme',wapt);
  else add('audit','Audit','unknown',clean(h.audit)?'Code non reconnu : '+clean(h.audit):'Aucun audit reçu',wapt,null,packs,false);

  // Un poste qui a parlé depuis aurait dû renvoyer son inventaire. Sinon l’inventaire a l’âge du contact.
  if(inventory===null)add('inventory','Inventaire','unknown','Date inconnue',wapt,null,look);
  else if(ahead(inventory))add('inventory','Inventaire','warn','Date dans le futur',wapt,inventory,look);
  else if(contact!==null&&!ahead(contact)&&contact-inventory>DAY)add('inventory','Inventaire','warn','Contact '+(seen<=DAY?'récent':'plus récent')+', inventaire '+when(now,inventory).replace('il y a ','vieux de '),wapt,inventory,look);
  else add('inventory','Inventaire',now-inventory<=DAY?'ok':now-inventory<=old*DAY?'info':'warn',when(now,inventory),wapt,inventory,now-inventory<=old*DAY?null:look);

  const cmp=order(h.version,reference,window.wxSeuils.parts(clean(reference)));
  if(cmp===null)add('agent','Agent WAPT','unknown',clean(h.version)||'Version inconnue',wapt,null,null,!clean(h.version)||!!clean(reference));
  else if(cmp<0)add('agent','Agent WAPT','warn',clean(h.version)+(from?', en retard sur '+clean(reference)+'. '+from:', la version la plus répandue est '+clean(reference)),wapt,null,go('Client WAPT','ClientWapt'));
  else add('agent','Agent WAPT','ok',clean(h.version),wapt);

  const measured=time(extended?.measured),disk=system(extended?.drives),fetch=extended?null:go('Lire l’inventaire','Inventaire');
  if(!disk||!(disk.size>0)||typeof disk.free!=='number')add('disk','Disque système','unknown',extended?'Non mesuré':'Inventaire non lu',wide,measured,fetch,false);
  else{
   const share=100*disk.free/disk.size,free=disk.free/GIB,tone=room(disk);
   add('disk','Disque système',tone,number(free)+' Gio libres sur '+number(disk.size/GIB)+' ('+number(share)+' %)',wide,measured,tone==='ok'?null:look)
  }
  const boot=time(extended?.boot),restart=go('Préparer un redémarrage','Reboot');
  if(updates?.reboot===true)add('boot','Redémarrage','warn','Attendu par Windows Update',wu,boot,restart);
  else if(boot===null)add('boot','Redémarrage','unknown',extended?'Date inconnue':'Inventaire non lu',wide,measured,fetch,false);
  else if(ahead(boot))add('boot','Redémarrage','warn','Date dans le futur',wide,boot,look);
  else add('boot','Redémarrage',now-boot>30*DAY?'warn':'ok','Dernier démarrage '+when(now,boot),wide,boot,now-boot>30*DAY?restart:null);

  if(updates?.total===0)add('updates','Correctifs Windows','unknown','Aucun correctif communiqué par WAPT',wu,time(updates.at),go('Ouvrir Windows Update','updates'),false);
  else if(updates&&Number.isFinite(updates.pending)){
   // Un correctif au code inconnu empêche de dire qu’il n’en reste aucun.
   const failed=updates.error||0,odd=updates.unknown||0,more=[failed&&failed+' en erreur',odd&&several(odd,'état')+(odd<2?' inconnu':' inconnus')].filter(Boolean);
   add('updates','Correctifs Windows',failed||updates.pending>0?'warn':odd?'unknown':'ok',[updates.pending>0?several(updates.pending,'correctif')+' en attente':failed||odd?'':'Aucun en attente',...more].filter(Boolean).join(', '),wu,time(updates.at),failed||odd||updates.pending>0?go('Ouvrir Windows Update','updates'):null,false)
  }else add('updates','Correctifs Windows','unknown','Non lus',wu,null,go('Lire Windows Update','updates'),false);

  const compare=[];
  if(!card)add('directory','Compte ordinateur','unknown','Non lu',ad,null,go('Ouvrir l’onglet Annuaire','Annuaire'),false);
  else{
   const read=time(card.at),open=go('Ouvrir la fiche','Annuaire');
   if(card.Enabled===false)add('directory','Compte ordinateur',online||seen!==null&&seen<7*DAY?'bad':'info','Désactivé dans l’annuaire'+(online?' alors que le poste répond':''),ad,read,open);
   else if(card.Enabled===true)add('directory','Compte ordinateur','ok','Actif dans l’annuaire',ad,read);
   else add('directory','Compte ordinateur','unknown','État non lu',ad,read,open,false);
   const row=(key,title,a,b,same)=>compare.push({key,title,wapt:clean(a)||'–',ad:clean(b)||'–',same:clean(a)&&clean(b)?same(a,b):null}),by=norm=>(a,b)=>norm(a)===norm(b);
   const short=v=>fold(v).split('.')[0].replace(/\$$/,'');
   const os=v=>fold(v).replace(/^microsoft /,'').replace(/\bprofessionnel\b|\bprofessional\b/,'pro').replace(/\bentreprise\b/,'enterprise').replace(/\bfamille\b/,'home');
   row('name','Nom',h.name||h.fqdn,card.Name||card.DNS,by(short));
   row('unit','Unité',parent(h.ou),parent(card.DN),sameUnit);
   row('system','Système',h.os,card.OS,by(os));
   // Un compte désactivé contredit un poste qui répond encore. Un compte actif ne prouve rien d’un poste muet.
   compare.push({key:'active',title:'Activation',wapt:contact===null?'–':'Contact '+when(now,contact),ad:card.Enabled===true?'Actif':card.Enabled===false?'Désactivé':'–',
    same:contact===null||typeof card.Enabled!=='boolean'?null:card.Enabled?seen<=late*DAY||null:seen<7*DAY?false:null});
   compare.push({key:'changed',title:'Modification',wapt:h.inventory??'',ad:card.Changed??'',same:null,type:'date'})
  }
  const rank={bad:0,warn:1,unknown:2};
  const findings=checks.filter(c=>c.state in rank&&(c.state!=='unknown'||c.needed)).map((c,i)=>[c,i]).sort((a,b)=>rank[a[0].state]-rank[b[0].state]||a[1]-b[1]).map(([c])=>c);
  return {findings,checks,compare}
 }
 window.wxConstats=Object.freeze({list,order,system,room,patch,updates,parent,sameUnit})
})();
