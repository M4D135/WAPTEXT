'use strict';
// Rejoue les réponses produites par studio::tests::ecrans_synthetiques.
// Les interactions de carte et les transferts utilisent les rendus Rust sans service cartographique.
const goToPage=require('./navigation');
const {chromium}=require('playwright');
const fs=require('node:fs'),path=require('node:path');
const assert=require('node:assert/strict');

function mock(views){
 const callbacks=[];
 const locations=[["VA", "ASTRAL"], ["AM", "Arche Minérale"], ["CE", "Cité Étoile"], ["NO", "Nuage Opale"], ["SL", "Station Lunaire"], ["PA", "Pavillon Azur"], ["VI", "Vallon Iris"], ["CH", "Colline Hélios"], ["CA", "Campus Aurore"], ["AU", "Atelier Uranie"], ["IS", "Institut Solaire"], ["MA", "Maison Astrale"], ["AR", "Agora Rubis"]];
 const hosts=Array.from({length:2844},(_,i)=>{
  const n=i+1,[code,place]=locations[n%locations.length];
  const name='P990001'+code+'0'+String(Math.floor(n/1000)+1).padStart(2,'0')+String(n%1000).padStart(3,'0');
  return {name,fqdn:name,site:code,ou:'OU='+place+'-'+code+',OU=SITES,OU=WINDOWS 11,OU=Postes,DC=example,DC=invalid',
   uuid:'00000000-0000-4000-8000-'+String(n).padStart(12,'0'),
   model:n%3===0?'Portable 14':'Station 15',contact:'2026-12-28T07:15:12',os:'Windows 11 Pro',reachable:n%3!==0,
   version:n%14===0?'2.6.0':'2.6.1',status:n%8===0?'ERROR':'OK',audit:n%12===0?'ERROR':'OK'}
 });
 const connection={server:'https://wapt.example.invalid',user:'Démonstration',stamp:'28/12/2026 10:45:00'};
 window.calls=[];
 window.chrome=window.chrome||{};
 window.chrome.webview={
  addEventListener(event,fn){if(event==='message')callbacks.push(fn)},
  postMessage(v){
   const {action,module,revision,selected,form}=v;
   const reply=(data={})=>setTimeout(()=>callbacks.forEach(fn=>fn({data:{action,data,ok:true}})),12);
   window.calls.push({action,op:v.op,module,revision,selected,form});
   if(action==='Init')return reply({api:true,views:[],pins:[],page:'Parc',local:'PILOTE',target:'',
      style:{theme:'light'},active:'',accounts:[]});
   if(action==='Api'&&v.op==='probe')return reply(connection);
   if(action==='Api'&&v.op==='connect')return reply({...connection,hosts,revision:7});
   if(action==='SaveStyle'||action==='Convert')return reply();
   if(action==='Studio'){
    let key=module+'-'+form.op+(form.op==='layer'?'-'+form.key:'');
    if(module==='Terrain'&&form.op==='open'&&window.emptyMap)key='Terrain-empty';
    if(module==='Terrain'&&form.op==='background')key='Terrain-open';
    const view=views[key];
    if(!view||view.module!==module||view.revision!==revision)throw new Error('Vue Rust absente ou périmée pour '+module+' / '+form.op);
    if(module==='Terrain'&&form.op==='background'){
     if(window.noBackground)return reply({...view,background:null});
     // Un minuscule fond synthétique, sans fichier ni accès au fournisseur.
     const tile=document.createElement('canvas');
     tile.width=16;tile.height=10;
     const ctx=tile.getContext('2d');
     ctx.fillStyle='#89b8cf';ctx.fillRect(0,0,tile.width,tile.height);
     const jpeg=tile.toDataURL('image/jpeg').split(',')[1];
     return reply({...view,background:{kind:form.background,jpeg,x:0,y:0,width:640,height:400}})
    }
    if(['site','zoom','lots','focus','focusFlags'].includes(form.op)&&form.key!=='VA')throw new Error('Code de site inattendu');
    if(form.op==='lots'&&window.staleLot)return reply({...view,revision:revision-1});
    return reply(view)
   }
   throw new Error('Commande non prévue '+action)
  }
 }
}

