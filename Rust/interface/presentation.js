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
 // Texte et carte n’ont pas de widget. Une page n’est vide que si rien ne s’y lit.
 const placed=i=>!i.kind,said=i=>i.kind==='map'||!!i.auto||!!(i.title+i.text).trim();
 const empty=s=>!s.items.some(i=>placed(i)||said(i));
 const few=v=>v>0&&v<5?'moins de 5':v.toLocaleString('fr-FR',{maximumFractionDigits:2});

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
#wxPresentation .pr-read>.pr-details{top:auto;bottom:74px}
#wxPresentation .pr-drive{justify-content:space-between;gap:14px;flex-wrap:wrap}#wxPresentation .pr-drive>.pr-row:nth-child(2){flex:1 1 300px;justify-content:center}
#wxPresentation .pr-drive>button{flex:none}#wxPresentation .pr-apart{padding-left:14px;border-left:1px solid var(--stroke)}
#wxPresentation .pr-drive :is(button,select){min-height:44px;min-width:44px}
#wxPresentation .pr-after{max-width:min(30ch,24vw)}#wxPresentation .pr-clock{background:transparent;border-color:transparent;color:var(--sub);font-variant-numeric:tabular-nums}
#wxPresentation .pr-foot .pr-origin{font:inherit;color:inherit;background:transparent;border:0;padding:0;min-height:0;text-align:left;display:block;text-decoration:underline dotted;text-underline-offset:3px}
#wxPresentation .pr-peek{position:absolute;z-index:8;width:min(540px,46vw);pointer-events:none;padding:8px;border-radius:10px;background:var(--soft);border:1px solid var(--stroke);box-shadow:0 14px 36px #0004}
#wxPresentation .pr-peek .pr-slide{width:100%}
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
#wxPresentation textarea{width:100%;display:block;border:1px solid var(--stroke);border-radius:8px;font:inherit;color:var(--text);background:var(--paper);padding:6px 9px;resize:vertical;min-height:44px}
#wxPresentation .pr-stack{display:grid;gap:5px}#wxPresentation .pr-stack button{justify-content:flex-start}
#wxPresentation .pr-under{display:grid;gap:8px;min-width:0}#wxPresentation .pr-notes{font-size:12px;height:46px;max-height:22vh}
#wxPresentation .pr-words{display:grid;gap:6px}#wxPresentation .pr-words label{font-size:11px;color:var(--sub);display:grid;gap:2px}
#wxPresentation .pr-tile.pr-page{border-left:.45cqw solid var(--act)}#wxPresentation .pr-chart.pr-free{container-type:normal}
#wxPresentation .pr-map i.pr-block{border-left-width:1px;border-style:dashed}
#wxPresentation .pr-slide .pr-tile.pr-page{container-type:normal}
#wxPresentation .pr-prose{height:100%;overflow:hidden;padding:1.2cqw 1.6cqw;display:flex;flex-direction:column;gap:1.1cqw}
#wxPresentation .pr-prose b{font-size:min(3.4cqw,calc(var(--size)*1.7));line-height:1.2;overflow-wrap:anywhere}
#wxPresentation .pr-prose p{margin:0;font-size:var(--size,1.6cqw);line-height:1.42;white-space:pre-wrap;overflow-wrap:anywhere}
#wxPresentation .pr-free svg{width:100%;height:100%;display:block;stroke:none}#wxPresentation .pr-land{fill:color-mix(in srgb,var(--act) 17%,var(--paper));stroke:var(--paper);stroke-width:.8}
#wxPresentation .pr-ink{fill:var(--text)}#wxPresentation .pr-sub{fill:var(--sub)}
#wxPresentation .pr-caution{position:absolute;left:3.3%;right:3.3%;top:9.4%;font-size:1.2cqw;font-weight:650;color:var(--warn);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
#wxPresentation .pr-options{position:absolute;z-index:6;top:64px;right:12px;width:min(400px,calc(100% - 24px));max-height:calc(100% - 80px);overflow:auto;display:grid;gap:10px;padding:14px 16px;border:1px solid var(--stroke);border-radius:10px;background:var(--paper);box-shadow:0 12px 40px #0b182b33}#wxPresentation .pr-options[hidden]{display:none}
#wxPresentation .pr-choice{display:grid;grid-template-columns:auto 1fr;gap:9px;align-items:start;cursor:pointer}#wxPresentation .pr-choice input{margin-top:3px;accent-color:var(--act)}#wxPresentation .pr-choice :is(b,small){display:block}#wxPresentation .pr-choice small{color:var(--sub)}
#wxPresentation .pr-review{position:absolute;inset:0;z-index:7;background:#0b182b73;display:grid;place-items:center;padding:14px}
#wxPresentation .pr-sheet{width:min(720px,100%);max-height:100%;overflow:auto;background:var(--paper);border-radius:12px;padding:18px 20px;display:grid;gap:11px;box-shadow:0 18px 60px #0b182b59}#wxPresentation .pr-sheet h2{margin:0;font-size:18px}
#wxPresentation .pr-found{display:grid;gap:4px;max-height:36vh;overflow:auto;padding:3px}#wxPresentation .pr-found .pr-line{justify-content:flex-start;text-align:left;white-space:normal;font-weight:500;padding:6px 9px;border-left:3px solid var(--warn);font-size:13px}#wxPresentation .pr-found div.pr-line{border:1px solid var(--stroke);border-left:3px solid var(--warn);border-radius:8px}#wxPresentation .pr-found .pr-line[data-level=info]{border-left-color:var(--act)}
#wxPresentation .pr-wrap{flex-wrap:wrap}#wxPresentation .pr-end{justify-content:flex-end;flex-wrap:wrap}#wxPresentation .pr-outcome{white-space:pre-wrap;font-size:12px;color:var(--sub)}#wxPresentation .pr-outcome:empty{display:none}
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
  const {id,kind,auto,stamp}=item,at={id,x:limit(n(item.x,0),0,100-w),y:limit(n(item.y,0),0,100-h),w,h};
  if(!kind)return at;
  if(kind==='map')return {...at,kind};
  if(auto)return {...at,kind,auto};
  return {...at,kind,title:shortTitle(item.title),text:lines(item.text,1200),...(stamp?{stamp}:{})}
 }
 // Le retour à la ligne est le seul caractère de contrôle gardé.
 const lines=(v,max)=>[...String(v||'').replace(/\r\n?/g,'\n').replace(/[\x00-\x09\x0b-\x1f\x7f]/g,' ')].slice(0,max).join('');
 function load(slides){
  if(slides.length>maxSlides||count(slides)>maxTotal)throw Error('Composition trop grande. Limite de 40 diapos et 300 placements.');
  return slides.map(s=>{
   if(s.items.length>maxItems||new Set(s.items.map(item=>item.id)).size!==s.items.length)throw Error('Une diapo accepte 20 widgets distincts au maximum.');
   const notes=lines(s.notes,2000).trim();
   return {title:shortTitle(s.title),...(notes?{notes}:{}),items:s.items.map(tidy)}
  })
 }

 // Titre et lignes d’une couverture ou d’une page de fin. Ils suivent le relevé tant que personne ne les a modifiés.
 const written={
  cover:({title,source,date,posts,context})=>({title,text:['Relevé du '+date,'Source : '+source,'Périmètre : '+(context||'non précisé'),
   'Nombre de postes : '+(Number.isFinite(posts)?posts.toLocaleString('fr-FR'):'non communiqué')].join('\n').slice(0,1200)}),
  end:({widgets,clean=v=>v,source,date})=>{
   const out=[];
   for(const w of widgets){
    const i=w.info||{},from=(i.source||source)+(i.time?', '+i.time:', '+date),say=(what,next)=>out.push('• '+clean(w.title)+' : '+what+'. '+from+'. À faire : '+next+'.');
    if(w.value===null)say('aucune donnée',i.reread?'relire ce widget':'recharger la source');
    else if(i.expired)say('mesure expirée','relire ce widget');
    if(w.value!==null&&i.alert)say(few(w.value)+', seuil de '+few(i.threshold)+' atteint','traiter, puis relire le parc');
    else if(w.value!==null&&!w.raw&&w.value>0&&w.value<5)say('moins de 5 postes','confirmer cet effectif dans Postes')
   }
   let text='',n=0;
   for(const line of out){if(text.length+line.length>1130)break;text+=(text?'\n':'')+line;n++}
   if(n<out.length)text+='\n• '+(out.length-n)+' autres points à lire dans le tableau.';
   return {title:'Points à suivre',text:text||'Aucun point à vérifier'}
  }
 };
 // Taille du texte en pourcentage de la largeur de la diapo : la plus grande qui laisse tout lire.
 function fit(text,w,h){
  for(let size=2.4;size>.95;size-=.1){
   const wide=Math.max(1,(w*.934*.9)/(size*.52)),count=text.split('\n').reduce((n,l)=>n+Math.max(1,Math.ceil(l.length/wide)),0);
   if(count*size*1.42<h*.447*.8)return size
  }
  return .95
 }
 function prose(content,item){
  const el=box('pr-prose',...(content.title.trim()?[node('b','',content.title)]:[]),node('p','',content.text));
  el.style.setProperty('--size',fit(content.text,item.w,item.h-(content.title.trim()?12:0))+'cqw');return el
 }
 // Carte préparée par Rust, sans fond en ligne. Le dessin n’a ni lien ni geste.
 function atlas(figure){
  if(!figure?.land)return box('pr-prose',node('p','',figure?.missing||'Carte en cours de préparation…'));
  const ns='http://www.w3.org/2000/svg',make=(tag,attrs,text)=>{const n=document.createElementNS(ns,tag);for(const [k,v] of Object.entries(attrs))n.setAttribute(k,v);if(text!==undefined)n.textContent=text;return n};
  const points=(list,x=0,y=0,k=1)=>{let out='';for(let i=0;i<list.length;i+=2)out+=(x+list[i]*k).toFixed(1)+','+(y+list[i+1]*k).toFixed(1)+' ';return out};
  const svg=make('svg',{viewBox:'0 0 640 398',role:'img','aria-label':'Carte des sites. '+figure.pins.map(p=>p.label+' : '+p.count).join(', ')});
  svg.append(make('path',{class:'pr-land','fill-rule':'evenodd',d:figure.land.map(r=>'M'+points(r).trim()+'Z').join('')}));
  for(const p of figure.pins){
   const look=figure.looks[p.look];
   if(Math.hypot(p.x-p.ax,p.y-p.ay)>1)svg.append(make('line',{x1:p.ax,y1:p.ay,x2:p.x,y2:p.y,stroke:look.color,'stroke-width':1.5}),make('circle',{cx:p.ax,cy:p.ay,r:3,fill:look.color}));
   svg.append(make('polygon',{points:points(look.points,p.x,p.y),fill:look.color,stroke:'#fff'}),
    make('text',{x:p.x,y:p.y-1,'text-anchor':'middle','font-size':11,'font-weight':700,fill:'#fff'},p.label),make('text',{x:p.x,y:p.y+11,'text-anchor':'middle','font-size':11,fill:'#fff'},p.count))
  }
  let x=20;const used=new Set(figure.pins.map(p=>p.look));
  figure.looks.forEach((l,i)=>{if(!used.has(i))return;svg.append(make('polygon',{points:points(l.points,x,372,.36),fill:l.color}),make('text',{class:'pr-ink',x:x+14,y:376,'font-size':11},l.word));x+=34+l.word.length*6.4});
  svg.append(make('text',{class:'pr-ink pr-sub',x:10,y:393,'font-size':9},figure.note));
  return svg
 }

 let active=null;
 function close(){active?.dispose(false)}
 // `can` : pages (couverture, texte, notes, carte), check (contrôle), files (diapo seule, options), anon (version anonyme).
 function open({title,source,date,context,widgets,slides,onSave,onExport,onClose,resume=null,posts=null,readAt=NaN,can={},figure=null,reread=null,clean,onDraft}){
  if(window.wxFeatures?.can("slides")===false)return window.wxFeatures.deny();
  close();
  const catalog=new Map(widgets.map(w=>[w.id,clone(w)]));
  let deck,initialWarning='';
  if(resume||slides?.length)deck=load(resume||slides);
  else{
   try{deck=compose(widgets)}
   catch(error){deck=[blank('Vue d’ensemble')];initialWarning=error.message}
  }
  let saved=slides?.length?JSON.stringify(resume?load(slides):deck):'', index=0, selected=null, moving=null, busy=false;
  const past=[],future=[];
  // Projection : les pages retenues et la réserve acceptée. `drawn` est la carte figée de cette ouverture.
  let projected=null,caution='',accepted='',drawn=null,wanted=null;
  const dialog=node('dialog'),style=node('style','',css),shell=box('pr-shell'),work=box('pr-work');
  dialog.id='wxPresentation';dialog.setAttribute('aria-label','Préparer la présentation');dialog.lang='fr';
  const displayTitle=String(title||'Présentation');
  const sourceText=String(source||'Source non précisée'),dateText=String(date||'Date indisponible');
  const contextText=String(context||'');
  const detailsText=[displayTitle,sourceText,dateText,contextText].filter(Boolean).join('\n');
  const facts=()=>({title:displayTitle,source:sourceText,date:dateText,context:contextText,posts,widgets:[...catalog.values()],clean});
  const content=item=>item.auto?written[item.auto](facts()):{title:item.title,text:item.text};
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
  let footInfo=null,since=0,beat=0,peek=null,peekTimer=0;
  const canTouch=()=>window.wxFeatures?.can('slideTouches')!==false;
  const info=box('pr-details',detailsText);info.hidden=true;
  const provenance=button('Source et limites','',()=>toggleInfo(),false,'pr-vacant');
  const state=text('pr-state',''),counter=text('pr-muted',''),status=box('pr-bottom',counter,state);
  state.setAttribute('role','status');
  const ask=box('pr-bottom pr-ask',node('strong','',onDraft?'Modifications non enregistrées. Le brouillon reste proposé jusqu’au prochain relevé.':'Modifications non enregistrées.'),
   button('Continuer à modifier','',()=>{ask.hidden=true;back.focus()}),
   button('Quitter sans enregistrer','',()=>dispose(true),false,'pr-warn'),
   button('Enregistrer et quitter','save',()=>save(()=>dispose(true)),false,'pr-primary'));
  ask.hidden=true;
  // Proposée une seule fois, à la première composition d’un tableau. Elle ne retient ni la projection ni l’export.
  const offer=box('pr-bottom pr-ask',node('strong','','Commencer par une couverture ? Titre, date du relevé, source, périmètre et nombre de postes.'),
   button('Sans couverture','',()=>{offer.hidden=true;play.focus()}),button('Insérer la couverture','add',()=>insertAuto('cover'),false,'pr-primary'));
  offer.hidden=!can.pages||!!resume||!!slides?.length;
  function report(message,warn=false){
   state.textContent=message;
   state.classList.toggle('pr-warn',warn)
  }
  function toggleInfo(show=info.hidden){
   info.hidden=!show;
   for(const e of [provenance,readInfo,footInfo])e?.setAttribute('aria-expanded',String(!info.hidden))
  }
  const back=button('Retour à la supervision','back',leave,true);
  const undo=button('Annuler','undo',()=>history(past,future),true);
  const redo=button('Rétablir','redo',()=>history(future,past),true);
  const store=button('Enregistrer','save',()=>save());
  const format=name(node('select'),'Format d’export');
  for(const [id,title] of [['html','HTML'],['pdf','PDF'],['pptx','PowerPoint'],['xlsx','Excel'],['csv','CSV']])format.append(option(id,title));
  const output=button('Exporter','export',()=>exportDeck(format.value));
  const option1=(label,help)=>{const c=field(label,'checkbox'),l=node('label','pr-choice',c,node('span','',node('b','',label),node('small','',help)));l.input=c;return l};
  const perSection=option1('Une feuille par section','Excel : une feuille de plus pour chaque section du tableau.'),charts=option1('Graphiques PowerPoint','Anneaux et barres deviennent des graphiques modifiables, avec les mêmes valeurs.'),
   anonymous=option1('Version anonyme','Sites en lettres, noms retirés, effectifs de moins de 5 masqués. Un aperçu précède l’enregistrement.');
  const single=box('pr-row pr-single',...[['html','HTML'],['pdf','PDF'],['pptx','PowerPoint']].map(([id,label])=>name(button(label,'export',()=>{toggleOptions(false);exportDeck(id,true)}),'Exporter cette diapo en '+label)));
  const options=box('pr-options',node('b','pr-label','Exporter cette diapo'),single,node('b','pr-label','Options des exports'),...(can.files?[perSection,charts]:[]),...(can.anon?[anonymous]:[]));
  options.hidden=true;options.setAttribute('role','group');options.setAttribute('aria-label','Options d’export');
  if(!can.files){single.hidden=true;options.firstChild.hidden=true}
  const optionsButton=button('Options','',()=>toggleOptions(),false,'pr-vacant'),oneButton=button('Exporter cette diapo','export',()=>{toggleOptions(true);single.querySelector('button').focus()});
  optionsButton.hidden=!can.files&&!can.anon;oneButton.hidden=!can.files;
  function toggleOptions(show=options.hidden){options.hidden=!show;optionsButton.setAttribute('aria-expanded',String(show))}
  const play=button('Présenter','play',start,false,'pr-primary');
  const titleBar=box('pr-row pr-grow',back,box('pr-name',node('b','pr-clip',displayTitle),
   box('pr-muted pr-clip',sourceText+' · '+dateText)),provenance);
  const toolbar=box('pr-row pr-bar',titleBar,box('pr-row pr-actions',undo,redo,store,format,output,optionsButton,play));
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
  const pages=box('pr-pane pr-left',row(text('pr-label','Diapos'),slideCount,sideClose()),add,row(up,down,duplicate,remove),
   ...(can.pages?[box('pr-stack',button('Couverture','add',()=>insertAuto('cover')),button('Points à suivre','add',()=>insertAuto('end')))]:[]),thumbnails);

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
  const blockTitle=field('Titre du texte','text'),blockText=name(node('textarea'),'Texte de la diapo'),words=box('pr-words',node('label','','Titre',blockTitle),node('label','','Texte',blockText));
  blockTitle.maxLength=80;blockText.maxLength=1200;blockText.rows=7;
  writing(blockTitle,v=>({title:v}));writing(blockText,v=>({text:v}));
  inspector.append(itemName,words,text('pr-muted','Position et taille en %'),pos,row(behind,front),dropItem,
   text('pr-muted','Flèches pour déplacer · Ctrl pour redimensionner · Maj pour un pas de 1 %'));
  const sidebar=box('pr-pane pr-right',row(text('pr-label pr-grow','Widgets du tableau'),sideClose()),
   ...(can.pages?[row(button('Texte','add',()=>addBlock({kind:'text',title:'Titre',text:''})),button('Carte des sites','add',()=>addBlock({kind:'map'})))]:[]),search,list,inspector);

  const slideTitle=field('Titre de la diapo','text');slideTitle.maxLength=80;
  const viewport=box('pr-canvas');
  const pagesToggle=button('Diapos','pages',()=>toggle('pages'),false,'pr-fold');
  const widgetsToggle=button('Widgets','grid',()=>toggle('widgets'),false,'pr-fold');
  const magnet=field('Grille magnétique','checkbox');magnet.checked=true;
  const auto=button('Composer automatiquement','auto',()=>{
   try{const proposal=compose([...catalog.values()]),own=s=>s.items.length&&s.items.every(i=>!placed(i)),first=deck.findIndex(s=>!own(s)),lead=first<0?deck:deck.slice(0,first),tail=first<0?[]:deck.slice(first).filter(own);
    // Les pages de texte et la carte ne viennent pas des widgets : elles restent.
    const all=[...lead,...proposal,...tail];if(all.length>maxSlides)throw Error('La proposition dépasse 40 diapos. Retirez une page de texte.');
    change(()=>{deck=all;index=lead.length;selected=null})}
   catch(error){report(error.message,true)}
  });
  const arrangePage=button('Répartir les widgets','grid',()=>change(()=>arrange(current().items)));
  const tools=box('pr-row pr-tools',node('label','pr-row pr-muted',magnet,'Grille magnétique'),row(arrangePage,auto));
  const notes=name(node('textarea','pr-notes'),'Notes de l’orateur');notes.rows=2;notes.maxLength=2000;
  notes.placeholder='Notes de l’orateur. La salle ne les voit pas. Elles sortent dans les remarques PowerPoint, dans aucun autre format.';notes.hidden=!can.pages;
  tools.firstChild.after(oneButton);
  const center=box('pr-center',row(pagesToggle,slideTitle,widgetsToggle),viewport,box('pr-under',notes,tools));
  work.append(pages,center,sidebar);

  const projection=box('pr-canvas'),picker=name(node('select'),'Aller à la diapo');
  const prev=button('Précédent','prev',()=>show(+viewer.dataset.at-1),true),next=button('Suivant','next',()=>show(+viewer.dataset.at+1),true);
  const readInfo=button('Source et limites','',toggleInfo);
  toggleInfo(false);
  const expand=button('Plein écran','full',fullscreen,true);
  expand.hidden=!shell.requestFullscreen||!document.fullscreenEnabled;
  const edit=button('Revenir à la préparation','back',exit);
  // La suite se lit sans quitter la projection. Le minuteur repart de zéro au clic.
  const after=text('pr-muted pr-clip pr-after',''),clock=button('Temps écoulé, repartir de zéro','',()=>{since=Date.now();ticking()},true,'pr-clock');
  function ticking(){const s=Math.max(0,Math.floor((Date.now()-since)/1000));clock.textContent=(s<3600?'':Math.floor(s/3600)+':'+String(Math.floor(s/60)%60).padStart(2,'0')+':')+(s<3600?Math.floor(s/60)+':':'')+String(s%60).padStart(2,'0')}
  const viewer=box('pr-read',projection,box('pr-row pr-drive',edit,row(prev,picker,next,after),box('pr-row pr-apart',clock,readInfo,expand)));
  viewer.hidden=true;
  picker.onchange=()=>show(+picker.value);
  const review=box('pr-review');review.hidden=true;
  const editor=box('pr-shell',toolbar,work,box('',status,ask,offer),review,options);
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
   arrangePage.disabled=!current().items.length;oneButton.disabled=output.disabled=!onExport;
   auto.disabled=!catalog.size;
   store.disabled=!onSave||!dirty();
   counter.textContent=deck.length+' / 40 diapos · '+count(deck)+' / 300 placements · '+current().items.length+' / 20 sur cette page';
   if(!busy)report(dirty()?'Modifications à enregistrer':'Composition enregistrée')
  }

  function record(before){
   if(JSON.stringify(before.deck)===JSON.stringify(deck))return;
   past.push(before);if(past.length>40)past.shift();future.length=0;
   ask.hidden=true;buttons()
  }
  function change(mutate){
   settle();
   const before=snapshot();
   mutate();record(before);paint()
  }
  const total=()=>deck.length>=maxSlides?'La présentation contient déjà 40 diapos.':count(deck)>=maxTotal?'La présentation contient déjà 300 placements.':'';
  const freeId=(kind,items)=>{let n=1;while(items.some(i=>i.id===kind[0]+n)||catalog.has(kind[0]+n))n++;return kind[0]+n};
  // La couverture se place en tête et la page de fin en dernier. Une seule de chaque.
  function insertAuto(auto){
   if(auto==='cover')offer.hidden=true;
   const edge=auto==='cover'?0:deck.length-1;
   // Modifiée à la main, la page garde la date de son relevé : elle se reconnaît à sa place.
   const there=deck.findIndex((s,i)=>s.items.some(x=>x.auto===auto||i===edge&&x.stamp));
   if(there>=0){go(there);report((auto==='cover'?'La couverture':'La page de fin')+' est déjà là. Supprimez-la pour la refaire depuis le relevé.');return}
   if(total()){report(total(),true);return}
   change(()=>{index=auto==='cover'?0:deck.length;deck.splice(index,0,{title:auto==='cover'?'Couverture':'Points à suivre',items:[tidy({id:freeId('text',[]),kind:'text',auto,x:4,y:6,w:92,h:88})]});selected=current().items[0].id});
   fold();select(selected,true)
  }
  function addBlock(block){
   const items=current().items,full=items.length>=maxItems?'Cette diapo contient déjà 20 éléments.':total();
   if(block.kind==='map'&&items.some(i=>i.kind==='map')){select(items.find(i=>i.kind==='map').id,true);return}
   if(full&&!(items.length<maxItems&&count(deck)<maxTotal)){report(full,true);return}
   change(()=>{const item=tidy({id:freeId(block.kind,items),x:0,y:0,w:block.kind==='map'?100:48,h:block.kind==='map'?100:48,...block}),alone=!items.length;
    if(alone&&block.kind==='text')Object.assign(item,{w:100,h:100});items.push(item);selected=item.id});
   fold();select(selected,true);if(block.kind==='text'){blockTitle.focus();blockTitle.select()}
  }
  // Une saisie transforme la page automatique en texte du technicien, avec la date de son relevé.
  function writing(input,patch){
   let before=null;
   input.oninput=()=>{
    const item=placement();if(item?.kind!=='text')return;
    before??=snapshot();
    if(item.auto){const c=content(item);delete item.auto;Object.assign(item,c,dateText!=='Date indisponible'?{stamp:dateText.slice(0,96)}:{})}
    Object.assign(item,patch(input.value));tiles.get(selected)?.firstChild.replaceChildren(prose(content(item),item));buttons()
   };
   input.onchange=()=>{if(!before)return;Object.assign(placement()||{},patch(lines(input.value,input.maxLength)));record(before);before=null;paintSlides();buttons()};
   input.onblur=()=>input.onchange()
  }
  let notesBefore=null;
  notes.oninput=()=>{notesBefore??=snapshot();const v=lines(notes.value,2000);if(v.trim())current().notes=v;else delete current().notes;buttons()};
  notes.onchange=()=>{if(!notesBefore)return;if(current().notes)current().notes=current().notes.trim();record(notesBefore);notesBefore=null;buttons()};
  // Les saisies en cours rejoignent la composition avant toute suite.
  function settle(){if(titleBefore)slideTitle.onchange();notes.onchange();blockTitle.onchange();blockText.onchange()}
  function map(){
   if(drawn||!wanted&&!figure)return drawn||{missing:'Carte des sites désactivée ou indisponible.'};
   wanted||=Promise.resolve().then(figure).then(f=>drawn=f,e=>drawn={missing:e?.message||'Carte des sites indisponible.'}).then(()=>{if(active===session&&viewer.hidden)paint()});
   return null
  }
  function history(from,to){
   settle();
   if(!from.length)return;
   to.push(snapshot());
   ({deck,index,selected}=from.pop());paint()
  }
  function go(i){
   if(i<0||i>=deck.length)return;
   settle();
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
     const dot=node('i');rectangle(dot,item);tint(dot,catalog.get(item.id));if(item.kind)dot.className='pr-block';map.append(dot)
    }
    thumb.setAttribute('aria-hidden','true');
    b.append(thumb,text('pr-clip',(i+1)+' · '+caption(s,i)));
    if(i===index)b.setAttribute('aria-current','page');
    // L’aperçu agrandi suit le survol ou le clavier. La diapo en cours de modification ne change pas.
    b.onpointerenter=e=>{if(e.pointerType!=='touch')showPeek(b,i)};b.onfocus=()=>{if(b.matches(':focus-visible'))showPeek(b,i)};b.onpointerleave=b.onblur=hidePeek;
    fragment.append(b)
   }
   hidePeek();thumbnails.replaceChildren(fragment);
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
  const named=p=>p.kind==='map'?'Carte des sites':p.kind?(p.auto?'Texte automatique':'Texte'):catalog.get(p.id)?.title||'Widget indisponible';
  function inspect(){
   const p=placement();frame.hidden=inspector.hidden=!p;
   if(!p)return;
   rectangle(frame,p);
   words.hidden=p.kind!=='text';
   if(p.kind==='text'){const c=content(p);if(document.activeElement!==blockTitle)blockTitle.value=c.title;if(document.activeElement!==blockText)blockText.value=c.text}
   itemName.textContent=named(p);const drop=p.kind==='map'?'Retirer la carte':p.kind?'Retirer le texte':'Retirer le widget';name(dropItem,drop).lastChild.nodeValue=drop;itemName.title=itemName.textContent;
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
  function hidePeek(){clearTimeout(peekTimer);peek?.remove();peek=null}
  function showPeek(b,i){
   hidePeek();if(!canTouch()||moving||busy)return;
   peekTimer=setTimeout(()=>{
    if(!b.isConnected||!viewer.hidden)return;
    peek=box('pr-peek',buildSlide(false,deck[i],i));peek.inert=true;peek.setAttribute('aria-hidden','true');shell.append(peek);
    const at=b.getBoundingClientRect(),own=shell.getBoundingClientRect();
    peek.style.left=Math.min(at.right-own.left+10,own.width-peek.offsetWidth-8)+'px';peek.style.top=Math.max(8,Math.min(at.top-own.top-20,own.height-peek.offsetHeight-8))+'px'
   },220)
  }
  function buildSlide(editable,s=current(),at=index,of=deck.length){
   const heading=caption(s,at);
   const body=box('pr-area');
   for(const item of s.items){
    const w=catalog.get(item.id);
    const label=item.kind?named(item):w?.title||'Widget indisponible';
    const chart=box('pr-chart');chart.inert=editable;
    if(item.kind){const f=item.kind==='map'&&map();chart.classList.add('pr-free');chart.append(item.kind==='map'?atlas(f):prose(content(item),item))}
    else if(w)chart.append(window.wxSupervision.render(clone(w)));
    else chart.append('Retirez ce placement ou réaffichez le widget du tableau.');
    const tile=item.kind?box('pr-tile pr-page',chart):box('pr-tile'+(w?'':' pr-ghost'),node('b','pr-tile-head',label),chart);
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
   const origin=[sourceText,contextText].filter(Boolean).join(' · ');
   // En projection, le pied ouvre la source et ses limites par-dessus la diapo.
   const foot=editable||at!==index||viewer.hidden?text('pr-grow pr-clip',origin):footInfo=button('Source et limites','',()=>toggleInfo(),true,'pr-grow pr-clip pr-origin');
   if(foot===footInfo){foot.textContent=origin;foot.setAttribute('aria-label','Source et limites · '+origin);foot.setAttribute('aria-expanded',String(!info.hidden))}
   const slide=box('pr-slide',
    box('pr-head',text('pr-grow pr-clip',heading),text('',(at+1)+' / '+of)),
    ...(!editable&&!at&&caution?[text('pr-caution',caution)]:[]),
    body,box('pr-foot',foot,node('time','',dateText)));
   slide.setAttribute('aria-label',heading);return slide
  }
  function paint(){
   titleBefore=notesBefore=null;notes.value=current().notes||'';slideTitle.value=current().title;slideTitle.placeholder='Diapo '+(index+1);
   tiles=new Map();viewport.replaceChildren(buildSlide(true));
   paintSlides();paintList();select(selected);buttons();
   if(current().items.some(p=>placed(p)&&!catalog.has(p.id)))report('Un widget est indisponible. Retirez son emplacement avant la présentation.',true)
  }
  function ready(){
   for(const [i,s] of deck.entries()){
    if(empty(s)||s.items.some(item=>placed(item)&&!catalog.has(item.id))){
     go(i);
     report('Diapo '+(i+1)+(s.items.length?' · Retirez les widgets indisponibles.':' · Ajoutez un widget ou supprimez la diapo vide.'),true);
     return false
    }
   }
   return true
  }
  // Ce qui sort de l’éditeur : les pages retenues, les textes écrits, sans les repères de composition.
  const finished=pages=>load(pages).map((s,i)=>({...s,title:caption(s,i),items:s.items.map((item,n)=>item.kind==='text'?(({auto,stamp,...rest})=>({...rest,...content(pages[i].items[n])}))(item):item)}));
  async function send(action,after,refused,job=null){
   if(busy||moving)return;
   settle();
   // Même intitulé que dans la projection et mêmes bornes que lors du chargement.
   const saving=action==='save',snapshot=saving?load(deck).map((s,i)=>({...s,title:caption(s,i)})):job.slides;
   const hasFocus=document.activeElement;
   busy=true;work.inert=true;toolbar.inert=true;ask.hidden=true;
   dialog.setAttribute('aria-busy','true');
   report(saving?'Enregistrement…':'Export en cours…');
   let ok=false;
   try{
    const message=saving?await onSave(snapshot):await onExport(job.format,snapshot,job.options);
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
  async function exportDeck(kind,one=false){
   if(!onExport)return;
   settle();
   gate('export',one?[index]:deck.map((_,i)=>i),async(list,warning)=>{
    const pages=list.map(i=>deck[i]);
    if(pages.some(s=>s.items.some(i=>i.kind==='map'))&&!drawn){report('Préparation de la carte…');map();await wanted;if(active!==session)return}
    const missing=pages.some(s=>s.items.some(i=>i.kind==='map'))&&!drawn?.land;
    if(missing){report(drawn?.missing||'Carte des sites indisponible. Retirez-la pour exporter.',true);return}
    // La diapo garde son numéro de page dans son titre par défaut.
    const sources=pages.map((s,n)=>({...clone(s),title:caption(s,list[n]),items:s.items.filter(i=>!placed(i)||catalog.has(i.id)).map(clone)}));
    send('export',null,null,{format:kind,slides:finished(sources),options:{warning,single:one,...(drawn?.land&&sources.some(s=>s.items.some(i=>i.kind==='map'))?{map:drawn}:{}),
     sections:can.files&&kind==='xlsx'&&perSection.input.checked,charts:can.files&&kind==='pptx'&&charts.input.checked,anonymous:can.anon&&anonymous.input.checked}})
   })
  }

  // Une composition proposée et laissée telle quelle n’est pas un travail à perdre.
  const touched=()=>dirty()&&(past.length>0||!!resume);
  // 1. Contrôle. Rien n’est bloqué : continuer demande une case, et la réserve reste sur la première page.
  const plural=(n,one,many=one+'s')=>window.wxFormat?.plural(n,one,many)||n+' '+(n>1?many:one);
  function findings(list){
   const pages=list.map(i=>deck[i]),out=window.wxAvant.check({slides:pages,widgets:[...catalog.values()].map(w=>({...w,expired:!!w.info?.expired}))},{readAt,now:Date.now(),dirty:touched(),empty});
   for(const [n,s] of pages.entries())for(const i of s.items)if(i.stamp&&i.stamp!==dateText.slice(0,96))out.push({key:'written',text:'Diapo '+(n+1)+' « '+caption(s,list[n])+' » : texte écrit sur le relevé du '+i.stamp+'.',level:'warn',slide:n,widget:i.id});
   return out.map(f=>({...f,slide:f.slide===null?null:list[f.slide]}))
  }
  function summary(found,removed){
   const n=key=>found.filter(f=>key.includes(f.key)).length,parts=[n(['old','undated'])&&'relevé ancien ou sans date',removed&&plural(removed,'page vide retirée','pages vides retirées'),n(['expired'])&&plural(n(['expired']),'widget expiré','widgets expirés'),
    n(['unread','blank'])&&plural(n(['unread','blank']),'widget sans donnée','widgets sans donnée'),n(['missing'])&&plural(n(['missing']),'widget absent retiré','widgets absents retirés'),n(['few'])&&plural(n(['few']),'widget avec un effectif de moins de 5','widgets avec un effectif de moins de 5'),
    n(['written'])&&plural(n(['written']),'texte d’un autre relevé','textes d’un autre relevé'),n(['unsaved'])&&'composition non enregistrée'].filter(Boolean);
   return parts.length?'À vérifier : '+parts.join(' · '):''
  }
  function gate(kind,list,go){
   if(!can.check||!window.wxAvant){if(ready())go(list,'');return}
   const found=findings(list),pass=()=>{
    const kept=list.filter(i=>!empty(deck[i])),out=kept.length?kept:list.slice(0,1);
    review.hidden=true;work.inert=toolbar.inert=false;go(out,summary(found,list.length-out.length))
   },signature=found.map(f=>f.text).join('\n');
   if(!found.length||accepted===signature){pass();return}
   showReview(kind,list,found,()=>{accepted=signature;pass()},go)
  }
  function showReview(kind,list,found,pass,go,told=''){
   const presenting=kind==='present',action=presenting?'Présenter':'Exporter',again=()=>gate(kind,list.filter(i=>i<deck.length),go);
   const leaveReview=()=>{review.hidden=true;work.inert=toolbar.inert=false;(presenting?play:output).focus()};
   const hollow=list.filter(i=>empty(deck[i])),old=[...new Set(found.filter(f=>['expired','unread'].includes(f.key)&&catalog.get(f.widget)?.info?.reread).map(f=>f.widget))];
   const lines=box('pr-found'),outcome=box('pr-outcome',told);outcome.setAttribute('role','status');
   for(const f of found){
    const line=f.slide===null?box('pr-line',f.text):name(node('button','pr-line',f.text),f.text+' Aller à cette page');
    line.dataset.level=f.level;if(f.slide!==null){line.type='button';line.onclick=()=>{leaveReview();go2(f.slide,f.widget)}}
    lines.append(line)
   }
   const tidyUp=button('Retirer '+plural(hollow.length,'page vide','pages vides'),'remove',()=>{
    if(tidyUp.dataset.sure){change(()=>{const r=window.wxAvant.withoutEmpty(deck,empty);deck=r.slides;index=Math.min(index,deck.length-1);selected=null});
     // Avant de présenter, la composition allégée s’enregistre comme au premier clic.
     if(presenting){leaveReview();start()}else gate(kind,deck.map((_,i)=>i),go);return}
    tidyUp.dataset.sure='1';const sure='Confirmer le retrait de '+plural(hollow.length,'page vide','pages vides');name(tidyUp,sure).replaceChildren(sure);outcome.textContent='« Annuler » dans l’éditeur les remet.'
   },false,'pr-warn');tidyUp.hidden=!hollow.length||list.length<2;
   const refresh=button('Relire '+plural(old.length,'widget'),'',async()=>{
    review.inert=true;outcome.textContent='Lecture en cours…';let lines=[];
    try{const results=await reread(old);if(active!==session)return;for(const w of results.widgets)if(catalog.has(w.id))catalog.set(w.id,clone(w));lines=results.lines}
    catch(e){if(active!==session)return;lines=[e?.message||'Lecture interrompue.']}
    review.inert=false;paint();const left=findings(list);if(!left.length){leaveReview();report(lines.join(' · '));return}
    showReview(kind,list,left,()=>{accepted=left.map(f=>f.text).join('\n');finishPass(left)},go,lines.join('\n'))
   });refresh.hidden=!old.length||!reread;
   const finishPass=left=>{const kept=list.filter(i=>!empty(deck[i])),out=kept.length?kept:list.slice(0,1);review.hidden=true;work.inert=toolbar.inert=false;go(out,summary(left,list.length-out.length))};
   const keep=button('Enregistrer la composition','save',()=>{review.hidden=true;work.inert=toolbar.inert=false;save(again,again)});keep.hidden=!onSave||!found.some(f=>f.key==='unsaved');
   const agree=field('Continuer malgré tout','checkbox'),next=button(action+' malgré tout',presenting?'play':'export',()=>{if(agree.checked)pass()},false,'pr-primary');
   next.disabled=true;next.dataset.why='Cochez « Continuer malgré tout ».';agree.onchange=()=>{next.disabled=!agree.checked};
   const removed=hollow.length&&list.length>1?' Les pages vides ne sortiront pas.':'';
   review.replaceChildren(box('pr-sheet',node('h2','','À vérifier avant '+(presenting?'de présenter':'d’exporter')),text('pr-muted','Relevé du '+dateText+'. Choisissez une ligne pour ouvrir sa page.'),lines,box('pr-row pr-wrap',tidyUp,refresh,keep),outcome,
    node('label','pr-choice',agree,node('span','',node('b','','Continuer malgré tout'),node('small','','L’avertissement reste sur la première page.'+removed))),box('pr-row pr-end',button('Revenir à la préparation','back',leaveReview),next)));
   review.back=leaveReview;review.hidden=false;work.inert=toolbar.inert=true;(lines.querySelector('button')||agree).focus()
  }
  function go2(i,id){go(i);if(id&&current().items.some(x=>x.id===id))select(id,true);else slideTitle.focus()}

  function show(i){
   const pages=projected||[];
   if(i<0||i>=pages.length)return;
   const at=pages[i];index=at;selected=null;picker.value=String(i);prev.disabled=i===0;next.disabled=i===pages.length-1;viewer.dataset.at=String(i);
   after.textContent=after.title=i+1<pages.length?'Ensuite : '+caption(deck[pages[i+1]],i+1):'Dernière diapo';
   projection.replaceChildren(buildSlide(false,{...deck[at],items:deck[at].items.filter(x=>!placed(x)||catalog.has(x.id)||!can.check)},i,pages.length))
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
   settle();
   offer.hidden=true;
   if((!can.check||!window.wxAvant)&&!ready())return;
   const launch=()=>gate('present',deck.map((_,i)=>i),async(list,warning)=>{
    if(list.some(i=>deck[i].items.some(x=>x.kind==='map'))&&!drawn){map();await wanted;if(active!==session)return}
    projected=list;caution=warning;toggleOptions(false);
    picker.replaceChildren(...list.map((n,i)=>option(String(i),(i+1)+' · '+caption(deck[n],n))));
    toggleInfo(false);viewer.append(info);
    editor.hidden=true;viewer.hidden=false;dialog.setAttribute('aria-label','Projection');
    show(Math.max(0,list.indexOf(index)));edit.focus();fullscreen();hidePeek();
    clearInterval(beat);clock.hidden=!canTouch();since=Date.now();ticking();beat=setInterval(ticking,1000)
   });
   // Un refus d’écriture n’empêche pas de projeter. L’éditeur garde « Modifications à enregistrer ».
   if(dirty()&&onSave)save(launch,launch);
   else launch()
  }
  function exit(){
   restoreScreen();clearInterval(beat);
   viewer.hidden=true;footInfo=null;projection.replaceChildren();projected=null;toggleInfo(false);editor.append(info);editor.hidden=false;
   dialog.setAttribute('aria-label','Préparer la présentation');paint();play.focus()
  }
  function leave(){
   if(busy)return;
   if(moving){finish(true);return}
   if(!info.hidden){toggleInfo();return}
   if(!review.hidden){review.back();return}
   if(!options.hidden){toggleOptions(false);optionsButton.focus();return}
   settle();
   if(!viewer.hidden){exit();return}
   if(!ask.hidden){ask.hidden=true;back.focus();return}
   if(!dirty()||!onSave){dispose(true);return}
   ask.hidden=false;ask.querySelector('button').focus()
  }
  function dispose(normal){
   if(active!==session)return;
   if(!moving)settle();
   onDraft?.(touched()?clone(deck):null);
   active=null;restoreScreen();clearInterval(beat);hidePeek();moving=null;catalog.clear();deck=[];past.length=future.length=0;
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
    const at=+viewer.dataset.at,dest={ArrowLeft:at-1,PageUp:at-1,ArrowRight:at+1,PageDown:at+1,Home:0,End:projected.length-1};
    if(Object.hasOwn(dest,e.key)){e.preventDefault();show(dest[e.key])}
    return
   }
   const mod=e.ctrlKey||e.metaKey;
   if(mod&&e.key.toLowerCase()==='s'){
    e.preventDefault();
    settle();
    if(dirty()&&review.hidden)save();return
   }
   if(!review.hidden||e.target.matches('input,select,textarea'))return;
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
 window.wxPresentation={open,close,compose,written,active:()=>!!active}
})();
