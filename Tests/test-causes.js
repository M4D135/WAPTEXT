'use strict';
// Cause dominante d’un site, lot des postes en signal et tendance entre deux relevés, sur des postes fictifs.
const assert=require('node:assert/strict');
global.window={};require('../Rust/interface/causes.js');
const {signal,site,batch,trend}=window.wxCauses;
const NOW=Date.parse('2026-12-30T18:24:00Z'),MIN=60000,DAY=86400000,when={now:NOW};
const poste=(id,o={})=>({h:{uuid:id?'uuid-'+id:''},name:'PC-'+id,site:'Centre',status:'OK',error:false,upgrade:false,reach:'ok',contact:NOW-60*MIN,...o});
const freeze=v=>{if(v&&typeof v==='object'){Object.freeze(v);Object.values(v).forEach(freeze)}return v};
const names=l=>l.map(r=>r.name).join();

// Signal : la limite de trente jours, une date absente, un poste éteint.
assert.deepEqual(signal(poste(1,{error:true}),when),{on:true,reasons:['error'],unknown:false});
assert.deepEqual(signal(poste(1,{error:true,upgrade:true,contact:NOW-40*DAY}),when).reasons,['error','upgrade','contact']);
assert.equal(signal(poste(1,{contact:NOW-30*DAY}),when).on,false);assert.equal(signal(poste(1,{contact:NOW-30*DAY-MIN}),when).on,true);
assert.equal(signal(poste(1,{contact:NOW-8*DAY}),{now:NOW,days:7}).on,true);
assert.deepEqual(signal(poste(1,{reach:'off'}),when),{on:false,reasons:[],unknown:false},'Un poste éteint n’est pas un signal');
for(const o of [{status:''},{contact:null},{contact:'2026-12-30'}])assert.deepEqual(signal(poste(1,o),when),{on:false,reasons:[],unknown:true},JSON.stringify(o));
assert.equal(signal(poste(1),{}).unknown,true,'Sans heure, l’âge du contact est inconnu');assert.equal(signal(null,when).unknown,true);

// Site : par paquet si les échecs sont lus, sinon par motif. Lu et vide n’est pas « non lu ».
assert.deepEqual(site([],null,when),{causes:[],dominant:null,signals:0,unknown:0,unread:true});
assert.equal(site([poste(1)],[],when).unread,false);
const three=freeze([poste(1,{error:true}),poste(2,{error:true}),poste(3,{error:true}),poste(4),poste(5,{status:''})]);
let r=site(three,null,when);
assert.deepEqual([r.dominant.label,r.dominant.hosts.length,r.signals,r.unknown],['Erreur WAPT',3,3,1]);assert.equal(r.dominant.hosts[0],three[0]);
r=site(three,freeze([{uuid:'UUID-1',package:'demo-agent'},{uuid:'uuid-2',package:'demo-agent'},{uuid:'uuid-2',package:'demo-agent'},{uuid:'uuid-2',package:'demo-outil'},{uuid:'absent',package:'demo-agent'},{uuid:'uuid-4',package:''}]),when);
assert.deepEqual(r.causes.map(c=>[c.key,names(c.hosts)]),[['package:demo-agent','PC-1,PC-2'],['package:demo-outil','PC-2'],['error','PC-3']]);
assert.deepEqual([r.dominant.package,r.signals],['demo-agent',3],'Un poste à deux paquets ne compte qu’une fois dans le total');
// Un échec relevé sur un poste sans erreur affichée reste un signal.
r=site([poste(1),poste(2)],[{uuid:'uuid-1',package:'demo-agent'},{uuid:'uuid-2',package:'demo-agent'}],when);assert.deepEqual([r.signals,r.dominant.package],[2,'demo-agent']);
// Au moins deux postes et un tiers des signaux.
assert.equal(site([poste(1,{error:true})],null,when).dominant,null);
const spread=n=>site(Array.from({length:n},(_,i)=>poste(i+1,{error:true})),Array.from({length:n},(_,i)=>({uuid:'uuid-'+(i+1),package:i<2?'demo-agent':'demo-'+i})),when).dominant;
assert.equal(spread(6).package,'demo-agent');assert.equal(spread(7),null);
// À égalité, un paquet passe devant un motif : il dit quoi corriger.
r=site([poste(1,{upgrade:true}),poste(2,{upgrade:true})],[{uuid:'uuid-1',package:'demo-outil'},{uuid:'uuid-2',package:'demo-outil'}],when);assert.deepEqual(r.causes.map(c=>c.key),['package:demo-outil','upgrade']);
// Un identifiant partagé ne désigne personne : l’erreur reste, sans paquet.
r=site([poste(1,{error:true}),{...poste(1,{error:true}),name:'PC-JUMEAU'}],[{uuid:'uuid-1',package:'demo-agent'}],when);assert.deepEqual(r.causes.map(c=>[c.key,c.hosts.length]),[['error',2]]);

