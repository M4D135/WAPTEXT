;(()=>{
 'use strict';
 // Dépôt privé : catalogue, contrôle, fiche d’un paquet, retour à la version d’avant et atelier.
 // Rust lit le serveur, juge les paquets et décide de chaque retour. La page montre et prépare.
 const root=$('depotContent'),{number,plural,readNode}=window.wxFormat;
 if(!root)return;
 const clean=v=>String(v??'').trim(),fold=v=>clean(v).normalize('NFD').replace(/\p{M}/gu,'').toLowerCase();
 const can=key=>window.wxFeatures?.can(key)!==false,uid=h=>window.wxUuid.key(h);
 const box=(css,...nodes)=>{const n=el('div',css);n.append(...nodes);return n};
 const id=(name,n)=>{n.id=name;return n};
 const run=(text,im,fn,css='outline')=>{const b=button(text,im,css,()=>{if(!locked())fn()});b.type='button';return b};
 const said=name=>{const n=id(name,el('p','dp-note'));n.setAttribute('role','status');return n};
 const tell=(n,text='',tone='',at=0)=>{n.replaceChildren(text,...(at?[' ',readNode(at)]:[]));n.className='dp-note'+(tone?' '+tone:'');n.hidden=!text&&!at};
 const order=new Intl.Collator('fr',{numeric:true,sensitivity:'base'});
 const LEVELS={ready:['Prêt','ok'],check:['À vérifier','warn'],blocked:['Bloqué','bad']};
 const STATES={current:'À jour',late:'En retard',error:'En erreur',newer:'Plus récente',unknown:'Inconnu'};
 const OUTCOMES={removed:['Retiré et vérifié','ok'],restored:['Version d’avant vérifiée','ok'],present:['Toujours présent','warn'],absent:['Pas encore réinstallé','warn'],unknown:['Inconnu','warn']};
 const MOST=20;
 document.head.append(el('style','',[
 '#depotContent .card{gap:12px;min-width:0}#depotContent .between,.dp-bar{flex-wrap:wrap}.dp-bar{display:flex;gap:8px;align-items:center}.dp-bar input[type=search]{flex:1 1 240px;max-width:400px;min-width:0;width:auto}.dp-bar button{min-height:32px;padding:6px 11px;font-size:12.5px}',
 '.dp-note{font-size:12.5px;line-height:1.5;margin:0;overflow-wrap:anywhere;color:var(--secondary)}.dp-note.warn{color:var(--wx-warn,#85540a)}.dp-note.bad{color:var(--danger)}',
 '#depotContent .tw-holder{max-height:var(--dp-height,46vh)}#depotContent .dp-cell{display:flex;gap:6px;align-items:center}.dp-cell button{min-height:24px;padding:2px 8px;font-size:12px}',
 '.dp-bar [aria-pressed=true]{background:var(--wx-hover);color:var(--wx-accent);border-color:var(--wx-accent)}#depotContent .tag.bad{color:var(--danger)}#depotContent h3{font-size:15px;margin:6px 0 0}#dpCard h2{overflow-wrap:anywhere}',
 '.dp-two{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(330px,100%),1fr));gap:12px 20px}.dp-two>div{min-width:0;display:grid;gap:6px;align-content:start}.dp-list{margin:0;padding:0;list-style:none;display:grid;gap:5px;font-size:13px;max-height:190px;overflow:auto}.dp-list li{overflow-wrap:anywhere}.dp-list button{min-height:24px;padding:1px 6px;font-size:13px}',
 '#dpContent>:not(summary){margin-top:8px}#dpContent summary{cursor:pointer;font-weight:600;font-size:13px}.dp-effects{margin:0;padding-left:18px;font-size:13px;line-height:1.55;display:grid;gap:3px}',
 '.dp-steps{display:flex;flex-wrap:wrap;gap:4px 8px;margin:0;padding:0;list-style:none}.dp-steps li{display:flex;align-items:center}.dp-steps button{min-height:32px;padding:5px 10px;font-size:13px}.dp-steps [aria-current=step]{background:var(--wx-hover);color:var(--wx-accent);font-weight:650}.dp-step{display:grid;gap:10px;justify-items:start}.dp-step[hidden]{display:none}',
 '.dp-ask{width:min(720px,calc(100vw - 20px));max-height:calc(100vh - 26px);overflow:auto}.dp-ask .dialog-content{padding:18px 22px;gap:12px}.dp-ask table{border-collapse:collapse;width:100%;font-size:13px}.dp-ask :is(th,td){text-align:left;padding:5px 8px;border-bottom:1px solid var(--line);overflow-wrap:anywhere}.dp-ask .actions{justify-content:flex-end}.dp-ask .dp-scroll{max-height:34vh;overflow:auto}'
 ].join('\n')));
 const tag=(level)=>el('span','tag '+(LEVELS[level]?.[1]||'blue'),LEVELS[level]?.[0]||'Non contrôlé');
 const table=(name,o)=>window.wxTableau.create({id:'dp.'+name,size:0,...o});
 // Une liste qui peut être longue porte la barre commune : filtres de colonne, colonnes, copie et CSV.
 const long=(name,o,count)=>{const grid=table(name,{filter:true,...o}),root=box('tw-list',grid.tools({count}),grid.root);return {root,grid}};
 const act=(min,make)=>({key:'act',title:'Action',act:true,filter:false,min,value:()=>'',cell:(r,td)=>{const n=box('dp-cell',...[make(r)].flat());n.onclick=e=>e.stopPropagation();td.append(n)}});

 // --- Lectures. Une réponse arrivée après un changement de session ou de fiche est ignorée.
 let session=0,snapshot=null,by=new Map(),pkgs=[],loaded=false,health=null,card=null,asked='';
 // `live` : la fiche demandée est encore celle qui est ouverte.
 function read(op,arg,note,wait,done,live=()=>true){
  const mine=session;
  tell(note,wait);
  const ok=send('Api',{op,...(arg===undefined?{}:{arg})},{direct:true,quiet:true,drop(){if(mine===session&&live())tell(note,'Lecture arrêtée.','warn')},reply(r,q){
   if(mine!==session)return;
   const data=r.data||{},error=clean(data.error||r.error);
   if(r.closed===true||data.closed===true){window.wxSource.expire(r);return tell(note,error||'Session interrompue.','bad')}
   if(!live())return;
   if(!r.ok||error)return tell(note,error||(q?.stopping?'Lecture arrêtée.':'Lecture impossible.'),q?.stopping?'warn':'bad');
   tell(note,clean(data.warning),data.warning?'warn':'',Date.now());done(data)
  }});
  if(!ok)tell(note,'La lecture n’a pas pu démarrer. Une autre opération est peut-être en cours.','warn')
 }
 function reveal(uuids,label){
  const hosts=uuids.map(u=>by.get(uid({uuid:u}))).filter(Boolean),lost=uuids.length-hosts.length;
  if(!hosts.length||window.wxPostes?.focus(hosts,label)!==true)return notice('Ces postes ne sont pas dans le relevé affiché. Actualisez le parc.','warn');
  if(lost)notice(plural(lost,'poste absent','postes absents')+' du relevé affiché : la liste est plus courte.','warn')
 }
 const link=(uuids,text,label)=>{const b=run(text,'',()=>reveal(uuids,label));b.title='Ouvrir dans Postes. Aucun poste n’est coché.';b.disabled=!uuids.length;if(!uuids.length)b.dataset.why='Aucun poste dans ce cas.';return b};

 // --- Confirmation commune : rien ne part tant qu’elle n’est pas validée.
 const ask=id('dpAsk',el('dialog','dp-ask'));ask.setAttribute('aria-labelledby','dpAskTitle');document.body.append(ask);
 let delay=null;
 ask.onclose=()=>{delay?.stop();delay=null;ask.replaceChildren()};
 function confirmer({title,nodes=[],label,icon='ok',css='gradient',plan=null,count=0,write=false},go){
  const cancel=run('Annuler','',()=>ask.close()),yes=id('dpAskGo',run(label,icon,()=>{
   if(!ask.open||yes.disabled)return;
   if(delay?.over())return delay.expire();
   ask.close();go()
  },css));
  if(write)yes.dataset.write='';
  if(plan)delay=window.wxMessages.limit(plan,text=>{ask.close();notice(text,'warn')});
  const extra=[];
  if(count){
   const n=id('dpAskCount',el('input')),field=el('label','field');n.inputMode='numeric';n.autocomplete='off';field.append(el('span','','Saisissez le nombre de postes pour confirmer'),n);
   yes.disabled=true;yes.dataset.why='Saisissez d’abord le nombre de postes.';n.oninput=()=>{yes.disabled=n.value.trim()!==String(count)};extra.push(field)
  }
  ask.replaceChildren(box('stack dialog-content',id('dpAskTitle',el('h2','',title)),...nodes,...extra,box('actions',...delay?[delay.node,delay.voice]:[],cancel,yes)));
  ask.showModal();cancel.focus()
 }

 // --- Suivre une version. Une seule à la fois, jusqu’à la fin de la session.
 let followed=null;
 const same=(a,b)=>!!a&&!!b&&fold(a.name)===fold(b.name)&&clean(a.version)===clean(b.version);
 function fill(p){for(const [key,value] of [['package',p?.name||''],['version',p?.version||'']]){const n=$('at-wapt-'+key);n.value=value;n.dispatchEvent(new Event('input'))}}
 function tab(name){show('Toolbox');$('at-'+name+'-tab').click()}
 function follow(p){
  if(!can('Toolbox'))return window.wxFeatures.deny();
  confirmer({title:'Suivre '+p.name+' '+p.version+' ?',label:'Suivre cette version',icon:'wave',nodes:[
   el('p','','Le suivi ouvre Boîte à outils → Suivi de déploiement avec cette version. Il lit WAPT à la demande. Aucun poste ne reçoit rien.'),
   ...followed?[el('p','dp-note warn','Il remplace le suivi de '+followed.name+' '+followed.version+'.')]:[]]},
   ()=>{followed={name:p.name,version:p.version};drawFollow();redraw();fill(followed);tab('suivi')})
 }
 function unfollow(){
  if(!followed)return;
  const old=followed;followed=null;
  if(same(old,{name:$('at-wapt-package').value,version:$('at-wapt-version').value}))fill(null);
  drawFollow();redraw();notice('Suivi arrêté pour '+old.name+' '+old.version+'.');
  if(page==='Depot'&&document.activeElement===document.body)(sheet.hidden?search:back).focus({preventScroll:true})
 }
 const followBtn=p=>same(followed,p)?run('Arrêter le suivi','stop',unfollow):run('Suivre cette version','wave',()=>follow(p));
 const following=id('dpFollowed',box('dp-bar'));
 function drawFollow(){
  following.hidden=!followed;
  following.replaceChildren(...followed?[el('strong','','Version suivie : '+followed.name+' '+followed.version),run('Voir le suivi','wave',()=>{fill(followed);tab('suivi')}),run('Arrêter le suivi','stop',unfollow)]:[])
 }

 // --- Catalogue et contrôle
 const search=id('dpSearch',el('input'));search.type='search';search.placeholder='Rechercher un paquet ou une version…';search.setAttribute('aria-label','Rechercher un paquet');
 const summary=el('small'),note=said('dpNote'),filters=id('dpFilters',box('dp-bar')),views=id('dpViews',box('dp-bar'));
 for(const [n,label] of [[filters,'État des paquets'],[views,'Listes du contrôle']]){n.setAttribute('role','group');n.setAttribute('aria-label',label)}
 const load=id('depotRefresh',run('Charger le dépôt','rotate',()=>window.wxSource.catalog(data=>{
  // Le catalogue léger remplace un contrôle plus ancien : ses états ne vaudraient plus.
  loaded=true;health=null;view='all';level='';pkgs=group(arr(data.packages));load.lastElementChild.textContent='Actualiser';tell(note,clean(data.warning),data.warning?'warn':'');redraw()
 }),''));
 const check=id('dpCheck',run('Contrôler le dépôt','shield',()=>{
  const uuids=arr(window.wxSource.current()?.hosts).map(h=>clean(h.uuid)).filter(Boolean);
  read('depot',uuids,note,'Contrôle du dépôt et des versions installées…',data=>{
   health=data;loaded=true;view='all';level='';load.lastElementChild.textContent='Actualiser';
   pkgs=arr(data.packages).map(p=>({name:p.name,versions:arr(p.versions),level:p.level,reasons:arr(p.versions[0]?.reasons)}));redraw()
  })
 }));
 function group(list){
  const names=new Map();
  for(const p of list){const k=fold(p.name);if(!names.has(k))names.set(k,{name:p.name,versions:[],level:'',reasons:[]});names.get(k).versions.push(p)}
  for(const p of names.values())p.versions.sort((a,b)=>order.compare(clean(b.version),clean(a.version)));
  return [...names.values()]
 }
 let view='all',level='';
 // Le compte suit ce que la liste montre, filtres de colonne compris.
 function tally(rows){summary.textContent=loaded?plural(rows.length,'paquet')+' · '+plural(rows.reduce((n,p)=>n+p.versions.length,0),'version'):'Catalogue à charger avec votre compte WAPT'}
 const causes=p=>[...p.reasons.map(r=>r.text),...arr(p.versions[0]?.conflicts).length?['Conflit déclaré avec '+p.versions[0].conflicts.join(', ')+'.']:[]].join(' ');
 const hostsOf=v=>v.hosts===null||v.hosts===undefined?null:v.hosts;
 const total=p=>p.versions.some(v=>hostsOf(v)===null)?null:p.versions.reduce((n,v,i,l)=>l.findIndex(w=>w.version===v.version)===i?n+v.hosts:n,0);
 const packages=long('packages',{id:'depot',label:'Paquets du dépôt',remember:true,sort:{key:'name',order:1},onView:tally,empty:()=>loaded?'Aucun paquet pour cette recherche.':'Chargez le dépôt pour voir ses paquets.',rowLabel:p=>p.name,open:p=>open(p.name),
  decorate:(p,tr)=>{tr.dataset.object=JSON.stringify({on:'package',name:p.name,version:clean(p.versions[0]?.version)})},columns:[
  {key:'name',title:'Paquet',value:p=>p.name,pinned:true},{key:'version',title:'Version la plus récente',value:p=>clean(p.versions[0]?.version)||'Inconnue'},{key:'count',title:'Versions',type:'number',value:p=>new Set(p.versions.map(v=>v.version)).size},
  {key:'maturity',title:'Maturité',value:p=>clean(p.versions[0]?.maturity)||'–'},
  {key:'level',title:'État',min:112,only:()=>!!health,value:p=>LEVELS[p.level]?.[0]||'',cell:(p,td)=>td.append(tag(p.level))},{key:'why',title:'Causes',only:()=>!!health,value:causes,cell:(p,td)=>{td.textContent=causes(p)||'–';td.title=causes(p)}},
  {key:'hosts',title:'Postes',type:'number',only:()=>!!health,value:total,text:p=>total(p)===null?'–':number(total(p))},
  act(74,p=>run('Fiche','',()=>open(p.name)))]},()=>''),grid=packages.grid;
 const lists={
  gone:['Absents du dépôt',()=>arr(health.gone),long('gone',{label:'Paquets installés, absents du dépôt',sort:{key:'hosts',order:-1},empty:()=>'Aucun paquet installé ne manque au dépôt.',open:p=>open(p.name),columns:[
   {key:'name',title:'Paquet',value:p=>p.name,pinned:true},{key:'hosts',title:'Postes',type:'number',value:p=>p.hosts},act(74,p=>run('Fiche','',()=>open(p.name)))]})],
  never:['Jamais installées',()=>pkgs.flatMap(p=>p.versions.filter(v=>v.hosts===0).map(v=>({name:p.name,version:v.version,maturity:v.maturity}))),long('never',{label:'Versions jamais installées',sort:{key:'name',order:1},empty:()=>'Chaque version du dépôt est vue sur au moins un poste.',open:p=>open(p.name),columns:[
   {key:'name',title:'Paquet',value:p=>p.name,pinned:true},{key:'version',title:'Version',value:p=>p.version||'Inconnue'},{key:'maturity',title:'Maturité',value:p=>p.maturity||'–'},act(74,p=>run('Fiche','',()=>open(p.name)))]})],
  signers:['Signataires',()=>arr(health.signers),long('signers',{label:'Signataires des paquets',sort:{key:'packages',order:-1},empty:()=>'Aucun signataire indiqué par le serveur.',columns:[
   {key:'signer',title:'Signataire',value:s=>s.signer||'Inconnu',pinned:true},{key:'approved',title:'État',value:s=>s.approved===true?'Approuvé':s.approved===false?'Non approuvé':'Non comparé'},
   {key:'packages',title:'Paquets',type:'number',value:s=>s.packages},{key:'fingerprint',title:'Empreinte entière',value:s=>s.fingerprint||'Non indiquée'}]})]
 };
 // Un groupe de boutons redessiné garde le clavier où il était.
 const refill=(n,nodes)=>{const i=[...n.children].indexOf(document.activeElement);n.replaceChildren(...nodes);if(i>=0)n.children[i]?.focus({preventScroll:true})};
 const press=(text,on,fn)=>{const b=run(text,'',fn);b.setAttribute('aria-pressed',String(on));return b};
 // typed : une autre recherche ou un autre état. La liste repart du haut, le reste garde sa place.
 function redraw(typed=false){
  const q=fold(search.value),match=p=>fold(p.name+' '+p.versions.map(v=>v.version).join(' ')).includes(q);
  const found=pkgs.filter(match),rows=level?found.filter(p=>p.level===level):found;
  filters.hidden=views.hidden=!health;packages.root.hidden=!loaded||view!=='all';
  if(health){
   refill(filters,[['','Tous'],...Object.entries(LEVELS).map(([k,[t]])=>[k,t])].map(([k,text])=>press(text+' · '+number(k?found.filter(p=>p.level===k).length:found.length),view==='all'&&level===k,()=>{level=k;view='all';redraw(true)})));
   // Sans les versions installées, ces deux listes seraient vides à tort.
   const read=pkgs.some(p=>p.versions.some(v=>hostsOf(v)!==null));
   refill(views,Object.entries(lists).map(([k,[text,get]])=>{const b=press(text+' · '+(k==='signers'||read?number(get().length):'–'),view===k,()=>{view=view===k?'all':k;redraw()});if(k!=='signers'&&!read){b.disabled=true;b.dataset.why='Les versions installées n’ont pas été lues.'}return b}))
  }
  const pose=(list,all,shown)=>{list.grid.setData(all,{view:shown,keep:true});if(typed)list.grid.setView(shown)};
  for(const [k,[,get,list]] of Object.entries(lists)){list.root.hidden=view!==k||!health;if(!list.root.hidden){const all=get();pose(list,all,all.filter(r=>fold(r.name||r.signer).includes(q)))}}
  if(packages.root.hidden)tally(rows);else pose(packages,pkgs,rows);
  if(card)drawCard()
 }
 search.oninput=()=>redraw(true);

 // --- Fiche d’un paquet
 const sheet=id('dpCard',box('card')),cardNote=said('dpCardNote'),body=box('stack');sheet.hidden=true;
 const main=box('stack',box('card tint',box('between',box('title-row',box('icon-box',icon('box')),el('h2','','Catalogue WAPT')),box('actions',check,load)),box('dp-bar',search,summary),filters,views,note,packages.root,...Object.values(lists).map(l=>l[2].root)));
 let aim=false,reading=0;
 function open(name,toBack=false){
  if(!can('Depot')||!can('packageCard'))return window.wxFeatures.deny();
  if(page!=='Depot')show('Depot');
  aim=toBack;asked=name;picked.clear();card=null;tell(backNote);main.hidden=true;sheet.hidden=false;body.replaceChildren();title.textContent=name;state.replaceChildren();empty();
  reread();back.focus()
 }
 function reread(){const name=asked,mine=++reading;read('packageCard',name,cardNote,'Lecture du dépôt et des postes…',data=>{card=data;drawCard();if(aim){aim=false;$('dpBackPart')?.scrollIntoView({block:'start'})}},()=>mine===reading)}
 function close(){reading++;asked='';card=null;picked.clear();sheet.hidden=true;main.hidden=false;redraw();search.focus()}
 const back=id('dpBack',run('Retour au dépôt','',close)),title=el('h2'),state=el('span');
 const again=id('dpCardRead',run('Actualiser','rotate',()=>reread())),uses=run('Installations','list',()=>launch('package',asked,true));
 sheet.append(box('between',box('title-row',back,title,state),box('actions',uses,again)),cardNote,body);
 const versionsGrid=table('versions',{label:'Versions du paquet',sort:{key:'rank',order:1},empty:()=>'Aucune version au dépôt.',columns:[
  {key:'version',title:'Version',value:v=>v.version||'Inconnue',pinned:true},{key:'rank',title:'Rang',type:'number',value:v=>v.rank},{key:'maturity',title:'Maturité',value:v=>v.maturity||'–'},{key:'architecture',title:'Architecture',value:v=>v.architecture||'Toutes'},
  {key:'hosts',title:'Postes',type:'number',value:v=>v.hosts,text:v=>v.hosts===null?'–':number(v.hosts)},{key:'level',title:'État',min:160,value:v=>v.gone?'Absente du dépôt':LEVELS[v.level]?.[0],cell:(v,td)=>{td.append(v.gone?el('span','tag warn','Absente du dépôt'):tag(v.level));td.title=arr(v.reasons).map(r=>r.text).join(' ')}},
  {key:'why',title:'Causes',max:170,value:v=>arr(v.reasons).map(r=>r.text).join(' ')||'–'},{key:'signer',title:'Signataire',max:150,value:v=>v.signer||'Inconnu'},
  act(250,v=>[link(arr(card?.rows).filter(r=>fold(r.version)===fold(v.version)).map(r=>r.uuid),'Postes',card.name+' '+(v.version||'version inconnue')),...v.gone||!v.version||!can('Toolbox')?[]:[followBtn({name:card.name,version:v.version})]])]});
 // Une liste coupée ne prouve pas l’absence : zéro y reste inconnu.
 const few=n=>n||card?.whole?n:null;
 const {root:sitesList,grid:sitesGrid}=long('sites',{label:'Postes par site',sort:{key:'late',order:-1},empty:()=>card?.whole?'Aucun poste n’a ce paquet.':'Les postes de ce paquet n’ont pas pu être lus.',columns:[
  {key:'site',title:'Site',value:s=>s.site,pinned:true},...['late','error','current','newer','unknown'].map(k=>({key:k,title:STATES[k],type:'number',value:s=>few(s[k].length),text:s=>few(s[k].length)===null?'–':number(s[k].length)})),{key:'all',title:'Total',type:'number',value:s=>s.all},
  act(170,s=>link(s.late,'Voir les retardataires',card.name+' en retard · '+s.site))]});
 const picked=new Set(),empty=()=>{for(const g of [versionsGrid,sitesGrid,backGrid])g.setData([])};
 const backGrid=table('back',{label:'Retour à la version d’avant',sort:{key:'name',order:1},empty:()=>'Aucune installation envoyée depuis ce PC.',rowLabel:r=>r.name,columns:[
  {key:'pick',title:'Choix',act:true,filter:false,min:52,value:()=>'',cell:(r,td)=>{const c=el('input');c.type='checkbox';c.checked=picked.has(r.uuid);c.setAttribute('aria-label','Choisir '+r.name);c.disabled=!['remove','install'].includes(r.step);if(c.disabled)c.dataset.why=r.why;c.onclick=e=>e.stopPropagation();c.onchange=()=>{picked[c.checked?'add':'delete'](r.uuid);drawBack()};td.append(c)}},
  {key:'name',title:'Poste',value:r=>r.name,pinned:true},{key:'before',title:'Avant l’envoi',value:r=>r.before===null?'Inconnu':r.before||'Absent'},{key:'now',title:'Maintenant',value:r=>r.now===null?'Inconnu':r.now||'Absent'},
  {key:'why',title:'Retour',value:r=>r.why,cell:(r,td)=>{td.textContent=r.why;td.title=r.why}},{key:'outcome',title:'Dernier pas relu',min:170,value:r=>OUTCOMES[r.outcome]?.[0]||'–',cell:(r,td)=>{const o=OUTCOMES[r.outcome];td.append(o?el('span','tag '+o[1],o[0]):'–')}}]});
 const removeBtn=id('dpBackRemove',run('Préparer la désinstallation…','trash',()=>prepare('remove'))),installBtn=id('dpBackInstall',run('Préparer la réinstallation…','box',()=>prepare('install'))),issueBtn=id('dpBackRead',run('Relire l’issue','rotate',()=>{
  // Le reçu de l’envoi se lève d’abord : sans cela, le pas suivant resterait refusé.
  const again=()=>{tell(backNote);reread()};
  if(window.wxSends&&can('sendReceipts'))window.wxSends.read(again);else again()
 }));
 const backNote=said('dpBackNote');
 for(const b of [removeBtn,installBtn])b.dataset.write='';
 const chosen=step=>arr(card?.back).filter(r=>r.step===step&&picked.has(r.uuid));
 function drawBack(){
  for(const [b,step] of [[removeBtn,'remove'],[installBtn,'install']]){
   const n=chosen(step).length;b.disabled=!n||n>MOST;
   if(b.disabled)b.dataset.why=n?'Vingt postes au plus par préparation.':'Cochez un poste qui attend ce pas.';else delete b.dataset.why
  }
 }
 function prepare(step){
  const uuids=chosen(step).map(r=>clean(by.get(uid(r))?.uuid)||r.uuid),mine=session,name=card.name,here=()=>mine===session&&card?.name===name,told=(text,tone)=>here()?tell(backNote,text,tone):notice(name+' : '+text,tone);
  if(!uuids.length)return;
  tell(backNote,'Chaque poste est relu avant l’aperçu…');
  window.wxAdmin.call('Deploy',{operation:step,package:name,uuids,rollback:true},plan=>{
   if(!here())return;
   // Refus sans plan : un envoi précédent attend sa relecture.
   if(!plan.token)return tell(backNote,clean(plan.message)||'Aucun retour préparé.','warn');
   tell(backNote);
   const lines=el('table'),head=el('tr');lines.setAttribute('aria-label','Postes concernés');head.append(...['Poste','Maintenant','Après ce pas','Version d’avant'].map(t=>{const c=el('th','',t);c.scope='col';return c}));
   lines.append(head,...arr(plan.lines).map(l=>{const r=el('tr');r.append(...[l.name,l.now||'Absent',step==='remove'?'Désinstallé'+(l.again?', peut revenir seul':''):l.before,l.before||'Absent'].map(t=>el('td','',t)));return r}));
   // Ce que Rust ajoute pour un poste, par exemple une version d’une autre maturité encore au dépôt.
   const notes=[...new Set(arr(plan.lines).map(l=>clean(l.why)).filter(Boolean))].map(t=>el('p','dp-note',t));
   confirmer({title:step==='remove'?'Désinstaller '+name+' ?':'Réinstaller '+name+' ?',nodes:[box('dp-scroll',lines),...notes,...window.wxMessages.facts(plan)],label:'Confirmer l’envoi',icon:'play',css:'danger',plan,count:plan.count,write:true},()=>{
    if(mine!==session)return;
    tell(backNote,'Envoi en cours…');
    window.wxAdmin.call('DeployConfirm',{token:plan.token,answer:plan.question},data=>{
     picked.clear();told(clean(data.message)+' Attendez la fin des tâches, puis relisez l’issue.','warn');window.dispatchEvent(new CustomEvent('wxSent',{detail:data}));if(here())reread()
    },(text,effect)=>{told(window.wxMessages.verdict(text,effect,'Relisez l’issue avant toute nouvelle demande.'),'warn');window.dispatchEvent(new CustomEvent('wxSent',{detail:null}))})
   })
  },text=>{if(here())tell(backNote,text,'bad')})
 }
 const names=(list,empty,extra)=>{const n=el('ul','dp-list');n.append(...list.length?list.map(d=>{const li=el('li'),b=run(d.name,'',()=>open(d.name),'link');li.append(b,' ',extra(d));return li}):[el('li','',empty)]);return n};
 const effects=(heading,list)=>{const u=el('ul','dp-effects');u.append(...list.map(t=>el('li','',t)));return box('',el('h3','',heading),u)};
 const NEEDS={ready:'',missing:'absent du dépôt',older:'aucune version ne convient',check:'à vérifier'};
 function drawCard(){
  const c=card;title.textContent=c.name;state.replaceChildren(c.known?tag(c.level):el('span','tag bad','Absent du dépôt'));
  const rows=arr(c.rows),counts=id('dpCounts',box('dp-bar'));
  counts.append(...Object.keys(STATES).map(k=>{const l=rows.filter(r=>r.state===k).map(r=>r.uuid);return link(l,STATES[k]+' · '+(l.length||c.whole?number(l.length):'–'),c.name+' · '+STATES[k])}));
  const sites=new Map();
  for(const r of rows){
   const h=by.get(uid(r)),site=clean(h?.site)||'Site inconnu';
   if(!sites.has(site))sites.set(site,{site,all:0,late:[],error:[],current:[],newer:[],unknown:[]});
   const s=sites.get(site);s.all++;s[r.state]?.push(r.uuid)
  }
  const list=[...arr(c.versions).map((v,i)=>({...v,rank:i+1})),...arr(c.stray).map((v,i)=>({...v,gone:true,rank:arr(c.versions).length+i+1}))];
  const reference=c.newest?'Version de référence : '+c.newest+'.'+(c.other?' Une version '+c.other.maturity+' existe aussi : '+c.other.version+'.':''):'Aucune version au dépôt.';
  const refused=arr(c.versions[0]?.conflicts);
  const nodes=[el('p','dp-note',reference+(c.whole?'':' La liste des postes est incomplète : chaque nombre est un minimum, un nombre absent reste inconnu.')),counts,el('h3','','Versions'),versionsGrid.root,el('h3','','Postes par site'),sitesList,
   box('dp-two',box('',el('h3','','Dépend de'),names(arr(c.depends),'Aucune dépendance déclarée.',d=>d.needs+(NEEDS[d.state]?' · '+NEEDS[d.state]:''))),box('',el('h3','','Demandé par'),names(arr(c.dependents),'Aucun paquet du dépôt.',d=>'demande '+d.needs)),
    box('',el('h3','','Conflits déclarés'),(()=>{const n=el('ul','dp-list');n.append(...(refused.length?refused:['Aucun conflit déclaré.']).map(t=>el('li','',t)));return n})()),
    effects('Effet d’une nouvelle version',arr(c.update).length?c.update:['Inconnu : aucune version de référence.']),effects('Effet d’un retrait',arr(c.removal)))];
  if(can('rollback'))nodes.push(id('dpBackPart',box('stack',el('h3','','Revenir à la version d’avant'),
   el('p','dp-note','WAPT ne sait pas descendre de version : il installe toujours la plus récente. Retirez donc d’abord la version récente du dépôt. Le retour se fait ensuite en deux pas, désinstaller puis réinstaller. Rien ne s’enchaîne tout seul.'),
   ...c.backIssue?[el('p','dp-note bad',c.backIssue)]:arr(c.back).length?[backGrid.root,box('dp-bar',removeBtn,installBtn,issueBtn)]:[el('p','dp-note','Aucune installation de ce paquet envoyée depuis ce PC ces trente derniers jours.')],backNote)));
  const held=body.contains(document.activeElement)?document.activeElement:null;
  body.replaceChildren(...nodes);
  for(const [g,l] of [[versionsGrid,list],[sitesGrid,[...sites.values()]],[backGrid,arr(c.back)]])g.setData(l,{keep:true});
  drawBack();
  if(held)(held.isConnected&&!held.disabled?held:back).focus({preventScroll:true})
 }

 // --- Atelier : une seule étape active, les autres restent accessibles.
 const archive=id('dpArchive',box('stack')),steps=el('ol','dp-steps'),panels=box('');steps.setAttribute('aria-label','Étapes de l’atelier');
 let step='source',seen=null;
 const job=(key,label,im,action,next)=>{const b=run(label,im,()=>send(action,{},{direct:true,reply(r){
  const data=r.data||{};
  if(!r.ok)return notice(r.error||'Opération interrompue.','warn');
  notice(data.message||'Opération terminée.');next(data)
 }}),'gradient');b.dataset.packageAction=key;return b};
 const STEPS=[
  ['source','Choisir la source','Partez d’un dossier de sources ou d’une archive .wapt. Une archive est lue sans être lancée, puis comparée à la version publiée.',()=>box('actions',run('Un dossier de sources','folder',()=>go('build')),job('inspect','Une archive .wapt…','scan','Inspect',data=>{seen=data;drawArchive();go(data.signed?'publish':'sign')}))],
  ['build','Construire','WAPT construit et signe le dossier choisi. Il demande les secrets nécessaires dans sa propre fenêtre.',()=>job('build','Construire et signer…','box','BuildWapt',()=>{seen=null;drawArchive();go('publish')})],
  ['sign','Signer','Pour une archive déjà construite. Après « Construire et signer », cette étape est faite.',()=>job('sign','Signer une archive…','shield','SignWapt',()=>go('publish'))],
  ['publish','Publier','La version de l’archive choisie est comparée au dépôt dans la confirmation Windows. Vérifiez-y aussi l’adresse du dépôt, qui peut différer du serveur consulté ici.',()=>job('upload','Publier une archive…','upload','UploadWapt',()=>{seen=null;drawArchive();go('source')})]];
 for(const [key,name,text,make] of STEPS){
  const li=el('li'),b=run(name,'',()=>turn(key),'link');b.dataset.step=key;li.append(b);steps.append(li);
  const p=box('dp-step',el('p','',text),make());p.dataset.panel=key;panels.append(p)
 }
 function turn(key){
  step=key;
  STEPS.forEach(([k,name],i)=>{const b=steps.querySelector('[data-step='+k+']');b.replaceChildren(el('span','',(i+1)+'. '+name));if(k===key)b.setAttribute('aria-current','step');else b.removeAttribute('aria-current')});
  for(const p of panels.children)p.hidden=p.dataset.panel!==key
 }
 // Le panneau quitté emporte son bouton : le clavier passe à l’étape ouverte.
 const go=key=>{turn(key);queueMicrotask(()=>steps.querySelector('[aria-current]')?.focus({preventScroll:true}))};
 // Le contenu lu dans l’archive reste ici jusqu’à la suivante, avec sa copie et son fichier texte.
 const content=id('dpContent',el('details')),inside=el('pre','panel-log');inside.tabIndex=0;inside.setAttribute('aria-label','Contenu du paquet');
 const hand=(text,im,action,done)=>run(text,im,()=>send(action,{text:inside.textContent},{direct:true,reply:r=>notice(r.ok?done:r.error||'Opération interrompue.',r.ok?'ok':'warn')}));
 content.append(el('summary','','Contenu du paquet'),inside,box('dp-bar',hand('Copier le contenu','copy','Copy','Contenu copié.'),hand('Enregistrer…','download','SaveList','Contenu enregistré.')));
 const COMPARED={first:['Première version','ok'],newer:['Supérieure','ok'],same:['Égale','warn'],older:['Inférieure','bad'],unknown:['Non comparable','warn'],unread:['Non comparée','warn']};
 function drawArchive(open=false){
  archive.hidden=!seen;if(!seen)return archive.replaceChildren();
  inside.textContent=clean(seen.text);content.open=open;
  const [text,tone]=COMPARED[seen.compare?.state]||COMPARED.unread;
  archive.replaceChildren(box('dp-bar',el('strong','',(seen.package||'Paquet inconnu')+' '+(seen.version||'version inconnue')),el('span','tag '+tone,text),el('span','tag '+(seen.signed?'ok':'warn'),seen.signed?'Signature présente':'Signature absente')),el('p','dp-note',clean(seen.compare?.text)),...inside.textContent?[content]:[])
 }
 // Examiner ne change pas d’étape : l’archive est lue, comparée et montrée, rien de plus.
 const examine=job('examine','Examiner un fichier .wapt…','scan','Inspect',data=>{
  seen=data;drawArchive(true);notice('Archive lue. Rien n’est installé ni publié.');
  archive.scrollIntoView({block:'nearest'})
 });
 examine.className='outline';
 const author=id('dpAuthor',box('card',box('between',box('title-row',box('icon-box',icon('shield')),el('h2','','Atelier de paquets')),examine),steps,archive,panels));
 turn('source');drawArchive();

 main.append(following,author);root.append(main,sheet);
 const launch=(...a)=>window.wxRequete.launch(...a);
 // La recherche rapide mène au bouton. Le choix du fichier reste un geste.
 const WORDS='examiner inspecter lire contenu fichier archive paquet .wapt signature atelier';
 const tools=terms=>can('Depot')&&terms.every(t=>WORDS.includes(t))?[{title:'Examiner un fichier .wapt',small:'Dépôt privé',image:'scan',run(){show('Depot');author.scrollIntoView({block:'start'});examine.focus({preventScroll:true})}}]:[];
 window.wxDepot=Object.freeze({views:tools,launch,follow,unfollow,open,packages:()=>loaded?pkgs.flatMap(p=>p.versions.map(v=>({name:p.name,version:v.version}))):null,followed:p=>same(followed,p)});
 function reset(){
  session++;if(ask.open)ask.close();followed=health=card=seen=null;asked='';pkgs=[];loaded=false;view='all';level='';search.value='';picked.clear();
  sheet.hidden=true;main.hidden=false;load.lastElementChild.textContent='Charger le dépôt';tell(note);tell(cardNote);tell(backNote);turn('source');drawArchive();drawFollow();redraw();
  empty();body.replaceChildren();title.textContent='';for(const l of [packages,...Object.values(lists).map(l=>l[2])])l.grid.setData([])
 }
 window.addEventListener('wxData',e=>{
  snapshot=e.detail;by=new Map();const {reasons}=snapshot?.hosts?window.wxUuid.audit(snapshot):{reasons:new Map()};
  for(const h of arr(snapshot?.hosts))if(!reasons.has(h))by.set(uid(h),h);
  if(card)drawCard()
 });
 for(const name of ['wxClear','wxLogout'])window.addEventListener(name,reset);
 window.addEventListener('wxFeaturesChanged',()=>{if(!sheet.hidden&&!can('packageCard'))close();else if(card)drawCard()});
 tell(note);tell(cardNote);tell(backNote);drawFollow();redraw()
})();
