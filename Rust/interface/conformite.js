;(()=>{
 'use strict';
 // Paquets attendus sur chaque poste. Une lecture incomplète ou une identité douteuse donne « inconnu »,
 // jamais « absent » : seuls les écarts prouvés préparent un lot.
 const ERRORS=['error','errors','failed','failure','ko','critical','install-error','upgrade-error'],PRESENT=['ok','need-upgrade','to-upgrade'];
 const RANK=['error','absent','different','unknown','ok'];
 const clean=v=>typeof v==='string'||typeof v==='number'?String(v).trim():'',fold=v=>clean(v).toLowerCase();
 // Règle de l’agent, comme dans depot.rs : les quatre premiers nombres, puis le numéro de préparation, 0 s’il manque.
 const parse=v=>{
  const m=/^(\d{1,15}(?:\.\d{1,15})*)(?:-(\d{1,15}))?$/.exec(clean(v));
  if(!m)return null;
  const n=m[1].split('.').map(Number);
  return [n[0],n[1]||0,n[2]||0,n[3]||0,Number(m[2]||0)]
 };
 const order=(a,b)=>{for(let i=0;i<5;i++)if(a[i]!==b[i])return a[i]<b[i]?-1:1;return 0};
 const version=(a,b)=>{const x=parse(a),y=parse(b);return x&&y?order(x,y):null};

 // Ce que le serveur dit d’un paquet sur un poste, face à ce qui est attendu.
 function judge(want,lines,partial){
  if(!lines)return {seen:'',state:partial?'unknown':'absent'};
  const read=lines.map(l=>({raw:clean(l.version),v:parse(l.version),status:fold(l.status).replace(/_/g,'-')}));
  const odd=read.find(l=>!l.v);
  if(odd)return {seen:odd.raw,state:'unknown'};
  // Deux lignes pour un même paquet : la version la plus haute est celle du poste.
  const top=read.reduce((a,b)=>order(a.v,b.v)<0?b:a),same=read.filter(l=>!order(l.v,top.v)),seen=top.raw;
  if(same.some(l=>ERRORS.includes(l.status)))return {seen,state:'error'};
  // En cours, à retirer ou non dit : ni conforme, ni à refaire.
  if(!same.every(l=>PRESENT.includes(l.status)))return {seen,state:'unknown'};
  if(!want.version)return {seen,state:'ok'};
  if(!want.need)return {seen,state:'unknown'};
  const gap=order(top.v,want.need);
  // Une version plus récente que la version exacte demandée ne se corrige pas par une installation.
  return gap===0||gap>0&&!want.exact?{seen,state:'ok'}:{seen,state:'different',newer:gap>0}
 }
 // readings : Map du nom de paquet vers {rows:[{uuid,version,status}],partial}. Un paquet jamais lu manque dans la liste.
 function evaluate(profile,readings,hosts){
  const wants=profile.packages.map(p=>({name:clean(p.name),version:clean(p.version),exact:p.exact===true,need:parse(p.version)}));
  const tables=wants.map(p=>{
   const got=readings.get(p.name),map=new Map();
   for(const line of got?.rows||[]){const id=fold(line.uuid),list=map.get(id);if(list)list.push(line);else map.set(id,[line])}
   return {map,partial:!got||got.partial===true}
  });
  const except=new Set((profile.except||[]).map(fold)),uses=new Map();
  for(const h of hosts)uses.set(fold(h.uuid),(uses.get(fold(h.uuid))||0)+1);
  const zero=()=>({ok:0,absent:0,different:0,error:0,unknown:0,excluded:0}),counts=zero(),packages=wants.map(p=>({name:p.name,...zero()}));
  const rows=hosts.map(host=>{
   const id=fold(host.uuid),out=except.has(fold(host.site)),known=id&&!host.uuidIssue&&uses.get(id)===1;
   const items=wants.map((p,i)=>{
    const got=out?{seen:'',state:'excluded'}:known?judge(p,tables[i].map.get(id),tables[i].partial):{seen:'',state:'unknown'};
    packages[i][got.state]++;
    return {name:p.name,expected:p.version,...got}
   });
   const state=out?'excluded':RANK.find(k=>items.some(x=>x.state===k))||'unknown';
   counts[state]++;
   return {host,state,items}
  });
  return {rows,counts,packages,certain:!packages.some(p=>p.unknown)}
 }
 // Les fiches qu’une installation remettrait en conformité. Un poste en erreur se dépanne d’abord.
 const missing=result=>result.rows.filter(r=>r.state!=='error'&&r.items.some(x=>x.state==='absent'||x.state==='different'&&!x.newer)).map(r=>r.host);

 // catalog : [{name,version}] du dépôt chargé, ou null s’il n’a pas été lu.
 function check(profile,catalog=null){
  const errors=[],warnings=[],name=clean(profile?.name),list=Array.isArray(profile?.packages)?profile.packages:[],seen=new Set(),depot=new Map();
  for(const p of catalog||[]){const k=fold(p.name);if(!depot.has(k))depot.set(k,[]);depot.get(k).push(parse(p.version))}
  if(!name||name.length>64)errors.push('Donnez un nom de 1 à 64 caractères.');
  if(!list.length||list.length>12)errors.push('Choisissez de 1 à 12 paquets.');
  for(const p of list){
   const title=clean(p?.name),wanted=clean(p?.version),need=parse(wanted);
   if(!title){errors.push('Un paquet n’a pas de nom.');continue}
   if(seen.has(fold(title)))errors.push(title+' figure deux fois.');
   seen.add(fold(title));
   if(wanted&&!need)errors.push(title+' : version illisible, « '+wanted+' ».');
   else if(!wanted&&p.exact)errors.push(title+' : indiquez la version exacte attendue.');
   if(!catalog)continue;
   const known=depot.get(fold(title));
   if(!known)warnings.push(title+' n’est pas dans le dépôt chargé.');
   else if(need&&!known.some(v=>v&&(p.exact?!order(v,need):order(v,need)>=0)))warnings.push(title+' : le dépôt chargé n’a pas la version '+wanted+(p.exact?'.':' ni une plus récente.'))
  }
  return {ok:!errors.length,errors,warnings}
 }
 window.wxConformite=Object.freeze({version,evaluate,missing,check})
})();
