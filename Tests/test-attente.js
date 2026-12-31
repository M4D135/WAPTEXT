'use strict';
// File d’un poste probablement figée : règles pures, vérifiées avec Node seul sur des relevés fictifs.
const path=require('node:path'),assert=require('node:assert/strict');
global.window={};
require(path.resolve(__dirname,'../Rust/interface/attente.js'));
const {read,checklist}=window.wxAttente;
const NOW=Date.parse('2026-12-30T18:00:00Z'),MIN=60000,HOUR=60*MIN,DAY=24*HOUR;
const deep=v=>{if(v&&typeof v==='object'){Object.values(v).forEach(deep);Object.freeze(v)}return v};
const task=(more={})=>({id:7,kind:'Installation',package:'lab-a',progress:40,created:'2026-12-30T17:58:00',started:'2026-12-30T17:59:00Z',finished:null,journal:null,...more});
const file=(ago,running=task(),pending=[],more={})=>deep({uuid:'u-1',at:NOW-ago,running,pending,errors:[],done:[],cancelled:[],counts:{pending:pending.length},truncated:false,...more});
const go=(mark,current,options)=>read(mark,current,{now:NOW,...options});
const state=(...a)=>go(...a).state;

for(const bad of [null,undefined,{},{uuid:'u-1',at:NOW},{uuid:'u-1',pending:[],at:NaN}])assert.deepEqual([state(null,bad),go(null,bad).certain,go(null,bad).unpublished],['unknown',false,0]);
assert.equal(state(null,file(0,null)),'empty');

// Même tâche, sans progrès : gelée à partir de dix minutes entre deux lectures de ce PC.
const start=file(10*MIN),now=file(0);
let r=go(start,now);
assert.deepEqual([r.state,r.title,r.detail,r.certain],['frozen','File gelée probable','Installation · lab-a : aucun progrès observé depuis 10 min.',true]);
assert.equal(state(file(10*MIN-1),now),'busy');assert.equal(state(file(5*MIN),now,{stall:5}),'frozen');
assert.equal(r.task,now.running);assert.equal(r.mark,start,'le premier relevé immobile reste la référence');
// Le même suivi toutes les minutes : la durée ne repart pas de zéro à chaque lecture.
let mark=null;const seen=[];
for(let i=12;i>=0;i--){const x=read(mark,file(i*MIN),{now:NOW-i*MIN});mark=x.mark;seen.push(x.state)}
assert.deepEqual([seen.slice(0,10).every(s=>s==='busy'),seen.slice(10)],[true,['frozen','frozen','frozen']]);
// Tout mouvement remet la durée à zéro : progression, même en baisse, journal, ligne masquée, autre tâche.
const journal=(lines,omitted=0)=>({journal:{lines,omitted,truncated:false}});
for(const [a,b] of [[{},{progress:41}],[{},{progress:39}],[{progress:null},{progress:0}],[journal(['a']),journal(['a','b'])],[journal([],3),journal([],4)],[{},journal([],1)],[{},{id:8}],[{},{created:'2026-12-30T17:59:30'}]]){
 r=go(file(HOUR,task(a)),file(0,task(b)));assert.equal(r.state,'busy',JSON.stringify(b));assert.equal(r.mark.at,NOW)
}
assert.match(go(start,file(0,task({progress:41}))).detail,/avance\.$/);
// Le relevé d’un autre poste ne sert pas de référence.
assert.equal(state({...file(HOUR),uuid:'u-2'},now),'busy');

