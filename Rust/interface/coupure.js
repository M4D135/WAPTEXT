;(()=>{
 'use strict';
 // Coupure du serveur WAPT. Le relevé affiché reste lisible et daté. Une lecture ratée
 // garde sa cause et son heure. Rust refuse les envois, et rien ne repart sans un clic.
 const clean=v=>String(v??'').trim(),num=n=>n.toLocaleString('fr-FR');
 const clock=()=>new Date().toLocaleTimeString('fr-FR',{hour:'2-digit',minute:'2-digit'});
 // Horloge continue : changer l’heure de Windows n’allonge pas l’attente.
 let state=null,since='',end=0,ticker=0;
 const left=()=>Math.max(0,Math.ceil((end-performance.now())/1000));
 // Une session perdue passe par la connexion. Une session ouverte se relit.
 const lost=()=>!!state&&!state.open;
 const shown=new Set();
 function draw(){for(const o of shown)if(o.kept||o.node.isConnected)o.write();else shown.delete(o)}
 // Le serveur a demandé d’attendre. Le compte à rebours rend le bouton, il n’envoie rien.
 function hold(seconds){
  if(!(seconds>0))return;
  end=Math.max(end,performance.now()+seconds*1000);
  ticker||=setInterval(()=>{if(!left()){clearInterval(ticker);ticker=0}draw()},250);
  draw()
 }
 // Un bouton inactif ou redessiné perd le clavier. L’endroit où Relire vient de servir
 // le reprend, tant que le technicien n’est pas allé ailleurs.
 let asked=null;
 const waits=place=>asked===place&&document.activeElement===document.body&&!document.querySelector('dialog[open]');
 document.addEventListener('focusin',()=>{asked=null});
 // Bouton Relire et attente, communs au bandeau et aux lectures ratées d’un écran.
 function retry(place,run,busy=()=>''){
  const b=button('Relire','rotate','outline',()=>{
   if(locked()||b.disabled)return;
   if(lost())$('apiOpen').click();else{asked=place;run()}
  }),wait=el('small','cp-wait');
  b.type='button';wait.setAttribute('role','timer');
  let before=0;
  return {b,wait,write(){
   const n=lost()?0:left(),why=n?'Le serveur WAPT demande d’attendre.':lost()?'':busy();
   b.lastElementChild.textContent=!lost()?'Relire':state.cause==='kept'?'Se connecter':'Se reconnecter';
   b.disabled=!!why;if(why)b.dataset.why=why;else delete b.dataset.why;
   wait.textContent=n?'Nouvel essai possible dans '+window.wxMessages.span(n)+'.':before&&!lost()?'L’attente est terminée. Vous pouvez relire.':'';
   wait.hidden=!wait.textContent;before||=n;
   if(!why&&waits(place))b.focus({preventScroll:true})
  }}
 }
 const diagnostic=()=>button('Ouvrir le diagnostic','logs','link',()=>window.wxSource?.diagnostic());

 // Dernier échec d’un écran : ce qui manque, à quelle heure, puis deux gestes.
 function failure(holder,text,again){
  const node=el('div','cp-failure'),actions=el('div','actions'),redo=retry(holder,again);
  actions.append(redo.b,redo.wait,diagnostic());
  node.append(el('p','',clean(text)),el('small','','Échec à '+clock()+'. Aucun nouvel essai automatique.'),actions);
  holder.replaceChildren(node);shown.add({node,write:redo.write});redo.write()
 }

 // Bandeau commun à tous les écrans.
 const bar=el('div'),text=el('p','fill'),title=el('strong'),what=el('span'),cause=el('span'),auto=el('span');
 bar.id='wxCoupure';bar.setAttribute('role','region');bar.setAttribute('aria-label','État du relevé');
 text.setAttribute('role','status');
 const again=retry(bar,()=>window.wxSource.hosts(()=>{},true),()=>window.wxReads.list().some(r=>r.op==='hosts')?'La relecture est en cours.':'');
 const quit=button('Fermer le relevé','close','link',()=>{if(!locked())send('ApiLogout',{forget:false},{closing:true})});
 quit.title='Vider l’écran. Rien ne change sur le serveur.';
 const gestures=el('div','actions');gestures.append(again.wait,again.b,diagnostic(),quit);
 text.append(title,' ',what,' ',cause,' ',auto);bar.append(icon('alert'),text,gestures);
 function write(){
  if(!state)return;
  const hosts=window.wxSource.current()?.hosts,n=Array.isArray(hosts)?hosts.length:0;
  const kept=state.cause==='kept',on=window.wxFormat.date(state.stamp,{relative:false})+', '+num(n)+(n>1?' postes':' poste');
  // Le décompte passe ici quatre fois par seconde. Un texte réécrit serait relu à voix haute.
  for(const [n,said] of [[title,kept?'Relevé du '+on+'. Consultation seule.':'Relevé périmé.'],
   [what,kept?'Les modifications attendent une connexion.':'Lu le '+on+'. Les modifications attendent une relecture.'],
   [cause,kept?'':state.reason+' Constaté à '+since+'.'],
   [auto,$('autoRefresh').value==='0'?'':'L’actualisation automatique attend aussi.']]
  )if(n.textContent!==said||n.hidden===!!said){n.textContent=said;n.hidden=!said}
  quit.hidden=state.open;bar.dataset.kept=String(kept);again.write()
 }
 shown.add({kept:true,write});
 window.addEventListener('wxStale',({detail})=>{
  state={...detail,stamp:clean(detail.stamp),reason:clean(detail.reason),open:detail.open===true};since=clock();
  if(!bar.isConnected)$('main').before(bar);
  hold(detail.retryAfter);draw()
 });
 // Une limite éventuelle du relevé suivant arrive après lui.
 for(const event of ['wxData','wxClear'])window.addEventListener(event,()=>{
  const held=bar.contains(document.activeElement)||waits(bar);
  state=null;end=0;bar.remove();draw();
  // La page reste inerte jusqu’à la fin de la réponse.
  if(held)queueMicrotask(()=>{if(document.activeElement===document.body)$('title').focus({preventScroll:true})})
 });
 window.addEventListener('wxReads',write);
 $('autoRefresh').addEventListener('change',write);
 window.wxCoupure={hold,failure,lost,stale:()=>!!state};

 document.head.append(el('style','',`
 #wxCoupure{display:flex;flex-wrap:wrap;align-items:center;gap:4px 10px;min-width:0;padding:6px var(--pad);background:var(--wx-amber,#fff4d9);color:var(--wx-warn);
  border-bottom:1px solid color-mix(in srgb,currentColor 28%,transparent);font-size:13px}
 #wxCoupure>svg{width:16px;height:16px;flex:none}
 #wxCoupure p{flex:1 1 380px;min-width:0;font-size:13px;line-height:1.5;color:inherit;overflow-wrap:anywhere}
 #wxCoupure .actions{gap:4px 8px;align-items:center;flex-wrap:wrap}
 #wxCoupure button{min-height:28px;padding:3px 10px;font-size:13px}
 #wxCoupure button.link{color:inherit;text-decoration:underline;text-underline-offset:3px}
 #wxCoupure button.link:hover{background:color-mix(in srgb,currentColor 12%,transparent);color:inherit}
 #wxCoupure[data-kept=true]{background:var(--wx-soft);color:var(--ink)}
 .cp-wait{font-variant-numeric:tabular-nums;color:inherit}
 .cp-failure{display:grid;gap:5px;min-width:0;font-size:13px;overflow-wrap:anywhere}
 .cp-failure p{font-size:13px;color:inherit;white-space:pre-line}
 .cp-failure small{color:inherit}
 .cp-failure .actions{gap:6px 10px;align-items:center}
 .cp-failure button{min-height:29px;padding:4px 10px;font-size:12.5px}
 body:has(>#wxCoupure){grid-template-rows:auto auto minmax(0,1fr) auto}
 body:has(>#wxReadOnlyBar):has(>#wxCoupure){grid-template-rows:auto auto auto minmax(0,1fr) auto}
 #wxCoupure:has(~main[aria-busy=true]) button{opacity:.5;pointer-events:none}
 @media(max-width:715px){#wxCoupure p{flex-basis:100%}#wxCoupure>svg{display:none}}
 @media(forced-colors:active){#wxCoupure{border-bottom:2px solid Highlight}}
 `))
})();
