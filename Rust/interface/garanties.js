;(()=>{
 'use strict';
 // Garanties notées à la main ou reprises d’un fichier CSV, une par numéro de série. Rust les garde sur
 // ce PC, un registre par compte WAPT. Aucune ne se déduit du modèle, de l’âge ou du fabricant.
 const clean=v=>String(v??'').trim(),lower=v=>clean(v).toLowerCase();
 const fold=v=>lower(v).normalize('NFD').replace(/\p{M}/gu,'');
 // La même clé que Rust : sans espace, en majuscules.
 const code=v=>clean(v).replace(/\s+/g,'').toUpperCase();
 const {date,number,plural}=window.wxFormat;
 const box=(css,...nodes)=>{const n=el('div',css);n.append(...nodes);return n};
 const id=(key,n)=>{n.id='wa'+key;return n};
 const run=(text,im,fn,css='outline')=>{const b=button(text,im,css,()=>{if(!locked())fn()});b.type='button';return b};
 const LOCAL='Gardé sur ce PC, pour votre compte WAPT. Rien n’est écrit dans WAPT.',UNKNOWN='Inconnu';
 const DAY=864e5,SOON=90;
 document.head.append(el('style','',[
 '.wa-facts{margin:0}#fcWarranty,#ivWarranty{gap:9px}:is(#fcWarranty,#ivWarranty) .between{flex-wrap:wrap;gap:7px}:is(#fcWarranty,#ivWarranty) .note{margin:0;font-size:12.5px;overflow-wrap:anywhere}:is(#Garanties,#ivWarranty,#fcWarranty,#waDialog) .wx-state[data-tone=ok]{color:var(--teal);background:var(--teal-soft)}:is(#Garanties,#ivWarranty,#fcWarranty,#waDialog) .wx-state[data-tone=warn]{color:var(--wx-warn);background:var(--wx-amber,#fff0d3)}:is(#Garanties,#ivWarranty,#fcWarranty,#waDialog) .wx-state[data-tone=bad]{color:var(--danger);background:var(--wx-red,#fceaf0)}',
 '#Garanties .card{gap:11px}#Garanties .tw-holder{--tw-height:max(200px,calc(100vh - 340px))}.wa-bar{display:flex;flex-wrap:wrap;gap:8px;align-items:center}.wa-bar input[type=search]{flex:1 1 190px;min-width:0}.wa-bar select{width:auto;max-width:100%}.wa-act{display:flex;gap:5px}.wa-act button{min-height:26px;padding:3px 7px}',
 ':is(#waDialog,#waImport){width:min(660px,calc(100vw - 20px));max-height:calc(100vh - 26px);overflow:auto}#waImport{width:min(860px,calc(100vw - 20px))}:is(#waDialog,#waImport) .dialog-content{padding:18px 22px;gap:12px}:is(#waDialog,#waImport) h2{font-size:19px;overflow-wrap:anywhere}#waDialog .between,#waImport .between{flex-wrap:wrap;gap:9px}#waDialog .actions,#waImport .actions{margin-left:auto}.wa-fields{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(230px,100%),1fr));gap:12px}',
 '.wa-sheet{overflow:auto;max-height:calc(100vh - 330px);border:1px solid var(--line);border-radius:9px}.wa-sheet table{border-collapse:collapse;width:100%;font-size:12.5px;text-align:left}.wa-sheet :is(th,td){padding:7px 9px;border-bottom:1px solid var(--line);vertical-align:top;overflow-wrap:anywhere}.wa-sheet thead th{position:sticky;top:0;background:var(--wx-soft)}.wa-sheet tr:last-child>*{border-bottom:0}.wa-sheet .wa-new{font-weight:650;background:var(--wx-hover)}#waErrors{margin:0;padding-left:20px;font-size:12.5px;max-height:170px;overflow:auto}'
 ].join('\n')));

 // --- Registre lu pour le compte connecté. null : pas lu, jamais « aucune garantie ».
 let ready=false,book=null,owner='',why='',epoch=0;
 const bySerial=new Map();
 const who=()=>{const s=wxSource.current();return s?lower(s.server)+'\n'+lower(s.user):''};
 const usable=()=>ready&&window.wxFeatures?.can('Garanties')!==false;
 const of=serial=>usable()&&code(serial)&&bySerial.get(code(serial))||null;
 function changed(){fill();slots();window.dispatchEvent(new CustomEvent('wxWarranties'))}
 function take(data){
  book={revision:data.revision,rows:arr(data.rows)};why='';bySerial.clear();
  for(const r of book.rows)bySerial.set(code(r.serial),r);
  changed()
 }
 // Un autre compte ne doit rien retrouver, ni à l’écran ni dans les fenêtres fermées.
 function forget(){
  epoch++;book=null;why='';bySerial.clear();target=plan=null;
  for(const d of [dialog,imported])if(d.open)d.close();
  for(const n of [serial,bought,end,supplier,note,search])n.value='';
  title.textContent='Garantie';importTitle.textContent='Garanties d’un fichier';
  for(const n of [state,sheet,list,importSaid,importMore,importSheet])n.replaceChildren();
  changed()
 }
 function load(){
  if(!usable()||!wxSource.current())return;
  const mine=++epoch;owner=who();
  const missed=error=>{if(mine===epoch){why=error;changed()}};
  const sent=send('Api',{op:'warranties'},{direct:true,quiet:true,drop(){missed('Lecture interrompue. Relisez le registre.')},reply(r){
   if(mine!==epoch)return;
   const data=r.data||{};
   if(r.closed===true||data.closed===true){wxSource.expire(r);notice(r.error||data.error||'Session interrompue. Reconnectez-vous.','error');return}
   if(r.ok&&!data.error)take(data);else missed(clean(data.error||r.error)||'Registre illisible.')
  }});
  if(!sent)setTimeout(()=>{if(mine===epoch)load()},600)
 }
 // Un refus n’efface rien et ne se renvoie pas tout seul.
 function ask(params,done){
  const sent=send('Warranties',params,{direct:true,quiet:true,drop(){done('Demande interrompue. Relisez le registre avant de recommencer.')},reply(r){
   if(r.closed===true){done(r.error||'Session interrompue. Reconnectez-vous.');wxSource.expire(r);return}
   if(r.ok)done('',r.data||{});else done(clean(r.error)||'Demande refusée. Rien n’a été écrit.')
  }});
  if(!sent)done('La demande n’a pas pu démarrer. Rien n’a été écrit.')
 }
 function write(op,row,done){
  if(!book)return done(why||'Registre pas encore lu. Actualisez le parc.');
  ask({op,revision:book.revision,row},(error,data)=>{if(error){done(error);load();return}take(data);done('')})
 }

 // --- Lecture d’une ligne
 const midnight=()=>{const n=new Date();return Date.UTC(n.getFullYear(),n.getMonth(),n.getDate())};
 const left=r=>r?.end?Math.round((Date.parse(r.end)-midnight())/DAY):null;
 const day=v=>v?date(v,{relative:false}):'';
 const chip=(text,tone)=>{const n=el('span','tag wx-state',text);n.dataset.tone=tone;return n};
 function due(r){
  const n=left(r);
  if(n===null)return UNKNOWN;
  if(n<0)return chip('Terminée depuis '+plural(-n,'jour'),'bad');
  return chip(n===0?'Se termine aujourd’hui':'Encore '+plural(n,'jour'),n<=SOON?'warn':'ok')
 }
 const hostsOf=r=>clean(r.uuid)?(wxSource.current()?.hosts||[]).filter(h=>window.wxUuid.key(h)===lower(r.uuid)):[];
 const hostOf=r=>{const found=hostsOf(r);return found.length===1?found[0]:null};
 const hostName=h=>clean(h?.name)||clean(h?.fqdn);

 // Garanties notées avec cette fiche. Un UUID douteux n’en désigne aucune.
 const linked=h=>clean(h?.uuid)&&wxSource.current()&&!wxUuid.audit(wxSource.current()).reasons.has(h)?(book?.rows||[]).filter(r=>lower(r.uuid)===lower(h.uuid)):[];
 // Pour le dossier de sortie, avec la même règle que la fiche. undefined : registre non lu. serial null : inventaire non lu.
 function known(h,serial){
  if(!usable()||!book)return undefined;
  const mine=serial===null?linked(h):[];
  return serial?of(serial):mine.length===1?{...mine[0],linked:true}:null
 }

 // --- Poste affiché : son numéro vient de l’inventaire lu, jamais du modèle.
 function here(){
  const h=window.wxFiche.data().host,got=window.wxInventory?.data?.(),sys=got?.tree?.host_info||{};
  const own=h&&got?code(sys.serial_nr):'',uuid=clean(h?.uuid),mine=linked(h);
  return {h,uuid,read:!!got,serial:own,row:own?of(own):!got&&mine.length===1?mine[0]:null,other:own?mine.filter(r=>code(r.serial)!==own):!got&&mine.length>1?mine:[]}
 }
 const cell=(label,value,wide)=>{const n=box(wide?'wide':'',el('dt','',label),el('dd'));n.lastChild.append(value instanceof Node?value:clean(value)||UNKNOWN);return n};
 const warn=text=>el('p','note warning',text);
 function card(n){
  const {h,uuid,read,serial:own,row:r,other}=here();
  n.hidden=!usable()||!h||!book&&!why;
  if(n.hidden)return n.replaceChildren();
  const tools=box('actions'),head=box('between',el('h2','','Garantie'),tools),out=[head];
  if(why){n.replaceChildren(head,el('p','',why));return}
  if(!read&&!r){const b=run('Lire l’inventaire','rotate',()=>window.wxFiche.open(null,'Matériel'),'soft');b.dataset.view='Inventaire';if(window.wxFeatures?.can('Inventaire')!==false)tools.append(b)}
  else if(!read||own){
   const b=run(r?'Modifier…':'Renseigner…','edit',()=>open({serial:r?.serial||own,uuid}),r?'outline':'soft');b.dataset.warranty='edit';b.setAttribute('aria-label',r?'Modifier la garantie de ce poste':'Renseigner la garantie de ce poste');tools.append(b);
   if(r){const d=run('Supprimer…','trash',()=>drop(r));d.dataset.warranty='drop';d.setAttribute('aria-label','Supprimer la garantie de ce poste');tools.append(d)}
  }
  const facts=el('dl','fc-grid wa-facts');
  if(r||own)out.push(facts),facts.append(cell('Numéro de série',r?.serial||own),cell('Fin de garantie',r?.end?day(r.end):''),cell('Reste',r?due(r):''),cell('Achat',day(r?.bought)),cell('Fournisseur',r?.supplier),cell('Note',r?r.note||'–':''),cell('UUID WAPT noté',r?.uuid,true));
  if(!r)out.push(el('p','',!read?'Inconnue. L’inventaire donne le numéro de série du poste.':own?'Aucune garantie notée pour ce numéro de série.':'Numéro de série absent de l’inventaire. Sans lui, la garantie reste inconnue.'));
  if(r&&!read)out.push(el('small','','Retrouvée par l’UUID de la fiche. Lisez l’inventaire pour vérifier le numéro de série.'));
  if(r&&read&&clean(r.uuid)&&lower(r.uuid)!==lower(uuid))out.push(warn('Cette garantie a été notée avec une autre fiche WAPT. Le poste a changé de fiche, ou ce numéro sert deux fois. Vérifiez avant de la modifier.'));
  if(other.length)out.push(warn('Cette fiche WAPT porte aussi une garantie notée pour '+other.map(o=>o.serial).join(', ')+'. La machine a pu être remplacée.'));
  n.replaceChildren(...out)
 }
 const inside=id('Inside',el('div','card'));inside.id='ivWarranty';inside.hidden=true;$('ivTop').after(inside);
 function slots(){card($('fcWarranty'));card(inside)}

 // --- Saisie, puis aperçu de ce qui change, puis confirmation
 let target=null,opened='',step=1;
 const dialog=id('Dialog',el('dialog'));dialog.setAttribute('aria-labelledby','waTitle');
 const input=(key,type='text',max=0)=>{const n=id(key,el('input'));n.type=type;if(max)n.maxLength=max;n.autocomplete='off';if(type==='date'){n.min='1990-01-01';n.max='2100-12-31'}return n};
 const title=id('Title',el('h2','','Garantie')),serial=input('Serial','text',80),bought=input('Bought','date'),end=input('End','date'),supplier=input('Supplier','text',120),note=input('Note','text',240);
 const state=id('Said',el('p'));state.setAttribute('role','status');
 const field=(name,node)=>{const n=el('label','field');n.append(el('span','',name),node);return n};
 const uuidLine=id('Uuid',el('small'));
 const form=box('wa-fields',field('Numéro de série',serial),field('Fournisseur',supplier),field('Date d’achat',bought),field('Fin de garantie',end),field('Note courte',note));
 const sheet=box('wa-sheet');sheet.tabIndex=0;sheet.setAttribute('role','region');sheet.setAttribute('aria-label','Aperçu de la garantie');id('Preview',sheet);
 const back=id('Back',run('Modifier la saisie','',()=>go(1))),next=id('Next',run('Aperçu','scan',preview,'gradient')),save=id('Save',run('Enregistrer','ok',submit,'gradient'));
 dialog.append(box('dialog-content stack',title,form,sheet,uuidLine,el('small','',LOCAL),state,box('between',id('Cancel',run('Annuler','',()=>dialog.close())),box('actions',back,next,save))));
 document.body.append(dialog);
 const FIELDS=[['bought','Date d’achat',day],['end','Fin de garantie',day],['supplier','Fournisseur',clean],['note','Note',clean]];
 const typed=()=>({serial:code(serial.value),bought:bought.value,end:end.value,supplier:clean(supplier.value),note:clean(note.value),uuid:target.uuid});
 function go(n){
  step=n;form.hidden=n!==1;sheet.hidden=back.hidden=save.hidden=n!==2;next.hidden=uuidLine.hidden=n!==1;state.textContent='';
  (n===1?serial.readOnly?bought:serial:save).focus()
 }
 function open(wanted={}){
  if(window.wxFeatures?.can('Garanties')===false)return window.wxFeatures.deny();
  if(locked()||document.querySelector('dialog[open]'))return false;
  if(!book){notice(why||'Garanties pas encore lues. Connectez-vous au serveur WAPT.','warn');return false}
  const r=of(wanted.serial);
  target={uuid:clean(wanted.uuid)||clean(r?.uuid)};
  serial.value=clean(r?.serial||wanted.serial);serial.readOnly=!!clean(wanted.serial);
  bought.value=r?.bought||'';end.value=r?.end||'';supplier.value=r?.supplier||'';note.value=r?.note||'';
  title.textContent=(r?'Garantie · ':'Nouvelle garantie')+(r?r.serial:'');
  uuidLine.textContent='UUID WAPT · '+(target.uuid||'Aucun, la garantie ne sera reliée à aucune fiche.');
  dialog.showModal();go(1);return true
 }
 const said=(text,kind)=>{state.textContent=text;if(text)notice(text,kind)};
 function preview(){
  for(const n of [bought,end])if(n.validity.badInput||n.value&&(n.value<n.min||n.value>n.max)){said('Date incomplète ou impossible.','warn');n.focus();return}
  const row=typed(),old=of(row.serial);
  if(row.serial.length<4){said('Indiquez le numéro de série, au moins quatre caractères.','warn');serial.focus();return}
  if(!FIELDS.some(([k])=>row[k])){said('Indiquez au moins une date, un fournisseur ou une note.','warn');bought.focus();return}
  if(row.bought&&row.end&&row.end<row.bought){said('La fin de garantie précède la date d’achat.','warn');end.focus();return}
  opened=JSON.stringify(old);
  const lines=[...FIELDS,['uuid','UUID WAPT',clean]].map(([k,label,show])=>[label,show(old?.[k])||'–',show(row[k])||'–']);
  sheet.replaceChildren(grid('Aperçu de la garantie '+row.serial,old?['Donnée','Enregistré','Nouveau']:['Donnée','Nouveau'],lines.map(l=>old?l:[l[0],l[2]]),old&&(l=>l[1]!==l[2])));
  go(2);
  const same=old&&lines.every(l=>l[1]===l[2]),moved=old&&clean(old.uuid)&&lower(old.uuid)!==lower(row.uuid);
  save.disabled=same;save.dataset.why='Aucun changement à enregistrer.';if(same)back.focus();
  state.textContent=same?'Aucun changement.':moved?'Ce numéro de série est noté avec une autre fiche WAPT. Enregistrer le relie à celle-ci.':old&&!serial.readOnly?'Ce numéro de série existe déjà. Enregistrer remplace la garantie notée.':old?'Vérifiez les valeurs, puis enregistrez.':'Nouvelle garantie pour '+row.serial+'. Vérifiez, puis enregistrez.'
 }
 function grid(label,heads,rows,fresh){
  const t=el('table'),top=el('tr'),thead=el('thead'),body=el('tbody');t.setAttribute('aria-label',label);
  for(const h of heads){const th=el('th','',h);th.scope='col';top.append(th)}
  for(const r of rows){const tr=el('tr'),th=el('th','',r[0]);th.scope='row';tr.append(th,...r.slice(1).map((v,i)=>el('td',fresh&&i===r.length-2&&fresh(r)?'wa-new':'',v)));body.append(tr)}
  thead.append(top);t.append(thead,body);return t
 }
 function submit(){
  const row=typed();
  // Une autre fenêtre a pu écrire depuis l’aperçu : il se relit avant d’enregistrer.
  if(JSON.stringify(of(row.serial))!==opened){preview();said('Cette garantie a changé dans une autre fenêtre. Relisez l’aperçu.','warn');return}
  state.textContent='Enregistrement…';
  write('set',row,error=>{
   if(error){if(dialog.open){said(error,'error');save.focus()}else notice(error,'error');return}
   dialog.close();notice(row.serial+' · Garantie enregistrée sur ce PC.','ok')
  })
 }
 function drop(r){
  confirmBox('Supprimer la garantie de '+r.serial+' ?',[r.end&&'Fin le '+day(r.end),r.supplier,r.note].filter(Boolean).join(' · ')+(r.end||r.supplier||r.note?'. ':'')+'La ligne est effacée de ce PC. Rien ne change dans WAPT ni sur le poste.','Supprimer la garantie',()=>write('remove',{serial:r.serial},error=>{
   if(error)notice(error,'error');else notice(r.serial+' · Garantie supprimée de ce PC.','ok')
  }),false)
 }

 // --- Liste
 const search=id('Search',el('input'));search.type='search';search.placeholder='Numéro de série, poste, fournisseur…';search.setAttribute('aria-label',search.placeholder);search.oninput=()=>filter();
 const byEnd=id('ByEnd',el('select'));byEnd.setAttribute('aria-label','Échéance');
 for(const [v,t] of [['','Toutes les échéances'],['past','Terminées'],['30','Dans les 30 jours'],['90','Dans les 90 jours'],['180','Dans les 180 jours'],['none','Fin inconnue'],['orphan','Sans poste dans le parc']])byEnd.add(new Option(t,v));
 byEnd.onchange=()=>filter();
 const count=id('Count',el('small')),problem=id('Problem',el('p','note warning'));problem.setAttribute('role','alert');
 const pick=()=>{
  if(!book){notice(why||'Garanties pas encore lues. Connectez-vous au serveur WAPT.','warn');return}
  ask({op:'preview',revision:book.revision},(error,data)=>{if(error){notice(error,error.startsWith('Sélection annulée')?'info':'error');if(/autre fenêtre/.test(error))load();return}show2(data)})
 };
 const choose=id('Pick',run('Choisir un fichier CSV…','folder',pick)),create=id('Add',run('Ajouter une garantie…','plus',()=>open(),'gradient'));
 const small=(name,im,r,fn)=>{const b=run('',im,fn);b.lastElementChild.remove();b.title=name;b.setAttribute('aria-label',name+' '+r.serial);return b};
 const table=window.wxTableau.create({id:'waList',label:'Garanties',tie:'serial',sort:{key:'end',order:1},rowLabel:r=>r.serial,open:visit,columns:[
  {key:'serial',title:'Numéro de série',pinned:true,min:130,value:r=>r.serial},
  {key:'host',title:'Poste',min:120,value:r=>hostName(hostOf(r)),cell(r,td){const n=hostsOf(r).length;td.textContent=n>1?'Plusieurs fiches':hostName(hostOf(r))||'–';td.title=n>1?'Cet UUID figure sur plusieurs fiches WAPT.':n?'':clean(r.uuid)?'Cette fiche n’est plus dans le parc visible.':'Aucune fiche WAPT reliée.'}},
  {key:'end',title:'Fin de garantie',min:112,value:r=>r.end,text:r=>day(r.end),cell(r,td){td.textContent=day(r.end)||UNKNOWN}},
  {key:'left',title:'Reste',min:190,value:left,text:r=>{const v=due(r);return v instanceof Node?v.textContent:v},cell(r,td){td.append(due(r))}},
  {key:'act',title:'Actions',min:92,value:()=>'',cell(r,td){td.append(box('wa-act',small('Modifier','edit',r,()=>open({serial:r.serial})),small('Supprimer','trash',r,()=>drop(r))));td.onclick=e=>e.preventDefault()}},
  {key:'bought',title:'Achat',value:r=>r.bought,text:r=>day(r.bought),cell(r,td){td.textContent=day(r.bought)||UNKNOWN}},
  {key:'supplier',title:'Fournisseur',min:110,value:r=>r.supplier,cell(r,td){td.textContent=r.supplier||UNKNOWN}},
  {key:'note',title:'Note',min:120,max:230,value:r=>r.note},
  {key:'uuid',title:'UUID WAPT',min:120,max:270,value:r=>r.uuid}
 ],empty:()=>book?.rows.length?'Aucune ligne avec ces filtres.':''});
 // Retrouver la fiche. Rien n’est coché, rien n’est envoyé.
 function visit(r){
  if(locked())return;
  const h=hostOf(r);
  if(!h){notice(r.serial+' · '+(hostsOf(r).length>1?'Cet UUID figure sur plusieurs fiches WAPT. Vérifiez-les dans Postes.':'Aucun poste du parc visible n’est relié à cette garantie.'),'warn');return}
  window.wxFiche.open(h,'Matériel')
 }
 function filter(){
  const terms=fold(search.value).split(/\s+/).filter(Boolean),want=byEnd.value;
  table.setView((book?.rows||[]).filter(r=>{
   const all=fold([r.serial,hostName(hostOf(r)),r.supplier,r.note,r.uuid].join(' ')),n=left(r);
   return terms.every(t=>all.includes(t))&&(!want||(want==='none'?n===null:want==='past'?n!==null&&n<0:want==='orphan'?!hostsOf(r).length:n!==null&&n>=0&&n<=Number(want)))
  }),{keep:false});
  const past=(book?.rows||[]).filter(r=>left(r)!==null&&left(r)<0).length;
  count.textContent=book?number(table.view.length)+' sur '+plural(book.rows.length,'garantie')+(past?' · '+plural(past,'terminée'):''):''
 }
 const rows=box('stack',box('wa-bar',search,byEnd,count),table.root),empty=box('');
 $('warrantyDesk').append(box('card',box('between',el('h2','','Registre des garanties'),box('actions',choose,create)),problem,rows,empty,el('small','','Le numéro de série relie une garantie à une machine. '+LOCAL)));
 function fill(){
  problem.hidden=!why;problem.textContent=why;choose.disabled=create.disabled=!book;choose.dataset.why=create.dataset.why='Connectez-vous au serveur WAPT pour ouvrir votre registre.';
  const any=!!book?.rows.length;rows.hidden=!any;empty.hidden=any||!!why;
  if(!empty.hidden)empty.replaceChildren(!wxSource.current()||!ready?window.wxVide.absent('Connectez-vous au serveur WAPT pour retrouver vos garanties. Chaque compte a les siennes.',window.wxVide.load()):!book?el('p','','Lecture du registre…'):
   window.wxVide({title:'Aucune garantie notée',text:'Ajoutez une garantie à la main, depuis l’onglet Matériel d’un poste, ou choisissez un fichier CSV avec les colonnes numéro de série, date d’achat, fin de garantie, fournisseur et note.',image:'shield'}));
  table.setData(any?book.rows:[]);filter()
 }

 // --- Import CSV : Rust relit chaque ligne, puis n’applique que ce qui a été montré
 let plan=null;
 const imported=id('Import',el('dialog'));imported.setAttribute('aria-labelledby','waImportTitle');
 const importTitle=id('ImportTitle',el('h2','','Garanties d’un fichier')),importSaid=id('ImportSaid',el('p')),list=id('Errors',el('ul')),importSheet=box('wa-sheet'),importMore=el('small');importSaid.setAttribute('role','status');importSheet.tabIndex=0;importSheet.setAttribute('role','region');importSheet.setAttribute('aria-label','Aperçu des premières lignes');
 const apply=id('Apply',run('Enregistrer','ok',()=>{
  const {token,added,updated}=plan;apply.disabled=true;importSaid.textContent='Enregistrement…';
  ask({op:'apply',token},(error,data)=>{
   // Un refus périme l’aperçu : il faut relire le fichier.
   if(error){if(imported.open)importSaid.textContent=error;notice(error,'error');load();return}
   if(data.warranties)take(data.warranties);
   imported.close();notice([added&&plural(added,'garantie ajoutée','garanties ajoutées'),updated&&plural(updated,'garantie modifiée','garanties modifiées')].filter(Boolean).join(' et ')+' sur ce PC.','ok')
  })
 },'gradient'));
 imported.append(box('dialog-content stack',importTitle,importSaid,list,importSheet,importMore,el('small','',LOCAL),box('between',id('ImportCancel',run('Annuler','',()=>imported.close())),box('actions',apply))));
 document.body.append(imported);
 imported.addEventListener('close',()=>{if(!imported.open)plan=null});
 function show2(data){
  plan=data;const bad=Number(data.errorCount)||0,change=(data.added||0)+(data.updated||0);
  importTitle.textContent='Garanties du fichier '+clean(data.file);
  importSaid.textContent=bad?plural(bad,'ligne')+' à corriger dans le fichier. Rien ne sera enregistré avant.':change?[plural(data.added,'garantie')+' à ajouter',data.updated&&plural(data.updated,'garantie')+' à modifier',data.same&&plural(data.same,'ligne identique','lignes identiques')].filter(Boolean).join(' · ')+'.':'Toutes les lignes sont déjà enregistrées. Rien à faire.';
  list.hidden=!bad;list.replaceChildren(...arr(data.errors).map(e=>el('li','','Ligne '+e.line+' : '+clean(e.message).replace(/\.$/,'')+'.')),...(bad>arr(data.errors).length?[el('li','','Et '+plural(bad-arr(data.errors).length,'autre ligne','autres lignes')+'.')]:[]));
  const sample=arr(data.sample);importSheet.hidden=!sample.length||!!bad;
  importSheet.replaceChildren(grid('Premières lignes du fichier',['Numéro de série','Effet','Achat','Fin de garantie','Fournisseur','Note'],sample.map(r=>{
   // Une valeur remplacée se lit avant de l’être.
   const old=of(r.serial),show=(k,read,none)=>{const now=read(r[k])||none,was=old?read(old[k])||none:now;return now+(was===now?'':' (avant : '+was+')')};
   return [r.serial,old?'Modifiée':'Ajoutée',show('bought',day,UNKNOWN),show('end',day,UNKNOWN),show('supplier',clean,UNKNOWN),show('note',clean,'–')]
  })));
  importMore.textContent=!importSheet.hidden&&change>sample.length?'Les '+number(sample.length)+' premières lignes sur '+number(change)+'.':'';importMore.hidden=!importMore.textContent;
  apply.hidden=!data.token;apply.disabled=false;apply.lastElementChild.textContent='Enregistrer '+plural(change,'ligne');
  imported.showModal();(data.token?apply:$('waImportCancel')).focus()
 }

 window.wxGestes.add('host','warranty',{title:'Garantie…',icon:'shield',group:'Suivi',effect:'edit',words:['garantie'],feature:['Garanties','Inventaire'],shown:h=>usable()&&!!clean(h?.uuid),reason:()=>why,run:h=>window.wxFiche.open(h,'Matériel')});
 window.wxGaranties=Object.freeze({init(on){ready=on===true;fill()},of,known,open,here:()=>{const {row,serial:own,read}=here();return {row,serial:own,read,loaded:!!book}},left});
 window.addEventListener('wxLocalCleared',e=>{if(e.detail==='garanties'){forget();load()}});
 window.addEventListener('wxData',()=>{if(book&&owner===who()){changed();return}if(book)forget();queueMicrotask(load)});
 window.addEventListener('wxPage',e=>{if(e.detail==='Garanties')load()});
 window.addEventListener('wxFiche',slots);
 window.addEventListener('wxFeaturesChanged',()=>{if(usable()&&!book)load();changed()});
 for(const event of ['wxClear','wxLogout'])window.addEventListener(event,forget);
 fill()
})();
