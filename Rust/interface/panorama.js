;(()=>{
 'use strict';
 const dash=$('dashboard');
 const nx=(cls,...kids)=>{const n=el('div',cls);n.append(...kids);return n};
 const btn=(title,img,fn,cls='outline')=>button(title,img,cls,()=>{if(!locked())fn()});
 const fmt=n=>n.toLocaleString('fr-FR');
 const dt=ts=>new Date(ts).toLocaleTimeString('fr-FR',{hour:'2-digit',minute:'2-digit',second:'2-digit'});
 const key=x=>String(x||'').trim().normalize('NFD').replace(/\p{M}/gu,'').toLowerCase();
 const palette=['#2369ed','#0baf97','#8d63ec','#e99b26','#e5597a','#169dce','#5264aa','#91a3bc'];
 const color=i=>'var(--wx-'+(i%8+1)+','+palette[i%8]+')';
 const auditError=r=>/^(error|failed|failure|critical|erreur|ko|echec|errors)$/.test(key(r.h.audit));
 const definitions={
  status:['État WAPT',r=>r.state,'ring'],reach:['Connexion',r=>({ok:'Joignable',off:'Hors ligne'})[r.reach]||'Non renseignée','ring'],
  age:['Dernier contact',r=>{if(!Number.isFinite(r.contact))return 'Sans date';const d=(Date.now()-r.contact)/86400000;return d<0?'Date future':d<=1?'24 h':d<=7?'1 à 7 j':d<=30?'8 à 30 j':d<=90?'31 à 90 j':'> 90 j'},'column'],
  site:['Sites métier',r=>r.site,'bar'],rawSite:['Sites AD bruts',r=>r.h.site,'bar'],siteOrigin:['Origine des sites',r=>r.h.siteOrigin,'bar'],
  siteIssue:['Cohérence des sites',r=>r.h.siteIssue||'Sans écart signalé','ring'],serviceCode:['Services',r=>r.h.serviceCode,'bar'],agent:['Versions de l’agent',r=>r.version,'bar'],
  audit:['Audits',r=>r.h.audit,'ring'],os:['Systèmes',r=>r.os,'bar'],model:['Modèles',r=>r.model,'bar'],
  ou:['Unités d’organisation',r=>r.h.ou,'bar'],history:['Évolution de la session',null,'line']
 };
 const makeCharts=ids=>ids.map(id=>({id,type:definitions[id][2]}));
 const defaults=()=>makeCharts(['status','age','site']);
 let charts=defaults(),pane='charts',snap=null,rows=[],days=30,editing=false,metric='error';
 const tabs=nx('pa-tabs'),block=nx('pa-panel'),areas={};
 const css=el('style','',[
 '#dashboard .pa-tabs{display:flex;align-items:center;gap:4px;flex-wrap:wrap;min-width:0}',
 '#dashboard .pa-tabs button{font-size:12px;padding:8px 11px;gap:6px}',
 '#dashboard .pa-tabs button[aria-pressed=true]{color:white;background:linear-gradient(112deg,#0964df,#6154ea);border-color:transparent}',
 '#dashboard .pa-panel{display:grid;gap:11px;min-width:0;container-type:inline-size}',
 '.pa-panel .pa-note{font-size:12px;color:var(--secondary);line-height:1.55}.pa-note b{color:var(--ink)}',
 '.pa-panel .pa-grid{display:grid;gap:12px;grid-template-columns:repeat(3,minmax(0,1fr))}.pa-grid.duo{grid-template-columns:repeat(2,minmax(0,1fr))}.pa-grid.uno{grid-template-columns:minmax(0,1fr)}',
 '#dashboard .pa-panel .card{min-width:0;display:flex;flex-direction:column;gap:10px;padding:15px 16px}',
 '.pa-top{display:flex;gap:8px;align-items:center;justify-content:space-between;flex-wrap:wrap}.pa-panel select{width:auto;max-width:100%;padding:5px 8px;min-height:29px;font-size:12px}',
 '.pa-panel h3{margin:0;font-size:14px}.pa-panel .pa-top button{font-size:12px;padding:5px 9px;min-height:30px}',
 '.pa-chart{display:flex;align-items:center;justify-content:center;gap:14px;min-height:186px;flex:1;min-width:0;container-type:inline-size}.pa-chart svg.pa-svg{width:125px;height:auto;max-width:42%;overflow:visible;flex:none;stroke:none;fill:none}',
 '.pa-legend .pa-option{display:grid;align-items:center;grid-template-columns:16px minmax(0,1fr);gap:4px;min-width:0}.pa-option input{cursor:pointer;accent-color:var(--wx-1)}.pa-option:has(input:checked){background:var(--wx-hover);border-radius:8px}.pa-chart .pa-columns .pa-option{display:flex;flex-direction:column;align-items:center;min-width:0;gap:4px;flex:1}.pa-chart .pa-columns .pa-option button{width:100%}',
 '.pa-chart svg text{stroke:none;fill:var(--ink);font-weight:700;font-size:18px}.pa-chart svg .pa-unit{font-weight:500;fill:var(--secondary);font-size:10px}',
 '.pa-chart .pa-legend{display:grid;gap:3px;flex:1;min-width:0;max-width:660px}.pa-panel button.pa-row{border:0;box-shadow:none;background:none;width:100%;color:var(--ink);min-height:24px;padding:4px;display:grid;gap:6px;grid-template-columns:auto minmax(0,1fr) auto;align-items:center;text-align:left;font-size:12px;white-space:nowrap;font-weight:500;border-radius:6px}',
 '.pa-panel button.pa-row:hover,.pa-panel button.pa-col:hover,.pa-panel button.pa-task:hover{background:var(--wx-hover,#eef4ff)}.pa-row .pa-name{overflow:hidden;text-overflow:ellipsis}.pa-row .pa-swatch{width:8px;height:8px;border-radius:50%;background:var(--tone)}.pa-row strong{font-size:12px;font-variant-numeric:tabular-nums}',
 '.pa-panel button.pa-row.long{grid-template-columns:minmax(0,1fr) auto;row-gap:5px}.pa-rail{grid-column:1/-1;background:var(--wx-grid,#e9eff8);height:7px;overflow:hidden;border-radius:8px}.pa-rail i{display:block;height:100%;background:var(--tone);border-radius:8px}',
 '.pa-panel .pa-chart .pa-columns{display:flex;gap:4px;align-items:stretch;width:100%;height:174px}.pa-panel button.pa-col{min-width:0;flex:1;border:0;box-shadow:none;border-radius:7px;display:flex;flex-direction:column;justify-content:end;align-items:center;background:none;padding:4px 1px;color:var(--ink);gap:5px;font-size:11px;white-space:nowrap}',
 '.pa-col i{display:block;border-radius:6px 6px 2px 2px;background:var(--tone);width:64%;max-width:54px}.pa-col span{font-size:10.5px;max-width:100%;overflow:hidden;text-overflow:ellipsis}',
 '.pa-panel .pa-editor{display:flex;flex-wrap:wrap;align-items:center;gap:7px}.pa-panel .pa-editor label{display:flex;gap:7px;align-items:center;cursor:pointer;background:var(--wx-soft,#f1f6fc);border-radius:8px;padding:8px 10px;font-size:12px}.pa-editor input{margin:0;width:15px;height:15px}',
 '.pa-panel .pa-trend{grid-column:1/-1}.pa-panel .pa-trend svg{display:block;stroke:none;fill:none;width:100%;height:136px;max-width:none;overflow:visible}.pa-panel .pa-trend circle{cursor:help;stroke:var(--surface,#fff);stroke-width:1.5}.pa-trend .pa-reading{font-weight:700;color:var(--ink);font-size:20px}',
 '.pa-tip{font-size:11px;color:var(--secondary);min-height:16px}.pa-panel button.pa-task{height:auto;min-width:0;white-space:normal;display:grid;grid-template-columns:1fr auto;align-items:center;text-align:left;gap:3px 12px;border:0;border-bottom:1px solid var(--line);border-radius:0;color:var(--ink);background:none;box-shadow:none;padding:10px}.pa-task small{grid-column:1;font-size:12px;font-weight:400}.pa-task strong{grid-column:2;grid-row:1/3;font-size:21px;color:var(--blue)}',
 '.pa-panel .pa-change{max-height:330px;overflow:auto;display:block}.pa-change table{border-collapse:collapse;width:100%;table-layout:fixed}.pa-change td{font-size:12px;line-height:1.6;border-top:1px solid var(--line);overflow-wrap:anywhere;white-space:normal;padding:8px}.pa-change td:first-child{width:24%}.pa-change td:nth-child(2){width:20%}.pa-change button{padding:3px;min-height:24px;white-space:normal;text-align:left;overflow-wrap:anywhere}.pa-change input{max-width:310px}',
 '@container (max-width:1020px){.pa-panel .pa-grid:not(.uno){grid-template-columns:repeat(2,minmax(0,1fr))}}@container (max-width:680px){.pa-panel .pa-grid:not(.uno){grid-template-columns:1fr}}',
 '@media(max-width:1250px){#dashboard .db-banner{flex-wrap:wrap}#dashboard .pa-tabs button{padding:7px 8px}}@media(max-width:850px){#dashboard .pa-tabs{order:3;flex:1 0 100%}}'
 ].join('\n'));
 document.head.append(css);dash.querySelector('.db-explorer').after(tabs,block);block.hidden=true;tabs.hidden=true;
 for(const [id,title,img] of [['charts','Graphiques','inventory'],['priority','Priorités','alert'],['changes','Évolutions','history']]){
  const b=btn(title,img,()=>{pane=pane===id?'none':id;editing=false;draw();save()},'link');b.id='pa-'+id;areas[id]=b;tabs.append(b)
 }
 function save(){window.wxSaveStyle?.({pane,charts:charts.map(c=>({...c}))})}
 const retry=btn('Session seule · Réessayer','rotate',save,'link');
 retry.id='pa-retry';retry.hidden=true;
 retry.title='La vue est disponible. Réessayer d’enregistrer son affichage dans la configuration.';
 tabs.append(retry);
 // Un support en lecture seule garde l’affichage pour la session. L’en-tête le rappelle.
 const session=on=>{retry.hidden=!on;window.wxFraicheur.work('panorama',on?{text:'L’affichage des graphiques n’est pas enregistré.',show:()=>window.wxFraicheur.point(retry)}:null)};
 window.addEventListener('wxPanelSaved',e=>session(!e.detail));
 const age=info=>window.wxFraicheur.note(info),visible=()=>window.wxFormat.plural(rows.length,'poste');
 function select(map,value,label,fn){
  const n=el('select');n.setAttribute('aria-label',label);
  for(const [id,title] of Object.entries(map))n.add(new Option(title,id));n.value=value;n.onchange=()=>fn(n.value);return n
 }
 // La catégorie s’ajoute aux filtres de l’écran, déjà appliqués à ces postes.
 function focus(list,label,category){
  if(locked()||!list.length)return;
  window.wxCriteres.ouvrir(category&&{...window.wxDashboard.scope().criteria,...category},list.map(r=>r.h),label)
 }
 function svg(tag,attrs={},text){
  const n=document.createElementNS(svgNS,tag);for(const [k,v] of Object.entries(attrs))n.setAttribute(k,v);
  if(text!==undefined)n.textContent=text;return n
 }
 function buckets(id,expanded=false){
  const map=new Map();
  for(const r of rows){
   const label=String(definitions[id][1](r)||'').trim()||'Non renseigné';
   if(!map.has(label))map.set(label,[]);map.get(label).push(r)
  }
  let entries=Array.from(map,([label,list])=>({label,list,n:list.length}));
  const ages=['24 h','1 à 7 j','8 à 30 j','31 à 90 j','> 90 j','Sans date','Date future'];
  entries.sort((a,b)=>id==='age'?ages.indexOf(a.label)-ages.indexOf(b.label):b.n-a.n||a.label.localeCompare(b.label,'fr'));
  if(!expanded&&entries.length>6&&id!=='age'){const rest=entries.splice(5),list=rest.flatMap(x=>x.list);entries.push({label:'Autres ('+rest.length+')',list,n:list.length,rest:true})}
  return entries
 }
 function seriesColor(id,e,i){
  if(id==='reach')return color(e.label==='Joignable'?1:e.label==='Hors ligne'?4:7);
  if(id==='status'||id==='audit'){const s=key(e.label);if(s==='ok')return color(1);if(/error|erreur|failed|ko/.test(s))return color(4);if(/mise a jour|warning/.test(s))return color(3)}
  return color(i)
 }
 function graph(item){
  if(item.id==='history')return timeline();
  const id=item.id,title=definitions[id][0],entries=buckets(id),max=Math.max(1,...entries.map(x=>x.n)),count=rows.length;
  const type=select({ring:'Anneau',bar:'Barres',column:'Colonnes'},item.type,'Graphique · '+title,t=>{item.type=t;draw();save()});
  const field=nx('pa-chart'),hint=el('div','pa-tip','Cliquer sur une catégorie pour voir les postes.');
  const card=nx('card',nx('pa-top',el('h3','',title),type),field,hint);card.dataset.widget=id;
  if(!count){field.textContent='Aucun poste dans ce filtre.';hint.hidden=true;return card}
  const column=item.type==='column',ring=item.type==='ring',list=nx(column?'pa-columns':'pa-legend');
  const g=svg('svg',{viewBox:'0 0 128 128',class:'pa-svg','aria-hidden':'true'});
  if(ring){
   g.append(svg('circle',{cx:64,cy:64,r:53,stroke:'var(--wx-grid,#eef3fb)','stroke-width':15}));
   g.append(svg('text',{x:64,y:64,'text-anchor':'middle'},fmt(count)),svg('text',{x:64,y:80,class:'pa-unit','text-anchor':'middle'},count>1?'postes':'poste'));
   field.append(g)
  }
  let offset=0;
  entries.forEach((v,i)=>{
   const tone=seriesColor(id,v,i),pct=v.n/count*100,summary=v.label+' · '+fmt(v.n)+' · '+pct.toLocaleString('fr-FR',{maximumFractionDigits:1})+' %';
   const drill=()=>focus(v.list,title+' · '+v.label,v.rest?null:{[id]:v.label});
   const b=el('button',column?'pa-col':'pa-row'+(ring?'':' long'));b.type='button';b.onclick=drill;b.title=summary;b.setAttribute('aria-label',summary);b.style.setProperty('--tone',tone);
   const label=el('span','pa-name',v.label),amount=el('strong','',fmt(v.n));
   let arc=null;
   if(ring){
    arc=svg('circle',{cx:64,cy:64,r:53,fill:'none',stroke:tone,'stroke-width':15,pathLength:100,transform:'rotate(-90 64 64)','stroke-dasharray':Math.max(pct*.65,pct-(entries.length===1?0:.55))+' 100','stroke-dashoffset':-offset});
    arc.style.cursor='pointer';arc.onclick=drill;g.append(arc);offset+=pct;b.append(el('i','pa-swatch'),label,amount)
   }else{
    const fill=el('i');fill.style[column?'height':'width']=Math.max(.7,v.n/max*(column?72:100))+'%';
    if(column)b.append(amount,fill,label);else b.append(label,amount,nx('pa-rail',fill))
   }
   for(const hit of [b,arc].filter(Boolean)){
    hit.onfocus=hit.onmouseenter=()=>{hint.textContent=summary;arc?.setAttribute('stroke-width',19)};
    hit.onblur=hit.onmouseleave=()=>{hint.textContent='Cliquer sur une catégorie pour voir les postes.';arc?.setAttribute('stroke-width',15)}
   }
   const groups=window.wxCategories;
   if(!groups){list.append(b);return}
   const group=JSON.stringify([id,v.label]),check=el('input');check.type='checkbox';
   const kept=groups.count(group);check.checked=kept!==undefined;check.dataset.category=group;
   check.title='Filtrer les postes · '+title+' · '+v.label;
   if(check.checked&&kept!==v.n){
    check.title+=' · '+fmt(kept)+' postes retenus au moment du choix';
    amount.textContent=fmt(kept)+' / '+fmt(v.n);b.title=check.title
   }
   check.setAttribute('aria-label',check.title);
   check.onchange=()=>{
    groups.set(group,title+' · '+v.label,v.list.map(r=>r.h),check.checked);
    const fresh=Array.from(block.querySelectorAll('input[data-category]')).find(el=>el.dataset.category===group);
    fresh?.focus({preventScroll:true})
   };
   list.append(column?nx('pa-option',b,check):nx('pa-option',check,b))
  });
  field.append(list);
  if(id==='site'){
   const raw=buckets(id,true),issues=rows.filter(r=>r.h.siteIssue);
   const actions=nx('pa-top',btn('Carte des sites','network',()=>show('Terrain'),'link'));
   if(raw.length>6)actions.append(btn('Tous les sites · '+fmt(raw.length),'list',()=>{show('Terrain')},'outline'));
   if(issues.length)actions.append(btn(fmt(issues.length)+' à vérifier','alert',()=>focus(issues,'Site à vérifier'),'link'));
   card.append(actions);
   const info=el('small','pa-note','Site métier selon le profil d’entreprise. Le site AD brut reste dans Personnaliser.');
   card.append(info)
  }
  card.append(age({scope:visible()}));return card
 }
 function timeline(){
  const titles={error:'En erreur',online:'Joignables',offline:'Hors ligne',upgrade:'À mettre à jour',audit:'Audits en erreur',total:'Postes visibles'};
  const pick=select(titles,metric,'Indicateur de la courbe',m=>{metric=m;draw()});
  const series=(snap.insights?.history||[]).filter(v=>Number.isFinite(v[metric])&&Number.isFinite(v.time));
  const card=nx('card pa-trend',nx('pa-top',el('h3','','Évolution de la session'),pick));card.dataset.widget='history';
  const last=series.at(-1),first=series[0];
  const note=el('div','pa-note','Parc entier à chaque actualisation, avant filtres. Jusqu’à 96 relevés dans cette session.');
  if(last)card.append(nx('pa-top',el('div','pa-reading',fmt(last[metric])+' · '+titles[metric]),el('span','pa-note',dt(last.time))));
  const read=age({source:'Relevés de la session',scope:'parc entier'});
  if(series.length<2){card.append(el('small','','Actualisez le parc pour comparer deux relevés réels.'),note,read);return card}
  const width=800,high=Math.max(1,...series.map(p=>p[metric])),points=series.map((p,i)=>[8+i*(width-16)/(series.length-1),126-114*p[metric]/high]);
  const plot=svg('svg',{viewBox:'0 0 800 134',preserveAspectRatio:'none',role:'img','aria-label':titles[metric]+', '+series.length+' relevés'});
  for(let i=0;i<4;i++)plot.append(svg('line',{x1:8,x2:792,y1:12+i*38,y2:12+i*38,stroke:'var(--wx-grid,#dde7f4)','stroke-width':1}));
  const line=points.map(p=>p.join(',')).join(' ');
  plot.append(svg('polygon',{points:'8,126 '+line+' 792,126',fill:color(0),opacity:.09}),svg('polyline',{points:line,stroke:color(0),'stroke-width':2.5,'vector-effect':'non-scaling-stroke','stroke-linejoin':'round'}));
  const delta=last[metric]-first[metric],summary=el('span','pa-note',(delta>0?'+':'')+fmt(delta)+' depuis le premier relevé');
  series.forEach((p,i)=>{
   const [cx,cy]=points[i],pt=svg('circle',{cx,cy,r:series.length<25?4:2.6,fill:color(0)});
   const label=dt(p.time)+' · '+fmt(p[metric]);pt.append(svg('title',{},label));pt.onmouseenter=()=>summary.textContent=label;plot.append(pt)
  });
  const detail=el('details'),data=el('summary','','Voir les '+series.length+' relevés');detail.append(data);
  for(const p of series)detail.append(el('div','pa-note',new Date(p.time).toLocaleString('fr-FR')+' · '+fmt(p[metric])+' / '+fmt(p.total)));
  card.append(plot,nx('pa-top',el('span','pa-note',dt(first.time)),summary,el('span','pa-note',dt(last.time))),note,detail,read);return card
 }
 function widgets(){
  const info=el('span','pa-note',fmt(rows.length)+' postes · Cochez les catégories pour filtrer les postes. Cliquez sur leur nom pour les ouvrir dans Postes.');
  const edit=btn('Personnaliser','settings',()=>{editing=!editing;draw()},'soft');edit.id='pa-edit';edit.setAttribute('aria-expanded',editing);
  const title=nx('pa-top',info,edit);
  block.append(title);
  if(editing){
   const options=nx('pa-editor');
   for(const [id,[label]] of Object.entries(definitions)){
    const c=el('input');c.type='checkbox';c.checked=charts.some(x=>x.id===id);c.dataset.indicator=id;
    const l=el('label');l.append(c,el('span','',label));options.append(l)
   }
   const apply=btn('Appliquer','ok',()=>{
    const selected=[...options.querySelectorAll('input:checked')].map(c=>c.dataset.indicator);
    if(!selected.length){notice('Choisissez au moins un indicateur.','warn');return}
    notice();charts=selected.map(id=>charts.find(c=>c.id===id)||makeCharts([id])[0]);editing=false;draw();save()
   },'');apply.id='pa-apply';
   block.append(nx('card',options,nx('pa-top',btn('Annuler','close',()=>{editing=false;draw()},'link'),apply)))
  }
  const n=charts.filter(c=>c.id!=='history').length;
  block.append(nx('pa-grid '+(n===1?'uno':n%2===0?'duo':''),...charts.map(graph)))
 }
 function priority(){
  const old=Date.now()-days*86400000;
  const rules=[
   ['Incidents joignables','Erreur WAPT ou audit en échec, poste en ligne.',r=>(r.error||auditError(r))&&r.reach==='ok'],
   ['Incidents à recontacter','Postes hors ligne ou sans état de connexion et en erreur.',r=>(r.error||auditError(r))&&r.reach!=='ok'],
   ['Mises à jour en attente','Agents joignables avec une mise à jour signalée.',r=>r.upgrade&&r.reach==='ok'],
   ['Contact à vérifier','Dernier contact absent ou antérieur à '+days+' jours.',r=>!Number.isFinite(r.contact)||r.contact<old],
   ['Inventaire incomplet','Date du dernier inventaire ou version de l’agent absente.',r=>!r.version||!Number.isFinite(r.inventory)],
   ['Audits à vérifier','Audits signalés en erreur par le serveur.',auditError],
   ['Sites à vérifier','Code absent, écart entre nom et OU ou nom DNS incohérent.',r=>!!r.h.siteIssue]
  ];
  const container=nx('pa-grid duo');
  for(const [name,why,test] of rules){
   const result=rows.filter(test),b=el('button','pa-task');b.disabled=!result.length;
   b.append(el('span','',name),el('small','',why),el('strong','',fmt(result.length)));
   b.onclick=()=>focus(result,name);container.append(b)
  }
  block.append(nx('card',nx('pa-top',el('h3','','Points à traiter'),el('span','pa-note','Sur '+fmt(rows.length)+' postes filtrés. Les groupes peuvent se recouper.')),container,age({scope:visible()})))
 }
 function changes(){
  const data=snap.insights||{},items=data.changes||[],title=el('h3','','Depuis la dernière actualisation');
  const card=nx('card',title);block.append(card);
  if(data.initial!==false||!items.length){card.append(el('p','pa-note',data.initial!==false?'Actualisez une seconde fois pour comparer le même parc.':'Aucun changement détecté parmi les identifiants comparables.'));return}
  const scope=select({all:'Tous les changements',new:'Apparitions',missing:'Sorties du périmètre',change:'Modifications'},'all','Type de changement',list);
  const input=el('input');input.type='search';input.placeholder='Poste, version, état…';input.setAttribute('aria-label','Rechercher un changement');input.style.cssText='max-width:270px;flex:1;min-width:130px';input.oninput=list;
  const count=el('strong'),out=nx('pa-change'),more=btn('Voir la suite','down',()=>list(true),'link');
  const index=new Map(snap.hosts.map(h=>[key(h.uuid),h]));
  const labels={change:'Modification',new:'Apparition',missing:'Sortie du périmètre'};
  let shown=100;
  function list(append){
   shown=append===true?shown+100:100;
   const table=el('table'),body=el('tbody');table.append(body);out.replaceChildren(table);
   const needle=key(input.value);
   const found=items.filter(x=>(scope.value==='all'||scope.value===x.kind)&&(!needle||key([x.name,...x.fields.flatMap(f=>[f.label,f.before,f.after])].join(' ')).includes(needle)));
   count.textContent=fmt(found.length)+' / '+fmt(items.length);more.hidden=found.length<=shown;
   for(const x of found.slice(0,shown)){
    const tr=el('tr'),host=x.kind!=='missing'&&index.get(key(x.id)),name=el('td'),detail=el('td');
    if(host){name.append(btn(x.name||host.name,'',()=>wxSource.open(host),'link'));window.wxActions?.bind(tr,host)}
    else name.textContent=x.name||'Sans nom';
    for(const f of x.fields)detail.append(el('div','',f.label+' · '+(f.before||'—')+' → '+(f.after||'—')));
    if(!x.fields.length)detail.textContent=x.kind==='missing'?'Ne figure plus dans la réponse du serveur.':'Visible dans le relevé actuel.';
    tr.append(name,el('td','',labels[x.kind]),detail);body.append(tr)
   }
  }
  card.append(el('div','pa-note','Comparaison du parc entier par UUID. Un changement de droits peut modifier le périmètre visible.'),nx('pa-top',scope,input,count),out,more,age({scope:'parc entier'}));list()
 }
 function draw(){
  block.replaceChildren();tabs.hidden=!snap;block.hidden=!snap||pane==='none';
  for(const [id,b] of Object.entries(areas))b.setAttribute('aria-pressed',String(id===pane));
  if(block.hidden)return;
  if(pane==='charts')widgets();else if(pane==='priority')priority();else changes()
 }
 window.addEventListener('wxPrefs',e=>{
  const p=e.detail||{};if(['none','charts','priority','changes'].includes(p.pane))pane=p.pane;
  // Jamais choisi : les graphiques s’ouvrent. Une fermeture voulue s’enregistre avec sa liste de graphiques.
  if(p.charts===null){charts=defaults();if(p.pane==='none')pane='charts'}
  else if(Array.isArray(p.charts)&&p.charts.length&&p.charts.every(c=>Object.hasOwn(definitions,c.id)))charts=p.charts.map(c=>({...c}));
  if(Object.hasOwn(p,'pane')||Object.hasOwn(p,'charts')){session(false);editing=false;draw()}
 });
 window.addEventListener('wxClear',()=>{snap=null;rows=[];editing=false;draw()});
 window.wxPanorama={definitions,auditError,render(data,selection,threshold){snap=data;rows=selection;days=threshold;draw()}};
})();
