// Exécuter avec Node.js, Playwright et le binaire du harnais hors Windows.
const {chromium}=require('playwright'),assert=require('node:assert/strict'),
 path=require('node:path'),fs=require('node:fs'),cp=require('node:child_process');
let bin=process.env.WX_CONFIG_TEST_BIN||path.join(__dirname,'target/debug/waptext-config');
const samples=path.join(__dirname,'Exemples');
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME,headless:true});
 try {
  const page=await browser.newPage({viewport:{width:1380,height:940}});
  const errors=[];page.on('pageerror',e=>errors.push(e.message));
  const dialogs=[],nativeRequests=[];
  let preview, exported=0, verified=false, master, direct=0, cancel=false, incomplete=false, written=0, opened=0;
  const jsonPath='C:\\Exemples & essais\\Équipe\\WAPTEXT-Master.json',zipPath='C:\\Exemples & essais\\Atelier.zip';
  await page.exposeFunction('invokeRust',raw=>{
    const op=JSON.parse(raw).op,zip=op==='export',json=op==='master';
    if(op.startsWith('pick')){
      assert.equal(raw,JSON.stringify({op}));
      const [expected,reply]=dialogs.shift();
      assert.equal(op,expected);
      return reply
    }
    const request=JSON.parse(raw);
    if(request.files?.some(Number.isInteger)){
      nativeRequests.push([op,request.files]);
      request.files=request.files.map(id=>fs.readFileSync(path.join(samples,['cartographie.csv','parametres.txt','preferences.txt'][id-1]),'utf8'));
      raw=JSON.stringify(request)
    }
    if(op==='openFolder'){
      assert.equal(raw,'{"op":"openFolder"}');
      opened++;return {ok:true,opened:true}
    }
    if(op==='verify'){
      const lines=cp.execFileSync(bin,[],{input:preview+'\n'+raw+'\n'}).toString().trim().split('\n');
      const result=JSON.parse(lines.at(-1));verified=result.verified===true;return result
    }
    if(zip||json){
      assert.deepEqual(JSON.parse(raw),{op});
      assert.equal(verified,true);verified=false;
      if(cancel){cancel=false;return {ok:false,error:'Export annulé.'}}
      if(incomplete){incomplete=false;return {ok:true,exported:true}}
    }
    const out=cp.execFileSync(bin,zip?['--zip']:json?['--master']:[],{input:(zip||json?preview:raw)+'\n'});
    if(json){
      master=JSON.parse(out);
      assert.deepEqual(Object.keys(master).sort(),['format','sites','theme']);
      assert.equal(master.format,'WAPTEXT-Master-1');
      assert(!out.includes('CHAMP_EXCLU'));assert(!out.includes('OU=Campus'));
      direct++;written=out.length;return {ok:true,exported:true,path:jsonPath,bytes:written}
    }
    if(zip){
      assert.equal(out.subarray(0,2).toString(),'PK');
      assert(!out.includes('CHAMP_EXCLU'));assert(!out.includes('OU=Campus'));
      exported++;written=out.length;return {ok:true,exported:true,path:zipPath,bytes:written}
    }
    preview=raw;return JSON.parse(out.toString())
  });
  await page.addInitScript(()=>{
    window.chrome=window.chrome||{};
    let receive;
    window.chrome.webview={addEventListener:(_,f)=>receive=f,postMessage:async raw=>receive({data:await window.invokeRust(raw)})}
  });
  await page.goto(require('node:url').pathToFileURL(path.join(__dirname,'src/index.html')).href);
  // Sélection WebView simulée. La source décochée ne part jamais à l’analyse.
  dialogs.push(
    ['pickFiles',{ok:true,files:[{source:1,name:'lieux.csv',size:128},{source:2,name:'codes.txt',size:512}]}],
    ['pickFiles',{ok:true,files:[{source:3,name:'theme.txt',size:140}]}],
    ['pickFolder',{ok:true,files:[{source:4,name:'hors.txt',size:12,webkitRelativePath:'Exemples/hors.txt'}]}],
    ['pickFiles',{ok:true,cancelled:true}],
    ['pickChoices',{ok:true,choices:{theme:'dark',policy:'complete',links:{},codes:{}}}]
  );
  const pick=async selector=>{
    await page.click(selector);
    await page.waitForFunction(()=>!document.querySelector('main').inert)
  };
  await pick('#pickFiles');await pick('#pickFiles');await pick('#pickFolder');
  assert.equal(await page.locator('#fileList input:checked').count(),3);
  assert.match(await page.textContent('#fileList'),/Exemples\/hors.txt/);
  await pick('#preview');assert(await page.isEnabled('#master'));
  await pick('#pickFiles');assert(await page.isEnabled('#master'));
  cancel=true;await pick('#master');
  assert.deepEqual(nativeRequests,[['preview',[1,2,3]],['verify',[1,2,3]]]);
  await pick('#resume');assert.equal(await page.inputValue('#theme'),'dark');
  await pick('#discard');assert.equal(await page.locator('#fileList input').count(),0);
  await pick('#reset');assert.deepEqual(dialogs,[]);assert.deepEqual(errors,[]);
  const checkReceipt=async expected=>{
    assert.equal(await page.inputValue('#exportPath'),expected);
    assert.equal(await page.isVisible('#exportReceipt'),!!expected);
    assert.equal(await page.textContent('#exportSize'),expected?written.toLocaleString('fr-FR')+' octets':'');
    assert.equal(await page.isEditable('#exportPath'),false)
  };
  assert(await page.isDisabled('#master'));
  await page.setInputFiles('#files',fs.readdirSync(samples).map(n=>path.join(samples,n)));
  await page.click('#preview');
  await page.waitForSelector('#export:enabled',{timeout:5000});
  for(const id of ['#sources','#links','#rows','#warnings']){
   assert.doesNotMatch(await page.textContent(id),/\b(?:Pesto|Domenia|GLPI)\b/i,id)
  }
  for(const label of ['Sites et communes','Sites et unités d’organisation','Préférences d’affichage']){
   assert.ok((await page.textContent('#sources')).includes(label),label)
  }
  assert(await page.isChecked('#readUnits'));
  assert.match(await page.textContent('#directoryStatus'),/Annuaire indisponible/);
  await page.uncheck('#readUnits');assert(await page.isDisabled('#export'));
  await page.click('#preview');await page.waitForSelector('#export:enabled');
  assert(await page.isHidden('#directoryStatus'));
  assert.equal(JSON.parse(preview).filesOnly,true);
  await page.check('#readUnits');await page.click('#preview');await page.waitForSelector('#export:enabled');
  assert(await page.isVisible('#directoryStatus'));
  assert.equal(await page.textContent('#nPlace'),'2');assert.equal(await page.textContent('#nTheme'),'Sombre');
  assert.equal(await page.innerText('#codedPlaces'),'Codes des lieux · 1 sur 2');
  assert.equal(await page.innerText('#missingCodes'),'1 sans code');
  assert.equal(await page.locator('#rows input').first().inputValue(),'ZA');
  assert.equal(await page.textContent('#nPreprod'),'1');
  assert.match(await page.textContent('#rows'),/Préproduction · service 004/);
  if(process.env.WX_SCREENS)await page.screenshot({path:path.join(process.env.WX_SCREENS,'atelier.png')});
  await page.locator('#rows input').last().fill('ZA');
  assert(await page.isHidden('#coverage'));
  assert(await page.isDisabled('#export'));assert(await page.isDisabled('#master'));
  await page.click('#preview');await page.waitForSelector('#issues');
  assert(await page.isDisabled('#export'));assert(await page.isDisabled('#master'));
  await page.locator('#rows input').last().fill('BB');
  await page.click('#preview');await page.waitForSelector('#export:enabled');
  assert.equal(await page.innerText('#codedPlaces'),'Codes des lieux · 2 sur 2');
  assert(await page.isHidden('#missingCodes'));
  await page.click('#export');await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('enregistrée'));
  assert.equal(exported,1);
  await checkReceipt(zipPath);
  await page.click('#openFolder');
  await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('Explorateur'));
  assert.equal(opened,1);
  await checkReceipt(zipPath);
  cancel=true;
  await page.click('#master');await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('annulé'));
  await checkReceipt('');
  incomplete=true;
  await page.click('#master');await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('Impossible de confirmer'));
  await checkReceipt('');
  assert.equal(direct,0);
  const createMaster=async()=>{
    await page.click('#master');
    await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('WAPTEXT-Master.json créé'));
    assert.match(await page.textContent('#status'),/WAPTEXT\.exe/);
    await checkReceipt(jsonPath);
    assert(await page.isEnabled('#export'));assert(await page.isEnabled('#master'))
  };
  await createMaster();
  await page.click('#openFolder');
  await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('Explorateur'));
  assert.equal(opened,2);
  await checkReceipt(jsonPath);
  assert.equal(direct,1);assert.equal(master.theme,'dark');
  assert.equal(master.sites.places.length,2);
  assert.equal(master.sites.places[1].code,'BB');
  assert.equal(master.sites.places[0].preprodService,'004');
  assert.deepEqual(master.sites.places[0].services,['015']);
  assert.match(await page.textContent('#rows'),/Nom ou alias exact/);
  assert.match(await page.textContent('#sources'),/contacts et adresses ignorés/);
  await page.click('#undo');await page.waitForSelector('#issues');
  assert(await page.isDisabled('#export'));assert(await page.isDisabled('#master'));
  const loadChoices=async links=>{
   const decisions={format:'WAPTEXT-Choix-1',policy:'complete',theme:'light',links,codes:{'Atelier Ouest':'XY'}};
   await page.setInputFiles('#choiceFile',{name:'WAPTEXT-Choix.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(decisions))});
   await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('Choix repris'));
   assert(await page.isDisabled('#export'));assert(await page.isDisabled('#master'));
   await page.click('#preview')
  };
  await loadChoices({Campus:'Site disparu'});
  await page.waitForFunction(()=>document.querySelector('#warnings').textContent.includes('ne correspond plus'));
  assert(await page.isDisabled('#export'));assert(await page.isDisabled('#master'));
  await loadChoices({Campus:'Atelier / Est'});
  await page.waitForSelector('#export:enabled');
  assert.equal(await page.textContent('#nTheme'),'Clair');
  assert.match(await page.textContent('#rows'),/Lien manuel/);
  assert.equal(await page.locator('#rows input').last().inputValue(),'XY');
  await page.click('#selectNone');await page.click('#selectAll');await page.click('#preview');
  await page.waitForSelector('#export:enabled');
  assert.match(await page.textContent('#rows'),/Lien manuel/);
  assert.equal(await page.locator('#rows input').last().inputValue(),'XY');
  await page.evaluate(()=>{const read=File.prototype.arrayBuffer;File.prototype.arrayBuffer=async function(){
   if(this.name==='cartographie.csv')return new TextEncoder().encode((await this.text()).replace('46.5','45.5')).buffer;
   return read.call(this)
  }});
  await page.click('#export');await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('ont changé'));
  assert.equal(exported,1);assert(await page.isDisabled('#export'));
  await page.click('#preview');await page.waitForSelector('#master:enabled');
  await page.evaluate(()=>{const read=File.prototype.arrayBuffer;File.prototype.arrayBuffer=async function(){
   if(this.name==='cartographie.csv')return new TextEncoder().encode((await this.text()).replace('46.5','44.5')).buffer;
   return read.call(this)
  }});
  await page.click('#master');await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('ont changé'));
  assert.equal(direct,1);assert(await page.isDisabled('#export'));assert(await page.isDisabled('#master'));
  await page.click('#reset');await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('effacés'));
  await checkReceipt('');
  assert(await page.isDisabled('#export'));assert(await page.isDisabled('#master'));assert.deepEqual(errors,[]);
  const refs={schema:1,kind:'pesto.references',version:'demo',sites:[{pattern:'Antenne',code:'za'}],
   services:[{site:'ZA',code:'045',name:'CHAMP_EXCLU'}]};
  await page.setInputFiles('#files',{name:'codes.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(refs))});
  await page.click('#preview');await page.waitForSelector('#export:enabled');
  assert.match(await page.textContent('#sources'),/Codes de sites/);
  assert(await page.isHidden('#coverage'));
  assert.match(await page.textContent('#sources'),/libellés de services ignorés/);
  assert.equal(await page.locator('#rows input').first().inputValue(),'ZA');
  assert.doesNotMatch(await page.innerText('body'),/CHAMP_EXCLU|pesto\.references/i);
  await page.click('#export');await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('enregistrée'));
  assert.equal(exported,2);assert.deepEqual(errors,[]);
  await createMaster();assert.equal(direct,2);assert.equal(master.sites.places[0].code,'ZA');
  assert.deepEqual(master.sites.places[0].services,['045']);
  await page.click('#reset');await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('effacés'));
  const unit='OU=Campus,OU=Parent,DC=example,DC=invalid';
  const config={V2DirectorySites:[{Name:'Campus',Code:'ZA',OU:unit}],
    OUBase:[{Nom:'PREPROD',OU:unit}],CONF:[{PreprodSite:'004',Password:'CHAMP_EXCLU'}],
    NameCatalogue:[{Site:'ZA',Service:'015',Name:'CHAMP_EXCLU'}]};
  await page.setInputFiles('#files',[
   {name:'sites.csv',mimeType:'text/csv',buffer:fs.readFileSync(path.join(samples,'cartographie.csv'))},
   {name:'regles.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(config))}
  ]);
  await page.click('#preview');await page.waitForSelector('#master:enabled');
  assert.equal(await page.textContent('#nPlace'),'2');
  assert.equal(await page.textContent('#nPreprod'),'1');
  await page.check('#onlyPreprod');
  assert.equal(await page.locator('#rows tr').count(),1);
  assert.match(await page.textContent('#rows'),/Préproduction · service 004/);
  assert.match(await page.textContent('#rows'),/015/);
  assert.doesNotMatch(await page.innerText('body'),/CHAMP_EXCLU|OU=|DC=|Parent/);
  await page.fill('#search','015');assert.equal(await page.locator('#rows tr').count(),1);
  await page.fill('#search','999');assert.equal(await page.locator('#rows tr').count(),0);
  await page.fill('#search','');
  await createMaster();
  assert.equal(direct,3);assert.equal(master.sites.places.length,2);
  const target=master.sites.places.find(p=>p.preprod);
  assert.equal(target.siteType,'preprod');assert.equal(target.preprodService,'004');
  assert.equal(target.code,'ZA');assert.deepEqual(target.services,['015']);
  assert.ok(Number.isFinite(target.lat)&&Number.isFinite(target.lon));
  await page.click('#export');await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('enregistrée'));
  assert.equal(exported,3);assert.deepEqual(errors,[]);
  await page.click('#reset');await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('effacés'));
  const siteFile=(name,places)=>({name,mimeType:'application/json',buffer:Buffer.from(JSON.stringify({format:'WAPTEXT-Sites-1',places}))});
  // Le raccourci cible les lieux importés. La case seule garde sa portée générale.
  await page.setInputFiles('#files',[
   {name:'lieux.csv',mimeType:'text/csv',buffer:Buffer.from('Site;Alias\nLilas;Campus\nPrairie;Parc')},
   siteFile('autre.json',[{label:'Annexe',code:'',town:'',aliases:[]}])
  ]);
  await page.click('#preview');await page.waitForSelector('#master:enabled');
  await page.getByLabel('Code de Lilas',{exact:true}).fill('-');
  await page.click('#preview');await page.waitForSelector('#master:enabled');
  assert.equal(await page.innerText('#codedPlaces'),'Codes des lieux · 0 sur 2');
  await page.fill('#search','Annexe');await page.check('#onlyPreprod');await page.check('#onlyLinked');
  await page.getByRole('button',{name:'2 sans code',exact:true}).click();
  assert(await page.isChecked('#noCode'));
  assert.equal(await page.inputValue('#search'),'');
  assert(!await page.isChecked('#onlyPreprod'));assert(!await page.isChecked('#onlyLinked'));
  assert.deepEqual(await page.locator('#rows b').allTextContents(),['Lilas','Prairie']);
  assert.equal(await page.innerText('#count'),'2 / 2 lieux');
  await page.uncheck('#noCode');await page.check('#noCode');
  assert.equal(await page.locator('#rows tr').count(),3);
  await page.click('#reset');await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('effacés'));
  assert(await page.isHidden('#coverage'));
  await page.setInputFiles('#files',[
   siteFile('base.json',[{label:'Alpha',code:'AA',town:'Ville',aliases:[],linkedCodes:['BB']},{label:'Beta',code:'BB',town:'',aliases:[]}]),
   siteFile('complement.json',[{label:'Alpha',code:'AA',town:'',aliases:[],linkedCodes:['BB','CC']}])
  ]);
  await page.click('#preview');await page.waitForSelector('#master:enabled');
  assert.equal(await page.textContent('#nLinked'),'2');
  assert.equal(await page.locator('#rows tr').count(),2);
  assert.match(await page.textContent('#sources'),/Codes rattachés · 2/);
  await page.check('#onlyLinked');
  assert.equal(await page.locator('#rows tr').count(),1);
  assert.match(await page.textContent('#rows'),/Codes rattachés · BB · CC/);
  await page.fill('#search','cc');assert.equal(await page.locator('#rows tr').count(),1);
  await page.fill('#search','zz');assert.equal(await page.locator('#rows tr').count(),0);
  await page.fill('#search','');
  await createMaster();
  assert.deepEqual(master.sites.places[0].linkedCodes,['BB','CC']);
  assert.equal(master.sites.places[1].code,'BB');
  await page.locator('#rows input').first().fill('CC');
  await page.click('#preview');await page.waitForSelector('#issues');
  assert.match(await page.textContent('#warnings'),/CC est déjà rattaché/);
  assert(await page.isDisabled('#export'));assert(await page.isDisabled('#master'));
  await page.click('#undoCodes');await page.waitForSelector('#master:enabled');
  await page.uncheck('#onlyLinked');
  await page.getByLabel('Code de Beta',{exact:true}).fill('ZZ');
  await page.click('#preview');await page.waitForSelector('#issues');
  assert.match(await page.textContent('#warnings'),/BB est déjà rattaché/);
  assert(await page.isDisabled('#export'));assert(await page.isDisabled('#master'));
  await page.click('#undoCodes');await page.waitForSelector('#master:enabled');
  await page.setInputFiles('#files',siteFile('conflit.json',[{label:'Gamma',code:'CC',town:'',aliases:[],linkedCodes:['BB']}]));
  await page.click('#preview');await page.waitForSelector('#issues');
  assert(await page.isDisabled('#export'));assert(await page.isDisabled('#master'));
  assert.equal(direct,4);assert.deepEqual(errors,[]);
  await page.click('#reset');await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('effacés'));
  const staging={label:'Préproduction',code:'BB',preprod:true,preprodService:'001'};
  await page.setInputFiles('#files',siteFile('essai.json',[staging,{label:'Alpha',code:'AA'}]));
  await page.click('#preview');await page.waitForSelector('#master:enabled');
  assert(await page.isVisible('#preprodTarget'));
  assert.equal(await page.inputValue('#preprodTarget'),'');
  assert.equal(await page.textContent('#nLinked'),'0');
  await page.fill('#preprodTarget','BB');
  assert(await page.isDisabled('#master'));assert(await page.isDisabled('#export'));
  await page.click('#preview');await page.waitForSelector('#issues');
  assert(await page.isDisabled('#master'));assert(await page.isDisabled('#export'));
  await page.fill('#preprodTarget','aa');
  await page.click('#preview');await page.waitForSelector('#master:enabled');
  assert.equal(await page.inputValue('#preprodTarget'),'AA');
  assert.equal(await page.textContent('#nLinked'),'1');
  assert.match(await page.textContent('#rows'),/Codes rattachés · BB/);
  await createMaster();
  assert.deepEqual(master.sites.places.find(p=>p.code==='AA').linkedCodes,['BB']);
  await page.fill('#preprodTarget','CC');assert(await page.isDisabled('#master'));
  await page.click('#preview');await page.waitForSelector('#master:enabled');
  assert.equal(await page.textContent('#nPlace'),'3');
  assert.equal(await page.locator('#rows input[readonly]').inputValue(),'CC');
  await createMaster();
  assert.deepEqual(master.sites.places.find(p=>p.code==='CC').linkedCodes,['BB']);
  assert.equal(master.sites.places.find(p=>p.code==='AA').linkedCodes,undefined);
  await page.click('#export');await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('enregistrée'));
  await page.click('#clearPreprod');await page.waitForSelector('#master:enabled');
  assert.equal(await page.textContent('#nPlace'),'2');assert.equal(await page.textContent('#nLinked'),'0');
  await page.fill('#preprodTarget','ZZ');
  assert((await page.locator('#destinations option').count())>0);
  await page.click('#reset');await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('effacés'));
  assert.equal(await page.inputValue('#preprodTarget'),'');
  assert.equal(await page.locator('#destinations option').count(),0);
  assert.equal(await page.textContent('#preprodInfo'),'');
  await page.setInputFiles('#files',siteFile('connu.json',[staging,{label:'Alpha',code:'AA',linkedCodes:['BB']}]));
  await page.click('#preview');await page.waitForSelector('#master:enabled');
  assert(!await page.isVisible('#preprodTarget'));assert.equal(await page.textContent('#nLinked'),'1');
  await page.getByLabel('Code de Préproduction',{exact:true}).fill('XY');
  await page.click('#preview');await page.waitForSelector('#issues');
  assert.match(await page.textContent('#warnings'),/BB est déjà rattaché/);
  assert(await page.isDisabled('#export'));assert(await page.isDisabled('#master'));
  assert.deepEqual(errors,[]);
  // Lancer le harnais dans un vrai sous-dossier Config adjacent au maître.
  const portable=fs.mkdtempSync(path.join(require('node:os').tmpdir(),'wx-atelier-'));
  try{
   const folder=path.join(portable,'Config'),local=path.join(folder,'waptext-config');
   fs.mkdirSync(folder);fs.copyFileSync(bin,local);bin=local;
   fs.writeFileSync(path.join(portable,'WAPTEXT.portable'),'WAPTEXT-Portable-1\n');
   const file=path.join(portable,'WAPTEXT-Master.json');
   // Deux exports d’origine, sans maître ni saisie dans le dossier portable.
   const csv='Type;Id;VilleId;Nom;Alias;Latitude;Longitude\nVille;;;Village;;;\nSite;;Village;Lilas;Campus|Siège;46.5;2.5';
   const codes={CONF:[{PreprodSite:'004'}],TAGS:[{Site:'004_PREPROD',Tag:'BB'}]};
   await page.click('#reset');await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('effacés'));
   await page.setInputFiles('#files',[
    {name:'codes.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(codes))},
    {name:'lieux.csv',mimeType:'text/csv',buffer:Buffer.from(csv)}
   ]);
   await page.click('#preview');await page.waitForSelector('#master:enabled');
   assert.equal(await page.inputValue('#preprodTarget'),'LI');
   assert.match(await page.textContent('#preprodInfo'),/au siège · BB → LI/);
   assert(await page.isHidden('#issues'));assert(await page.isHidden('#associate'));
   await page.click('#pairing summary');assert(await page.isVisible('#associate'));
   await page.click('#pairing summary');
   await createMaster();
   assert.deepEqual(master.sites.places.find(p=>p.code==='LI').linkedCodes,['BB']);
   assert.equal(master.sites.places.length,2);
   assert(!fs.existsSync(file));
   const active={format:'WAPTEXT-Master-3',sites:{format:'WAPTEXT-Sites-1',places:[
    {label:'Campus',town:'',aliases:[],code:'AA',linkedCodes:['BB','XX']},
    {label:'CHAMP_EXCLU',town:'',aliases:[],code:'XX'}
   ]}};
   fs.writeFileSync(file,JSON.stringify(active));
   await page.click('#reset');await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('effacés'));
   await page.setInputFiles('#files',path.join(samples,'cartographie.csv'));
   const raw={CONF:[{PreprodSite:'008'}],TAGS:[{Site:'PREPROD',Tag:'BB'}]};
   await page.setInputFiles('#files',{name:'codes.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(raw))});
   await page.click('#preview');await page.waitForSelector('#master:enabled');
   assert.equal(await page.inputValue('#preprodTarget'),'AA');
   assert.match(await page.textContent('#preprodInfo'),/dossier portable · BB → AA/);
   assert.equal(await page.textContent('#nLinked'),'1');
   await createMaster();
   assert.deepEqual(master.sites.places.find(p=>p.code==='AA').linkedCodes,['BB']);
   await page.click('#export');await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('enregistrée'));
   assert.deepEqual(JSON.parse(fs.readFileSync(file,'utf8')),active);
   await page.fill('#preprodTarget','CC');await page.click('#preview');await page.waitForSelector('#master:enabled');
   await createMaster();
   assert.deepEqual(master.sites.places.find(p=>p.code==='CC').linkedCodes,['BB']);
   await page.click('#clearPreprod');await page.waitForSelector('#master:enabled');
   assert.equal(await page.inputValue('#preprodTarget'),'AA');
   assert.deepEqual(errors,[]);
  }finally{fs.rmSync(portable,{recursive:true})}
  console.log('Atelier OK • association, codes rattachés, conflits, renommage, destination de préproduction, export JSON et ZIP, annulation et effacement.')
 } finally {await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1})
