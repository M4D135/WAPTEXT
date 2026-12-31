;(()=>{
 'use strict';
 // Prise d’appel et palette : reconnaître une saisie, puis proposer les postes et les comptes déjà lus.
 // Rien n’est lancé d’ici. Deux homonymes restent deux propositions, une faute de frappe reste à part.
 const clean=v=>typeof v==='string'||typeof v==='number'?String(v).trim():'';
 const list=v=>Array.isArray(v)?v:[];
 const fold=v=>clean(v).normalize('NFD').replace(/\p{M}/gu,'').toLowerCase().replace(/\s+/g,' ');
 const words=v=>fold(v).split(/[\s.'’_-]+/).filter(Boolean);
 // DOMAINE\nom, nom@domaine et nom désignent le même identifiant court.
 const login=v=>fold(v).split('\\').at(-1).split('@')[0];
 const UUID=/^\{?([0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12})\}?$/;
 const uuid=v=>UUID.exec(fold(v))?.[1]||'';
 const mac=v=>{const s=fold(v);return /^([0-9a-f]{2}[:-]){5}[0-9a-f]{2}$|^([0-9a-f]{4}\.){2}[0-9a-f]{4}$|^[0-9a-f]{12}$/.test(s)?s.replace(/[^0-9a-f]/g,''):''};
 const ip=v=>{const s=clean(v);return /^\d{1,3}(\.\d{1,3}){3}$/.test(s)&&s.split('.').every(p=>Number(p)<256)?s.split('.').map(Number).join('.'):''};
 // Numéro français ramené à dix chiffres, ou poste interne de trois à six chiffres.
 const phone=v=>{
  if(ip(v))return '';
  const s=clean(v).replace(/\(0\)/g,'').replace(/[\s.\-/()\u202f\u00a0]/g,'').replace(/^(\+|00)33/,'0');
  return /^0[1-9]\d{8}$/.test(s)||/^\d{3,6}$/.test(s)?s:''
 };
 function read(text){
  const raw=clean(text),folded=fold(raw),kinds=[],add=(kind,ok)=>{if(ok)kinds.push(kind)};
  if(folded.length<2)return {raw,folded,kinds};
  const known=['phone','ip','mac','uuid'].filter((k,i)=>[phone,ip,mac,uuid][i](raw)),word=!/\s/.test(raw)&&!known.some(k=>k!=='mac'),mail=/^[^@\s\\]+@[^@\s\\]+\.[^@\s\\.]+$/.test(raw);
  add('phone',known.includes('phone'));add('ip',known.includes('ip'));add('mac',known.includes('mac'));add('mail',mail);add('uuid',known.includes('uuid'));
  add('login',word&&login(raw));add('host',word&&!/[@\\]/.test(raw));add('person',words(raw).length>1&&!known.length&&!/[\d@\\]/.test(raw));
  return {raw,folded,kinds}
 }
 // Une lettre ajoutée, oubliée, remplacée ou deux lettres inversées.
 function close(a,b){
  if(a===b||Math.abs(a.length-b.length)>1)return false;
  let i=0;while(i<a.length&&a[i]===b[i])i++;
  let x=a.slice(i),y=b.slice(i);
  if(x.length===y.length)return x.slice(1)===y.slice(1)||x[0]===y[1]&&x[1]===y[0]&&x.slice(2)===y.slice(2);
  return x.length>y.length?x.slice(1)===y:x===y.slice(1)
 }
 // Chaque mot saisi doit trouver un mot différent.
 function pair(query,names,same){
  const left=[...names];
  return query.every(q=>{const i=left.findIndex(n=>same(q,n));if(i>=0)left.splice(i,1);return i>=0})
 }
 const time=v=>{const t=typeof v==='number'?v:Date.parse(clean(v).replace(' ','T'));return Number.isFinite(t)?t:null};
 const ORDER={connected:0,wmi:1,last:2};
 function index({hosts,accounts}={}){
  const byLogin=new Map(),users=list(accounts).map(item=>({type:'user',item,login:login(item.login),mail:fold(item.mail),guid:uuid(item.guid),name:fold(item.name),words:words(item.name),phones:list(item.phones).map(phone).filter(Boolean),linked:[]}));
  for(const u of users)if(u.login)byLogin.has(u.login)?byLogin.get(u.login).push(u):byLogin.set(u.login,[u]);
  const machines=list(hosts).map(item=>{
   const h=item.host||item,full=fold(item.fqdn).replace(/\.$/,''),name=fold(item.name).split('.')[0]||full.split('.')[0];
   const m={type:'host',item,name,full,ip:ip(item.ip),uuid:uuid(item.uuid),macs:list(h.mac_addresses).map(mac).filter(Boolean),linked:[]},seen=new Set();
   const cited=list(item.relationUsers||h.relationUsers).map(r=>({login:login(r?.login)||login(r?.account),source:Object.hasOwn(ORDER,r?.source)?r.source:'last',at:time(r?.stamp)}));
   if(!cited.length)for(const one of clean(item.user).split(/[,;|\n]/))cited.push({login:login(one),source:'last',at:null});
   cited.sort((a,b)=>ORDER[a.source]-ORDER[b.source]||(b.at??0)-(a.at??0));
   for(const c of cited){
    if(!c.login||seen.has(c.login))continue;
    seen.add(c.login);
    const found=byLogin.get(c.login)||[],sure=found.length===1;
    // Un même identifiant dans deux domaines ne prouve pas lequel est connecté.
    m.linked.push({login:c.login,item:sure?found[0].item:null,source:c.source,at:c.at,sure});
    for(const u of found)u.linked.push({item,source:c.source,at:c.at,sure})
   }
   return m
  });
  for(const u of users)u.linked.sort((a,b)=>ORDER[a.source]-ORDER[b.source]||(b.at??0)-(a.at??0));
  return Object.freeze({hosts:machines,users})
 }
 function user(u,q){
  if(q.uuid&&u.guid===q.uuid)return [100,'Identifiant unique'];
  if(q.mail&&u.mail===q.folded)return [100,'Adresse e-mail'];
  if(q.login&&u.login===q.login)return [100,'Identifiant exact'];
  if(q.phone&&u.phones.includes(q.phone))return [100,q.phone.length<10?'Poste interne':'Téléphone'];
  if(q.words.length&&u.words.length===q.words.length&&pair(q.words,u.words,(a,b)=>a===b))return [100,'Nom exact'];
  if(q.phone.length>3&&u.phones.some(p=>p.endsWith(q.phone)))return [60,'Fin du numéro'];
  if(q.words.length&&pair(q.words,u.words,(a,b)=>b.startsWith(a)))return [80,'Début du nom'];
  if(q.login&&u.login.startsWith(q.login))return [70,'Début de l’identifiant'];
  return u.name.includes(q.folded)||u.login.includes(q.folded)?[50,'Contient la saisie']:null
 }
 function host(h,q){
  if(q.uuid&&h.uuid===q.uuid)return [100,'UUID'];
  if(q.ip&&h.ip===q.ip)return [100,'Adresse IP'];
  if(q.mac&&h.macs.includes(q.mac))return [100,'Adresse MAC'];
  if(h.name===q.folded||h.full===q.folded)return [100,'Nom exact'];
  if(h.name.startsWith(q.folded)||q.folded.includes('.')&&h.full.startsWith(q.folded))return [80,'Début du nom'];
  const cited=q.login&&h.linked.find(l=>l.login===q.login);
  if(cited)return [60,cited.source==='connected'?'Session ouverte par ce compte':'Compte vu sur ce poste'];
  return h.name.includes(q.folded)?[50,'Contient la saisie']:null
 }
 const label=c=>clean(c.item.name)||clean(c.item.fqdn)||clean(c.item.login);
 const sort=rows=>rows.sort((a,b)=>b.score-a.score||label(a).localeCompare(label(b),'fr',{numeric:true}));
 // `single` : la seule réponse exacte, ou null. `near` ne sert qu’en l’absence de réponse.
 function candidates(text,{index:ready,hosts,accounts,limit=20}={}){
  const {raw,folded,kinds}=read(text),has=k=>kinds.includes(k);
  if(!kinds.length)return {exact:[],near:[],total:0,single:null,ambiguous:false};
  const all=ready||index({hosts,accounts}),q={folded,words:words(raw),phone:phone(raw),ip:ip(raw),mac:mac(raw),uuid:uuid(raw),mail:has('mail'),login:has('login')?login(raw):''};
  const line=(e,[score,why])=>({type:e.type,item:e.item,score,why,linked:e.linked}),exact=[],near=[];
  for(const [rows,test] of [[all.users,user],[all.hosts,host]])for(const e of rows){const found=test(e,q);if(found)exact.push(line(e,found))}
  if(!exact.length){
   const near5=(a,b)=>a.length>4&&close(a,b),typo=(a,b)=>b.startsWith(a)||near5(a,b);
   for(const u of all.users)if(q.words.length&&pair(q.words,u.words,typo)||near5(q.login,u.login))near.push(line(u,[10,'Une lettre d’écart']));
   for(const h of all.hosts)if(near5(folded,h.name)||near5(folded,h.full))near.push(line(h,[10,'Une lettre d’écart']))
  }
  const sure=exact.filter(c=>c.score===100);
  return {exact:sort(exact).slice(0,limit),near:sort(near).slice(0,limit),total:exact.length+near.length,single:sure.length===1?sure[0]:null,ambiguous:sure.length>1}
 }
 // Réponses du parc et de l’annuaire réunies, et la seule qui peut s’ouvrir d’elle-même. Un identifiant
 // désigne une personne ou un poste. Un nom ou un numéro partagé donne la liste, même s’il est exact.
 // directory : la réponse de l’annuaire, null s’il n’a pas répondu, absent s’il n’a pas été interrogé.
 const SURE=new Set(['Identifiant unique','Adresse e-mail','Identifiant exact','UUID','Adresse IP','Adresse MAC']);
 function answers(text,{index:ready,hosts,directory,limit=50}={}){
  const local=candidates(text,{index:ready,hosts,limit}),rows=list(directory?.rows);
  const read=candidates(text,{accounts:rows.map(r=>({...r,guid:r.id,name:clean(r.display)||r.name})),limit});
  const ranked=new Set([...read.exact,...read.near].map(c=>c.item.guid));
  // Le serveur compare aussi des champs que la page ne connaît pas. Sa réponse reste proposée.
  const others=rows.filter(r=>!ranked.has(r.id)).map(r=>({type:'user',item:{...r,guid:r.id,name:clean(r.display)||r.name},score:40,why:'Trouvé dans l’annuaire',linked:[]}));
  const far=directory?.near===true,users=far?[]:[...read.exact,...read.near,...others],machines=local.exact;
  const near=users.length||machines.length?[]:[...(far?[...read.exact,...read.near,...others]:[]),...local.near].map(c=>({...c,why:c.why==='Une lettre d’écart'?c.why:'Nom proche'}));
  const found=[...users,...machines],named=found.filter(c=>c.score===100&&(SURE.has(c.why)||c.type==='host'&&c.why==='Nom exact'));
  // Une liste coupée ou refusée ne prouve pas qu’une réponse est la seule.
  const only=directory!==null&&!clean(directory?.warning)&&found.length===1?found[0]:null;
  // total : toutes les réponses, même celles que Rust ou la limite ne montrent pas.
  const beyond=far?0:Math.max(0,(Number.isSafeInteger(directory?.total)?directory.total:0)-rows.length);
  return {users,hosts:machines,near,total:users.length+beyond+(machines.length&&local.total),open:named.length===1?named[0]:named.length?null:only}
 }
 // « ping pc-01 », « pc-01 ping », « dév c.martin » : des lectures possibles, jamais un départ.
 function verbs(text,catalog){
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
 window.wxAppel=Object.freeze({read,index,candidates,answers,verbs})
})();
