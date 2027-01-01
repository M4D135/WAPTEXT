'use strict';
// Node seul : découpage d’une liste collée de comptes et de postes fictifs. La recherche se fait dans Rust.
const path=require('node:path'),assert=require('node:assert/strict');
global.window={};
require(path.resolve(__dirname,'../Rust/interface/collage.js'));
const {read,lines,load}=window.wxCollage;
const G=n=>'00000000-0000-4000-8000-'+String(n).padStart(12,'0'),short=r=>r.items.map(i=>[i.line,i.kind,i.value]),why=r=>r.ignored.map(i=>[i.line,i.why]);

let r=read('c.martin\r\n\n  EXEMPLE\\l.bernard \rPC-01$\n“PC-02”\n- PC-03\n12) PC-04\n«\u00a0Claire Martin\u00a0»\n'+G(1).toUpperCase()+'\n{'+G(2)+'}\nS-1-5-21-1-2-3-1104\nc.martin@exemple.test\nCN=Martin\\, Claire,OU=Comptes,DC=exemple,DC=test');
assert.deepEqual(short(r),[[1,'text','c.martin'],[3,'account','EXEMPLE\\l.bernard'],[4,'text','PC-01$'],[5,'text','PC-02'],[6,'text','PC-03'],[7,'text','PC-04'],[8,'text','Claire Martin'],[9,'guid',G(1).toUpperCase()],[10,'guid','{'+G(2)+'}'],[11,'sid','S-1-5-21-1-2-3-1104'],[12,'mail','c.martin@exemple.test'],[13,'dn','CN=Martin\\, Claire,OU=Comptes,DC=exemple,DC=test']]);
assert.deepEqual([r.ignored,r.over],[[],0]);
// Séparateurs : la virgule ne coupe que sur une ligne unique, jamais dans un DN.
assert.deepEqual(short(read('a.un, a.deux;a.trois')).map(x=>x[2]),['a.un','a.deux','a.trois']);
assert.deepEqual(short(read('Martin, Claire\nBernard, Luc')).map(x=>x[2]),['Martin, Claire','Bernard, Luc']);
assert.deepEqual(short(read('CN=A,DC=x;CN=B,DC=x')).map(x=>x[2]),['CN=A,DC=x','CN=B,DC=x']);assert.deepEqual(short(read('a;b\nc')).map(x=>[x[0],x[2]]),[[1,'a'],[1,'b'],[2,'c']]);assert.deepEqual(short(read('CN=A\\;B,DC=x')).length,1);
// Marques invisibles, lignes illisibles. Un doublon garde sa ligne : Rust le nomme dans le résultat.
r=read('\ufeffPC-01\nP\u200bC-02\u200e\npc-01\nPC-01 \n***\n---\n{'+G(1)+'}\n'+G(1));
assert.deepEqual([short(r).map(x=>x[2]),why(r)],[['PC-01','PC-02','pc-01','PC-01','{'+G(1)+'}',G(1)],[[5,'Non reconnu'],[6,'Non reconnu']]]);
assert.deepEqual([read('x'.repeat(257)).items.length,read('x'.repeat(256)).items.length,read(null).items.length,read('  \n \t ').items.length],[0,1,0,0]);
// Tableur : l’en-tête choisit la colonne, sinon la première cellule reconnue, sinon la colonne demandée.
const sheet='Ville\tNom du poste\tNote\nLyon\tPC-01\tx\nNice\t\ty\nBrest\tPC-03\t';
assert.deepEqual([short(read(sheet)).map(x=>x[2]),why(read(sheet))],[['PC-01','PC-03'],[[1,'En-tête'],[3,'Colonne vide']]]);
assert.deepEqual([short(read(sheet,{column:0})).map(x=>x[2]),short(read('\tPC-01\tx\nPC-02\ty')).map(x=>x[2]),short(read('PC-01\tx',{column:1})).map(x=>x[2]),why(read('a\tb',{column:5}))],[['Lyon','Nice','Brest'],['PC-01','PC-02'],['x'],[[1,'Colonne vide']]]);
assert.deepEqual([why(read('Compte\nc.martin')),short(read('Compte')).length,short(read('c.martin\nCompte')).length,why(read('Nom;Login\na;b'))],[[[1,'En-tête']],1,2,[[1,'En-tête']]]);
r=read(Array.from({length:2005},(_,i)=>'pc-'+i).join('\n'));assert.deepEqual([r.items.length,r.over],[2000,5]);assert.deepEqual([read('a\nb\nc',{max:2}).over,read('a\nb',{max:2}).over],[1,0]);
// Ce que Rust reçoit : chaque ligne utile dans son ordre, l’en-tête en moins, le non reconnu sans type.
assert.deepEqual(lines('Compte\nc.martin\n***\nPC-01'),[[2,'text','c.martin'],[3,'','***'],[4,'text','PC-01']]);
assert.deepEqual([lines(''),lines('a\na').length],[[],2]);
// Fichier : UTF-8, sinon Windows. Un fichier trop long ou binaire se refuse avec sa raison.
const file=bytes=>({arrayBuffer:async()=>Uint8Array.from(bytes).buffer});
(async()=>{
 assert.equal(await load(file([0xef,0xbb,0xbf,0x48,0xc3,0xa9])),'Hé');assert.equal(await load(file([0x48,0xe9])),'Hé');
 await assert.rejects(load(file([65,0,66,0])),/pas du texte/);await assert.rejects(load(file(Array(60001).fill(65))),/trop long.*60 000 octets/);
 await assert.rejects(load({size:60001,arrayBuffer:()=>assert.fail('Un fichier trop long ne se lit pas')}),/60 000 octets/);
 console.log('Liste collée OK · séparateurs, tableur, en-têtes, lignes gardées et fichiers')
})().catch(e=>{console.error(e);process.exit(1)});
