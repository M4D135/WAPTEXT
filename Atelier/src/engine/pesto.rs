//! Projection des sites Pesto sans recopier la configuration ni les chemins LDAP.
use super::{allowed, clean, normalize, text, valid_code, FMT, LIMIT};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const INVALID: &str = "Correspondances de sites invalides. Vérifiez OUSite, Nom et OU.";
const AMBIGUOUS: &str = "Plusieurs sites de l’annuaire partagent un nom, un alias ou un code. Corrigez les doublons avant l’import.";
pub(super) const REFERENCES: &str = "Référentiel de codes invalide. Vérifiez la version, les doublons et les noms de sites. Seuls les noms littéraux sans joker sont acceptés.";

fn name(raw: &str) -> Result<&str, String> {
    let s = raw.trim();
    if !clean(s)
        || normalize(s).is_empty()
        || !s
            .chars()
            .all(|c| c.is_alphanumeric() || " -_'’(),".contains(c))
    {
        return Err(INVALID.into());
    }
    Ok(s)
}

// Le référentiel indépendant de la configuration complète peut aussi contenir
// des services. Seuls les noms littéraux et les codes de sites sont projetés.
pub(super) fn references(value: &Value) -> Result<Value, String> {
    let version = text(&value["version"]);
    if !allowed(value, &["schema", "kind", "version", "sites", "services"])
        || value["kind"] != "pesto.references"
        || value["schema"] != 1
        || version.trim().is_empty()
        || version.chars().any(char::is_control)
    {
        return Err(REFERENCES.into());
    }
    let sites = value["sites"]
        .as_array()
        .filter(|v| (1..=LIMIT).contains(&v.len()))
        .ok_or(REFERENCES)?;
    let mut labels = BTreeSet::new();
    let mut codes = BTreeSet::new();
    let mut places = Vec::with_capacity(sites.len());
    for row in sites {
        let label = name(text(&row["pattern"])).map_err(|_| REFERENCES)?;
        let code = text(&row["code"]).to_ascii_uppercase();
        if !allowed(row, &["pattern", "code"])
            || !valid_code(&code)
            || !labels.insert(normalize(label))
            || !codes.insert(code.clone())
        {
            return Err(REFERENCES.into());
        }
        places.push(json!({"label":label,"code":code}));
    }
    let mut pairs = BTreeSet::new();
    for service in value["services"].as_array().ok_or(REFERENCES)? {
        let fields = ["site", "code", "name"];
        if !allowed(service, &fields)
            || fields.iter().any(|k| text(&service[*k]).trim().is_empty())
            || !pairs.insert((
                text(&service["site"]).trim().to_uppercase(),
                text(&service["code"]).trim().to_uppercase(),
            ))
        {
            return Err(REFERENCES.into());
        }
    }
    Ok(json!({"format":FMT,"places":places}))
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

pub fn parse(value: &Value) -> Result<Value, String> {
    let sites = value["OUSite"]
        .as_array()
        .filter(|v| (1..=250).contains(&v.len()))
        .ok_or(INVALID)?;
    let mut places = vec![];
    let mut names = BTreeMap::new();
    for row in sites {
        let label = name(row["Nom"].as_str().ok_or(INVALID)?)?;
        let alias = leaf(row["OU"].as_str().ok_or(INVALID)?)?;
        let mut aliases = vec![];
        if normalize(&alias) != normalize(label) {
            aliases.push(alias.as_str());
        }
        for token in [label].into_iter().chain(aliases.iter().copied()) {
            if names.insert(normalize(token), places.len()).is_some() {
                return Err(AMBIGUOUS.into());
            }
        }
        places.push(
            json!({"label":label,"aliases":aliases,"town":"","lat":null,"lon":null,"code":""}),
        );
    }
    let mut codes = BTreeSet::new();
    if let Some(tags) = value.get("TAGS") {
        for tag in tags.as_array().filter(|v| v.len() <= 4096).ok_or(INVALID)? {
            // Les motifs Pesto et les rapprochements approximatifs ne donnent aucun code.
            let Ok(site) = name(tag["Site"].as_str().unwrap_or_default()) else {
                continue;
            };
            let Some(&index) = names.get(&normalize(site)) else {
                continue;
            };
            let place = &mut places[index];
            if !std::iter::once(&place["label"])
                .chain(place["aliases"].as_array().unwrap())
                .any(|n| {
                    n.as_str()
                        .is_some_and(|s| s.to_lowercase() == site.to_lowercase())
                })
            {
                continue;
            }
            let code = tag["Tag"]
                .as_str()
                .ok_or(INVALID)?
                .trim()
                .to_ascii_uppercase();
            if !valid_code(&code)
                || code.len() != 2
                || !code.bytes().all(|b| b.is_ascii_uppercase())
            {
                return Err(INVALID.into());
            }
            if place["code"] == code {
                continue;
            }
            if place["code"] != "" || !codes.insert(code.clone()) {
                return Err(AMBIGUOUS.into());
            }
            place["code"] = json!(code);
        }
    }
    Ok(json!({"format":FMT,"places":places}))
}

#[cfg(test)]
mod tests {
    use super::*;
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
