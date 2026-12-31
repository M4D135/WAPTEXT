'use strict';
// Node seul : un filtre du Tableau de bord s’écrit comme une recherche de Postes, ou pas du tout.
// Chaque texte est relu par le moteur de recherche commun et confronté au même tri fait à la main.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const dir=['../Rust/interface','../../v333/interface'].map(p=>path.resolve(__dirname,p)).find(p=>fs.existsSync(path.join(p,'criteres.js')));
assert.ok(dir,'Le module criteres.js est absent de la distribution.');
global.window={};
require(path.join(dir,'recherche.js'));require(path.join(dir,'criteres.js'));
const {create,fold}=window.wxRecherche,{versRecherche,ouvrir}=window.wxCriteres;
const NOW=new Date(2026,11,30,18,24).getTime(),DAY=86400000;
const etats=new Map([['erreur','error'],['a mettre a jour','to-upgrade'],['ok','ok']]);
const champs=[
 {key:'site',name:'site',type:'exact',value:r=>fold(r.site)},{key:'status',name:'statut',state:v=>etats.get(v)||'',value:r=>fold(r.status)},
 {key:'version',name:'agent',type:'exact',value:r=>fold(r.version)},{key:'reach',name:'connexion',type:'exact',value:r=>fold(r.reach)},
 {key:'contact',name:'contact',type:'date',value:r=>r.contact},{key:'os',name:'os',type:'exact',value:r=>fold(r.os)},
 {key:'audit',name:'audit',value:r=>fold(r.audit)},{key:'ou',name:'ou',type:'exact',value:r=>fold(r.ou)},
 {key:'model',name:'modele',type:'exact',value:r=>fold(r.model)},{key:'issue',name:'ecart',type:'exact',value:r=>fold(r.issue)}
];
const moteur=create({fields:champs,words:r=>fold([r.name,r.site,r.os,r.model].join(' ')),names:r=>[fold(r.name),''],now:()=>NOW});
const parc=Array.from({length:240},(_,i)=>({name:'PC-'+String(i).padStart(3,'0'),site:['Nord','Sud|Est','Saint-Rémi les Bois',''][i%4],
 status:['error','to-upgrade','ok','ok',''][i%5],version:['2.7.1','2.6.0-rc:1',''][i%3],reach:['Joignable','Hors ligne',''][i%3],
 contact:i%11===0?null:NOW-[.3,3,20,31,60,200][i%6]*DAY,os:i%2?'Windows 11 Pro':'Windows 10',audit:['OK','ERROR',''][i%3],
 ou:'OU=Atelier,DC=exemple,DC=test',model:['-Compact','[Tour]','Portable'][i%3],issue:i%7?'':'Nom et OU différents'}));
const garde=texte=>{const {conditions,error}=moteur.read(texte);assert.equal(error,'',texte);return parc.filter(moteur.matcher(conditions))};
const age=r=>r.contact===null?NaN:(NOW-r.contact)/DAY;

// Le texte est celui que le technicien lira. Il se tape aussi à la main.
for(const [filtre,texte] of [
 [{},''],[{scope:'all',days:30},''],[{scope:'error'},'statut:erreur'],[{scope:'upgrade'},'statut:"à mettre à jour"'],
 [{scope:'online'},'connexion:joignable'],[{scope:'offline'},'connexion:"hors ligne"'],[{scope:'stale',days:45},'contact:>45j'],
 [{scope:'undated'},'contact:[absent]'],[{site:'Nord'},'site:Nord'],[{site:'—'},'site:[absent]'],[{site:'Saint-Rémi les Bois'},'site:"Saint-Rémi les Bois"'],
 [{version:'2.6.0-rc:1'},'agent:"2.6.0-rc:1"'],[{status:'ERROR'},'statut:erreur'],[{status:'TO-UPGRADE'},'statut:"à mettre à jour"'],
 [{query:'pc-01 -bois 10:20'},'pc-01 "-bois" "10:20"'],[{model:'[Tour]'},'modele:"[Tour]"'],[{siteIssue:'Sans écart signalé'},'ecart:[absent]'],
 [{scope:'error',site:'Nord',query:'portable'},'statut:erreur site:Nord portable']
])assert.equal(versRecherche(filtre),texte);

