'use strict';
// Résumés du jour, « Depuis hier », « Par où commencer », seuils, comparaisons, sites et réunion. 2 844 postes
// fictifs sur 26 sites. Le chiffrement, la durée et les refus de Rust sont éprouvés dans resumes.rs.
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const {park,errors,upTo,desk,widget,summary,COUNT}=require('./jours-fictifs.js');
const board=(id,widgets,title=id)=>({id,title,widgets,slides:[]});
const two=n=>String(n).padStart(2,'0');
// Les heures des relevés sont fictives. Les jours suivent la même date locale que le navigateur,
// y compris au changement d’année et quand deux minuits sont séparés de 23 ou de 25 heures.
const day=ago=>{const d=new Date();d.setHours(8,0,0,0);d.setDate(d.getDate()-ago);return d};
const written=ago=>{const d=day(ago);return two(d.getDate())+'/'+two(d.getMonth()+1)+'/'+d.getFullYear()+' 08:00:0'+Math.floor(ago)%10};
const today=time=>written(0).slice(0,11)+time+':00';
const point=(hosts,ago,over={})=>({...summary(hosts,day(ago).getTime()),stamp:written(ago),...over});
const last=(t,name)=>t.calls(name).then(l=>l.at(-1));
const query=t=>t.page.evaluate(()=>({page:document.body.dataset.page,query:document.getElementById('machineQuery').value,picked:wxPostes.selected().length}));

