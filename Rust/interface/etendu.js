;(()=>{
 'use strict';
 // Relevé étendu : modèle, numéro de série, processeur, mémoire, disques, démarrage et version de Windows
 // de tout le parc. Une lecture à part, sur demande. Sans elle, ces colonnes restent vides et le disent.
 // Rust l’a déjà rattachée au parc affiché : un autre relevé, un autre compte ou un autre serveur l’efface.
 const format=window.wxFormat,clean=v=>String(v??'').trim(),key=v=>clean(v).toLowerCase();
 const can=()=>window.wxFeatures?.can('extended')!==false;
 let got=null,asking=false,failure='',revision=null;
 const buttons=[];
 const changed=()=>{draw();window.dispatchEvent(new Event('wxExtended'))};
 function clear(){asking=false;failure='';if(got){got=null;changed()}else draw()}
 function take(data){
  const list=data?.extended;asking=false;
  if(!Array.isArray(list?.rows)||data.revision!==window.wxSource.current()?.revision){failure='La réponse ne correspond pas au parc affiché.';draw();return}
  failure='';
  got={at:Date.now(),rows:new Map(list.rows.map(r=>[key(r.uuid),r])),total:window.wxSource.current().hosts.length,
   matched:list.matched,missing:list.missing,warnings:clean(data.warning)};
  changed()
 }
 function ask(){
  if(!window.wxSource.current())return false;
  if(!can())return window.wxFeatures.deny();
  if(asking)return false;
  // Sans session, la fenêtre de connexion s’ouvre et rien n’est parti : seule une lecture envoyée se dit en cours.
  return window.wxSource.extended(take)!==false
 }
 window.addEventListener('wxQuery',({detail:q})=>{
  if(q.op!=='extended')return;
  if(q.status==='running'){asking=true;failure=''}
  else if(q.status!=='ok'){asking=false;failure=clean(q.error)||'Lecture arrêtée.'}
  draw()
 });
 // Les mesures vont avec les fiches : un nouveau relevé ne garde pas celles de l’ancien.
 window.addEventListener('wxData',({detail})=>{if(detail?.revision!==revision){revision=detail?.revision;clear()}else draw()});
 for(const event of ['wxClear','wxLogout'])window.addEventListener(event,()=>{revision=null;clear()});
 window.addEventListener('wxFeaturesChanged',()=>{if(!can())clear();else draw()});

 // Une relecture ratée laisse les mesures affichées : leur date reste devant la raison.
 const told=()=>asking?'Lecture en cours…':!got?failure?'Non lu. '+failure:'Non lu':
  format.date(got.at,{relative:false})+' · '+format.number(got.matched)+' sur '+format.plural(got.total,'poste')+(failure?' · Relecture échouée. '+failure:'');
 const about=()=>['Modèle, numéro de série, processeur, mémoire, disques, dernier démarrage et version complète de Windows, pour tout le parc.','Une seule lecture du serveur WAPT, uniquement sur ce clic. Aucun poste n’est contacté.',
  got?'Lu le '+told()+'.':'',got?.missing?format.plural(got.missing,'poste')+' sans mesure : « – » dans les colonnes.':'',got?.warnings].filter(Boolean).join('\n');
 function draw(){
  const ready=!!window.wxSource?.current?.();
  for(const {root,button,note} of buttons){
   root.hidden=!can()||!ready;button.disabled=asking;button.setAttribute('aria-label',got?'Relire le relevé étendu':'Relevé étendu');button.title=about();
   note.textContent=told();note.title=told();note.dataset.state=failure?'failed':got?.warnings?'warn':got?'ok':'none'
  }
 }
 // Le même bouton partout, avec la date de ce qu’il a rapporté.
 function button(){
  const root=document.createElement('span'),b=document.createElement('button'),note=document.createElement('small');
  root.className='wx-extended';b.type='button';b.className='outline';b.append(window.icon('inventory'),Object.assign(document.createElement('span'),{textContent:'Relevé étendu'}));
  b.onclick=()=>{if(!locked())ask()};note.setAttribute('role','status');root.append(b,note);buttons.push({root,button:b,note});draw();return root
 }
 document.head.append(Object.assign(document.createElement('style'),{textContent:
  '.wx-extended{display:inline-flex;align-items:center;gap:7px;min-width:0}.wx-extended[hidden]{display:none}.wx-extended button{flex:none;white-space:nowrap}.wx-extended small{font-size:12px;color:var(--secondary);overflow:hidden;text-overflow:ellipsis;white-space:nowrap;max-width:min(330px,40vw);font-variant-numeric:tabular-nums}'+
  '.wx-extended small[data-state=failed]{color:var(--danger)}.wx-extended small[data-state=warn]{color:var(--wx-warn,#83470c)}@media(max-width:1100px){#machines .wx-extended small{max-width:108px}}'}));
 window.wxEtendu={ask,clear,button,get at(){return got?.at||null},get warnings(){return got?.warnings||''},get reading(){return asking},get failure(){return failure},
  data:uuid=>got?.rows.get(key(uuid))||null,told}
})();
