'use strict';
// Node seul : le moteur de recherche ne touche ni au document ni au relevé.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const script=['../Rust/interface/recherche.js','../../v333/interface/recherche.js']
 .map(p=>path.resolve(__dirname,p)).find(p=>fs.existsSync(p));
assert.ok(script,'Le module recherche.js est absent de la distribution.');
global.window={};
require(script);
const {create,fold,ipv4}=window.wxRecherche;
const NOW=new Date(2026,11,30,18,24).getTime(),HOUR=3600000,DAY=24*HOUR;
const states=new Map([['erreur','error'],['error','error'],['a mettre a jour','to-upgrade'],['mise a jour','to-upgrade'],['maj','to-upgrade'],['ok','ok'],['a jour','ok']]);
const fields=[
 {key:'name',name:'poste',title:'Poste',aliases:['nom'],value:r=>fold(r.name)},
 {key:'site',name:'site',title:'Site métier',type:'exact',value:r=>fold(r.site)},
 {key:'status',name:'statut',title:'État WAPT',aliases:['etat'],state:v=>states.get(v)||'',label:c=>({error:'Erreur','to-upgrade':'À mettre à jour',ok:'À jour'})[c],value:r=>fold(r.status)},
 {key:'os',name:'os',title:'Système',aliases:['système'],value:r=>fold(r.os)},
 {key:'user',name:'utilisateur',title:'Utilisateur',value:r=>fold(r.user),marks:{conflit:{title:'plusieurs utilisateurs relevés',test:r=>r.conflict===true}}},
 {key:'contact',name:'contact',title:'Dernier contact',type:'date',value:r=>r.contact,shown:r=>r.contact===null?'':new Date(r.contact).toLocaleString('fr-FR')},
 {key:'ip',name:'ip',title:'Adresse IP',type:'ip',value:r=>fold(r.ip)},
 {key:'disk',name:'libre',title:'Espace libre',type:'number',units:{go:2**30,mo:2**20},unit:'go',labels:{go:'Gio',mo:'Mio'},example:'<10go',value:r=>r.disk}
];
const engine=create({fields,words:r=>fold([r.name,r.site,r.os,r.user,r.ip].join(' ')),names:r=>[fold(r.name).split('.')[0],fold(r.fqdn).replace(/\.$/,'')],now:()=>NOW});
const row=(name,o={})=>Object.freeze({name,fqdn:name.toLowerCase()+'.exemple.test',site:'AA',status:'ok',os:'Windows 11 Professionnel',user:'',contact:NOW-HOUR,ip:'10.1.2.10',disk:null,...o});
const rows=[
 row('PC-01',{status:'error',user:'EXEMPLE\\anne.dupont',disk:5*2**30}),
 row('PC-02',{status:'to-upgrade',site:'BB',contact:NOW-40*DAY,ip:'10.1.3.7',disk:200*2**30}),
 row('PC-03',{os:'Windows 10 Pro',site:'AAB',contact:null,ip:'192.0.2.20, 10.9.0.1',conflict:true,user:'Élodie Rivière'}),
 row('PC-04',{site:'',contact:new Date(2026,11,24,0,0).getTime(),ip:'169.254.7.7',os:''}),
 row('PC-05',{site:'site|double',contact:NOW+3*DAY,ip:'110.1.2.10',status:''}),
 row('PC-06',{contact:NOW-30*DAY,ip:'fe80::1c2:3',status:'error',os:'Windows 11 Entreprise'})
];
const names=(q,list=rows)=>{const {conditions,error}=engine.read(q);assert.equal(error,'',q);return list.filter(engine.matcher(conditions)).map(r=>r.name.slice(-1)).join('')};
const error=q=>{const r=engine.read(q);assert.ok(r.error,q+' devrait être refusé');assert.deepEqual(r.conditions,[]);return r.error};
const one=q=>{const r=engine.read(q);assert.equal(r.error,'',q);assert.equal(r.conditions.length,1,q);return r.conditions[0]};

