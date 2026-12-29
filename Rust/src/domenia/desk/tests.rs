use super::*;
const U: &str = "11111111-2222-4333-8444-555555555555";
const C: &str = "22222222-2222-4333-8444-555555555555";

fn pair() -> Value {
    let scope = &crate::enterprise::active().scope;
    json!([
        {"id":U,"kind":"user","name":"Exemple","dn":format!("CN=Exemple,{scope}"),"account":"usertest","enabled":true,"locked":false,"unwanted":"test-omit"},
        {"id":C,"kind":"computer","name":"Client01","dn":format!("CN=Client01,{scope}"),"account":"Client01$","dns":"client01.example.invalid","enabled":true}
    ])
}
fn read(s: &mut State, items: &Value) -> Value {
    s.run(&json!({"op":"list","kind":"all"}), &[], &[], &mut |q| {
        assert_eq!(q["action"], "DirectoryBrowse");
        assert_eq!(q["op"], "list");
        Ok(json!({"op":"list","rows":items}))
    })
    .unwrap()
}
fn local(s: &mut State, input: Value) -> Data {
    let mut d = crate::directory::Directory::default();
    s.run(&input, &[], &[], &mut |q| {
        assert_eq!(
            q["action"], "DirectoryDesk",
            "Aucun appel distant depuis une copie"
        );
        d.desk(q)
    })
}
fn run(s: &mut State, op: &str) -> Value {
    local(s, json!({"op":op})).unwrap()
}
fn copy() -> State {
    let mut s = State::default();
    read(&mut s, &pair());
    run(&mut s, "deskSave");
    s
}
#[test]
fn copies_are_projected_read_only_filtered_and_recoverable() {
    let mut s = copy();
    assert!(!s.desk.doc.to_string().contains("test-omit"));
    let mut a = State::default();
    let html = run(&mut a, "deskIndex");
    assert!(field(&html, "html").contains("Client01"));
    let html = local(&mut a, json!({"op":"deskFilter","term":"usertest"})).unwrap();
    assert!(!field(&html, "html").contains("Client01"));
    local(&mut a, json!({"op":"deskItem","key":"0"})).unwrap();
    assert!(local(&mut a, json!({"op":"accountDisable"})).is_err());
    let mut changed = pair();
    changed[0]["name"] = json!("<Objet>");
    changed[0]["enabled"] = json!(false);
    read(&mut s, &changed);
    let html = run(&mut s, "deskSave");
    assert!(field(&html, "html").contains("&lt;Objet&gt;"));
    assert!(local(&mut a, json!({"op":"deskFilter","term":"test"})).is_err());
    run(&mut s, "deskAudit");
    run(&mut s, "deskIndex");
    local(&mut s, json!({"op":"deskRestore","key":"1"})).unwrap();
    run(&mut s, "deskRestoreApply");
    assert_eq!(s.desk.doc["snapshots"][0]["rows"][1]["name"], "Exemple");
    assert!(local(&mut s, json!({"op":"deskRestoreApply"})).is_err());
    run(&mut s, "deskSettings");
    local(&mut s, json!({"op":"deskPurge","family":"snapshots"})).unwrap();
    run(&mut s, "deskCancel");
    assert!(local(&mut s, json!({"op":"deskPurgeApply"})).is_err());
    local(&mut s, json!({"op":"deskPurge","family":"snapshots"})).unwrap();
    run(&mut s, "deskPurgeApply");
    assert!(s.desk.doc["snapshots"].is_null());
}
#[test]
fn links_require_unambiguous_endpoints_and_current_preview() {
    let mut s = copy();
    run(&mut s, "deskAssignments");
    for pairs in [
        "unknown;Client01",
        "Exemple;Client01\nusertest;Client01",
        "Exemple;usertest",
        "Exemple",
    ] {
        assert!(local(&mut s, json!({"op":"deskImport","pairs":pairs})).is_err());
    }
    local(
        &mut s,
        json!({"op":"deskImport","pairs":"usertest;Client01"}),
    )
    .unwrap();
    assert!(s.desk.doc["links"].is_null());
    run(&mut s, "deskImportApply");
    assert_eq!(s.desk.doc["links"][0]["rows"][0]["user"]["id"], U);
    local(&mut s, json!({"op":"deskUndo","key":"1"})).unwrap();
    run(&mut s, "deskImportApply");
    assert!(list(&s.desk.doc["links"][0], "rows").is_empty());
    let mut items = pair();
    items[0]["id"] = json!("33333333-2222-4333-8444-555555555555");
    read(&mut s, &items);
    run(&mut s, "deskSave");
    assert!(local(
        &mut s,
        json!({"op":"deskAssign","person":"usertest","pc":"Client01"})
    )
    .is_err());
    local(&mut s, json!({"op":"deskAssign","person":U,"pc":C})).unwrap();
    run(&mut s, "deskImportApply");
    assert_eq!(s.desk.doc["links"][0]["rows"][0]["pc"]["id"], C)
}
#[test]
fn tickets_escape_notes_and_compare_only_identical_guids() {
    let mut s = State::default();
    run(&mut s, "deskTicket");
    assert!(local(
        &mut s,
        json!({"op":"deskNote","phase":"autre","note":"abc"})
    )
    .is_err());
    let view = local(
        &mut s,
        json!({"op":"deskNote","phase":"diagnostic","note":"</textarea><script>test</script>"}),
    )
    .unwrap();
    assert!(!field(&view, "html").contains("<script>"));
    let doc = json!({"ticket":[{"enabled":true,"id":U},{"enabled":true,"id":C},{"enabled":false,"id":U}]});
    assert_eq!(support::report(&doc).matches("non → oui").count(), 1)
}
#[test]
fn versions_validate_filters_and_restore_without_running_a_query() {
    let mut s = State::default();
    run(&mut s, "deskLibrary");
    assert!(local(&mut s, json!({"op":"deskTemplate","ldap":"(unknown=*)"})).is_err());
    for name in ["Alpha", "Beta"] {
        local(
            &mut s,
            json!({"op":"deskTemplate","ldap":format!("(name={name})"),"title":"Vue"}),
        )
        .unwrap();
        run(&mut s, "deskTemplateApply");
    }
    local(&mut s, json!({"op":"deskTemplateRestore","key":"1"})).unwrap();
    run(&mut s, "deskTemplateApply");
    assert_eq!(s.desk.doc["templates"][0]["v"], 3);
    local(&mut s, json!({"op":"deskUse","key":"0"})).unwrap();
    assert_eq!(s.directory_form["ldap"], "(name=Alpha)");
}
#[test]
fn campaign_limits_defers_and_verifies_each_identity_before_counting() {
    let mut s = State::default();
    let items = pair();
    read(&mut s, &items);
    run(&mut s, "deskQueue");
    assert!(local(
        &mut s,
        json!({"op":"deskPolicy","hours":"12","batch":"21","start":"0","end":"24"})
    )
    .is_err());
    local(
        &mut s,
        json!({"op":"deskPolicy","hours":"12","batch":"1","start":"0","end":"24"}),
    )
    .unwrap();
    run(&mut s, "deskCampaign");
    run(&mut s, "deskSkip");
    let mut d = crate::directory::Directory::default();
    let mut step = |s: &mut State, op: &str, id: &str, row: &Value| {
        let mut calls = 0;
        s.run(
            &json!({"op":op}),
            &[],
            &[],
            &mut |q| match field(q, "action") {
                "DirectoryDesk" => d.desk(q),
                "DirectoryBrowse" => {
                    calls += 1;
                    assert_eq!(q["op"], "identity");
                    assert_eq!(q["id"], id);
                    Ok(json!({"op":"list","rows":[row]}))
                }
                _ => panic!(),
            },
        )
        .unwrap();
        assert_eq!(calls, 1);
    };
    step(&mut s, "deskCollect", U, &items[1]);
    assert_eq!(s.desk.doc["campaign"]["results"][1]["ok"], false);
    step(&mut s, "deskRetry", C, &items[1]);
    step(&mut s, "deskRetry", U, &items[0]);
    assert_eq!(remaining(&s.desk.doc["campaign"]), 0);
    assert!(list(&s.desk.doc["campaign"], "results")
        .iter()
        .all(|i| i["ok"] == true));
    assert_eq!(list(&s.desk.doc, "measurements").len(), 3);
}
#[test]
fn disabling_parent_covers_all_subcommands_and_filters_obey_ldap_switch() {
    for op in [
        "deskBase",
        "deskLive",
        "deskAssign",
        "deskNote",
        "deskRestoreApply",
        "deskSkip",
        "deskPolicy",
        "deskTemplateApply",
    ] {
        assert!(blocked(op, |k| k == "adDesk"));
        assert!(!blocked(op, |_| false))
    }
    assert!(blocked("deskUse", |k| k == "ldapSearch"));
    assert!(!blocked("deskCancel", |_| true));
}

