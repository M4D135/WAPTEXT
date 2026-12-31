'use strict';
// Contrôle rapide d’un poste : deux lectures, un poste de référence, un texte de ticket.
const assert=require('node:assert/strict');
global.window={};require('../Rust/interface/controle.js');
const {compare,verdict,book,text}=window.wxControle;
const at=Date.parse('2026-12-31T08:00:00'),T={ping:'Réponse au ping',service:'Service WAPT',disks:'Disques',memory:'Mémoire',clock:'Horloge',boot:'Dernier démarrage'};
const check=(over={},model='Modèle X')=>({maker:'Exemple',model,rows:Object.keys(T).map(key=>({key,title:T[key],state:'ok',text:key==='ping'?'10.0.0.5 · 3 ms':'texte '+key,at,values:{disks:{'C:':100,'D:':400},memory:{libre:8},boot:{'démarrage':1000}}[key]||{},...over[key]}))});
const kinds=(a,b)=>Object.fromEntries(compare(a,b).rows.filter(r=>r.change).map(r=>[r.key,r.change.kind+' · '+r.change.text]));

// Une seule lecture : rien à comparer, et rien n’est annoncé.
let one=compare(null,check());
assert.deepEqual([one.text,one.rows.length,one.rows.every(r=>r.change===null&&r.before===null)],['',6,true]);
assert.equal(compare(check(),check()).text,'Aucun changement depuis la lecture précédente');

// L’état passe avant la valeur, et un sens est toujours donné.
assert.deepEqual(kinds(check({service:{state:'bad'}}),check()),{service:'better · en défaut → bon'});
assert.deepEqual(kinds(check(),check({disks:{state:'warn',values:{'C:':5,'D:':400}}})),{disks:'worse · bon → à vérifier'});
assert.deepEqual(kinds(check(),check({disks:{values:{'C:':112.5,'D:':400.4}},memory:{values:{libre:6}}})),{disks:'moved · C: +12,5 Gio',memory:'moved · −2 Gio'});
assert.deepEqual(kinds(check(),check({disks:{values:{'C:':99.7,'E:':10}},memory:{values:{libre:8.9}},ping:{text:'10.0.0.5 · 40 ms',values:{ms:40}}})),{});
// Le nom mène ailleurs qu’à la lecture précédente : cela se voit, même si le ping répond.
assert.deepEqual(kinds(check(),check({ping:{text:'10.0.0.9 · 3 ms'}})),{ping:'moved · Autre adresse'});
// Un redémarrage se voit même quand tout est bon. Quelques secondes d’arrondi n’en sont pas un.
assert.deepEqual(kinds(check(),check({boot:{values:{'démarrage':5000}}})),{boot:'moved · Redémarré entre les deux lectures'});
assert.deepEqual(kinds(check(),check({boot:{values:{'démarrage':1030}}})),{});
assert.deepEqual(kinds(check({boot:{values:{'démarrage':5000}}}),check()),{});
// Une lecture refusée n’est ni meilleure ni pire.
assert.deepEqual(kinds(check(),check({clock:{state:'unknown'}})),{clock:'unsure · Non lue cette fois'});
assert.deepEqual(kinds(check({clock:{state:'unknown'}}),check({clock:{state:'bad'}})),{clock:'unsure · Lue cette fois'});
assert.deepEqual(kinds(check({clock:{state:'unknown'}}),check({clock:{state:'unknown'}})),{});
assert.deepEqual(kinds(check({clock:{state:'inventé'}}),check()),{clock:'unsure · Lue cette fois'});
const all=compare(check({service:{state:'bad'},clock:{state:'unknown'}}),check({ping:{state:'warn'},memory:{values:{libre:4}},disks:{values:{'C:':50}}}));
assert.deepEqual([all.better,all.worse,all.moved,all.unsure,all.text],[1,1,2,1,'1 amélioration · 1 dégradation · 2 valeurs changées · 1 ligne lue une seule fois']);

// Verdict : le pire l’emporte, l’inconnu ne se cache pas.
assert.equal(verdict(check()).state,'ok');
assert.deepEqual(verdict(check({service:{state:'bad'},disks:{state:'warn'}})),{state:'bad',text:'En défaut : Service WAPT'});
assert.deepEqual(verdict(check({disks:{state:'warn'},clock:{state:'unknown'}})),{state:'warn',text:'À vérifier : Disques'});
assert.deepEqual(verdict(check({clock:{state:'unknown'}})),{state:'unknown',text:'Rien d’anormal dans ce qui a été lu. Non lu : Horloge'});
for(const bad of [null,{},{rows:'x'},{rows:[]}])assert.equal(verdict(bad).state,'unknown');

// Livre de séance : deux lectures par poste, un poste sain du même modèle.
const b=book({max:3}),A={uuid:'AAAA-1',name:'PC-A'},B={uuid:'BBBB-2',name:'PC-B'},C={uuid:'CCCC-3',name:'PC-C'};
b.add(A,check({service:{state:'bad'}}));
assert.equal(b.get(A).previous,null);
b.add({...A,uuid:'aaaa-1'},check());
assert.deepEqual([b.size,verdict(b.get(A).previous).state,verdict(b.get(A).current).state],[1,'bad','ok']);
assert.equal(b.reference(A),null);
b.add(B,check({disks:{state:'warn'}}));assert.equal(b.reference(A),null);assert.equal(b.reference(B).host.name,'PC-A');
b.add(C,check({},'Modèle Y'));assert.equal(b.reference(C),null);
b.add(B,check());assert.equal(b.reference(A).host.name,'PC-B');
b.add({uuid:'DDDD-4',name:'PC-D'},check({},' modèle x '));
assert.deepEqual([b.size,b.get(A)],[3,null]);
assert.equal(b.reference(B).host.name,'PC-D');
b.add(C,check({},''));assert.equal(b.reference(C),null);
assert.deepEqual([b.add({},check()),b.add(A,null),b.add(A,{rows:'x'}),b.reference(A)],[null,null,null,null]);
assert.deepEqual([b.mark(B,'ok'),b.get(B).note,b.mark(B,'autre'),b.mark(A,'ok')],[true,'ok',false,false]);
// Un nouveau contrôle remet la marque à zéro : elle parlait de l’ancien.
b.add(B,check());assert.equal(b.get(B).note,'');
assert.deepEqual([b.forget(B),b.forget(B),b.size],[true,false,2]);b.clear();assert.equal(b.size,0);
// Sans UUID, le nom suffit à retrouver la fiche dans la séance.
b.add({name:'PC-Z'},check());assert.equal(b.get({name:'pc-z'}).host.name,'PC-Z');

// Texte pour un ticket : l’adresse IP reste hors du texte par défaut.
b.add(A,check({service:{state:'bad',text:'Arrêté · automatique'}}));b.add(A,check({service:{text:'En cours · automatique'}}));b.mark(A,'ok');
const t=text(b.get(A));
assert.deepEqual(t.split('\n').slice(0,3),['Contrôle rapide de PC-A · Vérifié','08:00 · Réponse au ping : 3 ms (bon)','08:00 · Service WAPT : En cours · automatique (bon) · en défaut → bon']);
assert.ok(t.endsWith('Les six lectures sont bonnes\n1 amélioration'));
assert.ok(!t.includes('10.0.0.5')&&text(b.get(A),{address:true}).includes('10.0.0.5 · 3 ms'));
assert.ok(!text(b.get({name:'pc-z'})).includes('changement'));
assert.deepEqual([text(null),text({})],['','']);
console.log('Contrôle OK · écarts, refus, redémarrage, référence du même modèle et texte de ticket');
