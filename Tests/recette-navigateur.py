"""Recette sans serveur du rendu Chromium de WAPTEXT.

La simulation réutilise les ponts des tests JavaScript et les vues fictives
produites par la bibliothèque Rust. Ne fournir que les données du banc.
Le navigateur reçoit un profil temporaire distinct pour chaque scénario.
"""

import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import zipfile

TESTS = Path(__file__).resolve().parent
HTML = TESTS.parent / "DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html"


def scenarios():
    cards = json.loads((TESTS / "arbre-ad.json").read_text(encoding="utf-8"))

    def js_test(name):
        s = (TESTS / f"test-{name}.js").read_text(encoding="utf-8")
        return s[s.index("function bridge(") : s.index("\n(async()=>")].strip()

    report_bridge = "(" + js_test("rapports-demarrage") + ')("portable");'
    directory_bridge = (
        "("
        + js_test("arbre-ad").replace("steps=['open',", "steps=['locked',")
        + ")("
        + json.dumps({k: v for k, v in cards.items() if k in ["locked", "open"]})
        + ");"
    )

    def script(mock, actions):
        return (
            """<script>"""
            + mock
            + """
window.addEventListener('load',async()=>{
 const tag=(v)=>document.documentElement.setAttribute('data-wxtest',v);
 const next=()=>new Promise(resolve=>setTimeout(resolve,240));
 const waitFor=async condition=>{
  for(let i=0;i<20;i++){if(condition())return;await next()}throw Error('timeout')
 };
 const get=s=>document.querySelector(s);
 const click=async s=>{await waitFor(()=>get(s)&&!get(s).disabled);const el=get(s);if(!el||el.disabled)throw Error('control');el.click();await next()};
 const expect=v=>{if(!v)throw Error('assert')};
 try{
  await next();
 """
            + actions
            + """
  tag('done');
 }catch(e){
 const phase=document.documentElement.getAttribute('data-wxtest')||'start';
 tag('failed-'+phase);
 if(get('dialog[open]'))get('dialog[open]').close();
}
});
</script>"""
        )

    titles = script(
        report_bridge,
        """
  tag('probe');expect(calls.join('/')==='Init/probe');
  await click('#apiOpen');await click('#apiSubmit');
  tag('login');expect(calls.join('/')==='Init/probe/connect/reports'&&alerts.length===0);
  await click('[data-query-op=report]');
  tag('title');expect(get('#repSelect [value="817"]').textContent.includes('Parc des terminaux'));
  show('Parc');await next();await click('#pinAdd');
  tag('widget');expect(get('[data-report-id="817"] h3').textContent==='Parc des terminaux');
  await click('#widgetReportsLoad');
  tag('refresh');expect(get('[data-report-id="817"] h3').textContent==='Terminaux portables'&&get('[data-pin-id="817"] h3').textContent==='Terminaux portables');
  tag('loupe');wxCatalogue.close();show('Supervision');await next();
  await click('#Supervision [data-wid="w6"] .sv-expand');
  expect(get('dialog.sv-inspector[open] .tw tbody .tw-num').textContent==='1');
  await click('dialog.sv-inspector[open] .tw tbody button');
  tag('groupe');expect(!get('#Postes').hidden&&get('#machineCount').dataset.count==='1');
  await click('#navBack');expect(!get('#Supervision').hidden);
  tag('logout');await click('#apiOpen');await click('#apiLogout');
  expect(wxReports.list()===null&&!calls.includes('report')&&!calls.includes('SavePins')&&lists===2);
""",
    )
    account = script(
        directory_bridge,
        """
  tag('account');await waitFor(()=>get('[data-op=accountUnlock]'));expect(get('[data-op=accountUnlock]')&&!get('[data-op=accountEnable]'));
  tag('attributes');
  const panel=get('#Annuaire .ad-attributes'),form=panel.closest('form');
  const harden=get('#Annuaire details.ad-accountHarden'),opts=harden.querySelectorAll('input[type=checkbox]');
  expect(harden.querySelectorAll('dt').length===9 && opts.length===1 && opts[0].name==='sensitive' && !opts[0].checked);
  opts[0].click();
  const data=Object.fromEntries(new FormData(harden.querySelector('form')));
  expect(Object.keys(data).length===1 && data.sensitive==='1');
  opts[0].click();
  const extensions=Array.from({length:15},(_,i)=>'extensionAttribute'+(i+1));
  for(const field of ['phone','mail','description','info','employeeID','employeeType',...extensions]){
   form.elements.namedItem('field').value=field;
   form.elements.namedItem('field').dispatchEvent(new Event('change'));
   const visible=panel.querySelectorAll('div[data-attr]:not([hidden])');
   if(['info','employeeID','employeeType',...extensions].includes(field)){
     expect(form.elements.namedItem('value').maxLength===(field==='employeeID'?16:256));
     expect(!get('#Annuaire .ad-technical').textContent.includes(field));
   }
   expect(visible.length===1&&visible[0].dataset.attr===field&&Number(visible[0].dataset.limit)===form.elements.namedItem('value').maxLength)
  }
  expect(get('#Annuaire [data-op=adDelegation]')&&get('#Annuaire [data-op=adPrepareDraft]')&&get('#Annuaire [data-op=adRetireAccount]'));
  for(const approved of [true]){
   await click('[data-op=accountUnlock]');
   tag('confirm');await waitFor(()=>get('#confirmDialog').open);expect(get('#confirmDialog').open&&Object.keys(sent.at(-1)).join('')==='op');
   expect(get('#approve').disabled);
   if(approved)await click('#confirmReviewed');
   await click(approved?'#approve':'#cancelConfirm');
   tag('decision');await waitFor(()=>sent.at(-1).action==='Decision');expect(sent.at(-1).action==='Decision'&&sent.at(-1).approved===approved)
  }
  tag('state');await waitFor(()=>get('#footer').dataset.kind==='warn'&&!get('[data-op=accountUnlock]'));expect(get('#footer').dataset.kind==='warn'&&!get('[data-op=accountUnlock]'))
""",
    )

    def advanced(op):
        return script(
            directory_bridge,
            """
  tag('ldap');await click('#Annuaire .ad-ldap>summary');
  const example=get('#Annuaire .ad-ldap-examples'), count=sent.length;
  example.selectedIndex=1;example.dispatchEvent(new Event('change',{bubbles:true}));
  expect(sent.length===count&&get('#Annuaire textarea[name=ldap]').value===example.value&&example.value.includes('Windows 11'));
  await click('#Annuaire [data-op=ldapSearch]');
  expect(sent.at(-1).op==='ldapSearch'&&sent.at(-1).ldap===example.value);
  tag('member');await click('#Annuaire .ad-test [data-op=groupLookup]');
  expect(sent.at(-1).op==='groupLookup'&&sent.at(-1).targetKind==='user');
  const op='"""
            + op
            + """';
  tag('review');await click('#Annuaire .ad-test [data-op='+op+']');
  expect(get('#confirmDialog').open&&get('#approve').disabled);
  expect(Object.keys(sent.at(-1)).join('')==='op'&&sent.at(-1).op===op);
  expect(get('#approve').textContent.length>4);
  tag('close');get('#cancelConfirm').click();expect(!get('#confirmDialog').open);
 """,
        )

    direct = advanced("groupRemove")
    password = advanced("passwordChange")
    relations = script(
        "(" + js_test("relations") + ")();",
        """
  tag('parc');expect(wxSource.current().revision===8);show('Postes');await next();
  await click('#machineTable .pc-account');tag('users');expect(!get('#fcUsers').hidden);
  await click('#fcAgentUsers');tag('wmi');expect(get('#fcUserInfo').textContent.includes('différents'));
  await click('#fcObservations > div:last-child button');
  tag('ad');expect(sent.at(-1).form.op==='prefillUser'&&sent.at(-1).form.key==='demo3');
  await click('#Annuaire [data-view=prepareOne]');tag('prepare');expect(sent.at(-1).form.op==='prepareHost'&&sent.at(-1).form.key==='0');
  tag('options');show('Reglages');await next();await click('#wxFeatures summary');
  expect(wxFeatures.size>150&&document.querySelectorAll('#wxFeatures [data-feature]').length===wxFeatures.size);
  // Un bouton par page principale. Les onglets n'ajoutent pas de destination.
  const destinations=()=>Array.from(document.querySelectorAll('#nav [data-go]:not([hidden])'),n=>n.dataset.go);
  const initial=destinations();
  expect(initial.length===28&&new Set(initial).size===28&&initial.includes('Lots')&&initial.includes('Reglages'));
  const all=()=>document.querySelectorAll('#wxFeatures .wx-group-switch>label:first-child input').forEach(n=>n.click());
  all();await click('#wxFeatures .actions .gradient');
  tag('disabled');expect(sent.at(-1).action==='SaveStyle'&&!wxFeatures.can('deploy.install'));
  expect(destinations().length===1&&destinations()[0]==='Reglages'&&!get('#Reglages').hidden);
  const count=sent.length;expect(send('Admin',{op:'Deploy',operation:'install'})===false&&sent.length===count);
  all();await click('#wxFeatures .actions .gradient');
  tag('enabled');expect(wxFeatures.can('deploy.install')&&JSON.stringify(destinations())===JSON.stringify(initial))

""",
    )

    def lifecycle(deleting):
        views = cards
        data = {
            "groupTest": True,
            "open": views["open"],
            "groupOu": views["groupCard" if deleting else "groupOu"],
        }
        plan = "groupDeletePlan" if deleting else "groupCreatePlan"
        data[plan] = views[plan]
        return script(
            "(" + js_test("arbre-ad") + ")(" + json.dumps(data) + ");",
            """
 const del="""
            + ("true" if deleting else "false")
            + """;
 const op=del?'groupDelete':'groupCreate';
 const check=del?'prepareGroupDelete':'prepareGroupCreate';
 tag('form');
 if(!del){
   const el=get('#Annuaire .ad-group-create');if(!el.open)el.open=true;
   for(const [key,val] of Object.entries({name:'Lecture',account:'g-lecture',scope:'global',category:'security',description:'Accès en lecture'}))
     el.querySelector('[name="'+key+'"]').value=val;
 }
 tag('plan');await click('#Annuaire [data-op='+check+']');
 expect(sent.at(-1).op===check&&!!get('.ad-group-plan')&&!get('#confirmDialog').open);
 if(!del)expect(sent.at(-1).account==='g-lecture');
 tag('confirmation');await click('#Annuaire [data-op='+op+']');
 expect(get('#confirmDialog').open&&get('#approve').disabled);
 expect(sent.at(-1).op===op&&Object.keys(sent.at(-1)).length===1);
 await click('#confirmReviewed');
 if(del){
  tag('saisie');const field=get('#confirmGroupInput');expect(field.value===''&&get('#approve').disabled);
  const write=v=>{field.value=v;field.dispatchEvent(new Event('input',{bubbles:true}))};
  write('G-lecture');expect(get('#approve').disabled);
  write('g-lecture');
 }
 tag('annulation');expect(!get('#approve').disabled);
 get('#cancelConfirm').click();expect(!get('#confirmDialog').open);
 """,
        )

    creation = lifecycle(False)
    deletion = lifecycle(True)
    desk_data = {k: v for k, v in cards.items() if k.startswith("desk") or k == "users"}
    desk = script(
        "(" + js_test("selection-ad") + ")(" + json.dumps(desk_data) + ");",
        """
 const op=key=>'#Annuaire [data-op="'+key+'"]';
 const line='#Annuaire .ad-results tbody input[type=checkbox]';
 await waitFor(()=>get(line)&&!wxBusy());
 tag('options');expect(get(op('adReport'))&&get('#Annuaire .ad-report select').options.length===3);
 await click(line);
 tag('state');expect(get(op('adPlanUnlock')));
 await click(op('deskSave'));
 tag('form');expect(document.querySelectorAll(op('deskItem')).length===2&&!get(op('accountUnlock')));
 expect(get('#Annuaire [name=column] option[value=unknown]'));
 get('#Annuaire input[name=term]').value='usertest';
 await click(op('deskFilter'));
 tag('plan');expect(document.querySelectorAll(op('deskItem')).length===1&&sent.at(-1).term==='usertest');
 await click(op('deskTicket'));
 get('#Annuaire [name=phase]').value='controle';
 get('#Annuaire [name=note]').value='Vérification terminée';
 await click(op('deskNote'));
 tag('saisie');expect(get('#Annuaire textarea[readonly]').value.includes('Vérification terminée'));
 await click(op('search'));await click(op('deskQueue'));
 tag('account');expect(get('#Annuaire progress').value===0&&get('#Annuaire progress').max===2);
 expect(get(op('deskCampaignName'))&&get(op('deskCampaignRemove')));
 await click(op('deskLibrary'));
 tag('library');expect(get(op('deskBundleFollow')));await click(op('deskBundleExport'));
 const library=JSON.parse(get('#Annuaire textarea[readonly]').value);
 expect(library.format==='waptext-ad-library'&&library.templates.length>=1&&!library.snapshots);
 await click(op('deskBundleImport'));
 expect(get(op('deskBundleApply'))&&document.activeElement.dataset.op==='deskCancel');
 await click(op('deskBundleApply'));
 const entry=get(op('deskShareExport'));
 entry.closest('details').open=true;await click(op('deskShareExport'));
 tag('title');expect(JSON.parse(get('#Annuaire .ad-share textarea').value||get('#Annuaire .ad-share textarea[readonly]').value).format==='waptext-ad-filter-share');
 await click(op('deskSupervision'));tag('widget');expect(get(op('deskWidgetCreate')));
 await click(op('deskProbes'));expect(get(op('deskProbeCreate')));
 await click(op('deskProcedures'));expect(get(op('deskProcedureUse')));
 await click(op('deskMigration'));expect(get(op('deskMigrationToggle')));
 await click(op('deskSettings'));
 tag('cadence');
 const presets=get('#Annuaire .ad-presets'),batch=get('#Annuaire [name=batch]'),initial=batch.value;
 const profile=key=>{presets.value=key;presets.dispatchEvent(new Event('change',{bubbles:true}))};
 get('#Annuaire [name=widgetStart]').value='3';
 profile('light');expect(batch.value==='2'&&get('#Annuaire [name=userMinutes]').value==='120'&&get('#Annuaire [name=widgetStart]').value==='3');
 profile('saved');expect(batch.value===initial&&get('#Annuaire [name=widgetStart]').value==='0');
 await click(op('deskBackupCreate'));
 tag('confirm');expect(document.activeElement.dataset.op==='deskCancel');
 await click(op('deskBackupCreateApply'));await click(op('deskBackupRestore'));
 tag('decision');expect(document.activeElement.dataset.op==='deskCancel'&&get(op('deskBackupRestoreApply')));
 """,
    )
    source = (TESTS / "test-terrain.js").read_text(encoding="utf-8")
    views = json.loads((TESTS / "vues.json").read_text(encoding="utf-8"))
    terrain = script(
        "("
        + source[source.index("function mock(") : source.index("\n(async()=>")].strip()
        + ")("
        + json.dumps({k: views[k] for k in ["Terrain-open", "Terrain-empty"]}, ensure_ascii=False)
        + ");",
        """
 await waitFor(()=>window.calls.some(c=>c.op==='probe')&&!window.wxBusy());
 await click('#dash-refresh');
 get('#apiUser').value='demo';get('#apiPass').value='simulation';
 await click('#apiSubmit');await waitFor(()=>get('#dashboard .pa-panel')?.clientHeight>100);
 tag('large');
 expect(get('#dashboard').clientWidth>3000&&get('#main').scrollHeight===get('#main').clientHeight);
 expect(document.querySelectorAll('#dashboard .pa-grid>.card').length===3&&!get('#dashboard tbody'));
 await click('#nav [data-go=Terrain]');await click('#Terrain [data-map-tool=map]');tag('sites');
 expect(get('#Terrain .geo-list').clientWidth>400&&get('#Terrain .geo-stage').clientWidth>400);
 await click('#Terrain [data-map-tool=photo]');tag('accord');
 expect(!window.calls.some(c=>c.form?.background));
 await click('#approve');await waitFor(()=>get('#Terrain .geo-plane image'));tag('image');
 expect(get('#Terrain .geo-plane image').getAttribute('href').startsWith('data:image/jpeg;base64,'));
 await click('#Terrain [data-map-tool=local]');expect(!get('#Terrain .geo-plane image'));
 await click('#nav [data-go=Parc]');window.emptyMap=true;
 await click('#nav [data-go=Terrain]');await click('#Terrain [data-map-tool=map]');tag('empty');
 expect(get('#Terrain .geo-empty [data-view=Lieux]').clientWidth>0&&!get('#Terrain svg[role=group]'));
 """,
    )
    issues = report_bridge.replace(
        "const hosts=[",
        """const hosts=[{name:'PC-02',uuid:'',uuidIssue:'missing',status:'OK'},
{name:'PC-03',uuid:'conflict',uuidIssue:'shared',status:'OK'},
{name:'PC-04',uuid:'CONFLICT',uuidIssue:'shared',status:'OK'},
{name:'PC-05',uuid:'',uuidIssue:'invalid',status:'OK'},""",
    ).replace(
        "if(action==='ApiLogout')",
        """if(action==='SaveStyle')return setTimeout(()=>callbacks.forEach(fn=>fn({data:{action,data:{},ok:false,error:'Écriture refusée sur ce support.'}})),12);
   if(action==='Api'&&op==='software')return reply({uuid:hosts.at(-1).uuid,packages:Array.from({length:170},(_,i)=>({name:'Programme '+i,status:'Éditeur',version:'2.'+i}))});
   if(action==='ApiLogout')""",
    )
    software = script(
        issues,
        """
  tag('login');await click('#apiOpen');await click('#apiSubmit');await waitFor(()=>window.lists===1);
  tag('parc');show('Parc');await next();
  for(const name of ['priority','changes','charts']){
    tag(name);await click('#pa-'+name);
    await waitFor(()=>!get('#pa-retry').hidden&&get('#pa-'+name).getAttribute('aria-pressed')==='true');
    expect(!get('#dashboard .pa-panel').hidden);
  }
  tag('uuid');await click('#dashboard [data-uuid-filter=all]');
  expect(get('#machineCount').dataset.count==='4'&&get('#machineSelected').dataset.count==='0'&&wxAdmin.targets().length===0);
  for(const [name,n] of [['shared','2'],['invalid','1'],['missing','1']]){
    await click('#Postes [data-uuid-filter='+name+']');expect(get('#machineCount').dataset.count===n);
  }
  tag('applications');wxSource.open({name:'PC-01'});await next();await click('#hostSoftware');
  const lines=()=>get('#pkgRows table')?.getAttribute('aria-rowcount');
  await waitFor(()=>lines()==='171');expect(!get('#pkgRows').textContent.includes('Sans nom'));
  get('#hostSearch').value='programme 169';get('#hostSearch').dispatchEvent(new Event('input'));
  await waitFor(()=>lines()==='2');expect(get('#pkgRows').textContent.includes('2.169'));
 """,
    )

    return {
        "logiciels": software,
        "carte": terrain,
        "rapports": titles,
        "compte": account,
        "relations": relations,
        "membre": direct,
        "mot-de-passe": password,
        "creation": creation,
        "suppression": deletion,
        "espace-local": desk,
    }


