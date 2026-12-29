;(()=>{
 'use strict';
 const nav=document.getElementById('nav');
 if(!nav||nav.querySelector('.wx-disclosure'))return;
 const groups=[];
 const compact=matchMedia('(max-width:1010px)');
 const active=()=>nav.querySelector('[data-go][aria-current=page]');
 for(const heading of nav.querySelectorAll('h2')){
  const label=heading.textContent.trim(),items=[];
  for(let n=heading.nextElementSibling;n?.matches('button[data-go]');n=n.nextElementSibling){
   if(!n.id)n.id='wx-nav-'+n.dataset.go;
   items.push(n)
  }
  if(!items.length)continue;
  const control=document.createElement('button');
  control.type='button';control.className='wx-disclosure';
  control.setAttribute('aria-controls',items.map(n=>n.id).join(' '));
  control.setAttribute('aria-label',label);
  const contents=items.map(b=>b.title).join(' · ');
  control.append(label,icon('right'));heading.classList.add('wx-group');heading.replaceChildren(control);
  const expanded=()=>control.getAttribute('aria-expanded')==='true';
  const display=open=>{
   control.setAttribute('aria-expanded',String(open));
   control.title=(open?'Replier ':'Déplier ')+label+' · '+contents;
   for(const item of items)item.classList.toggle('wx-retracted',!open)
  };
  display(groups.length<2);
  const group={items,control,display,pinned:groups.length<2};
  control.onclick=()=>{group.pinned=!expanded();display(group.pinned)};
  groups.push(group)
 }
 // Déplacer uniquement le repère de la ligne active. Un moteur sans prise
 // en charge des pseudo-éléments doit laisser le bouton lui-même immobile.
 const motion=matchMedia('screen and (prefers-reduced-motion:no-preference)');
 const canSlide=typeof KeyframeEffect!=='undefined'&&'pseudoElement' in KeyframeEffect.prototype;
 let previous=null,slide=null,offset=0;
 motion.addEventListener('change',()=>slide?.cancel());
 function highlight(){
  const target=active();
  const moving=target&&previous&&target!==previous&&motion.matches&&canSlide&&window.wxFeatures?.can("motion")!==false;
  const from=moving?previous.getBoundingClientRect():null;
  for(const g of groups){
   const current=g.items.includes(target);
   g.control.classList.toggle('wx-current',current);
   if(target!==previous)g.display(current||g.pinned)
  }
  if(target&&target!==previous){
   const progress=slide?.effect.getComputedTiming().progress??1;
   slide?.cancel();slide=null;
   target.scrollIntoView({block:'nearest'});
   if(from?.height){
    const to=target.getBoundingClientRect(),area=nav.getBoundingClientRect();
    // Rester dans la zone visible, même après repli d’une catégorie.
    const origin=from.top+from.height/2+offset*(1-progress);
    const start=Math.max(area.top+to.height/2,Math.min(area.bottom-to.height/2,origin));
    offset=Math.round(start-to.top-to.height/2);
    if(to.height&&offset)slide=target.animate(
     [{transform:'translateY('+offset+'px)'},{transform:'translateY(0)'}],
     {pseudoElement:'::after',duration:185,easing:'cubic-bezier(.22,.85,.28,1)'}
    )
   }
  }
  previous=target
 }
 highlight();
 new MutationObserver(highlight).observe(nav,{subtree:true,attributes:true,attributeFilter:['aria-current']});
 // Les noms des écrans restent visibles au survol et au clavier même lorsque
 // la barre se réduit à une colonne d’icônes.
 const hint=document.createElement('span');
 hint.id='wx-nav-hint';hint.hidden=true;hint.setAttribute('aria-hidden','true');
 document.body.append(hint);
 let hinted=null;
 function hideHint(){hint.hidden=true;hinted=null}
 function describe(b){
  if(!compact.matches||!b||b.disabled){hideHint();return}
  const rect=b.getBoundingClientRect(),area=nav.getBoundingClientRect();
  if(rect.bottom<=area.top||rect.top>=area.bottom){hideHint();return}
  hinted=b;
  hint.textContent=b.getAttribute('aria-label');
  hint.style.left=area.right+6+'px';
  hint.style.top=(rect.top+rect.bottom)/2+'px';hint.hidden=false
 }
 // Début/Fin font défiler la barre sous le pointeur immobile. Dans ce cas
 // le libellé suit le focus jusqu’au prochain mouvement de souris.
 for(const event of ['pointermove','focusin'])nav.addEventListener(event,e=>{
  const b=e.target.closest('button[data-go]');
  if(b!==hinted)describe(b)
 });
 nav.addEventListener('scroll',()=>{if(hinted)describe(hinted===document.activeElement?hinted:null)});
 for(const event of ['pointerleave','focusout','click'])nav.addEventListener(event,hideHint);
 window.addEventListener('resize',hideHint);
 window.addEventListener('wxPage',hideHint);
 document.addEventListener('keydown',e=>{if(e.key==='Escape')hideHint()});
 compact.addEventListener('change',()=>{
  const target=active();
  if(target)target.scrollIntoView({block:'nearest'})
 });
 nav.addEventListener('keydown',e=>{
  if(e.ctrlKey||e.altKey||e.metaKey||e.shiftKey||e.defaultPrevented)return;
  const origin=e.target.closest('button');
  if(!origin)return;
  const keys=['ArrowUp','ArrowDown','Home','End'];
  if(keys.includes(e.key)){
   const list=Array.from(nav.querySelectorAll('button:not(:disabled)')).filter(b=>b.getClientRects().length);
   const i=list.indexOf(origin);if(i<0)return;
   e.preventDefault();
   const n={ArrowUp:Math.max(i-1,0),ArrowDown:Math.min(i+1,list.length-1),Home:0,End:list.length-1};
   list[n[e.key]].focus();return
  }
  if(compact.matches||!['ArrowLeft','ArrowRight'].includes(e.key))return;
  const g=groups.find(g=>g.control===origin||g.items.includes(origin));if(!g)return;
  e.preventDefault();
  if(e.key==='ArrowLeft'){
   if(g.control===origin){g.pinned=false;g.display(false)}else g.control.focus()
  }else if(g.control===origin){
   g.pinned=true;g.display(true);g.items.find(item=>!item.hidden)?.focus()
  }
 })
})();
