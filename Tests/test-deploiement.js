'use strict';
process.env.TZ='Europe/Paris';
// Déploiement : trois modes sur un même lot, préparation depuis Postes, passage au Suivi,
// compteurs du menu et fenêtre étroite. Parc et réponses fictifs, aucun accès réseau.
const {chromium}=require('playwright'),assert=require('node:assert/strict'),{start}=require('./natif-lectures.js');
const uuid=i=>'00000000-0000-4000-8000-'+String(i).padStart(12,'0'),nom=i=>'PC-LAB-'+String(i).padStart(4,'0');
const CATALOGUE={packages:[{name:'demo-agenda',version:'2.1'},{name:'demo-agenda',version:'2.0'},{name:'demo-lecteur',version:'1.4'}]};
const cible=i=>({uuid:uuid(i),name:nom(i),fqdn:nom(i).toLowerCase()+'.wxdemo.local'});
const ENVOIS=['Deploy','DeployConfirm','CampaignPrepare','CampaignPreview'];
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 const codes=Array(40).fill('ready');
 const open=async(o={})=>{
  const t=await start(browser,{codes,...o}),{page}=t;
  return Object.assign(t,{
   go:id=>page.evaluate(id=>show(id),id),
   prefs:v=>page.evaluate(v=>dispatchEvent(new CustomEvent('wxPrefs',{detail:v})),v),
   pick:(...l)=>page.evaluate(l=>wxPostes.useBatch(l,wxSource.current().revision),l),
   picked:()=>page.evaluate(()=>wxPostes.selected().map(h=>h.name).sort()),
   basket:()=>page.evaluate(()=>wxCampagne.basket()),
   band:()=>page.locator('#lotsBand button:visible').evaluateAll(l=>Object.fromEntries(l.map(b=>[b.querySelector('span').textContent,b.querySelector('strong').textContent]))),
   sent:async()=>(await Promise.all(ENVOIS.map(op=>t.calls(op)))).flat().length,
   row:i=>page.locator('#machineTable tbody tr').filter({hasText:nom(i)}),
   // Le journal du Suivi, lu à chaque ouverture.
   journal:()=>t.answer('Studio',{module:'Operations',revision:1,html:'<p>Journal fictif</p>'}),
   // Clavier seul : la ligne, Maj + F10, puis le geste.
   async gesture(i,name){await t.row(i).focus();await page.keyboard.press('Shift+F10');await page.locator('#wxMenu [data-command='+name+']').focus();await page.keyboard.press('Enter')},
   // La demande vise tous les postes cochés. La réponse par défaut les accepte tous.
   async send(op='install',name='demo-agenda',more={}){
    const cibles=await page.evaluate(()=>wxPostes.selected().map(({uuid,name,fqdn})=>({uuid,name,fqdn}))),n=cibles.length;
    if(await page.locator('#deploy-check').isEnabled()){await t.click('#deploy-check');await t.answer('Capabilities',{available:true,version:'2.7.0',actions:['install','audit']})}
    await page.locator('[data-deploy-op='+op+']').click();if(name)await page.fill('#deploy-package',name);await t.click('#deploy-prepare');
    await t.answer('Deploy',{token:'jeton',op,package:name,count:n,question:'Agir sur '+n+' postes ?',targets:cibles});
    await page.fill('#deploy-number',String(n));await t.click('#deploy-send');
    await t.answer('DeployConfirm',more&&{op,package:name,sent:n,failed:0,unknown:0,skipped:0,message:'Envoi terminé. '+n+' demandes acceptées.',rows:cibles.map(c=>({...c,status:'sent',detail:''})),...more},more?{}:{ok:false,error:'Réponse perdue.'})
   }
  })
 };
 try{
  // --- 94. Trois modes, un seul lot.
  let t=await open(),{page}=t;
  assert.equal(await page.locator('#nav [data-go=Lots]').count(),1);assert.equal(await page.locator('#nav [data-go=deploiement],#nav [data-go=Operations]').count(),0);
  await t.go('Postes');await t.pick(0,1,2);await t.click('#openLots');
  assert.equal(await t.on(),'Lots');assert.equal(await t.text('#title'),'Déploiement');assert(await page.isHidden('#sectionWrap'),'le groupe ne se répète pas');
  assert.deepEqual(await page.locator('#pageModes button').allInnerTexts(),['Lots et vagues','Actions à distance','Suivi']);
  await page.evaluate(()=>wxCampagne.add('demo-agenda'));
  const lot={Parc:'40','Dans la vue':'40',Cochés:'3',Masqués:'0',Éligibles:'3',Panier:'1'};
  for(const id of ['Lots','deploiement','Operations','Lots']){
   await page.locator('#pageModes [data-mode-page='+id+']').click();if(id==='Operations')await t.journal();
   assert.equal(await t.on(),id);assert.deepEqual(await t.band(),lot,id);assert.deepEqual(await t.picked(),[nom(1),nom(2),nom(3)]);assert.deepEqual(await t.basket(),['demo-agenda']);
   assert.equal(await page.getAttribute('#nav [data-go=Lots]','aria-current'),'page');await t.shot('deploiement-'+id)
  }
  await t.go('deploiement');await t.click('#lotsBasket');assert.equal(await t.on(),'Lots');assert.equal(await page.evaluate(()=>!!document.activeElement.closest('#cart')),true,'le panier prend le focus');
  // Postes garde ses compteurs dans son panneau, sans le bandeau.
  await t.go('Postes');assert(await page.isHidden('#lotsBand'));await t.click('#machineBatches');assert.equal(await page.locator('#machineBatchPanel #machineSummary button:visible').count(),5);

  // Après l’envoi : le Suivi, le message de fin et le même lot. Un seul envoi.
  await t.go('deploiement');await t.send();await t.journal();
  const fin=(re,kind)=>page.waitForFunction(([re,kind])=>new RegExp(re).test($('status').textContent)&&$('footer').dataset.kind===kind,[re,kind]);
  assert.equal(await t.on(),'Operations');await fin('Envoi terminé\\. 3 demandes acceptées\\.','ok');
  assert.match(await t.text('#Operations #deploy-outcome'),/Dernier envoi Installer · demo-agenda/);assert.equal(await page.evaluate(()=>document.activeElement.textContent),'Dernier envoi');
  assert.deepEqual(await t.picked(),[nom(1),nom(2),nom(3)]);assert.deepEqual(await t.basket(),['demo-agenda']);assert.equal((await t.calls('DeployConfirm')).length,1);
  // Le résultat garde sa mise en forme hors d’Actions à distance : une rangée au large, deux colonnes à 600 pixels.
  const rangees=()=>page.locator('#deploy-outcome .pa-metric').evaluateAll(l=>{const tops=l.map(n=>Math.round(n.getBoundingClientRect().top));return [...new Set(tops)].map(y=>tops.filter(t=>t===y).length)});
  assert.deepEqual(await rangees(),[4]);await t.shot('suivi-apres-envoi');
  const large=page.viewportSize();await page.setViewportSize({width:600,height:900});assert.deepEqual(await rangees(),[2,2]);await t.shot('suivi-apres-envoi-600');await page.setViewportSize(large);
  // Résultat incomplet : le message ne se lit pas comme une réussite. L’issue inconnue relit la file une fois.
  await t.pick(0);await t.go('deploiement');await t.send('audit','',{sent:0,unknown:1,message:'Envoi terminé avec 1 réponse inconnue.',rows:[{...cible(1),status:'unknown',detail:'Sans confirmation du serveur.'}]});
  assert.equal(await t.on(),'Operations');await t.journal();await fin('1 réponse inconnue','warn');
  await t.waiting('tasks');await t.answer('tasks',{uuid:uuid(1),running:null,pending:[],errors:[],done:[],cancelled:[],counts:{}});
  assert.match(await t.text('#deploy-outcome'),/n’a pas montré cette demande/);assert.equal((await t.calls('tasks')).length,1);
  // Réponse perdue : rien ne bascule, l’état reste devant l’action.
  await t.go('deploiement');await t.send('audit','',null);assert.equal(await t.on(),'deploiement');assert(await page.isHidden('#deploy-outcome'));

  // Vue coupée : le premier mode permis s’ouvre et le dit. Le lien coupé reste refusé quand tout est coupé.
  await t.go('Reglages');await t.answer('Studio',{module:'Reglages',revision:1,html:'<p>Réglages fictifs</p>'});await t.prefs({disabled:['Operations']});
  await t.go('Operations');assert.equal(await t.on(),'Lots');assert.match(await t.status(),/« Suivi » est désactivé dans les réglages\. « Lots et vagues » s’ouvre à la place\./);
  assert.deepEqual(await page.locator('#pageModes button').allInnerTexts(),['Lots et vagues','Actions à distance']);
  await t.go('deploiement');await t.send();assert.equal(await t.on(),'deploiement');assert.match(await t.text('#deploiement #deploy-outcome'),/Dernier envoi/);
  await t.prefs({disabled:['Lots']});await t.go('Parc');await page.locator('#nav [data-go=Lots]').click();assert.equal(await t.on(),'deploiement');
  await t.go('Lots');assert.equal(await t.on(),'deploiement');assert(await page.isHidden('#openLots'));
  await t.prefs({disabled:['Lots','deploiement','Operations']});await t.go('Parc');await t.go('Lots');assert.equal(await t.on(),'Parc');assert(await page.isHidden('#nav [data-go=Lots]'));
  await t.prefs({disabled:['followSent']});await t.go('deploiement');await t.send();assert.equal(await t.on(),'deploiement','réglage coupé : l’écran ne change pas');assert(await page.isVisible('#deploiement #deploy-outcome'));
  await t.prefs({disabled:[]});

  // Les identifiants de vue mènent toujours à leur mode, dans Ctrl + K comme dans la console.
  for(const [mot,id,titre] of [['vagues','Lots','Déploiement · Lots et vagues'],['actions distance','deploiement','Déploiement · Actions à distance'],['operations','Operations','Déploiement · Suivi']]){
   await t.go('Parc');await page.keyboard.press('Control+k');await page.fill('#quickInput',mot);
   await page.locator('#quickRows button').filter({hasText:titre}).click();assert.equal(await t.on(),id,mot);if(id==='Operations')await t.journal()
  }
  // Une archive .wapt s’examine au Dépôt privé, à côté de construire, signer et publier.
  await t.go('Parc');await page.keyboard.press('Control+k');await page.fill('#quickInput','examiner .wapt');await page.locator('#quickRows button').filter({hasText:'Examiner un fichier .wapt'}).click();
  assert.equal(await t.on(),'Depot');assert.equal((await t.calls('Inspect')).length,0,'aucun fichier demandé sans clic');await page.keyboard.press('Enter');
  const LU='demo-agenda    2.1\r\nMaturité    PROD\r\n<img src=x onerror=alert(1)>';
  await t.answer('Inspect',{text:LU,package:'demo-agenda',version:'2.1',signed:true,compare:{state:'newer',text:'Publiée : 2.0.'}});
  assert.match(await t.text('#dpArchive'),/demo-agenda 2\.1 Supérieure Signature présente Publiée : 2\.0\. Contenu du paquet demo-agenda 2\.1 Maturité PROD <img/);assert.equal(await page.locator('#dpArchive img').count(),0);
  assert.equal(await page.getAttribute('#dpAuthor [aria-current=step]','data-step'),'source','examiner ne change pas d’étape');await t.shot('depot-examen');
  await page.getByRole('button',{name:'Copier le contenu'}).click();assert.equal((await t.calls('Copy')).at(-1).text,LU);
  await page.locator('#dpContent').getByRole('button',{name:'Enregistrer…'}).click();await t.waiting('SaveList');assert.equal((await t.calls('SaveList')).at(-1).text,LU);await t.answer('SaveList',{message:'Fichier enregistré.'});
  await t.go('Toolbox');assert.equal(await page.locator('#at-paquet-tab').count(),0);await t.end();

  // --- 95. Un lot depuis une ligne de Postes.
  t=await open();page=t.page;await t.go('Postes');
  await t.gesture(5,'basket');assert.match(await t.text('#lotsPick'),/Lecture du catalogue…/);assert.equal((await t.calls('catalog')).length,1);
  // Lecture refusée : la raison, puis un nouvel essai à la demande.
  await t.answer('catalog',{},{ok:false,error:'Droits insuffisants (403).'});assert.match(await t.text('#lotsPickSaid'),/Catalogue non lu\. Droits insuffisants \(403\)\./);assert(await page.isDisabled('#lotsPickAdd'));
  await t.click('#lotsPickRead');await t.waiting('catalog');assert(await page.isVisible('#lotsPickStop'));await t.answer('catalog',CATALOGUE);
  assert.equal(await page.isChecked('#lotsPickCheck'),true,'premier poste d’un lot vide');await t.shot('panier-depuis-postes');
  await page.locator('#lotsPickList-list,#lotsPick').getByText('demo-lecteur').first().click();await t.click('#lotsPickAdd');
  assert.equal(await t.on(),'Postes');assert.deepEqual(await t.basket(),['demo-lecteur']);assert.deepEqual(await t.picked(),[nom(5)]);assert.match(await t.status(),/demo-lecteur au panier · 1 paquet, 1 poste coché\. Rien n’est envoyé\./);
  // Catalogue déjà lu : aucune seconde lecture. Le lot garde ses postes, sauf accord donné ici.
  await t.gesture(6,'basket');assert.equal((await t.calls('catalog')).length,2);assert.match(await t.text('#lotsPick'),/1 poste coché, sans PC-LAB-0006\./);assert.equal(await page.isChecked('#lotsPickCheck'),false);
  await page.locator('#lotsPick').getByText('demo-lecteur').first().click();await t.click('#lotsPickAdd');assert.match(await t.text('#lotsPickSaid'),/déjà dans le panier/);assert(await page.isVisible('#lotsPick'));
  await page.locator('#lotsPick').getByText('demo-agenda').first().click();await t.click('#lotsPickAdd');assert.deepEqual(await t.basket(),['demo-lecteur','demo-agenda']);assert.deepEqual(await t.picked(),[nom(5)]);
  // Un nouveau relevé remplace les fiches : la fenêtre ouverte sur l’ancienne se ferme.
  await t.gesture(6,'basket');await page.evaluate(()=>dispatchEvent(new CustomEvent('wxData',{detail:wxSource.current()})));assert(await page.isHidden('#lotsPick'));assert.deepEqual(await t.basket(),['demo-lecteur','demo-agenda']);
  // Échap ne change rien.
  await t.pick(4);await t.gesture(6,'basket');await page.keyboard.press('Escape');assert(await page.isHidden('#lotsPick'));assert.deepEqual(await t.picked(),[nom(5)]);

  // Ctrl + K propose les deux gestes sur le poste nommé, depuis n’importe quel écran.
  await t.go('Parc');
  for(const [mot,geste] of [['lot','Cocher et ouvrir Lots et vagues'],['panier','Ajouter un paquet au panier…']]){
   await page.keyboard.press('Control+k');await page.fill('#quickInput',mot+' pc-lab-0007');
   const ligne=page.locator('#quickRows button').filter({hasText:geste+' · PC-LAB-0007'});assert.equal(await ligne.count(),1,mot);
   if(mot==='panier'){await ligne.click();assert.match(await t.text('#lotsPick'),/1 poste coché, sans PC-LAB-0007\./)}
   await page.keyboard.press('Escape')
  }
  assert.equal(await t.on(),'Parc');assert.deepEqual(await t.picked(),[nom(5)]);await t.go('Postes');

  // Glisser la ligne sur « Lot » : le poste est coché, l’écran s’ouvre, rien ne part.
  await t.row(3).dragTo(page.locator('#openLots'));
  assert.equal(await t.on(),'Lots');assert.deepEqual(await t.picked(),[nom(3),nom(5)]);assert.match(await t.status(),/PC-LAB-0003 est coché · 2 postes cochés\. Rien n’est envoyé\./);
  // Un glisser annulé, lâché ailleurs ou sur un champ ne change rien.
  await t.go('Postes');const avant=await t.page.evaluate(()=>[wxPostes.selected().length,document.body.dataset.page,$('target').value]);
  const boite=await t.row(4).boundingBox(),but=await page.locator('#openLots').boundingBox();
  await page.mouse.move(boite.x+300,boite.y+10);await page.mouse.down();await page.mouse.move(but.x+20,but.y+12,{steps:8});
  await page.waitForFunction(()=>document.body.dataset.drag==='lot');assert.equal(await page.locator('#openLots[data-over]').count(),1);await t.shot('glisser');
  await page.keyboard.press('Escape');await page.mouse.up();await page.waitForFunction(()=>!document.body.dataset.drag);
  assert.equal(await page.locator('#openLots[data-over]').count(),0);
  await t.row(4).dragTo(page.locator('#machineQuery'));await t.row(4).dragTo(page.locator('#target'));
  assert.deepEqual(await page.evaluate(()=>[wxPostes.selected().length,document.body.dataset.page,$('target').value]),avant);assert.equal(await page.inputValue('#machineQuery'),'');
  // Le même geste au clavier.
  await t.gesture(7,'lot');assert.equal(await t.on(),'Lots');assert.deepEqual(await t.picked(),[nom(3),nom(5),nom(7)]);
  assert.equal(await t.sent(),0,'aucun envoi préparé');
  // Réglage coupé : ni glisser, ni gestes.
  await t.go('Postes');assert.equal(await t.row(8).getAttribute('draggable'),'true');await t.prefs({disabled:['lotPrepare']});assert.equal(await t.row(8).getAttribute('draggable'),'false','réglage coupé : la ligne ne se glisse plus');await t.row(8).dragTo(page.locator('#openLots'));assert.equal(await t.on(),'Postes');assert.deepEqual(await t.picked(),[nom(3),nom(5),nom(7)]);
  await t.row(8).focus();await page.keyboard.press('Shift+F10');assert.equal(await page.locator('#wxMenu [data-command=basket]:visible,#wxMenu [data-command=lot]:visible').count(),0);await page.keyboard.press('Escape');
  await t.prefs({disabled:[]});await t.end();

  // Compteurs du menu : inconnus, ils restent masqués. Connus, un zéro se lit.
  const menu=t=>t.page.locator('#nav .nav-count').evaluateAll(l=>l.map(n=>n.textContent)),label=(t,id)=>t.page.getAttribute('#nav [data-go='+id+']','aria-label');
  t=await open({connect:false});assert.deepEqual(await menu(t),[]);assert.equal(await label(t,'Postes'),'Postes');await t.end();
  t=await open();assert.deepEqual(await menu(t),['40','Lot 0'],'le Suivi reste inconnu sans reçus lus');assert.equal(await label(t,'Postes'),'Postes · 40');
  await t.pick(0,1);assert.deepEqual(await menu(t),['40','Lot 2']);assert.equal(await label(t,'Lots'),'Déploiement · Lot 2');
  const recus=(items,unreadable=false)=>t.page.evaluate(sends=>dispatchEvent(new CustomEvent('wxSent',{detail:{sends}})),{items,foreign:0,unreadable,unavailable:false});
  const recu=id=>({id,op:'install',label:'Installer',package:'demo-agenda',date:'30/12/2026 14:05',total:1,left:1,names:[nom(1)],missing:0});
  await recus([recu('1'),recu('2')]);assert.deepEqual(await menu(t),['40','Lot 2 · Suivi 2']);
  await recus([]);assert.deepEqual(await menu(t),['40','Lot 2 · Suivi 0']);
  await recus([],true);assert.deepEqual(await menu(t),['40','Lot 2'],'reçus illisibles');
  await t.prefs({disabled:['navCounts']});assert.deepEqual(await menu(t),[]);await t.prefs({disabled:['Operations']});assert.deepEqual(await menu(t),['40','Lot 2']);await t.end();

  // --- 97. Fenêtre étroite : la recherche, la cible, le lot avec son mot et l’état WAPT.
  const bar=t=>t.page.locator('body>header :is(button,input):visible').evaluateAll(l=>l.map(n=>n.id));
  for(const width of [1280,701])for(const theme of ['light']){t=await open({viewport:{width,height:800},theme});assert.deepEqual(await bar(t),['finder','target','openLots','apiOpen','wxReadOnly','wxTheme','accountBtn'],'barre à '+width);assert.match(await t.text('#openLots'),/^Lot 0$/);await t.end()}
  for(const [width,theme] of [[699,'light'],[600,'dark'],[375,'light']]){
   t=await open({viewport:{width,height:800},theme});page=t.page;assert.deepEqual(await bar(t),['finder','target','openLots','apiOpen','headMore'],'barre à '+width);assert.match(await t.text('#openLots'),/^Lot 0$/);
   assert.equal(await page.evaluate(()=>{const h=document.querySelector('header');return h.scrollWidth-h.clientWidth}),0);
   await page.locator('#headMore').focus();await page.keyboard.press('Enter');assert.equal(await page.getAttribute('#headMore','aria-expanded'),'true');
   assert.deepEqual(await page.locator('#headExtra button:visible').evaluateAll(l=>l.map(n=>n.id)),['wxReadOnly','wxTheme','accountBtn']);await t.shot('barre-'+width);
   await page.keyboard.press('Escape');assert.equal(await page.getAttribute('#headMore','aria-expanded'),'false');assert.equal(await page.evaluate(()=>document.activeElement.id),'headMore');
   await t.click('#headMore');await t.click('#wxTheme');assert(await page.isVisible('#wxThemeMenu'));await page.keyboard.press('Escape');assert(await page.isHidden('#wxThemeMenu'));
   await t.click('#accountBtn');assert.equal(await t.on(),'Compte');assert(await page.isHidden('#headExtra'));await t.end()
  }
  // Bandeau continu, deux colonnes à 600 pixels et le même ordre de lecture que sur grand écran.
  const ordre=(page,q)=>page.locator(q).evaluateAll(l=>{
   const at=l.map((n,i)=>({i,r:n.getBoundingClientRect()})),rows=[...new Set(at.map(x=>Math.round(x.r.top)))].sort((a,b)=>a-b);
   return {cols:at.filter(x=>Math.round(x.r.top)===rows[0]).length,order:at.sort((a,b)=>Math.round(a.r.top)-Math.round(b.r.top)||a.r.left-b.r.left).map(x=>x.i)}
  });
  for(const [width,cols] of [[1280,4],[600,2]]){
   t=await open({viewport:{width,height:800}});page=t.page;await t.pick(0,1,2);await t.go('deploiement');
   const points=await ordre(page,'#avant dl>div');assert.equal(points.cols,cols);assert.deepEqual(points.order,[0,1,2,3,4,5,6,7]);
   const band=await ordre(page,'#lotsBand button');assert.equal(band.cols,6,'une seule ligne');assert.deepEqual(band.order,[0,1,2,3,4,5]);
   await t.click('#deploy-check');await t.answer('Capabilities',{available:true,version:'2.7.0',actions:['install','remove','audit','update']});
   const choix=await ordre(page,'#deploiement .pa-picker>button:visible');assert.equal(choix.cols,width===600?2:3);assert.deepEqual(choix.order,choix.order.map((_,i)=>i));
   await page.evaluate(()=>$('main').scrollTop=600);
   const stuck=await page.evaluate(()=>[$('lotsBand').getBoundingClientRect().top-$('main').getBoundingClientRect().top,document.documentElement.scrollWidth-innerWidth]);assert(Math.abs(stuck[0])<=1,'le bandeau reste en haut');assert(stuck[1]<=0);await t.shot('bandeau-'+width);await t.end()
  }
  // Une annonce brève pour la sélection, une pour le filtre. Rien quand le relevé arrive.
  t=await open();page=t.page;const said=()=>t.text('#wxSay').catch(()=>''),heard=re=>page.waitForFunction(re=>new RegExp(re).test($('wxSay')?.textContent),re);
  await t.go('Postes');await page.waitForTimeout(700);assert.doesNotMatch(await said(),/Vue|Sélection/);
  await t.pick(0,1,2,3);await heard('Sélection, 4 postes');await page.fill('#machineQuery','site:Est');await heard('Vue, \\d+ postes sur 40');await heard('hors du filtre');
  assert.equal(await page.locator('#machineSelected[aria-live],#machineBatchSummary[aria-live],#waveSummary[aria-live]').count(),0,'une seule voix');
  await t.prefs({disabled:['speak']});await t.end();
  console.log('Déploiement OK · trois modes, panier depuis Postes, glisser, passage au Suivi, compteurs, 600 pixels')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
