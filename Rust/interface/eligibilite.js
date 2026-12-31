;(()=>{
 'use strict';
 // Avant un envoi : motif de chaque poste, nettoyage annulable, pilote proposé, contrôles réunis et aperçu
 // des vagues. Rien n’est retiré, coché ni envoyé d’ici. Le verdict sur la cible vient du cœur natif.
 const DAY=86400000,MIN=60000,GIB=1024**3;
 const clean=v=>typeof v==='string'||typeof v==='number'?String(v).trim():'';
 const isNum=v=>typeof v==='number'&&Number.isFinite(v);
 const list=v=>Array.isArray(v)?v:[];
 const plural=(n,one,many=one+'s')=>n.toLocaleString('fr-FR')+' '+(n<2?one:many);
 const failed=v=>/^(error|erreur|ko|bad|failed)$/i.test(clean(v));
 // Ordre de gravité. Seuls les cinq premiers motifs empêchent l’envoi.
 const REASONS=[
  ['shared','UUID partagé',true],['invalid','Identité incomplète',true],['excluded','Exclu par le technicien',true],
  ['offline','Hors ligne',true],['unknown','Joignabilité inconnue',true],['status','État WAPT en erreur',false],
  ['audit','Audit en erreur',false],['inventory','Inventaire absent ou ancien',false],['ok','Sans anomalie',false]
 ];
 const MAIN=Object.fromEntries(REASONS.map(([key,title,blocks])=>[key,Object.freeze({key,title,blocks})]));
 const FROM={ambiguous:'shared',invalid:'invalid',offline:'offline',ready:''};
 // `eligibility` : codes natifs, un par ligne et dans le même ordre. Un code absent reste inconnu.
 function reasons(rows,{eligibility,excluded,now=Date.now(),staleDays=30}={}){
  const out=new Map();
  list(rows).forEach((r,i)=>{
   const code=Object.hasOwn(FROM,list(eligibility)[i])?FROM[eligibility[i]]:'unknown';
   const found=new Set([code,excluded instanceof Map&&excluded.has(r.uuid)?'excluded':'',failed(r.status)?'status':'',failed(r.audit)?'audit':'',
    !isNum(r.inventory)||now-r.inventory>staleDays*DAY?'inventory':'']);
   const all=REASONS.filter(([key])=>found.has(key)).map(([key])=>MAIN[key]);
   if(!all.length)all.push(MAIN.ok);
   out.set(r,{main:all[0],all,note:excluded instanceof Map?clean(excluded.get(r.uuid)):''})
  });
  return out
 }
 const mainOf=(map,r)=>map instanceof Map?map.get(r)?.main.key:undefined;
 function summary(map){
  const count=new Map();
  if(map instanceof Map)for(const {main} of map.values())count.set(main.key,(count.get(main.key)||0)+1);
  return REASONS.filter(([key])=>count.has(key)).map(([key,title,blocks])=>({key,title,blocks,count:count.get(key)}))
 }
 function without(rows,map,keys){
  const kept=[],removed=[];
  for(const r of list(rows))(list(keys).includes(mainOf(map,r))?removed:kept).push(r);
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
   const ready=group.filter(r=>mainOf(map,r)==='ok')
    .sort((a,b)=>(isNum(b.contact)?b.contact:0)-(isNum(a.contact)?a.contact:0)||clean(a.name).localeCompare(clean(b.name),'fr',{numeric:true}));
   ready.length?out.push(...ready.slice(0,n)):missing.push(siteTitle(group))
  }
  return {rows:out,missing}
 }
 function bySite(rows,map){
  return [...sites(rows).values()].map(group=>{
   const has=(...keys)=>group.filter(r=>map instanceof Map&&map.get(r)?.all.some(x=>keys.includes(x.key))).length;
   return {site:siteTitle(group),rows:group,total:group.length,reachable:group.filter(r=>r.reachable==='Joignable').length,
    errors:has('status','audit'),identity:has('shared','invalid'),eligible:group.filter(r=>mainOf(map,r)==='ok').length}
  }).sort((a,b)=>b.total-a.total||a.site.localeCompare(b.site,'fr'))
 }

 const compare=(a,b)=>{
  const read=v=>/^\d{1,9}(\.\d{1,9}){1,5}$/.test(clean(v))?clean(v).split('.').map(Number):null,x=read(a),y=read(b);
  if(!x||!y)return null;
  for(let i=0;i<Math.max(x.length,y.length);i++)if((x[i]||0)!==(y[i]||0))return (x[i]||0)<(y[i]||0)?-1:1;
  return 0
 };
 // Un fait lu poste par poste : true = écart, false = conforme, null = non lu. Une lecture partielle
 // sans écart reste « inconnue » : elle ne vaut pas un contrôle réussi.
 function perHost(key,title,rows,read,words){
  const bad=[],unread=[];
  for(const r of rows){const v=read(r);v===true?bad.push(r):v===null&&unread.push(r)}
  const known=rows.length-unread.length;
  if(bad.length)return {key,title,state:'warn',value:plural(bad.length,'poste')+' '+words.bad,detail:unread.length?plural(unread.length,'poste non lu','postes non lus'):'',rows:bad};
  if(unread.length)return {key,title,state:'unknown',value:known?plural(known,'lu')+' sur '+rows.length.toLocaleString('fr-FR'):'Non lu',detail:words.read,rows:unread};
  return {key,title,state:'ok',value:words.ok,detail:'',rows:[]}
 }
 const byUuid=(map,r)=>map instanceof Map?map.get(clean(r.uuid).toLowerCase())??null:null;
 // `packages` : verdict natif du dépôt pour le panier, [{name,state,reasons}] ou null.
 function checks({rows,map,packages=null,extended=null,reboots=null,agentReference='',certificate=null,hidden=null,catalogRead=null,now=Date.now()}={}){
  const hosts=list(rows),out=[];
  const add=(key,title,state,value,detail='',concerned=[])=>out.push({key,title,state,value,detail,rows:concerned});
  if(!Array.isArray(packages)||!packages.length)add('packages','Paquets et dépendances','unknown','Non lu','Relisez le catalogue du dépôt.');
  else{
   const blocked=packages.filter(p=>p.state==='blocked'),doubtful=packages.filter(p=>p.state!=='ready'&&p.state!=='blocked'),cause=p=>p.name+' : '+list(p.reasons).join(' ');
   add('packages','Paquets et dépendances',blocked.length?'stop':doubtful.length?'warn':'ok',
    blocked.length?plural(blocked.length,'paquet bloqué','paquets bloqués'):doubtful.length?plural(doubtful.length,'paquet à vérifier','paquets à vérifier'):plural(packages.length,'paquet prêt','paquets prêts'),
    [...blocked,...doubtful].slice(0,3).map(cause).join(' · '))
  }
  if(!isNum(catalogRead)||catalogRead>now+MIN)add('catalog','Relecture du catalogue','unknown','Non lu','Relisez le catalogue du dépôt.');
  else add('catalog','Relecture du catalogue',now-catalogRead>10*MIN?'warn':'ok','Il y a '+plural(Math.max(0,Math.floor((now-catalogRead)/MIN)),'minute'));
  if(!isNum(hidden))add('hidden','Postes masqués par un filtre','unknown','Non lu');
  else add('hidden','Postes masqués par un filtre',hidden>0?'stop':'ok',hidden>0?plural(hidden,'poste coché','postes cochés')+' hors de la vue':'Aucun',hidden>0?'Affichez la sélection entière avant de préparer.':'');
  const kinds=keys=>hosts.filter(r=>keys.includes(mainOf(map,r)));
  if(!hosts.length||!(map instanceof Map)){add('identity','Identité des postes','unknown','Non lu');add('reachable','Joignabilité','unknown','Non lu')}
  else{
   const identity=kinds(['shared','invalid']),away=kinds(['offline','unknown']);
   add('identity','Identité des postes',identity.length?'stop':'ok',identity.length?plural(identity.length,'fiche')+' à vérifier':'Uniques',identity.length?'Un UUID partagé ou absent ne désigne aucun poste.':'',identity);
   add('reachable','Joignabilité',away.length?'warn':'ok',away.length?plural(away.length,'poste')+' hors ligne ou inconnu'+(away.length<2?'':'s'):'Tous joignables','',away)
  }
  const drive=r=>list(byUuid(extended,r)?.drives).find(d=>/^c:?$/i.test(clean(d?.name)));
  out.push(perHost('disk','Espace libre sur C:',hosts,r=>{const d=drive(r);return d&&isNum(d.free)?d.free<5*GIB:null},{bad:'sous 5 Gio',ok:'5 Gio ou plus partout',read:'Relevé étendu à lire.'}));
  out.push(perHost('reboot','Redémarrage en attente',hosts,r=>{const v=byUuid(reboots,r);return typeof v==='boolean'?v:null},{bad:'en attente',ok:'Aucun',read:'Mises à jour Windows à lire.'}));
  out.push(perHost('agent','Version de l’agent',hosts,r=>{const c=compare(r.version,agentReference);return c===null?null:c<0},{bad:'sous '+clean(agentReference),ok:clean(agentReference)+' ou plus',read:'Version publiée ou version d’un poste non lue.'}));
  const expires=certificate&&isNum(certificate.expires)?certificate.expires:null;
  if(expires===null)add('certificate','Certificat de signature','unknown','Non lu');
  else if(expires<=now)add('certificate','Certificat de signature','stop','Expiré','Les postes refuseraient la demande.');
  else{const days=Math.floor((expires-now)/DAY);add('certificate','Certificat de signature',days<30?'warn':'ok','Encore '+plural(days,'jour'))}
  // Sans aucun poste, une lecture par poste n’a rien contrôlé.
  if(!hosts.length)for(const x of out)if(['disk','reboot','agent'].includes(x.key))Object.assign(x,{state:'unknown',value:'Non lu'});
  return out
 }
 const verdict=found=>['stop','warn','unknown'].find(s=>list(found).some(x=>x.state===s))||(list(found).length?'ok':'unknown');

 // Même découpage que waves.rs : Tests/decoupage.json est rejoué des deux côtés.
 function waves(rows,{codes,pilot:first=5,size=50,mode='sites',online=false}={}){
  if(!Number.isInteger(first)||first<0||first>50||!Number.isInteger(size)||size<1||size>1000||!['sites','group','order'].includes(mode))return null;
  const ready=[],excluded=[],offline=[],up=new Set();
  list(rows).forEach((r,i)=>{
   const code=list(codes)[i];
   if(code==='ready')up.add(r);
   (code==='ambiguous'||code==='invalid'?excluded:online&&code!=='ready'?offline:ready).push(r)
  });
  let groups=mode==='order'?[ready]:[...sites(ready).values()];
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
  return {waves:out,count:number,excluded,offline,largest:Math.max(0,...out.map(w=>w.rows.length)),last:out.at(-1)?.rows.length||0}
 }
 window.wxEligibilite=Object.freeze({reasons,summary,without,pilot,bySite,checks,verdict,waves})
})();
