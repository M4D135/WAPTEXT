use super::*;

fn user(i: usize) -> Value {
    let name = format!("exemple-{i:03}");
    json!({"kind":"user", "id":format!("aaaaaaaa-1111-4333-8444-{i:012}"),
        "dn":format!("CN={name},{}", crate::enterprise::active().scope),
        "account":name,"name":name,"enabled":false,"flags":514,
        "locked":true,"lockout":"134000000000000000"})
}

fn read(s: &mut State, op: &str, rows: &[Value]) -> Value {
    s.run(&json!({"op":op,"kind":"user"}), &[], &[], &mut |q| {
        assert_eq!(q["action"], "DirectoryBrowse");
        assert_eq!(q["op"], "list");
        Ok(json!({"op":"list","rows":rows}))
    })
    .unwrap()
}

fn local(s: &mut State, input: Value) -> Data {
    s.run(&input, &[], &[], &mut |_| {
        panic!("Lecture ou modification inattendue")
    })
}

fn run(s: &mut State, op: &str) -> Value {
    local(s, json!({"op":op})).unwrap()
}

/// Cocher les premières lignes, comme la case d’en-tête du tableau.
fn pick(s: &mut State, n: usize) -> Data {
    let keys: Vec<_> = (0..n).map(|i| i.to_string()).collect();
    local(s, json!({"op":"adPick","key":format!("+{}", keys.join(","))}))
}

fn review(s: &mut State, row: &Value) -> Value {
    s.run(&json!({"op":"adReviewNext"}), &[], &[], &mut |q| {
        assert_eq!(q["action"], "DirectoryBrowse");
        assert_eq!(q["op"], "detail");
        assert_eq!(q["id"], row["id"]);
        Ok(json!({"op":"detail","rows":[row]}))
    })
    .unwrap()
}

#[test]
fn bounded_page_filter_export_and_refresh_keep_guids_only() {
    let mut s = State::default();
    let mut rows: Vec<_> = (0..=LIMIT).map(user).collect();
    let html = read(&mut s, "list", &rows);
    assert!(field(&html, "html").contains("Verrouillés · 101"));
    pick(&mut s, SIZE).unwrap();
    assert_eq!(s.selection.len(), SIZE);
    // Au-delà de la limite, ou avec une ligne absente de l’écran, rien ne change.
    assert!(pick(&mut s, LIMIT + 1).is_err());
    for key in ["101", "+0,101", "-0,101", "+", "", "+0,0x1", "+-1"] {
        assert!(local(&mut s, json!({"op":"adPick","key":key})).is_err(), "{key}");
    }
    assert_eq!(s.selection.len(), SIZE);
    local(&mut s, json!({"op":"adPick","key":"-0,1"})).unwrap();
    assert_eq!(s.selection.len(), SIZE - 2);
    // Cocher deux fois la même ligne ne la décoche pas.
    local(&mut s, json!({"op":"adPick","key":"+0,1,2"})).unwrap();
    assert_eq!(s.selection.len(), SIZE);
    local(&mut s, json!({"op":"adPick","key":"41"})).unwrap();
    let filtered = local(&mut s, json!({"op":"filter","filter":"exemple-041"})).unwrap();
    assert!(field(&filtered, "html").contains("40 hors filtre"));
    // Un objet lu mais écarté par le filtre ne se coche pas.
    assert!(local(&mut s, json!({"op":"adPick","key":"+0"})).is_err());
    assert!(field(&run(&mut s, "adSaveSelection"), "export").contains("exemple-023"));
    assert!(!field(&run(&mut s, "saveList"), "export").contains("exemple-023"));
    run(&mut s, "filter");
    run(&mut s, "adOnly");
    assert_eq!(
        field(&run(&mut s, "saveList"), "export").lines().count(),
        2 + SIZE + 1
    );
    rows[41]["id"] = json!(field(&rows[41], "id").to_ascii_uppercase());
    rows[1]["name"] = json!("Renommé");
    rows[3]["id"] = json!("bbbbbbbb-1111-4333-8444-000000000003");
    rows.reverse();
    read(&mut s, "refresh", &rows);
    assert!(s.selection.only());
    assert_eq!(s.selection.len(), SIZE);
    let export = run(&mut s, "adSaveSelection");
    let text = field(&export, "export");
    assert!(text.contains("Renommé") && text.contains("exemple-041"));
    assert!(!text.contains("exemple-003"));
    read(&mut s, "list", &rows);
    assert_eq!(s.selection.len(), 0);
    assert!(!s.selection.only());
}

