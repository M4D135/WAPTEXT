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
    json!({"op":op,"base":"OU=Paris,DC=example,DC=test","rows":data,"partial":false,"warning":""})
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
