;(()=>{
 'use strict';
 // Ping continu et test de connexion d’une sélection. Les compteurs cumulent toute la mesure,
 // le dessin garde les dernières, l’export jusqu’à vingt mille. Une perte ICMP ne prouve pas un poste éteint.
 const isNum=v=>typeof v==='number'&&Number.isFinite(v);
 const clean=v=>typeof v==='string'?v.trim():'';
 const num=n=>n.toLocaleString('fr-FR',{maximumFractionDigits:1});
 const plural=(n,one)=>num(n)+' '+one+(n<2?'':'s');
 const latency=v=>!isNum(v)?'–':v<1?'< 1 ms':num(v)+' ms';
 const clock=v=>isNum(v)?new Date(v).toLocaleTimeString('fr-FR'):'–';
 const stamp=v=>new Date(v).toLocaleDateString('fr-FR')+' '+clock(v);
 // Une mesure : heure, adresse vide si le nom n’a pas été résolu, latence nulle si rien n’a répondu.
 const outcome=m=>isNum(m.ms)?'Réponse':m.address?'Sans réponse ICMP':'Nom non résolu';
 function series(max=80,keep=20000){
  let all=[],stats=null;
  const clear=()=>{all=[];stats={sent:0,received:0,sum:0,min:null,max:null,steps:0,last:null,from:null,to:null}};
  clear();
  return {
   clear,get rows(){return all.slice(-max)},get all(){return all},get stats(){return {...stats}},
   add(m){
    if(!isNum(m?.at))return;
    const line={at:m.at,address:clean(m.address),ms:isNum(m.ms)&&m.ms>=0?m.ms:null};
    all.push(line);if(all.length>keep)all.shift();
    stats.sent++;stats.from??=m.at;stats.to=m.at;
    if(line.ms===null)return;
    if(stats.received++)stats.steps+=Math.abs(line.ms-stats.last);
    stats.sum+=line.ms;stats.last=line.ms;stats.min=Math.min(stats.min??line.ms,line.ms);stats.max=Math.max(stats.max??line.ms,line.ms)
   }
  }
 }
 // Moins de deux réponses : aucune moyenne, seulement un tiret.
 function summary(s,name=''){
  const v=s.stats,lost=v.sent-v.received,enough=v.received>1,some=x=>enough?x:null;
  const out={sent:v.sent,received:v.received,lost,share:v.sent?lost/v.sent*100:null,min:some(v.min),average:some(v.sum/v.received),max:some(v.max),jitter:some(v.steps/(v.received-1)),from:v.from,to:v.to,seconds:v.sent?Math.round((v.to-v.from)/1000):null};
  out.text=!v.sent?'Aucune mesure.':[(clean(name)?'Ping de '+clean(name):'Ping')+' du '+stamp(v.from)+' au '+stamp(v.to),plural(out.sent,'envoi')+', '+plural(out.received,'réponse')+', '+plural(lost,'perte')+' ('+num(out.share)+' %)',
   'Minimum '+latency(out.min)+', moyenne '+latency(out.average)+', maximum '+latency(out.max)+', variation '+latency(out.jitter)].join('\n');
  return out
 }
 const table=s=>({columns:['Heure','Adresse','Latence (ms)','Résultat'],rows:s.all.map(m=>[stamp(m.at),m.address,isNum(m.ms)?String(m.ms):'',outcome(m)])});
 // Géométrie seule : la courbe s’interrompt à chaque perte, l’échelle finit sur 1, 2 ou 5.
 function chart(s,{width=640,height=140}={}){
  const rows=s.rows,known=rows.filter(m=>m.ms!==null).map(m=>m.ms),left=44,right=width-8,top=10,bottom=height-14;
  const peak=Math.max(2,...known),unit=10**Math.floor(Math.log10(peak)),limit=unit*[1,2,5,10].find(k=>k*unit>=peak);
  const x=i=>Math.round((rows.length<2?(left+right)/2:left+(right-left)*i/(rows.length-1))*10)/10,y=v=>Math.round((bottom-(bottom-top)*v/limit)*10)/10;
  const lines=[],losses=[];let open=null;
  rows.forEach((m,i)=>{if(m.ms===null){losses.push([x(i),bottom]);open=null}else{if(!open)lines.push(open=[]);open.push([x(i),y(m.ms)])}});
  return {width,height,left,right,lines,losses,ticks:[0,limit/2,limit].map(v=>({y:y(v),text:num(v)})),label:summary(s).text.replace(/\n/g,'. ')}
 }
 function draw(g){
  const node=(tag,attrs,text='')=>{const n=document.createElementNS('http://www.w3.org/2000/svg',tag);for(const [k,v] of Object.entries(attrs))n.setAttribute(k,v);n.textContent=text;return n};
  const root=node('svg',{viewBox:'0 0 '+g.width+' '+g.height,role:'img','aria-label':g.label});
  for(const t of g.ticks)root.append(node('path',{d:'M'+g.left+' '+t.y+'H'+g.right,class:'ms-line'}),node('text',{x:g.left-6,y:t.y+4,'text-anchor':'end'},t.text));
  for(const l of g.lines)root.append(l.length<2?node('circle',{cx:l[0][0],cy:l[0][1],r:2,class:'ms-dot'}):node('path',{d:'M'+l.map(p=>p.join(' ')).join('L'),class:'ms-curve'}));
  // Une croix par perte : la forme suffit, sans compter sur la couleur.
  for(const [x,y] of g.losses)root.append(node('path',{d:'M'+(x-3)+' '+(y-7)+'l6 6m0 -6l-6 6',class:'ms-loss'}));
  return root
 }

 // Aucune des adresses trouvées n’est celle de l’inventaire : un autre poste a pu reprendre ce nom.
 const strays=(known,found)=>{const own=clean(known).split(/[ ,;|]+/).filter(Boolean);return own.length>0&&found.length>0&&!found.some(a=>own.includes(a))};
 // Test d’une sélection : une ligne par poste. Une ligne jamais testée ne devient pas « Ne répond pas ».
 const RESULTS={ok:'Répond',silent:'Ne répond pas',name:'Nom introuvable',error:'Erreur',waiting:'Non testé',stopped:'Interrompu'};
 function batch(rows,max=100){
  const lines=new Map();
  for(const r of Array.isArray(rows)?rows:[]){const key=(clean(r?.uuid)||clean(r?.fqdn)||clean(r?.name)).toLowerCase();if(key&&!lines.has(key))lines.set(key,{row:r,state:'waiting',address:'',ms:null,detail:''})}
  if(lines.size>max)throw Error('Cent postes au plus. '+num(lines.size)+' sont sélectionnés.');
  const all=()=>[...lines.values()];
  return {
   get keys(){return [...lines.keys()]},get rows(){return all()},
   set(key,v){
    const line=lines.get(clean(key).toLowerCase());
    if(!line||!Object.hasOwn(RESULTS,v?.state))return false;
    const address=clean(v.address);
    Object.assign(line,{state:v.state,address,ms:isNum(v.ms)?v.ms:null,detail:clean(v.detail)||(strays(line.row.ip,address?[address]:[])?'Adresse différente de l’inventaire WAPT ('+clean(line.row.ip)+')':'')});return true
   },
   stop(){for(const l of all())if(l.state==='waiting')l.state='stopped'},
   done:()=>all().filter(l=>!['waiting','stopped'].includes(l.state)).length,
   counts(){const out={};for(const l of all())out[l.state]=(out[l.state]||0)+1;return Object.keys(RESULTS).filter(k=>out[k]).map(k=>({key:k,title:RESULTS[k],count:out[k]}))},
   table:()=>({columns:['Poste','Nom DNS','Adresse','Latence','Résultat','Remarque'],rows:all().map(l=>[clean(l.row.name)||clean(l.row.fqdn),clean(l.row.fqdn)||'–',l.address||'–',latency(l.ms),RESULTS[l.state],l.detail])})
  }
 }
 window.wxMesures=Object.freeze({series,summary,table,chart,draw,batch,latency,strays})
})();
