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
 // La source citée est celle de la version où la ligne a été relevée.
 const next=!e.versions.includes('2.6.1');
 assert.equal(e.version,next?'2.7':'2.6.1');assert.equal(e.build,next?'2.7.0.19718':'2.6.1.17896');
 assert.equal(e.source,'https://wapt.tranquil.it/wapt/releases/'+(next?'wapt-2.7.0.19718-49874e91/':'wapt-2.6.1.17896-40b01e60/'));
 assert.ok(Object.isFrozen(e.versions)&&e.versions.length>0&&(!next||!e.laterRights),id);
 assert.ok(!e.documentation||e.documentation==='https://www.wapt.fr/fr/doc-2.6/wapt-api.html');
 for(const k of ['rights','params','requirements'])assert.equal(typeof e[k],'string',id);
 assert.ok(e.method!=='DELETE'||['action','system'].includes(e.kind),id)
}
const old=list.filter(e=>e.versions.includes('2.6.1')),later=list.filter(e=>e.versions.includes('2.7'));
const countBy=field=>old.reduce((counts,e)=>{counts[e[field]]=(counts[e[field]]||0)+1;return counts},{});
assert.equal(old.length,236);assert.equal(byRoute.size,250);
const paths=new Set(old.map(e=>e.path));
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
// Passage à la 2.7.0.19718 : 14 opérations nouvelles, deux retirées, douze droits changés.
assert.equal(later.length,248);
assert.equal(later.filter(e=>!e.versions.includes('2.6.1')).length,14);
assert.equal(old.filter(e=>!e.versions.includes('2.7')).map(e=>e.method+' '+e.path).sort().join(),'GET /api/v3/reporting_exec_raw,POST /2PXE/Boot');
assert.equal(old.filter(e=>e.laterRights).length,12);
assert.ok(old.every(e=>e.laterRights!==e.rights||!e.rights));
assert.equal(byRoute.get('POST /api/v3/users_acls').laterRights,'admin ou manage_accounts');
assert.equal(get('hosts').laterRights,'');assert.match(get('hosts_for_package').note,/POST/);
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
console.log('Catalogue WAPT · 236 opérations en 2.6.1, 248 en 2.7, 7 modules, alias et méthodes vérifiés hors ligne.');