pub(in crate::domenia) fn fixtures(views: &mut Value) {
    let mut s = State::default();
    read(&mut s, &pair());
    for (name, args) in [
        ("deskSaved", json!({"op":"deskSave"})),
        ("deskFilter", json!({"op":"deskFilter","term":"usertest"})),
        ("deskHome", json!({"op":"desk"})),
        ("deskTicket", json!({"op":"deskTicket"})),
        (
            "deskNote",
            json!({"op":"deskNote","note":"Vérification terminée","phase":"controle"}),
        ),
        ("deskPolicy", json!({"op":"deskSettings"})),
        ("deskQueue", json!({"op":"deskQueue"})),
    ] {
        if name == "deskQueue" {
            read(&mut s, &pair());
        }
        let mut v = local(&mut s, args).unwrap();
        v["module"] = json!("Annuaire");
        v["revision"] = json!(0);
        views[name] = v;
    }
}

#[test]
fn preferred_branch_is_reloaded_and_refuses_a_reused_dn() {
    let scope = &crate::enterprise::active().scope;
    let branch = |id: &str| json!({"op":"tree","base":scope,"rows":[{"kind":"ou","id":id,"name":"Exemple","dn":format!("OU=Exemple,{scope}")}]});
    let mut s = State::default();
    s.run(&json!({"op":"tree"}), &[], &[], &mut |_| Ok(branch(U)))
        .unwrap();
    local(&mut s, json!({"op":"branch","key":"1"})).unwrap();
    run(&mut s, "deskBase");
    let mut d = crate::directory::Directory::default();
    for (id, ok) in [(C, false), (U, true)] {
        let mut fresh = State::default();
        run(&mut fresh, "desk");
        let result = fresh.run(&json!({"op":"deskApplyBase"}), &[], &[], &mut |q| {
            if q["action"] == "DirectoryDesk" {
                return d.desk(q);
            }
            assert_eq!(q["op"], "tree");
            Ok(branch(id))
        });
        assert_eq!(result.is_ok(), ok);
        assert_eq!(fresh.branch, usize::from(ok));
    }
}

#[test]
fn reread_preserves_a_failed_context_and_never_opens_another_object() {
    let mut s = copy();
    local(&mut s, json!({"op":"deskItem","key":"0"})).unwrap();
    let mut d = crate::directory::Directory::default();
    let items = pair();
    for (row, ok) in [(&items[0], false), (&items[1], true)] {
        let response = s.run(&json!({"op":"deskLive","id":U}), &[], &[], &mut |q| {
            if q["action"] == "DirectoryDesk" {
                return d.desk(q);
            }
            assert_eq!(q["op"], "identity");
            assert_eq!(q["id"], C);
            Ok(json!({"op":"list","rows":[row]}))
        });
        assert_eq!(response.is_ok(), ok);
        assert!(s.detail.is_none());
        assert_eq!(s.tab, if ok { "search" } else { "desk" });
    }
}
