'use strict';
process.env.TZ='Europe/Paris';
// Node seul : motifs, nettoyage, pilote, contrôles réunis et découpage identique à celui du cœur natif.
const path=require('node:path'),assert=require('node:assert/strict');
global.window={};
require(path.resolve(__dirname,'../Rust/interface/eligibilite.js'));
const {reasons,summary,without,pilot,bySite,checks,verdict,waves}=window.wxEligibilite;
const NOW=new Date(2026,11,30,18,24).getTime(),MIN=60000,DAY=86400000,GIB=1024**3;
const row=(i,over={})=>Object.freeze({name:'PC-'+i,uuid:'U-'+i,site:'LYON',siteName:'Lyon',status:'OK',audit:'OK',reachable:'Joignable',contact:NOW-i*MIN,inventory:NOW-DAY,version:'2.6.1.17765',...over});
const main=m=>[...m.values()].map(v=>v.main.key),keys=v=>v.all.map(x=>x.key);

// Motif principal, motifs secondaires et ordre de gravité.
const rows=[row(1),row(2,{status:'ERROR'}),row(3,{audit:'erreur'}),row(4,{inventory:null}),row(5,{inventory:NOW-30*DAY-1}),row(6,{status:'ERROR',audit:'ERROR',inventory:null}),row(7),row(8),row(9,{inventory:NOW-30*DAY}),row(10,{status:'TO-UPGRADE',audit:'WARNING'})];
const codes=['ready','ready','ready','ready','ready','offline','unknown','bizarre','ready','ready'];
const map=reasons(rows,{eligibility:codes,excluded:new Map([['U-2','  Direction  ']]),now:NOW});
assert.deepEqual(main(map),['ok','excluded','audit','inventory','inventory','offline','unknown','unknown','ok','ok']);
assert.deepEqual(keys(map.get(rows[1])),['excluded','status']);assert.equal(map.get(rows[1]).note,'Direction');assert.equal(map.get(rows[0]).note,'');
assert.deepEqual(keys(map.get(rows[5])),['offline','status','audit','inventory']);
const both=[row(1),row(2)],bothMap=reasons(both,{eligibility:['ambiguous','invalid'],excluded:new Map([['U-1','x'],['U-2','y']]),now:NOW});
assert.deepEqual(both.map(r=>keys(bothMap.get(r))),[['shared','excluded'],['invalid','excluded']]);
assert.deepEqual(main(reasons([row(1)],{now:NOW})),['unknown'],'sans verdict natif, rien n’est prêt');
assert.deepEqual(main(reasons([row(1)],{eligibility:['constructor'],now:NOW})),['unknown']);
assert.deepEqual(main(reasons([row(1,{inventory:NOW-8*DAY})],{eligibility:['ready'],now:NOW,staleDays:7})),['inventory']);
assert.equal(reasons(null).size,0);
assert.deepEqual(summary(map),[
 {key:'excluded',title:'Exclu par le technicien',blocks:true,count:1},{key:'offline',title:'Hors ligne',blocks:true,count:1},{key:'unknown',title:'Joignabilité inconnue',blocks:true,count:2},
 {key:'audit',title:'Audit en erreur',blocks:false,count:1},{key:'inventory',title:'Inventaire absent ou ancien',blocks:false,count:2},{key:'ok',title:'Sans anomalie',blocks:false,count:3}]);
