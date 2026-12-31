;(()=>{
 'use strict';
 const txt=v=>String(v??'').trim();
 const norm=v=>txt(v).normalize('NFD').replace(/\p{M}/gu,'').toLowerCase();
 const node=(cls,...children)=>{const n=el('div',cls);n.append(...children);return n};
 const btn=(title,icon,fn,cls='outline')=>button(title,icon,cls,()=>{if(!locked())fn()});
 const theme=el('style','',[
 '#wxMenu{position:fixed;z-index:21000;min-width:0;width:min(298px,calc(100vw - 16px));max-height:calc(100vh - 16px);overflow:auto;overscroll-behavior:contain;border-radius:15px;background:var(--wx-raised,var(--surface,#fff));color:var(--ink);border:1px solid var(--line);box-shadow:0 12px 45px #0f24463b,0 1px 5px #142b5621;padding:6px}',
 '#wxMenu button{border:0;box-shadow:none;padding:7px 10px;width:100%;text-align:left;justify-content:start;min-height:31px;background:none;color:var(--ink);font-size:12.5px;font-weight:500;gap:11px;border-radius:7px}#wxMenu button svg{color:var(--wx-accent,var(--blue));width:16px;height:16px}',
 '#wxMenu.cx-wide{width:min(860px,calc(100vw - 16px));columns:3 230px;column-gap:8px;padding:8px}#wxMenu .cx-block{break-inside:avoid;padding-bottom:5px}#wxMenu.cx-wide .cx-group{border-top:0;margin-top:0}#wxMenu.cx-wide .cx-head{column-span:all}',
 '#wxMenu button:is(:hover,:focus-visible){background:var(--wx-hover,#eef4ff);color:var(--wx-accent,var(--blue))}#wxMenu .cx-head{padding:9px 10px;background:var(--wx-soft,#f1f5fe);border-radius:10px;font-size:13px;font-weight:700;overflow-wrap:anywhere;margin-bottom:4px}#wxMenu .cx-group{font-size:10px;color:var(--secondary);text-transform:uppercase;letter-spacing:.06em;font-weight:700;padding:8px 10px 4px;margin-top:3px;border-top:1px solid var(--line)}',
 '#wxMenu .cx-sub{display:block;font-size:11.5px;font-weight:500;line-height:1.45;color:var(--secondary);margin-top:3px}[data-object].cx-active:not(tr){outline:2px solid var(--wx-accent,#2767ed);outline-offset:-2px;border-radius:8px}',
 '.cx-item.cx-active{background:var(--wx-hover,#ecf3ff)}.cx-item:focus-visible{outline:2px solid var(--wx-accent,#2767ed);outline-offset:-2px}#wxMenu .cx-none{margin:0;padding:9px 11px;color:var(--secondary);font-size:12.5px}body tr.cx-active>td{background:var(--wx-hover,#ecf3ff)!important}tr.cx-host:focus-visible{outline:2px solid var(--wx-accent,#2767ed);outline-offset:-2px}',
 '.eq-data{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(345px,100%),1fr));gap:10px;align-items:start;max-height:55vh;overflow:auto;overscroll-behavior:contain;padding:2px 4px 2px 0}.eq-item{background:var(--wx-soft,#f3f7fd);border:1px solid var(--line);border-radius:12px;padding:12px;min-width:0}.eq-item summary{font-weight:650;font-size:13px;overflow-wrap:anywhere;cursor:pointer;color:var(--ink)}',
 '.eq-item dl{margin:8px 0 0}.eq-field{display:grid;grid-template-columns:minmax(0,40%) minmax(0,1fr);gap:10px;padding:7px 0;border-top:1px solid var(--line);font-size:12px}.eq-field dt,.eq-field dd{margin:0;overflow-wrap:anywhere;font-size:12px;line-height:1.45;text-transform:none;letter-spacing:normal}.eq-field dt{color:var(--secondary);font-weight:500}.eq-field dd{font-weight:600;user-select:text;white-space:pre-wrap}',
 '.eq-controls{display:flex;flex-wrap:wrap;gap:8px;align-items:center}.eq-controls select{width:auto;max-width:100%}.eq-controls input{min-width:min(175px,100%);flex:1}.eq-controls h3{margin:0 8px 0 0}.eq-results small{font-size:11.5px;line-height:1.55}.eq-results{min-width:0}.eq-sub{display:block;color:var(--secondary);font-size:11px;font-weight:400;margin-top:4px;line-height:1.4;overflow-wrap:anywhere}',
 '.eq-tools{display:flex;gap:9px;min-width:0;flex-wrap:wrap;align-items:center}.eq-tools input{width:230px;max-width:100%}#pkgRows>.between{min-width:0}#pkgRows>.between>*{min-width:0;white-space:normal;overflow-wrap:anywhere}',
 '#pkgRows>.between:first-child{z-index:1;background:var(--wx-soft,#f2f6fd);color:var(--secondary)}#pkgRows .eq-sort{font-size:12px;padding:1px 3px;min-height:24px;justify-content:start;color:var(--secondary);text-align:left}#pkgRows .eq-sort:last-child{justify-content:end;text-align:right}'
 ].join('\n'));
 document.head.append(theme);
 const menu=el('div');menu.id='wxMenu';menu.setAttribute('role','menu');menu.hidden=true;menu.tabIndex=-1;document.body.append(menu);
 let anchor=null,previous=null;
 function close(returnFocus=false){
  if(menu.hidden)return;
  menu.hidden=true;menu.replaceChildren();anchor?.classList.remove('cx-active');
  if(returnFocus&&previous?.isConnected)previous.focus({preventScroll:true});anchor=null;previous=null;menu.classList.remove('cx-wide')
 }
 // Une ligne ouvre la liste des gestes de sa cible. Le menu se ferme dès que la liste change.
 // `notes` précise la cible sous son nom : son type, son site, son compte, son emplacement.
 function popup(row,on,target,{name,heads=[name],notes=[]},event,keyboard,whole=false){
  if(!whole&&window.wxFeatures?.can('context')===false)return;
  event?.preventDefault();event?.stopPropagation();close();
  if(locked()||!row.isConnected||!name||document.querySelector('dialog[open]'))return;
  const box=row.getBoundingClientRect();anchor=row;row.classList.add('cx-active');
  previous=event&&keyboard&&event.type!=='click'?event.target:row.matches('[tabindex],button')?row:row.querySelector('button:enabled')||row;
  menu.setAttribute('aria-label','Outils de '+name);
  for(const head of heads)menu.append(el('div','cx-head',head));
  menu.lastChild?.append(...(notes instanceof Function?notes():notes).filter(Boolean).map(note=>el('small','cx-sub',note)));
  // Le bouton Intervenir montre toute la liste, en colonnes. Ouvrir un onglet y passe après agir.
  const tabs='Ouvrir un onglet',gestures=whole?window.wxGestes.of(on,target).map(g=>g.group?g:{...g,group:tabs}):window.wxGestes.menu(on,target);
  if(whole)gestures.sort((a,b)=>(a.group===tabs)-(b.group===tabs));
  let group='',list=menu;
  for(const g of gestures){
   if(g.group!==group){
    const title=el('div','cx-group',group=g.group);
    if(whole){list=el('div','cx-block');list.setAttribute('role','group');list.setAttribute('aria-label',group);menu.append(list)}
    list.append(title)
   }
   const b=btn(g.title,g.icon,()=>{
    // La ligne reprend la main : après une copie ou un favori, les flèches repartent d’où l’on était.
    const ok=row.isConnected&&anchor===row;close(true);
    if(ok)g.run(target);else notice('La liste a changé. Sélectionnez de nouveau la ligne.','warn')
   },'link');
   b.dataset[g.recent?'recent':'command']=g.id;b.setAttribute('role','menuitem');
   if(g.reason){b.disabled=true;b.title=b.dataset.why=g.reason}
   list.append(b)
  }
  if(!gestures.length)menu.append(el('p','cx-none','Aucune action'));
  menu.classList.toggle('cx-wide',whole);
  if(whole)positionMenu(box,{clientX:Math.max(8,box.right-menu.offsetWidth),clientY:box.bottom+5},false);
  else positionMenu(box,event,keyboard)
 }
 function positionMenu(box,event,keyboard){
  menu.style.left=menu.style.top='0';menu.hidden=false;menu.scrollTop=0;
  const x=keyboard?box.left+20:event.clientX,y=keyboard?box.top+14:event.clientY;
  menu.style.left=Math.max(8,Math.min(x,innerWidth-menu.offsetWidth-8))+'px';
  menu.style.top=Math.max(8,Math.min(y,innerHeight-menu.offsetHeight-8))+'px';
  (menu.querySelector('button:enabled')||menu).focus({preventScroll:true})
 }
 // Clic droit, touche Menu ou Maj + F10 sur une ligne. Entrée garde son geste habituel.
 const mouse=e=>e.clientX!==0||e.clientY!==0,asks=e=>e.key==='ContextMenu'||e.key==='F10'&&e.shiftKey;
 const reach=(row,css,tab)=>{row.tabIndex=tab;row.classList.add(css);row.setAttribute('aria-haspopup','menu');row.setAttribute('aria-keyshortcuts','Shift+F10')};
 // Une ligne sans bouton se rejoint aussi au clavier. Une tabulation entre dans la liste, puis les flèches.
 function rove(root){
  const lists=new Map();
  for(const row of root.querySelectorAll('[data-object]:not([tabindex],button,summary)')){
   if(row.querySelector('button,a,input'))continue;
   lists.set(row.parentNode,[...lists.get(row.parentNode)||[],row])
  }
  for(const [list,rows] of lists){
   rows.forEach((row,i)=>reach(row,'cx-item',i?-1:0));
   list.onkeydown=e=>{
    const i=rows.indexOf(e.target),to=rows[{ArrowDown:i+1,ArrowUp:i-1,Home:0,End:rows.length-1}[e.key]];
    if(i<0||!to||e.ctrlKey||e.altKey||e.metaKey||e.shiftKey)return;
    e.preventDefault();for(const row of rows)row.tabIndex=row===to?0:-1;
    to.focus()
   }
  }
 }
 function attach(row,on,target,{open,...title}){
  reach(row,on==='host'?'cx-host':'cx-item',0);
  row.addEventListener('contextmenu',e=>popup(row,on,target,title,e,!mouse(e)));
  row.addEventListener('keydown',e=>{
   if(asks(e))popup(row,on,target,title,e,true);
   // Un tableau commun ouvre aussi la ligne sur Entrée : l’appui ne sert qu’une fois.
   else if(open&&e.key==='Enter'&&e.target===row&&!locked()){e.preventDefault();open()}
  })
 }
 // Une vue redessinée à chaque réponse garde une seule écoute sur son conteneur. `find` rend la
 // ligne touchée et sa cible, ou rien.
 function delegate(root,find){
  const ask=(e,keyboard)=>{
   if(e.defaultPrevented||e.target.closest('input,textarea,select'))return;
   const hit=find(e.target);
   if(hit)popup(hit.row,hit.on,hit.target,hit,e,keyboard)
  };
  root.addEventListener('contextmenu',e=>ask(e,!mouse(e)));
  root.addEventListener('keydown',e=>{if(asks(e))ask(e,true)})
 }
 const called=host=>{const name=txt(host.name)||txt(host.fqdn);return {name,heads:[txt(host.fqdn)||name]}};
 // Ce que dit le relevé de ce poste, pour ne pas se tromper de ligne. Un compte masqué ne reparaît pas ici.
 const about=host=>[[txt(host.businessSite??host.site)&&'Site '+txt(host.businessSite??host.site),txt(host.siteName)].filter(Boolean).join(' · '),
  (window.wxChamps.reach(host.reachable)||'Connexion inconnue')+(txt(host.contact)?' · contact '+window.wxFormat.date(host.contact):''),window.wxPostes?.masked?.()?'':txt(host.user)];
 window.wxActions={
  attach,delegate,rove,called,menu:(anchor,on,target,name)=>popup(anchor,on,target,{name},null,false,true),
  bind:(row,host)=>attach(row,'host',host,{...called(host),notes:()=>about(host),open:()=>wxSource.open(host)}),
  // Le menu du clic droit, ouvert par un bouton qui nomme son poste.
  hostMenu:(from,host)=>popup(from,'host',host,{...called(host),notes:()=>about(host)},new Event('click'),true),
  packageMenu(row,host,event,keyboard,name){
   const {name:owner,heads}=called(host);
   popup(row,'installed',{host,package:name},{name:owner,heads:[...heads,name]},event,keyboard)
  }
 };

 // Gestes d’un poste. Chacun ouvre un écran existant avec la cible déjà choisie.
 const visit=target=>host=>{if(wxSource.selectTarget(host))show(target)};
 const read=host=>!!host.uuid,chosen=()=>window.wxPostes?.selected()||[];
 // Le clic droit range chaque geste sous « Lecture », sauf ceux-ci. Un lot garde son propre titre.
 const EFFECT={panels:'edit',repair:'edit',Ou:'edit',Renommer:'edit',Reboot:'danger'};
 // L’onglet voulu de la fiche. Sans la vue du poste, le suivi garde sa fenêtre.
 const sheet=name=>host=>window.wxFiche.open(host,name);
 const follow=host=>window.wxFeatures?.can('Accueil')===false?window.wxTracking.open([host]):window.wxFiche.open(host,'File et journaux');
 // Ces outils écrivent ou lisent à distance. Sur la machine du technicien, ils disent pourquoi non.
 const remote=host=>window.wxSource.isLocal()&&(window.wxSource.findHost()[0]===host||!window.wxSource.current()?.hosts.includes(host))?'Cette commande est réservée à un poste distant.':'';
 const single=host=>remote(host)||(window.wxSource.hostIndex(host)<0?'Sélectionnez une seule fiche WAPT avec un UUID unique.':'');
 for(const [on,group,gestures] of [
  ['host','',[
   ['host','Vue du poste','monitor',visit('Accueil'),{feature:'Accueil',words:['fiche','poste']}],
   ['inventory','Inventaire WAPT','scan',visit('Inventaire'),{feature:'Inventaire',words:['inventaire']}],
   ['equipment','Matériel et WMI · WAPT','inventory',host=>{if(!wxSource.selectTarget(host))return;show('Inventaire');window.wxInventory.wait();$('hostEquipment').click()},{feature:['hardware','Inventaire'],shown:read,words:['matériel']}],
   ['software','Logiciels installés','list',sheet('Logiciels'),{feature:['software','Accueil'],shown:read,words:['logiciels']}],
   ['packages','Paquets WAPT','box',sheet('Paquets'),{feature:['packages','Accueil'],shown:read,words:['paquets']}],
   ['tracking','File et journaux WAPT','logs',follow,{feature:'tracking',shown:read,words:['file','suivi']}],
   ['updates','Windows Update','windows',sheet('Windows Update'),{feature:['updates','Accueil'],shown:read,words:['mises à jour']}]]],
  ['host','Outils du poste',[
   ['panels','Agir sur le poste…','tools',host=>window.wxPanneau.deck(host),{feature:'Toolbox',shown:()=>window.wxPanneau.any(),words:['agir','contrôler']}],
   ['repair','Débloquer…','settings',host=>window.wxRepair.open(host),{feature:'repair',shown:read,words:['débloquer']}],
   ['Ping','Ping continu','wave',visit('Ping'),{feature:'Ping',words:['ping','pinguer']}],
   ['Service','État du service','settings',visit('Service'),{feature:'Service',words:['service']}],
   ['Cache','Cache des paquets','box',visit('Cache'),{feature:'Cache',words:['cache']}],
   ['Journaux','Journaux','logs',visit('Journaux'),{feature:'Journaux',words:['journaux']}],
   ['Partage','Disque système','folder',visit('Partage'),{feature:'Partage',words:['disque']}]]],
  ['host','Annuaire et assistance',[
   ['directory','Fiche Active Directory','tree',sheet('Annuaire'),{feature:['Annuaire','Accueil'],words:['annuaire'],reason:remote}],
   ['Ou','Rangement OU','tree',visit('Ou'),{feature:'Ou',words:['ranger'],reason:remote}],
   ['Renommer','Renommage','edit',visit('Renommer'),{feature:'Renommer',words:['renommer'],reason:remote}],
   ['prepare','Préparer renommage et rangement…','list',host=>studioView.link('prepareOne',host),{feature:'Interventions',menu:false,words:['préparer'],reason:single}],
   ['Laps','Windows LAPS','key',visit('Laps'),{feature:'Laps',words:['laps'],reason:remote}],
   ['Reboot','Redémarrage et suivi','power',visit('Reboot'),{feature:'Reboot',words:['redémarrer']}],
   ['print','Imprimer la fiche…','print',host=>window.wxImpression.host(host),{feature:'print',words:['imprimer']}],
   ['copy','Copier le nom complet','copy',host=>send('Copy',{text:txt(host.fqdn)||txt(host.name)})],
   ['ip','Copier les adresses IP','network',host=>send('Copy',{text:txt(host.ip)}),{shown:host=>!!txt(host.ip),reason:()=>window.wxPostes?.masked?.()?'Les adresses sont masquées. Affichez-les dans Postes pour les copier.':''}]]],
  ['host','Suivi',[
   ['ticket','Note pour ticket…','paste',host=>window.wxTicket.open(host),{feature:'ticket',shown:read,words:['ticket','note']}]]],
  ['host',()=>'Sélection · '+chosen().length.toLocaleString('fr-FR')+' postes',[
   ['fleet','Préparer le bilan Windows','fleet',()=>wxSource.prepare(chosen().map(h=>h.name||h.fqdn)),{feature:'windows',shown:host=>chosen().length>1&&chosen().includes(host)}]]],
  ['installed','Paquet WAPT',[
   ['tracking','File et journal du paquet','logs',target=>window.wxTracking.open([{...target.host,package:target.package}]),{feature:'tracking'}],
   ['repair','Débloquer ce paquet…','box',target=>window.wxRepair.open(target.host,target.package),{feature:'repair'}],
   ['copyPackage','Copier le nom du paquet','copy',target=>send('Copy',{text:target.package})]]]
 ])for(const [id,title,icon,run,more] of gestures)window.wxGestes.add(on,id,{title,icon,group,run,effect:EFFECT[id]||(group instanceof Function?'':'read'),...more});
 menu.onkeydown=e=>{
  if(e.key==='Escape'){e.preventDefault();close(true);return}
  if(e.key==='Tab'){close(true);return}
  const actions=[...menu.querySelectorAll('button:enabled')],i=actions.indexOf(document.activeElement);
  if(!actions.length)return;
  const at={ArrowDown:(i+1)%actions.length,ArrowUp:(i+actions.length-1)%actions.length,Home:0,End:actions.length-1}[e.key];
  if(typeof at==='number'){e.preventDefault();actions[at].focus()}
 };
 document.addEventListener('pointerdown',e=>{if(!menu.contains(e.target))close()},true);
 document.addEventListener('wheel',e=>{if(e.target!==menu&&!menu.contains(e.target))close()},true);
 for(const event of ['resize','blur','wxClear','wxData','wxLogout'])window.addEventListener(event,()=>close());

 // Les deux boutons partagent la même vue. Pas de WQL transmis par la WebView.
 const search=el('input');search.type='search';search.placeholder='Mémoire, processeur, disque, BIOS…';search.setAttribute('aria-label','Filtrer les données matérielles');
 const source=el('select');source.setAttribute('aria-label','Origine de l’inventaire');
 const results=node('eq-data'),info=el('small'),more=btn('Afficher la suite','down',()=>{limit+=60;draw(false)},'link');
 const copy=btn('Copier la vue','copy',()=>window.wxInventory.share('Copier les données matérielles',visible.map(g=>[g.section+' · '+g.title+' · '+(g.date||'Date absente'),...g.rows.map(r=>r.label+' · '+r.value)].join('\r\n')).join('\r\n\r\n')));
 const panel=node('card stack eq-results',node('eq-controls',el('h3','','Relevés du serveur'),source,search,copy),info,results,more);
 panel.id='eqResults';panel.hidden=true;
 let records=[],visible=[],limit=60,warning='',label='';
 function draw(resetScroll=true){
  if(resetScroll){limit=60;results.scrollTop=0}
  const terms=norm(search.value).split(/\s+/).filter(Boolean);
  visible=records.filter(g=>(!source.value||source.value===g.section)&&terms.every(t=>g.query.includes(t)));
  results.replaceChildren();more.hidden=visible.length<=limit;copy.disabled=!visible.length;
  info.textContent=label+' · '+visible.length+' / '+records.length+' groupes. '+warning+(records.length?'':' Aucun relevé matériel WMI ou DMI disponible dans WAPT. Vérifiez le dernier inventaire de l’agent.');
  for(const group of visible.slice(0,limit)){
   const d=el('details','eq-item');d.open=true;
   const title=el('summary','',group.title);title.append(wxFormat.sentence(el('span','eq-sub'),group.section,wxFormat.dateNode(group.date)));
   const list=el('dl');
   for(const r of group.rows){
    const value=el('dd');value.append(r.date?wxFormat.dateNode(r.value):r.value);
    list.append(node('eq-field',el('dt','',r.label),value))
   }
   d.append(title,list);results.append(d)
  }
 }
 let at=0;
 function reset(){
  panel.hidden=true;records=[];visible=[];at=0;label=warning=info.textContent=search.value='';source.replaceChildren();results.replaceChildren();panel.remove()
 }
 function load(){
  const found=wxSource.findHost();
  if(found.length!==1||!found[0].uuid){notice('Choisissez une fiche WAPT unique dans Postes.','warn');return}
  const id=found[0].uuid,name=pc();
  wxSource.equipment(id,data=>{
   if(pc()!==name||wxSource.findHost()[0]?.uuid!==id){
    // Livré à une vue masquée, le message porte déjà le nom de la lecture et du poste.
    notice((delivering?.away?'':'Matériel de '+name+' · ')+'La cible ou le relevé a changé pendant la lecture. Résultat écarté.','warn');return
   }
   // Le résultat précédent reste affiché jusqu’à l’arrivée du nouveau.
   reset();at=Date.now();
   label=name+' · lu à '+new Date(at).toLocaleTimeString('fr-FR',{hour:'2-digit',minute:'2-digit'});warning=[data.warning,data.truncated?'Affichage partiel, certaines propriétés ont été écartées.':''].filter(Boolean).join(' ');
   records=(data.groups||[]).map(g=>({...g,query:norm([g.section,g.title,g.date,...g.rows.flatMap(r=>[r.label,r.value])].join(' '))}));
   source.add(new Option('Toutes les sources',''));
   for(const k of new Set(records.map(g=>g.section)))source.add(new Option(k,k));
   search.value='';draw();$('ivTop').after(panel);panel.hidden=false;panel.scrollIntoView({block:'nearest'});
   window.dispatchEvent(new CustomEvent('wxFiche'))
  })
 }
 source.onchange=search.oninput=()=>draw();
 const equip=btn('WMI et DMI · WAPT','scan',load);equip.id='hostEquipment';$('inventoryWapt').after(equip);
 function availability(){
  const hosts=wxSource.findHost();
  equip.hidden=!(hosts.length===1&&!!hosts[0].uuid&&wxSource.current()?.hosts.filter(h=>h.uuid===hosts[0].uuid).length===1)
 }
 // Première valeur connue d’un composant, pour le résumé du matériel. Vide si le relevé n’a pas été lu.
 const find=(kind,...labels)=>labels.map(l=>txt(records.filter(g=>g.title.split(' · ')[0]===kind).flatMap(g=>g.rows).find(r=>r.label===l)?.value)).find(Boolean)||'';
 window.wxEquipment={reset(){reset();availability()},find,read:()=>at};
 availability();
 for(const evt of ['wxClear','wxLogout'])window.addEventListener(evt,reset);
 window.addEventListener('wxAutoRefresh',e=>{
  if(!e.detail.ready||panel.hidden||!$(page)?.contains(panel))return;
  e.preventDefault();e.detail.reason='Le matériel d’un poste est affiché.';e.detail.mark=label+' '+records.length
 });
})();

