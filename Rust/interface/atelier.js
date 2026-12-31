;(() => {
 'use strict';
 const host = document.getElementById('atelier');
 if (!host || host.dataset.ready) return;
 host.dataset.ready = '1';
 const target = document.getElementById('target');
 const bridge = window.chrome?.webview;
 const notice = (text,kind='ok') => window.wxNotice?.(text,kind);
 const quantity = (n,label) => n+' '+label+(n>1?'s':'');
 function node(tag,cls='',text=''){
  const n=document.createElement(tag); n.className=cls; n.textContent=text; return n;
 }
 function box(cls,...children){const n=node('div',cls);n.append(...children);return n}
 function btn(text,cls,run,icon){
  const n=node('button',cls); n.type='button';
  if(icon && typeof window.icon==='function')n.append(window.icon(icon));
  n.append(node('span','',text));
  n.onclick=()=>{if(!locked())run()};
  return n
 }
 function field(title,input){
  const label=node('label','field');label.append(node('span','',title),input);return label
 }
 function area(id,placeholder){
  const t=node('textarea','mono');t.id=id;t.placeholder=placeholder;t.spellcheck=false;t.wrap='soft';return t
 }
 function note(el,text='',warning=false){
  el.textContent=text;el.className=warning?'note warning':'note';el.hidden=!text
 }
 const css=node('style','',[
  '#atelier .at-tabs{gap:4px;display:flex;flex-wrap:wrap;border-bottom:1px solid var(--line);padding-bottom:8px}',
  '#atelier .at-tabs button{color:var(--secondary);background:transparent;gap:8px;padding:8px 12px}',
  '#atelier .at-tabs button:hover,#atelier .at-tabs [aria-selected=true]{color:var(--blue);background:#e5efff}',
  '#atelier .at-tabs [aria-selected=true]{box-shadow:inset 0 0 0 1px #cddff8}',
  '#atelier .at-grid{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:9px}',
  '#atelier .at-grid button{justify-content:flex-start;gap:10px;min-height:44px;background:#fcfdff;text-align:left;padding-inline:11px}',
  '#atelier .at-grid svg{color:var(--blue);width:18px;height:18px}',
  '#atelier .at-grid button:hover,#atelier .at-options button:hover,#atelier button[aria-pressed=true]{background:#eaf3ff;color:var(--blue);border-color:#97bdeb}',
  '#atelier .at-options button{font-size:12px;padding:5px 9px;min-height:32px}',
  '#atelier .at-options .tag{font-variant-numeric:tabular-nums;padding:1px 5px}',
  '#atelier .at-options [aria-pressed=true] .tag{color:#fff;background:#155bb4}',
  '#atelier textarea{height:clamp(112px,17vh,192px)}',
  '#atelier .at-filter{height:88px;min-height:76px;background:#f6f9fd;color:#19436d}',
  '#atelier .at-source{overflow-wrap:anywhere;white-space:pre-line}',
  '#atelier .at-filter{overflow-wrap:anywhere}',
  '#atelier .at-switch{font-size:12px;padding:4px 8px;min-height:29px}',
  '#atelier .at-local[open]>summary{margin-bottom:10px}',
  '#atelier .at-local>summary{color:var(--secondary)}',
  '#atelier .card{scroll-margin-block:14px}',
  '#atelier #at-deploy-expected{min-height:64px;height:80px}',
  '#atelier details summary{color:#26588b;font-weight:600;cursor:pointer;font-size:13px}',
  '#atelier details[open] summary{margin-bottom:13px}',
  '#atelier .at-report{min-height:70px;max-height:230px}',
  '#atelier .at-selection{gap:12px}',
  '#atelier .at-days{width:85px;display:inline-block}',
  '#atelier .at-versions{max-width:100%;width:auto}',
  '#atelier option{max-width:320px}',
  '@media(max-width:980px){#atelier .at-tabs button{padding:7px 9px}#atelier .at-grid{grid-template-columns:repeat(3,minmax(0,1fr))}}',
  '@media(max-width:800px){#atelier .at-grid{grid-template-columns:repeat(2,minmax(0,1fr))}}'
 ].join('\n'));
 const tabs=box('at-tabs');tabs.setAttribute('role','tablist');tabs.setAttribute('aria-label','Boîte à outils');
 host.append(css,tabs);
 const panels=[];
 function select(index,focus=false){
  panels.forEach(([tab,panel],i)=>{
   const on=i===index;tab.setAttribute('aria-selected',on);tab.tabIndex=on?0:-1;panel.hidden=!on;
   if(on&&focus)tab.focus()
  })
 }
 function section(id,title,icon){
  const i=panels.length, tab=btn(title,'',()=>select(i),icon), panel=box('stack');
  panel.id='at-'+id;tab.id=panel.id+'-tab';tab.setAttribute('role','tab');tab.setAttribute('aria-controls',panel.id);
  panel.setAttribute('role','tabpanel');panel.setAttribute('aria-labelledby',tab.id);
  tabs.append(tab);host.append(panel);panels.push([tab,panel]);return panel
 }
 tabs.onkeydown=e=>{
  const shown=panels.map((_,i)=>i).filter(i=>!panels[i][0].hidden),i=shown.findIndex(k=>panels[k][0]===document.activeElement),n=shown.length;
  const next={ArrowLeft:(i+n-1)%n,ArrowRight:(i+1)%n,Home:0,End:n-1}[e.key];
  if(i>=0&&typeof next==='number'){e.preventDefault();select(shown[next],true)}
 };
 const diag=section('diagnostic','Diagnostic','wave');
 // Les gestes déclarés dans panneau.js. L’onglet n’apparaît que s’il en reste un d’actif.
 section('poste','Agir sur le poste','tools').append(window.wxPanneau.root);
 const pack=section('paquet','Paquet WAPT','box');
 const compare=section('listes','Comparer deux listes','list');
 const csv=section('export','Analyse du parc','inventory');
 const rollout=section('suivi','Suivi de déploiement','fleet');
 select(0);
 window.wxPanneau.settle(()=>{const i=panels.findIndex(([tab])=>tab.getAttribute('aria-selected')==='true');if(panels[i]?.[0].hidden)select(0)});

 // Un seul échange de ce type en cours. Les autres messages, dont les contrôles du
 // poste, restent au contrôleur principal.
 let request=null;
 function unlock(){
  request=null;host.inert=false;host.setAttribute('aria-busy','false');window.wxLock?.(false)
 }
 function send(action,params,label,done){
  if(window.wxFeatures&&(!wxFeatures.can('Toolbox')))return wxFeatures.deny();
  if(request||locked())return;
  if(!bridge){notice('Ouvrez WAPTEXT depuis le lanceur Windows pour cette action.','warn');return}
  request={action,done};host.inert=true;host.setAttribute('aria-busy','true');window.wxLock?.(true);notice(label,'busy');
  try{bridge.postMessage({action,...params})}
  catch{unlock();notice('Impossible de joindre le lanceur WAPTEXT.','error')}
 }
 bridge?.addEventListener('message',e=>{
  const r=e.data;
  if(!request||r?.action!==request.action)return;
  const current=request;unlock();
  if(!r.ok){const reason=r.error||'Opération interrompue.';current.done?.('',reason);notice(reason,'error');return}
  const data=r.data||{},msg=data.message||r.message;
  if(current.done){
   const text=typeof data.text==='string'?data.text:'';
   current.done(text,text?'':msg||'Aucun résultat disponible.');
   notice(msg||(text?'Compte rendu disponible.':'Aucun résultat disponible.'),text?'ok':'warn')
  }else notice(msg||(r.action==='AtelierCopy'?'Texte copié.':'Fichier enregistré.'))
 });
 function transfer(text,save=false){
  if(!text){notice('Aucune donnée à transmettre.','warn');return}
  send(save?'AtelierSave':'AtelierCopy',{text},save?'Enregistrement…':'Copie…')
 }
 function output(panel){
  const heading=node('h3'),pre=node('pre','panel-log'),error=box('note warning'),extra=box('stack');
  const buttons=box('actions',btn('Copier','outline',()=>transfer(pre.textContent),'copy'),
    btn('Enregistrer…','outline',()=>transfer(pre.textContent,true),'download'));
  const root=box('card',box('between',heading,buttons),pre,error,extra);
  root.hidden=true;pre.tabIndex=0;panel.append(root);
  return {
   root,
   clear(){root.hidden=true;pre.textContent='';note(error);extra.replaceChildren()},
   // L’heure de la lecture suit le titre. Un complément lisible se place sous le compte rendu.
   more(at,...nodes){if(at)heading.append(' · ',window.wxFormat.readNode(at));extra.replaceChildren(...nodes.filter(Boolean));window.wxPanneau.raise(root)},
   show(label,text,reason){heading.textContent=label;extra.replaceChildren();pre.textContent=text;pre.hidden=buttons.hidden=!text;
    note(error,reason,true);root.hidden=false;pre.scrollTop=0},
   // Un échec n’efface pas le compte rendu déjà affiché.
   fail(label,reason){
    if(root.hidden||!pre.textContent)this.show(label,'',reason);
    else note(error,label+' · '+reason+' Le compte rendu précédent reste affiché.',true)
   }
  }
 }
 const kinds=[
  ['Disques','Disques','inventory'],['Batterie','Batterie','power'],['Impression','Impression','logs'],
  ['Correctifs','Correctifs','shield'],['Pilotes','Pilotes','settings'],['WindowsUpdate','Windows Update','windows'],
  ['Memoire','Mémoire','scan'],['Materiel','Matériel','monitor'],['Horloge','Horloge','history'],
  ['Profils','Profils','user'],['Reseau','Réseau','network'],['Fiabilite','Fiabilité','wave']
 ];
 const chip=node('span','tag blue'),grid=box('at-grid');
 diag.append(box('card tint',box('between',box('fill',node('h2','','Relevés du serveur WAPT'),node('p','','Matériel, logiciels, disques, profils et groupes collectés par l’agent.')),btn('Inventaire WAPT','gradient',()=>show('Inventaire'),'inventory'))));
 diag.append(box('card',box('between',node('h2','','Diagnostic Windows en direct'),chip),
  node('p','','Ces contrôles complémentaires interrogent le poste en WMI uniquement à votre demande. Ils nécessitent les droits Windows correspondants.'),grid));
 // Après un diagnostic, les gestes utiles s’ouvrent dans leur panneau, qui relit le poste.
 const RELAUNCH=['Relancer un service…','services','settings'],FOLLOW={Impression:[RELAUNCH],WindowsUpdate:[RELAUNCH],Horloge:[RELAUNCH]};
 const diagnostic=output(diag),follow=box('actions');
 diagnostic.root.append(follow);
 function offer(kind){
  const usable=window.wxPanneau.panels();
  follow.replaceChildren(...(FOLLOW[kind]||[]).filter(([,id])=>usable.includes(id)).map(([title,id,icon])=>{const b=btn(title,'soft',()=>window.wxPanneau.open(id),icon);b.dataset.suite=id;return b}))
 }
 let previous='';
 function refresh(){
  const name=target.value.trim();
  if(previous===name&&chip.textContent)return;
  previous=name;chip.textContent=name||'Poste à sélectionner';
  for(const b of grid.children)b.setAttribute('aria-pressed','false');
  // Les gestes proposés pour le poste précédent partent avec son compte rendu.
  follow.replaceChildren();diagnostic.clear()
 }
 for(const [kind,title,icon] of kinds){
  const b=btn(title,'outline',()=>{
   const pc=target.value.trim();
   if(!pc){notice('Renseignez le poste en haut de la fenêtre.','warn');target.focus();return}
   if(window.wxFeatures&&!wxFeatures.can('Toolbox'))return wxFeatures.deny();
   refresh();
   const before=[...grid.children].find(n=>n.getAttribute('aria-pressed')==='true'),label=title+' · '+pc;
   const press=on=>{for(const n of grid.children)n.setAttribute('aria-pressed',String(n===on))};
   // Le contrôle continue si le technicien change de vue. Son compte rendu l’attend ici.
   if(!window.send('Diagnostic',{target:pc,kind},{prompt:label+'…',drop:()=>press(before),reply(r,asked){
    const data=r.data||{},text=r.ok&&typeof data.text==='string'?data.text:'';
    const message=r.ok?data.message||(text?'Compte rendu disponible.':'Aucun résultat disponible.'):r.error||'Opération interrompue.';
    const detour=asked.stopping?'':window.wxPanneau.tried(pc,!!text);
    if(text){diagnostic.show(label,text,'');diagnostic.more(Date.now(),kind==='Materiel'&&window.wxOutils?.graphics(pc,data.graphics));offer(kind)}
    else{press(before);diagnostic.fail(label,message);diagnostic.more(0,detour)}
    notice(message,text?'ok':r.ok||asked.stopping?'warn':'error')
   }}))return;
   press(b)
  },icon);
  b.dataset.kind=kind;grid.append(b)
 }
 target.addEventListener('input',refresh);
 window.addEventListener('wxCredentialsChanged',()=>{previous=null;refresh()});
 // Ouvre l’onglet et lance un contrôle de la liste sur le poste choisi.
 window.wxDiagnostic=Object.freeze({open(kind){
  const b=grid.querySelector('[data-kind="'+kind+'"]');
  if(!b||locked()||window.wxFeatures?.can('Toolbox')===false)return false;
  show('Toolbox');$('at-diagnostic-tab').click();b.click();return true
 }});
 const toolbox=document.getElementById('Toolbox');
 if(toolbox)new MutationObserver(refresh).observe(toolbox,{attributes:true,attributeFilter:['hidden']});
 refresh();
 pack.append(box('card',box('between',node('h2','','Examiner un paquet WAPT'),node('span','tag ok','Lecture seule')),
  node('p','','Sélectionnez un fichier .wapt pour consulter son contenu sans lancer son installation.'),
  box('actions',btn('Choisir un fichier .wapt…','',()=>{
   inspection.clear();send('Inspect',{},'Lecture du paquet…',(text,error)=>inspection.show('Contenu du paquet',text,error))
  },'folder'))));
 const inspection=output(pack);

 // Lecteur local de listes et d'exports. Les guillemets doublés et les retours
 // à la ligne internes à une cellule ne produisent pas de colonnes parasites.
 function parse(text,seps){
  const out=[];let row=[],cell='',quoted=false,closed=false;
  const push=()=>{row.push(cell.trim());cell='';closed=false};
  const flush=()=>{push();if(row.some(Boolean))out.push(row);row=[]};
  for(let i=0;i<text.length;i++){
   const c=text[i];
   if(quoted){
    if(c!=='"')cell+=c;
    else if(text[i+1]==='"'){cell+='"';i++}
    else{quoted=false;closed=true}
   }else if(c==='\r'||c==='\n'){
    flush();if(c==='\r'&&text[i+1]==='\n')i++
   }else if(seps.includes(c))push();
   else if(c==='"'&&!cell.trim()&&!closed){cell='';quoted=true}
   else if(closed&&!/\s/.test(c))throw Error('Une cellule contient du texte après son guillemet de fermeture.');
   else cell+=c
  }
  if(quoted)throw Error('Un guillemet est resté ouvert. Vérifiez le contenu collé.');
  flush();return out
 }
 const clean=v=>String(v??'').trim();
 function action(id,title,cls,run,icon){
  const b=btn(title,cls,run,icon);b.id='at-wapt-'+id;return b
 }
 function manual(id,title,...nodes){
  const n=node('details','at-local inset');n.id='at-'+id+'-manual';
  n.append(node('summary','',title),box('stack',...nodes));
  return n
 }
 function readSource(method,...args){
  const api=window.wxSource;
  if(typeof api?.[method]!=='function'){
   notice('Rouvrez le pack avec le lanceur Windows pour interroger WAPT.','warn');return
  }
  api[method](...args)
 }
 function sourceLabel(data){
  return ['Serveur WAPT',data.server,data.stamp].map(clean).filter(Boolean).join(' · ')
 }
 // Le même relevé à l’écran, avec son âge. Les bilans copiés gardent sourceLabel.
 const showSource=(n,data)=>wxFormat.sentence(n,'Serveur WAPT',clean(data.server),clean(data.stamp)&&wxFormat.dateNode(clean(data.stamp)));
 function warningOf(data,...extra){
  return [data.warning,...extra].map(clean).filter(Boolean).join(' ')
 }
 function revealIfNeeded(card){
  const bottom=document.getElementById('main')?.getBoundingClientRect().bottom||window.innerHeight;
  if(card.getBoundingClientRect().top+158>bottom)card.scrollIntoView({block:'start'})
 }
 const key=v=>clean(v).normalize('NFD').replace(/[\u0300-\u036f]/g,'').toLowerCase().replace(/[^a-z0-9]/g,'');
 const aliases={
  name:['computer_name','computername','nom du poste','nom de la machine','nom ordinateur','nom de l’ordinateur','nom du PC','host name','nom d’hôte','nom de l’hôte','computer_fqdn','fqdn','nom DNS','ordinateur','machine','poste','host','nom'],
  uuid:['uuid','host_uuid','computer_uuid','uuid du poste','uuid de la machine','uuid hôte','uuid ordinateur','uuid bios','uuid système','system_uuid'],
  inventory:['last_inventory_on','last_inventory_date','last_inventory','inventory_date','last_inventory_update','dernier inventaire','date dernier inventaire','date du dernier inventaire','date inventaire','inventaire'],
  contact:['last_seen_on','last_seen','last_contact','last_connected_on','dernier contact','date dernier contact','dernier accès','dernière connexion','dernière communication','vu le'],
  status:['host_status','état du poste','statut du poste','état WAPT','statut WAPT','wapt_status','last_update_status','last_audit_status','install_status','état','statut','status','state','résultat'],
  version:['wapt_version','wapt agent version','version WAPT','version de WAPT','version agent WAPT','version de l’agent WAPT','version du client WAPT','version agent','agent_version','version de l’agent','version wapt-get']
 };
 const captions={name:'Nom du poste',uuid:'UUID',inventory:'Dernier inventaire',contact:'Dernier contact',status:'État',version:'Version WAPT'};
 function column(headers,kind){
  const keys=headers.map(key);
  for(const label of aliases[kind]){
   const i=keys.indexOf(key(label));if(i>=0)return i
  }
  return -1
 }
 function readTable(raw){
  let text=raw.replace(/^\uFEFF/,'').replace(/^[\r\n]+/,'');
  const excel=text.match(/^sep=([;,\t|])\s*[\r\n]+/i);
  if(excel)text=text.slice(excel[0].length);
  const first=text.split(/[\n\r]/,1)[0],counts=new Map([['\t',0],[';',0],[',',0],['|',0]]);
  let quoted=false;
  for(const c of first){
   if(c==='"')quoted=!quoted;else if(!quoted&&counts.has(c))counts.set(c,counts.get(c)+1)
  }
  const sep=excel?.[1]||[...counts].sort((a,b)=>b[1]-a[1])[0][0];
  return parse(text,sep)
 }
 function machine(raw,shorten=false){
  const v=clean(raw).replace(/\.$/,'');
  if(!v||v.length>253||!v.split('.').every(t=>/^[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?$/.test(t)))return '';
  const short=v.split('.')[0];
  if(/^\d+$|^0x[0-9a-f]+$|^localhost$/i.test(short)||((shorten||!v.includes('.'))&&short.length>15))return '';
  return (shorten?short:v).toUpperCase()
 }
 function hostName(row,shorten=false){
  return machine(row?.name,shorten)||machine(row?.fqdn,shorten)
 }
 function readNames(raw,shorten){
  const source=raw.replace(/^\uFEFF/,'');
  const head=source.replace(/^\s*(?:sep=[;,\t|]\s*[\r\n]+)?/i,'').split(/[\r\n]/,1)[0];
  const index=column(parse(head,'\t|,;')[0]||[],'name');
  const cells=index>=0&&/[\r\n]/.test(source)?readTable(source).slice(1).map(r=>r[index]):parse(source,'\t|,;').flat();
  const names=new Set(),duplicates=new Set(),invalid=[];
  for(const item of cells){
   if(!clean(item))continue;
   const pc=machine(item,shorten);
   if(!pc)invalid.push(item);else if(names.has(pc))duplicates.add(pc);else names.add(pc)
  }
  return {names,duplicates,invalid}
 }

 // La navigation prépare une sélection. Elle ne lance jamais le bilan.
 function selection(parent){
  const choices=box('actions at-options'),count=node('span','stats');
  const preview=area('at-filter-'+parent.id,'Aucun poste dans cette sélection.');
  preview.classList.add('at-filter');preview.readOnly=true;preview.setAttribute('aria-label','Filtre WAPT');
  const copy=btn('Copier le filtre','',()=>transfer(preview.value),'copy');
  const columnBtn=btn('Copier en colonne','outline',()=>transfer(current.join('\r\n')),'list');
  const save=btn('Enregistrer…','outline',()=>transfer(current.join('\r\n'),true),'download');
  const fleet=document.getElementById('fleetInput'),nav=document.querySelector('nav [data-go="Parc"]');
  const prepare=btn('Préparer le bilan','soft',()=>{
   if(!current.length)return;
   if(window.wxSource?.prepare){window.wxSource.prepare([...current]);return}
   if(!fleet||!nav)return;
   fleet.value=current.join('\n');fleet.dispatchEvent(new Event('input',{bubbles:true}));nav.click();
   notice(quantity(current.length,'poste')+' dans la sélection. Vérifiez la liste avant de lancer le bilan.')
  },'fleet');
  prepare.hidden=(!fleet||!nav)&&!window.wxSource?.prepare;
  const view=box('card at-selection',box('between',node('h2','','Filtre WAPT'),count),choices,preview,
   box('actions',copy,columnBtn,save,prepare));
  parent.append(view);view.hidden=true;
  let current=[];
  function choose(button,names){
   for(const b of choices.children)b.setAttribute('aria-pressed',String(button===b));
   current=[...names];
   count.textContent=quantity(current.length,'poste');
   preview.value=current.join('|');
   for(const button of [copy,columnBtn,save,prepare])button.disabled=!current.length
  }
  return {
   hide(){view.hidden=true;choices.replaceChildren();current=[];preview.value='';count.textContent=''},
   display(options){
    choices.replaceChildren();view.hidden=false;
    const active=options.findIndex(([,values])=>values.size>0);
    options.forEach(([label,values],i)=>{
     const button=btn(label,'outline',()=>choose(button,values));
     button.append(node('span','tag',String(values.size)));button.setAttribute('aria-pressed','false');
     choices.append(button);if(i===Math.max(0,active))choose(button,values)
    })
   }
  }
 }
 const a=area('at-list-a','Une colonne, un filtre WAPT ou un export avec en-tête');
 const b=area('at-list-b','Collez la liste à rapprocher de la liste A');
 const shorten=node('input');shorten.type='checkbox';
 const label=node('label','check');label.append(shorten,'Comparer les noms courts, sans domaine');
 const countAB=node('span','stats'),rejected=box('note warning');rejected.hidden=true;
 function listInput(id,area){
  const title='Liste '+id.toUpperCase();
  const origin=node('p','small at-source');
  function reset(){origin.hidden=true;origin.textContent=''}
  reset();area.addEventListener('input',reset);
  const load=action(id,'Depuis WAPT','soft at-switch',()=>{
   readSource('hosts',data=>{
    const records=Array.isArray(data?.hosts)?data.hosts:[];
    const names=records.map(row=>hostName(row)).filter(Boolean);
    if(!names.length){notice(data?.warning||'Aucun nom de poste disponible dans WAPT.','warn');return}
    area.value=names.join('\n');clearCompare();
    const omitted=records.length-names.length;
    const message=warningOf(data,omitted?quantity(omitted,'nom')+' hors filtre.':'');
    showSource(origin,data);if(message)origin.append('\n'+message);origin.hidden=false;
    notice(title+' · '+quantity(names.length,'poste')+' depuis WAPT.',message?'warn':'ok')
   })
  },'inventory');
  load.setAttribute('aria-label','Remplir la liste '+id.toUpperCase()+' depuis WAPT');
  const lbl=node('label','',title);lbl.htmlFor=area.id;
  return box('stack',box('between',lbl,load),area,origin)
 }
 compare.append(box('card',node('h2','','Rapprocher deux listes'),
  box('cols',listInput('a',a),listInput('b',b)),label,
  box('between',box('actions',btn('Comparer','',runCompare,'list'),btn('Intervertir','outline',()=>{
   [a.value,b.value]=[b.value,a.value];a.dispatchEvent(new Event('input'));b.dispatchEvent(new Event('input'));runCompare()
  },'rotate'),btn('Effacer','link',()=>{resetCompare();a.focus()})),countAB),rejected));
 const abOutput=selection(compare);
 function clearCompare(){abOutput.hide();note(rejected);countAB.textContent=''}
 function resetCompare(){for(const area of [a,b]){area.value='';area.dispatchEvent(new Event('input'))}}
 for(const input of [a,b,shorten])input.addEventListener('input',clearCompare);
 function runCompare(){
  clearCompare();
  try{
   const left=readNames(a.value,shorten.checked),right=readNames(b.value,shorten.checked);
   const A=left.names,B=right.names;
   const diff=(x,y)=>new Set([...x].filter(n=>!y.has(n)));
   const both=new Set([...A].filter(n=>B.has(n))),all=new Set([...A,...B]);
   const bad=[...left.invalid,...right.invalid];
   if(!all.size)throw Error('Collez une liste avec au moins un nom de poste valide.');
   if(bad.length)note(rejected,quantity(bad.length,'cellule')+' hors filtre · '+bad.slice(0,3).map(v=>v.slice(0,65)).join(' · '),true);
   countAB.textContent=A.size+' en A · '+B.size+' en B · '+both.size+' en commun';
   abOutput.display([['A sans B',diff(A,B)],['B sans A',diff(B,A)],['En commun',both],
    ['Ensemble A + B',all],['Doublons de A',left.duplicates],['Doublons de B',right.duplicates]]);
   notice('Comparaison terminée. Les filtres contiennent des noms uniques.',bad.length?'warn':'ok')
  }catch(e){note(rejected,e.message,true);notice(e.message,'error')}
 }

 // Inventaire WAPT en mémoire ou fichier local. Les deux dates ont des sens différents.
 function readDate(s){
  if(/^\d{10}(?:\d{3})?$/.test(s))return Number(s)*(s.length===10?1000:1);
  if(/^\d{5}(?:[.,]\d+)?$/.test(s))return Date.UTC(1899,11,30)+Number(s.replace(',','.'))*86400000;
  const m=s.match(/^(\d{1,4})[-/.](\d{1,2})[-/.](\d{1,4})(?:[ T](\d{1,2}):(\d{2})(?::(\d{2})(?:[.,]\d+)?)?(?:\s*(Z|[+-]\d{2}:?\d{2}))?)?$/i);
  if(!m)return NaN;
  const [y,d]=m[1].length===4?[m[1],m[3]]:[m[3],m[1]];
  const day=new Date(Date.UTC(+y,+m[2]-1,+d));
  if(y.length!==4||day.getUTCFullYear()!==+y||day.getUTCMonth()!==+m[2]-1||day.getUTCDate()!==+d||Number(m[4]||0)>23)return NaN;
  const two=x=>String(x||0).padStart(2,'0');
  return Date.parse(y+'-'+two(m[2])+'-'+two(d)+'T'+two(m[4])+':'+two(m[5])+':'+two(m[6])+(m[7]||''))
 }
 function failed(s){
  if(s[0]==='{'){
   try{
    const j=JSON.parse(s),e=j.errors??j.error;
    if(Array.isArray(e)?e.length:e&&e!=='0'&&e!=='false'&&e!=='[]')return true;
    s=clean(j.status||j.host_status||j.state||j.result)
   }catch{return false}
  }
  const normalized=s.normalize('NFD').replace(/[\u0300-\u036f]/g,'').toLowerCase().replace(/_/g,' ');
  return /\b(error|errors|erreurs?|failed|failure|echecs?|ko|critical|critique)\b/.test(
   normalized.replace(/\b(no|zero|0|sans|aucune?)\s+(errors?|erreurs?|echecs?)\b/g,''))
 }
 function summarize(table,map,days,reference,source){
  const get=(r,f)=>clean(r[map[f]]);
  const empty=s=>/^(?:[-–—]|n\/a|none|null|jamais|never|inconnu)$/i.test(s)?'':s;
  const rows=table.map((r,i)=>{
   const uuid=empty(get(r,'uuid')).replace(/^\{(.+)\}$/,'$1').toUpperCase();
   return {line:i+1,name:machine(get(r,'name')),uuid,version:empty(get(r,'version')),r}
  });
  const grouped=key=>{
   const counts=new Map();
   for(const row of rows)if(row[key])counts.set(row[key],(counts.get(row[key])||0)+1);
   return counts
  };
  const names=grouped('name'),uuids=grouped('uuid');
  const versions=[...grouped('version')].sort((a,b)=>b[1]-a[1]||a[0].localeCompare(b[0],'fr',{numeric:true}));
  const baseline=reference||versions[0]?.[0]||'';
  const lines=[(source?sourceLabel(source):'Export WAPT')+' · '+rows.length+' lignes de données · '+names.size+' noms distincts'];
  if(source?.warning)lines.push(source.warning);
  const groups=[],flagged=new Set();
  const add=(label,predicate,info=()=>'',anomaly=true)=>{
   const affected=rows.filter(predicate),list=new Set();
   for(const row of affected){
    if(row.name)list.add(row.name);
    if(anomaly)flagged.add(row.line)
   }
   groups.push({label,affected,list,info})
  };
  if(map.name>=0){
   add('Noms répétés',r=>names.get(r.name)>1);
   add('Nom absent ou invalide',r=>!r.name)
  }
  if(map.uuid>=0){
   add('UUID répétés',r=>uuids.get(r.uuid)>1,r=>r.uuid);
   add('UUID absent',r=>!r.uuid)
  }
  const now=Date.now();
  for(const [field,label] of [['inventory','Inventaire'],['contact','Contact']])if(map[field]>=0){
   for(const row of rows)row[field]=readDate(empty(get(row.r,field)));
   const info=row=>get(row.r,field)||'date absente';
   add(label+' > '+days+' j',r=>now-r[field]>days*86400000,info);
   add(label+' non daté',r=>!Number.isFinite(r[field]),info);
   if(rows.some(r=>r[field]>now+86400000))add(label+' futur',r=>r[field]>now+86400000,info)
  }
  if(map.status>=0)add('État en erreur',r=>failed(get(r.r,'status')),r=>get(r.r,'status').slice(0,120));
  if(map.version>=0){
   if(baseline)add('Autre version',r=>!!r.version&&r.version!==baseline,r=>r.version);
   add('Version absente',r=>!r.version)
  }
  const missing=Object.keys(captions).filter(k=>map[k]<0).map(k=>captions[k]);
  if(missing.length)lines.push('Données indisponibles · '+missing.join(', '));
  if(versions.length)lines.push('Version de référence · '+baseline,'Répartition · '+versions.map(([v,n])=>v+' × '+n).join(' / '));
  const summary=groups.map(g=>g.label+' · '+quantity(g.affected.length,'ligne'));
  lines.push('',...summary);
  for(const g of groups)if(g.affected.length){
   lines.push('',g.label);
   for(const row of g.affected){
    const detail=clean(g.info(row)).replace(/[\r\n\t]+/g,' ');
    lines.push(['Enregistrement '+row.line,row.name||'Nom indisponible',detail].filter(Boolean).join(' · '))
   }
  }
  const filters=groups.filter(g=>g.list.size).map(g=>[g.label,g.list]);
  filters.unshift(['À vérifier',new Set(rows.filter(r=>flagged.has(r.line)&&r.name).map(r=>r.name))]);
  filters.push(['Tous les postes',new Set(names.keys())]);
  return {versions,baseline,missing,summary,filters,count:rows.length,flagged:flagged.size,names:names.size,report:lines.join('\r\n')}
 }
 const raw=area('at-csv','Collez l’en-tête et les lignes du tableau, ou ouvrez le fichier exporté.');
 const open=node('input');open.type='file';open.accept='.csv,.tsv,.txt';open.hidden=true;
 const days=node('input','at-days');days.type='number';days.min='1';days.max='3650';days.value='30';
 days.setAttribute('aria-label','Seuil d’ancienneté en jours');
 const ageLabel=node('label','row small');ageLabel.append('Ancienneté',days,'jours');
 const issue=box('note warning');issue.hidden=true;
 const columns=node('details','inset'),mapping=box('trio');
 columns.append(node('summary','','Associer les colonnes'),mapping);columns.hidden=true;
 const selects={};
 for(const [id,title] of Object.entries(captions)){
  const s=node('select');s.onchange=()=>renderAudit(true);selects[id]=s;mapping.append(field(title,s))
 }
 const overview=box('card'),summary=node('pre','panel-log at-report'),ref=node('select','at-versions');
 ref.setAttribute('aria-label','Version WAPT de référence');
 const versionBar=box('actions',node('span','small','Version WAPT de référence'),ref);
 const totals=box('counts'),warnings=box('note');
 const report=node('details');report.append(node('summary','','Afficher le rapport détaillé'),summary);
 const counts=box('actions');
 let table=[],currentReport='',generation=0,liveAudit=null;
 const auditTitle=node('h2','at-source');
 overview.append(auditTitle,totals,counts,versionBar,warnings,report,
  box('actions',btn('Copier le rapport','outline',()=>transfer(currentReport),'copy'),
   btn('Enregistrer le rapport…','outline',()=>transfer(currentReport,true),'download')));
 overview.hidden=true;
 const auditManual=manual('export','Utiliser un fichier ou un tableau local',field('CSV ou TSV avec en-têtes',raw),open,
  box('actions',btn('Analyser','',readAudit,'scan'),btn('Ouvrir un export…','outline',()=>open.click(),'folder'),
  btn('Effacer','link',()=>{raw.value='';resetAudit();raw.focus()})),columns);
 csv.append(box('card',box('between',node('h2','','Inventaire du parc'),node('span','tag ok','Lecture seule')),
  node('p','','Repérez les doublons, les inventaires anciens, les agents en erreur et les versions différentes.'),
  box('between',box('actions',action('hosts','Analyser depuis WAPT','',()=>readLiveAudit(false),'inventory'),
   action('refresh','Actualiser','outline',()=>readLiveAudit(true),'rotate')),ageLabel),issue,auditManual),overview);
 const auditOutput=selection(csv);
 function resetAudit(){
  generation++;currentReport='';table=[];liveAudit=null;columns.hidden=overview.hidden=true;note(issue);auditOutput.hide();
  for(const s of Object.values(selects))s.replaceChildren();
  ref.replaceChildren();totals.replaceChildren();counts.replaceChildren();note(warnings);
  auditTitle.textContent=summary.textContent=''
 }
 function readLiveAudit(refresh){
  resetAudit();
  readSource('hosts',data=>{
   resetAudit();auditManual.open=false;
   const records=Array.isArray(data?.hosts)?data.hosts:[];
   if(!records.length){note(issue,data?.warning||'Aucun poste visible dans WAPT.',true);return}
   const keys=Object.keys(captions),map={};
   table=records.map(record=>keys.map(field=>field==='name'?hostName(record):clean(record?.[field])));
   for(const [i,key] of keys.entries()){
    map[key]=key==='name'||table.some(r=>r[i])?i:-1
   }
   liveAudit={map,stamp:clean(data.stamp),server:clean(data.server),warning:clean(data.warning)};
   renderAudit(true)
  },refresh)
 }
 function readAudit(){
  resetAudit();
  try{
   const [header,...data]=readTable(raw.value);
   if(!header||!data.length)throw Error('Ajoutez la ligne d’en-tête et au moins un poste.');
   if(header.length>500)throw Error('Trop de colonnes détectées. Vérifiez le séparateur de l’export.');
   table=data;
   for(const [field,s] of Object.entries(selects)){
    s.replaceChildren(new Option('Non associée','-1'));
    header.forEach((v,i)=>s.add(new Option((i+1)+' · '+(v||'Sans en-tête').slice(0,100),String(i))));
    s.value=String(column(header,field))
   }
   columns.hidden=false;columns.open=Object.values(selects).every(s=>s.value==='-1');
   const malformed=data.filter(r=>r.length!==header.length).length;
   if(malformed)note(issue,quantity(malformed,'ligne')+' avec un nombre de colonnes différent de l’en-tête. Vérifiez le séparateur et les associations.',true);
   renderAudit(true)
  }catch(e){note(issue,e.message,true);notice(e.message,'error')}
 }
 function renderAudit(reset){
  overview.hidden=true;auditOutput.hide();currentReport='';
  if(!table.length)return;
  if(!days.value||!days.checkValidity()){notice('Choisissez un seuil entier entre 1 et 3 650 jours.','warn');return}
  const map=liveAudit?.map||Object.fromEntries(Object.entries(selects).map(([k,s])=>[k,Number(s.value)]));
  const fields=Object.values(map).filter(v=>v>=0);
  if(!fields.length||fields.length!==new Set(fields).size){
   columns.open=true;notice(fields.length?'Associez une seule fonction à chaque colonne.':'Aucun en-tête reconnu. Associez les colonnes disponibles.','warn');return
  }
  const data=summarize(table,map,Number(days.value),reset?'':ref.value,liveAudit);
  if(liveAudit)showSource(auditTitle,liveAudit);else auditTitle.textContent='Bilan de l’export';
  currentReport=data.report;overview.hidden=false;
  totals.replaceChildren();
  for(const [n,title] of [[data.count,'lignes'],[data.names,'postes identifiés'],[data.flagged,'lignes à vérifier']]){
   const label=node('span');label.append(node('b','',n),' '+title);totals.append(label)
  }
  counts.replaceChildren(...data.summary.map(v=>node('span',v.endsWith('· 0 ligne')?'tag':'tag warn',v.replace(/ lignes?$/,''))));
  versionBar.hidden=!data.versions.length;
  ref.replaceChildren();
  for(const [version,count] of data.versions)ref.add(new Option(version+' · '+quantity(count,'ligne'),version));
  ref.value=data.baseline;ref.title='Par défaut, la version la plus fréquente dans cet inventaire.';
  const missing=data.missing.length?'Données indisponibles · '+data.missing.join(', ')+'.'+(liveAudit?'':' Vérifiez les associations ci-dessus.'):'';
  note(warnings,[liveAudit?.warning,missing].filter(Boolean).join(' '),true);
  summary.textContent=data.report;
  if(data.names)auditOutput.display(data.filters);
  if(reset)revealIfNeeded(overview);
  notice('Analyse terminée. Les filtres comptent les noms uniques.',data.flagged||!data.names||liveAudit?.warning?'warn':'ok')
 }
 raw.oninput=resetAudit;
 days.onchange=()=>renderAudit(false);ref.onchange=()=>renderAudit(false);
 open.onchange=async()=>{
  const file=open.files[0];open.value='';if(!file)return;
  resetAudit();const id=generation;
  try{
   const bytes=new Uint8Array(await file.arrayBuffer());if(id!==generation)return;
   let text;
   if(bytes[0]===255&&bytes[1]===254)text=new TextDecoder('utf-16le').decode(bytes);
   else if(bytes[0]===254&&bytes[1]===255)text=new TextDecoder('utf-16be').decode(bytes);
   else{
    try{text=new TextDecoder('utf-8',{fatal:true}).decode(bytes)}
    catch{text=new TextDecoder('windows-1252').decode(bytes)}
   }
   raw.value=text;readAudit()
  }catch{note(issue,'Lecture impossible. Vérifiez le fichier puis réessayez.',true)}
 };

 // Suivi par paquet. Distinguer les postes non signalés, les conflits et les échecs.
 const deployment=area('at-deploy-source','Poste;Paquet;Version;Statut\nPC01;outil;2.0-1;OK');
 const expected=area('at-deploy-expected','Laissez vide pour tout le parc WAPT ou indiquez les noms des postes attendus.');
 const shortPC=node('input');shortPC.type='checkbox';
 const shortLabel=node('label','check');shortLabel.append(shortPC,'Comparer les noms courts, sans domaine');
 const problem=box('note warning'),configure=node('details','inset'),association=box('cols');
 configure.append(node('summary','','Associer les quatre colonnes'),association);
 const fields={
  name:['Poste',aliases.name],
  package:['Paquet',['paquet','nom du paquet','paquet wapt','package','package name','package id','nom paquet','wapt package','package.package']],
  version:['Version du paquet',['version','package version','version du paquet','version paquet','installed version','version installée','package.version','version du paquet installé']],
  status:['Statut du paquet',['install status','package status','status','statut','état','state','statut du paquet','état du paquet','état installation','statut installation','statut d’installation','état d’installation','résultat']]
 };
 const linkFields={};
 for(const [id,[caption]] of Object.entries(fields)){
  const s=node('select');s.onchange=()=>{local.clear();preparePackages()};linkFields[id]=s;association.append(field(caption,s))
 }
 const packages=new Map(),catalog=new Map();
 // Les champs restent éditables, y compris depuis le dépôt et pour une version hors catalogue.
 function packageFields(prefix,id,index){
  const name=node('input'),version=node('input');
  for(const [input,key,hint] of [[name,'package','Nom exact du paquet'],[version,'version','Ex. 2.1-1']]){
   input.id='at-'+prefix+'-'+key;input.placeholder=hint;input.autocomplete='off';input.spellcheck=false
  }
  const picker=window.wxPackages.create({id,versions:true,onPick:(label,value)=>{
   hideReview();name.value=clean(label);version.value=clean(value)
  }});
  const reflect=()=>picker.reflect(name.value.trim(),version.value.trim());
  function suggest(){
   const versions=index.get(name.value.trim().toLowerCase())?.versions;
   version.value=versions?.size===1?versions.values().next().value:''
  }
  name.oninput=()=>{hideReview();suggest();reflect()};
  version.oninput=()=>{hideReview();reflect()};
  function load(rows){
   picker.load(rows);
   if(!version.value.trim())suggest();
   reflect()
  }
  function clear(){name.value=version.value='';picker.clear()}
  return {name,version,picker,load,clear}
 }
 const local=packageFields('deploy','at-local-package-list',packages);
 const direct=packageFields('wapt','at-wapt-package-list',catalog);
 const {name:pkg,version}=local,{name:directPackage,version:directVersion}=direct;
 const choices=box('stack',local.picker.root,box('cols',field('Paquet à contrôler',pkg),field('Version cible exacte',version)),
  box('actions',btn('Établir le suivi','',review,'scan'),node('span','small','Une version cible peut être absente du fichier.')));
 const title=node('h2','path'),stats=box('stats'),badges=box('actions'),explanation=box('note');
 const details=node('details'),log=node('pre','panel-log at-report');
 details.append(node('summary','','Détail par poste'),log);
 const summaryCard=box('card',title,stats,badges,explanation,details,
  box('actions',btn('Copier le rapport','outline',()=>transfer(log.textContent),'copy'),
   btn('Enregistrer le rapport…','outline',()=>transfer(log.textContent,true),'download')));
 const catalogInfo=node('p','at-source');
 const localReview=manual('suivi','Utiliser un tableau local',
  node('p','','Collez un CSV ou TSV avec en-têtes et une ligne par couple poste et paquet. Sans liste attendue, seuls les postes du paquet sont comptés.'),
  field('Export des statuts',deployment),
  box('actions',btn('Lire l’export','',readDeployment,'inventory'),btn('Effacer','link',()=>{
   deployment.value='';expected.value='';clearDeployment();deployment.focus()
  })),configure,choices);
 rollout.append(box('card',box('between',node('h2','','Contrôler un déploiement'),node('span','tag ok','Lecture seule')),
  box('cols',field('Paquet WAPT',directPackage),field('Version cible exacte',directVersion)),
  box('actions',action('review','Vérifier dans WAPT','',loadDeployment,'scan'),
   action('catalog','Charger le catalogue','outline',loadCatalog,'inventory')),catalogInfo,direct.picker.root,
  field('Postes attendus · facultatif',expected),shortLabel,problem,localReview),summaryCard);
 catalogInfo.hidden=true;
 const resume=selection(rollout);
 let records=[],session=0;
 function hideReview(){
  summaryCard.hidden=true;log.textContent=title.textContent=stats.textContent='';
  badges.replaceChildren();note(problem);note(explanation);resume.hide()
 }
 function clearDeployment(){
  hideReview();records=[];packages.clear();configure.hidden=choices.hidden=true;local.clear();
  for(const s of Object.values(linkFields))s.replaceChildren()
 }
 clearDeployment();
 deployment.oninput=clearDeployment;expected.oninput=hideReview;
 shortPC.onchange=()=>{hideReview();if(records.length)preparePackages()};
 function failReview(text){note(problem,text,true);notice(text,'warn')}
 function loadCatalog(){
  const id=session;
  readSource('catalog',data=>{
   if(id!==session)return;
   catalog.clear();
   const rows=Array.isArray(data?.packages)?data.packages:[];
   for(const p of rows){
    const name=clean(p?.name),version=clean(p?.version),k=name.toLowerCase();
    if(!name)continue;
    if(!catalog.has(k))catalog.set(k,{name,versions:new Set()});
    if(version)catalog.get(k).versions.add(version)
   }
   direct.load(rows);
   const label=catalog.size?quantity(catalog.size,'paquet')+' dans le catalogue. Choisissez une version ou saisissez-la manuellement.':'Catalogue vide. Saisissez le nom et la version du paquet.';
   catalogInfo.textContent=[label,data?.warning].filter(Boolean).join(' ');catalogInfo.hidden=false;
   (catalog.size?direct.picker.search:directPackage).focus()
  })
 }
 function loadDeployment(){
  hideReview();
  const label=directPackage.value.trim(),goal=directVersion.value.trim(),short=shortPC.checked;
  if(!label||!goal){failReview('Indiquez le paquet et sa version cible exacte.');(!label?directPackage:directVersion).focus();return}
  const id=session,expectedText=expected.value;
  let list;
  try{list=expectedNames()}catch(e){failReview(e.message);return}
  readSource('package',label,data=>{
   if(id!==session||label!==directPackage.value.trim()||goal!==directVersion.value.trim()||short!==shortPC.checked||expectedText!==expected.value)return;
   try{
    if(!Array.isArray(data?.hosts)||!Array.isArray(data?.rows))throw Error('Réponse incomplète du serveur WAPT.');
    const hosts=new Set(),duplicates=new Set(),aliases=new Map(),uuids=new Map();
    let ignored=0;
    for(const row of data.hosts){
     const name=hostName(row,short),fqdn=machine(row?.fqdn,short);
     if(!name){ignored++;continue}
     if(hosts.has(name))duplicates.add(name);
     hosts.add(name);
     const uuid=clean(row?.uuid).replace(/^\{(.+)\}$/,'$1').toUpperCase();
     if(uuid){
      if(uuids.has(uuid)&&uuids.get(uuid)!==name){
       duplicates.add(name);duplicates.add(uuids.get(uuid))
      }
      uuids.set(uuid,name)
     }
     if(fqdn){
      if(aliases.has(fqdn)&&aliases.get(fqdn)!==name){
       duplicates.add(name);duplicates.add(aliases.get(fqdn))
      }
      aliases.set(fqdn,name)
     }
    }
    if(!hosts.size)throw Error(data.warning||'Aucun poste exploitable dans le parc WAPT.');
    const canonical=name=>aliases.get(name)||name;
    const scope=list?new Set([...list].map(canonical)):hosts;
    const pack={label,rows:new Map()};
    for(const row of data.rows){
     const name=canonical(hostName(row,short));
     if(!name||clean(row?.package).toLowerCase()!==label.toLowerCase()){ignored++;continue}
     if(!pack.rows.has(name))pack.rows.set(name,[]);
     pack.rows.get(name).push({v:clean(row.version),status:clean(row.status)})
    }
    const warning=warningOf(data,ignored?quantity(ignored,'ligne')+' non exploitable'+(ignored>1?'s':'')+'.':'');
    localReview.open=false;
    displayReview(pack,goal,scope,hosts,!!list,{label:sourceLabel(data),duplicates,warning})
   }catch(e){failReview(e.message)}
  })
 }
 function readDeployment(){
  clearDeployment();
  try{
   const [header,...data]=readTable(deployment.value);
   if(!header||!data.length)throw Error('Ajoutez les en-têtes et au moins une ligne de statut.');
   if(header.length>500)throw Error('Vérifiez les séparateurs de l’export.');
   records=data;
   for(const [id,s] of Object.entries(linkFields)){
    const labels=new Set(fields[id][1].map(key));
    const hits=[];
    s.replaceChildren(new Option('À choisir','-1'));
    header.forEach((v,i)=>{
     s.add(new Option((i+1)+' · '+(v||'Sans en-tête').slice(0,100),String(i)));
     if(labels.has(key(v)))hits.push(i)
    });
    s.value=hits.length===1?String(hits[0]):'-1'
   }
   configure.hidden=false;configure.open=false;preparePackages()
  }catch(e){failReview(e.message)}
 }
 function preparePackages(){
  hideReview();choices.hidden=true;packages.clear();
  const map=Object.fromEntries(Object.entries(linkFields).map(([k,s])=>[k,Number(s.value)]));
  if(Object.values(map).includes(-1)||new Set(Object.values(map)).size!==4){
   configure.open=true;failReview('En-têtes absents, ambigus ou en conflit. Associez quatre colonnes distinctes.');return
  }
  for(const [i,row] of records.entries()){
   const name=machine(row[map.name],shortPC.checked),label=clean(row[map.package]);
   if(!name||!label){failReview('Poste invalide ou paquet manquant à l’enregistrement '+(i+1)+'. Vérifiez les données et les colonnes.');return}
   const id=label.toLowerCase();
   if(!packages.has(id))packages.set(id,{label,rows:new Map(),versions:new Set()});
   const pack=packages.get(id),v=clean(row[map.version]),status=clean(row[map.status]);
   if(v)pack.versions.add(v);
   if(!pack.rows.has(name))pack.rows.set(name,[]);
   pack.rows.get(name).push({v,status})
  }
  const rows=[];
  for(const {label:name,versions} of packages.values()){
   if(!versions.size)rows.push({name,version:''});
   else for(const version of versions)rows.push({name,version})
  }
  if(!packages.has(pkg.value.trim().toLowerCase())){
   pkg.value=packages.size===1?rows[0].name:'';version.value=''
  }
  choices.hidden=false;local.load(rows);notice(quantity(packages.size,'paquet')+' dans l’export. Vérifiez la version cible.')
 }
 function expectedNames(){
  if(!expected.value.trim())return null;
  const parsed=readNames(expected.value,shortPC.checked);
  if(!parsed.names.size||parsed.invalid.length)throw Error('Corrigez la liste des postes attendus. Seuls les noms de postes sont acceptés.');
  return parsed.names
 }
 function review(){
  hideReview();
  try{
   const pack=packages.get(pkg.value.trim().toLowerCase()),goal=version.value.trim();
   if(!pack||!goal)throw Error('Sélectionnez un paquet et indiquez sa version cible.');
   const list=expectedNames(),all=new Set();
   for(const p of packages.values())for(const name of p.rows.keys())all.add(name);
   displayReview(pack,goal,list||new Set(pack.rows.keys()),all,!!list,null)
  }catch(e){failReview(e.message)}
 }
 function displayReview(pack,goal,scope,all,scoped,live){
   const labels=['OK','Échecs','Autre version','Indéterminé','Hors cible',live?'Absents du parc WAPT':'Absents de l’export'];
   if(live)labels.push('Paquet non signalé');
   const groups=labels.map(label=>[label,new Set()]);
   const retry=new Set(),conflicts=new Set(),lines=[];
   const success=new Set(['ok','installed','success','successful','done','installe','installee','succes','reussi','reussie','conforme','installationreussie']);
   function category(status){return success.has(key(status))?'ok':failed(status)||['fail','failure','broken'].includes(key(status))?'error':key(status)}
   for(const name of new Set([...scope,...pack.rows.keys()])){
    const entries=pack.rows.get(name)||[],first=entries[0];
    const conflict=entries.some(r=>r.v!==first.v||category(r.status)!==category(first.status));
    let index,reason='';
    if(!scope.has(name))index=4;
    else if(!all.has(name))index=5;
    else if(live?.duplicates.has(name)){index=3;reason='Identité de poste ambiguë';conflicts.add(name)}
    else if(!entries.length){index=live?6:3;reason=live?'Aucun statut pour ce paquet':'Présent pour un autre paquet uniquement'}
    else if(conflict){index=3;reason='Lignes contradictoires';conflicts.add(name)}
    else if(category(first.status)==='error')index=1;
    else if(category(first.status)!=='ok'||!first.v)index=3;
    else index=first.v===goal?0:2;
    groups[index][1].add(name);
    if(index!==0&&index!==4)retry.add(name);
    const observed=[...new Set(entries.map(r=>(r.v||'version absente')+' / '+(r.status||'état absent')))];
    lines.push([name,groups[index][0],reason,observed.join(' | ')].filter(Boolean).join(' · '))
   }
   title.textContent=pack.label+' · version cible '+goal;
   stats.textContent=groups[0][1].size+' sur '+scope.size+' conformes · '+retry.size+' à vérifier';
   badges.replaceChildren(...groups.map(([label,set],i)=>node('span','tag '+(i===0?'ok':set.size&&i!==4?'warn':''),label+' · '+set.size)));
   const help=(live?[live.label,scoped?'Liste attendue fournie.':'Périmètre des postes visibles dans WAPT.',
    'Un paquet non signalé reste à vérifier. Son absence des résultats ne prouve pas un échec.',live.warning].filter(Boolean).join(' '):
    scoped?'L’absence d’un poste dans l’export ne permet pas de savoir si le paquet est installé. Vérifiez son inventaire.':'Sans liste attendue, seuls les postes du paquet choisi sont comptés.')+
    (conflicts.size?' Les conflits sont classés dans « Indéterminé ».':'');
   note(explanation,help,!!(conflicts.size||live?.warning));
   log.textContent=[title.textContent,stats.textContent,...groups.map(([label,s])=>label+' · '+s.size),help,'',...lines].join('\r\n');
   summaryCard.hidden=false;
   const filters=[['À vérifier',retry],...groups];
   if(conflicts.size)filters.push(['Conflits',conflicts]);
   resume.display(filters);
   revealIfNeeded(summaryCard);
   notice('Suivi calculé. Un bilan ne démarre que sur demande.',retry.size||live?.warning?'warn':'ok')
 }
 window.addEventListener('wxClear',()=>{
  session++;resetCompare();resetAudit();clearDeployment();catalog.clear();
  for(const item of [raw,open,deployment,expected])item.value='';
  direct.clear();catalogInfo.textContent='';catalogInfo.hidden=true;
  inspection.clear();diagnostic.clear();refresh()
 })
})();
