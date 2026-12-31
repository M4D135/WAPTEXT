'use strict';
process.env.TZ='Europe/Paris';
// Node seul : les règles de « Ce qui cloche », sur des fiches fictives.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const root=path.resolve(__dirname,'../Rust/interface');
global.window={};
require(root+'/constats.js');
// Chaque bouton mène à une page existante, ou à la fenêtre « File et journaux WAPT ».
const views=new Set([...fs.readFileSync(root+'/index.html','utf8').split('\nconst pages={')[1].split('\n};')[0].matchAll(/^ (\w+):\[/gm)].map(m=>m[1]).concat('tracking'));
const targets=[...fs.readFileSync(root+'/constats.js','utf8').matchAll(/go\('[^']+','(\w+)'\)/g)].map(m=>m[1]);
assert.ok(targets.length>=7&&targets.every(v=>views.has(v)),targets.join());
const {list,order,system}=window.wxConstats;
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
assert.deepEqual(healthy.compare.map(c=>[c.key,c.same]),[['name',true],['unit',true],['system',true]]);

// Seuils à la minute près.
for(const [age,state] of [[DAY,'ok'],[DAY+MIN,'info'],[30*DAY,'info'],[30*DAY+MIN,'warn'],[90*DAY,'warn'],[90*DAY+MIN,'bad'],[-9*MIN,'ok'],[-11*MIN,'warn']])
 assert.equal(at(run({contact:NOW-age,inventory:NOW-age}),'contact').state,state,age/HOUR+' h');
assert.equal(at(run({contact:NOW+HOUR}),'contact').value,'Date dans le futur');
assert.equal(at(run({contact:NOW-3*DAY}),'contact').value,'il y a 3 jours');
assert.equal(at(run({contact:NOW-25*HOUR}),'contact').value,'il y a 25 heures');
assert.equal(at(run({contact:NOW-MIN}),'contact').value,'il y a moins d’une heure');
for(const [boot,state] of [[30*DAY,'ok'],[30*DAY+MIN,'warn']])assert.equal(at(run({},{extended:{...extended,boot:NOW-boot}}),'boot').state,state);
const disk=(size,free)=>at(run({},{extended:{...extended,drives:[{name:'C:',size:size*GIB,free:free*GIB}]}}),'disk');
for(const [size,free,state] of [[200,20,'ok'],[100,10,'ok'],[50,9,'warn'],[200,19.9,'warn'],[100,9.9,'warn'],[1000,30,'warn'],[1000,29.9,'bad'],[60,1.9,'bad'],[60,2,'warn']])assert.equal(disk(size,free).state,state,size+'/'+free);
assert.equal(disk(200,19.9).value,'19,9 Gio libres sur 200 (10 %)');

// Inventaire en retard : seulement si le poste a parlé depuis.
assert.equal(at(run({inventory:NOW-3*DAY}),'inventory').value,'Contact récent, inventaire vieux de 3 jours');
assert.equal(at(run({inventory:NOW-3*DAY,contact:NOW-3*DAY}),'inventory').state,'ok');
assert.equal(at(run({inventory:null}),'inventory').state,'unknown');

for(const [code,state,view] of [['ERROR','bad','tracking'],['TO-UPGRADE','warn','tracking'],['to_upgrade','warn','tracking'],['WARNING','warn','tracking'],['RUNNING','info','tracking'],['OK','ok',undefined],['','unknown','tracking'],['BIZARRE','unknown','tracking']]){
 const c=at(run({status:code}),'status');assert.equal(c.state,state,code);assert.equal(c.go?.view,view)
}
assert.match(at(run({status:'BIZARRE'}),'status').value,/BIZARRE/);
for(const [code,state] of [['ERROR','bad'],['WARNING','warn'],['OK','ok'],['','unknown'],['ETRANGE','unknown']])assert.equal(at(run({audit:code}),'audit').state,state);
for(const [v,state] of [[true,'ok'],['Joignable','ok'],[false,'info'],['Hors ligne','info'],['','unknown'],[null,'unknown']])assert.equal(at(run({reachable:v}),'reachable').state,state);

for(const [a,b,n] of [['2.6.1.9','2.6.1.17765',-1],['2.7.0.1','2.6.9.9',1],['2.6','2.6.0.0',0],['2.6.1','2.6.1.1',-1],['2.x','2.6',null],['','2.6',null],['2.6',undefined,null]])assert.equal(order(a,b),n,a+' / '+b);
assert.equal(at(run({version:'2.5.4.1'}),'agent').value,'2.5.4.1, la référence est 2.6.1.17765');
assert.deepEqual(keys(run({version:'2.5.4.1'},{reference:''})),[],'sans référence, aucun agent n’est déclaré en retard');
assert.deepEqual(keys(run({version:''})),['agent']);
assert.deepEqual(keys(run({version:'9.0.0.1'})),[]);

assert.equal(at(run({uuid:''}),'identity').value,'UUID à vérifier');
assert.equal(at(run({uuidIssue:true}),'identity').state,'bad');
assert.equal(at(run({},{updates:{pending:3,reboot:true}}),'boot').value,'Attendu par Windows Update');
assert.equal(at(run({},{updates:{pending:1}}),'updates').value,'1 correctif en attente');
assert.equal(at(run({},{updates:{pending:1}}),'updates').state,'warn');
assert.deepEqual([at(run({},{updates:{pending:1}}),'updates').go.view,at(run(),'updates').go],['Inventaire',null]);
assert.equal(at(run({},{updates:null}),'updates'),undefined);

// Annuaire : un compte désactivé n’est grave que si le poste vit encore.
const off={card:{...card,Enabled:false}};
assert.equal(at(run({},off),'directory').state,'bad');
assert.equal(at(run({reachable:'Hors ligne',contact:NOW-6*DAY},off),'directory').state,'bad');
assert.equal(at(run({reachable:'Hors ligne',contact:NOW-8*DAY},off),'directory').state,'info');
assert.equal(at(run({reachable:'',contact:NOW-7*DAY},off),'directory').state,'info');
assert.deepEqual(keys(run({},{card:{Name:'PC-01'}})),[],'un compte non lu n’est pas un constat');
assert.equal(at(run({},{card:{Name:'PC-01'}}),'directory').state,'unknown');
const no=list({...base,card:null});assert.equal(at(no,'directory'),undefined);assert.deepEqual(no.compare,[]);
const cmp=(h,c)=>run(h,{card:{...card,...c}}).compare.map(x=>x.same);
assert.deepEqual(cmp({name:'PC-02'},{}),[false,true,true]);
assert.deepEqual(cmp({name:''},{Name:'PC-01$'}),[true,true,true]);
assert.deepEqual(cmp({ou:''},{OS:''}),[true,null,null]);
assert.deepEqual(cmp({ou:'OU=Siège\\, Lyon,DC=exemple,DC=test'},{DN:'CN=PC\\, 01,OU=Siège\\, Lyon, DC=exemple,DC=test'}),[true,true,true]);
assert.deepEqual(cmp({ou:'OU=Siège,OU=Lyon,DC=exemple,DC=test'},{DN:'CN=PC-01,OU=Siège\\, OU=Lyon,DC=exemple,DC=test'}),[true,false,true]);
assert.deepEqual(cmp({os:'Microsoft Windows 10 Entreprise'},{OS:'Windows 10 Enterprise'}),[true,true,true]);
assert.deepEqual(cmp({os:'Windows 10 Pro'},{}),[true,true,false]);

// Rien de lu : on dit ce qui manque, sans inventer une anomalie ni rassurer.
const bare=list({host:{name:'PC-09'},now:NOW});
assert.deepEqual(keys(bare),['identity','status','contact','inventory','agent']);
assert.equal(at(bare,'disk').value,'Relevé étendu non demandé');
assert.doesNotThrow(()=>list({host:null}));
// Ordre : graves, à surveiller, inconnus, et l’ordre des règles à gravité égale.
const worst=run({status:'ERROR',contact:NOW-100*DAY,inventory:null,audit:'WARNING',version:'2.1.0',reachable:'Hors ligne'},{...off,extended:{...extended,drives:[{name:'C:',size:100*GIB,free:GIB}]}});
assert.deepEqual(keys(worst),['status','contact','disk','audit','agent','inventory']);
assert.ok(worst.findings.every(f=>f.value&&f.source&&f.go!==undefined));
assert.equal(system([{name:'E:',system:true},{name:'C:'}]).name,'E:');assert.equal(system([{name:'c'}]).name,'c');assert.equal(system([{name:'D:'}]),null);assert.equal(system(null),null);
console.log('Constats OK · seuils, états, annuaire, valeurs absentes et ordre');
