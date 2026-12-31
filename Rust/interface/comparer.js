;(()=>{
 'use strict';
 // Deux à quatre colonnes côte à côte. Une lecture refusée reste « Inconnu » : elle ne crée pas
 // d’écart et n’en cache pas un entre les autres colonnes.
 const GIB=1024**3;
 const clean=v=>typeof v==='string'||typeof v==='number'&&Number.isFinite(v)?String(v).trim():'';
 const fold=v=>clean(v).normalize('NFKD').replace(/\p{M}/gu,'').toLowerCase().replace(/\s+/g,' ');
 const natural=new Intl.Collator('fr',{numeric:true,sensitivity:'base'}).compare;
 const number=n=>n.toLocaleString('fr-FR',{maximumFractionDigits:1});
 const row=(key,label,value,info=false)=>({key,label,value:clean(value),info});
 const read=rows=>({state:'ok',rows}),UNREAD=Object.freeze({state:'unknown',rows:[]});

 // « info » : valeur propre à chaque machine. On l’affiche, on ne la compte pas comme un écart.
 function identity(h){
  if(!h)return UNREAD;
  const f=window.wxFormat,date=v=>v===null||v===undefined||v===''?'':f?f.date(v):clean(v);
  return read([row('name','Nom',h.name,true),row('fqdn','Nom DNS',h.fqdn,true),row('uuid','UUID',h.uuid,true),row('site','Site',h.site),row('ou','Unité',h.ou),
   row('user','Utilisateur',h.user,true),row('ip','Adresse IP',h.ip,true),row('contact','Dernier contact',date(h.contact),true),row('inventory','Inventaire',date(h.inventory),true),
   row('status','État WAPT',h.status),row('audit','Audit',h.audit),row('version','Agent WAPT',h.version)])
 }
 function hardware(w){
  if(!w)return UNREAD;
  const rows=[row('manufacturer','Fabricant',w.manufacturer),row('model','Modèle',w.model),row('serial','Numéro de série',w.serial,true),row('cpu','Processeur',w.cpu),
   // Arrondi au Gio : deux barrettes de 16 Go ne rendent pas le même nombre d’octets.
   row('memory','Mémoire',w.memory>0?number(Math.round(w.memory/GIB))+' Gio':''),row('os','Système',w.os),row('osVersion','Version de Windows',[clean(w.osRelease),clean(w.osVersion)].filter(Boolean).join(' · ')),
   row('arch','Architecture',w.arch),row('bios','Date du BIOS',w.bios),row('boot','Dernier démarrage',w.boot&&window.wxFormat?window.wxFormat.date(w.boot):w.boot,true)];
  for(const d of Array.isArray(w.drives)?w.drives:[]){
   const name=clean(d?.name).toUpperCase();if(!name)continue;
   rows.push(row('disk '+name,'Taille du disque '+name,d.size>0?number(Math.round(d.size/GIB))+' Gio':''));
   rows.push(row('free '+name,'Espace libre '+name,typeof d.free==='number'?number(d.free/GIB)+' Gio':'',true))
  }
  return read(rows)
 }
 const OK=['','ok','installed','installé','installe'];
 // Le paquet de la machine porte son propre nom : comparé tel quel, il serait toujours un écart.
 function packages(list,host){
  if(!Array.isArray(list))return UNREAD;
  const own=new Set([host?.fqdn,host?.name,host?.uuid].map(fold).filter(Boolean));
  return read(list.filter(p=>clean(p?.name)).map(p=>{
   const mine=own.has(fold(p.name)),got=window.wxFormat?.state(p.status,'package'),state=OK.includes(fold(p.status))?'':got?.known?got.text:clean(p.status);
   return row(mine?'paquet de la machine':fold(p.name),mine?'Paquet de la machine':clean(p.name),[clean(p.version)||'Version inconnue',state].filter(Boolean).join(' · '),mine)
  }))
 }
 // Le numéro de version quitte le nom, l’année et l’architecture y restent : ce sont d’autres logiciels.
 function software(list){
  if(!Array.isArray(list))return UNREAD;
  return read(list.filter(s=>clean(s?.name)).map(s=>{
   const version=clean(s.version);let label=clean(s.name);
   // Mot entier seulement : la version « 1 » ne doit pas transformer « Windows 10 ».
   if(/\d/.test(version)&&!/^(19|20)\d\d$/.test(version))label=label.split(/\s+/).filter(word=>word.replace(/^\(?v?|\)?,?$/gi,'')!==version).join(' ');
   // Sans version connue, le nom garde la sienne : c’est la seule différence visible.
   if(version)label=label.replace(/(^|[\s(-])v?\d+(?:\.\d+)+(?=$|[\s),-])/gi,'$1');
   label=label.replace(/\(\s*\)/g,' ').replace(/\s+-\s*(?=\(|$)/g,' ').replace(/\s+/g,' ').trim();
   if(!/\p{L}/u.test(label))label=clean(s.name);
   return row(fold(label).replace(/[()]/g,''),label,version||'Version inconnue')
  }))
 }
 function updates(list){
  if(!Array.isArray(list))return UNREAD;
  return read(list.filter(u=>clean(u?.version)||clean(u?.name)).map(u=>row(fold(u.version||u.name),[clean(u.version),clean(u.name)].filter((v,i,a)=>v&&a.indexOf(v)===i).join(' · '),clean(u.status)||'État inconnu')))
 }

 // columns : [{key,title,at,warning}] ; sections : [{key,title,keep,values:[lecture par colonne]}].
 function build({columns,sections}){
  const cols=(columns||[]).slice(0,4).map(c=>({key:clean(c.key),title:clean(c.title)||'Colonne',at:c.at??null,warning:clean(c.warning)}));
  if(cols.length<2)return {columns:cols,sections:[],different:0,notes:[]};
  const out=(sections||[]).map(s=>{
   const known=cols.map((_,i)=>s.values?.[i]?.state==='ok'&&Array.isArray(s.values[i].rows)),lines=new Map();
   known.forEach((ok,i)=>{
    for(const r of ok?s.values[i].rows:[]){
     let line=lines.get(r.key);
     if(!line)lines.set(r.key,line={key:r.key,label:r.label,info:r.info===true,values:cols.map(()=>new Map())});
     if(r.unknown)line.values[i].unknown=true;
     else if(r.value)line.values[i].set(fold(r.value),r.value)
    }
   });
   const rows=[...lines.values()].map(line=>{
    const cells=line.values.map((map,i)=>{
     if(!known[i]||map.unknown)return {text:'Inconnu',state:'unknown'};
     const list=[...map.values()].sort(natural);
     return list.length?{text:list.join(' / '),state:'ok'}:{text:'–',state:'absent'}
    });
    const seen=cells.filter(c=>c.state!=='unknown').map(c=>fold(c.text));
    const different=!line.info&&seen.some(t=>t!==seen[0]);
    return {key:line.key,label:line.label,info:line.info,cells,different,unknown:!line.info&&!different&&seen.length<cells.length}
   });
   if(!s.keep)rows.sort((a,b)=>natural(a.label,b.label)||(a.key<b.key?-1:1));
   const count=f=>rows.filter(f).length,different=count(r=>r.different),unknown=count(r=>r.unknown);
   return {key:s.key,title:s.title,rows,read:known,counts:{different,unknown,same:count(r=>!r.info)-different-unknown}}
  });
  const value=(section,key)=>out.find(s=>s.key===section)?.rows.find(r=>r.key===key);
  const notes=[];
  if(value('hardware','model')?.different)notes.push('Modèles différents : des écarts de matériel et de pilotes sont attendus.');
  if(value('hardware','os')?.different||value('hardware','osVersion')?.different)notes.push('Versions de Windows différentes : les correctifs ne sont pas les mêmes.');
  if(out.some(s=>s.read.some(ok=>!ok)))notes.push('Une lecture manque : les cases « Inconnu » ne sont pas des absences.');
  return {columns:cols,sections:out,different:out.reduce((n,s)=>n+s.counts.different,0),notes}
 }
 // Valeur portée par plus de la moitié des postes mesurés, le poste comparé exclu.
 function majority(host,rows,fields){
  const others=rows.filter(r=>r!==host);
  return read(fields.map(({key,label,value})=>{
   const count=new Map();let total=0;
   for(const r of others){
    const v=clean(value(r));if(!v)continue;
    total++;const k=fold(v),seen=count.get(k);
    if(seen)seen.n++;else count.set(k,{n:1,v})
   }
   const best=[...count.values()].sort((a,b)=>b.n-a.n)[0];
   return total>=5&&best.n>total/2?{...row(key,label,best.v),share:number(best.n)+' sur '+number(total)}:{...row(key,label,''),unknown:true,share:total?'Pas de majorité sur '+number(total):'Aucune valeur'}
  }))
 }
 // La copie ne reprend que ce que l’écran montre.
 function text(result,all=false){
  const cell=v=>clean(v).replace(/[\t\r\n]+/g,' ');
  const lines=[['Champ',...result.columns.map(c=>c.title)],...(result.columns.some(c=>c.at!==null)?[['Lecture',...result.columns.map(c=>c.at===null?'–':window.wxFormat?window.wxFormat.date(c.at):new Date(c.at).toLocaleString('fr-FR'))]]:[])];
  for(const s of result.sections){
   const rows=s.rows.filter(r=>all||r.different);
   if(rows.length)lines.push([],[s.title],...rows.map(r=>[r.label,...r.cells.map(c=>c.text)]))
  }
  return lines.map(l=>l.map(cell).join('\t')).join('\r\n')
 }
 window.wxComparer=Object.freeze({build,majority,text,identity,hardware,packages,software,updates,UNREAD})
})();