;(()=>{
 'use strict';
 const text=x=>String(x??'').trim();
 const lower=x=>text(x).toLowerCase();
 const dns=x=>lower(x).replace(/\.$/,'');
 const box=(cls,...nodes)=>{const b=el('div',cls);b.append(...nodes);return b};
 const cmd=(key,label,img,run,cls='outline')=>{
  const b=button(label,img,cls,()=>{if(!locked())run()});b.id='repair'+key;return b
 };
 document.head.append(el('style','',[
 '#wxRepair{width:min(620px,calc(100vw - 24px));max-height:calc(100vh - 24px);overflow:auto;overscroll-behavior:contain;border-radius:22px}',
 '#wxRepair .dialog-content{padding:16px 18px;gap:10px;overflow-wrap:anywhere}#wxRepair .between{gap:10px;flex-wrap:wrap}#wxRepair .title-row{flex:1;min-width:0}#wxRepair h2{font-size:21px;letter-spacing:-.03em}#wxRepair h3{margin:0}#wxRepair p,#wxRepair small{line-height:1.55}',
 '#wxRepair .segment{display:flex;width:100%}#wxRepair .segment button{flex:auto}#wxRepair .actions{gap:7px;flex-wrap:wrap}#wxRepair .rp-metrics{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:7px}#wxRepair .rp-data{grid-template-columns:repeat(3,minmax(0,1fr))}@media(max-width:540px){#wxRepair .rp-data{grid-template-columns:repeat(2,minmax(0,1fr))}#wxRepair .segment{flex-wrap:wrap}}',
 '#wxRepair .rp-tile,#wxRepair .rp-tip{padding:8px 11px;border-radius:13px;background:var(--wx-soft);min-width:0}#wxRepair .rp-tile strong{display:block;font-size:14px;margin-top:3px;user-select:text}#wxRepair .rp-tip{font-size:12px;line-height:1.55;color:var(--wx-accent)}#wxRepair .rp-tip.warn{color:var(--wx-warn)}',
 '#wxRepair .rp-list{overflow:auto;max-height:25vh;border:1px solid var(--line);border-radius:12px;overscroll-behavior:contain;padding:4px;background:var(--wx-raised)}#wxRepair .rp-list label{display:flex;align-items:center;padding:9px;gap:9px;font-size:13px;border-radius:8px;cursor:pointer;overflow-wrap:anywhere}#wxRepair .rp-list label:is(:hover,:has(input:checked)){background:var(--wx-hover);color:var(--wx-accent)}#wxRepair .rp-list input{width:15px;height:15px;flex:none;margin:0;accent-color:var(--wx-accent)}',
 '#pkgRows .rp-pkg:hover,#pkgRows .rp-pkg:focus-visible,#pkgRows .cx-active{background:var(--wx-hover);border-radius:7px}#wxRepair [hidden]{display:none!important}#wxRepair .rp-code{user-select:text;font:600 13px/1.5 Consolas,monospace;white-space:pre-wrap}#wxRepair .rp-head{min-width:0}#wxRepair .rp-head p{user-select:text}#wxRepair .rp-view{gap:9px}#wxRepair .rp-count{font-size:12px;color:var(--secondary)}'
 ].join('\n')));
 const dlg=el('dialog');dlg.id='wxRepair';dlg.setAttribute('aria-labelledby','repairTitle');
 const title=el('h2','','Débloquer');title.id='repairTitle';
 const target=el('p'),close=cmd('Close','Fermer','close',invalidate,'link');
 const queueTab=cmd('Queue','File bloquée','list',()=>tab(false),'');
 const depsTab=cmd('Deps','Dépendances · simulation','box',()=>tab(true),'');
 const metrics=box('rp-metrics rp-data'),service=box('rp-metrics'),review=el('input');review.type='checkbox';review.id='repairVerified';
 const verify=el('label','check');verify.append(review,el('span','','J’ai vérifié qu’aucune installation n’est en cours sur ce poste.'));
 const refresh=cmd('Inventory','Lire le relevé WAPT','rotate',inventory);
 const check=cmd('Service','Contrôler le service','settings',()=>serviceRequest('Service'));
 const restart=cmd('Restart','Redémarrer le service…','rotate',()=>serviceRequest('RestartService'),'soft');
 const queueMessage=box('rp-tip'),depMessage=box('rp-tip'),activity=box('rp-tip');
 for(const n of [queueMessage,depMessage,activity])n.setAttribute('role','status');
 const queue=box('stack rp-view',box('between',el('h3','','Dernier relevé WAPT'),refresh),metrics,activity,
  el('small','','Le serveur fournit les compteurs du dernier relevé, sans le détail des tâches. Une tâche peut commencer après la lecture.'),
  box('between divider',el('h3','','Service Windows'),check),service,verify,queueMessage,
  box('between',cmd('Logs','Voir les journaux','logs',()=>{invalidate();show('Journaux')},'link'),restart));
 const read=cmd('Read','Charger l’exemple','rotate',()=>request('read'));
 const search=el('input');search.type='search';search.id='repairFilter';search.placeholder='Rechercher un paquet…';search.setAttribute('aria-label','Rechercher une dépendance');
 const rows=box('rp-list'),count=el('span','rp-count'),chosen=el('div','rp-code');
 const detach=cmd('Detach','Simuler le retrait','box',()=>request('detach'),'soft');
 const restore=cmd('Restore','Simuler le rétablissement','history',()=>request('restore'),'gradient');
 const deps=box('stack rp-view',box('between',el('h3','','Paquet fictif'),read),
  el('small','','Exercice local avec trois dépendances fictives. Aucun paquet machine réel n’est lu, modifié, signé ni envoyé. Un retrait de dépendance ne désinstalle pas le logiciel.'),
  search,rows,count,depMessage,chosen,box('actions',detach,restore));
 dlg.append(box('dialog-content stack',box('between',box('title-row',box('icon-box',icon('settings')),box('rp-head',title,target)),close),
  box('segment',queueTab,depsTab),queue,deps));
 document.body.append(dlg);
 let ctx=null;
 const profile=()=>window.wxAccess?.identity('remote')||'';
 function unique(){
  const m=wxSource.findHost(),snap=wxSource.current(),h=m[0];
  return m.length===1&&text(h?.uuid)&&text(h.fqdn)&&snap?.hosts?.filter(x=>lower(x.uuid)===lower(h.uuid)||dns(x.fqdn)===dns(h.fqdn)).length===1?h:null
 }
 function valid(c){
  if(!c||ctx!==c||!dlg.open)return false;
  if(c.host!==unique()||c.snap!==wxSource.current()||c.server!==c.snap.server||c.user!==c.snap.user||c.profile!==profile()||c.pc!==pc()||c.rev!==c.snap.revision||c.uuid!==c.host.uuid||c.fqdn!==text(c.host.fqdn)){
   invalidate();notice('La cible ou le profil a changé. Rouvrez l’assistant.','warn');return false
  }
  return true
 }
 function invalidate(){
  clearInterval(ctx?.watch);ctx=null;
  if(dlg.open)dlg.close();
  for(const n of [metrics,service,rows,target,chosen,queueMessage,depMessage,activity,count])n.replaceChildren();
  search.value='';review.checked=false
 }
 dlg.oncancel=e=>{e.preventDefault();if(!locked())invalidate()};
 dlg.onclose=()=>{if(!dlg.open)invalidate()};
 for(const event of ['wxCredentialsChanged','wxData','wxClear','wxLogout'])window.addEventListener(event,invalidate);
 function hint(n,s,warn=false){n.textContent=s;n.classList.toggle('warn',warn)}
 function tab(dep){
  queue.hidden=dep;deps.hidden=!dep;
  queueTab.setAttribute('aria-pressed',String(!dep));depsTab.setAttribute('aria-pressed',String(dep))
 }
 function open(host,packageName=''){
  if(window.wxFeatures?.can('repair')===false)return window.wxFeatures.deny();
  if(locked()||dlg.open)return;
  if(host&&(!wxSource.current()?.hosts.includes(host)||!wxSource.selectTarget(host)))return;
  const h=unique();
  if(!h||host&&h!==host){notice('Choisissez une fiche WAPT unique avec un nom DNS et un UUID.','warn');return}
  invalidate();
  const snap=wxSource.current();
  ctx={host:h,uuid:h.uuid,fqdn:text(h.fqdn),snap,server:snap.server,user:snap.user,rev:snap.revision,pc:pc(),profile:profile(),wanted:text(packageName),terms:[],state:'',term:'',stamp:'',checked:false};
  target.textContent=ctx.fqdn+' · UUID '+ctx.uuid+(ctx.wanted?' · '+ctx.wanted:'');
  hint(activity,'File inconnue. Lisez le relevé WAPT pour identifier les tâches actives ou en attente.',true);
  drawMetrics({});service.replaceChildren(tile('État','À contrôler'),tile('Démarrage','–'));
  hint(queueMessage,wxSource.isLocal()?'Le pilotage du service est réservé à un poste distant.':'Contrôlez le service avant de le redémarrer. Aucune purge de la file.');
  hint(depMessage,'Chargez l’exemple pour comparer les deux révisions avant de simuler le retrait.');
  drawTerms();tab(false);controls();dlg.showModal();dlg.scrollTop=0;refresh.focus({preventScroll:true})
 }
 function tile(name,value){const n=el('strong');n.append(value?.nodeType?value:text(value)||'–');return box('rp-tile',el('small','',name),n)}
 function drawMetrics(data){
  drawQueue(metrics,data,ctx.host)
 }
 const span=n=>Number.isSafeInteger(n)&&n>=0?n<60?n+' s':Math.floor(n/60)+' min':'Inconnu';
 function drawQueue(metrics,data,h){
  const w=data.tree?.wapt||{};
  const number=key=>Number.isSafeInteger(w[key])&&w[key]>=0?w[key]:'Inconnu';
  metrics.replaceChildren(tile('Dernier contact',wxFormat.dateNode(w.last_seen_on||data.contact||h.contact)),tile('Inventaire',wxFormat.dateNode(data.inventory||h.inventory)),tile('État WAPT',wxFormat.stateNode(w.host_status||h.status,'host')),
   tile('Âge du relevé de file',span(data.queue?.ageSeconds)),tile('Erreurs',number('errors_count')),tile('Tâches en cours',number('running_tasks_count')),
   tile('À installer',w.pending_install_complete===true?number('pending_install_count'):'Inconnu'),
   tile('À mettre à jour',number('pending_upgrade_count')),tile('À retirer',number('pending_remove_count')));
  metrics.children[3].title=w.status_updated_on?wxFormat.date(w.status_updated_on):'Heure inconnue'
 }
 function controls(){
  const c=ctx;if(!c)return;
  for(const b of [close,queueTab,depsTab,refresh,check,read,search,rows])b.inert=!!c.pending;
  read.disabled=!Number.isSafeInteger(c.rev)||c.rev<=0;
  if(read.disabled)hint(depMessage,'Actualisez le parc pour obtenir une révision valide.',true);
  review.disabled=!c.quiet||!c.checked||!!c.pending||wxSource.isLocal()||read.disabled;
  restart.disabled=review.disabled||!review.checked;
  detach.hidden=c.state!=='ready';restore.hidden=c.state!=='detached';
  detach.disabled=restore.disabled=!!c.pending||!c.term||!c.stamp;
  const plan=c.previews?.find(p=>p.term===c.term);
  chosen.hidden=!plan;
  if(plan)chosen.textContent=['Terme · '+c.term,'Retrait 1.0-2 · '+plan.detached.join(', '),'Retour 1.0-3 · '+plan.restored.join(', ')].join('\n')
 }
 review.onchange=controls;
 function inventory(){
  const c=ctx;if(!valid(c))return;
  clearInterval(c.watch);c.quiet=false;
  c.pending='inventory';review.checked=false;controls();drawMetrics({});hint(activity,'Lecture du relevé conservé sur le serveur…');
  if(!wxSource.inventory(c.uuid,d=>{
   if(!valid(c)||c.pending!=='inventory')return;
   c.pending='';controls();
   if(d.uuid!==c.uuid){hint(activity,'Fiche différente. Actualisez le parc.',true);return}
   drawMetrics(d);
   const report=d.queue||{},seconds=report.ageSeconds;
   c.quiet=report.state==='quiet'&&Number.isSafeInteger(seconds)&&seconds>=0&&seconds<=300;
   // L’accord vaut deux minutes après la lecture, et jamais au-delà des cinq minutes du relevé WAPT.
   if(c.quiet){
    const at=Date.now();
    c.watch=setInterval(()=>{
     if(ctx!==c)return clearInterval(c.watch);
     const gone=Math.floor((Date.now()-at)/1000),age=metrics.children[3]?.lastElementChild;
     if(age)age.textContent=span(seconds+gone);
     if(!c.quiet||gone<120&&seconds+gone<=300)return;
     clearInterval(c.watch);c.quiet=false;review.checked=false;controls();
     hint(activity,(gone<120?'Relevé WAPT de plus de cinq minutes.':'Relevé lu il y a plus de deux minutes.')+' Relisez la file.',true)
    },1000)
   }
   hint(activity,report.message||'Activité inconnue. Relisez la file.',!c.quiet);
   controls()
  })){c.pending='';controls();hint(activity,'Relevé indisponible.',true)}
 }
 window.addEventListener('wxQuery',e=>{
  const c=ctx,q=e.detail;
  if(c?.pending==='inventory'&&q.op==='inventory'&&q.arg===c.uuid&&['cancel','error'].includes(q.status)){
   c.pending='';controls();hint(activity,q.error||'Lecture interrompue.',true)
  }
 });
 function serviceRequest(action){
  const c=ctx;if(!valid(c)||c.pending||action==='RestartService'&&restart.disabled)return;
  const args={target:c.fqdn};
  if(action==='RestartService'){
   Object.assign(args,{repair:true,verified:review.checked,uuid:c.uuid,revision:c.rev});
   c.quiet=false;clearInterval(c.watch);
  }
  c.pending=action;c.checked=false;review.checked=false;controls();
  hint(queueMessage,action==='Service'?'Lecture du service Windows…':'Après confirmation, nouvelle vérification du service et de la file WAPT…');
  if(!send(action,args,{reply:r=>serviceReply(c,r)})){c.pending='';controls();hint(queueMessage,'Commande indisponible.',true)}
 }
 // La réponse porte le contexte de sa demande. Une fenêtre rouverte entre-temps ne la reçoit pas.
 function serviceReply(c,r){
  if(ctx!==c||c.pending!==r.action||!valid(c))return;
  c.pending='';
  if(r.ok&&r.action==='Service'){
   const d=r.data||{};c.checked=lower(d.state)==='en cours d’exécution';
   service.replaceChildren(tile('État',d.state),tile('Démarrage',d.mode));
   hint(queueMessage,wxSource.isLocal()?'Le redémarrage est réservé aux postes distants.':d.warning||(c.checked?'Redémarrage après confirmation et nouvelle vérification de la file, sans purge.':'Le service doit être en cours d’exécution pour le redémarrer.'),!c.checked)
  }else{
   if(r.action==='RestartService')hint(activity,'Relisez la file et le service avant toute autre intervention.',true);
   service.replaceChildren(tile('État','À contrôler'));
   hint(queueMessage,r.ok?'Demande envoyée. Contrôlez le service puis les prochains relevés WAPT. L’installation reste à vérifier.':
    window.wxMessages.shape(r.error||'Action interrompue. Vérifiez le compte Windows dans Service WAPT.','error').text,!r.ok&&r.decision!=='cancelled')
  }
  controls()
 }
 function drawTerms(){
  const c=ctx,filter=lower(search.value);
  const items=c.terms.filter(t=>lower(t).includes(filter));
  rows.replaceChildren();rows.hidden=search.hidden=count.hidden=c.state!=='ready'||!c.terms.length;
  count.textContent=items.length+' sur '+c.terms.length+' dépendances directes';
  if(c.state==='ready'&&!items.includes(c.term))c.term='';
  for(const term of items){
   const label=el('label'),radio=el('input');radio.type='radio';radio.name='repairTerm';radio.checked=c.term===term;
   radio.onchange=()=>{if(valid(c)&&radio.checked){c.term=term;controls()}};
   label.append(radio,el('span','rp-code',term));rows.append(label)
  }
  controls()
 }
 search.oninput=()=>{if(valid(ctx))drawTerms()};
 function failed(message){
  Object.assign(ctx,{pending:'',term:'',stamp:'',state:'unknown',terms:[]});drawTerms();
  hint(depMessage,(message||'Simulation interrompue.')+' Rechargez l’exemple avant de reprendre.',true);
  notice(depMessage.textContent,'warn')
 }
 function request(op){
  const c=ctx;if(!valid(c)||c.pending||read.disabled)return;
  if(op!=='read'&&(!c.stamp||!c.term||(op==='detach'?c.state!=='ready'||!c.terms.includes(c.term):c.state!=='detached')))return;
  c.pending=op;controls();hint(depMessage,'Simulation locale…');
  if(!send('RepairHost',{op,mode:'simulation',uuid:c.uuid,revision:c.rev,target:c.fqdn,term:op==='read'?'':c.term,stamp:op==='read'?'':c.stamp}))failed('Commande indisponible.')
 }
 function result(response){
  const c=ctx;
  if(!c||!['read','detach','restore'].includes(c.pending)||!valid(c))return;
  const d=response.data||{},op=c.pending;
  const expected={read:'ready',detach:'detached',restore:'restored'}[op];
  if(!response.ok||d.error||d.mode!=='simulation'||d.state!==expected||
   op!=='read'&&d.term!==c.term||d.state!=='restored'&&!text(d.stamp)){
   failed(response.error||d.error||d.message);return
  }
  c.pending='';c.state=d.state;c.stamp=text(d.stamp);search.value='';
  let msg;
  if(d.state==='ready'){
   if(!Array.isArray(d.dependencies)||d.dependencies.some(s=>typeof s!=='string'||!text(s))||
    new Set(d.dependencies.map(lower)).size!==d.dependencies.length||!Array.isArray(d.previews)||
    d.dependencies.some((t,i)=>d.previews[i]?.term!==t||!Array.isArray(d.previews[i].detached)||!Array.isArray(d.previews[i].restored))){
    failed('Exemple absent ou ambigu.');return
   }
   c.previews=d.previews;c.terms=d.dependencies.slice();c.term='';
   msg='Choisissez un terme pour comparer les révisions. Aperçu valable trois minutes.'
  }else if(d.state==='detached'){
   msg='Retrait simulé. Rétablissez le terme exact pour terminer l’exercice.'
  }else{
   msg='Rétablissement simulé. L’ordre et les contraintes ont été vérifiés en mémoire.'
  }
  drawTerms();hint(depMessage,msg,d.state==='detached');notice(msg,'ok')
 }
 function bindPackage(row,name){
  const h=unique();if(!h)return;
  row.classList.add('rp-pkg');row.tabIndex=0;row.setAttribute('aria-haspopup','menu');row.title='Clic droit · File, journal ou dépannage';
  const link=button('Journal','logs','link',()=>{if(h===unique())window.wxTracking.open([{...h,package:name}])});
  link.setAttribute('aria-label','Journal du paquet '+name);link.classList.add('wx-package-log');
  row.firstElementChild.append(link);
  const display=(e,key)=>{if(h===unique())window.wxActions.packageMenu(row,h,e,key,text(name))};
  row.addEventListener('contextmenu',e=>display(e,!e.clientX&&!e.clientY));
  row.addEventListener('keydown',e=>{if(e.key==='ContextMenu'||e.key==='F10'&&e.shiftKey)display(e,true)})
 }
 window.wxRepair={open,invalidate,result,bindPackage,drawQueue};
 for(const [id,anchor] of [['Service',document.querySelector('[data-job="RestartService"]')],['Cache',document.querySelector('[data-job="OpenCache"]')],['Logs',$('openLogs')]]){
  const link=cmd('From'+id,'Débloquer…','settings',()=>open(),'link');
  link.dataset.pc='';anchor?.after(link)
 }
})();
