use super::*;
fn no_network(_: &Value) -> Data {
    panic!("Appel d’annuaire inattendu")
}
fn local(state: &mut State, input: Value, hosts: &[Value]) -> Value {
    state.run(&input, hosts, &[], &mut no_network).unwrap()
}
fn host(num: usize, users: &str) -> Value {
    json!({"uuid":format!("u{num}"),"name":format!("pc-{num}"),"fqdn":format!("PC-{num}.example.test."),
        "user":users,"ou":"OU=Paris,DC=example,DC=test","status":"OK"})
}
fn object(num: usize) -> Value {
    json!({"kind":"computer","id":format!("obj-{num}"),"name":format!("PC-{num}"),
        "account":format!("PC-{num}$"),"dns":format!("pc-{num}.example.test"),
        "dn":format!("CN=pc-{num},OU=Paris,DC=example,DC=test"),"enabled":true})
}
fn answer(op: &str, data: &[Value]) -> Value {
    let base = if op == "tree" {
        "DC=example,DC=test"
    } else {
        "OU=Paris,DC=example,DC=test"
    };
    json!({"op":op,"base":base,"rows":data,"partial":false,"warning":""})
}
fn list(state: &mut State, data: &[Value], hosts: &[Value]) -> Value {
    state
        .run(&json!({"op":"list","kind":"all"}), hosts, &[], &mut |_| {
            Ok(answer("list", data))
        })
        .unwrap()
}
#[test]
fn an_interrupted_write_is_doubtful_only_after_a_request_left() {
    let receipt = || intervention_receipt(Err("Motif fictif.".into()));
    let _run = crate::effects::watch();
    let certain = json!({"verified":false,"refused":true,"failed":true,"message":"Motif fictif."});
    assert_eq!(receipt(), certain);
    crate::effects::sending();
    let doubt = receipt();
    assert!(doubt["refused"].is_null() && doubt["failed"].is_null());
    assert!(field(&doubt, "message").contains("Résultat à vérifier dans l’annuaire."));
    // Le serveur a répondu par un refus. Rien n’a changé.
    crate::effects::refused();
    assert_eq!(receipt(), certain);
    crate::effects::sending();
    crate::effects::confirmed();
    assert!(receipt()["refused"].is_null());
}
#[test]
fn no_implicit_directory_reads_and_scoped_tree() {
    let mut s = State::default();
    let open = local(&mut s, json!({"op":"open"}), &[]);
    assert!(field(&open, "html").contains("Charger les sous-unités"));
    let ou = "OU=Paris,DC=example,DC=test";
    let tree = s
        .run(
            &json!({"op":"tree","base":"OU=fake"}),
            &[],
            &[],
            &mut |req| {
                assert_eq!(
                    req,
                    &json!({"action":"DirectoryBrowse","op":"tree","base":""})
                );
                Ok(answer(
                    "tree",
                    &[json!({"id":"b1","name":"Paris <&>","kind":"ou","dn":ou})],
                ))
            },
        )
        .unwrap();
    assert!(field(&tree, "html").contains("Paris &lt;&amp;&gt;"));
    local(&mut s, json!({"op":"branch","key":"1"}), &[]);
    local(&mut s, json!({"op":"pin"}), &[]);
    assert!(s
        .run(
            &json!({"op":"find","kind":"user","match":"prefix","query":"x"}),
            &[],
            &[],
            &mut no_network
        )
        .is_err());
    let res=s.run(&json!({"op":"find","kind":"computer","match":"prefix","query":"Pc","recursive":"1","base":"fake","filter":"untrusted"}),&[],&[],&mut |req|{
        assert_eq!(req,&json!({"action":"DirectoryBrowse","op":"list","kind":"computer","base":ou,"query":"Pc","prefix":true,"recursive":true}));
        Ok(answer("list",&[object(2)]))
    }).unwrap();
    assert!(field(&res, "html").contains("PC-2"));
    local(&mut s, json!({"op":"branch","key":"0"}), &[]);
    assert!(s.current().is_none());
    let old = local(&mut s, json!({"op":"historyItem","key":"0"}), &[]);
    assert!(field(&old, "html").contains("Relevé de l’historique"));
    assert_eq!(s.branch, 1);
    local(&mut s, json!({"op":"clear"}), &[]);
    assert!(s.history.is_empty() && s.pins.is_empty() && s.branches.len() == 1);
    assert!(s
        .run(
            &json!({"op":"historyItem","key":"0"}),
            &[],
            &[],
            &mut no_network
        )
        .is_err());
}

#[test]
fn duplicate_names_ids_and_domain_collisions_do_not_target_a_machine() {
    let mut hosts = vec![
        host(1, ""),
        host(2, ""),
        host(3, ""),
        host(4, ""),
        host(5, ""),
        host(5, ""),
    ];
    hosts[0]["uuid"] = json!("{U2}");
    hosts[2]["fqdn"] = json!("pc-3.elsewhere.test");
    hosts[3]["ou"] = json!("OU=Other,DC=example,DC=test");
    let index = Index::new(&hosts);
    for num in [1, 2, 3, 5] {
        let l = index.link(&object(num));
        assert!(l.indices.is_empty() && l.ambiguous)
    }
    let linked = index.link(&object(4));
    assert_eq!(linked.indices, vec![3]);
    assert!(linked.mismatch);
    let mut malformed = object(4);
    malformed["dns"] = json!("127.0.0.1");
    assert!(index.link(&malformed).indices.is_empty());
    assert!(index
        .link(&json!({"kind":"group","account":"PC-4$"}))
        .indices
        .is_empty());
}

#[test]
fn relations_use_fresh_wapt_hosts_and_selected_observations() {
    let mut data = vec![
        host(1, r"WXDEMO\Ana, ana;PC-1\Local"),
        host(2, "ANA@wxdemo.local, Béa"),
        host(3, r"OTHER\Ana"),
        host(4, ""),
    ];
    let row = json!({"kind":"user","account":"ana","name":"Ana","id":"u","dn":"CN=Ana,OU=Paris,DC=example,DC=test"});
    let mut s = State::default();
    list(&mut s, &[row], &data);
    assert_eq!(
        local(&mut s, json!({"op":"focus"}), &data)["focus"],
        json!([0, 1])
    );
    data.reverse();
    assert_eq!(
        local(&mut s, json!({"op":"focus"}), &data)["focus"],
        json!([2, 3])
    );
    local(&mut s, json!({"op":"observations"}), &data);
    local(&mut s, json!({"op":"observed","key":"ana"}), &data);
    assert_eq!(
        local(&mut s, json!({"op":"focusObservations"}), &data)["focus"],
        json!([2, 3])
    );
    local(
        &mut s,
        json!({"op":"observeFilter","selection":"1","facet":"multiple"}),
        &data,
    );
    let res = s
        .run(
            &json!({"op":"focusObservations"}),
            &data,
            &[0, 2],
            &mut no_network,
        )
        .unwrap();
    assert_eq!(res["focus"], json!([2]));
    local(
        &mut s,
        json!({"op":"observeFilter","filter":"bea pc-2"}),
        &data,
    );
    assert_eq!(
        local(&mut s, json!({"op":"focusObservations"}), &data)["focus"],
        json!([2])
    );
}

#[test]
fn details_recheck_identity_and_compare_only_direct_groups() {
    let a = json!({"kind":"group","id":"g","name":"Equipe A","account":"A","dn":"CN=Equipe A,OU=Paris,DC=example,DC=test","groups":["CN=X","cn=y"],"groupsPartial":true,"members":["CN=Julie"],"membersPartial":false});
    let b = json!({"kind":"user","id":"p","name":"Julie","account":"Julie","dn":"CN=Julie,OU=Paris,DC=example,DC=test","groups":["CN=Y","CN=Z"],"groupsPartial":false});
    let mut s = State::default();
    list(&mut s, &[a.clone(), b.clone()], &[]);
    local(&mut s, json!({"op":"peek","key":"0"}), &[]);
    assert!(s
        .run(&json!({"op":"detail"}), &[], &[], &mut |_| Ok(answer(
            "detail",
            std::slice::from_ref(&b)
        )))
        .is_err());
    let panel = s
        .run(&json!({"op":"detail","dn":"FAKE"}), &[], &[], &mut |q| {
            assert_eq!(q["id"], a["id"]);
            assert_eq!(q["dn"], a["dn"]);
            assert_eq!(q["kind"], "group");
            Ok(answer("detail", std::slice::from_ref(&a)))
        })
        .unwrap();
    assert!(field(&panel, "html").contains("Membres directs · 1"));
    assert!(field(&panel, "html").contains("Liste partielle"));
    local(&mut s, json!({"op":"compareA"}), &[]);
    local(&mut s, json!({"op":"peek","key":"1"}), &[]);
    s.run(&json!({"op":"detail"}), &[], &[], &mut |_| {
        Ok(answer("detail", std::slice::from_ref(&b)))
    })
    .unwrap();
    let panel = local(&mut s, json!({"op":"compareB"}), &[]);
    for title in [
        "En commun · 1",
        "Observés seulement dans A · 1",
        "Observés seulement dans B · 1",
        "Groupes partiels",
    ] {
        assert!(field(&panel, "html").contains(title))
    }
}

fn account(computer: bool) -> Value {
    let profile = crate::enterprise::active();
    if computer {
        json!({"kind":"computer","id":"11111111-2222-4333-8444-555555555555",
            "dn":format!("CN=PC-42,{}",profile.parent),"name":"PC-42","account":"PC-42$",
            "flags":4098,"enabled":false})
    } else {
        json!({"kind":"user","id":"bbbbbbbb-1111-4333-8444-aaaaaaaaaaaa",
            "dn":format!("CN=Exemple,{}",profile.scope),"name":"Exemple","account":"exemple",
            "flags":512,"enabled":true,"locked":true,"lockout":"134000000000000000"})
    }
}

