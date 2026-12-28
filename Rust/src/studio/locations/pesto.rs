//! Projection des sites sans recopier la configuration ni les chemins LDAP.
use super::{clean, normalize, valid_code, FMT};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const INVALID: &str = "Correspondances de sites invalides. Vérifiez OUSite, Nom et OU.";
pub(crate) const AMBIGUOUS: &str = "Plusieurs sites de l’annuaire partagent un nom, un alias ou un code. Corrigez les doublons avant l’import.";

fn name(raw: &str) -> Result<&str, String> {
    let s = raw.trim();
    if !clean(s)
        || normalize(s).is_empty()
        || !s
            .chars()
            .all(|c| c.is_alphanumeric() || " -_'’(),&.".contains(c))
    {
        return Err(INVALID.into());
    }
    Ok(s)
}

// Ne projeter que l'OU feuille. La virgule du nom peut être échappée
// sous forme littérale ou hexadécimale. Refuser les autres échappements
// au lieu de découper une portion incertaine du chemin.
fn leaf(raw: &str) -> Result<String, String> {
    if raw.len() > 2048 || raw.contains('+') || raw.chars().any(char::is_control) {
        return Err(INVALID.into());
    }
    let mut result = None;
    let mut domain = false;
    let mut parts = vec![String::new()];
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        let part = parts.last_mut().ok_or(INVALID)?;
        match c {
            ',' => parts.push(String::new()),
            '\\' => match chars.next() {
                Some(',') => part.push(','),
                Some('2') if matches!(chars.next(), Some('c' | 'C')) => part.push(','),
                _ => return Err(INVALID.into()),
            },
            _ => part.push(c),
        }
    }
    for item in parts {
        let (kind, part) = item.trim().split_once('=').ok_or(INVALID)?;
        if kind.eq_ignore_ascii_case("OU") && !domain && !part.is_empty() {
            if result.is_none() {
                result = Some(name(part)?.to_owned());
            }
        } else if kind.eq_ignore_ascii_case("DC") && !part.is_empty() && result.is_some() {
            domain = true;
        } else {
            return Err(INVALID.into());
        }
    }
    result.ok_or_else(|| INVALID.into())
}

pub const REFERENCES: &str = "Référentiel de codes invalide. Vérifiez la version, les doublons et les noms de sites. Seuls les noms littéraux sans joker sont acceptés.";
pub(crate) const SERVICE: &str = "Code service invalide ou ambigu. Vérifiez les paramètres de préproduction et le catalogue des services.";

pub fn recognizes(v: &Value) -> bool {
    v["kind"] == "pesto.configuration" || is_directory(v)
}

fn is_directory(v: &Value) -> bool {
    v.get("format").is_none()
        && v.get("kind").is_none()
        && (["OUSite", "V2DirectorySites", "OUBase", "TAGS"]
            .iter()
            .any(|k| v.get(*k).is_some())
            || v["CONF"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|row| row.get("PreprodSite").is_some())))
}

