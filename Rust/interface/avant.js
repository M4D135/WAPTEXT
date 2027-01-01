;(()=>{
 'use strict';
 // Ce qu’il faut voir avant de projeter ou d’exporter une présentation. Rien n’est corrigé ni bloqué ici.
 const HOUR=3600e3,few=(v,small)=>v>0&&v<small;
 // `empty` décide d’une diapo vide : une carte ou une page de texte n’a aucun widget sans être vide.
 function check(deck,{readAt,now,dirty=false,small=5,maxAge=24*HOUR,empty=s=>!s.items.length}){
  const out=[],add=(key,text,level='warn',slide=null,widget=null)=>out.push({key,text,level,slide,widget});
  if(!Number.isFinite(readAt))add('undated','La date du relevé est inconnue.');
  else if(now-readAt>maxAge)add('old','Le relevé date de plus de '+Math.round(maxAge/HOUR)+' heures.');
  if(dirty)add('unsaved','La composition n’est pas enregistrée.');
  const widgets=new Map(deck.widgets.map(w=>[w.id,w]));
  deck.slides.forEach((s,i)=>{
   const on='Diapo '+(i+1)+(s.title.trim()?' « '+s.title.trim()+' »':'');
   if(empty(s))return add('empty',on+' : vide.','warn',i);
   for(const {id,kind} of s.items){
    // Un texte ou une carte n’a ni mesure ni échéance.
    if(kind)continue;
    const w=widgets.get(id),say=(key,text,level)=>add(key,on+' · '+(w?.title||'Widget')+' : '+text,level,i,id);
    if(!w)say('missing','absent du tableau.');
    else if(w.value===null)say('unread','source indisponible.');
    else if(w.type!=='number'&&!w.rows.length)say('blank','aucune donnée.');
    else if(w.expired)say('expired','mesure expirée.');
    // Une mesure indépendante n’est pas un effectif. La légende donne souvent la part en pourcentage d’un vrai effectif. Zéro n’en désigne personne.
    else if(!w.raw&&[w.value,...(w.type==='number'?[]:w.rows.map(r=>r.value))].some(v=>few(v,small)))say('few','moins de '+small+' postes sur une valeur.','info')
   }
  });
  return out
 }
 // Une présentation entièrement vide garde sa première diapo.
 function withoutEmpty(slides,empty=s=>!s.items.length){
  const kept=slides.filter(s=>!empty(s)),list=kept.length?kept:slides.slice(0,1);
  return {slides:list,removed:slides.length-list.length}
 }
 window.wxAvant=Object.freeze({check,withoutEmpty})
})();
