'use strict';
// Versions, différences et brouillon d’un tableau de Supervision fictif.
const assert=require('node:assert/strict');
global.window={};require('../Rust/interface/versions.js');
const {diff,problems,draft}=window.wxVersions;
const freeze=v=>{if(v&&typeof v==='object'){Object.freeze(v);Object.values(v).forEach(freeze)}return v};
const w=(id,o={})=>({id,metric:'total',title:'Titre '+id,section:'Chiffres clés',type:'number',size:'compact',filter:'all',limit:6,threshold:null,...o});
const slide=(title,...ids)=>({title,items:ids.map((id,x)=>({id,x,y:0,w:2,h:1}))});
const board=(o={})=>({id:'b1',title:'Vue d’ensemble',widgets:[w('w1'),w('w2')],slides:[],...o});

// Différences : du tableau affiché vers la version choisie, avec les mots de l’éditeur.
const words={type:{number:'Chiffre clé',bar:'Barres'},filter:{all:'Tout le parc',error:'En erreur'}},read=(k,v)=>words[k]?.[v]??v;
assert.deepEqual(diff(board(),board()),[]);
assert.deepEqual(diff(freeze(board()),freeze(board({title:'Lundi',widgets:[w('w2',{title:'Erreurs',section:'',type:'bar',filter:'error',limit:10,threshold:5}),w('w3')]})),read),[
 'Nom du tableau : Lundi (avant : Vue d’ensemble)','« Titre w2 » · titre : Erreurs (avant : Titre w2)','« Titre w2 » · section : – (avant : Chiffres clés)','« Titre w2 » · forme : Barres (avant : Chiffre clé)',
 '« Titre w2 » · périmètre : En erreur (avant : Tout le parc)','« Titre w2 » · nombre de lignes : 10 (avant : 6)','« Titre w2 » · seuil : 5 (avant : –)','Widget ajouté : « Titre w3 »','Widget retiré : « Titre w1 »']);
assert.deepEqual(diff(board({widgets:[w('w1'),w('w2'),w('w3')]}),board({widgets:[w('w2'),w('w1')]})),['Widget retiré : « Titre w3 »','Ordre des widgets modifié']);
assert.deepEqual(diff(board({widgets:[w('w1',{threshold:0})]}),board({widgets:[w('w1')]})),['« Titre w1 » · seuil : – (avant : 0)'],'Zéro est un seuil');
const vues=(...slides)=>board({slides});
assert.deepEqual(diff(vues(slide('Vue','w1'),slide('Fin','w2')),vues(slide('Vue','w1','w2'),slide('Sites','w1'))),['Diapo modifiée : « Vue »','Diapo ajoutée : « Sites »','Diapo retirée : « Fin »']);
assert.deepEqual(diff(vues(slide('A','w1'),slide('B','w2')),vues(slide('B','w2'),slide('A','w1'))),['Ordre des diapos modifié']);
assert.deepEqual(diff(vues(slide('A','w1'),slide('A','w2')),vues(slide('A','w1'))),['Diapo retirée : « A »'],'Deux diapos de même titre restent deux diapos');

// Une version qui vise un indicateur disparu se refuse avec le motif.
const known=new Set(['total']);assert.deepEqual(problems(board({slides:[slide('Vue','w1')]}),known),[]);
assert.deepEqual(problems(board({widgets:[w('w1',{metric:'report-9'}),w('w1')],slides:[slide('Vue','w1','w9')]}),known),['Indicateur indisponible : « Titre w1 »','Widget en double : « Titre w1 »','Diapo « Vue » : un widget placé n’existe plus']);

// Les éléments libres de la version 2 ne désignent pas des widgets. Un vrai placement perdu reste bloquant.
const richer={title:'Bilan',items:[{kind:'text',id:'text1',title:'Résumé',text:'Fictif',x:0,y:0,w:40,h:50},
 {kind:'map',id:'map1',x:40,y:0,w:60,h:50},{id:'w1',x:0,y:50,w:100,h:50}]};
assert.deepEqual(problems(vues(richer),known),[]);
assert.equal(problems(vues({...richer,items:[...richer.items,{id:'absent',x:0,y:0,w:5,h:5}]}),known).length,1);
// Chaque changement seul permet de rétablir la version. L’aperçu ne copie ni la note ni les critères.
assert.deepEqual(diff(vues(richer),vues({...richer,notes:'Note privée'})),['Notes de l’orateur modifiées · « Bilan »']);
for(const [label,before,after] of [
 ['Note du widget modifiée',{},{note:'Note privée'}],
 ['Règle de seuil modifiée',{threshold:5},{threshold:5,rule:{by:'site',kind:'percent'}}],
 ['Conditions modifiées',{metric:'rule',when:{all:[{field:'status',op:'is',value:'error'}],split:''}},{metric:'rule',when:{all:[{field:'status',op:'is',value:'ok'}],split:''}}],
 ['Paquet attendu modifié',{metric:'conf-package',package:{name:'demo',version:'1',exact:false}},{metric:'conf-package',package:{name:'demo',version:'1',exact:true}}]
]){
 const prev=board({widgets:[w('w1',before)]}),next=board({widgets:[w('w1',after)]});
 assert.deepEqual(diff(prev,next),[label+' · « Titre w1 »']);
 assert.deepEqual(diff(next,prev),[label+' · « Titre w1 »']);
 assert.deepEqual(diff(next,structuredClone(next)),[])
}

// Brouillon : même tableau, vraiment différent, même relevé.
const kept={board:board({title:'Essai'}),stamp:'30/12/2026 08:00'};
assert.equal(draft(null,board(),kept.stamp),null);assert.equal(draft(kept,board({id:'b2'}),kept.stamp),null);assert.equal(draft(kept,board({title:'Essai'}),kept.stamp),null);
assert.deepEqual(draft(kept,board(),kept.stamp),{stamp:kept.stamp,refused:''});assert.match(draft(kept,board(),'31/12/2026 08:00').refused,/relu depuis/);
console.log('Versions OK · différences lisibles, version incompatible et brouillon');
