;(()=>{
 'use strict';
 const root=$('Liste'),copy=$('copyList');
 if(!root||!copy||window.wxList)return;
 const actions=copy.closest('.actions'),summary=el('div'),count=el('strong'),note=el('span');
 summary.id='listMatch';summary.setAttribute('role','status');summary.setAttribute('aria-live','polite');
 summary.append(count,note);actions.before(summary);
 const open=button('Filtrer les postes','monitor','gradient',display);
 open.id='listPostes';open.setAttribute('aria-describedby',summary.id);
 actions.prepend(open);copy.classList.add('outline');
 document.head.append(el('style','',[
  '#listMatch{display:flex;align-items:baseline;gap:6px 14px;flex-wrap:wrap;min-width:0;background:var(--wx-soft);border-radius:11px;padding:12px 14px;font-size:12px;color:var(--secondary);line-height:1.55}',
  '#listMatch strong{font-size:13px;font-variant-numeric:tabular-nums;color:var(--wx-accent)}',
  '#listMatch[data-warn=true] strong{color:var(--wx-warn)}',
  '#Liste .list-box .actions{gap:8px;flex-wrap:wrap}'
 ].join('\n')));
 const fmt=n=>n.toLocaleString('fr-FR');
 let current=null,index=null,found=[];
 function render(){
  found=[];open.disabled=true;summary.dataset.warn='false';open.title='Afficher uniquement les postes trouvés, sans les cocher.';
  const names=current?.value;
  if(!names){
   count.textContent='Correspondances WAPT';note.textContent='Collez ou importez une liste de noms de postes.';
   return
  }
  if(!index){
   count.textContent='Parc à charger';note.textContent='« Afficher dans Postes » ouvre la connexion WAPT pour retrouver les fiches de la liste.';
   open.disabled=false;return
  }
  // Travailler sur le filtre validé par Rust, après détection de la colonne,
  // conversion des noms courts et suppression éventuelle des doublons.
  const result=window.wxMatch.report(index,['computer_name'],names.split('|').map(s=>[s]));
  found=result.hosts;
  const n=found.length,{ambiguous,unmatched,duplicates}=result;
  const parts=[fmt(ambiguous)+(ambiguous>1?' noms ambigus':' nom ambigu'),fmt(unmatched)+' sans correspondance'];
  if(duplicates)parts.push(fmt(duplicates)+(duplicates>1?' correspondances répétées':' correspondance répétée'));
  parts.push(n?'Toutes les pages, sans sélection automatique.':'Vérifiez les noms et le périmètre du compte WAPT.');
  summary.dataset.warn=String(!n||ambiguous>0||unmatched>0);
  count.textContent=fmt(n)+(n>1?' postes trouvés':' poste trouvé');
  note.textContent=parts.join(' · ');
  open.disabled=!n;
  if(!n)open.title='Aucun poste identifié de façon unique.'
 }
 function display(){
  if(locked()||open.disabled||!current)return;
  const request=current;
  function showMatches(){
   if(request!==current||root.hidden||$('result').value!==request.value)return;
   if(!found.length){notice('Aucune fiche WAPT unique ne correspond à la liste.','warn');return}
   if(!window.wxPostes?.focus(found,'Noms importés · '+fmt(found.length)+(found.length>1?' postes':' poste')))
    notice('Le parc a changé. Actualisez le parc avant de réessayer.','warn')
  }
  // La saisie et la copie doivent continuer à fonctionner hors connexion.
  // Seul le clic demande la lecture initiale du parc si elle manque.
  if(index)showMatches();else window.wxSource.hosts(showMatches)
 }
 function changed(data){
  current=data?.count>0&&typeof data.value==='string'&&data.value?{value:data.value}:null;
  render()
 }
 window.wxList={changed};
 window.addEventListener('wxData',e=>{index=Array.isArray(e.detail?.hosts)?window.wxMatch.index(e.detail.hosts):null;render()});
 for(const event of ['wxClear','wxLogout'])window.addEventListener(event,()=>{index=null;changed(null)});
 changed(null)
})();
