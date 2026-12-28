//! Projection des seules colonnes de localisation de GLPI Pilot.
use super::*;

const CSV: &str =
    "CSV GLPI Pilot invalide. Vérifiez le séparateur, les villes, les sites et les coordonnées.";

pub(super) fn glpi(text: &str) -> Data {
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
