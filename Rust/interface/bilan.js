;(()=>{
 'use strict';
 // Compte rendu d’une campagne, tiré des seules étapes ouvertes. Demande acceptée, installation relue et audit
 // relu sont trois preuves différentes. Un audit qui n’a pas été relu ne vaut pas « zéro audit réussi ».
 const labels=Object.freeze({installed:'Installée et relue',already:'Déjà conforme avant l’envoi',sent:'Envoyée, à vérifier',failed:'Échec',blocked:'À examiner',unknown:'Issue inconnue',skipped:'Non envoyée',waiting:'En attente'});
 const UNREAD='Cause non relue',NONE='Site non renseigné';
 const clean=v=>typeof v==='string'||typeof v==='number'?String(v).trim():'';
 const fold=v=>clean(v).toLowerCase(),key=(uuid,name)=>fold(uuid)+'\n'+fold(name);
 const byName=new Intl.Collator('fr',{numeric:true,sensitivity:'base'}).compare;
 const number=n=>n.toLocaleString('fr-FR'),plural=(n,one,many=one+'s')=>number(n)+' '+(n<2?one:many);
 const two=n=>String(n).padStart(2,'0'),stamp=t=>{const d=new Date(t);return two(d.getDate())+'/'+two(d.getMonth()+1)+'/'+d.getFullYear()+' '+two(d.getHours())+':'+two(d.getMinutes())};
 const span=ms=>{const m=Math.floor(ms/60000);return m<1?'moins d’une minute':m<60?m+' min':Math.floor(m/60)+' h '+two(m%60)};

 // steps : [{wave,package,states,accepted}]. « accepted » réunit les places dont une demande a été acceptée :
 // sans lui, un poste déjà conforme passerait pour une installation de la campagne.
 function build({campaign,steps=[],hosts,audits=null,causes=null,started=null,now=Date.now()}){
  const packages=campaign.packages.map(p=>clean(p?.name)),opened=new Map(steps.map(s=>[s.wave+':'+s.package,s]));
  const uses=new Map();for(const h of hosts)uses.set(fold(h?.uuid),(uses.get(fold(h?.uuid))||0)+1);
  // Une identité absente ou partagée ne reçoit ni audit ni cause.
  const look=(map,h,name)=>fold(h?.uuid)&&uses.get(fold(h.uuid))===1?map?.get(key(h.uuid,name)):undefined;
  const empty=()=>({total:0,accepted:0,...Object.fromEntries(Object.keys(labels).map(k=>[k,0]))});
  const all=empty(),rows=[],groups=new Map(),seen=new Set(),sites=new Map(),audited=audits?{ok:0,warning:0,error:0,unread:0}:null;
  const waves=campaign.waves.map((w,wave)=>{
   const part=empty(),title=clean(w.title)||'Vague '+(wave+1);
   for(const i of w.indices)if(!seen.has(i)){seen.add(i);const site=clean(hosts[i]?.site)||NONE;sites.set(site,(sites.get(site)||0)+1)}
   packages.forEach((name,p)=>{
    const step=opened.get(wave+':'+p);
    w.indices.forEach((i,place)=>{
     const host=hosts[i]||null,raw=step?.states?.[place],sent=!!step?.accepted?.has(place);
     const state=!step||raw==='planned'||raw==='ready'?'waiting':raw==='verified'?sent?'installed':'already':['sent','failed','blocked','skipped'].includes(raw)?raw:'unknown';
     let cause='';
     for(const n of [all,part]){n.total++;n[state]++;if(sent)n.accepted++}
     if(audited&&(state==='installed'||state==='already')){const v=look(audits,host,name);audited[v==='OK'?'ok':v==='WARNING'?'warning':v==='ERROR'?'error':'unread']++}
     if(state==='failed'||state==='blocked'){
      cause=clean(look(causes,host,name))||UNREAD;
      const g=groups.get(cause)||groups.set(cause,{count:0,rows:new Set()}).get(cause);g.count++;if(host)g.rows.add(host)
     }
     rows.push({host,package:name,wave:title,state,cause})
    })
   });
   return {title,...part}
  });
  return {...all,audited,packages,hosts:seen.size,waves,rows,at:now,elapsed:Number.isFinite(started)&&now>=started?now-started:null,
   excluded:campaign.excluded?.length||0,offline:campaign.offline?.length||0,
   failures:[...groups].map(([cause,g])=>({cause,count:g.count,rows:[...g.rows]})).sort((a,b)=>b.count-a.count||byName(a.cause,b.cause)),
   sites:[...sites].map(([site,count])=>({site,count})).sort((a,b)=>(a.site===NONE)-(b.site===NONE)||b.count-a.count||byName(a.site,b.site))}
 }
 // Résumé à coller dans un ticket. Aucun nom de poste sans demande explicite.
 function text(r,{names=false,limit=20}={}){
  const extra=(k,label)=>r[k]?[label+' : '+number(r[k])]:[];
  const people=g=>{
   const list=g.rows.map(h=>clean(h.name)||clean(h.fqdn)).filter(Boolean),more=list.length-limit;
   return names&&list.length?' · '+list.slice(0,limit).join(', ')+(more>0?' et '+plural(more,'autre'):''):''
  };
  return ['Campagne d’installation · '+stamp(r.at),
   (r.packages.length<2?'Paquet : ':'Paquets : ')+(r.packages.join(', ')||'–'),
   'Périmètre : '+plural(r.hosts,'poste')+', '+plural(r.waves.length,'vague')+', '+plural(r.total,'installation prévue','installations prévues'),
   'Demandes acceptées : '+number(r.accepted),
   'Installations OK relues : '+number(r.installed),
   r.audited&&r.audited.ok+r.audited.warning+r.audited.error?'Audits OK relus : '+number(r.audited.ok)+' sur '+number(r.audited.ok+r.audited.warning+r.audited.error+r.audited.unread)+(r.audited.unread?' ('+plural(r.audited.unread,'non relu')+')':''):'Audit non relu',
   ...extra('already','Déjà conformes avant l’envoi'),
   'Échecs et états à examiner : '+number(r.failed+r.blocked),
   ...r.failures.map(g=>'- '+g.cause+' : '+number(g.count)+people(g)),
   ...extra('sent','Envoyées, à vérifier'),...extra('unknown','Issue inconnue, à vérifier'),...extra('skipped','Non envoyées'),...extra('waiting','En attente'),
   ...extra('excluded','Postes exclus'),...extra('offline','Postes hors ligne écartés'),
   'Sites concernés : '+(r.sites.map(s=>s.site+' ('+number(s.count)+')').join(', ')||'aucun'),
   ...(r.elapsed===null?[]:['Durée : '+span(r.elapsed)])].join('\n')
 }
 const table=r=>({headers:['Poste','Nom DNS','UUID','Site','Vague','Paquet','État','Cause'],
  rows:r.rows.map(({host,package:name,wave,state,cause})=>[clean(host?.name),clean(host?.fqdn),clean(host?.uuid),clean(host?.site),wave,name,labels[state],cause])});
 window.wxBilan=Object.freeze({build,text,table,labels})
})();
