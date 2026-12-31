use super::*;

fn host(name: &str, id: &str) -> Value {
    json!({"name":name,"fqdn":format!("{name}.wxdemo.local."),"uuid":id})
}
fn plan() -> Value {
    json!({"op":"plan","source":"selection","kind":"P","site":"aa","service":"7X5","start":"001"})
}
fn send(s: &mut State, op: &str, hosts: &[Value]) -> Value {
    s.run(&json!({"op":op}), hosts, &[]).unwrap()
}

#[test]
fn batch_navigation_marks_one_active_tab_and_prioritizes_review() {
    let mut state = generic("wxdemo.local");
    let hosts = [host("PC-A", "a1")];
    let setup = send(&mut state, "setup", &hosts);
    let preview = state
        .run(
            &json!({"op":"preview","source":"paste","names":"PC-A;PC-B"}),
            &hosts,
            &[],
        )
        .unwrap();
    let review = send(&mut state, "appendPreview", &hosts);
    for (view, tab) in [(&setup, "setup"), (&preview, "setup"), (&review, "review")] {
        let html = view["html"].as_str().unwrap();
        assert_eq!(html.matches(r#"aria-pressed="true""#).count(), 1);
        assert!(html.contains(&format!(r#"data-op="{tab}" aria-pressed="true""#)));
        assert_eq!(html.matches(r#"class="card "#).count(), 1);
    }
    let html = preview["html"].as_str().unwrap();
    assert!(html.find("Ajouter au lot").unwrap() < html.find("Corriger la liste").unwrap());
    let html = review["html"].as_str().unwrap();
    assert!(html.find("Vérifier le nom").unwrap() < html.find("Retirer").unwrap());
    assert!(html.find("Voir dans Postes").unwrap() < html.find("Vider le lot").unwrap());
}

#[test]
fn pasted_names_preview_preserves_the_lot_and_only_appends_exact_matches() {
    let mut state = generic("wxdemo.local");
    let hosts = [
        host("PC-A", "a1"),
        host("PC-B", "b1"),
        host("PC-C", "c1"),
        host("pc-c", "c2"),
        host("PC-D", "d1"),
        host("PC-E", "e1"),
        host("PC-F", "{E1}"),
        host("PC-G", "g1"),
    ];
    let prior = json!({"op":"plan","source":"paste","names":"PC-A;NORD"});
    state.run(&prior, &hosts, &[]).unwrap();
    let request = json!({"op":"preview","source":"paste","append":"0",
        "names":"\u{feff}PC-A\r\npc-b.wxdemo.local.\tSUD\nABSENT\nPC-C\nPC-D\npc-d.wxdemo.local\nPC-E\nPC-G;NORD\n\n<script>INVALIDE</script>"});
    let report = state.run(&request, &hosts, &[0, 4]).unwrap();
    let html = report["html"].as_str().unwrap();
    for label in [
        "Prêts à ajouter · 1",
        "Déjà dans le lot · 1",
        "Absents du parc · 1",
        "Identités ambiguës · 2",
        "Doublons de la liste · 2",
        "À corriger · 2",
        "<td>10</td>",
        "Ajouter au lot · 1",
    ] {
        assert!(html.contains(label), "{label}");
    }
    assert!(
        !html.contains("INVALIDE")
            && !html.contains("data-host=")
            && !html.contains("data-rename=")
    );
    assert!(report["focus"].is_null() && report["export"].is_null());
    assert_eq!(state.plan.rows.len(), 1);
    state
        .run(&json!({"op":"filter","status":"missing"}), &hosts, &[])
        .unwrap();
    assert!(state
        .run(
            &json!({"op":"appendPreview","target":"INJECTE"}),
            &hosts,
            &[]
        )
        .is_err());
    send(&mut state, "appendPreview", &hosts);
    assert_eq!(state.plan.rows.len(), 2);
    assert_eq!(state.plan.rows[0].label(), "NORD");
    assert_eq!(state.plan.rows[1].label(), "SUD");
    assert!(state
        .run(&json!({"op":"appendPreview"}), &hosts, &[])
        .is_err());
    send(&mut state, "undo", &hosts);
    assert_eq!(state.plan.rows.len(), 1);
}

#[test]
fn pasted_preview_cannot_redirect_a_host_or_claim_a_newly_occupied_name() {
    let hosts = [host("PC-A", "U1"), host("PC-B", "U2")];
    let mut state = generic("wxdemo.local");
    let request = json!({"op":"preview","source":"paste","names":"PC-A;NORD\nPC-B;SUD"});
    state.run(&request, &hosts, &[]).unwrap();
    for changed in [
        vec![host("PC-A", "OTHER"), hosts[1].clone()],
        vec![hosts[0].clone(), hosts[1].clone(), host("SUD", "U3")],
        vec![host("NORD", "U1"), hosts[1].clone()],
    ] {
        let report = send(&mut state, "open", &changed);
        assert!(!report["html"].as_str().unwrap().contains("appendPreview"));
        assert!(state
            .run(&json!({"op":"appendPreview"}), &changed, &[])
            .is_err());
        assert!(state.plan.rows.is_empty());
    }
    send(&mut state, "setup", &hosts);
    assert!(state
        .run(&json!({"op":"appendPreview"}), &hosts, &[])
        .is_err());
}

#[test]
fn preview_pages_and_filters_never_truncate_the_accepted_rows() {
    let mut state = generic("");
    let hosts: Vec<_> = (0..41)
        .map(|i| host(&format!("PC-{i}"), &format!("U{i}")))
        .collect();
    let names = hosts
        .iter()
        .map(|h| field(h, "name"))
        .collect::<Vec<_>>()
        .join("\n");
    let req = json!({"op":"preview","source":"paste","names":names});
    state.run(&req, &hosts, &[]).unwrap();
    let second = send(&mut state, "next", &hosts);
    assert!(second["html"].as_str().unwrap().contains("Page 2 sur 2"));
    let first = send(&mut state, "unfilter", &hosts);
    assert!(first["html"]
        .as_str()
        .unwrap()
        .contains("Ajouter au lot · 41"));
    let lot = send(&mut state, "appendPreview", &hosts);
    assert_eq!(state.plan.rows.len(), 41);
    assert!(!lot["html"].as_str().unwrap().contains("data-host="));
    let blocked = state
        .run(
            &json!({"op":"preview","source":"paste","names":"PC-0;NEW\nMISSING"}),
            &hosts,
            &[],
        )
        .unwrap();
    assert!(!blocked["html"].as_str().unwrap().contains("appendPreview"));
    assert!(state
        .run(&json!({"op":"appendPreview"}), &hosts, &[])
        .is_err());
    assert_eq!(state.plan.rows.len(), 41);
}

#[test]
fn host_draft_ignores_selection_preserves_the_lot_and_only_appends_on_demand() {
    let hosts = [host("PC-A", "u1"), host("PC-B", "u2")];
    let mut state = generic("wxdemo.local");
    let first = json!({"op":"plan","source":"paste","names":"PC-A;ATELIER-A"});
    state.run(&first, &hosts, &[]).unwrap();
    let draft = json!({"op":"prepareHost","key":"1"});
    let result = state.run(&draft, &hosts, &[0]).unwrap();
    let html = result["html"].as_str().unwrap();
    assert!(html.contains("pe-host-draft") && html.contains("Préparer le renommage de PC-B"));
    assert!(!html.contains("data-rename=") && !html.contains("u2"));
    assert!(result["focus"].is_null() && result["export"].is_null());
    assert_eq!(state.plan.rows.len(), 1);
    for (name, reason) in [
        ("PC-A", "occupé dans WAPT"),
        ("ATELIER-A", "autre fiche du lot"),
        ("PC-B", "déjà ce nom"),
        ("X;Y", "nom Windows valide"),
    ] {
        let err = state
            .run(&json!({"op":"addHost","target":name}), &hosts, &[])
            .unwrap_err();
        assert!(err.contains(reason), "{err}");
        assert_eq!(state.plan.rows.len(), 1);
    }
    let append = json!({"op":"addHost","target":"atelier-b"});
    let reordered = [hosts[1].clone(), hosts[0].clone()];
    let result = state.run(&append, &reordered, &[1]).unwrap();
    assert!(result["html"].as_str().unwrap().contains("pe-host-current"));
    assert_eq!(state.plan.rows.len(), 2);
    assert_eq!(state.plan.rows[1].label(), "ATELIER-B");
    assert_eq!(state.plan.rows[1].uuid, "U2");
    assert!(state.run(&append, &reordered, &[]).is_err());
    send(&mut state, "undo", &hosts);
    assert_eq!(state.plan.rows.len(), 1);
    assert_eq!(state.plan.rows[0].label(), "ATELIER-A");
}

#[test]
fn host_draft_rejects_replaced_shared_foreign_and_unverified_identities() {
    let mut state = generic("wxdemo.local");
    let draft = json!({"op":"prepareHost","key":"0"});
    let hosts = [host("PC-A", "U1")];
    for k in ["", "00", "-1", "1"] {
        assert!(state
            .run(&json!({"op":"prepareHost","key":k}), &hosts, &[])
            .is_err());
    }
    assert!(generic("").run(&draft, &hosts, &[]).is_err());
    assert!(generic("example.net").run(&draft, &hosts, &[]).is_err());
    state.run(&draft, &hosts, &[]).unwrap();
    for changed in [
        vec![host("PC-A", "U2")],
        vec![host("PC-B", "U1")],
        vec![host("PC-A", "U1"), host("PC-A", "U2")],
        vec![host("PC-A", "U1"), host("PC-B", "U1")],
    ] {
        assert!(!send(&mut state, "open", &changed)["html"]
            .as_str()
            .unwrap()
            .contains("addHost"));
        assert!(state
            .run(&json!({"op":"addHost","target":"ATELIER"}), &changed, &[])
            .is_err());
        assert!(state.plan.rows.is_empty());
    }
}

#[test]
fn reopening_a_host_finds_its_page_even_after_filtering_and_reordering() {
    let mut state = generic("wxdemo.local");
    let mut hosts: Vec<_> = (0..40)
        .map(|i| host(&format!("PC-{i}"), &format!("U{i}")))
        .collect();
    let indices: Vec<_> = (0..hosts.len()).collect();
    state.run(&json!({"op":"plan"}), &hosts, &indices).unwrap();
    state
        .run(&json!({"op":"filter","search":"PC-0"}), &hosts, &[])
        .unwrap();
    hosts.reverse();
    let draft = json!({"op":"prepareHost","key":"0"});
    let res = state.run(&draft, &hosts, &[]).unwrap();
    let html = res["html"].as_str().unwrap();
    assert!(html.contains("Page 2 sur 2") && html.contains("PC-39"));
    assert_eq!(html.matches("pe-host-current").count(), 1);
    assert!(!html.contains("pe-host-draft"));
    assert_eq!(state.plan.rows.len(), 40);
    hosts[0] = host("PC-39", "replaced");
    assert!(state.run(&draft, &hosts, &[]).is_err());
}

#[test]
fn only_the_new_name_on_the_same_uuid_offers_ou_review() {
    let old = [host("PC-A", "U1")];
    let mut state = generic("wxdemo.local");
    let request = json!({"op":"plan","source":"paste","names":"PC-A;ATELIER"});
    state.run(&request, &old, &[]).unwrap();
    let result = send(&mut state, "open", &[host("ATELIER", "U1")]);
    let html = result["html"].as_str().unwrap();
    assert!(html.contains("Vérifier uniquement l’OU"));
    assert!(!html.contains("data-rename=") && !html.contains("data-site="));
    let changed = send(&mut state, "open", &[host("ATELIER", "U2")]);
    assert!(!changed["html"]
        .as_str()
        .unwrap()
        .contains("data-view=\"Ou\""));
    let mut state = State::default();
    state.run(&plan(), &old, &[0]).unwrap();
    let result = send(&mut state, "open", &[host("P990001AA7X5001", "U1")]);
    assert!(result["html"]
        .as_str()
        .unwrap()
        .contains(r#"data-view="Ou" data-site="AA">Vérifier uniquement l’OU"#));
}

#[test]
fn denied_proposals_keep_their_name_and_their_own_exclusions() {
    let hosts = [host("PC-A", "u1"), host("PC-B", "u2")];
    let mut state = State::default();
    let list =
        json!({"op":"plan","source":"paste","names":"PC-A;P990001AA7X5005","exclude":"004-006"});
    let result = state.run(&list, &hosts, &[]).unwrap();
    let html = result["html"].as_str().unwrap();
    assert!(html.contains("Numéro exclu") && html.contains("004-006"));
    assert!(html.contains(r#"value="P990001AA7X5005""#));
    state
        .run(&json!({"op":"prepareHost","key":"1"}), &hosts, &[])
        .unwrap();
    let err = state
        .run(
            &json!({"op":"addHost","target":"P990001AA7X5006"}),
            &hosts,
            &[],
        )
        .unwrap_err();
    assert!(err.contains("Numéro exclu"));
}

#[test]
fn suffixes_exclude_occupied_aliases_and_later_explicit_names() {
    let mut stale = host("P990001AA7X5002", "alias");
    stale["fqdn"] = json!("P990001AA7X5003.wxdemo.local");
    let hosts = [host("pc-nord", "u1"), host("PC-SUD", "u2"), stale];
    let mut p = plan();
    p["source"] = json!("paste");
    p["names"] = json!("PC-NORD.WXDEMO.LOCAL.\r\npc-sud\tP990001AA7X5001");
    p["exclude"] = json!("004-005, 007");
    let mut state = State::default();
    let result = state.run(&p, &hosts, &[]).unwrap();
    assert_eq!(state.plan.rows[0].label(), "P990001AA7X5006");
    assert_eq!(state.plan.rows[1].label(), "P990001AA7X5001");
    let html = result["html"].as_str().unwrap();
    assert!(html.contains(r#"data-host="0" data-view="Renommer" data-rename="P990001AA7X5006""#));
    assert!(result["export"].is_null());
    let pools = Inventory::new(&hosts, Rules::default()).pools(&state.plan.rows);
    let pool = &pools["P990001AA7X5"];
    assert_eq!((pool.occupied, pool.planned, pool.free()), (2, 2, 995));
}

#[test]
fn duplicates_untrusted_names_and_mismatched_domain_are_blocked() {
    let mut other = host("PC-A", "a");
    other["fqdn"] = json!("PC-A.example");
    let hosts = [
        other,
        host("PC-B", "b"),
        host("PC-C", "{B}"),
        host("PC-D", "D"),
        host("pc-d", "E"),
        host("<img/onerror>", "F"),
        host("PC-G", ""),
        host("PC-H", "0"),
    ];
    let mut state = State::default();
    let result = state
        .run(&plan(), &hosts, &[0, 1, 2, 3, 4, 5, 6, 7])
        .unwrap();
    let html = result["html"].as_str().unwrap();
    assert!(!html.contains("<img") && !html.contains("data-host="));
    assert_eq!(state.plan.rows.len(), 8);
    assert!(state.run(&json!({"op":"focus"}), &hosts, &[]).is_err());
    let text = send(&mut state, "export", &hosts);
    assert!(!text["export"].as_str().unwrap().contains("onerror"));
    for s in [
        "1.2.3.4",
        "01",
        "LOCALHOST",
        "École",
        "x.example",
        "PC-A..",
        "\\PC-A",
        "a-",
        "-a",
    ] {
        assert!(Rules::default().parse(s, false).is_none())
    }
}

#[test]
fn reorders_rechecks_by_uuid_and_never_redirects_to_reused_name() {
    let mut state = State::default();
    let hosts = [host("PC-A", "U1"), host("PC-B", "U2")];
    state.run(&plan(), &hosts, &[0]).unwrap();
    let reordered = [hosts[1].clone(), hosts[0].clone()];
    assert_eq!(send(&mut state, "focus", &reordered)["focus"], json!([1]));
    let changed = [host("PC-A", "other")];
    assert!(!send(&mut state, "open", &changed)["html"]
        .as_str()
        .unwrap()
        .contains("data-host="));
    let occupied = [host("P990001AA7X5001", "U2"), hosts[0].clone()];
    assert!(send(&mut state, "open", &occupied)["html"]
        .as_str()
        .unwrap()
        .contains("désormais occupé"));
    let done = [host("P990001AA7X5001", "u1"), host("PC-A", "u2")];
    let result = send(&mut state, "open", &done);
    let html = result["html"].as_str().unwrap();
    assert!(html.contains("Nouveau nom vu dans WAPT") && !html.contains("data-rename="));
    let mut p = plan();
    p["append"] = json!("1");
    p["renumber"] = json!("1");
    state.run(&p, &done, &[0]).unwrap();
    assert!(matches!(state.plan.rows[1].intent, Intent::Issue(_)));
}

#[test]
fn edits_are_local_transactional_and_reversible() {
    let mut state = State::default();
    let hosts = [host("PC-A", "U1"), host("PC-B", "U2")];
    state.run(&plan(), &hosts, &[0]).unwrap();
    let mut p = plan();
    p["append"] = json!("1");
    state.run(&p, &hosts, &[1]).unwrap();
    let edit = |target: &str| json!({"op":"correct","key":"0","target":target});
    assert!(state.run(&edit("P990001AA7X5002"), &hosts, &[]).is_err());
    assert_eq!(state.plan.rows[0].label(), "P990001AA7X5001");
    state.run(&edit("V990001BB222999"), &hosts, &[]).unwrap();
    assert_eq!(state.plan.rows[0].label(), "V990001BB222999");
    send(&mut state, "undo", &hosts);
    assert_eq!(state.plan.rows[0].label(), "P990001AA7X5001");
    send(&mut state, "undo", &hosts);
    assert_eq!(state.plan.rows[0].label(), "V990001BB222999");
    state
        .run(&json!({"op":"drop","key":"1"}), &hosts, &[])
        .unwrap();
    assert_eq!(state.plan.rows.len(), 1);
    send(&mut state, "clear", &hosts);
    send(&mut state, "undo", &hosts);
    assert_eq!(state.plan.rows.len(), 1);
}

#[test]
fn manual_duplicates_exhausted_ranges_and_invalid_settings() {
    let hosts = [host("PC-A", "A"), host("PC-B", "B")];
    let p =
        json!({"op":"plan","source":"paste","names":"PC-A;P990001AA7X5001\nPC-B;P990001AA7X5001"});
    let mut state = State::default();
    state.run(&p, &hosts, &[]).unwrap();
    assert!(state
        .plan
        .rows
        .iter()
        .all(|r| matches!(r.intent, Intent::Issue(_))));
    let mut p = plan();
    p["start"] = json!("999");
    state.run(&p, &hosts, &[0, 1]).unwrap();
    assert_eq!(state.plan.rows[0].label(), "P990001AA7X5999");
    assert!(matches!(state.plan.rows[1].intent, Intent::Issue(_)));
    for (field, val) in [
        ("start", "0"),
        ("site", "Â"),
        ("kind", "N"),
        ("service", "1-2"),
        ("exclude", "100-001"),
    ] {
        let mut bad = plan();
        bad[field] = json!(val);
        assert!(state.run(&bad, &hosts, &[0]).is_err());
        assert_eq!(state.plan.rows[0].label(), "P990001AA7X5999");
    }
}

#[test]
fn move_only_uses_site_instead_of_generating_a_name() {
    let mut h = host("p990001AA808001", "u1");
    h["ou"] = json!("ou=990_XY,ou=sites,OU=WINDOWS 11");
    let mut state = State::default();
    let hosts = [h];
    let res = state
        .run(&json!({"op":"plan","mode":"move"}), &hosts, &[0])
        .unwrap();
    assert!(res["html"]
        .as_str()
        .unwrap()
        .contains(r#"data-view="Ou" data-site="AA""#));
    assert!(!res["html"].as_str().unwrap().contains("data-rename="));
    let view = send(&mut state, "audit", &hosts);
    assert!(view["html"]
        .as_str()
        .unwrap()
        .contains("Site et unité à comparer"));
    assert_eq!(
        model::observed_site(&json!({"ou":"OU=Staging,OU=Postes,DC=example"})),
        Some("PR")
    );
    assert_eq!(
        model::observed_site(&json!({"ou":"OU=AA\\,OU=SITES"})),
        None
    );
}

#[test]
fn large_parc_no_page_limit_in_focus_export_or_capacity() {
    let hosts: Vec<_> = (0..2843)
        .map(|i| host(&format!("PC{i}"), &format!("U{i}")))
        .collect();
    let ids = (0..hosts.len()).collect::<Vec<usize>>();
    let mut state = State::default();
    let html = state.run(&plan(), &hosts, &ids).unwrap();
    assert_eq!(state.plan.rows.len(), 2843);
    assert!(html["html"].as_str().unwrap().contains("Page 1 sur 82"));
    assert_eq!(
        send(&mut state, "focus", &hosts)["focus"]
            .as_array()
            .unwrap()
            .len(),
        999
    );
    let cap = send(&mut state, "capacity", &hosts);
    assert!(cap["html"].as_str().unwrap().contains("Épuisé"));
    // Sans site dans le nom, l’écran affiche « – ». Le fichier garde son écriture.
    let audit = send(&mut state, "audit", &hosts);
    let shown = audit["html"].as_str().unwrap();
    assert!(shown.contains("<td>–</td>") && !shown.contains('—'));
    let focus = send(&mut state, "focus", &hosts);
    assert_eq!(focus["focus"].as_array().unwrap().len(), 2843);
    let result = send(&mut state, "export", &hosts);
    assert!(result["export"]
        .as_str()
        .unwrap()
        .contains("PC2842\t—\t—\t"));
    state
        .run(&json!({"op":"filter","search":"PC2842"}), &hosts, &[])
        .unwrap();
    assert_eq!(send(&mut state, "focus", &hosts)["focus"], json!([2842]));
}

#[test]
fn search_input_remains_plain_text() {
    let mut state = State::default();
    send(&mut state, "audit", &[]);
    let v = state
        .run(
            &json!({"op":"filter","search":"\"><img src=x><script>"}),
            &[],
            &[],
        )
        .unwrap();
    let html = v["html"].as_str().unwrap().to_lowercase();
    assert!(!html.contains("<img") && !html.contains("<script"));
    assert!(html.contains("&quot;&gt;&lt;img"));
}

#[test]
fn capacity_prefills_first_free_without_touching_existing_fiches() {
    let hosts = [
        host("P990001AA7X5001", "U1"),
        host("PC-A", "U2"),
        host("P990001AA7X5004", "U3"),
    ];
    let mut state = State::default();
    state.run(&plan(), &hosts, &[1]).unwrap();
    let series = send(&mut state, "capacity", &hosts);
    assert!(series["html"].as_str().unwrap().contains("003, 005, 006"));
    assert!(state
        .run(&json!({"op":"series","key":"é"}), &hosts, &[])
        .is_err());
    let editor = state
        .run(&json!({"op":"series","key":"P990001AA7X5"}), &hosts, &[])
        .unwrap();
    assert!(editor["html"].as_str().unwrap().contains(r#"value="003""#));
    assert_eq!(state.plan.rows[0].label(), "P990001AA7X5002");
    assert_eq!(state.plan.settings.start, 1);
}

#[test]
fn correction_honors_exclusions_from_the_original_series() {
    let hosts = [host("PC-A", "U1"), host("PC-B", "U2")];
    let mut state = State::default();
    let mut batch = plan();
    batch["exclude"] = json!("003");
    state.run(&batch, &hosts, &[0]).unwrap();
    batch["append"] = json!("1");
    batch["exclude"] = json!("004");
    state.run(&batch, &hosts, &[1]).unwrap();
    let edit = |target: &str| json!({"op":"correct","key":"0","target":target});
    assert!(state.run(&edit("P990001AA7X5003"), &hosts, &[]).is_err());
    state.run(&edit("P990001AA7X5004"), &hosts, &[]).unwrap();
    assert_eq!(state.plan.rows[0].label(), "P990001AA7X5004");
    assert!(state.run(&edit("P990001AA7X5003"), &hosts, &[]).is_err());
}

fn generic(domain: &'static str) -> State {
    State {
        rules: Rules {
            domain,
            lab0: false,
        },
        ..State::default()
    }
}

#[test]
fn generic_selection_reconciles_then_proposes_only_manual_names() {
    let mut s = generic("example.net");
    let hosts = [
        json!({"name":"PC-SUD","fqdn":"pc-sud.EXAMPLE.NET.","uuid":"U1"}),
        json!({"name":"PC-EST","uuid":"U2"}),
    ];
    let begin = send(&mut s, "open", &hosts);
    let html = begin["html"].as_str().unwrap();
    assert!(html.contains("example.net") && !html.contains("990001") && !html.contains("capacity"));
    let v = s
        .run(&json!({"op":"plan","source":"selection"}), &hosts, &[0, 1])
        .unwrap();
    let html = v["html"].as_str().unwrap();
    assert!(html.contains("Correspondance unique") && html.contains("data-op=\"correct\""));
    assert!(!html.contains("data-rename="));
    let v = s
        .run(
            &json!({"op":"correct","key":"0","target":"bureau-14"}),
            &hosts,
            &[],
        )
        .unwrap();
    let html = v["html"].as_str().unwrap();
    assert!(html.contains(r#"data-view="Renommer" data-rename="BUREAU-14""#));
    assert!(!html.contains(r#"data-view="Ou""#));
    assert!(s.run(&json!({"op":"capacity"}), &hosts, &[]).is_err());
    assert!(s.run(&plan(), &hosts, &[0]).is_err());
    assert!(s
        .run(
            &json!({"op":"correct","key":"1","target":"bureau-14"}),
            &hosts,
            &[]
        )
        .is_err());
    let v = s
        .run(
            &json!({"op":"plan","source":"paste","names":"PC-SUD.example.NET;BUREAU-18\nPC-EST"}),
            &hosts,
            &[],
        )
        .unwrap();
    assert!(v["html"].as_str().unwrap().contains("BUREAU-18"));
    assert_eq!(send(&mut s, "focus", &hosts)["focus"], json!([0, 1]));
}
#[test]
fn no_domain_keeps_reconciliation_but_never_opens_remote_actions() {
    let mut s = generic("");
    let hosts = [json!({"name":"PC-SUD","fqdn":"pc-sud.example.net","uuid":"U1"})];
    let v = s
        .run(
            &json!({"op":"plan","source":"paste","names":"PC-SUD\nUNKNOWN"}),
            &hosts,
            &[],
        )
        .unwrap();
    let html = v["html"].as_str().unwrap();
    assert!(
        !html.contains("data-host=")
            && !html.contains("data-rename=")
            && !html.contains("data-op=\"correct\"")
    );
    assert!(html.contains("Poste non trouvé") && html.contains("Correspondance unique"));
    assert_eq!(send(&mut s, "focus", &hosts)["focus"], json!([0]));
    assert!(s
        .run(
            &json!({"op":"correct","key":"0","target":"BUREAU-1"}),
            &hosts,
            &[]
        )
        .is_err());
    assert!(s
        .run(
            &json!({"op":"plan","source":"paste","names":"PC-SUD;BUREAU-1"}),
            &hosts,
            &[]
        )
        .is_err());
}
#[test]
fn generic_target_is_a_windows_name_in_the_verified_domain() {
    let mut s = generic("example.net");
    for name in [
        "localhost",
        "LOOPBACK",
        "NUL",
        "COM6",
        "LPT3",
        "AUX",
        "-PC",
        "PC-",
        "123",
        "PC-1.example.net",
        "127.0.0.1",
        "0X7F000001",
        "PC_01",
        "PC 01",
        "0123456789ABCDEF",
    ] {
        assert!(
            !s.rules.valid_proposal(&name.to_ascii_uppercase()),
            "{name}"
        );
    }
    let hosts = [json!({"name":"PC-SUD","fqdn":"pc-sud.untrusted.example.net","uuid":"U1"})];
    let v = s
        .run(
            &json!({"op":"plan","source":"paste","names":"PC-SUD;BUREAU-1"}),
            &hosts,
            &[],
        )
        .unwrap();
    assert!(v["html"].as_str().unwrap().contains("hors domaine"));
    assert!(!v["html"].as_str().unwrap().contains("data-rename="));
}
