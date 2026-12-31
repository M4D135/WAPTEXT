'use strict';
// Node seul : un correctif Windows dans tout le parc, sur des relevés fictifs.
const assert=require('node:assert/strict');
global.window={};require('../Rust/interface/correctifs.js');
const {list,find,state,detail,states}=window.wxCorrectifs,DAY=864e5,NOW=Date.parse('2026-12-31T08:00:00Z');
const row=(uuid,kb,status,title='Mise à jour cumulative 2026-12')=>Object.freeze({uuid,kb,status,title});

// États : mêmes mots que la fiche, un texte inconnu ne dit ni installé ni manquant.
for(const [text,want] of [['OK','installed'],['INSTALLED','installed'],['Installée','installed'],['MISSING','missing'],['PENDING','missing'],['DOWNLOADED','missing'],['Non installée','missing'],
 ['PENDING_REBOOT','reboot'],['FORBIDDEN','refused'],['DISCARDED','refused'],['Écartée','refused'],['ERROR','error'],['BIDULE','other'],['','other'],[null,'other'],[undefined,'other'],[{},'other']])assert.equal(state(text),want,String(text));

// Liste : une ligne par correctif, un poste compté une fois avec son état le moins favorable.
const rows=[row('u1','KB5062553','OK'),row('u1','5062553','MISSING'),row('u2','kb 5062553','MISSING','Autre titre'),row('u3','KB5062553','PENDING_REBOOT'),row('','KB5062553','OK'),row('','KB5062553','OK'),
 row('u1','KB0005001','OK','Outil de suppression'),row('u2','KB5001','ERROR','Outil de suppression'),row('u3','sans numéro','MISSING'),null,'x',row('u1','KB12345678901234','OK')];
const got=list(rows);
assert.deepEqual(got.map(r=>r.kb),['KB5062553','KB5001']);
assert.deepEqual(got[0].counts,{error:0,missing:2,refused:0,other:0,reboot:1,installed:2});
assert.deepEqual([got[0].title,got[0].titles],['Mise à jour cumulative 2026-12',['Mise à jour cumulative 2026-12','Autre titre']]);
assert.deepEqual([got[1].counts.error,got[1].counts.installed],[1,1]);
assert.deepEqual(list([row('a','KB2','OK'),row('a','KB10','OK'),row('a','KB1','ERROR')]).map(r=>r.kb),['KB1','KB2','KB10'],'À égalité de manquants, les erreurs puis le numéro');
for(const vide of [[],null,'x'])assert.deepEqual(list(vide),[]);

// Recherche par numéro ou par mots du titre, sans accent.
for(const text of ['5062553','KB5062553',' kb5062553 ',5062553])assert.deepEqual(find(got,text).map(r=>r.kb),['KB5062553'],String(text));
assert.deepEqual(find(got,'cumulative mise').map(r=>r.kb),['KB5062553']);assert.deepEqual(find(got,'autre').map(r=>r.kb),['KB5062553'],'Les titres rares se cherchent aussi');
assert.deepEqual(find(got,'506'),[],'Un début de numéro n’est pas ce correctif');
for(const text of ['',' ',null])assert.deepEqual(find(got,text),[]);assert.deepEqual(find(null,'kb1'),[]);

// Détail : chaque poste rangé une fois. Lu sans ligne : non proposé. Non lu : inconnu.
const h=(uuid,name)=>Object.freeze({uuid,name}),hosts=[h('u1','PC-1'),h('u2','PC-2'),h('u3','PC-3'),h('u4','PC-4'),h('u5','PC-5'),h('dd','PC-6'),h('dd','PC-7'),h('','PC-8')];
const read=new Set(['u1','u2','u3','u4','dd']),at=new Map([['u1',NOW-DAY],['u2',NOW-31*DAY],['u3','2026-12-30T08:00:00Z'],['u5',NOW-90*DAY]]);
const lignes=[...rows,row('dd','KB5062553','OK'),row('perdu','KB5062553','MISSING')];
const d=detail('5062553',lignes,hosts,read,at,{now:NOW}),noms=key=>d[key].map(x=>x.name);
assert.deepEqual([noms('missing'),noms('reboot'),noms('installed'),noms('notApplicable'),noms('unread'),noms('unsafe')],[['PC-1','PC-2'],['PC-3'],[],['PC-4'],['PC-5'],['PC-6','PC-7','PC-8']]);
assert.deepEqual(noms('old'),['PC-2','PC-4'],'Trop ancien, ou lu sans date');
assert.equal([...states,'notApplicable','unread','unsafe'].reduce((n,k)=>n+d[k].length,0),hosts.length,'Chaque poste une seule fois');
assert.equal(d.missing[0],hosts[0]);assert.equal(d.rows.get(hosts[0]),rows[1],'La ligne retenue est la moins favorable');
assert.deepEqual(d.stray.map(r=>r.uuid),['','','dd','perdu'],'Une ligne sans poste sûr reste visible à part');
assert.deepEqual(detail('5062553',lignes,hosts,read,at,{now:NOW,days:60}).old.map(x=>x.name),['PC-4']);
assert.equal(detail('sans numéro',lignes,hosts,read,at,{now:NOW}).missing.length,0);
const vide=detail('KB1',null,null,null,null,{now:NOW});assert.deepEqual([vide.missing,vide.unread,vide.old],[[],[],[]]);

// Un grand parc : 5 000 postes, 60 correctifs chacun.
const big=[];for(let i=0;i<300000;i++)big.push({uuid:'u'+(i%5000),kb:'KB'+(5000000+i%60),status:i%7?'OK':'MISSING',title:'Correctif '+i%60});
const parc=Array.from({length:5000},(_,i)=>({uuid:'u'+i})),lus=new Set(parc.map(x=>x.uuid));
require('./mesure.js').under(1200,()=>{list(big);detail('KB5000001',big,parc,lus,new Map(),{now:NOW})},'300 000 lignes de correctifs');
console.log('Correctifs OK · états, liste, recherche, détail par poste');
