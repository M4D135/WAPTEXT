'use strict';
process.env.TZ='Europe/Paris';
const path=require('node:path'),assert=require('node:assert/strict');
const script=path.resolve(__dirname,'../Rust/interface/formats.js');
global.window={};
require(script);
const F=window.wxFormat;
const at=(y,mo,d,h=0,mi=0,s=0)=>new Date(y,mo-1,d,h,mi,s).getTime();
for(const v of [null,undefined,'','-','–','—','n/a','N/A','Non renseigné',' non renseigné '])assert.equal(F.instant(v),null,'Absent : '+String(v));
assert.deepEqual(F.instant('2026-12-30T17:24:00Z'),{time:Date.UTC(2026,11,30,17,24,0),dayOnly:false});
assert.equal(F.instant('2026-12-30 17:24:00.123456+01:00').time,Date.UTC(2026,11,30,16,24,0,123));
assert.equal(F.instant('2026-12-30 17:24:00+01').time,Date.UTC(2026,11,30,16,24,0));
assert.equal(F.instant('2026-12-30T17:24:00').time,at(2026,12,30,17,24,0));
assert.deepEqual(F.instant('2026-12-30'),{time:at(2026,12,30),dayOnly:true});
assert.deepEqual(F.instant('30/12/2026 18:24:05'),{time:at(2026,12,30,18,24,5),dayOnly:false});
assert.deepEqual(F.instant('30/12/2026 18:24'),{time:at(2026,12,30,18,24),dayOnly:false});assert.deepEqual(F.instant('2026-12-30T17:24Z'),{time:Date.UTC(2026,11,30,17,24),dayOnly:false});
assert.deepEqual(F.instant('30/12/2026'),{time:at(2026,12,30),dayOnly:true});
assert.deepEqual(F.instant('20261230'),{time:at(2026,12,30),dayOnly:true});
// Date de WMI, avec son décalage en minutes. Minuit UTC pile : un jour, sans heure.
assert.deepEqual(F.instant('20230621000000.000000-000'),{time:at(2023,6,21),dayOnly:true});
assert.deepEqual(F.instant('20261230182400.250000+060'),{time:Date.UTC(2026,11,30,17,24,0,250),dayOnly:false});
assert.equal(F.instant('20261230182400.000000-300').time,Date.UTC(2026,11,30,23,24));
for(const bad of ['20260230182400.000000+060','20261230246000.000000+060','20261230182400.000000+900','********000000.000000+***'])assert.ok(Number.isNaN(F.instant(bad).time),'Date WMI illisible : '+bad);
assert.deepEqual(F.instant('1767100000'),{time:1767100000000,dayOnly:false});
assert.deepEqual(F.instant(1767100000),{time:1767100000000,dayOnly:false});
assert.deepEqual(F.instant('1767100000123'),{time:1767100000123,dayOnly:false});
assert.deepEqual(F.instant(1767100000123),{time:1767100000123,dayOnly:false});
for(const bad of ['31/02/2026','2026-02-31','2026-13-01','30/12/2026 24:00:00','30/12/2026 18:60:00','2026-12-30T17:24:60Z','20260230','12345','abc','30-12-2026','2026/12/30'])assert.ok(Number.isNaN(F.instant(bad).time),'Illisible : '+bad);
// Bornes des heures et des décalages horaires : la limite passe, la suivante est refusée.
for(const [raw,time] of [
 ['2026-12-30T23:59:59Z',Date.UTC(2026,11,30,23,59,59)],['30/12/2026 23:59:59',at(2026,12,30,23,59,59)],['30/12/2026 00:00:00',at(2026,12,30)],
 ['2026-12-30T12:00:00-05:30',Date.UTC(2026,11,30,17,30)],['2026-12-30T12:00:00+0545',Date.UTC(2026,11,30,6,15)],['2026-12-30T12:00:00+14:00',Date.UTC(2026,11,29,22)],
 ['2026-12-30T12:00:00.5Z',Date.UTC(2026,11,30,12,0,0,500)],['2026-01-01',at(2026,1,1)],['31/12/2026',at(2026,12,31)],[0,NaN],['0000000000',0]
])assert.equal(F.instant(raw).time,time,String(raw));
for(const bad of ['2026-12-30T24:00:00Z','2026-12-30T12:60:00Z','30/12/2026 12:00:60','2026-12-30T12:00:00+15:00','2026-12-30T12:00:00+14:30','2026-12-30T12:00:00+01:60','00/12/2026','30/00/2026','2026-12-00',-176710000,1.5])assert.ok(Number.isNaN(F.instant(bad).time),'Hors bornes : '+bad);
assert.ok(Number.isNaN(F.instant('29/03/2026 02:30:00').time),'Heure d’été inexistante rejetée');
assert.equal(F.instant('29/03/2026 01:30:00').time,at(2026,3,29,1,30,0),'Avant le passage d’heure');
assert.equal(F.instant('29/03/2026 03:30:00').time,at(2026,3,29,3,30,0),'Après le passage d’heure');
assert.equal(F.date(null),'–');assert.equal(F.date(''),'–');
assert.equal(F.date('pas une date'),'pas une date','Illisible renvoyée telle quelle');
assert.equal(F.date('2026-12-30T17:24:00Z',{now:at(2026,12,30,21,24,0)}),'30/12/2026 18:24 · il y a 3 h');
assert.equal(F.date('2026-12-30T17:24:00Z',{now:at(2026,12,30,21,24,0),relative:false}),'30/12/2026 18:24');
assert.equal(F.date('30/12/2026',{now:at(2026,12,31,12)}),'30/12/2026 · hier');
assert.equal(F.date('31/12/2026 23:00:00',{now:at(2027,1,1,1)}),'31/12/2026 23:00 · il y a 2 h','Changement d’année sans hier');
assert.equal(F.date('31/12/2026',{now:at(2027,1,1)}),'31/12/2026 · hier','Changement d’année jour seul');
assert.equal(F.date('31/12/2026 23:00:00',{now:at(2027,1,2,12)}),'31/12/2026 23:00 · il y a 2 j','Jours de calendrier après 24 h');
assert.equal(F.date('31/12/2026 23:00:00',{now:at(2027,1,1,23,30)}),'31/12/2026 23:00 · hier');
assert.equal(F.age(at(2026,12,30,12),at(2026,12,30,12,0,30)),'à l’instant');
assert.equal(F.age(at(2026,12,30,12),at(2026,12,30,12,5)),'il y a 5 min');
for(const [seconds,text] of [[0,'à l’instant'],[59,'à l’instant'],[60,'il y a 1 min'],[3599,'il y a 59 min'],[3600,'il y a 1 h']])assert.equal(F.age(at(2026,12,30,12),at(2026,12,30,12,0,seconds)),text);
assert.equal(F.age(at(2026,12,28),at(2026,12,30),true),'il y a 2 j');assert.equal(F.age(at(2027,1,2),at(2026,12,30),true),'dans 3 j');
assert.equal(F.age(at(2026,12,30,12),at(2026,12,30,15)),'il y a 3 h');
assert.equal(F.age(at(2026,12,30,12),at(2026,12,31,13)),'hier');
assert.equal(F.age(at(2026,12,18,12),at(2026,12,30,12)),'il y a 12 j');
assert.equal(F.age(at(2026,10,31,12),at(2026,12,30,12)),'il y a 2 mois');
assert.equal(F.age(at(2024,12,30,12),at(2026,12,30,12)),'il y a 2 ans');
assert.equal(F.age(at(2026,12,30,15),at(2026,12,30,12)),'dans 3 h');
assert.equal(F.age(at(2026,12,30,12,5),at(2026,12,30,12)),'dans 5 min');
assert.equal(F.age(at(2026,12,31,12),at(2026,12,30,12)),'demain');
assert.equal(F.age(at(2026,12,18,12),at(2026,12,30,12),true),'il y a 12 j');
assert.equal(F.age(at(2026,12,30,12),at(2026,12,30,23),true),'aujourd’hui');
assert.equal(F.age(at(2026,12,29,12),at(2026,12,30,12),true),'hier');
assert.equal(F.age(at(2026,12,31,12),at(2026,12,30,12),true),'demain');
assert.equal(F.title(null),'Donnée absente');
assert.equal(F.title('xxx'),'Date illisible · texte d’origine');
assert.equal(F.title('2026-12-30T17:24:00Z'),'UTC 2026-12-30 17:24:00');
assert.equal(F.title('2026-12-30'),'Jour 2026-12-30');
assert.deepEqual(F.state(null),{text:'–',tone:'none',code:'',known:false});
assert.deepEqual(F.state(' up_to_date '),{text:'OK',tone:'ok',code:' up_to_date ',known:true});
assert.equal(F.state('TO_UPGRADE').text,'À mettre à jour');assert.equal(F.state('ERROR').tone,'bad');
assert.equal(F.state('WARNING').tone,'warn');assert.equal(F.state('PENDING').tone,'run');
assert.deepEqual(F.state('UNKNOWN'),{text:'Inconnu',tone:'none',code:'UNKNOWN',known:true});
assert.deepEqual(F.state('BIZARRE'),{text:'Inconnu',tone:'none',code:'BIZARRE',known:false});
assert.equal(F.state('À mettre à jour').text,'À mettre à jour');assert.equal(F.state('Échec').tone,'bad');
assert.equal(F.state('INSTALL_ERROR').text,'Erreur');assert.deepEqual(F.state('INSTALL_ERROR','audit'),{text:'Inconnu',tone:'none',code:'INSTALL_ERROR',known:false});
assert.equal(F.state('OK','audit').text,'OK');assert.equal(F.state('FAILED','audit').text,'Erreur');
assert.equal(F.state('OK','package').text,'Installé');assert.equal(F.state('DOWNLOAD','package').text,'Téléchargement');
assert.equal(F.state('CANCELLED','package').text,'Annulé');assert.equal(F.state('NEED-INSTALL','package').text,'À installer');
assert.equal(F.state('MISSING','package').tone,'warn');assert.equal(F.state('RETRY','package').text,'Nouvel essai');
assert.equal(F.state('RUNNING','service').text,'Démarré');assert.equal(F.state('STOP-PENDING','service').text,'Arrêt en cours');
assert.equal(F.state('PAUSED','service').tone,'warn');assert.equal(F.state('STOPPED','service').tone,'off');
assert.equal(F.state(true,'reach').text,'Joignable');assert.equal(F.state('en ligne','reach').tone,'ok');
assert.equal(F.state(false,'reach').text,'Hors ligne');assert.equal(F.state('0','reach').tone,'off');
assert.equal(F.state('peut-être','reach').text,'Inconnu');assert.equal(F.state('peut-être','reach').known,false);
assert.equal(F.number(1234567),'1\u202f234\u202f567');assert.equal(F.number(1.5,1),'1,5');assert.equal(F.number(NaN),'–');assert.equal(F.number(Infinity),'–');
assert.equal(F.plural(1,'poste'),'1 poste');assert.equal(F.plural(0,'poste'),'0 poste');assert.equal(F.plural(2,'poste'),'2 postes');
assert.equal(F.plural(2,'jour','jours'),'2 jours');
for(const [n,text] of [[0,'0 octets'.replace('octets','octet')],[1,'1 octet'],[2,'2 octets'],[1023,'1\u202f023 octets'],[1024,'1 Kio'],[99.96*1024,'100 Kio'],[100*1024,'100 Kio'],[1024**2-1,'1 Mio'],[1024**2,'1 Mio'],[1024**5,'1 Pio'],[2048*1024**5,'2\u202f048 Pio']])assert.equal(F.bytes(n),text,String(n));
assert.equal(F.number(1.25,2),'1,25');assert.equal(F.number(1.5,-1),'2');assert.equal(F.number(1.5,21),'2');
assert.equal(F.bytes(512),'512 octets');assert.equal(F.bytes(820*1024*1024),'820 Mio');
assert.equal(F.bytes(1.5*1024*1024*1024),'1,5 Gio');assert.equal(F.bytes(-1),'–');assert.equal(F.bytes(null),'–');assert.equal(F.bytes(NaN),'–');
global.document={
 createTextNode:text=>({textContent:text}),
 createElement(tag){
  const el={tagName:tag.toUpperCase(),children:[],attrs:{},dataset:{},setAttribute(k,v){this.attrs[k]=v},append(...nodes){this.children.push(...nodes)},replaceChildren(...nodes){this._text=undefined;this.children=nodes},set textContent(v){this._text=v},get textContent(){return this._text??this.children.map(c=>c.textContent??'').join('')}};
  return el
 }
};
const node=F.dateNode('2026-12-30T17:24:00Z',{now:at(2026,12,30,21,24,0)});
assert.equal(node.tagName,'TIME');assert.equal(node.textContent,'30/12/2026 18:24 · il y a 3 h');
assert.deepEqual(node.children.map(n=>n.textContent),['30/12/2026 18:24',' ','· il y a 3 h']);
assert.equal(node.title,'UTC 2026-12-30 17:24:00');assert.equal(node.dateTime,'2026-12-30T17:24:00.000Z');
assert.equal(F.dateNode('2026-12-30',{now:at(2026,12,31)}).dateTime,'2026-12-30');
const snode=F.stateNode('ERROR','host');
assert.equal(snode.className,'tag wx-state');assert.equal(snode.attrs['data-tone'],'bad');
assert.equal(snode.children[0].tagName,'I');assert.equal(snode.children[0].attrs['aria-hidden'],'true');
assert.equal(snode.children[0].textContent,'✕');assert.equal(snode.title,'Code WAPT · ERROR');
assert.equal(F.stateNode('OK').children[0].textContent,'✓');
assert.equal(F.stateNode('INCONNU_XYZ').children[0].textContent,'?');
// Le meilleur de cinq passages : une machine chargée ralentit un passage, pas les cinq.
const elapsed=Math.min(...Array.from({length:5},()=>{
 const start=performance.now();
 for(let i=0;i<2000;i++)F.date('2026-12-30T17:24:00Z',{now:at(2026,12,30,21,24,0)});
 return performance.now()-start
}));
assert.ok(elapsed<100,`date trop lente : ${elapsed.toFixed(1)} ms pour 2 000`);
console.log(`Formats vérifiés · 2 000 dates en ${elapsed.toFixed(1)} ms, instant, états, nombres et passage d’heure.`);
