;(()=>{
 'use strict';
 // Chronologie d’un poste : ce que la console a déjà lu, remis dans l’ordre, avec sa source.
 // Deux dates proches restent deux dates. Aucune cause n’est déduite.
 const MIN=60000;
 const clean=v=>typeof v==='string'||typeof v==='number'?String(v).trim():'';
 const isNum=v=>typeof v==='number'&&Number.isFinite(v);
 const list=v=>Array.isArray(v)?v:[];
 const join=(...parts)=>parts.map(clean).filter(Boolean).join(' · ');
 const when=v=>new Date(v).toLocaleString('fr-FR',{dateStyle:'short',timeStyle:'short'});
 const failed=v=>/^(error|erreur|ko|bad|failed)$/i.test(clean(v)),pending=v=>/^(init|download|pending|running|installing|upgrading|removing|retry)$/i.test(clean(v));
 // `tracking` ouvre la fenêtre « File et journaux WAPT » du poste. `diagnostic` relit ses journaux Windows
 // dans la Boîte à outils, sur le sujet `kind`. Les autres vues sont des pages.
 const go=(label,view,kind)=>Object.freeze({label,view,...(kind?{kind}:{})});
 const GO={host:go('Vérifier la connexion','Ping'),package:go('Ouvrir la file et les journaux du paquet','tracking'),update:go('Ouvrir les journaux de Windows Update','diagnostic','WindowsUpdate'),event:go('Ouvrir les journaux Windows','diagnostic','Fiabilite'),
  journal:go('Ouvrir le suivi des opérations','Operations'),change:go('Voir dans Postes','Postes'),card:go('Ouvrir la fiche','Annuaire')};
 const SOURCES=[['host','Relevé WAPT'],['packages','Paquets WAPT'],['updates','Windows Update'],['events','Journaux Windows'],['journal','Gestes WAPTEXT'],['previous','Relevé précédent'],['card','Active Directory']];
 const NAMES=Object.fromEntries(SOURCES);
 // Un même numéro sert à plusieurs applications : la source de l’événement compte autant que lui.
 const EVENTS=[
  [41,/kernel-power/i,'Arrêt brutal','bad'],[6008,/eventlog/i,'Arrêt brutal','bad'],[1001,/bugcheck|systemerrorreporting/i,'Redémarrage après une erreur système','bad'],
  [1074,/user32/i,'Arrêt ou redémarrage demandé','info'],[1000,/application error/i,'Plantage d’une application','warn'],[1002,/application hang/i,'Application bloquée','warn'],
  [19,/windowsupdateclient/i,'Correctif installé','ok'],[20,/windowsupdateclient/i,'Échec d’un correctif','warn']
 ];
 const RESULTS={verified:['vérifié','ok'],accepted:['accepté','info'],refused:['refusé','bad'],unknown:['résultat à vérifier','warn']};
 const FIELDS=[['name','Nom'],['fqdn','Nom DNS'],['ip','Adresse'],['user','Utilisateur'],['version','Version de l’agent'],['ou','Unité'],['os','Système']];
 const uuid=r=>clean(r?.uuid).toLowerCase();
 // Deux valeurs connues et différentes. Une liste d’adresses ou de personnes dans un autre ordre n’a pas changé.
 const fold=(key,v)=>{const s=clean(v).toLowerCase();return ['ip','user'].includes(key)?s.split(/\s*,\s*/).sort().join():s};
 const changes=(before,after)=>FIELDS.filter(([key])=>clean(before?.[key])&&clean(after?.[key])&&fold(key,before[key])!==fold(key,after[key])).map(([key,label])=>({label,before:clean(before[key]),after:clean(after[key])}));

 // Une source absente, refusée ou lue restent trois réponses. `note` : ce qui manque dans une source.
 // `read` : date du relevé courant.
 // `previous` : le relevé d’avant, ou la suite des changements constatés, chacun avec ses deux dates.
 function build({host=null,packages=null,updates=null,events=null,journal=null,previous=null,card=null,now=Date.now(),read=now}={}){
  const given={host,packages,updates,events,journal,previous,card},rows=[],count={};let undated=0;
  const push=(source,kind,at,title,detail,level,more)=>{
   if(!isNum(at)){undated++;return}
   rows.push({at,kind,title,detail,source:NAMES[source],level,go:GO[kind],from:source,...more})
  };
  // Un jour sans heure reste un jour.
  const day=known=>known===true?{dayOnly:true}:{};
  if(host){
   if(isNum(host.contact))push('host','host',host.contact,'Dernier contact',clean(host.reachable),'info',day(host.contactDay));
   if(isNum(host.inventory))push('host','host',host.inventory,'Dernier inventaire','','info',day(host.inventoryDay))
  }
  for(const p of list(packages?.rows)){
   const [title,level]=failed(p?.status)?['Installation en erreur','bad']:pending(p?.status)?['Installation en cours','info']:['Paquet installé','ok'];
   push('packages','package',p?.date,title,join(clean(p?.name)+' '+clean(p?.version),p?.audit&&'audit '+clean(p.audit)),level,{...day(p?.dayOnly),pkg:clean(p?.name)})
  }
  for(const u of list(updates?.rows))push('updates','update',u?.date,failed(u?.status)?'Échec d’un correctif':'Correctif Windows',join(u?.name,u?.version,u?.status),failed(u?.status)?'warn':'ok',day(u?.dayOnly));
  for(const e of list(events?.rows)){
   const code=clean(e?.code),known=EVENTS.find(([id,rule])=>String(id)===code&&rule.test(clean(e.source)));
   push('events','event',e?.at,known?known[2]:'Événement '+(code||'sans numéro'),join(e?.label,known&&'événement '+code,e?.source),known?known[3]:'info',known&&[19,20].includes(known[0])?{go:GO.update}:{})
  }
  for(const j of list(journal?.rows)){
   const [text,level]=Object.hasOwn(RESULTS,j?.state)?RESULTS[j.state]:RESULTS.unknown;
   push('journal','journal',j?.at,clean(j?.action)||'Geste',join(j?.target,text,j?.detail),level)
  }
  // Même UUID des deux côtés, sinon ce n’est pas prouvé être le même poste.
  const older=[].concat(previous??[]).filter(p=>isNum(p?.at));
  for(const p of older){
   const next=p.next||host,seen=isNum(p.read)?p.read:read;
   if(uuid(next)&&uuid(p.row)===uuid(next))for(const c of changes(p.row,next))
    push('previous','change',seen,c.label+' modifié'+(['Adresse','Version de l’agent','Unité'].includes(c.label)?'e':''),c.before+' → '+c.after+' · constaté entre le '+when(p.at)+' et le '+when(seen),'info')
  }
  if(isNum(card?.Created))push('card','card',card.Created,'Fiche créée dans l’annuaire','','info');
  if(isNum(card?.Changed))push('card','card',card.Changed,'Fiche modifiée dans l’annuaire','','info');

  const merged=new Map();
  for(const r of rows){
   count[r.from]=(count[r.from]||0)+1;
   const key=JSON.stringify([r.kind,r.title,r.detail,Math.floor(r.at/MIN)]),same=merged.get(key);
   if(same){same.times++;same.at=Math.max(same.at,r.at)}
   else{const {from,...line}=r;merged.set(key,{...line,times:1})}
  }
  const all=[...merged.values()].sort((a,b)=>b.at-a.at),days=[],late=all.filter(r=>r.at>now+10*MIN);
  const today=new Date(now),midnight=back=>new Date(today.getFullYear(),today.getMonth(),today.getDate()-back).getTime();
  for(const r of all){
   if(r.at>now+10*MIN)continue;
   const d=new Date(r.at),start=new Date(d.getFullYear(),d.getMonth(),d.getDate()).getTime();
   if(days.at(-1)?.start!==start)days.push({start,title:start>=midnight(0)?'Aujourd’hui':start===midnight(1)?'Hier':
    d.toLocaleDateString('fr-FR',{weekday:'long',day:'numeric',month:'long',...(d.getFullYear()===today.getFullYear()?{}:{year:'numeric'})}),rows:[]});
   days.at(-1).rows.push(r)
  }
  if(late.length)days.push({start:null,title:'Dates à vérifier',rows:late});
  const state=key=>given[key]?.state==='denied'?'denied':(['host','card'].includes(key)?given[key]:key==='previous'?older.length:Array.isArray(given[key]?.rows))?'read':'missing';
  return {days,total:all.length,undated,sources:SOURCES.map(([key,title])=>({key,title,state:state(key),count:count[key]||0,note:clean(given[key]?.note)}))}
 }
 // Mêmes lignes, rien n’est relu ni recalculé.
 function filter(result,{kinds=null,levels=null,since=null}={}){
  const days=list(result?.days).map(d=>({...d,rows:d.rows.filter(r=>(!kinds||kinds.includes(r.kind))&&(!levels||levels.includes(r.level))&&(!isNum(since)||r.at>=since))})).filter(d=>d.rows.length);
  return {...result,days,total:days.reduce((n,d)=>n+d.rows.length,0)}
 }
 const line=r=>join(r.dayOnly?new Date(r.at).toLocaleDateString('fr-FR'):when(r.at),r.title+(r.times>1?' ×'+r.times:''),r.detail,r.source);
 function text(result,{max=60}={}){
  const rows=list(result?.days).flatMap(d=>d.rows),left=rows.length-max;
  return [...rows.slice(0,max).map(line),...(left>0?[left===1?'1 ligne plus ancienne omise.':left+' lignes plus anciennes omises.']:[]),
   ...list(result?.sources).filter(s=>s.state!=='read'||s.note).map(s=>s.title+' : '+(s.state==='read'?'':s.state==='denied'?'accès refusé. ':'non lu. ')+clean(s.note)).map(clean),'Des dates proches ne prouvent pas une cause.'].join('\n')
 }
 window.wxChronologie=Object.freeze({build,changes,filter,line,text})
})();
