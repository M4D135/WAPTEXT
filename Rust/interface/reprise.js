;(()=>{
 'use strict';
 // Dernière vue, gardée chiffrée par Rust puis proposée au lancement suivant. Rien ne s’ouvre
 // sans un clic. Une cible, des cases cochées, une saisie ou une confirmation ne se gardent pas.
 const {date,number,state}=window.wxFormat;
 const can=key=>window.wxFeatures?.can(key)!==false;
 // Écrans liés à un poste, à une sélection ou à un compte : la vue précédente reste retenue.
 const BOUND=new Set('Accueil Remplacement Inventaire Ping Partage Reboot Service Cache Journaux Renommer Ou Laps Interventions Lots deploiement wads acl Compte'.split(' '));
 // Le Tableau de bord et la Supervision partagent les mêmes filtres.
 const shared={
  view(){
   const {snapshot,criteria:{query,...rest},group}=window.wxDashboard.scope();
   if(!snapshot||group)return null;
   const kept=Object.entries(rest).filter(([k,v])=>v&&(k==='days'?rest.scope==='stale':v!=='all'));
   return {query,fields:Object.fromEntries(kept.map(([k,v])=>[k,String(v)]))}
  },
  describe:({query,fields:{site,version,status,scope,days}})=>[query&&'« '+query+' »',site&&'Site métier : '+site,version&&'Agent : '+version,
   status&&'État WAPT : '+state(status).text,scope==='stale'?'sans contact depuis '+days+' jours':window.wxDashboard.scopes[scope]].filter(Boolean),
  restore:({query,fields})=>window.wxDashboard.run({query,...fields})
 };
 const lists={Postes:window.wxPostes,Parc:shared,Supervision:shared};
 const main=$('main'),content=main.querySelector(':scope>.content');
 // Groupes du menu encore présents, avec leur état.
 const menu=()=>all('#nav .wx-disclosure').filter(b=>!b.parentElement.hidden).map(control=>({control,label:control.getAttribute('aria-label'),open:control.getAttribute('aria-expanded')==='true'}));

 // --- Retenir
 let left='',seen='',sent='',ready=false,timer=0,erasing=false;
 // Sans relevé ou avec un groupe ouvert, il n’y a pas de vue à reprendre : la précédente reste.
 function look(id){
  if(!id||BOUND.has(id)||!can(id))return;
  const owner=lists[id],list=owner?.view();
  if(owner&&!list)return;
  const view={page:id,groups:menu().filter(g=>g.open).map(g=>g.label),top:Math.round(main.scrollTop)};
  if(list&&(list.row||owner.describe(list).length))view.list=list;
  seen=JSON.stringify(view)
 }
 const later=()=>{timer||=setTimeout(flush,2500)};
 function flush(){
  clearTimeout(timer);timer=0;
  if(!ready||!can('resume'))return;
  look(page);
  if(seen===sent)return;
  if(locked()){later();return}
  // Tant que la question attend, faire défiler l’écran n’y répond pas. Filtrer, si.
  if(!card.hidden){if(!JSON.parse(seen).list)return;close()}
  sent=seen;bridge?.postMessage({action:'LastView',view:JSON.parse(seen)})
 }
 for(const event of ['input','change','click','keyup','scroll'])document.addEventListener(event,later,{capture:true,passive:true});
 // Fermer la fenêtre passe par la barre de titre. Le pointeur quitte la page juste avant.
 document.documentElement.addEventListener('mouseleave',flush);
 window.addEventListener('blur',flush);
 // La vue quittée se lit avant que la suivante la cache.
 window.addEventListener('wxPage',({detail})=>{
  if(detail===left)return;
  if(ready){look(left);close();later()}
  left=detail
 });

 // --- Proposer
 let offer=null,waiting=null;
 // Une recherche peut réunir des centaines de noms.
 const short=text=>text.length>120?text.slice(0,117)+'…'+(text.endsWith('»')?' »':''):text;
 const press=(label,image,kind,run)=>{const b=button(label,image,kind,()=>{if(!locked()&&offer)run()});b.type='button';return b};
 const card=el('div','card wx-question'),told=el('div','fill'),head=el('strong'),when=el('small'),brief=el('small'),replies=el('div','actions');
 const open=press('Reprendre','rotate','',resume),refuse=press('Non merci','','outline',()=>{
  close();erasing=true;bridge?.postMessage({action:'LastView',forget:true})
 });
 card.id='wxReprise';card.hidden=true;card.setAttribute('role','region');card.setAttribute('aria-label','Dernière vue');
 told.append(head,when,brief);replies.append(open,refuse);card.append(icon('history'),told,replies);
 function close(){
  const held=card.contains(document.activeElement);
  card.hidden=true;offer=null;if(held)$('title').focus({preventScroll:true})
 }
 function propose(data){
  // Champ toujours présent quand Rust sait retenir une vue, même s’il n’a rien à proposer.
  if(!data.resume)return;
  left=page;look(page);sent=seen;ready=true;
  const {view,stamp,error}=data.resume;
  // Une fenêtre lancée pour un poste ou par un lien a déjà son travail.
  if(data.target||data.link)return;
  if(error){
   head.textContent='La dernière vue gardée sur ce PC ne s’ouvre pas.';brief.textContent=error;
   open.hidden=true;refuse.lastElementChild.textContent='Effacer'
  }else{
   if(!view||!Object.hasOwn(pages,view.page)||!can(view.page)||view.page===page&&!view.list&&!view.top)return;
   const home=pages[view.page][0],unfold=menu().filter(g=>!g.open&&g.label!==home&&arr(view.groups).includes(g.label)).map(g=>g.label);
   head.textContent='Reprendre : '+pages[view.page][1];when.textContent='Vue du '+date(stamp);
   brief.textContent=[...view.list?lists[view.page].describe(view.list).map(short):[],
    view.list?.row?'à partir de la ligne '+number(view.list.row+1):view.top?'à la même hauteur de page':'',
    unfold.length?(unfold.length>1?'menus ':'menu ')+unfold.join(', ')+(unfold.length>1?' dépliés':' déplié'):''].filter(Boolean).join(' · ')
  }
  for(const line of [when,brief])line.hidden=!line.textContent;
  offer=data.resume;content.prepend(card);card.hidden=false
 }
 function resume(){
  const {view,server}=offer;
  close();
  for(const {control,label,open} of menu())if(open!==(label===pages[view.page][0]||arr(view.groups).includes(label)))control.click();
  show(view.page);
  if(lists[view.page]&&(view.list||view.top)&&!window.wxSource.current()){
   // La connexion s’ouvre comme avec « Charger les postes ». Les filtres suivent le relevé.
   waiting={view,server};window.wxSource.hosts(()=>{});
   if(!$('apiDialog').open)notice('La recherche, les filtres et le tri reviendront avec le parc.')
  }else apply(view)
 }
 function apply(view){
  if(view.list)lists[view.page].restore(view.list);
  if(view.top&&page===view.page)settle(view.top)
 }
 // Le contenu d’un écran peut arriver après son ouverture. La hauteur revient dès qu’elle
 // existe, sauf si le technicien a déjà bougé.
 function settle(top){
  const id=page,gestures=['wheel','pointerdown','keydown'];
  const view=$(id)?.querySelector('[data-studio]');
  function applyHeight(){
   if(page!==id)return stop();
   // Les cartes locales suffisent parfois à atteindre cette hauteur avant le rendu de Rust.
   if(view&&!view.hasAttribute('data-revision'))return;
   main.scrollTop=top;
   if(main.scrollTop>=top-1)stop()
  }
  const watch=new ResizeObserver(applyHeight),rendered=new MutationObserver(applyHeight);
  if(view)rendered.observe(view,{attributes:true,attributeFilter:['data-revision']});
  const stop=()=>{
   watch.disconnect();rendered.disconnect();window.removeEventListener('wxPage',stop);
   for(const event of gestures)removeEventListener(event,stop,true)
  };
  window.addEventListener('wxPage',stop);
  for(const event of gestures)addEventListener(event,stop,true);
  watch.observe(content)
 }
 window.addEventListener('wxData',({detail})=>{
  if(!waiting)return;
  const {view,server}=waiting;waiting=null;
  if(str(detail.server).replace(/\/+$/,'').toLowerCase()===str(server).toLowerCase())apply(view)
 });
 window.addEventListener('wxClear',()=>waiting=null);
 window.addEventListener('wxFeaturesChanged',()=>{if(!can('resume')||offer?.view&&!can(offer.view.page))close()});
 // Retenir une vue est un confort : un refus se tait. Effacer répond à un clic.
 function result(response){
  if(erasing&&!response.ok)notice('La dernière vue n’est pas effacée. '+str(response.error),'warn');
  erasing=false
 }
 window.wxReprise={propose,result}
})();
