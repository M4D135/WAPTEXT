'use strict';
process.env.TZ='Europe/Paris';
// Node seul : ordre, sources, fusion, changements constatés et texte de ticket, sur un poste fictif.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const root=path.resolve(__dirname,'../Rust/interface');
global.window={};
require(root+'/chronologie.js');
const {build,changes:differ,filter,line,text}=window.wxChronologie;
const NOW=new Date(2026,11,30,18,24).getTime(),MIN=60000,HOUR=60*MIN,DAY=24*HOUR;
const freeze=v=>{if(v&&typeof v==='object'){Object.values(v).forEach(freeze);Object.freeze(v)}return v};
const host=freeze({name:'PC-01',fqdn:'pc-01.exemple.test',uuid:'U-1',reachable:'Joignable',contact:NOW-2*HOUR,inventory:NOW-3*HOUR,version:'2.6.1.17765',os:'Windows 11',ou:'OU=Postes',user:'a.martin',ip:'10.0.0.5'});
const run=over=>build(freeze({now:NOW,...over})),all=r=>r.days.flatMap(d=>d.rows),one=over=>{const r=all(run(over));assert.equal(r.length,1,JSON.stringify(r));return r[0]};
const views=new Set([...fs.readFileSync(root+'/index.html','utf8').split('\nconst pages={')[1].split('\n};')[0].matchAll(/^ (\w+):\[/gm)].map(m=>m[1]).concat('tracking','diagnostic'));

// Une source absente, refusée ou lue restent trois réponses.
const base=run({host,updates:{state:'denied'},packages:{rows:[]},events:{rows:'x'},journal:null});
assert.deepEqual(base.sources.map(s=>[s.key,s.state,s.count]),[['host','read',2],['packages','read',0],['updates','denied',0],['events','missing',0],['journal','missing',0],['previous','missing',0],['card','missing',0]]);
assert.deepEqual([base.total,base.undated,base.days.length,base.days[0].title],[2,0,1,'Aujourd’hui']);
assert.deepEqual(all(base).map(r=>[r.title,r.detail,r.at]),[['Dernier contact','Joignable',NOW-2*HOUR],['Dernier inventaire','',NOW-3*HOUR]]);
assert.deepEqual([build().total,build({now:NOW}).sources.every(s=>s.state==='missing')],[0,true]);
assert.equal(run({host:{...host,contact:null}}).undated,0,'une date absente du relevé WAPT n’est pas une ligne perdue');

// Paquets, correctifs et journaux Windows.
const pack=over=>one({packages:{rows:[{name:'outil-a',version:'1.0',status:'OK',audit:'WARNING',date:NOW,...over}]}});
assert.deepEqual([pack().title,pack().detail,pack().level,pack().source,pack().go.view],['Paquet installé','outil-a 1.0 · audit WARNING','ok','Paquets WAPT','tracking']);
assert.deepEqual([pack({status:'ERROR',audit:''}).title,pack({status:'ERROR',audit:''}).detail,pack({status:'ERROR'}).level],['Installation en erreur','outil-a 1.0','bad']);
// Une demande encore en route n’est pas une installation. La ligne garde le nom du paquet pour ouvrir ses journaux.
assert.deepEqual(['RUNNING','INIT','RETRY'].map(status=>pack({status}).title),Array(3).fill('Installation en cours'));assert.deepEqual([pack({status:'RUNNING'}).level,pack().pkg],['info','outil-a']);
assert.deepEqual(['OK','ERROR'].map(status=>{const r=one({updates:{rows:[{name:'Correctif',version:'KB1',status,date:NOW}]}});return [r.title,r.detail,r.level]}),[['Correctif Windows','Correctif · KB1 · OK','ok'],['Échec d’un correctif','Correctif · KB1 · ERROR','warn']]);
const event=(code,source,label='')=>one({events:{rows:[{at:NOW,code,source,label}]}});
for(const [code,source,title,level] of [[41,'Microsoft-Windows-Kernel-Power','Arrêt brutal','bad'],['6008','EventLog','Arrêt brutal','bad'],[1001,'Microsoft-Windows-WER-SystemErrorReporting','Redémarrage après une erreur système','bad'],[1001,'BugCheck','Redémarrage après une erreur système','bad'],
 [1074,'User32','Arrêt ou redémarrage demandé','info'],[1000,'Application Error','Plantage d’une application','warn'],[1002,'Application Hang','Application bloquée','warn'],[19,'Microsoft-Windows-WindowsUpdateClient','Correctif installé','ok'],[20,'Microsoft-Windows-WindowsUpdateClient','Échec d’un correctif','warn'],
 // Même numéro, autre source : rien n’est affirmé.
 [1001,'Windows Error Reporting','Événement 1001','info'],[1000,'Autre service','Événement 1000','info'],[19,'','Événement 19','info'],[7036,'Service Control Manager','Événement 7036','info'],['','X','Événement sans numéro','info']]){
 const r=event(code,source);assert.deepEqual([r.title,r.level],[title,level],code+' '+source)
}
// Chaque ligne ouvre les journaux qui la concernent : ceux de Windows Update pour un correctif, sinon ceux des arrêts et des plantages.
assert.deepEqual([event(41,'Kernel-Power'),event(20,'WindowsUpdateClient'),event(19,'Autre')].map(r=>[r.go.view,r.go.kind]),[['diagnostic','Fiabilite'],['diagnostic','WindowsUpdate'],['diagnostic','Fiabilite']]);
assert.deepEqual([event(1000,'Application Error','outil.exe').detail,event(7036,'S','arrêté').detail],['outil.exe · événement 1000 · Application Error','arrêté · S']);

// Un résultat inconnu ne devient jamais une réussite.
const act=(state,detail='')=>{const r=one({journal:{rows:[{at:NOW,action:'Redémarrer',target:'PC-01',state,detail}]}});return [r.detail,r.level]};
assert.deepEqual([act('verified','relu'),act('accepted'),act('refused'),act('unknown'),act('constructor'),act()],[['PC-01 · vérifié · relu','ok'],['PC-01 · accepté','info'],['PC-01 · refusé','bad'],['PC-01 · résultat à vérifier','warn'],['PC-01 · résultat à vérifier','warn'],['PC-01 · résultat à vérifier','warn']]);

// Changements : même UUID, deux valeurs connues, datés par le relevé qui les montre.
const old=over=>({at:NOW-3*DAY,row:{...host,uuid:'u-1',...over}}),changes=(previous,h=host)=>all(run({host:{...h,contact:null,inventory:null},previous,read:NOW-HOUR}));
assert.deepEqual(changes(old({ip:'10.0.0.9',user:'B.Durand',ou:'OU=Stock',version:'2.6.0',name:'PC-00',fqdn:'pc-00.exemple.test',os:'Windows 10'})).map(r=>r.title),
 ['Nom modifié','Nom DNS modifié','Adresse modifiée','Utilisateur modifié','Version de l’agent modifiée','Unité modifiée','Système modifié']);
assert.deepEqual(changes(old({ip:'10.0.0.9'})).map(r=>[r.at,r.detail,r.go.view]),[[NOW-HOUR,'10.0.0.9 → 10.0.0.5 · constaté entre le 27/12/2026 18:24 et le 30/12/2026 17:24','Postes']]);
for(const [previous,h] of [[old({ip:''})],[old({user:'A.MARTIN'})],[old({uuid:'u-2',ip:'x'})],[old({uuid:'',ip:'x'}),{...host,uuid:''}],[{...old({ip:'x'}),at:null}],[{at:NOW-DAY,row:null}],[old({ip:'x'}),{...host,ip:null}]])assert.deepEqual(changes(previous,h),[]);
assert.equal(run({host,previous:old()}).sources.find(s=>s.key==='previous').state,'read');
// La même liste dans un autre ordre n’a pas changé.
assert.deepEqual([differ({ip:'10.0.0.5, 10.0.1.5'},{ip:'10.0.1.5,10.0.0.5'}),differ({user:'A, B'},{user:'b, a'}),differ({os:'a, b'},{os:'b, a'}).length],[[],[],1]);
// Plusieurs relevés : chaque changement garde ses deux dates, même quand le dernier relevé n’en montre plus.
{
 const at=n=>NOW-n*HOUR,row=over=>({...host,contact:null,inventory:null,...over}),lines=all(run({host:row({ip:'10.0.0.7'}),read:at(0),previous:[
  {at:at(9),row:row({ip:'10.0.0.5'}),next:row({ip:'10.0.0.6'}),read:at(6)},{at:at(6),row:row({ip:'10.0.0.6'}),next:row({ip:'10.0.0.7'}),read:at(3)}]}));
 assert.deepEqual(lines.map(r=>[r.at,r.detail.split(' · ')[0]]),[[at(3),'10.0.0.6 → 10.0.0.7'],[at(6),'10.0.0.5 → 10.0.0.6']]);
 assert.equal(run({host,previous:[]}).sources.find(s=>s.key==='previous').state,'missing');
}
assert.deepEqual(all(run({card:{Created:NOW-DAY,Changed:NOW}})).map(r=>r.title),['Fiche modifiée dans l’annuaire','Fiche créée dans l’annuaire']);
assert.equal(run({card:{}}).undated,0);

// Dates illisibles comptées, dates futures à part, jours civils, fusion à la minute.
const ev=(at,label='x')=>({at,code:7,source:'S',label}),days=rows=>run({events:{rows}}).days.map(d=>[d.title,d.rows.map(r=>r.detail[0]+(r.times>1?r.times:'')).join('')]);
const odd=run({events:{rows:[ev(null),ev('hier'),ev(NaN),null,ev(NOW)]}});assert.deepEqual([odd.undated,odd.total],[4,1]);
const M=(y,m,d,h=0,mn=0)=>new Date(y,m-1,d,h,mn).getTime();
assert.deepEqual(days([ev(NOW+10*MIN,'a'),ev(NOW+11*MIN,'b'),ev(M(2026,12,30),'c'),ev(M(2026,12,30)-1,'d'),ev(M(2026,12,29),'e'),ev(M(2026,12,29)-1,'f'),ev(M(2025,12,30,9),'g')]),
 [['Aujourd’hui','ac'],['Hier','de'],['lundi 28 décembre','f'],['mardi 30 décembre 2025','g'],['Dates à vérifier','b']]);
assert.deepEqual(days([ev(NOW,'a'),ev(NOW+59000,'a'),ev(NOW+30000,'a'),ev(NOW-1,'a'),ev(NOW,'b')]),[['Aujourd’hui','a3ba']]);
assert.equal(all(run({events:{rows:[ev(NOW),ev(NOW+59000)]}}))[0].at,NOW+59000);
assert.equal(run({events:{rows:[ev(NOW),ev(NOW+1)]}}).sources.find(s=>s.key==='events').count,2);
// Passage à l’heure d’été : hier reste hier.
assert.deepEqual(build({now:M(2027,3,29,8),events:{rows:[ev(M(2027,3,28,1),'a'),ev(M(2027,3,27,23),'b')]}}).days.map(d=>d.title),['Hier','samedi 27 mars']);

const full=run({host,packages:{rows:[{name:'a',version:'1',status:'ERROR',date:NOW-DAY}]},events:{rows:[ev(NOW-5*DAY)]}});
assert.ok(all(full).every(r=>views.has(r.go.view)));
const f=filter(full,{kinds:['host','package'],since:NOW-2*HOUR});
assert.deepEqual([f.total,f.days.length,f.sources===full.sources,all(f)[0]===all(full)[0]],[1,1,true,true]);
assert.deepEqual([filter(full,{levels:['bad']}).total,filter(full,{kinds:[]}).total,filter(full).total,filter(null).total],[1,0,4,0]);
assert.equal(line({at:NOW,title:'Arrêt brutal',times:3,detail:'',source:'S'}),'30/12/2026 18:24 · Arrêt brutal ×3 · S');
// Un jour sans heure ne devient pas minuit, et une source partielle le dit aussi dans le bilan.
assert.equal(line(one({host:{contact:M(2026,12,3),contactDay:true}})),'03/12/2026 · Dernier contact · Relevé WAPT');
assert.equal(line(one({packages:{rows:[{name:'a',version:'1',status:'OK',date:M(2026,12,3),dayOnly:true}]}})),'03/12/2026 · Paquet installé · a 1 · Paquets WAPT');
{
 const said=text(run({events:{rows:[],note:'sept derniers jours seulement.'},updates:{note:'Serveur injoignable.'},packages:{state:'denied',note:'Droit manquant.'}})).split('\n');
 for(const s of ['Journaux Windows : sept derniers jours seulement.','Windows Update : non lu. Serveur injoignable.','Paquets WAPT : accès refusé. Droit manquant.','Relevé WAPT : non lu.'])assert(said.includes(s),s);
}
assert.equal(text(full,{max:2}),['30/12/2026 16:24 · Dernier contact · Joignable · Relevé WAPT','30/12/2026 15:24 · Dernier inventaire · Relevé WAPT','2 lignes plus anciennes omises.',
 'Windows Update : non lu.','Gestes WAPTEXT : non lu.','Relevé précédent : non lu.','Active Directory : non lu.','Des dates proches ne prouvent pas une cause.'].join('\n'));
assert.ok(text(full,{max:3}).includes('\n1 ligne plus ancienne omise.\n')&&!text(full,{max:4}).includes('omise')&&text(base).includes('Windows Update : accès refusé.'));
assert.equal(text(null),'Des dates proches ne prouvent pas une cause.');
const big=run({events:{rows:Array.from({length:10000},(_,i)=>ev(NOW-i*MIN,'n'+i))}});
assert.equal(big.total,10000);assert.equal(text(big).split('\n').length,60+1+6+1);
console.log('Chronologie OK · sources, changements, jours, fusion, texte et 10 000 lignes');
