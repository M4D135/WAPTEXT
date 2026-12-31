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
 // effect : titre sous lequel le clic droit range le geste. « read » montre ou copie, « edit » prépare un
 //          changement, « danger » interrompt quelqu’un. Sans effet, le geste garde le titre de son groupe.
 const EFFECTS={read:'Lecture',edit:'Modification',danger:'Danger'},RECENT='Récemment utilisés',used=[];
 function add(on,id,{title,icon='',group='',words=[],feature=[],danger=false,effect='',menu=true,shown=()=>true,reason=()=>'',run}={}){
  const features=[].concat(feature),known=text(group)||typeof group==='function'||group==='';
  if(!Object.hasOwn(kinds,on)||!text(id)||!text(title)||!known||effect&&!Object.hasOwn(EFFECTS,effect)||typeof run!=='function'||![...features,...words].every(text)||
   list.some(g=>g.on===on&&g.id===id))throw new Error('Geste refusé · '+on+' · '+id);
  // Un geste employé depuis n’importe quel écran devient récent. La cible, elle, n’est pas retenue.
  const go=target=>{const key=on+' '+id,i=used.indexOf(key);if(i>=0)used.splice(i,1);used.unshift(key);return run(target)};
  list.push(Object.freeze({on,id,title,icon,group,danger,effect,menu,shown,reason,run:go,words:Object.freeze([...words]),features:Object.freeze(features)}))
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
 // Le clic droit : les derniers gestes d’abord, puis lire, modifier, le reste, et le danger à la fin. Un geste
 // récent garde aussi sa place dans la liste. Un geste dangereux ne vient jamais en tête, sous la souris.
 function menu(on,target){
  const all=of(on,target).filter(g=>g.menu),risky=g=>g.danger||g.effect==='danger',under=(gestures,group)=>gestures.map(g=>({...g,group}));
  const last=all.length>8&&window.wxFeatures?.can('menuRecent')!==false?used.map(key=>all.find(g=>on+' '+g.id===key&&!risky(g)&&!g.reason)).filter(Boolean).slice(0,3):[];
  return [...under(last,RECENT).map(g=>({...g,recent:true})),...['read','edit'].flatMap(k=>under(all.filter(g=>g.effect===k&&!risky(g)),EFFECTS[k])),
   ...all.filter(g=>!g.effect&&!risky(g)),...under(all.filter(risky),EFFECTS.danger)]
 }
 window.wxGestes=Object.freeze({kinds,add,of,menu,all:()=>list.filter(enabled)})
})();