fn account_panel(state: &mut State, row: &Value) -> Value {
    let panel = list(state, std::slice::from_ref(row), &[]);
    let preview = local(state, json!({"op":"peek","key":"0"}), &[]);
    for view in [&panel, &preview] {
        assert!(!field(view, "html").contains("Délégations du compte"));
    }
    for action in ["accountEnable", "accountUnlock"] {
        assert!(!field(&panel, "html").contains(action));
        assert!(!field(&preview, "html").contains(action));
        assert!(state.recovery_request(&json!({"op":action})).is_err());
    }
    state
        .run(&json!({"op":"detail"}), &[], &[], &mut |q| {
            assert_eq!(q["op"], "detail");
            Ok(answer("detail", std::slice::from_ref(row)))
        })
        .unwrap()
}

#[test]
fn delegation_is_informative_only_and_never_part_of_a_recovery_request() {
    for computer in [false, true] {
        for (hint, word) in [
            (Value::Null, "inconnue"),
            (json!(true), "indiquée"),
            (json!(false), "non indiquée"),
        ] {
            let mut state = State::default();
            let mut row = account(computer);
            row["delegation"] = json!({"enable":hint,"unlock":hint});
            let panel = account_panel(&mut state, &row);
            let html = field(&panel, "html");
            assert!(html.contains(&format!(
                "Réactivation (userAccountControl) · écriture {word}"
            )));
            assert_eq!(html.contains("Déverrouillage (lockoutTime)"), !computer);
            let op = if computer {
                "accountEnable"
            } else {
                "accountUnlock"
            };
            assert!(html.contains(op));
            let request = state.recovery_request(&json!({"op":op})).unwrap();
            let mut reference = State::default();
            account_panel(&mut reference, &account(computer));
            assert_eq!(
                request,
                reference.recovery_request(&json!({"op":op})).unwrap()
            );
            assert!(request["object"].get("delegation").is_none());
        }
    }
}

#[test]
fn direct_groups_compare_distinct_accounts_by_full_dn_on_the_open_sheet() {
    for computer in [false, true] {
        let mut state = State::default();
        let mut first = account(computer);
        first["groups"] = json!([
            "CN=Équipe,OU=Nord,DC=example,DC=test",
            "CN=Accès,OU=Sites,DC=example,DC=test",
            "CN=ACCÈS,OU=Sites,DC=example,DC=test"
        ]);
        first["groupsPartial"] = json!(false);
        first["members"] = json!(["CN=Indirect"]);
        let pick = json!({"op":"compareA"});
        assert!(state.run(&pick, &[], &[], &mut no_network).is_err());
        account_panel(&mut state, &first);
        assert!(state
            .run(
                &json!({"op":"compareA","dn":"CN=Autre"}),
                &[],
                &[],
                &mut no_network
            )
            .is_err());
        let chosen = local(&mut state, pick, &[]);
        assert!(!field(&chosen, "html").contains("En commun ·"));
        let stored = state.pair[0].as_ref().unwrap();
        for key in ["members", "lockout", "enabled", "account", "flags"] {
            assert!(stored.get(key).is_none());
        }
        let mut second = first.clone();
        second["name"] = json!("Autre");
        second["account"] = json!(if computer { "Autre$" } else { "autre" });
        second["dn"] = json!(format!(
            "CN=Autre,{}",
            field(&first, "dn").split_once(',').unwrap().1
        ));
        let moved = account_panel(&mut state, &second);
        assert!(!field(&moved, "html").contains("En commun ·"));
        second["id"] = json!("11111111-2222-4333-8444-666666666666");
        second["groups"] = json!([
            "CN=Équipe,OU=Sud,DC=example,DC=test",
            "cn=accès,ou=sites,dc=example,dc=test"
        ]);
        let detail = account_panel(&mut state, &second);
        let html = field(&detail, "html");
        for text in [
            "<details><summary>Comparer les groupes directs · Référence A",
            "En commun · 1",
            "Observés seulement dans A · 1",
            "Observés seulement dans B · 1",
            "CN=Équipe,OU=Nord",
            "CN=Équipe,OU=Sud",
        ] {
            assert!(html.contains(text), "{text}");
        }
        assert!(!html.contains("CN=Indirect") && state.pair[1].is_none());
        assert!(detail.get("focus").is_none());
        second["groups"] = first["groups"].clone();
        second["groupsPartial"] = json!(true);
        let partial = account_panel(&mut state, &second);
        assert!(field(&partial, "html").contains("Groupes partiels ou indisponibles pour B"));
        assert!(!field(&partial, "html").contains("Aucun écart"));
        let removed = local(&mut state, json!({"op":"forgetA"}), &[]);
        assert!(!field(&removed, "html").contains("En commun ·"));
    }
}

#[test]
fn forgetting_the_session_discards_the_group_reference() {
    use crate::studio::Studio;
    for forget in [Studio::forget as fn(&mut Studio), Studio::change_context] {
        discards_the_group_reference(forget);
    }
}
fn discards_the_group_reference(forget: fn(&mut crate::studio::Studio)) {
    let mut studio = crate::studio::Studio::default();
    let req = |form: Value| json!({"module":"Annuaire","revision":4,"selected":[],"form":form});
    let row = account(false);
    for form in [
        json!({"op":"list","kind":"all"}),
        json!({"op":"peek","key":"0"}),
        json!({"op":"detail"}),
        json!({"op":"compareA"}),
    ] {
        studio
            .run(&req(form), &[], 4, &mut |q| {
                assert!(matches!(field(q, "op"), "list" | "detail"));
                Ok(answer(field(q, "op"), std::slice::from_ref(&row)))
            })
            .unwrap();
    }
    let show = req(json!({"op":"comparison"}));
    let before = studio.run(&show, &[], 4, &mut no_network).unwrap();
    assert!(field(&before, "html").contains(field(&row, "dn")));
    forget(&mut studio);
    let after = studio.run(&show, &[], 4, &mut no_network).unwrap();
    assert!(!field(&after, "html").contains(field(&row, "dn")));
}

#[test]
fn recovery_only_uses_the_current_native_detail() {
    let mut state = State::default();
    let mut user = account(false);
    user["groups"] = json!(["CN=Groupe fictif"]);
    let panel = account_panel(&mut state, &user);
    let html = field(&panel, "html");
    assert!(html.contains("Verrouillé") && html.contains("Déverrouiller le compte utilisateur"));
    assert!(!html.contains("accountEnable") && !html.contains(field(&user, "lockout")));
    let input = json!({"op":"accountUnlock"});
    let request = state.recovery_request(&input).unwrap();
    assert_eq!(
        request,
        json!({"action":"DirectoryRecover","operation":"accountUnlock","object":account(false)})
    );
    for invalid in [
        json!({"op":"accountEnable"}),
        json!({"op":"accountUnlock","dn":user["dn"]}),
        json!({"op":"accountUnlock","key":"0"}),
        json!({"op":"accountUnlock","object":user}),
        json!({"op":" accountUnlock "}),
        json!({"op":"detail"}),
        Value::Null,
    ] {
        assert!(state.recovery_request(&invalid).is_err());
    }
    local(&mut state, json!({"op":"history"}), &[]);
    assert!(state.recovery_request(&input).is_err());
    local(&mut state, json!({"op":"historyItem","key":"0"}), &[]);
    assert!(state.recovery_request(&input).is_err());
}

#[test]
fn computer_recovery_rechecks_the_detail_and_keeps_the_list_snapshot() {
    let mut state = State::default();
    let mut computer = account(true);
    let panel = account_panel(&mut state, &computer);
    assert!(field(&panel, "html").contains("Réactiver le compte ordinateur"));
    assert!(!field(&panel, "html").contains("accountUnlock"));
    assert!(state
        .recovery_request(&json!({"op":"accountUnlock"}))
        .is_err());
    let input = json!({"op":"accountEnable"});
    let expected = state.recovery_request(&input).unwrap();
    assert_eq!(expected["object"]["flags"], 4098);
    assert!(expected["object"]["locked"].is_null() && expected["object"]["lockout"].is_null());
    state.current_mut().unwrap().filter.facet = "disabled".into();
    computer["enabled"] = json!(true);
    computer["flags"] = json!(4096);
    let mut calls = 0;
    let result = state
        .run(&input, &[], &[], &mut |q| {
            calls += 1;
            if calls == 1 {
                assert_eq!(q, &expected);
                return Ok(json!({"message":"Compte réactivé.","verified":true}));
            }
            assert_eq!(q["action"], "DirectoryBrowse");
            assert_eq!(q["op"], "detail");
            assert_eq!(q["id"], computer["id"]);
            Ok(answer("detail", std::slice::from_ref(&computer)))
        })
        .unwrap();
    assert_eq!(calls, 2);
    assert_eq!(result["verified"], true);
    assert!(field(&result, "html").contains("Compte réactivé."));
    assert!(!field(&result, "html").contains("accountEnable"));
    assert_eq!(state.detail.as_ref().unwrap()["enabled"], true);
    let prior = state.current().unwrap();
    assert!(prior.past && prior.filter.facet == "disabled");
    assert_eq!(prior.rows[0]["enabled"], false);
    assert!(state.run(&input, &[], &[], &mut no_network).is_err());
}

