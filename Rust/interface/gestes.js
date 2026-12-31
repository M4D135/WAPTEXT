;(()=>{
 'use strict';
 // Registre des gestes. Le clic droit, le bouton Intervenir, Ctrl + K et la prise d’appel lisent
 // cette seule liste. Un geste ouvre un écran ou une confirmation. Aucun n’envoie rien lui-même.
 const kinds=Object.freeze({host:'poste',installed:'paquet d’un poste',account:'compte',group:'groupe',ou:'unité',site:'site',package:'paquet'});
 const list=[],text=v=>typeof v==='string'&&!!v.trim();
 // title  : ce que fait le geste, points de suspension s’il ouvre une saisie ou une confirmation.
 // words  : verbes compris par Ctrl + K. Sans verbe, le geste reste dans les menus.
 // feature: clés de Fonctionnalités et vues nécessaires. Une seule coupée retire le geste.
 // shown  : le geste a un sens pour cette cible. reason : il en a un, mais il manque quelque chose.
 // menu   : false pour un geste absent du clic droit, trop long sinon. Il reste ailleurs.
 // danger : modifie quelque chose. Le geste reste après les autres et passe par sa confirmation.
 function add(on,id,{title,icon='',group='',words=[],feature=[],danger=false,menu=true,shown=()=>true,reason=()=>'',run}={}){
  const features=[].concat(feature),known=text(group)||typeof group==='function'||group==='';
  if(!Object.hasOwn(kinds,on)||!text(id)||!text(title)||!known||typeof run!=='function'||![...features,...words].every(text)||
   list.some(g=>g.on===on&&g.id===id))throw new Error('Geste refusé · '+on+' · '+id);
  list.push(Object.freeze({on,id,title,icon,group,danger,menu,shown,reason,run,words:Object.freeze([...words]),features:Object.freeze(features)}))
 }
 const enabled=g=>g.features.every(key=>window.wxFeatures?.can(key)!==false);
 // Un module chargé plus tard complète un groupe existant sans le couper en deux. L’ordre des
 // groupes ne dépend ni de la cible ni des fonctions coupées : un geste garde sa place.
 function of(on,target){
  const mine=list.filter(g=>g.on===on),groups=[...new Set(mine.map(g=>g.group))];
  return mine.filter(g=>enabled(g)&&g.shown(target))
   .sort((a,b)=>groups.indexOf(a.group)-groups.indexOf(b.group)||a.danger-b.danger)
   .map(g=>({...g,group:typeof g.group==='function'?g.group(target):g.group,reason:g.reason(target)||''}))
 }
 window.wxGestes=Object.freeze({kinds,add,of,all:()=>list.filter(enabled)})
})();
