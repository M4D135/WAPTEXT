'use strict';
// Filtre de colonne, barre commune et vue de Rust, dans une page vide. Aucune donnée réelle, aucun pont natif.
const {chromium}=require('playwright');
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const read=f=>fs.readFileSync(path.resolve(__dirname,'../Rust/interface',f),'utf8');
const blank=`<!doctype html><html lang="fr"><head><meta charset="utf-8"><style>:root{--line:#d9e3f3;--surface:#fff;--ink:#123;--secondary:#567;--blue:#145ad4;--wx-soft:#f1f7ff;--wx-hover:#dbeaff}
body{margin:0;font:13px sans-serif}button{font:inherit;white-space:normal;max-width:100%}.ws-scroll{overflow:auto}</style></head><body><div id="lieu" style="--tw-height:380px;width:900px"></div></body></html>`;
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
  // Deux comptes aux groupes voisins : le filtre posé chez l’un ne vide pas la liste de l’autre. Une liste courte reste simple.
  // Les colonnes de commandes ne partent ni dans la copie ni dans un filtre. Entrée déplie la ligne avant toute commande.
  await ev(()=>{window.membres=(scope,n)=>{
   const lieu=document.getElementById('lieu');
   lieu.innerHTML='<table aria-label="Groupes directs"><thead><tr><th>Chemin</th><th class="tw-skip">Annuaire</th></tr></thead><tbody>'+Array.from({length:n},(_,i)=>'<tr><td>CN=Groupe '+i+'</td><td><details><summary>Voir</summary><button data-op="ecrire" data-key="'+i+'">Rechercher</button></details></td></tr>').join('')+'</tbody></table>';
   return window.m=wxTableau.adopt(lieu.firstChild,{id:'membres',scope})
  };membres('CN=Alice',14);m.setFilters([['c0',{text:'Groupe 13',values:null}]])});await page.waitForTimeout(30);
  assert.deepEqual(await ev(()=>m.matrix()),{columns:['Chemin'],rows:[['CN=Groupe 13']]});
  assert.equal(await page.locator('#lieu .tw-funnel').count(),1);
  await ev(()=>{ouvert.length=0;m.focus()});await page.keyboard.press('Enter');
  assert.deepEqual(await ev(()=>[ouvert.length,m.view[0].tr.querySelector('details').open]),[0,true]);
  await page.waitForTimeout(30);await ev(()=>membres('CN=Alice',14));assert.equal(await ev(()=>m.view.length),1,'La même fiche relue garde son filtre');
  await ev(()=>{m.setFilters([['c0',{text:'absent',values:null}]])});assert.equal(await page.textContent('#lieu .tw-empty'),'Aucune ligne ne correspond aux filtres.');
  await page.waitForTimeout(30);await ev(()=>membres('CN=Bob',12));assert.equal(await ev(()=>m.view.length),12,'Un autre compte repart sans filtre');
  assert.equal(await ev(()=>membres('CN=Carole',3)),null);
  // Une phrase longue se lit en entier dans une liste courte. Une grande liste garde des lignes égales, et sa bulle.
  const lisible=n=>ev(n=>{const {root}=wxTableau.list({label:'Phrases '+n,rows:Array.from({length:n},(_,i)=>({t:'Connexion refusée par le poste. '.repeat(6)+i})),columns:[{key:'t',title:'Détail',value:r=>r.t}]});document.getElementById('lieu').replaceChildren(root);const td=root.querySelector('tbody td');return td.scrollWidth<=td.clientWidth},n);
  assert.deepEqual([await lisible(3),await lisible(500)],[true,false]);
  // Une longue liste de Rust arrive en lignes : seules les visibles sont dessinées, avec leurs commandes d’origine.
  const feuille=await ev(()=>{
   window.permis=true;window.envois=[];window.choisis=new Set();
   window.feuille=(n,seed=0,plus={})=>{
    const rows=Array.from({length:n},(_,i)=>{const id=i+seed;return {k:String(i),o:{on:'account',name:'Compte '+id,dn:'CN='+id},...choisis.has(i)?{p:true}:{},c:[{t:id===3?'<b>Compte 3</b>':'Compte '+id,o:'peek',k:String(i),h:'CN='+id},i%5?{d:'2026-0'+(1+i%9)+'-01T08:00:00Z'}:null,i%3?{t:(i*37%1000)+' j',n:i*37%1000}:'',{t:i%2?'Actif':'Désactivé',g:i%2?'ok':'x" onclick'}]}});
    document.getElementById('lieu').innerHTML='<pre class="wx-sheet"></pre>';const pre=document.querySelector('.wx-sheet');
    pre.textContent=JSON.stringify({id:'feuille',label:'Comptes',columns:[['name','Nom'],['seen','Vu'],['days','Jours'],['state','État']],rows,pick:'adPick',...plus});
    return window.f=wxTableau.sheet(pre,{send:(op,key)=>envois.push([op,key]),may:()=>permis})
   };
   const a=performance.now();feuille(2844);const first=performance.now()-a,b=performance.now();f.sort('days');return {first,sort:performance.now()-b}
  });
  assert(feuille.first<400&&feuille.sort<200,'2 844 lignes reçues en '+Math.round(feuille.first)+' ms, triées en '+Math.round(feuille.sort)+' ms');
  assert.equal(await page.locator('.wx-sheet').count(),0);
  assert(await page.locator('#feuilleTable tbody tr').count()<60);assert.equal(await page.getAttribute('#feuilleTable','aria-rowcount'),'2845');
  assert.deepEqual(await ev(()=>{const v=f.view.map(r=>r.cells[2].n);const at=v.indexOf(undefined);return [v.slice(0,3),v.slice(at).every(x=>x===undefined),at]}),[[0,0,1],true,1896],'Une valeur absente finit la liste');
  await ev(()=>f.sort('name'));
  assert.equal(await page.locator('#feuilleTable b').count(),0,'Un nom reste du texte');
  assert.equal(await page.locator('#feuilleTable .tag').filter({hasText:'Désactivé'}).first().getAttribute('class'),'tag');
  assert.deepEqual(await ev(()=>f.matrix(f.view.filter(r=>r.id==='1')).rows[0]),['Compte 1','2026-02-01T08:00:00Z','37 j','Actif']);
  // Une case demande à Rust et attend sa réponse. La coche d’en-tête ne porte que sur ce que le filtre montre.
  const tick=n=>page.locator('#feuilleTable tbody tr[data-index="'+n+'"] input');
  await tick(2).click();assert.deepEqual(await ev(()=>envois.splice(0)),[['adPick','+1']]);assert.equal(await tick(2).isChecked(),false);
  await ev(()=>f.setFilters([['name',{text:'Compte 284',values:null}]]));
  await page.click('#feuillePageToggle');
  assert.deepEqual(await ev(()=>envois.splice(0)),[['adPick','+284,2840,2841,2842,2843']]);
  // La réponse relit la liste : filtre, tri, ligne et curseur restent. Décocher ne nomme que les lignes cochées.
  await tick(2).click();await page.waitForTimeout(30);await ev(()=>{envois.length=0;choisis.add(2841);feuille(2844)});await page.waitForTimeout(30);
  assert.equal(await ev(()=>f.view.length),5);assert.equal(await tick(2).isChecked(),true);
  assert.equal(await ev(()=>document.activeElement.dataset.index),'2');
  await page.keyboard.press('Space');assert.deepEqual(await ev(()=>envois.splice(0)),[['adPick','-2841']]);
  await page.keyboard.press('Enter');assert.deepEqual(await ev(()=>envois.splice(0)),[['peek','2841']]);
  // Sélection interdite dans Configuration : les cases partent aussitôt, le reste demeure.
  await ev(()=>{permis=false;dispatchEvent(new Event('wxFeaturesChanged'))});
  assert.equal(await page.locator('#feuilleTable input[type=checkbox]').count(),0);assert.equal(await ev(()=>f.root.isConnected),false);
  assert.equal(await page.locator('#feuilleTable tbody tr').count(),5);
  // Sur un petit écran, la colonne figée se libère et revient avec la place.
  const figees=(w,on)=>page.waitForFunction(([w,on])=>{document.getElementById('lieu').style.width=w+'px';return !!document.querySelector('#feuilleTable .tw-pin')===on},[w,on]);
  await figees(900,true);await figees(150,false);
  // Dans une colonne resserrée, un nom reste sur une ligne : la hauteur des lignes ne dépend pas des noms.
  const haute=()=>ev(()=>document.querySelector('#feuilleTable tbody tr[data-index]').offsetHeight),avant=await haute();
  await page.focus('#feuilleTable th[data-column=name] .tw-sort');for(let i=0;i<4;i++)await page.keyboard.press('Alt+Shift+ArrowLeft');
  assert.equal(await haute(),avant);
  await ev(()=>f.resetWidths());await figees(900,true);
  // Un autre écran a pris le curseur : la liste relue ne le reprend pas.
  await ev(()=>{const i=document.body.appendChild(document.createElement('input'));i.id='ailleurs';feuille(2844)});await page.locator('#feuilleTable tbody tr').first().focus();await page.focus('#ailleurs');await page.waitForTimeout(30);
  await ev(()=>feuille(2844));await page.waitForTimeout(30);assert.equal(await ev(()=>document.activeElement.id),'ailleurs');
  // Une autre recherche repart entière, avec les colonnes choisies.
  await page.click('#feuilleSetup');await page.click('#feuilleColumns li[data-column=days] input');await page.waitForTimeout(30);await ev(()=>feuille(60,9000));
  assert.equal(await ev(()=>f.view.length),60);assert.equal(await page.locator('#feuilleTable th[data-column=days]').count(),0);
  // Un détour par un autre relevé rend le filtre de celui qu’on a quitté. La ligne dont la fiche est ouverte se marque.
  await ev(()=>{feuille(300,0,{scope:'A',reading:4,at:'28'});f.setFilters([['name',{text:'Compte 28',values:null}]]);f.focus()});await page.waitForTimeout(30);
  const ouvertes=()=>ev(()=>[...document.querySelectorAll('#feuilleTable [aria-current=true]')].map(b=>b.dataset.key));
  assert.deepEqual(await ouvertes(),['28']);
  await ev(()=>feuille(40,0,{scope:'B',reading:5}));assert.equal(await ev(()=>f.view.length),40,'Un autre relevé repart entier');assert.deepEqual(await ouvertes(),[]);
  await ev(()=>feuille(300,0,{scope:'A',reading:4}));assert.equal(await ev(()=>f.view.length),11,'Le relevé retrouvé garde son filtre');
  // Rendre la main à une ligne se demande par sa clé. Une ligne filtrée ou absente le dit.
  assert.deepEqual(await ev(()=>[wxTableau.toRow('feuille','281'),document.activeElement.querySelector('button').dataset.key,wxTableau.toRow('feuille','3'),wxTableau.toRow('absente','3')]),[true,'281',false,false]);
  // Une autre session recompte ses relevés depuis un : rien de la précédente ne revient.
  await page.waitForTimeout(30);await ev(()=>{feuille(40,0,{scope:'B',reading:5});dispatchEvent(new Event('wxCredentialsChanged'));feuille(300,0,{scope:'A',reading:4})});
  assert.equal(await ev(()=>f.view.length),300);
  await ev(()=>{document.getElementById('lieu').innerHTML='<pre class="wx-sheet">{</pre>';window.f=wxTableau.sheet(document.querySelector('.wx-sheet'))});
  assert.deepEqual([await ev(()=>f),await page.textContent('#lieu')],[null,'']);
  assert.deepEqual(faults,[]);
  console.log('Listes vérifiées · 2 844 lignes en '+Math.round(cost)+' ms, filtre de colonne, barre commune, copie et export identiques, vue de Rust adoptée sans perdre ses saisies.')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
