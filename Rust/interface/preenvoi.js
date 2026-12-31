;(()=>{
 'use strict';
 // Avant un envoi : motifs et nettoyage de la sélection, mise de côté pour la session, vagues en direct
 // et un seul panneau de contrôle. Rien n’est envoyé d’ici et aucun poste n’est retiré sans un clic.
 const judge=window.wxEligibilite,format=window.wxFormat,screen=window.wxPostes?.screen,$=id=>document.getElementById(id);
 if(!judge||!screen)return;
 const el=(tag,cls='',text='')=>{const n=document.createElement(tag);n.className=cls;n.textContent=text;return n};
 const box=(cls,...nodes)=>{const n=el('div',cls);n.append(...nodes.filter(Boolean));return n};
 const named=(id,n)=>{n.id=id;return n};
 const button=(text,icon,run,cls='outline')=>{const b=el('button',cls);b.type='button';if(icon)b.append(window.icon(icon));b.append(el('span','',text));b.onclick=e=>{e.stopPropagation();if(!locked())run()};return b};
 const clean=v=>String(v??'').trim(),uid=v=>clean(v).toLowerCase(),plural=format.plural,num=format.number;
 const can=key=>window.wxFeatures?.can(key)!==false;
 document.head.append(el('style','',[
  '#machineCheck{border-top:1px solid var(--line);padding-top:12px;gap:9px}#machineCheck[hidden]{display:none}#machineCheck h3{margin:0}',
  '.av-chips{display:flex;flex-wrap:wrap;gap:6px}.av-chips button{min-height:28px;padding:3px 10px;font-size:12px;border-radius:99px}.av-chips button strong{margin-left:6px}.av-chips [data-blocks=true]{border-color:var(--wx-warn,#83470c)}',
  '#avPilot{border:1px solid var(--line);border-radius:10px;padding:10px 12px}#avAside:not([hidden]){display:grid;gap:4px;font-size:12px}#avAside>div{display:flex;gap:8px;align-items:center;flex-wrap:wrap}',
  '.av-chips button[data-blocks=true]::before{content:"!";margin-right:5px;font-weight:800}#avReasonsTable .pc-bar{flex-wrap:nowrap}',
  '#machineCheck details>summary{cursor:pointer;font-size:13px;font-weight:600}#machineCheck .tw,#wavePreview .tw{--tw-height:270px;margin-top:8px}',
  '#wavePreview{display:grid;gap:8px}#wavePreview:empty{display:none}.av-strip{display:flex;height:26px;border-radius:8px;overflow:hidden;gap:2px;background:var(--surface)}.av-strip i{display:grid;place-items:center;min-width:5px;font:600 11px/1 inherit;font-style:normal;overflow:hidden;color:#fff}',
  '.av-pilot{background:#5b3fd0}.av-wave{background:#1f63c9}.av-last{background:#0b6f78}.av-out{background:repeating-linear-gradient(45deg,#8a96a8 0 4px,#6c7889 4px 8px)}',
  '.av-legend{display:flex;flex-wrap:wrap;gap:4px 14px;font-size:12px;color:var(--secondary)}.av-legend span{display:inline-flex;gap:6px;align-items:center}.av-legend i{width:12px;height:12px;border-radius:3px;flex:none}',
  '#avant dl{margin:0;display:grid;grid-template-columns:repeat(auto-fill,minmax(min(100%,max(215px,(100% - 24px)/4)),1fr));gap:8px}#avant dl>div{border:1px solid var(--line);border-radius:10px;padding:9px 11px;display:grid;gap:2px;align-content:start;min-width:0}',
  '#avant dt{display:flex;justify-content:space-between;gap:8px;align-items:center;font-size:12px;color:var(--secondary)}#avant dt .tag{flex:none;white-space:nowrap}#avant dd{margin:0;font-size:13px;overflow-wrap:anywhere}#avant dd :is(strong,small){display:block}#avant dd button{display:block;padding:0;min-height:22px;font-size:12px}',
  ':is(#avant,#machineCheck,#imaging,#cart) .pc-bar{display:flex;flex-wrap:wrap;align-items:center;gap:7px;min-width:0}#avant .av-tools{gap:8px 14px;justify-content:flex-end}#avant .av-tools>*{flex:none}#avant>.between>.fill{flex:1 1 280px}#avRepo small{display:block}',
  '#avAsideAsk{width:min(480px,calc(100vw - 28px))}#avAsideAsk .actions{justify-content:flex-end}'
 ].join('\n')));

 // --- Postes mis de côté. Rust garde la liste et refuse les envois vers eux ; la page l’affiche.
 let aside=new Map();
 const changed=()=>{pilotBox.hidden=true;draw();window.dispatchEvent(new Event('wxAside'))};
 function setAside(hosts,reason,done){
  window.wxAdmin.call('SetAside',{uuids:hosts.map(h=>h.uuid),reason},data=>{
   aside=new Map((Array.isArray(data?.aside)?data.aside:[]).map(x=>[uid(x.uuid),x]));changed();
   window.wxNotice?.(reason?plural(hosts.length,'poste')+' mis de côté jusqu’à la fermeture de la session. Rien n’a été envoyé.':'Rendu aux lots.','ok');done?.()
  },text=>window.wxNotice?.(text,'warn'))
 }
 const ask=named('avAsideAsk',el('dialog'));ask.setAttribute('aria-labelledby','avAsideTitle');document.body.append(ask);
 function openAside(hosts){
  const title=named('avAsideTitle',el('h2','',hosts.length===1?'Mettre '+clean(hosts[0].name)+' de côté':'Mettre '+plural(hosts.length,'poste')+' de côté')),why=named('avAsideWhy',el('input')),label=el('label','field');
  why.maxLength=120;why.autocomplete='off';why.placeholder='Ex. poste de la direction, ne pas toucher';label.append(el('span','','Raison'),why);
  const go=named('avAsideGo',button('Mettre de côté','lock',()=>{if(clean(why.value)){ask.close();setAside(hosts,clean(why.value))}},'gradient'));
  go.disabled=true;go.dataset.why='Écrivez d’abord la raison.';why.oninput=()=>go.disabled=!clean(why.value);
  why.onkeydown=e=>{if(e.key==='Enter'){e.preventDefault();go.click()}};
  ask.replaceChildren(box('stack dialog-content',title,el('p','','Les vagues, les campagnes et les envois écartent ce poste jusqu’à la déconnexion ou la fermeture de WAPTEXT. Rien ne part au serveur.'),label,box('actions',button('Annuler','',()=>ask.close()),go)));
  ask.showModal();why.focus()
 }
 ask.onclose=()=>ask.replaceChildren();
 const isAside=h=>aside.has(uid(h?.uuid)),unsafe=h=>!clean(h?.uuid)||h.uuidIssue?'Ce poste n’a pas d’UUID sûr. Les envois l’écartent déjà.':'';
 // Le registre des gestes se charge après ce module, et garde ainsi l’ordre de ses groupes.
 queueMicrotask(()=>{
  window.wxGestes.add('host','setAside',{title:'Mettre de côté pour la session…',icon:'lock',group:'Suivi',effect:'edit',feature:'setAside',words:['exclure','écarter','lot'],shown:h=>!isAside(h),reason:unsafe,run:h=>openAside([h])});
  window.wxGestes.add('host','giveBack',{title:'Rendre aux lots',icon:'rotate',group:'Suivi',effect:'edit',feature:'setAside',words:['rendre','réintégrer'],shown:isAside,run:h=>setAside([h],'')});
 });

 // --- Motifs et nettoyage de la sélection
 const area=$('machineCheck'),chips=box('av-chips'),said=named('avSaid',el('small')),cuts=box('pc-bar'),pilotBox=named('avPilot',box('stack')),asideBox=named('avAside',box(''));
 said.setAttribute('role','status');chips.setAttribute('role','group');chips.setAttribute('aria-label','Motifs de la sélection');pilotBox.hidden=true;
 let picked=[],reasons=new Map(),only='',proposed=[],mark=null;
 // Un message ne vaut que pour la sélection qu’il décrit : « Annuler » ne doit jamais défaire un geste plus récent.
 const same=(a,b)=>a.length===b.length&&a.every((x,i)=>x===b[i]),tell=(...nodes)=>{said.replaceChildren(...nodes);mark=screen.checked()};
 // Le motif ne se devine pas sans le verdict natif du relevé affiché.
 const codes=()=>{const s=screen.snapshot();return Array.isArray(s?.eligibility)&&s.eligibility.length===s.hosts.length?s.eligibility:null};
 const notes=()=>new Map([...aside].map(([id,x])=>[id,x.reason]));
 const assess=rows=>{const all=codes();return judge.reasons(rows,{eligibility:rows.map(r=>all?.[r.index]),aside:notes()})};
 const cutters=[['Retirer les erreurs',['status','audit'],'avErrors','Aucun poste en erreur.'],['Retirer les identités à vérifier',['shared','invalid'],'avIdentity','Aucune identité à vérifier.'],['Retirer les inventaires incomplets',['inventory'],'avInventory','Aucun inventaire absent ou ancien.']].map(([title,keys,id,none])=>{
  const b=named(id,button(title,'',()=>{
   const {removed}=judge.without(picked,reasons,keys);if(!removed.length)return;
   screen.drop(removed);
   const back=button('Annuler','rotate',()=>{$('machineUndo').click();tell('Sélection rétablie.');b.focus()},'link');
   tell(plural(removed.length,'poste retiré','postes retirés')+' de la sélection. ',back);back.focus()
  }));cuts.append(b);b.dataset.why=none;return {b,title,keys}
 });
 const propose=named('avPropose',button('Proposer un pilote','fleet',()=>{
  // Les résultats filtrés, et non les seules cases : le pilote se choisit dans ce qui est affiché.
  const view=proposed=[...screen.view()],map=assess(view),{rows,missing}=judge.pilot(view,map);
  const take=named('avPilotTake',button('Cocher ces postes','ok',()=>{screen.only(rows);pilotBox.hidden=true;tell(plural(rows.length,'poste pilote coché','postes pilotes cochés')+'. « Annuler la modification » rend la sélection précédente.');propose.focus()},'soft'));
  take.disabled=!rows.length;take.dataset.why='Aucun poste joignable et éligible dans ces résultats.';
  pilotBox.replaceChildren(...[el('strong','',rows.length?plural(rows.length,'site')+' avec un pilote, '+plural(rows.length,'poste'):'Aucun pilote possible'),
   el('small','',rows.slice(0,8).map(r=>r.name+' ('+judge.siteTitle(r)+')').join(', ')+(rows.length>8?' et '+plural(rows.length-8,'autre'):'')),
   missing.length&&el('small','note warning','Sans candidat : '+missing.slice(0,12).join(', ')+(missing.length>12?' et '+plural(missing.length-12,'autre site','autres sites'):'')+'.'),
   box('actions',take,button('Fermer','',()=>{pilotBox.hidden=true;propose.focus()},'link'))].filter(Boolean));
  pilotBox.hidden=false
 },'soft'));
 propose.dataset.why='Aucun résultat dans Postes.';cuts.append(propose);
 const pickUp=(td,...items)=>{td.append(box('pc-bar',...items));td.onclick=e=>e.preventDefault()};
 const empty=()=>'Aucun poste coché.';
 const why=window.wxTableau.create({id:'avReasons',label:'Motif de chaque poste',filter:true,tie:'name',rowLabel:r=>r.name,open:r=>window.wxSource.open(r.host),empty,columns:[
  {key:'name',title:'Poste',pinned:true,min:130,value:r=>r.name},
  {key:'site',title:'Site',min:110,value:judge.siteTitle},
  {key:'main',title:'Motif principal',min:190,value:r=>reasons.get(r)?.main.title||''},
  {key:'more',title:'Autres motifs',min:190,value:r=>reasons.get(r)?.all.slice(1).map(x=>x.title).join(', ')||''},
  {key:'note',title:'Raison donnée',min:150,value:r=>reasons.get(r)?.note||''},
  {key:'act',title:'Actions',act:true,filter:false,min:250,value:()=>'',cell(r,td){
   const drop=button('Retirer','',()=>screen.drop([r]),'link'),hold=can('setAside')&&(isAside(r.host)?button('Rendre aux lots','',()=>setAside([r.host],''),'link'):!unsafe(r.host)&&button('Mettre de côté…','',()=>openAside([r.host]),'link'));
   drop.setAttribute('aria-label','Retirer '+r.name);if(hold)hold.setAttribute('aria-label',hold.textContent+' · '+r.name);pickUp(td,drop,hold)
  }}]});
 const places=window.wxTableau.create({id:'avSites',label:'Contrôle par site',filter:true,tie:'site',sort:{key:'total',order:-1},rowLabel:r=>r.site,open:r=>open(r.rows,'Contrôle par site · '+r.site),empty,columns:[
  {key:'site',title:'Site',pinned:true,min:150,value:r=>r.site},
  ...[['total','Cochés'],['reachable','Joignables'],['errors','Erreurs'],['identity','UUID à vérifier'],['eligible','Éligibles']].map(([key,title])=>({key,title,type:'number',min:100,value:r=>r[key]}))]});
 // Montrer un groupe dans Postes en gardant les cases cochées.
 function open(rows,label){if(rows.length&&window.show('Postes')!==false)screen.group(rows,label)}
 // Un seul tableau ouvert à la fois, sinon le panneau repousse les vagues hors de l’écran. Il se remplit une fois affiché.
 const fold=(id,title,grid,fill)=>{const d=named(id,el('details'));d.name='avFold';d.append(el('summary','',title),grid.tools(),grid.root);d.ontoggle=()=>{if(d.open)requestAnimationFrame(fill)};return d};
 const fillWhy=()=>why.setData(picked,{view:only?picked.filter(r=>reasons.get(r)?.main.key===only):picked,keep:true,twin:old=>picked.find(r=>r.index===old.index)}),fillPlaces=()=>{const all=judge.bySite(picked,reasons);places.setData(all,{keep:true,twin:old=>all.find(r=>r.site===old.site)})};
 const whyFold=fold('avWhy','Motif de chaque poste',why,fillWhy),placeFold=fold('avPlaces','Contrôle par site',places,fillPlaces);
 area.append(el('h3','','Contrôle de la sélection'),chips,cuts,said,pilotBox,whyFold,placeFold,asideBox);
 function draw(){
  const on=can('selectionCheck'),snapshot=screen.snapshot(),given=[...aside.values()];
  picked=snapshot?screen.checked():[];reasons=assess(picked);area.hidden=!snapshot||!on&&!given.length;
  for(const n of [chips,cuts,said,whyFold,placeFold])n.hidden=!on||!picked.length&&n!==cuts;
  // Un relevé, un filtre ou un tri plus récent rend la proposition sans objet : ses postes ne sont plus ceux de l’écran.
  if(!on||!same(proposed,screen.view()))pilotBox.hidden=true;
  if(mark&&!same(mark,picked)){mark=null;said.replaceChildren()}
  const held=chips.contains(document.activeElement)?document.activeElement.dataset.reason:'';
  const found=judge.summary(reasons);if(!found.some(x=>x.key===only))only='';
  chips.replaceChildren(...found.map(x=>{
   const b=button(x.title,'',()=>{only=only===x.key?'':x.key;whyFold.open=true;draw()});b.append(el('strong','',num(x.count)));
   b.dataset.blocks=x.blocks;b.dataset.reason=x.key;b.setAttribute('aria-pressed',String(only===x.key));b.title=x.key==='aside'?'Écartés des vagues, des campagnes et des envois.':!x.blocks?'Ce motif n’empêche pas l’envoi.':['offline','unknown'].includes(x.key)?'Écartés des vagues avec « Joignables uniquement ». Un envoi direct les vise quand même.':'WAPT ne peut pas viser ces postes de façon sûre. Retirez-les avant un envoi direct.';return b
  }));
  if(held)(chips.querySelector('[data-reason='+held+']')||chips.firstElementChild)?.focus();
  for(const {b,title,keys} of cutters){const n=judge.without(picked,reasons,keys).removed.length;b.lastElementChild.textContent=title+' ('+num(n)+')';b.disabled=!n}
  propose.disabled=!screen.view().length;
  if(whyFold.open)fillWhy();if(placeFold.open)fillPlaces();
  asideBox.hidden=!given.length;
  asideBox.replaceChildren(el('strong','','Mis de côté pour la session'),...given.map(x=>{const b=button('Rendre aux lots','',()=>setAside([x],''),'link');b.setAttribute('aria-label','Rendre aux lots · '+x.name);return box('',el('span','',x.name+' · '+x.reason),b)}));
  waves();panel?.draw()
 }

 // --- Vagues en direct, avant tout clic. Même découpage que Rust (Tests/decoupage.json).
 const siteWaves=window.wxTableau.create({id:'avWaves',label:'Répartition des vagues par site',filter:true,tie:'site',sort:{key:'total',order:-1},rowLabel:r=>r.site,empty:()=>'Aucun poste retenu.',columns:[
  {key:'site',title:'Site',pinned:true,min:150,value:r=>r.site},
  ...[['total','Postes retenus'],['pilot','Dans le pilote'],['waves','Vagues'],['out','Non retenus']].map(([key,title])=>({key,title,type:'number',min:105,value:r=>r[key]}))]});
 let table=[];
 const waveFold=fold('avWaveSites','Répartition par site',siteWaves,()=>siteWaves.setData(table,{keep:true,twin:old=>table.find(r=>r.site===old.site)}));
 function waves(){
  const root=$('wavePreview'),settings=window.wxWaves?.settings(),info=window.wxPostes.batchInfo(),all=codes();
  if(!root)return;
  if(!can('wavePreview')||!info.indices.length||!all)return root.replaceChildren();
  if(!settings)return root.replaceChildren(el('small','note warning','Pilote de 0 à 50 postes, vagues de 1 à 1 000 postes.'));
  const byIndex=new Map(screen.checked().map(r=>[r.index,r])),rows=info.indices.map(i=>byIndex.get(i));
  const plan=judge.waves(rows,{codes:rows.map(r=>isAside(r.host)&&!judge.blocks({ambiguous:'shared',invalid:'invalid'}[all[r.index]])?'aside':all[r.index]),...settings});
  const lead=plan.waves[0]?.title.startsWith('Pilote'),full=lead&&plan.waves.length===1?settings.pilot:settings.size,rest=plan.waves.length&&plan.last<full?plan.last:0;
  const out=[[plan.excluded,'identité à vérifier','identités à vérifier'],[plan.offline,'hors ligne ou d’état inconnu','hors ligne ou d’état inconnu'],[plan.aside,'mis de côté','mis de côté'],[plan.spare,'autre poste des mêmes sites','autres postes des mêmes sites']].filter(([list])=>list.length);
  const dropped=out.reduce((n,[list])=>n+list.length,0),kept=rows.length-dropped;
  const alone=plan.waves.length===1,tail=rest&&!(lead&&alone),first=plan.waves.length&&plural(plan.waves[0].rows.length,'poste');
  const text=!plan.waves.length?'Aucune vague : aucun des postes cochés n’est retenu.':alone?(lead?'Pilote de '+first+' · aucune autre vague':'Sans pilote · une seule vague de '+first):[lead?'Pilote de '+first:'Sans pilote',plural(plan.count,'vague'),'plus grande vague : '+plural(plan.largest,'poste'),tail?'dernière vague : '+plural(rest,'poste'):'dernière vague complète'].join(' · ');
  const strip=box('av-strip'),part=(cls,n,label,title)=>{const i=el('i',cls,n/rows.length>.07?label:'');i.style.flex=n+' 1 0';i.title=title;strip.append(i)},seen=plan.waves.slice(0,60);
  strip.setAttribute('role','img');strip.setAttribute('aria-label',text);
  seen.forEach((w,i)=>part(!i&&lead?'av-pilot':i===plan.waves.length-1&&rest?'av-last':'av-wave',w.rows.length,num(w.rows.length),w.title+' · '+plural(w.rows.length,'poste')+' · '+plural(w.sites,'site')));
  if(plan.waves.length>60)part('av-wave',plan.waves.slice(60).reduce((n,w)=>n+w.rows.length,0),'…',plural(plan.waves.length-60,'autre vague','autres vagues'));
  if(dropped)part('av-out',dropped,num(dropped),plural(dropped,'poste non retenu','postes non retenus'));
  const legend=box('av-legend',...[lead&&['av-pilot','Pilote : part en premier, à vérifier avant la suite'],plan.count>(tail?1:0)&&['av-wave','Vague suivante'],tail&&['av-last','Dernière vague : '+plural(rest,'poste')],dropped&&['av-out','Non retenus : '+out.map(([list,one,many])=>num(list.length)+' '+(list.length>1?many:one)).join(', ')]].filter(Boolean).map(([cls,label])=>{const s=el('span');s.append(el('i',cls),label);return s}));
  const groups=new Map(),at=r=>{const title=judge.siteTitle(r),key=clean(r.site).toUpperCase();if(!groups.has(key))groups.set(key,{site:title,total:0,pilot:0,waves:0,out:0});return groups.get(key)};
  plan.waves.forEach((w,i)=>{const here=new Set();for(const r of w.rows){const g=at(r);g.total++;if(!i&&lead)g.pilot++;here.add(g)}for(const g of here)g.waves++});
  for(const [list] of out)for(const r of list)at(r).out++;
  table=[...groups.values()];
  const absent=settings.mode==='one'?table.filter(g=>!g.total).map(g=>g.site):[];
  waveFold.firstElementChild.textContent='Répartition par site · '+plural(table.filter(g=>g.total).length,'site');
  root.replaceChildren(box('',el('strong','',text),el('small','',' · '+plural(kept,'poste retenu','postes retenus')+' sur '+num(rows.length))),strip,legend,...absent.length?[el('small','note warning','Aucun poste joignable retenu pour : '+absent.slice(0,12).join(', ')+(absent.length>12?' et '+plural(absent.length-12,'autre site','autres sites'):'')+'.')]:[],waveFold);
  if(waveFold.open)siteWaves.setData(table,{keep:true,twin:old=>table.find(r=>r.site===old.site)})
 }

 // --- Un seul panneau avant l’envoi. pilotage.js lui donne ses boutons, ses paquets et ses réponses.
 let panel=null;
 const labels={ok:['Prêt','ok'],warn:['À vérifier','warn'],unknown:['Inconnu','']};
 function preflight({verify,note,packages}){
  const root=named('avant',el('section','card pa-card')),title=el('h2','','Avant l’envoi'),verdict=el('span','tag'),points=el('dl'),extra=window.wxEtendu?.button();
  verdict.id='avVerdict';verdict.setAttribute('role','status');
  root.append(box('between',box('title-row fill',box('icon-box',window.icon('shield')),box('fill',box('pc-bar',title,verdict),note)),box('pc-bar av-tools',extra,verify)),points);
  let seen=null,client=null;
  panel={root,
   // Réponse du contrôle, ou du dépôt relu pendant une préparation. Elle ne vaut que pour ces paquets.
   take(data,names){if('available' in data)client={available:data.available,version:data.version,reason:data.reason,certificate:data.certificate||null};if(data.catalog)seen={names,at:Date.now(),...data.catalog};this.draw()},
   clear(){seen=client=null;this.draw()},
   draw(){
    points.hidden=verdict.hidden=!can('preflight');if(points.hidden)return;
    const names=packages(),known=seen?.names&&names&&same(seen.names,names)?seen:null,hosts=screen.snapshot()?screen.checked():[],kept=hosts.filter(r=>!isAside(r.host));
    const found=judge.checks({rows:kept,map:assess(kept),packages:names?known?.packages||null:undefined,repoIssue:!names?.length?'Choisissez un paquet.':known?.error||'',
     extended:window.wxEtendu?.at?{get:window.wxEtendu.data}:null,client,certificate:client?.certificate,hidden:window.wxPostes.picked().masked.length,stale:!!window.wxCoupure?.stale(),ago:ms=>format.date(ms)});
    const state=judge.verdict(found),count=s=>found.filter(x=>x.state===s).length;
    verdict.className='tag '+labels[state][1];verdict.textContent=state==='ok'?'Prêt':[count('warn')&&num(count('warn'))+' à vérifier',count('unknown')&&plural(count('unknown'),'inconnu')].filter(Boolean).join(' · ');
    points.replaceChildren(...found.map(x=>{
     const item=el('div'),head=el('dt'),body=el('dd'),read=x.key==='repo'&&known?.packages?format.readNode(known.at):null;item.dataset.check=x.key;item.dataset.state=x.state;
     head.append(el('span','',x.title),el('span','tag '+labels[x.state][1],labels[x.state][0]));body.append(el('strong','',x.value));
     if(x.detail)body.append(el('small','',x.detail));if(read){const s=el('small');s.append(read);body.append(s)}
     if(x.rows.length&&x.rows.length<kept.length){const b=button('Voir '+plural(x.rows.length,'poste'),'',()=>open(x.rows,'Avant l’envoi · '+x.title),'link');b.setAttribute('aria-label',b.textContent+' · '+x.title);body.append(b)}
     item.append(head,body);return item
    }))
   }};
  // Le premier dessin attend que l’écran ait posé son panier.
  return panel
 }
 // Ce que le dépôt répond pour cette demande, dans la fenêtre de confirmation.
 function repository(catalog){
  if(!catalog||!can('preflight'))return null;
  const list=Array.isArray(catalog.packages)?catalog.packages:null,root=box(''),out=named('avRepo',box('note',root));
  if(!list)root.append(el('strong','','Dépôt non lu, version inconnue. '),clean(catalog.error));
  else for(const p of list){
   const versions=(p.variants||[]).map(v=>v.version).filter(Boolean),adds=(p.adds||[]).map(a=>a.name+' '+a.version);
   root.append(box('',el('strong','',p.name+' · '+(versions.length?'version '+[...new Set(versions)].join(' ou '):'absent du dépôt')),adds.length?' · L’agent ajoutera '+adds.join(', ')+'.':'',...(p.notes||[]).map(text=>el('small','',' '+text))))
  }
  const doubt=!list||list.some(p=>p.level!=='ready');out.classList.toggle('warning',doubt);
  if(list)root.append(el('small','','Le dépôt est relu juste avant l’envoi. Un écart ferme la demande sans rien envoyer.'));
  return out
 }
 window.wxPreenvoi={preflight,repository,isAside,setAside:openAside,get aside(){return [...aside.values()]}};
 const forget=()=>{aside=new Map();only='';said.textContent='';pilotBox.hidden=true;panel?.clear();changed()};
 for(const event of ['wxClear','wxLogout'])window.addEventListener(event,forget);
 for(const event of ['wxSelection','wxExtended','wxData'])window.addEventListener(event,draw);
 // Le module des coupures note l’état du relevé pendant le même évènement.
 window.addEventListener('wxStale',()=>queueMicrotask(draw));
 window.addEventListener('wxWaves',waves);
 // Rust oublie la liste quand la fonction est coupée ou quand un autre compte se connecte.
 let owner='';
 window.addEventListener('wxFeaturesChanged',()=>{if(!can('setAside'))aside=new Map();changed()});
 window.addEventListener('wxData',e=>{const who=[e.detail?.server,e.detail?.user].join(' ').toLowerCase();if(owner&&who!==owner){aside=new Map();changed()}owner=who});
 draw()
})();
