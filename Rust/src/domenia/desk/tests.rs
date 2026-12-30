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
    clear_family(&mut s, "procedures");
    clear_family(&mut s, "runs");
    let scope = &crate::enterprise::active().scope;
    let before_user = json!({
        "id": U,
        "kind": "user",
        "name": "Exemple",
        "dn": format!("CN=Exemple,{scope}"),
        "account": "usertest",
        "enabled": false,
        "locked": true,
        "groups": [format!("CN=Ancien,{scope}")],
        "groupsPartial": false
    });
    let after_user = json!({
        "id": U,
        "kind": "user",
        "name": "Exemple",
        "dn": format!("CN=Exemple,{scope}"),
        "account": "usertest",
        "enabled": true,
        "locked": false,
        "groups": [format!("CN=Nouveau,{scope}")],
        "groupsPartial": false
    });
    for (name, args) in [
        ("deskProcedures", json!({"op":"deskProcedures"})),
        (
            "deskProcedurePreview",
            json!({
                "op":"deskProcedureTemplate",
                "title":"Revue d’accès",
                "goal":"Contrôler les groupes avant et après",
                "steps":"diagnostic;Relire la fiche et épingler le constat avant\ncontrole;Relire la fiche et vérifier l’évolution"
            }),
        ),
        ("deskProcedureSaved", json!({"op":"deskProcedureApply"})),
        (
            "deskProcedureRun",
            json!({"op":"deskProcedureUse","key":"0","subject":"Ticket 2026-042"}),
        ),
        ("deskProcedureBefore", json!({"op":"deskProcedureBefore"})),
        (
            "deskProcedureStep",
            json!({"op":"deskProcedureStep","key":"0"}),
        ),
        ("deskProcedureAfter", json!({"op":"deskProcedureAfter"})),
        (
            "deskProcedureReady",
            json!({"op":"deskProcedureStep","key":"1"}),
        ),
        (
            "deskProcedureDone",
            json!({"op":"deskProcedureFinish","key":"0"}),
        ),
    ] {
        if name == "deskProcedureBefore" {
            open_detail(&mut s, &before_user, &[]);
        } else if name == "deskProcedureAfter" {
            open_detail(&mut s, &after_user, &[]);
        }
        let mut v = local(&mut s, args).unwrap();
        v["module"] = json!("Annuaire");
        v["revision"] = json!(0);
        views[name] = v;
    }
    clear_family(&mut s, "procedures");
    clear_family(&mut s, "runs");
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

fn clear_family(s: &mut State, family: &str) {
    run(s, "deskSettings");
    if !s.desk.doc[family].is_null() {
        local(s, json!({"op":"deskPurge","family":family})).unwrap();
        run(s, "deskPurgeApply");
    }
}

fn open_detail(s: &mut State, row: &Value, hosts: &[Value]) -> Value {
    s.run(&json!({"op":"list","kind":"all"}), hosts, &[], &mut |q| {
        assert_eq!(q["action"], "DirectoryBrowse");
        assert_eq!(q["op"], "list");
        Ok(json!({"op":"list","rows":[row]}))
    })
    .unwrap();
    s.run(&json!({"op":"peek","key":"0"}), hosts, &[], &mut |_| {
        panic!("Appel d’annuaire inattendu")
    })
    .unwrap();
    s.run(&json!({"op":"detail"}), hosts, &[], &mut |q| {
        assert_eq!(q["action"], "DirectoryBrowse");
        assert_eq!(q["op"], "detail");
        Ok(json!({"op":"detail","rows":[row]}))
    })
    .unwrap()
}