#[test]
fn series_requires_a_fresh_native_target_and_one_confirmation_per_account() {
    let mut s = State::default();
    let rows = [user(1), user(2), user(3)];
    read(&mut s, "list", &rows);
    pick(&mut s, rows.len()).unwrap();
    let before = run(&mut s, "adPlanUnlock");
    assert!(!field(&before, "html").contains("accountUnlock"));
    let action = json!({"op":"accountUnlock"});
    assert!(s.recovery_request(&action).is_err());
    let ready = review(&mut s, &rows[0]);
    assert!(field(&ready, "html").contains("accountUnlock"));
    assert!(s.recovery_request(&json!({"op":"accountEnable"})).is_err());
    assert!(s
        .recovery_request(&json!({"op":"accountUnlock","key":"1"}))
        .is_err());
    assert!(local(&mut s, json!({"op":"peek","key":"1"})).is_err());
    assert!(local(&mut s, json!({"op":"adReviewNext"})).is_err());
    let expected = s.recovery_request(&action).unwrap();
    assert_eq!(expected["object"]["id"], rows[0]["id"]);
    let mut calls = 0;
    let result = s
        .run(&action, &[], &[], &mut |q| {
            calls += 1;
            if calls == 1 {
                assert_eq!(q, &expected);
                return Ok(json!({"verified":true,"message":"Vérifié"}));
            }
            assert_eq!(q["op"], "detail");
            assert_eq!(q["id"], rows[0]["id"]);
            let mut after = rows[0].clone();
            after["locked"] = json!(false);
            after["lockout"] = json!("0");
            Ok(json!({"op":"detail","rows":[after]}))
        })
        .unwrap();
    assert_eq!(calls, 2);
    assert_eq!(result["verified"], true);
    assert!(s.recovery_request(&action).is_err());
    review(&mut s, &rows[1]);
    run(&mut s, "adSkip");
    assert!(s.recovery_request(&action).is_err());
    review(&mut s, &rows[2]);
    run(&mut s, "adStop");
    assert!(s.recovery_request(&action).is_err());
    let export = run(&mut s, "adSaveSeries");
    let text = field(&export, "export");
    assert!(
        text.contains("Modification vérifiée")
            && text.contains("Passé sans modification")
            && text.contains("Arrêté avant exécution")
    );
    assert!(!text.contains("1340000000"));
    run(&mut s, "adDismiss");
    assert!(s.current().unwrap().past);
    assert!(local(&mut s, json!({"op":"adPlanUnlock"})).is_err());
}

#[test]
fn refused_changed_skipped_and_uncertain_are_distinct_and_never_automatically_retried() {
    let mut s = State::default();
    let mut rows: Vec<_> = (0..6).map(user).collect();
    rows[5]["enabled"] = json!(true);
    read(&mut s, "list", &rows);
    pick(&mut s, rows.len()).unwrap();
    run(&mut s, "adPlanEnable");
    let mut changed = rows[0].clone();
    changed["account"] = json!("autre");
    review(&mut s, &changed);
    let action = json!({"op":"accountEnable"});
    assert!(s.recovery_request(&action).is_err());
    s.run(&json!({"op":"adReviewNext"}), &[], &[], &mut |_| {
        Err("Lecture interrompue".into())
    })
    .unwrap();
    review(&mut s, &rows[2]);
    s.run(&action, &[], &[], &mut |q| {
        assert_eq!(q["object"]["id"], rows[2]["id"]);
        Ok(json!({"verified":false,"refused":true,"message":"Accès refusé"}))
    })
    .unwrap();
    review(&mut s, &rows[3]);
    s.run(&action, &[], &[], &mut |q| {
        assert_eq!(q["object"]["id"], rows[3]["id"]);
        Err("Interruption simulée".into())
    })
    .unwrap();
    assert!(local(&mut s, json!({"op":"adReviewNext"})).is_err());
    assert!(s.recovery_request(&action).is_err());
    let export = run(&mut s, "adSaveSeries");
    for state in [
        Step::Changed,
        Step::ReadError,
        Step::Refused,
        Step::Uncertain,
        Step::Stopped,
        Step::Excluded,
    ] {
        assert!(field(&export, "export").contains(state.label()));
    }
}

