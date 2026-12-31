'use strict';
process.env.TZ='Europe/Paris';
// Node seul : la table des fins de support et ses règles, sans réseau.
const path=require('node:path'),assert=require('node:assert/strict');
global.window={};
require(path.resolve(__dirname,'../Rust/interface/support.js'));
const {of,level,days,report,tables,checked,note}=window.wxSupport;
const last=text=>{const [y,m,d]=text.split('-').map(Number);return new Date(y,m-1,d,23,59,59,999).getTime()};
assert.match(checked,/^\d{4}-\d{2}-\d{2}$/);assert.match(note,/étendues/);

// Microsoft arrête le support un deuxième mardi : une date recopiée de travers se voit ici.
const dates=[...tables.clients,...tables.longTerm,...tables.servers].flatMap(r=>r.slice(2)).filter(Boolean);
assert.equal(dates.length,51);
for(const text of dates){
 const [y,m,d]=text.split('-').map(Number),day=new Date(y,m-1,d);
 assert.ok(day.getDay()===2&&d>=8&&d<=14,'deuxième mardi attendu : '+text)
}
assert.equal(new Set(tables.clients.map(r=>r[1])).size,tables.clients.length,'un build désigne une seule version courante');
for(const [label,build,pro,company] of tables.clients){
 const name=label.slice(0,10);
 assert.ok(company>=pro,label);
 for(const [edition,kind,date] of [['Famille','pro',pro],['Professionnel','pro',pro],['Pro Education','pro',pro],['Entreprise','enterprise',company],['Education','enterprise',company]]){
  const r=of({os:name+' '+edition,osVersion:'10.0.'+build+'.1234',osRelease:''});
  assert.deepEqual(r,{known:true,label,edition:kind,end:last(date),reason:''},label+' '+edition)
 }
 assert.equal(of({os:name+' Pro',osVersion:'',osRelease:label.slice(11).toLowerCase()}).label,label)
}
const see=(os,build='',osRelease='')=>of({os,osVersion:build&&'10.0.'+build,osRelease});
// Le build décide, même quand le nom d’origine annonce Windows 10 sur un poste passé à Windows 11.
assert.equal(see('Windows 10 Pro',22631).label,'Windows 11 23H2');
assert.equal(see('Windows 11 Professionnel',26100,'23H2').label,'Windows 11 24H2');
assert.equal(see('Microsoft Windows 11 Entreprise multisession','26100.2894').end,last('2027-10-12'));
// Trois systèmes partagent le build 26100 sans se confondre.
assert.equal(see('Windows 11 Entreprise LTSC',26100).end,last('2029-10-09'));
assert.equal(see('Windows 11 IoT Entreprise LTSC',26100).end,last('2034-10-10'));
assert.equal(see('Microsoft Windows Server 2025 Standard',26100).end,last('2034-11-14'));
assert.equal(see('Windows 10 Enterprise LTSC 2021',19044).end,last('2027-01-12'));
assert.equal(see('Windows 10 IoT Enterprise LTSC 2021',19044).end,last('2032-01-13'));
assert.equal(see('Windows Server 2019 Datacenter').end,last('2029-01-09'));
for(const [os,label] of [['Windows 7 Professionnel','Windows 7'],['Windows 8.1 Pro','Windows 8.1'],['Windows 8 Pro','Windows 8'],['Windows Server 2012 R2 Standard','Windows Server 2012 R2'],['Windows Server 2008','Windows Server 2008'],['Microsoft Windows XP Professionnel','Windows XP']]){
 const r=see(os);assert.equal(r.label,label);assert.equal(r.end,null);assert.equal(r.reason,'Support terminé');assert.equal(level(r,0),'ended')
}
// Tout doute reste un doute, avec sa raison.
for(const [host,reason] of [
 [{},/absent du relevé/],[null,/absent du relevé/],[{os:12,osVersion:12},/absent du relevé/],
 [{os:'Windows 11 Pro',osVersion:'10.0.26150'},/26150 absente/],[{os:'Windows 11 Pro',osVersion:'10.0.26150',osRelease:'24H2'},/26150 absente/],
 [{os:'Windows 11 Pro'},/Numéro de version absent/],[{os:'Windows 11 Pro',osRelease:'27H2'},/27H2 absente/],[{os:'Windows 10 Pro',osRelease:'25H2'},/25H2 absente/],
 [{os:'Windows 11',osVersion:'10.0.22631'},/Édition non reconnue/],[{os:'Windows 11 Pro',osVersion:'n/a'},/Numéro de version absent/],
 [{os:'Windows 10 Entreprise 2016 LTSB',osVersion:'10.0.14393'},/longue durée/],[{os:'Windows 10 IoT Entreprise LTSC 2019',osVersion:'10.0.17763'},/longue durée/],
 [{os:'Windows 11 Entreprise LTSC'},/Numéro de version absent/],[{os:'Windows 11 Entreprise LTSC',osVersion:'10.0.22631'},/absente de la table/],
 [{os:'Windows 11 IoT Entreprise',osVersion:'10.0.22631'},/cette édition/],
 [{os:'Windows Server Standard',osVersion:'10.0.17763'},/absente de la table/],[{os:'Windows Server 2028 Standard',osVersion:'10.0.30000'},/absente de la table/],
 [{os:'Windows Server 2016 Standard',osVersion:'10.0.17763'},/ne concordent pas/],[{os:'Windows 12 Pro',osVersion:'10.0.30000'},/absent de la table/],[{os:'Ubuntu 24.04'},/absent de la table/]
]){const r=of(host);assert.equal(r.known,false,JSON.stringify(host));assert.match(r.reason,reason);assert.equal(r.end,null);assert.equal(level(r,0),'unknown')}

