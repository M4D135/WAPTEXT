;(()=>{
 'use strict';
 // Dossier de sortie : ce qui est connu d’un seul poste avant de le retirer, ligne par ligne, avec l’écran où le
 // vérifier. Lecture seule : rien ne se supprime d’ici, ni dans WAPT ni dans l’annuaire, et rien ne le propose.
 const S=window.wxSortie,clean=v=>String(v??'').trim(),lower=v=>clean(v).toLowerCase(),dns=v=>lower(v).replace(/\.$/,'');
 const box=(css,...nodes)=>{const n=el('div',css);n.append(...nodes);return n};
 const id=(key,n)=>{n.id='so'+key;return n};
 const run=(text,im,fn,css='outline')=>{const b=button(text,im,css,()=>{if(!locked())fn()});b.type='button';return b};
 const can=key=>window.wxFeatures?.can(key)!==false;
 document.head.append(el('style','',[
 '#soDialog{width:min(960px,calc(100vw - 20px));max-width:calc(100vw - 20px);max-height:calc(100vh - 24px)}#soDialog .dialog-content{padding:18px 22px;gap:11px}#soDialog h2{font-size:19px;margin:0;overflow-wrap:anywhere}#soDialog .between{flex-wrap:wrap;gap:8px 14px}#soDialog button{min-height:32px;font-size:12.5px;padding:6px 10px}#soDialog small{font-size:12.5px;line-height:1.5}',
 '#soSheet{overflow:auto;max-height:calc(100vh - 262px);min-height:140px;border:1px solid var(--line);border-radius:10px}#soSheet table{border-collapse:collapse;width:100%;font-size:13px;text-align:left}#soSheet :is(th,td){padding:7px 11px;border-bottom:1px solid var(--line);vertical-align:middle;overflow-wrap:anywhere}#soSheet tr:last-child>*{border-bottom:0}#soSheet tbody th{font-weight:600;color:var(--secondary);width:180px}#soSheet td small{display:block;color:var(--secondary)}#soSheet td:last-child{width:1%;white-space:nowrap}#soSheet td:last-child button{min-height:28px;padding:3px 9px}',
 '#soSheet thead th{position:sticky;top:0;z-index:1;background:var(--wx-soft);font-size:12px}#soSheet tr[data-state=warn] td:nth-child(2){color:var(--wx-warn);font-weight:600}#soSheet tr[data-state=warn] small{font-weight:400}#soSheet tr[data-state=unknown] td:nth-child(2){font-style:italic;color:var(--secondary)}#soSheet tr[data-state=unknown] small{font-style:normal}@media(max-width:640px){#soSheet tbody th{width:110px}}'
 ].join('\n')));

 // Ce qui a été lu reste lu tant que le relevé du parc ne change pas. La fenêtre fermée ne garde rien à l’écran.
 let file=null;
 const hosts=()=>wxSource.current()?.hosts||[];
 // Écran où chaque ligne se vérifie, et la fonction qui permet de le couper.
 const VIEWS={
  Postes:['Postes','Postes',h=>wxPostes.focus([h],'Dossier de sortie')],
  Résumé:['Résumé','Accueil'],Matériel:['Matériel','Inventaire'],Paquets:['Paquets','packages'],'File et journaux':['File et journaux','tracking'],Utilisateurs:['Utilisateurs','relations'],Annuaire:['Annuaire','Annuaire'],
  Laps:['Windows LAPS','Laps',h=>{if(wxSource.selectTarget(h))show('Laps')}]
 };
 function follow(key){
  const h=file.host,[name,,go]=VIEWS[key];dialog.close();
  if(!hosts().includes(h)){notice('Ce poste n’est plus dans le relevé affiché. Actualisez le parc.','warn');return}
  if(go)go(h);else window.wxFiche.open(h,name)
 }
 // Le relevé du parc peut dater de plusieurs heures : la date la plus récente des deux lectures compte.
 const latest=(...list)=>list.map(v=>[v,window.wxFormat.instant(v)?.time]).filter(v=>Number.isFinite(v[1])).sort((a,b)=>b[1]-a[1])[0]?.[0]??list[0];
 const facts=()=>{
  const {host:h,card,adError,stock}=file,serial=stock?clean(stock.tree?.host_info?.serial_nr):null,wapt=stock?.tree?.wapt||{},hushed=window.wxPostes?.masked?.()===true;
  return S.build({host:{...h,contact:latest(h.contact,stock?.contact,wapt.last_seen_on),inventory:latest(h.inventory,stock?.inventory),reachable:window.wxFormat.state(wapt.reachable||h.reachable,'reach').tone==='ok',...(hushed&&clean(h.user)?{user:'Masqué'}:{})},hardware:stock?.tree?.host_info||null,ad:card,adError,queue:stock?.queue||null,
   warranty:window.wxGaranties?.known(h,serial),note:!window.wxCarnet?.loaded()?undefined:(n=>n&&{label:window.wxCarnet.label(n.label),text:n.text})(window.wxCarnet.of('host',h.uuid))})
 };

 const dialog=id('Dialog',el('dialog')),NAME='Dossier de sortie',title=id('Title',el('h2','',NAME)),said=id('Said',el('small')),sheet=id('Sheet',el('div')),told=id('Told',el('small'));
 dialog.setAttribute('aria-labelledby','soTitle');dialog.setAttribute('aria-describedby','soSaid');for(const n of [said,told])n.setAttribute('role','status');
 sheet.tabIndex=0;sheet.setAttribute('role','region');sheet.setAttribute('aria-label','Données du poste');
 const stockRead=id('Stock',run('Lire l’inventaire','inventory',()=>readStock())),cardRead=id('Card',run('Lire l’annuaire','tree',()=>readCard()));cardRead.dataset.view='Annuaire';
 const save=id('Save',run('Enregistrer le dossier…','download',()=>{
  const [columns,...rows]=S.table(facts());
  send('ExportTable',{columns,rows},{direct:true,reply:r=>{told.textContent=r.ok?r.data?.message||'Fichier enregistré.':r.error||'Enregistrement impossible.';notice(told.textContent,r.ok?'ok':'warn')}})
 }));
 dialog.append(box('dialog-content stack',box('between',box('fill',title,said),run('Fermer','close',()=>dialog.close())),el('small','','Lecture seule. Vérifiez chaque ligne, puis passez à votre procédure de retrait. Rien ne se supprime depuis ce dossier.'),
  box('actions',stockRead,cardRead),sheet,box('between',box('fill',el('small','',S.PRIVATE+'.'),told),save)));
 document.body.append(dialog);
 dialog.addEventListener('close',()=>{if(!dialog.open){sheet.replaceChildren();title.textContent=NAME;said.textContent=told.textContent=''}});
 function forget(){file=null;if(dialog.open)dialog.close()}

 function read(key,start,take){
  if(file.busy.has(key))return;
  const mine=file;file.busy.add(key);
  if(!start((got,why)=>{mine.busy.delete(key);if(file===mine)take(got,why);draw()},()=>file===mine)){mine.busy.delete(key);take(null,'La lecture n’a pas pu démarrer.')}
  draw()
 }
 const readStock=()=>read('stock',(done,mine)=>window.wxFiche.readInventory(file.host,done,mine),(got,why)=>{
  file.stockError=got?'':why;if(got)file.stock={...got,queue:window.wxInventory.queued(got)}
 });
 // Une lecture refusée après une autre garde la première, avec la raison du refus.
 const readCard=()=>read('card',(done,mine)=>window.wxFiche.readObject(file.host,dns(file.host.fqdn)||lower(file.host.name),said,done,mine),(got,why)=>{file.adError=got?'':why;if(got)file.card=got});
 function draw(){
  if(!file||!dialog.open)return;
  const f=facts(),table=el('table'),head=el('tr'),thead=el('thead'),body=el('tbody'),busy=file.busy;
  title.textContent=f.title;said.textContent=busy.size?'Lecture en cours…':[f.verdict,file.stockError&&'Inventaire · '+file.stockError,file.adError&&'Annuaire · '+file.adError].filter(Boolean).join(' · ');
  for(const [b,key,had,name] of [[stockRead,'stock',file.stock,'l’inventaire'],[cardRead,'card',file.card,'l’annuaire']]){b.disabled=busy.has(key);b.dataset.why='La lecture est en cours.';b.lastElementChild.textContent=(had?'Relire ':'Lire ')+name}
  cardRead.hidden=!can('Annuaire');save.hidden=!can('tableExport');
  for(const text of ['Donnée','Valeur','Vérifier']){const th=el('th','',text);th.scope='col';head.append(th)}
  thead.append(head);table.setAttribute('aria-label','Dossier de sortie');
  for(const r of f.rows){
   const tr=el('tr'),th=el('th','',r.label),td=el('td','',r.value),go=el('td');th.scope='row';tr.dataset.key=r.key;tr.dataset.state=r.state;if(r.hint)td.append(el('small','',r.hint));
   const [name,feature]=VIEWS[r.view];if(can(feature)){const b=run(name,'right',()=>follow(r.view),'link');b.setAttribute('aria-label',r.label+' : ouvrir '+name);go.append(b)}
   tr.append(th,td,go);body.append(tr)
  }
  const top=sheet.scrollTop,inside=sheet.contains(document.activeElement);table.append(thead,body);sheet.replaceChildren(table);sheet.scrollTop=top;if(inside)sheet.focus({preventScroll:true})
 }
 function open(h){
  if(!can('exitFolder')||!hosts().includes(h)||wxUuid.audit(wxSource.current()).reasons.has(h)||document.querySelector('dialog[open]'))return false;
  if(file?.host!==h){
   const had=window.wxFiche.data(),own=had.host===h;
   // Ce que la fiche ouverte vient de lire sert tout de suite.
   file={host:h,card:own?had.card:null,stock:own&&had.inventory?{...had.inventory,inventory:had.inventory.at}:null,adError:'',stockError:'',busy:new Set()}
  }
  dialog.showModal();draw();sheet.focus();if(!file.stock)readStock();return true
 }
 for(const event of ['wxClear','wxLogout','wxData'])window.addEventListener(event,forget);
 for(const event of ['wxNotes','wxWarranties'])window.addEventListener(event,draw);
 window.wxGestes.add('host','exitFolder',{title:'Préparer un retrait…',icon:'logs',group:'Suivi',effect:'read',words:['retrait','sortie'],feature:['exitFolder'],shown:h=>hosts().includes(h),
  reason:h=>wxUuid.audit(wxSource.current()).reasons.has(h)?'UUID à vérifier dans Postes avant de préparer un retrait.':'',run:open});
 window.wxDossier=Object.freeze({open})
})();
