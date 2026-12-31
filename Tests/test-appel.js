'use strict';
// Node seul : lecture de la saisie, candidats, homonymes, fautes de frappe et verbes, sur des noms fictifs.
const path=require('node:path'),assert=require('node:assert/strict');
global.window={};
require(path.resolve(__dirname,'../Rust/interface/appel.js'));
const {read,index,candidates,answers,verbs}=window.wxAppel;
const freeze=v=>{if(v&&typeof v==='object'){Object.values(v).forEach(freeze);Object.freeze(v)}return v};
const id=n=>'00000000-0000-4000-8000-'+String(n).padStart(12,'0');

for(const [text,kinds] of [['',[]],['a',[]],[' a ',[]],[null,[]],
 ['06 12 34 56 78',['phone']],['+33 6 12 34 56 78',['phone']],['+33 (0)6.12.34.56.78',['phone']],['0033-6-12-34-56-78',['phone']],['0612345678',['phone']],['4512',['phone']],['123',['phone']],['01 23 45 67 89',['phone']],['0912345678',['phone']],['123456',['phone']],
 ['12',['login','host']],['0012345678',['login','host']],['1234567',['login','host']],['10.0.0.5',['ip']],['10.0.0.256',['login','host']],['10.0.0.0005',['login','host']],['1000.0.0.5',['login','host']],['192.168.100.200',['ip']],['00:11:22:aa:bb:cc',['mac','login','host']],['0g:11:22:aa:bb:cc',['login','host']],['0011.22aa.bbcc',['mac','login','host']],['001122aabbcc',['mac','login','host']],
 ['c.martin@exemple.test',['mail','login']],['c.martin@exemple',['login']],['EXEMPLE\\c.martin',['login']],[id(1),['uuid']],['{'+id(1).toUpperCase()+'}',['uuid']],
 ['pc-01.exemple.test',['login','host']],['pc-01',['login','host']],['Martin',['login','host']],['Claire Martin',['person']],['Claire Martin 2',[]],['jean-pierre',['login','host','person']]])
 assert.deepEqual(read(text).kinds,kinds,JSON.stringify(text));
assert.deepEqual(read('  Hélène   MARTIN '),{raw:'Hélène   MARTIN',folded:'helene martin',kinds:['person']});

const user=(name,login,over={})=>({name,login,mail:login+'@exemple.test',phones:[],guid:id(100+name.length),...over});
const claire=user('Claire Martin','c.martin',{phones:['+33 6 12 34 56 78','4512'],guid:id(7)}),luc=user('Luc Martin-Durand','l.martin',{phones:['04 72 00 45 12']}),helene=user('Hélène Rousseau','h.rousseau');
const pc=(n,over={})=>({name:'PC-0'+n,fqdn:'pc-0'+n+'.exemple.test',uuid:id(n),ip:'10.0.0.'+n,user:'',relationUsers:[],...over});
const p1=pc(1,{relationUsers:[{account:'EXEMPLE\\c.martin',login:'c.martin',source:'last',stamp:'2026-12-29T08:00:00'},{account:'x',login:'inconnu',source:'connected',stamp:''}]}),
 p2=pc(2,{host:{mac_addresses:['00:11:22:AA:BB:CC'],relationUsers:[{account:'EXEMPLE\\c.martin',source:'connected',stamp:'2026-12-01T08:00:00'}]},relationUsers:undefined}),
 p3=pc(3,{user:'EXEMPLE\\c.martin; l.martin'}),p4=pc(4,{relationUsers:[{login:'c.martin',source:'last',stamp:'2026-12-30T08:00:00'}]});
