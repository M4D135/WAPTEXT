'use strict';
// Node seul : indicateurs composés, carte de chaleur et comparaison de sites, sur des postes fictifs.
const path=require('node:path'),assert=require('node:assert/strict');
global.window={};
for(const f of ['resume','regles'])require(path.resolve(__dirname,'../Rust/interface/'+f+'.js'));
const {fields,check,evaluate,label,measure,heat,compareSites,levels}=window.wxRegles,{measures,daily,value}=window.wxResume;
const NOW=new Date(2026,11,30,18,24).getTime(),DAY=86400000;
const row=(i,over={},h={})=>Object.freeze({name:'PC-'+i,site:'LYON',reach:'ok',status:'OK',error:false,upgrade:false,contact:NOW-DAY,inventory:NOW-DAY,version:'2.6.1.17765',os:'Windows 11 Pro',model:'Modèle A',
 h:Object.freeze({uuid:'U-'+i,audit:'OK',siteName:'Lyon',ou:'OU=Postes,DC=exemple,DC=test',...h}),...over});
const bad={status:'ERROR',error:true},c=(field,op,v)=>({field,op,value:v}),rule=(...all)=>({title:'Essai',all,split:''});
const says=(cond,r)=>{const e=evaluate(rule(cond),[r],NOW);return e.matched.length?true:e.excluded.length?false:null};

assert.deepEqual(fields.map(f=>[f.key,Object.keys(f.ops).join()]),[['status','is,isNot'],['audit','is,isNot'],['reach','is,isNot'],['contact','older,newer,missing'],['inventory','older,newer,missing'],['version','is,below,above,missing'],['os','is,contains,missing'],['model','is,contains,missing'],['ou','is,contains,missing'],['site','is,contains,missing']]);
// Chaque condition : vrai, faux, ou inconnu quand la donnée manque.
for(const [cond,r,want] of [
 [c('status','is','error'),row(1,bad),true],[c('status','is','error'),row(1),false],[c('status','is','error'),row(1,{status:''}),null],[c('status','isNot','ok'),row(1,bad),true],[c('status','isNot','ok'),row(1),false],[c('status','isNot','ok'),row(1,{status:''}),null],
 [c('status','is','upgrade'),row(1,{status:'TO-UPGRADE',upgrade:true}),true],[c('status','is','ok'),row(1,{status:'ok'}),true],[c('status','is','ok'),row(1,{status:'INCONNU'}),false],
 [c('audit','is','error'),row(1,{},{audit:'Échec'}),true],[c('audit','is','warning'),row(1,{},{audit:'WARNING'}),true],[c('audit','is','ok'),row(1),true],[c('audit','is','ok'),row(1,{},{audit:'autre'}),false],[c('audit','is','ok'),row(1,{},{audit:''}),null],
 [c('reach','is','off'),row(1,{reach:'off'}),true],[c('reach','is','off'),row(1,{reach:'unknown'}),null],[c('reach','isNot','off'),row(1),true],
 [c('contact','older',30),row(1,{contact:NOW-30*DAY-1}),true],[c('contact','older',30),row(1,{contact:NOW-30*DAY}),false],[c('contact','newer',30),row(1,{contact:NOW-30*DAY}),false],[c('contact','newer',30),row(1,{contact:NOW-30*DAY+1}),true],[c('contact','older',30),row(1,{contact:NaN}),null],[c('contact','missing'),row(1,{contact:null}),true],[c('contact','missing'),row(1),false],
 [c('inventory','older',1),row(1,{inventory:NOW-2*DAY}),true],[c('inventory','missing'),row(1,{inventory:undefined}),true],
 [c('version','is','2.6.1'),row(1),true],[c('version','is','2.6.1.0'),row(1),false],[c('version','is','2.6.1.0'),row(1,{version:'2.6.1'}),true],[c('version','below','2.6.1'),row(1),false],[c('version','below','2.7'),row(1),true],[c('version','above','2.6.1'),row(1),false],[c('version','above','2.6'),row(1),false],[c('version','above','2.5'),row(1),true],[c('version','above','2.6.1.999'),row(1),true],[c('version','below','2.10'),row(1,{version:'2.9'}),true],
 [c('version','below','2.7'),row(1,{version:'inconnue'}),null],[c('version','is','2.7'),row(1,{version:''}),null],[c('version','missing'),row(1,{version:''}),true],
 [c('os','contains','windows 11'),row(1),true],[c('os','is','windows 11'),row(1),false],[c('os','is',' WINDOWS 11 PRO '),row(1),true],[c('model','contains','modele'),row(1),true],[c('model','missing'),row(1,{model:'  '}),true],[c('ou','contains','ou=postes'),row(1),true],[c('ou','contains','x'),row(1,{},{ou:''}),null],
 [c('site','is','lyon'),row(1,{site:'L01'}),true],[c('site','is','l01'),row(1,{site:'L01'}),true],[c('site','is','x'),row(1,{},{siteName:''}),false],[c('site','missing'),row(1,{site:''}),true]
])assert.equal(says(cond,r),want,JSON.stringify(cond)+' '+r.version+' '+r.status);
// Deux conditions qu’aucun poste ne remplit ensemble : refusées avec leur raison, jamais un zéro muet.
for(const [x,y,want] of [
 [c('status','is','error'),c('status','is','ok'),/aucun poste/],[c('status','is','error'),c('status','isNot','error'),/aucun poste/],[c('status','isNot','ok'),c('status','isNot','error'),null],
 [c('contact','older',30),c('contact','newer',30),/aucun poste/],[c('contact','newer',90),c('contact','older',30),null],[c('contact','missing'),c('contact','older',30),/aucun poste/],
 [c('version','below','2.6'),c('version','above','2.7'),/aucun poste/],[c('version','above','2.5'),c('version','below','2.7'),null],[c('version','is','2.6'),c('version','is','2.6.1'),null],
 [c('os','is','A'),c('os','is','B'),/aucun poste/],[c('site','is','L01'),c('site','is','Lyon'),null],[c('os','contains','a'),c('os','contains','a'),null],[c('status','is','error'),c('audit','is','ok'),null]
]){const got=check(rule(x,y));want?assert.match(got.join(),want,JSON.stringify([x,y])):assert.deepEqual(got,[],JSON.stringify([x,y]))}
assert.match(check(rule(c('status','is','ok'),c('os','missing'),c('os','is','A'))).join(),/^Conditions 2 et 3/);
// Un champ vide partout se nomme. Un relevé vide n’a pas de champ vide.
const {blank,values}=window.wxRegles;
assert.deepEqual(blank(rule(c('model','missing'),c('status','is','ok')),[row(1,{model:''}),row(2,{model:''})]),['Modèle']);assert.deepEqual(blank(rule(c('model','missing')),[row(1,{model:''}),row(2,{model:'A'})]),[]);assert.deepEqual(blank(rule(c('model','missing')),[]),[]);
assert.deepEqual(values('model',[row(1,{model:'B'}),row(2,{model:'A'}),row(3,{model:'A'}),row(4,{model:''})]),['A','B']);assert.deepEqual(values('autre',[row(1)]),[]);
// Une condition fausse l’emporte sur une inconnue, dans les deux sens.
const both=rule(c('status','is','error'),c('contact','older',30));
const R=[row(1,{...bad,contact:NOW-40*DAY}),row(2,{contact:NaN}),row(3,{...bad,contact:NaN}),row(4,{status:'',contact:NOW}),row(5,{status:'',contact:NOW-40*DAY})];
let e=evaluate(both,R,NOW);assert.deepEqual([e.matched,e.excluded,e.unknown,e.total,e.groups],[[R[0]],[R[1],R[3]],[R[2],R[4]],5,[]]);assert.equal(e.matched[0],R[0]);
assert.deepEqual([label(both),label(rule(c('version','below','2.7'),c('contact','older',1),c('site','contains',' Lyon '),c('inventory','missing'),c('reach','isNot','off'))),label(rule(c('contact','newer',1200)))],
 ['État WAPT est en erreur, et Dernier contact il y a plus de 30 jours','Agent WAPT plus ancienne que 2.7, et Dernier contact il y a plus de 1 jour, et Site contient « Lyon », et Inventaire inconnu, et Connexion n’est pas hors ligne','Dernier contact il y a moins de '+(1200).toLocaleString('fr-FR')+' jours']);
