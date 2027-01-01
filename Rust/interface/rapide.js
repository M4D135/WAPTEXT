;(()=>{
 'use strict';
 // Ctrl + K. Une saisie trouve une vue, un poste, un compte, un groupe, un paquet, un site ou un
 // réglage. Un verbe au début ou à la fin propose le geste, Tab montre tous ceux d’un résultat.
 // Rien ne part d’ici : un geste ouvre son écran, son aperçu ou sa confirmation.
 const quick=$('searchBox'),input=$('quickInput'),output=$('quickRows'),count=$('quickCount');
 const can=key=>window.wxFeatures?.can(key)!==false,{called}=window.wxComptes,{plural}=window.wxFormat;
 const clean=v=>String(v??'').trim(),fold=v=>clean(v).normalize('NFD').replace(/\p{M}/gu,'').toLowerCase().replace(/\s+/g,' ');
 const key=h=>clean(h?.uuid)||clean(h?.fqdn)||clean(h?.name),label=h=>clean(h.name)||clean(h.fqdn)||'Poste sans nom';
 const order=new Intl.Collator('fr',{numeric:true,sensitivity:'base'});
 const KINDS={
  host:{title:'Postes',image:'monitor',limit:40,words:['postes','poste']},
  account:{title:'Comptes',image:'user',limit:20,words:['comptes','compte','utilisateur']},
  group:{title:'Groupes',image:'tree',limit:20,words:['groupes ad','groupes','groupe']},
  package:{title:'Paquets',image:'box',limit:20,words:['paquets','paquet']},
  site:{title:'Sites',image:'location',limit:12,words:['sites','site','lieux']},
  setting:{title:'Réglages',image:'settings',limit:8,words:['réglages','réglage','paramètres']}
 };
 // Mémoire de la session : elle s’efface à la déconnexion et quand l’écran se masque.
 const recents=[],opened=[];
 const found=new WeakMap();
 let parkOf=null,park=null,depot=null,lookup=null,sub=null;

 // Le relevé se prépare une seule fois. Chaque frappe ne relit que des textes déjà réduits.
 function data(){
  const now=window.wxSource.current();
  if(parkOf===now)return park;
  parkOf=now;if(!now)return park=null;
  const sites=new Map(),hosts=now.hosts.map(h=>{
   const code=clean(h.businessSite??h.site);
   if(code){
    const s=sites.get(code)||{code,name:'',town:'',count:0};s.count++;s.name||=clean(h.siteName);s.town||=clean(h.siteTown);sites.set(code,s)
   }
   return {h,name:fold(h.name)||fold(h.fqdn).split('.')[0],text:fold([h.name,h.fqdn,h.ip,h.user].map(clean).join(' '))}
  }).sort((a,b)=>order.compare(label(a.h),label(b.h)));
  return park={hosts,sites:[...sites.values()].map(s=>({...s,text:fold([s.code,s.name,s.town].join(' '))})).sort((a,b)=>order.compare(a.code,b.code))}
 }
 const match=(text,terms)=>terms.every(t=>text.includes(t));
 // Un nom exact passe devant un nom qui commence pareil, puis devant le reste.
 const rank=(name,query)=>name===query?0:name.startsWith(query)?1:2;
 function best(items,query,name){return items.map((x,i)=>[rank(name(x),query),i,x]).sort((a,b)=>a[0]-b[0]||a[1]-b[1]).map(x=>x[2])}
 // Les réponses connues pour un type. `more` : ce qu’il faut lire pour en savoir plus.
 function targets(on,text){
  const query=fold(text),terms=query.split(' ').filter(Boolean),all=data();
  const row=(target,name,small)=>({on,target,name,small});
  if(on==='host')return {rows:all?best(all.hosts.filter(x=>match(x.text,terms)),query,x=>x.name).map(({h})=>row(h,label(h),clean(h.user)||clean(h.ip)||clean(h.os)||'WAPT')):[]};
  if(on==='site')return {rows:all?best(all.sites.filter(s=>match(s.text,terms)),query,s=>fold(s.code)).map(s=>row(s,[s.code,s.name].filter(Boolean).join(' · '),[s.town,plural(s.count,'poste')].filter(Boolean).join(' · '))):[]};
  if(on==='setting')return {rows:terms.length?(window.wxFeatures?.list?.()||[]).filter(f=>!Object.hasOwn(pages,f.key)&&match(fold(f.label+' '+f.section),terms)).map(f=>row(f,f.label,f.section)):[]};
  if(on==='package'){
   if(depot)return {rows:best(depot.filter(p=>match(p.text,terms)),query,p=>fold(p.name)).map(p=>row(p,p.name,plural(p.versions,'version')))};
   return {rows:[],more:all&&terms.length&&can('Depot')?{title:'Chercher « '+text+' » dans le dépôt',image:'box',run:readDepot}:null}
  }
  if(!can('quickAccounts')||!can('Annuaire'))return {rows:[]};
  const got=lookup?.text===query&&lookup.done[on];
  if(got)return {said:got.said,rows:got.rows.map(t=>row(t,called(t),[got.near?'Nom proche':'',t.login,t.department||t.unit,t.locked===true?'Verrouillé':'',t.enabled===false?'Désactivé':''].map(clean).filter(Boolean).join(' · ')))};
  if(lookup?.text===query&&lookup.kinds.includes(on))return {rows:[],wait:true};
  return {rows:[],more:query.length>1?{title:'Chercher « '+text+' » dans l’annuaire',image:'tree',directory:on}:null}
 }
 // L’annuaire et le dépôt ne sont lus qu’à la demande. La palette reste ouverte pendant la lecture.
 function readDirectory(text,kinds){
  remember();const turn=lookup={text:fold(text),kinds,done:{}};
  const next=()=>{
   if(lookup!==turn)return;
   const kind=kinds.find(k=>!turn.done[k]);
   // La saisie a changé pendant la lecture : la suite ne servirait plus.
   if(kind&&!fold(input.value).includes(turn.text)){lookup=null;return}
   render(true);if(!kind)return;
   const done=got=>{if(lookup===turn){turn.done[kind]=got;next()}};
   if(!window.wxComptes.read({op:'find',kind:kind==='account'?'user':'group',text:clean(text)},r=>done(r.ok?{rows:r.data.rows,near:r.data.near===true,said:clean(r.data.warning)}:
    {rows:[],said:window.wxMessages.shape(clean(r.error)||'Lecture impossible.','error').text}),{label:'Recherche dans l’annuaire'}))done({rows:[],said:'L’annuaire n’a pas été interrogé.'})
  };
  next()
 }
 let reading=false,trouble='';
 function readDepot(){
  remember();reading=true;trouble='';render(true);
  if(window.wxSource.catalog(got=>{
   const names=new Map();
   for(const p of got.packages||[]){const name=clean(p.name);if(!name)continue;const x=names.get(name)||{name,versions:0,text:''};x.versions++;x.text+=' '+fold([name,p.description].map(clean).join(' '));names.set(name,x)}
   depot=[...names.values()].sort((a,b)=>order.compare(a.name,b.name));reading=false;if(quick.open)render(true)
  })===false){reading=false;trouble='Le dépôt n’a pas été lu.';render(true)}
 }
 window.addEventListener('wxQuery',e=>{
  if(reading&&e.detail?.op==='catalog'&&['error','cancel'].includes(e.detail.status)){reading=false;trouble='Dépôt non lu. '+clean(e.detail.error);if(quick.open)render(true)}
 });

 function remember(){
  const text=clean(input.value);
  if(text.length<2||!can('quickRecent'))return;
  const i=recents.findIndex(t=>fold(t)===fold(text));if(i>=0)recents.splice(i,1);
  recents.unshift(text);recents.length=Math.min(recents.length,8)
 }
 // Les postes consultés pendant la session, retrouvés dans le relevé du moment.
 const single=new Set(['Accueil','Inventaire','Ping','Partage','Reboot','Service','Cache','Journaux','Renommer','Ou','Laps']);
 function visited(){
  const hosts=can('quickRecent')&&single.has(page)?window.wxSource.findHost():[];
  if(hosts.length!==1)return;
  const id=key(hosts[0]),i=opened.indexOf(id);if(i>=0)opened.splice(i,1);
  opened.unshift(id);opened.length=Math.min(opened.length,6)
 }
 const openHosts=()=>opened.map(id=>data()?.hosts.filter(x=>key(x.h)===id)).filter(list=>list?.length===1).map(list=>list[0].h);
 function forget(){recents.length=opened.length=0;lookup=depot=sub=null;trouble='';reading=false;parkOf=park=null;if(quick.open)quick.close();clearRows()}

 function line({title,small='',image='',run,route='',hit=null,why='',stay=false}){
  const b=button(title,image,'link',()=>{if(locked())return;if(stay){run();return}remember();quick.close();run()});
  if(small)b.append(el('small','',small));
  if(route)b.dataset.route=route;
  if(hit)found.set(b,hit);
  if(why){b.disabled=true;b.title=b.dataset.why=why}
  return b
 }
 const first=hit=>window.wxGestes.of(hit.on,hit.target).find(g=>!g.reason);
 function main(hit){
  if(hit.on==='host'){window.wxSource.open(hit.target);return}
  if(hit.on==='setting'){window.wxFeatures.open(hit.target.key);return}
  first(hit)?.run(hit.target)
 }
 const result=hit=>line({title:hit.name,small:hit.small,image:KINDS[hit.on].image,hit,run:()=>main(hit)});
 const gesture=(g,hit)=>{const why=clean(g.reason?.(hit.target));return line({title:g.title+' · '+hit.name,small:why||hit.small,image:g.icon,hit,why,run:()=>g.run(hit.target)})};
 function catalogue(){
  const list=Object.entries(KINDS).map(([kind,k])=>({title:k.words[0],aliases:k.words.slice(1),kind}));
  for(const g of window.wxGestes.all())if(g.words.length&&KINDS[g.on])list.push({title:g.words[0],aliases:g.words.slice(1),gesture:g,kind:g.on});
  return list
 }
 function view(id){
  const [section,title,image]=pages[id],modes=modeSet(id);
  return line({title:modes?modes.title+' · '+modes.modes[id]:title,small:section,image,route:id,run:()=>show(id)})
 }
 function views(terms){
  return Object.entries(pages).filter(([id,[section,title]])=>{
   if(!can(id))return false;
   const modes=modeSet(id);
   if(!terms.length)return menuPage(id)===id||!can(menuPage(id));
   return match(fold([title,section,modes?.title,modes?.modes[id]].map(clean).join(' ')),terms)
  }).map(([id])=>id)
 }
 function render(keep=false){
  sub=null;
  const text=clean(input.value),query=fold(text),terms=query.split(' ').filter(Boolean),out=[],used=new Set();
  let total=0,cut=false;
  const section=(title,items,limit=Infinity)=>{
   if(!items.length)return;
   if(items.length>limit){cut=true;items=items.slice(0,limit)}
   out.push(el('h3','',title),...items);total+=items.filter(n=>n.tagName==='BUTTON').length
  };
  const further=[],said=[];
  const more=(got,text,before='')=>{
   if(got.wait)said.push('Lecture de l’annuaire…');
   if(got.said)said.push(got.said);
   if(got.more&&!further.some(m=>m.title===before+got.more.title&&m.kind===got.more.directory))further.push({...got.more,title:before+got.more.title,kind:got.more.directory,text})
  };
  if(!query){
   if(can('recent'))section('Vues récentes',[...new Set([...recentPages].reverse())].filter(id=>id!==page&&can(id)).slice(0,4).map(id=>{used.add(id);return view(id)}));
   if(can('quickRecent')){
    if(can('Accueil'))section('Postes ouverts',openHosts().map(h=>result({on:'host',target:h,name:label(h),small:clean(h.user)||clean(h.ip)||'WAPT'})));
    section('Recherches récentes',recents.map(t=>line({title:t,image:'history',stay:true,run:()=>{input.value=t;render();input.focus()}})))
   }
   section('Outils',views([]).filter(id=>!used.has(id)).map(view))
  }else{
   const link=can('links')&&window.wxLiens?.read(text);
   if(link)section('Lien',[line({title:'Ouvrir ce lien',small:'La cible est relue avant de s’ouvrir',image:'external',run:()=>window.wxLiens.open(text)})]);
   const read=can('quickVerbs')&&!link?window.wxVerbes.read(text,catalogue()):[],sure=read.some(v=>v.exact)?read.filter(v=>v.exact):read;
   const aimed=sure.filter(v=>v.rest),alone=sure.filter(v=>!v.rest),acts=[];
   for(const {verb,rest} of aimed){
    const got=targets(verb.kind,rest);
    if(!verb.gesture){
     section(KINDS[verb.kind].title,got.rows.map(result),KINDS[verb.kind].limit);used.add(verb.kind+rest);more(got,rest);continue
    }
    const able=got.rows.filter(hit=>verb.gesture.shown(hit.target));if(able.length>6)cut=true;
    acts.push(...able.slice(0,6).map(hit=>gesture(verb.gesture,hit)));
    more(got,rest,verb.gesture.title.replace(/…$/,'')+' · ')
   }
   section('Gestes',acts,18);
   if(!link){
    section('Outils',[...views(terms).map(view),...(window.wxAide.ready()&&match('ouvrir le guide aide documentation notice manuel',terms)?[line({title:'Ouvrir le guide',small:'Dans le navigateur, sans Internet',image:'book',run:()=>window.wxAide.open()})]:[]),...(window.wxLieux?.spots()||[]).filter(s=>match(fold([s.title,s.words,modeSet(s.page)?.title||pages[s.page][1]].join(' ')),terms)).map(s=>line({title:s.title,small:modeSet(s.page)?.modes[s.page]||pages[s.page][1],image:pages[s.page][2],run:()=>window.wxLieux.reach(s)})),...(window.wxEchecs?.views(terms)||[]).map(line),...(window.wxDepot?.views(terms)||[]).map(line),...(window.wxApplications?.views(terms)||[]).map(v=>line({...v,image:'box'}))]);
    section('Analyses du parc',(window.wxBilans?.list()||[]).filter(b=>match(fold(b.title),terms)).map(b=>line({title:b.title,small:'Analyse du parc',image:'wave',run:()=>window.wxBilans.open(b.id)})));
    // Un verbe suivi d’une cible a déjà dit ce qu’il cherche. Le reste de la phrase n’est pas un nom.
    const plain=!acts.length&&!further.length;
    for(const on of ['host','account','group','package','site','setting']){
     if(on==='host'&&!can('Accueil')||used.has(on+text)||on==='setting'&&query.length<3)continue;
     const got=targets(on,text);
     section(KINDS[on].title,got.rows.map(result),KINDS[on].limit);
     if(plain)more(got,text)
    }
    // Le verbe seul s’applique aux postes déjà ouverts. Sinon il dit ce qui manque.
    const ready=openHosts().slice(0,3),near=[],missing=[];
    for(const {verb} of alone){
     if(!verb.gesture){if(verb.kind==='site')section('Sites',targets('site','').rows.map(result),KINDS.site.limit);else if(['account','group','package'].includes(verb.kind))missing.push(KINDS[verb.kind].title);continue}
     if(verb.kind==='host'&&ready.length)near.push(...ready.filter(h=>verb.gesture.shown(h)).map(h=>gesture(verb.gesture,{on:'host',target:h,name:label(h),small:clean(h.user)})));
     else missing.push(verb.gesture.title.replace(/…$/,''))
    }
    section('Gestes sur les postes ouverts',near,9);
    if(missing.length)said.push([...new Set(missing)].slice(0,3).join(', ')+' · tapez un nom à la suite.')
   }
   // Une seule lecture de l’annuaire répond pour les comptes et les groupes d’une même saisie.
   const reads=[],asked=new Map();
   for(const m of further){
    if(!m.directory){reads.push(m);continue}
    const same=asked.get(m.title);if(same)same.kinds.push(m.directory);else{const x={...m,kinds:[m.directory]};asked.set(m.title,x);reads.push(x)}
   }
   const next=reads.map(m=>line({title:m.title,small:m.kinds?m.kinds.map(k=>KINDS[k].title).join(' et '):'Paquets',image:m.image,stay:true,run:()=>m.kinds?readDirectory(m.text,m.kinds):m.run()}));
   if(!link&&!data()){
    said.push('Le parc n’est pas chargé. Ses postes et ses sites ne sont pas cherchés.');
    next.push(line({title:'Charger le parc',small:'Postes et sites',image:'rotate',run:()=>window.wxSource.hosts(()=>{},true)}))
   }
   section('Chercher plus loin',next);
   if(reading)said.push('Lecture du dépôt…');if(trouble)said.push(trouble)
  }
  const notes=[...new Set(said)].map(t=>el('p','qk-said',t));
  if(!total&&!notes.length)notes.push(el('p','qk-said','Aucun résultat dans les vues, les réglages et le parc chargé.'));
  const held=keep&&output.contains(document.activeElement);
  output.replaceChildren(...notes,...out);output.scrollTop=0;
  count.textContent=(total===1?'1 résultat':plural(total,'résultat'))+(cut?' · Affinez la recherche':'');
  if(held)input.focus()
 }
 // Tab : tous les gestes d’un résultat, dans l’ordre du menu contextuel.
 function gestures(hit){
  const list=window.wxGestes.of(hit.on,hit.target);
  if(!list.length)return false;
  sub=hit;let group=null;const out=[el('h3','',hit.name)];
  for(const g of list){
   if(g.group&&g.group!==group)out.push(el('h3','qk-group',g.group));
   group=g.group;out.push(line({title:g.title,image:g.icon,small:g.reason,why:g.reason,run:()=>g.run(hit.target)}))
  }
  output.replaceChildren(...out,line({title:'Revenir aux résultats',image:'list',stay:true,run:leave}));output.scrollTop=0;
  count.textContent=plural(list.length,'geste');(output.querySelector('button:enabled')||input).focus();return true
 }
 function leave(){render();input.focus()}
 function clearRows(){input.value=trouble='';output.replaceChildren();count.textContent='';lookup=null;sub=null}

 $('finder').onclick=()=>{if(locked()||!can('quick')||quick.open)return;visited();quick.showModal();input.value='';render();input.focus()};
 document.addEventListener('keydown',e=>{if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='k'&&!document.querySelector('dialog[open]')){e.preventDefault();$('finder').click()}});
 $('closeSearch').onclick=()=>quick.close();
 quick.onclose=()=>{if(!quick.open)clearRows()};
 quick.oncancel=e=>{if(sub){e.preventDefault();leave()}};
 input.oninput=()=>{trouble='';render()};
 output.addEventListener('contextmenu',e=>{const hit=found.get(e.target.closest('button'));if(hit&&can('quickVerbs')){e.preventDefault();if(!sub)gestures(hit)}});
 quick.onkeydown=e=>{
  if(e.isComposing||e.altKey||e.ctrlKey||e.metaKey)return;
  const typing=e.target===input;
  if(e.key==='Escape'&&sub){e.preventDefault();e.stopPropagation();leave();return}
  if(e.key==='Tab'&&!e.shiftKey&&!sub&&can('quickVerbs')){
   const hit=found.get(typing?output.querySelector('button:enabled'):e.target);
   if(hit&&gestures(hit))e.preventDefault();return
  }
  if(e.key==='Enter'&&typing){e.preventDefault();output.querySelector('button:enabled')?.click();return}
  if(e.key!=='ArrowDown'&&e.key!=='ArrowUp')return;
  const list=[...output.querySelectorAll('button:enabled')],i=list.indexOf(e.target);
  if(!list.length)return;
  e.preventDefault();(list[e.key==='ArrowDown'?i+1:i<0?list.length-1:i-1]||input).focus()
 };
 window.addEventListener('wxPage',()=>queueMicrotask(visited));
 for(const event of ['wxClear','wxLogout','wxMask'])window.addEventListener(event,forget);
 window.addEventListener('wxCredentialsChanged',()=>{lookup=null;if(quick.open)render(true)});
 window.addEventListener('wxFeaturesChanged',()=>{if(!can('quickRecent'))recents.length=opened.length=0});
 document.head.append(el('style','','#quickRows .qk-said{margin:4px 11px;font-size:12.5px;color:var(--secondary)}#quickRows h3.qk-group{font-size:11px;margin-top:7px}#quickRows button:disabled{opacity:.6}'));
})();
