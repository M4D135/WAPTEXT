'use strict';
// Filtre de colonne, barre commune et vue de Rust, dans une page vide. Aucune donnée réelle, aucun pont natif.
const {chromium}=require('playwright');
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const read=f=>fs.readFileSync(path.resolve(__dirname,'../Rust/interface',f),'utf8');
const blank=`<!doctype html><html lang="fr"><head><meta charset="utf-8"><style>:root{--line:#d9e3f3;--surface:#fff;--ink:#123;--secondary:#567;--blue:#145ad4;--wx-soft:#f1f7ff;--wx-hover:#dbeaff}
body{margin:0;font:13px sans-serif}button{font:inherit}.ws-scroll{overflow:auto}</style></head><body><div id="lieu" style="--tw-height:380px;width:900px"></div></body></html>`;
function prepare(){
 window.sent=[];window.send=(action,params,context)=>{sent.push([action,params]);context?.reply?.({ok:true})};window.notice=t=>{window.said=t};
 window.lignes=Array.from({length:2844},(_,i)=>({nom:'PC-'+i,site:['AA','BB','','Évreux'][i%4],taille:i%7?i*3%1000:null}));
 window.poser=()=>{
  window.vues=[];const lieu=document.getElementById('lieu');
  window.t=wxTableau.create({id:'liste',label:'Essai',filter:true,natural:true,onView:v=>vues.push(v.length),columns:[
   {key:'nom',title:'Poste',pinned:true,value:r=>r.nom},{key:'site',title:'Site',value:r=>r.site},{key:'taille',title:'Taille',type:'number',value:r=>r.taille},
   {key:'secret',title:'Adresse',value:r=>'10.0.0.'+r.taille,secret:()=>true},{key:'acte',title:'Action',act:true,filter:false,text:()=>'Ouvrir'}]});
  lieu.replaceChildren(t.tools(),t.root);t.setData(lignes)
 };
 // Une vue de Rust : dates, états, boutons et saisies d’origine.
 window.vue=(n,seed=0)=>{
  const lieu=document.getElementById('lieu'),un=i=>'<tr data-object="o'+(i+seed)+'"><td><button class="link" data-op="peek" data-key="'+i+'">Poste '+(i+seed)+'</button></td><td>'+['Sud','–','nord'][i%3]+'</td><td><time datetime="2026-0'+(1+i%9)+'-01T08:00:00Z">0'+(1+i%9)+'/2026</time></td><td>'+(i*37%1000)+'</td><td><input name="v'+i+'" value="'+i+'"></td></tr>';
  lieu.innerHTML='<form onsubmit="return false"><div class="ws-scroll"><table aria-label="Vue"><thead><tr><th>Nom</th><th>Zone</th><th>Relevé</th><th>Nombre</th><th>Action</th></tr></thead><tbody>'+Array.from({length:n},(_,i)=>un(i)).join('')+'</tbody></table></div></form>';
  return window.g=wxTableau.adopt(lieu.querySelector('table'),{id:'vue'})
 }
}
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1000,height:700},locale:'fr-FR'}),faults=[];
  page.setDefaultTimeout(4000);page.on('pageerror',e=>faults.push(e.message));
  await page.setContent(blank);await page.evaluate(read('formats.js'));await page.evaluate(read('tableau.js'));await page.evaluate(prepare);
  const ev=(f,a)=>page.evaluate(f,a),status=()=>page.textContent('#lieu .tw-tools>[role=status]');
  const plain=s=>s.replace(/\s/g,' ');

  // L’ordre reçu tient tant que personne n’a trié.
  const cost=await ev(()=>{const a=performance.now();poser();return performance.now()-a});
  assert(cost<400,'2 844 lignes en '+Math.round(cost)+' ms');
  assert.deepEqual(await ev(()=>t.view.slice(0,3).map(r=>r.nom)),['PC-0','PC-1','PC-2']);
  assert.equal(await page.locator('#listeTable th[aria-sort]').count(),0);
  assert.equal(plain(await status()),'2 844 lignes');
  // Une colonne d’actions ne se filtre pas et ne part pas dans une copie.
  assert.equal(await page.locator('#listeTable .tw-funnel').count(),4);
  const funnel=k=>page.locator('#listeTable th[data-column='+k+'] .tw-funnel');

  // Les valeurs proposées portent leur nombre. Annuler ne change rien.
  await funnel('site').click();const box=page.locator('#wxTableFilter');
  assert.deepEqual((await box.locator('.tw-values label').allTextContents()).map(plain),['Non renseigné711','AA711','BB711','Évreux711']);
  await box.getByText('AA').click();await box.getByRole('button',{name:'Annuler'}).click();
  assert.equal(await ev(()=>t.view.length),2844);
  await funnel('site').click();await box.getByRole('searchbox').fill('EVR');
  assert.equal(await box.locator('.tw-values label').count(),1,'Sans accent ni casse');
  await page.keyboard.press('Enter');
  assert.equal(plain(await status()),'711 sur 2 844 lignes');
  assert.equal(await ev(()=>document.activeElement.getAttribute('aria-label')),'Filtrer Site','Le curseur revient sur le filtre');
  assert.equal(await funnel('site').getAttribute('aria-pressed'),'true');
  // Deux filtres se cumulent, la vue de l’écran est prévenue, et le tri garde les absents en fin de liste.
  await funnel('taille').click();await box.getByText('Non renseigné').click();await box.getByRole('button',{name:'Appliquer'}).click();
  const expect=await ev(()=>lignes.filter(r=>r.site==='Évreux'&&r.taille===null).length);
  assert.equal(await ev(()=>vues.at(-1)),expect);
  // Un filtre plus étroit de l’écran se compose avec ceux des colonnes.
  await ev(()=>t.setView(lignes.slice(0,100)));
  assert.equal(await ev(()=>t.view.length),await ev(()=>lignes.slice(0,100).filter(r=>r.site==='Évreux'&&r.taille===null).length));
  await ev(()=>t.setView(lignes));
  // Une colonne masquée par confidentialité ne propose aucune valeur.
  await funnel('secret').click();assert.equal(await box.locator('.tw-values label').count(),0);assert.match(await box.locator('small').textContent(),/Valeurs non proposées/);
  await box.getByRole('button',{name:'Annuler'}).click();
  await page.getByRole('button',{name:'Effacer les filtres'}).click();
  assert.equal(await ev(()=>t.view.length),2844);

  // Tri, copie, export et écran : les mêmes lignes, dans le même ordre.
  await page.click('#listeTable th[data-column=taille] .tw-sort');
  await funnel('site').click();await box.getByText('BB').click();await page.keyboard.press('Enter');
  await page.getByRole('button',{name:'Copier'}).click();await page.getByRole('button',{name:'Enregistrer en CSV'}).click();
  const [copy,csv]=await ev(()=>sent),order=await ev(()=>t.view.map(r=>r.nom));
  assert.equal(order.length,711);assert.equal(copy[0],'Copy');assert.equal(csv[0],'ExportTable');
  assert.deepEqual(copy[1].text.split('\r\n').slice(1).map(l=>l.split('\t')[0]),order);
  assert.deepEqual(csv[1].rows.map(r=>r[0]),order);assert.deepEqual(csv[1].columns,['Poste','Site','Taille','Adresse']);
  assert(await ev(()=>{const v=t.view.map(r=>r.taille),n=v.indexOf(null);return n>0&&v.slice(n).every(x=>x===null)&&v.slice(0,n).every((x,i,a)=>!i||x>=a[i-1])}));
  // Au clavier : la première ligne, la dernière, puis la copie de la ligne active.
  await ev(()=>{sent.length=0;t.focus()});await page.keyboard.press('End');
  assert.equal(await ev(()=>document.activeElement.cells[0].textContent),order.at(-1));
  await page.keyboard.press('Control+c');assert.equal((await ev(()=>sent[0][1].text)).split('\r\n')[1].split('\t')[0],order.at(-1));
  // Colonnes au choix.
  await page.getByRole('button',{name:'Colonnes'}).click();await page.locator('#listeColumns').getByText('Site').click();
  assert.deepEqual(await ev(()=>t.matrix().columns),['Poste','Taille','Adresse']);
  // Un nouveau jeu ne garde pas les filtres du précédent.
  await ev(()=>t.setData(lignes.slice(0,50)));assert.equal(await ev(()=>t.view.length),50);
  // Sur une fenêtre étroite, la colonne figée se libère.
  assert.equal(await page.locator('#listeTable th.tw-pin').count(),1);
  await ev(()=>{document.getElementById('lieu').style.width='120px'});await page.waitForFunction(()=>!document.querySelector('#listeTable th.tw-pin'));
  await ev(()=>{document.getElementById('lieu').style.width='900px'});await page.waitForFunction(()=>document.querySelector('#listeTable th.tw-pin'));

  // Vue de Rust. Moins de dix lignes : elle reste telle quelle.
  assert.equal(await ev(()=>vue(9)),null);assert.equal(await page.locator('#lieu .tw').count(),0);
  await ev(()=>{vue(40);window.first=document.querySelector('[name=v7]');first.value='saisi'});
  assert.equal(await page.locator('#vueTable tbody tr').count(),40);assert.equal(await page.locator('#vueTable th[aria-sort]').count(),0);
  const names=()=>ev(()=>[...document.querySelectorAll('#vueTable tbody tr:not([hidden])')].map(r=>r.dataset.object));
  await page.click('#vueTable th[data-column=c1] .tw-sort');
  let zones=await ev(()=>[...document.querySelectorAll('#vueTable tbody tr')].map(r=>r.cells[1].textContent));
  assert.deepEqual([...new Set(zones)],['nord','Sud','–'],'Le tiret reste en fin de liste');
  await page.click('#vueTable th[data-column=c1] .tw-sort');
  zones=await ev(()=>[...document.querySelectorAll('#vueTable tbody tr')].map(r=>r.cells[1].textContent));assert.deepEqual([...new Set(zones)],['Sud','nord','–']);
  await page.click('#vueTable th[data-column=c3] .tw-sort');
  assert(await ev(()=>{const v=[...document.querySelectorAll('#vueTable tbody tr')].map(r=>Number(r.cells[3].textContent));return v.every((x,i)=>!i||x>=v[i-1])}),'Un nombre se trie comme un nombre');
  // Une ligne filtrée et une colonne masquée gardent leur saisie dans le formulaire.
  await page.locator('#vueTable th[data-column=c1] .tw-funnel').click();await box.getByText('nord').click();await page.keyboard.press('Enter');
  const kept=await names();assert.equal(kept.length,13);
  assert.equal(await ev(()=>g.showColumn('c4',false)),true);
  assert.equal(await ev(()=>[...new FormData(document.querySelector('form'))].length),40);
  assert.equal(await ev(()=>new FormData(document.querySelector('form')).get('v7')),'saisi');
  assert(await ev(()=>first.isConnected),'La saisie d’origine reste dans la page');
  // Le curseur se déplace de ligne en ligne. Entrée ouvre la première commande de la ligne.
  await ev(()=>{window.ouvert=[];document.getElementById('lieu').addEventListener('click',e=>{if(e.target.dataset.op)ouvert.push(e.target.dataset.key)});g.focus()});
  await page.keyboard.press('ArrowDown');await page.keyboard.press('Enter');
  assert.deepEqual(await ev(()=>ouvert.map(k=>'o'+k)),[kept[1]]);
  await page.waitForTimeout(30);
  // La même vue relue garde tri, filtre, colonne masquée et repère. Une autre liste repart sans filtre.
  await ev(()=>vue(40));
  assert.deepEqual(await names(),kept);assert.equal(await page.getAttribute('#vueTable th[data-column=c3]','aria-sort'),'ascending');
  assert.equal(await page.locator('#vueTable th[data-column=c4]').count(),0);
  assert.equal(await ev(()=>document.querySelector('#vueTable .tw-active')?.dataset.object),kept[1]);
  await ev(()=>vue(40,500));assert.equal((await names()).length,40);
  assert.equal(await page.getAttribute('#vueTable th[data-column=c3]','aria-sort'),'ascending');
  assert.deepEqual(faults,[]);
  console.log('Listes vérifiées · 2 844 lignes en '+Math.round(cost)+' ms, filtre de colonne, barre commune, copie et export identiques, vue de Rust adoptée sans perdre ses saisies.')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
