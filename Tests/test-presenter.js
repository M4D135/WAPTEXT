'use strict';
// Composer, contrôler, projeter et exporter une présentation. Parc, comptes, lieux et réponses natives fictifs.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium}=require('playwright');
function bridge(){
 const handlers=[],server='https://wapt.example.invalid',windowsUser='demo',now=Math.floor(Date.now()/1000);
 window.sent=[];window.versions=[];window.letters=[];window.fault='';
 const pad=n=>String(n).padStart(2,'0'),stamp=ago=>{const d=new Date(Date.now()-ago);return pad(d.getDate())+'/'+pad(d.getMonth()+1)+'/'+d.getFullYear()+' '+pad(d.getHours())+':'+pad(d.getMinutes())+':'+pad(d.getSeconds())};
 let revision=0;window.saved=null;window.age=60000;
 const sites=[['LY','Lyra','Villefictive'],['VG','Vega','Bourgtest'],['AL','Altair','Villetest']];
 const hosts=Array.from({length:43},(_,i)=>{const s=sites[i<20?0:i<40?1:2];return {name:'PC-FICTIF-'+i,fqdn:'pc-fictif-'+i+'.wxdemo.invalid',uuid:'00000000-0000-4000-8000-'+String(i).padStart(12,'0'),
  site:s[0],siteName:s[1],siteTown:s[2],user:'DEMO\\camille.essai'+i,reachable:i%4!==0,status:i%6===0?'ERROR':'OK',version:'2.6.1',model:'Station 15',os:'Windows 11',contact:new Date(Date.now()-3600000).toISOString(),audit:i<2?'ERROR':'OK'}});
 const ad=fresh=>({probes:[],adWidgets:[{id:'adw-1',title:'Comptes verrouillés',section:'Annuaire',type:'number',metricLabel:'Verrouillés',scope:'Unité fictive',ttlMinutes:30,threshold:null,at:now-(fresh?10:7200),expiresAt:now+(fresh?1800:-3600),partial:false,total:50,value:fresh?9:7,rows:[],history:[]}]});
 window.board=()=>({active:'b1',boards:[{id:'b1',title:'Vue du lundi',slides:[],widgets:[['w1','total'],['w2','error'],['w3','site','bar'],['w4','auditError'],['w5','adw-1'],['w6','adw-9']].map(([id,metric,type='number'],i)=>({id,metric,type,
  title:['Postes','Erreurs','Postes par site','Audits en erreur','Comptes verrouillés','Relevé retiré'][i],section:i<4?'Parc':'Annuaire',size:'compact',filter:'all',limit:8,threshold:i===1?5:null}))},
  {id:'b2',title:'Second tableau',slides:[],widgets:[{id:'w1',metric:'total',type:'number',title:'Total',section:'Parc',size:'compact',filter:'all',limit:8,threshold:null}]}]});
 window.saved=window.board();
 window.figure=window.figure||{land:[[10,10,300,20,320,300,40,320]],looks:[{color:'#397454',word:'Conforme',points:[-24,-14,24,-14,24,14,-24,14]},{color:'#c13453',word:'Erreur',points:[-24,-14,24,-14,24,14,-24,14]}],
  pins:[{x:120,y:100,ax:120,ay:100,label:'LY',count:'20',look:1},{x:220,y:200,ax:180,ay:180,label:'VG',count:'20',look:0}],note:'Site de rattachement, pas position du poste · 43 postes'};
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')handlers.push(fn)},
  postMessage(v){
   const {action,op}=v;window.sent.push(structuredClone(v));
   const answer=(data={},error='')=>setTimeout(()=>handlers.forEach(fn=>fn({data:{action,data,ok:!error,error}})),8);
   if(action==='Init')return answer({api:true,page:'Supervision',accounts:[],active:'',portableSave:true,style:{theme:window.dark?'dark':'light'},connection:{server,windowsUser}});
   if(action==='SupervisionDemo')return answer({hosts});
   if(action==='Api'&&op==='probe')return answer({server,windowsUser});
   if(action==='Api'&&(op==='connect'||op==='hosts'))return answer({server,user:windowsUser,hosts,stamp:stamp(window.age),revision:++revision,supervision:window.saved,supervisionBridge:ad(false)});
   if(['ApiLogout','SaveStyle'].includes(action))return answer();
   if(action==='SaveSupervision'){if(window.fault)return answer({},window.fault);window.saved=structuredClone(v.supervision);return answer({supervision:window.saved,...(window.versionsIssue?{versionsIssue:window.versionsIssue}:{})})}
   if(action==='BoardMemory')return answer(op==='versions'?{versions:window.versions}:{letters:window.letters});
   if(action==='RefreshAdMetrics')return window.adFault?answer({},window.adFault):answer({supervisionBridge:ad(true),message:'Relevé terminé'});
   if(action==='ExportPresentation')return answer({bytes:2048,path:'Bilan.'+v.format});
   if(action==='ExportTable')return answer({message:'Fichier enregistré.'});
   if(action==='Studio'&&v.form?.op==='figure')return window.noMap?answer({},'Aucun site placé sur la carte.'):answer({figure:window.figure});
   answer({},'Vue absente du banc.')
  }
 }
}
(async()=>{
 const html=fs.readFileSync(path.resolve(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true}),errors=[],shots=process.env.WX_SCREENS;
 const open=async(width,height,dark=false)=>{
  const page=await browser.newPage({viewport:{width,height},locale:'fr-FR',timezoneId:'Europe/Paris'});
  page.setDefaultTimeout(5000);page.on('pageerror',e=>errors.push(e.message));page.on('request',r=>errors.push(r.url()));await page.route('**/*',r=>r.abort());
  const figure=process.env.WX_FIGURE?fs.readFileSync(process.env.WX_FIGURE,'utf8'):'null';
  await page.setContent(html.replace('<script>',()=>'<script>window.dark='+dark+';window.figure='+figure+';('+bridge.toString()+')()</script><script>'));
  const ready=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());await page.waitForFunction(()=>window.sent.some(v=>v.action==='Init'));await ready();
  await page.locator('#Supervision').getByRole('button',{name:'Charger le parc',exact:true}).click();await ready();await page.click('#apiSubmit');await ready();
  await page.waitForFunction(()=>document.querySelectorAll('#Supervision .sv-card').length===6&&!window.wxBusy());return page
 };
 const page=await open(1366,768),shot=async(name,p=page)=>{if(shots)await p.screenshot({path:path.join(shots,name+'.png')})};
 const E='#wxPresentation',D='dialog.sv-board-dialog[open]',btn=(name,where=E)=>page.locator(where).getByRole('button',{name,exact:true}),click=(name,where)=>btn(name,where).click();
 const sent=(action,op)=>page.evaluate(([a,o])=>window.sent.filter(v=>v.action===a&&(!o||(v.op||v.form?.op)===o)),[action,op]);
 const until=async(action,n)=>page.waitForFunction(([a,n])=>window.sent.filter(v=>v.action===a).length===n&&!window.wxBusy(),[action,n]);
 const more=async name=>{await page.click('#sv-more>summary');await click(name,'#sv-more')};
 const text=page.getByLabel('Texte de la diapo',{exact:true}),title=page.getByLabel('Titre du texte',{exact:true}),notes=page.getByLabel('Notes de l’orateur',{exact:true}),state=()=>page.locator(E+' .pr-state').innerText();
 const edit=async()=>{await page.click('#sv-present');await page.waitForSelector(E)};
 try{
  // 1. Couverture proposée à la première composition, puis modifiable comme une autre page.
  await edit();assert(await btn('Insérer la couverture').isVisible());await click('Insérer la couverture');
  const cover=await text.inputValue();
  assert.equal(await title.inputValue(),'Vue du lundi');assert.match(cover,/^Relevé du \d\d\/\d\d\/\d{4} \d\d:\d\d/);
  for(const part of ['Source : ','Périmètre : ','\nNombre de postes : 43'])assert(cover.includes(part),cover);
  assert.equal(await page.locator(E+' .pr-mini').first().getAttribute('aria-label')!==null,true);
  await shot('Couverture');
  await text.fill(cover+'\nComité fictif');await title.fill('Point du lundi');await text.blur();
  assert.match(await page.locator(E+' .pr-area .pr-prose').innerText(),/Point du lundi[\s\S]*Comité fictif/);
  await btn('Couverture').first().click();assert.match(await state(),/déjà là/);

  // 2. Page de fin écrite depuis le relevé : seuil, mesure expirée, source absente, petit effectif. Aucun nom de poste.
  await btn('Points à suivre').first().click();
  const end=await text.inputValue();
  assert.match(end,/Erreurs : 8, seuil de 5 atteint\. Relevé WAPT, \d\d\/.*À faire : traiter, puis relire le parc/);
  assert.match(end,/Audits en erreur : moins de 5 postes\..*À faire : confirmer cet effectif/);
  assert.match(end,/Comptes verrouillés : mesure expirée\. Annuaire, \d\d\/.*À faire : relire ce widget/);
  assert.match(end,/Relevé retiré : aucune donnée/);assert(!/PC-FICTIF|essai\d/.test(end));
  await shot('Points-a-suivre');
  await text.fill(end.split('\n').slice(1).join('\n'));await text.blur();assert(!/Erreurs : 8/.test(await page.locator(E+' .pr-area .pr-prose').innerText()));
  await click('Annuler');assert.match(await page.locator(E+' .pr-area .pr-prose').innerText(),/Erreurs : 8/,'Annuler rend la page automatique');

  // 3. Texte libre, notes et carte figée : une seule demande, sans nom de poste.
  await click('Ajouter une diapo');await click('Texte');await title.fill('À retenir');await text.fill('Deux lignes\nseulement');await text.blur();
  await notes.fill('Rappeler le calendrier fictif');await notes.blur();
  await click('Ajouter une diapo');await click('Carte des sites');await page.waitForSelector(E+' .pr-area .pr-land');
  await shot('Carte');
  assert.match(await page.locator(E+' .pr-area svg').textContent(),/Site de rattachement, pas position du poste/);
  await page.keyboard.press('PageUp');await page.keyboard.press('PageDown');
  const maps=await sent('Studio','figure');assert.equal(maps.length,1);assert.equal(maps[0].selected.length,43);assert(!JSON.stringify(maps).includes('PC-FICTIF'));

  // 4. Contrôle avant la salle. Le refus d’enregistrer s’y lit, chaque ligne ouvre sa page, rien ne bloque.
  await click('Ajouter une diapo');await page.evaluate(()=>{window.fault='Enregistrement refusé'});await click('Présenter');
  const review=page.locator(E+' .pr-review');await review.waitFor();
  const lines=(await review.locator('.pr-line').allInnerTexts()).join('\n');
  for(const part of [/vide\./,/Comptes verrouillés : .*(expiré|dépassé)/,/Relevé retiré : source indisponible/,/Audits en erreur : /,/enregistr/])assert.match(lines,part,lines);
  assert.match(await review.innerText(),/Relevé du \d\d\/\d\d\/\d{4}/);assert(await btn('Présenter malgré tout').isDisabled());
  await shot('Controle');
  await page.evaluate(()=>{window.fault=''});await click('Enregistrer la composition');await review.waitFor();
  assert(!/enregistr/.test((await review.locator('.pr-line').allInnerTexts()).join('\n')));
  const doc=await page.evaluate(()=>window.saved),stored=doc.boards[0].slides;
  assert.equal(doc.version,2);assert.equal(stored.find(s=>s.notes).notes,'Rappeler le calendrier fictif');
  const auto=stored.flatMap(s=>s.items).find(i=>i.auto);assert.deepEqual(Object.keys(auto).sort(),['auto','h','id','kind','w','x','y'],'Aucun chiffre du relevé dans la page automatique');
  assert.match(stored[0].items[0].stamp,/^\d\d\/\d\d\/\d{4}/);assert(!/rows|land|PC-FICTIF/.test(JSON.stringify(doc)));
  // Une ligne mène à la page, Échap ferme le panneau sans projeter.
  await review.locator('button.pr-line',{hasText:'Audits en erreur'}).first().click();assert(await review.isHidden());assert.equal(await page.locator(E+' .pr-area .pr-tile[data-selected]').getAttribute('aria-label'),'Audits en erreur');
  await click('Présenter');await review.waitFor();await page.keyboard.press('Escape');assert(await review.isHidden());assert.equal(await page.locator(E+' .pr-read:visible').count(),0);
  // Relire depuis le panneau, avec le résultat du widget ; un échec se lit au même endroit.
  await click('Présenter');await review.waitFor();await page.evaluate(()=>{window.adFault='Contrôleur fictif injoignable'});
  await review.getByRole('button',{name:/^Relire 2 widgets/}).click();await page.waitForFunction(()=>/injoignable[\s\S]*toujours expiré/.test(document.querySelector('.pr-outcome').textContent));
  await page.evaluate(()=>{window.adFault=''});await review.getByRole('button',{name:/^Relire 2 widgets/}).click();
  await page.waitForFunction(()=>/Comptes verrouillés : relu, 9/.test(document.querySelector('.pr-outcome').textContent));
  assert(!/expiré/.test((await review.locator('.pr-line').allInnerTexts()).join('\n')));
  // Pages vides retirées en une fois, après confirmation.
  const pagesBefore=await page.locator(E+' .pr-mini').count();await review.getByRole('button',{name:'Retirer 1 page vide'}).click();
  assert.equal(await page.locator(E+' .pr-mini').count(),pagesBefore);await review.getByRole('button',{name:'Confirmer le retrait de 1 page vide'}).click();
  assert.equal(await page.locator(E+' .pr-mini').count(),pagesBefore-1);
  await review.getByRole('checkbox',{name:'Continuer malgré tout'}).check();await click('Présenter malgré tout');
  const room=page.locator(E+' .pr-read');await room.waitFor();
  await page.keyboard.press('Home');assert.match(await room.locator('.pr-caution').innerText(),/^À vérifier : /);
  await shot('Projection');
  const count=await page.locator(E+' .pr-read select option').count();
  for(let i=0;i<count;i++){assert(!/Rappeler le calendrier/.test(await room.innerText()),'Notes visibles dans la salle');await page.keyboard.press('PageDown')}
  await page.keyboard.press('Escape');

  // 5. Fichiers : page courante seule, options Excel et PowerPoint, notes confiées à Rust, réserve comprise.
  await until('ExportPresentation',0);const format=page.getByLabel('Format d’export',{exact:true});
  const accept=async()=>{if(await review.isVisible()){await review.getByRole('checkbox',{name:'Continuer malgré tout'}).check();await click('Exporter malgré tout')}};
  await click('Options');await shot('Options-export');await page.getByRole('checkbox',{name:'Une feuille par section'}).check();await page.getByRole('checkbox',{name:'Graphiques PowerPoint'}).check();await click('Options');
  await format.selectOption('xlsx');await click('Exporter');await accept();await until('ExportPresentation',1);
  await format.selectOption('pptx');await click('Exporter');await accept();await until('ExportPresentation',2);
  await page.locator(E+' .pr-mini').first().click();await click('Options');await click('Exporter cette diapo en PDF');await accept();await until('ExportPresentation',3);
  const [xlsx,pptx,one]=await sent('ExportPresentation');
  assert.equal(xlsx.report.sections,true);assert(!('charts' in xlsx.report));assert.equal(pptx.report.charts,true);assert(!('sections' in pptx.report));
  assert.equal(pptx.report.slides.find(s=>s.notes).notes,'Rappeler le calendrier fictif');assert.match(pptx.report.warning,/^À vérifier : /);
  assert(pptx.report.map.land.length>0&&pptx.report.slides.flatMap(s=>s.items).filter(i=>i.kind==='text').every(i=>i.title&&typeof i.text==='string'&&!i.auto&&!i.stamp));
  assert.equal(one.single,true);assert.equal(one.format,'pdf');assert.equal(one.report.slides.length,1);assert.equal(one.report.slides[0].items[0].title,'Point du lundi');assert.equal(one.report.date,pptx.report.date);assert.equal(one.report.context,pptx.report.context);
  assert(!/PC-FICTIF|camille/.test(JSON.stringify([xlsx,pptx,one])));
  if(shots)fs.writeFileSync(path.join(shots,'rapport.json'),JSON.stringify(pptx.report));

  // 6. Version anonyme : aperçu, annulation sans fichier, correspondance hors du rapport.
  const textPage=page.locator(E+' .pr-mini').nth(await page.evaluate(()=>window.saved.boards[0].slides.findIndex(s=>s.notes)));
  await textPage.click();await page.locator(E+' .pr-area .pr-tile').first().click();await text.fill('Voir PC-FICTIF-3 à Lyra avec camille.essai3 et 3 postes');await text.blur();
  await click('Options');await page.getByRole('checkbox',{name:'Version anonyme'}).check();await click('Options');
  await click('Exporter');await accept();
  const preview=page.locator('dialog.pt-dialog[open]');await preview.waitFor();await shot('Version-anonyme');
  assert(!/PC-FICTIF|camille|Vega|Villefictive/.test(await preview.locator('.pt-list').innerText()));assert.match(await preview.innerText(),/1 page de notes retirée · 1 carte retirée/);
  await click('Annuler','dialog.pt-dialog');await page.waitForFunction(()=>/Export annulé/.test(document.querySelector('#wxPresentation .pr-state').textContent));assert.equal((await sent('ExportPresentation')).length,3);
  await click('Exporter');await accept();await preview.waitFor();await click('Exporter la version anonyme','dialog.pt-dialog');await until('ExportPresentation',4);
  const secret=(await sent('ExportPresentation'))[3],body=JSON.stringify(secret.report);
  assert(!/PC-FICTIF|camille|Lyra|Vega|Altair|"LY"|"VG"|"AL"/.test(body),body.match(/.{40}(PC-FICTIF|camille|Lyra|Vega|Altair|"LY"|"VG"|"AL").{20}/)?.[0]);
  assert(!('letters' in secret.report)&&!('map' in secret.report)&&!secret.report.slides.some(s=>s.notes));
  assert.deepEqual(secret.letters.map(l=>Object.keys(l).sort().join()),Array(3).fill('code,letter,name'));
  const small=secret.report.widgets.find(w=>w.title==='Audits en erreur');assert.equal(small.value,null);assert.equal(small.masked,true);
  const bars=secret.report.widgets.find(w=>w.title==='Postes par site');assert.equal(bars.type,'table');assert.equal(bars.value,43);assert.equal(bars.rows.length,1);assert.match(bars.caption,/2 valeurs masquées/,'Une seule ligne masquée se retrouve par soustraction');

  // Un nom écrit collé échappe au remplacement : l’export s’arrête et montre l’extrait.
  await text.fill('Voir pcfictif3 demain');await text.blur();await click('Exporter');await accept();await preview.waitFor();
  assert.match(await preview.getByRole('alert').innerText(),/Export arrêté[\s\S]*pcfictif3/);assert(await btn('Exporter la version anonyme','dialog.pt-dialog').isDisabled());
  await click('Annuler','dialog.pt-dialog');await preview.waitFor({state:'detached'});assert.equal((await sent('ExportPresentation')).length,4);
  await text.fill('Voir PC-FICTIF-3 avec camille.essai3');await text.blur();

  // 7. Quitter sans enregistrer : le brouillon se reprend tant que le relevé est le même.
  await click('Retour à la supervision');await click('Quitter sans enregistrer');
  await page.waitForSelector(E,{state:'detached'});await page.click('#sv-present');
  const draft=page.getByRole('dialog',{name:'Brouillon de présentation'});assert.match(await draft.innerText(),/Relevé du brouillon : \d\d\/\d\d\/\d{4}/);await shot('Brouillon');
  await click('Reprendre le brouillon','dialog[open]');await page.waitForSelector(E);assert.equal(await state(),'Modifications à enregistrer');
  await click('Retour à la supervision');await click('Quitter sans enregistrer');await page.waitForSelector(E,{state:'detached'});
  assert(!/camille/.test(JSON.stringify(await page.evaluate(()=>window.saved))),'Le brouillon a rejoint le profil');
  await page.getByRole('button',{name:'Actualiser le parc',exact:true}).click();await page.waitForFunction(()=>window.sent.filter(v=>v.op==='hosts').length&&!window.wxBusy());
  await page.click('#sv-present');assert.match(await draft.innerText(),/Reprise impossible/);assert(await btn('Reprendre le brouillon','dialog[open]').isDisabled());
  await click('Abandonner le brouillon','dialog[open]');await page.waitForSelector(E);await click('Retour à la supervision');await page.waitForSelector(E,{state:'detached'});

  // 8. Versions : aperçu, refus motivé, confirmation. Annuler n’écrit rien.
  await page.evaluate(()=>{const now=structuredClone(window.saved.boards[0]),old=structuredClone(now),lost=structuredClone(now);old.title='Vue de vendredi';old.widgets.pop();old.slides=[];lost.title='Vue perdue';lost.widgets[0].metric='pin-report-404';
   window.versions=[{at:'31/12/2026 09:00:00',board:now},{at:'30/12/2026 09:00:00',board:old},{at:'29/12/2026 09:00:00',board:lost}]});
  await more('Versions du tableau…');await page.waitForSelector(D);
  assert(await page.getByRole('button',{name:'Aperçu de la version du 31/12/2026 09:00:00'}).isDisabled());
  await page.getByRole('button',{name:'Aperçu de la version du 29/12/2026 09:00:00'}).click();assert.match(await page.locator('.sv-diff').innerText(),/Restauration refusée[\s\S]*Indicateur indisponible : « Postes »/);assert(await btn('Restaurer cette version…',D).isDisabled());
  await page.getByRole('button',{name:'Aperçu de la version du 30/12/2026 09:00:00'}).click();assert.match(await page.locator('.sv-diff').innerText(),/Nom du tableau : Vue de vendredi[\s\S]*Widget retiré : « Relevé retiré »/);await shot('Versions');
  const saves=(await sent('SaveSupervision')).length;await click('Restaurer cette version…',D);await click('Annuler',D);await page.waitForSelector('.sv-versions');assert.equal((await sent('SaveSupervision')).length,saves);
  await page.getByRole('button',{name:'Aperçu de la version du 30/12/2026 09:00:00'}).click();await click('Restaurer cette version…',D);await click('Restaurer',D);await until('SaveSupervision',saves+1);
  assert.deepEqual(await page.evaluate(()=>[window.saved.boards[0].title,window.saved.boards[0].widgets.length,window.saved.version??null,window.saved.boards.length]),['Vue de vendredi',5,null,2]);
  // Une version non gardée se dit sans annoncer le tableau perdu.
  await page.evaluate(()=>{window.versionsIssue='Stockage refusé.'});await page.selectOption('#sv-board','b2');await page.waitForFunction(()=>/Tableau enregistré\. Sa version n’a pas pu être gardée/.test(document.querySelector('#status').textContent));
  await page.evaluate(()=>{window.versionsIssue=''});await page.selectOption('#sv-board','b1');await page.waitForFunction(()=>window.saved.active==='b1'&&!window.wxBusy());

  // 9. Écran mural : aucune commande, l’heure et l’âge restent, Échap revient.
  await more('Écran mural…');await page.waitForSelector(D);await page.getByRole('checkbox',{name:'Second tableau'}).check();
  const time=page.getByLabel('Durée de chaque tableau, en secondes');await time.fill('2');await click('Afficher en plein écran',D);assert.match(await page.locator(D).innerText(),/entre 5 et 600/);
  await time.fill('5');await click('Afficher en plein écran',D);const wall=page.locator('dialog.sv-wall[open]');await wall.waitFor();
  assert.equal(await wall.locator('button,a,input,select,[tabindex="0"]').count(),0);assert.match(await wall.locator('.wall-age').innerText(),/Relevé du \d\d\/\d\d\/\d{4}/);assert.match(await wall.locator('.wall-clock').innerText(),/^\d\d:\d\d$/);
  assert.equal(await wall.locator('.wall-age[data-old]').count(),0);assert.equal(await page.evaluate(()=>!!document.activeElement.closest('.sv-wall')),true);
  assert.equal(await page.evaluate(()=>{const e=new CustomEvent('wxAutoRefresh',{cancelable:true,detail:{}});window.dispatchEvent(e);return e.defaultPrevented&&e.detail.reason}),'L’écran mural est affiché.');
  await page.waitForTimeout(400);assert(await wall.evaluate(n=>n.scrollWidth<=n.clientWidth&&[...n.querySelectorAll('.wall-card')].every(c=>{const r=c.getBoundingClientRect();return r.bottom<=innerHeight+1&&r.right<=innerWidth+1&&r.height>90})));
  await shot('Ecran-mural');const first=await wall.locator('h2').innerText();
  await page.waitForFunction(t=>document.querySelector('.sv-wall h2').textContent!==t,first,{timeout:7000});
  await page.keyboard.press('Enter');await page.keyboard.press('F5').catch(()=>{});await page.keyboard.press('Escape');await wall.waitFor({state:'detached'});assert(await page.locator('#Supervision').isVisible());assert.equal(await page.evaluate(()=>!!document.fullscreenElement),false);
  // Relevé ancien : la date passe en orange.
  await page.evaluate(()=>{window.age=30*3600000});await page.getByRole('button',{name:'Actualiser le parc',exact:true}).click();await page.waitForFunction(()=>window.sent.filter(v=>v.op==='hosts').length===2&&!window.wxBusy());
  await more('Écran mural…');await click('Afficher en plein écran',D);await wall.waitFor();assert.equal(await wall.locator('.wall-age[data-old]').count(),1);await page.keyboard.press('Escape');await wall.waitFor({state:'detached'});

  // 10. Le tableau entier en CSV et en HTML, dates et sources par widget, absences gardées.
  await more('Exporter le tableau…');const exportsBefore=(await sent('ExportPresentation')).length;await shot('Exporter-tableau');
  await click('Exporter le tableau en CSV',D);await until('ExportPresentation',exportsBefore+1);await click('Exporter le tableau en HTML',D);await until('ExportPresentation',exportsBefore+2);
  const [csv,web]=(await sent('ExportPresentation')).slice(-2);assert.deepEqual([csv.format,web.format],['boardCsv','boardHtml']);assert(!('slides' in csv.report)&&csv.report.widgets.length===5);
  assert(csv.report.widgets.every(w=>Object.keys(w.from).sort().join()==='date,scope,source'));assert.equal(csv.report.widgets.find(w=>w.id==='w5').from.source,'Annuaire');
  await page.getByRole('checkbox',{name:/^Version anonyme/}).check();await click('Exporter le tableau en CSV',D);await preview.waitFor();await click('Exporter la version anonyme','dialog.pt-dialog');await until('ExportPresentation',exportsBefore+3);
  const hidden=(await sent('ExportPresentation')).at(-1).report;assert(!/PC-FICTIF|camille|Lyra|Vega|"LY"|Unité fictive/.test(JSON.stringify(hidden)));
  assert(hidden.widgets.every(w=>w.from.source===''&&w.from.scope==='')&&hidden.widgets.some(w=>w.from.date),'Source ou périmètre d’un widget dans la version anonyme');await click('Fermer',D);

  // 11. Chiffres de la séance : quatre valeurs au choix, absence en tiret, CSV à la demande, rien après la déconnexion.
  await more('Capturer les chiffres…');await page.getByLabel('Valeur 4',{exact:true}).selectOption('');await click('Capturer les chiffres',D);await click('Capturer les chiffres',D);
  assert.equal(await page.locator(D+' .tw tbody tr').count(),2);assert.match(await page.locator(D+' .tw tbody tr').first().innerText(),/Postes\s+43[\s\S]*–/);await shot('Captures');
  await click('Enregistrer en CSV… · Chiffres capturés',D);await until('ExportTable',1);const [table]=await sent('ExportTable'),row=table.rows[0].slice(2,10);
  assert.deepEqual(table.columns.slice(2,4),['Indicateur 1','Valeur 1']);assert.deepEqual(row.slice(0,6).map(String),['Postes','43','Erreurs','8','Postes par site','43']);assert(row.slice(6).every(v=>v==='–'||v===''||v===null),JSON.stringify(row));
  // Une mesure expirée n’est pas un chiffre du jour : tiret, comme une absence.
  await page.locator(D+' select[aria-label="Valeur 4"]').selectOption('w5');await click('Capturer les chiffres',D);assert.match(await page.locator(D+' .tw tbody tr').first().innerText(),/Comptes verrouillés\s+–/);
  await click('Fermer',D);assert.equal(await page.evaluate(()=>wxTableaux.captures()),3);

  // 12. Correspondances gardées, cases coupées, clavier du menu.
  await page.evaluate(()=>{window.letters=[{at:'31/12/2026 10:00:00',title:'Point du lundi',map:[{letter:'Site A',code:'LY',name:'Lyra'}]}]});
  await page.focus('#sv-more>summary');await page.keyboard.press('Enter');await page.keyboard.press('Tab');assert.equal(await page.evaluate(()=>document.activeElement.id),'sv-wall');await page.keyboard.press('Escape');assert.equal(await page.evaluate(()=>document.activeElement.tagName+document.querySelector('#sv-more').open),'SUMMARYfalse');
  await more('Correspondances anonymes…');assert.match(await preview.innerText(),/Site A\s+LY\s+Lyra/);await click('Fermer','dialog.pt-dialog');
  const off=disabled=>page.evaluate(d=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:d}})),disabled);
  await off(['boardWall','boardVersions','boardFiles','boardCapture','slideAnon']);await page.waitForFunction(()=>!document.querySelector('#sv-more'));
  await off(['slidePages','slideFiles','slideAnon','slideCheck']);await edit();
  for(const name of ['Insérer la couverture','Texte','Carte des sites','Options','Exporter cette diapo'])assert.equal(await page.locator(E).getByRole('button',{name,exact:true}).filter({visible:true}).count(),0,name);
  assert(await notes.isHidden());await click('Retour à la supervision');await off([]);
  await page.evaluate(()=>window.dispatchEvent(new Event('wxLogout')));assert.equal(await page.evaluate(()=>wxTableaux.captures()),0);

  // 13. Petite fenêtre et thème sombre.
  const small2=await open(900,600,true);await small2.click('#sv-present');await small2.getByRole('button',{name:'Insérer la couverture'}).click();await shot('Editeur-900',small2);
  assert(await small2.evaluate(()=>document.querySelector('#wxPresentation').scrollWidth<=innerWidth));
  await small2.locator(E).getByRole('button',{name:'Présenter',exact:true}).click();await small2.locator(E+' .pr-review').waitFor();await shot('Controle-900',small2);
  await small2.keyboard.press('Escape');await small2.evaluate(()=>wxPresentation.close());await small2.click('#sv-more>summary');await shot('Menu-900',small2);
  await small2.click('#sv-wall');await small2.getByRole('button',{name:'Afficher en plein écran'}).click();await small2.waitForTimeout(400);await shot('Mural-900',small2);
  assert.deepEqual(errors,[]);
  console.log('Présenter OK · couverture, fin, notes, carte, contrôle, brouillon, versions, mural, fichiers, version anonyme et captures')
 }catch(e){await shot('erreur');console.error(errors.slice(0,5));throw e}
 finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
