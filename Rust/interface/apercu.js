;(()=>{
 'use strict';
 // Aperçu d’un poste à droite du tableau, et sa référence en une ligne. Tout vient du relevé déjà lu : changer de
 // ligne ne demande rien au serveur ni au poste, même pendant une autre lecture.
 const screen=window.wxPostes?.screen;if(!screen)return;
 const {champs,grid,split,starred,secret,identity}=screen,{node,box,identified,action}=window.wxFiltres.ui,format=window.wxFormat;
 const clean=v=>String(v??'').trim(),can=key=>window.wxFeatures?.can(key)!==false;
 const WIDTH=320,NARROW=860,ROOM=400;
 document.head.append(node('style','',[
  '#machines .pc-split{position:relative}#machineAside{flex:none;position:relative;display:grid;grid-template-rows:auto minmax(0,1fr) auto;min-width:0;max-height:var(--tw-height,60vh);border:1px solid var(--line);border-radius:9px;background:var(--surface);font-size:12.5px;overflow:hidden}#machineAside[hidden]{display:none}',
  '#machineAside[data-over]{position:absolute;right:0;top:0;bottom:0;max-width:100%;z-index:6;box-shadow:0 8px 30px #16365c38}',
  '#machineAside .pa-head{display:flex;align-items:start;gap:4px;padding:9px 8px 8px 14px;border-bottom:1px solid var(--line);background:var(--wx-soft,#f1f7ff)}#machineAside .pa-head>div{flex:1;min-width:0}#machineAside h3{margin:0;font-size:15px;overflow-wrap:anywhere;color:var(--ink)}',
  '#machineAside .pa-head small{display:block;color:var(--secondary);overflow-wrap:anywhere;font-size:11.5px}#machineAside .pa-head button{width:28px;min-height:28px;padding:0;color:var(--secondary)}#machineAside .pa-head svg{width:15px;height:15px}#machineAside .pa-star[aria-pressed=true]{color:var(--wx-4,#c98a12)}#machineAside .pa-star[aria-pressed=true] svg{fill:currentColor}',
  '#machineAside .pa-body{overflow:auto;scrollbar-width:thin;padding:4px 14px 10px}#machineAside dl{margin:0;display:grid;gap:0;grid-template-columns:minmax(84px,34%) minmax(0,1fr)}#machineAside :is(dt,dd){margin:0;padding:5px 0;border-bottom:1px solid var(--line);font-size:12.5px;line-height:1.4;overflow-wrap:anywhere;text-transform:none;letter-spacing:0}#machineAside dt{color:var(--secondary);font-weight:500;padding-right:8px}#machineAside dd{color:var(--ink);font-weight:550;user-select:text}',
  '#machineAside dd small{display:block;font-weight:400;color:var(--secondary);font-size:11.5px;margin-top:1px}#machineAside dd small.pa-warn{color:var(--wx-warn,#90530c)}#machineAside .tag{font-size:11.5px;padding:2px 7px}#machineAside .pa-foot{display:flex;flex-wrap:wrap;gap:6px;align-items:center;padding:8px 14px;border-top:1px solid var(--line)}#machineAside .pa-foot small{flex-basis:100%;color:var(--secondary);font-size:11.5px}#machineAside .pa-none{padding:18px 14px;color:var(--secondary)}',
  '#machineAside .pa-grip{position:absolute;left:0;top:0;bottom:0;width:8px;cursor:col-resize;touch-action:none;z-index:1}#machineAside .pa-grip:is(:hover,:focus-visible,.pa-on){background:var(--wx-accent,#2767ed);opacity:.4;outline:0}#machineAside[data-over] .pa-grip{display:none}'
 ].join('\n')));

 // --- Référence : « Nom · UUID · Site AA », sans adresse ni emplacement d’annuaire
 // Un UUID absent, illisible ou porté par deux fiches ne désigne aucun poste avec certitude.
 function sure(host){
  const data=window.wxSource.current(),own=identity(host);
  return !!own&&!!data&&!window.wxUuid.audit(data).all.some(h=>h===host||identity(h)===own)
 }
 function reference(host){
  const site=clean(host.businessSite??host.site);
  return [clean(host.name)||clean(host.fqdn)||'Sans nom',sure(host)?clean(host.uuid):'UUID à vérifier',site?'Site '+site:'Site inconnu'].join(' · ')
 }
 const copyReference=host=>{if(!can('hostReference'))return window.wxFeatures.deny();send('Copy',{text:reference(host)},{direct:true,reply:r=>notice(r.ok?'Référence copiée.'+(sure(host)?'':' UUID à vérifier.'):r.error,!r.ok?'error':sure(host)?'ok':'warn')})};
 window.wxGestes.add('host','reference',{title:'Copier la référence',icon:'copy',group:'Annuaire et assistance',effect:'read',feature:'hostReference',words:['référence'],run:copyReference});
 const fromCard=button('Copier la référence','copy','link',()=>{const found=window.wxSource.findHost();if(locked())return;if(found.length===1)copyReference(found[0]);else notice('Choisissez une fiche WAPT unique dans Postes.','warn')});
 fromCard.id='hostReference';fromCard.dataset.pc='';fromCard.title='Nom, UUID et site sur une ligne, pour un ticket ou un message';
 $('hostCard')?.querySelector('.actions')?.append(fromCard);

 // --- Le volet
 const aside=identified(node('aside'),'Aside'),grip=node('div','pa-grip');aside.hidden=true;aside.setAttribute('aria-label','Aperçu du poste');split.append(aside);
 const peek=identified(action('Peek','','sidebar','',()=>toggle()),'','Aperçu du poste (flèche droite)');peek.setAttribute('aria-controls',aside.id);
 peek.firstElementChild.style.transform='scaleX(-1)';screen.results.querySelector('.pc-icons').append(peek);
 // over : ouvert par-dessus le tableau, le temps de la consultation, quand la fenêtre est étroite.
 let row=null,over=false;
 const side=()=>grid.layout.aside||{width:WIDTH,open:false},narrow=()=>split.clientWidth>0&&split.clientWidth<NARROW;
 const visible=()=>can('hostPreview')&&!!screen.snapshot()&&(narrow()?over:side().open);
 const fitting=w=>Math.max(240,Math.min(900,w,Math.max(240,split.clientWidth-ROOM)));
 function toggle(on=!visible(),r=row){
  if(on&&!can('hostPreview'))return;
  if(r)row=r;
  if(!row&&on)row=grid.active||null;
  if(narrow())over=on;else if(side().open!==on)grid.side(side().width,on);
  show();
  // Sur une petite fenêtre, le tableau dépasse souvent du bas de l’écran : la page amène l’aperçu entier.
  if(!aside.hidden)split.scrollIntoView({block:'nearest'})
 }
 function show(){
  const on=visible();
  aside.hidden=!on;peek.hidden=!can('hostPreview');peek.setAttribute('aria-pressed',String(on));peek.setAttribute('aria-expanded',String(on));
  if(on){split.dataset.aside='1';aside.toggleAttribute('data-over',narrow());aside.style.width=(narrow()?Math.min(WIDTH,split.clientWidth):fitting(side().width))+'px';measure();draw()}
  else{delete split.dataset.aside;aside.replaceChildren()}
 }
 const line=(title,value,...notes)=>{
  const dd=node('dd');dd.append(value instanceof Node?value:clean(value)||'–',...notes.filter(Boolean).map(n=>n instanceof Node?n:node('small','',n)));
  return [node('dt','',title),dd]
 };
 const warn=text=>text&&node('small','pa-warn',text),stateOf=(r,key,domain)=>r[key]?format.stateNode(r.host[key],domain):'';
 function extended(r){
  const at=champs.wideAt(),w=at&&champs.measure(r);if(!w)return [];
  const when='Relevé étendu du '+format.date(at,{relative:false}),drives=Array.isArray(w.drives)?w.drives:[],disk=drives.find(d=>d?.system===true)||drives.find(d=>/^c:?$/i.test(clean(d?.name)));
  const pending=[].concat(w.pending??[]).filter(v=>v&&v!==true);
  return [...line('Disque système',typeof disk?.free==='number'?format.bytes(disk.free)+' libres':'',typeof disk?.size==='number'&&'sur '+format.bytes(disk.size),when),
   ...line('Démarré',clean(w.boot)?format.dateNode(w.boot):''),...line('Redémarrage',w.pending===undefined||w.pending===null?'':w.pending===true||pending.length?'Attendu':'Non attendu',pending.join(', '))]
 }
 function draw(){
  if(aside.hidden)return;
  const kept=aside.contains(document.activeElement)?document.activeElement.dataset.part:'',at=aside.querySelector('.pa-body')?.scrollTop||0;
  const close=identified(action('','','close','link',()=>{toggle(false);grid.focus(row||undefined)}),'','Fermer l’aperçu');close.dataset.part='close';
  if(!row){
   aside.replaceChildren(grip,box('pa-head',box('',node('h3','','Aperçu du poste')),close),node('p','pa-none','Choisissez une ligne du tableau. Les flèches haut et bas changent de poste.'));
   if(kept)close.focus({preventScroll:true});return
  }
  const r=row,h=r.host,issue=screen.issue(r),usual=champs.usualNetwork(r),accounts=[...new Set((Array.isArray(h.relationUsers)?h.relationUsers:[]).map(u=>clean(u?.account||u?.login)).filter(Boolean))].filter(a=>a!==r.user);
  const star=identified(action('','','star','link pa-star',()=>window.wxVues?.star(h)),'',starred.has(r)?'Retirer des favoris':'Ajouter aux favoris');star.dataset.part='star';
  star.setAttribute('aria-pressed',String(starred.has(r)));star.hidden=!can('hostFavorites')||!!issue||!r.uuid;
  const list=node('dl');
  list.append(...[
   line('Connexion',r.reachable||'Inconnue'),line('Dernier contact',clean(h.contact)?format.dateNode(h.contact):''),
   line('État WAPT',stateOf(r,'status','host'),r.status==='ERROR'&&'Le détail des paquets est dans la fiche.'),line('Audit',stateOf(r,'audit','audit')),
   line('Utilisateur',screen.shown(r,'user'),!secret('user')&&accounts.length&&'Aussi vu : '+accounts.join(', '),window.wxChamps.conflict(r)&&warn('Comptes différents selon le relevé.')),
   line('Site',[r.site,r.siteName].filter(Boolean).join(' · '),r.siteOrigin&&'D’après : '+r.siteOrigin,warn(r.siteIssue)),line('Unité',r.ou),
   line('Adresse IP',screen.shown(r,'ip'),!secret('ip')&&champs.unusual(r)&&warn('Hors du réseau habituel du site'+(usual?', '+usual:'')+'.')),
   line('Système',r.os),line('Modèle',r.model),line('Agent',r.version,r.version&&champs.reference()&&champs.engine.read('agent:[retard]').error===''&&champs.engine.matcher(champs.engine.read('agent:[retard]').conditions)(r)&&warn('En retard sur '+champs.reference()+' · '+window.wxParc.reference().source+'.')),
   line('Inventaire',clean(h.inventory)?format.dateNode(h.inventory):'','Système et modèle viennent de cet inventaire.'),extended(r),
   line('UUID',issue||!r.uuid?'UUID à vérifier':r.uuid,issue&&window.wxUuid.labels[issue])
  ].flat());
  const open=action('AsideOpen','Ouvrir la fiche','external','',()=>window.wxSource.open(h)),copy=identified(action('','','copy','outline',()=>copyReference(h)),'AsideReference','Copier la référence');
  const tools=action('AsideTools','Outils','tools','outline',()=>window.wxActions.hostMenu(tools,h));tools.title='Le menu du clic droit, pour ce poste';tools.setAttribute('aria-label','Outils de '+(r.name||'ce poste'));tools.setAttribute('aria-haspopup','menu');
  open.dataset.part='open';copy.dataset.part='copy';tools.dataset.part='tools';open.hidden=!can('Accueil');copy.hidden=!can('hostReference');tools.hidden=!can('context');
  const body=box('pa-body',list);
  if(can('workspace')){
   const tabs=box('pa-tabs'),chosen=screen.checked(),source=screen.snapshot();
   const multi=chosen.length>1;
   if(multi)tabs.append(node('small','',chosen.length.toLocaleString('fr-FR')+' postes cochés · aperçu de la ligne active uniquement.'));
   for(const [name,title,feature] of [['Matériel','Matériel','Inventaire'],['Logiciels','Logiciels','software'],['Paquets','Paquets','packages'],['Tâches','File et journaux','tracking'],['Windows Update','Windows Update','updates'],['Historique','Historique','history']]){
    if(!can('Accueil')||!can(feature))continue;
    const b=button(name,'','link',()=>{
     if(locked()||window.wxGarde?.masked()||!can('Accueil')||!can(feature)||!can('workspace'))return;
     if(row!==r||source!==screen.snapshot()||screen.checked().length>1||window.wxSource.hostIndex(h)<0||
       screen.rows().some(x=>x!==r&&clean(x.name).toLowerCase()===clean(r.name).toLowerCase())){
      notice('Fiche ambiguë ou renouvelée. Vérifiez la ligne et relisez le poste.','warn');return
     }
     window.wxFiche.open(h,title)
    });
    b.disabled=multi||!!issue||!r.name||!r.uuid;
    b.title=b.disabled?'Vérifiez la sélection et son identité.':'Ouvrir '+title+' pour '+r.name;
    b.dataset.part='details-'+feature;tabs.append(b)
   }
   body.prepend(tabs)
  }
  body.tabIndex=0;body.dataset.part='body';body.setAttribute('role','region');body.setAttribute('aria-label','Détails de '+(r.name||'ce poste'));
  aside.replaceChildren(grip,box('pa-head',box('',node('h3','',r.name||'Sans nom'),node('small','',r.fqdn&&r.fqdn!==r.name?r.fqdn:'')),star,close),body,box('pa-foot',open,tools,copy,node('small','','Relevé du '+(clean(screen.snapshot()?.stamp)||'parc')+'. Rien n’est relu ici.')));
  body.scrollTop=at;if(kept)aside.querySelector('[data-part="'+kept+'"]')?.focus({preventScroll:true})
 }

 // --- Largeur
 grip.setAttribute('role','separator');grip.setAttribute('aria-orientation','vertical');grip.setAttribute('aria-label','Largeur de l’aperçu');grip.tabIndex=0;grip.title='Glissez pour changer la largeur. Double-clic pour la rétablir.';
 function measure(w=side().width){grip.setAttribute('aria-valuemin','240');grip.setAttribute('aria-valuemax','900');grip.setAttribute('aria-valuenow',String(Math.round(fitting(w))))}
 const resize=w=>{grid.side(fitting(w),true);aside.style.width=fitting(w)+'px';measure(w)};
 grip.ondblclick=()=>resize(WIDTH);
 grip.onkeydown=e=>{const d={ArrowLeft:16,ArrowRight:-16}[e.key];if(!d)return;e.preventDefault();e.stopPropagation();resize(side().width+d)};
 grip.onpointerdown=e=>{
  if(e.button)return;
  e.preventDefault();const start=e.clientX,from=aside.offsetWidth;let next=from;
  grip.setPointerCapture(e.pointerId);grip.classList.add('pa-on');
  grip.onpointermove=m=>{next=fitting(from+start-m.clientX);aside.style.width=next+'px'};
  grip.onpointerup=grip.onpointercancel=()=>{grip.onpointermove=grip.onpointerup=grip.onpointercancel=null;grip.classList.remove('pa-on');if(next!==from)resize(next)}
 };
 // Échap ferme, que le clavier soit dans le volet ou resté sur la ligne.
 split.addEventListener('keydown',e=>{
  if(e.key==='Escape'&&!aside.hidden&&!e.defaultPrevented){e.preventDefault();e.stopPropagation();toggle(false);grid.focus(row||undefined)}
 });
 // La fenêtre rétrécit : le volet se replie sans oublier qu’il était ouvert.
 let was=null;
 let span=0;
 new ResizeObserver(([e])=>{const w=e.contentRect.width;if(!w||w===span)return;span=w;requestAnimationFrame(()=>{
  const now=narrow();if(!split.clientWidth)return;
  if(now!==was){was=now;over=false;show()}else if(!aside.hidden&&!now)aside.style.width=fitting(side().width)+'px'
 })}).observe(split);

 screen.watch(what=>{
  if(what.clear){row=null;over=false;show();return}
  if(what.aside!==undefined){toggle(what.aside,what.row);return}
  if('active' in what){if(what.active){row=what.active;draw()}return}
  if(what.load){
   // Les fiches relues sont d’autres objets. Seul un UUID sûr désigne encore le même poste.
   row=row&&screen.twin(row);show();return
  }
  // Écarté par un filtre. Une ligne d’un relevé remplacé attend, elle, d’être retrouvée par son UUID.
  if(what.filter&&row&&screen.rows().includes(row)&&!screen.view().includes(row))row=null;
  if(what.filter||what.star||what.mask)draw()
 });
 for(const event of ['wxFeaturesChanged','wxPrefs'])window.addEventListener(event,show);
 fromCard.hidden=!can('hostReference');window.addEventListener('wxFeaturesChanged',()=>{fromCard.hidden=!can('hostReference')});
 show();
 let count=0;
 window.addEventListener('wxSelection',()=>{
  const n=screen.checked().length;if(n===count)return;
  count=n;if(!aside.hidden&&can('workspace'))draw()
 });
 window.wxReference=Object.freeze({text:reference,copy:copyReference})
})();
