;(()=>{
 'use strict';
 // Préréglages de Fonctionnalités et effets d’une case. Rien n’est enregistré ici : ce module remplit
 // des cases et dit ce qui change. Une fonction que personne n’a classée sort dans « undecided », et
 // l’essai sur le vrai catalogue échoue : elle ne peut pas être coupée ou gardée par hasard.
 const list=text=>text.split(' ');
 // Terrain. Ces rubriques sont classées en entier, les autres fonction par fonction.
 const FIELD={on:['Interface','Poste Windows','Agent WAPT','Annuaire'],
  cut:list('Supervision Analyse Applications Requetes reports wads campaign Depot acl sign Menu slideCheck slideFiles boardWall boardCapture wadsCheck wadsCompare campaignKeep campaignRule campaignModels campaignReport updateBatch packageTrend widgetNotes boardKeys widgetFind slideTouches boardModels whereToStart alertRules ownRules complianceWidgets compareBoards siteHeat mondayMeeting packageCard repoHealth rollback serverCan rightsRead rightsLink waptRoles'),
  keep:list('Parc Postes Traiter Garanties Terrain freshness definitions widgets windows exitFolder compare fleetTwins hostReference tableExport names keepFleet localData accountUses pingBatch extended thresholds Lots deploiement Operations sendReceipts tracking repair Console Serveur ClientWapt Pack Entreprise Lieux Compte serverTest serverList privileges appState certDates nearPlaces lotPrepare followSent wavePreview selectionCheck setAside preflight packageProfiles packageErrors queueStall failureHelp cancelTask guides news serverCards')};
 // Supervision. Les écritures et les gestes sur le poste partent d’eux-mêmes ; restent les écrans.
 const WATCH={on:['Interface','Annuaire','Analyse'],
  cut:list('Ping Partage Reboot Service Cache Journaux Toolbox Laps Ou Renommer Interventions Remplacement Lots deploiement Menu names repair lotPrepare followSent wavePreview selectionCheck setAside preflight campaignModels campaignReport rollback'),
  keep:list('Parc Supervision Postes Traiter Garanties Terrain freshness definitions exitFolder compare fleetTwins hostReference tableExport keepFleet localData accountUses thresholds Operations operationJournal sendReceipts tracking wads agentCheck Accueil Inventaire findings ticket history Serveur Depot acl ClientWapt Pack Entreprise Lieux Compte serverList privileges slideCheck slideFiles boardWall boardCapture nearPlaces wadsCheck wadsCompare packageProfiles queueStall failureHelp serverCards serverCan rightsRead rightsLink waptRoles')};
 const PRESETS=[
  {key:'read',title:'Lecture seule',help:'Coupe chaque fonction qui modifie un poste, un compte, un paquet ou un réglage partagé. Les lectures restent.',
   // Le journal et les reçus se lisent. Leur ménage reste refusé par la lecture seule.
   off:f=>f.kind==='write'&&!['operationJournal','sendReceipts'].includes(f.key)||f.key==='deploiement'},
  {key:'field',title:'Terrain',help:'Garde Postes, la carte, tout ce qui touche au poste et au compte, et les envois sur une sélection. Coupe Supervision, analyses, WADS, campagnes, dépôt, droits du serveur et menu WAPT.',
   off:f=>placed(f,FIELD)},
  {key:'watch',title:'Supervision',help:'Garde les tableaux, les cartes, les analyses et les lectures. Coupe toute écriture et tout geste sur un poste.',
   off:f=>placed(f,WATCH,true)},
  {key:'all',title:'Tout activé',help:'Remet chaque fonction, sauf celles livrées éteintes : elles s’allument une par une.',off:()=>false}
 ];
 // « strict » coupe aussi tout ce qui écrit ou parle au poste, sauf ce qui est gardé par son nom.
 function placed(f,{on,cut,keep},strict){
  if(cut.includes(f.key))return true;if(keep.includes(f.key))return false;
  if(strict&&['write','host'].includes(f.kind))return true;
  return on.includes(f.section)||strict&&f.kind==='read'?false:null
 }
 // Cases à décocher pour un préréglage. Une fonction qui dépend d’une autre suit son sort.
 function choose(catalog,key){
  const {off}=PRESETS.find(p=>p.key===key),by=new Map(catalog.map(f=>[f.key,f])),known=new Map(),undecided=[];
  const decide=f=>{
   if(known.has(f.key))return known.get(f.key);
   let out=off(f);
   if(out===null){const above=f.parents.map(k=>by.get(k)).filter(Boolean).map(decide);out=above.includes(true)?true:above.length&&!above.includes(null)?false:null}
   known.set(f.key,out);return out
  };
  const cut=new Set();
  for(const f of catalog){const out=decide(f);if(out===null)undecided.push(f.key);else if(out)cut.add(f.key)}
  return {off:cut,undecided}
 }
 // Fonctions vraiment coupées : les cases décochées et tout ce qui en dépend.
 function effective(catalog,off){
  const by=new Map(catalog.map(f=>[f.key,f])),known=new Map();
  const dead=key=>{if(!known.has(key))known.set(key,off.has(key)||(by.get(key)?.parents||[]).some(dead));return known.get(key)};
  return new Set(catalog.filter(f=>dead(f.key)).map(f=>f.key))
 }
 // Ce qu’une fonction emporte avec elle, dans l’ordre du catalogue.
 function hides(catalog,key){const out=effective(catalog,new Set([key]));out.delete(key);return catalog.filter(f=>out.has(f.key))}
 // Différence entre deux choix, par rubrique : coupées, remises, et celles qui suivent sans qu’on y touche.
 function preview(catalog,before,after){
  const was=effective(catalog,before),is=effective(catalog,after),out=new Map();
  for(const f of catalog){
   if(before.has(f.key)===after.has(f.key)&&was.has(f.key)===is.has(f.key))continue;
   if(!out.has(f.section))out.set(f.section,{section:f.section,off:[],on:[],hidden:[],shown:[]});
   const touched=before.has(f.key)!==after.has(f.key),part=touched?after.has(f.key)?'off':'on':is.has(f.key)?'hidden':'shown';
   out.get(f.section)[part].push(f)
  }
  return [...out.values()]
 }
 // Liste à coller dans un ticket. Des noms de fonctions, aucune donnée du parc.
 function text(catalog,off){
  const dead=effective(catalog,off),lines=[];let section='';
  for(const f of catalog)if(dead.has(f.key)){
   if(f.section!==section)lines.push('',section=f.section);
   lines.push('- '+f.label+(off.has(f.key)?f.shipped?' (livrée éteinte)':'':' (masquée avec une autre)'))
  }
  return ['Fonctions désactivées de WAPTEXT',...(lines.length?lines:['','Aucune'])].join('\r\n')
 }
 window.wxPrereglages=Object.freeze({presets:PRESETS.map(({key,title,help})=>Object.freeze({key,title,help})),choose,effective,hides,preview,text,named:[...FIELD.cut,...FIELD.keep,...WATCH.cut,...WATCH.keep]})
})();
