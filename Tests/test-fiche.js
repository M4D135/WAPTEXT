'use strict';
// Fiche d’assistance. Parc, annuaire et presse-papiers simulés dans Chromium.
// La seule ressource chargée est la page HTML assemblée, sur une origine fictive.
const {chromium}=require('playwright');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');

function bridge(){
 const callbacks=[],server='https://wapt.exemple.invalid',user='Démo',stamp='28/12/2026 10:45:00';
 const accounts=[
  {id:'a',label:'Assistance',user:'LABO\\support',scopes:['remote']},
  {id:'b',label:'Annuaire',user:'LABO\\annuaire',scopes:['directory']}
 ];
 const hosts=Array.from({length:2843},(_,i)=>{
  const name='PC-LAB-'+String(i+1).padStart(4,'0'),site=['Centre','Est','Ouest','Nord','Sud'][i%5];
  return {name,fqdn:name.toLowerCase()+'.wxdemo.local',uuid:'00000000-0000-4000-8000-'+String(i).padStart(12,'0'),
   site,user:i<3?'LABO\\demo01':'LABO\\demo'+(i+20),ip:'192.0.2.'+(i%249+1),model:i%4?'Portable B':'Portable A',
   audit:'OK',ou:'OU='+site+',OU=Postes,DC=wxdemo,DC=local',os:'Windows 11 Pro',
   status:i%9===0?'TO-UPGRADE':'OK',version:'2.6.1',reachable:'OK',
   inventory:new Date(Date.now()-1800000-i*1000).toISOString(),contact:new Date(Date.now()-60000-i*1000).toISOString()}
 });
 hosts[9].uuid=hosts[10].uuid;
 hosts[11].uuid='';
 hosts[12].fqdn='alias.wxdemo.local';
 window.calls=[];window.scenario='normal';window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')callbacks.push(fn)},
  postMessage(q){
   const {action,op,target}=q;
   window.calls.push({action,op,target,...(action==='Copy'?{text:q.text}:{})});
   const send=(data,error='')=>setTimeout(()=>callbacks.forEach(fn=>fn({data:{action,data,ok:!error,error}})),12);
   if(action==='Init')return send({api:true,views:[],pins:[],page:'Parc',accounts,active:'a',message:'Données fictives.',target:'',local:'PC-LAB-0009'});
   if(action==='Api'&&['connect','probe','hosts'].includes(op))return send({server,user,stamp,...(op!=='probe'?{hosts}:{})});
   if(action==='SaveStyle'||action==='Copy')return send({});
   if(action!=='DirectoryCard')throw new Error('Commande imprévue '+action+' / '+op);
   if(Object.keys(q).sort().join(',')!=='action,rid,target')throw new Error('Paramètres inattendus pour l’annuaire.');
   const h=hosts.find(item=>item.fqdn===target||item.name===target);
   if(!h)throw new Error('Cible absente du parc fictif.');
   const data={Name:h.name,DNS:h.fqdn.toUpperCase(),OS:h.os,Enabled:true,Changed:'2026-12-27T13:32:00Z',
    DN:'CN='+h.name+','+h.ou,Partial:false,GroupsPartial:false,
    Groups:['Parc-Centre','Impression','Gestion-WAPT'].map(g=>'CN='+g+',OU=Groupes,DC=wxdemo,DC=local')};
   switch(window.scenario){
    case 'normal':break;
    case 'malformed':data.DNS='autre.wxdemo.local';break;
    case 'other-name':data.Name='AUTRE';break;
    case 'other-zone':data.DNS=h.name+'.exemple.invalid';break;
    case 'denied':return send({},'Lecture refusée sur cet objet.');
    case 'unknown':
     Object.assign(data,{Groups:[],Enabled:null,Partial:true,GroupsPartial:true});break;
    case 'diff':
     Object.assign(data,{Enabled:false,OS:'Windows 10',DN:'CN='+h.name+',OU=Sud,OU=Postes,DC=wxdemo,DC=local',Partial:true,GroupsPartial:true});
     data.Groups.push(data.Groups[0],'CN=<b id="fcUnsafe">Texte</b>,OU=Groupes,DC=wxdemo,DC=local');break;
    case 'late':window.lateCard=()=>send(data);return;
    default:throw new Error('Scénario inconnu')
   }
   send(data)
  }
 }
}
(async()=>{
 const html=fs.readFileSync(path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1600,height:1060},locale:'fr-FR'});
  const faults=[];
  page.on('pageerror',err=>{faults.push(err.message);console.error(err.message)});
  page.setDefaultTimeout(5000);
  await page.addInitScript(bridge);
  const url='https://waptext.invalid/index.html';
  await page.route('**/*',r=>{
   if(r.request().url()===url)return r.fulfill({contentType:'text/html; charset=utf-8',body:html});
   faults.push('Requête imprévue '+r.request().url());return r.abort()
  });
  const click=q=>page.locator(q).click();
  const ready=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  const run=async q=>{await click(q);await ready()};
  const txt=q=>page.locator(q).innerText();
  const adCalls=()=>page.evaluate(()=>window.calls.filter(q=>q.action==='DirectoryCard').length);
  const last=()=>page.evaluate(()=>window.calls.at(-1));
  const read=async scenario=>{
   const n=await adCalls();
   await page.evaluate(s=>window.scenario=s,scenario);
   await run('#fcRead');assert.equal(await adCalls(),n+1);
   assert.equal((await last()).target,await page.inputValue('#target'))
  };
  const screen=async name=>{
   if(!process.env.WX_SCREENS)return;
   await page.screenshot({path:path.join(process.env.WX_SCREENS,name+'.png'),animations:'disabled'})
  };
  const openFirst=()=>click('#machineTable tbody button[title="pc-lab-0001.wxdemo.local"]');
  await page.goto(url);
  await page.waitForFunction(()=>window.calls.some(q=>q.op==='probe'));await ready();
  await click('#dash-refresh');await page.fill('#apiUser','demo');await page.fill('#apiPass','Test-fictif');await run('#apiSubmit');
  await page.waitForSelector('.db-grid:visible');
  await click('nav [data-go="Postes"]');await openFirst();
  assert.equal(await page.inputValue('#target'),'pc-lab-0001.wxdemo.local');
  assert.equal(await txt('#title'),'PC-LAB-0001');
  assert.match(await txt('#fcWatch'),/À vérifier\s+État WAPT · À mettre à jour\s+Relevé WAPT/);
  assert.match(await txt('#fcCompare'),/non lue/);
  assert.equal(await adCalls(),0);
  await screen('Assistance');
  await click('#fcTabAnnuaire');
  assert(await page.isVisible('#fcAnnuaire #accessBar'));
  assert.equal(await page.inputValue('#accessSelect'),'b');
  assert(await page.isHidden('#fcDirectoryResult'));
  assert.equal(await adCalls(),0,'Aucune consultation AD automatique');
  await read('normal');
  assert.match(await txt('#fcDiff'),/DNS concordant.*Unité concordante/);
  assert.equal(await page.locator('#fcDiff.attention').count(),0);
  assert.equal(await page.locator('#fcGroups div').count(),3);
  assert.match(await txt('#fcDirectoryResult'),/Activé/);
  await page.setViewportSize({width:1600,height:1196});
  await screen('Fiche-AD');
  await page.fill('#fcGroupSearch','imPRESS');
  assert.equal(await page.locator('#fcGroups div').count(),1);
  assert.match(await txt('#fcGroups'),/Impression/);
  await page.fill('#fcGroupSearch','aucun-groupe');assert(await page.isHidden('#fcGroups'));
  await page.fill('#fcGroupSearch','');assert.equal(await adCalls(),1);
  await click('#fcTicket');
  const note=await page.textContent('#tkNote');
  assert.match(note,/^WAPT · relevé du \d\d\/\d\d\/\d{4} \d\d:\d\d\n/);assert.match(note,/Compte ordinateur · actif/);assert.match(note,/Service WAPT · non lu/);
  const privateData=/LABO|demo01|192\.0\.2|00000000-0000|wxdemo|CN=|OU=|Impression|Gestion-WAPT/i;
  assert.doesNotMatch(note,privateData);assert.doesNotMatch(note,/pc-lab/i);
  assert.equal(await page.locator('#tkChoices input:checked').count(),0,'Rien de coché au départ');
  await run('#tkCopy');assert.equal((await last()).action,'Copy');assert.equal((await last()).text,note);
  await page.check('#tkWith-name');
  const named=await page.textContent('#tkNote');assert.match(named,/Poste · pc-lab-0001/);assert.doesNotMatch(named.replace('pc-lab-0001.wxdemo.local',''),privateData);
  await run('#tkCopy');assert.equal((await last()).text,named);
  await click('#tkClose');
  await click('#fcTabAnnuaire');
  for(const scenario of ['malformed','other-name','other-zone']){
   await read(scenario);assert(await page.isHidden('#fcDirectoryResult'));
   assert.match(await txt('#fcMessage'),/diffère/);assert.equal(await page.locator('#fcGroups div').count(),0)
  }
  await read('denied');assert(await page.isHidden('#fcDirectoryResult'));assert.match(await txt('#fcMessage'),/refusée/);
  await read('unknown');assert.match(await txt('#fcDirectoryResult'),/Aucun groupe renvoyé/);
  assert.match(await txt('#fcDirectoryResult'),/COMPTE ORDINATEUR\s+–/i);
  await read('diff');
  assert.match(await txt('#fcDiff.attention'),/Unités différentes.*Compte ordinateur désactivé.*Libellés système différents/);
  assert.match(await txt('#fcMessage'),/Lecture partielle/);assert.match(await txt('#fcDirectoryResult'),/Liste partielle/);
  assert.equal(await page.locator('#fcGroups div').count(),4,'Déduplication des DN');
  assert.equal(await page.locator('#fcUnsafe').count(),0);
  assert.match(await txt('#fcGroups'),/<b id="fcUnsafe">Texte<\/b>/);
  await page.fill('#target','pc-lab-0002.wxdemo.local');
  assert(await page.isHidden('#fcDirectoryResult'));assert.equal(await page.locator('#fcGroups div').count(),0);
  await click('#fcTicket');assert.equal(await page.locator('#tkChoices input:checked').count(),0,'Un choix ne passe pas au ticket suivant');
  assert.match(await page.textContent('#tkNote'),/Annuaire · non lu/);assert.doesNotMatch(await page.textContent('#tkNote'),/PC-LAB-0001|CN=/i);await click('#tkClose');
  // Reproduire une réponse tardive lors du remplacement de la cible.
  await page.evaluate(()=>window.scenario='late');await click('#fcRead');
  await page.waitForFunction(()=>!!window.lateCard);
  await page.evaluate(()=>{
   const input=document.getElementById('target');input.value='pc-lab-0003.wxdemo.local';
   input.dispatchEvent(new Event('input',{bubbles:true}));window.lateCard()
  });
  await ready();assert(await page.isHidden('#fcDirectoryResult'));assert.equal(await txt('#title'),'PC-LAB-0003');
  const before=await adCalls();
  for(const target of ['pc-lab-0009.wxdemo.local','pc-lab-0010.wxdemo.local','pc-lab-0012.wxdemo.local','PC-LAB-0013','inconnu.wxdemo.local','']){
   await page.fill('#target',target);assert(await page.isDisabled('#fcRead'),'Refuser une fiche ambiguë ou locale '+target)
  }
  await page.fill('#target','pc-lab-0001.wxdemo.local');
  for(const [key,n] of [['user',3],['model',711]]){
   await click('#fcTabResume');
   await click('#fcLinks [data-link="'+key+'"]');
   assert(await page.isVisible('#Postes'));
   assert.equal(Number(await page.getAttribute('#machineCount','data-count')),n);
   assert.equal(await page.getAttribute('#machineSelected','data-count'),'0');
   assert.equal(await page.locator('#machineTable input:checked').count(),0);
   assert.equal(await page.evaluate(()=>window.wxGetSelection().length),0);
   await openFirst()
  }
  assert.equal(await adCalls(),before,'Pas de requête annuaire en changeant de poste ou de périmètre');
  assert.deepEqual(faults,[]);
  console.log('Fiche assistance OK · lecture AD sur demande, profils, identité, groupes, invalidation, note et rapprochement sans sélection.')
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
