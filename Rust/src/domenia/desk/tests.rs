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
fn les_responsables_restent_dans_les_copies_privees_et_suivent_la_case() {
    let scope = &crate::enterprise::active().scope;
    let manager = format!("CN=Pilote,OU=Test,{scope}");
    let mut items = pair();
    items[0]["copyManager"] = json!(manager);
    items[1]["copyManager"] = json!(manager);
    assert!(project(&items[0]).get("manager").is_none());
    assert!(project_copy(&items[1]).get("manager").is_none());
    let mut other = items[0].clone();
    other["copyManager"] = json!("CN=Externe,DC=dehors,DC=invalid");
    assert!(project_copy(&other).get("manager").is_none());

    let mut s = State::default();
    s.set_copy_managers(true);
    read(&mut s, &items);
    run(&mut s, "deskSave");
    let rows = list(&s.desk.doc["snapshots"][0], "rows");
    assert_eq!(rows.iter().filter(|row| row["manager"] == manager).count(), 1);
    assert!(rows.iter().all(|row| row.get("copyManager").is_none()));

    // Couper la fonction masque une ancienne copie et n’enrichit plus la suivante.
    read(&mut s, &items);
    s.set_copy_managers(false);
    run(&mut s, "deskSave");
    let copies = list(&s.desk.doc, "snapshots");
    assert!(!copies[0].to_string().contains(&manager));
    assert!(copies[1].to_string().contains(&manager));
    let html = run(&mut s, "deskAudit");
    assert!(!field(&html, "html").contains("Pilote"));
    assert!(local(&mut s, json!({"op":"deskAuditCompare","before":"1","after":"0","manager":manager})).is_err());

    s.set_copy_managers(true);
    let html = run(&mut s, "deskAudit");
    let text = field(&html, "html");
    assert!(text.contains("Pilote") && text.contains("0 modifiés"), "{text}");
}

