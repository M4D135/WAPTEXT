;(()=>{
 'use strict';
 // Un seul document. Les onglets désignent les sections existantes, jamais des copies.
 const pcView=window.wxPostes?.screen;
 if(!pcView||!$('nav'))return;
 const can=k=>window.wxFeatures?.can(k)!==false;
 const allowed=id=>Object.hasOwn(pages,id)&&can(id)&&(!window.wxDemonstration?.active||['Postes','Annuaire','Lots'].includes(id));
 const blocked=()=>locked()||window.wxGarde?.masked()||!!document.querySelector('dialog[open]');
 const available=()=>can('workspace')&&!blocked();
 const label=id=>({Postes:'Inventaire',Inventaire:'Matériel du poste',Accueil:'Fiche du poste',Applications:'Logiciels et correctifs',Operations:'Suivi',Lots:'Lots',Annuaire:'Explorateur AD'})[id]||pages[id]?.[1];
 const families={
  Serveur:['Serveur','Compte','ClientWapt','acl','Pack','Entreprise'],
  Agent:['Accueil','Inventaire','Service','Cache','Journaux','Reboot'],
  Paquets:['Depot','Applications','Lots','deploiement','Operations','wads'],
  Affichage:['Postes','Parc','Supervision','Terrain','Analyse','Requetes','Reglages'],
  Outils:['Annuaire','Interventions','Renommer','Ou','Laps','Ping','Partage','Toolbox','Console','Remplacement'],
  WAPTEXT:['Traiter','Garanties','Lieux','Menu']
 };
 const make=(tag,id,parent)=>{const n=el(tag);n.id=id;if(parent)parent.append(n);return n};
 const cmd=(name,img,fn)=>{const b=button(name,img,'link',fn);b.type='button';return b};
 const small=(name,img,fn)=>{const b=cmd(name,img,fn);b.classList.add('dk-small');b.setAttribute('aria-label',name);return b};
 const root=make('div','wxDesk'),line=make('div','deskMenus',root),strip=make('div','deskStrip',root),tabs=make('div','deskTabs',strip);
 document.querySelector('#main>.content').prepend(root);
 const tree=make('div','deskTree');$('nav').before(tree);
 const jump=small('Périmètre du relevé','tree',()=>{tree.toggleAttribute('data-open');tree.querySelector('button')?.focus()});
 jump.id='deskTreeToggle';jump.setAttribute('aria-controls',tree.id);strip.prepend(jump);
 const panel=make('div','deskPopup',document.body),hint=make('div','deskHint',document.body);
 panel.hidden=hint.hidden=true;
 const initial=['Postes','Depot','Applications','Requetes','Annuaire','Operations','Lots','wads'];
 let order=[...initial],pins=new Set(['Postes']),visited=[],origin=null,moving=null,tiles=[],arrangement='',last=null;
 const defaults=()=>({x:500,y:500,width:214,tree:0,row:0,quick:true});
 let size=defaults(),desks=[null,null,null];
 const slot=make('div','deskStage',document.body);
 const rail=make('div','deskRail',document.body),branchGrip=make('div','deskBranch',tree.parentElement);
 const clamp=(n,lo,hi)=>Math.max(lo,Math.min(hi,Math.round(n)));
 const snapshot=()=>({...size,order:[...order],pins:[...pins],panes:[...tiles],plan:tiles.length?arrangement:'full'});
 let premiereConnexion=false,reprise=null,derniere='',prevu=false;
 window.wxBureauPret=()=>{
  // L'initialisation du profil peut encore lancer sa détection de serveur.
  const pret=()=>{
   if(!can('workspace')||!can('tiling')||window.wxGarde?.masked())return;
   if(blocked())return void setTimeout(pret,150);
   pont('pret')
  };
  setTimeout(pret,50)
 };
 const pont=message=>window.chrome?.webview?.postMessage('Disposition:'+message);
 function memoriser(manuel=false){
  if(reprise===null||!can('tiling')||!can('workspace')||window.wxGarde?.masked()||window.wxDemonstration?.active)return;
  const texte=JSON.stringify(snapshot());
  if(manuel||reprise&&derniere!==texte){pont((manuel?'manuel:':'etat:')+texte);derniere=texte}
 }
 function modifie(){
  if(!reprise||prevu)return;
  prevu=true;queueMicrotask(()=>{prevu=false;memoriser()})
 }
 // Le natif a déjà validé la disposition. Une reprise ne passe jamais par show()
 // et ne redemande ni lecture, ni sélection, ni confirmation de l'ancienne session.
 window.wxDisposition=data=>{
  if('sauve' in data||'oublie' in data){
   if(!data.sauve&&!data.oublie)return notice('Enregistrement impossible. Vérifiez les fenêtres et réessayez.','warn');
   reprise=!!data.sauve;
   return notice(reprise?'Fenêtres enregistrées. Reprise automatique à la fermeture.':'Disposition oubliée. Reprise désactivée.','ok')
  }
  if(data.connexion&&reprise&&premiereConnexion){reprise=null;premiereConnexion=false}
  if(reprise!==null||window.wxDemonstration?.active||!can('workspace'))return;
  const debut=performance.now();
  function reprendre(){
   if(reprise!==null||!can('workspace')||window.wxGarde?.masked())return;
   if(blocked()){
    if(performance.now()-debut<30000)setTimeout(reprendre,150);
    return
   }
   const d=data.bureau;
   let complet=true;
   if(d&&can('tiling')){
    order=d.order.filter(chosen);pins=new Set(d.pins.filter(id=>order.includes(id)));
    size={x:d.x,y:d.y,width:d.width,tree:d.tree,row:d.row,quick:d.quick};
    for(const id of data.onglets){
     if(!can('secondWindow')||!chosen(id))continue;
     if(!order.includes(id))order.push(id);
     sortir(id,null,null,true);
     if(!dehors.has(id))complet=false
    }
    if(d.panes.includes(page)&&d.panes.every(id=>safe(id)&&!dehors.has(id))){
     tiles=[...d.panes];arrangement=d.plan
    }
    draw();paint();resizeDesk()
   }
   reprise=data.active;
   premiereConnexion=!data.connexion&&reprise&&dehors.size>0&&!window.wxSource?.current();
   memoriser();
   if(complet)pont('fin');
   else notice('Certaines fenêtres restent dans la console. La disposition précédente est conservée.','warn')
  }
  reprendre()
 };
 function resizeDesk(){
  const body=document.body,active=can('workspace');
  rail.hidden=!active;branchGrip.hidden=!active||tree.hidden;
  for(const [key,value] of [['width',size.width],['tree',size.tree],['row',size.row]])
   body.style.setProperty('--desk-'+key,active&&value?value+'px':'');
  body.toggleAttribute('data-desk-rows',active&&!!size.row);
  body.toggleAttribute('data-desk-tree',active&&!!size.tree);
  rail.setAttribute('aria-valuenow',size.width);
  branchGrip.setAttribute('aria-valuenow',size.tree||tree.offsetHeight);
  if(!branchGrip.hidden)branchGrip.style.top=tree.getBoundingClientRect().bottom+'px';
  bounds()
 }
 function customize(b){
  if(!available())return;
  const items=[];
  for(const [name,key,delta] of [['Réduire les lignes','row',-1],['Agrandir les lignes','row',1],['Réduire le menu','width',-12],['Agrandir le menu','width',12]]){
   const line=key==='row';
   items.push(cmd(name+' · '+(size[key]||31)+' px','',()=>{
    if(!available())return;
    size[key]=clamp((size[key]||31)+delta,line?24:160,line?56:440);
    resizeDesk();close();customize(b)
   }))
  }
  items.push(cmd(size.quick?'Masquer les actions rapides':'Afficher les actions rapides','',()=>{
   close();if(available()){size.quick=!size.quick;actions();bounds()}
  }));
  if(reprise!==null&&can('tiling')){
   items.push(el('strong','','Au prochain lancement'));
   items.push(cmd(reprise?'Enregistrer les fenêtres maintenant':'Activer et enregistrer les fenêtres','',()=>{
    close();if(available())memoriser(true)
   }));
   if(reprise)items.push(cmd('Oublier et désactiver la reprise','',()=>{
    close();if(available())pont('oublier')
   }))
  }
  items.push(el('strong','','Mes dispositions'));
  desks.forEach((value,i)=>{
   const load=cmd('Charger '+(i+1),'',()=>applyDesk(value));load.disabled=!value;
   items.push(load,cmd('Enregistrer '+(i+1),'',()=>{
    close();if(!available()||window.wxDemonstration?.active)return;
    const next=desks.slice();next[i]=snapshot();desks=next;window.wxSaveStyle({desk:next})
   }))
  });
  items.push(cmd('Rétablir le bureau Trio','rotate',()=>applyDesk(null)));
  menu(b,'Personnaliser le bureau',items)
 }
 window.addEventListener('wxPrefs',({detail})=>{
  if(Object.hasOwn(detail,'desk'))desks=Array.isArray(detail.desk)&&detail.desk.length===3?detail.desk.slice():[null,null,null]
 });
 function applyDesk(saved){
  close();if(!available())return;
  const d=saved||{...defaults(),order:[...initial,'Accueil'],pins:['Postes'],plan:'three',panes:['Postes','Accueil','Depot']};
  const shape=choices.find(c=>c[0]===d.plan);
  if(!shape||![d.order,d.pins,d.panes].every(Array.isArray))return notice('Disposition invalide.','warn');
  const missing=d.panes.some(id=>!safe(id)||!visited.includes(id));
  if(saved&&d.panes.length&&(!can('tiling')||missing||!d.panes.includes(page))){
   return notice('Visitez les sections autorisées de cette disposition, puis revenez sur l’une d’elles. Aucune lecture lancée.','warn')
  }
  rentrer();
  last={tiles,arrangement,size:{...size},order:[...order],pins:new Set(pins)};
  order=[...new Set(d.order.filter(chosen))];pins=new Set(d.pins.filter(id=>order.includes(id)));
  size={x:d.x,y:d.y,width:d.width,tree:d.tree,row:d.row,quick:d.quick};
  arrangement=d.plan;tiles=missing?[]:[...d.panes];draw();paint();
  if(!saved&&!tiles.length)notice('Bureau rétabli. Pour le Trio, visitez Inventaire, Fiche du poste et Dépôt privé.','warn')
 }
 const chosen=id=>$(id)?.classList.contains('page')&&allowed(id);
 const safe=id=>chosen(id)&&['Postes','Parc','Supervision','Depot','Applications','Operations','Lots','Accueil','Terrain','Annuaire','Analyse','Requetes','Garanties','Traiter','Inventaire'].includes(id);
 // Adaptateur du contrôleur Rust. Seule la page locale de la fenêtre liée reçoit ce geste.
 window.wxBureauLie=(id,revision,fin,index)=>{
  const snap=window.wxSource?.current();
  if(dehors.size||!available()||!snap||snap.stale||String(snap.revision)!==revision||!Number.isSafeInteger(fin)||Date.now()>=fin||
     !safe(page)||window.wxDemonstration?.active||!can('Console')||!can('Postes')||
     moving||!panel.hidden||document.activeElement?.matches('input,textarea,select,[contenteditable=true]'))return false;
  if(id===null)return index===null;
  if(!safe(id))return false;
  const h=index===null?null:snap.hosts[index];
  if(index!==null&&(!Number.isSafeInteger(index)||index<0||id!=='Accueil'||!can('relations')||!h||wxSource.hostIndex(h)!==index))return false;
  if(h&&!wxSource.selectTarget(h,true))return false;
  if(page!==id||h)show(id);
  if(tiles.length)paint();
  const el=$(id);
  if(snap!==wxSource.current()||page!==id||el.hidden||el.inert||!el.getClientRects().length||window.wxGarde?.masked())return false;
  if(h){const current=wxSource.findHost();if(current.length!==1||current[0]!==h)return false}
  return true
 };
 const close=()=>{panel.hidden=true;panel.replaceChildren();origin?.setAttribute('aria-expanded','false');origin=null};
 function menu(b,title,buttons){
  if(!available())return;
  const same=origin===b;close();if(same)return;
  origin=b;b.setAttribute('aria-expanded','true');panel.replaceChildren(el('strong','',title),...buttons);
  const a=b.getBoundingClientRect();panel.hidden=false;
  panel.style.left=Math.max(4,Math.min(innerWidth-panel.offsetWidth-5,a.left))+'px';
  panel.style.top=Math.max(4,Math.min(innerHeight-panel.offsetHeight-5,a.bottom+3))+'px';
  panel.querySelector('button:not(:disabled)')?.focus({preventScroll:true})
 }
 // Le cadre Windows ne possède ni pont ni formulaire propre. Le nœud original
 // change de document et revient à son marqueur, y compris si le cadre se ferme.
 const dehors=new Map();
 const sortable=(id,restauration=false)=>available()&&can('secondWindow')&&can('tiling')&&chosen(id)&&(restauration||visited.includes(id))&&!dehors.has(id)&&!window.wxDemonstration?.active;
 let controle=0,apercu=null;
 function apercuPrincipal(){
  const suivant=dehors.has(page)&&safe(page)&&!blocked()?visited.find(k=>safe(k)&&!dehors.has(k)):null;
  if(apercu&&apercu.id!==suivant){
   apercu.noeud.inert=apercu.avant;apercu.noeud.hidden=apercu.id!==page;
   apercu.barre.remove();apercu=null
  }
  if(!suivant)return;
  if(!apercu){
   const noeud=$(suivant),barre=el('div','dk-retour');
   barre.append(cmd('Activer '+label(suivant),'',()=>go(suivant)));
   noeud.before(barre);apercu={id:suivant,noeud,barre,avant:noeud.inert}
  }
  apercu.noeud.inert=true;apercu.noeud.hidden=false
 }
 function activer(id,depuisBureau=false){
  const f=dehors.get(id);if(!f||!available()||!chosen(id))return;
  if(id!==page)show(id);
  actualiser();
  if(page!==id||f.w.closed||!depuisBureau||dehors.get(id)!==f)return;
  // Seul le clic dans la console demande le premier plan. Le focus reçu
  // par un autre cadre ne doit jamais provoquer une seconde activation.
  if(window.chrome?.webview)window.chrome.webview.postMessage('WAPTEXT_'+id);
  else f.w.focus()
 }
 function actualiser(){
  apercuPrincipal();
  for(const [id,f] of dehors){
   if(f.w.closed||!chosen(id)||!can('secondWindow')||!can('tiling')||window.wxGarde?.masked()){rattacher(id);continue}
   f.repere.hidden=page!==id;
   const actif=page===id&&!blocked();
   // Les pages exclues de la mosaïque restent détachées, sans aperçu inactif.
   const inerte=f.inactif||!actif,prive=!actif&&!safe(id);
   if(f.noeud.inert!==inerte)f.noeud.inert=inerte;
   if(f.noeud.hidden!==prive)f.noeud.hidden=prive;
   f.activer.classList.toggle('dk-prive',f.noeud.hidden);
   f.activer.hidden=actif;f.activer.disabled=blocked();
   if(f.d.body.className!==document.body.className)f.d.body.className=document.body.className;
   for(const cle of ['theme','density','motion','contrast','style','color']){
    const v=document.body.dataset[cle];
    if(v==null)delete f.d.body.dataset[cle];else f.d.body.dataset[cle]=v
   }
   if(f.d.documentElement.className!==document.documentElement.className)f.d.documentElement.className=document.documentElement.className;
   if(f.d.documentElement.style.cssText!==document.documentElement.style.cssText)f.d.documentElement.style.cssText=document.documentElement.style.cssText
  }
  if(!dehors.size&&controle){clearInterval(controle);controle=0}
 }
 function rattacher(id,devant){
  const f=dehors.get(id);if(!f)return;
  // La barre est reconstruite. Retrouver son titre sans déplacer le focus
  // d’une autre saisie, d’un dialogue ou de l’écran de masquage.
  const actif=document.activeElement;
  const titre=tabs.contains(actif)?actif.closest('[data-tab-id]')?.dataset.tabId:null;
  dehors.delete(id);wxDocuments.delete(id);
  f.noeud.inert=f.inactif;f.noeud.hidden=id!==page;
  f.repere.replaceWith(f.noeud);
  apercuPrincipal();
  if(devant!=null&&devant!==id){
   order=order.filter(x=>x!==id);const pos=order.indexOf(devant);
   order.splice(pos<0?order.length:pos,0,id)
  }
  if(!f.w.closed)f.w.close();
  hint.hidden=true;draw();paint();
  const retour=titre||(id===page?id:null);
  if(retour&&available()&&document.activeElement===document.body)
   tabs.querySelector('[data-tab-key="'+retour+'"]')?.focus({preventScroll:true})
 }
 function rentrer(){for(const id of [...dehors.keys()])rattacher(id)}
 window.wxRattacher=nom=>{for(const id of dehors.keys())if(nom==='WAPTEXT_'+id)rattacher(id)};
 function sortir(id,x,y,restauration=false){
  close();if(!sortable(id,restauration))return;
  const w=window.open('about:blank','WAPTEXT_'+id,'popup,width=960,height=680'+(x?',left='+(x-100)+',top='+(y-20):''));
  if(!w||w.closed)return notice('Fenêtre indisponible. L’onglet reste ici.','warn');
  try{
   if(w.opener!==window||w.location.href!=='about:blank'||!sortable(id,restauration)){w.close();return}
   const d=w.document;
   window.wxGarde?.suivreFenetre(w);
   d.documentElement.lang='fr';d.title=label(id)+' · WAPTEXT';
   for(const css of document.head.querySelectorAll('style'))d.head.append(css.cloneNode(true));
   d.body.dataset.page=id;d.body.className=document.body.className;
   d.body.style.cssText='display:flex;flex-direction:column;overflow:hidden';
   const barre=el('div','dk-floating'),titre=cmd(label(id),pages[id][2],()=>activer(id));
   const retour=cmd('Rattacher','copy',()=>rattacher(id));
   barre.append(titre,retour);
   const cadre=el('main','dk-cadre'),contenu=el('div','content');
   cadre.style.cssText='flex:1;min-height:0;overflow:auto;padding:6px;position:relative';
   cadre.append(contenu);d.body.append(barre,cadre);
   const bouton=cmd('Activer '+label(id),'',()=>activer(id));bouton.className='dk-reprendre';cadre.append(bouton);
   const repere=el('div','dk-retour');
   repere.append(cmd('Afficher la fenêtre · '+label(id),'external',()=>activer(id,true)),cmd('Rattacher ici','copy',()=>rattacher(id)));
   last=null;tiles=[];arrangement='';teardown();
   if(apercu?.id===id){apercu.noeud.inert=apercu.avant;apercu.barre.remove();apercu=null}
   const noeud=$(id);noeud.before(repere);
   dehors.set(id,{w,d,noeud,repere,inactif:noeud.inert,activer:bouton});
   wxDocuments.set(id,d);contenu.append(noeud);
   let geste=null;
   const annuler=()=>{hint.hidden=true;geste=null};
   titre.onpointerdown=e=>{
    if(e.button)return;
    titre.setPointerCapture(e.pointerId);geste={x:e.screenX,y:e.screenY}
   };
   titre.onpointermove=e=>{
    if(!geste||Math.hypot(e.screenX-geste.x,e.screenY-geste.y)<7)return;
    const px=e.screenX-window.screenX-(outerWidth-innerWidth)/2,py=e.screenY-window.screenY-(outerHeight-innerHeight);
    const r=tabs.getBoundingClientRect();geste.avant=null;hint.hidden=true;
    if(px<r.left-10||px>r.right+10||py<r.top-28||py>r.bottom+28)return;
    const voisin=[...tabs.children].find(n=>{const a=n.getBoundingClientRect();return px<a.left+a.width/2});
    geste.avant=voisin?.dataset.tabId||'';hint.textContent='';hint.hidden=false;
    Object.assign(hint.style,{left:(voisin||tabs.lastElementChild).getBoundingClientRect()[voisin?'left':'right']+'px',top:r.top+'px',width:'4px',height:r.height+'px'})
   };
   titre.onpointerup=()=>{const avant=geste?.avant;annuler();if(avant!=null&&available())rattacher(id,avant)};
   titre.onpointercancel=titre.onlostpointercapture=annuler;
   w.addEventListener('keydown',e=>{
    if(e.key==='Escape')annuler();
    if(e.altKey&&e.shiftKey&&e.code==='KeyD'){e.preventDefault();rattacher(id)}
    if(e.altKey&&e.code==='KeyR'&&available()){e.preventDefault();rattacher(id)}
   });
   w.addEventListener('pagehide',()=>rattacher(id),{once:true});
   let direct=!restauration;
   if(restauration){
    w.addEventListener('pointerdown',()=>{direct=true},{once:true});
    w.addEventListener('blur',()=>{direct=true},{once:true})
   }
   w.addEventListener('focus',()=>{if(direct&&page!==id&&available())activer(id)});
   if(!controle)controle=setInterval(actualiser,200);
   actualiser();draw();if(restauration)return;
   activer(id);
   if(page===id&&available()&&d.activeElement===d.body) titre.focus({preventScroll:true})
  }catch{
   rattacher(id);if(!w.closed)w.close();notice('La section reste dans la console.','warn')
  }
 }
 window.addEventListener('pagehide',rentrer);
 window.addEventListener('wxData',()=>{if(premiereConnexion&&!dehors.size)queueMicrotask(()=>pont('connexion'))},{once:true});
 new MutationObserver(()=>{if(dehors.size&&document.querySelector('dialog[open]')){
  if(premiereConnexion&&$('apiDialog')?.open)pont('pause:'+JSON.stringify([...dehors.keys()]));
  rentrer();window.focus()
 }})
  .observe(document.body,{attributes:true,subtree:true,attributeFilter:['open']});
 function go(id){
  close();if(!available()||!chosen(id))return;
  if(dehors.has(id))return activer(id,true);
  if(id===page){$(id).scrollIntoView({block:'nearest'});return}
  show(id)
 }
 function destinations(ids){return ids.filter(chosen).map(id=>{
  const b=cmd(label(id),pages[id][2],()=>go(id));b.dataset.dest=id;return b
 })}
 for(const [name,ids] of Object.entries(families)){
  const b=cmd(name,'',()=>{const items=destinations(ids);
   if(name==='Affichage')items.unshift(cmd('Personnaliser le bureau','sidebar',()=>{close();customize(b)}));
   menu(b,name,items)
  });b.dataset.family=name;b.setAttribute('aria-haspopup','true');line.append(b)
 }
 // Préparer un geste passe par le même formulaire et sa sélection vérifiée.
 const quickActions=el('div','dk-quick');document.querySelector('.headline .head-tools').prepend(quickActions);
 function actions(){
  quickActions.hidden=!size.quick||!can('workspace')||page!=='Postes'||window.wxDemonstration?.active||!can('deploiement');
  quickActions.replaceChildren();if(quickActions.hidden)return;
  for(const [op,title,img] of [['update','Vérifier les mises à jour','rotate'],['upgrade','Préparer la mise à niveau','download']]){
   const feature='deploy.'+op;if(!can(feature))continue;
   const b=cmd(title,img,()=>{
    if(!available()||page!=='Postes'||!can('deploiement')||!can(feature)||window.wxDemonstration?.active)return;
    const sel=pcView.checked(),shown=new Set(pcView.view());
    if(!sel.length||sel.some(r=>!shown.has(r)||!r.uuid||pcView.issue(r)))return notice('Vérifiez les postes cochés et les filtres avant de préparer cette action.','warn');
    const target=document.querySelector('[data-deploy-op="'+op+'"]');
    if(!target||target.disabled)return notice('Action indisponible pour cette session.','warn');
    show('deploiement');
    if(page==='deploiement'&&available()&&!target.disabled)target.click()
   });
   b.title=title+' · ouvrir la préparation, sans envoi';quickActions.append(b)
  }
 }
 const allViews=small('Toutes les sections','plus',()=>menu(allViews,'Ouvrir une section',destinations(Object.keys(pages))));
 const arrange=cmd('Répartir','sidebar',()=>placements(arrange));arrange.id='deskArrange';
 const help=small('Aide sur cet écran','info',()=>{if(available())$('toggleHint').click()});
 const toRight=el('span','dk-flex');line.append(toRight,arrange,help);
 strip.append(allViews);
 const choices=[
  ['left','Gauche','1fr 1fr','1fr',[1,2]],['right','Droite','1fr 1fr','1fr',[2,1]],
  ['top','Haut','1fr','1fr 1fr',[1,2]],['bottom','Bas','1fr','1fr 1fr',[2,1]],
  ['full','Réunir','1fr','1fr',[1]],['wide','Deux tiers','2fr 1fr','1fr',[1,2]],
  ['three','Trio','1fr 1fr','1fr 1fr',[1,2,1,3]],['four','Quarts','1fr 1fr','1fr 1fr',[1,2,3,4]]
 ];
 function grip(n,key,title){
  n.dataset.grip=key;n.tabIndex=0;n.setAttribute('role','separator');n.setAttribute('aria-label',title);
  const x=key==='x'||key==='width',pane=key==='x'||key==='y';
  n.setAttribute('aria-orientation',x?'vertical':'horizontal');
  const lo=pane?180:x?160:84,hi=pane?820:x?440:700;
  n.setAttribute('aria-valuemin',lo);n.setAttribute('aria-valuemax',hi);n.setAttribute('aria-valuenow',size[key]||tree.offsetHeight);
  function set(v){
   if(!available()||pane&&(!can('tiling')||!n.isConnected))return;
   size[key]=clamp(v,lo,hi);
   if(pane){paint();slot.querySelector('[data-grip="'+key+'"]')?.focus({preventScroll:true})}else resizeDesk()
  }
  n.onkeydown=e=>{
   if(!['ArrowLeft','ArrowRight','ArrowUp','ArrowDown','Home','End'].includes(e.key))return;
   e.preventDefault();e.stopPropagation();
   const step=(pane?25:12)*(['ArrowLeft','ArrowUp'].includes(e.key)?-1:1);
   set(e.key==='Home'?lo:e.key==='End'?hi:(size[key]||tree.offsetHeight)+step)
  };
  n.onpointerdown=e=>{
   if(e.button||!available())return;
   e.preventDefault();e.stopPropagation();n.setPointerCapture(e.pointerId);
   const area=slot.getBoundingClientRect(),at=tree.getBoundingClientRect();
   const stopDrag=()=>{n.onpointerup=n.onpointermove=n.onpointercancel=n.onlostpointercapture=null;hint.hidden=true;window.removeEventListener('keydown',cancel,true)};
   const cancel=k=>{if(k.key==='Escape')stopDrag()};
   window.addEventListener('keydown',cancel,true);
   n.onpointercancel=n.onlostpointercapture=stopDrag;
   n.onpointermove=m=>{
    if(!available())return stopDrag();
    hint.textContent='';hint.hidden=false;
    Object.assign(hint.style,{left:(x?m.clientX:pane?area.left:0)+'px',top:(x?pane?area.top:at.top:m.clientY)+'px',width:(x?3:pane?area.width:at.width)+'px',height:(x?pane?area.height:innerHeight-at.top:3)+'px'})
   };
   n.onpointerup=m=>{stopDrag();set(pane?1000*(x?(m.clientX-area.left)/area.width:(m.clientY-area.top)/area.height):x?m.clientX:m.clientY-at.top)}
  }
 }
 grip(rail,'width','Largeur de navigation');grip(branchGrip,'tree','Hauteur de l’arborescence');
 function geometry(n,key,index){
  const [,,cols,rows,ids]=choices.find(x=>x[0]===key),c=cols.split(' ').map(s=>parseInt(s)),h=rows.split(' ').length;
  const i=ids.indexOf(index+1),j=ids.lastIndexOf(index+1),w=c.reduce((a,b)=>a+b);
  if(n.classList.contains('dk-cell')){
   const cut=c.length===1?100:size.x/10,at=h===1?100:size.y/10;
   n.style.left=(i%c.length?cut:0)+'%';n.style.width=(i%c.length?100-cut:cut)+'%';
   n.style.top=(i>=c.length?at:0)+'%';n.style.height=(i>=c.length?100-at:j>=c.length?100:at)+'%';return
  }
  n.style.left=100*(i%c.length?c[0]:0)/w+'%';n.style.width=100*c[i%c.length]/w+'%';
  n.style.top=100*Math.floor(i/c.length)/h+'%';n.style.height=100*(1+Math.floor(j/c.length)-Math.floor(i/c.length))/h+'%'
 }
 function placements(b){
  const body=[];
  for(const start of [0,4]){
   const row=el('div','dk-choices');
   for(const [key,name,,,ids] of choices.slice(start,start+4)){
    const c=cmd(name,'',()=>place(key,page)),shape=el('i');
    for(let i=0;i<Math.max(...ids);i++){const part=el('i');geometry(part,key,i);shape.append(part)}
    c.prepend(shape);c.dataset.place=key;c.disabled=key!=='full'&&(!safe(page)||pool(page).length<Math.max(...ids));
    if(c.disabled)c.title='Ouvrez d’abord les sections à juxtaposer. Les écrans sensibles restent seuls.';
    row.append(c)
   }
   body.push(row);if(!start)body.push(el('strong','','Organiser les sections ouvertes'))
  }
  if(!safe(page)||pool(page).length<2)body.push(el('small','','Visitez au moins deux sections compatibles. Les comptes et les écrans sensibles restent seuls.'));
  const undo=cmd('Annuler le placement','history',restore);undo.disabled=!last;
  body.push(undo,cmd('Tout réunir','copy',()=>{rentrer();place('full',page)}));
  if(dehors.size)body.push(cmd('Rattacher toutes les fenêtres','copy',rentrer));
  if(sortable(page))body.push(cmd('Détacher cet onglet','external',()=>sortir(page)));
  if(!$('wxDetach')?.hidden&&$('wxDetach')&&can('secondWindow'))body.push(cmd('Fenêtre Windows en lecture seule','external',()=>{close();if(available())$('wxDetach').click()}));
  menu(b,'Placer la section active',body)
 }
 // Les pages en arrière-plan restent inertes. Seule la page courante reçoit le clavier,
 // les clics et les confirmations. Une disposition ne provoque aucune navigation.
 const pool=id=>[...new Set([id,page,...tiles,...visited])].filter(x=>visited.includes(x)&&safe(x)&&!dehors.has(x));
 function teardown(){
  for(const n of all('.page.dk-pane')){
   n.classList.remove('dk-pane');n.hidden=n.id!==page;
   if(n.hasAttribute('data-dk-inert')){n.inert=false;n.removeAttribute('data-dk-inert')}
   for(const p of ['left','top','width','height'])n.style.removeProperty('--dk-'+p)
  }
  slot.replaceChildren();slot.hidden=true
 }
 function bounds(){
  modifie();
  if(!tiles.length||slot.hidden)return;
  const area=$('main').getBoundingClientRect(),at=document.querySelector('.page-head').getBoundingClientRect();
  const top=Math.max(area.top,at.bottom+4),height=area.bottom-top-5;
  if(height<160||area.width<460){teardown();tiles=[];arrangement='';return}
  Object.assign(slot.style,{top:top+'px',height:height+'px',left:area.left+5+'px',width:area.width-10+'px'});
  for(const cell of slot.querySelectorAll(".dk-cell")){
   const a=cell.getBoundingClientRect(),n=$(cell.dataset.pane);
   for(const [p,v] of Object.entries({left:a.left+3,top:a.top+34,width:a.width-6,height:a.height-37}))n.style.setProperty('--dk-'+p,v+'px')
  }
 }
 function paint(){
  teardown();
  if(!can('workspace')||!can('tiling')||!tiles.includes(page)||!tiles.every(safe)||window.wxGarde?.masked()){
   tiles=[];arrangement='';return
  }
  slot.hidden=false;
  tiles.forEach((id,i)=>{
   const n=$(id),cell=el('div','dk-cell');cell.dataset.pane=id;geometry(cell,arrangement,i);
   const name=cmd(label(id),pages[id][2],()=>go(id));name.dataset.tabKey=id;
   name.onkeydown=e=>{
    if(!e.altKey||!available()||!can('tiling')||!['ArrowLeft','ArrowRight','ArrowUp','ArrowDown','Home','End'].includes(e.key))return;
    e.preventDefault();e.stopPropagation();
    const j=clamp(({Home:0,End:tiles.length-1,ArrowRight:i+1,ArrowDown:i+1})[e.key]??(i-1),0,tiles.length-1);
    last={tiles:[...tiles],arrangement,size:{...size}};
    [tiles[i],tiles[j]]=[tiles[j],tiles[i]];paint();slot.querySelector('[data-tab-key="'+id+'"]')?.focus({preventScroll:true})
   };
   const back=small('Réunir les sections','copy',()=>place('full',page));cell.append(name,back);
   cell.classList.toggle('dk-current',id===page);
   if(id!==page){
    if(!n.inert){n.inert=true;n.dataset.dkInert=''}
    const cover=cmd('Activer '+label(id),'',()=>go(id));cover.classList.add('dk-cover');cell.append(cover)
   }
   n.classList.add('dk-pane');n.hidden=false;slot.append(cell)
  });
  if(!['top','bottom'].includes(arrangement)){
   const v=el('div','dk-split');v.style.left=size.x/10+'%';grip(v,'x','Largeur des volets');slot.append(v)
  }
  if(['top','bottom','three','four'].includes(arrangement)){
   const v=el('div','dk-split');v.style.top=size.y/10+'%';v.style.left=(arrangement==='three'?size.x/10:0)+'%';grip(v,'y','Hauteur des volets');slot.append(v)
  }
  bounds()
 }
 function place(key,first){
  close();if(!available()||!can('tiling'))return;
  const plan=choices.find(x=>x[0]===key);if(!plan)return;
  const count=Math.max(...plan[4]),list=pool(first).slice(0,count);
  if(count>1&&(!list.includes(page)||!list.includes(first)||list.length<count))return notice('Ouvrez les sections à répartir avant le placement.','warn');
  last={tiles,arrangement,size:{...size}};tiles=count>1?list:[];arrangement=key;
  size.x=key==='wide'?667:500;size.y=500;
  $('main').scrollTop=0;paint()
 }
 function restore(){
  close();if(!available()||!last||!can('tiling'))return;
  if(last.size)size=last.size;if(last.order)({order,pins}=last);({tiles,arrangement}=last);last=null;draw();paint()
 }
 function tabMenu(b,id){
  if(dehors.has(id))return menu(b,label(id),[cmd('Afficher la fenêtre','external',()=>go(id)),cmd('Rattacher ici','copy',()=>{close();rattacher(id)})]);
  const list=[cmd(pins.has(id)?'Désépingler':'Épingler','star',()=>{
   close();if(!available())return;
   if(pins.has(id))pins.delete(id);else pins.add(id);
   order.sort((a,b)=>Number(pins.has(b))-Number(pins.has(a)));draw()
  })];
  if(can('tiling')&&safe(id)&&visited.includes(id)&&pool(id).length>1){
   list.push(cmd('Placer à gauche','sidebar',()=>place('left',id)),cmd('Placer à droite','sidebar',()=>place('right',id)))
  }
  if(sortable(id))list.push(cmd('Détacher cet onglet','external',()=>sortir(id)));
  if(id===page&&$('wxDetach')&&!$('wxDetach').hidden&&can('secondWindow'))list.push(cmd('Détacher en lecture seule','external',()=>{close();if(available())$('wxDetach').click()}));
  if(!pins.has(id))list.push(cmd('Fermer cet onglet','close',()=>{
   close();if(!available())return;
   const next=order.find(x=>x!==id&&chosen(x));if(!next)return;
   if(id===page)go(next);if(page===id)return;
   order=order.filter(x=>x!==id);visited=visited.filter(x=>x!==id);
   if(tiles.includes(id)){tiles=[];last=null;paint()}draw()
  }));
  menu(b,label(id),list)
 }
 function draw(){
  modifie();
  actions();root.hidden=!can('workspace');arrange.hidden=!can('tiling');close();
  for(const b of line.querySelectorAll('[data-family]'))b.hidden=!families[b.dataset.family].some(chosen);
  if(chosen(page)&&!order.includes(page))order.push(page);
  tabs.replaceChildren();
  for(const id of order.filter(chosen)){
   const wrap=el('div','dk-tab'),b=cmd(label(id),pages[id][2],()=>go(id)),more=small('Options de '+label(id),pins.has(id)?'star':'down',()=>tabMenu(more,id));
   b.dataset.tabKey=id;wrap.dataset.tabId=id;wrap.oncontextmenu=e=>{e.preventDefault();tabMenu(more,id)};
   if(page===id)b.setAttribute('aria-current','page');
   if(dehors.has(id)){wrap.dataset.detache='';b.title=label(id)+' · Afficher la fenêtre'}
   b.onkeydown=e=>{
    if(!['ArrowRight','ArrowLeft','Home','End'].includes(e.key))return;
    e.preventDefault();e.stopPropagation();const buttons=[...tabs.querySelectorAll('[data-tab-key]')],i=buttons.indexOf(b);
    const j=({Home:0,End:buttons.length-1,ArrowRight:i+1,ArrowLeft:i-1})[e.key];if(!buttons[j])return;
    if(e.altKey&&available()){const a=order.indexOf(id),z=order.indexOf(buttons[j].dataset.tabKey);[order[a],order[z]]=[order[z],order[a]];draw();tabs.querySelector('[data-tab-key="'+id+'"]').focus()}
    else buttons[j].focus()
   };
   wrap.append(b,more);tabs.append(wrap)
  }
  const active=tabs.querySelector('[aria-current]');
  if(active){const n=active.parentElement;if(n.offsetLeft<tabs.scrollLeft||n.offsetLeft+n.offsetWidth>tabs.scrollLeft+tabs.clientWidth)tabs.scrollLeft=n.offsetLeft}
  treeVisibility()
 }
 function treeVisibility(){
  const showTree=can('workspace')&&page==='Postes'&&can('hostTree')&&allowed('Postes')&&!window.wxGarde?.masked()&&!!pcView.snapshot();
  tree.hidden=!showTree;jump.hidden=!showTree;if(!showTree)tree.removeAttribute('data-open');resizeDesk()
 }
 function branches(){
  treeVisibility();const snap=pcView.snapshot();
  const expanded=new Set([...tree.querySelectorAll('details[open]')].map(n=>n.dataset.key)),first=!tree.childElementCount;
  tree.replaceChildren();if(!can('workspace')||!snap||!can('hostTree')||!allowed('Postes')||window.wxGarde?.masked())return;
  function branch(txt,img,list){
   const b=cmd(txt,img,()=>{
    if(blocked()||!allowed('Postes')||!can('hostTree'))return;
    if(pcView.branch(snap,list,txt)){tree.removeAttribute('data-open');tree.querySelector('[aria-current]')?.removeAttribute('aria-current');b.setAttribute('aria-current','true')}
   });
   b.append(el('small','',(list||pcView.rows()).length.toLocaleString('fr-FR')));return b
  }
  tree.append(branch('Tous les postes','fleet',null));
  // L’OU n’est qu’une déclaration WAPT. Les DN complexes restent intacts.
  const path=txt=>{
   if(!txt||/\\|[+;]/.test(txt))return [txt||'Sans unité'];
   const parts=txt.split(',').map(s=>s.trim());
   if(!parts.every(s=>/^(OU|DC)=[^=]+$/i.test(s)))return [txt];
   const domain=parts.filter(s=>/^DC=/i.test(s)).map(s=>s.slice(3)).join('.');
   const units=parts.filter(s=>/^OU=/i.test(s)).map(s=>s.slice(3)).reverse();
   return [domain,...units].filter(Boolean)
  };
  const groups=[['Sites','location',r=>[r.site||'Sans site']],['Unités déclarées par WAPT','folder',r=>[r.ou||'Sans unité']],['Groupes WAPT','bundle',r=>{
   const g=pcView.champs.measure(r)?.groups;return Array.isArray(g)?g.length?[...new Set(g)]:['Sans groupe']:[]
  }]];
  for(const [title,img,values] of groups){
   const d=el('details'),map=new Map();d.dataset.key=title;d.open=expanded.has(title)||first&&img!=='bundle';
   d.append(el('summary','',title));
   for(const r of pcView.rows())for(const key of values(r)){
    if(typeof key!=='string'||!key.trim())continue;
    if(!map.has(key))map.set(key,[]);map.get(key).push(r)
   }
   const sorted=m=>[...m.keys()].sort((a,b)=>a.localeCompare(b,'fr',{numeric:true}));
   if(img==='folder'&&map.size){
    const base={next:new Map()};
    for(const key of sorted(map)){
     let point=base;
     for(const part of path(key).slice(0,32)){
      if(!point.next.has(part))point.next.set(part,{next:new Map(),rows:[]});
      point=point.next.get(part);
      for(const row of map.get(key))point.rows.push(row)
     }
    }
    const add=(parent,m,level)=>{
     for(const k of sorted(m)){
      const item=m.get(k),b=branch(k,img,item.rows);
      if(!item.next.size){parent.append(b);continue}
      const levelBox=el('details','dk-level'),head=el('summary','',k);
      levelBox.open=level<2;levelBox.append(head,b);parent.append(levelBox);
      b.firstElementChild.nextElementSibling.textContent='Toute la branche';
      add(levelBox,item.next,level+1)
     }
    };
    add(d,base.next,0)
   }else for(const key of sorted(map))d.append(branch(key,img,map.get(key)));
   if(!map.size)d.append(el('small','',img==='bundle'?'Groupes non lus':'Aucun poste'));
   tree.append(d)
  }
 }
 function stop(){moving=null;hint.hidden=true}
 document.addEventListener('pointerdown',e=>{
  if(!panel.contains(e.target)&&!origin?.contains(e.target))close();
  if(!tree.contains(e.target)&&!jump.contains(e.target))tree.removeAttribute('data-open');
  const b=e.target.closest?.('[data-tab-key]');if(!b||e.button||!available())return;
  moving={id:b.dataset.tabKey,x:e.clientX,y:e.clientY,target:b,pointer:e.pointerId}
 });
 document.addEventListener('pointermove',e=>{
  if(!moving)return;
  const {clientX:x,clientY:y}=e,m=moving;
  if(!m.active&&Math.hypot(x-m.x,y-m.y)<7)return;
  if(!m.active&&e.isTrusted&&m.target.isConnected&&!m.target.hasPointerCapture(m.pointer)&&e.buttons===1)m.target.setPointerCapture(m.pointer);
  m.active=true;m.key=m.before=m.swap=null;hint.hidden=true;
  if((x<0||x>=innerWidth||y<0||y>=innerHeight)&&sortable(m.id)){
   m.key='dehors';hint.textContent='Détacher · '+label(m.id);hint.hidden=false;
   Object.assign(hint.style,{top:'8px',left:'calc(50% - 120px)',width:'240px',height:'36px'});return
  }
  const cell=tiles.includes(m.id)&&document.elementFromPoint(x,y)?.closest('.dk-cell,.dk-pane');
  const r=tabs.getBoundingClientRect(),area=$('main').getBoundingClientRect();
  if(y>=r.top-8&&y<=r.bottom+8&&x>=r.left&&x<=r.right){
   const near=[...tabs.children].find(n=>{const a=n.getBoundingClientRect();return x<a.left+a.width/2});
   m.before=near?.dataset.tabId||'';hint.textContent='';hint.hidden=false;
   Object.assign(hint.style,{left:(near||tabs.lastElementChild).getBoundingClientRect()[near?'left':'right']+'px',top:r.top+'px',width:'4px',height:r.height+'px'})
  }else if(cell&&can('tiling')&&x>area.left+50&&x<area.right-50&&y>area.top+140&&y<area.bottom-50){
   m.swap=cell.dataset.pane||cell.id;const rect=cell.getBoundingClientRect();hint.hidden=false;hint.textContent=label(m.id);
   Object.assign(hint.style,{left:rect.left+'px',top:rect.top+'px',width:rect.width+'px',height:rect.height+'px'})
  }else if(can('tiling')&&safe(m.id)&&visited.includes(m.id)&&pool(m.id).length>1){
   const h=area.bottom-r.bottom,k=x<area.left+70?'left':x>area.right-70?'right':y>area.bottom-60?'bottom':y<r.bottom+85?'top':x<area.left+area.width/2?'left':'right';
   m.key=k;hint.textContent=label(m.id)+' · '+choices.find(p=>p[0]===k)[1];hint.hidden=false;
   Object.assign(hint.style,{left:(area.left+(k==='right'?area.width/2:0))+'px',top:(r.bottom+(k==='bottom'?h/2:0))+'px',width:(area.width/(['left','right'].includes(k)?2:1))+'px',height:(h/(['top','bottom'].includes(k)?2:1))+'px'})
  }
 });
 document.addEventListener('pointerup',e=>{
  const m=moving;stop();if(!m?.active||!available())return;
  if(m.key==='dehors')return sortir(m.id,e.screenX,e.screenY);
  if(m.before!=null&&m.before!==m.id){
   order=order.filter(x=>x!==m.id);order.splice(m.before?order.indexOf(m.before):order.length,0,m.id);
   if(tiles.includes(m.id))place('full',page);draw()
  }else if(m.before===m.id&&tiles.includes(m.id))place('full',page);
  else if(m.swap&&can('tiling')&&tiles.includes(m.id)&&tiles.includes(m.swap)){
   const a=tiles.indexOf(m.id),b=tiles.indexOf(m.swap);last={tiles:[...tiles],arrangement,size:{...size}};
   [tiles[a],tiles[b]]=[tiles[b],tiles[a]];paint()
  }else if(m.key)place(m.key,m.id);
  else notice('Visitez la section et une autre vue compatible avant de les répartir.','warn')
 });
 document.addEventListener('pointercancel',stop);window.addEventListener('blur',stop);
 document.addEventListener('keydown',e=>{
  if(e.altKey&&e.shiftKey&&e.code==='KeyD'&&!e.ctrlKey&&!e.metaKey&&!e.defaultPrevented&&available()&&!e.target.closest?.('input,textarea,select,[contenteditable=true]')){
   e.preventDefault();e.stopPropagation();if(dehors.has(page))rattacher(page);else sortir(page);return
  }
  if(e.altKey&&e.code==='KeyD'&&!e.ctrlKey&&!e.metaKey&&!e.defaultPrevented&&available()&&can('secondWindow')&&$('wxDetach')&&!$('wxDetach').hidden&&!e.target.closest?.('input,textarea,select,[contenteditable=true]')){
   e.preventDefault();e.stopPropagation();$('wxDetach').click();return
  }
  if(e.altKey&&!e.ctrlKey&&!e.metaKey&&!e.defaultPrevented&&available()&&!e.target.closest?.('input,textarea,select,[contenteditable=true]')){
   const fn={KeyM:()=>placements(arrange),KeyP:()=>{close();customize(line.querySelector('[data-family="Affichage"]'))},KeyZ:restore,KeyR:()=>{rentrer();place('full',page)}}[e.code];
   if(fn&&can('tiling')){e.preventDefault();e.stopPropagation();fn();return}
  }
  if(e.key==='Escape'){const back=origin;stop();close();tree.removeAttribute('data-open');back?.focus();return}
  if(!panel.hidden&&['ArrowDown','ArrowUp'].includes(e.key)){
   const list=[...panel.querySelectorAll('button:not(:disabled)')];e.preventDefault();list[(list.indexOf(document.activeElement)+(e.key==='ArrowDown'?1:-1)+list.length)%list.length]?.focus()
  }
 });
 window.addEventListener('resize',()=>{close();resizeDesk()});
 $('main').addEventListener('scroll',bounds,{passive:true});
 new ResizeObserver(bounds).observe($('main'));
 new ResizeObserver(resizeDesk).observe(tree);
 pcView.watch(what=>{if(what.load||what.clear||what.mask)branches()});
 function visit(){
  if(chosen(page))visited=[page,...visited.filter(x=>x!==page&&chosen(x))];
  apercuPrincipal();draw();queueMicrotask(()=>{paint();actualiser()})
 }
 window.addEventListener('wxPage',visit);
 for(const name of ['wxFeaturesChanged','wxMask','wxClear','wxStale','wxUnmask'])window.addEventListener(name,()=>{
  stop();close();tiles=[];last=null;teardown();rentrer();visited=[];branches();visit()
 });
 visit();branches()
})();
