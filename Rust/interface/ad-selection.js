;(()=>{
 'use strict';
 // La cible et la sélection restent natives. Conserver uniquement le dernier bouton entre deux rendus.
 // Le tableau des résultats garde lui-même sa ligne et sa hauteur.
 let last=null;
 const forget=()=>{last=null};
 for(const event of ['wxClear','wxLogout','wxCredentialsChanged','wxData'])window.addEventListener(event,forget);
 document.addEventListener('click',event=>{
  forget();
  const button=event.target.closest?.('#Annuaire button[data-op]');
  if(!button||button.disabled||button.dataset.op==='adReport'||!button.dataset.op.startsWith('ad'))return;
  last={op:button.dataset.op,key:button.dataset.key}
 },true);
 function render(root){
  const action=last;forget();
  queueMicrotask(()=>{
   if(!root.isConnected||page!=='Annuaire'||locked()||!focusFree(root))return;
   restore(root,action)
  })
 }
 function restore(root,action){
  const queue=root.querySelector('.ad-queue');
  // Ne jamais focaliser un bouton de modification après une relecture.
  if(queue){
   const heading=queue.querySelector('h2');
   heading.tabIndex=-1;
   heading.focus({preventScroll:true});
   heading.scrollIntoView({block:'nearest'});
   return
  }
  if(!action||root.querySelector('.ad-edit-plan,.ad-group-plan'))return;
  const same=[...root.querySelectorAll('.ad-selection button[data-op]')].find(
   b=>!b.disabled&&b.dataset.op===action.op&&b.dataset.key===action.key);
  const target=same||(action.op.startsWith('adColumns')?root.querySelector('.ad-columns summary'):
   root.querySelector('.ad-selection button:not(:disabled)'));
  if(!target)return;
  target.focus({preventScroll:true});
  target.scrollIntoView({block:'nearest',inline:'nearest'})
 }
 document.head.append(el('style','',`
 #Annuaire .ad-selection.actions,#Annuaire .ad-summary,#Annuaire .ad-report,#Annuaire .ad-columns{margin-top:8px;flex-wrap:wrap}
 #Annuaire .ad-results{margin-top:8px}
 #Annuaire .ad-columns summary,#Annuaire .ad-report summary{cursor:pointer;font-size:13px;font-weight:600}
 #Annuaire .ad-columns .actions{margin:8px 0;flex-wrap:wrap}
 #Annuaire .ad-columns label{display:flex;align-items:center;gap:4px}
 #Annuaire .ad-columns input{width:auto;min-height:0}
 #Annuaire .ad-queue{min-width:0;overflow-wrap:anywhere}
 #Annuaire .ad-queue progress{accent-color:var(--wx-accent)}
 `));
 window.wxAdSelection={render}
})();
