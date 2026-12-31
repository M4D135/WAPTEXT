'use strict';
process.env.TZ='Europe/Paris';
// Node seul : la règle de passage, sur des fiches fictives.
const path=require('node:path'),assert=require('node:assert/strict');
global.window={};
require(path.resolve(__dirname,'..','Rust','interface','passage.js'));
const {check,verdict,open,retry}=window.wxPassage;
const HOUR=3600000;
const freeze=v=>{if(v&&typeof v==='object'){Object.values(v).forEach(freeze);Object.freeze(v)}return v};
const SENT=new Date(2026,10,2,10,0).getTime(),NOW=SENT+HOUR;
const row=(over={})=>({host:{name:'PC-01',uuid:'uuid-pc-01'},state:'verified',seen:'2.6.1.17765',audit:'OK',auditAt:SENT+HOUR,tries:0,...over});
const rule=(over={})=>({audit:true,limit:50,window:null,...over});
const wave=(rows,r=rule())=>verdict(rows,r,{sentAt:SENT,now:NOW});
const only=(r,ru=rule())=>wave([r],ru).rows[0];
const at=(y,m,d,h=0,mi=0)=>new Date(y,m-1,d,h,mi).getTime();

assert.deepEqual(check(rule()),{ok:true,errors:[]});
assert.equal(check({audit:false,limit:0,window:null}).ok,true);
assert.equal(check({audit:true,limit:100,window:{from:'22:00',to:'06:00',days:[5]}}).ok,true);
assert.equal(check({audit:true,limit:50,window:{from:'08:00',to:'18:00',days:[1,2,3,4,5,6,7]}}).ok,true);
assert.equal(check({audit:true,limit:50}).ok,true);
for(const limit of [-1,101,1.5,'50',NaN,undefined,null])assert.equal(check({audit:true,limit,window:null}).ok,false,String(limit));
for(const audit of [1,'true',undefined,null])assert.equal(check({audit,limit:50,window:null}).ok,false,String(audit));
for(const [from,to,days] of [['24:00','18:00',[1]],['12:60','18:00',[1]],['9:00','18:00',[1]],['08:00','08:00',[1]],['08:00','18:00',[]],['08:00','18:00',[0]],['08:00','18:00',[8]],['08:00','18:00',[1.5]],['08:00','18:00',['1']],['08:00','18:00',null],['08:00','18:00','lundi'],[null,'18:00',[1]],['08:00',undefined,[1]]])assert.equal(check({audit:true,limit:50,window:{from,to,days}}).ok,false,from+' '+to+' '+days);
assert.equal(check(null).ok,false);
assert.equal(check(undefined).ok,false);
assert.equal(check('x').ok,false);
// Ces textes s’affichent : aucun nom de champ, aucun mot anglais.
for(const bad of [null,{},rule({limit:101}),rule({window:{}}),rule({window:'x'}),rule({window:{from:'08:00',to:'08:00',days:[]}})])for(const text of check(bad).errors){assert.match(text,/^[A-ZÀ-Ý].*\.$/);assert.doesNotMatch(text,/\b(audit doit|limit|from|to|days|window)\b/)}
assert.ok(check({}).errors.length>=2);
assert.equal(check(freeze(rule({window:{from:'08:00',to:'18:00',days:[1]}}))).ok,true);

// Classification : l’audit ne valide que s’il est postérieur à l’envoi.
assert.deepEqual([only(row()).result,only(row()).text],['ok','Vérifié']);
assert.equal(only(row({audit:'ERROR',auditAt:null}),rule({audit:false})).result,'ok');
assert.equal(only(row({audit:'',auditAt:null}),rule({audit:false})).result,'ok');
assert.deepEqual([only(row({auditAt:SENT})).result,only(row({auditAt:SENT})).text],['pending','Audit antérieur à l’envoi']);
assert.equal(only(row({auditAt:SENT-1})).text,'Audit antérieur à l’envoi');
assert.equal(only(row({auditAt:null})).result,'pending');
assert.equal(only(row({auditAt:undefined})).result,'pending');
assert.equal(only(row({auditAt:'demain'})).result,'pending');
assert.equal(only(row({auditAt:SENT+1})).result,'ok');
assert.equal(only(row({audit:'ERROR'})).result,'error');
assert.equal(only(row({audit:'WARNING'})).result,'error');
assert.equal(only(row({audit:'ERROR',auditAt:SENT-1})).result,'pending');
assert.equal(only(row({audit:'WARNING',auditAt:null})).result,'pending');
assert.equal(only(row({audit:''})).text,'Audit manquant');
assert.equal(only(row({audit:'BIZARRE'})).result,'pending');
assert.equal(only(row({state:'sent',audit:'ERROR'})).result,'pending');
assert.equal(only(row({state:'sent',audit:'OK'})).result,'pending');
for(const [state,result] of [['failed','error'],['blocked','error'],['unknown','unknown'],['planned','pending'],['ready','pending'],['sent','pending'],['skipped','pending'],['bizarre','pending']])assert.equal(only(row({state})).result,result,state);
assert.equal(only(row({state:'failed'})).text,'Échec');
assert.equal(only(row({state:'blocked'})).text,'Bloqué');
assert.equal(only(row({state:'unknown'})).text,'Inconnu');
assert.equal(only(row({state:'planned'})).text,'Non envoyé');
assert.equal(only(row({state:'ready'})).text,'Prêt à envoyer');
assert.equal(only(row({state:'sent'})).text,'En attente de vérification');
assert.equal(only(row({state:'skipped'})).text,'Non envoyé');
assert.equal(only(row({state:'failed',tries:2})).text,'À relire avant tout nouvel essai');
assert.equal(only(row({state:'failed',tries:1})).text,'Échec');
assert.equal(only(row({state:'blocked',tries:3})).text,'À relire avant tout nouvel essai');
assert.equal(only(row({tries:2})).text,'Vérifié');
assert.equal(only(row({state:'unknown',tries:2})).text,'Inconnu');
assert.equal(only(row({state:'failed',tries:'2'})).text,'Échec');

