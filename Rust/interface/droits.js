;(()=>{
 'use strict';
 // Droits que WAPT déclare pour le compte de la session. Jamais des droits effectifs :
 // le serveur décide à chaque demande. Une relecture ratée laisse ceux de la connexion.
 const F=wxFormat,why={
  denied:'WAPT a refusé. Cette lecture demande le droit de consulter le parc.',
  absent:'Ce serveur ne propose pas cette lecture.',
  unreadable:'WAPT n’a rendu aucun droit lisible.'
 };
 let can=null,acl=null,version='',failed='',running=0,turn=0,session=0;
 const buttons=new Set,lines=new Set;
 const known=()=>Array.isArray(can?.rights)?can.rights:[];
 const when=()=>can?.at?[[can.reread?'Droits déclarés, relus ':'Droits déclarés à la connexion, ',F.dateNode(can.at)]]:['Date des droits déclarés inconnue'];
 function sync(){
  for(const b of buttons){b.disabled=!!running||!can;b.dataset.why=running?'Une lecture est en cours.':'Connectez-vous à WAPT pour relire vos droits.'}
  for(const n of lines){
   n.replaceChildren();
   const brief=n.dataset.brief==='1';n.hidden=!can||brief&&!failed;
   if(can&&!brief)n.append(F.sentence(el('span'),...when()));
   if(can&&failed)n.append(' ',F.mark('Non relu','warn'),' ',el('span','',failed+' Les droits affichés n’ont pas changé.'))
  }
 }
 const tell=()=>{sync();window.dispatchEvent(new Event('wxRights'))};
 function read(){
  if(running||!can)return;
  const mine=running=++turn,begun=session;failed='';sync();
  const end=text=>{if(running!==mine||begun!==session)return;running=0;failed=text;tell()};
  const sent=send('Api',{op:'myRights'},{direct:true,quiet:true,own:true,drop:()=>end('Lecture interrompue.'),reply(r,asked){
   if(begun!==session)return;
   const d=r.data||{},error=String(d.error||r.error||'').trim();
   if(r.closed===true||d.closed===true){window.wxSource.expire(r);return end(error||'Session interrompue. Reconnectez-vous.')}
   if(asked?.stopping)return end('Lecture arrêtée.');
   if(!r.ok||error||!d.sessionCan)return end(error||'Lecture impossible.');
   can=d.sessionCan;acl=d.sessionAcl;
   end(d.state==='ok'?'':why[d.state]||'Réponse inconnue.')
  }});
  if(!sent)end('La lecture n’a pas pu démarrer. Une autre opération est peut-être en cours.')
 }
 function button(){
  const b=el('button','outline rights-read','Relire mes droits déclarés');b.type='button';b.onclick=()=>{if(!locked())read()};
  buttons.add(b);sync();return b
 }
 // Forme courte : seulement l’échec, quand la date figure déjà à côté.
 function status(brief=false){const n=el('p','rights-status');n.dataset.brief=brief?'1':'';n.setAttribute('role','status');lines.add(n);sync();return n}
 const title=code=>known().find(r=>r.code===code)?.title;
 // Un droit suffit parmi ceux que WAPT exige. Sans droit relevé dans les sources, rien n’est affirmé.
 function verdict(e){
  const recent=version&&!version.startsWith('2.6')||!version&&!e.versions.includes('2.6.1');
  if(version&&!e.versions.some(v=>version.startsWith(v)))
   return /^2\.[67](\.|$)/.test(version)?{state:'gone',codes:[]}:{state:'check',codes:[]};
  const text=recent&&e.laterRights||e.rights;
  if(text==='Authentification requise')return {state:can?'yes':'unknown',codes:[]};
  const codes=text?text.split(' ou '):[];
  if(!codes.length||e.note)return {state:'check',codes};
  const states=codes.map(c=>known().find(r=>r.code===c)?.state||'unknown');
  return {state:['yes','scope','unknown'].find(s=>states.includes(s))||'no',codes}
 }
 // Lien d’un droit refusé vers les opérations qu’il ouvrirait.
 function link(codes,name){
  const b=el('button','link rights-link','Opérations concernées');b.type='button';b.setAttribute('aria-label','Opérations concernées · '+name);
  b.onclick=()=>window.wxOperations?.open({codes,mine:'no'});return b
 }
 window.wxDroits=Object.freeze({read,button,status,verdict,link,title,when,get can(){return can},get acl(){return acl},get fresh(){return !!can?.reread&&!failed}});
 window.addEventListener('wxData',({detail:d})=>{can=d?.sessionCan||null;acl=d?.sessionAcl||null;version=String(d?.serverVersion||'');if(!can)failed='';sync()});
 for(const name of ['wxClear','wxLogout'])window.addEventListener(name,()=>{session++;can=acl=null;version=failed='';running=0;tell()})
})();
