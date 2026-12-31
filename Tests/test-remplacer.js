'use strict';
process.env.TZ='Europe/Paris';
// Node seul : ce qui manque au nouveau poste par rapport à l’ancien. Fiches fictives.
const path=require('node:path'),assert=require('node:assert/strict');
global.window={};
for(const name of ['formats','constats','comparer','remplacer'])require(path.resolve(__dirname,'../Rust/interface/'+name+'.js'));
const {refusal,compare,plan}=window.wxRemplacer;
const freeze=v=>{if(v&&typeof v==='object'){Object.values(v).forEach(freeze);Object.freeze(v)}return v};
const OU='OU=Postes,OU=Lyon,DC=exemple,DC=test';
const A=freeze({name:'PC-01',fqdn:'pc-01.exemple.test',uuid:'u-ancien',os:'Windows 11',version:'2.6.1',status:'OK',ou:OU,site:'Lyon',contact:'2026-12-30T10:00:00'});
const B=freeze({name:'PC-02',fqdn:'pc-02.exemple.test',uuid:'u-nouveau',os:'Windows 11',version:'2.6.1',status:'OK',ou:OU,site:'Lyon',contact:'2026-12-31T08:00:00'});
const none=new Map();

// Choix du nouveau poste : l’UUID et le nom DNS décident, jamais le nom court.
assert.equal(refusal(A,B,[A,B],none),'');
const twin=freeze({...B,name:'PC-02',fqdn:'pc-02.autre.test',uuid:'u-homonyme'});
assert.equal(refusal(A,B,[A,B,twin],none),'','Un homonyme au nom DNS et à l’UUID distincts ne bloque pas');
assert.match(refusal(A,B,[A,B,{...twin,fqdn:'PC-02.exemple.test.'}],none),/Deux fiches portent le nom DNS/);
assert.match(refusal(A,A,[A,B],none),/C’est l’ancien poste/);
assert.match(refusal(A,null,[A,B],none),/Cochez le nouveau poste/);
assert.match(refusal(A,{...B},[A,B],none),/Cochez le nouveau poste/,'Une copie n’est pas une fiche du relevé');
assert.match(refusal(A,B,[B],none),/absent du relevé/);
assert.match(refusal(A,B,[A,B],new Map([[B,'shared']])),/UUID du nouveau poste à vérifier/);
assert.match(refusal(A,B,[A,B],new Map([[A,'invalid']])),/UUID de l’ancien poste à vérifier/);
for(const uuid of ['',null]){const h={...B,uuid};assert.match(refusal(A,h,[A,h],none),/UUID du nouveau/)}
{const h={...B,fqdn:''};assert.match(refusal(A,h,[A,h],none),/Nom DNS du nouveau poste absent/)}

const list=(...rows)=>({rows:rows.map(r=>Array.isArray(r)?{name:r[0],version:r[1],status:'OK',...r[2]}:r),warning:''});
const card=(name,groups,over={})=>({Name:name,DN:'CN='+name+','+OU,Groups:groups,GroupsPartial:false,...over});
const side=(host,over={})=>({host,card:null,packages:null,software:null,...over});
const go=(a,b)=>{const c=compare(a,b);return {c,steps:plan(c,a)}};
const state=r=>r.steps.map(s=>[s.key,s.state,s.count]);

// Rien n’est lu : rien n’est « complet » ni « à zéro ».
let r=go(side(A),side(B));
assert.deepEqual(state(r),[['move','done',0],['groups','unread',null],['packages','unread',null],['software','unread',null]]);

// Un écart de chaque sorte.
const old=freeze(side(A,{card:card('PC-01',['CN=Tous,OU=G,DC=exemple,DC=test','CN=Lyon\\, accueil,OU=G,DC=exemple,DC=test']),
 packages:list(['pc-01.exemple.test','7'],['OU=Postes,OU=Lyon,DC=exemple,DC=test','1'],['demo-navigateur','120'],['demo-agent','2'],['demo-pdf','9']),
 software:list(['VLC media player','3.0.20',{status:'VideoLAN'}],['Mozilla Navigateur (x64 fr)','120.0',{status:'Mozilla',package:'demo-navigateur'}],['7-Zip 23.01 (x64)','23.01',{status:'Auteur Fictif'}])}));
const now=freeze(side(B,{card:card('PC-02',['cn=tous,ou=g,dc=exemple,dc=test']),packages:list(['pc-02.exemple.test','3'],['DEMO-NAVIGATEUR','121'],['demo-agent','2'],['demo-plus','1']),
 software:list(['7-Zip 24.00 (x64)','24.00',{status:'Auteur Fictif'}])}));
