'use strict';
// Clichés du HTML assemblé de WAPTEXT. Toutes les réponses du moteur sont fictives.
// Les profils éphémères n'ont aucun service réseau. Les pages sont servies par
// la route locale de Tests/natif-lectures.js, qui refuse chaque autre URL.
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
const crypto = require('node:crypto');
// Exécution depuis une copie de travail : CHROME=/chemin/de/chrome WX_SCREENS=sortie node Tests/captures-ci.cjs
// L'assemblage est identique à Rust/src/bin/assembler.rs et ne nécessite pas de serveur.
const dossier = path.resolve(__dirname, '..');
const fichier = path.join(dossier, 'DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html');
const {start} = require('./natif-lectures.js');
const go = require('./navigation.js');
const lire = nom => fs.readFileSync(path.join(dossier,nom),'utf8').replace(/^\uFEFF+/,'').replace(/\r\n/g,'\n');
const version = lire('Rust/Cargo.toml').match(/^version\s*=\s*"(3\.5\.3[1-4])"/m)?.[1];
assert(version,'Version attendue de 3.5.31 à 3.5.34');
const numero = Number(version.split('.')[2]);
function assembler(){
  const contenu = lire('Rust/src/bin/assembler.rs').match(/const MODULES:[^=]+=\s*&\[([\s\S]*?)\];/)[1];
  const modules = Array.from(contenu.matchAll(/"([a-z0-9_-]+)"/g), m=>m[1]);
  assert(modules.length && modules.length===new Set(modules).size);
  const scripts = modules.map(m=>{
    const code = lire('Rust/interface/'+m+'.js');
    assert(code && !/<\/script>/i.test(code),m);
    return code;
  });
  const modele = lire('Rust/interface/index.html');
  assert.equal(modele.split('</body>').length,2);
  const html = modele.replace('/* NAVIGATION */',()=>lire('Rust/interface/nav.css'))
    .replace('</body>',()=>'<script>\n'+scripts.join('\n')+'\n</script>\n</body>');
  if (fs.existsSync(fichier)) assert(fs.readFileSync(fichier,'utf8')===html,'Page déjà présente et différente des sources');
  else {
    fs.mkdirSync(path.dirname(fichier),{recursive:true});
    fs.writeFileSync(fichier,html,{flag:'wx'});
  }
  console.log(version, modules.length, 'modules', Buffer.byteLength(html), 'octets');
}
const viewport = {width: 1536, height: 960};
const pad = (i, n) => String(i).padStart(n, '0');
const iso = (h=0) => new Date(Date.now()-h*3600000).toISOString().slice(0,19)+'Z';

// Même répartition que Rust/src/terminal.rs::demo et controller/demonstration.rs.
function parcFictif() {
  const hosts = Array.from({length:2844}, (_,j) => {
    const i = j+1, site = ['VA','AM','CE','NO'][j%4], serviceCode = pad(100+i%17,3);
    const name = 'P990001'+site+serviceCode+pad(j%999+1,3);
    return {
      name, fqdn:name+'.example.invalid', uuid:'00000000-0000-4000-8000-'+pad(i,12),
      site, businessSite:site, serviceCode, siteOrigin:'Démonstration', siteIssue:'',
      ouSite:site, ou:'OU='+site+',OU=SITES,DC=example,DC=invalid', reachable:i%3!==0,
      status:i%17===0?'ERROR':i%7===0?'TO-UPGRADE':'OK', audit:i%19===0?'ERROR':'OK',
      version:i%8===0?'2.6.0':'2.6.1', model:i%3===0?'Station démo':'Portable démo',
      os:'Windows 11 Pro', contact:'2026-01-15T10:00:00', inventory:'2026-01-15T09:30:00',
      user:'demo-'+pad(i,4), ip:'192.0.2.'+(i%254+1), extension:String(5000+i)
    };
  });
  return {server:'https://formation.example.invalid',user:'formation',revision:1,hosts,
    eligibility:hosts.map(h=>h.reachable?'ready':'offline')};
}

