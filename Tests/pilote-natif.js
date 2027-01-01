'use strict';
// Ce que partagent les recettes au clic : la page livrée, le contrôleur Rust dans
// un processus d’essai et les gestes de l’opérateur. Seuls l’annuaire, le serveur
// WAPT et Windows sont fictifs. Aucun port ne s’ouvre et rien ne quitte ce poste.
const {spawn,spawnSync}=require('node:child_process');
const fs=require('node:fs'),os=require('node:os'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium}=require('playwright');
const RUST=path.resolve(__dirname,'../Rust');

function source(){
 const packed=path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html');
 if(!process.env.WX_DEV&&!process.env.WX_DEV_ROOT&&fs.existsSync(packed))return fs.readFileSync(packed,'utf8');
 const read=file=>fs.readFileSync(path.join(process.env.WX_DEV_ROOT||RUST,file),'utf8');
 const manifest=read('src/bin/assembler.rs').match(/const MODULES:[^=]+=\s*&\[([\s\S]*?)\];/)[1];
 const scripts=[...manifest.matchAll(/"([a-z0-9_-]+)"/g)].map(m=>read('interface/'+m[1]+'.js')).join('\n');
 return read('interface/index.html').replace('/* NAVIGATION */',()=>read('interface/nav.css')).replace('</body>',()=>'<script>'+scripts+'</script></body>');
}

// Le programme d’essai de cargo test. WX_BANC donne son chemin, ou le fichier
// des messages JSON de cargo quand la compilation a eu lieu dans une autre étape.
function programme(){
 const donne=process.env.WX_BANC;let messages;
 // La CI compile dans une autre étape, avec les variables de Visual Studio.
 assert(donne||!process.env.CI,'WX_BANC absent. Transmettre le programme compilé par l’étape Rust.');
 if(donne&&!donne.endsWith('.json'))return donne;
 if(donne)messages=fs.readFileSync(donne,'utf8');
 else{
  const run=spawnSync('cargo',['test','--locked','--lib','--no-run','--message-format=json'],{cwd:RUST,encoding:'utf8',maxBuffer:1<<28,stdio:['ignore','pipe','inherit']});
  assert.equal(run.status,0,'Programme d’essai Rust indisponible. Lancez d’abord cargo test --locked.');
  messages=run.stdout
 }
 return messages.split('\n').filter(Boolean).map(line=>JSON.parse(line)).filter(m=>m.executable&&m.profile?.test&&m.target.kind.includes('lib')).at(-1).executable
}

// Lancé sans cargo, le programme trouve le chargeur WebView2 dans le dossier livré.
const CHEMIN=[path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT'),process.env.PATH].join(path.delimiter);

function pilote(bin,env){
 const child=spawn(bin,['directory::banc::pilote::piloter','--ignored','--exact','--nocapture'],{env:{...process.env,PATH:CHEMIN,...env}});
 const attentes=[],journal=[];let vue=()=>{},reste='',arrete=null;
 child.stdout.setEncoding('utf8').on('data',texte=>{
  const lignes=(reste+texte).split('\n');reste=lignes.pop();
  for(const ligne of lignes){
   if(ligne.startsWith('@vue '))vue(ligne.slice(5));
   else if(ligne.startsWith('@banc '))attentes.shift().resolve(JSON.parse(ligne.slice(6)))
  }
 });
 child.stderr.setEncoding('utf8').on('data',texte=>journal.push(texte));
 const fini=new Promise(resolve=>child.on('exit',code=>{
  arrete=new Error('Pilote arrêté. '+journal.join(''));attentes.forEach(a=>a.reject(arrete));resolve(code)
 }));
 // Un ordre écrit après l’arrêt échoue avec la cause de cet arrêt, pas avec celle du tube.
 child.stdin.on('error',()=>{});
 return {
  vers:texte=>child.stdin.write('@vue '+texte+'\n'),
  ecoute:run=>{vue=run},
  ordre:demande=>new Promise((resolve,reject)=>{if(arrete)return reject(arrete);attentes.push({resolve,reject});child.stdin.write('@banc '+JSON.stringify(demande)+'\n')}),
  async fin(){child.stdin.end();assert.equal(await fini,0,journal.join(''))},
  async tuer(){child.kill();await fini}
 }
}
const pont=()=>{
 const suivis=[];window.recus=0;window.partis=[];
 window.wxDire=texte=>{const data=JSON.parse(texte);suivis.forEach(run=>run({data}));recus++};
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,run){if(event==='message')suivis.push(run)},
  postMessage(message){
   partis.push(message.action);
   // Aucun serveur WAPT ici. Le relevé fictif donné au pilote se lit aussi dans la page.
   if(message.action==='Api'&&window.parcFictif){
    const base={server:'https://wapt.exemple.invalid',user:'technicien',savedUser:'technicien'},vu='2026-12-31T06:00:00';
    const data=message.op==='probe'?base:message.op==='inventory'?{uuid:message.arg,text:'',tree:{wapt:{errors_count:2,running_tasks_count:0}},contact:vu,inventory:vu,queue:{state:'quiet',ageSeconds:240,message:'',packages:{}}}:{...base,...parcFictif};
    return void setTimeout(()=>wxDire(JSON.stringify({action:'Api',ok:true,rid:message.rid,data})),5)
   }
   // Le presse-papiers du poste qui joue la recette n’est jamais modifié.
   if(message.action!=='Copy')return void wxHote(JSON.stringify(message));
   window.copie=message.text;
   setTimeout(()=>wxDire(JSON.stringify({action:'Copy',ok:true,data:{message:'Copié dans le presse-papier.'}})),5)
  }
 }
};

