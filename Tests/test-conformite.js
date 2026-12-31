'use strict';
// Paquets attendus par poste : règles pures, vérifiées avec Node seul sur un parc fictif.
const path=require('node:path'),assert=require('node:assert/strict'),{under}=require('./mesure.js');
global.window={};
require(path.resolve(__dirname,'../Rust/interface/conformite.js'));
const {version,evaluate,missing,check}=window.wxConformite;
const deep=v=>{if(v&&typeof v==='object'&&!(v instanceof Map)){Object.values(v).forEach(deep);Object.freeze(v)}return v};

// Comparaison de l’agent, avec les mêmes cas que Rust (depot.rs).
for(const [a,b] of [['1.2-3','1.2-4'],['1.2-9','1.2-10'],['1.9','1.10'],['1.2.3.4-9','1.2.3.5-0'],['9.0-1','10.0-0'],['1.2','1.2-1'],['1.2','1.2.1'],['1.2.1','1.2.2'],['1.2.3','1.2.3.1']]){assert.equal(version(a,b),-1,a);assert.equal(version(b,a),1,a)}
for(const [a,b] of [['1.2','1.2.0.0-0'],['1.2-03','1.2-3'],[' 1.2 ','1.2'],['1.2.3.4.5','1.2.3.4.9'],['01.2','1.2']])assert.equal(version(a,b),0,a);
for(const bad of ['','-1','1.','1..2','v1.2','1.2-','1.2-3b','1.2-3-4','1.2-1.0','1,2','1.2.3.4.x',null,undefined])assert.equal(version(bad,'1.0'),null,String(bad));

const host=(n,more={})=>deep({name:'PC-0'+n,uuid:'u-'+n,site:'LYON',...more});
const line=(n,v='2.0-1',status='OK')=>({uuid:'U-'+n,version:v,status});
const one=(want,lines,{partial=false,h=host(1),except=[]}={})=>evaluate(deep({name:'Base',packages:[{name:'lab-a',...want}],except}),new Map([['lab-a',{rows:lines,partial}]]),[h]).rows[0];
const state=(want,lines,more)=>one(want,lines,more).state;

// Présent, sans version demandée, puis avec un minimum, puis avec une version exacte.
assert.equal(state({},[line(1)]),'ok');
assert.deepEqual(['1.9','2.0-1','2.0-2'].map(v=>state({version:v},[line(1)])),['ok','ok','different']);
assert.deepEqual(['1.9','2.0-1','2.0-2'].map(v=>state({version:v,exact:true},[line(1)])),['different','ok','different']);
assert.deepEqual(one({version:'2.0-2'},[line(1)]).items,[{name:'lab-a',expected:'2.0-2',seen:'2.0-1',state:'different',newer:false}]);
// « Mise à jour disponible » reste un paquet présent. Les autres états ne prouvent rien, sauf une erreur.
assert.deepEqual(['OK','NEED_UPGRADE','to-upgrade','ERROR','Upgrade-Error','RUNNING','TO-REMOVE','',null].map(s=>state({},[line(1,'2.0',s)])),['ok','ok','ok','error','error','unknown','unknown','unknown','unknown']);
// Absent seulement si la lecture est complète. Jamais lu, partiel ou version illisible : inconnu.
assert.equal(state({},[line(2)]),'absent');
assert.equal(state({},[line(2)],{partial:true}),'unknown');
assert.equal(state({},[line(1)],{partial:true}),'ok');
assert.equal(evaluate({packages:[{name:'lab-a'}]},new Map(),[host(1)]).rows[0].state,'unknown');
assert.deepEqual(one({version:'1.0'},[line(1,'bizarre')]).items[0],{name:'lab-a',expected:'1.0',seen:'bizarre',state:'unknown'});
assert.equal(state({version:'x'},[line(1)]),'unknown');
// Deux lignes pour un poste : la version la plus haute compte, avec son propre état.
assert.equal(state({version:'2.0'},[line(1,'1.0','ERROR'),line(1,'2.0')]),'ok');
assert.equal(state({version:'1.0'},[line(1,'2.0','ERROR'),line(1,'1.0')]),'error');
assert.equal(state({},[line(1,'2.0'),line(1,'2.0-0','ERROR')]),'error');
// Identité absente, signalée ou partagée : aucune conclusion.
for(const h of [host(1,{uuid:''}),host(1,{uuidIssue:'shared'})])assert.equal(state({},[line(1)],{h}),'unknown');
assert.deepEqual(evaluate({packages:[{name:'lab-a'}]},new Map([['lab-a',{rows:[]}]]),[host(1),host(1,{uuid:'U-1'}),host(2)]).rows.map(r=>r.state),['unknown','unknown','absent']);
// Un site écarté n’entre dans aucun compte de paquet.
assert.equal(state({},[],{except:['lyon']}),'excluded');

