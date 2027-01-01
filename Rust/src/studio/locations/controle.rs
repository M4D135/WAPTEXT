//! Contrôle de la liste des lieux : doublons à fusionner, rattachements et origine
//! des codes. Rien n’est écrit ici. Une fusion passe par l’aperçu des lieux.
use super::*;

/// Deux points plus proches que cela désignent sans doute le même lieu.
const NEAR: f64 = 200.0;
/// Au-delà, la liste n’aide plus. Le nombre total reste donné.
const SHOWN: usize = 40;

fn metres(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (x, y) = ((b.0 - a.0).to_radians(), (b.1 - a.1).to_radians());
    let h = (x / 2.0).sin().powi(2)
        + a.0.to_radians().cos() * b.0.to_radians().cos() * (y / 2.0).sin().powi(2);
    2.0 * 6_371_000.0 * h.sqrt().min(1.0).asin()
}
/// Mots du nom, dans l’ordre alphabétique et sans les petits mots de liaison.
fn words(name: &str) -> Vec<String> {
    let mut list = name
        .split(|c: char| !c.is_alphanumeric())
        .map(normalize)
        .filter(|w| !w.is_empty() && !matches!(w.as_str(), "de" | "du" | "des" | "la" | "le" | "les" | "l" | "d"))
        .collect::<Vec<_>>();
    list.sort();
    list
}
fn digits(code: &str) -> String {
    let mut out = String::new();
    for part in code.split_inclusive(|c: char| !c.is_ascii_digit()) {
        let zeros = part.len() - part.trim_start_matches('0').len();
        let only = part.bytes().all(|b| b == b'0');
        out.push_str(&part[if only { zeros - 1 } else { zeros }..]);
    }
    out
}
/// Raison de croire à un doublon. `true` : les deux fiches portent le même nom.
fn reason(a: &Value, b: &Value) -> Option<(String, bool)> {
    let names = merge::tokens(b).map(normalize).collect::<BTreeSet<_>>();
    if let Some(shared) = merge::tokens(a).find(|t| names.contains(&normalize(t))) {
        return Some((format!("Même nom ou même alias, « {shared} »"), true));
    }
    let town = |p: &Value| normalize(string(&p["town"]));
    let same_town = !town(a).is_empty() && town(a) == town(b);
    if same_town && words(string(&a["label"])) == words(string(&b["label"])) {
        return Some(("Même nom dans la même commune".into(), false));
    }
    let (x, y) = (string(&a["code"]), string(&b["code"]));
    if valid_code(x) && valid_code(y) && digits(x) == digits(y) {
        return Some((format!("Codes {x} et {y}, aux zéros près"), false));
    }
    let far = metres(coords(a)?, coords(b)?);
    (far <= NEAR).then(|| (format!("Points à {far:.0} m l’un de l’autre"), false))
}
pub(super) fn duplicates(cfg: &Value, seen: &[String], posts: &[Option<usize>]) -> Value {
    let places = cfg["places"].as_array().map_or(&[][..], Vec::as_slice);
    let mut found = Vec::new();
    for (i, a) in places.iter().enumerate() {
        for (j, b) in places.iter().enumerate().skip(i + 1) {
            // La préproduction reçoit un rattachement. Elle ne se fond pas dans un site.
            if is_preprod(a) || is_preprod(b) {
                continue;
            }
            if let Some((why, sure)) = reason(a, b) {
                let card = |k: usize, p: &Value| {
                    json!({"key":k.to_string(),"label":p["label"],"town":p["town"],"code":seen[k],"posts":posts[k]})
                };
                found.push((!sure, json!({"why":why,"sure":sure,"a":card(i, a),"b":card(j, b)})));
            }
        }
    }
    found.sort_by_key(|f| f.0);
    let total = found.len();
    json!({"total":total,"rows":found.into_iter().take(SHOWN).map(|f| f.1).collect::<Vec<_>>()})
}
/// Réunit deux fiches. La première reste, la seconde complète ses champs vides et lui
/// laisse son nom en alias. Deux codes différents deviennent un rattachement.
pub(super) fn fuse(cfg: &Value, keep: usize, drop: usize, seen: &[Binding]) -> Data {
    let rows = cfg["places"].as_array().ok_or(INVALID)?;
    if keep == drop || keep >= rows.len() || drop >= rows.len() {
        return Err("Choisissez deux lieux différents.".into());
    }
    let (mut kept, mut gone) = (rows[keep].clone(), rows[drop].clone());
    if is_preprod(&kept) || is_preprod(&gone) {
        return Err("Un lieu de préproduction ne se fusionne pas. Rattachez son code au site voulu.".into());
    }
    if [&kept, &gone].iter().any(|p| p["code"] == "-") {
        return Err("L’un des deux lieux est exclu de la détection par un tiret. Corrigez son code avant la fusion.".into());
    }
    // Les codes lus dans les OU comptent aussi : les postes suivent la fiche gardée.
    let (a, b) = (seen[keep].code.as_str(), seen[drop].code.as_str());
    if !a.is_empty() && !b.is_empty() && a != b {
        let mut links = kept["linkedCodes"].as_array().cloned().unwrap_or_default();
        if !links.iter().any(|c| c == b) {
            links.push(json!(b));
        }
        kept["code"] = json!(a);
        kept["linkedCodes"] = json!(links);
        gone["code"] = json!("");
    }
    let old = gone["linkedCodes"].as_array().cloned();
    if let Some(list) = old {
        gone["linkedCodes"] = list.into_iter().filter(|c| c != a).collect();
    }
    if gone.get("siteType").is_some() && kept.get("siteType").is_none() {
        kept["siteType"] = gone["siteType"].clone();
    }
    for key in ["siteType", "preprod"] {
        gone.as_object_mut().ok_or(INVALID)?.remove(key);
    }
    merge::complete(&mut kept, &gone)?;
    let mut next = cfg.clone();
    let list = next["places"].as_array_mut().ok_or(INVALID)?;
    list[keep] = kept;
    list.remove(drop);
    check(&next)?;
    Ok(next)
}
/// Codes envoyés vers un autre site, et codes du relevé que la liste ne connaît pas.
pub(super) fn links(cfg: &Value, hosts: &[Value], seen: &[Binding]) -> Data {
    let routes = linked_codes(cfg)?;
    let places = cfg["places"].as_array().ok_or(INVALID)?;
    let mut posts: BTreeMap<String, usize> = BTreeMap::new();
    for h in hosts {
        *posts.entry(source(h).to_ascii_uppercase()).or_default() += 1;
    }
    let many = |code: &str| (!hosts.is_empty()).then(|| posts.get(code).copied().unwrap_or(0));
    let mut rows = Vec::new();
    for (from, to) in &routes {
        let place = places.iter().find(|p| p["code"] == **to);
        let point = place.and_then(coords);
        let count = many(from);
        let state = if point.is_none() {
            "Destination sans coordonnées"
        } else if count == Some(0) {
            "Aucun poste avec ce code"
        } else {
            "Correct"
        };
        rows.push(json!({"from":from,"to":to,"name":place.map(|p| &p["label"]),"posts":count,
            "point":point.map(|(x, y)| format!("{x:.6} · {y:.6}")),"state":state}));
    }
    let known = seen.iter().map(|b| b.code.as_str()).collect::<BTreeSet<_>>();
    for (code, count) in &posts {
        if !known.contains(code.as_str()) && !routes.contains_key(code.as_str()) {
            let code = if code.is_empty() { "Indéterminé" } else { code };
            rows.push(json!({"from":code,"to":null,"name":null,"posts":count,"point":null,"state":"Aucun lieu avec ce code"}));
        }
    }
    Ok(json!(rows))
}
/// D’où vient le code d’un lieu. La liste enregistrée ne garde pas ce détail : après
/// une réouverture, un code inscrit est dit explicite.
pub(super) fn origin(b: &Binding, known: Option<&&'static str>) -> &'static str {
    match b.why {
        "Manuel" => known.copied().unwrap_or("Explicite"),
        "Libellé de l’OU" => "OU",
        "Désactivé" => "Manuel · exclu de la détection",
        AMBIGUOUS_BINDING => "Indéterminé · conflit à résoudre",
        "Sans correspondance" => "Indéterminé",
        _ => "Indéterminé · code à préciser",
    }
}
/// Codes posés par un aperçu, avec leur origine. Un code inchangé garde la sienne.
pub(super) fn sources(
    before: &Value,
    after: &Value,
    known: &BTreeMap<String, &'static str>,
    why: impl Fn(&Value) -> &'static str,
) -> BTreeMap<String, &'static str> {
    let rows = |v: &Value| v["places"].as_array().cloned().unwrap_or_default();
    let old = rows(before)
        .iter()
        .map(|p| (normalize(string(&p["label"])), string(&p["code"]).to_owned()))
        .collect::<BTreeMap<_, _>>();
    let mut out = BTreeMap::new();
    for p in rows(after) {
        let (name, code) = (normalize(string(&p["label"])), string(&p["code"]));
        if old.get(&name).map(String::as_str) == Some(code) {
            if let Some(kept) = known.get(&name) {
                out.insert(name, *kept);
            }
        } else if valid_code(code) {
            out.insert(name, why(&p));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn place(label: &str, town: &str, code: &str, at: Option<(f64, f64)>) -> Value {
        json!({"label":label,"town":town,"code":code,"aliases":[],"lat":at.map(|p| p.0),"lon":at.map(|p| p.1)})
    }
    fn list(rows: Vec<Value>) -> Value {
        json!({"format":FMT,"places":rows})
    }
    fn found(cfg: &Value) -> Vec<(String, bool)> {
        let n = cfg["places"].as_array().unwrap().len();
        let codes = vec![String::new(); n];
        duplicates(cfg, &codes, &vec![None; n])["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| (string(&r["why"]).to_owned(), r["sure"] == true))
            .collect()
    }
    #[test]
    fn les_doublons_sont_proposes_et_jamais_devines() {
        let mut alias = place("Annexe", "Ville", "B", None);
        alias["aliases"] = json!(["Hôpital-Nord"]);
        let cfg = list(vec![place("Hopital nord", "Ville", "A", None), alias]);
        assert_eq!(found(&cfg), [("Même nom ou même alias, « Hopital nord »".to_owned(), true)]);
        let near = |a, b| found(&list(vec![place("Un", "", "A", a), place("Deux", "", "B", b)]));
        // Métropole, La Réunion et Guyane : la distance ne dépend pas du lieu.
        for (lat, lon) in [(48.0, 2.0), (-21.1, 55.5), (4.9, -52.3)] {
            assert_eq!(near(Some((lat, lon)), Some((lat + 0.001, lon))).len(), 1, "{lat}");
            assert!(near(Some((lat, lon)), Some((lat + 0.002, lon))).is_empty());
        }
        // Un point absent ne ressemble à rien, pas même à un autre point absent.
        assert!(near(None, None).is_empty() && near(Some((48.0, 2.0)), None).is_empty());
        let pair = |a, b| found(&list(vec![a, b])).pop().map(|f| f.1);
        assert_eq!(pair(place("Site du Nord", "Ville", "A", None), place("Nord, site", "VILLE", "B", None)), Some(false));
        assert_eq!(pair(place("Nord", "Ville", "A", None), place("Nord 2", "Autre", "B", None)), None);
        assert_eq!(pair(place("Un", "", "A07", None), place("Deux", "", "A7", None)), Some(false));
        assert_eq!(pair(place("Un", "", "70", None), place("Deux", "", "7", None)), None);
        assert_eq!(pair(place("Un", "", "00", None), place("Deux", "", "0", None)), Some(false));
        let mut staging = place("Un", "", "A07", None);
        staging["preprod"] = json!(true);
        assert_eq!(pair(staging, place("Deux", "", "A7", None)), None);
    }
    #[test]
    fn la_fusion_garde_les_postes_et_les_champs() {
        let mut b = place("Bâtiment B", "Ville", "BB", Some((48.0, 2.0)));
        b["linkedCodes"] = json!(["CC"]);
        b["services"] = json!(["010"]);
        let cfg = list(vec![place("Bâtiment A", "", "AA", None), b, place("Autre", "", "DD", None)]);
        let hosts = [json!({"businessSite":"BB"}), json!({"businessSite":"CC"}), json!({"businessSite":"AA"})];
        let next = fuse(&cfg, 0, 1, &bindings(&cfg, &hosts)).unwrap();
        let kept = &next["places"][0];
        assert_eq!(next["places"].as_array().unwrap().len(), 2);
        assert_eq!((&kept["code"], &kept["town"], &kept["lat"]), (&json!("AA"), &json!("Ville"), &json!(48.0)));
        assert_eq!((&kept["linkedCodes"], &kept["aliases"]), (&json!(["BB", "CC"]), &json!(["Bâtiment B"])));
        assert_eq!(kept["services"], json!(["010"]));
        assert_eq!(counts(&next, &hosts).get("AA"), Some(&3));
        assert!(fuse(&cfg, 1, 1, &bindings(&cfg, &hosts)).is_err());
        assert!(fuse(&cfg, 0, 9, &bindings(&cfg, &hosts)).is_err());
        for (key, value) in [("code", json!("-")), ("preprod", json!(true))] {
            let mut other = cfg.clone();
            other["places"][1]["linkedCodes"] = json!([]);
            other["places"][1][key] = value;
            assert!(fuse(&other, 0, 1, &bindings(&other, &hosts)).is_err(), "{key}");
        }
        // Une fiche gardée sans code prend celui de l’autre.
        let bare = list(vec![place("Un", "", "", None), place("Deux", "", "BB", Some((48.0, 2.0)))]);
        let next = fuse(&bare, 0, 1, &bindings(&bare, &[])).unwrap();
        assert_eq!((&next["places"][0]["code"], &next["places"][0]["lon"]), (&json!("BB"), &json!(2.0)));
        // Le code lu dans l’OU de la fiche retirée reste relié à la fiche gardée.
        let read = list(vec![place("Campus", "", "AA", None), place("Atelier Ouest", "", "", None)]);
        let hosts = [json!({"businessSite":"EE","ouSite":"EE","siteLabelOU":"Atelier Ouest"})];
        let next = fuse(&read, 0, 1, &bindings(&read, &hosts)).unwrap();
        assert_eq!(next["places"][0]["linkedCodes"], json!(["EE"]));
    }
    #[test]
    fn le_controle_dit_ce_qui_manque_sans_inventer_un_zero() {
        let mut a = place("Siège", "", "AA", None);
        a["linkedCodes"] = json!(["BB"]);
        let mut c = place("Nord", "", "CC", Some((48.0, 2.0)));
        c["linkedCodes"] = json!(["DD", "FF"]);
        let cfg = list(vec![a, c]);
        let hosts = [json!({"businessSite":"BB"}), json!({"businessSite":"dd"}), json!({"businessSite":"ZZ"})];
        let rows = links(&cfg, &hosts, &bindings(&cfg, &hosts)).unwrap();
        let said = rows.as_array().unwrap().iter()
            .map(|r| (string(&r["from"]), string(&r["state"]), r["posts"].as_u64())).collect::<Vec<_>>();
        assert_eq!(said, [("BB", "Destination sans coordonnées", Some(1)), ("DD", "Correct", Some(1)),
            ("FF", "Aucun poste avec ce code", Some(0)), ("ZZ", "Aucun lieu avec ce code", Some(1))]);
        // Sans relevé, l’effectif est inconnu.
        let rows = links(&cfg, &[], &bindings(&cfg, &[])).unwrap();
        assert!(rows.as_array().unwrap().iter().all(|r| r["posts"].is_null() && r["state"] != "Aucun poste avec ce code"));
    }
}
