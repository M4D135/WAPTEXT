;(()=>{
 'use strict';
 // Les sites en lignes, les indicateurs en colonnes. Une cellule sans donnée affiche « – », sans couleur.
 const R=window.wxResume,H=window.wxRegles,V=window.wxSupervision.vues,{number,plural}=window.wxFormat;
 const box=(css,...nodes)=>{const n=el('div',css);n.append(...nodes);return n};
 const press=(text,image,kind,run)=>{const b=button(text,image,kind,()=>{if(!locked()&&!b.disabled)run()});b.type='button';return b};
 const BASE=R.measures.filter(m=>m.sense||m.key==='offline');
 // Sans audit renseigné, la mesure est inconnue, pas conforme.
 const known={auditError:r=>!!str(r.h?.audit).trim()};
 const M=BASE.map(m=>known[m.key]?{...m,test:(r,now)=>known[m.key](r)?m.test(r,now):null}:m);
 const SCOPES={error:{scope:'error'},upgrade:{scope:'upgrade'},offline:{scope:'offline'},auditError:{scope:'auditError'},stale:{scope:'stale',days:30},lost:{scope:'stale',days:90},undated:{scope:'undated'}};
 let picked=['error','auditError','upgrade','offline','stale','noInventory'],choosing=false,grid=null,worst=null;
 // Le site et l’indicateur s’écrivent dans la recherche de Postes. Sinon, la liste exacte s’ouvre.
 function go(rows,key,site,title){
  const list=rows.filter(r=>M.find(m=>m.key===key).test(r,now().at)===true).map(r=>r.h);
  V.open(list,title,SCOPES[key]?[{site},SCOPES[key]]:null)
 }
 const now=()=>window.wxJours.current();
 function draw(host){
  const cur=now(),cols=M.filter(m=>picked.includes(m.key)),heat=H.heat(cur.rows,cols,{now:cur.at}),tools=box('sv-tools');
  grid=worst=null;
  const pick=press('Indicateurs · '+number(cols.length),'settings',choosing?'soft':'outline',()=>{choosing=!choosing;V.redraw()});pick.setAttribute('aria-expanded',String(choosing));tools.append(pick);
  if(window.wxFeatures?.can('Terrain')!==false&&!V.demo()){const map=press('Voir sur la carte','location','link',()=>show('Terrain',{op:'layer',key:'worse'}));map.dataset.view='Terrain';tools.append(map)}
  const card=box('card jr-card',box('sv-head',el('h2','','Sites et indicateurs'),tools),el('p','sv-scope','Relevé affiché du '+window.wxJours.short(cur.stamp)+' · '+plural(cur.rows.length,'poste')+' · parc entier'));
  if(choosing){
   const list=box('ch-pick');list.setAttribute('role','group');list.setAttribute('aria-label','Indicateurs de la carte de chaleur');
   for(const m of M){const l=el('label','check'),c=el('input');c.type='checkbox';c.checked=picked.includes(m.key);c.setAttribute('aria-label',m.title);c.onchange=()=>{const next=c.checked?[...picked,m.key]:picked.filter(k=>k!==m.key);if(!next.length){c.checked=true;notice('Gardez au moins un indicateur.','warn');return}picked=next;V.redraw()};l.append(c,m.title);list.append(l)}
   card.append(list)
  }
  const cellOf=(l,i)=>l.cells[i];
  grid=window.wxTableau.list({label:'Sites et indicateurs',search:'Rechercher un site',rows:heat.lines,columns:[
   {key:'site',title:'Site',pinned:true,value:l=>l.title,text:l=>l.title},{key:'total',title:'Postes',type:'number',value:l=>l.total,text:l=>number(l.total)},
   ...cols.map((m,i)=>({key:m.key,title:m.title,type:'number',value:l=>cellOf(l,i).share,text:l=>{const c=cellOf(l,i);return c.share===null?'–':number(c.count)+' sur '+number(c.known)},
    cell(l,td){
     const c=cellOf(l,i);td.classList.add('ch-cell');td.dataset.level=c.level===null?'none':c.level;
     if(c.share===null){td.textContent='–';td.title='Donnée absente pour ce site.';return}
     const said=l.title+' · '+m.title+' · '+number(c.count)+' sur '+number(c.known)+(c.unknown?', '+plural(c.unknown,'inconnu'):'')+' · '+H.levels[c.level];
     td.title=said;
     const text=[el('b','',number(c.count)),el('small','',' / '+number(c.known))];
     if(c.count&&!V.demo()){const b=press('','','link',()=>go(l.rows,m.key,l.key,l.title+' · '+m.title));b.replaceChildren(...text);b.tabIndex=-1;b.setAttribute('aria-label',said+' · ouvrir dans Postes');b.dataset.heat=l.key+' '+m.key;td.append(b)}else td.append(...text)
    }}))
  ]});
  const key=box('ch-key');key.append(el('span','','Part des postes dont la donnée est connue :'));
  H.levels.forEach((t,i)=>{const n=el('span','ch-cell',t);n.dataset.level=i;key.append(n)});const none=el('span','ch-cell','– Inconnu');none.dataset.level='none';key.append(none);
  card.append(grid.root,key);

  const ref=window.wxJours.reference(),side=box('card jr-card',el('h2','','Cinq sites qui se dégradent'));
  if(cur.partial||cur.stale)side.append(el('p','',cur.partial?'Relevé partiel : pas de comparaison.':'Relevé périmé : pas de comparaison.'));
  else if(!ref)side.append(el('p','','Un second relevé est nécessaire. Actualisez le parc, ou gardez un résumé par jour dans Tendances.'));
  else{
   const reason=R.comparable(ref.point,cur.point),list=reason?[]:R.worst(ref.point,cur.point,'error',5);
   side.append(el('p','sv-scope','Hausse des postes en erreur, du '+window.wxJours.short(ref.stamp)+' au '+window.wxJours.short(cur.stamp)+'. Un site dont l’effectif a changé de plus de 20 % n’est pas classé.'));
   if(reason)side.append(el('p','note warning',reason+' Le classement n’est pas calculé.'));
   else if(R.value(ref.point,'error')===null||R.value(cur.point,'error')===null)side.append(el('p','','État WAPT absent d’un des deux relevés : le classement n’est pas calculé.'));
   else if(!list.length)side.append(el('p','','Aucun site comparable n’a plus de postes en erreur.'));
   else{
    worst=window.wxTableau.list({label:'Cinq sites qui se dégradent',search:false,rows:list,columns:[
     {key:'title',title:'Site',pinned:true,value:r=>r.title||r.site,text:r=>r.title||r.site},
     {key:'delta',title:'Hausse',type:'number',value:r=>r.delta,text:r=>'+'+number(r.delta),cell(r,td){td.textContent='+'+number(r.delta);td.dataset.tone='bad'}},
     {key:'before',title:'Avant',type:'number',value:r=>r.before,text:r=>number(r.before)},{key:'after',title:'Maintenant',type:'number',value:r=>r.after,text:r=>number(r.after)},
     {key:'total',title:'Effectif',type:'number',value:r=>r.total,text:r=>number(r.total)},
     {key:'open',title:'Ouvrir',act:true,value:()=>'',text:()=>'',cell(r,td){if(V.demo())return;const b=press('Ouvrir','right','link',()=>go(heatRows(r.site),'error',r.site,(r.title||r.site)+' · En erreur'));b.tabIndex=-1;b.setAttribute('aria-label','Ouvrir dans Postes · '+(r.title||r.site));td.append(b)}}
    ],open:(r,e)=>{if(e.type==='keydown'&&!V.demo())go(heatRows(r.site),'error',r.site,(r.title||r.site)+' · En erreur')}});side.append(worst.root)
   }
  }
  host.append(side,card)
 }
 const heatRows=site=>now().rows.filter(r=>str(r.site).trim().toUpperCase()===site);
 window.wxChaleur=Object.freeze({measures:Object.freeze(M),scopes:SCOPES});
 V.add({id:'sites',title:'Sites',icon:'location',feature:'siteHeat',draw,print:()=>({title:'Sites et indicateurs',sections:[worst&&{title:'Cinq sites qui se dégradent',...worst.grid.matrix()},grid&&{title:'Sites et indicateurs',...grid.grid.matrix()}].filter(Boolean)})});
 document.head.append(el('style','',`
 .ch-cell[data-level="0"]{background:color-mix(in srgb,var(--wx-2) 12%,transparent)}.ch-cell[data-level="1"]{background:color-mix(in srgb,var(--wx-warn) 14%,transparent)}
 .ch-cell[data-level="2"]{background:color-mix(in srgb,var(--wx-warn) 30%,transparent)}.ch-cell[data-level="3"]{background:color-mix(in srgb,var(--danger) 26%,transparent)}
 .ch-cell[data-level="4"]{background:color-mix(in srgb,var(--danger) 44%,transparent)}.ch-cell[data-level=none]{background:repeating-linear-gradient(135deg,transparent 0 5px,var(--wx-grid) 5px 7px);color:var(--secondary)}
 .ch-cell button{color:var(--ink);min-height:24px;padding:0 4px;font:inherit}.ch-cell small{color:inherit;opacity:.8}
 .ch-key{display:flex;flex-wrap:wrap;gap:5px;align-items:center;font-size:12px;color:var(--secondary)}.ch-key .ch-cell{padding:3px 8px;border-radius:6px;color:var(--ink)}
 .ch-pick{display:flex;flex-wrap:wrap;gap:7px}.ch-pick label{display:flex;align-items:center;gap:6px;padding:6px 10px;border-radius:8px;background:var(--wx-soft);font-size:12.5px;cursor:pointer}
 `))
})();