const data=freeze({hosts:[p1,p2,p3,p4],accounts:[claire,luc,helene]}),ready=index(data);
const ask=(text,o={})=>candidates(text,{index:ready,...o}),brief=r=>r.exact.map(c=>[c.item.name,c.score,c.why]);
for(const [text,item,why] of [['c.martin',claire,'Identifiant exact'],['EXEMPLE\\C.Martin',claire,'Identifiant exact'],['c.martin@exemple.test',claire,'Adresse e-mail'],['claire martin',claire,'Nom exact'],['MARTIN Claire',claire,'Nom exact'],
 ['06.12.34.56.78',claire,'Téléphone'],['4512',claire,'Poste interne'],[id(7),claire,'Identifiant unique'],['Hélène Rousseau',helene,'Nom exact'],['durand luc martin',luc,'Nom exact'],
 ['pc-02',p2,'Nom exact'],['PC-02.exemple.test',p2,'Nom exact'],['10.0.0.3',p3,'Adresse IP'],['00-11-22-aa-bb-cc',p2,'Adresse MAC'],['0011.22AA.BBCC',p2,'Adresse MAC'],[id(4),p4,'UUID']]){
 const r=ask(text);assert.equal(r.single?.item,item,text);assert.deepEqual([r.single.why,r.exact[0],r.ambiguous],[why,r.single,false],text);assert.deepEqual(r.near,[])
}
// Le compte trouvé porte ses postes, et un identifiant saisi retrouve aussi les postes qui le citent.
assert.deepEqual(brief(ask('c.martin')),[['Claire Martin',100,'Identifiant exact'],['PC-01',60,'Compte vu sur ce poste'],['PC-02',60,'Session ouverte par ce compte'],['PC-03',60,'Compte vu sur ce poste'],['PC-04',60,'Compte vu sur ce poste']]);
assert.deepEqual(ask('c.martin').single.linked.map(l=>[l.item.name,l.source,l.sure]),[['PC-02','connected',true],['PC-04','last',true],['PC-01','last',true],['PC-03','last',true]]);
assert.deepEqual(ask('pc-01').single.linked.map(l=>[l.login,l.item,l.source,l.sure]),[['inconnu',null,'connected',false],['c.martin',claire,'last',true]]);
assert.deepEqual(ask('pc-03').single.linked.map(l=>l.login),['c.martin','l.martin']);
assert.deepEqual(brief(ask('4512')).at(-1),['Luc Martin-Durand',60,'Fin du numéro']);assert.equal(ask('512').total,0);
// Début, contenu, ordre et limite.
assert.deepEqual([ask('mart').exact.map(c=>[c.item.name,c.why]),ask('mart').single],[[['Claire Martin','Début du nom'],['Luc Martin-Durand','Début du nom']],null]);
assert.deepEqual(brief(ask('mar cl')),[['Claire Martin',80,'Début du nom']]);assert.deepEqual([ask('mar mar').total,ask('cla cla').total],[0,0],'un mot saisi deux fois demande deux mots');
assert.deepEqual(brief(ask('c.mar')).map(x=>x[2]),['Début du nom']);assert.deepEqual(brief(ask('h.r')),[['Hélène Rousseau',80,'Début du nom']]);
assert.deepEqual(brief(ask('artin')).map(x=>x.slice(1)),[[50,'Contient la saisie'],[50,'Contient la saisie']]);assert.deepEqual(brief(ask('c-0')).map(x=>x[0]),['PC-01','PC-02','PC-03','PC-04']);
const cut=ask('pc-0',{limit:2});assert.deepEqual([cut.exact.map(c=>c.item.name),cut.total,cut.single],[['PC-01','PC-02'],4,null]);
assert.deepEqual(brief(ask('pc-01.ex')),[['PC-01',80,'Début du nom']]);
assert.deepEqual([brief(ask('c-01')),brief(ask('.rouss')).length,candidates('zz',{accounts:[user('Zoé Petit','azz')]}).exact[0].score],[[['PC-01',50,'Contient la saisie']],1,50]);
const lone=candidates('pc-7',{hosts:[pc(7,{name:'',fqdn:'pc-7.exemple.test.'})]});assert.deepEqual([lone.single.why,candidates('pc-7.exemple.test',{hosts:[pc(7,{name:'',fqdn:'pc-7.exemple.test.'})]}).single.why],['Nom exact','Nom exact']);
const crowd=candidates('poste',{hosts:Array.from({length:25},(_,i)=>pc(25-i,{name:'POSTE-'+(25-i)}))});assert.deepEqual([crowd.exact.length,crowd.total,crowd.exact.slice(0,3).map(c=>c.item.name),crowd.exact[19].item.name],[20,25,['POSTE-1','POSTE-2','POSTE-3'],'POSTE-20']);
const seen=index({accounts:[claire],hosts:[pc(1,{relationUsers:[{login:'c.martin',source:'last',stamp:'2026-12-30'}]}),pc(2,{relationUsers:[{login:'c.martin',source:'wmi',stamp:'2026-01-01'}]}),pc(3,{relationUsers:[{login:'c.martin',source:'connected'}]}),pc(4,{relationUsers:[{login:'c.martin',source:'inédit',stamp:'2026-12-31'}]})]});
assert.deepEqual(seen.users[0].linked.map(l=>l.item.name),['PC-03','PC-02','PC-04','PC-01']);
assert.deepEqual(candidates('b.alias',{accounts:[user('Zoé Petit','b.aliasse')]}).exact.map(c=>[c.score,c.why]),[[70,'Début de l’identifiant']]);
// Homonymes : jamais un choix.
const two=candidates('claire martin',{accounts:[claire,user('Martin Claire','c.martin2')]});assert.deepEqual([two.ambiguous,two.single,two.exact.length],[true,null,2]);
const mixed=candidates('accueil',{accounts:[user('Accueil','accueil')],hosts:[pc(9,{name:'ACCUEIL'})]});assert.deepEqual([mixed.ambiguous,mixed.single],[true,null]);
const twice=index({accounts:[claire,user('Claire Martin (autre domaine)','C.MARTIN')],hosts:[p4]});
assert.deepEqual([twice.users.map(u=>u.linked[0].sure),twice.hosts[0].linked[0]],[[false,false],{login:'c.martin',item:null,source:'last',at:new Date('2026-12-30T08:00:00').getTime(),sure:false}]);
// Une lettre d’écart, seulement sans autre réponse, et jamais seule réponse exacte.
for(const [text,name] of [['rouseau','Hélène Rousseau'],['roussseau','Hélène Rousseau'],['roussaau','Hélène Rousseau'],['rosuseau','Hélène Rousseau'],['helene rouseau','Hélène Rousseau'],['h.rousseu','Hélène Rousseau'],['martn','Claire Martin'],['pc-01.exemple.tst','PC-01'],['pc-20','PC-02']]){
 const r=ask(text);assert.deepEqual([r.exact,r.single,r.near.map(c=>c.item.name).includes(name)],[[],null,true],text);assert.equal(r.near[0].why,'Une lettre d’écart')
}
for(const text of ['rousea','rosuseax','lucc','rosseaau','rouseua','luca','marrtim','pd-1','zz'])assert.equal(ask(text).total,0,text);
assert.deepEqual([candidates('x'),candidates('pc'),candidates('pc',{hosts:'non',accounts:null}).total],[{exact:[],near:[],total:0,single:null,ambiguous:false},{exact:[],near:[],total:0,single:null,ambiguous:false},0]);

