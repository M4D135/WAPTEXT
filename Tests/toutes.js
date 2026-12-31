'use strict';
// Toutes les suites « test-*.js », plusieurs à la fois. Une suite en échec est rejouée seule : seul ce second essai compte.
// node Tests/toutes.js [--jobs=3] [début du nom…]
const {spawn}=require('node:child_process'),fs=require('node:fs'),os=require('node:os'),path=require('node:path');
const words=process.argv.slice(2),asked=Number(words.find(w=>w.startsWith('--jobs='))?.slice(7));
const jobs=Number.isInteger(asked)&&asked>0?asked:Math.max(1,Math.min(3,os.cpus().length-1));
const names=words.filter(w=>!w.startsWith('--'));
const suites=fs.readdirSync(__dirname).filter(n=>/^test-.+\.js$/.test(n)&&(!names.length||names.some(w=>n.startsWith(w)))).sort();
// Les plus longues partent d’abord, pour ne pas finir seules.
const LONG=['test-recette-ad.js','test-recette-parc.js','test-supervision.js','test-postes.js'];
suites.sort((a,b)=>LONG.includes(b)-LONG.includes(a));
const run=name=>new Promise(done=>{
 const start=Date.now(),out=[],child=spawn(process.execPath,[path.join(__dirname,name)],{env:process.env,cwd:path.dirname(__dirname)});
 for(const s of [child.stdout,child.stderr])s.on('data',d=>out.push(d));
 child.on('error',e=>out.push(Buffer.from(String(e))));
 child.on('close',code=>done({name,ok:code===0,seconds:Math.round((Date.now()-start)/1000),text:Buffer.concat(out).toString('utf8').trim()}))
});
const tell=(r,said)=>console.log([said+' '+r.name+' · '+r.seconds+' s',r.text].filter(Boolean).join('\n'));
(async()=>{
 if(!suites.length)throw Error('Aucune suite à lancer.');
 const start=Date.now(),waiting=[...suites],failed=[];
 await Promise.all(Array.from({length:jobs},async()=>{
  for(let name;name=waiting.shift();){const r=await run(name);tell(r,r.ok?'ok':'à rejouer');if(!r.ok)failed.push(name)}
 }));
 const kept=[];
 for(const name of failed){const r=await run(name);tell(r,r.ok?'ok, seule':'ÉCHEC');if(!r.ok)kept.push(name)}
 console.log(suites.length-kept.length+' suites réussies sur '+suites.length+', '+failed.length+(failed.length>1?' rejouées, ':' rejouée, ')+Math.round((Date.now()-start)/1000)+' s.');
 if(kept.length){console.error('Échecs '+kept.join(', '));process.exitCode=1}
})().catch(e=>{console.error(e);process.exitCode=1});
