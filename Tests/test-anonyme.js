'use strict';
// Node seul : la présentation pour l’extérieur, sur des données fictives.
const path=require('node:path'),assert=require('node:assert/strict'),{under}=require('./mesure.js');
global.window={};require(path.join(__dirname,'../Rust/interface/anonyme.js'));
const {letters,apply,leaks}=window.wxAnonyme;
const freeze=v=>{if(v&&typeof v==='object'){Object.values(v).forEach(freeze);Object.freeze(v)}return v};
const dico=freeze({sites:[
 {code:'LYS',name:'Lyon Sud',aliases:['Sud Lyon'],town:'Lyon'},{code:'LYO',name:'Lyon',aliases:[],town:'Lyon'},
 {code:'STE',name:'Saint-Étienne',aliases:['St Etienne'],town:'Saint-Étienne'},{code:'PA',name:'Paris',aliases:[],town:'Paris'}
],hosts:['PC-01','pc-01.exemple.test','PC-02'],users:['Camille Dupont','cdupont','DEMO\\amartin']});
const page=(rows,more={})=>({title:'',scope:'',source:'',stamp:'',pages:[{title:'',notes:'',items:[{title:'',kind:'table',text:'',rows}]}],...more});
const text=(t,d=dico)=>apply(page([],{title:t}),d).content.title;
const values=(rows,o)=>apply(page(rows),dico,o).content.pages[0].items[0].rows.map(r=>r.value);

// Lettres stables, sans dépendre de l’ordre reçu.
assert.deepEqual([...letters(dico.sites)],[['LYO','Site A'],['LYS','Site B'],['PA','Site C'],['STE','Site D']]);
assert.deepEqual([...letters([...dico.sites].reverse())],[...letters(dico.sites)]);
const many=letters(Array.from({length:30},(_,i)=>({code:'S'+String(i).padStart(2,'0')})));
assert.deepEqual([many.get('S25'),many.get('S26'),many.get('S29')],['Site Z','Site AA','Site AD']);

// Le nom le plus long d’abord, sans casse ni accents, mot entier, accents décomposés compris.
assert.equal(text('Lyon Sud puis LYON, saint etienne et Lyonnais'),'Site B puis Site A, Site D et Lyonnais');
assert.equal(text('Saint-Étienne'.normalize('NFD')),'Site D');
assert.equal(text('Brest',{sites:[{code:'BR1',name:'Port',town:'Brest'},{code:'BR2',name:'Gare',town:'BREST'}]}),'[masqué]');
// Deux lettres : seulement si le code occupe tout le champ.
assert.equal(text('Le PA, le PC et l’IP'),'Le PA, le PC et l’IP');
assert.equal(text('pa'),'Site C');
// Postes, personnes et identifiants reconnus à leur forme, même hors du lexique.
assert.equal(text('PC-01 et PC-010, Camille Dupont, cdupont'),'[masqué] et PC-010, [masqué], [masqué]');
for(const secret of ['PC-01.exemple.test','srv-9.exemple.test','10.1.2.3','fe80::1ff:fe23:4567:890a','2001:db8:0:1:2:3:4:5','a4:5e:60:c1:22:0f','123e4567-e89b-12d3-a456-426614174000','123e4567e89b12d3a456426614174000','jean.petit+essai@exemple.test','admin@serveur','srv.exemple.fr','fe80::1','A4-5E-60-C1-22-0F'])assert.equal(text('Voir '+secret+' vite'),'Voir [masqué] vite',secret);
for(const kept of ['Version 2.6.1.17765','WAPT 2.7','Le 30 décembre 2026 à 14:30','12,5 Gio','Mise à jour 24H2','Taux 1.2.3.400'])assert.equal(text(kept),kept);