#[test]
fn user_recovery_requires_known_state_and_excludes_computer_unlock() {
    let mut state = State::default();
    let mut user = account(false);
    user["locked"] = Value::Null;
    let panel = account_panel(&mut state, &user);
    assert!(field(&panel, "html").contains("Indéterminé"));
    assert!(!field(&panel, "html").contains("accountUnlock"));
    user["locked"] = json!(false);
    user["enabled"] = json!(false);
    user["flags"] = json!(514);
    let panel = account_panel(&mut state, &user);
    assert!(field(&panel, "html").contains("Réactiver le compte utilisateur"));
    assert!(!field(&panel, "html").contains("accountUnlock"));
    for (key, value) in [
        ("flags", Value::Null),
        ("flags", json!(4098)),
        ("account", json!("")),
    ] {
        let mut invalid = user.clone();
        invalid[key] = value;
        let panel = account_panel(&mut state, &invalid);
        assert!(!field(&panel, "html").contains("accountEnable"));
    }
}

#[test]
fn recovery_denial_uncertain_receipt_and_failed_recheck_are_not_replayed() {
    let input = json!({"op":"accountUnlock"});
    for case in [
        "denied",
        "unverified",
        "malformed",
        "replaced",
        "unchanged",
        "unreadable",
    ] {
        let mut state = State::default();
        let mut user = account(false);
        account_panel(&mut state, &user);
        let mut calls = 0;
        let result = state
            .run(&input, &[], &[], &mut |q| {
                calls += 1;
                if calls == 1 {
                    assert_eq!(q["action"], "DirectoryRecover");
                    return match case {
                        "denied" => Err("Droits insuffisants <AD>".into()),
                        "unverified" => Ok(json!({"verified":false,"message":"À vérifier"})),
                        "malformed" => Ok(json!({"verified":"oui","message":"Faux succès"})),
                        _ => Ok(json!({"verified":true,"message":"Faux succès"})),
                    };
                }
                assert_eq!(q["op"], "detail");
                match case {
                    "replaced" => user["id"] = json!("autre"),
                    "unchanged" => (),
                    "unreadable" => return Err("Lecture refusée".into()),
                    _ => panic!("Seconde lecture sans reçu vérifié"),
                }
                Ok(answer("detail", std::slice::from_ref(&user)))
            })
            .unwrap();
        let html = field(&result, "html");
        assert_eq!(result["verified"], false);
        assert!(!html.contains("Faux succès") && !html.contains("accountUnlock"));
        if case == "denied" {
            assert!(html.contains("Droits insuffisants &lt;AD&gt;"));
        }
        assert!(state.detail.is_none());
        assert!(state.run(&input, &[], &[], &mut no_network).is_err());
    }
}

#[test]
fn escapes_display_input_and_exports_no_hidden_fields() {
    let mut s = State::default();
    let mut bad = object(1);
    bad["name"] = json!("=2+2\t<svg onload='a'>");
    bad["account"] = json!("@who");
    bad["unrelated"] = json!("not-exported");
    let panel = list(&mut s, &[bad], &[]);
    assert!(!field(&panel, "html").contains("<svg"));
    let sheet = &feuille::sheets(field(&panel, "html"))[0];
    assert_eq!(sheet["rows"][0]["c"][0]["t"], "=2+2\t<svg onload='a'>");
    assert!(!sheet.to_string().contains("not-exported"));
    let export = local(&mut s, json!({"op":"saveList"}), &[]);
    assert!(
        field(&export, "export").contains("'=2+2 <svg")
            && field(&export, "export").contains("'@who")
    );
    assert!(!export.to_string().contains("not-exported"));
    let panel = local(
        &mut s,
        json!({"op":"filter","filter":"\"><script>x</script>"}),
        &[],
    );
    assert!(!field(&panel, "html").contains("<script>"));
}
#[test]
fn every_result_is_listed_and_contributes_to_postes() {
    let mut state = State::default();
    let hosts = (1..=2843).map(|i| host(i, "")).collect::<Vec<_>>();
    let mut rows = (1..=2843).map(object).collect::<Vec<_>>();
    rows[1999]["enabled"] = json!(false);
    let panel = list(&mut state, &rows, &hosts);
    let sheet = &feuille::sheets(field(&panel, "html"))[0];
    let keys: BTreeSet<_> = sheet["rows"].as_array().unwrap().iter().map(|r| field(r, "k")).collect();
    assert_eq!(keys.len(), 2843);
    // Filtrer reste dans la même liste. La page garde alors les filtres de colonnes, sinon elle les retire.
    let from = field(sheet, "scope").to_owned();
    let filtered = local(&mut state, json!({"op":"filter","filter":""}), &hosts);
    assert!(!from.is_empty() && field(&feuille::sheets(field(&filtered, "html"))[0], "scope") == from);
    assert_eq!(
        local(&mut state, json!({"op":"focus"}), &hosts)["focus"]
            .as_array()
            .unwrap()
            .len(),
        2843
    );
    local(
        &mut state,
        json!({"op":"filter","facet":"disabled"}),
        &hosts,
    );
    assert_eq!(
        local(&mut state, json!({"op":"focus"}), &hosts)["focus"],
        json!([1999])
    );
}
#[test]
fn delta_is_never_inferred_from_incomplete_reads() {
    let mut s = State::default();
    list(&mut s, &[object(1), object(2)], &[]);
    let mut old = object(2);
    old["enabled"] = json!(false);
    let second = s
        .run(&json!({"op":"refresh"}), &[], &[], &mut |_| {
            Ok(answer("list", &[old.clone(), object(3)]))
        })
        .unwrap();
    assert!(field(&second, "html")
        .contains("Ajouts 1 · Modifications 1 · Absences dans cette recherche 1"));
    let mut limited = answer("list", &[object(4)]);
    limited["partial"] = json!(true);
    let partial = s
        .run(&json!({"op":"refresh"}), &[], &[], &mut |_| {
            Ok(limited.clone())
        })
        .unwrap();
    assert!(field(&partial, "html").contains("Lecture partielle"));
    assert!(s.current().unwrap().delta.is_empty());
    list(&mut s, &[object(1)], &[]);
    assert!(s.current().unwrap().delta.is_empty());
}
#[test]
fn refresh_keeps_unambiguous_selection_and_index_by_guid() {
    let mut s = State::default();
    list(&mut s, &[object(4), object(7)], &[]);
    local(&mut s, json!({"op":"peek","key":"1"}), &[]);
    s.run(&json!({"op":"refresh"}), &[], &[], &mut |_| {
        Ok(answer("list", &[object(7), object(8)]))
    })
    .unwrap();
    assert_eq!(s.preview, Some(0));
    local(&mut s, json!({"op":"archive"}), &[]);
    assert_eq!(s.archived(), vec![(1, 0), (1, 1), (0, 0)]);
    local(&mut s, json!({"op":"archiveFilter","filter":"pc-4"}), &[]);
    assert_eq!(s.archived(), vec![(0, 0)]);
    local(&mut s, json!({"op":"archiveRow","key":"0/0"}), &[]);
    assert_eq!(
        field(s.current_row(s.preview.unwrap()).unwrap(), "name"),
        "PC-4"
    );
    s.run(&json!({"op":"refresh"}), &[], &[], &mut |_| {
        Ok(answer("list", &[object(8)]))
    })
    .unwrap();
    assert!(s.preview.is_none());
}
#[test]
fn lookup_from_observations_only_prepares_an_ad_search() {
    let mut s = State::default();
    let hosts = [host(3, "Julie")];
    local(&mut s, json!({"op":"observed","key":"julie"}), &hosts);
    local(&mut s, json!({"op":"prefillUser"}), &hosts);
    assert_eq!(s.directory_form["kind"], "user");
    assert_eq!(s.directory_form["query"], "julie");
    local(&mut s, json!({"op":"prefillComputer","key":"0"}), &hosts);
    assert_eq!(s.directory_form["query"], "pc-3");
    assert_eq!(s.tab, "search");
}

