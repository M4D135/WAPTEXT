'use strict';
process.env.TZ='Europe/Paris';
// Node seul : ce qu’une note de ticket dit, et surtout ce qu’elle ne dit pas. Données fictives.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const root=path.resolve(__dirname,'../Rust/interface');
global.window={};
require(root+'/formats.js');require(root+'/note.js');
// Le module compose un texte. Il ne lit, ne copie et n’envoie rien.
assert.doesNotMatch(fs.readFileSync(root+'/note.js','utf8'),/\bsend\(|postMessage|fetch\(|document\.|clipboard|localStorage/);
const {options,build}=window.wxNote;
const NOW=new Date(2026,11,30,18,24).getTime(),HOUR=3600000,ALL={name:true,user:true,ip:true,uuid:true,ou:true,detail:true};
const freeze=v=>{if(v&&typeof v==='object'){Object.values(v).forEach(freeze);Object.freeze(v)}return v};
const iso=t=>new Date(t).toISOString();
const host=freeze({name:'PC-01',fqdn:'pc-01.exemple.test',uuid:'{11111111-2222-3333-4444-555555555555}',os:'Windows 11 Professionnel',model:'Portable 14',version:'2.6.1.17765',status:'ERROR',audit:'WARNING',reachable:'OK',
 contact:iso(NOW-HOUR),inventory:iso(NOW-3*HOUR),ou:'OU=Postes, OU=Centre,DC=exemple,DC=test',ip:'192.0.2.21, 192.0.2.22',user:'LABO\\c.martin',relationUsers:[{account:'LABO\\a.durand',login:'a.durand',source:'last',stamp:iso(NOW)}]});
const ad=freeze({Name:'PC-01',DNS:'pc-01.exemple.test',DN:'CN=PC-01,OU=Postes,OU=Centre,DC=exemple,DC=test',Enabled:true,OS:'Windows 11 Pro',Changed:iso(NOW-72*HOUR),Partial:false,at:NOW-60000});
const service=freeze({state:'En cours d’exécution',mode:'Automatique',at:NOW-120000});
const check=freeze({rows:[{title:'État WAPT',state:'bad',text:'Erreur sur demo-lecteur'},{title:'Audit',state:'warn',text:'Vérifié sur pc-01 par C.MARTIN depuis 192.0.2.22'}]});
const note=(include={},over={})=>build({host,ad,service,check,stamp:'30/12/2026 17:40:12',...over},{include});

assert.ok(Object.isFrozen(options)&&options.every(Object.isFrozen));
assert.deepEqual(options.map(o=>[o.id,o.checked]),['name','user','ip','uuid','ou','detail'].map(id=>[id,false]),'Rien n’est coché au départ');

const bare=note();
assert.equal(bare.text,`WAPT · relevé du 30/12/2026 17:40
État · Erreur
Audit · Avertissement
Connexion · Joignable
Dernier contact · 30/12/2026 17:24
Inventaire · 30/12/2026 15:24
Système · Windows 11 Professionnel
Modèle · Portable 14
Agent WAPT · 2.6.1.17765

À regarder · 2
État WAPT · grave
Audit · à vérifier

Annuaire · lu le 30/12/2026 18:23
Compte ordinateur · actif
Système · Windows 11 Pro
Modifié · 27/12/2026 18:24

Service WAPT · lu le 30/12/2026 18:22
État · En cours d’exécution
Démarrage · Automatique`);
assert.deepEqual(bare.missing,[]);
assert.deepEqual(bare.hidden,['Nom du poste','Utilisateur','Adresse IP','UUID','Unité d’annuaire','Détail du contrôle']);

const full=note(ALL).text;
for(const line of ['Poste · pc-01.exemple.test','Utilisateur · LABO\\c.martin','Adresse IP · 192.0.2.21, 192.0.2.22','UUID · {11111111-2222-3333-4444-555555555555}','Unité · OU=Postes, OU=Centre,DC=exemple,DC=test','Emplacement · CN=PC-01,OU=Postes,OU=Centre,DC=exemple,DC=test','État WAPT · grave · Erreur sur demo-lecteur'])assert.ok(full.split('\n').includes(line),line);
assert.deepEqual(note(ALL).hidden,[]);assert.doesNotMatch(full,/masqué/);

// L’écart entre WAPT et l’annuaire se dit sans donner la valeur : l’unité reste décochée.
const compare=freeze([{key:'name',same:true,wapt:'PC-01',ad:'PC-01'},{key:'unit',same:false,wapt:'OU=Postes',ad:'OU=Centre'},{key:'system',same:null,wapt:'–',ad:'–'},{key:'active',same:false},{key:'changed',same:null}]);
assert.equal(note({},{compare}).text.split('\n').find(l=>l.startsWith('Par rapport')),'Par rapport à WAPT · nom identique, unité différente, système non comparable');
assert.doesNotMatch(note({},{compare}).text,/OU=/);assert.doesNotMatch(note({},{compare,ad:null}).text,/Par rapport/);

// Une donnée exclue ne revient pas par le texte d’un contrôle, un modèle ou un chemin d’annuaire.
assert.ok(note({detail:true}).text.includes('Audit · à vérifier · Vérifié sur [masqué] par [masqué] depuis [masqué]'));
// Un UUID partagé ou invalide ne passe pas pour un identifiant sûr.
assert.match(build({host:{...host,uuidIssue:true}},{include:{uuid:true}}).text,/^UUID · \{11111111-2222-3333-4444-555555555555\} · à vérifier$/m);
assert.doesNotMatch(build({host},{include:{uuid:true}}).text,/555555555555\} · à vérifier/);assert.doesNotMatch(build({host:{...host,uuidIssue:true}},{include:{}}).text,/11111111/);
for(const id of ['name','user','ip','uuid','ou']){
 const others={...ALL,[id]:false},text=note(others,{host:{...host,model:'Prêté pc-01.EXEMPLE.test PC-01 labo\\C.Martin a.durand 192.0.2.22 11111111-2222-3333-4444-555555555555 OU=Centre'}}).text;
 const secret={name:/pc-01/i,user:/martin|durand/i,ip:/192\.0\.2/,uuid:/11111111/,ou:/OU=/i}[id];
 assert.doesNotMatch(text,secret,id);assert.match(text,/\[masqué\]/);
 for(const [other,rule] of Object.entries({name:/pc-01/i,user:/martin/i,ip:/192\.0\.2/,uuid:/11111111/,ou:/OU=/i}))if(other!==id&&!(id==='ou'&&other==='name'))assert.match(text,rule,id+' garde '+other)
}
// Mot entier : un autre poste au nom voisin reste lisible. Sous trois caractères, un nom n’est pas cherché.
const near=note({},{host:{...host,model:'PC-011 xPC-01 PC-01'}}).text;
assert.ok(near.includes('Modèle · PC-011 xPC-01 [masqué]'));
assert.ok(note({},{ad:null,host:{...host,name:'PC',fqdn:'',user:'',relationUsers:null,model:'PC compact'}}).text.includes('Modèle · PC compact'));
// Un motif d’expression régulière dans un nom ne casse pas la recherche.
assert.ok(note({},{ad:null,host:{...host,name:'PC(1)+[x]',fqdn:'',model:'PC(1)+[x] prêté'}}).text.includes('Modèle · [masqué] prêté'));
// Le masquage passe avant la coupe : un nom à cheval sur la limite ne ressort pas en partie.
const cut=note({},{host:{...host,model:'x'.repeat(196)+' PC-01'}}).text.split('\n').find(l=>l.startsWith('Modèle'));
assert.doesNotMatch(cut,/PC-?0?$/i);assert.equal([...cut.slice('Modèle · '.length)].length,200);

// Non lu, vide et absent restent trois réponses.
const none=build();assert.match(build({host}).text,/^WAPT · relevé sans date\n/);assert.equal(none.text,'WAPT · non lu\n\nAnnuaire · non lu\n\nService WAPT · non lu');assert.deepEqual(none.missing,['WAPT','Annuaire','Service']);assert.deepEqual(none.hidden,[]);
const holes=note(ALL,{host:{name:'PC-09'},ad:{at:NOW,Partial:true},service:{at:NOW}}).text;
assert.ok(holes.includes('État · –\nAudit · –\nConnexion · –\nDernier contact · –\nInventaire · –\nSystème · –\nModèle · –\nAgent WAPT · –\nUtilisateur · –'));
assert.ok(holes.includes('Annuaire · lu le 30/12/2026 18:24, lecture partielle\nCompte ordinateur · –'));assert.ok(holes.includes('Service WAPT · lu le 30/12/2026 18:24\nÉtat · –\nDémarrage · –'));
assert.ok(note({},{check:{rows:[]}}).text.includes('À regarder · rien dans ce qui a été lu'));assert.ok(!note({},{check:null}).text.includes('À regarder'));
assert.ok(note({},{ad:{...ad,Enabled:false}}).text.includes('Compte ordinateur · désactivé'));
// Un code inconnu est montré tel quel. Une valeur sur plusieurs lignes n’en crée pas une fausse.
assert.ok(note({},{host:{...host,status:'BIZARRE'}}).text.includes('État · BIZARRE'));
assert.ok(note({},{host:{...host,model:'A\r\nÉtat · OK\u2028\u0007fin'}}).text.includes('Modèle · A État · OK fin'));
const given=JSON.stringify([host,ad,service,check]);note(ALL);assert.equal(JSON.stringify([host,ad,service,check]),given);
console.log('Note OK · parties, dates, exclusions par défaut, masquage et valeurs absentes');