// Répartition : nom lisible, plus grand groupe d’abord, absent nommé.
e=evaluate({...rule(c('reach','is','ok')),split:'site'},[row(1,{site:'n1'},{siteName:'Nice'}),row(2),row(3),row(4,{site:''},{siteName:''}),row(5,{reach:'off'})],NOW);
assert.deepEqual(e.groups.map(g=>[g.key,g.title,g.rows.length]),[['lyon','Lyon',2],['n1','Nice',1],['','Non renseigné',1]]);
assert.deepEqual(['status','contact','version'].map(split=>evaluate({...rule(c('reach','is','ok')),split},[row(1,bad)],NOW).groups[0].title),['en erreur','Renseigné','2.6.1.17765']);
// Règles refusées : message par condition, aucune évaluation partielle.
assert.deepEqual([check(both),check(rule(c('os','is','x'.repeat(120)))),check({...both,title:'x'.repeat(64)}),check(rule(...Array(5).fill(both.all[0]))),check(rule(c('contact','older',1),c('contact','newer',3650)))],[[],[],[],[],[]]);
for(const [r,want] of [
 [null,['Donnez un nom de 1 à 64 caractères.','De une à cinq conditions.']],[{...both,title:'x'.repeat(65)},['Donnez un nom de 1 à 64 caractères.']],[rule(...Array(6).fill(both.all[0])),['De une à cinq conditions.']],[{...both,split:'ip'},['Répartition inconnue.']],
 [rule(c('ip','is','10')),['Condition 1 · Champ inconnu.']],[rule(c('constructor','is','x')),['Condition 1 · Champ inconnu.']],[rule(both.all[0],c('status','contains','x')),['Condition 2 · État WAPT : comparaison indisponible.']],[rule(c('status','is','other')),['Condition 1 · État WAPT : choisissez une valeur.']],
 [rule(c('contact','older',0)),['Condition 1 · Dernier contact : de 1 à 3 650 jours.']],[rule(c('contact','older',3651)),['Condition 1 · Dernier contact : de 1 à 3 650 jours.']],[rule(c('contact','older','30')),['Condition 1 · Dernier contact : de 1 à 3 650 jours.']],[rule(c('version','is','2.x')),['Condition 1 · Agent WAPT : une version comme 2.6.1.']],
 [rule(c('os','is',' ')),['Condition 1 · Système : de 1 à 120 caractères.']],[rule(c('os','is','x'.repeat(121))),['Condition 1 · Système : de 1 à 120 caractères.']]
]){assert.deepEqual(check(r),want);assert.deepEqual([evaluate(r,[row(1)],NOW),label(r),measure(r)],[null,'Indicateur à revoir',null])}
// La règle devient une mesure du résumé quotidien, avec le même calcul à trois valeurs.
const own=measure({...both,title:' Erreurs anciennes '});assert.deepEqual([own.key,own.title,own.sense,R.map(r=>own.test(r,NOW))],['rule:Erreurs anciennes','Erreurs anciennes',-1,[true,false,null,false,null]]);

