;(()=>{
 'use strict';
 // Sites et codes : pastilles de la liste, contrôles et dépôt d’un fichier. Rust compte, compare et prépare ; la page montre.
 const can=key=>window.wxFeatures?.can(key)!==false,{plural}=window.wxFormat;
 const LIMIT=1.5*1024*1024,KNOWN=/\.(?:csv|tsv|txt|json)$/i;
 const chips=[
  ['all','Tous',()=>true],['noCode','Sans code',p=>!p.code],['noPoint','Sans coordonnées',p=>!p.point],
  ['linked','Avec rattachements',p=>p.linked],['preprod','Préproduction',p=>p.preprod],['empty','Sans poste',p=>p.posts===0]
 ];
 let chip='all',open='';
 const posts=n=>Number.isFinite(n)?plural(n,'poste'):'postes inconnus, relevé non chargé';
 // Une commande de Rust, avec ses champs. Elle passe par le même chemin que les boutons de l’écran.
 function command(label,op,fields,cls='outline'){
  const f=el('form','lx-act'),b=button(label,'',cls);b.type='submit';b.dataset.op=op;
  for(const [k,v] of Object.entries(fields)){if(k==='key'){b.dataset.key=v;continue}const i=el('input');i.type='hidden';i.name=k;i.value=v;f.append(i)}
  f.append(b);return f
 }
 function filterBar(grid,places){
  const key=r=>Number(r.tr.querySelector('[data-key]')?.dataset.key??-1),all=[...grid.rows],rank=new Map(all.map(r=>[r,key(r)])),bar=el('div','lx-chips'),say=el('small');say.setAttribute('role','status');
  bar.setAttribute('role','group');bar.setAttribute('aria-label','Filtrer les lieux');
  const buttons=chips.map(([key,title,test])=>{
   const list=places.map((p,i)=>test(p)?i:-1).filter(i=>i>=0),unknown=key==='empty'&&places.length>0&&places.every(p=>p.posts===null);
   const b=button(title+(unknown?' · –':' · '+list.length),'','soft',()=>pick(key));b.dataset.chip=key;
   if(unknown){b.disabled=true;b.title=b.dataset.why='Chargez le parc pour connaître les postes de chaque lieu.'}
   else if(!list.length&&key!=='all'){b.disabled=true;b.title=b.dataset.why='Aucun lieu dans ce cas.'}
   return {key,b,keep:new Set(list)}
  });
  function pick(key,quiet=false){
   const now=buttons.find(x=>x.key===key&&!x.b.disabled)||buttons[0];chip=now.key;
   for(const x of buttons)x.b.setAttribute('aria-pressed',String(x===now));
   grid.setView(all.filter(r=>now.keep.has(rank.get(r))));
   if(!quiet)say.textContent=now.keep.size===1?'1 lieu affiché':now.keep.size+' lieux affichés'
  }
  bar.append(...buttons.map(x=>x.b),say);pick(chip,true);return bar
 }
 function linksPanel(rows){
  const box=el('div','stack');
  if(!rows.length){box.append(el('p','','Aucun code n’est rattaché à un autre site, et chaque code du relevé a son lieu.'));return box}
  const wrong=rows.filter(r=>r.state!=='Correct').length;
  box.append(el('p','',wrong?(wrong>1?wrong+' lignes à vérifier':'Une ligne à vérifier')+' sur '+rows.length+'. Rien n’est modifié ici.':'Tous les rattachements sont corrects.'),
   window.wxTableau.list({label:'Contrôle des rattachements',rows,columns:[
    {key:'from',title:'Code source',value:r=>r.from,pinned:true},{key:'to',title:'Destination',value:r=>r.to,text:r=>r.to?[r.to,r.name].filter(Boolean).join(' · '):'–'},
    {key:'posts',title:'Postes',value:r=>r.posts,text:r=>r.posts??'–'},{key:'point',title:'Coordonnées de la destination',value:r=>r.point,text:r=>r.point??'–'},
    {key:'state',title:'Contrôle',value:r=>r.state}]}).root);
  return box
 }
 function twinsPanel(found){
  const box=el('div','stack');
  if(!found.total){box.append(el('p','','Aucun doublon trouvé. Les noms, les alias, les codes et les points ont été comparés.'));return box}
  const name=p=>[p.label,p.town,p.code?'code '+p.code:'sans code',posts(p.posts)].filter(Boolean).join(' · ');
  box.append(el('p','',(found.total>1?found.total+' doublons possibles':'Un doublon possible')+(found.total>found.rows.length?', les '+found.rows.length+' premiers sont affichés':'')+'. Choisissez la fiche à garder. L’aperçu montre le résultat avant la confirmation.'),
   window.wxTableau.list({label:'Doublons possibles',rows:found.rows,columns:[
    {key:'why',title:'Raison',value:r=>r.why,pinned:true},{key:'sure',title:'Certitude',value:r=>r.sure?'Même nom':'À vérifier'},
    {key:'a',title:'Premier lieu',value:r=>name(r.a)},{key:'b',title:'Second lieu',value:r=>name(r.b)},
    {key:'act',title:'Fusionner',act:true,min:270,value:()=>'',cell(r,td){
     for(const [keep,other] of [[r.a,r.b],[r.b,r.a]])td.append(command('Garder « '+keep.label+' »','mergePlaces',{key:keep.key,other:other.key}))
    }}]}).root);
  return box
 }
 function checks(data){
  const box=el('div','lx-checks'),bar=el('div','actions'),panel=el('div');panel.id='lxPanel';
  const kinds=[['links','Contrôler les rattachements',()=>linksPanel(data.controle)],['twins','Rechercher des doublons',()=>twinsPanel(data.doublons)]];
  const draw=()=>{
   panel.replaceChildren();for(const b of bar.children)b.setAttribute('aria-expanded',String(b.dataset.check===open));
   const made=kinds.find(k=>k[0]===open);if(made)panel.append(made[2]())
  };
  for(const [key,title] of kinds){
   const b=button(title,key==='links'?'network':'scan','outline',()=>{open=open===key?'':key;draw()});
   b.dataset.check=key;b.setAttribute('aria-controls',panel.id);bar.append(b)
  }
  box.append(bar,panel);draw();return box
 }
 function dropZone(n){
  const form=n.querySelector('button[data-op=importPlaces]')?.form;if(!form)return;
  const zone=el('div','lx-zone');
  zone.append(icon('download'),el('strong','','Déposez un fichier de lieux ici'),el('small','','CSV, TSV ou JSON. Les colonnes sont proposées, rien n’est importé avant votre accord. Au clavier, « Importer des sites » ouvre le même fichier.'));
  form.after(zone)
 }
 const refuse=text=>notice(text,'error');
 async function take(files){
  if(locked())return notice('Une opération est en cours. Déposez le fichier ensuite.','warn');
  if(files.length!==1)return refuse('Déposez un seul fichier à la fois.');
  const file=files[0];
  if(!KNOWN.test(file.name))return refuse('Format non pris en charge. Déposez un fichier CSV, TSV ou JSON.');
  if(!file.size)return refuse('Ce fichier est vide.');
  if(file.size>LIMIT)return refuse('Fichier trop volumineux. La limite est de 1,5 Mio.');
  let data='';
  try{
   const bytes=new Uint8Array(await file.arrayBuffer());
   for(let i=0;i<bytes.length;i+=0x8000)data+=String.fromCharCode(...bytes.subarray(i,i+0x8000))
  }catch{return refuse('Fichier illisible. Vérifiez qu’il n’est pas ouvert ailleurs.')}
  if(page!=='Lieux'||locked())return notice('Écran changé pendant la lecture. Déposez le fichier de nouveau.','warn');
  studioView.play('dropPlaces',{name:file.name,data:btoa(data)})
 }
 // Un fichier lâché à côté de la zone ne doit jamais remplacer l’écran.
 const carries=e=>[...e.dataTransfer?.types||[]].includes('Files');
 const target=e=>page==='Lieux'&&can('siteImport')&&!document.querySelector('dialog[open]')?e.target.closest?.('#Lieux .lx-zone'):null;
 for(const type of ['dragenter','dragover','drop'])window.addEventListener(type,e=>{
  if(!carries(e))return;
  const zone=target(e);e.preventDefault();
  for(const z of all('.lx-zone.lx-over'))if(z!==zone||type==='drop')z.classList.remove('lx-over');
  if(type!=='drop'){e.dataTransfer.dropEffect=zone?'copy':'none';zone?.classList.add('lx-over');return}
  if(zone)take([...e.dataTransfer.files]);else if(page==='Lieux'&&can('siteImport'))notice('Déposez le fichier dans la zone « Déposez un fichier de lieux ici ».','warn')
 });
 window.addEventListener('dragleave',e=>{if(!e.relatedTarget)for(const z of all('.lx-over'))z.classList.remove('lx-over')});
 function render(n,data,grid){
  dropZone(n);
  if(!grid||!Array.isArray(data.places))return;
  const held=grid.root;
  if(can('placeFilters')&&data.places.length&&grid.rows.length===data.places.length)held.prepend(filterBar(grid,data.places));
  if(can('placeChecks')&&data.places.length)held.closest('.card').prepend(checks(data))
 }
 // Commandes de la configuration trouvées par Ctrl + K : l’onglet s’ouvre, puis le curseur se pose sur la commande.
 const spots=[
  ['Parc','État de WAPTEXT','bilan dossier serveur client fichier maître sites certificats','#wxEtatToggle','appState'],
  ['Reglages','Voir les nouveautés','aide version mise à jour changements','#wxAide button[aria-controls]','news'],
  ['Reglages','Seuils du parc','contact ancien inventaire disque plein agent retard jours','#wxSeuils input','thresholds'],
  ['Reglages','Préréglages de fonctions','lecture seule terrain supervision désactiver activer','#wxFeatures>summary'],
  ['Reglages','Données locales de ce profil','effacer reçus historique notes journal catégorie','#wxKept summary','localData'],
  ['Compte','Qui fait quoi dans les comptes','usage profil dédié blocage','#accessWho .pn-list','accountUses'],
  ['ClientWapt','Dates de fin des certificats','expiration autorité personnel renouvellement','.et-dates button','certDates'],
  ['Lieux','Contrôler les rattachements','orphelins codes sites destination','[data-check=links]','placeChecks'],
  ['Lieux','Rechercher des doublons','fusionner lieux sites double','[data-check=twins]','placeChecks'],
  ['Lieux','Importer des lieux','csv tsv json sites déposer','[data-op=importPlaces]','siteImport'],
  ['Lieux','Exporter les lieux','sites json','[data-op=exportPlaces]','siteExport'],
  ['Lieux','Ajouter un lieu','site code rattachement coordonnées','.lx-new>summary'],
  ['Pack','Comparer un fichier maître','importer configuration json différences','[data-op=compareMaster]','masterCompare'],
  ['Pack','Revenir à un ancien fichier maître','copies restaurer sauvegarde historique annuler','.pk-copies button,.pk-copies','masterCopies'],
  ['Pack','Exporter la configuration','fichier maître zip','[data-op=exportPortable]'],
  ['Entreprise','Règles des codes de sites','position longueur détection nom','[name=siteMode]'],
  ['Menu','Comparer les menus WAPT','remplacer commandes ajoutées retirées','#compareMenu'],
  ['Menu','Vérifier les sauvegardes du menu WAPT','copies restaurer','#checkMenu']
 ].map(([id,title,words,target,feature])=>({page:id,title,words,target,feature,absent:id==='Pack'&&feature==='masterCopies'?'Les copies existent seulement avec une configuration portable.':'« '+title+' » n’est pas disponible dans cet état. Vérifiez l’écran ouvert.'}));
 function reach(spot){
  show(spot.page);let left=100;
  const aim=()=>{
   if(page!==spot.page)return;
   if(left--<0)return notice(spot.absent,'warn');
   const n=locked()?null:$(spot.page).querySelector(spot.target);
   if(!n||n.closest('[inert]'))return setTimeout(aim,50);
   n.scrollIntoView({block:'center'});n.focus({preventScroll:true})
  };
  queueMicrotask(aim)
 }
 window.wxLieux={render,spots:()=>spots.filter(s=>can(s.page)&&(!s.feature||can(s.feature))),reach};
 window.addEventListener('wxLogout',()=>{chip='all';open=''});
 document.head.append(el('style','',`
 .lx-chips{display:flex;flex-wrap:wrap;gap:6px;align-items:center}.lx-chips button{min-height:30px;padding:4px 11px;font-size:12px}
 .lx-chips button[aria-pressed=true]{background:var(--wx-hover);color:var(--wx-accent);box-shadow:inset 0 0 0 1px var(--wx-accent)}
 .lx-checks{display:grid;gap:10px;margin-bottom:12px}.lx-act{display:inline-block;margin:2px 6px 2px 0}.lx-act button{white-space:normal;text-align:left;min-height:28px;padding:4px 9px;font-size:12px}
 .lx-zone{display:flex;flex-wrap:wrap;align-items:center;gap:4px 10px;padding:12px 15px;margin-block:10px;border:1.5px dashed var(--line);border-radius:12px;background:var(--wx-soft)}
 .lx-zone svg{width:20px;height:20px;color:var(--wx-accent)}.lx-zone small{flex:1 1 320px;color:var(--secondary)}.lx-zone.lx-over{border-color:var(--wx-accent);background:var(--wx-hover)}
 .lx-drop{display:grid;gap:12px}.lx-drop .ws-scroll{max-height:42vh;overflow:auto}
 .lx-mini{--land:#f8f6e9;--water:#d9ecf6;--coast:#719ba8;--label:#655f52;display:grid;grid-template-columns:minmax(0,360px) 1fr;gap:2px 18px;align-items:start;margin-block:10px}
 :root[data-theme=dark] .lx-mini{--land:#304556;--water:#132b44;--coast:#65a3b6;--label:#c3d6e0}
 .lx-mini svg{grid-row:1/span 4;width:100%;height:auto;border:1px solid var(--line);border-radius:10px}.lx-mini :is(p,small){margin:0;grid-column:2}.lx-mini:not(:has(svg)){display:block}
 .lx-sea{fill:var(--water)}.lx-point{fill:#d92f45;stroke:#fff;stroke-width:2.5}.lx-halo{fill:none;stroke:#d92f45;stroke-width:2.5}.lx-old{fill:#fff;stroke:#5a6c80;stroke-width:3}.lx-move{stroke:#5a6c80;stroke-width:2;stroke-dasharray:6 5}
 @media(max-width:760px){.lx-mini{grid-template-columns:1fr}.lx-mini :is(p,small){grid-column:1}}
 `))
})();
