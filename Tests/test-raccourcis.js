'use strict';
// La touche « ? » et sa feuille. Chaque raccourci affiché est rejoué au clavier, touche par touche :
// une ligne sans essai, une touche oubliée ou une touche sans effet fait échouer la suite.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium}=require('playwright'),{start}=require('./natif-lectures.js'),nativeViews=require('./vues-rust.js');
const NAMES={'←':'ArrowLeft','→':'ArrowRight','↑':'ArrowUp','↓':'ArrowDown','Début':'Home','Fin':'End','Entrée':'Enter','Échap':'Escape',
 'Maj':'Shift','Ctrl':'Control','Menu':'ContextMenu','Suppr':'Delete','Page↑':'PageUp','Page↓':'PageDown'};
const combo=key=>key.replace('Page ','Page').split(' ').map(k=>NAMES[k]||(k.length===1?k.toLowerCase():k)).join('+');

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try{
  const commands=JSON.parse(fs.readFileSync(path.join(__dirname,'commandes.json'),'utf8'));
  const t=await start(browser,{}),p=t.page,go=await nativeViews(t,{
   hosts:{},reports:{reports:['19','24','31'].map(id=>({id,name:'Rapport fictif '+id}))},
   catalog:{packages:['outil-un','outil-deux','outil-trois'].map(name=>({name,version:'1.0'}))},
   Console:{commands,outputs:[{name:'hosts.count',kind:'text',text:'40 postes dans le relevé'}]},
   ConsoleHistory:{on:false,lines:[]}
  },{treeToggle:'expand'});
  const press=key=>p.keyboard.press(combo(key)),eval_=(fn,arg)=>p.evaluate(fn,arg);
  const at=()=>eval_(()=>{const n=document.activeElement;return n.id||n.dataset.route||n.dataset.go||n.textContent.trim()});
  const until=(fn,arg)=>p.waitForFunction(fn,arg),idle=()=>until(()=>!wxBusy());
  // Le curseur suit la touche dans une série : le rang visé est lu dans la page.
  const rank=selector=>eval_(s=>[...document.querySelectorAll(s)].filter(n=>n.getClientRects().length&&!n.disabled).indexOf(document.activeElement),selector);
  const count=selector=>eval_(s=>[...document.querySelectorAll(s)].filter(n=>n.getClientRects().length&&!n.disabled).length,selector);
  const walk=async(selector,first=0)=>{
   const n=await count(selector);assert.ok(n>2,selector+' · '+n);
   await press('Fin');assert.equal(await rank(selector),n-1);
   await press('↑');assert.equal(await rank(selector),n-2);
   await press('Début');assert.equal(await rank(selector),first);
   await press('↓');assert.equal(await rank(selector),first+1)
  };
  const studio=op=>eval_(op=>natif.calls.filter(q=>q.action==='Studio'&&q.form?.op===op).length,op);
  const asks=async(op,key,times=1)=>{const n=await studio(op);await press(key);await until(([op,n])=>natif.calls.filter(q=>q.action==='Studio'&&q.form?.op===op).length===n&&!wxBusy(),[op,n+times])};

  // Une ligne d’essai par ligne affichée. Le tableau donne l’écran, les touches rejouées et leur effet.
  const plays={
   keys:['Parc',['?'],async()=>{
    await p.focus('#title');await press('?');assert(await p.locator('#wxKeys').isVisible());
    await press('?');assert(!await p.locator('#wxKeys').isVisible());assert.equal(await at(),'title')
   }],
   quick:['Parc',['Ctrl K'],async()=>{await press('Ctrl K');assert(await p.locator('#searchBox').isVisible());assert.equal(await at(),'quickInput');await press('Échap')}],
   console:['Postes',['F12'],async()=>{await press('F12');assert.equal(await t.on(),'Console');await idle();await press('F12');assert.equal(await t.on(),'Postes')}],
   back:['Postes',['Alt ←'],async()=>{await go('Parc');await press('Alt ←');assert.equal(await t.on(),'Postes')}],
   mask:['Parc',['Ctrl Maj M'],async()=>{
    await press('Ctrl Maj M');await until(()=>document.documentElement.classList.contains('wx-masked'));
    await p.waitForTimeout(700);await p.keyboard.press('Space');await until(()=>!document.documentElement.classList.contains('wx-masked'))
   }],
   escape:['Parc',['Échap'],async()=>{
    await p.click('#finder');await press('Échap');assert(!await p.locator('#searchBox').isVisible());assert.equal(await at(),'finder');
    await p.click('#barBell');await press('Échap');assert(!await p.locator('#barPanel').isVisible());assert.equal(await at(),'barBell')
   }],
   quickMove:['Parc',['↑','↓'],async()=>{
    const list='#quickRows button';
    await press('Ctrl K');await press('↓');assert.equal(await rank(list),0);await press('↓');assert.equal(await rank(list),1);
    await press('↑');await press('↑');assert.equal(await at(),'quickInput');await press('Échap')
   }],
   quickOpen:['Parc',['Entrée'],async()=>{await press('Ctrl K');await p.keyboard.type('requetes');await press('Entrée');assert.equal(await t.on(),'Requetes')}],
   quickTab:['Parc',['Tab'],async()=>{await press('Ctrl K');await p.keyboard.type('pc-lab-0003');await press('Tab');assert.match(await t.text('#quickCount'),/gestes?$/);await p.click('#closeSearch')}],
   quickBack:['Parc',['Échap'],async()=>{
    await press('Ctrl K');await p.keyboard.type('pc-lab-0003');await press('Tab');await press('Échap');
    assert(await p.locator('#searchBox').isVisible());assert.doesNotMatch(await t.text('#quickCount'),/gestes?$/);assert.equal(await at(),'quickInput');await p.click('#closeSearch')
   }],
   hostWalk:['Accueil',['Alt ↑','Alt ↓'],async()=>{
    await eval_(()=>wxSource.open(wxSource.current().hosts[4]));await until(()=>!wxBusy());const name=()=>p.inputValue('#target'),first=await name();
    await press('Alt ↓');const next=await name();assert.notEqual(next,first);await press('Alt ↑');assert.equal(await name(),first)
   }],
   hostTabs:['Accueil',['←','→','Début','Fin'],async()=>{
    await eval_(()=>wxSource.open(wxSource.current().hosts[4]));await until(()=>!wxBusy());
    const tabs='#hostCard [role=tab]';await p.locator(tabs).first().focus();
    for(const [key,want] of [['→',1],['←',0],['Fin',await count(tabs)-1],['Début',0]]){await press(key);assert.equal(await rank(tabs),want,key)}
   }],
   navMove:['Parc',['↑','↓','Début','Fin'],async()=>{await p.focus('#nav button');await walk('#nav button')}],
   navFold:['Parc',['←','→'],async()=>{
    const group=p.locator('#nav .wx-disclosure[aria-expanded=false]').first(),n=await group.elementHandle();
    await group.focus();await press('→');assert.equal(await n.getAttribute('aria-expanded'),'true');assert.notEqual(await at(),await n.getAttribute('aria-label'));
    await press('←');await press('←');assert.equal(await n.getAttribute('aria-expanded'),'false')
   }],
   rowOpen:['Postes',['Entrée'],async()=>{await p.locator('#Postes tr.cx-host').first().focus();await press('Entrée');await until(()=>document.body.dataset.page==='Accueil')}],
   rowMenu:['Postes',['Maj F10','Menu'],async()=>{
    for(const key of ['Maj F10','Menu']){
     await p.locator('#Postes tr.cx-host').first().focus();await press(key);assert(await p.locator('#wxMenu').isVisible(),key);
     await press('Échap');assert(!await p.locator('#wxMenu').isVisible());assert(await eval_(()=>document.activeElement.matches('tr.cx-host')))
    }
   }],
   menuMove:['Postes',['↑','↓','Début','Fin'],async()=>{await p.locator('#Postes tr.cx-host').first().focus();await press('Maj F10');await walk('#wxMenu button');await press('Échap')}],
   modes:['Renommer',['←','→','Début','Fin'],async()=>{
    await p.focus('#pageModes [data-mode-page=Renommer]');
    for(const [key,page] of [['→','Interventions'],['←','Renommer'],['Fin','Ou'],['Début','Renommer']]){
     await press(key);await until(page=>document.body.dataset.page===page&&!wxBusy()&&document.activeElement.dataset.modePage===page,page)
    }
   }],
   widgetFind:['Parc',['Ctrl F'],async()=>{await p.locator('#pinAdd').click();await press('Tab');await press('Ctrl F');assert(await eval_(()=>document.activeElement.type==='search'));await press('Échap')}],
   widgetMove:['Parc',['↑','↓'],async()=>{
    await eval_(()=>wxReports.load());await idle();await p.locator('#pinAdd').click();await press('↓');
    const row=()=>eval_(()=>[...document.querySelectorAll('#widgetResults article')].indexOf(document.activeElement.closest('article')));
    assert.equal(await row(),0);await press('↓');assert.equal(await row(),1);await press('↑');assert.equal(await row(),0);await press('Échap')
   }],
   legend:['Supervision',['↑','↓','Début','Fin'],async()=>{
    const legend=await p.evaluateHandle(()=>[...document.querySelectorAll('#Supervision .sv-legend[role=group]')].find(n=>n.children.length>2));
    await legend.evaluate(n=>{n.id='legende';n.firstElementChild.focus()});await walk('#legende>*');await legend.evaluate(n=>n.removeAttribute('id'))
   }],
   slideSave:['Supervision',['Ctrl S'],async()=>{
    const n=(await t.calls('SaveSupervision')).length;
    await present();await change();await press('Ctrl S');await until(n=>natif.calls.filter(q=>q.action==='SaveSupervision').length===n+1,n);await leave()
   }],
   slideUndo:['Supervision',['Ctrl Z','Ctrl Y'],async()=>{
    await present();const n=await tiles();await change();assert.equal(await tiles(),n-1,'retrait');
    await press('Ctrl Z');assert.equal(await tiles(),n,'annulation');
    // La vignette est redessinée. Le curseur la retrouve, sinon la touche suivante se perd.
    await until(()=>document.activeElement.matches('.pr-mini'));await press('Ctrl Y');assert.equal(await tiles(),n-1,'rétablissement');await press('Ctrl Z');await leave()
   }],
   slideTurn:['Supervision',['Page ↑','Page ↓'],async()=>{
    await present();const shown=()=>eval_(()=>[...document.querySelectorAll('#wxPresentation .pr-mini')].findIndex(n=>n.getAttribute('aria-current')==='page'));
    assert.equal(await shown(),0);await press('Page ↓');assert.equal(await shown(),1);await press('Page ↑');assert.equal(await shown(),0);await leave()
   }],
   tileMove:['Supervision',['←','→','↑','↓'],async()=>{await present();for(const [key,side] of [['→','left'],['←','left'],['↓','top'],['↑','top']])await shift(key,side);await leave()}],
   tileSize:['Supervision',['Ctrl ←','Ctrl →','Ctrl ↑','Ctrl ↓'],async()=>{await present();for(const [key,side] of [['Ctrl ←','width'],['Ctrl →','width'],['Ctrl ↑','height'],['Ctrl ↓','height']])await shift(key,side);await leave()}],
   tileDrop:['Supervision',['Suppr'],async()=>{await present();const n=await tiles();await change();assert.equal(await tiles(),n-1);await press('Ctrl Z');await leave()}],
   showTurn:['Supervision',['←','→','Début','Fin'],async()=>{
    await show();const shown=()=>p.locator('#wxPresentation .pr-read select').inputValue(),last=String(await p.locator('#wxPresentation .pr-read select option').count()-1);
    for(const [key,value] of [['→','1'],['←','0'],['Fin',last],['Début','0']]){await press(key);assert.equal(await shown(),value,key)}
    await press('Échap');await leave()
   }],
   showQuit:['Supervision',['Échap'],async()=>{await show();await press('Échap');assert(!await p.locator('#wxPresentation .pr-read').isVisible());await leave()}],
   columnFilter:['Postes',['Maj F10','Menu'],async()=>{
    for(const key of ['Maj F10','Menu']){await p.locator('#Postes thead th button').nth(1).focus();await press(key);assert(await p.locator('dialog[open]').isVisible(),key);await press('Échap')}
   }],
   guideClose:['Postes',['Échap'],async()=>{
    for(const name of ['Recherche guidée','Filtres']){
     const b=p.locator('#Postes button').filter({hasText:name}).first();await b.click();assert.equal(await b.getAttribute('aria-expanded'),'true',name);
     await p.locator('#'+await b.getAttribute('aria-controls')).locator('select,input').first().focus();await press('Échap');assert.equal(await b.getAttribute('aria-expanded'),'false',name);assert(await b.evaluate(n=>n===document.activeElement),name)
    }
   }],
   boardOpen:['Supervision',['Ctrl 1','Ctrl 8'],async()=>{
    const tab=p.locator('#Supervision .sv-vues [data-vue]:not([data-vue=board])').first();if(await tab.count()){await tab.click();await press('Ctrl 1');assert.equal(await p.locator('#Supervision .sv-vues [data-vue=board]').getAttribute('aria-pressed'),'true')}
    await press('Ctrl 8');assert.match(await p.locator('#status').innerText(),/pas de tableau 8/)
   }],
   boardAlert:['Supervision',['Alt A'],async()=>{
    await p.locator('#sv-edit').focus();await press('Alt A');
    assert(await eval_(()=>!!document.activeElement.closest('[data-alert=true]')||/Aucun seuil atteint/.test(document.getElementById('status').textContent)))
   }],
   mapMove:['Terrain',['←','→','↑','↓'],async()=>{
    await map();await asks('zoom','+');
    for(const key of ['←','→','↑','↓']){await map();await asks('pan',key)}
   }],
   mapPin:['Terrain',['←','→','↑','↓'],async()=>{
    const on=()=>p.evaluate(()=>document.activeElement.closest('[data-map-pin]')?.dataset.key||'');
    await map();if(await p.locator('#Terrain [data-op=wide]').count())await asks('wide','Début');
    await map();await press('→');assert(await on(),'La première flèche rejoint un repère');
    const start=await on(),seen=new Set([start]);
    for(const key of ['→','→','←','←','←','↓','↓','↑','↑','↑']){await press(key);seen.add(await on())}
    assert(seen.size>=4&&!seen.has(''),'Les quatre flèches changent de repère')
   }],
   mapOpen:['Terrain',['Entrée'],async()=>{await map();const pin=p.locator('#Terrain g.geo-site').first();await pin.focus();await asks('site','Entrée')}],
   mapZoom:['Terrain',['+','-'],async()=>{await map();await asks('zoom','+');await map();await asks('out','-')}],
   mapWide:['Terrain',['Début'],async()=>{await map();await asks('zoom','+');await map();await asks('wide','Début')}],
   mapClose:['Terrain',['Échap'],async()=>{
    await map();const b=p.locator('#Terrain [data-map-tool=expand]');await b.click();assert.equal(await b.getAttribute('aria-pressed'),'true');
    await press('Échap');assert.equal(await b.getAttribute('aria-pressed'),'false')
   }],
   packageMove:['deploiement',['↑','↓'],async()=>{
    await packages();await press('↓');assert.equal(await rank('#deploiement .pk-hit'),0);await press('↓');assert.equal(await rank('#deploiement .pk-hit'),1);await press('↑');assert.equal(await rank('#deploiement .pk-hit'),0)
   }],
   packagePick:['deploiement',['Entrée'],async()=>{await packages();await press('↓');await press('Entrée');assert.match(await t.text('#deploiement .pk-footer'),/Choisi · outil-deux/)}],
   chartMove:['Requetes',['↑','↓'],async()=>{
    await p.locator('#queries [data-query-op=hosts]').click();await p.click('#q-run');await until(()=>$('q-rows')?.childElementCount&&!wxBusy());
    for(const kind of ['pie','bar']){
     await p.locator('#queries [data-chart-type='+kind+']').click();await p.locator('#q-chart-group').selectOption({label:'État'});
     const value=()=>eval_(()=>{const n=document.activeElement;return n.getAttribute('aria-valuenow')||n.textContent});
     await p.locator('#q-chart').locator('[role=slider],.wc-item').first().focus();
     const first=await value();await press('↑');const next=await value();assert.notEqual(next,first,kind);await press('↓');assert.equal(await value(),first,kind)
    }
   }],
   consoleRun:['Console',['Entrée'],async()=>{const n=(await t.calls('Console')).length;await line('hosts');await press('Entrée');await until(n=>natif.calls.filter(q=>q.action==='Console').length>n,n);await until(()=>!wxBusy())}],
   consoleTab:['Console',['Tab'],async()=>{await line('hos');await press('Tab');assert.match(await p.inputValue('#consoleLine'),/^hosts/)}],
   consolePast:['Console',['↑','↓'],async()=>{
    await line('hosts');await press('Entrée');await until(()=>!wxBusy());await line('brouillon');
    await press('↑');assert.equal(await p.inputValue('#consoleLine'),'hosts');await press('↓');assert.equal(await p.inputValue('#consoleLine'),'brouillon')
   }],
   consoleClear:['Console',['Ctrl L'],async()=>{await line('hosts');await press('Entrée');await until(()=>!wxBusy()&&$('consoleOutput').childElementCount);await press('Ctrl L');assert.equal(await p.locator('#consoleOutput>*').count(),0)}],
   consoleQuit:['Console',['Échap'],async()=>{await line('hosts');await press('Échap');assert.equal(await p.inputValue('#consoleLine'),'');assert.equal(await t.on(),'Console');await press('Échap');assert.notEqual(await t.on(),'Console')}],
   target:['Accueil',['Entrée'],async()=>{const n=(await t.calls('Network')).length;await p.fill('#target','PC-LAB-0002');await press('Entrée');await until(n=>natif.calls.filter(q=>q.action==='Network').length===n+1,n);await until(()=>!wxBusy())}],
   tabs:['Toolbox',['←','→','Début','Fin'],async()=>{
    const tab=()=>eval_(()=>{const n=document.activeElement;return n.getAttribute('aria-selected')==='true'&&n.id});
    await p.locator('#Toolbox [role=tab]').first().click();const first=await tab();
    await press('→');const second=await tab();assert(second&&second!==first);await press('←');assert.equal(await tab(),first);
    await press('Fin');assert(![first,second,false].includes(await tab()));await press('Début');assert.equal(await tab(),first)
   }],
   treeMove:['Annuaire',['↑','↓','Début','Fin'],async()=>{await tree();await p.locator('#Annuaire .ad-unit').first().focus();await walk('#Annuaire .ad-unit')}],
   treeFold:['Annuaire',['←','→'],async()=>{
    await tree();const open=p.locator('#Annuaire .ad-unit[aria-expanded=true]').first(),op=await open.evaluate(n=>n.closest('.ad-item').querySelector('.ad-toggle').dataset.op);
    await open.focus();await asks(op,'←');await tree();
    const shut=p.locator('#Annuaire .ad-unit[aria-expanded=false]').first();
    const wide=await shut.evaluate(n=>n.closest('.ad-item').querySelector('.ad-toggle').dataset.op);await shut.focus();await asks(wide,'→')
   }],
   adZones:['Annuaire',['F6','Maj F6'],async()=>{
    await tree();await p.focus('#title');
    const zone=()=>eval_(()=>document.activeElement.className.match(/ad-zone-(\w+)/)?.[1]);
    await press('F6');assert.equal(await zone(),'tree');await press('F6');assert.equal(await zone(),'list');
    await press('Maj F6');assert.equal(await zone(),'tree')
   }],
   treeReload:['Annuaire',['F5'],async()=>{await tree();await p.locator('#Annuaire .ad-unit').first().focus();await asks('tree','F5')}],
   ldap:['Annuaire',['Ctrl Entrée'],async()=>{await tree();const field=p.locator('#Annuaire .ad-query textarea[name=ldap]');await p.locator('#Annuaire .ad-ldap summary').first().click();await field.fill('(cn=demo*)');await asks('ldapSearch','Ctrl Entrée')}]
  };
  // Une composition quittée sans enregistrement se propose au retour : chaque essai repart du tableau.
  const present=async()=>{await p.click('#sv-present');const drop=p.getByRole('button',{name:'Abandonner le brouillon',exact:true});if(await drop.isVisible())await drop.click();await p.locator('#wxPresentation').waitFor()};
  const leave=async()=>{
   await p.locator('#wxPresentation').getByRole('button',{name:'Retour à la supervision'}).click();
   const quit=p.getByRole('button',{name:'Quitter sans enregistrer'});if(await quit.isVisible())await quit.click();
   await until(()=>!document.querySelector('#wxPresentation'))
  };
  const tiles=()=>p.locator('#wxPresentation .pr-area .pr-tile[tabindex]').count();
  // Après un retrait, le curseur rejoint la recherche de widgets, où Ctrl + Z corrige la saisie.
  const change=async()=>{await p.locator('#wxPresentation .pr-area .pr-tile[tabindex]').first().focus();await press('Suppr');await p.locator('#wxPresentation .pr-mini').first().focus()};
  const shift=async(key,side)=>{
   const tile=p.locator('#wxPresentation .pr-area .pr-tile[tabindex]').first();await tile.focus();
   const read=()=>tile.evaluate((n,side)=>parseFloat(n.style[side]),side),before=await read();
   await press(key);assert.notEqual(await read(),before,key)
  };
  const show=async()=>{await present();await p.locator('#wxPresentation').getByRole('button',{name:'Présenter',exact:true}).click();
   await until(()=>document.querySelector('#wxPresentation .pr-review:not([hidden]),#wxPresentation .pr-read:not([hidden])'));
   if(await p.locator('#wxPresentation .pr-review').isVisible()){await p.getByRole('checkbox',{name:'Continuer malgré tout'}).check();await p.getByRole('button',{name:'Présenter malgré tout'}).click()}
   await p.locator('#wxPresentation .pr-read').waitFor()};
  const map=async()=>{
   if(await p.locator('#Terrain [data-map-tool=map]').getAttribute('aria-pressed')!=='true')await p.click('#Terrain [data-map-tool=map]');
   await p.locator('#Terrain svg.ws-map').first().focus()
  };
  const packages=async()=>{
   if(!await p.locator('#deploiement .pk-hit').count())await p.locator('#deploiement').getByRole('button',{name:'Charger le catalogue'}).click();
   await p.locator('#deploiement .pk-hit').first().waitFor();await p.locator('#deploiement .pk-board input[type=search]').focus()
  };
  const line=async text=>{await p.fill('#consoleLine',text);await p.focus('#consoleLine')};
  const tree=async()=>{if(await count('#Annuaire .ad-unit')<3){await p.locator('#Annuaire .ad-toggle').first().click();await idle()}};

  // La feuille de chaque écran, comparée aux essais ci-dessus.
  const seen=new Map(),views=await eval_(()=>Object.keys(pages));
  for(const view of views){
   await go(view);await p.focus('#title');await press('?');
   const lines=await p.$$eval('#wxKeys [data-shortcut]',list=>list.map(n=>{
    const keys=[...n.querySelectorAll('kbd')].map(k=>{const c=k.cloneNode(true);for(const s of c.querySelectorAll('.wx-sr'))s.remove();return c.textContent});
    return [n.dataset.shortcut,keys,n.querySelector('dd').textContent]
   }));
   assert.ok(lines.length>10,view);
   for(const [id,keys,effect] of lines){
    assert(plays[id],'Raccourci affiché sans essai · '+id);assert.deepEqual(keys,plays[id][1],id);assert(effect.trim(),id);
    if(!seen.has(id))seen.set(id,new Set());seen.get(id).add(view)
   }
   await press('Échap');assert(!await p.locator('#wxKeys').isVisible());assert.equal(await at(),'title',view)
  }
  assert.deepEqual([...seen.keys()].sort(),Object.keys(plays).sort(),'Un essai ne correspond plus à une ligne affichée');
  assert.equal(seen.get('quick').size,views.length);assert.deepEqual([...seen.get('modes')],['Traiter','Garanties','Lots','deploiement','Operations','Analyse','Applications','Requetes','Service','Cache','Journaux','Interventions','Renommer','Ou','Pack','Entreprise','Lieux']);assert.deepEqual([...seen.get('hostTabs')],['Accueil','Inventaire']);
  assert.deepEqual([...seen.get('treeMove')],['Annuaire']);

  // Toutes les lignes sont rejouées avant de conclure : une panne n’en cache pas une autre.
  const broken=[];
  for(const [id,[view,,run]] of Object.entries(plays)){
   await go(view);await p.focus('#title');
   try{await run()}catch(error){broken.push(id+' · '+error.message.split('\n').slice(0,6).join(' '));await eval_(()=>{for(const d of document.querySelectorAll('dialog[open]'))d.close()})}
  }
  assert.deepEqual(broken,[]);

  // Dans un champ, « ? » s’écrit. Une fenêtre ou un menu ouvert garde la main.
  const shown=()=>p.locator('#wxKeys').isVisible();
  await go('Postes');const search=p.locator('#Postes input[type=search]').first();await search.focus();await press('?');
  assert(!await shown());assert.equal(await search.inputValue(),'?');await search.fill('');
  await p.focus('#title');await press('Ctrl K');await p.locator('#closeSearch').focus();await press('?');assert(!await shown());await press('Échap');
  await p.locator('#Postes tr.cx-host').first().focus();await press('Maj F10');await press('?');assert(!await shown());await press('Échap');
  // La souris passe par l’aide de l’écran, et le curseur revient sur le bouton.
  assert(!await p.locator('#wxKeysOpen').isVisible());await p.click('#toggleHint');await p.click('#wxKeysOpen');
  assert.equal(await t.text('#wxKeys section:first-child h3'),'Cet écran · Postes');assert.equal(await p.locator('#wxKeys kbd .wx-sr').first().textContent(),'point d’interrogation');
  await t.shot('raccourcis-postes');await press('Échap');assert.equal(await at(),'wxKeysOpen');
  await go('Laps');await press('?');assert.match(await t.text('#wxKeys section:first-child'),/Pas de touche particulière/);
  assert.deepEqual(t.faults,[]);await p.context().close();

  // Une fonction coupée emporte ses lignes. La feuille se coupe aussi.
  const cut={quick:['quick','quickMove','quickOpen'],recent:['back'],mask:['mask'],context:['rowMenu','menuMove'],Console:['console'],widgets:['widgetFind','widgetMove'],
   charts:['chartMove'],slides:['slideSave','slideUndo','slideTurn','tileMove','tileSize','tileDrop','showTurn','showQuit'],boardKeys:['boardOpen','boardAlert'],map:['mapMove','mapPin','mapOpen','mapZoom','mapWide','mapClose'],ldapSearch:['ldap']};
  const less=await start(browser,{style:{disabled:Object.keys(cut)}});
  const kept=await less.page.evaluate(()=>Object.keys(pages).flatMap(id=>{
   if(!wxFeatures.can(id))return [];
   show(id);wxRaccourcis.open();const ids=[...document.querySelectorAll('#wxKeys [data-shortcut]')].map(n=>n.dataset.shortcut);document.querySelector('#wxKeys').close();return ids
  }));
  assert.deepEqual(Object.values(cut).flat().filter(id=>kept.includes(id)),[]);assert(kept.includes('navMove')&&kept.includes('tabs'));
  assert.deepEqual(less.faults,[]);await less.page.context().close();
  const none=await start(browser,{style:{disabled:['keys']}});
  await none.page.focus('#title');await none.page.keyboard.press('?');await none.page.evaluate(()=>wxRaccourcis.open());await none.page.click('#toggleHint');
  assert(!await none.page.locator('#wxKeys').isVisible());assert(!await none.page.locator('#wxKeysOpen').isVisible());
  assert.deepEqual(none.faults,[]);await none.page.context().close();
  console.log('PASS raccourcis · '+Object.keys(plays).length+' lignes rejouées sur '+views.length+' écrans, saisie, menu, fonctions coupées')
 }finally{await browser.close()}
})().catch(error=>{console.error(error);process.exitCode=1});