def check_pack(path, source):
    # Le ZIP ne fournit jamais de code à exécuter. Vérifier son empreinte et
    # sa structure séparément avec verifier-portable.py.
    with zipfile.ZipFile(path) as pack:
        if pack.namelist().count("Web/index.html") != 1:
            raise ValueError("Interface absente ou répétée.")
        item = pack.getinfo("Web/index.html")
        if item.file_size > 8 * 1024 * 1024:
            raise ValueError("Interface trop grande.")
        if pack.read(item).decode("utf-8").replace("\r\n", "\n") != source:
            raise ValueError("Interface différente du ZIP.")


def run(browser, html, insert):
    if any(insert.count(tag) != 1 for tag in ("<script>", "</script>")):
        raise ValueError("Simulation incorrecte.")
    with tempfile.TemporaryDirectory(prefix="waptext-") as directory:
        page = Path(directory) / "recette.html"
        page.write_text(html.replace("<script>", insert + "<script>", 1), encoding="utf-8")
        command = [
            str(browser),
            "--headless=new",
            "--no-default-browser-check",
            "--no-first-run",
            "--disable-sync",
            "--disable-background-networking",
            "--disable-extensions",
            "--user-data-dir=" + str(page.parent / "profil"),
            "--window-size=3440,1440",
            "--virtual-time-budget=14000",
            "--dump-dom",
            page.as_uri(),
        ]
        output = subprocess.run(command, capture_output=True, timeout=120, check=True)
        status = re.search(rb'data-wxtest="([A-Za-z-]+)"', output.stdout[:512])
        return status[1].decode("ascii") if status else "aucun résultat"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--navigateur",
        default=os.environ.get("CHROME"),
        help="Chemin de Chrome ou Edge, variable CHROME par défaut",
    )
    parser.add_argument("--zip", type=Path, help="Comparer l’interface avec le ZIP déjà vérifié")
    args = parser.parse_args()
    if not args.navigateur or not Path(args.navigateur).is_file():
        parser.error("Indiquez le fichier exécutable du navigateur avec --navigateur ou CHROME.")
    try:
        html = HTML.read_text(encoding="utf-8")
        if args.zip:
            check_pack(args.zip, html)
        cases = scenarios()
    except (OSError, KeyError, ValueError, zipfile.BadZipFile):
        print(
            "Vérifiez l’assemblage, les vues générées et la version de l’archive.", file=sys.stderr
        )
        return 2
    failures = 0
    for name, insert in cases.items():
        try:
            result = run(Path(args.navigateur).resolve(), html, insert)
        except (OSError, subprocess.SubprocessError, ValueError):
            result = "échec du lancement ou du scénario"
        print(name, "OK" if result == "done" else result, flush=True)
        failures += result != "done"
    return int(bool(failures))


if __name__ == "__main__":
    sys.exit(main())
