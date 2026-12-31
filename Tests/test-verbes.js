'use strict';
// Node seul : le verbe d’une saisie de Ctrl + K, au début ou à la fin, et ce qui reste à chercher.
const path=require('node:path'),assert=require('node:assert/strict');
global.window={};
require(path.resolve(__dirname,'../Rust/interface/verbes.js'));
const verbs=window.wxVerbes.read;
const freeze=v=>{if(v&&typeof v==='object'){Object.values(v).forEach(freeze);Object.freeze(v)}return v};

// Verbes : début ou fin de phrase, forme la plus complète d’abord.
const catalog=freeze([{key:'ping',title:'Ping',aliases:['tester'],target:'host'},{key:'unlock',title:'Déverrouiller',aliases:['débloquer'],target:'user',risk:true},{key:'updates',title:'Windows Update',aliases:['mises à jour'],target:'host'},{key:'agent',title:'Mises à jour de l’agent',aliases:['maj'],target:'host'}]);
const v=text=>verbs(text,catalog).map(x=>[x.verb.key,x.rest,x.exact]);
assert.deepEqual([v('ping PC-01'),v('PC-01 ping'),v('Deverrouiller c.martin'),v('déb Claire Martin'),v('windows update PC-01'),v('windows upd PC-01'),v('PC-01 mises a jour')],
 [[['ping','PC-01',true]],[['ping','PC-01',true]],[['unlock','c.martin',true]],[['unlock','Claire Martin',false]],[['updates','PC-01',true]],[['updates','PC-01',false]],[['updates','PC-01',true]]]);
assert.deepEqual([v('ping tester'),v('maj ping'),v('tes maj'),v('dé'),v('PC-01 ping maintenant'),v('ping'),v(''),verbs('ping',null),v('mises x jour PC-01'),v('mises a jou PC-01'),v('mises a jour de l’agent PC-01')],
 [[['ping','tester',true]],[['ping','maj',true],['agent','ping',true]],[['agent','tes',true],['ping','maj',false]],[],[],[['ping','',true]],[],[],[],[['updates','PC-01',false]],[['agent','PC-01',true],['updates','de l’agent PC-01',true]]]);
assert.equal(verbs('unlock x',catalog).length,0);assert.equal(verbs('déverrouiller x',catalog)[0].verb,catalog[1]);
console.log('Verbes OK · début, fin, forme abrégée, accents et verbe seul');
