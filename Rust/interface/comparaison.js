;(()=>{
 'use strict';
 // Le seul comparateur de postes : deux à quatre fiches, une fiche et la majorité de son site, ou les fiches
 // d’un même UUID. Il lit WAPT à la demande. Il ne coche rien, ne change pas la cible et n’envoie aucun ordre.
 const C=window.wxComparer,{number,plural,date}=window.wxFormat;
 const clean=v=>String(v??'').trim(),lower=v=>clean(v).toLowerCase(),dns=v=>lower(v).replace(/\.$/,'');
 const box=(css,...nodes)=>{const n=el('div',css);n.append(...nodes);return n};
 const id=(key,n)=>{n.id='cm'+key;return n};
 const run=(text,im,fn,css='outline')=>{const b=button(text,im,css,()=>{if(!locked())fn()});b.type='button';return b};
 const nameOf=h=>clean(h.name)||clean(h.fqdn)||'Poste sans nom',siteOf=h=>clean(h.businessSite??h.site);
 const ENOUGH=5,SAMPLE=10,CODES={status:'host',audit:'audit'},PRIVATE=['ip','user'];
 // clé, nom, liste lue par la fiche, date du relevé
 const VIEWS=[['identity','Identité','','contact'],['hardware','Matériel','inventory','inventory'],['software','Logiciels','software','inventory'],['packages','Paquets','host','contact'],['updates','Correctifs','updates','inventory']];
 const viewOf=key=>VIEWS.find(v=>v[0]===key),FROM={contact:'Dernier contact',inventory:'Inventaire'};
 document.head.append(el('style','',[
 '#cmDialog{width:min(1180px,calc(100vw - 24px));max-width:calc(100vw - 24px);max-height:calc(100vh - 24px);font-variant-numeric:tabular-nums}#cmDialog .dialog-content{padding:18px 20px;gap:11px}#cmDialog h2{font-size:19px;margin:0}#cmDialog .between{flex-wrap:wrap;gap:8px 14px}#cmDialog button{min-height:32px;font-size:12.5px;padding:6px 10px}#cmDialog small,#cmDialog .check{font-size:12.5px}',
 '#cmViews{flex-wrap:wrap}#cmViews button[aria-pressed=true]{color:#fff;background:linear-gradient(112deg,#0964df,#6154ea)}#cmAdd{display:flex;gap:6px;align-items:center}#cmAdd input{width:200px;height:32px;font-size:13px}#cmNotes{display:grid;gap:3px;padding:9px 13px;border-radius:10px;font-size:12.5px;line-height:1.5;color:var(--wx-warn);background:var(--wx-amber,#fff4df)}#cmNotes[hidden]{display:none}#cmNotes p{margin:0}',
 '#cmGrid{overflow:auto;max-height:calc(100vh - 292px);min-height:150px;border:1px solid var(--line);border-radius:10px;background:var(--surface)}#cmGrid table{border-collapse:separate;border-spacing:0;table-layout:fixed;width:100%;font-size:12.5px;text-align:left}#cmGrid :is(td,th){padding:7px 10px;border-bottom:1px solid var(--line);overflow-wrap:anywhere;vertical-align:top;background:var(--surface);color:var(--ink)}#cmGrid tbody th{font-weight:600;color:var(--secondary);background:var(--wx-soft);position:sticky;left:0}',
 '#cmGrid thead th{position:sticky;top:0;z-index:1;background:var(--wx-raised,#eaf1fe);box-shadow:0 1px var(--line)}#cmGrid th:first-child{width:180px}#cmGrid thead th:first-child{left:0;z-index:2}#cmGrid thead strong{display:block;font-size:13.5px}#cmGrid thead small{display:block;font-weight:400;font-size:12px;color:var(--secondary)}#cmGrid thead small.cm-error{color:var(--danger)}#cmGrid thead button{min-height:24px;padding:2px 0;margin-right:12px;font-size:12px}#cmGrid thead button.outline{padding:3px 8px;margin-top:4px}',
 '#cmGrid tr[data-state=different] th{border-left:3px solid var(--wx-4,#d69631);padding-left:7px;color:var(--wx-warn);background:var(--wx-amber,#fff6e6)}#cmGrid tr[data-state=different] td{background:var(--wx-amber,#fff7e8)}#cmGrid td[data-delta]{font-weight:650;color:var(--wx-warn)}#cmGrid td[data-state=unknown]{color:var(--secondary);font-style:italic;font-weight:400}#cmGrid tr:last-child>*{border-bottom:0}#cmGrid .cm-none{padding:22px;text-align:center}',
 '@media(max-width:700px){#cmDialog .dialog-content{padding:12px}#cmGrid th:first-child{width:112px}#cmAdd input{width:140px}}'
 ].join('\n')));

 // state : les colonnes de la comparaison ouverte. Fermée, plus rien ne reste et une réponse tardive se perd.
 let state=null,view='identity',only=true,rest=[],flying=0,order=0;
 const hosts=()=>wxSource.current()?.hosts||[],reasons=()=>wxUuid.audit(wxSource.current()||{hosts:[]}).reasons;
 // Une identité douteuse viserait peut-être une autre machine : ses listes ne se lisent pas.
 const refusal=h=>{const r=reasons().get(h);return r?({shared:'UUID partagé',missing:'UUID absent',invalid:'UUID invalide'}[r]||'UUID à vérifier')+' : lecture refusée':''};
 function column(h){
  const c={key:'c'+ ++order,host:h,title:nameOf(h),got:{},errors:{},busy:new Set()},read=window.wxFiche.data();
  // Ce que la fiche ouverte vient de lire sert tout de suite.
  if(read.host===h&&!refusal(h)){
   for(const [key,had] of [['software',read.software],['packages',read.packages],['updates',read.updates]])if(had?.rows)c.got[key]=had;
   if(read.inventory?.tree)c.got.hardware={tree:read.inventory.tree,inventory:read.inventory.at,at:null}
  }
  return c
 }
 const mates=h=>hosts().filter(x=>x!==h&&siteOf(x)&&lower(siteOf(x))===lower(siteOf(h)));
 const siteColumn=h=>({key:'site',site:siteOf(h),owner:h,title:'Majorité du site '+siteOf(h),got:{},errors:{},busy:new Set()});
 const twins=h=>{const k=wxUuid.key(h);return k?hosts().filter(x=>wxUuid.key(x)===k):[]};

 // Toutes les colonnes portent le même UUID. Une fiche ajoutée ou retirée peut le changer.
 const paired=()=>{const k=state[0].host&&wxUuid.key(state[0].host);return !!k&&state.every(c=>c.host&&wxUuid.key(c.host)===k)};

 // --- Lectures, trois à la fois. Une par poste et par vue, plus un échantillon du site quand on le demande.
 function want(c,key,again){
  const kind=viewOf(key)[2];
  if(!kind||!c.host||c.busy.has(key)||(c.got[key]||c.errors[key])&&!again||refusal(c.host))return;
  c.busy.add(key);rest.push({h:c.host,kind,done(got,why){c.busy.delete(key);if(got){c.got[key]=got;delete c.errors[key]}else c.errors[key]=why||'Lecture impossible.'}})
 }
 function sample(c,key){
  const kind=viewOf(key)[2],doubt=reasons(),recent=h=>window.wxFormat.instant(h.contact)?.time||0;
  const list=mates(c.owner).filter(h=>!doubt.has(h)).sort((a,b)=>recent(b)-recent(a)).slice(0,SAMPLE),reads=[];let left=list.length;
  if(left<ENOUGH||c.busy.has(key))return;
  c.busy.add(key);
  for(const h of list)rest.push({h,kind,done(got){
   if(got&&!got.warning)reads.push(rowsOf(key,got,h).rows);
   if(--left)return;
   c.busy.delete(key);
   if(reads.length<ENOUGH)c.errors[key]=plural(reads.length,'poste lu','postes lus')+' en entier sur '+list.length+'. Il en faut '+ENOUGH+'.';
   else{c.got[key]={major:C.common(reads),count:reads.length,at:Date.now()};delete c.errors[key]}
  }});
  more();draw()
 }
 function more(){
  while(state&&rest.length&&flying<3&&!locked()){
   const mine=state,job=rest.shift();let ended=false;
   const done=(got,why)=>{if(ended)return;ended=true;flying--;if(state!==mine)return;job.done(got,why);draw();setTimeout(more)};
   flying++;
   const sent=job.kind==='inventory'?window.wxFiche.readInventory(job.h,done,()=>state===mine):window.wxFiche.readList(job.kind,job.h,done,()=>state===mine);
   if(!sent)done(null,'La lecture n’a pas pu démarrer.')
  }
 }

 // --- Ce que chaque colonne sait dire
 const wide=t=>{const i=t.host_info||{},m=t.host_metrics||{};return {manufacturer:i.system_manufacturer,model:i.system_productname,serial:i.serial_nr,cpu:i.cpu_name,memory:m.physical_memory,os:i.os_name,osRelease:i.os_release_name,osVersion:i.os_version,
  arch:i.os_architecture,bios:i.bios_date,boot:m.last_bootup_time,drives:Object.entries(m.local_drives||{}).map(([name,d])=>({name,size:Number(d?.Size),free:Number.isFinite(d?.FreeSpace)?d.FreeSpace:undefined}))}};
 // Le relevé du parc connaît déjà le modèle et le système. Le reste attend l’inventaire du poste.
 const short=h=>({state:'partial',rows:C.hardware({model:h.model,os:h.os}).rows.filter(r=>r.value)});
 const part=(read,got)=>got.warning?{...read,state:'partial'}:read;
 function rowsOf(key,got,h){
  if(key==='hardware')return part(C.hardware(wide(got.tree)),got);
  return part(key==='packages'?C.packages(got.rows,h):C[key](got.rows),got)
 }
 function values(c,key){
  if(c.host){
   if(key==='identity')return C.identity({...c.host,site:siteOf(c.host)});
   return c.got[key]?rowsOf(key,c.got[key],c.host):key==='hardware'?short(c.host):C.UNREAD
  }
  const list=mates(c.owner),half=fields=>({...C.majority(c.owner,list,fields),state:'partial'}),field=(k,label,value)=>({key:k,label,value});
  if(key==='identity')return half([field('site','Site',siteOf),field('ou','Unité',h=>h.ou),field('status','État WAPT',h=>h.status),field('audit','Audit',h=>h.audit),field('version','Agent WAPT',h=>h.version)]);
  if(key!=='hardware')return c.got[key]?.major||C.UNREAD;
  const far=window.wxEtendu?.at?h=>window.wxEtendu.data(h.uuid):()=>null;
  // Une seule règle d’écriture pour les valeurs : celle de la colonne voisine.
  const said=(k,h)=>{const w=far(h)||{model:h.model,os:h.os};return C.hardware(w).rows.find(r=>r.key===k)?.value};
  return half([['manufacturer','Fabricant'],['model','Modèle'],['cpu','Processeur'],['memory','Mémoire'],['os','Système'],['osVersion','Version de Windows'],['arch','Architecture']].map(([k,label])=>field(k,label,h=>said(k,h))))
 }
 function stampOf(c,key){
  if(!c.host)return key==='identity'||key==='hardware'?wxSource.current()?.stamp??null:c.got[key]?.at??null;
  const from=viewOf(key)[3];
  return key==='hardware'&&c.got.hardware?.inventory||c.host[from]||null
 }
 function result(){
  const columns=state.map(c=>({key:c.key,title:c.title,at:stampOf(c,view)})),reads=state.map(c=>values(c,view));
  // Entre deux fiches d’un même UUID, le nom, l’adresse et les dates sont justement ce qui se compare.
  if(view==='identity'&&paired())for(const r of reads)r.rows=r.rows.map(x=>({...x,info:false}));
  const out=C.build({columns,sections:[{key:view,title:viewOf(view)[1],keep:view==='identity'||view==='hardware',values:reads}]});
  // Le modèle et le système se vérifient dans toutes les vues, avec ce qui est déjà connu.
  const base=C.build({columns,sections:[{key:'hardware',title:'',values:state.map(c=>values(c,'hardware'))}]});
  out.notes=[...new Set([...base.notes.filter(n=>/différent/.test(n)),...out.notes.filter(n=>!/différent/.test(n))])];
  const all=paired()?twins(state[0].host).length:0;if(all>state.length)out.notes.unshift('Cet UUID figure sur '+number(all)+' fiches. La comparaison en montre '+state.length+'.');
  const hushed=window.wxPostes?.masked?.()===true;
  for(const r of out.sections[0].rows)for(const c of r.cells){
   // L’écart est jugé sur la valeur réelle. L’écran et la copie n’ont que « Masqué ».
   if(hushed&&PRIVATE.includes(r.key)&&c.state==='ok')c.text='Masqué';
   const got=view==='identity'&&CODES[r.key]&&c.state==='ok'&&window.wxFormat.state(c.text,CODES[r.key]);if(got?.known)c.text=got.text
  }
  return out
 }

 // --- Fenêtre
 const dialog=id('Dialog',el('dialog')),title=id('Title',el('h2','','Comparer des postes')),said=id('Said',el('small')),notes=id('Notes',el('div')),grid=id('Grid',el('div'));
 dialog.setAttribute('aria-labelledby','cmTitle');dialog.setAttribute('aria-describedby','cmSaid');said.setAttribute('role','status');
 grid.tabIndex=0;grid.setAttribute('role','region');grid.setAttribute('aria-label','Comparaison côte à côte');
 const views=id('Views',box('segment'));views.setAttribute('role','group');views.setAttribute('aria-label','Données à comparer');
 for(const [key,label] of VIEWS){const b=run(label,'',()=>pick(key));b.className='';b.dataset.view=key;views.append(b)}
 const mark=id('Only',el('input')),onlyLabel=el('label','check');mark.type='checkbox';onlyLabel.append(mark,el('span','','Différences seules'));mark.onchange=()=>{only=mark.checked;draw()};
 const add=id('Add',el('form')),field=id('Name',el('input')),names=id('Names',el('datalist'));field.setAttribute('list','cmNames');field.setAttribute('aria-label','Nom du poste à ajouter');field.placeholder='Nom d’un poste…';field.autocomplete='off';
 const plus=id('Plus',button('Ajouter','plus','outline',()=>{}));plus.type='submit';add.append(field,names,plus);
 const again=id('Again',run('Relire','rotate',()=>{for(const c of state)want(c,view,true);more();draw()})),copy=id('Copy',run('Copier les différences','copy',()=>{send('Copy',{text:C.text(result())})}));
 dialog.append(box('dialog-content stack',box('between',box('fill',title,said),run('Fermer','close',()=>dialog.close())),box('between',views,box('actions',add,again,copy)),notes,onlyLabel,grid));
 document.body.append(dialog);
 dialog.addEventListener('close',()=>{if(!dialog.open)forget()});
 function forget(){state=null;rest=[];grid.replaceChildren();notes.replaceChildren();said.textContent=field.value='';names.replaceChildren()}
 const close=()=>{if(dialog.open)dialog.close();forget()};
 function pick(key){view=key;for(const c of state)want(c,key);more();draw();grid.scrollTop=0}
 field.oninput=()=>{
  const typed=lower(field.value),used=new Set(state.map(c=>c.host));
  names.replaceChildren(...(typed?hosts().filter(h=>!used.has(h)&&lower(nameOf(h)).includes(typed)).slice(0,20):[]).map(h=>{const o=el('option');o.value=nameOf(h);return o}))
 };
 add.onsubmit=e=>{
  e.preventDefault();if(locked())return;
  const typed=dns(field.value),found=typed?hosts().filter(h=>[h.name,h.fqdn].some(v=>dns(v)===typed)):[];
  const why=!typed?'Écrivez le nom d’un poste.':!found.length?'Aucun poste du relevé ne porte ce nom.':found.length>1?'Plusieurs fiches portent ce nom. Écrivez le nom DNS complet.':state.some(c=>c.host===found[0])?'Ce poste est déjà dans la comparaison.':'';
  if(why){said.textContent=why;field.focus();return}
  const c=column(found[0]);state.push(c);field.value='';names.replaceChildren();want(c,view);more();draw();field.focus()
 };
 function head(c){
  const th=el('th');th.scope='col';th.append(el('strong','',c.title));
  const from=viewOf(view),at=stampOf(c,view),got=c.got[view],why=c.host&&from[2]?refusal(c.host):'';
  if(c.host)th.append(el('small','',FROM[from[3]]+' '+(at?date(at,{relative:false}):'inconnu')));
  else th.append(el('small','',got?plural(got.count,'poste lu','postes lus')+' sur '+number(mates(c.owner).length):number(mates(c.owner).length)+' autres postes'),...(at?[el('small','',(got?'Lu le ':'Relevé du ')+date(at,{relative:false}))]:[]));
  if(c.busy.has(view))th.append(el('small','','Lecture en cours…'));
  else if(why||c.errors[view])th.append(el('small','cm-error',(why||c.errors[view])+(got?' La lecture précédente reste affichée.':'')));
  else if(got?.warning)th.append(el('small','cm-error','Liste partielle : une absence reste inconnue.'));
  if(!c.host&&from[2]&&view!=='hardware'&&!c.busy.has(view)){
   const n=Math.min(SAMPLE,mates(c.owner).filter(h=>!reasons().has(h)).length),b=run((got?'Relire ':'Lire ')+n+' postes du site','rotate',()=>sample(c,view));b.dataset.sample='';
   if(n<ENOUGH){b.disabled=true;b.dataset.why='Le site compte trop peu de postes pour une majorité.'}
   th.append(b)
  }
  if(c.host&&window.wxFeatures?.can('Accueil')!==false){const b=run('Ouvrir la fiche','',()=>{const h=c.host;dialog.close();wxSource.open(h)},'link');b.setAttribute('aria-label','Ouvrir la fiche de '+c.title);th.append(b)}
  if(state.length>2){const b=run('Retirer','',()=>{state.splice(state.indexOf(c),1);draw();grid.focus()},'link');b.setAttribute('aria-label','Retirer '+c.title+' de la comparaison');th.append(b)}
  return th
 }
 function draw(){
  if(!state||!dialog.open)return;
  const out=result(),{rows,counts}=out.sections[0],busy=state.some(c=>c.busy.has(view)),shown=rows.filter(r=>!only||r.different||r.unknown);
  said.textContent=busy?'Lecture en cours…':[plural(counts.different,'différence'),plural(counts.same,'valeur identique','valeurs identiques'),counts.unknown?plural(counts.unknown,'valeur inconnue','valeurs inconnues'):''].filter(Boolean).join(' · ');
  for(const b of views.children)b.setAttribute('aria-pressed',String(b.dataset.view===view));
  mark.checked=only;notes.replaceChildren(...out.notes.map(n=>el('p','',n)));notes.hidden=!out.notes.length||busy;
  field.disabled=plus.disabled=state.length>3;plus.dataset.why='Quatre colonnes au plus.';
  again.hidden=!viewOf(view)[2];again.disabled=busy;again.dataset.why='La lecture est en cours.';
  copy.disabled=!counts.different;copy.dataset.why='Aucune différence à copier.';
  const table=el('table'),thead=el('thead'),tr=el('tr'),first=el('th','','Donnée'),body=el('tbody');first.scope='col';table.setAttribute('aria-label',viewOf(view)[1]+' · comparaison');
  table.style.minWidth=(180+state.length*170)+'px';tr.append(first,...state.map(head));thead.append(tr);
  for(const r of shown){
   const line=el('tr'),name=el('th','',r.label),base=r.cells.find(c=>c.state!=='unknown');name.scope='row';line.dataset.field=r.key;line.dataset.state=r.different?'different':r.unknown?'unknown':'same';
   if(r.different)name.setAttribute('aria-label',r.label+' · différent');
   line.append(name,...r.cells.map(c=>{const td=el('td','',c.text);td.dataset.state=c.state;if(r.different&&c.state!=='unknown'&&c.real!==base.real)td.dataset.delta='';return td}));body.append(line)
  }
  if(!shown.length){
   const none=el('td','cm-none',busy?'Lecture en cours…':counts.same?'Aucune différence sur '+plural(counts.same,'valeur comparée','valeurs comparées')+'.':state.some(c=>!c.got[view]&&view!=='identity')?'Rien à comparer : aucune lecture disponible.':'Aucune valeur à comparer.');
   none.colSpan=state.length+1;const line=el('tr');line.append(none);body.append(line)
  }
  const top=grid.scrollTop,left=grid.scrollLeft,inside=grid.contains(document.activeElement)&&document.activeElement!==grid;
  table.append(thead,body);grid.replaceChildren(table);grid.scrollTop=top;grid.scrollLeft=left;if(inside)grid.focus({preventScroll:true})
 }

 // list : fiches du relevé affiché. site : ajoute la majorité du site du premier poste.
 function open(list,{site=false}={}){
  const all=hosts(),kept=[...new Set(list)].filter(h=>all.includes(h)).slice(0,site?3:4);
  if(window.wxFeatures?.can('compare')===false||document.querySelector('dialog[open]')||kept.length<(site?1:2))return false;
  if(site&&!siteOf(kept[0]))return false;
  state=kept.map(column);if(site)state.push(siteColumn(kept[0]));
  view='identity';only=true;field.value='';dialog.showModal();draw();grid.focus();return true
 }
 for(const event of ['wxClear','wxLogout','wxData'])window.addEventListener(event,close);
 window.addEventListener('wxReads',()=>{if(rest.length)setTimeout(more)});
 window.addEventListener('wxExtended',draw);

 const G={icon:'menu',group:'Suivi',effect:'read',feature:['compare']},known=h=>hosts().includes(h);
 window.wxGestes.add('host','compareSite',{...G,title:'Comparer à son site…',words:['comparer'],shown:known,
  reason:h=>!siteOf(h)?'Aucun site connu pour ce poste.':mates(h).length<ENOUGH?'Le site compte trop peu de postes pour une majorité.':'',run:h=>open([h],{site:true})});
 window.wxGestes.add('host','compareTwins',{...G,title:'Comparer les fiches au même UUID…',shown:h=>known(h)&&twins(h).length>1,run:h=>open([h,...twins(h)])});
 window.wxComparaison=Object.freeze({open})
})();
