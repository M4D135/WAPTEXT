'use strict';
// Node seul : regrouper et comparer les logiciels, sur des données fictives.
const path=require('node:path'),assert=require('node:assert/strict');
const root=path.resolve(__dirname,'../Rust/interface');
global.window={};
require(root+'/logiciels.js');
const {index,find,summary,expected,check}=window.wxLogiciels;
const freeze=v=>{if(v&&typeof v==='object'){Object.values(v).forEach(freeze);Object.freeze(v)}return v};

const rows1=freeze([
 {uuid:'u-1',name:'Mozilla Firefox (x64)',version:'115.0',publisher:'Mozilla'},
 {uuid:'u-2',name:'mozilla  firefox  115.0',version:'',publisher:'Mozilla'},
 {uuid:'u-3',name:'Mozilla Firefox 64-bit',version:'116.0',publisher:'Mozilla'},
 {uuid:'u-1',name:'Mozilla Firefox (x64)',version:'117.0',publisher:'Autre éditeur'},
 {uuid:'u-2',name:'Café Logiciel',version:'1.0',publisher:'Studio Lumière'},
 {uuid:'u-3',name:'cafe logiciel',version:'2.0',publisher:'studio lumière'}
]);
const idx1=index(rows1);
assert.equal(idx1.length,3);
assert.equal(idx1[0].name,'Mozilla Firefox');
assert.equal(idx1[0].publisher,'Mozilla');
assert.equal(idx1[0].rows.length,3);
assert.equal(idx1[0].rows[0],rows1[0]);
assert.equal(idx1[0].rows[1],rows1[1]);
assert.equal(idx1[1].publisher,'Autre éditeur');
assert.equal(idx1[1].rows[0],rows1[3]);
assert.equal(idx1[2].name,'Café Logiciel');
assert.equal(idx1[2].publisher,'Studio Lumière');
assert.equal(idx1[2].rows.length,2);
assert.equal(index([{name:'Logiciel x64',version:'1.0',publisher:'Éditeur'}])[0].name,'Logiciel');
// Un nombre final ne part que s’il est une version. Une année ou un numéro de produit distingue deux logiciels.
const nom=(name,version='')=>index([{name,version,publisher:'Éditeur'}])[0].name;
assert.deepEqual([nom('7-Zip 23.01 (x64)'),nom('Java 8','8.0.391'),nom('Outil 12','12.4'),nom('Outil 12','1.24'),nom('Bureautique 2019','16.0.1'),nom('Bureautique 2019'),nom('115.0'),nom('Outil x86_64')],
 ['7-Zip','Java','Outil','Outil 12','Bureautique 2019','Bureautique 2019','115.0','Outil x86_64']);
assert.equal(index([{name:'Bureautique 2016',version:'16.0.1',publisher:'É'},{name:'Bureautique 2019',version:'16.0.1',publisher:'É'}]).length,2);
assert.equal(index([{uuid:'u-1'}])[0].name,'Inconnu');
assert.equal(index([{uuid:'u-1'}])[0].publisher,'Inconnu');
assert.deepEqual(index([]),[]);
assert.deepEqual(index(null),[]);
assert.deepEqual(index('x'),[]);
assert.deepEqual(index([null,'x',42]),[]);

assert.deepEqual(find(idx1,'firefox mozilla').groups.map(g=>g.publisher),['Mozilla','Autre éditeur']);
assert.equal(find(idx1,'firefox mozilla').total,2);
assert.equal(find(idx1,'firefox mozilla').limited,false);
assert.equal(find(idx1,'café').groups[0],idx1[2]);
assert.equal(find(idx1,'studio lumiere').groups[0],idx1[2]);
assert.deepEqual(find(idx1,'firefox inexistant'),{groups:[],limited:false,total:0});
assert.deepEqual(find(idx1,''),{groups:[],limited:false,total:0});
assert.deepEqual(find(idx1,null),{groups:[],limited:false,total:0});
assert.deepEqual(find(null,'firefox'),{groups:[],limited:false,total:0});
const many=Array.from({length:201},(_,i)=>({name:'Outil '+i,publisher:'Éditeur',rows:[]}));
const limited=find(many,'outil');
assert.equal(limited.groups.length,200);
assert.equal(limited.limited,true);
assert.equal(limited.total,201);
assert.equal(limited.groups[199].name,'Outil 199');
assert.equal(find(many.slice(0,200),'outil').limited,false);

