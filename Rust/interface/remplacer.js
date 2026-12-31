;(()=>{
 'use strict';
 // Remplacer un poste : ce qui manque au nouveau par rapport à l’ancien. Fonctions pures, sans
 // lecture ni écriture. Une liste non lue reste inconnue. Dans une liste partielle, une absence
 // n’est qu’un indice. Aucune étape ne vise l’ancien poste.
 const {build,identity,packages,software,UNREAD}=window.wxComparer,{parent,sameUnit}=window.wxConstats;
 const clean=v=>typeof v==='string'?v.trim():'';
 const fold=v=>clean(v).normalize('NFKD').replace(/\p{M}/gu,'').toLowerCase().replace(/\s+/g,' ');
 const dns=v=>fold(v).replace(/\.$/,'');
 // Raison d’un refus, ou rien. Les deux fiches sont celles du relevé affiché. Un nom court commun
 // ne départage jamais deux postes : l’UUID et le nom DNS le font. « doubt » : fiches à l’UUID douteux.
 function refusal(old,fresh,hosts,doubt){
  if(!hosts.includes(old))return 'L’ancien poste est absent du relevé affiché.';
  if(!clean(old.uuid)||doubt.has(old))return 'UUID de l’ancien poste à vérifier dans Postes.';
  if(!hosts.includes(fresh))return 'Cochez le nouveau poste, et lui seul.';
  if(fresh===old)return 'C’est l’ancien poste. Cochez le nouveau.';
  if(!clean(fresh.uuid)||doubt.has(fresh))return 'UUID du nouveau poste à vérifier dans Postes.';
  const name=dns(fresh.fqdn);
  if(!name)return 'Nom DNS du nouveau poste absent du relevé.';
  if(hosts.some(h=>h!==fresh&&dns(h.fqdn)===name))return 'Deux fiches portent le nom DNS du nouveau poste. Départagez-les dans Postes.';
  return ''
 }
 // Un paquet d’unité porte le chemin de l’unité. Il suit le rangement et ne s’installe pas à la main.
 const byUnit=p=>/^(ou|cn|dc)=/i.test(clean(p?.name));
 const leaf=dn=>(/^(?:CN|OU)=((?:\\.|[^,\\])*)/i.exec(clean(dn))?.[1]||clean(dn)).replace(/\\(.)/g,'$1');
 // Dans l’identité, une valeur absente est inconnue. Ce n’est pas un écart.
 const known=read=>({...read,rows:read.rows.map(r=>r.value?r:{...r,unknown:true})});
 // L’emplacement lu dans l’annuaire est plus récent que celui du relevé, s’il est lu des deux côtés.
 function units(a,b){
  const read=[a,b].map(s=>parent(s.card?.DN));
  return read.every(Boolean)?read:[a,b].map(s=>parent(s.host.ou))
 }
 // side : {host,card,packages,software}. Une liste lue est {rows,warning}, sinon null.
 function compare(old,fresh){
  // Une liste lue mais vide ne prouve rien : WAPT rend la même pour un poste qui n’a encore rien envoyé.
  const thin=key=>sides.some(s=>s[key]&&(!!s[key].warning||!s[key].rows.length));
  const sides=[old,fresh],place=units(old,fresh),part={
   groups:sides.some(s=>s.card&&(s.card.GroupsPartial===true||!s.card.Groups?.length)),packages:thin('packages'),software:thin('software')};
  const facts=sides.map((s,i)=>{const read=known(identity(s.host));return {...read,rows:read.rows.map(r=>r.key==='ou'?{...r,value:place[i],unknown:!place[i]}:r)}});
  const result=build({columns:sides.map((s,i)=>({key:i?'fresh':'old',title:s.host.name||s.host.fqdn})),sections:[
   {key:'identity',title:'Identité',keep:true,values:facts},
   {key:'groups',title:'Groupes Active Directory',values:sides.map(s=>s.card?{state:'ok',rows:(s.card.Groups||[]).map(g=>({key:fold(g),label:leaf(g),value:'Membre',info:false}))}:UNREAD)},
   {key:'packages',title:'Paquets WAPT',values:sides.map(s=>packages(s.packages?.rows.filter(p=>!byUnit(p)),s.host))},
   {key:'software',title:'Logiciels',values:sides.map(s=>software(s.software?.rows))}]});
  // Le même chemin d’unité s’écrit de plusieurs façons.
  const unit=result.sections[0].rows.find(r=>r.key==='ou'),same=sameUnit(...place);
  unit.different=same===false;unit.unknown=same===null;
  return {...result,partial:part}
 }
 // Premier mot du logiciel qui n’est pas celui de l’éditeur : c’est lui que porte le nom du paquet.
 function keyword(item){
  const plain=v=>fold(v).replace(/[^a-z0-9 ]/g,''),maker=new Set(plain(item.status).split(' ')),words=plain(item.name).split(' ').filter(Boolean);
  return words.find(w=>/[a-z]/.test(w)&&!maker.has(w))||words[0]||''
 }
 // Étapes dans l’ordre conseillé. state : todo, unread, partial (aucune absence vue, liste incomplète) ou done.
 function plan(comparison,old){
  const section=key=>comparison.sections.find(s=>s.key===key),unit=section('identity').rows.find(r=>r.key==='ou');
  // Un logiciel posé par un paquet WAPT arrive avec ce paquet.
  const origin=new Map();
  for(const item of old.software?.rows||[]){const key=software([item]).rows[0]?.key;if(key&&!origin.has(key))origin.set(key,item)}
  const step=(key,items,read,certain)=>({key,count:read?items.length:null,items,certain,state:!read?'unread':items.length?'todo':certain?'done':'partial'});
  const missing=(key,take=r=>({name:r.label}))=>{
   const s=section(key),absent=s.rows.filter(r=>!r.info&&r.cells[0].state==='ok'&&r.cells[1].state==='absent').map(take).filter(Boolean);
   return step(key,absent,s.read.every(Boolean),!comparison.partial[key])
  };
  return [
   step('move',unit.different?[{name:unit.cells[0].text}]:[],!unit.unknown,true),
   missing('groups'),
   missing('packages',r=>({name:r.label,version:r.cells[0].text})),
   missing('software',r=>{const item=origin.get(r.key);return item?.package?null:{name:r.label,version:r.cells[0].text,word:item?keyword(item):''}})
  ]
 }
 window.wxRemplacer=Object.freeze({refusal,compare,plan})
})();
