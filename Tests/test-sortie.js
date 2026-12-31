'use strict';
// Dossier de sortie d’un poste : règles pures, vérifiées avec Node seul sur des données fictives.
const path=require('node:path'),assert=require('node:assert/strict');
global.window={};
require(path.resolve(__dirname,'../Rust/interface/sortie.js'));
const {build,text,table}=window.wxSortie;
const NOW=Date.parse('2026-12-30T18:00:00Z'),MIN=60000,HOUR=60*MIN,DAY=24*HOUR;
const deep=v=>{if(v&&typeof v==='object'){Object.values(v).forEach(deep);Object.freeze(v)}return v};
// Un poste réellement parti : plus de contact, compte désactivé, LAPS absent, garantie finie.
const host={name:'PC-A1',fqdn:'pc-a1.exemple.test',uuid:'11111111-1111-4111-8111-111111111111',status:'OK',reachable:false,contact:NOW-40*DAY,inventory:NOW-41*DAY,user:'EXEMPLE\\c.martin'};
const left=()=>({host:{...host},ad:{DNS:'PC-A1.exemple.test',Enabled:false,DN:'CN=PC-A1,OU=Postes,DC=exemple,DC=test'},laps:{state:'absent',expires:''},queue:null,service:null,warranty:{serial:'SN-001',end:'2025-06-30'},note:{text:'Rendu au stock',label:'stock'}});
const go=(more={})=>build(deep({...left(),...more}),{now:NOW}),row=(f,key)=>f.rows.find(r=>r.key===key),cell=(f,key)=>[row(f,key).value,row(f,key).state];

let f=go();
assert.deepEqual([f.ready,f.warnings,f.unread,f.verdict,f.title],[true,[],0,'Rien de ce qui a été lu ne montre que ce poste sert encore.','Dossier de sortie · PC-A1']);
assert.deepEqual(f.rows.map(r=>r.key),['name','dns','uuid','contact','inventory','status','queue','user','directory','laps','service','warranty','note']);
assert.deepEqual([cell(f,'contact'),cell(f,'inventory'),cell(f,'queue'),cell(f,'service'),cell(f,'note')],[['il y a 40 jours','ok'],['il y a 41 jours','ok'],['Non lue','unknown'],['Non lu','unknown'],['stock · Rendu au stock','ok']]);
assert.match(row(f,'warranty').value,/^Terminée depuis le 30 juin 2025 · SN-001$/);

// Chaque avertissement empêche la conclusion à lui seul.
for(const [more,want,key] of [
 [{host:{...host,contact:NOW-7*DAY+1}},/^Ce poste sert encore/,'contact'],
 [{host:{...host,reachable:true}},/^Une session semble ouverte : EXEMPLE\\c\.martin$/,'user'],
 [{host:{...host,uuid:''}},/^Identité à vérifier/,'uuid'],[{host:{...host,uuidIssue:'shared'}},/^Identité à vérifier/,'uuid'],
 [{ad:{Enabled:true}},/encore actif dans l’annuaire$/,'directory'],
 [{queue:{running:null,pending:[{id:1}],errors:[],counts:{pending:350,errors:0}}},/^Des tâches WAPT/,'queue'],[{queue:{running:{id:1},pending:[],errors:[],counts:{pending:0,errors:0}}},/^Des tâches WAPT/,'queue'],
 [{service:{state:'running',at:NOW-MIN}},/^Le poste répond/,'service'],[{warranty:{serial:'SN-1',end:'2027-01-31'}},/^La garantie court jusqu’au 31 janvier 2027$/,'warranty']]){
 f=go(more);assert.equal(f.warnings.length,1,key);assert.match(f.warnings[0],want);assert.deepEqual([f.ready,row(f,key).state,f.verdict],[false,'warn','1 point à vérifier'],key)
}
assert.equal(go({host:{...host,contact:NOW-7*DAY}}).ready,true);
assert.deepEqual(cell(go({queue:{running:null,pending:[{id:1}],errors:[{id:2},{id:3}],counts:{pending:350,errors:2}}}),'queue'),['350 tâches en attente · 2 erreurs','warn']);
assert.deepEqual(cell(go({queue:{running:null,pending:[],errors:[],counts:{pending:0,errors:0}}}),'queue'),['Vide','ok']);

