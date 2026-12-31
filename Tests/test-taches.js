'use strict';
// Messages destinés à l’icône de la barre des tâches. Parc fictif, aucun réseau.
// Le clignotement lui-même et son regroupement sont décidés par la fenêtre
// Windows : leurs règles sont essayées dans Rust/src/taskbar.rs.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict'),{chromium}=require('playwright');
function bridge(){
 const handlers=[],server='https://wapt.example.invalid',real=performance.now.bind(performance),every=window.setInterval;
 let ahead=0,revision=0;
 // L’heure avance à la demande : une lecture de neuf secondes ne dure rien ici.
 performance.now=()=>real()+ahead;window.wait=ms=>{ahead+=ms};
 window.ticks=[];window.setInterval=(run,ms,...rest)=>ms>=300000?ticks.push(run):every(run,ms,...rest);
 Object.assign(window,{bar:[],down:3,limit:3,held:null,hold:false,unexpected:''});
 window.remit=data=>handlers.forEach(fn=>fn({data:structuredClone(data)}));
 const sample=()=>({server,user:'demo',revision:++revision,stamp:'01/06/2026 10:30',
  hosts:Array.from({length:12},(_,i)=>({name:'POSTE-'+i,fqdn:'poste-'+i+'.example.invalid',uuid:'00000000-0000-0000-0000-0000000000'+(10+i),
   site:i<6?'Nord':'Sud',reachable:down===null?'':i>=down,status:'OK',version:'2.6.2',contact:new Date().toISOString()})),
  supervision:{active:'b1',boards:['b1','b2'].map((id,i)=>({id,title:'Tableau '+i,slides:[],widgets:[{id:'w1',metric:'offline',
   title:'Hors ligne',section:'Suivi',type:'number',size:'compact',filter:'all',limit:6,threshold:i?limit:null}]}))}});
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')handlers.push(fn)},
  postMessage(v){
   const {action,op}=v;
   if(action==='Taskbar'){bar.push(structuredClone(v));if(window.refuse)throw Error('Icône absente');return}
   window.asked=v.rid;
   // Rust recopie le numéro de la demande. Sans lui, l’issue d’une lecture de fond se perd.
   const reply=(data={},ok=true,error='')=>remit({action,rid:v.rid,data,ok,error});
   const answer=data=>setTimeout(()=>reply(data),5);
   if(action==='Init')return answer({api:true,taskbar:!window.plain,page:'Postes',accounts:[],active:'',style:{theme:'light'},connection:{server,windowsUser:'demo'}});
   if(action==='SaveStyle')return answer({style:v.style});
   if(action==='Studio')return answer({html:'<section class="card"><h2>Essai</h2></section>',revision:v.revision});
   if(action==='Stop')return setTimeout(()=>{reply({message:'Arrêt demandé…'});held({},false,'Lecture arrêtée.')},5);
   if(action==='Api'&&op==='probe')return answer({server,windowsUser:'demo'});
   if(['Api','Admin'].includes(action)){
    const good=data=>reply(data??(['connect','hosts'].includes(op)?sample():{}));
    if(!hold)return setTimeout(good,5);
    window.held=(data,ok=true,error='')=>{window.held=null;ok?good(data):reply(data,false,error)};return
   }
   window.unexpected=action
  }
 }
}
(async()=>{
 const html=fs.readFileSync(path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true}),errors=[],sent=[];
 try{
  const page=await browser.newPage({viewport:{width:1366,height:900},locale:'fr-FR'});
  page.setDefaultTimeout(20000);page.on('pageerror',e=>errors.push(e.message));
  await page.route('**/*',r=>{errors.push(r.request().url());return r.abort()});
  await page.setContent(html.replace('<script>',()=>'<script>('+bridge.toString()+')()</script><script>'));
  const run=(fn,arg)=>page.evaluate(fn,arg),free=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy()&&!held);
  // Laisse passer les tours de boucle différés, puis rend et vide les messages.
  const bar=async()=>{
   const list=await run(()=>new Promise(done=>setTimeout(()=>setTimeout(()=>done(bar.splice(0)),20),20)));
   sent.push(...list);return list.map(({action,...m})=>{assert.equal(action,'Taskbar');return m})
  };
  const status=()=>page.locator('#status').textContent();
  const wait=ms=>run(ms=>window.wait(ms),ms);
  const begin=start=>run(start).then(()=>page.waitForFunction(()=>held));
  const read=()=>run(()=>{window.hold=true;wxSource.hosts(()=>{},true)});
  const finish=(...args)=>run(args=>{window.hold=false;held(...args)},args);
  // Une lecture courte met à jour le parc et passe inaperçue.
  const refresh=async more=>{await run(more=>{Object.assign(window,more);hold=false;wxSource.hosts(()=>{},true)},more||{});await free();return bar()};
  const off=async(...keys)=>{await run(keys=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:keys}})),keys);await bar()};
  const busy={state:'indeterminate'},none={state:'none'},part=value=>({state:'progress',value,total:100});
  const done=event=>({state:'done',event}),error=event=>({state:'error',event});
  await page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());

  // Connexion lente. L’icône s’anime au bout de deux secondes réelles, pas avant.
  await run(()=>{window.hold=true;wxSource.hosts(()=>{},true)});await page.click('#apiSubmit');
  await page.waitForFunction(()=>held);
  assert.deepEqual(await bar(),[]);
  await page.waitForFunction(()=>bar.length);
  assert.deepEqual(await bar(),[busy]);
  await finish();await free();
  assert.deepEqual(await bar(),[done('read')]);
  assert.deepEqual(await refresh(),[],'Une lecture courte ne touche pas l’icône');

  // Échec, puis arrêt demandé par l’utilisateur : seul l’échec se signale.
  await begin(()=>{hold=true;wxSource.catalog(()=>{})});await wait(2500);await finish({error:'Délai dépassé.'},true);await free();
  // L’icône a pu s’animer juste avant, selon l’ordre des tâches de la page.
  assert.deepEqual((await bar()).filter(m=>m.event),[error('read')]);
  await begin(()=>{hold=true;wxSource.catalog(()=>{})});
  await run(()=>{window.wait(2500);remit({action:'Progress',data:{status:'Lecture de POSTE-1',canStop:true}});window.dispatchEvent(new Event('wxFeaturesChanged'))});
  assert.deepEqual(await bar(),[busy]);
  await page.click('#wxBar .bar-stop');await free();await run(()=>{hold=false});
  assert.deepEqual(await bar(),[none]);
  assert(await run(()=>!!wxSource.current()),'Arrêter une lecture ne ferme pas la session');

  // Lectures de fond : l’événement partagé porte la liste, la réponse le résultat.
  const reads=list=>run(list=>window.dispatchEvent(new CustomEvent('wxReads',{detail:list})),list);
  const entry=(rid,progress=null,op='browse')=>({rid,action:'Studio',op,lane:'annuaire',page:'Annuaire',label:'POSTE-'+rid,since:0,progress,canStop:true});
  // La page retire la lecture de la liste en recevant sa réponse : même tour de boucle.
  const reply=(list,rid,ok)=>run(({list,...r})=>{
   window.dispatchEvent(new CustomEvent('wxReads',{detail:list}));remit({action:'Studio',data:{},...r})
  },{list,rid,ok,error:ok?'':'POSTE-1 injoignable'});
  await reads([entry(1)]);assert.deepEqual(await bar(),[]);
  await wait(2500);
  await reads([entry(1,{done:5,total:20})]);assert.deepEqual(await bar(),[part(25)]);
  await reads([entry(1,{done:5,total:20})]);assert.deepEqual(await bar(),[],'Le même état ne part pas deux fois');
  await reads([entry(1,{done:99,total:20})]);assert.deepEqual(await bar(),[part(100)]);
  await reads([entry(1,{done:9,total:20}),entry(2)]);await wait(2500);
  await reads([entry(1,{done:9,total:20}),entry(2)]);assert.deepEqual(await bar(),[part(45),busy]);
  await reply([entry(2)],1,false);
  assert.deepEqual(await bar(),[error('read'),busy],'La lecture restante reprend l’icône');
  await reply([],2,true);assert.deepEqual(await bar(),[done('read')]);
  await reads([entry(3)]);await reply([],3,false);assert.deepEqual(await bar(),[],'Échec immédiat, sous les yeux de l’utilisateur');
  // Arrêtée à la demande, ou partie sans réponse avec sa session : ni échec ni fin à annoncer.
  await reads([entry(6)]);await wait(2500);await reads([{...entry(6),canStop:false,stopping:true}]);
  await reply([],6,false);assert.deepEqual(await bar(),[busy,none]);
  await reads([entry(7)]);await wait(2500);await reads([entry(7)]);await reads([]);assert.deepEqual(await bar(),[busy,none]);
  await reads([entry(4,null,'reports')]);await wait(2500);await reads([entry(4,null,'reports')]);await reply([],4,true);
  assert.deepEqual(await bar(),[],'Lecture de service, jamais annoncée');

  // Envois. L’avancement part en pourcentage, sans le texte du suivi.
  const step=(done,total=24)=>run(p=>remit({action:'Progress',rid:asked,data:{status:'Vérification de POSTE-'+p.done,stats:'demo',canStop:true,...p}}),{done,total});
  const send=()=>begin(()=>{hold=true;wxAdmin.call('DeployConfirm',{token:'essai',answer:'essai'},()=>{},()=>{})});
  await send();await step(0);await step(1);assert.deepEqual(await bar(),[]);
  await wait(2500);await step(6);await step(6);await step(24);
  assert.deepEqual(await bar(),[part(25),part(100)]);
  await finish({sent:24,failed:0,unknown:0,skipped:0,message:'Terminé.'});await free();
  assert.deepEqual(await bar(),[done('send')]);
  for(const doubt of [{failed:1},{unknown:1},{skipped:1},{confirmed:false}]){
   await send();await step(0);await wait(2500);await finish({sent:3,...doubt});await free();
   assert.deepEqual(await bar(),[error('send')],JSON.stringify(doubt))
  }
  await send();await step(0);await wait(2500);await finish({},false,'POSTE-3 injoignable.');await free();
  assert.deepEqual(await bar(),[error('send')]);
  // Une lecture de fond n’efface pas l’avancement de l’envoi, même en finissant.
  await send();await step(6);await wait(2500);await step(6);assert.deepEqual(await bar(),[part(25)]);
  await reads([entry(5)]);await wait(2500);await reads([entry(5)]);assert.deepEqual(await bar(),[]);
  await reply([],5,true);assert.deepEqual(await bar(),[done('read'),part(25)]);
  await finish({sent:24});await free();assert.deepEqual(await bar(),[done('send')]);

  // Seuil : 3 postes hors ligne sur le tableau qui n’est pas affiché.
  const reached='Un seuil vient d’être atteint dans Supervision.',threshold=[done('threshold')];
  assert.deepEqual(await refresh({down:2}),[]);
  assert.deepEqual(await refresh({down:4}),threshold);
  assert.equal(await status(),reached);assert.equal(await page.locator('#footer').getAttribute('data-kind'),'warn');
  assert.deepEqual(await refresh({down:5}),[],'Toujours au-dessus : déjà signalé');
  assert.deepEqual(await refresh({down:1}),[]);
  // Un filtre d’écran ne cache pas un seuil. Un seuil modifié repart d’une référence.
  await run(()=>wxDashboard.run({site:'Sud',days:30}));
  assert.equal(await run(()=>wxDashboard.scope().rows.length),6);
  assert.deepEqual(await refresh({down:4}),threshold);
  await run(()=>wxDashboard.reset());
  assert.deepEqual(await refresh({down:2}),[]);assert.deepEqual(await refresh({limit:2}),[]);
  // Une mesure absente ne vaut ni zéro ni retour sous le seuil.
  assert.deepEqual(await refresh({down:1}),[]);assert.deepEqual(await refresh({down:null}),[]);
  assert.deepEqual(await refresh({down:4}),threshold);
  assert.deepEqual(await refresh({down:null}),[]);assert.deepEqual(await refresh({down:4}),[]);
  // Une nouvelle session n’hérite pas des seuils de la précédente.
  await refresh({down:1});await run(()=>window.dispatchEvent(new Event('wxLogout')));
  assert.deepEqual(await refresh({down:4}),[]);
  // Avec la barre d’état partagée, le détail attend dans la cloche.
  await run(()=>{window.said=[];window.wxBar={message:(text,kind,action)=>said.push({text,kind,action})}});
  await refresh({down:1});assert.deepEqual(await refresh({down:6}),threshold);
  assert.deepEqual(await run(()=>said.map(s=>[s.text,s.kind,s.action.label])),[[reached,'warn','Ouvrir']]);
  await run(()=>said[0].action.run());assert(await page.locator('#Supervision').isVisible());
  await run(()=>{delete window.wxBar});

  // Actualisation automatique : réussie, elle se tait. Ratée, elle se voit même vite.
  await run(()=>{const n=document.querySelector('#autoRefresh');n.value='5';n.dispatchEvent(new Event('change'))});
  const auto=()=>begin(()=>{hold=true;ticks.at(-1)()});
  await auto();await wait(9000);await run(()=>window.dispatchEvent(new Event('wxFeaturesChanged')));await finish();await free();
  assert.deepEqual(await bar(),[]);
  await auto();await finish({},false,'Serveur injoignable.');await free();
  assert.deepEqual(await bar(),[error('read')]);

  // Chaque interrupteur ne retire que sa part.
  const long=async()=>{await begin(()=>{hold=true;wxSource.catalog(()=>{})});await wait(2500);
   await run(()=>window.dispatchEvent(new Event('wxFeaturesChanged')));await finish();await free();return bar()};
  const batch=async()=>{await send();await step(0);await wait(2500);await step(12);await finish({sent:24});await free();return bar()};
  const flip=async()=>{await refresh({down:1});return refresh({down:6})};
  await off('taskProgress');
  assert.deepEqual([await long(),await batch(),await flip()],[[done('read')],[done('send')],threshold]);
  await off('taskReads');
  assert.deepEqual([await long(),await batch(),await flip()],[[busy,none],[part(50),done('send')],threshold]);
  await off('taskSends');
  assert.deepEqual([await long(),await batch(),await flip()],[[busy,done('read')],[part(50),none],threshold]);
  for(const key of ['taskThresholds','Supervision']){
   await off(key);
   assert.deepEqual([await long(),await flip()],[[busy,done('read')],[]],key);assert.notEqual(await status(),reached)
  }
  await off();await run(()=>show('Reglages'));await page.click('#wxFeatures summary');
  for(const [key,label] of [['taskProgress','Avancement sur l’icône Windows'],['taskReads','Icône qui clignote après une lecture longue'],
   ['taskSends','Icône qui clignote après un envoi'],['taskThresholds','Icône qui clignote quand un seuil est atteint']]){
   const row=page.locator('#wxFeatures label',{has:page.locator('[data-feature='+key+']')});
   assert.equal(await row.innerText(),label);assert(await row.locator('input').isChecked())
  }

  // Une fenêtre qui refuse le message ne gêne pas la page.
  await run(()=>{window.refuse=true});
  assert.deepEqual(await long(),[busy,done('read')]);assert.match(await status(),/^Lecture terminée/);

  // Un moteur qui n’annonce pas d’icône ne reçoit rien, même pour une lecture longue.
  const plain=await browser.newPage();plain.on('pageerror',e=>errors.push(e.message));
  await plain.route('**/*',r=>{errors.push(r.request().url());return r.abort()});
  await plain.setContent(html.replace('<script>',()=>'<script>window.plain=true;('+bridge.toString()+')()</script><script>'));
  await plain.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  await plain.evaluate(()=>{window.hold=true;wxSource.hosts(()=>{},true)});await plain.click('#apiSubmit');
  await plain.waitForFunction(()=>held);
  await plain.evaluate(()=>{window.wait(2500);window.dispatchEvent(new Event('wxFeaturesChanged'));window.hold=false;held()});
  await plain.waitForFunction(()=>!window.wxBusy());
  assert.deepEqual(await plain.evaluate(()=>new Promise(done=>setTimeout(()=>done(bar),40))),[]);

  // Rien d’autre qu’un état et deux nombres n’est jamais sorti.
  assert(sent.length>40);
  for(const {action,state,value,total,event,...rest} of sent){
   assert.deepEqual(rest,{});assert(['none','progress','indeterminate','done','error'].includes(state));
   assert.equal(state==='progress',total===100);assert(value===undefined||Number.isInteger(value)&&value>=0&&value<=100);
   assert([undefined,'read','send','threshold'].includes(event))
  }
  assert.doesNotMatch(JSON.stringify(sent),/poste|demo|example/i);
  assert.equal(await run(()=>unexpected),'');assert.deepEqual(errors,[]);
  console.log('Barre des tâches OK : lectures, envois, seuils, interrupteurs, '+sent.length+' messages sans aucun nom.')
 }finally{await browser.close()}
})().catch(e=>{console.error(e.message.slice(0,700),e.stack.slice(-400));process.exitCode=1});
