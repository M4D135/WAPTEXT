;(()=>{
 'use strict';
 // Liste collée de comptes ou de postes : lecture ligne par ligne, puis rapprochement avec des objets déjà lus.
 // Un doublon, un homonyme ou un type inattendu se voit toujours. Rien n’est choisi à la place du technicien.
 const list=v=>Array.isArray(v)?v:[];
 // Marques invisibles des tableurs et des messageries, espaces insécables ramenées à une espace.
 const plain=/^[!-~]+(?: [!-~]+)*$/;
 const tidy=v=>typeof v!=='string'?'':plain.test(v)?v:v.replace(/[\u00ad\u061c\u180e\u200b-\u200f\u202a-\u202e\u2060-\u2069\ufeff]/g,'').replace(/[^\S\t\n]+/g,' ').trim();
 const fold=v=>{const s=tidy(v);return (plain.test(s)?s:s.normalize('NFD').replace(/\p{M}/gu,'')).toLowerCase()};
 const plural=(n,one,many=one+'s')=>n.toLocaleString('fr-FR')+' '+(n<2?one:many);
 const HEADERS=new Set(['nom','compte','comptes','login','identifiant','utilisateur','poste','postes','ordinateur','machine','nom du poste','nom de la machine','nom complet','computer','computername','computer_name','computer_fqdn','hostname','fqdn','dns','name','user','username','samaccountname','userprincipalname','guid','objectguid','sid','dn','distinguishedname','upn','mail','email','e-mail']);
 const PAIRS={'"':'"','\'':'\'','«':'»','“':'”','‘':'’'};
 function bare(v){
  let s=tidy(v).replace(/^(?:[•●▪·–—*-]|\d{1,4}[.)])\s+/,'');
  while(s.length>1&&PAIRS[s[0]]===s.at(-1))s=tidy(s.slice(1,-1));
  return s
 }
 const isDn=v=>/^(cn|ou|dc|uid)\s*=/i.test(v);
 function kind(v){
  if(/^\{?[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}\}?$/i.test(v))return 'guid';
  if(/^s-1(-\d{1,10}){2,14}$/i.test(v))return 'sid';
  if(isDn(v))return 'dn';
  if(/^[^\s\\@]+\\[^\\@]+$/.test(v))return 'account';
  if(/^[^\s@]+@[^\s@]+$/.test(v))return 'mail';
  return /[\p{L}\p{N}]/u.test(v)&&v.length<=256?'text':''
 }
 // Séparateurs d’une ligne : tabulation d’un tableur, point-virgule, et virgule seulement si tout tient sur
 // une ligne. « Martin, Claire » reste un nom, une virgule dans un DN aussi.
 function cells(line,single){
  if(line.includes('\t'))return line.split('\t');
  return line.split(/(?<!\\);/).flatMap(part=>single&&!isDn(bare(part))?part.split(','):[part])
 }
 function read(text,{max=2000,column=null}={}){
  const items=[],ignored=[],seen=new Map(),raw=(typeof text==='string'?text:'').split(/\r\n|\r|\n/),filled=raw.filter(l=>tidy(l)),single=filled.length===1,table=filled.some(l=>l.includes('\t'));
  let pick=Number.isInteger(column)?column:null,first=true,over=0;
  const push=(line,value)=>{
   const v=bare(value),type=kind(v);
   if(!v)return;
   if(!type){ignored.push({line,text:v.slice(0,120),why:'Non reconnu'});return}
   const key=type==='guid'?v.replace(/[{}]/g,'').toLowerCase():fold(v);
   if(seen.has(key)){ignored.push({line,text:v,why:'Déjà à la ligne '+seen.get(key)});return}
   seen.set(key,line);if(items.length<max)items.push({line,kind:type,value:v,key});else over++
  };
  raw.forEach((body,i)=>{
   if(!tidy(body))return;
   const part=cells(body,single),names=part.map(c=>fold(bare(c))),start=first;first=false;
   // Ligne d’en-tête : elle désigne la colonne à lire dans un tableau.
   if(start&&!single&&names.some(n=>HEADERS.has(n))&&names.every(n=>!n||HEADERS.has(n)||table)){
    pick??=table?names.findIndex(n=>HEADERS.has(n)):null;ignored.push({line:i+1,text:tidy(body).slice(0,120),why:'En-tête'});return
   }
   if(!body.includes('\t')){part.forEach(c=>push(i+1,c));return}
   const cell=pick===null?part.find(c=>kind(bare(c))):part[pick];
   if(!bare(cell??''))ignored.push({line:i+1,text:tidy(body).slice(0,120),why:'Colonne vide'});else push(i+1,cell)
  });
  return {items,ignored,over}
 }

 const words=v=>fold(v).replace(/,/g,' ').split(/\s+/).filter(Boolean).sort().join(' ');
 const machine=v=>v.replace(/\$$/,'');
 function index(objects){
  const map=new Map(),add=(key,o)=>{if(!key)return;const l=map.get(key);if(!l)map.set(key,[o]);else if(!l.includes(o))l.push(o)};
  for(const o of list(objects)){
   if(!o?.guid)continue;
   add('g:'+fold(o.guid).replace(/[{}]/g,''),o);add(o.sid&&'s:'+fold(o.sid),o);add(o.dn&&'d:'+fold(o.dn).replace(/\s*([,=])\s*/g,'$1'),o);
   for(const v of [o.upn,o.mail])add(v&&'m:'+fold(v),o);
   for(const v of [o.login,o.dns,fold(o.dns).split('.')[0]])add(v&&'t:'+machine(fold(v)),o);
   add(o.name&&'w:'+words(machine(tidy(o.name))),o)
  }
  return map
 }
 // `domain` : nom court du domaine lu. Un compte écrit avec un autre domaine n’est pas cherché ici.
 function candidates(item,map,domain){
  const at=(...keys)=>[...new Set(keys.flatMap(k=>map.get(k)||[]))];
  if(item.kind==='guid')return at('g:'+item.key);
  if(item.kind==='sid')return at('s:'+item.key);
  if(item.kind==='dn')return at('d:'+item.key.replace(/\s*([,=])\s*/g,'$1'));
  if(item.kind==='mail')return at('m:'+item.key);
  if(item.kind==='account'){const [own,login]=item.key.split('\\');return domain&&own!==fold(domain)?null:at('t:'+machine(login))}
  const key=machine(item.key),direct=at('t:'+key);
  return direct.length?direct:at('w:'+words(key))
 }
 function match(items,objects,{expected='any',domain='',max=100}={}){
  const map=index(objects),rows=[],taken=new Map(),counts={found:0,ambiguous:0,absent:0,type:0,duplicate:0};
  for(const item of list(items)){
   const all=candidates(item,map,domain),right=(all||[]).filter(o=>expected==='any'||o.type===expected);
   let state='absent',found=right,of=null;
   if(all===null)state='absent';
   else if(right.length>1)state='ambiguous';
   else if(right.length){of=taken.get(right[0].guid)??null;state=of?'duplicate':'found';if(!of)taken.set(right[0].guid,item.line)}
   else if(all.length){state='type';found=all}
   counts[state]++;rows.push({item,state,objects:found,of,foreign:all===null})
  }
  // Au-delà de la limite, la sélection s’arrête et le reste est annoncé.
  const found=rows.filter(r=>r.state==='found').map(r=>r.objects[0].guid);
  return {rows,counts,selection:found.slice(0,max),over:Math.max(0,found.length-max)}
 }
 const TYPES={user:'compte',computer:'ordinateur',group:'groupe'},name=o=>tidy(o.name)||tidy(o.login)||o.guid;
 function verdict(r){
  if(r.foreign)return 'Autre domaine';
  if(r.state==='found')return 'Trouvé';
  if(r.state==='duplicate')return 'Même objet que la ligne '+r.of;
  if(r.state==='ambiguous')return plural(r.objects.length,'réponse')+', à préciser';
  return r.state==='type'?'Type inattendu : '+[...new Set(r.objects.map(o=>TYPES[o.type]||'autre objet'))].join(', '):'Absent'
 }
 const table=result=>({columns:['Ligne','Saisie','Résultat','Objet'],rows:result.rows.map(r=>[String(r.item.line),r.item.value,verdict(r),r.objects.map(name).join(' | ')])});
 function summary(result){
  const c=result.counts,out=[plural(c.found,'trouvé')];
  if(c.ambiguous)out.push(plural(c.ambiguous,'à préciser','à préciser'));
  if(c.absent)out.push(plural(c.absent,'absent'));
  if(c.type)out.push(plural(c.type,'d’un autre type','d’un autre type'));
  if(c.duplicate)out.push(plural(c.duplicate,'en double','en double'));
  if(result.over)out.push(plural(result.over,'non sélectionné')+' au-delà de '+result.selection.length);
  return out.join(' · ')
 }
 window.wxCollage=Object.freeze({read,match,verdict,table,summary})
})();
