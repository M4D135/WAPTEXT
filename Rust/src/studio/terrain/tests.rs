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
fn fiche_imprimee_dit_le_perimetre_et_rien_de_personnel() {
    let mut s = State::default();
    let p = sample();
    let mut data = hosts();
    data[0]["ip"] = json!("192.0.2.7");
    data[0]["uuid"] = json!("SECRET-UUID");
    data[0]["ou"] = json!("OU=SECRET");
    data[0]["model"] = json!("Portable 14");
    data[0]["contact"] = json!("2026-12-28T07:15:12");
    data[1]["model"] = json!("-");
    let mut ask = |form: Value| s.update(&form, &data, &[1], &p, "");
    let v = ask(json!({"op":"sheet","key":"AA"})).unwrap();
    let sheet = &v["sheet"];
    assert_eq!(sheet["title"], "AA · Centre");
    assert_eq!(sheet["scope"], "Tous les postes du site");
    assert_eq!(
        sheet["facts"],
        json!([["Commune", "Ville témoin"], ["Coordonnées", "43.30000° · 5.37000°"]])
    );
    assert_eq!(
        sheet["totals"],
        json!([["Postes", 2], ["À examiner", 1, "renseignements partiels"], ["Erreur WAPT", 1], ["Erreur d’audit", 1, "sur 1 renseigné"], ["À mettre à jour", 0], ["Hors ligne", 1], ["Site à vérifier", 0]])
    );
    assert_eq!(
        sheet["sections"][0]["rows"],
        json!([["PC-01", "001", "Erreur WAPT, Erreur d’audit, Hors ligne", "2026-12-28T07:15:12", "Portable 14", ""]])
    );
    // Le poste sans service ni modèle compte, sous une valeur absente et en dernier.
    assert_eq!(sheet["sections"][1]["rows"], json!([["001", 1], ["", 1]]));
    assert_eq!(sheet["sections"][2]["rows"], json!([["Portable 14", 1], ["", 1]]));
    let printed = sheet.to_string();
    for private in ["jamais", "192.0.2.7", "SECRET", "itin", "http"] {
        assert!(!printed.contains(private), "{private}");
    }
    assert!(v["html"].as_str().unwrap().contains(r#"data-op="sheet" data-key="AA""#));
    // Le filtre de la carte réduit la fiche et s’y lit.
    ask(json!({"op":"filter","reason":"error","search":"aa","selection":""})).unwrap();
    let v = ask(json!({"op":"sheet","key":"AA"})).unwrap();
    assert_eq!(v["sheet"]["scope"], "Filtre de la carte · Erreur WAPT · recherche « AA »");
    assert_eq!(v["sheet"]["totals"][0], json!(["Postes", 1]));
    // Un site masqué ou inconnu ne donne pas une fiche vide.
    assert_eq!(ask(json!({"op":"sheet","key":"BB"})).unwrap_err(), HIDDEN);
    assert_eq!(ask(json!({"op":"sheet","key":"ZZ"})).unwrap_err(), STALE);
}
#[test]
fn fiche_imprimee_ne_change_pas_une_absence_en_zero() {
    let mut s = State::default();
    let p = sample();
    let data = vec![
        json!({"businessSite":"CC","name":"PC-1","siteIssue":"Écart nom / OU"}),
        json!({"businessSite":"BB","status":"OK","reachable":true,"audit":"unknown","fqdn":"pc-2.invalid"}),
        json!({"name":"PC-3","status":"OK","reachable":true,"audit":"OK"}),
    ];
    let mut sheet = |key: &str| s.update(&json!({"op":"sheet","key":key}), &data, &[], &p, "").unwrap()["sheet"].take();
    // Rien n’est communiqué sauf l’écart de site. Il reste compté, le reste est inconnu.
    let v = sheet("CC");
    assert_eq!(
        v["totals"],
        json!([["Postes", 1], ["À examiner", 1, "renseignements partiels"], ["Erreur WAPT", null], ["Erreur d’audit", null], ["À mettre à jour", null], ["Hors ligne", null], ["Site à vérifier", 1]])
    );
    assert_eq!(v["sections"][0]["rows"][0][2], "Site à vérifier (Écart nom / OU)");
    assert_eq!(
        v["notes"],
        json!(["Non communiqué pour ces postes : état WAPT, audit, connexion.", "Un même poste peut avoir plusieurs motifs."])
    );
    // Un seul renseignement manque : zéro signal ne se conclut pas.
    let v = sheet("BB");
    assert_eq!(v["totals"][1], json!(["À examiner", null]));
    assert_eq!(v["totals"][2], json!(["Erreur WAPT", 0]));
    assert_eq!(v["sections"][0]["empty"], "Aucun signal dans ce qui a été communiqué.");
    // Un lieu sans code n’a pas zéro poste. Ils ne sont pas connus.
    let v = sheet("@01");
    assert_eq!(v["title"], "Lieu <img onerror=alert()>");
    assert!(v["totals"].as_array().unwrap().iter().all(|t| t[1].is_null()));
    assert_eq!(v["notes"][0], "Aucun code WAPT n’est associé à ce lieu. Ses postes ne sont pas connus.");
    // Un poste sans site a sa fiche, sans lieu ni coordonnées.
    let v = sheet("?");
    assert_eq!(v["title"], "À identifier");
    assert_eq!(v["facts"], json!([["Commune", ""], ["Coordonnées", ""]]));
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
#[test]
fn fiche_imprimee_dit_sur_combien_de_postes_porte_un_total() {
    let mut s = State::default();
    let p = sample();
    let mut data = (0..10)
        .map(|i| json!({"businessSite":"BB","name":format!("PC-{i}"),"reachable":true,"audit":"OK"}))
        .collect::<Vec<_>>();
    data[0]["status"] = json!("OK");
    let mut sheet = |data: &[Value]| {
        s.update(&json!({"op":"sheet","key":"BB"}), data, &[], &p, "").unwrap()["sheet"].take()
    };
    // Neuf postes sans état WAPT : aucun signal ne veut pas dire que tout va bien.
    let v = sheet(&data);
    assert_eq!(
        v["totals"],
        json!([["Postes", 10], ["À examiner", 0, "renseignements partiels"], ["Erreur WAPT", 0, "sur 1 renseigné"], ["Erreur d’audit", 0], ["À mettre à jour", 0, "sur 1 renseigné"], ["Hors ligne", 0], ["Site à vérifier", 0]])
    );
    assert_eq!(v["sections"][0]["empty"], "Aucun signal dans ce qui a été communiqué.");
    assert_eq!(v["notes"], json!([]));
    // Tout est communiqué : zéro veut dire zéro.
    for h in &mut data {
        h["status"] = json!("OK");
    }
    let v = sheet(&data);
    assert_eq!(v["totals"][1], json!(["À examiner", 0]));
    assert_eq!(v["totals"][2], json!(["Erreur WAPT", 0]));
    assert_eq!(v["sections"][0]["empty"], "Aucun poste à examiner.");
}
#[test]
fn clic_droit_ne_donne_pas_zero_poste_a_un_lieu_sans_code() {
    let v = req(&mut State::default(), &sample(), "open", "");
    let objects = crate::studio::targets(v["html"].as_str().unwrap());
    let object = |code: &str| objects.iter().find(|o| o["code"] == code).unwrap();
    assert_eq!(object("AA")["name"], "AA · Centre · Ville témoin");
    assert_eq!(object("AA")["hosts"], 2);
    // Ses postes ne sont pas connus et son repère interne ne veut rien dire.
    let bare = object("@01");
    assert_eq!(bare["name"], "Lieu <img onerror=alert()> · Ville témoin");
    assert!(bare["hosts"].is_null() && bare["signals"].is_null(), "{bare}");
}

#[test]
fn la_degradation_ne_devine_jamais() {
    let p = sample();
    let layer = |s: &mut State, more: Value| {
        let mut form = json!({"op":"layer","key":"worse"});
        form.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let v = s.update(&form, &hosts(), &[], &p, "").unwrap();
        v["html"].as_str().unwrap().to_owned()
    };
    let base = |total: usize, sites: Value| json!({"base":{"stamp":"30/12/2026 18:24:00","total":total,"sites":sites}});
    let mut s = State { zoom: 3, ..State::default() };
    // AA passe de 0 à 1 erreur, BB n’avait aucun état connu, CC a changé d’effectif.
    let html = layer(&mut s, base(6, json!([["AA", 2, 0], ["BB", 1, null], ["CC", 9, 0]])));
    assert!(html.contains("comparés au relevé du 30/12/2026 18:24:00"));
    assert!(html.contains(">+1</text>") || html.contains("+1"), "{html}");
    assert_eq!(s.change("AA", &s.group(&hosts(), &[], &p)["AA"]), Some(1));
    for code in ["BB", "CC", "@01"] {
        assert_eq!(s.change(code, &s.group(&hosts(), &[], &p)[code]), None, "{code}");
    }
    // Parc entier trop différent, base absente ou abîmée : aucune comparaison, et la carte le dit.
    for more in [base(12, json!([["AA", 2, 0]])), json!({}), json!({"base":{"stamp":"hier","total":6,"sites":[]}})] {
        let html = layer(&mut s, more);
        assert!(s.base.is_none() && html.contains("Aucun relevé précédent comparable"));
        assert!(!html.contains(">+1</text>"));
    }
    // Un filtre de la carte réduit l’effectif : l’écart du site ne se calcule plus.
    layer(&mut s, base(6, json!([["AA", 2, 0]])));
    s.reason = "error".into();
    assert_eq!(s.change("AA", &s.group(&hosts(), &[], &p)["AA"]), None);
}

fn parc(rows: &[(&str, &str, bool, Value)]) -> Vec<Value> {
    rows.iter()
        .enumerate()
        .map(|(i, (site, status, on, failing))| {
            json!({"businessSite":site,"status":status,"audit":"OK","reachable":on,"name":format!("PC-{i}"),"failing":failing})
        })
        .collect()
}
fn ask(s: &mut State, hosts: &[Value], op: &str, key: &str) -> Result<Value, String> {
    s.update(&json!({"op":op,"key":key}), hosts, &[], &sample(), "")
}
#[test]
fn cause_dominante_par_paquet_puis_par_motif() {
    let kit = || json!(["exemple-kit"]);
    let hosts = parc(&[
        ("AA", "ERROR", true, kit()), ("AA", "ERROR", true, json!(["Exemple-Kit", "exemple-kit"])), ("AA", "ERROR", true, json!(["exemple-vpn"])),
        ("AA", "ERROR", true, json!([])), ("AA", "TO-UPGRADE", false, json!([])), ("AA", "OK", false, Value::Null), ("AA", "OK", false, json!([])),
        ("BB", "ERROR", true, json!([])), ("BB", "TO-UPGRADE", true, json!([])), ("CC", "OK", false, json!([])), ("CC", "OK", false, json!([])),
    ]);
    let mut s = State::default();
    let v = ask(&mut s, &hosts, "focusCause", "AA").unwrap();
    // Deux écritures du même nom, un seul paquet. Un poste ne compte qu’une fois.
    assert_eq!(v["focus"], json!([0, 1]));
    assert!(v["label"].as_str().unwrap().to_lowercase().ends_with("paquet exemple-kit"));
    let html = v["html"].as_str().unwrap();
    assert!(html.contains("Voir ces 2 postes") && html.contains("inconnus pour 1 poste.") && !html.contains(r#"data-map-tool="wide""#));
    // Trois postes éteints ne cachent pas les deux du paquet, mais dominent un site sans autre signal.
    assert_eq!(ask(&mut s, &hosts, "focusCause", "CC").unwrap()["focus"], json!([9, 10]));
    // Une erreur et une mise à jour : rien de commun.
    assert!(ask(&mut s, &hosts, "focusCause", "BB").is_err());
    assert!(ask(&mut s, &hosts, "site", "BB").unwrap()["html"].as_str().unwrap().contains("Aucune cause commune"));
    // Paquets non lus : le motif reste, l’écran dit ce qui manque.
    let blind = hosts.iter().cloned().map(|mut h| { h["failing"] = Value::Null; h }).collect::<Vec<_>>();
    let v = ask(&mut s, &blind, "focusCause", "AA").unwrap();
    assert_eq!(v["focus"], json!([0, 1, 2, 3]));
    assert_eq!(v["label"], "Site · AA · Erreur WAPT");
    let html = v["html"].as_str().unwrap();
    assert!(html.contains("Paquets en erreur non lus") && html.contains(r#"data-map-tool="wide""#));
}
#[test]
fn une_cause_isolee_ne_domine_pas() {
    let list = |n: usize| json!([format!("paquet-{n}")]);
    // Deux postes sur sept : moins d’un tiers.
    let mut rows = vec![("AA", "ERROR", true, list(0)), ("AA", "ERROR", true, list(0))];
    rows.extend((1..=5).map(|n| ("AA", "ERROR", true, list(n))));
    assert!(ask(&mut State::default(), &parc(&rows), "focusCause", "AA").is_err());
    rows.pop();
    assert_eq!(ask(&mut State::default(), &parc(&rows), "focusCause", "AA").unwrap()["focus"], json!([0, 1]));
    assert!(ask(&mut State::default(), &parc(&rows[..1]), "focusCause", "AA").is_err());
}
#[test]
fn lot_signal_seul_dit_ce_qu_il_ecarte() {
    // 219 postes, 92 en signal, 3 sans état connu.
    let rows = (0..219).map(|i| ("AA", if i < 92 { "ERROR" } else if i < 95 { "" } else { "OK" }, true, Value::Null)).collect::<Vec<_>>();
    let hosts = parc(&rows);
    let mut s = State::default();
    let v = ask(&mut s, &hosts, "lotsFlags", "AA").unwrap();
    assert_eq!(v["focus"], json!((0..92).collect::<Vec<_>>()));
    assert_eq!(v["lots"], true);
    assert_eq!(v["message"], "92 postes dans le lot, 127 écartés sans signal, dont 3 sans état WAPT connu.");
    assert_eq!(v["label"], "Site · AA · avec signal");
    assert!(ask(&mut s, &parc(&rows[95..]), "lotsFlags", "AA").is_err());
}
#[test]
fn les_sites_en_signal_se_suivent_en_boucle() {
    let ok = |c| (c, "OK", true, Value::Null);
    let bad = |c| (c, "ERROR", true, Value::Null);
    let hosts = parc(&[bad("AA"), bad("AA"), bad("BB"), ok("CC"), bad("DD")]);
    let mut s = State::default();
    let mut seen = vec![];
    for key in ["next", "next", "next", "prev"] {
        ask(&mut s, &hosts, "step", key).unwrap();
        seen.push(s.active.clone());
    }
    assert_eq!(seen, ["BB", "DD", "AA", "DD"]);
    // Depuis un site sans signal, « suivant » rejoint le premier de la liste.
    let html = ask(&mut s, &hosts, "site", "CC").unwrap()["html"].as_str().unwrap().to_owned();
    assert!(html.contains("<small>– sur 3</small>"));
    ask(&mut s, &hosts, "step", "next").unwrap();
    assert_eq!(s.active, "AA");
    assert!(ask(&mut s, &hosts, "step", "ailleurs").is_err());
    let calm = parc(&[ok("AA")]);
    assert!(ask(&mut State::default(), &calm, "step", "next").is_err());
    assert!(!ask(&mut State::default(), &calm, "open", "").unwrap()["html"].as_str().unwrap().contains("geo-step"));
}
#[test]
fn lot_des_sites_filtres_passe_par_un_apercu() {
    let row = |c, status| (c, status, true, Value::Null);
    let hosts = parc(&[row("AA", "ERROR"), row("AA", "OK"), row("BB", "ERROR"), row("CC", "")]);
    let mut s = State::default();
    assert!(ask(&mut s, &hosts, "batchGo", "").is_err());
    let v = ask(&mut s, &hosts, "batch", "signals").unwrap();
    let html = v["html"].as_str().unwrap();
    assert!(v["focus"].is_null() && html.contains("Lot sur 2 sites · aperçu"));
    assert!(html.contains("2 postes dans le lot, 2 écartés sans signal, dont 1 sans état WAPT connu."));
    let v = ask(&mut s, &hosts, "batchGo", "").unwrap();
    assert_eq!((&v["focus"], &v["lots"], &v["label"]), (&json!([0, 2]), &json!(true), &json!("Sites filtrés · avec signal")));
    // Un aperçu ne sert qu’une fois, et aucun autre geste ne le garde.
    assert!(ask(&mut s, &hosts, "batchGo", "").is_err());
    ask(&mut s, &hosts, "batch", "all").unwrap();
    ask(&mut s, &hosts, "site", "AA").unwrap();
    assert!(ask(&mut s, &hosts, "batchGo", "").is_err());
    ask(&mut s, &hosts, "batch", "all").unwrap();
    assert_eq!(ask(&mut s, &hosts, "batchGo", "").unwrap()["focus"], json!([0, 1, 2, 3]));
    // Le parc a changé entre l’aperçu et la confirmation.
    ask(&mut s, &hosts, "batch", "signals").unwrap();
    assert!(ask(&mut s, &hosts[..2], "batchGo", "").unwrap_err().contains("depuis l’aperçu"));
}
#[test]
fn tendance_du_site_seulement_si_elle_se_compare() {
    let hosts = parc(&[("AA", "ERROR", true, Value::Null), ("AA", "OK", false, Value::Null), ("BB", "", true, Value::Null)]);
    let base = json!({"stamp":"30/12/2026 18:24:00","total":3,"sites":[["AA", 2, 0, 1, 1], ["BB", 1, 1, 0, 0], ["CC", 9, 1, 0, 0]]});
    let shown = |more: Value| {
        let mut form = json!({"op":"site","key":"AA","base":base});
        form.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let v = State::default().update(&form, &hosts, &[], &sample(), "").unwrap();
        v["html"].as_str().unwrap().split(r#"<p class="geo-trend">"#).nth(1).unwrap().split("</p>").next().unwrap().to_owned()
    };
    assert_eq!(shown(json!({})), "Depuis le relevé du 30/12/2026 18:24:00 : Erreur WAPT +1 · À mettre à jour −1 · Hors ligne =");
    // État WAPT absent aujourd’hui : seule la connexion se compare.
    assert_eq!(shown(json!({"key":"BB"})), "Depuis le relevé du 30/12/2026 18:24:00 : Hors ligne =");
    assert!(shown(json!({"base":null})).contains("deux relevés complets"));
    // Une recherche de poste réduit le site : l’écart serait faux.
    let mut s = State { search: "PC-0".into(), base: Base::read(&base), ..State::default() };
    let html = s.update(&json!({"op":"site","key":"AA","base":base}), &hosts, &[], &sample(), "").unwrap();
    assert!(html["html"].as_str().unwrap().contains("Le filtre ou l’effectif du site a changé"));
}

#[test]
fn un_service_du_panneau_ouvre_ses_seuls_postes() {
    let rows = |code: &str, service: &str| json!({"businessSite":code,"serviceCode":service,"status":"OK"});
    let hosts = [rows("AA", "024"), rows("AA", "024"), rows("AA", "031"), rows("BB", "024"), rows("AA", "")];
    let mut state = State::default();
    let html = ask(&mut state, &hosts, "site", "AA").unwrap()["html"].as_str().unwrap().to_owned();
    assert!(html.contains(r#"data-op="focusService" data-key="AA/024""#) && html.contains(">024 · 2</button>"));
    let got = ask(&mut state, &hosts, "focusService", "AA/024").unwrap();
    assert_eq!((&got["focus"], &got["label"]), (&json!([0, 1]), &json!("Site · AA · service 024")));
    // Un service absent ou vide n’ouvre jamais tout le site.
    for key in ["AA/", "AA/999", "AA", "ZZ/024", ""] {
        assert!(ask(&mut state, &hosts, "focusService", key).is_err(), "{key}");
    }
}

#[test]
fn les_postes_coches_se_voient_malgre_le_filtre() {
    let places = sample();
    let hosts = [json!({"businessSite":"AA","status":"ERROR"}), json!({"businessSite":"AA","status":"OK"}), json!({"businessSite":"BB","status":"ERROR"})];
    let mut state = State::default();
    let see = |s: &mut State, picked: &[usize], reason: &str| {
        let out = s.update(&json!({"op":"filter","reason":reason}), &hosts, picked, &places, "").unwrap();
        out["html"].as_str().unwrap().to_owned()
    };
    let html = see(&mut state, &[0, 1], "error");
    // Liste, panneau du site actif et repère. Le compte porte sur le site entier.
    assert_eq!(html.matches("✓ 2 cochés</span>").count(), 2);
    assert_eq!(html.matches("geo-badge").count(), 1);
    assert!(html.contains("2 déjà cochés"));
    let html = see(&mut state, &[], "error");
    assert!(!html.contains("geo-picked") && !html.contains("geo-badge"));
}

#[test]
fn la_vue_precedente_defait_un_zoom_avec_son_deplacement() {
    let places = sample();
    let mut state = State::default();
    assert!(!req(&mut state, &places, "open", "")["html"].as_str().unwrap().contains("Vue précédente"));
    assert!(state.update(&json!({"op":"back"}), &hosts(), &[], &places, "").is_err());
    req(&mut state, &places, "zoom", "AA");
    req(&mut state, &places, "pan", "96,0");
    let before = (state.zoom, state.center.clone(), state.pan);
    let html = req(&mut state, &places, "zoom", "AA")["html"].as_str().unwrap().to_owned();
    assert!(html.contains("Vue précédente"));
    req(&mut state, &places, "back", "");
    assert_eq!((state.zoom, state.center.clone(), state.pan), before);
    req(&mut state, &places, "back", "");
    assert_eq!((state.zoom, state.pan), (0, (0, 0)));
    assert!(state.trail.is_empty());
    // Un autre filtre part d’une autre vue : l’ancienne ne veut plus rien dire.
    req(&mut state, &places, "zoom", "AA");
    req(&mut state, &places, "filter", "");
    assert!(state.trail.is_empty());
    for _ in 0..30 {
        req(&mut state, &places, "zoom", "AA");
        req(&mut state, &places, "out", "");
    }
    assert_eq!(state.trail.len(), 20);
}

#[test]
fn la_liste_dit_son_rang_son_perimetre_et_les_postes_hors_carte() {
    let places = sample();
    let hosts = [json!({"businessSite":"AA","status":"ERROR"}), json!({"businessSite":"BB","status":"OK"}), json!({"businessSite":"QQ","status":"ERROR"}), json!({"businessSite":"QQ","status":"ERROR"})];
    let mut state = State::default();
    let html = state.update(&json!({"op":"open"}), &hosts, &[], &places, "").unwrap()["html"].as_str().unwrap().to_owned();
    let list = html.split("<tbody>").nth(1).unwrap();
    let at = |code: &str| list.split("<tr").find(|r| r.contains(&format!(r#"data-op="site" data-key="{code}""#))).unwrap().to_owned();
    assert!(at("QQ").contains(r#"<td title="2 avec signal, puis 2 postes">1</td>"#));
    assert!(at("AA").contains(r#"<td title="1 avec signal, puis 1 poste">2</td>"#));
    assert!(at("BB").contains("</td><td>–</td>"));
    assert!(html.contains("le plus de postes avec signal d’abord") && html.contains(r#"data-perimeter="Tous les sites""#));
    assert!(html.contains(r#"data-op="focusUnplaced" data-key="" title="Voir dans Postes" aria-label="Voir les postes hors carte (2)">2</button>"#));
    assert!(html.contains("×4 : 4 lieux regroupés"));
    let html = state.update(&json!({"op":"filter","reason":"error","search":"AA"}), &hosts, &[], &places, "").unwrap()["html"].as_str().unwrap().to_owned();
    assert!(html.contains("Périmètre : Filtre de la carte · Erreur WAPT · recherche « AA »"));
    assert!(!html.contains(r#"data-op="focusUnplaced""#));
}
#[test]
fn la_carte_d_une_presentation_reste_hors_ligne_et_sans_nom_de_poste() {
    let mut state = State { reason: "error".into(), zoom: 2, ..Default::default() };
    let form = json!({"op":"figure"});
    let out = state.update(&form, &hosts(), &[0, 1, 2, 3, 4, 5], &sample(), "").unwrap();
    let f = &out["figure"];
    let pins = f["pins"].as_array().unwrap();
    // Centre et Gare se recouvrent : un seul repère, trois postes. Le filtre de l’écran ne joue pas.
    let seen = |label: &str| pins.iter().find(|p| p["label"] == label).map(|p| p["count"].clone());
    assert_eq!((seen("×2"), seen("BB"), pins.len()), (Some(json!("3")), Some(json!("1")), 2));
    let note = f["note"].as_str().unwrap();
    assert!(note.starts_with("Site de rattachement, pas position du poste · 4 postes · 2 postes hors carte"), "{note}");
    assert!(f["land"].as_array().unwrap().len() >= 10);
    let looks = f["looks"].as_array().unwrap();
    assert!(looks.iter().all(|l| l["points"].as_array().unwrap().len() >= 8));
    assert_eq!(looks[1]["word"], "Erreur");
    let text = out.to_string();
    assert!(!text.contains("PC-0") && !text.contains("http") && !text.contains("jamais"));
    // Le cadrage de l’écran Sites et carte n’a pas bougé.
    assert_eq!((state.reason.as_str(), state.zoom), ("error", 2));
    // Un seul poste du périmètre, puis aucun site placé.
    let one = state.update(&form, &hosts(), &[2], &sample(), "").unwrap();
    assert_eq!(one["figure"]["pins"].as_array().unwrap().len(), 1);
    assert!(state.update(&form, &hosts(), &[4], &sample(), "").is_err());
    crate::presentation_export::build("html", &json!({"title":"Carte","source":"s","date":"d","context":"c","widgets":[],"map":f,
        "slides":[{"title":"Sites","items":[{"id":"m1","kind":"map","x":0,"y":0,"w":100,"h":100}]}]})).unwrap();
}
