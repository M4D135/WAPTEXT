;(()=>{
 'use strict';
 // Une file qui n’avance plus : un constat à vérifier, jamais une purge. L’agent peut dater ses tâches sans
 // fuseau : son heure n’est alors pas comparable, seules deux lectures faites par ce PC mesurent une durée.
 const MIN=60000,HOUR=60*MIN,DAY=24*HOUR;
 const clean=v=>typeof v==='string'?v.trim():'';
 const plural=(n,one,many=one+'s')=>n.toLocaleString('fr-FR')+' '+(n<2?one:many);
 const span=ms=>ms<MIN?'moins d’une minute':ms<HOUR?Math.floor(ms/MIN)+' min':ms<2*DAY?Math.floor(ms/HOUR)+' h':Math.floor(ms/DAY)+' jours';
 const zoned=v=>/(?:z|[+-]\d\d:?\d\d)$/i.test(clean(v))?Date.parse(clean(v)):NaN;
 const label=t=>[clean(t.kind)||'Tâche',clean(t.package)].filter(Boolean).join(' · ');
 const same=(a,b)=>!!a&&!!b&&a.id===b.id&&a.created===b.created;
 // Une ligne masquée de plus prouve que l’agent écrit encore, même si elle ne s’affiche pas.
 const trace=t=>JSON.stringify([t.progress??null,t.journal?.lines||[],t.journal?.omitted||0]);
 const unpublished=q=>[q.running,...['pending','errors','done','cancelled'].flatMap(k=>q[k]||[])].filter(t=>t?.journal&&!t.journal.lines?.length).length;

 // « mark » est le relevé depuis lequel rien n’a bougé : à garder et à redonner à la lecture suivante.
 function read(mark,current,{now=Date.now(),minutes=30,stall=10}={}){
  if(!current||!Array.isArray(current.pending)||!Number.isFinite(current.at))return {state:'unknown',title:'File non lue',detail:'Aucun relevé exploitable.',task:null,unpublished:0,certain:false,mark:null};
  if(mark?.uuid!==current.uuid)mark=null;
  const task=current.running||null,first=current.pending[0]||null,count=current.counts?.pending??current.pending.length;
  const out=(state,title,detail,more={})=>({state,title,detail,task,unpublished:unpublished(current),certain:true,mark:current,...more});
  if(!task&&!count)return out('empty','File vide','Aucune tâche en cours ni en attente.');
  const before=task?mark?.running:mark&&!mark.running?mark.pending[0]:null,now1=task||first;
  const still=same(before,now1)&&trace(before)===trace(now1),held=still?current.at-mark.at:0,kept=still?{mark}:{};
  if(!task){
   const text=plural(count,'tâche')+' en attente, aucune en cours';
   return held>=stall*MIN?out('frozen','File bloquée probable',text+' depuis '+span(held)+'.',kept):out('waiting','File en attente',text+'.',kept)
  }
  if(held>=stall*MIN)return out('frozen','File gelée probable',label(task)+' : aucun progrès observé depuis '+span(held)+'.',kept);
  if(same(before,task)&&!still)return out('busy','Travail en cours',label(task)+' avance.');
  const age=now-zoned(task.started);
  if(age>=minutes*MIN)return out('frozen','File gelée probable',label(task)+' : en cours depuis '+span(age)+'.',kept);
  return out('busy','Travail en cours',label(task)+(age>=0?' : en cours depuis '+span(age)+'.':' : début non vérifiable, l’heure du poste n’est pas connue.'),{certain:age>=0,...kept})
 }
 // Oui, non ou inconnu. Une donnée qui n’a pas été lue ne vaut jamais « non ».
 function checklist({reachable=null,contact=null,service=null,file=null,catalog=null,client=null,now=Date.now()}={}){
  const row=(key,title,value,yes,no,none='Non lu')=>Object.freeze({key,title,state:value===true?'ok':value===false?'no':'unknown',text:value===true?yes:value===false?no:none});
  const age=Number.isFinite(contact)?now-contact:NaN,dated=age>=-10*MIN,since='Il y a '+span(Math.max(0,age));
  return [row('reachable','Poste joignable',reachable,'Joignable','Hors ligne'),
   row('contact','Contact de moins de 24 heures',dated?age<DAY:null,since,since,Number.isFinite(contact)?'Date dans le futur':'Inconnu'),
   row('service','Service WAPT du poste',service,'Démarré','Arrêté'),
   row('file','File de l’agent',file===true||null,'Lue','','Non lue'),
   row('catalog','Paquet au catalogue',catalog,'Présent','Absent'),
   row('client','Client WAPT de ce PC',client,'Prêt','Absent ou incomplet','Non vérifié')]
 }
 window.wxAttente=Object.freeze({read,checklist,span})
})();
