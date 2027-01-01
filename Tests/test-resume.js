'use strict';
// Node seul : résumé sans nom, comparaison, « Depuis hier », plan et seuils, sur des postes fictifs.
const path=require('node:path'),assert=require('node:assert/strict');
global.window={};
require(path.resolve(__dirname,'../Rust/interface/resume.js'));
const {measures,daily,value,compare,worst,since,plan,thresholds,formula}=window.wxResume;
const NOW=new Date(2026,11,30,18,24).getTime(),DAY=86400000;
const row=(i,over={},h={})=>Object.freeze({name:'PC-'+i,site:'LYON',reach:'ok',status:'OK',error:false,upgrade:false,contact:NOW-DAY,inventory:NOW-DAY,version:'2.6.1',os:'Windows 11',ip:'10.0.0.'+i,user:'a.martin',
 h:Object.freeze({uuid:'UUID-'+i,fqdn:'pc-'+i+'.exemple.test',audit:'OK',siteName:'Lyon',user:'a.martin',ip:'10.0.0.'+i,...h}),...over});
const bad={status:'ERROR',error:true},many=(n,f=()=>[])=>Array.from({length:n},(_,i)=>row(i,...f(i)));
const counts=(rows,o)=>Object.fromEntries(daily(rows,{now:NOW,...o}).keys.map((k,i)=>[k,daily(rows,{now:NOW,...o}).counts[i]]));

const rows=[row(1),row(2,{...bad,reach:'off',contact:NOW-30*DAY-1}),row(3,{status:'TO-UPGRADE',upgrade:true,reach:'unknown',contact:NOW-90*DAY-1,site:'lyon'}),row(4,{status:'',reach:'unknown',contact:NaN,inventory:NaN,site:''},{audit:'Échec',siteName:'',uuidIssue:'shared'}),row(5,{site:'NICE',contact:NOW-30*DAY},{siteName:'Nice',audit:''})];
assert.deepEqual(counts(rows),{total:5,online:2,offline:1,error:1,upgrade:1,auditError:1,stale:2,lost:1,undated:1,noInventory:1,identity:1});
const d=daily(rows,{now:NOW});
assert.deepEqual(d.sites.map(s=>[s[0],s[1],s[2][0]]),[['LYON','Lyon',3],['','Non renseigné',1],['NICE','Nice',1]]);
assert.deepEqual([d.at,d.omitted,d.versions,d.systems],[NOW,0,[['2.6.1',5]],[['Windows 11',5]]]);
// Aucun nom, compte, adresse, nom DNS ou UUID dans ce qui sera gardé.
assert.doesNotMatch(JSON.stringify(d),/PC-|martin|10\.0|exemple|UUID/i);
// Une donnée absente de tout le relevé reste inconnue, un relevé partiel ou vide ne donne rien.
assert.deepEqual([value(daily([row(1,{status:'',reach:'unknown',contact:NaN})],{now:NOW}),'error'),counts([row(1,{reach:'unknown'})]).online,counts([row(1,{reach:'unknown'})]).auditError],[null,null,0]);
assert.deepEqual([daily([],{now:NOW}),daily(null),daily(rows,{partial:true})],[null,null,null]);
assert.deepEqual([value(d,'total','nice'),value(d,'total',''),value(d,'total','PARIS'),value(d,'inédit'),value(null,'total')],[1,1,null,null,null]);
assert.deepEqual(measures.map(m=>[m.key,m.sense]),[['total',0],['online',0],['offline',0],['error',-1],['upgrade',-1],['auditError',-1],['stale',-1],['lost',-1],['undated',-1],['noInventory',-1],['identity',-1]]);
assert.deepEqual(measures.map(m=>m.title).filter(t=>/\d/.test(t)),['Sans contact depuis 30 jours','Sans contact depuis 90 jours']);
assert.deepEqual(daily([row(1,{version:'2.7'}),row(2,{version:'2.6'}),row(3,{version:'2.5'}),row(4,{version:'2.5'})],{now:NOW}).versions,[['2.5',2],['2.6',1],['2.7',1]]);
assert.deepEqual(daily([row(1,{site:'B'}),row(2,{site:'A'})],{now:NOW}).sites.map(s=>s[0]),['A','B']);
const wide=daily(Array.from({length:400},(_,i)=>row(i,{site:'S'+i,version:'2.6.'+i,os:'Système '+i})),{now:NOW});
assert.deepEqual([wide.sites.length,wide.omitted,wide.versions.length,wide.systems.length],[300,100,20,20]);assert.deepEqual(daily([row(1,{version:''})],{now:NOW}).versions,[['Non renseigné',1]]);