// La grammaire d’origine garde le même sens.
for(const [q,expected] of [
 ['','123456'],['  ','123456'],['windows','1236'.replace('6','56')],['WINDOWS 11','1256'],['"windows 11"','1256'],['-windows','4'],
 ['pc-01','1'],['PC-01|pc-02','12'],['PC-01 | PC-03','13'],['PC-01|','1'],['pc-0|pc-02','2'],['pc-03.exemple.test.|x','3'],['-PC-01|PC-02','3456'],
 ['site:AA','16'],['site:aa -os:entreprise','1'],['site:"site|double"','5'],['os:"windows 10"','3'],['système:10','3'],['nom:pc-04','4'],
 ['utilisateur:"élodie rivière"','3'],['utilisateur:elodie','3'],['ip:10.1.2.10','1'],['ip:10.9','3'],['statut:erreur','16'],['etat:error','16'],
 ['statut:"mise a jour"','2'],['statut:"À mettre à jour"','2'],['fe80::1c2:3','6'],['contact:24/12/2026','4'],['-','123456'.slice(0,6)]
])assert.equal(names(q),expected,q);
// Un état traduit ne se confond pas avec un autre dont il partage les mots.
assert.equal(names('statut:"à jour"'),'34');
assert.equal(names('statut:up'),'2');

// Plusieurs valeurs pour un même champ, valeurs absentes et critères propres à un champ.
assert.equal(names('site:AA|BB'),'126');
assert.equal(names('-site:AA|BB'),'345');
assert.equal(names('site:[absent]'),'4');
assert.equal(names('site:[présent] os:[absent]'),'');
assert.equal(names('contact:[absent]'),'3');
assert.equal(names('libre:[present]'),'12');
assert.equal(names('utilisateur:[conflit]'),'3');
assert.match(error('utilisateur:[autre]'),/utilisateur:\[absent\], utilisateur:\[present\], utilisateur:\[conflit\]/);
assert.equal(names('site:"[absent]"'),'','entre guillemets, un crochet est un caractère');

// Âge et dates : les mêmes signes, deux lectures annoncées dans la pastille.
assert.equal(names('contact:>30j'),'2','trente jours pile ne dépassent pas trente jours');
assert.equal(names('contact:>=30j'),'26');
assert.equal(names('contact:<24h'),'1','une date future n’est pas récente');
assert.equal(names('contact:>1s'),'26');
assert.equal(names('contact:<2m'),'1246');
assert.equal(names('contact:>30/11/2026'),'145');
assert.equal(names('contact:>=24/12/2026'),'145');
assert.equal(names('contact:>24/12/2026'),'15');
assert.equal(names('contact:<24/12/2026'),'26');
assert.equal(names('contact:<=2026-12-24'),'246');
assert.equal(names('-contact:>30j'),'13456','exclure garde aussi les postes sans date');
assert.equal(one('contact:>30j').detail,'il y a plus de 30 jours');
assert.equal(one('contact:<1h').detail,'il y a moins de 1 heure');
assert.equal(one('contact:>=30j').detail,'il y a au moins 30 jours');
assert.equal(one('contact:<=2m').detail,'il y a au plus 2 mois');
assert.equal(one('contact:>30/12/2026').detail,'après le 30/12/2026');
assert.match(error('contact:30j'),/contact:>30j ou contact:<30j/);
for(const q of ['contact:>31/02/2026','contact:>demain','contact:>30x','contact:>'])error(q);
// Bornes exactes de chaque signe et de chaque unité.
const seen=(q,...ages)=>names(q,ages.map((a,i)=>row('PC-0'+(i+1),{contact:NOW-a})));
assert.equal(seen('contact:<=30j',30*DAY,30*DAY+1),'1');
assert.equal(seen('contact:<30j',30*DAY,30*DAY-1),'2');
assert.equal(seen('contact:>1m',30*DAY,30*DAY+1),'2');
assert.equal(seen('contact:>1a',365*DAY,365*DAY+1),'2');
assert.equal(seen('contact:>2h',2*HOUR,2*HOUR+1),'2');
const dates=['2026-02-01T00:00:00','2026-02-01T23:59:59','2026-02-02T00:00:00','2026-01-31T23:59:59'].map((d,i)=>row('PC-0'+(i+1),{contact:new Date(d).getTime()}));
for(const [sign,expected] of [['','12'],['=','12'],['>','3'],['>=','123'],['<','4'],['<=','124']])assert.equal(names('contact:'+sign+'1/2/2026',dates),expected,sign);
// Un poste vu il y a quelques secondes d’avance reste récent.
assert.equal(names('contact:<1h',[row('PC-07',{contact:NOW+5*60000})]),'7');
// Un jour de changement d’heure est compté en entier.
for(const [d,h] of [['25/10/2026',23],['29/03/2026',22]]){
 const [j,m,a]=d.split('/').map(Number);
 assert.equal(names('contact:='+d,[row('PC-08',{contact:new Date(a,m-1,j,h,59).getTime()})]),'8',d);
 assert.equal(names('contact:>'+d,[row('PC-08',{contact:new Date(a,m-1,j+1).getTime()})]),'8',d)
}

