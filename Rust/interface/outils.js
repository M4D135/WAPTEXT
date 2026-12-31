;(()=>{
 'use strict';
 // Panneaux de la Boîte à outils pour un seul poste : lectures à la demande, aide à distance et
 // demandes au serveur WAPT. Rust lit, décide, fait confirmer et relit. Ici, seulement l’affichage.
 const P=window.wxPanneau,C=window.wxControle,F=window.wxFormat;
 document.head.append(el('style','',[
  '.pn .tag.bad{color:var(--danger);background:var(--wx-red,#ffe8ef)}#pn-quickCheck .pn-list{max-height:none}',
  '.pn .pn-line{display:flex;flex-wrap:wrap;align-items:center;gap:8px 12px}',
  '.pn-list td small{display:block;color:var(--secondary)}',
  '.pn .pn-cols{display:grid;grid-template-columns:repeat(auto-fit,minmax(250px,1fr));gap:9px}',
  '.pn .pn-cols ul{margin:4px 0 0;padding-left:18px}.pn .pn-cols h3{margin:0;font-size:13px}',
  '.pn .pn-cols>div{padding:10px 12px;border-radius:12px;background:var(--wx-soft)}'
 ].join('\n')));
 const TONE={ok:'ok',warn:'warn',bad:'bad',info:'blue',better:'ok',worse:'bad',moved:'blue'};
 const pill=(state,text)=>el('span',('tag '+(TONE[state]||'')).trim(),text);
 const clean=v=>v==null?'':String(v).trim();
 const hour=at=>Number.isFinite(at)?new Date(at).toLocaleTimeString('fr-FR',{hour:'2-digit',minute:'2-digit'}):'–';
 const when=raw=>raw==null||raw===''?'':F.dateNode(raw);
 const small=text=>el('small','',text),bar=(...nodes)=>{const n=el('div','actions');n.append(...nodes);return n};
 const pair=(main,...under)=>{const box=el('div');box.append(main,...under.filter(Boolean).map(t=>t instanceof Node?t:small(t)));return box};

 // La fiche WAPT du poste affiché, si elle est la seule à porter ce nom.
 const record=()=>{const found=window.wxSource?.findHost?.()||[];return found.length===1&&window.wxSource.hostIndex(found[0])>=0?found[0]:null};
 const blocked=()=>!window.wxSource?.current()?'Chargez d’abord le parc.':!pc()?'Indiquez d’abord un poste en haut de la fenêtre.':
  record()?'':'Sélectionnez une seule fiche WAPT avec un UUID unique.';
 const order=more=>{const h=record();return h&&{...more,uuid:h.uuid,revision:window.wxSource.current().revision}};
 // Lecture WAPT d’une fiche. Sans fiche sûre, rien ne part et la raison s’affiche.
 const sheet=op=>()=>{const h=record();if(h)return {op,arg:h.uuid,revision:window.wxSource.current().revision};notice(blocked(),'warn');return null};
 // Relire ce que WAPT sait de la fiche. `done(data,raison)` ne sert que si le même poste est encore affiché.
 function review(op,prompt,done){
  const params=sheet(op)(),host=pc();if(!params)return false;
  return send('Api',params,{direct:true,prompt,reply(r){
   if(P.closed('Api',r))return;
   if(host!==pc())return notice('La cible a changé pendant la lecture. Résultat écarté.','warn');
   const why=r.ok?clean(r.data?.error):clean(r.error)||'Lecture interrompue.';
   if(why)notice(why,'error');done(why?{}:r.data||{},why)
  }})
 }
 // Le nom mène à une adresse que l’inventaire ne connaît pas : un autre poste a pu la reprendre.
 function elsewhere(text){
  const known=clean(record()?.ip),found=clean(text).split('·').map(clean).filter(a=>/^[\da-f]*[.:][\da-f.:]+$/i.test(a));
  return window.wxMesures.strays(known,found)?'L’adresse '+found.join(', ')+' n’est pas celle de l’inventaire WAPT ('+known+'). Vérifiez qu’il s’agit du bon poste.':''
 }
 // `done(ping,raison,doute)`. Un silence, un nom introuvable ou une autre adresse ne paraît pas réussi.
 function network(done){
  const host=pc();if(!host){notice('Renseignez le poste en haut de la fenêtre.','warn');return}
  send('Network',{target:host},{direct:true,prompt:'Test du réseau de '+host+'…',reply(r){
   if(host!==pc())return;
   const {DNS,Ping,Warning}=r.ok&&r.data||{},ping=r.ok?clean(Ping)||'Sans réponse':'',why=r.ok?'':clean(r.error)||'Lecture interrompue.';
   const doubt=elsewhere(DNS)||clean(Warning);
   notice(why||['Ping de '+host+' : '+ping+'.',doubt].filter(Boolean).join(' '),why?'error':doubt||!/ ms$/.test(ping)?'warn':'ok');done(ping,why,doubt)
  }})
 }
 const reach=h=>F.state(h?.reachable,'reach').text;
 const identity=h=>[['Poste',h?.name],['Nom DNS',h?.fqdn],['Dernier contact WAPT',when(h?.contact)],['Joignable au dernier relevé',h?reach(h):'']];

 // Six lectures dans le même ordre. La lecture précédente et un poste sain du même modèle restent à côté.
 const book=C.book();
 window.addEventListener('wxCredentialsChanged',()=>book.clear());
 const MARKS=[['ok','Vérifié','shield'],['todo','À revoir','alert']];
 let withIP=false;
 function checkup(item,body){
  const diff=C.compare(item.previous,item.current),model=book.reference(item.host),verdict=C.verdict(item.current);
  const value=r=>r?pair(clean(r.text)||'–',hour(r.at)):'';
  // Windows a relu le nom du poste, ou n’a rien dit. Sans lui, le ping seul ne prouve pas quel poste répond.
  const rows=item.current.rows,doubt=rows.every(r=>r.key==='ping'||r.state==='unknown')?elsewhere(rows.find(r=>r.key==='ping')?.text):'';
  const columns=[{title:'Contrôle',cell:r=>r.after?.title||r.before?.title},
   {title:'État',cell:r=>pill(r.after?.state,C.STATES[r.after?.state]||C.STATES.unknown)},{title:'Résultat',cell:r=>value(r.after)}];
  if(item.previous)columns.push({title:'Lecture précédente',cell:r=>value(r.before)},{title:'Changement',cell:r=>r.change?pill(r.change.kind,r.change.text):''});
  if(model)columns.push({title:'Même modèle · '+model.host.name,cell:r=>value(model.current.rows.find(x=>x.key===r.key))});
  const line=el('div','pn-line'),marks=el('div','actions'),ip=el('input'),label=el('label');
  line.append(pill(verdict.state,verdict.text));if(diff.text)line.append(small(diff.text));
  for(const [key,text,img] of MARKS){
   const b=button(text,img,'soft',()=>{book.mark(item.host,item.note===key?'':key);body.replaceChildren();checkup(item,body);$('qc-'+key).focus()});
   b.type='button';b.id='qc-'+key;b.setAttribute('aria-pressed',String(item.note===key));marks.append(b)
  }
  label.className='check';ip.type='checkbox';ip.id='qc-address';ip.checked=withIP;ip.onchange=()=>{withIP=ip.checked};label.append(ip,' Avec l’adresse IP');
  const copy=button('Copier pour un ticket','copy','outline',()=>send('Copy',{text:C.text(item,{address:withIP})+(doubt&&'\n'+(withIP?doubt:'L’adresse qui répond n’est pas celle de l’inventaire WAPT.'))},{prompt:'Copie du contrôle…'}));
  copy.type='button';copy.id='qc-copy';marks.append(copy,label);
  body.append(line,...(doubt?[el('div','note warning',doubt)]:[]),P.list({caption:'Contrôle rapide de '+item.host.name,columns,rows:diff.rows}),marks,
   small('La marque et les lectures restent dans cette fenêtre jusqu’à sa fermeture.'))
 }
 P.add({id:'quickCheck',title:'Contrôle rapide',icon:'scan',feature:'quickCheck',action:'QuickCheck',label:'Lancer le contrôle',menu:true,group:'Outils du poste',
  help:'Lit dans l’ordre la réponse au ping, le service WAPT, les disques, la mémoire, l’horloge et le dernier démarrage. Une lecture refusée reste inconnue.',
  words:['diagnostic','état','santé','ping','disque','mémoire','horloge'],
  done:data=>['Contrôle rapide · '+C.verdict(data).text+'.',C.verdict(data).state==='ok'?'ok':'warn'],
  lost:data=>(data.rows||[]).every(r=>r.key==='ping'||r.state==='unknown'),
  draw(data,body,p){const h=record(),item=book.add({uuid:h?.uuid,name:h?.name||p.host},data);if(item)checkup(item,body);else body.append(el('p','','Réponse incomplète. Relancez le contrôle.'))}});

 // Pilotes graphiques lus dans cette fenêtre. Un écart ne dit pas quelle version est la bonne.
 const seen=new Map(),kind=g=>(clean(g.maker)+'\n'+clean(g.model)).toLowerCase();
 function graphics(host,g){
  if(!g||!Array.isArray(g.cards)||!g.cards.length)return null;
  const key=host.toLowerCase(),twins=clean(g.model)?[...seen].filter(([k,v])=>k!==key&&kind(v)===kind(g)).map(([,v])=>v):[];
  seen.delete(key);seen.set(key,{...g,host:record()?.name||host.split('.')[0],at:Date.now()});while(seen.size>200)seen.delete(seen.keys().next().value);
  const compare=card=>{
   const read=twins.flatMap(v=>v.cards.filter(c=>c.name===card.name&&c.version).map(c=>({host:v.host,at:v.at,version:c.version})));
   if(!card.version||!read.length)return '';
   const other=read.filter(c=>c.version!==card.version);
   return other.length?pair(pill('warn','Écart'),...other.slice(0,5).map(c=>c.host+' · '+c.version+' · lu à '+hour(c.at))):pill('ok','Même version sur '+F.plural(read.length,'autre poste','autres postes'))
  };
  return P.list({caption:'Pilote graphique par carte',rows:g.cards,columns:[{title:'Carte graphique',cell:c=>c.name},{title:'Version du pilote',cell:c=>c.version},
   {title:'Postes du même modèle déjà lus',cell:compare}]})
 }
 window.addEventListener('wxCredentialsChanged',()=>seen.clear());

 // Ce que le serveur WAPT utiliserait pour réveiller ce poste. Un refus se lit autrement qu’une liste vide.
 function routes(data){
  const nets=data?.broadcast?Object.entries(data.broadcast):null;
  return [nets?P.list({caption:'Adresses de réveil connues du serveur',rows:nets,empty:'Le serveur ne connaît aucune adresse de réveil pour ce poste.',
    columns:[{title:'Réseau visé',cell:r=>r[0]},{title:'Adresse MAC',cell:r=>r[1].join(', ')}]}):el('div','note warning','Adresses non lues. '+clean(data?.broadcastError)),
   small(Array.isArray(data?.relays)?data.relays.length?'Relais de réveil connectés : '+data.relays.join(', ')+'.':'Aucun relais de réveil connecté. Le serveur envoie lui-même.':'Relais de réveil non lus. '+clean(data?.relaysError))]
 }
 window.wxOutils=Object.freeze({graphics,routes,record,blocked,review,network});

 const VERDICT={ok:'Bon',warn:'À vérifier',bad:'En défaut',info:'Relevé'};
 // Avec un état inconnu, la valeur dit pourquoi : « Mode passif », « Non réglé sur le poste ». Elle reste en petit.
 const reason=value=>clean(value)==='Inconnu'?'':clean(value);
 P.add({id:'protection',title:'Protection',icon:'shield',feature:'protection',action:'Protection',label:'Lire la protection',auto:false,
  help:'Lit l’antivirus Windows, ses signatures, le chiffrement, le pare-feu et le Bureau à distance. Ne change aucune protection.',
  words:['defender','antivirus','bitlocker','chiffrement','pare-feu','signatures'],
  done:data=>data.unread?['Protection lue en partie. Ce qui manque reste inconnu.','warn']:'Protection lue.',
  lost:data=>(data.lines||[]).every(r=>r.state==='unknown'),
  draw(data,body){
   if(!data){body.append(window.wxVide({title:'Aucune protection lue',text:'La lecture part seulement quand vous la lancez.',image:'shield'}));return}
   const rows=Array.isArray(data.lines)?data.lines:[],lost=rows.filter(r=>!VERDICT[r.state]).length;
   if(lost)body.append(el('div','note warning',lost<2?'Une lecture manque. Elle reste inconnue.':lost+' lectures manquent. Elles restent inconnues.'));
   body.append(P.list({caption:'État de la protection',rows,empty:'Aucune réponse.',columns:[{title:'Protection',cell:r=>r.title},
    {title:'État',cell:r=>pill(r.state,VERDICT[r.state]||'Inconnu')},{title:'Lecture',cell:r=>VERDICT[r.state]?pair(clean(r.value)||'–',r.detail):pair('–',reason(r.value),r.detail)}]}))
  }});

 P.add({id:'oldProfiles',title:'Vieux profils',icon:'user',feature:'oldProfiles',action:'Profiles',label:'Lire les profils',
  help:'Liste les profils Windows de ce poste et leur dernière utilisation. Lecture seule : aucun profil n’est supprimé.',
  words:['profil','utilisateur','temporaire','ancien'],
  draw(data,body){
   const n=v=>Number.isFinite(v)?F.number(v):'',state=r=>{
    const box=el('span','pn-line');
    if(r.loaded)box.append(pill('info','Ouvert'));if(r.temporary)box.append(pill('warn','Temporaire'));if(r.damaged)box.append(pill('warn','Endommagé'));
    if(r.old)box.append(pill('','Ancien'));return box.childElementCount?box:r.loaded===false?'Fermé':''
   };
   body.append(P.facts([['Profils',n(data.total)],['Ouverts en ce moment',n(data.loaded)],['Temporaires',n(data.temporary)],['Sans usage depuis '+(data.limit||90)+' jours',n(data.old)]]),
    // Un profil temporaire ou endommagé passe avant les plus anciens.
    P.list({caption:'Profils Windows',rows:[...data.rows||[]].sort((a,b)=>!!(b.temporary||b.damaged)-!!(a.temporary||a.damaged)),empty:'Aucun profil lu.',columns:[{title:'Profil',cell:r=>r.name},
     {title:'Dernière utilisation',cell:r=>when(r.used)},{title:'État',cell:state}]}))
  }});

 P.add({id:'crashes',title:'Plantages',icon:'alert',feature:'crashes',action:'Crashes',label:'Lire les plantages',
  help:'Compte les applications qui ont planté ou cessé de répondre depuis sept jours, d’après le journal de Windows.',
  words:['application','erreur','blocage','plante'],
  draw(data,body){
   body.append(P.list({caption:'Plantages depuis '+(data.days||7)+' jours',rows:data.rows||[],empty:data.warning?'La lecture est incomplète. Aucun plantage dans ce qui a été lu.':'Aucun plantage dans le journal depuis '+(data.days||7)+' jours.',
    columns:[{title:'Application',cell:r=>r.name},{title:'Nature',cell:r=>r.kind==='hang'?'Ne répond plus':'Plantage'},{title:'Nombre',num:true,cell:r=>F.number(r.count)},
     {title:'Dernière fois',cell:r=>when(r.last)},{title:'Version',cell:r=>r.version},{title:'Module en cause',cell:r=>r.module}]}))
  }});

 // L’outil de Windows s’ouvre avec le seul nom du poste. Aucune identité ne passe par cette page.
 const remote=(id,action,title,icon,label,help,words,menu)=>P.add({id,title,icon,feature:id,help,words,menu,...(menu&&{group:'Outils du poste'}),reads:false,
  draw(_,body,p){
   const h=record();
   body.append(P.facts([...identity(h),['Utilisateur relevé',h?.user]]),bar(P.write(label,icon,()=>p.act(action,order()),{reason:blocked(),cls:''})))
  }});
 const helpers=[
  remote('remoteAssist','RemoteAssist','Assistance à distance','user','Proposer l’assistance',
   'Ouvre l’assistance de Windows pour ce poste. La personne voit la demande, puis l’accepte ou la refuse. WAPTEXT ne garde rien.',['assister','aide','prise en main'],false),
  remote('remoteDesktop','RemoteDesktop','Bureau à distance','monitor','Ouvrir le Bureau à distance',
   'Ouvre la connexion de Windows avec le nom de ce poste. Windows demande l’identité. WAPTEXT n’en saisit aucune et ne garde rien.',['rdp','mstsc','session','connexion'],true)
 ];

 // Une demande part une fois. Refus, doute et envoi se lisent différemment, sans nouvel essai automatique.
 // La trace suit le poste : revenir sur sa fiche la montre encore.
 function trace(label){
  const marks=new Map(),put=mark=>marks.set(pc().toLowerCase(),{at:Date.now(),revision:window.wxSource.current()?.revision,...mark});
  window.addEventListener('wxLogout',()=>marks.clear());
  return {
   get:()=>marks.get(pc().toLowerCase()),
   done:d=>put({text:clean(d.message)||'Demande transmise.',tone:d.verified?'ok':'warn',state:d.verified?'Vérifié':'À vérifier'}),
   // Rien n’est parti : la trace précédente reste vraie. Un refus du serveur ne donne aucun résultat.
   failed(r){if(r.effect==='uncertain')put({text:clean(r.error),tone:'warn',state:'À vérifier'});else if(r.effect==='refused')put({text:clean(r.error),tone:'',state:'–'})},
   node(){const line=el('div','pn-line'),mark=this.get();line.append(small(label),mark?pill(mark.tone,mark.state):el('span','','–'));if(mark)line.append(small(hour(mark.at)+' · '+mark.text));return line}
  }
 }

 const woken=trace('Dernier réveil demandé :');
 let after=null;
 const waking=P.add({id:'wake',title:'Réveiller le poste',icon:'power',feature:['wake','wakeInfo'],action:'Api',params:sheet('wakeInfo'),label:'Lire les adresses de réveil',
  help:'Lit les adresses que le serveur WAPT utiliserait, puis demande un seul réveil. Le serveur ne dit pas si le poste a démarré : relisez-le ensuite.',
  words:['wol','wake on lan','allumer','démarrer'],
  draw(data,body,p){
   const h=record(),nets=data?.broadcast?Object.entries(data.broadcast):null;
   const why=blocked()||(!nets?'Adresses de réveil non lues. Rien ne peut partir.':!nets.length?'Le serveur ne connaît aucune adresse de réveil pour ce poste.':'');
   body.append(P.facts(identity(h)),...routes(data));
   const actions=bar(P.write('Réveiller le poste…','power',()=>p.act('Admin',order({op:'wake'}),{prompt:'Préparation du réveil…',after(d){woken.done(d);after=null;p.redraw()},failed(r){woken.failed(r);p.redraw()}}),{reason:why,cls:''}));
   const again=button('Relire le poste','rotate','outline',()=>reread(p));again.type='button';again.id='wakeRead';actions.append(again);
   body.append(actions,woken.node());
   if(after?.host===p.host)body.append(P.facts([['Réponse au ping',after.ping,after.pingAt],['Dernier contact WAPT',when(after.contact),after.contactAt]]))
  }});
 // Deux lectures indépendantes : le poste répond parfois avant que son agent recontacte le serveur.
 function reread(p){
  const host=p.host,put=change=>{if(p.data&&p.host===host){after={...after?.host===host?after:{},host,...change};p.redraw()}};
  if(locked())return;
  if(!record())return notice(blocked(),'warn');
  const on=window.wxFeatures?.can('Inventaire')!==false;
  put({ping:'',pingAt:'Lecture en cours…',contact:'',contactAt:on?'Lecture en cours…':'L’inventaire WAPT est coupé dans les réglages.'});
  // Les deux réponses arrivent en bas du panneau, souvent sous l’écran.
  p.body.lastElementChild.scrollIntoView({block:'nearest'});
  const contact=()=>on&&review('inventory','Dernier contact WAPT de '+host+'…',(data,why)=>put({contact:data.contact,contactAt:why||'lu à '+hour(Date.now())}));
  network((ping,why,doubt)=>{put({ping,pingAt:why||[hour(Date.now()),doubt].filter(Boolean).join(' · ')});if(on&&!asked)contact()});
  // Une lecture à la fois dans les réglages : le contact attend la fin du ping.
  const asked=contact()
 }

 // Dans Actions à distance, une seule fiche cochée mène au même panneau. Rien ne part de là.
 const single=()=>{const hosts=window.wxAdmin?.targets?.()||[];return hosts.length===1?hosts[0]:null};
 const shortcut=button('Réveiller le poste…','power','outline',()=>{const h=single();if(h)P.open('wake',h)});
 shortcut.type='button';shortcut.id='deployWake';$('deploiement').querySelector('.pa-hero .between').append(shortcut);
 const offer=()=>{shortcut.hidden=!single()||!P.panels().includes('wake')};offer();
 for(const event of ['wxSelection','wxData','wxClear','wxFeaturesChanged'])window.addEventListener(event,()=>queueMicrotask(offer));

 const scanned=trace('Dernière recherche demandée :');
 const waiting=r=>F.state(r.status,'update').tone==='run';
 const scanning=P.add({id:'wuaScan',title:'Recherche Windows Update',icon:'windows',feature:['wuaScan','updates'],action:'Api',params:sheet('updates'),label:'Relire les correctifs',gesture:'Demander une recherche Windows Update…',
  help:'Montre les correctifs connus du serveur WAPT, puis demande à l’agent une seule recherche. Relisez les correctifs quelques minutes après.',blank:true,
  words:['wua','scan','correctif','mise à jour'],
  done:data=>F.plural((data.packages||[]).length,'correctif')+' au relevé WAPT.',
  draw(data,body,p){
   const rows=data?.packages,h=record(),left=rows?.filter(waiting);
   body.append(P.facts([...identity(h).slice(0,1),['Joignable au dernier relevé',h?reach(h):''],['Correctifs relevés',rows?F.number(rows.length):''],['En attente d’installation',rows?.some(r=>clean(r.status))?F.number(left.length):'']]),
    bar(P.write('Demander une recherche…','windows',()=>p.act('Admin',order({op:'wuaScan'}),{prompt:'Préparation de la recherche…',after(d){scanned.done(d);p.redraw()},failed(r){scanned.failed(r);p.redraw()}}),{reason:blocked(),cls:''})),scanned.node());
   if(rows?.length>200)body.append(small('Les 200 premiers sur '+F.number(rows.length)+' sont affichés, ceux en attente d’abord.'));
   if(rows)body.append(P.list({caption:'Correctifs Windows',rows:[...left,...rows.filter(r=>!waiting(r))].slice(0,200),empty:'Aucun correctif au relevé WAPT.',
    columns:[{title:'Correctif',cell:r=>r.name},{title:'Numéro',cell:r=>r.version},{title:'État',cell:r=>clean(r.status)?F.stateNode(r.status,'update'):''}]}))
  }});

 // Retrait d’une fiche disparue : copie d’abord, aperçu, nom à recopier, relecture.
 const removed=trace('Dernier retrait demandé :'),LIFE=600000;
 let saved=null,aged=0;
 // Rust n’accepte plus une copie de dix minutes. Le bouton se grise au même moment.
 const keep=copy=>{clearTimeout(aged);saved=copy;if(copy)aged=setTimeout(()=>removing.redraw(),LIFE)};
 const removing=P.add({id:'removeHost',title:'Retirer la fiche',icon:'trash',feature:'removeHost',reads:false,danger:true,gesture:'Retirer la fiche de WAPT…',
  help:'Pour un poste disparu depuis longtemps. Enregistrez d’abord la copie de sa fiche, puis confirmez en recopiant son nom.',
  words:['supprimer','disparu','perdu','sortie'],
  draw(_,body,p){
   const h=record(),mine=saved&&h&&saved.uuid===h.uuid,ready=mine&&Date.now()-saved.at<LIFE,part=(title,lines)=>{const box=el('div'),ul=el('ul');ul.append(...lines.map(t=>el('li','',t)));box.append(el('h3','',title),ul);return box},two=el('div','pn-cols');
   two.append(part('Ce qui est effacé',['La fiche du poste sur le serveur WAPT.','Son inventaire, ses logiciels et son historique.','Son certificat peut être révoqué par le serveur.']),
    part('Ce qui ne change pas',['Le compte du poste dans l’annuaire.','Le paquet propre au poste dans le dépôt.','Le poste lui-même. Il peut réapparaître s’il s’enregistre de nouveau.']));
   body.append(P.facts([...identity(h).slice(0,3),['Identifiant',h?.uuid]]),two);
   // Un nouveau relevé tranche : un poste revenu a de nouveau une fiche.
   const last=removed.get(),gone=last?.tone==='ok'&&last.revision===window.wxSource.current()?.revision?'Fiche déjà retirée. Actualisez le parc.':'';
   const actions=bar(P.write('1. Enregistrer la copie…','download',()=>p.act('Admin',order({op:'HostCopy'}),{prompt:'Lecture de la fiche avant copie…',after(){keep({uuid:h.uuid,at:Date.now()});p.redraw()},failed(){keep(null);p.redraw()}}),{reason:blocked()||gone}),
    P.write('2. Retirer la fiche…','trash',()=>p.act('Admin',order({op:'removeHost'}),{prompt:'Préparation du retrait…',after(d){keep(null);removed.done(d);p.redraw()},failed(r){if(r.effect!=='none')keep(null);removed.failed(r);p.redraw()}}),
     {reason:blocked()||gone||(ready?'':mine?'La copie de '+hour(saved.at)+' a plus de dix minutes. Enregistrez-la de nouveau.':'Enregistrez d’abord la copie de cette fiche.'),cls:'danger'}));
   if(gone){const b=button('Actualiser le parc','rotate','outline',()=>window.wxSource.hosts(()=>{},true));b.type='button';actions.append(b)}
   if(ready)actions.append(small('Copie enregistrée à '+hour(saved.at)+'. Elle vaut dix minutes.'));
   body.append(actions,removed.node())
  }});

 // Un nouveau relevé, ou une session fermée, change ce que ces boutons peuvent viser.
 const fresh=()=>queueMicrotask(()=>{for(const p of [...helpers,waking,scanning,removing])p.redraw()});
 for(const event of ['wxData','wxClear'])window.addEventListener(event,fresh);
 // Rust oublie la copie avec la session.
 window.addEventListener('wxLogout',()=>{keep(null);after=null;fresh()});
 window.addEventListener('wxCredentialsChanged',()=>{after=null})
})();
