;(()=>{
 'use strict';
 // Âge et provenance de ce qui est affiché. Un chiffre ancien reste lisible. Il porte alors un
 // signe, un mot et l’heure à laquelle le relire : la couleur ne le dit jamais seule.
 const PARC=30*60000,WIDGET=60*60000,F=window.wxFormat;
 const clean=v=>String(v??'').trim(),can=key=>window.wxFeatures?.can(key)!==false;
 const clock=ms=>new Date(ms).toLocaleTimeString('fr-FR',{hour:'2-digit',minute:'2-digit'});
 const full=ms=>{const d=new Date(ms);return d.toLocaleDateString('fr-FR')+' à '+d.toLocaleTimeString('fr-FR')};
 const host=url=>clean(url).replace(/^https?:\/\//i,'').replace(/\/+$/,'');
 // data et at décrivent le relevé affiché. failed et closed disent ce qui est arrivé depuis.
 let data=null,at=NaN,failed=null,closed='';
 const asking=new Set();
 const reading=()=>asking.size>0&&!window.wxSource?.staged?.();
 const signs={fresh:['✓','À jour'],old:['▲','À relire'],failed:['✕','Dernière lecture en échec'],closed:['○','Session fermée'],
  reading:['…','Lecture en cours'],none:['–','Aucun relevé'],unknown:['?','Heure du relevé inconnue']};
 function state(now=Date.now()){
  const key=reading()?'reading':closed?'closed':failed?'failed':!data?'none':!Number.isFinite(at)?'unknown':now-at>=PARC?'old':'fresh';
  return {key,sign:signs[key][0],text:signs[key][1],age:data&&Number.isFinite(at)?F.age(at,now):'',at,count:data?data.hosts.length:null,revision:data?.revision??null}
 }

 // 1. Pastille du relevé. Le Tableau de bord et la Supervision en portent une chacun.
 const badges=[];
 function badge(id){
  const n=button('','','wx-fresh',()=>open(n)),sign=el('i'),text=n.lastElementChild,age=el('small');
  n.id=id;n.setAttribute('aria-haspopup','dialog');n.setAttribute('aria-expanded','false');sign.setAttribute('aria-hidden','true');
  n.prepend(sign);n.append(age);badges.push([n,sign,text,age]);write();return n
 }
 // La barre du bas ouvre le même encadré depuis tous les écrans.
 function open(from){if(can('freshness'))window.wxBulle.open(from,'Fraîcheur des chiffres',about);else window.wxFeatures.deny()}
 function write(){
  const s=state(),old=s.key!=='fresh'&&s.age?(['old','unknown'].includes(s.key)?'':'relevé ')+s.age:s.age;
  for(const [n,sign,text,age] of badges){
   if(n.dataset.state===s.key&&age.textContent===old)continue;
   n.dataset.state=s.key;sign.textContent=s.sign;text.textContent=s.text;age.textContent=old;
   n.title=[s.text,old,'Voir la date, le serveur et le périmètre'].filter(Boolean).join(' · ');n.setAttribute('aria-label',n.title)
  }
 }
 // Le serveur peut compter des postes que le compte ne voit pas. Sans ce nombre, rien n’est affirmé.
 function declared(){
  const n=data?.declared,seen=data?.hosts.length;
  if(!Number.isSafeInteger(n)||n<=0)return null;
  const gap=n-seen;
  return {total:n,seen,gap,text:gap>0?F.number(n)+' déclarés par le serveur, '+F.number(seen)+(seen>1?' visibles. ':' visible. ')+
    (gap>1?F.number(gap)+' ne vous sont pas montrés':'Un poste ne vous est pas montré')+'. Cause habituelle : les droits de votre compte WAPT. Le serveur peut aussi avoir limité sa réponse.':
   gap?F.number(n)+' déclarés par le serveur, '+F.number(seen)+' affichés.':F.number(n)+(n>1?', tous visibles':', visible')+' avec votre compte.'}
 }
 function server(){
  const said=closed?'session fermée. '+closed:failed?'lecture en échec à '+clock(failed.time)+'. '+failed.error:reading()?'lecture en cours':Number.isFinite(at)?'a répondu à '+clock(at):'';
  return [host(data?.server),said].filter(Boolean).join(' · ')
 }
 function about(){
  const list=el('dl','bu-list'),row=(name,text)=>{if(text)list.append(el('dt','',name),el('dd','',text))};
  const known=Number.isFinite(at),late=known&&Date.now()>=at+PARC;
  row('État',state().text);
  if(data){
   row('Parc lu',F.plural(data.hosts.length,'poste'));
   row('Postes gérés déclarés',declared()?.text);
   row('Relevé',[data.revision?'n° '+data.revision:'',known?'lu le '+full(at):clean(data.stamp)||'heure inconnue'].filter(Boolean).join(', '));
   if(known)row('À relire',(late?'depuis ':'après ')+clock(at+PARC))
  }
  row('Serveur',server());row('Compte',clean(data?.user));
  const tools=el('div','bu-tools'),ready=window.wxSource?.staged?.(),go=(text,fn,cls='outline')=>{
   const b=button(text,'',cls,()=>{if(locked())return;window.wxBulle.close();fn()});tools.append(b)};
  if(ready){
   list.append(el('dt','','Nouveau relevé'),el('dd','','Prêt'+(ready.count!=null?', '+F.plural(ready.count,'poste'):'')+'. '+clean(ready.reason)));
   if(blocked(ready.reason))go('Voir le travail',()=>reveal(ready.reason),'gradient');
   go('Afficher le nouveau relevé',()=>window.wxSource.reveal())
  }else if(closed||!data)go('Se connecter',()=>$('apiOpen').click(),'gradient');
  else if(!reading())go('Actualiser le parc',()=>window.wxSource.hosts(()=>{},true),late||failed?'gradient':'outline');
  return tools.childElementCount?[list,tools]:[list]
 }

 // « Actualiser » relit tout le parc, « Relire » un seul widget. Les deux disent quand c’était.
 const last=(time=at)=>Number.isFinite(time)?'dernière lecture '+(new Date(time).toDateString()===new Date().toDateString()?'à '+clock(time):'le '+full(time)):'pas encore lu';

 // 2. Ligne sous un widget : âge, source et périmètre. Date exacte et échéance au survol.
 const notes=new WeakMap();
 // `until` vient de la source quand elle en donne une. Sinon, une heure après la mesure.
 function note(info={}){
  const n=el('small','wx-age');notes.set(n,info);age(n);return n
 }
 function age(n,now=Date.now()){
  const {source='Relevé WAPT',time=at,until,scope='',detail=''}=notes.get(n),known=Number.isFinite(time);
  const end=Number.isFinite(until)?until:time+WIDGET,late=known&&now>=end;
  const text=[known?F.age(time,now):'heure inconnue',late&&'à relire',source,scope].filter(Boolean).join(' · ');
  if(n.dataset.text===text)return;
  n.dataset.text=text;n.toggleAttribute('data-old',late);n.replaceChildren();
  if(late){const sign=el('i','','▲ ');sign.setAttribute('aria-hidden','true');n.append(sign)}
  n.append(text);
  n.title=['Source : '+source,known?'mesuré le '+full(time):'heure de mesure inconnue',scope&&'périmètre : '+scope,detail,
   known&&(late?'à relire depuis ':'à relire après ')+clock(end)].filter(Boolean).join(' · ')
 }
 function tick(){
  if(document.hidden)return;
  write();for(const n of document.querySelectorAll('.wx-age'))if(notes.has(n))age(n)
 }

 // 3. Ce qui retient un nouveau relevé. Montrer ne ferme, n’envoie et n’efface rien.
 // Un écran qui sait se montrer le dit avec detail.montrer. Les autres ont ici leur adresse.
 const places=[[/^Des postes sont cochés/,'#machineSelected'],[/^Des sélections nommées/,'#machineGroups'],[/^Un groupe de postes/,'#machineScope'],
  [/^Une campagne/,'#cart'],[/^Des autorisations/,'#perm-panel'],[/^Le matériel/,'#eqResults'],[/^La liste d’un poste/,'#hostApps'],
  [/^L’inventaire/,'#ivLiveFacts:not(:empty),#Inventaire .card'],[/^Une fiche Active/,'#fcDirectoryResult']];
 function works(){
  const found=[],detail={ready:true,get reason(){return found.at(-1)?.reason},set reason(reason){found.push({reason})},
   set mark(v){},set montrer(show){if(found.length)found.at(-1).show=show}};
  window.dispatchEvent(new CustomEvent('wxAutoRefresh',{cancelable:true,detail}));
  for(const w of found){
   const at=!w.show&&places.find(([pattern])=>pattern.test(w.reason));
   if(at&&document.querySelector(at[1]))w.show=()=>point(document.querySelector(at[1]))
  }
  return found.filter(w=>w.show)
 }
 // Le travail nommé par le message, sinon le premier que l’on sait montrer. Aucun quand « Voir le travail » est coupé.
 function blocked(reason=''){const list=can('showWork')?works():[];return list.find(w=>clean(reason).includes(w.reason))||(reason?null:list[0])||null}
 function reveal(reason){
  if(!can('showWork')){window.wxFeatures.deny();return false}
  const w=blocked(reason)||blocked();
  if(!w){notice('Aucun travail en cours ne retient le relevé.');return false}
  w.show();return true
 }
 let marked=null,fading=0;
 function point(node){
  if(!node)return;
  const home=node.closest('.page')?.id;
  if(home&&home!==page)show(home);
  for(let d=node.closest('details');d;d=d.parentElement.closest('details'))d.open=true;
  requestAnimationFrame(()=>{
   clearTimeout(fading);marked?.classList.remove('wx-here');marked=node;node.classList.add('wx-here');
   fading=setTimeout(()=>node.classList.remove('wx-here'),7000);
   node.scrollIntoView({block:'center',behavior:matchMedia('(prefers-reduced-motion:reduce)').matches?'auto':'smooth'});
   const field=node.matches('input,select,textarea,button')?node:node.querySelector('input:not(:disabled,[type=hidden]),select:not(:disabled),textarea:not(:disabled),button:not(:disabled)');
   if(!field&&!node.hasAttribute('tabindex'))node.tabIndex=-1;
   (field||node).focus({preventScroll:true})
  })
 }

 // 4. Modifications non enregistrées. Chaque écran inscrit les siennes et les retire une fois
 // enregistrées ou abandonnées. La pastille d’en-tête suit d’un écran à l’autre.
 const unsaved=new Map(),pill=button('','','wx-unsaved',()=>{
  const list=[...unsaved.values()];
  if(list.length===1)list[0].show();else window.wxBulle.open(pill,'Modifications non enregistrées',pending)
 });
 pill.id='wxUnsaved';pill.hidden=true;
 const live=el('span','wx-unsaved-zone');live.setAttribute('role','status');live.append(pill);document.querySelector('.head-tools').before(live);
 function pending(){
  return [...unsaved.values()].map(w=>{
   const row=el('div','wx-unsaved-row'),b=button('Y revenir','right','outline',()=>{window.wxBulle.close();w.show()});
   b.setAttribute('aria-label','Y revenir · '+w.text);row.append(el('span','',w.text),b);return row
  })
 }
 function work(id,info){
  if(info)unsaved.set(id,info);else if(!unsaved.delete(id))return;
  const n=unsaved.size,texts=[...unsaved.values()].map(w=>w.text);
  pill.hidden=!n;
  pill.lastElementChild.textContent=n>1?n+' modifications non enregistrées':'Modification non enregistrée';
  pill.title=texts.join(' ')+' Cliquez pour y revenir.';pill.setAttribute('aria-label',pill.lastElementChild.textContent+'. '+pill.title);
  if(window.wxBulle.of()===pill)window.wxBulle.refresh()
 }

 const changed=()=>{write();if(window.wxBulle.of()&&window.wxBulle.of()!==pill)window.wxBulle.refresh()};
 // Ce module lit wxData avant les écrans : leurs lignes prennent déjà la nouvelle heure.
 window.addEventListener('wxData',e=>{
  data=Array.isArray(e.detail?.hosts)?e.detail:null;at=data?F.instant(data.stamp)?.time??NaN:NaN;failed=null;closed='';changed();queueMicrotask(tick)
 });
 for(const event of ['wxClear','wxLogout'])window.addEventListener(event,()=>{data=failed=null;at=NaN;closed='';asking.clear();unsaved.clear();work('');pill.hidden=true;changed()});
 // Session encore ouverte : seule la relecture a échoué.
 window.addEventListener('wxStale',({detail})=>{
  const why=clean(detail?.reason);
  if(detail?.open)failed||={time:Date.now(),error:why};else closed=why||'Reconnectez-vous pour relire le parc.';
  changed()
 });
 window.addEventListener('wxQuery',({detail:q})=>{
  if(q.op!=='hosts')return;
  if(q.status==='running')asking.add(q.id);
  else{asking.delete(q.id);failed=q.status==='error'?{time:Date.now(),error:clean(q.error)}:q.status==='ok'?null:failed}
  changed()
 });
 window.addEventListener('wxStaged',changed);
 setInterval(tick,20000);document.addEventListener('visibilitychange',tick);
 window.wxFraicheur={state,badge,open,note,last,work,declared,reveal,point,blocked:reason=>!!blocked(reason),limits:{parc:PARC,widget:WIDGET}};
 document.head.append(el('style','',`
 .wx-fresh{display:inline-flex;align-items:center;gap:6px;min-height:26px;padding:3px 10px;border-radius:13px;border:1px solid var(--line);background:var(--surface);color:var(--ink);
  font-size:12px;font-weight:600;line-height:1.3;white-space:nowrap;box-shadow:none;font-variant-numeric:tabular-nums}
 .wx-fresh i{font-style:normal;font-weight:700;width:1em;text-align:center;color:var(--teal)}
 .wx-fresh small{font-size:12px;font-weight:450;color:var(--secondary)}
 button.wx-fresh:is(:hover,[aria-expanded=true]){background:var(--wx-hover);border-color:var(--wx-accent)}
 .wx-fresh:is([data-state=old],[data-state=unknown]){border-color:var(--wx-warn);background:color-mix(in srgb,var(--wx-warn) 11%,var(--surface))}
 .wx-fresh:is([data-state=old],[data-state=unknown]) :is(i,span){color:var(--wx-warn)}
 .wx-fresh:is([data-state=failed],[data-state=closed]){border-color:var(--danger);background:color-mix(in srgb,var(--danger) 9%,var(--surface))}
 .wx-fresh:is([data-state=failed],[data-state=closed]) :is(i,span){color:var(--danger)}
 .wx-fresh:is([data-state=reading],[data-state=none]) i{color:var(--secondary)}
 .wx-age{display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:2;min-width:0;overflow:hidden;overflow-wrap:anywhere;font-size:11px;line-height:1.35;color:var(--secondary);font-variant-numeric:tabular-nums}
 .wx-age i{font-style:normal}
 .wx-age[data-old]{color:var(--wx-warn);font-weight:600}
 .wx-unsaved-zone{display:contents}.wx-unsaved-zone:has(.wx-unsaved:not([hidden]))+.head-tools{margin-left:0}
 .wx-unsaved{margin-left:auto;min-height:27px;padding:3px 10px;border-radius:13px;font-size:12px;font-weight:600;white-space:nowrap;color:var(--wx-warn);border:1px solid var(--wx-warn);
  background:color-mix(in srgb,var(--wx-warn) 11%,var(--surface));box-shadow:none}
 .wx-unsaved::before{content:'●';font-size:9px}
 button.wx-unsaved:is(:hover,[aria-expanded=true]){background:color-mix(in srgb,var(--wx-warn) 20%,var(--surface))}
 .wx-unsaved-row{display:flex;align-items:center;justify-content:space-between;gap:12px}
 .wx-unsaved-row button{min-height:28px;padding:4px 9px;font-size:12px;flex:none}
 .wx-here{outline:3px solid var(--wx-warn)!important;outline-offset:4px;border-radius:9px;scroll-margin-block:80px}
 @media screen and (prefers-reduced-motion:no-preference){.wx-here{animation:wx-here .55s ease-out 2}@keyframes wx-here{50%{outline-offset:9px}}}
 @media(forced-colors:active){.wx-here{outline-color:Highlight!important}}
 @media print{.wx-fresh,.wx-unsaved{display:none!important}}
 `))
})();