// Annuaire et parc réunis : la réponse qui s’ouvre d’elle-même, ou la liste.
const ad=(name,login,over={})=>({id:id(200+login.length),kind:'user',name,display:name,login,mail:login+'@exemple.test',phones:[],...over}),found=(rows,over={})=>({op:'find',near:false,total:rows.length,warning:'',rows,...over});
const zoe=ad('Zoé Petit','z.petit',{phones:['01 99 00 99 12'],id:id(301)}),zoe2=ad('Zoé Petit','z.petit2',{id:id(302)}),both=(text,directory)=>answers(text,{index:ready,directory});
const names=r=>[r.users.map(c=>c.item.login),r.hosts.map(c=>c.item.name),r.near.map(c=>c.item.name),r.open?.item.name||null];
assert.deepEqual(names(both('z.petit',found([zoe]))),[['z.petit'],[],[],'Zoé Petit']);
assert.deepEqual(names(both('zoé petit',found([zoe,zoe2]))),[['z.petit','z.petit2'],[],[],null],'Deux homonymes');
assert.deepEqual(names(both('z.petit',found([zoe,zoe2]))),[['z.petit','z.petit2'],[],[],'Zoé Petit'],'Un identifiant exact ne désigne qu’un compte');
assert.deepEqual(names(both('pc-02',found([]))),[[],['PC-02'],[],'PC-02']);
const short=answers('pc-0',{index:ready,limit:2});assert.deepEqual([short.hosts.length,short.total,short.open],[2,4,null],'Une liste coupée garde son vrai total');
// Rust ne rend que les cinquante premières lignes. Les autres comptent, sauf quand elles ne sont que proches.
assert.deepEqual([both('petit',found([zoe,zoe2],{total:120})).total,both('zoé pettit',found([zoe],{near:true,total:9})).total],[120,0]);
assert.deepEqual(names(both('pc-0',found([]))),[[],['PC-01','PC-02','PC-03','PC-04'],[],null]);
// Un compte et un poste du même nom : personne ne tranche à la place du technicien.
assert.equal(both('pc-02',found([ad('Compte de service','pc-02')])).open,null);
// Une réponse coupée, refusée ou absente ne prouve pas qu’une seule personne correspond.
assert.equal(both('petit',found([zoe])).open.item.login,'z.petit');assert.equal(both('petit',found([zoe],{warning:'Recherche incomplète.'})).open,null);
assert.equal(both('pc-04.ex',null).open,null,'Annuaire refusé');assert.equal(both('pc-04.ex',undefined).open.item.name,'PC-04');assert.equal(both('pc-04',null).open.item.name,'PC-04');
// Le serveur a comparé un champ que la page ne voit pas. Sa réponse reste proposée, sans s’ouvrir au milieu d’autres.
assert.deepEqual(both('durand',found([zoe,zoe2])).users.map(c=>c.why),['Trouvé dans l’annuaire','Trouvé dans l’annuaire']);
const far=both('zoé pettit',found([zoe],{near:true}));assert.deepEqual([far.users,far.total,far.open,far.near.map(c=>[c.item.login,c.why])],[[],0,null,[['z.petit','Une lettre d’écart']]]);
assert.deepEqual(both('zorglub',found([zoe],{near:true})).near.map(c=>c.why),['Nom proche']);assert.deepEqual(names(both('zzz',found([]))),[[],[],[],null]);

