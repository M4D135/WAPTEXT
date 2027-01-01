;(()=>{
 'use strict';
 // Deux sites, deux dates, deux tableaux ou deux rapports épinglés côte à côte. Lecture seule. Un nombre
 // du relevé affiché ouvre ses postes. Un repère figé n’en ouvre jamais.
 const H=window.wxRegles,V=window.wxSupervision.vues,{number,plural}=window.wxFormat;
 const box=(css,...nodes)=>{const n=el('div',css);n.append(...nodes);return n};
 const press=(text,image,kind,run)=>{const b=button(text,image,kind,()=>{if(!locked()&&!b.disabled)run()});b.type='button';return b};
 const signed=n=>n===null||n===undefined?'–':n?window.wxJours.signed(n):'0';
 const select=(label,options,value,run)=>{const n=el('select');n.setAttribute('aria-label',label);for(const [k,t] of options)n.add(new Option(t,k));n.value=value;n.onchange=()=>run(n.value);const f=el('label','field');f.append(el('span','',label),n);return f};
 const MODES={sites:'Deux sites',dates:'Deux dates',boards:'Deux tableaux',reports:'Deux rapports'};
 let mode='sites',grid=null;const chosen={sites:['',''],boards:['',''],reports:['','']};
 // Garder le choix tant qu’il existe encore, sinon les deux premiers.
 function pair(kind,options){
  const ids=options.map(o=>o[0]),c=chosen[kind];
  if(!ids.includes(c[0]))c[0]=ids[0]??'';if(!ids.includes(c[1])||c[1]===c[0]&&ids.length>1)c[1]=ids.find(id=>id!==c[0])??'';
  return c
 }
 const pickers=(kind,options,names)=>box('sv-fields',...[0,1].map(i=>select(names[i],options,chosen[kind][i],v=>{const c=chosen[kind];if(c[1-i]===v)c[1-i]=c[i];c[i]=v;V.redraw()})));
 const opener=(td,text,hosts,title,filter)=>{
  if(!hosts?.length||V.demo()){td.textContent=text;return}
  const b=press(text,'','link',()=>V.open(hosts,title,filter));b.tabIndex=-1;b.setAttribute('aria-label',text+' · '+title+' · ouvrir dans Postes');td.append(b)
 };
 const empty=(host,title,text)=>host.append(window.wxVide({title,text}));

 function sites(host){
  const now=window.wxJours.current(),names=new Map();
  for(const r of now.rows){const k=str(r.site).trim().toUpperCase();if(k&&!names.has(k))names.set(k,str(r.h.siteName).trim()||r.site)}
  const options=[...names].sort((a,b)=>a[1].localeCompare(b[1],'fr',{numeric:true}));
  if(options.length<2)return empty(host,'Il faut deux sites','Le relevé affiché ne contient pas deux sites métier.');
  const [a,b]=pair('sites',options),M=[...window.wxChaleur.measures],online=window.wxResume.measures.find(m=>m.key==='online');M.unshift(online);
  const c=H.compareSites(now.rows,a,b,M,{now:now.at}),scopes={online:{scope:'online'},...window.wxChaleur.scopes},of=site=>now.rows.filter(r=>str(r.site).trim().toUpperCase()===site);
  const rows=[{key:'total',title:'Effectif',a:{count:c.a.total,known:null},b:{count:c.b.total,known:null}},...c.rows],side=s=>s==='a'?c.a:c.b;
  const show=x=>x.known===null?number(x.count):x.share===null?'–':number(x.count)+' sur '+number(x.known);
  const column=s=>({key:s,title:side(s).title,type:'number',value:r=>r[s].known===null||r[s].share!==null?r[s].count:null,text:r=>show(r[s]),cell(r,td){
   const m=M.find(x=>x.key===r.key),list=of(side(s).key).filter(x=>!m||m.test(x,now.at)===true).map(x=>x.h);
   opener(td,show(r[s]),r[s].known===null||r[s].count?list:[],side(s).title+' · '+r.title,r.key==='total'?[{site:side(s).key}]:scopes[r.key]?[{site:side(s).key},scopes[r.key]]:null)
  }});
  const gap=r=>r.a.known!==null&&(r.a.share===null||r.b.share===null)?null:r.b.count-r.a.count;
  grid=window.wxTableau.list({label:'Comparer deux sites',search:false,rows,columns:[{key:'title',title:'Indicateur',pinned:true,value:r=>r.title,text:r=>r.title},column('a'),column('b'),
   {key:'gap',title:'Écart',type:'number',value:gap,text:r=>signed(gap(r))},{key:'points',title:'Écart en points',type:'number',value:r=>r.points??null,text:r=>r.points===undefined?'':signed(r.points)}]});
  host.append(pickers('sites',options,['Premier site','Second site']),el('p','sv-scope','Relevé affiché du '+window.wxJours.short(now.stamp)+'. L’écart est le second moins le premier. En points, il compare les parts : deux sites de tailles différentes se lisent mieux ainsi.'),grid.root)
 }
 function dates(host){
  const list=window.wxJours.points().filter(p=>!p.loose);
  if(!list.length)return empty(host,'Aucun relevé gardé','Gardez un résumé par jour dans Tendances pour comparer deux dates.');
  // Un repère peut survivre au résumé du matin qu’il a copié : il reste proposé, avec son heure.
  const options=slot=>{const m=window.wxJours.mark(slot),all=m&&!list.some(p=>p.stamp===m.stamp)?[...list,m]:list;return [['',slot==='a'?'Aucun':'Relevé affiché'],...all.map(p=>[p.stamp,p.stamp.slice(0,16)]).reverse()]};
  host.append(box('sv-fields',...['a','b'].map(slot=>select('Repère '+slot.toUpperCase(),options(slot),window.wxJours.mark(slot)?.stamp||'',v=>{if(v!==window.wxJours.mark(slot)?.stamp)window.wxJours.setMark(slot,v||null)}))));
  window.wxJours.compared(host)
 }
 function boards(host){
  const all=V.boards(),options=all.map(b=>[b.id,b.title]);
  if(options.length<2)return empty(host,'Il faut deux tableaux','Créez un second tableau dans la vue Tableau.');
  const [a,b]=pair('boards',options).map(id=>all.find(x=>x.id===id)),lines=new Map();
  // Un même indicateur, avec le même périmètre, se lit sur une seule ligne.
  for(const [side,board] of [['a',a],['b',b]])for(const w of V.readings(board)){const base=w.metric+' '+w.filter;let k=base,i=1;while(lines.get(k)?.[side])k=base+' '+ ++i;lines.set(k,{...lines.get(k)||{title:w.title,scope:w.from.scope,metric:w.metric,filter:w.filter},[side]:w})}
  const rows=[...lines.values()],val=w=>w?w.missing?null:w.value:undefined,text=w=>w===undefined?'Absent du tableau':w.missing||w.value===null?'–':number(w.value);
  const column=(s,board)=>({key:s,title:board.title,type:'number',value:r=>val(r[s])??null,text:r=>text(r[s]),cell(r,td){const w=r[s];if(w?.missing)td.title=w.missing;opener(td,text(w),w&&!w.missing?w.hosts:[],w?.title||'',null)}});
  const gap=r=>r.a&&r.b&&val(r.a)!==null&&val(r.b)!==null?r.b.value-r.a.value:null;
  grid=window.wxTableau.list({label:'Comparer deux tableaux',rows,columns:[{key:'title',title:'Indicateur',pinned:true,value:r=>r.title,text:r=>r.title},{key:'scope',title:'Périmètre',value:r=>r.scope||'',text:r=>r.scope||''},column('a',a),column('b',b),{key:'gap',title:'Écart',type:'number',value:gap,text:r=>r.a&&r.b?signed(gap(r)):''}]});
  host.append(pickers('boards',options,['Premier tableau','Second tableau']),el('p','sv-scope','Les deux tableaux lisent le même relevé, du '+window.wxJours.short(window.wxJours.current().stamp)+', sur le parc entier. Rien n’est modifié. Un indicateur présent des deux côtés, avec le même périmètre, a donc un écart nul.'),grid.root)
 }
 function reports(host){
  const list=V.demo()?[]:window.wxPins.supervision().filter(p=>p.data),options=list.map(p=>[String(p.pin.id),p.pin.title]);
  if(options.length<2)return empty(host,'Il faut deux rapports épinglés et lus','Épinglez-les dans le Tableau de bord, puis chargez-les.');
  const reads=pair('reports',options).map(id=>V.reading({metric:'pin-'+id,title:list.find(p=>String(p.pin.id)===id).pin.title})),[a,b]=reads;
  const lines=new Map([['\u0000',{title:'Total',a:a.missing?null:a.value,b:b.missing?null:b.value}]]);
  reads.forEach((w,i)=>{for(const p of w.missing?[]:w.points){const k=p.label;lines.set(k,{title:k,a:null,b:null,...lines.get(k),[i?'b':'a']:p.value})}});
  const cell=v=>v===null||v===undefined?'–':number(v),gap=r=>r.a===null||r.b===null?null:r.b-r.a;
  grid=window.wxTableau.list({label:'Comparer deux rapports',rows:[...lines.values()],columns:[{key:'title',title:'Catégorie',pinned:true,value:r=>r.title,text:r=>r.title},{key:'a',title:a.title,type:'number',value:r=>r.a,text:r=>cell(r.a)},{key:'b',title:b.title+(b.title===a.title?' (second)':''),type:'number',value:r=>r.b,text:r=>cell(r.b)},{key:'gap',title:'Écart',type:'number',value:gap,text:r=>signed(gap(r))}]});
  const facts=box('cp-facts');for(const w of reads)facts.append(box('',el('strong','',w.title),el('small','',w.missing||[w.caption,w.from.time?'lu le '+window.wxFormat.date(w.from.time,{relative:false}):'date inconnue'].filter(Boolean).join(' · '))));
  const same=!a.missing&&!b.missing&&a.caption.split(' · ')[0]===b.caption.split(' · ')[0]&&a.from.time===b.from.time;
  host.append(pickers('reports',options,['Premier rapport','Second rapport']),facts,...(same?[]:[el('p','note warning','Dates ou périmètres différents. L’écart est un calcul simple, pas une évolution.')]),grid.root)
 }
 function draw(host){
  grid=null;
  const tabs=box('sv-tools');tabs.setAttribute('role','group');tabs.setAttribute('aria-label','Que comparer');
  for(const [id,title] of Object.entries(MODES)){const b=press(title,'',id===mode?'soft':'link',()=>{mode=id;V.redraw()});b.dataset.compare=id;b.setAttribute('aria-pressed',String(id===mode));b.setAttribute('aria-label',title);tabs.append(b)}
  const card=box('card jr-card',box('sv-head',el('h2','','Comparer'),tabs));host.append(card);({sites,dates,boards,reports})[mode](card)
 }
 V.add({id:'comparer',title:'Comparer',icon:'copy',feature:'compareBoards',draw,print:()=>({title:'Comparer · '+MODES[mode],sections:grid?[{title:'',...grid.grid.matrix()}]:[]})});
 document.head.append(el('style','','.cp-facts{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(260px,100%),1fr));gap:10px}.cp-facts>div{padding:9px 12px;border:1px solid var(--line);border-radius:10px;min-width:0}.cp-facts small{display:block;margin-top:3px;overflow-wrap:anywhere}'))
})();
