'use strict';
// Contrôle d’une présentation avant de la projeter ou de l’exporter, sur des données fictives.
const assert=require('node:assert/strict');
global.window={};require('../Rust/interface/avant.js');
const {check,withoutEmpty}=window.wxAvant;
const NOW=Date.parse('2026-12-30T18:00:00Z'),HOUR=3600e3,fresh={readAt:NOW-HOUR,now:NOW};
const freeze=v=>{if(v&&typeof v==='object'){Object.freeze(v);Object.values(v).forEach(freeze)}return v};
const w=(id,o={})=>({id,title:'Erreurs '+id,type:'number',value:10,caption:'sur 2 844 postes',rows:[],raw:false,...o});
const slide=(title,...ids)=>({title,items:ids.map(id=>({id,x:0,y:0,w:5,h:3}))});
const run=(widgets,slides,options=fresh)=>check(freeze({widgets,slides}),options),keys=l=>l.map(x=>x.key);

// Diapo vide, widget absent, sans source ou sans donnée : chaque ligne nomme sa diapo et son widget.
const found=run([w('w1'),w('w2',{value:null}),w('w3',{type:'bar'})],[slide('Vue','w1','w9'),slide(''),slide('Sites','w2','w3')]);
assert.deepEqual(found.map(x=>[x.key,x.slide,x.widget,x.text]),[['missing',0,'w9','Diapo 1 « Vue » · Widget : absent du tableau.'],['empty',1,null,'Diapo 2 : vide.'],
 ['unread',2,'w2','Diapo 3 « Sites » · Erreurs w2 : source indisponible.'],['blank',2,'w3','Diapo 3 « Sites » · Erreurs w3 : aucune donnée.']]);
assert.deepEqual(run([w('w1')],[slide('Vue','w1')]),[]);
// Une page de texte ou une carte sans widget n’est vide que si l’appelant le dit.
assert.deepEqual(keys(run([],[{title:'Mot',items:[],text:'Bonjour'},{title:'Mot',items:[],text:''}],{...fresh,empty:s=>!s.items.length&&!s.text})),['empty']);

// Petits effectifs : de un à quatre, jamais zéro, jamais une mesure indépendante. La part en légende ne change rien.
const few=o=>keys(run([w('w1',o)],[slide('Vue','w1')])).join();
for(const [o,said] of [[{value:0},''],[{value:1},'few'],[{value:4},'few'],[{value:5},''],[{value:3,caption:'7,1 % du périmètre'},'few'],[{value:3,raw:true},''],[{value:43,rows:[{label:'Vega',value:3}]},''],
 [{type:'bar',value:20,rows:[{label:'Lyra',value:18},{label:'Vega',value:2}]},'few'],[{type:'bar',value:20,rows:[{label:'Lyra',value:20},{label:'Vega',value:0}]},'']])assert.equal(few(o),said,JSON.stringify(o));
assert.equal(keys(run([w('w1',{value:3})],[slide('Vue','w1')],{...fresh,small:3})).join(),'');
assert.deepEqual(run([w('w1',{value:2})],[slide('A','w1'),slide('B','w1')]).map(x=>[x.slide,x.level]),[[0,'info'],[1,'info']],'Un défaut se dit sur chaque diapo');

// Relevé et composition.
assert.deepEqual(keys(run([],[],{readAt:NOW-24*HOUR,now:NOW})),[]);assert.deepEqual(keys(run([],[],{readAt:NOW-24*HOUR-1,now:NOW,dirty:true})),['old','unsaved']);
assert.match(run([],[],{readAt:NOW-3*HOUR,now:NOW,maxAge:2*HOUR})[0].text,/plus de 2 heures/);for(const readAt of [undefined,NaN,'30/12/2026'])assert.deepEqual(keys(run([],[],{readAt,now:NOW})),['undated']);

// Retrait des diapos vides en une fois.
const deck=freeze([slide('Vide'),slide('Vue','w1'),slide('Vide'),slide('Sites','w2')]);
assert.deepEqual([withoutEmpty(deck).slides.map(s=>s.title),withoutEmpty(deck).removed,deck.length],[['Vue','Sites'],2,4]);
assert.deepEqual([withoutEmpty([slide('A'),slide('B')]).slides.map(s=>s.title),withoutEmpty([slide('A'),slide('B')]).removed],[['A'],1]);assert.deepEqual(withoutEmpty([]),{slides:[],removed:0});
console.log('Avant de présenter OK · diapos vides, sources, petits effectifs, âge du relevé et composition');
