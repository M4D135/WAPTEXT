'use strict';
// Node seul : colonnes de Postes, critères du parc et mesures du relevé étendu. Aucun accès au document.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const folder=['../Rust/interface','../../v333/interface'].map(p=>path.resolve(__dirname,p)).find(p=>fs.existsSync(path.join(p,'champs.js')));
assert.ok(folder,'Le module champs.js est absent de la distribution.');
global.window=global;
for(const name of ['formats','recherche','seuils','analyses','champs'])require(path.join(folder,name+'.js'));
const {parc,code}=require('./parc-postes.js'),{create,columns,conflict,followQuery,followReason,time}=window.wxChamps;
const NOW=new Date(2026,11,30,18,24).getTime(),DAY=86400000,now=()=>NOW;
const hosts=parc(2844,NOW),champs=create({now}),rows=champs.load(hosts);
const find=q=>{const {conditions,error}=champs.engine.read(q);assert.equal(error,'',q);return rows.filter(champs.engine.matcher(conditions))};
const refused=q=>{const r=champs.engine.read(q);assert.ok(r.error,q+' devrait être refusé');return r};
const real=test=>hosts.filter(test).length;

const every=[...columns,...window.wxChamps.extras];
assert.deepEqual([columns.length,every.length,new Set(every.map(c=>c.name)).size,new Set(every.map(c=>c.key)).size],[23,32,32,32],'Un nom de recherche par colonne');
assert.ok(every.every(c=>c.help&&!/[—;]/.test(c.help)),'Chaque colonne dit ce qu’elle montre');
assert.equal(rows.length,2844);assert.equal(rows[41].index,41);

// Une valeur absente reste vide, une date illisible reste écrite et ne devient ni récente ni ancienne.
const odd=create({now}).load([{name:'PC-1',contact:'hier',inventory:null,status:'BIZARRE',reachable:'peut-être',businessSite:'',site:'AD-1'},{fqdn:'pc-2.exemple.invalid',contact:'2026-12-30T08:05:00',reachable:true},null,'x']);
assert.equal(odd.length,2);
assert.deepEqual([odd[0].contact,odd[0].text('contact')!=='',odd[0].inventory,odd[0].text('inventory'),odd[0].reachable,odd[0].site,odd[0].adsite],[null,true,null,'','','','AD-1']);
assert.deepEqual([odd[1].name,odd[1].reachable,odd[1].text('contact'),odd[1].text('status')],['pc-2.exemple.invalid','Joignable','30/12/2026 08:05','']);
assert.equal(time('31/02/2026 xx'),null);

// Sans version de référence, personne n’est en retard, même si le parc en montre une plus récente.
assert.match(refused('agent:[retard]').error,/^Aucune version de référence/);champs.setReference('2.6.1.17705');

// Ce que le relevé contient, compté à la main sur les fiches fictives.
for(const [q,n] of [['statut:erreur',real(h=>h.status==='ERROR')],['statut:"à mettre à jour"',real(h=>h.status==='TO-UPGRADE')],['statut:maj',real(h=>h.status==='TO-UPGRADE')],
 ['connexion:joignable',real(h=>h.reachable==='OK')],['connexion:"hors ligne"',real(h=>h.reachable==='DISCONNECTED')],['connexion:[absent]',real(h=>!h.reachable)],['connexion:inconnu',real(h=>!h.reachable)],
 ['contact:>30j',real(h=>(NOW-Date.parse(h.contact))>30*DAY)],['inventaire:[absent]',real(h=>!h.inventory)],['agent:[absent]',real(h=>!h.version)],['agent:[retard]',real(h=>h.version==='2.5.5.15697')],
 ['utilisateur:[conflit]',real(h=>h.relationUsers.length>1)],['ecart:[present]',real(h=>h.siteIssue)],['ip:automatique',real(h=>h.ip.startsWith('169.254'))],['ip:[absent]',real(h=>!h.ip)],
 ['uuid:[absent]',real(h=>!h.uuid)],['site:AA|BB',real(h=>['AA','BB'].includes(h.businessSite))],['os:"windows 10"',real(h=>/Windows 10/.test(h.os))]]){assert.equal(find(q).length,n,q);assert.ok(n>0,q)}

