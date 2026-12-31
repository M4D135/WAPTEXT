'use strict';
process.env.TZ='Europe/Paris';
// Compte rendu de campagne : comptes, texte et export, vérifiés avec Node seul sur une campagne fictive.
const path=require('node:path'),assert=require('node:assert/strict'),{under}=require('./mesure.js');
global.window={};
require(path.resolve(__dirname,'../Rust/interface/bilan.js'));
const {build,text,table,labels}=window.wxBilan;
const NOW=new Date(2026,11,30,18,24).getTime(),MIN=60000;
const deep=v=>{if(v&&typeof v==='object'&&!(v instanceof Set)&&!(v instanceof Map)){Object.values(v).forEach(deep);Object.freeze(v)}return v};
const host=(n,site,uuid='u-'+n)=>({name:'PC-0'+n,fqdn:'pc-0'+n+'.exemple.test',uuid,site});
// Le poste 6 partage l’UUID du poste 1.
const hosts=deep([host(1,'LYON'),host(2,'LYON'),host(3,'PARIS'),host(4,'PARIS'),host(5,'LYON'),host(6,'','U-1'),host(7,'LYON')]);
const campaign=deep({packages:[{name:'lab-a'},{name:'lab-b'}],waves:[{title:'Pilote',indices:[0,1,2]},{title:'Vague 1',indices:[3,4,5]}],excluded:[6],offline:[],requests:12});
const steps=[
 {wave:0,package:0,states:['verified','sent','failed'],accepted:new Set([0,1,2])},
 {wave:0,package:1,states:['planned','ready','unknown'],accepted:new Set()},
 {wave:1,package:0,states:['blocked','verified','bizarre'],accepted:new Set()}
];
const audits=new Map([['u-1\nlab-a','OK'],['u-5\nlab-a','WARNING'],['u-2\nlab-a','OK']]);
const causes=new Map([['u-3\nlab-a','Espace disque insuffisant'],['u-1\nlab-a','Jamais affichée']]);
const r=build({campaign,steps,hosts,audits,causes,started:NOW-95*MIN,now:NOW});
const counts=x=>Object.fromEntries(['total','accepted',...Object.keys(labels)].map(k=>[k,x[k]]).filter(([,n])=>n));

assert.deepEqual(counts(r),{total:12,accepted:3,installed:1,already:1,sent:1,failed:1,blocked:1,unknown:2,waiting:5});
// Chaque installation prévue tombe dans un état et un seul, dans la campagne comme dans chaque vague.
for(const x of [r,...r.waves])assert.equal(Object.keys(labels).reduce((n,k)=>n+x[k],0),x.total);
assert.equal(r.total,campaign.requests);assert.equal(r.waves.reduce((n,w)=>n+w.total,0),r.total);
assert.deepEqual(r.waves.map(w=>[w.title,w.accepted,w.installed,w.already]),[['Pilote',3,1,0],['Vague 1',0,0,1]]);
assert.deepEqual([r.hosts,r.excluded,r.offline,r.elapsed],[6,1,0,95*MIN]);
// Audits sur les seules installations conformes. Le poste 1 partage son UUID : son audit n’est pas à lui.
assert.deepEqual(r.audited,{ok:0,warning:1,error:0,unread:1});
assert.deepEqual(r.failures.map(g=>[g.cause,g.count,g.rows]),[['Cause non relue',1,[hosts[3]]],['Espace disque insuffisant',1,[hosts[2]]]]);
assert.deepEqual(r.sites,[{site:'LYON',count:3},{site:'PARIS',count:2},{site:'Site non renseigné',count:1}]);

assert.equal(text(r),`Campagne d’installation · 30/12/2026 18:24
Paquets : lab-a, lab-b
Périmètre : 6 postes, 2 vagues, 12 installations prévues
Demandes acceptées : 3
Installations OK relues : 1
Audits OK relus : 0 sur 2 (1 non relu)
Déjà conformes avant l’envoi : 1
Échecs et états à examiner : 2
- Cause non relue : 1
- Espace disque insuffisant : 1
Envoyées, à vérifier : 1
Issue inconnue, à vérifier : 2
En attente : 5
Postes exclus : 1
Sites concernés : LYON (3), PARIS (2), Site non renseigné (1)
Durée : 1 h 35`);
assert.match(text(r,{names:true}),/- Espace disque insuffisant : 1 · PC-03\n/);

const sheet=table(r);
assert.equal(sheet.rows.length,12);
assert.deepEqual([sheet.rows[0],sheet.rows[2],sheet.rows[11]].map(x=>x.map(v=>v.replace('’','\''))),[
 ['PC-01','pc-01.exemple.test','u-1','LYON','Pilote','lab-a','Installée et relue',''],
 ['PC-03','pc-03.exemple.test','u-3','PARIS','Pilote','lab-a','Échec','Espace disque insuffisant'],
 ['PC-06','pc-06.exemple.test','U-1','','Vague 1','lab-b','En attente','']]);
