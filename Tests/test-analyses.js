'use strict';
process.env.TZ='Europe/Paris';
// Node seul : les listes calculées sur un parc fictif.
const path=require('node:path'),assert=require('node:assert/strict'),{under}=require('./mesure.js');
global.window={};
require(path.resolve(__dirname,'../Rust/interface/seuils.js'));
require(path.resolve(__dirname,'../Rust/interface/analyses.js'));
const {agents,silent,restarts,hardware,models,twins,subnets}=window.wxAnalyses;
const NOW=new Date(2026,11,30,18,24).getTime(),HOUR=3600000,DAY=24*HOUR,GIB=1024**3,YEAR=365.25*DAY;
const row=(name,o={})=>Object.freeze({name,uuid:'U-'+name,site:'Lyon',version:'2.6.1.17765',contact:NOW-HOUR,ip:'',mac_addresses:'',model:'',...o});
const wide=o=>new Map(Object.entries(o).map(([name,v])=>['u-'+name.toLowerCase(),Object.freeze(v)]));
const names=list=>list.map(x=>(x.row||x).name).join('');

// Agents : segments comparés en nombres.
let rows=[row('A',{version:'2.6.1.9'}),row('B'),row('C',{version:'2.7.0.1'}),row('D',{version:''}),row('E',{version:'2.x'}),row('F',{version:'2.6.1.9'}),row('G',{version:'2.6'})];
let r=agents(rows,' 2.6.1.17765 ');
assert.deepEqual([names(r.late),names(r.same),names(r.newer),names(r.unknown),r.reference],['AFG','B','C','DE','2.6.1.17765']);
assert.deepEqual(r.versions.map(v=>[v.version,names(v.rows)]),[['2.7.0.1','C'],['2.6.1.17765','B'],['2.6.1.9','AF'],['2.6','G']]);
r=agents(rows,'inconnue');assert.deepEqual([r.reference,r.late.length,r.same.length,r.newer.length],['',0,0,0]);
assert.equal(names(agents([row('A',{version:'2.6.0.0'})],'2.6').same),'A');
r=agents([row('A',{version:'2.6.1.17705'}),row('B',{version:'2.6.2.1'}),row('C',{version:'2.5.5.9'})],'2.6.1');assert.deepEqual([names(r.same),names(r.newer),names(r.late)],['A','B','C'],'Une référence sans numéro de build ne rend personne « plus récent »');

// Silencieux : l’effectif et les inconnus restent visibles, un contact futur n’est pas silencieux.
rows=[row('A',{contact:NOW-30*DAY}),row('B',{contact:NOW-30*DAY-1}),row('C',{contact:null}),row('D',{site:'Brest',contact:NOW-90*DAY}),row('E',{site:'Brest',contact:NOW-40*DAY}),row('F',{site:'',contact:NOW-900*DAY}),row('G',{site:'',contact:NOW-900*DAY}),row('H',{site:'',contact:NOW-900*DAY}),row('I',{site:'Agen',contact:NOW+DAY})];
assert.deepEqual(silent(rows,30,NOW).map(g=>[g.site,g.total,names(g.rows),g.unknown,g.oldest===null?null:(NOW-g.oldest)/DAY|0]),[['Brest',2,'DE',0,90],['Lyon',3,'B',1,30],['Agen',1,'',0,-1],['Non renseigné',3,'FGH',0,900]]);
// Le tableau de bord donne NaN pour une date absente : inconnu, jamais ancien.
assert.deepEqual(silent([row('A',{contact:NaN})],30,NOW).map(g=>[g.unknown,g.oldest,g.rows.length]),[[1,null,0]]);
assert.equal(names(silent(rows,0,NOW)[0].rows),'DE');assert.equal(silent([],30,NOW).length,0);
assert.equal(names(silent([row('A',{contact:NOW-2*DAY})],1,NOW)[0].rows),'A');

// Redémarrages : le plus ancien d’abord, une date future ou absente ne compte pas comme récente.
rows=[...'ABCDEF'].map(n=>row(n));
let ext=wide({A:{boot:NOW-31*DAY},B:{boot:NOW-60*DAY},C:{boot:NOW-30*DAY},D:{boot:''},E:{boot:NOW+HOUR}});
r=restarts(rows,ext,30,NOW);assert.deepEqual([names(r.late),r.measured,r.unknown],['BA',3,3]);
assert.deepEqual(restarts(rows,null,30,NOW),{late:[],measured:0,unknown:6});
// Une identité partagée ne reçoit la mesure de personne.
r=restarts([row('A'),row('X',{uuid:'u-a'}),row('B')],ext,30,NOW);assert.deepEqual([names(r.late),r.unknown],['B',2]);

