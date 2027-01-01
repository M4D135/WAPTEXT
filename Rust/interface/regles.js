;(()=>{
 'use strict';
 // Indicateurs composés par le technicien, carte de chaleur des sites et comparaison de deux sites.
 // Une condition fausse écarte le poste. Sinon, une donnée absente le laisse « inconnu », jamais écarté.
 const DAY=86400000;
 const clean=v=>typeof v==='string'||typeof v==='number'?String(v).trim():'';
 const isNum=v=>typeof v==='number'&&Number.isFinite(v);
 const list=v=>Array.isArray(v)?v:[];
 const num=n=>n.toLocaleString('fr-FR',{maximumFractionDigits:1});
 const fold=v=>clean(v).normalize('NFD').replace(/\p{M}/gu,'').toLowerCase();
 const bad=/^(error|errors|failed|failure|erreur|echec|ko|critical)$/;
 // Lecture d’un champ sur une ligne du tableau de bord : null quand la donnée manque.
 const text=read=>r=>clean(read(r))||null;
 const FIELDS={
  status:{title:'État WAPT',type:'choice',choices:{error:'en erreur',upgrade:'à mettre à jour',ok:'à jour'},read:r=>!clean(r.status)?null:r.error?'error':r.upgrade?'upgrade':fold(r.status)==='ok'?'ok':'other'},
  audit:{title:'Audit',type:'choice',choices:{error:'en erreur',warning:'avertissement',ok:'conforme'},read:r=>{const v=fold(r.h?.audit);return !v?null:bad.test(v)?'error':/^warn/.test(v)?'warning':v==='ok'?'ok':'other'}},
  reach:{title:'Connexion',type:'choice',choices:{ok:'joignable',off:'hors ligne'},read:r=>['ok','off'].includes(r.reach)?r.reach:null},
  contact:{title:'Dernier contact',type:'age',read:r=>isNum(r.contact)?r.contact:null},
  inventory:{title:'Inventaire',type:'age',read:r=>isNum(r.inventory)?r.inventory:null},
  version:{title:'Agent WAPT',type:'version',read:text(r=>r.version)},
  os:{title:'Système',type:'text',read:text(r=>r.os)},model:{title:'Modèle',type:'text',read:text(r=>r.model)},
  ou:{title:'Unité',type:'text',read:text(r=>r.h?.ou)},site:{title:'Site',type:'text',read:text(r=>r.site),also:r=>r.h?.siteName}
 };
 const OPS={
  choice:{is:'est',isNot:'n’est pas'},age:{older:'il y a plus de',newer:'il y a moins de',missing:'inconnu'},
  version:{is:'est',below:'plus ancienne que',above:'plus récente que',missing:'inconnue'},text:{is:'est',contains:'contient',missing:'inconnu'}
 };
 const fields=Object.entries(FIELDS).map(([key,f])=>Object.freeze({key,title:f.title,type:f.type,choices:Object.freeze({...f.choices}),ops:Object.freeze({...OPS[f.type]})}));
 const parts=v=>/^\d{1,9}(\.\d{1,9}){0,5}$/.test(clean(v))?clean(v).split('.').map(Number):null;
 function order(a,b){
  for(let i=0;i<Math.max(a.length,b.length);i++)if((a[i]||0)!==(b[i]||0))return (a[i]||0)-(b[i]||0);
  return 0
 }
 function fault(c){
  const f=Object.hasOwn(FIELDS,c?.field)?FIELDS[c.field]:null;
  if(!f)return 'Champ inconnu.';
  if(!Object.hasOwn(OPS[f.type],c.op))return f.title+' : comparaison indisponible.';
  if(c.op==='missing')return '';
  if(f.type==='choice')return Object.hasOwn(f.choices,c.value)?'':f.title+' : choisissez une valeur.';
  if(f.type==='age')return Number.isInteger(c.value)&&c.value>=1&&c.value<=3650?'':f.title+' : de 1 à 3 650 jours.';
  if(f.type==='version')return parts(c.value)?'':f.title+' : une version comme 2.6.1.';
  return clean(c.value)&&clean(c.value).length<=120?'':f.title+' : de 1 à 120 caractères.'
 }
 // Deux conditions qu’aucun poste ne peut remplir ensemble donneraient zéro sans dire pourquoi. Un site a un code
 // et un nom : deux valeurs différentes peuvent désigner le même.
 function clash(a,b){
  if(a.field!==b.field)return '';
  const f=FIELDS[a.field],same=fold(a.value)===fold(b.value),pair=(x,y)=>a.op===x&&b.op===y?[a,b]:a.op===y&&b.op===x?[b,a]:null,both=f.title+' : ';
  if(a.op===b.op&&same)return '';
  const none=both+'aucun poste ne peut remplir ces deux conditions.';
  if(a.op==='missing'||b.op==='missing')return none;
  if(pair('is','isNot')&&same)return none;
  if(a.op==='is'&&b.op==='is'&&f.type!=='version'&&!f.also)return none;
  const age=pair('older','newer');if(age&&age[1].value<=age[0].value)return none;
  const version=pair('below','above');if(version&&order(parts(version[0].value),parts(version[1].value))<=0)return none;
  return ''
 }
 // Une règle fausse n’est jamais évaluée en partie. La liste vide signifie « règle valable ».
 function check(rule){
  const title=clean(rule?.title),all=list(rule?.all),out=[];
  if(!title||title.length>64)out.push('Donnez un nom de 1 à 64 caractères.');
  if(!all.length||all.length>5)out.push('De une à cinq conditions.');
  all.slice(0,5).forEach((c,i)=>{const v=fault(c);if(v)out.push('Condition '+(i+1)+' · '+v)});
  if(!out.length)all.forEach((c,i)=>{for(let j=0;j<i;j++){const v=clash(all[j],c);if(v){out.push('Conditions '+(j+1)+' et '+(i+1)+' · '+v);break}}});
  if(clean(rule?.split)&&!Object.hasOwn(FIELDS,rule.split))out.push('Répartition inconnue.');
  return out
 }
 function holds(c,r,now){
  const f=FIELDS[c.field],v=f.read(r);
  if(c.op==='missing')return v===null;
  if(v===null)return null;
  if(f.type==='choice')return (v===c.value)===(c.op==='is');
  if(f.type==='age')return c.op==='older'?now-v>c.value*DAY:now-v<c.value*DAY;
  if(f.type==='version'){
   const a=parts(v),b=parts(c.value);
   // « 2.6.1 » couvre « 2.6.1.17765 ». Une version illisible ne se compare pas.
   return !a?null:c.op==='is'?b.every((n,i)=>(a[i]||0)===n):c.op==='below'?order(a,b)<0:order(a.slice(0,b.length),b)>0
  }
  const wanted=fold(c.value),own=[v,f.also?.(r)].map(fold);
  return c.op==='is'?own.includes(wanted):own.some(x=>x.includes(wanted))
 }
 function test(rule,r,now){
  let known=true;
  for(const c of rule.all){const v=holds(c,r,now);if(v===false)return false;if(v===null)known=false}
  return known||null
 }
 const same=(a,b)=>a.localeCompare(b,'fr',{numeric:true});
 function evaluate(rule,rows,now=Date.now()){
  if(check(rule).length)return null;
  const out={matched:[],excluded:[],unknown:[],total:list(rows).length,groups:[]},groups=new Map();
  for(const r of list(rows)){
   const v=test(rule,r,now);out[v===null?'unknown':v?'matched':'excluded'].push(r);
   if(!v||!clean(rule.split))continue;
   const f=FIELDS[rule.split],raw=f.read(r),label=raw===null?'Non renseigné':f.type==='age'?'Renseigné':f.choices?.[raw]??clean(f.also?.(r)||raw),key=fold(raw??'');
   groups.has(key)?groups.get(key).rows.push(r):groups.set(key,{key,title:label,rows:[r]})
  }
  out.groups=[...groups.values()].sort((a,b)=>b.rows.length-a.rows.length||same(a.title,b.title));return out
 }
 function phrase(c){
  const f=FIELDS[c.field],op=OPS[f.type][c.op];
  if(c.op==='missing')return f.title+' '+op;
  return f.title+' '+op+' '+(f.type==='choice'?f.choices[c.value]:f.type==='age'?num(c.value)+' jour'+(c.value<2?'':'s'):f.type==='text'?'« '+clean(c.value)+' »':clean(c.value))
 }
 // Champs vides sur tous les postes : la règle ne peut rien conclure, même « inconnu ».
 const blank=(rule,rows)=>[...new Set(rule.all.map(c=>c.field))].filter(k=>rows.length&&rows.every(r=>FIELDS[k].read(r)===null)).map(k=>FIELDS[k].title);
 // Valeurs présentes dans le relevé, les plus fréquentes d’abord, pour choisir au lieu d’écrire.
 function values(key,rows,max=200){
  const seen=new Map();if(!Object.hasOwn(FIELDS,key))return [];
  for(const r of rows){const v=FIELDS[key].read(r);if(typeof v==='string')seen.set(v,(seen.get(v)||0)+1)}
  return [...seen].sort((a,b)=>b[1]-a[1]||same(a[0],b[0])).slice(0,max).map(([v])=>v)
 }
 const label=rule=>check(rule).length?'Indicateur à revoir':rule.all.map(phrase).join(', et ');
 // Une règle valable se présente comme les mesures de wxResume : mêmes calculs, mêmes seuils.
 const measure=rule=>check(rule).length?null:Object.freeze({key:'rule:'+clean(rule.title),title:clean(rule.title),sense:-1,test:(r,now)=>test(rule,r,now)});

 // Part calculée sur les postes dont la donnée est connue. Rien de connu : aucun niveau.
 const LEVELS=Object.freeze(['Aucun','Moins de 5 %','De 5 à 10 %','De 10 à 20 %','20 % et plus']);
 function cell(rows,m,now){
  let count=0,unknown=0;
  for(const r of rows){const v=m.test(r,now);if(v===null)unknown++;else if(v)count++}
  const known=rows.length-unknown,share=known?count/known*100:null;
  return {count,unknown,known,share,level:share===null?null:!count?0:share<5?1:share<10?2:share<20?3:4}
 }
 const siteKey=r=>clean(r.site).toUpperCase();
 function bySite(rows){
  const map=new Map();
  for(const r of list(rows)){const k=siteKey(r);map.has(k)?map.get(k).push(r):map.set(k,[r])}
  return map
 }
 const siteTitle=(key,rows)=>clean(rows.find(r=>clean(r.h?.siteName))?.h.siteName)||key||'Non renseigné';
 function heat(rows,measures,{now=Date.now(),min=1}={}){
  const all=list(measures),lines=[];let hidden=0;
  for(const [key,part] of bySite(rows)){
   if(part.length<min){hidden++;continue}
   const touched=all.length?part.filter(r=>all.some(m=>m.test(r,now)===true)):[];
   lines.push({key,title:siteTitle(key,part),total:part.length,cells:all.map(m=>cell(part,m,now)),touched:touched.length,rows:part})
  }
  lines.sort((a,b)=>b.total-a.total||same(a.title,b.title));
  const worst=lines.filter(l=>l.touched).sort((a,b)=>b.touched/b.total-a.touched/a.total||b.touched-a.touched||same(a.title,b.title)).slice(0,5);
  return {columns:all.map(m=>({key:m.key,title:m.title})),lines,worst,hidden}
 }
 // Deux effectifs très différents : les nombres et les parts restent visibles, l’écart est en points.
 function compareSites(rows,a,b,measures,{now=Date.now()}={}){
  const map=bySite(rows),side=key=>{const k=clean(key).toUpperCase(),part=map.get(k)||[];return {key:k,title:part.length?siteTitle(k,part):k||'Non renseigné',total:part.length,part}};
  const [x,y]=[side(a),side(b)];
  return {a:{key:x.key,title:x.title,total:x.total},b:{key:y.key,title:y.title,total:y.total},rows:list(measures).filter(m=>m.key!=='total').map(m=>{
   const p=cell(x.part,m,now),q=cell(y.part,m,now);
   return {key:m.key,title:m.title,sense:m.sense,a:p,b:q,points:p.share===null||q.share===null?null:Math.round((q.share-p.share)*10)/10}
  })}
 }
 window.wxRegles=Object.freeze({fields:Object.freeze(fields),check,evaluate,label,blank,values,measure,heat,compareSites,levels:LEVELS})
})();