const h1={uuid:'u-1',name:'PC-01',site:'Lyon'},h2={uuid:'u-2',name:'PC-02',site:'Lyon'},h3={uuid:'u-3',name:'PC-03',site:'Lyon'},h4={uuid:'u-4',name:'PC-04',site:'Lyon'},h5={uuid:'u-5',name:'PC-05',site:'Lyon'},h6a={uuid:'u-6',name:'PC-06',site:'Lyon'},h6b={uuid:'u-6',name:'PC-07',site:'Lyon'},h8={uuid:'',name:'PC-08',site:'Lyon'},h9={uuid:42,name:'PC-09',site:'Lyon'},h10={uuid:'u-10',name:'PC-10',site:'Lyon'},h11={uuid:'u-11',name:'PC-11',site:'Lyon'};
const hostsS=freeze([h1,h2,h3,h4,h5,h6a,h6b,h8,h9,h10,h11]);
const rowsS=freeze([
 {uuid:'u-1',name:'Mozilla Firefox (x64)',version:'2.6.1.9',publisher:'Mozilla'},
 {uuid:'u-2',name:'Mozilla Firefox',version:'2.6.1.17765',publisher:'Mozilla'},
 {uuid:'u-3',name:'Mozilla Firefox',version:'2.6.1.17765',publisher:'Mozilla'},
 {uuid:'u-4',name:'Mozilla Firefox',version:'9.9.9',publisher:'Mozilla'},
 {uuid:'u-6',name:'Mozilla Firefox',version:'1.0',publisher:'Mozilla'},
 {uuid:'u-10',name:'Mozilla Firefox',version:'abc',publisher:'Mozilla'},
 {uuid:'u-11',name:'Mozilla Firefox',version:'',publisher:'Mozilla'}
]);
const readS=new Set(['u-1','u-2','u-3','u-5','u-6','u-10','u-11']);
const s=summary(index(rowsS)[0],hostsS,readS);
assert.equal(s.versions.length,2);
assert.equal(s.versions[0].version,'2.6.1.17765');
assert.equal(s.versions[0].hosts[0],h2);
assert.equal(s.versions[0].hosts[1],h3);
assert.equal(s.versions[1].version,'2.6.1.9');
assert.equal(s.versions[1].hosts[0],h1);
assert.equal(s.frequent,'2.6.1.17765');
assert.equal(s.newest,'2.6.1.17765');
assert.deepEqual(s.behind,[h1]);
assert.equal(s.installed,5);
assert.deepEqual(s.missing,[h5]);
assert.deepEqual(s.unread,[h4]);
assert.deepEqual(s.unknown.map(h=>h.name),['PC-06','PC-07','PC-08','PC-09','PC-10','PC-11']);
assert.equal(s.unknown[0],h6a);
assert.equal(s.unknown[4],h10);

const hA={uuid:'u-a',name:'PC-20',site:'Lyon'};
const sName=summary(index([{uuid:'u-a',name:'Mozilla Firefox 115.0 (x64)',version:'',publisher:'Mozilla'}])[0],[hA],new Set(['u-a']));
assert.equal(sName.versions[0].version,'115.0');
assert.equal(sName.newest,'115.0');
assert.deepEqual(sName.unknown,[]);

const b1={uuid:'u-b1',name:'PC-21',site:'Lyon'},b2={uuid:'u-b2',name:'PC-22',site:'Lyon'};
const sSingle=summary(index([{uuid:'u-b1',name:'Outil',version:'9',publisher:'Éditeur'},{uuid:'u-b2',name:'Outil',version:'10',publisher:'Éditeur'}])[0],[b1,b2],new Set(['u-b1','u-b2']));
assert.equal(sSingle.newest,'10');
assert.deepEqual(sSingle.behind,[b1]);
assert.equal(sSingle.frequent,'10');