// Matériel : seuils, disque système, mémoire annoncée contre mémoire lue.
const c=(size,free,o={})=>({drives:[{name:'D:',size:GIB,free:0},{name:'C:',size:size*GIB,free:free*GIB}],memory:16*GIB,bios:'2025-01-01',measured:NOW-DAY,...o});
rows=[...'ABCDEFGH'].map(n=>row(n));
ext=wide({A:c(200,20),B:c(200,19),C:c(50,9),D:c(100,10,{memory:7.8*GIB}),E:c(100,50,{memory:3.9*GIB,bios:NOW-5*YEAR}),F:c(100,50,{memory:6*GIB,bios:NOW-5*YEAR+DAY}),G:{drives:[{name:'C:',size:null,free:null}],memory:null,bios:''}});
r=hardware(rows,ext,{},NOW);
assert.deepEqual([names(r.disk),names(r.memory),names(r.age),r.unknown],['BC','EF','E',{disk:2,memory:2,age:2}]);
assert.deepEqual([r.disk[0].source,r.disk[0].value/GIB,r.disk[0].percent,r.disk[0].measured],['Disque C:',19,9.5,NOW-DAY]);
assert.equal(names(hardware(rows,ext,{memoryGib:4},NOW).memory),'','3,9 Gio lus valent 4 Go installés');
assert.deepEqual(hardware(rows,ext,{diskPercent:0,diskGib:15},NOW).disk.map(x=>x.row.name).sort(),['C','D']);
assert.equal(names(hardware([row('A')],wide({A:{drives:[{name:'C:',size:100*GIB,free:90*GIB},{name:'E:',size:100*GIB,free:GIB,system:true}]}}),{},NOW).disk),'A','le disque système déclaré prime sur C:');
assert.equal(hardware([row('A')],wide({A:{bios:NOW+DAY}}),{},NOW).unknown.age,1);

rows=[row('A',{model:'Modèle 10'}),row('B',{model:'Modèle 9'}),row('C'),row('D',{model:'x'}),row('E',{model:'Modèle 9'})];
assert.equal(models([row('A',{model:'M'})],wide({A:{bios:'2031-01-01'}}),NOW)[0].dated,0,'une date de BIOS à venir n’est pas une date');
r=models(rows,wide({B:{model:'Modèle 9',memory:8*GIB,bios:'2020-06-01'},E:{memory:16*GIB,bios:'2024-06-01'},D:{model:'Modèle 10',memory:0}}));
assert.deepEqual(r.map(g=>[g.model,names(g.rows),g.memory.min&&g.memory.min/GIB,g.memory.max&&g.memory.max/GIB,g.memory.known,g.dated]),[['Modèle 9','BE',8,16,2,2],['Modèle 10','AD',null,null,0,0],['Non renseigné','C',null,null,0,0]]);
assert.ok(r[0].oldest<r[0].newest);

// Même machine sous deux noms.
const M='3C-52-82-11-22-33',N='3c:52:82:11:22:33';
rows=[row('A',{mac_addresses:M+', '+N}),row('B',{mac_addresses:'3c5282112233'}),row('C',{mac_addresses:'00:00:00:00:00:00, ff:ff:ff:ff:ff:ff, 02:11:22:33:44:55, 01:00:5e:00:00:01'}),row('D',{mac_addresses:'00-00-00-00-00-00,FF:FF:FF:FF:FF:FF,02:11:22:33:44:55,01:00:5e:00:00:01, 3c:52'}),row('E',{host:{mac_addresses:'3C:52:82:99:99:99'},mac_addresses:undefined}),row('F',{mac_addresses:'3c.5282.9999.99'})];
r=twins(rows,null,NOW);assert.deepEqual(r.mac.map(g=>[g.value,names(g.rows)]),[[N,'AB'],['3c:52:82:99:99:99','EF']]);assert.deepEqual([r.shared,r.serial],[[],[]]);
r=twins([...'ABCDEF'].map(n=>row(n,{mac_addresses:M})),null,NOW);assert.deepEqual([r.mac.length,r.shared.length,names(r.shared[0].rows)],[0,1,'ABCDEF'],'une station d’accueil commune est rendue à part');
assert.equal(twins([...'ABCDE'].map(n=>row(n,{mac_addresses:M})),null,NOW).mac.length,1);
r=twins([...'ABCD'].map(n=>row(n)),wide({A:{serial:'PF 0ab'},B:{serial:'pf0AB'},C:{serial:''},D:{serial:''}}),NOW);assert.deepEqual(r.serial.map(g=>names(g.rows)),['AB']);
const seen=(...ages)=>twins(ages.map((a,i)=>row('ABCDE'[i],{ip:'10.0.0.5',contact:a===null?null:NOW-a})),null,NOW).ip.map(g=>names(g.rows)).join('/');
for(const [ages,expected] of [[[0,HOUR],'BA'],[[0,HOUR+1],''],[[29.99*DAY,30*DAY+1],''],[[29.99*DAY,30*DAY],'BA'],[[0,null],''],[[0,2*HOUR,HOUR],'BCA'],[[0,5*HOUR,5.5*HOUR],'CB'],[[-DAY,-DAY],'']])assert.equal(seen(...ages),expected,JSON.stringify(ages));
for(const ip of ['0.0.0.0','127.0.0.1','169.254.1.1','224.0.0.1','::1','fe80::1','febf::1','::','texte','10.0.0.300','010.0.0.1'])assert.equal(twins([row('A',{ip}),row('B',{ip})],null,NOW).ip.length,0,ip);
for(const ip of ['10.0.0.1','192.0.2.1','2001:db8::1','169.253.1.1'])assert.equal(twins([row('A',{ip}),row('B',{ip:'8.8.8.8, '+ip})],null,NOW).ip.length,1,ip);

