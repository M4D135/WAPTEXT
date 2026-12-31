;(()=>{
 'use strict';
 // Remplacer un poste : l’ancien et le nouveau côte à côte, puis ce qui reste à faire sur le nouveau.
 // Chaque étape ouvre un écran existant avec le nouveau poste pour cible. Rien ne part d’ici, rien
 // ne se copie tout seul, et aucune étape ne vise l’ancien poste.
 const clean=v=>String(v??'').trim(),lower=v=>clean(v).toLowerCase(),dns=v=>lower(v).replace(/\.$/,'');
 const {number,plural,dateNode}=window.wxFormat;
 const box=(css,...nodes)=>{const n=el('div',css);n.append(...nodes);return n};
 const id=(key,n)=>{n.id='rp'+key;return n};
 const run=(text,im,fn,css='outline')=>{const b=button(text,im,css,()=>{if(!locked())fn()});b.type='button';return b};
 const chip=(text,tone)=>{const n=el('span','tag wx-state',text);n.dataset.tone=tone;return n};
 const nameOf=h=>clean(h?.name)||clean(h?.fqdn),clock=at=>new Date(at).toLocaleTimeString('fr-FR',{hour:'2-digit',minute:'2-digit'});
 const can=key=>window.wxFeatures?.can(key)!==false;
 const LISTS={packages:'host',software:'software'};
 document.head.append(el('style','',[
 '#rpDesk .card{gap:12px}#rpDesk h2{font-size:16px}#rpDesk .between{flex-wrap:wrap;gap:9px}#rpDesk button{min-height:32px;font-size:12.5px;padding:6px 10px}',
 '.rp-pair{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1fr);gap:13px}.rp-side{display:grid;gap:4px;align-content:start;padding:12px 14px;border:1px solid var(--line);border-radius:12px;min-width:0;overflow-wrap:anywhere}.rp-side strong{font-size:16px}.rp-side small{font-size:12px;user-select:text}.rp-side.fresh{border-color:var(--wx-accent);background:var(--wx-soft)}',
 '.rp-step{display:grid;gap:8px;padding:12px 0;border-top:1px solid var(--line)}.rp-step:first-of-type{border-top:0}.rp-step .rp-head{display:flex;flex-wrap:wrap;gap:7px 11px;align-items:center}.rp-step .rp-head>div{flex:1;min-width:min(240px,100%)}.rp-step ul{list-style:none;margin:0;padding:0;display:grid;gap:4px;max-height:250px;overflow:auto;overscroll-behavior:contain}.rp-step li{display:flex;flex-wrap:wrap;gap:6px 10px;align-items:center;padding:5px 9px;border-radius:8px;background:var(--wx-soft);font-size:12.5px;overflow-wrap:anywhere}.rp-step li>span{flex:1;min-width:150px;user-select:text}#rpDesk .rp-step li button{min-height:26px;padding:3px 8px;font-size:12px}',
 '#rpGrid{overflow:auto;max-height:calc(100vh - 210px);border:1px solid var(--line);border-radius:10px}#rpGrid table{border-collapse:separate;border-spacing:0;table-layout:fixed;width:100%;min-width:620px;font-size:12.5px;text-align:left}#rpGrid :is(td,th){padding:7px 10px;border-bottom:1px solid var(--line);overflow-wrap:anywhere;vertical-align:top}#rpGrid thead th{position:sticky;top:0;z-index:1;background:var(--wx-soft)}#rpGrid tbody th[colspan]{font-size:13px;background:var(--wx-hover)}#rpGrid tbody th[colspan] small{margin-left:9px;font-weight:400}#rpGrid :is(td,th):last-child{width:152px}#rpGrid td{user-select:text}',
 '#rpBar{margin-bottom:14px;padding:11px 15px;border-left:4px solid var(--wx-accent)}#rpBar .between{flex-wrap:wrap;gap:8px 14px}@media(max-width:700px){.rp-pair{grid-template-columns:minmax(0,1fr)}}'
 ].join('\n')));

 // --- Les deux postes. Ce qui est lu reste lu tant que le poste ne change pas, avec son heure.
 let old=null,fresh=null,rest=[],gaps=true,picked='',owner='';
 const session=()=>{const s=wxSource.current();return s?s.server+'\n'+s.user:''};
 const side=h=>({host:h,card:null,packages:null,software:null,errors:{},busy:new Set()});
 const hosts=()=>wxSource.current()?.hosts||[];
 const refusal=h=>window.wxRemplacer.refusal(old?.host,h,hosts(),wxUuid.audit(wxSource.current()).reasons);
 function start(h){
  const read=window.wxFiche.data();
  old=side(h);fresh=null;rest=[];owner=session();
  // Ce que la fiche ouverte vient de lire sert tout de suite.
  if(read.host===h)for(const k of ['card','packages','software'])old[k]=read[k];
  show('Postes');draw()
 }
 function choose(h){
  const why=refusal(h);
  if(why){notice(why,'warn');return}
  fresh=side(h);show('Remplacement');read(['packages','software'])
 }
 function forget(){old=fresh=null;rest=[];draw()}
 function stop(){forget();if(page==='Remplacement')show('Postes')}
 // Avant d’ouvrir un écran : les deux fiches sont encore sûres et la cible est bien le nouveau poste.
 // Un poste absent du relevé et un UUID porté par deux fiches sont deux raisons différentes.
 const shared=(s,name)=>s&&!hosts().includes(s.host)&&hosts().some(h=>lower(h.uuid)===lower(s.host.uuid))?'UUID '+name+' partagé par plusieurs fiches. Départagez-les dans Postes.':'';
 const lost=()=>shared(old,'de l’ancien poste')||shared(fresh,'du nouveau poste')||(hosts().includes(fresh?.host)?refusal(fresh.host):'Le nouveau poste n’est plus dans le relevé affiché. Actualisez le parc ou choisissez un autre poste.');
 function aim(){
  const why=lost();
  if(why){notice(why,'warn');return false}
  if(!wxSource.selectTarget(fresh.host))return false;
  const [found,...others]=wxSource.findHost();
  if(found===fresh.host&&!others.length)return true;
  notice('Le nom du nouveau poste désigne plusieurs fiches. Rien n’est ouvert.','warn');return false
 }

 // --- Lectures : deux listes WAPT par poste dès la comparaison, l’annuaire sur demande
 function read(kinds,again=false){
  for(const s of [old,fresh])for(const k of kinds)if(s&&(again||!s[k])&&!s.busy.has(k)){s.busy.add(k);rest.push([s,k])}
  more();draw()
 }
 function more(){
  while(rest.length&&!locked()){
   const [s,k]=rest.shift(),mine=()=>s===old||s===fresh;
   if(!mine())continue;
   const done=(got,error,{kind}={})=>{
    s.busy.delete(k);if(got||kind==='void')s[k]=got;
    if(got)delete s.errors[k];else s.errors[k]=error;
    draw();if(rest.length)setTimeout(more);else if(mine())ended()
   };
   const sent=k==='card'?window.wxFiche.readObject(s.host,dns(s.host.fqdn)||lower(s.host.name),state,done,mine):window.wxFiche.readList(LISTS[k],s.host,done,mine);
   if(!sent)done(null,'La lecture n’a pas pu démarrer.')
  }
 }

 // Une phrase quand tout est revenu, et le moyen d’y retourner depuis une autre vue.
 function ended(){
  if([old,fresh].some(s=>s?.busy.size))return;
  const failed=[old,fresh].flatMap(s=>Object.values(s?.errors||{}));
  notice(failed.length?'Comparaison incomplète · '+failed[0]:'Comparaison à jour.',failed.length?'warn':'ok',page==='Remplacement'||!fresh?undefined:{label:'Ouvrir',run:()=>show('Remplacement')})
 }

 // --- Écrans ouverts par les étapes
 const fill=(key,value)=>{const n=$(key);n.value=value;n.dispatchEvent(new Event('input',{bubbles:true}))};
 function move(unit){
  if(!aim())return;
  show('Ou');
  // La destination reste à choisir dans la liste : le filtre la montre, il ne la sélectionne pas.
  fill('ouSearch',unit.replace(/\s*(?<!\\),\s*/g,','));
  if(window.wxEnterprise?.lab0!==false&&/^[a-z]{2}$/i.test(clean(old.host.site)))fill('ouSite',clean(old.host.site).toUpperCase());
  notice('Unité de l’ancien poste · '+unit+'. Chargez les unités, choisissez la destination, puis vérifiez-la.')
 }
 const groups=()=>{if(aim())studioView.link('prefillComputer',fresh.host)};
 // Un paquet à la fois, sur le nouveau poste seul. Une sélection en cours n’est jamais remplacée.
 function deploy(op,name){
  if(!aim())return;
  const chosen=wxPostes.selected();
  if(wxPostes.checked()&&!(chosen.length===1&&chosen[0]===fresh.host)){notice('D’autres postes sont cochés. Videz la sélection dans Postes, puis recommencez.','warn');return}
  if(!chosen.length&&!(wxPostes.focus([fresh.host],'Nouveau poste')===true&&wxPostes.useBatch([wxSource.hostIndex(fresh.host)],wxSource.current().revision))){notice('Le nouveau poste n’a pas pu être coché. Actualisez le parc.','warn');return}
  show('deploiement');
  const b=document.querySelector('[data-deploy-op='+op+']');
  if(b.disabled){notice(b.dataset.why||'Ce client WAPT ne propose pas cette action.','warn');return}
  b.click();fill('deploy-package',name);$('deploy-package').scrollIntoView({block:'center'});
  notice(name+' · '+nameOf(fresh.host)+'. Vérifiez le client, puis préparez la demande.')
 }
 function search(word){
  if(!aim())return;
  show('Depot');fill('dpSearch',word);notice('Dépôt filtré sur « '+word+' ». Ajustez la recherche si besoin.')
 }

 // --- Ce qui reste à faire
 const DEPLOY=[['install','Installer…','download'],['auditPackage','Auditer…','scan']];
 const STEPS={
  move:{title:'Unité d’organisation',todo:()=>'L’ancien poste est dans une autre unité.',done:'Même unité que l’ancien poste.',unread:'Unité inconnue pour un des deux postes.',open:['Ouvrir Rangement OU','tree','Ou',items=>move(items[0].name)]},
  groups:{title:'Groupes Active Directory',todo:n=>plural(n,'groupe direct absent','groupes directs absents')+' du nouveau poste.',done:'Aucun groupe direct ne manque.',unread:'Groupes non lus. Utilisez « Lire l’annuaire ».',open:['Ouvrir dans l’Explorateur AD','tree','Annuaire',groups]},
  packages:{title:'Paquets WAPT',todo:n=>plural(n,'paquet absent','paquets absents')+' du nouveau poste.'+(n>1?' Traitez-les un par un.':''),done:'Aucun paquet ne manque.',unread:'Paquets non lus.',
   item:r=>can('deploiement')?DEPLOY.filter(([op])=>can('deploy.'+op)).map(([op,text,im])=>[text,im,()=>deploy(op,r.name)]):[]},
  software:{title:'Logiciels hors paquets',todo:n=>plural(n,'logiciel absent','logiciels absents')+' du nouveau poste, sans paquet WAPT connu.',done:'Aucun logiciel ne manque.',unread:'Logiciels non lus.',
   item:r=>r.word&&can('Depot')?[['Chercher un paquet…','scan',()=>search(r.word)]]:[]}
 };
 const STATES={todo:['À faire','warn'],partial:['À vérifier','warn'],unread:['Non lu','off'],done:['Rien à faire','ok']};
 const PARTIAL='Une liste est vide ou partielle : une absence n’est qu’un indice.';
 function stepNode({key,count,items,certain,state}){
  const S=STEPS[key],n=box('rp-step'),said=state==='todo'?S.todo(count):state==='partial'?'Aucune absence vue.':S[state];
  n.dataset.step=key;n.dataset.state=state;
  const errors=[old,fresh].map(s=>s.errors[key==='groups'||key==='move'?'card':key]).filter(Boolean);
  const text=box('',el('strong','',S.title),el('p','',[said,!certain&&state!=='unread'?PARTIAL:'',...(state==='unread'||key!=='move'?new Set(errors):[])].filter(Boolean).join(' ')));
  const head=box('rp-head',chip(...STATES[state]),text);
  if(S.open&&state!=='done'&&can(S.open[2])&&(key!=='move'||state==='todo'))head.append(run(S.open[0],S.open[1],()=>S.open[3](items)));
  n.append(head);
  if(items.length){
   const list=el('ul');
   for(const r of items.slice(0,20)){
    const li=el('li');li.append(el('span','',[r.name,r.version].filter(Boolean).join(' · ')));
    for(const [title,im,fn] of S.item?.(r)||[]){const b=run(title,im,fn);b.setAttribute('aria-label',title.replace('…','')+' '+r.name+' sur le nouveau poste');li.append(b)}
    list.append(li)
   }
   if(items.length>20)list.append(el('li','','Et '+plural(items.length-20,'autre')+', à voir dans la comparaison.'));
   n.append(list)
  }
  return n
 }

 // --- Les deux colonnes
 const VERDICT={same:'Identique',different:'Différent',missing:'Absent du nouveau',extra:'En plus',unknown:'Inconnu',info:''};
 const verdict=r=>r.info?'info':r.unknown||r.cells.some(c=>c.state==='unknown')?'unknown':!r.different?'same':r.cells[1].state==='absent'?'missing':r.cells[0].state==='absent'?'extra':'different';
 const readAt=key=>{const k=key==='groups'?'card':key,[a,b]=[old[k]?.at,fresh[k]?.at];return a&&b?'Ancien lu à '+clock(a)+', nouveau à '+clock(b):'Non lu pour '+(!a&&!b?'les deux postes':a?'le nouveau':'l’ancien')};
 // Les codes de WAPT se lisent comme partout ailleurs. Un code inconnu reste tel quel.
 const CODES={status:'host',audit:'audit'};
 const worded=(r,c)=>{const got=CODES[r.key]&&window.wxFormat.state(c.text,CODES[r.key]);return got?.known?got.text:c.text};
 function table(result){
  const t=el('table'),head=el('tr'),thead=el('thead');t.setAttribute('aria-label','Comparaison des deux postes');
  for(const title of ['Donnée','Ancien · '+result.columns[0].title,'Nouveau · '+result.columns[1].title,'Constat']){const th=el('th','',title);th.scope='col';head.append(th)}
  thead.append(head);t.append(thead);
  for(const s of result.sections){
   const body=el('tbody'),tr=el('tr'),th=el('th','',s.title+' '),rows=s.rows.filter(r=>!gaps||r.info||r.different||verdict(r)==='unknown'&&s.key==='identity');
   th.colSpan=4;th.scope='rowgroup';
   if(s.key!=='identity')th.append(el('small','',[s.read.every(Boolean)?plural(s.counts.different,'écart')+' · '+plural(s.counts.same,'identique'):'',readAt(s.key),result.partial[s.key]?'liste vide ou partielle':''].filter(Boolean).join(' · ')));
   tr.append(th);body.append(tr);
   if(s.read.every(Boolean))for(const r of s.key==='identity'?rows:rows.filter(r=>!r.info)){
    const line=el('tr'),v=verdict(r),name=el('th','',r.label);name.scope='row';line.dataset.verdict=v;
    line.append(name,...r.cells.map(c=>el('td','',c.state==='unknown'?'–':s.key==='identity'?worded(r,c):c.text)));
    const last=el('td');if(VERDICT[v])last.append(v==='same'||v==='unknown'?VERDICT[v]:chip(VERDICT[v],v==='missing'?'bad':v==='extra'?'run':'warn'));
    line.append(last);body.append(line)
   }
   t.append(body)
  }
  return t
 }

 const desk=id('Desk',box('stack')),state=id('State',el('p'));state.setAttribute('role','status');
 $('Remplacement').append(desk);
 function sideNode(title,s,css){
  const h=s.host,contact=el('small','','Dernier contact ');contact.append(dateNode(h.contact));
  return box('rp-side '+css,el('span','caps',title),el('strong','',nameOf(h)),el('small','',clean(h.fqdn)||'Nom DNS absent'),el('small','','UUID '+(clean(h.uuid)||'absent')),contact)
 }
 const draw=()=>window.wxFicheResume.hold(desk,paint);
 function paint(){
  drawBar();
  if(page!=='Remplacement'){if(!fresh)desk.replaceChildren();return}
  if(!old||!fresh){
   desk.replaceChildren(window.wxVide({title:old?'Choisissez le nouveau poste':'Aucun remplacement en cours',image:'monitor',
    text:old?'Cochez le nouveau poste dans Postes, puis « Comparer ».':'Ouvrez la fiche de l’ancien poste, puis « Intervenir » et « Remplacer par… ».',actions:[{label:'Ouvrir Postes',image:'monitor',main:true,view:'Postes',run:()=>show('Postes')}]}));return
  }
  const why=lost(),result=window.wxRemplacer.compare(old,fresh),steps=window.wxRemplacer.plan(result,old).filter(s=>s.key!=='groups'||can('Annuaire'));
  const busy=[old,fresh].some(s=>s.busy.size),left=steps.filter(s=>s.state!=='done').length;
  state.textContent=why||(busy?'Lecture en cours…':left?plural(left,'point')+' à voir sur '+nameOf(fresh.host)+'.':'Rien ne manque d’après les listes lues.');
  const lists=id('Lists',run('Relire les listes WAPT','rotate',()=>read(['packages','software'],true))),ad=id('Directory',run(old.card&&fresh.card?'Relire l’annuaire':'Lire l’annuaire','tree',()=>read(['card'],true)));
  lists.disabled=ad.disabled=busy||!!why;lists.dataset.why=ad.dataset.why=why||'La lecture est en cours.';ad.dataset.view='Annuaire';
  const todo=id('Steps',box('card',box('between',box('',el('h2','','Ce qui reste à faire sur '+nameOf(fresh.host)),state),box('actions',lists,ad))));
  for(const s of steps)todo.append(stepNode(s));
  if(why)for(const b of todo.querySelectorAll('.rp-step button')){b.disabled=true;b.dataset.why=why}
  const only=el('label','check'),mark=id('Gaps',el('input'));mark.type='checkbox';mark.checked=gaps;mark.onchange=()=>{gaps=mark.checked;draw()};only.append(mark,el('span','','Écarts seulement'));
  const grid=id('Grid',box('',table(result))),at=$('rpGrid')?.scrollTop||0;grid.tabIndex=0;grid.setAttribute('role','region');grid.setAttribute('aria-label','Comparaison des deux postes');
  desk.replaceChildren(
   box('card',box('rp-pair',sideNode('Ancien poste',old,''),sideNode('Nouveau poste',fresh,'fresh')),box('between',el('small','','Vérifiez l’UUID et le nom DNS. Un nom court identique ne suffit pas à reconnaître un poste.'),
    box('actions',run('Terminer','ok',stop),run('Choisir un autre poste','monitor',()=>{fresh=null;show('Postes');draw()}),...(can('Renommer')?[id('Rename',run('Renommer le nouveau poste…','edit',()=>{if(aim())show('Renommer')}))]:[]),id('Open',run('Ouvrir la fiche du nouveau poste','right',()=>{if(aim())window.wxFiche.open(fresh.host,'Résumé')}))))),
   todo,box('card',box('between',el('h2','','Comparaison'),only),grid));
  grid.scrollTop=at
 }

 // Rappel affiché sur les autres vues : choisir le nouveau poste, puis revenir à la comparaison.
 const bar=id('Bar',box('card'));bar.hidden=true;
 document.querySelector('main > .content > .page-head').after(bar);
 function drawBar(){
  bar.hidden=!old||page==='Remplacement'||!can('Remplacement');
  if(bar.hidden){bar.replaceChildren();picked='';return}
  const chosen=fresh?[]:wxPostes.selected(),n=fresh?0:wxPostes.checked()||0,one=chosen.length===1?chosen[0]:null;
  const why=fresh?'':n>1?number(n)+' postes sont cochés. Gardez seulement le nouveau.':n&&!one?'Le poste coché est masqué par un filtre.':shared(old,'de l’ancien poste')||refusal(one);
  const said=fresh?'Remplacement de '+nameOf(old.host)+' par '+nameOf(fresh.host):why||nameOf(one)+' · '+clean(one.fqdn)+' · UUID '+clean(one.uuid);
  // Redessiner à l’identique ferait perdre le focus à chaque case cochée ailleurs.
  const mark=(page==='Postes')+said;
  if(picked===mark)return;
  picked=mark;
  const go=fresh?run('Revenir à la comparaison','right',()=>show('Remplacement'),'gradient'):run(one&&!why?'Comparer avec '+nameOf(one):'Comparer','right',()=>choose(wxPostes.selected()[0]),'gradient');
  id('Go',go);go.disabled=!!why;go.dataset.why=why;
  const text=box('fill',el('strong','',fresh?said:'Remplacer '+nameOf(old.host)));text.setAttribute('role','status');
  if(!fresh)text.append(el('p','',said));
  bar.replaceChildren(box('between',text,box('actions',run(fresh?'Terminer':'Abandonner','',stop),...(!fresh&&page!=='Postes'?[run('Ouvrir Postes','monitor',()=>show('Postes'))]:[]),go)))
 }

 window.wxGestes.add('host','replace',{title:'Remplacer par…',icon:'rotate',group:'Suivi',words:['remplacer'],feature:['Remplacement','Postes'],
  shown:h=>wxSource.hostIndex(h)>=0||hosts().includes(h),reason:h=>wxUuid.audit(wxSource.current()).reasons.has(h)?'UUID à vérifier dans Postes avant de remplacer ce poste.':'',run:start});
 // Un relevé plus récent garde ce qui a été lu. Chaque poste se retrouve par son UUID, jamais par son nom.
 window.addEventListener('wxData',()=>{
  if(old&&owner!==session())return forget();
  for(const s of [old,fresh])if(s){const found=hosts().filter(h=>lower(h.uuid)===lower(s.host.uuid));if(found.length===1)s.host=found[0]}
  if(old)draw()
 });
 for(const event of ['wxClear','wxLogout'])window.addEventListener(event,forget);
 for(const event of ['wxPage','wxSelection','wxFeaturesChanged'])window.addEventListener(event,draw);
 window.addEventListener('wxReads',()=>{if(rest.length)setTimeout(more)});
})();