// Décision : go, decide, stop et wait.
const allOk=wave([row(),row(),row()]);
assert.deepEqual([allOk.state,allOk.decision,allOk.share],['go','go',0]);
assert.deepEqual(allOk.counts,{ok:3,error:0,pending:0,unknown:0,total:3});
assert.deepEqual(wave([]),{state:'wait',rows:[],counts:{ok:0,error:0,pending:0,unknown:0,total:0},share:0,decision:null});
const decide=wave([row(),row(),row(),row({state:'failed'})],rule({limit:50}));
assert.deepEqual([decide.state,decide.decision,decide.share],['decide',null,25]);
assert.deepEqual(decide.counts,{ok:3,error:1,pending:0,unknown:0,total:4});
assert.equal(wave([row(),row({state:'failed'})],rule({limit:50})).state,'decide');
assert.equal(wave([row(),row({state:'failed'})],rule({limit:49})).state,'stop');
assert.equal(wave([row(),row({state:'failed'})],rule({limit:49})).decision,'stop');
assert.equal(wave([row({state:'failed'}),row({state:'sent'})],rule({limit:25})).state,'stop');
assert.equal(wave([row(),row({state:'sent'})]).state,'wait');
assert.equal(wave([row({state:'failed'}),row({state:'sent'}),row(),row()]).state,'wait');
assert.equal(wave([row({state:'unknown'}),row()],rule({limit:40})).state,'stop');
assert.equal(wave([row({state:'unknown'}),row(),row(),row()],rule({limit:50})).state,'decide');
assert.equal(wave([row(),row({state:'failed'})],rule({limit:0})).state,'stop');
assert.equal(wave([row({state:'failed'}),row({state:'failed'})],rule({limit:100})).state,'decide');
const third=wave([row(),row(),row({state:'failed'})],rule({limit:33}));
assert.ok(Math.abs(third.share-100/3)<1e-9);
assert.equal(third.state,'stop');

const input=freeze([row(),row({state:'failed'})]);
const frozen=wave(input,freeze(rule()));
assert.equal(frozen.rows[0].row,input[0]);
assert.equal(frozen.rows[1].row,input[1]);
assert.notEqual(frozen.rows,input);
assert.equal(verdict(null,rule()).state,'wait');
assert.equal(verdict([row()],rule()).rows[0].result,'pending');