#[test]
fn changement_de_responsable_visible_dans_les_copies_sans_faux_ecart_de_recherche() {
    let scope = &crate::enterprise::active().scope;
    let mut items = pair();
    let mut s = State::default();
    read(&mut s, &items);
    s.set_copy_managers(true);
    for unit in ["Nord", "Sud"] {
        items[0]["copyManager"] = json!(format!("CN=Pilote,OU={unit},{scope}"));
        read(&mut s, &items);
        assert!(s.current().unwrap().changed.is_empty());
        run(&mut s, "deskSave");
    }
    run(&mut s, "deskAudit");
    let html = local(&mut s, json!({
        "op":"deskAuditCompare","before":"1","after":"0","what":"manager"
    })).unwrap();
    let shown = field(&html, "html");
    assert!(shown.contains("1 écart."), "{shown}");
    let sheets = feuille::sheets(shown);
    let audit = sheets.iter().find(|sheet| sheet["id"] == "ad-copies").unwrap();
    let rows = list(audit, "rows");
    assert_eq!(rows.len(), 1);
    let detail = rows[0]["c"][2].to_string();
    assert!(detail.contains("OU=Nord") && detail.contains("OU=Sud"), "{detail}");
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
    assert!(!field(&html, "html").contains("<Objet>"));
    let copied = feuille::sheets(field(&html, "html"));
    assert!(copied[0]["rows"].as_array().unwrap().iter().any(|r| r["c"][0]["t"] == "<Objet>"));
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
    let saved = s.desk.backups.as_ref().unwrap();
    assert_eq!(saved[0]["kind"], "safety");
    assert_eq!(saved[0]["objects"], 2);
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

    // Vues synthétiques Supervision AD (widgets sur filtres sauvegardés) et Sondes d’inventaire.
    for fam in ["templates", "adWidgets", "probes", "measurements"] {
        clear_family(&mut s, fam);
    }
    let sample_hosts = vec![
        json!({
            "uuid": "00000000-0000-4000-8000-000000000101",
            "name": "Client01",
            "fqdn": "client01.example.invalid",
            "status": "ERROR",
            "audit": "OK",
            "reachable": true,
            "version": "2.6.1",
            "os": "Windows 11",
            "businessSite": "NORD",
            "contact": "2025-01-10T08:00:00",
            "inventory": "2024-11-01T08:00:00",
            "ou": scope
        }),
        json!({
            "uuid": "00000000-0000-4000-8000-000000000102",
            "name": "Client02",
            "fqdn": "client02.example.invalid",
            "status": "OK",
            "audit": "ERROR",
            "reachable": false,
            "version": "2.6.0",
            "os": "Windows 10",
            "businessSite": "SUD",
            "contact": "2026-12-28T08:00:00",
            "inventory": "2026-12-28T08:00:00",
            "ou": scope
        }),
    ];
    let ad_rows = json!([
        {"id":U,"kind":"user","name":"Exemple","dn":format!("CN=Exemple,{scope}"),"account":"usertest","enabled":true,"locked":true,"accountExpiry":"soon","pwdExpired":false,"lastLogonDays":120},
        {"id":"33333333-2222-4333-8444-555555555555","kind":"user","name":"Autre","dn":format!("CN=Autre,{scope}"),"account":"autretest","enabled":false,"locked":false,"accountExpiry":"expired","pwdExpired":true,"lastLogonDays":15},
        {"id":C,"kind":"computer","name":"Client01","dn":format!("CN=Client01,{scope}"),"account":"Client01$","dns":"client01.example.invalid","enabled":true,"lastLogonDays":5}
    ]);
    run(&mut s, "deskLibrary");
    local(
        &mut s,
        json!({"op":"deskTemplate","title":"Comptes du périmètre","ldap":"(&(objectCategory=person)(objectClass=user))"}),
    )
    .unwrap();
    run(&mut s, "deskTemplateApply");
    let mut d = crate::directory::Directory::default();
    let mut save_view = |name: &str, v: Value| {
        let mut out = v;
        out["module"] = json!("Annuaire");
        out["revision"] = json!(0);
        views[name] = out;
    };
    save_view(
        "deskSupervision",
        local(&mut s, json!({"op":"deskSupervision"})).unwrap(),
    );
    save_view(
        "deskWidgetPreview",
        local(
            &mut s,
            json!({
                "op":"deskWidgetCreate",
                "template":"0",
                "scope":"root",
                "title":"Alertes comptes",
                "section":"Supervision AD",
                "metric":"alerts",
                "kind":"user",
                "chart":"bar",
                "ttl":"60",
                "threshold":"1",
                "recursive":"1"
            }),
        )
        .unwrap(),
    );
    save_view(
        "deskWidgetSaved",
        local(&mut s, json!({"op":"deskWidgetApply"})).unwrap(),
    );
    let refreshed = s
        .run(
            &json!({"op":"deskWidgetRefresh","key":"0"}),
            &sample_hosts,
            &[],
            &mut |q| match field(q, "action") {
                "DirectoryDesk" => d.desk(q),
                "DirectoryBrowse" => Ok(json!({"op":"list","base":"","rows":ad_rows})),
                _ => panic!("Appel inattendu"),
            },
        )
        .unwrap();
    save_view("deskWidgetRefreshed", refreshed);

    save_view(
        "deskProbes",
        s.run(&json!({"op":"deskProbes"}), &sample_hosts, &[], &mut |q| {
            d.desk(q)
        })
        .unwrap(),
    );
    save_view(
        "deskProbePreview",
        s.run(
            &json!({
                "op":"deskProbeCreate",
                "title":"Erreurs WAPT par système",
                "section":"Sondes WAPT",
                "metric":"wapt_errors",
                "scope":"all",
                "groupBy":"os",
                "chart":"bar",
                "days":"30",
                "ttl":"60",
                "threshold":"1"
            }),
            &sample_hosts,
            &[],
            &mut |q| d.desk(q),
        )
        .unwrap(),
    );
    save_view(
        "deskProbeSaved",
        s.run(
            &json!({"op":"deskProbeApply"}),
            &sample_hosts,
            &[],
            &mut |q| d.desk(q),
        )
        .unwrap(),
    );
    save_view(
        "deskProbeRun",
        s.run(
            &json!({"op":"deskProbeRun","key":"0"}),
            &sample_hosts,
            &[],
            &mut |q| d.desk(q),
        )
        .unwrap(),
    );
    for (name, args) in [
        ("deskLibrary", json!({"op":"deskLibrary"})),
        ("deskBundleExport", json!({"op":"deskBundleExport"})),
        (
            "deskBundleImport",
            json!({"op":"deskBundleImport","share":r#"{"format":"waptext-ad-library","version":1,"policy":null,"views":{"user":[{"title":"Activité","mask":64}]},"templates":[]}"#}),
        ),
        ("deskBundleApply", json!({"op":"deskBundleApply"})),
        ("deskShareExport", json!({"op":"deskShareExport","key":"0"})),
        (
            "deskShareImport",
            json!({"op":"deskShareImport","share":r#"{"format":"waptext-ad-filter-share","version":1,"name":"Postes","v":1,"ldap":"(objectCategory=computer)"}"#}),
        ),
        ("deskShareImportApply", json!({"op":"deskShareImportApply"})),
        ("deskMigration", json!({"op":"deskMigration"})),
        ("deskMaintenance", json!({"op":"deskSettings"})),
        ("deskBackupCreate", json!({"op":"deskBackupCreate"})),
        (
            "deskBackupCreateApply",
            json!({"op":"deskBackupCreateApply"}),
        ),
        (
            "deskBackupRestore",
            json!({"op":"deskBackupRestore","key":"0"}),
        ),
    ] {
        save_view(name, local(&mut s, args).unwrap());
    }
    for fam in ["templates", "adWidgets", "probes", "measurements"] {
        clear_family(&mut s, fam);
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
    run(&mut s, "deskBaseAuto");
    let mut automatic = State {
        allow_default: true,
        ..Default::default()
    };
    let mut dir = crate::directory::Directory::default();
    automatic
        .run(&json!({"op":"open"}), &[], &[], &mut |q| {
            if q["action"] == "DirectoryDesk" {
                return dir.desk(q);
            }
            assert_eq!(q["op"], "tree");
            Ok(branch(U))
        })
        .unwrap();
    assert_eq!(automatic.branch, 1);
    automatic
        .run(&json!({"op":"open"}), &[], &[], &mut |_| {
            panic!("Pas de seconde ouverture")
        })
        .unwrap();
    automatic
        .run(&json!({"op":"deskBase"}), &[], &[], &mut |q| dir.desk(q))
        .unwrap();
    assert!(automatic.desk.doc["base"]["auto"].is_null());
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
        json!({"op":"deskProcedureTemplate","title":"  \t  ","steps":"diagnostic;Vérifier"}),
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
            "title":"   Connexion  ",
            "goal":"   Contrôler le compte  ",
            "steps":"diagnostic;Vérifier le constat\nContrôle;Relire le résultat"
        }),
    )
    .unwrap();
    run(&mut s, "deskProcedureApply");
    assert_eq!(s.desk.doc["procedures"][0]["v"], 1);
    assert_eq!(s.desk.doc["procedures"][0]["name"], "Connexion");
    assert_eq!(s.desk.doc["procedures"][0]["goal"], "Contrôler le compte");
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
    for input in [
        json!({"op":"deskProcedureStep","key":"0"}),
        json!({"op":"deskProcedureNote","key":"0","phase":"diagnostic","note":"Autre suivi"}),
        json!({"op":"deskProcedureFinish","key":"0"}),
    ] {
        assert!(local(&mut s, input).is_err());
    }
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
        "groups": [format!("CN=Ancien,{scope}"), format!("CN=Commun,{scope}"),format!("cn=commun,{scope}")],
        "groupsPartial": false,
        "nested": {
            "primary": format!("CN=Utilisateurs,{scope}"),
            "verified": [{"dn": format!("CN=Ancien,{scope}"), "privileged": true}]
        }
    });
    let card_html = open_detail(&mut s, &before_user, &hosts);
    assert!(field(&card_html, "html").contains("Accès 2026-099"));
    assert!(field(&card_html, "html").contains("data-op=\"deskProcedureAfter\" disabled"));
    assert!(field(&card_html, "html").contains("data-op=\"deskProcedureBefore\""));
    assert!(field(&card_html, "html").contains("data-op=\"deskProcedureAfter\""));
    let mut d = crate::directory::Directory::default();
    assert!(s
        .run(&json!({"op":"deskProcedureAfter"}), &hosts, &[], &mut |q| d
            .desk(q))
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
    assert_eq!(s.desk.doc["runs"][0]["before"]["groups"], 2);
    // Une autre identité (GUID différent) est refusée pour le constat après.
    let other_pc = pair()[1].clone();
    open_detail(&mut s, &other_pc, &hosts);
    assert!(local(&mut s, json!({"op":"deskProcedureBefore"})).is_err());
    assert!(s
        .run(&json!({"op":"deskProcedureAfter"}), &hosts, &[], &mut |q| d
            .desk(q))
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
        .run(&json!({"op":"deskProcedureAfter"}), &hosts, &[], &mut |q| {
            assert_eq!(q["action"], "DirectoryDesk");
            d.desk(q)
        })
        .unwrap();
    let html = field(&view, "html");
    assert!(html.contains("Comparaison avant → après"));
    assert!(html.contains("Actif · non → oui"));
    assert!(html.contains("Verrouillé · oui → non"));
    assert!(html.contains("Groupe ajouté"));
    assert!(html.contains("Groupe retiré"));
    assert!(!html.contains("Groupes directs visibles · 3 → 2"));
    assert!(html.contains("Compte rendu du suivi sélectionné"));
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
    s.run(&json!({"op":"deskProcedureAfter"}), &hosts, &[], &mut |q| {
        d.desk(q)
    })
    .unwrap();
    assert_eq!(s.desk.doc["runs"][0]["after"]["partial"], false);
    assert!(s.desk.pending.is_some());
    let updated = run(&mut s, "deskProcedureApply");
    let report = support::run_report(&s.desk.doc["runs"][0]);
    assert!(report.contains("Liste de groupes partielle"));
    assert!(report.contains("Actif · non → oui"));
    assert!(!report.contains("Groupes ajoutés"));
    assert!(!report.contains("Groupes retirés"));
    assert!(!field(&updated, "html").contains("Groupe ajouté"));
    assert!(!field(&updated, "html").contains("Groupe retiré"));
    assert!(local(&mut s, json!({"op":"deskProcedureApply"})).is_err());
    clear_family(&mut s, "runs");
    clear_family(&mut s, "links");
    clear_family(&mut s, "snapshots");
}

#[test]
fn procedure_constats_require_a_single_current_run_and_complete_memberships() {
    let runs = json!([{"id":1},{"id":2}]);
    for doc in [
        json!({"runs":runs}),
        json!({"runs":runs,"activeRun":3}),
        json!({"runs":[{"id":1},{"id":1}],"activeRun":1}),
    ] {
        assert!(support::active_run_index(&doc).is_none());
    }

    let mut s = State::default();
    clear_family(&mut s, "runs");
    run(&mut s, "deskProcedures");
    let start = json!({"op":"deskProcedureUse","preset":"1"});
    local(&mut s, start.clone()).unwrap();
    let mut user = pair()[0].clone();
    user["groupsPartial"] = json!(false);
    user["groups"] = json!((0..201)
        .map(|i| format!("CN=Groupe{i}"))
        .collect::<Vec<_>>());
    open_detail(&mut s, &user, &[]);

    // Une seconde fenêtre sélectionne un autre suivi pendant la lecture de la fiche.
    let mut other = State::default();
    run(&mut other, "deskProcedures");
    local(&mut other, start).unwrap();
    assert!(local(&mut s, json!({"op":"deskProcedureBefore"})).is_err());
    run(&mut s, "deskProcedures");
    assert!(list(&s.desk.doc, "runs")
        .iter()
        .all(|r| r["before"].is_null()));
    open_detail(&mut s, &user, &[]);
    run(&mut s, "deskProcedureBefore");
    let before = &s.desk.doc["runs"][0]["before"];
    assert_eq!(before["groups"], 200);
    assert_eq!(before["partial"], true);
    user["groups"] = json!(["CN=Autre"]);
    open_detail(&mut s, &user, &[]);
    let view = run(&mut s, "deskProcedureAfter");
    let html = field(&view, "html");
    assert!(html.contains("Les appartenances directes ne sont pas comparées"));
    assert!(!html.contains("Aucun écart constaté"));
    assert!(!html.contains("Groupe ajouté"));
    assert!(!html.contains("Groupe retiré"));
    assert!(!html.contains("Groupes directs visibles · 200 → 1"));
    clear_family(&mut s, "runs");
}

#[test]
fn procedure_capacity_preserves_open_runs_and_requires_explicit_replacement() {
    let mut s = State::default();
    clear_family(&mut s, "runs");
    clear_family(&mut s, "procedures");
    run(&mut s, "deskProcedures");
    let template = |n| json!({"op":"deskProcedureTemplate","title":format!("Modèle {n}"),"steps":"controle;Relire"});
    for n in 0..20 {
        local(&mut s, template(n)).unwrap();
        run(&mut s, "deskProcedureApply");
    }
    let preview = local(&mut s, template(20)).unwrap();
    assert!(field(&preview, "html").contains("Modèle 0 v1"));
    run(&mut s, "deskCancel");
    assert_eq!(s.desk.doc["procedures"][19]["name"], "Modèle 0");
    let start = |n| json!({"op":"deskProcedureUse","key":"0","subject":format!("Dossier {n}")});
    for i in 0..10 {
        local(&mut s, start(i)).unwrap();
    }
    assert!(local(&mut s, start(10)).is_err());
    local(&mut s, json!({"op":"deskProcedureFocus","key":"4"})).unwrap();
    local(&mut s, json!({"op":"deskProcedureStep","key":"64"})).unwrap();
    local(&mut s, json!({"op":"deskProcedureFinish","key":"4"})).unwrap();
    let original = s.desk.doc.clone();
    let preview = local(&mut s, start(10)).unwrap();
    assert!(field(&preview, "html").contains("Dossier 5"));
    assert!(field(&preview, "html").contains("Dossier 10"));
    run(&mut s, "deskCancel");
    assert!(local(&mut s, json!({"op":"deskProcedureApply"})).is_err());
    assert_eq!(s.desk.doc, original);
    local(&mut s, start(10)).unwrap();
    run(&mut s, "deskProcedureApply");
    let runs = list(&s.desk.doc, "runs");
    assert_eq!(runs.len(), 10);
    assert_eq!(runs[0]["subject"], "Dossier 10");
    assert_eq!(runs[9]["subject"], "Dossier 0");
    assert!(runs.iter().all(|run| run["subject"] != "Dossier 5"));
    clear_family(&mut s, "runs");
    clear_family(&mut s, "procedures");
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

#[test]
fn ad_supervision_widgets_link_saved_filters_respect_ttl_scope_and_leak_no_identifiers() {
    let mut s = State::default();
    for fam in ["templates", "adWidgets", "measurements"] {
        clear_family(&mut s, fam);
    }
    let scope = &crate::enterprise::active().scope;
    let branch_dn = format!("OU=Zone-Exemple,{scope}");
    let tree_reply = json!({
        "op": "tree",
        "base": scope,
        "rows": [{"kind":"ou","id":U,"name":"Zone-Exemple","dn":branch_dn}]
    });
    s.run(&json!({"op":"tree"}), &[], &[], &mut |_| {
        Ok(tree_reply.clone())
    })
    .unwrap();
    local(&mut s, json!({"op":"branch","key":"1"})).unwrap();

    // Enregistrer un filtre LDAP validé dans la bibliothèque.
    run(&mut s, "deskLibrary");
    local(
        &mut s,
        json!({"op":"deskTemplate","title":"Comptes secteur","ldap":"(&(objectCategory=person)(objectClass=user))"}),
    )
    .unwrap();
    run(&mut s, "deskTemplateApply");

    // Vérifier les refus de validation avant création.
    run(&mut s, "deskSupervision");
    for bad in [
        json!({"op":"deskWidgetCreate","template":"99","scope":"root","metric":"alerts","kind":"user","chart":"bar","ttl":"60"}),
        json!({"op":"deskWidgetCreate","template":"0","scope":"inconnu","metric":"alerts","kind":"user","chart":"bar","ttl":"60"}),
        json!({"op":"deskWidgetCreate","template":"0","scope":"root","metric":"arbitraire","kind":"user","chart":"bar","ttl":"60"}),
        json!({"op":"deskWidgetCreate","template":"0","scope":"root","metric":"alerts","kind":"user","chart":"camembert","ttl":"60"}),
        json!({"op":"deskWidgetCreate","template":"0","scope":"root","metric":"alerts","kind":"user","chart":"bar","ttl":"4"}),
        json!({"op":"deskWidgetCreate","template":"0","scope":"root","metric":"alerts","kind":"user","chart":"bar","ttl":"99999"}),
        json!({"op":"deskWidgetCreate","template":"0","scope":"root","metric":"alerts","kind":"user","chart":"bar","ttl":"60","threshold":"abc"}),
    ] {
        assert!(local(&mut s, bad).is_err());
    }

    // Aperçu puis annulation : aucun widget enregistré, aucune requête AD envoyée.
    let preview = local(
        &mut s,
        json!({
            "op":"deskWidgetCreate",
            "template":"0",
            "scope":"branch",
            "title":"Alertes secteur",
            "section":"Supervision AD",
            "metric":"alerts",
            "kind":"user",
            "chart":"bar",
            "ttl":"45",
            "threshold":"2",
            "recursive":"1"
        }),
    )
    .unwrap();
    assert!(field(&preview, "html").contains("Vérifiez les changements locaux"));
    assert!(s.desk.doc["adWidgets"].is_null());
    run(&mut s, "deskCancel");
    assert!(local(&mut s, json!({"op":"deskWidgetApply"})).is_err());

    // Création confirmée puis refus de doublon de titre.
    local(
        &mut s,
        json!({
            "op":"deskWidgetCreate",
            "template":"0",
            "scope":"branch",
            "title":"Alertes secteur",
            "section":"Supervision AD",
            "metric":"alerts",
            "kind":"user",
            "chart":"bar",
            "ttl":"45",
            "threshold":"2",
            "recursive":"1"
        }),
    )
    .unwrap();
    run(&mut s, "deskWidgetApply");
    assert_eq!(list(&s.desk.doc, "adWidgets").len(), 1);
    assert!(field(&s.desk.doc["adWidgets"][0], "id").starts_with("adw-"));
    assert_eq!(s.desk.doc["adWidgets"][0]["base"], branch_dn);
    assert_eq!(s.desk.doc["adWidgets"][0]["ttlMinutes"], 45);
    assert!(local(
        &mut s,
        json!({"op":"deskWidgetCreate","template":"0","scope":"root","title":"alertes secteur","metric":"total","kind":"all","chart":"number","ttl":"60"})
    )
    .is_err());
    // Exporter avant toute actualisation est refusé.
    assert!(supervision::widgets_deck(&s.desk.doc).is_err());

    // Actualisation manuelle : une seule lecture DirectoryBrowse list avec filtre et périmètre exacts.
    let rows = json!([
        {"id":U,"kind":"user","name":"Personne-001","dn":format!("CN=Personne-001,{branch_dn}"),"account":"CompteExemple-1","enabled":true,"locked":true,"accountExpiry":"soon","lastLogonDays":120},
        {"id":"33333333-2222-4333-8444-555555555555","kind":"user","name":"Personne-002","dn":format!("CN=Personne-002,{branch_dn}"),"account":"CompteExemple-2","enabled":false,"locked":false,"pwdExpired":true,"mustChange":true,"lastLogonDays":10},
        {"id":C,"kind":"computer","name":"PC-Exemple","dn":format!("CN=PC-Exemple,{branch_dn}"),"account":"PC-Exemple$","dns":"pc-exemple.example.invalid","enabled":true}
    ]);
    let mut d = crate::directory::Directory::default();
    let mut calls = 0usize;
    let refreshed = s
        .run(
            &json!({"op":"deskWidgetRefresh","key":"0"}),
            &[],
            &[],
            &mut |q| {
                if field(q, "action") == "DirectoryDesk" {
                    return d.desk(q);
                }
                calls += 1;
                assert_eq!(q["action"], "DirectoryBrowse");
                assert_eq!(q["op"], "list");
                assert_eq!(q["base"], branch_dn);
                assert_eq!(q["kind"], "user");
                assert_eq!(q["recursive"], true);
                assert_eq!(q["ldap"], "(&(objectCategory=person)(objectClass=user))");
                Ok(json!({"op":"list","base":branch_dn,"rows":rows,"warning":"MessageExemple"}))
            },
        )
        .unwrap();
    assert_eq!(calls, 1);
    assert_eq!(s.desk.doc["adWidgets"][0]["reading"]["value"], 2);
    assert_eq!(s.desk.doc["adWidgets"][0]["reading"]["total"], 3);
    assert_eq!(s.desk.doc["adWidgets"][0]["reading"]["partial"], true);
    assert_eq!(list(&s.desk.doc["adWidgets"][0], "history").len(), 1);
    assert_eq!(s.desk.doc["measurements"][0]["family"], "widget");
    assert!(field(&refreshed, "html").contains("Seuil d’alerte atteint"));
    assert!(field(&refreshed, "html").contains("Valide · expire dans"));

    // Contrôle strict d’absence d’identifiant dans reading, history, bridge et les 5 formats d’export.
    let bridge = supervision::bridge(&s.desk.doc);
    let deck = supervision::widgets_deck(&s.desk.doc).unwrap();
    assert_eq!(bridge["adWidgets"].as_array().unwrap().len(), 1);
    assert_eq!(bridge["adWidgets"][0]["value"], 2);
    let html_export =
        String::from_utf8(crate::presentation_export::build("html", &deck).unwrap()).unwrap();
    let csv_export =
        String::from_utf8(crate::presentation_export::build("csv", &deck).unwrap()).unwrap();
    let pdf_export = crate::presentation_export::build("pdf", &deck).unwrap();
    let pptx_export = crate::presentation_export::build("pptx", &deck).unwrap();
    let xlsx_export = crate::presentation_export::build("xlsx", &deck).unwrap();
    assert!(html_export.contains("default-src 'none'") && !html_export.contains("<script"));
    assert!(pdf_export.starts_with(b"%PDF-"));
    assert!(pptx_export.starts_with(b"PK"));
    assert!(xlsx_export.starts_with(b"PK"));
    let reading_str = s.desk.doc["adWidgets"][0]["reading"].to_string();
    let history_str = s.desk.doc["adWidgets"][0]["history"].to_string();
    let bridge_str = bridge.to_string();
    let deck_str = deck.to_string();
    for marker in [
        "Personne-001",
        "Personne-002",
        "CompteExemple",
        "PC-Exemple",
        "pc-exemple.example.invalid",
        "Zone-Exemple",
        "DC=example",
        "DC=wxdemo",
        "MessageExemple",
        "objectCategory",
        U,
        C,
    ] {
        assert!(!reading_str.contains(marker), "fuite reading: {marker}");
        assert!(!history_str.contains(marker), "fuite history: {marker}");
        assert!(!bridge_str.contains(marker), "fuite bridge: {marker}");
        assert!(!deck_str.contains(marker), "fuite deck: {marker}");
        assert!(!html_export.contains(marker), "fuite html: {marker}");
        assert!(!csv_export.contains(marker), "fuite csv: {marker}");
    }

    // Actualiser les expirés ne relit pas un widget encore valide.
    let mut extra_calls = 0usize;
    s.run(&json!({"op":"deskWidgetRefreshAll"}), &[], &[], &mut |q| {
        if field(q, "action") == "DirectoryDesk" {
            return d.desk(q);
        }
        extra_calls += 1;
        panic!("Aucune lecture attendue tant que le widget est valide");
    })
    .unwrap();
    assert_eq!(extra_calls, 0);

    // Simuler l’expiration en mettant expiresAt dans le passé puis relancer deskWidgetRefreshAll.
    let mut expired_doc = s.desk.doc.clone();
    expired_doc["adWidgets"][0]["reading"]["expiresAt"] = json!(1_000_000_000i64);
    let rev = s.desk.rev.unwrap();
    let saved = d
        .desk(&json!({"action":"DirectoryDesk","op":"save","expected":rev,"data":expired_doc}))
        .unwrap();
    s.desk.rev = saved["revision"].as_u64();
    s.desk.doc = expired_doc;
    let view_exp = local(&mut s, json!({"op":"deskSupervision"})).unwrap();
    assert!(field(&view_exp, "html").contains("Expiré depuis"));
    let mut due_calls = 0usize;
    s.run(&json!({"op":"deskWidgetRefreshAll"}), &[], &[], &mut |q| {
        if field(q, "action") == "DirectoryDesk" {
            return d.desk(q);
        }
        due_calls += 1;
        Ok(json!({"op":"list","base":branch_dn,"rows":rows}))
    })
    .unwrap();
    assert_eq!(due_calls, 1);
    assert_eq!(list(&s.desk.doc["adWidgets"][0], "history").len(), 2);

    // Ouvrir le filtre dans l’explorateur ne lance aucune requête AD.
    local(&mut s, json!({"op":"deskWidgetOpen","key":"0"})).unwrap();
    assert_eq!(s.tab, "search");
    assert_eq!(s.branch, 1);
    assert_eq!(
        s.directory_form["ldap"],
        "(&(objectCategory=person)(objectClass=user))"
    );
    assert_eq!(s.directory_form["kind"], "user");
    assert_eq!(s.directory_form["recursive"], true);

    // Retrait du widget avec aperçu/confirmation : le filtre LDAP de la bibliothèque reste intact.
    run(&mut s, "deskSupervision");
    local(&mut s, json!({"op":"deskWidgetDelete","key":"0"})).unwrap();
    run(&mut s, "deskCancel");
    assert_eq!(list(&s.desk.doc, "adWidgets").len(), 1);
    local(&mut s, json!({"op":"deskWidgetDelete","key":"0"})).unwrap();
    run(&mut s, "deskWidgetDeleteApply");
    assert!(list(&s.desk.doc, "adWidgets").is_empty());
    assert_eq!(list(&s.desk.doc, "templates").len(), 1);

    for fam in ["templates", "adWidgets", "measurements"] {
        clear_family(&mut s, fam);
    }
}

#[test]
fn custom_inventory_probes_use_closed_metrics_bounded_history_and_zero_network() {
    let mut s = State::default();
    for fam in ["snapshots", "probes"] {
        clear_family(&mut s, fam);
    }
    let scope = &crate::enterprise::active().scope;
    let hosts = vec![
        json!({
            "uuid": "00000000-0000-4000-8000-000000000001",
            "name": "POSTE-ALPHA",
            "fqdn": "poste-alpha.example.invalid",
            "status": "ERROR",
            "audit": "OK",
            "reachable": true,
            "version": "2.6.1",
            "os": "Windows 11",
            "businessSite": "NORD",
            "contact": "2024-01-10T08:00:00",
            "inventory": "2023-10-01T08:00:00",
            "user": "compte-secret"
        }),
        json!({
            "uuid": "00000000-0000-4000-8000-000000000002",
            "name": "POSTE-BETA",
            "fqdn": "poste-beta.example.invalid",
            "status": "OK",
            "audit": "ERROR",
            "reachable": false,
            "version": "2.6.0",
            "os": "Windows 10",
            "businessSite": "SUD",
            "contact": "2026-12-28T08:00:00",
            "inventory": "2026-12-28T08:00:00",
            "user": "autre-secret"
        }),
        json!({
            "uuid": "00000000-0000-4000-8000-000000000003",
            "name": "POSTE-GAMMA",
            "fqdn": "poste-gamma.example.invalid",
            "status": "ERROR",
            "audit": "OK",
            "reachable": true,
            "version": "2.6.1",
            "os": "Windows 11",
            "businessSite": "NORD",
            "contact": "2026-12-28T08:00:00",
            "inventory": "2026-12-28T08:00:00"
        }),
    ];
    let mut d = crate::directory::Directory::default();
    let mut run_mem = |s: &mut State, input: Value, h: &[Value]| -> Data {
        s.run(&input, h, &[], &mut |q| {
            assert_eq!(
                q["action"], "DirectoryDesk",
                "Aucune lecture réseau ni commande autorisée pour une sonde"
            );
            d.desk(q)
        })
    };

    run_mem(&mut s, json!({"op":"deskProbes"}), &hosts).unwrap();

    // Liste fermée stricte : refuser métriques inconnues, commandes libres, regroupements incompatibles, sites invalides.
    for bad in [
        json!({"op":"deskProbeCreate","title":"Libre","metric":"powershell","scope":"all","groupBy":"none","chart":"number","ttl":"60"}),
        json!({"op":"deskProbeCreate","title":"WQL","metric":"SELECT * FROM Win32_OS","scope":"all","groupBy":"none","chart":"number","ttl":"60"}),
        json!({"op":"deskProbeCreate","title":"Site AD","metric":"ad_copy_locked","scope":"site","siteFilter":"NORD","groupBy":"none","chart":"number","ttl":"60"}),
        json!({"op":"deskProbeCreate","title":"Mauvais site","metric":"wapt_errors","scope":"site","siteFilter":"NORD;rm","groupBy":"none","chart":"number","ttl":"60"}),
        json!({"op":"deskProbeCreate","title":"Site vide","metric":"wapt_errors","scope":"site","siteFilter":"","groupBy":"none","chart":"number","ttl":"60"}),
        json!({"op":"deskProbeCreate","title":"Regroupement incompatible","metric":"ad_copy_locked","scope":"all","groupBy":"os","chart":"bar","ttl":"60"}),
        json!({"op":"deskProbeCreate","title":"Regroupement nominatif","metric":"wapt_errors","scope":"all","groupBy":"name","chart":"bar","ttl":"60"}),
        json!({"op":"deskProbeCreate","title":"TTL bas","metric":"wapt_errors","scope":"all","groupBy":"none","chart":"number","ttl":"1"}),
    ] {
        assert!(run_mem(&mut s, bad, &hosts).is_err());
    }

    // Créer une sonde sur site NORD (Erreurs WAPT par système) avec aperçu et confirmation.
    let prev = run_mem(
        &mut s,
        json!({
            "op":"deskProbeCreate",
            "title":"Erreurs site Nord",
            "section":"Sondes WAPT",
            "metric":"wapt_errors",
            "scope":"site",
            "siteFilter":"nord",
            "groupBy":"os",
            "chart":"bar",
            "days":"30",
            "ttl":"60",
            "threshold":"2"
        }),
        &hosts,
    )
    .unwrap();
    assert!(field(&prev, "html").contains("Vérifiez les changements locaux"));
    assert!(s.desk.doc["probes"].is_null());
    run_mem(&mut s, json!({"op":"deskProbeApply"}), &hosts).unwrap();
    assert!(field(&s.desk.doc["probes"][0], "id").starts_with("probe-"));
    assert_eq!(s.desk.doc["probes"][0]["siteFilter"], "NORD");

    // Ajouter aussi une sonde prête à l’emploi sur copie AD (Postes AD sans lien WAPT).
    run_mem(&mut s, json!({"op":"deskProbePreset","key":"2"}), &hosts).unwrap();
    run_mem(&mut s, json!({"op":"deskProbeApply"}), &hosts).unwrap();
    assert_eq!(list(&s.desk.doc, "probes").len(), 2);

    // Sans copie AD enregistrée, la sonde AD renvoie une erreur explicite ; deskProbeRunAll relève la sonde WAPT et ignore la sonde AD.
    assert!(run_mem(&mut s, json!({"op":"deskProbeRun","key":"1"}), &hosts).is_err());
    let all_view = run_mem(&mut s, json!({"op":"deskProbeRunAll"}), &hosts).unwrap();
    assert!(field(&all_view, "html").contains("1 sonde(s) relevée(s)"));
    assert_eq!(s.desk.doc["probes"][0]["latest"]["value"], 2);
    assert_eq!(s.desk.doc["probes"][0]["latest"]["total"], 2);
    assert_eq!(
        s.desk.doc["probes"][0]["latest"]["rows"],
        json!([{"label":"Windows 11","value":2}])
    );

    // Enregistrer une copie AD locale avec 1 poste non lié (Client01) -> la sonde AD s’évalue sans aucun réseau.
    let ad_pair = json!([
        {"id":U,"kind":"user","name":"Personne-AD","dn":format!("CN=Personne-AD,{scope}"),"account":"compte-ad","enabled":true,"locked":true},
        {"id":C,"kind":"computer","name":"POSTE-ORPHELIN","dn":format!("CN=POSTE-ORPHELIN,{scope}"),"account":"POSTE-ORPHELIN$","dns":"poste-orphelin.example.invalid","enabled":true}
    ]);
    read(&mut s, &ad_pair);
    run_mem(&mut s, json!({"op":"deskSave"}), &hosts).unwrap();
    run_mem(&mut s, json!({"op":"deskProbes"}), &hosts).unwrap();
    run_mem(&mut s, json!({"op":"deskProbeRun","key":"1"}), &hosts).unwrap();
    assert_eq!(s.desk.doc["probes"][1]["latest"]["value"], 1);
    assert_eq!(s.desk.doc["probes"][1]["latest"]["total"], 2);

    // Historique strictement borné à 30 mesures et variation calculée.
    let mut reduced = hosts.clone();
    reduced[2]["status"] = json!("OK");
    for step in 0..34 {
        let slice = if step % 2 == 0 { &hosts } else { &reduced };
        run_mem(&mut s, json!({"op":"deskProbeRun","key":"0"}), slice).unwrap();
    }
    assert_eq!(list(&s.desk.doc["probes"][0], "history").len(), 30);

    // Pont Supervision et 5 formats d’export strictement sans identifiants de postes ni comptes.
    let bridge = supervision::bridge(&s.desk.doc);
    let deck = supervision::probes_deck(&s.desk.doc).unwrap();
    assert_eq!(bridge["probes"].as_array().unwrap().len(), 2);
    assert_eq!(bridge["probes"][0]["samples"], 30);
    let html_export =
        String::from_utf8(crate::presentation_export::build("html", &deck).unwrap()).unwrap();
    let csv_export =
        String::from_utf8(crate::presentation_export::build("csv", &deck).unwrap()).unwrap();
    assert!(crate::presentation_export::build("pdf", &deck)
        .unwrap()
        .starts_with(b"%PDF-"));
    assert!(crate::presentation_export::build("pptx", &deck)
        .unwrap()
        .starts_with(b"PK"));
    assert!(crate::presentation_export::build("xlsx", &deck)
        .unwrap()
        .starts_with(b"PK"));
    let bridge_str = bridge.to_string();
    let deck_str = deck.to_string();
    for secret in [
        "POSTE-ALPHA",
        "POSTE-BETA",
        "POSTE-GAMMA",
        "POSTE-ORPHELIN",
        "poste-alpha.example.invalid",
        "compte-secret",
        "autre-secret",
        "Personne-AD",
        "compte-ad",
        "00000000-0000-4000-8000",
        "DC=example",
        "DC=wxdemo",
        U,
        C,
    ] {
        assert!(!bridge_str.contains(secret), "fuite bridge sonde: {secret}");
        assert!(!deck_str.contains(secret), "fuite deck sonde: {secret}");
        assert!(!html_export.contains(secret), "fuite html sonde: {secret}");
        assert!(!csv_export.contains(secret), "fuite csv sonde: {secret}");
    }

    // Suppression avec aperçu/confirmation.
    run_mem(&mut s, json!({"op":"deskProbeDelete","key":"0"}), &hosts).unwrap();
    run_mem(&mut s, json!({"op":"deskProbeDeleteApply"}), &hosts).unwrap();
    assert_eq!(list(&s.desk.doc, "probes").len(), 1);

    for fam in ["snapshots", "probes"] {
        clear_family(&mut s, fam);
    }
}

#[test]
fn supervision_and_probe_switches_policy_freshness_and_purges_are_independent() {
    for op in [
        "deskSupervision",
        "deskWidgetCreate",
        "deskWidgetApply",
        "deskWidgetRefresh",
        "deskWidgetRefreshAll",
        "deskWidgetDelete",
        "deskWidgetDeleteApply",
        "deskWidgetOpen",
        "deskWidgetExport",
    ] {
        assert!(handles(op), "{op}");
        assert!(blocked(op, |k| k == "adSupervision"), "{op}");
        assert!(blocked(op, |k| k == "adDesk"), "{op}");
        assert!(blocked(op, |k| k == "ldapSearch"), "{op}");
        assert!(!blocked(op, |k| k == "adProbes"), "{op}");
        assert!(!blocked(op, |k| k == "adTicket"), "{op}");
        assert!(!blocked(op, |_| false), "{op}");
    }
    for op in [
        "deskProbes",
        "deskProbeCreate",
        "deskProbePreset",
        "deskProbeApply",
        "deskProbeRun",
        "deskProbeRunAll",
        "deskProbeDelete",
        "deskProbeDeleteApply",
        "deskProbeExport",
    ] {
        assert!(handles(op), "{op}");
        assert!(blocked(op, |k| k == "adProbes"), "{op}");
        assert!(blocked(op, |k| k == "adDesk"), "{op}");
        assert!(!blocked(op, |k| k == "ldapSearch"), "{op}");
        assert!(!blocked(op, |k| k == "adSupervision"), "{op}");
        assert!(!blocked(op, |k| k == "adTicket"), "{op}");
        assert!(!blocked(op, |_| false), "{op}");
    }

    let mut s = State::default();
    for fam in ["templates", "adWidgets", "probes", "measurements"] {
        clear_family(&mut s, fam);
    }
    run(&mut s, "deskSettings");
    // Fraîcheur par famille dans deskPolicy + rétrocompatibilité sans les nouveaux champs.
    assert!(local(
        &mut s,
        json!({"op":"deskPolicy","hours":"24","batch":"5","start":"0","end":"24","widgetMinutes":"2","probeMinutes":"60"})
    )
    .is_err());
    local(
        &mut s,
        json!({"op":"deskPolicy","hours":"12","batch":"4","start":"6","end":"22","widgetMinutes":"90","probeMinutes":"180"}),
    )
    .unwrap();
    assert_eq!(s.desk.doc["policy"]["widgetMinutes"], 90);
    assert_eq!(s.desk.doc["policy"]["probeMinutes"], 180);
    local(
        &mut s,
        json!({"op":"deskPolicy","hours":"18","batch":"3","start":"6","end":"22"}),
    )
    .unwrap();
    assert_eq!(s.desk.doc["policy"]["widgetMinutes"], 90);
    assert_eq!(s.desk.doc["policy"]["probeMinutes"], 180);

    // Ventilation des mesures par famille dans Entretien + purges ciblées indépendantes.
    run(&mut s, "deskLibrary");
    local(
        &mut s,
        json!({"op":"deskTemplate","title":"Test","ldap":"(name=*)"}),
    )
    .unwrap();
    run(&mut s, "deskTemplateApply");
    run(&mut s, "deskSupervision");
    local(
        &mut s,
        json!({"op":"deskWidgetCreate","template":"0","scope":"root","title":"Widget Test","metric":"total","kind":"all","chart":"number","ttl":"90"}),
    )
    .unwrap();
    run(&mut s, "deskWidgetApply");
    run(&mut s, "deskProbes");
    local(&mut s, json!({"op":"deskProbePreset","key":"0"})).unwrap();
    run(&mut s, "deskProbeApply");

    let mut d = crate::directory::Directory::default();
    let mut doc = s.desk.doc.clone();
    doc["measurements"] = json!([
        {"ms": 42, "ok": true, "at": now(), "family": "widget"},
        {"ms": 115, "ok": false, "at": now(), "family": "collect"}
    ]);
    let rev = s.desk.rev.unwrap();
    let saved = d
        .desk(&json!({"action":"DirectoryDesk","op":"save","expected":rev,"data":doc}))
        .unwrap();
    s.desk.rev = saved["revision"].as_u64();
    s.desk.doc = doc;
    let settings_view = run(&mut s, "deskSettings");
    let html = field(&settings_view, "html");
    assert!(html.contains("Widgets de supervision AD"));
    assert!(html.contains("Collecte individuelle"));

    // Purge ciblée de adWidgets : laisse templates et probes intacts.
    local(&mut s, json!({"op":"deskPurge","family":"adWidgets"})).unwrap();
    run(&mut s, "deskPurgeApply");
    assert!(s.desk.doc["adWidgets"].is_null());
    assert_eq!(list(&s.desk.doc, "probes").len(), 1);
    assert_eq!(list(&s.desk.doc, "templates").len(), 1);

    // Purge ciblée de probes : laisse templates intact.
    local(&mut s, json!({"op":"deskPurge","family":"probes"})).unwrap();
    run(&mut s, "deskPurgeApply");
    assert!(s.desk.doc["probes"].is_null());
    assert_eq!(list(&s.desk.doc, "templates").len(), 1);

    for fam in ["templates", "measurements"] {
        clear_family(&mut s, fam);
    }
    local(
        &mut s,
        json!({"op":"deskPolicy","hours":"24","batch":"5","start":"0","end":"24","widgetMinutes":"60","probeMinutes":"60"}),
    )
    .unwrap();
}

#[test]
fn saved_dashboard_is_local_scoped_and_honors_feature_switches() {
    let mut directory = crate::directory::Directory::default();
    let mut s = State::default();
    run(&mut s, "desk");
    let doc = json!({
        "adWidgets":[{"id":"adw-1","title":"Bilan","ldap":"(name=Exclu)","base":"OU=Exclu"}],
        "probes":[{"id":"probe-1","title":"Totaux"}],
        "ticket":[{"text":"Exclu"}]
    });
    let mut query = |q: &Value| directory.desk(q);
    store(&mut query, s.desk.rev.unwrap(), &doc).unwrap();
    let loaded = saved_metrics(&mut directory, &json!([])).unwrap();
    assert_eq!(loaded["adWidgets"][0]["id"], "adw-1");
    assert_eq!(loaded["probes"][0]["id"], "probe-1");
    assert!(!loaded.to_string().contains("Exclu"));
    for k in ["adDesk", "Annuaire", "Supervision"] {
        assert!(saved_metrics(&mut directory, &json!([k])).is_none());
    }
    for k in ["adSupervision", "ldapSearch"] {
        let v = saved_metrics(&mut directory, &json!([k])).unwrap();
        assert_eq!(v["adWidgets"], json!([]));
        assert_eq!(v["probes"][0]["id"], "probe-1");
    }
    assert_eq!(
        saved_metrics(&mut directory, &json!(["adProbes"])).unwrap()["probes"],
        json!([])
    );
}

#[test]
fn refresh_from_board_checks_switches_and_uses_only_saved_queries() {
    let mut s = State::default();
    for key in [
        "Annuaire",
        "Supervision",
        "adDesk",
        "ldapSearch",
        "adSupervision",
    ] {
        assert!(s
            .refresh_metrics("widgets", &[], |k| k == key, &mut |_| panic!(
                "Lecture interdite"
            ))
            .is_err());
    }
    run(&mut s, "deskLibrary");
    local(
        &mut s,
        json!({"op":"deskTemplate","title":"Utilisateurs","ldap":"(name=Test*)"}),
    )
    .unwrap();
    run(&mut s, "deskTemplateApply");
    run(&mut s, "deskSupervision");
    local(&mut s,json!({"op":"deskWidgetCreate","template":"0","scope":"root","title":"Démo","metric":"alerts","kind":"user","chart":"bar","ttl":"60"})).unwrap();
    run(&mut s, "deskWidgetApply");
    let mut dir = crate::directory::Directory::default();
    let mut reads = 0;
    for _ in 0..2 {
        let v = s
            .refresh_metrics("widgets", &[], |_| false, &mut |q| {
                if q["action"] == "DirectoryDesk" {
                    return dir.desk(q);
                }
                assert_eq!(q["op"], "list");
                assert_eq!(q["ldap"], "(name=Test*)");
                reads += 1;
                Ok(json!({"op":"list","rows":[]}))
            })
            .unwrap();
        assert_eq!(v["supervisionBridge"]["adWidgets"][0]["title"], "Démo");
        assert!(!v.to_string().contains("(name=Test*)"));
    }
    assert_eq!(reads, 1);
}

#[test]
fn followed_library_reloads_on_open_checks_both_revisions_and_stays_private() {
    let dir = std::env::temp_dir().join(format!(
        "wx-follow-test-{}-{}",
        std::process::id(),
        OffsetDateTime::now_utc().unix_timestamp_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("no-private-name.json");
    let file = |v: u64| {
        bundle::export(
            &json!({"templates":[{"name":"Liste", "ldap":format!("(name=Test{v}*)"),"v":v}]}),
        )
        .unwrap()
    };
    std::fs::write(&path, file(1)).unwrap();
    let mut s = State::default();
    s.desk.source = Some(distribution::Source::select(path.clone()));
    let ui = run(&mut s, "deskLibrary");
    assert!(field(&ui, "html").contains("deskBundleFollowApply"));
    assert!(!ui.to_string().contains("no-private-name"));
    run(&mut s, "deskCancel");
    assert!(s.desk.doc["templates"].is_null());
    run(&mut s, "deskBundleCheck");
    std::fs::write(&path, file(2)).unwrap();
    assert!(local(&mut s, json!({"op":"deskBundleFollowApply"}))
        .unwrap_err()
        .contains("changé"));
    assert!(s.desk.doc["templates"].is_null());
    run(&mut s, "deskLibrary");
    run(&mut s, "deskBundleFollowApply");
    assert_eq!(s.desk.doc["templates"][0]["v"], 2);
    assert!(!s.desk.doc.to_string().contains("no-private-name"));
    assert!(field(&run(&mut s, "deskLibrary"), "html").contains("Fichier partagé inchangé"));
    assert!(s.desk.pending.is_none());
    std::fs::write(&path, file(3)).unwrap();
    run(&mut s, "deskLibrary");
    assert!(s.desk.pending.is_some());
    let mut other = State::default();
    run(&mut other, "deskLibrary");
    local(
        &mut other,
        json!({"op":"deskTemplate","title":"Autre","ldap":"(name=Autre*)"}),
    )
    .unwrap();
    run(&mut other, "deskTemplateApply");
    assert!(local(&mut s, json!({"op":"deskBundleFollowApply"})).is_err());
    run(&mut s, "deskLibrary");
    run(&mut s, "deskCancel");
    std::fs::remove_file(&path).unwrap();
    let offline = run(&mut s, "deskLibrary");
    assert!(field(&offline, "html").contains("indisponible"));
    assert_eq!(s.desk.doc["templates"][0]["name"], "Autre");
    run(&mut s, "deskBundleStop");
    assert!(s.desk.source.is_none());
    assert!(!field(&run(&mut s, "deskLibrary"), "html").contains("indisponible"));
    std::fs::remove_dir(&dir).unwrap();
}
