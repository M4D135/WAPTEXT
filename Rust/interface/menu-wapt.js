;(()=>{
 'use strict';
 // Menu de la console WAPT. Rust lit les deux menus et les sauvegardes ; la page les montre avant toute écriture.
 const {plural}=window.wxFormat,commands=n=>plural(n,'commande');
 let last=null;
 const box=()=>$('menuCompared'),copies=()=>$('menuCopies');
 const line=(name,value)=>{const p=el('p','',name+' · ');p.append(el('strong','',value));return p};
 const what=r=>[r.program,r.arguments].filter(Boolean).join(' ');
 // Date du nom de fichier : 20261231-142530. Une date illisible reste absente.
 function stamp(raw){
  const m=/^(\d{4})(\d\d)(\d\d)-(\d\d)(\d\d)(\d\d)/.exec(raw||'');
  return m?m[3]+'/'+m[2]+'/'+m[1]+' '+m[4]+':'+m[5]+':'+m[6]:'–'
 }
 function failed(n,error){n.replaceChildren(el('div','note warning',error||'Menu illisible.'));notice(error||'Menu illisible.','error')}
 function show(d){
  const n=box(),facts=el('div','stack mw-facts');n.replaceChildren(facts);
  facts.append(line('Fichier comparé',d.ini),
   line('Menu actuel',d.unreadable?'non analysé':d.current?commands(d.current):'aucune commande'),line('Menu proposé',commands(d.proposed)));
  if(d.unreadable)n.append(el('div','note warning','Le menu actuel est non analysé. '+d.unreadable+' Ses commandes ne peuvent pas être listées. Le remplacement écrit le menu entier et garde l’ancien dans la sauvegarde.'));
  else{
   const rows=[...d.added.map(r=>['Ajoutée',r]),...d.removed.map(r=>['Retirée',r]),...d.changed.map(c=>['Modifiée',c.after,c.before]),...d.same.map(r=>['Identique',r])]
    .map(([state,r,old])=>({state,name:old&&old.name!==r.name?old.name+' → '+r.name:r.name,now:old?what(old):state==='Ajoutée'?'–':what(r),next:state==='Retirée'?'–':what(r)}));
   const count=[[d.added.length,'ajoutée'],[d.removed.length,'retirée'],[d.changed.length,'modifiée'],[d.same.length,'identique']].filter(([k])=>k).map(([k,w])=>k+' '+w+(k>1?'s':''));
   n.append(line('Commandes',d.added.length+d.removed.length+d.changed.length?count.join(' · '):'les deux menus sont identiques'));
   if(d.unread)n.append(el('div','note warning','Non analysé : '+(d.unread>1?commands(d.unread)+' du menu actuel portent':'une commande du menu actuel porte')+' un réglage que WAPTEXT ne lit pas. Le remplacement le retire. La sauvegarde le garde.'));
   n.append(window.wxTableau.list({label:'Comparaison des deux menus',rows,columns:[{key:'state',title:'Effet',value:r=>r.state,pinned:true},{key:'name',title:'Commande',value:r=>r.name},{key:'now',title:'Aujourd’hui',value:r=>r.now},{key:'next',title:'Après',value:r=>r.next}]}).root)
  }
  n.append(line('Sauvegarde créée avant l’écriture',d.target));
 }
 function saved(d){
  const n=copies(),rows=d.copies.rows;
  if(!rows.length){n.replaceChildren(window.wxVide({title:'Aucune sauvegarde du menu',text:'WAPTEXT en crée une avant chaque modification du menu de ce profil.'}));return}
  n.replaceChildren(window.wxTableau.list({label:'Sauvegardes du menu WAPT',rows,columns:[
   {key:'date',title:'Date',value:r=>r.date,text:r=>stamp(r.date),pinned:true},
   {key:'size',title:'Taille',value:r=>r.size??null,text:r=>Number.isFinite(r.size)?window.wxFormat.bytes(r.size):'–'},
   {key:'commands',title:'Commandes',value:r=>r.commands??null,text:r=>r.commands??'non analysé'},
   {key:'state',title:'Vérification',value:r=>r.usable?'Lisible et restaurable':r.reason||'Non vérifiée'},
   {key:'name',title:'Fichier',value:r=>r.name}]}).root);
  if(d.copies.total>rows.length)n.append(el('small','','Les '+rows.length+' plus récentes sur '+d.copies.total+' sont vérifiées.'))
 }
 function read(done,where){
  return send('PreviewMenu',{},{direct:true,prompt:'Lecture du menu WAPT…',reply(r){
   if(!r.ok){last=null;box().replaceChildren();copies().replaceChildren();return failed(where(),r.error)}
   last=r.data;show(last);saved(last);notice('Menu et sauvegardes lus. Rien n’a été écrit.','ok');done?.()
  }})
 }
 function replace(){
  if(!last)return read(()=>notice('Vérifiez la comparaison, puis cliquez de nouveau sur « Remplacer le menu ».','warn'),box);
  const d=last,lost=d.unreadable?'Le menu actuel, non analysé, sera remplacé en entier.':
   d.removed.length?(d.removed.length>1?d.removed.length+' commandes seront retirées : ':'Une commande sera retirée : ')+d.removed.slice(0,6).map(r=>r.name).join(', ')+(d.removed.length>6?'…':'')+'.':'Aucune commande ne sera retirée.';
  confirmBox('Remplacer tout le menu ?',lost+'\n\nLe menu proposé contient '+commands(d.proposed)+'. Une sauvegarde du menu actuel est créée d’abord. Vérifiez que la console WAPT est fermée.','Remplacer le menu',()=>{
   // Un menu écrit ou refusé ne correspond plus à cette comparaison.
   last=null;box().replaceChildren();copies().replaceChildren();send('ApplyMenu',{revision:d.revision})
  })
 }
 window.addEventListener('wxPage',e=>{if(e.detail!=='Menu'){last=null;box().replaceChildren();copies().replaceChildren()}});
 window.wxMenuWapt={compare:()=>read(null,box),check:()=>read(null,copies),replace};
 document.head.append(el('style','','#Menu .mw-facts{gap:2px}#Menu .mw-facts strong,#menuCompared>p strong{overflow-wrap:anywhere;font-weight:600}#Menu .tw{--tw-height:min(46vh,420px)}'))
})();