// Un parc : le pire état donne celui du poste, et chaque paquet garde ses comptes.
const profile=deep({name:'Atelier',packages:[{name:'lab-a',version:'2.0'},{name:'lab-b'}],except:['TEST']});
const hosts=[host(1),host(2),host(3),host(4),host(5,{site:'TEST'}),host(6)];
const readings=new Map([['lab-a',{rows:[line(1),line(2,'1.0'),line(3,'2.0','ERROR'),line(6)]}],['lab-b',{rows:[line(1),line(2),line(6,'1','RUNNING')]}]]);
const r=evaluate(profile,readings,hosts);
assert.deepEqual(r.rows.map(x=>x.state),['ok','different','error','absent','excluded','unknown']);
assert.deepEqual(r.counts,{ok:1,absent:1,different:1,error:1,unknown:1,excluded:1});
assert.deepEqual(r.packages,[{name:'lab-a',ok:2,absent:1,different:1,error:1,unknown:0,excluded:1},{name:'lab-b',ok:2,absent:2,different:0,error:0,unknown:1,excluded:1}]);
assert.equal(r.certain,false);assert.equal(r.rows[1].host,hosts[1]);
// Le lot : absents et versions trop anciennes. Ni erreur, ni inconnu, ni poste déjà plus récent.
assert.deepEqual(missing(r),[hosts[1],hosts[3]]);
assert.deepEqual(missing(evaluate({packages:[{name:'lab-a',version:'1.0',exact:true}]},readings,[hosts[0]])),[]);
assert.equal(evaluate(profile,readings,hosts.slice(0,4)).certain,true);
// Un profil sans paquet ne rend personne conforme.
assert.equal(evaluate({packages:[]},readings,[hosts[0]]).rows[0].state,'unknown');

const depot=[{name:'lab-a',version:'1.0-1'},{name:'LAB-A',version:'2.0-1'},{name:'lab-b',version:'?'}];
assert.deepEqual(check({name:'Base',packages:[{name:'lab-a',version:'2.0-1'},{name:'lab-b'}]},depot),{ok:true,errors:[],warnings:[]});
assert.deepEqual(check({name:'Base',packages:[{name:'lab-a',version:'3.0'},{name:'lab-a ',version:'2.0',exact:true},{name:'lab-c'}]},depot),
 {ok:false,errors:['lab-a figure deux fois.'],warnings:['lab-a : le dépôt chargé n’a pas la version 3.0 ni une plus récente.','lab-a : le dépôt chargé n’a pas la version 2.0.','lab-c n’est pas dans le dépôt chargé.']});
assert.deepEqual(check({name:' ',packages:[]}).errors,['Donnez un nom de 1 à 64 caractères.','Choisissez de 1 à 12 paquets.']);
assert.deepEqual(check({name:'x'.repeat(65),packages:Array.from({length:13},(_,i)=>({name:'p'+i}))}).errors.length,2);
assert.equal(check({name:'x'.repeat(64),packages:Array.from({length:12},(_,i)=>({name:'p'+i}))}).ok,true);
assert.deepEqual(check({name:'A',packages:[{name:''},{name:'a',version:'1.x'},{name:'b',exact:true}]}).errors,['Un paquet n’a pas de nom.','a : version illisible, « 1.x ».','b : indiquez la version exacte attendue.']);
assert.equal(check(null).ok,false);

const fleet=Array.from({length:10000},(_,i)=>({uuid:'f-'+i,site:'S'+i%60})),names=Array.from({length:12},(_,i)=>'p'+i);
const all=new Map(names.map(n=>[n,{rows:fleet.filter((_,i)=>i%7).map(h=>({uuid:h.uuid,version:'1.2.3-4',status:'OK'}))}]));
const spent=under(900,()=>assert.equal(evaluate({packages:names.map(name=>({name,version:'1.2'}))},all,fleet).counts.absent,1429),'10 000 postes, 12 paquets');
console.log('Conformité OK · versions, états, lectures partielles, identités, exclusions et profils ('+spent+' ms pour 10 000 postes)');
