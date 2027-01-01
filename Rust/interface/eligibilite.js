;(()=>{
 'use strict';
 // Avant un envoi : motif de chaque poste, nettoyage annulable, pilote proposé, contrôles réunis et aperçu
 // des vagues. Rien n’est retiré, coché ni envoyé d’ici. Le verdict sur la cible vient du cœur natif.
 const DAY=86400000;
 const clean=v=>typeof v==='string'||typeof v==='number'?String(v).trim():'';
 const isNum=v=>typeof v==='number'&&Number.isFinite(v);
 const list=v=>Array.isArray(v)?v:[];
 const plural=(n,one,many=one+'s')=>n.toLocaleString('fr-FR')+' '+(n<2?one:many);
 const failed=v=>/^(error|erreur|ko|bad|failed)$/i.test(clean(v));
 // Ordre de gravité. Seuls les cinq premiers motifs empêchent l’envoi.
 const REASONS=[
  ['shared','UUID partagé',true],['invalid','Identité incomplète',true],['aside','Mis de côté pour la session',true],
  ['offline','Hors ligne',true],['unknown','Joignabilité inconnue',true],['status','État WAPT en erreur',false],
  ['audit','Audit en erreur',false],['inventory','Inventaire absent ou ancien',false],['ok','Sans anomalie',false]
 ];
 const MAIN=Object.fromEntries(REASONS.map(([key,title,blocks])=>[key,Object.freeze({key,title,blocks})]));
 const FROM={ambiguous:'shared',invalid:'invalid',offline:'offline',ready:''};
 const uid=r=>clean(r.uuid).toLowerCase();
 // `eligibility` : codes natifs, un par ligne et dans le même ordre. Un code absent reste inconnu.
 function reasons(rows,{eligibility,aside,now=Date.now(),staleDays=window.wxSeuils.inventory}={}){
  const out=new Map();
  list(rows).forEach((r,i)=>{
   const code=Object.hasOwn(FROM,list(eligibility)[i])?FROM[eligibility[i]]:'unknown';
   const found=new Set([code,aside instanceof Map&&aside.has(uid(r))?'aside':'',failed(r.status)?'status':'',failed(r.audit)?'audit':'',
    !isNum(r.inventory)||now-r.inventory>staleDays*DAY?'inventory':'']);
   const all=REASONS.filter(([key])=>found.has(key)).map(([key])=>MAIN[key]);
   if(!all.length)all.push(MAIN.ok);
   out.set(r,{main:all[0],all,note:aside instanceof Map?clean(aside.get(uid(r))):''})
  });
  return out
 }
 const holds=(map,r,keys)=>!!map?.get(r)?.all.some(x=>keys.includes(x.key)),free=(map,r)=>map?.get(r)?.main.blocks===false;
 const mainOf=(map,r)=>map instanceof Map?map.get(r)?.main.key:undefined;
 function summary(map){
  const count=new Map();
  if(map instanceof Map)for(const {main} of map.values())count.set(main.key,(count.get(main.key)||0)+1);
  return REASONS.filter(([key])=>count.has(key)).map(([key,title,blocks])=>({key,title,blocks,count:count.get(key)}))
 }
 // Un poste hors ligne et en erreur part aussi avec les erreurs : tous ses motifs comptent, pas le premier.
 function without(rows,map,keys){
  const kept=[],removed=[];
  for(const r of list(rows))(holds(map,r,list(keys))?removed:kept).push(r);
  return {kept,removed}
 }
 const siteOf=r=>clean(r.site).toUpperCase();
 function sites(rows){
  const groups=new Map();
  for(const r of list(rows)){const k=siteOf(r);groups.has(k)?groups.get(k).push(r):groups.set(k,[r])}
  return groups
 }
 const siteTitle=group=>clean(group.find(r=>clean(r.siteName))?.siteName)||clean(group[0].site)||'Non renseigné';
 function pilot(rows,map,{perSite=1}={}){
  const out=[],missing=[],n=Number.isInteger(perSite)&&perSite>0?perSite:1;
  for(const group of sites(rows).values()){
   const ready=group.filter(r=>free(map,r))
    .sort((a,b)=>(mainOf(map,b)==='ok')-(mainOf(map,a)==='ok')||(isNum(b.contact)?b.contact:0)-(isNum(a.contact)?a.contact:0)||clean(a.name).localeCompare(clean(b.name),'fr',{numeric:true}));
   ready.length?out.push(...ready.slice(0,n)):missing.push(siteTitle(group))
  }
  return {rows:out,missing}
 }
 function bySite(rows,map){
  return [...sites(rows).values()].map(group=>{
   const has=(...keys)=>group.filter(r=>holds(map,r,keys)).length;
   return {site:siteTitle(group),rows:group,total:group.length,reachable:group.filter(r=>r.reachable==='Joignable').length,
    errors:has('status','audit'),identity:has('shared','invalid'),eligible:group.filter(r=>free(map,r)).length}
  }).sort((a,b)=>b.total-a.total||a.site.localeCompare(b.site,'fr'))
 }

 // Un fait lu poste par poste. Une lecture partielle sans écart reste « inconnue » : elle ne vaut pas un contrôle réussi.
 function perHost(key,title,rows,bad,unread,words){
  const known=rows.length-unread.length;
  if(bad.length)return {key,title,state:'warn',value:plural(bad.length,'poste')+' '+words.bad,detail:unread.length?plural(unread.length,'poste non lu','postes non lus'):'',rows:bad};
  if(!rows.length||unread.length)return {key,title,state:'unknown',value:known?plural(known,'poste lu','postes lus')+' sur '+rows.length.toLocaleString('fr-FR'):'Non lu',detail:words.read,rows:unread};
  return {key,title,state:'ok',value:words.ok,detail:'',rows:[]}
 }
 // Trois réponses : prêt, à vérifier, inconnu. Rien n’est retiré de la sélection.
 // `packages` : verdict natif du dépôt, null s’il n’est pas lu, absent quand l’action n’installe rien.
 // `stale` : relevé périmé ou gardé sur ce PC. Il se consulte, il ne prouve plus qu’un poste répond.
 // `extended` : relevé étendu, {get(uuid)} ou null. `client` et `certificate` : réponses de ce PC ou null.
 function checks({rows,map,packages,repoIssue='',extended=null,client=null,certificate=null,hidden=null,stale=false,ago=()=>''}={}){
  const hosts=list(rows),out=[],add=(key,title,state,value,detail='',concerned=[])=>out.push({key,title,state,value,detail,rows:concerned});
  if(packages!==undefined){
   const all=list(packages),missing=all.filter(p=>!list(p.variants).length),several=all.filter(p=>p.variants?.length>1),doubt=all.filter(p=>p.level!=='ready'),named=p=>[p.name,p.variants?.[0]?.version].filter(Boolean).join(' ');
   const added=all.flatMap(p=>list(p.adds)).map(p=>p.name+' '+p.version);
   if(!all.length)for(const [key,title] of [['repo','Présence au dépôt'],['depends','Dépendances et conflits']])add(key,title,'unknown','Non lu',repoIssue||'Lancez le contrôle.');
   else{
    add('repo','Présence au dépôt',missing.length||several.length?'warn':'ok',missing.length?'Absent : '+missing.map(p=>p.name).join(', '):several.length?'Plusieurs variantes : '+several.map(p=>p.name).join(', '):all.length<4?all.map(named).join(' · '):plural(all.length,'paquet présent','paquets présents'),several.length?'L’agent choisit la variante de chaque poste.':'');
    add('depends','Dépendances et conflits',doubt.length?'warn':'ok',doubt.length?plural(doubt.length,'paquet')+' à vérifier':'Rien ne manque',
     [...doubt.map(p=>p.name+' : '+list(p.notes).join(' ')),added.length&&'L’agent ajoutera '+added.slice(0,4).join(', ')+(added.length>4?' et '+plural(added.length-4,'autre'):'')+'.'].filter(Boolean).join(' '))
   }
  }
  const has=(...keys)=>map instanceof Map?hosts.filter(r=>map.get(r)?.all.some(x=>keys.includes(x.key))):[];
  if(!hosts.length||!(map instanceof Map))for(const [key,title] of [['identity','Sélection'],['contact','Dernier contact']])add(key,title,'unknown','Non lu',hidden?plural(hidden,'poste coché','postes cochés')+' hors du filtre':'');
  else{
   const doubt=has('shared','invalid'),away=has('offline','unknown'),dates=hosts.map(r=>r.contact).filter(isNum);
   add('identity','Sélection',doubt.length||hidden?'warn':'ok',doubt.length?plural(doubt.length,'identité')+' à vérifier':hidden?plural(hidden,'poste coché','postes cochés')+' hors du filtre':plural(hosts.length,'poste'),'',doubt);
   add('contact','Dernier contact',away.length||stale?'warn':'ok',away.length?plural(away.length,'poste')+' hors ligne ou d’état inconnu':stale?'Relevé périmé, à relire avant l’envoi':'Tous joignables au dernier relevé',dates.length?'Le plus ancien : '+ago(Math.min(...dates)):'',away)
  }
  const wide=r=>extended?.get(uid(r))||null,worn=extended?new Set(window.wxAnalyses.hardware(hosts,extended).disk.map(d=>d.row)):new Set(),free=r=>window.wxAnalyses.systemDrive(wide(r)),{limits}=window.wxAnalyses;
  out.push(perHost('disk','Place libre',hosts,hosts.filter(r=>worn.has(r)),hosts.filter(r=>{const d=free(r);return !(d?.size>0&&isNum(d.free))}),{bad:'sous '+limits.diskPercent+' % ou '+limits.diskGib+' Gio libres',ok:'Suffisante partout',read:'Se lit avec « Relevé étendu ».'}));
  out.push(perHost('reboot','Redémarrage en attente',hosts,hosts.filter(r=>wide(r)?.pending?.length),hosts.filter(r=>!Array.isArray(wide(r)?.pending)),{bad:'en attente',ok:'Aucun',read:'Se lit avec « Relevé étendu », si l’agent est en 2.7.'}));
  if(!client)add('client','Client WAPT de ce PC','unknown','Non lu','Lancez le contrôle.');
  else add('client','Client WAPT de ce PC',client.available?'ok':'warn',client.available?['wapt-get',client.version].filter(Boolean).join(' '):'Indisponible',client.available?'':clean(client.reason)||'Client incompatible.');
  if(!certificate)add('certificate','Certificat de signature','unknown','Non lu','Lancez le contrôle.');
  else add('certificate','Certificat de signature',certificate.valid?'ok':'warn',certificate.valid?'En cours de validité':'À vérifier',certificate.valid?'':clean(certificate.reason));
  return out
 }
 const verdict=found=>['warn','unknown'].find(s=>list(found).some(x=>x.state===s))||(list(found).length?'ok':'unknown');

 // Même découpage que waves.rs : Tests/decoupage.json est rejoué des deux côtés.
 function waves(rows,{codes,pilot:first=5,size=50,mode='sites',online=false}={}){
  if(!Number.isInteger(first)||first<0||first>50||!Number.isInteger(size)||size<1||size>1000||!['sites','group','order','one'].includes(mode))return null;
  let ready=[];const excluded=[],offline=[],aside=[],spare=[],up=new Set(),served=new Set();
  list(rows).forEach((r,i)=>{
   const code=list(codes)[i];
   if(code==='ready')up.add(r);
   (code==='ambiguous'||code==='invalid'?excluded:code==='aside'?aside:online&&code!=='ready'?offline:ready).push(r)
  });
  if(mode==='one'){const all=ready;ready=[];for(const r of all)up.has(r)&&!served.has(siteOf(r))?(served.add(siteOf(r)),ready.push(r)):spare.push(r)}
  let groups=mode==='order'||mode==='one'?[ready]:[...sites(ready).values()];
  if(mode==='sites'){
   const mixed=[];
   for(let queue=groups,k=0;queue.length;k++){for(const g of queue)mixed.push(g[k]);queue=queue.filter(g=>g.length>k+1)}
   groups=[mixed]
  }
  const out=[];let number=0;
  for(const group of groups)for(let at=0;at<group.length;){
   const lead=first>0&&!out.length,batch=group.slice(at,at+(lead?first:size));at+=batch.length;
   let title=lead?'Pilote':'Vague '+(++number);
   if(mode==='group'){
    const key=siteOf(batch[0]);
    if(!key)title+=' · Site inconnu';
    else if(new TextEncoder().encode(key).length<=16&&/^[\p{Alphabetic}\p{N}-]+$/u.test(key))title+=' · '+key
   }
   out.push({title,rows:batch,sites:new Set(batch.map(siteOf)).size,online:batch.filter(r=>up.has(r)).length})
  }
  return {waves:out,count:number,excluded,offline,aside,spare,largest:Math.max(0,...out.map(w=>w.rows.length)),last:out.at(-1)?.rows.length||0}
 }
 window.wxEligibilite=Object.freeze({reasons,summary,without,pilot,bySite,checks,verdict,waves,siteTitle:r=>siteTitle([r]),blocks:key=>!!MAIN[key]?.blocks})
})();
