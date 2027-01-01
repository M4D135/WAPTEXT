;(()=>{
 'use strict';
 // Seules les références des fiches du parc déjà chargé sont conservées.
 // Un nom ou un UUID en double n'est jamais utilisé pour choisir une cible.
 const root=document.getElementById('serverDesk');
 if(!root||document.getElementById('qualityDesk'))return;
 const fmt=n=>n.toLocaleString('fr-FR');
 const plural=(n,s,many=s+'s')=>fmt(n)+' '+(n>1?many:s);
 const clean=v=>typeof v==='string'||typeof v==='number'?String(v).trim():'';
 const field=v=>/^(?:[-–—]|n\/a|non renseign[ée]e?)$/i.test(clean(v))?'':clean(v);
 function dns(raw){
  const v=field(raw).normalize('NFC').replace(/\.$/,'').toLowerCase();
  if(!v||v.length>253||/^[\d.]+$/.test(v))return '';
  return v.split('.').every(p=>/^[\p{L}\p{N}_](?:[\p{L}\p{N}_-]{0,61}[\p{L}\p{N}_])?$/u.test(p))?v:''
 }
 const day=86400000;
 // Ne jamais laisser Date.parse normaliser silencieusement le 31 février.
 // ISO WAPT, heures avec offsets, affichage français et secondes/millisecondes Unix.
 function instant(raw){
  let s=field(raw);
  if(!s)return null;
  if(/^\d{10}(?:\d{3})?$/.test(s))return {time:Number(s)*(s.length===10?1000:1),dayOnly:false};
  s=s.replace(/^(\d\d)\/(\d\d)\/(\d{4})/,'$3-$2-$1').replace(/^(\d{4})(\d\d)(\d\d)$/,'$1-$2-$3');
  const match=/^(\d{4})-(\d\d)-(\d\d)(?:[T ](\d\d):(\d\d)(?::(\d\d)(?:\.(\d{1,9}))?)?\s*(Z|[+-]\d\d(?::?\d\d)?)?)?$/i.exec(s);
  if(!match)return {time:NaN};
  const [,y,m,d,h,mi,sec='00',frac='',zone='']=match;
  const calendar=new Date(Date.UTC(+y,+m-1,+d));
  if(calendar.getUTCFullYear()!==+y||calendar.getUTCMonth()!==+m-1||calendar.getUTCDate()!==+d||+h>23||+mi>59||+sec>59)return {time:NaN};
  const suffix=/^[+-]\d\d$/.test(zone)?zone+':00':zone.toUpperCase();
  const iso=y+'-'+m+'-'+d+'T'+(h||'00')+':'+(mi||'00')+':'+sec+'.'+frac.padEnd(3,'0').slice(0,3)+suffix;
  return {time:Date.parse(iso),dayOnly:!h}
 }
 const checks=[
  ['uuid','UUID partagés','Un même identifiant WAPT apparaît sur plusieurs fiches.'],
  ['dns','Noms DNS partagés','Même nom DNS complet, sans tenir compte de la casse ni du point final.'],
  ['short','Noms courts partagés','Le nom court seul est ambigu. Les domaines peuvent être différents.'],
  ['missingId','Sans UUID','L’identifiant WAPT est vide ou nul. La lecture par UUID est indisponible.'],
  ['invalidId','UUID invalides','La valeur ne permet pas une lecture par UUID. Vérifiez la fiche WAPT.'],
  ['missingName','Sans nom de poste','La fiche ne fournit ni nom de poste ni nom DNS.'],
  ['mismatch','Noms incohérents','Le nom de poste et le premier élément du nom DNS diffèrent.'],
  ['agent','Version d’agent absente','La version manque dans WAPT. L’état du service Windows reste inconnu.'],
  ['dates','Dates à vérifier','Contact ou inventaire illisible ou daté de plus de 24 h dans le futur.'],
  ['order','Chronologie inhabituelle','L’inventaire dépasse le dernier contact de plus de 24 h. Vérifiez les horloges.']
 ];
 // Une seule machine sous deux noms : réinstallée, renommée ou clonée. À examiner, jamais une conclusion.
 const twins=[
  ['serial','Même numéro de série','Souvent un poste réinstallé ou renommé, dont l’ancienne fiche est restée.','numéro de série'],
  ['mac','Même adresse MAC','La même carte réseau sur plusieurs fiches. Une station d’accueil partagée l’explique parfois.','adresse MAC'],
  ['ip','Même adresse IP au même moment','Deux contacts à moins d’une heure d’écart depuis la même adresse.','adresse IP']
 ];
 const wide=()=>window.wxEtendu?.at?window.wxEtendu:null;
 // Groupes de fiches qui partagent une valeur. null : rien n’a été lu, ce n’est pas « aucun doublon ».
 function pairs(snapshot){
  const screen=window.wxPostes?.screen;
  if(!screen||screen.snapshot()!==snapshot||window.wxFeatures?.can('fleetTwins')===false)return null;
  const rows=screen.rows(),source=wide(),found=window.wxAnalyses.twins(rows,source?{get:id=>source.data(id)}:null);
  const read=source?rows.filter(r=>screen.champs.measure(r)?.serial).length:0,has=key=>rows.some(r=>String(r[key]??r.host?.[key]??'').trim());
  const lists={serial:read?found.serial:null,mac:has('mac_addresses')?found.mac:null,ip:has('ip')?found.ip:null};
  return {read,shared:found.shared.length,...Object.fromEntries(Object.entries(lists).map(([key,list])=>[key,list&&list.map(g=>({value:g.value,rows:g.rows}))]))}
 }
 function audit(hosts,identities,same){
  const groups={dns:new Map(),short:new Map()};
  const matches=new Map([...checks,...twins].map(([key])=>[key,new Set()]));
  const shared=new Map(),all=new Set(),now=Date.now();
  function mark(key,h){matches.get(key).add(h);all.add(h)}
  function remember(key,value,h){
   if(!value)return;
   const by=groups[key],previous=by.get(value);
   if(previous===undefined){by.set(value,h);return}
   if(previous===h)return;
   if(previous!==null){
    mark(key,previous);by.set(value,null);shared.set(key,(shared.get(key)||0)+1)
   }
   mark(key,h)
  }
  for(const h of hosts){
   const name=dns(h.name),fqdn=dns(h.fqdn);
   const full=fqdn.includes('.')?fqdn:name.includes('.')?name:'';
   const first=(name||fqdn).split('.')[0];
   const issue=identities.reasons.get(h);
   if(issue)mark(({missing:'missingId',shared:'uuid',invalid:'invalidId'})[issue],h);
   if(!field(h.name)&&!field(h.fqdn))mark('missingName',h);
   if(name&&fqdn.includes('.')&&first!==fqdn.split('.')[0])mark('mismatch',h);
   if(!field(h.version))mark('agent',h);
   remember('dns',full,h);remember('short',first,h);
   const a=instant(h.contact),b=instant(h.inventory);
   if([a,b].some(v=>v&&(!Number.isFinite(v.time)||v.time>now+day)))mark('dates',h);
   // Un contact sans heure peut avoir eu lieu à la fin de la journée.
   else if(a&&b&&b.time-a.time>(a.dayOnly?2:1)*day)mark('order',h)
  }
  if(identities.groups.size)shared.set('uuid',identities.groups.size);
  for(const [key] of twins){
   const list=same?.[key]||[];
   for(const g of list)for(const r of g.rows)mark(key,r.host);
   if(list.length)shared.set(key,list.length)
  }
  return {matches,shared,all}
 }
 const box=(cls,...nodes)=>{const n=el('div',cls);n.append(...nodes);return n};
 document.head.append(el('style','',[
  '#qualityDesk{display:block;padding:0;min-width:0}#qualityDesk>summary{display:flex;align-items:center;gap:12px;padding:14px 18px;cursor:pointer;list-style:none;border-radius:inherit}',
  '#qualityDesk>summary::-webkit-details-marker{display:none}#qualityDesk>summary:after{content:"";width:8px;height:8px;flex:none;margin:0 6px;border-right:2px solid currentColor;border-bottom:2px solid currentColor;transform:rotate(45deg);color:var(--wx-accent)}',
  '#qualityDesk[open]>summary:after{transform:rotate(225deg)}#qualityDesk>summary:hover{background:var(--wx-soft)}#qualityDesk>summary:focus-visible{outline:2px solid var(--wx-accent)}',
  '#qualityDesk .ql-title{font-size:15px;font-weight:700;flex:1}#qualityDesk .ql-title small{display:block;color:var(--secondary);font-size:12px;font-weight:400;margin-top:3px}',
  '#qualityBody{border-top:1px solid var(--line);margin:0 18px;padding:12px 0 16px}#qualityBody .between{gap:12px;flex-wrap:wrap;margin-bottom:12px}#qualityBody p{font-size:12px;line-height:1.45;overflow-wrap:anywhere}',
  '#qualityGrid{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(282px,100%),1fr));gap:10px}',
  '#qualityGrid article{min-width:0;display:grid;grid-template-rows:auto 1fr auto;gap:7px;border-radius:12px;background:var(--wx-soft);padding:12px 14px}',
  '#qualityGrid .ql-top,#qualityGrid .ql-foot{display:flex;align-items:center;gap:6px;flex-wrap:wrap}#qualityGrid h3{font-size:13px;font-weight:650;flex:1}',
  '#qualityGrid .ql-top strong{color:var(--wx-warn);font-variant-numeric:tabular-nums;font-size:19px}#qualityGrid article:is([data-count="0"],[data-count=""]) strong{color:var(--secondary)}',
  '#qualityDesk button{font-size:12px;min-height:30px;padding:5px 10px}#qualityGrid button{padding:3px 0;min-height:22px}#qualityGrid small{margin-left:auto;font-size:11.5px;color:var(--secondary)}',
  '#qualityGrid .ql-foot button+button{margin-left:4px}#qualityPairs{margin-top:12px;border-radius:12px;background:var(--wx-soft);padding:12px 14px;display:grid;gap:8px;--tw-height:min(46vh,420px)}#qualityPairs[hidden]{display:none}#qualityPairs h3{font-size:13px;font-weight:650}#qualityPairs .tw table button{padding:0;min-height:20px;border:0}#qualityPairs .between{margin:0}',
  '@media(min-width:1440px){#qualityGrid{grid-template-columns:repeat(3,minmax(0,1fr))}}@media(max-width:800px){#qualityDesk>summary{gap:8px;flex-wrap:wrap}#qualityDesk .ql-title{flex-basis:68%}#qualityDesk>summary:after{margin-left:auto}}'
 ].join('\n')));
 const card=el('details','card'),summary=el('summary'),title=el('span','ql-title','Qualité du parc');
 const caption=el('small'),badge=el('span','tag'),body=box(''),grid=box('');
 card.id='qualityDesk';body.id='qualityBody';grid.id='qualityGrid';badge.id='qualityStatus';badge.setAttribute('role','status');
 title.append(caption);summary.append(box('icon-box',icon('shield')),title,badge);
 card.append(summary,body);// La page ouvre sur ce que le compte peut faire.
 const can=document.getElementById('sv-can');can?can.after(card):root.prepend(card);
 let generation=0,known=null;
 // Une ligne par fiche, rangée sous la valeur commune : trois fiches se lisent comme deux.
 const board=box('stack'),boardTitle=el('h3'),boardNote=el('p'),group=r=>r.value;
 board.id='qualityPairs';board.hidden=true;board.setAttribute('role','region');board.setAttribute('aria-labelledby','qualityPairsTitle');boardTitle.id='qualityPairsTitle';boardTitle.tabIndex=-1;
 let from=null;
 const fold=()=>{board.hidden=true;from?.isConnected&&from.focus({preventScroll:true});from=null},shut=button('Fermer','close','link',fold);
 const table=window.wxTableau.create({id:'qualityTwins',label:'Fiches qui partagent une valeur',tie:'name',sort:{key:'name',order:1},layout:{group:'value',sort:{key:'name',order:1}},
  groups:[{key:'value',value:group,label:(k,list)=>list[0].what+' '+k}],rowLabel:r=>r.name,open:r=>side(r),columns:[
  {key:'name',title:'Poste',pinned:true,min:130,value:r=>r.name},
  {key:'fqdn',title:'Nom DNS',min:150,value:r=>r.row.fqdn},
  {key:'contact',title:'Dernier contact',min:180,value:r=>r.row.contact,text:r=>r.row.text('contact'),cell:(r,td)=>td.append(wxFormat.dateNode(r.row.host.contact))},
  {key:'reachable',title:'Connexion',value:r=>r.row.reachable,text:r=>r.row.reachable||'Inconnu'},
  {key:'act',title:'Dans Postes',act:true,min:130,value:()=>'',cell(r,td){
   const many=r.members.length>4||window.wxFeatures?.can('compare')===false,b=button(many?'Voir la liste':'Côte à côte','monitor','link',e=>{e.preventDefault();side(r)});
   b.type='button';b.setAttribute('aria-label',(many?'Voir la liste':'Ouvrir côte à côte')+' · '+r.members.map(x=>x.name||'Sans nom').join(', '));td.append(b)
  }}],
  onCopy:rows=>send('Copy',{text:table.text(rows)},{direct:true})});
 // Rien n’est coché : c’est une lecture, pas une sélection.
 function side(r){
  if(locked())return;
  if(!window.wxPostes?.compare(r.members.map(x=>x.host),'Qualité du parc · '+r.what+' '+r.value))window.wxNotice?.('Le parc a changé. Consultez le dernier contrôle disponible.','warn')
 }
 let opened='';
 function open(key,opener){
  opened=key;from=opener;fill(key);
  board.hidden=false;boardTitle.focus({preventScroll:true});board.scrollIntoView({block:'nearest'})
 }
 function fill(key){
  const [,label,,what]=twins.find(t=>t[0]===key),list=known?.[key]||[],hush=key==='ip'&&window.wxPostes.screen.secret('ip');
  boardTitle.textContent=label+' · '+plural(list.length,'groupe');
  boardNote.textContent='Comparez les noms et les dates, puis ouvrez les fiches côte à côte. Rien n’est fusionné ni supprimé, et rien n’est coché.';
  table.setData(list.flatMap((g,i)=>{
   const value=hush?'masquée '+(i+1):key==='serial'?String(g.rows.map(r=>window.wxPostes.screen.champs.measure(r)?.serial).find(Boolean)||g.value).toUpperCase():g.value;
   return g.rows.map(row=>({row,name:row.name,value,what:what[0].toUpperCase()+what.slice(1),members:g.rows}))
  }))
 }
 // Adresses masquées ou rendues dans Postes, comparaison coupée : les groupes ouverts suivent aussitôt.
 const refill=()=>{if(!board.hidden)fill(opened)};
 window.wxPostes?.screen.watch(what=>{if(what.mask)refill()});
 board.append(box('between',boardTitle,shut),boardNote,table.root);
 function display(key,label,items){
  const token=generation;
  const btn=button('Afficher dans Postes','monitor',key==='all'?'gradient':'link',()=>{
   if(token!==generation||!items.size||locked())return;
   if(!window.wxPostes?.focus([...items],'Qualité du parc · '+label,false,({uuid:'shared',missingId:'missing',invalidId:'invalid'})[key]))
    window.wxNotice?.('Le parc a changé. Consultez le dernier contrôle disponible.','warn')
  });
  btn.type='button';btn.id='qualityShow-'+key;btn.disabled=!items.size;
  btn.setAttribute('aria-label','Afficher dans Postes · '+label+' · '+plural(items.size,'fiche'));
  return btn
 }
 function render(snapshot){
  generation++;known=null;from=null;board.hidden=true;table.setData([]);body.replaceChildren();grid.replaceChildren();
  const loaded=Array.isArray(snapshot?.hosts);
  const hosts=loaded?snapshot.hosts.filter(h=>h&&typeof h==='object'&&!Array.isArray(h)):[];
  wxFormat.sentence(caption,...(loaded?[plural(hosts.length,'fiche')+' WAPT',snapshot.stamp&&wxFormat.dateNode(snapshot.stamp)]:['Contrôles sur le parc déjà chargé']));
  if(!hosts.length){
   badge.className='tag';badge.textContent=loaded?'Parc vide':'En attente';delete badge.dataset.count;
   body.append(el('p','',loaded?'Aucune fiche visible dans le parc chargé.':'Chargez le parc depuis Postes pour afficher ici les contrôles de qualité.'));
   return
  }
  known=pairs(snapshot);
  const {matches,shared,all}=audit(hosts,wxUuid.audit(snapshot),known);
  badge.dataset.count=String(all.size);badge.className='tag '+(all.size?'warn':'ok');
  badge.textContent=all.size?plural(all.size,'fiche')+' à vérifier':'Aucun écart relevé';
  body.append(box('between',el('p','','Chaque fiche compte une fois dans le total. Les contrôles peuvent se recouper.'),
   display('all','Tous les indices',all)),grid,board);
  for(const [key,label,description] of twins){
   if(!known)break;
   const list=known[key],items=matches.get(key),tile=el('article','ql-twin'),number=el('strong','',list?fmt(items.size):'–'),foot=box('ql-foot');
   tile.dataset.check=key;tile.dataset.count=list?String(items.size):'';
   let text=description;
   if(key==='serial'&&!list)text=wide()?'Le relevé étendu ne donne aucun numéro de série exploitable.':'Le numéro de série vient du relevé étendu du parc, qui n’a pas été lu.';
   else if(key==='serial')text+=' '+plural(known.read,'numéro lu','numéros lus')+' sur '+plural(hosts.length,'fiche')+'.';
   if(key!=='serial'&&!list)text='Le relevé ne donne aucune '+twins.find(t=>t[0]===key)[3]+'.';
   if(key==='mac'&&known.shared)text+=' '+(known.shared>1?fmt(known.shared)+' adresses présentes sur plus de cinq fiches sont écartées.':'Une adresse présente sur plus de cinq fiches est écartée.');
   number.title=list?plural(items.size,'fiche'):'Non lu';
   if(items.size){
    const see=button('Voir les groupes','list','link',()=>open(key,see));see.type='button';see.id='qualityPairs-'+key;
    see.setAttribute('aria-label','Voir les groupes · '+label);foot.append(display(key,label,items),see,el('small','',plural(shared.get(key),'groupe')))
   }
   if(key==='serial'&&!wide()&&window.wxEtendu?.ask){const ask=button('Lire le relevé étendu','inventory','link',()=>{if(!locked())window.wxEtendu.ask()});ask.type='button';ask.id='qualityExtended';foot.append(ask)}
   tile.append(box('ql-top',el('h3','',label),number),el('p','',text),foot);grid.append(tile)
  }
  for(const [key,label,description] of checks){
   const items=matches.get(key),n=items.size;
   const tile=el('article'),number=el('strong','',fmt(n)),foot=box('ql-foot');
   tile.dataset.check=key;tile.dataset.count=String(n);number.title=plural(n,'fiche');
   if(n)foot.append(display(key,label,items));
   if(shared.has(key))foot.append(el('small','',plural(shared.get(key),'groupe')));
   tile.append(box('ql-top',el('h3','',label),number),el('p','',description),foot);
   grid.append(tile)
  }
 }
 window.addEventListener('wxData',e=>render(e.detail));
 // Relevé étendu lu, ou fonction coupée : les mêmes fiches, un contrôle de plus ou de moins.
 // Le même contrôle pour Supervision. `same` vaut null quand les doublons de matériel n’ont pas été cherchés.
 let last=null;
 window.wxQualite=Object.freeze({checks:[...checks,...twins].map(([key,title])=>[key,title]),audit(snapshot){
  const at=wide()?.at||0;if(last?.snapshot===snapshot&&last.at===at)return last.found;
  const same=pairs(snapshot),found={...audit(snapshot.hosts,window.wxUuid.audit(snapshot),same),serial:!!same?.serial};
  last={snapshot,at,found};return found
 }});
 let shown=true;
 const again=()=>{const s=window.wxSource?.current?.();if(s)render(s)};
 window.addEventListener('wxExtended',again);
 window.addEventListener('wxFeaturesChanged',()=>{const on=window.wxFeatures?.can('fleetTwins')!==false;if(on!==shown){shown=on;again()}else refill()});
 for(const name of ['wxClear','wxLogout'])window.addEventListener(name,()=>{card.open=false;render(null)});
 render(window.wxSource?.current?.())
})();
