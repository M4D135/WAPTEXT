;(()=>{
 'use strict';
 // « Depuis hier » compare le relevé gardé un jour précédent au relevé affiché. « Par où commencer » range
 // les nouveautés du dernier chargement et l’existant. Rien n’est coché, rien n’est envoyé.
 const R=window.wxResume,V=window.wxSupervision.vues,{number,plural,dateNode}=window.wxFormat;
 const can=key=>window.wxFeatures?.can('Supervision')!==false&&window.wxFeatures?.can(key)!==false;
 const box=(css,...nodes)=>{const n=el('div',css);n.append(...nodes);return n};
 const press=(text,image,kind,run)=>{const b=button(text,image,kind,()=>{if(!locked()&&!b.disabled)run()});b.type='button';return b};
 const short=stamp=>window.wxJours.short(stamp);
 // Critère de Postes d’une mesure entière. Un groupe « nouveau » n’en a pas : sa liste exacte s’ouvre.
 const WRITTEN={erreur:{scope:'error'},auditError:{scope:'auditError'},stale:{scope:'stale',days:30},upgrade:{scope:'upgrade'}};
 const hosts=rows=>rows.map(r=>r.h);

 // --- Changements depuis le chargement précédent de la session
 let memo=null;
 function changes(){
  const ref=window.wxJours.reference(),now=window.wxJours.current();
  if(!ref?.rows||!now||now.partial||now.stale)return null;
  if(memo?.ref!==ref||memo.now!==now)memo={ref,now,found:R.since(ref.rows,now.rows,{at:ref.at,now:now.at})};
  return {...memo.found,from:ref.stamp,to:now.stamp,shift:R.comparable(ref.point,now.point),incomplete:!!now.snap?.insights?.incomplete}
 }
 let open=false;
 const DOUBT='Le périmètre visible peut changer avec vos droits : un poste apparu n’est pas forcément neuf.';
 function band(){
  if(!can('whereToStart')||!window.wxJours.current())return null;
  const c=changes(),n=box('sv-band');n.id='svNews';n.append(icon('scan'));
  const list=c?[[c.error,'passé en erreur','passés en erreur','Postes passés en erreur'],[c.offline,'passé hors ligne','passés hors ligne','Postes passés hors ligne'],[c.appeared,'poste apparu','postes apparus','Postes apparus']].filter(([rows])=>rows.length):[];
  n.append(el('span','',!c?'Un second relevé dira ce qui a changé.':(list.length?'Depuis le relevé du ':'Ni nouvelle erreur, ni nouveau hors ligne, ni apparition depuis le relevé du ')+short(c.from)+(list.length?' :':'.')));
  if(c?.error.length)n.dataset.tone='bad';
  for(const [rows,one,many,title] of list){const b=press(number(rows.length)+' '+(rows.length>1?many:one),'','link',()=>V.open(hosts(rows),title,null));b.title='Ouvrir dans Postes · '+title;b.dataset.news=title;n.append(b)}
  if(c?.shift)n.append(el('span','sv-stale',c.shift));
  const go=press(open?'Fermer le plan':'Par où commencer','',open?'soft':'outline',()=>{open=!open;V.redraw();queueMicrotask(()=>queueMicrotask(()=>$('svPlanOpen')?.focus({preventScroll:true})))});
  go.id='svPlanOpen';go.setAttribute('aria-expanded',String(open));n.append(go);
  if(!open)return n;
  const out=box('sv-news');out.append(n,plan(c));return out
 }
 const LEVEL={bad:'Urgent',warn:'À vérifier',info:'À prévoir'};
 function plan(c){
  const now=window.wxJours.current(),card=box('card vl-plan'),steps=el('ol'),groups=R.plan(now.rows,{changes:c,now:now.at});
  card.setAttribute('role','region');card.setAttribute('aria-label','Par où commencer');
  card.append(el('h2','','Par où commencer'),el('small','','Du plus grave au moins grave, puis du plus grand nombre de postes au plus petit. Un poste peut figurer dans plusieurs lignes. Rien n’est coché ni envoyé. '+DOUBT+(c?.incomplete?' La dernière lecture est incomplète.':'')));
  for(const g of groups){
   const row=el('li'),tag=el('span','tag wx-state',LEVEL[g.level]);tag.dataset.tone=g.level;
   const go=press('Ouvrir '+plural(g.count,'poste'),'right','link',()=>V.open(hosts(g.rows),g.title,WRITTEN[g.key]?[WRITTEN[g.key]]:null));
   go.setAttribute('aria-label',g.title+' · ouvrir '+plural(g.count,'poste')+' dans Postes');
   row.append(tag,el('strong','',g.title),el('small','',g.fresh?'nouveau depuis le relevé précédent':''),go);steps.append(row)
  }
  card.append(groups.length?steps:el('p','','Rien à traiter dans les données lues.'));return card
 }
 V.band(band);

 // --- Vue « Depuis hier »
 let kept=null,state='',reason='',asked=null,shown='';
 function read(){
  const snap=window.wxSource.current();
  if(!snap||asked===snap&&!(reason==='cut'&&can('keepFleet')))return;
  asked=snap;kept=null;state='wait';reason='';
  if(!can('keepFleet')){state='none';reason='cut';return}
  const sent=send('KeptFleet',{},{direct:true,own:true,quiet:true,drop(){if(asked===snap){state='failed';reason='Lecture interrompue.';V.redraw()}},reply(r){
   if(asked!==snap||window.wxSource.current()!==snap)return;
   if(r.closed===true){window.wxSource.expire(r);return}
   const d=r.data||{};
   if(!r.ok){state='failed';reason=str(r.error)||'Relevé gardé illisible.'}
   else if(!d.hosts){state='none';reason=d.days>0?'later':'off'}
   else{const rows=d.hosts.map(window.wxDashboard.normalize),at=window.wxFormat.instant(d.stamp)?.time;kept={rows,at,stamp:d.stamp,point:R.daily(rows,{now:at})};state='ready'}
   V.redraw()
  }});
  if(!sent){asked=null;setTimeout(()=>{if(V.is('hier'))read()},600)}
 }
 // Comptes verrouillés : l’indicateur de l’annuaire, avec sa mesure précédente. Aucun nom n’est gardé.
 function lockouts(){
  const list=V.adWidgets(),i=list.findIndex(w=>w.metricLabel==='Utilisateurs verrouillés'),w=list[i],allowed=can('Annuaire')&&can('adDesk')&&can('adSupervision');
  const out={key:'locked',title:'Comptes verrouillés',tone:'warn',count:null,note:'',open:null};
  if(!allowed)return {...out,note:'L’annuaire ou sa supervision est désactivé dans les réglages.'};
  if(!w||w.value==null)return {...out,note:w?'Relisez l’indicateur « '+w.title+' » dans Annuaire, Supervision AD.':'Ajoutez l’indicateur « Utilisateurs verrouillés » dans Annuaire, Supervision AD.',action:'Annuaire',open:()=>show('Annuaire')};
  const old=arr(w.history).filter(p=>Number.isFinite(p?.value)).map(p=>({...p,at:V.measured(p.label)})).filter(p=>p.at<new Date().setHours(0,0,0,0)).at(-1),stale=Number.isFinite(w.expiresAt)&&Date.now()>=w.expiresAt*1000;
  return {...out,count:w.value,note:[w.scope,'lu le '+window.wxFormat.date(w.at*1000,{relative:false}),stale&&'à relire',old?number(old.value)+' le '+window.wxFormat.date(old.at,{relative:false}):'aucune mesure d’un jour précédent'].filter(Boolean).join(' · '),action:'Annuaire',open:()=>show('Annuaire',{op:'deskWidgetOpen',key:String(i)})}
 }
 const demo=()=>{const r=window.wxJours.reference();return r&&{rows:r.rows,at:r.at,stamp:r.stamp,point:r.point}};
 let grid=null;
 function draw(host){
  grid=null;
  const now=window.wxJours.current(),base=V.demo()?demo():kept;
  if(!V.demo())read();
  if(!base){
   if(state==='failed'){host.append(window.wxVide({title:'Relevé précédent non lu',text:reason,actions:[{label:'Relire',image:'rotate',main:true,run(){asked=null;state='';V.redraw()}}]}));return}
   if(state!=='none'){const p=el('p','','Lecture du relevé gardé…');p.setAttribute('role','status');host.append(p);return}
   const off=reason==='off';
   host.append(window.wxVide({title:'Aucun relevé d’un jour précédent',image:'history',
    text:reason==='cut'?'La conservation du relevé est désactivée dans Réglages, Fonctionnalités. Sans relevé gardé, il n’y a rien à comparer.':off?'Pour voir ce qui a changé depuis hier, la console doit garder le dernier relevé complet du parc. Il contient les noms des postes, reste chiffré dans votre profil Windows et s’efface dans Réglages.':
     'La conservation est activée. Le relevé d’aujourd’hui est gardé. La comparaison apparaîtra demain, après le premier chargement.',
    actions:off?[{label:'Choisir une durée',image:'settings',main:true,run(){asked=null;show('Reglages');const n=$('wxKept');n.open=true;n.scrollIntoView({block:'start'});$('wxKeptDays').focus({preventScroll:true})}}]:[]}));return
  }
  const c=R.since(base.rows,now.rows,{at:base.at,now:now.at}),shift=R.comparable(base.point,now.point||R.daily(now.rows,{now:now.at})),part=now.partial||now.stale;
  const line=(key,title,tone,rows,note='')=>({key,title,tone,rows,count:rows.length,note});
  const status=base.rows.some(r=>r.status)&&now.rows.some(r=>r.status),dated=base.rows.some(r=>Number.isFinite(r.contact))&&now.rows.some(r=>Number.isFinite(r.contact)),net=base.rows.some(r=>r.reach!=='unknown')&&now.rows.some(r=>r.reach!=='unknown');
  const unknown=l=>({...l,count:null,rows:[],note:'Donnée absente d’un des deux relevés.'});
  const lines=[
   (status?x=>x:unknown)(line('error','Nouveaux postes en erreur','bad',c.error)),
   line('audit','Audits passés en erreur','bad',c.audit),
   (net?x=>x:unknown)(line('offline','Postes passés hors ligne','warn',c.offline)),
   (dated?x=>x:unknown)(line('back','Postes revenus','ok',c.back,'De nouveau vus après plus de 30 jours de silence.')),
   (status?x=>x:unknown)(line('fixed','Postes sortis d’erreur','ok',c.fixed)),
   (part?unknown:x=>x)(line('appeared','Postes apparus','info',c.appeared,'Absents du relevé précédent. Ils peuvent aussi venir d’un changement de droits.')),
   {...(part?unknown:x=>x)(line('missing','Postes hors du relevé actuel','warn',c.missing,'Supprimés de WAPT, déplacés ou hors de vos droits : rien ne permet de trancher.')),action:'Voir la liste'},
   lockouts()
  ];
  if(part)for(const l of lines)if(['appeared','missing'].includes(l.key))l.note=now.partial?'Relevé partiel : une absence ne se compte pas.':'Relevé périmé : une absence ne se compte pas.';
  const run=l=>{if(l.open)l.open();else if(l.key==='missing'){shown=shown==='missing'?'':'missing';V.redraw()}else V.open(hosts(l.rows),'Depuis hier · '+l.title,null)};
  const usable=l=>l.open||l.count>0&&(l.key==='missing'||!V.demo());
  grid=window.wxTableau.list({label:'Depuis hier',search:false,rows:lines,columns:[
   {key:'title',title:'Changement',pinned:true,value:l=>l.title,text:l=>l.title},
   {key:'count',title:'Nombre',type:'number',value:l=>l.count,text:l=>l.count===null?'–':number(l.count),cell(l,td){td.textContent=l.count===null?'–':number(l.count);if(l.count)td.dataset.tone=l.tone}},
   {key:'note',title:'À savoir',value:l=>l.note,text:l=>l.note},
   {key:'open',title:'Ouvrir',act:true,value:()=>'',text:()=>'',cell(l,td){if(!usable(l))return;const b=press(l.key==='missing'&&shown?'Masquer la liste':l.action||'Ouvrir','right','link',()=>run(l));b.setAttribute('aria-label',(l.action||l.key==='missing'?b.textContent.trim():'Ouvrir dans Postes')+' · '+l.title);b.tabIndex=-1;b.dataset.since=l.key;td.append(b)}}
  ],open:(l,e)=>{if(e.type==='keydown'&&usable(l))run(l)}});
  const head=el('p','sv-scope','Relevé gardé du '+short(base.stamp)+', '+plural(base.rows.length,'poste')+' · relevé affiché du '+short(now.stamp)+', '+plural(now.rows.length,'poste')+' · parc entier');
  const card=box('card jr-card',el('h2','','Depuis hier'),head);
  if(new Date(now.at).setHours(0,0,0,0)-new Date(base.at).setHours(0,0,0,0)>1.5*864e5)card.append(el('small','','Aucun relevé n’a été gardé hier. La comparaison part du dernier jour gardé.'));
  if(shift)card.append(el('p','note warning',shift+' Les changements peuvent venir de vos droits ou d’un filtre du serveur.'));
  if(c.uncertain)card.append(el('small','',plural(c.uncertain,'fiche')+' sans UUID sûr : '+(c.uncertain>1?'elles ne sont pas comparées.':'elle n’est pas comparée.')));
  card.append(grid.root);host.append(card);
  if(shown==='missing'&&c.missing.length&&!part)host.append(box('card jr-card',el('h2','','Postes hors du relevé actuel'),window.wxTableau.list({label:'Postes hors du relevé actuel',rows:c.missing,columns:[
   {key:'name',title:'Poste',pinned:true,value:r=>r.name||'Sans nom',text:r=>r.name||'Sans nom'},{key:'site',title:'Site',value:r=>r.site||'',text:r=>r.site||'–'},
   {key:'contact',title:'Dernier contact',value:r=>r.contact,text:r=>Number.isFinite(r.contact)?window.wxFormat.date(r.contact,{relative:false}):'–',cell(r,td){td.append(Number.isFinite(r.contact)?dateNode(r.contact):'–')}}
  ]}).root))
 }
 for(const name of ['wxClear','wxData'])window.addEventListener(name,()=>{kept=asked=memo=null;state=shown='';if(name==='wxClear')open=false});
 V.add({id:'hier',title:'Depuis hier',icon:'bell',feature:'sinceYesterday',draw,print:()=>({title:'Depuis hier',sections:grid?[{title:'',...grid.grid.matrix()}]:[]})});
 document.head.append(el('style','',`
 .vl-plan{display:flex;flex-direction:column;gap:9px}.vl-plan h2{margin:0;font-size:16px}.vl-plan ol{margin:0;padding:0;list-style:none;counter-reset:vl}
 .vl-plan li{display:grid;grid-template-columns:22px 92px minmax(0,auto) minmax(0,1fr) auto;align-items:center;gap:4px 10px;padding:5px 0;border-top:1px solid var(--line);counter-increment:vl;font-size:13px}.vl-plan li::before{content:counter(vl);color:var(--secondary);font-variant-numeric:tabular-nums}
 .vl-plan li .tag{justify-self:start}@media(max-width:760px){.vl-plan li{grid-template-columns:22px minmax(0,1fr) auto}.vl-plan li>small{display:none}.vl-plan li .tag{display:none}}
 `))
})();
