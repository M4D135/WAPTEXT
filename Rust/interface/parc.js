;(()=>{
 'use strict';
 // Les listes prêtes du parc, une seule fois : Postes en fait des raccourcis, Supervision des
 // indicateurs, Analyse des cartes. Chacune est une recherche de Postes, donc le nombre affiché et
 // la liste ouverte sortent du même calcul. Aucune ne coche, n’envoie ni ne conseille quoi que ce soit.
 const clean=v=>String(v??'').trim(),limits=window.wxAnalyses.limits;
 const wide='D’après le relevé étendu.';
 const support=[['depasse','Dépassée','Windows sans support','Fin de support passée. Aucun correctif gratuit n’arrive plus.'],['30j','30 jours au plus','Support · 30 jours au plus','Support terminé dans 30 jours au plus.'],
  ['90j','31 à 90 jours','Support · 31 à 90 jours','Support terminé dans 31 à 90 jours.'],['180j','91 à 180 jours','Support · 91 à 180 jours','Support terminé dans 91 à 180 jours.'],
  ['inconnu','Inconnue','Support inconnu','Version absente du relevé ou de la table. Ce poste n’est classé dans aucune échéance.']];
 const S=window.wxSeuils,days=n=>window.wxFormat.plural(n,'jour');
 // Refaite quand un seuil change : la recherche écrite dit toujours la valeur employée.
 const make=()=>Object.freeze([
  ['erreurs','Erreurs joignables','statut:erreur connexion:joignable','Paquets en erreur sur un poste qui répond.'],
  ['contact','Contact ancien','contact:>'+S.contact+'j','Aucun échange avec le serveur depuis plus de '+days(S.contact)+'.'],
  ['agent','Agent en retard','agent:[retard]','Agent WAPT plus ancien que la version de référence.'],
  ['inventaire','Sans inventaire','inventaire:[absent]','Aucun inventaire reçu.'],
  ['inventaire-ancien','Inventaire ancien','inventaire:>'+S.inventory+'j','Dernier inventaire reçu il y a plus de '+days(S.inventory)+'.'],
  ...support.map(([mark,choice,name,help])=>['support-'+mark,name,'support:['+mark+']',help+' '+wide,{pick:'support',group:'Fin de support',choice,first:mark==='depasse'}]),
  ['disque','Disque presque plein','disque:[plein]','Moins de '+limits.diskPercent+' % ou de '+limits.diskGib+' Gio libres sur le disque système. '+wide],
  ['memoire','Mémoire faible','memoire:[faible]','Moins de '+limits.memoryGib+' Gio de mémoire installée. '+wide],
  ['age','Matériel ancien','age:[ancien]','Âge estimé d’au moins '+limits.ageYears+' ans, d’après la date du BIOS ou d’installation de Windows. '+wide],
  ...[15,30,60].map(days=>['demarrage-'+days+'j','Sans redémarrage depuis '+days+' jours','demarrage:>'+days+'j','Dernier démarrage il y a plus de '+days+' jours. '+wide,{pick:'demarrage',group:'Dernier démarrage',choice:'plus de '+days+' jours',first:days===30}]),
  ['windowsupdate','Redémarrage Windows Update','redemarrage:[windowsupdate]','Windows Update ou une mise à jour de composants Windows attend un redémarrage. Donné par l’agent WAPT 2.7. '+wide],
  ['redemarrage','Redémarrage en attente','redemarrage:[attendu]','Attendu par Windows ou par un paquet, quel que soit le motif. '+wide],
  ['ecarts','Écarts de site','ecart:[present]','Le nom et l’unité ne désignent pas le même site.']
 ].map(([id,name,query,help,more={}])=>Object.freeze({id,key:'livree:'+id,name,query,help,extended:help.endsWith(wide),...more})));
 let lists=make();
 window.addEventListener('wxThresholds',()=>{lists=make()});
 const of=id=>lists.find(l=>l.id===id)||null;
 const screen=()=>window.wxPostes?.screen;

 // Rend les postes, ou la raison pour laquelle personne ne peut le dire. Jamais une liste vide à la place.
 function read(query){
  const s=screen();if(!s?.snapshot())return {rows:null,error:'Aucun parc chargé.',need:''};
  const {conditions,error,need}=s.champs.engine.read(query);
  return error?{rows:null,error,need}:{rows:s.rows().filter(s.champs.engine.matcher(conditions)),error:'',need:''}
 }

 // --- Version de l’agent à atteindre : le dépôt s’il a été lu, sinon le serveur, sinon rien.
 // Le relevé lui-même ne sert jamais de référence : un parc entier en retard paraîtrait à jour.
 let depot=null,shown='';
 const natural=new Intl.Collator('fr',{numeric:true}).compare,valid=v=>/^\d{1,9}(?:\.\d{1,9}){1,5}$/.test(v);
 function newest(packages){
  let best=null;
  for(const p of Array.isArray(packages)?packages:[]){
   const name=clean(p?.name).toLowerCase(),version=clean(p?.version).replace(/-\d+$/,'');
   if(/^(?:[a-z0-9]+-)?waptupgrade$/.test(name)&&valid(version)&&(!best||natural(version,best.version)>0))best={version,name}
  }
  return best
 }
 // Le serveur donne souvent « 2.6.1 », sans la suite : ses agents 2.6.1 ne se départagent pas, et l’écran le dit.
 const short=v=>v.split('.').length>3?'':'Numéro incomplet : tous les agents '+v+' sont dits à jour, même les plus anciens.';
 function reference(){
  const park=window.wxSource?.current?.();if(!park)return {version:'',source:'',at:'',why:'Aucun parc chargé.'};
  if(depot)return {version:depot.version,source:'Dépôt WAPT · paquet '+depot.name,at:depot.at,why:'',short:short(depot.version)};
  const server=clean(park.serverVersion);
  return valid(server)?{version:server,source:'Version du serveur WAPT',at:clean(park.stamp),why:'',short:short(server)}:
   {version:'',source:'',at:'',why:'Ni le dépôt ni le serveur ne donnent de version lisible.'}
 }
 function settle(){
  const {version}=reference();if(version===shown)return;
  shown=version;window.dispatchEvent(new CustomEvent('wxReference',{detail:version}))
 }
 window.addEventListener('wxCatalog',({detail})=>{const found=newest(detail?.packages);depot=found&&{...found,at:clean(detail.stamp)};settle()});
 window.addEventListener('wxData',settle);
 for(const event of ['wxClear','wxLogout'])window.addEventListener(event,()=>{depot=null;shown='';window.dispatchEvent(new CustomEvent('wxReference',{detail:''}))});

 // --- Indicateurs de Supervision. Même liste, même nombre, avec ce que personne ne sait mesurer.
 const levels=[['ended','Dépassée','depasse'],['d30','30 jours au plus','30j'],['d90','31 à 90 jours','90j'],['d180','91 à 180 jours','180j'],['later','Plus de 180 jours',''],['unknown','Inconnue','inconnu']];
 const indicators=()=>Object.fromEntries([['list-support','Fin de support par échéance'],['list-silence','Postes silencieux par site'],...lists.map(l=>['list-'+l.id,l.name])]);
 const people=n=>window.wxFormat.plural(n,'inconnu'),UNREAD='Relevé étendu non lu.';
 function indicator(metric,hosts){
  const s=screen(),id=metric.slice(5),l=of(id);
  if(!s?.snapshot())return {missing:'Relevé du parc absent.'};
  const wanted=new Set(hosts),mine=s.rows().filter(r=>wanted.has(r.host)),refs=list=>list.map(r=>r.host);
  const kept=query=>{const {rows,error,need}=read(query);return rows?{rows:rows.filter(r=>wanted.has(r.host))}:{missing:need&&!window.wxEtendu?.at?UNREAD:error,need}};
  const from=l?.extended||id==='support'?{source:'Relevé étendu',time:window.wxEtendu?.at,scope:window.wxFormat.plural(mine.length,'poste')}:null;
  if(id==='support'){
   const first=kept('support:[depasse]');if(!first.rows)return first;
   const points=levels.map(([level,label,mark])=>({label,mark,hosts:refs(mine.filter(r=>s.champs.support(r).level===level))})).map(p=>({...p,value:p.hosts.length})).filter(p=>p.value);
   return {value:mine.length,points,hosts:refs(mine),caption:'Échéances d’après la table du '+window.wxSupport.checked.split('-').reverse().join('/'),from}
  }
  if(id==='silence'){
   const groups=window.wxAnalyses.silent(mine,S.contact),unknown=groups.reduce((n,g)=>n+g.unknown,0),rows=groups.flatMap(g=>g.rows);
   return {value:rows.length,points:groups.filter(g=>g.rows.length).map(g=>({label:g.site+' (effectif '+g.total+')',value:g.rows.length,hosts:refs(g.rows)})),hosts:refs(rows),caption:'Sans contact depuis plus de '+days(S.contact)+' · '+people(unknown)}
  }
  if(!l)return {missing:'Source de widget manquante.'};
  const got=kept(l.query);if(!got.rows)return got;
  const field=l.query.split(':')[0],blank=l.extended||id==='agent'||id==='contact'||id==='inventaire-ancien'?read(field+':'+(field==='support'?'[inconnu]':'[absent]')).rows?.filter(r=>wanted.has(r.host)).length??null:null;
  const by=new Map();for(const r of got.rows){const k=r.site||'Non renseigné';by.set(k,[...by.get(k)||[],r.host])}
  return {value:got.rows.length,hosts:refs(got.rows),query:l.query,points:[...by].map(([label,hosts])=>({label,value:hosts.length,hosts})).sort((a,b)=>b.value-a.value||natural(a.label,b.label)),
   denominator:mine.length,note:blank===null?'':people(blank),help:l.help,from}
 }

 window.wxParc=Object.freeze({indicators,indicator,get lists(){return lists},of,read,reference,newest,open:query=>window.wxPostes?.open(query)||false})
})();