// Verbes : début ou fin de phrase, forme la plus complète d’abord.
const catalog=freeze([{key:'ping',title:'Ping',aliases:['tester'],target:'host'},{key:'unlock',title:'Déverrouiller',aliases:['débloquer'],target:'user',risk:true},{key:'updates',title:'Windows Update',aliases:['mises à jour'],target:'host'},{key:'agent',title:'Mises à jour de l’agent',aliases:['maj'],target:'host'}]);
const v=text=>verbs(text,catalog).map(x=>[x.verb.key,x.rest,x.exact]);
assert.deepEqual([v('ping PC-01'),v('PC-01 ping'),v('Deverrouiller c.martin'),v('déb Claire Martin'),v('windows update PC-01'),v('windows upd PC-01'),v('PC-01 mises a jour')],
 [[['ping','PC-01',true]],[['ping','PC-01',true]],[['unlock','c.martin',true]],[['unlock','Claire Martin',false]],[['updates','PC-01',true]],[['updates','PC-01',false]],[['updates','PC-01',true]]]);
assert.deepEqual([v('ping tester'),v('maj ping'),v('tes maj'),v('dé'),v('PC-01 ping maintenant'),v('ping'),v(''),verbs('ping',null),v('mises x jour PC-01'),v('mises a jou PC-01'),v('mises a jour de l’agent PC-01')],
 [[['ping','tester',true]],[['ping','maj',true],['agent','ping',true]],[['agent','tes',true],['ping','maj',false]],[],[],[['ping','',true]],[],[],[],[['updates','PC-01',false]],[['agent','PC-01',true],['updates','de l’agent PC-01',true]]]);
assert.equal(verbs('unlock x',catalog).length,0);assert.equal(verbs('déverrouiller x',catalog)[0].verb,catalog[1]);

const many=index({hosts:Array.from({length:10000},(_,i)=>pc(i,{name:'POSTE-'+i,fqdn:'poste-'+i+'.exemple.test',uuid:id(i),user:'p'+i%3000})),accounts:Array.from({length:3000},(_,i)=>user('Personne '+i,'p'+i))});
const start=process.cpuUsage(),runs=['poste-9999','p2999','personne 12','introuvable','poste-99999'];
for(const text of runs)candidates(text,{index:many});
const cost=process.cpuUsage(start).user/1000/runs.length;
assert.equal(candidates('poste-9999',{index:many}).single.item.name,'POSTE-9999');assert.equal(candidates('p2999',{index:many}).single.linked.length,3);
assert.ok(cost<100,'une frappe coûte '+cost.toFixed(0)+' ms');
console.log('Appel OK · saisie, candidats, réponses réunies, homonymes, fautes de frappe, verbes et 10 000 postes ('+cost.toFixed(0)+' ms par frappe)');