async function capturer(browser, sortie) {
  const source = () => crypto.createHash('sha256').update(fs.readFileSync(fichier)).digest('hex');
  const debut = source();
  const contexte = {
    async newContext(options) {
      const ctx = await browser.newContext({...options,reducedMotion:'reduce',offline:true,serviceWorkers:'block',acceptDownloads:false});
      if (ctx.routeWebSocket) await ctx.routeWebSocket('**/*',ws=>ws.close());
      return ctx;
    }
  };
  const vues = [];
  const ouvrir = async opts => {
    const t = await start(contexte, {viewport,...opts});
    t.page.setDefaultTimeout(12000);
    return t;
  };
  async function photo(t, nom, titre) {
    await t.page.mouse.move(1,1);
    await t.page.evaluate(async () => {
      await document.fonts.ready;
      await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>resolve())));
    });
    assert.deepEqual(t.faults,[]);
    assert.equal(source(),debut,'La page assemblée a changé en cours de capture');
    const png = nom+'.png';
    await t.page.screenshot({path:path.join(sortie,png),animations:'disabled',caret:'hide'});
    vues.push({png,titre});
    console.log(png);
  }

  // Lot 9. On s'arrête à la relecture des changements, sans les valider.
  const exercice = {parc:parcFictif(),vagues:true,telephone:true,miseAJour:true};
  let t;
  const erreurs = [];
  const sequence = async (ordre, test) => {
    try { await test(); }
    catch (e) {
      erreurs.push(ordre);
      console.error("Scénario",ordre,e.message);
      for (const ctx of browser.contexts()) {
        for(const page of ctx.pages()) {
          await page.screenshot({path:path.join(sortie,'diagnostic-'+ordre+'.png'),timeout:4500}).catch(()=>{});
        }
        await ctx.close().catch(()=>{});
      }
    }
  };
  if(numero>=33) await sequence(1, async()=>{
    t = await ouvrir({connect:false,page:'Postes',init:{api:false,style:{readOnly:false},exercice}});
    await t.page.locator('#wxDemoBanner').waitFor();
    assert.match(await t.text('#wxDemoBanner'),/Données fictives, rien ne part/);
    assert.equal(await t.page.evaluate(()=>wxPostes.visible().length),2844);
    await t.page.locator('#machineTable tbody input[type=checkbox]').first().check();
    await t.page.locator('#machineTable tbody input[type=checkbox]').nth(1).check();
    await photo(t,'01-postes','Démonstration sur 2 844 postes fictifs, avec deux postes cochés');
    await t.click('#openLots');
    await t.click('#waveBuild');
    await t.waiting('Waves');
    const indices = (await t.calls('Waves'))[0].indices;
    assert.equal(indices.length,2);
    const retenus = indices.filter(i=>exercice.parc.hosts[i].reachable);
    const offline = indices.filter(i=>!exercice.parc.hosts[i].reachable);
    assert(retenus.length>0);
    await t.answer('Waves',{revision:1,excluded:[],offline,waves:[{title:'Pilote',indices:retenus,
      online:retenus.length,sites:new Set(retenus.map(i=>exercice.parc.hosts[i].site)).size}],total:indices.length});
    await t.page.locator('#waveNumber').waitFor();
    assert.match(await t.text('#waveNumber'),/Pilote/);
    await t.click('#wavePlan details summary');
    await t.page.locator('#machineWaves').evaluate(n=>n.scrollIntoView({block:'center'}));
    await photo(t,'02-lot','Préparation d’une vague pilote sur une sélection fictive');
    await go(t.page,'Annuaire');
    await t.page.getByRole('button',{name:'Modifier le téléphone de demo-0001'}).click();
    await t.page.fill('#wxDemoPhone','4242');
    await photo(t,'03-annuaire','Modification en cours du numéro fictif de demo-0001');
    await t.click('#wxDemoReview');
    await t.asked('Exercice',{
      challenge:'demo-0001',question:'Modifier le numéro interne du compte fictif « demo-0001 » ?',
      label:'Confirmer la simulation',changes:[{label:'Téléphone',before:'5001',after:'4242'}],
      effects:['Seule la copie en mémoire est modifiée.'],
      untouched:['Aucun appel à WAPT, à Windows ou à un domaine réel.']
    });
    assert.match(await t.text('#confirmFacts'),/5001.*4242/);
    await photo(t,'04-apercu','Vérification avant modification du numéro fictif, puis annulation');
    assert.equal((await t.decide(false)).approved,false);
    for (const nom of ['Api','Studio','Admin','SaveStyle','RelireExercice']) assert.equal((await t.calls(nom)).length,0);
    await t.end();
  });
  if(numero>=33) await sequence(2, async()=>{
    t = await ouvrir({connect:false,style:{disabled:[],origin:{disabled:'profile',thresholds:'default'}}});
    await t.page.evaluate(()=>show('Reglages'));
    await t.answer('Studio',{module:'Reglages',revision:0,html:'<p>Transferts</p>'});
    assert.doesNotMatch(await t.status(),/Vue indisponible|relevé modifié/);
    await t.click('#wxFeatures > summary');
    await t.page.locator('#wxFeatures').getByRole('button',{name:'Terrain',exact:true}).click();
    await t.page.locator('#wxFeatures .wx-pending details').first().waitFor();
    await t.page.locator('#wxFeatures').evaluate(n=>n.scrollIntoView({block:'start'}));
    await photo(t,'05-reglages','Aperçu du préréglage Terrain avant application');
    assert.equal((await t.calls('SaveStyle')).length,0);
    await t.end();
  });
  if(numero>=34) await sequence(3, async()=>{
    // Lot 10. Les seules lectures possibles sont les réponses inventées ci-dessous.
    t = await ouvrir({page:'Parc'});
    await t.page.evaluate(()=>show('Serveur'));
    const keys=['view','act','upgrade','accounts','images'];
    const titres=['Consulter le parc','Agir sur un poste ou installer un paquet','Lancer les mises à jour en attente','Gérer les droits des comptes','Préparer un déploiement d’image'];
    const etats=['yes','scope','no','yes','unknown'];
    const sessionCan={at:iso(2),rows:keys.map((key,i)=>({key,title:titres[i],state:etats[i],needs:[]}))};
    await t.page.evaluate(sessionCan=>dispatchEvent(new CustomEvent('wxData',{detail:{...wxSource.current(),sessionCan,writable:false}})),sessionCan);
    await t.page.locator('#sv-can li').nth(4).waitFor();
    await photo(t,'06-droits','Droits déclarés à la connexion du compte fictif');
    const reponses={
      clock:{server:iso(),console:new Date(Date.now()-12000).toISOString(),offset:12000,margin:40,level:'ok'},
      licences:{rows:[{product:'WAPT Enterprise',count:100,from:iso(9000).slice(0,10),until:iso(-4800).slice(0,10),left:200,level:'ok',active:true}]},
      cabs:{catalog:{state:'ok',at:iso(48),size:734003200,partial:null,partialSize:null},missing:{state:'ok',count:2}},
      sync:{version:14,file:true,running:false,progress:null},
      settings:{rows:[{label:'Connexion Windows',value:'Activé'},{label:'Rapports',value:null}]},
      logons:{total:3,undated:1,limited:true,rows:[{user:'lecteur',count:2,last:iso(1)},{user:'',count:1,last:iso(3)}]},
      admins:{lasting:1,dated:1,expired:0,unknown:0,generic:1,roles:0,rows:[{name:'pilote',until:null,level:'lasting'},{name:'renfort',until:iso(-720).slice(0,10),level:'dated'}]}
    };
    await t.click('#sv-all');
    for(const [card,reponse] of Object.entries(reponses)) {
      await t.waiting('serverCard');
      assert.equal((await t.calls('serverCard')).at(-1).arg,card);
      await t.answer('serverCard',{card,state:'ok',...reponse});
    }
    await t.page.locator('#sv-all:enabled').waitFor();
    await t.page.locator('#sv-all').evaluate(n=>n.parentElement.parentElement.scrollIntoView({block:'start'}));
    await photo(t,'07-serveur','Contrôles du serveur simulé après sept réponses fictives');
    await t.end();
  });
  if(numero>=34) await sequence(4, async()=>{
    t = await ouvrir({page:'Postes',count:40,theme:'dark',style:{theme:'dark',enabled:['secondWindow'],readOnly:true}});
    await t.page.getByRole('button',{name:'Détacher tout le parc'}).waitFor();
    await photo(t,'08-bouton-detacher','Commande de détachement dans la fenêtre principale, option activée en simulation');
    assert.equal((await t.calls('Detacher')).length,0);
    await t.end();
  });
  await sequence(5, async()=>{
    const t = await ouvrir({page:'Parc',hosts:exercice.parc.hosts});
    await t.page.evaluate(()=>show('Supervision'));
    await t.page.locator('#sv-board').waitFor();
    await t.page.locator('#Supervision .sv-grid .sv-card').first().waitFor();
    assert.equal(await t.page.evaluate(()=>wxSource.current().hosts.length),2844);
    await photo(t,'09-supervision','Supervision du parc fictif de 2 844 postes');
    await t.end();
  });
  if(numero<33) await sequence(6, async()=>{
    const t = await ouvrir({page:'Postes',hosts:exercice.parc.hosts});
    await t.page.locator('#machineTable tbody input[type=checkbox]').first().waitFor();
    assert.equal(await t.page.evaluate(()=>wxPostes.visible().length),2844);
    await photo(t,'01-postes','Liste du parc fictif de 2 844 postes');
    await t.end();
  });
  // Les six ordinateurs d'annuaire et les sept fiches WAPT proviennent de Tests/test-ecarts.js.
  // Les calculs du tableau, le changement de tuile et l'affichage sont ceux de la page livrée.
  await sequence(7, async()=>{
    const DAY=24*3600000,id=n=>'00000000-0000-4000-8000-'+String(n).padStart(12,'0');
    const BASE='DC=wxdemo,DC=local';

    function park(now){
     const at=ago=>new Date(now-ago).toISOString();
     const h=(n,extra={})=>({name:'PC-'+n,fqdn:'pc-'+n+'.wxdemo.local',uuid:id(n),site:'Centre',status:'OK',version:'2.6.1',reachable:'OK',os:'Windows 11 Pro',ou:'OU=Est,'+BASE,inventory:at(0),contact:at(0),...extra});
     return [h(1),h(2),h(3,{os:'Windows 10 Pro'}),h(4,{fqdn:'pc-4.autre.local'}),h(5),h(6,{contact:at(45*DAY),inventory:at(45*DAY),reachable:'DISCONNECTED'}),
      h(7,{contact:at(400*DAY),inventory:at(400*DAY),reachable:'DISCONNECTED',ou:'OU=Nord,'+BASE})]
    }
    const c=(n,extra={})=>({id:id(100+n),name:'PC-'+n,dns:'pc-'+n+'.wxdemo.local',enabled:true,days:3,os:'Windows 11 Professionnel',...extra});
    const computers=[c(1),c(2,{enabled:false}),c(3),c(4),c(8,{days:null}),c(9,{enabled:false,days:500})];
    let key=40;
     const reading=(extra={})=>({key:String(++key),source:'read',label:'Lecture de l’annuaire',at:Math.floor(Date.now()/1000)-600,base:BASE,whole:true,complete:true,limits:[],systems:true,rows:computers,...extra});
     const html=(shown,more='')=>'<div class="stack"><div class="actions"><button data-op="search">Explorateur AD</button><button data-op="adGaps">Écarts WAPT / annuaire</button></div>'+
      '<section class="card stack ad-gaps"><div class="actions"><button data-op="adGapsRead">Lire tous les ordinateurs</button></div>'+(shown?'<div class="ad-gaps-view" data-key="'+shown+'"><p>Les écarts de cette lecture ne sont plus affichés.</p><button data-op="adGapsShow">Afficher les écarts</button></div>':'')+'</section>'+more+'</div>';
     const revision=t=>t.page.evaluate(()=>wxSource.current()?.revision??0);
     const answer=async(t,op,data,shown=data?.key,more='')=>t.answer(op,{module:'Annuaire',revision:await revision(t),html:html(shown,more),...(data?{gaps:data}:{})});
    const t=await ouvrir({hosts:park(Date.now()),page:'Postes'}),{page}=t;
      const app=page.locator('#Annuaire'),tile=k=>app.locator('.eg-tiles [data-kind='+k+']'),count=k=>tile(k).getAttribute('data-count');
      const table=async()=>(await app.locator('#adGapsTable tbody tr').allInnerTexts()).map(x=>x.replace(/\s+/g,' ').trim());
      await page.evaluate(()=>show('Annuaire'));await answer(t,'open');
      await app.locator('[data-op=adGapsRead]').click();const first=reading();await answer(t,'adGapsRead',first);
      assert.deepEqual(Object.fromEntries(await Promise.all(['disabledActive','names','system','adOnly','waptOnly','ghosts','outside','ambiguous'].map(async k=>[k,await count(k)]))),
       {disabledActive:'1',names:'1',system:'1',adOnly:'2',waptOnly:'3',ghosts:'1',outside:'0',ambiguous:'0'});
      const text=(await app.innerText()).replace(/\s+/g,' ');
      assert.match(text,/Lecture de l’annuaire · .*il y a 10 min · 6 ordinateurs · Parc WAPT · .* · 7 postes/);
      assert.match((await table()).join(),/PC-2 Joignable Désactivé/);
    await photo(t,'10-ecarts-annuaire','Comparaison du parc et des comptes désactivés dans l’annuaire fictif');
    await tile('system').click();
    assert.match((await table()).join(),/PC-3 Windows 10 Pro Windows 11 Professionnel/);
    await photo(t,'11-ecarts-systemes','Écarts de système entre les deux sources fictives');
    assert.deepEqual((await t.calls('Studio')).map(q=>q.form.op),['open','adGapsRead']);
    await t.end();
  });
  fs.writeFileSync(path.join(sortie,'index.json'),JSON.stringify({
    version,htmlSha256:debut,viewport,erreurs,
    contexte:'Interface web assemblée, moteur et données fictifs. La seconde fenêtre native Windows n’est pas reproduite.',vues
  },null,2)+'\n');
  if(erreurs.length||!vues.length)process.exitCode=1;
}
module.exports = {capturer,assembler};
if (require.main===module) (async()=>{
  assembler();
  if(process.argv.includes('--assembler'))return;
  const {chromium}=require('playwright');
  const sortie=path.resolve(process.env.WX_SCREENS||'captures-'+version);
  fs.mkdirSync(sortie,{recursive:true});
  assert.equal(fs.readdirSync(sortie).length,0,'Choisir un nouveau répertoire de captures');
  const browser=await chromium.launch({
    executablePath:process.env.CHROME||undefined,headless:true,
    args:['--disable-background-networking','--disable-sync','--no-first-run']
  });
  try { await capturer(browser,sortie); } finally { await browser.close(); }
})().catch(e=>{console.error(e);process.exitCode=1;});
