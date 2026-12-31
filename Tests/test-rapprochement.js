'use strict';
// Écarts entre WAPT et l’annuaire : règles pures, vérifiées avec Node seul sur des fiches fictives.
const path=require('node:path'),assert=require('node:assert/strict'),{under}=require('./mesure.js');
global.window={};
require(path.resolve(__dirname,'../Rust/interface/rapprochement.js'));
const {compare,rows,kinds}=window.wxRapprochement;
const NOW=Date.UTC(2026,11,30,18),HOUR=3600000,DAY=24*HOUR;
const deep=v=>{if(v&&typeof v==='object'){Object.values(v).forEach(deep);Object.freeze(v)}return v};
const H=(over={})=>deep({name:'PC-01',fqdn:'pc-01.exemple.test',os:'Windows 11 Pro',reachable:'OFF',contact:NOW-HOUR,...over});
const C=(over={})=>deep({name:'PC-01',dns:'pc-01.exemple.test',enabled:true,os:'Windows 11 Professionnel',...over});
const ALL=deep({complete:true}),PART=deep({complete:false,branch:'OU=Est,DC=exemple,DC=test'});
const run=(hosts,computers,scope=ALL,options={now:NOW})=>compare(deep([].concat(hosts)),deep([].concat(computers)),scope,options);
const only=(result,counts)=>assert.deepEqual(Object.fromEntries(Object.entries(result.counts).filter(([,n])=>n)),counts);

// Rien, ou des données illisibles : aucune exception et aucune absence inventée.
for(const [h,c] of [[[],[]],[null,undefined],['x',42]])only(compare(h,c,ALL,{now:NOW}),{});
assert.equal(run([],[]).certain,true);assert.equal(compare([],[],undefined,{now:NOW}).certain,false);
only(run([null,7,H()],[undefined,C()]),{pairs:1});

// Nom DNS complet d’abord, sans tenir compte de la casse ni du point final.
let r=run(H({fqdn:'PC-01.EXEMPLE.TEST.'}),C());
only(r,{pairs:1});assert.equal(r.pairs[0].reason,'Nom DNS complet');
// Les fiches rendues sont celles reçues.
const h=H(),c=C();r=run([h],[c]);assert.equal(r.pairs[0].host,h);assert.equal(r.pairs[0].computer,c);
// Nom court : une fiche sans nom DNS, ou un poste hors domaine qui n’envoie que son nom.
for(const [a,b] of [[H({fqdn:''}),C()],[H(),C({dns:''})],[H({fqdn:'',name:'PC-01$'}),C({dns:null})],[H({fqdn:'PC-01'}),C()],[H({fqdn:7}),C()]]){
 r=run(a,b);only(r,{pairs:1});assert.match(r.pairs[0].reason,/^Nom court/)
}

// Nom partagé : toutes les fiches concernées, une ligne chacune, et aucun choix.
r=run([H({fqdn:'',id:1}),H({fqdn:'',id:2})],C({dns:''}));
only(r,{ambiguous:3});assert.equal(r.certain,false);
assert.equal(r.ambiguous[0].reason,'Nom court partagé · 2 fiches WAPT, 1 ordinateur dans l’annuaire');
assert.deepEqual(r.ambiguous.map(x=>[!!x.host,!!x.computer]),[[true,false],[true,false],[false,true]]);
only(run([H({id:1}),H({id:2})],C()),{ambiguous:3});
r=run(H({fqdn:'pc-01.x.test'}),[C({dns:'pc-01.y.test'}),C({dns:''})]);only(r,{ambiguous:2,adOnly:1});assert.match(r.ambiguous[0].reason,/· 1 fiche WAPT, 2 ordinateurs/);
only(run(H({fqdn:''}),[C({dns:'pc-01.a.test'}),C({dns:'pc-01.b.test'})]),{ambiguous:3});
// Une fiche sans nom DNS ne prend pas la place d’un poste déjà rapproché.
only(run([H(),H({fqdn:'',id:2})],C()),{pairs:1,ambiguous:1});
only(run(H(),[C(),C({dns:''})]),{pairs:1,ambiguous:1});
// Deux domaines, mêmes noms courts, noms DNS complets partout : aucun doute.
only(run([H(),H({fqdn:'pc-01.autre.test'})],[C(),C({dns:'pc-01.autre.test'})]),{pairs:2});
// Cent fiches au même nom restent cent lignes, pas dix mille.
only(run(Array.from({length:100},(_,id)=>H({id})),Array.from({length:100},(_,id)=>C({id}))),{ambiguous:200});

