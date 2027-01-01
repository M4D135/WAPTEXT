;(()=>{
 'use strict';
 // Un résumé du parc par jour, gardé sur ce PC : des nombres par site, jamais un poste. Rust le contrôle,
 // le chiffre et l’efface. La page compte, compare deux relevés du même périmètre et trace la courbe.
 const R=window.wxResume,{number,plural}=window.wxFormat,DAY=864e5;
 const can=()=>window.wxFeatures?.can('Supervision')!==false&&window.wxFeatures?.can('summaries')!==false;
 const when=stamp=>window.wxFormat.instant(stamp)?.time;
 // « 30/12 18:24 » suffit à l’écran. L’année revient quand ce n’est pas la même.
 const short=stamp=>{const s=str(stamp),year=s.slice(6,10);return s.slice(0,5)+(year===String(new Date().getFullYear())?'':'/'+year)+' '+s.slice(11,16)};
 const signed=n=>(n>0?'+':n<0?'−':'')+number(Math.abs(n));
 const box=(css,...nodes)=>{const n=el('div',css);n.append(...nodes);return n};
 const press=(text,image,kind,run)=>{const b=button(text,image,kind,()=>{if(!locked()&&!b.disabled)run()});b.type='button';return b};
 let book={days:null,choices:[0,30,90,365],points:[],a:null,b:null},why='',live=null,before=null,past=null,epoch=0,fictif=null;
 const changed=()=>window.dispatchEvent(new CustomEvent('wxJours'));
 const dated=p=>p&&{...p,at:when(p.stamp)};

 // --- Relevé affiché et relevé précédent
 function build(snap,rows){
  const partial=!!snap.insights?.history?.at(-1)?.partial,all=rows||snap.hosts.map(window.wxDashboard.normalize),at=when(snap.stamp)||Date.now();
  let point;
  return {snap,rows:all,at,stamp:snap.stamp,partial,get point(){return point===undefined?point=R.daily(all,{now:at,partial}):point}}
 }
 function observe(){
  const snap=window.wxSource.current();
  if(!snap||live?.snap===snap)return;
  const old=live,same=old&&old.snap.server===snap.server&&old.snap.user===snap.user;
  live=build(snap);
  // Un relevé partiel ne sert jamais de référence. Une coupure n’ôte rien à celui qui la précède : il reste daté.
  if(!same){before=past=null;book={...book,points:[],a:null,b:null};why=''}
  else if(!old.partial)before=old;
  const mine=++epoch;
  setTimeout(()=>{if(mine===epoch){live.stale=window.wxCoupure?.stale()===true;load()}})
 }
 const reference=()=>{observe();return fictif?fictif.before:before||past};
 const current=()=>{observe();return fictif?fictif.live:live};

 // --- Échanges avec Rust. Une réponse d’une autre session est ignorée.
 function take(data){
  book={days:data.days??null,choices:arr(data.choices).length?data.choices:book.choices,points:arr(data.points).map(dated),a:dated(data.a),b:dated(data.b)};
  why='';changed();fill()
 }
 function ask(params,done){
  const mine=epoch;
  const sent=send('Summaries',params,{direct:true,own:true,quiet:true,drop(){if(mine===epoch)done?.('Demande interrompue. Recommencez.')},reply(r){
   if(mine!==epoch)return;
   if(r.closed===true){window.wxSource.expire(r);return}
   if(!r.ok){done?.(str(r.error)||'Demande refusée. Rien n’a été écrit.');return}
   take(r.data||{});done?.('',r.data||{})
  }});
  if(!sent)done?.(null)
 }
 function load(){
  if(!can()||!(book.days>0)||!live)return;
  const fresh=!live.stale&&!live.partial&&live.point,mine=epoch;
  ask(fresh?{op:'keep',revision:live.snap.revision,point:{keys:live.point.keys,counts:live.point.counts,sites:live.point.sites,omitted:live.point.omitted}}:{op:'read'},(error,data)=>{
   if(error===null){setTimeout(()=>{if(mine===epoch)load()},600);return}
   if(error){why=error;changed();return}
   if(fresh)past=dated(data.previous)||null;else past=book.points.filter(p=>p.at<live.at).at(-1)||null;
   if(past)past={point:past,stamp:past.stamp,at:past.at};
   changed()
  })
 }
 function choose(days,done){
  ask({op:'days',days},(error,data)=>{
   if(error!==''){notice(error||'La console est occupée. Recommencez.','warn');fill();done?.();return}
   if(!days)past=null;
   notice(days?'Un résumé par jour, gardé '+plural(days,'jour')+' sur ce PC.':'Aucun résumé n’est gardé. Ceux qui l’étaient sont effacés.','ok');
   load();done?.()
  })
 }
 bridge?.addEventListener('message',({data:r})=>{
  if(r?.action==='Init'&&r.ok){book.days=r.data?.summaryDays??null;fill()}
  // « Effacer tout » a aussi vidé les résumés. La durée choisie reste.
  if(r?.action==='Admin'&&r.ok&&r.data?.erased!==undefined){past=null;book={...book,points:[],a:null,b:null};changed()}
 });
 window.addEventListener('wxData',observe);
 window.addEventListener('wxStale',()=>{if(live)live.stale=true;changed()});
 window.addEventListener('wxClear',()=>{epoch++;live=before=past=null;book={...book,points:[],a:null,b:null};why='';changed()});
 window.addEventListener('wxFeaturesChanged',()=>{fill();if(!can()){past=null;book={...book,points:[],a:null,b:null}}else if(live&&!book.points.length)load();changed()});

 // --- Démonstration : quinze jours fictifs, déduits des mêmes postes. Rien n’est écrit.
 function demo(snap,rows){
  if(!snap){fictif=null;return}
  const now=Date.now(),write=t=>new Date(t).toLocaleString('fr-FR').replace(',','');
  const at=ago=>{
   const list=rows.map((r,i)=>r.error&&(i*7)%19<ago?{...r,error:false,status:'OK',state:'OK'}:r.reach==='off'&&(i*5)%23<ago?{...r,reach:'ok'}:r);
   const time=now-ago*DAY,stamp=write(time);return {rows:list,at:time,stamp,point:{...R.daily(list,{now:time}),stamp}}
  };
  const all=Array.from({length:14},(_,i)=>at(14-i));
  fictif={live:{...build({...snap,stamp:snap.stamp},rows)},before:all.at(-1),points:all.map(x=>x.point),a:all.find(x=>now-x.at<=7.5*DAY).point,b:null}
 }
 const points=()=>{
  const list=(fictif?fictif.points:book.points).filter(p=>Number.isFinite(p.at)),now=current();
  // Le relevé affiché termine la courbe. Son résumé gardé porte la même heure.
  if(!now?.point||now.stale||list.some(p=>p.stamp===now.stamp))return list;
  return [...list,{...now.point,stamp:now.stamp,at:now.at,loose:true}]
 };
 const mark=slot=>fictif?fictif[slot]:book[slot];
 function setMark(slot,stamp){
  if(fictif){fictif[slot]=stamp?points().find(p=>p.stamp===stamp):null;changed();return}
  ask({op:'mark',slot,stamp},error=>{if(error!=='')notice(error||'La console est occupée. Recommencez.','warn')})
 }
 function write(p){
  const dialog=el('dialog','sv-modal'),form=el('form','dialog-content stack'),text=el('input'),field=el('label','field'),said=el('p','sv-error');
  dialog.setAttribute('aria-label','Note du '+short(p.stamp));text.maxLength=120;text.value=str(p.note);text.autocomplete='off';said.setAttribute('role','alert');
  field.append(el('span','','Note courte, visible sur la courbe'),text);
  const cancel=press('Annuler','','link',()=>dialog.close()),ok=button('Enregistrer','ok','gradient');ok.type='submit';
  form.append(el('h2','','Note du '+short(p.stamp)),field,el('small','','Gardée sur ce PC avec le résumé. N’écrivez ni nom, ni mot de passe. Laissez vide pour la retirer.'),said,box('sv-tools sv-end',cancel,ok));
  form.onsubmit=e=>{
   e.preventDefault();if(locked())return;
   if(fictif){p.note=text.value.trim();dialog.close();changed();return}
   ok.disabled=true;
   ask({op:'note',stamp:p.stamp,text:text.value.trim()},error=>{if(error===''){dialog.close();return}ok.disabled=false;said.textContent=error||'La console est occupée. Recommencez.'})
  };
  dialog.onclose=()=>dialog.remove();dialog.append(form);document.body.append(dialog);dialog.showModal();text.focus()
 }

 // --- Vue « Tendances »
 let measure='error',place='';
 const select=(label,options,value,run)=>{const n=el('select');n.setAttribute('aria-label',label);for(const [k,t] of options)n.add(new Option(t,k));n.value=value;n.onchange=()=>run(n.value);return n};
 const svg=(tag,a={})=>{const n=document.createElementNS('http://www.w3.org/2000/svg',tag);for(const [k,v] of Object.entries(a))n.setAttribute(k,v);return n};
 function curve(list,limits){
  const read=p=>R.value(p,measure,place||null),known=list.filter(p=>read(p)!==null),plot=box('jr-plot');
  if(known.length<2){plot.append(el('p','','Il faut deux jours pour tracer une courbe. '+(known.length?'Le premier est gardé.':'Cette mesure est absente des résumés gardés.')));return plot}
  const top=Math.max(1,...known.map(read),...limits.map(l=>l.value)),start=known[0].at,span=Math.max(1,known.at(-1).at-start);
  const x=p=>100*(p.at-start)/span,y=v=>100-100*v/top,g=svg('svg',{viewBox:'0 0 100 100',preserveAspectRatio:'none','aria-hidden':'true'});
  for(const at of [0,50,100])g.append(svg('line',{x1:0,x2:100,y1:at,y2:at,class:'jr-rule'}));
  g.append(svg('polyline',{points:known.map(p=>x(p)+','+y(read(p))).join(' '),class:'jr-line'}));
  for(const l of limits)g.append(svg('line',{x1:0,x2:100,y1:y(l.value),y2:y(l.value),class:'jr-limit'}));
  const area=box('jr-area',g);area.setAttribute('role','group');area.setAttribute('aria-label',title()+', '+plural(known.length,'relevé'));
  for(const l of limits){const n=el('span','jr-tag','Seuil '+number(l.value));n.title=l.title;n.style.top=y(l.value)+'%';area.append(n)}
  const every=Math.ceil(known.length/9);
  known.forEach((p,i)=>{
   const v=read(p),last=i===known.length-1,flag=[['a','A'],['b','B']].filter(([k])=>mark(k)?.stamp===p.stamp).map(([,t])=>t).join(' '),dot=el('span','jr-dot'),text=[short(p.stamp),title()+' '+number(v),p.note&&'Note : '+p.note,flag&&'Repère '+flag].filter(Boolean);
   dot.style.left=x(p)+'%';dot.style.top=y(v)+'%';dot.tabIndex=0;dot.setAttribute('role','img');dot.setAttribute('aria-label',text.join(' · '));window.wxBulle?.hint(dot,()=>text);
   dot.append(el('i'));if(last||i%every===0&&known.length-1-i>=every/2)dot.append(el('b','',number(v)),el('time','',p.stamp.slice(0,5)));if(flag)dot.append(el('em','',flag));
   if(p.note){const n=el('small','jr-note',p.note);n.title=p.note;if(x(p)>70)n.dataset.left='';dot.append(n)}
   area.append(dot)
  });
  plot.append(area);return plot
 }
 const title=()=>R.measures.find(m=>m.key===measure).title;
 // Deux repères figés : les nombres restent, l’écart disparaît quand le périmètre a changé.
 function table(a,b,site,names){
  const c=R.compare(a,b,{site}),grid=window.wxTableau.list({label:'Écarts entre les deux relevés',search:false,rows:c.rows,columns:[
   {key:'title',title:'Indicateur',pinned:true,value:r=>r.title,text:r=>r.title},
   {key:'before',title:names[0],type:'number',value:r=>r.before,text:r=>r.before===null?'–':number(r.before)},
   {key:'after',title:names[1],type:'number',value:r=>r.after,text:r=>r.after===null?'–':number(r.after)},
   {key:'delta',title:'Écart',type:'number',value:r=>r.delta,text:r=>r.delta===null?'–':r.delta?signed(r.delta):'0',cell(r,td){td.textContent=r.delta===null?'–':r.delta?signed(r.delta):'0';if(r.better!==null)td.dataset.tone=r.better?'ok':'bad'}}
  ]});
  const out=box('jr-table');if(c.reason)out.append(el('p','note warning',c.reason+' Les écarts ne sont pas calculés.'));
  out.append(grid.root);return {node:out,grid,reason:c.reason}
 }
 const siteOptions=()=>{const map=new Map();for(const p of points())for(const [k,t] of p.sites)map.set(k,t);return [['','Tout le parc'],...[...map].filter(([k])=>k).sort((a,b)=>a[1].localeCompare(b[1],'fr',{numeric:true}))]};
 let sheets=[];
 function compared(host){
  const a=mark('a'),b=mark('b'),end=b||(current()?.point&&!current().stale?{...current().point,stamp:current().stamp}:null);
  if(!a||!end){host.append(el('p','','Posez le repère A sur un relevé de la liste. Sans repère B, la comparaison se fait avec le relevé affiché.'));return}
  const got=table(a,end,place||null,['A · '+short(a.stamp),(b?'B · ':'Affiché · ')+short(end.stamp)]);
  host.append(el('p','sv-scope','Du '+short(a.stamp)+' au '+short(end.stamp)+' · '+(place?siteOptions().find(o=>o[0]===place)?.[1]||place:'parc entier')+' · '+(b?'deux repères figés':'un repère figé et le relevé affiché')+'. Un repère figé n’ouvre pas Postes.'),got.node);
  sheets.push(got.grid)
 }
 function draw(host){
  sheets=[];
  const demoNote=fictif&&el('small','sv-scope','Quinze jours fictifs. Rien n’est écrit sur ce PC.');
  if(!fictif&&!(book.days>0)){
   host.append(window.wxVide({title:'Aucun résumé gardé pour l’instant',image:'history',
    text:'La console peut garder un résumé du parc par jour : des nombres par site, sans nom de poste. Il reste chiffré dans votre profil Windows. Vous pourrez comparer deux dates, même après fermeture.',
    actions:[{label:'Garder 90 jours',image:'ok',main:true,run:()=>choose(90)},{label:'Choisir une autre durée',image:'settings',run:reveal}]}));return
  }
  const list=points(),sites=siteOptions();if(!sites.some(o=>o[0]===place))place='';
  const limits=place?[]:window.wxSupervision?.limits(measure)||[];
  const tools=box('sv-tools',select('Indicateur de la courbe',R.measures.map(m=>[m.key,m.title]),measure,v=>{measure=v;changed()}),select('Site de la courbe',sites,place,v=>{place=v;changed()}));
  if(!fictif)tools.append(el('small','','Gardés '+plural(book.days,'jour')),press('Durée et effacement','settings','link',reveal));
  const card=box('card jr-card',box('sv-head',el('h2','',title()),tools));
  if(demoNote)card.append(demoNote);if(why)card.append(el('p','note warning',why));
  card.append(curve(list,limits));
  const value=p=>R.value(p,measure,place||null),rows=list.map((p,i)=>({p,value:value(p),c:i?R.compare(list[i-1],p,{site:place||null}):null})).reverse();
  for(const r of rows)r.delta=r.c?.rows.find(x=>x.key===measure).delta??null;
  const act=(r,slot)=>{const on=mark(slot)?.stamp===r.p.stamp,b=press(slot.toUpperCase(),'',on?'soft':'link',()=>setMark(slot,on?null:r.p.stamp));b.setAttribute('aria-pressed',String(on));b.setAttribute('aria-label',(on?'Retirer le repère ':'Poser le repère ')+slot.toUpperCase()+' · '+short(r.p.stamp));b.tabIndex=-1;return b};
  const grid=window.wxTableau.list({label:'Relevés gardés',rows,columns:[
   {key:'at',title:'Relevé',pinned:true,value:r=>r.p.at,text:r=>str(r.p.stamp).slice(0,16)},
   {key:'value',title:title(),type:'number',value:r=>r.value,text:r=>r.value===null?'–':number(r.value)},
   {key:'delta',title:'Depuis le précédent',type:'number',value:r=>r.delta,text:r=>r.delta===null?'–':r.delta?signed(r.delta):'0',cell(r,td){td.textContent=r.delta===null?'–':r.delta?signed(r.delta):'0';if(r.c?.reason)td.title=r.c.reason}},
   {key:'note',title:'Note',value:r=>str(r.p.note),text:r=>str(r.p.note)},
   {key:'acts',title:'Repères et note',act:true,value:()=>'',text:()=>'',cell(r,td){
    if(r.p.loose){td.append(el('small','','Relevé affiché, pas encore gardé'));return}
    const n=press('Note…','edit','link',()=>write(r.p));n.setAttribute('aria-label','Note du '+short(r.p.stamp));n.tabIndex=-1;td.append(box('sv-tools',act(r,'a'),act(r,'b'),n))
   }}
  ],empty:()=>'Aucun relevé gardé.'});
  sheets.push(grid);
  const pair=box('card jr-card',el('h2','','Comparer deux relevés'));compared(pair);
  host.append(card,box('card jr-card',el('h2','','Relevés gardés'),grid.root),pair)
 }

 // --- Durée, dans « Données locales de ce profil »
 const field=el('label','field'),days=el('select');days.id='wxSummaryDays';
 field.append(el('span','','Garder un résumé du parc par jour, sans nom de poste'),days);
 document.querySelector('#wxKept .field')?.after(field);
 days.onchange=()=>choose(Number(days.value));
 function fill(){
  days.replaceChildren();
  if(book.days===null){const o=new Option('Pas encore choisi','',true,true);o.disabled=true;days.add(o)}
  for(const n of book.choices)days.add(new Option(n?plural(n,'jour'):'Ne rien garder',String(n),false,n===book.days));
  // Coupée, la fonction ne garde plus rien. Tout effacer reste possible avec le bouton du volet.
  days.disabled=!can();if(days.disabled)days.dataset.why='La fonction « Résumé du parc gardé chaque jour » est désactivée.';else delete days.dataset.why
 }
 function reveal(){show('Reglages');const n=$('wxKept');n.open=true;n.scrollIntoView({block:'start'});days.focus({preventScroll:true})}
 fill();
 window.wxJours=Object.freeze({reference,current,points,mark,setMark,compared,demo,short,signed,
  // Relevé précédent par site, pour la couche « Dégradation » de la carte et la tendance du site.
  base(){
   const ref=reference();if(!ref?.point||current()?.partial||current()?.stale||['siteHeat','siteCauses'].every(k=>window.wxFeatures?.can(k)===false))return null;
   return {stamp:ref.stamp,total:R.value(ref.point,'total'),sites:ref.point.sites.filter(s=>s[0]).map(([k])=>[k,R.value(ref.point,'total',k),...['error','upgrade','offline'].map(m=>R.value(ref.point,m,k))])}
  }});
 window.wxSupervision.vues.add({id:'jours',title:'Tendances',icon:'history',feature:'summaries',draw,print:()=>({title:'Tendances · '+title(),sections:sheets.map((g,i)=>({title:i?'Écarts':'Relevés gardés',...g.grid.matrix()}))})});
 document.head.append(el('style','',`
 .jr-card{display:flex;flex-direction:column;gap:12px;min-width:0}.jr-card h2{margin:0;font-size:16px}
 .jr-area{position:relative;height:210px;margin:34px 42px 40px 14px}.jr-area svg{position:absolute;inset:0;width:100%;height:100%;overflow:visible;fill:none;max-width:none}
 .jr-area :is(line,polyline){vector-effect:non-scaling-stroke}.jr-rule{stroke:var(--wx-grid);stroke-width:1}.jr-line{stroke:var(--wx-accent);stroke-width:2;stroke-linejoin:round}
 .jr-limit{stroke:var(--danger);stroke-width:1.5;stroke-dasharray:5 4}.jr-tag{position:absolute;right:-38px;transform:translateY(-120%);font-size:11px;font-weight:650;color:var(--danger);background:var(--surface);padding:0 3px;white-space:nowrap}
 .jr-dot{position:absolute;width:24px;height:24px;margin:-12px;display:grid;place-items:center;border-radius:50%}.jr-dot:focus-visible{outline:2px solid var(--wx-accent)}
 .jr-dot i{width:8px;height:8px;border-radius:50%;background:var(--wx-accent);box-shadow:0 0 0 2px var(--surface)}
 .jr-dot :is(b,time,em,small){position:absolute;white-space:nowrap;font-size:11.5px;font-variant-numeric:tabular-nums}.jr-dot b{bottom:19px}.jr-dot time{top:20px;color:var(--secondary)}
 .jr-dot em{bottom:34px;font-style:normal;font-weight:700;color:var(--surface);background:var(--ink);border-radius:5px;padding:0 5px}
 .jr-dot .jr-note{top:34px;left:12px;max-width:190px;overflow:hidden;text-overflow:ellipsis;color:var(--ink);border-left:2px solid var(--wx-warn);padding-left:5px;z-index:1}.jr-dot .jr-note[data-left]{left:auto;right:12px}
 .sv-vue td button{white-space:nowrap;min-height:26px;padding:2px 8px;font-size:12.5px}.sv-vue td .sv-tools{flex-wrap:nowrap;gap:4px} :is(.jr-card,.sv-vue) td[data-tone=bad]{color:var(--danger);font-weight:650}:is(.jr-card,.sv-vue) td[data-tone=ok]{color:var(--wx-2);font-weight:650}
 `))
})();
