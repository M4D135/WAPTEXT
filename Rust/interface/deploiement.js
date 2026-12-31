;(()=>{
 'use strict';
 // Déploiement : le bandeau commun aux trois modes, le lot préparé depuis un poste, le passage au
 // Suivi après un envoi et les compteurs du menu. Rien ne part d’ici.
 const band=$('lotsBand'),actions=$('deploiement'),follow=$('Operations'),lot=$('openLots');
 if(!band||!window.wxCampagne||!window.wxPostes||!window.wxPackages)return;
 const can=key=>window.wxFeatures?.can(key)!==false,{number,plural}=window.wxFormat;
 const clean=v=>String(v??'').trim(),arr=v=>Array.isArray(v)?v:[];
 const box=(css,...nodes)=>{const n=el('div',css);n.append(...nodes);return n},id=(name,n)=>{n.id=name;return n};
 const run=(name,text,im,fn,css='outline')=>{const b=id(name,button(text,im,css,()=>{if(!locked())fn()}));b.type='button';return b};
 const called=host=>clean(host.name)||clean(host.fqdn),checked=n=>plural(n,'poste coché','postes cochés');
 document.head.append(el('style','',[
 // Le bandeau reste sous l’en-tête pendant le défilement. Ce qui prend le curseur s’arrête sous lui.
 '#lotsBand{position:sticky;top:calc(0px - var(--d-gap,14px));z-index:20;display:flex;gap:4px;margin:-6px -4px 10px;padding:6px 4px 8px}#lotsBand[data-stuck]{background:linear-gradient(var(--wx-bg) 86%,transparent)}#lotsBand #machineSummary{display:contents}#main:has(#lotsBand:not([hidden])){scroll-padding-top:64px}',
 '#lotsBand button{flex:1 1 0;min-width:0;display:flex;align-items:baseline;justify-content:start;gap:7px;padding:7px 13px;min-height:38px;border:1px solid var(--line);background:var(--surface,#fff);color:var(--ink);border-radius:10px;text-align:left}#lotsBand button:not(:disabled):hover{border-color:var(--wx-accent,var(--blue))}',
 '#lotsBand strong{font-size:18px;line-height:1.2;font-variant-numeric:tabular-nums}#lotsBand span{font-size:12.5px;font-weight:500;color:var(--secondary);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}#lotsBasket strong{color:var(--wx-purple,#6747c7)}',
 '@media(max-width:1010px){#lotsBand button{flex-direction:column;align-items:flex-start;gap:1px;padding:5px 9px}#lotsBand strong{font-size:16px}#lotsBand span{font-size:11.5px;max-width:100%}}@media(max-width:520px){#lotsBand{gap:2px}#lotsBand button{padding-inline:5px}#lotsBand span{font-size:10.5px;letter-spacing:-.2px}}',
 // Le menu : un nombre à droite de Postes, deux nombres nommés sous Déploiement.
 '#nav .nav-count{margin-left:auto;font-size:11px;font-weight:600;color:var(--secondary);font-variant-numeric:tabular-nums;white-space:nowrap}#nav .nav-count[data-named]{display:block;margin:1px 0 0;font-weight:500}#nav [aria-current=page] .nav-count{color:inherit}@media(max-width:1010px){#nav .nav-count{display:none}}',
 // La ligne glissée montre où la poser.
 '#lotsHeld{position:fixed;top:-90px;left:0;padding:7px 12px;border-radius:9px;background:var(--wx-accent,#125ce0);color:var(--wx-ring,#fff);font-size:13px;font-weight:650;white-space:nowrap}body[data-drag=lot] #openLots{outline:2px dashed var(--wx-accent,#125ce0);outline-offset:2px}body[data-drag=lot] #openLots[data-over]{outline-style:solid;background:var(--wx-hover)}',
 '#lotsPick{width:min(640px,calc(100vw - 20px));max-height:calc(100vh - 26px);overflow:auto}#lotsPick .dialog-content{padding:18px 22px;gap:12px}#lotsPick h2{margin:0;font-size:20px;overflow-wrap:anywhere}#lotsPick p{margin:0;font-size:13px;line-height:1.5}#lotsPick .pk-scroll{max-height:min(38vh,340px)}#lotsPickSaid:empty{display:none}#lotsPick .actions{justify-content:flex-end}',
 // Sous 700 pixels, la recherche, la cible, le lot et l’état WAPT restent. Le reste passe dans un panneau.
 '#headExtra{display:contents}body>header #headMore{display:none;flex:none;width:36px;height:36px;min-height:36px;padding:0;border-radius:11px}',
 '@media(max-width:700px){#deploy-outcome .pa-metrics{grid-template-columns:repeat(2,minmax(0,1fr))}body>header{position:relative;z-index:30}body>header #headMore{display:inline-flex}#headExtra{display:none;position:absolute;right:8px;top:calc(100% + 3px);flex-direction:column;gap:6px;width:min(250px,calc(100vw - 16px));padding:8px;background:var(--wx-raised,var(--surface));border:1px solid var(--line);border-radius:13px;box-shadow:var(--wx-popup-shadow)}#headExtra[data-open]{display:flex}',
 'body>header #headExtra>button{width:100%;max-width:none;height:auto;min-height:40px;padding:5px 11px;gap:11px;justify-content:flex-start;font-size:13px;border-radius:9px}body>header #headExtra>button>*,#headExtra #accountBtn>span:not(.avatar){display:block}#headExtra #accountBtn .avatar{display:grid;width:26px;height:26px}}'
 ].join('\n')));

 // Un fond seulement quand du contenu passe dessous.
 const main=$('main');
 main.addEventListener('scroll',()=>band.toggleAttribute('data-stuck',!band.hidden&&band.getBoundingClientRect().top<main.getBoundingClientRect().top+9),{passive:true});

 // --- Le panier suit les cinq compteurs, dans les trois modes.
 const tally=el('strong','','0'),basket=id('lotsBasket',button('Panier','','',()=>{if(!locked())window.wxCampagne.show()}));
 basket.type='button';basket.prepend(tally);band.append(basket);
 function drawBasket(){
  const names=window.wxCampagne.basket(),text=number(names.length);
  if(tally.textContent===text&&basket.title)return;
  tally.textContent=text;basket.title=names.length?plural(names.length,'paquet')+' au panier : '+names.join(', '):'Aucun paquet au panier'
 }
 window.addEventListener('wxBasket',drawBasket);drawBasket();

 // --- Compteurs du menu. Une valeur que rien n’a donnée reste masquée : ce n’est pas un zéro.
 const plain=new Map();
 function mark(view,parts,titles){
  const b=$('nav').querySelector('[data-go="'+view+'"]');if(!b)return;
  const known=parts.filter(([,n])=>Number.isInteger(n)),text=known.map(([word,n])=>(word?word+' ':'')+number(n)).join(' · ');
  let n=b.querySelector('.nav-count');
  if((n?.textContent||'')===text)return;
  if(!text)n.remove();
  else{
   if(!n){n=el('small','nav-count');if(titles){n.dataset.named='';b.querySelector('span').append(n)}else b.append(n)}
   n.textContent=text
  }
  // L’info-bulle et le lecteur d’écran disent aussi le nombre, seul repère quand le menu est réduit à ses icônes.
  if(!plain.has(view))plain.set(view,b.title);
  b.title=[plain.get(view),text].filter(Boolean).join(' · ');b.setAttribute('aria-label',b.title)
 }
 function counts(){
  const on=can('navCounts'),sends=window.wxSends?.state?.(),told=sends&&!sends.unreadable&&!sends.unavailable&&can('sendReceipts');
  mark('Postes',[['',on?window.wxSource.current()?.hosts?.length:null]]);
  mark('Lots',[['Lot',on&&can('Lots')?window.wxPostes.checked():null],['Suivi',on&&told&&can('Operations')?arr(sends.items).length:null]],true)
 }
 for(const event of ['wxSelection','wxSends','wxData','wxClear','wxLogout','wxFeaturesChanged'])window.addEventListener(event,counts);

 // --- Après un envoi : le résultat et ses reçus sont dans le Suivi, avec le message de fin.
 // Suivi coupé dans les réglages : ils restent sous l’action envoyée, comme avant.
 const outcome=$('deploy-outcome'),receipts=$('sends-card'),before=$('deploy-prepare').closest('.card');
 const moves=()=>can('Operations')&&can('followSent');
 function settle(){
  if(can('Operations')){if(receipts.parentNode!==follow)follow.prepend(receipts)}else if(receipts.parentNode!==actions)before.before(receipts);
  if(moves()){if(outcome.parentNode!==follow)follow.prepend(outcome)}else if(outcome.parentNode!==actions){const cart=$('cart');if(cart.parentNode===actions)cart.before(outcome);else actions.append(outcome)}
 }
 window.addEventListener('wxFeaturesChanged',settle);settle();
 window.addEventListener('wxSent',({detail:data})=>{
  if(!data||page!=='deploiement'||!moves())return;
  show('Operations');
  outcome.querySelector('h2')?.focus({preventScroll:true});
  // Le journal lu à l’ouverture finit sur « Prêt. » : le message de fin vient après lui.
  setTimeout(function end(left){
   if(locked()&&left)return void setTimeout(end,60,left-1);
   notice(clean(data.message)||'Envoi terminé. Vérifiez les résultats.',data.failed||data.unknown||data.skipped||data.cancelled?'warn':'ok')
  },0,160)
 });

 // --- Depuis un poste : cocher et ouvrir le lot, au menu, dans Ctrl + K ou en glissant la ligne.
 const listed=host=>!!clean(host?.name)&&!!window.wxSource.current()?.hosts.includes(host);
 function toLot(host){
  if(locked()||!listed(host))return;
  const added=window.wxPostes.recheck([host]);
  show('Lots');
  notice(called(host)+(added?' est coché':' était déjà coché')+' · '+checked(window.wxPostes.checked())+'. Rien n’est envoyé.','ok')
 }
 const KIND='application/x-waptext-poste',held=id('lotsHeld',el('div'));let carried=null;
 held.setAttribute('aria-hidden','true');held.hidden=true;document.body.append(held);
 function release(){carried=null;held.hidden=true;delete document.body.dataset.drag;delete lot.dataset.over}
 function drag(e,host){
  // Un texte choisi dans la ligne se glisse encore comme un texte.
  if(e.target!==e.currentTarget)return;
  if(!able()||locked()||!listed(host)){e.preventDefault();return}
  const inside=window.wxPostes.screen.checked().some(r=>r.host===host);
  carried=host;held.textContent=inside?checked(window.wxPostes.checked()):called(host);held.hidden=false;
  // Aucun texte dans le transfert : lâchée sur un champ, la ligne n’y écrit rien.
  e.dataTransfer.effectAllowed='copy';e.dataTransfer.setData(KIND,'1');e.dataTransfer.setDragImage(held,14,14);
  setTimeout(()=>{if(carried)document.body.dataset.drag='lot'})
 }
 for(const type of ['dragenter','dragover'])lot.addEventListener(type,e=>{if(!carried)return;e.preventDefault();e.dataTransfer.dropEffect='copy';lot.dataset.over=''});
 lot.addEventListener('dragleave',e=>{if(!lot.contains(e.relatedTarget))delete lot.dataset.over});
 lot.addEventListener('drop',e=>{if(!carried)return;e.preventDefault();const host=carried;release();toLot(host)});
 document.addEventListener('dragend',release);
 // Les lignes déjà affichées suivent le réglage tout de suite, sans attendre le prochain relevé.
 const able=()=>can('lotPrepare')&&can('Lots');
 window.addEventListener('wxFeaturesChanged',()=>{for(const tr of document.querySelectorAll('#machineTable tr.cx-host'))tr.draggable=able()});
 window.wxLot=Object.freeze({drag,able});

 // --- Un paquet au panier sans quitter l’écran. Le catalogue n’est lu que s’il manque.
 let known=null,asking=false,aim=null,chosen='';
 const dialog=id('lotsPick',el('dialog')),title=id('lotsPickTitle',el('h2','','Ajouter un paquet au panier')),scope=el('p'),said=id('lotsPickSaid',el('p')),tick=id('lotsPickCheck',el('input')),line=el('label','check'),word=el('span','','Cocher aussi ce poste');
 const list=window.wxPackages.create({id:'lotsPickList',versions:false,onPick:name=>{chosen=name;tell('');state()}});
 const go=run('lotsPickAdd','Ajouter au panier','plus',commit,'gradient'),again=run('lotsPickRead','Lire le catalogue','box',read),halt=run('lotsPickStop','Arrêter','stop',()=>{for(const r of window.wxReads.list())if(r.op==='catalog')window.wxReads.stop(r.rid)});
 tick.type='checkbox';line.append(tick,word);said.setAttribute('role','status');
 dialog.setAttribute('aria-labelledby',title.id);
 dialog.append(box('dialog-content stack',title,scope,line,said,list.root,box('actions',run('','Fermer','',()=>dialog.close(),'link'),halt,again,go)));
 document.body.append(dialog);
 dialog.addEventListener('close',()=>{aim=null;chosen=''});
 function tell(text,kind=''){said.textContent=text;said.className=kind?'note '+kind:''}
 function state(){
  halt.hidden=!asking;again.hidden=asking||!!known;list.root.hidden=!known?.length;
  go.disabled=!chosen;go.dataset.why=known?'Choisissez un paquet dans la liste.':'Le catalogue n’est pas encore lu.'
 }
 function fill(){
  tell(known.length?'':'Le catalogue ne contient aucun paquet.','warning');list.load(known);state();
  if(known.length)list.search.focus()
 }
 function read(){
  asking=true;tell('Lecture du catalogue…');state();
  if(window.wxSource.catalog(()=>{})===false){asking=false;tell('Le catalogue n’a pas été lu. Une autre opération est peut-être en cours.','warning');state()}
 }
 window.addEventListener('wxCatalog',({detail})=>{known=arr(detail?.packages).filter(p=>clean(p?.name));asking=false;if(dialog.open)fill()});
 window.addEventListener('wxQuery',({detail:q})=>{
  if(!asking||q.op!=='catalog'||!['error','cancel'].includes(q.status))return;
  asking=false;if(dialog.open){tell('Catalogue non lu. '+clean(q.error),'warning');state()}
 });
 function pick(host){
  if(locked()||document.querySelector('dialog[open]'))return;
  const n=window.wxPostes.checked()||0,mine=window.wxPostes.screen.checked().some(r=>r.host===host),name=called(host);
  aim=host;chosen='';
  scope.textContent='Le panier s’installe sur les postes cochés. '+(!n?'Aucun poste n’est coché.':mine?(n>1?checked(n)+', dont '+name+'.':name+' est le seul coché.'):checked(n)+', sans '+name+'.');
  // Un lot déjà composé ne gagne pas un poste sans un geste de plus.
  line.hidden=mine;tick.checked=!n;word.textContent='Cocher aussi '+name;
  tell('');state();dialog.showModal();dialog.scrollTop=0;
  if(known)fill();else read()
 }
 function commit(){
  const host=aim,name=chosen,why=window.wxCampagne.add(name);
  if(why){tell(why,'warning');return}
  if(!line.hidden&&tick.checked&&listed(host))window.wxPostes.recheck([host]);
  dialog.close();
  const n=window.wxPostes.checked()||0;
  notice(name+' au panier · '+plural(window.wxCampagne.basket().length,'paquet')+', '+(n?checked(n):'aucun poste coché')+'. Rien n’est envoyé.',n?'ok':'warn',{label:'Voir le panier',run:()=>window.wxCampagne.show()})
 }
 // Un nouveau relevé remplace les fiches : le poste visé ne serait plus le bon.
 window.addEventListener('wxData',()=>{release();if(dialog.open){dialog.close();notice('Le relevé du parc a changé. Reprenez depuis la ligne du poste.','warn')}});
 for(const event of ['wxClear','wxLogout'])window.addEventListener(event,()=>{known=null;asking=false;release();list.clear();if(dialog.open)dialog.close()});
 const G={group:'Lot',effect:'edit',shown:listed};
 window.wxGestes.add('host','basket',{...G,title:'Ajouter un paquet au panier…',icon:'box',feature:['Lots','campaign','lotPrepare'],words:['panier'],run:pick,
  reason:()=>window.wxCampagne.open()?'Fermez d’abord la simulation en cours dans Lots et vagues.':''});
 window.wxGestes.add('host','lot',{...G,title:'Cocher et ouvrir Lots et vagues',icon:'list',feature:['Lots','lotPrepare'],words:['lot'],run:toLot});

 // --- Fenêtre étroite : Lecture seule, Thème et Compte derrière un seul bouton.
 const more=$('headMore'),extra=$('headExtra');
 function unfold(on,back=false){
  extra.toggleAttribute('data-open',on);more.setAttribute('aria-expanded',String(on));
  if(on)[...extra.querySelectorAll('button')].find(b=>b.getClientRects().length)?.focus();else if(back)more.focus()
 }
 more.onclick=()=>unfold(!extra.hasAttribute('data-open'));
 extra.addEventListener('keydown',e=>{if(e.key==='Escape'&&extra.hasAttribute('data-open')){e.preventDefault();e.stopPropagation();unfold(false,true)}});
 // Le menu du thème s’ouvre à côté de son bouton : le panneau reste derrière lui.
 extra.addEventListener('click',e=>{if(!e.target.closest('#wxTheme'))unfold(false)});
 document.addEventListener('pointerdown',e=>{if(extra.hasAttribute('data-open')&&![extra,more,$('wxThemeMenu')].some(n=>n?.contains(e.target)))unfold(false)},true);
 window.addEventListener('wxPage',()=>unfold(false));matchMedia('(max-width:700px)').addEventListener('change',()=>unfold(false));
 counts()
})();
