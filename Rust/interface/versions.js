;(()=>{
 'use strict';
 // Ce qui sépare deux versions d’un tableau de Supervision, et le brouillon à reprendre. Rust garde les versions (tableaux.rs).
 // Deux objets égaux s’écrivent pareil, quel que soit l’ordre de leurs champs.
 const flat=v=>JSON.stringify(v,(_,x)=>x&&typeof x==='object'&&!Array.isArray(x)?Object.fromEntries(Object.entries(x).sort(([a],[b])=>a<b?-1:1)):x);
 const same=(a,b)=>flat(a)===flat(b),named=x=>'« '+x.title+' »';
 const FIELDS=[['title','titre'],['metric','indicateur'],['section','section'],['type','forme'],['size','largeur'],['filter','périmètre'],['limit','nombre de lignes'],['threshold','seuil']];
 // Les notes et les critères peuvent contenir des renseignements privés. Seul le champ modifié est nommé.
 const EXTRA=[['note','Note du widget modifiée'],['rule','Règle de seuil modifiée'],['when','Conditions modifiées'],['package','Paquet attendu modifié']];
 const moved=(a,b)=>a.length===b.length&&a.some((x,i)=>x!==b[i]);
 // Du tableau affiché vers la version choisie. `read(champ,valeur)` rend le mot que montre l’éditeur.
 function diff(before,after,read=(_,v)=>v){
  const out=[],change=(k,a,b)=>' : '+[b,a].map(v=>v===null||v===''?'–':read(k,v)).join(' (avant : ')+')';
  if(before.title!==after.title)out.push('Nom du tableau'+change('title',before.title,after.title));
  const old=new Map(before.widgets.map(w=>[w.id,w])),now=new Set(after.widgets.map(w=>w.id));
  for(const w of after.widgets){
   const past=old.get(w.id);
   if(!past)out.push('Widget ajouté : '+named(w));
   else{
    for(const [k,label] of FIELDS)if(past[k]!==w[k])out.push(named(past)+' · '+label+change(k,past[k],w[k]));
    for(const [k,label] of EXTRA)if(!same(past[k],w[k]))out.push(label+' · '+named(past))
   }
  }
  for(const w of before.widgets)if(!now.has(w.id))out.push('Widget retiré : '+named(w));
  const ids=(list,kept)=>list.map(w=>w.id).filter(id=>kept.has(id));
  if(moved(ids(before.widgets,now),ids(after.widgets,old)))out.push('Ordre des widgets modifié');
  // Une diapo n’a pas d’identifiant : elle se retrouve par son titre, dans l’ordre.
  const left=[...before.slides];let whole=true;
  for(const s of after.slides){
   const past=left.findIndex(x=>x.title===s.title);
   if(past<0){out.push('Diapo ajoutée : '+named(s));whole=false}
   else{
    const previous=left.splice(past,1)[0];
    if(!same(previous.items,s.items))out.push('Diapo modifiée : '+named(s));
    if(previous.notes!==s.notes)out.push('Notes de l’orateur modifiées · '+named(s))
   }
  }
  for(const s of left)out.push('Diapo retirée : '+named(s));
  if(whole&&moved(before.slides.map(s=>s.title),after.slides.map(s=>s.title)))out.push('Ordre des diapos modifié');
  return out
 }
 // Une version ancienne peut viser un indicateur disparu. Elle ne se restaure que si la liste est vide.
 function problems(board,known){
  const ids=new Set(),out=[];
  for(const w of board.widgets){
   if(!known.has(w.metric))out.push('Indicateur indisponible : '+named(w));
   if(ids.has(w.id))out.push('Widget en double : '+named(w));
   ids.add(w.id)
  }
  for(const s of board.slides)if(s.items.some(i=>i.kind!=='text'&&i.kind!=='map'&&!ids.has(i.id)))out.push('Diapo '+named(s)+' : un widget placé n’existe plus');
  return out
 }
 // null : rien à reprendre. Sinon `refused` dit pourquoi le brouillon ne se reprend pas, ou reste vide.
 function draft(kept,board,stamp){
  if(kept?.board.id!==board.id||same(kept.board,board))return null;
  return {stamp:kept.stamp,refused:kept.stamp===stamp?'':'Le parc a été relu depuis ce brouillon.'}
 }
 window.wxVersions=Object.freeze({diff,problems,draft})
})();
