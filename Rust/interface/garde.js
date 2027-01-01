;(()=>{
 'use strict';
 // Lecture seule et écran masqué. Rust refuse les écritures et annule lui-même
 // les demandes en attente. La page montre l’état et évite les clics inutiles.
 // Les essais comparent cette liste à celle de src/garde.rs, dans les deux sens.
 const refused=/*refus*/{"actions":["Move","Rename","Restart","StartService","RestartService","ChangeService","SessionMessage","CloseSession","PlanRestart","CancelRestart","RefreshPolicies","SeriesRestart","Share","OpenCache","OpenLogs","CreateHours","BuildWapt","SignWapt","UploadWapt","ApplyMenu","RestoreMenu","SaveAccount","DeleteAccount","RemoteDesktop","PurgeCache"],"Admin":["SetupTLS","WadsSave","CampaignPrepare","Deploy","DeployConfirm","PermissionsPreview","PermissionsApply","ImagingPrepare","ImagingConfirm","SendsPurge","SendsPurgeConfirm","wake","wuaScan","removeHost","cancelTask","CampaignDecide","CampaignRetry"],"Studio":{"Annuaire":["accountEnable","accountUnlock","groupAdd","groupRemove","userMove","groupMove","accountHarden","accountEnforceExpiry","directoryEdit","accountDisable","accountExpiry","accountForceChange","ouCreate","ouDelete","leafDelete","groupCreate","groupDelete","passwordChange","passwordReset","prepareUserMove","prepareGroupMove","prepareAccountHarden","prepareAccountEnforceExpiry","prepareDirectoryEdit","prepareAccountDisable","prepareAccountExpiry","prepareAccountForceChange","prepareOuCreate","prepareOuDelete","prepareGroupCreate","prepareGroupDelete","groupLookup","manageRelation","undoRecord","adPrepareDraft","adDraftNext","adRetireDisable","adRetireUndo","adRetireLeaf","adPlanEnable","adPlanUnlock","adPlanExpiry","adPlanDisable","adPlanForceChange","adReviewNext","adResumeSeries","adCheckpointStart","adCheckpointRecall","adLinkQueue","adLinkReview","recycleRestore","prepareRecycleRestore","accountCreate","prepareAccountCreate","arrivalField","arrivalGroups","departureDisable","departureGroups","alignPrepare"],"Pack":["applyPortable","applyMaster"],"Entreprise":["confirm"],"Lieux":["applyPlaces"],"Operations":["journalKeep","journalErase","journalApply"]}}/*refus*/;
 const REFUSAL='Lecture seule activée. Rien n’a été envoyé.';
 const WHY='Lecture seule activée. Désactivez-la en haut de l’écran pour préparer ou envoyer une modification.';
 // Le même texte que Rust, qui refuse ces demandes tant que le parc n’est pas relu.
 const STALE='Relevé périmé. Relisez le parc avant d’agir.';
 const root=document.documentElement,can=key=>window.wxFeatures?.can(key)!==false;
 icons.unlock='M6 10H18Q20 10 20 12V19Q20 21 18 21H6Q4 21 4 19V12Q4 10 6 10ZM7 10V7A5 5 0 0 1 16.6 5M12 14V17';
 icons.masked='M4 4L20 20M10 5.2A9 9 0 0 1 12 5C17 5 20.5 9 22 12A17 17 0 0 1 19 15.8M6.2 6.9A16 16 0 0 0 2 12C3.5 15 7 19 12 19A9 9 0 0 0 17 17.4M9.9 9.9A3 3 0 0 0 14.1 14.1';

 // Lecture seule.
 let readOnly=false;
 function writes(action,params={}){
  if(action==='Admin')return refused.Admin.includes(params.op);
  if(action==='Studio')return !!refused.Studio[params.module]?.includes(params.form?.op);
  // Affecter un compte à un usage ou au prochain lancement change le carnet.
  if(action==='UseAccount')return params.scope!==undefined||!!params.makeDefault;
  return refused.actions.includes(action)
 }
 function allow(action,params){
  if(!readOnly||!writes(action,params))return true;
  notice(REFUSAL,'warn');return false
 }
 // Commandes dont le seul effet est une écriture, ou qui n’ont pas d’autre suite.
 // Les premières partent du relevé WAPT.
 const fleet=['#restart','#move','#peMove','#rename','#repairRestart','[data-job="StartService"]','[data-job="RestartService"]',
  '#deploy-prepare','#deploy-send','#cart-prepare','#wads-save','#imaging-schedule','#imaging-cancel','#imaging-submit','#perm-preview','#perm-apply'];
 const controls=[
  // Tout bouton dont le seul effet est un envoi porte cet attribut.
  '[data-write]',...fleet,'#openLogs','#hrsCreate','#hrsSign','#tlsSave','#applyMenu','#restoreMenu',
  ...['Share','OpenCache'].map(job=>'[data-job="'+job+'"]'),
  ...['build','sign','upload'].map(key=>'[data-package-action="'+key+'"]'),
  '#addProfile','#profiles .profile .divider>button:first-child','#profiles .profile button.red','[id^="accessApply-"]','#accessDefault','#accessRemember',
  ...Object.entries(refused.Studio).flatMap(([module,ops])=>ops.map(op=>'#'+module+' [data-op="'+op+'"]'))
 ].join();
 // Préparer d’après un relevé périmé mènerait au même refus, plus tard.
 const steps=/*preparations*/["prepareHost","addHost","preview","appendPreview","plan","series","correct"]/*preparations*/;
 const before=[...fleet,'#waveBuild','#waveUrgent','#cart-simulate','#cart-read','#wads-prepare','#repairDetach','#repairRestore',
  ...steps.map(op=>'#Interventions [data-op="'+op+'"]')].join();
 // L’attribut disabled appartient aux écrans, qui le recalculent sans cesse.
 const titles=new Map();
 let stale=false;
 function paint(){
  const wanted=new Map();
  if(stale)for(const n of document.querySelectorAll(before))wanted.set(n,STALE);
  if(readOnly)for(const n of document.querySelectorAll(controls))wanted.set(n,WHY);
  for(const [n,title] of titles)if(!wanted.has(n)){
   if([WHY,STALE].includes(n.title))if(title===null)n.removeAttribute('title');else n.title=title;
   n.removeAttribute('aria-disabled');delete n.dataset.garde;titles.delete(n)
  }
  for(const [n,why] of wanted){
   if(!titles.has(n)){titles.set(n,n.getAttribute('title'));n.setAttribute('aria-disabled','true')}
   if(n.title!==why)n.title=why;
   n.dataset.garde=why===STALE?'stale':''
  }
 }
 let planned=0;
 const watch=new MutationObserver(()=>{planned||=requestAnimationFrame(()=>{planned=0;paint()})});
 function follow(){
  if(readOnly||stale)watch.observe(document.body,{childList:true,subtree:true});else watch.disconnect();
  paint()
 }
 window.addEventListener('wxStale',()=>{stale=true;follow()});
 for(const event of ['wxData','wxClear'])window.addEventListener(event,()=>{if(stale){stale=false;follow()}});
 window.addEventListener('click',e=>{
  const b=e.target.closest?.('[data-garde]');
  if(!b)return;
  e.preventDefault();e.stopImmediatePropagation();notice(b.dataset.garde?STALE:REFUSAL,'warn')
 },true);

 const toggle=button('Lecture seule','unlock','',()=>{if(!locked())change()});
 toggle.id='wxReadOnly';toggle.type='button';toggle.setAttribute('aria-label','Lecture seule');
 const bar=el('div'),text=el('span','fill'),warning=el('span'),quit=button('Désactiver','unlock','link',()=>{if(!locked())change()});
 bar.id='wxReadOnlyBar';bar.setAttribute('role','note');bar.append(icon('lock'),text,quit);
 text.append('Lecture seule activée. ',el('span','wide','Vous pouvez tout consulter, aucune modification ne part. '),warning);
 function change(){
  if(readOnly){
   confirmBox('Désactiver la lecture seule ?','Les modifications redeviennent possibles dans cette fenêtre. Chaque envoi garde sa confirmation.',
    'Désactiver',()=>send('ReadOnly',{on:false}),false);
   return
  }
  if(!can('readOnly'))return wxFeatures.deny();
  send('ReadOnly',{on:true})
 }
 function setReadOnly(on){
  toggle.setAttribute('aria-pressed',String(on));toggle.firstChild.replaceWith(icon(on?'lock':'unlock'));
  toggle.title=on?'Lecture seule activée. Cliquez pour la désactiver.':'Activer la lecture seule. Aucune modification ne partira de cette fenêtre.';
  if(on===readOnly)return;
  readOnly=on;
  if(on)$('main').before(bar);else bar.remove();
  follow();window.dispatchEvent(new CustomEvent('wxReadOnly',{detail:on}))
 }

 // Écran masqué. Ce rideau n’est pas un verrou, ce rôle reste à Windows.
 // Les valeurs relues, saisies ou préparées partent. Les lectures restent.
 // Le geste fait au moment où l’écran se couvre ne le découvre pas.
 const GRACE=500;
 let masked=false,since=0,running=false,cancelled=false,held='',clicked=false;
 const cover=el('dialog'),state=el('p'),back=button('Reprendre','play','gradient');
 cover.id='wxMask';cover.setAttribute('aria-labelledby','wxMaskTitle');cover.setAttribute('aria-describedby','wxMaskText');
 {
  const title=el('h2','','Écran masqué'),info=el('p','','Cliquez ou appuyez sur une touche pour reprendre.');
  title.id='wxMaskTitle';info.id='wxMaskText';state.id='wxMaskState';state.setAttribute('role','status');
  const box=el('div'),badge=el('span','icon-box');badge.append(icon('masked'));
  box.append(badge,title,info,state,back,el('small','','Ce n’est pas un verrou. En quittant votre poste, verrouillez la session avec Windows + L.'));
  cover.append(box);document.body.append(cover)
 }
 // La composition en cours et le suivi des paquets restent derrière le rideau.
 // Les fermer perdrait un travail non enregistré ou couperait une lecture suivie.
 const kept='#wxPresentation,#trackDialog',questions='#confirmDialog,#deploy-confirm,#perm-confirm,#imaging-confirm';
 function dismiss(dialog){
  if(dialog===cover||dialog.matches(kept))return;
  if(dialog.matches(questions))cancelled=true;
  // L’annulation de la fenêtre efface sa saisie et rend la main au serveur.
  // Celle qui attend une réponse la refuse et montrera le résultat au retour.
  const refused=!dialog.dispatchEvent(new Event('cancel',{cancelable:true}));
  if(dialog.open&&!(refused&&running))dialog.close()
 }
 // Une réponse attendue peut ouvrir une question que personne ne lirait.
 const intruders=new MutationObserver(list=>{for(const {target} of list)if(target.matches('dialog[open]'))dismiss(target)});
 const progress=new MutationObserver(()=>{
  if(!running||locked())return;
  running=false;state.textContent='L’opération est terminée. Son résultat vous attend.'
 });
 const unread=()=>{for(const n of all('#Annuaire .ad-read-result'))n.remove()};
 function wipe(){unread();resetLaps();lapsReceipts([]);resetName();resetOU()}
 function forget(){
  // Le refus part avant le masquage. Rust rend la main comme pour un clic sur Annuler.
  if(decision)resolveDecision(false);
  // Les menus se referment comme après un clic à côté.
  document.dispatchEvent(new PointerEvent('pointerdown'));
  for(const dialog of all('dialog[open]'))dismiss(dialog);
  for(const n of all('input[type=password]'))n.value='';
  wipe();getSelection()?.removeAllRanges()
 }
 function mask(e){
  if(masked||!can('mask'))return;
  masked=true;cancelled=false;clicked=e?.detail>0;held='';clearTimeout(timer);
  running=locked()&&!decision;
  state.textContent=running?'Une opération est en cours. Elle continue.':'';
  try{forget()}
  finally{
   root.classList.add('wx-masked');cover.showModal();back.focus({preventScroll:true});
   intruders.observe(document.body,{subtree:true,attributes:true,attributeFilter:['open']});
   progress.observe($('main'),{attributes:true,attributeFilter:['aria-busy']});
   window.dispatchEvent(new Event('wxMask'));since=performance.now();
   // Hors de la file des commandes. L’écran se couvre même si WAPTEXT ne répond plus.
   try{bridge?.postMessage({action:'Mask'})}catch{/* La page a déjà effacé ce qu’elle montrait. */}
  }
 }
 function resume(){
  if(!masked)return;
  masked=false;last=Date.now();
  intruders.disconnect();progress.disconnect();
  // Une lecture d’annuaire a pu finir derrière le rideau. Sa valeur ne s’affiche pas au retour.
  unread();root.classList.remove('wx-masked');cover.close();arm();
  window.dispatchEvent(new Event('wxUnmask'));
  if(cancelled&&!locked())dropped('Le masquage a annulé la demande en attente.')
 }
 // L’écran relu se termine par « Prêt. ». L’explication passe après.
 function dropped(cause){
  if(locked()||window.wxReads.busy('annuaire')){setTimeout(()=>dropped(cause),100);return}
  cancelled=false;notice(cause+' Rien n’a été envoyé. Refaites l’aperçu.','warn')
 }
 // Rust donne les écrans dont l’aperçu vient d’être annulé. Celui qui est ouvert
 // se relit tout de suite, les autres à leur prochaine ouverture.
 function redraw(list){
  const id=page;
  if(!Array.isArray(list)||!list.includes(id))return;
  cancelled=true;
  (function next(){if(page!==id)return;if(locked())setTimeout(next,200);else studioView.enter()})()
 }
 function result(action,response){
  const data=response.data||{};
  // La réponse suit la dernière lecture. Un secret arrivé entre-temps part aussi.
  if(action==='Mask'){
   wipe();redraw(data.refresh);
   // L’aperçu se préparait encore quand la protection a été demandée. L’écran est déjà revenu.
   if(cancelled&&!masked)setTimeout(()=>dropped('La protection de la fenêtre a annulé l’aperçu en préparation.'));
   return
  }
  if(!response.ok||typeof data.on!=='boolean'){notice(response.error||'Changement non confirmé. La lecture seule n’a pas changé.','error');return}
  // Un choix non enregistré ne vaut que pour cette fenêtre. Le dire tant qu’il dure.
  warning.textContent=str(data.warning);setReadOnly(data.on);
  if(data.on){resetName();resetOU();redraw(data.refresh)}
  notice(data.warning||(data.on?'Lecture seule activée. Les lectures restent possibles.':'Lecture seule désactivée. Chaque envoi garde sa confirmation.'),data.warning?'warn':'ok');
  // L’en-tête était inerte le temps de la réponse et a perdu le clavier.
  queueMicrotask(()=>{if(document.activeElement===document.body)toggle.focus({preventScroll:true})})
 }

 // Inactivité. Le minuteur se recale sur l’horloge, car la veille l’arrête.
 let delay=0,last=Date.now(),timer;
 function idle(){
  // Une projection reste affichée pendant qu’on parle, sans clic ni frappe.
  if(Date.now()<last||document.fullscreenElement)last=Date.now();
  return Date.now()-last>=delay
 }
 function arm(){
  clearTimeout(timer);
  if(!delay||masked||!can('mask'))return;
  timer=setTimeout(()=>{if(idle())mask();else arm()},Math.max(250,Math.min(delay,delay-(Date.now()-last))))
 }
 // Vrai si ce geste arrive après le délai, avant le minuteur. Il couvre alors
 // l’écran au lieu d’agir, par exemple au retour de veille.
 function late(){
  if(!delay||masked)return false;
  if(idle()&&can('mask')){mask();return true}
  last=Date.now();return false
 }
 function setDelay(minutes){
  if(![5,10,15,30].includes(minutes))minutes=0;
  choice.value=String(minutes);delay=minutes*60000;last=Date.now();arm()
 }
 const stop=e=>{e.preventDefault();e.stopImmediatePropagation()};
 // Seule, une touche d’état ne reprend rien. Alt + F4 et Windows + L restent à Windows.
 const passive=new Set(['Shift','Control','Alt','AltGraph','Meta','CapsLock','NumLock','ScrollLock']);
 // Un clic déclenché par une réponse n’est pas un geste. Il n’ouvre pas le rideau.
 window.addEventListener('keydown',e=>{
  if(!e.isTrusted)return;
  if(masked){
   if(e.altKey||e.metaKey||passive.has(e.key))return;
   stop(e);
   if(!e.repeat&&performance.now()-since>GRACE){resume();held=e.code}
   return
  }
  // La touche qui reprend, gardée enfoncée, n’actionne pas la commande retrouvée.
  if(held&&e.repeat&&e.code===held)return stop(e);
  held='';
  if(late())return stop(e);
  if(e.ctrlKey&&e.shiftKey&&!e.altKey&&!e.metaKey&&!e.isComposing&&e.key?.toLowerCase()==='m'&&can('mask')){stop(e);if(!e.repeat)mask()}
 },true);
 for(const type of ['mousedown','click','dblclick'])window.addEventListener(type,e=>{
  if(!e.isTrusted)return;
  // La suite d’un double clic, même lent, n’agit pas de l’autre côté du rideau.
  if(e.detail<2)clicked=false;
  if(masked||clicked)stop(e);
  if(masked&&!clicked&&type==='click'&&performance.now()-since>GRACE){resume();clicked=true}
 },true);
 window.addEventListener('pointerdown',e=>{if(late())stop(e)},true);
 let x=NaN,y=NaN;
 for(const type of ['pointermove','wheel'])window.addEventListener(type,e=>{
  // Chromium rejoue le survol quand l’écran change sous une souris immobile.
  if(type==='pointermove'&&e.screenX===x&&e.screenY===y)return;
  x=e.screenX;y=e.screenY;late()
 },{capture:true,passive:true});
 document.addEventListener('fullscreenchange',()=>{last=Date.now()});
 cover.addEventListener('cancel',e=>{e.preventDefault();resume()});

 // La barre d’état reste active pendant une opération, contrairement à l’en-tête.
 const maskButton=button('Masquer','masked','link',mask);
 maskButton.id='wxMaskButton';maskButton.type='button';maskButton.setAttribute('aria-label','Masquer l’écran');
 maskButton.title='Masquer l’écran (Ctrl Maj M)';maskButton.setAttribute('aria-keyshortcuts','Control+Shift+M');
 $('footer').append(maskButton);$('wxTheme').before(toggle);

 const card=el('div','card'),choice=el('select'),field=el('label','field'),about=el('div','fill');
 card.id='wxMaskCard';choice.id='wxMaskDelay';
 for(const n of [0,5,10,15,30])choice.add(new Option(n?n+' minutes':'Désactivé',String(n)));
 choice.onchange=()=>{setDelay(Number(choice.value));window.wxSaveStyle({mask:Number(choice.value)})};
 field.append(el('span','','Délai'),choice);
 about.append(el('h2','','Masquage après inactivité'),el('small','','Sans clic ni frappe, WAPTEXT couvre l’écran, efface les secrets affichés et annule la confirmation en attente. Un envoi déjà parti continue. Ce n’est pas un verrou, Windows garde ce rôle.'));
 card.append(icon('masked'),about,field);$('wxFeatures').after(card);

 window.addEventListener('wxPrefs',({detail})=>{
  if(typeof detail?.readOnly==='boolean')setReadOnly(detail.readOnly);
  if(Object.hasOwn(detail||{},'mask'))setDelay(detail.mask)
 });
 window.addEventListener('wxFeaturesChanged',arm);
 setReadOnly(false);
 window.wxGarde=Object.freeze({allow,writes,result,mask,masked:()=>masked,readOnly:()=>readOnly,
  suivreFenetre:w=>{
   for(const type of ['pointerdown','keydown','wheel'])w.addEventListener(type,e=>{
    if(!e.isTrusted)return;
    if(masked||late())return stop(e);
    if(type==='keydown'&&e.ctrlKey&&e.shiftKey&&!e.altKey&&!e.metaKey&&!e.isComposing&&e.key?.toLowerCase()==='m'&&can('mask')){stop(e);if(!e.repeat)mask()}
   },true)
  }
 });
 document.head.append(el('style','',`
 body>header #wxReadOnly{border:1px solid var(--line);background:var(--surface);color:var(--secondary);border-radius:11px;height:36px;min-width:36px;padding:0 10px;flex:none;white-space:nowrap}
 body>header #wxReadOnly svg{width:18px;height:18px}
 body>header #wxReadOnly:hover{background:var(--wx-hover);color:var(--wx-accent);border-color:var(--wx-accent)}
 body>header #wxReadOnly[aria-pressed=true]{background:var(--wx-amber,#fff4d9);color:var(--wx-warn);border-color:currentColor}
 #wxReadOnlyBar{display:flex;align-items:center;gap:9px;min-width:0;padding:4px var(--pad);background:var(--wx-amber,#fff4d9);color:var(--wx-warn);border-bottom:1px solid color-mix(in srgb,currentColor 28%,transparent);font-size:13px;font-weight:550}
 #wxReadOnlyBar svg{width:16px;height:16px}
 #wxReadOnlyBar button{color:inherit;min-height:28px;padding:3px 9px;font-size:13px;text-decoration:underline;text-underline-offset:3px}
 #wxReadOnlyBar button:hover{background:color-mix(in srgb,currentColor 12%,transparent);color:inherit}
 #wxReadOnlyBar:has(~main[aria-busy=true]) button{opacity:.5;pointer-events:none}
 body:has(>#wxReadOnlyBar){grid-template-rows:auto auto minmax(0,1fr) auto}
 [data-garde]{opacity:.5;cursor:not-allowed}
 #footer #wxMaskButton{flex:none;min-height:26px;padding:2px 9px;font-size:12px;color:var(--secondary)}
 #footer #wxMaskButton:hover{color:var(--wx-accent);background:var(--wx-hover)}
 #footer #wxMaskButton svg{animation:none;color:inherit}
 #wxMaskCard{display:flex;flex-flow:row wrap;align-items:center;gap:10px;padding:13px 17px}
 #wxMaskCard>svg{width:18px;height:18px;flex:none;align-self:flex-start;color:var(--wx-accent)}
 #wxMaskCard .fill{flex:1 1 300px;min-width:0}#wxMaskCard h2{font-size:15px;margin-bottom:4px}#wxMaskCard select{width:auto;min-width:150px}
 :root.wx-masked body>:not(#wxMask),:root.wx-masked body>:not(#wxMask) *{visibility:hidden!important}
 #wxMask{position:fixed;inset:0;width:100%;height:100%;max-width:none;max-height:none;margin:0;border:0;border-radius:0;box-shadow:none;background:var(--wx-bg);color:var(--ink);cursor:pointer}
 #wxMask[open]{display:grid;place-items:center;animation:none}
 #wxMask::backdrop,#wxMask[open]::backdrop{background:var(--wx-bg);backdrop-filter:none;animation:none}
 #wxMask>div{display:grid;justify-items:center;gap:13px;text-align:center;padding:24px;max-width:430px}
 #wxMask h2{font-size:22px}#wxMask p:empty{display:none}#wxMask small{line-height:1.6}
 @media(max-width:1330px){body>header #wxReadOnly{width:36px;padding:0}#wxReadOnly span{display:none}}
 @media(max-width:715px){#wxReadOnlyBar .wide{display:none}#wxMaskButton span{display:none}}
 @media(max-width:410px){body>header #wxReadOnly{width:31px;min-width:31px;height:32px;min-height:32px;border-radius:9px}}
 @media(forced-colors:active){#wxReadOnly[aria-pressed=true]{outline:2px solid Highlight;outline-offset:-2px}#wxReadOnlyBar{border-bottom:2px solid Highlight}}
 `))
})();
