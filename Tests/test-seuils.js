'use strict';
// Seuils du parc : un seul réglage pour les filtres, les widgets et la fiche, avec le nombre de postes
// concernés avant d’appliquer. Les nombres attendus se calculent ici, sans les modules de la page.
const assert=require('node:assert/strict'),{chromium}=require('playwright'),{start}=require('./natif-lectures.js'),{parc,etendu}=require('./parc-postes.js');
const DAY=86400000,GIB=2**30,NOW=new Date('2026-10-12T08:00:00').getTime(),hosts=parc(900,NOW),found=etendu(hosts,NOW),wide=new Map(found.rows.map(r=>[r.uuid,r]));
const older=(key,days)=>hosts.filter(h=>h[key]&&NOW+3000-Date.parse(h[key])>days*DAY).length;
const full=(percent,gib)=>hosts.filter(h=>{const d=wide.get(h.uuid)?.drives.find(d=>d.name==='C:');return !!d&&(d.free<gib*GIB||d.free/d.size<percent/100)}).length;
const nombre=n=>n.toLocaleString('fr-FR').replace(/\s/g,' ');
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME});
 const open=async(options={})=>{
  const t=await start(browser,{hosts,serverVersion:'2.6.1.17706',clock:true,viewport:{width:1366,height:768},...options});
  t.saves=()=>t.page.evaluate(()=>natif.calls.filter(q=>q.action==='SaveStyle').map(q=>q.style));
  t.reglages=async()=>{await t.page.evaluate(()=>show('Reglages'));await t.answer('Studio',{html:'<p>Transferts</p>'});await t.page.clock.runFor(100)};
  t.lire=async()=>{await t.page.evaluate(()=>wxEtendu.ask());await t.answer('extended',{revision:1,warning:'',extended:found});await t.page.clock.runFor(900)};
  t.set=async(key,value)=>{await t.page.locator('#wxSeuils [data-seuil='+key+']').evaluate((n,v)=>{n.value=v;n.dispatchEvent(new Event(n.tagName==='SELECT'?'change':'input'))},String(value))};
  t.say=id=>t.text('#wxSeuils [data-id='+id+'] p');t.go=name=>t.page.locator('#wxSeuils').getByRole('button',{name,exact:true}).evaluate(n=>n.click());
  t.list=id=>t.page.evaluate(id=>{const l=wxParc.of(id),r=wxParc.read(l.query);return {query:l.query,help:l.help,n:r.rows?.length}},id);
  return t
 };
 const essais={
  async apercu(){
   const t=await open();await t.reglages();
   assert.equal(await t.say('contact'),nombre(older('contact',30))+' postes concernés');
   assert.equal(await t.say('disk'),'Nombre inconnu : relevé étendu non lu. Lire le relevé étendu');
   await t.lire();assert((await t.say('disk')).startsWith(nombre(full(10,10))+' postes concernés · '),await t.say('disk'));
   assert.match(await t.say('disk'),/ inconnus$/,'Un disque non mesuré ne compte pas comme bon');
   await t.set('contact',60);await t.set('inventory',45);await t.set('diskPercent',30);await t.set('agentParts',3);
   assert.equal(await t.say('contact'),'Aujourd’hui '+nombre(older('contact',30))+', avec ce choix '+nombre(older('contact',60))+' postes');
   assert((await t.say('inventory')).startsWith('Aujourd’hui '+nombre(older('inventory',30))+', avec ce choix '+nombre(older('inventory',45))+' postes'));
   assert((await t.say('disk')).includes('avec ce choix '+nombre(full(30,10))+' postes'));
   const late=v=>hosts.filter(h=>h.version===v).length;
   assert((await t.say('agent')).startsWith('Aujourd’hui '+nombre(late('2.5.5.15697')+late('2.6.1.17705'))+', avec ce choix '+nombre(late('2.5.5.15697'))+' postes'),await t.say('agent'));
   await t.shot('seuils-apercu');
   // Rien n’est parti et rien n’a changé.
   assert.deepEqual(await t.saves(),[]);assert.equal((await t.list('contact')).n,older('contact',30));
   await t.go('Annuler');assert.equal(await t.say('contact'),nombre(older('contact',30))+' postes concernés');assert.equal((await t.page.inputValue('#wxSeuils [data-seuil=contact]')),'30');await t.end()
  },
  async partout(){
   const t=await open();await t.lire();await t.reglages();
   await t.set('contact',60);await t.set('inventory',45);await t.set('diskGib',90);await t.set('agentParts',3);await t.go('Appliquer');await t.page.clock.runFor(900);
   assert.deepEqual(await t.saves(),[{thresholds:{contact:60,inventory:45,diskGib:90,agentParts:3}}]);
   assert.equal(await t.say('contact'),nombre(older('contact',60))+' postes concernés','Le nombre annoncé devient celui du jour');
   // Filtres de Postes : le nombre annoncé est celui qu’on y trouve, et l’explication donne la valeur.
   for(const [id,n,text] of [['contact',older('contact',60),'60 jours'],['inventaire-ancien',older('inventory',45),'45 jours'],['disque',full(10,90),'90 Gio'],['agent',hosts.filter(h=>h.version==='2.5.5.15697').length,'']]){
    const l=await t.list(id);assert.equal(l.n,n,id);assert(l.help.includes(text),l.help)
   }
   assert.equal((await t.list('contact')).query,'contact:>60j');
   // Un widget compte la même chose que la liste.
   assert.deepEqual(await t.page.evaluate(()=>['list-contact','list-inventaire-ancien','list-disque','list-silence'].map(m=>wxParc.indicator(m,wxSource.current().hosts).value)),[older('contact',60),older('inventory',45),full(10,90),older('contact',60)]);
   // Tableau de bord, postes à recontacter, contrôle avant envoi.
   assert.equal(await t.page.evaluate(()=>wxDashboard.scope().days),60);
   const quiet=hosts.find(h=>h.contact&&NOW-Date.parse(h.contact)>46*DAY&&NOW-Date.parse(h.contact)<59*DAY);assert(quiet);
   const fiche=await t.page.evaluate(h=>wxConstats.list({host:h}).checks.map(c=>[c.key,c.state]),quiet),state=Object.fromEntries(fiche);
   assert.equal(state.contact,'info');assert.equal(state.inventory,'warn');
   assert.equal(await t.page.evaluate(h=>{const r={...h,contact:Date.parse(h.contact),inventory:Date.parse(h.inventory)};return wxEligibilite.reasons([r],{eligibility:['ready']}).get(r).all.map(x=>x.key).join()},{...quiet,status:'OK',audit:'OK'}),'inventory');
   await t.page.evaluate(()=>show('Postes'));await t.page.clock.runFor(900);
   assert.equal(await t.page.inputValue('#machineFollowDays'),'60');
   await t.reglages();await t.go('Valeurs d’origine');await t.go('Appliquer');assert.deepEqual((await t.saves()).at(-1),{thresholds:{}});
   assert.equal((await t.list('contact')).query,'contact:>30j');await t.end()
  },
  async bornes(){
   const t=await open();await t.reglages();const save=t.page.locator('#wxSeuils').getByRole('button',{name:'Appliquer',exact:true});
   for(const [key,value,text] of [['contact',0,'De 1 à 3 650 jours, en nombre entier.'],['contact',3651,'De 1 à 3 650 jours, en nombre entier.'],['inventory','','De 1 à 3 650 jours, en nombre entier.'],['diskPercent',51,'De 1 à 50 %, en nombre entier.'],['diskGib',1.5,'De 1 à 500 Gio, en nombre entier.']]){
    await t.set(key,value);assert.equal(await t.say(key.startsWith('disk')?'disk':key),text,key+' '+value);assert(await save.isDisabled());assert.equal(await save.getAttribute('data-why'),'Corrigez la valeur signalée.');await t.go('Annuler')
   }
   assert.deepEqual(await t.saves(),[]);
   // Une valeur hors bornes venue d’ailleurs reprend celle d’origine, jamais zéro.
   await t.page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{thresholds:{contact:0,inventory:7,autre:3}}})));
   assert.deepEqual(await t.page.evaluate(()=>[wxSeuils.contact,wxSeuils.inventory]),[30,7]);await t.end()
  },
  // Un enregistrement refusé rend les seuils précédents partout, et le dit.
  async refus(){
   const t=await open({style:{thresholds:{contact:20},origin:{disabled:'default',thresholds:'portable'}}});await t.reglages();
   assert.match(await t.text('#wxSeuils'),/Ces seuils viennent de : le fichier WAPTEXT-Master\.json/);
   assert.equal(await t.page.evaluate(()=>wxDashboard.scope().days),20);
   await t.page.evaluate(()=>{const post=chrome.webview.postMessage;chrome.webview.postMessage=q=>q.action==='SaveStyle'?natif.emit({action:'SaveStyle',ok:false,error:'Dossier protégé.'}):post(q)});
   await t.set('contact',90);await t.go('Appliquer');
   assert.match(await t.status(),/Affichage non enregistré\. Dossier protégé\./);assert.equal((await t.list('contact')).query,'contact:>20j');
   assert.equal(await t.page.inputValue('#wxSeuils [data-seuil=contact]'),'20');
   // Coupée, la section disparaît et les seuils restent.
   await t.page.evaluate(()=>dispatchEvent(new CustomEvent('wxPrefs',{detail:{disabled:['thresholds']}})));
   assert(await t.page.locator('#wxSeuils').isHidden());assert.equal((await t.list('contact')).query,'contact:>20j');await t.end()
  },
  // Ctrl + K mène au réglage lui-même, curseur posé.
  async recherche(){
   const t=await open({clock:false});await t.page.keyboard.press('Control+k');await t.page.keyboard.type('seuils du parc');
   await t.page.locator('dialog[open]').getByText('Seuils du parc',{exact:true}).first().click();await t.answer('Studio',{html:'<p>Transferts</p>'});
   await t.page.waitForFunction(()=>document.activeElement?.dataset.seuil==='contact');await t.end()
  },
  async ecrans(){
   for(const [name,options] of [['petit-sombre',{viewport:{width:900,height:600},theme:'dark'}],['sans-parc',{connect:false}]]){
    const t=await open(options);await t.reglages();await t.page.locator('#wxSeuils').evaluate(n=>n.scrollIntoView());await t.shot('seuils-'+name);
    if(options.connect===false)for(const id of ['contact','inventory','disk','agent'])assert.equal(await t.say(id),'Nombre inconnu : aucun parc lu.');
    assert(await t.page.evaluate(()=>{const n=document.querySelector('#wxSeuils');return n.scrollWidth<=n.clientWidth+1&&document.documentElement.scrollWidth<=innerWidth}));await t.end()
   }
  }
 };
 const wanted=process.argv.slice(2);
 for(const [name,run] of Object.entries(essais))if(!wanted.length||wanted.includes(name)){try{await run()}catch(e){console.error('Échec dans '+name);throw e}}
 await browser.close();console.log('Seuils du parc OK · '+Object.keys(essais).join(', '))
})().catch(e=>{console.error(e);process.exit(1)});
