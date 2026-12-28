'use strict';
// Lecture du module isolé, sans navigateur, serveur WAPT ou données de parc.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path'),vm=require('node:vm');
const context={window:{}};
vm.runInNewContext(fs.readFileSync(path.join(__dirname,'../Rust/interface/api-catalog.js'),'utf8'),context);
const list=context.window.wxApiCatalog,byRoute=new Map();
assert.ok(Array.isArray(list)&&Object.isFrozen(list));
for(const e of list){
 const id=e.method+' '+e.path;
 assert.ok(!byRoute.has(id),id);byRoute.set(id,e);
 assert.ok(Object.isFrozen(e)&&e.section&&e.title&&Number.isInteger(e.line)&&e.line>0,id);
 assert.match(e.path,/^\/[a-zA-Z0-9_<>/.]*$/);
 assert.ok(!e.path.includes('..')&&!e.path.includes('//'),id);
 assert.ok(['read','action','report','system'].includes(e.kind),id);
 assert.equal(e.version,'2.6.1');assert.equal(e.build,'2.6.1.17896');
 assert.equal(e.source,'https://wapt.tranquil.it/wapt/releases/wapt-2.6.1.17896-40b01e60/');
 assert.ok(!e.documentation||e.documentation==='https://www.wapt.fr/fr/doc-2.6/wapt-api.html');
 for(const k of ['rights','params','requirements'])assert.equal(typeof e[k],'string',id);
 assert.ok(e.method!=='DELETE'||['action','system'].includes(e.kind),id)
}
const countBy=field=>list.reduce((counts,e)=>{counts[e[field]]=(counts[e[field]]||0)+1;return counts},{});
assert.equal(byRoute.size,236);
const paths=new Set(list.map(e=>e.path));
assert.equal(paths.size,160);assert.equal([...paths].filter(p=>p.startsWith('/api/')).length,148);
assert.deepEqual(countBy('method'),{GET:111,POST:86,HEAD:32,DELETE:7});
assert.deepEqual(countBy('file'),{'server.py':141,'enterprise.py':14,'repositories.py':7,
 'repositories_socketio.py':4,'wads.py':41,'wsus.py':20,'wsus_socketio.py':9});
for(const prefix of ['/api/v1/','/api/v3/']){
 assert.match(byRoute.get('GET '+prefix+'hosts').params,/columns/);
 assert.match(byRoute.get('GET '+prefix+'host_data').params,/installed_packages/);
 assert.equal(byRoute.get('GET '+prefix+'groups').rights,'admin ou view')
}
const get=name=>byRoute.get('GET /api/v3/'+name);
assert.equal(get('reporting_exec').rights,'admin ou run_report');
assert.match(get('reporting_exec').params,/\bid\b/);
assert.equal(get('reporting_exec_raw').kind,'report');
assert.equal(get('host_tasks_status').kind,'read');
assert.equal(get('users_acls').kind,'read');
assert.equal(byRoute.get('POST /api/v3/users_acls').kind,'action');
assert.equal(get('licences').kind,'read');
assert.equal(byRoute.get('DELETE /api/v3/licences').kind,'action');
for(const name of ['reporting_snapshot','reporting_delete','reporting_save','trigger_cancel_task',
 'clear_auth_logs','delete_unassigned_softwares','get_wads_config','trigger_waptwua_install']){
 assert.equal(get(name).kind,'action',name)
}
console.log('Catalogue WAPT 2.6.1 · 236 opérations, 160 chemins, 7 modules, alias et méthodes vérifiés hors ligne.');
