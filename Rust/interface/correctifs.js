;(()=>{
 'use strict';
 // Un correctif Windows dans tout le parc. Un poste lu qui ne cite pas un correctif ne le doit pas :
 // Windows Update ne le lui propose pas. Un poste non lu, lui, reste inconnu.
 const DAY=864e5,STATES=['error','missing','refused','other','reboot','installed'];
 const clean=v=>typeof v==='string'||typeof v==='number'?String(v).trim():'';
 const fold=v=>clean(v).normalize('NFD').replace(/\p{M}/gu,'').toLowerCase().replace(/\s+/g,' ');
 const id=v=>typeof v==='string'?v.trim():'';
 const number=v=>{const m=/^(?:kb)?[\s-]*0*(\d{1,12})$/i.exec(clean(v));return m?'KB'+m[1]:''};
 // Mêmes mots que la fiche du poste. Un texte inconnu n’est ni installé ni manquant.
 const words={installed:['installee','installe','installed','ok','1','true'],reboot:['pending-reboot','reboot-pending','reboot-required','need-reboot','redemarrage attendu'],
  missing:['non installee','not installed','missing','pending','available','downloaded','en attente','absente','to-install','running','installing'],
  refused:['discarded','refused','forbidden','hidden','ecartee','ecarte'],error:['error','erreur','failed','ko']};
 const known=new Map(Object.entries(words).flatMap(([key,list])=>list.map(w=>[w,key])));
 const state=v=>known.get(fold(v).replace(/_/g,'-'))||'other';
 // Deux lignes pour un même poste : la moins favorable compte.
 const worst=(a,b)=>!a||STATES.indexOf(b.state)<STATES.indexOf(a.state)?b:a;

 function list(rows){
  const groups=new Map();let line=0;
  for(const row of Array.isArray(rows)?rows:[]){
   line++;
   const kb=number(row?.kb);if(!kb)continue;
   let g=groups.get(kb);if(!g)groups.set(kb,g=new Map());
   // Sans identifiant, une ligne compte seule : rien ne dit qu’elle double une autre.
   const key=id(row.uuid)||line;g.set(key,worst(g.get(key),{row,state:state(row.status)}))
  }
  return [...groups].map(([kb,by])=>{
   const counts=Object.fromEntries(STATES.map(k=>[k,0])),seen=new Map();
   for(const got of by.values()){
    counts[got.state]++;
    const title=clean(got.row.title);if(title)seen.set(title,(seen.get(title)||0)+1)
   }
   const titles=[...seen].sort((a,b)=>b[1]-a[1]).map(([title])=>title);
   return {kb,title:titles[0]||'',titles,counts}
  }).sort((a,b)=>b.counts.missing-a.counts.missing||b.counts.error-a.counts.error||a.kb.length-b.kb.length||(a.kb<b.kb?-1:1))
 }
 // « 5062553 », « KB5062553 » ou des mots du titre.
 function find(found,text){
  const kb=number(text),wanted=fold(text).split(' ').filter(Boolean);
  if(!wanted.length||!Array.isArray(found))return [];
  return kb?found.filter(r=>r.kb===kb):found.filter(r=>r.titles.some(t=>{const hay=fold(t);return wanted.every(w=>hay.includes(w))}))
 }
 // Chaque poste du parc est rangé une fois. `rows` rend la ligne lue d’un poste, `stray` celles d’aucun poste sûr.
 // `old` recoupe les autres listes : relevé Windows Update trop ancien, ou sans date.
 function detail(kb,rows,hosts,read,at,{now,days=30}){
  const out={...Object.fromEntries(STATES.map(k=>[k,[]])),notApplicable:[],unread:[],unsafe:[],old:[],rows:new Map(),stray:[]};
  const wanted=number(kb),list=Array.isArray(hosts)?hosts:[],count=new Map(),by=new Map();
  if(!wanted)return out;
  for(const h of list){const u=id(h?.uuid);count.set(u,(count.get(u)||0)+1)}
  for(const row of Array.isArray(rows)?rows:[]){
   if(number(row?.kb)!==wanted)continue;
   const u=id(row.uuid);
   if(!u||count.get(u)!==1){out.stray.push(row);continue}
   by.set(u,worst(by.get(u),{row,state:state(row.status)}))
  }
  for(const host of list){
   const u=id(host?.uuid);
   if(!u||count.get(u)!==1){out.unsafe.push(host);continue}
   if(!read?.has?.(u)){out.unread.push(host);continue}
   const got=by.get(u);
   if(got){out[got.state].push(host);out.rows.set(host,got.row)}else out.notApplicable.push(host);
   const when=at?.get?.(u),time=typeof when==='number'?when:Date.parse(when);
   if(!(now-time<=days*DAY))out.old.push(host)
  }
  return out
 }
 window.wxCorrectifs=Object.freeze({states:STATES,list,find,state,detail})
})();
