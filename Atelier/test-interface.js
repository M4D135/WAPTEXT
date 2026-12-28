// Exécuter avec Node.js, Playwright et le binaire du harnais hors Windows.
const {chromium}=require('playwright'),assert=require('node:assert/strict'),
 path=require('node:path'),fs=require('node:fs'),cp=require('node:child_process');
const bin=process.env.WX_CONFIG_TEST_BIN||path.join(__dirname,'target/debug/waptext-config');
const samples=path.join(__dirname,'Exemples');
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME,headless:true});
 try {
  const page=await browser.newPage({viewport:{width:1380,height:940}});
  const errors=[];page.on('pageerror',e=>errors.push(e.message));
  let preview, exported=0;
  await page.exposeFunction('invokeRust',raw=>{
    let zip=JSON.parse(raw).op==='export';
    const out=cp.execFileSync(bin,zip?['--zip']:[],{input:(zip?preview:raw)+'\n'});
    if(zip){
      assert.equal(out.subarray(0,2).toString(),'PK');
      assert(!out.includes('CHAMP_EXCLU'));assert(!out.includes('OU=Campus'));
      exported++;return {ok:true,exported:true}
    }
    preview=raw;return JSON.parse(out.toString())
  });
  await page.addInitScript(()=>{
    window.chrome=window.chrome||{};
    let receive;
    window.chrome.webview={addEventListener:(_,f)=>receive=f,postMessage:async raw=>receive({data:await window.invokeRust(raw)})}
  });
  await page.goto(require('node:url').pathToFileURL(path.join(__dirname,'src/index.html')).href);
  await page.setInputFiles('#files',fs.readdirSync(samples).map(n=>path.join(samples,n)));
  await page.click('#preview');
  await page.waitForSelector('#export:enabled',{timeout:5000});
  assert.equal(await page.textContent('#nPlace'),'2');assert.equal(await page.textContent('#nTheme'),'Sombre');
  assert.equal(await page.locator('#rows input').first().inputValue(),'ZA');
  if(process.env.WX_SCREENS)await page.screenshot({path:path.join(process.env.WX_SCREENS,'atelier.png')});
  await page.locator('#rows input').last().fill('ZA');
  assert(await page.isDisabled('#export'));
  await page.click('#preview');await page.waitForSelector('#issues');
  assert(await page.isDisabled('#export'));
  await page.locator('#rows input').last().fill('BB');
  await page.click('#preview');await page.waitForSelector('#export:enabled');
  await page.click('#export');await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('enregistrée'));
  assert.equal(exported,1);
  await page.click('#reset');await page.waitForFunction(()=>document.querySelector('#status').textContent.includes('effacés'));
  assert(await page.isDisabled('#export'));assert.deepEqual(errors,[]);
  console.log('Atelier OK • trois formats, association, conflit, correction, export et effacement.')
 } finally {await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1})
