'use strict';
// Faux natif commun aux suites des lectures et de la barre d’état. Il numérote ses
// réponses comme le moteur réel et garde chaque lecture jusqu’à ce que la suite réponde.
// Le parc, l’annuaire et les réponses sont fictifs. Aucun accès réseau.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');

function bridge(options){
 const listeners=[],two=n=>String(n).padStart(2,'0');
 const server='https://wapt.exemple.invalid',user='technicien';
 // Date écrite comme par Rust, décalée dans le passé.
 const stamp=(ago=0)=>{
  const d=new Date(Date.now()-ago);
  return two(d.getDate())+'/'+two(d.getMonth()+1)+'/'+d.getFullYear()+' '+two(d.getHours())+':'+two(d.getMinutes())+':'+two(d.getSeconds())
 };
 const hosts=n=>Array.from({length:n},(_,i)=>{
  const name='PC-LAB-'+String(i+1).padStart(4,'0'),date=new Date().toISOString();
  return {name,fqdn:name.toLowerCase()+'.wxdemo.local',uuid:'00000000-0000-4000-8000-'+String(i+1).padStart(12,'0'),
   site:['Centre','Est','Nord'][i%3],user:'LABO\\demo'+(i+1),ip:'192.0.2.'+(i%250+1),status:i%9?'OK':'TO-UPGRADE',version:'2.6.1',reachable:'OK',
   audit:'OK',model:'Portable',os:'Windows 11',ou:'OU=Est,DC=wxdemo,DC=local',relationUsers:[],inventory:date,contact:date}
 });
 const natif=window.natif={calls:[],waiting:[],revision:1,count:options.count||options.hosts?.length||40,ago:0,stamp,
  // `codes` : aptitude donnée par Rust, par rang de fiche. Les autres sont joignables et uniques.
  park:()=>({server,user,stamp:stamp(natif.ago),revision:natif.revision,serverVersion:options.serverVersion??'2.6.1',hosts:options.hosts?structuredClone(options.hosts).slice(0,natif.count):hosts(natif.count),
   ...(options.codes?{eligibility:Array.from({length:natif.count},(_,i)=>options.codes[i]||'ready')}:{})}),
  emit:data=>listeners.forEach(fn=>fn({data})),
  // Un ancien natif répond sans numéro.
  reply:(q,data={},extra={})=>natif.emit({action:q.action,ok:true,data,...(options.rid===false?{}:{rid:q.rid}),...extra}),
  named:(q,name)=>[q.op,q.form?.op,q.action].includes(name),
  // Vues de Postes, tenues comme par Rust : on demande un changement, la réponse rend toute la liste.
  hostViews:options.init?.hostViews||{list:[],last:''},
  views(q){
   const kept=natif.hostViews,{over,remove,last}=q.postes,same=(a,b)=>a.toLowerCase()===b.toLowerCase(),is=(a,b)=>a.name===b.name&&a.query===b.query;
   // Une reprise au lancement n’a lieu qu’une fois, même si la vue est supprimée ensuite.
   const put=q.postes.adopt?.filter(v=>!kept.taken?.some(x=>is(x,v)))||q.postes.put||[];
   if(q.postes.adopt)kept.taken=[...kept.taken||[],...put];
   for(const v of put){
    const i=kept.list.findIndex(x=>same(x.name,v.name));
    if(i<0)kept.list.push(v);else if(over)kept.list[i]=v;
    else if(kept.list[i].query!==v.query)return natif.reply(q,null,{ok:false,error:'Une vue de Postes s’appelle déjà « '+v.name+' ».'})
   }
   if(remove!==undefined){kept.list=kept.list.filter(x=>!same(x.name,remove));if(kept.last==='perso:'+remove)kept.last=''}
   if(last!==undefined)kept.last=last;
   natif.reply(q,{hostViews:structuredClone(kept),...(put.length?{message:'Vue « '+put[0].name+' » enregistrée dans votre profil Windows.'}:remove!==undefined?{message:'Vue « '+remove+' » supprimée.'}:{})})
  },
  take(name){
   const i=natif.waiting.findIndex(q=>natif.named(q,name));
   if(i<0)throw new Error('Aucune demande en attente · '+name);
   return natif.waiting.splice(i,1)[0]
  }
 };
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')listeners.push(fn)},
  postMessage(message){
   if(options.init?.windowLayout&&typeof message==='string'&&message.startsWith('Disposition:')){
    (natif.dispositions??=[]).push(message.slice(12));
    if(message==='Disposition:pret')queueMicrotask(()=>window.wxDisposition(options.disposition||{active:true,bureau:null,onglets:[]}));
    if(message.startsWith('Disposition:manuel:'))queueMicrotask(()=>window.wxDisposition({sauve:true}));
    if(message==='Disposition:oublier')queueMicrotask(()=>window.wxDisposition({oublie:true}));
    return
   }
   if(typeof message==='string'&&message.startsWith('WAPTEXT_')){
    (natif.activations??=[]).push(message);
    wxDocuments.get(message.slice(8))?.defaultView?.focus();return
   }
   const q=structuredClone(message),later=data=>setTimeout(()=>natif.reply(q,data),4);
   natif.calls.push(q);
   if(q.action==='Init')return later({api:true,page:options.page||'Parc',views:options.views||[],pins:options.pins||[],accounts:options.accounts||[],active:'',local:'POSTE-ADMIN',target:options.target||'',
    style:options.style||{},resume:options.resume,reportDirectory:false,...(options.profile?{connection:{server,certificate:''}}:{}),...options.init});
   // Le masquage est immédiat, hors de la file des demandes numérotées.
   if(q.action==='Mask')return setTimeout(()=>natif.emit({action:'Mask',ok:true,data:{refresh:[]}}),4);
   if(q.action==='SaveStyle')return setTimeout(()=>natif.emit({action:'SaveStyle',ok:true,data:{style:q.style}}),4);
   if(q.action==='LastView')return setTimeout(()=>natif.emit({action:'LastView',ok:true,data:{}}),4);
   if(q.action==='Api'&&q.op==='probe')return later({server,savedUser:options.connect===false?'':user});
   // Une suite peut répondre elle-même à une connexion, par exemple pour un serveur muet.
   if(q.action==='Api'&&q.op==='connect'&&!natif.manual)return later(natif.park());
   if(q.action==='SavePins')return later({pins:q.pins});
   if(q.action==='SaveViews'&&q.postes&&!natif.holdViews)return setTimeout(()=>natif.views(q),4);
   if(['Copy','ApiLogout','ResetLaps'].includes(q.action))return later({});
   if(!['Stop','Decision','Zoom'].includes(q.action))natif.waiting.push(q)
  }
 }
}

