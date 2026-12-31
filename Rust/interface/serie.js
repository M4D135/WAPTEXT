;(()=>{
 'use strict';
 // Le même geste sur dix postes au plus : relancer un service ou lire les sessions. La page trie la
 // sélection de Postes et nomme chaque exclusion. Rust contrôle la liste, passe les postes un par un,
 // s’arrête au premier échec d’une relance et relit chacun. Rien ne s’efface en série.
 const P=window.wxPanneau,F=window.wxFormat,MAX=10,text=v=>v==null?'':String(v).trim(),list=v=>Array.isArray(v)?v:[];
 const can=key=>window.wxFeatures?.can(key)!==false,short=name=>text(name).split('.')[0].toLowerCase(),nameOf=h=>text(h?.fqdn)||text(h?.name),postes=n=>F.plural(n,'poste');
 const SERVICES={Spooler:'Impression',wuauserv:'Windows Update',BITS:'Transfert en arrière-plan',UsoSvc:'Orchestrateur de mises à jour',W32Time:'Horloge Windows',waptservice:'Agent WAPT'};
 document.head.append(el('style','',[
  '#pn-serie>.actions{align-items:flex-end}#pn-serie>.actions .field{width:235px;margin:0}#pn-serie>.actions>small{flex-basis:100%}#pn-serie>.actions>small:empty{display:none}',
  '#pn-serie td ul,#pn-serie .se-out{margin:0;padding:0;list-style:none;display:grid;gap:5px}#pn-serie td .tag+small{margin-top:3px}#pn-serie .se-out small{display:block}'
 ].join('\n')));
 // `kept` : postes retenus et dernière réponse de chacun. `out` : postes écartés et pourquoi.
 // `treated` : postes relancés par une série restée incomplète.
 let kept=[],out=[],treated=[],mode='service',service='Spooler',taken='',revision=null,running=false;

 // Postes ne rend sa sélection que si elle est entièrement visible. Sinon, la liste affichée et
 // l’empreinte de la sélection, publiée pour l’actualisation, disent quels postes un filtre cache.
 function chosen(hosts){
  const view=window.wxPostes,count=view?.checked()||0,shown=view?.selected()||[];
  if(shown.length===count)return {count,shown,masked:[]};
  const marks=[],seen=new Set(view.visible?.());
  window.dispatchEvent(new CustomEvent('wxAutoRefresh',{cancelable:true,detail:{ready:false,reason:'',set mark(v){marks.push(String(v))}}}));
  const all=marks.map(m=>/^\d+(,\d+)*$/.test(m)?m.split(',').map(i=>hosts[i]):[]).find(m=>m.length===count&&m.every(Boolean))||[];
  return {count,shown:all.filter(h=>seen.has(h)),masked:all.filter(h=>!seen.has(h))}
 }
 // Une sélection inchangée garde ce qui a été lu, sauf si on la redemande.
 function take(again){
  if(running)return;
  const data=window.wxSource.current(),hosts=list(data?.hosts),pick=chosen(hosts),rank=new Map(hosts.map((h,i)=>[h,i])),of=set=>set.map(h=>rank.get(h)).join();
  const sign=[data?.revision,pick.count,of(pick.shown),of(pick.masked)].join('|');
  if(!again&&sign===taken)return;
  taken=sign;revision=data?.revision;treated=[];kept=[];
  out=pick.masked.map(h=>({name:nameOf(h),why:window.wxPostes.visible?'Masqués par un filtre':'Sélection en partie masquée par un filtre'}));
  if(pick.count&&!pick.shown.length&&!pick.masked.length)out.push({name:postes(pick.count),why:'Sélection masquée par un filtre'});
  const why=window.wxEligibilite.reasons(pick.shown,{eligibility:pick.shown.map(h=>data.eligibility?.[rank.get(h)])});
  for(const h of pick.shown){
   const {main}=why.get(h),name=nameOf(h);
   if(main.blocks||!name)out.push({name:name||'Sans nom',why:main.blocks?main.title:'Identité incomplète'});
   else if(kept.length>=MAX)out.push({name,why:'Au-delà de dix postes'});
   else kept.push({name,row:null})
  }
  line.textContent='';panel.clear()
 }
 // Un autre geste ou un autre service rend les réponses affichées sans objet.
 function forget(){treated=[];line.textContent='';for(const k of kept)k.row=null;panel.clear()}
 // Une réponse par poste, retrouvée par son nom. Un poste absent de la réponse garde ce qu’il avait.
 function merge(rows){
  const found=new Map(list(rows).map(r=>[short(r.name),r]));
  for(const k of kept)k.row=found.get(short(k.name))||k.row;
  panel.clear()
 }
 function drop(test,why){out.push(...kept.filter(test).map(k=>({name:k.name,why})));kept=kept.filter(k=>!test(k));panel.clear()}
 function ask(action,targets,prompt,done){
  running=true;treated=[];
  const sent=send(action,{targets,...(action==='SeriesSessions'?{}:{service})},{direct:true,holds:panel.card,prompt,
   progress(data){line.textContent=[text(data.stats),text(data.status)].filter(Boolean).join(' · ');merge(data.rows)},
   reply(r){
    const data=r.data||{};running=false;line.textContent='';
    done?.(r,data);merge(r.ok?data.rows:[]);
    notice(text(r.ok?data.message:r.error)||'Opération interrompue.',!r.ok?'error':data.failed||data.skipped?'warn':'ok')
   }});
  if(sent===false)running=false
 }
 function read(){
  forget();
  const all=kept.map(k=>({name:k.name})),on=' sur '+postes(all.length)+'…';
  if(mode==='sessions')ask('SeriesSessions',all,'Lecture des sessions'+on);else ask('SeriesStates',all,'Lecture du service '+SERVICES[service]+on)
 }
 function restart(){
  const ready=kept.filter(k=>k.row?.ready),name='Relance du service '+SERVICES[service];
  ask('SeriesRestart',ready.map(k=>({name:k.name,seen:k.row.value})),name+' sur '+postes(ready.length)+'…',(r,data)=>{
   // Rien n’est parti : les états lus restent valables.
   if(r.effect==='none')return;
   const rows=r.ok?list(data.rows):ready.map(k=>({name:k.name,state:'failed',text:'Résultat inconnu. Relisez l’état du service.',effect:r.effect}));
   treated=rows.some(row=>row.state!=='done')?rows.filter(row=>row.state==='done').map(row=>short(row.name)):[];
   merge(rows);
   for(const row of rows)if(row.state!=='skipped'&&row.effect!=='none')window.dispatchEvent(new CustomEvent('wxWritten',{detail:{action:'SeriesRestart',name,target:row.name,ok:row.state==='done',effect:text(row.effect),said:text(row.text)}}))
  })
 }

 const act=(label,img,cls,run)=>{const b=button(label,img,cls,()=>{if(!locked())run()});b.type='button';return b};
 const set=(b,label,why='')=>{b.lastElementChild.textContent=label;b.disabled=!!why;b.title=why||label;b.dataset.why=why};
 const choice=(label,change)=>{const field=el('label','field'),s=el('select');s.onchange=()=>{change(s.value);forget()};field.append(el('span','',label),s);return s};
 const fill=(s,options,value)=>{s.replaceChildren(...options.map(([key,name])=>new Option(name,key)));s.value=value;s.parentElement.hidden=!options.length};
 const what=choice('Geste',v=>{mode=v}),which=choice('Service',v=>{service=v}),line=el('small');
 const look=act('Lire','scan','',read),go=P.write('Relancer','rotate',restart),rest=act('Garder les postes restants','list','outline',()=>{const over=treated;treated=[];drop(k=>over.includes(short(k.name)),'Déjà traités')});
 look.id='serieRead';go.id='serieRestart';line.setAttribute('role','status');

 const pair=(label,help,tone='')=>{const n=el('div');n.append(el('span','tag'+(tone?' '+tone:''),label||'Inconnu'));if(help)n.append(el('small','',help));return n};
 function answer({row:r}){
  if(!r)return 'Pas encore lu';
  if(r.state==='failed')return pair('Échec',r.text,'warn');
  if(r.state==='skipped')return pair('Non touché',r.text);
  if(mode==='service')return pair(r.text,r.why||r.at&&'Relu à '+new Date(r.at).toLocaleTimeString('fr-FR')+(r.ready&&r.value==='Stopped'?', à démarrer':''),r.value==='Running'&&!r.why?'ok':'');
  const n=el('div'),ul=el('ul'),rows=list(r.sessions);
  for(const s of rows){const li=el('li','',[s.user,s.place].filter(Boolean).join(' · ')+' ');if(r.detail)li.append(window.wxPoste.state(s));ul.append(li)}
  n.append(rows.length?ul:window.wxPoste.seated(r));if(r.warning)n.append(el('small','',r.warning));return n
 }
 function draw(_,body){
  const services=Object.entries(SERVICES).filter(([key])=>can(key==='waptservice'?'restartService':'serviceChange'));
  const modes=[...(services.length?[['service','Relancer un service']]:[]),...(can('sessions')?[['sessions','Lire les sessions']]:[])];
  if(!modes.some(([key])=>key===mode))mode=modes[0]?.[0]||'service';
  if(services.length&&!services.some(([key])=>key===service))service=services[0][0];
  fill(what,modes,mode);fill(which,mode==='service'?services:[],service);
  const ready=kept.filter(k=>k.row?.ready).length,seen=kept.every(k=>k.row&&(k.row.state==='failed'||Object.hasOwn(k.row,'ready')));
  const why=!modes.length?'Ces gestes sont coupés dans Réglages.':!kept.length?'Cochez d’abord des postes dans Postes.':revision!==window.wxSource.current()?.revision?'Le relevé a changé. Reprenez la sélection.':'';
  set(look,mode==='sessions'?'Lire les sessions':'Lire l’état du service',why);
  set(go,ready?'Relancer sur '+postes(ready)+'…':'Relancer le service…',why||(ready?'':seen?'Aucun service à relancer.':'Lisez d’abord l’état du service.'));
  go.hidden=mode!=='service';rest.hidden=!treated.length;
  const top=el('div','between');
  top.append(el('strong','',kept.length||out.length?F.plural(kept.length,'poste retenu','postes retenus')+(out.length?' · '+F.plural(out.length,'exclu'):''):why),act('Reprendre la sélection','rotate','outline',()=>take(true)));
  body.append(top);
  if(why&&kept.length)body.append(el('div','note warning',why));
  if(kept.length)body.append(P.list({caption:'Postes retenus',rows:kept,columns:[{title:'Poste',cell:k=>k.name},{title:mode==='sessions'?'Sessions':SERVICES[service],cell:answer},
   {title:'',act:true,cell:k=>{const b=act('Retirer','','link',()=>drop(x=>x===k,'Retirés à la main'));b.setAttribute('aria-label','Retirer '+k.name);return b}}]}));
  if(ready&&ready<kept.length)body.append(el('small','','Rien ne partira vers '+(kept.length-ready<2?'l’autre poste.':'les '+(kept.length-ready)+' autres postes.')));
  if(!out.length)return;
  const groups=new Map(),ul=el('ul','se-out');
  for(const o of out)groups.set(o.why,[...(groups.get(o.why)||[]),o.name]);
  for(const [reason,names] of groups){const li=el('li');li.append(el('strong','',reason+' · '+names.length),el('small','',names.slice(0,20).join(', ')+(names.length>20?' et '+postes(names.length-20)+' de plus':'')));ul.append(li)}
  body.append(el('h3','','Exclus'),ul)
 }

 // Le geste rejoint celui qui prépare déjà le bilan de la sélection, dans le même groupe.
 const near=window.wxGestes.all().find(g=>g.on==='host'&&g.id==='fleet')?.group;
 const panel=P.add({id:'serie',title:'Même geste sur dix postes',icon:'fleet',feature:'series',reads:false,menu:true,several:take,draw,
  controls:[what.parentElement,which.parentElement,look,go,rest,line],gesture:'Relancer un service ou lire les sessions…',...(near?{group:near}:{}),
  shown:host=>{const all=window.wxPostes?.selected()||[];return all.length>1&&all.includes(host)},
  help:'Les postes cochés dans Postes passent un par un. Une relance s’arrête au premier échec, sans toucher les suivants.'});
 const opener=act('Service ou sessions…','tools','outline',()=>P.open('serie'));
 opener.id='machineSeries';opener.title='Relancer un service ou lire les sessions sur dix postes au plus';
 $('machineWads')?.before(opener);
 const update=()=>{opener.hidden=!window.wxPostes?.checked()};
 for(const event of ['wxSelection','wxData','wxClear'])window.addEventListener(event,update);
 window.addEventListener('wxData',()=>{if(!running)panel.clear()});
 window.addEventListener('wxClear',()=>{running=false;taken='';kept=[];out=[];panel.clear()});
 window.addEventListener('wxFeaturesChanged',()=>panel.clear());
 update()
})();
