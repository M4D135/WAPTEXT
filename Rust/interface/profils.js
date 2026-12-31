;(()=>{
 'use strict';
 // Paquets attendus par profil. La comparaison lit WAPT paquet par paquet et n’installe rien.
 const root=$('depotContent'),C=window.wxConformite;if(!root||!C)return;
 const clean=v=>typeof v==='string'||typeof v==='number'?String(v).trim():'',fold=v=>clean(v).toLowerCase(),arr=v=>Array.isArray(v)?v:[];
 const {number,plural}=window.wxFormat,can=key=>window.wxFeatures?.can(key)!==false;
 const box=(css,...nodes)=>{const n=el('div',css);n.append(...nodes);return n};
 const run=(id,text,im,fn,css='outline')=>{const b=button(text,im,css,()=>{if(!locked())fn()});b.type='button';b.id=id;return b};
 const field=(name,node)=>{const n=el('label','field');n.append(el('span','',name),node);return n};
 document.head.append(el('style','',`
 .pf-line{display:flex;flex-wrap:wrap;gap:9px;align-items:end}.pf-line select{width:auto;max-width:min(340px,100%)}#pfSaid{margin:0;font-size:12.5px;line-height:1.5}#pfSaid:empty{display:none}
 #pfCard .tw-holder{max-height:42vh}#pfDialog{width:min(640px,calc(100vw - 20px));max-height:calc(100vh - 26px);overflow:auto;border-radius:20px}#pfDialog .dialog-content{padding:18px 22px;gap:12px}#pfDialog h2{font-size:19px}#pfDialog textarea{min-height:130px}`));
 const STATES={absent:'Absent',different:'Autre version',error:'En erreur',unknown:'Inconnu',ok:'Conforme',excluded:'Site exclu'};
 let profiles=[],snapshot=null,going=null,result=null;
 const choice=el('select');choice.id='pfChoice';
 const said=el('p');said.id='pfSaid';said.setAttribute('role','status');
 const tell=(text,kind='')=>{said.textContent=text;said.className=kind?'note '+kind:''};
 const picked=()=>profiles.find(p=>p.name===choice.value);
 const compare=run('pfCompare','Comparer au parc','scan',check,'gradient'),halt=run('pfStop','Arrêter','stop',()=>{if(going){going.stop=true;if(going.rid)window.wxReads.stop(going.rid);buttons()}});
 const add=run('pfAdd','Nouveau profil…','plus',()=>edit(null)),change=run('pfEdit','Modifier…','',()=>edit(picked()));
 const lot=run('pfLot','Préparer un lot depuis le profil','right',prepare,'gradient');
 const grid=window.wxTableau.create({id:'pfTable',label:'Écarts au profil',size:100,sort:{key:'state',order:1},empty:()=>'Aucun écart constaté.',columns:[
  {key:'host',title:'Poste',value:r=>r.host.ref.name,pinned:true},{key:'site',title:'Site',value:r=>r.host.site||'–'},{key:'package',title:'Paquet',value:r=>r.item.name},
  {key:'expected',title:'Attendue',value:r=>r.item.expected||'toute version'},{key:'seen',title:'Observée',value:r=>r.item.seen||'–'},{key:'state',title:'État',value:r=>STATES[r.item.state]}]});
 const gaps=box('stack',grid.root,box('actions',lot));gaps.hidden=true;
 const card=box('card stack',box('between',box('title-row',box('icon-box',icon('shield')),box('fill',el('h2','','Profils de paquets'),el('small','','Les paquets qu’un poste doit avoir. Gardés avec vos réglages, sans aucun nom de poste.'))),add),
  box('pf-line',field('Profil',choice),compare,halt,change),said,gaps);
 card.id='pfCard';root.append(card);

 function buttons(){
  const none=!profiles.length&&'Aucun profil enregistré.',busy=going&&'Une comparaison est en cours.';
  for(const [b,off] of [[compare,none||busy||!snapshot&&'Chargez d’abord le parc.'],[change,none||busy],[add,busy],[lot,busy]]){b.disabled=!!off;if(off)b.dataset.why=off;else delete b.dataset.why}
  choice.disabled=!!going;halt.hidden=!going;halt.disabled=!!going?.stop
 }
 function draw(){
  const held=choice.value;
  choice.replaceChildren(...(profiles.length?profiles.map(p=>new Option(p.name+' · '+plural(p.packages.length,'paquet'),p.name)):[new Option('Aucun profil enregistré','')]));
  if(profiles.some(p=>p.name===held))choice.value=held;
  buttons()
 }
 function forget(text=''){result=null;gaps.hidden=true;grid.setData([]);tell(text,text?'warning':'')}
 choice.onchange=()=>forget();
 // Une lecture par paquet, douze au plus. Arrêtée ou refusée, rien n’est conclu.
 const halted=()=>Object.assign(Error('Comparaison arrêtée. Aucun écart n’est retenu.'),{halted:true});
 function read(job,name){
  return new Promise((resolve,reject)=>{
   if(job.stop)return reject(halted());
   const context={direct:true,quiet:true,own:true,drop(){reject(halted())},reply(r){
    job.rid=0;const data=r.data||{},error=clean(data.error||r.error);
    if(r.closed===true||data.closed===true){window.wxSource.expire(r);return reject(Error(error||'Session interrompue. Reconnectez-vous.'))}
    if(job.stop||going!==job)return reject(halted());
    if(r.ok&&!error)resolve({rows:arr(data.rows),partial:data.partial===true||!!clean(data.warning),warning:clean(data.warning)});else reject(Error(error||'Lecture impossible.'))
   }};
   if(send('Api',{op:'package',arg:name},context))job.rid=context.rid;else reject(Error('La lecture n’a pas pu démarrer. Une autre opération est peut-être en cours.'))
  })
 }
 async function check(){
  const profile=picked();if(!profile||going||!snapshot)return;
  const job=going={stop:false,rid:0},owner=snapshot;forget();buttons();
  try{
   const readings=new Map(),warnings=new Set();
   for(const [i,p] of profile.packages.entries()){
    tell('Lecture '+(i+1)+' sur '+profile.packages.length+' · '+p.name+'…');
    const got=await read(job,p.name);readings.set(p.name,got);if(got.warning)warnings.add(got.warning)
   }
   if(owner!==snapshot)throw halted();
   const issues=window.wxUuid.audit(owner).reasons;
   const hosts=owner.hosts.map(h=>({uuid:h.uuid,site:clean(h.businessSite)||clean(h.site),uuidIssue:issues.get(h),ref:h}));
   const seen=C.evaluate(profile,readings,hosts),missing=C.missing(seen);
   result={profile,owner,missing};
   grid.setData(seen.rows.flatMap(r=>r.items.filter(x=>!['ok','excluded'].includes(x.state)).map(item=>({host:r.host,item}))));
   const c=seen.counts,more=(n,one,many)=>n?', '+plural(n,one,many):'';
   gaps.hidden=!(c.absent+c.different+c.error+c.unknown);lot.hidden=!missing.length;
   lot.lastChild.textContent='Préparer un lot depuis le profil ('+number(missing.length)+')';
   tell(plural(c.ok,'poste conforme','postes conformes')+', '+plural(missing.length,'poste à mettre en conformité','postes à mettre en conformité')+more(c.error,'poste en erreur, à dépanner d’abord','postes en erreur, à dépanner d’abord')+more(c.unknown,'poste inconnu, hors du lot','postes inconnus, hors du lot')+more(c.excluded,'poste d’un site exclu','postes de sites exclus')+'. Rien n’est installé.'+
    ([...warnings].map(w=>' '+w).join('')),warnings.size||c.unknown?'warning':'')
  }catch(e){if(going===job)forget(e.message)}
  finally{if(going===job){going=null;buttons()}}
 }
 // Postes s’ouvre sur les seuls écarts, déjà cochés. La simulation et l’envoi restent dans Lots et vagues.
 function prepare(){
  if(!result||result.owner!==snapshot)return forget('Le relevé du parc a changé. Comparez de nouveau.');
  const hosts=result.missing.map(h=>h.ref),names=result.profile.packages.map(p=>p.name),wanted=new Set(hosts);
  if(window.wxCampagne.open())return tell('Fermez d’abord la simulation en cours dans Lots et vagues.','warning');
  if(window.wxPostes.focus(hosts,'Écarts au profil '+result.profile.name)!==true)return tell('Les postes en écart ne peuvent pas être affichés. Vérifiez les filtres de Postes.','warning');
  const indices=snapshot.hosts.flatMap((h,i)=>wanted.has(h)?[i]:[]);
  if(!window.wxPostes.useBatch(indices,snapshot.revision))return window.notice('Les écarts sont affichés, mais pas cochés. Cochez-les dans Postes.','warn');
  window.wxCampagne.fill(names,[]);
  window.notice(plural(hosts.length,'poste coché','postes cochés')+' et '+plural(names.length,'paquet')+' au panier. Rien n’est envoyé.','ok',{label:'Ouvrir Lots et vagues',run:()=>window.show('Lots')})
 }

 // --- Saisie d’un profil. Un paquet par ligne : nom, version au moins égale, ou = pour une version exacte.
 const dialog=el('dialog');dialog.id='pfDialog';dialog.setAttribute('aria-label','Profil de paquets');
 const title=el('h2');
 const name=el('input');name.id='pfName';name.maxLength=64;name.autocomplete='off';name.placeholder='Par exemple Base';
 const lines=el('textarea','mono');lines.id='pfLines';lines.spellcheck=false;lines.placeholder='outil-bureau 2.1-3\noutil-reseau = 1.4\noutil-son';
 const sites=el('select');sites.id='pfSites';sites.multiple=true;sites.size=5;
 const error=el('p');error.id='pfError';error.setAttribute('role','status');
 let editing=null,warned='';
 const save=run('pfSave','Enregistrer','ok',submit,'gradient'),drop=run('pfDrop','Supprimer ce profil…','trash',()=>{
  const p=editing;dialog.close();confirmBox('Supprimer ce profil ?','« '+p.name+' » quitte vos réglages. Aucun poste ne change.','Supprimer',()=>keep(profiles.filter(x=>x!==p)))
 });
 dialog.append(box('dialog-content stack',title,field('Nom du profil',name),field('Paquets attendus, un par ligne',lines),
  el('small','','« outil 2.1-3 » accepte cette version ou une plus récente. « outil = 2.1-3 » demande exactement celle-ci. Sans version, la présence suffit. Douze paquets au plus.'),
  field('Sites exclus, aucun choix : tous les sites comptent',sites),error,box('between',drop,box('actions',run('pfCancel','Annuler','',()=>dialog.close()),save))));
 document.body.append(dialog);
 function edit(profile){
  if(!can('packageProfiles'))return window.wxFeatures.deny();
  if(document.querySelector('dialog[open]'))return;
  editing=profile||null;warned='';error.textContent='';error.className='';drop.hidden=!profile;save.lastChild.textContent='Enregistrer';
  title.textContent=profile?'Modifier le profil':'Nouveau profil';name.value=profile?.name||'';
  lines.value=arr(profile?.packages).map(p=>p.name+(p.version?(p.exact?' = ':' ')+p.version:'')).join('\n');
  const known=arr(profile?.except),all=[...new Set([...known,...arr(snapshot?.hosts).map(h=>clean(h.businessSite)||clean(h.site))])].filter(Boolean).sort((a,b)=>a.localeCompare(b,'fr',{numeric:true}));
  sites.replaceChildren(...all.map(s=>{const o=new Option(s,s);o.selected=known.includes(s);return o}));
  dialog.showModal();name.focus()
 }
 const parse=text=>text.split('\n').map(l=>l.trim()).filter(Boolean).map(l=>{
  const m=/^(\S+?)(?:\s*(=)\s*|\s+)(.*)$/.exec(l);
  return m?{name:m[1],version:m[3].trim(),...(m[2]?{exact:true}:{})}:{name:l}
 });
 function submit(){
  const except=[...sites.selectedOptions].map(o=>o.value),next={name:clean(name.value),packages:parse(lines.value),...(except.length?{except}:{})};
  const refuse=text=>{error.textContent=text;error.className='note warning'};
  const got=C.check(next,window.wxDepot?.packages?.()||null),bad=next.packages.find(p=>!/^[a-z0-9][a-z0-9_.+-]*$/i.test(p.name));
  if(!got.ok)return refuse(got.errors.join(' '));
  if(bad)return refuse('Nom de paquet à vérifier : « '+bad.name+' ».');
  if(profiles.some(p=>p!==editing&&fold(p.name)===fold(next.name)))return refuse('Un profil porte déjà ce nom.');
  if(!editing&&profiles.length>=20)return refuse('Vingt profils au maximum.');
  // Absent du dépôt chargé : le dire une fois. Un second clic garde le profil tel quel.
  const key=JSON.stringify(next);
  if(got.warnings.length&&warned!==key){warned=key;save.lastChild.textContent='Enregistrer quand même';return refuse(got.warnings.join(' '))}
  keep(editing?profiles.map(p=>p===editing?next:p):[...profiles,next]);choice.value=next.name;dialog.close()
 }
 function keep(next){profiles=next;window.wxSaveStyle({packageProfiles:next});forget();draw()}
 window.addEventListener('wxPrefs',({detail})=>{if(!Object.hasOwn(detail||{},'packageProfiles'))return;profiles=arr(detail.packageProfiles).filter(p=>p&&typeof p==='object');forget();draw()});
 const changed=(next,text)=>{const job=going;if(job){job.stop=true;going=null;if(job.rid)window.wxReads.stop(job.rid)}snapshot=next;const had=!!result||!!job;forget(had?text:'');buttons()};
 window.addEventListener('wxData',e=>changed(e.detail||null,'Le relevé du parc a changé. Comparez de nouveau.'));
 for(const event of ['wxClear','wxLogout'])window.addEventListener(event,()=>{if(dialog.open)dialog.close();changed(null,'')});
 snapshot=window.wxSource.current()||null;draw()
})();
