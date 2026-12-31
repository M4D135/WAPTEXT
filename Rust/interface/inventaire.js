;(()=>{
 'use strict';
 // Le relevé par défaut vient seulement de WAPT. Le complément WMI reste
 // séparé et ne s'exécute que sur demande explicite pour une fiche unique.
 const clean=v=>String(v??'').trim();
 const norm=v=>clean(v).normalize('NFD').replace(/\p{M}/gu,'').toLowerCase();
 const fmt=n=>n.toLocaleString('fr-FR');
 const box=(css,...nodes)=>{const n=el('div',css);n.append(...nodes);return n};
 const btn=(title,img,fn)=>button(title,img,'outline',()=>{if(!locked())fn()});
 const {date,bytes,state}=window.wxFormat;
 const online=s=>state(s,'reach').text;
 document.head.append(el('style','',[
 '#ivTop .between,#ivPanel .between,#ivTop .actions,#ivPanel .actions{flex-wrap:wrap}',
 '#ivTop .actions button,.iv-activity button{font-size:12.5px;min-height:32px;padding:7px 10px}',
 '#ivTop #ivSource,.iv-activity p{font-size:12.5px;line-height:1.55}#ivTop #ivNotice{font-size:13px;margin:0;padding:10px 12px;line-height:1.5;overflow-wrap:anywhere;white-space:normal}',
 '#ivTop .iv-error,.iv-activity .iv-error{color:var(--danger);background:var(--wx-red,#fff1f4)}#ivMetrics,.iv-facts{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(158px,100%),1fr));gap:10px}',
 '.iv-key{min-width:0;background:var(--wx-soft);border-radius:11px;padding:11px 13px}.iv-key span{display:block;color:var(--secondary);font-size:10px;letter-spacing:.5px;text-transform:uppercase;font-weight:650;margin-bottom:5px}.iv-key strong{font-size:13px;font-weight:650;overflow-wrap:anywhere}',
 '#ivPanel{gap:12px;min-width:0}#ivPanel .segment button,#ivTools button{font-size:12.5px;min-height:31px;padding:6px 10px}#ivTools input{width:min(310px,100%);height:34px;font-size:13px}',
 '#ivLive{display:block;padding:13px 17px;min-width:0}#ivLive summary{font-weight:650;font-size:14px;cursor:pointer;color:var(--blue)}#ivLive summary small{color:var(--secondary);font-size:12px;font-weight:400;margin-left:10px}',
 '#ivLive .stack{margin-top:13px;gap:11px}#ivLive .between{flex-wrap:wrap}#ivLive p,#ivLive button{font-size:12.5px;overflow-wrap:anywhere}#ivLive button{padding:7px 10px;min-height:32px}#ivLive .iv-error{color:var(--danger)}#ivLive .iv-facts:empty{display:none}',
 '#ivTree{min-width:0;border:1px solid var(--wx-grid);border-radius:12px;overflow:auto;max-height:clamp(265px,53vh,740px);overscroll-behavior:contain;scrollbar-width:thin}',
 '#ivTree .iv-line{display:grid;grid-template-columns:minmax(0,44%) minmax(0,1fr);column-gap:8px;align-items:center;font-size:12.5px;border-bottom:1px solid var(--wx-grid);min-height:31px;overflow-wrap:anywhere}',
 '#ivTree .iv-line>*{min-width:0;padding:6px 12px}#ivTree .iv-line>:first-child{padding-left:calc(13px + var(--level,0)*min(15px,2vw))}',
 '#ivTree .iv-header{position:sticky;top:0;z-index:1;font-size:12px;font-weight:650;background:var(--wx-soft);color:var(--secondary)}',
 '#ivTree summary{list-style:none;cursor:pointer;color:var(--wx-accent);font-weight:620}#ivTree summary::-webkit-details-marker{display:none}',
 '#ivTree summary .iv-key-name{display:flex;align-items:center;gap:6px}#ivTree summary .iv-key-name:before{content:"›";display:inline-block;font-size:16px;line-height:12px;transform-origin:center}',
 '#ivTree details[open]>summary .iv-key-name:before{transform:rotate(90deg)}#ivTree summary span:last-child{font-weight:500;color:var(--secondary);font-size:12px}',
 '#ivTree .iv-group>summary{background:var(--wx-soft)}#ivTree .iv-line:not(.iv-header):hover{background:var(--wx-hover)}#ivTree .iv-value{font-variant-numeric:tabular-nums;white-space:pre-wrap;user-select:text}#ivTree .iv-path{color:var(--secondary);user-select:text}',
 '#ivTree .iv-none{font-size:13px;margin:14px}#inventory{max-height:54vh;line-height:1.6}#ivTabs button[aria-pressed=true]{color:white;background:linear-gradient(112deg,#0964df,#6154ea)}',
 '.iv-activity .between{flex-wrap:wrap}.iv-activity .iv-key{padding:8px 11px}.iv-activity.card{gap:11px;padding:15px 17px}.iv-activity .title-row{min-width:0}.iv-activity .iv-line-title{font-size:14px;color:var(--ink)}',
 '@media(max-width:720px){#ivTools{width:100%}#ivTools input{width:100%}#ivTree .iv-line{font-size:12px}#ivTree .iv-line>*{padding-right:6px}}'
 ].join('\n')));
 const captions={host_info:'Système, profils et groupes',host_metrics:'Mémoire et stockage',host_networking:'Réseau',wapt:'Agent et activité WAPT'};
 const activityPages=['Service','Cache','Journaux'];
 const activityTitle={Service:'Agent vu par le serveur WAPT',Cache:'Paquets et tâches signalés par WAPT',Journaux:'Dernière activité enregistrée par WAPT'};
 const explanation={Service:'La joignabilité est le dernier état de connexion connu. Pour vérifier le service lui-même, utilisez la lecture Windows ci-dessous.',Cache:'Les tâches et les mises à jour ne décrivent pas le contenu du cache. L’analyse ci-dessous consulte directement les fichiers.',Journaux:'Les événements de l’agent proviennent de WAPT. Pour lire les fichiers du poste, utilisez les commandes ci-dessous.'};
 let last=null,tree={},epoch=0,request=null,scheduled=0,expanded=new Set(),activityError='';
 const treeRoot=$('ivTree'),search=$('ivSearch'),reload=$('inventoryWapt'),msg=$('ivNotice');
 const details=btn('Actualiser depuis WAPT','rotate',()=>read(true));details.id='ivActivityRead';
 const title=el('h3','iv-line-title'),description=el('p'),facts=box('iv-facts'),activityNote=el('p');
 const activity=box('card iv-activity',box('between',box('title-row',box('icon-box',icon('network')),box('fill',title,description)),details),facts,activityNote);
 activity.id='ivActivity';activity.hidden=true;
 function context(){
  const data=wxSource.current(),found=wxSource.findHost();
  if(!pc())return {why:'Choisissez un poste dans Postes ou saisissez son nom dans le bandeau.'};
  if(!data)return {login:true,why:'Connectez-vous au serveur WAPT pour lire le relevé de ce poste.'};
  if(found.length!==1)return {why:found.length?'Plusieurs fiches correspondent à ce nom. Sélectionnez le nom DNS complet.':'Ce nom ne figure pas dans le parc WAPT visible par votre compte.'};
  const h=found[0],uid=clean(h.uuid),issue=wxUuid.audit(data).reasons.get(h);
  if(issue==='invalid')return {why:'UUID invalide. Vérifiez la fiche WAPT puis actualisez le parc.'};
  if(issue==='missing'||!uid)return {why:'Aucun UUID WAPT sur cette fiche. Actualisez le parc.'};
  if(issue==='shared'||data.hosts.filter(x=>clean(x.uuid).toLowerCase()===uid.toLowerCase()).length!==1)
   return {why:'Identifiant WAPT partagé par plusieurs fiches. Vérifiez le parc avant la lecture.'};
  return {h,uid}
 }
 function key(label,value){return box('iv-key',el('span','',label),el('strong','',clean(value)||'–'))}
 // L'identité remote est résolue par le moteur, jamais transmise avec la lecture.
 const live=el('details','card'),caption=el('summary','','Inventaire Windows en direct');
 live.id='ivLive';caption.append(el('small','','WMI · Facultatif · Lecture seule'));
 const liveFacts=box('iv-facts'),liveNote=el('p'),liveProfile=el('p');
 liveFacts.id='ivLiveFacts';liveNote.id='ivLiveNote';liveNote.setAttribute('role','status');liveProfile.id='ivLiveProfile';
 const liveRead=btn('Lire en direct','windows',readLive);liveRead.id='ivLiveRead';
 const liveLogin=btn('Autre compte','user',()=>$('accessLogin').click());liveLogin.id='ivLiveLogin';
 const liveManage=btn('Gérer les profils','settings',()=>show('Compte'));liveManage.id='ivLiveManage';
 live.append(caption,box('stack',box('between',box('fill',liveProfile,
  el('p','','Utilisez un compte autorisé pour WMI et DCOM. Cette lecture ponctuelle ne modifie ni le poste ni le relevé WAPT.')),
  box('actions',liveLogin,liveManage,liveRead)),liveNote,liveFacts));
 $('ivTop').after(live);
 // Le même relevé pour tout le parc que dans Postes, avec la même date.
 $('copyInventory').after(window.wxEtendu.button());
 let liveRequest=null,liveUnseen=null,liveStamp='';
 const liveDNS=v=>clean(v).replace(/\.$/,'').toLowerCase();
 function liveTarget(){
  const {h,uid,why}=context(),snapshot=wxSource.current();
  if(!h)return {why};
  if(wxSource.isLocal())return {why:'La lecture directe est réservée à un poste distant.'};
  const target=liveDNS(h.fqdn||h.name);
  if(!target.includes('.')||!Number.isSafeInteger(snapshot.revision)||snapshot.revision<1)
   return {why:'Actualisez le parc pour obtenir une fiche WAPT avec un nom DNS complet.'};
  const n=Number($('machineSelected')?.dataset.count||0);
  if(n>0&&(n!==1||window.wxPostes?.selected()[0]!==h))
   return {why:'Gardez une seule case cochée dans Postes et vérifiez que le filtre affiche bien cette fiche.'};
  return {target,uuid:uid,revision:snapshot.revision}
 }
 function liveStatus(value='',bad=false){
  liveNote.textContent=value;liveNote.hidden=!value;liveNote.classList.toggle('iv-error',bad)
 }
 function resetLive(){
  liveRequest=liveUnseen=null;liveStamp='';liveFacts.replaceChildren();
  const {target,why}=liveTarget(),id=window.wxAccess?.identity('remote');
  const label=accounts.find(a=>a.id===id)?.user||({session:'Compte temporaire',legacy:'Compte hérité'})[id]||'Session Windows';
  liveProfile.textContent=[target,label].filter(Boolean).join(' · ');
  liveRead.disabled=!!why;liveStatus(why)
 }
 const liveChanged='Cible ou profil modifié. Recommencez la lecture.';
 const liveMatch=(obj,asked)=>obj.uuid===asked.uuid&&obj.revision===asked.revision&&liveDNS(obj.target)===asked.target;
 const liveSame=asked=>asked.epoch===epoch&&wxAccess.identity('remote')===asked.profile&&liveMatch(liveTarget(),asked);
 function readLive(){
  if(page!=='Inventaire'||!live.open||locked()||liveRequest)return;
  const ref=liveTarget();
  if(ref.why){resetLive();return}
  const asked=liveRequest={...ref,epoch,profile:wxAccess.identity('remote')};
  liveStatus('Lecture WMI de '+ref.target+'…');
  if(!send('LiveHardware',ref,{reply:r=>liveReply(r,asked),drop(){if(liveRequest===asked){resetLive();liveStatus(liveChanged,true)}}})){
   liveRequest=null;liveStatus('La lecture WMI n’a pas pu démarrer.',true)
  }
 }
 // Le technicien peut consulter une autre vue pendant cette lecture. Seuls un autre
 // poste, un autre relevé ou un autre profil écartent son résultat.
 function liveReply(reply,expected){
  if(liveRequest!==expected){notice(liveChanged,'warn');return}
  const data=reply.data||{};liveRequest=null;
  if(!liveSame(expected)||(reply.ok&&!liveMatch(data,expected))){
   resetLive();liveStatus(liveChanged,true);notice(liveChanged,'warn');return
  }
  if(!reply.ok){
   liveStatus((reply.error||'Lecture WMI indisponible.')+(liveStamp?' Valeurs précédentes conservées · '+liveStamp:''),true);return
  }
  const capacity=v=>Number.isFinite(v)&&v>=0?bytes(v):'';
  const cards=[key('Windows',data.os),key('Build',data.build),key('Dernier démarrage',data.boot),
   key('Matériel',[data.manufacturer,data.model].filter(Boolean).join(' ')),key('Mémoire physique',capacity(data.physical)),
   key('Mémoire visible',capacity(data.visible)),key('Mémoire disponible',capacity(data.available))];
  const processors=arr(data.processors),volumes=arr(data.volumes);
  if(!processors.length)cards.push(key('Processeur',''));
  processors.forEach((p,i)=>cards.push(key('Processeur '+(i+1),[p.name,p.cores&&p.cores+' cœurs',p.threads&&p.threads+' processeurs logiques'].filter(Boolean).join(' · '))));
  if(!volumes.length)cards.push(key('Disques fixes',''));
  for(const d of volumes){
   const free=capacity(d.free),size=capacity(d.size);
   cards.push(key(['Disque',d.drive,d.system?'· système':''].join(' '),free&&size?'Libre · '+free+' sur '+size:size))
  }
  liveFacts.replaceChildren(...cards);liveUnseen=page==='Inventaire'?null:expected;liveStamp=clean(data.stamp);
  liveStatus('WMI · '+expected.target+' · '+liveStamp+(data.truncated?' · Affichage limité à 32 composants par type.':''))
 }
 live.addEventListener('toggle',()=>{if(!live.open)resetLive()});
 for(const event of ['wxCredentialsChanged','wxLogout'])window.addEventListener(event,resetLive);
 // Filtrer ou trier Postes ne change pas la cible d’une lecture en cours ou pas encore vue.
 window.addEventListener('wxSelection',()=>{
  const kept=liveRequest||liveUnseen;
  if(!kept||!liveSame(kept))resetLive()
 });
 function status(text='',bad=false){msg.textContent=text;msg.hidden=!text;msg.classList.toggle('iv-error',bad)}
 function activityView(){
  // Dans Maintenance, la carte de l’agent (poste.js) reprend ces valeurs. Coupée, celle-ci revient.
  if(!activityPages.includes(page)||page==='Service'&&window.wxFeatures?.can('agentCheck')){activity.remove();return}
  const {h,login,why}=context(),w=tree.wapt||{};
  title.textContent=activityTitle[page];
  details.disabled=!h&&!login;
  details.lastElementChild.textContent=login?'Connexion WAPT':'Actualiser depuis WAPT';
  description.textContent=why||[h.name||h.fqdn,'Agent '+(w.wapt_version_full||w.wapt_version||h.version||'non renseigné'),'Dernier contact · '+date(w.last_seen_on||h.contact,{relative:false})].join('  ·  ');
  const info=[];
  if(h){
   info.push(key('Connexion WAPT',online(w.reachable??h.reachable)),key('État des paquets',state(w.host_status||h.status,'host').text));
   if(page==='Service'&&w.waptservice_port)info.push(key('Port configuré',w.waptservice_port));
   if(w.last_operation_on)info.push(key('Dernière opération',date(w.last_operation_on)));
   for(const [k,l] of [['running_tasks_count','Tâches en cours'],['errors_count','Erreurs'],['upgrades_count','À mettre à jour'],['pending_install_count','À installer'],['pending_remove_count','À retirer']]){
    if(Number.isFinite(w[k]))info.push(key(l,fmt(w[k])))
   }
  }
  facts.replaceChildren(...info);facts.hidden=!info.length;
  activityNote.textContent=activityError||explanation[page];activityNote.classList.toggle('iv-error',!!activityError);
  const target=$(page);
  if(activity.parentElement!==target){
   if($('accessBar')?.parentElement===target)$('accessBar').after(activity);
   else target.prepend(activity)
  }
  activity.hidden=false
 }
 function switchMode(raw){
  const has=Object.keys(tree).length>0;
  raw=raw&&has;
  $('ivProperties').disabled=!has;
  setChoice('ivProperties','ivSummary',!raw);
  treeRoot.hidden=$('ivTools').hidden=!raw;
  $('inventory').hidden=raw
 }
 function pretty(k,value){
  if(typeof value==='number'&&['physical_memory','Size','FreeSpace'].includes(k))return bytes(value)+'  ·  '+fmt(value)+' octets';
  return clean(value)||'–'
 }
 function draw(){
  const terms=norm(search.value).split(/\s+/).filter(Boolean);
  // Sur Edge, toggle peut être différé jusqu'après la frappe suivante.
  // Photographier les branches avant de remplacer la vue non filtrée.
  if(treeRoot.dataset.filtered==='false'&&treeRoot.childElementCount){
   expanded=new Set([...treeRoot.querySelectorAll('details[open]')].map(d=>d.dataset.branch))
  }
  treeRoot.dataset.filtered=String(terms.length>0);
  treeRoot.replaceChildren(box('iv-line iv-header',el('span','','Propriété'),el('span','','Valeur')));
  let n=0;
  function branch(parent,key,value,depth,path){
   const nested=value!==null&&typeof value==='object',id=JSON.stringify(path);
   if(nested){
    const pairs=Object.entries(value),details=el('details',depth===0?'iv-group':'');
    const heading=el('summary','iv-line');heading.style.setProperty('--level',depth);
    heading.append(el('span','iv-key-name',key),el('span','',depth===0?captions[key]||'':fmt(pairs.length)+' élément'+(pairs.length>1?'s':'')));
    details.append(heading);
    for(const [name,v] of pairs)branch(details,name,v,depth+1,[...path,name]);
    if(terms.length&&details.childElementCount===1&&!terms.every(t=>norm(path.join(' ')).includes(t)))return;
    details.open=terms.length>0||expanded.has(id);
    details.dataset.branch=id;
    details.ontoggle=()=>{
     if(!details.isConnected||terms.length)return;
     if(details.open)expanded.add(id);else expanded.delete(id)
    };
    parent.append(details);return
   }
   const display=pretty(key,value);
   if(terms.length&&!terms.every(t=>norm(path.join(' ')+' '+display).includes(t)))return;
   const line=box('iv-line',el('span','iv-path',key),el('span','iv-value',display));
   line.style.setProperty('--level',depth);line.title=path.join(' / ');parent.append(line);n++
  }
  for(const name of Object.keys(captions))if(tree[name])branch(treeRoot,name,tree[name],0,[name]);
  if(!n)treeRoot.append(el('p','iv-none','Aucune propriété ne correspond à cette recherche.'));
  treeRoot.scrollTop=0
 }
 function setExpanded(on){
  for(const d of treeRoot.querySelectorAll('details')){
   d.open=on;
   if(!search.value){if(on)expanded.add(d.dataset.branch);else expanded.delete(d.dataset.branch)}
  }
 }
 $('ivExpand').onclick=()=>setExpanded(true);$('ivFold').onclick=()=>setExpanded(false);
 $('ivProperties').onclick=()=>switchMode(true);$('ivSummary').onclick=()=>switchMode(false);
 search.oninput=draw;
 function clear(){
  last=null;tree={};inventory='';activityError='';$('inventory').textContent='';treeRoot.replaceChildren();
  $('ivPanel').hidden=$('ivMetrics').hidden=true;$('ivMetrics').replaceChildren();search.value='';
  expanded=new Set([JSON.stringify(['host_info']),JSON.stringify(['host_metrics'])]);
  $('copyInventory').disabled=true
 }
 function update(){
  const {h,why,login}=context(),w=tree.wapt||{},sys=tree.host_info||{},metrics=tree.host_metrics||{};
  $('ivSource').textContent=h?'Inventaire du '+date(last?.inventory||h.inventory)+'   ·   Dernier contact '+date(last?.contact||h.contact):'Dernier relevé conservé sur le serveur WAPT';
  reload.disabled=!h&&!login;reload.lastElementChild.textContent=login?'Connexion WAPT':last?'Relire':'Lire';
  if(why)status(why);
  if(h){
   // Le lecteur système vient de l’inventaire, la carte mère du relevé WMI et DMI quand il a été lu.
   const {find}=window.wxEquipment,disk=system(metrics),board=[find('Carte mère','Constructeur'),find('Carte mère','Produit','Modèle')].filter(Boolean).join(' ');
   const cards=[key('Processeur',sys.cpu_name||find('Processeur','Modèle','Nom')),key('Mémoire vive',metrics.physical_memory?bytes(metrics.physical_memory):''),
    key('Espace libre',disk?bytes(disk.free)+' sur '+bytes(disk.size)+' · '+disk.name:''),key('Carte mère',board||(window.wxEquipment.read()?'':'À lire avec WMI et DMI')),
    key('Modèle',sys.system_productname||h.model),key('Numéro de série',sys.serial_nr),key('Système',sys.os_name||h.os),
    key('Dernier démarrage',metrics.last_bootup_time?date(metrics.last_bootup_time):''),key('Agent WAPT',w.wapt_version||h.version)];
   $('ivMetrics').replaceChildren(...cards);$('ivMetrics').hidden=false
  }
  activityView()
 }
 function drives(metrics){
  return Object.entries(metrics?.local_drives||{}).map(([name,d])=>({name:name.replace(/:?$/,':'),size:Number(d?.Size),free:Number(d?.FreeSpace),system:/^c:?$/i.test(name)}))
   .filter(d=>d.size>0&&Number.isFinite(d.free)&&d.free>=0)
 }
 const system=metrics=>drives(metrics).find(d=>d.system);
 // Un relevé déjà lu pour ce poste reste affiché quand sa relecture échoue.
 function fail(error,erase=false){
  request=null;if(erase||!last)clear();update();
  activityError=(error||'Relevé WAPT indisponible pour ce poste.')+(last?' Le relevé précédent reste affiché.':'');status(activityError,true);activityView();
  notice(activityError,'error');sync()
 }
 function read(explicit=false){
  if(locked()||request)return;
  const {h,uid,login,why}=context();
  if(login&&explicit){$('apiOpen').click();return}
  if(!h){status(why);return}
  const captured=epoch,name=pc();
  activityError='';request={uid,captured};status('Lecture du serveur WAPT…');
  const sent=wxSource.inventory(uid,data=>{
   if(captured!==epoch||pc()!==name||context().uid!==uid){
    notice((delivering?.away?'':'Inventaire de '+(name||'ce poste')+' · ')+'La cible ou le relevé a changé pendant la lecture. Résultat écarté.','warn');return
   }
   request=null;
   if(data.uuid!=null&&data.uuid!==uid){fail('Identifiant WAPT différent du poste sélectionné. Actualisez le parc.',true);return}
   clear();last=data;tree=data.tree||{};inventory=clean(data.text);
   $('inventory').textContent=inventory||'Aucune synthèse disponible pour ce relevé.';
   if(!inventory&&!Object.keys(tree).length){fail('Aucun relevé disponible dans WAPT.');return}
   update();draw();switchMode(true);$('ivPanel').hidden=false;window.dispatchEvent(new CustomEvent('wxFiche'));
   status(clean(data.warning));sync()
  });
  if(!sent)fail('Le serveur WAPT est indisponible. Réessayez la lecture.')
 }
 function auto(delay){
  clearTimeout(scheduled);
  const token=epoch;
  // Un relevé déjà lu garde sa date. Le relire reste un choix.
  if(page!=='Inventaire'||last||!context().h)return;
  scheduled=setTimeout(()=>{if(page==='Inventaire'&&epoch===token&&!locked())read()},delay)
 }
 function changed(){
  epoch++;request=null;clearTimeout(scheduled);clear();status();update();resetLive();auto(350)
 }
 function visit(id){
  clearTimeout(scheduled);activityView();
  // Une lecture directe en cours ou pas encore vue attend le retour dans cette vue.
  if(liveUnseen&&id==='Inventaire')liveUnseen=null;
  else if(!liveRequest&&!liveUnseen){live.open=false;resetLive()}
  if(id==='Inventaire'){update();auto(0)}
 }
 // Un nouveau relevé efface l’inventaire et la lecture directe du poste affiché.
 window.addEventListener('wxAutoRefresh',e=>{
  if(!e.detail.ready||page!=='Inventaire'||!last&&!liveFacts.childElementCount)return;
  e.preventDefault();e.detail.reason='L’inventaire d’un poste est affiché.';e.detail.mark=[pc(),last?.stamp,liveStamp].join(' ')
 });
 reload.onclick=()=>{clearTimeout(scheduled);read(true)};
 window.addEventListener('wxQuery',e=>{
  const q=e.detail;
  if(q.op==='inventory'&&request&&q.arg===request.uid&&['error','cancel'].includes(q.status))fail(q.error||'Lecture du relevé interrompue.')
 });
 window.addEventListener('wxClear',changed);
 window.wxInventory={
  visit,changed,read,wait:()=>clearTimeout(scheduled),
  // Relevé lu pour le poste affiché, ou null. Les lecteurs y sont déjà triés et contrôlés.
  data:()=>last&&{at:last.inventory,tree,drives:drives(tree.host_metrics),boot:tree.host_metrics?.last_bootup_time||null}
 };
 window.addEventListener('wxFiche',()=>{if(page==='Inventaire')update()});
 changed()
})();
