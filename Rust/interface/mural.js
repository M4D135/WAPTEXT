;(()=>{
 'use strict';
 // Écran mural : défilement des tableaux et taille des cartes. Aucun accès au DOM ni au serveur.
 // L’âge du relevé vient de wxFraicheur et de wxFormat : une seule source pour les dates.
 const periodOf=s=>Number.isInteger(s)&&s>=5&&s<=600?s*1000:null;

 // Parmi les grilles dont la carte fait au moins 240 × 160, celle dont le plus petit côté est le plus grand.
 // Aucune ne convient : une seule colonne, et fits à faux.
 function scale(input={}){
  const {width,height,count}=input||{};
  if(!Number.isFinite(width)||!Number.isFinite(height)||width<=0||height<=0||!Number.isInteger(count)||count<1)return{columns:0,rows:0,cardWidth:0,cardHeight:0,fontSize:0,fits:false};
  let best=null,score=-1;
  for(let columns=1;columns<=count;columns++){
   const rows=Math.ceil(count/columns),cardWidth=Math.floor(width/columns),cardHeight=Math.floor(height/rows);
   if(cardWidth<240||cardHeight<160)continue;
   if(Math.min(cardWidth,cardHeight)>score){score=Math.min(cardWidth,cardHeight);best={columns,rows,cardWidth,cardHeight}}
  }
  if(!best){
   const cardHeight=Math.floor(height/count);
   return{columns:1,rows:count,cardWidth:Math.floor(width),cardHeight,fontSize:Math.min(96,Math.round(Math.min(width,cardHeight)/4)),fits:false}
  }
  return{...best,fontSize:Math.min(96,Math.round(score/4)),fits:true}
 }

 function create(input={}){
  const {boards,seconds=20,now=Date.now()}=input||{};
  if(!Array.isArray(boards)||!boards.length)throw new Error('Au moins un tableau.');
  const first=periodOf(seconds);
  if(first===null)throw new Error('Durée entre 5 et 600 secondes.');
  const single=boards.length===1;
  let span=first,index=0,paused=false,rest=first,due=single?null:now+first;
  function view(t,changed){
   if(single)return{index,board:boards[index],left:null,changed:false};
   return{index,board:boards[index],left:paused?Math.ceil(rest/1000):Math.ceil((due-t)/1000),changed}
  }
  function tick(nowValue=Date.now()){
   if(single||paused)return view(nowValue,false);
   const t=nowValue;
   // Une horloge remise en arrière ne doit pas figer le défilement.
   if(due-t>span)due=t+span;
   if(t<due)return view(t,false);
   // Une avance ne rattrape qu’un tableau : une veille ne doit pas sauter tout le défilement.
   index=(index+1)%boards.length;due=t+span;
   return{index,board:boards[index],left:span/1000,changed:true}
  }
  function move(nowValue,delta){
   if(single)return view(nowValue,false);
   index=(index+delta+boards.length)%boards.length;
   const t=nowValue;
   if(paused)rest=span;else due=t+span;
   return{index,board:boards[index],left:span/1000,changed:true}
  }
  function next(nowValue=Date.now()){return move(nowValue,1)}
  function previous(nowValue=Date.now()){return move(nowValue,-1)}
  function pause(nowValue=Date.now()){
   const t=nowValue;
   if(single||paused)return view(t,false);
   rest=Math.max(0,due-t);paused=true;
   return view(t,false)
  }
  function resume(nowValue=Date.now()){
   const t=nowValue;
   if(single||!paused)return view(t,false);
   due=t+rest;paused=false;
   return view(t,false)
  }
  function set(secondsValue,nowValue=Date.now()){
   const nextSpan=periodOf(secondsValue);
   if(nextSpan===null)throw new Error('Durée entre 5 et 600 secondes.');
   span=nextSpan;
   const t=nowValue;
   if(single)return view(t,false);
   if(paused)rest=span;else due=t+span;
   return view(t,false)
  }
  return Object.freeze({tick,next,previous,pause,resume,set})
 }
 window.wxMural=Object.freeze({create,scale});
})();