const c1={uuid:'u-c1',name:'PC-23',site:'Lyon'},c2={uuid:'u-c2',name:'PC-24',site:'Lyon'};
const sNone=summary(index([{uuid:'u-c1',name:'Outil',version:'abc',publisher:'Éditeur'},{uuid:'u-c2',name:'Outil',version:'',publisher:'Éditeur'}])[0],[c1,c2],new Set(['u-c1','u-c2']));
assert.deepEqual(sNone.versions,[]);
assert.equal(sNone.frequent,null);
assert.equal(sNone.newest,null);
assert.deepEqual(sNone.behind,[]);
assert.deepEqual(sNone.unknown,[c1,c2]);
assert.equal(sNone.installed,2);

assert.deepEqual(summary(null,[],new Set()),{versions:[],frequent:null,newest:null,behind:[],unknown:[],installed:0,missing:[],unread:[]});
assert.deepEqual(summary(index(rowsS)[0],null,null).missing,[]);
const noGroup=summary(null,hostsS,readS);
assert.deepEqual(noGroup.missing.map(h=>h.name),['PC-01','PC-02','PC-03','PC-05','PC-10','PC-11']);
assert.deepEqual(noGroup.unread,[h4]);
assert.deepEqual(noGroup.unknown.map(h=>h.name),['PC-06','PC-07','PC-08','PC-09']);

const valid={name:'Firefox attendu',kind:'expected',software:'Mozilla Firefox',minimum:'115.0',sites:['Lyon']};
assert.equal(check(valid),null);
assert.equal(check({...valid,minimum:''}),null);
assert.equal(check({...valid,sites:undefined}),null);
assert.equal(check(null),'Règle manquante.');
assert.equal(check({...valid,name:''}),'Nom de la règle manquant.');
assert.equal(check({...valid,name:42}),'Nom de la règle manquant.');
assert.equal(check({...valid,kind:'obligatoire'}),'Type de règle invalide.');
assert.equal(check({...valid,software:''}),'Logiciel manquant.');
assert.equal(check({...valid,minimum:'1.x'}),'Version minimale invalide.');
assert.equal(check({...valid,minimum:115}),'Version minimale invalide.');
assert.equal(check({...valid,minimum:null}),'Version minimale invalide.');
assert.equal(check({...valid,sites:'Lyon'}),'Sites invalides.');
assert.equal(check({...valid,sites:['Lyon','']}),'Sites invalides.');
assert.equal(check({...valid,sites:[42]}),'Sites invalides.');

const a={uuid:'u-1',name:'PC-01',site:'Lyon'},b={uuid:'u-2',name:'PC-02',site:'Lyon'},c={uuid:'u-3',name:'PC-03',site:'Lyon'},d={uuid:'u-4',name:'PC-04',site:'Lyon'},e={uuid:'u-5',name:'PC-05',site:'Lyon'},f={uuid:'u-6',name:'PC-06',site:'Paris'},g={uuid:'u-7',name:'PC-07',site:'Lyon'},dup1={uuid:'u-8',name:'PC-08',site:'Lyon'},dup2={uuid:'u-8',name:'PC-09',site:'Lyon'};
const hostsE=freeze([a,b,c,d,e,f,g,dup1,dup2]);
const rowsE=freeze([
 {uuid:'u-1',name:'Mozilla Firefox',version:'115.0',publisher:'Mozilla'},
 {uuid:'u-2',name:'Mozilla Firefox',version:'114.0',publisher:'Mozilla'},
 {uuid:'u-3',name:'Mozilla Firefox',version:'',publisher:'Mozilla'},
 {uuid:'u-7',name:'Mozilla Firefox',version:'abc',publisher:'Mozilla'},
 {uuid:'u-6',name:'Mozilla Firefox',version:'115.0',publisher:'Mozilla'}
]);
const readE=new Set(['u-1','u-2','u-3','u-4','u-6','u-7','u-8']);
const ruleE={name:'Firefox attendu',kind:'expected',software:'Mozilla Firefox',minimum:'115.0',sites:['Lyon']};
const res=expected([ruleE],index(rowsE),hostsE,readE)[0];
assert.equal(res.rule,ruleE);
assert.equal(res.ok,1);
assert.deepEqual(res.unread,[e]);
assert.deepEqual(res.gaps.map(x=>[x.host.name,x.reason,x.version]),[['PC-02','old','114.0'],['PC-03','unknown',null],['PC-04','absent',null],['PC-07','unknown','abc'],['PC-08','unknown',null],['PC-09','unknown',null]]);
assert.equal(res.gaps[0].host,b);