#[test]
fn column_views_persist_only_whitelisted_masks_and_preserve_other_types() {
    let mut s = State::default();
    read(&mut s, "list", &[user(1)]);
    assert!(local(&mut s, json!({"op":"adColumnsSave","account":"exemple"})).is_err());
    let mut writes = 0;
    let saved = s
        .run(
            &json!({"op":"adColumnsSave","c2":"1","c64":"1"}),
            &[],
            &[],
            &mut |q| {
                assert_eq!(q["action"], "DirectoryDesk");
                if q["op"] == "load" {
                    return Ok(json!({"revision":4,"data":{"columns":{"group":5}}}));
                }
                writes += 1;
                assert_eq!(q["expected"], 4);
                assert_eq!(q["data"], json!({"columns":{"group":5,"user":66}}));
                Ok(json!({"revision":5}))
            },
        )
        .unwrap();
    assert_eq!(writes, 1);
    let titles = |v: &Value| feuille::sheets(field(v, "html"))[0]["columns"].to_string();
    assert!(titles(&saved).contains("Connexion AD estimée") && !titles(&saved).contains("État"));
    let loaded = s
        .run(&json!({"op":"adColumnsLoad"}), &[], &[], &mut |q| {
            assert_eq!(q["op"], "load");
            Ok(json!({"revision":5,"data":{"columns":{"user":4}}}))
        })
        .unwrap();
    assert!(!titles(&loaded).contains("Connexion AD estimée") && titles(&loaded).contains("État"));
}

#[test]
fn named_columns_are_local_scoped_recoverable_and_check_the_displayed_version() {
    let mut document =
        json!({"revision":4,"data":{"columns":{"group":2,"user":4},"ticket":[{"note":"Test"}]}});
    let mut action = |s: &mut State, input: Value| {
        s.run(&input, &[], &[], &mut |q| {
            assert_eq!(q["action"], "DirectoryDesk");
            if q["op"] == "save" {
                assert_eq!(q["expected"], document["revision"]);
                assert_eq!(q["data"]["ticket"], document["data"]["ticket"]);
                assert!(!q["data"].to_string().contains("exemple-001"));
                document =
                    json!({"revision":document["revision"].as_u64().unwrap() + 1,"data":q["data"]});
            } else {
                assert_eq!(q["op"], "load");
            }
            Ok(document.clone())
        })
    };
    let mut a = State::default();
    let mut b = State::default();
    for s in [&mut a, &mut b] {
        read(s, "list", &[user(1)]);
    }
    let load = json!({"op":"adColumnsLoad"});
    let use_first = json!({"op":"adColumnsUse","key":"0"});
    let delete = json!({"op":"adColumnsDelete","key":"0"});
    let restore = json!({"op":"adColumnsRestore"});
    let save = |title: &str| json!({"op":"adColumnsSave","title":title,"c2":"1","c64":"1"});
    let saved = action(&mut a, save("  Activité  ")).unwrap();
    assert!(field(&saved, "html").contains(">Activité</button>"));
    assert_eq!(a.columns["user"], 66);
    assert_eq!(a.columns["group"], 2);
    assert!(action(&mut b, delete.clone()).is_err());
    action(&mut b, load.clone()).unwrap();
    assert!(action(&mut b, save("ACTIVITE")).is_err());
    let saved = action(
        &mut b,
        json!({"op":"adColumnsSave","title":"<Test>","c8":"1"}),
    )
    .unwrap();
    assert!(field(&saved, "html").contains("&lt;Test&gt;"));
    assert_eq!(b.columns["user"], 8);
    assert!(action(&mut a, delete.clone()).is_err());
    assert!(action(&mut a, use_first.clone()).is_err());
    action(&mut a, load.clone()).unwrap();
    let deleted = action(&mut a, delete.clone()).unwrap();
    assert!(field(&deleted, "html").contains("Rétablir « &lt;Test&gt; »"));
    action(&mut a, use_first.clone()).unwrap();
    assert_eq!(a.columns["user"], 66);
    assert!(action(&mut b, restore.clone()).is_err());
    action(&mut b, load.clone()).unwrap();
    action(&mut b, restore.clone()).unwrap();
    assert!(action(&mut b, restore.clone()).is_err());
    action(&mut b, use_first).unwrap();
    assert_eq!(b.columns["user"], 8);
    for _ in 0..2 {
        action(&mut b, delete.clone()).unwrap();
    }
    action(&mut b, restore).unwrap();
    let gallery = &b.columns["views"]["user"]["items"];
    assert_eq!(gallery.as_array().unwrap().len(), 1);
    assert_eq!(gallery[0]["title"], "Activité");
    b.history[b.position.unwrap()].filter.facet = "group".into();
    let group = action(&mut b, load).unwrap();
    assert!(!field(&group, "html").contains(">Activité</button>"));
    action(
        &mut b,
        json!({"op":"adColumnsSave","title":"Activité","c32":"1"}),
    )
    .unwrap();
    assert_eq!(b.columns["group"], 32);
    assert_eq!(b.columns["user"], 8);
    action(&mut a, json!({"op":"adColumnsLoad"})).unwrap();
    for i in 1..20 {
        action(&mut a, save(&format!("Vue {i}"))).unwrap();
    }
    assert!(action(&mut a, save("Vue excédentaire")).is_err());
    assert_eq!(
        a.columns["views"]["user"]["items"]
            .as_array()
            .unwrap()
            .len(),
        20
    );
}

