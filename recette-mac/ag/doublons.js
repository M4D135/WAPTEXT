// node --expose-internals doublons.js <racine> : clés répétées dans un objet, fonctions ou méthodes déclarées deux fois au même niveau, identifiants d'éléments répétés.
const fs=require('fs'),path=require('path'),acorn=require('internal/deps/acorn/acorn/dist/acorn');
const R=path.join(process.argv[2],'Rust/interface');let n=0;
const dire=(f,l,m)=>{n++;console.log(f+':'+l+' '+m)};
function voir(f,src,decalage=0){
 let ast;try{ast=acorn.parse(src,{ecmaVersion:'latest',locations:true})}catch(e){return dire(f,e.loc?.line||0,'illisible · '+e.message)}
 const marche=(x,tableau)=>{
  if(!x||typeof x.type!=='string')return;
  if(x.type==='ObjectExpression'){const vus=new Map();for(const p of x.properties){if(p.type!=='Property'||p.computed)continue;const k=String(p.key.name??p.key.value);if(vus.has(k)&&p.kind==='init')dire(f,p.loc.start.line+decalage,'clé répétée « '+k+' » (déjà ligne '+(vus.get(k)+decalage)+')');vus.set(k,p.loc.start.line)}}
  const corps=x.type==='Program'||x.type==='BlockStatement'?x.body:null;
  if(corps){const vus=new Map();for(const s of corps)if(s.type==='FunctionDeclaration'){const k=s.id.name;if(vus.has(k))dire(f,s.loc.start.line+decalage,'fonction répétée « '+k+' » (déjà ligne '+(vus.get(k)+decalage)+')');vus.set(k,s.loc.start.line)}}
  for(const k in x){if(k==='loc')continue;const v=x[k];if(Array.isArray(v))v.forEach(y=>marche(y));else if(v&&typeof v==='object')marche(v)}
 };marche(ast)
}
for(const f of fs.readdirSync(R).filter(x=>x.endsWith('.js')))voir(f,fs.readFileSync(path.join(R,f),'utf8'));
// features.js : une clé de fonction ne doit exister qu'une fois.
const ft=fs.readFileSync(path.join(R,'features.js'),'utf8'),cles=new Map();
for(const m of ft.matchAll(/^\s*\['[^']*','([A-Za-z0-9.]+)'/gm)){if(cles.has(m[1]))dire('features.js',ft.slice(0,m.index).split('\n').length,'fonction déclarée deux fois « '+m[1]+' »');cles.set(m[1],1)}
// index.html : identifiants répétés et doublons du script principal.
const html=fs.readFileSync(path.join(R,'index.html'),'utf8'),ids=new Map(),corps=html.replace(/<script>[\s\S]*?<\/script>/g,s=>s.replace(/[^\n]/g,''));
for(const m of corps.matchAll(/\sid="([^"]+)"/g)){if(ids.has(m[1]))dire('index.html',corps.slice(0,m.index).split('\n').length,'identifiant répété « '+m[1]+' »');ids.set(m[1],1)}
const s=/<script>\n?([\s\S]*?)<\/script>/.exec(html);if(s)voir('index.html',s[1].replace(/\/\*WAPTEXT_MODULES\*\//,''),html.slice(0,s.index).split('\n').length-1+(html.slice(s.index+8,s.index+9)==='\n'?1:0));
// Rust : bras de match ou éléments de liste répétés, simple relevé des tableaux de textes.
for(const f of ['garde.rs','voies.rs','effects.rs','lib.rs']){const t=fs.readFileSync(path.join(process.argv[2],'Rust/src',f),'utf8');for(const m of t.matchAll(/&\[&str\] = &\[([\s\S]*?)\];/g)){const vus=new Set();for(const x of m[1].matchAll(/"([^"]+)"/g)){if(vus.has(x[1]))dire(f,t.slice(0,m.index+x.index).split('\n').length,'élément répété « '+x[1]+' »');vus.add(x[1])}}}
console.log(n?n+' doublon(s)':'aucun doublon');process.exitCode=n?1:0;