assert.ok(sheet.rows.every(x=>x.length===sheet.headers.length));

// Audits jamais demandés : le dire, sans afficher zéro. Aucun échec : un compte à zéro, sans liste.
const small=deep({packages:[{name:'lab-a'}],waves:[{title:'',indices:[0]}]});
const one=(state,accepted=[],more={})=>build({campaign:small,hosts:[hosts[1]],steps:[{wave:0,package:0,states:[state],accepted:new Set(accepted)}],now:NOW,...more});
let x=one('verified',[0]);assert.equal(x.audited,null);assert.match(text(x),/\nAudit non relu\nÉchecs et états à examiner : 0\nSites concernés : LYON \(1\)$/);assert.doesNotMatch(text(x),/Audits OK|Durée/);
assert.match(text(x),/Paquet : lab-a\nPérimètre : 1 poste, 1 vague, 1 installation prévue/);assert.equal(x.waves[0].title,'Vague 1');
assert.equal(one('skipped').skipped,1);assert.match(text(one('skipped')),/Non envoyées : 1/);
// Demandé mais relu nulle part : toujours « non relu », jamais « 0 sur 1 ».
x=one('verified',[0],{audits:new Map()});assert.equal(x.audited.unread,1);assert.match(text(x),/\nAudit non relu\n/);
// Une demande partie puis refusée reste une demande acceptée.
x=one('failed',[0]);assert.deepEqual([x.accepted,x.failed,x.installed],[1,1,0]);
// Une horloge qui recule ne donne pas de durée négative.
assert.equal(one('sent',[0],{started:NOW+1}).elapsed,null);assert.match(text(one('sent',[0],{started:NOW-1})),/Durée : moins d’une minute$/);
for(const [ms,want] of [[MIN-1,'moins d’une minute'],[MIN,'1 min'],[60*MIN-1,'59 min'],[60*MIN,'1 h 00'],[121*MIN,'2 h 01']])assert.equal(text(one('sent',[0],{started:NOW-ms})).split('Durée : ')[1],want);
for(const [v,k] of [['OK','ok'],['WARNING','warning'],['ERROR','error'],['BIZARRE','unread']])assert.equal(one('verified',[0],{audits:new Map([['u-2\nlab-a',v]])}).audited[k],1);
// Le site inconnu ferme la liste, même s’il est le plus nombreux. À égalité, ordre alphabétique.
const sited=['','','','Vannes','Brest','Lyon','Lyon'].map((site,i)=>({uuid:'s'+i,site}));
assert.deepEqual(build({campaign:{packages:[{name:'a'}],waves:[{indices:[0,1,2,3,4,5,6]}]},hosts:sited,now:NOW}).sites.map(s=>s.site+s.count),['Lyon2','Brest1','Vannes1','Site non renseigné3']);
// Aucune étape ouverte : tout attend, rien n’est réussi.
assert.deepEqual(counts(build({campaign,hosts,now:NOW})),{total:12,waiting:12});
assert.deepEqual(counts(build({campaign:{packages:[],waves:[]},hosts:[],now:NOW})),{});

// Un poste en échec sur deux paquets compte deux fois et n’est nommé qu’une fois. Les noms sont limités.
const many=Array.from({length:25},(_,i)=>({name:'PC-'+(100+i),uuid:'m-'+i,site:'LYON'})),pair={packages:[{name:'a'},{name:'b'}],waves:[{indices:many.map((_,i)=>i)}]};
const lost=build({campaign:pair,hosts:many,now:NOW,steps:[0,1].map(p=>({wave:0,package:p,states:many.map(()=>'failed'),accepted:new Set()}))});
assert.deepEqual([lost.failures[0].count,lost.failures[0].rows.length],[50,25]);
assert.match(text(lost,{names:true}),/ : 50 · PC-100, .*PC-119 et 5 autres\n/);assert.match(text(lost,{names:true,limit:24}),/PC-123 et 1 autre\n/);assert.doesNotMatch(text(lost,{names:true,limit:25}),/ autre/);assert.doesNotMatch(text(lost),/PC-1/);

const crowd=Array.from({length:10000},(_,i)=>({name:'PC-'+i,uuid:'c-'+i,site:'S'+i%60})),wide={packages:Array.from({length:12},(_,i)=>({name:'p'+i})),waves:[{indices:crowd.map((_,i)=>i)}]};
const spent=under(1500,()=>{const big=build({campaign:wide,hosts:crowd,now:NOW,audits:new Map(),steps:wide.packages.map((_,p)=>({wave:0,package:p,states:crowd.map((_,i)=>i%5?'verified':'failed'),accepted:new Set(crowd.keys())}))});assert.equal(big.accepted,120000);table(big);text(big)},'120 000 installations');
console.log('Compte rendu de campagne OK · états, audits, causes, texte et export ('+spent+' ms pour 120 000 installations)');