// Les échéances se comptent en jours de calendrier, changement d’heure compris.
const target=see('Windows 11 Pro',26200),before=(n,h=12)=>new Date(2027,9,12-n,h,30).getTime();
for(const [n,expected] of [[-1,'ended'],[0,'d30'],[30,'d30'],[31,'d90'],[90,'d90'],[91,'d180'],[180,'d180'],[181,'later']]){
 assert.equal(level(target,before(n)),expected,n+' jours');
 assert.equal(level(target,before(n,23)),expected);assert.equal(days(target.end,before(n,0)),n)
}

const rows=[
 {id:1,os:'Windows 11 Pro',osVersion:'10.0.26200.1'},{id:2,os:'Windows 11 Pro',osVersion:'10.0.26200.9'},{id:3,os:'Windows 11 Entreprise',osVersion:'10.0.26200.1'},
 {id:4,os:'Windows 7 Pro'},{id:5,os:'Windows 11 Pro',osVersion:'10.0.99999'},{id:6,os:'Windows 10 Pro',osVersion:'10.0.19045.1'},{id:7,os:''}
];
const r=report(rows,before(60)),ids=list=>list.map(x=>x.id);
assert.deepEqual([ids(r.ended),ids(r.d30),ids(r.d90),ids(r.d180),ids(r.later),ids(r.unknown)],[[4,6],[],[1,2],[],[3],[5,7]]);
assert.deepEqual(r.releases.map(x=>[x.label,x.edition,x.level,x.rows.length]),[
 ['Windows 7','','ended',1],['Windows 10 22H2','pro','ended',1],['Windows 11 25H2','pro','d90',2],['Windows 11 25H2','enterprise','later',1],
 ['Système non renseigné','','unknown',1],['Windows 11','','unknown',1]]);
assert.equal(r.d90[0],rows[0],'la fiche d’origine est rendue, pas une copie');
const start=performance.now();
const big=report(Array.from({length:10000},(_,i)=>({os:i%3?'Windows 11 Pro':'Windows Server 2022',osVersion:'10.0.'+(i%3?22631:20348)+'.'+i,osRelease:''})),before(0));
const spent=performance.now()-start;
assert.equal(big.ended.length,6666);assert.equal(big.releases.length,2);assert.ok(spent<400,spent+' ms');
console.log('Fins de support OK · '+dates.length+' dates, éditions, builds partagés, échéances · 10 000 postes en '+Math.round(spent)+' ms');
