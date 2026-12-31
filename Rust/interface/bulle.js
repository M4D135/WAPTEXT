;(()=>{
 'use strict';
 // Petit encadré ouvert par un bouton : provenance d’un chiffre, filtres actifs, travail en
 // attente. Un seul à la fois. Il ne bloque pas la page et se ferme au clavier, au clic
 // dehors ou quand son bouton disparaît.
 const root=el('div'),head=el('div','bu-head'),title=el('h2'),body=el('div','bu-body');
 const shut=button('','close','link square',()=>close(true));
 let anchor=null,fill=null,planned=0;
 root.id='wxBulle';title.id='wxBulleTitle';root.hidden=true;root.tabIndex=-1;
 root.setAttribute('role','dialog');root.setAttribute('aria-labelledby',title.id);
 shut.title='Fermer';shut.setAttribute('aria-label','Fermer');shut.lastElementChild.remove();
 head.append(title,shut);root.append(head,body);document.body.append(root);
 function place(){
  planned=0;
  if(root.hidden)return;
  const a=anchor.getBoundingClientRect(),w=root.offsetWidth,h=root.offsetHeight,gap=6,edge=8;
  if(!anchor.isConnected||!a.width||a.bottom<0||a.top>innerHeight){close();return}
  const below=a.bottom+gap+h<=innerHeight-edge||a.top-gap-h<edge;
  root.style.left=Math.max(edge,Math.min(innerWidth-w-edge,a.left))+'px';
  root.style.top=Math.max(edge,below?Math.min(a.bottom+gap,innerHeight-h-edge):a.top-gap-h)+'px'
 }
 const follow=()=>{if(!root.hidden)planned||=requestAnimationFrame(place)};
 function open(from,text,content){
  if(!root.hidden&&anchor===from){close(true);return}
  close();
  anchor=from;fill=content;title.textContent=text;body.replaceChildren(...content());
  root.hidden=false;from.setAttribute('aria-expanded','true');
  place();body.scrollTop=0;root.focus({preventScroll:true})
 }
 // Le contenu suit ce qu’il décrit. Le focus reste dans l’encadré quand son bouton change.
 function refresh(){
  if(root.hidden)return;
  const held=body.contains(document.activeElement),nodes=fill();
  if(!nodes?.length){close(held);return}
  body.replaceChildren(...nodes);place();
  if(held&&!root.hidden)root.focus({preventScroll:true})
 }
 function close(back=false){
  if(root.hidden)return;
  const from=anchor,inside=root.contains(document.activeElement);
  root.hidden=true;anchor=fill=null;from.setAttribute('aria-expanded','false');body.replaceChildren();
  if((back||inside)&&from.isConnected)from.focus({preventScroll:true})
 }
 document.addEventListener('keydown',e=>{
  if(e.key!=='Escape'||root.hidden||!root.contains(e.target)&&!anchor.contains(e.target))return;
  e.preventDefault();e.stopPropagation();close(true)
 },true);
 document.addEventListener('pointerdown',e=>{if(!root.hidden&&!root.contains(e.target)&&!anchor.contains(e.target))close()},true);
 for(const event of ['wxPage','wxClear','wxLogout','wxMask'])window.addEventListener(event,()=>close());
 document.addEventListener('scroll',follow,{capture:true,passive:true});window.addEventListener('resize',follow);
 // Infobulle d’un graphique, au survol comme au clavier. Elle répète le nom accessible de
 // l’élément : un lecteur d’écran ne l’entend pas deux fois.
 const tip=el('div','wx-tip bu-tip');let over=null,spot=null;
 tip.setAttribute('popover','manual');tip.setAttribute('aria-hidden','true');document.body.append(tip);
 const unhint=()=>{if(!over)return;over=null;if(tip.matches(':popover-open'))tip.hidePopover()};
 function seat(){
  const a=spot||over.getBoundingClientRect(),w=tip.offsetWidth,h=tip.offsetHeight;
  if(a.bottom<0||a.top>innerHeight){unhint();return}
  tip.style.left=Math.max(8,Math.min(a.left+a.width/2-w/2,innerWidth-w-8))+'px';tip.style.top=(a.top>h+14?a.top-h-7:a.bottom+7)+'px'
 }
 function hint(node,lines){
  const show=e=>{
   const [first,...rest]=lines();
   over=node;tip.replaceChildren(el('strong','',first),...rest.map(t=>el('span','',t)));
   if(!tip.matches(':popover-open'))tip.showPopover();
   // Un secteur d’anneau occupe tout le cercle. L’infobulle suit alors le pointeur.
   spot=node instanceof SVGElement&&e.clientX!==undefined?new DOMRect(e.clientX,e.clientY,0,0):null;seat()
  };
  for(const event of ['pointerenter','focus'])node.addEventListener(event,show);
  for(const event of ['pointerleave','blur'])node.addEventListener(event,()=>{if(over===node)unhint()})
 }
 // Un graphique redessiné emporte l’élément survolé sans prévenir.
 document.addEventListener('pointermove',()=>{if(over&&!over.isConnected)unhint()},{passive:true});
 // Au clavier, la page défile pour montrer l’élément qui reçoit le focus. L’infobulle le suit.
 document.addEventListener('scroll',()=>{if(over&&over===document.activeElement)seat();else unhint()},{capture:true,passive:true});
 document.addEventListener('keydown',e=>{if(e.key==='Escape')unhint()});
 window.addEventListener('wxPage',unhint);
 window.wxBulle={open,refresh,close,hint,of:()=>anchor};
 document.head.append(el('style','',`
 #wxBulle{position:fixed;z-index:880;display:flex;flex-direction:column;width:max-content;max-width:min(410px,calc(100vw - 16px));max-height:min(72vh,540px);
  background:var(--wx-raised);color:var(--ink);border:1px solid var(--line);border-radius:13px;box-shadow:var(--wx-popup-shadow);outline:none;font-size:12.5px;line-height:1.5}
 #wxBulle[hidden]{display:none}
 .bu-head{display:flex;align-items:center;gap:10px;padding:10px 10px 4px 15px}
 #wxBulle h2{margin:0 auto 0 0;font-size:14px;line-height:1.35;overflow-wrap:anywhere}
 #wxBulle .bu-head button{padding:3px;min-height:26px;width:26px;flex:none}
 .bu-body{display:grid;gap:9px;padding:0 15px 13px;overflow:auto;min-width:0}
 .bu-body>*{margin:0;min-width:0;overflow-wrap:anywhere}
 .bu-list{display:grid;grid-template-columns:auto minmax(0,1fr);gap:4px 14px}
 .bu-list dt{color:var(--secondary);font-size:12px;font-weight:500;letter-spacing:0;text-transform:none}
 .bu-list dd{margin:0;min-width:0;overflow-wrap:anywhere;font-variant-numeric:tabular-nums}
 .bu-tools{display:flex;flex-wrap:wrap;gap:6px}
 .bu-tools button{min-height:30px;padding:5px 10px;font-size:12.5px}
 #wxBulle button:focus-visible{outline:2px solid var(--wx-accent);outline-offset:1px}
 .bu-tip{pointer-events:none;font-variant-numeric:tabular-nums}.bu-tip:popover-open{display:grid;gap:1px}.bu-tip strong{font-weight:650;overflow-wrap:anywhere}.bu-tip span{color:var(--secondary)}
 @media screen and (prefers-reduced-motion:no-preference){#wxBulle:not([hidden]){animation:wx-detail .14s var(--wx-ease)}}
 @media print{#wxBulle{display:none!important}}
 `))
})();
