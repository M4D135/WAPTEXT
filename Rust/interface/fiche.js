;(()=>{
 'use strict';
 const clean=v=>String(v??'').trim();
 const lower=v=>clean(v).toLowerCase();
 const dns=v=>lower(v).replace(/\.$/,'');
 const date=s=>{const d=new Date(s);return s&&Number.isFinite(+d)?d.toLocaleString('fr-FR',{dateStyle:'short',timeStyle:'short'}):'Non communiqué'};
 const count=n=>n.toLocaleString('fr-FR');
 const box=(css,...nodes)=>{const n=el('div',css);n.append(...nodes);return n};
 const id=(key,n)=>{n.id=key;return n};
 const run=(text,im,fn,css='outline')=>button(text,im,css,()=>{if(!locked())fn()});
 const jump=(text,im,name)=>{
  const b=run(text,im,()=>show(name));b.dataset.view=name;return b
 };
 const labelled=(label,value)=>box('fc-value',el('span','caps',label),el('strong','',clean(value)||'Non communiqué'));
 document.head.append(el('style','',[
 '#fiche{gap:13px;min-width:0}#fiche button,#hostCard .actions button{min-height:32px;font-size:12.5px;padding:7px 10px}#fiche .fc-tabs{display:flex;flex-wrap:wrap;gap:4px;padding:4px;border-radius:12px;background:var(--wx-soft);border:1px solid var(--wx-grid)}#fiche .fc-tabs button{border:0;background:transparent;color:var(--secondary);box-shadow:none}',
 '#fiche .fc-tabs button[aria-pressed=true]{color:var(--wx-accent);background:var(--wx-raised);box-shadow:0 1px 5px #47699f29}#fiche .fc-tabs button:hover{color:var(--wx-accent)}',
 '#fiche .fc-context{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(224px,100%),1fr));gap:12px;align-items:stretch}#fiche .fc-context>div,#fiche .fc-result{border-radius:12px;border:1px solid var(--wx-grid);padding:13px;min-width:0;gap:10px;display:flex;flex-direction:column}',
 '#fiche .fc-context h3{font-size:14px}#fiche .fc-context p,#fiche small{font-size:12px;line-height:1.55;overflow-wrap:anywhere}#fiche .fc-context .actions{gap:6px;margin-top:auto}#fiche .fc-context button{min-height:30px;font-size:12px;padding:6px 9px}',
 '#fiche .fc-flag{border-radius:10px;padding:9px 13px;line-height:1.5;font-size:12.5px;color:var(--wx-accent);background:var(--wx-soft);overflow-wrap:anywhere}#fiche .fc-flag.attention{color:var(--wx-warn);background:var(--wx-amber,#fff4df)}',
 '#fiche .stack{gap:12px}#fiche .fc-grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(200px,100%),1fr));gap:10px 15px}#fiche .fc-value{display:grid;gap:4px;align-content:start}#fiche .fc-value strong{font-size:13px;font-weight:600;user-select:text;overflow-wrap:anywhere}',
 '#fcGroups{max-height:200px;overflow:auto;overscroll-behavior:contain}#fcGroups div{padding:7px;border-top:1px solid var(--wx-grid);user-select:text;font:12px/1.5 Consolas,monospace;overflow-wrap:anywhere}#fcGroupSearch{height:32px;font-size:13px;width:min(270px,100%)}',
 '#fiche #accessBar{background:var(--wx-soft);box-shadow:none;border:0;border-radius:11px}#fcNote{max-height:245px;overflow:auto;white-space:pre-wrap;overflow-wrap:anywhere}#fcScope{font-size:12px;max-width:100%}',
 '#hostCard h2{overflow-wrap:anywhere}#hostCard .actions{gap:6px}#hostCard dd{font-size:13px}#hostCard dl{gap:10px 17px}#hostCard{gap:12px}'
 ].join('\n')));
 const card=id('fiche',box('card'));
 const options=[['Parcours','Intervenir','settings'],['Users','Utilisateurs','user'],['Annuaire','Active Directory','tree'],['Synthese','Note de ticket','logs']];
 const title=el('h2','','Assistance'),tabs=box('fc-tabs'),badge=id('fcScope',el('span','tag blue'));
 card.append(box('between',box('title-row',box('icon-box',icon('monitor')),title,badge),tabs));
 const panels=new Map(),buttons=new Map();
 let mode='Parcours',generation=0,request=null,host=null,ad=null,groupRows=[],issues=[];
 function tab(name){
  const key={Users:'relations',Synthese:'ticket',Annuaire:'Annuaire'}[name];
  if(key&&window.wxFeatures?.can(key)===false)name='Parcours';
  mode=name;
  for(const [key,panel] of panels){panel.hidden=key!==name;buttons.get(key).setAttribute('aria-pressed',String(key===name))}
  if(page==='Accueil')window.wxAccess?.pageChanged();
  if(name==='Synthese')note()
 }
 for(const [key,label,im] of options){
  const b=id('fcTab'+key,run(label,im,()=>tab(key)));
  const panel=id('fc'+key,box('stack'));
  b.setAttribute('aria-controls',panel.id);tabs.append(b);card.append(panel);panels.set(key,panel);buttons.set(key,b)
 }
 $('hostCard').after(card);
 const alert=id('fcStatus',el('div','fc-flag')),scopeButtons=box('actions'),near=box('between',el('small','','Retrouver dans Postes'),scopeButtons);
 const remoteInfo=el('p'),directoryInfo=el('p');
 const scopeName=usage=>{
  const profile=window.wxAccess.identity(usage);
  return accounts.find(a=>a.id===profile)?.user||(profile==='session'?'Compte temporaire':'Session Windows')
 };
 function tile(heading,description,buttons){
  return box('',el('h3','',heading),description,box('actions',...buttons))
 }
 const toAD=run('Vérifier l’objet AD','tree',()=>tab('Annuaire'),'soft');
 toAD.dataset.view='Annuaire';
 const plan=id('fcPrepare',run('Préparer ce poste','list',()=>studioView.link('prepareOne',host),'soft'));
 const computer=id('fcComputer',run('Rechercher le poste dans l’annuaire','tree',()=>studioView.link('prefillComputer',host)));
 const remoteLinks=[jump('Rangement OU','tree','Ou'),jump('Renommage','edit','Renommer')];
 const viewLaps=jump('LAPS','key','Laps');
 panels.get('Parcours').append(alert,box('fc-context',
  tile('Agent WAPT',el('p','','État du service, fichiers en cache et journaux du poste.'),[jump('Service','settings','Service'),jump('Cache','box','Cache'),jump('Journaux','logs','Journaux')]),
  tile('Assistance Windows',remoteInfo,[jump('Partage C$','folder','Partage'),jump('Ping','wave','Ping'),viewLaps]),
  tile('Organisation du poste',directoryInfo,[toAD,plan,...remoteLinks])),near);
 const query=id('fcRead',run('Lire Active Directory','rotate',read,'gradient')),info=id('fcMessage',el('p'));
 info.setAttribute('role','status');
 const search=id('fcGroupSearch',el('input'));search.placeholder='Filtrer les groupes directs…';search.setAttribute('aria-label',search.placeholder);search.type='search';
 const groupCount=el('h3'),groupList=id('fcGroups',box('')),part=el('small'),values=box('fc-grid'),diff=id('fcDiff',el('div','fc-flag'));
 const placement=box('stack');
 const result=id('fcDirectoryResult',box('fc-result',diff,values,placement,box('between',groupCount,search),groupList,part));
 function groups(){
  const q=lower(search.value),list=groupRows.filter(v=>lower(v).includes(q));
  groupCount.textContent='Groupes directs · '+count(list.length)+' / '+count(groupRows.length);
  groupList.replaceChildren(...list.map(v=>{const row=el('div','',v);row.dataset.object=JSON.stringify({on:'group',dn:v});return row}));window.wxActions?.rove(groupList);groupList.hidden=!list.length;
  search.hidden=groupRows.length===0;
  part.textContent=!groupRows.length?'Aucun groupe renvoyé ou lecture non autorisée.':ad?.GroupsPartial?'Liste partielle. Vérifiez les droits et les groupes supplémentaires dans l’annuaire.':'Seules les appartenances directes renvoyées par l’annuaire sont affichées.'
 }
 search.oninput=groups;
 panels.get('Annuaire').append(box('between',box('fill',info),query),result,box('actions',computer,jump('Rangement OU','tree','Ou'),jump('Renommage','edit','Renommer'),jump('Comptes','user','Compte')));
 const withName=id('fcWithName',el('input'));withName.type='checkbox';
 const include=el('label','check');include.append(withName,el('span','','Inclure le nom du poste'));
 const preview=id('fcNote',el('pre','panel-log'));
 const copy=id('fcCopy',run('Copier la note','copy',()=>{if(host)send('Copy',{text:preview.textContent})},'gradient'));
 panels.get('Synthese').append(el('p','','Vérifiez cet aperçu avant de le coller dans votre outil de support. Utilisateur, IP, UUID, groupes et chemins d’annuaire sont exclus.'),preview,box('between',include,copy));
 function note(){
  copy.disabled=withName.disabled=!host;
  if(!host){preview.textContent='Sélectionnez une fiche unique dans le parc WAPT.';return}
  const line=v=>clean(v).replace(/[\u0000-\u001f\u007f]/g,' ').slice(0,200)||'Non communiqué';
  const lines=['Bilan WAPT'+(withName.checked?' · '+line(host.name||host.fqdn):''),
   'Système · '+line(host.os)+'   /   Modèle · '+line(host.model),
   'Agent · '+line(host.version)+'   /   Connexion · '+line(wxPostes.reach(host.reachable)),
   'Paquets · '+line(host.status)+'   /   Audit · '+line(host.audit),
   'Dernier contact · '+date(host.contact),'Dernier inventaire · '+date(host.inventory)];
  if(ad)lines.push('Compte ordinateur AD · '+(ad.Enabled===true?'Activé':ad.Enabled===false?'Désactivé':'Non communiqué'),'Comparaison AD avec WAPT · '+diff.textContent);
  preview.textContent=lines.join('\n')
 }
 withName.onchange=note;
 const wmi=id('fcAgentUsers',run('Lire le relevé WMI','rotate',()=>wxSource.agentUsers(host),'soft'));
 const userInfo=id('fcUserInfo',el('p')),observations=id('fcObservations',box('fc-context'));
 userInfo.setAttribute('role','status');
 wmi.title='Lecture du dernier inventaire de l’agent sur le serveur, sans contact direct avec le poste.';
 panels.get('Users').append(box('between',userInfo,wmi),observations,el('small','','Ces relevés proviennent du serveur WAPT. Leur date ne prouve ni l’heure de connexion ni la présence actuelle de la personne.'));
 function users(){
  observations.replaceChildren();userInfo.className='';
  const current=host,available=wxSource.hostIndex(current)>=0;
  plan.disabled=computer.disabled=!available||wxSource.isLocal();
  wmi.disabled=!available||!Array.isArray(current?.relationUsers);
  if(wmi.disabled){userInfo.textContent='Sélectionnez une fiche unique dans le parc actualisé.';return}
  const labels={connected:'Session signalée par WAPT',last:'Dernier compte connu',wmi:'Console Windows · WMI'};
  const grouped=new Map();
  for(const row of current.relationUsers){
   if(!row?.account||!Object.hasOwn(labels,row.source))continue;
   const key=row.login?'ad:'+row.login:'raw:'+lower(row.account);
   if(!grouped.has(key))grouped.set(key,[]);
   grouped.get(key).push(row)
  }

  const live=current.relationUsers.filter(r=>r.source==='connected'),wmiRow=current.relationUsers.find(r=>r.source==='wmi');
  const conflict=wmiRow&&live.length&&live.some(r=>!r.login||r.login!==wmiRow.login);
  if(conflict)userInfo.className='fc-flag attention';
  userInfo.textContent=[grouped.size?count(grouped.size)+' compte'+(grouped.size>1?'s observés':' observé'):'Aucun compte observé',
   conflict?'WAPT et WMI indiquent des comptes différents':current.agentUsersRead?wmiRow?'Relevé WMI consulté':'Aucun compte dans le relevé WMI':'WMI à la demande'].join(' · ');
  for(const rows of grouped.values()){
   const {login,account}=rows[0],details=box('stack'),links=[];
   for(const r of rows){
    const stamp=clean(r.stamp);
    const when=stamp?(/(?:Z|[+-]\d\d:\d\d)$/i.test(stamp)?date(stamp):stamp.replace('T',' ')):'Date indisponible';
    details.append(labelled(labels[r.source],(r.account!==account?r.account+' · ':'')+when))
   }
   if(login){
    links.push(run('Rechercher dans l’annuaire','tree',()=>studioView.link('prefillUser',current,login),'soft'));
    links.push(run('Voir les observations','fleet',()=>studioView.link('observed',current,login)))
   }else details.append(el('small','','Rattachement au domaine non établi.'));
   const block=tile(account,details,links);
   if(login)block.dataset.object=JSON.stringify({on:'account',type:'user',name:account,login,seen:rows.length,find:['prefillUser',login]});
   observations.append(block)
  }
 }
 window.addEventListener('wxAgentUsers',e=>{if(e.detail===host)users()});
 function neighbors(){
  scopeButtons.replaceChildren();near.hidden=true;
  if(!host)return;
  const snapshot=wxSource.current();
  for(const [key,label] of [['user','Utilisateur'],['ou','Unité'],['model','Modèle'],['businessSite','Site métier'],['nameSite','Code du nom'],['siteOrigin','Origine du site'],['siteIssue','Écart de site'],['siteTown','Ville'],['serviceCode','Service'],['site','Site AD']]){
   if(key==='user'&&Array.isArray(host.relationUsers))continue;
   const value=lower(host[key]);
   if(!value||['—','-','unknown','inconnu','non renseigné','n/a'].includes(value))continue;
   const linked=snapshot.hosts.filter(h=>lower(h[key])===value);
   const b=run(label+' · '+count(linked.length),'fleet',()=>{
    if(wxSource.current()!==snapshot||!wxPostes.focus(linked,label+' · '+clean(host[key])))notice('Inventaire actualisé. Rouvrez la fiche.','warn')
   },'soft');
   b.title=label+' identique · '+clean(host[key]);b.dataset.link=key;scopeButtons.append(b);near.hidden=false
  }
 }
 function eraseCard(){
  ad=null;groupRows=[];values.replaceChildren();placement.replaceChildren();groupList.replaceChildren();search.value='';diff.textContent='';result.hidden=true
 }
 function reset(){
  generation++;request=null;eraseCard();
  const matches=wxSource.findHost();
  host=matches.length===1?matches[0]:null;
  const local=wxSource.isLocal(),valid=canRead();
  query.disabled=!valid;
  info.textContent=valid?'Lecture à la demande du seul objet ordinateur sélectionné.':'Sélectionnez un poste distant nommé, avec une seule fiche WAPT et un UUID unique.';
  badge.textContent=host?host.name||host.fqdn:pc()||'Sans cible';
  issues=[];
  if(host){
   if(!valid&&!local)issues.push('Identité à vérifier');
   if(/error|erreur/i.test(host.status))issues.push('Erreur de paquet');
   if(/upgrade|mise . jour/i.test(host.status))issues.push('Mises à jour attendues');
   if(/error|erreur|fail/i.test(host.audit))issues.push('Audit en erreur');
   if(Date.now()-Date.parse(host.contact)>30*86400000)issues.push('Dernier contact supérieur à 30 jours');
   if(!host.version)issues.push('Version de l’agent absente')
  }
  alert.textContent=!host?'Retrouvez les informations du poste en sélectionnant une fiche WAPT unique.':issues.length?issues.join('   ·   '):'Dernier inventaire WAPT · '+date(host.inventory)+'   /   Dernier contact · '+date(host.contact);
  alert.classList.toggle('attention',!!issues.length||!host);
  remoteInfo.textContent=local?'Ce poste · Session Windows':scopeName('remote')+'   ·   LAPS · '+scopeName('laps');
  directoryInfo.textContent='Annuaire · '+scopeName('directory');
  for(const b of [viewLaps,toAD,...remoteLinks])b.disabled=local||!pc();
  withName.checked=false;neighbors();users();note()
 }
 function canRead(){
  const uuid=lower(host?.uuid),q=dns(pc());
  return !!host&&!!uuid&&!wxSource.isLocal()&&!!q&&q.split('.')[0]===dns(host.name||host.fqdn).split('.')[0]&&
   (!host.fqdn||dns(host.fqdn).split('.')[0]===q.split('.')[0])&&wxSource.current().hosts.filter(h=>lower(h.uuid)===uuid).length===1
 }
 function read(){
  if(!canRead()||request||locked())return;
  const ref=request={generation,target:dns(pc()),uuid:host.uuid,profile:wxAccess.identity('directory')};
  info.textContent='Lecture de l’objet ordinateur…';
  if(!send('DirectoryCard',{},{ref})){request=null;info.textContent='La lecture n’a pas pu démarrer.'}
 }
 function receive(response,asked){
  const ref=asked.context.ref;if(request===ref)request=null;
  if(generation!==ref.generation||ref.profile!==wxAccess.identity('directory')||ref.target!==dns(pc())||ref.uuid!==host?.uuid){
   notice('Fiche Active Directory · Le poste, le profil ou le relevé a changé pendant la lecture. Résultat écarté.','warn');return
  }
  const data=response.data||{};
  // La fiche déjà lue reste affichée après une coupure. Un autre objet AD l’efface.
  const fail=(reason,erase=false,kind='error')=>{
   if(erase){eraseCard();note()}
   info.textContent=reason+(ad?' La lecture précédente reste affichée.':'');notice(reason,kind)
  };
  if(!response.ok){fail(response.error||'Fiche annuaire indisponible.',false,asked.stopping?'warn':'error');return}
  const address=dns(data.DNS),fqdn=dns(host.fqdn);
  if(!address||dns(data.Name)!==ref.target.split('.')[0]||address.split('.')[0]!==dns(data.Name)||
   (ref.target.includes('.')&&ref.target!==address)||(fqdn.includes('.')&&fqdn!==address)){
   fail('Le nom DNS de l’objet AD diffère de la fiche WAPT. Vérifiez la cible avant toute intervention.',true);return
  }
  search.value='';ad={...data,at:Date.now()};info.textContent='Active Directory · '+new Date().toLocaleString('fr-FR')+(ad.Partial?' · Lecture partielle':'');
  values.replaceChildren(labelled('Nom DNS',ad.DNS),labelled('Compte ordinateur',ad.Enabled===true?'Activé':ad.Enabled===false?'Désactivé':''),labelled('Système AD',ad.OS),labelled('Modification AD',date(ad.Changed)));
  placement.replaceChildren(labelled('Unité selon WAPT',host.ou),labelled('Objet dans Active Directory',ad.DN));
  const canonical=s=>lower(s).replace(/\s*,\s*/g,',').replace(/^cn=[^,]+,/,'');
  const source=canonical(host.ou),actual=canonical(ad.DN),equivalent=source&&actual&&source===actual;
  const full=source.includes(',dc=')&&actual.includes(',dc=');
  const notices=[fqdn.includes('.')?'DNS concordant':'Nom court concordant',equivalent?'Unité concordante':full?'Unités différentes à vérifier':'Unité non comparable'];
  if(ad.Enabled===false)notices.push('Compte ordinateur désactivé');
  if(ad.OS&&host.os&&lower(ad.OS)!==lower(host.os))notices.push('Libellés système différents');
  diff.textContent=notices.join('   ·   ');diff.classList.toggle('attention',!equivalent||ad.Enabled===false||notices.length>2);
  groupRows=[...new Set((Array.isArray(ad.Groups)?ad.Groups:[]).filter(s=>typeof s==='string'))].sort((a,b)=>a.localeCompare(b,'fr'));
  groups();result.hidden=false;note();notice('Fiche Active Directory consultée.','ok')
 }
 window.wxFiche={reset,receive,
  // Ce qui est lu pour le poste affiché. `card` vaut null tant que l’annuaire n’a pas répondu.
  data:()=>host&&{host,card:ad,findings:issues.map(title=>({title}))},
  showUsers(){tab('Users');card.scrollIntoView({block:'nearest'})},open(){tab('Annuaire');card.scrollIntoView({block:'nearest'})}};
 window.addEventListener('wxClear',()=>{reset();tab('Parcours')});
 window.addEventListener('wxAutoRefresh',e=>{
  if(!e.detail.ready||page!=='Accueil'||mode!=='Annuaire'||!ad)return;
  e.preventDefault();e.detail.reason='Une fiche Active Directory est affichée.';e.detail.mark=info.textContent
 });
 tab(mode);reset()
})();

