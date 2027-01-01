;(()=>{
 'use strict';
 // Un logiciel, un correctif ou une valeur d’audit dans tout le parc. Rust choisit les routes et lit
 // le serveur WAPT. Une réponse coupée ou un poste jamais lu reste inconnu, jamais « absent ».
 const root=$('Applications'),L=window.wxLogiciels,K=window.wxCorrectifs,{number,plural,date,readNode}=window.wxFormat;
 if(!root)return;
 const clean=v=>String(v??'').trim(),fold=v=>clean(v).normalize('NFD').replace(/\p{M}/gu,'').toLowerCase();
 const can=key=>window.wxFeatures?.can(key)!==false,key=h=>window.wxUuid.key(h);
 const id=(name,n)=>{n.id='lg'+name;return n};
 const box=(css,...nodes)=>{const n=el('div',css);n.append(...nodes);return n};
 const run=(text,im,fn,css='outline')=>{const b=button(text,im,css,()=>{if(!locked())fn()});b.type='button';return b};
 const field=(name,node)=>{const n=el('label','field');n.append(el('span','',name),node);return n};
 const said=name=>{const n=id(name,el('p','lg-note'));n.setAttribute('role','status');return n};
 const LOT=20,MOST=1000;
 const AUDITS=/*audits*/[
  {id:'secureBoot',title:'Démarrage sécurisé · repères de l’inventaire',note:'Aucune clé confirmée ne donne encore l’état du démarrage sécurisé ni celui des certificats de 2011. Ces repères de l’inventaire aident à trier les modèles et les BIOS anciens, sans rien prouver. Si un paquet d’audit écrit cet état sur vos postes, le choix « Clés présentes » montre sa clé.'},
  {id:'system',title:'Système et démarrage',note:'Dernier relevé envoyé par l’agent, sans contacter les postes.'},
  {id:'battery',title:'Batterie',note:'Un poste fixe n’a pas de batterie : la valeur reste absente.'},
  {id:'keys',title:'Clés présentes, sans leur valeur',note:'Montre quelles sections et quelles clés les postes ont envoyées. Aucune valeur n’est lue.'}
 ]/*audits*/;
 document.head.append(el('style','',[
 '#Applications .card{gap:12px;min-width:0}#Applications .between,.lg-bar{flex-wrap:wrap}.lg-bar{display:flex;gap:8px;align-items:center}.lg-bar input[type=search]{flex:1 1 220px;min-width:0;width:auto}.lg-bar select{width:auto;max-width:100%;flex:0 1 auto}.lg-bar button,.lg-cell button{min-height:31px;padding:6px 11px;font-size:12.5px}',
 '.lg-pane{display:flex;flex-direction:column;gap:11px;min-width:0}.lg-pane[hidden]{display:none}.lg-note{font-size:12.5px;line-height:1.5;margin:0;overflow-wrap:anywhere}.lg-note:empty{display:none}.lg-note.warn{color:var(--wx-warn,#85540a)}.lg-note.bad{color:var(--danger)}.lg-pane h3{font-size:15px;margin:4px 0 0;overflow-wrap:anywhere}',
 '.lg-pane .tw-holder{max-height:var(--lg-height,42vh)}.lg-cell{display:flex;gap:6px;align-items:center}.lg-cell button{min-height:24px;padding:2px 8px;font-size:12px}.lg-fleet{flex:1 1 100%;display:flex;flex-wrap:wrap;gap:6px 10px;align-items:center;font-size:12px;color:var(--secondary)}.lg-fleet button{min-height:26px;padding:3px 9px;font-size:12px}',
 '#lgRule{width:min(620px,calc(100vw - 20px));max-height:calc(100vh - 26px);overflow:auto}#lgRule .dialog-content{padding:18px 22px;gap:12px}#lgRule .lg-two{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(230px,100%),1fr));gap:12px}#lgRule select[multiple]{height:112px;padding:4px}#lgRule .actions{margin-left:auto}'
 ].join('\n')));

 // --- Lectures. Une à la fois. Un résultat gardé suit le relevé affiché, par UUID.
 let snapshot=null,hosts=[],unsafe=[],by=new Map(),going=null,received=null,session=0;
 const buttons=[],notes={};
 function tell(name,text='',tone='',at=0){const n=notes[name];n.replaceChildren(text,...(at?[' ',readNode(at)]:[]));n.className='lg-note'+(tone?' '+tone:'')}
 // Après un refus ou un arrêt, le résultat d’avant reste à l’écran. Il est nommé, avec son heure.
 const older={software:()=>seen&&['« '+seen.name+' »',seen.time],rules:()=>compared&&['la comparaison précédente',compared.time],updates:()=>patch&&[patch.kb,patch.time]};
 function failed(name,e){const old=older[name]?.();tell(name,e.message+(old?' Toujours affiché : '+old[0]+'.':''),e.halted?'warn':'bad',old?.[1])}
 const stopping=()=>going?.stop===true;
 function busy(){
  for(const [go,halt,why] of buttons){
   const off=why?.()||(going?'Une lecture est en cours.':'');
   go.disabled=!!off;if(off)go.dataset.why=off;else delete go.dataset.why;
   halt.hidden=!going||going.owner!==halt;halt.disabled=stopping()
  }
  // Changer de liste pendant la lecture mélangerait deux réponses.
  preset.disabled=going?.owner===halt4;preset.title=preset.disabled?'Une lecture est en cours.':''
 }
 const halted=()=>Object.assign(Error('Lecture arrêtée.'),{halted:true});
 function ask(op,arg){
  return new Promise((resolve,reject)=>{
   if(stopping())return reject(halted());
   const mine=session,job=going;
   const context={direct:true,quiet:true,own:true,drop(){reject(halted())},reply(r,asked){
    if(job)job.context=null;
    if(mine!==session)return reject(halted());
    const data=r.data||{},error=clean(data.error||r.error);
    if(r.closed===true||data.closed===true){window.wxSource.expire(r);return reject(Error(error||'Session interrompue. Reconnectez-vous.'))}
    if(asked?.stopping||job?.stop)return reject(halted());
    if(r.ok&&!error)resolve(data);else reject(Error(error||'Lecture impossible.'))
   }};
   if(job)job.context=context;
   if(!send('Api',{op,...(arg===undefined?{}:{arg})},context))reject(Error('La lecture n’a pas pu démarrer. Une autre opération est peut-être en cours.'))
  })
 }
 async function work(owner,name,fn){
  if(going||!snapshot)return;
  const job=going={owner,stop:false,context:null};busy();
  try{await fn()}catch(e){if(going===job)failed(name,e)}
  finally{if(going===job)going=null;busy()}
 }
 function stop(){if(!going)return;going.stop=true;if(going.context?.rid)window.wxReads.stop(going.context.rid);busy()}
 // Quels postes ont envoyé leurs relevés. Relu avec chaque nouveau relevé du parc.
 async function coverage(){
  if(received?.revision===snapshot.revision)return received;
  const revision=snapshot.revision,d=await ask('fleetRead'),set=list=>Array.isArray(list)?new Set(list):null;
  return received={revision,software:set(d.software),updates:set(d.updates),dates:new Map(Object.entries(d.dates||{})),groups:d.groups?new Map(Object.entries(d.groups)):null,reboot:d.reboot?new Map(Object.entries(d.reboot)):null}
 }
 // Une ligne reçue prouve la lecture du poste. Une réponse coupée ne prouve rien pour les autres.
 const proof=(kind,rows,cut)=>new Set([...!cut&&received?.[kind]||[],...rows.map(r=>r.uuid)]);
 function fleet(data){
  snapshot=data;const {reasons}=data?window.wxUuid.audit(data):{reasons:new Map()};
  by=new Map();unsafe=[];hosts=[];
  for(const host of data?.hosts||[]){
   const lone=!reasons.has(host),h=Object.freeze({uuid:lone?key(host):'',site:clean(host.site),name:clean(host.name)||clean(host.fqdn),host});
   if(lone){hosts.push(h);by.set(h.uuid,h)}else unsafe.push(h)
  }
 }
 function reveal(list,label){
  const got=window.wxPostes?.focus(list.map(h=>h.host),label);
  if(!got)notice('Le relevé a changé. Actualisez le parc avant d’ouvrir ces postes.','warn');
  return got===true
 }
 const store=grid=>()=>send('ExportTable',grid.matrix());
 const table=(name,o)=>window.wxTableau.create({id:'lg.'+name,size:0,...o});
 const link=(list,text,label)=>{const b=run(text,'',()=>reveal(list,label),'outline');b.disabled=!list.length;b.title='Ouvrir dans Postes. Aucun poste n’est coché.';if(!list.length)b.dataset.why='Aucun poste dans ce cas.';return b};
 const act=(min,make)=>({key:'act',title:'Action',act:true,min,value:()=>'',cell:(r,td)=>td.append(box('lg-cell',make(r)))});

 // --- 1. Un logiciel
 const find=id('Software',el('input'));find.type='search';find.maxLength=200;find.placeholder='Nom du logiciel…';find.setAttribute('aria-label','Nom du logiciel');
 const go=id('Find',run('Rechercher','scan',()=>search(find.value),'gradient')),halt=id('FindStop',run('Arrêter','stop',stop));halt.hidden=true;
 find.onkeydown=e=>{if(e.key==='Enter'&&!go.disabled)go.click()};
 notes.software=said('FindNote');
 let seen=null,chosen='';
 const groupsGrid=table('groups',{label:'Logiciels trouvés',sort:{key:'count',order:-1},empty:()=>'Aucun logiciel affiché.',open:r=>pick(r.group.key),columns:[
  {key:'name',title:'Logiciel',value:r=>r.group.name,pinned:true},{key:'versions',title:'Versions',type:'number',value:r=>r.s.versions.length||null,text:r=>r.s.versions.length||'–'},{key:'count',title:'Postes',type:'number',value:r=>r.s.installed},
  {key:'frequent',title:'La plus fréquente',value:r=>r.s.frequent||'–'},{key:'newest',title:'La plus récente',value:r=>r.s.newest||'–'},{key:'behind',title:'En retard',type:'number',value:r=>r.s.newest?r.s.behind.length:null,text:r=>r.s.newest?r.s.behind.length:'–'},
  {key:'unknown',title:'Version inconnue',type:'number',value:r=>r.s.unknown.length},act(74,r=>run('Détail','',()=>pick(r.group.key)))]});
 const versionsGrid=table('versions',{label:'Versions installées',sort:{key:'count',order:-1},empty:()=>'Aucune version lisible.',columns:[
  {key:'version',title:'Version',value:r=>r.version,pinned:true},{key:'count',title:'Postes',type:'number',value:r=>r.hosts.length},{key:'state',title:'Par rapport à la plus récente',value:r=>r.state},
  act(150,r=>link(r.hosts,'Ouvrir dans Postes',r.name+' · '+r.version))]});
 // Sans aucune version lisible, le retard est inconnu : ce n’est pas zéro.
 function lot(s,name,text){
  const b=link(s.behind,text+(s.newest?'':' · –'),name+' · en retard');b.title='Ouvre dans Postes les postes en retard. Rien n’est coché ni envoyé.';
  if(!s.newest)b.dataset.why='Aucune version lisible : le retard est inconnu.';else if(b.disabled)b.dataset.why='Aucun poste en retard.';
  return b
 }
 const softTitle=el('h3'),softActs=id('SoftwareActions',box('lg-bar')),detail=id('SoftwareDetail',box('lg-pane',softTitle,softActs,versionsGrid.root)),groupsBox=box('lg-pane',groupsGrid.root);
 const softExport=id('SoftwareExport',run('Exporter les versions','download',store(versionsGrid)));
 // Regroupe, compte et trie. Sert à la page, à la fiche d’un poste et à la liste des attendus.
 function read(data){
  const rows=arr(data.rows),sure=proof('software',rows,data.truncated===true);
  return {rows,sure,groups:L.index(rows).map(group=>({group,s:L.summary(group,hosts,sure)})).filter(r=>r.s.installed)}
 }
 const strays=data=>Number(data.stray)>0&&plural(Number(data.stray),'ligne écartée','lignes écartées')+' : poste hors du relevé ou identité à vérifier.';
 const limits=(data,what)=>[data.truncated===true&&'La réponse de WAPT est coupée. '+what,strays(data),
  !received?.software&&'WAPT ne dit pas quels postes ont envoyé leurs logiciels. Un poste sans ligne reste inconnu.'].filter(Boolean).join(' ');
 function search(text){
  const name=clean(text);find.value=name;
  if(!name.split(/\s+/).some(w=>[...w].length>=3)){tell('software','Nom trop court. Tapez un mot d’au moins trois caractères.','warn');return Promise.resolve()}
  return work(halt,'software',async()=>{
   tell('software','Recherche de « '+name+' » dans le parc…');
   await coverage();const data=await ask('fleetSoftware',name);
   seen={name,data,time:Date.now()};chosen='';drawSoftware()
  })
 }
 function drawSoftware(){
  groupsBox.hidden=detail.hidden=!seen;
  if(!seen)return;
  const {groups}=read(seen.data),more=limits(seen.data,'Précisez le nom : les postes sans ligne restent inconnus.');
  groupsGrid.setData(groups);groupsBox.hidden=!groups.length;
  const none=seen.data.names?'Aucun poste de ce relevé n’a « '+seen.name+' ».':'WAPT ne connaît aucun logiciel nommé « '+seen.name+' ».';
  tell('software',[groups.length?plural(groups.length,'logiciel trouvé','logiciels trouvés')+' pour « '+seen.name+' ».':none,more].filter(Boolean).join(' '),more?'warn':'',seen.time);
  if(!groups.some(r=>r.group.key===chosen))chosen=groups.length===1?groups[0].group.key:'';
  const r=groups.find(g=>g.group.key===chosen);detail.hidden=!r;if(!r)return;
  const {group:{name},s}=r,cut=seen.data.truncated===true||!received?.software;
  softTitle.textContent=name;
  const all=[...new Set([...s.versions.flatMap(v=>v.hosts),...s.unknown])],prepare=lot(s,name,'Préparer un lot'+(s.newest?' · '+number(s.behind.length)+' en retard':''));
  prepare.id='lgPrepare';
  softActs.replaceChildren(link(all,'Ouvrir dans Postes · '+number(all.length),name),prepare,link(s.unknown,'Version inconnue · '+number(s.unknown.length),name+' · version inconnue'),
   ...(cut?[]:[link(s.missing,'Sans ce logiciel · '+number(s.missing.length),'Sans '+name)]),link([...s.unread,...unsafe],'Inconnu · '+number(s.unread.length+unsafe.length),name+' · inconnu'),
   ...(can('softwareRules')?[id('ToRule',run('Ajouter à la liste…','',()=>edit(null,{software:name})))]:[]),softExport);
  versionsGrid.setData(s.versions.map(v=>({...v,name,state:v.version===s.newest?'La plus récente':'En retard'})))
 }
 function pick(wanted){chosen=wanted;drawSoftware();detail.scrollIntoView({block:'nearest'})}

 // Dans la fiche d’un poste, à la demande. La réponse s’écrit au-dessus de la liste : une ligne du tableau n’a qu’une hauteur.
 function bind(line,item,out){
  const name=clean(item.normalized)||clean(item.name);if(!name)return;
  const b=run('Compter','fleet',ready,'link');b.dataset.lg='software';b.title='Compter les versions de ce logiciel dans tout le parc';b.setAttribute('aria-label','Compter '+name+' dans le parc');
  const say=(...parts)=>{out.className='lg-fleet';out.hidden=false;out.replaceChildren(el('strong','',name),...parts.map(x=>typeof x==='string'?el('span','',x):x))};
  line.append(b);
  async function ready(){
   if(!can('Applications')||!can('fleetSoftware'))return window.wxFeatures.deny();
   if(going||!snapshot){notice(going?'Une lecture est en cours dans Logiciels et correctifs.':'Chargez le parc pour compter les versions.','warn');return}
   const found=findHost(),mine=found&&key(found);
   if(!mine){notice('Choisissez une fiche WAPT unique, avec un UUID sûr.','warn');return}
   const job=going={owner:null,stop:false,context:null};busy();say('Lecture du parc…');
   try{
    await coverage();const data=await ask('fleetSoftware',name),{groups}=read(data);
    const r=groups.find(g=>g.group.rows.some(x=>x.uuid===mine&&(fold(x.name)===fold(name)||fold(x.name)===fold(item.name))));
    if(!r){say(['Ce logiciel n’a pas été retrouvé dans la réponse du parc.',limits(data,'')].filter(Boolean).join(' '));return}
    const {s}=r,go=lot(s,r.group.name,'Préparer un lot');
    say([s.newest?plural(s.versions.length,'version')+' dans le parc':'aucune version lisible dans le parc','la plus fréquente : '+(s.frequent||'–'),s.newest?plural(s.behind.length,'poste')+' en retard':'retard inconnu',s.unknown.length&&'version inconnue sur '+plural(s.unknown.length,'poste')].filter(Boolean).join(' · '),go);
    if(data.truncated)out.append(el('span','','Réponse coupée : ces nombres sont des minimums.'))
   }catch(e){say(e.message)}
   finally{if(going===job)going=null;busy()}
  }
 }
 const findHost=()=>{const found=window.wxSource.findHost();return found.length===1?found[0]:null};

 // --- 2. Attendus et interdits. La liste suit les réglages, les écarts restent dans cette fenêtre.
 const KINDS={expected:'Attendu',forbidden:'Interdit'},REASONS={absent:'Absent',present:'Présent',old:'Version trop ancienne',unknown:'Inconnu'};
 let rules=[],compared=null;
 const compare=id('Compare',run('Comparer au parc','ok',()=>confront(),'gradient')),halt2=id('CompareStop',run('Arrêter','stop',stop));halt2.hidden=true;
 const add=id('Add',run('Ajouter une règle…','',()=>edit(null,{})));
 notes.rules=said('RulesNote');
 const about=r=>[r.sites?.length&&'Sites : '+r.sites.join(', '),r.groups?.length&&'Groupes WAPT : '+r.groups.join(', ')].filter(Boolean).join(' · ')||'Tout le parc';
 const result=r=>compared?.lines.find(x=>x.rule===JSON.stringify(r));
 const rulesGrid=table('rules',{label:'Règles',sort:{key:'name',order:1},empty:()=>'Aucune règle. Ajoutez un logiciel attendu ou interdit.',open:r=>edit(r),columns:[
  {key:'name',title:'Règle',value:r=>r.name,pinned:true},{key:'gaps',title:'Écarts',type:'number',value:r=>result(r)?.sure.length??null,text:r=>result(r)?.sure.length??'–'},{key:'unknown',title:'Inconnus',type:'number',value:r=>result(r)?.unknown.length??null,text:r=>result(r)?.unknown.length??'–'},{key:'ok',title:'Conformes',type:'number',value:r=>result(r)?.ok??null,text:r=>result(r)?.ok??'–'},
  act(94,r=>run('Modifier…','',()=>edit(r))),{key:'kind',title:'Type',value:r=>KINDS[r.kind]},{key:'software',title:'Logiciel',value:r=>r.software},{key:'minimum',title:'Version minimale',value:r=>r.minimum||'–'},{key:'where',title:'Où',value:about}]});
 const gapRule=id('GapRule',el('select')),gapReason=id('GapReason',el('select'));gapRule.setAttribute('aria-label','Règle');gapReason.setAttribute('aria-label','Écart');
 for(const [v,t] of [['','Tous les écarts'],...Object.entries(REASONS)])gapReason.add(new Option(t,v));
 const gapsGrid=table('gaps',{label:'Écarts',sort:{key:'host',order:1},empty:()=>'Aucun écart dans ce choix.',columns:[
  {key:'host',title:'Poste',value:r=>r.host.name,pinned:true},{key:'site',title:'Site',value:r=>r.host.site||'–'},{key:'rule',title:'Règle',value:r=>r.rule.name},{key:'software',title:'Logiciel',value:r=>r.rule.software},
  {key:'reason',title:'Écart',value:r=>REASONS[r.reason]},{key:'version',title:'Version vue',value:r=>r.version||'–'}]});
 const gapOpen=id('GapOpen',run('Ouvrir dans Postes','monitor',()=>reveal([...new Set(gapRows().map(r=>r.host))],'Logiciels · '+(gapRule.value||'écarts')))),gapExport=id('GapExport',run('Exporter les écarts','download',store(gapsGrid)));
 const gapsBox=id('Gaps',box('lg-pane',el('h3','','Écarts'),box('lg-bar',gapRule,gapReason,gapOpen,gapExport),gapsGrid.root));
 const gapRows=()=>(compared?.rows||[]).filter(r=>(!gapRule.value||r.rule.name===gapRule.value)&&(!gapReason.value||r.reason===gapReason.value));
 gapRule.onchange=gapReason.onchange=()=>drawGaps();
 function drawGaps(){const rows=gapRows();gapsGrid.setData(rows);gapOpen.disabled=gapExport.disabled=!rows.length}
 function confront(){
  return work(halt2,'rules',async()=>{
   const raw=[];let n=0;
   await coverage();
   for(const rule of rules){
    tell('rules','Lecture '+number(++n)+' sur '+number(rules.length)+' · '+rule.software+'…');
    raw.push([rule,await ask('fleetSoftware',rule.software)])
   }
   compared={raw,time:Date.now()};judge()
  })
 }
 // Recalculé sur le relevé affiché : les postes changent, les lignes lues restent.
 function judge(){
  if(compared){
   const lines=[],rows=[];
   for(const [rule,data] of compared.raw){
    if(!rules.some(r=>JSON.stringify(r)===JSON.stringify(rule)))continue;
    const {rows:lus,sure:proven}=read(data),wanted=rule.groups?.length?new Set(rule.groups.map(fold)):null,lost=!!wanted&&!received?.groups;
    // Sans la liste des groupes, personne n’est dit conforme ni en écart.
    const inside=wanted&&!lost?hosts.filter(h=>arr(received.groups.get(h.uuid)).some(g=>wanted.has(fold(g)))):hosts;
    const {groups,...plainRule}=rule,idx=L.index(lus),[r]=L.expected([plainRule],idx,lost?[]:inside,proven);
    // Un nom approché ferait passer un logiciel interdit pour absent : les noms vus sont donnés.
    const exact=L.expected([{name:rule.name,kind:'forbidden',software:rule.software}],idx,hosts,proven)[0].gaps.some(g=>g.reason==='present'),near=exact?[]:[...new Set(idx.map(g=>g.name))].slice(0,3);
    const sites=rule.sites?.length?new Set(rule.sites.map(fold)):null,zone=h=>!sites||sites.has(fold(h.site));
    const gone=lost?hosts.filter(zone):r.unread,all=[...r.gaps.map(g=>({...g,rule})),...gone.map(host=>({host,rule,reason:'unknown',version:null}))];
    rows.push(...all);lines.push({rule:JSON.stringify(rule),name:rule.name,ok:r.ok,alien:!exact&&!near.length,sure:all.filter(g=>g.reason!=='unknown'),unknown:all.filter(g=>g.reason==='unknown'),lost,near,cut:data.truncated===true})
   }
   Object.assign(compared,{lines,rows});
   if(!lines.length)compared=null
  }
  drawRules();window.dispatchEvent(new Event('wxLogiciels'))
 }
 function drawRules(){
  rulesGrid.setData(rules);gapsBox.hidden=!compared;busy();
  if(going?.owner===halt2&&!compared)return;
  if(!compared){tell('rules',rules.length?'Liste gardée avec vos réglages. « Comparer au parc » lit les logiciels et n’installe rien.':'Notez ici les logiciels que vos postes doivent avoir, ou ne doivent plus avoir.');return}
  const kept=gapRule.value;gapRule.replaceChildren(new Option('Toutes les règles',''),...compared.lines.map(l=>new Option(l.name+' · '+number(l.sure.length),l.name)));
  gapRule.value=compared.lines.some(l=>l.name===kept)?kept:'';drawGaps();
  const sure=new Set(compared.rows.filter(r=>r.reason!=='unknown').map(r=>r.host)),unknown=new Set(compared.rows.filter(r=>r.reason==='unknown').map(r=>r.host)),missing=rules.length-compared.lines.length;
  const warn=[...compared.lines.filter(l=>l.near.length).map(l=>'Règle « '+l.name+' » : aucun logiciel ne porte exactement ce nom. Vus : '+l.near.join(', ')+'.'),...compared.lines.filter(l=>l.alien).map(l=>'Règle « '+l.name+' » : aucun logiciel de ce nom n’a été trouvé dans le parc. Vérifiez l’orthographe.'),compared.lines.some(l=>l.cut)&&'Réponse coupée pour au moins une règle : un poste sans ligne reste inconnu.',compared.lines.some(l=>l.lost)&&'WAPT ne donne pas les groupes des postes. Les règles par groupe restent inconnues.',
   missing>0&&plural(missing,'règle modifiée','règles modifiées')+' depuis la lecture. Comparez de nouveau.',unsafe.length&&plural(unsafe.length,'poste')+' avec une identité à vérifier, hors comparaison.'].filter(Boolean).join(' ');
  tell('rules',(sure.size?plural(sure.size,'poste')+' avec un écart':'Aucun écart constaté')+', '+plural(unknown.size,'poste inconnu','postes inconnus')+'. '+warn,warn?'warn':'',compared.time)
 }
 function keep(next){rules=next;window.wxSaveStyle({software:rules});judge()}
 function drop(rule){dialog.close();confirmBox('Retirer cette règle ?','« '+rule.name+' » quitte la liste. Aucun poste n’est modifié.','Retirer',()=>keep(rules.filter(r=>r!==rule)))}
 // Saisie d’une règle. Rust relit chaque champ avant d’enregistrer.
 const dialog=id('Rule',el('dialog')),heading=el('h2'),error=said('RuleError');dialog.setAttribute('aria-label','Règle de logiciel');
 dialog.onkeydown=e=>{if(e.key==='Enter'&&e.target.tagName==='INPUT'){e.preventDefault();submit()}};
 const input=(name,max,hint='')=>{const n=id(name,el('input'));n.maxLength=max;n.autocomplete='off';n.placeholder=hint;return n};
 const fName=input('RuleName',80),fSoft=input('RuleSoftware',200),fMin=input('RuleMinimum',69,'Facultatif, par exemple 24.8'),fKind=id('RuleKind',el('select')),fSites=id('RuleSites',el('select')),fGroups=id('RuleGroups',el('select'));
 for(const [v,t] of Object.entries(KINDS))fKind.add(new Option(t,v));fSites.multiple=fGroups.multiple=true;fKind.onchange=()=>{fMin.disabled=fKind.value!=='expected'};
 const groupHint=el('small');let editing=null;
 const saveRule=id('RuleSave',run('Enregistrer','ok',submit,'gradient'));
 const removeRule=id('RuleRemove',run('Retirer cette règle','trash',()=>drop(editing)));
 dialog.append(box('dialog-content stack',heading,box('lg-two',field('Nom de la règle',fName),field('Type',fKind),field('Logiciel',fSoft),field('Version minimale',fMin),field('Sites, aucun choix : tous',fSites),field('Groupes WAPT, aucun choix : tous',fGroups)),groupHint,error,
 box('between',removeRule,box('actions',id('RuleCancel',run('Annuler','',()=>dialog.close())),saveRule))));document.body.append(dialog);
 function edit(rule,given={}){
  if(!can('softwareRules'))return window.wxFeatures.deny();
  if(document.querySelector('dialog[open]'))return;
  editing=rule;removeRule.hidden=!rule;const r=rule||{name:'',kind:'expected',software:'',...given},names=(list,held=[])=>[...new Set([...held,...list])].filter(Boolean).sort((a,b)=>a.localeCompare(b,'fr',{numeric:true}));
  heading.textContent=rule?'Modifier la règle':'Nouvelle règle';tell('rule');
  fName.value=r.name||clean(given.software).slice(0,80);fKind.value=r.kind;fSoft.value=r.software;fMin.value=r.minimum||'';fKind.onchange();
  for(const [node,list,held] of [[fSites,names(hosts.map(h=>h.site),r.sites),r.sites],[fGroups,names([...received?.groups?.values()||[]].flat(),r.groups),r.groups]])
   node.replaceChildren(...list.map(v=>{const o=new Option(v,v);o.selected=!!held?.includes(v);return o}));
  groupHint.textContent=received?.groups?'WAPT ne sépare pas les groupes des paquets affectés un par un au poste : la liste montre les deux.':'Les groupes WAPT s’affichent ici après une première lecture du parc.';
  dialog.showModal();(rule?fName:fSoft).focus()
 }
 notes.rule=error;
 function submit(){
  const many=n=>[...n.selectedOptions].map(o=>o.value),next={name:clean(fName.value),kind:fKind.value,software:clean(fSoft.value)},minimum=fKind.value==='expected'?clean(fMin.value):'';
  if(minimum)next.minimum=minimum;if(many(fSites).length)next.sites=many(fSites);if(many(fGroups).length)next.groups=many(fGroups);
  const others=rules.filter(r=>r!==editing),short=!next.software.split(/\s+/).some(w=>[...w].length>=3);
  const why=L.check(next)||(short&&'Nom de logiciel trop court. Tapez un mot d’au moins trois caractères.')||(others.some(r=>r.name.toLowerCase()===next.name.toLowerCase())&&'Une règle porte déjà ce nom.')||
   (others.length>=40&&'La liste accepte quarante règles au maximum.')||(arr(next.sites).length>40&&'Quarante sites au maximum.')||(arr(next.groups).length>20&&'Vingt groupes au maximum.');
  if(why){tell('rule',why,'bad');return}
  keep(editing?rules.map(r=>r===editing?next:r):[...rules,next]);dialog.close()
 }
 window.addEventListener('wxPrefs',({detail})=>{if(!Object.hasOwn(detail||{},'software'))return;rules=arr(detail.software).filter(r=>r&&typeof r==='object');judge()});
 // Lu par la Supervision. null : rien n’a été comparé, ce n’est pas « aucun écart ».
 const gaps=()=>compared&&{time:compared.time,lines:compared.lines.map(l=>({name:l.name,hosts:l.sure.map(g=>g.host.host)})),unknown:new Set(compared.rows.filter(r=>r.reason==='unknown').map(r=>r.host)).size,
  doubt:compared.lines.filter(l=>l.alien||l.near.length).length};

 // --- 3. Un correctif Windows
 const kbFind=id('Update',el('input'));kbFind.type='search';kbFind.maxLength=120;kbFind.placeholder='KB5062553 ou mots du titre…';kbFind.setAttribute('aria-label','Correctif Windows');
 const kbGo=id('UpdateFind',run('Rechercher','scan',()=>searchUpdate(kbFind.value),'gradient')),halt3=id('UpdateStop',run('Arrêter','stop',stop));halt3.hidden=true;
 kbFind.onkeydown=e=>{if(e.key==='Enter'&&!kbGo.disabled)kbGo.click()};
 notes.updates=said('UpdateNote');
 let catalog=null,patch=null;
 const STATES={installed:'Installé',missing:'Manquant',reboot:'Redémarrage attendu',error:'En erreur',refused:'Écarté',other:'État non reconnu',notApplicable:'Non cité',unread:'Inconnu'};
 const SEVERITY={critical:'Critique',important:'Importante',moderate:'Modérée',low:'Faible'};
 // Vingt correctifs cochés au plus, d’une recherche à l’autre. La liste se copie, rien n’est installé ni envoyé.
 const PICKS=20,picked=new Map();
 const mayPick=()=>can('Applications')&&can('fleetUpdate')&&can('updateBatch')&&!!snapshot&&catalog?.revision===snapshot.revision;
 const kbCopy=id('UpdatePick',run('','copy',()=>{
  const rows=[...picked.values()];if(!mayPick()||!rows.length)return;
  send('Copy',{op:'updateBatch',text:[plural(rows.length,'correctif préparé','correctifs préparés')+' · lus dans WAPT le '+date(catalog.time,{relative:false}),...rows.map(r=>[r.kb,arr(r.ids).join(', ')||'identifiant non communiqué',r.titles[0]||''].join('\t'))].join('\n')})
 }));
 function drawPicks(){kbCopy.hidden=!picked.size;kbCopy.querySelector('span').textContent='Copier les identifiants · '+picked.size+' sur '+PICKS}
 const kbGrid=table('updates',{check:{allowed:mayPick,has:r=>picked.has(r.kb),change(rows,on){
   if(!mayPick())return;
   let over=0;for(const r of rows)if(!on)picked.delete(r.kb);else if(!picked.has(r.kb)){if(picked.size<PICKS)picked.set(r.kb,r);else over++}
   if(over)notice('Vingt correctifs au plus par liste. '+plural(over,'correctif')+' non ajouté'+(over>1?'s':'')+'.','warn');
   kbGrid.refresh();drawPicks()}},rowLabel:r=>r.kb,label:'Correctifs trouvés',sort:{key:'kb',order:-1},empty:()=>'Aucun correctif affiché.',open:r=>readUpdate(r.kb),columns:[{key:'kb',title:'Numéro',value:r=>r.kb,pinned:true},{key:'title',title:'Titre',value:r=>r.titles[0]||'–'},
  {key:'product',title:'Produit',value:r=>r.product||'–'},{key:'severity',title:'Gravité',value:r=>SEVERITY[fold(r.severity)]||r.severity||'–'},act(126,r=>run('Lire les postes','',()=>readUpdate(r.kb)))]});
 const patchGrid=table('patch',{label:'Postes et correctif',sort:{key:'host',order:1},empty:()=>'Aucun poste.',columns:[{key:'host',title:'Poste',value:r=>r.host.name,pinned:true},{key:'site',title:'Site',value:r=>r.host.site||'–'},{key:'state',title:'État',value:r=>r.state},{key:'reboot',title:'Redémarrage',value:r=>r.reboot},
  {key:'date',title:'Installé le',value:r=>r.date||null,text:r=>r.date?date(r.date,{relative:false}):'–'},{key:'scan',title:'Analyse du poste',value:r=>r.scan||null,text:r=>r.scan?date(r.scan,{relative:false}):'–'}]});
 const kbBox=box('lg-pane',box('lg-bar',kbCopy),kbGrid.root),patchTitle=el('h3'),patchActs=id('UpdateActions',box('lg-bar')),patchHint=el('p','lg-note','« Manquant » vient de la réponse de WAPT. « Non cité » : le relevé du poste ne parle pas de ce correctif, ce qui ne prouve pas un manque. « Redémarrage attendu » : le poste doit redémarrer, pour ce correctif ou pour une autre raison. Il compte aussi dans son état.'),patchBox=id('UpdateDetail',box('lg-pane',patchTitle,patchActs,patchGrid.root,patchHint)),patchExport=id('UpdateExport',run('Exporter les postes','download',store(patchGrid)));
 function searchUpdate(text){
  const wanted=clean(text);kbFind.value=wanted;
  if(!wanted){tell('updates','Tapez un numéro de correctif ou des mots de son titre.','warn');return Promise.resolve()}
  return work(halt3,'updates',async()=>{
   tell('updates','Lecture des correctifs connus de WAPT…');
   if(catalog?.revision!==snapshot.revision){catalog={revision:snapshot.revision,...await ask('fleetUpdates'),time:Date.now()};picked.clear()}
   drawPicks();
   const found=K.find(arr(catalog.updates),wanted);patch=null;kbGrid.setData(found.slice(0,200));kbBox.hidden=!found.length;patchBox.hidden=true;
   const cut=(found.length>200?'Les 200 premiers sont affichés. Précisez le titre. ':'')+(catalog.truncated?'La liste de WAPT est coupée. ':'')+(!found.length&&catalog.unnumbered>0?plural(catalog.unnumbered,'correctif sans numéro KB ne se cherche','correctifs sans numéro KB ne se cherchent')+' pas ici.':'');
   tell('updates',!arr(catalog.updates).length?'WAPT ne connaît aucun correctif Windows. L’analyse Windows Update n’a peut-être jamais été lancée sur ces postes.':
    (found.length?plural(found.length,'correctif trouvé','correctifs trouvés')+'. ':'WAPT ne connaît pas « '+wanted+' ». Cela ne dit pas qu’il manque sur les postes. ')+cut,!found.length||cut?'warn':'');
   if(found.length===1)await loadUpdate(found[0].kb)
  })
 }
 const readUpdate=kb=>work(halt3,'updates',()=>loadUpdate(kb));
 async function loadUpdate(kb){tell('updates','Lecture des postes pour '+kb+'…');await coverage();patch={kb,data:await ask('fleetUpdate',kb),time:Date.now()};drawUpdate()}
 function drawUpdate(){
  patchBox.hidden=!patch;if(!patch)return;
  const {kb,data}=patch,rows=arr(data.rows),d=K.detail(kb,rows,hosts,proof('updates',rows,data.truncated===true),received?.dates,{now:Date.now()});
  const title=rows.find(r=>r.title)?.title||arr(catalog?.updates).find(u=>u.kb===kb)?.titles[0]||'';
  patchTitle.textContent=[kb,title].filter(Boolean).join(' · ');
  const order=['installed','missing','reboot','error','refused','other','notApplicable','unread'],list=k=>k==='unread'?[...d.unread,...unsafe]:d[k];
  // WAPT donne le redémarrage par poste, avec son dernier relevé, et non par correctif.
  const due=h=>d.reboot.includes(h)?true:received?.reboot?.get(h.uuid),waiting=['installed','missing','reboot','error','refused','other'].flatMap(k=>d[k]).filter(h=>due(h)===true),told=!!received?.reboot||waiting.length>0;
  patchActs.replaceChildren(...order.filter(k=>list(k).length||['installed','missing','reboot','unread'].includes(k)).map(k=>{
   const found=k==='reboot'?waiting:list(k),b=link(found,STATES[k]+' · '+(k==='reboot'&&!told?'–':number(found.length)),kb+' · '+STATES[k].toLowerCase());
   if(k==='reboot'&&!told)b.dataset.why='WAPT ne dit pas quels postes attendent un redémarrage.';
   b.dataset.state=k;return b
  }),patchExport);
  patchGrid.setData(order.flatMap(k=>list(k).map(host=>({host,state:STATES[k],reboot:{true:'Attendu',false:'Non'}[due(host)]||'–',date:d.rows.get(host)?.date||'',scan:received?.dates.get(host.uuid)||''}))));
  const old=received?.dates.size?d.old.filter(h=>received.dates.has(h.uuid)).length:0;
  const warn=[!received?.updates&&!rows.length&&'WAPT n’indique aucun relevé Windows Update pour ce parc. L’agent ne gère peut-être pas Windows Update.',data.truncated&&'Réponse coupée : les postes sans ligne restent inconnus.',strays(data),old&&plural(old,'analyse')+' de plus de 30 jours.'].filter(Boolean).join(' ');
  tell('updates',warn,warn?'warn':'',patch.time)
 }

 // --- 4. Des valeurs d’audit pour la sélection visible de Postes
 const preset=id('Audit',el('select')),auditGo=id('AuditRead',run('Lire la sélection','play',()=>readAudit(),'gradient')),halt4=id('AuditStop',run('Arrêter','stop',stop));halt4.hidden=true;preset.setAttribute('aria-label','Valeurs à lire');
 for(const a of AUDITS)preset.add(new Option(a.title,a.id));
 const auditAbout=el('p','lg-note'),auditFind=id('AuditFilter',el('input')),auditOpen=id('AuditOpen',run('Ouvrir dans Postes','monitor',()=>reveal([...new Set(auditView().map(r=>r.host))],['Valeurs d’audit',clean(auditFind.value)].filter(Boolean).join(' · '))));notes.audit=said('AuditNote');
 auditFind.type='search';auditFind.maxLength=120;auditFind.placeholder='Filtrer : clé ou valeur…';auditFind.setAttribute('aria-label','Filtrer les valeurs lues');auditFind.oninput=()=>drawAudit();
 let audit=null;
 // Une valeur lue, une valeur absente et une valeur qu’on n’a pas demandée restent trois réponses.
 const told4=r=>r.value?/^\d{4}-\d\d-\d\d$/.test(r.value)?date(r.value,{relative:false}):r.value:r.hushed?'Non lue':'–';
 const auditGrid=table('audit',{label:'Valeurs d’audit',sort:{key:'host',order:1},empty:()=>clean(auditFind.value)?'Aucune valeur ne correspond à ce filtre.':'Aucune valeur lue.',columns:[{key:'host',title:'Poste',value:r=>r.host.name,pinned:true},{key:'site',title:'Site',value:r=>r.host.site||'–',hidden:true},{key:'key',title:'Clé',value:r=>r.key},
  {key:'value',title:'Valeur reconnue',value:r=>r.value||null,text:r=>told4(r)},{key:'date',title:'Relevé',value:r=>r.date||null,text:r=>r.date?date(r.date,{relative:false}):'–'}]});
 const auditExport=id('AuditExport',run('Exporter les valeurs','download',store(auditGrid))),auditBox=box('lg-pane',box('lg-bar',auditFind,auditOpen,auditExport),auditGrid.root);
 const targets=()=>arr(window.wxPostes?.selected()).map(h=>by.get(key(h))).filter(h=>h);
 function auditRows(){
  return (audit?.rows||[]).flatMap(r=>{
   const host=by.get(r.uuid);if(!host)return [];
   return r.values?r.values.map((value,i)=>({host,key:audit.columns[i],value,date:r.date})):[{host,key:r.key?r.section+' / '+r.key:'–',value:'',hushed:!!r.key,date:r.date||''}]
  })
 }
 const auditView=()=>{const words=fold(auditFind.value).split(/\s+/).filter(Boolean);return auditRows().filter(r=>{const hay=fold(r.key+' '+told4(r));return words.every(w=>hay.includes(w))})};
 const HIDDEN='Une partie de la sélection est masquée par le filtre. Affichez-la dans Postes.';
 function aim(){
  const picked=arr(window.wxPostes?.selected()),n=targets().length;
  auditAbout.textContent=AUDITS.find(a=>a.id===preset.value)?.note||'';
  auditGo.lastElementChild.textContent=n?'Lire '+plural(Math.min(n,MOST),'poste'):'Lire la sélection';busy();
  if(going?.owner===halt4||audit)return;
  const checked=window.wxPostes?.checked?.()||0;
  tell('audit',n?picked.length>n?plural(picked.length-n,'poste coché','postes cochés')+' avec une identité à vérifier. '+(picked.length-n>1?'Ils ne seront pas lus.':'Il ne sera pas lu.'):'':checked?HIDDEN:'Cochez des postes dans Postes, puis revenez ici.',picked.length>n||checked&&!n?'warn':'')
 }
 preset.onchange=()=>{audit=null;auditFind.value='';drawAudit();aim()};
 function readAudit(){
  const all=targets(),list=all.slice(0,MOST),wanted=preset.value;if(!list.length)return aim();
  return work(halt4,'audit',async()=>{
   audit={preset:wanted,columns:[],rows:[],asked:list.length,done:0,cut:0,over:all.length-list.length};
   let why='',tone='';
   try{
    for(let i=0;i<list.length;i+=LOT){
     const part=list.slice(i,i+LOT);tell('audit','Lecture de '+number(i+1)+' à '+number(i+part.length)+' sur '+plural(list.length,'poste')+'…');
     const d=await ask('fleetAudit',{preset:wanted,uuids:part.map(h=>h.host.uuid)});
     audit.columns=arr(d.columns);audit.rows.push(...arr(d.rows));
     // Un poste qui n’a rien envoyé garde sa ligne.
     if(!d.columns){const got=new Set(arr(d.rows).map(r=>r.uuid));audit.rows.push(...part.filter(h=>!got.has(h.uuid)).map(h=>({uuid:h.uuid})))}
     audit.done+=part.length;if(d.truncated)audit.cut++;drawAudit()
    }
   }catch(e){why=e.message;tone=e.halted?'warn':'bad'}
   if(!audit)return;
   const left=audit.asked-audit.done,more=[why,left>0&&plural(left,'poste non lu','postes non lus')+'.',audit.cut&&'Limite atteinte dans '+plural(audit.cut,'lot')+' : des valeurs peuvent manquer.',audit.over>0&&'Lecture limitée aux '+number(MOST)+' premiers postes.'].filter(Boolean).join(' ');
   drawAudit();tell('audit',(audit.done?plural(audit.done,'poste lu','postes lus')+(wanted==='keys'?'. « – » : aucune clé reçue. ':'. « – » : valeur absente ou non reconnue. '):'')+more,tone||(more?'warn':''),audit.done?Date.now():0)
  })
 }
 function drawAudit(){
  const rows=auditView(),n=new Set(rows.map(r=>r.host)).size;auditBox.hidden=!audit;auditGrid.setData(rows);
  auditOpen.lastElementChild.textContent='Ouvrir dans Postes'+(n?' · '+number(n):'');auditOpen.disabled=auditExport.disabled=!rows.length
 }

 // --- Page
 const PANES={
  software:['Logiciels',['fleetSoftware'],box('lg-pane',box('lg-bar',find,go,halt),notes.software,groupsBox,detail)],
  rules:['Attendus et interdits',['fleetSoftware','softwareRules'],box('lg-pane',box('lg-bar',compare,halt2,add),notes.rules,rulesGrid.root,gapsBox)],
  updates:['Correctifs Windows',['fleetUpdate'],box('lg-pane',box('lg-bar',kbFind,kbGo,halt3),notes.updates,kbBox,patchBox)],
  audit:['Valeurs d’audit',['fleetAudit'],box('lg-pane',box('lg-bar',preset,auditGo,halt4),auditAbout,notes.audit,auditBox)]
 };
 let tab='software';
 const tabs=box('segment'),desk=box('card',tabs),absent=box('card',window.wxVide.absent('Chargez le parc pour chercher un logiciel, un correctif ou une valeur d’audit.',window.wxVide.load(),window.wxVide.demo()));
 tabs.setAttribute('role','group');tabs.setAttribute('aria-label','Recherche dans le parc');
 const usable=name=>PANES[name][1].every(can);
 for(const [name,[title,,pane]] of Object.entries(PANES)){const b=run(title,'',()=>turn(name),'');b.dataset.tab=name;tabs.append(b);pane.dataset.pane=name;desk.append(pane)}
 const off=el('p','lg-note','Ces recherches sont désactivées dans Réglages, Fonctionnalités.');desk.append(off);
 root.append(absent,desk);
 function turn(name){
  if(!usable(name))name=Object.keys(PANES).find(usable)||'';
  tab=name;off.hidden=!!name;
  for(const b of tabs.children){b.hidden=!usable(b.dataset.tab);b.setAttribute('aria-pressed',String(b.dataset.tab===name))}
  for(const [k,[,,pane]] of Object.entries(PANES))pane.hidden=k!==name;
  aim()
 }
 function draw(){absent.hidden=!!snapshot;desk.hidden=!snapshot;drawSoftware();judge();drawUpdate();drawAudit();aim()}
 function open(name='software',text=''){
  if(!can('Applications')||PANES[name]&&!usable(name))return window.wxFeatures.deny();
  show('Applications');turn(name);
  if(name==='software'&&clean(text)&&!going)search(text)
 }
 // Ctrl + K mène à chaque volet, avec les mots qu’un technicien emploie.
 const WORDS={software:'logiciel version application',rules:'logiciel conforme liste ecart',updates:'kb patch windows update mise a jour redemarrage',audit:'secure boot demarrage securise certificat 2011 uefi bios batterie'};
 const views=terms=>can('Applications')?Object.keys(PANES).filter(k=>usable(k)&&terms.every(t=>(fold(PANES[k][0])+' '+WORDS[k]).includes(t))).map(k=>({title:PANES[k][0],small:'Logiciels et correctifs',run:()=>open(k)})):[];
 buttons.push([go,halt],[compare,halt2,()=>rules.length?'':'Ajoutez d’abord une règle.'],[kbGo,halt3],[auditGo,halt4,()=>targets().length?'':window.wxPostes?.checked?.()?HIDDEN:'Cochez des postes dans Postes.']);
 function forget(){session++;going=received=seen=catalog=patch=audit=compared=null;picked.clear();drawPicks();kbGrid.setData([]);chosen='';for(const n of ['software','updates','audit'])tell(n);find.value=kbFind.value=auditFind.value='';kbBox.hidden=true}
 let owner='';
 window.addEventListener('wxData',e=>{
  const who=[e.detail.server,e.detail.user].map(clean).join('\n');if(who!==owner){forget();owner=who}
  if(catalog&&catalog.revision!==e.detail.revision){
   catalog=patch=null;picked.clear();drawPicks();kbGrid.setData([]);kbBox.hidden=true;tell('updates')
  }
  fleet(e.detail);draw()
 });
 for(const event of ['wxClear','wxLogout'])window.addEventListener(event,()=>{owner='';forget();fleet(null);if(dialog.open)dialog.close();draw()});
 window.addEventListener('wxSelection',()=>{if(page==='Applications')aim()});
 window.addEventListener('wxPage',e=>{if(e.detail==='Applications')turn(tab||'software')});
 window.addEventListener('wxFeaturesChanged',()=>{
  if(!mayPick()){picked.clear();drawPicks()}
  if(catalog)kbGrid.update();
  turn(tab||'software')
 });
 kbBox.hidden=true;window.wxApplications=Object.freeze({open,bind,gaps,views});draw();turn(tab)
})();
