'use strict';
// Contrôleur simulé. Le test ne lance aucun navigateur externe et ne consulte aucune carte.
const {chromium}=require('playwright');
const assert=require('node:assert/strict');
const fs=require('node:fs'),path=require('node:path');
function bridge(){
 const callbacks=[];
 const edit=key=>'<form class="stack"><div class="ws-grid"><input name="label" value="Exemple">'+
  '<input name="town" value="Commune fictive"><input name="lat" value="10"><input name="lon" value="20">'+
  '</div><div class="actions"><button class="gradient" data-op="editPlace" data-key="'+key+'">Vérifier les changements</button></div></form>';
 const html='<form><input name="mode"></form>'+edit('new')+'<div class="ws-scroll"><table><tbody><tr><td>'+
  '<details open><summary>Modifier</summary>'+edit('3')+'</details></td></tr></tbody></table></div>';
 window.calls=[];window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')callbacks.push(fn)},
  postMessage({action,module,revision,selected,form}){
   if(action==='Studio')calls.push({module,revision,selected,form});
   const data=action==='Init'?{page:'Lieux',accounts:[],active:''}:form?.op==='googleMaps'?
    {module,revision,mapsOpened:true,message:'Carte ouverte.'}:{module,revision,html};
   setTimeout(()=>callbacks.forEach(fn=>fn({data:{action,data,ok:true}})),5)
  }
 }
}
(async()=>{
 const html=fs.readFileSync(path.join(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  const page=await browser.newPage({locale:'fr-FR',viewport:{width:840,height:720}}),errors=[];
  page.setDefaultTimeout(4500);page.on('pageerror',e=>errors.push(e.message));
  await page.route('**/*',r=>{errors.push('Requête imprévue');return r.abort()});
  await page.setContent(html.replace('<script>',()=>'<script>('+bridge.toString()+')()</script><script>'));
  const ready=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  const form=page.locator('#Lieux td form'),panel=form.locator('details');
  await form.waitFor();await ready();
  assert.equal(await page.getByText('Chercher sur Google Maps',{exact:true}).count(),2);
  assert.equal(await page.locator('#Lieux form details[open]').count(),0);
  await form.locator('[name=label]').fill('Brouillon');
  await panel.locator('summary').click();assert.match(await panel.innerText(),/Adresse publique uniquement/);
  const query=panel.getByLabel('Adresse publique à envoyer'),pair=panel.getByLabel('Coordonnées à coller');
  const sent=()=>page.evaluate(()=>calls.slice(1));
  const coords=()=>form.evaluate(f=>[f.elements.lat.value,f.elements.lon.value]);
  assert.equal(await query.inputValue(),'');assert.equal(await panel.locator('input[name]').count(),0);
  assert(await panel.evaluate(n=>n.scrollWidth<=n.clientWidth+1));
  await query.press('Enter');assert.match(await panel.innerText(),/Saisissez/);
  await query.fill('é'.repeat(257));await query.press('Enter');assert.match(await panel.innerText(),/512/);
  assert.deepEqual(await sent(),[]);
  for(const address of ['Place du Marché','Place du Marché & Quai 2']){
   await query.fill(address);
   if(address.includes('&'))await panel.getByRole('button',{name:'Ouvrir Google Maps'}).click();
   else await query.press('Enter');
   await ready();
   assert.deepEqual((await sent()).at(-1),{module:'Lieux',revision:0,selected:[],form:{op:'googleMaps',query:address}});
   assert.equal(await form.locator('[name=label]').inputValue(),'Brouillon');
   assert.equal(await query.inputValue(),address)
  }
  for(const [text,notice] of [['1,2,3',/deux nombres/],['0, 0',/ne localise/],['91,0',/latitude doit/],['0, -180.5',/longitude doit/]]){
   await pair.fill(text);await pair.press('Enter');assert.match(await panel.innerText(),notice);
   assert.deepEqual(await coords(),['10','20'])
  }
  await pair.fill('48.123456, -2.987654');await pair.press('Enter');
  assert.deepEqual(await coords(),['48.123456','-2.987654']);
  await pair.fill('−90,0 ; 180,0');await panel.getByRole('button',{name:'Remplir les champs'}).click();
  assert.deepEqual(await coords(),['-90','180']);assert.equal((await sent()).length,2);
  assert.equal(await page.locator('#Lieux [name=lat]').first().inputValue(),'10');
  await form.locator('[data-op=editPlace]').click();await ready();
  assert.deepEqual((await sent()).at(-1).form,{op:'editPlace',key:'3',label:'Brouillon',town:'Commune fictive',lat:'-90',lon:'180'});
  assert.deepEqual(errors,[]);console.log('Recherche publique, brouillon et coordonnées validés hors ligne.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