r=go(old,now);
assert.deepEqual(state(r),[['move','done',0],['groups','todo',1],['packages','todo',1],['software','todo',1]]);
assert.deepEqual(r.steps[1].items,[{name:'Lyon, accueil'}]);
assert.deepEqual(r.steps[2].items,[{name:'demo-pdf',version:'9'}],'Ni le paquet de la machine, ni celui de l’unité');
assert.deepEqual(r.steps[3].items,[{name:'VLC media player',version:'3.0.20',word:'vlc'}],'Un logiciel posé par un paquet suit ce paquet');
const packs=r.c.sections.find(s=>s.key==='packages');
assert.deepEqual(packs.rows.filter(l=>l.different).map(l=>l.key),['demo-navigateur','demo-pdf','demo-plus'],'Une autre version se montre sans être jugée');
// Aucune étape ne porte le nom de l’ancien poste, et rien n’est modifié (objets gelés).
assert.doesNotMatch(JSON.stringify(r.steps),/PC-01|u-ancien/i);

// Une liste partielle : l’absence reste, mais elle n’est plus certaine. Sans absence, l’étape n’est pas close.
const part=go(old,{...now,packages:{...now.packages,warning:'Liste incomplète.'}}).steps[2];assert.deepEqual([part.state,part.certain],['todo',false]);
assert.deepEqual(state(go(side(A,{packages:list(['demo-agent','2'])}),side(B,{packages:{...list(['demo-agent','2']),warning:'x'}})))[2],['packages','partial',0]);
// Une liste lue mais vide ne prouve rien. Un ancien poste sans aucune ligne ne vaut pas « Rien à faire ».
for(const key of ['packages','software']){
 const step=(a,b)=>go(side(A,{[key]:a}),side(B,{[key]:b})).steps.find(s=>s.key===key),some=list(['demo-agent','2']);
 assert.deepEqual([[list(),some],[list(),list()],[some,list()],[some,some]].map(p=>[step(...p).state,step(...p).certain]),[['partial',false],['partial',false],['todo',false],['done',true]],key)
}
for(const over of [{GroupsPartial:true},{Groups:[]},{Groups:undefined}]){
 const s=go({...old,card:card('PC-01',['CN=Tous,DC=x'])},{...now,card:card('PC-02',['CN=Tous,DC=x'],over)}).steps[1];
 assert.equal(s.certain,false,JSON.stringify(over));assert.notEqual(s.state,'done')
}
assert.equal(go({...old,card:card('PC-01',['CN=Tous,DC=x'])},{...now,card:card('PC-02',['CN=Tous,DC=x'])}).steps[1].state,'done');

// Unité : l’annuaire relu des deux côtés prime. Sinon les relevés, et rien si un côté manque.
const far={...B,ou:'OU=Postes,OU=Nantes,DC=exemple,DC=test'};
r=go(side(A),side(far));assert.deepEqual([r.steps[0].state,r.steps[0].items],['todo',[{name:OU}]]);
assert.equal(go(side(A,{card:card('PC-01',['G'])}),side(far,{card:card('PC-02',['G'])})).steps[0].state,'done','Déplacé dans l’annuaire, relevé pas encore à jour');
assert.equal(go(side(A,{card:card('PC-01',['G'])}),side(far)).steps[0].state,'todo');
assert.equal(go(side(A),side({...B,ou:''})).steps[0].state,'unread');
assert.equal(go(side(A),side({...B,ou:'OU=Postes, OU=Lyon, DC=exemple, DC=test'})).steps[0].state,'done','L’espace après la virgule ne change rien');
assert.equal(go(side(A),side({...B,ou:'OU=Postes,OU=Nantes'})).steps[0].state,'unread','Un chemin sans domaine ne prouve rien');
// Une valeur d’identité absente est inconnue, jamais un écart.
const facts=go(side({...A,site:''}),side(B)).c.sections[0].rows;
assert.deepEqual([facts.find(f=>f.key==='site').different,facts.find(f=>f.key==='site').unknown],[false,true]);
assert.equal(facts.find(f=>f.key==='uuid').info,true,'Le nom, le DNS et l’UUID sont propres à chaque poste');

// Mot cherché dans le dépôt : le premier qui n’est pas celui de l’éditeur.
const word=(name,status)=>go(side(A,{software:list([name,'1',{status}])}),side(B,{software:list()})).steps[3].items[0].word;
assert.deepEqual([word('Mozilla Firefox (x64 fr)','Mozilla'),word('7-Zip 23.01 (x64)','Igor'),word('Éditeur Lecteur PDF','Éditeur SAS'),word('Notepad++','Équipe'),word('Acme','Acme')],['firefox','7zip','lecteur','notepad','acme']);
// Dix mille lignes de chaque côté.
const many=(n,v)=>list(...Array.from({length:n},(_,i)=>['Paquet-'+i,v]));
const started=performance.now(),big=go(side(A,{packages:many(10000,'1'),software:many(10000,'1')}),side(B,{packages:many(9999,'1'),software:many(9999,'1')}));
assert.deepEqual(big.steps.slice(2).map(s=>s.count),[1,1]);assert(performance.now()-started<6000);
console.log('Remplacer un poste · choix, comparaison et étapes OK');
