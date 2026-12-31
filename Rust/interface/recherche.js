;(()=>{
 'use strict';
 // Lit une recherche de postes et la rend en conditions. Aucun accès au document ni au relevé :
 // Postes, les vues enregistrées et les essais partagent ainsi exactement les mêmes règles.
 const fold=v=>String(v??'').normalize('NFD').replace(/\p{M}/gu,'').toLowerCase().trim();
 const HOUR=3600000,DAY=24*HOUR,SKEW=10*60000;
 const units={h:[HOUR,'heure','heures'],j:[DAY,'jour','jours'],s:[7*DAY,'semaine','semaines'],m:[30*DAY,'mois','mois'],a:[365*DAY,'an','ans']};
 const signs=['>=','<=','>','<','='];
 const quantity=new Intl.NumberFormat('fr-FR',{maximumFractionDigits:2});
 const fail=text=>({error:text});
 const missing='Ajoutez une valeur après le nom du champ.';
 const pad=n=>String(n).padStart(2,'0');

 // Une adresse mal écrite n’est jamais réparée : 010.1.2.3 n’est pas 10.1.2.3.
 function ipv4(text){
  const parts=text.split('.');
  if(parts.length!==4)return null;
  let out=0;
  for(const p of parts){
   if(!/^\d{1,3}$/.test(p)||p.length>1&&p[0]==='0'||Number(p)>255)return null;
   out=out*256+Number(p)
  }
  return out
 }
 const within=(address,base,bits)=>{
  const width=2**(32-bits);
  return Math.floor(address/width)===Math.floor(base/width)
 };
 const nets=text=>{const [a,b]=text.split('/');return [ipv4(a),Number(b)]};
 const privates=['10.0.0.0/8','172.16.0.0/12','192.168.0.0/16'].map(nets);
 const others=['0.0.0.0/8','127.0.0.0/8','169.254.0.0/16','224.0.0.0/3','100.64.0.0/10'].map(nets);
 const inside=(list,n)=>list.some(([base,bits])=>within(n,base,bits));
 const addresses=text=>String(text||'').split(/[\s,;|]+/).filter(Boolean);
 const ranges={
  privee:['adresse privée',a=>{const n=ipv4(a);return n!==null&&inside(privates,n)}],
  publique:['adresse publique',a=>{const n=ipv4(a);return n!==null&&!inside(privates,n)&&!inside(others,n)}],
  automatique:['adresse automatique (169.254)',a=>{const n=ipv4(a);return n!==null&&within(n,...nets('169.254.0.0/16'))}],
  v6:['adresse IPv6',a=>a.includes(':')]
 };

 function day(text){
  let m=/^(\d{1,2})\/(\d{1,2})\/(\d{4})$/.exec(text),y,mo,d;
  if(m)[,d,mo,y]=m;
  else{m=/^(\d{4})-(\d{2})-(\d{2})$/.exec(text);if(!m)return null;[,y,mo,d]=m}
  const start=new Date(Number(y),mo-1,Number(d));
  if(start.getFullYear()!==Number(y)||start.getMonth()!==mo-1||start.getDate()!==Number(d))return null;
  // Le lendemain se calcule au calendrier : un jour de changement d’heure dure 23 ou 25 heures.
  const next=new Date(start);next.setDate(next.getDate()+1);
  return {start:start.getTime(),next:next.getTime(),label:pad(d)+'/'+pad(mo)+'/'+y}
 }

 // Découpe sans perdre la position de chaque critère dans le texte : retirer un critère
 // ne réécrit pas le reste de la saisie. Entre guillemets, aucun caractère n’est un opérateur.
 function split(text){
  const chunks=[];let chars=[],start=-1,quoted=false,join=false,end=0;
  const close=()=>{if(start>=0)chunks.push({chars,start,end});chars=[];start=-1};
  for(let i=0;i<text.length;i++){
   const ch=text[i];
   if(ch==='"'){if(start<0)start=i;quoted=!quoted;end=i+1;join=false;continue}
   if(!quoted&&/\s/.test(ch)){if(start>=0&&!join)close();continue}
   if(!quoted&&ch==='|'){
    if(start<0&&chunks.length)({chars,start}=chunks.pop());
    if(start<0)start=i;
    chars.push(['|',false]);join=true;end=i+1;continue
   }
   if(start<0)start=i;
   join=false;chars.push([ch,quoted]);end=i+1
  }
  if(quoted)return fail('Fermez les guillemets pour terminer la recherche.');
  close();
  return {chunks:chunks.filter(c=>c.chars.length)}
 }
 const text=chars=>chars.map(c=>c[0]).join('');
 // Les barres saisies hors guillemets séparent les valeurs acceptées.
 function choices(chars){
  const out=[[]];
  for(const c of chars)if(c[0]==='|'&&!c[1])out.push([]);else out[out.length-1].push(c);
  return out.filter(list=>text(list).trim())
 }

 function age(sign,count,unit,f){
  const [size,one,many]=units[unit],limit=count*size,label=quantity.format(count)+' '+(count>1?many:one);
  if(!sign||sign==='=')return fail('Précisez plus ou moins : '+f.name+':>'+count+unit+' ou '+f.name+':<'+count+unit+'.');
  const older=sign[0]==='>';
  return {detail:(older?'il y a plus de ':'il y a moins de ')+label,test:(r,now)=>{
   const t=f.value(r);if(t===null)return false;
   const gone=now-t;
   // Une date nettement future ne compte ni comme récente ni comme ancienne.
   return gone>=-SKEW&&(older?sign==='>='?gone>=limit:gone>limit:sign==='<='?gone<=limit:gone<limit)
  }}
 }
 function dated(sign,value,f){
  const span=/^(\d{1,4})([hjsma])$/.exec(value);
  if(span)return age(sign,Number(span[1]),span[2],f);
  const d=day(value);
  if(!d){
   if(!sign)return null;
   return fail('Date ou durée illisible. Exemples : '+f.name+':>30j ou '+f.name+':>30/12/2026.')
  }
  const tests={
   '=':['le ',t=>t>=d.start&&t<d.next],'>':['après le ',t=>t>=d.next],'<':['avant le ',t=>t<d.start],
   '>=':['à partir du ',t=>t>=d.start],'<=':['jusqu’au ',t=>t<d.next]
  };
  const [word,test]=tests[sign||'='];
  return {detail:word+d.label,test:r=>{const t=f.value(r);return t!==null&&test(t)}}
 }
 function measured(sign,value,f){
  const m=/^(\d{1,9}(?:[.,]\d{1,3})?)([a-z%]*)$/.exec(value);
  const unit=m&&(m[2]||f.unit||''),size=m&&(unit?f.units?.[unit]:1);
  if(!size)return fail('Nombre illisible. Exemple : '+f.name+':'+(f.example||'<10')+'.');
  const n=Number(m[1].replace(',','.')),limit=n*size;
  const words={'>':'plus de ','<':'moins de ','>=':'au moins ','<=':'au plus ','=':''};
  const tests={'>':v=>v>limit,'<':v=>v<limit,'>=':v=>v>=limit,'<=':v=>v<=limit,'=':v=>v===limit};
  return {detail:words[sign||'=']+quantity.format(n)+(unit?' '+(f.labels?.[unit]||unit):''),
   test:r=>{const v=f.value(r);return Number.isFinite(v)&&tests[sign||'='](v)}}
 }
 function network(value,f){
  if(value.includes('/')){
   const m=/^([\d.]+)\/(\d{1,2})$/.exec(value),base=m&&ipv4(m[1]),bits=m&&Number(m[2]);
   if(!m||base===null||bits>32)return fail('Réseau illisible. Exemple : '+f.name+':10.1.0.0/16.');
   return {detail:'réseau '+value,test:r=>addresses(f.value(r)).some(a=>{const n=ipv4(a);return n!==null&&within(n,base,bits)})}
  }
  if(ranges[value])return {detail:ranges[value][0],test:r=>addresses(f.value(r)).some(ranges[value][1])};
  // « 10.1. » désigne le début de l’adresse, pas 110.1.x.
  if(/^\d{1,3}(?:\.\d{1,3}){0,2}\.$/.test(value))return {detail:'commence par '+value,test:r=>addresses(f.value(r)).some(a=>a.startsWith(value))};
  return null
 }
 const empty=(f,r)=>{const v=f.value(r);return v===null||v===undefined||v===''||typeof v==='number'&&Number.isNaN(v)};

 function one(f,chars){
  const shown=text(chars).trim(),value=fold(shown),literal=chars.every(c=>c[1]);
  if(!value)return fail(missing);
  if(!literal){
   const mark=/^\[(.+)\]$/.exec(value)?.[1];
   if(mark){
    if(mark==='absent')return {detail:'non renseigné',test:r=>empty(f,r)};
    if(mark==='present')return {detail:'renseigné',test:r=>!empty(f,r)};
    const own=f.marks?.[mark];
    if(own)return {detail:own.title,test:own.test};
    const known=['absent','present',...Object.keys(f.marks||{})].map(m=>f.name+':['+m+']');
    return fail('Valeur inconnue. Possibles : '+known.join(', ')+'.')
   }
   const sign=signs.find(s=>value.startsWith(s))||'',rest=value.slice(sign.length).trim();
   if(sign&&!rest)return fail(missing);
   const special=f.type==='date'?dated(sign,rest,f):f.type==='number'?measured(sign,rest,f):f.type==='ip'?network(value,f):null;
   if(special)return special
  }
  // Une adresse complète reste exacte, avec ou sans guillemets : 10.1.2.10 n’est pas 110.1.2.10.
  if(f.type==='ip'&&ipv4(value)!==null)return {detail:shown,test:r=>addresses(f.value(r)).includes(value)};
  if(f.type==='number')return fail('Nombre illisible. Exemple : '+f.name+':'+(f.example||'<10')+'.');
  const code=f.state?.(value);
  if(code)return {detail:f.label?.(code)||shown,test:r=>f.value(r)===code};
  if(f.type==='exact')return {detail:shown,test:r=>f.value(r)===value};
  const read=f.shown||f.value;
  return {detail:shown,test:r=>String(read(r)??'').includes(value)}
 }

 function create({fields,words,names,now=Date.now}){
  const known=new Map();
  for(const f of fields)for(const name of [f.key,f.name,...(f.aliases||[])])if(!known.has(fold(name)))known.set(fold(name),f);
  function condition(chunk,source){
   let {chars}=chunk;
   const exclude=chars.length>1&&chars[0][0]==='-'&&!chars[0][1];
   if(exclude)chars=chars.slice(1);
   const colon=chars.findIndex(c=>c[0]===':'&&!c[1]);
   const f=colon>0?known.get(fold(text(chars.slice(0,colon)))):null;
   const base={exclude,source,start:chunk.start,end:chunk.end,key:f?.key||''};
   if(f){
    const list=choices(chars.slice(colon+1));
    if(!list.length)return fail(missing);
    const parts=[];
    for(const item of list){const part=one(f,item);if(part.error)return part;parts.push(part)}
    return {...base,title:f.title,detail:parts.map(p=>p.detail).join(' ou '),
     test:parts.length===1?parts[0].test:(r,t)=>parts.some(p=>p.test(r,t))}
   }
   if(chars.some(c=>c[0]==='|'&&!c[1])){
    const shown=choices(chars).map(c=>text(c).trim()),set=new Set(shown.map(v=>fold(v).replace(/\.$/,'')));
    if(!set.size)return fail('Ajoutez un nom de poste avant ou après la barre.');
    return {...base,names:[...set],title:'Noms',detail:shown.slice(0,3).join(', ')+(shown.length>3?' et '+(shown.length-3)+(shown.length>4?' autres':' autre'):''),
     test:r=>names(r).some(n=>set.has(n))}
   }
   const value=fold(text(chars));
   if(!value)return null;
   return {...base,title:'Texte',detail:text(chars).trim(),test:r=>words(r).includes(value)}
  }
  function read(query){
   const source=String(query??''),{chunks,error}=split(source);
   if(error)return {conditions:[],error};
   const conditions=[];
   for(const chunk of chunks){
    const c=condition(chunk,source.slice(chunk.start,chunk.end));
    if(c?.error)return {conditions:[],error:c.error};
    if(c)conditions.push(Object.freeze(c))
   }
   return {conditions,error:''}
  }
  const hit=(c,r,t)=>c.exclude!==c.test(r,t);
  // L’instant est fixé une fois : une même liste ne change pas pendant son propre calcul.
  function matcher(conditions,at=now()){return r=>conditions.every(c=>hit(c,r,at))}
  // Pour chaque critère : combien de postes il garde seul, et combien reviendraient sans lui.
  function effects(rows,conditions,at=now()){
   const out=conditions.map(()=>({alone:0,without:0}));
   for(const r of rows){
    let refused=-1,count=0;
    conditions.forEach((c,i)=>{if(hit(c,r,at))out[i].alone++;else{refused=i;count++}});
    if(count===0)for(const o of out)o.without++;
    else if(count===1)out[refused].without++
   }
   return out
  }
  const tidy=s=>s.replace(/\s+/g,' ').trim();
  function without(query,start){
   const source=String(query??''),c=read(source).conditions.find(c=>c.start===start);
   return c?tidyOutside(source.slice(0,c.start))+(tidyOutside(source.slice(c.end))&&tidyOutside(source.slice(0,c.start))?' ':'')+tidyOutside(source.slice(c.end)):source
  }
  // Les espaces d’une expression entre guillemets font partie de la recherche.
  function tidyOutside(s){return s.split('"').map((part,i)=>i%2?part:part.replace(/\s+/g,' ')).join('"').trim()}
  const same=(a,b)=>a.key===b.key&&a.exclude===b.exclude&&a.title===b.title&&fold(a.detail)===fold(b.detail)&&String(a.names)===String(b.names);
  function add(query,fragment){
   const now=read(query),extra=read(fragment);
   if(extra.error||!extra.conditions.length)return String(query??'');
   const fresh=now.error?extra.conditions:extra.conditions.filter(c=>!now.conditions.some(o=>same(o,c)));
   return [tidyOutside(String(query??'')),...fresh.map(c=>c.source)].filter(Boolean).join(' ')
  }
  // Un clic sur un autre site remplace le site, il ne cumule pas deux sites impossibles.
  function replace(query,key,fragment){
   let left=String(query??'');
   for(const c of read(left).conditions.filter(c=>c.key===key).reverse())left=without(left,c.start);
   return add(left,fragment)
  }
  function write(key,value,exclude=false){
   const f=fields.find(f=>f.key===key),shown=tidy(String(value??''));
   if(!f||!shown||shown.includes('"'))return '';
   const plain=!/[\s|]/.test(shown)&&!/^[[<>=]/.test(shown);
   return (exclude?'-':'')+f.name+':'+(plain?shown:'"'+shown+'"')
  }
  return Object.freeze({read,matcher,effects,without,add,replace,write})
 }
 window.wxRecherche=Object.freeze({create,fold,ipv4,addresses})
})();
