;(()=>{
 'use strict';
 // Fins de support publiées par Microsoft et relues à la date « checked ». Aucun accès réseau :
 // une version absente de la table reste inconnue, elle n’est jamais rapprochée de sa voisine.
 // Colonnes : version, build, fin pour Famille et Pro, fin pour Entreprise et Éducation.
 const clients=[
  ['Windows 11 26H2',26300,'2028-10-10','2029-10-09'],['Windows 11 26H1',28000,'2028-03-14','2029-03-13'],
  ['Windows 11 25H2',26200,'2027-10-12','2028-10-10'],['Windows 11 24H2',26100,'2026-10-13','2027-10-12'],
  ['Windows 11 23H2',22631,'2025-11-11','2026-11-10'],['Windows 11 22H2',22621,'2024-10-08','2025-10-14'],
  ['Windows 11 21H2',22000,'2023-10-10','2024-10-08'],['Windows 10 22H2',19045,'2025-10-14','2025-10-14'],
  ['Windows 10 21H2',19044,'2023-06-13','2024-06-11'],['Windows 10 21H1',19043,'2022-12-13','2022-12-13'],
  ['Windows 10 20H2',19042,'2022-05-10','2023-05-09'],['Windows 10 2004',19041,'2021-12-14','2021-12-14'],
  ['Windows 10 1909',18363,'2021-05-11','2022-05-10'],['Windows 10 1903',18362,'2020-12-08','2020-12-08'],
  ['Windows 10 1809',17763,'2020-11-10','2021-05-11'],['Windows 10 1803',17134,'2019-11-12','2021-05-11'],
  ['Windows 10 1709',16299,'2019-04-09','2020-10-13'],['Windows 10 1703',15063,'2018-10-09','2019-10-08'],
  ['Windows 10 1607',14393,'2018-04-10','2019-04-09'],['Windows 10 1511',10586,'2017-10-10','2017-10-10'],
  ['Windows 10 1507',10240,'2017-05-09','2017-05-09']
 ];
 // Une version longue durée partage son build avec la version courante : seul son nom la distingue.
 const longTerm=[
  ['Windows 11 LTSC 2024',26100,'2029-10-09','2034-10-10'],
  ['Windows 10 LTSC 2021',19044,'2027-01-12','2032-01-13'],
  ['Windows 10 LTSC 2019',17763,'2029-01-09','']
 ];
 const servers=[['2025',26100,'2034-11-14'],['2022',20348,'2031-10-14'],['2019',17763,'2029-01-09'],['2016',14393,'2027-01-12']];
 const fold=v=>typeof v==='string'?v.normalize('NFD').replace(/\p{M}/gu,'').toLowerCase().trim():'';
 // Le dernier jour reste couvert jusqu’à minuit, heure du poste qui affiche la liste.
 const end=text=>{if(!text)return null;const [y,m,d]=text.split('-').map(Number);return new Date(y,m-1,d+1).getTime()-1};
 const known=(label,edition,date)=>Object.freeze({known:true,label,edition,end:end(date),reason:''});
 const unknown=(label,reason,edition='')=>Object.freeze({known:false,label,edition,end:null,reason});
 const gone=label=>Object.freeze({known:true,label,edition:'',end:null,reason:'Support terminé'});

 function of(host){
  const os=fold(host?.os),build=Number(/^\d+\.\d+\.(\d{4,6})(?:\.\d+)?$/.exec(fold(host?.osVersion))?.[1]||0);
  if(!os)return unknown('Système non renseigné','Système absent du relevé');
  const old=/\bwindows (server )?(xp|vista|7|8\.1|8|2000|2003|2008|2012)( r2)?\b/.exec(os);
  if(old)return gone('Windows '+(old[1]?'Server ':'')+(old[2]==='xp'?'XP':old[2]==='vista'?'Vista':old[2])+(old[3]?' R2':''));
  if(/\bserver\b/.test(os)){
   // Les versions semestrielles de Server portent le même build qu’une version annuelle : l’année doit être écrite.
   const year=/\b(20\d\d)\b/.exec(os)?.[1],row=servers.find(s=>s[0]===year);
   if(!row)return unknown(year?'Windows Server '+year:'Windows Server','Version de Windows Server absente de la table','server');
   return build&&build!==row[1]?unknown('Windows Server '+year,'Le nom et le numéro de version ne concordent pas','server'):known('Windows Server '+year,'server',row[2])
  }
  if(!/\bwindows (10|11)\b/.test(os))return unknown(host.os.trim(),'Système absent de la table');
  const iot=/\biot\b/.test(os);
  if(/\bltsb\b/.test(os))return unknown('Windows 10 LTSB','Date non relevée pour cette version longue durée','ltsc');
  if(/\bltsc\b/.test(os)){
   const row=longTerm.find(r=>r[1]===build),label=row?.[0]||'Windows LTSC';
   if(!row)return unknown(label,build?'Version longue durée absente de la table':'Numéro de version absent du relevé','ltsc');
   return iot&&!row[3]?unknown(label+' IoT','Date non relevée pour cette version longue durée','ltsc'):known(label+(iot?' IoT':''),'ltsc',row[iot?3:2])
  }
  // Le build décide : Windows 11 garde parfois « Windows 10 » dans son nom d’origine.
  const release=fold(host.osRelease).toUpperCase(),name='Windows '+/\bwindows (10|11)\b/.exec(os)[1];
  const row=build?clients.find(c=>c[1]===build):release?clients.find(c=>c[0]===name+' '+release):null;
  if(!row)return unknown(name,build?'Version '+build+' absente de la table':release?'Version '+release+' absente de la table':'Numéro de version absent du relevé');
  if(iot)return unknown(row[0]+' IoT','Date non relevée pour cette édition');
  const pro=/\b(pro|professionnel|professional|famille|home)\b/.test(os),company=/\b(entreprise|enterprise|education)\b/.test(os);
  if(!pro&&!company)return unknown(row[0],'Édition non reconnue');
  return known(row[0],pro?'pro':'enterprise',row[pro?2:3])
 }
 const DAY=86400000,midnight=t=>new Date(t).setHours(0,0,0,0);
 // Des jours de calendrier : un changement d’heure ne fait pas basculer un poste d’une liste à l’autre.
 const days=(date,now)=>Math.round((midnight(date)-midnight(now))/DAY);
 function level(result,now=Date.now()){
  if(!result?.known)return 'unknown';
  if(result.end===null)return 'ended';
  const left=days(result.end,now);
  return left<0?'ended':left<=30?'d30':left<=90?'d90':left<=180?'d180':'later'
 }
 function report(rows,now=Date.now()){
  const out={ended:[],d30:[],d90:[],d180:[],later:[],unknown:[],releases:[]},seen=new Map(),cache=new Map();
  for(const row of rows){
   const key=[row.os,row.osVersion,row.osRelease].join('\n');
   let hit=cache.get(key);
   if(!hit){const result=of(row);cache.set(key,hit={result,level:level(result,now)})}
   out[hit.level].push(row);
   const {label,edition,end,reason}=hit.result,id=[label,edition,reason].join('\n'),group=seen.get(id);
   if(group)group.rows.push(row);
   else{const item={label,edition,end,reason,level:hit.level,rows:[row]};seen.set(id,item);out.releases.push(item)}
  }
  // La première échéance d’abord. Une version inconnue ferme la liste, elle n’est ni bonne ni mauvaise.
  const rank=r=>r.level==='unknown'?Infinity:r.end??-Infinity;
  out.releases.sort((a,b)=>rank(a)-rank(b)||b.rows.length-a.rows.length||a.label.localeCompare(b.label,'fr',{numeric:true}));
  return out
 }
 window.wxSupport=Object.freeze({
  of,level,days,report,checked:'2026-12-31',
  note:'Windows 10 peut recevoir des mises à jour étendues payantes. Le relevé WAPT ne dit pas si un poste y est inscrit.',
  tables:Object.freeze({clients,longTerm,servers})
 })
})();
