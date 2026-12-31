'use strict';
// Dossier de sortie d’un poste : règles pures, vérifiées avec Node seul sur des données fictives.
const path=require('node:path'),assert=require('node:assert/strict');
global.window={};
require(path.resolve(__dirname,'../Rust/interface/sortie.js'));
const {build,table}=window.wxSortie;
const NOW=Date.parse('2026-12-30T18:00:00Z'),MIN=60000,HOUR=60*MIN,DAY=24*HOUR;
const deep=v=>{if(v&&typeof v==='object'){Object.values(v).forEach(deep);Object.freeze(v)}return v};
// Un poste réellement parti : plus de contact, compte désactivé, échéance LAPS dépassée, garantie finie, file vide.
const host={name:'PC-A1',fqdn:'pc-a1.exemple.test',uuid:'11111111-1111-4111-8111-111111111111',status:'OK',reachable:false,contact:NOW-40*DAY,inventory:NOW-41*DAY,user:'EXEMPLE\\c.martin',model:'Portable'};
const left=()=>({host:{...host},hardware:{system_manufacturer:'Exemple',system_productname:'Portable A',serial_nr:'SN-001'},ad:{DNS:'PC-A1.exemple.test',Enabled:false,DN:'CN=PC-A1,OU=Postes,DC=exemple,DC=test',LapsExpires:'2026-11-02T10:00:00Z'},
 queue:{running:0,pending:0,errors:0},warranty:{serial:'SN-001',end:'2025-06-30'},note:{text:'Rendu au stock',label:'En stock'}});
const go=(more={})=>build(deep({...left(),...more}),{now:NOW}),row=(f,key)=>f.rows.find(r=>r.key===key),cell=(f,key)=>[row(f,key).value,row(f,key).state];

let f=go();
assert.deepEqual([f.ready,f.warnings,f.unread,f.verdict,f.title],[true,[],0,'Rien de ce qui a été lu ne montre que ce poste sert encore.','Dossier de sortie · PC-A1']);
assert.deepEqual(f.rows.map(r=>r.key),['name','dns','uuid','contact','inventory','model','serial','status','queue','user','directory','laps','warranty','note']);
assert.ok(f.rows.every(r=>r.view),'Chaque ligne mène à un écran');
assert.deepEqual(['contact','inventory','model','serial','queue','directory','laps','note'].map(k=>cell(f,k)[0]),['il y a 40 jours','il y a 41 jours','Exemple Portable A','SN-001','Vide','Désactivé','Expiré depuis le 2 novembre 2026','En stock · Rendu au stock']);
assert.match(row(f,'warranty').value,/^Terminée depuis le 30 juin 2025 · SN-001$/);

// Chaque avertissement empêche la conclusion à lui seul.
for(const [more,want,key] of [
 [{host:{...host,contact:NOW-7*DAY+1}},/^Ce poste sert encore/,'contact'],
 [{host:{...host,reachable:true}},/^Le poste répond encore\. Dernier utilisateur observé : EXEMPLE\\c\.martin$/,'user'],
 [{host:{...host,uuid:''}},/^Identité à vérifier/,'uuid'],[{host:{...host,uuidIssue:'shared'}},/^Identité à vérifier/,'uuid'],
 [{ad:{...left().ad,Enabled:true}},/encore actif dans l’annuaire$/,'directory'],
 [{queue:{running:0,pending:350,errors:0}},/^Des tâches WAPT/,'queue'],[{queue:{running:1,pending:0,errors:0}},/^Des tâches WAPT/,'queue'],
 [{warranty:{serial:'SN-1',end:'2027-01-31'}},/^La garantie court jusqu’au 31 janvier 2027$/,'warranty']]){
 f=go(more);assert.equal(f.warnings.length,1,key);assert.match(f.warnings[0],want);assert.deepEqual([f.ready,row(f,key).state,f.verdict],[false,'warn','1 point à vérifier'],key)
}
assert.equal(go({host:{...host,contact:NOW-7*DAY}}).ready,true);
assert.deepEqual(cell(go({queue:{running:0,pending:350,errors:2}}),'queue'),['350 tâches en attente · 2 erreurs','warn']);