// Réseaux et familles d’adresses.
assert.equal(names('ip:10.1.0.0/16'),'12');
assert.equal(names('ip:10.0.0.0/8'),'123');
assert.equal(names('ip:10.1.2.10/32'),'1');
assert.equal(names('ip:0.0.0.0/0'),'12345');
assert.equal(names('ip:10.1.2.128/25'),'');
assert.equal(names('ip:10.1.'),'12','110.1.2.10 ne commence pas par 10.1.');
assert.equal(names('ip:"10.1.2.10"'),'1','les guillemets ne rendent pas une adresse approximative');
assert.equal(names('ip:10.1.2.10|10.1.3.7'),'12');
assert.equal(names('ip:10.'),'123','la deuxième adresse d’un poste compte aussi');
assert.equal(names('ip:192.0.2.'),'3');
assert.equal(names('ip:privée'),'123');
assert.equal(names('ip:publique'),'35');
assert.equal(names('ip:automatique'),'4');
assert.equal(names('ip:v6'),'6');
for(const q of ['ip:10.1.0.0/33','ip:10.1.0/16','ip:010.1.0.0/16','ip:10.1.0.0/','ip:300.1.0.0/8'])assert.match(error(q),/Réseau illisible/,q);
for(const [text,value] of [['0.0.0.0',0],['255.255.255.255',2**32-1],['10.0.0.1',167772161],['1.2.3',null],['1.2.3.04',null],['1.2.3.256',null],['1.2.3.4 ',null]])assert.equal(ipv4(text),value,text);

// Nombres avec unité. Une mesure absente ne répond à aucune comparaison.
assert.equal(names('libre:<10go'),'1');
assert.equal(names('libre:<10'),'1');
assert.equal(names('libre:>=5120mo'),'12');
assert.equal(names('libre:<5,5go'),'1');
assert.equal(one('libre:<5,5go').detail,'moins de 5,5 Gio');
const sizes=[1,2,3].map(n=>row('PC-0'+n,{disk:n*2**30}));
for(const [sign,expected] of [['','2'],['=','2'],['>','3'],['>=','23'],['<','1'],['<=','12']])assert.equal(names('libre:'+sign+'2go',sizes),expected,sign);
for(const q of ['libre:<10to','libre:peu','libre:<'])error(q);

// Saisies incomplètes : une phrase claire, jamais un résultat trompeur.
assert.match(error('os:"windows'),/guillemets/);
assert.match(error('site:'),/Ajoutez une valeur/);
assert.match(error('site: AA'),/Ajoutez une valeur/);
assert.match(error('site:""'),/Ajoutez une valeur/);
assert.match(error('|'),/nom de poste/);
assert.equal(names('ville:x'),'','un champ inconnu reste un simple texte');
// Entre guillemets, tiret, barre et deux-points sont des caractères ordinaires.
const odd=[row('-PC-1'),row('A|B-2'),row('site:AA-3',{site:'BB'}),row(':x-4')];
for(const [q,expected] of [['"-pc"','1'],['-"-pc"','234'],['"a|b"','2'],['"site:aa"','3'],[':x','4']])assert.equal(names(q,odd),expected,q);

