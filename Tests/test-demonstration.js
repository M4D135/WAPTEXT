'use strict';
// Parc fictif, deux fenêtres indépendantes. Le contrôle du vrai pont figure
// dans controller/demonstration.rs, le navigateur ne dispose d’aucun serveur.
const assert=require('node:assert/strict'),{chromium}=require('playwright'),{start}=require('./natif-lectures.js');
const go=require('./navigation.js');
const parc={
 server:'https://formation.example.invalid',user:'formation',revision:1,
 hosts:Array.from({length:2844},(_,i)=>({
  name:'PC-DEMO-'+(i+1),fqdn:'pc-demo-'+(i+1)+'.example.invalid',uuid:'00000000-0000-4000-8000-'+String(i+1).padStart(12,'0'),
  user:'demo-'+String(i+1).padStart(4,'0'),extension:String(5001+i),reachable:true,status:'TO-UPGRADE',
  version:'2.6.1',site:'VA',ou:'OU=VA,DC=example,DC=invalid',audit:'OK',os:'Windows 11'
 })),eligibility:Array(2844).fill('ready')
};

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME});
 try{
  const reglages=async disabled=>{
   const t=await start(browser,{connect:false,style:{disabled},init:{api:false}});
   await t.page.evaluate(()=>show('Reglages'));
   await t.answer('Studio',{module:'Reglages',html:'<p>Transferts</p>'});
   return t
  };
  let t=await reglages(['demonstration']);
  assert(await t.page.locator('#wxDemoStart').isHidden());
  assert.equal(await t.page.evaluate(()=>send('Demonstration',{approved:true})),false);
  assert.equal((await t.calls('Demonstration')).length,0);await t.end();
  t=await reglages([]);
  await t.click('#wxDemoOpen');await t.click('#cancelConfirm');
  assert.equal((await t.calls('Demonstration')).length,0);
  await t.click('#wxDemoOpen');await t.click('#approve');
  assert.equal((await t.calls('Demonstration'))[0].approved,true);await t.end();

  const ouvrir=async lecture=>start(browser,{connect:false,page:'Postes',viewport:{width:1024,height:690},
   init:{api:false,style:{readOnly:lecture},exercice:{parc,vagues:true,telephone:!lecture,miseAJour:!lecture}}});
  t=await ouvrir(false);
  const {page}=t;
  assert.equal(await page.evaluate(()=>wxPostes.visible().length),2844);
  const bandeau=async()=>{
   assert(await page.locator('#wxDemoBanner').isVisible());
   assert.match(await t.text('#wxDemoBanner'),/Données fictives, rien ne part/);
   assert(await page.locator('#apiOpen').isHidden())
  };
  await bandeau();
  await t.click('#Postes details:has-text("Exercices guidés") summary');
  assert.equal(await page.locator('#Postes details:has-text("Exercices guidés") li').count(),6);
  await page.locator('#machineTable tbody input[type=checkbox]').first().check();
  await t.click('#openLots');await bandeau();
  assert.equal(await t.on(),'Lots');
  await t.click('#waveBuild');await t.waiting('Waves');
  const indices=(await t.calls('Waves'))[0].indices;
  assert.equal(indices.length,1);
  await t.answer('Waves',{revision:1,excluded:[],offline:[],waves:[{title:'Pilote',indices,online:1,sites:1}],total:1});
  assert.equal(await t.text('#wavePlan > strong'),'1 vague · 1 poste retenu sur 1');
  assert.equal(await t.text('#waveNumber option:checked'),'Pilote · 1 poste');
  assert.equal(await t.text('#wavePlan summary'),'1 joignable · 1 site · Voir les postes de la vague');
  await t.click('#wxDemoUpgrade');await t.waiting('miseAJour');
  await t.asked('Exercice',{challenge:'1'});assert.equal((await t.decide(false)).approved,false);
  await t.answer('miseAJour',null,{ok:false,error:'Simulation annulée.'});
  await go(page,'Annuaire');await bandeau();
  const edit=page.getByRole('button',{name:'Modifier le téléphone de demo-0001'});
  await edit.click();await page.fill('#wxDemoPhone','4242');await t.click('#wxDemoReview');
  const v=await t.asked('Exercice',{challenge:'demo-0001',changes:[{label:'Téléphone',before:'5001',after:'4242'}]});
  assert.equal(v.extension,'4242');assert.equal(v.compte,'demo-0001');
  assert.match(await t.text('#confirmFacts'),/5001.*4242/);
  assert.equal((await t.decide(true,'demo-0001')).challenge,'demo-0001');
  await t.answer('telephone',{message:'Numéro relu.',revision:2});
  const nouveau=structuredClone(parc);nouveau.hosts[0].extension='4242';nouveau.revision=2;
  await t.answer('RelireExercice',nouveau);
  await page.waitForFunction(()=>wxSource.current().revision===2);
  assert.match(await edit.locator('xpath=ancestor::tr').innerText(),/4242/);
  await t.shot('demonstration-annuaire');
  const essais=await page.evaluate(()=>[
   send('Api',{op:'connect'}),send('Admin',{op:'Deploy'}),send('Studio',{module:'Annuaire',form:{op:'open'}}),
   send('LiveHardware'),send('Notes',{op:'set'}),send('OpenMaster'),send('Api',{op:'hosts'}),wxSaveStyle({theme:'dark'})
  ]);
  assert(essais.every(ok=>ok===false));
  for(const name of ['Api','SaveStyle','LastView','Studio','Admin','LiveHardware','Notes','OpenMaster'])assert.equal((await t.calls(name)).length,0);
  await t.click('#wxDemoExit');await t.click('#approve');await t.waiting('QuitterExercice');await t.end();

  t=await ouvrir(true);
  assert.equal(await t.page.evaluate(()=>wxSource.current().hosts[0].extension),'5001');
  await go(t.page,'Annuaire');
  assert.equal(await t.page.getByRole('button',{name:/Modifier le téléphone/}).count(),0);
  assert.equal(await t.page.evaluate(()=>send('Exercice',{op:'telephone'})),false);
  assert.equal((await t.calls('Exercice')).length,0);await t.end();
  console.log('Démonstration · séparation des fenêtres, refus, sélection, vagues, annulation et relecture.')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
