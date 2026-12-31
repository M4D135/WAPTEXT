;(()=>{
 'use strict';
 // Un filtre du Tableau de bord ou une catégorie de graphique, écrit comme une recherche de Postes.
 // Rend null quand la recherche ne dirait pas la même chose : la liste exacte est alors transmise.
 const MISSING=['—','–','non renseigne','inconnu','sans ecart signale'];
 const champs={site:'site',version:'agent',agent:'agent',status:'statut',audit:'audit',os:'os',ou:'ou',model:'modele',
  rawSite:'sitead',siteOrigin:'origine',siteIssue:'ecart',serviceCode:'service'};
 const etats={error:'erreur',erreur:'erreur','to-upgrade':'à mettre à jour','a mettre a jour':'à mettre à jour','mise a jour':'à mettre à jour',ok:'ok'};
 const portees={all:'',online:'connexion:joignable',offline:'connexion:"hors ligne"',error:'statut:erreur',
  upgrade:'statut:"à mettre à jour"',undated:'contact:[absent]',unassigned:'site:[absent]',untagged:'agent:[absent]',auditError:'audit:erreur'};
 const liens={joignable:portees.online,'hors ligne':portees.offline,'non renseignee':'connexion:[absent]'};
 // Mêmes bornes que les barres « Dernier contact ». Une date future n’a pas d’écriture : elle rend null.
 const ages={'24 h':'contact:<=24h','1 a 7 j':'contact:>1j contact:<=7j','8 a 30 j':'contact:>7j contact:<=30j',
  '31 a 90 j':'contact:>30j contact:<=90j','> 90 j':'contact:>90j','sans date':portees.undated};
 const clean=v=>String(v??'').trim();
 const fold=v=>clean(v).normalize('NFD').replace(/\p{M}/gu,'').toLowerCase();
 // Entre guillemets, aucun caractère n’est un opérateur. Un guillemet dans la valeur ne s’écrit pas.
 const quoted=v=>v.includes('"')?null:/^[\p{L}\p{N}][\p{L}\p{N}._@\\/+-]*$/u.test(v)?v:'"'+v+'"';
 // Plusieurs filtres s’ajoutent : celui de l’écran, celui du widget et la catégorie ouverte.
 const versRecherche=(...filtres)=>{
  const textes=filtres.flat().map(un);
  return textes.includes(null)?null:[...new Set(textes.flat())].join(' ')
 };
 function un(filtre){
  // Une liste prête est déjà une recherche. Les filtres de l’écran s’y ajoutent.
  const f=filtre||{},out=[clean(f.recherche)],portee=clean(f.scope)||'all';
  if(portee==='stale')out.push('contact:>'+(Math.floor(Number(f.days))||30)+'j');
  else if(Object.hasOwn(portees,portee))out.push(portees[portee]);
  else return null;
  for(const [cle,textes] of [['reach',liens],['age',ages]])if(clean(f[cle])){
   const texte=textes[fold(f[cle])];
   if(!texte)return null;
   out.push(texte)
  }
  for(const [cle,champ] of Object.entries(champs)){
   const v=clean(f[cle]);
   if(!v)continue;
   const texte=MISSING.includes(fold(v))?'[absent]':quoted(champ==='statut'&&etats[fold(v)]||v);
   if(texte===null)return null;
   out.push(champ+':'+texte)
  }
  for(const mot of clean(f.query).split(/\s+/).filter(Boolean)){
   const texte=quoted(mot);
   if(texte===null)return null;
   out.push(texte)
  }
  return out.filter(Boolean)
 }
 // Le nombre cliqué et la liste ouverte sont toujours égaux. Aucun poste n’est coché.
 function ouvrir(filtre,hosts,label){
  const postes=window.wxPostes,texte=filtre?versRecherche(filtre):null;
  let ouvert=!!postes;
  if(ouvert&&texte!==null){
   ouvert=postes.open(texte);
   if(ouvert===true&&Number(document.getElementById('machineCount')?.dataset.count)===hosts.length)return true
  }
  if(ouvert===true)ouvert=postes.focus(hosts,label);
  if(!ouvert)window.wxNotice?.('Le relevé a changé. Actualisez le parc avant d’ouvrir ces postes.','warn');
  return ouvert
 }
 window.wxCriteres=Object.freeze({versRecherche,ouvrir})
})();