// Pastilles : titre, sens et retrait sans réécrire le reste de la saisie.
assert.deepEqual((({title,detail,exclude,key})=>({title,detail,exclude,key}))(one('-Etat:ERREUR')),{title:'État WAPT',detail:'Erreur',exclude:true,key:'status'});
assert.equal(one('site:AA|BB').detail,'AA ou BB');
assert.equal(one('A|B|C|D|E').detail,'A, B, C et 2 autres');
assert.equal(one('A|B|C|D').detail,'A, B, C et 1 autre');
assert.equal(one('ip:10.1.0.0/16').detail,'réseau 10.1.0.0/16');
const typed='  Site:AA   -os:"Windows  10"  PC-01 | PC-02   statut:erreur ';
const read=engine.read(typed).conditions;
assert.deepEqual(read.map(c=>c.source),['Site:AA','-os:"Windows  10"','PC-01 | PC-02','statut:erreur']);
assert.equal(engine.without(typed,read[2].start),'Site:AA -os:"Windows  10" statut:erreur');
assert.equal(engine.without(typed,read[0].start),'-os:"Windows  10" PC-01 | PC-02 statut:erreur');
assert.equal(engine.without(typed,read[3].start),'Site:AA -os:"Windows  10" PC-01 | PC-02');
assert.equal(engine.without('site:AA',0),'');
assert.equal(engine.without(typed,9999),typed);
assert.equal(engine.add('site:AA','SITE:aa'),'site:AA');
assert.equal(engine.add('site:AA','-site:AA'),'site:AA -site:AA');
assert.equal(engine.add('A|B|C|D|E','A|B|C|D|F'),'A|B|C|D|E A|B|C|D|F','deux listes au même résumé restent deux listes');
assert.equal(engine.add('site:AA','site:'),'site:AA');
assert.equal(engine.add('pc site:AA','site:aa statut:erreur'),'pc site:AA statut:erreur');
// Une saisie inachevée n’est pas perdue, et le critère choisi au menu n’entre pas dans ses guillemets.
assert.equal(engine.add('os:"x','site:AA'),'os:"x" site:AA');
assert.equal(engine.replace('site:BB os:"windows 1','site','site:AA'),'os:"windows 1" site:AA');
assert.equal(engine.mend('os:"windows 1'),'os:"windows 1"');
assert.equal(engine.mend('pc "deux mots"'),'pc "deux mots"');
assert.equal(engine.replace('site:AA -site:BB pc','site','site:CC'),'pc site:CC');
assert.equal(engine.replace('site:AA pc','site',''),'pc');
assert.equal(engine.replace('site:AA pc','site','site:'),'site:AA pc','un critère illisible ne retire pas l’ancien');
assert.equal(engine.add('contact:>30j','contact:>=30j'),'contact:>30j contact:>=30j','deux bornes différentes restent deux critères');
// Une ligature se cherche avec ou sans elle.
for(const q of ['coeur','CŒUR','c?eur*','utilisateur:cœur'])assert.equal(names(q,[row('CŒUR-1',{user:'Cœur'}),row('PC-2')]),'1',q);
assert.equal(fold('Œuvre Ex æquo'),'oeuvre ex aequo');

// Une valeur cliquée se relit toujours comme elle-même.
for(const value of ['AA','site|double','Windows 10 Pro','[absent]','>30j','-moins','a:b','=x','<']){
 const atom=engine.write('site',value);
 assert.equal(engine.read(atom).error,'',atom);
 assert.equal(names(atom,[row('PC-01',{site:value}),row('PC-02',{site:value+'x'})]),'1',atom)
}
assert.equal(engine.write('site','un "nom"'),'site:"un ""nom"""','un guillemet se double');
assert.equal(names('site:"un ""nom"""',[row('PC-01',{site:'un "nom"'}),row('PC-02',{site:'un nom'})]),'1');
assert.equal(engine.write('site','  '),'');
assert.equal(engine.write('inconnu','AA'),'');
assert.equal(engine.write('site','AA',true),'-site:AA');

// Un astérisque ou un point d’interrogation hors guillemets prend toute la valeur.
const masks=[row('P990001VA1',{os:'Windows 10'}),row('P990002VB2',{os:'Windows 11'}),row('X*3',{os:'Win*3'}),row('PC-4',{os:''})];
for(const [q,expected] of [['P99*VA*','1'],['P99000?V??','12'],['*3','3'],['"X*3"','3'],['P99','12'],['P990001VA1|X*','13'],['-P99*','34'],
 ['os:win*1','2'],['os:"win*3"','3'],['os:*10','1'],['os:?*','123'],['os:windows','12'],['os:=windows','']])assert.equal(names(q,masks),expected,q);
assert.equal(one('os:*10*').detail,'contient 10');
assert.equal(one('os:win*').detail,'commence par win');
assert.equal(one('os:*10').detail,'finit par 10');
assert.equal(one('os:w?n*').detail,'de la forme w?n*');
// Comparer des textes dans l’ordre naturel : 2.6.10 vient après 2.6.2. Une valeur absente n’est ni avant ni après.
const agents=[row('PC-1',{os:'2.6.2'}),row('PC-2',{os:'2.6.10'}),row('PC-3',{os:'2.7'}),row('PC-4',{os:''})];
for(const [q,expected] of [['os:<2.6.10','1'],['os:>2.6.2','23'],['os:>=2.6.10','23'],['os:<=2.6.10','12'],['os:=2.7','3'],['-os:<2.7','34']])assert.equal(names(q,agents),expected,q);
// Un point d’exclamation n’écarte qu’une des valeurs d’un critère.
assert.equal(names('os:!windows|2.7',[...agents,row('PC-5',{os:'windows'})]),'1234');
assert.equal(one('site:!AA|BB').detail,'sauf AA ou BB');
// Une colonne vide pour tout le parc n’a pas été transmise : ni « aucun poste », ni « tous sauf », ni « à qui elle manque ».
const partial=create({fields:[{key:'os',name:'os',title:'Système',value:r=>fold(r.os),known:()=>false},
 {key:'boot',name:'demarrage',title:'Démarrage',value:()=>null,missing:()=>'Relevé étendu non lu.',need:'extended'}],words:()=>'',names:()=>[],now:()=>NOW});