assert.deepEqual(summary(null),[]);
// Rien ne part sans demande explicite, les lignes rendues sont celles d’origine.
assert.deepEqual(without(rows,map,[]),{kept:rows,removed:[]});
const w=without(rows,map,['offline','inventory']);
assert.deepEqual(w.removed.map(r=>r.name),['PC-4','PC-5','PC-6']);assert.equal(w.kept.length,7);assert.ok(w.kept.every(r=>rows.includes(r)));
// Pilote : contact le plus récent, puis nom naturel ; un site sans candidat se nomme.
const pr=[row(10,{contact:NOW-5}),row(9,{contact:NOW-5}),row(3,{contact:null}),row(4,{site:'paris',siteName:''}),row(5,{site:'PARIS',siteName:'Paris',contact:NOW}),row(6,{site:'',siteName:''}),row(7,{site:'NICE',siteName:'Nice',status:'ERROR'})];
const pm=reasons(pr,{eligibility:pr.map(()=>'ready'),now:NOW});
assert.deepEqual([pilot(pr,pm).rows.map(r=>r.name),pilot(pr,pm).missing],[['PC-9','PC-5','PC-6'],['Nice']]);
assert.deepEqual(pilot(pr,pm,{perSite:2}).rows.map(r=>r.name),['PC-9','PC-10','PC-5','PC-4','PC-6']);
assert.deepEqual(pilot(pr,pm,{perSite:0}).rows.length,3);
assert.deepEqual(pilot([row(1)],reasons([row(1)],{now:NOW})),{rows:[],missing:['Lyon']});
const sites=bySite(rows.slice(0,8),map);
assert.deepEqual(sites.map(({rows:r,...s})=>({...s,n:r.length})),[{site:'Lyon',total:8,reachable:8,errors:3,identity:0,eligible:1,n:8}]);
assert.deepEqual(bySite(pr,pm).map(s=>[s.site,s.total]),[['Lyon',3],['Paris',2],['Nice',1],['Non renseigné',1]]);

// Contrôles réunis : une lecture partielle ne vaut jamais un contrôle réussi.
const hosts=[row(1),row(2)],ready=reasons(hosts,{eligibility:['ready','ready'],now:NOW});
const drives=(free,name='C:')=>({drives:[{name:'D:',size:9,free:1},{name,size:500*GIB,free}]});
const full={rows:hosts,map:ready,packages:[{name:'a',state:'ready',reasons:[]}],extended:new Map([['u-1',drives(5*GIB)],['u-2',drives(90*GIB,'c')]]),reboots:new Map([['u-1',false],['u-2',false]]),
 agentReference:'2.6.1.17765',certificate:{expires:NOW+30*DAY},hidden:0,catalogRead:NOW-10*MIN,now:NOW};
