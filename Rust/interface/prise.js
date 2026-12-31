;(()=>{
 'use strict';
 // Prise d’appel. Une saisie, le compte à gauche, ses postes à droite, les gestes sous chacun.
 // Chaque bloc se lit en tâche de fond et garde son propre refus. Plusieurs réponses : la liste,
 // sans choisir. Aucune : les proches, sans choisir.
 const root=$('Appel'),{date,dateNode,plural,state,stateNode}=window.wxFormat,{read,called}=window.wxComptes;
 const clean=v=>String(v??'').trim(),can=key=>window.wxFeatures?.can(key)!==false;
 const box=(css,...nodes)=>{const n=el('div',css);n.append(...nodes.filter(Boolean));return n};
 const named=(id,n)=>{n.id='ap'+id;return n};
 // Sans type, un bouton du formulaire relancerait la recherche.
 const btn=(title,img,css,run)=>{const b=button(title,img,css,()=>{if(!locked())run()});b.type='button';return b};
 const list=v=>Array.isArray(v)?v:[],park=()=>window.wxSource.current();
 const label=h=>clean(h?.name)||clean(h?.fqdn)||'Poste sans nom';
 const same=(a,b)=>!!clean(a)&&clean(a).toLowerCase()===clean(b).toLowerCase();
 // Une date reste vraie à l’écran : son âge se réécrit seul. `text` la précède, rien ne s’écrit sans elle.
 const at=(text,v)=>v?[text,dateNode(v)]:[];
 // L’heure de chaque lecture se lit sous son résultat. Un appel peut durer, un état changer ailleurs.
 const stamped=(text,v)=>{const n=el('small','ap-read');n.append(...at(text+' le ',v));return n};
 // Un UUID absent ou partagé par deux fiches rendrait la file d’un autre poste.
 const sure=h=>window.wxSource.hostIndex(h)>=0,byId=uuid=>list(park()?.hosts).find(h=>same(h.uuid,uuid)&&sure(h))||null;
 const sentence=reason=>window.wxMessages?.shape(clean(reason)||'Lecture impossible.','error')||{text:clean(reason)};
 document.head.append(el('style','',[
 '#Appel{container-type:inline-size}#Appel .ap-ask{gap:10px}#Appel .ap-line{display:flex;gap:9px;align-items:end;flex-wrap:wrap}#Appel .ap-line .field{flex:1 1 300px}#Appel .ap-state{display:flex;gap:4px 14px;align-items:center;flex-wrap:wrap}#Appel .ap-state:not(:has(>:is(button:not([hidden]),p:not(:empty)))){display:none}#apSaid{margin:0;font-size:13px;color:var(--secondary)}#apSaid[data-kind=warn]{color:var(--wx-warn)}#apSaid:empty{display:none}#apBack{padding:3px 6px;margin-left:-6px;min-height:28px;font-size:13px}#apRows:empty{display:none}',
 '#Appel h3{font-size:13px;margin:0;color:var(--secondary);font-weight:650}#apRows{display:grid;gap:9px}#apRows>div{display:grid;gap:5px}#Appel .ap-row{display:grid;grid-template-columns:minmax(0,1fr) auto;gap:2px 12px;text-align:left;justify-content:stretch;align-items:center;padding:9px 13px;background:var(--surface);border:1px solid var(--line);border-radius:11px;box-shadow:none;color:var(--ink);font-weight:500;white-space:normal}',
 '#Appel .ap-row:is(:hover,:focus-visible){background:var(--wx-hover);border-color:var(--wx-accent)}#Appel .ap-row b{font-size:14px;font-weight:650;overflow-wrap:anywhere}#Appel .ap-row small{grid-column:1;font-size:12.5px;overflow-wrap:anywhere}#Appel .ap-row .ap-tags{grid-row:1/span 2;grid-column:2;justify-content:end}',
 '#Appel .ap-file{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1fr);gap:14px;align-items:start}@container(max-width:760px){#Appel .ap-file{grid-template-columns:minmax(0,1fr)}}#Appel .ap-side{gap:12px;padding:15px 17px}#Appel .ap-side>.between{gap:8px}#Appel .ap-side h2{font-size:17px;margin:0;overflow-wrap:anywhere}#Appel .ap-side p{margin:0;font-size:13px;line-height:1.5}',
 '#Appel .ap-tags{display:flex;gap:5px;flex-wrap:wrap}#Appel .ap-facts{display:grid;grid-template-columns:minmax(104px,auto) minmax(0,1fr);gap:6px 14px;margin:0;font-size:13px;line-height:1.45}#Appel .ap-facts dt{color:var(--secondary)}#Appel .ap-facts dd{margin:0;overflow-wrap:anywhere;user-select:text}#Appel .ap-facts :is(dt,dd){text-transform:none;letter-spacing:normal;font-size:13px;font-weight:500}',
 '#Appel .ap-block{display:grid;gap:8px;padding:11px 13px;border-radius:12px;background:var(--wx-soft);min-width:0}#Appel .ap-block .ap-top{display:flex;gap:6px 9px;align-items:center;flex-wrap:wrap}#Appel .ap-block .ap-top h3{color:var(--ink);font-size:14px;flex:1;min-width:120px;overflow-wrap:anywhere}#Appel .ap-block select{width:auto;font-size:12.5px;padding:4px 28px 4px 9px;min-height:28px}#Appel .ap-fail{color:var(--wx-warn)}#Appel .ap-read{font-size:12px;color:var(--secondary)}#Appel .ap-people{display:grid;gap:5px}#Appel button[aria-disabled=true]{opacity:.52;cursor:default}',
 '#Appel .actions{gap:6px}#Appel .ap-side .actions button,#Appel .ap-block button{font-size:12.5px;min-height:30px;padding:5px 10px}#Appel .rp-metrics{display:grid;grid-template-columns:repeat(auto-fit,minmax(104px,1fr));gap:5px}#Appel .rp-tile{background:var(--wx-raised);border-radius:9px;padding:6px 9px;min-width:0}#Appel .rp-tile small{font-size:11.5px}#Appel .rp-tile strong{display:block;font-size:13px;overflow-wrap:anywhere;user-select:text}',
 '#apNote>summary{cursor:pointer;font-weight:650;font-size:14px}#apNote{display:block}#apNote[open]>summary{margin-bottom:10px}#apNoteText{white-space:pre-wrap;overflow-wrap:anywhere;user-select:text;font-size:12.5px;line-height:1.6;max-height:260px;overflow:auto;margin:0}#apNote .check{font-size:12.5px}#apNote .ap-include{gap:8px 20px}'
 ].join('\n')));

 const query=named('Query',el('input')),said=named('Said',el('p')),rows=named('Rows',box('')),file=named('File',box('ap-file')),form=el('form','card ap-ask');
 const field=el('label','field'),find=named('Find',btn('Chercher','scan','gradient',()=>{})),fresh=named('New',btn('Nouvel appel','rotate','outline',()=>{reset();query.focus()}));
 query.type='search';query.autocomplete='off';query.spellcheck=false;query.maxLength=120;query.placeholder='Nom, identifiant, téléphone ou poste';
 field.append(el('span','','Qui appelle ?'),query);find.type='submit';said.setAttribute('role','status');
 const back=named('Back',btn('Revenir à la liste','list','link',()=>{const list=again,line=opened;close();list();(rows.querySelectorAll('.ap-row')[line]||query).focus()}));
 form.append(box('ap-line',field,find,fresh),box('ap-state',back,said));
 const person=named('User',el('section','card ap-side')),machines=named('Hosts',el('section','card ap-side'));
 person.setAttribute('aria-label','Compte');machines.setAttribute('aria-label','Postes');file.append(person,machines);
 const note=named('Note',el('details','card')),noteText=named('NoteText',el('pre','panel-log')),choices=box('actions ap-include');
 noteText.tabIndex=0;noteText.setAttribute('aria-label','Aperçu de la note');
 // Rien de personnel n’entre dans la note sans une case cochée pour cet appel.
 const include=Object.fromEntries([['person','Nom et identifiant'],['contact','Téléphone et adresse e-mail'],['host','Noms des postes']].map(([key,title])=>{
  const n=el('input'),line=el('label','check');n.type='checkbox';n.dataset.include=key;n.onchange=drawNote;line.append(n,el('span','',title));choices.append(line);return [key,n]
 }));
 const copy=named('NoteCopy',btn('Copier la note','copy','gradient',()=>send('Copy',{text:noteText.textContent})));
 note.append(el('summary','','Note pour le ticket'),box('stack',el('p','','Relisez l’aperçu puis collez-le dans votre outil. Rien n’est envoyé.'),choices,noteText,box('actions',copy)));
 note.ontoggle=()=>{if(note.open)drawNote()};
 root.append(form,rows,file,note);

 // epoch : l’appel en cours. Une réponse arrivée après un autre appel est écartée.
 // again : refait la liste ou le message affiché sur le relevé du moment, sans rien ouvrir.
 // opened : rang de la ligne ouverte depuis la liste.
 let epoch=0,answers=null,again=null,account=null,card=null,cardAt=0,locks=null,shown=[],ready=null,readyFor=null,timer=0,opened=0;
 const say=(text,kind='')=>{said.textContent=text;said.dataset.kind=kind};
 const pick=a=>plural(a.total||a.near.length,'réponse')+(a.total>a.users.length+a.hosts.length?', dont '+(a.users.length+a.hosts.length)+' affichées. Précisez la saisie.':'. Choisissez la bonne.');
 const known=()=>{const now=park();if(readyFor!==now){readyFor=now;ready=now?window.wxAppel.index({hosts:now.hosts}):null}return ready};
 const active=()=>!!(account||shown.length);
 function close(){
  epoch++;answers=again=account=card=locks=null;shown=[];
  rows.replaceChildren();person.replaceChildren();machines.replaceChildren();
  noteText.textContent='';note.open=false;for(const n of Object.values(include))n.checked=false;
  for(const n of [file,note,back])n.hidden=true
 }
 // Un bloc se redessine entier, et une confirmation rend la page inerte. Le clavier retrouve ensuite le
 // même bouton. S’il a laissé sa place à un résultat, il va au titre du bloc, jamais sur un autre geste.
 let spot=null;
 const heading=(tag,text)=>{const n=el(tag,'',text);n.tabIndex=-1;return n},zoneOf=n=>person.contains(n)?person:machines;
 const blockOf=n=>{const b=n.closest('[data-block]');return b?b.dataset.block+(b.dataset.uuid||''):''},nameOf=n=>n.dataset.command||n.dataset.act||(n.localName==='button'?n.textContent:n.localName);
 root.addEventListener('focusin',e=>{const n=e.target;spot=file.contains(n)?{zone:zoneOf(n),block:blockOf(n),name:nameOf(n)}:null});
 root.addEventListener('pointerdown',()=>{spot=null},true);
 function hold(){
  if(!spot||page!=='Appel'||document.activeElement!==document.body||$('main').inert||document.querySelector('dialog[open]'))return;
  const {zone,block,name}=spot,near=[...zone.querySelectorAll('button:enabled,select,h2,h3[tabindex]')].filter(n=>blockOf(n)===block);
  (near.find(n=>nameOf(n)===name)||near.find(n=>/^h/.test(n.localName))||zone.querySelector('h2'))?.focus({preventScroll:true})
 }
 new MutationObserver(hold).observe($('main'),{attributes:true,attributeFilter:['inert']});
 const land=()=>person.querySelector('h2')?.focus({preventScroll:true});
 function reset(){clearTimeout(timer);query.value='';close();idle()}
 function idle(){
  const beyond=can('Annuaire');
  say(park()?'Tapez au moins deux caractères'+(beyond?', puis Entrée pour chercher aussi dans l’annuaire.':'.'):'Le parc n’est pas chargé.'+(beyond?' La recherche porte sur l’annuaire seul.':''))
 }

 // Pendant la frappe, le relevé déjà chargé répond seul. L’annuaire n’est lu qu’à la demande.
 query.oninput=()=>{
  clearTimeout(timer);
  timer=setTimeout(()=>{if(!active()){epoch++;typed(clean(query.value))}},120)
 };
 function typed(text){
  const index=known();
  if(!window.wxAppel.read(text).kinds.length||!index){answers=again=null;rows.replaceChildren();idle();return}
  again=()=>typed(text);answers=window.wxAppel.answers(text,{index,limit:8});drawRows();
  say((answers.total?plural(answers.total,'poste')+' dans le relevé.':'Aucun poste pour l’instant.')+(can('Annuaire')?' Entrée cherche aussi dans l’annuaire.':''))
 }
 form.onsubmit=e=>{e.preventDefault();if(!locked())ask()};
 function ask(text=clean(query.value)){
  clearTimeout(timer);
  const kinds=window.wxAppel.read(text).kinds;
  if(!kinds.length){close();say('Tapez au moins deux caractères.','warn');return}
  close();
  const mine=epoch,settle=(directory,refusal='')=>{
   if(mine!==epoch)return;
   const one=window.wxAppel.answers(text,{index:known(),directory}).open;
   if(one)one.type==='user'?openAccount(one.item):openHost(one.item);
   else listed(text,directory,refusal)
  };
  // Une adresse ou un UUID désigne un poste. L’annuaire n’a rien à en dire.
  if(!can('Annuaire')||['ip','mac','uuid'].some(k=>kinds.includes(k))){settle(undefined);return}
  again=()=>say('Lecture de l’annuaire…');again();
  if(!read({op:'find',kind:'user',text},r=>r.ok?settle(r.data):settle(null,sentence(r.error).text),{label:'Recherche d’un compte'}))settle(null,'L’annuaire n’a pas été interrogé.')
 }
 function listed(text,directory,refusal){
  again=()=>listed(text,directory,refusal);
  answers=window.wxAppel.answers(text,{index:known(),directory});drawRows();
  const {total,near}=answers,doubt=[clean(directory?.warning),refusal].filter(Boolean).join(' ');
  const places=[directory?'dans l’annuaire (périmètre de la console)':'',park()?'dans le parc':''].filter(Boolean).join(' ni ');
  if(total)say([pick(answers),doubt].filter(Boolean).join(' '),doubt?'warn':'');
  else if(near.length)say(['Aucune réponse exacte. Voici '+(near.length>1?'des noms proches':'un nom proche')+'.',doubt].filter(Boolean).join(' '),'warn');
  else say(doubt||[places&&'Aucune réponse '+places+'.',park()?'':'Le parc n’est pas chargé.'].filter(Boolean).join(' '),'warn')
 }

 const tag=(text,tone='')=>el('span','tag'+(tone?' '+tone:''),text);
 function tags(item){
  const n=box('ap-tags');
  if(item.locked===true)n.append(tag('Verrouillé','warn'));
  if(item.enabled===false)n.append(tag('Désactivé','warn'));
  return n
 }
 function row(c){
  const {item}=c,user=c.type==='user',b=btn('','','ap-row',()=>{
   const list=again,several=answers.total+answers.near.length>1,line=[...rows.querySelectorAll('.ap-row')].indexOf(b);
   user?openAccount(item):openHost(item);
   if(several){again=list;opened=line;back.hidden=false}
   land()
  });
  const about=user?[item.login,item.title,item.department,item.unit]:[item.user,item.ip,item.businessSite||item.site];
  b.replaceChildren(el('b','',user?called(item):label(item)),el('small','',[...new Set(about.map(clean).filter(Boolean)),c.why].join(' · ')),user?tags(item):box('ap-tags',stateNode(item.status,'host')));
  b.dataset.kind=c.type;return b
 }
 function drawRows(){
  back.hidden=true;rows.replaceChildren();
  if(!answers)return;
  const group=(title,items)=>{if(items.length)rows.append(box('',el('h3','',title),...items.map(row)))};
  group('Comptes',answers.users);group('Postes',answers.hosts);group('Noms proches',answers.near);
 }

 // Le compte : ce qui est déjà connu s’affiche, la fiche complète suit.
 function openAccount(item,keep=[]){
  clearTimeout(timer);close();account=item;shown=keep;file.hidden=note.hidden=false;
  say('');drawPerson('read');drawHosts();readCard()
 }
 function readCard(){
  const mine=epoch,form=account.id?{op:'card',id:account.id}:{op:'card',login:account.login};
  const done=text=>{if(mine===epoch)drawPerson(text?'fail':'',text)};
  if(!read(form,r=>{
   if(mine!==epoch)return;
   if(!r.ok){done(sentence(r.error).text);readNext();return}
   card=account=r.data;cardAt=Date.now();linkHosts();
   // Le diagnostic lu reste, même après le déverrouillage. Le journal des contrôleurs ne se relit
   // que si le compte s’est verrouillé de nouveau, ou à la demande.
   if(locks?.data)caller();
   drawPerson();drawHosts();drawNote();
   if(can('lockouts')&&(locks?.again||card.locked===true&&locks?.at!==card.lockedAt))readLocks();
   readNext()
  },{label:'Fiche de '+called(account)}))done('La lecture n’a pas pu démarrer.')
 }
 function readLocks(days=locks?.days||1){
  const mine=epoch,turn={days,wait:true,at:card.lockedAt};locks=turn;drawPerson();
  const done=text=>{if(mine===epoch&&locks===turn){turn.wait=false;turn.error=text;drawPerson();drawNote()}};
  if(!read({op:'lockouts',id:card.id,days},r=>{
   if(mine!==epoch||locks!==turn)return;
   if(r.ok){turn.data=r.data;turn.readAt=Date.now();caller()}
   done(r.ok?'':sentence(r.error).text);readNext()
  },{label:'Verrouillages de '+called(card)}))done('La lecture n’a pas pu démarrer.')
 }
 // Les postes viennent de la fiche. Le poste appelant s’y ajoute s’il est unique dans le relevé.
 function linkHosts(){
  const old=new Map(shown.filter(s=>s.host).map(s=>[clean(s.host.uuid).toLowerCase(),s]));
  const next=list(card?.hosts).map(h=>{
   const host=byId(h.uuid),kept=host&&old.get(clean(h.uuid).toLowerCase());
   return Object.assign(kept||{},{host,name:h.name,source:h.source,stamp:h.stamp,past:h.past===true,conflict:h.conflict===true})
  });
  // Un poste ouvert avant son compte reste à l’écran, même si WAPT n’y a plus vu cette personne.
  for(const s of shown)if(s.host&&!next.includes(s)&&(s.chosen||s.guest))next.push(s);
  shown=next
 }
 function caller(){
  const found=byId(locks?.data?.seen?.host?.uuid);
  // Venu du seul journal, il repart si une autre période ne le nomme plus.
  shown=shown.filter(s=>!s.guest||s.host===found);for(const s of shown)s.caller=!!found&&s.host===found;
  if(found&&!shown.some(s=>s.host===found))shown.push({host:found,name:label(found),source:'',caller:true,guest:true});
  drawHosts()
 }

 // Une valeur est un texte ou une suite de textes et de dates. Vide, elle s’écrit « – ».
 const facts=pairs=>{const dl=el('dl','ap-facts');for(const [name,value] of pairs){const dd=el('dd'),parts=[].concat(value??'').filter(x=>x!=='');dd.append(...parts.length?parts:['–']);dl.append(el('dt','',name),dd)}return dl};
 const lockWord=c=>c.locked===true?'Verrouillé':c.locked===false?'Non verrouillé':'–';
 function pass(c){
  const set=at('Changé le ',c.pwdSetAt),end=c.mustChange===true?['À changer à la prochaine ouverture de session']:c.pwdNever===true?['N’expire jamais']:c.pwdExpired===true?['Expiré',...at(' le ',c.pwdUntil)]:at('Expire le ',c.pwdUntil);
  return [...set,set.length&&end.length?'. ':'',...end]
 }
 const ending=c=>c.accountExpiry==='never'?'Aucune':at(window.wxFormat.instant(c.accountUntil)?.time<Date.now()?'Expiré le ':'Le ',c.accountUntil);
 function groupsNode(c){
  const names=list(c.groups);
  if(!names.length)return c.groupsPartial||c.groupsDoubt?'Liste incomplète':'Aucun groupe direct';
  const text=names.slice(0,8).join(', ')+(names.length>8?' et '+(names.length-8)+' autres':''),n=el('span','',text+(c.groupsPartial?' (liste incomplète)':''));
  n.title=names.join('\n');return n
 }
 // Les gestes viennent du registre commun. Les plus utiles pendant un appel restent visibles.
 function gestures(on,target,mains,name){
  const all=window.wxGestes.of(on,target),bar=box('actions ap-gestures');
  for(const id of mains){
   const g=all.find(g=>g.id===id);if(!g)continue;
   const b=btn(g.title,g.icon,'outline',()=>g.run(target));b.dataset.command=g.id;
   if(g.reason){b.disabled=true;b.title=b.dataset.why=g.reason}
   bar.append(b)
  }
  if(all.some(g=>!mains.includes(g.id))){
   const more=btn('Autres gestes','menu','link',()=>window.wxActions.menu(more,on,target,name));more.setAttribute('aria-haspopup','menu');bar.append(more)
  }
  return bar
 }
 const trouble=(text,again)=>box('ap-top',el('p','ap-fail',text),btn('Réessayer','rotate','outline',again));
 function drawPerson(status='',text=''){paintPerson(status,text);hold()}
 function paintPerson(status,text){
  person.replaceChildren();
  if(!account){
   person.append(heading('h2','Compte'));
   const logins=accountsOf(shown[0]?.host);
   if(!can('Annuaire'))person.append(el('p','','L’annuaire est coupé dans Fonctionnalités.'));
   else if(logins.length)person.append(el('p','','Choisissez la personne qui appelle parmi les comptes vus sur ce poste.'),box('ap-people',...logins.map(l=>{
    const b=btn('','','ap-row',()=>{openAccount({login:l.login,name:l.account},shown.filter(s=>s.chosen));land()});b.replaceChildren(el('b','',l.account),el('small','',l.about));return b})));
   else person.append(el('p','','Aucun compte vu sur ce poste. Cherchez la personne par son nom.'));
   return
  }
  const title=heading('h2',called(account)),reload=btn('Relire','rotate','link',()=>{if(locks)locks.again=true;for(const s of shown){s.again=true;s.error=''}drawPerson('read');drawHosts();readCard()});
  person.append(box('between',title,reload),box('ap-tags',account.enabled===true?tag('Actif','ok'):null,...tags(account).childNodes));
  const about=[...new Set([account.title,account.department,account.office].map(clean).filter(Boolean))].join(' · ');
  const who=[['Identifiant',clean(account.account)||clean(account.login)],['Fonction',about],['Téléphone',list(account.phones).join(', ')],['Adresse e-mail',clean(account.mail)]];
  if(!card){
   person.append(facts(who.filter(x=>x[1])));
   person.append(status==='fail'?trouble(text,()=>{drawPerson('read');readCard()}):el('p','','Lecture de la fiche…'));return
  }
  person.append(facts([...who,['Verrouillage',[lockWord(card),...card.locked===true?at(' depuis le ',card.lockedAt):[]]],['Mot de passe',pass(card)],['Fin du compte',ending(card)],['Dernière connexion',at('Vers le ',card.lastLogonApprox)],['Groupes',groupsNode(card)]]),stamped('Fiche lue',cardAt));
  if(clean(card.warning))person.append(el('p','ap-fail',card.warning));
  if(can('lockouts'))person.append(lockBlock());
  person.append(gestures('account',card,['accountUnlock','passwordReset','card'],called(card)));
  if(status==='fail')person.append(trouble(text,()=>{drawPerson('read');readCard()}))
 }
 function lockBlock(){
  const block=box('ap-block'),top=box('ap-top',heading('h3','Verrouillages récents')),period=el('select');
  period.setAttribute('aria-label','Période');
  for(const [days,text] of [[1,'24 heures'],[3,'3 jours'],[7,'7 jours'],[30,'30 jours']])period.add(new Option(text,days));
  period.value=String(locks?.days||1);period.onchange=()=>{if(!locked()&&locks)readLocks(Number(period.value))};
  block.dataset.block='lockouts';
  if(!locks){top.append(btn('Lire','lock','outline',()=>readLocks()));block.append(top);return block}
  top.append(period);block.append(top);
  if(locks.wait){block.append(el('p','','Lecture des journaux de sécurité…'));return block}
  if(locks.error){block.append(trouble(locks.error,()=>readLocks()));return block}
  const {seen,notes,source}=locks.data;
  if(!seen)block.append(el('p','','Aucun verrouillage dans les journaux lus sur cette période.'));
  else{
   block.append(facts([['Verrouillages',clean(seen.count)],['Le dernier',at('',seen.when)],['Échecs juste avant',clean(seen.before)?clean(seen.before)+' dans les cinq minutes':'–'],['Poste appelant',[clean(seen.caller),...at(' · signalé le ',seen.callerAt)]],
    ...clean(seen.session)?[['Session',[seen.session,...at(' Relevé du ',seen.sessionAt)]]]:[],...list(seen.elsewhere).length?[['Session ailleurs',seen.elsewhere.map(h=>h.name).join(', ')+(seen.more?' et '+seen.more+' autres':'')]]:[]]));
   for(const text of [seen.callerAt&&'Le dernier verrouillage ne nomme aucun poste.',clean(seen.note)])if(text)block.append(el('p','ap-fail',text));
   const found=shown.find(s=>s.caller);
   if(found)block.append(box('actions',btn('Voir ce poste','monitor','outline',()=>{const n=machines.querySelector('[data-caller]');n?.scrollIntoView({block:'center'});n?.querySelector('button')?.focus({preventScroll:true})})))
  }
  for(const text of list(notes))block.append(el('p','ap-fail',text));
  block.append(stamped('Journal lu'+(clean(source)?' sur '+source:''),locks.readAt));
  return block
 }

 // Les postes : ceux où WAPT a vu ce compte. L’état du serveur se lit même poste éteint.
 function accountsOf(host){
  const seen=new Map(),add=(account,...about)=>{const login=clean(account);if(login&&!seen.has(login.toLowerCase()))seen.set(login.toLowerCase(),{login,account:login,about:about.filter(Boolean).join(' · ')})};
  if(!host)return [];
  for(const r of list(host.relationUsers))add(r.account||r.login,r.source==='connected'?'Session ouverte dans le relevé':r.source==='wmi'?'Relevé de l’agent':'Vu lors d’un relevé précédent',r.stamp&&date(r.stamp,{relative:false}));
  if(!seen.size)for(const one of clean(host.user).split(/[,;|\n]/))add(one,'Relevé WAPT');
  return [...seen.values()]
 }
 function openHost(host){
  clearTimeout(timer);close();shown=[{host,name:label(host),source:'',chosen:true}];file.hidden=note.hidden=false;
  say('');drawPerson();drawHosts();drawNote();
  const logins=accountsOf(host);
  // Un seul compte vu sur ce poste : sa fiche se lit. Plusieurs : le technicien choisit.
  if(logins.length===1&&can('Annuaire')){account={login:logins[0].login,name:logins[0].account};drawPerson('read');readCard()}
  readNext()
 }
 // Les erreurs et la file se lisent seules sur trois postes au plus, l’un après l’autre : les lectures
 // demandées par le technicien gardent leur place. Le poste appelant passe devant.
 // again : lu avant ce relevé. Les valeurs restent affichées jusqu’aux suivantes.
 const AUTO=3;
 function readNext(){
  if(locked()||shown.some(s=>s.wait))return;
  const due=shown.filter(s=>s.host&&!s.past&&sure(s.host)).sort((a,b)=>!!b.caller-!!a.caller).slice(0,AUTO);
  const next=due.find(s=>(!s.data||s.again)&&!s.error);if(next)readHost(next)
 }
 // wait : l’UUID demandé. La réponse suit sa ligne, même si la personne a été choisie entre-temps.
 function readHost(s){
  const uuid=clean(s.host?.uuid);if(s.wait||!sure(s.host))return;
  s.wait=uuid;s.again=false;s.error='';
  const started=window.wxSource.inventory(uuid,data=>{
   if(!shown.includes(s))return;
   s.wait='';s.data=same(data.uuid,uuid)?data:null;s.readAt=Date.now();s.error=s.data?'':'WAPT a répondu pour une autre fiche. Actualisez le parc.';drawHosts();drawNote();readNext()
  });
  if(started===false){s.wait='';s.error='La lecture n’a pas pu démarrer.'}
  drawHosts()
 }
 window.addEventListener('wxQuery',e=>{
  const {op,arg,status,error}=e.detail||{};
  if(op!=='inventory'||!['error','cancel'].includes(status))return;
  for(const s of shown)if(same(s.wait,arg)){s.wait='';s.error=clean(error)||'Lecture interrompue.';drawHosts()}
  if(status==='error')readNext()
 });
 function reach(s){
  if(s.net?.wait)return;
  s.net={wait:true};drawHosts();
  const done=net=>{if(shown.includes(s)){s.net={...net,at:Date.now()};drawHosts();drawNote()}};
  if(!send('Network',{target:clean(s.host.fqdn)||clean(s.host.name)},{own:true,quiet:true,label:'Réseau · '+label(s.host),
   reply:r=>done(r.ok?{dns:r.data?.DNS,ping:r.data?.Ping,warning:r.data?.Warning}:{error:sentence(r.error).text}),drop:()=>done({error:'Lecture interrompue.'})}))done({error:'Le contrôle n’a pas pu démarrer.'})
 }
 // L’état qui vient d’être lu passe devant celui du relevé, jusqu’au relevé suivant.
 const wapt=s=>!s.again&&clean(s.data?.tree?.wapt?.host_status)||s.host.status;
 function drawHosts(){paintHosts();hold()}
 function paintHosts(){
  machines.replaceChildren(heading('h2','Postes'));
  const total=Number.isSafeInteger(card?.hostsTotal)?card.hostsTotal:null;
  if(!park()){machines.append(el('p','','Le parc n’est pas chargé. Les postes de cette personne sont inconnus.'),box('actions',btn('Charger le parc','rotate','outline',()=>window.wxSource.hosts(()=>{},true))));return}
  if(!shown.length)machines.append(el('p','',!card&&account?'Les postes s’affichent avec la fiche du compte.':'Aucun poste WAPT ne cite ce compte dans le relevé.'));
  for(const s of shown){
   const block=box('ap-block'),h=s.host,top=box('ap-top',heading('h3',s.name||label(h)));block.dataset.block='host';block.dataset.uuid=clean(h?.uuid);
   if(s.caller){top.append(tag('Poste appelant','warn'));block.dataset.caller=''}
   if(!h){
    block.append(top,el('p','ap-fail','Fiche absente ou en double dans le relevé. Vérifiez le poste avant d’agir.'));machines.append(block);continue
   }
   top.append(stateNode(wapt(s),'host'),stateNode(h.reachable,'reach'));
   const seen=clean(s.source),origin=[seen,...at(seen?' · ':'',s.stamp)],known=sure(h);
   block.append(top,facts([...s.data?[]:[['Dernier contact',at('',h.contact)]],['Adresse IP',clean(h.ip)],['Site',clean(h.siteName)||clean(h.businessSite||h.site)],...origin.some(Boolean)?[['Compte vu',origin]]:[]]));
   if(s.conflict)block.append(el('p','ap-fail','Les relevés de ce poste ne citent pas tous le même compte.'));
   if(!known)block.append(el('p','ap-fail','UUID à vérifier dans Postes. Les erreurs et la file ne se lisent pas ici : elles viendraient peut-être d’une autre fiche.'));
   if(s.data&&known){const tiles=box('rp-metrics');window.wxRepair.drawQueue(tiles,s.data,h);block.append(tiles,stamped('Erreurs et file lues',s.readAt))}
   else if(s.wait)block.append(el('p','','Lecture des erreurs et de la file…'));
   if(s.error)block.append(trouble(s.error,()=>readHost(s)));
   if(s.net)block.append(s.net.wait?el('p','','Contrôle du réseau…'):s.net.error?el('p','ap-fail',s.net.error):facts([['Résolution DNS',clean(s.net.dns)],['Réponse au ping',clean(s.net.ping)],...clean(s.net.warning)?[['À vérifier',s.net.warning]]:[]]));
   if(s.net&&!s.net.wait)block.append(stamped('Réseau contrôlé',s.net.at));
   const bar=gestures('host',h,['host','repair','tracking'],label(h));
   const ping=btn(s.net&&!s.net.wait?'Contrôler de nouveau':'Contrôler le réseau','wave','outline',()=>reach(s));ping.dataset.act='network';
   if(s.net?.wait){ping.setAttribute('aria-disabled','true');ping.title='Le contrôle est en cours.'}
   bar.prepend(ping);
   if(known&&(!s.data||s.again)&&!s.wait&&!s.error)bar.prepend(btn('Lire les erreurs et la file','list','outline',()=>readHost(s)));
   block.append(bar);machines.append(block)
  }
  const listed=list(card?.hosts).length;
  if(total>listed)machines.append(el('small','',plural(total-listed,'autre poste','autres postes')+'. Utilisez « Ses postes dans le parc ».'))
 }

 // La note reprend ce qui a été lu, rien de plus. Une lecture qui manque se dit.
 function build(at=Date.now()){
  const day=v=>date(v,{relative:false}),lines=[['Appel',day(at)]],hidden='non inclus',parts=[lines],on=key=>include[key].checked;
  if(card){
   lines.push(['Compte',on('person')?called(card)+' ('+(clean(card.account)||clean(card.login))+')':hidden]);
   if(on('contact'))lines.push(['Téléphone',list(card.phones).join(', ')||'–'],['Adresse e-mail',clean(card.mail)||'–']);
   lines.push(['État',card.enabled===true?'Actif':card.enabled===false?'Désactivé':'–'],['Verrouillage',lockWord(card)+(card.locked===true&&card.lockedAt?' depuis le '+day(card.lockedAt):'')],
    ['Mot de passe',card.pwdSetAt?'Changé le '+day(card.pwdSetAt):'–'],['Dernière connexion',card.lastLogonApprox?'Vers le '+day(card.lastLogonApprox):'–'],['Fiche lue le',day(cardAt)]);
   const seen=locks?.data?.seen;
   if(locks?.data)lines.push(['Verrouillages lus',seen?clean(seen.count)+' sur '+clean(locks.data.period)+', le dernier le '+day(seen.when):'Aucun sur '+clean(locks.data.period)]);
   if(seen)lines.push(['Poste appelant',!clean(seen.caller)?'–':(on('host')?clean(seen.caller):hidden)+(seen.callerAt?' (signalé le '+day(seen.callerAt)+')':'')])
  }else lines.push(['Compte','non lu']);
  shown.filter(s=>s.host).forEach((s,i)=>{
   const w=s.data?.tree?.wapt||{},count=key=>Number.isSafeInteger(w[key])&&w[key]>=0?String(w[key]):'–';
   // Les mêmes valeurs qu’à l’écran : celles de la dernière lecture, sinon celles du relevé.
   parts.push([['Poste '+(i+1),on('host')?label(s.host):hidden],['État WAPT',state(wapt(s),'host').text],['Connexion',state(s.host.reachable,'reach').text],['Dernier contact',day(w.last_seen_on||s.data?.contact||s.host.contact)],
    ...s.data?[['Erreurs et file lues le',day(s.readAt)],['Erreurs',count('errors_count')],['Tâches en cours',count('running_tasks_count')]]:[['Erreurs et file','non lues']],...s.net&&!s.net.wait&&!s.net.error?[['Ping',clean(s.net.ping)||'–',day(s.net.at)]]:[]])
  });
  return parts.map(p=>p.map(x=>x.join(' · ')).join('\n')).join('\n\n')
 }
 function drawNote(){if(note.open&&active())noteText.textContent=build()}

 // Une action finie se relit : la fiche dit le nouvel état, pas l’intention.
 window.wxComptes.changed(target=>{if(card&&same(card.id,target.id)){drawPerson('read');readCard()}});
 function open({account:who,host,text}={}){
  if(!can('Appel'))return window.wxFeatures.deny();
  show('Appel');
  if(who){query.value='';openAccount(who)}
  else if(host){query.value='';openHost(host)}
  else if(clean(text)){query.value=clean(text);ask()}
  return true
 }
 // Pendant qu’un autre écran s’affiche, la relecture attend le retour.
 let late=false;
 function refresh(){late=page!=='Appel';if(late)return;if(card)readCard();else readNext()}
 window.addEventListener('wxPage',e=>{if(e.detail==='Appel')queueMicrotask(()=>{
  if(active()){if(late)refresh();return}
  if(!again)idle();if(!document.querySelector('dialog[open]'))query.focus({preventScroll:true})
 })});
 // Un nouveau relevé garde l’appel ouvert. Les postes se retrouvent par leur UUID, puis la fiche se relit.
 window.addEventListener('wxData',()=>{
  if(!active()){if(again)again();else idle();return}
  for(const s of shown)if(s.host){s.host=byId(s.host.uuid);s.again=true;s.error=''}
  drawHosts();refresh()
 });
 // Se déconnecter ou changer de compte Windows referme l’appel. Rien ne passe d’une session à l’autre.
 for(const event of ['wxClear','wxLogout','wxCredentialsChanged'])window.addEventListener(event,reset);
 // Le rideau efface la note préparée. Les lectures restent, comme sur les autres écrans.
 window.addEventListener('wxMask',()=>{note.open=false;noteText.textContent=''});
 for(const event of ['wxFeaturesChanged','wxReadOnly'])window.addEventListener(event,()=>{if(active()){drawPerson();drawHosts()}});
 close();idle();
 // Le geste « Prise d’appel » n’a rien à proposer sur la personne ou le poste déjà affichés.
 const shows=t=>page==='Appel'&&(!!card&&same(card.id,t?.id)||shown.some(s=>s.host===t));
 window.wxPrise=Object.freeze({open,shows})
})();
