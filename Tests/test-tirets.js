'use strict';
// Une donnée absente s’écrit « – ». Le tiret long ne revient ni dans une vue rendue par Rust, ni dans la page.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const root=path.resolve(__dirname,'..'),read=f=>fs.readFileSync(path.join(root,f),'utf8');
const LONG='—',choice=/— \p{Lu}[^—<]* —/gu;
const files=(dir,ext)=>fs.readdirSync(path.join(root,dir),{withFileTypes:true}).flatMap(e=>e.isDirectory()?files(dir+'/'+e.name,ext):e.name.endsWith(ext)?[dir+'/'+e.name]:[]);

// Ce que Rust a rendu pour les vues fictives, attributs compris.
let views=0;
for(const name of ['Tests/vues.json','Tests/arbre-ad.json']){
 const visit=(v,at)=>{
  if(typeof v==='string'){views++;const i=v.replace(choice,'').indexOf(LONG);assert(i<0,name+' · '+at+' · '+v.replace(choice,'').slice(Math.max(0,i-60),i+20))}
  else if(v&&typeof v==='object')for(const [k,x] of Object.entries(v))visit(x,at+'/'+k)
 };
 visit(JSON.parse(read(name)),'')
}
assert(views>20,'Vues fictives lues');

// Les sources. Seules les règles qui lisent un tiret reçu d’ailleurs le gardent, et le fichier de Renommage, dont l’écriture ne change pas.
const readers={'interface/atelier.js':1,'interface/collage.js':1,'interface/criteres.js':1,'interface/dashboard.js':1,'interface/fiche-resume.js':1,'interface/filtres.js':1,'interface/formats.js':1,'interface/impression.js':1,'interface/qualite.js':1,
 'src/carnet.rs':1,'src/presentation_export.rs':1,'src/insights.rs':1,'src/sites.rs':1,'src/domenia/relations.rs':1,'src/domenia/desk/supervision.rs':1,'src/studio/analysis.rs':2,'src/effects/tests.rs':1,
 'src/pesto_work/model.rs':2,'src/pesto_work/view.rs':4,'src/pesto_work/tests.rs':2};
const found={};
for(const f of [...files('Rust/interface','.js'),'Rust/interface/index.html',...files('Rust/src','.rs')]){
 const n=read(f).replace(choice,'').split('\n').filter(l=>l.includes(LONG)&&!/^\s*\/\//.test(l)).length;
 if(n)found[f.slice(5)]=n
}
assert.deepEqual(found,readers,'Tiret long écrit dans une source');
console.log('Donnée absente · '+views+' textes rendus et '+Object.keys(readers).length+' règles de lecture vérifiés.');
