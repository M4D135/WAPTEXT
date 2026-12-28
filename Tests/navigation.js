'use strict';
// Parcourir le menu avec les mêmes commandes que le technicien.
module.exports=async function goToPage(page,id){
 const item=page.locator('#nav [data-go="'+id+'"]');
 if(!await item.isVisible()){
  const key=await item.getAttribute('id');
  await page.locator('#nav .wx-disclosure[aria-controls~="'+key+'"]').click()
 }
 await item.click()
};
