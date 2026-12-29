//! Projection des colonnes de localisation et fusion des sources locales.
use super::*;

const CSV: &str =
    "CSV de sites invalide. Vérifiez le séparateur, les communes, les sites et les coordonnées.";
const CONFLICT: &str =
    "Un code et un libellé désignent des lieux différents. Corrigez le conflit avant la fusion.";

fn glpi(text: &str) -> Data {
    // Champs entre guillemets, doubles guillemets et sauts de ligne du fichier de lieux.
    let mut chars = text.chars().peekable();
    let mut next = || -> Result<Option<Vec<String>>, String> {
        while matches!(chars.peek(), Some('\r' | '\n')) {
            chars.next();
        }
        if chars.peek().is_none() {
            return Ok(None);
        }
        let mut row = Vec::new();
        loop {
            if row.len() >= 128 {
                return Err(CSV.into());
            }
            let mut field = String::new();
            if chars.peek() == Some(&'"') {
                chars.next();
                loop {
                    match chars.next().ok_or(CSV)? {
                        '"' if chars.peek() == Some(&'"') => {
                            chars.next();
                            field.push('"')
                        }
                        '"' => break,
                        c => field.push(c),
                    }
                }
            } else {
                while let Some(&c) = chars.peek() {
                    if matches!(c, ';' | '\n' | '\r') {
                        break;
                    }
                    if c == '"' {
                        return Err(CSV.into());
                    }
                    chars.next();
                    field.push(c)
                }
            }
            row.push(field.trim().to_owned());
            match chars.next() {
                Some(';') => (),
                Some('\n' | '\r') | None => return Ok(Some(row)),
                _ => return Err(CSV.into()),
            }
        }
    };
    let header = next()?.ok_or(CSV)?;
    let col = |key: &str| {
        let mut matches = header
            .iter()
            .enumerate()
            .filter(|(_, name)| name.eq_ignore_ascii_case(key));
        let (i, _) = matches.next().ok_or(CSV)?;
        if matches.next().is_some() {
            return Err(CSV);
        }
        Ok(i)
    };
    let (kind, id, town, label, alias, lat, lon) = (
        col("Type")?,
        col("Id")?,
        col("VilleId")?,
        col("Nom")?,
        col("Alias")?,
        col("Latitude")?,
        col("Longitude")?,
    );
    let mut towns = BTreeMap::new();
    let mut sites = Vec::new();
    let mut ids = BTreeSet::new();
    while let Some(r) = next()? {
        if r.len() != header.len() {
            return Err(CSV.into());
        }
        match normalize(&r[kind]).as_str() {
            "ville" => {
                if r[id].is_empty() || towns.insert(r[id].clone(), r[label].clone()).is_some() {
                    return Err(CSV.into());
                }
            }
            "site" => {
                if sites.len() >= 250 || r[id].is_empty() || !ids.insert(r[id].clone()) {
                    return Err(CSV.into());
                }
                let number = |i: usize| -> Result<Option<f64>, &str> {
                    if r[i].is_empty() {
                        return Ok(None);
                    }
                    let x = r[i].replace(',', ".").parse::<f64>().map_err(|_| CSV)?;
                    if !x.is_finite() {
                        return Err(CSV);
                    }
                    Ok(Some(x))
                };
                let aliases: Vec<_> = r[alias]
                    .split('|')
                    .map(str::trim)
                    .filter(|a| !a.is_empty())
                    .collect();
                sites.push((r[town].clone(),json!({"label":r[label],"aliases":aliases,"lat":number(lat)?,"lon":number(lon)?})))
            }
            _ => continue,
        }
    }
    if sites.is_empty() {
        return Err(CSV.into());
    }
    let mut places = Vec::new();
    for (id, mut site) in sites {
        site["town"] = if id.is_empty() {
            json!("")
        } else {
            json!(towns.get(&id).ok_or(CSV)?)
        };
        places.push(site)
    }
    Ok(json!({"format":FMT,"places":places}))
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Input {
    Native,
    Directory,
    Geographic,
}

fn project(raw: &str) -> Result<(Value, Input), String> {
    let text = raw.trim().trim_start_matches('\u{feff}').trim_start();
    let (data, kind) = if !text.starts_with('{') {
        (glpi(text)?, Input::Geographic)
    } else {
        let value: Value = serde_json::from_str(text).map_err(|_| INVALID)?;
        if !crate::master::unique_keys(text) {
            return Err(INVALID.into());
        }
        if value["kind"] == "pesto.references" {
            (pesto::references(&value)?, Input::Directory)
        } else if pesto::recognizes(&value) {
            (pesto::parse(&value)?, Input::Directory)
        } else {
            (value, Input::Native)
        }
    };
    check(&data)?;
    unambiguous(&data)?;
    Ok((data, kind))
}

pub(super) fn combine(before: &Value, texts: &[&str], mode: &str) -> Data {
    check(before)?;
    if !matches!(mode, "complete" | "keep" | "replace" | "all") {
        return Err("Choix de fusion invalide.".into());
    }
    let (incoming, kind) = match texts {
        [one] => project(one)?,
        [one, two] => {
            let mut first = project(one)?;
            let mut second = project(two)?;
            // Une projection WAPTEXT-Sites-1 peut déjà avoir perdu la trace
            // du format d'origine. Le lieu géographique reste le libellé
            // principal et le nom de configuration devient alors un alias.
            let geographic = |(data, kind): &(Value, Input)| {
                *kind == Input::Geographic
                    || data["places"].as_array().is_some_and(|rows| {
                        rows.iter()
                            .any(|r| coords(r).is_some() || !string(&r["town"]).is_empty())
                    })
            };
            if !geographic(&first) && geographic(&second) {
                std::mem::swap(&mut first, &mut second)
            }
            (
                merge(&first.0, &second.0, second.1, "complete")?,
                Input::Native,
            )
        }
        _ => return Err("Choisissez une ou deux sources de sites.".into()),
    };
    merge(before, &incoming, kind, mode)
}

#[cfg(test)]
fn prepare(before: &Value, raw: &str, mode: &str) -> Data {
    combine(before, &[raw], mode)
}

fn tokens(v: &Value) -> impl Iterator<Item = &str> {
    std::iter::once(string(&v["label"]))
        .chain(v["aliases"].as_array().into_iter().flatten().map(string))
}
pub(super) const RULES: [&str; 5] = [
    "siteType",
    "preprod",
    "preprodService",
    "services",
    "linkedCodes",
];

fn complete(current: &mut Value, incoming: &Value) -> Result<(), String> {
    let before = string(&current["code"]);
    let after = string(&incoming["code"]);
    if valid_code(before) && valid_code(after) && before != after {
        return Err(CONFLICT.into());
    }
    if before.is_empty() && !after.is_empty() {
        current["code"] = incoming["code"].clone()
    }
    if string(&current["town"]).is_empty() {
        current["town"] = incoming["town"].clone()
    }
    if coords(current).is_none() && coords(incoming).is_some() {
        for key in ["lat", "lon"] {
            current[key] = incoming[key].clone()
        }
    }
    let mut existing = tokens(current).map(normalize).collect::<BTreeSet<_>>();
    let aliases = current["aliases"].as_array_mut().ok_or(INVALID)?;
    for token in tokens(incoming) {
        if existing.insert(normalize(token)) {
            aliases.push(json!(token));
        }
    }
    for key in RULES {
        let Some(value) = incoming.get(key) else {
            continue;
        };
        if current.get(key).is_none() {
            current[key] = value.clone();
        } else if matches!(key, "services" | "linkedCodes") {
            let codes = current[key].as_array_mut().ok_or(INVALID)?;
            for item in value.as_array().ok_or(INVALID)? {
                if !codes.contains(item) {
                    codes.push(item.clone());
                }
            }
        } else if current[key] != *value {
            return Err("Deux règles de préproduction se contredisent pour un site.".into());
        }
    }
    Ok(())
}

fn merge(before: &Value, incoming: &Value, kind: Input, mode: &str) -> Data {
    let old = before["places"].as_array().ok_or(INVALID)?;
    let mut rows = if mode == "all" {
        Vec::new()
    } else {
        old.clone()
    };
    let mut ids: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    for (i, p) in old.iter().enumerate() {
        for token in tokens(p) {
            ids.entry(token.trim().to_lowercase())
                .or_default()
                .insert(i);
        }
    }
    let mut seen = BTreeSet::new();
    for mut item in incoming["places"]
        .as_array()
        .ok_or(INVALID)?
        .iter()
        .cloned()
    {
        let mut matched = BTreeSet::new();
        for token in tokens(&item) {
            if let Some(matches) = ids.get(&token.trim().to_lowercase()) {
                matched.extend(matches.iter().copied());
            }
        }
        let code = string(&item["code"]);
        if let Some(i) = old
            .iter()
            .position(|p| valid_code(code) && p["code"] == code)
        {
            matched.insert(i);
        }
        if matched.len() > 1 {
            return Err(CONFLICT.into());
        }
        let Some(i) = matched.first().copied() else {
            rows.push(item);
            continue;
        };
        if !seen.insert(i) {
            return Err(CONFLICT.into());
        }
        if kind == Input::Directory {
            for k in ["town", "lat", "lon"] {
                item[k] = old[i][k].clone()
            }
        }
        if kind == Input::Geographic {
            for k in RULES.into_iter().chain(["code"]) {
                if let Some(previous) = old[i].get(k) {
                    item[k] = previous.clone()
                }
            }
        }
        match mode {
            "all" => rows.push(item),
            "keep" => (),
            "replace" => rows[i] = item,
            _ => complete(&mut rows[i], &item)?,
        }
    }
    let next = json!({"format":FMT,"places":rows});
    check(&next)?;
    unambiguous(&next)?;
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    const TABLE:&str="\u{feff}Type;Id;VilleId;Nom;Alias;Latitude;Longitude;Contact;Adresse\r\nSite;a;b;\"Île; Ouest\";Ouest | Îlot;43,123;5.25;\"personnel\nprivé\";Rue\r\nVille;b;;Test;;;;;\r\n";
    #[test]
    fn projection_et_fusions_stables() {
        let empty = json!({"format":FMT,"places":[]});
        let mut base = prepare(&empty, TABLE, "complete").unwrap();
        assert_eq!(base["places"][0]["town"], "Test");
        assert_eq!(base["places"][0]["lat"], 43.123);
        assert!(!base.to_string().contains("personnel") && !base.to_string().contains("Rue"));
        base["places"][0]["code"] = json!("AB");
        base["places"][0]["lat"] = json!(45);
        base["places"][0]["aliases"] = json!(["Ancien"]);
        for mode in ["complete", "keep", "replace", "all"] {
            let result = prepare(&base, TABLE, mode).unwrap();
            assert_eq!(result, prepare(&result, TABLE, mode).unwrap());
            assert_eq!(result["places"][0]["code"], "AB");
            assert_eq!(
                result["places"][0]["aliases"].as_array().unwrap().len(),
                match mode {
                    "complete" => 3,
                    "keep" => 1,
                    _ => 2,
                }
            );
            assert_eq!(result, prepare(&result, &result.to_string(), mode).unwrap());
        }
    }
    #[test]
    fn coordonnees_facultatives_et_import_reel_optionnel() {
        let base = json!({"format":FMT,"places":[{"label":"Île; Ouest","town":"","aliases":[],"lat":null,"lon":null,"code":"ZZ"}]});
        check(&base).unwrap();
        let m = prepare(&base, TABLE, "complete").unwrap();
        assert_eq!(m["places"][0]["code"], "ZZ");
        assert_eq!(m["places"][0]["town"], "Test");
        assert_eq!(m["places"][0]["lat"], 43.123);
        if let Some(path) = std::env::var_os("WX_TEST_GLPI_26") {
            let raw = std::fs::read_to_string(path).unwrap();
            let mapped = prepare(&json!({"format":FMT,"places":[]}), &raw, "complete").unwrap();
            assert_eq!(mapped["places"].as_array().unwrap().len(), 26);
            assert_eq!(prepare(&mapped, &raw, "complete").unwrap(), mapped);
        }
    }
    #[test]
    fn lieux_incomplets_sans_coordonnees_et_ambiguite() {
        let empty = json!({"format":FMT,"places":[]});
        let missing = TABLE.replace("43,123;5.25", ";");
        let cfg = prepare(&empty, &missing, "complete").unwrap();
        assert!(cfg["places"][0]["lat"].is_null());
        assert_eq!(cfg, prepare(&cfg, &missing, "complete").unwrap());
        for raw in [
            TABLE.replace("43,123", ""),
            TABLE.replace("43,123;5.25", "NaN;NaN"),
            format!("{TABLE}Site;zz;b;Autre;Ouest;46;1;;\n"),
            cfg.to_string()
                .replace(r#""town":"#, r#""to\u0077n":"X","town":"#),
        ] {
            assert!(prepare(&empty, &raw, "complete").is_err());
        }
    }

    #[test]
    fn rejets() {
        let empty = json!({"format":FMT,"places":[]});
        for bad in [
            TABLE.replace(";a;b;", ";a;c;"),
            TABLE.replace("43,123", "94"),
            TABLE.replace("\"Île", "Île"),
        ] {
            assert!(prepare(&empty, &bad, "all").is_err())
        }
        let mut base = prepare(&empty, TABLE, "all").unwrap();
        base["places"][0]["code"] = json!("A");
        let mut other = base.clone();
        let mut second = base["places"][0].clone();
        second["label"] = json!("Deux");
        second["code"] = json!("B");
        base["places"].as_array_mut().unwrap().push(second);
        other["places"][0]["code"] = json!("B");
        assert!(prepare(&base, &other.to_string(), "replace").is_err())
    }
}

#[cfg(test)]
mod import_tests {
    use super::*;
    fn empty() -> Value {
        json!({"format":FMT,"places":[]})
    }
    fn source() -> Value {
        json!({
            "CONF":[{"PreprodSite":"007","Domaine":"exclu","Prefixe":"exclu","Password":"exclu"}],
            "OUBase":[{"Nom":"PREPROD","OU":"OU=Essai,DC=example,DC=invalid"}],
            "OUSite":[{"Nom":"Atelier","OU":"OU=Essai,DC=example,DC=invalid"}],
            "TAGS":[{"Site":"Atelier","Tag":"AB"},{"Site":"*Atelier*","Tag":"XX"}],
            "NameCatalogue":[{"Site":"AB","Service":"010"},{"Site":"AB","Service":"010"},{"Site":"XY","Service":"999"}]
        })
    }

    #[test]
    fn preproduction_reconcilie_deux_projections_dans_les_deux_sens() {
        let csv="Type;Id;VilleId;Nom;Alias;Latitude;Longitude;Contact;Adresse\nSite;a;b;Campus;Essai;47,25;2,1;exclu;exclu\nVille;b;;Commune;;;;;\n";
        let initial = empty();
        let config = source().to_string();
        let a = prepare_import(&initial, &[csv], "complete")
            .unwrap()
            .to_string();
        let b = prepare_import(&initial, &[&config], "complete")
            .unwrap()
            .to_string();
        let expected = prepare_import(&initial, &[&a, &b], "complete").unwrap();
        assert_eq!(
            expected,
            prepare_import(&initial, &[&b, &a], "complete").unwrap()
        );
        assert_eq!(
            expected,
            prepare_import(&initial, &[csv, &config], "complete").unwrap()
        );
        assert_eq!(
            expected,
            prepare_import(&expected, &[&a, &b], "complete").unwrap()
        );
        assert_eq!(
            expected["places"],
            json!([{
                "code":"AB","label":"Campus","town":"Commune","lat":47.25,"lon":2.1,
                "aliases":["Essai","Atelier"],"siteType":"preprod","preprod":true,
                "preprodService":"007","services":["010"]
            }])
        );
        for term in ["exclu", "DC=", "OU=", "999", "XX"] {
            assert!(!expected.to_string().contains(term))
        }
        let mut html = String::new();
        changes(&mut html, &initial, &expected);
        assert!(html.contains("Préproduction") && html.contains("site AB · service 007"));
        let modified=edited(expected.clone(),&json!({"key":"0","label":"Campus","aliases":"Essai | Atelier","town":"Ville","lat":"47,25","lon":"2.1","code":"AB"})).unwrap();
        assert_eq!(modified["places"][0]["services"], json!(["010"]));
        assert_eq!(modified["places"][0]["preprodService"], "007");
        let typed=edited(expected.clone(),&json!({"key":"0","label":"Campus","siteType":"site","services":"a1 | 001","town":"Ville","code":"AB","preprodService":""})).unwrap();
        assert_eq!(typed["places"][0]["preprod"], false);
        assert_eq!(typed["places"][0]["services"], json!(["A1", "001"]));
        assert!(typed["places"][0].get("preprodService").is_none());
    }
    #[test]
    fn pas_de_rattachement_implicite_par_le_service() {
        let raw = json!({"CONF":[{"PreprodSite":"001"}],"OUSite":[{"Nom":"Autre","OU":"OU=Autre,DC=example"}]});
        let cfg = prepare_import(&empty(), &[&raw.to_string()], "complete").unwrap();
        let place = &cfg["places"][1];
        assert_eq!(place["preprodService"], "001");
        assert_eq!(place["code"], "");
        assert!(place["lat"].is_null());
        let resolved = bindings(
            &cfg,
            &[json!({"ouSite":"VA","siteLabelOU":"Préproduction"})],
        );
        assert!(resolved[1].code.is_empty());
    }
    #[test]
    fn sites_explicites_et_services_du_referentiel() {
        let rules = json!({"V2DirectorySites":[{"Name":"Est","Code":"A1","OU":"OU=Test,DC=example","Id":"exclu"}]});
        let tags = json!({"kind":"pesto.references","schema":1,"version":"test","sites":[{"pattern":"Test","code":"a1"}],"services":[{"site":"A1","code":"007","name":"exclu"}]});
        let result = prepare_import(
            &empty(),
            &[&rules.to_string(), &tags.to_string()],
            "complete",
        )
        .unwrap();
        assert_eq!(result["places"].as_array().unwrap().len(), 1);
        assert_eq!(result["places"][0]["services"], json!(["007"]));
        assert!(!result.to_string().contains("exclu"));
    }
    #[test]
    fn refus_atomique_des_cles_dupliquees_et_des_codes_contradictoires() {
        let cfg = source().to_string();
        let dup = r#"{"CONF":[{"PreprodSite":"001","Preprod\u0053ite":"777"}]}"#;
        for raw in [
            dup.to_owned(),
            cfg.replace("007", "007 / X"),
            cfg.replace("AB", "ZZ"),
            cfg.replace("007", "002"),
        ] {
            assert!(prepare_import(&empty(), &[&cfg, &raw], "complete").is_err());
        }
        let base = prepare_import(&empty(), &[&cfg], "complete").unwrap();
        for (k, v) in [
            ("preprod", json!(false)),
            ("siteType", json!("inconnu")),
            ("services", json!(["001", "001"])),
            ("services", json!(["bad/path"])),
            ("preprodService", json!("0077XYZ")),
        ] {
            let mut candidate = base.clone();
            candidate["places"][0][k] = v;
            assert!(check(&candidate).is_err());
        }
    }

    #[test]
    fn csv_and_site_links_can_be_completed_in_either_order() {
        let csv = "Type;Id;VilleId;Nom;Alias;Latitude;Longitude\nSite;a;;Campus;Essai;47.25;2.1";
        let source = json!({"format":FMT,"places":[
            {"label":"Antenne","town":"","aliases":["Essai"],"code":"AA","linkedCodes":["BB","CC"]}
        ]})
        .to_string();
        let pair = prepare_import(&empty(), &[csv, &source], "complete").unwrap();
        assert_eq!(
            prepare_import(&empty(), &[&source, csv], "complete").unwrap(),
            pair
        );
        for [first, second] in [[csv, source.as_str()], [source.as_str(), csv]] {
            let current = prepare_import(&empty(), &[first], "complete").unwrap();
            let result = prepare_import(&current, &[second], "complete").unwrap();
            assert_eq!(result["places"].as_array().unwrap().len(), 1);
            let row = &result["places"][0];
            assert_eq!(row["linkedCodes"], json!(["BB", "CC"]));
            assert_eq!(row["code"], "AA");
            assert_eq!(coords(row), Some((47.25, 2.1)));
        }
        let mut preview = String::new();
        changes(&mut preview, &empty(), &pair);
        assert!(preview.contains("Rattachements modifiés (2)"));
        assert!(preview.contains("BB</th><td>—</td><td>AA</td>"));
        let mut no_links = pair.clone();
        no_links["places"][0]
            .as_object_mut()
            .unwrap()
            .remove("linkedCodes");
        assert_eq!(
            prepare_import(&pair, &[&no_links.to_string()], "complete").unwrap(),
            pair
        );
    }

    #[test]
    fn complete_linked_codes_retains_label_coordinates_and_rules() {
        let before = json!({"format":FMT,"places":[
            {"code":"AA","label":"Alpha","aliases":[],"town":"Ville","lat":47.1,"lon":3.5,"linkedCodes":["BB"]},
            {"code":"BB","label":"Beta","aliases":[],"town":""}
        ]});
        let incoming=json!({"format":FMT,"places":[
            {"code":"AA","label":"Annexe","aliases":[],"town":"","lat":48.2,"lon":3.4,"linkedCodes":["BB","CC"]}
        ]}).to_string();
        let merged = prepare_import(&before, &[&incoming], "complete").unwrap();
        let first = &merged["places"][0];
        assert_eq!(first["label"], "Alpha");
        assert_eq!(first["aliases"], json!(["Annexe"]));
        assert_eq!(first["linkedCodes"], json!(["BB", "CC"]));
        assert_eq!(coords(first), Some((47.1, 3.5)));
        assert_eq!(merged["places"][1], before["places"][1]);
        assert_eq!(
            merged,
            prepare_import(&merged, &[&incoming], "complete").unwrap()
        );
        assert_eq!(
            merged,
            prepare_import(&empty(), &[&merged.to_string()], "complete").unwrap()
        );
        let conflict = json!({"format":FMT,"places":[
            {"code":"CC","label":"Gamma","town":"","aliases":[],"linkedCodes":["BB"]}
        ]})
        .to_string();
        assert!(prepare_import(&before, &[&conflict], "complete").is_err());
    }
}
