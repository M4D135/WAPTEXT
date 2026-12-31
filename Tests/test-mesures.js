'use strict';
process.env.TZ='Europe/Paris';
// Node seul : ping continu, courbe et test de connexion d’une sélection fictive.
const path=require('node:path'),assert=require('node:assert/strict');
global.window={};
require(path.resolve(__dirname,'../Rust/interface/mesures.js'));
const {series,summary,table,chart,draw,batch,latency,strays}=window.wxMesures;
const T=new Date(2026,11,30,18,24,5).getTime(),fill=(values,max)=>{const s=series(max);values.forEach((ms,i)=>s.add({at:T+i*1000,ms,address:ms===undefined?'':'10.0.0.5'}));return s};
assert.deepEqual([undefined,null,NaN,0,.4,1,12.34].map(latency),['–','–','–','< 1 ms','< 1 ms','1 ms','12,3 ms']);
// Compteurs, pertes, écarts entre réponses consécutives.
const s=fill([10,20,null,0,30]),m=summary(s,' PC-01 ');
assert.deepEqual([m.sent,m.received,m.lost,m.share,m.min,m.average,m.max,Math.round(m.jitter*10)/10,m.from,m.to,m.seconds],[5,4,1,20,0,15,30,20,T,T+4000,4]);
assert.equal(m.text,'Ping de PC-01 du 30/12/2026 18:24:05 au 30/12/2026 18:24:09\n5 envois, 4 réponses, 1 perte (20 %)\nMinimum < 1 ms, moyenne 15 ms, maximum 30 ms, variation 20 ms');
// Moins de deux réponses : des tirets, jamais une fausse moyenne.
for(const values of [[7],[7,null],[null,null]]){const v=summary(fill(values));assert.deepEqual([v.min,v.average,v.max,v.jitter],[null,null,null,null]);assert.match(v.text,/^Ping du .*\nMinimum –/s)}
const none=summary(series());assert.deepEqual([none.text,none.share,none.seconds,none.from],['Aucune mesure.',null,null,null]);
assert.deepEqual([summary(fill([5,5])).jitter,summary(fill([null,8,null,2])).jitter,summary(fill([8,2])).min,summary(fill([-1,4,6])).lost],[0,6,2,1]);
const ignored=series();ignored.add({ms:3});ignored.add(null);assert.equal(ignored.stats.sent,0);
// Le dessin est borné, les compteurs ne le sont pas.
const big=fill(Array.from({length:10000},(_,i)=>i%10?i%7:null));assert.deepEqual([big.rows.length,big.rows[0].at,summary(big).sent,summary(big).lost],[80,T+9920*1000,10000,1000]);
// L’export garde toute la mesure, pertes comprises, jusqu’à sa propre limite.
assert.deepEqual([table(big).rows.length,table(big).rows.filter(r=>r[3]!=='Réponse').length],[10000,1000]);
const kept=series(2,3);[1,2,3,4].forEach((ms,i)=>kept.add({at:T+i*1000,ms,address:'10.0.0.5'}));assert.deepEqual([kept.rows.length,table(kept).rows.map(r=>r[2]),summary(kept).sent],[2,['2','3','4'],4]);
big.clear();assert.deepEqual([big.rows.length,big.all.length,summary(big).sent],[0,0,0]);assert.equal(fill([1,2,3],2).rows.length,2);
assert.deepEqual(table(fill([12,null,undefined])),{columns:['Heure','Adresse','Latence (ms)','Résultat'],rows:[['30/12/2026 18:24:05','10.0.0.5','12','Réponse'],['30/12/2026 18:24:06','10.0.0.5','','Sans réponse ICMP'],['30/12/2026 18:24:07','','','Nom non résolu']]});
// Géométrie : courbe coupée à chaque perte, échelle ronde.
const g=chart(fill([0,100,null,50,null,null,100]),{width:352,height:124});
assert.deepEqual([g.lines,g.losses],[[[[44,110],[94,10]],[[194,60]],[[344,10]]],[[144,110],[244,110],[294,110]]]);
assert.deepEqual(g.ticks,[{y:110,text:'0'},{y:60,text:'50'},{y:10,text:'100'}]);
const top=v=>chart(fill([v])).ticks[2].text;assert.deepEqual([0,2,3,5,6,10,11,20,21,51,100,101,999].map(top),['2','2','5','5','10','10','20','20','50','100','100','200','1 000'].map(x=>x.replace(' ',(1000).toLocaleString('fr-FR')[1])));
assert.deepEqual([chart(fill([4])).lines[0][0][0],chart(series()).lines,chart(series()).label],[338,[],'Aucune mesure.']);assert.doesNotMatch(chart(s).label,/\n/);
global.document={createElementNS:(ns,tag)=>({tag,at:{},kids:[],textContent:'',setAttribute(k,v){this.at[k]=String(v)},append(...n){this.kids.push(...n)}})};
const d=draw(g),of=c=>d.kids.filter(n=>n.at.class===c);
assert.deepEqual([d.at.role,d.at['aria-label'],d.at.viewBox,of('ms-line').length,of('ms-curve').map(n=>n.at.d),of('ms-dot').length,of('ms-loss').length],['img',g.label,'0 0 352 124',3,['M44 110L94 10'],2,3]);
assert.deepEqual(d.kids.filter(n=>n.tag==='text').map(n=>[n.textContent,n.at.x,n.at.y]),[['0','38','114'],['50','38','64'],['100','38','14']]);assert.equal(of('ms-loss')[0].at.d,'M141 103l6 6m0 -6l-6 6');

