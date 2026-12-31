'use strict';
// Durée d’un calcul en temps processeur : une machine occupée ne doit pas faire échouer un essai.
const assert=require('node:assert/strict');
exports.under=(limit,run,name='Calcul')=>{
 let best=Infinity;
 for(let i=0;i<6&&best>=limit;i++){const start=process.cpuUsage();run();const {user,system}=process.cpuUsage(start);best=Math.min(best,(user+system)/1000)}
 assert.ok(best<limit,name+' : '+Math.round(best)+' ms, limite '+limit);
 return Math.round(best)
};
