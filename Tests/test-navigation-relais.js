'use strict';
// Adaptateur de la WebView liée. Le pilote Rust décide des droits et du relevé.
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const {start}=require('./natif-lectures.js');
(async()=>{
 const b=await chromium.launch({executablePath:process.env.CHROME});
 try {
  for(const disabled of [[],['relations'],['Depot'],['workspace']]){
   const t=await start(b,{count:10,page:'Postes',style:{disabled}});
   try{
    const p=t.page;
    await p.waitForFunction(()=>window.wxSource?.current()?.revision);
    const act=(id,index=null,bad=false)=>p.evaluate(({id,index,bad})=>{
     document.activeElement?.blur();
     return window.wxBureauLie(id,bad?'autre':String(wxSource.current().revision),Date.now()+4000,index)
    },{id,index,bad});
    const selected=()=>p.evaluate(()=>wxPostes.screen.checked().map(row=>row.uuid));
    const avant=await selected();
    assert.equal(await act(null),!disabled.includes('workspace'));
    for(const id of ['Compte','Laps','Toolbox','SectionInconnue','__proto__'])assert.equal(await act(id),false);
    assert.equal(await act('Depot',null,true),false);
    assert.equal(await act('Accueil',6000),false);
    assert.equal(await act('Accueil',-1),false);
    assert.equal(await act('Depot',0),false);
    assert.equal(await t.on(),'Postes');
    if(!disabled.length){
     const cible=await p.inputValue('#target');
     await p.evaluate(()=>{const h=wxSource.current().hosts;window.ancienNom=h[1].fqdn;h[1].fqdn=h[6].fqdn});
     assert.equal(await act('Accueil',6),false);
     assert.equal(await p.inputValue('#target'),cible);
     await p.evaluate(()=>{wxSource.current().hosts[1].fqdn=window.ancienNom});
     await p.focus('#machineQuery');
     assert.equal(await p.evaluate(()=>wxBureauLie('Depot',String(wxSource.current().revision),Date.now()+4000,null)),false);
     assert.equal(await p.evaluate(()=>wxBureauLie('Depot',String(wxSource.current().revision),Date.now()-1,null)),false);
     await t.click('#deskArrange');
     assert.equal(await act('Depot'),false);
     await p.keyboard.press('Escape');
    }
    const depot=!disabled.some(id=>['workspace','Depot'].includes(id));
    assert.equal(await act('Depot'),depot);
    assert.equal(await t.on(),depot?'Depot':'Postes');
    const fiche=!disabled.some(id=>['workspace','relations'].includes(id));
    assert.equal(await act('Accueil',6),fiche);
    if(fiche){
     assert.equal(await t.on(),'Accueil');
     assert.equal(await p.evaluate(()=>wxSource.findHost()[0]?.name),'PC-LAB-0007');
     assert(await p.locator('#Accueil').isVisible());
    }
    assert.deepEqual(await selected(),avant);
    console.log('Navigation et fiche ·',disabled[0]||'autorisées','OK')
   }finally{await t.end()}
  }
 }finally{await b.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
