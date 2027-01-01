;(()=>{
 'use strict';
 const byId=id=>document.getElementById(id);
 const deploy=byId('deploiement'),wads=byId('wads'),acl=byId('acl');
 if(!deploy||!wads||!acl||deploy.dataset.ready)return;
 deploy.dataset.ready='1';
 const clean=x=>String(x??'').trim();
 const norm=x=>clean(x).toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g,'');
 const fmt=n=>Number(n).toLocaleString('fr-FR');
 const arr=v=>Array.isArray(v)?v:[];
 const selected=()=>arr(window.wxAdmin?.targets?.());
 const ids=items=>items.map(item=>clean(item.uuid));
 const signature=items=>JSON.stringify(items.map(h=>[clean(h.uuid).toLowerCase(),clean(h.name),clean(h.fqdn)]));
 const bytes=n=>n>=1073741824?fmt(Math.round(n/10737418.24)/100)+' Gio':n>=1048576?fmt(Math.round(n/10485.76)/100)+' Mio':n>=1024?fmt(Math.round(n/1024))+' Kio':fmt(n)+' o';
 const el=(tag,cls='',text='')=>{const n=document.createElement(tag);n.className=cls;n.textContent=text;return n};
 function box(cls,...children){const n=el('div',cls);n.append(...children);return n}
 function identify(n,id){n.id=id;return n}
 function ico(name){return window.icon(name)}
 function button(text,icon,fn,cls='outline'){
  const n=el('button',cls);n.type='button';
  if(icon)n.append(ico(icon));n.append(el('span','',text));
  n.onclick=()=>{if(!locked())fn()};return n
 }
 function field(title,n){
  const label=el('label','field');label.append(el('span','',title),n);return label
 }
 function input(id,title,type='text'){
  const n=el('input');n.type=type;if(id)n.id=id;n.setAttribute('aria-label',title);
  n.placeholder=title;n.autocomplete='off';n.spellcheck=false;return n
 }
 function select(id,title,options){
  const n=el('select');if(id)n.id=id;n.setAttribute('aria-label',title);
  for(const [key,text] of options)n.add(new Option(text,key));return n
 }
 function heading(icon,title,detail){
  return box('title-row fill',box('icon-box',ico(icon)),box('fill',el('h2','',title),detail||''))
 }
 function card(...children){return box('card pa-card',...children)}
 function tag(text,cls='blue'){return el('span','tag '+cls,text)}
 function message(){
  const n=el('div');n.hidden=true;n.setAttribute('role','status');
  n.set=(value='',kind='')=>{n.className='note '+kind;n.textContent=value;n.hidden=!value};
  return n
 }
 function metric(label,value,cls=''){
  return box('pa-metric '+cls,el('span','caps',label),el('strong','',value))
 }
 const css=el('style','',`
 .pa-admin{font-variant-numeric:tabular-nums;overflow-wrap:anywhere;gap:12px}
 .pa-admin .pa-card{gap:13px;padding:17px 19px}
 .pa-admin .pa-hero{background:radial-gradient(ellipse at 98% 0%,#dfe2ff,transparent 58%),linear-gradient(130deg,#f4fbff,#fff 78%);border-color:#bcd3f9}
 .pa-admin .pa-hero .icon-box,.pa-admin .pa-main{background:linear-gradient(115deg,#086bdc,#5952ef);color:#fff;box-shadow:0 3px 9px #3961d128}
 .pa-admin button.pa-main:hover:not(:disabled){background:linear-gradient(115deg,#0658bb,#453cdb)}
 .pa-admin .pa-card h2{color:#193660;font-size:16px}
 .pa-admin .pa-card .title-row small{display:block;margin-top:3px}
 .pa-admin .note{font-size:12px;line-height:1.55}
 .pa-admin .pa-metrics{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(126px,100%),1fr));gap:9px}
 .pa-admin .pa-metric{border:1px solid #dfe8f9;background:linear-gradient(140deg,#fff,#f3f8ff);border-radius:11px;padding:10px 12px}
 .pa-admin .pa-metric strong{display:block;font-size:20px;letter-spacing:-.4px;color:#234e99;margin-top:3px}
 .pa-admin .pa-metric .caps{font-size:10px}
 .pa-admin .pa-metric.warn strong{color:#91510a}
 .pa-admin .pa-metric.ok strong{color:#007562}
 .pa-admin .pa-metric.bad strong{color:#b12441}
 .pa-admin .tag.bad{color:#9e2940;background:#ffe8ef}
 .pa-admin .pa-flow{display:flex;align-items:flex-end;flex-wrap:wrap;gap:9px}
 .pa-admin .pa-flow .field{flex:1;min-width:min(100%,183px)}
 .pa-admin .pa-flow button{min-height:38px}
 .pa-admin{--tw-height:40vh}
 .pa-admin .pa-empty{background:#f7faff;border:1px dashed #cbd9ed;border-radius:10px;color:var(--secondary);padding:13px;font-size:13px}
 .pa-admin details>summary{cursor:pointer;font-size:13px;font-weight:600;color:#1c54a8}
 .pa-admin details[open]>summary{margin-bottom:11px}
 .pa-admin .pa-picker{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:9px}
 .pa-admin button.pa-choice{align-items:flex-start;justify-content:start;padding:12px;text-align:left;gap:10px;min-width:0;background:white;white-space:normal}
 .pa-admin .pa-choice strong,.pa-admin .pa-choice small{display:block}
 .pa-admin .pa-choice strong{font-size:13px;color:#274872}
 .pa-admin .pa-choice small{font-size:11.5px;line-height:1.4;margin-top:4px;font-weight:400}
 .pa-admin .pa-choice svg{color:#426dc5}
 .pa-admin .pa-choice[aria-pressed=true]{background:linear-gradient(130deg,#f1f7ff,#eff1ff);border-color:#5988ed;box-shadow:inset 0 0 0 1px #5988ed}
 .pa-admin .pa-choice[aria-pressed=true] strong{color:#144db7}
 .pa-admin .pa-choice[aria-pressed=true] svg{color:#2958ed}
 .pa-admin progress{width:100%;height:13px;accent-color:#2d67eb}
 .pa-admin .pa-counters{display:flex;flex-wrap:wrap;align-items:baseline;gap:4px 22px;font-size:13px}
 .pa-admin .pa-counters strong{font-size:16px;margin-left:5px}
 .pa-admin [data-step-act] span{white-space:nowrap}
 .pa-admin .pa-verdict small{display:block;margin-top:4px;line-height:1.4}
 .pa-admin .pa-decision{flex-direction:column;align-items:stretch;gap:9px}
 .pa-admin .pa-tips{margin:0;padding:0 0 0 19px;font-size:13px;color:#29466e}
 .pa-admin .pa-tips li+li{margin-top:5px}
 #deploy-confirm{width:min(725px,calc(100vw - 32px))}
 #deploy-confirm{--tw-height:24vh}
 #deploy-confirm .dialog-content{gap:12px}
 #deploy-confirm p{white-space:pre-line;line-height:1.55}
 #deploy-confirm .pa-dialog-controls{display:flex;gap:8px;justify-content:flex-end;flex-wrap:wrap}
 @media(max-width:850px){.pa-admin .pa-picker{grid-template-columns:repeat(2,minmax(0,1fr))}}
 @media(max-width:580px){.pa-admin .pa-picker{grid-template-columns:minmax(0,1fr)}.pa-admin .pa-card{padding:12px}.pa-admin button.pa-choice{padding:10px}.pa-admin .title-row{flex-wrap:nowrap}}
 `);
 document.head.append(css);
 for(const root of [deploy,wads,acl])root.classList.add('pa-admin');
 let generation=0,selectionKey='',catalogSerial=0;
 function call(op,params,done,fail){
  const g=generation;
  if(locked())return;
  if(typeof window.wxAdmin?.call!=='function'){fail('Ouvrez WAPTEXT avec le lanceur Windows.');return}
  window.wxAdmin.call(op,params,data=>{if(g===generation)done(data)},(e,effect)=>{
   if(g===generation)fail(clean(e)||'Opération interrompue.',effect)
  })
 }
 // Le tableau commun, avec le choix rapide propre à la liste et le lien vers le suivi des paquets.
 function grid(title,columns,items,filter,track){
  const cells=new Map(items.map(row=>[row,columns.map(([key,,format])=>format?format(row[key],row):clean(row[key]))]));
  const choice=filter?select('',filter.label,[['',filter.label],...filter.options]):null;
  const made=window.wxTableau.list({label:title,rows:items,controls:choice?[choice]:[],columns:[
   ...columns.map(([key,label,,act],i)=>{
    const said=r=>{const c=cells.get(r)[i],t=c?.textContent??String(c??'');return t==='–'?'':t};
    // Une taille se range par ses octets, pas par son texte.
    return {key:'c'+i,title:label,pinned:!i,act,filter:act?false:undefined,value:r=>typeof r[key]==='number'?r[key]:said(r),text:said,cell(r,td){const c=cells.get(r)[i];td.title=said(r);td.append(c||'–')}}
   }),
   ...(track?[{key:'suivi',title:'Suivi WAPT',act:true,filter:false,min:130,cell(r,td){td.append(track([r]));td.onclick=e=>e.preventDefault()}}]:[])
  ]});
  if(choice)choice.onchange=()=>made.grid.setView(items.filter(r=>!choice.value||r[filter.key]===choice.value));
  return made.root
 }
 function disclosure(text,...children){
  const n=el('details');n.append(el('summary','',text),...children);return n
 }
 function targetGrid(items){return grid('Postes sélectionnés',[['name','Poste'],['fqdn','Nom DNS'],['uuid','UUID WAPT']],items)}
 const selectionPanels=[];
 function selectionPanel(){
  const count=el('h2'),caption=el('small'),details=disclosure('Voir les postes');
  const go=button('Choisir les postes','fleet',()=>window.show('Postes'));
  const root=card(box('between',box('title-row fill',box('icon-box',ico('monitor')),box('fill',count,caption)),go),details);
  root.classList.add('pa-hero');
  selectionPanels.push(items=>{
   count.textContent=items.length?fmt(items.length)+(items.length>1?' postes sélectionnés':' poste sélectionné'):'Aucun poste sélectionné';
   go.lastChild.textContent=items.length?'Modifier la sélection':'Choisir les postes';
   caption.textContent=items.length?'Sélection de la page Postes, toutes pages confondues.':'Cochez les machines dans Postes et vérifiez les filtres.';
   details.open=false;details.hidden=!items.length;
   details.replaceChildren(details.firstElementChild);
   details.ontoggle=()=>{if(details.open&&details.childElementCount===1)details.append(targetGrid(items))}
  });
  return root
 }
 const operations=[
  ['install','Installer','Déployer un paquet du dépôt.','download',true],
  ['remove','Désinstaller','Retirer un paquet des postes.','trash',true],
  ['auditPackage','Auditer un paquet','Contrôler le paquet indiqué.','scan',true],
  ['audit','Auditer les postes','Lancer les audits WAPT.','inventory',false],
  ['update','Actualiser l’index','Relire les dépôts WAPT.','rotate',false],
  ['upgrade','Mettre à niveau','Appliquer les mises à jour en attente.','upload',false]
 ];
 let capability=null,operation=operations[0],sending=false,planSerial=0;
 const err=message(),ops=box('pa-picker');ops.setAttribute('role','group');ops.setAttribute('aria-label','Action distante');
 const START='Le contrôle lit le client WAPT de ce PC, le certificat et le dépôt. Rien n’est envoyé.';
 const capabilityMsg=el('small','',START);
 const verify=identify(button('Contrôler avant l’envoi','shield',capabilities),'deploy-check');
 const control=window.wxPreenvoi.preflight({verify,note:capabilityMsg,packages:preflightNames});
 const pkg=input('deploy-package','Nom exact du paquet WAPT');
 pkg.placeholder='Ex. tis-7zip';pkg.maxLength=255;
 // La liste regroupe les versions. Seul le nom entre dans la demande, après préparation.
 const catalog=window.wxPackages.create({id:'deploy-catalog',versions:false,onPick:name=>{
  pkg.value=name;planSerial++;renderFav();err.set();syncDirect()
 }});
 // Les catégories sont des raccourcis de recherche. Seul un nom de paquet est proposé à l'agent.
 let availablePackages=[],kind='Tout';
 const types=new Map([
   ['Tout',null],['EXE / MSI',/\b(exe|msi|msix|setup|installateur)\b/],
   ['Scripts',/\b(script[s]?|cmd|bat|vbs|js|ps1|py|python|powershell|node|wscript)\b/],
   ['Diagnostic',/\b(diagnostic[s]?|audit|bilan|controle|inventaire)\b/],
   ['Horaires',/waptext-horaires/]
 ]);
 const launchBar=box('actions'),favorites=box('actions'),mini=el('small','',
  'Le lanceur utilise les paquets du dépôt. Les catégories se basent sur le nom et la description. Le paquet doit déjà contenir le programme ou le script et être approuvé pour les postes visés.');
 const launch=box('stack',box('between',el('h3','','Lanceur WAPT'),launchBar),mini,favorites);
 launch.hidden=true;
 const starred=new Set();
 const star=button('Épingler pour la session','plus',()=>{
  const item=availablePackages.find(p=>p.name===pkg.value.trim());
  if(!item){err.set('Choisissez un paquet du catalogue chargé.','warning');return}
  if(starred.has(item.name))starred.delete(item.name);
  else if(starred.size<12)starred.add(item.name);
  else{err.set('Douze raccourcis actifs. Retirez un favori.','warning');return}
  renderFav()
 },'outline');
 function renderFav(){
  favorites.replaceChildren(star);
  star.textContent=starred.has(pkg.value.trim())?'Retirer des favoris':'Épingler pour la session';
  for(const name of starred)favorites.append(button(name,'box',()=>{
   if(!availablePackages.some(p=>p.name===name))return;
   kind='Tout';filterPackages();pkg.value=name;pkg.dispatchEvent(new Event('input',{bubbles:true}))
  },'soft'))
 }
 function filterPackages(){
  const rule=types.get(kind);
  const items=availablePackages.filter(r=>!rule||rule.test(norm([r.name,r.description].join(' ').replaceAll('_',' '))));
  catalog.load(items);catalog.reflect(pkg.value.trim());
  for(const b of launchBar.children){const yes=b.textContent===kind;b.setAttribute('aria-pressed',String(yes));b.className=yes?'gradient':'outline'}
  renderFav()
 }
 function indexPackages(rows){
  availablePackages=rows.filter(r=>r&&clean(r.name));kind='Tout';launch.hidden=!availablePackages.length;
  for(const name of starred)if(!availablePackages.some(r=>r.name===name))starred.delete(name);
  if(launch.hidden){catalog.clear();favorites.replaceChildren()}else filterPackages()
 }
 for(const title of types.keys())launchBar.append(button(title,'',()=>{
  kind=title;pkg.value='';planSerial++;filterPackages();err.set();syncDirect();catalog.search.focus()
 }));
 pkg.addEventListener('input',renderFav);

 let catalogAsked=false;
 const loadCatalog=button('Charger le catalogue','box',()=>{
  const serial=++catalogSerial;catalogAsked=true;err.set();
  if(!window.wxSource?.catalog){err.set('Catalogue indisponible. Saisissez le nom exact du paquet.','warning');return}
  window.wxSource.catalog(data=>{
   if(serial!==catalogSerial)return;
   const rows=arr(data?.packages),available=rows.some(p=>clean(p?.name));
   indexPackages(rows);
   err.set(data?.warning||(!available?'Catalogue vide. Saisissez le nom exact du paquet.':''),'warning');
   if(operation[4]&&!deploy.hidden&&(document.activeElement===loadCatalog||focusFree()))(available?catalog.search:pkg).focus()
  })
 });
 // Lu depuis un autre écran, il sert aussi ici : inutile de le redemander.
 window.addEventListener('wxCatalog',({detail})=>{if(deploy.hidden&&!sending)indexPackages(arr(detail?.packages))});
 // Le catalogue déjà lu reste utilisable. L’échec s’explique ici jusqu’au geste suivant.
 window.addEventListener('wxQuery',({detail:q})=>{
  if(q.op!=='catalog'||q.status==='running'||!catalogAsked)return;
  catalogAsked=false;
  if(q.status==='error'){err.set(q.error,'warning');window.wxCoupure.failure(err,q.error,()=>loadCatalog.click())}
 });
 const pkgRow=box('stack',box('pa-flow',field('Paquet WAPT',pkg),loadCatalog),launch,catalog.root);
 const preview=identify(button('Préparer la demande','right',prepareDeploy,'pa-main'),'deploy-prepare');
 const explanation=el('small');let directReady=false;
 // Sa propre classe : la carte garde sa mise en forme quand elle passe au Suivi.
 const outcome=identify(box('stack pa-admin'),'deploy-outcome');outcome.hidden=true;
 const progress=el('progress');progress.setAttribute('aria-label','Progression de l’envoi WAPT');
 let stageContext='';
 const stage=el('p'),stop=button('Arrêter','stop',()=>{},'danger');
 stop.onclick=()=>{if(sending){byId('stop')?.click();stop.disabled=true}};
 const running=card(box('between',stage,stop),progress,el('small','','L’arrêt laisse en place les demandes déjà envoyées.'));running.hidden=true;
 deploy.append(selectionPanel(),control.root,
  card(heading('play','Action à envoyer'),ops,pkgRow,err,box('between',box('fill',explanation),preview)),running,outcome);
 for(const item of operations){
  const b=button('','',()=>choose(item),'outline pa-choice');
  b.dataset.deployOp=item[0];b.replaceChildren(ico(item[3]),box('fill',el('strong','',item[1]),el('small','',item[2])));
  ops.append(b)
 }
 const enabled=item=>window.wxFeatures?.can('deploy.'+item[0])!==false;
 function choose(item){
  if(!enabled(item))return;
  operation=item;planSerial++;pkgRow.hidden=!item[4];addPkg.hidden=item[0]!=='install';err.set();
  for(const b of ops.children)b.setAttribute('aria-pressed',String(b.dataset.deployOp===item[0]));
  updateButtons()
 }
 pkg.oninput=()=>{planSerial++;err.set();catalog.reflect(pkg.value.trim());syncDirect()};
 function capabilities(){
  const names=preflightNames(),checked=window.wxFeatures?.can('preflight')!==false;
  capability=null;capabilityMsg.textContent='Vérification en cours…';err.set();updateButtons();
  call('Capabilities',checked?{packages:names||[]}:{},data=>{
   capability=data;control.take(data,names);
   capabilityMsg.textContent=[data.version?'wapt-get '+data.version:'',data.available?'Commandes disponibles. Les droits restent à vérifier à l’envoi.':data.reason||'Client incompatible.'].filter(Boolean).join(' · ');
   if(data.available&&!arr(data.actions).includes(operation[0])){
    const possible=operations.find(i=>enabled(i)&&arr(data.actions).includes(i[0]));if(possible)choose(possible)
   }
   updateButtons()
  },text=>{capabilityMsg.textContent=text;control.take({available:false,reason:text});updateButtons()})
 }
 // Paquets de la demande en vue : le panier dans Lots ou pendant une campagne, sinon le paquet saisi. null : l’action n’installe rien.
 function preflightNames(){
  if(campaign||cart.parentNode===cartHome)return [...basket];
  if(operation[0]!=='install')return null;
  const name=pkg.value.trim();return name?/^[a-z0-9][a-z0-9_.+-]{0,254}$/i.test(name)?[name]:[]:[...basket]
 }
 // Postes cochés moins ceux mis de côté pour la session.
 const sendable=()=>selected().filter(h=>!window.wxPreenvoi.isAside(h));
 function reserved(){
  return !!campaign&&operation[0]==='install'&&basket.some(name=>norm(name)===norm(pkg.value))
 }
 function syncDirect(){
  const blocked=reserved();
  preview.disabled=!directReady||blocked||!enabled(operation);
  // Sans poste coché, l’aide commune des boutons grisés donne la cause.
  preview.dataset.why=!enabled(operation)?'Aucune action activée dans les réglages.':blocked?'Ce paquet est dans la campagne ouverte.':
   !selected().length?'':!sendable().length?'Tous les postes cochés sont mis de côté.':!capability?'Lancez d’abord le contrôle avant l’envoi.':capability.available?'Ce client WAPT ne propose pas cette action.':capabilityMsg.textContent;
  if(!enabled(operation)){explanation.textContent='Aucune action activée dans les réglages.';return}
  const held=selected().length-sendable().length;
  control.draw();
  explanation.textContent=(held?fmt(held)+(held>1?' postes mis de côté ne recevront rien. ':' poste mis de côté ne recevra rien. '):'')+(blocked?'Ce paquet est dans la campagne ouverte. Utilisez son étape dans le panier ou fermez la simulation.':
   'L’envoi nécessite une confirmation distincte. Un échec interrompt les demandes suivantes.')
 }
 function prepareDeploy(){
  if(reserved()||!enabled(operation))return;
  const name=operation[4]?pkg.value.trim():'',op=operation[0],uuids=ids(sendable());
  if(!capability?.available||!arr(capability.actions).includes(op)||!uuids.length)return;
  if(operation[4]&&!/^[a-z0-9][a-z0-9_.+-]{0,254}$/i.test(name)){
   pkg.focus();err.set('Indiquez un seul nom de paquet, sans version ni paramètre.','warning');return
  }
  const serial=++planSerial;err.set();
  call('Deploy',{operation:op,package:name,uuids},data=>{
   if(data.blocked){if(serial===planSerial)waiting(data);return}
   const wanted=new Set(uuids.map(norm)),returned=new Set(ids(arr(data.targets)).map(norm));
   if(serial!==planSerial||signature(selected())!==selectionKey||!data.token||!clean(data.question)||
     data.op!==op||clean(data.package)!==name||data.count!==uuids.length||arr(data.targets).length!==uuids.length||
     returned.size!==uuids.length||wanted.size!==uuids.length||[...returned].some(id=>!id||!wanted.has(id))){
    err.set('La sélection ou la demande a changé. Vérifiez les postes et recommencez.','warning');return
   }
   if(data.catalog)control.take({catalog:data.catalog},[name]);
   showPlan(data,serial)
  },text=>err.set(text,'warning'))
 }
 // Rust a refusé avant tout aperçu : un envoi précédent attend sa relecture.
 function waiting(data){
  const stuck=new Set(arr(data.uuids).map(norm)),bar=box('actions');
  err.set(data.message,'warning');
  if(!data.live&&window.wxSends)bar.append(identify(button('Relire les états','rotate',()=>window.wxSends.read(left=>{
   if(!left)err.set('Envois vérifiés. Vous pouvez préparer la demande.','success')
  })),'deploy-read'));
  if(stuck.size&&stuck.size<selected().length)bar.append(identify(button('Garder les autres postes','fleet',()=>keepOthers(stuck)),'deploy-others'));
  if(bar.childElementCount)err.append(bar)
 }
 function keepOthers(done){
  const lot=window.wxPostes?.batchInfo?.(),hosts=selected();
  const rest=arr(lot?.indices).filter((_,i)=>!done.has(norm(hosts[i]?.uuid)));
  if(!window.wxPostes?.useBatch?.(rest,lot?.revision))err.set('La sélection a changé. Vérifiez les postes et recommencez.','warning');
  else err.set()
 }
 const sentOut=data=>window.dispatchEvent(new CustomEvent('wxSent',{detail:data}));
 const dialog=identify(el('dialog','pa-admin'),'deploy-confirm');dialog.setAttribute('aria-labelledby','deploy-title');
 dialog.setAttribute('aria-describedby','deploy-question deploy-facts');
 document.body.append(dialog);
 let delay=null;
 dialog.onclose=()=>{if(!dialog.open){delay?.stop();delay=null;dialog.replaceChildren()}};
 // Demandes acceptées depuis l’ouverture de la page. Une reprise après un arrêt
 // les renverrait aux mêmes postes, puisque le lot garde toute la sélection.
 const accepted=new Set(),demand=(d,h)=>[d.op,norm(d.package||''),norm(h.uuid)].join('|');
 function repeated(plan,context){
  const done=new Set(arr(plan.targets).filter(h=>accepted.has(demand(plan,h))).map(h=>norm(h.uuid)));
  if(!done.size)return [];
  const note=el('div','note warning',(done.size===1?'Un poste a déjà accepté':fmt(done.size)+' postes ont déjà accepté')+
   ' cette demande depuis l’ouverture de la console. Un nouvel envoi la répétera.');
  // Une campagne fixe elle-même ses postes.
  if(context||done.size===arr(plan.targets).length)return [note];
  return [note,identify(button('Garder les autres postes','fleet',()=>{dialog.close();keepOthers(done)},'outline'),'deploy-rest')]
 }
 function showPlan(plan,serial,context='',catalog=plan.catalog){
  const title=identify(el('h2','',context||'Confirmer l’action distante'),'deploy-title');
  const cancel=button('Annuler','',()=>dialog.close());
  const confirm=identify(button('Confirmer l’envoi','play',approve,'danger'),'deploy-send');
  const howMany=input('deploy-number','Nombre de postes');howMany.inputMode='numeric';
  const verifyCount=field('Saisissez le nombre de postes pour confirmer',howMany);
  howMany.autocomplete='off';
  function valid(){return plan.count>0&&howMany.value.trim()===String(plan.count)}
  howMany.oninput=()=>{confirm.disabled=!valid()};confirm.disabled=!valid();
  // Rust décrit l’envoi et fixe sa durée. À zéro, la fenêtre se ferme sans rien envoyer.
  const expire=text=>{
   dialog.close();(context?cartNotice:err).set(text,'warning');notice(text,'warn')
  };
  const facts=identify(box('wx-facts',...window.wxMessages.facts(plan)),'deploy-facts');facts.hidden=!facts.childElementCount;
  delay?.stop();delay=window.wxMessages.limit(plan,expire);
  function approve(){
   if(!dialog.open||!valid())return;
   if(delay?.over())return delay.expire();
   delay?.stop();
   if(window.wxFeatures?.can('deploy.'+plan.op)===false){dialog.close();return wxFeatures.deny()}
   dialog.close();
   if(serial!==planSerial||selectionKey!==signature(selected())){
    err.set('La sélection a changé. Préparez une nouvelle demande.','warning');return
   }
   planSerial++;sending=true;running.hidden=false;outcome.hidden=true;outcome.replaceChildren();
   stageContext=[context,operations.find(item=>item[0]===plan.op)?.[1],plan.package].filter(Boolean).join(' · ');
   progress.max=plan.count;progress.value=0;stage.textContent=stageContext+' · Contrôles avant envoi…';stop.disabled=false;
   updateButtons();
   const since=Date.now();
   call('DeployConfirm',{token:plan.token,answer:plan.question},data=>{
    finish();renderOutcome(data,plan);if(context&&data.step)drawStep(data.step);sentOut(data);settle(data,plan,since)
   },(text,effect)=>{
    // Ce que le panneau montrait du dépôt a pu changer : il redevient inconnu.
    if(plan.catalog)control.take({catalog:{error:'Relancez le contrôle ou préparez à nouveau.'}},[plan.package]);
    finish();err.set(window.wxMessages.verdict(text,effect,'Vérifiez le journal WAPT avant toute relance.'),'warning');sentOut(null)
   })
  }
  const review=box('stack dialog-content',title,identify(el('p','',plan.question),'deploy-question'),facts,
    ...facts.hidden?[el('div','note warning','Envoi réel à l’agent. Vérifiez les cibles et le paquet. Arrêter le suivi ne retire pas les ordres déjà transmis.')]:[],
    ...[window.wxPreenvoi.repository(catalog)].filter(Boolean),...repeated(plan,context),
    disclosure('Examiner les '+fmt(plan.count)+' cibles',targetGrid(plan.targets)),verifyCount,
    box('pa-dialog-controls',...delay?[delay.node,delay.voice]:[],cancel,confirm));
  dialog.replaceChildren(review);dialog.showModal();cancel.focus();dialog.scrollTop=0
 }
 function finish(){sending=false;running.hidden=true;stageContext=stage.textContent='';progress.value=0;updateButtons()}
 window.addEventListener('wxAdminProgress',event=>{
  if(!sending)return;
  const p=event.detail||{};
  stage.textContent=[stageContext,p.status,p.stats].filter(Boolean).join(' · ');
  if(p.total>0)progress.max=p.total;
  if(Number.isFinite(p.done))progress.value=p.done;
  if(p.canStop===false)stop.disabled=true
 });
 // Les raccourcis de lecture gardent le paquet de l'étape ou de la demande
 // confirmée, jamais la valeur du champ de saisie modifié après l'envoi.
 let trackingEpoch=0;
 function tracker(rows,packageName,step=false){
  const epoch=trackingEpoch,snapshot=window.wxSource?.current?.(),revision=snapshot?.revision;
  const name=/^[a-z0-9][a-z0-9_.+-]{0,254}$/i.test(clean(packageName))?clean(packageName):'';
  const uid=r=>clean(r?.uuid).toLowerCase(),dns=r=>clean(r?.fqdn).toLowerCase().replace(/\.$/,'');
  const records=new Map(),unique=new Set(),duplicates=new Set();
  for(const r of rows){
   const key=uid(r);if(unique.has(key))duplicates.add(key);unique.add(key)
  }
  for(const h of arr(snapshot?.hosts)){
   const key=uid(h);
   if(key&&unique.has(key))records.set(key,records.has(key)?null:h)
  }
  const current=()=>epoch===trackingEpoch&&Number.isSafeInteger(revision)&&revision>0&&
   window.wxSource?.current?.()?.revision===revision&&typeof window.wxTracking?.open==='function';
  return (list,whole=false)=>{
   const contacts=[];
   if(list.length<=1000)for(const r of list){
    const key=uid(r),h=records.get(key);
    if(!h||duplicates.has(key)||!clean(h.name)||!dns(h)||dns(h)!==dns(r)||
       clean(h.name).toLowerCase()!==clean(r.name).toLowerCase())break;
    contacts.push({uuid:h.uuid,name:h.name,package:name})
   }
   const valid=!!contacts.length&&contacts.length===list.length;
   const b=button(whole?'Suivre l’étape ('+fmt(list.length)+')':'File et journaux','logs',()=>{
    if(!valid||!current()||step&&(!campaign||!sameScope(campaign.source,scope())))return;
    window.wxTracking.open(contacts)
   },whole?'outline':'link');
   b.classList.add('pa-track');b.disabled=!valid||!current();
   if(b.disabled)b.title=list.length>1000?'Consultez les lignes individuellement au-delà de 1 000 postes.':'Relevé ou identité indisponible. Actualisez le parc.';
   else if(step){b.dataset.stepTrack='';b.disabled=!!byId('cart-read')?.disabled}
   if(!whole)b.setAttribute('aria-label','File et journaux · '+clean(list[0]?.name)+(name?' · '+name:''));
   return b
  }
 }
 // Le dernier envoi affiché. La file relue pour un envoi plus ancien ne remplace pas le suivant.
 let latest=null;
 function renderOutcome(data,plan){
  latest=data;
  for(const r of arr(data.rows))if(r.status==='sent')accepted.add(demand(data,r));
  const received=arr(data.rows).filter(r=>r.status==='received').length;
  const labels=[['sent','Acceptées','ok'],...(received?[['received','Reçues par le poste','ok']]:[]),['failed','Échecs','bad'],['unknown','À vérifier','warn'],['skipped','Non envoyées','']];
  const label={sent:'Acceptée',received:'Reçue par le poste',failed:'Échec',unknown:'À vérifier',skipped:'Non envoyée'};
  const packageName=data.op===plan.op&&data.package===plan.package?data.package:'';
  const detail=grid('Résultats de l’envoi',[['name','Poste'],['fqdn','Nom DNS'],
    ['status','Demande',s=>tag(label[s]||'Indéterminée',labels.find(l=>l[0]===s)?.[2]||'')],['detail','Détail']],arr(data.rows),
    {label:'Tous les états',key:'status',options:labels},tracker(arr(data.rows),packageName));
  const action=operations.find(item=>item[0]===data.op)?.[1];
  for(const r of arr(data.rows))if(report&&r.status==='failed'&&clean(r.detail))report.causes.set(norm(r.uuid)+'\n'+norm(packageName),clean(r.detail));
  const top=heading('logs',data.cancelled?'Envoi interrompu':'Dernier envoi',el('small','',[action,data.package].filter(Boolean).join(' · ')));
  // Le lecteur d’écran commence par le résultat quand l’écran passe au Suivi.
  top.querySelector('h2').tabIndex=-1;
  const on=identify(button('Revenir à la campagne','list',()=>{window.show('deploiement');cart.scrollIntoView({block:'start'});byId('cart-read')?.focus({preventScroll:true})},'pa-main'),'deploy-back');
  on.hidden=!campaign;
  outcome.replaceChildren(card(box('between',top,on),
   box('pa-metrics',...labels.map(([key,title,cls])=>metric(title,fmt(data[key]),cls))),
   counters({accepted:data.sent}),
   el('p','',data.message||'Vérifiez les résultats dans WAPT.'),...arr(data.rows).filter(r=>['failed','unknown'].includes(r.status)).slice(0,3).map(r=>help(r,packageName)),detail));
  outcome.hidden=false;outcome.scrollIntoView({block:'nearest'})
 }
 // Ce qui a bloqué l’envoi, puis où regarder. Rien ne repart d’ici.
 function help(r,name){
  const found=arr(window.wxSource?.current()?.hosts).filter(h=>norm(h.uuid)===norm(r.uuid)),host=found.length===1?found[0]:null;
  return box('pa-help',el('p','',[r.name,r.detail].map(clean).filter(Boolean).join(' · ')),...(r.queue?[el('small','',r.queue)]:[]),window.wxEchecs?.verify(window.wxErreurs.sending(r.detail),{host,pkg:name})||'')
 }
 // Le serveur n’a pas confirmé : la file du poste, lue une fois, peut montrer la tâche reçue.
 function settle(data,plan,since){
  const row=arr(data.rows).find(r=>r.status==='unknown');if(!row||!window.wxEchecs)return;
  row.queue='Lecture de la file du poste…';renderOutcome(data,plan);
  // Le Suivi lit son journal en s’ouvrant. La file attend la fin de cette lecture, dix secondes au plus.
  const free=(run,tries)=>locked()&&tries?setTimeout(()=>free(run,tries-1),125):run();
  setTimeout(()=>free(()=>window.wxEchecs.received(row.uuid,{op:data.op,package:data.package,since},task=>{
   if(latest!==data||outcome.hidden||!outcome.childElementCount)return;
   if(task){row.status='received';row.detail='Tâche n° '+task.id+' retrouvée dans la file du poste.';row.queue='';data.received=1;data.unknown=Math.max(0,data.unknown-1);accepted.add(demand(data,row))}
   else row.queue='La file du poste n’a pas montré cette demande, ou n’a pas pu être lue. Son état reste à vérifier.';
   renderOutcome(data,plan)
  }),80),0)
 }
 // Trois preuves différentes, jamais additionnées. Une valeur absente n’a pas été relue.
 function counters({accepted,installed=null,audited=null}){
  const read=audited&&audited.ok+audited.warning+audited.error;
  const one=(label,value)=>{const n=el('span','',label);n.append(el('strong','',value));return n};
  return box('pa-counters',one('Demandes acceptées',fmt(accepted||0)),one('Installations OK relues',installed===null?'–':fmt(installed)),
   read?one('Audits OK relus',fmt(audited.ok)+' sur '+fmt(read+audited.unread)):el('span','','Audit non relu'))
 }
 // Compte rendu : les fiches du moment de la simulation, gardées même si le parc est relu ensuite.
 let report=null;
 function openReport(data){
  const revision=data.revision,hosts=window.wxSource.current().hosts.map(h=>({uuid:h.uuid,name:h.name,fqdn:h.fqdn,site:clean(h.businessSite)||clean(h.site)}));
  report={campaign:data,revision,hosts,steps:new Map(),audits:new Map(),causes:new Map(),read:new Map(),started:Date.now()}
 }
 function remember(step){
  if(!report||step.complete)return;
  const at=step.wave+':'+step.package,name=norm(basket[step.package]);
  report.steps.set(at,{wave:step.wave,package:step.package,states:step.states,accepted:new Set(arr(step.accepted))});
  arr(step.rows).forEach((r,k)=>{
   const h=report.hosts[report.campaign.waves[step.wave].indices[k]],key=norm(h?.uuid)+'\n'+name;
   // Un audit d’avant l’installation ne parle pas d’elle : il reste non relu.
   if(r.audit&&r.recent===true)report.audits.set(key,r.audit);else report.audits.delete(key);
   // Un état d’avant l’échec, ou « Échec » seul, ne donne pas la cause : elle reste à lire dans le journal.
   const bad=['blocked','failed'].includes(step.states[k]);
   if(!bad){report.read.delete(key);report.causes.delete(key)}
   else if(step.states[k]==='blocked'&&!/^Installation en erreur/.test(r.text))report.causes.set(key,r.text)
  })
 }
 const summary=()=>report&&window.wxBilan.build({...report,causes:new Map([...report.causes,...report.read]),steps:[...report.steps.values()]});
 // Le panier prépare des installations. Les envois restent unitaires par
 // paquet et par vague, avec l'aperçu et le dialogue de confirmation usuels.
 const basket=[],cartList=identify(box('stack'),'cart-list'),cartNotice=message(),cartResult=identify(box('stack'),'cart-result');
 const addPkg=identify(button('Ajouter au panier','plus',()=>{
  const name=pkg.value.trim();
  err.set(availablePackages.some(p=>p.name===name)?add(name):'Choisissez un paquet du catalogue chargé.','warning')
 }),'cart-add');
 // Ajoute un paquet du catalogue. Rend la raison d’un refus, sinon un texte vide.
 function add(name){
  const why=campaign||sending?'Fermez la simulation en cours avant de changer le panier.':basket.some(p=>norm(p)===norm(name))?'Ce paquet est déjà dans le panier.':
   basket.length>=12?'Douze paquets maximum par panier.':'';
  if(!why){basket.push(name);drawBasket()}
  return why
 }
 pkgRow.firstChild.append(addPkg);
 const cartHome=byId('lotsCart');cartHome.classList.add('pa-admin');
 const backCart=identify(button('Retour au panier','list',()=>{window.show('Lots');cart.scrollIntoView({block:'nearest'})}),'cart-return');
 pkgRow.firstChild.append(backCart);
 const addMore=identify(button('Ajouter des paquets','plus',()=>{
  window.show('deploiement');choose(operations[0]);(availablePackages.length?catalog.search:loadCatalog).focus()
 }),'cart-more');
 const editWaves=identify(button('Modifier les vagues','list',()=>{window.show('Lots');byId('waveMode')?.focus()}),'cart-settings');
 const cartSummary=el('small');
 const simulate=identify(button('Simuler la campagne','scan',simulateCart,'pa-main'),'cart-simulate');
 const closeCart=identify(button('Fermer la simulation','',()=>{
  if(!campaign)return;
  const id=campaign.step.id;
  call('CampaignClose',{id},()=>{if(campaign?.step.id===id)resetCart()},text=>cartNotice.set(text,'warning'))
 }),'cart-close');
 const keepCart=identify(button('Garder pour plus tard','download',()=>{
  if(!campaign)return;
  const {step,source}=campaign,{id,wave,package:part}=step;
  const save=()=>call('CampaignKeep',{...source,id,wave,package:part},data=>{
   if(campaign?.step.id!==id)return;
   campaign.step.kept=true;setKept(data.keptCampaign);syncCart();
   cartNotice.set('Campagne gardée sur ce PC, avec son avancement. Rien n’est envoyé quand la console est fermée.','success')
  },text=>cartNotice.set(text,'warning'));
  // Une seule place par compte : une autre campagne gardée ne s’écrase pas en silence.
  if(!kept)return save();
  confirmBox('Remplacer la campagne gardée ?',(kept.issue?'La campagne gardée est illisible.':'La campagne gardée le '+clean(kept.at)+' ('+arr(kept.packages).join(', ')+') ne pourra plus être reprise.')+' Les demandes déjà envoyées et leurs reçus ne changent pas.','Remplacer',save,false)
 }),'cart-keep');
 const reportCart=identify(button('Compte rendu','list',()=>window.wxCompteRendu.open()),'cart-report');
 const cart=identify(card(heading('box','Panier d’installation',el('small','',
  'Chaque vague suit cet ordre. Seul le nom du paquet est transmis à WAPT. Le plan reste en session, sauf si vous le gardez. Les reçus protégés des demandes non vérifiées expirent après sept jours.')),
  cartList,cartSummary,box('actions',addMore,editWaves,simulate,keepCart,reportCart,closeCart),cartNotice,cartResult),'cart');
 let campaign=null,cartSerial=0,kept=null,missing=new Set();
 const allowed=key=>window.wxFeatures?.can(key)!==false;
 // Campagne gardée sur ce PC pour ce compte. Rust la relit et la valide, la page montre son résumé.
 const keptCard=identify(box('card stack'),'cart-kept');keptCard.hidden=true;byId('Lots').prepend(keptCard);
 let told=false;
 function setKept(next){
  if(next===undefined)return;
  kept=next;drawKept();
  if(kept&&!kept.issue&&!told&&!campaign&&allowed('campaignKeep')){
   told=true;window.notice('Une campagne gardée attend dans Lots et vagues.','info',{label:'Ouvrir',run:()=>window.show('Lots')})
  }
 }
 function drawKept(){
  keptCard.hidden=!kept||!!campaign||!allowed('campaignKeep');
  if(keptCard.hidden)return;
  const count=(n,one,many)=>fmt(n)+' '+(n<2?one:many);
  const erase=identify(button('Effacer','trash',()=>confirmBox('Effacer la campagne gardée ?','Le panier, les réglages et l’avancement gardés sur ce PC sont effacés. Les demandes déjà envoyées et leurs reçus ne changent pas.','Effacer',
   ()=>call('CampaignForget',{},data=>{setKept(data.keptCampaign);window.notice('Campagne gardée effacée.','ok')},text=>window.notice(text,'warn')),false)),'cart-forget');
  if(kept.issue){keptCard.replaceChildren(heading('alert','Campagne gardée illisible',el('small','',kept.issue)),box('actions',erase));return}
  const begun=kept.wave||kept.package||kept.verified;
  const text=el('small','','Gardée le '+clean(kept.at)+' · '+count(kept.hosts,'poste','postes')+' · '+arr(kept.packages).join(', ')+' · '+
   (begun?'arrêtée à '+clean(kept.title)+', paquet '+(kept.package+1)+' sur '+arr(kept.packages).length+', '+fmt(kept.verified)+' sur '+fmt(kept.requests)+' versions relues':'pas encore commencée'));
  keptCard.replaceChildren(heading('history','Campagne à reprendre',text),
   el('p','','« Reprendre » relit le parc, vérifie l’identité de chaque poste et refait la simulation. Chaque étape demande une nouvelle confirmation.'),
   box('actions',identify(button('Reprendre','play',resumeKept,'pa-main'),'cart-resume'),erase))
 }
 function resumeKept(){
  if(campaign||sending)return;
  window.wxSource.hosts(()=>queueMicrotask(()=>{
   const revision=window.wxSource.current()?.revision;
   call('CampaignRestore',{revision},data=>{
    const hosts=window.wxSource.current()?.hosts;
    if(data.revision!==window.wxSource.current()?.revision||!arr(data.indices).length)return;
    const picked=data.indices.map(i=>hosts[i]);
    if(window.wxPostes.focus(picked,'Campagne gardée')!==true||!window.wxPostes.useBatch(data.indices,data.revision)){
     window.show('Lots');cartNotice.set('Les postes de la campagne ne peuvent pas être cochés. Vérifiez la sélection dans Postes.','warning');return
    }
    fill(data.packages);window.wxWaves.apply(data.settings);window.wxCampagnes?.apply(data.settings.rule||null);window.show('Lots');
    simulateCart({indices:data.indices,rule:data.settings.rule||null,out:arr(data.out)})
   },text=>{window.show('Lots');cartNotice.set(text,'warning')})
  }),true)
 }
 // Seule une preuve relue dans WAPT fait avancer. La boucle s’arrête à la première étape incomplète.
 function catchUp(goal){
  const {wave,package:part}=campaign.step;
  if(wave>goal.wave||wave===goal.wave&&part>=goal.package)return;
  cartAction(false,step=>{if(campaign&&!step.complete&&(step.wave!==wave||step.package!==part))catchUp(goal)})
 }
 function fill(names,absent=[]){basket.splice(0,basket.length,...names);missing=new Set(absent.map(norm));drawBasket()}
 function mountCart(page){
  const lots=page==='Lots',destination=lots?cartHome:deploy;
  // Un seul panneau de contrôle : il suit le panier dans Lots et revient devant l’action à envoyer.
  if(cart.parentNode!==destination){destination.append(cart);lots?cart.before(control.root):deploy.firstElementChild.after(control.root)}
  syncCart()
 }
 window.addEventListener('wxPage',e=>mountCart(e.detail));
 const sameScope=(a,b)=>a?.revision===b?.revision&&JSON.stringify(a?.indices)===JSON.stringify(b?.indices);
 function scope(){
  const current=window.wxPostes?.batchInfo?.();
  // Les requêtes d’une campagne gardent toujours les indices dans l’ordre simulé.
  return campaign?.siteOrder&&sameScope(campaign.siteOrder,current)?campaign.source:current
 }
 function drawBasket(){
  cartList.replaceChildren();
  addPkg.hidden=operation[0]!=='install';
  addPkg.lastChild.textContent='Ajouter au panier'+(basket.length?' ('+basket.length+')':'');
  for(const [i,name] of basket.entries()){
   const move=(label,delta)=>{
    const b=button(label,'',()=>{
     const j=i+delta;[basket[i],basket[j]]=[basket[j],basket[i]];drawBasket();
     cartList.children[j].querySelector('button:not(:disabled)')?.focus()
    });
    b.disabled=i+delta<0||i+delta>=basket.length;b.setAttribute('aria-label',label+' '+name);return b
   };
   const remove=button('Retirer','trash',()=>{basket.splice(i,1);drawBasket()});
   remove.setAttribute('aria-label','Retirer '+name);
   const title=el('strong','fill',(i+1)+' · '+name);
   if(missing.has(norm(name)))title.append(' ',tag('Absent du catalogue','warn'));
   cartList.append(box('between',title,
     box('actions',move('Monter',-1),move('Descendre',1),remove)))
  }
  syncCart()
 }
 function syncCart(){
  syncDirect();
  const inLots=cart.parentNode===cartHome;
  cart.hidden=!inLots&&!basket.length;
  addPkg.disabled=sending||!!campaign;cartList.inert=sending||!!campaign;
  addMore.hidden=!inLots||!!campaign;editWaves.hidden=inLots||!!campaign;
  simulate.hidden=!!campaign||!basket.length;closeCart.hidden=!campaign;
  keepCart.hidden=!campaign||campaign.step.kept||campaign.step.complete||!allowed('campaignKeep');keepCart.disabled=sending;
  reportCart.hidden=!report||!allowed('campaignReport');
  if(keptCard.hidden!==(!kept||!!campaign||!allowed('campaignKeep')))drawKept();
  window.wxCampagnes?.sync({busy:sending||!!campaign,basket:basket.length});
  const back=byId('deploy-back');if(back)back.hidden=!campaign;
  window.dispatchEvent(new Event('wxBasket'));
  const settings=window.wxWaves?.settings();
  cartSummary.hidden=inLots;control.root.hidden=inLots&&!basket.length;
  if(inLots&&!basket.length&&!cartList.childElementCount)cartList.append(window.wxVide({title:'Aucun paquet dans le panier',image:'box',text:'« Ajouter des paquets » ouvre le catalogue. Le dépôt montre les versions, les dépendances et les variantes.',
   actions:[{label:'Voir le dépôt',image:'box',view:'Depot',run:()=>window.show('Depot')}]}));
  if(!inLots&&!basket.length)cartList.replaceChildren();
  cartSummary.textContent=!basket.length?'Aucun paquet dans le panier. Choisissez les paquets du catalogue pour préparer une campagne.':
   !settings?'Vérifiez les réglages dans Lots et vagues.':
   'Pilote · '+settings.pilot+' · Vagues de '+settings.size+' · '+byId('waveMode').selectedOptions[0].textContent+(settings.online?' · Joignables uniquement':'')+(window.wxCampagnes?.rule()?' · Règle de passage choisie':'');
  simulate.disabled=sending||!scope()?.indices?.length;
  closeCart.disabled=sending;
  if(!campaign)return;
  const same=sameScope(campaign.source,scope());
  const prepare=byId('cart-prepare'),read=byId('cart-read'),restore=byId('cart-restore');
  const gate=campaign.step.window,shut=!!gate&&(Date.now()<gate.at?!gate.open:gate.open);
  if(prepare){
   prepare.disabled=sending||!same||shut||!capability?.available||!arr(capability.actions).includes('install');
   prepare.dataset.why=shut?'Hors de la plage horaire choisie.':!same?'La sélection a changé.':!capability?'Lancez d’abord le contrôle avant l’envoi.':''
  }
  const hour=byId('cart-gate');
  if(hour)hour.textContent=shut===!gate.open?gate.text:gate.open?'La plage horaire est terminée. Relisez les états WAPT pour connaître la prochaine ouverture.':'La plage horaire est ouverte.';
  for(const b of cartResult.querySelectorAll('[data-step-act]'))b.disabled=sending||!same;
  if(read)read.disabled=sending||!same;
  for(const b of cartResult.querySelectorAll('[data-step-track]'))b.disabled=sending||!same;
  if(restore)restore.hidden=same
 }
 function resetCart(message=''){
  campaign?.delay?.stop();campaign=null;window.wxWaves?.freeze(false);cartSerial++;cartResult.replaceChildren();cartNotice.set(message,'warning');drawBasket()
 }
 // resume : la campagne gardée, dans son ordre d’origine. Sa sélection vient d’être cochée.
 function simulateCart(resume=null){
  const shown=scope(),source=resume?{revision:shown?.revision,indices:resume.indices}:shown,serial=++cartSerial;
  if(campaign||!source?.indices?.length)return;
  const problem=!resume&&window.wxCampagnes?.problem();
  if(problem){cartNotice.set(problem,'warning');return}
  const rule=resume?resume.rule:window.wxCampagnes?.rule()||null;
  const settings=()=>({packages:[...basket],...window.wxWaves.settings(),...(rule?{rule}:{}),...(resume?{resume:true}:{})});
  if(!window.wxWaves.settings()){cartNotice.set('Vérifiez le pilote et la taille de vague dans Lots et vagues.','warning');return}
  const options=settings();
  call('CampaignPreview',{...source,...options},data=>{
   if(serial!==cartSerial)return;
   const pending=new Set(source.indices);
   if(!sameScope(shown,scope())||data.revision!==source.revision||!data.step?.id||
    JSON.stringify(options)!==JSON.stringify(settings())||arr(data.packages).length!==basket.length||
    data.packages.some((p,i)=>p.name!==basket[i])||!Array.isArray(data.waves)||
    [data.excluded,data.offline,arr(data.aside),arr(data.spare),...data.waves.map(w=>w.indices)].some(a=>!Array.isArray(a)||a.some(i=>!pending.delete(i)))||pending.size){
    resetCart('Simulation incohérente ou périmée. Vérifiez le panier et la sélection.');
    if(data.step?.id)call('CampaignClose',{id:data.step.id},()=>{},text=>cartNotice.set(text,'warning'));
    return
   }
   campaign={...data,source,siteOrder:sameScope(source,shown)?null:shown};window.wxWaves.freeze(true);cartNotice.set();control.take({catalog:{packages:data.packages}},[...basket]);openReport(data);
   // Rust ferme la simulation au bout de huit heures. Le temps restant s’affiche, puis l’étape se ferme ici aussi.
   campaign.delay=window.wxMessages.limit(data,()=>resetCart('Simulation expirée. Refaites-la avant tout nouvel envoi.'));
   const metrics=box('pa-metrics',metric('Postes retenus',fmt(source.indices.length-[data.excluded,data.offline,arr(data.aside),arr(data.spare)].reduce((n,l)=>n+l.length,0))+' / '+fmt(source.indices.length)),
    metric('Vagues',fmt(data.waves.length)),metric('Paquets',fmt(basket.length)),metric('Demandes au plus',fmt(data.requests)));
   const variants=data.packages.flatMap(p=>(p.variants.length?p.variants:[{}]).map(v=>({...v,name:p.name,adds:arr(p.adds).map(a=>a.name+' '+a.version).join(', '),reason:p.reason||arr(p.notes).join(' ')||'Prêt'})));
   const facts=grid('Paquets de la campagne',[['name','Paquet'],['version','Version observée'],['architecture','Architecture'],
    ['maturity','Maturité'],['depends','Dépendances'],['adds','Ajouts de l’agent'],['conflicts','Conflits'],['reason','Contrôle']],variants);
   const detail=box('stack'),hosts=window.wxSource.current().hosts;
   const list=[...data.waves,{title:'Identités à vérifier',indices:data.excluded},{title:'Hors ligne ou inconnus',indices:data.offline},...arr(data.aside).length?[{title:'Mis de côté',indices:data.aside}]:[],...arr(data.spare).length?[{title:'Autres postes des mêmes sites',indices:data.spare}]:[]];
   const pick=select('cart-wave','Examiner une vague',list.map((w,i)=>[i,w.title+' · '+fmt(w.indices.length)]));
   const showWave=()=>detail.replaceChildren(grid('Postes de la vague',[['name','Poste'],['fqdn','Nom DNS'],['uuid','UUID'],['businessSite','Site']],
    list[pick.selectedIndex].indices.map(i=>hosts[i])));
   const inspect=disclosure('Examiner les vagues et les exceptions',pick,detail);
   inspect.ontoggle=()=>{if(inspect.open)showWave()};pick.onchange=showWave;
   const siteNote=message();
   campaign.refreshSites=()=>{
    siteNote.set('Des postes ont changé de site. Les vagues et leurs intitulés restent ceux de la simulation. La liste affiche les sites actuels.','warning');
    if(inspect.open)showWave()
   };
   cartResult.replaceChildren(siteNote,...campaign.delay?[box('pc-bar',campaign.delay.node,campaign.delay.voice)]:[],metrics,facts,el('small','','« – » signifie non renseigné ou vide. Compatibilité et droits effectifs à vérifier. Les envois sont séquentiels, arrêt à la première anomalie.'),
    inspect,identify(box('stack'),'cart-step'));
   drawStep(data.step);
   if(!resume)return;
   const gone=resume.out.map(h=>clean(h.name)+' ('+clean(h.reason).toLowerCase()+')'),lost=gone.length?
    ' '+(gone.length===1?'Un poste est sorti du lot : ':fmt(gone.length)+' postes sont sortis du lot : ')+gone.slice(0,8).join(', ')+(gone.length>8?' et '+fmt(gone.length-8)+' autres':'')+'.':'';
   const same=data.resume?.same===true&&!gone.length;
   campaign.told=[same?'Campagne reprise, rien n’a changé.':'Les postes, les vagues ou le dépôt ont changé. La campagne recommence à la première étape, les reçus sont conservés.'+lost,same?'success':'warning'];
   cartNotice.set(...campaign.told);cart.scrollIntoView({block:'start'});
   if(same)catchUp(data.resume)
  },text=>cartNotice.set(text,'warning'))
 }
 const stateLabels={planned:'À consulter',ready:'Sans preuve de présence',sent:'Acceptée, à vérifier',failed:'Échec',
  unknown:'Issue inconnue',skipped:'Non envoyée',blocked:'État à examiner',verified:'Version conforme'};
 function repairLink(row,name){
  const found=arr(window.wxSource?.current?.()?.hosts).filter(h=>h.uuid&&norm(h.uuid)===norm(row.uuid));
  if(!window.wxRepair?.open||found.length!==1||!found[0].fqdn||norm(row.fqdn)!==norm(found[0].fqdn))return '–';
  return button('Débloquer','',()=>window.wxRepair.open(found[0],name))
 }
 function drawStep(step){
  if(!campaign||step?.id!==campaign.step.id)return;
  const root=byId('cart-step'),wave=campaign.waves[step.wave],name=basket[step.package];
  if(step.closed)remember(step.closed);
  campaign.step=step;cartNotice.set(...campaign.told||[]);campaign.told=null;remember(step);setKept(step.keptCampaign);
  clearTimeout(campaign.clock);
  if(step.window)campaign.clock=setTimeout(syncCart,Math.min(2147483000,Math.max(0,step.window.at-Date.now()+500)));
  const all=summary();
  if(!step.canRead){
   const clear=step.complete&&all.installed+all.already===all.total;
   root.replaceChildren(el('strong','',step.complete?clear?'Toutes les versions ont été observées conformes dans WAPT.':'Campagne terminée. Des postes ont été laissés de côté : voir le compte rendu.':
    !campaign.waves.length?'Aucun poste éligible.':'Corrigez les paquets indisponibles, ambigus ou en conflit avant toute demande.'));
   syncCart();return
  }
  if(!wave||!name||step.states.length!==wave.indices.length||step.states.some(s=>!Object.hasOwn(stateLabels,s))){
   resetCart('État incohérent. Vérifiez les dernières demandes dans WAPT.');return
  }
  const hosts=window.wxSource.current().hosts;
  const again=new Set(arr(step.retry));
  const rows=wave.indices.map((i,k)=>({...hosts[i],state:step.states[k],read:step.rows?.[k]||{},again:again.has(k)}));
  const ok=rows.filter(r=>r.state==='verified').length,track=tracker(rows,name,true);
  const read=identify(button('Relire les états WAPT','rotate',()=>cartAction(false)),'cart-read');
  const prepare=identify(button(rows.some(r=>r.state==='skipped')?'Préparer les différés':'Préparer cette étape','right',()=>cartAction(true),'pa-main'),'cart-prepare');
  prepare.hidden=!step.canPrepare;
  const restore=identify(button('Rétablir la sélection initiale','',()=>{
   const restoreOrder=order=>order&&window.wxPostes.useBatch(order.indices,order.revision,true);
   if(!(restoreOrder(campaign.source)||restoreOrder(campaign.siteOrder))||!sameScope(campaign.source,scope())){
    cartNotice.set('Rétablissez les filtres et l’ordre de tri de la simulation dans Postes.','warning')
   }else cartNotice.set()
  }),'cart-restore');
  const tolerated=window.wxCampagnes?.rule()?.limit||0;
  const status=step.canPrepare?'Vérifiez le client et confirmez uniquement les demandes non envoyées.':
   'Passage à la suite bloqué jusqu’à relecture d’une version conforme pour chaque poste'+(tolerated?', avec '+fmt(tolerated)+' % d’échecs tolérés':'')+'. Aucun renvoi automatique.'+
   (step.audit?' La première vague attend aussi un audit réussi après l’installation.':'');
  const meter=el('progress');meter.max=Math.max(1,all.total);meter.value=all.installed+all.already;
  meter.setAttribute('aria-label','Versions relues conformes dans la campagne');
  const choice=decision(step,rows),gate=step.window&&identify(el('small','',step.window.text),'cart-gate');
  const stepCsv=identify(button('Exporter le bilan de l’étape (CSV)','download',()=>exportStep(wave.title,name,rows)),'cart-step-csv');
  stepCsv.hidden=!allowed('campaignReport')||!allowed('tableExport');
  root.replaceChildren(el('strong','',wave.title+' · '+name+' · Paquet '+(step.package+1)+' / '+basket.length),
   el('small','',fmt(ok)+' / '+fmt(rows.length)+' conformes dans cette étape · '+fmt(step.verified+ok)+' / '+fmt(campaign.requests)+' dans la campagne. '+status),
   meter,counters({...all,audited:all.audited}),...(gate?[gate]:[]),...(choice?[choice]:[]),
   box('actions',read,track(rows,true),prepare,restore),
   grid('Contrôle de la campagne',[['name','Poste'],['fqdn','Nom DNS'],['state','État',s=>stateLabels[s]],
    ['read','Verdict et version observée',verdictCell],
    ['uuid','Dépannage',(_,r)=>['failed','blocked','unknown'].includes(r.state)?box('actions',...(r.again&&allowed('campaignRule')?[retryButton(r,name)]:[]),repairLink(r,name)):'–',true]],rows,
    {label:'Tous les états',key:'state',options:Object.entries(stateLabels)},track),
   box('between',el('small','','Fichier privé, contient des identifiants.'),stepCsv));
  root.lastElementChild.hidden=stepCsv.hidden;
  syncCart()
 }
 const FOUND={ok:['Conforme','ok'],error:['En erreur','bad'],pending:['En cours','blue'],unknown:['Inconnu','warn'],aside:['Laissé de côté','warn']};
 const AUDIT={OK:'audit réussi',WARNING:'audit avec avertissement',ERROR:'audit en erreur'};
 function verdictCell(read){
  if(!FOUND[read.found]||read.text==='À consulter')return '–';
  const [word,cls]=FOUND[read.found],n=box('pa-verdict',tag(word,cls));
  n.append(el('small','',[read.text!==word?read.text:'',read.version?'version '+read.version:'',read.recent===true&&!/^Audit/.test(read.text)?AUDIT[read.audit]:''].filter(Boolean).join(' · ')));
  return n
 }
 const act=(id,text,icon,fn,cls)=>{const b=button(text,icon,fn,cls);if(id)b.id=id;b.dataset.stepAct=b.dataset.write='';return b};
 // Rust ne reprend qu’un échec relu, un poste à la fois. La demande suivante se confirme comme les autres.
 function retryButton(row,name){
  const b=act('','Reprendre','rotate',()=>confirmBox('Reprendre '+clean(row.name)+' ?','Vous avez examiné l’échec de '+name+' sur ce poste. Il redevient « Non envoyée ». Rien ne part avant « Préparer les différés » et votre confirmation.','Reprendre',
   ()=>decideStep('CampaignRetry',{uuid:row.uuid}),false));
  b.setAttribute('aria-label','Reprendre '+clean(row.name));return b
 }
 function decideStep(op,params){
  if(!campaign||!sameScope(campaign.source,scope()))return;
  const {step,source}=campaign,{id,wave,package:part}=step;
  planSerial++;
  call(op,{...source,id,wave,package:part,...params},data=>{if(campaign?.step===step)drawStep(data)},text=>cartNotice.set(text,'warning'))
 }
 function decision(step,rows){
  if(!allowed('campaignRule')||!step.halted&&step.verdict!=='decide')return null;
  const bad=rows.filter(r=>r.read.found==='error').length,lost=rows.filter(r=>r.read.found==='unknown').length;
  const some=(n,one,many)=>n?fmt(n)+' '+(n<2?one:many):'',what=[some(bad,'poste en erreur','postes en erreur'),some(lost,'poste à l’issue inconnue','postes à l’issue inconnue')].filter(Boolean).join(' et ');
  const n=identify(box('note warning pa-decision',el('strong','',step.halted?'Campagne arrêtée par votre décision':'Décision à prendre avant de continuer'),
   el('span','',!what?'Plus aucun poste en erreur à la dernière lecture. « Poursuivre » reprend la campagne.':what+' sur '+fmt(rows.length)+'. « Poursuivre » '+(bad+lost<2?'le laisse de côté : il ne reçoit':'les laisse de côté : ils ne reçoivent')+' plus rien dans cette étape. Un nouvel échec redemandera votre accord.'),
   box('actions',act('cart-go','Poursuivre','right',()=>decideStep('CampaignDecide',{choice:'go'})),
    ...(step.halted?[]:[act('cart-stop','S’arrêter','stop',()=>decideStep('CampaignDecide',{choice:'stop'}))]))),'cart-decision');
  return n
 }
 function exportStep(title,name,rows){
  send('ExportTable',{columns:['Poste','Nom DNS','UUID','État','Paquet','Vague'],rows:rows.map(r=>[clean(r.name),clean(r.fqdn),clean(r.uuid),stateLabels[r.state],name,title])},
   {direct:true,reply:r=>window.notice(r.ok?[r.data?.message,r.data?.path,'Fichier privé, contient des identifiants.'].filter(Boolean).join(' '):r.error||'Export impossible.',r.ok?'ok':'warn')})
 }
 function cartAction(prepare,then){
  if(prepare&&!enabled(operations[0]))return wxFeatures.deny();
  if(!campaign||!sameScope(campaign.source,scope()))return;
  const serial=++planSerial,{step,source,waves}=campaign,{id,wave,package:part}=step;
  const open=step.ready?new Set(step.ready):null;
  const expected=waves[wave].indices.filter((_,k)=>open?open.has(k):['ready','skipped'].includes(step.states[k])).map(i=>window.wxSource.current().hosts[i]);
  call(prepare?'CampaignPrepare':'CampaignRead',{...source,id,wave,package:part},data=>{
   if(serial!==planSerial||campaign?.step!==step||!sameScope(source,scope())){
    cartNotice.set('La sélection a changé. Relisez les états WAPT.','warning');return
   }
   if(!prepare){
    drawStep(data);
    if(data.queued)cartNotice.set((data.queued===1?'Une tâche retrouvée':fmt(data.queued)+' tâches retrouvées')+' dans la file du poste : la demande est bien arrivée. L’installation reste à relire.','success');
    if(data.keptIssue)cartNotice.set('L’avancement n’a pas pu être gardé sur ce PC. '+data.keptIssue,'warning');
    then?.(data);return
   }
   if(!data.token||!clean(data.question)||data.op!=='install'||data.package!==basket[part]||!expected.length||
    data.count!==expected.length||signature(arr(data.targets))!==signature(expected)){
    cartNotice.set('Étape incohérente. Aucune confirmation disponible.','warning');return
   }
   window.show('deploiement');cart.scrollIntoView({block:'nearest'});
   showPlan(data,serial,waves[wave].title+' · Paquet '+(part+1)+' / '+basket.length,{packages:[campaign.packages[part]]})
  },text=>cartNotice.set(text,'warning'))
 }
 // Encadrer uniquement le tri automatique de Postes. Un tri manuel préalable,
 // une sélection masquée ou une autre révision ne donnent aucune dérogation.
 window.addEventListener('wxSiteCodesChanged',({detail})=>{
  if(!campaign||!(detail instanceof Set)||!campaign.source.indices.some(i=>detail.has(i)))return;
  campaign.siteRefresh=sameScope(campaign.source,scope())?window.wxSource.current():null;
  campaign.refreshSites()
 });
 window.addEventListener('wxSitesChanged',({detail})=>{
  if(!campaign||!detail||campaign.siteRefresh!==detail)return;
  campaign.siteRefresh=null;
  const {source}=campaign,after=window.wxPostes.batchInfo(),expected=new Set(source.indices);
  if(after.revision!==source.revision||after.indices.length!==source.indices.length||
     !after.indices.every(i=>expected.delete(i))||expected.size)return;
  campaign.siteOrder=sameScope(source,after)?null:after;
  syncCart()
 });
 window.addEventListener('wxAutoRefresh',e=>{
  if(!campaign&&!sending)return;
  e.preventDefault();e.detail.reason='Une campagne ou un envoi est en cours.';
  e.detail.mark=JSON.stringify([campaign?.step?.id,campaign?.step?.states,sending])
 });
 for(const event of ['wxData','wxCredentialsChanged'])window.addEventListener(event,()=>{
  planSerial++;if(dialog.open)dialog.close();
  if(event==='wxData')setKept(window.wxSource.current()?.keptCampaign);
  trackingEpoch++;for(const b of outcome.querySelectorAll('.pa-track'))b.disabled=true;
  resetCart(campaign?'Contexte modifié. Vérifiez les derniers envois avant de refaire la simulation.':'')
 });
 // WADS · préparation d’un fichier d’import et inspection de supports locaux.
 const wadsNotice=message(),scanNotice=message(),batch=box('stack'),media=box('stack');
 let batchKey='',wadsSerial=0;
 const preflight=identify(button('Vérifier la sélection','scan',checkWads,'pa-main'),'wads-prepare');
 const save=identify(button('Enregistrer le CSV…','download',saveWads),'wads-save');
 const inspect=identify(button('Choisir un dossier…','folder',scanWads),'wads-inspect');
 wads.append(selectionPanel(),
  card(heading('list','Préparer une liste WADS',el('small','','Contrôle des noms de postes et des adresses MAC de démarrage.')),
   el('p','','Les données proviennent de WAPT. Ce fichier sert à l’import dans WADS et ne déclenche aucune réinstallation.'),
   box('actions',preflight,save),wadsNotice,batch),
  card(box('between',heading('windows','Supports de déploiement',el('small','','Examiner un dossier local contenant les images et les pilotes.')),inspect),
   scanNotice,media));
 function clearBatch(){
  wadsSerial++;batchKey='';batch.replaceChildren();batch.hidden=true;wadsNotice.set()
 }
 function checkWads(){
  clearBatch();updateButtons();
  const serial=wadsSerial,items=selected(),sig=signature(items);
  if(!items.length||sig!==selectionKey)return;
  call('WadsPrepare',{uuids:ids(items)},data=>{
   if(serial!==wadsSerial||sig!==signature(selected()))return;
   const issues=arr(data.issues),valid=data.valid,complete=valid===items.length&&data.total===valid&&!issues.length&&!!clean(data.csv);
   if(complete)batchKey=sig;
   const report=box('pa-metrics',metric('Postes',fmt(data.total)),metric('Valides',fmt(valid),'ok'),metric('À corriger',fmt(data.total-valid),issues.length?'warn':''));
   batch.replaceChildren(report);
   if(issues.length){
    batch.append(grid('Anomalies WADS',[['row','Ligne'],['name','Poste'],['reason','À corriger']],issues));
   }else if(complete){
    // Aperçu du fichier produit localement par le module WADS (deux champs validés).
    const csv=el('textarea','mono');csv.readOnly=true;csv.rows=6;csv.spellcheck=false;csv.value=data.csv;
    csv.setAttribute('aria-label','Aperçu du fichier WADS');
    batch.append(disclosure('Afficher le fichier d’import',csv))
   }
   batch.hidden=false;
   wadsNotice.set([complete?'Liste prête à enregistrer.':'Corrigez la sélection ou les données d’inventaire avant d’enregistrer.',data.warning].filter(Boolean).join(' '),complete?'success':'warning');
   updateButtons()
  },text=>wadsNotice.set(text,'warning'))
 }
 function saveWads(){
  const items=selected();
  if(!batchKey||batchKey!==signature(items)){syncSelection();return}
  const serial=wadsSerial;
  call('WadsSave',{uuids:ids(items)},data=>{
   if(serial===wadsSerial)wadsNotice.set([data.message,bytes(data.bytes)].filter(Boolean).join(' · '),'success')
  },text=>wadsNotice.set(text,'warning'))
 }
 function scanWads(){
  scanNotice.set();media.hidden=true;media.replaceChildren();
  call('WadsInspect',{},data=>{
   const kinds=[['iso','ISO'],['wim','WIM'],['answer','Réponses'],['drivers','Pilotes'],['boot','Démarrage'],['archive','Archives']];
   const status=s=>s==='OK'?tag('OK','ok'):s==='ERROR'?tag('Erreur','bad'):tag('À vérifier','warn');
   const summary=box('pa-metrics',...kinds.map(([key,label])=>metric(label,fmt(data.counts?.[key]??0))));
   media.append(summary,el('small','',fmt(data.total)+' fichiers · '+bytes(data.bytes)+' · '+fmt(data.skipped)+' éléments ignorés'),
    grid('Contrôles des supports',[['name','Contrôle'],['status','État',status],['detail','Observation']],arr(data.checks)),
    disclosure('Fichiers inspectés',grid('Fichiers inspectés',[['path','Chemin relatif'],['kind','Type',k=>kinds.find(item=>item[0]===k)?.[1]||'–'],
     ['bytes','Taille',bytes],['status','État',status],['detail','Observation']],arr(data.files),
     {label:'Tous les types',key:'kind',options:kinds})));
   media.hidden=false;scanNotice.set(data.warning);window.dispatchEvent(new CustomEvent('wxWadsInspected',{detail:data}))
  },text=>scanNotice.set(text,'warning'))
 }
 // ACL · les réglages natifs restent côté Rust. Seule la synthèse est présentée.
 const profiles=[['audit','Revue générale'],['view','Consultation'],['reports','Rapports'],['deployment','Déploiement']];
 const profile=select('acl-profile','Mission de référence',profiles);
 const checkAcl=identify(button('Examiner mes droits','shield',()=>readAcl(false),'pa-main'),'acl-review');
 const fileAcl=identify(button('Choisir waptserver.ini…','folder',()=>readAcl(true)),'acl-file');
 const review=box('stack'),aclNotice=message();
 const aclSession=card(heading('user','Droits de la session WAPT',el('small','','Analyse des derniers droits déclarés par WAPT, par périmètre.')),
  box('pa-flow',field('Mission de référence',profile),checkAcl),
  el('p','','Le choix de la mission adapte les recommandations. Aucun droit ni rôle n’est modifié.'));
 aclSession.classList.add('pa-hero');
 acl.append(aclSession,card(box('between',heading('lock','Configuration du serveur',
  el('small','','Analyse locale des paramètres de connexion et des droits LDAP. Les valeurs sensibles restent masquées.')),fileAcl)),aclNotice,review);
 function resetReview(){review.replaceChildren();review.hidden=true;aclNotice.set()}
 profile.onchange=resetReview;
 function readAcl(file){
  resetReview();
  call(file?'AclFile':'Acl',file?{}:{profile:profile.value},data=>{
   const labels=[['high','Prioritaire','bad'],['review','À examiner','warn'],['info','Information','blue']];
   const entries=arr(data.rows);
   const report=card(heading('shield',data.source||'Résultat de la revue',el('small','',
    [file?'Fichier local':profiles.find(x=>x[0]===data.profile)?.[1],data.summary].filter(Boolean).join(' · '))));
   if(entries.length){
    const tiles=box('pa-metrics',...labels.map(([key,label,cls])=>metric(label,fmt(entries.filter(r=>r.level===key).length),cls)));
    const columns=[['level','Priorité',key=>{const x=labels.find(l=>l[0]===key);return tag(x?.[1]||'Indéterminée',x?.[2]||'warn')}],
     ['scope','Périmètre'],['name','Droit ou contrôle'],['status','Observation'],['advice','Recommandation']];
    report.append(tiles,grid('Revue des droits',columns,entries,{label:'Toutes les priorités',key:'level',options:labels}))
   }else report.append(el('div','pa-empty','Aucun droit exploitable dans les données reçues.'));
   if(data.warning)report.append(el('div','note'+(entries.length?'':' warning'),data.warning));
   if(arr(data.recommendations).length){
    const tips=el('ul','pa-tips');
    for(const text of data.recommendations)tips.append(el('li','',text));
    report.append(el('h3','','Points à vérifier'),tips)
   }
   review.replaceChildren(report);review.hidden=false
  },text=>aclNotice.set(text,'warning'))
 }
 function updateButtons(){
  const items=selected(),active=arr(capability?.actions);
  const ready=!!items.length&&signature(items)===selectionKey;
  preflight.disabled=!ready;save.disabled=!ready||batchKey!==selectionKey;
  directReady=!sending&&ready&&!!capability?.available&&active.includes(operation[0]);
  for(const b of ops.children)b.disabled=sending||(!!capability?.available&&!active.includes(b.dataset.deployOp));
  pkg.disabled=loadCatalog.disabled=verify.disabled=catalog.root.inert=sending;syncCart()
 }
 function syncSelection(force=false){
  const items=force?[]:selected(),sig=signature(items);
  if(force||sig!==selectionKey){
   selectionKey=sig;planSerial++;
   if(dialog.open)dialog.close();
   clearBatch();err.set();
   for(const render of selectionPanels)render(items)
  }
  updateButtons()
 }
 function clear(){
  generation++;catalogSerial++;trackingEpoch++;capability=null;sending=false;
  dialog.close();dialog.replaceChildren();
  starred.clear();indexPackages([]);pkg.value='';basket.length=0;missing.clear();report=null;kept=null;told=false;resetCart();
  capabilityMsg.textContent=START;control.clear();
  profile.value='audit';resetReview();scanNotice.set();
  outcome.replaceChildren();outcome.hidden=true;media.replaceChildren();media.hidden=true;
  running.hidden=true;stageContext=stage.textContent='';progress.value=0;
  choose(operations.find(enabled)||operations[0]);syncSelection(true)
 }
 // Le modèle, le profil de paquets et le compte rendu partent d’ici, sans jamais envoyer.
 window.wxCampagne=Object.freeze({
  basket:()=>[...basket],open:()=>!!campaign||sending,add,
  // Le panier dans Lots et vagues, ou l’étape en cours pendant une campagne.
  show(){window.show(campaign?'deploiement':'Lots');cart.scrollIntoView({block:'start'});cart.querySelector('button:not(:disabled,[hidden])')?.focus({preventScroll:true})},
  // Préremplir le panier. absent : noms que le dépôt chargé ne connaît pas.
  fill(names,absent){if(campaign||sending)return false;fill(names,absent);return true},
  report:()=>report&&summary(),
  // Cause lue dans le journal du poste. Un nouvel état de ce poste la remplace.
  cause:(uuid,name,text)=>{report?.read.set(norm(uuid)+'\n'+norm(name),text)},notice:(text,kind)=>cartNotice.set(text,kind),sync:()=>syncCart(),
  // Les données gardées sur ce PC viennent d’être effacées. La simulation ouverte continue.
  forgotten(){if(campaign)campaign.step.kept=false;setKept(null);syncCart()}
 });
 window.addEventListener('wxFeaturesChanged',()=>{
  drawKept();
  if(campaign)drawStep(campaign.step);
  if(enabled(operation)){
   if(pkgRow.hidden===operation[4])choose(operation);
   else syncDirect();
   return
  }
  const next=operations.find(i=>enabled(i)&&arr(capability?.actions).includes(i[0]))||operations.find(enabled);
  if(next)choose(next);
  else{planSerial++;pkgRow.hidden=true;syncDirect()}
 });
 window.addEventListener('wxSelection',()=>syncSelection());
 window.addEventListener('wxAside',()=>{planSerial++;if(dialog.open)dialog.close();updateButtons()});
 window.addEventListener('wxClear',clear);
 window.addEventListener('wxLogout',clear);
 mountCart(document.body.dataset.page);clear();queueMicrotask(()=>syncSelection())
})();
