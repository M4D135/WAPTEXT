'use strict';
// Le visiteur ne tourne pas dans la CI. Ses règles si : une page minuscule porte
// chaque défaut une fois, puis le même contenu sans défaut.
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const {tirage,internes,commandes,couvert,regarder}=require('./visiteur.js');

(async()=>{
 // La même graine rejoue les mêmes choix.
 const suite=graine=>{const de=tirage(graine);return Array.from({length:30},()=>de.entier(1000))};
 assert.deepEqual(suite(7),suite(7));assert.notDeepEqual(suite(7),suite(8));
 const de=tirage(3);
 assert(Array.from({length:60},()=>de.pese(['lu','jamais'],x=>x==='lu'?1:0)).every(x=>x==='lu'));
 // Les noms internes viennent des sources. Un renommage là-bas doit se voir ici.
 const cles=internes();
 for(const nom of ['ApiLogout','CampaignPreview','deskCensusStart','readOnly','adSelection'])assert(cles.includes(nom),nom);
 for(const nom of ['Parc','Annuaire','Postes'])assert(!cles.includes(nom),nom);

 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  const page=await browser.newPage({viewport:{width:800,height:600}});
  const poser=corps=>page.setContent('<!doctype html><title>Essai</title><body style="margin:0">'+corps+'</body>');
  const voir=async(corps,ferme=false,avant=()=>{})=>{await poser(corps);await page.evaluate(avant);return page.evaluate(regarder,{internes:cles,ferme})};
  const sain='<h1>Parc</h1><p>Valeur nulle ou annulée. Nanterre, infini, objet.</p><label>Nom <input></label><button aria-label="Fermer"></button><button title="Relire"><svg width="9" height="9"></svg></button>';
  assert.deepEqual(await voir(sain),[]);
  // Un tableau plus large que sa zone défile. Il ne dépasse pas de la fenêtre.
  assert.deepEqual(await voir('<div style="width:300px;overflow:auto"><table><tr><td style="min-width:1200px">Poste</td><td>État</td></tr></table></div>'),[]);
  // Ce qui n’est pas affiché ne compte pas.
  assert.deepEqual(await voir('<p hidden>undefined</p><div style="visibility:hidden"><button></button>NaN</div><script>const x=null</script>'),[]);
  for(const [famille,corps] of [
   ['texte','<p>undefined</p>'],['texte','<p>NaN %</p>'],['texte','<p>Contact : null</p>'],['texte','<p>[object Object]</p>'],['texte','<p>Dans Infinity jours</p>'],['texte','<p>Réglage readOnly</p>'],
   ['texte','<button title="Lu à undefined">Lire</button>'],['texte','<button aria-label="null">Lire</button>'],['texte','<input placeholder="NaN">'],
   ['texte','<input aria-label="Seuil" value="undefined">'],['texte','<textarea aria-label="Note">null</textarea>'],['texte','<select aria-label="Site"><option>AA<option>undefined</select>'],
   ['cadre','<button style="position:fixed;left:760px;width:90px">Lire</button>'],['cadre','<div style="width:900px;height:9px"></div>'],
   ['cadre','<dialog open style="position:fixed;margin:0;top:500px;height:200px">Choix</dialog>'],
   ['nom','<button><svg width="9" height="9"></svg></button>'],['nom','<input type="checkbox">'],['nom','<select><option></option></select>']
  ]){
   const vus=await voir(corps);
   assert(vus.length&&vus.every(([f])=>f===famille),corps+' '+JSON.stringify(vus))
  }

  // Après une fermeture, le curseur doit être quelque part.
  const deux='<button id="a">Un</button><div inert><button id="b">Deux</button></div>';
  assert.deepEqual((await voir(deux,true)).map(([f])=>f),['curseur']);
  assert.deepEqual(await voir(deux,true,()=>document.getElementById('a').focus()),[]);
  assert.deepEqual((await voir(deux,true,()=>{const a=document.getElementById('a');a.focus();a.style.opacity=0})).map(([f])=>f),['curseur']);

  // Seules les commandes atteignables sont proposées, celles de la fenêtre du dessus d’abord.
  await poser('<button id="un">Un</button><button disabled>Grisé</button><button hidden>Caché</button><div inert><button>Inerte</button></div><select id="s"><option disabled>a<option>b</select><table><tbody><tr tabindex="0"><td>Ligne</td></tr></tbody></table>'+
   '<dialog id="bas"><button id="bas1">Bas</button></dialog><dialog id="haut"><button id="haut1">Haut</button><input id="t"></dialog>');
  let vue=await page.evaluate(commandes);
  assert.deepEqual(vue.infos.map(i=>[i.genre,i.ligne]),[['clic',false],['choix',false],['clic',true]]);
  assert.deepEqual(vue.infos[1].choix,[1]);assert.equal(vue.fenetres,0);
  await page.evaluate(()=>{for(const id of ['bas','haut'])document.getElementById(id).showModal()});
  vue=await page.evaluate(commandes);
  assert.equal(vue.dessus,'haut');assert.equal(vue.fenetres,2);
  assert.deepEqual(vue.infos.map(i=>i.genre),['clic','texte']);

  // Une commande recouverte se distingue d’une commande rangée sous un panneau ouvert.
  const dessous=async calque=>{await poser('<button id="un" style="position:fixed;top:40px">Un</button>'+calque);return page.locator('#un').evaluate(couvert)};
  assert.equal(await dessous(''),null);
  const calque='position:fixed;inset:0;background:#fff';
  assert.deepEqual(await dessous('<p id="note" style="'+calque+'">Note</p>'),{panneau:'',lieu:'p de #note'});
  assert.equal((await dessous('<div id="barPanel" style="'+calque+'"><p>Messages</p></div>')).panneau,'#barPanel');
  assert.equal((await dessous('<details open><summary>Colonnes</summary><div style="'+calque+'"><p>Site</p></div></details>')).panneau,'details');
  assert.equal((await dessous('<div style="'+calque+'"><details open><summary>Aide</summary><p>Texte</p><p style="height:600px">Suite</p></details></div>')).panneau,'');
  assert.equal(await dessous('<p style="'+calque+';pointer-events:none">Voile</p>'),null);
  console.log('Règles du visiteur vérifiées, rejeu par graine, textes, cadre, noms, curseur et commandes recouvertes.')
 }finally{await browser.close()}
})().catch(erreur=>{console.error(erreur);process.exitCode=1});