// Même nom court et suffixes différents : une seule famille, ni « WAPT seul » ni « annuaire seul ».
r=run(H(),C({dns:'pc-01.autre.test'}));only(r,{names:1});assert.equal(r.certain,true);
assert.deepEqual([rows(r,'names')[0].wapt,rows(r,'names')[0].ad],['pc-01.exemple.test','pc-01.autre.test']);
only(run(H({contact:NOW-400*DAY}),C({dns:'pc-01.autre.test'})),{names:1});

// Absences. Une branche partielle ne prouve rien.
r=run([],[C(),C({name:'PC-02',dns:'pc-02.exemple.test',enabled:false})]);only(r,{adOnly:2});
assert.deepEqual(rows(r,'adOnly').map(x=>[x.name,x.wapt,x.ad,x.detail]),[['PC-01','–','pc-01.exemple.test','Absent de WAPT'],['PC-02','–','pc-02.exemple.test','Compte désactivé, absent de WAPT']]);
only(run(H(),[]),{waptOnly:1});
r=run(H({contact:NOW-400*DAY}),[],PART);only(r,{outside:1});assert.equal(r.certain,false);assert.match(r.outside[0].reason,/Hors de la branche lue/);
only(run(H(),[],{complete:1}),{outside:1});
// Branche lue en entier : elle prouve l’absence des postes que l’agent y situe, et d’eux seuls.
const EST=deep({complete:false,whole:true,base:'OU=Est,DC=exemple,DC=test'}),old={contact:NOW-400*DAY};
r=run([H({ou:'ou=Accueil,OU=EST,dc=exemple,DC=test',...old}),H({name:'PC-02',fqdn:'pc-02.exemple.test',ou:'OU=Est,DC=exemple,DC=test'}),H({name:'PC-03',fqdn:'pc-03.exemple.test',ou:'OU=Nord,DC=exemple,DC=test',...old}),
 H({name:'PC-04',fqdn:'pc-04.exemple.test',ou:'OU=Nord-OU=Est,DC=exemple,DC=test',...old}),H({name:'PC-05',fqdn:'pc-05.exemple.test',...old})],[],EST);
only(r,{waptOnly:2,ghosts:1,outside:3});assert.equal(r.certain,false);assert.match(r.ghosts[0].reason,/branche où l’agent le situe et sans contact depuis 90 jours/);
only(run(H({ou:'OU=Est,DC=exemple,DC=test',...old}),[],{...EST,whole:false}),{outside:1});
only(run(H({ou:'OU=Est,DC=exemple,DC=test',...old}),[],{complete:false,whole:true}),{outside:1});

// Un domaine lu en entier ne dit rien d’un poste que l’agent situe dans un autre domaine.
const TEST={complete:true,whole:true,base:'DC=exemple,DC=test'};
only(run(H({ou:'OU=Est,DC=autre,DC=test',...old}),[],TEST),{outside:1});only(run(H({ou:'OU=Est,DC=exemple,DC=test'}),[],TEST),{waptOnly:1});only(run(H(),[],TEST),{waptOnly:1});
// Sans nom DNS lisible, un long nom s’arrête au quinzième caractère dans l’annuaire. Ce n’est pas un poste absent.
const LONG=n=>H({name:'POSTE-ACCUEIL-LYON-'+n,fqdn:'poste-accueil-lyon-'+n+'.exemple.test'}),COURT={id:'long',name:'POSTE-ACCUEIL-L',dns:'',enabled:true};
r=run(LONG(1),[COURT],TEST);assert.equal(r.counts.pairs,1);assert.equal(r.counts.adOnly+r.counts.waptOnly,0);
r=run([LONG(1),LONG(2)],[COURT],TEST);assert.deepEqual([r.counts.pairs,r.counts.ambiguous,r.counts.waptOnly],[0,3,0]);
only(run(H({name:'POSTE-ACCUEIL-L',fqdn:''}),[{...COURT,name:'POSTE-ACCUEIL-X'}],TEST),{waptOnly:1,adOnly:1});