// Réseau habituel d’un site : la majorité du relevé, jamais une liste écrite à l’avance.
const strange=find('ip:[inhabituelle]'),usual=new Map();
for(const h of hosts){const net=/^10\.\d+\.\d+/.exec(h.ip)?.[0];if(net){const m=usual.get(h.businessSite)||usual.set(h.businessSite,new Map()).get(h.businessSite);m.set(net,(m.get(net)||0)+1)}}
const main=s=>[...usual.get(s)].sort((a,b)=>b[1]-a[1])[0][0]+'.0/24';
assert.ok(strange.length>10&&strange.length<60);
for(const r of strange)assert.notEqual(r.ip.split('.').slice(0,3).join('.')+'.0/24',main(r.site),r.name);
assert.equal(champs.usualNetwork(rows[0]),main('AA'));
assert.ok(!strange.some(r=>r.ip.startsWith('169.254')||!r.ip),'Une adresse automatique ou absente ne dit rien du site');
const small=create({now});small.load(hosts.slice(0,4).map(h=>({...h,businessSite:'ZZ'})));
assert.match(small.engine.read('ip:[inhabituelle]').error,/au moins cinq postes/);assert.equal(small.engine.read('ip:[inhabituelle]').need,'data');

// Une information que personne ne transmet n’est pas « absente » de chaque poste.
const mute=create({now});mute.load(hosts.slice(0,9).map(h=>({...h,audit:'',ip:''})));
assert.match(mute.engine.read('audit:[absent]').error,/audit/i);assert.equal(mute.engine.read('ecart:[absent]').error,'','L’écart vient de WAPTEXT, pas du serveur');
assert.match(mute.engine.read('agent:[retard]').error,/^Aucune version de référence/);
// Ce champ n’est transmis pour personne : ni « aucun poste », ni « tous sauf ». Un seul poste qui le donne suffit à répondre.
for(const [name,own,queries] of [['Dernier contact',{contact:''},['contact:>30j','contact:<7j','-contact:>30j']],['État WAPT',{status:''},['statut:erreur','-statut:erreur','statut:!ok']],
 ['Connexion',{reachable:''},['connexion:joignable','-connexion:joignable','connexion:inconnu']],['Agent',{version:''},['agent:[retard]','agent:<2.6','-agent:2.5']],
 ['Adresse IP',{ip:''},['ip:automatique','ip:10.1.0.0/16','-ip:privee']],['Utilisateur',{user:'',relationUsers:[]},['utilisateur:dupont','utilisateur:[conflit]']],['Inventaire',{inventory:null},['inventaire:<30j','inventaire:[absent]|>30j']]]){
 const none=create({now}),one=create({now});one.setReference('2.6.1.17705');const bare=hosts.slice(0,60).map(h=>({...h,...own}));none.load(bare);one.load([...bare,hosts[60]]);
 for(const q of queries){
  assert.deepEqual([none.engine.read(q).error,none.engine.read(q).need],['Ce relevé ne contient aucune valeur pour « '+name+' ». On ne peut rien en conclure.','data'],q);
  if(q!=='utilisateur:[conflit]')assert.equal(one.engine.read(q).error,'',q)
 }
}
const nobody=create({now});nobody.load([]);assert.equal(nobody.engine.read('statut:erreur').error,'','Un parc vide compte bien zéro poste');
// Deux critères comparent deux informations. Quand personne n’a les deux, l’absence d’écart ne prouve rien.
const lone=create({now});lone.load(hosts.slice(0,60).map(h=>({...h,relationUsers:h.relationUsers.slice(0,1),site:'',ouSite:'',siteIssue:''})));
assert.deepEqual([lone.engine.read('utilisateur:[conflit]').need,lone.engine.read('utilisateur:[conflit]').error],['data','Aucun poste n’a deux relevés de compte à comparer.']);
assert.deepEqual([lone.engine.read('ecart:[present]').need,lone.engine.read('ecart:[present]').error],['data','Aucun poste n’a à la fois un site dans son nom et une unité à comparer.']);
assert.deepEqual(lone.engine.read('site:AA').error,'');

// Comptes : seul un désaccord entre deux sources compte.
const account=(...l)=>({host:{relationUsers:l.map(([source,login])=>({source,login}))}});
assert.equal(conflict(account(['connected','a'],['last','a'])),false);assert.equal(conflict(account(['connected','a'],['last','b'])),true);
assert.equal(conflict(account(['connected','a'],['connected','b'])),false);assert.equal(conflict({host:{}}),false);

