'use strict';
process.env.TZ='Europe/Paris';
// Node seul : libellés, conseils, regroupement par cause et texte de diagnostic. La cause est reconnue dans queries/causes.rs.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const root=path.resolve(__dirname,'../Rust');
global.window={};
require(root+'/interface/erreurs.js');
const {title,advice,sending,group,digest,keys}=window.wxErreurs;
const NOW=new Date(2026,11,30,18,24).getTime(),MIN=60000;

const views=new Set([...fs.readFileSync(root+'/interface/index.html','utf8').split('\nconst pages={')[1].split('\n};')[0].matchAll(/^ (\w+):\[/gm)].map(m=>m[1]).concat('tracking'));
const every=[...keys.map(k=>[k,advice(k)]),...['','x','HTTP 403','certificat expiré','wapt-get absent','UUID partagé','délai dépassé','non confirmée'].map(m=>[m,sending(m)])];
for(const [from,found] of every){
 assert.ok(found.length>=1&&found.length<=3,from);
 for(const {text,go} of found){
  assert.match(text,/^[A-ZÀ-ÖÉÈ].*\.$/,from+' · '+text);assert.doesNotMatch(text,/automatiquement|relancez|recommencez|réessayez/i);
  if(go)assert.ok(views.has(go.view)&&go.label.startsWith('Ouvrir '),from+' · '+JSON.stringify(go))
 }
}
assert.equal(new Set(keys.map(title)).size,keys.length);assert.ok(keys.length>=24);
for(const bad of ['constructor','',null,undefined,'inédit'])assert.deepEqual([title(bad),advice(bad)],[title('unknown'),advice('unknown')]);
// Un envoi incertain renvoie toujours à la relecture, même si le message parle aussi du serveur.
assert.equal(sending('Le serveur n’a pas confirmé la demande.')[0].go.view,'tracking');
assert.deepEqual(['HTTP 403 · Accès refusé','Certificat personnel expiré','wapt-get introuvable','UUID ambigu','HTTP 502','autre chose'].map(m=>sending(m)[0].go.view),['Compte','ClientWapt','ClientWapt','Postes','Serveur','Serveur']);

const r=(i,over={})=>Object.freeze({uuid:'U-'+i,host:'PC-'+i,package:'outil-a',version:'1.0',date:NOW-i*MIN,read:true,cause:{key:'busy',certain:true},line:'error 1618',status:'ERROR',audit:'OK',...over});
const rows=[r(1),r(1,{version:'1.1',date:null}),r(2,{uuid:'u-1',host:'PC-1'}),r(3,{cause:{key:'busy',certain:false},line:''}),r(4,{package:'OUTIL-A',cause:null}),r(5,{read:false,cause:{key:'busy',certain:true},line:''}),
 r(6,{package:'outil-b',cause:{key:'rights',certain:true}}),r(7,{package:'outil-b',cause:{key:'disk',certain:true}}),r(8,{package:''}),null];
const g=group(rows);
assert.deepEqual(g.map(x=>[x.package,x.cause,x.hosts,x.certain,x.versions.join()]),[
 ['outil-a','busy',2,false,'1.0,1.1'],['OUTIL-A','unknown',1,false,'1.0'],['outil-a','unread',1,true,'1.0'],['outil-b','rights',1,true,'1.0'],['outil-b','disk',1,true,'1.0']].sort((a,b)=>b[2]-a[2]||a[0].localeCompare(b[0],'fr')||title(a[1]).localeCompare(title(b[1]),'fr')));
assert.deepEqual([g[0].first,g[0].last,g[0].rows.length,g[0].sample],[NOW-3*MIN,NOW-MIN,4,{host:'PC-1',line:'error 1618'}]);assert.equal(g[0].rows[0],rows[0]);
assert.deepEqual([group([r(1,{date:null})])[0].first,group([r(1,{line:''})])[0].sample],[null,null]);
assert.equal(group([r(1,{uuid:''}),r(2,{uuid:''})])[0].hosts,2,'sans UUID, le nom distingue les lignes');
assert.deepEqual(group(null),[]);
const many=group(Array.from({length:10000},(_,i)=>r(i,{package:'p'+i%500})));
assert.equal(many.length,500);assert.ok(many.every(x=>x.hosts===20));

const host={name:'PC-1',uuid:'UUID-PRIVE',ip:'10.0.0.1',user:'c.martin'},lines=Array.from({length:12},(_,i)=>'ligne '+(i+1));
assert.equal(digest({host,row:r(1),lines}),['Poste : PC-1','Paquet : outil-a 1.0','État : ERROR · Audit : OK','Date : 30/12/2026 18:23','Cause probable : Autre installation en cours','Lignes reconnues :',...lines.slice(2).map(l=>'- '+l),'2 lignes plus anciennes omises.'].join('\n'));
const all=digest({host,row:r(1,{cause:{key:'busy',certain:false},version:'',date:null}),lines:lines.slice(0,11),options:{uuid:true,ip:true}});
assert.ok(all.includes('UUID : UUID-PRIVE\nAdresse : 10.0.0.1\nPaquet : outil-a (version inconnue)')&&all.includes('Date : –')&&all.includes('(à confirmer)')&&all.endsWith('1 ligne plus ancienne omise.'));
assert.ok(!digest({host,row:r(1),options:{uuid:'oui',ip:1}}).match(/PRIVE|10\.0|martin/));
assert.equal(digest({}),'Poste : –\nPaquet : – (version inconnue)\nÉtat : – · Audit : –\nDate : –\nCause probable : Cause non reconnue\nAucune ligne reconnue dans le journal.');
assert.ok(digest({row:r(1,{read:false})}).includes('Cause probable : Journal non lu\n'));
console.log('Erreurs OK · '+keys.length+' causes, conseils, regroupement, diagnostic et 10 000 lignes');