const suites={
 // 123. La durée se choisit, un point part par jour, la variation porte deux dates.
 async resumes(browser){
  const t=await desk(browser,{hosts:park(upTo(12))}),{page}=t;
  assert.equal((await t.calls('Summaries')).length,0,'Rien n’est gardé ni demandé sans choix');
  await t.vue('jours');assert.match(await t.text('.sv-vue'),/Aucun résumé gardé/);
  await page.getByRole('button',{name:'Garder 90 jours'}).click();await t.settle();
  const keep=(await t.calls('Summaries')).find(q=>q.op==='keep');
  assert.deepEqual(Object.keys(keep.point).sort(),['counts','keys','omitted','sites']);assert.equal(keep.point.sites.length,26);
  assert.doesNotMatch(JSON.stringify(keep.point),/PC-LAB|demo\d|192\.0\.2/,'Aucun poste dans un résumé');
  assert.equal(await page.locator('.sv-moved').count(),0,'Pas de variation sans second relevé');
  // Un second relevé, trois erreurs de plus : l’écart et les deux dates sont sur la carte.
  const before=await page.evaluate(()=>wxSource.current().stamp);
  await t.vue('jours');await page.locator('.sv-vues [data-vue=board]').click();
  await t.load(park(upTo(15)),today('20:05'));
  const moved=page.locator('.sv-moved',{hasText:'+3'});await moved.first().waitFor();
  assert.equal((await moved.first().innerText()).replace(/\s+/g,' '),'+3 · du '+before.slice(0,5)+' '+before.slice(11,16)+' au '+today('20:05').slice(0,5)+' 20:05');
  // Un quart des postes disparaît : plus de variation, la raison est écrite.
  await t.load(park(upTo(12),2000),today('20:10'));
  assert.match((await page.locator('.sv-moved').first().innerText()).replace(/\s+/g,' '),/^– · Périmètre différent : 2 844 postes, puis 2 000/);
  await t.end()
 },
 // 123. Les repères et la note se retrouvent après fermeture. Le périmètre changé annule les écarts.
 async reperes(browser){
  const points=[point(park(upTo(4)),9),point(park(upTo(9)),7),point(park(upTo(12),2000),2)];
  const book={days:90,choices:[0,30,90,365],points,a:null,b:null};
  let t=await desk(browser,{hosts:park(upTo(12)),init:{summaryDays:90},book}),{page}=t;
  await t.vue('jours');
  assert.equal(await page.locator('.jr-dot').count(),4,'Trois points gardés et celui du jour');
  const day=points[0].stamp,short=day.slice(0,5)+' '+day.slice(11,16);
  await page.getByRole('button',{name:new RegExp('^Poser le repère A · '+day.slice(0,5))}).click();await t.settle();
  await page.getByRole('button',{name:new RegExp('^Poser le repère B · '+points[1].stamp.slice(0,5))}).click();await t.settle();
  assert.deepEqual((await t.calls('Summaries')).filter(q=>q.op==='mark').map(q=>[q.slot,q.stamp]),[['a',day],['b',points[1].stamp]]);
  await page.getByRole('button',{name:new RegExp('^Note du '+day.slice(0,5))}).click();await page.getByLabel('Note courte, visible sur la courbe').fill('Correctif déployé');
  await page.getByRole('button',{name:'Enregistrer',exact:true}).click();await t.settle();
  assert.equal(await t.text('.jr-note'),'Correctif déployé');assert.equal(await page.locator('.jr-dot em').count(),2);
  const rows=await t.table('Écarts entre les deux relevés');assert.deepEqual(rows.find(r=>r[0]==='En erreur'),['En erreur','4','9','+5']);
  assert.equal(await page.locator('.sv-vue [aria-label="Comparer deux relevés"] button[data-since]').count(),0);
  const kept=await page.evaluate(()=>natif.book);await t.shot('jours-tendances');await t.end();
  // Nouvelle session : le livre rendu par Rust suffit.
  t=await desk(browser,{hosts:park(upTo(12)),init:{summaryDays:90},book:kept});page=t.page;await t.vue('jours');
  assert.equal(await t.text('.jr-note'),'Correctif déployé');assert.equal((await t.table('Écarts entre les deux relevés')).find(r=>r[0]==='En erreur')[3],'+5');
  await page.getByRole('button',{name:new RegExp('^Poser le repère B · '+points[2].stamp.slice(0,5))}).click();await t.settle();
  assert.match(await t.text('.sv-vue'),/Périmètre différent : 2 844 postes, puis 2 000/);
  assert((await t.table('Écarts entre les deux relevés')).every(r=>r[3]==='–'));
  // Un refus de Rust s’affiche et ne change rien.
  await page.evaluate(()=>natif.refuse='Résumé illisible.');await page.getByRole('button',{name:new RegExp('^Poser le repère A · '+points[1].stamp.slice(0,5))}).click();await t.settle();
  assert.match(await t.status(),/Résumé illisible/);assert.equal(await page.locator('.sv-vue button[aria-pressed=true]').count(),2);
  void short;await t.end()
 },
 // 123. Partiel ou périmé : aucun résumé ne part, aucun écart ne s’affiche.
 async partiel(browser){
  const t=await desk(browser,{hosts:park(upTo(3)),init:{summaryDays:90}}),{page}=t;
  await page.evaluate(()=>natif.more={insights:{history:[{partial:true}]}});
  const sent=(await t.calls('Summaries')).filter(q=>q.op==='keep').length;
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxStale',{detail:{open:true}})));assert.equal(await page.evaluate(()=>wxJours.base()),null,'Un relevé périmé ne se compare pas');
  await t.load(park(upTo(9)),today('21:00'));
  assert.equal((await t.calls('Summaries')).filter(q=>q.op==='keep').length,sent);assert.equal((await last(t,'Summaries')).op,'read');
  assert.match(await t.text('.sv-moved >> nth=0'),/^– · Relevé partiel/);
  // Le relevé d’avant la coupure reste la référence du suivant. Le partiel n’en est jamais une.
  await page.evaluate(()=>natif.more={});await t.load(park(upTo(10)),today('21:30'));assert.match(await t.text('.sv-moved >> nth=0'),/Sans changement|^\+7/);assert.match(await t.text('.sv-grid >> nth=0'),/\+7 · du/);
  await t.end()
 },
 // 123. La durée se règle avec les autres données gardées. « Tout effacer » vide aussi la courbe.
 async duree(browser){
  const t=await desk(browser,{init:{summaryDays:90},book:{days:90,choices:[0,30,90,365],points:[point(park(upTo(4)),3),point(park(upTo(5)),2)],a:null,b:null}}),{page}=t;
  await page.evaluate(()=>show('Reglages'));await t.answer('Studio',{});await page.evaluate(()=>{document.getElementById('wxKept').open=true});await t.settle();
  await page.evaluate(()=>{if(natif.waiting.some(q=>q.op==='LocalState'))natif.reply(natif.take('LocalState'),{days:7,choices:[0,1,7,30],entries:[]})});await t.settle();
  assert.deepEqual(await page.locator('#wxSummaryDays option').allInnerTexts(),['Ne rien garder','30 jours','90 jours','365 jours']);
  await page.selectOption('#wxSummaryDays','30');await t.settle();assert.equal((await t.calls('Summaries')).filter(q=>q.op==='days').at(-1).days,30);assert.match(await t.status(),/gardé 30 jours/);
  await page.evaluate(()=>wxAdmin.call('LocalErase',{},()=>{}));await t.answer('LocalErase',{erased:2,days:7,choices:[0,1,7,30],entries:[]});await t.settle();
  assert.equal(await page.evaluate(()=>wxJours.points().filter(p=>!p.loose).length),0);await t.end()
 },
 // 124. Quatre changements connus, une sortie du relevé qui ne dit pas « disparu ».
 async hier(browser){
  const old=park((i,h)=>i===5?{status:'ERROR'}:i===7?{contact:new Date(Date.now()-50*864e5).toISOString()}:null);
  const now=park((i,h)=>i<3?{status:'ERROR'}:i===5?{status:'OK'}:i===9?false:i===10?{reachable:'KO'}:null);
  const kept={stamp:written(1),count:old.length,hosts:old.map(h=>({...h,contact:h.contact&&new Date(Date.parse(h.contact)-864e5).toISOString()}))};
  const t=await desk(browser,{hosts:now,kept}),{page}=t;
  await t.vue('hier');
  const count=async title=>(await t.table('Depuis hier')).find(r=>r[0]===title)[1];
  assert.equal(await count('Nouveaux postes en erreur'),'3');assert.equal(await count('Postes sortis d’erreur'),'1');assert.equal(await count('Postes revenus'),'1');
  assert.equal(await count('Postes passés hors ligne'),'1');assert.equal(await count('Postes hors du relevé actuel'),'1');assert.equal(await count('Comptes verrouillés'),'–');
  assert.doesNotMatch(await t.text('.sv-vue'),/disparu/i);assert.match(await t.text('.sv-vue'),/Supprimés de WAPT, déplacés ou hors de vos droits/);
  await page.locator('[data-since=missing]').click();await t.settle();assert.deepEqual((await t.table('Postes hors du relevé actuel')).map(r=>r[0]),['PC-LAB-0010']);
  assert.equal(await t.on(),'Supervision');await t.shot('jours-hier');
  await page.locator('[data-since=error]').click();await t.settle();
  const got=await query(t);assert.equal(got.page,'Postes');assert.equal(got.picked,0);assert.equal(await page.evaluate(()=>wxPostes.shown?.().length??document.querySelectorAll('#machineTable tbody tr:not(.tw-space)').length),3);
  await t.end()
 },
 // 124 et 135. Les comptes verrouillés viennent de l’indicateur de l’annuaire, avec sa mesure d’un jour précédent.
 async annuaire(browser){
  const label=ago=>written(ago).slice(0,10)+' · 08:00',now=Math.floor(Date.now()/1000);
  const ad=(over={})=>({adWidgets:[{id:'adw-1',title:'Comptes bloqués',section:'',type:'number',metricLabel:'Utilisateurs verrouillés',scope:'Racine du profil',ttlMinutes:60,threshold:null,at:now-7200,expiresAt:now-60,partial:false,total:40,value:5,rows:[],history:[{label:label(1),value:2},{label:label(0),value:5}],...over}],probes:[]});
  const t=await desk(browser,{hosts:park()}),{page}=t;await page.evaluate(ad=>natif.more={supervisionBridge:ad},ad());
  await t.setDoc([board('b1',[widget('w1','adw-1',{title:'Comptes bloqués'})])]);await t.load(park(),today('20:00'));
  const yesterday=written(1).slice(0,day(1).getFullYear()===day(0).getFullYear()?5:10);
  assert((await t.text('.sv-moved')).startsWith('+3 · du '+yesterday+' 08:00 au '));
  await t.vue('hier');const row=(await t.table('Depuis hier').catch(()=>[])).at(-1);assert.equal(row,undefined,'Sans relevé gardé, pas de tableau');
  await page.evaluate(k=>{natif.kept=k},{stamp:written(1),count:COUNT,hosts:park()});await t.load(park(),today('20:01'));
  const cells=(await t.table('Depuis hier')).at(-1);assert.deepEqual(cells.slice(0,2),['Comptes verrouillés','5']);assert.match(cells[2],/à relire · 2 le/);
  await t.vue('reunion');const run=async id=>{await page.locator('[data-run='+id+']').click();await t.settle()};
  await run('board');await page.locator('[data-skip=load]').click();await t.settle();await run('read');
  await t.answer('RefreshAdMetrics',null,{ok:false,error:'Annuaire injoignable.'});await t.settle();
  assert.match(await t.text('li[data-step=read]'),/Échec/);assert.match(await t.text('li[data-step=read]'),/Annuaire non relu\. Restent anciens ou absents : Comptes bloqués/);
  await run('read');await t.answer('RefreshAdMetrics',{supervisionBridge:ad({at:now,expiresAt:now+3600,value:6}),message:'Relu.'});await t.settle();
  assert.match(await t.text('li[data-step=read]'),/1 widget relu/);
  // Ouvrir l’annuaire garde l’indicateur demandé.
  await t.vue('hier');await page.locator('[data-since=locked]').click();await t.settle();assert.equal(await t.on(),'Annuaire');
  assert.deepEqual((await t.calls('Studio')).at(-1).form.op,'deskWidgetOpen');
  await page.evaluate(()=>natif.reply(natif.take('Studio'),{html:''}));await t.end()
 },
 // 129. Deux rapports lus à deux dates : le dire. Une catégorie absente d’un côté reste « – ».
 async rapports(browser){
  const t=await desk(browser,{hosts:park()}),{page}=t;
  await page.evaluate(()=>{const pin=(id,title,rows,stamp)=>({pin:{id,title,config:{group:'Version',metric:'count',type:'bar',period:'value',value:'',limit:10},summary:false},kind:'report',match:null,data:{columns:['Version'],values:rows.map(v=>[v]),stamp}});
   wxPins.supervision=()=>[pin('24','Agents en décembre',['2.6','2.6','2.7'],'30/12/2026 08:00:00'),pin('25','Agents en janvier',['2.7','2.7','2.7','2.8'],'31/12/2026 08:00:00')]});
  await t.vue('comparer');await page.locator('[data-compare=reports]').click();await t.settle();
  assert.deepEqual((await t.table('Comparer deux rapports')).map(r=>r.join('|')).sort(),['2.6|2|–|–','2.7|1|3|+2','2.8|–|1|–','Total|3|4|+1']);
  assert.match(await t.text('.sv-vue'),/Dates ou périmètres différents/);assert.match(await t.text('.cp-facts'),/30\/12\/2026.*31\/12\/2026/);await t.end()
 },
 async sans(browser){
  const t=await desk(browser),{page}=t;
  await t.vue('hier');assert.match(await t.text('.sv-vue'),/Aucun relevé d’un jour précédent/);
  await page.getByRole('button',{name:'Choisir une durée'}).click();assert.equal(await t.on(),'Reglages');assert(await page.locator('#wxKept').evaluate(n=>n.open));
  await page.evaluate(()=>{natif.reply(natif.take('Studio'),{});show('Supervision');natif.kept={hosts:null,days:7}});await t.settle();
  assert.match(await t.text('.sv-vue'),/La comparaison apparaîtra demain/);
  // Conservation coupée dans les réglages : le dire une fois, sans redemander en boucle.
  await page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['keepFleet']}})));await t.load(park(),today('23:20'));const sent=(await t.calls('KeptFleet')).length;
  await page.waitForTimeout(1500);assert.match(await t.text('.sv-vue'),/conservation du relevé est désactivée/);assert.equal((await t.calls('KeptFleet')).length,sent);assert.doesNotMatch(await t.status(),/désactivé/);await t.end()
 },
 // 125. Le bandeau suit chaque relevé, le plan s’ouvre au clavier et ne coche rien.
 async plan(browser){
  const t=await desk(browser,{hosts:park((i)=>i===20?false:null)}),{page}=t;
  assert.match(await t.text('#svNews'),/Un second relevé dira ce qui a changé/);
  await t.load(park((i,h)=>i<2?{status:'ERROR'}:i===3?{reachable:'KO'}:null),today('20:05'));
  assert.match(await t.text('#svNews'),/2 passés en erreur 1 passé hors ligne 1 poste apparu/);
  await page.focus('#svPlanOpen');await page.keyboard.press('Enter');await t.settle();
  const steps=(await page.locator('.vl-plan li').allInnerTexts()).map(x=>x.replace(/\s+/g,' ').trim());
  assert.match(steps[0],/^Urgent Postes passés en erreur/);assert.equal(steps.findIndex(s=>s.includes('Postes à mettre à jour'))>steps.findIndex(s=>s.includes('Audits en erreur')),true);
  assert.match(await t.text('.vl-plan'),/un poste apparu n’est pas forcément neuf/);
  const sent=(await page.evaluate(()=>natif.calls.length));
  await page.getByRole('button',{name:/^Audits en erreur · ouvrir/}).click();await t.settle();
  const got=await query(t);assert.equal(got.page,'Postes');assert.equal(got.picked,0);assert.match(got.query,/audit/);
  assert.deepEqual((await page.evaluate(n=>natif.calls.slice(n).map(q=>q.action),sent)).filter(a=>!['LastView','SaveStyle','Taskbar'].includes(a)),[]);
  // Recalculé au relevé suivant : plus rien de nouveau.
  await page.evaluate(()=>show('Supervision'));await t.load(park((i,h)=>i<2?{status:'ERROR'}:i===3?{reachable:'KO'}:null),today('20:15'));
  assert.match(await t.text('#svNews'),/Ni nouvelle erreur, ni nouveau hors ligne, ni apparition/);await t.end()
 },
 // 126. 4 puis 12 : une alerte. 12 encore : plus de nouveauté. Le journal garde avant et après.
 async seuils(browser){
  const supervision={active:'b1',boards:[board('b1',[widget('w1','error',{title:'Postes en erreur',threshold:10}),widget('w2','trend-error',{title:'Courbe des erreurs',type:'line',size:'wide',threshold:10})])]};
  const t=await desk(browser,{hosts:park(upTo(4))}),{page}=t;await t.setDoc(supervision.boards);
  await t.load(park(upTo(4)),today('20:00'));assert.equal(await t.has('#svCrossed'),0,'Le premier état sert de référence');
  const flashes=()=>page.evaluate(()=>natif.calls.filter(q=>q.action==='Taskbar'&&q.event==='threshold').length);
  await t.load(park(upTo(12)),today('20:05'));
  assert.match(await t.text('#svCrossed'),/1 seuil vient d’être atteint Postes en erreur : 12, seuil 10 · 20:05/);assert.equal(await flashes(),1);
  await t.load(park(upTo(12)),today('20:10'));
  assert.match(await t.text('#svCrossed'),/Aucun nouveau seuil franchi au dernier relevé/);assert.equal(await flashes(),1,'Un seuil resté atteint ne rappelle pas');
  await t.load(park(upTo(3)),today('20:15'));assert.match(await t.text('#svCrossed'),/Retour sous le seuil/);
  await page.click('#svJournal');const journal=await t.table('Seuils franchis pendant la session');
  assert.deepEqual(journal.map(r=>r.slice(1,7)),[['Postes en erreur','b1','Repassé sous le seuil','12','3','10'],['Postes en erreur','b1','Seuil atteint','4','12','10']]);
  await page.getByRole('dialog').getByRole('button',{name:'Fermer'}).click();
  // Ouvrir le détail mène au widget, même depuis une autre vue.
  await t.vue('sites');await page.locator('.sv-vues [data-vue=board]').click();await t.settle();await page.locator('#svCrossed .link').first().click();await t.settle();
  assert.equal(await page.evaluate(()=>document.activeElement.dataset.wid),'w1');
  await t.end()
 },
 // 126. Hausse de 32 % sur un petit site, et périmètre différent qui n’alerte pas.
 async hausses(browser){
  const rule=(kind,by,threshold,id)=>widget(id,'offline',{title:id,threshold,rule:{kind,by}});
  const off=n=>(i)=>({reachable:i<n?'KO':'OK'});
  const t=await desk(browser,{hosts:park(off(19))}),{page}=t;
  await t.setDoc([board('b1',[rule('growth','site',30,'Hausse par site'),rule('percent','all',50,'Moitié du parc'),rule('delta','all',100,'Hausse de cent')])]);
  await t.load(park(off(19)),today('20:00'));
  await t.load(park((i)=>({reachable:i<19||i>=24&&(i-24)%25===0&&i<24+25*3?'KO':'OK'})),today('20:02'));
  assert.doesNotMatch(await t.text('.sv-news'),/vient d’être atteint/,'Un site parti de zéro n’a pas de pourcentage');
  // Site 01 : 24 postes, 19 puis 24 hors ligne serait 26 %. Avec 18 puis 24, la hausse est de 33 %.
  await t.load(park(off(18)),today('20:04'));await t.load(park(off(24)),today('20:06'));
  assert.match(await t.text('#svCrossed'),/Hausse par site · Site 01 : 24, seuil 24/);
  const seen=await t.text('.sv-grid');assert.match(seen,/hausse ≥ 30 %, site par site, depuis le relevé précédent/);assert.match(seen,/≥ 50 % de l’effectif/);
  // Le même nombre sur un parc réduit : la hausse ne se juge pas.
  await t.load(park(off(400),1500),today('20:08'));
  assert.match(await t.text('.sv-grid'),/Périmètre différent/);assert.doesNotMatch(await t.text('#svCrossed'),/vient d’être atteint/);
  await t.end()
 },
 // 126. L’éditeur écrit la règle, numérote les tableaux et montre la formule. Un seuil simple s’écrit comme avant.
 async reglage(browser){
  const t=await desk(browser,{hosts:park(upTo(40)),init:{summaryDays:90},book:{days:90,choices:[0,30,90,365],points:[point(park(upTo(20)),1)],a:null,b:null}}),{page}=t;
  await t.setDoc([board('b1',[widget('w1','error',{title:'Erreurs',type:'number'})])]);await t.load(park(upTo(40)),today('20:00'));
  const edit=async fn=>{await page.getByRole('button',{name:'Personnaliser'}).click();await page.locator('[data-wid=w1]').getByRole('button',{name:/Modifier/}).first().click();const d=page.getByRole('dialog');await fn(d);await d.getByRole('button',{name:/^(Enregistrer|Appliquer)/}).click();await t.settle()};
  await edit(async d=>{await d.getByLabel('Alerte à partir de').fill('10')});
  let saved=await page.evaluate(()=>natif.saves.at(-1));assert.equal(saved.version,undefined);assert.equal(saved.boards[0].widgets[0].rule,undefined);
  await page.keyboard.press('Escape');
  const done=page.getByRole('button',{name:'Terminer'});if(await done.count())await done.click();
  await edit(async d=>{await d.getByLabel('Type de seuil').selectOption('percent');await d.getByLabel('Seuil calculé pour').selectOption('site');assert.match(await d.locator('.sv-formula').innerText(),/Alerte : Erreurs ≥ 10 % de l’effectif de chaque site/)});
  saved=await page.evaluate(()=>natif.saves.at(-1));assert.equal(saved.version,2);assert.deepEqual(saved.boards[0].widgets[0].rule,{kind:'percent',by:'site'});
  assert.match(await t.text('[data-wid=w1] .sv-alarm'),/≥ 10 % de l’effectif de chaque site · Site 01/);
  await t.end()
 },
 // 126. Le seuil se lit en pointillé, avec son libellé, sur les deux courbes.
 async pointille(browser){
  const points=[3,2,1].map((d,i)=>point(park(upTo(5+i)),d));
  const t=await desk(browser,{hosts:park(upTo(8)),init:{summaryDays:90},book:{days:90,choices:[0,30,90,365],points,a:null,b:null}}),{page}=t;
  await t.setDoc([board('b1',[widget('w1','error',{title:'Erreurs',threshold:10})])]);await t.load(park(upTo(8)),today('23:00'));
  await t.vue('jours');assert.equal(await t.text('.jr-tag'),'Seuil 10');assert.equal(await page.locator('.jr-limit').count(),1);
  // La courbe du Tableau de bord porte le même seuil.
  await page.evaluate(()=>natif.more={...natif.more,insights:{history:[3,2,1].map((h,i)=>({time:Date.now()-h*36e5,error:5+i,online:9,offline:1,upgrade:0,total:2844}))}});
  await t.load(park(upTo(8)),today('23:05'));await page.evaluate(()=>show('Parc'));await t.settle();
  if(!await page.locator('#pa-edit').isVisible())await page.getByRole('button',{name:'Graphiques',exact:true}).click();await page.click('#pa-edit');await page.locator('[data-indicator=history]').check();await page.click('#pa-apply');await t.settle();const pick=page.locator('.pa-trend').getByLabel('Indicateur de la courbe');
  await pick.selectOption('error');await t.settle();assert.equal(await t.text('.pa-limit'),'Seuil 10');await pick.selectOption('online');await t.settle();assert.equal(await page.locator('.pa-limit').count(),0);await t.end()
 },
 // 129. Quatre comparaisons. Un repère figé n’ouvre jamais Postes, un nombre du relevé affiché si.
 async comparer(browser){
  const points=[point(park(upTo(4)),7),point(park(upTo(9)),1)];
  const t=await desk(browser,{hosts:park(upTo(12)),init:{summaryDays:90},book:{days:90,choices:[0,30,90,365],points,a:structuredClone(points[0]),b:structuredClone(points[1])}}),{page}=t;
  await t.setDoc([board('b1',[widget('w1','error',{title:'Erreurs'}),widget('w2','total',{title:'Postes'})],'Premier'),board('b2',[widget('w1','error',{title:'Erreurs du parc'}),widget('w2','offline',{title:'Hors ligne'})],'Second')]);
  await t.load(park(upTo(12)),today('20:00'));await t.vue('comparer');
  let rows=await t.table('Comparer deux sites');
  assert.deepEqual(rows[0].slice(0,4),['Effectif','24','113','+89']);assert.deepEqual(rows.find(r=>r[0]==='En erreur').slice(0,5),['En erreur','12 sur 24','0 sur 113','−12','−50']);
  for(const name of ['Joignables','Audits en erreur','Sans contact depuis 30 jours'])assert(rows.some(r=>r[0]===name),name);
  await page.getByRole('button',{name:'12 sur 24 · Site 01 · En erreur · ouvrir dans Postes'}).click();await t.settle();
  let got=await query(t);assert.equal(got.page,'Postes');assert.match(got.query,/S01/);assert.equal(got.picked,0);
  await page.evaluate(()=>show('Supervision'));await t.settle();
  await page.locator('[data-compare=boards]').click();await t.settle();rows=await t.table('Comparer deux tableaux');
  assert.deepEqual(rows.map(r=>[r[0],r[2],r[3],r[4]]),[['Erreurs','12','12','0'],['Postes','2 844','Absent du tableau','–'],['Hors ligne','Absent du tableau','474','–']].map(r=>r.map(x=>x.replace(' ',' '))));
  await page.locator('[data-compare=dates]').click();await t.settle();rows=await t.table('Écarts entre les deux relevés');
  assert.deepEqual(rows.find(r=>r[0]==='En erreur'),['En erreur','4','9','+5']);assert.equal(await page.locator('[aria-label="Écarts entre les deux relevés"] button',{hasText:/^\d/}).count(),0,'Un repère figé n’ouvre rien');
  await page.locator('[data-compare=reports]').click();await t.settle();assert.match(await t.text('.sv-vue'),/Il faut deux rapports épinglés et lus/);
  assert.equal(await page.evaluate(()=>natif.saves.length),0,'Comparer n’écrit rien');await t.end()
 },
 // 130. Une cellule sans donnée affiche « – ». Un clic filtre le site et l’indicateur.
 async sites(browser){
  const before=park((i)=>i<2?{status:'ERROR'}:{audit:i>=24&&(i-24)%25===0?'':'OK'}),after=(i)=>i<8||i>=24&&i<24+25*3&&(i-24)%25===4?{status:'ERROR'}:{audit:i>=24&&(i-24)%25===0?'':'OK'};
  const t=await desk(browser,{hosts:before}),{page}=t;
  await t.vue('sites');assert.match(await t.text('.sv-vue'),/Un second relevé est nécessaire/);
  await t.load(park(after),today('20:05'));
  const worst=await t.table('Cinq sites qui se dégradent');assert.deepEqual(worst.map(r=>r.slice(0,5)),[['Site 01','+6','2','8','24'],['Site 06','+3','0','3','113']]);
  const cells=await t.table('Sites et indicateurs');assert.equal(cells.length,26);
  const blank=page.locator('.ch-cell[data-level=none]',{hasText:/^–$/}).first();assert.equal(await blank.innerText(),'–');assert.equal(await blank.getAttribute('data-level'),'none');
  await page.locator('[data-heat="S06 error"]').click();await t.settle();
  const got=await query(t);assert.equal(got.page,'Postes');assert.match(got.query,/S06/);assert.match(got.query,/erreur/);assert.equal(got.picked,0);
  // Choix des indicateurs, au clavier.
  await page.evaluate(()=>show('Supervision'));await t.settle();await page.getByRole('button',{name:/^Indicateurs ·/}).focus();await page.keyboard.press('Enter');await t.settle();
  await page.getByLabel('Sans date de contact').focus();await page.keyboard.press('Space');await t.settle();assert.match(await page.locator('.sv-vue thead').last().innerText(),/Sans date de contact/);
  // Un relevé d’un autre périmètre ne classe aucun site.
  await t.load(park(after,1800),today('20:10'));assert.match(await t.text('.sv-vue'),/Périmètre différent.*Le classement n’est pas calculé/);
  const base=await page.evaluate(()=>wxJours.base());assert.equal(base.total,2844);assert.equal(base.sites.length,26);
  await page.evaluate(()=>show('Terrain',{op:'layer',key:'worse'}));await t.settle();
  const asked=(await t.calls('Studio')).at(-1);assert.equal(asked.module,'Terrain');assert.equal(asked.form.key,'worse');assert.equal(asked.form.base.stamp,base.stamp);
  assert.doesNotMatch(JSON.stringify(asked.form),/PC-LAB/);await page.evaluate(()=>natif.reply(natif.take('Studio'),{html:''}));
  await t.end()
 },
 // 135. Chaque étape attend un clic. Celles qui échouent se sautent et se lisent sur leur page.
 async reunion(browser){
  const week=point(park(upTo(9)),7);
  const t=await desk(browser,{hosts:park(upTo(12)),init:{summaryDays:90},book:{days:90,choices:[0,30,90,365],points:[week],a:null,b:null}}),{page}=t;
  const state=()=>page.locator('.ln-steps li').evaluateAll(l=>l.map(n=>n.dataset.state));const run=async id=>{await page.locator('[data-run='+id+']').click();await t.settle()};
  await t.vue('reunion');assert(await page.locator('[data-run=load]').isDisabled());
  await page.getByLabel('Tableau de la réunion').selectOption('t:action');await run('board');
  assert.deepEqual(await page.evaluate(()=>natif.saves.at(-1).boards.map(b=>b.title)),['Vue d’ensemble','Réunion · Maintenance']);
  assert.deepEqual((await state()).slice(0,2),['ok','todo']);
  // Le serveur refuse : l’étape le dit, puis réussit.
  await run('load');await t.answer('hosts',null,{ok:false,error:'Serveur WAPT injoignable.'});await page.locator('li[data-step=load][data-state=fail]').waitFor();
  assert.match(await t.text('li[data-step=load]'),/Serveur WAPT injoignable/);
  const stamp=today('23:30');
  await page.evaluate(stamp=>{const base=natif.park;natif.park=()=>({...base(),stamp,supervision:natif.saves.at(-1)})},stamp);
  await run('load');await t.answer('hosts',{ready:true,count:COUNT,stamp});await page.waitForFunction(()=>natif.waiting.some(q=>q.op==='apply'));await t.apply(COUNT);
  await page.locator('li[data-step=load][data-state=ok]').waitFor();
  await run('read');assert.match(await t.text('li[data-step=read]'),/Aucun widget expiré/);
  await run('limits');assert.match(await t.text('li[data-step=limits]'),/Aucun seuil dans ce tableau/);
  assert.deepEqual((await state()).slice(4),['todo','todo'],'Une étape n’en lance pas une autre');
  await run('week');assert.match(await t.text('li[data-step=week]'),/même périmètre · \d+ mesures/);
  await run('pages');await page.locator('#lnPresent').waitFor();await t.shot('jours-reunion');
  const sent=(await page.evaluate(()=>natif.calls.length));await page.click('#lnPresent');await t.settle();
  assert.match(await page.evaluate(()=>document.querySelector('dialog[open]').innerText),/Semaine d’avant/);await t.shot('jours-pages');
  assert.deepEqual((await page.evaluate(n=>natif.calls.slice(n).map(q=>q.action),sent)).filter(a=>!['LastView','SaveStyle','Taskbar'].includes(a)),[]);
  await page.locator('#wxPresentation').getByText(/· Semaine d’avant/).first().click();await t.settle();
  assert.equal((await page.locator('#wxPresentation .pr-canvas:visible').innerText()).match(/En erreur\s+(\d+)/g)?.map(x=>x.replace(/\D+/,'')).join(' '),'9 12 3','Avant, après, écart');await page.locator('#wxPresentation').getByText(/^1 · /).first().click();await t.settle();
  // Enregistrer garde les pages du tableau, jamais celles que la réunion ajoute.
  const deck=page.locator('#wxPresentation');await deck.locator('input[type=text],input:not([type])').first().fill('Ouverture');await deck.getByRole('button',{name:'Enregistrer',exact:true}).click();await t.settle();
  const slides=(await page.evaluate(()=>{const s=natif.saves.at(-1);return s.boards.find(b=>b.id===s.active).slides}));
  assert.equal(slides[0].title,'Ouverture');assert(slides.every(s=>s.items.length&&s.items.every(i=>/^w\d+$/.test(i.id))),JSON.stringify(slides.map(s=>s.title)));
  await t.end()
 },
 async sautee(browser){
  const t=await desk(browser,{hosts:park(upTo(12))}),{page}=t;await t.vue('reunion');
  const run=async id=>{await page.locator('[data-run='+id+']').click();await t.settle()},skip=async id=>{await page.locator('[data-skip='+id+']').click();await t.settle()};
  await run('board');await skip('load');await run('read');await run('limits');await run('week');
  assert.equal(await page.getAttribute('li[data-step=week]','data-state'),'fail');assert.match(await t.text('li[data-step=week]'),/Aucun résumé gardé de 5 à 9 jours plus tôt/);
  await skip('week');await run('pages');await page.click('#lnPresent');await t.settle();
  const shown=await page.evaluate(()=>document.querySelector('dialog[open]').innerText);assert.match(shown,/Semaine d’avant · étape sautée/);
  await t.end()
 },
 // 135. Sans réseau : la démonstration a ses deux relevés simulés et n’écrit rien.
 async demonstration(browser){
  const t=await desk(browser,{connect:false,hosts:park()}).catch(e=>{throw e}),{page}=t;
  await page.getByRole('button',{name:'Essayer la démonstration'}).click();
  await t.answer('SupervisionDemo',{hosts:park(upTo(60)),server:'demo',user:'demo'});await t.settle();
  assert.match(await t.text('.sv-moved >> nth=0'),/au relevé fictif/);
  await t.vue('hier');assert.equal((await t.table('Depuis hier')).length,8);await t.vue('jours');assert.equal(await page.locator('.jr-dot').count(),15);
  await t.vue('reunion');for(const id of ['board','load','read','limits','week','pages']){await page.locator('[data-run='+id+']').click();await t.settle();assert.equal(await page.getAttribute('li[data-step='+id+']','data-state'),'ok',id)}
  await page.click('#lnPresent');await t.settle();assert.match(await page.evaluate(()=>document.querySelector('dialog[open]').innerText),/Semaine d’avant/);
  assert.equal((await t.calls('Summaries')).length,0);assert.equal((await t.calls('Api')).filter(q=>q.op!=='probe').length,0);await t.end()
 },
 // Au clavier d’une vue à l’autre. Chacune s’imprime avec ses propres lignes et son périmètre.
 async impression(browser){
  const t=await desk(browser,{hosts:park(upTo(2)),kept:{stamp:written(1),count:COUNT,hosts:park()},init:{summaryDays:90},book:{days:90,choices:[0,30,90,365],points:[point(park(upTo(4)),3)],a:null,b:null}}),{page}=t;await t.load(park(upTo(12)),today('23:05'));
  for(const [id,title] of [['hier','Depuis hier'],['jours','Tendances'],['sites','Sites et indicateurs'],['comparer','Comparer'],['reunion','Réunion du lundi']]){
   await page.focus('.sv-vues [data-vue='+id+']');await page.keyboard.press('Enter');await t.settle();assert.equal(await page.evaluate(()=>document.activeElement.dataset.vue),id);
   await page.locator('.sv-vues .wx-print').click();await page.locator('dialog[open]').waitFor().catch(async()=>{throw Error(id+' · '+await t.status())});const text=(await page.evaluate(()=>[...document.querySelectorAll('dialog[open]')].at(-1).innerText)).replace(/\s+/g,' ');
   assert(text.includes(title),id);assert.match(text,/2 844 postes · parc entier/);assert.doesNotMatch(text,/\[object|undefined|Colonne 1/);await page.keyboard.press('Escape');await t.settle()
  }
  await t.end()
 },
 // Chaque fonction se coupe : sa vue, son bandeau et ses demandes partent avec elle.
 async coupees(browser){
  const keys=['summaries','sinceYesterday','whereToStart','alertRules','compareBoards','siteHeat','mondayMeeting'],t=await desk(browser,{hosts:park(upTo(12)),init:{summaryDays:90}}),{page}=t;
  assert.equal(await page.locator('.sv-vues button:visible').count(),6);assert.equal(await page.evaluate(keys=>keys.every(k=>wxFeatures.can(k)),keys),true);
  await t.setDoc([board('b1',[widget('w1','error',{title:'Erreurs',threshold:5,rule:{kind:'percent',by:'site'}})])]);
  await page.evaluate(keys=>{dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:keys}}))},keys);
  await t.settle();
  assert.equal(await page.locator('.sv-vues button:visible').count(),0);assert.equal(await page.locator('#svNews:visible').count(),0);
  const sent=(await t.calls('Summaries')).length;await t.load(park(upTo(15)),today('20:05'));assert.equal((await t.calls('Summaries')).length,sent);
  assert.match(await t.text('.sv-grid'),/Seuils avancés désactivés/);assert.equal(await page.locator('.sv-moved:visible').count(),0);
  await t.end()
 }
};
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME,headless:true}),only=process.argv.slice(2);let bad=0;
 for(const [name,run] of Object.entries(suites)){
  if(only.length&&!only.includes(name))continue;
  try{await run(browser)}catch(e){bad++;console.error('ÉCHEC '+name+' · '+String(e.stack||e).split('\n').slice(0,14).join('\n'));for(const c of browser.contexts())await c.close()}
 }
 await browser.close();if(bad)process.exit(1);
 console.log('Résumés, repères, depuis hier, plan, seuils, comparaisons, sites et réunion OK.')
})();
