'use strict';
// Clic droit sur un compte, un groupe, une unité, un site et un paquet, dans chaque vue qui en liste.
// Page assemblée, rendus produits par Rust, parc fictif. Le parcours AD complet est dans test-recette-ad.js.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict'),{chromium}=require('playwright');
const {start}=require('./natif-lectures');
const read=file=>fs.readFileSync(path.join(__dirname,file),'utf8');
const vues=JSON.parse(read('vues.json')),arbre=JSON.parse(read('arbre-ad.json'));

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined});
 try{
  // Un menu ne sait demander que des lectures et des aperçus. Aucun envoi n’y figure.
  {
   const t=await start(browser,{connect:false}),{page}=t;
   const asks=await page.evaluate(()=>wxMenus.asks);
   const refused=JSON.parse(read('../Rust/interface/garde.js').match(/\/\*refus\*\/([\s\S]*?)\/\*refus\*\//)[1]).Studio;
   const previews=op=>/^prepare/.test(op)||op==='manageRelation';
   for(const [module,ops] of Object.entries(asks))assert.deepEqual(ops.filter(op=>refused[module]?.includes(op)&&!previews(op)),[],module);
   assert.deepEqual(await page.evaluate(()=>Object.values(wxMenus.asks).flat().filter(op=>adChanges.has(op))),[]);
   // Même demandé directement, un envoi ne part pas par ce chemin.
   await page.evaluate(()=>show('Annuaire'));await t.answer('open',{...arbre.root,revision:0});
   for(const op of ['accountEnable','accountDisable','groupDelete','directoryEdit'])assert.equal(await page.evaluate(op=>studioView.run(op),op),false,op);
   await t.end()
  }

  for(const [theme,viewport] of [['light',{width:1366,height:768}],['dark',{width:900,height:600}]]){
   const t=await start(browser,{theme,style:{theme},viewport}),{page}=t,menu=page.locator('#wxMenu');
   const suffix='-'+theme;
   const net=texte=>texte.replace(/\s+/g,' ').trim(),sent=()=>page.evaluate(()=>natif.calls.length);
   const open=async cible=>{
    const before=await sent();
    await cible.scrollIntoViewIfNeeded();await cible.click({button:'right'});await menu.waitFor();
    assert.equal(await sent(),before,'Ouvrir un menu n’envoie rien');
    return [net(await menu.locator('.cx-head').last().innerText()),(await menu.locator('button').allInnerTexts()).map(net)]
   };
   const pick=async nom=>{await menu.getByRole('menuitem',{name:nom,exact:true}).click();assert(await menu.isHidden())};
   const close=()=>page.keyboard.press('Escape');
   const last=()=>page.evaluate(()=>{const {action,op,module,form,text}=natif.calls.at(-1);return JSON.parse(JSON.stringify({action,op,module,form,text}))});
   const studio=(name,vue)=>t.answer(name,{...vue,revision:1});
   const aller=async vue=>{await page.waitForFunction(()=>!locked());await page.evaluate(vue=>show(vue),vue)};
   const seen=()=>page.getAttribute('#machineCount','data-count');
   // Toute ligne qui a un menu se rejoint sans souris, par elle-même ou par un bouton qu’elle contient.
   const clavier=async()=>assert.deepEqual(await page.evaluate(()=>[...document.querySelectorAll('#'+page+' [data-object]')].filter(n=>n.getClientRects().length&&
    !n.matches('[tabindex],button,summary')&&!n.querySelector('button,a,input')).map(n=>page+' · '+n.textContent.trim().slice(0,60))),[]);
   // Une tabulation entre dans la liste, les flèches la parcourent, Échap rend le focus à la ligne.
   const fleches=async(lignes,noms,cadre)=>{
    const actif=ligne=>ligne.evaluate(n=>n===document.activeElement);
    // Dans un tableau, elle entre par le cadre et la première flèche désigne la première ligne.
    assert.deepEqual(await lignes.evaluateAll(list=>list.map(n=>n.tabIndex)),noms.map((_,i)=>i||cadre?-1:0),'Une seule tabulation par liste');
    if(cadre){assert.equal(await cadre.getAttribute('tabindex'),'0');await cadre.focus();await page.keyboard.press('ArrowDown')}else await lignes.first().focus();
    for(const [i,nom] of noms.entries()){
     if(i)await page.keyboard.press('ArrowDown');
     assert(await actif(lignes.nth(i)),nom);await page.keyboard.press(i?'ContextMenu':'Shift+F10');
     assert.equal(net(await menu.locator('.cx-head').last().innerText()),nom);await close();assert(await actif(lignes.nth(i)))
    }
    await page.keyboard.press('Home');assert(await actif(lignes.first()));await page.keyboard.press('End');assert(await actif(lignes.last()));
    // Un clic prend le focus sans ajouter de tabulation.
    await lignes.first().click();await page.keyboard.press('ArrowDown');
    assert.deepEqual(await lignes.evaluateAll(list=>list.map(n=>n.tabIndex)),noms.map((_,i)=>i===1?0:-1))
   };
   // Cinq postes sur un site connu de la carte, dont un seul nommé autrement par l’annuaire.
   await page.evaluate(()=>{
    for(const h of wxSource.current().hosts.slice(0,5)){h.site=h.businessSite='VA';h.ou='OU=Véga\\, Nord,OU=Postes,DC=wxdemo,DC=local'}
    wxSource.current().hosts[0].site='Vega-Ad';
    dispatchEvent(new CustomEvent('wxData',{detail:wxSource.current()}))
   });

   // Site, depuis la carte : nombre de postes et signaux du filtre en place.
   await aller('Terrain');await studio('open',vues['Terrain-open']);
   const site=page.locator('#Terrain tbody tr',{hasText:'VA ·'}).first();
   const carte=['Voir dans Postes','Examiner les signaux','Préparer un lot','Préparer un lot des postes en signal','Imprimer la fiche…','Copier le nom'];
   const [tete,gestes]=await open(site);
   assert.match(tete,/^VA · .+ Site · \d+ postes · \d+ postes à examiner$/);assert.deepEqual(gestes,carte);
   await t.shot('Menu-site'+suffix);
   await pick('Examiner les signaux');assert.deepEqual(await last(),{action:'Studio',module:'Terrain',form:{op:'focusFlags',key:'VA'}});
   await t.answer('focusFlags',{},{ok:false,error:'Sans suite.'});
   await open(site);await pick('Imprimer la fiche…');assert.deepEqual(await last(),{action:'Studio',module:'Terrain',form:{op:'sheet',key:'VA'}});
   await t.answer('sheet',{},{ok:false,error:'Sans suite.'});assert(await page.locator('#wxPrint').isHidden());
   // Un lieu sans code WAPT n’a pas zéro poste. Le menu le dit, sans son repère interne.
   const [bati,muets]=await open(page.locator('#Terrain tbody tr[data-object*="@0"]').first());
   assert.match(bati,/^[^@]+ · Démo \S+ Site · sans code WAPT$/);assert.deepEqual(muets,carte);
   for(const nom of carte.slice(0,3))assert.equal(await menu.getByRole('menuitem',{name:nom,exact:true}).getAttribute('title'),'Aucun code WAPT n’est associé à ce lieu.',nom);
   await t.shot('Menu-sans-code'+suffix);await close();await clavier();
   await page.locator('#Terrain').getByRole('button',{name:'Carte',exact:true}).click();
   const repere=page.locator('#Terrain g.geo-site').first();
   assert.deepEqual((await open(repere))[1],carte);await close();

   // Lieu du référentiel : ses postes, sa place sur la carte, son éditeur et ses aperçus.
   await aller('Lieux');await studio('open',vues['Lieux-open']);
   const lieu=page.locator('#Lieux tr[data-object]').first();
   const [nom,lieux]=await open(lieu);
   assert.equal(nom,'VA · Véga Atelier · Démo Albéa Site · 5 postes');
   assert.deepEqual(lieux,['Voir dans Postes','Voir dans Sites et carte','Imprimer la fiche…','Modifier…','Dupliquer…','Copier le nom','Supprimer…']);
   await t.shot('Menu-lieu'+suffix);await clavier();
   await pick('Voir dans Postes');assert.equal(await t.on(),'Postes');assert.equal(await seen(),'5');
   await aller('Lieux');await studio('open',vues['Lieux-open']);
   // Depuis les lieux, la fiche passe par la carte, qui la prépare.
   await open(lieu);await pick('Imprimer la fiche…');assert.equal(await t.on(),'Terrain');
   await studio('open',vues['Terrain-open']);await t.waiting('sheet');assert.deepEqual((await last()).form,{op:'sheet',key:'VA'});
   await studio('sheet',vues['Terrain-sheet']);assert.equal(await page.textContent('#wxPrint h1'),'VA · Véga Atelier');await page.click('#prClose');
   await aller('Lieux');await studio('open',vues['Lieux-open']);
   await open(lieu);await pick('Modifier…');
   await page.waitForFunction(()=>document.activeElement?.name==='label');
   assert.equal(await page.evaluate(()=>document.activeElement.closest('tr').querySelector('[data-op=deletePlace]').dataset.key),'0');
   // Un lieu qui garde des postes ne se supprime pas, et le menu dit pourquoi. Un lieu vide mène à l’aperçu.
   await open(lieu);const retrait=page.locator('#wxMenu').getByRole('menuitem',{name:'Supprimer…',exact:true});
   assert(await retrait.isDisabled());assert.match(await retrait.getAttribute('data-why'),/^218 postes encore sur ce lieu/);await page.keyboard.press('Escape');
   const vide=page.locator('#Lieux tr[data-object*=\'"held":0\']').first(),key=await vide.evaluate(n=>JSON.parse(n.dataset.object).place);
   await open(vide);await pick('Supprimer…');
   assert.deepEqual((await last()).form,{op:'deletePlace',key},'Le menu demande l’aperçu, jamais le retrait');
   await studio('deletePlace',vues['Lieux-deletePlace']);
   assert.match(await t.text('#Lieux'),/Confirmer|Vérifier/);
   // Un aperçu attend sa décision, sans le lieu retiré. Le menu ne propose plus de toucher aux autres.
   assert.deepEqual((await open(lieu))[1],['Voir dans Postes','Voir dans Sites et carte','Imprimer la fiche…','Copier le nom']);
   // Voir sur la carte ouvre l’autre vue, puis choisit le site.
   await pick('Voir dans Sites et carte');assert.equal(await t.on(),'Terrain');
   await studio('open',vues['Terrain-open']);
   await t.waiting('site');assert.deepEqual((await last()).form,{op:'site',key:'VA'});
   await studio('site',vues['Terrain-site']);

   // Unité, compte et groupe de l’annuaire.
   await aller('Annuaire');await studio('open',arbre.combined);
   const unite=page.locator('#Annuaire .ad-item[data-object]').first();
   assert.equal((await open(unite))[0],'DEMO 00 Racine de l’annuaire');await close();
   const compte=page.locator('#Annuaire .ad-results tr[data-object]').first();
   const [qui,actions]=await open(compte);
   assert.equal(qui,'Exemple Utilisateur · verrouillé Entreprise Test › 990001-DEMO Exempleville');
   assert(actions.includes('Déverrouiller…')&&actions.includes('Désactiver…')&&!actions.includes('Réactiver…'));
   await t.shot('Menu-compte'+suffix);
   // Lire la fiche enchaîne deux lectures. La seconde attend la première.
   await pick('Lire la fiche et les groupes');
   assert.deepEqual((await last()).form,{op:'peek',key:'0'});
   await studio('peek',arbre.peekUser);await t.waiting('detail');
   await studio('detail',arbre.userCard);
   assert.equal(await page.evaluate(()=>document.activeElement.className),'card tint ad-card');
   await page.click('#adTab-liens');
   const groupe=page.locator('#Annuaire .ad-card tr[data-object]').first();
   assert.deepEqual(await open(groupe),['Lecture directe Groupe Entreprise Test › 990001-DEMO Exempleville',['Rechercher dans l’annuaire','Copier le chemin','Retirer le compte de ce groupe…']]);
   await t.shot('Menu-groupe'+suffix);
   await pick('Copier le chemin');assert.deepEqual(await last(),{action:'Copy',text:'CN=Lecture directe,OU=990001-DEMO Exempleville,OU=Entreprise Test,DC=wxdemo,DC=local'});
   // Un seul élément encadré à la fois, celui du dernier geste choisi.
   for(const [nom,volet] of [['Corriger la fiche…','ad-directoryEdit'],['Options de sécurité…','ad-accountHarden'],['Déplacer…','ad-userMove']]){
    await open(page.locator('#Annuaire .ad-card>.between[data-object]'));await pick(nom);
    assert.deepEqual(await page.evaluate(()=>[...document.querySelectorAll('.mn-shown')].map(n=>n.className)),['ad-edit '+volet+' mn-shown']);
   }
   await t.shot('Menu-encadre'+suffix);await clavier();
   // Groupes imbriqués : chaque étape d’un chemin a son menu, à la souris comme au clavier.
   await aller('Parc');await aller('Annuaire');await studio('open',arbre.nested);await page.click('#adTab-liens');
   const chemin=page.locator('#Annuaire details',{has:page.locator('summary[data-object]')}).last();
   assert.deepEqual(await open(chemin.locator('summary')),['Équipe indirecte Groupe Entreprise Test › 990001-DEMO Exempleville',['Rechercher dans l’annuaire','Copier le chemin']]);await close();
   await chemin.locator('summary').click();await clavier();
   await fleches(chemin.locator('li'),['Lecture directe','Équipe indirecte'].map(nom=>nom+' Groupe Entreprise Test › 990001-DEMO Exempleville'));
   await open(chemin.locator('li').last());await t.shot('Menu-imbrique'+suffix);await pick('Rechercher dans l’annuaire');
   assert.deepEqual((await last()).form,{op:'findGroup',key:'0/1'});await t.answer('findGroup',{},{ok:false,error:'Sans suite.'});
   // Une étape refusée arrête la suite. La fiche n’est pas lue, rien d’autre ne part.
   await aller('Parc');await aller('Annuaire');await studio('open',arbre.combined);
   await open(compte);await pick('Désactiver…');
   let before=await sent();
   await t.answer('peek',{},{ok:false,error:'Fiche périmée.'});assert.equal(await sent(),before);
   // Quitter la vue l’arrête aussi.
   await open(compte);await pick('Déverrouiller…');await aller('Postes');
   before=await sent();await studio('peek',arbre.peekUser);
   assert.equal(await sent(),before);assert.equal(await t.on(),'Postes');
   // Au retour, l’aperçu lu attend. La suite abandonnée ne reprend pas.
   await aller('Annuaire');assert.equal(await sent(),before);
   // La vue se redessine pendant que le menu est ouvert : la ligne a disparu, le geste aussi.
   await aller('Parc');await aller('Annuaire');await studio('open',arbre.combined);
   await open(compte);await page.evaluate(()=>document.querySelector('#Annuaire .ad-results').remove());
   before=await sent();await pick('Désactiver…');assert.equal(await sent(),before);assert.match(await t.status(),/La liste a changé/);

   // Paquet du dépôt.
   await aller('Depot');await t.click('#depotRefresh');
   await t.answer('catalog',{packages:[{name:'demo-outil',version:'4.2'},{name:'demo-autre',version:''}]});
   const paquet=page.locator('#depotContent [data-object]',{hasText:'demo-outil'});
   assert.deepEqual(await open(paquet),['demo-outil Paquet · version 4.2',['Fiche du paquet','Installations','Suivre cette version','Copier le nom','Copier le nom et la version','Préparer une installation…']]);
   await t.shot('Menu-paquet'+suffix);
   await pick('Installations');assert.equal(await t.on(),'Requetes');
   await t.answer('package',{server:'https://wapt.exemple.invalid',rows:[{name:'PC-LAB-0001',package:'demo-outil',version:'4.2',status:'OK',uuid:'00000000-0000-4000-8000-000000000001'},
    {name:'PC-ABSENT',package:'demo-outil',version:'4.1',status:'OK',uuid:'00000000-0000-4000-8000-000000009999'}]});
   // Un poste du relevé donne ses gestes. Sinon la ligne garde ceux du paquet.
   const lignes=page.locator('#queries tbody tr');
   assert.equal((await open(lignes.first()))[0],'demo-outil');assert(await menu.locator('.cx-head').count()===2);await close();
   assert.equal((await open(lignes.nth(1)))[0],'demo-outil Paquet · version 4.1');await close();await clavier();
   await page.click('[data-query-op=catalog]');await page.click('#q-run');
   await t.answer('catalog',{server:'https://wapt.exemple.invalid',stamp:'30/12/2026 18:05:00',packages:['4.2','4.1','4.0'].map(version=>({name:'demo-outil',version}))});
   await clavier();await fleches(lignes,['4.2','4.1','4.0'].map(v=>'demo-outil Paquet · version '+v),page.locator('#queries .tw-holder'));
   await aller('Depot');await open(paquet);await pick('Préparer une installation…');
   assert.equal(await t.on(),'deploiement');assert.equal(await page.inputValue('#deploy-package'),'demo-outil');
   assert.match(await t.status(),/Vérifiez le dépôt, le paquet publié et les postes du lot/);

   // Site AD et unité du serveur, répartition du tableau de bord, compte d’un poste.
   await aller('Serveur');
   const rang=nom=>page.locator('#serverDesk .sv-row',{hasText:nom}).first();
   assert.deepEqual(await open(rang('Vega-Ad')),['Vega-Ad Site Active Directory · 1 poste',['Voir dans Postes','Copier le nom']]);
   await pick('Voir dans Postes');assert.equal(await seen(),'1');
   await aller('Serveur');await page.getByRole('button',{name:'Unités d’organisation',exact:true}).click();
   const [ou,choix]=await open(rang('Véga'));
   assert.equal(ou,'Véga, Nord Unité d’organisation Postes');assert.deepEqual(choix,['Voir les postes','Copier le nom','Copier le chemin']);await close();
   await clavier();await open(rang('Véga'));await pick('Voir les postes');assert.equal(await seen(),'5');
   // Le même site dans la répartition du tableau de bord et dans un tableau de Supervision.
   const duSite=['Voir dans Postes','Voir dans Sites et carte','Imprimer la fiche…','Copier le nom'];
   await aller('Parc');
   for(const part of [page.locator('#dashboard [data-widget=site] .pa-option',{hasText:'VA'}),page.locator('#Supervision .sv-entry',{hasText:/^VA/}).first()]){
    if(!await part.count()){await aller('Supervision');await page.waitForSelector('#sv-present')}
    assert.deepEqual(await open(part),['VA Site · 5 postes',duSite]);await close();
    const entree=part.locator('xpath=descendant-or-self::button').first();await entree.focus();await page.keyboard.press('Shift+F10');assert(await menu.isVisible());await close();
    assert(await entree.evaluate(n=>n===document.activeElement));
   }
   await open(page.locator('#Supervision .sv-entry',{hasText:/^VA/}).first());await t.shot('Menu-supervision'+suffix);await pick('Voir dans Postes');
   assert.equal(await t.on(),'Postes');assert.equal(await seen(),'5');
   // Et parmi les valeurs d’un champ dans l’analyse du parc.
   await aller('Analyse');await studio('open',vues['Analyse-findValue']);
   assert.deepEqual(await open(page.locator('#Analyse tr[data-object]').first()),['VA Site · 5 postes',duSite]);await t.shot('Menu-analyse'+suffix);await close();await clavier();

   // Fonction coupée : le geste disparaît. Menu coupé : rien ne s’ouvre.
   const off=keys=>page.evaluate(keys=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:keys}})),keys);
   await aller('Annuaire');await studio('open',arbre.combined);
   await off(['accountDisable','unlockAccount','nestedGroups']);
   const reste=(await open(compte))[1];await close();
   assert(!reste.some(g=>/^(Désactiver|Déverrouiller|Groupes imbriqués)/.test(g))&&reste.includes('Réinitialiser le mot de passe…'));
   await off(['context']);await compte.click({button:'right'});assert(await menu.isHidden());await off([]);
   // Lecture seule : consulter reste possible, préparer un envoi attend sa levée.
   await t.click('#wxReadOnly');await t.answer('ReadOnly',{on:true});await open(compte);
   assert.equal(await menu.getByRole('menuitem',{name:'Désactiver…'}).getAttribute('title'),'Lecture seule activée. Désactivez-la en haut de l’écran.');
   assert(await menu.getByRole('menuitem',{name:'Lire la fiche et les groupes'}).first().isEnabled());assert(await menu.getByRole('menuitem',{name:'Examiner avant retrait…'}).isEnabled());
   await close();
   // Au clavier, depuis le bouton de la ligne. Échap rend le focus.
   const bouton=compte.locator('button').last();await bouton.focus();await page.keyboard.press('Shift+F10');
   assert(await menu.isVisible());assert.equal(await page.evaluate(()=>document.activeElement.getAttribute('role')),'menuitem');
   await close();assert(await bouton.evaluate(n=>n===document.activeElement));
   // Un champ garde son propre menu.
   await page.locator('#Annuaire input[name=query]').click({button:'right'});assert(await menu.isHidden());
   await t.end()
  }
  console.log('Clic droit sur compte, groupe, unité, site et paquet : cible, gestes, suites arrêtées, lecture seule, réglages et clavier OK.');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
