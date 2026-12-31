;(()=>{
 'use strict';
 // Ce qui domine sur un site, le lot des seuls postes en signal et la tendance entre deux relevés.
 // Reçoit les lignes du tableau de bord. Un état absent reste inconnu : il ne compte ni en signal ni en bon état.
 const DAY=86400000,clean=v=>String(v??'').trim(),number=v=>typeof v==='number'&&Number.isFinite(v);
 const uuid=r=>clean(r?.h?.uuid).toLowerCase();
 const LABELS={error:'Erreur WAPT',upgrade:'À mettre à jour',contact:'Contact ancien'};
 // Erreur, mise à jour en attente ou contact ancien. Un poste éteint n’est pas un signal à lui seul.
 function signal(row,{now,days=30}={}){
  const reasons=[];
  if(row?.error===true)reasons.push('error');
  if(row?.upgrade===true)reasons.push('upgrade');
  const dated=number(row?.contact)&&number(now);
  if(dated&&now-row.contact>days*DAY)reasons.push('contact');
  return {on:reasons.length>0,reasons,unknown:!reasons.length&&(!clean(row?.status)||!dated)}
 }
 // Un identifiant porté par deux postes ne désigne personne.
 function unique(rows){
  const found=new Map();
  for(const r of rows){const id=uuid(r);if(id)found.set(id,found.has(id)?null:r)}
  return found
 }
 // Par paquet quand les échecs ont été lus, sinon par motif. `failures` vaut null tant qu’ils ne le sont pas.
 // Un poste compte une fois par cause, et le total compte les postes en signal, pas les causes.
 function site(rows,failures,when){
  const causes=new Map(),packages=new Map(),seen=unique(rows);
  const add=(key,label,row,name='')=>{
   const cause=causes.get(key)||{key,label,package:name,hosts:[]};
   if(cause.hosts.at(-1)!==row)cause.hosts.push(row);causes.set(key,cause)
  };
  for(const f of failures||[]){
   const row=seen.get(clean(f?.uuid).toLowerCase()),name=clean(f?.package);
   if(row&&name)packages.set(row,(packages.get(row)||new Set()).add(name))
  }
  let signals=0,unknown=0;
  for(const row of rows){
   const {on,reasons,unknown:open}=signal(row,when),names=packages.get(row);
   if(open)unknown++;
   if(!on&&!names)continue;
   signals++;
   // Un paquet en échec dit mieux que « Erreur » ce qu’il faut corriger.
   if(names)for(const name of names)add('package:'+name,name,row,name);
   for(const r of reasons)if(r!=='error'||!names)add(r,LABELS[r],row)
  }
  const order=[...causes.values()].sort((a,b)=>b.hosts.length-a.hosts.length||!!b.package-!!a.package||a.label.localeCompare(b.label,'fr'));
  const first=order[0],dominant=first&&first.hosts.length>1&&first.hosts.length*3>=signals?first:null;
  return {causes:order,dominant,signals,unknown,unread:!failures}
 }
 // Le lot ne garde que les postes en signal. Un état inconnu se compte à part, il n’est pas écarté sans le dire.
 function batch(rows,when){
  const out={kept:[],dropped:[],unknown:[]};
  for(const row of new Set(rows)){const s=signal(row,when);out[s.on?'kept':s.unknown?'unknown':'dropped'].push(row)}
  return out
 }
 // Deux relevés complets, dans l’ordre. L’âge du contact se juge à la date de chaque relevé.
 function trend(before,after,days){
  const whole=r=>r?.complete===true&&number(r.at)&&Array.isArray(r.rows);
  if(!whole(before)||!whole(after)||before.at>=after.at)return null;
  const old=unique(before.rows),now=unique(after.rows),sites=new Map();
  const at=row=>{
   const key=clean(row.site);
   if(!sites.has(key))sites.set(key,{site:key,appeared:[],gone:[],stayed:[],unknown:[],arrived:[],left:[]});
   return sites.get(key)
  };
  for(const row of after.rows){
   const id=uuid(row),past=old.get(id);
   // Sans identifiant sûr des deux côtés, le poste ne se compare pas.
   if(now.get(id)!==row||past===null){at(row).unknown.push(row);continue}
   if(!past){at(row).arrived.push(row);continue}
   const a=signal(past,{now:before.at,days}),b=signal(row,{now:after.at,days});
   if(a.unknown||b.unknown)at(row).unknown.push(row);
   else if(a.on||b.on)at(row)[a.on&&b.on?'stayed':b.on?'appeared':'gone'].push(row)
  }
  for(const row of before.rows)if(old.get(uuid(row))===row&&!now.has(uuid(row)))at(row).left.push(row);
  return [...sites.values()].sort((a,b)=>a.site.localeCompare(b.site,'fr',{numeric:true}))
 }
 window.wxCauses=Object.freeze({labels:Object.freeze(LABELS),signal,site,batch,trend})
})();
