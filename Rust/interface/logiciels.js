;(()=>{
 'use strict';
 // Regrouper et comparer les logiciels relevés, sans deviner une version ni un poste.
 const clean=v=>typeof v==='string'||typeof v==='number'?String(v).trim():'';
 const fold=v=>{const s=clean(v);if(!s)return '';const b=/[^\x00-\u007F]/.test(s)?s.normalize('NFD').replace(/\p{M}/gu,''):s;return b.toLowerCase().replace(/\s+/g,' ')};
 const uuidOf=v=>typeof v==='string'&&v.trim()?v.trim():null;
 // Un nombre final ne quitte le nom que s’il est bien une version : « 7-Zip 23.01 », « Java 8 » en version 8.0.
 // « Office 2019 » garde son année, qui distingue deux produits.
 const ARCH=/\s*(?:\((?:x64|x86|64-?bits?|32-?bits?)\)|\b(?:x64|x86|64-?bits?|32-?bits?)\b)/gi,LAST=/[\s:-]+v?(\d+(?:\.\d+){0,6})$/i;
 function split(raw,version){
  const name=clean(raw).replace(ARCH,' ').replace(/\s+/g,' ').trim(),m=LAST.exec(name);
  if(!m||!(version?version===m[1]||version.startsWith(m[1]+'.'):m[1].includes('.')))return {name,version};
  return {name:name.slice(0,m.index),version:version||m[1]}
 }
 // Les mêmes noms reviennent sur tout le parc : chacun ne se découpe qu’une fois.
 function reader(){
  const seen=new Map();
  return row=>{
   const version=clean(row?.version),key=clean(row?.name)+'\u0000'+version;
   let got=seen.get(key);if(!got)seen.set(key,got=split(row?.name,version));
   return got
  }
 }
 function parseVersion(v){const s=clean(v);return/^\d{1,9}(?:\.\d{1,9}){0,6}$/.test(s)?s.split('.').map(Number):null}
 function order(a,b){const x=parseVersion(a),y=parseVersion(b);if(!x||!y)return null;for(let i=0;i<Math.max(x.length,y.length);i++){const d=(x[i]||0)-(y[i]||0);if(d)return d<0?-1:1}return 0}
 function index(rows){
  if(!Array.isArray(rows))return [];
  const map=new Map(),read=reader(),keys=new Map();
  for(const row of rows){
   if(!row||typeof row!=='object')continue;
   const {name}=read(row),publisher=clean(row.publisher),raw=name+'\u0000'+publisher;
   let key=keys.get(raw);if(key===undefined)keys.set(raw,key=fold(name||'inconnu')+'\u0000'+fold(publisher));
   let group=map.get(key);
   if(!group){group={key,name:name||'Inconnu',publisher:publisher||'Inconnu',rows:[]};map.set(key,group)}
   group.rows.push(row)
  }
  return[...map.values()]
 }
 function find(idx,text){
  if(!Array.isArray(idx))return{groups:[],limited:false,total:0};
  const words=fold(text).split(' ').filter(Boolean);
  if(!words.length)return{groups:[],limited:false,total:0};
  const groups=[];let total=0;
  for(const group of idx){
   if(!group||typeof group!=='object')continue;
   const hay=fold(group.name)+' '+fold(group.publisher);
   if(words.every(word=>hay.includes(word))){total++;if(groups.length<200)groups.push(group)}
  }
  return{groups,limited:total>200,total}
 }
 function summary(group,hosts,read){
  const rows=group&&typeof group==='object'&&Array.isArray(group.rows)?group.rows:[];
  const hostList=Array.isArray(hosts)?hosts:[];
  const readSet=read instanceof Set?read:new Set();
  const counts=new Map();
  for(const host of hostList){const u=uuidOf(host?.uuid);if(u)counts.set(u,(counts.get(u)||0)+1)}
  // Deux versions sur un même poste : la plus récente compte.
  const found=new Map(),version=reader();
  for(const row of rows){
   const u=uuidOf(row?.uuid);if(!u)continue;
   const seen=version(row).version,known=found.get(u);
   if(known===undefined||parseVersion(seen)&&(!parseVersion(known)||order(seen,known)>0))found.set(u,seen)
  }
  const installedEntries=[],byVersion=new Map();
  hostList.forEach((host,first)=>{
   const u=uuidOf(host?.uuid);
   if(!u||counts.get(u)!==1||!readSet.has(u))return;
   const version=found.get(u);if(version===undefined)return;
   installedEntries.push({host,version});
   if(parseVersion(version)){
    let entry=byVersion.get(version);
    if(!entry){entry={version,hosts:[],first};byVersion.set(version,entry)}
    entry.hosts.push(host)
   }
  });
  let newest=null;
  for(const entry of installedEntries)if(parseVersion(entry.version)&&(!newest||order(entry.version,newest)>0))newest=entry.version;
  const versions=[...byVersion.values()].sort((a,b)=>b.hosts.length-a.hosts.length||order(b.version,a.version)||a.first-b.first);
  const behind=[],unknown=[],missing=[],unread=[];
  for(const host of hostList){
   const u=uuidOf(host?.uuid);
   if(!u||counts.get(u)!==1){unknown.push(host);continue}
   if(!readSet.has(u)){unread.push(host);continue}
   const version=found.get(u);
   if(version===undefined){missing.push(host);continue}
   if(!parseVersion(version))unknown.push(host);
   else if(newest&&order(version,newest)<0)behind.push(host)
  }
  return{versions,frequent:versions[0]?.version??null,newest,behind,unknown,installed:installedEntries.length,missing,unread}
 }
 function check(rule){
  if(!rule||typeof rule!=='object'||Array.isArray(rule))return'Règle manquante.';
  if(typeof rule.name!=='string'||!rule.name.trim())return'Nom de la règle manquant.';
  if(rule.kind!=='expected'&&rule.kind!=='forbidden')return'Type de règle invalide.';
  if(typeof rule.software!=='string'||!rule.software.trim())return'Logiciel manquant.';
  if(rule.minimum!==undefined&&(typeof rule.minimum!=='string'||(rule.minimum.trim()&&!parseVersion(rule.minimum))))return'Version minimale invalide.';
  if(rule.sites!==undefined&&(!Array.isArray(rule.sites)||rule.sites.some(site=>typeof site!=='string'||!site.trim())))return'Sites invalides.';
  return null
 }
 function expected(rules,idx,hosts,read){
  if(!Array.isArray(rules))return[];
  const hostList=Array.isArray(hosts)?hosts:[];
  const readSet=read instanceof Set?read:new Set();
  const counts=new Map();
  for(const host of hostList){const u=uuidOf(host?.uuid);if(u)counts.set(u,(counts.get(u)||0)+1)}
  const groups=Array.isArray(idx)?idx:[],version=reader();
  return rules.filter(rule=>check(rule)===null).map(rule=>{
   const target=fold(split(rule.software,'').name);
   const byUuid=new Map();
   for(const group of groups){
    if(!group||typeof group!=='object'||fold(group.name)!==target||!Array.isArray(group.rows))continue;
    for(const row of group.rows){
     const u=uuidOf(row?.uuid);if(!u)continue;
     if(!byUuid.has(u))byUuid.set(u,[]);
     byUuid.get(u).push(version(row).version)
    }
   }
   const sites=Array.isArray(rule.sites)&&rule.sites.length?new Set(rule.sites.map(fold)):null;
   const gaps=[],unread=[];let ok=0;
   for(const host of hostList){
    if(sites&&!sites.has(fold(host?.site)))continue;
    const u=uuidOf(host?.uuid);
    if(!u||counts.get(u)!==1){gaps.push({host,reason:'unknown',version:null});continue}
    if(!readSet.has(u)){unread.push(host);continue}
    const versions=byUuid.get(u);
    if(!versions||!versions.length){if(rule.kind==='expected')gaps.push({host,reason:'absent',version:null});else ok++;continue}
    if(rule.kind==='forbidden'){gaps.push({host,reason:'present',version:versions.find(version=>version)||null});continue}
    const minimum=typeof rule.minimum==='string'?rule.minimum.trim():'';
    const comparable=versions.filter(version=>parseVersion(version));
    // Sans version minimale, la présence suffit.
    if(!minimum){ok++;continue}
    if(!comparable.length){gaps.push({host,reason:'unknown',version:versions.find(version=>version)||null});continue}
    const best=comparable.reduce((a,b)=>order(b,a)>0?b:a,comparable[0]);
    if(order(best,minimum)>=0)ok++;else gaps.push({host,reason:'old',version:best})
   }
   return{rule,gaps,unread,ok}
  })
 }
 window.wxLogiciels=Object.freeze({index,find,summary,expected,check});
})();