#[test]
fn named_columns_validate_titles_and_commands_before_touching_storage() {
    let mut s = State::default();
    read(&mut s, "list", &[user(1)]);
    for input in [
        json!({"op":"adColumnsSave","title":"X\nY"}),
        json!({"op":"adColumnsSave","title":"X".repeat(49)}),
        json!({"op":"adColumnsSave","title":true}),
        json!({"op":"adColumnsSave","title":"X","mask":12}),
        json!({"op":"adColumnsDelete","key":"-1"}),
        json!({"op":"adColumnsUse","key":"0","mask":1}),
        json!({"op":"adColumnsRestore","key":"0"}),
    ] {
        assert!(local(&mut s, input).is_err());
    }
}

fn enabled_user(i: usize) -> Value {
    let mut row = user(i);
    row["enabled"] = json!(true);
    row["flags"] = json!(512);
    row["mustChange"] = json!(false);
    row["pwdNever"] = json!(false);
    row["accountExpiry"] = json!("future");
    row
}

fn prepare_current(state: &mut State, row: &Value, operation: &str) -> Value {
    let mut calls = 0;
    let response = state.run(&json!({"op":"adReviewNext"}),&[], &[], &mut |q| {
        calls += 1;
        if calls==1 {
            assert_eq!(q["op"], "detail");
            assert_eq!(q["id"],row["id"]);
            return Ok(json!({"op":"detail","rows":[row]}))
        }
        assert_eq!(q["action"],"DirectoryEditInspect");
        assert_eq!(q["operation"],operation);
        let before = if operation=="accountDisable" {"512"} else {"134000000000000000"};
        Ok(json!({"id":row["id"],"stamp":"bbbbbbbb-1111-4333-8444-000000000001:42","before":before,"link":"","linkedId":""}))
    }).unwrap();
    assert_eq!(calls, 2);
    response
}