const packed=path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html');
exports.start=async(browser,options={})=>{
 const context=await browser.newContext({viewport:options.viewport||{width:1366,height:900},deviceScaleFactor:options.scale||1,locale:'fr-FR',colorScheme:options.theme||'light'});
 const page=await context.newPage(),faults=[],url='https://waptext.invalid/index.html';
 page.setDefaultTimeout(5000);page.setDefaultNavigationTimeout(30000);
 page.on('pageerror',e=>faults.push(e.message));
 await page.addInitScript(bridge,options);
 await page.route('**/*',r=>r.request().url()===url?r.fulfill({contentType:'text/html; charset=utf-8',body:fs.readFileSync(packed,'utf8').replace(...options.markup||['',''])}):r.abort());
 if(options.clock)await page.clock.install({time:new Date('2026-10-12T08:00:00')});
 await page.goto(url);
 if(options.clock)await page.clock.runFor(300);
 await page.waitForFunction(connect=>connect?wxSource.current()&&!locked():natif.calls.length&&!locked(),options.connect!==false);
 const t={page,faults,
  click:q=>page.locator(q).click(),
  text:async q=>(await page.locator(q).innerText()).replace(/\s+/g,' ').trim(),
  status:()=>t.text('#status'),
  kind:()=>page.getAttribute('#footer','data-kind'),
  on:()=>page.evaluate(()=>document.body.dataset.page),
  reads:()=>page.evaluate(()=>wxReads.list()),
  calls:name=>page.evaluate(name=>natif.calls.filter(q=>natif.named(q,name)),name),
  // Attend la demande, y répond et laisse la page finir son rendu.
  async waiting(name){await page.waitForFunction(name=>natif.waiting.some(q=>natif.named(q,name)),name)},
  async answer(name,data={},extra={}){
   await t.waiting(name);
   const rid=await page.evaluate(([name,data,extra])=>{const q=natif.take(name);natif.reply(q,data,extra);return q.rid},[name,data,extra]);
   await page.evaluate(()=>new Promise(done=>setTimeout(done)));return rid
  },
  // Le relevé complet que rend « apply », après un relevé préparé.
  async apply(count){
   await t.waiting('apply');
   await page.evaluate(count=>{const q=natif.take('apply');natif.revision++;if(count)natif.count=count;natif.reply(q,natif.park())},count);
   await page.waitForFunction(count=>!count||wxSource.current().hosts.length===count,count)
  },
  // La question de Rust sur la dernière demande de ce nom. Rend cette demande.
  async asked(name,data={}){
   const q=(await t.calls(name)).at(-1);
   await page.evaluate(([q,data])=>natif.emit({action:'Confirmation',ok:true,rid:q.rid,data:{operation:q.action,token:'jeton',question:'Agir sur '+q.target+' ?',
    label:'Confirmer ce geste',effects:['Effet annoncé.'],untouched:['Rien d’autre.'],...data}}),[q,data]);
   await page.locator('#confirmDialog[open]').waitFor();return q
  },
  // Réponse de l’opérateur. La décision part à la fermeture de la fenêtre, un instant plus tard.
  async decide(approve=true,typed=''){
   const sent=(await t.calls('Decision')).length;
   if(approve){await page.check('#confirmReviewed');if(typed)await page.fill('#confirmGroupInput',typed)}
   await t.click(approve?'#approve':'#cancelConfirm');
   await page.waitForFunction(n=>natif.calls.filter(q=>q.action==='Decision').length===n,sent+1);
   return (await t.calls('Decision')).at(-1)
  },
  progress:(name,data)=>page.evaluate(([name,data])=>{
   const q=natif.waiting.find(q=>natif.named(q,name));natif.emit({action:'Progress',ok:true,data,rid:q.rid})
  },[name,data]),
  async shot(name){if(process.env.WX_SCREENS)await page.screenshot({path:path.join(process.env.WX_SCREENS,name+'.png'),animations:'disabled'})},
  async end(){
   // Chaque demande porte un entier positif unique. Rust s’en sert pour répondre et arrêter.
   // L’icône de la barre des tâches et la taille du texte n’attendent aucune réponse.
   const calls=await page.evaluate(()=>natif.calls);
   for(const q of calls)if(q.action==='Mask')assert.deepEqual(q,{action:'Mask'},'Masquage sans cible ni contenu');
   const numbered=calls.filter(q=>!['SaveStyle','LastView','Decision','Stop','Taskbar','Zoom','Mask'].includes(q.action));
   assert(numbered.every(q=>Number.isInteger(q.rid)&&q.rid>0),'Demande sans numéro');
   assert.equal(new Set(numbered.map(q=>q.rid)).size,numbered.length,'Numéro réutilisé');
   assert.deepEqual(faults,[]);await context.close()
  }
 };
 return t
};
