;(()=>{
 'use strict';
 // La composition ne contient que des titres, des identifiants et des rectangles.
 // Le relevé ouvert reste le seul fournisseur des valeurs et des graphiques.
 const maxSlides=40, maxItems=20, maxTotal=300;
 const clone=value=>structuredClone(value);
 const limit=(v,min,max)=>Math.round(Math.max(min,Math.min(max,v))*10)/10;
 const count=slides=>slides.reduce((n,s)=>n+s.items.length,0);
 const caption=(s,i)=>s.title.trim()||'Diapo '+(i+1);
 const shortTitle=s=>String(s||'').trim().slice(0,80);
 const blank=(title='')=>({title:shortTitle(title),items:[]});

 // Des bords arrondis séparément évitent les décalages cumulatifs sur la grille.
 function arrange(items){
  const n=items.length;
  if(!n)return;
  const cols=n<=2?n:n<=4?2:n<=9?3:n<=16?4:5;
  const rows=Math.ceil(n/cols);
  const xgap=1.6, ygap=3;
  items.forEach((item,i)=>{
   const row=Math.floor(i/cols), col=i%cols, across=Math.min(cols,n-row*cols);
   const dx=(100+xgap)/across,dy=(100+ygap)/rows;
   const x=limit(col*dx,0,95), y=limit(row*dy,0,95);
   Object.assign(item,{x,y,w:limit((col+1)*dx-xgap-x,5,100-x),h:limit((row+1)*dy-ygap-y,5,100-y)})
  })
 }

 function compose(widgets){
  const groups=new Map(), seen=new Set(), slides=[];
  for(const w of widgets){
   if(seen.has(w.id))continue;
   seen.add(w.id);
   const section=shortTitle(w.section)||'Vue d’ensemble';
   if(!groups.has(section))groups.set(section,[]);
   groups.get(section).push(w)
  }
  for(const [section,group] of groups){
   // Réserver davantage de place aux tableaux et aux séries détaillées.
   let start=0, page=0;
   while(start<group.length){
    const s=blank(section);
    let load=0;
    while(start<group.length){
     const widget=group[start], units=widget.type==='number'?2:widget.type==='table'?6:3;
     if(load+units>12)break;
     load+=units;start++;s.items.push({id:widget.id})
    }
    if(++page>1)s.title=section.slice(0,74)+' · '+page;
    arrange(s.items);slides.push(s)
   }
  }
  if(slides.length>maxSlides||seen.size>maxTotal)throw Error('La proposition dépasse 40 diapos ou 300 placements. Composez les diapos manuellement.');
  return slides.length?slides:[blank('Vue d’ensemble')]
 }

 function node(tag,cls='',...children){
  const el=document.createElement(tag);
  if(cls)el.className=cls;
  el.append(...children);
  return el
 }
 const box=(cls,...children)=>node('div',cls,...children);
 function name(el,label){
  el.setAttribute('aria-label',label);
  el.title=label;
  return el
 }
 const path={
  back:'M19 12H5m7-7-7 7 7 7', undo:'M9 5 4 10l5 5M4 10h10a6 6 0 0 1 0 12h-2',
  redo:'m15 5 5 5-5 5m5-5H10a6 6 0 0 0 0 12h2', play:'M6 4v16l13-8Z',
  add:'M12 5v14M5 12h14', duplicate:'M9 9h12v12H9zM5 15H3V3h12v2',
  remove:'M4 6h16M9 6V3h6v3m3 0-1 15H7L6 6m4 4v7m4-7v7',
  up:'m5 12 7-7 7 7m-7-7v14',down:'m5 12 7 7 7-7m-7 7V5',
  prev:'m15 5-7 7 7 7',next:'m9 5 7 7-7 7',
  save:'M4 3h12l4 4v14H4zM8 3v6h7V3M8 21v-7h8v7',
  export:'M12 3v12m-5-5 5 5 5-5M4 16v5h16v-5', full:'M3 9V3h6m6 0h6v6m0 6v6h-6m-6 0H3v-6',
  grid:'M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z',
  check:'m4 12 5 5L20 6', pages:'M3 4h18v16H3zM9 4v16M3 9h6M3 14h6',
  auto:'M3 18 15 6l3 3L6 21zM12 9l3 3M5 3v5M2.5 5.5h5M19 14v6m-3-3h6'
 };
 function icon(key){
  const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg'),line=document.createElementNS(ns,'path');
  svg.setAttribute('viewBox','0 0 24 24');svg.setAttribute('aria-hidden','true');
  line.setAttribute('d',path[key]);svg.append(line);return svg
 }
 const css=`
#wxPresentation{--paper:var(--surface,#fff);--soft:var(--wx-soft,#eff4fa);--text:var(--ink,#182b43);--sub:var(--secondary,#52677e);--stroke:var(--line,#dce4ef);--act:var(--wx-accent,#165bd3);--hot:var(--wx-hover,#e6efff);--warn:var(--danger,#b02443);
 position:fixed;inset:0;padding:0;margin:auto;width:100vw;height:100dvh;max-width:none;max-height:none;overflow:hidden;border:0;border-radius:0;background:var(--paper);color:var(--text);font:13px/1.4 "Segoe UI Variable","Segoe UI",sans-serif;font-variant-numeric:tabular-nums}
#wxPresentation *{box-sizing:border-box}
#wxPresentation [hidden]{display:none!important}
#wxPresentation :is(input:not([type=checkbox]),select,button){border:1px solid var(--stroke);border-radius:8px;font:inherit;color:var(--text);background:var(--paper);min-width:0;min-height:32px;padding:5px 9px;margin:0}
#wxPresentation :is(input:not([type=checkbox]),select){width:100%;display:block}
#wxPresentation button{cursor:pointer;display:inline-flex;align-items:center;justify-content:center;gap:6px;white-space:nowrap;line-height:1.2;font-weight:600;flex-shrink:0}
#wxPresentation button[disabled]{opacity:.45;cursor:default}
#wxPresentation button:not(:disabled):hover,#wxPresentation button[aria-pressed=true]{color:var(--act);border-color:var(--act);background:var(--hot)}
#wxPresentation button.pr-primary{color:#fff;background:#155bd4;border-color:#155bd4}
#wxPresentation button.pr-primary:not(:disabled):hover{background:#0d46ad;border-color:#0d46ad;color:#fff}
#wxPresentation button.pr-vacant{background:transparent;border-color:transparent}
#wxPresentation button.pr-warn,#wxPresentation .pr-warn{color:var(--warn)}
#wxPresentation button svg{width:16px;height:16px;fill:none;stroke:currentColor;stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round;flex:none}
#wxPresentation :focus-visible{outline:2px solid var(--act);outline-offset:1px}
#wxPresentation .pr-shell{width:100%;height:100%;background:var(--paper);display:grid;grid-template-rows:auto minmax(0,1fr) auto;position:relative}
#wxPresentation .pr-row{display:flex;align-items:center;gap:7px;min-width:0}
#wxPresentation .pr-bar{padding:10px 14px;gap:12px;flex-wrap:wrap;border-bottom:1px solid var(--stroke);justify-content:space-between}
#wxPresentation .pr-bar>.pr-row{max-width:100%}
#wxPresentation .pr-name{min-width:0;flex:1}
#wxPresentation .pr-name b{font-size:15px;display:block}
#wxPresentation .pr-clip{overflow:hidden;text-overflow:ellipsis;white-space:nowrap;min-width:0}
#wxPresentation .pr-muted{font-size:12px;color:var(--sub)}
#wxPresentation .pr-grow{flex:1;min-width:0}
#wxPresentation .pr-actions{overflow:auto;padding:3px;scrollbar-width:thin}
#wxPresentation .pr-actions select{width:auto;flex:none}
#wxPresentation .pr-details{position:absolute;z-index:6;left:12px;top:64px;width:min(510px,calc(100% - 24px));max-height:70%;overflow:auto;white-space:pre-wrap;overflow-wrap:anywhere;border-radius:10px;border:1px solid var(--stroke);box-shadow:0 12px 40px #182f4b29;padding:15px;background:var(--paper);color:var(--text)}
#wxPresentation .pr-work{position:relative;display:grid;grid-template-columns:clamp(166px,15vw,230px) minmax(0,1fr) clamp(244px,21vw,320px);min-height:0}
#wxPresentation .pr-pane{display:flex;flex-direction:column;min-height:0;min-width:0;background:var(--paper);padding:12px;gap:10px;overflow:auto}
#wxPresentation .pr-left{border-right:1px solid var(--stroke)}
#wxPresentation .pr-right{border-left:1px solid var(--stroke)}
#wxPresentation .pr-label{font-size:13px;font-weight:650;letter-spacing:-.15px}
#wxPresentation .pr-left .pr-row{justify-content:space-between;gap:3px}
#wxPresentation .pr-left .pr-row button{flex:1;padding:5px}
#wxPresentation .pr-slides,#wxPresentation .pr-list{min-height:70px;overflow-y:auto;overflow-x:hidden;flex:1;scrollbar-width:thin;padding:3px}
#wxPresentation .pr-mini{display:block;width:100%;padding:6px;margin:0 0 10px;text-align:left;background:transparent;border:1px solid transparent;border-radius:9px}
#wxPresentation .pr-mini[aria-current=page]{border-color:var(--act);background:var(--hot);color:var(--act)}
#wxPresentation .pr-map{position:relative;display:block;aspect-ratio:16/9;background:var(--soft);border:1px solid var(--stroke);border-radius:5px;width:100%;overflow:hidden;margin-bottom:6px}
#wxPresentation .pr-map>span{display:block;position:absolute;inset:15% 4% 8%}
#wxPresentation .pr-map i{position:absolute;background:var(--paper);border:1px solid var(--stroke);border-left:3px solid var(--mark);border-radius:2px}
#wxPresentation .pr-mini>.pr-clip{display:block;font-size:12px}
#wxPresentation .pr-center{background:var(--soft);padding:12px 16px;display:grid;gap:10px;grid-template-rows:auto minmax(0,1fr) auto;min-height:0;min-width:0}
#wxPresentation .pr-canvas{display:grid;place-items:center;container-type:size;min-height:0;min-width:0;overflow:hidden}
#wxPresentation .pr-slide{position:relative;isolation:isolate;width:min(100cqw,177.77778cqh);aspect-ratio:16/9;background:var(--paper);container-type:size;overflow:hidden;border-radius:5px;box-shadow:0 0 0 1px var(--stroke);color:var(--text)}
#wxPresentation .pr-head,#wxPresentation .pr-foot{position:absolute;left:3.3%;right:3.3%;display:flex;align-items:center;gap:1.5cqw}
#wxPresentation .pr-head{top:0;height:12.5%;font-size:2.55cqw;font-weight:680;letter-spacing:-.045em}
#wxPresentation .pr-head:before{content:"";flex:none;width:.44cqw;height:2.7cqw;background:var(--act);border-radius:.25cqw}
#wxPresentation .pr-head>span:last-child{font-size:1.25cqw;color:var(--sub);letter-spacing:0;font-weight:600}
#wxPresentation .pr-foot{bottom:0;height:8%;font-size:1.12cqw;line-height:1.28;color:var(--sub)}
#wxPresentation .pr-foot time{flex:none}
#wxPresentation .pr-area{position:absolute;inset:12.5% 3.3% 8%;touch-action:none}
#wxPresentation .pr-area.pr-dropping{outline:2px dashed var(--act);background:var(--hot)}
#wxPresentation .pr-area.pr-moving{background-image:linear-gradient(to right,var(--stroke) 1px,transparent 1px),linear-gradient(to bottom,var(--stroke) 1px,transparent 1px);background-size:2.5% 2.5%}
#wxPresentation .pr-tile{position:absolute;display:flex;flex-direction:column;background:var(--paper);border:1px solid var(--stroke);border-radius:.8cqw;padding:1.1cqw;gap:.45cqw;box-shadow:0 .25cqw .65cqw #112f4a0b;container-type:size;user-select:none;touch-action:none}
#wxPresentation .pr-tile[tabindex]{cursor:grab}
#wxPresentation .pr-frame{position:absolute;z-index:1;pointer-events:none;outline:2px solid var(--act);border-radius:.8cqw}
#wxPresentation .pr-tile:focus-visible{outline:2px solid var(--act);outline-offset:0}
#wxPresentation .pr-tile b.pr-tile-head{font-size:clamp(6px,min(7.5cqw,16cqh),1.26rem);font-weight:620;line-height:1.25;display:block;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;flex-shrink:0;color:var(--text);pointer-events:none}
#wxPresentation .pr-tile-head:before{content:"";display:inline-block;width:.55em;height:.55em;background:var(--mark);border-radius:50%;margin-right:.5em;vertical-align:.07em}
#wxPresentation .pr-chart{position:relative;min-width:0;min-height:0;flex:1;container-type:size;overflow:hidden;pointer-events:none}
#wxPresentation .pr-ghost{background:var(--soft);border:1px dashed var(--warn);color:var(--warn)}
#wxPresentation .pr-grip{position:absolute;width:10px;height:10px;transform:translate(-50%,-50%);border:1.5px solid var(--act);background:var(--paper);border-radius:3px;pointer-events:auto;touch-action:none}
#wxPresentation .pr-hint{position:absolute;inset:0;display:grid;place-content:center;gap:.8em;text-align:center;border:1px dashed var(--stroke);color:var(--sub);font-size:2cqw;cursor:pointer}
#wxPresentation .pr-hint strong{font-size:2.5cqw;color:var(--text)}
#wxPresentation .pr-tools{justify-content:space-between;flex-wrap:wrap}
#wxPresentation .pr-tools>.pr-row{flex-wrap:wrap}
#wxPresentation .pr-tools label{cursor:pointer}
#wxPresentation .pr-tools input{accent-color:var(--act)}
#wxPresentation .pr-pos{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:5px}
#wxPresentation .pr-pos label{font-size:11px;color:var(--sub)}
#wxPresentation .pr-pos input[type=number]{font-size:12px;min-height:30px;padding:5px 2px 5px 4px;color:var(--text)}
#wxPresentation .pr-inspector{display:grid;gap:8px;border-top:1px solid var(--stroke);padding-top:10px}
#wxPresentation .pr-inspector button{font-size:12px;padding:5px;flex:1}
#wxPresentation .pr-list .pr-widget{width:100%;border:1px solid transparent;text-align:left;justify-content:flex-start;background:transparent;font-size:12px;padding:6px 5px}
#wxPresentation .pr-list .pr-widget>i{background:var(--mark);width:7px;height:7px;flex:none;border-radius:2px}
#wxPresentation .pr-list .pr-widget[aria-pressed=true]{background:var(--hot);border-color:transparent}
#wxPresentation .pr-section{margin:11px 5px 5px;color:var(--sub);font-size:11px;text-transform:uppercase;letter-spacing:.04em;overflow-wrap:anywhere;font-weight:650}
#wxPresentation .pr-section:first-child{margin-top:0}
#wxPresentation .pr-bottom{display:flex;gap:10px;padding:7px 15px;align-items:center;flex-wrap:wrap;border-top:1px solid var(--stroke);font-size:12px;color:var(--sub);line-height:1.35;max-height:21vh;overflow:auto}
#wxPresentation .pr-state{margin-left:auto;max-width:100%;overflow-wrap:anywhere;user-select:text}
#wxPresentation .pr-ask{background:var(--soft);color:var(--text)}
#wxPresentation .pr-ask strong{flex:1}
#wxPresentation .pr-read{background:#091322;position:absolute;inset:0;display:grid;grid-template-rows:minmax(0,1fr) auto}
#wxPresentation .pr-read .pr-slide{border-radius:0;box-shadow:none}
#wxPresentation .pr-read .pr-row{background:var(--paper);padding:7px 12px;justify-content:center;flex-wrap:wrap;max-height:25vh;overflow:auto}
#wxPresentation .pr-read select{width:min(270px,30vw)}
#wxPresentation .pr-read .pr-details{bottom:64px;top:auto}
#wxPresentation .pr-fold{display:none}
@media(max-width:980px){
 #wxPresentation .pr-work{display:block}
 #wxPresentation .pr-center{height:100%;padding:10px}
 #wxPresentation .pr-fold{display:inline-flex}
 #wxPresentation .pr-pane{position:absolute;top:0;bottom:0;z-index:5;width:min(300px,92%);box-shadow:0 10px 30px #10264130;display:none}
 #wxPresentation .pr-left{left:0}
 #wxPresentation .pr-right{right:0}
 #wxPresentation .pr-work[data-panel=pages] .pr-left,#wxPresentation .pr-work[data-panel=widgets] .pr-right{display:flex}
}
@media(max-width:720px){
 #wxPresentation .pr-bar{gap:4px;padding:6px 8px}
 #wxPresentation .pr-bar .pr-actions{flex-basis:100%}
 #wxPresentation .pr-actions button{font-size:12px;padding-inline:6px}
 #wxPresentation .pr-bar .pr-name{flex:1}
 #wxPresentation .pr-name b{font-size:13px}
 #wxPresentation .pr-tools{font-size:12px;gap:4px}
 #wxPresentation .pr-tools button{font-size:12px;padding:5px}
 #wxPresentation .pr-read .pr-row{gap:5px}
 #wxPresentation .pr-read select{width:32vw}
}
`;
 function rectangle(el,item){
  Object.assign(el.style,{left:item.x+'%',top:item.y+'%',width:item.w+'%',height:item.h+'%'})
 }
 function tint(el,widget){
  if(/^#[a-f0-9]{6}$/i.test(widget?.color))el.style.setProperty('--mark',window.wxPalette?.color(widget.slot||0,widget.color)||widget.color);
  else el.style.setProperty('--mark','var(--act)')
 }
 function tidy(item){
  const n=(v,d)=>Number.isFinite(v)?v:d;
  const w=limit(n(item.w,48),5,100),h=limit(n(item.h,48),5,100);
  return {id:item.id,x:limit(n(item.x,0),0,100-w),y:limit(n(item.y,0),0,100-h),w,h}
 }
 function load(slides){
  if(slides.length>maxSlides||count(slides)>maxTotal)throw Error('Composition trop grande. Limite de 40 diapos et 300 placements.');
  return slides.map(s=>{
   if(s.items.length>maxItems||new Set(s.items.map(item=>item.id)).size!==s.items.length)throw Error('Une diapo accepte 20 widgets distincts au maximum.');
   return {title:shortTitle(s.title),items:s.items.map(tidy)}
  })
 }

 let active=null;
 function close(){active?.dispose(false)}
 function open({title,source,date,context,widgets,slides,onSave,onExport,onClose}){
  if(window.wxFeatures?.can("slides")===false)return window.wxFeatures.deny();
  close();
  const catalog=new Map(widgets.map(w=>[w.id,clone(w)]));
  let deck,initialWarning='';
  if(slides?.length)deck=load(slides);
  else{
   try{deck=compose(widgets)}
   catch(error){deck=[blank('Vue d’ensemble')];initialWarning=error.message}
  }
  let saved=slides?.length?JSON.stringify(deck):'', index=0, selected=null, moving=null, busy=false;
  const past=[],future=[];
  const dialog=node('dialog'),style=node('style','',css),shell=box('pr-shell'),work=box('pr-work');
  dialog.id='wxPresentation';dialog.setAttribute('aria-label','Préparer la présentation');dialog.lang='fr';
  const displayTitle=String(title||'Présentation');
  const sourceText=String(source||'Source non précisée'),dateText=String(date||'Date indisponible');
  const contextText=String(context||'');
  const detailsText=[displayTitle,sourceText,dateText,contextText].filter(Boolean).join('\n');
  const current=()=>deck[index];
  const placement=()=>current().items.find(item=>item.id===selected);
  const dirty=()=>saved!==JSON.stringify(deck);
  const snapshot=()=>({deck:clone(deck),index,selected});
  function button(label,key,run,compact=false,cls=''){
   const b=name(node('button',cls),label);b.type='button';
   if(key)b.append(icon(key));
   if(!compact)b.append(label);
   b.onclick=()=>{if(!busy&&!moving)run()};
   return b
  }
  const row=(...elements)=>box('pr-row',...elements);
  const text=(cls,value)=>node('span',cls,value);
  const field=(label,type)=>{const e=name(node('input'),label);e.type=type;e.autocomplete='off';return e};
  const option=(value,label)=>Object.assign(node('option','',label),{value});
  const prevFocus=document.activeElement;
  const info=box('pr-details',detailsText);info.hidden=true;
  const provenance=button('Source et limites','',()=>toggleInfo(),false,'pr-vacant');
  const state=text('pr-state',''),counter=text('pr-muted',''),status=box('pr-bottom',counter,state);
  state.setAttribute('role','status');
  const ask=box('pr-bottom pr-ask',node('strong','','Modifications non enregistrées.'),
   button('Continuer à modifier','',()=>{ask.hidden=true;back.focus()}),
   button('Quitter sans enregistrer','',()=>dispose(true),false,'pr-warn'),
   button('Enregistrer et quitter','save',()=>save(()=>dispose(true)),false,'pr-primary'));
  ask.hidden=true;
  function report(message,warn=false){
   state.textContent=message;
   state.classList.toggle('pr-warn',warn)
  }
  function toggleInfo(show=info.hidden){
   info.hidden=!show;
   for(const e of [provenance,readInfo])e.setAttribute('aria-expanded',String(!info.hidden))
  }
  const back=button('Retour à la supervision','back',leave,true);
  const undo=button('Annuler','undo',()=>history(past,future),true);
  const redo=button('Rétablir','redo',()=>history(future,past),true);
  const store=button('Enregistrer','save',()=>save());
  const format=name(node('select'),'Format d’export');
  for(const [id,title] of [['html','HTML'],['pdf','PDF'],['pptx','PowerPoint'],['xlsx','Excel'],['csv','CSV']])format.append(option(id,title));
  const output=button('Exporter','export',exportDeck);
  const play=button('Présenter','play',start,false,'pr-primary');
  const titleBar=box('pr-row pr-grow',back,box('pr-name',node('b','pr-clip',displayTitle),
   box('pr-muted pr-clip',sourceText+' · '+dateText)),provenance);
  const toolbar=box('pr-row pr-bar',titleBar,box('pr-row pr-actions',undo,redo,store,format,output,play));
  const thumbnails=box('pr-slides'), slideCount=text('pr-muted','');
  thumbnails.setAttribute('aria-label','Diapositives');
  const add=button('Ajouter une diapo','add',()=>insert(blank()));
  const duplicate=button('Dupliquer la diapo','duplicate',()=>insert(clone(current())),true);
  const remove=button('Supprimer la diapo','remove',()=>{
   change(()=>{
    deck.splice(index,1);
    if(!deck.length)deck.push(blank());
    index=Math.min(index,deck.length-1);selected=null
   })
  },true,'pr-warn');
  const up=button('Monter la diapo','up',()=>shift(-1),true);
  const down=button('Descendre la diapo','down',()=>shift(1),true);
  const toggle=panel=>{
   work.dataset.panel=work.dataset.panel===panel?'':panel;
   pagesToggle.setAttribute('aria-expanded',String(work.dataset.panel==='pages'));
   widgetsToggle.setAttribute('aria-expanded',String(work.dataset.panel==='widgets'))
  };
  const fold=()=>toggle('');
  const sideClose=()=>button('Fermer le volet','back',fold,true,'pr-fold');
  const pages=box('pr-pane pr-left',row(text('pr-label','Diapos'),slideCount,sideClose()),add,row(up,down,duplicate,remove),thumbnails);

  const search=field('Rechercher un widget','search'),list=box('pr-list');
  const inspector=box('pr-inspector'),itemName=box('pr-label pr-clip'),inputs={};
  search.placeholder='Rechercher un widget';search.oninput=paintList;
  const pos=box('pr-pos');
  for(const [key,label] of Object.entries({x:'Gauche',y:'Haut',w:'Largeur',h:'Hauteur'})){
   const input=field(label+' en pourcentage','number');
   input.step='0.1';input.min=key==='w'||key==='h'?'5':'0';input.max='100';
   input.onchange=()=>{
    const item=placement(), value=input.valueAsNumber;
    if(item&&Number.isFinite(value)){
     const before=snapshot();item[key]=limit(value,+input.min,+input.max);
     record(before);updateTile()
    }
    inspect()
   };
   input.onkeydown=e=>{if(e.key==='Enter'){e.preventDefault();input.blur()}};
   inputs[key]=input;
   pos.append(node('label','',label,input))
  }
  const front=button('Premier plan','',()=>stack(true)),behind=button('Arrière-plan','',()=>stack(false));
  const dropItem=button('Retirer le widget','remove',removeItem,false,'pr-warn');
  inspector.append(itemName,text('pr-muted','Position et taille en %'),pos,row(behind,front),dropItem,
   text('pr-muted','Flèches pour déplacer · Ctrl pour redimensionner · Maj pour un pas de 1 %'));
  const sidebar=box('pr-pane pr-right',row(text('pr-label pr-grow','Widgets du tableau'),sideClose()),search,list,inspector);

  const slideTitle=field('Titre de la diapo','text');slideTitle.maxLength=80;
  const viewport=box('pr-canvas');
  const pagesToggle=button('Diapos','pages',()=>toggle('pages'),false,'pr-fold');
  const widgetsToggle=button('Widgets','grid',()=>toggle('widgets'),false,'pr-fold');
  const magnet=field('Grille magnétique','checkbox');magnet.checked=true;
  const auto=button('Composer automatiquement','auto',()=>{
   try{const proposal=compose([...catalog.values()]);change(()=>{deck=proposal;index=0;selected=null})}
   catch(error){report(error.message,true)}
  });
  const arrangePage=button('Répartir les widgets','grid',()=>change(()=>arrange(current().items)));
  const tools=box('pr-row pr-tools',node('label','pr-row pr-muted',magnet,'Grille magnétique'),row(arrangePage,auto));
  const center=box('pr-center',row(pagesToggle,slideTitle,widgetsToggle),viewport,tools);
  work.append(pages,center,sidebar);

  const projection=box('pr-canvas'),picker=name(node('select'),'Aller à la diapo');
  const prev=button('Précédent','prev',()=>show(index-1),true),next=button('Suivant','next',()=>show(index+1),true);
  const readInfo=button('Source et limites','',toggleInfo);
  toggleInfo(false);
  const expand=button('Plein écran','full',fullscreen,true);
  expand.hidden=!shell.requestFullscreen||!document.fullscreenEnabled;
  const edit=button('Revenir à la préparation','back',exit);
  const viewer=box('pr-read',projection,row(edit,prev,picker,next,readInfo,expand));
  viewer.hidden=true;
  picker.onchange=()=>show(+picker.value);
  const editor=box('pr-shell',toolbar,work,box('',status,ask));
  shell.append(editor,viewer);editor.style.gridRow='1 / -1';
  editor.append(info);
  dialog.append(style,shell);
  const frame=box('pr-frame');
  let area=null,tiles=new Map(),dragId=null;
  function buttons(){
   undo.disabled=!past.length;redo.disabled=!future.length;
   up.disabled=index===0;down.disabled=index===deck.length-1;
   add.disabled=deck.length>=maxSlides;
   duplicate.disabled=add.disabled||count(deck)+current().items.length>maxTotal;
   arrangePage.disabled=!current().items.length;
   auto.disabled=!catalog.size;
   store.disabled=!onSave||!dirty();output.disabled=!onExport;
   counter.textContent=deck.length+' / 40 diapos · '+count(deck)+' / 300 placements · '+current().items.length+' / 20 sur cette page';
   if(!busy)report(dirty()?'Modifications à enregistrer':'Composition enregistrée')
  }

  function record(before){
   if(JSON.stringify(before.deck)===JSON.stringify(deck))return;
   past.push(before);if(past.length>40)past.shift();future.length=0;
   ask.hidden=true;buttons()
  }
  function change(mutate){
   const before=snapshot();
   mutate();record(before);paint()
  }
  function history(from,to){
   if(!from.length)return;
   to.push(snapshot());
   ({deck,index,selected}=from.pop());paint()
  }
  function go(i){
   if(i<0||i>=deck.length)return;
   index=i;selected=null;fold();paint()
  }
  function insert(slide){
   if(deck.length>=maxSlides||count(deck)+slide.items.length>maxTotal)return;
   change(()=>{deck.splice(++index,0,slide);selected=null});fold();slideTitle.focus();slideTitle.select()
  }
  function shift(delta){
   const to=index+delta;
   if(to<0||to>=deck.length)return;
   change(()=>{const [moved]=deck.splice(index,1);deck.splice(to,0,moved);index=to})
  }
  let titleBefore=null;
  slideTitle.oninput=()=>{
   titleBefore??=snapshot();current().title=slideTitle.value;
   viewport.querySelector('.pr-head>span').textContent=caption(current(),index);
   buttons()
  };
  slideTitle.onchange=()=>{
   if(!titleBefore)return;
   current().title=shortTitle(slideTitle.value);
   record(titleBefore);titleBefore=null;paintSlides();slideTitle.value=current().title;
   viewport.querySelector('.pr-head>span').textContent=caption(current(),index)
  };
  slideTitle.onkeydown=e=>{if(e.key==='Enter'){e.preventDefault();slideTitle.blur()}};

  function paintSlides(){
   slideCount.textContent=String(deck.length);
   const fragment=document.createDocumentFragment();
   for(const [i,s] of deck.entries()){
    const b=button('Diapo '+(i+1)+' · '+caption(s,i),'',()=>go(i),true,'pr-mini');
    const map=node('span',''), thumb=node('span','pr-map',map);
    for(const item of s.items){
     const dot=node('i');rectangle(dot,item);tint(dot,catalog.get(item.id));map.append(dot)
    }
    thumb.setAttribute('aria-hidden','true');
    b.append(thumb,text('pr-clip',(i+1)+' · '+caption(s,i)));
    if(i===index)b.setAttribute('aria-current','page');
    fragment.append(b)
   }
   thumbnails.replaceChildren(fragment);
   thumbnails.children[index].scrollIntoView({block:'nearest'})
  }
  function paintList(){
   const q=search.value.trim().toLocaleLowerCase('fr');
   const groups=new Map();
   for(const widget of catalog.values()){
    const section=widget.section||'Autres';
    if(!(section+' '+widget.title).toLocaleLowerCase('fr').includes(q))continue;
    if(!groups.has(section))groups.set(section,[]);
    groups.get(section).push(widget)
   }
   const fragment=document.createDocumentFragment();
   for(const [section,group] of groups){
    fragment.append(box('pr-section',section));
    for(const widget of group){
     const placed=current().items.some(i=>i.id===widget.id);
     const label=(placed?'Sélectionner ':'Ajouter ')+widget.title;
     const b=button(label,'',()=>place(widget.id),true,'pr-widget');
     b.setAttribute('aria-pressed',String(placed));tint(b,widget);
     b.append(node('i'),text('pr-grow pr-clip',widget.title),icon(placed?'check':'add'));
     b.draggable=!placed;
     b.ondragstart=e=>{
      dragId=widget.id;e.dataTransfer.setData('text/plain','widget');e.dataTransfer.effectAllowed='copy'
     };
     b.ondragend=()=>{dragId=null;area?.classList.remove('pr-dropping')};
     fragment.append(b)
    }
   }
   if(!groups.size)fragment.append(box('pr-muted',catalog.size?'Aucun résultat.':'Aucun widget visible dans ce tableau.'));
   list.replaceChildren(fragment)
  }
  function place(id,point){
   if(!catalog.has(id))return;
   const items=current().items;
   if(!items.some(i=>i.id===id)){
    if(items.length>=maxItems||count(deck)>=maxTotal){
     report(items.length>=maxItems?'Cette diapo contient déjà 20 widgets.':'La présentation contient déjà 300 placements.',true);
     return
    }
    const before=snapshot(),cascade=3*(items.length%15);
    const item=tidy({id,x:point?point.x-24:cascade,y:point?point.y-24:cascade});
    items.push(item);
    // Garder les placements manuels. Les ajouts par clic suivent la grille tant
    // que la page n’a pas été modifiée à la main.
    if(!point){
     const old=clone(before.deck[index].items);arrange(old);
     if(!old.length||old.every((p,i)=>['x','y','w','h'].every(k=>p[k]===items[i][k])))arrange(items)
    }
    selected=id;record(before);paint()
   }
   fold();select(id,true)
  }
  function removeItem(){
   if(!placement())return;
   change(()=>{current().items=current().items.filter(i=>i.id!==selected);selected=null});
   search.focus()
  }
  function stack(top){
   const item=placement();if(!item)return;
   change(()=>{
    const items=current().items;items.splice(items.indexOf(item),1);
    top?items.push(item):items.unshift(item)
   });
   select(selected,true)
  }
  function inspect(){
   const p=placement();frame.hidden=inspector.hidden=!p;
   if(!p)return;
   rectangle(frame,p);
   itemName.textContent=catalog.get(p.id)?.title||'Widget indisponible';itemName.title=itemName.textContent;
   front.disabled=current().items.at(-1)===p;behind.disabled=current().items[0]===p;
   for(const k of Object.keys(inputs)){
    inputs[k].value=String(p[k]);
    inputs[k].max=String(limit(100-p[({x:'w',y:'h',w:'x',h:'y'})[k]],0,100))
   }
  }
  function select(id,focus=false){
   selected=id;
   for(const [key,tile] of tiles){
    tile.toggleAttribute('data-selected',key===id);
    tile.setAttribute('aria-pressed',String(key===id))
   }
   inspect();
   if(focus)tiles.get(id)?.focus({preventScroll:true})
  }
  function updateTile(){
   const p=placement();if(!p)return;
   rectangle(tiles.get(selected),p);inspect();paintSlides()
  }

  function begin(e,item,tile){
   if(e.button!==0||moving||busy||!e.isPrimary)return;
   e.preventDefault();select(item.id,true);
   const rect=area.getBoundingClientRect();
   const edge=e.target.dataset.edge||'';
   moving={before:snapshot(),start:{...item},edge,rect,tile,point:e.pointerId,x:e.clientX,y:e.clientY};
   tile.setPointerCapture(e.pointerId)
  }
  function drag(e){
   if(!moving||e.pointerId!==moving.point)return;
   const {edge,rect,start,x,y,tile}=moving;
   const dx=(e.clientX-x)*100/rect.width,dy=(e.clientY-y)*100/rect.height;
   if(!moving.changed&&Math.hypot(e.clientX-x,e.clientY-y)<2)return;
   moving.changed=true;
   const snap=magnet.checked&&!e.altKey;
   area.classList.toggle('pr-moving',snap);
   const align=v=>snap?Math.round(v/2.5)*2.5:v;
   let {x:left,y:top,w,h}=start;
   if(!edge){
    left=limit(align(left+dx),0,100-w);top=limit(align(top+dy),0,100-h)
   }else{
    const right=left+w,bottom=top+h;
    if(edge.includes('w')){left=limit(align(left+dx),0,right-5);w=limit(right-left,5,100-left)}
    if(edge.includes('n')){top=limit(align(top+dy),0,bottom-5);h=limit(bottom-top,5,100-top)}
    if(edge.includes('e'))w=limit(align(right+dx)-left,5,100-left);
    if(edge.includes('s'))h=limit(align(bottom+dy)-top,5,100-top)
   }
   const item=placement();
   Object.assign(item,{x:left,y:top,w,h});
   rectangle(tile,item);inspect()
  }
  function finish(cancel=false){
   if(!moving)return;
   const {before,start,tile,point}=moving;
   moving=null;
   if(tile.hasPointerCapture(point))tile.releasePointerCapture(point);
   area.classList.remove('pr-moving');
   if(cancel)Object.assign(placement(),start);
   else record(before);
   updateTile()
  }
  function tileKeys(e,item){
   if(moving||busy)return;
   const horizontal=e.key==='ArrowRight'||e.key==='ArrowLeft';
   if(!horizontal&&!['ArrowUp','ArrowDown','Enter',' ','Delete','Backspace'].includes(e.key))return;
   e.preventDefault();e.stopPropagation();select(item.id);
   if(e.key==='Delete'||e.key==='Backspace'){removeItem();return}
   if(!e.key.startsWith('Arrow'))return;
   const key=e.ctrlKey||e.metaKey?(horizontal?'w':'h'):(horizontal?'x':'y');
   const delta=(e.key==='ArrowRight'||e.key==='ArrowDown'?1:-1)*(e.shiftKey?1:.1);
   const before=snapshot();item[key]=limit(item[key]+delta,+inputs[key].min,+inputs[key].max);
   record(before);updateTile()
  }
  function buildSlide(editable){
   const s=current(),heading=caption(s,index);
   const body=box('pr-area');
   for(const item of s.items){
    const w=catalog.get(item.id);
    const label=w?.title||'Widget indisponible';
    const chart=box('pr-chart');chart.inert=editable;
    if(w)chart.append(window.wxSupervision.render(clone(w)));
    else chart.append('Retirez ce placement ou réaffichez le widget du tableau.');
    const tile=box('pr-tile'+(w?'':' pr-ghost'),node('b','pr-tile-head',label),chart);
    tint(tile,w);rectangle(tile,item);body.append(tile);
    if(editable){
     tiles.set(item.id,tile);
     tile.tabIndex=0;tile.setAttribute('role','button');name(tile,label);
     tile.setAttribute('aria-description','Flèches pour déplacer, Ctrl et flèches pour redimensionner. Suppr pour retirer.');
     tile.onpointerdown=e=>begin(e,item,tile);
     tile.onpointermove=drag;
     tile.onpointerup=e=>{if(e.pointerId===moving?.point)finish()};
     tile.onlostpointercapture=tile.onpointercancel=e=>{if(e.pointerId===moving?.point)finish(true)};
     tile.onkeydown=e=>tileKeys(e,item);
     tile.onclick=()=>select(item.id,true);
    }
   }
   if(editable){
    area=body;
    // Les poignées restent accessibles même derrière un autre graphique.
    if(!frame.childElementCount)for(const edge of ['nw','n','ne','e','se','s','sw','w']){
     const grip=node('span','pr-grip');grip.dataset.edge=edge;
     grip.setAttribute('aria-hidden','true');
     Object.assign(grip.style,{left:edge.includes('w')?'0':edge.includes('e')?'100%':'50%',
      top:edge.includes('n')?'0':edge.includes('s')?'100%':'50%',cursor:edge+'-resize'});
     grip.onpointerdown=e=>begin(e,placement(),tiles.get(selected));
     frame.append(grip)
    }
    body.append(frame);
    if(!s.items.length){
     const empty=box('pr-hint',node('strong','','Diapo vide'),'Cliquez sur un widget ou déposez-le ici.');
     empty.onclick=()=>{if(widgetsToggle.offsetWidth)toggle('widgets');search.focus()};body.append(empty)
    }
    body.onpointerdown=e=>{if(e.target===body)select(null)};
    body.ondragover=e=>{
     if(dragId===null)return;
     e.preventDefault();e.dataTransfer.dropEffect='copy';body.classList.add('pr-dropping')
    };
    body.ondragleave=e=>{if(!body.contains(e.relatedTarget))body.classList.remove('pr-dropping')};
    body.ondrop=e=>{
     e.preventDefault();body.classList.remove('pr-dropping');
     if(dragId===null)return;
     const r=body.getBoundingClientRect(),id=dragId;dragId=null;
     place(id,{x:(e.clientX-r.left)*100/r.width,y:(e.clientY-r.top)*100/r.height})
    }
   }
   const slide=box('pr-slide',
    box('pr-head',text('pr-grow pr-clip',heading),text('',(index+1)+' / '+deck.length)),
    body,box('pr-foot',text('pr-grow pr-clip',[sourceText,contextText].filter(Boolean).join(' · ')),node('time','',dateText)));
   slide.setAttribute('aria-label',heading);return slide
  }
  function paint(){
   titleBefore=null;slideTitle.value=current().title;slideTitle.placeholder='Diapo '+(index+1);
   tiles=new Map();viewport.replaceChildren(buildSlide(true));
   paintSlides();paintList();select(selected);buttons();
   if(current().items.some(p=>!catalog.has(p.id)))report('Un widget est indisponible. Retirez son emplacement avant la présentation.',true)
  }
  function ready(){
   for(const [i,s] of deck.entries()){
    if(!s.items.length||s.items.some(item=>!catalog.has(item.id))){
     go(i);
     report('Diapo '+(i+1)+(s.items.length?' · Retirez les widgets indisponibles.':' · Ajoutez un widget ou supprimez la diapo vide.'),true);
     return false
    }
   }
   return true
  }
  async function send(action,after,refused){
   if(busy||moving)return;
   if(titleBefore)slideTitle.onchange();
   // Même intitulé que dans la projection et mêmes bornes que lors du chargement.
   const snapshot=load(deck).map((s,i)=>({...s,title:caption(s,i)})),saving=action==='save';
   const hasFocus=document.activeElement;
   busy=true;work.inert=true;toolbar.inert=true;ask.hidden=true;
   dialog.setAttribute('aria-busy','true');
   report(saving?'Enregistrement…':'Export en cours…');
   let ok=false;
   try{
    const message=saving?await onSave(snapshot):await onExport(format.value,snapshot);
    if(active!==session)return;
    if(saving)saved=JSON.stringify(deck);
    ok=true;busy=false;buttons();report(message||(saving?'Composition enregistrée':'Export terminé.'))
   }catch(error){
    if(active===session)report(error?.message||'Opération interrompue. Vérifiez la destination.',true)
   }finally{
    if(active===session){
     busy=false;work.inert=false;toolbar.inert=false;dialog.removeAttribute('aria-busy');
     if(hasFocus?.isConnected)hasFocus.focus({preventScroll:true})
    }
   }
   if(active===session)(ok?after:refused)?.()
  }
  function save(after,refused){if(onSave)return send('save',after,refused)}
  function exportDeck(){if(ready()&&onExport)return send('export')}
  function show(i){
   if(i<0||i>=deck.length)return;
   index=i;selected=null;picker.value=String(index);prev.disabled=index===0;next.disabled=index===deck.length-1;
   projection.replaceChildren(buildSlide(false))
  }
  async function fullscreen(){
   if(!shell.requestFullscreen||document.fullscreenElement)return;
   try{await shell.requestFullscreen()}
   catch{/* Certaines WebView n’autorisent que la projection dans la fenêtre. */}
  }
  function restoreScreen(){
   if(document.fullscreenElement===shell)document.exitFullscreen().catch(()=>{})
  }
  function start(){
   if(!ready())return;
   const launch=()=>{
    picker.replaceChildren(...deck.map((s,i)=>option(String(i),(i+1)+' · '+caption(s,i))));
    toggleInfo(false);viewer.append(info);
    editor.hidden=true;viewer.hidden=false;dialog.setAttribute('aria-label','Projection');
    show(index);edit.focus();fullscreen()
   };
   // Un refus d’écriture n’empêche pas de projeter. L’éditeur garde « Modifications à enregistrer ».
   if(dirty()&&onSave)save(launch,launch);
   else launch()
  }
  function exit(){
   restoreScreen();
   viewer.hidden=true;projection.replaceChildren();toggleInfo(false);editor.append(info);editor.hidden=false;
   dialog.setAttribute('aria-label','Préparer la présentation');paint();play.focus()
  }
  function leave(){
   if(busy)return;
   if(moving){finish(true);return}
   if(!info.hidden){toggleInfo();return}
   if(!viewer.hidden){exit();return}
   if(!ask.hidden){ask.hidden=true;back.focus();return}
   if(!dirty()||!onSave){dispose(true);return}
   ask.hidden=false;ask.querySelector('button').focus()
  }
  function dispose(normal){
   if(active!==session)return;
   active=null;restoreScreen();moving=null;catalog.clear();deck=[];past.length=future.length=0;
   dialog.close();dialog.remove();
   if(normal){
    if(prevFocus?.isConnected)prevFocus.focus({preventScroll:true});
    onClose?.()
   }
  }
  function keys(e){
   e.stopPropagation();
   if(e.isComposing)return;
   if(e.key==='Escape'){e.preventDefault();if(work.dataset.panel&&viewer.hidden)fold();else leave();return}
   if(busy||moving)return;
   if(!viewer.hidden){
    if(e.target===picker)return;
    const dest={ArrowLeft:index-1,PageUp:index-1,ArrowRight:index+1,PageDown:index+1,Home:0,End:deck.length-1};
    if(Object.hasOwn(dest,e.key)){e.preventDefault();show(dest[e.key])}
    return
   }
   const mod=e.ctrlKey||e.metaKey;
   if(mod&&e.key.toLowerCase()==='s'){
    e.preventDefault();
    if(titleBefore)slideTitle.onchange();
    if(dirty())save();return
   }
   if(e.target.matches('input,select,textarea'))return;
   if(mod&&['z','y'].includes(e.key.toLowerCase())){
    e.preventDefault();e.key.toLowerCase()==='y'||e.shiftKey?history(future,past):history(past,future)
   }else if(e.key==='PageUp'||e.key==='PageDown'){e.preventDefault();go(index+(e.key==='PageUp'?-1:1))}
  }
  const session={dispose};active=session;
  dialog.oncancel=e=>{e.preventDefault();leave()};
  dialog.onclose=()=>dispose(true);dialog.onkeydown=keys;
  shell.onfullscreenchange=()=>{if(active===session)expand.hidden=document.fullscreenElement===shell};
  document.body.append(dialog);
  try{
   dialog.showModal();paint();back.focus();
   if(initialWarning)report(initialWarning,true)
  }catch(error){dispose(false);throw error}
 }
 window.wxPresentation={open,close,compose}
})();
