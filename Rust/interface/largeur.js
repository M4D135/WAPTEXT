;(()=>{
 'use strict';
 // « Pleine largeur » sur les quatre écrans du parc : le menu et les marges laissent leur place au tableau.
 // Rien d’autre ne change, ni filtre, ni tri, ni sélection. Le choix vaut pour ces quatre écrans et pour la session.
 const PAGES=['Parc','Supervision','Terrain','Postes'],nav=$('toggleNav'),tools=document.querySelector('.head-tools');
 if(!nav||!tools)return;
 const can=()=>window.wxFeatures?.can('wideView')!==false,hidden=()=>document.body.classList.contains('nav-hidden');
 document.head.append(el('style','',[
  '#wideView{min-height:30px;padding:3px 10px;font-size:12px}#wideView svg{width:15px;height:15px}#wideView[aria-pressed=true]{background:var(--wx-hover);color:var(--blue);border-color:var(--blue)}#wideView[hidden]{display:none}',
  'body.wide #main{padding-left:10px;padding-right:10px}body.wide #main>.content{max-width:none}@media(max-width:820px){#wideView span{display:none}}'
 ].join('\n')));
 const toggle=button('Pleine largeur','sidebar','outline',()=>{wanted=!wanted;apply()});
 toggle.id='wideView';toggle.firstElementChild.firstElementChild.setAttribute('d','M9 4H4V9M15 4H20V9M9 20H4V15M15 20H20V15');tools.prepend(toggle);
 // folded : le menu a été replié par ce bouton. Un menu déjà fermé à la main reste fermé en sortant.
 let wanted=false,folded=false;
 function apply(){
  const here=PAGES.includes(document.body.dataset.page)&&can(),on=wanted&&here;
  toggle.hidden=!here;toggle.setAttribute('aria-pressed',String(on));toggle.title=on?'Revenir à la largeur habituelle':'Donner toute la largeur au tableau. Filtres, tri et sélection restent.';
  if(on===document.body.classList.contains('wide'))return;
  document.body.classList.toggle('wide',on);
  if(on){folded=!hidden();if(folded)nav.click()}
  else if(folded){folded=false;if(hidden())nav.click()}
 }
 // Rouvrir le menu à la main, c’est quitter la pleine largeur.
 nav.addEventListener('click',()=>{if(document.body.classList.contains('wide')&&!hidden()){folded=wanted=false;apply()}});
 window.addEventListener('wxPage',apply);window.addEventListener('wxFeaturesChanged',apply);apply()
})();
