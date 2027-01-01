;(()=>{
 'use strict';
 // Résumé quotidien, « Depuis hier », plan de travail et seuils. Les lignes sont celles du tableau de bord.
 // Le résumé gardé sur ce PC ne contient que des nombres par site : ni poste, ni compte, ni adresse, ni UUID.
 const DAY=86400000;
 const clean=v=>typeof v==='string'||typeof v==='number'?String(v).trim():'';
 const isNum=v=>typeof v==='number'&&Number.isFinite(v);
 const list=v=>Array.isArray(v)?v:[];
 const num=n=>n.toLocaleString('fr-FR',{maximumFractionDigits:1});
 const plural=(n,one,many=one+'s')=>num(n)+' '+(n<2?one:many);
 const fold=v=>clean(v).normalize('NFD').replace(/\p{M}/gu,'').toLowerCase();
 const auditError=r=>/^(error|errors|failed|failure|erreur|echec|ko|critical)$/.test(fold(r.h?.audit));
 const older=(r,now,days)=>isNum(r.contact)?now-r.contact>days*DAY:null;
 // Clé, titre, sens (-1 : moins vaut mieux, 0 : neutre), test vrai, faux ou null quand la donnée manque.
 const MEASURES=[
  ['total','Postes du parc',0,()=>true],['online','Joignables',0,r=>r.reach==='unknown'?null:r.reach==='ok'],['offline','Hors ligne',0,r=>r.reach==='unknown'?null:r.reach==='off'],
  ['error','En erreur',-1,r=>r.status?!!r.error:null],['upgrade','À mettre à jour',-1,r=>r.status?!!r.upgrade:null],['auditError','Audits en erreur',-1,auditError],
  ['stale','Sans contact depuis 30 jours',-1,(r,now)=>older(r,now,30)],['lost','Sans contact depuis 90 jours',-1,(r,now)=>older(r,now,90)],['undated','Sans date de contact',-1,r=>!isNum(r.contact)],
  ['noInventory','Inventaire absent',-1,r=>!isNum(r.inventory)],['identity','Identités à vérifier',-1,r=>!!r.h?.uuidIssue]
 ].map(([key,title,sense,test])=>Object.freeze({key,title,sense,test}));
 const KEYS=MEASURES.map(m=>m.key);
 // Une donnée absente de toutes les lignes est inconnue, pas nulle.
 function measure(m,rows,now){
  let count=0,unknown=0;
  for(const r of rows){const v=m.test(r,now);if(v===null)unknown++;else if(v)count++}
  return rows.length&&unknown===rows.length?null:count
 }
 const top=(rows,read)=>{
  const map=new Map();
  for(const r of rows){const k=clean(read(r))||'Non renseigné';map.set(k,(map.get(k)||0)+1)}
  return [...map].sort((a,b)=>b[1]-a[1]||a[0].localeCompare(b[0],'fr')).slice(0,20)
 };
 function bySite(rows){
  const map=new Map();
  for(const r of rows){const k=clean(r.site).toUpperCase();map.has(k)?map.get(k).push(r):map.set(k,[r])}
  return [...map].sort((a,b)=>b[1].length-a[1].length||a[0].localeCompare(b[0],'fr'))
 }
 const siteTitle=rows=>clean(rows.find(r=>clean(r.h?.siteName))?.h.siteName)||clean(rows[0].site)||'Non renseigné';
 // Un relevé partiel ou vide ne fait pas un point de comparaison.
 function daily(rows,{now=Date.now(),partial=false}={}){
  const all=list(rows);
  if(partial||!all.length)return null;
  const counts=part=>MEASURES.map(m=>measure(m,part,now)),groups=bySite(all);
  return {at:now,keys:[...KEYS],counts:counts(all),sites:groups.slice(0,300).map(([key,part])=>[key,siteTitle(part),counts(part)]),omitted:Math.max(0,groups.length-300),versions:top(all,r=>r.version),systems:top(all,r=>r.os)}
 }
 const siteOf=(summary,site)=>list(summary?.sites).find(s=>s[0]===clean(site).toUpperCase());
 function value(summary,key,site=null){
  const at=list(summary?.keys).indexOf(key),source=site===null?summary?.counts:siteOf(summary,site)?.[2],v=list(source)[at];
  return isNum(v)?v:null
 }
 // Au-delà de 20 % d’écart sur l’effectif, le périmètre a changé : les nombres restent, pas la différence.
 function comparable(a,b,site=null){
  const before=value(a,'total',site),after=value(b,'total',site);
  if(before===null||after===null)return 'Un des deux relevés manque.';
  return Math.abs(after-before)*5>Math.max(before,after)?'Périmètre différent : '+plural(before,'poste')+', puis '+num(after)+'.':''
 }
 function compare(a,b,{site=null}={}){
  const reason=comparable(a,b,site);
  return {same:!reason,reason,from:isNum(a?.at)?a.at:null,to:isNum(b?.at)?b.at:null,rows:MEASURES.map(m=>{
   const before=value(a,m.key,site),after=value(b,m.key,site),delta=reason||before===null||after===null?null:after-before;
   return {key:m.key,title:m.title,before,after,delta,better:!delta||!m.sense?null:delta*m.sense>0}
  })}
 }
 // Sites qui se dégradent le plus. Un petit site garde son effectif à côté de l’écart.
 function worst(a,b,key='error',limit=5){
  const m=MEASURES.find(x=>x.key===key);
  if(!m?.sense)return [];
  return list(b?.sites).flatMap(([site,title])=>{
   const row=compare(a,b,{site}).rows.find(r=>r.key===key);
   return row.better===false?[{site,title,before:row.before,after:row.after,delta:Math.abs(row.delta),total:value(b,'total',site)}]:[]
  }).sort((x,y)=>y.delta-x.delta||x.total-y.total||x.title.localeCompare(y.title,'fr')).slice(0,limit)
 }

 const id=r=>r.h?.uuidIssue?'':clean(r.h?.uuid).toLowerCase();
 function unique(rows){
  const map=new Map();
  for(const r of rows){const k=id(r);if(k)map.set(k,map.has(k)?null:r)}
  return map
 }
 // Rapprochement par UUID présent une seule fois de chaque côté. `uncertain` compte le reste.
 function since(previous,rows,{at,now=Date.now()}={}){
  const old=unique(list(previous)),fresh=unique(list(rows)),out={error:[],fixed:[],offline:[],audit:[],silent:[],back:[],appeared:[],missing:[],uncertain:0};
  for(const r of list(rows)){
   const k=id(r),before=old.get(k);
   if(!k||fresh.get(k)===null||before===null){out.uncertain++;continue}
   if(!before){out.appeared.push(r);continue}
   if(r.status&&before.status){if(r.error&&!before.error)out.error.push(r);if(before.error&&!r.error)out.fixed.push(r)}
   if(before.reach==='ok'&&r.reach==='off')out.offline.push(r);
   if(auditError(r)&&!auditError(before))out.audit.push(r);
   const was=older(before,at,30),is=older(r,now,30);
   if(was===false&&is===true)out.silent.push(r);
   if(was===true&&is===false)out.back.push(r)
  }
  // « Hors du relevé actuel » : supprimé, déplacé ou hors de vos droits, rien ne permet de trancher.
  for(const [k,r] of old)if(r&&!fresh.has(k))out.missing.push(r);
  return out
 }
 const PLAN=[
  ['error','Postes passés en erreur','bad',true],['erreur','Postes en erreur','bad',false],['audit','Audits passés en erreur','bad',true],['auditError','Audits en erreur','warn',false],['identity','Identités à vérifier','warn',false],
  ['silent','Postes devenus silencieux','warn',true],['offline','Postes passés hors ligne','info',true],['stale','Sans contact depuis 30 jours','info',false],['upgrade','Postes à mettre à jour','info',false],['noInventory','Inventaires absents','info',false]
 ];
 // Rien n’est coché : chaque ligne ouvre ses postes. Les nouveautés passent avant l’existant de même gravité.
 function plan(rows,{changes=null,now=Date.now()}={}){
  const LEVEL={bad:0,warn:1,info:2};
  return PLAN.map(([key,title,level,fresh])=>{
   const m=MEASURES.find(x=>x.key===(key==='erreur'?'error':key)),found=fresh?list(changes?.[key]):list(rows).filter(r=>m.test(r,now)===true);
   return {key,title,level,fresh,count:found.length,rows:found}
  }).filter(g=>g.count).sort((a,b)=>LEVEL[a.level]-LEVEL[b.level]||b.fresh-a.fresh||b.count-a.count).slice(0,8)
 }

 // Seuils sur un résumé : nombre, part de l’effectif ou variation contre le relevé précédent.
 const KINDS={count:['nombre',''],percent:['part de l’effectif',' %'],delta:['variation depuis le relevé précédent','']};
 function reading(rule,current,previous){
  const site=clean(rule.site)||null,now=value(current,rule.measure,site);
  if(rule.kind==='count')return now;
  if(rule.kind==='percent'){const total=value(current,'total',site);return now===null||!total?null:now/total*100}
  return rule.kind==='delta'&&!comparable(previous,current,site)&&now!==null&&value(previous,rule.measure,site)!==null?now-value(previous,rule.measure,site):null
 }
 function formula(rule){
  const m=MEASURES.find(x=>x.key===rule.measure),[text,unit]=Object.hasOwn(KINDS,rule.kind)?KINDS[rule.kind]:['',''];
  return m&&text?m.title+(clean(rule.site)?' · '+clean(rule.site):'')+' · '+text+' '+(rule.operator==='<='?'≤ ':'≥ ')+(rule.kind==='delta'&&rule.value>0?'+':'')+num(rule.value)+unit:'Seuil à revoir'
 }
 // `read` remplace la mesure d’un résumé par une autre, avec les mêmes passages. `state` : dernier état connu de chaque seuil. Une mesure inconnue le garde tel quel et n’annonce rien.
 function thresholds(rules,{current,previous=null,state={},now=Date.now(),read=rule=>reading(rule,current,previous)}={}){
  const active=[],crossed=[],unknown=[],next={};
  for(const rule of list(rules)){
   const found=isNum(rule?.value)&&['>=','<='].includes(rule.operator)?read(rule):null,was=Object.hasOwn(state,rule?.id)?state[rule.id]:null;
   if(found===null){unknown.push(rule);if(was)next[rule.id]=was;continue}
   const on=rule.operator==='>='?found>=rule.value:found<=rule.value,line={rule,value:found,at:was?.on===on?was.at:now};
   next[rule.id]={on,at:line.at,value:found};
   if(on)active.push(line);
   if(was&&was.on!==on)crossed.push({...line,on,before:was.value})
  }
  return {active,crossed,unknown,state:next}
 }
 window.wxResume=Object.freeze({measures:Object.freeze(MEASURES),measure,daily,value,comparable,compare,worst,since,plan,thresholds,formula})
})();