(async()=>{
 const views=JSON.parse(fs.readFileSync(path.join(__dirname,'vues.json'),'utf8'));
 for(const [name,view] of Object.entries(views)){
  assert.doesNotMatch(view.html,/\b(?:Pesto|Domenia|GLPI)\b/i,'Libellé de projet résiduel dans '+name)
 }
 const index=fs.readFileSync(path.join(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 const failures=[];
 try{
  const viewport={width:1600,height:1110};
  const page=await browser.newPage({viewport,locale:'fr-FR'});
  page.setDefaultTimeout(7500);
  page.on('pageerror',err=>{failures.push(err.message);console.error(err.message)});
  await page.addInitScript(mock,views);
  const url='https://waptext.invalid/index.html';
  await page.route('**/*',route=>{
   if(route.request().url()===url)return route.fulfill({contentType:'text/html; charset=utf-8',body:index});
   failures.push('Accès réseau inattendu');return route.abort()
  });
  const click=selector=>page.locator(selector).click();
  const ready=()=>page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  const studioCalls=()=>page.evaluate(()=>window.calls.filter(v=>v.action==='Studio'));
  const invoke=async(module,action,form)=>{
   const before=(await studioCalls()).length;
   await action();
   await page.waitForFunction(n=>window.calls.filter(v=>v.action==='Studio').length>n,before);
   await ready();
   const calls=await studioCalls();
   assert.equal(calls.length,before+1,'Une seule demande par geste');
   const last=calls.at(-1);
   assert.equal(last.module,module);
   assert.equal(last.revision,7);
   assert.deepEqual(last.selected,[0,1,2]);
   assert.deepEqual(last.form,form);
   assert.equal(await page.locator('#'+module+' [data-studio]').getAttribute('data-revision'),'7');
  };
  const nav=id=>goToPage(page,id);
  const open=async id=>{
   // Un mode de « Sites et codes » s’ouvre depuis cet écran, une demande par geste.
   if(['Pack','Entreprise'].includes(id)&&!await page.locator('[data-mode-page="'+id+'"]').isVisible())await invoke('Lieux',()=>nav('Lieux'),{op:'open'});
   return invoke(id,()=>nav(id),{op:'open'})
  };
  const theme=async mode=>{
   await page.getByRole('button',{name:'Thème de l’interface',exact:true}).click();
   await click('#wxThemeMenu [data-theme-choice="'+mode+'"]');
   await page.waitForFunction(value=>document.documentElement.dataset.theme===value&&!document.documentElement.classList.contains('wx-switching'),mode);
  };
  const shot=async label=>{
   if(!process.env.WX_SCREENS)return;
   await page.evaluate(zoom=>{
    const main=document.getElementById('main');
    main.scrollTop=0;
    if(zoom){
     const box=document.querySelector('#Terrain svg.ws-map[role=group]').closest('.card').getBoundingClientRect();
     main.scrollTop=box.top-main.getBoundingClientRect().top-15;
    }
   },label==='Zoom34');
   await page.waitForTimeout(140);
   fs.mkdirSync(process.env.WX_SCREENS,{recursive:true});
   await page.screenshot({path:path.join(process.env.WX_SCREENS,label+'.png'),animations:'disabled'})
  };
  const terrain=page.locator('#Terrain'),atlas=terrain.locator('[data-atlas]');
  const map=terrain.locator('svg.ws-map[role=group]');
  const tool=key=>terrain.locator('[data-map-tool="'+key+'"]');
  const control=(op,key)=>terrain.locator('button[data-op="'+op+'"]'+(key?'[data-key="'+key+'"]':''));
  const change=(op,key='')=>invoke('Terrain',()=>control(op,key).filter({visible:true}).first().click(),{op,key});
  const switchMode=async mode=>{
   const before=await studioCalls();
   await tool(mode).click();
   assert.equal(await tool(mode).getAttribute('aria-pressed'),'true');
   assert.equal(await terrain.locator('.geo-list').isVisible(),mode==='list');
   assert.equal(await map.isVisible(),mode==='map');
   assert.deepEqual(await studioCalls(),before,'Le choix de la présentation reste local')
  };
  const checkMap=async()=>{
   assert.equal(await atlas.count(),1,'Une seule surface de carte');
   assert.equal(await map.count(),1,'Une seule carte SVG');
   assert.equal(await map.getAttribute('viewBox'),'0 0 640 400');
   assert(await map.locator('path').count()>0,'Tracé de la carte absent');
   const groups=map.locator('g[role=button][data-op][tabindex="0"]');
   assert(await groups.count()>0,'Groupes cliquables absents');
   assert.equal(await map.locator('g[data-map-pin]').count(),await groups.count());
   assert.equal(await terrain.locator('[data-op=route],[data-op=add],[data-op=optimise]').count(),0);
   assert.doesNotMatch(await terrain.innerText(),/tournée|itinéraire/i);
   assert(await groups.locator('text').evaluateAll(nodes=>nodes.length>0&&nodes.every(el=>getComputedStyle(el).stroke==='none')),
     'Les libellés de la carte héritent du contour des icônes');
   const rendered=await map.evaluate(el=>{
    const rect=el.getBoundingClientRect();
    const box=el.closest('.card').getBoundingClientRect();
    const active=Array.from(el.querySelectorAll('g[role=button]'));
    return {
     width:rect.width,height:rect.height,inside:rect.x>=box.x-1&&rect.right<=box.right+1,
     valid:active.every(g=>g.getAttribute('aria-label')&&g.getBBox().width>0&&g.getBBox().height>0),
     points:el.querySelector('path').getTotalLength()
    }
   });
   assert(rendered.width>155&&rendered.height>90&&rendered.inside&&rendered.valid&&rendered.points>1,JSON.stringify(rendered));
  };
  const layout=async(id,width)=>{
   assert.equal(await page.locator('.page:visible').getAttribute('id'),id);
   const widths=await page.locator('#main, .page:visible, .page:visible [data-studio]').evaluateAll(nodes=>
     nodes.map(el=>[el.id||'studio',el.clientWidth,el.scrollWidth]));
   for(const [name,client,scroll] of widths)assert(client>0&&scroll<=client+1,id+' '+width+' '+name+' '+client+' / '+scroll);
   if(id==='Terrain'&&await map.isVisible())await checkMap()
  };
  const expanded=async value=>{
   assert.equal(await tool('expand').getAttribute('aria-pressed'),String(value));
   assert.equal(await atlas.evaluate(el=>el.classList.contains('is-expanded')),value)
  };
  const testTools=async()=>{
   const before=await studioCalls();
   const pins=map.locator('g[data-map-pin]'),tip=terrain.locator('[data-map-tip]');
   assert(await pins.count()>=2);
   await pins.first().hover();await tip.waitFor({state:'visible'});
   assert.equal(await tip.textContent(),await pins.first().getAttribute('aria-label'));
   await page.mouse.move(1,1);
   await pins.nth(1).focus();await tip.waitFor({state:'visible'});
   assert.equal(await tip.textContent(),await pins.nth(1).getAttribute('aria-label'));
   await tool('expand').click();await expanded(true);
   assert.deepEqual(await studioCalls(),before,'Le survol, le focus et la vue agrandie restent locaux');
   for(const key of ['volume','attention','status']){
    await change('layer',key);
    await expanded(true);
    const active=terrain.locator('button[data-op=layer][aria-pressed=true]');
    assert.equal(await active.count(),1);
    assert.equal(await active.getAttribute('data-key'),key);
    assert.deepEqual((await terrain.locator('button[data-op=layer]').evaluateAll(l=>l.map(n=>n.dataset.key))).sort(),['attention','status','volume','worse']);assert.equal(await terrain.locator('button[data-op=layer][aria-pressed=false]').count(),3);
    assert.deepEqual(await page.evaluate(()=>wxPostes.batchInfo().indices),[0,1,2])
   }
   await page.keyboard.press('Escape');await expanded(false);
   assert.equal((await studioCalls()).length,before.length+3);
   await checkMap()
  };
  // Glisser le fond et non un repère. Choisir le point avec la transformation
  // du SVG réellement affiché, y compris si la hauteur est limitée par la vue.
  const dragLeft=async()=>{
   const point=await map.evaluate(el=>{
    const m=el.getScreenCTM(),dx=Math.round(96*m.a);
    if(Math.round(dx/m.a)!==96)return null;
    for(let y=100;y<=300;y+=40)for(let x=360;x<=560;x+=40){
     const p=new DOMPoint(x,y).matrixTransform(m);
     const a=Math.round(p.x),b=Math.round(p.y);
     const clear=[a,a-dx].every(u=>{
      const hit=document.elementFromPoint(u,b);
      return hit&&el.contains(hit)&&!hit.closest('g[data-map-pin]')
     });
     if(clear)return {x:a,y:b,dx}
    }
    return null
   });
   assert(point,'Aucun fond de carte accessible au glisser');
   await page.mouse.move(point.x,point.y);await page.mouse.down();
   await page.mouse.move(point.x-point.dx,point.y,{steps:8});await page.mouse.up()
  };
  await page.goto(url);
  await page.waitForFunction(()=>window.calls.some(c=>c.op==='probe'));await ready();
  await click('#dash-refresh');
  await page.fill('#apiUser','demo');await page.fill('#apiPass','simulation');
  await click('#apiSubmit');await ready();await nav('Postes');await ready();
  const names=['P990001AM001001','P990001CE001002','P990001NO001003'];
  const va=Array.from({length:218},(_,i)=>13*i+12);
  const signal=va.filter(i=>(i+1)%3===0||(i+1)%8===0||(i+1)%12===0);
  const selectThree=async()=>{
   await page.fill('#machineQuery',names.join('|'));
   for(const name of names)await page.locator('#machines tbody tr').filter({hasText:name}).locator('input[type=checkbox]').check();
   assert.equal(await page.locator('#machineSelected').getAttribute('data-count'),'3')
  };
  assert.equal(await page.locator('#machineCount').getAttribute('data-count'),'2844');
  await selectThree();

  const modules=['Terrain','Lieux','Entreprise','Reglages','ClientWapt','Pack'];
  const styles=new Map();
  for(const mode of ['light','dark']){
   if(mode==='dark')await theme('dark');
   for(const id of modules){
    await open(id);
    await layout(id,viewport.width);
    const card=page.locator('#'+id+' [data-studio] .card').first();
    const color=await card.evaluate(el=>getComputedStyle(el).color);
    if(mode==='light')styles.set(id,color);
    else assert.notEqual(color,styles.get(id),'Couleur de texte inchangée pour '+id);
    switch(id){
     case 'Terrain':
      assert.match(await page.locator('#Terrain').innerText(),/26\s+Sites géolocalisés/);
      assert(await terrain.locator('.geo-list').isVisible());
      assert(!await map.isVisible());
      const row=terrain.locator('.geo-list tr').filter({hasText:'Véga Atelier'});
      assert.equal(await row.locator('[data-op=focus]').innerText(),'218');
      assert.equal(await row.locator('[data-op=focusFlags]').innerText(),'90');
      assert(await row.locator('[data-op=lots]').isVisible());
      if(mode==='light')await shot('Sites');
      await switchMode('map');
      await checkMap();
      assert(await map.locator('g[data-op=site]').count()>0);
      assert(await map.locator('[data-map-pin]').evaluateAll(pins=>pins.every(p=>p.querySelectorAll(':scope>text').length===2)));
      if(mode==='light'){await shot('Carte34');await testTools()}
      break;
     case 'Lieux': {
      const rows=page.locator('#Lieux table tbody tr');
      assert.equal(await rows.count(),26);
      const entry=rows.filter({hasText:'Véga Atelier'});
      assert.equal(await entry.count(),1);
      assert.equal(await entry.locator('td').nth(2).innerText(),'VA');
      assert.equal(await entry.locator('td').nth(4).innerText(),'218');
      assert.equal(await entry.locator('input[name=town]').inputValue(),'Démo Albéa');
      assert(Math.abs(Number(await entry.locator('[name=lat]').inputValue())-43.565)<0.000001);
      assert(Math.abs(Number(await entry.locator('[name=lon]').inputValue())-5.125)<0.000001);
      assert.equal(await page.locator('#Lieux [data-op=editPlace]').count(),27);
      for(const op of ['exportPlaces','importPlaces','defaultPlaces'])assert(await page.isVisible('#Lieux [data-op='+op+']'));
      if(mode==='light')await shot('Lieux34');
      assert.equal(await page.locator('#Lieux [name=services],#Lieux [name=preprodService]').count(),0);
      assert.equal(await page.locator('#Lieux table[data-places] th .tw-sort').count(),8);
      await page.locator('#Lieux th .tw-sort').first().click();
      for(const op of ['copyPlace','deletePlace']){
       await entry.locator('td:last-child > details > summary').click();
       const panel=page.locator('#Lieux tr.place-detail');
       await panel.waitFor();
       assert.equal(await panel.locator('td').getAttribute('colspan'),'8');
       assert(await panel.evaluate(n=>n.clientWidth===n.previousElementSibling.clientWidth));
       assert.equal(await panel.locator('[name=code]').getAttribute('placeholder'),'Automatique · '+await entry.locator('td').nth(2).innerText());
       await panel.locator('[name=town]').fill('Brouillon');
       await page.locator('#Lieux th .tw-sort').first().click();
       assert.equal(await panel.evaluate(n=>n.previousElementSibling.cells[0].innerText),'Véga Atelier');
       await entry.locator('td:last-child > details > summary').click();
       await panel.waitFor({state:'detached'});
       await entry.locator('td:last-child > details > summary').click();
       assert.equal(await panel.locator('[name=town]').inputValue(),'Brouillon');
       await invoke('Lieux',()=>panel.locator('[data-op='+op+']').click(),{op,key:'0'});
       if(op==='copyPlace'){
        const draft=page.locator('#Lieux details[open] form');
        assert.equal(await draft.locator('[name=town]').inputValue(),'Démo Albéa');
        assert.equal(await draft.locator('[name=label]').inputValue(),'');
        assert.equal(await draft.locator('[name=code]').inputValue(),'');
        assert.equal(await draft.locator('[name=lat]').inputValue(),'43.565');
        assert.equal(await draft.locator('[name=linkedCodes]').inputValue(),'')
       }else{
        assert.equal(await page.locator('#Lieux table[data-places] tbody tr').count(),25);
        assert.equal(await page.locator('#Lieux [data-op=applyPlaces]').innerText(),'Confirmer la suppression');
        assert.match(await card.innerText(),/Postes associés actuellement · 0/)
       }
       await invoke('Lieux',()=>click('#Lieux [data-op=cancelPlaces]'),{op:'cancelPlaces'});
       assert.equal(await entry.count(),1)
      }
      break
     }
     case 'Entreprise':
      assert.match(await card.innerText(),/Détection locale/);
      assert(await page.isVisible('#Entreprise [data-op=preview]'));
      assert(await page.isVisible('#Entreprise [name=ask]'));
      await page.selectOption('#Entreprise [name=mode]','generic');
      await page.selectOption('#Entreprise [name=siteMode]','name');
      await page.fill('#Entreprise [name=offset]','3');
      assert.equal(await page.inputValue('#Entreprise [name=offset]'),'3');
      break;
     case 'ClientWapt':
      assert.match(await card.innerText(),/Aucun client détecté/);
      assert.equal(await page.locator('#ClientWapt [data-op=check]').count(),0);
      assert(await page.isVisible('#ClientWapt [data-op=pick]'));
      assert(await page.isVisible('#ClientWapt [data-view=Pack]'));
      if(mode==='light')await shot('ClientWapt');
      break;
     case 'Pack':
      assert(await page.locator('#Pack [name=display]').isChecked());
      assert.equal(await page.locator('#Pack [data-op=save]').count(),0);
      assert(await page.isVisible('#Pack [data-op=exportPortable]'));
      if(mode==='light')await shot('Pack');
      await invoke('Pack',()=>click('#Pack button[data-op=loadMap]'),{op:'loadMap'});
      await invoke('Pack',()=>click('#Pack button[data-op=loadRules]'),{op:'loadRules'});
      assert.equal(await page.locator('#Pack tbody tr').count(),1);
      assert.match(await page.innerText('#Pack tbody'),/Ville test/);
      assert.match(await page.innerText('#Pack tbody'),/Service 007/);
      const target=page.getByLabel('Rattacher la préproduction au site',{exact:true});
      assert(await target.isVisible());
      assert.equal(await target.evaluate(input=>input.list?.id),'packPreprodSites');
      await target.fill('XY');
      const beforeEnter=(await studioCalls()).length;
      await target.press('Enter');
      assert.equal((await studioCalls()).length,beforeEnter,'Choisir un code ne doit pas sauvegarder les réglages');
      assert(await page.isVisible('#Pack [data-op=exportPortable]'));
      if(mode==='light')await shot('Portable');
      await click('#Pack details summary');
      await invoke('Pack',()=>click('#Pack button[data-op=preview]'),{display:'1',filters:'1',rules:'1',sites:'1',preprodTarget:'XY',op:'preview'});
      assert.match(await page.innerText('#Pack'),/WAPTEXT-Master.json/);
      assert.match(await page.innerText('#Pack'),/AB → XY/);
      assert.match(await page.innerText('#Pack'),/SHA256.txt/);
      assert(await page.isVisible('#Pack [data-op=save]'));
      if(mode==='dark')await shot('Pack-verification');
      await invoke('Pack',()=>click('#Pack [data-op=open]'),{op:'open'});
      break;
     case 'Reglages': {
      const transfer=page.locator('#Reglages form').filter({has:page.locator('[data-op=export]')});
      const reset=page.locator('#Reglages form').filter({has:page.locator('[data-op=defaults]')});
      assert(await transfer.locator('[name=display]').isChecked());
      assert(await transfer.locator('[name=filters]').isChecked());
      assert(await transfer.locator('[data-op=import]').isVisible());
      assert(await reset.locator('[name=display]').isChecked());
      assert(!await reset.locator('[name=filters]').isChecked());
      assert(!await reset.locator('[name=widgets]').isChecked());
      assert.equal(await page.locator('#Reglages [data-op=apply]').count(),0);
      assert.equal(await page.inputValue('#Reglages [name=theme]'),'system');
      assert.equal(await page.inputValue('#Reglages [name=pane]'),'none');
      if(mode==='dark')await shot('Reglages34');
      break
     }
    }
    for(const width of [780,510]){
     await page.setViewportSize({width,height:820});
     await layout(id,width)
    }
    await page.setViewportSize(viewport);
    if(id==='Terrain'&&mode==='dark'){
     await switchMode('list');
     await change('site','VA');
     await switchMode('map');
     await invoke('Terrain',()=>map.locator('g[data-op=zoom][data-key=VA]').press('Enter'),{op:'zoom',key:'VA'});
     await invoke('Terrain',()=>map.press('ArrowRight'),{op:'pan',key:'96,0'});
     await change('out');
     await checkMap()
    }
   }
  }
  await theme('light');
  // « Voir » ouvre un périmètre, sans cocher ses machines. Les postes à
  // plusieurs signaux ne doivent apparaître qu'une fois dans ce périmètre.
  for(const [op,indices] of [['focus',va],['focusFlags',signal]]){
   await open('Terrain');await change('site','VA');await change(op,'VA');
   assert(await page.isVisible('#Postes'));
   assert.equal(await page.locator('#machineCount').getAttribute('data-count'),String(indices.length));
   assert.equal(await page.locator('#machineSelected').getAttribute('data-count'),'0');
   await click('#machineAll');
   assert.deepEqual(await page.evaluate(()=>wxPostes.batchInfo().indices.sort((a,b)=>a-b)),indices);
   await click('#machineClear');await click('#machineAllHosts');await selectThree()
  }
  await open('Terrain');
  const choose=terrain.locator('.geo-list button[data-op=site][data-key=VA]');
  await invoke('Terrain',()=>choose.click(),{op:'site',key:'VA'});
  assert.match(await page.locator('#Terrain').innerText(),/Site actif[\s\S]*13 sur 13[\s\S]*VA · Véga Atelier · Démo Albéa/i);
  await switchMode('map');
  const zoom=map.locator('g[data-op=zoom][data-key=VA]');
  assert.equal(await zoom.count(),1);
  // Un vrai clic sur le groupe SVG contrôle les coordonnées et le routage
  // des événements de ses enfants, sans appel direct au contrôleur simulé.
  await invoke('Terrain',()=>zoom.click(),{op:'zoom',key:'VA'});
  await checkMap();
  assert.match(await map.textContent(),/2 km/);
  assert(await page.isVisible('#Terrain [data-op=wide]'));
  await shot('Zoom34');
  await tool('expand').click();await expanded(true);
  await invoke('Terrain',dragLeft,{op:'pan',key:'96,0'});
  await expanded(true);
  await tool('expand').click();await expanded(false);
  await change('wide');
  await page.setViewportSize({width:510,height:800});await layout('Terrain',510);
  await switchMode('list');
  await layout('Terrain',510);
  await page.evaluate(()=>window.staleLot=true);
  await change('lots','VA');
  assert(await terrain.isVisible(),'Un résultat périmé ne doit pas ouvrir Lots');
  assert.deepEqual(await page.evaluate(()=>wxPostes.batchInfo()),{revision:7,indices:[0,1,2]});
  await page.evaluate(()=>window.staleLot=false);
  await change('lots','VA');
  assert(await page.isVisible('#Lots'));
  assert.equal(await page.locator('#machineSelected').getAttribute('data-count'),'218');
  assert.equal(await page.locator('#machineMasked strong').textContent(),'0');
  assert.deepEqual(await page.evaluate(()=>wxPostes.batchInfo().indices.sort((a,b)=>a-b)),va);
  await click('#machinePicked');assert(await page.isVisible('#Postes'));
  await click('#machineAllHosts');assert.equal(await page.locator('#machineSelected').getAttribute('data-count'),'218');
  await page.setViewportSize(viewport);
  await click('#machineClear');await selectThree();
  await open('Terrain');await switchMode('map');
  const image=map.locator('.geo-plane image');
  const checkSelection=async()=>assert.deepEqual(await page.evaluate(()=>wxPostes.batchInfo()),{revision:7,indices:[0,1,2]});
  const chooseBackground=async kind=>{
   const before=await studioCalls();
   await tool(kind).click();
   await page.locator('#confirmDialog[open]').waitFor();
   assert.deepEqual(await studioCalls(),before,'Aucun fond distant avant accord')
  };
  assert.equal(await tool('local').getAttribute('aria-pressed'),'true');
  const offline=await studioCalls();
  await chooseBackground('plan');await click('#cancelConfirm');
  assert.deepEqual(await studioCalls(),offline);
  assert.equal(await image.count(),0);
  await chooseBackground('photo');
  const requestPhoto=()=>invoke('Terrain',()=>click('#approve'),{op:'background',background:'photo'});
  await requestPhoto();
  assert.equal(await tool('photo').getAttribute('aria-pressed'),'true');
  await image.waitFor({state:'visible'});
  assert.match(await image.getAttribute('href'),/^data:image\/jpeg;base64,/);
  await checkMap();await checkSelection();
  await page.setViewportSize({width:3440,height:1440});
  assert(await terrain.locator('.geo-list').isVisible(),'Liste et photo côte à côte sur écran large');
  await layout('Terrain',3440);
  await tool('expand').click();assert(!await terrain.locator('.geo-list').isVisible());
  await page.keyboard.press('Escape');await expanded(false);
  await page.setViewportSize(viewport);
  const online=await studioCalls();
  await tool('local').click();
  assert.deepEqual(await studioCalls(),online,'Le retour au fond local ne contacte pas le serveur');
  assert.equal(await image.count(),0);
  assert.equal(await tool('local').getAttribute('aria-pressed'),'true');
  await page.evaluate(()=>window.noBackground=true);
  await chooseBackground('photo');await requestPhoto();
  assert.equal(await image.count(),0);
  assert.equal(await tool('local').getAttribute('aria-pressed'),'true');
  assert.match(await terrain.locator('.geo-feedback').innerText(),/Fond IGN indisponible/);
  await checkMap();await checkSelection();
  await nav('Postes');await ready();
  await page.evaluate(()=>window.emptyMap=true);
  await open('Terrain');
  const empty=await studioCalls();
  await tool('map').click();
  assert.equal(await tool('map').getAttribute('aria-pressed'),'true');
  assert.equal(await map.count(),0);
  assert(await terrain.locator('.geo-empty [data-view=Lieux]').isVisible());
  await switchMode('list');
  assert.deepEqual(await studioCalls(),empty);
  await checkSelection();
  assert.deepEqual(failures,[]);
  console.log('Carte et lot par site validés. 26 lieux, couches, infobulles, agrandissement, zoom, déplacement, signaux, rejet de révision périmée, deux thèmes, écran ultralarge, fonds simulés et référentiel vide. Aucun accès réseau ni écriture de profil.');
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exit(1)});

