'use strict';
process.env.TZ='Europe/Paris';
// Node seul : la comparaison de postes, avec lectures refusées et valeurs multiples.
const path=require('node:path'),assert=require('node:assert/strict'),{under}=require('./mesure.js');
global.window={};
require(path.resolve(__dirname,'../Rust/interface/comparer.js'));
const {build,majority,common,text,identity,hardware,packages,software,updates,UNREAD}=window.wxComparer;
const GIB=1024**3;
const cols=(...titles)=>titles.map((title,i)=>({key:'c'+i,title}));
const lines=(...pairs)=>({state:'ok',rows:pairs.map(([key,value,info])=>({key,label:key,value,info}))});
const one=(titles,...values)=>build({columns:cols(...titles),sections:[{key:'s',title:'Section',values}]});
const show=r=>r.sections[0].rows.map(x=>x.key+' '+x.cells.map(c=>c.text).join('|')+(x.different?' !':'')+(x.unknown?' ?':''));

let r=one(['A','B'],lines(['x','1'],['y','2'],['z','3'],['m','Texte É']),lines(['x','1'],['y','9'],['w','4'],['m','texte e']));
assert.deepEqual(show(r),['m Texte É|texte e','w –|4 !','x 1|1','y 2|9 !','z 3|– !']);
assert.deepEqual([r.different,r.sections[0].counts,r.notes],[3,{different:3,unknown:0,same:2},[]]);

// Une colonne refusée ne crée pas d’écart et n’en cache pas un.
r=one(['A','B','C'],lines(['x','1'],['y','2']),UNREAD,lines(['x','1'],['y','3']));
assert.deepEqual(show(r),['x 1|Inconnu|1 ?','y 2|Inconnu|3 !']);assert.deepEqual(r.sections[0].counts,{different:1,unknown:1,same:0});
assert.match(r.notes.join(),/ne sont pas des absences/);
assert.deepEqual(show(one(['A','B'],undefined,lines(['x','1']))),['x Inconnu|1 ?']);
assert.deepEqual(show(one(['A','B'],{state:'ok'},lines(['x','1']))),['x Inconnu|1 ?'],'une lecture sans liste n’est pas une liste vide');
assert.deepEqual(show(one(['A','B'],lines(),lines(['x','1']))),['x –|1 !']);
// Même logiciel en plusieurs versions : l’ordre reçu ne compte pas.
r=one(['A','B'],lines(['x','10.2'],['x','9.1'],['x','9.1']),lines(['x','9.1'],['x','10.2']));assert.deepEqual(show(r),['x 9.1 / 10.2|9.1 / 10.2']);
assert.deepEqual(show(one(['A','B'],lines(['x','9.1'],['x','10.2']),lines(['x','10.2']))),['x 9.1 / 10.2|10.2 !']);
r=one(['A','B'],lines(['n','PC-01',true]),lines(['n','PC-02',true]));assert.deepEqual(show(r),['n PC-01|PC-02']);assert.deepEqual(r.sections[0].counts,{different:0,unknown:0,same:0});
assert.deepEqual(one(['A'],lines(['x','1'])).sections,[]);assert.equal(one(['A','B','C','D','E'],...Array(5).fill(lines(['x','1']))).columns.length,4);
r=build({columns:cols('A','B'),sections:[{key:'k',title:'K',keep:true,values:[lines(['z','1'],['a','2']),lines(['a','2'])]}]});assert.deepEqual(show(r),['z 1|– !','a 2|2']);
assert.doesNotThrow(()=>build({}));

// Logiciels : la version change, l’année et l’architecture désignent un autre produit.
const soft=(...list)=>software(list.map(([name,version])=>({name,version}))).rows.map(x=>x.label+' = '+x.value);
assert.deepEqual(soft(['7-Zip 23.01 (x64)','23.01'],['Mozilla Firefox (x64 fr)','128.0'],['Microsoft Visual C++ 2013 Redistributable (x86) - 12.0.30501','12.0.30501.0'],['Microsoft Visual C++ 2010  x64 Redistributable - 10.0.40219','10.0.40219'],['Node.js',''],['Outil v2.1.4','2.1.4'],['Notepad++ (64-bit x64)','8.6'],['1.2.3','1.2.3'],['Office 16 Click-to-Run','16.0.1'],['Pilote 5','5'],['Kit Windows 10 v1','1'],['Suite 2013','2013'],['Outil (3.4)','3.4']),
 ['7-Zip (x64) = 23.01','Mozilla Firefox (x64 fr) = 128.0','Microsoft Visual C++ 2013 Redistributable (x86) = 12.0.30501.0','Microsoft Visual C++ 2010 x64 Redistributable = 10.0.40219','Node.js = Version inconnue','Outil = 2.1.4','Notepad++ (64-bit x64) = 8.6','1.2.3 = 1.2.3','Office 16 Click-to-Run = 16.0.1','Pilote = 5','Kit Windows 10 = 1','Suite 2013 = 2013','Outil = 3.4']);
