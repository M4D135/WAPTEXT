;(()=>{
 'use strict';
 const dash=$('dashboard'),base=window.wxDashboard,names=base.names;
 const nx=(cls,...kids)=>{const n=el('div',cls);n.append(...kids);return n};
 const btn=(title,img,fn,cls='outline')=>button(title,img,cls,()=>{if(!locked())fn()});
 const fmt=n=>n.toLocaleString('fr-FR'),postes=n=>window.wxFormat.plural(n,'poste');
 const dt=ts=>new Date(ts).toLocaleTimeString('fr-FR',{hour:'2-digit',minute:'2-digit'});
 const key=x=>String(x||'').trim().normalize('NFD').replace(/\p{M}/gu,'').toLowerCase();
 const paint=window.wxPalette,color=i=>paint.color(i),defs=window.wxDefinitions;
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
 let charts=defaults(),pane='charts',snap=null,rows=[],days=30,editing=false,metric='error',waiting=false;
 // Choix de lecture, gardés pour la session : ordre des sites, site des agents, ordre des priorités, type de changement.
 let order='count',place='',rank='reach',kind='all';
 const siteOf=r=>r.site||'Non renseigné';
 const tabs=nx('pa-tabs'),block=nx('pa-panel'),delta=nx('pa-delta'),areas={};
 delta.id='delta';delta.hidden=true;
 const css=el('style','',[
 '#dashboard .pa-tabs{display:flex;align-items:center;gap:4px;flex-wrap:wrap;min-width:0}',
 '#dashboard .pa-tabs button{font-size:12px;padding:8px 11px;gap:6px}',
 '#dashboard .pa-tabs button[aria-pressed=true]{color:white;background:linear-gradient(112deg,#0964df,#6154ea);border-color:transparent}',
 '#dashboard .pa-panel{display:grid;gap:11px;min-width:0;container-type:inline-size}',
 '.pa-panel .pa-note{font-size:12px;color:var(--secondary);line-height:1.55}.pa-note b{color:var(--ink)}',
 // Même grille de six colonnes que les indicateurs : les bords des cartes tombent en face.
 '.pa-panel .pa-grid{--span:2;display:grid;gap:12px;grid-template-columns:repeat(6,minmax(0,1fr))}.pa-panel .pa-grid>*{grid-column:span var(--span)}.pa-panel .pa-grid.duo{--span:3}.pa-panel .pa-grid.uno{--span:6}',
 '#dashboard .pa-panel .card{min-width:0;display:flex;flex-direction:column;gap:10px;padding:15px 16px}',
 '.pa-top{display:flex;gap:8px;align-items:center;justify-content:space-between;flex-wrap:wrap}.pa-panel select{width:auto;max-width:100%;padding:5px 8px;min-height:29px;font-size:12px}',
 '.pa-panel h3{margin:0;font-size:14px;overflow-wrap:anywhere}.pa-panel .pa-top button{font-size:12px;padding:5px 9px;min-height:30px}.pa-picks{display:flex;flex-wrap:wrap;gap:6px;min-width:0}',
 // Une ligne par carte : le dénominateur, les deux gestes et la case de toute la carte.
 '.pa-title{display:flex;align-items:center;gap:3px;min-width:0}.pa-delta .df-ask{margin-left:auto}.pa-top>.pa-note{min-width:0;overflow-wrap:anywhere}.pa-every{display:flex;margin-left:auto}.pa-key{display:flex;align-items:center;flex-wrap:wrap;gap:2px 8px;font-size:11.5px;color:var(--secondary);line-height:1.35}.pa-key>span{flex:1 1 200px;min-width:0}#dashboard .pa-key button{padding:2px 5px;min-height:24px;font-size:11.5px}',
 '.pa-panel .card>.pa-key{margin-top:auto}',
 '.pa-chart{display:flex;align-items:center;justify-content:center;gap:14px;min-height:186px;flex:1;min-width:0;container-type:inline-size}.pa-chart svg.pa-svg{width:148px;height:auto;max-width:44%;overflow:visible;flex:none;stroke:none;stroke-linecap:butt;fill:none}',
 '.pa-legend .pa-option{display:grid;align-items:center;grid-template-columns:16px minmax(0,1fr);gap:4px;min-width:0}.pa-option input{cursor:pointer;accent-color:var(--wx-1)}.pa-option:has(input:checked){background:var(--wx-hover);border-radius:8px}.pa-chart .pa-columns .pa-option{display:flex;flex-direction:column;align-items:center;min-width:0;gap:4px;flex:1}.pa-chart .pa-columns .pa-option button{width:100%}',
 '.pa-chart svg text{stroke:none;fill:var(--ink);font-weight:700;font-size:18px}.pa-chart svg .pa-unit{font-weight:500;fill:var(--secondary);font-size:10px}',
 '.pa-chart .pa-legend{display:grid;gap:3px;flex:1;min-width:0;max-width:660px}.pa-panel button.pa-row{border:0;box-shadow:none;background:none;width:100%;color:var(--ink);min-height:24px;padding:4px;display:grid;gap:6px;grid-template-columns:auto minmax(0,1fr) auto;align-items:center;text-align:left;font-size:12px;white-space:nowrap;font-weight:500;border-radius:6px}',
 '.pa-panel button.pa-row:hover,.pa-panel button.pa-col:hover,.pa-panel button.pa-task:hover{background:var(--wx-hover,#eef4ff)}.pa-row .pa-name{overflow:hidden;text-overflow:ellipsis}.pa-row .pa-swatch{width:8px;height:8px;border-radius:50%;background:var(--tone)}.pa-row strong{font-size:12px;font-variant-numeric:tabular-nums}',
 '.pa-panel button.pa-row.long{grid-template-columns:minmax(0,1fr) auto;row-gap:5px}.pa-rail{grid-column:1/-1;background:var(--wx-grid,#e9eff8);height:7px;overflow:hidden;border-radius:8px}.pa-rail i{display:block;height:100%;background:var(--tone);border-radius:8px}',
 '.pa-panel .pa-chart .pa-columns{display:flex;gap:4px;align-items:stretch;width:100%;height:174px}.pa-panel button.pa-col{min-width:0;flex:1;border:0;box-shadow:none;border-radius:7px;display:flex;flex-direction:column;justify-content:end;align-items:center;background:none;padding:4px 1px;color:var(--ink);gap:5px;font-size:11px;white-space:nowrap}',
 '.pa-col i{display:block;border-radius:4px 4px 0 0;background:var(--tone);width:64%;max-width:54px}.pa-panel .pa-col span{font-size:10.5px;line-height:1.2;min-height:2.4em;max-width:100%;white-space:normal;text-align:center}',
 '.pa-panel .pa-editor{display:flex;flex-wrap:wrap;align-items:center;gap:7px}.pa-panel .pa-editor label{display:flex;gap:7px;align-items:center;cursor:pointer;background:var(--wx-soft,#f1f6fc);border-radius:8px;padding:8px 10px;font-size:12px}.pa-editor input{margin:0;width:15px;height:15px}',
 '.pa-panel .pa-trend{grid-column:1/-1}.pa-trend .pa-reading{font-weight:700;color:var(--ink);font-size:20px}',
 // Courbe : le tracé s’étire, les points et leurs textes gardent leur forme.
 '.pa-line{position:relative;height:150px;margin:20px 34px 30px}.pa-panel .pa-line svg{position:absolute;inset:0;width:100%;height:100%;max-width:none;overflow:visible;stroke:none;fill:none}.pa-line span{position:absolute;width:26px;height:26px;margin:-13px;display:grid;place-items:center;border-radius:50%;cursor:help}',
 '.pa-line .pa-limit{width:auto;height:auto;margin:0;left:auto;right:-30px;display:block;transform:translateY(-120%);white-space:nowrap;font-size:11px;font-weight:650;color:var(--danger);background:var(--surface);padding:0 3px}',
 '.pa-line i{width:9px;height:9px;border-radius:50%;background:var(--tone);box-shadow:0 0 0 2px var(--surface)}.pa-line [data-partial] i{background:var(--surface);box-shadow:0 0 0 2px var(--wx-warn)}.pa-line b,.pa-line time{position:absolute;white-space:nowrap;font-size:11.5px;font-variant-numeric:tabular-nums}.pa-line b{bottom:24px;color:var(--ink)}.pa-line time{color:var(--secondary);font-size:11px;top:calc(var(--floor) + 20px)}',
 '.pa-tag{display:inline-block;padding:1px 8px;border-radius:9px;border:1px solid currentColor;font-size:11.5px;font-weight:600;color:var(--wx-warn);white-space:nowrap}.pa-tag.one{color:var(--wx-accent)}',
 '.pa-panel button.pa-task{height:auto;min-width:0;white-space:normal;display:grid;grid-template-columns:1fr auto;align-items:center;text-align:left;gap:3px 12px;border:0;border-bottom:1px solid var(--line);border-radius:0;color:var(--ink);background:none;box-shadow:none;padding:10px}.pa-task small{font-size:12px;font-weight:400}.pa-task strong{font-size:21px;line-height:1.1;color:var(--blue);text-align:right}.pa-task .pa-reach{text-align:right;color:var(--secondary)}',
 // Évolutions : une ligne par transition et par site, qui se déplie sur ses postes.
 '.pa-change{display:block;max-height:420px;overflow:auto;scrollbar-width:thin}.pa-move{border-top:1px solid var(--line)}.pa-move summary{display:grid;grid-template-columns:16px minmax(0,2fr) minmax(0,1fr) 92px;gap:10px;align-items:center;padding:7px 6px;font-size:12.5px;line-height:1.45;cursor:pointer;list-style:none;overflow-wrap:anywhere}.pa-move summary::-webkit-details-marker{display:none}.pa-move summary:hover{background:var(--wx-hover)}',
 '.pa-move summary svg{width:14px;height:14px;color:var(--wx-accent)}.pa-move[open] summary svg{transform:rotate(90deg)}.pa-move summary small{color:var(--secondary)}.pa-move summary>span:last-child{justify-self:end}.pa-move .pa-who{display:flex;flex-wrap:wrap;gap:3px 6px;padding:2px 6px 10px 32px}#dashboard .pa-who button{padding:3px 7px;min-height:26px;font-size:12px}.pa-who span{padding:3px 7px;font-size:12px}',
 '#delta{display:flex;flex-wrap:wrap;align-items:center;gap:2px 6px;padding:4px 12px;border:1px solid var(--line);border-radius:10px;background:var(--wx-soft);color:var(--secondary);font-size:12.5px}#delta button{min-height:27px;padding:3px 7px;font-size:12.5px}#delta .pa-gap{color:var(--wx-warn)}',
 '.pa-wait{display:grid;gap:12px;align-content:center;width:100%}.pa-wait i{display:block;height:12px;border-radius:6px;background:var(--wx-grid)}@media(prefers-reduced-motion:no-preference){#dashboard [aria-busy=true] :is(strong,.db-share,.pa-wait i){animation:pa-wait 1.3s ease-in-out infinite alternate}@keyframes pa-wait{to{opacity:.45}}}',
 '@container (max-width:1020px){.pa-panel .pa-grid:not(.uno){--span:3}}@container (max-width:680px){.pa-panel .pa-grid:not(.uno){--span:6}.pa-move summary{grid-template-columns:16px minmax(0,1fr) auto}.pa-move summary small{grid-column:2}}',
 '@media(max-width:1250px){#dashboard .db-banner{flex-wrap:wrap}#dashboard .pa-tabs button{padding:7px 8px}}@media(max-width:850px){#dashboard .pa-tabs{order:3;flex:1 0 100%}}'
 ].join('\n'));
 document.head.append(css);dash.querySelector('.db-explorer').after(tabs,block);dash.querySelector('.note.warning').after(delta);block.hidden=true;tabs.hidden=true;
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
 const age=info=>window.wxFraicheur.note(info),within=n=>age({detail:'périmètre : '+postes(n)});
 function select(map,value,label,fn){
  const n=el('select');n.setAttribute('aria-label',label);
  for(const [id,title] of Object.entries(map))n.add(new Option(title,id));n.value=value;n.onchange=()=>fn(n.value);return n
 }
 // La catégorie, ou les critères d’une priorité, s’ajoutent aux filtres de l’écran, déjà appliqués à ces postes.
 function focus(list,label,category){
  if(locked()||!list.length)return;
  const {criteria}=window.wxDashboard.scope();
  window.wxCriteres.ouvrir(Array.isArray(category)?[criteria,...category]:category&&{...criteria,...category},list.map(r=>r.h),label)
 }
 function svg(tag,attrs={},text){
  const n=document.createElementNS(svgNS,tag);for(const [k,v] of Object.entries(attrs))n.setAttribute(k,v);
  if(text!==undefined)n.textContent=text;return n
 }
 const ages=['24 h','1 à 7 j','8 à 30 j','31 à 90 j','> 90 j','Sans date','Date future'];
 function buckets(id,rows){
  const map=new Map(),errors=v=>v.list.reduce((n,r)=>n+Number(r.error),0),byName=(a,b)=>a.label.localeCompare(b.label,'fr',{numeric:true});
  for(const r of rows){
   const label=String(definitions[id][1](r)||'').trim()||'Non renseigné';
   if(!map.has(label))map.set(label,[]);map.get(label).push(r)
  }
  const entries=Array.from(map,([label,list])=>({label,list,n:list.length})),sort=id==='site'?order:'count';
  if(sort==='error')for(const v of entries)v.errors=errors(v);
  entries.sort((a,b)=>id==='age'?ages.indexOf(a.label)-ages.indexOf(b.label):sort==='name'?byName(a,b):(sort==='error'?b.errors-a.errors:0)||b.n-a.n||byName(a,b));
  const total=entries.length;
  if(total>6&&id!=='age'){
   const rest=entries.splice(5),list=rest.flatMap(x=>x.list),other={label:'Autres ('+rest.length+')',list,n:list.length,rest:true};
   if(sort==='error')other.errors=errors(other);
   entries.push(other)
  }
  entries.total=total;return entries
 }
 // Les agents d’un seul site, puis l’ordre des sites : deux réglages de lecture, sans effet sur les filtres.
 const canPick=()=>window.wxFeatures?.can('chartPicks')!==false,picked=n=>{n.dataset.pick='';return n};
 function picks(id){
  if(!canPick())return [];
  if(id==='agent'){
   const sites=[...new Set(rows.map(siteOf).concat(place||[]))].sort((a,b)=>a.localeCompare(b,'fr',{numeric:true}));
   return sites.length>1?[picked(select({'':'Tous les sites',...Object.fromEntries(sites.map(s=>[s,s]))},place,'Site · '+definitions.agent[0],v=>{place=v;draw()}))]:[]
  }
  return id==='site'?[picked(select({count:'Plus nombreux',name:'Alphabétique',...(base.known('error',rows)?{error:'Plus d’erreurs'}:{})},order,'Trier les sites',v=>{order=v;draw()}))]:[]
 }
 function graph(item){
  if(item.id==='history')return timeline();
  const {id}=item,only=id==='agent'&&place,seen=only?rows.filter(r=>siteOf(r)===place):rows;
  const title=definitions[id][0]+(only?' · '+place:''),entries=buckets(id,seen),max=Math.max(1,...entries.map(x=>x.n)),count=seen.length;
  const type=select({ring:'Anneau',bar:'Barres',column:'Colonnes'},item.type,'Graphique · '+title,t=>{item.type=t;draw();save()});
  const about=defs.ask(title,()=>[[title,id]],{seen:count,only:only&&['Site de cette carte : '+place],clic:'Le nom ouvre ces postes dans Postes. La case les garde comme filtre.'});
  const field=nx('pa-chart'),card=nx('card',nx('pa-top',nx('pa-title',el('h3','',title),about),nx('pa-picks',...picks(id),type)),field);card.dataset.widget=id;
  if(!count){field.textContent=only&&rows.length?'Aucun poste de ce site dans le filtre.':'Aucun poste dans ce filtre.';return card}
  const column=item.type==='column',ring=item.type==='ring',list=nx(column?'pa-columns':'pa-legend');
  const g=svg('svg',{viewBox:'0 0 128 128',class:'pa-svg','aria-hidden':'true'});
  if(ring){
   g.append(svg('circle',{cx:64,cy:64,r:53,stroke:'var(--wx-grid,#eef3fb)','stroke-width':15}));
   g.append(svg('text',{x:64,y:64,'text-anchor':'middle'},fmt(count)),svg('text',{x:64,y:80,class:'pa-unit','text-anchor':'middle'},count>1?'postes':'poste'));
   field.append(g)
  }
  let offset=0;
  const groups=window.wxCategories,marks=entries.map(v=>({id:JSON.stringify([id,v.label].concat(only||[])),title:title+' · '+v.label,hosts:v.list.map(r=>r.h)}));
  // Cocher redessine la carte. Le focus revient sur la même case.
  const tick=(items,on,again)=>{groups.set(items,on);block.querySelector(again)?.focus({preventScroll:true})};
  entries.forEach((v,i)=>{
   const slot=paint.slot(id,v.label,i),tone=color(slot),pct=v.n/count*100,part=pct.toLocaleString('fr-FR',{maximumFractionDigits:1})+' %',wrong=v.errors?fmt(v.errors)+' en erreur':'';
   const drill=()=>focus(v.list,title+' · '+v.label,v.rest?null:{[id]:v.label,...(only?{site:place}:{})});
   const b=el('button',column?'pa-col':'pa-row'+(ring?'':' long'));b.type='button';b.onclick=drill;b.setAttribute('aria-label',[v.label,fmt(v.n),part,wrong].filter(Boolean).join(' · '));b.style.setProperty('--tone',tone);
   const label=el('span','pa-name'),amount=el('strong','',fmt(v.n));
   label.append(ring?'':paint.mark(slot),v.label);if(wrong)label.append(el('small','',' · '+wrong));
   let arc=null;
   if(ring){
    arc=svg('circle',{cx:64,cy:64,r:53,fill:'none',stroke:tone,'stroke-width':15,pathLength:100,transform:'rotate(-90 64 64)','stroke-dasharray':Math.max(pct*.5,pct-(entries.length===1?0:.6))+' 100','stroke-dashoffset':-offset});
    arc.style.cursor='pointer';arc.onclick=drill;g.append(arc);
    // Un secteur trop mince ne porte pas de forme. Sa légende la garde.
    if(pct>=5){const turn=(offset+pct/2)*Math.PI/50;g.append(paint.stamp(slot,64+53*Math.sin(turn),64-53*Math.cos(turn),9))}
    offset+=pct;b.append(paint.dress(el('i','pa-swatch'),slot),label,amount)
   }else{
    const fill=el('i');fill.style[column?'height':'width']=Math.max(.7,v.n/max*(column?72:100))+'%';
    if(column)b.append(amount,fill,label);else b.append(label,amount,nx('pa-rail',fill))
   }
   const mark=marks[i],check=el('input'),kept=groups.count(mark.id);let held='';
   check.type='checkbox';check.checked=kept!==undefined;check.dataset.category=mark.id;
   if(check.checked&&kept!==v.n){held=postes(kept)+(kept>1?' retenus':' retenu')+' au moment du choix';amount.textContent=fmt(kept)+' / '+fmt(v.n)}
   check.title=['Filtrer les postes',mark.title,held].filter(Boolean).join(' · ');check.setAttribute('aria-label',check.title);
   check.onchange=()=>tick([mark],check.checked,'input[data-category="'+CSS.escape(mark.id)+'"]');
   for(const hit of [b,arc].filter(Boolean)){
    window.wxBulle.hint(hit,()=>[v.label,postes(v.n)+' · '+part,wrong,held,'Clic ou Entrée : ouvrir dans Postes'].filter(Boolean));
    if(arc)for(const [event,wide] of [['pointerenter',19],['focus',19],['pointerleave',15],['blur',15]])hit.addEventListener(event,()=>arc.setAttribute('stroke-width',wide))
   }
   list.append(column?nx('pa-option',b,check):nx('pa-option',check,b))
  });
  // Flèches, Début et Fin passent d’une catégorie à l’autre. Entrée ouvre ses postes.
  list.onkeydown=e=>{
   const all=[...list.querySelectorAll('button')],i=all.indexOf(e.target),to={ArrowDown:i+1,ArrowRight:i+1,ArrowUp:i-1,ArrowLeft:i-1,Home:0,End:all.length-1}[e.key];
   if(i<0||to===undefined)return;
   e.preventDefault();all[(to+all.length)%all.length].focus()
  };
  field.append(list);
  if(id==='site'){
   const issues=rows.filter(r=>r.h.siteIssue),actions=nx('pa-top',btn('Carte des sites · '+fmt(entries.total),'network',()=>show('Terrain'),'link'));
   if(issues.length)actions.append(btn(fmt(issues.length)+' à vérifier','alert',()=>focus(issues,'Site à vérifier'),'link'));
   card.append(actions)
  }
  const on=marks.filter(m=>groups.count(m.id)!==undefined).length,every=nx('pa-every');
  for(const [text,value,shown] of [['Tout cocher',true,on<marks.length],['Tout décocher',false,on>0]])if(shown){
   const b=btn(text,'',()=>tick(marks,value,'[data-widget="'+id+'"] [data-every]'),'link');b.dataset.every=value;b.setAttribute('aria-label',text+' · '+title);every.append(b)
  }
  card.append(nx('pa-key',el('span','','Sur '+postes(count)+' · Case : filtrer · Nom : ouvrir'),every),within(count));return card
 }
 // Une réponse partielle fait baisser la courbe sans que le parc ait changé. Elle se voit et se dit.
 const PARTIAL='Partiel : le serveur n’a pas tout envoyé.',mesures={...Object.fromEntries(['error','online','offline','upgrade','total'].map(k=>[k,names[k]])),audit:names.auditError};
 function timeline(){
  const pick=select(mesures,metric,'Indicateur de la courbe',m=>{metric=m;draw()});
  const releves=snap.insights?.history||[],all=releves.filter(v=>Number.isFinite(v[metric])&&Number.isFinite(v.time)),series=all.slice(-6);
  const about=defs.ask(definitions.history[0],()=>[['Courbe','history'],[mesures[metric],metric==='audit'?'auditError':metric]],{clic:'Aucun. Chaque point donne son heure et sa valeur au survol ou au clavier.'});
  const card=nx('card pa-trend',nx('pa-top',nx('pa-title',el('h3','',definitions.history[0]),about),pick)),last=series.at(-1);card.dataset.widget='history';
  const read=age({source:'Relevés de la session',scope:'parc entier, avant filtres'}),badge=p=>{const n=el('span','pa-tag','Partiel');n.title=PARTIAL;return p.partial?n:''};
  // Le grand chiffre est celui du relevé affiché. Un point plus ancien reste sur la courbe, avec sa date.
  const now=last===releves.at(-1);
  if(last)card.append(nx('pa-top',el('div','pa-reading',(now?fmt(last[metric]):'–')+' · '+mesures[metric]),now?badge(last):el('small','','Donnée absente du dernier relevé WAPT.')));
  if(series.length<2){card.append(el('small','',!last&&releves.length?base.absent:'Actualisez le parc pour comparer deux relevés réels.'),read);return card}
  const limits=window.wxSupervision?.limits(metric==='audit'?'auditError':metric)||[],high=Math.max(1,...series.map(p=>p[metric]),...limits.map(l=>l.value)),points=series.map((p,i)=>[100*i/(series.length-1),100-100*p[metric]/high]),line=points.map(p=>p.join(',')).join(' ');
  const plot=nx('pa-line'),draws=svg('svg',{viewBox:'0 0 100 100',preserveAspectRatio:'none','aria-hidden':'true'});
  plot.style.setProperty('--tone',color(0));plot.setAttribute('role','group');plot.setAttribute('aria-label',mesures[metric]+', '+series.length+' derniers relevés');
  for(const y of [0,50,100])draws.append(svg('line',{x1:0,x2:100,y1:y,y2:y,stroke:'var(--wx-grid)','stroke-width':1,'vector-effect':'non-scaling-stroke'}));
  draws.append(svg('polygon',{points:'0,100 '+line+' 100,100',fill:color(0),opacity:.09}),svg('polyline',{points:line,stroke:color(0),'stroke-width':2,'vector-effect':'non-scaling-stroke','stroke-linejoin':'round'}));
  plot.append(draws);
  // Les seuils posés dans Supervision, avec leur nombre.
  for(const l of limits){
   const y=100-100*l.value/high,tag=el('span','pa-limit','Seuil '+fmt(l.value));
   draws.append(svg('line',{x1:0,x2:100,y1:y,y2:y,stroke:'var(--danger)','stroke-width':1.5,'stroke-dasharray':'5 4','vector-effect':'non-scaling-stroke'}));tag.title=l.title;tag.style.top=y+'%';plot.append(tag)
  }
  series.forEach((p,i)=>{
   const [x,y]=points[i],pt=el('span'),when=new Date(p.time).toLocaleString('fr-FR');
   pt.style.left=x+'%';pt.style.top=y+'%';pt.style.setProperty('--floor',150*(100-y)/100+'px');pt.tabIndex=0;pt.toggleAttribute('data-partial',!!p.partial);
   pt.setAttribute('role','img');pt.setAttribute('aria-label',[when,mesures[metric]+' '+fmt(p[metric]),p.partial&&PARTIAL].filter(Boolean).join(' · '));
   window.wxBulle.hint(pt,()=>[fmt(p[metric])+' · '+mesures[metric],when,p.partial&&PARTIAL].filter(Boolean));
   pt.append(el('i'),el('b','',fmt(p[metric])),el('time','',dt(p.time)+(p.partial?' · partiel':'')));plot.append(pt)
  });
  const gap=last[metric]-series[0][metric],detail=el('details');detail.append(el('summary','','Voir '+(all.length>6?'les '+fmt(all.length):'ces')+' relevés'));
  for(const p of all.toReversed())detail.append(nx('pa-note',new Date(p.time).toLocaleString('fr-FR')+' · '+fmt(p[metric])+' sur '+fmt(p.total)+' ',badge(p)));
  // Des nombres seulement, prêts pour un tableur. Aucun nom de poste.
  const copy=btn('Copier les relevés','copy',()=>send('Copy',{text:[['Relevé','Réponse',...Object.values(mesures)],...all.map(p=>[new Date(p.time).toLocaleString('fr-FR'),p.partial?'Partielle':'Complète',...Object.keys(mesures).map(k=>p[k]??'')])].map(r=>r.join('\t')).join('\r\n')}),'link');
  copy.id='pa-copy';
  card.append(plot,nx('pa-top',el('span','pa-note',(gap>0?'+':gap?'−':'')+fmt(Math.abs(gap))+' entre le premier et le dernier point'+(all.length>6?' · six derniers relevés sur '+fmt(all.length):'')),copy),detail,read);return card
 }
 function widgets(){
  const info=el('span','pa-note',base.line());info.id='dashLine';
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
  // Ensuite : les données sans lesquelles la ligne est inconnue, pas nulle, puis son écriture dans Postes.
  const rules=[
   ['Incidents joignables','État WAPT ou audit en erreur, poste joignable.',r=>(r.error||auditError(r))&&r.reach==='ok',['error','online']],
   ['Incidents à recontacter','État WAPT ou audit en erreur, poste hors ligne ou connexion non renseignée.',r=>(r.error||auditError(r))&&r.reach!=='ok',['error']],
   ['Mises à jour en attente','Mise à jour annoncée par WAPT, poste joignable.',r=>r.upgrade&&r.reach==='ok',['upgrade','online'],[{scope:'upgrade'},{scope:'online'}]],
   ['Contact à vérifier','Dernier contact absent ou de plus de '+window.wxFormat.plural(days,'jour')+'.',r=>!Number.isFinite(r.contact)||r.contact<old],
   ['Inventaire incomplet','Date du dernier inventaire ou version de l’agent absente.',r=>!r.version||!Number.isFinite(r.inventory)],
   ['Audits à vérifier','Audit en erreur, poste joignable ou non.',auditError,[],[{scope:'auditError'}]],
   ['Sites à vérifier','Site introuvable, nom DNS différent, ou désaccord du nom avec l’unité ou le site AD.',r=>!!r.h.siteIssue]
  ];
  const container=nx('pa-grid duo'),connected=base.known('online',rows);
  const tasks=rules.map(([name,why,test,needs=[],written])=>{const known=needs.every(key=>base.known(key,rows)),result=known?rows.filter(test):[];return {name,why,known,written,result,n:result.length,reach:result.filter(r=>r.reach==='ok').length}});
  // À égalité, l’ordre des règles reste : les incidents avant les vérifications. Une ligne inconnue vient en dernier.
  tasks.sort((a,b)=>b.known-a.known||rank==='reach'&&b.reach-a.reach||b.n-a.n);
  for(const {name,why,known,written,result,n,reach} of tasks){
   const b=el('button','pa-task');b.type='button';b.disabled=!n;if(!known)b.dataset.why=base.absent;
   b.append(el('span','',name),el('strong','',known?fmt(n):'–'),el('small','',why),el('small','pa-reach',!known?base.absent:!n?'':connected?window.wxFormat.plural(reach,'joignable'):'Connexion –'));
   b.onclick=()=>focus(result,name,written);container.append(b)
  }
  const pick=select({reach:'Joignables d’abord',count:'Plus nombreuses d’abord'},rank,'Ordre des priorités',v=>{rank=v;draw()});pick.id='pa-rank';
  const about=defs.ask('Points à traiter',()=>rules.map(([name,why])=>[name,[why]]),{seen:rows.length});
  block.append(nx('card',nx('pa-top',nx('pa-title',el('h3','','Points à traiter'),about),el('span','pa-note',base.line()+' · un poste peut figurer dans plusieurs lignes'),pick),container,within(rows.length)))
 }
 // Un poste absent d’une lecture incomplète n’est pas sorti du parc. Le natif ne compte alors que ce qui est sûr.
 const MANQUE={partial:'Lecture incomplète : des postes apparus ou sortis peuvent manquer.',nameless:'Une fiche n’a ni nom ni UUID sûr : des postes apparus ou sortis peuvent manquer.'};
 function changes(){
  const data=snap.insights||{},items=data.changes||[],gap=data.incomplete?' '+MANQUE[data.incomplete]:'',title=nx('pa-title',el('h3','','Depuis la dernière lecture'),defs.ask('Changements du parc',()=>[['Changements du parc','moves']],{clic:'La ligne montre ses postes. Un nom ouvre sa fiche.'}));
  const card=nx('card',title);block.append(card);
  if(data.initial!==false||!items.length){card.append(el('p','pa-note',data.initial!==false?'Actualisez une seconde fois pour comparer le même parc.':'Aucun changement détecté parmi les identifiants comparables.'+gap));return}
  const scope=select({all:'Tous les changements',...kinds},kind,'Type de changement',v=>{kind=v;list()});scope.id='pa-kind';
  const input=el('input');input.type='search';input.placeholder='Poste, site, version, état…';input.setAttribute('aria-label','Rechercher un changement');input.style.cssText='max-width:270px;flex:1;min-width:130px';input.oninput=()=>list();
  const count=el('strong'),out=nx('pa-change'),more=btn('Voir la suite','down',()=>list(true),'link');
  const index=new Map(snap.hosts.map(h=>[key(h.uuid),h])),hostOf=x=>x.kind==='missing'?null:index.get(key(x.id));
  let shown=40;
  // Une ligne par transition et par site. Un poste modifié sur deux champs figure dans deux lignes.
  function transitions(found){
   const map=new Map(),sums=new Map();
   for(const x of found){
    const host=hostOf(x),site=x.kind==='missing'?x.site||'Site inconnu':host?siteOf(base.normalize(host)):'Site inconnu';
    for(const move of x.fields.length?x.fields.map(f=>f.label+' · '+(f.before||'–')+' → '+(f.after||'–')):[kinds[x.kind]]){
     const id=JSON.stringify([move,site]);sums.set(move,(sums.get(move)||0)+1);
     if(!map.has(id))map.set(id,{move,site,list:[]});map.get(id).list.push(x)
    }
   }
   return [...map.values()].sort((a,b)=>sums.get(b.move)-sums.get(a.move)||a.move.localeCompare(b.move,'fr')||b.list.length-a.list.length||a.site.localeCompare(b.site,'fr'))
  }
  function row({move,site,list}){
   const line=el('details','pa-move'),head=el('summary'),one=list.length===1,who=nx('pa-who');
   const badge=el('span',one?'pa-tag one':'','');badge.textContent=one?'Cas unique':postes(list.length);
   head.append(icon('right'),el('span','',move+(one?' · '+(list[0].name||'Sans nom'):'')),el('small','',site),badge);line.append(head,who);
   line.ontoggle=()=>{
    if(!line.open||who.childElementCount)return;
    const hosts=list.map(hostOf).filter(Boolean);
    if(hosts.length>1)who.append(btn('Ouvrir ces '+postes(hosts.length),'monitor',()=>{if(!locked())window.wxCriteres.ouvrir(null,hosts,move+' · '+site)}));
    for(const x of list.slice(0,60)){
     const host=hostOf(x);
     if(host){const b=btn(x.name||host.name||'Sans nom','',()=>wxSource.open(host),'link');window.wxActions?.bind(b,host);who.append(b)}
     else who.append(el('span','',x.name||'Sans nom'))
    }
    if(list.length>60)who.append(el('span','','et '+fmt(list.length-60)+' autres'))
   };
   return line
  }
  function list(append=false){
   shown=append?shown+40:40;
   const needle=key(input.value),found=items.filter(x=>(kind==='all'||kind===x.kind)&&(!needle||key([x.name,x.site,hostOf(x)&&siteOf(base.normalize(hostOf(x))),...x.fields.flatMap(f=>[f.label,f.before,f.after])].join(' ')).includes(needle)));
   const lines=transitions(found);
   count.textContent=window.wxFormat.plural(found.length,'changement')+(found.length===items.length?'':' sur '+fmt(items.length));more.hidden=lines.length<=shown;
   out.replaceChildren(...lines.slice(0,shown).map(row));if(!found.length)out.append(el('p','pa-note','Aucun changement de ce type.'))
  }
  card.append(el('div','pa-note','Comparaison du parc entier par UUID, regroupée par transition et par site. Un changement de droits peut modifier le périmètre visible.'+gap),nx('pa-top',scope,input,count),out,more,age({scope:'parc entier'}));list()
 }
 const kinds={new:'Apparitions',missing:'Sorties du périmètre',change:'Modifications'};
 // Ce qui a bougé depuis le relevé précédent. Chaque nombre ouvre exactement ces changements.
 function moved(){
  const data=snap?.insights,items=data?.changes||[];
  delta.hidden=!snap||!data||data.initial!==false;delta.replaceChildren();
  if(delta.hidden)return;
  delta.append(el('span','','Depuis la dernière lecture'+(items.length?'':' : aucun changement'+(data.incomplete?' parmi les postes lus les deux fois.':''))));
  for(const [id,one,many] of [['change','poste modifié','postes modifiés'],['new','poste apparu','postes apparus'],['missing','poste sorti du périmètre','postes sortis du périmètre']]){
   const n=items.filter(x=>x.kind===id).length;
   if(!n)continue;
   const b=btn(fmt(n)+' '+(n>1?many:one),'',()=>{kind=id;pane='changes';editing=false;draw();save();tabs.scrollIntoView({block:'nearest'});$('pa-kind')?.focus({preventScroll:true})},'link');
   b.dataset.moved=id;b.title='Voir ces changements dans Évolutions';delta.append(b)
  }
  if(data.incomplete)delta.append(el('span','pa-gap',MANQUE[data.incomplete]));
  delta.append(defs.ask('Changements du parc',()=>[['Changements du parc','moves']],{clic:'Chaque nombre ouvre ses changements dans Évolutions.'}))
 }
 // Première lecture : chaque carte garde sa place et son titre. Aucune valeur n’est inventée.
 function skeleton(){
  const n=charts.filter(c=>c.id!=='history').length;
  tabs.hidden=true;block.hidden=pane!=='charts';
  if(block.hidden)return;
  block.append(nx('pa-grid '+(n===1?'uno':n%2===0?'duo':''),...charts.map(({id})=>{
   const bars=nx('pa-wait',...[92,64,48,30].map(w=>{const i=el('i');i.style.width=w+'%';return i})),card=nx('card'+(id==='history'?' pa-trend':''),el('h3','',definitions[id][0]),nx('pa-chart',bars));
   bars.setAttribute('aria-hidden','true');return card
  })))
 }
 function draw(){
  if(!canPick()){order='count';place=''}
  if(order==='error'&&snap&&!base.known('error',rows))order='count';
  moved();block.setAttribute('aria-busy',String(waiting));
  block.replaceChildren();tabs.hidden=!snap;block.hidden=!snap||pane==='none';
  for(const [id,b] of Object.entries(areas))b.setAttribute('aria-pressed',String(id===pane));
  if(waiting){skeleton();return}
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
 window.addEventListener('wxClear',()=>{snap=null;rows=[];editing=false;place='';kind='all';draw()});
 window.addEventListener('wxFeaturesChanged',()=>{if(snap)draw()});
 window.wxPanorama={definitions,auditError,mesures,wait(on){waiting=on;draw()},render(data,selection,threshold){snap=data;rows=selection;days=threshold;waiting=false;draw()}};
})();