// Comparaison : écart signé, sens, périmètre.
const A=daily(many(10,i=>[i<2?bad:{}]),{now:NOW-DAY}),B=daily(many(10,i=>[i<5?bad:i===9?{reach:'off'}:{}]),{now:NOW});
const at=(c,k)=>c.rows.find(r=>r.key===k);
assert.deepEqual([compare(A,B).same,compare(A,B).reason,compare(A,B).from,compare(A,B).to],[true,'',NOW-DAY,NOW]);
assert.deepEqual([at(compare(A,B),'error'),at(compare(B,A),'error').better,at(compare(A,A),'error').better,at(compare(A,B),'online')],
 [{key:'error',title:'En erreur',before:2,after:5,delta:3,better:false},true,null,{key:'online',title:'Joignables',before:10,after:9,delta:-1,better:null}]);
const blind=daily(many(10,()=>[{status:''}]),{now:NOW}),one=daily(many(10,i=>[i<3?bad:{}]),{now:NOW});
assert.deepEqual([at(compare(blind,A),'error'),at(compare(A,blind),'error').delta,at(compare(A,one),'error').better],[{key:'error',title:'En erreur',before:null,after:2,delta:null,better:null},null,false]);
for(const [a,b,same] of [[10,8,true],[10,12,true],[10,7,false],[8,10,true],[7,10,false],[100,80,true],[100,79,false]]){
 const c=compare(daily(many(a)),daily(many(b)));assert.equal(c.same,same,a+' '+b);assert.equal(at(c,'total').delta,same?b-a:null);assert.deepEqual([at(c,'total').before,at(c,'total').after],[a,b])
}
assert.equal(compare(daily(many(1)),daily(many(10))).reason,'Périmètre différent : 1 poste, puis 10.');
assert.deepEqual([compare(null,A).reason,compare(A,null).same,compare(A,B,{site:'PARIS'}).same,compare(null,null).from],['Un des deux relevés manque.',false,false,null]);
const town=(site,n,errors)=>Array.from({length:n},(_,i)=>row(site+i,{site,...(i<errors?bad:{})},{siteName:''}));
const W=(...s)=>daily(s.flatMap(x=>town(...x)),{now:NOW});
assert.deepEqual(worst(W(['A',10,1],['B',10,3],['C',4,0],['D',10,0],['E',10,5]),W(['A',10,4],['B',10,3],['C',4,3],['D',30,20],['E',10,2],['F',5,5])),[{site:'C',title:'C',before:0,after:3,delta:3,total:4},{site:'A',title:'A',before:1,after:4,delta:3,total:10}]);
assert.deepEqual([worst(W(['A',10,1],['C',4,0]),W(['A',10,4],['C',4,3]),'error',1).length,worst(A,B,'online'),worst(A,B,'inédit'),worst(null,B)],[1,[],[],[]]);
const seven=n=>W(...'ABCDEFG'.split('').map(x=>[x,10,n]));assert.equal(worst(seven(0),seven(1)).length,5);

// Depuis hier.
const old=[row(1),row(2,bad),row(3),row(4,{contact:NOW-32*DAY}),row(5,{contact:NOW-30*DAY}),row(6),row(7),row(7),row(8,{status:''}),row(10,{},{uuidIssue:'shared'})];
const now=[row(1,bad),row(2,{},{uuid:'uuid-2'}),row(3,{},{audit:'ERROR'}),row(4),row(5,{contact:NOW-30*DAY}),row(7),row(8,bad),row(9),row(9),row(11,{},{uuid:''}),row(12)];
const s=since(old,now,{at:NOW-DAY,now:NOW+1}),names=x=>x.map(r=>r.name);
assert.deepEqual(Object.fromEntries(Object.entries(s).map(([k,v])=>[k,Array.isArray(v)?names(v):v])),{error:['PC-1'],fixed:['PC-2'],offline:[],audit:['PC-3'],silent:['PC-5'],back:['PC-4'],appeared:['PC-12'],missing:['PC-6'],uncertain:4});
const left=since([row(1),row(2,{reach:'unknown'}),row(3,{reach:'off'})],[1,2,3].map(i=>row(i,{reach:'off'})),{at:NOW-DAY,now:NOW});assert.deepEqual(names(left.offline),['PC-1'],'Un état inconnu hier ne fait pas un nouveau hors ligne');
assert.equal(s.error[0],now[0]);assert.deepEqual(names(since(null,[row(1)]).appeared),['PC-1']);assert.equal(since(old,null).missing.length,7);