const pair=(a,b)=>build({columns:cols('A','B'),sections:[{key:'software',title:'Logiciels',values:[software(a),software(b)]}]});
r=pair([{name:'7-Zip 23.01 (x64)',version:'23.01'},{name:'Visual C++ 2010',version:'10.0'}],[{name:'7-zip 22.00 (X64)',version:'22.00'},{name:'Visual C++ 2013',version:'12.0'}]);
assert.deepEqual(show(r),['7-zip x64 23.01|22.00 !','visual c++ 2010 10.0|– !','visual c++ 2013 –|12.0 !']);
assert.deepEqual(show(pair([{name:'Outil',version:''}],[{name:'Outil',version:'1'}])),['outil Version inconnue|1 !']);
// Sans version lue, deux noms qui ne diffèrent que par leur numéro restent deux logiciels.
assert.deepEqual(software([{name:'Outil 10.0',version:''},{name:'Outil 11.0',version:''}]).rows.map(x=>x.label),['Outil 10.0','Outil 11.0']);

// Paquets : celui de la machine n’est pas un écart, une erreur sur la même version en est un.
const host=n=>({name:'PC-0'+n,fqdn:'pc-0'+n+'.exemple.test',uuid:'U'+n});
r=build({columns:cols('A','B'),sections:[{key:'p',title:'Paquets',values:[packages([{name:'pc-01.exemple.test',version:'5'},{name:'xx-outil',version:'1.0-1',status:'OK'},{name:'xx-autre',version:'2'},{name:''}],host(1)),packages([{name:'PC-02.exemple.test',version:'9'},{name:'XX-outil',version:'1.0-1',status:'ERROR'},{name:'xx-autre',version:'2',status:'Installé'}],host(2))]}]});
assert.deepEqual(show(r),['paquet de la machine 5|9','xx-autre 2|2','xx-outil 1.0-1|1.0-1 · ERROR !']);
r=build({columns:cols('A','B'),sections:[{key:'a',title:'A',values:[lines(['x','1']),lines(['x','1'])]},{key:'b',title:'B',values:[lines(['x','1']),UNREAD]}]});assert.equal(r.notes.length,1,'une seule section non lue suffit pour prévenir');
assert.equal(packages([{name:'a',status:''}]).rows[0].value,'Version inconnue');
r=build({columns:cols('A','B'),sections:[{key:'u',title:'Correctifs',values:[updates([{version:'KB1',name:'Correctif 1',status:'OK'},{version:'KB2',name:'KB2',status:''}]),updates([{version:'kb1',name:'Autre titre',status:'Installée'}])]}]});
assert.deepEqual(r.sections[0].rows.map(x=>[x.label,x.cells.map(c=>c.text).join('|')]),[['KB1 · Correctif 1','OK|Installée'],['KB2','État inconnu|–']]);
for(const f of [identity,hardware,packages,software,updates])assert.equal(f(null),UNREAD,f.name);

// Identité et matériel : le nom diffère toujours, ce n’est pas un écart.
const wide=o=>({manufacturer:'Exemple',model:'M1',serial:'S1',cpu:'P',memory:16.9*GIB,os:'Windows 11 Pro',osRelease:'23H2',osVersion:'10.0.22631.1',drives:[{name:'c:',size:476.4*GIB,free:20.04*GIB},{name:''}],...o});
r=build({columns:[{title:'A',at:null},{title:'B',at:0}],sections:[{key:'identity',title:'Identité',keep:true,values:[identity({...host(1),ou:'OU=A',version:'2.6',user:'c.martin',ip:'10.0.0.1',contact:'2026-12-30',inventory:'2026-12-30'}),identity({...host(2),ou:'OU=B',version:'2.6',user:'a.petit',ip:'10.0.0.2',contact:'2026-12-29',inventory:'2026-12-28'})]},{key:'hardware',title:'Matériel',keep:true,values:[hardware(wide()),hardware(wide({serial:'S2',boot:'2026-12-01',memory:17.1*GIB,model:'M2',osVersion:'10.0.19045.1',drives:[{name:'C:',size:476.3*GIB,free:90*GIB}]}))]}]});
const changed=r.sections.map(s=>s.rows.filter(x=>x.different).map(x=>x.key).join());assert.deepEqual(changed,['ou','model,osVersion']);
assert.equal(r.different,3);assert.deepEqual(r.notes.map(n=>n.slice(0,8)),['Modèles ','Versions']);
const cell=k=>r.sections[1].rows.find(x=>x.key===k).cells.map(c=>c.text).join('|');
assert.deepEqual([cell('memory'),cell('disk C:'),cell('free C:'),cell('osVersion'),cell('bios')],['17 Gio|17 Gio','476 Gio|476 Gio','20 Gio|90 Gio','23H2 · 10.0.22631.1|23H2 · 10.0.19045.1','–|–']);
assert.deepEqual(text(r).split('\r\n').map(l=>l.split('\t')[0]),['Champ','Date du relevé','','Identité','Unité','','Matériel','Modèle','Version de Windows']);
assert.equal(text(r).split('\r\n')[4],'Unité\tOU=A\tOU=B');assert.ok(text(r,true).split('\r\n').length>20);
assert.equal(text(one(['A\tB','C\nD'],lines(['x','1\n2']),lines(['x','3']))),'Champ\tA B\tC D\r\n\r\nSection\r\nx\t1 2\t3');
assert.equal(text(one(['A','B'],lines(['x','1']),lines(['x','1']))),'Champ\tA\tB');

