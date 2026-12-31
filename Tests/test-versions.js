'use strict';
// Versions, différences et brouillon d’un tableau de Supervision fictif.
const assert=require('node:assert/strict');
global.window={};require('../Rust/interface/versions.js');
const {push,diff,problems,draft}=window.wxVersions;
const freeze=v=>{if(v&&typeof v==='object'){Object.freeze(v);Object.values(v).forEach(freeze)}return v};
const w=(id,o={})=>({id,metric:'total',title:'Titre '+id,section:'Chiffres clés',type:'number',size:'compact',filter:'all',limit:6,threshold:null,...o});
const slide=(title,...ids)=>({title,items:ids.map((id,x)=>({id,x,y:0,w:2,h:1}))});
const board=(o={})=>({id:'b1',title:'Vue d’ensemble',widgets:[w('w1'),w('w2')],slides:[],...o});

// Cinq versions par tableau, la plus récente d’abord, sans rien partager avec le tableau affiché.
let list=[];const live=board();
list=push(list,live,1);assert.equal(push(list,board(),2),list,'Identique : rien ne s’ajoute');
assert.equal(push(list,Object.fromEntries(Object.entries(board()).reverse()),2),list,'L’ordre des champs ne fait pas une version');
live.widgets[0].title='Changé';assert.equal(list[0].board.widgets[0].title,'Titre w1');
list=push(list,board({id:'b2'}),2);
for(let i=3;i<10;i++)list=push(list,board({title:'Version '+i}),i);
assert.deepEqual(list.filter(v=>v.board.id==='b1').map(v=>v.at),[9,8,7,6,5]);assert.deepEqual(list.filter(v=>v.board.id==='b2').map(v=>v.at),[2]);
// Revenir à une version plus ancienne reste un enregistrement daté.
assert.equal(push(list,board({title:'Version 7'}),10)[0].at,10);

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

// Brouillon : même tableau, vraiment différent, même relevé.
const kept={board:board({title:'Essai'}),stamp:'30/12/2026 08:00'};
assert.equal(draft(null,board(),kept.stamp),null);assert.equal(draft(kept,board({id:'b2'}),kept.stamp),null);assert.equal(draft(kept,board({title:'Essai'}),kept.stamp),null);
assert.deepEqual(draft(kept,board(),kept.stamp),{stamp:kept.stamp,refused:''});assert.match(draft(kept,board(),'31/12/2026 08:00').refused,/relu depuis/);
console.log('Versions OK · cinq par tableau, différences lisibles, version incompatible et brouillon');
