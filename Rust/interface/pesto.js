;(()=>{
 'use strict';
 // La WebView guide les choix, le moteur Rust vérifie dans l’AD,
 // conserve le plan et demande la confirmation avant toute modification.
 document.head.append(el('style','',[
  '.pe-grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,395px),1fr));align-items:start;gap:15px;min-width:0}',
  '.pe-grid .card,.pe-grid .stack{gap:12px}.pe-grid .card>*{min-width:0}.pe-grid .segment button{font-size:12px;padding:6px 10px;flex:auto}',
  '.pe-codes{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,146px),1fr));align-items:end;gap:10px}.pe-codes input{width:100%;text-transform:uppercase}',
  '.pe-plan,#peRoute{display:grid;gap:10px}.pe-plan .value.mono{font:12px/1.5 Consolas,monospace}.pe-plan small:empty{display:none}',
  '.pe-grid small{font-size:12.5px;line-height:1.55;overflow-wrap:anywhere}.pe-grid small.pe-alert{font-weight:600;color:var(--danger)}',
  '.pe-grid .pe-list{display:flex;flex-direction:column;max-height:215px;overflow:auto;overscroll-behavior:contain;border:1px solid var(--wx-grid);border-radius:10px}',
  '.pe-grid .pe-list small{padding:10px}.pe-grid .pe-list button{display:grid;grid-template-columns:38px minmax(0,1fr) auto;align-items:center;text-align:left;gap:9px;min-height:37px;flex-shrink:0;border-radius:0;border:0;border-bottom:1px solid var(--wx-grid);padding:7px 10px;background:transparent;color:var(--ink)}',
  '.pe-grid .pe-list button:last-child{border-bottom:0}.pe-grid .pe-list button span{font-size:12.5px;white-space:normal;overflow-wrap:anywhere}.pe-grid .pe-list b{color:var(--wx-accent);font:700 13px Consolas,monospace}',
  '.pe-grid .pe-list button em{font-size:11.5px;font-weight:500;font-style:normal;color:var(--secondary)}',
  '.pe-grid .pe-list button:hover,.pe-grid .pe-list button[aria-pressed=true],.pe-grid .pe-chip[aria-pressed=true]{color:var(--wx-accent);background:var(--wx-hover);border-color:var(--wx-accent)}',
  '.pe-grid .pe-list button[aria-pressed=true]{box-shadow:inset 3px 0 var(--wx-accent)}.pe-grid .pe-list button:focus-visible{outline-offset:-3px}',
  '.pe-grid .pe-chip{min-height:30px;padding:6px 10px;font-size:12.5px}.pe-grid .pe-services{display:flex;flex-wrap:wrap;gap:6px;max-height:110px;overflow:auto;padding:3px}',
  '.pe-grid .pe-search{width:100%;font-size:13px}.pe-grid .pe-selected{font:12px/1.5 Consolas,monospace;overflow-wrap:anywhere;color:var(--secondary)}.pe-grid .pe-selected:empty{display:none}',
  '#peFormat{font-weight:700;color:var(--wx-accent)}#peTypes button{flex:auto}#peFollow{align-self:flex-start}',
  '#Interventions .pe-holders td{padding-top:0}#Interventions .pe-holders ul{margin:0 0 6px;padding-left:18px}#Interventions .pe-holders .mono{overflow-wrap:anywhere}',
  '.pe-step{display:flex;flex-wrap:wrap;align-items:center;gap:10px}.pe-step[hidden]{display:none}.pe-step>b{display:grid;place-items:center;width:26px;height:26px;border-radius:50%;background:var(--wx-hover);color:var(--wx-accent);font-size:13px}.pe-step .fill{display:grid;gap:2px;flex:1 1 170px}',
  '#peChanges th{white-space:nowrap}#peChanges th,#peChanges td{padding:3px 10px 3px 0}#Interventions .pe-sheet tr:not(.pe-holders)>td:nth-child(-n+3){white-space:nowrap}',
  '#peChanges .mono{font:12px/1.5 Consolas,monospace}#peChanges small{display:block}',
  '#Interventions .pe-host-current td{background:var(--wx-hover)}#Interventions .pe-host-current td:first-child{box-shadow:inset 3px 0 var(--wx-accent)}',
  '#Interventions .pe-host-draft input{text-transform:uppercase;max-width:22em}#peVerifyOu{justify-self:start}'
 ].join('\n')));

 const fold=v=>str(v).normalize('NFD').replace(/[\u0300-\u036f]/g,'').toLowerCase();
 const upper=id=>val(id).toUpperCase();
 const generic=()=>window.wxEnterprise?.lab0===false;
 const parse=name=>generic()?null:/^([PSV])990001([A-Z]{2})([A-Z0-9]{3})\d{3}(?:\.|$)/.exec(name.toUpperCase());
 const validCode=code=>/^[A-Z]{2}$/.test(code);
 const marker=$('sites');
 const identity=()=>window.wxAccess?.identity?.('directory')??active;
 const controls={Rename:'peInfo',Move:'ouInfo'};
 let catalogue=[],catalogueOwner=null,preprod='808',kind='P',request=null,plan=null,timer;
 // Le parcours complet : le nom d’abord, l’unité seulement après sa relecture.
 let parcours=null;
 let submitted=null,resume=null,batch=null,drafts=new WeakMap();
 // Les brouillons restent dans cette WebView et ne contiennent ni approbation
 // ni cible exécutable. Une fiche est liée à l'objet du relevé en mémoire.
 function workRendered(n){
  const current=n.querySelector('.pe-host-current'),single=n.querySelector('.pe-host-draft');
  const form=single||n.querySelector('.pe-batch-draft');
  // Ne vider le brouillon qu'après validation par le moteur de préparation.
  if(n.querySelector('.pe-new-batch'))batch=null;
  const savedIndex=current?.querySelector('[data-host]')?.dataset.host;
  if(savedIndex!=null)drafts.delete(window.wxSource?.current()?.hosts?.[Number(savedIndex)]);
  if(form){
   const host=single&&window.wxSource?.current()?.hosts?.[Number(single.dataset.key)];
   const saved=single?drafts.get(host):batch;
   if(saved)for(const [name,value] of saved){
    const field=form.elements.namedItem(name);
    if(field){if(field.type==='checkbox')field.checked=value;else field.value=value}
   }
   if(!single){
    const source=form.elements.namedItem('source'),names=form.elements.namedItem('names');
    names.addEventListener('input',()=>{if(names.value.trim())source.value='paste'})
   }
   const remember=()=>{
    const entries=Array.from(form.elements).filter(f=>f.name).map(f=>[f.name,f.type==='checkbox'?f.checked:f.value]);
    if(single){if(host)drafts.set(host,entries)}else batch=entries
   };
   form.addEventListener('input',remember);
   form.addEventListener('change',remember)
  }
  const focus=current||single?.elements.namedItem('target');
  if(focus){focus.focus({preventScroll:true});focus.scrollIntoView({block:'nearest'})}
  else if(gesture&&n.querySelector('.pe-preview')){
   // L’aperçu se corrige ligne par ligne au clavier. Une ligne retirée laisse sa place à la suivante.
   const line=n.querySelector('.pe-sheet [data-op=drop][data-key="'+CSS.escape(gesture.key||'')+'"]');
   const next=line?.closest('td').querySelector('summary')||line||n.querySelector('[data-op=appendPreview],[data-op=dropConflicts]')||n.querySelector('.pe-preview [data-op=setup]');
   if(next)queueMicrotask(()=>{if(document.activeElement===document.body)next.focus({preventScroll:true})})
  }
  gesture=null
 }
 let gesture=null;
 $('Interventions').addEventListener('click',e=>{const b=e.target.closest('[data-op]');gesture=b&&{op:b.dataset.op,key:b.dataset.key}},true);
 // Un bouton grisé pendant la lecture perd le clavier. L’étape suivante le reprend, sans l’enlever à personne.
 const land=id=>queueMicrotask(()=>{const n=document.activeElement;if((n===document.body||n.disabled)&&!$(id).disabled&&!document.querySelector('dialog[open]'))$(id).focus({preventScroll:true})});
 for(const event of ['wxClear','wxLogout','wxCredentialsChanged','wxData'])window.addEventListener(event,()=>{
  // Une liste collée ne désigne aucune fiche du relevé. Elle survit à une nouvelle lecture.
  drafts=new WeakMap();resume=null;verifyOu.hidden=true;
  // Le parcours lit l’annuaire. Un nouveau relevé du parc ne fait pas oublier l’unité qui reste à ranger.
  if(event!=='wxData'){batch=submitted=null;follow(null)}
 });
 const chip=(title,fn)=>{
  const n=button(title,'','outline pe-chip',()=>{if(!locked())fn()});
  n.setAttribute('aria-pressed','false');return n
 };
 function search(label){
  const n=el('input','pe-search');n.type='search';n.autocomplete='off';n.placeholder=label;
  n.setAttribute('aria-label',label);return n
 }
 function info(id,text,alert=false){
  $(id).classList.toggle('pe-alert',alert);set(id,text)
 }
 function chooseKind(code){
  kind=code;for(const b of $('peTypes').children)b.setAttribute('aria-pressed',String(b.dataset.code===kind))
 }
 for(const [code,label] of [['P','Portable'],['S','Fixe'],['V','Virtuel']]){
  const n=chip(code+' · '+label,()=>{resetName();chooseKind(code);pattern()});
  n.dataset.code=code;$('peTypes').append(n)
 }
 function pattern(){
  const site=upper('site'),service=upper('service');
  set('peFormat',manual?ranging()?'Renommage puis rangement':'Renommage seul':kind+'990001'+site.padEnd(2,'·')+service.padEnd(3,'·')+'…');
  // La saisie manuelle choisit son unité dans la même liste, à la demande.
  hide('peCatalogue',manual&&!ranging())
 }
 const can=key=>window.wxFeatures?.can(key)!==false;
 const ranging=()=>$('moveOnRename').checked&&can('move')&&can('Ou');
 const unit=()=>generic()?{siteDN:naming.choice()}:{site:upper('site'),siteDN:naming.choice()};
 const home=dn=>str(dn).replace(/^(?:\\.|[^\\,])*,/,''),parent=dn=>home(dn).toLowerCase();
 const step=(text,alert=false)=>info('peUnit',text,alert);
 // Un chemin d’unité se coupe après une virgule, jamais au milieu d’un nom.
 const route=(text,tag)=>{const n=el(tag,'mono');n.append(...text.split(/(?<=,)/).flatMap((s,i)=>i?[el('wbr'),s]:[s]));return n};
 // Avant et après, tels que Rust les a décomposés. L’unité garde l’heure de sa lecture.
 function table(rows,from,to,at){
  const root=el('table','wx-changes'),head=el('tr'),top=el('thead'),body=el('tbody');root.id='peChanges';
  for(const title of ['Élément','Avant','Après']){const n=el('th','',title);n.scope='col';head.append(n)}
  top.append(head);
  const line=(label,...cells)=>{const n=el('tr'),th=el('th','',label);th.scope='row';n.append(th,...cells);body.append(n)};
  for(const r of arr(rows))line(str(r.label),el('td','',str(r.before)),el('td','',str(r.after)));
  const old=route(home(from),'td'),next=el('td'),path=route(to||'Conservée','span');old.id='peOld';path.id='peNew';
  next.append(path);
  if(to){const read=el('small','','Destination · ');read.id='peRead';read.append(window.wxFormat.readNode(at));next.append(read)}
  line('Unité',old,next);root.append(top,body);
  $('peRoute').replaceChildren(root);hide('peRoute',false)
 }
 function follow(p){
  parcours=p;hide('peStep2',!p);hide('peAgain',true);$('peMove').disabled=true;if(!p)step('')
 }

 // Les deux outils partagent le même relevé, mais conservent des sélections
 // distinctes. Un code ne suffit pas lorsqu’il existe dans plusieurs unités.
 function picker(rename){
  const prefix=rename?'pe':'ou',id=rename?'site':'ouSite',reset=rename?resetName:resetOU;
  const panel=$(prefix+'Catalogue'),query=search('Filtrer par site, code ou service…');
  const areas=el('div','segment'),list=el('div','pe-list'),selected=el('div','pe-selected');
  const services=el('div','pe-services'),filter=search('Filtrer les services…'),caption=el('span','caps');
  const scope=el('div','between'),pre=button(rename?'PR · '+preprod+' · Préproduction':'PR · Staging','','link',()=>{
   if(locked())return;
   reset();query.value='';chooseArea('');
   const staging=catalogue.find(x=>x.Code==='PR'&&x.Area==='Préproduction');
   select('PR',staging?.DN||'');if(rename){$('service').value=preprod;syncSelection()}
  });
  const count=el('span','caps');
  scope.append(count,pre);
  let area='',dn='';
  function chooseArea(value){
   area=value;for(const n of areas.children)n.setAttribute('aria-pressed',String(n.dataset.area===area));render()
  }
  for(const a of ['','DEMO','Annexe','Préproduction']){
   const b=button(a||'Tous','','',()=>{if(!locked())chooseArea(a)});
   b.dataset.area=a;areas.append(b)
  }
  areas.setAttribute('role','group');areas.setAttribute('aria-label','Périmètre des sites');
  query.id=prefix+'Search';list.id=prefix+'Sites';pre.id=prefix+'Preprod';
  areas.id=prefix+'Areas';filter.id=prefix+'Filter';services.id=prefix+'Services';
  query.oninput=render;filter.oninput=drawServices;
  panel.append(scope,areas,query,list,selected);
  if(rename)panel.append(caption,filter,services);
  function options(){return catalogue.filter(row=>row.Code===upper(id))}
  function current(){
   const matches=options();
   if(dn)return matches.find(row=>row.DN===dn);
   if(generic())return undefined;
   return matches.length===1?matches[0]:matches.find(row=>row.Code==='PR'&&row.Area==='Préproduction')
  }
  function select(code,choice=''){
   reset();$(id).value=code;dn=choice;filter.value='';
   if(rename&&code==='PR')$('service').value=preprod;
   syncSelection()
  }
  function drawServices(){
   if(!rename)return;
   const code=upper(id),row=current();
   const values=[...new Set([...(code==='PR'?[preprod]:[]),...arr(row?.Services)])].sort();
   caption.textContent='Services'+(row?' · '+row.Code:'')+' · '+values.length;
   filter.hidden=!values.length;
   const nodes=values.filter(v=>fold(v).includes(fold(filter.value.trim()))).map(v=>{
    const b=chip(v,()=>{resetName();$('service').value=v;syncSelection();$('service').focus()});
    b.setAttribute('aria-pressed',String(upper('service')===v));return b
   });
   services.replaceChildren(...nodes);
   if(!nodes.length)services.append(el('small','',values.length?'Aucun service correspondant.':'Saisissez un code libre ou choisissez un site pour voir ses services.'))
  }
  function syncSelection(){
   const row=current(),code=upper(id),ambiguous=!row&&options().length>1;
   const source=parse(pc())?.[2];
   const hint=ambiguous?'Plusieurs unités pour ce code. Sélectionnez le site exact dans la liste.':
    rename?'Service sur trois lettres ou chiffres. Numérotation de 001 à 999.':
    code&&source&&source!==code?'Le site choisi diffère du nom actuel. Le déplacement ne renomme pas le poste.':
    'Le code est repris du nom du poste quand il est reconnu.';
   info(prefix+'Hint',generic()?(row?'Unité sélectionnée · '+row.DN:'Chargez les unités puis choisissez explicitement une destination.'):hint,!generic()&&ambiguous);
   selected.textContent=row?.DN||'';
   for(const b of list.querySelectorAll('button'))b.setAttribute('aria-pressed',String(catalogue[Number(b.dataset.row)]===row));
   if(rename){drawServices();pattern()}
  }
  function render(){
   const text=fold(query.value.trim()),nodes=[];
   pre.hidden=areas.hidden=generic();
   if(generic()){
    query.placeholder='Filtrer par nom ou chemin d’unité…';
    query.setAttribute('aria-label',query.placeholder)
   }
   for(const [index,row] of catalogue.entries()){
    if(area&&row.Area!==area)continue;
    if(text&&!fold([row.Code,row.Name,row.Area,row.DN,...arr(row.Services)].join(' ')).includes(text))continue;
    const b=el('button');b.title=row.DN||row.Name;b.dataset.row=String(index);b.dataset.code=row.Code;
    if(generic()){
     b.append(el('b','','OU'),el('span','',row.DN),el('em','',row.Name))
    }else b.append(el('b','',row.Code),el('span','',row.Name),el('em','',row.Area));
    b.onclick=()=>{if(!locked())select(row.Code,row.DN)};nodes.push(b)
   }
   count.textContent=(generic()?'Unités · ':'Sites · ')+nodes.length+(nodes.length!==catalogue.length?' / '+catalogue.length:'');
   list.replaceChildren(...nodes);
   if(!nodes.length)list.append(el('small','',generic()?(marker.childElementCount?'Aucune unité correspondante.':'Chargez les unités de votre périmètre.'):catalogue.length?'Aucun site correspondant.':
    marker.childElementCount?'Aucun site retourné.':'Chargez les sites de votre annuaire pour les parcourir ici.'));
   syncSelection()
  }
  $(id).oninput=()=>{reset();dn='';filter.value='';syncSelection()};
  // Un filtre saisi avant le chargement des unités sert encore quand elles arrivent.
  function refresh(loaded=false){dn='';if(!loaded)query.value='';filter.value='';chooseArea('')}
  return {refresh,select,syncSelection,choice:()=>current()?.DN||'',ambiguous:()=>options().length>1&&!current()}
 }
 const naming=picker(true),moving=picker(false);
 // Le reçu natif doit confirmer le nom prévu. Une réutilisation ou une
 // ambiguïté dans WAPT empêche toute reprise à partir d'un ancien résultat.
 function canResume(receipt){
  if(!receipt||receipt.key!==fingerprint('Rename')||window.wxSource?.isLocal?.())return false;
  const short=v=>str(v).trim().toUpperCase().split('.')[0];
  const source=short(pc()),name=receipt.name;
  if(!source||source===name||!/^[A-Z0-9-]{1,15}$/.test(name)||/^-|-$|^\d+$/.test(name))return false;
  const hosts=arr(window.wxSource?.current()?.hosts);
  const related=hosts.filter(h=>[short(h.name),short(h.fqdn)].some(v=>v===source||v===name));
  if(!related.length)return true;
  const key=h=>str(h.uuid).trim().replace(/^\{(.+)\}$/,'$1').toUpperCase();
  const h=related[0],uuid=key(h);
  return related.length===1&&/^[A-Z0-9-]{1,128}$/.test(uuid)&&!/^[0-]+$/.test(uuid)&&hosts.filter(x=>key(x)===uuid).length===1&&
   (!h.name||short(h.name)===source)&&(!h.fqdn||short(h.fqdn)===source)
 }
 const verifyOu=button('Vérifier uniquement l’OU','tree','outline',()=>{
  if(window.wxFeatures&&(!wxFeatures.can('Ou')))return wxFeatures.deny();
  if(locked())return;
  if(!canResume(resume)){
   verifyOu.hidden=true;resume=null;
   return problem('Rename','Cible ou relevé modifié. Vérifiez la nouvelle fiche dans Postes.')
  }
  const {name,dn}=resume;
  $('target').value=name;$('target').dispatchEvent(new Event('input',{bubbles:true}));
  if(window.wxSource?.isLocal?.())return problem('Rename','Le poste local ne peut pas être déplacé.');
  const site=parse(name)?.[2];
  if(site)moving.select(site,dn);
  show('Ou');
  info('ouInfo','Nom confirmé dans l’annuaire. Choisissez la destination puis vérifiez-la avant tout déplacement.')
 });
 verifyOu.id='peVerifyOu';verifyOu.hidden=true;$('peInfo').after(verifyOu);
 $('ouRestore').onclick=()=>{if(!locked())moving.select(parse(pc())?.[2]||'')};
 $('service').oninput=()=>{resetName();naming.syncSelection()};
 $('newName').oninput=resetName;
 $('moveOnRename').onchange=()=>{resetName();pattern()};
 function mode(){
  if(generic()&&!manual){setMode(true);return}
  pattern()
 }
 function target(){
  request=null;
  // profileData vide les listes d’options à chaque changement de compte.
  if(!marker.childElementCount||catalogueOwner!==identity()){
   marker.replaceChildren();$('services').replaceChildren();
   catalogue=[];catalogueOwner=null;preprod='808';
   info('nameHelp','Sites et services de l’annuaire, chargés à la demande.');
   info('ouHelp','Choisissez une unité dans l’annuaire ou saisissez son code.')
  }
  const parts=parse(pc());
  if(generic()){
   $('autoMode').parentElement.hidden=true;
   $('ouSite').closest('.pe-codes').hidden=true;
   $('ouCatalogue').querySelector('h2').textContent='Unités de l’annuaire';
   if(!catalogue.length)info('ouHelp',window.wxEnterprise.parent?'Périmètre · '+window.wxEnterprise.parent:'Configurez une unité de gestion des postes dans le domaine Windows.')
  }
  chooseKind(parts?.[1]||'P');
  $('site').value=$('ouSite').value=parts?.[2]||'';
  $('service').value=parts?.[3]||'';
  $('moveOnRename').checked=false;
  naming.refresh();moving.refresh();mode()
 }
 function invalidate(op){
  if(plan?.op===op){clearTimeout(timer);plan=null}
  if(op==='Rename'){resume=submitted=null;verifyOu.hidden=true;hide('peRoute',true);$('peRoute').replaceChildren()}
  follow(null)
  info(controls[op],'')
 }
 function params(op){
  if(op==='Move')return generic()?{siteDN:moving.choice()}:{site:upper('ouSite'),siteDN:moving.choice()};
  // Le déplacement ne part jamais avec le renommage. Il a son aperçu et sa confirmation.
  if(manual)return {manual:true,newName:upper('newName'),moveOnRename:false};
  return {manual:false,kind,site:upper('site'),service:upper('service'),siteDN:naming.choice(),moveOnRename:false}
 }
 const fingerprint=op=>JSON.stringify([identity(),pc(),op,params(op),op==='Rename'&&ranging()&&unit()]);
 function problem(op,msg){
  info(controls[op],msg,true);notice(msg,'warn')
 }
 function prepare(action){
  if(locked())return;
  resetOU();resetName();
  if(generic()&&(!window.wxEnterprise.parent||!window.wxEnterprise.scope)){
   const reason='Vérifiez le domaine Windows et les unités de consultation et de gestion des postes.';
   error(action,reason);return notice(reason,'warn')
  }
  if(catalogueOwner!==null&&catalogueOwner!==identity()){
   target();if(action!=='Names')return notice('Compte modifié. Vérifiez le site avant de poursuivre.','warn')
  }
  if(action==='Names'){
   request={action,owner:identity()};if(!send(action))request=null;return
  }
  const op=action==='FindOU'?'Move':'Rename',v=params(op);
  const refuse=text=>problem(op,text);
  if(!pc()||window.wxSource?.isLocal?.())return refuse('Choisissez un poste distant.');
  if(generic()&&op==='Move'){
   if(!v.siteDN)return refuse('Sélectionnez une unité dans la liste avant de vérifier la destination.')
  }else if(v.manual){
   if(!/^[A-Z0-9-]{1,15}$/.test(v.newName)||/^-|-$|^\d+$|^LOCALHOST$/.test(v.newName))return refuse('Saisissez un nom Windows valide de 1 à 15 caractères.');
   if(v.newName===pc().split('.')[0].toUpperCase())return refuse('Le poste porte déjà ce nom.')
  }else{
   if(!validCode(v.site))return refuse('Le code du site comporte deux lettres.');
   if(op==='Rename'&&!/^[A-Z0-9]{3}$/.test(v.service))return refuse('Le service comporte trois lettres ou chiffres.');
   if(op==='Move'&&moving.ambiguous())return refuse('Choisissez l’unité exacte dans la liste des sites.')
  }
  // La destination se lit d’abord. Un nom ne se confirme qu’avec son unité sous les yeux.
  if(op==='Rename'&&ranging()){
   const to=unit();
   if(generic()?!to.siteDN:!validCode(to.site))return refuse('Choisissez l’unité de destination dans la liste.');
   if(naming.ambiguous())return refuse('Choisissez l’unité exacte dans la liste des sites.');
   request={action:'FindOU',op,first:to,key:fingerprint(op)};
   if(!send('FindOU',to))request=null;
   return
  }
  request={action,op,key:fingerprint(op)};
  if(!send(action,v))request=null
 }
 function remainingMove(name,token){
  if(locked())return;
  if(window.wxFeatures&&['Annuaire','records','Ou','move'].some(k=>!wxFeatures.can(k)))return wxFeatures.deny();
  if(!/^[A-Z0-9-]{1,15}$/.test(name)||!/^[a-zA-Z0-9_-]{22}$/.test(token))return notice('Reçu incomplet. Actualisez les interventions.','warn');
  const short=v=>str(v).trim().toUpperCase().split('.')[0];
  const matches=arr(window.wxSource?.current()?.hosts).filter(h=>[short(h.name),short(h.fqdn)].includes(name));
  if(matches.length>1||matches.some(h=>h.name&&short(h.name)!==name||h.fqdn&&short(h.fqdn)!==name)){
   return notice('Plusieurs identités possibles dans le parc. Vérifiez la fiche du poste.','warn')
  }
  // La cible de la console ne change qu’après relecture du poste et de l’unité.
  resetOU();resetName();
  request={action:'FindOU',op:'Move',fromReceipt:name,key:fingerprint('Move')};
  if(!send('FindOU',{target:name,resumeReceipt:token}))request=null
 }
 function commit(op){
  if(locked())return;
  if(plan?.op!==op||plan.key!==fingerprint(op)||Date.now()>=plan.until){
   resetOU();resetName();problem(op,'Le poste, le compte ou la demande a changé, ou la vérification a expiré. Vérifiez à nouveau.');return
  }
  clearTimeout(timer);
  // Ne transmettre que la commande et la cible. La décision appartient au dialogue natif.
  submitted=plan;
  plan=null;canMove=canRename=false;sync();if(!send(op))submitted=null
 }
 function result(action,data){
  if(action==='Rename'||action==='Move'){
   const receipt=submitted,p=receipt?.parcours;submitted=null;
   resetName();resetOU();
   if(action==='Move'&&p){
    follow(p);table(p.rows,p.current,p.dn,p.at);step(data.message||'Poste rangé.');
    set('proposed',p.from+'  →  '+p.name);info('ouInfo',data.message||'Poste déplacé.');return
   }
   if(action==='Rename'){
    set('proposed',data.NewName?(data.Confirmed===false?'Nom non confirmé · ':'Nouveau nom · ')+data.NewName:'Renommage');
    info('peInfo',(data.Partial?'Résultat partiel. ':'')+(data.message||(data.Moved?'Poste renommé et déplacé.':'Poste renommé.')),!!data.Partial);
    if(data.Confirmed===true&&data.Moved===false&&data.NewName===receipt?.name&&canResume(receipt)){
     if(p){p.name=receipt.name;follow(p);table(p.rows,p.current,p.dn,p.at);step('Nom relu. Lecture de l’unité…');readUnit()}
     else{resume=receipt;verifyOu.hidden=false}
    }else if(p){
     follow(p);step(data.Confirmed===true?'Nom confirmé, parcours arrêté. Plusieurs fiches WAPT peuvent désigner ce poste. Contrôlez-les dans Postes avant tout rangement.':'Parcours arrêté. Le nouveau nom n’est pas confirmé sur ce poste. Contrôlez sa fiche avant tout rangement.',true)
    }
    if(data.Partial)notice($('peInfo').textContent,'warn')
   }else info('ouInfo',data.message||'Poste déplacé.');
   return
  }
  const pendingRequest=request;request=null;
  if(pendingRequest?.action!==action)return;
  if(action==='Names'){
   if(pendingRequest.owner!==identity())return;
   catalogueOwner=identity();
   catalogue=arr(data.SiteDetails).filter(row=>row&&(generic()?data.Generic===true&&row.Code===''&&row.DN:validCode(row.Code)));
   if(!generic()&&!catalogue.length)catalogue=arr(data.Sites).filter(validCode).map(Code=>({Code,Name:Code,Area:'',DN:'',Services:arr(data.Services)}));
   marker.replaceChildren(...(catalogue.length?catalogue.map(row=>new Option(row.Name,row.Code)):[new Option()]));
   $('services').replaceChildren(...arr(data.Services).map(s=>new Option(s,s)));
   preprod=data.PreprodService||'808';
   const label=catalogue.length+' unités · '+(generic()?window.wxEnterprise.parent:arr(data.Services).length+' services · Active Directory');
   info('nameHelp',label);info('ouHelp',label);
   naming.refresh(true);moving.refresh(true);return
  }
  if(pendingRequest.parcours)return unitRead(pendingRequest,data);
  const {op,fromReceipt}=pendingRequest,rename=op==='Rename';
  let key=pendingRequest.key;
  if(key!==fingerprint(op))return problem(op,'Le contexte a changé. Vérifiez à nouveau.');
  if(pendingRequest.first){
   if(!data.CurrentDN||!data.TargetDN)return problem(op,'La réponse ne correspond pas à la demande. Relancez la vérification.');
   follow(data.AlreadyThere?null:{from:pc().split('.')[0].toUpperCase(),dn:data.TargetDN,id:data.TargetId,current:data.CurrentDN,unit:pendingRequest.first,at:Date.now()});
   request={action:'FindName',op,key,there:data.AlreadyThere===true};
   if(!send('FindName',params(op)))request=null;
   return
  }
  if(fromReceipt){
   if(page!=='Annuaire'||!data.CurrentDN||!data.TargetDN||data.AlreadyThere!==false||data.NewName||
      window.wxFeatures&&['Annuaire','records','Ou','move'].some(k=>!wxFeatures.can(k))){
    return problem(op,'Reprise indisponible. Relisez la fiche du poste.')
   }
   $('target').value=fromReceipt;$('target').dispatchEvent(new Event('input',{bubbles:true}));
   moving.select(pendingRequest.site??parse(fromReceipt)?.[2]??'',data.TargetDN);
   show('Ou');key=fingerprint(op)
  }
  if(!data.CurrentDN||!data.TargetDN||rename&&(!data.NewName||data.MoveAfterRename)||rename&&parcours&&data.CurrentDN!==parcours.current){
   follow(null);return problem(op,'La réponse ne correspond pas à la demande. Relancez la vérification.')
  }
  if(!rename){set('oldOU',data.CurrentDN);set('newOU',data.TargetDN)}
  const reason=pendingRequest.there?'Poste déjà dans l’unité choisie. Seul le nom change.':rename&&parcours?'Le nom change d’abord. L’unité se confirme ensuite.':data.Reason||(data.AlreadyThere?'Poste déjà dans l’unité choisie.':'Vérifiez les emplacements.');
  info(controls[op],reason);
  if(rename){
   set('proposed',pc().split('.')[0].toUpperCase()+'  →  '+data.NewName);
   if(parcours){parcours.rows=data.Parts;step('Proposée après la relecture du nouveau nom, avec sa propre confirmation.')}
   table(data.Parts,data.CurrentDN,parcours?.dn,parcours?.at);
   if(!identity())return problem(op,reason+' Connectez un compte de domaine pour renommer le poste.');
   canRename=true
  }else{
   if(data.AlreadyThere)return;
   canMove=true
  }
  plan={op,key,until:Date.now()+120000,name:data.NewName,dn:'',parcours:rename?parcours:null};
  $(rename?'rename':'move').parentElement.scrollIntoView({block:'nearest'});land(rename?'rename':'move');
  timer=setTimeout(()=>{
   if(plan?.op!==op)return;
   if(rename)resetName();else resetOU();
   info(controls[op],'Vérification expirée. Relancez la recherche.',true)
  },120000)
 }
 // Deuxième temps. L’annuaire est relu avec le nouveau nom, puis l’unité a son propre aperçu.
 function readUnit(){
  const p=parcours;
  if(!p?.name||locked())return;
  request={action:'FindOU',op:'Move',parcours:p,owner:identity()};
  if(!send('FindOU',{target:p.name,...p.unit}))request=null
 }
 function again(p,text){
  follow(p);step(text,true);hide('peAgain',false);land('peAgain')
 }
 function unitRead({parcours:p,owner},data){
  if(p!==parcours||owner!==identity())return follow(null);
  const same=data.TargetDN===p.dn&&data.TargetId===p.id&&parent(data.CurrentDN)===parent(p.current)&&
   str(data.CurrentDN).toUpperCase().startsWith('CN='+p.name+',');
  if(!same){
   follow(p);step('Parcours arrêté. Le poste ou l’unité de destination a changé depuis la première lecture. Rien n’a été déplacé.',true);
   return notice($('peUnit').textContent,'warn')
  }
  // La console suit le poste sous son nouveau nom. Changer de cible remet la page à zéro.
  const shown=[$('proposed').textContent,$('peInfo').textContent];
  $('target').value=p.name;$('target').dispatchEvent(new Event('input',{bubbles:true}));
  moving.select(p.unit.site||'',p.dn);
  p.at=Date.now();follow(p);table(p.rows,data.CurrentDN,p.dn,p.at);
  set('proposed',shown[0]);info('peInfo',shown[1]);
  if(data.AlreadyThere)return step('Poste déjà dans l’unité prévue.');
  step('Nom relu et destination vérifiée. Confirmez le rangement.');
  canMove=true;
  plan={op:'Move',key:fingerprint('Move'),until:Date.now()+120000,parcours:p};
  $('peStep2').scrollIntoView({block:'nearest'});land('peMove');
  timer=setTimeout(()=>{
   if(plan?.parcours!==p||plan.op!=='Move')return;
   resetOU();again(p,'Vérification expirée. Le nom est fait, l’unité reste à vérifier.')
  },120000)
 }
 // Préparer l’inverse d’un reçu de poste. Rust a relu l’objet, l’aperçu ordinaire suit.
 function inverse(v){
  if(locked()||!v||!/^[A-Z0-9-]{1,15}$/i.test(str(v.target)))return;
  resetOU();resetName();
  if(v.action==='FindOU'){
   request={action:'FindOU',op:'Move',fromReceipt:v.target,site:v.site,key:fingerprint('Move')};
   if(!send('FindOU',{target:v.target,site:v.site,siteDN:v.siteDN}))request=null;
   return
  }
  if(!can('Renommer')||!can('rename'))return wxFeatures.deny();
  $('target').value=v.target;$('target').dispatchEvent(new Event('input',{bubbles:true}));
  show('Renommer');$('manualMode').click();$('newName').value=v.newName;resetName();prepare('FindName')
 }
 function error(action,reason,effect){
  const asked=request,p=submitted?.parcours||asked?.parcours;request=submitted=null;
  if(asked?.first){resetName();info('peInfo',reason,true);return}
  if(p&&action!=='Rename'){
   const unsure=action==='Move'&&effect!=='none'&&effect!=='refused';
   resetOU();
   if(unsure){follow(p);step(reason+' Contrôlez l’unité du poste avant toute autre action.',true)}else again(p,reason);
   return
  }
  if(action==='Names'){info('nameHelp',reason,true);info('ouHelp',reason,true);return}
  if(action==='Rename'||action==='FindName'){
   resetName();info('peInfo',reason,true);
   if(p&&effect!=='none'&&effect!=='refused'){follow(p);step('Parcours arrêté. Contrôlez le nom du poste dans l’annuaire avant tout rangement.',true)}
  }
  else{resetOU();info('ouInfo',reason,true)}
 }
 window.wxPesto={prepare,commit,result,error,inverse,again:()=>{if(!locked())readUnit()},mode,target,invalidate,workRendered,remainingMove};
 target()
})();