// Majorité du site : plus de la moitié, au moins cinq mesures, le poste comparé exclu.
const fleet=(...v)=>v.map((version,i)=>({name:'P'+i,version}));
const major=list=>{const m=majority(list[0],list,[{key:'version',label:'Agent WAPT',value:h=>h.version}]).rows[0];return [m.value,m.share,m.unknown===true]};
assert.deepEqual(major(fleet('9','1','1','1','2','2')),['1','3 sur 5',false]);
assert.deepEqual(major(fleet('1','1','1','2','2','3')),['','Pas de majorité sur 5',true]);
assert.deepEqual(major(fleet('9','1','1','2','2')),['','Pas de majorité sur 4',true]);
assert.deepEqual(major(fleet('9','1','1','1','1')),['','Pas de majorité sur 4',true]);
assert.deepEqual(major(fleet('9','1','1','1','2','2','2')),['','Pas de majorité sur 6',true]);
assert.deepEqual(major(fleet('9','','')),['','Aucune valeur',true]);
const list=fleet('9','1','1','1','1','1'),fields=[{key:'version',label:'Agent WAPT',value:h=>h.version}];
r=build({columns:cols('P0','Majorité'),sections:[{key:'identity',title:'Identité',values:[{state:'ok',rows:[{key:'version',label:'Agent WAPT',value:'9'}]},majority(list[0],list,fields)]}]});assert.deepEqual(show(r),['version 9|1 !']);
r=build({columns:cols('P0','Majorité'),sections:[{key:'identity',title:'Identité',values:[{state:'ok',rows:[{key:'version',label:'Agent WAPT',value:'9'}]},majority(list[0],list.slice(0,3),fields)]}]});assert.deepEqual(show(r),['version 9|Inconnu ?'],'sans majorité, pas d’écart');

// Une liste partielle compare ce qu’elle montre. Ce qui n’y figure pas reste inconnu.
const some=(...pairs)=>({...lines(...pairs),state:'partial'});
r=one(['A','B'],lines(['x','1'],['y','2']),some(['x','9'],['w','4']));assert.deepEqual(show(r),['w –|4 !','x 1|9 !','y 2|Inconnu ?']);
assert.match(r.notes.join(),/ne sont pas des absences/);assert.deepEqual(r.sections[0].read,[true,false]);

// Majorité de plusieurs listes : présent partout, absent presque partout, partagé en deux, version sans majorité.
const list5=[['a','1'],['b','1'],['c','1']],held=[lines(...list5).rows,lines(['a','1'],['b','2']).rows,lines(['a','2'],['b','3'],['d','1']).rows,lines(['a','1'],['b','4'],['d','1'],['e','1',true]).rows];
r=one(['Poste','Site'],lines(['a','1'],['c','1']),common(held));
assert.deepEqual(show(r),['a 1|1','b –|Inconnu ?','c 1|– !','d –|Inconnu ?'],'moitié tout juste : pas de majorité');

const big=n=>software(Array.from({length:4000},(_,i)=>({name:'Produit '+i+' '+n+'.'+i+' (x64)',version:n+'.'+i})));
under(900,()=>{r=build({columns:cols('A','B','C','D'),sections:[{key:'s',title:'S',values:[big(1),big(2),big(1),UNREAD]}]})},'16 000 logiciels');
assert.equal(r.different,4000);
console.log('Comparaison OK · écarts, lectures refusées, logiciels, paquets, majorité, copie');
