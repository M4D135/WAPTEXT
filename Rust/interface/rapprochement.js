;(()=>{
 'use strict';
 // Écarts entre le parc WAPT et les ordinateurs de l’annuaire. Une lecture partielle ne prouve pas une
 // absence, et un nom partagé ne choisit jamais une fiche. Chaque fiche tombe dans une seule famille.
 const DAY=24*3600000;
 const clean=v=>typeof v==='string'?v.trim():'';
 const plain=/^[\x21-\x7e]*$/,fold=v=>{const s=clean(v);return plain.test(s)?s.toLowerCase():s.normalize('NFD').replace(/\p{M}/gu,'').toLowerCase().replace(/\s+/g,' ')};
 // Un nom sans point n’est pas un nom DNS complet : l’agent d’un poste hors domaine l’envoie ainsi.
 const identity=(full,name)=>{const s=fold(full).replace(/\.+$/,'');return {full:s.includes('.')?s:'',short:(s||fold(name)).split('.')[0].replace(/\$$/,'')}};
 // Un parc entier ne compte que quelques systèmes différents.
 const systems=new Map(),system=v=>{
  if(!systems.has(v)){if(systems.size>500)systems.clear();systems.set(v,fold(v).replace(/^microsoft /,'').replace(/\bprofessionnel\b|\bprofessional\b/,'pro').replace(/\bentreprise\b/,'enterprise').replace(/\bfamille\b/,'home'))}
  return systems.get(v)
 };
 const online=v=>v===true||['joignable','ok','true','online','connected'].includes(fold(v));
 const cards=(list,full)=>(Array.isArray(list)?list:[]).filter(c=>c&&typeof c==='object').map(card=>({card,...identity(full(card),card.name),done:false}));
 function index(list,key){
  const map=new Map();
  for(const c of list){const k=c[key];if(!k)continue;const same=map.get(k);if(same)same.push(c);else map.set(k,[c])}
  return map
 }

 function compare(hosts,computers,scope,{now=Date.now(),days=90}={}){
  const left=cards(hosts,h=>h.fqdn),right=cards(computers,c=>c.dns),complete=scope?.complete===true;
  const pairs=[],names=[],ambiguous=[];
  const pair=(h,c,reason)=>{h.done=c.done=true;pairs.push({host:h.card,computer:c.card,reason})};
  const doubt=(list,reason)=>{for(const x of list){x.done=true;ambiguous.push({host:left.has(x)?x.card:null,computer:left.has(x)?null:x.card,reason})}};
  // Sans nom DNS lisible, il ne reste que le compte, et Windows l’arrête au quinzième caractère.
  const cut=new Set(right.filter(c=>!c.full&&c.short.length===15).map(c=>c.short));
  if(cut.size)for(const h of left)if(cut.has(h.short.slice(0,15)))h.short=h.short.slice(0,15);
  left.has=(known=>x=>known.has(x))(new Set(left));
  const shared=(word,a,b)=>word+' partagé · '+a.length+(a.length<2?' fiche':' fiches')+' WAPT, '+b.length+(b.length<2?' ordinateur':' ordinateurs')+' dans l’annuaire';
  const both=(key,step)=>{const other=index(right,key);for(const [k,a] of index(left,key))if(other.has(k))step(a,other.get(k))};
  both('full',(a,b)=>{if(a.length===1&&b.length===1)pair(a[0],b[0],'Nom DNS complet');else doubt([...a,...b],shared('Nom DNS',a,b))});
  // Le nom court ne rapproche que si une des deux fiches n’a pas de nom DNS, et s’il est unique partout.
  both('short',(a,b)=>{
   const h=a.filter(x=>!x.done),c=b.filter(x=>!x.done),bareH=h.some(x=>!x.full),bareC=c.some(x=>!x.full);
   if(a.length===1&&b.length===1&&h.length&&c.length&&(bareH||bareC))return pair(h[0],c[0],'Nom court, unique des deux côtés');
   doubt([...h.filter(x=>!x.full||bareC),...c.filter(x=>!x.full||bareH)],shared('Nom court',a,b));
   for(const x of h)if(!x.done)for(const y of c)if(!y.done)names.push([x,y])
  });
  for(const n of names)n[0].done=n[1].done=true;
  // Une branche lue en entier prouve l’absence des seuls postes que l’agent y situe. Un domaine entier ne dit
  // rien d’un poste que l’agent situe dans un autre domaine.
  const base=scope?.whole===true?fold(scope.base):'',inside=ou=>ou===base||ou.endsWith(','+base);
  const alone=left.filter(x=>!x.done).map(x=>x.card),gone=h=>{const ou=base&&fold(h.ou);return ou&&inside(ou)||complete&&!/(?:^|,)dc=/.test(ou)};
  const date=h=>typeof h.contact==='number'&&Number.isFinite(h.contact)?h.contact:null;
  const absent=alone.filter(gone).map(host=>({host,computer:null,reason:complete?'Absent de l’annuaire':'Absent de la branche où l’agent le situe'}));
  const out={
   pairs,
   disabledActive:pairs.filter(({host,computer})=>computer.enabled===false&&(online(host.reachable)||date(host)!==null&&now-date(host)<7*DAY)).map(p=>({...p,reason:'Compte désactivé, poste encore en service'})),
   names:names.map(([h,c])=>({host:h.card,computer:c.card,reason:'Même nom court, noms DNS différents'})),
   system:pairs.filter(({host,computer})=>system(host.os)&&system(computer.os)&&system(host.os)!==system(computer.os)).map(p=>({...p,reason:'Systèmes différents'})),
   adOnly:right.filter(x=>!x.done).map(({card})=>({host:null,computer:card,reason:card.enabled===false?'Compte désactivé, absent de WAPT':'Absent de WAPT'})),
   waptOnly:absent,outside:alone.filter(h=>!gone(h)).map(host=>({host,computer:null,reason:complete?'L’agent le situe dans un autre domaine':'Hors de la branche lue, ou absent'})),
   ghosts:absent.filter(({host})=>date(host)!==null&&now-date(host)>=days*DAY).map(g=>({...g,reason:g.reason+' et sans contact depuis '+days+' jours'})),
   ambiguous
  };
  return {...out,counts:Object.fromEntries(Object.entries(out).map(([k,list])=>[k,list.length])),certain:complete&&!ambiguous.length}
 }
 // Les deux valeurs à comparer. « at » donne le dernier contact quand il motive l’écart.
 function rows(result,kind){
  const name=(full,bare)=>clean(full)||clean(bare)||'–';
  return (result?.[kind]||[]).map(({host,computer,reason})=>{
   let wapt=host?name(host.fqdn,host.name):'–',ad=computer?name(computer.dns,computer.name):'–';
   if(kind==='system'){wapt=clean(host.os);ad=clean(computer.os)}
   if(kind==='disabledActive'){wapt=online(host.reachable)?'Joignable':'Contact récent';ad='Désactivé'}
   const known=name(host?.name,computer?.name);
   return {name:known==='–'?host?wapt:ad:known,wapt,ad,detail:reason,at:['disabledActive','ghosts'].includes(kind)?host.contact??null:null,host,computer}
  })
 }
 const kinds=Object.freeze([
  ['disabledActive','Désactivés mais en service','Le compte est désactivé dans l’annuaire. Le poste répond à WAPT, ou lui a répondu depuis moins de sept jours.'],
  ['names','Noms DNS différents','Même nom court des deux côtés, suffixe différent.'],
  ['system','Systèmes différents','WAPT et l’annuaire n’annoncent pas le même Windows.'],
  ['adOnly','Dans l’annuaire seulement','Un compte ordinateur sans fiche WAPT.'],
  ['waptOnly','Dans WAPT seulement','Une fiche WAPT sans compte ordinateur là où il devrait être.'],
  ['ghosts','Postes fantômes','Parmi les fiches WAPT sans compte, celles qui ne donnent plus signe de vie.'],
  ['outside','Hors de la branche lue','Seule une partie de l’annuaire a été lue : ces postes peuvent être ailleurs.'],
  ['ambiguous','Noms partagés','Plusieurs fiches portent le même nom. Aucune n’est choisie à votre place.']
 ].map(([key,title,help])=>Object.freeze({key,title,help})));
 window.wxRapprochement=Object.freeze({compare,rows,kinds})
})();
