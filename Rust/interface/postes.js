;(()=>{
 'use strict';
 // Postes : le relevé du parc, son tableau, la sélection et ce qu’on en fait.
 // La recherche vit dans filtres.js, le tableau dans tableau.js, les règles du parc dans champs.js.
 const root=document.getElementById('machines');
 if(!root||root.dataset.ready)return;
 const {node,box,identified,action,input,symbol,compare,num}=window.wxFiltres.ui;
 const {fold}=window.wxRecherche,format=window.wxFormat,clean=v=>String(v??'').trim();
 const can=key=>window.wxFeatures?.can(key)!==false;
 // Vérifier la destination avant de changer la sélection ou le poste cible.
 const accessible=(...keys)=>keys.every(can)||window.wxFeatures.deny();
 root.append(node('style','',[
 '#machines{font-variant-numeric:tabular-nums}#machines .pc-desk{padding:10px 13px 12px;gap:7px;min-width:0}#machines .pc-desk button{font-size:12px;padding:5px 8px;min-height:31px}',
 '#machines .pc-bar{display:flex;flex-wrap:wrap;align-items:center;gap:7px;min-width:0}#machines .pc-results{min-width:0;gap:7px}',
 '#machines .pc-source{container:pcsource/inline-size;gap:6px;min-width:0}#machines .pc-source small{flex:1 1 200px;min-width:0;font-size:12px;overflow-wrap:anywhere;color:var(--secondary)}',
 // La date du relevé étendu se raccourcit avant de pousser un bouton. Le rappel des noms masqués prend la place de libellés, pour garder une rangée.
 '#machines .pc-source .wx-extended{flex:1 1 150px;max-width:max-content}#machines .pc-source .wx-extended small{flex:1 1 0;white-space:nowrap;overflow-wrap:normal}@container pcsource (max-width:830px){#machineImport span{display:none}}@container pcsource (max-width:1000px){.wx-extended{min-height:36px}}',
 ...[['#machineTarget span',1060,'display:none'],['#machineImport span',950,'display:none'],['.wx-extended button span',950,'display:none'],['.wx-extended',950,'flex-basis:75px']].map(([what,width,rule])=>'@container pcsource (max-width:'+width+'px){#machines .pc-source:has(#machineHushed:not([hidden])) '+what+'{'+rule+'}}'),
 '#machines .pc-hushed{display:flex;align-items:center;gap:4px;padding:1px 3px 1px 10px;border-radius:8px;background:var(--wx-amber,#fff5e3);color:var(--wx-warn,#83470c);font-size:12px;font-weight:600}#machines .pc-hushed[hidden]{display:none}#machines .pc-favorite{color:var(--wx-4,#c98a12)}',
 '#machineScope{padding:2px 6px 2px 10px;border-left:3px solid var(--blue);border-radius:5px;background:var(--wx-soft,#eff6ff);color:var(--ink);font-size:13px;gap:8px}',
 '#machineScope .pc-scope-name{flex:1;min-width:120px;overflow-wrap:anywhere}#machineScope small{font-size:12px}#machines #machineScope button{padding:6px 9px}',
 '#machines .field span{font-size:10px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;letter-spacing:.4px}',
 '#machines select,#machines input[type=number]{font-size:12px;padding:6px 4px;min-height:32px;text-overflow:ellipsis}',
 '#machines .pc-count{font-size:13px;white-space:nowrap}#machines .pc-count strong{font-size:15px;color:var(--blue)}#machinePosition{font-size:12px;color:var(--secondary);margin-right:auto;white-space:nowrap}',
 '#machines .pc-icons{display:flex;gap:2px}#machines .pc-icons button{width:31px;padding:0;background:none;border-color:transparent;color:var(--secondary)}#machines .pc-icons button:hover:enabled,#machineMask[aria-pressed=true]{color:var(--blue);background:var(--wx-hover)}#machines .pc-icons svg{width:16px;height:16px}',
 // La sélection et ses gestes restent sous la main quand la page défile, comme l’en-tête du tableau.
 '#machines .pc-tools{padding:3px 5px 3px 10px;background:var(--wx-soft,#eff6ff);border:1px solid var(--line);border-radius:8px;position:sticky;top:-13px;z-index:5}#machines .pc-tools .pc-states{font-size:12px;color:var(--secondary);margin-right:auto}',
 // Quand la place manque, ces boutons gardent leur icône et leur nom au survol. Chaque barre tient sur une rangée, quoi qu’on
 // coche ou filtre : une rangée de plus ferait bouger le tableau sous la souris. Le choix par pages prend plus de place.
 '#machines .pc-line{container:pcline/inline-size}@container pcline (max-width:560px){#machinePosition{margin-right:0}}',
 ...[['',1030,970,800],['.pc-line:has(#machinePage:not([hidden])) ',1260,1200,1030]].flatMap(([pages,...widths])=>['.pc-tally',':is(#machineBatches,#machineLayout) span','#machineAll span'].map((what,i)=>'@container pcline (max-width:'+widths[i]+'px){#machines '+pages+what+'{display:none}}')),
 '#machines .pc-tools{container:pctools/inline-size}@container pctools (max-width:1400px){:is(#machineClear,#machineCompare,#machinePing,#machineSeries) span{display:none}}@container pctools (max-width:1000px){:is(#machinePesto,#machineWads) span{display:none}}@container pctools (max-width:840px){#machineWindows span{display:none}}',
 '#machines .pc-desk>.note.warning{padding:5px 9px;container:pcnote/inline-size}#machines .pc-few{display:none}@container pcnote (max-width:960px){#machines .pc-many{display:none}#machines .pc-few{display:inline}.uuid-alert{gap:3px 4px}}#machines .pc-hint{padding:8px 11px;background:var(--wx-amber,#fff5e3);color:var(--wx-warn,#83470c);border-radius:8px;font-size:12px}',
 '#machineLayoutPanel{border:1px solid var(--line);border-radius:10px;background:var(--wx-soft,#f1f7ff);padding:10px 12px;gap:9px}#machineLayoutPanel .tw-columns ol{grid-template-columns:repeat(auto-fill,minmax(192px,1fr));gap:1px 14px}#machines #machineLayoutPanel li button{min-height:24px;padding:0 6px}#machineLayoutPanel .field{display:flex;align-items:center;gap:7px}#machineLayoutPanel .field span{font-size:12px}#machineLayoutPanel select{width:auto}',
 '#machines :is(#machineBatches,#machineReview,#machineLayout)[aria-expanded=true]{background:var(--wx-hover,#deedff);color:var(--blue);border-color:var(--blue)}',
 '#machineBatchPanel{border:1px solid var(--line);border-radius:11px;background:var(--wx-soft,#f1f7ff);padding:13px;gap:10px;color:var(--ink)}',
 '#machineBatchPanel small{color:var(--secondary);font-size:12px;line-height:1.55}#machineBatchPanel strong{font-size:13px}',
 '#machineReviewList{max-height:215px;overflow:auto;scrollbar-width:thin;border:1px solid var(--line);border-radius:9px;background:var(--surface)}',
 '#machineReviewList .pc-bar{padding:5px 10px}#machineReviewList .pc-bar+.pc-bar{border-top:1px solid var(--line)}',
 '#machineReviewList span:first-child{flex:1;overflow-wrap:anywhere;min-width:95px;font-size:12px}#machineReviewList .pc-away{color:var(--wx-warn,#90530c)}',
 '#machineReviewBox{gap:7px}#machineReviewBox input{font-size:12px;padding:7px 10px;flex:1;min-width:min(185px,100%)}#machineWaves:empty{display:none}',
 '#machines .pc-split{display:flex;gap:10px;min-width:0;align-items:stretch}#machines .pc-split>.tw{flex:1;min-width:0}',
 '#machines .tw table button.link{min-height:20px;border:0;padding:0;max-width:100%;color:var(--blue);font-size:12px}#machines .tw table button.link span{overflow:hidden;text-overflow:ellipsis}#machines table button:focus-visible{outline-offset:0}',
 '#machines .pc-active{color:var(--teal);font-weight:600}#machines .pc-off,#machines .pc-unknown{color:var(--secondary)}#machines .pc-unknown{font-style:italic}#machines td small{color:var(--secondary);font-size:11px}',
 '#machines td.pc-uuid-issue small{display:block}#machines span.pc-uuid-issue,#machines .pc-gap{color:var(--wx-warn,#90530c)}#machines tr[data-target]>td{background:var(--wx-hover)}#machines tr[data-target]>td:nth-child(2){font-weight:700;box-shadow:inset 3px 0 var(--teal),1px 0 var(--line)}',
 '#machines td .tag{font-size:11.5px;padding:2px 7px;display:inline-block;vertical-align:middle;overflow:hidden;text-overflow:ellipsis}#machines .wx-state i{font-style:normal;font-weight:700}',
 ...[['ok','teal','teal-soft'],['warn','wx-warn','wx-amber,#fff0d3'],['bad','danger','wx-red,#fceaf0'],['run','wx-accent','wx-soft']].map(([tone,ink,back])=>'#machines .wx-state[data-tone='+tone+']{color:var(--'+ink+');background:var(--'+back+')}'),
 '#machineCompare:enabled{background:var(--wx-hover,#eaf1ff);color:var(--blue);border-color:var(--blue)}#machineComparison{width:min(1120px,calc(100vw - 28px));max-width:calc(100vw - 28px);font-variant-numeric:tabular-nums}',
 '#machineComparison .dialog-content{padding:18px;gap:12px}#machineComparison .pc-diffbar{padding:8px 11px;background:var(--wx-soft,#edf4ff);border-radius:9px;color:var(--ink);font-size:12px}',
 '#machineComparison .pc-diffbar small{font-size:12px}#machineComparison .pc-diffbar label{font-weight:600;cursor:pointer}',
 '#machineComparison .pc-compare-grid{overflow:auto;max-height:calc(88vh - 150px);border:1px solid var(--line);border-radius:11px;background:var(--surface)}',
 '#machineComparison table{table-layout:fixed;border-collapse:separate;border-spacing:0;width:100%;font-size:13px;text-align:left}',
 '#machineComparison td,#machineComparison th{padding:9px 12px;overflow-wrap:anywhere;border-bottom:1px solid var(--line);background:var(--surface);color:var(--ink);vertical-align:middle}',
 '#machineComparison th{font-size:12px;background:var(--wx-soft,#f4f8ff);color:var(--secondary);font-weight:600}#machineComparison th:first-child{width:142px;position:sticky;left:0;z-index:1;box-shadow:1px 0 var(--line)}',
 '#machineComparison thead th{position:sticky;z-index:2;top:0;background:var(--wx-raised,#eaf1fe);color:var(--ink);font-size:13px;box-shadow:0 1px var(--line)}',
 '#machineComparison thead th:first-child{z-index:3}#machineComparison button.link{font-size:12px;min-height:24px;padding:3px 0;white-space:normal}',
 '#machineComparison thead strong{display:block;font-size:14px}#machineComparison tbody tr:last-child>*{border-bottom:0}',
 '#machineComparison tr.pc-different th{border-left:3px solid var(--wx-4,#d69631);background:var(--wx-amber,#fff6e6);color:var(--wx-warn,#885209);padding-left:9px}',
 '#machineComparison td.pc-delta{font-weight:600;color:var(--wx-warn,#824c05);background:var(--wx-amber,#fff7e8)}#machineComparison .pc-none{text-align:center;padding:20px}',
 '#machineComparison td.pc-missing{color:var(--secondary);font-weight:400;font-style:italic}#machineComparison .pc-uuid td{font:12px Consolas,monospace}',
 '@media(max-width:670px){#machineComparison .dialog-content{padding:12px;gap:8px}#machineComparison h2{font-size:17px}#machineComparison th:first-child{width:105px}#machineComparison td,#machineComparison th{padding:8px}#machineComparison .pc-compare-grid{max-height:calc(86vh - 165px)}}',
 '@media(max-width:660px){#machines .pc-desk{padding:9px}}'
 ].join('\n')));

 // Le relevé étendu appartient à un autre écran. Tant qu’il n’est pas lu, ses critères le disent.
 const champs=window.wxChamps.create({wide:()=>window.wxEtendu||null}),columns=[...champs.columns,...champs.extras];
 // scope : le groupe ouvert depuis un autre écran. filtered : la vue, dans l’ordre du tableau.
 let snapshot=null,rows=[],filtered=[],found=new Set(),scope=null,fresh=null,preserveOnReturn=false,identities=null;
 // Identité locale à la réponse. Deux fiches de même nom restent distinctes.
 const selected=new Set(),watchers=[],scopeRows=()=>scope?.rows||rows;
 const tell=what=>{for(const fn of watchers)fn(what)};

 // --- Bandeau, recherche et groupe ouvert
 const stamp=node('small'),warning=node('div','note warning');
 const refresh=action('Refresh','Charger les postes','rotate','',()=>{
  window.wxSource.hosts(data=>{if(data!==snapshot)load(data)},true)
 });
 const importNames=action('Import','Importer des noms','upload','link',()=>{
  if(!locked()&&accessible('names'))toggleNames($('Liste').hidden)
 });
 importNames.title='Importer des noms';importNames.setAttribute('aria-controls','Liste');importNames.setAttribute('aria-expanded','false');
 const hushedNote=identified(box('pc-hushed',node('span','','Adresses et utilisateurs masqués'),action('Unmask','Afficher','','link',()=>hush(false))),'Hushed');hushedNote.hidden=true;hushedNote.setAttribute('role','status');
 const banner=box('pc-bar pc-source',stamp,hushedNote,window.wxEtendu.button(),importNames,refresh);
 const filters=window.wxFiltres.create({champs,rows:scopeRows,changed:apply,ready:()=>!!snapshot,scope:()=>scope,secret:key=>secret(key),restore:to=>{scope=to;showScope()},
  leave:()=>grid.focus(),columnsPanel:key=>{if(key)grid.showColumn(key,false);else{expand(layoutBtn,layoutPanel,true);layoutPanel.querySelector('button,input')?.focus()}}});
 const scopeName=identified(node('strong','pc-scope-name'),'ScopeName'),scopeCount=node('small');
 const scopeBar=identified(box('between',window.icon('fleet'),scopeName,scopeCount,
  action('AllHosts','Revenir au parc complet','close','outline',()=>setScope(null,preserveOnReturn))),'Scope');
 scopeBar.setAttribute('role','status');

 // --- Tableau
 const total=identified(node('div','pc-count'),'Count'),position=identified(node('span'),'Position'),blank=node('div','pc-blank');
 position.title='Lignes visibles dans le tableau';
 let target=null,following=false,hushed=false,topRow=0;
 // Favoris de la session, tenus par vues.js. Ils passent en tête de la liste, quel que soit le tri.
 const starred=new Set();
 // Adresses et comptes masqués pour un partage d’écran : à l’écran, à la copie, à l’export et à l’impression.
 const PRIVATE=['ip','user'],secret=key=>hushed&&PRIVATE.includes(key);
 const domains={status:'host',audit:'audit'},dates=['contact','inventory'],extras=champs.extras.map(c=>c.key);
 const cells={
  name(r,td){
   const b=action('',r.name||'Sans nom','','link pc-name',()=>{});b.title=r.fqdn||r.name;
   if(starred.has(r)){const s=node('span','pc-favorite','★ ');s.title='Favori de la session';s.setAttribute('aria-label',s.title);td.append(s)}
   td.append(b);
   const issue=!scope?.reason&&identities?.reasons.has(r.host)&&window.wxUuid.describe(identities,r.host);
   if(issue){const mark=node('span','pc-uuid-issue',' ⚠');mark.title=issue;mark.setAttribute('aria-label',issue);td.append(mark)}
  },
  user(r,td){
   if(!Array.isArray(r.host.relationUsers)||!r.host.relationUsers.length){plain(r,td,'user');return}
   const b=action('',shown(r,'user')||'Comptes','','link pc-account',()=>{
    if(!accessible('Accueil','relations'))return;
    if(window.wxSource.selectTarget(r.host)){window.show('Accueil');window.wxFiche.showUsers()}
   });
   b.title='Utilisateurs du poste · '+(shown(r,'user')||r.name);td.append(b)
  },
  reachable(r,td){td.textContent=r.reachable||'Inconnu';td.className=r.reachable==='Joignable'?'pc-active':r.reachable?'pc-off':'pc-unknown'},
  site(r,td){
   plain(r,td,'site');
   td.title=[r.site,r.siteName,r.nameSite&&'Nom · '+r.nameSite,r.siteOrigin,r.siteIssue,r.ouSite&&'OU · '+r.ouSite,r.adsite&&'AD · '+r.adsite].filter(Boolean).join(' / ');
   if(r.nameSite&&r.nameSite!==r.site)td.append(node('small','',' ('+r.nameSite+')'));
   if(r.siteIssue)td.append(node('span','pc-gap',' ⚠'))
  }
 };
 const SMALL={disk:['disk','plein'],memory:['memory','faible'],age:['age','ancien']};
 const shown=(r,key)=>secret(key)&&r[key]?'Masqué':r.text(key);
 const plain=(r,td,key)=>{const t=shown(r,key);td.textContent=t||'–';if(t)td.title=t};
 for(const k of dates)cells[k]=(r,td)=>td.append(format.dateNode(r.host[k]));
 // Une mesure dit toujours d’où elle vient. Sans relevé étendu, la case reste vide et le dit aussi.
 for(const k of extras)cells[k]=(r,td)=>{
  const t=r.text(k),w=champs.measure(r);td.textContent=t||'–';if(k==='support'&&champs.support(r).level==='ended'||t&&SMALL[k]&&champs.marked(r,...SMALL[k]))td.classList.add('pc-gap');
  td.title=!champs.wideAt()?'Relevé étendu non lu.':!w?'Ce poste n’est pas dans le relevé étendu.':[t||'WAPT ne donne pas cette information pour ce poste.',k==='age'&&window.wxAnalyses.aged(w)?.source,k==='support'&&champs.support(r).reason,k==='pending'&&Array.isArray(w.pending)&&w.pending.join(', '),clean(w.measured)&&'Mesuré le '+format.date(w.measured,{relative:false})].filter(Boolean).join('\n')
 };
 for(const [k,domain] of Object.entries(domains))cells[k]=(r,td)=>{if(r[k])td.append(format.stateNode(r.host[k],domain));else td.textContent='–'};
 // Colonnes affichées tant que rien n’a été choisi : ce qu’un technicien lit d’abord. Les autres restent à un clic.
 const first=['name','site','status','version','reachable','contact','user','ip','os','audit','ou','model','inventory'];
 const sets=[['Essentiel',['name','site','status','reachable','contact','user','ip','version']],['Réseau',['name','ip','site','reachable','contact','fqdn','adsite']],
  ['Sites',['name','site','nameSite','ouSite','siteOrigin','siteIssue','siteName','siteTown','serviceCode','ou']],['Système et inventaire',['name','os','model','version','status','audit','inventory','uuid']],
  ['Matériel',['name','site','model','cpu','memory','disk','age','serial','boot']],['Windows',['name','site','os','build','support','pending','boot','contact']],
  ['Tout',columns.map(c=>c.key)]];
 const grid=window.wxTableau.create({
  id:'machine',label:'Postes WAPT',remember:true,tie:'name',sort:{key:'name',order:1},first:r=>starred.has(r),tunable:()=>can('tableLayout'),
  columns:[...columns.map(c=>({key:c.key,title:c.title,help:window.wxDefinitions?.colonne?.(c.key)||c.help,pinned:c.key==='name',hidden:!first.includes(c.key),
    value:r=>r.at(c.key),text:r=>shown(r,c.key),cell:cells[c.key]||((r,td)=>plain(r,td,c.key)),
    sample:dates.includes(c.key)?'30/12/2026 23:59 · il y a 59 min':domains[c.key]?'✓ À mettre à jour...':c.key==='reachable'?'Joignable':c.key==='boot'?'30/12/2026 23:59':undefined,extra:c.key==='site'?34:c.key==='name'?14:0})),
   {key:'uuidIssue',title:'Contrôle UUID',only:()=>!!scope?.reason,text:r=>window.wxUuid.describe(identities,r.host),cell(r,td){
    td.className='pc-uuid-issue';td.textContent=window.wxUuid.describe(identities,r.host);
    if(r.fqdn&&fold(r.fqdn)!==fold(r.name))td.append(node('small','',r.fqdn));
    if(r.uuid)td.append(node('small','',r.uuid))
   }},{key:'follow',title:'Motif',help:'Pourquoi ce poste est à recontacter.',only:()=>following,sample:'Hors ligne · contact il y a 12 mois · inventaire il y a 12 mois',value:r=>r.contact,text:r=>window.wxChamps.followReason(r)},
   // La mesure qui a servi à filtrer se lit dans la liste, même si sa colonne est masquée.
   ...champs.extras.map(c=>({key:'used-'+c.key,title:c.title,help:c.help,only:()=>grid.layout.hidden.includes(c.key)&&filters.result.conditions.some(q=>q.key===c.key),
    value:r=>r.at(c.key),text:r=>shown(r,c.key),cell:(r,td)=>(cells[c.key]||plain)(r,td,c.key),sample:c.key==='boot'?'30/12/2026 23:59':undefined}))],
  groups:[{key:'site',value:r=>r.site,label:(k,list)=>[k,list.find(r=>r.siteName)?.siteName].filter(Boolean).join(' · ')},{key:'ou',value:r=>r.ou},{key:'model',value:r=>r.model}],
  rowLabel:r=>r.name||'Sans nom',keepHead:()=>rows.length>0,empty:()=>{window.wxVide.into(blank,snapshot?vacancy():null);return blank},
  check:{allowed:r=>!!r.name,has:r=>selected.has(r),change:(list,on)=>modify(()=>{for(const r of list)if(on)selected.add(r);else selected.delete(r)})},
  heading:(key,th)=>filters.heading(key,th),
  // Aperçu ouvert, un clic dans la ligne y montre le poste. Le nom, le double-clic et Entrée ouvrent toujours la fiche.
  open:(r,e)=>{if(!e.target?.closest?.('.pc-account')&&!locked()&&(e.type!=='click'||!split.dataset.aside||e.target.closest('.pc-name')))window.wxSource.open(r.host)},
  decorate(r,tr){
   window.wxActions?.bind(tr,r.host);
   const issue=identities?.reasons.get(r.host);if(issue)tr.dataset.uuidIssue=issue;
   if(r===target)tr.dataset.target='1';
   tr.ondblclick=e=>{if(split.dataset.aside&&!e.target.closest('button,input')&&!locked())window.wxSource.open(r.host)}
  },
  onSort:()=>sync(),onCopy:list=>copy(list),onShape:layoutChanged,onActive:r=>tell({active:r}),onAside:(r,on)=>tell({aside:on,row:r}),
  onPosition:({first,last,total})=>{topRow=Math.max(0,first-1);const t=total?num(first)+' à '+num(last)+' sur '+num(total):'';if(position.textContent!==t)position.textContent=t}
 });

 // --- Barre des résultats
 const add=action('All','Tout sélectionner','ok','soft',()=>modify(()=>{for(const r of filtered)if(r.name)selected.add(r)}));
 add.title='Sélectionner tous les résultats, visibles ou non';add.setAttribute('aria-label','Tout sélectionner');
 const layoutBtn=action('Layout','Colonnes','settings','outline',()=>expand(layoutBtn,layoutPanel,layoutPanel.hidden));
 const grouping=identified(node('select'),'GroupBy','Grouper les lignes');
 for(const [k,t] of [['','Aucun groupe'],['site','Site métier'],['ou','Unité'],['model','Modèle']])grouping.add(new Option(t,k));
 grouping.onchange=()=>grid.groupBy(grouping.value);
 const groupField=node('label','field');groupField.append(node('span','','Grouper par'),grouping);
 const presets=box('pc-bar',node('strong','','Jeux prêts'),...sets.map(([title,keys])=>{
  const b=action('',title,'','outline',()=>grid.setLayout({...grid.layout,order:[...keys,...columns.map(c=>c.key).filter(k=>!keys.includes(k))],hidden:columns.map(c=>c.key).filter(k=>!keys.includes(k)),widths:{}}));
  b.dataset.set=keys.join();return b
 }));
 const fitted=action('Widths','Largeurs automatiques','','link',()=>grid.resetWidths());
 const picker=grid.columnPanel(),layoutPanel=identified(box('stack',presets,picker,box('pc-bar',groupField,picker.lastElementChild,fitted)),'LayoutPanel');layoutPanel.hidden=true;
 function layoutChanged(){
  const {hidden,group,order,widths}=grid.layout,seen=order.filter(k=>!hidden.includes(k)).join();
  const tally=' · '+(columns.length-hidden.length)+' sur '+columns.length;
  layoutBtn.lastElementChild.replaceChildren('Colonnes',node('span','pc-tally',tally));layoutBtn.title='Colonnes'+tally;layoutBtn.setAttribute('aria-label',layoutBtn.title);
  grouping.value=group;fitted.hidden=!Object.keys(widths).length;
  for(const b of presets.querySelectorAll('[data-set]'))b.setAttribute('aria-pressed',String(b.dataset.set===seen))
 }
 const copyBtn=identified(action('Copy','','copy','',()=>copy(lines())),'','Copier les lignes'),csvBtn=identified(action('Export','','download','',exportCsv),'','Exporter en CSV'),
  printBtn=identified(window.wxImpression.source('Postes',paper,''),'Print','Imprimer');
 const hushBtn=identified(action('Mask','','','',()=>hush(!hushed)),'','Masquer les adresses et les utilisateurs');
 hushBtn.prepend(symbol('scan','M3 3L21 21M10.6 5.1A10 10 0 0 1 21.5 12A13 13 0 0 1 18.4 15.9M6.2 6.6A13 13 0 0 0 2.5 12A10 10 0 0 0 15.4 18.4M9.9 9.9A3 3 0 0 0 14.1 14.1'));
 function hush(on){
  hushed=on&&can('hostPrivacy');hushedNote.hidden=!hushed;hushBtn.setAttribute('aria-pressed',String(hushed));
  filters.close();clearComparison();grid.setView(filtered,{keep:true});filtered=grid.view;tell({mask:true})
 }
 let tuned=can('tableLayout');
 window.addEventListener('wxFeaturesChanged',()=>{
  if(hushed&&!can('hostPrivacy'))hush(false);
  if(tuned!==can('tableLayout')){tuned=!tuned;grid.update()}
 });
 // Les postes cochés s’il y en a dans la vue, sinon toute la vue. Ordre et colonnes sont ceux du tableau.
 const lines=()=>{const picked=filtered.filter(r=>selected.has(r));return picked.length?picked:filtered};
 const lineCount=list=>format.plural(list.length,'ligne');
 function copy(list){
  if(!list.length||!snapshot||!accessible('tableCopy'))return;
  send('Copy',{text:grid.text(list)},{direct:true,reply:r=>notice(r.ok?lineCount(list)+(list.length>1?' copiées':' copiée')+' avec les colonnes affichées.':r.error,r.ok?'ok':'error')})
 }
 function exportCsv(){if(snapshot&&filtered.length&&accessible('tableExport'))send('ExportTable',grid.matrix(lines()))}
 // La feuille reprend les colonnes, l’ordre et les critères affichés. L’aperçu s’ouvre avant l’imprimante.
 function paper(){
  const list=lines(),all=scopeRows().length;
  if(!snapshot||!list.length)return null;
  // Un état absent de toute la liste est inconnu, pas nul. Donné par une partie des postes, le total dit laquelle.
  const tally=(title,key,name)=>{
   const told=list.map(r=>format.state(r[key],domains[key]||'reach')).filter(s=>s.tone!=='none');
   return [title,told.length?told.filter(s=>s.text===name).length:null,told.length&&told.length<list.length?'sur '+format.plural(told.length,'renseigné'):'']
  };
  const limits=[filtered.some(r=>selected.has(r))&&'Postes cochés',...filters.result.conditions.map(filters.label)].filter(Boolean);
  return {kind:'Postes WAPT',title:scope?.label||'Postes',scope:limits.join(' / ')||(scope?'Groupe complet':'Parc complet'),
   totals:[['Postes',list.length,list.length<all?'sur '+num(all):''],tally('Joignables','reachable','Joignable'),tally('Hors ligne','reachable','Hors ligne'),
    tally('À mettre à jour','status','À mettre à jour'),tally('Erreur WAPT','status','Erreur'),tally('Erreur d’audit','audit','Erreur')],
   sections:[grid.matrix(list)]}
 }

 const pager=grid.pager();pager.classList.add('pc-nav');

 // --- Sélection
 const count=identified(node('strong'),'Selected');count.setAttribute('aria-live','polite');
 const states=identified(node('span','pc-states'),'SelectedStates');
 const clear=identified(action('Clear','Tout décocher','close','link',()=>modify(()=>selected.clear())),'','Tout décocher');
 const push=action('List','Reprendre la sélection','list','outline',()=>transfer('list'));
 $('allNames').after(push);
 const prepare=identified(action('Windows','Préparer Windows','windows','',()=>transfer('prepare')),'','Préparer Windows');
 prepare.dataset.view='Parc';prepare.dataset.command='fleet';
 const pesto=identified(action('Pesto','Renommage par lot','edit','outline',()=>window.show('Interventions')),'','Renommage par lot');
 const deploy=action('Deploy','Déployer','fleet','gradient',()=>window.show('deploiement'));
 const wads=identified(action('Wads','WADS','box','outline',()=>window.show('wads')),'','WADS');wads.dataset.view='wads';
 const hint=box('between pc-hint'),hintText=node('span');
 // Le groupe ouvert cache des cases aussi bien qu’un filtre : les montrer peut demander d’en sortir.
 hint.append(hintText,action('Reveal','Retirer les filtres','','link',()=>{
  const inside=new Set(scopeRows());if([...selected].every(r=>inside.has(r)))filters.set('');else setScope(null,true)
 }));
 const compareBtn=action('Compare','Comparer','menu','outline',()=>openComparison([...selected]));
 const batches=identified(action('Batches','Lots et sélections','list','outline',()=>expand(batches,panel,panel.hidden)),'','Lots et sélections');
 const batchSummary=identified(node('strong'),'BatchSummary');batchSummary.setAttribute('aria-live','polite');
 const invert=action('Invert','Inverser les résultats','','outline',()=>modify(()=>{
  for(const r of filtered)if(r.name&&!selected.delete(r))selected.add(r)
 }));
 const restrict=keep=>modify(()=>{for(const r of selected)if(found.has(r)!==keep)selected.delete(r)});
 const keep=action('Keep','Restreindre au filtre','','outline',()=>restrict(true));
 const subtract=action('Subtract','Soustraire les résultats','','outline',()=>restrict(false));
 const online=action('Online','Garder les joignables','','outline',()=>modify(()=>{
  for(const r of selected)if(r.reachable!=='Joignable')selected.delete(r)
 }));
 const undo=action('Undo','Annuler la modification','rotate','link',()=>{
  if(!history.length)return;
  selected.clear();for(const r of history.pop())selected.add(r);sync()
 });
 const review=action('Review','Voir la sélection','scan','soft',()=>expand(review,reviewBox,reviewBox.hidden));
 const reviewFind=input('ReviewFind','search','Chercher dans la sélection');
 reviewFind.placeholder='Nom, site ou UUID, y compris hors filtre';
 const reviewList=identified(box(''),'ReviewList');reviewList.tabIndex=0;
 const reviewPage=node('small');let reviewIndex=0;
 const back=action('ReviewPrev','Précédent','','outline',()=>drawReview(reviewIndex-1));
 const more=action('ReviewNext','Suivant','','outline',()=>drawReview(reviewIndex+1));
 const reviewBox=identified(box('stack',box('pc-bar',reviewFind,reviewPage,back,more),reviewList),'ReviewBox');
 // Les références de lignes sont privées au relevé courant. Toute relecture
 // efface ensemble, historique et aperçu, même si les noms se ressemblent.
 const PREVIOUS='Sélection avant changement de vue';
 const groups=new Map(),history=[],groupBox=identified(node('details'),'Groups');
 const groupName=input('GroupName','text','Nom de l’ensemble');
 groupName.placeholder='Nom de l’ensemble';groupName.maxLength=48;
 const source=identified(node('select'),'GroupSource','Ensemble à combiner');
 const operation=identified(node('select'),'GroupOp','Opération sur les cases');
 for(const [key,label] of [['replace','Remplacer'],['add','Ajouter'],['remove','Retirer'],['common','Garder en commun'],['invert','Inverser dans le groupe']])operation.add(new Option(label,key));
 const preview=identified(node('small'),'GroupPreview');preview.setAttribute('role','status');
 const feedbackGroup=identified(node('small'),'GroupFeedback');feedbackGroup.setAttribute('role','status');
 function choicesForGroups(current=''){
  source.replaceChildren(new Option('Vue de Postes · dynamique',''));
  for(const [name,set] of groups)source.add(new Option(name+' · '+num(set.size),name));
  source.value=current;previewGroup()
 }
 function variation(){
  if(!source.value&&filters.result.error)return null;
  const target=source.value?groups.get(source.value):new Set(filtered.filter(r=>r.name));
  if(!target)return null;
  const result=new Set(operation.value==='replace'?[]:selected);
  if(operation.value==='common'){
   for(const r of result)if(!target.has(r))result.delete(r)
  }else for(const r of target){
   if(operation.value==='remove'||(operation.value==='invert'&&result.has(r)))result.delete(r);
   else result.add(r)
  }
  let added=0;for(const r of result)if(!selected.has(r))added++;
  return {result,added,removed:selected.size+added-result.size}
 }
 function previewGroup(){
  removeGroup.disabled=!source.value;
  const v=variation();
  applyGroup.disabled=!snapshot||!v||(!v.added&&!v.removed);
  preview.textContent=v?'Après application · '+num(v.result.size)+' cochés  (+'+num(v.added)+' / −'+num(v.removed)+')':'Ensemble indisponible'
 }
 const saveGroup=action('GroupSave','Figer les cases','list','outline',()=>{
  const name=groupName.value.trim();
  if(!name||fold(name)===fold(PREVIOUS)||groups.size>=20||[...groups.keys()].some(k=>fold(k)===fold(name))){
   feedbackGroup.textContent='Choisissez un nom distinct. Limite de 20 ensembles par relevé.';return
  }
  groups.set(name,new Set(selected));groupName.value='';choicesForGroups(name);
  feedbackGroup.textContent='Ensemble figé jusqu’à la prochaine actualisation.'
 });
 const applyGroup=action('GroupApply','Appliquer','','soft',()=>{
  const v=variation();if(!v||!snapshot)return;
  modify(()=>{selected.clear();for(const r of v.result)selected.add(r)});
  feedbackGroup.textContent='Cases mises à jour. Vous pouvez annuler cette modification.'
 });
 const removeGroup=action('GroupRemove','Oublier','trash','link',()=>{
  groups.delete(source.value);choicesForGroups();feedbackGroup.textContent='Ensemble oublié. Les cases sont conservées.'
 });
 source.onchange=operation.onchange=()=>{feedbackGroup.textContent='';previewGroup()};
 groupBox.append(node('summary','','Ensembles du relevé'),box('pc-bar',groupName,saveGroup,feedbackGroup),
   box('pc-bar',source,operation,applyGroup,removeGroup),preview);
 const metrics=identified(box(''),'Summary'),counters=new Map();
 for(const [id,title] of [['Total','Parc'],['View','Dans la vue'],['Picked','Cochés'],['Masked','Masqués'],['Eligible','Éligibles']]){
  const b=action(id,title,'','',()=>{
   if(!accessible('Postes'))return;
   const entries=counters.get(id).items;
   if(id==='Total')setScope(null,true);
   else if(id!=='View')setScope({rows:entries,label:title+' · lot'},true);
   window.show('Postes')
  });
  const n=node('strong');b.prepend(n);metrics.append(b);
  counters.set(id,{b,n,items:[]})
 }
 counters.get('Eligible').b.title='Cases cochées, identité WAPT unique et joignable. Les droits et paquets restent à contrôler.';
 function updateLot(hidden){
  const picked=[...selected],assessed=Array.isArray(snapshot?.eligibility)&&snapshot.eligibility.length===snapshot.hosts.length;
  // Sans relevé, aucun compte n’est connu. Un zéro ferait croire à un parc vide.
  const lists=!snapshot?{}:{Total:rows,View:filtered,Picked:picked,Masked:picked.filter(r=>!found.has(r)),
   Eligible:assessed?picked.filter(r=>snapshot.eligibility[r.index]==='ready'):null};
  for(const [id,c] of counters){
   c.items=lists[id];c.n.textContent=c.items?num(c.items.length):'–';
   c.b.disabled=!c.items?.length
  }
  const badge=$('openLotsCount'),label=num(selected.size);
  if(badge.textContent!==label){
   badge.textContent=label;
   $('openLots').classList.toggle('has-selection',selected.size>0);
   if(can('motion')&&matchMedia('screen and (prefers-reduced-motion:no-preference)').matches){
    badge.getAnimations().forEach(a=>a.cancel());
    badge.animate?.([{transform:'scale(.88)'},{transform:'scale(1.09)',offset:.42},{transform:'none'}],{duration:195,easing:'ease-out'})
   }
  }
  $('openLots').dataset.hidden=String(hidden>0);
  $('openLots').title='Lots et vagues · '+num(selected.size)+' cochés · '+num(hidden)+' masqués';
  $('openLots').setAttribute('aria-label',$('openLots').title);
  $('lotsOrigin').textContent=snapshot?[stamp.textContent,'Relevé '+(snapshot.revision??'–'),scopeName.textContent].filter(Boolean).join(' · '):'Chargez le parc depuis Postes pour préparer un lot.';
  $('lotsWarning').textContent=[clean(snapshot?.warning),hidden?'Envoi bloqué. Cliquez sur « Cochés » pour revoir tout le lot ou réduisez-le au filtre.':''].filter(Boolean).join(' ');
  saveGroup.disabled=!snapshot;previewGroup()
 }
 const waves=identified(box(''),'Waves');
 const panel=identified(box('stack',metrics,box('between',batchSummary,undo),
  box('pc-bar',review,invert,keep,subtract,online),
  node('small','','Maj + clic sur une case étend le choix depuis la dernière case, même hors de l’écran. Inverser agit sur les résultats filtrés. Les joignables sont ceux du dernier relevé WAPT.'),
  reviewBox,groupBox,waves),'BatchPanel');
 function expand(button,area,open){
  button.setAttribute('aria-controls',area.id);button.setAttribute('aria-expanded',String(open));area.hidden=!open;
  if(area===reviewBox&&open){drawReview(0);reviewFind.focus()}
 }
 function drawReview(index){
  const q=fold(reviewFind.value);
  const entries=[...selected].filter(r=>!q||[r.name,r.fqdn,r.uuid,r.site].some(v=>fold(v).includes(q)));
  entries.sort((a,b)=>Number(found.has(a))-Number(found.has(b))||compare(a.name,b.name));
  const last=Math.max(0,Math.ceil(entries.length/50)-1);
  reviewIndex=Math.min(last,Math.max(0,index));back.disabled=!reviewIndex;more.disabled=reviewIndex>=last;
  reviewPage.textContent=num(entries.length)+' postes · '+(reviewIndex+1)+' / '+(last+1);
  reviewList.replaceChildren(...entries.slice(reviewIndex*50,reviewIndex*50+50).map(r=>{
   const label=node('span','',[r.name,r.site,r.reachable].filter(Boolean).join(' · '));label.title=r.uuid;
   const remove=identified(action('','Retirer','close','link',()=>modify(()=>selected.delete(r))),'','Retirer '+r.name);
   return box('pc-bar',label,found.has(r)?node('small','','Dans le filtre'):node('small','pc-away','Hors filtre'),remove)
  }));
  reviewList.scrollTop=0
 }
 reviewFind.oninput=()=>drawReview(0);
 const probe=identified(action('Ping','Tester la connexion','network','outline',()=>{if(accessible('Ping','pingBatch'))window.wxPing.test(window.wxPostes.selected())}),'','Tester la connexion');
 const tools=box('pc-bar pc-tools',count,states,clear,compareBtn,probe,prepare,pesto,wads,deploy);

 // --- Écran
 const split=box('pc-split',grid.root);
 const results=box('stack pc-results',box('pc-bar pc-line',total,position,add,batches,layoutBtn,box('pc-icons',copyBtn,csvBtn,printBtn,hushBtn),pager),layoutPanel,tools,hint,panel,split);
 // Sans relevé, le bouton du bandeau passe dans la carte. Un seul bouton par geste.
 const absent=window.wxVide.absent('Chargez le parc pour chercher, filtrer et sélectionner des postes.',refresh,window.wxVide.demo());
 const desk=box('card pc-desk',banner,$('Liste'),warning,scopeBar,filters.root,absent,results);root.append(desk);
 // Le tableau prend la place qui reste sous les barres : une seule barre de défilement, la sienne.
 function settle(){
  if(results.hidden||!grid.holder.offsetParent)return;
  const main=$('main'),area=split.getBoundingClientRect(),top=area.top-main.getBoundingClientRect().top+main.scrollTop;
  const under=desk.getBoundingClientRect().bottom-area.bottom+parseFloat(getComputedStyle(main).paddingBottom);
  root.style.setProperty('--tw-height',Math.max(260,Math.floor(main.clientHeight-top-under))+'px')
 }
 new ResizeObserver(settle).observe($('main'));
 const above=new ResizeObserver(settle);
 for(const n of [banner,$('Liste'),warning,scopeBar,filters.root,...results.children])if(n!==split)above.observe(n);
 // Un seul panneau pour les deux entrées. Conserver références, saisies et plan.
 let inline=false;
 const gotoLots=action('OpenLots','Lots et vagues','right','link',()=>window.show('Lots'));
 gotoLots.dataset.view='Lots';batchSummary.after(gotoLots);
 window.addEventListener('wxPage',e=>{
  const dedicated=e.detail==='Lots';gotoLots.hidden=dedicated;
  if(dedicated&&panel.parentNode!==$('lotsPanel')){
   inline=!panel.hidden;$('lotsPanel').append(panel);panel.hidden=false
  }else if(!dedicated&&panel.parentNode!==results){
   hint.after(panel);expand(batches,panel,inline)
  }
  settle()
 });

 // --- Comparaison
 const dialog=identified(node('dialog'),'Comparison');
 const title=identified(node('h2','','Comparer les postes'),'CompareTitle');
 const summary=identified(node('small'),'CompareSummary');
 const close=action('CompareClose','Fermer','close','outline',()=>dialog.close());
 const diff=input('Differences','checkbox','Différences seules');
 const diffLabel=node('label','check');diffLabel.append(diff,'Différences seules');
 const diffHint=node('small','','Les valeurs surlignées diffèrent de la première colonne.');
 const board=identified(box('pc-compare-grid'),'CompareGrid');board.tabIndex=0;
 board.setAttribute('role','region');board.setAttribute('aria-label','Comparaison côte à côte');
 const noDiff=node('p','pc-none','Les champs comparés sont identiques.');
 dialog.setAttribute('aria-labelledby',title.id);dialog.setAttribute('aria-describedby',summary.id);
 dialog.append(box('dialog-content stack',box('between',box('title-row',box('icon-box',window.icon('menu')),box('fill',title,summary)),close),box('between pc-diffbar',diffLabel,diffHint),board));
 document.body.append(dialog);
 function clearComparison(){
  if(dialog.open)dialog.close();
  board.replaceChildren();summary.textContent='';diff.checked=false;diff.onchange=null
 }
 dialog.addEventListener('close',()=>{if(!dialog.open)clearComparison()});
 function openComparison(items){
  if(!snapshot||items.length<2||items.length>4||!items.every(r=>found.has(r)))return;
  const table=identified(node('table'),'CompareTable','Données de l’inventaire WAPT');
  const top=node('thead'),heading=node('tr'),body=node('tbody');
  const header=node('th','','Champ');header.scope='col';heading.append(header);
  for(const r of items){
   const th=node('th');th.scope='col';
   const open=identified(action('','Ouvrir la fiche','external','link',()=>{
    if(!accessible('Accueil'))return;
    dialog.close();window.wxSource.open(r.host)
   }),'','Ouvrir la fiche de '+r.name);
   open.dataset.view='Accueil';th.append(node('strong','',r.name),open);heading.append(th)
  }
  top.append(heading);table.append(top,body);
  table.style.minWidth=(145+items.length*173)+'px';
  const lines=[];
  for(const {key,title:caption} of columns.slice(1).filter(c=>!c.wide||champs.wideAt())){
   // Masquées, deux adresses différentes restent un écart : la comparaison le dit sans les montrer.
   const values=items.map(r=>({text:shown(r,key),own:r.text(key)})),changed=values.some(v=>v.own!==values[0].own);
   const tr=node('tr',(changed?'pc-different ':'')+'pc-'+key);tr.dataset.field=key;
   const label=node('th','',caption);label.scope='row';tr.append(label);
   if(changed)label.setAttribute('aria-label',caption+' · écart');
   for(const {text,own} of values){
    const delta=own!==values[0].own,td=node('td',(delta?'pc-delta ':'')+(text?'':'pc-missing'),text||'Non renseigné');
    if(delta)td.setAttribute('aria-label',(text||'Non renseigné')+' · différent de la première colonne');
    tr.append(td)
   }
   body.append(tr);lines.push({tr,changed})
  }
  const n=lines.filter(x=>x.changed).length;
  summary.textContent=items.length+' postes · '+n+' champ'+(n>1?'s':'')+' différent'+(n>1?'s':'')+' sur '+lines.length+' · Inventaire WAPT';
  diff.checked=false;noDiff.hidden=true;
  diff.onchange=()=>{
   for(const {tr,changed} of lines)tr.hidden=diff.checked&&!changed;
   noDiff.hidden=!diff.checked||!!n;board.scrollTop=0
  };
  board.replaceChildren(table,noDiff);dialog.showModal();board.scrollTop=board.scrollLeft=0;diff.focus()
 }

 // --- Groupe ouvert depuis un autre écran
 const uuidScope=reason=>'Qualité du parc · '+window.wxUuid.labels[reason],REOPENED=' · groupe rouvert';
 function showScope(){
  scopeBar.hidden=!scope;scopeName.textContent=scope?.label||'';
  scopeCount.textContent=!scope?'':scope.closed?'0 sur '+num(rows.length)+' postes':scope.reason&&!scope.rows.length?'Aucune fiche concernée sur le dernier relevé':num(scope.rows.length)+' sur '+num(rows.length)+' postes';
  if(!snapshot)return;
  window.wxUuid.banner(warning,snapshot,'postes',scope?.reason||'');
  const bar=warning.querySelector('.uuid-alert'),missing=identities.missing;
  if(!bar||!missing.length)return;
  // Trois noms au plus, un seul quand la place manque : le bandeau tient sur une ligne.
  bar.append(node('span','',missing.length>1?'Sans identifiant :':'Poste sans identifiant :'),...missing.slice(0,3).map((host,i)=>{
   const b=action('',clean(host.name)||clean(host.fqdn)||'Sans nom','',i?'link pc-many':'link',()=>window.wxSource.open(host));b.title='Ouvrir la fiche de ce poste';b.dataset.missing='1';return b
  }));
  for(const [cls,shown] of [['pc-many',3],['pc-few',1]])if(missing.length>shown)bar.append(node('span',cls,'et '+num(missing.length-shown)+(missing.length-shown>1?' autres':' autre')))
 }
 // Ouvrir un groupe ne mélange pas ses postes à une sélection en cours : elle se met de côté et se rappelle.
 function setScope(next,preserve=false,text=''){
  filters.remember();filters.close();clearComparison();
  preserveOnReturn=!!next&&preserve;
  if(!preserve){
   if(selected.size){
    groups.set(PREVIOUS,new Set(selected));choicesForGroups(PREVIOUS);
    feedbackGroup.textContent='La sélection précédente reste disponible ici. Utilisez Remplacer puis Appliquer pour la retrouver.';
    groupBox.open=true
   }
   resetSelection()
  }
  scope=next&&Object.freeze({reason:'',...next,label:clean(next.label)||'Groupe du tableau de bord'});
  showScope();filters.refresh(text)
 }
 // Un groupe tient aux fiches du relevé précédent. Pour le rouvrir, ne retenir
 // que les UUID sûrs. Une identité absente ou partagée viserait un autre poste.
 let closedGroup=null;
 // Le même poste dans le relevé suivant, par un UUID sûr des deux côtés : un UUID partagé pourrait rendre un autre poste.
 const identity=window.wxUuid.key;let earlier=null;
 const twin=r=>{
  if(rows.includes(r))return r;
  const own=!earlier?.reasons.has(r.host)&&identity(r);
  return own&&rows.find(x=>identity(x)===own&&!identities.reasons.has(x.host))||null
 };
 // Les traces du groupe suffisent à le rouvrir et à nommer les postes que le relevé ne retrouve pas.
 const closing=()=>({label:scope.label.endsWith(REOPENED)?scope.label.slice(0,-REOPENED.length):scope.label,hosts:window.wxUuid.trace(snapshot,scope.rows.map(r=>r.host))});
 function reopen(){
  if(!closedGroup||!snapshot)return;
  const {label,hosts}=closedGroup,refs=new Set(window.wxUuid.follow(hosts,snapshot).map(t=>t.host)),total=hosts.length;
  const list=rows.filter(r=>refs.has(r.host)),share=num(list.length)+' sur '+num(total);
  if(!list.length)return window.wxNotice?.('Aucun poste de ce groupe retrouvé dans le nouveau relevé.','warn');
  // Des cases déjà remises à la demande du technicien restent cochées.
  setScope({rows:list,label:label+REOPENED},selected.size>0);
  window.wxNotice?.('Groupe rouvert avec les mêmes postes et leurs valeurs actuelles. '+share+' retrouvés.',list.length===total?'ok':'warn')
 }
 // Une liste vide a plusieurs causes. Chacune se dit et propose son geste.
 function vacancy(){
  const whole={label:'Revenir au parc complet',image:'fleet',run:()=>setScope(null,preserveOnReturn)};
  if(!rows.length)return window.wxVide.none();
  if(scope&&!scope.rows.length){
   const safe=closedGroup?.hosts.some(t=>!t.reason);
   if(scope.reason)return {title:'Aucune fiche concernée',text:'Le dernier relevé ne signale plus ce défaut d’UUID.',image:'ok',actions:[whole]};
   if(scope.closed)return {title:'Groupe fermé après l’actualisation',image:'fleet',
    text:'Le relevé a changé. '+(safe?'Rouvrez le même groupe de postes ou recalculez-le depuis la vue d’origine.':'Aucun poste de ce groupe n’a d’UUID sûr. Recalculez-le depuis la vue d’origine.'),
    actions:[safe&&{label:'Rouvrir le groupe',image:'fleet',main:true,run:reopen},whole]};
   return {title:'Groupe vide',text:'Aucun poste dans ce groupe.',image:'fleet',actions:[whole]}
  }
  const {error,need}=filters.result,clear={label:'Effacer les filtres',image:'close',main:true,run(){filters.set('');filters.query.focus()}};
  if(error)return {title:need?'Ce relevé ne permet pas de répondre':'Recherche à corriger',text:error,image:'scan',actions:[clear]};
  const all=scopeRows().length,removals=filters.removals();
  // Un seul critère de trop suffit souvent : proposer de retirer celui qui rend le plus de postes.
  const single=removals.length<2?[]:removals.sort((a,b)=>b.count-a.count).slice(0,4);
  return {title:'Aucun poste ne correspond aux filtres',image:'scan',
   text:num(all)+(all>1?' postes sont masqués':' poste est masqué')+' par la recherche ou les filtres.'+
    (!single.length?'':single[0].count?' Retirez un critère. Le nombre dit combien de postes reviennent.':' Retirer un seul critère ne suffit pas. Retirez-les un par un.'),
   actions:[clear,...single.map(c=>({label:'Sans '+c.label+' · '+num(c.count),image:'close',run:c.run})),scope&&whole]}
 }

 // --- Sélection et ses effets
 function resetSelection(){
  selected.clear();history.length=0;reviewIndex=0;
  if(document.body.dataset.page==='Lots')inline=false;
  reviewList.replaceChildren();reviewFind.value=reviewPage.textContent='';
  expand(review,reviewBox,false);expand(batches,panel,document.body.dataset.page==='Lots')
 }
 window.addEventListener('wxAutoRefresh',e=>{
  if(selected.size){
   e.preventDefault();e.detail.reason='Des postes sont cochés.';
   e.detail.mark=[...selected].map(r=>r.index).join()
  }
  // Un relevé déjà prêt peut aussi attendre ce qui ne se retrouve pas après lui.
  if(!e.detail.ready)return;
  const kept=[...groups.keys()].filter(name=>name!==PREVIOUS);
  if(kept.length){
   e.preventDefault();e.detail.reason='Des sélections nommées seraient perdues.';e.detail.mark=kept.join('\n')
  }
  if(scope?.rows.length&&!scope.reason&&['Postes','Lots'].includes(document.body.dataset.page)){
   e.preventDefault();e.detail.reason='Un groupe de postes est ouvert.';e.detail.mark=scope.label+' '+scope.rows.length
  }
 });
 function modify(change){
  const before=new Set(selected);
  change();
  if(before.size!==selected.size||[...before].some(r=>!selected.has(r))){
   history.push(before);if(history.length>20)history.shift()
  }
  sync()
 }
 // Une seule case visible pilote le bandeau. Un lot ne doit jamais laisser
 // une ancienne cible sélectionnée automatiquement pour une action unitaire.
 let lastSingle=null;
 function followSelection(hidden){
  const single=selected.size===1&&!hidden?[...selected][0]:null;
  if(single===lastSingle)return;
  lastSingle=single;window.wxSource?.selectTarget?.(single?.host||null)
 }
 window.wxGetSelection=()=>window.wxPostes.selected().map(host=>({uuid:host.uuid,name:host.name,fqdn:host.fqdn}));
 function transfer(method){
  if(!(method==='prepare'?accessible('Parc','windows'):accessible('Postes','names')))return;
  const chosen=filtered.filter(r=>selected.has(r));
  if(!snapshot||!chosen.length||chosen.length!==selected.size)return;
  window.wxSource[method](chosen.map(r=>r.name))
 }
 function sync(){
  grid.refresh();
  const n=selected.size,tally={Joignable:0,'Hors ligne':0,'':0};let hidden=0;
  for(const r of selected){tally[r.reachable]++;if(!found.has(r))hidden++}
  const up=tally.Joignable;
  batchSummary.textContent=num(n)+' sélectionnés · '+num(n-hidden)+' dans le filtre · '+num(hidden)+' hors filtre · '+num(up)+' joignables';
  updateLot(hidden);
  undo.title=history.length+' modification(s) annulable(s)';
  undo.disabled=!history.length;keep.disabled=!hidden||!!filters.result.error;subtract.disabled=n===hidden;
  invert.disabled=!filtered.some(r=>r.name);online.disabled=n===up;
  review.disabled=!n;
  if(!n){expand(review,reviewBox,false);reviewFind.value='';reviewList.replaceChildren()}
  else if(!reviewBox.hidden)drawReview(reviewIndex);
  followSelection(hidden);
  $('target').placeholder=hidden?'Sélection masquée':n>1?'Sélection multiple':'Poste cible ou nom DNS';
  tools.hidden=!n;
  for(const control of [clear,probe,prepare,pesto,wads,deploy])control.hidden=!n;
  probe.disabled=!n||!!hidden||n>100;
  compareBtn.hidden=n<2||n>4;
  count.textContent=num(n)+(n>1?' sélectionnés':' sélectionné');count.dataset.count=String(n);
  states.textContent=format.plural(up,'joignable')+' · '+num(tally['Hors ligne'])+' hors ligne · '+format.plural(tally[''],'inconnu');
  compareBtn.disabled=n<2||n>4||!!hidden;
  compareBtn.title=hidden?'Affichez les postes hors filtre pour les comparer.':compareBtn.disabled?'Cochez de deux à quatre postes.':'Comparer les '+n+' postes';
  compareBtn.lastElementChild.textContent=compareBtn.disabled?'Comparer (2 à 4)':'Comparer ('+n+')';
  clear.disabled=!n;push.disabled=prepare.disabled=pesto.disabled=deploy.disabled=wads.disabled=!n||!!hidden;
  const inside=n-hidden,these=inside?format.plural(inside,'poste coché','postes cochés'):format.plural(filtered.length,'ligne');
  for(const [b,verb] of [[copyBtn,'Copier'],[csvBtn,'Exporter en CSV'],[printBtn,'Imprimer']]){b.disabled=!filtered.length;b.title=verb+' · '+these+', colonnes affichées'}
  window.dispatchEvent(new Event('wxSelection'));
  add.disabled=!filtered.some(r=>r.name&&!selected.has(r));
  hint.hidden=!hidden;hintText.textContent=num(hidden)+' hors filtre. Affichez toute la sélection avant le transfert.'
 }

 // --- Poste cible : marqué dans la liste, amené au milieu sans être coché
 const beyond=()=>!!scope&&!scope.rows.includes(target);
 const aim=action('Target','Cible','monitor','link',()=>{
  if(!target||grid.reveal(target))return;
  if(beyond())setScope(null,true);else filters.set('');
  grid.reveal(target)
 });
 // Dans le bandeau, sous la cible de la fenêtre : la barre des résultats ne change pas quand on coche.
 stamp.after(aim);
 function aimed(){
  aim.hidden=!target;if(!target)return;
  const named='Cible · '+target.name;aim.lastElementChild.textContent=named;aim.setAttribute('aria-label',named);
  aim.title=named+'\n'+(found.has(target)?'Montrer cette ligne au milieu du tableau, sans la cocher':
   beyond()?'Hors du groupe ouvert. Cliquez pour revenir au parc et la montrer.':'Hors du filtre actuel. Cliquez pour effacer le filtre et la montrer.')
 }
 function locate(){
  const hits=snapshot?window.wxSource.findHost():[],next=hits.length===1?rows.find(r=>r.host===hits[0])||null:null;
  if(target)delete grid.element(target)?.dataset.target;
  target=next;if(target)grid.element(target)?.setAttribute('data-target','1');aimed()
 }
 window.addEventListener('wxTarget',locate);

 // --- Relevé et filtre
 function apply({items}){
  following=can('hostFollow')&&window.wxChamps.followDays.some(d=>filters.contains(window.wxChamps.followQuery(d)));
  if(fresh)grid.setData(rows,{view:items,keep:fresh.keep,twin});else grid.setView(items);
  filtered=grid.view;found=new Set(filtered);fresh=null;
  const all=scopeRows().length;
  total.replaceChildren(node('strong','',num(filtered.length)),filtered.length===all?(all===1?' poste':' postes'):' sur '+num(all)+' postes');
  total.dataset.count=String(filtered.length);
  sync();aimed();tell({filter:true})
 }
 // La recherche libre lit toutes les colonnes. Les préparer pendant les temps morts la rend immédiate.
 function warm(){
  const list=rows;let i=0;
  const step=idle=>{while(i<list.length&&idle.timeRemaining()>3)void list[i++].query;if(i<list.length&&list===rows)requestIdleCallback(step)};
  window.requestIdleCallback?.(step)
 }
 function load(data){
  if(!Array.isArray(data?.hosts))return;
  // Un relevé qui arrive seul garde la page consultée et sa hauteur.
  const previous=selected.size,again=!!snapshot;
  // La page est inerte pendant cet affichage. Le curseur retrouve ensuite le tableau, s’il y était.
  if(grid.holder.contains(delivering?.focus))queueMicrotask(()=>regain(grid.element(grid.active)||grid.holder));
  if(scope?.rows.length&&!scope.reason&&again)closedGroup=closing();
  snapshot=data;rows=champs.load(data.hosts);earlier=identities;identities=window.wxUuid.audit(data);target=null;
  resetSelection();resetGroups();clearComparison();filters.renew();
  if(scope?.reason){
   // La règle, et non les anciennes références, se réapplique après correction.
   const {reason}=scope;
   scope=Object.freeze({...scope,rows:rows.filter(r=>reason==='all'?identities.reasons.has(r.host):identities.reasons.get(r.host)===reason)})
  }else if(scope){
   // Un transfert de fiches ne contient pas forcément tous les postes du site.
   // Le recalculer depuis le seul code pourrait élargir le lot.
   scope=Object.freeze({rows:[],reason:'',closed:true,label:(closedGroup?.label||'Groupe')+' · fermé après l’actualisation'});preserveOnReturn=false
  }
  stamp.textContent=[clean(data.server),clean(data.user),clean(data.stamp)].filter(Boolean).join(' · ');
  refresh.lastElementChild.textContent='Actualiser';banner.append(refresh);absent.hidden=true;
  showScope();filters.root.hidden=results.hidden=false;
  fresh={keep:again};filters.refresh();locate();settle();warm();tell({load:true});
  if(previous){count.textContent='Sélection effacée après actualisation';states.textContent='';tools.hidden=false}
 }
 function resetGroups(){
  groups.clear();groupName.value=feedbackGroup.textContent='';operation.value='replace';groupBox.open=false;choicesForGroups()
 }
 function forget(){
  clearComparison();filters.clear();scope=closedGroup=target=null;showScope();
  snapshot=identities=earlier=null;rows=champs.load([]);resetSelection();resetGroups();
  stamp.textContent='Connectez-vous pour parcourir les postes visibles avec votre compte.';
  refresh.lastElementChild.textContent='Charger le parc';absent.querySelector('.actions').prepend(refresh);absent.hidden=false;
  warning.textContent='';warning.hidden=filters.root.hidden=results.hidden=true;expand(layoutBtn,layoutPanel,false);
  fresh={keep:false};apply({items:[]});tell({clear:true})
 }

 window.wxPostes={
  reach:window.wxChamps.reach,
  // Adresses et utilisateurs masqués dans Postes : le menu et l’aperçu suivent.
  masked:()=>hushed,
  // Postes cochés, visibles ou non. Sans relevé, il n’y a rien à compter.
  checked:()=>snapshot?selected.size:null,
  // Vue à retrouver au prochain lancement. Ni les cases cochées, ni un groupe ouvert.
  view:()=>snapshot&&!scope?{query:filters.text,fields:{},sort:grid.layout.sort,row:topRow}:null,
  // Cette vue en toutes lettres, avant même qu’un parc soit chargé.
  describe({query,sort}){
   const {conditions,error}=champs.engine.read(query),by=columns.find(c=>c.key===sort?.key);
   return [...query&&(error||!conditions.length)?['« '+query+' »']:conditions.map(c=>(c.key?c.title+' : ':'')+(c.exclude?'sauf ':'')+(c.key?c.detail:'« '+c.detail+' »')),
    by&&(by.key!=='name'||sort.order<0)&&'tri par '+by.title+(sort.order<0?', décroissant':'')].filter(Boolean)
  },
  restore({query,sort,row}){
   if(!snapshot)return;
   filters.set(query);if(sort)grid.sort(sort.key,sort.order);
   const top=filtered[row];if(!row||!top||!grid.reveal(top))return;
   // La ligne revient en haut du tableau, sous l’en-tête.
   const {holder,table}=grid;holder.scrollTop+=grid.element(top).getBoundingClientRect().top-holder.getBoundingClientRect().top-table.tHead.offsetHeight
  },
  // Ce qu’une actualisation va effacer : les cases et le groupe ouvert, ou celui qu’elle a déjà fermé.
  marks:()=>snapshot&&{checked:window.wxUuid.trace(snapshot,[...selected].map(r=>r.host)),group:scope?.closed?closedGroup:scope?.rows.length&&!scope.reason?closing():null},
  // Coche ces fiches du relevé affiché, à la demande de l’utilisateur. Rend le nombre de cases ajoutées.
  recheck(hosts){
   if(!snapshot||!Array.isArray(hosts)||locked())return 0;
   const wanted=new Set(hosts),list=rows.filter(r=>r.name&&wanted.has(r.host)&&!selected.has(r));
   // Un groupe fermé masque ces postes. Revenir au parc complet garde alors les cases.
   if(scope)preserveOnReturn=true;
   if(list.length)modify(()=>{for(const r of list)selected.add(r)});
   return list.length
  },
  // Fiches affichées, dans l’ordre du tableau. Sert à passer d’une fiche à la suivante.
  visible:()=>snapshot?filtered.map(r=>r.host):[],
  // Postes cochés, dans l’ordre du tableau. Ceux qu’un filtre cache sont à part.
  picked(){
   const shown=snapshot?filtered.filter(r=>selected.has(r)):[],seen=new Set(shown);
   return{shown:shown.map(r=>r.host),masked:snapshot?[...selected].filter(r=>!seen.has(r)).map(r=>r.host):[]}
  },
  batchInfo(){
   const indices=filtered.filter(r=>selected.has(r)).map(r=>r.index);
   return {revision:snapshot?.revision,indices:indices.length===selected.size?indices:[]}
  },
  useBatch(indices,revision,strict=false){
   if(!snapshot||!Number.isSafeInteger(revision)||snapshot.revision!==revision||
     !Array.isArray(indices)||!indices.length||indices.length>filtered.length||new Set(indices).size!==indices.length)return false;
   const allowed=new Map(filtered.filter(r=>r.name).map(r=>[r.index,r]));
   for(const r of selected)if(!allowed.has(r.index))return false;
   for(const i of indices)if(!allowed.has(i))return false;
   if(strict){
    const wanted=new Set(indices);
    let offset=0;
    for(const i of allowed.keys())if(wanted.has(i)&&i!==indices[offset++])return false
   }
   modify(()=>{selected.clear();for(const i of indices)selected.add(allowed.get(i))});
   return true
  },
  selected(){
   const group=filtered.filter(r=>selected.has(r));
   return snapshot&&group.length===selected.size?group.map(r=>r.host):[]
  },
  focusUuid(data,reason){
   if(data!==snapshot||!snapshot||!Object.hasOwn(window.wxUuid.labels,reason))return false;
   const targets=window.wxUuid.audit(data)[reason];
   return !!targets.length&&this.focus(targets,uuidScope(reason),false,reason)
  },
  // Ouvrir Postes sur une recherche écrite, comme si elle venait d’être saisie. Aucun poste
  // n’est coché. « Filtre précédent » ramène à ce qui était affiché avant.
  open(text=''){
   if(!snapshot||locked())return false;
   if(!accessible('Postes'))return 'denied';
   setScope(null,false,clean(text));window.show('Postes');return true
  },
  focus(hosts,label,asLot=false,reason=''){
   if(!snapshot||!Array.isArray(hosts)||locked())return false;
   const destination=asLot?'Lots':'Postes';
   // Refus déjà expliqué. Une valeur vraie évite que l’appelant accuse le relevé.
   if(!accessible(destination))return 'denied';
   const refs=new Set(hosts),subset=rows.filter(r=>refs.has(r.host));
   if(new Set(subset.map(r=>r.host)).size!==refs.size)return false;
   if(asLot&&(!subset.length||!subset.some(r=>r.name)))return false;
   const codes=/^Sites? (?:métier )?· /i.test(label)?[...new Set(subset.map(r=>r.site))]:[];
   setScope({rows:subset,label,reason},false,codes.length===1&&codes[0]?champs.engine.write('site',codes[0]):'');
   if(asLot){preserveOnReturn=true;add.click()}
   window.show(destination);return true
  },
  // Les mêmes fiches côte à côte, sans rien cocher. Au-delà de quatre, la liste seule.
  compare(hosts,label){
   const done=this.focus(hosts,label),refs=new Set(hosts);
   if(done===true&&window.wxFeatures?.can('compare')!==false)openComparison(rows.filter(r=>refs.has(r.host)));
   return done
  },
  // Ce que partagent les modules de cet écran : vues enregistrées, aperçu, favoris.
  screen:Object.freeze({champs,filters,grid,desk,split,banner,results,tools,cells,shown,first,starred,secret,identity,twin,above:n=>above.observe(n),
   // Les favoris ont changé : même liste, autre ordre.
   again(){grid.setView(filtered,{keep:true});filtered=grid.view},
   watch:fn=>watchers.push(fn),tell,rows:()=>rows,view:()=>filtered,scope:()=>scope,snapshot:()=>snapshot,issue:r=>identities?.reasons.get(r.host)||'',
   select:list=>modify(()=>{for(const r of list)if(r.name)selected.add(r)}),
   // Ouvrir un groupe, ou revenir au parc, sans toucher aux cases. regroup : le même groupe, d’autres postes.
   group:(rows,label)=>setScope({rows,label},true),whole:text=>setScope(null,true,text),
   regroup(rows){scope=Object.freeze({...scope,rows});showScope();filters.refresh()}})
 };
 window.addEventListener('wxData',e=>load(e.detail));
 window.addEventListener('wxSitesChanged',({detail})=>{
  if(!snapshot||detail!==snapshot)return;
  // Sélection, groupes, historique et transferts utilisent les mêmes objets de ligne.
  champs.reread();fresh={keep:true};filters.refresh();tell({load:true})
 });
 window.addEventListener('wxExtended',()=>{if(snapshot){champs.refresh();fresh={keep:true};filters.refresh();tell({load:true})}});
 // La version de référence des agents a changé : seuls les retards se recomptent.
 window.addEventListener('wxReference',({detail})=>{champs.setReference(detail);if(snapshot){filters.refresh();tell({load:true})}});
 window.addEventListener('wxClear',forget);
 layoutChanged();forget();root.dataset.ready='1'
})();