// Fantôme : absent d’une lecture complète et silencieux. Un contact inconnu ne suffit pas.
const ghosts=(contact,options={now:NOW})=>run(H({contact}),[],ALL,options).counts.ghosts;
assert.deepEqual([NOW-90*DAY,NOW-90*DAY+1,NOW-91*DAY,null,undefined,NaN,'hier'].map(t=>ghosts(t)),[1,0,1,0,0,0,0]);
assert.deepEqual([ghosts(NOW-30*DAY,{now:NOW,days:30}),ghosts(NOW-29*DAY,{now:NOW,days:30})],[1,0]);
assert.equal(run(H({contact:NOW-400*DAY}),C()).counts.ghosts,0);

// Compte désactivé et poste en service. Un état inconnu ne prouve rien.
const active=(host,enabled=false)=>run(H(host),C({enabled})).counts.disabledActive;
assert.deepEqual([active({contact:NOW-7*DAY+1}),active({contact:NOW-7*DAY}),active({contact:null}),active({contact:null,reachable:'OK'}),active({contact:null,reachable:true}),active({contact:null,reachable:'true'}),active({},null),active({},true)],[1,0,0,1,1,1,0,0]);
assert.deepEqual(rows(run(H({reachable:'OK'}),C({enabled:false})),'disabledActive').map(x=>[x.wapt,x.ad,x.at]),[['Joignable','Désactivé',NOW-HOUR]]);

// Systèmes : les écritures d’une même édition se valent, une valeur vide ne compte pas.
const differ=(a,b)=>run(H({os:a}),C({os:b})).counts.system;
for(const [a,b] of [['Windows 11 Professionnel','Windows 11 Pro'],['Microsoft Windows 11 Professional','windows 11 pro'],['Windows 10 Entreprise','Windows 10 Enterprise'],['Windows 10 Famille','Windows 10 Home'],['','Windows 11 Pro'],['Windows 11 Pro',null]])assert.equal(differ(a,b),0,a+' / '+b);
assert.equal(differ('Windows 11 Pro','Windows 10 Pro'),1);
assert.deepEqual(rows(run(H({os:'Windows 11 Pro'}),C({os:'Windows 10 Pro'})),'system').map(x=>[x.wapt,x.ad]),[['Windows 11 Pro','Windows 10 Pro']]);

// Chaque fiche tombe dans une seule famille.
const HS=[H({name:'A',fqdn:'a.x.test'}),H({name:'B',fqdn:'b.x.test'}),H({name:'D',fqdn:''}),H({name:'D',fqdn:'',id:2}),H({name:'E',fqdn:'e.x.test'})];
const CS=[C({name:'A',dns:'a.x.test'}),C({name:'B',dns:'b.y.test'}),C({name:'D',dns:''}),C({name:'F',dns:'f.x.test'})];
r=run(HS,CS);
const seen=side=>['pairs','names','adOnly','waptOnly','ambiguous'].flatMap(k=>r[k].map(x=>x[side])).filter(Boolean);
assert.deepEqual(new Set(seen('host')),new Set(HS));assert.equal(seen('host').length,HS.length);
assert.deepEqual(new Set(seen('computer')),new Set(CS));assert.equal(seen('computer').length,CS.length);
assert.deepEqual(rows(r,'inconnu'),[]);assert.deepEqual(rows(null,'pairs'),[]);
// Une fiche sans aucun nom reste comptée et affichable.
assert.equal(rows(run(H({name:'',fqdn:''}),[]),'waptOnly')[0].name,'–');
assert.ok(Object.isFrozen(kinds)&&kinds.every(k=>k.title&&k.help&&k.key in r));

const hosts=Array.from({length:10000},(_,i)=>({name:'PC-'+i,fqdn:'pc-'+i+'.exemple.test',os:'Windows 11 Pro',contact:NOW})),computers=Array.from({length:30000},(_,i)=>({name:'PC-'+i,dns:'pc-'+i+'.exemple.test',enabled:true,os:'Windows 11 Professionnel'}));
const spent=under(600,()=>only(compare(hosts,computers,ALL,{now:NOW}),{pairs:10000,adOnly:20000}),'10 000 postes, 30 000 ordinateurs');
console.log('Rapprochement OK · noms partagés, absences prouvées, fantômes, systèmes ('+Math.round(spent)+' ms)');