#[test]
fn three_edit_series_freeze_the_intention_and_review_each_identity_independently() {
    for (form, operation) in [
        (json!({"op":"adPlanDisable"}), "accountDisable"),
        (
            json!({"op":"adPlanExpiry","value":"","clear":"1"}),
            "accountExpiry",
        ),
        (
            json!({"op":"adPlanExpiry","value":"2098-01-01"}),
            "accountExpiry",
        ),
        (json!({"op":"adPlanForceChange"}), "accountForceChange"),
    ] {
        let mut state = State::default();
        let rows = [enabled_user(0), enabled_user(1), user(2)];
        read(&mut state, "list", &rows);
        let options = pick(&mut state, rows.len()).unwrap();
        assert!(field(&options, "html").contains(field(&form, "op")));
        local(&mut state, form.clone()).unwrap();
        assert_eq!(state.series_feature(), Some(operation));
        let action = json!({"op":operation});
        assert!(state.recovery_request(&action).is_err());
        let preview = prepare_current(&mut state, &rows[0], operation);
        assert!(field(&preview, "html").contains(operation));
        let expected = state.recovery_request(&action).unwrap();
        assert_eq!(expected["object"]["id"], rows[0]["id"]);
        assert_eq!(expected["value"], field(&form, "value"));
        assert_eq!(expected["clear"], form["clear"] == "1");
        assert!(state
            .recovery_request(&json!({"op":operation,"value":"2098-02-01"}))
            .is_err());
        run(&mut state, "adSaveSeries");
        assert_eq!(expected, state.recovery_request(&action).unwrap());
        let mut changed = rows[0].clone();
        match operation {
            "accountDisable" => {
                changed["enabled"] = json!(false);
                changed["flags"] = json!(514);
            }
            "accountForceChange" => changed["mustChange"] = json!(true),
            _ if form["clear"] == "1" => changed["accountExpiry"] = json!("never"),
            _ => changed["accountUntil"] = json!("02/01/2098 à 00 h 00 UTC"),
        }
        let mut calls = 0;
        let result = state
            .run(&action, &[], &[], &mut |q| {
                calls += 1;
                if calls == 1 {
                    assert_eq!(q, &expected);
                    Ok(json!({"id":changed["id"],"verified":true,"message":"Vérifié"}))
                } else {
                    assert_eq!(q["op"], "detail");
                    Ok(json!({"op":"detail","rows":[changed]}))
                }
            })
            .unwrap();
        assert_eq!(calls, 2);
        assert_eq!(result["verified"], true);
        assert!(state.recovery_request(&action).is_err());
        prepare_current(&mut state, &rows[1], operation);
        run(&mut state, "adStop");
        assert!(state.recovery_request(&action).is_err());
        run(&mut state, "adResumeSeries");
        assert!(state.recovery_request(&action).is_err());
        prepare_current(&mut state, &rows[1], operation);
        assert_eq!(
            state.recovery_request(&action).unwrap()["object"]["id"],
            rows[1]["id"]
        );
        run(&mut state, "adSkip");
        let report = run(&mut state, "adSaveSeries");
        for label in [Step::Verified, Step::Skipped, Step::Excluded] {
            assert!(field(&report, "export").contains(label.label()));
        }
        assert!(local(&mut state, json!({"op":"adResumeSeries"})).is_err());
    }
}

#[test]
fn invalid_or_ambiguous_series_never_start_or_resume() {
    let mut state = State::default();
    let rows = [enabled_user(0), enabled_user(1)];
    read(&mut state, "list", &rows);
    pick(&mut state, rows.len()).unwrap();
    for form in [
        json!({"op":"adPlanExpiry","value":""}),
        json!({"op":"adPlanExpiry","value":"2000-01-01"}),
        json!({"op":"adPlanExpiry","value":"2099-02-29"}),
        json!({"op":"adPlanExpiry","value":"2099-01-01","clear":"1"}),
        json!({"op":"adPlanExpiry","value":"","clear":"0"}),
        json!({"op":"adPlanExpiry","value":"","clear":"1","account":"exemple"}),
        json!({"op":"adPlanDisable","key":"1"}),
        json!({"op":"adPlanForceChange","value":"1"}),
    ] {
        assert!(local(&mut state, form).is_err());
        assert!(!state.selection.in_series());
    }
    run(&mut state, "adPlanDisable");
    // Une fiche demandée d’un autre écran ne remplace pas la série en cours.
    let elsewhere = json!({"op":"openObject","key":format!("user:{}", field(&rows[1], "id"))});
    assert_eq!(
        local(&mut state, elsewhere).unwrap_err(),
        crate::domenia::SERIES
    );
    assert!(state.selection.in_series());
    prepare_current(&mut state, &rows[0], "accountDisable");
    let result = state
        .run(&json!({"op":"accountDisable"}), &[], &[], &mut |q| {
            if q["action"] == "DirectoryEdit" {
                return Ok(json!({"verified":true,"id":rows[0]["id"],"message":"Vérifié"}));
            }
            Ok(json!({"op":"detail","rows":[rows[0]]}))
        })
        .unwrap();
    assert_eq!(result["verified"], false);
    assert!(!field(&result, "html").contains("adResumeSeries"));
    assert!(local(&mut state, json!({"op":"adResumeSeries"})).is_err());
    assert!(local(&mut state, json!({"op":"adReviewNext"})).is_err());
    assert!(state
        .recovery_request(&json!({"op":"accountDisable"}))
        .is_err());
}

