;(()=>{
 'use strict';
 // Relevé gardé sur ce PC. Rust le chiffre, le relit et l’efface. La page pose la
 // question, propose de l’ouvrir quand le serveur se tait et montre ce qui reste.
 const {date,bytes,plural}=window.wxFormat;
 const can=()=>window.wxFeatures?.can('keepFleet')!==false;
 const at=stamp=>date(stamp,{relative:false}),hosts=n=>plural(n,'poste');
 const press=(label,image,kind,run)=>{const b=button(label,image,kind,()=>{if(!locked()&&!b.disabled)run()});b.type='button';return b};
 // La page est inerte le temps de la réponse et perd le clavier. Le rendre ensuite.
 const rest=back=>queueMicrotask(()=>{
  const n=document.activeElement;if(n===document.body||n?.closest('[hidden]'))back.focus({preventScroll:true})
 });
 function call(op,params,back,done,failed){
  const after=fn=>value=>{fn?.(value);rest(back)};
  window.wxAdmin.call(op,params,after(done),after(failed))
 }

 // Question posée après un relevé complet, tant que personne n’y a répondu.
 const ask=el('div','card wx-question'),told=el('div','fill'),replies=el('div','actions');
 ask.id='wxGarder';ask.hidden=true;ask.setAttribute('role','region');ask.setAttribute('aria-label','Garder ce relevé');
 told.append(el('strong','','Garder ce relevé sur ce PC ?'),
  el('small','','Vous pourrez le consulter quand le serveur WAPT ne répond pas. Il reste chiffré dans votre profil Windows.'));
 replies.append(press('Garder 7 jours','ok','',()=>keep(7,$('title'))),press('Non merci','','outline',()=>keep(0,$('title'))));
 ask.append(icon('box'),told,replies);
 document.querySelector('main > .content').prepend(ask);
 function close(){
  const held=ask.contains(document.activeElement);
  ask.hidden=true;if(held)rest($('title'))
 }
 function keep(days,back,failed){
  call('LocalKeep',{days},back,d=>{
   close();draw(d);
   const span=plural(days,'jour');
   if(d.warning)notice('Durée enregistrée, mais le relevé affiché n’est pas gardé. '+d.warning,'warn');
   else notice(!days?'Aucun relevé ne sera gardé sur ce PC. Ce choix se change dans Réglages.':
    d.kept?'Relevé gardé '+span+' sur ce PC.':'Le prochain relevé complet sera gardé '+span+'.','ok')
  },failed)
 }
 // Message envoyé par Rust sans demande : l’enregistrement se fait après l’affichage.
 bridge?.addEventListener('message',({data:r})=>{
  if(r?.action!=='Kept')return;
  if(!r.ok)notice('Le relevé n’est pas gardé sur ce PC. '+str(r.error),'warn');
  else if(r.data?.ask&&can()&&window.wxSource.current()&&!window.wxCoupure.stale())ask.hidden=false
 });
 // Un relevé périmé ne se garde pas. Rust repose la question avec le suivant.
 for(const event of ['wxStale','wxClear'])window.addEventListener(event,close);

 // Le serveur n’a pas répondu et Rust a trouvé un relevé pour ce serveur et ce compte.
 // L’offre se retire derrière un relevé affiché et revient quand on le ferme.
 let offer=null;
 function propose(kept,server){
  // Détecter le même serveur ne dit pas s’il répond.
  if(!kept&&server&&server===offer?.server)return;
  offer=kept&&(kept.stamp||kept.error)?kept:null;place()
 }
 for(const event of ['wxData','wxClear'])window.addEventListener(event,place);
 function place(){
  for(const n of all('.kp-offer'))n.remove();
  if(offer&&!window.wxSource.current())for(const holder of [$('apiHelp'),...all('.wx-vide[data-absent]')]){
   const box=el('div','kp-offer');
   box.append(el('p','',offer.stamp?'Un relevé du '+at(offer.stamp)+' est gardé sur ce PC, avec '+hosts(offer.count)+'.':
     'Un relevé est gardé sur ce PC, mais il ne s’ouvre pas. '+str(offer.error)),
    offer.stamp?press('Ouvrir le relevé conservé','inventory','gradient',()=>window.wxSource.reopen(offer)):
     press('Ouvrir les réglages','settings','outline',reveal));
   holder.insertBefore(box,holder.querySelector(':scope>.actions'))
  }
 }

 // Réglages : durée, contenu et effacement. Rien n’est lu avant l’ouverture du volet.
 const panel=el('details','card'),head=el('summary'),brief=el('small'),choice=el('select'),field=el('label','field');
 const list=el('table'),rows=el('tbody'),trouble=el('p','kp-trouble'),empty=el('small','','Rien n’est gardé sur ce PC pour l’instant.');
 let state=null;
 panel.id='wxKept';choice.id='wxKeptDays';trouble.setAttribute('role','status');
 head.append(icon('box'),el('strong','','Données gardées sur ce PC'),brief);
 field.append(el('span','','Garder le dernier relevé complet du parc'),choice);
 {
  const line=el('tr'),top=el('thead');
  for(const name of ['Donnée','Date','Contenu','Taille']){const th=el('th','',name);th.scope='col';line.append(th)}
  list.setAttribute('aria-label','Données gardées sur ce PC');top.append(line);list.append(top,rows)
 }
 const erase=press('Effacer tout ce qui est gardé sur ce PC','trash','outline',()=>{
  const days=state.days;
  confirmBox('Tout effacer de ce PC ?','L’effacement est définitif. Il concerne tous les serveurs et tous les comptes WAPT utilisés avec votre session Windows.',
   'Tout effacer',()=>call('LocalErase',{},head,d=>{
    draw(d);propose();window.wxCampagne?.forgotten();notice(d.erased?plural(d.erased,'fichier effacé','fichiers effacés')+' de ce PC.':'Il n’y avait rien à effacer.','ok')
   },load),true,'',{effects:state.entries.map(e=>'Effacer « '+e.label+' », '+(e.files>1?plural(e.files,'fichier')+', le dernier du ':'')+at(e.written)+'.'),
    untouched:['Le relevé affiché reste à l’écran.','Le serveur WAPT et l’annuaire ne changent pas.',
     ...days?['La durée de '+plural(days,'jour')+' reste choisie. Le prochain relevé complet sera gardé.']:[],
     ...window.wxFeatures.can('resume')?['La prochaine vue ouverte sera de nouveau retenue.']:[]]})
 });
 panel.append(head,el('small','','WAPTEXT chiffre ces données dans votre profil Windows. Elles ne partent ni avec la configuration portable, ni avec un export.'),
  field,trouble,list,empty,erase);
 $('wxMaskCard').after(panel);
 function choose(){
  const days=state?.days,off=!can();
  choice.replaceChildren();
  if(state&&days==null){
   const none=new Option(state.error?'Réglage illisible':'Pas encore choisi','',true,true);none.disabled=true;choice.add(none)
  }
  for(const n of arr(state?.choices))choice.add(new Option(n?plural(n,'jour'):'Ne rien garder',String(n),false,n===days));
  // Coupée, la fonction ne garde plus rien. Effacer reste possible.
  choice.disabled=!state||off;
  if(off)choice.dataset.why='La fonction « Relevé du parc gardé sur ce PC » est désactivée.';else delete choice.dataset.why
 }
 function draw(data){
  state=data;choose();
  const size=data.entries.reduce((n,e)=>n+e.bytes,0);
  brief.textContent=data.entries.length?bytes(size):'Rien n’est gardé';
  trouble.textContent=str(data.error);trouble.hidden=!data.error;
  rows.replaceChildren(...data.entries.map(e=>{
   const line=el('tr'),content=[e.problem||(e.hosts!=null?hosts(e.hosts):''),e.files>1?plural(e.files,'fichier'):''].filter(Boolean).join(' · ');
   line.append(...[e.label,at(e.written),content||'–',bytes(e.bytes)].map(t=>el('td','',t)));
   if(e.problem)line.dataset.problem='';
   return line
  }));
  list.hidden=!data.entries.length;empty.hidden=!!data.entries.length;
  erase.disabled=!data.entries.length;
  if(erase.disabled)erase.dataset.why='Rien n’est gardé sur ce PC.';else delete erase.dataset.why
 }
 // La page Réglages demande d’abord son propre contenu. Prendre sa place le laisserait vide.
 let due=0;
 function load(){
  clearTimeout(due);
  if(page!=='Reglages'||!panel.open)return;
  if(locked()){due=setTimeout(load,150);return}
  call('LocalState',{},head,d=>{draw(d);notice()},reason=>{
   trouble.textContent='Contenu non relu. '+reason;trouble.hidden=false
  })
 }
 function reveal(){
  if($('apiDialog').open)$('apiDialog').close();
  show('Reglages');panel.open=true;panel.scrollIntoView({block:'start'});head.focus({preventScroll:true})
 }
 choice.onchange=()=>keep(Number(choice.value),choice,choose);
 panel.addEventListener('toggle',()=>{if(panel.open)load()});
 window.addEventListener('wxPage',()=>setTimeout(load));
 window.addEventListener('wxFeaturesChanged',()=>{choose();if(!can())close()});
 window.wxConserve={propose};
 choose();
 document.head.append(el('style','',`
 .wx-question:not([hidden]){display:flex;flex-flow:row wrap;align-items:center;gap:10px 14px;padding:12px 17px;margin-bottom:14px}
 body:not([data-page=Parc],[data-page=Postes]) #wxGarder{display:none}
 .wx-question>svg,#wxKept summary svg{width:18px;height:18px;flex:none;color:var(--wx-accent)}
 .wx-question .fill{flex:1 1 320px;min-width:0}.wx-question small{display:block;margin-top:3px;line-height:1.5;overflow-wrap:anywhere}
 .kp-offer{display:grid;gap:9px;justify-items:start;min-width:0}
 .kp-offer p{font-size:12.5px;line-height:1.5;overflow-wrap:anywhere}
 #apiHelp .kp-offer{padding-top:9px;border-top:1px solid var(--line)}
 .wx-vide .kp-offer{justify-items:center;padding:12px 16px;border:1px solid var(--line);border-radius:11px;background:var(--wx-soft);max-width:54ch}
 .wx-vide .kp-offer p{font-size:13px;color:var(--ink)}
 #wxKept{display:block;padding:13px 17px}
 #wxKept summary{display:flex;align-items:center;gap:10px;font-size:15px;cursor:pointer}
 #wxKept summary small{margin-left:auto;font-weight:500}
 #wxKept>:not(summary){margin-top:12px}
 #wxKept>small{display:block;line-height:1.5}
 #wxKept>[hidden]{display:none}
 #wxKept .field{display:flex;flex-wrap:wrap;align-items:center;gap:8px 12px}
 #wxKept select{width:auto;min-width:170px}
 #wxKept table{width:100%;border-collapse:collapse;font-size:13px}
 #wxKept :is(th,td){padding:7px 10px 7px 0;text-align:left;border-bottom:1px solid var(--line);vertical-align:top;overflow-wrap:anywhere}
 #wxKept th{font-size:12px;font-weight:600;color:var(--secondary)}
 #wxKept td{font-variant-numeric:tabular-nums}
 #wxKept :is([data-problem] td:nth-child(3),.kp-trouble){color:var(--wx-warn)}
 `))
})();
