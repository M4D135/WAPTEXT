use super::*;

fn place(name: &str, lat: f64, lon: f64) -> Place {
    Place {
        label: name.into(),
        town: "Ville témoin".into(),
        coords: Some((lat, lon)),
    }
}
fn sample() -> Places {
    BTreeMap::from([
        ("AA".into(), place("Centre", 43.30, 5.37)),
        ("BB".into(), place("Nord", 43.61, 5.1)),
        ("CC".into(), place("Gare", 43.301, 5.371)),
        (
            "@01".into(),
            place("Lieu <img onerror=alert()>", 43.301, 5.371),
        ),
    ])
}
fn hosts() -> Vec<Value> {
    vec![
        json!({"businessSite":"AA","serviceCode":"001","status":"ERROR","audit":"ERROR","reachable":false,"name":"PC-01","user":"jamais"}),
        json!({"businessSite":"AA","status":"OK","reachable":true,"name":"PC-02"}),
        json!({"businessSite":"BB","siteIssue":"Écart nom / OU","name":"PC-03"}),
        json!({"businessSite":"CC","status":"TO-UPGRADE","name":"PC-04"}),
        json!({"businessSite":"DD","name":"PC-05"}),
        json!({"site":"Default-First-Site-Name","siteIssue":"À identifier","name":"PC-06"}),
    ]
}
fn req(s: &mut State, p: &Places, op: &str, key: &str) -> Value {
    s.update(&json!({"op":op,"key":key}), &hosts(), &[], p, "")
        .unwrap()
}
#[test]
fn no_coordinates_never_creates_false_locations() {
    let mut s = State::default();
    let p = Places::new();
    let v = req(&mut s, &p, "open", "");
    let html = v["html"].as_str().unwrap();
    assert!(html.contains("Répartition des postes"));
    assert!(html.contains(r#"data-map-tool="map""#));
    assert!(html.contains("Aucun lieu chargé"));
    assert!(html.contains(r#"data-view="Lieux""#));
    let unlocated = Places::from([(
        "CC".into(),
        Place {
            coords: None,
            ..place("Exemple", 0., 0.)
        },
    )]);
    let other = req(&mut State::default(), &unlocated, "open", "");
    assert!(other["html"]
        .as_str()
        .unwrap()
        .contains("Complétez la latitude"));
    assert!(html.contains("4 sites sans coordonnées · 1 poste sans site identifié"));
    assert!(!html.contains("<circle") && !html.contains("data-op=\"zoom\""));
    assert_eq!(req(&mut s, &p, "focus", "?")["focus"], json!([5]));
    assert!(s
        .update(&json!({"op":"lots","key":"absent"}), &hosts(), &[], &p, "")
        .is_err());
}
#[test]
fn dense_sites_cluster_then_expand_without_position_fabrication() {
    let mut s = State::default();
    let p = sample();
    let result = req(&mut s, &p, "open", "");
    let html = result["html"].as_str().unwrap();
    assert!(html.contains("Agrandir ·") && html.contains("ADMIN EXPRESS COG 2018"));
    assert!(!html.contains("<img") && html.contains("&lt;img"));
    for _ in 0..3 {
        req(&mut s, &p, "zoom", "CC");
    }
    let q = req(&mut s, &p, "site", "@01");
    let html = q["html"].as_str().unwrap();
    assert!(
        html.contains("sans code WAPT associé")
            && html.contains("<circle")
            && html.contains("data-op=\"wide\"")
    );
    assert!(!html.contains("NaN"));
    assert_eq!(s.zoom, 3);
}
#[test]
fn exact_site_scope_sent_to_posts_and_batches() {
    let mut state = State::default();
    let places = sample();
    let site = req(&mut state, &places, "site", "AA");
    let html = site["html"].as_str().unwrap();
    assert!(html.contains(r#"data-op="lots" data-terrain="lots" data-key="AA""#));
    assert!(!html.contains("jamais") && !html.contains("PC-01"));
    assert!(site.get("focus").is_none());
    let hosts = req(&mut state, &places, "focus", "AA");
    let batch = req(&mut state, &places, "lots", "AA");
    assert_eq!(batch["focus"], json!([0, 1]));
    assert_eq!(batch["focus"], hosts["focus"]);
    assert_eq!(batch["label"], hosts["label"]);
    assert_eq!(batch["lots"], true);
    assert!(hosts.get("lots").is_none());
    let empty = req(&mut state, &places, "site", "@01");
    assert!(!empty["html"]
        .as_str()
        .unwrap()
        .contains(r#"data-terrain="lots" data-key="@01""#));
    assert!(state
        .update(
            &json!({"op":"lots","key":"@01"}),
            &self::hosts(),
            &[],
            &places,
            ""
        )
        .is_err());
}
#[test]
fn filtered_rebuild_follows_inventory_not_saved_indices() {
    let mut s = State::default();
    let p = sample();
    req(&mut s, &p, "site", "AA");
    let mut data = hosts();
    let filtered = s
        .update(
            &json!({"op":"filter","reason":"attention","selection":"1"}),
            &data,
            &[0, 1],
            &p,
            "",
        )
        .unwrap();
    let html = filtered["html"].as_str().unwrap();
    assert!(html.contains("1 à examiner") && !html.contains("Lieu &lt;img"));
    data.reverse();
    let v = s
        .update(&json!({"op":"lots","key":"AA"}), &data, &[4, 5], &p, "")
        .unwrap();
    assert_eq!(v["focus"], json!([5]));
    let v = s.update(&json!({"op":"open"}), &data, &[], &p, "").unwrap();
    assert!(v["html"].as_str().unwrap().contains("Aucun poste visible"));
}
#[test]
fn all_2843_fiches_are_included() {
    let mut s = State::default();
    let p = sample();
    let data = vec![json!({"name":"PC","businessSite":"AA"}); 2843];
    let v = s
        .update(&json!({"op":"focus","key":"AA"}), &data, &[], &p, "")
        .unwrap();
    assert_eq!(v["focus"].as_array().unwrap().len(), 2843);
}

#[test]
fn signals_and_unplaced_obey_selection_and_filter() {
    let mut state = State::default();
    let places = sample();
    assert_eq!(
        req(&mut state, &places, "focusFlags", "AA")["focus"],
        json!([0])
    );
    assert_eq!(
        req(&mut state, &places, "focusUnplaced", "")["focus"],
        json!([5, 4])
    );
    state
        .update(
            &json!({"op":"filter","selection":"1"}),
            &hosts(),
            &[1, 4],
            &places,
            "",
        )
        .unwrap();
    let subset = state
        .update(
            &json!({"op":"focusUnplaced"}),
            &hosts(),
            &[1, 4],
            &places,
            "",
        )
        .unwrap();
    assert_eq!(subset["focus"], json!([4]));
    assert!(state
        .update(
            &json!({"op":"focusFlags","key":"AA"}),
            &hosts(),
            &[1, 4],
            &places,
            ""
        )
        .is_err());
}
#[test]
fn sites_proches_autour_du_meridien_180() {
    let mut state = State::default();
    let p = BTreeMap::from([
        ("AA".into(), place("Île A", 10., 179.5)),
        ("BB".into(), place("Île B", 10., -179.5)),
        ("CC".into(), place("Île C", 10., 179.8)),
    ]);
    let view = req(&mut state, &p, "open", "");
    let html = view["html"].as_str().unwrap();
    assert!(html.contains("-180.0000°"));
    for code in ["AA", "BB", "CC"] {
        assert!(html.contains(&format!(r#"data-op="site" data-key="{code}"><title>"#)));
    }
}

#[test]
fn layers_and_navigation_are_reversible_without_changing_the_batch() {
    let places = sample();
    let mut state = State::default();
    let render = |s: &mut State, op: &str, key: &str| {
        req(s, &places, op, key)["html"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    for layer in ["volume", "attention", "status"] {
        let html = render(&mut state, "layer", layer);
        assert!(html.contains(&format!(
            r#"data-op="layer" data-key="{layer}" aria-pressed="true""#
        )));
        assert_eq!(html.matches("data-map-tip").count(), 1);
        assert!(html.contains("geo-communes") && html.contains("INSEE 2018"));
        assert!(!html.contains("https://") && !html.contains("<image"));
    }
    let zoom = render(&mut state, "zoom", "AA");
    let moved = render(&mut state, "pan", "96,0");
    assert_ne!(zoom, moved);
    assert_eq!(zoom, render(&mut state, "pan", "-96,0"));
    assert_eq!(
        req(&mut state, &places, "lots", "AA")["focus"],
        json!([0, 1])
    );
    render(&mut state, "out", "");
    assert_eq!(state.zoom, 0);
    assert_eq!(state.pan, (0, 0));
    assert!(state
        .update(&json!({"op":"pan","key":"1,0"}), &hosts(), &[], &places, "")
        .is_err());
    render(&mut state, "zoom", "AA");
    for key in ["bad", "2000,0", "0,2147483648", "0,0,0"] {
        assert!(state
            .update(&json!({"op":"pan","key":key}), &hosts(), &[], &places, "")
            .is_err());
        assert_eq!(state.pan, (0, 0));
    }
    assert!(state
        .update(
            &json!({"op":"layer","key":"inconnue"}),
            &hosts(),
            &[],
            &places,
            ""
        )
        .is_err());
}

#[test]
fn national_and_foreign_sites_keep_their_coordinates_and_scope() {
    let mut state = State::default();
    let mut places = BTreeMap::from([
        ("AA".into(), place("Ouest", 48.12, -1.7)),
        ("BB".into(), place("Est", 48.58, 7.75)),
        ("CC".into(), place("Sud", 43.30, 5.37)),
    ]);
    let local = req(&mut state, &places, "open", "");
    let html = local["html"].as_str().unwrap();
    assert!(html.contains(r#"class="geo-land""#) && html.contains("geo-names"));
    assert!(!html.contains("geo-communes"));
    places.insert("DD".into(), place("Outre-mer", -20.88, 55.45));
    let remote = req(&mut state, &places, "zoom", "DD");
    let html = remote["html"].as_str().unwrap();
    assert!(html.contains("geo-grid") && !html.contains("geo-land"));
    assert!(html.contains("-20.8800° / 55.4500°"));
    assert_eq!(req(&mut state, &places, "lots", "DD")["focus"], json!([4]));
}

#[test]
fn exact_code_wins_over_ou_names_and_service_even_in_a_subset() {
    let mut state = State::default();
    let mut places = sample();
    places.insert("DD".into(), place("AAA", 43.5, 5.2));
    let mut data = hosts();
    data[2]["site"] = json!("AA");
    data[2]["ouSite"] = json!("AA");
    data[3]["name"] = json!("PC-AA");
    data[4]["serviceCode"] = json!("AAA");
    let filtered = state
        .update(
            &json!({"op":"filter","search":" aa "}),
            &data,
            &[],
            &places,
            "",
        )
        .unwrap();
    let html = filtered["html"].as_str().unwrap();
    assert!(html.contains("Sites par priorité · 1"));
    assert!(html.contains(r#"data-map-tool="list" aria-pressed="true""#));
    assert!(html.contains(r#"data-map-tool="map" aria-pressed="false""#));
    assert_eq!(
        req(&mut state, &places, "lots", "AA")["focus"],
        json!([0, 1])
    );
    let empty = state
        .update(
            &json!({"op":"filter","search":"AA","selection":"1"}),
            &data,
            &[2, 3, 4],
            &places,
            "",
        )
        .unwrap();
    assert!(empty["html"]
        .as_str()
        .unwrap()
        .contains("Afficher tous les lieux"));
    assert!(empty["html"]
        .as_str()
        .unwrap()
        .contains("Aucun poste visible"));
    let free = state
        .update(
            &json!({"op":"filter","search":"PC-AA"}),
            &data,
            &[],
            &places,
            "",
        )
        .unwrap();
    assert!(free["html"]
        .as_str()
        .unwrap()
        .contains(r#"data-op="focus" data-key="CC""#));
}
#[test]
fn recherche_sans_accent_comme_dans_postes() {
    let places = Places::from([("ET".to_owned(), place("Cité Étoile", 46., 3.))]);
    let hosts = [json!({"businessSite":"ET","name":"PC-1"})];
    for search in ["Étoile", "étoile", "etoile", "cite"] {
        let out = State::default()
            .update(&json!({"op":"filter","search":search}), &hosts, &[], &places, "")
            .unwrap();
        let html = out["html"].as_str().unwrap();
        assert!(!html.contains("Aucun poste visible"), "{search}");
    }
}

#[test]
fn chaque_etat_de_la_carte_se_lit_sans_couleur() {
    let places = Places::from([
        ("ER".into(), place("Sud", 43.2, 4.3)),
        ("SI".into(), place("Ouest", 43.9, 4.3)),
        ("OK".into(), place("Est", 43.2, 5.8)),
        ("VI".into(), place("Nord", 43.9, 5.8)),
        ("AU".into(), place("Centre", 43.55, 5.05)),
    ]);
    let hosts = vec![
        json!({"businessSite":"ER","status":"ERROR","name":"PC-01"}),
        json!({"businessSite":"SI","status":"TO-UPGRADE","name":"PC-02"}),
        json!({"businessSite":"OK","status":"OK","reachable":true,"name":"PC-03"}),
        json!({"businessSite":"AU","status":"OK","audit":"ERROR","reachable":true,"name":"PC-04"}),
    ];
    let mut state = State::default();
    let view = state
        .update(&json!({"op":"open"}), &hosts, &[], &places, "")
        .unwrap();
    let html = view["html"].as_str().unwrap();
    let after = |text: &str, from: &str, to: &str| {
        let start = text.find(from).unwrap() + from.len();
        text[start..start + text[start..].find(to).unwrap()].to_owned()
    };
    // Le contour après son point de départ, puis la couleur.
    let shape = |text: &str| {
        let path = after(text, r#"<path d="M"#, r#"" fill"#);
        (
            path[path.find('m').unwrap()..].to_owned(),
            after(text, r#"" fill=""#, "\""),
        )
    };
    let legend = after(html, r#"<div class="geo-legend">"#, "</div>");
    let keys = legend
        .split("<span>")
        .skip(1)
        .map(|part| (after(part, "</svg>", "</span>"), shape(part)))
        .collect::<BTreeMap<_, _>>();
    assert_eq!(keys.len(), 5);
    let outlines = keys.values().map(|(outline, _)| outline.as_str());
    assert_eq!(outlines.collect::<HashSet<_>>().len(), 5);
    for (code, key) in [
        ("ER", "✕ Erreur"),
        ("AU", "✕ Erreur"),
        ("SI", "! Autre signal"),
        ("OK", "✓ Aucun signal"),
        ("VI", "○ Sans poste"),
    ] {
        let pin = after(
            html,
            &format!(r#"data-op="site" data-key="{code}"><title>"#),
            "</g>",
        );
        let (sign, word) = key.split_once(' ').unwrap();
        assert!(
            after(&format!("|{pin}"), "|", "</title>").ends_with(word),
            "{pin}"
        );
        assert!(pin.contains(&format!(">{sign} ")), "{pin}");
        assert_eq!(shape(&pin), keys[key], "{code}");
    }
    // Sans coordonnées, la répartition donne le même mot.
    let listed = State::default()
        .update(&json!({"op":"open"}), &hosts, &[], &Places::new(), "")
        .unwrap();
    assert!(listed["html"]
        .as_str()
        .unwrap()
        .contains("1 poste · ✕ Erreur</strong>"));
}