fn array<'a>(v: &'a Value, k: &str) -> Result<&'a [Value], String> {
    match v.get(k) {
        None => Ok(&[]),
        Some(value) => value
            .as_array()
            .filter(|v| v.len() <= 4096)
            .map(Vec::as_slice)
            .ok_or_else(|| INVALID.into()),
    }
}
fn code(v: &Value) -> Result<String, String> {
    let s = v.as_str().ok_or(INVALID)?.trim().to_ascii_uppercase();
    valid_code(&s).then_some(s).ok_or_else(|| INVALID.into())
}
fn service(v: &Value) -> Result<String, String> {
    code(v)
        .ok()
        .filter(|s| s.len() <= 6)
        .ok_or_else(|| SERVICE.into())
}
fn record(label: &str) -> Value {
    json!({"label":label,"aliases":[],"town":"","lat":null,"lon":null,"code":""})
}
fn add_service(place: &mut Value, s: String) -> Result<(), String> {
    if place.get("services").is_none() {
        place["services"] = json!([])
    }
    let list = place["services"].as_array_mut().ok_or(SERVICE)?;
    if !list.iter().any(|x| *x == s) {
        if list.len() >= 256 {
            return Err(SERVICE.into());
        }
        list.push(json!(s));
    }
    Ok(())
}
fn literal(place: &Value, token: &str) -> bool {
    std::iter::once(&place["label"])
        .chain(place["aliases"].as_array().into_iter().flatten())
        .any(|name| {
            name.as_str()
                .is_some_and(|s| s.to_lowercase() == token.to_lowercase())
        })
}
fn preprod(place: &mut Value) {
    place["preprod"] = json!(true);
    place["siteType"] = json!("preprod");
}
fn alias(place: &mut Value, token: &str) -> Result<(), String> {
    if normalize(token) != normalize(place["label"].as_str().ok_or(INVALID)?)
        && !place["aliases"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .any(|v| v.as_str().is_some_and(|s| normalize(s) == normalize(token)))
    {
        let aliases = place["aliases"].as_array_mut().ok_or(INVALID)?;
        if aliases.len() >= 48 {
            return Err(INVALID.into());
        }
        aliases.push(json!(token));
    }
    Ok(())
}

pub fn references(value: &Value) -> Result<Value, String> {
    fn only(row: &Value, keys: &[&str]) -> bool {
        row.as_object()
            .is_some_and(|obj| obj.keys().all(|k| keys.contains(&k.as_str())))
    }
    if !only(value, &["schema", "kind", "version", "sites", "services"])
        || value["kind"] != "pesto.references"
        || value["schema"] != 1
        || !value["version"]
            .as_str()
            .is_some_and(|s| !s.trim().is_empty() && !s.chars().any(char::is_control))
    {
        return Err(REFERENCES.into());
    }
    let mut places = vec![];
    let mut labels = BTreeSet::new();
    let mut codes = BTreeMap::new();
    for row in value["sites"]
        .as_array()
        .filter(|v| (1..=250).contains(&v.len()))
        .ok_or(REFERENCES)?
    {
        let label = name(row["pattern"].as_str().ok_or(REFERENCES)?).map_err(|_| REFERENCES)?;
        let c = code(&row["code"]).map_err(|_| REFERENCES)?;
        if !only(row, &["pattern", "code"])
            || !labels.insert(normalize(label))
            || codes.insert(c.clone(), places.len()).is_some()
        {
            return Err(REFERENCES.into());
        }
        let mut item = record(label);
        item["code"] = json!(c);
        places.push(item)
    }
    let mut seen = BTreeSet::new();
    for row in value["services"]
        .as_array()
        .filter(|v| v.len() <= 4096)
        .ok_or(REFERENCES)?
    {
        let site = code(&row["site"]).map_err(|_| REFERENCES)?;
        let s = service(&row["code"]).map_err(|_| REFERENCES)?;
        if !only(row, &["name", "site", "code"])
            || !row["name"].as_str().is_some_and(|s| !s.trim().is_empty())
            || !seen.insert((site.clone(), s.clone()))
        {
            return Err(REFERENCES.into());
        }
        if let Some(i) = codes.get(&site) {
            add_service(&mut places[*i], s)?;
        }
    }
    Ok(json!({"format":FMT,"places":places}))
}

pub fn parse(value: &Value) -> Result<Value, String> {
    // L'enveloppe d'export n'est pas réimportée comme profil. Son empreinte
    // et sa version ne font pas autorité pour la projection des seuls sites.
    let value = if value["kind"] == "pesto.configuration" {
        if value["schema"] != 1
            || value.get("format").is_some()
            || !value["version"]
                .as_str()
                .is_some_and(|s| !s.trim().is_empty() && !s.chars().any(char::is_control))
        {
            return Err(INVALID.into());
        }
        &value["configuration"]
    } else {
        value
    };
    if !is_directory(value) {
        return Err(INVALID.into());
    }
    // La valeur historique PreprodSite est une facette SERVICE. Le site
    // se déduit uniquement d'une entrée explicite, jamais de ce numéro.
    let mut pre_service = None;
    for row in array(value, "CONF")? {
        if let Some(v) = row.get("PreprodSite").filter(|v| !v.is_null() && **v != "") {
            let s = service(v)?;
            if pre_service.as_ref().is_some_and(|old| old != &s) {
                return Err(SERVICE.into());
            }
            pre_service = Some(s)
        }
    }
    let mut pre_unit = None;
    for row in array(value, "OUBase")? {
        if row["Nom"]
            .as_str()
            .is_some_and(|s| s.trim().eq_ignore_ascii_case("PREPROD"))
        {
            let dn = row["OU"].as_str().ok_or(INVALID)?.trim();
            leaf(dn)?;
            if pre_unit.replace(dn.to_lowercase()).is_some() {
                return Err(AMBIGUOUS.into());
            }
        }
    }
    let mut places: Vec<Value> = vec![];
    let mut units = BTreeMap::new();
    let mut explicit = BTreeSet::new();
    for key in ["OUSite", "V2DirectorySites"] {
        let v2 = key == "V2DirectorySites";
        for row in array(value, key)? {
            let label = name(
                row[if v2 { "Name" } else { "Nom" }]
                    .as_str()
                    .ok_or(INVALID)?,
            )?;
            let dn = row["OU"].as_str().ok_or(INVALID)?.trim();
            let unit = leaf(dn)?;
            let id = dn.to_lowercase();
            let known = units.get(&id).copied();
            let index = known.unwrap_or(places.len());
            if (v2 && !explicit.insert(index)) || (!v2 && known.is_some()) {
                return Err(AMBIGUOUS.into());
            }
            if known.is_none() {
                if places.len() >= 250 {
                    return Err(INVALID.into());
                }
                units.insert(id.clone(), index);
                places.push(record(label));
            }
            let item = &mut places[index];
            alias(item, label)?;
            alias(item, &unit)?;
            if v2 {
                item["code"] = json!(code(&row["Code"])?);
            }
            if pre_unit.as_ref() == Some(&id) {
                preprod(item)
            }
        }
    }
    // Une base de préproduction isolée doit rester visible sans hériter
    // d'un code ou d'une position provenant d'un autre site.
    if pre_unit.is_some() || pre_service.is_some() {
        let id = pre_unit.as_ref().and_then(|dn| units.get(dn)).copied();
        let index = if let Some(i) = id {
            i
        } else {
            let original = array(value, "OUBase")?.iter().find(|r| {
                r["Nom"]
                    .as_str()
                    .is_some_and(|s| s.trim().eq_ignore_ascii_case("PREPROD"))
            });
            let title = if let Some(base) = original {
                leaf(base["OU"].as_str().ok_or(INVALID)?)?
            } else {
                "Préproduction".to_string()
            };
            let mut item = record(&title);
            preprod(&mut item);
            places.push(item);
            places.len() - 1
        };
        if let Some(s) = pre_service {
            places[index]["preprodService"] = json!(s)
        }
    }
    // Les motifs comportant des jokers ne sont jamais interprétés.
    for tag in array(value, "TAGS")? {
        let Ok(site) = name(tag["Site"].as_str().unwrap_or_default()) else {
            continue;
        };
        let index = match places.iter().position(|row| literal(row, site)) {
            Some(i) => i,
            None if value.get("OUSite").is_none() && value.get("V2DirectorySites").is_none() => {
                if places.len() >= 250 {
                    return Err(INVALID.into());
                }
                places.push(record(site));
                places.len() - 1
            }
            None => continue,
        };
        let c = code(&tag["Tag"])?;
        if places[index]["code"] != "" && places[index]["code"] != c {
            return Err(AMBIGUOUS.into());
        }
        places[index]["code"] = json!(c);
    }
    if places.is_empty() || places.len() > 250 {
        return Err(INVALID.into());
    }
    let mut names = BTreeMap::new();
    let mut codes = BTreeMap::new();
    for (i, p) in places.iter().enumerate() {
        for n in p["aliases"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .chain([&p["label"]])
        {
            if names
                .insert(normalize(n.as_str().ok_or(INVALID)?), i)
                .is_some()
            {
                return Err(AMBIGUOUS.into());
            }
        }
        if let Some(c) = p["code"].as_str().filter(|s| !s.is_empty()) {
            if codes.insert(c.to_owned(), i).is_some() {
                return Err(AMBIGUOUS.into());
            }
        }
    }
    for row in array(value, "NameCatalogue")? {
        let Some(site) = row["Site"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let by_code = codes.get(&site.to_ascii_uppercase()).copied();
        let by_name = names
            .get(&normalize(site))
            .copied()
            .filter(|i| literal(&places[*i], site));
        if by_code.is_some() && by_name.is_some() && by_code != by_name {
            return Err(AMBIGUOUS.into());
        }
        if let Some(index) = by_code.or(by_name) {
            add_service(&mut places[index], service(&row["Service"])?)?;
        }
    }
    Ok(json!({"format":FMT,"places":places}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn enveloppe_de_configuration_et_configuration_directe_equivalentes() {
        let cfg = json!({"OUBase":[{"Nom":"PREPROD","OU":"OU=Pilote,DC=example"}],"CONF":[{"PreprodSite":"007","Domaine":"exclu"}]});
        let mut export = json!({"kind":"pesto.configuration","schema":1,"version":"test","fingerprint":"exclu","configuration":cfg});
        assert!(recognizes(&export));
        let result = parse(&export).unwrap();
        assert_eq!(result, parse(&cfg).unwrap());
        assert_eq!(result["places"][0]["preprodService"], "007");
        assert!(!result.to_string().contains("exclu"));
        export["schema"] = json!(2);
        assert!(parse(&export).is_err());
        export["schema"] = json!(1);
        export["configuration"] = json!({"kind":"pesto.configuration","configuration":cfg});
        assert!(parse(&export).is_err());
    }
    #[test]
    fn projection_stricte() {
        let cfg = json!({"OUSite":[{"Nom":"Atelier","OU":"OU=Nord,OU=Parent,DC=example,DC=invalid","Compte":"exclu"}],"TAGS":[{"Site":"Nord","Tag":"ab"}],"CONF":[{"Domaine":"exclu","Password":"exclu"}]});
        assert_eq!(
            parse(&cfg).unwrap(),
            json!({"format":FMT,"places":[{"label":"Atelier","aliases":["Nord"],"town":"","lat":null,"lon":null,"code":"AB"}]})
        );
    }
    #[test]
    fn virgules_echappees_sans_fuite_du_chemin() {
        for unit in [
            r"OU=École\, Centre,OU=Parent,DC=example",
            r"OU=École\2C Centre,OU=Parent,DC=example",
        ] {
            let places = parse(&json!({"OUSite":[{"Nom":"Campus","OU":unit}],"TAGS":[{"Site":"École, Centre","Tag":"AB"}]})).unwrap();
            assert_eq!(places["places"][0]["aliases"], json!(["École, Centre"]));
            assert_eq!(places["places"][0]["code"], "AB");
            assert!(!places.to_string().contains("Parent"));
        }
        for unit in [
            r"OU=Nord\,OU=Faux,DC=example",
            r"OU=Nord\2Z,DC=example",
            r"OU=Nord\,DC=example",
        ] {
            assert!(leaf(unit).is_err());
        }
    }
    #[test]
    fn sans_code_implicite() {
        let mut cfg =
            json!({"OUSite":[{"Nom":"Est","OU":"OU=Est"}],"TAGS":[{"Site":"*Est*","Tag":"AB"}]});
        assert_eq!(parse(&cfg).unwrap()["places"][0]["code"], "");
        cfg["TAGS"] = json!([{"Site":"Est","Tag":"AB"},{"Site":"Est","Tag":"XX"}]);
        assert!(parse(&cfg).is_err());
    }
    #[test]
    fn refuse_les_collisions_et_les_chemins() {
        for ou in [
            "OU=Nord",
            "CN=Compte,DC=invalid",
            "OU=abc+CN=def",
            "OU=user@example.invalid",
        ] {
            assert!(parse(
                &json!({"OUSite":[{"Nom":"Nord","OU":"OU=Site"},{"Nom":"Sud","OU":ou}]})
            )
            .is_err());
        }
    }
}
