;(()=>{
 'use strict';
 // Écarts entre le parc et l’annuaire. Rust lit l’annuaire et dit ce que sa lecture prouve, cette vue
 // rapproche les deux listes et n’en garde aucune autre. Ouvrir un poste ne coche rien. Une correction
 // relit d’abord la fiche dans l’annuaire et s’arrête à la préparation.
 const {compare,rows:lines,kinds}=window.wxRapprochement,{number,plural,sentence,dateNode}=window.wxFormat;
 const can=key=>window.wxFeatures?.can(key)!==false,fold=window.wxRecherche.fold,DAYS=[30,90,180];
 const box=(cls,...nodes)=>{const n=el('div',cls);n.append(...nodes.filter(Boolean));return n};
 document.head.append(el('style','',[
  '.eg-tiles{display:grid;grid-template-columns:repeat(auto-fit,minmax(120px,1fr));gap:8px}.eg-tiles button{display:grid;gap:2px;justify-items:start;justify-content:start;align-content:start;text-align:left;padding:9px 11px;border:1px solid var(--line);border-radius:10px;background:var(--surface);color:var(--ink);min-height:0;box-shadow:none;white-space:normal;font-size:12px;font-weight:500}',
  '.eg-tiles strong{font-size:18px;font-variant-numeric:tabular-nums;color:var(--wx-warn)}.eg-tiles [data-count="0"] strong,.eg-tiles [data-count=""] strong,.eg-tiles [data-kind=pairs] strong{color:var(--secondary)}.eg-tiles button[aria-pressed=true]{border-color:var(--wx-accent);background:var(--wx-soft)}',
  '.eg-bar{display:flex;flex-wrap:wrap;gap:8px;align-items:center}.eg-bar input{flex:1 1 200px;max-width:320px}.ad-gaps-view .eg-bar select{flex:0 0 auto;width:auto}.ad-gaps{scroll-margin-top:8px}.ad-gaps-view{display:grid;gap:10px;min-width:0}.ad-gaps-view>p{font-size:12.5px;overflow-wrap:anywhere}.ad-gaps-view .tw{--tw-height:max(240px,calc(100vh - 430px))}',
  // Un bouton de plus dans la barre de sélection : les noms s’effacent 44 px plus tôt et, au plus étroit,
  // les boutons se serrent. Elle garde une seule rangée.
  '@container pctools (max-width:1740px){#machineDirectory span{display:none}}@container pctools (max-width:1444px){:is(#machineClear,#machineCompare,#machinePing,#machineSeries) span{display:none}}@container pctools (max-width:1044px){:is(#machinePesto,#machineWads) span{display:none}}@container pctools (max-width:884px){#machineWindows span{display:none}}@container pctools (max-width:884px){#machines .pc-tools>*{margin-inline-end:-4px}#machines .pc-tools>.pc-states{margin-inline-end:auto}}',
  '.eg-act{display:flex;gap:10px}.ad-gaps-view .tw td button{min-height:20px;padding:0;border:0;font-size:12px}'
 ].join('\n')));

 // La lecture reçue, et ce qui en a été déduit pour ce relevé.
 let sheet=null,result=null,source=null,kind='',days=90,shown=null;
 const forget=()=>{sheet=result=source=shown=null;kind=''};
 for(const name of ['wxClear','wxLogout','wxCredentialsChanged'])window.addEventListener(name,forget);

 const cards=snapshot=>window.wxPostes.screen.snapshot()===snapshot?window.wxPostes.screen.rows().map(r=>
  ({name:r.name,fqdn:r.fqdn,os:r.os,reachable:r.reachable==='Joignable',contact:r.contact,ou:r.ou,host:r.host})):[];
 function measure(snapshot){
  if(result&&source===snapshot&&result.days===days)return;
  const found=compare(cards(snapshot),sheet.rows,sheet,{days});
  // Postes cochés : tout le parc sert à repérer les noms partagés, eux seuls sont montrés.
  if(sheet.chosen){
   for(const [k] of Object.entries(found.counts))found[k]=found[k].filter(x=>x.host&&sheet.chosen.has(x.host.host));
   found.counts=Object.fromEntries(Object.keys(found.counts).map(k=>[k,found[k].length]))
  }
  result={...found,days};source=snapshot
 }
 // Ce que la lecture ne permet pas de dire s’affiche « – », jamais 0.
 function unread(key){
  if(key==='system')return sheet.systems===false?sheet.source==='copy'?'Cette copie ne garde pas le système.':'L’annuaire n’a donné aucun système.':
   source.hosts.length&&!source.hosts.some(h=>h?.os)?'Le relevé WAPT ne donne aucun système.':'';
  if(key==='disabledActive')return sheet.rows.length&&!sheet.rows.some(r=>typeof r.enabled==='boolean')?'Cette lecture n’a pas donné l’état des comptes.':'';
  return ['waptOnly','ghosts'].includes(key)&&!sheet.whole&&result.counts.outside?'Cette lecture ne permet pas de dire qu’un poste est absent.':''
 }
 const list=()=>[...sheet.chosen?[{key:'pairs',title:'Présents dans l’annuaire',help:'Le poste a son compte ordinateur.'}]:[],...kinds];

 // --- Gestes. L’annuaire relit la fiche par son identifiant avant toute préparation.
 function card(row,then){
  if(locked())return;
  studioView.run('openObject','computer:'+row.computer.id,then)
 }
 const panel=()=>$('Annuaire').querySelector('[data-studio]');
 function press(op,label){
  const b=panel().querySelector('button[data-op="'+op+'"]');
  if(!b||b.disabled){notice('Fiche relue. '+label+' n’est pas possible ici : la fiche en donne la raison.','warn');return null}
  window.wxVolets?.reveal(b);
  for(let d=b.closest('details');d;d=d.parentElement.closest('details'))d.open=true;
  b.scrollIntoView({block:'center'});return b
 }
 // Le diagnostic arrive au milieu d’une longue fiche : l’amener sous les yeux et au clavier.
 function study(){
  const report=panel().querySelector('.ad-retire[open]');
  report?.querySelector('summary').focus({preventScroll:true});report?.scrollIntoView({block:'start'})
 }
 // La correction proposée dépend de l’état relu, jamais de la ligne seule.
 function remedy(row){
  const c=row.computer;
  if(!c)return null;
  if(kind==='disabledActive'&&can('enableAccount'))return ['Voir la réactivation',()=>card(row,()=>{const b=press('accountEnable','La réactivation');if(b){b.focus();notice('Fiche relue. La réactivation attend votre confirmation.')}})];
  if(kind!=='adOnly')return null;
  if(c.enabled===true&&can('accountDisable'))return ['Préparer la désactivation',()=>card(row,()=>press('prepareAccountDisable','La désactivation')?.click())];
  if(c.enabled===false&&can('adRetire'))return ['Étudier le retrait',()=>card(row,()=>{if(press('adRetireAccount','L’étude du retrait'))studioView.run('adRetireAccount',null,study)})];
  return null
 }
 function toPostes(hosts,label){
  if(!window.wxPostes.focus(hosts,label))notice('Le parc a changé. Rouvrez les écarts.','warn')
 }
 const single=row=>row.host?toPostes([row.host.host],'Écart annuaire · '+row.name):card(row);
 const table=window.wxTableau.create({id:'adGaps',wrap:true,label:'Écarts entre WAPT et l’annuaire',tie:'name',sort:{key:'name',order:1},rowLabel:r=>r.name,open:single,
  columns:[
   {key:'name',title:'Poste',pinned:true,min:120,fold:90,value:r=>r.name},
   {key:'wapt',title:'WAPT',min:130,fold:90,value:r=>r.wapt==='–'?'':r.wapt},
   {key:'ad',title:'Annuaire',min:130,fold:90,value:r=>r.ad==='–'?'':r.ad},
   {key:'state',title:'Compte',help:'État du compte ordinateur dans l’annuaire.',value:r=>r.computer?r.computer.enabled===true?'Activé':r.computer.enabled===false?'Désactivé':'':''},
   {key:'act',title:'Actions',act:true,min:250,value:()=>'',cell(r,td){
    const small=(label,run)=>{const b=el('button','link',label);b.type='button';b.setAttribute('aria-label',label+' · '+r.name);b.onclick=e=>{e.preventDefault();e.stopPropagation();run()};return b},fix=remedy(r);
    td.append(box('eg-act',r.host&&small('Postes',()=>single(r)),r.computer&&small('Fiche AD',()=>card(r)),
     !r.computer&&['waptOnly','ghosts','outside'].includes(kind)&&small('Chercher dans l’annuaire',()=>studioView.link('prefillComputer',r.host.host)),fix&&small(...fix)));
    td.onclick=e=>e.preventDefault()
   }},
   {key:'contact',title:'Dernier contact WAPT',min:190,fold:120,sample:'30/12/2026 23:59 · il y a 59 min',value:r=>r.host?.contact??null,text:r=>r.host?.contact?window.wxFormat.date(r.host.host.contact,{relative:false}):'',cell:(r,td)=>{if(r.host?.contact)td.append(dateNode(r.host.host.contact));else td.textContent='–'}},
   {key:'days',title:'Connexion AD',help:'Âge de la dernière connexion connue de l’annuaire. Windows ne la met à jour que toutes les une à deux semaines.',type:'number',value:r=>r.computer?.days??null,text:r=>Number.isFinite(r.computer?.days)?plural(r.computer.days,'jour'):''},
   {key:'detail',title:'Constat',min:190,fold:145,value:r=>r.detail}
  ],
  onCopy:rows=>send('Copy',{text:table.text(rows)},{direct:true,reply:r=>notice(r.ok?plural(rows.length,'ligne copiée','lignes copiées')+'.':r.error,r.ok?'ok':'error')}),
  empty:()=>unread(kind)||'Aucun écart de cette famille.'});

 const tiles=box('eg-tiles'),help=el('p'),head=el('p'),limits=el('p','note warning'),find=el('input'),silent=el('select'),all=button('Ouvrir la liste dans Postes','monitor','outline',()=>{
  const hosts=table.view.filter(r=>r.host).map(r=>r.host.host);
  if(hosts.length&&!locked())toPostes(hosts,'Écart annuaire · '+list().find(k=>k.key===kind).title)
 }),save=button('Exporter en CSV…','download','outline',()=>{if(!locked()&&table.view.length)send('ExportTable',table.matrix())});
 tiles.setAttribute('role','group');tiles.setAttribute('aria-label','Familles d’écarts');help.id='egHelp';help.setAttribute('role','status');all.type=save.type='button';all.id='egPostes';save.id='egExport';
 find.type='search';find.id='egFind';find.placeholder='Filtrer par nom, unité ou valeur';find.setAttribute('aria-label',find.placeholder);find.oninput=()=>filter();
 silent.id='egDays';silent.setAttribute('aria-label','Un poste est fantôme sans contact depuis');for(const n of DAYS)silent.add(new Option('Fantôme après '+n+' jours',String(n)));
 silent.value=String(days);silent.onchange=()=>{days=Number(silent.value);if(shown)draw(shown)};
 const bar=box('eg-bar',find,silent,all,save);
 // Le clic d’une case de la vue ne part pas vers Rust : ces boutons n’ont pas d’opération.
 function filter(){
  const terms=fold(find.value).split(/\s+/).filter(Boolean);
  table.setView(terms.length?current.filter(r=>{const t=fold([r.name,r.wapt,r.ad,r.host?.ou,r.detail].filter(Boolean).join(' '));return terms.every(x=>t.includes(x))}):current);
  const some=table.view.some(r=>r.host);
  all.disabled=!some;all.dataset.why='Aucune fiche WAPT dans cette liste.';save.disabled=!table.view.length;save.dataset.why='La liste est vide.'
 }
 let current=[];
 function pick(key,focus){
  kind=key;const k=list().find(x=>x.key===key);
  for(const b of tiles.children)b.setAttribute('aria-pressed',String(b.dataset.kind===key));
  const undated=key==='ghosts'&&!unread(key)?result.waptOnly.filter(x=>!Number.isFinite(x.host.contact)).length:0;
  help.textContent=[k.help,unread(key),undated&&plural(undated,'fiche')+' sans date de contact, à voir dans « Dans WAPT seulement ».'].filter(Boolean).join(' ');
  silent.hidden=key!=='ghosts';
  current=unread(key)?[]:key==='pairs'?result.pairs.map(p=>({name:p.host.name||p.host.fqdn||'–',wapt:p.host.fqdn||p.host.name||'–',ad:p.computer.dns||p.computer.name||'–',detail:p.reason,host:p.host,computer:p.computer})):lines(result,key);
  table.setData(current);filter();
  if(focus)table.focus()
 }
 function draw(n){
  shown=n;
  const snapshot=window.wxSource?.current?.();
  if(!Array.isArray(snapshot?.hosts)){
   n.replaceChildren(window.wxVide.absent('Chargez le parc WAPT pour le comparer aux '+plural(sheet.rows.length,'ordinateur lu','ordinateurs lus')+'.',window.wxVide.load()));return
  }
  if(sheet.chosen&&sheet.park!==snapshot){n.replaceChildren(el('p','note','Le parc a été actualisé. Cochez de nouveau les postes, puis relancez la vérification.'));return}
  measure(snapshot);
  head.replaceChildren();limits.replaceChildren();
  sentence(head,sheet.label,dateNode(new Date(sheet.at*1000).toISOString()),plural(sheet.rows.length,'ordinateur'),'Parc WAPT',snapshot.stamp&&dateNode(snapshot.stamp),sheet.chosen?plural(sheet.chosen.size,'poste coché','postes cochés')+' sur '+number(snapshot.hosts.length):plural(snapshot.hosts.length,'poste'));
  const partial=String(snapshot.warningWithoutUuid??snapshot.warning??'').trim(),notes=[...sheet.limits];
  if(!sheet.complete)notes.push(sheet.whole?'Un poste rangé ailleurs n’est pas dit absent.':'Aucune absence de l’annuaire n’est affirmée.');
  if(partial&&!sheet.chosen)notes.push(partial,'Un ordinateur dit absent de WAPT peut seulement manquer à ce relevé.');
  limits.hidden=!notes.length;limits.textContent=notes.join(' ');
  const families=list().filter(k=>!sheet.chosen||k.key!=='adOnly');
  tiles.replaceChildren(...families.map(k=>{
   const count=unread(k.key)?null:result.counts[k.key],b=el('button');
   b.type='button';b.dataset.kind=k.key;b.dataset.count=count===null?'':String(count);b.title=k.help;
   b.append(el('strong','',count===null?'–':number(count)),el('span','',k.title));b.onclick=()=>pick(k.key);return b
  }));
  // Le seuil de silence redessine la vue : le clavier reste où il est.
  const held=n.contains(document.activeElement)?document.activeElement:null;
  n.replaceChildren(head,limits,tiles,help,bar,table.root);
  if(held?.isConnected)held.focus({preventScroll:true});
  if(!families.some(k=>k.key===kind))kind='';
  pick(kind||families.find(k=>result.counts[k.key]&&!unread(k.key))?.key||families[0].key)
 }
 // La vue porte le numéro de sa lecture. Une autre lecture ne s’y affiche jamais.
 function render(root,data){
  shown=null;
  if(data&&Array.isArray(data.rows)){
   const park=window.wxSource?.current?.();
   sheet={...data,park,chosen:Array.isArray(data.hosts)&&park?new Set(data.hosts.map(i=>park.hosts[i]).filter(Boolean)):null};result=null;kind='';find.value=''
  }
  const n=root.querySelector('.ad-gaps-view');
  if(!n||!sheet||n.dataset.key!==sheet.key)return;
  draw(n);
  // Une lecture demandée se montre. Les blocs communs de l’explorateur la poussent sous l’écran.
  if(data)requestAnimationFrame(()=>n.closest('.ad-gaps')?.scrollIntoView({block:'start'}))
 }

 // --- Depuis Postes : les postes cochés, tels quels. Aucune seconde sélection.
 const check=button('Vérifier dans l’annuaire','tree','outline',()=>show('Annuaire',{op:'adGapsHosts'}));
 check.type='button';check.id='machineDirectory';check.dataset.view='Annuaire';check.setAttribute('aria-label','Vérifier cette sélection dans l’annuaire');check.title='Vérifier cette sélection dans l’annuaire. Lecture seule.';
 const tools=window.wxPostes.screen.tools;
 tools.insertBefore(check,tools.querySelector('#machinePing')||null);
 const follow=()=>{check.disabled=!window.wxPostes.selected().length;check.dataset.why='Cochez des postes visibles dans la liste.'};
 for(const name of ['wxSelection','wxData','wxClear','wxLogout'])window.addEventListener(name,()=>queueMicrotask(follow));
 follow();
 window.wxEcarts=Object.freeze({render})
})();
