;(()=>{
 'use strict';
 // Rôles de WAPT 2.7, en lecture seule. Aucun bouton de cette carte ne modifie un rôle ou un compte.
 const host=document.getElementById('acl');
 if(!host)return;
 const F=wxFormat,box=(cls,...children)=>{const n=el('div',cls);n.append(...children);return n};
 const levels={defined:['Reconnu','ok'],expired:['Expiré','bad'],unknown:['Échéance inconnue','none'],undefined:['Non reconnu','warn']};
 const refusals={
  denied:'WAPT a refusé la liste des rôles. Elle demande le droit d’administrer WAPT ou de gérer les comptes.',
  absent:'Ce serveur ne propose pas la liste des rôles.',
  old:'Ce serveur n’utilise pas de rôles. Ils arrivent avec WAPT 2.7.'
 };
 let session=0,running=false;
 const body=box('stack'),note=box(''),stamp=el('small');
 const load=el('button','outline','Lire les rôles');load.type='button';load.onclick=()=>{if(!locked())read()};
 const panel=box('card stack',box('between',box('',el('h2','','Rôles WAPT 2.7'),el('small','','Lecture seule. Un rôle donne les mêmes droits à plusieurs comptes.')),load),stamp,note,body);
 panel.id='acl-roles';
 (document.getElementById('perm-panel')||host.lastElementChild).after(panel);
 function rights(r){
  if(!r.rights)return r.level==='undefined'?'–':'Inconnus';
  return r.rights.length?r.rights.map(x=>x.title+(x.scope===null?'':' ('+F.plural(x.scope,'périmètre')+')')).join(', '):'Aucun'
 }
 const said=v=>v===true?'Oui':v===false?'Non':'–';
 function draw(d){
  const mine=d.mine,line=el('p');line.append(el('strong','','Rôles de ma session : '),
   !Array.isArray(mine)?'non communiqués par le serveur.':mine.length?mine.join(', ')+'.':'aucun reçu à la connexion.');
  body.replaceChildren(line);
  if(d.state!=='ok'){
   body.append(el('p','',refusals[d.state]||'Réponse inconnue.'));
   if(d.state==='denied')body.append(box('',window.wxDroits.link(['manage_accounts'],'Gestion de comptes')));
   return
  }
  const text=(key,title,value,more={})=>({key,title,value,...more});
  if(d.rows.length)body.append(window.wxTableau.list({label:'Rôles WAPT',rows:d.rows,search:d.rows.length>10,columns:[
   text('name','Rôle',r=>r.name,{pinned:true}),
   {key:'level',title:'État',value:r=>levels[r.level]?.[0]||'Inconnu',cell(r,td){const [word,tone]=levels[r.level]||['Inconnu','none'];td.append(F.mark(word,tone));if(r.until)td.append(' ',F.dateNode(r.until))}},
   text('mine','Ma session',r=>said(r.mine)),text('accounts','Comptes',r=>F.number(r.accounts)),
   text('rights','Droits déclarés',rights),text('notes','À vérifier',r=>r.notes.join(' ')||'–')]}).root);
  else body.append(el('p','','Aucun rôle défini sur ce serveur.'));
  const limits=[d.entire?'':'Votre compte ne lit peut-être pas tous les comptes : d’autres peuvent porter ces rôles.',
   d.unnamed?F.plural(d.unnamed,'rôle sans nom lisible, non affiché','rôles sans nom lisible, non affichés')+'.':'',
   'Un compte géré par un autre ne dépasse jamais les droits de son gestionnaire. WAPT garde la décision à chaque demande.'];
  body.append(el('small','',limits.filter(Boolean).join(' ')))
 }
 function reset(){session++;running=false;load.textContent='Lire les rôles';stamp.replaceChildren();note.replaceChildren();note.hidden=true;sync();
  body.replaceChildren(el('p','','Montre les rôles reconnus, leurs droits déclarés et les points à vérifier. Rien n’est modifié.'))}
 function sync(){load.disabled=running;load.dataset.why='Une lecture est en cours.'}
 function read(){
  if(running)return;
  if(!window.wxDroits.can){window.wxNotice?.('Connectez-vous à WAPT avant de lire les rôles.','warn');return}
  const mine=session;running=true;sync();
  const end=(text,data)=>{
   if(mine!==session)return;
   running=false;sync();note.hidden=!!data||!text;
   if(data){note.replaceChildren();draw(data);stamp.replaceChildren(F.readNode(Date.now()));load.textContent='Relire les rôles'}
   else if(text)window.wxCoupure.failure(note,text,read)
  };
  const sent=send('Api',{op:'roles'},{direct:true,quiet:true,own:true,drop:()=>end(''),reply(r,asked){
   if(mine!==session)return;
   const d=r.data||{},error=String(d.error||r.error||'').trim();
   if(r.closed===true||d.closed===true){window.wxSource.expire(r);return end(error||'Session interrompue. Reconnectez-vous.')}
   if(asked?.stopping)return end('');
   if(!r.ok||error||!d.state)return end(error||'Lecture impossible.');
   end('',d)
  }});
  if(!sent)end('La lecture n’a pas pu démarrer. Une autre opération est peut-être en cours.')
 }
 for(const name of ['wxClear','wxLogout'])window.addEventListener(name,reset);
 reset()
})();
