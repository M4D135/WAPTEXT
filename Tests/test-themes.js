'use strict';
// Le test ouvre le HTML embarqué, sans serveur WAPT ni accès réseau.
const {chromium}=require('playwright');
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');

function mock(){
 const listeners=[];
 window.chrome=window.chrome||{};
 window.themeSaves=[];window.events=[];
 window.addEventListener('wxTheme',e=>events.push(e.detail));
 window.chrome.webview={
  addEventListener(type,fn){if(type==='message')listeners.push(fn)},
  postMessage({action,style}){
   if(action==='SaveStyle'&&style?.theme){
    themeSaves.push(style);
    setTimeout(()=>listeners.forEach(fn=>fn({data:{action,ok:true,data:{style}}})),10)
   }
   if(action==='Init')setTimeout(()=>listeners.forEach(fn=>fn({data:{action,ok:true,data:{
    page:'Parc',engine:'Rust test',accounts:[],active:'',target:'',style:{theme:'dark'}
   }}})),20);
  }
 }
}
(async()=>{
 const html=fs.readFileSync(path.join(__dirname,'../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html'),'utf8');
 assert.ok(html.includes('wxThemeMenu'),'Inclure le module de thème dans le HTML avant les essais.');
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,headless:true});
 try {
  const page=await browser.newPage({viewport:{width:1380,height:890},locale:'fr-FR',colorScheme:'light'});
  page.setDefaultTimeout(7500);
  const errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  page.on('request',req=>{if(!req.url().startsWith('data:'))errors.push(req.url())});
  await page.setContent(html.replace('<script>',()=>'<script>('+mock.toString()+')()</script><script>'));
  await page.waitForFunction(()=>window.wxBusy&&!window.wxBusy());
  const trigger=page.getByRole('button',{name:'Thème de l’interface',exact:true});
  const menu=page.getByRole('menu',{name:'Apparence'});
  const selected=()=>page.locator('#wxThemeMenu [aria-checked=true]').getAttribute('data-theme-choice');
  const current=()=>page.locator('html').getAttribute('data-theme');
  const choose=async mode=>{await trigger.click();await menu.locator('[data-theme-choice='+mode+']').click()};
  const settled=()=>page.waitForFunction(()=>!document.documentElement.classList.contains('wx-switching'));
  const focus=()=>page.evaluate(()=>document.activeElement.dataset.themeChoice||document.activeElement.id);
  const saved=()=>page.evaluate(()=>window.themeSaves);
  assert.deepEqual(await page.evaluate(()=>events.slice(0,2)),[{theme:'system',resolved:'light'},{theme:'dark',resolved:'dark'}]);
  assert.equal(await current(),'dark');
  assert.equal(await selected(),'dark');
  assert.deepEqual(await saved(),[]);
  await page.evaluate(()=>{
   const hosts=Array.from({length:2000},(_,i)=>({name:'POSTE-'+i,fqdn:'poste-'+i+'.test',uuid:'UUID-'+i,version:i%3?'2.6.1':'2.6.0',
    site:'Site '+(i%8),contact:'28/12/2026 10:39:46',status:i%6?'OK':'ERROR',reachable:!!(i%3)}));
   window.dispatchEvent(new CustomEvent('wxData',{detail:{stamp:'2026-12-28T15:40:00',server:'serveur',hosts}}));
  });
  const metric=page.locator('#dashboard [data-scope=all] strong');
  assert.equal((await metric.innerText()).replace(/\D/g,''),'2000');
  await trigger.focus();await page.keyboard.press('Enter');
  assert.equal(await focus(),'dark');
  assert.equal(await menu.getByRole('menuitemradio').count(),3);
  assert.equal(await menu.getByRole('menuitemradio',{checked:true}).count(),1);
  await page.keyboard.press('End');assert.equal(await focus(),'system');
  await page.keyboard.press('ArrowDown');assert.equal(await focus(),'light');
  await page.keyboard.press('ArrowUp');assert.equal(await focus(),'system');
  await page.keyboard.press('Escape');
  assert.equal(await focus(),'wxTheme');
  assert.equal(await trigger.getAttribute('aria-expanded'),'false');
  await page.keyboard.press('ArrowDown');assert.equal(await focus(),'light');
  await page.keyboard.press('Space');await settled();
  assert.equal(await current(),'light');assert.equal(await focus(),'wxTheme');
  await page.emulateMedia({colorScheme:'dark'});
  await page.waitForFunction(()=>document.querySelector('#wxThemeMenu small').textContent.includes('Sombre'));
  assert.equal(await current(),'light');
  await choose('system');await settled();
  assert.equal(await current(),'dark');
  await page.emulateMedia({colorScheme:'light'});await page.waitForFunction(()=>document.documentElement.dataset.theme==='light');
  assert.equal(await selected(),'system');
  await page.emulateMedia({reducedMotion:'reduce'});await settled();
  await choose('dark');
  assert.equal(await current(),'dark');
  assert.equal(await page.locator('html').evaluate(n=>n.classList.contains('wx-switching')),false);
  assert.equal(await page.locator('#wxThemeMenu').evaluate(n=>getComputedStyle(n).animationName),'none');
  await choose('dark');
  assert.deepEqual(await saved(),[{theme:'light'},{theme:'system'},{theme:'dark'}]);
  await page.evaluate(()=>window.dispatchEvent(new CustomEvent('wxPrefs',{detail:{theme:'pas-un-theme'}})));
  assert.equal(await current(),'dark');
  assert.equal((await metric.innerText()).replace(/\D/g,''),'2000');
  // Vérifie notamment l'en-tête et les cellules opaques des tableaux à défilement.
  const readable=async selector=>{
   const n=page.locator(selector).first();
   await n.waitFor({state:'visible'});
   const info=await n.evaluate(el=>{
    const rgb=s=>s.match(/[0-9.]+/g).slice(0,3).map(Number);
    const lum=s=>rgb(s).map(x=>x/255).map(x=>x<=.04045?x/12.92:Math.pow((x+.055)/1.055,2.4)).reduce((sum,x,i)=>sum+x*[.2126,.7152,.0722][i],0);
    const c=getComputedStyle(el),bg=lum(c.backgroundColor),fg=lum(c.color);
    return {bg,contrast:(fg+.05)/(bg+.05)}
   });
   assert.ok(info.bg<.18&&info.contrast>4.5,selector+' · '+JSON.stringify(info))
  };
  await readable('#dashboard .pa-grid .card');await readable('#dashboard .db-explorer');
  await readable('#dash-query');await readable('header');
  await page.click('nav [data-go=Postes]');
  await readable('#machines table th');await readable('#machines table td');
  await page.click('#finder');await readable('#quickRows button');
  await page.keyboard.press('Escape');
  await page.click('nav [data-go=Parc]');
  // Le disque d’un anneau suit la diapositive. Un nombre éclairci sur fond blanc ne se lit pas en projection.
  await page.evaluate(()=>wxPresentation.open({title:'Essai',widgets:[{id:'a',title:'États',section:'Parc',
   type:'ring',value:8,caption:'8 postes',color:'#245bda',rows:[{label:'OK',value:8}]}]}));
  const contrast=await page.locator('#wxPresentation .sv-center .sv-number').evaluate(n=>{
   const ink=document.createElement('canvas').getContext('2d');
   const lum=color=>{
    ink.fillStyle=color;ink.fillRect(0,0,1,1);
    return [...ink.getImageData(0,0,1,1).data].slice(0,3).map(x=>x/255).map(x=>x<=.04045?x/12.92:Math.pow((x+.055)/1.055,2.4)).reduce((sum,x,i)=>sum+x*[.2126,.7152,.0722][i],0)
   };
   const a=lum(getComputedStyle(n).color),b=lum(getComputedStyle(n.closest('.sv-center')).backgroundColor);
   return (Math.max(a,b)+.05)/(Math.min(a,b)+.05)
  });
  assert.ok(contrast>4.5,'Nombre au centre d’un anneau · contraste '+contrast.toFixed(2));
  await page.evaluate(()=>wxPresentation.close());
  // Sous 700 pixels, le bouton est derrière « Autres commandes ».
  const deplier=async()=>{if(page.viewportSize().width<=700)await page.locator('#headMore').click();await trigger.click()};
  for(const width of [1440,1121,1011,900,715,540,390,320]){
   await page.setViewportSize({width,height:800});
   await deplier();
   const rect=await menu.boundingBox();
   assert.ok(rect&&rect.x>=0&&rect.y>=0&&rect.x+rect.width<=width&&rect.y+rect.height<800,'Menu hors de la fenêtre à '+width+' px');
   assert.equal(await page.locator('header').evaluate(n=>n.scrollWidth>n.clientWidth+1),false);
   await page.locator('#target').click();assert.ok(await menu.isHidden());
  }
  await deplier();
  await page.evaluate(()=>window.wxLock(true));
  await page.waitForFunction(()=>document.getElementById('wxThemeMenu').hidden);
  await page.evaluate(()=>window.wxLock(false));
  assert.equal(await trigger.getAttribute('aria-expanded'),'false');
  assert.deepEqual(errors,[]);
  console.log('Thèmes · 3 modes, préférence initiale, clavier, accessibilité, 2 000 postes et 8 largeurs vérifiés.');
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
