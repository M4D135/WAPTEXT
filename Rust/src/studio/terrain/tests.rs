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
    assert!(html.contains("4 sites sans coordonnées · 1 poste sans site identifié"));
    assert!(!html.contains("<circle") && !html.contains("data-op=\"zoom\""));
    assert_eq!(req(&mut s, &p, "focus", "?")["focus"], json!([5]));
    assert!(s
        .update(&json!({"op":"add","key":"?"}), &hosts(), &[], &p, "")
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
fn route_is_unique_reorderable_and_exports_no_accounts() {
    let mut s = State::default();
    let p = sample();
    for c in ["AA", "BB", "CC", "AA"] {
        req(&mut s, &p, "add", c);
    }
    assert_eq!(s.route, vec!["AA", "BB", "CC"]);
    req(&mut s, &p, "nearest", "");
    assert_eq!(s.route, vec!["AA", "CC", "BB"]);
    assert_eq!(req(&mut s, &p, "route", "")["focus"], json!([0, 1, 3, 2]));
    req(&mut s, &p, "up", "BB");
    req(&mut s, &p, "remove", "CC");
    let output = req(&mut s, &p, "export", "");
    let text = output["export"].as_str().unwrap();
    assert!(
        text.contains("PC-01")
            && text.contains("à vol d’oiseau")
            && !text.contains("PC-04")
            && !text.contains("jamais")
    );
    req(&mut s, &p, "add", "DD");
    assert!(s.length(&p).contains("incomplet"));
    assert!(s.nearest(&p).is_err());
    assert!((distance((0., 0.), (0., 1.)) - 111.195).abs() < 0.01);
}
#[test]
fn filtered_rebuild_follows_inventory_not_saved_indices() {
    let mut s = State::default();
    let p = sample();
    req(&mut s, &p, "add", "AA");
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
        .update(&json!({"op":"route"}), &data, &[4, 5], &p, "")
        .unwrap();
    assert_eq!(v["focus"], json!([5]));
    let v = s.update(&json!({"op":"open"}), &data, &[], &p, "").unwrap();
    assert!(v["html"]
        .as_str()
        .unwrap()
        .contains("Hors filtre ou absent"));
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
fn optimisation_reversible_et_meridien_180() {
    let mut state = State::default();
    let p = BTreeMap::from([
        ("AA".into(), place("Île A", 10., 179.5)),
        ("BB".into(), place("Île B", 10., -179.5)),
        ("CC".into(), place("Île C", 10., 179.8)),
    ]);
    for code in ["AA", "BB", "CC"] {
        req(&mut state, &p, "add", code);
    }
    let proposal = req(&mut state, &p, "nearest", "");
    assert!(proposal["html"].as_str().unwrap().contains("-180.0000°"));
    assert_eq!(state.route, vec!["AA", "CC", "BB"]);
    req(&mut state, &p, "restoreOrder", "");
    assert_eq!(state.route, vec!["AA", "BB", "CC"]);
    req(&mut state, &p, "nearest", "");
    req(&mut state, &p, "remove", "CC");
    assert!(state.previous_order.is_none());
}