// Une donnée non lue ou absente dit « Inconnu », jamais « absente » ni « bonne ».
for(const [more,key,value,n=1] of [[{ad:{Enabled:null,Partial:true,LapsExpires:'2027-02-01T10:00:00Z'}},'directory','Inconnu'],[{ad:{Enabled:false,LapsExpires:null}},'laps','Inconnu'],[{ad:null},'directory','Inconnu',2],[{ad:null},'laps','Inconnu',2],[{host:{...host,contact:''}},'contact','Inconnu'],[{host:{...host,contact:NOW+11*MIN}},'contact','Date dans le futur']]){
 f=go(more);assert.deepEqual([cell(f,key),f.ready,f.warnings.length,f.unread,f.verdict],[[value,'unknown'],false,0,n,n+(n>1?' données inconnues':' donnée inconnue')],key)
}
assert.match(row(go({ad:{Enabled:false,LapsExpires:null}}),'laps').hint,/Aucune date LAPS visible avec ce compte/);assert.equal(row(go({ad:null,adError:'Accès refusé.'}),'directory').hint,'Accès refusé.');
f=build({},{now:NOW});
assert.deepEqual(f.rows.map(r=>r.value),['Inconnu','Inconnu','Absent','Inconnu','Inconnu','Inconnu','Inconnu','Inconnu','Inconnu','Inconnu','Inconnu','Inconnu','Inconnue','Inconnue']);assert.equal(f.ready,false);
assert.deepEqual([cell(go({note:null}),'note'),cell(go({warranty:{serial:'',end:''}}),'warranty')],[['Aucune','ok'],['Fin inconnue','unknown']]);
assert.equal(cell(go({hardware:null}),'model')[0],'Portable');assert.doesNotThrow(()=>build());
f=go({ad:{...left().ad,DNS:'pc-b2.exemple.test'}});assert.deepEqual([row(f,'dns').state,row(f,'dns').hint],['warn','L’annuaire indique pc-b2.exemple.test']);

// La garantie court encore le dernier jour, comme dans le registre.
for(const [end,state] of [['2026-12-31','warn'],['2026-12-30','warn'],['2026-12-28','ok']])assert.equal(row(go({warranty:{serial:'SN-1',end}}),'warranty').state,state,end);
// Tout ce qui s’affiche « Inconnu » se compte.
assert.equal(go({queue:null,hardware:null}).verdict,'2 données inconnues');
assert.match(row(go({warranty:undefined}),'warranty').hint,/non lu/);assert.match(row(go({warranty:null}),'warranty').hint,/^Rien dans le registre/);

// Un mot de passe ne passe jamais, même donné par erreur.
f=go({ad:{...left().ad,LapsExpires:'2027-02-01T10:00:00Z',password:'Secret-Essai-1',LapsPassword:'Secret-Essai-1'},warranty:{serial:'S',end:'2020-01-01',note:'Secret-Essai-1'}});
assert.equal(cell(f,'laps')[0],'Expire le 1 février 2027');const grid=table(f);assert.doesNotMatch(JSON.stringify([f,grid]),/Secret-Essai/);
// Export privé, sans caractère de contrôle, et qui ne propose aucune suppression.
assert.equal(grid[0][0],'Fichier privé : contient le nom du poste et de la personne');assert.ok(grid.every(r=>r.length===4&&r.every(v=>typeof v==='string')));assert.equal(grid.length,2+f.rows.length+f.warnings.length);
f=go({host:{...host,reachable:true},note:{text:'a\u0000\n=B',label:''}});assert.equal(cell(f,'note')[0],'a  =B');assert.equal(table(f).at(-1)[0],'Avertissement');
assert.doesNotMatch(JSON.stringify([grid,table(f)]),/supprim|effac|détrui/i);
console.log('Dossier de sortie OK · lignes, avertissements, données inconnues et export');
