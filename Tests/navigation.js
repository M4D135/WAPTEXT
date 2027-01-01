'use strict';
// Parcourir le menu avec les mêmes commandes que le technicien.
module.exports=async function goToPage(page,id){
 // L’onglet « Requêtes serveur » suit la réponse de Rust à l’écran Analyse, que ces suites ne donnent pas toutes.
 // test-sites-modeles.js le rejoint par le menu puis par l’onglet.
 if(id==='Requetes'){await page.evaluate(id=>show(id),id);return}
 const home=({Interventions:'Renommer',Ou:'Renommer',Cache:'Service',Journaux:'Service',Inventaire:'Accueil',Garanties:'Traiter',Applications:'Analyse',deploiement:'Lots',Operations:'Lots',Pack:'Lieux',Entreprise:'Lieux'})[id]||id;
 const mode=page.locator('[data-mode-page="'+id+'"]');
 if(home!==id&&await mode.isVisible()){await mode.click();return}
 const item=page.locator('#nav [data-go="'+home+'"]');
 if(!await item.isVisible()){
  const key=await item.getAttribute('id');
  await page.locator('#nav .wx-disclosure[aria-controls~="'+key+'"]').click()
 }
 await item.click();
 if(home!==id)await mode.click()
};
