'use strict';
// Barre d’état et messages de la session. Une valeur inconnue s’affiche « – », chaque
// lecture porte son bouton Arrêter et l’historique ne garde aucun secret.
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const go=require('./navigation.js'),{start}=require('./natif-lectures.js');

const say=(page,text,kind,label)=>page.evaluate(([text,kind,label])=>{
 window.runs=window.runs||[];wxBar.message(text,kind,label?{label,run:()=>runs.push(label)}:null)
},[text,kind,label]);
const history=page=>page.evaluate(()=>wxBar.history());
const focused=page=>page.evaluate(()=>document.activeElement.id);
const reads=page=>page.evaluate(()=>{
 wxSource.hosts(()=>{},true);wxSource.server(()=>{});wxSource.catalog(()=>{});
 $('fleetInput').value='poste-fictif';send('Fleet',{text:'poste-fictif'})
});

const suites={
 // Rien n’est mesuré avant la connexion. Zéro serait faux.
 async sansSession(browser){
  const t=await start(browser,{connect:false}),{page}=t,item=async id=>[await t.text('#'+id+' .bar-value'),await page.getAttribute('#'+id,'title')];
  assert.deepEqual(await item('barServer'),['–','Aucune session WAPT · Gérer la connexion']);
  assert.deepEqual(await item('barAge'),['–','Aucun relevé du parc']);
  assert.deepEqual(await item('barChecked'),['–','Aucun relevé du parc · Ouvrir Postes']);
  assert.equal(await page.locator('#barReads > *').count(),0);
  assert(await page.isHidden('#barMore'));assert(await page.isHidden('#footerLog'));
  assert.equal(await t.text('#barStaged'),'');
  assert(await page.isVisible('#barBell'));
  assert.equal(await page.getAttribute('#wxBar','aria-label'),'Barre d’état');
  assert.deepEqual(await page.evaluate(()=>{const b=$('wxBar').getBoundingClientRect();return [Math.round(b.left),Math.round(b.right),Math.round(b.bottom)]}),[0,1366,900],'La barre tient tout le bas de la fenêtre');
  await t.end()
 },

 // Serveur, compte, âge et postes cochés suivent le relevé affiché.
 async releve(browser){
  const t=await start(browser,{clock:true}),{page}=t,age=()=>t.text('#barAge .bar-value');
  assert.equal(await t.text('#barServer .bar-value'),'wapt.exemple.invalid · technicien');
  assert.equal(await age(),'à l’instant');
  for(const [minutes,text] of [[3,'il y a 3 min'],[62,'il y a 1 h'],[60*24*2,'il y a 2 j']]){
   await page.clock.fastForward(minutes*60000);await page.clock.runFor(21000);
   assert.equal(await age(),text)
  }
  assert.match(await page.getAttribute('#barAge','title'),/^Relevé du parc · 12\/10\/2026 \d\d:\d\d · UTC 2026-10-12 \d\d:\d\d:\d\d$/);
  assert.equal(await t.text('#barChecked .bar-value'),'0');
  await page.evaluate(()=>show('Postes'));
  const boxes=page.locator('#machineTable tbody tr input[type=checkbox]');
  await boxes.nth(0).check();
  assert.equal(await page.getAttribute('#barChecked','title'),'1 poste coché · Ouvrir Postes');
  await boxes.nth(3).check();
  assert.equal(await t.text('#barChecked .bar-value'),'2');
  // Le compte vaut pour toutes les vues, filtre compris.
  await page.fill('#machineQuery','aucun poste ne correspond');await page.clock.runFor(500);
  await page.evaluate(()=>show('Parc'));
  assert.equal(await t.text('#barChecked .bar-value'),'2');
  await t.click('#barChecked');assert.equal(await t.on(),'Postes');
  await t.click('#barServer');assert(await page.locator('#apiDialog').evaluate(n=>n.open));
  await page.evaluate(()=>$('apiDialog').close());

  // Une date illisible reste inconnue.
  await page.evaluate(()=>{wxSource.hosts(()=>{},true)});await page.clock.runFor(10);
  await page.evaluate(()=>{const q=natif.take('hosts');natif.reply(q,{...natif.park(),stamp:'date fictive',revision:2})});
  await page.clock.runFor(800);
  assert.equal(await age(),'–');
  assert.equal(await page.getAttribute('#barAge','title'),'Relevé du parc · date fictive');
  assert.equal(await t.text('#barChecked .bar-value'),'0','Un nouveau relevé vide la sélection');

  // La session tombe sans fermer l’écran. La barre le dit jusqu’au relevé suivant.
  const stale=detail=>page.evaluate(detail=>dispatchEvent(new CustomEvent('wxStale',{detail})),detail);
  await stale({stamp:'12/10/2026 08:00:00',reason:'Session expirée.'});
  assert.equal(await t.text('#barServer .bar-value'),'Session fermée');
  assert.equal(await page.getAttribute('#barServer','title'),'Session expirée. · wapt.exemple.invalid · technicien · Gérer la connexion');
  assert.equal(await age(),'– · hors session');
  await t.end()
 },

 // Une ligne par lecture, avec son avancement, sa durée et son bouton.
 async lectures(browser){
  const t=await start(browser,{clock:true,viewport:{width:1720,height:900}}),{page}=t;
  await reads(page);
  const chip=label=>page.locator('.bar-read').filter({hasText:label});
  assert.equal(await page.locator('.bar-read').count(),4);
  const spent=()=>chip('Postes du parc').locator('.bar-time').innerText();
  assert.equal(await spent(),'0 s');
  await page.clock.runFor(7400);assert.equal(await spent(),'7 s');
  await page.clock.fastForward(60000);await page.clock.runFor(1000);assert.equal(await spent(),'1 min 08 s');
  await t.progress('Fleet',{status:'Inventaire Windows en lecture seule',stats:'12 / 40 · 30 % · 2 en alerte',canStop:true});
  await t.progress('catalog',{status:'En attente. Trois lectures WAPT sont déjà en cours.',waiting:true,canStop:true});
  assert.equal(await chip('Bilan Windows').locator('.bar-step').innerText(),'12 / 40');
  assert.equal(await chip('Bilan Windows').evaluate(n=>getComputedStyle(n).getPropertyValue('--done')),'0.3');
  assert.equal(await chip('Bilan Windows').locator('.bar-step').getAttribute('title'),'Inventaire Windows en lecture seule · 12 / 40 · 30 % · 2 en alerte');
  assert.equal(await page.locator('.bar-read[data-waiting] .bar-step').textContent(),'En attente');
  await t.shot('barre-lectures');

  // Le bouton garde le focus pendant que le temps passe, puis passe au suivant.
  const halt=chip('Postes du parc').locator('.bar-stop');
  assert.equal(await halt.getAttribute('aria-label'),'Arrêter · Postes du parc');
  await halt.focus();await page.clock.runFor(3000);
  assert(await halt.evaluate(n=>n===document.activeElement));
  await page.keyboard.press('Enter');
  const rid=(await t.reads()).find(r=>r.op==='hosts').rid;
  assert.deepEqual((await t.calls('Stop')).map(q=>q.rid),[rid]);
  assert.equal(await t.status(),'Arrêt demandé · Postes du parc');
  await page.evaluate(()=>natif.reply(natif.take('hosts'),{error:'Opération arrêtée.',closed:false,stopped:true}));
  assert.equal(await page.evaluate(()=>document.activeElement.getAttribute('aria-label')),'Arrêter · Serveur WAPT');

  // Fenêtre étroite. Les lectures qui ne tiennent pas passent derrière « +N ».
  const height=()=>page.locator('#wxBar').evaluate(n=>n.offsetHeight);
  await page.setViewportSize({width:780,height:700});await page.clock.runFor(200);
  // Le redimensionnement arrive après coup. L’horloge fictive avance jusqu’au nouveau calcul.
  const more=page.locator('#barMore');
  for(let i=0;i<40&&!await page.locator('.bar-read[data-over]').count();i++)await page.clock.runFor(50);
  assert.match(await more.innerText(),/^\+[12]$/);
  const hidden=await page.locator('.bar-read[data-over]').count(),tall=await height();
  assert.equal(await more.innerText(),'+'+hidden);
  await more.click();
  assert.equal(await page.locator('#barRunning .bar-line').count(),3);
  assert.match(await t.text('#barRunning'),/Bilan Windows.*Inventaire Windows en lecture seule · 12 \/ 40/);
  await page.locator('#barRunning .bar-line').filter({hasText:'Dépôt WAPT'}).locator('.bar-stop').click();
  assert.equal((await t.calls('Stop')).at(-1).rid,(await t.reads()).find(r=>r.op==='catalog').rid);
  assert.equal(await page.locator('#barRunning .bar-line').filter({hasText:'Dépôt WAPT'}).locator('.bar-step').innerText(),'Arrêt demandé');
  // Le nom ouvre la vue qui a lancé la lecture.
  await page.evaluate(()=>{const b=document.activeElement;b.blur();show('Depot')});
  await page.locator('#barRunning .bar-name').filter({hasText:'Bilan Windows'}).click();
  assert.equal(await t.on(),'Parc');assert(await page.isHidden('#barPanel'));
  // Une opération exclusive grise les raccourcis. L’arrêt et les messages restent à portée.
  await page.evaluate(()=>{show('Depot');send('Names')});
  const free=q=>page.locator(q).first().evaluate(n=>getComputedStyle(n).pointerEvents!=='none');
  assert.deepEqual([await free('.bar-read .bar-name'),await free('#barServer'),await free('#barChecked')],[false,false,false]);
  await page.locator('.bar-read .bar-name').first().evaluate(n=>n.click());assert.equal(await t.on(),'Depot');
  assert(await free('.bar-read .bar-stop'));await t.click('#barBell');assert(await page.isVisible('#barPanel'));await page.keyboard.press('Escape');
  await page.evaluate(()=>natif.reply(natif.take('Names'),{names:[]}));
  assert(await free('#barServer'));
  for(const name of ['Fleet','catalog','server'])await page.evaluate(name=>natif.reply(natif.take(name),{rows:[],packages:[],health:{},checks:[]}),name);
  await page.clock.runFor(200);
  assert.equal(await page.locator('.bar-read').count(),0);assert(await page.isHidden('#barMore'));
  assert.equal(await height(),tall,'La barre garde sa hauteur quand les lectures se terminent');
  await t.end()
 },

 // Tous les messages, du plus récent au plus ancien, avec leur action.
 async cloche(browser){
  const t=await start(browser),{page}=t,badge=page.locator('#barBell .bar-badge'),items=page.locator('#barLog li');
  await page.evaluate(()=>wxBar.forget());
  assert(await badge.isHidden());assert.equal(await page.getAttribute('#barBell','aria-label'),'Messages de la session');
  await say(page,'Premier message fictif.','info');
  await say(page,'Groupe enregistré.','ok','Voir le groupe');
  await say(page,'Lecture en cours…','busy');await page.evaluate(()=>notice());
  await say(page,'Deux postes à vérifier.','warn');await say(page,'Deux postes à vérifier.','warn');
  await say(page,'Compte refusé.','error');
  assert.deepEqual((await history(page)).map(m=>[m.kind,m.text,m.times,m.action,m.seen]),[
   ['info','Premier message fictif.',1,'',false],['ok','Groupe enregistré.',1,'Voir le groupe',false],
   ['warn','Deux postes à vérifier.',2,'',false],['error','Compte refusé.',1,'',false]]);
  assert.equal(await badge.innerText(),'4');assert.equal(await badge.getAttribute('data-kind'),'error');
  assert.equal(await page.getAttribute('#barBell','aria-label'),'Messages de la session · 4 non lus, avec erreur');

  await t.click('#barBell');
  assert.deepEqual(await items.locator('p').allInnerTexts(),['Compte refusé.','Deux postes à vérifier.','Groupe enregistré.','Premier message fictif.']);
  const metas=await items.locator('small').allTextContents();
  assert.match(metas[0],/^\d\d\/\d\d\/\d{4} \d\d:\d\d · [^·]+ · Erreur$/);assert.match(metas[1],/^\d\d\/\d\d\/\d{4} \d\d:\d\d · [^·]+ · À vérifier · 2 fois$/);
  assert.match(metas[2],/ · Terminé$/);assert.match(metas[3],/ · Information$/);
  assert.equal(await page.locator('#barLog li[data-new]').count(),4);
  assert(await badge.isHidden(),'Ouvrir la liste marque tout comme lu');
  await t.shot('barre-cloche');
  // Un message reçu panneau ouvert s’ajoute en tête, déjà lu.
  await say(page,'Arrivé panneau ouvert.','info');
  assert.equal(await items.first().locator('p').innerText(),'Arrivé panneau ouvert.');
  assert.equal(await items.count(),5);assert(await badge.isHidden());
  // Son action fonctionne depuis la liste, une fois le message passé.
  await items.filter({hasText:'Groupe enregistré.'}).getByRole('button',{name:'Voir le groupe'}).click();
  assert.deepEqual(await page.evaluate(()=>runs),['Voir le groupe']);
  assert(await page.isHidden('#barPanel'));

  // Une action devenue impossible n’est plus proposée. Un clic tardif ne fait rien.
  await page.evaluate(()=>{window.valid=true;wxBar.message('Résultat fictif prêt.','ok',{label:'Ouvrir',run:()=>runs.push('périmé'),ready:()=>valid})});
  assert(await page.isVisible('#footerAction'));
  await page.evaluate(()=>{valid=false});await t.click('#footerAction');
  assert.equal(await t.status(),'Cette action n’est plus disponible.');
  assert.deepEqual(await page.evaluate(()=>runs),['Voir le groupe']);
  await t.click('#barBell');
  assert.equal(await items.filter({hasText:'Résultat fictif prêt.'}).getByRole('button').count(),0);

  // Rendue impossible par un nouveau relevé, elle ne revient pas et libère l’ancien.
  await page.evaluate(()=>{valid=true;wxBar.message('Autre résultat fictif prêt.','ok',{label:'Ouvrir',run:()=>{},ready:()=>valid});
   valid=false;dispatchEvent(new CustomEvent('wxData',{detail:wxSource.current()}));valid=true});
  assert.equal((await history(page)).find(m=>m.text==='Autre résultat fictif prêt.').action,'');

  // Un message long reste lisible en entier, sans déborder.
  await say(page,'Texte très long. '+'mot-sans-espace'.repeat(40)+' '+'suite '.repeat(120)+'FIN','warn','Ouvrir la vue');
  assert.match(await items.first().locator('p').innerText(),/FIN$/);
  // Le pied de page grandit avec le texte. Le panneau remonte à l’image suivante.
  await page.waitForFunction(()=>{const p=$('barPanel'),b=p.getBoundingClientRect();return p.scrollWidth<=p.clientWidth&&b.left>=0&&b.top>=0&&b.bottom<=$('footer').getBoundingClientRect().top});
  assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
  // Le pied de page en montre trois lignes. Un clic ouvre le texte entier.
  assert(await page.evaluate(()=>$('footer').offsetHeight<90&&$('status').scrollHeight>$('status').clientHeight));
  await t.shot('barre-message-long');

  // Effacer vide tout, y compris l’action du pied de page.
  await t.click('#barClear');
  assert.deepEqual(await history(page),[]);assert.equal(await items.count(),0);
  assert(await page.isVisible('#barPanel p:not(.bar-foot)'));assert(await page.isDisabled('#barClear'));assert(await page.isHidden('#footerAction'));
  assert.equal(await focused(page),'barPanel');
  await page.keyboard.press('Escape');

  // Au plus 200 messages. Les plus anciens partent.
  await page.evaluate(()=>{for(let i=1;i<=230;i++)wxBar.message('Message '+i,'info')});
  const kept=await history(page);
  assert.equal(kept.length,200);assert.equal(kept[0].text,'Message 31');assert.equal(kept.at(-1).text,'Message 230');
  assert.equal(await badge.innerText(),'99+');
  await t.click('#barBell');assert.equal(await items.count(),200);
  await page.evaluate(()=>wxBar.message('Message 231','info'));assert.equal(await items.count(),200);
  assert.equal(await items.last().locator('p').textContent(),'Message 32');
  await t.end()
 },

 // Le pied de page et la cloche ouvrent le même historique, à la souris comme au clavier.
 async clavier(browser){
  const t=await start(browser),{page}=t,open=()=>page.isVisible('#barPanel');
  await say(page,'Message fictif.','ok','Ouvrir la vue');
  const expanded=()=>page.evaluate(()=>['barBell','footerLog'].map(id=>$(id).getAttribute('aria-expanded')));
  await t.click('#status');assert(await open());assert.deepEqual(await expanded(),['true','true']);
  const shown=await t.text('#barLog');
  await t.click('#status');assert(!await open());
  // Sans barre d’état, le pied de page garde le seul accès.
  const bar=off=>page.evaluate(disabled=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled}})),off?['statusBar']:[]);
  await bar(true);await t.click('#footerLog');assert(await open());assert.equal(await t.text('#barLog'),shown);
  await page.keyboard.press('Escape');assert(!await open());assert.equal(await focused(page),'footerLog');
  await bar(false);assert(await page.isHidden('#footerLog'));
  await page.focus('#barBell');await page.keyboard.press('Enter');
  assert(await open());assert.equal(await focused(page),'barPanel');assert.equal(await t.text('#barLog'),shown);
  assert.deepEqual(await page.evaluate(()=>{const p=$('barPanel');return [p.getAttribute('role'),$(p.getAttribute('aria-labelledby')).textContent,$('barBell').getAttribute('aria-controls')]}),
   ['dialog','Messages de la session','barPanel']);
  // Chaque commande a un nom et se parcourt avec Tab.
  await page.keyboard.press('Tab');assert.equal(await focused(page),'barClear');
  await page.keyboard.press('Tab');assert.equal(await focused(page),'barClose');
  await page.keyboard.press('Tab');
  assert.equal(await page.evaluate(()=>document.activeElement.getAttribute('aria-label')),'Ouvrir la vue · Message fictif.');
  assert(await page.evaluate(()=>[...document.querySelectorAll('#wxBar button,#barPanel button,#footerLog,#footerAction')].filter(b=>b.offsetParent).every(b=>(b.getAttribute('aria-label')||b.textContent).trim())));
  await page.keyboard.press('Escape');assert.equal(await focused(page),'barBell');assert.deepEqual(await expanded(),['false','false']);
  // Un clic ailleurs ferme sans prendre le focus.
  await go(page,'Postes');await page.focus('#barBell');await page.keyboard.press('Space');assert(await open());
  await t.click('#machineQuery');assert(!await open());assert.equal(await focused(page),'machineQuery');
  // L’écran masqué ne laisse rien lire.
  await page.evaluate(()=>{wxBar.open();dispatchEvent(new Event('wxMask'))});assert(!await open());
  await t.end()
 },

 // Aucun mot de passe ni jeton dans l’historique, dans le panneau ou dans la page.
 async secrets(browser){
  const t=await start(browser,{accounts:[{id:'a1',label:'Compte fictif',user:'LABO\\demo'}]}),{page}=t;
  const secret='Opale-Fictive-42';
  await page.evaluate(()=>wxBar.forget());
  // Un texte repris d’un serveur est nettoyé avant d’être gardé.
  for(const text of ['Mot de passe : '+secret,'password='+secret+'; suite','Jeton: "'+secret+'"','token = '+secret,'Code temporaire : '+secret,
   'Authorization: Bearer '+secret+secret,'https://demo:'+secret+'@wapt.exemple.invalid/api','LAPS · pwd='+secret])await say(page,text,'error');
  await t.click('#barBell');
  const dump=()=>page.evaluate(()=>JSON.stringify(wxBar.history())+$('barPanel').innerText+$('barPanel').innerHTML);
  assert.doesNotMatch(await dump(),/Opale/);
  assert.equal((await history(page)).length,8);
  assert.match((await history(page))[1].text,/^password=••• ?;? ?suite$|^password=•••; suite$/);
  // Les phrases ordinaires restent entières.
  for(const text of ['Saisissez de nouveau le mot de passe pour enregistrer.','Mot de passe local copié. Il sera effacé du presse-papier dans 30 secondes.','Secret partagé absent.']){
   await say(page,text,'info');assert.equal((await history(page)).at(-1).text,text)
  }
  await page.keyboard.press('Escape');

  // LAPS. Rust copie le mot de passe sans jamais l’envoyer à la page.
  await page.evaluate(n=>{wxSource.open(wxSource.current().hosts[n]);show('Laps')},0);
  await page.locator('[data-job=Laps]').click();
  await t.answer('Laps',{account:'LABO\\administrateur-fictif',expiry:'31/12/2026',message:'Compte local consulté. Copie possible pendant 60 secondes.'});
  await t.click('#copyLaps');await t.answer('CopyLaps',{message:'Mot de passe copié pendant 30 secondes.'});
  // Compte. Le mot de passe saisi ne rejoint aucun message, même après un refus.
  await page.evaluate(()=>show('Compte'));await page.waitForFunction(()=>!locked());await t.click('#addProfile');
  await page.locator('#accountDialog[open]').waitFor();
  for(const [id,value] of [['label','Profil fictif'],['user','LABO\\demo'],['password',secret]])if(await page.locator('#'+id).count())await page.fill('#'+id,value);
  await t.click('#testAccount');await t.answer('TestAccount',{},{ok:false,error:'Compte refusé par le contrôleur fictif.'});
  await page.evaluate(()=>$('accountDialog').close());
  assert.doesNotMatch(await dump(),/Opale/);
  assert((await history(page)).some(m=>m.text.endsWith('Compte refusé par le contrôleur fictif.')));
  // Rien n’est écrit hors de la mémoire de la page.
  assert.deepEqual(await page.evaluate(()=>{try{return [localStorage.length,sessionStorage.length]}catch{return [0,0]}}),[0,0]);
  assert.doesNotMatch(await page.evaluate(()=>JSON.stringify(natif.calls.filter(q=>q.action==='SaveStyle'))),/Compte refusé|Opale/);
  await t.end()
 },

 // Une session expirée garde ses messages, sans action. Se déconnecter vide tout.
 async session(browser){
  const t=await start(browser),{page}=t;
  await say(page,'Résultat fictif.','ok','Ouvrir la vue');
  await page.evaluate(()=>wxSource.catalog(()=>{}));
  await t.answer('catalog',{},{ok:false,error:'Session WAPT expirée.',closed:true});
  assert.deepEqual((await history(page)).filter(m=>/fictif|expirée/.test(m.text)).map(m=>[m.text,m.action]),[['Résultat fictif.',''],['Lecture du dépôt non terminée. Session WAPT expirée.','Ouvrir la connexion']]);
  assert.equal(await t.text('#footerAction'),'Ouvrir la connexion');
  assert.deepEqual(await page.evaluate(()=>['barServer','barAge','barChecked'].map(id=>document.querySelector('#'+id+' .bar-value').textContent)),['–','–','–']);
  await page.evaluate(()=>{$('apiLogout').click()});
  await page.waitForFunction(()=>$('status').textContent==='Déconnexion de WAPT.');
  assert.deepEqual((await history(page)).map(m=>m.text),['Déconnexion de WAPT.']);
  await t.end()
 },

 // Chaque nouveauté se coupe dans Réglages, sans laisser de chemin indirect.
 async interrupteurs(browser){
  const t=await start(browser),{page}=t;
  const prefs=disabled=>page.evaluate(disabled=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled}})),disabled);
  await say(page,'Message fictif.','warn');
  // Sans barre, le pied de page reprend l’arrêt et le nouveau relevé.
  await prefs(['statusBar']);
  assert(await page.isHidden('#wxBar'));assert(await page.isVisible('#footerLog'));
  await page.evaluate(()=>{wxSource.open(wxSource.current().hosts[0]);wxSource.hosts(()=>{},true)});
  assert(await page.isVisible('#stop'));assert.match(await t.status(),/Lecture des postes…|Postes du parc · Lecture en cours…/);
  await t.click('#hostPackages');await t.answer('host',{packages:[{name:'paquet-fictif',version:'1'}]});
  await t.answer('hosts',{ready:true,count:41,stamp:'31/12/2026 08:00:00'});
  await page.waitForFunction(()=>/^Nouveau relevé prêt\./.test($('status').textContent));
  assert.equal(await t.status(),'Nouveau relevé prêt. La liste d’un poste est affichée.');
  assert.equal(await t.text('#footerAction'),'Afficher');
  await t.click('#footerAction');await t.apply(41);
  // Sans historique, ni cloche, ni bouton, ni message gardé.
  await prefs(['messageLog']);
  assert(await page.isVisible('#wxBar'));
  for(const id of ['#barBell','#footerLog','#barPanel'])assert(await page.isHidden(id),id);
  assert.deepEqual(await history(page),[]);
  await say(page,'Autre message fictif.','error');
  assert.equal(await t.status(),'Autre message fictif.');assert.deepEqual(await history(page),[]);
  assert.equal(await page.evaluate(()=>wxBar.open()),false);await t.click('#status');assert(await page.isHidden('#barPanel'));
  await prefs([]);
  assert(await page.isVisible('#barBell'));
  // Les quatre cases sont dans Réglages. Décocher la barre et valider la retire.
  await page.evaluate(()=>show('Reglages'));
  if(await page.evaluate(()=>natif.waiting.some(q=>q.module==='Reglages')))await t.answer('open',{module:'Reglages',html:'<p>Réglages fictifs</p>',revision:2});
  await page.locator('#wxFeatures > summary').click();
  for(const [key,label] of [['statusBar','Barre d’état'],['messageLog','Cloche et historique des messages'],['backgroundReads','Travailler pendant une lecture'],['parallelReads','Plusieurs lectures en même temps']])
   assert.equal((await page.locator('#wxFeatures label:has([data-feature="'+key+'"])').innerText()).trim(),label);
  await page.locator('#wxFeatures [data-feature=statusBar]').uncheck();
  await page.locator('#wxFeatures').getByRole('button',{name:'Appliquer'}).click();
  assert(await page.isHidden('#wxBar'));
  assert.deepEqual((await t.calls('SaveStyle')).at(-1).style.disabled,['statusBar']);
  await t.end()
 },

 // Lisible à 780 px, à 125 % et à 150 %, en clair et en sombre.
 async tailles(browser){
  for(const theme of ['light','dark'])for(const [width,height,scale] of [[1440,900,1],[780,700,1],[624,560,1.25],[520,467,1.5]]){
   const at=theme+' '+width,t=await start(browser,{style:{theme},theme,viewport:{width,height},scale}),{page}=t;
   await reads(page);
   await page.evaluate(()=>show('Postes'));
   await page.locator('#machineTable tbody input[type=checkbox]').first().check();
   await t.progress('Fleet',{status:'Inventaire Windows en lecture seule',stats:'12 / 40 · 30 % · 2 en alerte',canStop:true});
   await say(page,'Compte refusé par le contrôleur de domaine. Vérifiez le profil avant de recommencer.','error','Ouvrir la vue');
   await page.evaluate(()=>{dispatchEvent(new CustomEvent('wxReadOnly',{detail:true}))});
   await t.answer('hosts',{ready:true,count:40,stamp:'31/12/2026 08:00:00'});
   await page.locator('#barWork').waitFor();await page.waitForTimeout(450);
   const problems=await page.evaluate(()=>{
    const found=[],box=n=>n.getBoundingClientRect(),seen=n=>n.offsetParent&&getComputedStyle(n).visibility==='visible';
    const light=c=>{const v=c.match(/[\d.]+/g).slice(0,3).map(x=>x/255).map(x=>x<=.04045?x/12.92:((x+.055)/1.055)**2.4);return .2126*v[0]+.7152*v[1]+.0722*v[2]};
    const back=n=>{for(;n;n=n.parentElement){const c=getComputedStyle(n).backgroundColor;if(!/, 0\)$|transparent/.test(c))return c}return 'rgb(255,255,255)'};
    if(document.documentElement.scrollWidth>innerWidth)found.push('débordement horizontal');
    const bar=box($('wxBar'));
    if(bar.right>innerWidth+.5||bar.bottom>innerHeight+.5||bar.bottom<innerHeight-.5)found.push('barre hors de la fenêtre');
    if($('main').clientHeight<innerHeight*.45)found.push('vue trop basse '+$('main').clientHeight);
    if(Math.abs(box($('barBell')).top-box($('barServer')).top)>6)found.push('cloche renvoyée à la ligne');
    if($('wxBar').offsetHeight>70)found.push('barre trop haute '+$('wxBar').offsetHeight);
    for(const n of document.querySelectorAll('#wxBar button,#wxBar .bar-item,#barStaged,#footerLog,#footerAction')){
     if(!seen(n)||n.closest('[data-over]'))continue;
     const b=box(n);
     if(b.left<-.5||b.right>innerWidth+.5||b.bottom>innerHeight+.5)found.push('hors écran '+(n.id||n.className));
     if(n.tagName==='BUTTON'&&(b.height<24||b.width<20))found.push('trop petit '+(n.id||n.className)+' '+b.width+'×'+b.height)
    }
    for(const n of document.querySelectorAll('#wxBar :is(small,strong,span,b),#footerAction span,#status')){
     if(!seen(n)||n.childElementCount||!n.textContent.trim()||n.closest('[data-over]')||!box(n).width)continue;
     const a=light(getComputedStyle(n).color),b=light(back(n)),ratio=(Math.max(a,b)+.05)/(Math.min(a,b)+.05);
     if(ratio<4.5)found.push('contraste '+ratio.toFixed(2)+' '+n.textContent)
    }
    // Un texte coupé se lit en entier dans son infobulle.
    for(const n of document.querySelectorAll('#wxBar *')){
     if(!seen(n)||n.closest('[data-over]')||getComputedStyle(n).textOverflow!=='ellipsis'||n.scrollWidth<=n.clientWidth)continue;
     if(!n.closest('[title]')?.title.includes(n.textContent.trim()))found.push('texte coupé sans infobulle '+n.textContent)
    }
    return found
   });
   assert.deepEqual(problems,[],at);
   await t.shot('barre-'+theme+'-'+width);
   await t.click('#barBell');
   assert(await page.evaluate(()=>{const b=$('barPanel').getBoundingClientRect();return b.left>=0&&b.right<=innerWidth&&b.top>=0&&b.bottom<=$('footer').getBoundingClientRect().top&&$('barPanel').scrollWidth<=$('barPanel').clientWidth}),at+' · panneau');
   await t.shot('barre-'+theme+'-'+width+'-cloche');
   await t.end()
  }
 }
};

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true}),only=process.argv.slice(2);
 try{
  for(const [name,run] of Object.entries(suites)){
   if(only.length&&!only.includes(name))continue;
   try{await run(browser)}catch(error){error.message=name+' · '+error.message;throw error}
  }
  console.log('PASS barre · valeurs inconnues, âge du relevé, lectures et arrêts, historique, clavier, secrets, interrupteurs, tailles')
 }finally{await browser.close()}
})().catch(error=>{console.error(error);process.exit(1)});
