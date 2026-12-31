;(()=>{
 'use strict';
 // Liens à coller dans un message : un poste, une recherche ou une fiche de l’annuaire. Rust les écrit,
 // les relit et vérifie la cible. Absente ou partagée, elle s’explique et rien ne s’ouvre.
 const can=key=>window.wxFeatures?.can(key)!==false,clean=v=>String(v??'').trim();
 const refused=text=>notice(text,'warn');
 const ask=(params,done)=>send('Link',params,{own:true,quiet:true,reply:done});
 // Un lien reçu au lancement, ou avant le parc, attend le relevé qui permet de vérifier sa cible.
 let waiting='';
 function copy(params,lost=''){
  if(!can('links'))return window.wxFeatures.deny();
  return ask({op:'copy',...params},r=>{
   if(!r.ok)return refused(r.error);
   send('Copy',{text:r.data.text},{own:true,quiet:true,reply:c=>c.ok?
    notice('Lien copié. À l’arrivée, il se colle dans Ctrl + K ou dans une invite de commandes.'+(lost?' '+lost:''),lost?'warn':'ok'):refused(c.error)})
  })
 }
 function open(text){
  if(!can('links'))return window.wxFeatures.deny();
  waiting='';
  return ask({op:'open',text:clean(text)},r=>{
   if(!r.ok)return refused(r.error);
   const {kind,page,key,index,revision,text:search}=r.data,now=window.wxSource.current();
   if(kind==='page')show(page);
   else if(kind==='card')show('Annuaire',{op:'openObject',key});
   else if(kind==='search')window.wxPostes.open(search);
   else if(kind==='host'){
    const host=now?.revision===revision?now.hosts[index]:null;
    if(host)window.wxSource.open(host);else refused('Le relevé WAPT a changé. Ouvrez de nouveau le lien.')
   }else if(kind==='wait'){
    waiting=clean(text);
    notice('Ce lien s’ouvrira après le chargement du parc, une fois sa cible vérifiée.','warn',{label:'Charger le parc',run:()=>window.wxSource.hosts(()=>{},true)})
   }
  })
 }
 // Au lancement, la détection du serveur passe d’abord.
 function start(text){if(locked())setTimeout(()=>start(text),60);else open(text)}
 window.addEventListener('wxData',()=>{if(waiting)start(waiting)});
 window.addEventListener('wxLogout',()=>{waiting=''});

 const on={host:'Annuaire et assistance',account:'Lectures',group:''};
 const target={
  host:h=>({on:'host',index:list(h),revision:window.wxSource.current()?.revision}),
  account:t=>({on:'user',id:t.id}),group:t=>({on:'group',id:t.id})
 };
 const list=h=>window.wxSource.current()?.hosts.indexOf(h)??-1;
 for(const kind of Object.keys(on))window.wxGestes.add(kind,'link',{title:'Copier le lien',icon:'external',group:on[kind],effect:kind==='host'?'read':'',feature:'links',words:['lien'],shown:t=>kind==='host'||!!clean(t.id),run:t=>copy(target[kind](t))});
 // Une fiche de l’explorateur AD, dessinée par Rust, porte son type et son identifiant unique.
 document.addEventListener('click',e=>{
  const b=e.target.closest?.('#Annuaire .ad-link');if(!b||locked())return;
  const [kind,id]=b.dataset.key.split(':');copy({on:kind,id})
 });

 // La recherche de Postes, avec les filtres placés à côté. Ils s’écrivent comme des critères.
 const FIELDS={Site:'site',Ou:'ou',Version:'agent',Status:'statut',Os:'os',Reachable:'connexion',Audit:'audit'};
 const query=$('machineQuery'),bar=$('machineReset')?.parentElement;
 function search(){
  const words=[clean(query.value)];
  for(const [key,field] of Object.entries(FIELDS)){const v=clean($('machine'+key)?.value);if(v)words.push(field+':"'+v.replace(/"/g,'')+'"')}
  const lost=[['ColumnTags','les filtres de colonnes'],['Scope','le groupe ouvert']].filter(([id])=>$('machine'+id)?.hidden===false).map(x=>x[1]);
  copy({on:'search',text:words.filter(Boolean).join(' ')},lost.length?'Il ne reprend pas '+lost.join(' ni ')+'.':'')
 }
 if(bar){
  const b=button('Copier le lien','external','link',()=>{if(!locked())search()});
  b.id='machineLink';b.dataset.command='link';b.title='Copier un lien vers cette recherche';bar.append(b)
 }
 // Ctrl + K reconnaît un lien collé. La lecture stricte reste à Rust.
 const FORM=/^(?:(?:\.\\)?(?:waptext-cli(?:\.exe)? +open|waptext(?:\.exe)? +--open) +\S|open +(?:poste|recherche|fiche) +\S)/i;
 window.wxLiens=Object.freeze({copy,open,start,read:text=>FORM.test(clean(text))})
})();
