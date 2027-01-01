;(()=>{
 'use strict';
 // Résumé de la fiche d’un poste : ce qui cloche d’abord, puis chaque règle une par une, sans note
 // globale. Les règles viennent de wxConstats. Rien n’est lu ici sans un bouton qui le demande.
 const clean=v=>String(v??'').trim(),lower=v=>clean(v).toLowerCase();
 const {number,dateNode,state,instant}=window.wxFormat;
 const box=(css,...nodes)=>{const n=el('div',css);n.append(...nodes);return n};
 const run=(text,im,fn,css='outline')=>button(text,im,css,()=>{if(!locked())fn()});
 const WORDS={bad:['Grave','bad','✕'],warn:['À vérifier','warn','!'],unknown:['Inconnu','none','?'],info:['À savoir','off','○'],ok:['Vérifié','ok','✓']};
 // Couleurs des états dans la fiche et les vues qui l’accompagnent, pour les deux thèmes.
 document.head.append(el('style','',[
 ...[['ok','teal','teal-soft'],['warn','wx-warn','wx-amber,#fff0d3'],['bad','danger','wx-red,#fceaf0'],['run','wx-accent','wx-soft']].map(([tone,ink,back])=>':is(#hostCard,#Accueil,#Inventaire,#Traiter,#Remplacement,#ntDue,.nt-seen) .wx-state[data-tone='+tone+']{color:var(--'+ink+');background:var(--'+back+')}'),
 '.rs-row{display:grid;grid-template-columns:96px minmax(0,1fr) auto;gap:4px 12px;align-items:center;padding:9px 0;border-top:1px solid var(--wx-grid)}.rs-row .wx-state{justify-self:start}.rs-row>div{min-width:0;display:grid;gap:2px}.rs-row strong{font-size:13.5px;overflow-wrap:anywhere}.rs-row small{color:var(--secondary)}.rs-row button{justify-self:end}',
 '.rs-table{width:100%;border-collapse:collapse;font-size:12.5px;table-layout:fixed}.rs-table :is(th,td){padding:7px 8px 7px 0;border-top:1px solid var(--wx-grid);text-align:left;vertical-align:top;overflow-wrap:anywhere}.rs-table thead th{border-top:0;color:var(--secondary);font-weight:600;font-size:12px}.rs-table th:first-child{width:21%}.rs-table th:last-child{width:108px}.rs-table .wx-state{white-space:nowrap}.rs-table tbody th{font-weight:600}',
 '#fcFindings{display:grid;gap:15px}#fcFindings .card,#fcIdentity,#fcNetwork{gap:8px}#fcLinks{display:flex;flex-wrap:wrap;gap:6px}#fcIdentity dl{margin:0}#fcIdentity .wide{grid-column:1/-1}@media(max-width:620px){.rs-row{grid-template-columns:minmax(0,1fr) auto}.rs-row .wx-state{grid-column:1/-1}}'
 ].join('\n')));
 const mark=(level,text)=>{const [word,tone,symbol]=WORDS[level],n=el('span','tag wx-state'),i=el('i','',symbol);n.dataset.tone=tone;i.setAttribute('aria-hidden','true');n.append(i,' '+(text||word));return n};

 // L’agent le plus répandu du relevé sert de repère. Un seul poste par version ne prouve rien.
 let baseOf=null,base='';
 function reference(){
  const snapshot=wxSource.current();
  if(baseOf===snapshot)return base;
  const count=new Map();baseOf=snapshot;base='';
  for(const h of snapshot?.hosts||[]){const v=clean(h.version);if(v)count.set(v,(count.get(v)||0)+1)}
  const [first,second]=[...count].sort((a,b)=>b[1]-a[1]);
  if(first?.[1]>1&&first[1]!==second?.[1])base=first[0];
  return base
 }
 const failing=list=>list?list.rows.filter(r=>state(r?.status,'package').tone==='bad').map(r=>clean(r.name)).filter(Boolean):null;
 function read(data){
  // La même référence que la liste « Agent en retard ». À défaut, la version la plus répandue du relevé.
  const wanted=window.wxParc?.reference()||{};
  const {live,inventory,card}=data;
  return window.wxConstats.list({
   host:{...live,uuidIssue:wxUuid.audit(wxSource.current()).reasons.has(data.host)},card,failing:failing(data.packages),
   extended:inventory&&{measured:inventory.at,boot:inventory.boot,drives:inventory.drives},updates:data.updates&&{...window.wxConstats.updates(data.updates.rows),at:data.updates.at},reference:wanted.version||reference(),from:wanted.version?wanted.source:''
  })
 }

 // Un constat ouvre l’outil existant sur ce poste. Dans Postes, il filtre sans rien cocher.
 const FICHE={tracking:'File et journaux',Inventaire:'Matériel',Annuaire:'Annuaire',updates:'Windows Update',packages:'Paquets'};
 function follow(view,host){
  if(FICHE[view])return window.wxFiche.open(null,FICHE[view]);
  if(view==='Postes'){if(!window.wxPostes.focus([host],'Poste · '+(clean(host.name)||clean(host.fqdn))))notice('Inventaire actualisé. Rouvrez la fiche.','warn');return}
  show(view)
 }
 const can=view=>window.wxFeatures?.can(view)!==false;
 function row(check,host,first){
  const text=box('',el('strong','',check.title+' · '+check.value)),source=el('small','',check.source);
  if(check.at)source.append(' · ',dateNode(check.at));
  text.append(source);
  const line=box('rs-row',mark(check.state),text);line.dataset.check=check.key;line.dataset.state=check.state;
  if(check.go&&can(check.go.view)){const b=run(check.go.label,'right',()=>follow(check.go.view,host),first?'gradient':'soft');b.dataset.view=check.go.view;line.append(b)}
  return line
 }
 const findings=$('fcFindings'),identity=$('hostDetails');
 const links=box('');links.id='fcLinks';$('fcIdentity').append(links);
 const compared=box('card');compared.id='fcCompare';$('fcIdentity').after(compared);

 function complete(data){
  const missing=window.wxFiche.missing(),names={Materiel:'l’inventaire',updates:'Windows Update',host:'les paquets'};
  if(!missing.length)return null;
  const b=run('Compléter les contrôles','rotate',()=>window.wxFiche.complete());b.id='fcComplete';
  return box('between',el('small','','Pas encore lus pour ce poste : '+missing.map(k=>names[k]).join(', ')+'. Lecture sur le serveur WAPT, sans contact direct avec le poste.'),b)
 }
 // Une réponse redessine un bloc entier. Le clavier reste sur le même bouton, sinon sur la carte où il était.
 const named=n=>n.id||[n.closest('[data-check]')?.dataset.check,n.dataset.view,n.dataset.link,n.getAttribute('aria-label')||n.textContent].join('|');
 // Un relevé fige la page le temps de s’afficher et le clavier quitte son bouton : celui-ci compte encore.
 let left=null;
 document.addEventListener('focusout',e=>{left=!e.relatedTarget&&$('main').inert?e.target:null});
 document.addEventListener('focusin',()=>{left=null});
 const focused=()=>left||document.activeElement;
 // Figée le temps d’un relevé ou d’une réponse, la page refuse le clavier. Attendre qu’elle réponde de nouveau, une seconde au plus.
 const thaw=(fn,tries=40)=>queueMicrotask(()=>{if($('main').inert&&tries)setTimeout(thaw,25,fn,tries-1);else fn()});
 function hold(root,redraw){
  const at=focused(),held=at!==root&&root.contains(at)&&named(at),card=held&&at.closest('.card')?.id;
  redraw();
  if(!held||at.isConnected)return;
  const back=()=>{
   if(document.activeElement!==document.body)return;
   const near=[...root.querySelectorAll('button,input,[tabindex]')].find(n=>named(n)===held&&!n.disabled&&n.offsetParent)||[card&&$(card),root.querySelector('.card'),root].find(n=>n?.offsetParent);
   if(!near)return;
   if(near.tabIndex<0)near.tabIndex=-1;
   near.focus({preventScroll:true})
  };
  if($('main').inert)thaw(back);else back()
 }
 const draw=()=>hold($('fcResume'),paint);
 function paint(){
  const data=window.wxFiche.data(),{host}=data;
  if(!host){
   const {load,absent}=window.wxVide,found=wxSource.current()&&pc()?wxSource.findHost():[];
   const several=found.length>1,go=()=>{if(!several||!window.wxPostes.focus(found,'À départager · '+pc()))show('Postes')};
   findings.replaceChildren(box('card',wxSource.current()?window.wxVide({title:pc()?'Aucune fiche unique pour ce nom':'Aucun poste choisi',text:pc()?$('hostStatus').textContent:'Choisissez un poste en haut de la fenêtre ou dans Postes.',image:'monitor',actions:[{label:several?'Voir ces '+number(found.length)+' fiches':'Ouvrir Postes',image:'monitor',main:true,view:'Postes',run:go}]}):
    absent('Chargez le parc pour ouvrir la fiche d’un poste.',load())));
   identity.replaceChildren();links.replaceChildren();compared.hidden=true;$('fcIdentity').hidden=true;return
  }
  const got=read(data),keys=new Set(got.findings.map(f=>f.key)),others=got.checks.filter(c=>!keys.has(c.key)),serious=got.findings.findIndex(f=>f.state==='bad'&&f.go&&can(f.go.view));
  const watch=box('card',box('between',el('h2','','À regarder'),el('small','',got.findings.length?number(got.findings.length):'')));
  watch.id='fcWatch';
  if(got.findings.length)watch.append(...got.findings.map((f,i)=>row(f,host,i===serious)));
  else watch.append(el('p','','Rien à signaler dans ce qui a été lu.'));
  const more=complete(data);if(more)watch.append(more);
  const rest=box('card',el('h2','','Autres contrôles'),...others.map(c=>row(c,host,false)));rest.id='fcChecks';
  findings.replaceChildren(watch,...(others.length?[rest]:[]));
  $('fcIdentity').hidden=false;details(data);neighbours(host);compare(data,got.compare)
 }
 function details({host,live}){
  const site=[clean(host.siteName),clean(host.businessSite)].filter(Boolean).join(' · ');
  identity.replaceChildren(...[['Système',host.os],['Modèle',host.model],['Agent WAPT',live.version],['Adresse IP',host.ip],['Site',site||host.site],['Unité',host.ou],['Inventaire',dateNode(live.inventory)]].map(([label,value])=>{
   const cell=box(label==='Unité'?'wide':'',el('dt','',label),el('dd'));cell.lastChild.append(value instanceof Node?value:clean(value)||'–');return cell
  }))
 }
 // Retrouver dans Postes ceux qui partagent une valeur avec celui-ci.
 function neighbours(host){
  links.replaceChildren();
  const snapshot=wxSource.current();
  for(const [key,label] of [['user','Utilisateur'],['ou','Unité'],['model','Modèle'],['businessSite','Site métier'],['nameSite','Code du nom'],['siteOrigin','Origine du site'],['siteIssue','Écart de site'],['siteTown','Ville'],['serviceCode','Service'],['site','Site AD']]){
   if(key==='user'&&Array.isArray(host.relationUsers))continue;
   const value=lower(host[key]);
   if(!value||['–','—','-','unknown','inconnu','non renseigné','n/a'].includes(value))continue;
   const linked=snapshot.hosts.filter(h=>lower(h[key])===value);
   const b=run(label+' · '+number(linked.length),'fleet',()=>{
    if(wxSource.current()!==snapshot||!window.wxPostes.focus(linked,label+' · '+clean(host[key])))notice('Inventaire actualisé. Rouvrez la fiche.','warn')
   },'soft');
   b.title=label+' identique · '+clean(host[key]);b.dataset.link=key;links.append(b)
  }
  if(links.childElementCount)links.prepend(el('small','','Même valeur dans Postes'))
 }
 // WAPT et l’annuaire côte à côte. Une date plus récente d’un côté n’est pas un écart.
 function compare({card},rows){
  compared.hidden=window.wxFeatures?.can('Annuaire')===false;
  const head=box('between',el('h2','','WAPT et annuaire'));
  if(!card){
   const b=run('Lire Active Directory','rotate',window.wxFiche.readCard);b.id='fcCompareRead';b.disabled=!window.wxFiche.canRead();
   head.append(b);compared.replaceChildren(head,el('p','','Fiche de l’annuaire non lue. La lecture porte sur ce seul poste, avec l’accès choisi dans l’onglet Annuaire.'));return
  }
  const read=el('small','','Annuaire lu ');read.append(dateNode(card.at));head.append(read);
  const table=el('table','rs-table'),top=el('tr'),body=el('tbody');table.setAttribute('aria-label','WAPT et annuaire');
  for(const title of ['Donnée','WAPT','Active Directory','Comparaison']){const th=el('th','',title);th.scope='col';top.append(th)}
  const thead=el('thead');thead.append(top);
  for(const c of rows){
   const tr=el('tr'),th=el('th','',c.title);th.scope='row';tr.dataset.compare=c.key;
   // Un chemin d’unité se coupe après ses virgules. La date de WAPT est celle de l’inventaire.
   const cell=(v,about='')=>{
    const td=el('td'),day=c.type==='date'&&instant(v);if(day&&about)td.append(el('small','',about+' · '));
    td.append(...(day?[dateNode(v)]:(clean(v)||'–').split(/(?<=,)/).flatMap((s,i)=>i?[el('wbr'),s]:[s])));return td
   };
   const last=el('td'),[yes,no]=c.key==='active'?['Cohérent','À vérifier']:['Identique','Différent'];last.append(c.same===true?mark('ok',yes):c.same===false?mark('warn',no):el('span','small',c.type==='date'?'Pour information':'Non comparable'));
   tr.append(th,cell(c.wapt,'Inventaire'),cell(c.ad,'Compte'),last);body.append(tr)
  }
  table.append(thead,body);compared.replaceChildren(head,table,...(card.Partial?[el('small','','Lecture partielle de l’annuaire. Une valeur absente n’est pas une valeur vide.')]:[]))
 }
 window.wxFicheResume=Object.freeze({read,reference,hold,focused,thaw});
 window.addEventListener('wxFiche',()=>{if(page==='Accueil'||page==='Inventaire')draw()});
 window.addEventListener('wxPage',()=>{if(page==='Accueil')draw()});
 draw()
})();