// Fenêtre : bornes, jours, minuit et changement d’heure.
assert.deepEqual(open(rule(),at(2026,11,2,3)),{open:true,next:null,text:'Aucune plage horaire imposée'});
const wd=rule({window:{from:'08:00',to:'18:00',days:[1,2,3,4,5]}});
assert.equal(open(wd,at(2026,11,2,8)).open,true);
assert.equal(open(wd,at(2026,11,2,17,59)).open,true);
assert.equal(open(wd,at(2026,11,2,18)).open,false);
assert.equal(open(wd,at(2026,11,2,7,59)).next,at(2026,11,2,8));
assert.equal(open(wd,at(2026,11,2,7,59)).text,'Hors plage horaire · prochaine ouverture lundi 2 novembre à 08:00');
assert.equal(open(wd,at(2026,11,2,18)).next,at(2026,11,3,8));
assert.equal(open(wd,at(2026,11,7,12)).next,at(2026,11,9,8));
assert.equal(open(wd,at(2026,11,2,12)).next,null);
const night=rule({window:{from:'22:00',to:'06:00',days:[1]}});
assert.equal(open(night,at(2026,11,2,22)).open,true);
assert.equal(open(night,at(2026,11,2,21,59)).next,at(2026,11,2,22));
assert.equal(open(night,at(2026,11,3,2)).open,true);
assert.equal(open(night,at(2026,11,3,5,59)).open,true);
assert.equal(open(night,at(2026,11,3,6)).next,at(2026,11,9,22));
assert.equal(open(night,at(2026,11,3,22)).open,false);
assert.equal(open(night,at(2026,11,4,2)).open,false);
assert.equal(open(night,at(2026,11,4,2)).next,at(2026,11,9,22));
const monday=rule({window:{from:'08:00',to:'18:00',days:[1]}});
assert.equal(open(monday,at(2026,3,28,10)).next,at(2026,3,30,8));
assert.notEqual(open(monday,at(2026,3,28,10)).next,at(2026,3,28,10)+48*HOUR);
assert.equal(open(monday,at(2026,10,24,10)).next,at(2026,10,26,8));
assert.notEqual(open(monday,at(2026,10,24,10)).next,at(2026,10,24,10)+48*HOUR);
// Un seul jour par semaine, plage déjà passée : la prochaine est dans sept jours.
assert.equal(open(monday,at(2026,11,2,18)).next,at(2026,11,9,8));
const sunday=rule({window:{from:'03:00',to:'04:00',days:[7]}});
assert.equal(open(sunday,at(2026,3,29,3,30)).open,true);
assert.equal(open(sunday,at(2026,3,29,1,30)).next,at(2026,3,29,3,0));
assert.deepEqual(open(rule({window:{from:'08:00',to:'08:00',days:[1]}}),at(2026,11,2,9)),{open:false,next:null,text:'Plage horaire à vérifier'});
assert.equal(open(rule({window:{from:'25:00',to:'18:00',days:[1]}}),at(2026,11,2,9)).open,false);
assert.equal(open(rule({window:{from:'08:00',to:'18:00',days:[]}}),at(2026,11,2,9)).open,false);
assert.equal(open(freeze(wd),at(2026,11,2,9)).open,true);

// Reprise : seulement un échec certain, avec un UUID sûr.
const failed=(over={})=>({host:{name:'PC-01',uuid:'uuid-pc-01'},state:'failed',seen:'',audit:'',auditAt:null,tries:0,...over});
const retryInput=freeze([failed(),failed({host:{name:'PC-02',uuid:'uuid-pc-02'},tries:1}),failed({tries:2})]);
assert.equal(retry(retryInput).length,2);
assert.equal(retry(retryInput)[0],retryInput[0]);
assert.deepEqual(retry([failed({tries:2})]),[]);
assert.deepEqual(retry([failed({tries:'0'})]),[]);
assert.deepEqual(retry([failed({tries:undefined})]),[]);
for(const state of ['unknown','blocked','sent','verified','planned','ready','skipped'])assert.deepEqual(retry([failed({state})]),[],state);
assert.deepEqual(retry([failed({host:{name:'PC-01',uuid:'uuid-pc-01',uuidIssue:true}})]),[]);
assert.deepEqual(retry([failed({host:{name:'PC-01'}})]),[]);
assert.deepEqual(retry([failed({host:{name:'PC-01',uuid:''}})]),[]);
assert.deepEqual(retry([failed({host:null})]),[]);
assert.deepEqual(retry([failed({host:undefined})]),[]);
assert.deepEqual(retry(null),[]);
assert.deepEqual(retry('x'),[]);

// Dix mille lignes : mêmes règles, sans copier ni modifier.
const many=Array.from({length:10000},(_,i)=>row({host:{name:'PC-'+i,uuid:'uuid-pc-'+i},state:i%2===0?'verified':'failed'}));
const manyVerdict=wave(many,rule({limit:50}));
assert.deepEqual(manyVerdict.counts,{ok:5000,error:5000,pending:0,unknown:0,total:10000});
assert.equal(manyVerdict.share,50);
assert.equal(manyVerdict.state,'decide');
assert.equal(manyVerdict.rows[9999].row,many[9999]);
const manyOk=Array.from({length:10000},(_,i)=>row({host:{name:'PC-'+i,uuid:'uuid-pc-'+i}}));
assert.equal(wave(manyOk).state,'go');
const manyFailed=Array.from({length:10000},(_,i)=>failed({host:{name:'PC-'+i,uuid:'uuid-pc-'+i},tries:i%2}));
assert.equal(retry(manyFailed).length,10000);
assert.equal(retry(manyFailed)[9999],manyFailed[9999]);
const manyMixed=Array.from({length:10000},(_,i)=>failed({host:{name:'PC-'+i,uuid:'uuid-pc-'+i},tries:i%3===0?2:0}));
assert.equal(retry(manyMixed).length,6666);
console.log('Passage OK · règles, fenêtre, changement d’heure et limites');
