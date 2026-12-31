;(()=>{
 'use strict';
 // Verbes de Ctrl + K : « ping pc-01 », « pc-01 ping », « dév c.martin ». Des lectures possibles, jamais un départ.
 const clean=v=>typeof v==='string'||typeof v==='number'?String(v).trim():'';
 const list=v=>Array.isArray(v)?v:[];
 const fold=v=>clean(v).normalize('NFD').replace(/\p{M}/gu,'').toLowerCase().replace(/\s+/g,' ');
 function read(text,catalog){
  const typed=clean(text).split(/\s+/).filter(Boolean),plain=typed.map(fold),out=[];
  list(catalog).forEach((verb,at)=>{
   let best=null;
   for(const name of [verb.title,...list(verb.aliases)]){
    const n=fold(name).split(' ').filter(Boolean),k=n.length;
    if(!k||k>plain.length)continue;
    for(const start of new Set([0,plain.length-k])){
     const part=plain.slice(start,start+k),head=part.slice(0,-1).every((w,i)=>w===n[i]),last=part.at(-1);
     if(!head||last!==n.at(-1)&&(last.length<3||!n.at(-1).startsWith(last)))continue;
     const found={verb,rest:[...typed.slice(0,start),...typed.slice(start+k)].join(' '),exact:last===n.at(-1),size:k,at};
     if(!best||found.exact&&!best.exact||found.exact===best.exact&&k>best.size)best=found
    }
   }
   if(best)out.push(best)
  });
  return out.sort((a,b)=>b.exact-a.exact||b.size-a.size||a.at-b.at).map(({verb,rest,exact})=>({verb,rest,exact}))
 }
 window.wxVerbes=Object.freeze({read})
})();
