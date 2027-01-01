;(()=>{
 'use strict';
 // Clé BitLocker d’un seul poste. La page ne reçoit jamais la clé : elle connaît son identifiant,
 // l’échéance de la copie et rien d’autre. Rust garde la clé, la copie une fois, puis l’oublie.
 const P=window.wxPanneau,F=window.wxFormat,name=()=>$('target').value.trim();
 let armed=null,timer=0,panel=null,state=null;
 const hour=at=>new Date(at).toLocaleTimeString('fr-FR'),same=(a,b)=>a.toLowerCase()===b.toLowerCase();

 function line(){
  if(!armed)return '';
  const left=Math.max(0,Math.ceil((armed.end-Date.now())/1000));
  return armed.copied?'Clé copiée. Presse-papiers vidé à '+hour(armed.end)+' · '+left+' s':'Clé prête, masquée. Copie possible jusqu’à '+hour(armed.end)+' · '+left+' s'
 }
 function stop(said=''){clearInterval(timer);armed=null;panel?.redraw();if(state)state.textContent=said}
 // Une clé prête s’efface dans Rust aussi. Une copie déjà faite garde ses trente secondes.
 function leave(){const ready=armed&&!armed.copied;stop();if(ready&&!locked())send('ResetLaps')}
 function start(next){
  clearInterval(timer);armed=next;panel.redraw();
  timer=setInterval(()=>{
   if(Date.now()<armed.end){state.textContent=line();return}
   stop(armed.copied?'Presse-papiers vidé s’il contenait encore la clé.':'Délai dépassé. Préparez de nouveau la clé.')
  },1000)
 }
 function ask(action,key,then){
  const host=panel.host;
  if(!host||!same(host,name()))return notice('Relisez les clés de ce poste.','warn');
  return send(action,{target:host,id:key.id},{direct:true,prompt:'BitLocker · '+host+'…',reply(r){
   if(!same(host,name())||!panel.data)return;
   if(!r.ok){stop();notice(r.error||'Lecture non terminée.','error');return}
   then(r.data||{})
  }})
 }
 const prepare=key=>ask('BitLockerKey',key,data=>{
  start({id:key.id,copied:false,end:Date.now()+data.left*1000});
  notice('Clé prête. Elle n’est pas affichée. Une seule copie est possible.','ok')
 });
 const copy=key=>ask('CopyBitLocker',key,data=>{
  start({id:key.id,copied:true,end:Date.now()+data.left*1000});notice(data.message,'ok')
 });
 function act(key){
  const mine=armed?.id===key.id&&!armed.copied;
  const b=button(mine?'Copier la clé':'Préparer la clé',mine?'copy':'key',mine?'':'outline',()=>{if(!locked())(mine?copy:prepare)(key)});
  b.type='button';b.dataset.bitlocker=mine?'copy':'prepare';return b
 }
 panel=P.add({id:'bitlocker',title:'Clé BitLocker',icon:'key',feature:'bitlocker',action:'BitLocker',label:'Lire les clés connues',auto:false,
  words:['bitlocker','récupération','chiffrement','clé'],
  help:'Lit dans l’annuaire les clés de récupération de ce seul poste. La clé reste masquée, se copie une fois en soixante secondes et ne laisse aucun historique.',
  done:data=>data.keys?.length?[F.plural(data.keys.length,'clé connue','clés connues')+' pour ce poste.','ok']:['Aucune clé visible pour ce poste avec ce compte.','warn'],
  draw(data,body){
   if(!data){body.append(el('p','','Rien n’est lu tant que vous ne le demandez pas.'));return}
   const keys=arr(data.keys);
   if(!keys.length){body.append(el('p','','Aucune clé visible avec ce compte. Cela ne prouve pas qu’il n’y en a pas : la lecture des clés BitLocker est un droit à part.'));return}
   state=el('p','stats',line());state.id='blState';state.setAttribute('role','status');
   body.append(P.list({caption:'Clés de récupération de ce poste',rows:keys,columns:[
    {title:'Identifiant affiché par Windows',cell:k=>k.label?el('code','',k.label):''},
    {title:'Enregistrée',cell:k=>k.created?F.dateNode(k.created):''},
    {title:'Clé',cell:()=>'••••••'},{title:'Action',act:true,cell:act}]}),state,
    el('small','',(data.more?'Seules les vingt clés les plus récentes sont listées. ':'')+'Comparez l’identifiant avec les huit premiers caractères demandés au démarrage du poste.'))
  }});
 window.addEventListener('wxTarget',leave);window.addEventListener('wxCredentialsChanged',leave);
 window.addEventListener('wxMask',()=>{clearInterval(timer);armed=null;panel.clear()});
 window.wxBitlocker=Object.freeze({leave})
})();
