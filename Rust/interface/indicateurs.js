;(()=>{
 'use strict';
 // Widgets de conformité et indicateurs composés de Supervision. Tout part du relevé affiché et de ce qui a déjà
 // été lu dans cette fenêtre. Un poste sans donnée est compté à part, jamais avec les postes en règle.
 const R=window.wxRegles,{number,plural}=window.wxFormat,DAY=86400000;
 const clean=v=>typeof v==='string'||typeof v==='number'?String(v).trim():'',fold=v=>clean(v).toLowerCase();
 const can=key=>window.wxFeatures?.can(key)!==false;
 const NAMES={'conf-package':'Paquet attendu','conf-errors':'Paquets en erreur','conf-quality':'Qualité du relevé','conf-windows':'Dernier bilan Windows','conf-site':'Écarts de site','conf-inventory':'Inventaires anciens','conf-users':'Utilisateurs observés'};
 const TYPE={'conf-package':'ring','conf-errors':'bar','conf-quality':'bar','conf-windows':'ring','conf-site':'ring','conf-inventory':'column','conf-users':'ring'};
 const mine=metric=>metric==='rule'||Object.hasOwn(NAMES,metric);
 const names=()=>can('complianceWidgets')?NAMES:{};
 const unknowns=n=>plural(n,'inconnu'),of=list=>list.map(r=>r.h),point=(label,hosts)=>({label,value:hosts.length,hosts});

 // --- Paquet attendu : une lecture par paquet, sur demande, gardée tant que ce relevé est affiché.
 let readings=new Map(),failed=new Map(),asked='',catalog=[];
 // Les noms du dépôt déjà chargé dans cette fenêtre aident la saisie. Aucune lecture n’est lancée pour eux.
 window.addEventListener('wxCatalog',({detail})=>{catalog=[...new Set((detail?.packages||[]).map(p=>clean(p?.name)).filter(Boolean))].sort().slice(0,2000)});
 const told=()=>window.dispatchEvent(new Event('wxIndicators'));
 const reading=(name,snapshot)=>{const got=readings.get(fold(name));return got?.snapshot===snapshot?got:null};
 function ask(name){
  const key=fold(name),snapshot=window.wxSource.current();if(!snapshot||!key)return false;
  failed.delete(key);
  return window.wxSource.package(name,data=>{
   const now=window.wxSource.current();
   if(!now||now.revision!==snapshot.revision||fold(data?.package)!==key||!Array.isArray(data?.rows)){failed.set(key,'La réponse ne correspond pas au parc affiché.');told();return}
   // Une ligne écartée ou une réponse coupée : un poste sans ligne n’est plus « absent », il est inconnu.
   readings.set(key,{snapshot:now,rows:data.rows.map(r=>({...r,uuid:window.wxUuid.key(r)})),partial:!!clean(data.warning),warning:clean(data.warning),at:Date.now()});told()
  })
 }
 window.addEventListener('wxQuery',({detail:q})=>{
  if(q.op!=='package')return;
  const key=fold(q.arg);asked=q.status==='running'?key:'';
  if(q.status==='running'||q.status==='ok')failed.delete(key);else failed.set(key,clean(q.error)||'Lecture arrêtée.');
  told()
 });
 for(const name of ['wxClear','wxLogout'])window.addEventListener(name,()=>{readings=new Map();failed=new Map();asked='';catalog=[]});
 const STATES=[['ok','Conforme'],['absent','Absent'],['different','Version différente'],['error','En erreur'],['unknown','Inconnu']];
 const wanted=p=>p.name+(p.version?' '+(p.exact?'= ':'≥ ')+p.version:'');
 function packaged(w,rows,s){
  const want=w.package;if(!want?.name)return {missing:'Indiquez le paquet attendu.'};
  const got=reading(want.name,s.snapshot),key=fold(want.name);
  if(!got)return {missing:asked===key?'Lecture de '+want.name+' en cours…':failed.has(key)?'Paquet non lu. '+failed.get(key):'Installations de '+want.name+' non lues sur ce relevé.',need:'package'};
  // L’UUID se juge sur le parc entier : un filtre ne rend pas sûre une fiche en double.
  const issues=window.wxUuid.audit(s.snapshot).reasons;
  const found=window.wxConformite.evaluate({packages:[want]},new Map([[want.name,got]]),rows.map(r=>({uuid:window.wxUuid.key(r.h),h:r.h,uuidIssue:issues.has(r.h)})));
  const lists=Object.fromEntries(STATES.map(([state])=>[state,found.rows.filter(r=>r.state===state).map(r=>r.host.h)])),bad=[...lists.absent,...lists.different,...lists.error];
  const facts=STATES.filter(([k])=>k!=='unknown'&&lists[k].length).map(([k,label])=>k==='error'?number(lists[k].length)+' en erreur':plural(lists[k].length,label.toLowerCase(),k==='different'?'versions différentes':label.toLowerCase()+'s'));
  return {points:STATES.map(([k,label])=>point(label,lists[k])).filter(p=>p.value),bad,unknown:lists.unknown,need:'package',
   caption:[wanted(want),got.partial&&'lecture incomplète',...(w.type==='number'?facts:[])].filter(Boolean).join(' · '),warning:got.warning,from:{source:'Installations de '+want.name,time:got.at}}
 }
 function failing(rows,s,demo){
  if(demo)return {missing:'Indisponible en démonstration.'};
  const wide=window.wxEtendu;if(!can('extended'))return {missing:'Relevé étendu désactivé dans les réglages.'};
  if(!wide?.at)return {missing:'Relevé étendu non lu.',need:'extended'};
  const by=new Map(),bad=[],unknown=[],issues=window.wxUuid.audit(s.snapshot).reasons;
  for(const r of rows){
   const list=issues.has(r.h)?null:wide.data(r.h.uuid)?.failing;
   if(!Array.isArray(list)){unknown.push(r.h);continue}
   if(list.length)bad.push(r.h);
   for(const name of list){const k=fold(name);by.has(k)?by.get(k).hosts.push(r.h):by.set(k,{label:name,hosts:[r.h]})}
  }
  if(rows.length&&unknown.length===rows.length)return {missing:'Paquets en erreur absents du relevé étendu.'};
  // Un poste peut avoir deux paquets en erreur : les lignes ne s’additionnent pas.
  const points=[...by.values()].map(p=>point(p.label,p.hosts)).sort((a,b)=>b.value-a.value||a.label.localeCompare(b.label,'fr'));
  return {points,bad,unknown,raw:true,value:bad.length,caption:plural(points.length,'paquet')+' en erreur sur '+plural(bad.length,'poste'),from:{source:'Relevé étendu',time:wide.at}}
 }
 function quality(rows,s,now,demo){
  const Q=window.wxQualite;if(!Q)return {missing:'Contrôle de la qualité indisponible.'};
  const got=Q.audit(s.snapshot),inside=new Set(of(rows)),bad=of(rows).filter(h=>got.all.has(h)),dated=r=>Number.isFinite(r.contact)&&Number.isFinite(r.inventory);
  const points=Q.checks.map(([key,label])=>point(label,[...got.matches.get(key)].filter(h=>inside.has(h)))).filter(p=>p.value).sort((a,b)=>b.value-a.value);
  return {points,bad,unknown:of(rows.filter(r=>!dated(r)&&!got.all.has(r.h))),raw:true,value:bad.length,
   caption:'Fiches à vérifier'+(got.serial||demo?'':' · numéros de série non comparés')}
 }
 // Le bilan nomme des postes, pas des fiches : un nom porté par deux fiches ne désigne personne.
 function windows(rows,s,demo){
  if(demo)return {missing:'Indisponible en démonstration.'};
  const fleet=window.wxFleet;if(!fleet?.rows?.length)return {missing:'Aucun bilan Windows lu dans cette fenêtre.',need:'windows'};
  const names=h=>[...new Set([h.name,h.fqdn].map(v=>fold(v).replace(/\.$/,'')).flatMap(v=>v?[v,v.split('.')[0]]:[]))],owners=new Map(),states=new Map(),unknown=[];
  for(const h of s.snapshot.hosts)for(const n of names(h))owners.set(n,(owners.get(n)||0)+1);
  const seen=new Map();for(const r of fleet.rows){const n=fold(r.name).replace(/\.$/,'');seen.set(n,seen.has(n)?null:r)}
  let matched=0;
  for(const r of rows){
   const hit=names(r.h).filter(n=>owners.get(n)===1).map(n=>seen.get(n)).find(Boolean),state=clean(hit?.status);
   if(!state){unknown.push(r.h);continue}
   matched++;states.set(state,[...states.get(state)||[],r.h])
  }
  if(!matched)return {missing:'Le dernier bilan ne contient aucun poste de ce périmètre.',need:'windows'};
  const points=[...states].map(([label,hosts])=>point(label,hosts)).sort((a,b)=>b.value-a.value),bad=points.filter(p=>p.label!=='OK').flatMap(p=>p.hosts);
  if(unknown.length)points.push(point('Non interrogé',unknown));
  return {points,bad,unknown,caption:number(matched)+' postes lus sur '+number(rows.length)+(fleet.partial?' · bilan incomplet':''),from:{source:'Bilan Windows',time:fleet.at}}
 }
 function sites(rows){
  if(rows.length&&rows.every(r=>typeof r.h.siteIssue!=='string'))return {missing:window.wxDashboard.absent};
  const by=new Map(),unknown=[],good=[];
  for(const r of rows){const v=r.h.siteIssue;if(typeof v!=='string'||v==='À identifier')unknown.push(r.h);else if(!clean(v))good.push(r.h);else by.set(v,[...by.get(v)||[],r.h])}
  const gaps=[...by].map(([label,hosts])=>point(label,hosts)).sort((a,b)=>b.value-a.value),bad=gaps.flatMap(p=>p.hosts);
  return {points:[...gaps,point('Sans écart signalé',good),point('Site inconnu',unknown)].filter(p=>p.value),bad,unknown,caption:'Nom, unité et site AD comparés'}
 }
 function inventories(rows,now,days){
  if(rows.length&&!rows.some(r=>Number.isFinite(r.inventory)))return {missing:window.wxDashboard.absent};
  const age=r=>!Number.isFinite(r.inventory)||r.inventory>now+DAY?null:(now-r.inventory)/DAY,steps=[30,90,180].includes(days)?[30,90,180]:[...new Set([days,30,90,180])].sort((a,b)=>a-b);
  const unknown=rows.filter(r=>age(r)===null),points=steps.map((max,i)=>point((i?'De '+(steps[i-1]+1)+' à '+max:max+' au plus')+' j',of(rows.filter(r=>age(r)!==null&&age(r)<=max&&(!i||age(r)>steps[i-1])))));
  points.push(point('Plus de '+steps.at(-1)+' j',of(rows.filter(r=>age(r)>steps.at(-1)))),point('Date inconnue ou future',of(unknown)));
  return {points:points.filter(p=>p.value),bad:of(rows.filter(r=>age(r)!==null&&age(r)>days)),unknown:of(unknown),caption:'Inventaire de plus de '+plural(days,'jour')}
 }
 // Le nombre d’utilisateurs suffit ici. Les noms restent dans Postes, où ils se masquent.
 function users(rows){
  const list=r=>[...new Set(clean(r.h.user).split(/[,;]+/).map(fold).filter(Boolean))],one=[],many=[],unknown=[],all=new Set();
  for(const r of rows){const seen=list(r);seen.forEach(u=>all.add(u));(seen.length>1?many:seen.length?one:unknown).push(r.h)}
  if(rows.length&&unknown.length===rows.length)return {missing:window.wxDashboard.absent};
  return {points:[point('Un utilisateur',one),point('Plusieurs utilisateurs',many),point('Aucun utilisateur lu',unknown)].filter(p=>p.value),bad:[...one,...many],unknown,caption:plural(all.size,'compte')+' distinct'+(all.size>1?'s':'')}
 }
 function ruled(w,rows,s,now){
  const rule={title:w.title||'Règle',...w.when},wrong=R.check(rule);if(wrong.length)return {missing:wrong[0]};
  const blank=R.blank(rule,s.rows);if(blank.length)return {missing:'Champ absent du relevé : '+blank.join(', ')+'.'};
  const got=R.evaluate(rule,rows,now),label=R.label(rule),tally={matched:got.matched.length,excluded:got.excluded.length,unknown:got.unknown.length};
  if(rows.length&&tally.unknown===rows.length)return {missing:'Donnée inconnue pour ces postes.',about:label,tally};
  // Au-delà de ce que le type montre, le reste est réuni par Supervision.
  return {value:tally.matched,hosts:of(got.matched),points:got.groups.map(g=>point(g.title,of(g.rows))),bad:of(got.matched),unknown:of(got.unknown),caption:label+' · '+number(tally.excluded)+' exclus',about:label,tally,same:true}
 }
 // Un chiffre clé compte les postes à voir. Une répartition montre tous les postes, inconnus compris.
 function read(w,rows,s,{now,demo}){
  if(w.metric==='rule'&&!can('ownRules'))return {missing:'Règles composées désactivées dans les réglages.'};
  if(w.metric!=='rule'&&!can('complianceWidgets'))return {missing:'Widgets de conformité désactivés dans les réglages.'};
  if(!s.snapshot.hosts.length)return {missing:'Relevé vide.'};
  if(demo&&w.metric==='conf-package')return {missing:'Indisponible en démonstration.'};
  const got=({rule:()=>ruled(w,rows,s,now),'conf-package':()=>packaged(w,rows,s),'conf-errors':()=>failing(rows,s,demo),'conf-quality':()=>quality(rows,s,now,demo),'conf-windows':()=>windows(rows,s,demo),
   'conf-site':()=>sites(rows),'conf-inventory':()=>inventories(rows,now,s.days),'conf-users':()=>users(rows)})[w.metric]();
  if(got.missing)return got;
  const known=rows.length-got.unknown.length,part=w.type==='number'||got.raw||got.same;
  // Rien de connu dans ce périmètre : un zéro dirait que tout va bien.
  if(rows.length&&!known&&w.metric!=='conf-quality')return {missing:'Donnée inconnue pour ces postes.',need:got.need,unknown:got.unknown,about:got.about};
  const {bad,same,...out}=got;
  return {...out,value:part?bad.length:rows.length,hosts:part?bad:of(rows),...(w.type==='number'?{denominator:rows.length}:{}),aside:got.unknown.length?' · '+unknowns(got.unknown.length):'',caption:got.caption+(got.unknown.length?' · '+unknowns(got.unknown.length):'')}
 }

 // --- Assistant « Nouvelle règle ». Les champs, les conditions et les valeurs viennent de listes fermées.
 const SHOW={number:'Chiffre clé',bar:'Barres',column:'Colonnes',ring:'Anneau',table:'Tableau'};
 const splits=()=>Object.fromEntries(R.fields.filter(f=>f.type!=='age').map(f=>[f.key,f.title]));
 const field=key=>R.fields.find(f=>f.key===key);
 function assistant({ui,old,id,rows,whole,read,save}){
  const {modal,label,select,input,box}=ui,list=box('sv-conditions'),title=input(old?.title||'',64);let named=!!old,items=[];
  list.id='svConditions';list.setAttribute('role','group');list.setAttribute('aria-label','Conditions');
  const type=select('Afficher',SHOW,old?.type&&SHOW[old.type]?old.type:'number'),split=select('Répartir par',splits(),old?.when.split||'site'),place=label('Répartir par',split);
  const live=box('sv-rule'),sentence=el('p','sv-sentence'),counts=box('sv-counts'),preview=box('sv-frame sv-preview'),wrong=el('p','sv-error');
  live.id='svRulePreview';sentence.setAttribute('role','status');wrong.id='svRuleWrong';
  live.append(sentence,counts,...(rows.length<whole?[el('small','','Les filtres de l’écran s’appliquent : '+number(rows.length)+' postes sur '+number(whole)+'.')]:[]),wrong,preview);
  const add=button('Ajouter une condition','plus','link',()=>{items.push(line({field:R.fields.find(f=>!items.some(i=>i.field.value===f.key))?.key||'site'}));renumber();update();items.at(-1).field.focus()});add.type='button';add.id='svAddCondition';
  function line(c){
   const node=box('sv-condition'),what=select('Champ',Object.fromEntries(R.fields.map(f=>[f.key,f.title])),c.field),ops=box('sv-slot'),val=box('sv-slot'),item={node,field:what,op:null,value:null};
   const drop=button('','close','link',()=>{const i=items.indexOf(item);items.splice(i,1);node.remove();renumber();update();(items[i]||items[i-1])?.field.focus()});drop.type='button';item.drop=drop;
   function values(value){
    const f=field(what.value),op=item.op.value;val.replaceChildren();item.value=null;
    if(op==='missing')return;
    if(f.type==='choice')item.value=select('Valeur',f.choices,Object.hasOwn(f.choices,value)?value:Object.keys(f.choices)[0]);
    else if(f.type==='age'){const n=input(value??30);n.type='number';n.min=1;n.max=3650;n.setAttribute('aria-label','Nombre de jours');item.value=n}
    else{
     const n=input(value??'',f.type==='version'?60:120),known=el('datalist');known.id='sv-values-'+Math.random().toString(36).slice(2);n.setAttribute('aria-label','Valeur');n.setAttribute('list',known.id);n.placeholder=f.type==='version'?'2.6.1':'Choisir ou écrire';
     for(const v of R.values(f.key,rows))known.append(new Option(v,v));item.value=n;val.append(known)
    }
    item.value.oninput=update;val.prepend(item.value);if(f.type==='age')val.append(el('span','','jours'))
   }
   function operators(op){const f=field(what.value);item.op=select('Condition',f.ops,Object.hasOwn(f.ops,op)?op:Object.keys(f.ops)[0]);ops.replaceChildren(item.op);item.op.onchange=()=>{const kept=item.value?.value;values(kept);update()}}
   what.onchange=()=>{operators();values();update()};
   operators(c.op);values(c.value);node.append(what,ops,val,drop);return item
  }
  function renumber(){
   items.forEach((item,i)=>{item.node.setAttribute('role','group');item.node.setAttribute('aria-label','Condition '+(i+1));item.drop.title='Retirer la condition '+(i+1);item.drop.setAttribute('aria-label',item.drop.title);item.drop.hidden=items.length<2;if(!item.node.isConnected||item.node.parentNode!==list)list.append(item.node)});
   add.hidden=items.length>=5
  }
  const conditions=()=>items.map(({field:what,op,value})=>({field:what.value,op:op.value,...(value?{value:field(what.value).type==='age'?Number(value.value):value.value.trim()}:{})}));
  const when=()=>({all:conditions(),split:type.value==='number'?'':split.value});
  function configuration(){
   const number=type.value==='number',before=old&&(old.type==='number')===number;
   return {id,metric:'rule',title:title.value.trim(),section:old?.section??'Mes règles',type:type.value,size:before?old.size:number?'compact':'normal',filter:old?.filter||'all',limit:old?.limit||6,threshold:old?.threshold??null,...(old?.rule?{rule:old.rule}:{}),when:when()}
  }
  function update(){
   const rule={title:'Règle',...when()},errors=R.check(rule),text=errors.length?'':R.label(rule);place.hidden=type.value==='number';
   if(!named&&!errors.length)title.value=text.slice(0,64).replace(/[\uD800-\uDBFF]$/,'').trim();
   wrong.textContent=errors.join(' ');counts.replaceChildren();preview.replaceChildren();preview.hidden=!!errors.length;
   sentence.textContent=errors.length?'Règle refusée. Rien ne sera créé.':text+'.';
   if(errors.length)return;
   const got=read({...configuration(),title:title.value.trim()||'Règle'}),tally=got.missing&&!got.tally?null:got.tally;
   for(const [key,name] of [['matched','Retenus'],['excluded','Exclus'],['unknown','Inconnus']]){const n=box('sv-count');n.dataset.count=key;n.append(el('strong','',tally?number(tally[key]):'–'),el('span','',name));counts.append(n)}
   preview.append(ui.render(got))
  }
  items=(old?.when.all||[{field:'status',op:'is',value:'error'}]).map(line);renumber();
  title.oninput=()=>{named=!!title.value.trim()};type.onchange=split.onchange=update;update();
  const dialog=modal(old?'Modifier la règle':'Nouvelle règle',[el('small','','Un poste est retenu s’il remplit toutes les conditions. Le calcul porte sur le relevé affiché, sans lecture ni écriture sur les postes.'),list,add,
   (()=>{const n=box('sv-fields');n.append(label('Afficher',type),place,label('Nom de l’indicateur',title));return n})(),live,ui.privacy()],()=>{
    const config=configuration(),errors=R.check({title:config.title,...config.when});if(errors.length)throw Error(errors[0]);return save(config)
   },old?'Enregistrer':'Créer');
  dialog.classList.add('sv-ruler');return dialog
 }
 document.head.append(el('style','',`
.sv-modal.sv-ruler{width:min(760px,94vw)}.sv-conditions{display:grid;gap:8px}
.sv-condition{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1fr) minmax(0,1.3fr) 34px;gap:8px;align-items:center}
.sv-condition .sv-slot{display:flex;align-items:center;gap:7px;min-width:0}.sv-condition :is(select,input){width:100%;min-width:0;margin:0}.sv-condition button{padding:6px;min-width:0}
.sv-sentence{margin:0;font-weight:650;overflow-wrap:anywhere}.sv-rule{display:grid;gap:9px}.sv-rule .sv-error:empty{display:none}
.sv-counts{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:8px}.sv-counts:empty{display:none}
.sv-count{display:flex;align-items:baseline;gap:7px;flex-wrap:wrap;padding:8px 11px;border-radius:10px;background:var(--wx-soft);font-size:12.5px;color:var(--secondary)}.sv-count strong{font-size:19px;color:var(--ink);font-variant-numeric:tabular-nums}
@media(max-width:560px){.sv-condition{grid-template-columns:minmax(0,1fr) minmax(0,1fr) 34px}.sv-condition>.sv-slot:nth-of-type(2){grid-column:1/3;grid-row:2}}
`));
 window.wxIndicateurs=Object.freeze({names,mine,read,ask,assistant,type:metric=>TYPE[metric],title:metric=>NAMES[metric],asking:name=>asked===fold(name),wanted,packages:()=>catalog})
})();
