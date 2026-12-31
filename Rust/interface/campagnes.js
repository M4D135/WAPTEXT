;(()=>{
 'use strict';
 // Autour du panier : règle de passage, modèles gardés avec les réglages et compte rendu.
 // Rien n’est envoyé d’ici. Rust relit la règle à la simulation et les modèles à l’enregistrement.
 const home=$('lotsCart');if(!home||!window.wxCampagne)return;
 const clean=v=>typeof v==='string'||typeof v==='number'?String(v).trim():'',fold=v=>clean(v).toLowerCase(),arr=v=>Array.isArray(v)?v:[];
 const {number,plural}=window.wxFormat,can=key=>window.wxFeatures?.can(key)!==false;
 const box=(css,...nodes)=>{const n=el('div',css);n.append(...nodes);return n};
 const run=(id,text,im,fn,css='outline')=>{const b=button(text,im,css,()=>{if(!locked())fn()});b.type='button';b.id=id;return b};
 const field=(name,node)=>{const n=el('label','field');n.append(el('span','',name),node);return n};
 const input=(id,type,label)=>{const n=el('input');n.id=id;n.type=type;n.autocomplete='off';if(label)n.setAttribute('aria-label',label);return n};
 const tick=(id,text)=>{const n=input(id,'checkbox'),l=el('label','check');l.append(n,el('span','',text));return [n,l]};
 document.head.append(el('style','',`
 .cg-line{display:flex;flex-wrap:wrap;gap:9px 16px;align-items:end}.cg-line .field{min-width:0}.cg-line input[type=number]{width:96px}.cg-line input[type=time]{width:116px}.cg-line select{width:auto;max-width:min(320px,100%)}.cg-line input[type=text]{width:min(260px,100%)}
 .cg-days{display:flex;flex-wrap:wrap;gap:6px 12px;border:0;padding:0;margin:0}.cg-days legend{font-size:12.5px;padding:0;margin-bottom:5px}.cg-said{margin:0;font-size:12.5px;line-height:1.5}.cg-said:empty{display:none}
 #cgReport{width:min(860px,calc(100vw - 20px));max-height:calc(100vh - 26px);overflow:auto;border-radius:20px}#cgReport .dialog-content{padding:18px 22px;gap:12px}#cgReport h2{font-size:19px}#cgReport h3{font-size:14px;margin:4px 0 0}
 #cgReport table{width:100%;font-size:12.5px;border-collapse:collapse;text-align:left}#cgReport th,#cgReport td{padding:6px 9px;border-bottom:1px solid var(--line);overflow-wrap:anywhere;vertical-align:top}#cgReport td:last-child,#cgReport th:last-child{text-align:right;white-space:nowrap}
 #cgReport .cg-two{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(250px,100%),1fr));gap:6px 22px;align-items:start}
 #cgPreview{white-space:pre-wrap;overflow-wrap:anywhere;max-height:240px;overflow:auto;margin:0;font-size:12.5px;line-height:1.5}
 #cgSummary{margin-bottom:14px}`));

 // Une lecture WAPT parmi plusieurs, arrêtable. job : {stop,rid}. Un refus ou un arrêt ne vaut jamais une réponse vide.
 function read(job,op,arg,params={}){
  const halted=()=>Object.assign(Error('Lecture arrêtée.'),{halted:true});
  return new Promise((resolve,reject)=>{
   if(job.stop)return reject(halted());
   const context={direct:true,quiet:true,own:true,drop(){job.rid=0;reject(halted())},reply(r){
    job.rid=0;const data=r.data||{},error=clean(data.error||r.error);
    if(r.closed===true||data.closed===true){window.wxSource.expire(r);return reject(Error(error||'Session interrompue. Reconnectez-vous.'))}
    if(job.stop)return reject(halted());
    if(r.ok&&!error)resolve(data);else reject(Error(error||'Lecture impossible.'))
   }};
   if(send('Api',{op,arg,...params},context))job.rid=context.rid;else reject(Error('La lecture n’a pas pu démarrer. Une autre opération est peut-être en cours.'))
  })
 }
 const stop=job=>{if(!job)return;job.stop=true;if(job.rid)window.wxReads.stop(job.rid)};

 // --- Règle de passage. Sans règle, chaque échec demande une décision et l’audit n’est pas attendu.
 const DAYS=[['L','lundi'],['M','mardi'],['M','mercredi'],['J','jeudi'],['V','vendredi'],['S','samedi'],['D','dimanche']];
 const [audit,auditLine]=tick('cgAudit','Attendre un audit réussi du pilote'),[timed,timedLine]=tick('cgTimed','Préparer seulement dans une plage horaire');
 const limit=input('cgLimit','number'),from=input('cgFrom','time'),to=input('cgTo','time');
 limit.min=0;limit.max=50;limit.step=1;limit.required=true;from.required=to.required=true;
 const days=DAYS.map(([,title],i)=>tick('cgDay'+(i+1),title));
 const dayBox=el('fieldset','cg-days');dayBox.append(el('legend','','Jours'),...days.map(d=>d[1]));
 const hours=box('cg-line',field('De',from),field('À',to),dayBox);
 const ruleCard=box('card stack',box('title-row',box('icon-box',icon('shield')),box('fill',el('h2','','Règle de passage'),el('small','','Ce qui doit être vrai avant l’étape suivante. Au-delà du seuil, WAPTEXT demande « Poursuivre » ou « S’arrêter ».'))),
  box('cg-line',field('Échecs tolérés • 0 à 50 %',limit),auditLine,timedLine),hours);
 ruleCard.id='cgRule';
 const problem=()=>!can('campaignRule')?'':!limit.checkValidity()?'Seuil d’échecs : un nombre entier de 0 à 50 %.':
  !timed.checked?'':!from.value||!to.value||from.value===to.value?'Plage horaire : indiquez deux heures différentes.':days.some(d=>d[0].checked)?'':'Plage horaire : choisissez au moins un jour.';
 const rule=()=>!can('campaignRule')||problem()||!audit.checked&&!Number(limit.value)&&!timed.checked?null:
  {audit:audit.checked,limit:Number(limit.value),window:timed.checked?{from:from.value,to:to.value,days:days.flatMap((d,i)=>d[0].checked?[i+1]:[])}:null};
 function apply(v){
  const w=v?.window;
  audit.checked=v?.audit===true;limit.value=v?.limit||0;timed.checked=!!w;from.value=w?.from||'08:00';to.value=w?.to||'18:00';
  days.forEach((d,i)=>{d[0].checked=w?w.days.includes(i+1):i<5});hours.hidden=!timed.checked
 }
 apply(null);
 ruleCard.addEventListener('change',()=>{hours.hidden=!timed.checked;window.wxCampagne.sync()});

 // --- Modèles : des noms de paquets et des nombres, jamais un poste.
 let models=[];
 const choice=el('select');choice.id='cgModel';choice.setAttribute('aria-label','Modèle de campagne');
 const name=input('cgName','text');name.maxLength=64;name.placeholder='Par exemple Base bureautique';
 const said=el('p','cg-said');said.id='cgSaid';said.setAttribute('role','status');
 const tell=(text,kind='')=>{said.textContent=text;said.className='cg-said'+(kind?' note '+kind:'')};
 const picked=()=>models.find(m=>m.name===choice.value);
 const use=run('cgUse','Utiliser ce modèle','right',load),drop=run('cgDrop','Supprimer…','trash',()=>{
  const m=picked();if(!m)return;
  confirmBox('Supprimer ce modèle ?','« '+m.name+' » quitte vos réglages. Aucune campagne et aucun poste ne changent.','Supprimer',()=>{keep(models.filter(x=>x!==m));tell('Modèle « '+m.name+' » supprimé.')})
 }),save=run('cgSave','Enregistrer comme modèle','plus',store);
 const modelCard=box('card stack',box('title-row',box('icon-box',icon('list')),box('fill',el('h2','','Modèles de campagne'),el('small','','Paquets, ordre, vagues et règle de passage. Un modèle préremplit cet écran et n’envoie rien.'))),
  box('cg-line',field('Modèle',choice),use,drop),box('cg-line',field('Nom du nouveau modèle',name),save),said);
 modelCard.id='cgModels';home.before(modelCard,ruleCard);
 let state={busy:false,basket:0};
 function draw(){
  const held=choice.value;
  choice.replaceChildren(...(models.length?models.map(m=>new Option(m.name+' · '+plural(m.packages.length,'paquet'),m.name)):[new Option('Aucun modèle enregistré','')]));
  if(models.some(m=>m.name===held))choice.value=held;
  sync(state)
 }
 function sync(next){
  state=next;
  const why=state.busy?'Fermez d’abord la simulation en cours.':'';
  for(const n of ruleCard.querySelectorAll('input'))n.disabled=state.busy;
  for(const [b,off] of [[use,why||!models.length&&'Aucun modèle enregistré.'],[drop,!models.length&&'Aucun modèle enregistré.'],[save,!state.basket&&'Ajoutez d’abord des paquets au panier.']]){
   b.disabled=!!off;if(off)b.dataset.why=off;else delete b.dataset.why
  }
  summaryCard.hidden=!can('campaignReport')||!window.wxCampagne.report()
 }
 function keep(next){models=next;window.wxSaveStyle({campaignModels:next});draw()}
 function store(){
  const title=clean(name.value),waves=window.wxWaves.settings(),wrong=problem();
  if(!title)return tell('Donnez un nom au modèle.','warning');
  if(!waves)return tell('Vérifiez le pilote et la taille de vague.','warning');
  if(wrong)return tell(wrong,'warning');
  const next={name:title,packages:window.wxCampagne.basket(),...waves,...(rule()?{rule:rule()}:{})},old=models.find(m=>fold(m.name)===fold(title));
  const done=()=>{keep(old?models.map(m=>m===old?next:m):[...models,next]);choice.value=title;name.value='';tell('Modèle « '+title+' » enregistré avec vos réglages.')};
  if(old)return confirmBox('Remplacer ce modèle ?','« '+old.name+' » prend les paquets, les vagues et la règle affichés ici.','Remplacer',done,false);
  if(models.length>=20)return tell('Vingt modèles au maximum. Supprimez-en un.','warning');
  done()
 }
 // Le catalogue est relu avant de préremplir : un paquet retiré du dépôt se voit tout de suite.
 function load(){
  const m=picked();if(!m)return;
  const fill=(known,warning='')=>{
   const absent=known?m.packages.filter(p=>!known.has(fold(p))):[];
   if(!models.includes(m)||!window.wxCampagne.fill(m.packages,absent))return tell('Fermez d’abord la simulation en cours.','warning');
   window.wxWaves.apply(m);apply(m.rule||null);window.wxCampagne.sync();
   tell('Modèle « '+m.name+' » chargé. Rien n’est envoyé.'+(absent.length?' Absents du catalogue : '+absent.join(', ')+'.':known?'':' Le catalogue n’a pas pu être relu : la présence des paquets reste à vérifier.')+(warning?' '+warning:''),absent.length||!known||warning?'warning':'')
  };
  if(!catalogue(d=>fill(d&&new Set(arr(d.packages).map(p=>fold(p.name))),clean(d?.warning))))fill(null)
 }
 // done reçoit null si le catalogue n’a pas pu être lu : ce n’est pas un dépôt vide.
 function catalogue(done){
  let open=true;const end=d=>{if(open){open=false;window.removeEventListener('wxQuery',watch);done(d)}};
  const watch=({detail:q})=>{if(q.op==='catalog'&&q.status==='error')end(null)};
  window.addEventListener('wxQuery',watch);
  return window.wxSource.catalog(end)!==false||(end(null),true)
 }
 window.addEventListener('wxPrefs',({detail})=>{if(!Object.hasOwn(detail||{},'campaignModels'))return;
  const next=arr(detail.campaignModels).filter(m=>m&&typeof m==='object');
  // Un enregistrement refusé rend l’ancienne liste : ne pas laisser croire l’inverse.
  if(JSON.stringify(next)!==JSON.stringify(models))tell('');
  models=next;draw()});

 // --- Compte rendu : les fiches du moment de la campagne, trois preuves comptées à part.
 const dialog=el('dialog');dialog.id='cgReport';dialog.setAttribute('aria-labelledby','cgTitle');
 const title=el('h2','','Compte rendu de campagne');title.id='cgTitle';
 const body=box('stack'),note=el('p','cg-said');note.id='cgNote';note.setAttribute('role','status');
 const [people,peopleLine]=tick('cgPeople','Inclure les noms de postes'),preview=el('pre','panel-log');
 preview.id='cgPreview';preview.tabIndex=0;preview.setAttribute('aria-label','Aperçu du résumé');
 let shown=null;
 const say=(text,kind)=>{note.textContent=text;note.className='cg-said note '+(kind==='ok'?'success':'warning');window.notice(text,kind)};
 const write=()=>{preview.textContent=shown?window.wxBilan.text(shown,{names:people.checked}):''};people.onchange=write;
 const copy=run('cgCopy','Copier le résumé','copy',()=>send('Copy',{text:preview.textContent.replaceAll('\n','\r\n')},{direct:true,reply:r=>say(r.ok?'Résumé copié. Collez-le dans votre ticket.':r.error||'Copie impossible.',r.ok?'ok':'warn')}),'gradient');
 const saved=(r,extra)=>say(r.ok?'Fichier relu · '+clean(r.data?.path)+'. '+extra:r.error||'Export impossible.',r.ok?'ok':'warn');
 const csv=run('cgCsv','Exporter en CSV','download',()=>{
  const t=window.wxBilan.table(shown);send('ExportTable',{columns:t.headers,rows:t.rows},{direct:true,reply:r=>saved(r,'Fichier privé, contient des identifiants de postes.')})
 }),html=run('cgHtml','Exporter en HTML','download',()=>send('ExportPresentation',{format:'html',revision:window.wxSource.current()?.revision||0,report:deck(shown)},{direct:true,reply:r=>saved(r,'Synthèse sans nom de poste.')}));
 const close=run('cgClose','Fermer','close',()=>dialog.close(),'link');
 // Le journal du poste donne la cause, reconnue par Rust. Vingt postes au plus par clic, un par un.
 let reading=null;
 const causes=run('cgCauses','Lire les causes','logs',async()=>{
  if(reading)return stop(reading);
  const job=reading={stop:false,rid:0},rows=unread().slice(0,20),revision=window.wxSource.current()?.revision;let n=0,lost=0;
  causes.lastChild.textContent='Arrêter la lecture';
  try{
   for(const r of rows){
    note.textContent='Journal '+(++n)+' sur '+rows.length+' · '+clean(r.host.name)+'…';note.className='cg-said';
    try{
     const line=arr((await read(job,'tracking',r.host.uuid,{revision})).packages).find(p=>fold(p.name)===fold(r.package));
     if(line?.status==='ERROR')window.wxCampagne.cause(r.host.uuid,r.package,line.cause?window.wxErreurs.title(line.cause.key)+(line.cause.certain===true?'':' (à confirmer)'):window.wxErreurs.title('unknown'));else lost++
    }catch(e){if(e.halted||!window.wxSource.current())throw e;lost++}
   }
   say(plural(n-lost,'cause lue','causes lues')+(lost?', '+plural(lost,'journal sans réponse','journaux sans réponse'):'')+'.',lost?'warn':'ok')
  }catch(e){if(dialog.open)say(e.message,'warn')}
  finally{if(reading===job)reading=null;if(dialog.open&&window.wxCampagne.report()){shown=window.wxCampagne.report();show()}}
 });
 const unread=()=>arr(shown?.rows).filter(r=>['failed','blocked'].includes(r.state)&&r.cause==='Cause non relue'&&clean(r.host?.uuid));
 dialog.addEventListener('close',()=>stop(reading));
 const files=box('stack',box('actions',csv,html),el('small','','Le CSV contient des identifiants de postes : gardez-le privé. La synthèse HTML n’en contient pas.'));
 dialog.append(box('dialog-content stack',box('between',title,close),body,el('h3','','Résumé à coller'),peopleLine,preview,box('actions',copy,causes),note,files));
 document.body.append(dialog);
 const table=(label,heads,rows)=>{
  const t=el('table'),head=el('tr');t.setAttribute('aria-label',label);
  for(const h of heads){const n=el('th','',h);n.scope='col';head.append(n)}
  const top=el('thead'),main=el('tbody');top.append(head);
  for(const r of rows){const line=el('tr');for(const c of r)line.append(el('td','',c));main.append(line)}
  t.append(top,main);return box('stack',el('h3','',label),t)
 };
 const counted=r=>Object.entries(window.wxBilan.labels).filter(([k])=>r[k]);
 const auditOf=r=>{const a=r.audited;return a&&a.ok+a.warning+a.error?a:null};
 function open(){
  const r=window.wxCampagne.report();
  if(!can('campaignReport'))return window.wxFeatures.deny();
  if(!r)return window.notice('Aucune campagne simulée depuis l’ouverture de la session.','warn');
  if(document.querySelector('dialog[open]'))return;
  shown=r;people.checked=false;note.textContent='';note.className='cg-said';show();dialog.showModal();longest();copy.focus({preventScroll:true});dialog.scrollTop=0
 }
 // Des dizaines de vagues ou de sites prennent le tableau commun. Il mesure ses colonnes : la fenêtre s’ouvre d’abord.
 function longest(){
  for(const t of body.querySelectorAll('table')){const label=t.getAttribute('aria-label');window.wxTableau.adopt(t,{id:'cg'+label,label,search:true,scope:String(shown.at-(shown.elapsed||0))})}
 }
 function show(){
  const r=shown;write();
  const n=unread().length;causes.hidden=!n||!can('tracking')||!window.wxSource.current();causes.lastChild.textContent='Lire les causes ('+number(Math.min(n,20))+')';
  const a=auditOf(r),two=box('cg-two',
   table('Preuves',['Compteur','Nombre'],[['Demandes acceptées',number(r.accepted)],['Installations OK relues',number(r.installed)],a?['Audits OK relus',number(a.ok)+' sur '+number(a.ok+a.warning+a.error+a.unread)]:['Audits','Audit non relu']]),
   table('Résultats par état',['État','Installations'],counted(r).map(([k,label])=>[label,number(r[k])])),
   table('Vagues',['Vague','Relues / prévues'],r.waves.map(w=>[w.title,number(w.installed+w.already)+' / '+number(w.total)])),
   table('Sites',['Site','Postes'],r.sites.map(s=>[s.site,number(s.count)])));
  if(r.failures.length)two.append(table('Échecs par cause',['Cause','Nombre'],r.failures.map(f=>[f.cause,number(f.count)])));
  body.replaceChildren(el('p','',plural(r.hosts,'poste')+' · '+r.packages.join(', ')+' · '+plural(r.waves.length,'vague')+(r.accepted?'':'. Simulation seule, aucune demande acceptée')+'.'),two);
  csv.hidden=!can('tableExport');html.hidden=!can('slides');files.hidden=csv.hidden&&html.hidden;
  if(dialog.open)longest()
 }
 // Synthèse HTML par l’export des présentations : des nombres seulement, aucun nom de poste.
 function deck(r){
  const a=auditOf(r),color='#2d67eb',part=(id,title,type,rows,value=null,caption='')=>({id,title,section:'Campagne',type,color,value,caption,limit:20,raw:true,rows:rows.map(([label,n])=>({label:clean(label)||'–',value:n}))});
  const audits=a?[['Réussis',a.ok],['Avec avertissement',a.warning],['En erreur',a.error],['Non relus',a.unread]]:[];
  const widgets=[part('prevues','Installations prévues','number',[],r.total),part('acceptees','Demandes acceptées','number',[],r.accepted),part('relues','Installations OK relues','number',[],r.installed),
   part('audits','Audits OK relus','number',[],a?a.ok:null,a?'sur '+number(a.ok+a.warning+a.error+a.unread):'Audit non relu'),
   part('etats','Résultats par état','table',counted(r).map(([k,label])=>[label,r[k]])),part('vagues','Installations relues par vague','table',r.waves.map(w=>[w.title,w.installed+w.already])),
   part('causes','Échecs par cause','table',r.failures.length?r.failures.map(f=>[f.cause,f.count]):[['Aucun échec relevé',0]]),part('sites','Postes par site','table',r.sites.map(s=>[s.site,s.count])),
   ...(a?[part('audit','Audits relus','table',audits)]:[])];
  const at=(id,x,y,w,h)=>({id,x,y,w,h}),slides=[{title:'Synthèse',items:[...['prevues','acceptees','relues','audits'].map((id,i)=>at(id,i*25,0,25,30)),at('etats',0,32,50,68),at('causes',50,32,50,68)]},
   {title:'Périmètre',items:[at('vagues',0,0,50,a?60:100),at('sites',50,0,50,a?60:100),...(a?[at('audit',0,62,100,38)]:[])]}];
  return {title:'Compte rendu de campagne',source:'WAPT, états relus pendant la campagne',date:new Date(r.at).toLocaleString('fr-FR'),context:window.wxBilan.text(r),widgets,slides}
 }
 window.wxCompteRendu=Object.freeze({open});
 // Le même résumé depuis Suivi des opérations, au-dessus du journal.
 const summaryCard=box('card between',box('fill',el('h2','','Dernière campagne'),el('small','','Résumé à coller dans un ticket, avec un aperçu avant la copie.')),run('cgCopySummary','Copier le résumé','copy',open));
 summaryCard.id='cgSummary';summaryCard.hidden=true;$('Operations').prepend(summaryCard);
 window.wxCampagnes=Object.freeze({rule,problem,apply,sync,read,stop});
 for(const event of ['wxClear','wxLogout'])window.addEventListener(event,()=>{shown=null;if(dialog.open)dialog.close();tell('');sync(state)});
 window.addEventListener('wxFeaturesChanged',()=>sync(state));
 draw();window.wxCampagne.sync()
})();