for(const q of ['os:[absent]','os:[present]','-os:[absent]','os:windows','-os:windows','os:!windows','os:=windows','os:<2.6','os:*10','pc os:windows'])
 assert.deepEqual(partial.read(q),{conditions:[],error:'Ce relevé ne contient aucune valeur pour « Système ». On ne peut rien en conclure.',need:'data'},q);
assert.deepEqual(partial.read('demarrage:>30j'),{conditions:[],error:'Relevé étendu non lu.',need:'extended'});
// Beaucoup de valeurs : même réponse que les mêmes critères séparés.
const many=Array.from({length:40},(_,i)=>'S'+i),towns=many.map((site,i)=>row('PC-'+i,{site}));
assert.equal(towns.filter(engine.matcher(engine.read('site:'+many.slice(0,30).join('|')).conditions)).length,30);
assert.equal(towns.filter(engine.matcher(engine.read('site:!'+many.slice(0,30).join('|!')).conditions)).length,40);

// Les règles d’un filtre de colonne deviennent du texte qui garde le même sens.
const cells=['Alpha 1','alpha 2','Beta|1','Gamma "x"','Delta*','','[absent]','-moins'].map((os,i)=>row('PC-'+i,{os,site:os}));
const rules={has:(t,v)=>t.includes(v),not:(t,v)=>!t.includes(v),starts:(t,v)=>t.startsWith(v),ends:(t,v)=>t.endsWith(v),eq:(t,v)=>t===v,ne:(t,v)=>t!==v,empty:t=>!t,filled:t=>!!t};
for(const key of ['os','site'])for(const [op,test] of Object.entries(rules))for(const value of op==='empty'||op==='filled'?['']:['alpha','1','beta|1','"x"','*','[absent]','-moins','alpha 1']){
 const text=engine.compose(key,[{op,value}]);
 assert.equal(names(text,cells),cells.filter(r=>test(fold(r.os),value)).map(r=>r.name.slice(-1)).join(''),key+' '+op+' '+value+' → '+text)
}
assert.equal(names(engine.compose('os',[{op:'starts',value:'alpha'},{op:'not',value:'2'}]),cells),'0');
assert.equal(names(engine.compose('os',[{op:'has',value:'beta'},{op:'not',value:'alpha'}],'or'),cells),'234567');
assert.equal(engine.compose('os',[]),'');

// Ce que chaque critère garde seul, et ce qui reviendrait sans lui.
const both=engine.sift(rows,engine.read('statut:erreur site:AA').conditions);
assert.deepEqual([both.items.map(r=>r.name),both.effects],[['PC-01','PC-06'],[{alone:2,without:2},{alone:2,without:2}]]);
const chosen=engine.read('statut:erreur site:AA os:entreprise').conditions;
assert.deepEqual(engine.effects(rows,chosen),[{alone:2,without:1},{alone:2,without:1},{alone:1,without:2}]);
assert.deepEqual(engine.effects(rows,engine.read('site:BB statut:erreur').conditions),[{alone:1,without:2},{alone:2,without:1}]);
assert.deepEqual(engine.effects([],chosen).map(e=>e.alone),[0,0,0]);

// Dix mille postes et une saisie hostile restent instantanés.
const fleet=Array.from({length:10000},(_,i)=>row('PC-'+i,{site:'S'+i%40,contact:NOW-(i%90)*DAY,ip:'10.'+i%200+'.0.'+i%250,status:i%7?'ok':'error'}));
let start=performance.now();
const kept=fleet.filter(engine.matcher(engine.read('statut:erreur site:s7|s14 contact:>30j ip:10.0.0.0/8').conditions)).length;
engine.effects(fleet,engine.read('statut:erreur site:s7|s14 contact:>30j ip:10.0.0.0/8').conditions);
const spent=performance.now()-start;
assert.ok(kept>0&&kept<400,'sélection vraisemblable : '+kept);
assert.ok(spent<400,'dix mille postes en '+Math.round(spent)+' ms');
start=performance.now();
engine.read('|'.repeat(20000));engine.read('-'.repeat(20000));engine.read('a '.repeat(20000));engine.read('ip:'+'1.'.repeat(20000));engine.read('contact:>'+'9'.repeat(20000));
assert.ok(performance.now()-start<400,'une saisie hostile reste bornée');
console.log('recherche OK · grammaire, dates, réseaux, nombres, pastilles et effets · 10 000 postes en '+Math.round(spent)+' ms');