// Adresses inhabituelles pour leur site.
const site=(name,ips)=>ips.map((ip,i)=>row(name+i,{site:name,ip}));
const many=n=>Array.from({length:n},(_,i)=>'10.1.2.'+(i+1));
const odd=ips=>{const s=subnets(site('S',ips))[0];return [s.network,s.odd.map(x=>x.name).join()]};
assert.deepEqual(odd([...many(9),'10.9.9.9']),['10.1.2.0/24','S9']);
assert.deepEqual(odd([...many(4)]),[null,''],'quatre postes ne font pas une habitude');
assert.deepEqual(odd([...many(5)]),['10.1.2.0/24','']);
assert.deepEqual(odd([...many(6),'10.9.9.1','10.9.9.2','10.8.1.1','10.7.1.1']),['10.1.2.0/24','S8,S9'],'un deuxième réseau partagé reste habituel');
assert.deepEqual(odd([...many(5),'10.9.9.1','10.9.9.2','10.9.9.3','10.9.9.4']),[null,'']);
assert.deepEqual(odd([...many(9),'10.9.9.9, 10.1.2.77']),['10.1.2.0/24',''],'une seule bonne adresse suffit');
assert.deepEqual(odd([...many(9),'','fe80::1']),['10.1.2.0/24',''],'sans adresse, rien à dire');
assert.equal(subnets(site('',many(9)))[0].network,null);
assert.deepEqual(subnets([...site('B',['']),...site('',['']),...site('A',[''])]).map(s=>s.site),['A','B','Non renseigné']);

const fleet=Array.from({length:10000},(_,i)=>row('P'+i,{site:'S'+i%60,ip:'10.'+i%60+'.0.'+i%250,mac_addresses:'3c5282'+(i%9990).toString(16).padStart(6,'0'),contact:NOW-(i%50)*DAY}));
const big=new Map(fleet.map((f,i)=>[f.uuid.toLowerCase(),{serial:'SN'+i%9995,boot:NOW-(i%60)*DAY,bios:'2020-01-01',memory:8*GIB,model:'M'+i%30,drives:[{name:'C:',size:100*GIB,free:(i%100)*GIB}],measured:NOW}]));
for(const [name,run] of Object.entries({agents:()=>agents(fleet,'2.7.0.0'),silent:()=>silent(fleet,30,NOW),restarts:()=>restarts(fleet,big,30,NOW),hardware:()=>hardware(fleet,big,{},NOW),models:()=>models(fleet,big),twins:()=>twins(fleet,big,NOW),subnets:()=>subnets(fleet)})){
 under(600,run,name)
}
// Écart toléré, choisi dans « Seuils du parc ».
for(const [parts,late] of [[4,3],[3,2],[2,1]])assert.equal(agents(['2.6.1.9','2.6.0.1','2.5.9.9','2.6.1.17'].map(version=>({version})),'2.6.1.17',parts).late.length,late,String(parts));
console.log('Analyses OK · agents, silencieux, redémarrages, matériel, modèles, doublons, réseaux · 10 000 postes');
