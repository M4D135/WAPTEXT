;(()=>{
 'use strict';
 // Aperçu avant impression. La feuille affichée est celle qui s’imprime : un titre, une date, un
 // périmètre, puis des faits et des tableaux déjà lus. Rien n’est redemandé au serveur.
 const {plural,date,state}=window.wxFormat;
 const can=()=>window.wxFeatures?.can('print')!==false;
 const box=(css,...nodes)=>{const n=el('div',css);n.append(...nodes);return n};
 const id=(key,n)=>{n.id='pr'+key;return n};
 // Une donnée absente s’écrit « – », quel que soit l’écran qui l’envoie. Jamais zéro.
 const BLANK=/^(?:|[-–—]|n\/a)$/i,MOMENT=/^\d{4}-\d\d-\d\d[T ]\d\d:\d\d:\d\d/;
 function text(v,type){
  if(type&&!['date','number'].includes(type)){const s=state(v,type);if(s.known)return s.text}
  if(typeof v==='number'&&type!=='date')return Number.isFinite(v)?v.toLocaleString('fr-FR',{maximumFractionDigits:2}):'–';
  if(type==='date'||MOMENT.test(v))return date(v,{relative:false});
  const s=String(v??'').replace(/[\u0000-\u0008\u000b-\u001f\u007f]+/g,' ').trim();
  return BLANK.test(s)?'–':s
 }

 // Au-delà de dix colonnes, une page ne se lit plus : les autres restent à cocher et la feuille les nomme.
 const COLUMNS=10,ROWS=5000,SIZES={portrait:[210,297],landscape:[297,210]},MARGIN=12,FOOT=15,MM=96/25.4;
 document.head.append(el('style','',[
 '#wxPrint{width:min(1200px,calc(100vw - 24px));max-width:none;height:calc(100vh - 24px);max-height:none;overflow:hidden}#wxPrint[open]{display:grid;grid-template-rows:auto minmax(0,1fr)}',
 '#wxPrint .pr-bar{display:flex;flex-wrap:wrap;align-items:center;gap:8px 9px;padding:11px 14px;border-bottom:1px solid var(--line)}#wxPrint .pr-bar h2{font-size:16px;margin:0}#wxPrint .pr-bar>small{flex:1;min-width:106px;color:var(--secondary);font-size:12px}#wxPrint .pr-bar button,#wxPrint summary{min-height:34px;font-size:12.5px;padding:6px 11px}',
 '#wxPrint .pr-cols{position:relative}#wxPrint summary{display:flex;align-items:center;border:1px solid var(--line);border-radius:9px;cursor:pointer;color:var(--ink);list-style:none}#wxPrint summary::after{content:"▾";margin-left:7px;color:var(--secondary)}#wxPrint .pr-cols[open] summary{background:var(--wx-hover)}',
 '#wxPrint .pr-list{position:absolute;right:0;top:calc(100% + 6px);z-index:2;display:grid;gap:3px;width:max-content;max-width:min(330px,80vw);max-height:min(440px,62vh);overflow:auto;padding:11px 14px;border:1px solid var(--line);border-radius:12px;background:var(--wx-raised);box-shadow:0 12px 32px #0f244640}#wxPrint .pr-list label{display:flex;align-items:center;gap:9px;min-height:28px;font-size:13px;overflow-wrap:anywhere}',
 '#wxPrint .pr-view{overflow:auto;overscroll-behavior:contain;padding:16px;background:var(--wx-soft)}',
 // La feuille reste blanche en thème sombre : c’est du papier. Elle porte ses propres couleurs.
 '#wxPrint .pr-sheet{--ink:#14213a;--secondary:#4a5870;color-scheme:light;box-sizing:border-box;margin:0 auto;padding:12mm;background:#fff;color:#14213a;font:9.5pt/1.42 "Segoe UI",Arial,sans-serif;box-shadow:0 2px 18px #0f244633;user-select:text}',
 '#wxPrint .pr-sheet :where(h1,h2,p,dl,dt,dd,ul,table){margin:0;letter-spacing:normal;text-transform:none}#wxPrint .pr-sheet :is(h1,h2,p,dd,li,th,td){color:#14213a}#wxPrint .pr-sheet :is(small,dt,.pr-kind,.pr-note,h2 span){color:#4a5870;font-size:8pt;font-weight:400}',
 '#wxPrint .pr-sheet .pr-kind{font-weight:600}#wxPrint .pr-sheet h1{font-size:17pt;line-height:1.2;margin:1pt 0 6pt;overflow-wrap:anywhere}#wxPrint .pr-sheet h2{font-size:11.5pt;line-height:1.3;font-weight:650;margin-bottom:4pt;break-after:avoid;overflow-wrap:anywhere}',
 '#wxPrint .pr-id{display:flex;flex-wrap:wrap;gap:3pt 22pt;padding-bottom:7pt;border-bottom:1.5pt solid #14213a}#wxPrint .pr-id div:first-child{flex:1 1 220pt}#wxPrint .pr-id dd{font-weight:600;overflow-wrap:anywhere}',
 '#wxPrint .pr-totals{display:flex;flex-wrap:wrap;gap:6pt;margin-top:9pt}#wxPrint .pr-totals div{border:.75pt solid #b8c3d5;border-radius:4pt;padding:4pt 8pt;min-width:58pt;max-width:100%;break-inside:avoid}#wxPrint .pr-totals dd{font-size:13.5pt;font-weight:650;line-height:1.25;overflow-wrap:anywhere}',
 '#wxPrint .pr-facts{display:grid;grid-template-columns:1fr 1fr;gap:3pt 18pt;margin-top:9pt}#wxPrint .pr-facts div{display:grid;grid-template-columns:86pt minmax(0,1fr);gap:6pt;align-items:baseline}#wxPrint .pr-facts dd{overflow-wrap:anywhere}#wxPrint .pr-note{margin-top:5pt;overflow-wrap:anywhere}',
 '#wxPrint .pr-body{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1fr);gap:13pt 18pt;margin-top:13pt}#wxPrint .pr-body section{grid-column:1/-1;min-width:0}#wxPrint .pr-body section.half{grid-column:auto}#wxPrint .pr-body section .pr-note{margin:0 0 4pt}#wxPrint .pr-body ul{padding-left:13pt}',
 '#wxPrint .pr-sheet table{width:100%;border-collapse:collapse;font-size:8.5pt;line-height:1.35}#wxPrint .pr-sheet table.wide{font-size:7.5pt}#wxPrint .pr-sheet :is(th,td){position:static;padding:3pt 5pt;text-align:left;vertical-align:top;background:none;border:0;border-bottom:.5pt solid #c5cede;box-shadow:none;overflow-wrap:anywhere;white-space:normal;max-width:none}',
 '#wxPrint .pr-sheet th{font-size:inherit;font-weight:650;border-bottom:1pt solid #14213a;overflow-wrap:normal;vertical-align:bottom}#wxPrint .pr-sheet thead{display:table-header-group}#wxPrint .pr-sheet tr{break-inside:avoid}#wxPrint .pr-sheet .num{text-align:right;white-space:nowrap;font-variant-numeric:tabular-nums}#wxPrint .pr-sheet .date{white-space:nowrap}',
 // Seule la feuille part à l’imprimante. La console tient sur une page fixe et masquerait la suite.
 '@media print{html:has(#wxPrint[open]),html:has(#wxPrint[open]) body{display:block!important;height:auto!important;overflow:visible!important;background:#fff!important}body:has(>#wxPrint[open])>:not(#wxPrint){display:none!important}#wxPrint[open]{display:block;position:absolute;inset:0 0 auto 0;width:auto;height:auto;margin:0;border:0;border-radius:0;box-shadow:none;background:#fff;overflow:visible}#wxPrint::backdrop{display:none}#wxPrint .pr-bar{display:none}#wxPrint .pr-view{overflow:visible;padding:0;background:none}#wxPrint .pr-sheet{width:auto!important;min-height:0!important;padding:0;box-shadow:none;zoom:1!important}}'
 ].join('\n')));

 const panel=el('dialog'),heading=id('Heading',el('h2','','Aperçu avant impression')),count=id('Count',el('small'));
 panel.id='wxPrint';panel.setAttribute('aria-labelledby',heading.id);count.setAttribute('role','status');
 const go=id('Go',button('Imprimer','print','gradient',print)),leave=id('Close',button('Fermer','close','link',()=>panel.close()));
 const turns=box('segment'),ways=Object.fromEntries([['portrait','Portrait'],['landscape','Paysage']].map(([key,label])=>{
  const b=button(label,'','',()=>{way=key;lay()});turns.append(b);return [key,b]
 }));
 turns.setAttribute('role','group');turns.setAttribute('aria-label','Sens de la page');
 const picker=id('Columns',el('details','pr-cols')),picked=el('summary'),choices=box('pr-list');picker.append(picked,choices);
 const sheet=el('article','pr-sheet'),view=box('pr-view',sheet);
 view.tabIndex=0;view.setAttribute('role','region');view.setAttribute('aria-label','Feuille à imprimer');
 panel.append(box('pr-bar',heading,count,picker,turns,go,leave),view);document.body.append(panel);
 view.addEventListener('pointerdown',()=>{picker.open=false});
 picker.addEventListener('keydown',e=>{if(e.key==='Escape'&&picker.open){e.preventDefault();e.stopPropagation();picker.open=false;picked.focus()}});
 // Marges, titre et numéro de chaque page. La règle n’existe que pendant l’aperçu.
 const paper=el('style');
 const quoted=s=>'"'+[...s].slice(0,90).map(c=>/[\p{L}\p{N} .,·’()-]/u.test(c)?c:'\\'+c.codePointAt(0).toString(16)+' ').join('')+'"';
 let doc=null,kept=null,way='portrait';

 function lay(){
  const [w,h]=SIZES[way],corner='font:8pt "Segoe UI",Arial,sans-serif;color:#4a5870';
  for(const [key,b] of Object.entries(ways))b.setAttribute('aria-pressed',String(key===way));
  paper.textContent='@page{size:A4 '+way+';margin:'+MARGIN+'mm '+MARGIN+'mm '+FOOT+'mm;@bottom-left{content:'+quoted(text(doc.title))+';'+corner+'}@bottom-right{content:"Page " counter(page) " sur " counter(pages);'+corner+'}}';
  // La hauteur se mesure à l’échelle 1. L’imprimante garde le dernier mot sur le nombre de pages.
  Object.assign(sheet.style,{width:w+'mm',minHeight:'0',zoom:'1'});
  const full=(sheet.offsetHeight-2*MARGIN*MM)/((h-MARGIN-FOOT)*MM),pages=Math.max(1,Math.ceil(full));
  sheet.style.minHeight=h+'mm';
  count.textContent=(full>.97?'Environ ':'')+plural(pages,'page')+' A4';fit()
 }
 // Une petite fenêtre réduit la feuille au lieu de la couper.
 function fit(){if(panel.open)sheet.style.zoom=String(Math.min(1,Math.max(.4,(view.clientWidth-32)/(SIZES[way][0]*MM))))}
 window.addEventListener('resize',fit);

 function pairs(css,rows){
  const n=el('dl',css);
  for(const [label,v,type] of rows)n.append(box('',el('dt','',label),el('dd','',text(v,type))));
  return n
 }
 // Un total porte une précision à la place d’un type.
 function figures(rows){
  const n=el('dl','pr-totals');
  for(const [label,v,note] of rows){const line=box('',el('dt','',label),el('dd','',text(v)));if(note)line.append(el('small','',note));n.append(line)}
  return n
 }
 function table(cols,rows,name){
  const n=el('table',cols.length>9?'wide':''),head=el('thead'),line=el('tr'),body=el('tbody');
  const css=c=>c.type==='number'?'num':c.type==='date'?'date':'';
  for(const c of cols){const th=el('th',css(c),c.title);th.scope='col';line.append(th)}
  head.append(line);
  for(const row of rows){const tr=el('tr');for(const c of cols)tr.append(el('td',css(c),text(row[c.at],c.type)));body.append(tr)}
  n.setAttribute('aria-label',name);n.append(head,body);return n
 }
 function section(s){
  const n=el('section',s.half?'half':''),rows=s.rows||s.items,cols=s.columns?.filter(c=>!kept||kept.has(c.at));
  if(s.title){
   const h=el('h2','',s.title);
   if(s.rows&&!s.half)h.append(el('span','',' · '+plural(rows.length,'ligne')));
   n.append(h)
  }
  if(s.note)n.append(el('p','pr-note',s.note));
  if(cols&&cols.length<s.columns.length)n.append(el('p','pr-note','Colonnes non imprimées · '+s.columns.filter(c=>!cols.includes(c)).map(c=>c.title).join(', ')));
  if(s.facts)n.append(pairs('pr-facts',s.facts));
  else if(!rows.length)n.append(el('p','',s.empty||'Aucune ligne.'));
  else if(s.items){const list=el('ul');for(const v of s.items)list.append(el('li','',text(v)));n.append(list)}
  else n.append(table(cols,rows,s.title||text(doc.title)));
  return n
 }
 function draw(){
  sheet.replaceChildren(el('p','pr-kind',doc.kind),el('h1','',text(doc.title)),pairs('pr-id',[['Périmètre',doc.scope],['Relevé du',doc.stamp,'date'],['Édité le',doc.at,'date']]));
  if(doc.totals.length)sheet.append(figures(doc.totals));
  if(doc.facts.length)sheet.append(pairs('pr-facts',doc.facts));
  for(const note of doc.notes.filter(Boolean))sheet.append(el('p','pr-note',note));
  if(doc.sections.length)sheet.append(box('pr-body',...doc.sections.map(section)));
  if(kept)picked.textContent='Colonnes · '+kept.size+' sur '+doc.sections[0].columns.length;
  lay()
 }
 function choose(){
  picker.hidden=!kept;picker.open=false;
  choices.replaceChildren(...(kept?doc.sections[0].columns:[]).map(c=>{
   const line=el('label'),tick=el('input');tick.type='checkbox';tick.checked=kept.has(c.at);
   // La dernière colonne reste : une feuille sans colonne ne dit rien.
   tick.onchange=()=>{if(tick.checked)kept.add(c.at);else if(kept.size>1)kept.delete(c.at);else tick.checked=true;draw()};
   line.append(tick,el('span','',c.title));return line
  }))
 }
 // { kind, title, scope, stamp, totals:[[nom,valeur,précision]], facts:[[nom,valeur,type]], notes:[…],
 //   sections:[{ title, note, half, columns, rows, empty } | { title, items } | { title, facts }] }
 // Une colonne est un titre, ou { title, type } : number, date, ou un domaine d’état de wxFormat.
 // Sans date, la feuille porte celle du relevé WAPT et ses réserves.
 function open(given){
  if(!can())return window.wxFeatures.deny();
  const read=window.wxSource?.current?.(),dated=Object.hasOwn(given,'stamp');
  const sections=(given.sections||[]).map(s=>s.columns?{...s,columns:s.columns.map((c,at)=>{const one=typeof c==='string'?{title:c}:c;return {...one,at,title:String(one.title||'').trim()||'Colonne '+(at+1)}})}:s);
  const long=Math.max(0,...sections.map(s=>s.rows?.length||0));
  if(long>ROWS){notice(plural(long,'ligne')+' à imprimer. Filtrez la liste : l’aperçu en accepte '+text(ROWS)+' au plus.','warn');return false}
  doc={kind:'Tableau',scope:'',totals:[],facts:[],stamp:read?.stamp,...given,notes:[...(given.notes||[]),!dated&&read?.warning],sections,at:Date.now()};
  const only=sections.length===1&&sections[0].columns;
  kept=only&&only.length>2?new Set(only.slice(0,COLUMNS).map(c=>c.at)):null;
  way=sections.some(s=>!s.half&&s.columns?.length>7)?'landscape':'portrait';
  document.head.append(paper);choose();
  if(!panel.open)panel.showModal();
  draw();view.scrollTop=0;go.focus({preventScroll:true});return true
 }
 function print(){if(panel.open&&can())window.print()}
 // Fermer efface la feuille : elle peut porter un nom, une adresse ou un compte.
 panel.addEventListener('close',()=>{if(!panel.open){sheet.replaceChildren();choices.replaceChildren();paper.remove();doc=kept=null}});
 // Un nouveau relevé la laisse ouverte : elle porte sa date.
 for(const event of ['wxLogout','wxCredentialsChanged'])window.addEventListener(event,()=>panel.close());

 // Fiche d’un poste : sa ligne du relevé, puis ce qui a déjà été lu pour lui.
 function facts(h){
  const got=window.wxFiche?.data?.();
  return got?.host!==h?{host:h}:{...got,findings:got.findings||window.wxFicheResume?.read(got).findings}
 }
 function record(target){
  const {host:h,live=h,card,findings,...lists}=facts(target),{path}=window.wxMenus;
  const list=(title,columns,got)=>got?.rows&&{title,note:got.at?'Lu le '+text(got.at,'date'):'',columns,empty:'Aucune ligne communiquée.',rows:got.rows.map(r=>[r.name,r.version,r.status])};
  // Une adresse ou un compte masqué dans Postes le reste sur le papier.
  const hush=v=>window.wxPostes?.masked?.()&&text(v)!=='–'?'Masqué':v;
  const site=[h.businessSite??h.site,h.siteName,h.siteTown].map(v=>text(v)).filter((v,i,all)=>v!=='–'&&all.indexOf(v)===i).join(' · ');
  return {kind:'Fiche de poste',title:text(h.name)==='–'?h.fqdn:h.name,scope:['Un poste',site].filter(Boolean).join(' · '),
   totals:[['État WAPT',text(live.status,'host')],['Audit',text(live.audit,'audit')],['Connexion',text(live.reachable,'reach')],['Agent WAPT',live.version]],
   facts:[['Nom DNS',h.fqdn],['Dernier contact',live.contact,'date'],['Système',h.os],['Inventaire',live.inventory,'date'],['Modèle',h.model],['Utilisateur',hush(h.user)],
    ['Unité',path(h.ou).reverse().join(' › ')],['Adresse IP',hush(h.ip)],['UUID',h.uuid]],
   sections:[
    findings&&{title:'À regarder',items:findings.map(f=>[f.title,f.value].filter(Boolean).join(' · ')),empty:'Rien à signaler dans ce qui a été lu.'},
    card&&{title:'Annuaire',note:[card.at&&'Lu le '+text(card.at,'date'),card.Partial&&'Lecture partielle'].filter(Boolean).join(' · '),
     facts:[['Compte',card.Enabled===true?'Activé':card.Enabled===false?'Désactivé':''],['Système',card.OS],['Emplacement',path(card.DN).slice(1).reverse().join(' › ')],['Modifié',card.Changed,'date']]},
    card&&Array.isArray(card.Groups)&&{title:'Groupes directs',note:card.GroupsPartial?'Liste partielle. D’autres groupes peuvent exister.':'',
     items:card.Groups.map(dn=>path(dn)[0]).sort((a,b)=>a.localeCompare(b,'fr')),empty:'Aucun groupe renvoyé ou lecture non autorisée.'},
    list('Paquets WAPT',['Paquet','Version',{title:'État',type:'package'}],lists.packages),
    list('Windows Update',['Mise à jour','KB','État'],lists.updates),
    list('Logiciels',['Logiciel','Version','Éditeur'],lists.software)
   ].filter(Boolean)}
 }

 // Une vue décrit ce qu’elle imprime, ou rend null. Son bouton et Ctrl + P ouvrent le même aperçu.
 const sources=new Map();
 function launch(view){
  const ready=sources.get(view)();
  if(ready)open(ready);else if(ready===null)notice('Rien à imprimer pour l’instant. Chargez les données de cet écran ou choisissez une ligne.','warn')
 }
 function source(view,make,label='Imprimer'){
  sources.set(view,make);
  const b=button(label,'print','outline wx-print',()=>{if(!locked())launch(view)});b.type='button';return b
 }
 // Sites et carte reçoit son bouton de Rust, avec le site actif.
 sources.set('Terrain',()=>{const b=$('Terrain').querySelector('[data-op=sheet]');return b?b.click():null});
 $('hostLoad').after(source('Accueil',()=>{const list=window.wxSource.findHost();return list.length===1?record(list[0]):null},'Imprimer la fiche'));
 document.addEventListener('keydown',e=>{
  if(!(e.ctrlKey||e.metaKey)||e.altKey||e.shiftKey||e.isComposing||e.key.toLowerCase()!=='p')return;
  e.preventDefault();
  if(e.repeat)return;
  if(!can())window.wxFeatures.deny();
  else if(panel.open)print();
  else if(document.querySelector('dialog[open]')||locked())return;
  else if(sources.has(page))launch(page);
  else notice('Cet écran ne s’imprime pas. Ouvrez Postes, Requêtes WAPT, Supervision, la fiche d’un poste ou Sites et carte.','warn')
 });
 window.wxImpression=Object.freeze({open,source,text,host:h=>open(record(h))})
})();
