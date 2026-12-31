'use strict';
// Recherche de Postes à l’écran : pastilles et leur effet, exemples comptés, retour au filtre précédent sans toucher
// aux cases, liste vide qui propose un seul retrait, ouverture depuis un autre écran. Chaque nombre est recompté ici,
// sans la page. Parc fictif, aucun accès réseau.
const {chromium}=require('playwright');
const assert=require('node:assert/strict');
const {start}=require('./natif-lectures.js'),{parc}=require('./parc-postes.js');
const hosts=parc(2844),view={width:1366,height:900},net=ip=>ip.split('.').slice(0,3).join('.');
const count=async p=>Number(await p.getAttribute('#machineCount','data-count')),ticked=p=>p.getAttribute('#machineSelected','data-count');
const pills=p=>p.locator('#machineColumnTags>div').evaluateAll(l=>l.map(n=>[n.querySelector('span').textContent,Number(n.querySelector('small').textContent.replace(/\D/g,''))]));
const n=f=>hosts.filter(f).length;
const scenarios={
 // Une pastille par critère, avec ce qu’il garde seul. La retirer rend exactement les autres.
 async pastilles(browser){
  const t=await start(browser,{hosts,page:'Postes',viewport:view}),{page}=t;assert(await page.locator('#machineColumnTags').isHidden());
  await page.fill('#machineQuery','site:AA|AB statut:erreur -connexion:joignable');
  const site=h=>['AA','AB'].includes(h.businessSite),bad=h=>h.status==='ERROR',away=h=>h.reachable!=='OK';
  assert.deepEqual(await pills(page),[['Site métier · AA ou AB',n(site)],['État WAPT · Erreur',n(bad)],['Connexion · sauf Joignable',n(away)]]);
  assert.equal(await count(page),n(h=>site(h)&&bad(h)&&away(h)));
  assert.match(await page.locator('#machineColumnTags button').first().getAttribute('title'),new RegExp('Seul, ce critère garde '+n(site)+' postes\\. Sans lui, la liste en compterait '+n(h=>bad(h)&&away(h))+'\\.'));
  await page.getByRole('button',{name:'Retirer le critère Connexion · sauf Joignable'}).click();
  assert.equal(await page.inputValue('#machineQuery'),'site:AA|AB statut:erreur');assert.equal(await count(page),n(h=>site(h)&&bad(h)));
  assert(await page.evaluate(()=>document.activeElement!==document.body),'Le clavier garde sa place');
  // Un mot libre, des guillemets et un critère écrit deux fois se retirent un à un.
  await page.fill('#machineQuery','"Lieu AC" erreur');assert.equal((await pills(page)).length,2);await page.locator('#machineColumnTags button[title^="Retirer"]').first().click();assert.equal((await page.inputValue('#machineQuery')).trim(),'erreur');
  // Le menu Site porte les nombres du relevé et suit la recherche écrite.
  assert.equal(await page.locator('#machineSite option').nth(1).textContent(),'AA ('+n(h=>h.businessSite==='AA')+')');
  await page.selectOption('#machineSite','AC');assert.match(await page.inputValue('#machineQuery'),/site:AC/);assert.equal(await page.inputValue('#machineSite'),'AC');
  await page.fill('#machineQuery','site:AD');assert.equal(await page.inputValue('#machineSite'),'AD');
  // Des guillemets restés ouverts n’avalent ni le menu, ni la recherche guidée.
  await page.fill('#machineQuery','os:"windows 1');await page.selectOption('#machineSite','AB');
  assert.equal(await page.inputValue('#machineQuery'),'os:"windows 1" site:AB');assert.equal(await page.inputValue('#machineSite'),'AB');assert.equal(await count(page),n(h=>/windows 1/i.test(h.os)&&h.businessSite==='AB'));
  await t.click('#machineCriteria');await page.fill('#machineQuery','os:"windows 1');await page.selectOption('#machineField','statut');await page.fill('#machineTerm','erreur');await t.click('#machineAddTerm');
  assert.equal(await page.inputValue('#machineQuery'),'os:"windows 1" statut:erreur');assert.equal(await count(page),n(h=>/windows 1/i.test(h.os)&&h.status==='ERROR'));
  // Sans leur texte, « Actualiser » et « Filtre précédent » se distinguent encore par leur dessin.
  const drawn=id=>page.locator('#machine'+id+' svg').evaluate(n=>n.innerHTML);assert.notEqual(await drawn('Back'),await drawn('Refresh'));await t.end()
 },

 // Ce que personne ne transmet ne se compte pas : ni zéro, ni « tout va bien ». L’écran dit ce qui manque.
 async muet(browser){
  const quiet=hosts.slice(0,400).map(h=>({...h,contact:'',status:'',relationUsers:h.relationUsers.slice(0,1)}));
  const t=await start(browser,{hosts:quiet,page:'Postes',viewport:view}),{page}=t,box=page.locator('#machineHolder');
  if(await page.locator('#machineViewsMore').isVisible())await t.click('#machineViewsMore');
  await page.waitForFunction(()=>[...document.querySelectorAll('#machineChips strong')].every(n=>n.textContent));
  const chips=Object.fromEntries(await page.locator('#machineChips .pc-chip').evaluateAll(l=>l.map(c=>[c.dataset.view,[c.querySelector('strong').textContent,c.querySelector('button').title]])));
  for(const [key,title] of [['livree:erreurs','État WAPT'],['livree:contact','Dernier contact'],['recontacter','Dernier contact']]){assert.equal(chips[key][0],'–',key);assert.match(chips[key][1],new RegExp('Ce relevé ne contient aucune valeur pour « '+title+' »\\. On ne peut rien en conclure\\.'),key)}
  assert.equal(chips['livree:agent'][0],String(quiet.filter(h=>h.version&&h.version!=='2.6.1.17705').length));
  // Un exemple sans réponse reste visible, sans nombre, et dit pourquoi. Il ne se clique pas.
  await t.click('#machineCriteria');
  for(const q of ['statut:erreur','contact:>30j','utilisateur:[conflit]']){const b=page.locator('#machineExamples [data-query="'+q+'"]');assert.equal(await b.locator('strong').innerText(),'–',q);assert(await b.isDisabled(),q);assert((await b.getAttribute('title')).length>30,q)}
  await page.keyboard.press('Escape');
  for(const q of ['contact:>30j','-statut:erreur']){
   await page.fill('#machineQuery',q);assert.equal(await count(page),0);
   assert.match(await box.innerText(),/Ce relevé ne permet pas de répondre[\s\S]*aucune valeur pour/,q);assert.doesNotMatch(await box.innerText(),/Recherche à corriger|Aucun poste ne correspond/);
   assert.equal(await page.getAttribute('#machineQuery','aria-invalid'),'false','La recherche est bien écrite')
  }
  await t.shot('Recherche-muette');
  // Enregistrer cette recherche dirait n’importe quoi du parc : la raison est la bonne.
  await t.click('#machineViewSave');await page.fill('#machineViewName','Sans erreur');assert(await page.locator('#machineViewConfirm').isDisabled());
  assert.match(await page.getAttribute('#machineViewConfirm','title'),/^Ce relevé ne contient aucune valeur pour « État WAPT »/);assert.doesNotMatch(await t.text('#machineViewRecap'),/tout le parc/);await t.end()
 },

 // Adresses, comptes et champs manquants : comptés à la main sur le même relevé.
 async criteres(browser){
  const t=await start(browser,{hosts,page:'Postes',viewport:view}),{page}=t;
  // Réseau majoritaire du site, tiré du relevé, comme le ferait un œil patient.
  const nets={};for(const h of hosts)if(h.ip&&!h.ip.startsWith('169.254.')){const at=nets[h.businessSite]??={};at[net(h.ip).split('.').slice(0,3).join('.')]=(at[net(h.ip)]||0)+1}
  const usual=Object.fromEntries(Object.entries(nets).map(([s,o])=>[s,Object.entries(o).sort((a,b)=>b[1]-a[1])[0][0]]));
  const rules={
   'ip:10.21.0.0/16':h=>h.ip.startsWith('10.21.'),'ip:10.21.0.':h=>h.ip.startsWith('10.21.0.'),'ip:automatique':h=>h.ip.startsWith('169.254.'),'ip:[absent]':h=>!h.ip,
   'utilisateur:[conflit]':h=>new Set(h.relationUsers.map(u=>u.account)).size>1,'inventaire:[absent]':h=>!h.inventory,'agent:[absent]':h=>!h.version,'connexion:[absent]':h=>!h.reachable,
   'ecart:[present]':h=>!!h.siteIssue,'contact:>30j':h=>Date.now()-Date.parse(h.contact)>30*864e5,'agent:<2.6':h=>h.version.startsWith('2.5.'),'uuid:[absent]':h=>!h.uuid
  };
  for(const [text,rule] of Object.entries(rules)){await page.fill('#machineQuery',text);assert(n(rule)>0,text);assert.equal(await count(page),n(rule),text)}
  await page.fill('#machineQuery','ip:[inhabituelle]');const odd=await page.evaluate(()=>wxPostes.visible().map(h=>[h.businessSite,h.ip]));
  assert(odd.length>20&&odd.length<120,'Une minorité : '+odd.length);assert(odd.every(([s,ip])=>net(ip)!==usual[s]));
  assert(hosts.filter((h,i)=>i%97===13&&h.ip&&!h.ip.startsWith('169.254.')).every(h=>odd.some(([s,ip])=>ip===h.ip&&s===h.businessSite)),'Chaque adresse d’un autre site est vue');
  // Groupes WAPT et AD : inconnus tant que le relevé étendu n’est pas lu, jamais « aucun ».
  await page.fill('#machineQuery','groupe:compta');assert.match(await t.text('#machineQueryHint'),/relevé étendu du parc, qui n’a pas été lu/);assert.equal(await count(page),0);
  await page.evaluate(()=>{window.wxEtendu={at:'2026-10-12T08:15:00',data:uuid=>{const i=+uuid.slice(-6);return i>300?null:{groups:i%3?['bureau']:['bureau','compta'],adGroups:i%5?[]:['GG Postes nomades']}}};dispatchEvent(new Event('wxExtended'))});
  // Deux fiches portent le même UUID : ce relevé ne dit pas laquelle il décrit, aucune n’est retenue.
  const sure=k=>hosts.filter(h=>h.uuid&&hosts.filter(x=>x.uuid===h.uuid).length===1&&+h.uuid.slice(-6)<=300&&+h.uuid.slice(-6)%k===0).length;assert.equal(sure(3),99);
  await page.waitForFunction(n=>document.getElementById('machineCount').dataset.count===String(n),sure(3));
  await page.fill('#machineQuery','groupead:nomades');assert.equal(await count(page),sure(5));
  // Non mesuré ne veut pas dire « hors du groupe ». Dans la recherche guidée, chaque groupe se propose seul.
  await page.fill('#machineQuery','-groupe:compta');assert.equal(await count(page),sure(1)-sure(3));
  await t.click('#machineCriteria');await page.selectOption('#machineField','groupe');
  assert.deepEqual(await page.locator('#machineSuggestions option').evaluateAll(l=>l.map(o=>o.value)),['[absent]','[present]','bureau','compta']);await t.end()
 },

 // Les exemples disent combien de postes ils gardent, puis s’ajoutent à la recherche en cours.
 async exemples(browser){
  const t=await start(browser,{hosts,page:'Postes',viewport:view}),{page}=t,shown=()=>page.locator('#machineExamples button').evaluateAll(l=>l.map(b=>[b.dataset.query,Number(b.querySelector('strong').textContent.replace(/\D/g,''))]));
  await t.click('#machineCriteria');const list=await shown();assert(list.length>=9);assert(!list.some(([q])=>q.startsWith('disque')),'Un exemple sans données ne se propose pas');
  for(const [text,found] of list){await page.evaluate(q=>wxPostes.screen.filters.set(q),text);assert.equal(await count(page),found,text)}
  // Une recherche en cours illisible ne garde aucun poste. Un « 0 » dirait que l’exemple n’en trouve pas.
  await page.evaluate(()=>wxPostes.screen.filters.set('contact:>abc'));assert.equal(await page.getAttribute('#machineQuery','aria-invalid'),'true');
  const sample=page.locator('#machineExamples [data-query="statut:erreur"]');assert.equal(await sample.locator('strong').innerText(),'–');assert.match(await sample.getAttribute('title'),/à corriger/);
  await page.evaluate(()=>wxPostes.screen.filters.set('site:AA|AB|AC'));const site=h=>['AA','AB','AC'].includes(h.businessSite);
  const inside=Object.fromEntries(await shown());assert.equal(inside['statut:erreur'],n(h=>site(h)&&h.status==='ERROR'),'Dans la liste actuelle, pas dans le parc');
  await page.locator('#machineExamples [data-query="statut:erreur"]').click();assert.equal(await page.inputValue('#machineQuery'),'site:AA|AB|AC statut:erreur');assert.equal(await count(page),inside['statut:erreur']);
  assert.equal(await page.evaluate(()=>document.activeElement.dataset.query),'statut:erreur','Le bouton reste sous la main');
  await t.shot('Recherche-guidee');await page.keyboard.press('Escape');assert(await page.locator('#machineGuide').isHidden());await t.end()
 },

 // « Filtre précédent » remonte un à un, groupe ouvert compris. Les cases ne bougent pas.
 async retour(browser){
  const t=await start(browser,{hosts,page:'Postes',viewport:view}),{page}=t;assert(await page.locator('#machineBack').isHidden());
  await page.locator('#machineTable tbody input').nth(0).check();await page.locator('#machineTable tbody input').nth(1).check();const kept=await page.evaluate(()=>wxPostes.selected().map(h=>h.name));
  await page.selectOption('#machineSite','AB');await page.evaluate(()=>wxPostes.screen.filters.set('site:AB statut:erreur'));assert.equal(await ticked(page),'2');
  await page.evaluate(()=>{show('Parc');wxPostes.open('site:AC')});assert.equal(await t.on(),'Postes');assert.equal(await page.inputValue('#machineQuery'),'site:AC');assert.equal(await ticked(page),'0','Ouvrir une recherche ne coche rien');
  assert.match(await page.textContent('#machineGroups'),/Sélection avant changement de vue/,'La sélection en cours est mise de côté, pas perdue');
  await page.evaluate(()=>wxPostes.focus(wxSource.current().hosts.slice(5,9),'Groupe d’essai'));assert.equal(await count(page),4);
  for(const want of ['site:AC','site:AB statut:erreur','site:AB','']){await t.click('#machineBack');assert.equal(await page.inputValue('#machineQuery'),want);}
  assert(await page.locator('#machineBack').isHidden());assert.equal(await count(page),2844);
  // Ouvrir un groupe a mis la sélection de côté : elle se rappelle, elle n’est pas perdue.
  assert.equal(kept.length,2);await t.end();
  const s=await start(browser,{hosts,page:'Postes',viewport:view}),p=s.page;await p.locator('#machineTable tbody input').nth(0).check();
  for(const text of ['site:AA','statut:erreur','introuvable'])await p.evaluate(v=>wxPostes.screen.filters.set(v),text);
  for(let i=0;i<3;i++)await s.click('#machineBack');assert.equal(await p.inputValue('#machineQuery'),'');assert.deepEqual(await p.evaluate(()=>wxPostes.selected().map(h=>h.name)),[kept[0]]);await s.end()
 },

 // Rien ne correspond : l’écran nomme chaque filtre et dit combien de postes reviennent en le retirant.
 async vide(browser){
  const t=await start(browser,{hosts,page:'Postes',viewport:view}),{page}=t,box=page.locator('#machineHolder');
  await page.fill('#machineQuery','site:AA statut:erreur contact:>400j');assert.equal(await count(page),0);
  const text=await box.innerText();assert.match(text,/Aucun poste ne correspond aux filtres/);assert.match(text,/2[\s  ]?844 postes sont masqués/);
  const offered=await box.getByRole('button',{name:/^Sans /}).allInnerTexts(),both=n(h=>h.businessSite==='AA'&&h.status==='ERROR');
  assert.equal(offered.length,3);assert.equal(offered[0].trim(),'Sans Dernier contact · il y a plus de 400 jours · '+both,'Le retrait le plus utile d’abord');
  await box.getByRole('button',{name:/^Sans Dernier contact/}).click();assert.equal(await count(page),both);assert.equal(await page.inputValue('#machineQuery'),'site:AA statut:erreur');
  // Une recherche mal écrite n’est pas une liste vide : elle dit quoi corriger et ne masque pas ses mots.
  await page.fill('#machineQuery','site:AA "ouvert');assert.equal(await page.getAttribute('#machineQuery','aria-invalid'),'true');assert.match(await t.text('#machineQueryHint'),/Fermez les guillemets/);assert.match(await box.innerText(),/Recherche à corriger/);
  await box.getByRole('button',{name:'Effacer les filtres'}).click();assert.equal(await count(page),2844);assert.equal(await page.evaluate(()=>document.activeElement.id),'machineQuery');await t.shot('Recherche-vide');await t.end()
 }
};
(async()=>{
 const only=process.argv.slice(2),browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{for(const [name,run] of Object.entries(scenarios))if(!only.length||only.includes(name))try{await run(browser)}catch(e){process.exitCode=1;console.error(name+' · '+e.stack)}}finally{await browser.close()}
 if(!process.exitCode)console.log('Recherche de Postes vérifiée · pastilles, critères, exemples comptés, filtre précédent, liste vide, champs jamais transmis et ouverture sans cocher sur 2 844 postes fictifs.')
})().catch(e=>{console.error(e);process.exitCode=1});
