;(()=>{
 'use strict';
 // Erreurs de paquets de tout le parc, vérifications après un échec et texte de diagnostic.
 // Rien ici n’envoie d’action : on lit, on ouvre une vue, on note une solution sur ce PC.
 const E=window.wxErreurs,{number,plural,dateNode,readNode,instant,sentence}=window.wxFormat,root=$('Operations');
 const clean=v=>String(v??'').trim(),low=v=>clean(v).toLowerCase(),arr=v=>Array.isArray(v)?v:[],fold=v=>clean(v).normalize('NFD').replace(/\p{M}/gu,'').toLowerCase();
 const can=key=>window.wxFeatures?.can(key)!==false,key=h=>window.wxUuid.key(h);
 const id=(name,n)=>{n.id='ec'+name;return n},box=(css,...nodes)=>{const n=el('div',css);n.append(...nodes);return n};
 const run=(text,im,fn,css='outline')=>{const b=button(text,im,css,()=>{if(!locked())fn()});b.type='button';return b};
 const time=v=>typeof v==='number'?v:instant(v)?.time??null;
 document.head.append(el('style','',[
 '#ecPane,#ecDetail{display:flex;flex-direction:column;gap:11px;min-width:0}#ecPane[hidden],#ecDetail[hidden]{display:none}#ecTabs{margin-bottom:12px}#ecDetail{border-top:1px solid var(--line);padding-top:13px}',
 '.ec-bar{display:flex;flex-wrap:wrap;gap:8px;align-items:center}.ec-bar input[type=search]{flex:1 1 200px;min-width:0;width:auto}.ec-bar button,.ec-steps button{min-height:30px;padding:5px 11px;font-size:12.5px}',
 '#ecPane h3,#ecPane h4{margin:0;overflow-wrap:anywhere}#ecPane h3{font-size:16px}#ecPane h4{font-size:13.5px}#ecPane .tw-holder{max-height:min(46vh,430px)}#ecPane td button{min-height:24px;padding:2px 8px;font-size:12px}',
 '.ec-note{font-size:13px;line-height:1.5;margin:0;overflow-wrap:anywhere}.ec-note:empty{display:none}.ec-note.warn{color:var(--wx-warn,#85540a)}.ec-note.bad{color:var(--danger)}',
 '.ec-steps{margin:0;padding-left:20px;display:grid;gap:7px;font-size:13px;line-height:1.5}.ec-steps button{margin-left:8px;min-height:25px;padding:2px 9px;font-size:12px}.ec-verify{margin-top:6px;white-space:normal}.ec-verify summary{cursor:pointer;font-size:12.5px;font-weight:600;padding:3px 0}',
 '.ec-raw{margin:0;padding:10px 12px;background:var(--wx-soft);border-radius:8px;color:var(--ink);font:13px/1.6 Consolas,monospace;white-space:pre-wrap;overflow-wrap:anywhere;user-select:text;max-height:34vh;overflow:auto}#ecSolution{min-height:74px;width:100%}',
 '#ecDigest{width:min(620px,calc(100vw - 20px));max-height:calc(100vh - 26px);overflow:auto}#ecDigest .dialog-content{padding:18px 22px;gap:12px}#ecDigest h2{margin:0;font-size:20px}#ecDigest .actions{margin-left:auto}'
 ].join('\n')));

 // --- Que vérifier. Chaque ligne ouvre une vue, avec ce poste déjà choisi. Aucun nouvel essai ne part.
 const POSTE=new Set(['Inventaire','Journaux','Cache','Reboot','Ping']);
 // `leave` : quitter d’abord l’écran qui montre l’aide, avec son accord. `queue` : la file y est déjà.
 function visit(view,{host,pkg='',leave,queue}={}){
  if(view==='tracking'&&queue)return queue();
  const go=leave||(run=>run());
  go(()=>{
   if(view==='tracking')return window.wxTracking.open([{uuid:host.uuid,name:host.name,package:pkg}]);
   if(view==='Postes'&&host)return window.wxPostes?.focus([host],clean(host.name)||'Poste à vérifier');
   if(!POSTE.has(view)||window.wxSource.selectTarget(host))show(view)
  })
 }
 function steps(list,about={}){
  const ol=el('ol','ec-steps');
  for(const {text,go} of list){
   const li=el('li','',text),lone=['tracking',...POSTE].includes(go?.view);
   if(go&&can(go.view)&&!(lone&&!about.host))li.append(' ',run(go.label,'',()=>visit(go.view,about),'link'));
   ol.append(li)
  }
  return ol
 }
 function verify(list,about){
  if(!can('failureHelp'))return '';
  const d=el('details','ec-verify');d.append(el('summary','','Que vérifier'),steps(list,about));return d
 }

 // --- Diagnostic à copier. Le presse-papiers ne change qu’après lecture de l’aperçu.
 const dialog=id('Digest',el('dialog')),preview=id('DigestText',el('pre','ec-raw')),named={};let about=null;
 dialog.setAttribute('aria-labelledby','ecDigestTitle');preview.tabIndex=0;preview.setAttribute('aria-label','Texte qui sera copié');
 const checks=box('actions');
 for(const [k,text] of [['uuid','Ajouter l’identifiant du poste'],['ip','Ajouter l’adresse IP']]){
  const input=id('Digest-'+k,el('input')),label=el('label','check');input.type='checkbox';input.onchange=compose;named[k]=input;label.append(input,el('span','',text));checks.append(label)
 }
 const copy=id('DigestCopy',run('Copier ce texte','copy',()=>send('Copy',{text:preview.textContent.replace(/\n/g,'\r\n')},{direct:true,reply(r){notice(r.ok?'Diagnostic copié.':clean(r.error),r.ok?'ok':'error');if(r.ok&&dialog.open)dialog.close()}}),'gradient'));
 dialog.append(box('dialog-content stack',id('DigestTitle',el('h2','','Diagnostic à copier')),el('p','ec-note','Relisez ce texte. Rien n’est copié avant votre clic. Les lignes non reconnues du journal n’y figurent pas.'),checks,preview,
  box('actions',run('Fermer','',()=>dialog.close(),'link'),copy)));
 document.body.append(dialog);dialog.onclose=()=>{about=null;preview.textContent=''};
 function compose(){if(about)preview.textContent=E.digest({...about,options:{uuid:named.uuid.checked,ip:named.ip.checked}})}
 function digest(host,row,lines){
  if(!can('failureHelp'))return window.wxFeatures.deny();
  about={host,row,lines};named.uuid.checked=named.ip.checked=false;
  named.ip.disabled=!!window.wxPostes?.masked?.();named.ip.parentElement.title=named.ip.disabled?'Les adresses sont masquées dans Postes.':'';
  compose();dialog.showModal();copy.focus({preventScroll:true})
 }

 // --- Après un envoi sans confirmation : la file du poste, lue une fois, dit s’il a reçu la demande.
 const KINDS={install:'installation',remove:'désinstallation',audit:'audit',update:'actualisation du catalogue',upgrade:'mise à niveau'};
 const zoned=v=>/(?:z|[+-]\d\d:?\d\d)$/i.test(clean(v))?Date.parse(clean(v)):NaN;
 function received(uuid,{op,package:name,since},done){
  if(!can('tracking')||!KINDS[op]||!window.wxSource.tasks(uuid,data=>{
   const all=data.uuid===uuid?[data.running,...['pending','done','errors'].flatMap(k=>arr(data[k]))].filter(Boolean):[];
   // Une heure sans fuseau, ou antérieure à l’envoi, ne prouve rien.
   done(all.find(t=>low(t.kind)===KINDS[op]&&low(t.package)===low(name)&&zoned(t.created)>=since)||null)
  }))done(null)
 }
 window.wxEchecs={verify,steps,digest,received,views:()=>[],open(){}};
 if(!root)return;

 // --- Onglet « Erreurs » du suivi des opérations.
 const LOT=20,WIDE=150,MOST=500,studio=root.querySelector('[data-studio]');
 let snapshot=null,by=new Map(),unsafe=0,going=null,seen=null,session=0,book=null,picked='',tab='journal';
 const tabs=id('Tabs',box('segment')),pane=id('Pane',box('card')),notes={};
 const said=name=>{const n=notes[name]=id(name,el('p','ec-note'));n.setAttribute('role','status');return n};
 function tell(name,parts,tone=''){sentence(notes[name],...[].concat(parts).filter(Boolean));notes[name].className='ec-note'+(tone?' '+tone:'')}
 const halted=()=>Object.assign(Error('Lecture arrêtée.'),{halted:true});
 function ask(op,arg){
  return new Promise((resolve,reject)=>{
   const mine=session,job=going;if(job?.stop)return reject(halted());
   const context={direct:true,quiet:true,own:true,drop(){reject(halted())},reply(r,asked){
    const data=r.data||{},error=clean(data.error||r.error);
    if(mine!==session)return reject(halted());
    if(r.closed===true||data.closed===true){window.wxSource.expire(r);return reject(Error(error||'Session interrompue. Reconnectez-vous.'))}
    if(asked?.stopping||job?.stop)return reject(halted());
    if(r.ok&&!error)resolve(data);else reject(Error(error||'Lecture impossible.'))
   }};
   if(job)job.context=context;
   if(!send('Api',{op,arg},context))reject(Error('La lecture n’a pas pu démarrer. Une autre opération est peut-être en cours.'))
  })
 }
 const go=id('Read',run('Lire les erreurs du parc','scan',()=>work(fleet),'gradient')),rest=id('Rest',run('Lire les causes restantes','rotate',()=>work(causes),'soft'));
 const halt=id('Stop',run('Arrêter','stop',()=>{if(!going)return;going.stop=true;if(going.context?.rid)window.wxReads.stop(going.context.rid);busy()}));halt.hidden=true;
 const find=id('Find',el('input'));find.type='search';find.placeholder='Paquet, cause ou poste…';find.setAttribute('aria-label','Filtrer les erreurs');find.oninput=()=>draw();
 const lines=r=>r.rows.map(x=>by.get(x.uuid)).filter(Boolean),lone=r=>[...new Set(lines(r))];
 const solution=r=>book?.rows.find(s=>low(s.package)===low(r.package)&&s.cause===r.cause);
 const act=(min,make)=>({key:'act',title:'Action',act:true,filter:false,min,value:()=>'',cell:(r,td)=>td.append(make(r))});
 const day=(name,title)=>({key:name,title,type:'number',value:r=>r[name],text:r=>window.wxFormat.date(r[name],{relative:false})||'–',cell:(r,td)=>td.append(r[name]===null?'–':dateNode(r[name],{relative:false}))});
 const grid=window.wxTableau.create({id:'ec.groups',size:0,filter:true,label:'Erreurs par paquet et par cause',sort:{key:'hosts',order:-1},rowLabel:r=>r.package+' · '+r.title,open:r=>pick(r),
  empty:()=>find.value?'Aucune erreur ne correspond au filtre.':'Aucun paquet en erreur dans les postes lus.',columns:[
  {key:'package',title:'Paquet',pinned:true,value:r=>r.package},{key:'cause',title:'Cause probable',value:r=>r.title+(r.certain||['unread','unknown'].includes(r.cause)?'':' (à confirmer)')},
  {key:'hosts',title:'Postes',type:'number',value:r=>r.hosts},day('first','Première erreur'),day('last','Dernière erreur'),{key:'solution',title:'Solution notée',value:r=>solution(r)?.text||'–'},act(74,r=>run('Détail','',()=>pick(r)))]});
 const hostsGrid=window.wxTableau.create({id:'ec.hosts',size:0,filter:true,label:'Postes concernés',sort:{key:'host',order:1},rowLabel:r=>r.host,empty:()=>'Aucun poste.',columns:[
  {key:'host',title:'Poste',pinned:true,value:r=>r.host},{key:'version',title:'Version',value:r=>r.version||'–'},day('date','Date'),{key:'audit',title:'Audit',value:r=>r.audit?window.wxFormat.word(r.audit,'audit'):'–'},
  act(210,r=>{const host=by.get(r.uuid)?.host,b=run('Vérifier la file','logs',()=>window.wxTracking.open([{uuid:host.uuid,name:host.name,package:r.package}])),d=run('Diagnostic…','copy',()=>digest(host,r,r.line?[r.line]:[]),'link');
   b.disabled=!host||!can('tracking');if(b.disabled)b.dataset.why=host?'Le suivi des files est désactivé dans les réglages.':'Ce poste n’est plus dans le relevé.';d.hidden=!host||!can('failureHelp');return box('ec-bar',b,d)})]});
 const table=box('stack',box('ec-bar',find),grid.tools(),grid.root),hostsBar=hostsGrid.tools(),detail=id('Detail',box(''));
 detail.setAttribute('role','region');detail.setAttribute('aria-label','Détail de l’erreur');
 const absent=box('',window.wxVide.absent('Chargez le parc pour réunir les paquets en erreur.',window.wxVide.load(),window.wxVide.demo())),desk=box('stack',box('ec-bar',go,rest,halt),said('Note'),said('Limits'),table,detail);
 pane.append(el('h3','','Erreurs de paquets dans le parc'),el('p','ec-note','Réunit les échecs par paquet et par cause probable. Ces lectures passent par le serveur WAPT et ne changent rien sur les postes.'),absent,desk);
 studio.before(tabs,pane);tabs.setAttribute('role','group');tabs.setAttribute('aria-label','Suivi des opérations');
 for(const [name,title] of [['journal','Opérations'],['errors','Erreurs']]){const b=run(title,'',()=>turn(name),'');b.dataset.view=name;tabs.append(b)}
 function busy(){
  const left=waiting().length;
  for(const b of [go,rest]){b.disabled=!!going;if(going)b.dataset.why='Une lecture est en cours.';else delete b.dataset.why}
  halt.hidden=!going;halt.disabled=going?.stop===true;rest.hidden=!seen||!left||!!going;rest.lastElementChild.textContent='Lire les causes restantes · '+plural(left,'poste')
 }
 // Un poste dont le journal n’a pas répondu reste à relire. Rien ne le relit sans un clic.
 const waiting=()=>seen?[...new Set(seen.rows.filter(r=>r.read===false&&(!seen.tried.has(r.uuid)||seen.failed.has(r.uuid))).map(r=>r.uuid))]:[];
 async function work(fn){
  if(going||!snapshot)return;
  const job=going={stop:false,context:null};busy();let why=null;
  try{await fn()}catch(e){why=e}
  if(going!==job)return;
  going=null;busy();draw();report(why)
 }
 async function fleet(){
  const all=[...by.values()],next={at:Date.now(),rows:[],stray:0,silent:0,settled:0,cut:false,source:'server',asked:all.length,done:0,partial:0,tried:new Set(),failed:new Set()};
  for(let i=0;i<all.length;i+=WIDE){
   const part=all.slice(i,i+WIDE);tell('Note','Lecture des paquets en erreur · '+number(i)+' sur '+plural(all.length,'poste')+'…');
   let d;
   // Un échec en route garde ce qui est déjà lu, et le compte des postes non lus le dit.
   try{d=await ask('fleetErrors',{uuids:part.map(h=>h.host.uuid)})}catch(e){if(i&&next.done)show1(next);throw e}
   for(const g of arr(d.rows))for(const u of arr(g.uuids))if(by.has(u))next.rows.push({uuid:u,host:by.get(u).name,package:clean(g.package),version:clean(g.version),date:null,read:false,cause:null,line:'',status:'ERROR',audit:''});
   next.stray+=Number(d.stray)||0;next.silent+=Number(d.silent)||0;next.cut||=d.truncated===true;if(d.source!=='server')next.source='agent';next.done+=part.length
  }
  show1(next);await causes()
 }
 function show1(next){seen=next;picked='';draw()}
 async function causes(){
  const all=waiting(),list=all.slice(0,MOST);
  for(let i=0;i<list.length;i+=LOT){
   const part=list.slice(i,i+LOT);tell('Note','Lecture des causes · '+number(i)+' sur '+plural(list.length,'poste')+'…');
   const d=await ask('fleetCauses',{uuids:part.map(u=>by.get(u)?.host.uuid||u)}),missed=new Set(arr(d.failed)),partial=new Set(arr(d.partial)),got=new Map();
   for(const r of arr(d.rows)){if(!got.has(r.uuid))got.set(r.uuid,[]);got.get(r.uuid).push(r)}
   for(const u of part){
    seen.tried.add(u);seen.failed.delete(u);if(missed.has(u)){seen.failed.add(u);continue}
    const now=(got.get(u)||[]).map(r=>({uuid:u,host:by.get(u)?.name||'–',package:clean(r.package),version:clean(r.version),date:time(r.date),read:true,cause:r.cause,line:clean(r.line),status:'ERROR',audit:clean(r.audit)}));
    const names=new Set(now.map(r=>low(r.package))),gone=seen.rows.filter(r=>r.uuid===u&&!names.has(low(r.package)));
    // Le journal du poste ne montre plus cet échec : il est compté, pas affiché comme une erreur actuelle.
    const kept=partial.has(u)?gone:[];seen.settled+=gone.length-kept.length;if(partial.has(u))seen.partial++;
    seen.rows=seen.rows.filter(r=>r.uuid!==u).concat(now,kept)
   }
   draw()
  }
 }
 function report(why){
  if(!seen){tell('Note',why?why.message:'',why?.halted?'warn':'bad');return}
  const n=new Set(seen.rows.map(r=>r.uuid)).size,left=seen.asked-seen.done;
  tell('Note',[why?.message,plural(n,'poste')+' avec au moins un paquet en erreur, sur '+plural(seen.done,'poste lu','postes lus'),readNode(seen.at)],why?why.halted?'warn':'bad':'');
  tell('Limits',[left>0&&plural(left,'poste non lu','postes non lus')+' : leur état reste inconnu',unsafe&&plural(unsafe,'fiche')+' à l’identité douteuse, non '+(unsafe>1?'lues':'lue'),
   seen.source==='agent'&&'Ce serveur ne donne pas les erreurs par paquet. La liste vient du dernier relevé de chaque agent',seen.silent&&plural(seen.silent,'poste')+' sans relevé d’erreurs : état inconnu',
   seen.cut&&'Réponse du serveur coupée : des erreurs peuvent manquer',seen.stray&&plural(seen.stray,'ligne écartée','lignes écartées')+' : poste ou paquet non reconnu',
   seen.failed.size&&'Journal non lu pour '+plural(seen.failed.size,'poste'),seen.partial&&'Journal incomplet pour '+plural(seen.partial,'poste'),seen.settled&&plural(seen.settled,'échec')+' absent'+(seen.settled>1?'s':'')+' du journal relu, non '+(seen.settled>1?'comptés':'compté'),
   book?.error&&'Solutions non lues : '+book.error],'warn')
 }
 const groups=()=>seen?E.group(seen.rows):[],ref=r=>low(r.package)+'\n'+r.cause;
 function draw(){
  const words=fold(find.value).split(/\s+/).filter(Boolean),all=groups();
  table.hidden=!seen;
  // Chaque lot de causes redessine la liste : filtres, tri et place restent.
  grid.setData(all,{view:all.filter(r=>{const hay=fold([r.package,r.title,...r.rows.map(x=>x.host)].join(' '));return words.every(w=>hay.includes(w))}),keep:!!seen,twin:old=>all.find(r=>ref(r)===ref(old))});
  busy();drawDetail(all.find(r=>ref(r)===picked))
 }
 function pick(r){picked=ref(r);draw();detail.scrollIntoView({block:'nearest'});detail.querySelector('button')?.focus({preventScroll:true})}
 function drawDetail(r){
  detail.hidden=!r;if(!r){detail.replaceChildren();return}
  const typed=detail.dataset.ref===picked&&$('ecSolution'),draft=typed&&typed.value!==typed.defaultValue?typed.value:null,noted=solution(r),hosts=lone(r);
  const area=id('Solution',el('textarea')),label=el('label','field'),say=id('SolutionNote',el('small','',noted?'Notée le '+window.wxFormat.date(noted.updated,{relative:false})+'. Gardée sur ce PC pour votre compte WAPT.':'Gardée sur ce PC pour votre compte WAPT. N’y écrivez ni nom de personne ni mot de passe.'));
  area.maxLength=1000;area.defaultValue=noted?.text||'';area.value=draft??area.defaultValue;area.placeholder='Ce qui a réglé ce problème…';label.append(el('span','','Votre solution pour ce paquet et cette cause'),area);
  const keep=id('SolutionSave',run('Enregistrer la solution','ok',()=>note('set',r,area.value),'soft')),drop=id('SolutionDrop',run('Retirer la solution','trash',()=>note('remove',r)));drop.hidden=!noted;
  const off=!book?'Les solutions ne sont pas encore lues.':book.error?'Solutions non lues.':'';for(const b of [keep,drop]){b.disabled=!!off;if(off)b.dataset.why=off}
  const open=id('Open',run('Ouvrir dans Postes · '+number(hosts.length),'fleet',()=>{if(!window.wxPostes?.focus(hosts.map(h=>h.host),r.package+' · '+r.title))notice('Le relevé a changé. Actualisez le parc avant d’ouvrir ces postes.','warn')},'soft'));open.title='Affiche ces postes. Aucun n’est coché.';open.disabled=!hosts.length;
  const help=E.advice(r.cause),same=detail.dataset.ref===picked,held=same&&detail.contains(document.activeElement)?document.activeElement:null;
  const caret=held&&held===typed?[held.selectionStart,held.selectionEnd]:null,holder=hostsGrid.root.querySelector('.tw-holder'),top=same&&holder?holder.scrollTop:0;
  detail.dataset.ref=picked;
  detail.replaceChildren(box('between',el('h3','',r.package+' · '+r.title),box('ec-bar',open,run('Fermer','close',()=>{picked='';draw();grid.focus?.()},'link'))),
   ...(r.sample?[el('h4','','Dernière ligne reconnue sur '+(r.sample.host||'un poste')),el('pre','ec-raw',r.sample.line)]:[el('p','ec-note','Aucune ligne reconnue dans les journaux lus. WAPTEXT masque les autres lignes.')]),
   ...(can('failureHelp')?[el('h4','','Que vérifier'),steps(help)]:[]),...(r.cause==='unread'?[]:[label,box('ec-bar',keep,drop,say)]),hostsBar,hostsGrid.root);
  hostsGrid.setData(r.rows,{keep:same});if(holder)holder.scrollTop=top;
  // La lecture des causes redessine ce détail : la frappe en cours continue au même endroit.
  if(held){(held.id&&$(held.id)||held).focus({preventScroll:true});if(caret)area.setSelectionRange(...caret)}
 }
 // Les solutions restent sur ce PC. Rien n’en part vers WAPT.
 function shelf(op,row,done){
  const mine=session;
  return send('Solutions',{op,...(op==='read'?{}:{revision:book?.revision,row})},{direct:true,quiet:op==='read',own:op==='read',drop(){asking=false},reply(r){
   asking=false;if(mine!==session)return;
   if(r.ok&&Array.isArray(r.data?.rows))book={revision:r.data.revision,rows:r.data.rows,error:''};
   else if(op==='read')book={revision:null,rows:[],error:clean(r.error)||'lecture impossible.'};
   done?.(r);draw();if(op==='read'&&book.error&&seen&&!going)report(null)
  }})
 }
 // Le journal de la page se lit d’abord : ces deux demandes ne partent pas ensemble.
 let asking=false,later=0;
 function solutions(){
  clearTimeout(later);
  if(book||asking||tab!=='errors'||!snapshot||page!=='Operations'||!can('packageErrors'))return;
  if(locked()||!(asking=shelf('read')))later=setTimeout(solutions,250)
 }
 function note(op,r,text=''){
  if(op==='set'&&!clean(text)){notice('Écrivez d’abord la solution.','warn');$('ecSolution').focus();return}
  shelf(op,{package:r.package,cause:r.cause,text},x=>{if(x.ok)detail.dataset.ref='';notice(x.ok?op==='set'?'Solution enregistrée sur ce PC.':'Solution retirée de ce PC.':clean(x.error)||'Solution non enregistrée.',x.ok?'ok':'error')})
 }
 function turn(name){
  if(!can('packageErrors'))name='journal';
  tab=name;tabs.hidden=!can('packageErrors');pane.hidden=name!=='errors';studio.hidden=name==='errors';
  for(const b of tabs.children)b.setAttribute('aria-pressed',String(b.dataset.view===name));
  absent.hidden=!!snapshot;desk.hidden=!snapshot;
  later=setTimeout(solutions)
 }
 function open(){if(!can('Operations')||!can('packageErrors'))return window.wxFeatures.deny();show('Operations');turn('errors')}
 function forget(){session++;asking=false;going=seen=book=null;picked=find.value='';tell('Note','');tell('Limits','')}
 let owner='';
 window.addEventListener('wxData',({detail:data})=>{
  const who=[data.server,data.user].map(clean).join('\n');if(who!==owner){forget();owner=who}
  const {reasons}=window.wxUuid.audit(data);snapshot=data;by=new Map();unsafe=0;
  for(const host of arr(data.hosts))if(reasons.has(host))unsafe++;else by.set(key(host),{host,name:clean(host.name)||clean(host.fqdn)});
  draw();turn(tab)
 });
 for(const event of ['wxClear','wxLogout'])window.addEventListener(event,()=>{owner='';forget();snapshot=null;by=new Map();if(dialog.open)dialog.close();draw();turn(tab)});
 window.addEventListener('wxPage',e=>{if(e.detail==='Operations')turn(tab)});window.addEventListener('wxFeaturesChanged',()=>{turn(tab);draw()});
 const WORDS='erreurs de paquets echec cause installation panne solution';
 Object.assign(window.wxEchecs,{open,views:terms=>can('Operations')&&can('packageErrors')&&terms.every(t=>WORDS.includes(t))?[{title:'Erreurs de paquets',small:'Suivi des opérations',run:open,image:'alert'}]:[]});
 Object.freeze(window.wxEchecs);draw();turn('journal')
})();
