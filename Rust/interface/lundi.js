;(()=>{
 'use strict';
 // La réunion du lundi, étape par étape. Chaque étape attend un clic, dit son résultat et peut être sautée.
 // Une étape sautée ou en échec se lit sur la page concernée. Rien n’est envoyé à un poste.
 const R=window.wxResume,V=window.wxSupervision.vues,{number,plural}=window.wxFormat,DAY=864e5;
 const box=(css,...nodes)=>{const n=el('div',css);n.append(...nodes);return n};
 const press=(text,image,kind,run)=>{const b=button(text,image,kind,()=>{if(!locked()&&!b.disabled)run()});b.type='button';return b};
 const short=stamp=>window.wxJours.short(stamp);
 const STEPS=[
  ['board','Choisir le tableau','Partir d’un tableau existant ou d’un modèle.','Prendre ce tableau'],
  ['load','Charger le parc','Relire le parc sur le serveur WAPT.','Charger'],
  ['read','Relire les widgets expirés','Relire les indicateurs de l’annuaire dont la durée est dépassée.','Relire'],
  ['limits','Vérifier les seuils','Contrôler les seuils du tableau sur le relevé affiché.','Vérifier'],
  ['week','Comparer à la semaine d’avant','Chercher un résumé gardé de 5 à 9 jours plus tôt, sur le même périmètre.','Comparer'],
  ['pages','Préparer les pages','Répartir les widgets sur des pages, puis ouvrir la présentation.','Préparer']
 ];
 const LABEL={todo:'À faire',busy:'En cours',ok:'Fait',skip:'Sautée',fail:'Échec'},TONE={ok:'ok',skip:'warn',fail:'bad',busy:'info',todo:''};
 let state={},source='',ready=null,said='',watch=0;
 const of=id=>state[id]||{state:'todo',text:''};
 const over=id=>['ok','skip'].includes(of(id).state);
 const forget=(...ids)=>{for(const id of ids)delete state[id];ready=null};
 const AFTER=['read','limits','week','pages'];
 function set(id,value,text=''){
  state[id]={state:value,text};
  // Refaire une étape périme celles qui en dépendent.
  const i=STEPS.findIndex(s=>s[0]===id);if(value!=='busy')for(const [next] of STEPS.slice(i+1))delete state[next];
  if(id!=='pages')ready=null;
  refocus=id;V.redraw()
 }
 let refocus='';

 async function board(){
  const [kind,id]=[source[0],source.slice(2)];set('board','busy');
  try{await V.use(kind==='b'?id:'',kind==='t'?id:'');const b=V.active();source='b:'+b.id;set('board','ok',b.title+' · '+plural(b.widgets.length,'widget'))}
  catch(e){set('board','fail',str(e?.message)||'Tableau non choisi.')}
 }
 // Le relevé arrive par wxData. Un arrêt ou un refus ne laisse ni lecture ni relevé nouveau.
 function load(){
  if(V.demo()){set('load','ok','Données fictives déjà affichées.');return}
  said='';set('load','busy');
  if(!window.wxSource.hosts(()=>{},true)){set('load','fail','La console est occupée. Recommencez.');return}
  clearInterval(watch);
  watch=setInterval(()=>{
   if(of('load').state!=='busy'){clearInterval(watch);return}
   // Un relevé prêt attend parfois la fin d’une saisie. La barre d’état propose alors de l’afficher.
   if(locked()||window.wxSource.staged()||document.querySelector('dialog[open]')||window.wxReads.list().some(r=>r.op==='hosts'))return;
   clearInterval(watch);set('load','fail',said||'Lecture interrompue. Le relevé précédent reste affiché.')
  },300)
 }
 bridge?.addEventListener('message',({data:r})=>{if(r?.action==='Api'&&r.ok===false&&of('load').state==='busy')said=str(r.error)});
 window.addEventListener('wxData',()=>{
  forget(...AFTER);const s=window.wxSource.current();
  if(of('load').state==='busy'||of('load').state==='ok')state.load={state:'ok',text:'Relevé du '+short(s.stamp)+' · '+plural(s.hosts.length,'poste')};
  refocus='load'
 });
 window.addEventListener('wxClear',()=>{clearInterval(watch);state={};source='';ready=null});
 window.addEventListener('wxStale',()=>{if(of('load').state==='ok')forget('load',...AFTER)});

 async function read(){
  const old=V.expired();
  if(!old.length){set('read','ok','Aucun widget expiré.');return}
  const names=list=>list.slice(0,4).map(w=>w.title).join(', ')+(list.length>4?' et '+(list.length-4)+' autres':'');
  if(old.some(w=>w.metric.startsWith('adw-'))){
   set('read','busy');
   if(await V.refreshAD()!==true){set('read','fail','Annuaire non relu. Restent anciens ou absents : '+names(old)+'.');return}
  }
  // Une sonde se relit dans l’annuaire. Elle reste signalée ici et sur sa page.
  const left=V.readings(V.active()).filter(w=>w.expired||w.missing&&w.metric.startsWith('adw-'));
  if(left.length)set('read','fail','Encore à relire dans l’annuaire : '+names(left)+'.');else set('read','ok',plural(old.length,'widget relu','widgets relus')+'.')
 }
 const judged=()=>V.readings(V.active()).filter(w=>w.threshold!==null);
 function limits(){
  const all=judged(),on=all.filter(w=>w.alert),unknown=all.filter(w=>!w.verdict.known);
  if(!all.length){set('limits','ok','Aucun seuil dans ce tableau.');return}
  const text=(on.length?plural(on.length,'seuil atteint','seuils atteints')+' : '+on.map(w=>w.title).slice(0,4).join(', '):'Aucun seuil atteint')+(unknown.length?' · '+plural(unknown.length,'seuil')+' sans donnée : '+unknown.map(w=>w.title).slice(0,3).join(', '):'')+'.';
  if(unknown.length===all.length)set('limits','fail',text);else set('limits','ok',text)
 }
 function earlier(){
  const now=window.wxJours.current();
  if(!now?.point||now.partial||now.stale)return {why:'Le relevé affiché est partiel ou périmé.'};
  const near=window.wxJours.points().filter(p=>!p.loose&&now.at-p.at>=4.5*DAY&&now.at-p.at<=9.5*DAY).sort((a,b)=>Math.abs(now.at-a.at-7*DAY)-Math.abs(now.at-b.at-7*DAY))[0];
  if(!near)return {why:window.wxFeatures?.can('summaries')===false?'Les résumés du parc sont désactivés dans les réglages.':'Aucun résumé gardé de 5 à 9 jours plus tôt. La vue Tendances permet d’en garder un par jour.'};
  const c=R.compare(near,now.point);
  return c.reason?{why:'Résumé du '+short(near.stamp)+' écarté. '+c.reason}:{point:near,rows:c.rows.filter(r=>r.delta!==null)}
 }
 function week(){
  const got=earlier();
  if(got.why)set('week','fail',got.why);else set('week','ok','Résumé du '+short(got.point.stamp)+', même périmètre · '+plural(got.rows.length,'mesure')+'.')
 }
 // Pages du tableau, puis les pages ajoutées. Une étape sautée garde sa page, avec la raison pour titre.
 function pages(){
  const b=V.active(),list=V.current(),extra=[],blank=[];
  const table=(id,section,title,rows,caption)=>({id,title,section,type:'table',value:rows.length,caption:caption.slice(0,900),color:'#2866d1',slot:0,metric:'',rows,limit:20,raw:true});
  const read=list.filter(w=>w.value!==null),own=b.slides.length?b.slides:window.wxPresentation.compose(read.length?read:list),slides=structuredClone(own);
  const missing=(id,title)=>{const t=(title+' · étape sautée').slice(0,80);blank.push(t);slides.push({title:t,items:[]})};
  if(of('limits').state==='skip')missing('limits','Seuils');
  else{
   const rows=judged().filter(w=>w.alert).flatMap(w=>w.verdict.on.map(l=>({label:w.title+(l.group?' · '+l.group:'')+' (seuil '+number(l.limit)+')',value:l.value})));
   if(rows.length){extra.push(table('reunion-seuils','Seuils','Seuils atteints',rows.slice(0,200),'Relevé du '+short(V.snapshot().stamp)));slides.push({title:'Seuils atteints',items:[{id:'reunion-seuils',x:0,y:0,w:100,h:100}]})}
  }
  if(of('week').state==='skip')missing('week','Semaine d’avant');
  else{
   const {point,rows}=earlier(),from=short(point.stamp),to=short(window.wxJours.current().stamp),sheet=(id,title,key,x)=>{
    extra.push(table(id,'Semaine d’avant',title,rows.map(r=>({label:r.title,value:r[key]})),'Parc entier, même périmètre'));return {id,x,y:0,w:32,h:100}
   };
   slides.push({title:'Semaine d’avant',items:[sheet('reunion-avant','Le '+from,'before',0),sheet('reunion-apres','Le '+to,'after',34),sheet('reunion-ecart','Écart','delta',68)]})
  }
  const unread=of('read').state==='skip',old=of('load').state==='skip';
  const note=w=>{
   const src=V.current().find(x=>x.id===w.id),ad=/^(adw|probe)-/.test(w.metric);
   return unread&&ad?{...w,caption:('Étape sautée : annuaire non relu. '+(src?.missing||w.caption)).slice(0,1000)}:w
  };
  set('pages','ok',plural(slides.length,'page prête','pages prêtes')+(blank.length?' · '+plural(blank.length,'étape sautée signalée','étapes sautées signalées'):'')+'. La présentation s’ouvre sur ces pages.');
  ready={slides,extra,blank,note,context:old?'Parc non relu, relevé du '+short(V.snapshot().stamp):''}
 }
 const RUN={board,load,read,limits,week,pages};

 function draw(host){
  const b=V.active(),boards=V.boards();
  if(!source||source[0]==='b'&&!boards.some(x=>x.id===source.slice(2))||
   source[0]==='t'&&!Object.hasOwn(V.templates,source.slice(2)))source='b:'+b.id;
  // Un autre tableau choisi ailleurs périme la préparation.
  if(of('board').state==='ok'&&source!=='b:'+b.id){source='b:'+b.id;forget('board','limits','read','week','pages')}
  const card=box('card jr-card ln-card',box('sv-head',el('h2','','Réunion du lundi'),box('sv-tools',press('Tout reprendre','rotate','link',()=>{state={};ready=null;refocus='board';V.redraw()}))),
   el('p','sv-scope','Six étapes, une à la fois. Une étape en échec peut être sautée : sa page le dira. Aucune action n’est envoyée aux postes.'));
  if(V.filtered())card.append(box('note warning ln-note',el('span','','Un filtre du tableau de bord réduit les chiffres. Retirez-le pour présenter le parc entier.'),press('Effacer les filtres','close','link',()=>V.unfilter())));
  const list=el('ol','ln-steps'),at=STEPS.findIndex(([id])=>!over(id));
  STEPS.forEach(([id,title,what,verb],i)=>{
   const s=of(id),row=el('li'),told=box('ln-told',el('strong','',title),el('small','',s.text||what)),acts=box('sv-tools'),tag=el('span','tag wx-state',LABEL[s.state]);
   row.dataset.step=id;row.dataset.state=s.state;row.tabIndex=-1;if(TONE[s.state])tag.dataset.tone=TONE[s.state];
   if(i===at)row.setAttribute('aria-current','step');
   if(id==='board'){
    const pick=el('select');pick.setAttribute('aria-label','Tableau de la réunion');
    const mine=document.createElement('optgroup'),models=document.createElement('optgroup');mine.label='Vos tableaux';models.label='Modèles';
    for(const x of boards)mine.append(new Option(x.title,'b:'+x.id));for(const [k,[t]] of Object.entries(V.templates))if(k!=='blank')models.append(new Option(t,'t:'+k));
    pick.append(mine,models);pick.value=source;pick.disabled=s.state==='busy';pick.onchange=()=>{source=pick.value;if(of('board').state!=='todo'){const keep=source;forget('board','read','limits','week','pages');source=keep;V.redraw()}};acts.append(pick)
   }
   if(s.state!=='busy'){
    const again=over(id)||s.state==='fail',go=press(s.state==='fail'?'Réessayer':again?'Refaire':verb,'',i===at?'gradient':'link',()=>RUN[id]());
    go.dataset.run=id;go.setAttribute('aria-label',go.textContent.trim()+' · '+title);
    if(at>=0&&i>at){go.disabled=true;go.dataset.why='Terminez ou sautez d’abord : '+STEPS[at][1]+'.'}
    acts.append(go);
    if(i===at&&id!=='board'&&id!=='pages'){const skip=press('Passer cette étape','','link',()=>set(id,'skip',s.state==='fail'?'Sautée après un échec : '+s.text:'Sautée. '+(id==='load'?'Les pages indiquent la date du relevé affiché.':'La page concernée le mentionne.')));skip.dataset.skip=id;skip.setAttribute('aria-label','Passer cette étape · '+title);acts.append(skip)}
   }
   row.append(el('span','ln-num',String(i+1)),told,tag,acts);list.append(row)
  });
  card.append(list);
  if(ready){const open=press('Ouvrir la présentation','play','gradient',()=>V.present(ready));open.id='lnPresent';card.append(box('sv-tools sv-end',open))}
  host.append(card);
  if(refocus){const row=list.querySelector('[data-step='+refocus+']'),next=ready?$('lnPresent')||card.querySelector('#lnPresent'):list.querySelector('[aria-current] [data-run]');const free=!document.activeElement||document.activeElement===document.body;refocus='';if(free&&V.is('reunion'))queueMicrotask(()=>(next||row)?.focus({preventScroll:true}))}
 }
 V.add({id:'reunion',title:'Réunion',icon:'play',feature:'mondayMeeting',draw,print:()=>({title:'Réunion du lundi',sections:[{title:'Étapes',columns:['Étape','État','Résultat'],rows:STEPS.map(([id,title])=>[title,LABEL[of(id).state],of(id).text])}]})});
 document.head.append(el('style','',`
 .ln-steps{list-style:none;margin:0;padding:0}.ln-steps li{display:grid;grid-template-columns:26px minmax(0,1fr) auto auto;gap:6px 14px;align-items:center;padding:11px 0;border-top:1px solid var(--line);outline-offset:3px}
 .ln-num{width:24px;height:24px;border-radius:50%;display:grid;place-items:center;font-size:12px;font-weight:700;background:var(--wx-soft)}.ln-steps li[aria-current] .ln-num{background:var(--wx-accent);color:var(--surface)}
 .ln-told small{display:block;margin-top:2px;color:var(--secondary);overflow-wrap:anywhere}.ln-steps select{width:auto;max-width:230px}.ln-note{display:flex;flex-wrap:wrap;align-items:center;gap:8px}
 @media(max-width:900px){.ln-steps li{grid-template-columns:26px minmax(0,1fr) auto}.ln-steps li>.sv-tools{grid-column:2/-1}}
 `))
})();
