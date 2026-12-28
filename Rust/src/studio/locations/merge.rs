//! Projection des seules colonnes de localisation de GLPI Pilot.
use super::*;

const CSV: &str =
    "CSV GLPI Pilot invalide. Vérifiez le séparateur, les villes, les sites et les coordonnées.";
const CONFLICT: &str =
    "Un code et un libellé désignent des lieux différents. Corrigez le conflit avant la fusion.";

fn glpi(text: &str) -> Data {
    // Champs entre guillemets, doubles guillemets et sauts de ligne selon le format Pilot.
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

pub(super) fn prepare(before: &Value, raw: &str, mode: &str) -> Data {
    let text = raw.trim().trim_start_matches('\u{feff}').trim_start();
    let pilot = !text.starts_with('{');
    let mut pesto = false;
    let incoming: Value = if pilot {
        glpi(text)?
    } else {
        let value: Value = serde_json::from_str(text).map_err(|_| INVALID)?;
        if !crate::master::unique_keys(text) {
            return Err(INVALID.into());
        }
        if value.get("OUSite").is_some() && value.get("format").is_none() {
            pesto = true;
            super::pesto::parse(&value)?
        } else {
            value
        }
    };
    check(&incoming)?;
    unambiguous(&incoming)?;
    if !matches!(mode, "complete" | "keep" | "replace" | "all") {
        return Err("Choix de fusion invalide.".into());
    }
    let old = before["places"].as_array().ok_or(INVALID)?;
    let mut rows = if mode == "all" {
        Vec::new()
    } else {
        old.clone()
    };
    let mut seen = BTreeSet::new();
    for mut item in incoming["places"]
        .as_array()
        .ok_or(INVALID)?
        .iter()
        .cloned()
    {
        let key = normalize(string(&item["label"]));
        let name = old
            .iter()
            .position(|p| normalize(string(&p["label"])) == key);
        if pesto {
            if let Some(i) = name {
                for k in ["town", "lat", "lon"] {
                    item[k] = old[i][k].clone();
                }
            }
        }
        if mode == "all" {
            if pilot {
                if let Some(i) = name.filter(|i| old[*i].get("code").is_some()) {
                    item["code"] = old[i]["code"].clone()
                }
            }
            rows.push(item);
            continue;
        }
        let code = string(&item["code"]);
        let by_code = old
            .iter()
            .position(|p| valid_code(code) && p["code"] == code);
        let Some(i) = name.or(by_code) else {
            rows.push(item);
            continue;
        };
        if name.is_some() && by_code.is_some() && name != by_code || !seen.insert(i) {
            return Err(CONFLICT.into());
        }
        let current = &mut rows[i];
        match mode {
            "keep" => (),
            "replace" => {
                if pilot && current.get("code").is_some() {
                    item["code"] = current["code"].clone()
                }
                if pesto && name.is_none() {
                    return Err(CONFLICT.into());
                }
                *current = item
            }
            _ => {
                if name.is_none() {
                    return Err(CONFLICT.into());
                }
                if string(&current["code"]).is_empty() && !code.is_empty() {
                    current["code"] = item["code"].clone()
                }
                if string(&current["town"]).is_empty() {
                    current["town"] = item["town"].clone();
                }
                if coords(current).is_none() && coords(&item).is_some() {
                    for k in ["lat", "lon"] {
                        current[k] = item[k].clone();
                    }
                }
                let aliases = current["aliases"].as_array_mut().ok_or(INVALID)?;
                for a in item["aliases"].as_array().ok_or(INVALID)? {
                    if !aliases
                        .iter()
                        .any(|e| normalize(string(e)) == normalize(string(a)))
                    {
                        aliases.push(a.clone())
                    }
                }
            }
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
