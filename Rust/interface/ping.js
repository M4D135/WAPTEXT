;(()=>{
 'use strict';
 // Vue Ping continu : courbe et résumé du poste affiché, adresses de réveil vues du serveur, test de
 // connexion d’une sélection. Rust mesure. Une perte ICMP ne prouve pas un poste éteint.
 const M=window.wxMesures,P=window.wxPanneau,O=window.wxOutils,F=window.wxFormat;
 const clean=v=>v==null?'':String(v).trim(),small=text=>el('small','',text);
 const store=(data,what)=>send('ExportTable',data,{prompt:'Enregistrement '+what+'…'});
 document.head.append(el('style','',[
  '#pgChart svg{display:block;width:100%;height:150px;border:1px solid var(--line);border-radius:12px;background:var(--wx-soft)}#pgChart text{fill:var(--secondary);stroke:none;font-size:11px;font-weight:400}#pingLog{min-height:110px;height:clamp(110px,20vh,260px)}',
  '.ms-line{stroke:var(--line);fill:none}.ms-curve{stroke:var(--blue);stroke-width:2;stroke-linejoin:round;fill:none}.ms-dot{fill:var(--blue)}.ms-loss{stroke:var(--danger);stroke-width:2;fill:none}',
  '#pgStats .pn-facts{grid-template-columns:repeat(auto-fit,minmax(125px,1fr))}#pgLot{--tw-height:min(46vh,430px)}',
  '#pgLot .tag.warn{white-space:nowrap}#pgCounts button{font-size:12px;min-height:29px;padding:4px 9px}'
 ].join('\n')));

 // Mesure du poste affiché. Le journal garde les phrases de Rust, la courbe et l’export ses valeurs.
 const live=M.series(),chart=$('pgChart');
 let lines=[],aim='',seen=pc(),asking=null;
 // Le bouton utilisé disparaît parfois. Le clavier passe alors à celui qui le remplace.
 function swap(first,second,on){
  const had=document.activeElement===first||document.activeElement===second;
  first.hidden=on;second.hidden=!on;if(had)(on?second:first).focus({preventScroll:true})
 }
 const span=n=>n<60?n+' s':n<3600?Math.floor(n/60)+' min '+String(n%60).padStart(2,'0')+' s':Math.floor(n/3600)+' h '+String(Math.floor(n%3600/60)).padStart(2,'0')+' min';
 function curve(){if(live.rows.length&&chart.offsetParent)chart.replaceChildren(M.draw(M.chart(live,{width:Math.max(300,Math.round(chart.clientWidth)),height:150})))}
 function measured(){
  const s=M.summary(live),some=s.sent>0;
  chart.hidden=!some;if(some)curve();else chart.replaceChildren();
  $('pgStats').replaceChildren(P.facts([['Réponses',some?F.number(s.received)+' sur '+F.number(s.sent):''],
   ['Perte',some?F.number(s.lost)+' · '+s.share.toLocaleString('fr-FR',{maximumFractionDigits:1})+' %':''],
   ['Minimum',M.latency(s.min)],['Moyenne',M.latency(s.average)],['Maximum',M.latency(s.max)],['Durée',s.sent>1?span(s.seconds):'']]));
  $('copyPing').disabled=$('pgExport').disabled=!some
 }
 function reset(text){lines=[];live.clear();$('pingLog').textContent=text;measured()}
 function take(data){
  for(const m of Array.isArray(data.samples)?data.samples:[])live.add(m);
  lines=lines.concat(Array.isArray(data.lines)?data.lines:[]).slice(-80);
  if(!lines.length)return;
  const log=$('pingLog');log.textContent=lines.join('\n');log.scrollTop=log.scrollHeight;measured()
 }
 function start(){
  const direct=$('useIP').checked&&ip(),context={progress:take,host:pc()};
  if(!send('Ping',{ip:!!direct},context))return;
  asking=context;aim=direct?ip()+(pc()?' ('+pc()+')':''):pc();reset('En attente des premières mesures…');going()
 }
 function going(){
  const now=asking&&asking.host===pc()?window.wxReads.list().find(r=>r.rid===asking.rid):null;
  swap($('startPing'),$('pgHalt'),!!now);$('pgHalt').disabled=!!now?.stopping
 }
 $('pgHalt').onclick=()=>window.wxReads.stop(asking.rid);
 window.addEventListener('wxReads',going);
 const copy=()=>send('Copy',{text:[M.summary(live,aim).text,'',...lines].join('\r\n').replace(/\r?\n/g,'\r\n')});
 $('pgExport').onclick=()=>store(M.table(live),'des mesures');
 if(window.ResizeObserver)new ResizeObserver(curve).observe(chart);

 // Le serveur et l’inventaire ne connaissent pas toujours les mêmes adresses. Un refus ne vaut pas une liste vide.
 const wake=el('section','card stack'),wakeHead=el('div','between'),wakeText=el('div'),wakeBar=el('div','actions'),wakeBody=el('div','stack');
 wake.id='pgWake';wake.setAttribute('aria-labelledby','pgWakeTitle');
 const wakeTitle=el('h2','','Adresses de réveil');wakeTitle.id='pgWakeTitle';
 wakeText.append(wakeTitle,el('p','','Compare les adresses de l’inventaire à celles que le serveur WAPT utiliserait pour réveiller ce poste.'));
 wakeHead.append(wakeText,wakeBar);wake.append(wakeHead,wakeBody);
 let routes=null;
 function askWake(){
  const params=O.sheet('wakeInfo')(),host=pc();if(!params)return;
  send('Api',params,{direct:true,prompt:'Lecture des adresses de réveil de '+host+'…',reply(r){
   if(P.closed('Api',r))return;
   const why=r.ok?clean(r.data?.error):clean(r.error)||'Lecture interrompue.';
   if(host!==pc())return notice('La cible a changé pendant la lecture. Résultat écarté.','warn');
   if(why)return notice(why,'error');
   routes={at:Date.now(),data:r.data};drawWake();notice('Adresses de réveil lues.','ok')
  }})
 }
 function drawWake(){
  const h=O.record(),why=O.blocked(),read=button('Lire auprès du serveur','scan','soft',()=>{if(!locked())askWake()}),had=document.activeElement?.id;
  read.type='button';read.id='pgWakeRead';if(why){read.disabled=true;read.dataset.why=why}
  const go=button('Réveiller le poste…','power','outline',()=>P.open('wake',O.record()));go.type='button';go.id='pgWakeGo';go.hidden=!window.wxFeatures?.can('wake');
  if(why){go.disabled=true;go.dataset.why=why}
  wakeBar.replaceChildren(...(routes?[window.wxFormat.readNode(routes.at)]:[]),read,go);
  const own=[].concat(h?.mac_addresses||[]).flatMap(v=>clean(v).split(/[ ,;|]+/)).filter(Boolean);
  wakeBody.replaceChildren(P.facts([['Adresses MAC de l’inventaire',own.join(', ')]]),...(routes?O.routes(routes.data):[small('Adresses du serveur pas encore lues.')]));
  if(had==='pgWakeRead'||had==='pgWakeGo')$(had).focus({preventScroll:true})
 }

 // Test d’une sélection : nom, puis un seul ping par poste. Rien d’autre ne part.
 const box=el('section','card stack'),titles=el('div'),bar=el('div','actions'),state=el('div','actions'),wxt=window.wxTableau;
 box.id='pgBatch';box.setAttribute('aria-labelledby','pgBatchTitle');state.id='pgCounts';state.setAttribute('role','status');
 const heading=el('h2','','Tester la connexion d’une sélection');heading.id='pgBatchTitle';heading.tabIndex=-1;
 titles.append(heading,el('p','','Cherche chaque nom dans le DNS, puis envoie un seul ping. Cent postes au plus. Aucune commande ne part vers les postes.'));
 const run=button('Tester les postes cochés','play','',()=>{if(!locked())test(window.wxPostes.selected())}),halt=button('Arrêter','stop','danger',()=>window.wxReads.stop(asked.rid)),
  csv=button('Exporter en CSV','download','outline',()=>store(grid.matrix(),'du test')),pick=button('Choisir les postes','fleet','outline',()=>{if(!locked())show('Postes')});
 for(const [b,id] of [[run,'pgRun'],[halt,'pgStop'],[csv,'pgSave'],[pick,'pgPick']]){b.type='button';b.id=id}
 bar.append(run,halt,csv,pick);
 const TONE={ok:'ok',silent:'warn',name:'warn',error:'bad'};
 let lot=null,rows=[],asked=null,at=0;
 const grid=wxt.create({id:'pgLot',label:'Test de connexion',rowLabel:r=>r.cells[0],onCopy:list=>send('Copy',{text:grid.text(list)}),
  columns:M.batch([]).table().columns.map((title,i)=>({key:'c'+i,title,pinned:!i,type:i===3?'number':'text',text:r=>r.cells[i],value:r=>i===3?r.line.ms:/^–?$/.test(r.cells[i])?null:r.cells[i],
   ...(i===4?{extra:18,cell:(r,td)=>td.append(el('span',('tag '+(TONE[r.line.state]||'')).trim(),r.cells[i]))}:{})}))});
 grid.root.id='pgLotBox';
 box.append(titles,bar,state,grid.root);
 function drawLot(fresh=false){
  const going=!!asked,picked=window.wxPostes?.checked()??null,ready=window.wxPostes?.selected().length||0;
  const why=!window.wxSource?.current()?'Chargez d’abord le parc.':!picked?'Cochez d’abord des postes dans Postes.':picked>100?'Cent postes au plus. '+F.number(picked)+' sont cochés.':ready?'':'Des postes cochés sont hors du filtre. Affichez d’abord toute la sélection.';
  swap(run,halt,going);halt.disabled=!!asked?.stopping;csv.hidden=grid.root.hidden=!lot;csv.disabled=going;
  run.disabled=!!why;if(why)run.dataset.why=why;else delete run.dataset.why;
  run.lastChild.textContent=ready&&!why?'Tester '+F.plural(ready,'poste coché','postes cochés'):'Tester les postes cochés';
  if(!lot){state.replaceChildren();return}
  const table=lot.table();rows.forEach((r,i)=>{r.cells=table.rows[i]});
  if(fresh)grid.setData(rows);else grid.update();
  state.replaceChildren(el('strong','',F.number(lot.done())+' sur '+F.plural(rows.length,'poste testé','postes testés')),window.wxFormat.readNode(at),
   ...(going?[]:lot.counts().map(c=>{const b=button(c.title+' · '+F.number(c.count),null,'link',()=>{
    const hosts=lot.rows.filter(l=>l.state===c.key).map(l=>l.row);
    if(!window.wxPostes.focus(hosts,'Test de connexion · '+c.title))notice('Le parc a été relu depuis ce test. Relancez-le.','warn')
   });b.type='button';b.title='Voir ces postes dans Postes';return b})))
 }
 function test(hosts){
  if(asked||!hosts?.length)return false;
  let next;try{next=M.batch(hosts)}catch(e){notice(e.message,'warn');return false}
  const keys=next.keys,context={direct:true,progress(data,read){for(const r of data.results||[])next.set(r.key,r);at=Date.now();asked.stopping=read.stopping;drawLot()},reply(r,done){
   next.stop();at=Date.now();asked=null;drawLot();
   if(r.ok)notice(r.data.message,r.data.stopped?'warn':'ok');else notice(r.error||'Test interrompu.',done.stopping?'warn':'error')
  },drop(){next.stop();asked=null;drawLot()}};
  if(!send('PingBatch',{targets:next.rows.map((l,i)=>({key:keys[i],name:clean(l.row.fqdn)||clean(l.row.name),ip:clean(l.row.ip)}))},context))return false;
  asked=context;lot=next;rows=next.rows.map(line=>({line,cells:[]}));at=Date.now();drawLot(true);return true
 }

 $('Ping').append(box,wake);
 window.addEventListener('wxTarget',()=>{
  if(seen.toLowerCase()===pc().toLowerCase())return;
  seen=pc();routes=null;reset('En attente du démarrage…');going();drawWake()
 });
 for(const event of ['wxData','wxClear','wxSelection','wxFeaturesChanged'])window.addEventListener(event,()=>queueMicrotask(()=>{if(event!=='wxSelection')drawWake();drawLot()}));
 for(const event of ['wxLogout','wxCredentialsChanged'])window.addEventListener(event,()=>{routes=null;if(event==='wxLogout'&&!asked){lot=null;rows=[]}drawWake();drawLot()});
 window.wxPing=Object.freeze({start,copy,count:()=>lines.length,
  // Depuis Postes : le test part aussitôt, sur la sélection affichée.
  test(hosts){show('Ping');if(!test(hosts))return false;heading.focus({preventScroll:true});box.scrollIntoView({block:'start'});return true}});
 reset('En attente du démarrage…');drawWake();drawLot()
})();
