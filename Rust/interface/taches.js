;(()=>{
 'use strict';
 // L’icône de la barre des tâches suit les lectures longues, les envois et les
 // seuils. Elle ne reçoit qu’un état et un pourcentage : aucun nom de poste, de
 // compte ou de paquet ne quitte la page. La fenêtre Windows décide seule de
 // clignoter, et seulement si elle est réduite ou derrière une autre.
 const LONG=2000,NONE='{"state":"none"}';
 const jobs=new Map(),answers=new Map(),levels=new Map();
 let last=NONE,timer=0,due=0,automatic=false,native=false;
 const can=key=>window.wxFeatures?.can(key)!==false;
 const late=job=>performance.now()-job.start>=LONG;
 // Seule la fenêtre Windows annonce une icône. Sans elle, rien ne part.
 function post(message){if(native)try{bridge.postMessage({action:'Taskbar',...message})}catch{}}
 function show(){
  clearTimeout(timer);
  const seen=[...jobs.values()].filter(j=>!j.quiet),live=seen.filter(late);
  // L’envoi passe avant les lectures. Deux lectures n’ont pas d’avancement commun.
  const job=live.find(j=>j.kind==='send')||(live.length===1?live[0]:null);
  const next=!live.length||!can('taskProgress')?{state:'none'}:
   job?.total?{state:'progress',value:Math.floor(100*job.done/job.total),total:100}:{state:'indeterminate'};
  const key=JSON.stringify(next);
  if(key!==last){last=key;post(next)}
  const waits=seen.filter(j=>!late(j)).map(j=>j.start+LONG-performance.now());
  if(waits.length)timer=setTimeout(show,Math.max(20,Math.min(...waits)))
 }
 function track(key,kind,progress){
  if(!jobs.has(key))jobs.set(key,{kind,start:performance.now(),quiet:kind==='read'&&automatic,done:0,total:0});
  const {done,total}=progress||{};
  if(Number.isFinite(done)&&Number.isFinite(total)&&total>0)
   Object.assign(jobs.get(key),{done:Math.min(Math.max(done,0),total),total})
 }
 // `ok` vaut null quand personne n’attend plus : lecture arrêtée à la demande,
 // ou partie sans réponse avec sa session.
 function end(key,ok){
  const job=jobs.get(key);
  if(!job)return;
  jobs.delete(key);
  // Une actualisation automatique réussie ne dérange personne. Son échec, si :
  // les chiffres à l’écran ne suivent plus le parc.
  if(ok!==null&&(job.quiet?!ok:late(job))&&can(job.kind==='send'?'taskSends':'taskReads')){
   last=NONE;post({state:ok?'done':'error',event:job.kind})
  }
  show()
 }

 window.addEventListener('wxAutoRefresh',()=>{automatic=true;setTimeout(()=>{automatic=false},0)});
 // Les titres des rapports se lisent sans être demandés. Personne ne les attend.
 window.addEventListener('wxReads',e=>{
  const list=(Array.isArray(e.detail)?e.detail:[]).filter(r=>r.op!=='reports'),here=new Set(list.map(r=>'r'+r.rid));
  for(const r of list){track('r'+r.rid,'read',r.progress);jobs.get('r'+r.rid).stopped=!!r.stopping}
  // Une lecture disparaît de la liste avant que sa réponse n’arrive ici.
  for(const [key,job] of jobs)if(key[0]==='r'&&!here.has(key))
   setTimeout(()=>{end(key,job.stopped?null:answers.get(key)??null);answers.delete(key)},0);
  show()
 });
 // Quand les lectures passent en tâche de fond, wxReads les suit. Reste ici la
 // connexion, qui lit le parc d’un seul trait.
 window.addEventListener('wxQuery',({detail:q})=>{
  const key='q'+q.id;
  if(q.status!=='running')end(key,q.status==='cancel'?null:q.status==='ok');
  else if(q.op!=='reports'&&!(window.wxReads&&window.wxSource.current())){track(key,'read');show()}
 });
 // Vagues, campagnes et envois directs avancent par le même message.
 window.addEventListener('wxAdminProgress',({detail})=>{track('s','send',detail);show()});
 bridge?.addEventListener('message',({data:r})=>{
  if(!r||['Progress','Confirmation','Stop'].includes(r.action))return;
  const d=r.data||{},ok=!!r.ok&&!d.error;
  if(r.action==='Init')native=d.taskbar===true;
  if(r.action==='Admin')end('s',ok&&!(d.failed||d.unknown||d.skipped||d.confirmed===false));
  else if(jobs.has('r'+r.rid))answers.set('r'+r.rid,ok);
  if(r.action==='RefreshAdMetrics')later()
 });

 // Le premier relevé sert de référence. Ensuite, seul le passage au-dessus du
 // seuil compte. Une mesure absente garde le dernier état connu.
 function later(){if(!due)due=setTimeout(compare,0)}
 function compare(){
  due=0;
  let crossed=0;
  for(const [key,reached] of window.wxSupervision?.alerts?.()||[]){
   if(reached&&levels.get(key)===false)crossed++;
   levels.set(key,reached)
  }
  if(!crossed||!can('Supervision')||!can('taskThresholds'))return;
  const text=crossed===1?'Un seuil vient d’être atteint dans Supervision.':crossed+' seuils viennent d’être atteints dans Supervision.';
  if(window.wxBar?.message)window.wxBar.message(text,'warn',{label:'Ouvrir',run:()=>window.show('Supervision')});
  else notice(text,'warn');
  post({state:'done',event:'threshold'})
 }
 for(const name of ['wxData','wxReport','wxAdSupervision'])window.addEventListener(name,later);
 for(const name of ['wxClear','wxLogout'])window.addEventListener(name,()=>levels.clear());
 window.addEventListener('wxFeaturesChanged',show)
})();