const at=(over,key)=>checks({...full,...over}).find(c=>c.key===key),state=(over,key)=>at(over,key).state;
assert.deepEqual(checks(full).map(c=>c.key),['packages','catalog','hidden','identity','reachable','disk','reboot','agent','certificate']);
assert.ok(checks(full).every(c=>c.state==='ok'),JSON.stringify(checks(full)));assert.equal(verdict(checks(full)),'ok');
assert.ok(checks({now:NOW}).every(c=>c.state==='unknown'),JSON.stringify(checks({now:NOW})));
assert.ok(checks({...full,rows:[],map:new Map()}).filter(c=>['identity','reachable','disk','reboot','agent'].includes(c.key)).every(c=>c.state==='unknown'&&c.value==='Non lu'));
assert.equal(state({packages:[]},'packages'),'unknown');
const repo=at({packages:[{name:'a',state:'check',reasons:['Maturité DEV.']},{name:'b',state:'blocked',reasons:['Dépendance absente : c.','Autre.']},{name:'d',state:'ready',reasons:[]}]},'packages');
assert.deepEqual([repo.state,repo.value,repo.detail],['stop','1 paquet bloqué','b : Dépendance absente : c. Autre. · a : Maturité DEV.']);
assert.deepEqual([at({packages:[{name:'a',state:'inédit'}]},'packages').state,at({packages:[{name:'a',state:'inédit'}]},'packages').value],['warn','1 paquet à vérifier']);
assert.deepEqual([state({catalogRead:NOW-10*MIN-1},'catalog'),at({catalogRead:NOW-11*MIN},'catalog').value,state({catalogRead:NOW+2*MIN},'catalog'),state({catalogRead:null},'catalog')],['warn','Il y a 11 minutes','unknown','unknown']);
assert.deepEqual([state({hidden:2},'hidden'),at({hidden:2},'hidden').value,at({hidden:1},'hidden').value,state({hidden:null},'hidden')],['stop','2 postes cochés hors de la vue','1 poste coché hors de la vue','unknown']);
const mixed=reasons(hosts,{eligibility:['ambiguous','offline'],now:NOW});
assert.deepEqual([at({map:mixed},'identity').state,at({map:mixed},'identity').rows,at({map:mixed},'reachable').state,at({map:mixed},'reachable').value],['stop',[hosts[0]],'warn','1 poste hors ligne ou inconnu']);
const low=at({extended:new Map([['u-1',drives(5*GIB-1)]])},'disk');
assert.deepEqual([low.state,low.value,low.detail,low.rows],['warn','1 poste sous 5 Gio','1 poste non lu',[hosts[0]]]);
assert.deepEqual([state({extended:new Map([['u-1',drives(9*GIB)]])},'disk'),at({extended:new Map([['u-1',drives(9*GIB)]])},'disk').value,at({extended:null},'disk').value],['unknown','1 lu sur 2','Non lu']);
assert.equal(state({extended:new Map([['u-1',{drives:[{name:'D:',free:1}]}],['u-2',drives(null)]])},'disk'),'unknown','un autre lecteur ne remplace pas C:');
assert.deepEqual([state({reboots:new Map([['u-1',true]])},'reboot'),state({reboots:new Map([['u-1',false]])},'reboot'),state({reboots:new Map([['u-1','non'],['u-2',false]])},'reboot')],['warn','unknown','unknown']);
assert.deepEqual([state({agentReference:'2.6.1.17766'},'agent'),at({agentReference:'2.6.1.17766'},'agent').value,state({agentReference:''},'agent'),state({agentReference:'2.6'},'agent')],['warn','2 postes sous 2.6.1.17766','unknown','ok']);
assert.deepEqual([[NOW,'stop'],[NOW-1,'stop'],[NOW+1,'warn'],[NOW+30*DAY-1,'warn'],[NOW+30*DAY,'ok'],['demain','unknown']].map(([expires,s])=>state({certificate:{expires}},'certificate')===s),Array(6).fill(true));
assert.deepEqual([verdict([]),verdict([{state:'ok'},{state:'unknown'}]),verdict([{state:'unknown'},{state:'warn'}]),verdict([{state:'warn'},{state:'stop'}])],['unknown','unknown','warn','stop']);

// Découpage : les mêmes cas sont rejoués par waves.rs.
for(const c of require('./decoupage.json')){
 const list=c.hosts.map((h,i)=>row(i,{site:h.site})),out=waves(list,{codes:c.hosts.map(h=>h.code),...c.input}),n=r=>list.indexOf(r);
 assert.deepEqual({waves:out.waves.map(x=>({title:x.title,indices:x.rows.map(n),sites:x.sites,online:x.online})),excluded:out.excluded.map(n),offline:out.offline.map(n)},{waves:c.waves,excluded:c.excluded,offline:c.offline},c.name)
}
const many=Array.from({length:10000},(_,i)=>row(i,{site:'S'+i%180})),all=many.map(()=>'ready');
for(const mode of ['sites','group','order']){
 const out=waves(many,{codes:all,pilot:5,size:400,mode}),flat=out.waves.flatMap(x=>x.rows);
 assert.equal(flat.length,10000);assert.equal(new Set(flat).size,10000);assert.ok(out.largest<=400);assert.equal(out.waves.length,out.count+1);assert.equal(out.last,out.waves.at(-1).rows.length)
}
for(const bad of [{pilot:51},{pilot:-1},{pilot:1.5},{size:0},{size:1001},{size:'50'},{mode:'parc'}])assert.equal(waves(many,bad),null,JSON.stringify(bad));
assert.deepEqual(waves([],{}),{waves:[],count:0,excluded:[],offline:[],largest:0,last:0});
console.log('Éligibilité OK · motifs, nettoyage, pilote, contrôles, vagues et 10 000 lignes');