// La page n’accepte qu’un chemin Windows. Hors Windows, le banc lui en donne la forme.
const forme=texte=>process.platform==='win32'?texte:texte.replace(/("exportReceipt":\{[^}]*"path":")\//,'$1C:/');

// `racine` borne les commandes cherchées par leur nom. `pret` attend le premier écran.
async function fenetre(browser,{bin,html,racine,pret=()=>{},env={},contexte={}}){
 const hote=pilote(bin,env),erreurs=[];
 const context=await browser.newContext({viewport:{width:1366,height:900},locale:'fr-FR',permissions:['clipboard-read','clipboard-write'],...contexte});
 const page=await context.newPage(),app=page.locator(racine),dialogue=page.locator('#confirmDialog');
 page.setDefaultTimeout(20000);
 page.on('pageerror',error=>erreurs.push(error.message));
 await page.exposeFunction('wxHote',hote.vers);
 await page.addInitScript(pont);
 hote.ecoute(texte=>page.evaluate(texte=>wxDire(texte),forme(texte)).catch(()=>{}));
 const url='https://waptext.invalid/index.html';
 await page.route('**/*',r=>r.request().url()===url?r.fulfill({contentType:'text/html; charset=utf-8',body:html}):r.abort());
 const net=texte=>texte.replace(/\s+/g,' ').trim();
 const s={
  page,app,dialogue,erreurs,net,
  banc:hote.ordre,
  ecritures:()=>hote.ordre({op:'ecritures'}),
  bouton:nom=>app.getByRole('button',{name:nom,exact:true}),
  op:nom=>app.locator('[data-op="'+nom+'"]').first(),
  // Attendre la réponse native complète, comme l’opérateur.
  async apres(run,timeout){
   const avant=await page.evaluate(()=>recus);await run();
   await page.waitForFunction(n=>recus>n&&!wxBusy(),avant,{timeout})
  },
  // Déplier les rubriques fermées autour de la commande, puis cliquer.
  async montrer(cible){
   const bouton=typeof cible==='string'?s.bouton(cible).first():cible;
   for(;;){
    const ferme=await bouton.evaluate(n=>{
     let bloc;
     for(let p=n.parentElement;p;p=p.parentElement)if(p.matches('details:not([open])')&&!n.closest('summary'))bloc=p;
     bloc?.querySelector('summary').setAttribute('data-recette','');return !!bloc
    });
    if(!ferme)return bouton;
    const titre=page.locator('[data-recette]');
    await titre.click();await titre.evaluate(n=>n.removeAttribute('data-recette'))
   }
  },
  async clic(cible){const bouton=await s.montrer(cible);await s.apres(()=>bouton.click())},
  statut:async()=>net(await page.locator('#status').textContent()),
  // Texte visible à partir du dernier titre donné.
  async bloc(titre,longueur=600){
   const texte=net(await app.innerText()),debut=texte.toLowerCase().lastIndexOf(titre.toLowerCase());
   assert(debut>=0,'bloc absent : '+titre);return texte.slice(debut,debut+longueur)
  },
  lire:async cible=>net(await (typeof cible==='string'?app.locator(cible).first():cible).innerText()),
  async deplier(titre){
   const bloc=app.locator('summary').filter({hasText:titre}).first();
   if(!await bloc.evaluate(n=>n.parentElement.open))await bloc.click()
  },
  async ouvrir(){
   await page.goto(url);
   await page.waitForFunction(()=>recus>1&&!wxBusy());
   await pret(s)
  },
  // La question native, avec la case de lecture et le nom à recopier.
  async question(cible){
   await (await s.montrer(cible)).click();
   await dialogue.waitFor();
   return net(await dialogue.innerText())
  },
  async accepter(){
   const oui=dialogue.locator('#approve');
   assert(await oui.isDisabled(),'confirmation possible sans lecture');
   await dialogue.locator('#confirmReviewed').check();
   if(await dialogue.locator('#confirmGroupInput').isVisible()){
    assert(await oui.isDisabled(),'confirmation possible sans recopie');
    await dialogue.locator('#confirmGroupInput').fill(await dialogue.locator('#confirmGroupId').textContent())
   }
   await s.apres(()=>oui.click());
   return s.statut()
  },
  async coller(champ,texte){
   await page.evaluate(texte=>navigator.clipboard.writeText(texte),texte);
   await champ.focus();await page.keyboard.press('ControlOrMeta+V')
  },
  async refuser(){await s.apres(()=>dialogue.locator('#cancelConfirm').click());return s.statut()},
  async vue(nom){if(process.env.WX_SCREENS)await page.screenshot({path:path.join(process.env.WX_SCREENS,'Recette-'+nom+'.png')})},
  // Chaque parcours a déjà relevé ses propres écritures. Il n’en reste aucune.
  async fermer(){
   assert.deepEqual(await s.ecritures(),[],'écriture non constatée par le parcours');
   await context.close();await hote.fin();assert.deepEqual(erreurs,[])
  },
  // Parcours en échec : rien ne reste ouvert derrière lui.
  async abandonner(){await context.close();await hote.tuer()}
 };
 await s.ouvrir();
 return s
}

// Dossier portable jetable. La console y garde ses réglages, jamais dans le profil
// Windows de ce poste. Le marqueur suffit : le premier enregistrement crée le reste.
function dossier(){
 const chemin=fs.mkdtempSync(path.join(fs.realpathSync.native(os.tmpdir()),'waptext-recette-'));
 fs.writeFileSync(path.join(chemin,'WAPTEXT.portable'),'WAPTEXT-Portable-1\n');
 return {chemin,env:{WX_TEST_PORTABLE:chemin,LOCALAPPDATA:chemin},effacer:()=>fs.rmSync(chemin,{recursive:true,force:true,maxRetries:5})}
}

// Jouer les parcours choisis, quatre à la fois au plus. `ouvrir` rend la fenêtre
// prête. Un échec n’arrête pas les autres et garde sa capture dans WX_SCREENS.
async function jouer(titre,scenarios,ouvrir){
 const choix=(process.env.WX_SCENARIO||Object.keys(scenarios).join()).split(','),nombre=choix.length;
 const bin=programme(),html=source();
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 const echecs=[];
 const suite=async()=>{
  for(let nom;nom=choix.shift();){
   const debut=Date.now();let s;
   try{s=await ouvrir(browser,{bin,html});await scenarios[nom](s);await s.fermer();console.log(nom+' · '+(Date.now()-debut)+' ms')}
   catch(error){
    echecs.push(nom);console.error(nom,error);
    if(s){await s.vue('echec-'+nom).catch(()=>{});await s.abandonner()}
   }
  }
 };
 try{await Promise.all(Array.from({length:Math.min(4,os.availableParallelism())},suite))}
 finally{await browser.close()}
 if(echecs.length)throw new Error('Scénarios en échec : '+echecs.join(', '));
 console.log(titre+' · '+nombre+' scénario(s) joué(s) depuis l’interface sur données fictives.')
}
module.exports={source,programme,fenetre,dossier,jouer};