// Première lecture : l’âge ne compte que si la date porte un fuseau.
const since=(started,options)=>go(null,file(0,task({started})),options);
assert.deepEqual(['2026-12-30T17:30:00Z','2026-12-30T17:30:01Z','2026-12-30T18:30:00+01:00','2026-12-30T18:30:00+0100'].map(s=>since(s).state),['frozen','busy','frozen','frozen']);
assert.equal(since('2026-12-30T17:20:00Z').detail,'Installation · lab-a : en cours depuis 40 min.');assert.equal(since('2026-12-30T17:20:00Z',{minutes:60}).state,'busy');
for(const vague of ['2026-12-30T10:00:00','2026-12-30T19:00:00Z',null,'']){r=since(vague);assert.deepEqual([r.state,r.certain],['busy',false],String(vague));assert.match(r.detail,/non vérifiable/)}
assert.deepEqual([since('2026-12-30T18:00:00Z').certain,since('2026-12-30T18:00:00Z').detail],[true,'Installation · lab-a : en cours depuis moins d’une minute.']);
for(const [started,want] of [['2026-12-30T17:00:00Z','1 h'],['2026-12-30T17:01:00Z','59 min'],['2026-12-28T18:00:00Z','2 jours'],['2026-12-28T18:00:01Z','47 h']])assert.ok(since(started).detail.endsWith('depuis '+want+'.'),want);
// Une tâche ancienne qui avance n’est pas gelée.
assert.equal(state(file(MIN,task({started:'2026-12-30T10:00:00Z',progress:10})),file(0,task({started:'2026-12-30T10:00:00Z',progress:20}))),'busy');

// Rien en cours : une file qui attend sans démarrer finit par se signaler.
const wait=ago=>file(ago,null,[task({id:9,progress:null}),task({id:10})]);
r=go(null,wait(0));assert.deepEqual([r.state,r.detail],['waiting','2 tâches en attente, aucune en cours.']);
r=go(wait(12*MIN),wait(0));assert.deepEqual([r.state,r.title,r.detail],['frozen','File bloquée probable','2 tâches en attente, aucune en cours depuis 12 min.']);
assert.deepEqual([state(wait(10*MIN),wait(0)),state(wait(10*MIN-1),wait(0))],['frozen','waiting']);
assert.equal(state(file(HOUR,task(),[task({id:9})]),file(0,null,[task({id:9})])),'waiting','une tâche vient de finir');
assert.equal(state(null,{...file(0,null,[task()]),counts:{pending:350}}),'waiting');assert.match(go(null,{...file(0,null,[task()]),counts:{pending:1}}).detail,/^1 tâche en attente/);

// Journal présent mais entièrement masqué : compté à part, jamais comme un journal vide.
assert.equal(go(null,file(0,task(journal([],2)),[task(journal(['ok'])),task()],{errors:[task(journal([],1))]})).unpublished,2);
// Aucun texte ne propose de vider, purger ou annuler.
for(const x of [go(start,now),go(wait(HOUR),wait(0)),since('2026-12-29T10:00:00Z')])assert.doesNotMatch(x.title+x.detail,/purg|vide[rz]|annul|supprim/i);
assert.match(since('2026-12-29T10:00:00Z').detail,/depuis 32 h/);assert.match(since('2026-12-20T10:00:00Z').detail,/depuis 10 jours/);

const show=o=>checklist({now:NOW,...o}).map(x=>x.state+' '+x.text);
assert.deepEqual(checklist().map(x=>x.key),['reachable','contact','service','file','catalog','client']);
assert.deepEqual(show({}),['unknown Non lu','unknown Inconnu','unknown Non lu','unknown Non lue','unknown Non lu','unknown Non vérifié']);
assert.deepEqual(show({reachable:true,contact:NOW-3*HOUR,service:true,file:true,catalog:true,client:true}),['ok Joignable','ok Il y a 3 h','ok Démarré','ok Lue','ok Présent','ok Prêt']);
assert.deepEqual(show({reachable:false,contact:NOW-DAY,service:false,file:false,catalog:false,client:false}),['no Hors ligne','no Il y a 24 h','no Arrêté','unknown Non lue','no Absent','no Absent ou incomplet']);
assert.deepEqual([NOW+10*MIN,NOW+10*MIN+1,NaN].map(contact=>show({contact})[1]),['ok Il y a moins d’une minute','unknown Date dans le futur','unknown Inconnu']);
console.log('File bloquée OK · progrès, âge, attente, extraits masqués et vérifications');
