'use strict';
const path=require('node:path'),assert=require('node:assert/strict');
global.window={};
require(path.resolve(__dirname,'../Rust/interface/mural.js'));
const {create,scale}=window.wxMural;
const HOUR=3600000;
const T0=new Date(2026,11,30,12,0).getTime();
const boards=[{id:'synthese',title:'Synthèse'},{id:'postes',title:'Postes'},{id:'alertes',title:'Alertes'}];

// 1. Défilement normal, passage et retour, minuteur remis à zéro.
{
 const m=create({boards,seconds:20,now:T0});
 assert.deepEqual(m.tick(T0),{index:0,board:boards[0],left:20,changed:false});
 assert.deepEqual(m.tick(T0+5000),{index:0,board:boards[0],left:15,changed:false});
 assert.deepEqual(m.tick(T0+20000),{index:1,board:boards[1],left:20,changed:true});
 assert.deepEqual(m.tick(T0+20000),{index:1,board:boards[1],left:20,changed:false});
 assert.deepEqual(m.next(T0+21000),{index:2,board:boards[2],left:20,changed:true});
 assert.deepEqual(m.next(T0+22000),{index:0,board:boards[0],left:20,changed:true});
 assert.deepEqual(m.previous(T0+23000),{index:2,board:boards[2],left:20,changed:true});
 assert.deepEqual(m.previous(T0+24000),{index:1,board:boards[1],left:20,changed:true});
 assert.deepEqual(m.next(T0+30000),{index:2,board:boards[2],left:20,changed:true});
 assert.equal(m.tick(T0+49999).left,1);
 assert.deepEqual(m.tick(T0+50000),{index:0,board:boards[0],left:20,changed:true});
}

// 2. Veille d’une heure : un seul pas, pas de rattrapage en masse.
{
 const m=create({boards,seconds:20,now:T0});
 assert.deepEqual(m.tick(T0+HOUR),{index:1,board:boards[1],left:20,changed:true});
 assert.deepEqual(m.tick(T0+HOUR),{index:1,board:boards[1],left:20,changed:false});
 assert.equal(m.tick(T0+HOUR+19999).left,1);
 assert.equal(m.tick(T0+HOUR+20000).index,2);
 const many=Array.from({length:10000},(_,i)=>({id:'b'+i,title:'Tableau '+i}));
 assert.equal(create({boards:many,seconds:20,now:T0}).tick(T0+HOUR).index,1);
}

// 2 bis. Une horloge remise en arrière repart pour une durée, sans figer ni sauter.
{
 const m=create({boards,seconds:20,now:T0});
 assert.deepEqual(m.tick(T0-HOUR),{index:0,board:boards[0],left:20,changed:false});
 assert.equal(m.tick(T0-HOUR+20000).index,1);
}

// 3. Pause garde le temps restant, reprise, pause et reprise sans effet.
{
 const m=create({boards,seconds:20,now:T0});
 assert.deepEqual(m.pause(T0+5000),{index:0,board:boards[0],left:15,changed:false});
 assert.deepEqual(m.pause(T0+6000),{index:0,board:boards[0],left:15,changed:false});
 assert.deepEqual(m.tick(T0+100000),{index:0,board:boards[0],left:15,changed:false});
 assert.deepEqual(m.resume(T0+100000),{index:0,board:boards[0],left:15,changed:false});
 assert.deepEqual(m.resume(T0+100001),{index:0,board:boards[0],left:15,changed:false});
 assert.equal(m.tick(T0+114999).left,1);
 assert.deepEqual(m.tick(T0+115000),{index:1,board:boards[1],left:20,changed:true});
}

// 4. Durée : défaut, bornes 5 et 600, refus hors bornes et mauvais type.
{
 const m=create({boards,now:T0});
 assert.equal(m.tick(T0).left,20);
 assert.equal(create({boards,seconds:5,now:T0}).tick(T0).left,5);
 assert.equal(create({boards,seconds:600,now:T0}).tick(T0).left,600);
 for(const bad of [4,601,0,-5,20.5,NaN,'20',null,Infinity]){
  assert.throws(()=>create({boards,seconds:bad,now:T0}),/Durée entre 5 et 600 secondes\./);
  assert.throws(()=>m.set(bad,T0),/Durée entre 5 et 600 secondes\./)
 }
 assert.equal(m.tick(T0+1000).left,19);
 assert.deepEqual(m.set(30,T0+2000),{index:0,board:boards[0],left:30,changed:false});
 assert.equal(m.tick(T0+31999).left,1);
 assert.equal(m.tick(T0+32000).index,1);
 const p=create({boards,seconds:20,now:T0});
 assert.equal(p.pause(T0+5000).left,15);
 assert.equal(p.set(10,T0+6000).left,10);
 assert.equal(p.tick(T0+100000).left,10);
 assert.equal(p.resume(T0+100000).left,10);
 assert.equal(p.tick(T0+109999).left,1);
 assert.equal(p.tick(T0+110000).index,1);
}