#[test]
fn procedure_template_validates_steps_versions_and_restores_with_preview() {
    let mut s = State::default();
    clear_family(&mut s, "procedures");
    run(&mut s, "deskProcedures");
    let too_many = (0..13)
        .map(|i| format!("diagnostic;Étape {i}"))
        .collect::<Vec<_>>()
        .join("\n");
    for input in [
        json!({"op":"deskProcedureTemplate","title":"","steps":"diagnostic;Vérifier"}),
        json!({"op":"deskProcedureTemplate","title":"X\nY","steps":"diagnostic;Vérifier"}),
        json!({"op":"deskProcedureTemplate","title":"X","goal":"A\nB","steps":"diagnostic;Vérifier"}),
        json!({"op":"deskProcedureTemplate","title":"X","steps":"autre;Vérifier"}),
        json!({"op":"deskProcedureTemplate","title":"X","steps":"Vérifier"}),
        json!({"op":"deskProcedureTemplate","title":"X","steps":"diagnostic;"}),
        json!({"op":"deskProcedureTemplate","title":"X","steps":"diagnostic;A;B"}),
        json!({"op":"deskProcedureTemplate","title":"X","steps":too_many}),
    ] {
        assert!(local(&mut s, input).is_err());
    }
    let preview = local(
        &mut s,
        json!({
            "op":"deskProcedureTemplate",
            "title":"Connexion",
            "goal":"Contrôler le compte",
            "steps":"diagnostic;Vérifier le constat\nContrôle;Relire le résultat"
        }),
    )
    .unwrap();
    assert!(field(&preview, "html").contains("Vérifiez les changements locaux"));
    assert!(s.desk.doc["procedures"].is_null());
    run(&mut s, "deskCancel");
    assert!(local(&mut s, json!({"op":"deskProcedureApply"})).is_err());
    local(
        &mut s,
        json!({
            "op":"deskProcedureTemplate",
            "title":"Connexion",
            "goal":"Contrôler le compte",
            "steps":"diagnostic;Vérifier le constat\nContrôle;Relire le résultat"
        }),
    )
    .unwrap();
    run(&mut s, "deskProcedureApply");
    assert_eq!(s.desk.doc["procedures"][0]["v"], 1);
    assert_eq!(s.desk.doc["procedures"][0]["steps"][1]["phase"], "Contrôle");
    assert!(local(
        &mut s,
        json!({
            "op":"deskProcedureTemplate",
            "title":"Connexion",
            "goal":"Contrôler le compte",
            "steps":"diagnostic;Vérifier le constat\ncontrole;Relire le résultat"
        }),
    )
    .is_err());
    local(
        &mut s,
        json!({
            "op":"deskProcedureTemplate",
            "title":"Connexion",
            "goal":"Contrôler le compte et les groupes",
            "steps":"diagnostic;Vérifier le constat\nintervention;Corriger\ncontrole;Relire"
        }),
    )
    .unwrap();
    run(&mut s, "deskProcedureApply");
    assert_eq!(s.desk.doc["procedures"][0]["v"], 2);
    assert_eq!(list(&s.desk.doc["procedures"][0], "steps").len(), 3);
    local(&mut s, json!({"op":"deskProcedureRestore","key":"1"})).unwrap();
    assert_eq!(s.desk.doc["procedures"][0]["v"], 2);
    run(&mut s, "deskProcedureApply");
    assert_eq!(s.desk.doc["procedures"][0]["v"], 3);
    assert_eq!(list(&s.desk.doc["procedures"][0], "steps").len(), 2);
    clear_family(&mut s, "procedures");
}

