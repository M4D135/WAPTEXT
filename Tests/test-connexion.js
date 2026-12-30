'use strict';
const {chromium}=require('playwright'),fs=require('fs'),path=require('path'),assert=require('assert').strict;
const go=require('./navigation');
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try {
 const p=await browser.newPage({viewport:{width:1326,height:903},locale:'fr-FR'});
 const issues=[]; p.on('pageerror',e=>{issues.push(String(e));console.error(e)});
 const html=fs.readFileSync(path.join(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf-8');
 await p.addInitScript(()=>{
   let handlers=[];
   const server='https://wapt.exemple.invalid',windowsUser='technicien-test',certificate='C:\\Profil\\waptconsole\\ca-bundle.crt';
   let source='Console WAPT';
   const hosts=Array.from({length:2000},(_,i)=>({name:'POSTE-'+i,uuid:'UUID-'+i,fqdn:'poste-'+i+'.exemple.invalid',status:'OK'}));
   window.calls=[];window.deny=false;window.block=false;
   window.chrome=window.chrome||{};
   window.chrome.webview={
     addEventListener(event,fn){if(event==='message')handlers.push(fn)},
     postMessage(v){
       const {action,op}=v; window.calls.push(structuredClone(v));
       let ok=true,error='',data={};
       if(action==='Init')data={api:true,engine:'Rust test',page:'Parc',connection:{server,source,certificate,windowsUser}};
       if(action==='Api'){
         // Le contrôleur relit la fiche du profil à chaque détection.
         data={server,windowsUser,savedUser:'memorise',source,certificate,...window.changed};
         if(op==='probe'&&window.block){ok=false;error='Certificat public indisponible.'}
         if(op==='connect'&&window.deny){ok=false;error='SSO refusé.'}
         if(op==='connect'&&!window.deny)data={server,user:v.user,hosts};
       }
       if(action==='Console'&&window.expired){
         setTimeout(()=>handlers.forEach(fn=>fn({data:{action,ok:false,closed:true,
           error:'Le profil ou le certificat HTTPS a changé. Reconnectez-vous.'}})),22);
         return
       }
       if(action==='Admin'){
         if(op==='Acl'){
           setTimeout(()=>handlers.forEach(fn=>fn({data:{action,ok:false,closed:true,data:{},
             error:'Le profil ou le certificat HTTPS a changé. Reconnectez-vous.'}})),22);
           return
         }
         if(op==='DiscoverTLS')data={server,certificate,source,windowsUser};
         if(op==='Certificate')data={certificate:'C:\\Profil\\autorite.crt'};
         if(op==='PersonalCertificate')data={personal:'\\\\fichiers\\equipe test\\Équipe.crt',personalRemote:true};
         if(op==='CheckPersonal')data={message:'Certificat accessible.'};
         if(op==='LogsRead')data={text:'kerberos denied 345 ms code 401'};
         if(op==='LogsExport')data={path:'C:\\Exemple\\WAPTEXT-test.txt'};
         if(op==='LogsFolder')data={message:'Dossier ouvert.'};
         if(op==='SetupTLS'){window.block=false;source='Profil WAPTEXT';data={server:v.server,certificate:v.certificate,personal:v.personal,personalRemote:true,source,windowsUser}}
       }
       setTimeout(()=>handlers.forEach(fn=>fn({data:{action,ok,error,data}})),22);
     }
   };
 });
 await p.route('**/*',r=>{if(r.request().url()==='https://waptext.invalid/index.html')return r.fulfill({contentType:'text/html; charset=utf-8',body:html});issues.push(r.request().url());r.abort()});
 p.setDefaultTimeout(4800);
 await p.goto('https://waptext.invalid/index.html');
 const click=s=>p.locator(s).first().click(), ready=()=>p.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
 await p.waitForFunction(()=>window.calls.some(v=>v.op==='probe'));await ready();
 assert.equal(await p.evaluate(()=>window.calls.filter(v=>v.op==='connect').length),0);
 await click('#apiOpen');
 assert.equal(await p.inputValue('#apiUser'),'technicien-test');
 assert.equal(await p.isVisible('#apiPass'),false);
 assert.equal(await p.textContent('#apiServer'),'https://wapt.exemple.invalid');
 if(process.env.WX_SCREENS)await p.screenshot({path:path.join(process.env.WX_SCREENS,'connexion.png')});
 await click('#apiManual');await p.fill('#apiPass','factice');await p.fill('#apiOtp','123456');await click('#apiSso');
 assert.equal(await p.inputValue('#apiPass'),'');assert.equal(await p.inputValue('#apiOtp'),'');
 await click('#apiSubmit');await ready();
 const login=await p.evaluate(()=>window.calls.find(v=>v.op==='connect'));
 assert.equal(login.sso,true);assert.equal(login.user,'technicien-test');
 for(const k of ['password','remember','saved','otp'])assert(!Object.hasOwn(login,k));
 assert.equal(await p.locator('[data-scope=all] strong').getAttribute('data-count'),'2000');
 await click('nav [data-go="Postes"]');
 await p.locator('#machines tbody input[type=checkbox]').first().check();
 assert.equal(await p.evaluate(()=>wxAdmin.targets().length),1);
 await click('#machines button:has-text("Déployer")');assert(await p.isVisible('#deploiement'));
 await click('#apiOpen');await click('#apiLogout');await ready();
 assert.equal(await p.evaluate(()=>wxAdmin.targets().length),0);
 await p.evaluate(()=>window.block=true);
 await click('#apiOpen');await ready();await p.waitForSelector('#tlsServer');
 assert.equal(await p.textContent('#apiMsg'),'Certificat public indisponible.');
 await click('#tlsDefault');assert.equal(await p.inputValue('#tlsCert'),'');
 await click('#tlsDiscover');await ready();assert((await p.inputValue('#tlsCert')).endsWith('ca-bundle.crt'));
 await click('#tlsPick');await ready(); assert.equal(await p.inputValue('#tlsCert'),'C:\\Profil\\autorite.crt');
 await click('#personalPick');await ready();assert.equal(await p.inputValue('#tlsPersonal'),'\\\\fichiers\\equipe test\\Équipe.crt');
 await click('#personalCheck');await ready();assert.equal(await p.textContent('#personalState'),'Certificat accessible.');
 await p.fill('#tlsServer','wapt.exemple.invalid');
 if(process.env.WX_SCREENS)await p.screenshot({path:path.join(process.env.WX_SCREENS,'profil.png')});
 await click('#tlsSave');await ready();await p.waitForSelector('#apiSubmit');
 assert.equal(await p.evaluate(()=>window.calls.find(v=>v.op==='SetupTLS').server),'https://wapt.exemple.invalid');
 assert.equal(await p.evaluate(()=>window.calls.find(v=>v.op==='SetupTLS').personal),'\\\\fichiers\\equipe test\\Équipe.crt');
 await click('#tlsSettings summary');await click('#personalCheck');await ready();assert.equal(await p.textContent('#personalState'),'Certificat accessible.');
 await click('#tlsSettings summary');
 await p.evaluate(()=>window.deny=true);
 await click('#apiSubmit');await ready();assert.equal(await p.textContent('#apiMsg'),'SSO refusé.');
 assert.equal(await p.evaluate(()=>window.calls.filter(v=>v.op==='connect').length),2);
 assert.equal(await p.evaluate(()=>window.calls.some(v=>v.op==='connect'&&!v.sso)),false);
 await click('#logPane summary');
 await click('#logRead');await ready();assert.match(await p.inputValue('#logsText'),/401/);
 await click('#logExport');await ready();assert.match(await p.textContent('#logsHint'),/WAPTEXT-test.txt/);
 if(process.env.WX_SCREENS)await p.screenshot({path:path.join(process.env.WX_SCREENS,'diagnostic.png')});
 await click('#logFolder');await ready();assert.equal(await p.textContent('#logsHint'),'Dossier ouvert.');
 await click('#logPane summary');
 await p.evaluate(()=>window.deny=false);await click('#apiManual');
 await p.fill('#apiUser','autre');await p.fill('#apiPass','fictif');
 await click('#apiSubmit');await ready();
 assert.equal(await p.textContent('#apiBadge'),'WAPT connecté');
 assert.equal((await p.evaluate(()=>window.calls.filter(v=>v.op==='connect').at(-1))).user,'autre');
 // Une autre fenêtre a enregistré un autre serveur. La première action refusée ferme la session.
 await p.evaluate(()=>{
   window.changed={server:'https://beta.exemple.invalid',certificate:'C:\\Profil\\serveur-1.pem',certificateImported:true};
   wxAdmin.call('Acl')
 });await ready();
 assert.equal(await p.textContent('#apiBadge'),'Connexion WAPT');
 assert.equal(await p.evaluate(()=>wxSource.current()),null);
 assert.match(await p.textContent('#status'),/Reconnectez-vous/);
 // La détection suivante affiche le profil relu et garde le mode de connexion choisi.
 await click('#apiOpen');await ready();
 assert.equal(await p.textContent('#apiServer'),'https://beta.exemple.invalid');
 assert.equal(await p.inputValue('#tlsServer'),'https://beta.exemple.invalid');
 assert.equal(await p.inputValue('#tlsCert'),'C:\\Profil\\serveur-1.pem','Certificat de l’ancien profil');
 assert.match(await p.textContent('#apiSource'),/^Profil WAPTEXT.*CA réseau importée/);
 assert.equal(await p.getAttribute('#apiManual','aria-pressed'),'true');
 // La même fermeture vaut hors Administration, par exemple depuis la console.
 await p.fill('#apiUser','autre');await p.fill('#apiPass','fictif');await click('#apiSubmit');await ready();
 assert.equal(await p.textContent('#apiBadge'),'WAPT connecté');
 await go(p,'Console');await ready();await p.evaluate(()=>window.expired=true);
 await p.fill('#consoleLine','hosts.count');await p.press('#consoleLine','Enter');await ready();
 await p.waitForFunction(()=>!window.wxSource.current(),null,{timeout:1500}).catch(()=>{});
 assert.equal(await p.textContent('#apiBadge'),'Connexion WAPT','Console affichée connectée après la fermeture');
 assert.match(await p.textContent('#status'),/Reconnectez-vous/);
 assert.deepEqual(issues,[]);
 console.log('Connexion · session Windows explicite, 2 000 postes, sélection, déconnexion, réparation CA, refus SSO sans repli, mode manuel et profil changé ailleurs OK.');
 } finally {await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});

