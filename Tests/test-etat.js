// État de WAPTEXT et dates de fin des certificats, avec un pont simulé et des données fictives.
const assert=require('assert/strict'),{chromium}=require('playwright'),{start}=require('./natif-lectures.js');
const DOSSIER='C:\\Outils Fictifs\\WAPTEXT',ADRESSE='https://wapt.example.invalid';
const line=(id,state,text,brief)=>({id,state,text,brief});
const LIGNES=[line('folder','ok',DOSSIER+' · configuration portable','disque local, configuration portable'),line('server','ok',ADRESSE+' · enregistré dans ce profil Windows','enregistré'),
 line('client','check','Aucun client WAPT trouvé sur ce PC.','absent'),line('master','ok','Configuration portable · WAPTEXT-Master.json.','présent, configuration portable'),
 line('places','none','4 lieux · 2 sans code inscrit. À confirmer après la lecture du parc.','4 lieux, 2 sans code inscrit, parc non lu'),line('certificates','check','Autorité : expire le 12/01/2027 · personnel : aucun','autorité : expire dans moins de 30 jours, personnel : aucun')];
const etat=(rows=LIGNES)=>({rows,version:'3.5.29'});
const jours=n=>new Date(Date.now()+n*86400000).toISOString().replace(/\.\d+Z/,'Z');
const REFUS='Configuration refusée (portable · WAPTEXT-Master.json). Format ou contenu du fichier maître invalide. Corrigez, remplacez ou retirez ce fichier, puis relancez WAPTEXT.';
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME});
 const open=async(options={})=>start(browser,{connect:false,...options,init:{appState:true,...options.init}});
 const row=(t,id)=>t.page.locator('#wxEtat li[data-id='+id+']');
 const waitText=(t,q,text)=>t.page.waitForFunction(([q,text])=>document.querySelector(q)?.textContent.includes(text),[q,text]);
 const essais={
  async carte(){
   const t=await open({viewport:{width:1366,height:768}});await t.answer('AppState',etat());
   assert(await t.page.locator('#wxEtat').isVisible(),'La carte s’ouvre au lancement');
   assert.deepEqual(await t.page.locator('#wxEtat li').evaluateAll(l=>l.map(n=>[n.dataset.id,n.querySelector('em').textContent,n.querySelector('button').textContent.trim()])),
    [['folder','OK','Voir'],['server','OK','Voir'],['client','À vérifier','Corriger'],['master','OK','Voir'],['places','–','Voir'],['certificates','À vérifier','Corriger'],['features','OK','Voir']]);
   assert.equal(await t.text('#wxEtatToggle'),'État de WAPTEXT · 2 à vérifier');await t.shot('etat-carte');
   // Le bilan : des états et des nombres, ni adresse, ni chemin, ni nom.
   await t.click('#wxEtat button:has-text("Copier le bilan")');await waitText(t,'#status','Bilan copié');
   const text=(await t.calls('Copy')).at(-1).text;
   assert(text.startsWith('État de WAPTEXT 3.5-29 · ')&&text.split('\r\n').length===8);
   for(const secret of [DOSSIER,'Outils',ADRESSE,'example','https','WAPTEXT-Master'])assert(!text.includes(secret),secret);
   assert(text.includes('Client WAPT : À vérifier · absent')&&text.includes('Sites et codes : – · 4 lieux, 2 sans code inscrit'));
   // Refermée au clavier, la carte le reste après une relecture.
   await t.page.focus('#wxEtatToggle');await t.page.keyboard.press('Enter');assert(await t.page.locator('#wxEtat').isHidden());
   assert.equal(await t.page.getAttribute('#wxEtatToggle','aria-expanded'),'false');await t.page.keyboard.press('Enter');
   assert.equal(await t.page.evaluate(()=>document.activeElement.id),'wxEtatTitle');await t.end()
  },
  async corriger(){
   const t=await open();await t.answer('AppState',etat());
   const writes=async()=>(await t.page.evaluate(()=>natif.calls.map(q=>q.action))).filter(a=>!['Init','Api','AppState','Studio','LastView','Zoom','Taskbar'].includes(a));
   for(const [id,page] of [['folder','Pack'],['client','ClientWapt'],['master','Pack'],['places','Lieux'],['certificates','ClientWapt'],['features','Reglages']]){
    await row(t,id).locator('button').click();await t.page.waitForFunction(p=>document.body.dataset.page===p,page);
    // L’écran s’ouvre par sa seule lecture, sans rien d’autre.
    await t.answer('Studio',{},{ok:false,error:'Écran fictif.'});assert.deepEqual((await t.calls('Studio')).at(-1).form,{op:'open'});
    await t.page.evaluate(()=>show('Parc'));await t.answer('AppState',etat())
   }
   await row(t,'server').locator('button').click();assert(await t.page.locator('#apiDialog').evaluate(d=>d.open));
   assert.deepEqual(await writes(),[]);await t.end()
  },
  async recherche(){
   const t=await open();await t.answer('AppState',etat());await t.click('#wxEtatToggle');
   await t.page.keyboard.press('Control+k');await t.page.keyboard.type('état de wapt');
   await t.page.locator('dialog[open]').getByText('État de WAPTEXT',{exact:true}).first().click();
   await t.page.waitForFunction(()=>document.activeElement.id==='wxEtatToggle');await t.end()
  },
  async relecture(){
   const t=await open();await t.answer('AppState',etat());
   await t.click('#wxEtat button:has-text("Actualiser")');await t.answer('AppState',{},{ok:false,error:'Dossier occupé.'});
   assert((await t.text('#wxEtat')).includes('État non relu. Dossier occupé.')&&await t.page.locator('#wxEtat li').count()===7,'La lecture précédente reste');
   await row(t,'client').locator('button').focus();await t.page.evaluate(()=>{document.querySelector('#wxEtat .actions button').click()});
   await t.answer('AppState',etat(LIGNES.map(r=>({...r,state:'ok'}))));
   assert.equal(await t.text('#wxEtatToggle'),'État de WAPTEXT');assert(await t.page.locator('#wxEtat .ws-alert').isHidden());
   assert.equal(await t.page.evaluate(()=>document.activeElement.closest('li')?.dataset.id),'client');
   // Un écran coupé se dit, la case coupée retire la carte et sa lecture.
   const off=ids=>t.page.evaluate(d=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:d}})),ids);
   await off(['Lieux']);assert(await row(t,'places').locator('button').isDisabled());assert((await row(t,'features').innerText()).includes('1 fonction désactivée'));
   await off(['appState']);assert(await t.page.locator('#wxEtat').isHidden()&&await t.page.locator('#wxEtatToggle').isHidden());
   const n=(await t.calls('AppState')).length;assert.equal(await t.page.evaluate(()=>send('AppState')),false);
   await t.page.evaluate(()=>{show('Lieux');show('Parc')});await t.page.waitForTimeout(50);assert.equal((await t.calls('AppState')).length,n);await t.end()
  },
  async parc(){
   // Une fois le parc lu, la carte se replie et l’état se relit avec les codes trouvés.
   const t=await start(browser,{init:{appState:true},viewport:{width:900,height:600}});await t.page.waitForFunction(()=>wxSource.current().hosts.length>0);
   // Lecture partie avant le parc : une seconde suit, et la carte garde la dernière.
   await t.answer('AppState',etat(LIGNES.slice(0,1)));await t.answer('AppState',etat());assert.equal(await t.page.locator('#wxEtat li').count(),7);
   assert(await t.page.locator('#wxEtat').isHidden());assert(await t.page.locator('#wxEtatToggle').isVisible());
   await t.shot('etat-replie-900');await t.click('#wxEtatToggle');assert(await t.page.locator('#wxEtat').isVisible());await t.shot('etat-900');
   assert.equal(await t.page.evaluate(()=>document.documentElement.scrollWidth>innerWidth),false);await t.end()
  },
  async refuse(){
   const t=await open({theme:'dark',style:{theme:'dark'},init:{masterRefused:REFUS}});await t.answer('AppState',etat(LIGNES.map(r=>r.id==='master'?line('master','check',REFUS,'refusé'):r)));
   await t.shot('etat-refuse-sombre');await t.click('.master-refused button:has-text("Copier le diagnostic")');await waitText(t,'#status','Diagnostic copié');
   const text=(await t.calls('Copy')).at(-1).text;assert(text.includes('fichier maître refusé')&&text.endsWith(REFUS)&&!text.includes(DOSSIER));
   await t.click('.master-refused button:has-text("Ouvrir l’emplacement")');await t.waiting('OpenMaster');
   assert.deepEqual(Object.keys((await t.calls('OpenMaster'))[0]).sort(),['action','rid','target'],'Aucun chemin ne vient de la page');
   await t.answer('OpenMaster',{message:'Ouverture demandée dans l’Explorateur.'});
   await t.page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['appState']}})));
   assert(await t.page.locator('.master-refused .actions').isHidden()&&await t.page.locator('.master-refused').isVisible());await t.end()
  },
  // Client WAPT : badge, date du dernier contrôle et valeurs absentes sans alerte.
  async client(){
   const t=await start(browser,{init:{appState:true}});await t.answer('AppState',etat());await t.page.evaluate(()=>show('ClientWapt'));
   const lire=async client=>{
    await t.answer('Studio',{module:'ClientWapt',revision:await t.page.evaluate(()=>wxSource.current().revision),html:'<section class="card client-card"><h2>wapt-get.exe</h2><div class="actions"><button data-op="check">Vérifier</button><button data-op="open">Actualiser</button></div></section>',client});
    return t.page.locator('.client-card').evaluate(n=>({badge:n.querySelector('#clientState').textContent,tone:n.querySelector('#clientState').className,checked:n.querySelector('.et-checked').textContent.replace(/\s+/g,' '),
     facts:Object.fromEntries([...n.querySelectorAll('dt')].map(d=>[d.textContent,d.nextElementSibling.textContent.replace(/\s+/g,' ')]))}))
   };
   const found={found:true,path:'C:\\Outils\\wapt\\wapt-get.exe',origin:'Service Windows',session:false,state:'unknown'},commands=[{name:'trigger-action',found:true},{name:'list-hosts',found:true}];
   let v=await lire(found);
   assert.deepEqual([v.badge,v.checked,v.facts.Version,v.facts['Commandes disponibles'],v.facts['Dernier test'],v.facts.Chemin],['Indéterminé','Dernier contrôle : Jamais contrôlé','–','–','–',found.path]);
   const at=await t.page.evaluate(()=>wxFormat.date(Date.now()-7200000,{relative:false}));
   await t.click('.client-card [data-op=check]');assert.deepEqual((await t.calls('Studio')).at(-1).form,{op:'check'});
   v=await lire({...found,state:'ready',version:'2.7.0.19718',commands,at,session:true});
   assert.deepEqual([v.badge,v.tone,v.facts.Version,v.facts['Commandes disponibles']],['Prêt','tag ok','2.7.0.19718','trigger-action, list-hosts']);
   assert(/il y a 2 h/.test(v.checked)&&/Session uniquement/.test(v.facts.Origine),JSON.stringify(v));await t.shot('client-pret');
   await t.click('.client-card [data-op=open]');v=await lire({...found,state:'commands',version:'2.7.0.19718',commands:[commands[0],{name:'list-hosts',found:false}],at});
   assert.equal(v.badge,'Commandes manquantes');assert(v.facts['list-hosts'].startsWith('–'));assert(!/Session uniquement/.test(v.facts.Origine));
   assert.equal(await t.page.locator('.client-card dd').nth(4).evaluate(n=>getComputedStyle(n).color===getComputedStyle(n.parentNode.querySelector('dd')).color),true,'une fonction absente n’est pas en rouge');
   await t.click('.client-card [data-op=open]');assert.equal((await lire({...found,state:'version',version:'',commands,at})).badge,'Version manquante');
   await t.click('.client-card [data-op=open]');v=await lire({found:false,state:'unknown',reason:'Aucun client détecté'});
   assert.deepEqual([v.badge,Object.keys(v.facts)],['Indéterminé',['Client']]);await t.end()
  },
  async certificats(){
   const t=await start(browser,{init:{appState:true}});await t.answer('AppState',etat());
   const client=async certificates=>{
    await t.answer('Studio',{module:'ClientWapt',revision:await t.page.evaluate(()=>wxSource.current().revision),html:'<section class="card"><h2>wapt-get.exe</h2></section>',certificates});
    return t.page.locator('.et-dates dd').evaluateAll(l=>l.map(n=>[n.dataset.state,n.textContent.replace(/\s+/g,' ')]))
   };
   await t.page.evaluate(()=>show('ClientWapt'));
   let lu=await client([{kind:'ca',state:'soon',end:jours(12),days:12,other:false},{kind:'personal',state:'network'}]);
   assert.equal(lu[0][0],'soon');assert(/^Expire bientôt : \d\d\/\d\d\/\d{4}/.test(lu[0][1])&&lu[0][1].includes('Préparez le renouvellement'),lu[0][1]);assert(lu[1][1].includes('partage réseau'));
   const color=n=>t.page.locator('.et-dates dd').nth(n).evaluate(e=>getComputedStyle(e).color);assert.notEqual(await color(0),await color(1));
   await t.shot('etat-certificats');await t.click('.et-dates [data-op=dates]');await t.waiting('Studio');assert.deepEqual((await t.calls('Studio')).at(-1).form,{op:'dates'});
   lu=await client([{kind:'ca',state:'expired',end:jours(-3),days:-3,other:false},{kind:'personal',state:'unknown'}]);
   assert(lu[0][1].includes('La connexion est refusée')&&lu[1][1].startsWith('– inconnu')&&lu[1][1].includes('La connexion ne change pas'));
   assert.equal(await t.page.locator('.et-dates [data-op=dates]').count(),0);
   await t.page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['certDates']}})));assert(await t.page.locator('.et-dates').isHidden());await t.end()
  }
 };
 try{for(const [name,run] of Object.entries(essais))if(!process.argv[2]||process.argv[2]===name){await run();console.log('ok',name)}}
 finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