// Petits effectifs : strictement entre zéro et le seuil.
assert.deepEqual(values([{label:'a',value:0},{label:'b',value:1},{label:'c',value:'4'},{label:'d',value:5},{label:'e',value:'texte'},{label:'f',value:null}]),[0,'< 5','< 5',5,'texte',null]);
assert.deepEqual(values([{label:'a',value:2},{label:'b',value:3}],{small:3}),['< 3',3]);
// Seule masquée, elle se retrouverait par le total : la suivante l’est aussi, sans laisser croire qu’elle est petite.
const split=[{label:'A',value:2},{label:'B',value:20},{label:'C',value:30}];
assert.deepEqual(values(split),['< 5',20,30]);
assert.deepEqual(values([...split,{label:'Total',value:'52'}]),['< 5','[masqué]',30,'52']);
assert.deepEqual(values([{label:'A',value:1},...split,{label:'Total',value:53}]),['< 5','< 5',20,30,53]);
assert.deepEqual(values([split[1],split[0],{label:'Zéro',value:0},split[2],{label:'Ensemble',value:52}]),['[masqué]','< 5',0,30,52]);
assert.deepEqual(values([split[0],split[2],split[1],{label:'Total',value:60}]),['< 5',30,'[masqué]',60]);
// Le total est sur une autre page, écrit à la française.
const far=apply({title:'',pages:[{title:'',items:[{rows:[{label:'A',value:3},{label:'B',value:700},{label:'C',value:'1 000'}]}]},{title:'',items:[{rows:[{label:'Postes',value:'1\u202f703'}]}]}]},dico).content;
assert.deepEqual(far.pages[0].items[0].rows.map(r=>r.value),['< 5','[masqué]','1 000']);

const base=freeze({title:'Lyon Sud',scope:'Sites de Lyon',source:'srv.exemple.test',stamp:'30 décembre 2026',pages:[{title:'PC-01 à Lyon',notes:'Appeler Camille Dupont',items:[
 {title:'Répartition',kind:'bar',text:'AD et IP restent',rows:[{label:'Lyon',value:12,site:'LYO'},{label:'PA',value:2,site:'PA'},{label:'PC-02',value:'DEMO\\amartin',site:null}]}]}]});
const done=apply(base,dico),out=done.content;
assert.deepEqual([out.title,out.scope,out.source,out.stamp,out.pages[0].title,out.pages[0].notes],['Site B','Périmètre masqué','Source masquée','30 décembre 2026','[masqué] à Site A','']);
assert.deepEqual(out.pages[0].items[0].rows,[{label:'Site A',value:12,site:'Site A'},{label:'Site C',value:'< 5',site:'Site C'},{label:'[masqué]',value:'[masqué]',site:null}]);
assert.deepEqual([done.notes,done.hidden],[1,{hosts:2,users:1,small:1}]);
assert.deepEqual(done.map[1],{letter:'Site B',code:'LYS',name:'Lyon Sud'});
assert.equal(base.pages[0].items[0].rows[1].value,2);
// Un site inconnu du lexique ne passe pas en clair.
assert.equal(apply(page([{label:'x',value:9,site:''}]),dico).content.pages[0].items[0].rows[0].site,'[masqué]');

// La relecture trouve tout avant, rien après, avec le même seuil.
const kinds=new Set(leaks(base,dico).map(l=>l.kind));
for(const k of ['site','poste','personne','notes','petit effectif'])assert(kinds.has(k),k);
assert.deepEqual(leaks(out,dico),[]);
const four=page([{label:'a',value:4}]);
assert.deepEqual([leaks(four,dico,{small:3}),leaks(four,dico)],[[],[{where:'page 1, élément 1, ligne 1',kind:'petit effectif',excerpt:'4'}]]);
assert.deepEqual(leaks(page([{label:'a',value:5},{label:'b',value:0}]),dico),[]);
// Elle ne partage pas la découpe d’apply : les écritures voisines d’un nom ressortent.
for(const near of ['PC_01','PC 01','pc01','SaintEtienne'])assert.equal(leaks(page([],{title:'Voir '+near}),dico).length,1,near);
for(const [k,t] of [['messagerie','a@b.test'],['adresse IP','10.1.2.3'],['UUID','123e4567-e89b-12d3-a456-426614174000']])assert(leaks(page([],{title:t}),dico).some(l=>l.kind===k),k);
assert.deepEqual(leaks(page([],{title:'Version 2.6.1, taux 1.2.3.400, AD et IP'}),dico),[]);
for(const v of [null,undefined,{},{pages:'x'},{pages:[null]}])assert.deepEqual(leaks(v,null),[]);
assert.deepEqual(apply({title:'x'},null).content.title,'x');

const big={sites:Array.from({length:200},(_,i)=>({code:'S'+i,name:'Ville '+i,aliases:[],town:''})),hosts:Array.from({length:10000},(_,i)=>'PC-'+i),users:[]};
const wide=page(big.hosts.map(h=>({label:'Poste '+h,value:10})));let last;
under(500,()=>{last=apply(wide,big)},'masquage de 10 000 lignes');
assert.equal(last.hidden.hosts,10000);
under(500,()=>assert.deepEqual(leaks(last.content,big),[]),'relecture de 10 000 lignes');
console.log('Présentation anonyme OK');
