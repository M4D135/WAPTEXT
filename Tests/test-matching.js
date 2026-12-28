'use strict';
// Node seul, sur la copie des sources fournie dans l'archive.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const script=['../Rust/interface/matching.js','../../v333/interface/matching.js']
 .map(p=>path.resolve(__dirname,p)).find(p=>fs.existsSync(p));
assert.ok(script,'Le module matching.js est absent de la distribution.');
global.window={};
require(script);
const {index,report}=window.wxMatch;
const alpha=Object.freeze({name:'PC01',fqdn:'pc01.alpha.test.',uuid:'U-01'});
const beta=Object.freeze({name:'pc01',fqdn:'pc01.beta.test',uuid:'U-02'});
const seul=Object.freeze({name:'PC02',fqdn:'pc02.exemple.test',uuid:'W:3'});
const sansUUID=Object.freeze({fqdn:'PC03.exemple.test.'});
const nomDNS=Object.freeze({name:'PC04.Exemple.test.'});
const a=Object.freeze({name:'PC05',uuid:'Duplique',fqdn:'pc05.exemple.test'});
const b=Object.freeze({name:'PC06',uuid:'DUPLIQUE',fqdn:'pc05.exemple.test'});
const by=index(Object.freeze([alpha,beta,seul,sansUUID,nomDNS,a,b,null]));
function verify(columns,values,expected,duplicates=0,unmatched=0,ambiguous=0,column=columns[0]){
 const got=report(by,columns,values);
 assert.deepEqual(got,{supported:true,hosts:expected,duplicates,unmatched,ambiguous,column});
 got.hosts.forEach((v,i)=>assert.equal(v,expected[i],'Le poste doit être une référence originale.'));
 assert.equal(got.hosts.length+duplicates+unmatched+ambiguous,values.length)
}
// Colonnes réelles d'un rapport de logiciels WAPT. Le champ name désigne le logiciel.
const columns=['computer_name','host_id (uuid)','host_status','install_date','last_seen_on','name','version'];
const row=(name,id,software)=>[name,id,'OK','2026-03-19','2026-04-04',software,'2.1'];
verify(columns,[
 row('PC01','u-01','PC02'),row('pc01','U-01','PC01'),row('pc01','U-02','Application'),
 row('PC02','inconnu','PC02'),row('PC02','u-01','PC01'),row('PC01','','PC01'),row('PC03.','','PC01')
],[alpha,beta,sansUUID],1,1,2,'host_id (uuid)');
verify(['UUID'],[['u-01'],['U-02'],['w:3'],['duplique'],[''],['inconnu']],[alpha,beta,seul],0,2,1);
verify(['computer_name'],[[' pc02. '],['PC02'],['PC01'],['pc01.BETA.TEST.'],['PC03'],['pc04.exemple.test'],['PC02.autre.test'],['PC02|PC03'],[''],[null]],
 [seul,beta,sansUUID,nomDNS],1,4,1);
verify(['FQDN'],[['pc01.alpha.test'],['PC01.BETA.TEST.'],['pc05.exemple.test'],['pc01'],['pc01.ailleurs.test']],[alpha,beta],0,2,1);
verify(['Poste','computer_fqdn'],[['pc01','pc01.beta.test'],['pc01','pc01.alpha.test'],['pc02','pc01.alpha.test'],['pc02','pc02.ailleurs.test'],['pc02','']],
 [beta,alpha,seul],0,1,1,'computer_fqdn');
verify(['uuid','host_uuid'],[['u-01','U-01'],['u-01','U-02']],[alpha],0,0,1);
verify(['computer_name','Poste'],[['PC02','PC03'],['pc02','PC02.']],[seul],0,0,1);
verify(['uuid','computer_fqdn'],[['u-01','pc01.beta.test'],['U-02','PC01.BETA.TEST.']],[beta],0,0,1);
for(const label of ['host_id','host_uuid','host.uuid','UUID du poste','UUID de l’ordinateur','computer_uuid']){
 verify([label],[['w:3']],[seul]);
}
for(const label of ['computer name','Nom du poste','Nom de l’ordinateur','nom d’hôte','Host Name','ordinateur','host_info/computer_name','host_computer_name']){
 verify([label],[['Pc02']],[seul])
}
for(const label of ['Computer FQDN','Nom DNS complet','host_computer_fqdn','host_info.computer_fqdn']){
 verify([label],[['pc01.alpha.test.']],[alpha])
}
for(const cols of [['name','version'],['nom','logiciel','id'],['software_name','package_uuid'],['utilisateur','adresse IP'],['Identifiant','Nom complet'],[]]){
 assert.deepEqual(report(by,cols,[cols.map(()=>'PC02')]),{supported:false,hosts:[],duplicates:0,unmatched:0,ambiguous:0,column:''})
}
verify(['Poste'],[],[]);
verify(['Poste'],[null,[],['PC02','surplus'],[{}],[['PC02']],['*'],['PC02..'],['pc02/exemple'] ],[],0,8);
const devices=Array.from({length:2137},(_,i)=>({name:'PC'+i,uuid:'UUID-'+i}));
const lines=devices.flatMap(d=>[[d.name,d.uuid],[d.name.toLowerCase(),d.uuid.toLowerCase()]]);
const many=report(index(devices),['computer_name','uuid'],lines);
assert.equal(many.hosts.length,2137);assert.equal(many.duplicates,2137);
many.hosts.forEach((v,i)=>assert.equal(v,devices[i]));
assert.equal(many.ambiguous+many.unmatched,0);
console.log('Rapprochement WAPT vérifié · 4 274 lignes, 2 137 références d’origine, alias, conflits et homonymes.');
