;(()=>{
 'use strict';
 // Le bouton adresse seulement la console. L’autre écran n’a ni script, ni
 // sélection commune modifiable, ni commande de confirmation.
 const views={Accueil:['fiche','Détacher la fiche'],Postes:['tableau','Détacher tout le parc'],Operations:['journal','Détacher le journal']};
 let stale=false;
 const current=()=>window.wxSource?.current();
 const host=()=>window.wxFiche?.data().host;
 const possible=()=>{
  if(!views[page]||!wxFeatures.can('secondWindow')||!wxFeatures.can(page)||window.wxDemonstration?.active)return false;
  if(page==='Operations')return wxFeatures.can('operationJournal');
  if(stale||!current()?.revision)return false;
  return page==='Postes'||!!host()?.uuid&&!host().uuidIssue
 };
 function open(){
  if(locked()||!possible()||window.wxGarde?.masked())return;
  const [kind]=views[page],request={kind};
  if(kind!=='journal')request.revision=current().revision;
  if(kind==='fiche')request.uuid=host().uuid;
  send('Detacher',request)
 }
 const showSecond=button('Détacher','monitor','outline',open);
 showSecond.id='wxDetach';showSecond.hidden=true;
 document.querySelector('.head-tools').append(showSecond);
 function draw(){
  showSecond.hidden=!possible();
  if(showSecond.hidden)return;
  const label=views[page][1];
  showSecond.title=label+' dans la deuxième fenêtre en lecture seule. La vue déjà ouverte sera remplacée.';
  showSecond.setAttribute('aria-label',label);
  showSecond.lastElementChild.textContent=label
 }
 for(const event of ['wxFiche','wxFeaturesChanged','wxPage','wxClear','wxData','wxStale'])window.addEventListener(event,()=>{
  if(event==='wxClear'||event==='wxData')stale=false;
  if(event==='wxStale')stale=true;
  queueMicrotask(draw)
 });
 // La reprise lève le verrou mais ne rouvre aucun contenu.
 window.addEventListener('wxUnmask',()=>{
  if(window.wxDemonstration?.active||!wxFeatures.can('secondWindow'))return;
  try{bridge?.postMessage({action:'ReveilSeconde',rid:++lastRid})}catch{}
 });
 document.head.append(el('style','',`
 #wxDetach{padding:5px 10px;min-height:31px;font-size:12px;white-space:nowrap}
 @media(max-width:1120px){#wxDetach{padding:5px 7px}#wxDetach span{display:none}}
 `))
})();
