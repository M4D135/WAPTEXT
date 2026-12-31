;(()=>{
 'use strict';
 // Contrôle rapide d’un poste : deux lectures côte à côte, puis un poste sain du même modèle.
 // Les six lignes viennent de Rust. Une lecture inconnue ne compte ni comme bonne ni comme changée.
 const KEYS=['ping','service','disks','memory','clock','boot'];
 const STATES={ok:'Bon',warn:'À vérifier',bad:'En défaut',unknown:'Inconnu'},RANK={ok:0,warn:1,bad:2};
 const clean=v=>typeof v==='string'?v.trim():'';
 const isNum=v=>typeof v==='number'&&Number.isFinite(v);
 const num=n=>n.toLocaleString('fr-FR',{maximumFractionDigits:1});
 const plural=(n,one)=>num(n)+' '+one+(n<2?'':'s');
 const clock=v=>isNum(v)?new Date(v).toLocaleTimeString('fr-FR',{hour:'2-digit',minute:'2-digit'}):'–';
 const known=r=>!!r&&Object.hasOwn(RANK,r.state);
 const line=(check,key)=>(Array.isArray(check?.rows)?check.rows:[]).find(r=>r?.key===key)||null;
 // En dessous de ces écarts, un nombre a bougé sans que cela raconte quoi que ce soit.
 const STEP={disks:.5,memory:1},UNIT={disks:' Gio',memory:' Gio'};

 // Ce qui s’est passé sur une ligne entre deux lectures : état d’abord, valeur ensuite.
 function change(before,after){
  if(!before||!after)return null;
  if(!known(before)||!known(after))return before.state===after.state?null:{kind:'unsure',text:known(after)?'Lue cette fois':'Non lue cette fois'};
  const d=RANK[after.state]-RANK[before.state];
  if(d)return {kind:d<0?'better':'worse',text:(STATES[before.state]+' → '+STATES[after.state]).toLowerCase()};
  // La latence bouge à chaque fois. L’adresse, écrite en tête, non.
  if(after.key==='ping')return clean(before.text).split(' · ')[0]===clean(after.text).split(' · ')[0]?null:{kind:'moved',text:'Autre adresse'};
  if(after.key==='boot'){
   const a=before.values?.['démarrage'],b=after.values?.['démarrage'];
   // Windows arrondit cette date : quelques secondes d’écart ne sont pas un redémarrage.
   return isNum(a)&&isNum(b)&&b-a>60?{kind:'moved',text:'Redémarré entre les deux lectures'}:null
  }
  const step=STEP[after.key];if(!step)return null;
  const moves=[];
  for(const [name,v] of Object.entries(after.values||{})){
   const old=before.values?.[name];
   if(isNum(v)&&isNum(old)&&Math.abs(v-old)>=step)moves.push((after.key==='disks'?name+' ':'')+(v>old?'+':'−')+num(Math.abs(v-old))+UNIT[after.key])
  }
  return moves.length?{kind:'moved',text:moves.join(' · ')}:null
 }
 function compare(before,after){
  const rows=KEYS.map(key=>{const a=line(before,key),b=line(after,key);return {key,before:a,after:b,change:change(a,b)}}).filter(r=>r.after||r.before);
  const count=kind=>rows.filter(r=>r.change?.kind===kind).length;
  const better=count('better'),worse=count('worse'),moved=count('moved'),unsure=count('unsure');
  const parts=[better&&plural(better,'amélioration'),worse&&plural(worse,'dégradation'),moved&&plural(moved,'valeur')+' changée'+(moved<2?'':'s'),unsure&&plural(unsure,'ligne')+' lue'+(unsure<2?'':'s')+' une seule fois'].filter(Boolean);
  return {rows,better,worse,moved,unsure,text:before?parts.join(' · ')||'Aucun changement depuis la lecture précédente':''}
 }
 // Verdict proposé, jamais imposé : le technicien garde le dernier mot.
 function verdict(check){
  const rows=KEYS.map(k=>line(check,k)).filter(Boolean),of=state=>rows.filter(r=>r.state===state);
  const bad=of('bad'),warn=of('warn'),lost=rows.filter(r=>!known(r));
  const names=list=>list.map(r=>r.title).join(', ');
  if(!rows.length)return {state:'unknown',text:'Aucune lecture'};
  if(bad.length)return {state:'bad',text:'En défaut : '+names(bad)};
  if(warn.length)return {state:'warn',text:'À vérifier : '+names(warn)};
  if(lost.length)return {state:'unknown',text:'Rien d’anormal dans ce qui a été lu. Non lu : '+names(lost)};
  return {state:'ok',text:'Les six lectures sont bonnes'}
 }

 // Contrôles de la séance. Rien n’est écrit sur le disque. Une fiche garde ses deux dernières lectures.
 function book({max=200}={}){
  const hosts=new Map();
  const id=h=>clean(h?.uuid).toLowerCase()||clean(h?.fqdn||h?.name).toLowerCase();
  const model=c=>(clean(c?.maker)+'\n'+clean(c?.model)).toLowerCase();
  return {
   add(host,check){
    const key=id(host);if(!key||!Array.isArray(check?.rows))return null;
    const old=hosts.get(key);hosts.delete(key);
    const item={host:{uuid:clean(host.uuid),name:clean(host.name)||clean(host.fqdn)},current:check,previous:old?.current||null,note:''};
    hosts.set(key,item);while(hosts.size>max)hosts.delete(hosts.keys().next().value);
    return item
   },
   get:host=>hosts.get(id(host))||null,
   mark(host,note){const item=hosts.get(id(host));if(!item||!['','ok','todo'].includes(note))return false;item.note=note;return true},
   // Le plus récent des postes du même modèle dont les six lignes sont bonnes.
   reference(host){
    const key=id(host),mine=hosts.get(key);if(!mine||!clean(mine.current.model))return null;
    return [...hosts].reverse().find(([k,v])=>k!==key&&model(v.current)===model(mine.current)&&verdict(v.current).state==='ok')?.[1]||null
   },
   forget(host){return hosts.delete(id(host))},clear(){hosts.clear()},get size(){return hosts.size}
  }
 }
 const NOTES={ok:'Vérifié',todo:'À revoir'};
 // Texte pour un ticket : pas d’adresse IP, sauf si le technicien la demande.
 function text(item,{address=false}={}){
  if(!item?.current)return '';
  const diff=compare(item.previous,item.current),out=['Contrôle rapide de '+(item.host.name||'poste non nommé')+(NOTES[item.note]?' · '+NOTES[item.note]:'')];
  for(const r of diff.rows){
   if(!r.after)continue;
   const value=r.key==='ping'&&!address?clean(r.after.text).replace(/^\S+ · /,''):clean(r.after.text);
   out.push(clock(r.after.at)+' · '+r.after.title+' : '+value+' ('+(STATES[r.after.state]||STATES.unknown).toLowerCase()+')'+(r.change?' · '+r.change.text:''))
  }
  out.push(verdict(item.current).text);if(item.previous)out.push(diff.text);
  return out.join('\n')
 }
 window.wxControle={KEYS:Object.freeze([...KEYS]),STATES:Object.freeze({...STATES}),compare,verdict,book,text}
})();