/// Une note garde le type et le GUID. Le nom, qui a pu changer, ne sert jamais à retrouver la fiche.
#[test]
fn une_note_rouvre_la_fiche_par_son_identifiant() {
    let mut s = State::default();
    let hosts = [host(4, "")];
    list(&mut s, &[object(4)], &hosts);
    let asked = json!({"op":"noteOpen","key":"computer:obj-7"});
    let mut queries = vec![];
    let shown = s
        .run(&asked, &hosts, &[], &mut |q| {
            queries.push(q.clone());
            Ok(answer(field(q, "op").replace("identity", "list").as_str(), &[object(7)]))
        })
        .unwrap();
    assert_eq!(
        queries,
        [
            json!({"action":"DirectoryBrowse","op":"identity","id":"obj-7","kind":"computer"}),
            json!({"action":"DirectoryBrowse","op":"detail","kind":"computer","dn":object(7)["dn"],"id":"obj-7"}),
        ]
    );
    // La fiche ouverte porte sa note, sans rien sélectionner dans Postes.
    let html = field(&shown, "html");
    assert!(html.contains(r#"data-view="Traiter" data-key="computer:obj-7""#), "{html}");
    assert!(shown.get("focus").is_none());
    // Fiche disparue : la liste précédente reste, la note aussi.
    let before = (s.position, s.preview, s.branch, s.history.len());
    let gone = s
        .run(&asked, &hosts, &[], &mut |_| Ok(answer("list", &[])))
        .unwrap_err();
    assert!(gone.contains("La note est conservée"), "{gone}");
    assert_eq!((s.position, s.preview, s.branch, s.history.len()), before);
    // Une autre fiche ne prend jamais la place de celle qui est notée.
    let other = s.run(&asked, &hosts, &[], &mut |_| Ok(answer("list", &[object(8)])));
    assert!(other.is_err());
    for key in ["", "obj-7", "group:obj-7", "ou:obj-7", ":obj-7"] {
        assert!(s
            .run(&json!({"op":"noteOpen","key":key}), &hosts, &[], &mut no_network)
            .is_err());
    }
    // Reconnu sans ambiguïté dans WAPT, l’ordinateur partage la note de son poste. Un homonyme, non.
    // Un poste sans UUID non plus : sa note n’aurait pas de clef.
    let known = json!({"op":"noteOpen","key":"computer:obj-4"});
    let twins = [host(4, ""), host(4, "")];
    let mut nameless = host(4, "");
    nameless["uuid"] = json!("");
    let linked = r#"host:u4" data-also="computer:obj-4"#;
    for (hosts, key) in [
        (&hosts[..], linked),
        (&twins, "computer:obj-4"),
        (&[nameless], "computer:obj-4"),
    ] {
        let shown = s
            .run(&known, hosts, &[], &mut |q| {
                Ok(answer(field(q, "op").replace("identity", "list").as_str(), &[object(4)]))
            })
            .unwrap();
        // La clef de l’annuaire reste à côté : une note prise avant l’arrivée dans WAPT se retrouve.
        let wanted = format!(r#"data-view="Traiter" data-key="{key}">"#);
        assert!(field(&shown, "html").contains(&wanted), "{key}");
    }
}
#[test]
fn opening_observations_from_a_host_keeps_the_selection_until_explicit_detach() {
    let hosts = [host(1, "Ari"), host(2, "Ariane"), host(3, "Ari")];
    let index = Index::new(&hosts);
    let mut s = State::default();
    local(
        &mut s,
        json!({"op":"observeFilter","selection":"1"}),
        &hosts,
    );
    let show = json!({"op":"observed","key":"ari"});
    let screen = s.run(&show, &hosts, &[1], &mut no_network).unwrap();
    assert!(s.visible_observations(&index, &[1]).is_empty());
    assert!(field(&screen, "html").contains(r#"data-op="observeDetach""#));
    assert!(screen.get("focus").is_none());
    assert!(s
        .run(
            &json!({"op":"observed","key":"Other\\Ari"}),
            &hosts,
            &[1],
            &mut no_network
        )
        .is_err());
    let all = s
        .run(
            &json!({"op":"observeDetach"}),
            &hosts,
            &[1],
            &mut no_network,
        )
        .unwrap();
    assert_eq!(s.observed_login.as_deref(), Some("ari"));
    assert_eq!(s.visible_observations(&index, &[1]), [0, 2]);
    assert!(all.get("focus").is_none());
    assert!(!field(&all, "html").contains(r#"data-op="observeDetach""#));
}

#[test]
fn observations_keep_source_history_conflicts_and_local_selection_separate() {
    let mut hosts = (1..=7).map(|i| host(i, "Ancien")).collect::<Vec<_>>();
    hosts[0]["relationUsers"] = json!([
        {"source":"connected","account":"WXDEMO\\Ari","stamp":"2026-03-10"},
        {"source":"wmi","account":"ari@wxdemo.local","stamp":"2026-03-09"},
        {"source":"last","account":"Lilou","stamp":"2026-03-02"}]);
    hosts[0]["businessSite"] = json!("ZZ");
    hosts[0]["contact"] = json!("2026-03-11");
    hosts[1]["relationUsers"] = json!([{"source":"last","account":"Ari"}]);
    hosts[2]["relationUsers"] =
        json!([{"source":"connected","account":"Ari"},{"source":"wmi","account":"Lilou"}]);
    hosts[3]["relationUsers"] =
        json!([{"source":"connected","account":"Autre\\Ari","login":"ari"}]);
    hosts[4]["relationUsers"] = json!([]);
    hosts[4]["agentUsersRead"] = json!(true);
    hosts[5]["relationUsers"] =
        json!([{"source":"connected","account":"Ari"},{"source":"connected","account":"Lilou"}]);
    let index = Index::new(&hosts);
    assert_eq!(index.people["ari"], [0, 1, 2, 5]);
    assert_eq!(index.people["ancien"], [6]);
    assert!(index.evidence[5].shared && !index.evidence[0].shared);
    assert!(index.evidence[2].conflict && !index.evidence[0].conflict);
    let mut state = State::default();
    let screen = local(&mut state, json!({"op":"observations"}), &hosts);
    for text in [
        "2026-03-09",
        "2026-03-10",
        "2026-03-11",
        "ZZ",
        "Poste partagé",
        "Comptes différents",
        "WMI lu · aucun compte",
        "Compte non rapproché",
        "data-view=\"agentUsers\"",
        "data-view=\"prepareOne\"",
    ] {
        assert!(field(&screen, "html").contains(text), "{text}");
    }
    for (facet, expected) in [
        ("connected", vec![0, 2, 3, 5]),
        ("wmi", vec![0, 2]),
        ("wmiEmpty", vec![4]),
        ("last", vec![0, 1]),
        ("shared", vec![5]),
        ("conflict", vec![2]),
        ("legacy", vec![6]),
        ("unmatched", vec![3]),
    ] {
        local(
            &mut state,
            json!({"op":"observeFilter","facet":facet}),
            &hosts,
        );
        assert_eq!(state.visible_observations(&index, &[]), expected, "{facet}");
    }
    let focus = json!({"op":"focusObservations"});
    local(
        &mut state,
        json!({"op":"observeFilter","filter":"lilou zz"}),
        &hosts,
    );
    assert_eq!(state.visible_observations(&index, &[]), [0]);
    assert!(state.run(&focus, &hosts, &[], &mut no_network).is_err());
    local(
        &mut state,
        json!({"op":"observeFilter","selection":"1"}),
        &hosts,
    );
    local(&mut state, json!({"op":"observed","key":"ari"}), &hosts);
    assert_eq!(state.visible_observations(&index, &[0, 1, 2]), [0, 1, 2]);
    let out = state
        .run(&focus, &hosts, &[0, 1, 2], &mut no_network)
        .unwrap();
    assert_eq!(out["focus"], json!([0]));
    local(
        &mut state,
        json!({"op":"observeFilter","facet":"last","exact":"1"}),
        &hosts,
    );
    assert_eq!(state.visible_observations(&index, &[]), [1]);
    assert!(state.run(&focus, &hosts, &[], &mut no_network).is_err());
    local(
        &mut state,
        json!({"op":"prefillUser","key":"WXDEMO\\Ari"}),
        &hosts,
    );
    assert_eq!(
        state.directory_form,
        json!({"kind":"user","query":"ari","recursive":true,"prefix":false})
    );
    for key in ["Autre\\Ari", "inconnu", "Ari, Lilou"] {
        assert!(state
            .run(
                &json!({"op":"prefillUser","key":key}),
                &hosts,
                &[],
                &mut no_network
            )
            .is_err());
    }
}

#[test]
fn ad_user_sheet_does_not_target_a_past_or_ambiguous_machine() {
    let mut hosts = vec![host(1, ""), host(2, ""), host(2, "")];
    for h in &mut hosts {
        h["relationUsers"] = json!([{"source":"last","account":"Exemple","stamp":"<date>"}]);
    }
    hosts[1]["relationUsers"][0]["source"] = json!("wmi");
    let mut state = State::default();
    let row = account(false);
    list(&mut state, std::slice::from_ref(&row), &hosts);
    let out = local(&mut state, json!({"op":"peek","key":"0"}), &hosts);
    let html = field(&out, "html");
    assert!(html.contains("&lt;date&gt;") && html.contains("Toutes les observations · 3"));
    assert!(!html.contains("data-host=\"1\"") && !html.contains("data-view=\"prepareOne\""));
    for op in ["focus", "focusRow"] {
        assert!(state
            .run(&json!({"op":op}), &hosts, &[], &mut no_network)
            .is_err());
    }
}

#[test]
fn user_facets_do_not_turn_missing_values_into_account_states() {
    let mut active = account(false);
    active["pwdExpired"] = json!(true);
    active["mustChange"] = json!(true);
    active["accountExpiry"] = json!("soon");
    active["accountUntil"] = json!("08/06/2026 à 22 h 00 UTC");
    active["pwdSetAt"] = json!("01/05/2026 à 07 h 15 UTC");
    active["pwdUntil"] = json!("01/06/2026 à 07 h 15 UTC");
    active["lastLogonApprox"] = json!("19/05/2026 à 06 h 02 UTC");
    let mut expired = account(false);
    expired["id"] = json!("other");
    expired["locked"] = Value::Null;
    expired["accountExpiry"] = json!("expired");
    let mut state = State::default();
    let panel = account_panel(&mut state, &active);
    for text in [
        r#"<time datetime="2026-06-08T22:00:00Z">08/06/2026 22:00 UTC</time>"#,
        r#"<time datetime="2026-05-01T07:15:00Z">"#,
        r#"<time datetime="2026-06-01T07:15:00Z">"#,
        r#"<time datetime="2026-05-19T06:02:00Z">"#,
        "Sous 14 jours",
    ] {
        assert!(field(&panel, "html").contains(text), "{text}");
    }
    list(&mut state, &[active, expired, object(1)], &[]);
    let index = Index::new(&[]);
    for facet in ["locked", "pwdExpired", "mustChange", "expired", "soon"] {
        local(&mut state, json!({"op":"filter","facet":facet}), &[]);
        let visible = state.current().unwrap().filtered(&index);
        assert_eq!(visible.len(), 1, "{facet}");
        assert_eq!(visible[0].0, usize::from(facet == "expired"));
    }
}

#[test]
fn direct_relation_uses_native_dn_and_rejects_namesakes_after_refresh() {
    let base = format!("OU=Atelier,{}", crate::enterprise::active().scope);
    let target = format!(r"CN=Unit\C3\A9\, Nord,{base}");
    let mut user = account(false);
    user["groups"] = json!(["CN=Hors,DC=invalid", target]);
    let mut state = State::default();
    let panel = account_panel(&mut state, &user);
    assert!(field(&panel, "html").contains("data-op=\"findGroup\" data-key=\"1\""));
    assert!(state
        .run(
            &json!({"op":"findGroup","key":"0"}),
            &[],
            &[],
            &mut no_network
        )
        .is_err());
    let group = json!({"id":"group","dn":target,"name":"Unité, Nord","kind":"group","members":[user["dn"]]});
    let other =
        json!({"id":"other","dn":format!("CN=Autre,{base}"),"name":"Unité, Nord","kind":"group"});
    let mut read = |q: &Value| {
        assert_eq!(
            q,
            &json!({"action":"DirectoryBrowse","op":"list","base":base,"kind":"group","query":"Unité, Nord","prefix":false,"recursive":false})
        );
        Ok(json!({"op":"list","base":base,"rows":[other, group]}))
    };
    state
        .run(
            &json!({"op":"findGroup","key":"1","dn":"CN=Autre"}),
            &[],
            &[],
            &mut read,
        )
        .unwrap();
    state
        .run(&json!({"op":"refresh"}), &[], &[], &mut read)
        .unwrap();
    assert_eq!(state.current().unwrap().rows.len(), 1);
    assert_eq!(state.current_row(0).unwrap()["id"], "group");
    let panel = state
        .run(&json!({"op":"detail"}), &[], &[], &mut |_| {
            Ok(answer("detail", std::slice::from_ref(&group)))
        })
        .unwrap();
    assert!(field(&panel, "html").contains("data-op=\"findMember\""));
    let out = state
        .run(&json!({"op":"findMember","key":"0"}), &[], &[], &mut |q| {
            assert_eq!(q["kind"], "all");
            assert_eq!(q["query"], "Exemple");
            Ok(json!({"op":"list","base":q["base"],"rows":[user]}))
        })
        .unwrap();
    assert!(field(&out, "html").contains("Relation · CN="));
    assert_eq!(state.current_row(0).unwrap()["kind"], "user");
}
#[test]
fn clic_droit_ne_prend_pas_un_membre_hors_perimetre_pour_un_groupe() {
    let base = &crate::enterprise::active().scope;
    let group = json!({"id":"a1111111-1111-1111-1111-111111111111","dn":format!("CN=Équipe,{base}"),"name":"Équipe","kind":"group",
        "members":[format!("CN=Proche,{base}"),"CN=Loin,DC=invalid"],"groups":["CN=Parent,DC=invalid"]});
    let panel = account_panel(&mut State::default(), &group);
    let objects = crate::studio::targets(field(&panel, "html"));
    let of = |name: &str| {
        let o = objects.iter().find(|o| field(o, "dn").contains(name)).unwrap();
        json!([o["on"], o["type"], o["find"]])
    };
    assert_eq!(of("CN=Proche"), json!(["account", "member", ["findMember", "0"]]));
    assert_eq!(of("CN=Loin"), json!(["account", "member", null]));
    assert_eq!(of("CN=Parent"), json!(["group", "group", null]));
}
#[test]
fn branch_search_pages_only_the_loaded_tree() {
    let mut s = State::default();
    let data=(1..=68).map(|i|json!({"id":i.to_string(),"dn":format!("OU=Équipe {i},DC=example,DC=test"),"name":format!("Équipe {i:02}"),"kind":"ou"})).collect::<Vec<_>>();
    let panel = s
        .run(&json!({"op":"tree"}), &[], &[], &mut |_| {
            Ok(answer("tree", &data))
        })
        .unwrap();
    assert!(field(&panel, "html").contains("Page 1 sur 2"));
    let last = local(&mut s, json!({"op":"treePage","key":"1"}), &[]);
    assert!(field(&last, "html").contains("Équipe 68"));
    let found = local(&mut s, json!({"op":"treeFilter","filter":"equipe 47"}), &[]);
    assert!(field(&found, "html").contains("Équipe 47"));
    assert!(!field(&found, "html").contains("Équipe 68"));
    local(&mut s, json!({"op":"branch","key":"47"}), &[]);
    let req = s
        .run(&json!({"op":"list","kind":"all"}), &[], &[], &mut |q| {
            assert_eq!(q["base"], data[46]["dn"]);
            Ok(json!({"op":"list","base":q["base"],"rows":[]}))
        })
        .unwrap();
    assert!(field(&req, "html").contains("Aucun objet visible"));
}

// Une branche est identifiée par la réponse demandée, jamais par le titre
// visible ou un DN transmis par le navigateur.
const AD_SCOPE: &str = "OU=Laboratoire,DC=example,DC=invalid";
const AD_CHILD: &str = r"OU=Centre\, Nord,OU=Laboratoire,DC=example,DC=invalid";
const AD_TEAM: &str = r"CN=\C3\89quipe\2B1,OU=Centre\, Nord,OU=Laboratoire,DC=example,DC=invalid";

fn ad_tree(request: &Value) -> Data {
    assert_eq!(request["action"], "DirectoryBrowse");
    assert_eq!(request["op"], "tree");
    let (base, rows) = match field(request, "base") {
        "" => (
            AD_SCOPE,
            json!([
                {"id":"south","kind":"ou","name":"Site Sud","dn":format!("OU=Site Sud,{AD_SCOPE}")},
                {"id":"north","kind":"ou","name":"Centre, Nord","dn":AD_CHILD}
            ]),
        ),
        AD_CHILD => (
            AD_CHILD,
            json!([
                {"id":"workshop","kind":"ou","name":"Atelier","dn":format!("OU=Atelier,{AD_CHILD}")},
                {"id":"team","kind":"container","name":"Équipe+1","dn":AD_TEAM}
            ]),
        ),
        AD_TEAM => (AD_TEAM, json!([])),
        _ => panic!("Lecture imprévue"),
    };
    Ok(json!({"op":"tree","base":base,"rows":rows}))
}

#[test]
fn arbre_synthetique() {
    let mut s = State::default();
    let mut views = json!({});
    let mut steps = 0;
    for (name, action, read) in [
        ("open", json!({"op":"open"}), false),
        ("root", json!({"op":"tree","base":"OU=ignorée"}), true),
        ("expand", json!({"op":"treeToggle","key":"1"}), true),
        ("collapse", json!({"op":"treeToggle","key":"1"}), false),
        ("again", json!({"op":"treeToggle","key":"1"}), false),
        ("choose", json!({"op":"branch","key":"4"}), false),
        ("pin", json!({"op":"pin"}), false),
        ("fold", json!({"op":"treeFold"}), false),
        (
            "filter",
            json!({"op":"treeFilter","filter":"equipe+1"}),
            false,
        ),
        ("reveal", json!({"op":"treeReveal"}), false),
        ("leaf", json!({"op":"tree"}), true),
    ] {
        let before = steps;
        let mut view = s
            .run(&action, &[], &[], &mut |req| {
                steps += 1;
                ad_tree(req)
            })
            .unwrap();
        assert_eq!(steps - before, if read { 1 } else { 0 });
        let html = field(&view, "html");
        match name {
            "collapse" => assert!(!html.contains("Équipe+1")),
            "expand" | "again" => {
                assert!(html.contains("Équipe+1") && html.contains("Atelier"));
                assert_eq!(s.branch, 0);
            }
            "choose" => {
                assert!(html.contains(AD_TEAM) && html.contains("Rechercher dans Équipe+1"))
            }
            "filter" => {
                assert!(html.contains("Centre, Nord") && html.contains("Équipe+1"));
                assert!(!html.contains("Site Sud") && !html.contains("Atelier"));
            }
            "reveal" => assert!(html.contains("Site Sud") && html.contains("Atelier")),
            "leaf" => assert!(html.contains("Aucune sous-unité visible")),
            _ => (),
        }
        view["module"] = json!("Annuaire");
        view["revision"] = json!(0);
        views[name] = view;
    }
    assert_eq!(steps, 3);
    let list = s
        .run(
            &json!({"op":"list","kind":"user","base":"OU=ignorée"}),
            &[],
            &[],
            &mut |r| {
                assert_eq!(r["base"], AD_TEAM);
                assert_eq!(r["kind"], "user");
                assert_eq!(r["recursive"], false);
                Ok(json!({"op":"list","base":AD_TEAM,"rows":[]}))
            },
        )
        .unwrap();
    assert!(field(&list, "html").contains("Aucun objet visible"));
    // Second parcours du même écran. Seul le double de test reçoit les
    // demandes internes. Les relevés demeurent dans ce vecteur de test.
    let mut explorer = State::default();
    let mut records: Vec<Value> = Vec::new();
    let mut user = account(false);
    user["pwdNever"] = json!(true);
    let mut other = user.clone();
    other["id"] = json!("22222222-2222-4222-8222-222222222222");
    other["name"] = json!("Autre exemple");
    other["account"] = json!("exemple2");
    other["locked"] = json!(false);
    let mut unknown = user.clone();
    unknown["id"] = json!("33333333-3333-4333-8333-333333333333");
    unknown["name"] = json!("État inconnu");
    unknown["account"] = json!("exemple3");
    unknown["pwdNever"] = Value::Null;
    let base = &crate::enterprise::active().scope;
    let direct = format!("CN=Lecture directe,{base}");
    let indirect = format!("CN=Équipe indirecte,{base}");
    let mut detail = user.clone();
    detail["groups"] = json!([direct]);
    detail["groupsPartial"] = json!(false);
    for (name, action, calls) in [
        (
            "users",
            json!({"op":"list","kind":"user","match":"exact","query":""}),
            1,
        ),
        (
            "combined",
            json!({"op":"filter","column":"account","filter":"exemple","sort":"name",
            "state":"enabled","lock":"locked","expiry":"","passwordState":"pwdNever","presence":"",
            "modified":"","changes":""}),
            0,
        ),
        ("peekUser", json!({"op":"peek","key":"0"}), 0),
        ("userCard", json!({"op":"detail"}), 1),
        ("audit", json!({"op":"lockouts"}), 1),
        ("nested", json!({"op":"nestedGroups","key":"groups"}), 1),
        ("searchSaved", json!({"op":"saveSearch"}), 1),
        ("cardSaved", json!({"op":"saveCard"}), 1),
        ("records", json!({"op":"records"}), 1),
    ] {
        let mut count = 0;
        let mut view = explorer.run(&action, &[], &[], &mut |q| {
            count += 1;
            match name {
                "users" => {
                    assert_eq!(q, &json!({"action":"DirectoryBrowse","op":"list","kind":"user",
                        "base":"","prefix":false,"query":"","recursive":false}));
                    Ok(answer("list", &[user.clone(), other.clone(), unknown.clone()]))
                }
                "userCard" => {
                    assert_eq!(q, &json!({"action":"DirectoryBrowse","op":"detail","kind":"user",
                        "dn":user["dn"],"id":user["id"]}));
                    Ok(answer("detail", std::slice::from_ref(&detail)))
                }
                "audit" => {
                    assert_eq!(q, &json!({"action":"DirectoryLockouts","dn":user["dn"],
                        "id":user["id"],"account":user["account"]}));
                    Ok(json!({"id":user["id"],"source":"dc.example.invalid","limited":false,
                        "rows":[{"when":"10:42:00 UTC","caller":"PC-TEMOIN"}]}))
                }
                "nested" => {
                    assert_eq!(q, &json!({"action":"DirectoryBrowse","op":"nestedGroups","key":"groups",
                        "id":user["id"],"dn":user["dn"],"kind":"user"}));
                    Ok(json!({"op":"nestedGroups","key":"groups","id":user["id"],"dn":user["dn"],
                        "direct":[direct],"paths":[[direct,indirect]],"partial":false,
                        "limited":false,"cycles":0,"reads":3}))
                }
                "searchSaved" | "cardSaved" => {
                    assert_eq!(q["action"], "DirectoryRecords");
                    assert_eq!(q["op"], "save");
                    let mut item = q["item"].clone();
                    if name == "searchSaved" {
                        assert_eq!(item["type"], "search");
                        assert_eq!(item["filter"]["lock"], "locked");
                        assert_eq!(item["filter"]["passwordState"], "pwdNever");
                    } else {
                        assert_eq!(item["type"], "card");
                        assert_eq!(item["groups"], json!([direct]));
                    }
                    assert!(!item.to_string().contains("PC-TEMOIN"));
                    assert!(!item.to_string().contains("Équipe indirecte"));
                    item["time"] = json!(1_750_000_000);
                    item["token"] = json!(name);
                    records.push(item);
                    Ok(json!(records))
                }
                "records" => {
                    assert_eq!(q, &json!({"action":"DirectoryRecords","op":"read"}));
                    records.push(json!({"type":"action","operation":"Rename","state":"partial","kind":"computer",
                        "name":"EXEMPLE-4","time":1750000020,"token":"abcdefghijklmnopqrstuv",
                        "destination":"OU=Sud,DC=example,DC=test","destinationId":"test"}));
                    Ok(json!(records))
                }
                _ => panic!("Aucun appel d’annuaire attendu sur cette étape locale"),
            }
        }).unwrap();
        assert_eq!(count, calls, "{name}");
        view["module"] = json!("Annuaire");
        view["revision"] = json!(0);
        views[name] = view;
    }
    assert!(field(&views["combined"], "html").contains("1 sur 3 objets"));
    assert!(field(&views["nested"], "html").contains("Équipe indirecte"));
    assert!(field(&views["records"], "html").contains("Groupes directs"));
    if let Some(path) = std::env::var_os("WX_FIXTURES") {
        let mut state = State::default();
        let mut view = account_panel(&mut state, &account(false));
        view["module"] = json!("Annuaire");
        view["revision"] = json!(0);
        views["locked"] = view;
        group_views(&mut views);
        desk::tests::fixtures(&mut views);
        account_edit::tests::reading::fixtures(&mut views);
        let output = std::path::PathBuf::from(path).with_file_name("arbre-ad.json");
        std::fs::write(output, views.to_string()).unwrap();
    }
}

#[test]
fn branch_refresh_keeps_valid_descendants_and_discards_replaced_guids() {
    let mut s = State::default();
    for req in [json!({"op":"tree"}), json!({"op":"treeToggle","key":"1"})] {
        s.run(&req, &[], &[], &mut ad_tree).unwrap();
    }
    local(&mut s, json!({"op":"branch","key":"4"}), &[]);
    local(&mut s, json!({"op":"pin"}), &[]);
    local(&mut s, json!({"op":"branch","key":"0"}), &[]);
    let read = json!({"op":"tree"});
    let updated = s.run(&read, &[], &[], &mut ad_tree).unwrap();
    assert!(field(&updated, "html").contains("Équipe+1") && s.pins.contains(&4));
    let before = s.branches.len();
    let bad = json!({"op":"tree","base":AD_SCOPE,"rows":[
        {"id":"new","kind":"ou","name":"Nouvelle","dn":format!("OU=Nouvelle,{AD_SCOPE}")},
        {"id":"cross","kind":"container","name":"Erreur","dn":AD_TEAM}
    ]});
    assert!(s.run(&read, &[], &[], &mut |_| Ok(bad.clone())).is_err());
    assert_eq!(s.branches.len(), before);
    assert_eq!(
        field(&updated, "html"),
        field(&local(&mut s, json!({"op":"open"}), &[]), "html")
    );
    s.run(&read, &[], &[], &mut |q| {
        let mut response = ad_tree(q)?;
        response["rows"][1]["id"] = json!("replacement");
        Ok(response)
    })
    .unwrap();
    assert!(s.pins.is_empty());
    assert_eq!(s.branches[0].children.as_ref().unwrap(), &vec![5, 2]);
    for stale in ["1", "3", "4", "99"] {
        for op in ["treeToggle", "branch"] {
            assert!(s
                .run(&json!({"op":op,"key":stale}), &[], &[], &mut no_network)
                .is_err());
        }
    }
}

#[test]
fn guided_filters_keep_only_known_user_states_and_restore_all_criteria() {
    let mut matching = account(false);
    matching["enabled"] = json!(false);
    matching["pwdNever"] = json!(true);
    matching["accountExpiry"] = json!("expired");
    matching["changedDays"] = json!(6);
    let mut unknown = matching.clone();
    unknown["id"] = json!("unknown");
    unknown["locked"] = Value::Null;
    unknown["pwdNever"] = Value::Null;
    let mut group = matching.clone();
    group["id"] = json!("group");
    group["kind"] = json!("group");
    let mut s = State::default();
    list(&mut s, &[matching, unknown, group], &[]);
    let input = json!({"op":"filter","column":"account","filter":"EXEMPLE","state":"disabled",
        "expiry":"expired","lock":"locked","passwordState":"pwdNever","modified":"week","sort":"account"});
    let panel = local(&mut s, input.clone(), &[]);
    let html = field(&panel, "html");
    assert!(html.contains("1 sur 3 objets") && html.contains("Combiner les critères"));
    assert!(html.contains(r#"value="pwdNever" selected"#));
    let f = &s.current().unwrap().filter;
    let stored = f.criteria();
    assert!(stored.get("op").is_none());
    for (key, value) in stored.as_object().unwrap() {
        assert_eq!(input[key], *value);
    }
    assert_eq!(stored.as_object().unwrap().len(), 8);
    assert_eq!(Filter::read(&stored).criteria(), stored);
    local(&mut s, json!({"op":"filter","lock":"unlocked"}), &[]);
    assert!(s.current().unwrap().filtered(&Index::new(&[])).is_empty());
    local(&mut s, json!({"op":"filter","lock":"lockUnknown"}), &[]);
    assert_eq!(s.current().unwrap().filtered(&Index::new(&[]))[0].0, 1);
    let reset = local(&mut s, json!({"op":"filter"}), &[]);
    assert!(field(&reset, "html").contains("3 sur 3 objets"));
}

#[test]
fn guided_computer_filters_preserve_ambiguity_and_absent_inventory() {
    let mut machines = (1..=4).map(object).collect::<Vec<_>>();
    for (row, age) in machines
        .iter_mut()
        .zip([Some(90), Some(89), None, Some(180)])
    {
        row["lastLogonDays"] = json!(age);
    }
    let hosts = vec![host(1, ""), host(4, ""), host(4, "")];
    let mut s = State::default();
    list(&mut s, &machines, &hosts);
    let panel = local(
        &mut s,
        json!({"op":"filter","facet":"computer","presence":"linked","column":"unit",
            "filter":"PARIS","activity":"inactive90"}),
        &hosts,
    );
    assert!(field(&panel, "html").contains("1 sur 4 objets"));
    assert_eq!(
        local(&mut s, json!({"op":"focus"}), &hosts)["focus"],
        json!([0])
    );
    let index = Index::new(&hosts);
    for (key, value, expected) in [
        ("sort", "activity", vec![3, 0, 1, 2]),
        ("presence", "ambiguous", vec![3]),
        ("presence", "missing", vec![1, 2]),
        ("activity", "inactive90", vec![0, 3]),
        ("activity", "inactive180", vec![3]),
        ("activity", "undated", vec![2]),
    ] {
        local(&mut s, json!({"op":"filter",(key):value}), &hosts);
        let matched = s.current().unwrap().filtered(&index);
        assert_eq!(
            matched.iter().map(|(i, _)| *i).collect::<Vec<_>>(),
            expected
        );
    }
    local(&mut s, json!({"op":"filter","facet":"missing"}), &[]);
    assert!(s.current().unwrap().filtered(&Index::new(&[])).is_empty());
    local(
        &mut s,
        json!({"op":"filter","column":"unit","filter":"PC-1"}),
        &hosts,
    );
    assert!(s.current().unwrap().filtered(&index).is_empty());
}

#[test]
fn elapsed_days_alone_are_not_directory_changes() {
    let mut rows = vec![object(1), object(2)];
    for row in &mut rows {
        row["changed"] = json!("2026-01-01T10:00:00Z");
        row["changedDays"] = json!(0);
        row["lastLogonDays"] = json!(89);
    }
    let mut s = State::default();
    list(&mut s, &rows, &[]);
    let criteria = json!({"op":"filter","changes":"unchanged","activity":"inactive90"});
    local(&mut s, criteria.clone(), &[]);
    let index = Index::new(&[]);
    assert!(s.current().unwrap().filtered(&index).is_empty());
    rows[0]["changedDays"] = json!(1);
    rows[0]["lastLogonDays"] = json!(90);
    rows[1]["changed"] = json!("2026-01-02T10:00:00Z");
    s.run(&json!({"op":"refresh"}), &[], &[], &mut |_| {
        Ok(answer("list", &rows))
    })
    .unwrap();
    let reading = s.current().unwrap();
    assert_eq!(reading.changed, BTreeSet::from([1]));
    assert_eq!(reading.filtered(&index)[0].0, 0);
    let partial = s
        .run(&json!({"op":"refresh"}), &[], &[], &mut |_| {
            let mut reply = answer("list", &rows);
            reply["partial"] = json!(true);
            Ok(reply)
        })
        .unwrap();
    assert!(field(&partial, "html").contains("uniquement sur les objets reçus"));
    assert!(s.current().unwrap().filtered(&index).is_empty());
}

fn relation_pair(linked: bool, computer: bool) -> (Value, Value) {
    let mut member = account(computer);
    member["enabled"] = json!(true);
    member["flags"] = json!(if computer { 4096 } else { 512 });
    let mut group = json!({"kind":"group","id":"eeeeeeee-1111-4333-8444-aaaaaaaaaaaa",
        "dn":format!("CN=Lecture,{}",crate::enterprise::active().scope),"name":"Lecture",
        "account":"g-lecture","membersPartial":false,"members":[]});
    member["groupsPartial"] = json!(false);
    member["groups"] = json!([]);
    if linked {
        member["groups"] = json!([group["dn"]]);
        group["members"] = json!([member["dn"]]);
    }
    (member, group)
}

#[test]
fn direct_group_changes_require_a_single_pair_and_a_fresh_card_in_both_directions() {
    for linked in [true, false] {
        for computer in [true, false] {
            for group_card in [true, false] {
                let (member, group) = relation_pair(linked, computer);
                let (card, other) = if group_card {
                    (&group, &member)
                } else {
                    (&member, &group)
                };
                let mut state = State::default();
                let html = account_panel(&mut state, card);
                assert!(field(&html, "html").contains("groupLookup"));
                let (op, opposite) = if linked {
                    ("groupRemove", "groupAdd")
                } else {
                    ("groupAdd", "groupRemove")
                };
                let command = json!({"op":op});
                assert!(state.recovery_request(&command).is_err());
                let search = if linked {
                    json!({"op":"manageRelation","key":"0"})
                } else {
                    json!({"op":"groupLookup","targetKind":other["kind"],"lookup":other["name"]})
                };
                let view = state
                    .run(&search, &[], &[], &mut |q| {
                        if q["action"] == "DirectoryMembershipCheck" {
                            assert_eq!(q["group"]["id"], group["id"]);
                            assert_eq!(q["object"]["id"], member["id"]);
                            return Ok(json!({"member":linked}));
                        }
                        assert_eq!(q["action"], "DirectoryBrowse");
                        Ok(json!({"op":q["op"],"base":q["base"],"rows":[other]}))
                    })
                    .unwrap();
                assert!(field(&view, "html").contains(op));
                assert!(state.recovery_request(&json!({"op":opposite})).is_err());
                assert!(state.recovery_request(&json!({"op":op,"key":"0"})).is_err());
                let plan = state.recovery_request(&command).unwrap();
                assert_eq!(plan["object"]["id"], member["id"]);
                assert_eq!(plan["group"]["id"], group["id"]);
                let mut writes = 0;
                let result = state
                    .run(&command, &[], &[], &mut |q| {
                        if q["action"] == "DirectoryMembership" {
                            assert_eq!(*q, plan);
                            writes += 1;
                            return Ok(json!({"verified":true,"message":"Lien contrôlé"}));
                        }
                        assert_eq!(q["op"], "detail");
                        let (m, g) = relation_pair(!linked, computer);
                        Ok(answer("detail", &[if group_card { g } else { m }]))
                    })
                    .unwrap();
                assert_eq!(result["verified"], true);
                assert_eq!(writes, 1);
                assert!(state.recovery_request(&command).is_err());
            }
        }
    }
}

#[test]
fn ambiguous_partial_or_inconsistent_groups_do_not_arm_a_change() {
    let (member, mut group) = relation_pair(false, false);
    let mut state = State::default();
    account_panel(&mut state, &member);
    let search = json!({"op":"groupLookup","lookup":"Lecture"});
    for partial in [true, false] {
        let mut other = group.clone();
        other["id"] = json!("autre");
        let choices = if partial {
            json!([group])
        } else {
            json!([group, other])
        };
        assert!(state
            .run(&search, &[], &[], &mut |q| Ok(
                json!({"op":q["op"],"partial":partial,"rows":choices})
            ))
            .is_err());
        assert!(state.membership.is_none());
    }
    group["members"] = json!([member["dn"]]);
    assert!(state
        .run(&search, &[], &[], &mut |q| Ok(
            json!({"op":q["op"],"rows":[group]})
        ))
        .is_err());
    assert!(state.membership.is_none());
}

#[test]
fn native_password_cancellation_preserves_the_card_without_exposing_state() {
    let mut row = account(false);
    row["pwdStamp"] = json!("134000000000000006");
    let mut state = State::default();
    let view = account_panel(&mut state, &row);
    assert!(!view.to_string().contains("134000000000000006"));
    for op in ["passwordChange", "passwordReset"] {
        assert!(field(&view, "html").contains(op));
        let input = json!({"op":op});
        assert!(state.recovery_request(&json!({"op":op,"new":""})).is_err());
        let result = state
            .run(&input, &[], &[], &mut |req| {
                assert_eq!(req["action"], "DirectoryPassword");
                assert_eq!(req["object"]["pwdStamp"], row["pwdStamp"]);
                Ok(json!({"cancelled":true,"message":"Annulé"}))
            })
            .unwrap();
        assert_eq!(result["cancelled"], true);
        assert!(state.recovery_request(&input).is_ok());
        local(&mut state, json!({"op":"peek","key":"0"}), &[]);
        assert!(state.recovery_request(&input).is_err());
        account_panel(&mut state, &row);
    }
}

#[test]
fn a_group_outside_the_branch_does_not_question_a_verified_reset() {
    let mut row = account(false);
    row["pwdStamp"] = json!("134000000000000006");
    // La fiche relue est à jour, avec une liste de groupes partielle.
    let mut fresh = row.clone();
    fresh["pwdStamp"] = json!("0");
    fresh["groupsPartial"] = json!(true);
    for current in [true, false] {
        let mut state = State::default();
        account_panel(&mut state, &row);
        let mut reread = fresh.clone();
        if !current {
            reread["pwdStamp"] = row["pwdStamp"].clone();
        }
        let view = state
            .run(&json!({"op":"passwordReset"}), &[], &[], &mut |q| {
                if q["action"] == "DirectoryPassword" {
                    return Ok(json!({"id":row["id"],"verified":true,"mustChange":true,
                        "message":"Mot de passe vérifié."}));
                }
                Ok(json!({"op":q["op"],"rows":[reread],"partial":true}))
            })
            .unwrap();
        assert_eq!(view["verified"], current, "{}", view["message"]);
        assert_eq!(
            field(&view, "message").contains("ne concorde pas encore"),
            !current
        );
    }
}

#[test]
fn first_member_needs_a_direct_comparison_if_both_lists_are_incomplete() {
    let (mut member, mut group) = relation_pair(false, false);
    member["groupsPartial"] = json!(true);
    group["membersPartial"] = json!(true);
    let mut state = State::default();
    account_panel(&mut state, &member);
    for verified in [false, true] {
        let response = state.run(
            &json!({"op":"groupLookup","lookup":"Lecture"}),
            &[],
            &[],
            &mut |q| {
                if q["action"] == "DirectoryMembershipCheck" {
                    return if verified {
                        Ok(json!({"member":false}))
                    } else {
                        Err("Indisponible".into())
                    };
                }
                Ok(json!({"op":q["op"],"rows":[group]}))
            },
        );
        assert_eq!(response.is_ok(), verified);
        assert_eq!(
            state.recovery_request(&json!({"op":"groupAdd"})).is_ok(),
            verified
        );
    }
}

const GROUP_ID: &str = "13333333-aaaa-4444-8444-111111111111";
const OU_ID: &str = "24444444-bbbb-4333-8555-222222222222";

fn create_form() -> Value {
    json!({"op":"prepareGroupCreate","name":"Lecture","account":"g-lecture","description":"Accès en lecture","scope":"global","category":"security"})
}
fn group_container(state: &mut State) -> Value {
    let base = &crate::enterprise::active().scope;
    state.run(&json!({"op":"tree"}),&[],&[],&mut |_|Ok(json!({"op":"tree","base":base,"rows":[{"kind":"ou","id":OU_ID,"name":"Équipes","dn":format!("OU=Équipes,{base}")}]}))).unwrap();
    local(state, json!({"op":"branch","key":"1"}), &[])
}
fn inspected(req: &Value) -> Data {
    assert_eq!(req["action"], "DirectoryGroupInspect");
    Ok(
        json!({"parentId":OU_ID,"id":req["object"]["id"],"stamp":"36666666-abcd-4555-8666-111111111111:120",
        "groupType":i32::MIN|2,"description":"Accès en lecture"}),
    )
}
fn group_views(views: &mut Value) {
    let mut state = State::default();
    let mut save = |key: &str, mut v: Value| {
        v["module"] = json!("Annuaire");
        v["revision"] = json!(0);
        views[key] = v;
    };
    save("groupOu", group_container(&mut state));
    let prepare = state.run(&create_form(), &[], &[], &mut inspected).unwrap();
    save("groupCreatePlan", prepare);
    let command = json!({"op":"groupCreate"});
    let req = state.recovery_request(&command).unwrap();
    assert_eq!(req["object"]["parentId"], OU_ID);
    assert_eq!(req["object"]["groupType"], i32::MIN | 2);
    assert!(state
        .recovery_request(&json!({"op":"groupCreate","id":GROUP_ID}))
        .is_err());
    let mut calls = 0;
    let group = json!({"id":GROUP_ID,"name":"Lecture","account":"g-lecture","kind":"group","dn":req["object"]["dn"],
        "members":[],"membersPartial":true,"groups":[],"groupsPartial":true,"description":"Accès en lecture","groupType":i32::MIN|2});
    let view = state
        .run(&command, &[], &[], &mut |q| {
            calls += 1;
            if calls == 1 {
                assert_eq!(q, &req);
                return Ok(json!({"verified":true,"id":GROUP_ID,"message":"Groupe créé et relu."}));
            }
            assert_eq!(q["action"], "DirectoryBrowse");
            assert_eq!(q["id"], GROUP_ID);
            assert_eq!(q["op"], if calls == 2 { "identity" } else { "detail" });
            Ok(answer(
                if calls == 2 { "list" } else { "detail" },
                std::slice::from_ref(&group),
            ))
        })
        .unwrap();
    assert_eq!(calls, 3);
    assert_eq!(view["verified"], true);
    assert!(field(&view, "html").contains("prepareGroupDelete"));
    save("groupCard", view);
    assert!(state.recovery_request(&command).is_err());
    let prepare = state
        .run(
            &json!({"op":"prepareGroupDelete"}),
            &[],
            &[],
            &mut inspected,
        )
        .unwrap();
    save("groupDeletePlan", prepare);
    let command = json!({"op":"groupDelete"});
    let expected = state.recovery_request(&command).unwrap();
    assert_eq!(expected["object"]["id"], GROUP_ID);
    assert!(state
        .recovery_request(&json!({"op":"groupCreate"}))
        .is_err());
    let mut writes = 0;
    let result = state
        .run(&command, &[], &[], &mut |q| {
            writes += 1;
            assert_eq!(q, &expected);
            Ok(json!({"verified":true,"id":GROUP_ID,"message":"Suppression vérifiée."}))
        })
        .unwrap();
    assert_eq!(result["verified"], true);
    assert_eq!(writes, 1);
    assert!(
        state.detail.is_none()
            && state.current().is_none()
            && state.recovery_request(&command).is_err()
    );
}

#[test]
fn group_identity_is_bound_to_the_tree_and_confirmed_once() {
    group_views(&mut json!({}));
}

#[test]
fn interrupted_group_write_is_unknown_and_cannot_be_replayed() {
    for refused in [false, true] {
        let mut state = State::default();
        group_container(&mut state);
        state.run(&create_form(), &[], &[], &mut inspected).unwrap();
        let command = json!({"op":"groupCreate"});
        let result = state
            .run(&command, &[], &[], &mut |_| {
                if refused {
                    Ok(json!({"verified":false,"refused":true,"message":"Refus explicite"}))
                } else {
                    Err("Session interrompue.".into())
                }
            })
            .unwrap();
        assert_eq!(result["verified"], false);
        assert_eq!(result["failed"], refused);
        if !refused {
            assert!(field(&result, "message").contains("Ne relancez pas"));
        }
        assert!(state.run(&command, &[], &[], &mut no_network).is_err());
    }
}

#[test]
fn group_preview_expires_on_navigation_cancellation_or_replaced_unit() {
    let mut state = State::default();
    group_container(&mut state);
    let input = create_form();
    let command = json!({"op":"groupCreate"});
    for action in [
        json!({"op":"cancelGroupPlan"}),
        json!({"op":"history"}),
        json!({"op":"branch","key":"0"}),
    ] {
        state.run(&input, &[], &[], &mut inspected).unwrap();
        assert!(state.recovery_request(&command).is_ok());
        local(&mut state, action, &[]);
        assert!(state.recovery_request(&command).is_err());
        local(&mut state, json!({"op":"search"}), &[]);
    }
    local(&mut state, json!({"op":"branch","key":"1"}), &[]);
    state.run(&input, &[], &[], &mut inspected).unwrap();
    state.branches[1].guid = GROUP_ID.to_owned();
    assert!(state.recovery_request(&command).is_err());
    assert!(state.run(&input, &[], &[], &mut inspected).is_err());
    assert!(state.group_plan.is_none());
}

#[test]
fn never_send_injected_names_targets_or_a_visible_nonempty_group() {
    let mut state = State::default();
    group_container(&mut state);
    for (key, value) in [
        ("dn", "CN=Injection"),
        ("name", "Test,OU=Test"),
        ("account", "exemple$"),
        ("name", "Test\u{202e}"),
        ("account", "DnsAdmins"),
        ("scope", "foreign"),
        ("category", "0"),
    ] {
        let mut bad = create_form();
        bad[key] = json!(value);
        assert!(state.run(&bad, &[], &[], &mut no_network).is_err(), "{key}");
    }
    let (_, mut group) = relation_pair(true, false);
    group["id"] = json!(GROUP_ID);
    let mut root = State::default();
    let html = account_panel(&mut root, &group);
    assert!(field(&html, "html").contains("data-op=\"prepareGroupDelete\" disabled"));
    assert!(root
        .run(
            &json!({"op":"prepareGroupDelete"}),
            &[],
            &[],
            &mut no_network
        )
        .is_err());
}

#[test]
fn account_inactivity_and_password_horizon_are_distinct_and_combined() {
    let mut a = account(false);
    a["lastLogonDays"] = json!(90);
    a["pwdExpiry"] = json!("soon");
    a["accountExpiry"] = json!("never");
    let mut b = a.clone();
    b["id"] = json!("another");
    b["lastLogonDays"] = Value::Null;
    let mut pc = object(2);
    pc["lastLogonDays"] = json!(91);
    let mut state = State::default();
    list(&mut state, &[a.clone(), b, pc], &[]);
    for (activity, n) in [
        ("userInactive90", 1),
        ("userInactive180", 0),
        ("userUndated", 1),
    ] {
        local(
            &mut state,
            json!({"op":"filter","passwordState":"pwdSoon","userActivity":activity,"expiry":"never"}),
            &[],
        );
        assert_eq!(state.current().unwrap().filtered(&Index::new(&[])).len(), n);
    }
    a["mail"] = json!("contact@example.test");
    a["description"] = json!("<objet>");
    let mut state = State::default();
    let html = account_panel(&mut state, &a);
    assert!(
        field(&html, "html").contains("contact@example.test")
            && field(&html, "html").contains("&lt;objet&gt;")
    );
}

#[test]
fn session_timeline_uses_only_the_same_identity_and_manager_link_uses_the_card() {
    let mut state = State::default();
    let mut user = account(false);
    list(&mut state, &[user.clone()], &[]);
    user["name"] = json!("Nouveau nom");
    user["manager"] = json!(format!(
        "CN=Responsable,{}",
        crate::enterprise::active().scope
    ));
    let html = account_panel(&mut state, &user);
    assert!(field(&html, "html").contains("Historique de cette session · 2"));
    assert!(field(&html, "html").contains("data-op=\"findManager\""));
    let objects = crate::studio::targets(field(&html, "html"));
    let manager = objects.iter().find(|o| o["dn"] == user["manager"]).unwrap();
    assert_eq!(manager["name"], "Responsable");
    assert_eq!(manager["find"], json!(["findManager"]));
    let mut manager = account(false);
    manager["dn"] = user["manager"].clone();
    manager["id"] = json!("42111111-2222-4333-8444-555555555555");
    state
        .run(
            &json!({"op":"findManager","dn":"CN=Autre"}),
            &[],
            &[],
            &mut |q| {
                assert_eq!(q["query"], "Responsable");
                assert_eq!(q["recursive"], false);
                Ok(json!({"op":"list","base":q["base"],"rows":[manager]}))
            },
        )
        .unwrap();
    assert_eq!(state.current().unwrap().rows[0]["id"], manager["id"]);
}
