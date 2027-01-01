'use strict';
process.env.TZ='Europe/Paris';
// Node seul : les règles de « Ce qui cloche », sur des fiches fictives.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const root=path.resolve(__dirname,'../Rust/interface');
global.window={};
require(root+'/seuils.js');require(root+'/constats.js');
// Chaque bouton mène à une page existante ou à un onglet de la fiche.
const views=new Set([...fs.readFileSync(root+'/index.html','utf8').split('\nconst pages={')[1].split('\n};')[0].matchAll(/^ (\w+):\[/gm)].map(m=>m[1]).concat('tracking','packages','updates'));
const targets=[...fs.readFileSync(root+'/constats.js','utf8').matchAll(/go\('[^']+','(\w+)'\)/g)].map(m=>m[1]);
assert.ok(targets.length>=7&&targets.every(v=>views.has(v)),targets.join());
const {list,order,system,updates}=window.wxConstats;
const NOW=new Date(2026,11,30,18,24).getTime(),MIN=60000,HOUR=60*MIN,DAY=24*HOUR,GIB=1024**3;
const freeze=v=>{if(v&&typeof v==='object'){Object.values(v).forEach(freeze);Object.freeze(v)}return v};
const host=freeze({name:'PC-01',fqdn:'pc-01.exemple.test',uuid:'u-1',status:'OK',audit:'OK',reachable:'Joignable',contact:NOW-HOUR,inventory:NOW-2*HOUR,version:'2.6.1.17765',os:'Windows 11 Professionnel',ou:'OU=Postes, OU=Lyon,DC=exemple,DC=test'});
const extended=freeze({measured:NOW-HOUR,boot:NOW-2*DAY,drives:[{name:'D:',size:9*GIB,free:0},{name:'C:',size:500*GIB,free:200*GIB}]});
const card=freeze({Name:'pc-01',Enabled:true,OS:'Windows 11 Pro',DN:'CN=PC-01,OU=Postes,OU=Lyon,DC=exemple,DC=test'});
const base=freeze({host,extended,card,updates:{pending:0,reboot:false},reference:'2.6.1.17765',now:NOW});
const run=(over={},all={})=>list({...base,...all,host:{...host,...over}});
const at=(r,key)=>r.checks.find(c=>c.key===key);
const keys=r=>r.findings.map(f=>f.key);

const healthy=list(base);
assert.deepEqual(healthy.checks.map(c=>c.key),['identity','status','contact','reachable','audit','inventory','agent','disk','boot','updates','directory']);
assert.deepEqual(healthy.checks.filter(c=>c.state!=='ok'),[]);assert.deepEqual(healthy.findings,[]);
assert.deepEqual(healthy.compare.map(c=>[c.key,c.same]),[['name',true],['unit',true],['system',true],['active',true],['changed',null]]);

// Seuils à la minute près.
for(const [age,state] of [[DAY,'ok'],[DAY+MIN,'info'],[30*DAY,'info'],[30*DAY+MIN,'warn'],[90*DAY,'warn'],[90*DAY+MIN,'bad'],[-9*MIN,'ok'],[-11*MIN,'warn']])
 assert.equal(at(run({contact:NOW-age,inventory:NOW-age}),'contact').state,state,age/HOUR+' h');
assert.equal(at(run({contact:NOW+HOUR}),'contact').value,'Date dans le futur');
assert.equal(at(run({contact:NOW-3*DAY}),'contact').value,'il y a 3 jours');
assert.equal(at(run({contact:NOW-25*HOUR}),'contact').value,'il y a 25 heures');
assert.equal(at(run({contact:NOW-MIN}),'contact').value,'il y a moins d’une heure');
for(const [boot,state] of [[30*DAY,'ok'],[30*DAY+MIN,'warn']])assert.equal(at(run({},{extended:{...extended,boot:NOW-boot}}),'boot').state,state);
// Une horloge en avance ne rend pas un démarrage récent. Dix minutes d’écart sont tolérées.
for(const [ahead,state,value] of [[9*MIN,'ok','Dernier démarrage il y a moins d’une heure'],[11*MIN,'warn','Date dans le futur'],[40*DAY,'warn','Date dans le futur']]){
 const c=at(run({},{extended:{...extended,boot:NOW+ahead}}),'boot');assert.deepEqual([c.state,c.value,c.go?.view],[state,value,state==='ok'?undefined:'Inventaire'])
}
const disk=(size,free)=>at(run({},{extended:{...extended,drives:[{name:'C:',size:size*GIB,free:free*GIB}]}}),'disk');
for(const [size,free,state] of [[200,20,'ok'],[100,10,'ok'],[50,9,'warn'],[200,19.9,'warn'],[100,9.9,'warn'],[1000,30,'warn'],[1000,29.9,'bad'],[60,1.9,'bad'],[60,2,'warn']])assert.equal(disk(size,free).state,state,size+'/'+free);
assert.equal(disk(200,19.9).value,'19,9 Gio libres sur 200 (10 %)');

// Inventaire en retard : seulement si le poste a parlé depuis. Ancien, il n’est jamais « vérifié ».
for(const [inventory,contact,state,value] of [
 [NOW-3*DAY,NOW-HOUR,'warn','Contact récent, inventaire vieux de 3 jours'],[NOW-3*DAY,NOW-3*DAY,'info','il y a 3 jours'],
 [NOW-80*DAY,NOW-25*HOUR,'warn','Contact plus récent, inventaire vieux de 80 jours'],[NOW-200*DAY,NOW-200*DAY,'warn','il y a 200 jours'],[NOW-30*DAY,NOW-30*DAY,'info','il y a 30 jours'],
 [NOW-DAY,NOW-MIN,'ok','il y a 24 heures'],[NOW-2*DAY,null,'info','il y a 2 jours'],[NOW-2*DAY,NOW+HOUR,'info','il y a 2 jours'],
 [NOW+9*MIN,NOW-HOUR,'ok','il y a moins d’une heure'],[NOW+DAY,NOW-HOUR,'warn','Date dans le futur'],[null,NOW-HOUR,'unknown','Date inconnue']
]){const c=at(run({inventory,contact}),'inventory');assert.deepEqual([c.state,c.value,!!c.go],[state,value,['warn','unknown'].includes(state)])}

for(const [code,state,view] of [['ERROR','bad','tracking'],['TO-UPGRADE','warn','tracking'],['to_upgrade','warn','tracking'],['WARNING','warn','tracking'],['RUNNING','info','tracking'],['OK','ok',undefined],['','unknown','tracking'],['BIZARRE','unknown','tracking']]){
 const c=at(run({status:code}),'status');assert.equal(c.state,state,code);assert.equal(c.go?.view,view)
}
assert.match(at(run({status:'BIZARRE'}),'status').value,/BIZARRE/);
for(const [code,state] of [['ERROR','bad'],['WARNING','warn'],['OK','ok'],['','unknown'],['ETRANGE','unknown']])assert.equal(at(run({audit:code}),'audit').state,state);
for(const [v,state] of [[true,'ok'],['Joignable','ok'],[false,'info'],['Hors ligne','info'],['','unknown'],[null,'unknown']])assert.equal(at(run({reachable:v}),'reachable').state,state);

for(const [a,b,n] of [['2.6.1.9','2.6.1.17765',-1],['2.7.0.1','2.6.9.9',1],['2.6','2.6.0.0',0],['2.6.1','2.6.1.1',-1],['2.x','2.6',null],['','2.6',null],['2.6',undefined,null]])assert.equal(order(a,b),n,a+' / '+b);
assert.equal(at(run({version:'2.5.4.1'}),'agent').value,'2.5.4.1, la version la plus répandue est 2.6.1.17765');
assert.deepEqual(keys(run({version:'2.5.4.1'},{reference:''})),[],'sans référence, aucun agent n’est déclaré en retard');
assert.deepEqual(keys(run({version:''})),['agent']);
// Une version illisible se signale quand le parc en a une pour comparer.
assert.deepEqual(keys(run({version:'2.x'})),['agent']);assert.deepEqual(keys(run({version:'2.x'},{reference:''})),[]);
assert.deepEqual(keys(run({version:'9.0.0.1'})),[]);

assert.equal(at(run({uuid:''}),'identity').value,'UUID à vérifier');
assert.equal(at(run({uuidIssue:true}),'identity').state,'bad');
assert.equal(at(run({},{updates:{pending:3,reboot:true}}),'boot').value,'Attendu par Windows Update');
assert.equal(at(run({},{updates:{pending:1}}),'updates').value,'1 correctif en attente');
assert.equal(at(run({},{updates:{pending:1}}),'updates').state,'warn');
assert.deepEqual([at(run({},{updates:{pending:1}}),'updates').go.view,at(run(),'updates').go],['updates',null]);
// Non lu reste écrit, sans devenir une anomalie du poste.
const unread=run({},{updates:null,extended:null,card:null});
assert.deepEqual(['updates','disk','boot','directory'].map(k=>[at(unread,k).state,at(unread,k).value,!!at(unread,k).go]),[['unknown','Non lus',true],['unknown','Inventaire non lu',true],['unknown','Inventaire non lu',true],['unknown','Non lu',true]]);
assert.deepEqual(unread.findings,[]);
// Trois états de correctif avant un redémarrage. Un code inconnu ne vaut ni installé ni en attente.
const counted=updates(freeze([{status:'Installée'},{status:'OK'},{status:'Non installée'},{status:'PENDING'},{status:''},{status:'BIZARRE'},{status:'ERROR'},{status:'DISCARDED'},{}]));
assert.deepEqual(counted,{total:9,pending:2,installed:2,unknown:3,error:1,discarded:1,reboot:null});
// Une liste vide ne dit pas « rien en attente » : WAPT n’a rien communiqué.
const none=at(run({},{updates:{...updates([]),at:NOW-HOUR}}),'updates');
assert.deepEqual([none.state,none.value,none.at,none.go.view],['unknown','Aucun correctif communiqué par WAPT',NOW-HOUR,'updates']);
for(const [u,state,value] of [[{pending:0,unknown:1},'unknown','1 état inconnu'],[{pending:0,unknown:0,error:2},'warn','2 en erreur'],[{pending:3,unknown:2,error:1},'warn','3 correctifs en attente, 1 en erreur, 2 états inconnus']])
 assert.deepEqual([at(run({},{updates:u}),'updates').state,at(run({},{updates:u}),'updates').value],[state,value]);
// Les paquets en erreur sont nommés quand la liste a été lue, même si le relevé du parc dit encore OK.
assert.equal(at(run({status:'ERROR'}),'status').value,'Erreur');
assert.equal(at(run({},{failing:['demo-lecteur']}),'status').value,'Erreur sur demo-lecteur');
assert.equal(at(run({status:'ERROR'},{failing:['a','b','c','d','e']}),'status').value,'Erreur sur a, b, c et 2 autres');
assert.deepEqual([at(run({},{failing:[]}),'status').state,at(run({},{failing:['x']}),'status').state],['ok','bad']);

// Annuaire : un compte désactivé n’est grave que si le poste vit encore.
const off={card:{...card,Enabled:false}};
assert.equal(at(run({},off),'directory').state,'bad');
assert.equal(at(run({reachable:'Hors ligne',contact:NOW-6*DAY},off),'directory').state,'bad');
assert.equal(at(run({reachable:'Hors ligne',contact:NOW-8*DAY},off),'directory').state,'info');
assert.equal(at(run({reachable:'',contact:NOW-7*DAY},off),'directory').state,'info');
assert.deepEqual(keys(run({},{card:{Name:'PC-01'}})),[],'un compte non lu n’est pas un constat');
assert.equal(at(run({},{card:{Name:'PC-01'}}),'directory').state,'unknown');
assert.deepEqual(list({...base,card:null}).compare,[]);
const cmp=(h,c)=>run(h,{card:{...card,...c}}).compare.slice(0,3).map(x=>x.same);
assert.deepEqual(cmp({name:'PC-02'},{}),[false,true,true]);
assert.deepEqual(cmp({name:''},{Name:'PC-01$'}),[true,true,true]);
assert.deepEqual(cmp({ou:''},{OS:''}),[true,null,null]);
assert.deepEqual(cmp({ou:'OU=Siège\\, Lyon,DC=exemple,DC=test'},{DN:'CN=PC\\, 01,OU=Siège\\, Lyon, DC=exemple,DC=test'}),[true,true,true]);
assert.deepEqual(cmp({ou:'OU=Siège,OU=Lyon,DC=exemple,DC=test'},{DN:'CN=PC-01,OU=Siège\\, OU=Lyon,DC=exemple,DC=test'}),[true,false,true]);
assert.deepEqual(cmp({ou:'OU=Siège'},{DN:'CN=PC-01,OU=Lyon,DC=exemple,DC=test'}),[true,null,true],'un chemin sans domaine ne se compare pas');
assert.equal(run({},{card:{...card,DN:'CN=PC-01,OU=Lyon,DC=exemple,DC=test'}}).compare[1].ad,'OU=Lyon,DC=exemple,DC=test','seule l’unité du compte s’affiche');
assert.deepEqual(cmp({os:'Microsoft Windows 10 Entreprise'},{OS:'Windows 10 Enterprise'}),[true,true,true]);
assert.deepEqual(cmp({os:'Windows 10 Pro'},{}),[true,true,false]);

// Activation : seul un compte désactivé sur un poste vivant contredit WAPT. Les dates restent une information.
const active=(h,c)=>{const r=run(h,{card:{...card,...c}}).compare.find(x=>x.key==='active');return [r.wapt,r.ad,r.same]};
assert.deepEqual(active({contact:NOW-HOUR},{Enabled:false}),['Contact il y a 1 heure','Désactivé',false]);
assert.deepEqual(active({contact:NOW-7*DAY},{Enabled:false}),['Contact il y a 7 jours','Désactivé',null]);
assert.deepEqual(active({contact:NOW-31*DAY},{})[2],null);assert.deepEqual(active({contact:null},{}),['–','Actif',null]);assert.deepEqual(active({},{Enabled:undefined}).slice(1),['–',null]);
const dated=run({},{card:{...card,Changed:'2026-12-01T08:00:00Z'}}).compare.at(-1);
assert.deepEqual([dated.key,dated.type,dated.same,dated.wapt,dated.ad],['changed','date',null,host.inventory,'2026-12-01T08:00:00Z']);

// Rien de lu : on dit ce qui manque, sans inventer une anomalie ni rassurer.
const bare=list({host:{name:'PC-09'},now:NOW});
assert.deepEqual(keys(bare),['identity','status','contact','inventory','agent']);
assert.equal(at(bare,'disk').value,'Inventaire non lu');
assert.doesNotThrow(()=>list({host:null}));
// Ordre : graves, à surveiller, inconnus, et l’ordre des règles à gravité égale.
const worst=run({status:'ERROR',contact:NOW-100*DAY,inventory:null,audit:'WARNING',version:'2.1.0',reachable:'Hors ligne'},{...off,extended:{...extended,drives:[{name:'C:',size:100*GIB,free:GIB}]}});
assert.deepEqual(keys(worst),['status','contact','disk','audit','agent','inventory']);
assert.ok(worst.findings.every(f=>f.value&&f.source&&f.go!==undefined));
assert.equal(system([{name:'E:',system:true},{name:'C:'}]).name,'E:');assert.equal(system([{name:'c'}]).name,'c');assert.equal(system([{name:'D:'}]),null);assert.equal(system(null),null);
// Les seuils du parc décident ici aussi, et une source nommée remplace la version la plus répandue.
{
 const values={contact:10,inventory:60,diskPercent:2,diskGib:1,agentParts:3},kept=window.wxSeuils;
 window.wxSeuils={...values,parts:r=>kept.parts(r,values.agentParts),low:(free,size)=>kept.low(free,size,values)};
 const c=run({contact:NOW-20*DAY,inventory:NOW-45*DAY,version:'2.6.1.17000'},{extended:{...extended,drives:[{name:'C:',size:100*GIB,free:5*GIB}]}});
 assert.deepEqual(['contact','disk','agent'].map(k=>at(c,k).state),['warn','ok','ok']);
 assert.equal(at(run({contact:NOW-31*DAY,inventory:NOW-31*DAY}),'contact').state,'bad','trois fois le seuil');assert.equal(at(run({contact:NOW-31*DAY,inventory:NOW-31*DAY}),'inventory').state,'info');
 assert.equal(at(run({version:'2.6.0.9'},{reference:'2.6.1',from:'Version du serveur WAPT'}),'agent').value,'2.6.0.9, en retard sur 2.6.1. Version du serveur WAPT');
 window.wxSeuils=kept
}
console.log('Constats OK · seuils, états, annuaire, valeurs absentes et ordre');
