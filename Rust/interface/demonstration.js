;(()=>{
 'use strict';
 // La commande quitte le contrôleur normal. Seule l’initialisation d’une
 // nouvelle fenêtre, avec son propre pont Rust, propose les exercices.
 let started=false,active=false,options,table,editor;
 const settings=el('section','card between'),about=el('div','fill');
 settings.id='wxDemoStart';
 about.append(el('h2','','Démonstration sans serveur'),el('p','','Essayez Postes, Lots et Annuaire sur 2 844 postes fictifs. La session en cours se ferme. Les exercices s’effacent à la sortie.'));
 const launch=button('Ouvrir la démonstration','play','outline',()=>{
  if(locked())return;
  if(!wxFeatures.allow('Demonstration',{}))return;
  if(displayState.pending()||reads.size)return notice('Attendez la fin des lectures et des enregistrements.','warn');
  confirmBox('Fermer la session et démarrer la démonstration ?',
   'Enregistrez d’abord votre travail. La sélection, les aperçus et les modifications non enregistrées de cette fenêtre seront perdus. Relancez WAPTEXT pour travailler à nouveau.',
   'Fermer et essayer',()=>send('Demonstration',{approved:true}),false)
 });
 launch.id='wxDemoOpen';settings.append(about,launch);$('Reglages').prepend(settings);
 function refuse(action,params){
  if(!active)return false;
  if(action==='QuitterExercice')return false;
  if(action==='Waves'&&options.vagues||action==='RelireExercice')return false;
  if(action==='Exercice'&&(params.op==='telephone'&&options.telephone||params.op==='miseAJour'&&options.miseAJour))return false;
  notice('Commande indisponible en démonstration. Rien n’a été envoyé.','warn');return true
 }
 function prepare(params){
  send('Exercice',{...params,revision:wxSource.current().revision},{direct:true,reply:r=>{
   if(!r.ok)return notice(r.error,'warn');
   // Une relecture de cette même session vérifie l’effet. Aucun renvoi.
   if(!wxSource.hosts(data=>{
    if(data.revision!==r.data.revision)return notice('Le relevé fictif a changé. Relisez-le.','warn');
    notice(r.data.message,'ok')
   },true))notice('Relisez le parc fictif pour vérifier le résultat.','warn')
  }})
 }
 function edit(row){
  const field=el('label','field'),input=el('input');
  input.id='wxDemoPhone';input.inputMode='numeric';input.maxLength=4;input.value=row.extension;
  input.autocomplete='off';input.required=true;
  field.append(el('span','','Téléphone interne · '+row.user),input);
  const review=button('Vérifier la modification','ok','soft',()=>{
   if(!/^\d{4}$/.test(input.value))return notice('Utilisez quatre chiffres fictifs.','warn');
   prepare({op:'telephone',compte:row.user,extension:input.value})
  });
  review.id='wxDemoReview';review.dataset.write='';
  editor.replaceChildren(field,review,button('Annuler','','link',()=>{editor.hidden=true;editor.replaceChildren()}));
  editor.hidden=false;input.focus();input.select()
 }
 function directory(){
  const data=wxSource.current();if(!data)return;
  if(!table){
   const card=el('div','card stack'),cols=[
    {key:'user',title:'Compte',pinned:true,value:r=>r.user},
    {key:'name',title:'Poste',value:r=>r.name},
    {key:'ou',title:'Unité',value:r=>r.ou},
    {key:'extension',title:'Téléphone',value:r=>r.extension}
   ];
   if(options.telephone)cols.push({key:'edit',title:'Correction',act:true,value:()=>'',cell(r,td){
    const b=button('Modifier','','link',()=>edit(r));b.dataset.write='';
    b.setAttribute('aria-label','Modifier le téléphone de '+r.user);td.append(b)
   }});
   editor=el('div','actions');editor.hidden=true;
   table=wxTableau.list({label:'Comptes fictifs',rows:data.hosts,columns:cols,search:'Rechercher un compte, un poste ou une unité'});
   card.append(el('h2','','Annuaire fictif'),el('p','',options.telephone?
    'Recherchez un compte puis modifiez son numéro interne à quatre chiffres. N’utilisez aucune donnée réelle.':
    'Recherchez un compte, un poste ou une unité. La modification de fiche est désactivée.'),editor,table.root);
   $('Annuaire').append(card)
  }else table.grid.setData(data.hosts,{keep:true})
 }
 function lots(){
  const card=el('section','card stack'),bar=el('div','actions');
  const choose=button('Voir les postes à mettre à jour','monitor','outline',()=>{
   const {hosts,eligibility}=wxSource.current();
   const subset=hosts.filter((r,i)=>r.status==='TO-UPGRADE'&&eligibility[i]==='ready');
   if(!subset.length)return notice('Tous les postes joignables sont à jour.');
   wxPostes.focus(subset,'À mettre à jour · joignables')
  });
  const review=button('Simuler la mise à jour','play','soft',()=>{
   const {indices}=wxPostes.batchInfo();
   if(!indices.length||indices.length>50)return notice('Cochez entre 1 et 50 postes, tous visibles.','warn');
   prepare({op:'miseAJour',indices})
  });
  review.id='wxDemoUpgrade';review.dataset.write='';
  bar.append(choose,review);
  card.append(el('h2','','Mise à jour fictive'),el('p','','Choisissez de 1 à 50 postes joignables à mettre à jour, puis revenez dans Lot. Vous pourrez contrôler chaque nom et annuler.'),bar);
  $('Lots').prepend(card)
 }
 function start(data){
  if(started)return;
  started=true;if(!data.exercice)return;
  active=true;options=data.exercice;
  const keep=new Set(['Postes','Annuaire','Lots','hints','recent','speak','demonstration']);
  if(options.vagues)keep.add('waves');
  if(options.telephone)keep.add('directoryEdit');
  data.style={...data.style,disabled:wxFeatures.list().map(f=>f.key).filter(key=>!keep.has(key))};
  document.body.classList.add('wx-exercice');
  const head=el('div','between'),exit=button('Quitter la démonstration','close','outline',()=>{
   if(locked())return;
   confirmBox('Quitter et effacer les exercices ?','WAPTEXT va se fermer. Relancez-le pour ouvrir une session de travail.',
    'Effacer et quitter',()=>send('QuitterExercice'),false)
  });
  head.id='wxDemoBanner';exit.id='wxDemoExit';
  head.setAttribute('role','note');head.append(el('strong','','Données fictives, rien ne part'),exit);
  document.querySelector('body>header').prepend(head);
  $('apiOpen').disabled=true;
  if(options.miseAJour)lots();
  const help=el('details','card'),list=el('ol');
  help.append(el('summary','','Exercices guidés'),list);
  const steps=['Dans Postes, filtrez la colonne Site et triez les postes par nom.',
   'Cochez deux postes visibles puis ouvrez Lot pour vérifier la sélection.',
   options.vagues&&'Choisissez « Préparer les vagues » puis vérifiez les exclusions.',
   options.miseAJour&&'Dans Lot, choisissez « Voir les postes à mettre à jour », cochez un poste, puis revenez dans Lot et simulez la mise à jour.',
   'Dans Annuaire, recherchez le compte demo-0001 et vérifiez son poste.',
   options.telephone&&'Ouvrez « Modifier », changez les quatre chiffres, contrôlez l’aperçu puis annulez. Recommencez en confirmant et vérifiez le numéro relu.'];
  for(const text of steps.filter(Boolean))list.append(el('li','',text));
  $('Postes').prepend(help);
  window.addEventListener('wxPage',e=>{if(e.detail==='Annuaire')directory()});
  window.addEventListener('wxData',()=>{
   if(editor){editor.hidden=true;editor.replaceChildren()}
   if(page==='Annuaire')directory()
  })
 }
 window.wxDemonstration=Object.freeze({start,refuse,get active(){return active}});
 document.head.append(el('style','',`
 #wxDemoStart{margin-bottom:14px}
 .wx-exercice>header{height:auto;min-height:56px;background:#173f55;color:white}
 .wx-exercice>header>:not(#wxDemoBanner):not(#openLots),.wx-exercice #nav [data-go=Reglages],.wx-exercice #wxReadOnlyBar button{display:none!important}
 #wxDemoBanner{flex:1;gap:8px;min-width:0}#wxDemoBanner strong{color:white;line-height:1.2}
 #wxDemoExit{min-height:30px;font-size:12px;padding:5px 10px}
 .wx-exercice #Annuaire .actions{align-items:flex-end}
 .wx-exercice #Postes>details{margin-bottom:10px;padding-block:9px}
 .wx-exercice #Postes>details summary{cursor:pointer;font-weight:650}
 .wx-exercice #Postes>details li{margin-top:5px}
 .wx-exercice #confirmDialog h2:before{content:'Démonstration · '}
 @media(max-width:600px){#wxDemoBanner strong{font-size:12px}#wxDemoBanner{gap:4px}#wxDemoExit{padding:4px}}
 `))
})();
