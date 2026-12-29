;(()=>{
 'use strict';
 // Les noms viennent de la session. Leur lecture n’exécute aucun rapport.
 const clean=v=>String(v??'').trim();
 const norm=v=>clean(v).normalize('NFD').replace(/\p{M}/gu,'').toLowerCase();
 const valid=id=>/^[1-9]\d{0,8}$/.test(id);
 function reportEntries(fallback=[]){
  const entries=new Map();
  const records=window.wxReports?.list?window.wxReports.list()??[]:Array.from(fallback,([id,name])=>({id,name}));
  for(const record of records){
   const id=clean(record.id);
   if(!valid(id)||entries.has(id))continue;
   const note=record.titleStatus==='masked'?'Titre masqué':record.titleStatus==='missing'?'Titre absent':'';
   entries.set(id,{title:(!note&&clean(record.name))||'Rapport '+id,note})
  }
  return entries
 }
 const node=(tag,cls='',text='')=>{
  const n=document.createElement(tag);n.className=cls;n.textContent=text;return n
 };
 const box=(cls,...children)=>{const n=node('div',cls);n.append(...children);return n};
 function glyph(name){
  if(window.icon)return window.icon(name);
  const mark=node('span','',({plus:'+',close:'×',ok:'✓',external:'↗',scan:'⌕'})[name]||'');
  mark.setAttribute('aria-hidden','true');return mark
 }
 function button(label,css,fn,img){
  const n=node('button',css);n.type='button';
  if(img)n.append(glyph(img));if(label)n.append(node('span','',label));
  n.onclick=fn;return n
 }
 document.head.append(node('style','',`
 #widgetCatalogue{width:min(780px,calc(100vw - 28px));height:min(704px,90vh);max-height:calc(100vh - 16px);max-width:100%;padding:0;overflow:hidden;color:var(--ink);border:1px solid var(--line);border-radius:18px}
 #widgetCatalogue[open]{display:flex;flex-direction:column}
 #widgetCatalogue .ca-top{padding:18px 20px 13px;display:grid;grid-template-columns:37px minmax(0,1fr) auto;align-items:center;gap:12px}
 #widgetCatalogue .ca-mark{display:grid;place-items:center;width:37px;height:37px;border-radius:11px;color:white;background:linear-gradient(140deg,#066ff3,#6857eb 68%,#00c7ca);box-shadow:0 4px 11px #356bdf38}
 #widgetCatalogue .ca-mark svg{width:23px;height:23px}
 #widgetCatalogue h2{color:inherit;font-size:18px;line-height:1.3}
 #widgetCatalogue p{margin:3px 0 0;line-height:1.45;font-size:12px;color:var(--secondary)}
 #widgetCatalogue .ca-close{padding:7px;min-width:32px;color:var(--secondary)}
 #widgetCatalogue .ca-tools{padding:0 20px 11px;display:flex;align-items:center;gap:9px;flex-wrap:wrap;border-bottom:1px solid var(--line)}
 #widgetCatalogue .ca-find{position:relative;flex:1;min-width:min(100%,224px)}
 #widgetCatalogue .ca-find svg{width:16px;height:16px;position:absolute;top:50%;left:11px;transform:translateY(-50%);color:var(--secondary);pointer-events:none}
 #widgetCatalogue #widgetSearch{height:36px;padding:7px 10px 7px 34px;border-radius:10px;font-size:13px;width:100%}
 #widgetCatalogue .ca-filters{display:flex;gap:3px;flex-wrap:wrap}
 #widgetCatalogue button{min-height:31px;gap:5px;font-size:12px;border-radius:8px;white-space:normal}
 #widgetCatalogue button svg{width:15px;height:15px}
 #widgetCatalogue .ca-filter{padding:5px 9px;color:var(--secondary);background:transparent}
 #widgetCatalogue .ca-filter:hover,#widgetCatalogue .ca-filter[aria-pressed=true]{color:var(--wx-accent,var(--blue));background:var(--wx-hover,#e6efff)}
 #widgetCatalogue button:focus-visible{outline:2px solid var(--wx-accent,var(--blue));outline-offset:2px}
 #widgetCatalogue .ca-sources{display:flex;align-items:center;gap:7px;flex-wrap:wrap;margin-bottom:12px}
 #widgetCatalogue .ca-sources button{font-size:12px;min-height:32px}
 #widgetCatalogue .ca-body{flex:1;min-height:0;overflow:auto;scrollbar-width:thin;overscroll-behavior:contain;background:var(--wx-bg,#f4f7fc);padding:13px 18px 16px;scroll-padding-block:13px}
 #widgetCatalogue .ca-count{font-size:10.5px;font-weight:650;letter-spacing:.6px;text-transform:uppercase;color:var(--secondary);margin:0 2px 9px}
 #widgetCatalogue .ca-rows{display:grid;gap:8px;grid-template-columns:minmax(0,1fr)}
 #widgetCatalogue .ca-item{display:flex;align-items:center;flex-wrap:wrap;gap:8px 14px;padding:12px 13px;background:var(--surface,#fff);border:1px solid var(--line);border-radius:12px;box-shadow:0 2px 4px #1f487805}
 #widgetCatalogue .ca-item:hover,#widgetCatalogue .ca-item:focus-within{border-color:var(--wx-accent,var(--blue))}
 #widgetCatalogue .ca-name{flex:1 1 270px;min-width:0;overflow-wrap:anywhere}
 #widgetCatalogue .ca-name h3{margin:0;font-size:13.5px;line-height:1.4;color:inherit;font-weight:650}
 #widgetCatalogue .ca-meta{display:flex;gap:4px 8px;align-items:center;flex-wrap:wrap;margin-top:5px;color:var(--secondary);font-size:11.5px}
 #widgetCatalogue .ca-id{font-variant-numeric:tabular-nums;padding:2px 7px;background:var(--wx-soft,#f1f5fb);color:var(--wx-accent,var(--blue));border-radius:7px;font-weight:600}
 #widgetCatalogue .ca-btns{display:flex;align-items:center;gap:5px;flex-wrap:wrap;justify-content:flex-end;margin-left:auto}
 #widgetCatalogue .ca-btns .gradient{padding:6px 12px}
 #widgetCatalogue .ca-btns .link{padding:6px 7px}
 #widgetCatalogue .ca-active{color:var(--teal);display:inline-flex;align-items:center;gap:5px;font-weight:600;font-size:12px;line-height:1.4;padding:5px 9px;background:var(--teal-soft);border-radius:8px}
 #widgetCatalogue .ca-active svg{width:15px;height:15px}
 #widgetCatalogue .ca-help{padding:12px 20px 14px;border-top:1px solid var(--line);display:flex;align-items:start;gap:9px;color:var(--secondary);font-size:12px;line-height:1.5}
 #widgetCatalogue .ca-help svg{width:16px;height:16px;margin-top:1px;color:var(--wx-accent,var(--blue))}
 #widgetCatalogue .ca-empty{padding:24px 12px;text-align:center}
 #widgetCatalogue .ca-empty button{margin-top:12px}
 @media(max-width:620px){
  #widgetCatalogue{width:calc(100vw - 16px);height:calc(100vh - 24px)}
  #widgetCatalogue .ca-top{padding:13px 11px;gap:8px}
  #widgetCatalogue .ca-tools{padding:0 11px 9px}
  #widgetCatalogue .ca-find{flex-basis:100%}
  #widgetCatalogue .ca-body,#widgetCatalogue .ca-help{padding:10px}
  #widgetCatalogue .ca-item{padding:10px}
  #widgetCatalogue .ca-btns{width:100%;justify-content:space-between}
  #widgetCatalogue .ca-btns .link{padding-inline:1px}
 }
 @media(max-height:495px){
  #widgetCatalogue{height:calc(100vh - 18px);overflow:auto}
  #widgetCatalogue .ca-top,#widgetCatalogue .ca-help{padding-block:8px}
  #widgetCatalogue .ca-body{min-height:115px}
 }
 `));
 let current=null,refresh=null;
 window.addEventListener('wxReportsChanged',()=>refresh?.());
 function close(){
  const dialog=current;if(!dialog)return;
  current=refresh=null;
  if(dialog.open)dialog.close();
  dialog.remove();dialog.replaceChildren()
 }
 function open({reports,items=[],add,launch,sources}){
  close();
  const dialog=current=node('dialog');dialog.id='widgetCatalogue';
  dialog.setAttribute('aria-labelledby','widgetHeading');
  dialog.setAttribute('aria-describedby','widgetHint widgetHelp');
  const heading=node('h2','','Ajouter un widget');heading.id='widgetHeading';
  const hint=node('p');hint.id='widgetHint';hint.setAttribute('role','status');
  const exit=button('','link ca-close',close,'close');exit.setAttribute('aria-label','Fermer');exit.title='Fermer (Échap)';
  const top=box('ca-top',box('ca-mark',glyph('plus')),box('',heading,hint),exit);
  const input=node('input');input.type='search';input.autocomplete='off';input.spellcheck=false;input.autofocus=true;
  input.id='widgetSearch';input.placeholder='Nom du rapport ou ID WAPT…';
  input.title='Saisissez un numéro précédé de # pour cibler un ID exact. Flèche bas pour parcourir les résultats.';
  input.setAttribute('aria-label','Rechercher un rapport par nom ou ID WAPT');
  input.setAttribute('aria-controls','widgetResults');
  const filters=box('ca-filters');filters.setAttribute('role','group');filters.setAttribute('aria-label','Affichage au tableau de bord');
  const load=button('Rapports du serveur','outline',()=>{if(!window.wxBusy?.())window.wxReports.load()},'rotate');
  load.id='widgetReportsLoad';load.hidden=!window.wxReports?.load;
  const tools=box('ca-tools',box('ca-find',glyph('scan'),input),load,filters);
  const count=node('div','ca-count'),list=box('ca-rows'),body=box('ca-body',count,list);
  count.setAttribute('role','status');list.id='widgetResults';
  const help=box('ca-help',glyph('info'),node('span','','« Ajouter » crée un compteur sans lancer de requête. « Configurer le graphique » exécute le rapport dans Requêtes WAPT.'));
  help.id='widgetHelp';
  const active=new Map(items.map(item=>[clean(item.id),item]));
  let scope='all',rows,entries;
  refresh=()=>{
   entries=reportEntries(reports);
   hint.textContent=window.wxReports?.status?.()||(entries.size?'Choisissez un rapport par son titre ou son ID.':'Chargez les rapports du serveur ou saisissez un ID.');
   for(const [id,pin] of active)if(valid(id)&&!entries.has(id))entries.set(id,{title:clean(pin.title)||'Rapport '+id,note:'Épingle hors catalogue'});
   rows=Array.from(entries,([id,{title,note}])=>{
    const pin=active.get(id);
    return {id,title,note,pin,text:norm([id,title,pin?.title,pin?.section].join(' '))}
   });
   const focus=document.activeElement,choice=focus?.dataset.add?'add':'launch',id=focus?.dataset[choice];
   const scroll=body.scrollTop;render();body.scrollTop=scroll;
   if(id&&valid(id))(list.querySelector('[data-'+choice+'="'+id+'"]')||input).focus()
  };
  const modes=[['all','Tous'],['new','À ajouter'],['active','Affichés']];
  for(const [id,title] of modes){
   const b=button(title,'ca-filter',()=>{scope=id;render()});
   b.dataset.scope=id;filters.append(b)
  }
  function card({id,title,pin,note}){
   const entry=node('article','ca-item');entry.dataset.reportId=id;
   const name=node('h3','',title);name.id='widgetTitle'+id;entry.setAttribute('aria-labelledby',name.id);
   const meta=box('ca-meta',node('span','ca-id','ID '+id));
   if(note)meta.append(node('span','',note));
   if(pin){
    const custom=clean(pin.title);
    if(custom&&custom!==title)meta.append(node('span','',custom));
    if(clean(pin.section))meta.append(node('span','','Dans « '+clean(pin.section)+' »'))
   }
   function pick(fn){
    if(current!==dialog||!dialog.open||!entry.isConnected||window.wxBusy?.())return;
    close();fn()
   }
   const actions=box('ca-btns');
   const graph=button('Configurer le graphique','link',()=>pick(()=>launch(id)),'external');
   graph.dataset.launch=id;graph.setAttribute('aria-describedby','widgetHelp');
   graph.title='Exécuter le rapport '+id+' dans Requêtes WAPT';
   actions.append(graph);
   if(pin)actions.append(box('ca-active',glyph('ok'),node('span','','Affiché')));
   else{
    const plus=button('Ajouter','gradient',()=>pick(()=>add(id,title.slice(0,256).replace(/[\uD800-\uDBFF]$/,''))),'plus');
    plus.dataset.add=id;plus.title='Ajouter un compteur sans exécuter le rapport';
    actions.append(plus)
   }
   entry.append(box('ca-name',name,meta),actions);
   return entry
  }
  function render(){
   const raw=norm(input.value),query=raw.replace(/^#\s*/,'');
   const terms=query.split(/\s+/).filter(Boolean);
   const filtered=rows.filter(r=>(scope==='all'||(scope==='active')===!!r.pin)&&
    (raw.startsWith('#')&&query?r.id===query:terms.every(w=>r.text.includes(w))));
   if(valid(query)){
    const index=filtered.findIndex(r=>r.id===query);
    if(index>0)filtered.unshift(...filtered.splice(index,1));
    if(!entries.has(query)&&scope!=='active')filtered.unshift({id:query,title:'Rapport '+query,note:'ID hors catalogue · à vérifier'})
   }
   for(const b of filters.children)b.setAttribute('aria-pressed',String(b.dataset.scope===scope));
   const num=filtered.length;
   count.textContent=num+' rapport'+(num>1?'s':'')+(query?' pour cette recherche':'');
   if(num)list.replaceChildren(...filtered.map(card));
   else{
    const reason=/^\d+$/.test(query)&&!valid(query)?'Saisissez un ID de 1 à 9 chiffres, sans zéro initial.':
     scope!=='all'?'Aucun rapport dans ce filtre.':'Essayez un autre nom ou saisissez le numéro d’un rapport WAPT existant.';
    list.replaceChildren(box('ca-empty',node('h3','','Aucun résultat'),node('p','',reason),
     button('Réinitialiser','outline',()=>{scope='all';input.value='';render();input.focus()})))
   }
   body.scrollTop=0
  }
  input.oninput=render;
  dialog.onkeydown=e=>{
   if(e.isComposing)return;
   if(e.key==='Escape'){e.preventDefault();e.stopPropagation();close();return}
   if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='f'){e.preventDefault();input.focus();input.select();return}
   if(e.key==='Enter'&&e.repeat){e.preventDefault();return}
   // Depuis la recherche, Entrée déplace le focus sans jamais exécuter le rapport.
   if(e.target===input&&(e.key==='ArrowDown'||e.key==='Enter')){
    e.preventDefault();const first=list.firstElementChild;
    (first.querySelector('[data-add]')||first.querySelector('button'))?.focus();return
   }
   if(e.key!=='ArrowDown'&&e.key!=='ArrowUp')return;
   const row=e.target.closest('article');if(!row)return;
   e.preventDefault();
   const next=e.key==='ArrowDown'?row.nextElementSibling:row.previousElementSibling;
   if(!next){if(e.key==='ArrowUp')input.focus();return}
   (next.querySelector(e.target.hasAttribute('data-add')?'[data-add]':'[data-launch]')||next.querySelector('button')).focus()
  };
  dialog.oncancel=e=>{e.preventDefault();close()};
  dialog.onclose=()=>{if(current===dialog)close()};
  if(sources){
   const group=box('ca-sources',node('small','','Autres sources WAPT'));
   for(const [kind,title] of Object.entries(sources)){
    const b=button(title,'outline',()=>{if(current!==dialog||!dialog.open||!b.isConnected||window.wxBusy?.())return;close();launch('',kind)},'external');
    b.dataset.source=kind;group.append(b)
   }
   body.prepend(group)
  }
  dialog.append(top,tools,body,help);document.body.append(dialog);
  refresh();dialog.showModal();input.focus()
 }
 window.addEventListener('wxClear',close);
 window.addEventListener('wxLogout',close);
 window.wxCatalogue={open,close,reportEntries}
})();
