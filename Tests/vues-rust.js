'use strict';
// Répond aux écrans rendus par Rust avec les vues fictives que ses essais écrivent (vues.json et
// arbre-ad.json). Toute autre demande reçoit un refus, pour que l’écran revienne au repos.
const fs=require('node:fs'),path=require('node:path');
const read=file=>JSON.parse(fs.readFileSync(path.join(__dirname,file),'utf8'));
// `t` vient de natif-lectures.js. Rend une fonction qui ouvre un écran et attend son rendu.
module.exports=async t=>{
 await t.page.evaluate(([views,tree])=>{
  const answer=()=>{
   for(const q of natif.waiting.splice(0)){
    const op=q.form?.op||'open',view=q.action==='Studio'&&(q.module==='Annuaire'?tree[op]||views['Annuaire-open']:views[q.module+'-'+op]||views[q.module+'-open']);
    if(view)natif.reply(q,{...view,module:q.module,revision:q.revision});else natif.reply(q,{},{ok:false,error:'Réponse absente du banc.'})
   }
   setTimeout(answer,5)
  };
  answer()
 },[read('vues.json'),read('arbre-ad.json')]);
 return async id=>{
  await t.page.evaluate(id=>{show(id)},id);
  await t.page.waitForFunction(id=>document.body.dataset.page===id&&!wxBusy(),id)
 }
};