// Sélection : l’inconnu reste « Non testé », une interruption se voit.
const pc=(i,o)=>Object.freeze({uuid:'U-'+i,name:'PC-0'+i,fqdn:'pc-0'+i+'.exemple.test',ip:'10.0.0.'+i,...o});
const rows=[pc(1),pc(2),pc(3),pc(4),pc(5),pc(1,{uuid:'u-1'}),pc(6,{uuid:'',fqdn:''}),{},null],b=batch(rows);
assert.deepEqual(b.keys,['u-1','u-2','u-3','u-4','u-5','pc-06']);assert.equal(b.rows[0].row,rows[0]);
assert.deepEqual([b.set('U-1',{state:'ok',address:'10.0.0.1',ms:0}),b.set('u-2',{state:'silent',address:'10.0.9.9'}),b.set('u-3',{state:'name'}),b.set('u-4',{state:'error',detail:'Hors du domaine'}),b.set('x',{state:'ok'}),b.set('u-5',{state:'inédit'}),b.set('u-5',{state:'constructor'}),b.set('u-5',null)],[true,true,true,true,false,false,false,false]);
assert.deepEqual([b.done(),b.counts().map(c=>[c.title,c.count])],[4,[['Répond',1],['Ne répond pas',1],['Nom introuvable',1],['Erreur',1],['Non testé',2]]]);b.stop();
assert.deepEqual(b.table(),{columns:['Poste','Nom DNS','Adresse','Latence','Résultat','Remarque'],rows:[['PC-01','pc-01.exemple.test','10.0.0.1','< 1 ms','Répond',''],['PC-02','pc-02.exemple.test','10.0.9.9','–','Ne répond pas','Adresse différente de l’inventaire WAPT (10.0.0.2)'],['PC-03','pc-03.exemple.test','–','–','Nom introuvable',''],['PC-04','pc-04.exemple.test','–','–','Erreur','Hors du domaine'],['PC-05','pc-05.exemple.test','–','–','Interrompu',''],['PC-06','–','–','–','Interrompu','']]});
// Un poste peut avoir plusieurs adresses connues de WAPT. Répondre sur l’une d’elles n’est pas un écart.
const many=batch([pc(7,{ip:'10.0.0.7, 192.0.2.7'})]);many.set('u-7',{state:'ok',address:'192.0.2.7',ms:3});assert.equal(many.table().rows[0][5],'');
many.set('u-7',{state:'ok',address:'192.0.2.70',ms:3});assert.equal(many.table().rows[0][5],'Adresse différente de l’inventaire WAPT (10.0.0.7, 192.0.2.7)');
assert.deepEqual([['10.0.0.7, 192.0.2.7',['2001:db8::7','192.0.2.7']],['10.0.0.7',['192.0.2.7']],['',['192.0.2.7']],['10.0.0.7',[]],[null,['192.0.2.7']]].map(([known,found])=>strays(known,found)),[false,true,false,false,false]);
assert.equal(b.done(),4);const crowd=n=>Array.from({length:n},(_,i)=>pc(i));assert.equal(batch(crowd(100)).keys.length,100);assert.throws(()=>batch(crowd(101)),/Cent postes au plus\. 101 sont sélectionnés/);assert.equal(batch(null).keys.length,0);
console.log('Mesures OK · compteurs, pertes, courbe, tableau et test de cent postes')
