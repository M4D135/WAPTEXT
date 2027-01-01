'use strict';
process.env.TZ='Europe/Paris';
// Node seul : motifs, nettoyage, pilote, contrôles réunis et découpage identique à celui du cœur natif.
const path=require('node:path'),assert=require('node:assert/strict');
global.window={};
for(const m of ['seuils','analyses','eligibilite'])require(path.resolve(__dirname,'../Rust/interface/'+m+'.js'));
const {reasons,summary,without,pilot,bySite,checks,verdict,waves}=window.wxEligibilite;
const NOW=new Date(2026,11,30,18,24).getTime(),MIN=60000,DAY=86400000,GIB=1024**3;
const row=(i,over={})=>Object.freeze({name:'PC-'+i,uuid:'U-'+i,site:'LYON',siteName:'Lyon',status:'OK',audit:'OK',reachable:'Joignable',contact:NOW-i*MIN,inventory:NOW-DAY,version:'2.6.1.17765',...over});
const main=m=>[...m.values()].map(v=>v.main.key),keys=v=>v.all.map(x=>x.key);

// Motif principal, motifs secondaires et ordre de gravité.
const rows=[row(1),row(2,{status:'ERROR'}),row(3,{audit:'erreur'}),row(4,{inventory:null}),row(5,{inventory:NOW-30*DAY-1}),row(6,{status:'ERROR',audit:'ERROR',inventory:null}),row(7),row(8),row(9,{inventory:NOW-30*DAY}),row(10,{status:'TO-UPGRADE',audit:'WARNING'})];
const codes=['ready','ready','ready','ready','ready','offline','unknown','bizarre','ready','ready'];
const map=reasons(rows,{eligibility:codes,aside:new Map([['u-2','  Direction  ']]),now:NOW});
assert.deepEqual(main(map),['ok','aside','audit','inventory','inventory','offline','unknown','unknown','ok','ok']);
assert.deepEqual(keys(map.get(rows[1])),['aside','status']);assert.equal(map.get(rows[1]).note,'Direction');assert.equal(map.get(rows[0]).note,'');
assert.deepEqual(keys(map.get(rows[5])),['offline','status','audit','inventory']);
const both=[row(1),row(2)],bothMap=reasons(both,{eligibility:['ambiguous','invalid'],aside:new Map([['u-1','x'],['u-2','y']]),now:NOW});
assert.deepEqual(both.map(r=>keys(bothMap.get(r))),[['shared','aside'],['invalid','aside']]);
assert.deepEqual(main(reasons([row(1)],{now:NOW})),['unknown'],'sans verdict natif, rien n’est prêt');
assert.deepEqual(main(reasons([row(1)],{eligibility:['constructor'],now:NOW})),['unknown']);
assert.deepEqual(main(reasons([row(1,{inventory:NOW-8*DAY})],{eligibility:['ready'],now:NOW,staleDays:7})),['inventory']);
assert.equal(reasons(null).size,0);
assert.deepEqual(summary(map),[
 {key:'aside',title:'Mis de côté pour la session',blocks:true,count:1},{key:'offline',title:'Hors ligne',blocks:true,count:1},{key:'unknown',title:'Joignabilité inconnue',blocks:true,count:2},
 {key:'audit',title:'Audit en erreur',blocks:false,count:1},{key:'inventory',title:'Inventaire absent ou ancien',blocks:false,count:2},{key:'ok',title:'Sans anomalie',blocks:false,count:3}]);
assert.deepEqual(summary(null),[]);
// Rien ne part sans demande explicite, les lignes rendues sont celles d’origine.
assert.deepEqual(without(rows,map,[]),{kept:rows,removed:[]});
const w=without(rows,map,['offline','inventory']);
assert.deepEqual(w.removed.map(r=>r.name),['PC-4','PC-5','PC-6']);assert.equal(w.kept.length,7);assert.ok(w.kept.every(r=>rows.includes(r)));
assert.deepEqual(without(rows,map,['status','audit']).removed.map(r=>r.name),['PC-2','PC-3','PC-6'],'un motif secondaire compte aussi');
// Pilote : contact le plus récent, puis nom naturel ; un site sans candidat se nomme.
const pr=[row(10,{contact:NOW-5}),row(9,{contact:NOW-5}),row(3,{contact:null}),row(4,{site:'paris',siteName:''}),row(5,{site:'PARIS',siteName:'Paris',contact:NOW}),row(6,{site:'',siteName:''}),row(7,{site:'NICE',siteName:'Nice'}),row(8,{status:'ERROR',contact:NOW+9})];
const pm=reasons(pr,{eligibility:pr.map(r=>r.site==='NICE'?'offline':'ready'),now:NOW});
assert.deepEqual([pilot(pr,pm).rows.map(r=>r.name),pilot(pr,pm).missing],[['PC-9','PC-5','PC-6'],['Nice']]);
assert.deepEqual(pilot(pr,pm,{perSite:2}).rows.map(r=>r.name),['PC-9','PC-10','PC-5','PC-4','PC-6']);
assert.deepEqual(pilot(pr,pm,{perSite:0}).rows.length,3);
assert.deepEqual(pilot([row(1)],reasons([row(1)],{now:NOW})),{rows:[],missing:['Lyon']});
const sites=bySite(rows.slice(0,8),map);
assert.deepEqual(sites.map(({rows:r,...s})=>({...s,n:r.length})),[{site:'Lyon',total:8,reachable:8,errors:3,identity:0,eligible:4,n:8}]);
assert.deepEqual(bySite(pr,pm).map(s=>[s.site,s.total]),[['Lyon',4],['Paris',2],['Nice',1],['Non renseigné',1]]);

