'use strict';
// Un texte collé plus long que son champ est refusé en entier, avec un message
// visible là où l’opérateur travaille. Seul, le navigateur en garderait le début.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium}=require('playwright');
const goToPage=require('./navigation');

function pont(vue){
 const suivis=[],server='https://wapt.example.invalid',windowsUser='demo';
 const repondre=(action,data={})=>setTimeout(()=>suivis.forEach(run=>run({data:{action,data,ok:true}})),5);
 window.envois=[];window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(type,run){if(type==='message')suivis.push(run)},
  postMessage(v){
   envois.push(v.action);
   if(v.action==='Init')return repondre('Init',{api:true,page:'Annuaire',accounts:[],active:'',local:'PC-LOCAL',target:'',connection:{server,windowsUser}});
   if(v.action==='Api')return repondre('Api',{server,windowsUser});
   if(v.action==='Studio')return repondre('Studio',{...vue,revision:v.revision});
   repondre(v.action)
  }
 }
}

(async()=>{
 const html=fs.readFileSync(path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const vue=JSON.parse(fs.readFileSync(path.join(__dirname,'arbre-ad.json'),'utf8')).root;
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  const context=await browser.newContext({viewport:{width:1366,height:900},locale:'fr-FR',permissions:['clipboard-read','clipboard-write']});
  const page=await context.newPage(),erreurs=[];
  page.setDefaultTimeout(5000);
  page.on('pageerror',e=>erreurs.push(e.message));
  await page.addInitScript(pont,vue);
  const url='https://waptext.invalid/index.html';
  await page.route('**/*',r=>r.request().url()===url?r.fulfill({contentType:'text/html; charset=utf-8',body:html}):r.abort());
  await page.goto(url);
  const pret=()=>page.waitForFunction(()=>envois.length&&window.wxBusy&&!wxBusy());
  await pret();
  const coller=async(champ,texte)=>{
   await page.evaluate(texte=>navigator.clipboard.writeText(texte),texte);
   await champ.focus();await page.keyboard.press('ControlOrMeta+V')
  };
  const phrase=(taille,limite)=>taille+' caractères avec cet ajout, '+limite+' au maximum. Rien n’a été inséré.';
  // Le message doit se lire dans la zone où l’on colle, sans rien fermer.
  const refuse=async(champ,limite,zone)=>{
   const avant=await champ.inputValue();
   await champ.selectText();
   await coller(champ,'x'.repeat(limite+1));
   assert.equal(await champ.inputValue(),avant);
   await zone.getByText(phrase(limite+1,limite)).filter({visible:true}).first().waitFor()
  };
  const pied=page.locator('#footer');

  // Une zone de texte garde ses retours à la ligne et refuse le surplus.
  const filtre=page.locator('#Annuaire textarea[name=ldap]');
  await filtre.evaluate(n=>{for(let p=n.parentElement;p;p=p.parentElement)if(p.matches('details'))p.open=true});
  await coller(filtre,'(name=PC-*)\n(name=GG-*)\n');
  assert.equal(await filtre.inputValue(),'(name=PC-*)\n(name=GG-*)\n');
  await refuse(filtre,1024,pied);
  // Une fin de ligne Windows occupe une seule position dans le champ.
  const lignes=Array(32).fill('(name=PC-ESSAI-0000000000000000)').map(l=>l.slice(0,31));
  await filtre.fill('');await coller(filtre,lignes.join('\r\n'));
  assert.equal((await filtre.inputValue()).length,32*32-1);

  // Un texte glissé vers un champ trop court reste dans son champ d’origine.
  const glisser=async(de,vers)=>{
   await de.selectText();
   const a=await de.boundingBox(),b=await vers.boundingBox();
   await page.mouse.move(a.x+30,a.y+a.height/2);await page.mouse.down();
   // Sur Mac, un texte ne part qu’après un court appui.
   await page.waitForTimeout(300);
   await page.mouse.move(a.x+50,a.y+a.height/2,{steps:4});
   await page.mouse.move(b.x+20,b.y+b.height/2,{steps:8});await page.mouse.up()
  };
  const recherche=page.locator('#Annuaire .ad-query input[name=query]').first();
  const nouveau=page.locator('#Annuaire input[name=name][maxlength="64"]').first();
  await nouveau.evaluate(n=>{for(let p=n.parentElement;p;p=p.parentElement)if(p.matches('details'))p.open=true});
  // Les deux champs doivent être visibles ensemble pendant le geste.
  await page.setViewportSize({width:1366,height:2400});
  const long='CN=Service Informatique,OU=Démo '.repeat(3).trim();
  await recherche.fill(long);await nouveau.fill('Avant');
  await glisser(recherche,nouveau);
  assert.equal(await recherche.inputValue(),long);
  assert.equal(await nouveau.inputValue(),'Avant');
  await pied.getByText(phrase(long.length+5,64)).waitFor();
  await recherche.fill('Accueil');await nouveau.fill('');
  await glisser(recherche,nouveau);
  assert.equal(await nouveau.inputValue(),'Accueil');assert.equal(await recherche.inputValue(),'');
  // Déplacer un mot dans son propre champ reste permis, même plein.
  await nouveau.fill('a'.repeat(60)+' fin');
  await nouveau.evaluate(n=>n.setSelectionRange(61,64));
  assert.equal(await nouveau.evaluate(n=>{
   const data=new DataTransfer();data.setData('text/plain','fin');
   n.dispatchEvent(new DragEvent('dragstart',{bubbles:true,dataTransfer:data}));
   const permis=n.dispatchEvent(new DragEvent('drop',{bubbles:true,cancelable:true,dataTransfer:data}));
   n.dispatchEvent(new DragEvent('dragend',{bubbles:true}));return permis
  }),true);
  await page.setViewportSize({width:1366,height:900});

  // Un code de deux lettres, avec ou sans fin de ligne, puis remplacé.
  await goToPage(page,'Renommer');
  const site=page.locator('#site');
  await coller(site,'AA\r\n');assert.equal(await site.inputValue(),'AA');
  await refuse(site,2,pied);
  await site.selectText();await coller(site,'BB');assert.equal(await site.inputValue(),'BB');
  // Le refus précédent ne concerne plus le champ. Son message disparaît comme dans une fenêtre.
  assert.equal(await pied.getByText('Rien n’a été inséré').count(),0,'Refus encore affiché après un collage accepté');
  // Sous Windows, un double-clic prend aussi l’espace qui suit le mot. Il ne compte pas dans la limite.
  for(const fin of [' ','\t',' \r\n','\u00a0']){
   await site.fill('');await coller(site,'AA'+fin);assert.equal(await site.inputValue(),'AA',JSON.stringify(fin))
  }
  await page.locator('#manualMode').click();
  const nom=page.locator('#newName');
  await coller(nom,'P990001AA808001 ');assert.equal(await nom.inputValue(),'P990001AA808001');
  // Un espace en tête décale le nom. Le dernier caractère serait perdu sans rien dire.
  await nom.fill('');await coller(nom,' P990001AA808001');assert.equal(await nom.inputValue(),'');
  await page.locator('#autoMode').click();await site.fill('BB');
  await site.evaluate(n=>n.setSelectionRange(1,2));await coller(site,'C');assert.equal(await site.inputValue(),'BC');
  // Déposer un texte suit la même règle que le coller.
  assert.deepEqual(await site.evaluate(n=>['A','ABC'].map(data=>{
   n.select();return n.dispatchEvent(new InputEvent('beforeinput',{inputType:'insertFromDrop',data,bubbles:true,cancelable:true}))
  })),[true,false]);
  // La frappe et les champs sans limite ne sont jamais concernés.
  await site.fill('');await site.pressSequentially('XYZ');assert.equal(await site.inputValue(),'XY');

  // Dans une fenêtre, le pied de page est masqué. Le message y est donc répété.
  await page.locator('#apiOpen').click();
  const api=page.locator('#apiDialog');
  await page.locator('#apiManual').click();
  await refuse(page.locator('#apiOtp'),32,api);
  if(process.env.WX_SCREENS)await page.screenshot({path:path.join(process.env.WX_SCREENS,'Collage-connexion.png')});
  const secret=page.locator('#apiPass');
  await coller(secret,'s'.repeat(500));assert.equal((await secret.inputValue()).length,500);
  await page.locator('#closeApi').click();

  await goToPage(page,'Annuaire');
  await page.locator('#accessLogin').click();
  const acces=page.locator('#accessDialog');
  await refuse(page.locator('#accessUser'),255,acces);
  await acces.locator('#accessUser').fill('DEMO\\essai');
  assert.equal(await acces.getByText('Rien n’a été inséré').filter({visible:true}).count(),0);
  await page.locator('#accessCancel').click();

  // La fenêtre des profils n’a pas de zone d’état. Le message suit le champ.
  await goToPage(page,'Compte');
  await page.locator('#addProfile').click();
  const profil=page.locator('#accountDialog');
  await refuse(page.locator('#accountLabel'),100,profil);
  // Fermer la fenêtre efface le message. Une réouverture repart à blanc.
  await page.keyboard.press('Escape');
  await page.locator('#addProfile').click();
  assert.equal(await profil.getByText('Rien n’a été inséré').count(),0);

  assert.deepEqual(erreurs,[]);
  console.log('Collage trop long · refus entier et message visible dans la page, une zone de texte et trois fenêtres.')
 }finally{await browser.close()}
})().catch(error=>{console.error(error);process.exit(1)});
