;(()=>{
 'use strict';
 const root=document.getElementById('serverDesk');
 if(!root||root.dataset.ready)return;
 root.dataset.ready='1';
 const clean=x=>String(x??'').trim();
 const lower=x=>clean(x).toLocaleLowerCase('fr-FR');
 const norm=x=>lower(x).normalize('NFD').replace(/[\u0300-\u036f]/g,'');
 const fmt=n=>n.toLocaleString('fr-FR');
 function el(tag,cls='',text=''){const n=document.createElement(tag);n.className=cls;n.textContent=text;return n}
 function box(cls,...children){const n=el('div',cls);n.append(...children);return n}
 function btn(text,fn,cls='outline'){
  const n=el('button',cls,text);n.type='button';n.onclick=()=>{if(!locked())fn()};return n
 }
 const css=el('style','',`
 #serverDesk .sv-banner{background:radial-gradient(ellipse at 98% 0%,#dce4ff,transparent 65%),linear-gradient(120deg,#f4fbff,#fff 85%);border-color:#b9d1f6}
 #serverDesk .sv-tiles{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(150px,100%),1fr));gap:10px}
 #serverDesk .sv-tile{background:white;border-radius:11px;padding:12px;border:1px solid #dfe9f8}
 #serverDesk .sv-tile strong{display:block;color:#194174;font-size:16px;margin-top:5px;overflow-wrap:anywhere}
 #serverDesk .sv-load{background:linear-gradient(120deg,#1266df,#5951ec)}
 #serverDesk .sv-list{max-height:43vh;overflow:auto;scrollbar-width:thin}
 #serverDesk .sv-row{display:flex;gap:12px;align-items:center;padding:10px 6px;border-bottom:1px solid #ebeff6;flex-wrap:wrap;font-size:13px}
 #serverDesk .sv-row strong{flex:1;min-width:min(170px,100%);overflow-wrap:anywhere}
 #serverDesk .sv-row button{font-size:12px;min-height:28px;padding:4px 8px}
 #serverDesk input{flex:1;min-width:min(150px,100%);width:auto}
 #serverDesk .sv-checks{display:flex;gap:8px;align-items:center;flex-wrap:wrap}
 #serverDesk .sv-can{list-style:none;margin:0;padding:0;display:grid}
 #serverDesk .sv-can li{display:grid;grid-template-columns:minmax(0,1fr) auto auto;gap:4px 12px;align-items:center;padding:7px 0;border-bottom:1px solid var(--line);font-size:13px}
 #serverDesk .sv-can li:last-child{border:0}#serverDesk .sv-can small{display:block}
 #serverDesk .sv-can button{min-height:28px;padding:4px 9px;font-size:12px;min-width:68px}
 #serverDesk .sv-cards{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(430px,100%),1fr));gap:12px;align-items:start}
 #serverDesk .srv-card{border:1px solid var(--line);border-radius:11px;padding:12px;display:grid;gap:8px;min-width:0;font-size:13px}
 #serverDesk .srv-card .wx-state{align-self:start}#serverDesk .srv-card h3{margin:0;font-size:14px}#serverDesk .srv-card .between{align-items:center}
 #serverDesk .srv-card dl{margin:0;display:grid;gap:4px}#serverDesk .srv-card dl>div{display:flex;gap:10px;justify-content:space-between;align-items:baseline}
 #serverDesk .srv-card dt{color:var(--secondary);font-size:13px;font-weight:400;letter-spacing:normal;text-transform:none}#serverDesk .srv-card dd{margin:0;text-align:right;font-weight:600;overflow-wrap:anywhere}
 #serverDesk .srv-card .between button{min-height:28px;padding:4px 9px;font-size:12px}#serverDesk .srv-card .tw{--tw-height:240px}
 `);
 let inventory=null,info=null,key='site',page=1,session=0;
 const status=el('p'),checks=box('sv-checks'),tiles=box('sv-tiles'),load=btn('Interroger le serveur',refresh,'sv-load');
 load.id='sv-load';status.setAttribute('role','status');
 const search=el('input');search.type='search';search.placeholder='Rechercher un site ou une unité…';search.setAttribute('aria-label',search.placeholder);
 search.oninput=()=>{page=1;draw()};
 const sites=btn('Sites AD',()=>choose('site'),''),ous=btn('Unités d’organisation',()=>choose('ou'),'');
 const rows=box('sv-list'),summary=el('p'),pager=box('between');
 const caption=el('small');
 // Ce que la session peut faire, d’après les droits que WAPT a déclarés à la connexion.
 const canBox=box('card stack'),canRows=el('ul','sv-can'),canNote=el('p');canBox.id='sv-can';
 canBox.append(box('between',el('h2','','Ce que je peux faire maintenant'),window.wxDroits.button()),canNote,window.wxDroits.status(true),canRows);
 const screens={view:'Postes',act:'Toolbox',upgrade:'deploiement',accounts:'acl',images:'wads'};
 const verdicts={yes:['Autorisé','ok'],scope:['Sur une partie du parc','warn'],no:['Non accordé','bad'],unknown:['Inconnu','none']};
 let readOnly=false;
 function drawCan(){
  const can=inventory&&window.wxDroits.can,rows=Array.isArray(can?.rows)?can.rows:[];
  canRows.replaceChildren();
  canNote.textContent=rows.length?'D’après les droits déclarés par WAPT. Le serveur garde la décision à chaque demande.':'Connectez-vous à WAPT pour connaître les droits de votre compte.';
  for(const r of rows){
   const [word,tone]=verdicts[r.state]||verdicts.unknown,writes=r.key!=='view',about=el('small'),screen=screens[r.key];
   const limits=r.state==='yes'||r.state==='scope'?[writes&&readOnly&&'La lecture seule est activée dans cette fenêtre.',
    ['accounts','images'].includes(r.key)&&inventory.writable===false&&'Cette version de WAPT se consulte seulement.']:
    [r.state==='no'?'Ce droit manque à votre compte. Demandez-le à un administrateur WAPT.':'WAPT n’a pas donné de droits lisibles.'];
   wxFormat.sentence(about,...(can.at?[[can.reread?'Relu ':'Déclaré à la connexion, ',wxFormat.dateNode(can.at)]]:['Date de connexion inconnue']),...limits);
   const line=el('li');line.dataset.can=r.key;line.dataset.state=r.state;
   line.append(box('',el('strong','',r.title),about),wxFormat.mark(word,tone));
   if((r.state==='yes'||r.state==='scope')&&window.wxFeatures?.can(screen)!==false){
    const go=btn('Ouvrir',()=>show(screen),'outline');go.setAttribute('aria-label','Ouvrir · '+r.title);line.append(go)
   }else line.append(r.state==='no'?window.wxDroits.link(r.needs||[],r.title):el('span'));
   canRows.append(line)
  }
 }
 window.addEventListener('wxReadOnly',e=>{readOnly=!!e.detail;drawCan()});
 window.addEventListener('wxFeaturesChanged',()=>drawCan());
 window.addEventListener('wxRights',()=>drawCan());

 // Contrôles lus un par un, jamais d’eux-mêmes. Un refus masque la carte, un échec garde le dernier résultat.
 const F=wxFormat,none=v=>v===null||v===undefined,num=v=>F.number(v),when=v=>v?F.dateNode(v):'–';
 function facts(...rows){
  const dl=el('dl');
  for(const [name,value] of rows){const dd=el('dd');dd.append(none(value)||value===''?'–':value);dl.append(box('',el('dt','',name),dd))}
  return dl
 }
 const table=(label,rows,columns)=>window.wxTableau.list({label,rows,columns,search:rows.length>10}).root;
 const node=(key,title,cell,text,more={})=>({key,title,value:r=>r[key],text,cell(r,td){td.append(cell(r))},...more});
 const utc=v=>v?v.slice(8,10)+'/'+v.slice(5,7)+'/'+v.slice(0,4)+' '+v.slice(11,19)+' UTC':'–';
 function span(ms){
  const s=Math.round(Math.abs(ms)/1000),d=Math.floor(s/86400),h=Math.floor(s/3600)%24,m=Math.floor(s/60)%60;
  return [d&&num(d)+' j',h&&h+' h',m&&m+' min',!d&&!h&&s%60+' s'].filter(Boolean).join(' ')||'0 s'
 }
 const lasting={lasting:['Sans expiration','ok'],dated:['Expire','warn'],expired:['Expiré','bad'],unknown:['Échéance inconnue','none']};
 const terms={ok:['Valide','ok'],soon:['Bientôt expirée','warn'],expired:['Expirée','bad'],unknown:['Échéance inconnue','none']};
 const cards=[
  ['clock','Écart d’horloge','Compare l’heure du serveur à celle de ce PC, en UTC.',d=>{
   if(none(d.offset))return [facts(['Serveur',utc(d.server)],['Ce PC',utc(d.console)],['Écart',null]),el('p','',d.server?'La réponse a mis trop de temps pour mesurer l’écart.':'Le serveur n’a pas donné une heure lisible.')];
   const far=Math.abs(d.offset)>d.margin,text=far?'Le serveur '+(d.offset>0?'avance':'retarde')+' de '+span(d.offset):'Aucun écart mesurable';
   return [F.mark(text,d.level),facts(['Serveur',utc(d.server)],['Ce PC',utc(d.console)],['Précision','± '+(d.margin<1000?'1 s':span(d.margin))]),
    ...(d.level==='ok'?[]:[el('p','',d.level==='bad'?'Au-delà de 5 minutes, la connexion Windows peut échouer. Vérifiez l’heure du serveur et celle de ce PC.':'Vérifiez la synchronisation de l’heure du serveur et de ce PC.')])]
  }],
  ['licences','Licences déclarées','Lit les licences enregistrées sur le serveur. Leur numéro ne s’affiche pas.',d=>d.rows.length?[table('Licences déclarées',d.rows,[
    node('product','Produit',r=>r.product||'–',r=>r.product||'',{pinned:true}),
    {key:'level',title:'État',value:r=>terms[r.level][0],cell(r,td){td.append(F.mark(terms[r.level][0],terms[r.level][1]))}},
    node('until','Fin',r=>when(r.until),r=>r.until?F.date(r.until):'',{fold:102}),
    node('count','Postes',r=>none(r.count)?'–':num(r.count),r=>none(r.count)?'':String(r.count))]),
    ...(d.rows.some(r=>!r.active)?[el('p','',F.plural(d.rows.filter(r=>!r.active).length,'licence')+' sans activation indiquée.')]:[])]:
   [el('p','','Le serveur ne déclare aucune licence.')]],
  ['cabs','CAB manquants','Date du catalogue Windows Update et fichiers que le serveur n’a pas encore. Aucun téléchargement n’est lancé.',d=>{
   const c=d.catalog,m=d.missing,refused='Lecture refusée',out=s=>s==='denied'?refused:'Non proposé par ce serveur';
   const rows=[['Fichiers CAB manquants',m.state==='ok'?num(m.count):out(m.state)]];
   if(c.state!=='ok')rows.push(['Catalogue',out(c.state)]);
   else{
    rows.push(['Catalogue du',c.at?when(c.at):c.absent?'Absent du serveur':null],['Taille',none(c.size)?null:F.bytes(c.size)]);
    if(c.partial)rows.push(['Fichier incomplet',F.sentence(el('span'),F.dateNode(c.partial),none(c.partialSize)?'':F.bytes(c.partialSize))])
   }
   return [facts(...rows),...(c.partial?[el('p','','Un téléchargement est en cours ou s’est interrompu sur le serveur.')]:[])]
  }],
  ['sync','Synchronisation des dépôts','Version du fichier que les dépôts secondaires recopient. Aucune synchronisation n’est lancée.',d=>[
   facts(['Version sur le serveur',d.file===false?'Aucun fichier de synchronisation':none(d.version)?null:num(d.version)],
    ['Synchronisation en cours',none(d.running)?null:d.running?'Oui':'Non'],...(none(d.progress)?[]:[['Avancement',num(d.progress)+' %']])),
   el('p','','WAPT ne dit pas ici si chaque dépôt secondaire est à jour.')]],
  ['settings','Paramètres globaux','Options générales du serveur. « – » signifie que WAPT ne donne pas la valeur.',d=>[facts(...d.rows.map(r=>[r.label,r.value]))]],
  ['logons','Connexions refusées','Demandes que le serveur n’a pas pu identifier, sur les dernières 24 heures.',d=>[
   ...(d.rows.length?[table('Connexions refusées',d.rows,[node('user','Compte',r=>r.user||'Sans nom',r=>r.user||'Sans nom',{pinned:true}),
     node('count','Refus',r=>num(r.count),r=>String(r.count)),node('last','Dernier',r=>when(r.last),r=>F.date(r.last))])]:
    [el('p','',d.limited||d.undated?'Aucune ligne datée des dernières 24 heures.':'Aucun refus dans les dernières 24 heures.')]),
   ...(d.limited?[el('p','','Le serveur n’a rendu que les 200 refus les plus récents. Il y en a peut-être d’autres.')]:[]),
   ...(d.undated?[el('p','',F.plural(d.undated,'refus','refus')+' sans date lisible, à part.')]:[])]],
  ['admins','Administrateurs WAPT','Comptes nominatifs qui portent directement le droit d’administration.',d=>[
   facts(['Sans date d’expiration',num(d.lasting)],['Avec une échéance',num(d.dated)],['Expirés',num(d.expired)],...(d.unknown?[['Échéance inconnue',num(d.unknown)]]:[])),
   ...(d.lasting<2?[F.mark(d.lasting?'Un seul administrateur sans expiration':'Aucun administrateur sans expiration','warn')]:[]),
   ...(d.rows.length?[table('Administrateurs WAPT',d.rows,[node('name','Compte',r=>r.name,r=>r.name,{pinned:true}),
    {key:'level',title:'Échéance',value:r=>lasting[r.level][0],cell(r,td){td.append(F.mark(lasting[r.level][0],lasting[r.level][1]));if(r.until)td.append(' ',F.dateNode(r.until))}}])]:[]),
   ...(d.generic?[el('p','',F.plural(d.generic,'règle générique ou sans compte, non comptée','règles génériques ou sans compte, non comptées')+'.')]:[]),
   ...(d.roles?[el('p','',F.plural(d.roles,'rôle porte','rôles portent')+' aussi ce droit. WAPT 2.7 ne le transmet pas aux comptes.')]:[])]]
 ].map(([key,title,help,draw])=>{
  const c={key,title,draw,state:''},body=box('stack',el('p','',help)),note=box('');
  c.stamp=el('small');c.button=btn('Lire',()=>read([c]),'outline');c.button.setAttribute('aria-label','Lire · '+title);
  c.node=box('srv-card',box('between',el('h3','',title),c.button),c.stamp,body,note);c.node.dataset.card=key;c.node.setAttribute('role','group');c.node.setAttribute('aria-label',title);
  c.reset=()=>{c.state='';body.replaceChildren(el('p','',help));note.replaceChildren();c.stamp.replaceChildren();c.button.textContent='Lire';c.node.hidden=false};
  c.show=d=>{
   c.state=d.state;note.replaceChildren();c.node.hidden=d.state==='denied';
   body.replaceChildren(...(d.state==='ok'?draw(d):d.state==='absent'?[el('p','','Cette version de WAPT ne propose pas ce contrôle.')]:[]));
   c.stamp.replaceChildren(F.readNode(Date.now()));c.button.textContent='Relire'
  };
  c.fail=text=>window.wxCoupure.failure(note,text,()=>read([c]));
  return c
 });
 const deck=box('sv-cards',...cards.map(c=>c.node)),refused=box('note'),all=btn('Tout lire',()=>read(cards),'sv-all');all.id='sv-all';
 const controls=box('card stack',box('between',el('h2','','Contrôles du serveur'),all),el('p','','Lecture à la demande. Rien n’est modifié, synchronisé ni téléchargé.'),refused,deck);controls.id='sv-cards';
 let running=0;
 function settle(){
  const off=cards.filter(c=>c.state==='denied');
  refused.hidden=!off.length;refused.replaceChildren();
  if(off.length)refused.append(el('span','','WAPT a refusé : '+off.map(c=>c.title).join(', ')+'. Le droit manque à votre compte, ou la fonction est arrêtée sur le serveur. '),btn('Réessayer',()=>read(off),'link'));
  if(off.length){const go=btn('Opérations hors de mes droits',()=>window.wxOperations?.open({mine:'no'}),'link');go.classList.add('rights-link');refused.append(' ',go)}
  for(const b of [all,...cards.map(c=>c.button)]){b.disabled=!!running;b.dataset.why='Une lecture est en cours.'}
 }
 const ask=card=>new Promise((done,fail)=>{
  const mine=session,gone=()=>fail(null);
  const sent=send('Api',{op:'serverCard',arg:card},{direct:true,quiet:true,own:true,drop:gone,reply(r,asked){
   if(mine!==session)return gone();
   const d=r.data||{},error=clean(d.error||r.error);
   if(r.closed===true||d.closed===true){window.wxSource.expire(r);return fail(error||'Session interrompue. Reconnectez-vous.')}
   if(asked?.stopping)return gone();
   if(r.ok&&!error&&d.card===card)done(d);else fail(error||'Lecture impossible.')
  }});
  if(!sent)fail('La lecture n’a pas pu démarrer. Une autre opération est peut-être en cours.')
 });
 // Une seule lecture à la fois. Arrêter ou perdre la session abandonne la suite.
 async function read(list){
  if(running)return;
  if(!inventory){window.wxNotice?.('Connectez-vous à WAPT avant de lire ces contrôles.','warn');return}
  const mine=running=++turn;settle();
  try{
   for(const c of list){
    let error='';const d=await ask(c.key).catch(e=>{error=e});
    if(running!==mine)return;
    if(d)c.show(d);else if(error===null)break;else c.fail(String(error));
    if(!inventory)break
   }
  }finally{if(running===mine){running=0;settle()}}
 }
 let turn=0;
 function wipe(){running=0;for(const c of cards)c.reset();settle()}
 settle();
 root.append(css,canBox,box('card sv-banner',box('between',el('h2','','Informations du serveur WAPT'),load),status,tiles,checks),controls,
  box('card',box('between',el('h2','','Annuaire du parc'),caption),box('between',box('segment',sites,ous),search),summary,rows,pager));
 function tile(label,val){const n=el('strong');n.append(val||'Non fourni');return box('sv-tile',el('span','caps',label),n)}
 function render(){
  const health=info?.health||{};
  wxFormat.sentence(status,...(info?[info.server,info.stamp&&wxFormat.dateNode(info.stamp),info.warning]:
   ['Consultez les versions du serveur et de l’agent publié, puis les sites et les unités d’organisation connus de WAPT.']));
  tiles.hidden=checks.hidden=!info;tiles.replaceChildren();checks.replaceChildren();
  if(info){
   tiles.append(tile('Serveur WAPT',health.version),tile('Agent publié',health.agent),tile('Heure du serveur',health.date&&wxFormat.dateNode(health.date)));
   for(const c of info.checks||[])checks.append(wxFormat.mark(c.name+' · '+c.status,c.status==='OK'?'ok':'warn'))
  }
  draw()
 }
 function refresh(){
  if(!window.wxSource?.server){status.textContent='Connexion WAPT indisponible.';return}
  const current=session;
  window.wxSource.server(data=>{if(current===session){info=data;page=1;render()}})
 }
 function choose(field){key=field;search.value='';page=1;draw()}
 function draw(){
  const site=key==='site',all=inventory?.hosts||[],filter=norm(search.value),groups=new Map();
  sites.setAttribute('aria-pressed',String(site));ous.setAttribute('aria-pressed',String(!site));
  wxFormat.sentence(caption,...(inventory?[fmt(all.length)+' fiches WAPT',inventory.stamp&&wxFormat.dateNode(inventory.stamp)]:['Inventaire non chargé']));
  function add(name,h){
   const label=clean(name),id=lower(label);
   if(!label||!norm(label).includes(filter))return;
   if(!groups.has(id))groups.set(id,{label,count:0,hosts:[]});
   if(h){const group=groups.get(id);group.count++;group.hosts.push(h)}
  }
  for(const name of (site?info?.sites:info?.ous)||[])add(name);
  for(const h of all)add(h[key],h);
  const items=[...groups.values()].sort((a,b)=>b.count-a.count||a.label.localeCompare(b.label,'fr-FR',{numeric:true}));
  const missing=all.reduce((n,h)=>n+(!clean(h[key])?1:0),0);
  summary.textContent=(items.length?fmt(items.length)+(items.length>1?' groupes':' groupe'):(filter?'Aucune correspondance.':'Aucune donnée disponible.'))+
   (missing?' · '+fmt(missing)+(site?' fiches sans site':' fiches sans unité'):'')+
   (inventory?' · Comptage limité aux fiches visibles dans le parc chargé.':'');
  rows.replaceChildren();rows.scrollTop=0;pager.replaceChildren();
  const last=Math.max(1,Math.ceil(items.length/50));page=Math.min(page,last);
  for(const g of items.slice((page-1)*50,page*50)){
   const row=box('sv-row',el('strong','',g.label),el('span','tag blue',inventory?fmt(g.count)+(g.count>1?' fiches':' fiche'):'Non compté'));
   row.dataset.object=JSON.stringify(site?{on:'site',name:g.label,ad:g.label}:{on:'ou',dn:g.label});
   if(g.hosts.length)row.append(btn('Afficher dans Postes',()=>window.wxPostes?.focus(g.hosts,(site?'Site AD · ':'Unité · ')+g.label)));
   rows.append(row)
  }
  window.wxActions?.rove(rows);
  pager.hidden=last<=1;
  if(last>1){
   const prev=btn('Précédent',()=>{page--;draw()}),next=btn('Suivant',()=>{page++;draw()});
   prev.disabled=page===1;next.disabled=page===last;
   pager.append(prev,el('small','','Page '+fmt(page)+' sur '+fmt(last)),next)
  }
 }
 function clear(){inventory=info=null;page=1;search.value='';render()}
 window.addEventListener('wxData',e=>{inventory=e.detail;page=1;draw();drawCan()});
 window.addEventListener('wxClear',()=>{session++;clear();wipe();drawCan()});
 window.addEventListener('wxLogout',()=>{session++;key='site';clear();wipe();drawCan()});
 render();drawCan()
})();
