;(()=>{
 'use strict';
 // Note pour ticket : un aperçu à relire, puis une copie. Rien ne part vers un outil tiers.
 const {options,build}=window.wxNote,{date}=window.wxFormat;
 const box=(css,...nodes)=>{const n=el('div',css);n.append(...nodes);return n};
 const id=(key,n)=>{n.id='tk'+key;return n};
 const cmd=(key,text,im,fn,css='outline')=>id(key,button(text,im,css,()=>{if(!locked())fn()}));
 document.head.append(el('style','',[
 '#fcTicketDialog{width:min(780px,calc(100vw - 20px));max-height:calc(100vh - 26px);overflow:auto;border-radius:20px}#fcTicketDialog .dialog-content{padding:18px 22px;gap:12px}#fcTicketDialog h2{font-size:19px;overflow-wrap:anywhere}#fcTicketDialog small{font-size:12px;line-height:1.5}',
 '.tk-choices{display:flex;flex-wrap:wrap;gap:8px 18px;border:0;padding:0;margin:0}.tk-choices legend{font-size:12.5px;font-weight:650;padding:0;margin-bottom:7px}#tkNote{min-height:120px;max-height:calc(100vh - 400px);overflow:auto;white-space:pre-wrap;overflow-wrap:anywhere;user-select:text;font-size:12.5px;line-height:1.6;margin:0}.tk-reads{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(300px,100%),1fr));gap:0 26px}.tk-read{display:flex;flex-wrap:wrap;gap:8px 12px;align-items:center;justify-content:space-between;padding:8px 0;border-top:1px solid var(--line)}'
 ].join('\n')));
 const panel=el('dialog');panel.id='fcTicketDialog';panel.setAttribute('aria-labelledby','tkTitle');
 const title=id('Title',el('h2')),close=cmd('Close','Fermer','close',()=>panel.close(),'link');
 const choices=id('Choices',el('fieldset','tk-choices'));choices.append(el('legend','','Ajouter à la note'));
 const include=new Map(options.map(o=>{
  const n=id('With-'+o.id,el('input')),label=el('label','check');n.type='checkbox';n.onchange=draw;
  label.append(n,el('span','',o.label));choices.append(label);return [o.id,n]
 }));
 const hidden=id('Hidden',el('small')),preview=id('Note',el('pre','panel-log')),said=id('Said',el('p'));
 preview.tabIndex=0;preview.setAttribute('aria-label','Aperçu de la note');said.setAttribute('role','status');
 const directory=box('tk-read'),windows=box('tk-read');
 const readCard=cmd('ReadCard','Lire Active Directory','rotate',askCard),readService=cmd('ReadService','Lire le service','rotate',askService);
 const directoryInfo=el('span'),serviceInfo=el('span');
 directory.append(directoryInfo,readCard);windows.append(serviceInfo,readService);
 const copy=cmd('Copy','Copier la note','copy',()=>{
  if(!send('Copy',{text:preview.textContent},{direct:true,reply:r=>say(r.ok?'Note copiée. Collez-la dans votre outil.':r.error||'Copie impossible.',r.ok?'ok':'error')}))say('La copie n’a pas pu démarrer.','error')
 },'gradient');
 panel.append(box('dialog-content stack',box('between',title,close),el('p','','Relisez l’aperçu avant de le copier. Rien n’est envoyé.'),choices,preview,hidden,box('tk-reads',directory,windows),box('between',said,copy)));
 document.body.append(panel);
 // asking : lecture du service en cours. Fermer puis rouvrir la note du même poste la retrouve.
 let host=null,service=null,asking=null,trouble='';
 const say=(text,kind)=>{said.textContent=text;notice(text,kind)};
 const can=key=>window.wxFeatures?.can(key)!==false;
 function askService(){
  const ask=asking={target:pc()};
  const end=(got,why='')=>{
   if(asking!==ask)return false;
   asking=null;
   // La réponse ne vaut que pour la note ouverte sur ce poste.
   if(!panel.open||ask.target!==pc())return false;
   if(got)service=got;
   trouble=why;draw();return true
  };
  trouble='';draw();
  if(!send('Service',{},{direct:true,view:windows,reply(r){
   if(end(r.ok?{state:r.data?.state,mode:r.data?.mode,at:Date.now()}:null,r.ok?'':r.error||'lecture impossible.'))say(r.ok?'Service WAPT lu.':r.error||'Service WAPT illisible.',r.ok?'ok':'error')
  },drop(){end(null,'lecture interrompue.')}}))end(null,'la lecture n’a pas pu démarrer.')
 }
 // Un refus se lit ici : la barre d’état est derrière la fenêtre.
 function askCard(){
  const asked=host;said.textContent='Lecture de l’annuaire…';
  window.wxFiche.readCard(why=>{if(panel.open&&host===asked)said.textContent=why||'Active Directory lu.'})
 }
 function draw(){
  if(!host)return;
  const data=window.wxFiche.data(),chosen=Object.fromEntries([...include].map(([key,n])=>[key,n.checked]));
  const seen=window.wxFicheResume.read(data),check=can('findings')?{rows:seen.findings.map(f=>({title:f.title,state:f.state,text:f.value}))}:null;
  const got=build({host:data.live,ad:data.card,service,check,compare:seen.compare,stamp:wxSource.current()?.stamp},{include:chosen});
  preview.textContent=got.text;
  hidden.textContent=got.hidden.length?'Non inclus dans cette note · '+got.hidden.join(', ')+'.':'Toutes les données choisies sont incluses.';
  directory.hidden=!can('Annuaire');windows.hidden=!can('Service');
  directoryInfo.textContent=data.card?'Annuaire · lu à '+date(data.card.at,{relative:false}).slice(-5):'Annuaire · non lu';
  readCard.lastElementChild.textContent=data.card?'Relire Active Directory':'Lire Active Directory';readCard.disabled=!window.wxFiche.canRead();
  serviceInfo.textContent='Service WAPT · '+[asking?'lecture en cours…':trouble,service?'lu à '+date(service.at,{relative:false}).slice(-5):asking||trouble?'':'non lu'].filter(Boolean).join(' · ');
  readService.lastElementChild.textContent=service?'Relire le service':'Lire le service';
  readService.disabled=!!asking;readService.dataset.why='La lecture est en cours.'
 }
 // Chaque ouverture repart sans donnée personnelle : un choix fait pour un ticket ne vaut pas pour le suivant.
 function open(target){
  if(!can('ticket'))return window.wxFeatures.deny();
  if(locked()||panel.open||document.querySelector('dialog[open]')||target&&!wxSource.selectTarget(target))return false;
  host=window.wxFiche.data().host;
  if(!host){notice('Choisissez une fiche WAPT unique pour préparer une note.','warn');return false}
  if(asking?.target!==pc())asking=null;
  service=null;trouble=said.textContent='';for(const [key,n] of include)n.checked=options.find(o=>o.id===key).checked;
  title.textContent='Note pour ticket · '+(String(host.name||host.fqdn||'').trim()||'Poste');
  draw();panel.showModal();panel.scrollTop=0;close.focus({preventScroll:true});return true
 }
 panel.addEventListener('close',()=>{if(!panel.open)host=null});
 window.addEventListener('wxFiche',()=>{
  if(!panel.open)return;
  if(window.wxFiche.data().host!==host){panel.close();notice('Le poste ou le relevé a changé. Rouvrez la note.','warn');return}
  draw()
 });
 for(const event of ['wxClear','wxLogout'])window.addEventListener(event,()=>panel.open&&panel.close());
 $('fcTicket').onclick=()=>{if(!locked())open()};
 window.wxTicket=Object.freeze({open})
})();
