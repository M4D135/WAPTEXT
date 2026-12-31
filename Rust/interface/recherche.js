;(()=>{
 'use strict';
 // Lit une recherche de postes et la rend en conditions. Aucun accès au document ni au relevé :
 // Postes, les vues enregistrées et les essais partagent ainsi exactement les mêmes règles.
 const bare=v=>String(v??'').normalize('NFD').replace(/\p{M}/gu,'').toLowerCase().replace(/[œæ]/g,c=>c==='œ'?'oe':'ae'),fold=v=>bare(v).trim();
 const HOUR=3600000,DAY=24*HOUR,SKEW=10*60000;
 const units={h:[HOUR,'heure','heures'],j:[DAY,'jour','jours'],s:[7*DAY,'semaine','semaines'],m:[30*DAY,'mois','mois'],a:[365*DAY,'an','ans']};
 const signs=['>=','<=','>','<','='];
 const quantity=new Intl.NumberFormat('fr-FR',{maximumFractionDigits:2});
 const natural=new Intl.Collator('fr',{numeric:true,sensitivity:'base'}).compare;
 // need : ce qui manque au relevé pour répondre. Vide, c’est la recherche qui est mal écrite.
 const fail=(text,need='')=>({error:text,need});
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
   // Deux guillemets de suite, dans une expression entre guillemets, en écrivent un seul.
   if(ch==='"'&&quoted&&text[i+1]==='"'){chars.push([ch,true]);end=++i+1;continue}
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
  const older=sign[0]==='>',word={'>':'plus de ','<':'moins de ','>=':'au moins ','<=':'au plus '}[sign];
  return {detail:'il y a '+word+label,test:(r,now)=>{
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
 const empty=(f,r)=>{const v=f.value(r);return v===null||v===undefined||v===''||typeof v==='number'&&Number.isNaN(v)||Array.isArray(v)&&!v.length};
 // Hors guillemets, * remplace une suite de caractères, même vide, et ? un seul caractère.
 const wild=chars=>chars.some(c=>!c[1]&&(c[0]==='*'||c[0]==='?'));
 function mask(chars){
  const ANY={},ONE={},pattern=[];
  for(const [ch,literal] of chars){
   if(!literal&&ch==='?')pattern.push(ONE);
   else if(literal||ch!=='*')pattern.push(...bare(ch));
   else if(pattern.at(-1)!==ANY)pattern.push(ANY)
  }
  return t=>{
   let i=0,k=0,star=-1,next=0;
   while(i<t.length){
    if(pattern[k]===ANY){star=k++;next=i}
    else if(pattern[k]===ONE||pattern[k]===t[i]){k++;i++}
    else if(star>=0){k=star+1;i=++next}
    else return false
   }
   return k===pattern.length||k===pattern.length-1&&pattern[k]===ANY
  }
 }
 function shape(value){
  const inner=value.replace(/^\*+|\*+$/g,''),head=value.startsWith('*'),tail=value.endsWith('*');
  if(!inner)return 'quelconque';
  return (/[*?]/.test(inner)||!head&&!tail?'de la forme '+value:(head&&tail?'contient ':head?'finit par ':'commence par ')+inner)
 }
 const ranks={'>':['supérieur à ',c=>c>0],'<':['inférieur à ',c=>c<0],'>=':['au moins ',c=>c>=0],'<=':['au plus ',c=>c<=0]};
 function since(value,f){
  const m=/^>?(\d{1,4})([jsma])$/.exec(value);
  if(!m)return fail('Indiquez une durée. Exemple : '+f.name+':'+f.example+'.');
  const [size,one,many]=units[m[2]],n=Number(m[1]);
  return {op:'since',value:m[1]+m[2],detail:'depuis plus de '+quantity.format(n)+' '+(n>1?many:one),test:(r,now)=>f.test(r,n*size,now)}
 }

 function single(f,chars){
  const shown=text(chars).trim(),value=fold(shown);
  if(!value)return fail(missing);
  const read=f.shown||f.value,texts=r=>{const v=read(r);return Array.isArray(v)?v:[String(v??'')]};
  let sign='';
  if(!chars.every(c=>c[1])){
   const mark=/^\[(.+)\]$/.exec(value)?.[1];
   if(mark){
    if(mark==='absent'||mark==='present'){
     const lack=mark==='absent';
     return {op:mark,value:'',detail:lack?'non renseigné':'renseigné',test:r=>empty(f,r)===lack}
    }
    const own=f.marks?.[mark];
    if(own){const why=own.missing?.();return why?fail(why,'data'):{op:'mark',value:mark,detail:own.title instanceof Function?own.title():own.title,test:own.test}}
    const known=['absent','present',...Object.keys(f.marks||{})].map(m=>f.name+':['+m+']');
    return fail('Valeur inconnue. Possibles : '+known.join(', ')+'.')
   }
   if(f.type==='since')return since(value,f);
   sign=signs.find(s=>value.startsWith(s)&&chars.slice(0,s.length).every(c=>!c[1]))||''
  }
  const rest=value.slice(sign.length).trim(),raw=shown.slice(sign.length).trim(),body=chars.slice(sign.length);
  if(!rest)return fail(missing);
  if(sign||!chars.every(c=>c[1])){
   const special=f.type==='date'?dated(sign,rest,f):f.type==='number'?measured(sign,rest,f):f.type==='ip'&&!sign?network(value,f):null;
   if(special)return special.error?special:{op:sign||'is',value:raw,...special}
  }
  if(f.type==='number')return fail('Nombre illisible. Exemple : '+f.name+':'+(f.example||'<10')+'.');
  const same=!sign||sign==='=',loose=wild(body);
  if(same&&!loose){
   // Une adresse complète reste exacte, avec ou sans guillemets : 10.1.2.10 n’est pas 110.1.2.10.
   if(f.type==='ip'&&ipv4(rest)!==null)return {op:'is',value:raw,detail:raw,test:r=>addresses(f.value(r)).includes(rest)};
   const code=f.state?.(rest);
   if(code)return {op:'is',value:raw,detail:f.label?.(code)||raw,test:r=>f.value(r)===code};
   if(sign||f.type==='exact')return {op:'is',value:raw,detail:raw,whole:rest,texts,test:r=>texts(r).includes(rest)}
  }
  if(same&&loose){const hit=mask(body);return {op:'like',value:raw,detail:shape(raw),test:r=>texts(r).some(hit)}}
  if(!same){
   // Ordre naturel : 2.6.10 vient après 2.6.2. Une valeur absente ne se compare à rien.
   const [word,test]=ranks[sign];
   return {op:sign,value:raw,detail:word+raw,test:r=>{const t=texts(r)[0];return !!t&&test(natural(t,rest))}}
  }
  return {op:'has',value:raw,detail:'contient '+raw,test:r=>texts(r).some(t=>t.includes(rest))}
 }
 // Un poste dont la mesure manque ne prouve rien : « sauf ce groupe » ne le retient pas, seul [absent] le retrouve.
 const proof=(f,parts)=>f.measured&&parts.some(p=>p.op!=='absent'&&p.op!=='present')?f.measured:()=>true;
 // Un point d’exclamation écarte une seule des valeurs d’un critère, le signe moins l’écarte en entier.
 function one(f,chars){
  const flip=chars.length>1&&chars[0][0]==='!'&&!chars[0][1],part=single(f,flip?chars.slice(1):chars);
  if(part.error||!flip)return part;
  const sure=proof(f,[part]);
  return {...part,flip,detail:'sauf '+part.detail,test:(r,t)=>!part.test(r,t)&&sure(r)}
 }

 // Mille valeurs cochées dans une colonne se cherchent dans un ensemble, pas une à une.
 function any(parts){
  if(parts.length===1)return parts[0].test;
  const whole=parts.filter(p=>p.whole!==undefined&&!p.flip),rest=parts.filter(p=>!whole.includes(p));
  if(whole.length<8)return (r,t)=>parts.some(p=>p.test(r,t));
  const set=new Set(whole.map(p=>p.whole)),texts=whole[0].texts;
  return (r,t)=>texts(r).some(v=>set.has(v))||rest.some(p=>p.test(r,t))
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
    const why=f.missing?.();
    if(why)return fail(why,f.need||'data');
    // Une colonne vide pour tout le parc n’a pas été transmise. « Aucun poste » et « tous sauf » mentiraient autant.
    if(f.known&&!f.known())return fail('Ce relevé ne contient aucune valeur pour « '+f.title+' ». On ne peut rien en conclure.','data');
    const list=choices(chars.slice(colon+1));
    if(!list.length)return fail(missing);
    const parts=[];
    for(const item of list){const part=one(f,item);if(part.error)return part;parts.push(part)}
    return {...base,title:f.title,detail:parts.map(p=>p.detail).join(' ou '),parts:parts.map(({op,value,flip=false})=>({op,value,flip})),
     test:any(parts),sure:proof(f,parts)}
   }
   if(chars.some(c=>c[0]==='|'&&!c[1])||wild(chars)){
    const list=choices(chars),shown=list.map(c=>text(c).trim()),plain=v=>fold(v).replace(/\.$/,'');
    if(!list.length)return fail('Ajoutez un nom de poste avant ou après la barre.');
    const set=new Set(list.filter(c=>!wild(c)).map(c=>plain(text(c)))),masks=list.filter(wild).map(mask);
    return {...base,names:[...new Set(shown.map(plain))],title:list.length>1?'Noms':'Nom',
     detail:list.length===1?masks.length?shape(shown[0]):shown[0]:shown.slice(0,3).join(', ')+(shown.length>3?' et '+(shown.length-3)+(shown.length>4?' autres':' autre'):''),
     test:r=>names(r).some(n=>set.has(n)||masks.some(m=>m(n)))}
   }
   const value=fold(text(chars));
   if(!value)return null;
   return {...base,title:'Texte',detail:text(chars).trim(),test:r=>words(r).includes(value)}
  }
  function read(query){
   const source=String(query??''),{chunks,error}=split(source);
   if(error)return {conditions:[],error,need:''};
   const conditions=[];
   for(const chunk of chunks){
    const c=condition(chunk,source.slice(chunk.start,chunk.end));
    if(c?.error)return {conditions:[],error:c.error,need:c.need||''};
    if(c)conditions.push(Object.freeze(c))
   }
   return {conditions,error:'',need:''}
  }
  const hit=(c,r,t)=>c.exclude?!c.test(r,t)&&(!c.sure||c.sure(r)):c.test(r,t);
  // L’instant est fixé une fois : une même liste ne change pas pendant son propre calcul.
  function matcher(conditions,at=now()){return r=>conditions.every(c=>hit(c,r,at))}
  // Les lignes retenues et, pour chaque critère, combien il en garde seul et combien reviendraient sans lui.
  function sift(rows,conditions,at=now()){
   const effects=conditions.map(()=>({alone:0,without:0})),items=[];
   for(const r of rows){
    let refused=-1,count=0;
    for(let i=0;i<conditions.length;i++)if(hit(conditions[i],r,at))effects[i].alone++;else{refused=i;count++}
    if(count===0){items.push(r);for(const e of effects)e.without++}
    else if(count===1)effects[refused].without++
   }
   return {items,effects}
  }
  const effects=(rows,conditions,at)=>sift(rows,conditions,at).effects;
  const tidy=s=>s.replace(/\s+/g,' ').trim();
  function without(query,start){
   const source=String(query??''),c=read(source).conditions.find(c=>c.start===start);
   return c?tidyOutside(source.slice(0,c.start))+(tidyOutside(source.slice(c.end))&&tidyOutside(source.slice(0,c.start))?' ':'')+tidyOutside(source.slice(c.end)):source
  }
  // Les espaces d’une expression entre guillemets font partie de la recherche.
  function tidyOutside(s){return s.split('"').map((part,i)=>i%2?part:part.replace(/\s+/g,' ')).join('"').trim()}
  // Des guillemets restés ouverts avaleraient le critère qu’on ajoute derrière eux.
  const mend=query=>{const source=String(query??'');return split(source).error?source+'"':source};
  const same=(a,b)=>a.key===b.key&&a.exclude===b.exclude&&a.title===b.title&&fold(a.detail)===fold(b.detail)&&String(a.names)===String(b.names);
  function add(query,fragment){
   const extra=read(fragment);
   if(extra.error||!extra.conditions.length)return String(query??'');
   const whole=mend(query),now=read(whole),fresh=now.error?extra.conditions:extra.conditions.filter(c=>!now.conditions.some(o=>same(o,c)));
   return [tidyOutside(whole),...fresh.map(c=>c.source)].filter(Boolean).join(' ')
  }
  // Un clic sur un autre site remplace le site, il ne cumule pas deux sites impossibles.
  function replace(query,key,fragment){
   // Un critère illisible ne prend pas la place de celui qu’il devait remplacer.
   if(read(fragment).error)return String(query??'');
   let left=mend(query);
   for(const c of read(left).conditions.filter(c=>c.key===key).reverse())left=without(left,c.start);
   return add(left,fragment)
  }
  const quoted=v=>'"'+v.replaceAll('"','""')+'"',safe=v=>/[\s|*?"]/.test(v)||/^[[<>=!]/.test(v)?quoted(v):v;
  // exact : la valeur entière. Un site ou un état se compare déjà en entier.
  function write(key,value,exclude=false,exact=false){
   const f=fields.find(f=>f.key===key),shown=tidy(String(value??''));
   return f&&shown?(exclude?'-':'')+f.name+':'+(exact&&f.type!=='exact'&&!f.state?.(fold(shown))?'=':'')+safe(shown):''
  }
  // Les règles choisies dans une colonne deviennent du texte. Relu, il garde exactement le même sens.
  function compose(key,rules,join='and'){
   const f=fields.find(f=>f.key===key);
   if(!f||!rules.length)return '';
   const whole=f.type==='exact'||f.type==='ip',plain=v=>/[\s|"]/.test(v)||/^[[<>=!]/.test(v)?quoted(v):v;
   const atoms=rules.map(({op,value=''})=>{
    const v=tidy(String(value)),not=op==='not'||op==='ne';
    const body={empty:()=>'[absent]',filled:()=>'[present]',gt:()=>'>'+safe(v),lt:()=>'<'+safe(v),ge:()=>'>='+safe(v),le:()=>'<='+safe(v),
     starts:()=>safe(v)+'*',ends:()=>'*'+safe(v),has:()=>whole?'*'+safe(v)+'*':safe(v),not:()=>whole?'*'+safe(v)+'*':safe(v),
     pattern:()=>/[*?]/.test(v)?v.split(/([*?])/).map((p,i)=>i%2||!p?p:plain(p)).join(''):write(key,v,false,true).slice(f.name.length+1)
    }[op]?.()??write(key,v,false,true).slice(f.name.length+1);
    return {body,not}
   });
   return join==='or'?f.name+':'+atoms.map(a=>(a.not?'!':'')+a.body).join('|'):atoms.map(a=>(a.not?'-':'')+f.name+':'+a.body).join(' ')
  }
  return Object.freeze({read,matcher,sift,effects,without,mend,add,replace,write,compose})
 }
 window.wxRecherche=Object.freeze({create,fold,ipv4,addresses})
})();
