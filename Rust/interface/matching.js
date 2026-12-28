;(()=>{
 'use strict';
 // Libellés de colonnes explicites. Les champs « name », « nom » et « id »
 // désignent aussi des logiciels, des utilisateurs ou des lignes de rapport.
 const aliases=new Map();
 const header=s=>s.normalize('NFD').replace(/\p{M}/gu,'').toLowerCase().replace(/[^a-z0-9]/g,'');
 for(const [kind,labels] of [
  ['uuid',['uuid','host_id','host_id (uuid)','host_uuid','computer_uuid','machine_uuid','hosts.uuid','h.uuid',
   'host_info.uuid','uuid poste','uuid du poste','uuid ordinateur','uuid de l’ordinateur','uuid machine','uuid de la machine',
   'uuid hôte','uuid de l’hôte','uuid du pc','uuid wapt','identifiant unique du poste']],
  ['fqdn',['fqdn','computer_fqdn','host_computer_fqdn','host_fqdn','host_info.computer_fqdn','hosts.computer_fqdn',
   'h.computer_fqdn','fully qualified domain name','fqdn du poste','fqdn de la machine','fqdn ordinateur',
   'nom DNS complet','nom complet du poste','nom de domaine complet du poste']],
  ['short',['computer_name','host_computer_name','host_info.computer_name','hosts.computer_name','h.computer_name',
   'host_name','machine name','computer','host','poste','machine','ordinateur','nom du poste','nom poste','nom de machine',
   'nom machine','nom de la machine','nom ordinateur','nom de l’ordinateur','nom du pc','nom d’hôte','nom de l’hôte',
   'nom hôte','nom DNS','DNS name','nom court du poste','nom NetBIOS','netbios name']]
 ])for(const name of labels)aliases.set(header(name),kind);
 const scalar=s=>typeof s==='string'?s.trim():Number.isSafeInteger(s)?String(s):'';
 const norm=s=>scalar(s).normalize('NFC').toLowerCase();
 function dns(s){
  const name=norm(s).replace(/\.$/,'');
  if(!name||name.length>253||/^[0-9.]+$/.test(name))return '';
  return name.split('.').every(part=>/^[\p{L}\p{N}_](?:[\p{L}\p{N}_-]{0,61}[\p{L}\p{N}_])?$/u.test(part))?name:''
 }
 const conflict=Symbol('non unique');
 function index(hosts){
  const by={uuid:new Map(),fqdn:new Map(),short:new Map()};
  if(!Array.isArray(hosts))return by;
  for(const host of hosts){
   if(!host||typeof host!=='object')continue;
   const name=dns(host.name);
   const fqdn=dns(host.fqdn)||(name.includes('.')?name:'');
   const entry={host,uuid:norm(host.uuid),fqdn,short:(name||fqdn).split('.')[0]};
   for(const field of Object.keys(by)){
    const value=entry[field];if(!value)continue;
    const map=by[field],previous=map.get(value);
    if(!previous)map.set(value,entry);
    else if(previous.host!==host)map.set(value,conflict)
   }
  }
  return by
 }
 // Le premier identifiant renseigné dans l'ordre UUID, FQDN et nom court
 // doit être unique. Un identifiant plus faible ne répare jamais un échec.
 function resolve(by,fields,row){
  const ids={uuid:'',fqdn:'',short:''};
  for(const {kind,i} of fields){
   const raw=row[i];
   if(raw==null||typeof raw==='string'&&!raw.trim())continue;
   const key=kind==='uuid'?norm(raw):dns(raw);
   if(!key)return null;
   const type=kind==='short'&&key.includes('.')?'fqdn':kind;
   if(ids[type]&&ids[type]!==key)return conflict;
   ids[type]=key
  }
  const main=ids.uuid?'uuid':ids.fqdn?'fqdn':'short';
  const hit=by[main].get(ids[main]);
  if(!hit||hit===conflict)return hit;
  // Un nom court partagé peut confirmer un UUID ou FQDN unique, mais il
  // ne peut pas désigner une autre fiche que celle du premier identifiant.
  for(const type of ['fqdn','short']){
   if(!ids[type]||ids[type]===hit[type])continue;
   if(hit[type]||by[type].has(ids[type]))return conflict;
   return null
  }
  return hit.host
 }
 function report(by,columns,values){
  const out={supported:false,hosts:[],duplicates:0,unmatched:0,ambiguous:0,column:''};
  if(!Array.isArray(columns)||!Array.isArray(values))return out;
  const fields=[];
  for(const kind of ['uuid','fqdn','short'])columns.forEach((v,i)=>{
   const name=scalar(v);
   if(aliases.get(header(name))===kind)fields.push({i,kind,name})
  });
  if(!fields.length)return out;
  out.supported=true;out.column=fields[0].name;
  if(!by?.uuid||!by?.fqdn||!by?.short){out.unmatched=values.length;return out}
  const seen=new Set();
  for(const row of values){
   const host=Array.isArray(row)&&row.length===columns.length?resolve(by,fields,row):null;
   if(!host)out.unmatched++;
   else if(host===conflict)out.ambiguous++;
   else if(seen.has(host))out.duplicates++;
   else{seen.add(host);out.hosts.push(host)}
  }
  return out
 }
 window.wxMatch=Object.freeze({index,report})
})();