#[test]
fn procedure_run_tracks_steps_notes_multiple_runs_and_freezes_on_finish() {
    let mut s = State::default();
    clear_family(&mut s, "procedures");
    clear_family(&mut s, "runs");
    run(&mut s, "deskProcedures");
    local(
        &mut s,
        json!({"op":"deskProcedureUse","preset":"0","subject":"Ticket 2026-041"}),
    )
    .unwrap();
    assert_eq!(s.desk.doc["runs"][0]["v"], 0);
    assert_eq!(list(&s.desk.doc["runs"][0], "steps").len(), 6);
    local(
        &mut s,
        json!({
            "op":"deskProcedureTemplate",
            "title":"Connexion",
            "steps":"diagnostic;Vérifier <script>test</script>\ncontrole;Relire le résultat"
        }),
    )
    .unwrap();
    run(&mut s, "deskProcedureApply");
    local(
        &mut s,
        json!({"op":"deskProcedureUse","key":"0","subject":"Ticket 2026-042"}),
    )
    .unwrap();
    assert_eq!(list(&s.desk.doc, "runs").len(), 2);
    let second_id = s.desk.doc["runs"][0]["id"].as_u64().unwrap();
    let first_id = s.desk.doc["runs"][1]["id"].as_u64().unwrap();
    assert_eq!(s.desk.doc["activeRun"], second_id);
    local(&mut s, json!({"op":"deskProcedureFocus","key":"1"})).unwrap();
    assert_eq!(s.desk.doc["activeRun"], first_id);
    local(&mut s, json!({"op":"deskProcedureFocus","key":"0"})).unwrap();
    assert_eq!(s.desk.doc["activeRun"], second_id);
    assert_eq!(s.desk.doc["runs"][0]["steps"][0]["done"], false);
    local(&mut s, json!({"op":"deskProcedureStep","key":"0"})).unwrap();
    assert_eq!(s.desk.doc["runs"][0]["steps"][0]["done"], true);
    assert!(s.desk.doc["runs"][0]["steps"][0]["at"].is_i64());
    local(&mut s, json!({"op":"deskProcedureStep","key":"0"})).unwrap();
    assert_eq!(s.desk.doc["runs"][0]["steps"][0]["done"], false);
    assert!(s.desk.doc["runs"][0]["steps"][0]["at"].is_null());
    assert!(local(&mut s, json!({"op":"deskProcedureFinish","key":"0"})).is_err());
    assert!(local(
        &mut s,
        json!({"op":"deskProcedureNote","key":"0","phase":"autre","note":"abc"})
    )
    .is_err());
    let noted = local(
        &mut s,
        json!({"op":"deskProcedureNote","key":"0","phase":"intervention","note":"Note </textarea><script>x</script>"}),
    )
    .unwrap();
    assert!(!field(&noted, "html").contains("<script>"));
    assert!(field(&noted, "html").contains("&lt;script&gt;"));
    local(&mut s, json!({"op":"deskProcedureStep","key":"0"})).unwrap();
    local(&mut s, json!({"op":"deskProcedureStep","key":"1"})).unwrap();
    let finished = local(&mut s, json!({"op":"deskProcedureFinish","key":"0"})).unwrap();
    assert_eq!(s.desk.doc["runs"][0]["status"], "Terminée");
    assert!(s.desk.doc["runs"][0]["finishedAt"].is_i64());
    assert!(local(&mut s, json!({"op":"deskProcedureStep","key":"0"})).is_err());
    assert!(local(
        &mut s,
        json!({"op":"deskProcedureNote","key":"0","phase":"controle","note":"Tardif"})
    )
    .is_err());
    assert!(local(&mut s, json!({"op":"deskProcedureFinish","key":"0"})).is_err());
    let report = support::run_report(&s.desk.doc["runs"][0]);
    assert!(report.contains("[x] Diagnostic · Vérifier <script>test</script>"));
    assert!(report.contains("[x] Contrôle · Relire le résultat"));
    assert!(report.contains("Ticket 2026-042"));
    assert!(report.contains("Terminée"));
    assert!(!field(&finished, "html").contains("<script>test</script>"));
    assert!(field(&finished, "html").contains("&lt;script&gt;test&lt;/script&gt;"));
    clear_family(&mut s, "procedures");
    clear_family(&mut s, "runs");
}

