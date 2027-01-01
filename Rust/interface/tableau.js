;(()=>{
 'use strict';
 // Un seul tableau pour toute la console. Il trie, dessine, se parcourt au clavier et se copie.
 // Il ne connaît ni les postes ni WAPT : l’écran qui l’emploie garde ses données, ses filtres et ses gestes.
 // Seules les lignes visibles existent dans la page. Dix mille fiches coûtent donc autant que cent.
 const node=(tag,cls='',text='')=>{const n=document.createElement(tag);if(cls)n.className=cls;if(text!=='')n.textContent=text;return n};
 const collator=new Intl.Collator('fr',{numeric:true,sensitivity:'base'});
 const num=new Intl.NumberFormat('fr-FR').format;
 const blank=v=>v===null||v===undefined||v===''||typeof v==='number'&&!Number.isFinite(v);
 const clamp=(n,a,b)=>Math.min(b,Math.max(a,n));
 const SIZES=[0,25,50,100,250],SIDE=[240,900],MIN=48,MAX=1600,AUTO=300,TICK=38;
 // Au-dessous de ce nombre, toutes les lignes sont dessinées : la hauteur peut alors varier d’une ligne à l’autre.
 const WHOLE=120,SPARE=10;
 class Group{constructor(key,label,rows,open){Object.assign(this,{key,label,rows,open})}}
 document.head.append(node('style','',[
  '.tw{display:grid;gap:8px;min-width:0}.tw-holder{overflow:auto;scrollbar-width:thin;border:1px solid var(--line);border-radius:9px;max-height:var(--tw-height,max(260px,calc(100vh - 295px)));overflow-anchor:none}',
  '.tw-holder:focus-visible{outline:2px solid var(--wx-accent,#2767ed);outline-offset:1px}',
  '.tw table{border-collapse:separate;border-spacing:0;text-align:left;font-size:12px;font-variant-numeric:tabular-nums;table-layout:fixed}',
  '.tw :is(td,th){padding:var(--tw-pad,5px) 8px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;border-bottom:1px solid var(--line);background:var(--surface);color:var(--ink)}',
  '.tw th{position:sticky;top:0;z-index:2;background:var(--wx-raised,var(--wx-soft));font-weight:600}.tw tbody tr:last-child>td{border-bottom:0}',
  '.tw .tw-tick{padding:min(4px,var(--tw-pad,5px)) 0;text-align:center;overflow:visible}.tw .tw-pin{position:sticky;z-index:1}.tw th.tw-pin{z-index:3}.tw .tw-edge{box-shadow:1px 0 var(--line)}',
  '.tw tbody tr{cursor:pointer}.tw tbody tr:hover>td{background:var(--wx-soft)}.tw tbody tr.tw-on>td{background:var(--wx-hover)}',
  '.tw tbody tr:focus-visible{outline:2px solid var(--wx-accent,#2767ed);outline-offset:-2px}.tw tbody tr.tw-active{scroll-margin-block:4px}.tw tbody tr.tw-active>td:first-child{box-shadow:inset 3px 0 var(--wx-accent,#2767ed)}',
  // Une cellule figée passe au-dessus du contour de sa ligne : elle le redessine, sa bordure du bas comprise.
  '.tw{--tw-line:inset 0 2px var(--wx-accent,#2767ed),inset 0 -1px var(--wx-accent,#2767ed)}.tw tbody tr:focus-visible>.tw-pin{box-shadow:var(--tw-line);border-color:var(--wx-accent,#2767ed)}.tw tbody tr.tw-active:focus-visible>td:first-child{box-shadow:inset 3px 0 var(--wx-accent,#2767ed),var(--tw-line)}',
  '.tw .tw-num{text-align:right}.tw .tw-fill{padding:0}.tw input[type=checkbox]{cursor:pointer;vertical-align:middle}.tw input:disabled{cursor:default}',
  '.tw .tw-head{display:flex;align-items:center;gap:4px;justify-content:space-between;min-width:0}.tw .tw-head .tw-sort{min-width:0;flex:1;justify-content:start;text-align:left;border:0;padding:0;min-height:22px;background:none;color:var(--secondary);font-size:12px;box-shadow:none}',
  '.tw .tw-sort span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.tw th[aria-sort] .tw-sort{color:var(--blue)}',
  '.tw .tw-grip{position:absolute;right:0;top:0;bottom:0;width:7px;cursor:col-resize;touch-action:none}.tw .tw-grip:hover,.tw .tw-grip.tw-on{background:var(--wx-accent,#2767ed);opacity:.45}',
  '.tw th.tw-before{box-shadow:inset 3px 0 var(--wx-accent,#2767ed)}.tw th.tw-after{box-shadow:inset -3px 0 var(--wx-accent,#2767ed)}.tw th.tw-moving{opacity:.55}',
  '.tw .tw-space>td{padding:0;border:0;background:none;height:0}.tw .tw-group>td{background:var(--wx-soft);font-weight:600;position:sticky;left:0}',
  '.tw .tw-group button{border:0;background:none;color:var(--ink);padding:0 4px;min-height:22px;font-weight:600;box-shadow:none}.tw .tw-empty{padding:22px;text-align:center;color:var(--secondary);font-size:13px}.tw .tw-empty:has(>.wx-vide){padding:0}@media(max-height:680px){.tw .wx-vide>svg{display:none}}',
  '.tw-pager{display:flex;flex-wrap:wrap;align-items:center;gap:7px;font-size:12px;color:var(--secondary)}.tw-pager select{width:auto}.tw-pager input{width:63px;text-align:center}.tw-pager [data-step="-1"] svg{transform:rotate(180deg)}',
  '.tw-columns{display:grid;gap:9px;font-size:13px}.tw-columns ol{list-style:none;margin:0;padding:0;display:grid;grid-template-columns:repeat(auto-fill,minmax(235px,1fr));gap:3px 12px}.tw-columns li{display:flex;align-items:center;gap:6px;min-width:0}',
  '.tw-columns li label{flex:1;min-width:0;display:flex;gap:7px;align-items:center}.tw-columns li label span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.tw-columns li button{min-height:24px;padding:1px 7px;font-size:12px}',
  '.tw-list{display:grid;gap:8px;min-width:0}.tw-tools [hidden]{display:none!important}.tw-tools{display:flex;flex-wrap:wrap;align-items:center;gap:6px;font-size:12px;color:var(--secondary)}.tw-tools input[type=search]{flex:1 1 190px;max-width:340px;min-height:30px;font-size:12px;padding:5px 9px}.tw-tools>[role=status]{margin-right:auto;font-variant-numeric:tabular-nums}.tw-tools select{width:auto;max-width:100%;min-height:30px;font-size:12px;padding:5px 9px}.tw-tools button{min-height:28px;padding:3px 10px;font-size:12px}.tw-tools>.tw-columns{flex-basis:100%;padding:9px 11px;border:1px solid var(--line);border-radius:9px}',
  '.tw .tw-funnel{flex:none;width:22px;min-height:22px;padding:0;border:0;background:none;box-shadow:none;color:var(--secondary);opacity:.65}.tw .tw-funnel svg{width:12px;height:12px}.tw .tw-funnel:is(:hover,:focus-visible,[aria-pressed=true]){opacity:1}.tw .tw-funnel[aria-pressed=true]{color:var(--wx-accent,#2767ed);background:var(--wx-soft);border-radius:6px}',
  '#wxTableFilter{width:min(430px,calc(100vw - 24px))}#wxTableFilter .tw-values{max-height:min(38vh,300px);overflow:auto;border:1px solid var(--line);border-radius:9px;padding:3px;scrollbar-width:thin}#wxTableFilter .tw-values label{display:flex;align-items:center;gap:9px;padding:5px 8px;border-radius:6px;font-size:13px;cursor:pointer}#wxTableFilter .tw-values label:hover{background:var(--wx-hover,#eaf2ff)}#wxTableFilter .tw-values span{flex:1;min-width:0;overflow-wrap:anywhere}#wxTableFilter .tw-values small{color:var(--secondary)}',
  // Une liste courte montre ses phrases entières : un motif d’échec ne se devine pas derrière trois points.
  '.tw.tw-wrap tbody td{white-space:normal;overflow-wrap:anywhere;vertical-align:top}.tw.tw-sheet.tw-wrap tbody td{white-space:pre-line;vertical-align:baseline}',
  // Une vue de Rust garde ses cellules : boutons, dates et formulaires passent à la ligne au lieu d’être coupés.
  '.ws-out .ws-scroll>.tw{--tw-height:47vh}.ws-out .ws-scroll>.tw :is(td,th){padding-inline:8px}.ws-out .ws-scroll:has(>.tw){overflow:visible;max-height:none;border:0;padding:0}.tw.tw-own tbody td{white-space:normal;overflow:visible;overflow-wrap:anywhere}.tw:is(.tw-own,.tw-sheet) tbody tr{cursor:default}',
  // Le nom d’une ligne ouvre sa fiche. Sur deux lignes, il casserait le calcul de la hauteur des longues listes.
  '.tw.tw-sheet td>.link{display:block;max-width:100%;padding-inline:0;text-align:start;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}'
 ].join('\n')));
 // Un tableau qui le demande retrouve ses colonnes, ses largeurs, son tri et ses pages au prochain lancement.
 // Tous partagent une seule préférence. Une écriture refusée ne se retente pas à chaque clic de la séance.
 const kept=new Map();let saved={},timer=0,refused=false;
 function remember(id,layout){
  saved={...saved,[id]:layout};
  if(!refused){clearTimeout(timer);timer=setTimeout(()=>window.wxSaveStyle?.({tables:saved}),500)}
 }
 window.addEventListener('wxPrefs',({detail})=>{
  if(!detail||!Object.hasOwn(detail,'tables'))return;
  clearTimeout(timer);saved={...detail.tables};
  for(const [id,api] of kept)api.recall(saved[id])
 });
 window.addEventListener('wxTablesSaved',e=>{refused=!e.detail});
 const fold=v=>String(v).normalize('NFD').replace(/\p{M}/gu,'').toLocaleLowerCase('fr');
 const busy=()=>typeof locked==='function'&&locked();
 const lines=n=>num(n)+(n<2?' ligne':' lignes');
 function funnel(){
  const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg'),path=document.createElementNS(ns,'path');
  svg.setAttribute('viewBox','0 0 24 24');svg.setAttribute('aria-hidden','true');path.setAttribute('d','M4 5H20L14 12.5V19L10 17V12.5Z');
  for(const [k,v] of Object.entries({fill:'none',stroke:'currentColor','stroke-width':'2','stroke-linejoin':'round'}))path.setAttribute(k,v);
  svg.append(path);return svg
 }
 // Une seule fenêtre de filtre pour tous les tableaux. Rien ne change dans la liste avant « Appliquer ».
 const MOST=200;let asked=null;
 function filterWindow(title,found,now,done){
  asked??=document.body.appendChild(Object.assign(node('dialog'),{id:'wxTableFilter'}));
  const form=node('form','dialog-content stack'),head=node('h2','','Filtrer · '+title),say=node('small');
  const text=node('input'),field=node('label','field'),box=node('div','tw-values'),foot=node('div','actions');
  head.id='wxTableFilterTitle';asked.setAttribute('aria-labelledby',head.id);
  text.type='search';text.value=now?.text||'';text.placeholder='Une partie du texte';field.append(node('span','','Contient'),text);
  box.setAttribute('role','group');box.setAttribute('aria-label','Valeurs de la colonne');say.setAttribute('role','status');
  // Rien de coché vaut tout : une liste vide n’aide personne.
  const picked=new Set(now?.values||[]);
  const list=()=>{
   const q=fold(text.value.trim()),match=found.filter(([v])=>picked.has(v)||fold(v).includes(q));
   box.replaceChildren(...match.slice(0,MOST).map(([v,n])=>{
    const line=node('label'),tick=node('input');tick.type='checkbox';tick.checked=picked.has(v);
    tick.onchange=()=>{if(tick.checked)picked.add(v);else picked.delete(v)};
    line.append(tick,node('span','',v||'Non renseigné'),node('small','',num(n)));return line
   }));
   box.hidden=!match.length;
   say.textContent=!found.length?'Valeurs non proposées. Écrivez le texte cherché.':match.length>MOST?'Les '+MOST+' premières valeurs sur '+num(match.length)+'. Écrivez une partie du texte pour voir les autres.':match.length?'Cochez une ou plusieurs valeurs, ou laissez tout décoché.':'Aucune valeur ne contient ce texte.'
  };
  text.oninput=list;list();
  const act=(label,cls,run)=>{const b=node('button',cls,label);b.type='button';b.onclick=run;foot.append(b);return b};
  const end=v=>{asked.close();done(v)};
  act('Appliquer','',null).type='submit';form.onsubmit=e=>{e.preventDefault();const q=text.value.trim();end(q||picked.size?{text:q,values:picked.size?[...picked]:null}:null)};
  if(now)act('Supprimer ce filtre','outline',()=>end(null));
  act('Annuler','link',()=>asked.close());
  form.append(head,field,box,say,foot);asked.replaceChildren(form);asked.showModal();text.focus()
 }
 let pen=null;
 function measure(text,font){
  pen??=document.createElement('canvas').getContext('2d');
  if(!pen)return text.length*6.6;
  pen.font=font;return pen.measureText(text).width
 }
 const layoutSort=l=>l&&l.sort;
 function create(o){
  const whole=o.line?Infinity:WHOLE,id=o.id||'wxTable',columns=new Map(o.columns.map(c=>[c.key,c]));
  // Une colonne « only » n’existe que dans certaines vues. Elle suit les colonnes figées et ne s’enregistre pas.
  const passing=o.columns.filter(c=>c.only),keys=o.columns.filter(c=>!c.only).map(c=>c.key),usable=k=>columns.has(k)&&(!columns.get(k).only||columns.get(k).only());
  const groups=new Map((o.groups||[]).map(g=>[g.key,g]));
  // tunable : l’écran peut couper le choix des colonnes. Elles restent alors comme elles sont, sans groupe, et se trient encore.
  const tunable=()=>o.tunable?.()!==false;
  const name=(n,suffix)=>{n.id=id+suffix;return n};
  const text=(c,r)=>{const v=c.text?c.text(r):c.value?.(r);return blank(v)?'':String(v)};
  const value=(c,r)=>c.value?c.value(r):text(c,r);
  // Une présentation enregistrée par une autre version peut citer des colonnes inconnues ou en oublier.
  function normal(raw){
   const v=raw&&typeof raw==='object'?raw:{},list=a=>Array.isArray(a)?a.filter((k,i)=>keys.includes(k)&&a.indexOf(k)===i):[];
   const order=list(v.order);
   for(const [i,k] of keys.entries())if(!order.includes(k))order.splice(Math.min(i,order.length),0,k);
   const first=keys.find(k=>columns.get(k).pinned);
   if(first){order.splice(order.indexOf(first),1);order.unshift(first)}
   let hidden=Array.isArray(v.hidden)?list(v.hidden):keys.filter(k=>columns.get(k).hidden);
   // Une colonne arrivée depuis l’enregistrement garde son réglage de départ.
   if(Array.isArray(v.hidden)&&Array.isArray(v.order))hidden.push(...keys.filter(k=>columns.get(k).hidden&&!v.order.includes(k)&&!hidden.includes(k)));
   hidden=hidden.filter(k=>!columns.get(k).pinned);
   if(hidden.length===keys.length)hidden=hidden.slice(1);
   const widths={};
   for(const [k,w] of Object.entries(v.widths&&typeof v.widths==='object'?v.widths:{}))
    if(keys.includes(k)&&Number.isFinite(w))widths[k]=clamp(Math.round(w),MIN,MAX);
   const side=v.aside&&Number.isFinite(v.aside.width)?{aside:{width:clamp(Math.round(v.aside.width),SIDE[0],SIDE[1]),open:v.aside.open===true}}:{};
   const key=usable(v.sort?.key)&&!hidden.includes(v.sort.key)?v.sort.key:keys.includes(o.sort?.key)&&!hidden.includes(o.sort.key)?o.sort.key:order.find(k=>!hidden.includes(k));
   const from=[v.sort,o.sort].find(s=>s?.key===key),back=!keys.includes(key)&&v.sort?.back;
   return {order,hidden,widths,sort:{key,order:from?.order===-1?-1:1,...(back?{back}:{})},
    group:groups.has(v.group)?v.group:'',size:SIZES.includes(v.size)?v.size:SIZES.includes(o.size)?o.size:0,...side}
  }
  // Une colonne de passage trie le temps d’être là. back garde le tri d’avant : lui seul s’enregistre, et il revient quand elle part.
  const lasting=l=>keys.includes(l.sort.key)?l.sort:normal({...l,sort:l.sort.back||null}).sort;
  // own : la présentation de l’utilisateur, mise de côté tant qu’une vue prête la sienne.
  let layout=normal(o.layout||o.remember&&saved[id]),own=null,data=[],base=[],view=[],entries=[],page=1,active=-1,anchor=null,rowHeight=30;
  let shown={a:0,b:0,from:0},drawn=new Map(),auto=new Map(),ranks=new Map(),closed=new Set(),frame=0,sized=new Map(),room=0;
  // natural : l’ordre reçu tient tant que personne n’a trié.
  let sorted=!o.natural||!!layoutSort(o.layout||o.remember&&saved[id]);
  const root=node('div','tw'),holder=name(node('div','tw-holder'),'Holder'),table=name(node('table'),'Table');
  const cols=node('colgroup'),thead=node('thead'),head=node('tr'),body=node('tbody'),empty=node('div','tw-empty');
  const spaceTop=node('tr','tw-space'),spaceEnd=node('tr','tw-space');
  for(const s of [spaceTop,spaceEnd]){s.setAttribute('aria-hidden','true');s.append(node('td'))}
  holder.tabIndex=0;holder.setAttribute('role','region');holder.setAttribute('aria-label',o.label);
  table.setAttribute('aria-label',o.label);table.setAttribute('role','grid');if(o.check)table.setAttribute('aria-multiselectable','true');empty.hidden=true;empty.setAttribute('role','status');
  thead.append(head);table.append(cols,thead,body);holder.append(table,empty);root.append(holder);
  const all=node('input');all.type='checkbox';name(all,'PageToggle');
  const visible=()=>{
   const list=layout.order.filter(k=>!layout.hidden.includes(k)).map(k=>columns.get(k)),more=passing.filter(c=>c.only());
   if(more.length)list.splice(list.findLastIndex(c=>c.pinned)+1,0,...more);
   return list
  };
  const bounds=()=>layout.size?[(page-1)*layout.size,Math.min(entries.length,page*layout.size)]:[0,entries.length];
  const pages=()=>layout.size?Math.max(1,Math.ceil(entries.length/layout.size)):1;
  const save=()=>{
   const clean=structuredClone(own||layout);clean.sort=lasting(clean);
   if(!sorted)delete clean.sort;
   if(o.remember)remember(id,clean);
   o.onLayout?.(clean)
  };
  // Ce que l’écran montre de la présentation suit aussi un rappel silencieux.
  const shape=()=>o.onShape?.(structuredClone(layout));

  // Rang de chaque valeur, calculé une fois par colonne et par jeu de données. Trier ensuite compare deux nombres.
  function rank(c){
   let map=ranks.get(c.key);
   if(map)return map;
   const raw=new Map();for(const r of data){const v=value(c,r);raw.set(r,blank(v)?null:v)}
   const distinct=[...new Set(raw.values())].filter(v=>v!==null);
   distinct.sort((a,b)=>typeof a==='number'&&typeof b==='number'?a-b:collator.compare(String(a),String(b)));
   const at=new Map();let n=-1,previous;
   for(const v of distinct){
    if(n<0||typeof v!==typeof previous||(typeof v==='number'?v!==previous:collator.compare(v,previous)))n++;
    at.set(v,n);previous=v
   }
   map=new Map();for(const [r,v] of raw)map.set(r,v===null?null:at.get(v));
   ranks.set(c.key,map);return map
  }
  // Filtres de colonnes : ils s’ajoutent au résultat que l’écran a préparé et ne sortent jamais de lui.
  const filters=new Map(),known=new Map();let needle='';
  // shown : ce que l’écran affiche quand la copie garde la valeur reçue.
  const seen=(c,r)=>c.shown?c.shown(r)||'':text(c,r);
  const passes=(f,t)=>(!f.values||f.values.includes(t))&&(!f.text||fold(t).includes(f.text));
  // Tout ce que dit une ligne, mot affiché et valeur reçue, colonnes masquées comprises.
  const allOf=r=>{
   let t=known.get(r);
   if(t===undefined)known.set(r,t=fold([...columns.values()].filter(c=>!c.act).map(c=>text(c,r)+' '+seen(c,r)).join(' ')));
   return t
  };
  const sift=skip=>{
   const list=[...filters].filter(([k])=>k!==skip&&usable(k)).map(([k,f])=>[columns.get(k),{...f,text:fold(f.text)}]);
   const terms=fold(needle).split(/\s+/).filter(Boolean);
   if(!list.length&&!terms.length)return [...base];
   return base.filter(r=>list.every(([c,f])=>passes(f,seen(c,r)))&&terms.every(t=>allOf(r).includes(t)))
  };
  function narrow(){view=sift();page=1;holder.scrollTop=0;active=-1;anchor=null;refill()}
  function askFilter(c){
   const found=new Map();
   if(!c.secret?.())for(const r of sift(c.key)){const t=seen(c,r);found.set(t,(found.get(t)||0)+1)}
   filterWindow(c.title,[...found].sort(([a],[b])=>!b-!a||collator.compare(a,b)),filters.get(c.key),f=>{
    if(f)filters.set(c.key,f);else filters.delete(c.key);
    narrow();head.querySelector('th[data-column="'+CSS.escape(c.key)+'"] .tw-funnel')?.focus({preventScroll:true})
   })
  }
  function funnelOf(c){
   const b=node('button','link tw-funnel'),f=filters.get(c.key),title='Filtrer '+c.title;
   b.type='button';b.append(funnel());b.setAttribute('aria-pressed',String(!!f));b.setAttribute('aria-haspopup','dialog');b.setAttribute('aria-label',title);
   b.title=f?title+' · '+[f.text&&'contient '+f.text,f.values&&f.values.map(v=>v||'Non renseigné').join(', ')].filter(Boolean).join(' · '):title;
   b.onclick=()=>{if(!busy())askFilter(c)};return b
  }
  const groupKey=(g,r)=>{const v=g.value(r);return blank(v)?'':String(v)};
  function arrange(){
   if(!usable(layout.sort.key))layout.sort=lasting(layout);
   const main=rank(columns.get(layout.sort.key)),tie=columns.get(o.tie)||columns.get(keys[0]),second=tie.key===layout.sort.key?null:rank(tie);
   const order=layout.sort.order,top=o.first?new Set(view.filter(o.first)):null;
   if(sorted||top?.size)view.sort((a,b)=>{
    if(top?.size&&top.has(a)!==top.has(b))return top.has(a)?-1:1;
    if(!sorted)return 0;
    const x=main.get(a)??null,y=main.get(b)??null;
    // Une valeur absente reste en fin de liste dans les deux sens : elle ne vaut ni zéro ni le plus ancien.
    if(x===null||y===null){if(x!==y)return x===null?1:-1}
    else if(x!==y)return order*(x-y);
    return second?(second.get(a)??Number.MAX_VALUE)-(second.get(b)??Number.MAX_VALUE):0
   });
   const g=tunable()?groups.get(layout.group):null;
   if(!g){entries=view;return}
   const by=new Map();
   for(const r of view){const k=groupKey(g,r);if(!by.has(k))by.set(k,[]);by.get(k).push(r)}
   entries=[];
   for(const k of [...by.keys()].sort((a,b)=>!a-!b||collator.compare(a,b))){
    const open=!closed.has(k);
    entries.push(new Group(k,k?g.label?.(k,by.get(k))||k:'Non renseigné',by.get(k),open));
    if(open)for(const r of by.get(k))entries.push(r)
   }
  }
  function widthOf(c){
   if(layout.widths[c.key])return layout.widths[c.key];
   if(auto.has(c.key))return auto.get(c.key);
   const font=getComputedStyle(table).font||'12px sans-serif',longest=c.sample?[].concat(c.sample):[];
   if(!c.sample)for(const r of data){
    const t=text(c,r);
    if(longest.length<5||t.length>longest[0].length){longest.push(t);longest.sort((a,b)=>a.length-b.length);if(longest.length>5)longest.shift()}
   }
   const w=Math.ceil(Math.max(measure(c.title+' ↓','600 '+font)+(o.heading||o.filter?46:26),...longest.map(t=>measure(t,(c.strong?'600 ':'')+font)+(c.extra||0)+20)));
   const v=clamp(w,c.min||MIN,c.max||AUTO);if(data.length)auto.set(c.key,v);
   return v
  }
  // Tant qu’aucune largeur n’a été choisie, les colonnes se partagent la place. Ensuite, chacune garde la sienne et le vide reste à droite.
  const exact=()=>Object.keys(layout.widths).length>0;
  function share(){
   const list=visible(),base=list.map(widthOf),free=holder.clientWidth-(o.check?TICK:0);let sum=base.reduce((a,b)=>a+b,0);
   // Une courte liste plie ses dates si cela fait tenir une colonne de plus dans le cadre.
   if(sum>free&&!exact()&&root.classList.contains('tw-wrap')){
    const spare=list.map((c,i)=>c.fold?Math.max(0,base[i]-c.fold):0),whole=sum-spare.reduce((a,b)=>a+b,0)<=free;let at=0;
    for(const i of list.keys()){if(whole||i<list.length-1&&at<free){const cut=Math.min(spare[i],Math.max(0,sum-free));base[i]-=cut;sum-=cut}at+=base[i]}
   }
   let left=free;room=holder.clientWidth;
   sized=new Map(list.map((c,i)=>{
    const w=exact()||free<=sum?base[i]:i===list.length-1?left:Math.floor(base[i]*free/sum);
    left-=w;return [c.key,w]
   }));
   span()
  }
  function span(){
   const sum=[...sized.values()].reduce((a,b)=>a+b,o.check?TICK:0);
   table.style.width=exact()?'max(100%,'+sum+'px)':sum+'px'
  }
  function pins(){
   const out=[];let left=o.check?TICK:0;
   for(const c of visible()){if(!c.pinned)break;out.push([c.key,left]);left+=sized.get(c.key)}
   // Sur une petite fenêtre, une colonne figée cacherait celles qu’on fait défiler.
   return new Map(holder.clientWidth&&left>holder.clientWidth*.55?[]:out)
  }
  function fit(){
   if(holder.clientWidth===room)return;
   if(exact())room=holder.clientWidth;else share();
   const held=pins();
   // La colonne se libère ou se fige de nouveau : les lignes sont à refaire.
   if(!!head.querySelector('[data-pin]')!==held.size>0){redraw();return}
   if(exact())return;
   for(const col of cols.children)if(col.dataset.column)col.style.width=sized.get(col.dataset.column)+'px';
   for(const [k,left] of held)for(const n of table.querySelectorAll('[data-pin="'+CSS.escape(k)+'"]'))n.style.left=left+'px'
  }
  const freeze=()=>{layout.widths={...layout.widths,...Object.fromEntries(sized)}};
  function frameHead(){
   share();
   const list=visible(),held=pins(),tuned=tunable(),old=head.contains(document.activeElement)?document.activeElement.closest('th'):null;
   const kept=old?.dataset.column,rank=old?[...old.querySelectorAll('button')].indexOf(document.activeElement):0;
   cols.replaceChildren();head.replaceChildren();
   if(o.check){
    const c=node('col');c.style.width=TICK+'px';cols.append(c);
    const th=node('th','tw-tick tw-pin');th.scope='col';th.style.left='0';th.append(all);head.append(th)
   }
   for(const c of list){
    const col=node('col');col.style.width=sized.get(c.key)+'px';col.dataset.column=c.key;cols.append(col);
    const th=node('th');th.scope='col';th.dataset.column=c.key;
    if(held.has(c.key)){th.classList.add('tw-pin','tw-edge');th.dataset.pin=c.key;th.style.left=held.get(c.key)+'px'}
    const sort=node('button','link tw-sort'),caption=node('span','',c.title);sort.type='button';sort.append(caption);
    const on=sorted&&layout.sort.key===c.key;
    if(on){th.setAttribute('aria-sort',layout.sort.order===1?'ascending':'descending');caption.textContent=c.title+(layout.sort.order===1?' ↑':' ↓')}
    sort.setAttribute('aria-label','Trier par '+c.title);if(tuned)sort.setAttribute('aria-keyshortcuts','Alt+ArrowLeft Alt+ArrowRight');
    sort.title=c.title+(c.help?' · '+c.help:'')+'\nCliquez pour trier.'+(tuned&&!c.pinned&&!c.only?' Glissez pour déplacer.':'');
    sort.onclick=()=>{if(!sort.dataset.dragged)api.sort(c.key,on?-layout.sort.order:1);delete sort.dataset.dragged};
    const box=node('div','tw-head');box.append(sort);
    const extra=o.heading?.(c.key,th)||o.filter&&c.filter!==false&&funnelOf(c);if(extra)box.append(extra);
    th.append(box);head.append(th);if(!tuned)continue;
    const grip=node('span','tw-grip');grip.title='Glissez pour changer la largeur. Double-clic pour l’ajuster.';
    th.append(grip);drag(sort,th,c);resize(grip,c,col)
   }
   const fill=exact();
   if(fill){cols.append(node('col'));const td=node('td','tw-fill');td.setAttribute('aria-hidden','true');head.append(td)}
   if(kept){const again=head.querySelectorAll('th[data-column="'+CSS.escape(kept)+'"] button');(again[rank]||again[0])?.focus({preventScroll:true})}
   table.setAttribute('aria-colcount',String(list.length+(o.check?1:0)));
   for(const s of [spaceTop,spaceEnd])s.firstChild.colSpan=list.length+(o.check?1:0)+Number(fill)
  }
  function resize(grip,c,col){
   grip.ondblclick=e=>{e.stopPropagation();delete layout.widths[c.key];auto.delete(c.key);redraw();save();shape()};
   grip.onpointerdown=e=>{
    if(e.button)return;
    e.preventDefault();e.stopPropagation();
    const start=e.clientX,from=sized.get(c.key),total=[...sized.values()].reduce((a,b)=>a+b,o.check?TICK:0);let next=from;
    grip.setPointerCapture(e.pointerId);grip.classList.add('tw-on');
    grip.onpointermove=m=>{next=clamp(from+m.clientX-start,MIN,MAX);col.style.width=next+'px';table.style.width=total+next-from+'px'};
    const end=done=>{
     grip.onpointermove=grip.onpointerup=grip.onpointercancel=null;grip.classList.remove('tw-on');
     if(next===from){if(!exact())span()}
     else if(done){freeze();layout.widths[c.key]=Math.round(next);redraw();save();shape()}
     // Geste interrompu par le système : la colonne reprend sa largeur.
     else redraw()
    };
    grip.onpointerup=()=>end(true);grip.onpointercancel=()=>end(false)
   }
  }
  function drag(sort,th,c){
   sort.onkeydown=e=>{
    if(!e.altKey||e.ctrlKey||e.metaKey||!['ArrowLeft','ArrowRight'].includes(e.key))return;
    e.preventDefault();e.stopPropagation();
    const side=e.key==='ArrowLeft'?-1:1;
    if(e.shiftKey){freeze();layout.widths[c.key]=clamp(sized.get(c.key)+16*side,MIN,MAX);redraw();save();shape()}
    else{
     const list=visible().map(x=>x.key),to=list[list.indexOf(c.key)+side];
     if(to)api.moveColumn(c.key,to,side>0)
    }
   };
   if(c.pinned)return;
   sort.onpointerdown=e=>{
    if(e.button)return;
    const start=e.clientX;let target=null,after=false;
    const clear=()=>{for(const x of head.children)x.classList.remove('tw-before','tw-after','tw-moving')};
    const move=m=>{
     if(!target&&Math.abs(m.clientX-start)<7)return;
     sort.dataset.dragged='1';clear();th.classList.add('tw-moving');
     target=[...head.children].find(x=>{const b=x.getBoundingClientRect();return x.dataset.column&&m.clientX>=b.left&&m.clientX<b.right})||target||th;
     const b=target.getBoundingClientRect();after=m.clientX>b.left+b.width/2;
     if(target!==th)target.classList.add(after?'tw-after':'tw-before')
    };
    const end=u=>{
     window.removeEventListener('pointermove',move);window.removeEventListener('pointerup',end);window.removeEventListener('pointercancel',end);clear();
     if(u.type==='pointerup'&&target&&target!==th)api.moveColumn(c.key,target.dataset.column,after);
     // Le clic qui suit un déplacement ne doit pas trier. Sans clic, l’indication ne doit pas survivre.
     setTimeout(()=>delete sort.dataset.dragged,0)
    };
    window.addEventListener('pointermove',move);window.addEventListener('pointerup',end);window.addEventListener('pointercancel',end)
   }
  }
  function build(i,list,held){
   const e=entries[i],tr=o.line?.(e)||node('tr');
   tr.setAttribute('aria-rowindex',String(i+2));tr.dataset.index=String(i);tr.tabIndex=i===active?0:-1;tr.classList.toggle('tw-active',i===active);
   if(e instanceof Group){
    tr.classList.add('tw-group');
    const td=node('td'),b=node('button','link',(e.open?'▾ ':'▸ ')+e.label+' · '+num(e.rows.length));
    b.type='button';b.setAttribute('aria-expanded',String(e.open));td.colSpan=list.length+(o.check?1:0)+Number(exact());
    b.onclick=()=>{if(e.open)closed.add(e.key);else closed.delete(e.key);refill()};
    if(o.check){
     const cb=node('input');cb.type='checkbox';cb.setAttribute('aria-label','Sélectionner le groupe '+e.label);
     cb.onchange=()=>o.check.change(e.rows.filter(o.check.allowed),cb.checked);td.append(cb,' ');tr._check=cb
    }
    td.append(b);tr.append(td);return tr
   }
   if(o.check){
    const td=node('td','tw-tick tw-pin'),cb=node('input');td.style.left='0';
    cb.type='checkbox';cb.setAttribute('aria-label','Sélectionner '+(o.rowLabel?.(e)||'cette ligne'));cb.disabled=!o.check.allowed(e);cb.tabIndex=-1;
    let extend=false;cb.onclick=x=>{extend=x.shiftKey;x.stopPropagation()};
    cb.onchange=()=>{check(i,cb.checked,extend);extend=false};
    td.onclick=x=>x.stopPropagation();td.append(cb);tr.append(td);tr._check=cb
   }
   for(const c of list){
    const td=o.part?.(e,c.key)||node('td',c.type==='number'?'tw-num':'');
    if(o.part){td.hidden=false;td.classList.remove('tw-pin','tw-edge');td.style.left='';delete td.dataset.pin}
    if(held.has(c.key)){td.classList.add('tw-pin','tw-edge');td.dataset.pin=c.key;td.style.left=held.get(c.key)+'px'}
    if(c.cell)c.cell(e,td,tr);
    else if(!o.part){const t=text(c,e);td.textContent=t||'–';if(t)td.title=c.hint?.(e)||t}
    tr.append(td)
   }
   if(o.part){
    // Une colonne masquée reste dans la page : sa saisie part avec le formulaire, comme avant.
    tr.querySelector(':scope>.tw-fill')?.remove();
    for(const k of layout.order)if(!list.some(c=>c.key===k)){const td=o.part(e,k);td.hidden=true;tr.append(td)}
   }
   if(exact()){const td=node('td','tw-fill');td.setAttribute('aria-hidden','true');tr.append(td)}
   tr.onclick=x=>{
    activate(i,false);
    if(x.defaultPrevented)return;
    if(o.rangeClick?.(x)&&o.check?.allowed(e)){
     if(x.shiftKey||x.ctrlKey||x.metaKey){check(i,x.shiftKey||!o.check.has(e),x.shiftKey);return}
     anchor=e
    }
    o.open?.(e,x)
   };
   // Le clic droit désigne aussi la ligne, avant que son menu ne s’ouvre.
   tr.oncontextmenu=()=>{if(i!==active)activate(i,false)};
   o.decorate?.(e,tr);
   tr.tabIndex=i===active?0:-1;
   return tr
  }
  function check(i,on,extend){
   const e=entries[i],from=extend&&anchor!==null?entries.indexOf(anchor):-1;
   const list=from<0?[e]:entries.slice(Math.min(from,i),Math.max(from,i)+1).filter(r=>!(r instanceof Group));
   if(from<0)anchor=e;
   o.check.change(list.filter(o.check.allowed),on)
  }
  function draw(force){
   const [from,to]=bounds(),count=to-from,view=holder.clientHeight||600;
   let a=0,b=count;
   if(count>whole){
    const top=Math.max(0,holder.scrollTop);
    a=clamp(Math.floor(top/rowHeight)-SPARE,0,Math.max(0,count-1));b=Math.min(count,Math.ceil((top+view)/rowHeight)+SPARE)
   }
   if(!force&&a===shown.a&&b===shown.b&&from===shown.from){position();return}
   const list=visible(),held=pins(),next=new Map(),focused=document.activeElement?.closest?.('.tw tbody tr'),inside=!!focused&&body.contains(focused);
   // Un tri ou un relevé neuf déplace la ligne courante : le curseur la suit, il ne reste pas au même rang sur une autre.
   const was=!inside?-1:focused.classList.contains('tw-active')?active:Number(focused.dataset.index);
   for(let i=from+a;i<from+b;i++)next.set(i,!force&&drawn.get(i)||build(i,list,held));
   // Le curseur ne doit pas retomber sur la page quand sa ligne sort de la zone dessinée.
   if(inside&&!next.has(was))holder.focus({preventScroll:true});
   const out=[];
   if(a){spaceTop.firstChild.style.height=a*rowHeight+'px';out.push(spaceTop)}
   for(const [i,tr] of next){out.push(tr);const more=o.after?.(entries[i]);if(more)out.push(more)}
   if(b<count){spaceEnd.firstChild.style.height=(count-b)*rowHeight+'px';out.push(spaceEnd)}
   if(o.line){
    const on=new Set(entries.slice(from,to));
    for(const r of data){const tr=o.line(r);tr.hidden=!on.has(r);if(tr.hidden)out.push(tr)}
   }
   // Une ligne gardée reste dans la page. Détacher la dernière pendant que le curseur s’y trouve viderait le tableau un
   // instant, et la liste repartirait du début.
   const keep=new Set(out);let at=body.firstChild;
   for(const n of out){while(at&&!keep.has(at))at=at.nextSibling;if(n===at)at=at.nextSibling;else body.insertBefore(n,at)}
   for(const n of [...body.children])if(!keep.has(n))n.remove();
   drawn=next;shown={a,b,from};
   if(was>=0&&next.has(was)&&document.activeElement!==next.get(was)&&!next.get(was).contains(document.activeElement))next.get(was).focus({preventScroll:true});
   marks();position()
  }
  function position(){
   const [from,to]=bounds(),count=to-from;
   if(!count){o.onPosition?.({first:0,last:0,total:view.length});return}
   let first=from+1,last=to;
   if(count>whole||holder.scrollHeight>holder.clientHeight+1){
    const top=holder.scrollTop,height=Math.max(1,holder.clientHeight-thead.offsetHeight);
    // Une ligne compte dès que sa moitié se voit. En bout de course, la dernière est toujours annoncée.
    const end=top+holder.clientHeight>=holder.scrollHeight-2;
    first=from+clamp(Math.round(top/rowHeight)+1,1,count);last=end?to:from+clamp(Math.round((top+height)/rowHeight),first-from,count)
   }
   if(entries!==view){const rows=n=>{let k=0;for(let i=0;i<n;i++)if(!(entries[i] instanceof Group))k++;return k};first=rows(first-1)+1;last=rows(last);if(last<first)first=last}
   o.onPosition?.({first,last,total:view.length})
  }
  function marks(){
   if(!o.check)return;
   for(const [i,tr] of drawn){
    const e=entries[i],cb=tr._check;if(!cb)continue;
    if(e instanceof Group){
     const able=e.rows.filter(o.check.allowed),n=able.reduce((s,r)=>s+Number(o.check.has(r)),0);
     cb.checked=!!able.length&&n===able.length;cb.indeterminate=n>0&&n<able.length;cb.disabled=!able.length;continue
    }
    cb.checked=o.check.has(e);tr.classList.toggle('tw-on',cb.checked);tr.setAttribute('aria-selected',String(cb.checked))
   }
   const able=scope().filter(o.check.allowed),n=able.reduce((s,r)=>s+Number(o.check.has(r)),0);
   all.checked=!!able.length&&n===able.length;all.indeterminate=n>0&&n<able.length;all.disabled=!able.length;
   all.title=layout.size?'Cocher ou décocher cette page':'Cocher ou décocher tous les résultats';all.setAttribute('aria-label',all.title)
  }
  const scope=()=>{const [a,b]=bounds();return entries.slice(a,b).filter(e=>!(e instanceof Group))};
  all.onchange=()=>o.check.change(scope().filter(o.check.allowed),all.checked);
  function settle(){
   // La hauteur réelle dépend de la densité et du zoom. Une seule reprise suffit : elle est la même pour toutes les fiches.
   const lines=[...drawn.values()].filter(x=>x.offsetHeight),tr=lines.find(x=>!x.classList.contains('tw-group'))||lines[0];
   if(!tr)return;
   const h=tr.getBoundingClientRect().height;
   if(h&&Math.abs(h-rowHeight)>.2){rowHeight=h;if(bounds()[1]-bounds()[0]>whole)draw(true);else position()}
  }
  function redraw(){
   // Avant la première donnée, un tableau caché ne se mesure pas : demander sa largeur ferait mettre en page toute l’application.
   if(table.hidden&&!drawn.size&&!head.children.length)return;
   frameHead();draw(true);settle()
  }
  function refill(kept=entries[active]??null){
   arrange();page=clamp(page,1,pages());
   active=kept instanceof Group?entries.findIndex(e=>e instanceof Group&&e.key===kept.key):entries.indexOf(kept);
   const nothing=!entries.length;
   empty.hidden=!nothing;table.hidden=nothing&&!filters.size&&!(typeof o.keepHead==='function'?o.keepHead():o.keepHead);
   // La même carte reste en place : la reposer ferait perdre le focus de son bouton.
   if(nothing){const n=o.empty?.();if(!(n instanceof Node)||n!==empty.firstChild)empty.replaceChildren(n instanceof Node?n:document.createTextNode(n||'Aucune ligne à afficher.'))}
   table.setAttribute('aria-rowcount',String(entries.length+1));
   redraw();for(const p of pagers)p();
   if(ready)o.onView?.(view)
  }
  function activate(i,focus=true){
   if(!entries.length)return;
   i=clamp(i,0,entries.length-1);
   if(layout.size&&(i<(page-1)*layout.size||i>=page*layout.size)){page=Math.floor(i/layout.size)+1;holder.scrollTop=0;active=i;draw(true);for(const p of pagers)p()}
   const old=drawn.get(active);if(old){old.tabIndex=-1;old.classList.remove('tw-active')}
   active=i;
   const [from,to]=bounds();
   if(to-from>whole){
    const top=(i-from)*rowHeight,room=holder.clientHeight-thead.offsetHeight;
    if(top<holder.scrollTop)holder.scrollTop=top;
    else if(top+rowHeight>holder.scrollTop+room)holder.scrollTop=top+rowHeight-room;
    draw()
   }
   const tr=drawn.get(i);if(!tr)return;
   tr.tabIndex=0;tr.classList.add('tw-active');
   if(focus){
    tr.focus({preventScroll:true});
    if(to-from<=whole){
     const box=tr.getBoundingClientRect(),h=holder.getBoundingClientRect(),top=h.top+thead.offsetHeight;
     if(box.top<top)holder.scrollTop-=top-box.top;else if(box.bottom>h.bottom)holder.scrollTop+=box.bottom-h.bottom+2
    }
    // Sur une petite fenêtre, le tableau dépasse du bas de l’écran : la page suit la ligne parcourue.
    tr.scrollIntoView({block:'nearest'})
   }
   const e=entries[i];o.onActive?.(e instanceof Group?null:e)
  }
  holder.addEventListener('scroll',()=>{if(!frame)frame=requestAnimationFrame(()=>{frame=0;draw()})},{passive:true});
  holder.addEventListener('keydown',e=>{
   if(e.defaultPrevented||e.isComposing)return;
   const tr=e.target.closest?.('tbody tr'),onRow=tr&&e.target===tr;
   if(!onRow&&e.target!==holder)return;
   // Au retour d’un menu, le curseur peut être sur une autre ligne que la dernière parcourue : les touches visent la ligne entourée.
   if(onRow&&Number(tr.dataset.index)!==active)activate(Number(tr.dataset.index),false);
   const mod=e.ctrlKey||e.metaKey;
   if(mod&&!e.altKey&&!e.shiftKey&&e.key.toLowerCase()==='c'&&!String(getSelection()||'')&&(o.onCopy||o.filter)){e.preventDefault();if(o.onCopy)o.onCopy(api.chosen());else api.copy();return}
   if(mod&&!e.altKey&&!e.shiftKey&&e.key.toLowerCase()==='a'&&o.check){e.preventDefault();o.check.change(view.filter(o.check.allowed),true);return}
   if(e.altKey||mod)return;
   const step=Math.max(1,Math.floor((holder.clientHeight-thead.offsetHeight)/rowHeight)-1),at=active<0?bounds()[0]-1:active;
   const to={ArrowDown:at+1,ArrowUp:Math.max(0,at-1),PageDown:at+step,PageUp:at-step,Home:0,End:entries.length-1}[e.key];
   if(to!==undefined){
    e.preventDefault();
    const before=active;activate(to);
    if(e.shiftKey&&o.check&&before>=0&&['ArrowDown','ArrowUp'].includes(e.key)){
     if(anchor===null)anchor=entries[before];
     const row=entries[active];if(!(row instanceof Group)&&o.check.allowed(row)){const list=[entries[before],row].filter(r=>!(r instanceof Group)&&o.check.allowed(r));o.check.change(list,true)}
    }
    return
   }
   const row=entries[active];
   if(!onRow||!row)return;
   if(row instanceof Group){
    if(['Enter',' ','ArrowRight','ArrowLeft'].includes(e.key)){
     e.preventDefault();const open=e.key==='ArrowRight'||e.key!=='ArrowLeft'&&!row.open;
     if(open)closed.delete(row.key);else closed.add(row.key);refill();activate(active)
    }
    return
   }
   if(e.key===' '){e.preventDefault();if(o.check&&o.check.allowed(row))check(active,!o.check.has(row),e.shiftKey)}
   else if(e.key==='Enter'){e.preventDefault();o.open?.(row,e)}
   else if(e.key==='ArrowRight'&&o.onAside){e.preventDefault();o.onAside(row,true)}
   else if(e.key==='ArrowLeft'&&o.onAside){e.preventDefault();o.onAside(row,false)}
  });
  const resized=()=>{if(holder.offsetParent&&entries.length){fit();draw();settle()}};
  // Des lignes qui passent à la ligne changent la hauteur en changeant de largeur : le faire à l’image suivante évite une boucle.
  if(window.ResizeObserver)new ResizeObserver(()=>{if(o.wrap||o.line)requestAnimationFrame(resized);else resized()}).observe(holder);
  const pagers=[];let ready=false;
  const clean=s=>s.replace(/[\t\r\n]+/g,' ').trim();
  const api={
   root,holder,table,
   get rows(){return data},get view(){return view},get layout(){return structuredClone(layout)},get page(){return page},get pages(){return pages()},
   get columns(){return visible().map(c=>({key:c.key,title:c.title}))},
   get sorted(){return sorted},
   get active(){const e=entries[active];return e&&!(e instanceof Group)?e:null},
   // Nouveau jeu complet. Les rangs, largeurs et repères du précédent n’ont plus de sens.
   // keep : le même écran relu. La page et la hauteur restent où elles étaient, et twin rend la ligne courante du nouveau jeu.
   setData(rows,{view:shown=rows,keep=false,twin}={}){
    const top=holder.scrollTop,current=keep&&api.active;
    if(!keep){filters.clear();needle=''}
    known.clear();
    data=[...rows];if(o.wrap)root.classList.toggle('tw-wrap',data.length<=WHOLE);base=[...shown];ranks.clear();view=sift();auto.clear();anchor=null;
    if(!keep){closed.clear();page=1;holder.scrollTop=0}
    refill(current&&twin?.(current)||null);
    if(keep&&holder.scrollTop!==top){holder.scrollTop=top;draw()}
   },
   // Résultat d’un filtre sur le même jeu : le tri se réapplique sans recalcul.
   setView(rows,{keep=false}={}){base=[...rows];view=sift();anchor=null;if(!keep){page=1;holder.scrollTop=0;active=-1}refill()},
   // Des valeurs ont changé dans les mêmes objets.
   update(){ranks.clear();known.clear();auto.clear();view=sift();refill()},
   refresh:marks,
   sort(key,order=1){
    if(!columns.has(key))return;
    const back=keys.includes(key)?null:lasting(layout);
    sorted=true;layout.sort={key,order:order===-1?-1:1,...(back?{back}:{})};page=1;holder.scrollTop=0;refill();save();o.onSort?.(key,layout.sort.order)
   },
   setLayout(next,quiet=false){if(o.natural&&quiet)sorted=!!layoutSort(next);layout=normal(next);page=1;refill();if(!quiet)save();shape()},
   resetLayout(){api.setLayout({size:layout.size,aside:layout.aside})},
   // Une vue prête ses colonnes le temps d’être affichée. Ce qu’on y règle ne remplace pas celles de l’utilisateur,
   // que lend(null) rend telles quelles.
   lend(next){
    if(!next&&!own)return false;
    if(next){own??=layout;layout=normal({...next,aside:own.aside})}else{layout=own;own=null}
    closed.clear();page=1;refill();shape();return true
   },
   get lent(){return !!own},
   recall(next){if(own)own=normal(next);else api.setLayout(next,true)},
   // Le volet d’à côté appartient à l’écran : une vue ne l’ouvre ni ne le ferme.
   side(width,open){layout.aside={width:clamp(Math.round(width),SIDE[0],SIDE[1]),open};if(own)own.aside=layout.aside;save()},
   resetWidths(){layout.widths={};auto.clear();redraw();save();shape()},
   showColumn(key,on){
    if(!columns.has(key)||columns.get(key).pinned)return false;
    const hidden=new Set(layout.hidden);if(on)hidden.delete(key);else hidden.add(key);
    if(hidden.size>=keys.length)return false;
    api.setLayout({...layout,hidden:[...hidden]});return true
   },
   moveColumn(key,to,after){
    if(key===to||!columns.has(key)||!columns.has(to)||columns.get(key).pinned)return false;
    const order=layout.order.filter(k=>k!==key);order.splice(order.indexOf(to)+Number(!!after),0,key);
    const next=normal({...layout,order});
    if(String(next.order)===String(layout.order))return false;
    api.setLayout(next);return true
   },
   groupBy(key){closed.clear();api.setLayout({...layout,group:key})},
   go(n){page=clamp(Math.floor(Number(n))||1,1,pages());holder.scrollTop=0;active=-1;draw(true);settle();for(const p of pagers)p()},
   // La ligne dessinée d’une fiche, ou rien si elle est plus haut ou plus bas.
   element(row){return drawn.get(entries.indexOf(row))||null},
   focus(row){const i=!entries.length?-1:row===undefined?Math.max(0,active):entries.indexOf(row);if(i>=0)activate(i);return i>=0},
   // Amène une ligne au milieu de la zone visible, sans la cocher ni prendre le curseur.
   reveal(row){
    let i=entries.indexOf(row);
    // Elle attend dans un groupe replié : l’ouvrir suffit, sans toucher au filtre.
    if(i<0&&view.includes(row)){closed.delete(groupKey(groups.get(layout.group),row));refill();i=entries.indexOf(row)}
    if(i<0)return false;
    activate(i,false);
    const tr=drawn.get(i);
    if(tr){const b=tr.getBoundingClientRect(),h=holder.getBoundingClientRect(),middle=(h.top+thead.offsetHeight+h.bottom)/2;holder.scrollTop+=b.top+b.height/2-middle;draw()}
    return true
   },
   // Les cases cochées si elles existent, sinon la ligne active, sinon rien.
   chosen(){const picked=o.check?view.filter(o.check.has):[];return picked.length?picked:api.active?[api.active]:[]},
   // Une colonne de boutons n’a rien à copier ni à exporter.
   matrix(rows=view){const list=visible().filter(c=>!c.act);return {columns:list.map(c=>c.title),rows:rows.map(r=>list.map(c=>clean(text(c,r))))}},
   text(rows=view){const m=api.matrix(rows);return [m.columns,...m.rows].map(l=>l.join('\t')).join('\r\n')},
   get filters(){return [...filters].map(([k,f])=>[k,{...f}])},
   get search(){return needle},
   setFilters(list,search=''){needle=search;filters.clear();for(const [k,f] of list)if(columns.has(k))filters.set(k,f);narrow()},
   // Les lignes cochées s’il y en a, sinon tout le résultat : ce qui est à l’écran est ce qui part.
   lines(){const picked=o.check?view.filter(o.check.has):[];return picked.length?picked:view},
   copy(rows){
    const list=rows||(api.active&&holder.contains(document.activeElement)&&!api.lines().some(r=>o.check?.has(r))?[api.active]:api.lines());
    if(list.length)window.send?.('Copy',{text:api.text(list)},{direct:true,reply:r=>window.notice?.(r.ok?lines(list.length)+(list.length>1?' copiées':' copiée')+' avec les colonnes affichées.':r.error,r.ok?'ok':'error')})
   },
   // Barre commune : le compte, les filtres, les colonnes, la copie et l’export.
   tools({count,search}={}){
    const bar=node('div','tw-tools'),say=node('span'),panel=api.columnPanel();say.setAttribute('role','status');panel.hidden=true;
    const act=(label,suffix,run,cls='outline')=>{const b=name(node('button',cls,label),suffix);b.type='button';b.setAttribute('aria-label',label+' · '+o.label);b.onclick=()=>{if(!busy())run()};return b};
    const clear=act('Effacer les filtres','Clear',()=>{filters.clear();if(field)needle='';narrow();holder.focus({preventScroll:true})},'link');
    const setup=act('Colonnes','Setup',()=>{panel.hidden=!panel.hidden;setup.setAttribute('aria-expanded',String(!panel.hidden))});
    setup.setAttribute('aria-expanded','false');setup.setAttribute('aria-controls',panel.id);
    const copy=act('Copier','Copy',()=>api.copy(api.lines())),csv=act('Enregistrer en CSV…','Csv',()=>{if(window.wxFeatures?.can('tableExport')!==false)window.send?.('ExportTable',{...api.matrix(api.lines()),...perimeter()})});
    csv.classList.add('tw-export');
    // Une liste déjà filtrée par son écran dit ce qu’elle couvre. Les filtres du tableau s’y ajoutent.
    const perimeter=()=>{const said=table.dataset.perimeter,n=api.lines().length;return said?{perimeter:said+(n<data.length?' · '+num(n)+' sur '+lines(data.length):'')}:{}};
    const field=search?name(node('input'),'Search'):null;
    if(field){field.type='search';field.placeholder=search===true?'Rechercher dans toutes les colonnes…':search;field.setAttribute('aria-label','Rechercher · '+o.label);field.oninput=()=>{needle=field.value;narrow()}}
    const update=()=>{
     if(field&&field.value!==needle)field.value=needle;
     say.textContent=count?.(view.length,data.length)??(view.length===data.length?lines(data.length):num(view.length)+' sur '+lines(data.length));
     clear.hidden=!filters.size&&!(field&&needle);copy.disabled=csv.disabled=!view.length;bar.hidden=!data.length
    };
    if(field)bar.append(field);
    bar.append(say,clear,setup,copy,csv,panel);pagers.push(update);update();return bar
   },
   pager(){
    const bar=node('div','tw-pager'),size=name(node('select'),'Size'),n=name(node('input'),'Page'),total=node('span'),label=node('span','','Page');
    size.setAttribute('aria-label','Lignes par page');for(const s of SIZES)size.add(new Option(s?s+' lignes':'Défilement continu',String(s)));
    n.type='number';n.min='1';n.setAttribute('aria-label','Numéro de page');
    const step=(d,key,title)=>{const b=name(node('button','outline'),key);b.type='button';b.dataset.step=String(d);b.title=title;b.setAttribute('aria-label',title);b.append(window.icon?window.icon('right'):node('span','',d<0?'‹':'›'));b.onclick=()=>api.go(page+d);return b};
    const prev=step(-1,'Prev','Page précédente'),next=step(1,'Next','Page suivante');
    size.onchange=()=>{layout.size=Number(size.value);page=1;holder.scrollTop=0;refill();save()};
    n.onchange=()=>api.go(n.value);n.onkeydown=e=>{if(e.key==='Enter')n.blur()};
    const update=()=>{
     size.value=String(layout.size);n.max=String(pages());n.value=String(page);total.textContent='sur '+num(pages());
     prev.disabled=page<=1;next.disabled=page>=pages();for(const x of [prev,label,n,total,next])x.hidden=!layout.size
    };
    bar.append(size,prev,label,n,total,next);pagers.push(update);update();return bar
   },
   columnPanel(){
    const box=name(node('div','tw-columns'),'Columns'),list=node('ol'),reset=node('button','link','Rétablir les colonnes');reset.type='button';
    reset.onclick=()=>api.resetLayout();
    const update=()=>{
     const held=list.contains(document.activeElement)?document.activeElement:null,kept=held?.closest('li').dataset.column,act=held?.dataset.move;
     list.replaceChildren(...layout.order.map((k,i)=>{
      const c=columns.get(k),li=node('li'),label=node('label'),cb=node('input');li.dataset.column=k;
      cb.type='checkbox';cb.checked=!layout.hidden.includes(k);cb.disabled=!!c.pinned||cb.checked&&layout.hidden.length===keys.length-1;
      cb.onchange=()=>api.showColumn(k,cb.checked);label.append(cb,node('span','',c.title));li.append(label);
      if(!c.pinned)for(const [d,sign,title] of [[-1,'↑','Avancer '],[1,'↓','Reculer ']]){
       const b=node('button','link',sign),to=layout.order[i+d];b.type='button';b.dataset.move=String(d);b.title=title+c.title;b.setAttribute('aria-label',b.title);
       b.disabled=!to||!!columns.get(to).pinned;b.onclick=()=>api.moveColumn(k,to,d>0);li.append(b)
      }
      return li
     }));
     if(kept){const li=list.querySelector('li[data-column="'+CSS.escape(kept)+'"]'),b=li?.querySelector(act?'[data-move="'+act+'"]':'input');(b&&!b.disabled?b:li?.querySelector('button:enabled'))?.focus()}
    };
    box.append(list,reset);pagers.push(update);update();return box
   }
  };
  if(o.remember)kept.set(id,api);
  refill();ready=true;return api
 }

 // Une liste courte ou de passage : recherche, barre commune et tableau. Ses colonnes tiennent le temps de la séance.
 let made=0;const seance=new Map();
 function list({rows,search=true,controls=[],...o}){
  const grid=create({id:'wxListe'+(++made),filter:true,natural:true,wrap:true,layout:seance.get(o.label),onLayout:l=>seance.set(o.label,l),empty:()=>rows.length?'Aucune ligne ne correspond aux filtres.':'Aucune donnée disponible.',...o});
  const root=node('div','tw-list'),bar=grid.tools({search});bar.prepend(...controls);root.append(bar,grid.root);grid.setData(rows);
  return {root,grid}
 }

 // Une vue rendue par Rust. Ses lignes et ses cellules d’origine restent dans la page, avec leurs clés, leurs boutons
 // et leurs saisies : le tableau ne fait que les ordonner, les filtrer et les parcourir.
 const FEW=10,acts=/^(actions?|choix|)$/i,views=new Map();
 // Le texte d’une cellule sans l’âge ajouté aux dates. Deux éléments voisins ne se collent pas.
 function words(cell){
  // Une cellule repliée dit sa valeur de tri, pas le nom de son bouton.
  if(cell.dataset.sortValue!==undefined&&cell.querySelector('details'))return cell.dataset.sortValue;
  const copy=cell.cloneNode(true);
  for(const n of copy.querySelectorAll('[data-raw]'))n.textContent=n.dataset.raw;
  for(const n of copy.querySelectorAll('form,svg,textarea,select,.tw-skip'))n.remove();
  for(const n of copy.querySelectorAll('button,p,div,small,span,br,li'))n.after(' ');
  const t=copy.textContent.replace(/\s+/g,' ').trim();return t==='–'?'':t
 }
 const figure=/^[-+]?\d[\d\s\u202f\u00a0]*(?:[.,]\d+)?$/;
 function worth(cell,t){
  const own=cell.dataset.sortValue;if(own!==undefined)return own;
  const time=cell.querySelector('time[datetime]');
  if(time){const at=Date.parse(time.dateTime);if(Number.isFinite(at))return at}
  return figure.test(t)?Number(t.replace(/\s/g,'').replace(',','.')):t
 }
 // small : le tableau garde le tri même court. value : lecture d’une cellule propre à l’écran. search : recherche dans toutes les colonnes.
 function adopt(old,{id,label,small=false,value:read,after,search,scope='',remember:lasting=false,filter=true}={}){
  const heads=[...old.tHead?.rows[0]?.cells||[]],trs=[...old.tBodies[0]?.rows||[]],before=views.get(id),again=before?.scope===scope;
  if(!heads.length||old.tHead.rows.length>1||old.tBodies.length>1||old.tFoot||trs.some(tr=>tr.cells.length!==heads.length||[...tr.cells].some(c=>c.colSpan>1||c.rowSpan>1)))return null;
  if(trs.length<FEW&&!small&&!again)return null;
  const keys=heads.map((h,i)=>'c'+i),titles=heads.map(h=>h.textContent.trim()),act=heads.map((h,i)=>acts.test(titles[i])||h.classList.contains('tw-skip'));
  const rows=trs.map(tr=>{
   const cells=[...tr.cells],r={tr,cells},key=scan(r);
   r.key=tr.dataset.object||tr.querySelector('[data-key]')?.dataset.key||key;return r
  });
  function scan(r){r.said=r.cells.map(words);r.at=r.cells.map((c,i)=>{const v=read?.(c,i,r.said[i]);return v===undefined?worth(c,r.said[i]):v});return r.said.join('|')}
  const held=old.parentElement,name=label||old.getAttribute('aria-label')||old.caption?.textContent||titles.filter(Boolean).join(', ');
  // Les largeurs sont celles que le navigateur aurait choisies pour ces cellules.
  old.style.width='auto';const wide=heads.map(h=>h.offsetWidth),lead=Math.max(0,act.indexOf(false));
  const grid=create({id,label:name,filter,remember:lasting,layout:before?.layout,sort:before?.layout.sort||{key:'',order:1},natural:!before?.sorted,
   line:r=>r.tr,part:(r,k)=>r.cells[Number(k.slice(1))],after:r=>after?.(r.tr),
   columns:keys.map((key,i)=>({key,title:titles[i]||'Action',help:heads[i].title,act:act[i],filter:act[i]?false:undefined,pinned:i<=lead,min:wide[i]||undefined,max:Math.max(wide[i],AUTO),
    value:r=>r.at[i],text:r=>r.said[i]})),
   empty:()=>rows.length?'Aucune ligne ne correspond aux filtres.':'Aucune ligne à afficher.',
   // Une commande repliée ne part pas d’ici : Entrée déplie d’abord la ligne.
   open:(r,e)=>{if(e.type==='keydown')r.tr.querySelector('summary,button:enabled,a')?.click()}});
  grid.root.classList.add('tw-own');for(const c of old.classList)grid.table.classList.add(c);for(const [k,v] of Object.entries(old.dataset))grid.table.dataset[k]=v;
  held.classList.contains('ws-scroll')?held.replaceChildren(grid.root):old.replaceWith(grid.root);
  // Une cellule réécrite par l’écran se relit sans reposer le tableau.
  grid.reread=()=>{rows.forEach(scan);grid.update()};
  grid.root.prepend(grid.tools({search}));grid.setData(rows);follow(id,grid,rows,before,scope);
  return grid
 }
 // La même liste relue garde ses filtres, sa ligne et sa hauteur. Une autre recherche repart entière. scope : l’objet ou la
 // demande dont vient la liste. Deux comptes aux groupes voisins ne partagent pas un filtre.
 function follow(id,grid,rows,before,scope,shelve){
  const keys=new Set(rows.map(r=>r.key)),same=before?.scope===scope&&rows.filter(r=>before.keys.has(r.key)).length*2>=Math.max(rows.length,1);
  let held=false;
  if(same){
   if(before.filters.length||before.search)grid.setFilters(before.filters,before.search);
   const row=rows.find(r=>r.key===before.active);if(row)grid.reveal(row);
   grid.holder.scrollTop=before.top;grid.holder.scrollLeft=before.left;
   // Le curseur ne revient que s’il était dans ce tableau et n’attend nulle part ailleurs.
   if(before.held){held=true;queueMicrotask(()=>{if(grid.root.isConnected&&grid.root.offsetParent&&!busy()&&(typeof focusFree!=='function'||focusFree(grid.root))&&!grid.focus(grid.active||undefined))grid.holder.focus({preventScroll:true})})}
  }
  const state=()=>{
   const now={scope,layout:{...grid.layout,...grid.sorted?{}:{sort:null}},sorted:grid.sorted,filters:grid.filters,search:grid.search,keys,top:grid.holder.scrollTop,left:grid.holder.scrollLeft,active:grid.active?.key,held};
   views.set(id,now);shelve?.({...now,held:false})
  };
  const later=()=>setTimeout(()=>{if(grid.root.isConnected)state()});
  state();for(const e of ['click','keyup','scroll','change','input'])grid.root.addEventListener(e,later,{capture:true,passive:true});
  grid.root.addEventListener('focusin',()=>{held=true;later()});
  // Sans nouvelle cible, le focus s’est perdu avec un écran occupé : il est encore à ce tableau.
  grid.root.addEventListener('focusout',e=>{if(e.relatedTarget&&!grid.root.contains(e.relatedTarget)){held=false;later()}})
 }

 // Une longue liste de Rust, reçue en lignes et non en HTML. Ses boutons gardent leur opération et leur clé : la vue
 // les envoie comme les siens. send(op, clé) : envoi d’une case ou de la touche Entrée. may(op) : cases permises.
 const live=new Map(),TONES=new Set(['ok','warn','bad','blue']);
 window.addEventListener('wxFeaturesChanged',()=>{for(const s of live.values())s.again()});
 // Un relevé retrouvé après un détour par d’autres fiches rend ses filtres et sa ligne. Rust garde quarante relevés et les
 // recompte depuis un à chaque session.
 const shelf=new Map(),SHELF=40;
 for(const e of ['wxLogout','wxCredentialsChanged'])window.addEventListener(e,()=>shelf.clear());
 function sheet(old,{send,may=()=>true}={}){
  let s;try{s=JSON.parse(old.textContent)}catch{old.remove();return null}
  const id=s.id,scope=s.scope||'',void_={t:''},dated=new Set(),counted=new Set(),acting=new Set();
  const rows=s.rows.map(r=>{
   const cells=r.c.map((c,i)=>{if(c===null||c==='')return void_;if(typeof c!=='object')return {t:String(c)};if(c.o)acting.add(i);else if(c.d)dated.add(i);else if(c.n!==undefined)counted.add(i);return c});
   return {id:r.k,cells,object:r.o,picked:!!r.p,key:r.o?[r.o.dn,r.o.name].join('|'):r.k}
  });
  const columns=s.columns.map(([key,title],i)=>({key,title,pinned:i===0,...counted.has(i)?{type:'number'}:{},...acting.has(i)?{strong:true}:{},
   value:r=>{const c=r.cells[i];return c.n??(c.d?Date.parse(c.d):c.t)},text:r=>r.cells[i].d||r.cells[i].t,
   ...dated.has(i)?{extra:70,fold:118,shown:r=>{const c=r.cells[i];return c.d?wxFormat.date(c.d,{relative:false}):c.t}}:{},
   cell(r,td){
    const c=r.cells[i];
    if(c.o){const b=node('button','link',c.t||'–');b.type='button';b.dataset.op=c.o;b.dataset.key=c.k;if(c.h)b.title=c.h;td.append(b)}
    else if(c.d)td.append(wxFormat.dateNode(c.d));
    else if(c.g!==undefined)td.append(node('span','tag'+(TONES.has(c.g)?' '+c.g:''),c.t));
    else{td.textContent=c.t||'–';if(c.t)td.title=c.h||c.t}
   }}));
  let grid,picks;
  // Des commandes de la vue portent sur toute la recherche : le dire dès qu’un filtre de colonne réduit la liste.
  const note=node('small','',s.note||'');note.hidden=true;
  const mine=s.reading&&id+'/'+s.reading,last=views.get(id),held=last?.scope!==scope&&shelf.get(mine)||last;
  const shelve=mine?now=>{shelf.delete(mine);shelf.set(mine,now);if(shelf.size>SHELF)shelf.delete(shelf.keys().next().value)}:undefined;
  function make(place,before){
   picks=!!s.pick&&may(s.pick);
   grid=create({id,label:s.label,columns,wrap:!!s.wrap,filter:true,remember:true,layout:before?.layout,natural:true,rowLabel:r=>r.cells[0].t,empty:()=>'Aucune ligne ne correspond aux filtres.',onView:()=>{note.hidden=!s.note||!grid?.filters.length},
    // Une case suit la réponse de Rust. Un refus la laisse comme elle était.
    ...picks?{check:{has:r=>r.picked,allowed:()=>true,change(list,on){const keys=list.filter(r=>r.picked!==on).map(r=>r.id);if(keys.length&&!busy())send(s.pick,(on?'+':'-')+keys.join(','));grid.refresh();if(list.length===1)grid.focus(list[0])}}}:{},
    open(r,e){const c=r.cells.find(c=>c.o);if(e.type==='keydown'&&c&&!busy())send(c.o,c.k)},
    decorate(r,tr){
     if(r.object){tr.dataset.object=JSON.stringify(r.object);tr.setAttribute('aria-haspopup','menu')}
     // La fiche de cette ligne est ouverte à côté.
     if(r.id===s.at)tr.querySelector('button')?.setAttribute('aria-current','true')
    }});
   grid.root.classList.add('tw-sheet');place.replaceWith(grid.root);
   grid.root.prepend(grid.tools(),note);grid.setData(rows);follow(id,grid,rows,before,scope,shelve)
  }
  make(old,held);
  live.set(id,{
   again(){if(!grid.root.isConnected)live.delete(id);else if(s.pick&&picks!==may(s.pick))make(grid.root,views.get(id))},
   toRow:key=>grid.root.isConnected&&grid.focus(rows.find(r=>r.id===key)||null)
  });
  return grid
 }
 // Rend la main à une ligne, par sa clé de Rust. Faux si elle n’est plus là ou si un filtre la masque.
 const toRow=(id,key)=>!!live.get(id)?.toRow(key);
 window.wxTableau=Object.freeze({create,list,adopt,sheet,toRow})
})();
