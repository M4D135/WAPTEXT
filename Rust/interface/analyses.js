;(()=>{
 'use strict';
 // Calculs sur le parc déjà chargé : listes à ouvrir dans Postes, jamais un score.
 // Chaque fonction rend les lignes d’origine et compte à part celles qu’on ne peut pas mesurer.
 const HOUR=3600000,DAY=24*HOUR,GIB=1024**3,YEAR=365.25*DAY,SKEW=10*60000,NONE='Non renseigné';
 const clean=v=>typeof v==='string'||typeof v==='number'?String(v).trim():'';
 const time=v=>typeof v==='number'?(Number.isFinite(v)?v:null):v?(n=>Number.isFinite(n)?n:null)(window.wxFormat?window.wxFormat.instant(v)?.time??NaN:Date.parse(v)):null;
 const byName=new Intl.Collator('fr',{numeric:true,sensitivity:'base'}).compare;
 const siteOf=r=>clean(r.site)||NONE;
 const sites=(a,b)=>(a.site===NONE)-(b.site===NONE);
 // Le relevé étendu est rangé par UUID. Une identité partagée ne reçoit aucune mesure.
 function wideOf(rows,extended){
  const seen=new Map(),id=r=>clean(r.uuid).toLowerCase();
  for(const r of rows)seen.set(id(r),(seen.get(id(r))||0)+1);
  return r=>id(r)&&seen.get(id(r))===1&&extended?.get(id(r))||null
 }
 const push=(map,key,value)=>{const list=map.get(key);if(list)list.push(value);else map.set(key,[value])};

 // Versions d’agent face à une référence. Sans référence lisible, personne n’est en retard.
 function agents(rows,reference,agentParts){
  const parse=v=>/^\d{1,9}(?:\.\d{1,9}){1,5}$/.test(clean(v))?clean(v).split('.').map(Number):null;
  const order=(a,b)=>{for(let i=0;i<Math.max(a.length,b.length);i++){const d=(a[i]||0)-(b[i]||0);if(d)return d}return 0};
  const known=parse(reference),ref=known&&known.slice(0,window.wxSeuils.parts(clean(reference),agentParts)),out={reference:known?clean(reference):'',late:[],same:[],newer:[],unknown:[],versions:[]},seen=new Map();
  for(const r of rows){
   const v=parse(r.version);
   if(!v){out.unknown.push(r);continue}
   push(seen,clean(r.version),r);
   // Le serveur 2.6.1 répond « 2.6.1 », ses agents « 2.6.1.17705 » : seule la partie donnée se compare.
   if(ref){const d=order(v.slice(0,ref.length),ref);out[d<0?'late':d?'newer':'same'].push(r)}
  }
  out.versions=[...seen].map(([version,list])=>({version,rows:list})).sort((a,b)=>order(parse(b.version),parse(a.version)));
  return out
 }
 function silent(rows,days,now=Date.now()){
  const groups=new Map(),limit=Math.min(3650,Math.max(1,Math.floor(days)||30))*DAY;
  for(const r of rows){
   const site=siteOf(r);let g=groups.get(site);
   if(!g)groups.set(site,g={site,total:0,unknown:0,oldest:null,rows:[]});
   g.total++;
   if(!Number.isFinite(r.contact)){g.unknown++;continue}
   if(g.oldest===null||r.contact<g.oldest)g.oldest=r.contact;
   if(now-r.contact>limit)g.rows.push(r)
  }
  return [...groups.values()].sort((a,b)=>sites(a,b)||b.rows.length-a.rows.length||byName(a.site,b.site))
 }
 function restarts(rows,extended,days,now=Date.now()){
  const wide=wideOf(rows,extended),out={late:[],measured:0,unknown:0};
  for(const row of rows){
   const boot=time(wide(row)?.boot);
   if(boot===null||boot>now+SKEW){out.unknown++;continue}
   out.measured++;
   if(now-boot>days*DAY)out.late.push({row,boot})
  }
  out.late.sort((a,b)=>a.boot-b.boot);
  return out
 }
 // La date du BIOS avance avec ses mises à jour, celle de Windows avec chaque réinstallation :
 // la plus ancienne des deux approche le mieux l’âge, et dit laquelle elle est.
 function aged(w,now=Date.now()){
  const [found]=[['Date du BIOS',time(w?.bios)],['Installation de Windows',time(w?.osInstalled)]].filter(([,t])=>t!==null&&t<=now).sort((a,b)=>a[1]-b[1]);
  return found?{source:found[0],at:found[1],years:(now-found[1])/YEAR}:null
 }
 const systemDrive=w=>{const list=Array.isArray(w?.drives)?w.drives:[];return list.find(d=>d?.system===true)||list.find(d=>/^c:?$/i.test(clean(d?.name)))||null};
 // Les seuils de toutes les listes « Matériel à renouveler », dits à côté de chaque nombre.
 // La place libre se règle dans Réglages, « Seuils du parc ».
 const LIMITS=Object.freeze({get diskPercent(){return window.wxSeuils.diskPercent},get diskGib(){return window.wxSeuils.diskGib},memoryGib:8,ageYears:5});
 // Windows lit un peu moins que la mémoire achetée : 7,8 Gio pour une barrette de 8 Go.
 const SHARE=.93;
 function hardware(rows,extended,{diskPercent=LIMITS.diskPercent,diskGib=LIMITS.diskGib,memoryGib=LIMITS.memoryGib,ageYears=LIMITS.ageYears}={},now=Date.now()){
  const wide=wideOf(rows,extended),out={disk:[],memory:[],age:[],unknown:{disk:0,memory:0,age:0}};
  for(const row of rows){
   const w=wide(row),measured=time(w?.measured),disk=systemDrive(w);
   if(disk&&disk.size>0&&Number.isFinite(disk.free)){
    const percent=100*disk.free/disk.size;
    if(window.wxSeuils.low(disk.free,disk.size,{diskPercent,diskGib}))out.disk.push({row,value:disk.free,percent,measured,source:'Disque '+clean(disk.name)})
   }else out.unknown.disk++;
   if(w?.memory>0){if(w.memory<memoryGib*SHARE*GIB)out.memory.push({row,value:w.memory,measured,source:'Mémoire vive'})}
   else out.unknown.memory++;
   const old=aged(w,now);
   if(old){if(old.years>=ageYears)out.age.push({row,value:old.years,at:old.at,measured,source:old.source})}
   else out.unknown.age++
  }
  out.disk.sort((a,b)=>a.percent-b.percent);out.memory.sort((a,b)=>a.value-b.value);out.age.sort((a,b)=>b.value-a.value);
  return out
 }
 function models(rows,extended,now=Date.now()){
  const wide=wideOf(rows,extended),groups=new Map();
  for(const r of rows){
   const w=wide(r),model=clean(w?.model)||clean(r.model)||NONE;
   push(groups,model,[r,w])
  }
  return [...groups].map(([model,list])=>{
   const memory=list.map(([,w])=>w?.memory).filter(n=>n>0),bios=list.map(([,w])=>time(w?.bios)).filter(t=>t!==null&&t<=now);
   const edge=(values,pick)=>values.length?values.reduce((a,b)=>pick(a,b)):null;
   return {model,rows:list.map(([r])=>r),memory:{min:edge(memory,Math.min),max:edge(memory,Math.max),known:memory.length},oldest:edge(bios,Math.min),newest:edge(bios,Math.max),dated:bios.length}
  }).sort((a,b)=>(a.model===NONE)-(b.model===NONE)||b.rows.length-a.rows.length||byName(a.model,b.model))
 }
 // Répartition en tranches. Un poste sans mesure a sa propre ligne, il ne rejoint aucune tranche.
 const BANDS={
  memory:{title:'Mémoire',of:w=>w?.memory>0?w.memory/GIB/SHARE:null,steps:[[4,'Moins de 4 Gio'],[8,'4 à 7 Gio'],[16,'8 à 15 Gio'],[32,'16 à 31 Gio'],[Infinity,'32 Gio et plus']]},
  disk:{title:'Place libre sur le disque système',of:w=>{const d=systemDrive(w);return d&&Number.isFinite(d.free)?d.free/GIB:null},steps:[[10,'Moins de 10 Gio'],[25,'10 à 25 Gio'],[50,'25 à 50 Gio'],[100,'50 à 100 Gio'],[Infinity,'100 Gio et plus']]},
  age:{title:'Âge estimé',of:(w,now)=>aged(w,now)?.years??null,steps:[[1,'Moins d’un an'],[3,'1 à 3 ans'],[5,'3 à 5 ans'],[7,'5 à 7 ans'],[Infinity,'7 ans et plus']]}
 };
 function spread(rows,extended,key,now=Date.now()){
  const {of,steps}=BANDS[key],wide=wideOf(rows,extended),out=steps.map(([,label])=>({label,rows:[]})),unknown=[];
  for(const r of rows){const v=of(wide(r),now);if(v===null)unknown.push(r);else out[steps.findIndex(([top])=>v<top)].rows.push(r)}
  return {bands:out,unknown}
 }
 const items=v=>clean(v).toLowerCase().split(/[\s,;|]+/).filter(Boolean);
 function mac(raw){
  const s=raw.replace(/[:.-]/g,'');
  if(!/^[0-9a-f]{12}$/.test(s))return '';
  // Bits de poids faible du premier octet : diffusion, ou adresse inventée par un logiciel (VPN, machine virtuelle).
  return /^0+$/.test(s)||parseInt(s.slice(0,2),16)&3?'':s.match(/../g).join(':')
 }
 function octets(raw){
  const p=raw.split('.');
  return p.length===4&&p.every(x=>/^\d{1,3}$/.test(x)&&!(x.length>1&&x[0]==='0')&&Number(x)<256)?p.map(Number):null
 }
 function usable(ip){
  const p=octets(ip);
  if(p)return !(p[0]===0||p[0]===127||p[0]>=224||p[0]===169&&p[1]===254);
  return /^[0-9a-f:]+$/.test(ip)&&ip.includes(':')&&!/^(::1?|fe[89ab])/.test(ip)
 }
 // Deux fiches pour une même machine : à examiner côte à côte, jamais une conclusion.
 function twins(rows,extended,now=Date.now()){
  const wide=wideOf(rows,extended),serial=new Map(),macs=new Map(),ips=new Map();
  for(const r of rows){
   const s=clean(wide(r)?.serial).toLowerCase().replace(/\s+/g,'');
   if(s)push(serial,s,r);
   for(const m of new Set(items(r.mac_addresses??r.host?.mac_addresses).map(mac).filter(Boolean)))push(macs,m,r);
   if(typeof r.contact==='number'&&r.contact<=now+SKEW&&now-r.contact<=30*DAY)for(const ip of new Set(items(r.ip).filter(usable)))push(ips,ip,r)
  }
  const pairs=map=>[...map].filter(([,list])=>list.length>1).map(([value,list])=>({value,rows:list})).sort((a,b)=>byName(a.value,b.value));
  const cards=pairs(macs),near=[];
  for(const {value,rows:list} of pairs(ips)){
   // Une adresse réattribuée le lendemain n’est pas un doublon : il faut deux contacts dans la même heure.
   const sorted=[...list].sort((a,b)=>a.contact-b.contact),kept=new Set();
   for(let i=1;i<sorted.length;i++)if(sorted[i].contact-sorted[i-1].contact<=HOUR){kept.add(sorted[i-1]);kept.add(sorted[i])}
   if(kept.size)near.push({value,rows:[...kept]})
  }
  return {serial:pairs(serial),mac:cards.filter(g=>g.rows.length<=5),shared:cards.filter(g=>g.rows.length>5),ip:near}
 }
 // Réseau habituel d’un site : le /24 de la majorité. Sans majorité nette, aucune adresse n’est inhabituelle.
 function subnets(rows){
  const groups=new Map();
  for(const r of rows){
   const nets=[...new Set(items(r.ip).filter(usable).map(octets).filter(Boolean).map(p=>p.slice(0,3).join('.')))];
   push(groups,siteOf(r),[r,nets])
  }
  return [...groups].map(([site,list])=>{
   const seen=list.filter(([,nets])=>nets.length),count=new Map();
   for(const [,nets] of seen)for(const n of nets)count.set(n,(count.get(n)||0)+1);
   const [net,top]=[...count].sort((a,b)=>b[1]-a[1]||byName(a[0],b[0]))[0]||['',0];
   const clear=site!==NONE&&seen.length>=5&&top>=.6*seen.length;
   const usual=clear?new Set([...count].filter(([n,c])=>n===net||c>=2&&c>=.05*seen.length).map(([n])=>n)):null;
   return {site,network:clear?net+'.0/24':null,measured:seen.length,odd:clear?seen.filter(([,nets])=>!nets.some(n=>usual.has(n))).map(([r])=>r):[]}
  }).sort((a,b)=>sites(a,b)||byName(a.site,b.site))
 }
 window.wxAnalyses=Object.freeze({agents,silent,restarts,hardware,models,twins,subnets,aged,spread,systemDrive,limits:LIMITS})
})();
