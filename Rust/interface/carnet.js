;(()=>{
 'use strict';
 // Notes, étiquettes et rappels du technicien, sur un poste ou une fiche de l’annuaire. Rust les garde
 // sur ce PC, un carnet par compte WAPT. Rien n’est écrit dans WAPT ni dans l’annuaire.
 const clean=v=>String(v??'').trim(),lower=v=>clean(v).toLowerCase();
 const fold=v=>lower(v).normalize('NFD').replace(/\p{M}/gu,'');
 const {date,dateNode,instant,number,plural}=window.wxFormat;
 const box=(css,...nodes)=>{const n=el('div',css);n.append(...nodes);return n};
 const id=(key,n)=>{n.id='nt'+key;return n};
 const run=(text,im,fn,css='outline')=>{const b=button(text,im,css,()=>{if(!locked())fn()});b.type='button';return b};
 const choose=(label,options,change)=>{const n=el('select');n.setAttribute('aria-label',label);for(const [value,text] of options)n.add(new Option(text,value));n.onchange=()=>change(n);return n};
 const LABELS={pret:['En prêt','run'],reparation:['En réparation','warn'],stock:['En stock','off'],suivre:['À suivre','run']};
 const KINDS={host:'Poste',user:'Compte',computer:'Ordinateur AD'};
 // Ces étiquettes disent où est la machine. « À suivre » n’explique pas un silence.
 const AWAY=new Set(['pret','reparation','stock']);
 const LOCAL='Gardé sur ce PC, pour votre compte WAPT. Rien n’est écrit dans WAPT ni dans l’annuaire.';
 document.head.append(el('style','',[
 '.nt-tags{display:inline-flex;flex-wrap:wrap;gap:5px;align-items:center}.nt-text{white-space:pre-wrap;overflow-wrap:anywhere;user-select:text;font-size:13px;max-height:170px;overflow:auto}#fcNote{gap:8px}#fcNote .between{flex-wrap:wrap;gap:7px}',
 '#Traiter .card{gap:11px}.nt-bar{display:flex;flex-wrap:wrap;gap:8px;align-items:center}.nt-bar input[type=search]{flex:1 1 190px;min-width:0}:is(.nt-bar select,#ntDays){width:auto;max-width:100%}.nt-act{display:flex;gap:5px;align-items:center}.nt-act button{min-height:26px;padding:3px 7px}#ntProblem{display:flex;flex-wrap:wrap;gap:8px 14px;align-items:center;justify-content:space-between}#ntProblem[hidden]{display:none}#Traiter .tw-holder{--tw-height:max(200px,calc(100vh - 400px))}',
 '#ntDialog,#ntExport{width:min(620px,calc(100vw - 20px));max-height:calc(100vh - 26px);overflow:auto}#ntExport{width:min(860px,calc(100vw - 20px))}:is(#ntDialog,#ntExport) .dialog-content{padding:18px 22px;gap:12px}:is(#ntDialog,#ntExport) h2{font-size:19px;overflow-wrap:anywhere}#ntDialog .actions{margin-left:auto}#ntText{min-height:96px;resize:vertical}.nt-fields{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(210px,100%),1fr));gap:12px}.nt-quick{display:flex;flex-wrap:wrap;gap:6px}.nt-quick button{min-height:28px;padding:3px 9px;font-size:12px}#ntSaved{padding:9px 12px;border-radius:9px;background:var(--wx-soft);font-size:12.5px;white-space:pre-wrap;overflow-wrap:anywhere}',
 '#ntPreview{overflow:auto;max-height:calc(100vh - 250px);border:1px solid var(--line);border-radius:9px}#ntPreview table{border-collapse:collapse;width:100%;font-size:12.5px;text-align:left}#ntPreview :is(th,td){padding:7px 9px;border-bottom:1px solid var(--line);vertical-align:top;overflow-wrap:anywhere;white-space:pre-wrap}#ntPreview th{position:sticky;top:0;background:var(--wx-soft)}',
 '#ntDue{margin-bottom:14px;padding:11px 15px;border-left:4px solid var(--wx-warn)}#ntDue .between{flex-wrap:wrap;gap:8px 14px}.nt-seen{flex:1 1 100%;display:grid;gap:5px;padding:10px 13px;border-radius:10px;background:var(--wx-soft)}'
 ].join('\n')));

 // --- Dates : un rappel est un jour, sans heure ni fuseau.
 const pad=n=>String(n).padStart(2,'0');
 const day=(offset=0)=>{const n=new Date(),d=new Date(n.getFullYear(),n.getMonth(),n.getDate()+offset);return d.getFullYear()+'-'+pad(d.getMonth()+1)+'-'+pad(d.getDate())};
 const left=r=>r.reminder?Math.round((Date.parse(r.reminder)-Date.parse(day()))/864e5):null;
 const isDue=r=>r.reminder&&left(r)<=0;

 // --- Carnet lu pour le compte connecté. null : pas lu, jamais « aucune note ».
 let ready=false,book=null,owner='',why='',epoch=0,told='';
 const who=()=>{const s=wxSource.current();return s?lower(s.server)+'\n'+lower(s.user):''};
 const noted=new Map(),ticked=new Set(),drafts=new Map();
 const key=(kind,ref)=>kind+':'+lower(ref),keyOf=r=>key(r.kind,r.id);
 const usable=()=>ready&&window.wxFeatures?.can('Traiter')!==false;
 const of=(kind,ref)=>usable()&&clean(ref)&&noted.get(key(kind,ref))||null;
 function changed(){fill();slot();render($('Annuaire'));remind();window.dispatchEvent(new CustomEvent('wxNotes'))}
 function take(data){
  book={revision:data.revision,rows:arr(data.rows)};why='';noted.clear();
  for(const r of book.rows)noted.set(keyOf(r),r);
  for(const k of ticked)if(!noted.has(k))ticked.delete(k);
  changed()
 }
 // Un autre compte ne doit rien retrouver, ni à l’écran ni dans les fenêtres fermées.
 function forget(){
  epoch++;book=null;why='';told='';noted.clear();ticked.clear();drafts.clear();target=table2=null;
  for(const d of [dialog,exported])if(d.open)d.close();
  text.value=when.value=place.value=search.value='';for(const n of [title,state,saved,sheet,told2,head])n.replaceChildren();
  changed()
 }
 function load(){
  if(!usable()||!wxSource.current())return;
  const mine=++epoch;owner=who();
  const missed=error=>{if(mine===epoch){why=error;changed()}};
  const sent=send('Api',{op:'notes'},{direct:true,quiet:true,drop(){missed('Lecture interrompue. Relisez le carnet.')},reply(r){
   if(mine!==epoch)return;
   const data=r.data||{};
   if(r.closed===true||data.closed===true){wxSource.expire(r);notice(r.error||data.error||'Session interrompue. Reconnectez-vous.','error');return}
   if(r.ok&&!data.error)take(data);else missed(clean(data.error||r.error)||'Carnet illisible.')
  }});
  // Une commande est en cours. Le carnet se lit juste après, sans rien demander.
  if(!sent)setTimeout(()=>{if(mine===epoch)load()},600)
 }
 // Une ligne par demande, avec la révision lue. Un refus n’efface rien et ne se renvoie pas tout seul.
 function write(op,row,done){
  if(!book)return done(why||'Carnet pas encore lu. Actualisez le parc.');
  const sent=send('Notes',{op,revision:book.revision,row},{direct:true,quiet:true,drop(){done('Enregistrement interrompu. Relisez la note avant de recommencer.')},reply(r){
   if(r.closed===true){done(r.error||'Session interrompue. Reconnectez-vous.');wxSource.expire(r);return}
   if(r.ok){take(r.data);done('');return}
   done(clean(r.error)||'Enregistrement impossible. Rien n’a été écrit.');load()
  }});
  if(!sent)done('L’enregistrement n’a pas pu démarrer. Rien n’a été écrit.')
 }

 // --- Morceaux communs à la fiche, à la liste et à l’annuaire
 const chip=(text,tone,title='')=>{const n=window.wxFormat.mark(text,tone);if(title)n.title=title;return n};
 const label=r=>LABELS[r.label]?chip(LABELS[r.label][0],LABELS[r.label][1]):null;
 const reminder=r=>isDue(r)?chip('Rappel échu · '+date(r.reminder),'bad'):r.reminder?dateNode(r.reminder):null;
 // Ce que la fiche montre en tête : où est la machine, et un rappel échu. Rien d’autre.
 function chips(kind,ref){
  const r=kind==='host'&&shared(ref)?null:of(kind,ref),out=[];
  if(r&&label(r))out.push(label(r));
  if(r&&isDue(r))out.push(reminder(r));
  return out
 }
 function body(r){
  const tags=box('nt-tags',...[label(r),reminder(r)].filter(Boolean)),said=el('small','','Notée ');
  if(r.reminder&&!isDue(r))tags.lastChild.before(el('small','','Rappel'));
  said.append(dateNode(r.updated));
  return [...(tags.childElementCount?[tags]:[]),...(r.text?[el('p','nt-text',r.text)]:[]),said]
 }
 const doubt=h=>wxUuid.audit(wxSource.current()).reasons.has(h);
 const REFUSED='UUID à vérifier dans Postes. Une note a besoin d’une fiche bien identifiée.';
 const forHost=h=>open({kind:'host',id:h.uuid,name:clean(h.name)||clean(h.fqdn)});
 // Un UUID partagé ne désigne personne : sa note reste dans la liste et ne s’affiche sur aucune des fiches.
 let indexed=null,byId=new Map();
 function index(){
  const hosts=wxSource.current()?.hosts;
  if(indexed!==hosts){indexed=hosts;byId=new Map();for(const h of hosts||[]){const k=lower(h.uuid);byId.set(k,byId.has(k)?null:h)}}
  return byId
 }
 const hostOf=r=>r.kind==='host'&&index().get(lower(r.id))||null,shared=ref=>index().get(lower(ref))===null;
 const lost=r=>shared(r.id)?'UUID partagé par plusieurs fiches. Départagez-les dans Postes.':'Absent du parc visible. La note est conservée.';
 const nameOf=r=>{const h=hostOf(r);return clean(h?.name)||clean(h?.fqdn)||r.name||'Sans nom'};

 // --- Saisie
 let target=null,opened='';
 const dialog=id('Dialog',el('dialog'));dialog.setAttribute('aria-labelledby','ntTitle');
 const title=id('Title',el('h2')),place=choose('Étiquette',[['','Aucune'],...Object.entries(LABELS).map(([k,[text]])=>[k,text])],()=>said('')),text=id('Text',el('textarea')),when=id('Day',el('input')),hint=el('small');
 id('Label',place);text.maxLength=2000;text.rows=5;text.placeholder='Ce qu’il reste à faire, à qui rendre la machine…';when.type='date';when.min='1990-01-01';when.max='2100-12-31';
 const state=id('Said',el('p')),saved=id('Saved',el('div'));state.setAttribute('role','status');
 const save=run('Enregistrer','ok',submit,'gradient'),closing=run('Clore la note…','trash',()=>finish(target,true)),cancel=run('Annuler','',()=>{drafts.delete(keyOf(target));dialog.close()});
 id('Save',save);id('Close',closing);id('Cancel',cancel);
 const field=(name,node)=>{const n=el('label','field');n.append(el('span','',name),node);return n};
 const quick=box('nt-quick',...[['Demain',1],['Dans 7 jours',7],['Dans 30 jours',30],['Aucun',null]].map(([name,days])=>run(name,'',()=>{when.value=days===null?'':day(days);explain()})));
 dialog.append(box('dialog-content stack',box('between',title),field('Note',text),box('nt-fields',field('Où est la machine',place),field('Rappel',when)),box('stack',quick,hint),saved,el('small','',LOCAL),state,box('between',closing,box('actions',cancel,save))));
 document.body.append(dialog);
 const said=(message,kind)=>{state.textContent=message;if(message)notice(message,kind)};
 const typed=()=>({label:place.value,text:text.value.trim(),reminder:when.value});
 const same=(a,b)=>['label','text','reminder'].every(k=>clean(a?.[k])===clean(b?.[k]));
 function explain(){
  const n=when.value?left({reminder:when.value}):null;
  hint.textContent=n===null||Number.isNaN(n)?'Sans date, la note reste dans la liste jusqu’à sa clôture.':n<0?'Cette date est passée. Le rappel s’affichera dès maintenant.':n===0?'Le rappel s’affiche dès aujourd’hui.':'Le rappel s’affichera à la première ouverture à partir de ce jour.'
 }
 when.oninput=explain;
 // La version enregistrée ne remplace jamais une saisie en cours. Elle s’affiche à côté.
 function compare(){
  const r=noted.get(keyOf(target)),moved=JSON.stringify(r||null)!==opened;
  saved.hidden=!moved;closing.hidden=!r;
  if(moved)saved.textContent=r?'Version enregistrée dans une autre fenêtre\n'+[LABELS[r.label]?.[0],r.reminder&&'Rappel '+date(r.reminder),r.text].filter(Boolean).join('\n')+'\nEnregistrer la remplace par votre saisie.':'Cette note a été close dans une autre fenêtre. Enregistrer la crée de nouveau.'
 }
 function open(wanted){
  if(window.wxFeatures?.can('Traiter')===false)return window.wxFeatures.deny();
  if(locked()||document.querySelector('dialog[open]')||!clean(wanted?.id))return false;
  if(!book){notice(why||'Notes pas encore lues. Connectez-vous au serveur WAPT.','warn');return false}
  target={kind:wanted.kind,id:clean(wanted.id),name:clean(wanted.name)};
  const r=noted.get(keyOf(target)),draft=drafts.get(keyOf(target)),shown=draft||r||{};
  opened=JSON.stringify(r||null);
  title.textContent=(r?'Note · ':'Nouvelle note · ')+(target.name||KINDS[target.kind]);
  place.parentElement.firstChild.textContent=target.kind==='user'?'Étiquette':'Où est la machine';
  place.value=shown.label||'';text.value=shown.text||'';when.value=shown.reminder||'';
  state.textContent=draft?'Votre saisie précédente n’était pas enregistrée. La voici.':'';
  explain();compare();dialog.showModal();text.focus();return true
 }
 // Échap ferme sans enregistrer. La saisie se retrouve à la prochaine ouverture de cette note.
 dialog.addEventListener('cancel',()=>{if(target&&!same(typed(),noted.get(keyOf(target))))drafts.set(keyOf(target),typed())});
 function submit(){
  const row={...typed(),kind:target.kind,id:target.id,name:target.name};
  if(when.validity.badInput){said('Date de rappel incomplète.','warn');when.focus();return}
  state.textContent='Enregistrement…';
  write('set',row,error=>{
   if(error){if(dialog.open){said(error,'error');save.focus()}else notice(error,'error');return}
   drafts.delete(keyOf(row));dialog.close();back(keyOf(row));
   notice(row.name+' · Note enregistrée sur ce PC.'+(row.reminder?' Rappel le '+date(row.reminder)+'.':''),'ok')
  })
 }
 window.addEventListener('wxNotes',()=>{if(dialog.open)compare()});
 // Clore efface la note, l’étiquette et le rappel. Rien n’est renvoyé si la réponse manque.
 function finish(r,fromDialog=false){
  const name=nameOf(r),at=table.view.findIndex(x=>keyOf(x)===keyOf(r));
  confirmBox('Clore la note de '+name+' ?','La note, l’étiquette et le rappel sont effacés de ce PC. Rien ne change dans WAPT ni dans l’annuaire.','Clore la note',()=>write('remove',{kind:r.kind,id:r.id},error=>{
   if(error){if(fromDialog&&dialog.open)said(error,'error');else notice(error,'error');return}
   drafts.delete(keyOf(r));if(dialog.open)dialog.close();back(keyOf(r),at);notice(name+' · Note close.','ok')
  }),false)
 }
 // Une écriture redessine la liste ou la fiche. Le clavier revient sur la ligne, ou sur celle qui a pris sa place.
 const rowOf=k=>table.view.find(r=>keyOf(r)===k);
 function back(k,at=-1){
  // Une fenêtre fermée garde un instant le focus de son bouton.
  window.wxFicheResume.thaw(()=>{
   if(document.activeElement!==document.body&&document.activeElement.checkVisibility())return;
   const row=page==='Traiter'&&(rowOf(k)||table.view[Math.min(at,table.view.length-1)]);
   if(row)table.focus(row);else if($('fcNoteEdit')?.offsetParent)$('fcNoteEdit').focus({preventScroll:true})
  })
 }

 // --- Liste À traiter
 const search=id('Search',el('input'));search.type='search';search.placeholder='Poste, compte ou texte de la note…';search.setAttribute('aria-label',search.placeholder);search.oninput=()=>filter();
 const byLabel=id('ByLabel',choose('Étiquette',[['*','Toutes les étiquettes'],...Object.entries(LABELS).map(([k,[name]])=>[k,name]),['','Sans étiquette']],()=>filter()));
 const byDate=id('ByDate',choose('Rappel',[['','Tous les rappels'],['due','Échus'],['later','À venir'],['none','Sans rappel']],()=>filter()));
 const count=id('Count',el('small')),trouble=el('span'),problem=id('Problem',box('note warning',trouble,id('Again',run('Relire','rotate',load)))),reread=id('Read',run('Relire','rotate',load)),share=id('Share',run('Exporter la sélection…','download',preview));
 problem.setAttribute('role','alert');
 const table=window.wxTableau.create({id:'ntList',label:'À traiter',tie:'name',sort:{key:'reminder',order:1},rowLabel:nameOf,open:visit,columns:[
  {key:'name',title:'Cible',pinned:true,min:130,value:nameOf,cell(r,td){td.textContent=nameOf(r);td.title=r.kind==='host'&&!hostOf(r)?lost(r):nameOf(r)}},
  {key:'kind',title:'Type',value:r=>KINDS[r.kind]},
  {key:'label',title:'Étiquette',min:112,value:r=>LABELS[r.label]?.[0]||'',cell(r,td){td.append(label(r)||'–')}},
  {key:'reminder',title:'Rappel',min:166,value:r=>r.reminder,text:r=>r.reminder?date(r.reminder):'',cell(r,td){td.append(isDue(r)?chip(date(r.reminder),'bad','Rappel échu'):reminder(r)||'–')}},
  // Avant le texte : en petite fenêtre, les gestes restent à l’écran.
  {key:'act',title:'Actions',min:122,max:122,value:()=>'',cell:acts},
  {key:'text',title:'Note',min:150,max:230,value:r=>r.text},
  {key:'updated',title:'Notée le',value:r=>r.updated,text:r=>date(r.updated,{relative:false})}
 ],check:{allowed:()=>true,has:r=>ticked.has(keyOf(r)),change(rows,on){for(const r of rows)if(on)ticked.add(keyOf(r));else ticked.delete(keyOf(r));table.refresh();totals()}},
 onCopy:()=>preview(),empty:()=>book?.rows.length?'Aucune ligne avec ces filtres.':''});
 function acts(r,td){
  const small=(name,im,fn)=>{const b=run('',im,fn);b.lastElementChild.remove();b.title=name;b.setAttribute('aria-label',name+' '+nameOf(r));return b};
  const edit=()=>open({...r,name:nameOf(r)});
  // Reporter ouvre la même saisie, sur la date : rien ne s’écrit avant « Enregistrer ».
  td.append(box('nt-act',small('Modifier','edit',edit),small('Reporter','history',()=>{if(edit())when.focus()}),small('Clore','ok',()=>finish(r))));
  // Ces gestes ne doivent pas ouvrir la fiche : seul le reste de la ligne le fait.
  td.onclick=e=>e.preventDefault()
 }
 // Retrouver la fiche. Rien n’est coché, rien n’est envoyé.
 function visit(r){
  if(locked())return;
  if(r.kind!=='host'){show('Annuaire',{op:'noteOpen',key:keyOf(r)});return}
  const h=hostOf(r);
  if(!h){notice(nameOf(r)+' · '+lost(r),'warn');return}
  window.wxFiche.open(h,'Résumé')
 }
 function filter(keep=false){
  const terms=fold(search.value).split(/\s+/).filter(Boolean);
  table.setView((book?.rows||[]).filter(r=>{
   const all=fold([nameOf(r),r.name,KINDS[r.kind],LABELS[r.label]?.[0],r.text].join(' '));
   return terms.every(t=>all.includes(t))&&(byLabel.value==='*'||r.label===byLabel.value)&&(!byDate.value||(byDate.value==='none'?!r.reminder:byDate.value==='due'?isDue(r):r.reminder&&!isDue(r)))
  }),{keep});
  totals()
 }
 function totals(){
  const due=(book?.rows||[]).filter(isDue).length,n=ticked.size;
  count.textContent=book?[number(table.view.length)+' sur '+plural(book.rows.length,'note'),due?plural(due,'rappel échu','rappels échus'):'',n?plural(n,'cochée','cochées'):''].filter(Boolean).join(' · '):'';
  share.disabled=!n;share.dataset.why='Cochez les lignes à transmettre.'
 }
 const rows=box('stack',box('nt-bar',search,byLabel,byDate,reread,share),count,table.root),empty=box('');
 const listCard=box('card',problem,rows,empty);
 let drawn='';
 function fill(){
  problem.hidden=!why;trouble.textContent=why;
  const any=!!book?.rows.length;rows.hidden=!any;empty.hidden=any||!!why;
  if(!empty.hidden)empty.replaceChildren(!wxSource.current()||!ready?window.wxVide.absent('Connectez-vous au serveur WAPT pour retrouver vos notes. Chaque compte a les siennes.',window.wxVide.load()):!book?el('p','','Lecture du carnet…'):
   window.wxVide({title:'Rien à traiter',text:'Ouvrez un poste ou un compte, puis choisissez « Note et rappel… ». La note, l’étiquette et le rappel se retrouvent ici.',image:'bell',note:LOCAL,actions:[{label:'Ouvrir Postes',image:'monitor',main:true,view:'Postes',run:()=>show('Postes')},{label:'Explorateur AD',image:'tree',view:'Annuaire',run:()=>show('Annuaire')}]}));
  // Un relevé qui ne change rien ici laisse la liste en place. Sinon la ligne active se retrouve par sa clé.
  const list=any?book.rows:[],now=JSON.stringify([day(),list.map(r=>[r,nameOf(r),hostOf(r)?'':lost(r)])]);
  if(now===drawn){table.refresh();totals()}
  else{
   const held=table.root.contains(window.wxFicheResume.focused())&&table.active&&keyOf(table.active),at=held?table.view.indexOf(table.active):-1,top=table.holder.scrollTop;
   drawn=now;table.setData(list);filter();table.holder.scrollTop=top;
   if(held)back(held,at)
  }
  quiet()
 }

 // --- Postes silencieux : une machine en prêt, en réparation ou en stock ne répond pas, et c’est normal.
 const away=h=>{const r=h&&!shared(h.uuid)&&of('host',h.uuid);return r&&AWAY.has(r.label)?LABELS[r.label][0]:''};
 const days=id('Days',choose('Silencieux depuis',[['7','7 jours'],['30','30 jours'],['90','90 jours']],()=>quiet())),less=id('Less',el('input')),silent=id('Silent',el('p'));
 days.value='30';less.type='checkbox';less.checked=true;less.onchange=()=>quiet();
 const lessLabel=el('label','check');lessLabel.append(less,el('span','','Sans les postes en prêt, en réparation ou en stock'));
 const reach=id('Reach',run('Ouvrir dans Postes','monitor',()=>{
  const {list}=silence();
  if(!window.wxPostes.focus(list,'Silencieux depuis '+days.value+' jours'+(less.checked?' · sans les postes étiquetés':'')))notice('Inventaire actualisé. Recommencez.','warn')
 }));
 reach.dataset.view='Postes';
 function silence(){
  const limit=Date.now()-Number(days.value)*864e5,hosts=wxSource.current()?.hosts||[],times=new Map(hosts.map(h=>[h,instant(h.contact)?.time]));
  const all=hosts.filter(h=>times.get(h)<limit),known=all.filter(away),undated=hosts.filter(h=>!Number.isFinite(times.get(h))).length;
  return {all,known,undated,blind:hosts.length>0&&undated===hosts.length,list:less.checked?all.filter(h=>!away(h)):all}
 }
 // Un poste sans date de contact n’est ni silencieux ni joignable : il est compté à part.
 function quiet(){
  const {all,known,undated,blind,list}=silence();
  silent.textContent=blind?'Le relevé ne donne la date de dernier contact d’aucun poste.':
   plural(all.length,'poste')+' sans contact depuis plus de '+days.value+' jours'+(known.length?', dont '+number(known.length)+' en prêt, en réparation ou en stock':'')+'.'+(undated?' '+plural(undated,'poste')+' sans date de contact, non compté'+(undated<2?'':'s')+'.':'');
  reach.lastElementChild.textContent=blind?'Ouvrir dans Postes':'Ouvrir '+plural(list.length,'poste')+' dans Postes';reach.disabled=!list.length;reach.dataset.why=blind?'Aucune date de contact dans ce relevé.':'Aucun poste dans cette liste.';
  quietCard.hidden=!wxSource.current()||!book
 }
 const quietCard=id('Quiet',box('card',box('between',el('h2','','Postes silencieux'),days),silent,box('between',lessLabel,reach)));
 $('notesDesk').append(listCard,quietCard);

 // --- Export : les lignes cochées, après relecture de l’aperçu
 const exported=id('Export',el('dialog'));exported.setAttribute('aria-labelledby','ntExportTitle');
 const sheet=id('Preview',box('')),told2=id('ExportSaid',el('p')),head=id('ExportTitle',el('h2'));told2.setAttribute('role','status');sheet.tabIndex=0;sheet.setAttribute('role','region');sheet.setAttribute('aria-label','Aperçu de l’export');
 let table2=null;
 const tell=(message,kind)=>{told2.textContent=message;notice(message,kind)};
 const copy=id('ExportCopy',run('Copier','copy',()=>send('Copy',{text:[table2.columns,...table2.rows].map(l=>l.map(v=>v.replace(/\s+/g,' ')).join('\t')).join('\r\n')},{direct:true,reply:r=>tell(r.ok?'Copié. Collez les lignes dans votre message.':r.error||'Copie impossible.',r.ok?'ok':'error')})));
 const file=id('ExportSave',run('Enregistrer en CSV…','download',()=>send('ExportTable',table2,{direct:true,reply:r=>tell(r.ok?r.data?.message||'Fichier enregistré.':r.error||'Export impossible.',r.ok?'ok':'warn')}),'gradient'));
 exported.append(box('dialog-content stack',box('between',head,run('Fermer','close',()=>exported.close(),'link')),el('p','','Relisez ces lignes avant de les transmettre. Seules les lignes cochées partent, sans UUID ni identifiant de l’annuaire.'),sheet,box('between',told2,box('actions',copy,file))));
 document.body.append(exported);
 function preview(){
  const chosen=(book?.rows||[]).filter(r=>ticked.has(keyOf(r)));
  if(!chosen.length||document.querySelector('dialog[open]'))return;
  table2={columns:['Cible','Type','Étiquette','Note','Rappel','Notée le'],rows:chosen.map(r=>[nameOf(r),KINDS[r.kind],LABELS[r.label]?.[0]||'',r.text,r.reminder?date(r.reminder,{relative:false}):'',date(r.updated,{relative:false})])};
  const t=el('table'),top=el('tr'),lines=el('tbody'),thead=el('thead');t.setAttribute('aria-label','Notes à exporter');
  for(const c of table2.columns){const th=el('th','',c);th.scope='col';top.append(th)}
  for(const r of table2.rows){const tr=el('tr');tr.append(...r.map(v=>el('td','',v||'–')));lines.append(tr)}
  thead.append(top);t.append(thead,lines);sheet.replaceChildren(t);
  head.textContent='Exporter '+plural(chosen.length,'note');told2.textContent='';exported.showModal();sheet.scrollTop=0;copy.focus()
 }

 // --- Fiche d’un poste et fiche de l’annuaire
 const slot=()=>window.wxFicheResume.hold($('fcNote'),paintSlot);
 function paintSlot(){
  const n=$('fcNote'),h=window.wxFiche.data().host;
  n.hidden=!usable()||!h||!book&&!why;
  if(n.hidden)return n.replaceChildren();
  const r=shared(h.uuid)?null:of('host',h.uuid),b=run(r?'Modifier…':'Ajouter…','edit',()=>forHost(h),r?'outline':'soft');
  b.id='fcNoteEdit';b.disabled=!!why||!clean(h.uuid)||doubt(h);b.dataset.why=why||REFUSED;b.setAttribute('aria-label',r?'Modifier la note de ce poste':'Ajouter une note à ce poste');
  n.replaceChildren(box('between',el('h2','','Note'),b),...(r?body(r):[el('p','',b.disabled?b.dataset.why:'Aucune note, étiquette ni rappel sur ce poste.')]))
 }
 // Un ordinateur de l’annuaire reconnu dans WAPT a la note de son poste, et celle prise avant ce lien.
 const seenBy=b=>[b.dataset.key,b.dataset.also].filter(k=>k&&noted.has(lower(k)));
 function render(n){
  for(const b of n?.querySelectorAll('[data-view=Traiter][data-key]')||[]){
   const all=usable()?seenBy(b).map(k=>noted.get(lower(k))):[];
   for(const old of b.parentElement.querySelectorAll('.nt-seen'))old.remove();
   b.textContent=all.length?'Modifier la note…':'Note et rappel…';b.hidden=!usable();
   b.before(...all.map(r=>box('nt-seen',...body(r))))
  }
 }
 // Bouton d’une fiche composée par Rust. Son nom est le titre de la fiche.
 function from(b){
  const [kind,...ref]=(seenBy(b)[0]||b.dataset.key).split(':');
  return open({kind,id:ref.join(':'),name:b.closest('.card')?.querySelector('h2')?.textContent})
 }

 // --- Rappels échus, une fois par jour d’utilisation
 const banner=id('Due',box('card'));banner.hidden=true;banner.setAttribute('role','status');
 document.querySelector('main > .content > .page-head').after(banner);
 function remind(){
  const due=(book?.rows||[]).filter(isDue).sort((a,b)=>left(a)-left(b));
  if(page==='Traiter')told=day();
  banner.hidden=!usable()||!due.length||told===day();
  if(banner.hidden)return banner.replaceChildren();
  const names=due.slice(0,3).map(nameOf).join(', ')+(due.length>3?' et '+plural(due.length-3,'autre'):'');
  banner.replaceChildren(box('between',box('fill',el('strong','',plural(due.length,'rappel échu','rappels échus')),el('p','',names)),box('actions',
   run('Plus tard','',()=>{told=day();remind()}),run('Voir À traiter','bell',()=>{byDate.value='due';show('Traiter');filter()},'gradient'))))
 }

 window.wxGestes.add('host','note',{title:'Note et rappel…',icon:'bell',group:'Suivi',effect:'edit',words:['note','rappel','étiqueter'],feature:'Traiter',
  shown:h=>usable()&&!!clean(h?.uuid),reason:h=>why||(doubt(h)?REFUSED:''),run:forHost});
 window.wxCarnet=Object.freeze({init(on){ready=on===true;fill()},label:code=>LABELS[code]?.[0]||'',loaded:()=>usable()&&!!book,open,of,chips,away,render,from});
 // Se connecter avec un autre compte remplace le relevé sans fermer la session : son carnet n’est pas celui-ci.
 window.addEventListener('wxLocalCleared',e=>{if(e.detail==='carnet'){forget();load()}});
 window.addEventListener('wxData',()=>{if(book&&owner===who()){changed();return}if(book)forget();queueMicrotask(load)});
 window.addEventListener('wxPage',e=>{if(e.detail==='Traiter')load();remind()});
 window.addEventListener('wxFiche',slot);
 window.addEventListener('wxFeaturesChanged',()=>{if(usable()&&!book)load();changed()});
 for(const event of ['wxClear','wxLogout'])window.addEventListener(event,forget);
 fill()
})();
