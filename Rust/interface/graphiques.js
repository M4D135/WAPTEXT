;(()=>{
 'use strict';
 if(window.wxChart)return;
 const clean=x=>String(x??'').trim();
 const fmt=new Intl.NumberFormat('fr-FR',{maximumFractionDigits:3});
 const short=new Intl.NumberFormat('fr-FR',{notation:'compact',maximumFractionDigits:1});
 const format=x=>x!==0&&Math.abs(x)<.001?x.toExponential(2):fmt.format(x);
 const compare=new Intl.Collator('fr-FR',{numeric:true});
 const paint=window.wxPalette,color=['#3369ed','#07a59b','#8156dc','#f39733','#cf467a','#0685ca','#508b41','#ba569d','#80643b','#528bb4','#7b8ca7'];
 const periods={value:'Valeur exacte',day:'Jour',month:'Mois',year:'Année'};
 const metrics={count:'Nombre de lignes',sum:'Somme',avg:'Moyenne'};
 const types={table:'Tableau seul',pie:'Camembert',line:'Courbe',bar:'Histogramme'};
 const icons={
  table:'M3 4H21V20H3ZM3 10H21M3 15H21M10 4V20',
  pie:'M10 3A9 9 0 1 0 21 14H10ZM14 2V10H22A9 9 0 0 0 14 2Z',
  line:'M3 3V21H21M6 15L11 9L15 12L21 5',
  bar:'M3 3V21H21M7 17V12M12 17V6M17 17V9',
  pin:'M9 3H19L17 6V11L21 15H5L9 11V6L7 3ZM13 15V22'
 };
 function node(tag,cls='',text=''){const n=document.createElement(tag);n.className=cls;n.textContent=text;return n}
 function box(cls,...children){const n=node('div',cls);n.append(...children);return n}
 function svg(tag,attrs={},text=''){
  const n=document.createElementNS('http://www.w3.org/2000/svg',tag);
  for(const [k,v] of Object.entries(attrs))n.setAttribute(k,v);
  n.textContent=text;return n
 }
 function button(key,title){
  const n=node('button','outline');n.type='button';
  if(key){const i=svg('svg',{viewBox:'0 0 24 24','aria-hidden':true});i.append(svg('path',{d:icons[key]}));n.append(i)}
  n.append(node('span','',title));return n
 }
 const css=node('style','',`
 .wx-graph,.wx-config{display:grid;grid-template-columns:minmax(0,1fr);gap:10px;min-width:0;font-variant-numeric:tabular-nums;overflow-wrap:anywhere}
 .wx-graph{padding:14px;border:1px solid #dfe7f8;border-radius:13px;background:radial-gradient(ellipse at 92% 0%,#ece9ff80,transparent 58%),linear-gradient(130deg,#f6fbff,#fff 68%);container-type:inline-size}
 .wx-graph small{font-size:11px;color:#516581}
 .wx-graph .wc-title{font-size:14px;color:#1c3564}
 .wx-graph .wc-note{color:#884310;font-size:12px}
 .wx-graph .wc-key{display:flex;align-items:center;gap:8px;flex-wrap:wrap;justify-content:space-between}
 .wx-graph .wc-tip{background:#e8efff;color:#244884;padding:5px 9px;border-radius:7px;line-height:1.4;font-size:12px;font-weight:600;min-height:27px}
 .wx-graph .wc-wheel{display:grid;grid-template-columns:minmax(0,2fr) minmax(0,3fr);gap:14px;align-items:center}
 .wx-graph .wc-ring{position:relative;max-width:225px;width:100%;margin:auto}
 .wx-graph svg.wc-chart{display:block;width:100%;height:auto;stroke:none;fill:none;overflow:visible}
 .wx-graph .wc-center{position:absolute;inset:27%;display:grid;align-content:center;text-align:center;pointer-events:none}
 .wx-graph .wc-center strong{font-size:clamp(15px,4cqw,26px);color:#16345e;line-height:1.2}
 .wx-graph .wc-legend{display:grid;gap:1px;max-height:238px;overflow:auto;scrollbar-width:thin}
 .wx-graph .wc-item{display:grid;grid-template-columns:11px minmax(0,1fr) auto 58px;gap:8px;align-items:center;padding:5px 7px;border-radius:7px;color:#234366;font-size:12px;cursor:default}
 .wx-graph .wc-item:focus-visible,.wx-graph .wc-item.on{background:#e7efff;outline-offset:-2px}
 .wx-graph .wc-item i{width:9px;height:9px;border-radius:50%;background:var(--tone)}
 .wx-graph .wc-item span{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
 .wx-graph .wc-item small{text-align:right}
 .wx-graph .wc-chart text{fill:#4b6587;stroke:none;font-size:12px;font-family:inherit}
 .wx-graph .wc-pager{display:flex;gap:8px;flex-wrap:wrap;align-items:center;justify-content:center}
 .wx-graph .wc-pager button{padding:4px 8px;min-height:28px;font-size:12px}
 .wx-config .wc-toolbar{display:flex;flex-wrap:wrap;gap:8px;align-items:center;justify-content:space-between}
 .wx-config .wc-toolbar .segment{background:#eef3fb}
 .wx-config .wc-toolbar button{min-height:30px;font-size:12px;padding:5px 9px;gap:6px}
 .wx-config .wc-toolbar button[aria-pressed=true]{background:linear-gradient(112deg,#096adf,#5650e9);color:white;box-shadow:0 2px 6px #3950cb30}
 .wx-config .wc-toolbar svg{width:15px;height:15px}
 .wx-config .wc-fields{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(126px,100%),1fr));gap:9px;min-width:0}
 #queries .wc-fields .field select{width:100%;font-size:12px;padding:6px}
 #queries .wc-fields .field>span{font-size:10px}
 @container(max-width:415px){.wx-graph .wc-wheel{grid-template-columns:minmax(0,1fr)}.wx-graph .wc-ring{max-width:165px}.wx-graph .wc-chart text{font-size:15px}}
 `);
 document.head.append(css);
 function numeric(raw){
  const s=clean(raw);
  if(!/^[+-]?(?:\d+(?:[.,]\d+)?|\d{1,3}(?:[ \u00a0\u202f]\d{3})+(?:[.,]\d+)?|[.,]\d+)(?:e[+-]?\d+)?$/i.test(s))return null;
  const n=Number(s.replace(/\s/g,'').replace(',','.'));return Number.isFinite(n)?n:null
 }
 // Les dates restent dans le jour affiché par le serveur, sans conversion en UTC.
 function date(raw){
  const a=clean(raw).match(/^(?:(\d{4})-(\d\d?)-(\d\d?)|(\d\d?)\/(\d\d?)\/(\d{4}))(?:[T ](?:[01]\d|2[0-3]):[0-5]\d(?::[0-5]\d(?:[.,]\d+)?)?(?:Z|[+-]\d\d:?\d\d)?)?$/i);
  if(!a)return '';
  const y=+(a[1]||a[6]),m=+(a[2]||a[5]),d=+(a[3]||a[4]);
  if(y<1000||m<1||m>12||d<1||d>new Date(Date.UTC(y,m,0)).getUTCDate())return '';
  return [y,String(m).padStart(2,'0'),String(d).padStart(2,'0')].join('-')
 }
 function aggregate(columns,rows,c,{groupOther=true}={}){
  if(!Array.isArray(columns)||!Array.isArray(rows)||!rows.length)return {error:'Aucune donnée à représenter.'};
  const cols=columns.map(clean),i=cols.indexOf(c.group),j=cols.indexOf(c.value),measure=c.metric!=='count';
  if(!['pie','line','bar'].includes(c.type)||!Object.hasOwn(metrics,c.metric)||!Object.hasOwn(periods,c.period))return {error:'Réglages du graphique non reconnus.'};
  if(i<0||cols.lastIndexOf(c.group)!==i||(measure&&(j<0||cols.lastIndexOf(c.value)!==j)))return {error:'Colonne absente ou ambiguë. Vérifiez le rapport et ses réglages.'};
  const buckets=new Map(),temporal=c.period!=='value';
  let ignored=0,n=0;
  for(const row of rows){
   const raw=clean(row?.[i]),amount=measure?numeric(row?.[j]):1;
   let key=raw;
   if(temporal)key=date(raw).slice(0,({year:4,month:7,day:10})[c.period]);
   if((temporal&&!key)||amount===null){ignored++;continue}
   if(!buckets.has(key))buckets.set(key,{key,rows:[],label:temporal?key.split('-').reverse().join('/'):(key||'Sans valeur'),sum:0,n:0});
   const b=buckets.get(key);b.rows.push(row);b.sum+=amount;b.n++;n++
  }
  if(!n)return {error:'Aucune ligne exploitable pour ces colonnes et ce calcul.'};
  const calc=b=>c.metric==='avg'?b.sum/b.n:b.sum;
  let points=[...buckets.values()];
  for(const b of points)b.y=calc(b);
  if(points.some(b=>!Number.isFinite(b.y)))return {error:'Les valeurs dépassent la plage de calcul.'};
  if(c.type==='pie'){
   if(points.some(b=>b.y<0)||points.every(b=>b.y===0))return {error:'Le camembert nécessite des valeurs positives et un total non nul. Choisissez les barres ou la courbe.'};
   const limit=Math.max(1,Math.min(10,Math.floor(+c.limit)||10));
   points.sort((a,b)=>b.y-a.y||compare.compare(a.key,b.key));
   if(groupOther&&points.length>limit){
    const rest=points.splice(limit),other={rows:rest.flatMap(b=>b.rows),label:'Autres ('+fmt.format(rest.length)+')',sum:0,n:0};
    for(const b of rest){other.sum+=b.sum;other.n+=b.n}
    other.y=calc(other);points.push(other)
   }
  }else if(temporal||c.type==='line')points.sort((a,b)=>compare.compare(a.key,b.key));
  else points.sort((a,b)=>b.y-a.y||compare.compare(a.key,b.key));
  return {points,n,ignored}
 }
 function wheel(root,points,n,tip,select){
  const total=points.reduce((s,b)=>s+b.y,0);
  if(!Number.isFinite(total)||total<=0)return false;
  const chart=svg('svg',{class:'wc-chart',viewBox:'0 0 200 200','aria-hidden':true});
  const center=box('wc-center',node('strong','',n>99999?short.format(n):fmt.format(n)),node('small','',n>1?'lignes':'ligne'));
  const legend=box('wc-legend'),ring=box('wc-ring',chart,center);
  root.append(box('wc-wheel',ring,legend));
  let start=0;
  const entries=[];
  points.forEach((b,index)=>{
   const share=b.y/total*100,percent=fmt.format(Math.round(share*10)/10)+' %',slot=paint.slot('',b.label,index);
   const circle=svg('circle',{cx:100,cy:100,r:76,pathLength:100,stroke:paint.color(slot,color[index]),'stroke-width':37,'stroke-linecap':'butt',
    transform:'rotate(-90 100 100)','stroke-dasharray':share+' '+(100-share),'stroke-dashoffset':-start});
   if(share>0)chart.append(circle);
   if(share>=5){const turn=(start+share/2)*Math.PI/50;chart.append(paint.stamp(slot,100+76*Math.sin(turn),100-76*Math.cos(turn),17))}
   start+=share;
   const dot=paint.dress(node('i'),slot,color[index]);
   const item=box('wc-item',dot,node('span','',b.label),node('strong','',format(b.y)),node('small','',percent));
   const text=b.label+' · '+format(b.y)+' · '+percent;
   item.tabIndex=0;item.title=text;item.dataset.value=String(b.y);legend.append(item);entries.push([item,circle]);
   function highlight(){
    for(const [row,arc] of entries){row.classList.toggle('on',row===item);arc.setAttribute('stroke-width',arc===circle?41:35)}
    tip.textContent=text
   }
   if(select){
    circle.style.cursor=item.style.cursor='pointer';item.setAttribute('role','button');
    item.title=text+' · Ajouter ou retirer ce filtre';circle.onclick=item.onclick=()=>select(b)
   }
   circle.onpointerenter=item.onpointerenter=item.onfocus=highlight;
   item.onkeydown=e=>{
    if(select&&[' ','Enter'].includes(e.key)){e.preventDefault();select(b);return}
    if(!['ArrowDown','ArrowUp'].includes(e.key))return;
    e.preventDefault();entries[(index+(e.key==='ArrowDown'?1:-1)+entries.length)%entries.length][0].focus()
   }
  });
  entries[0][0].onfocus();return true
 }
 let serial=0;
 function plot(root,points,line,tip,select){
  const width=640,height=228,x0=77,x1=596,y0=15,y1=194;
  const plot=box('wc-plot');root.append(plot);
  const batch=line?points.length:24;
  let first=0;
  const prev=button('','Précédent'),next=button('','Suivant'),info=node('small');
  if(points.length>batch)root.append(box('wc-pager',prev,info,next));
  prev.onclick=()=>{first-=batch;draw()};next.onclick=()=>{first+=batch;draw()};
  // Une échelle commune à toutes les pages permet de comparer les barres.
  let low=0,high=0;
  for(const b of points){high=Math.max(high,b.y);low=Math.min(low,b.y)}
  if(low===high)high=1;
  if(!Number.isFinite(high-low))return false;
  // Les graduations d’un décompte restent entières, même pour un seul poste.
  const unit=Math.pow(10,Math.floor(Math.log10((high-low)/4)));
  const stride=[1,2,2.5,5,10].map(v=>v*unit).find(v=>v>=(high-low)/4&&(!points.every(b=>Number.isInteger(b.y))||Number.isInteger(v)))||1;
  low=Math.floor(low/stride)*stride;high=Math.ceil(high/stride)*stride;
  if(!(high>low)||!Number.isFinite(high-low))return false;
  const ticks=Math.round((high-low)/stride);
  function draw(){
   const subset=points.slice(first,first+batch),len=subset.length;
   prev.disabled=!first;next.disabled=first+batch>=points.length;
   info.textContent=(first+1)+' – '+(first+len)+' sur '+fmt.format(points.length);
   const chart=svg('svg',{class:'wc-chart',viewBox:'0 0 '+width+' '+height,tabindex:0,role:'slider',
    'aria-label':'Explorer les valeurs avec les flèches','aria-valuemin':1,'aria-valuemax':len});
   plot.replaceChildren(chart);
   const x=i=>x0+(x1-x0)*(line&&len>1?i/(len-1):(i+.5)/len);
   const y=v=>y1-(v-low)/(high-low)*(y1-y0);
   const step=(x1-x0)/len;
   for(let j=0;j<=ticks;j++){
    const v=low+stride*j;
    chart.append(svg('path',{d:'M'+x0+' '+y(v)+'H'+x1,stroke:'#d6e1f3','stroke-width':1,'stroke-dasharray':'4 4'}),
     svg('text',{x:x0-10,y:y(v)+4,'text-anchor':'end'},Math.abs(v)>9999?short.format(v):format(v)))
   }
   chart.append(svg('path',{d:'M'+x0+' '+y(0)+'H'+x1,stroke:'#889db9','stroke-width':1}));
   const id='wc-fill-'+(++serial),gradient=svg('linearGradient',{id,x1:0,x2:0,y1:0,y2:1});
   gradient.append(svg('stop',{offset:'0%','stop-color':'var(--wx-d1,#2369ef)','stop-opacity':line ? .28 : 1}),svg('stop',{offset:'100%','stop-color':line?'var(--wx-d1,#65d6de)':'var(--wx-d1,#7261ee)','stop-opacity':line ? .04 : 1}));
   const defs=svg('defs');defs.append(gradient);chart.append(defs);
   if(line){
    const path=subset.map((b,i)=>(i?'L':'M')+x(i)+' '+y(b.y)).join(' ');
    chart.append(svg('path',{d:path+'L'+x(len-1)+' '+y(0)+'L'+x(0)+' '+y(0)+'Z',fill:'url(#'+id+')'}),
      svg('path',{d:path,stroke:'#2d65e7','stroke-width':2.6}));
   }
   const labels=new Set(Array.from({length:Math.min(len,5)},(_,j)=>Math.round(j*(len-1)/Math.max(1,Math.min(4,len-1)))));
   subset.forEach((b,i)=>{
    const tooltip=b.label+' · '+format(b.y);
    if(!line||len<=48){
     const barWidth=Math.min(60,step*.68);
     const mark=line?svg('circle',{cx:x(i),cy:y(b.y),r:3.6,fill:'#245ce0',stroke:'#fff'}):
      svg('rect',{x:x(i)-barWidth/2,y:Math.min(y(0),y(b.y)),width:barWidth,height:Math.abs(y(b.y)-y(0)),rx:3,fill:'url(#'+id+')'});
     mark.append(svg('title',{},tooltip));chart.append(mark)
    }
    if(labels.has(i))chart.append(svg('text',{x:x(i),y:217,'text-anchor':'middle'},b.label.length>12?b.label.slice(0,11)+'…':b.label))
   });
   const cursor=svg('path',{stroke:'#728ec1','stroke-width':1,'stroke-dasharray':'3 4'});
   const dot=svg('circle',{r:5,stroke:'#fff',fill:'#175ce2','stroke-width':2});
   chart.append(cursor,dot);
   let pos=0;
   function show(i){
    pos=Math.max(0,Math.min(len-1,i));
    const b=subset[pos];tip.textContent=b.label+' · '+format(b.y);
    cursor.setAttribute('d','M'+x(pos)+' '+y0+'V'+y1);
    dot.setAttribute('cx',x(pos));dot.setAttribute('cy',y(b.y));
    chart.setAttribute('aria-valuenow',pos+1);chart.setAttribute('aria-valuetext',tip.textContent)
   }
   chart.onpointermove=chart.onpointerdown=e=>{
    const rect=chart.getBoundingClientRect(),rx=(e.clientX-rect.left)*width/rect.width-x0;
    show(line?Math.round(rx*(len-1)/(x1-x0)):Math.floor(rx/step))
   };
   if(select){chart.style.cursor='pointer';chart.onclick=()=>select(subset[pos])}
   chart.onkeydown=e=>{
    if(select&&[' ','Enter'].includes(e.key)){e.preventDefault();select(subset[pos]);return}
    const dest={ArrowLeft:pos-1,ArrowRight:pos+1,ArrowUp:pos+1,ArrowDown:pos-1,Home:0,End:len-1,PageUp:pos+10,PageDown:pos-10};
    if(Object.hasOwn(dest,e.key)){e.preventDefault();show(dest[e.key])}
   };
   show(0)
  }
  draw();return true
 }
 function render(container,columns,rows,config={},select=null){
  const root=box('wx-graph');container.replaceChildren(root);
  function message(text){root.replaceChildren(node('p','wc-note',text));return false}
  const c=config||{},data=aggregate(columns,rows,c);
  if(data.error)return message(data.error);
  const {points,n,ignored}=data;
  root.dataset.lines=n;root.dataset.type=c.type;
  const label=metrics[c.metric]+(c.metric==='count'?'':' · '+c.value)+' par '+c.group+(c.period==='value'?'':' · '+periods[c.period].toLowerCase());
  root.setAttribute('role','group');root.setAttribute('aria-label',types[c.type]+' · '+label);
  root.append(box('wc-key',node('strong','wc-title',label),node('small','',fmt.format(n)+(n>1?' lignes':' ligne'))));
  const tip=node('div','wc-tip');tip.setAttribute('role','status');
  const ok=c.type==='pie'?wheel(root,points,n,tip,select):plot(root,points,c.type==='line',tip,select);
  if(!ok)return message('Les valeurs dépassent la plage de calcul.');
  root.append(tip);
  if(ignored)root.append(node('small','wc-note',fmt.format(ignored)+(ignored>1?' lignes écartées':' ligne écartée')+' · date ou nombre absent ou invalide.'));
  if(c.type==='pie'&&c.metric==='avg')root.append(node('small','','Parts de la somme des moyennes. « Autres » regroupe les lignes restantes avant le calcul de la moyenne.'));
  return true
 }
 function controls(container){
  const memory=new Map(),mode=box('segment'),fields=box('wc-fields'),buttons=new Map();
  mode.setAttribute('role','group');mode.setAttribute('aria-label','Représentation des résultats');
  const pin=button('pin','Ajouter au tableau de bord');pin.id='q-pin';pin.className='gradient';
  const notice=node('small','','Le widget représente tous les résultats de la requête, sans la recherche temporaire.');
  const chart=box('wc-output');chart.id='q-chart';
  container.append(box('wc-toolbar',mode,pin),fields,notice,chart);
  container.classList.add('wx-config');
  let kind='',arg='',lu='',cols=[],rows=[],filtered=[],config={},dates=new Set(),key='',valid=false;
  function choices(select,values){select.replaceChildren(...values.map(([k,label])=>new Option(label,k)))}
  function select(name,label,options=[]){
   const wrap=node('label','field'),sel=node('select');sel.id='q-chart-'+name;
   wrap.append(node('span','',label),sel);fields.append(wrap);choices(sel,options);
   sel.onchange=()=>{
    config[name]=name==='limit'?Number(sel.value):sel.value;
    if(name==='group')config.period=dates.has(sel.value)?'day':'value';
    if(name==='metric')config.value=sel.value==='count'?'':value.value;
    update()
   };
   return sel
  }
  const group=select('group','Grouper par'),period=select('period','Période',Object.entries(periods)),
   metric=select('metric','Calcul',Object.entries(metrics)),value=select('value','Colonne numérique'),
   limit=select('limit','Catégories',[3,5,8,10].map(n=>[n,'Top '+n+' + autres']));
  for(const [type,title] of Object.entries(types)){
   const b=button(type,title);b.className='';b.dataset.chartType=type;
   b.onclick=()=>{config.type=type;update()};buttons.set(type,b);mode.append(b)
  }
  function update(){
   if(!key)return;
   memory.set(key,{...config});
   for(const [type,b] of buttons)b.setAttribute('aria-pressed',String(config.type===type));
   const table=config.type==='table';
   fields.hidden=chart.hidden=table;
   group.value=config.group;period.value=config.period;metric.value=config.metric;
   limit.value=String(config.limit);
   if(config.value)value.value=config.value;
   value.parentElement.hidden=config.metric==='count';
   limit.parentElement.hidden=config.type!=='pie';
   period.parentElement.hidden=!dates.has(config.group);
   pin.hidden=table||typeof window.wxPins?.pin!=='function';
   notice.hidden=pin.hidden||filtered.length===rows.length;
   if(table){chart.replaceChildren();return}
   valid=render(chart,cols,filtered,config);pin.disabled=!valid
  }
  pin.onclick=()=>{
   if(!pin.hidden&&valid&&!locked())window.wxPins?.pin(arg,{...config},[...cols],rows,kind,lu)
  };
  function reset(){
   container.hidden=true;cols=[];rows=[];filtered=[];config={};kind=arg=lu=key='';
   valid=false;dates.clear();group.replaceChildren();value.replaceChildren();chart.replaceChildren()
  }
  // read : l’heure de la lecture. Épingler plus tard ne rajeunit pas le résultat.
  function setup(method,id,columns,dataset,read=''){
   reset();kind=method;arg=id;lu=read;key=method+':'+id;cols=columns;rows=dataset.map(r=>r.cells);
   const usable=cols.filter((v,i)=>v&&cols.indexOf(v)===i&&cols.lastIndexOf(v)===i);
   if(!usable.length){key='';return}
   const nums=[];
   for(const name of usable){
    const i=cols.indexOf(name);
    if(rows.some(r=>date(r[i])))dates.add(name);
    if(rows.some(r=>numeric(r[i])!==null))nums.push(name)
   }
   const def=usable.find(v=>/^(last_seen_on|dernier contact|[ée]tat|statut|site|status)$/i.test(v))||[...dates][0]||usable[0];
   choices(group,usable.map(n=>[n,n]));choices(value,nums.map(n=>[n,n]));
   for(const opt of metric.options)opt.disabled=opt.value!=='count'&&!nums.length;
   const saved=memory.get(key);
   config=saved&&usable.includes(saved.group)&&(!saved.value||nums.includes(saved.value))?{...saved}:
    {type:'table',group:def,period:dates.has(def)?'day':'value',metric:'count',value:'',limit:10};
   if(!dates.has(config.group))config.period='value';
   container.hidden=false
  }
  reset();
  return {setup,reset,filter(found){if(key){filtered=found.map(r=>r.cells);update()}},logout(){reset();memory.clear()}}
 }
 window.wxChart={render,controls,aggregate}
})();