#[test]
fn procedure_constats_compare_before_after_same_guid_groups_and_assignments() {
    let mut s = State::default();
    for family in ["snapshots", "procedures", "runs", "links"] {
        clear_family(&mut s, family);
    }
    read(&mut s, &pair());
    run(&mut s, "deskSave");
    run(&mut s, "deskAssignments");
    local(
        &mut s,
        json!({"op":"deskAssign","person":"usertest","pc":"Client01"}),
    )
    .unwrap();
    run(&mut s, "deskImportApply");
    run(&mut s, "deskProcedures");
    local(
        &mut s,
        json!({"op":"deskProcedureUse","preset":"1","subject":"Accès 2026-099"}),
    )
    .unwrap();
    let scope = &crate::enterprise::active().scope;
    let hosts = vec![json!({
        "uuid": "00000000-0000-4000-8000-000000000001",
        "name": "Client01",
        "fqdn": "client01.example.invalid",
        "user": "usertest",
        "ou": scope,
        "status": "OK"
    })];
    let before_user = json!({
        "id": U,
        "kind": "user",
        "name": "Exemple",
        "dn": format!("CN=Exemple,{scope}"),
        "account": "usertest",
        "enabled": false,
        "locked": true,
        "groups": [format!("CN=Ancien,{scope}"), format!("CN=Commun,{scope}")],
        "groupsPartial": false,
        "nested": {
            "primary": format!("CN=Utilisateurs,{scope}"),
            "verified": [{"dn": format!("CN=Ancien,{scope}"), "privileged": true}]
        }
    });
    let card_html = open_detail(&mut s, &before_user, &hosts);
    assert!(field(&card_html, "html").contains("data-op=\"deskProcedureBefore\""));
    assert!(field(&card_html, "html").contains("data-op=\"deskProcedureAfter\""));
    let mut d = crate::directory::Directory::default();
    assert!(s
        .run(
            &json!({"op":"deskProcedureAfter"}),
            &hosts,
            &[],
            &mut |q| d.desk(q)
        )
        .is_err());
    s.run(
        &json!({"op":"deskProcedureBefore"}),
        &hosts,
        &[],
        &mut |q| {
            assert_eq!(q["action"], "DirectoryDesk");
            d.desk(q)
        },
    )
    .unwrap();
    assert_eq!(s.desk.doc["runs"][0]["before"]["id"], U);
    assert_eq!(s.desk.doc["runs"][0]["before"]["enabled"], false);
    // Une autre identité (GUID différent) est refusée pour le constat après.
    let other_pc = pair()[1].clone();
    open_detail(&mut s, &other_pc, &hosts);
    assert!(s
        .run(
            &json!({"op":"deskProcedureAfter"}),
            &hosts,
            &[],
            &mut |q| d.desk(q)
        )
        .is_err());
    // Une copie hors connexion ne peut pas enregistrer un constat.
    run(&mut s, "deskIndex");
    local(&mut s, json!({"op":"deskItem","key":"0"})).unwrap();
    assert!(local(&mut s, json!({"op":"deskProcedureAfter"})).is_err());
    // Même identité (GUID U) après intervention : réactivée, déverrouillée, groupe modifié.
    let after_user = json!({
        "id": U,
        "kind": "user",
        "name": "Exemple",
        "dn": format!("CN=Exemple,OU=Support,{scope}"),
        "account": "usertest",
        "enabled": true,
        "locked": false,
        "groups": [format!("cn=commun,{scope}"), format!("CN=Nouveau,{scope}")],
        "groupsPartial": false
    });
    open_detail(&mut s, &after_user, &hosts);
    let view = s
        .run(
            &json!({"op":"deskProcedureAfter"}),
            &hosts,
            &[],
            &mut |q| {
                assert_eq!(q["action"], "DirectoryDesk");
                d.desk(q)
            },
        )
        .unwrap();
    let html = field(&view, "html");
    assert!(html.contains("Comparaison avant → après"));
    assert!(html.contains("Actif · non → oui"));
    assert!(html.contains("Verrouillé · oui → non"));
    assert!(html.contains("Groupe ajouté"));
    assert!(html.contains("Groupe retiré"));
    assert!(html.contains("Client01 (Compte observé)"));
    let diff = support::constat_diff(
        &s.desk.doc["runs"][0]["before"],
        &s.desk.doc["runs"][0]["after"],
    )
    .unwrap();
    assert!(!diff.partial);
    assert_eq!(diff.groups_added, vec![format!("CN=Nouveau,{scope}")]);
    assert_eq!(diff.groups_removed, vec![format!("CN=Ancien,{scope}")]);
    assert!(diff.state_changes.iter().any(|l| l.contains("Chemin AD")));
    // Le compte rendu intégré d’Assistance reprend aussi le suivi de procédure.
    let combined = support::report(&s.desk.doc);
    assert!(combined.contains("Procédures guidées"));
    assert!(combined.contains("Accès 2026-099"));
    assert!(combined.contains("Actif · non → oui"));
    assert!(combined.contains("Groupes ajoutés"));
    assert!(combined.contains("Groupes retirés"));
    assert!(combined.contains("Client01 (Compte observé)"));
    // Remplacer le constat avant une fois le constat après enregistré est refusé.
    open_detail(&mut s, &before_user, &hosts);
    assert!(s
        .run(
            &json!({"op":"deskProcedureBefore"}),
            &hosts,
            &[],
            &mut |q| d.desk(q)
        )
        .is_err());
    // Une liste partielle signale explicitement la réserve dans la comparaison.
    let mut partial_after = after_user.clone();
    partial_after["groupsPartial"] = json!(true);
    open_detail(&mut s, &partial_after, &hosts);
    s.run(
        &json!({"op":"deskProcedureAfter"}),
        &hosts,
        &[],
        &mut |q| d.desk(q),
    )
    .unwrap();
    assert!(support::run_report(&s.desk.doc["runs"][0]).contains("Liste de groupes partielle"));
    clear_family(&mut s, "runs");
    clear_family(&mut s, "links");
    clear_family(&mut s, "snapshots");
}