// Chaleur : part sur les postes connus, aucun niveau quand rien n’est connu.
const site=(key,n,over)=>Array.from({length:n},(_,i)=>row(key+i,{site:key,...over(i)},{siteName:key==='B'?'Brest':''})),err=measures.filter(m=>['error','stale'].includes(m.key));
const level=(n,k)=>heat(site('A',n,i=>i<k?bad:{}),err,{now:NOW}).lines[0].cells[0];
assert.deepEqual([[100,0],[100,1],[100,4],[100,5],[100,9],[100,10],[100,19],[100,20],[1,1]].map(([n,k])=>level(n,k).level),[0,1,1,2,2,3,3,4,4]);assert.equal(levels.length,5);
assert.deepEqual(level(4,1),{count:1,unknown:0,known:4,share:25,level:4});
const blind=heat([...site('A',3,i=>i?{status:''}:bad),...site('B',2,()=>({status:''}))],err,{now:NOW});
assert.deepEqual(blind.lines.map(l=>[l.key,l.title,l.total,l.touched,l.cells[0]]),[['A','A',3,1,{count:1,unknown:2,known:1,share:100,level:4}],['B','Brest',2,0,{count:0,unknown:2,known:0,share:null,level:null}]]);
const H=heat([...site('A',10,i=>i<2?bad:{}),...site('B',4,i=>i<3?bad:{}),...site('C',10,()=>({})),...site('D',5,i=>i<1?bad:{}),...site('E',20,i=>i<4?{contact:NOW-40*DAY}:{}),row('z',bad)],err,{now:NOW,min:2});
assert.deepEqual([H.columns.map(x=>x.title),H.lines.map(l=>l.key),H.worst.map(l=>[l.key,l.touched,l.total]),H.hidden],[['En erreur','Sans contact depuis 30 jours'],['E','A','C','D','B'],[['B',3,4],['E',4,20],['A',2,10],['D',1,5]],1]);
assert.equal(heat('ABCDEFG'.split('').flatMap(k=>site(k,2,()=>bad)),err,{now:NOW}).worst.length,5);assert.deepEqual([heat([],err).lines,heat(site('A',2,()=>bad),[]).worst],[[],[]]);
assert.equal(H.lines[0].rows.length,20);
// Deux sites côte à côte.
const two=[...site('A',10,i=>i<1?bad:{}),...site('B',4,i=>i<3?bad:{status:'',reach:'unknown'})],C=compareSites(two,'a','B',measures,{now:NOW}),line=k=>C.rows.find(r=>r.key===k);
assert.deepEqual([C.a,C.b,C.rows.length],[{key:'A',title:'A',total:10},{key:'B',title:'Brest',total:4},measures.length-1]);
assert.deepEqual([line('error').a.count,line('error').b,line('error').points,line('lost').points],[1,{count:3,unknown:1,known:3,share:100,level:4},90,0]);
const gone=compareSites(two,'A','PARIS',measures,{now:NOW});assert.deepEqual([gone.b,gone.rows[0].points,compareSites(two,'A','',measures).b.title],[{key:'PARIS',title:'PARIS',total:0},null,'Non renseigné']);
const big=Array.from({length:10000},(_,i)=>row(i,{site:'S'+i%180,...(i%9?{}:bad)}));assert.equal(heat(big,measures,{now:NOW}).lines.length,180);assert.equal(evaluate(rule(c('status','is','error')),big,NOW).matched.length,value(daily(big,{now:NOW}),'error'));
console.log('Règles OK · conditions à trois valeurs, phrases, refus, chaleur, comparaison et 10 000 lignes')