const ruleMin={name:'Firefox présent',kind:'expected',software:'Mozilla Firefox',minimum:'',sites:['Lyon']};
const resMin=expected([ruleMin],index(rowsE),hostsE,readE)[0];
assert.equal(resMin.ok,4,'Sans version minimale, la présence suffit');
assert.deepEqual(resMin.unread,[e]);
assert.deepEqual(resMin.gaps.map(x=>[x.host.name,x.reason]),[['PC-04','absent'],['PC-08','unknown'],['PC-09','unknown']]);
// Deux versions sur le même poste : la plus récente compte, quel que soit l’ordre des lignes.
const deux=[{uuid:'u-b1',name:'Outil',version:'9.1',publisher:'É'},{uuid:'u-b1',name:'Outil',version:'10.2',publisher:'É'},{uuid:'u-b1',name:'Outil',version:'abc',publisher:'É'},{uuid:'u-b2',name:'Outil',version:'10.1',publisher:'É'}];
for(const list of [deux,[...deux].reverse()]){
 const got=summary(index(list)[0],[b1,b2],new Set(['u-b1','u-b2']));
 assert.deepEqual([got.newest,got.behind,got.unknown,got.installed],['10.2',[b2],[],2])
}

const p={uuid:'u-1',name:'PC-01',site:'Lyon'},q={uuid:'u-2',name:'PC-02',site:'Lyon'},r={uuid:'u-3',name:'PC-03',site:'Lyon'},t={uuid:'u-4',name:'PC-04',site:'Lyon'};
const rowsF=freeze([
 {uuid:'u-1',name:'Logiciel interdit',version:'1.0',publisher:'Éditeur'},
 {uuid:'u-4',name:'Logiciel interdit',version:'',publisher:'Éditeur'}
]);
const ruleF={name:'Logiciel interdit',kind:'forbidden',software:'Logiciel interdit',minimum:'',sites:[]};
const resF=expected([ruleF],index(rowsF),[p,q,r,t],new Set(['u-1','u-2','u-4']))[0];
assert.equal(resF.ok,1);
assert.deepEqual(resF.unread,[r]);
assert.deepEqual(resF.gaps.map(x=>[x.host.name,x.reason,x.version]),[['PC-01','present','1.0'],['PC-04','present',null]]);

const pub1={uuid:'u-1',name:'PC-01',site:'Lyon'},pub2={uuid:'u-2',name:'PC-02',site:'Lyon'};
const resPub=expected([{name:'Firefox attendu',kind:'expected',software:'Mozilla Firefox',minimum:'115.0',sites:[]}],index([{uuid:'u-1',name:'Mozilla Firefox',version:'115.0',publisher:'Autre éditeur'}]),[pub1,pub2],new Set(['u-1','u-2']))[0];
assert.equal(resPub.ok,1);
assert.deepEqual(resPub.gaps.map(x=>[x.host.name,x.reason]),[['PC-02','absent']]);

assert.equal(expected([{...valid,kind:'mauvais'},ruleE],index(rowsE),hostsE,readE).length,1);
assert.deepEqual(expected([],index(rowsE),hostsE,readE),[]);
assert.deepEqual(expected(null,index(rowsE),hostsE,readE),[]);
const resNull=expected([ruleE],null,hostsE,readE)[0];
assert.equal(resNull.ok,0);
assert.deepEqual(resNull.unread,[e]);

const namesPerf=['Alpha','Beta','Gamma','Delta'];
const rowsPerf=[];
for(let i=0;i<400000;i++)rowsPerf.push({uuid:'u-'+(i%5000),name:namesPerf[i%4]+' (x64)',version:'1.'+(i%10)+'.0',publisher:'Éditeur'});
let idxPerf;
require('./mesure.js').under(1000,()=>{idxPerf=index(rowsPerf)},'index de 400 000 lignes');
assert.equal(idxPerf.length,4);
assert.equal(idxPerf.reduce((n,group)=>n+group.rows.length,0),400000);
console.log('Logiciels OK · index, recherche, résumé, règles attendues et interdites');