// Contrôles réunis : trois réponses, et une lecture partielle ne vaut jamais un contrôle réussi.
const hosts=[row(1),row(2)],ready=reasons(hosts,{eligibility:['ready','ready'],now:NOW});
const wide=(free,pending=[],size=500*GIB)=>({drives:[{name:'D:',size:9,free:1},{name:'C:',size,free}],pending}),store=(...list)=>new Map(list.map((w,i)=>['u-'+(i+1),w]));
const good={name:'a',level:'ready',notes:[],adds:[],variants:[{version:'1.2-3'}]};
const full={rows:hosts,map:ready,packages:[good],extended:store(wide(90*GIB),wide(90*GIB)),client:{available:true,version:'2.6.1'},certificate:{valid:true},hidden:0,ago:ms=>'t'+(NOW-ms)};
const at=(over,key)=>checks({...full,...over}).find(c=>c.key===key),state=(over,key)=>at(over,key).state;
assert.deepEqual(checks(full).map(c=>c.key),['repo','depends','identity','contact','disk','reboot','client','certificate']);
assert.ok(checks(full).every(c=>c.state==='ok'),JSON.stringify(checks(full)));assert.equal(verdict(checks(full)),'ok');
assert.equal(at({},'repo').value,'a 1.2-3');assert.equal(at({},'contact').detail,'Le plus ancien : t'+2*MIN);
assert.deepEqual(checks({packages:null}).map(c=>c.state),Array(8).fill('unknown'));
assert.deepEqual(checks({...full,packages:undefined}).map(c=>c.key).slice(0,2),['identity','contact'],'sans installation, le dépôt ne compte pas');
const lack=[{...good,name:'b',level:'blocked',variants:[],notes:['Absent du dépôt.']},{...good,level:'check',notes:['Dépendance absente : c.'],adds:[{name:'d',version:'4-1'}]}];
assert.deepEqual([at({packages:lack},'repo').state,at({packages:lack},'repo').value,at({packages:lack},'depends').state,at({packages:lack},'depends').detail],['warn','Absent : b','warn','b : Absent du dépôt. a : Dépendance absente : c. L’agent ajoutera d 4-1.']);
assert.equal(at({packages:null,repoIssue:'Délai dépassé.'},'depends').detail,'Délai dépassé.');
assert.equal(state({hidden:2},'identity'),'warn');
assert.deepEqual([state({stale:true},'contact'),at({stale:true},'contact').value],['warn','Relevé périmé, à relire avant l’envoi'],'un relevé périmé ne prouve plus qu’un poste répond');
const mixed=reasons(hosts,{eligibility:['ambiguous','offline'],now:NOW});
assert.deepEqual([state({map:mixed},'identity'),at({map:mixed},'identity').rows,state({map:mixed},'contact'),at({map:mixed},'contact').rows],['warn',[hosts[0]],'warn',[hosts[1]]]);
const low=at({extended:store(wide(9*GIB))},'disk');
assert.deepEqual([low.state,low.value,low.detail,low.rows],['warn','1 poste sous 10 % ou 10 Gio libres','1 poste non lu',[hosts[0]]]);
assert.deepEqual([state({extended:store(wide(90*GIB))},'disk'),at({extended:store(wide(90*GIB))},'disk').value,at({extended:null},'disk').value],['unknown','1 poste lu sur 2','Non lu']);
assert.deepEqual([state({extended:store(wide(90*GIB,['Windows Update']),wide(90*GIB))},'reboot'),state({extended:store(wide(90*GIB,null),wide(90*GIB))},'reboot')],['warn','unknown']);
assert.deepEqual([at({client:{available:false,reason:'wapt-get absent.'}},'client').state,at({client:{available:false,reason:'wapt-get absent.'}},'client').detail,state({client:null},'client')],['warn','wapt-get absent.','unknown']);
assert.deepEqual([state({certificate:{valid:false,reason:'Expiré.'}},'certificate'),state({certificate:null},'certificate')],['warn','unknown']);
assert.deepEqual([verdict([]),verdict([{state:'ok'},{state:'unknown'}]),verdict([{state:'unknown'},{state:'warn'}])],['unknown','unknown','warn']);

// Découpage : les mêmes cas sont rejoués par waves.rs.
for(const c of require('./decoupage.json')){
 const list=c.hosts.map((h,i)=>row(i,{site:h.site})),out=waves(list,{codes:c.hosts.map(h=>h.code),...c.input}),n=r=>list.indexOf(r);
 assert.deepEqual({waves:out.waves.map(x=>({title:x.title,indices:x.rows.map(n),sites:x.sites,online:x.online})),excluded:out.excluded.map(n),offline:out.offline.map(n),aside:out.aside.map(n),spare:out.spare.map(n)},{waves:c.waves,excluded:c.excluded,offline:c.offline,aside:c.aside||[],spare:c.spare||[]},c.name)
}
const many=Array.from({length:10000},(_,i)=>row(i,{site:'S'+i%180})),all=many.map(()=>'ready');
for(const mode of ['sites','group','order']){
 const out=waves(many,{codes:all,pilot:5,size:400,mode}),flat=out.waves.flatMap(x=>x.rows);
 assert.equal(flat.length,10000);assert.equal(new Set(flat).size,10000);assert.ok(out.largest<=400);assert.equal(out.waves.length,out.count+1);assert.equal(out.last,out.waves.at(-1).rows.length)
}
for(const bad of [{pilot:51},{pilot:-1},{pilot:1.5},{size:0},{size:1001},{size:'50'},{mode:'parc'}])assert.equal(waves(many,bad),null,JSON.stringify(bad));
assert.deepEqual(waves([],{}),{waves:[],count:0,excluded:[],offline:[],aside:[],spare:[],largest:0,last:0});
console.log('Éligibilité OK · motifs, nettoyage, pilote, contrôles, vagues et 10 000 lignes');
