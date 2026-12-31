'use strict';
// Répond aux écrans rendus par Rust avec les vues fictives que ses essais écrivent (vues.json et
// arbre-ad.json). Toute autre demande reçoit un refus, pour que l’écran revienne au repos.
const fs=require('node:fs'),path=require('node:path');
const read=file=>JSON.parse(fs.readFileSync(path.join(__dirname,file),'utf8')),views=read('vues.json'),tree=read('arbre-ad.json');
// `t` vient de natif-lectures.js. Rend une fonction qui ouvre un écran et attend son rendu.
// `others` donne la réponse d’autres demandes, par nom, ajoutée au relevé fictif. `steps` choisit
// l’étape d’arbre-ad.json qui répond à une opération de l’annuaire.
module.exports=async(t,others={},steps={})=>{
 await t.page.evaluate(([views,tree,others,steps])=>{
  const answer=()=>{
   for(const q of natif.waiting.splice(0)){
    const op=q.form?.op||'open',view=q.action==='Studio'&&(q.module==='Annuaire'?tree[steps[op]||op]||views['Annuaire-open']:views[q.module+'-'+op]||views[q.module+'-open']);
    const other=Object.keys(others).find(name=>natif.named(q,name));
    if(view)natif.reply(q,{...view,module:q.module,revision:q.revision});else if(other)natif.reply(q,{...natif.park(),...others[other]});else natif.reply(q,{},{ok:false,error:'Réponse absente du banc.'})
   }
   setTimeout(answer,5)
  };
  answer()
 },[views,tree,others,steps]);
 return async id=>{
  await t.page.evaluate(id=>{show(id)},id);
  await t.page.waitForFunction(id=>document.body.dataset.page===id&&!wxBusy(),id)
 }
};
Object.assign(module.exports,{views,tree});