// Une donnée non lue ne vaut jamais « absente » ni « bonne ».
for(const [more,key,value] of [[{ad:null},'directory','Non lu'],[{ad:{Enabled:null,Partial:true}},'directory','État inconnu'],[{laps:null},'laps','Non lu'],[{laps:{state:'denied'}},'laps','Lecture refusée'],[{host:{...host,contact:''}},'contact','Inconnu'],[{host:{...host,contact:NOW+11*MIN}},'contact','Date dans le futur']]){
 f=go(more);assert.deepEqual([cell(f,key),f.ready,f.warnings.length,f.unread,f.verdict],[[value,'unknown'],false,0,1,'1 donnée à lire'],key);assert.ok(row(f,key).view)
}
assert.equal(cell(go({ad:{missing:true}}),'directory')[0],'Absent de l’annuaire');assert.equal(go({ad:{missing:true}}).ready,true);
// Un poste éteint ne donne ni sa file, ni son service, ni son inventaire : cela se voit sans bloquer.
f=go({host:{...host,inventory:null},warranty:null,note:null});assert.equal(f.ready,true);
assert.deepEqual([cell(f,'inventory')[0],cell(f,'warranty')[0],cell(f,'note')[0]],['Inconnu','Non renseignée','Aucune']);
assert.equal(cell(go({warranty:{serial:'',end:''}}),'warranty')[0],'Fin inconnue');
f=build({},{now:NOW});assert.deepEqual([f.ready,f.title,cell(f,'name')[0],cell(f,'user')[0]],[false,'Dossier de sortie · poste inconnu','Inconnu','Aucun dans le relevé']);
assert.doesNotThrow(()=>build());
assert.deepEqual([row(go({ad:{DNS:'pc-b2.exemple.test',Enabled:false}}),'dns').state,row(go({ad:{DNS:'pc-b2.exemple.test',Enabled:false}}),'dns').hint],['warn','L’annuaire indique pc-b2.exemple.test']);
for(const [fqdn,DNS,want] of [['pc-a1.exemple.test','',['pc-a1.exemple.test','ok','']],['','pc-a1.exemple.test',['pc-a1.exemple.test','ok','']],['','',['–','ok','']]]){f=go({host:{...host,fqdn},ad:{DNS,Enabled:false}});assert.deepEqual([...cell(f,'dns'),row(f,'dns').hint],want)}
assert.deepEqual([cell(go({host:{...host,uuid:''}}),'uuid')[0],cell(go({host:{...host,uuidIssue:'shared'}}),'uuid')[0]],['Absent',host.uuid]);
assert.match(cell(go({service:{state:'stopped',at:NOW-HOUR}}),'service').join(),/^Arrêté, lu il y a 1 heure,ok$/);assert.equal(cell(go({service:{state:'?'}}),'service')[1],'unknown');

// Le mot de passe LAPS ne passe jamais, même donné par erreur.
f=go({laps:{state:'known',expires:'2027-02-01T10:00:00Z',password:'Secret-Essai-1',Password:'Secret-Essai-1',note:'Secret-Essai-1'}});
assert.match(cell(f,'laps')[0],/^Connu, expire le 1 février 2027$/);
const out=text(f),grid=table(f);
assert.doesNotMatch(JSON.stringify([f,out,grid]),/Secret-Essai/);
// Exports privés, sans caractère de contrôle, et qui ne proposent aucune suppression.
assert.equal(out.split('\n')[0],'Fichier privé : contient le nom du poste et de la personne');assert.equal(grid[0][0],out.split('\n')[0]);
assert.ok(grid.slice(1).every(r=>r.length===4));assert.equal(grid.length,2+f.rows.length+f.warnings.length);
f=go({host:{...host,reachable:true},note:{text:'a\u0000\n=B',label:''}});assert.match(text(f),/Note : a {2}=B\n\nÀ vérifier avant de continuer\n· Une session/);assert.equal(table(f).at(-1)[0],'Avertissement');
assert.doesNotMatch([out,text(f),text(go({ad:{Enabled:true}}))].join('\n'),/supprim|effac|détrui/i);
console.log('Dossier de sortie OK · lignes, avertissements, données non lues et exports');
