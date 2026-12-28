;(()=>{
 'use strict';
 const txt=v=>String(v??'').trim();
 const norm=v=>txt(v).normalize('NFD').replace(/\p{M}/gu,'').toLowerCase();
 const node=(cls,...children)=>{const n=el('div',cls);n.append(...children);return n};
 const btn=(title,icon,fn,cls='outline')=>button(title,icon,cls,()=>{if(!locked())fn()});
 const theme=el('style','',[
 '#wxMenu{position:fixed;z-index:21000;min-width:0;width:min(298px,calc(100vw - 16px));max-height:calc(100vh - 16px);overflow:auto;overscroll-behavior:contain;border-radius:15px;background:var(--wx-raised,var(--surface,#fff));color:var(--ink);border:1px solid var(--line);box-shadow:0 12px 45px #0f24463b,0 1px 5px #142b5621;padding:6px}',
 '#wxMenu button{border:0;box-shadow:none;padding:7px 10px;width:100%;text-align:left;justify-content:start;min-height:31px;background:none;color:var(--ink);font-size:12.5px;font-weight:500;gap:11px;border-radius:7px}#wxMenu button svg{color:var(--wx-accent,var(--blue));width:16px;height:16px}',
 '#wxMenu button:is(:hover,:focus-visible){background:var(--wx-hover,#eef4ff);color:var(--wx-accent,var(--blue))}#wxMenu .cx-head{padding:9px 10px;background:var(--wx-soft,#f1f5fe);border-radius:10px;font-size:13px;font-weight:700;overflow-wrap:anywhere;margin-bottom:4px}#wxMenu .cx-group{font-size:10px;color:var(--secondary);text-transform:uppercase;letter-spacing:.06em;font-weight:700;padding:8px 10px 4px;margin-top:3px;border-top:1px solid var(--line)}',
 'body tr.cx-active>td{background:var(--wx-hover,#ecf3ff)!important}tr.cx-host:focus-visible{outline:2px solid var(--wx-accent,#2767ed);outline-offset:-2px}',
 '.eq-data{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(345px,100%),1fr));gap:10px;align-items:start;max-height:55vh;overflow:auto;overscroll-behavior:contain;padding:2px 4px 2px 0}.eq-item{background:var(--wx-soft,#f3f7fd);border:1px solid var(--line);border-radius:12px;padding:12px;min-width:0}.eq-item summary{font-weight:650;font-size:13px;overflow-wrap:anywhere;cursor:pointer;color:var(--ink)}',
 '.eq-item dl{margin:8px 0 0}.eq-field{display:grid;grid-template-columns:minmax(0,40%) minmax(0,1fr);gap:10px;padding:7px 0;border-top:1px solid var(--line);font-size:12px}.eq-field dt,.eq-field dd{margin:0;overflow-wrap:anywhere;font-size:12px;line-height:1.45;text-transform:none;letter-spacing:normal}.eq-field dt{color:var(--secondary);font-weight:500}.eq-field dd{font-weight:600;user-select:text;white-space:pre-wrap}',
 '.eq-controls{display:flex;flex-wrap:wrap;gap:8px;align-items:center}.eq-controls select{width:auto;max-width:100%}.eq-controls input{min-width:min(175px,100%);flex:1}.eq-controls h3{margin:0 8px 0 0}.eq-results small{font-size:11.5px;line-height:1.55}.eq-results{min-width:0}.eq-sub{display:block;color:var(--secondary);font-size:11px;font-weight:400;margin-top:4px;line-height:1.4;overflow-wrap:anywhere}',
 '#hostCard>.between:first-child{flex-wrap:wrap}#hostCard .actions{flex-wrap:wrap}.eq-tools{display:flex;gap:9px;min-width:0;flex-wrap:wrap;align-items:center}.eq-tools input{width:230px;max-width:100%}#pkgRows>.between{min-width:0}#pkgRows>.between>*{min-width:0;white-space:normal;overflow-wrap:anywhere}',
 '#pkgRows>.between:first-child{z-index:1;background:var(--wx-soft,#f2f6fd);color:var(--secondary)}#pkgRows .eq-sort{font-size:12px;padding:1px 3px;min-height:24px;justify-content:start;color:var(--secondary);text-align:left}#pkgRows .eq-sort:last-child{justify-content:end;text-align:right}'
 ].join('\n'));
 document.head.append(theme);
 const menu=el('div');menu.id='wxMenu';menu.setAttribute('role','menu');menu.hidden=true;document.body.append(menu);
 let anchor=null,previous=null;
 function close(returnFocus=false){
  if(menu.hidden)return;
  menu.hidden=true;menu.replaceChildren();anchor?.classList.remove('cx-active');
  if(returnFocus&&previous?.isConnected)previous.focus({preventScroll:true});anchor=null;previous=null
 }
 function popup(row,host,event,keyboard){
  event.preventDefault();event.stopPropagation();close();
  if(locked()||!row.isConnected||document.querySelector('dialog[open]'))return;
  const name=txt(host.name)||txt(host.fqdn),dns=txt(host.fqdn)||name;
  if(!name)return;
  const box=row.getBoundingClientRect();previous=keyboard?event.target:row;anchor=row;row.classList.add('cx-active');
  menu.setAttribute('aria-label','Outils de '+name);menu.append(el('div','cx-head',dns));
  function add(id,title,img,run){
   const b=btn(title,img,()=>{
    const ok=row.isConnected&&anchor===row;close();
    if(ok)run();else notice('La liste a changé. Sélectionnez de nouveau le poste.','warn')
   },'link');b.dataset.command=id;b.setAttribute('role','menuitem');menu.append(b)
  }
  function visit(target,cmd){
   if(!wxSource.selectTarget(host))return;
   show(target);if(cmd)$(cmd)?.click()
  }
  const group=t=>menu.append(el('div','cx-group',t));
  add('host','Vue du poste','monitor',()=>visit('Accueil'));
  add('inventory','Inventaire WAPT','scan',()=>visit('Inventaire'));
  if(host.uuid){
   add('equipment','Matériel et WMI · WAPT','inventory',()=>visit('Accueil','hostEquipment'));
   add('software','Logiciels installés','list',()=>visit('Accueil','hostSoftware'));
   add('packages','Paquets WAPT','box',()=>visit('Accueil','hostPackages'));
   add('updates','Windows Update','windows',()=>visit('Accueil','hostUpdates'))
  }
  group('Outils du poste');
  for(const [id,title,img] of [['Ping','Ping continu','wave'],['Service','État du service','settings'],['Cache','Cache des paquets','box'],['Journaux','Journaux','logs'],['Partage','Disque système','folder']])add(id,title,img,()=>visit(id));
  group('Annuaire et assistance');
  add('directory','Fiche Active Directory','tree',()=>{if(wxSource.selectTarget(host)){show('Accueil');wxFiche.open()}});
  for(const [id,title,img] of [['Ou','Rangement OU','tree'],['Renommer','Renommage','edit'],['Laps','Windows LAPS','key'],['Reboot','Redémarrage et suivi','power']])add(id,title,img,()=>visit(id));
  add('copy','Copier le nom complet','copy',()=>send('Copy',{text:dns}));
  if(host.ip)add('ip','Copier les adresses IP','network',()=>send('Copy',{text:txt(host.ip)}));
  const selected=window.wxPostes?.selected()||[];
  if(selected.length>1&&selected.includes(host)){
   group('Sélection · '+selected.length.toLocaleString('fr-FR')+' postes');
   const names=selected.map(h=>h.name||h.fqdn);
   add('list','Vers Liste WAPT','list',()=>wxSource.list(names));
   add('fleet','Préparer le bilan Windows','fleet',()=>wxSource.prepare(names))
  }
  menu.style.left=menu.style.top='0';menu.hidden=false;menu.scrollTop=0;
  const x=keyboard?box.left+20:event.clientX,y=keyboard?box.top+14:event.clientY;
  menu.style.left=Math.max(8,Math.min(x,innerWidth-menu.offsetWidth-8))+'px';
  menu.style.top=Math.max(8,Math.min(y,innerHeight-menu.offsetHeight-8))+'px';
  menu.querySelector('button').focus({preventScroll:true})
 }
 window.wxActions={bind(row,host){
  row.tabIndex=0;row.classList.add('cx-host');row.setAttribute('aria-haspopup','menu');row.setAttribute('aria-keyshortcuts','Shift+F10');
  row.addEventListener('contextmenu',e=>popup(row,host,e,e.clientX===0&&e.clientY===0));
  row.addEventListener('keydown',e=>{
   if(e.key==='ContextMenu'||e.key==='F10'&&e.shiftKey)popup(row,host,e,true);
   else if(e.key==='Enter'&&e.target===row&&!locked())wxSource.open(host)
  })
 }};
 menu.onkeydown=e=>{
  if(e.key==='Escape'){e.preventDefault();close(true);return}
  if(e.key==='Tab'){close(true);return}
  const actions=[...menu.querySelectorAll('button')],i=actions.indexOf(document.activeElement);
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
 const copy=btn('Copier la vue','copy',()=>send('Copy',{text:visible.map(g=>[g.section+' · '+g.title+' · '+(g.date||'Date absente'),...g.rows.map(r=>r.label+' · '+r.value)].join('\r\n')).join('\r\n\r\n')}));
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
   const title=el('summary','',group.title);title.append(el('span','eq-sub',[group.section,group.date||'Date non communiquée'].join(' · ')));
   const list=el('dl');
   for(const r of group.rows)list.append(node('eq-field',el('dt','',r.label),el('dd','',r.value)));
   d.append(title,list);results.append(d)
  }
 }
 function reset(){
  panel.hidden=true;records=[];visible=[];label=warning=info.textContent=search.value='';source.replaceChildren();results.replaceChildren();panel.remove()
 }
 function load(view){
  const found=wxSource.findHost();
  if(found.length!==1||!found[0].uuid){notice('Choisissez une fiche WAPT unique dans Postes.','warn');return}
  const id=found[0].uuid,name=pc();reset();
  if(view==='Accueil')$('hostApps').hidden=true;
  wxSource.equipment(id,data=>{
   if(pc()!==name||wxSource.findHost()[0]?.uuid!==id)return;
   label=name;warning=[data.warning,data.truncated?'Affichage partiel, certaines propriétés ont été écartées.':''].filter(Boolean).join(' ');
   records=(data.groups||[]).map(g=>({...g,query:norm([g.section,g.title,g.date,...g.rows.flatMap(r=>[r.label,r.value])].join(' '))}));
   source.add(new Option('Toutes les sources',''));
   for(const k of new Set(records.map(g=>g.section)))source.add(new Option(k,k));
   search.value='';draw();if(view==='Accueil')$('hostCard').after(panel);else $('ivTop').after(panel);panel.hidden=false;panel.scrollIntoView({block:'nearest'});
  })
 }
 source.onchange=search.oninput=()=>draw();
 const equip=btn('WMI et DMI · WAPT','scan',()=>load('Accueil'));equip.id='hostEquipment';equip.dataset.pc='';
 $('hostSoftware').before(equip);
 const detail=btn('WMI et DMI · WAPT','inventory',()=>load('Inventaire'));detail.id='inventoryEquipment';$('inventoryWapt').after(detail);
 function availability(){
  const hosts=wxSource.findHost(),show=hosts.length===1&&!!hosts[0].uuid&&wxSource.current()?.hosts.filter(h=>h.uuid===hosts[0].uuid).length===1;
  detail.hidden=!show;equip.hidden=!show
 }
 window.wxEquipment={reset(){reset();availability()}};
 availability();
 for(const id of ['hostSoftware','hostPackages','hostUpdates'])$(id).addEventListener('click',reset,true);
 for(const evt of ['wxClear','wxLogout'])window.addEventListener(evt,reset);
})();
