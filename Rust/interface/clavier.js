;(()=>{
 'use strict';
 // Tout au clavier : passer le menu, retrouver le curseur après une fenêtre, entendre les changements
 // de cible et de sélection, lire un tableau avec ses titres.
 const visible=n=>!!n?.isConnected&&!n.disabled&&n.getClientRects().length>0&&!n.closest('[inert]');
 const title=$('title');

 const skip=el('a','','Aller au contenu');
 skip.id='wxSkip';skip.href='#title';
 skip.onclick=e=>{e.preventDefault();title.focus()};
 document.body.prepend(skip);

 // Le navigateur rend le curseur au bouton d’origine, sauf s’il a disparu : menu refermé, vue
 // redessinée, opération en cours. On retrouve alors son remplaçant, ou on revient au titre de l’écran.
 const origins=new WeakMap();
 let heads=0,parked=null;
 // Dans une fenêtre, un bouton grisé le temps de sa lecture reprend le curseur dès qu’il resert, sauf si
 // l’utilisateur l’a déplacé.
 const thaw=new MutationObserver(()=>{if(visible(parked.from)&&document.activeElement===parked.at)parked.from.focus({preventScroll:true})});
 function trace(target,box){
  const data=[...target.attributes].filter(a=>a.name.startsWith('data-')).map(a=>'['+a.name+'="'+CSS.escape(a.value)+'"]');
  const like=target.id?'#'+CSS.escape(target.id):target.localName+(data.length?data.join(''):[...target.classList].map(c=>'.'+CSS.escape(c)).join(''));
  return {target,like,rank:[...box.querySelectorAll(like)].indexOf(target),page}
 }
 document.addEventListener('focusin',({target})=>{
  if(parked&&target!==parked.at){parked=null;thaw.disconnect()}
  if(target.closest('[role=menu]'))return;
  const box=target.closest('dialog')||document;
  origins.set(box,trace(target,box));
  // Une fenêtre sans nom prend celui de son titre avant d’être annoncée.
  if(box===document||box.hasAttribute('aria-label')||box.hasAttribute('aria-labelledby'))return;
  const head=box.querySelector('h1,h2,h3');
  if(head){head.id||='wxHead'+(++heads);box.setAttribute('aria-labelledby',head.id)}
 });
 const front=()=>[...document.querySelectorAll('dialog[open]')].at(-1)||document;
 const lost=()=>{const at=document.activeElement;return !at||at===document.body||!visible(at)};
 let returning=false;
 function giveBack(){
  returning=false;
  const box=front(),from=origins.get(box);
  // L’écran reste figé jusqu’à la réponse, et un bouton figé perd le curseur. Il redevient accessible ensuite.
  if(locked()&&box===document){returning=true;setTimeout(giveBack,120);return}
  if(!lost())return;
  const held=from?.target;let at=held;
  if(!visible(at)&&from?.page===page)at=[...box.querySelectorAll(from.like)][from.rank];
  if(!visible(at))at=box===document?title:[...box.querySelectorAll('button')].find(visible);
  at?.focus({preventScroll:at===title});
  if(at&&at!==held&&held?.disabled&&box!==document&&box.contains(held)){parked={from:held,at};thaw.observe(held,{attributes:true,attributeFilter:['disabled']})}
 }
 document.addEventListener('close',e=>{if(e.target.localName==='dialog'&&!returning){returning=true;setTimeout(giveBack)}},true);
 // Dans une fenêtre, un bouton remplacé emporte aussi le curseur, et les touches n’agissent plus.
 // Un clic sur du texte laisse le curseur où l’utilisateur l’a mis.
 for(const type of ['click','keydown'])document.addEventListener(type,()=>setTimeout(()=>{
  const box=front();
  if(box!==document&&!visible(origins.get(box)?.target))giveBack()
 }),true);

 // Une seule annonce par changement, une fois la saisie et les lectures finies.
 const voice=el('div','wx-sr'),news=new Map();
 voice.id='wxSay';voice.setAttribute('role','status');document.body.append(voice);
 let timer=0;
 function tell(){
  if(!news.size||window.wxFeatures?.can('speak')===false){news.clear();return}
  if(locked()||window.wxReads.busy()){timer=setTimeout(tell,400);return}
  const text=[...news.values()].map(f=>f()).filter(Boolean).join('. ');
  news.clear();
  if(text)voice.textContent=text
 }
 function say(topic,text){news.set(topic,text);clearTimeout(timer);timer=setTimeout(tell,500)}
 // Les compteurs à l’écran ne parlent pas : la sélection et le filtre se disent ici, une fois et en bref.
 const size=()=>window.wxPostes?.checked?.()||0,masked=()=>window.wxPostes?.picked?.().masked.length||0;
 let target='',picked='0 0',view=null;
 window.addEventListener('wxTarget',()=>{
  // Celui qui tape le nom l’entend déjà.
  if(document.activeElement===$('target')){target=pc();return}
  if(pc()!==target)say('target',()=>{target=pc();return target?'Poste cible '+target:'Aucun poste cible'})
 });
 window.addEventListener('wxSelection',()=>{
  const now=()=>size()+' '+masked();
  if(now()!==picked)say('lot',()=>{
   const n=size(),out=masked(),same=now()===picked;picked=now();
   return same?'':n?'Sélection, '+wxFormat.plural(n,'poste')+(out?', dont '+wxFormat.number(out)+' hors du filtre':''):'Sélection de postes vide'
  })
 });
 // Un relevé qui arrive change la liste sans que personne ait filtré : il a déjà son message.
 window.wxPostes?.screen.watch(({filter,load,clear})=>{
  const {view:list,rows}=window.wxPostes.screen,n=()=>list().length;
  if(load||clear){view=n();news.delete('view');return}
  if(filter&&n()!==view)say('view',()=>{const same=n()===view;view=n();return same?'':'Vue, '+wxFormat.plural(view,'poste')+' sur '+wxFormat.number(rows().length)})
 });

 // Un tableau rendu par Rust reçoit le nom de sa rubrique et la portée de ses titres. La vue est
 // remplacée en entier : son compteur de sélection passe donc par l’annonce commune.
 let accounts='';
 function rendered(root){
  const now=root.querySelector('.ad-selection strong[role=status]')?.textContent||'';
  if(now!==accounts){
   // La première liste arrive avec une sélection vide : rien n’a changé pour l’utilisateur.
   if(accounts?now:now&&!now.startsWith('0 '))say('accounts',()=>accounts&&'Annuaire, '+accounts.replace(' / ',' sur '));
   accounts=now
  }
  for(const table of root.querySelectorAll('table')){
   for(const th of table.querySelectorAll('th:not([scope])'))th.scope=th.closest('thead')?'col':'row';
   // Une étiquette, pas une légende masquée : le titre de la rubrique se copierait deux fois.
   if(!table.caption&&!table.hasAttribute('aria-label')&&!table.hasAttribute('aria-labelledby'))table.setAttribute('aria-label',heading(table,root))
  }
 }
 // Le titre le plus proche avant le tableau, sans remonter hors de sa carte.
 function heading(table,root){
  for(let n=table;n&&n!==root;n=n.parentElement){
   for(let p=n.previousElementSibling;p;p=p.previousElementSibling){
    const found=p.matches('h1,h2,h3,h4,summary')?p:[...p.querySelectorAll('h2,h3,h4,summary')].at(-1);
    if(found?.textContent.trim())return found.textContent.trim()
   }
  }
  return title.textContent
 }
 // Les grands tableaux de la page portent leur nom en légende masquée.
 for(const table of document.querySelectorAll('table[aria-label]'))if(!table.caption){
  table.createCaption().append(el('span','wx-sr',table.getAttribute('aria-label')));table.removeAttribute('aria-label')
 }
 window.wxClavier=Object.freeze({rendered});
 document.head.append(el('style','',`
 #wxSkip{position:fixed;z-index:30000;top:8px;left:8px;padding:9px 15px;border-radius:9px;background:var(--wx-raised);color:var(--ink);border:2px solid var(--wx-accent);box-shadow:var(--wx-popup-shadow);font-weight:600;font-size:13px;text-decoration:none;transform:translateY(-250%)}
 #wxSkip:focus{transform:none;outline:none}
 caption{position:relative;padding:0;text-align:left;user-select:none}
 `))
})();
