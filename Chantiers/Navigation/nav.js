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
  const control=document.createElement('button'),count=document.createElement('span');
  control.type='button';control.className='wx-disclosure';
  control.setAttribute('aria-controls',items.map(n=>n.id).join(' '));
  control.setAttribute('aria-label',label);
  count.className='wx-count';count.setAttribute('aria-hidden','true');count.textContent=items.length;
  control.append(label,count,icon('right'));heading.classList.add('wx-group');heading.replaceChildren(control);
  const expanded=()=>control.getAttribute('aria-expanded')==='true';
  const display=open=>{
   control.setAttribute('aria-expanded',String(open));
   control.title=(open?'Replier ':'Déplier ')+label+(open&&items.includes(active())?' · La page active reste visible':'');
   for(const item of items)item.classList.toggle('wx-retracted',!open)
  };
  display(true);
  control.onclick=()=>display(!expanded());
  groups.push({items,control,display})
 }
 let previous=null;
 function highlight(){
  const target=active();
  for(const g of groups){
   const current=g.items.includes(target);
   g.control.classList.toggle('wx-current',current);
   if(current&&target!==previous&&!compact.matches)g.display(true)
  }
  previous=target
 }
 highlight();
 new MutationObserver(highlight).observe(nav,{subtree:true,attributes:true,attributeFilter:['aria-current']});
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
   if(g.control===origin)g.display(false);else g.control.focus()
  }else if(g.control===origin){
   g.display(true);g.items[0].focus()
  }
 })
})();