// Chaque écriture garde exactement les postes du calcul.
for(const [nom,filtre,test] of [
 ['erreur',{scope:'error'},r=>r.status==='error'],['mise à jour',{scope:'upgrade'},r=>r.status==='to-upgrade'],
 ['joignables',{scope:'online'},r=>r.reach==='Joignable'],['hors ligne',{scope:'offline'},r=>r.reach==='Hors ligne'],
 ['connexion inconnue',{reach:'Non renseignée'},r=>!r.reach],['contact ancien',{scope:'stale',days:30},r=>age(r)>30],
 ['sans date',{scope:'undated'},r=>r.contact===null],['site avec barre',{site:'Sud|Est'},r=>r.site==='Sud|Est'],
 ['site accentué',{site:'Saint-Rémi les Bois'},r=>r.site==='Saint-Rémi les Bois'],['sans site',{scope:'unassigned'},r=>!r.site],
 ['agent',{version:'2.6.0-rc:1'},r=>r.version==='2.6.0-rc:1'],['sans agent',{scope:'untagged'},r=>!r.version],
 ['modèle au tiret',{model:'-Compact'},r=>r.model==='-Compact'],['modèle entre crochets',{model:'[Tour]'},r=>r.model==='[Tour]'],
 ['unité',{ou:'OU=Atelier,DC=exemple,DC=test'},()=>true],['écart',{siteIssue:'Nom et OU différents'},r=>!!r.issue],
 ['âge 24 h',{age:'24 h'},r=>age(r)<=1],['âge 1 à 7 j',{age:'1 à 7 j'},r=>age(r)>1&&age(r)<=7],['âge 8 à 30 j',{age:'8 à 30 j'},r=>age(r)>7&&age(r)<=30],
 ['âge 31 à 90 j',{age:'31 à 90 j'},r=>age(r)>30&&age(r)<=90],['âge > 90 j',{age:'> 90 j'},r=>age(r)>90],
 ['cumul',[{scope:'error',site:'Nord'},{scope:'online'}],r=>r.status==='error'&&r.site==='Nord'&&r.reach==='Joignable']
]){
 const attendu=parc.filter(test);assert.ok(attendu.length||nom==='cumul',nom+' ne teste rien');
 assert.deepEqual(garde(versRecherche(filtre)).map(r=>r.name),attendu.map(r=>r.name),nom)
}
// Rien d’approchant : ce qui ne s’écrit pas rend null, et un seul null annule l’ensemble.
for(const filtre of [{scope:'anomaly'},{scope:'autre'},{age:'Date future'},{reach:'Peut-être'},{site:'Site "A"'},{query:'écran 24"'}])
 assert.equal(versRecherche(filtre),null,JSON.stringify(filtre));
assert.equal(versRecherche({scope:'error'},{scope:'anomaly'}),null);

// À l’ouverture, le nombre affiché par Postes tranche entre la recherche et la liste exacte.
const journal=[],compte={dataset:{count:'2'}};let ouverture=true;
global.document={getElementById:id=>id==='machineCount'?compte:null};
window.wxPostes={open:t=>{journal.push('recherche '+t);return ouverture},focus:(h,l)=>{journal.push('liste '+l+' '+h.length);return true}};
window.wxNotice=t=>journal.push(t);
const joue=(...a)=>{journal.length=0;const r=ouvrir(...a);return [r,...journal]};
assert.deepEqual(joue({scope:'error'},[1,2],'Erreurs'),[true,'recherche statut:erreur']);
assert.deepEqual(joue({scope:'error'},[1,2,3],'Erreurs'),[true,'recherche statut:erreur','liste Erreurs 3'],'un compte différent ouvre la liste exacte');
assert.deepEqual(joue({scope:'anomaly'},[1,2],'Anomalies'),[true,'liste Anomalies 2']);
assert.deepEqual(joue(null,[1,2],'Groupe'),[true,'liste Groupe 2']);
ouverture='denied';assert.deepEqual(joue({scope:'error'},[1],'Erreurs'),['denied','recherche statut:erreur'],'un refus expliqué n’ouvre rien d’autre');
ouverture=false;assert.match(joue({scope:'error'},[1],'Erreurs').at(-1),/Le relevé a changé/);
console.log('criteres ok · '+parc.length+' postes fictifs');
