;(()=>{
 'use strict';
 // Texte d’une note de ticket : WAPT, annuaire et service dans un seul bloc. Rien n’est lu, copié
 // ni envoyé ici. Ce qui n’est pas coché n’apparaît nulle part, même à l’intérieur d’une autre valeur.
 const MAX=200,{date,state}=window.wxFormat;
 // Les caractères de contrôle d’un relevé deviennent des espaces : une valeur tient sur une ligne.
 const clean=v=>typeof v==='string'||typeof v==='number'?String(v).replace(/[\u0000-\u001f\u007f-\u009f\u2028\u2029]+/g,' ').trim():'';
 const options=Object.freeze([['name','Nom du poste'],['user','Utilisateur'],['ip','Adresse IP'],['uuid','UUID'],['ou','Unité d’annuaire'],['detail','Détail du contrôle']].map(([id,label])=>Object.freeze({id,label,checked:false})));
 // Ce que l’annuaire confirme ou contredit, sans la valeur : [identique, différent, non comparable].
 const AGAINST={name:['nom identique','nom différent','nom non comparable'],unit:['unité identique','unité différente','unité non comparable'],system:['système identique','système différent','système non comparable']};
 const LEVEL={ok:'vérifié',info:'à savoir',warn:'à vérifier',bad:'grave',unknown:'inconnu'};
 // Tout ce qui identifie le poste, la personne ou l’unité, sous chaque forme rencontrée dans un relevé.
 function terms({host,ad},include){
  const users=[host?.user,...(Array.isArray(host?.relationUsers)?host.relationUsers.flatMap(r=>[r?.account,r?.login]):[])].map(clean);
  const units=[host?.ou,ad?.DN].map(clean);
  const all={name:[host?.name,host?.fqdn,ad?.Name,ad?.DNS],user:[...users,...users.flatMap(u=>[u.split('\\').pop(),u.split('@')[0]])],
   ip:clean(host?.ip).split(/[\s,;]+/),uuid:[clean(host?.uuid).replace(/^\{|\}$/g,'')],ou:[...units,...units.flatMap(u=>u.split(/(?<!\\),/).filter(p=>/^\s*ou=/i.test(p)))]};
  return [...new Set(Object.keys(all).filter(k=>!include[k]).flatMap(k=>all[k]).map(clean).filter(t=>t.length>2))].sort((a,b)=>b.length-a.length)
 }
 function build({host=null,ad=null,service=null,check=null,compare=[],stamp=''}={},{include={}}={}){
  const words=terms({host,ad},include),rule=words.length?new RegExp('(?<![\\p{L}\\p{N}_])(?:'+words.map(w=>w.replace(/[\\^$.*+?()[\]{}|]/g,'\\$&')).join('|')+')(?![\\p{L}\\p{N}_])','giu'):null;
  // Masquer avant de couper : un nom coupé en deux ne serait plus reconnu.
  const safe=v=>{const s=clean(v),t=rule?s.replace(rule,'[masqué]'):s;return t.length>MAX?t.slice(0,MAX-1)+'…':t||'–'};
  const day=v=>date(v,{relative:false}),code=(v,domain)=>{const s=state(v,domain);return s.known?s.text:safe(v)};
  const hidden=[],missing=[],parts=[],part=(...lines)=>parts.push(lines.filter(Boolean).map(([k,v])=>k+' · '+v).join('\n'));
  // Une donnée cochée sort telle quelle. Décochée, seul son libellé est signalé à part.
  const chosen=(id,label,value,doubt)=>{if(include[id])return [label,safe(value)+(doubt&&clean(value)?' · à vérifier':'')];if(clean(value))hidden.push(options.find(o=>o.id===id).label);return null};
  if(!host){missing.push('WAPT');part(['WAPT','non lu'])}
  // L’heure est celle du relevé, pas celle où la note s’ouvre : un état du matin ne passe pas pour récent.
  else part(['WAPT',stamp?'relevé du '+day(stamp):'relevé sans date'],chosen('name','Poste',clean(host.fqdn)||host.name),['État',code(host.status,'host')],['Audit',code(host.audit,'audit')],['Connexion',code(host.reachable,'reach')],
   ['Dernier contact',day(host.contact)],['Inventaire',day(host.inventory)],['Système',safe(host.os)],['Modèle',safe(host.model)],['Agent WAPT',safe(host.version)],
   chosen('user','Utilisateur',host.user),chosen('ip','Adresse IP',host.ip),chosen('uuid','UUID',host.uuid,host.uuidIssue),chosen('ou','Unité',host.ou));
  if(check){
   const rows=Array.isArray(check.rows)?check.rows:[];
   if(!include.detail&&rows.some(r=>clean(r?.text)))hidden.push('Détail du contrôle');
   part(['À regarder',rows.length?String(rows.length):'rien dans ce qui a été lu'],...rows.map(r=>[safe(r?.title),(LEVEL[r?.state]||LEVEL.unknown)+(include.detail?' · '+safe(r?.text):'')]))
  }
  const against=compare.filter(c=>AGAINST[c.key]).map(c=>AGAINST[c.key][c.same===true?0:c.same===false?1:2]).join(', ');
  if(!ad){missing.push('Annuaire');part(['Annuaire','non lu'])}
  else part(['Annuaire','lu le '+day(ad.at)+(ad.Partial?', lecture partielle':'')],['Compte ordinateur',ad.Enabled===true?'actif':ad.Enabled===false?'désactivé':'–'],['Système',safe(ad.OS)],['Modifié',day(ad.Changed)],against&&['Par rapport à WAPT',against],include.ou?['Emplacement',safe(ad.DN)]:null);
  if(!service){missing.push('Service');part(['Service WAPT','non lu'])}
  else part(['Service WAPT','lu le '+day(service.at)],['État',safe(service.state)],['Démarrage',safe(service.mode)]);
  return {text:parts.join('\n\n'),missing,hidden:[...new Set(hidden)]}
 }
 window.wxNote=Object.freeze({options,build})
})();
