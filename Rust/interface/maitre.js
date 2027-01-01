;(()=>{
 'use strict';
 // Fichier maître : comparaison, copies datées, retour en arrière et contenu exact d’un export. Rust lit, compte et garde l’état à écrire.
 const {plural,bytes}=window.wxFormat,can=key=>window.wxFeatures?.can(key)!==false;
 const DASH='–';
 // Nom d’une fonction désactivée. Une clé inconnue de ce programme est seulement comptée.
 function features(keys){
  const names=new Map((window.wxFeatures?.list?.()||[]).map(f=>[f.key,f.label])),known=keys.map(k=>names.get(k)).filter(Boolean),other=keys.length-known.length;
  const shown=known.slice(0,10),more=known.length-shown.length+other;
  return shown.join(', ')+(more?(shown.length?' et ':'')+plural(more,'autre fonction','autres fonctions'):'')
 }
 function row(label,op,key,cls='outline',icon=''){const b=button(label,icon,cls);b.dataset.op=op;if(key)b.dataset.key=key;return b}
 function detail(r){
  if(r.kept)return 'Absente du fichier, inchangée';
  const parts=[...r.names];
  if(r.more)parts.push(plural(r.more,'autre'));
  if(r.off?.length)parts.push('Désactivées : '+features(r.off));
  if(r.on?.length)parts.push('Réactivées : '+features(r.on));
  return parts.join(', ')||(r.added||r.changed||r.removed?'':'Identique')
 }
 function proposal(n,p){
  const card=n.querySelector('.pk-proposal');if(!card)return;
  const total=k=>p.rows.reduce((s,r)=>s+(r[k]||0),0),sum=[['added','ajout'],['changed','modification'],['removed','retrait']].filter(([k])=>total(k)).map(([k,w])=>plural(total(k),w)).join(' · ');
  card.append(el('p','',p.title+' · '+(p.same?'identique aux réglages actuels. Rien à reprendre.':sum||'mêmes contenus, écriture différente')),
   window.wxTableau.list({label:'Comparaison des réglages',rows:p.rows,columns:[
    {key:'title',title:'Rubrique',value:r=>r.title,pinned:true},{key:'now',title:'Actuel',value:r=>r.now},
    {key:'next',title:'Proposé',value:r=>r.kept?null:r.next,text:r=>r.kept?DASH:String(r.next)},
    ...[['added','Ajouts'],['changed','Modifications'],['removed','Retraits']].map(([k,title])=>({key:k,title,value:r=>r.kept?null:r[k],text:r=>r.kept?DASH:String(r[k])})),
    {key:'detail',title:'Détail',value:detail}]}).root,
   el('p','',p.whole?'Le fichier entier revient à cet état. Une rubrique qu’il ne contient pas est retirée.':'Seules les rubriques présentes dans le fichier sont reprises. La lecture seule de ce poste ne change pas.'));
  if(p.locks)card.append(el('div','ws-alert','Cet état active la lecture seule. Vous pourrez la lever dans les réglages.'));
  const bar=el('div','actions');
  if(!p.same&&p.write){
   const go=button(p.whole?'Revenir à cet état':'Reprendre ces réglages','','gradient',()=>confirmBox(p.whole?'Revenir à cet état ?':'Reprendre ces réglages ?',
    p.title+' · '+(sum||'mêmes contenus')+'.\n\nWAPTEXT-Master.json est remplacé. L’état actuel est d’abord gardé dans une copie datée du même dossier.'+(p.reopen?' Le serveur, les codes de sites et la supervision s’appliquent à la prochaine ouverture.':''),
    p.whole?'Revenir à cet état':'Reprendre ces réglages',()=>studioView.play('applyMaster',{},p.id)));
   go.dataset.write='';bar.append(go)
  }else if(!p.same)card.append(el('div','ws-alert','Comparaison seule. Ce poste n’utilise pas de configuration portable : reprenez les lieux ou l’affichage depuis leurs écrans.'));
  bar.append(row(p.same||!p.write?'Fermer':'Annuler','open'));card.append(bar)
 }
 function recap(n,r){
  const card=n.querySelector('.pk-recap');if(!card)return;
  const list=[
   ['Lieux',r.places===null?null:(r.places?plural(r.places,'lieu','lieux')+' · '+(r.coded?r.coded+' avec code':'aucun code inscrit')+' · '+(r.located?r.located+' avec coordonnées':'aucun point')+(r.preprod?' · '+plural(r.preprod,'préproduction'):''):'aucun lieu')+(r.names.length?' · '+r.names.join(', ')+(r.places>r.names.length?'…':''):'')],
   ['Lecture des codes de sites',r.rules?'incluse':null],['Serveur WAPT',r.server?'inclus':null],['Apparence et graphiques',r.display?'incluse':null],
   ['Fonctions désactivées',r.off===null?null:r.off.length?r.off.length+' · '+features(r.off):'aucune'],
   ['Filtres enregistrés',r.filters===null?null:r.filters?plural(r.filters,'filtre'):'aucun'],['Widgets',r.widgets===null?null:r.widgets?plural(r.widgets,'widget'):'aucun'],
   ['Supervision',r.supervision===null?null:plural(r.supervision,'tableau','tableaux')]];
  const facts=el('dl','pk-facts');
  for(const [name,value] of list)facts.append(el('dt','',name),el('dd',value===null?'pk-out':'',value??'non inclus'));
  card.querySelector('h2').after(facts);
  for(const d of card.querySelectorAll('.pk-size'))d.textContent=bytes(parseInt(d.textContent,10))
 }
 function render(n,data){
  if(data.proposal)return proposal(n,data.proposal);
  if(data.recap)return recap(n,data.recap);
  if(!data.compare)return;
  if(can('masterCompare')){
   const card=el('section','card pk-compare'),bar=el('div','actions');bar.append(row('Comparer un fichier…','compareMaster','','outline','list'));
   card.append(el('h2','','Comparer avant d’importer'),el('p','','Choisissez un fichier maître. Chaque rubrique est comparée aux réglages actuels. Rien n’est écrit avant votre accord.'),bar);n.append(card)
  }
  if(!data.copies||!can('masterCopies'))return;
  const card=el('section','card pk-copies'),rows=data.copies.rows;card.tabIndex=-1;
  card.append(el('h2','','Copies du fichier maître'),el('p','','Une copie datée est gardée avant chaque remplacement, dans le dossier de WAPTEXT. Les dix plus utiles restent. Elles ne partent dans aucun export.'));
  const undo=row('Annuler le dernier réglage…','undoMaster');
  if(!data.undo){undo.disabled=true;undo.title=undo.dataset.why='Aucun réglage enregistré depuis l’ouverture de WAPTEXT.'}
  const bar=el('div','actions');bar.append(undo);card.append(bar);
  if(data.copies.error)card.append(el('div','ws-alert',data.copies.error));
  else if(!rows.length)card.append(el('p','','Aucune copie pour l’instant. La première sera prise au prochain réglage enregistré.'));
  else card.append(window.wxTableau.list({label:'Copies du fichier maître',rows,columns:[
   {key:'date',title:'Date',value:r=>r.name,text:r=>r.date,pinned:true},{key:'size',title:'Taille',value:r=>r.size,text:r=>bytes(r.size)},
   {key:'places',title:'Sites',value:r=>r.places,text:r=>r.places??DASH},{key:'widgets',title:'Widgets',value:r=>r.widgets,text:r=>r.widgets??DASH},
   {key:'state',title:'État',value:r=>r.reason||'Lisible'},
   {key:'act',title:'Action',act:true,min:170,value:()=>'',cell(r,td){
    const b=row('Comparer et revenir…','copyMaster',r.name,'link');
    if(r.reason){b.disabled=true;b.title=b.dataset.why='Copie illisible. '+r.reason}
    td.append(b)
   }}]}).root);
  n.append(card)
 }
 window.wxMaitre={render};
 document.head.append(el('style','',`.pk-facts{display:grid;grid-template-columns:max-content 1fr;gap:4px 18px;margin:0 0 10px}.pk-facts :is(dt,dd){margin:0}.pk-facts dt{color:var(--secondary)}.pk-facts .pk-out{color:var(--secondary)}
 .pk-proposal .tw,.pk-copies .tw{--tw-height:min(48vh,440px)}@media(max-width:620px){.pk-facts{grid-template-columns:1fr}}`))
})();