#[test]
fn procedure_switches_and_targeted_purge_are_independent() {
    for op in [
        "deskProcedures",
        "deskProcedureTemplate",
        "deskProcedureApply",
        "deskProcedureRestore",
        "deskProcedureUse",
        "deskProcedureFocus",
        "deskProcedureStep",
        "deskProcedureNote",
        "deskProcedureBefore",
        "deskProcedureAfter",
        "deskProcedureFinish",
    ] {
        assert!(handles(op), "{op}");
        assert!(blocked(op, |k| k == "adProcedures"), "{op}");
        assert!(blocked(op, |k| k == "adDesk"), "{op}");
        assert!(!blocked(op, |k| k == "adTicket"), "{op}");
        assert!(!blocked(op, |_| false), "{op}");
    }
    assert!(!blocked("deskTicket", |k| k == "adProcedures"));
    let mut s = State::default();
    clear_family(&mut s, "procedures");
    clear_family(&mut s, "runs");
    clear_family(&mut s, "ticket");
    run(&mut s, "deskTicket");
    local(
        &mut s,
        json!({"op":"deskNote","phase":"diagnostic","note":"Constat dossier"}),
    )
    .unwrap();
    run(&mut s, "deskProcedures");
    local(
        &mut s,
        json!({"op":"deskProcedureTemplate","title":"Connexion","steps":"diagnostic;Vérifier"}),
    )
    .unwrap();
    run(&mut s, "deskProcedureApply");
    local(&mut s, json!({"op":"deskProcedureUse","key":"0"})).unwrap();
    run(&mut s, "deskSettings");
    local(&mut s, json!({"op":"deskPurge","family":"procedures"})).unwrap();
    run(&mut s, "deskPurgeApply");
    assert!(s.desk.doc["procedures"].is_null());
    assert_eq!(list(&s.desk.doc, "runs").len(), 1);
    assert_eq!(list(&s.desk.doc, "ticket").len(), 1);
    local(&mut s, json!({"op":"deskPurge","family":"runs"})).unwrap();
    run(&mut s, "deskPurgeApply");
    assert!(s.desk.doc["runs"].is_null());
    assert!(s.desk.doc["activeRun"].is_null());
    assert_eq!(list(&s.desk.doc, "ticket").len(), 1);
    clear_family(&mut s, "ticket");
}