#[test]
fn series_excludes_renamed_and_non_ordinary_targets_before_confirmation() {
    let mut state = State::default();
    let mut rows = [enabled_user(0), enabled_user(1), enabled_user(2)];
    rows[2]["pwdNever"] = json!(true);
    read(&mut state, "list", &rows);
    pick(&mut state, rows.len()).unwrap();
    run(&mut state, "adPlanForceChange");
    rows[0]["mustChange"] = json!(true);
    rows[1]["account"] = json!("autre");
    for row in &rows[..2] {
        review(&mut state, row);
        assert!(state
            .recovery_request(&json!({"op":"accountForceChange"}))
            .is_err());
    }
    assert!(local(&mut state, json!({"op":"adReviewNext"})).is_err());
}

#[test]
fn archived_alerts_count_only_the_last_occurrence_and_combine_with_search() {
    let mut state = State::default();
    let mut user_two = enabled_user(2);
    user_two["accountExpiry"] = json!("soon");
    read(&mut state, "list", &[user(1), user_two]);
    let mut resolved = enabled_user(1);
    resolved["locked"] = json!(false);
    read(&mut state, "list", &[resolved]);
    run(&mut state, "archive");
    let result = local(&mut state, json!({"op":"archiveFilter","column":"any"})).unwrap();
    let html = field(&result, "html");
    for text in [
        "Au moins une alerte · 1",
        "Verrouillés · 1",
        "Échéance sous 14 jours · 1",
        "Désactivés · 0",
        "exemple-002",
    ] {
        assert!(html.contains(text), "{text}");
    }
    assert!(!html.contains("exemple-001"));
    let empty = local(
        &mut state,
        json!({"op":"archiveFilter","column":"0","filter":"exemple-001"}),
    )
    .unwrap();
    assert!(field(&empty, "html").contains("Aucun objet correspondant"));
}