// Plan : gravité, nouveauté, nombre. Une ligne vide ne s’affiche pas.
const P=[...many(3,()=>[bad]),row(20,{upgrade:true,status:'TO-UPGRADE'}),row(21,{contact:NOW-40*DAY}),row(22,{contact:NOW-40*DAY},{audit:'KO'}),row(23,{inventory:null},{uuidIssue:'missing'})];
assert.deepEqual(plan(P,{now:NOW}).map(g=>[g.key,g.count]),[['erreur',3],['auditError',1],['identity',1],['stale',2],['upgrade',1],['noInventory',1]]);
const p=plan(P,{changes:{error:[P[0]],audit:[P[5]],silent:[P[4]]},now:NOW});
assert.deepEqual(p.map(g=>[g.key,g.level,g.fresh]),[['error','bad',true],['audit','bad',true],['erreur','bad',false],['silent','warn',true],['auditError','warn',false],['identity','warn',false],['stale','info',false],['upgrade','info',false]]);
assert.deepEqual([p[0].rows[0],plan([row(1)],{now:NOW}),plan(null)],[P[0],[],[]]);

// Seuils : seules les bascules s’annoncent, une mesure inconnue ne change rien.
const rule=(id,over)=>Object.freeze({id,measure:'error',site:'',kind:'count',operator:'>=',value:5,...over}),T=(rules,o)=>thresholds(rules,{now:NOW,...o});
const r1=rule('a'),first=T([r1],{current:A});assert.deepEqual([first.active,first.crossed,first.state],[[],[],{a:{on:false,at:NOW,value:2}}]);
const second=T([r1],{current:B,state:first.state,now:NOW+1});assert.deepEqual([second.active,second.crossed],[[{rule:r1,value:5,at:NOW+1}],[{rule:r1,value:5,at:NOW+1,on:true,before:2}]]);
const third=T([r1],{current:B,state:second.state,now:NOW+2});assert.deepEqual([third.active[0].at,third.crossed],[NOW+1,[]],'un dépassement qui dure garde son heure');
const gone=T([r1],{current:null,state:second.state});assert.deepEqual([gone.active,gone.crossed,gone.unknown,gone.state],[[],[],[r1],second.state]);
assert.deepEqual(T([r1],{current:A,state:second.state}).crossed.map(c=>[c.on,c.before,c.value]),[[false,5,2]]);
const val=(over,o)=>{const t=T([rule('x',{value:0,...over})],{current:B,previous:A,...o});return t.active[0]?.value??null};
assert.deepEqual([val({kind:'percent'}),val({kind:'delta'}),val({kind:'delta'},{previous:null}),val({kind:'delta'},{previous:daily(many(1))}),val({kind:'percent',site:'lyon'}),val({site:'PARIS'}),val({kind:'inédit'}),val({value:'5'}),val({operator:'='})],[50,3,null,null,50,null,null,null,null]);
assert.deepEqual([T([rule('b',{operator:'<=',value:5})],{current:B}).active.length,T([rule('b',{operator:'<=',value:4})],{current:B}).active.length,T(null,{current:B}).active,T([rule('constructor')],{current:B}).crossed],[1,0,[],[]]);
assert.deepEqual([formula(r1),formula(rule('a',{kind:'percent',value:2.5,site:'LYON'})),formula(rule('a',{kind:'delta',operator:'<=',value:-3})),formula(rule('a',{kind:'delta',value:4})),formula(rule('a',{kind:'delta',value:1})),formula(rule('a',{kind:'delta',value:0})),formula(rule('a',{measure:'x'})),formula(rule('a',{kind:'x'}))],
 ['En erreur · nombre ≥ 5','En erreur · LYON · part de l’effectif ≥ 2,5 %','En erreur · variation depuis le relevé précédent ≤ -3','En erreur · variation depuis le relevé précédent ≥ +4','En erreur · variation depuis le relevé précédent ≥ +1','En erreur · variation depuis le relevé précédent ≥ 0','Seuil à revoir','Seuil à revoir']);
assert.equal(new Set(measures.map(m=>m.title)).size,measures.length);
const big=Array.from({length:10000},(_,i)=>row(i,{site:'S'+i%180}));assert.equal(value(daily(big,{now:NOW}),'total','S7'),56);assert.equal(since(big,big,{at:NOW,now:NOW}).uncertain,0);
console.log('Résumé OK · nombres sans nom, comparaison, depuis hier, plan, seuils et 10 000 lignes');
