;(()=>{
 'use strict';
 // Présentation pour l’extérieur : sites, postes, personnes et petits effectifs masqués.
 const MASK='[masqué]',SCOPE='Périmètre masqué',SOURCE='Source masquée';
 const str=v=>typeof v==='string'?v:'',arr=v=>Array.isArray(v)?v:[];
 const fold=v=>str(v).normalize('NFD').replace(/\p{M}/gu,'').toLowerCase().replace(/œ/g,'oe').replace(/æ/g,'ae').replace(/ß/g,'ss');
 const copy=v=>Array.isArray(v)?v.map(copy):v&&typeof v==='object'?Object.fromEntries(Object.entries(v).map(([k,x])=>[k,copy(x)])):v;
 // Un nombre affiché à la française porte des espaces et une virgule.
 const count=v=>typeof v==='number'?(Number.isFinite(v)?v:null)
  :/^\d[\d\s]*(?:[.,]\d+)?$/.test(str(v).trim())?Number(v.replace(/\s/g,'').replace(',','.')):null;
 // Mots et séparateurs : un mot de plus que de séparateurs intérieurs, extrémités comprises.
 function cut(text){
  const words=[],gaps=[];let last=0;
  for(const m of text.normalize('NFC').matchAll(/[\p{L}\p{N}\p{M}_]+/gu)){gaps.push(text.normalize('NFC').slice(last,m.index));words.push(m[0]);last=m.index+m[0].length}
  gaps.push(text.normalize('NFC').slice(last));return {words,gaps,plain:words.map(fold)}
 }
 function letters(sites){
  const codes=[...new Set(arr(sites).map(s=>str(s?.code).trim()).filter(Boolean))].sort((a,b)=>a<b?-1:a>b?1:0);
  return new Map(codes.map((code,i)=>{let n=i,out='';do{out=String.fromCharCode(65+n%26)+out;n=Math.floor(n/26)-1}while(n>=0);return [code,'Site '+out]}))
 }
 // Un nom de moins de trois signes (« PA », « AD ») ne se remplace que s’il occupe tout le champ.
 function lexicon(d){
  const names=letters(d?.sites),terms=new Map(),whole=new Map();let longest=0;
  const add=(text,to,kind)=>{
   const {plain}=cut(str(text));if(!plain.length)return;
   const key=plain.join(' ');if(!whole.has(key))whole.set(key,{to,kind});
   if(plain.join('').length<3)return;
   if(!terms.has(key)){terms.set(key,{to,kind});longest=Math.max(longest,plain.length)}
  };
  // Le nom d’un site l’emporte sur la ville d’un autre ; une ville à plusieurs sites ne désigne aucune lettre.
  const sites=arr(d?.sites).map(s=>[s,names.get(str(s?.code).trim())]).filter(([,to])=>to),towns=new Map();
  for(const read of [s=>[s.name,s.code],s=>arr(s.aliases)])for(const [s,to] of sites)for(const t of read(s))add(t,to,'sites');
  for(const [s,to] of sites){const t=fold(s.town).trim();towns.set(t,towns.has(t)&&towns.get(t)!==to?MASK:to)}
  for(const [s] of sites)add(s.town,towns.get(fold(s.town).trim()),'sites');
  for(const h of arr(d?.hosts))add(h,MASK,'hosts');
  for(const u of arr(d?.users))add(u,MASK,'users');
  return {names,terms,whole,longest}
 }
 // Identifiants reconnus à leur forme, même absents du lexique. Rend le nombre de mots pris.
 function shape({words,gaps},i){
  const run=(from,signs)=>{let j=from;while(j+1<words.length&&signs.includes(gaps[j+1])&&gaps[j+1])j++;return j};
  const mail=run(i,'.-+');
  if(gaps[mail+1]==='@'&&mail+1<words.length)return ['users',run(mail+1,'.-')-i+1];
  const v4=run(i,'.');
  if(v4-i===3&&words.slice(i,i+4).every(w=>/^\d{1,3}$/.test(w)&&+w<256))return ['hosts',4];
  const hex=(w,...sizes)=>/^[0-9a-f]+$/i.test(w)&&sizes.includes(w.length);
  if(hex(words[i],32))return ['hosts',1];
  if([8,4,4,4,12].every((n,k)=>i+k<words.length&&hex(words[i+k],n)&&(!k||gaps[i+k]==='-')))return ['hosts',5];
  let six=i;while(six+1<words.length&&(gaps[six+1]===':'||gaps[six+1]==='::'||gaps[six+1]==='-')&&hex(words[six+1],1,2,3,4))six++;
  if(hex(words[i],1,2,3,4)&&(six-i>=5||words.slice(i,six+1).length>1&&gaps.slice(i+1,six+1).includes('::')))return ['hosts',six-i+1];
  const dns=run(i,'.-');
  if(gaps.slice(i+1,dns+1).includes('.')&&/^\p{L}{2,}$/u.test(words[dns])&&/\p{L}/u.test(words[i]))return ['hosts',dns-i+1];
  return null
 }
 function hide(text,lex,hidden){
  const t=cut(str(text)),one=lex.whole.get(t.plain.join(' '));
  if(one){if(one.kind!=='sites')hidden[one.kind]++;return t.gaps[0]+one.to+t.gaps.at(-1)}
  let out='';
  for(let i=0;i<t.words.length;){
   const form=shape(t,i);let to=MASK,kind=form?.[0],n=form?.[1]||0;
   for(let k=Math.min(lex.longest,t.words.length-i);k>n;k--){const hit=lex.terms.get(t.plain.slice(i,i+k).join(' '));if(hit){({to,kind}=hit);n=k}}
   if(n&&kind!=='sites')hidden[kind]++;
   out+=t.gaps[i]+(n?to:t.words[i]);i+=n||1
  }
  return out+t.gaps.at(-1)
 }
 const items=content=>arr(content?.pages).flatMap(p=>arr(p?.items));
 // La ligne à masquer en plus : seule masquée, une valeur se retrouve par soustraction d’un total affiché.
 function second(rows,masked,shown){
  if(masked.size!==1)return -1;
  const parts=rows.map((r,i)=>[i,count(r?.value)]).filter(([,n])=>n!==null),sum=parts.reduce((s,[,n])=>s+n,0);
  const total=parts.find(([i,n])=>/^total\b/.test(fold(rows[i].label).trim())||parts.length>2&&n*2===sum);
  if(!total&&!shown.has(sum))return -1;
  const next=parts.filter(p=>p!==total&&p[1]>0&&!masked.has(p[0])).sort((a,b)=>a[1]-b[1])[0];
  return next?next[0]:-1
 }
 function apply(content,dictionary,{small=5}={}){
  const lex=lexicon(dictionary),hidden={hosts:0,users:0,small:0},out=copy(content),clean=v=>typeof v==='string'?hide(v,lex,hidden):v;
  const shown=new Set(items(content).flatMap(i=>arr(i?.rows)).map(r=>count(r?.value)));let notes=0;
  out.title=clean(out.title);out.stamp=clean(out.stamp);out.scope=SCOPE;out.source=SOURCE;
  for(const page of arr(out.pages)){page.title=clean(page.title);if(str(page.notes).trim())notes++;page.notes=''}
  for(const item of items(out)){
   item.title=clean(item.title);item.text=clean(item.text);
   const rows=arr(item.rows),masked=new Set();
   rows.forEach((r,i)=>{const n=count(r?.value);if(n>0&&n<small)masked.add(i)});
   const more=second(rows,masked,shown);if(more>=0)masked.add(more);
   hidden.small+=masked.size;
   rows.forEach((r,i)=>{
    r.label=clean(r.label);if(typeof r.site==='string')r.site=lex.names.get(r.site.trim())||clean(r.site)||MASK;
    r.value=masked.has(i)?(i===more?MASK:'< '+small):clean(r.value)
   })
  }
  const sites=new Map(arr(dictionary?.sites).map(s=>[str(s?.code).trim(),str(s?.name)]));
  return {content:out,map:[...lex.names].map(([code,letter])=>({letter,code,name:sites.get(code)||''})),hidden,notes}
 }
 // Relecture par une autre méthode : tout est collé, « PC 01 », « PC_01 » et « pc01 » se valent.
 function leaks(content,dictionary,{small=5}={}){
  const found=[],glue=v=>fold(v).replace(/[^\p{L}\p{N}]/gu,''),known=new Map(),exact=new Map();
  const learn=(kind,v)=>{const k=glue(v);if(k)(k.length<3?exact:known).set(k,kind)};
  for(const s of arr(dictionary?.sites))[s?.name,s?.town,s?.code,...arr(s?.aliases)].forEach(v=>learn('site',v));
  arr(dictionary?.users).forEach(v=>learn('personne',v));arr(dictionary?.hosts).forEach(v=>learn('poste',v));
  const longest=Math.max(0,...[...known.keys()].map(k=>k.length));
  const look=(where,value)=>{
   const text=str(value);if(!text||/^Site [A-Z]+$/.test(text))return;
   const put=(kind,excerpt)=>found.push({where,kind,excerpt:excerpt.slice(0,80)});
   if(exact.has(glue(text)))put(exact.get(glue(text)),text);
   const mail=/\S+@\S+/.exec(text),ip=/(?:\d{1,3}\.){3}\d{1,3}/.exec(text),id=/[0-9a-f]{8}-?(?:[0-9a-f]{4}-?){3}[0-9a-f]{12}/i.exec(text);
   if(mail)put('messagerie',mail[0]);if(ip&&ip[0].split('.').every(n=>+n<256))put('adresse IP',ip[0]);if(id)put('UUID',id[0]);
   const parts=text.split(/[^\p{L}\p{N}\p{M}]+/u).filter(Boolean),plain=parts.map(glue);
   for(let i=0;i<parts.length;i++)for(let j=i,k='';j<parts.length&&k.length<=longest;j++){
    k+=plain[j];if(known.has(k)){put(known.get(k),parts.slice(i,j+1).join(' '));i=j;break}
   }
  };
  look('titre',content?.title);look('date',content?.stamp);look('périmètre',content?.scope);look('source',content?.source);
  arr(content?.pages).forEach((page,p)=>{
   const at='page '+(p+1);look(at+', titre',page?.title);
   if(str(page?.notes).trim())found.push({where:at+', notes',kind:'notes',excerpt:page.notes.slice(0,80)});
   arr(page?.items).forEach((item,n)=>{
    const here=at+', élément '+(n+1);look(here+', titre',item?.title);look(here+', texte',item?.text);
    arr(item?.rows).forEach((r,l)=>{
     const row=here+', ligne '+(l+1);look(row,r?.label);look(row,r?.value);look(row,r?.site);
     const v=count(r?.value);if(v>0&&v<small)found.push({where:row,kind:'petit effectif',excerpt:String(r.value)})
    })
   })
  });
  return found
 }
 window.wxAnonyme=Object.freeze({letters,apply,leaks})
})();
