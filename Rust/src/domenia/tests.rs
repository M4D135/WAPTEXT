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
    assert!(!field(&panel, "html").contains("<svg") && field(&panel, "html").contains("&lt;svg"));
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
fn all_pages_contribute_to_postes_and_respect_active_filter() {
    let mut state = State::default();
    let hosts = (1..=2843).map(|i| host(i, "")).collect::<Vec<_>>();
    let mut rows = (1..=2843).map(object).collect::<Vec<_>>();
    rows[1999]["enabled"] = json!(false);
    let panel = list(&mut state, &rows, &hosts);
    assert_eq!(
        field(&panel, "html").matches("data-op=\"peek\"").count(),
        SIZE
    );
    assert_eq!(
        local(&mut state, json!({"op":"focus"}), &hosts)["focus"]
            .as_array()
            .unwrap()
            .len(),
        2843
    );
    let last = local(&mut state, json!({"op":"page","key":"71"}), &hosts);
    assert_eq!(field(&last, "html").matches("data-op=\"peek\"").count(), 3);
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
    if let Some(path) = std::env::var_os("WX_FIXTURES") {
        let mut state = State::default();
        let mut view = account_panel(&mut state, &account(false));
        view["module"] = json!("Annuaire");
        view["revision"] = json!(0);
        views["locked"] = view;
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