// Lot : seuls les postes en signal, chacun une fois. L’inconnu se dit.
const mixed=[poste(1,{error:true}),poste(2),poste(3,{upgrade:true}),poste(4,{status:'',contact:null}),poste(5,{contact:NOW-90*DAY})];
let lot=batch(freeze([...mixed,mixed[0]]),when);assert.deepEqual([names(lot.kept),names(lot.dropped),names(lot.unknown)],['PC-1,PC-3,PC-5','PC-2','PC-4']);assert.equal(lot.kept[0],mixed[0]);
assert.deepEqual(batch([],when),{kept:[],dropped:[],unknown:[]});
const parc=Array.from({length:219},(_,i)=>poste(i+1,{error:i<92}));lot=batch(parc,when);assert.deepEqual([lot.kept.length,lot.dropped.length],[92,127]);

// Tendance : apparus, disparus, restés, arrivés et partis, par site.
const releve=(at,rows,complete=true)=>({at,rows,complete});
for(const [a,b] of [[null,releve(NOW,[])],[releve(NOW-DAY,[],false),releve(NOW,[])],[releve(NOW-DAY,[]),releve(NOW,[],false)],[releve(NOW,[]),releve(NOW,[])],[releve(NOW,[]),releve(NOW-DAY,[])],[{at:'hier',complete:true,rows:[]},releve(NOW,[])]])assert.equal(trend(a,b),null);
assert.deepEqual(trend(releve(NOW-DAY,[]),releve(NOW,[])),[]);
const hier=[poste(1),poste(2,{error:true}),poste(3,{error:true}),poste(4,{site:'Nord'}),poste(5),poste(6,{status:''}),poste('',{name:'SANS-UUID',error:true})];
const jour=[poste(1,{error:true}),poste(2),poste(3,{error:true}),poste(7,{site:'Nord',error:true}),poste(5),poste(6),poste('',{name:'SANS-UUID',error:true})];
const [centre,nord]=trend(freeze(releve(NOW-DAY,hier.map(p=>({...p,contact:NOW-DAY-MIN})))),freeze(releve(NOW,jour)));
assert.deepEqual([names(centre.appeared),names(centre.gone),names(centre.stayed),names(centre.unknown)],['PC-1','PC-2','PC-3','PC-6,SANS-UUID']);
assert.deepEqual([names(nord.arrived),names(nord.left),nord.appeared.length],['PC-7','PC-4',0],'Un poste arrivé en erreur n’est pas une dégradation');
// Le même contact vieillit entre deux relevés.
const vieux=[poste(1,{contact:NOW-31*DAY})];assert.equal(trend(releve(NOW-2*DAY,vieux),releve(NOW,vieux))[0].appeared.length,1);
// Un identifiant en double d’un côté ne se compare pas.
const twice=trend(releve(NOW-DAY,[poste(1),poste(1)]),releve(NOW,[poste(1,{error:true})]));assert.deepEqual([names(twice[0].unknown),twice[0].appeared.length,twice[0].left.length],['PC-1',0,0]);

const grand=(at,odd)=>releve(at,Array.from({length:10000},(_,i)=>poste(i+1,{site:'Site '+i%40,error:i%2===odd,contact:at-MIN}))),start=process.cpuUsage();
const all=trend(grand(NOW-DAY,0),grand(NOW,1));assert.equal(all.reduce((n,s)=>n+s.appeared.length+s.gone.length,0),10000);
const {user}=process.cpuUsage(start);assert(user<600000,'10 000 postes en '+user/1000+' ms');
console.log('Causes OK · signal, cause dominante, lot en signal et tendance de 10 000 postes ('+Math.round(user/1000)+' ms)');
