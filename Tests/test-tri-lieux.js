'use strict';
// Réponses fictives du contrôleur. Aucun fichier de configuration ouvert.
const {chromium}=require('playwright');
const assert=require('node:assert/strict');
const fs=require('node:fs'),path=require('node:path');
function bridge(){
 const handlers=[],labels=['Site','Commune','Code','Origine','Postes','Latitude · Longitude','Rattachements','Règle'];
 const places=[
  ['École 10','Ouest','B10','Réglage 10',13,'-2,9 · -4,2','Site 10','Alias 10'],
  ['école 2','Est','B2','Réglage 2',2,'-2.95 · 0','Site 2','Alias 2'],
  ['Atelier','Sud','A2','Annuaire',101,'-2,9 · -6','Préproduction','Alpha'],
  ['Zénith','','–','–',0,'À localiser','–','']
 ];
 const html='<table><thead><tr><th>Changements</th></tr></thead></table>'+
  '<div class="ws-scroll"><table data-places><thead><tr>'+labels.map(v=>'<th>'+v+'</th>').join('')+'</tr></thead><tbody>'+
  places.map((row,i)=>'<tr>'+row.slice(0,7).map(v=>'<td>'+v+'</td>').join('')+
   '<td data-sort-value="'+row[7]+'"><details><summary>Modifier</summary><form><input name="aliases" value="'+row[7]+'">'+
   '<button data-op="editPlace" data-key="'+i+'">Vérifier</button></form></details></td></tr>').join('')+'</tbody></table></div>';
 window.calls=[];window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')handlers.push(fn)},
  postMessage({action,module,revision,form}){
   if(action==='Studio')calls.push(form);
   const data=action==='Init'?{page:'Lieux',accounts:[],active:''}:{module,revision,html};
   setTimeout(()=>handlers.forEach(fn=>fn({data:{action,data,ok:true}})),5)
  }
 }
}
(async()=>{
 const html=fs.readFileSync(path.join(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  const page=await browser.newPage({locale:'fr-FR'}),errors=[];
  page.setDefaultTimeout(4500);page.on('pageerror',e=>errors.push(e.message));
  await page.route('**/*',r=>{errors.push('Requête imprévue');return r.abort()});
  await page.setContent(html.replace('<script>',()=>'<script>('+bridge.toString()+')()</script><script>'));
  const table=page.locator('#Lieux table[data-places]'),heads=table.locator('th');
  const order=()=>table.locator('[data-key]').evaluateAll(nodes=>nodes.map(n=>Number(n.dataset.key)));
  const sort=async(i,expected,key='',direction='ascending')=>{
   const trigger=heads.nth(i).getByRole('button',{name:/^Trier par /});
   if(key)await trigger.press(key);else await trigger.click();
   assert.deepEqual(await order(),expected);
   assert.equal(await table.locator('th[aria-sort]').count(),1);
   assert.equal(await heads.nth(i).getAttribute('aria-sort'),direction)
  };
  await table.waitFor();
  assert.equal(await page.locator('#Lieux th .tw-sort').count(),8);
  const names=()=>table.locator('tbody tr:not([hidden]) td:first-child').allInnerTexts();
  const row=table.locator('tbody tr').filter({has:page.locator('[data-key="0"]')});
  await row.locator('summary').click();await row.locator('input').fill('Alias 11');
  await row.evaluate(n=>window.edited=n);
  assert.deepEqual(await order(),[0,1,2,3]);
  await sort(0,[2,1,0,3],'Enter');await sort(0,[3,0,1,2],'Space','descending');
  await sort(1,[1,0,2,3]);await sort(2,[2,1,0,3]);await sort(3,[2,1,0,3]);
  await sort(4,[3,1,0,2]);await sort(5,[1,2,0,3]);await sort(5,[0,2,1,3],'','descending');
  await sort(6,[2,1,0,3]);await sort(7,[1,0,2,3]);
  assert(await row.evaluate(n=>n===window.edited&&n.querySelector('details').open));
  assert.equal(await row.locator('input').inputValue(),'Alias 11');
  assert.deepEqual(await page.evaluate(()=>calls),[{op:'open'}]);
  await row.locator('button').click();await page.waitForFunction(()=>!window.wxBusy()&&!window.edited.isConnected);
  assert.deepEqual(await page.evaluate(()=>calls.at(-1)),{op:'editPlace',key:'0',aliases:'Alias 11'});
  assert.deepEqual(await order(),[1,0,2,3]);assert.equal(await heads.nth(7).getAttribute('aria-sort'),'ascending');
  // Le même filtre et la même recherche que dans Postes, sans perdre une saisie.
  await page.locator('#lieuxSearch').fill('reglage');assert.deepEqual(await names(),['école 2','École 10']);
  // Une relecture garde la recherche. Ni elle ni un filtre ne passent pour une saisie en attente.
  assert.equal(await page.evaluate(()=>dispatchEvent(new CustomEvent('wxAutoRefresh',{cancelable:true,detail:{}}))),true);
  await page.evaluate(()=>window.edited=document.querySelector('#Lieux tbody tr'));await table.locator('tbody summary').first().click();await table.locator('tbody button').first().click();
  await page.waitForFunction(()=>!window.wxBusy()&&!window.edited.isConnected);
  assert.equal(await page.locator('#lieuxSearch').inputValue(),'reglage');assert.deepEqual(await names(),['école 2','École 10']);
  await page.locator('#lieuxClear').click();assert.equal((await names()).length,4);
  await page.locator('#Lieux .tw-funnel[aria-label="Filtrer Commune"]').click();
  await page.locator('#wxTableFilter .tw-values label').filter({hasText:'Non renseigné'}).click();
  await page.locator('#wxTableFilter button[type=submit]').click();assert.deepEqual(await names(),['Zénith']);
  assert.deepEqual(errors,[]);console.log('Tri des huit colonnes, clavier, édition et nouveau rendu des lieux vérifiés hors ligne.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
