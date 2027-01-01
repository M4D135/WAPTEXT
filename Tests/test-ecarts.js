'use strict';
// Écarts entre le parc et l’annuaire, côté page. Les réponses natives sont écrites ici : le parcours complet avec le
// vrai moteur est dans test-recette-ad.js. Les noms sont fictifs. Aucun accès réseau.
const {chromium}=require('playwright'),assert=require('node:assert/strict');
const {start}=require('./natif-lectures');
const DAY=24*3600000,id=n=>'00000000-0000-4000-8000-'+String(n).padStart(12,'0');
const BASE='DC=wxdemo,DC=local';

function park(now){
 const at=ago=>new Date(now-ago).toISOString();
 const h=(n,extra={})=>({name:'PC-'+n,fqdn:'pc-'+n+'.wxdemo.local',uuid:id(n),site:'Centre',status:'OK',version:'2.6.1',reachable:'OK',os:'Windows 11 Pro',ou:'OU=Est,'+BASE,inventory:at(0),contact:at(0),...extra});
 return [h(1),h(2),h(3,{os:'Windows 10 Pro'}),h(4,{fqdn:'pc-4.autre.local'}),h(5),h(6,{contact:at(45*DAY),inventory:at(45*DAY),reachable:'DISCONNECTED'}),
  h(7,{contact:at(400*DAY),inventory:at(400*DAY),reachable:'DISCONNECTED',ou:'OU=Nord,'+BASE})]
}
const c=(n,extra={})=>({id:id(100+n),name:'PC-'+n,dns:'pc-'+n+'.wxdemo.local',enabled:true,days:3,os:'Windows 11 Professionnel',...extra});
const computers=[c(1),c(2,{enabled:false}),c(3),c(4),c(8,{days:null}),c(9,{enabled:false,days:500})];

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 let key=40;
 const reading=(extra={})=>({key:String(++key),source:'read',label:'Lecture de l’annuaire',at:Math.floor(Date.now()/1000)-600,base:BASE,whole:true,complete:true,limits:[],systems:true,rows:computers,...extra});
 const html=(shown,more='')=>'<div class="stack"><div class="actions"><button data-op="search">Explorateur AD</button><button data-op="adGaps">Écarts WAPT / annuaire</button></div>'+
  '<section class="card stack ad-gaps"><div class="actions"><button data-op="adGapsRead">Lire tous les ordinateurs</button></div>'+(shown?'<div class="ad-gaps-view" data-key="'+shown+'"><p>Les écarts de cette lecture ne sont plus affichés.</p><button data-op="adGapsShow">Afficher les écarts</button></div>':'')+'</section>'+more+'</div>';
 const revision=t=>t.page.evaluate(()=>wxSource.current()?.revision??0);
 const answer=async(t,op,data,shown=data?.key,more='')=>t.answer(op,{module:'Annuaire',revision:await revision(t),html:html(shown,more),...(data?{gaps:data}:{})});
 try{
  const t=await start(browser,{hosts:park(Date.now()),page:'Postes',viewport:{width:1366,height:768}}),{page}=t;
  const app=page.locator('#Annuaire'),tile=k=>app.locator('.eg-tiles [data-kind='+k+']'),count=k=>tile(k).getAttribute('data-count');
  const table=async()=>(await app.locator('#adGapsTable tbody tr').allInnerTexts()).map(x=>x.replace(/\s+/g,' ').trim());
  const forms=async()=>(await t.calls('Studio')).map(q=>q.form);
  await page.evaluate(()=>show('Annuaire'));await answer(t,'open');
  await app.locator('[data-op=adGapsRead]').click();const first=reading();await answer(t,'adGapsRead',first);
  assert.deepEqual(Object.fromEntries(await Promise.all(['disabledActive','names','system','adOnly','waptOnly','ghosts','outside','ambiguous'].map(async k=>[k,await count(k)]))),
   {disabledActive:'1',names:'1',system:'1',adOnly:'2',waptOnly:'3',ghosts:'1',outside:'0',ambiguous:'0'});
  const text=(await app.innerText()).replace(/\s+/g,' ');
  assert.match(text,/Lecture de l’annuaire · .*il y a 10 min · 6 ordinateurs · Parc WAPT · .* · 7 postes/);
  assert.match((await table()).join(),/PC-2 Joignable Désactivé/);await t.shot('Ecarts-desactives');
  assert(await app.locator('#adGapsHolder').evaluate(n=>n.scrollWidth<=n.clientWidth+1),'Le constat de cette courte liste doit tenir à 1 366 px');
  await tile('system').click();assert.match((await table()).join(),/PC-3 Windows 10 Pro Windows 11 Professionnel/);
  // Le seuil de silence se choisit et ne change que les fantômes.
  await tile('ghosts').click();assert.equal((await table()).length,1);
  await app.locator('#egDays').focus();await app.locator('#egDays').selectOption('30');assert.equal(await count('ghosts'),'2');assert.equal(await count('waptOnly'),'3');
  assert.equal(await page.evaluate(()=>document.activeElement.id),'egDays','Le clavier reste sur le seuil');
  await t.shot('Ecarts-fantomes');
  await app.locator('#egFind').fill('ou=nord');assert.equal((await table()).length,1);await app.locator('#egFind').fill('');

  // Le fichier ne porte que des valeurs. Le réglage des exports vaut aussi ici.
  await t.click('#egExport');const table1=(await t.calls('ExportTable')).at(-1);
  assert.deepEqual([table1.columns.length,table1.columns.includes('Actions'),table1.rows.length,table1.rows[0].length],[7,false,2,7]);
  await t.answer('ExportTable',{message:'2 lignes enregistrées.'});
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['tableExport']}})));assert(await page.isHidden('#egExport'));
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:[]}})));assert(await page.isVisible('#egExport'));

  // La liste s’ouvre dans Postes. Rien n’est coché et rien ne part.
  const before=(await forms()).length;
  await app.locator('#egPostes').click();assert.equal(await t.on(),'Postes');
  assert.equal(await page.getAttribute('#machineCount','data-count'),'2');assert.equal(await page.evaluate(()=>wxPostes.selected().length),0);
  assert.equal((await forms()).length,before);
  await page.evaluate(()=>show('Annuaire'));await answer(t,'open',null,first.key);
  assert.equal(await count('ghosts'),'2','La lecture revient sans être renvoyée');

  // Préparer relit d’abord la fiche par son identifiant. Sans bouton sur la fiche relue, tout s’arrête.
  await tile('adOnly').click();
  assert.match((await table()).join(),/PC-8 – pc-8\.wxdemo\.local Activé Fiche AD Préparer la désactivation – – Absent de WAPT.*PC-9 – pc-9\.wxdemo\.local Désactivé Fiche AD Étudier le retrait – 500 jours/);
  await app.getByRole('button',{name:'Préparer la désactivation · PC-8'}).click();
  await answer(t,'openObject',null,'','<button data-op="prepareAccountDisable" disabled>Désactiver le compte…</button>');
  assert.deepEqual((await forms()).at(-1),{op:'openObject',key:'computer:'+id(108)});assert.match(await t.status(),/n’est pas possible ici/);
  await app.locator('[data-op=adGaps]').click();await answer(t,'adGaps',null,first.key);
  await tile('adOnly').click();await app.getByRole('button',{name:'Préparer la désactivation · PC-8'}).click();
  await answer(t,'openObject',null,'','<details><summary>Compte</summary><button data-op="prepareAccountDisable">Désactiver le compte…</button></details>');
  await t.waiting('prepareAccountDisable');
  assert.deepEqual((await forms()).slice(-2).map(f=>f.op),['openObject','prepareAccountDisable']);
  await answer(t,'prepareAccountDisable',null,'','<p>Aperçu</p>');
  // Une réactivation demande une confirmation : elle se montre, elle ne se lance pas.
  await app.locator('[data-op=adGaps]').click();await answer(t,'adGaps',null,first.key);
  await tile('disabledActive').click();await app.getByRole('button',{name:'Voir la réactivation · PC-2'}).click();
  await answer(t,'openObject',null,'','<button data-op="accountEnable">Réactiver le compte</button>');
  assert.equal(await page.evaluate(()=>document.activeElement.dataset.op),'accountEnable');assert.equal((await forms()).at(-1).op,'openObject');

  // Une branche, une lecture partielle, une copie sans système : chacune dit ce qu’elle ne prouve pas.
  const read=async(op,data)=>{await app.locator('[data-op=adGaps]').click();await answer(t,'adGaps',data)};
  await read('adGaps',reading({complete:false,base:'OU=Est,'+BASE,limits:['Seule la branche Est a été lue.']}));
  assert.deepEqual([await count('waptOnly'),await count('outside'),await count('ghosts')],['2','1','1']);
  assert.match(await app.innerText(),/Seule la branche Est a été lue\. Un poste rangé ailleurs n’est pas dit absent\./);
  await read('adGaps',reading({complete:false,whole:false,limits:['Lecture partielle.']}));
  assert.deepEqual([await count('waptOnly'),await count('outside'),await count('ghosts')],['','3','']);
  assert.equal(await tile('ghosts').locator('strong').innerText(),'–','Rien ne se conclut : ce n’est pas zéro');
  await tile('waptOnly').click();assert.match(await app.innerText(),/Cette lecture ne permet pas de dire qu’un poste est absent/);
  assert.match(await app.innerText(),/Aucune absence de l’annuaire n’est affirmée/);
  await read('adGaps',reading({source:'copy',label:'Copie hors connexion',systems:false,rows:computers.map(({os,...r})=>r)}));
  assert.equal(await tile('system').locator('strong').innerText(),'–');await tile('system').click();assert.match(await app.innerText(),/Cette copie ne garde pas le système/);
  // État du compte illisible partout : inconnu, pas « aucun compte désactivé ».
  await read('adGaps',reading({rows:computers.map(r=>({...r,enabled:null}))}));
  assert.equal(await count('disabledActive'),'');await tile('disabledActive').click();assert.match(await app.innerText(),/n’a pas donné l’état des comptes/);
  // Un relevé WAPT partiel ne prouve pas qu’un ordinateur manque à WAPT.
  await page.evaluate(()=>{wxSource.current().warning='Réponse partielle du serveur WAPT (7 lignes reçues).'});
  await read('adGaps',reading());assert.match(await app.innerText(),/Réponse partielle du serveur WAPT \(7 lignes reçues\)\. Un ordinateur dit absent de WAPT peut seulement manquer à ce relevé\./);
  await page.evaluate(()=>{wxSource.current().warning=''});
  // Une autre lecture que celle de la vue ne s’affiche jamais.
  await app.locator('[data-op=adGaps]').click();await answer(t,'adGaps',null,'999');
  assert.equal(await app.locator('.eg-tiles').count(),0);assert(await app.locator('[data-op=adGapsShow]').isVisible());

  // Depuis Postes : la sélection part telle quelle, et une fiche non cochée n’apparaît pas.
  await page.evaluate(()=>show('Postes'));await t.click('#machineAllHosts');
  assert(await page.isDisabled('#machineDirectory'));
  for(const n of ['PC-1','PC-7'])await page.getByRole('checkbox',{name:'Sélectionner '+n,exact:true}).check();
  await t.shot('Ecarts-bouton-postes');
  await t.click('#machineDirectory');await t.waiting('adGapsHosts');
  const sent=(await t.calls('adGapsHosts')).at(-1);assert.deepEqual(sent.selected,[0,6]);
  await answer(t,'adGapsHosts',reading({source:'hosts',label:'Postes cochés',hosts:[0,6],rows:computers}));
  assert.deepEqual([await count('pairs'),await count('waptOnly'),await count('ghosts'),await count('system')],['1','1','1','0']);
  assert.equal(await tile('adOnly').count(),0);assert.match(await app.innerText(),/2 postes cochés sur 7/);
  assert.equal(await page.evaluate(()=>wxPostes.selected().length),2,'La sélection reste celle de Postes');
  await page.emulateMedia({colorScheme:'dark'});await page.setViewportSize({width:900,height:600});await t.shot('Ecarts-selection-sombre-900');
  assert(await page.evaluate(()=>{const m=document.getElementById('main');return m.scrollWidth<=m.clientWidth+1}),'Pas de défilement horizontal à 900 px');
  await page.emulateMedia({colorScheme:'light'});await page.setViewportSize({width:1366,height:768});

  // Un nouveau relevé change les numéros de ligne : l’ancienne sélection n’est plus rapprochée.
  await page.evaluate(()=>{wxSource.hosts(()=>{},true)});await t.answer('hosts',{ready:true,count:7});await t.apply();
  await answer(t,'open',null,await page.evaluate(()=>document.querySelector('#Annuaire .ad-gaps-view')?.dataset.key)||String(key));
  assert.match(await app.innerText(),/Le parc a été actualisé\. Cochez de nouveau les postes/);assert.equal(await app.locator('.eg-tiles').count(),0);

  // Coupée dans les réglages, ni bouton ni demande.
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['adGaps']}})));
  assert(await app.locator('[data-op=adGaps]').isHidden());assert(await app.locator('.ad-gaps').isHidden());
  assert.equal(await page.evaluate(()=>send('Studio',{module:'Annuaire',form:{op:'adGapsRead'}})),false);
  await page.evaluate(()=>show('Postes'));assert(await page.isHidden('#machineDirectory'));
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:[]}})));
  // Relevé vidé : la lecture de l’annuaire part avec lui.
  await page.evaluate(()=>{dispatchEvent(new Event('wxLogout'))});
  await t.end();

  // Dix mille fiches et trente mille ordinateurs, sans figer la page.
  const big=await start(browser,{hosts:Array.from({length:10000},(_,i)=>({name:'PC-'+i,fqdn:'pc-'+i+'.wxdemo.local',uuid:id(i),os:'Windows 11 Pro',reachable:'OK',status:'OK',version:'2.6.1',contact:new Date().toISOString(),inventory:new Date().toISOString()})),page:'Postes'});
  await big.page.evaluate(()=>show('Annuaire'));await answer(big,'open');
  const rows=Array.from({length:30000},(_,i)=>c(i+1,{id:id(i)})),data=reading({rows});
  await big.page.locator('#Annuaire [data-op=adGapsRead]').click();await big.waiting('adGapsRead');
  const spent=await big.page.evaluate(([html,data])=>{
   const q=natif.take('adGapsRead'),t=performance.now();
   natif.reply(q,{module:'Annuaire',revision:wxSource.current().revision,html,gaps:data});document.getElementById('Annuaire').offsetHeight;return performance.now()-t
  },[html(data.key),data]);
  assert.equal(await big.page.locator('#Annuaire .eg-tiles [data-kind=adOnly]').getAttribute('data-count'),'20001');
  const pick=await big.page.evaluate(()=>{const t=performance.now();document.querySelector('#Annuaire .eg-tiles [data-kind=adOnly]').click();document.getElementById('Annuaire').offsetHeight;return performance.now()-t});
  assert(await big.page.locator('#adGapsTable tbody tr').count()<200,'Seules les lignes visibles existent');
  assert(spent<1500&&pick<1500,'Rapprochement trop lent : '+Math.round(spent)+' ms, liste '+Math.round(pick)+' ms');
  await big.end();
  console.log('Écarts WAPT et annuaire · familles, deux valeurs, préparation sur la fiche relue, lectures incomplètes, sélection de Postes, réglage. 10 000 postes et 30 000 ordinateurs en '+Math.round(spent)+' ms, liste de 20 001 en '+Math.round(pick)+' ms.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