// Relevé étendu : non lu, il le dit. Lu, il répond. Une identité partagée ne reçoit la mesure de personne.
for(const q of ['disque:[plein]','disque:<10go','demarrage:>30j','redemarrage:[attendu]','groupe:base','groupead:postes'])assert.deepEqual([refused(q).need,/n’a pas été lu/.test(refused(q).error)],['extended',true],q);
assert.deepEqual([refused('logiciel:7-zip').need,/^Les logiciels de tout le parc ne sont pas lus/.test(refused('logiciel:7-zip').error)],['software',true]);
const GIB=2**30,shared=rows.find(r=>r.uuid.startsWith('20000000')),data={
 [rows[0].uuid]:{drives:[{name:'C:',system:true,size:200*GIB,free:4*GIB}],boot:'2026-10-01T08:00:00',pending:['paquet'],groups:['base','bureau'],adGroups:['Postes standards'],software:['7-Zip','Firefox']},
 [rows[1].uuid]:{drives:[{name:'C:',system:true,size:200*GIB,free:90*GIB}],boot:'2026-12-29T08:00:00',pending:false,groups:['base'],adGroups:[]},
 [shared.uuid]:{drives:[{name:'C:',system:true,size:200*GIB,free:GIB}],pending:true}};
let report={at:NOW,data:id=>data[id]||null};
const wide=create({now,wide:()=>report}),list=wide.load(hosts),ask=q=>{const {conditions,error}=wide.engine.read(q);assert.equal(error,'',q);return list.filter(wide.engine.matcher(conditions)).map(r=>r.index)};
assert.deepEqual([ask('disque:[plein]'),ask('disque:<10go'),ask('disque:>=50gio'),ask('demarrage:>30j'),ask('redemarrage:[attendu]'),ask('groupe:base'),ask('groupe:bureau'),ask('groupead:"postes standards"')],[[0],[0],[1],[0],[0],[0,1],[0],[0]]);
assert.deepEqual([ask('logiciel:7-zip'),ask('logiciel:[absent]').length],[[0],rows.length-1]);
// Un poste non mesuré ne prouve rien : ni « sauf ce groupe », ni « disque sain ». [absent] le retrouve.
assert.deepEqual([ask('-groupe:bureau'),ask('groupe:!bureau'),ask('-groupe:compta'),ask('-disque:[plein]'),ask('-logiciel:vlc'),ask('-groupe:[present]').length],[[1],[1],[0,1],[1],[0],rows.length-2]);
assert.equal(wide.measure(list[shared.index]),null);assert.equal(wide.wideAt(),NOW);
report=null;wide.refresh();assert.match(wide.engine.read('disque:[plein]').error,/n’a pas été lu/);
report={at:NOW,data:()=>({})};wide.refresh();assert.match(wide.engine.read('disque:[plein]').error,/ne donne pas/);

// À recontacter : hors ligne, sans contact depuis le seuil, inventaire absent ou aussi ancien.
for(const days of [7,30,90]){
 const old=t=>!t||NOW-Date.parse(t)>days*DAY,got=find(followQuery(days));
 assert.equal(got.length,real(h=>h.reachable==='DISCONNECTED'&&NOW-Date.parse(h.contact)>days*DAY&&old(h.inventory)),days+' jours');
 assert.ok(got.length>0)
}
const lost=find(followQuery(30))[0];assert.match(followReason(lost,NOW),/^Hors ligne · contact il y a \d+ .* · (?:aucun inventaire|inventaire il y a .*)$/);

// Un site corrigé dans le relevé se relit sans changer d’objet : les cases cochées restent.
const kept=rows[0];hosts[0].businessSite='ZZ';champs.reread();assert.equal(rows[0],kept);assert.equal(kept.site,'ZZ');assert.equal(find('site:ZZ').length,1);
champs.setReference('9.0');assert.equal(find('agent:[retard]').length,real(h=>h.version));

const many=parc(10000,NOW),fast=create({now}),start=performance.now(),loaded=fast.load(many);
for(const q of ['statut:erreur','contact:>30j site:AA|AB','ip:[inhabituelle]','compte0042'])loaded.filter(fast.engine.matcher(fast.engine.read(q).conditions));
const spent=performance.now()-start;assert.ok(spent<9000,'dix mille postes en '+Math.round(spent)+' ms');
assert.equal(code(27),'BB');
console.log('Champs de Postes OK · 32 colonnes, critères du parc, réseau habituel, relevé étendu, postes à recontacter · 10 000 postes en '+Math.round(spent)+' ms');
