;(()=>{
 'use strict';
 const root=document.getElementById('serverDesk');
 if(!root||root.dataset.ready)return;
 root.dataset.ready='1';
 const clean=x=>String(x??'').trim();
 const lower=x=>clean(x).toLocaleLowerCase('fr-FR');
 const norm=x=>lower(x).normalize('NFD').replace(/[\u0300-\u036f]/g,'');
 const fmt=n=>n.toLocaleString('fr-FR');
 function el(tag,cls='',text=''){const n=document.createElement(tag);n.className=cls;n.textContent=text;return n}
 function box(cls,...children){const n=el('div',cls);n.append(...children);return n}
 function btn(text,fn,cls='outline'){
  const n=el('button',cls,text);n.type='button';n.onclick=()=>{if(!locked())fn()};return n
 }
 const css=el('style','',`
 #serverDesk .sv-banner{background:radial-gradient(ellipse at 98% 0%,#dce4ff,transparent 65%),linear-gradient(120deg,#f4fbff,#fff 85%);border-color:#b9d1f6}
 #serverDesk .sv-tiles{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(150px,100%),1fr));gap:10px}
 #serverDesk .sv-tile{background:white;border-radius:11px;padding:12px;border:1px solid #dfe9f8}
 #serverDesk .sv-tile strong{display:block;color:#194174;font-size:16px;margin-top:5px;overflow-wrap:anywhere}
 #serverDesk .sv-load{background:linear-gradient(120deg,#1266df,#5951ec)}
 #serverDesk .sv-list{max-height:43vh;overflow:auto;scrollbar-width:thin}
 #serverDesk .sv-row{display:flex;gap:12px;align-items:center;padding:10px 6px;border-bottom:1px solid #ebeff6;flex-wrap:wrap;font-size:13px}
 #serverDesk .sv-row strong{flex:1;min-width:min(170px,100%);overflow-wrap:anywhere}
 #serverDesk .sv-row button{font-size:12px;min-height:28px;padding:4px 8px}
 #serverDesk input{flex:1;min-width:min(150px,100%);width:auto}
 #serverDesk .sv-checks{display:flex;gap:8px;align-items:center;flex-wrap:wrap}
 `);
 let inventory=null,info=null,key='site',page=1,session=0;
 const status=el('p'),checks=box('sv-checks'),tiles=box('sv-tiles'),load=btn('Interroger le serveur',refresh,'sv-load');
 load.id='sv-load';status.setAttribute('role','status');
 const search=el('input');search.type='search';search.placeholder='Rechercher un site ou une unité…';search.setAttribute('aria-label',search.placeholder);
 search.oninput=()=>{page=1;draw()};
 const sites=btn('Sites AD',()=>choose('site'),''),ous=btn('Unités d’organisation',()=>choose('ou'),'');
 const rows=box('sv-list'),summary=el('p'),pager=box('between');
 const caption=el('small');
 root.append(css,box('card sv-banner',box('between',el('h2','','Informations du serveur WAPT'),load),status,tiles,checks),
  box('card',box('between',el('h2','','Annuaire du parc'),caption),box('between',box('segment',sites,ous),search),summary,rows,pager));
 function tile(label,val){const n=el('strong');n.append(val||'Non fourni');return box('sv-tile',el('span','caps',label),n)}
 function render(){
  const health=info?.health||{};
  wxFormat.sentence(status,...(info?[info.server,info.stamp&&wxFormat.dateNode(info.stamp),info.warning]:
   ['Consultez les versions du serveur et de l’agent publié, puis les sites et les unités d’organisation connus de WAPT.']));
  tiles.hidden=checks.hidden=!info;tiles.replaceChildren();checks.replaceChildren();
  if(info){
   tiles.append(tile('Serveur WAPT',health.version),tile('Agent publié',health.agent),tile('Heure du serveur',health.date&&wxFormat.dateNode(health.date)));
   for(const c of info.checks||[])checks.append(wxFormat.mark(c.name+' · '+c.status,c.status==='OK'?'ok':'warn'))
  }
  draw()
 }
 function refresh(){
  if(!window.wxSource?.server){status.textContent='Connexion WAPT indisponible.';return}
  const current=session;
  window.wxSource.server(data=>{if(current===session){info=data;page=1;render()}})
 }
 function choose(field){key=field;search.value='';page=1;draw()}
 function draw(){
  const site=key==='site',all=inventory?.hosts||[],filter=norm(search.value),groups=new Map();
  sites.setAttribute('aria-pressed',String(site));ous.setAttribute('aria-pressed',String(!site));
  wxFormat.sentence(caption,...(inventory?[fmt(all.length)+' fiches WAPT',inventory.stamp&&wxFormat.dateNode(inventory.stamp)]:['Inventaire non chargé']));
  function add(name,h){
   const label=clean(name),id=lower(label);
   if(!label||!norm(label).includes(filter))return;
   if(!groups.has(id))groups.set(id,{label,count:0,hosts:[]});
   if(h){const group=groups.get(id);group.count++;group.hosts.push(h)}
  }
  for(const name of (site?info?.sites:info?.ous)||[])add(name);
  for(const h of all)add(h[key],h);
  const items=[...groups.values()].sort((a,b)=>b.count-a.count||a.label.localeCompare(b.label,'fr-FR',{numeric:true}));
  const missing=all.reduce((n,h)=>n+(!clean(h[key])?1:0),0);
  summary.textContent=(items.length?fmt(items.length)+(items.length>1?' groupes':' groupe'):(filter?'Aucune correspondance.':'Aucune donnée disponible.'))+
   (missing?' · '+fmt(missing)+(site?' fiches sans site':' fiches sans unité'):'')+
   (inventory?' · Comptage limité aux fiches visibles dans le parc chargé.':'');
  rows.replaceChildren();rows.scrollTop=0;pager.replaceChildren();
  const last=Math.max(1,Math.ceil(items.length/50));page=Math.min(page,last);
  for(const g of items.slice((page-1)*50,page*50)){
   const row=box('sv-row',el('strong','',g.label),el('span','tag blue',inventory?fmt(g.count)+(g.count>1?' fiches':' fiche'):'Non compté'));
   row.dataset.object=JSON.stringify(site?{on:'site',name:g.label,ad:g.label}:{on:'ou',dn:g.label});
   if(g.hosts.length)row.append(btn('Afficher dans Postes',()=>window.wxPostes?.focus(g.hosts,(site?'Site AD · ':'Unité · ')+g.label)));
   rows.append(row)
  }
  window.wxActions?.rove(rows);
  pager.hidden=last<=1;
  if(last>1){
   const prev=btn('Précédent',()=>{page--;draw()}),next=btn('Suivant',()=>{page++;draw()});
   prev.disabled=page===1;next.disabled=page===last;
   pager.append(prev,el('small','','Page '+fmt(page)+' sur '+fmt(last)),next)
  }
 }
 function clear(){inventory=info=null;page=1;search.value='';render()}
 window.addEventListener('wxData',e=>{inventory=e.detail;page=1;draw()});
 window.addEventListener('wxClear',clear);
 window.addEventListener('wxLogout',()=>{session++;key='site';clear()});
 render()
})();
