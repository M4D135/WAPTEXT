'use strict';
// Node seul : liste collée de comptes et de postes fictifs, rapprochement sans choix automatique.
const path=require('node:path'),assert=require('node:assert/strict');
global.window={};
require(path.resolve(__dirname,'../Rust/interface/collage.js'));
const {read,match,verdict,table,summary}=window.wxCollage;
const G=n=>'00000000-0000-4000-8000-'+String(n).padStart(12,'0'),short=r=>r.items.map(i=>[i.line,i.kind,i.value]),why=r=>r.ignored.map(i=>[i.line,i.why]);

let r=read('c.martin\r\n\n  EXEMPLE\\l.bernard \rPC-01$\n“PC-02”\n- PC-03\n12) PC-04\n«\u00a0Claire Martin\u00a0»\n'+G(1).toUpperCase()+'\n{'+G(2)+'}\nS-1-5-21-1-2-3-1104\nc.martin@exemple.test\nCN=Martin\\, Claire,OU=Comptes,DC=exemple,DC=test');
assert.deepEqual(short(r),[[1,'text','c.martin'],[3,'account','EXEMPLE\\l.bernard'],[4,'text','PC-01$'],[5,'text','PC-02'],[6,'text','PC-03'],[7,'text','PC-04'],[8,'text','Claire Martin'],[9,'guid',G(1).toUpperCase()],[10,'guid','{'+G(2)+'}'],[11,'sid','S-1-5-21-1-2-3-1104'],[12,'mail','c.martin@exemple.test'],[13,'dn','CN=Martin\\, Claire,OU=Comptes,DC=exemple,DC=test']]);
assert.deepEqual([r.ignored,r.over],[[],0]);
// Séparateurs : la virgule ne coupe que sur une ligne unique, jamais dans un DN.
assert.deepEqual(short(read('a.un, a.deux;a.trois')).map(x=>x[2]),['a.un','a.deux','a.trois']);
assert.deepEqual(short(read('Martin, Claire\nBernard, Luc')).map(x=>x[2]),['Martin, Claire','Bernard, Luc']);
assert.deepEqual(short(read('CN=A,DC=x;CN=B,DC=x')).map(x=>x[2]),['CN=A,DC=x','CN=B,DC=x']);assert.deepEqual(short(read('a;b\nc')).map(x=>[x[0],x[2]]),[[1,'a'],[1,'b'],[2,'c']]);assert.deepEqual(short(read('CN=A\\;B,DC=x')).length,1);
// Marques invisibles, doublons annoncés, lignes illisibles.
r=read('\ufeffPC-01\nP\u200bC-02\u200e\npc-01\nPC-01 \n***\n---\n{'+G(1)+'}\n'+G(1));
assert.deepEqual([short(r).map(x=>x[2]),why(r)],[['PC-01','PC-02','{'+G(1)+'}'],[[3,'Déjà à la ligne 1'],[4,'Déjà à la ligne 1'],[5,'Non reconnu'],[6,'Non reconnu'],[8,'Déjà à la ligne 7']]]);
assert.deepEqual([read('x'.repeat(257)).items.length,read('x'.repeat(256)).items.length,read(null).items.length,read('  \n \t ').items.length],[0,1,0,0]);
// Tableur : l’en-tête choisit la colonne, sinon la première cellule reconnue, sinon la colonne demandée.
const sheet='Ville\tNom du poste\tNote\nLyon\tPC-01\tx\nNice\t\ty\nBrest\tPC-03\t';
assert.deepEqual([short(read(sheet)).map(x=>x[2]),why(read(sheet))],[['PC-01','PC-03'],[[1,'En-tête'],[3,'Colonne vide']]]);
assert.deepEqual([short(read(sheet,{column:0})).map(x=>x[2]),short(read('\tPC-01\tx\nPC-02\ty')).map(x=>x[2]),short(read('PC-01\tx',{column:1})).map(x=>x[2]),why(read('a\tb',{column:5}))],[['Lyon','Nice','Brest'],['PC-01','PC-02'],['x'],[[1,'Colonne vide']]]);
assert.deepEqual([why(read('Compte\nc.martin')),short(read('Compte')).length,short(read('c.martin\nCompte')).length,why(read('Nom;Login\na;b'))],[[[1,'En-tête']],1,2,[[1,'En-tête']]]);
r=read(Array.from({length:2005},(_,i)=>'pc-'+i).join('\n'));assert.deepEqual([r.items.length,r.over],[2000,5]);assert.deepEqual([read('a\nb\nc',{max:2}).over,read('a\nb',{max:2}).over],[1,0]);

