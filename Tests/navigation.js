'use strict';
// Parcourir le menu avec les mêmes commandes que le technicien.
module.exports=async function goToPage(page,id){
 const home=({Interventions:'Renommer',Ou:'Renommer',Cache:'Service',Journaux:'Service',Inventaire:'Accueil',Garanties:'Traiter',Applications:'Analyse',deploiement:'Lots',Operations:'Lots'})[id]||id;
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