#[test]
fn closing_stopped_series_releases_the_feature_gate_and_requires_a_new_card() {
    let mut state = State::default();
    let row = enabled_user(0);
    read(&mut state, "list", std::slice::from_ref(&row));
    pick(&mut state, 1).unwrap();
    run(&mut state, "adPlanDisable");
    prepare_current(&mut state, &row, "accountDisable");
    let stopped = run(&mut state, "adStop");
    assert!(field(&stopped, "html").contains(r#"class="soft" data-op="adDismiss""#));
    assert!(state
        .recovery_request(&json!({"op":"accountDisable"}))
        .is_err());
    run(&mut state, "adDismiss");
    assert_eq!(state.series_feature(), None);
    let unlock = json!({"op":"accountUnlock"});
    assert!(state.recovery_request(&unlock).is_err());
    local(&mut state, json!({"op":"peek","key":"0"})).unwrap();
    state
        .run(&json!({"op":"detail"}), &[], &[], &mut |_| {
            Ok(json!({"op":"detail","rows":[row]}))
        })
        .unwrap();
    assert!(state.recovery_request(&unlock).is_ok());
    assert_eq!(state.series_feature(), None);
    assert!(state.edit_plan.is_none());
}

fn checkpoint(s: &mut State, op: &str) -> Data {
    let mut store = crate::directory::Directory::default();
    s.run(&json!({"op":op}), &[], &[], &mut |q| {
        assert_eq!(q["action"], "DirectoryDesk");
        store.desk(q)
    })
}
#[test]
fn crash_recovery_restores_only_unsent_identities_never_an_action() {
    let mut s = State::default();
    let mut users = [user(1), user(2), user(3)];
    read(&mut s, "list", &users);
    pick(&mut s, users.len()).unwrap();
    run(&mut s, "adPlanUnlock");
    checkpoint(&mut s, "adCheckpointStart").unwrap();
    let mut directory = crate::directory::Directory::default();
    review(&mut s, &users[0]);
    let mut called = false;
    let _ = s.run(&json!({"op":"accountUnlock"}), &[], &[], &mut |q| {
        if q["action"] == "DirectoryDesk" {
            return directory.desk(q);
        }
        assert_eq!(q["action"], "DirectoryRecover");
        let d = directory.desk(&json!({"action":"DirectoryDesk","op":"load"}))?;
        let slot = &d["data"]["remainingAccounts"];
        assert_eq!(slot["rows"].as_array().unwrap().len(), 2);
        for omitted in ["accountUnlock", "lockout", "enabled", "password", "flags"] {
            assert!(!slot.to_string().contains(omitted));
        }
        called = true;
        Err("Interruption simulée".into())
    });
    assert!(called);
    let mut second = State::default();
    users.reverse();
    read(&mut second, "list", &users);
    assert!(checkpoint(&mut second, "adCheckpointRecall").is_err());
    let preview = checkpoint(&mut second, "adCheckpointReview").unwrap();
    assert!(field(&preview, "html").contains("Rétablir seulement la sélection"));
    checkpoint(&mut second, "adCheckpointRecall").unwrap();
    assert_eq!(second.selection.len(), 2);
    assert!(!second.selection.contains(&users[2]));
    assert!(!second.selection.in_series());
    assert!(second
        .recovery_request(&json!({"op":"accountUnlock"}))
        .is_err());
    assert!(checkpoint(&mut second, "adCheckpointRecall").is_err());
    assert!(checkpoint(&mut s, "adSkip").is_err());
}
#[test]
fn checkpoint_rejects_replaced_or_missing_rows_and_concurrent_claim() {
    let mut s = State::default();
    let users = [user(1), user(2)];
    read(&mut s, "list", &users);
    pick(&mut s, users.len()).unwrap();
    run(&mut s, "adPlanEnable");
    checkpoint(&mut s, "adCheckpointStart").unwrap();
    let mut other = State::default();
    for key in ["name", "dn", "account", "id"] {
        let mut changed = users.clone();
        changed[0][key] = json!("autre");
        read(&mut other, "list", &changed);
        checkpoint(&mut other, "adCheckpointReview").unwrap();
        assert!(checkpoint(&mut other, "adCheckpointRecall").is_err());
    }
    read(&mut other, "list", &users);
    checkpoint(&mut other, "adCheckpointReview").unwrap();
    checkpoint(&mut s, "adSkip").unwrap();
    assert!(checkpoint(&mut other, "adCheckpointRecall").is_err());
    checkpoint(&mut other, "adCheckpointReview").unwrap();
    checkpoint(&mut other, "adCheckpointForget").unwrap();
    assert!(checkpoint(&mut s, "adSkip").is_err());
}
#[test]
fn an_invalidated_preview_never_removes_the_first_account() {
    let mut state = State::default();
    let rows = [enabled_user(0), enabled_user(1)];
    read(&mut state, "list", &rows);
    pick(&mut state, rows.len()).unwrap();
    run(&mut state, "adPlanDisable");
    checkpoint(&mut state, "adCheckpointStart").unwrap();
    prepare_current(&mut state, &rows[0], "accountDisable");
    state.edit_plan = None;
    assert!(state
        .run(&json!({"op":"accountDisable"}), &[], &[], &mut |_| panic!(
            "La liste devait rester intacte"
        ))
        .is_err());
    checkpoint(&mut state, "adSkip").unwrap();
    assert_eq!(
        state
            .selection
            .series
            .as_ref()
            .unwrap()
            .current()
            .unwrap()
            .0,
        1
    );
    checkpoint(&mut state, "adSkip").unwrap();
}