// 5. Un seul tableau et liste vide.
{
 assert.throws(()=>create({boards:[],now:T0}),/Au moins un tableau\./);
 assert.throws(()=>create({boards:null,now:T0}),/Au moins un tableau\./);
 assert.throws(()=>create({now:T0}),/Au moins un tableau\./);
 const one=create({boards:[boards[0]],seconds:20,now:T0});
 const only={index:0,board:boards[0],left:null,changed:false};
 assert.deepEqual(one.tick(T0+HOUR),only);
 assert.deepEqual(one.next(T0+HOUR),only);
 assert.deepEqual(one.previous(T0+HOUR),only);
 assert.deepEqual(one.pause(T0+HOUR),only);
 assert.deepEqual(one.resume(T0+HOUR),only);
 assert.deepEqual(one.set(600,T0+HOUR),only);
 assert.throws(()=>one.set(4,T0),/Durée entre 5 et 600 secondes\./);
}

// 8. Grille : les 36 combinaisons tiennent, cartes et police lisibles.
{
 for(const [width,height] of [[1920,1080],[3840,2160],[1366,768]])
  for(const count of [4,6,9,16]){
   const r=scale({width,height,count});
   assert.equal(r.fits,true,width+'×'+height+' · '+count);
   assert.ok(r.columns>=1&&r.rows>=1&&r.columns*r.rows>=count);
   assert.ok(r.cardWidth>=240&&r.cardHeight>=160);
   assert.ok(r.columns*r.cardWidth<=width&&r.rows*r.cardHeight<=height);
   assert.ok(r.fontSize>=40&&r.fontSize<=96);
  }
 assert.deepEqual(scale({width:1920,height:1080,count:4}),{columns:2,rows:2,cardWidth:960,cardHeight:540,fontSize:96,fits:true});
 assert.deepEqual(scale({width:1366,height:768,count:16}),{columns:4,rows:4,cardWidth:341,cardHeight:192,fontSize:48,fits:true});
 assert.deepEqual(scale({width:1920,height:1080,count:16}),{columns:6,rows:3,cardWidth:320,cardHeight:360,fontSize:80,fits:true});
 assert.deepEqual(scale({width:3840,height:2160,count:9}),{columns:5,rows:2,cardWidth:768,cardHeight:1080,fontSize:96,fits:true});
 assert.ok(scale({width:3840,height:2160,count:16}).fontSize>scale({width:1920,height:1080,count:16}).fontSize);
}

// 9. Grille : ne tient pas, entrées invalides et dix mille cartes.
{
 assert.equal(scale({width:800,height:600,count:16}).fits,false);
 assert.equal(scale({width:1366,height:768,count:100}).fits,false);
 assert.equal(scale({width:200,height:100,count:1}).fits,false);
 assert.equal(scale({width:1920,height:1080,count:10000}).fits,false);
 const zero={columns:0,rows:0,cardWidth:0,cardHeight:0,fontSize:0,fits:false};
 for(const input of [{width:1920,height:1080,count:0},{width:1920,height:1080,count:-1},{width:1920,height:1080,count:1.5},{width:1920,height:1080,count:'4'},{width:1920,height:1080},{width:0,height:1080,count:4},{width:1920,height:-1,count:4},{width:NaN,height:1080,count:4},{}])assert.deepEqual(scale(input),zero);
 assert.deepEqual(scale(),zero);
}

// 10. Contrat du module et cas simples.
{
 assert.deepEqual(Object.keys(window.wxMural),['create','scale']);
 assert.ok(Object.isFrozen(window.wxMural));
 assert.ok(Object.isFrozen(create({boards,seconds:20,now:T0})));
 assert.deepEqual(scale({width:1920,height:1080,count:1}),{columns:1,rows:1,cardWidth:1920,cardHeight:1080,fontSize:96,fits:true});
 assert.deepEqual(scale({width:1366,height:768,count:1}),{columns:1,rows:1,cardWidth:1366,cardHeight:768,fontSize:96,fits:true});
}
console.log('Mural OK · défilement, pause, horloge et grille');