const user=(n,name,login,o)=>Object.freeze({guid:G(n),type:'user',name,login,upn:login+'@exemple.test',dn:'CN='+name+',OU=Comptes,DC=exemple,DC=test',sid:'S-1-5-21-1-2-3-'+n,...o});
const pc=(n,name,o)=>Object.freeze({guid:G(n),type:'computer',name,login:name+'$',dns:name.toLowerCase()+'.exemple.test',dn:'CN='+name+',OU=Postes,DC=exemple,DC=test',sid:'S-1-5-21-1-2-3-'+n,...o});
const O=[user(1,'Claire Martin','c.martin',{mail:'claire.martin@exemple.test'}),user(2,'Luc Bernard','l.bernard'),user(3,'Luc Bernard','l.bernard2'),user(4,'Hélène Roux','h.roux'),pc(11,'PC-01'),pc(12,'PC-02'),{guid:G(20),type:'group',name:'Atelier',login:'Atelier'},{name:'sans identifiant',login:'orphelin'}];
const go=(text,o)=>match(read(text).items,O,o),states=x=>x.rows.map(l=>[l.state,...l.objects.map(v=>Number(v.guid.slice(-2)))]);
// Toutes les écritures d’un même objet.
for(const [text,n] of [['c.martin',1],['C.MARTIN',1],['claire martin',1],['MARTIN Claire',1],['Martin, Claire\nx',1],['EXEMPLE\\c.martin',1],['c.martin@exemple.test',1],['claire.martin@exemple.test',1],['helene roux',4],['pc-01',11],['PC-01$',11],['pc-01.exemple.test',11],['EXEMPLE\\PC-01$',11],['{'+G(1)+'}',1],['s-1-5-21-1-2-3-12',12],['cn=claire martin, ou=comptes, dc=exemple, dc=test',1],['CN=Claire Martin,OU=Comptes,DC=exemple,DC=test',1]])assert.deepEqual(states(go(text,{domain:'exemple'}))[0],['found',n],text);
// Homonymes, absents, autre domaine, type inattendu, doublon : rien n’est choisi.
let m=go('Luc Bernard\nl.bernard\nabsent\nAUTRE\\c.martin\nPC-01\nc.martin\nClaire Martin\nAtelier',{expected:'user',domain:'EXEMPLE'});
assert.deepEqual(states(m),[['ambiguous',2,3],['found',2],['absent'],['absent'],['type',11],['found',1],['duplicate',1],['type',20]]);
assert.deepEqual([m.counts,m.selection,m.over],[{found:2,ambiguous:1,absent:2,type:2,duplicate:1},[G(2),G(1)],0]);
assert.deepEqual(m.rows.map(verdict),['2 réponses, à préciser','Trouvé','Absent','Autre domaine','Type inattendu : ordinateur','Trouvé','Même objet que la ligne 6','Type inattendu : groupe']);
assert.deepEqual([table(m).rows[0],table(m).rows[3],table(m).columns.length],[['1','Luc Bernard','2 réponses, à préciser','Luc Bernard | Luc Bernard'],['4','AUTRE\\c.martin','Autre domaine',''],4]);
assert.equal(summary(m),'2 trouvés · 1 à préciser · 2 absents · 2 d’un autre type · 1 en double');assert.equal(m.rows[1].objects[0],O[1]);
assert.deepEqual([states(go('orphelin'))[0],states(go('AUTRE\\c.martin'))[0],states(match(null,O)),states(match(read('a').items,null))[0]],[['absent'],['found',1],[],['absent']]);
// Un homonyme du mauvais type ne gêne pas le bon.
const mixed=[...O,pc(13,'c.martin')];assert.deepEqual([match(read('c.martin').items,mixed,{expected:'user'}).rows[0].state,match(read('c.martin').items,mixed).rows[0].state],['found','ambiguous']);
// Cent au plus, le reste est annoncé.
const crowd=Array.from({length:30000},(_,i)=>pc(i,'POSTE-'+i)),pasted=read(crowd.slice(0,2000).map(o=>o.name).join('\n')).items,t0=performance.now();m=match(pasted,crowd);
assert.deepEqual([m.counts.found,m.selection.length,m.over,summary(m)],[2000,100,1900,(2000).toLocaleString('fr-FR')+' trouvés · '+(1900).toLocaleString('fr-FR')+' non sélectionnés au-delà de 100']);assert.equal(match(pasted.slice(0,100),crowd).over,0);
console.log('Liste collée OK · lecture, tableur, doublons, homonymes, types et 2 000 lignes contre 30 000 objets ('+Math.round(performance.now()-t0)+' ms)')
