;(()=>{
 'use strict';
 // Seuils du parc : la seule définition de « ancien », « presque plein » et « en retard ». Postes,
 // Supervision, les analyses et la fiche la lisent ici. Clé : plus petite valeur, plus grande, valeur
 // d’origine. Rust vérifie les mêmes bornes avant d’enregistrer.
 const BOUNDS=/*seuils*/{"contact":[1,3650,30],"inventory":[1,3650,30],"diskPercent":[1,50,10],"diskGib":[1,500,10],"agentParts":[2,4,4]}/*seuils*/;
 const KEYS=Object.keys(BOUNDS),GIB=1024**3;
 const valid=(key,n)=>Number.isInteger(n)&&n>=BOUNDS[key][0]&&n<=BOUNDS[key][1];
 // Une valeur absente ou hors bornes reprend celle d’origine.
 const full=raw=>Object.fromEntries(KEYS.map(k=>[k,valid(k,raw?.[k])?raw[k]:BOUNDS[k][2]]));
 // Ce qui s’enregistre : les seuls seuils changés.
 const changed=values=>Object.fromEntries(KEYS.filter(k=>values[k]!==BOUNDS[k][2]).map(k=>[k,values[k]]));
 let current=full();
 // Nombre de parties du numéro à comparer. Le serveur en donne parfois trois, ses agents quatre.
 const parts=(reference,agentParts=current.agentParts)=>Math.min(String(reference).split('.').length,agentParts===4?Infinity:agentParts);
 const low=(free,size,{diskPercent,diskGib}=current)=>100*free/size<diskPercent||free/GIB<diskGib;
 function set(raw){
  const next=full(raw),before=current;if(KEYS.every(k=>next[k]===current[k]))return;
  current=next;window.dispatchEvent(new CustomEvent('wxThresholds',{detail:before}))
 }
 window.addEventListener?.('wxPrefs',({detail})=>{if(detail&&Object.hasOwn(detail,'thresholds'))set(detail.thresholds)});
 const api={bounds:BOUNDS,valid,full,changed,parts,low,values:()=>({...current})};
 for(const key of KEYS)Object.defineProperty(api,key,{enumerable:true,get:()=>current[key]});
 window.wxSeuils=Object.freeze(api)
})();
