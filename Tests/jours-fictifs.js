'use strict';
// Parc fictif de 2 844 postes sur 26 sites, relevés successifs et faux résumés. Le faux livre suit les règles
// de Rust/src/resumes.rs : un point par jour, une note par point, deux repères figés.
const path=require('node:path');
const {start}=require('./natif-lectures.js');
const SITES=Array.from({length:26},(_,i)=>'S'+String(i+1).padStart(2,'0')),COUNT=2844;
const date=ago=>new Date(Date.now()-ago*864e5).toISOString();
// Le premier site a 24 postes, les autres se partagent le reste. Un poste sur neuf attend une mise à jour.
const host=i=>{
 const name='PC-LAB-'+String(i+1).padStart(4,'0'),site=i<24?SITES[0]:SITES[1+(i-24)%25];
 return {name,fqdn:name.toLowerCase()+'.wxdemo.local',uuid:'00000000-0000-4000-8000-'+String(i+1).padStart(12,'0'),site,siteName:'Site '+site.slice(1),serviceCode:'SV'+i%4,user:'LABO\\demo'+i,ip:'192.0.2.'+(i%250+1),
  status:i%9?'OK':'TO-UPGRADE',version:'2.6.1',reachable:i%6?'OK':'KO',audit:i%40?'OK':'ERROR',model:'Portable',os:'Windows 11',ou:'OU=Est,DC=wxdemo,DC=local',relationUsers:[],inventory:date(0),contact:date(i%50?0:45)}
};
const park=(change=()=>null,count=COUNT)=>Array.from({length:count},(_,i)=>{const h=host(i),more=change(i,h);return more===false?null:{...h,...more}}).filter(Boolean);
const errors=(...ranks)=>i=>ranks.includes(i)?{status:'ERROR'}:null;
const upTo=n=>i=>i<n?{status:'ERROR'}:null;

async function desk(browser,options={}){
 const t=await start(browser,{hosts:options.hosts||park(),count:(options.hosts||park()).length,...options,init:{taskbar:true,summaryDays:null,...options.init}}),{page}=t;
 await page.evaluate(([book,kept])=>{
  natif.book=book;natif.kept=kept;natif.saves=[];
  natif.turn=setInterval(()=>{
   for(const name of ['Summaries','KeptFleet','SaveSupervision']){
    const i=natif.waiting.findIndex(q=>q.action===name);if(i<0||natif.hold===name)continue;
    const q=natif.waiting.splice(i,1)[0],b=natif.book;
    if(name==='KeptFleet'){natif.reply(q,natif.kept);continue}
    if(name==='SaveSupervision'){natif.saves.push(q.supervision);natif.reply(q,{supervision:q.supervision});continue}
    const day=s=>s.slice(0,10),copy=stamp=>structuredClone(b.points.find(p=>p.stamp===stamp)||null);let previous=null;
    if(natif.refuse){natif.reply(q,null,{ok:false,error:natif.refuse});continue}
    if(q.op==='days'){b.days=q.days;if(!q.days)b.points=[],b.a=b.b=null}
    if(q.op==='keep'){
     const stamp=wxSource.current().stamp;previous=structuredClone(b.points.filter(p=>p.stamp!==stamp).at(-1)||null);
     const old=b.points.find(p=>day(p.stamp)===day(stamp));b.points=[...b.points.filter(p=>day(p.stamp)!==day(stamp)),{...q.point,stamp,...(old?.note?{note:old.note}:{})}]
    }
    if(q.op==='mark')b[q.slot]=q.stamp?copy(q.stamp):null;
    if(q.op==='note'){const p=b.points.find(p=>p.stamp===q.stamp);if(q.text)p.note=q.text;else delete p.note}
    natif.reply(q,structuredClone({...b,previous}))
   }
  },5)
 },[options.book||{days:options.init?.summaryDays??null,choices:[0,30,90,365],points:[],a:null,b:null},options.kept||{hosts:null,days:null}]);
 // Un nouveau relevé complet. `stamp` suit l’écriture de Rust.
 t.load=async(hosts,stamp)=>{
  await page.evaluate(([hosts,stamp])=>{const base=natif.base||=natif.park;natif.park=()=>({...base(),hosts,...(stamp?{stamp}:{}),...natif.more})},[hosts,stamp]);
  await page.evaluate(()=>wxSource.hosts(()=>{},true));
  await t.answer('hosts',{ready:true,count:hosts.length,stamp:stamp||'31/12/2026 10:00:00'});
  await page.waitForFunction(()=>natif.waiting.some(q=>q.op==='apply')||wxSource.staged());
  await page.evaluate(()=>{if(wxSource.staged()&&!natif.waiting.some(q=>q.op==='apply'))wxSource.reveal()});
  await t.apply(hosts.length);await t.settle()
 };
 t.settle=()=>page.evaluate(async()=>{for(let i=0;i<14;i++)await new Promise(r=>setTimeout(r,8))});
 t.vue=async id=>{await page.locator('#Supervision .sv-vues [data-vue="'+id+'"]').click();await t.settle()};
 t.table=async label=>page.locator('table[aria-label="'+label+'"], [aria-label="'+label+'"] table').first().evaluate(n=>[...n.querySelectorAll('tbody tr:not(.tw-space)')].map(r=>[...r.cells].map(c=>c.innerText.replace(/\s+/g,' ').trim())));
 t.has=q=>page.locator(q).count();
 t.setDoc=async boards=>{await page.evaluate(boards=>{natif.more={...natif.more,supervision:{active:boards[0].id,boards}}},boards)};
 await page.evaluate(()=>show('Supervision'));await t.settle();return t
}
const widget=(id,metric,over={})=>({id,title:id,section:'',metric,filter:'all',type:'number',size:'compact',limit:8,threshold:null,...over});
// Le même calcul que la page, sur des fiches réduites aux champs mesurés.
const {daily}=(()=>{const held=global.window;global.window={};require(path.resolve(__dirname,'../Rust/interface/resume.js'));const got=global.window.wxResume;if(held)global.window=held;else delete global.window;return got})();
const summary=(hosts,at)=>{
 const {keys,counts,sites,omitted}=daily(hosts.map(h=>({h,site:h.site,reach:h.reachable==='OK'?'ok':'off',status:h.status,error:h.status==='ERROR',upgrade:h.status==='TO-UPGRADE',contact:Date.parse(h.contact),inventory:Date.parse(h.inventory),version:h.version,os:h.os})),{now:at});
 return {keys,counts,sites,omitted}
};
module.exports={summary,SITES,COUNT,park,host,errors,upTo,desk,widget,date};
