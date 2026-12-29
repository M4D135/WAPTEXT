//! Croisement des lieux avec la préproduction. Le code de service n’est
//! jamais utilisé pour désigner le siège.
use super::{normalize, pesto, valid_code};
use serde_json::{json, Value};

fn names(row: &Value) -> impl Iterator<Item = &str> {
    std::iter::once(&row["label"])
        .chain(row["aliases"].as_array().into_iter().flatten())
        .filter_map(Value::as_str)
}

fn marker(name: &str) -> bool {
    matches!(
        normalize(name).as_str(),
        "siege" | "siegesocial" | "maisonmere"
    )
}

/// Un seul siège explicitement désigné. En l’absence de code déclaré,
/// le préfixe du nom doit être unique, même parmi les alias des autres lieux.
/// L'appelant garde le choix manuel et le profil portable prioritaires.
fn resolve(sites: &mut Value, preferred: Option<&str>) -> Option<String> {
    let source = pesto::unassigned_preprod(sites)?;
    let rows = sites["places"].as_array()?;
    let mut candidates = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| names(row).any(marker));
    let (index, parent) = candidates.next()?;
    if candidates.next().is_some()
        || parent.get("linkedCodes").is_some()
        || parent["preprod"] == true
        || parent["siteType"] == "preprod"
    {
        return None;
    }
    let declared = parent["code"].as_str().unwrap_or_default();
    let target = if declared.is_empty() {
        let label = parent["label"].as_str()?;
        if marker(label) || source.len() < 2 || !source.bytes().all(|c| c.is_ascii_uppercase()) {
            return None;
        }
        let name = normalize(label);
        let prefix = name.get(..source.len())?;
        if !prefix.bytes().all(|c| c.is_ascii_lowercase())
            || rows
                .iter()
                .enumerate()
                .any(|(i, row)| i != index && names(row).any(|s| normalize(s).starts_with(prefix)))
        {
            return None;
        }
        prefix.to_ascii_uppercase()
    } else {
        declared.to_owned()
    };
    if !valid_code(&target)
        || target == source
        || preferred.is_some_and(|s| s != target)
        || rows.iter().enumerate().any(|(i, row)| {
            i != index
                && (row["code"] == target || names(row).any(|s| normalize(s) == normalize(&target)))
        })
        || pesto::linked_codes(sites)
            .ok()?
            .contains_key(target.as_str())
    {
        return None;
    }
    sites["places"][index]["code"] = json!(target);
    Some(target)
}

// En présence d’un choix antérieur de même code, identifier aussi la bonne
// fiche pour éviter de créer un second siège sans coordonnées. L'appelant
// applique alors ce choix au lieu de créer un nouveau rattachement.
pub(crate) fn suggest(
    sites: &mut Value,
    previous: Option<&Value>,
    requested: &str,
) -> Result<Option<String>, String> {
    let Some(source) = pesto::unassigned_preprod(sites) else {
        return Ok(None);
    };
    let known = previous
        .map(pesto::linked_codes)
        .transpose()?
        .unwrap_or_default();
    let preferred = if requested.is_empty() {
        known.get(source).copied()
    } else {
        Some(requested)
    };
    Ok(resolve(sites, preferred).filter(|_| preferred.is_none()))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pair() -> Value {
        json!({"places":[
            {"label":"Pilote","code":"GX","preprod":true},
            {"label":"Émeraude","aliases":["Siège"]},
            {"label":"Bureau"}
        ]})
    }
    #[test]
    fn le_siege_unique_utilise_un_code_declare_avant_le_prefixe() {
        let mut sites = pair();
        assert_eq!(resolve(&mut sites, None).as_deref(), Some("EM"));
        assert_eq!(sites["places"][1]["code"], "EM");
        sites["places"][1]["code"] = json!("R3");
        sites["places"][1]["aliases"] = json!(["Maison mère"]);
        assert_eq!(resolve(&mut sites, None).as_deref(), Some("R3"));
        let mut sites = pair();
        sites["places"][0]["code"] = json!("ZYX");
        assert_eq!(resolve(&mut sites, None).as_deref(), Some("EME"));
    }

    #[test]
    fn aucune_attribution_sur_ambiguite_ou_lien_explicite() {
        for (index, field, value) in [
            (0, "code", json!("")),
            (0, "code", json!("EM")),
            (0, "code", json!("007")),
            (1, "code", json!("-")),
            (1, "linkedCodes", json!([])),
            (1, "aliases", json!(["Ancien siège"])),
            (2, "aliases", json!(["Siège social"])),
            (2, "label", json!("Embrun")),
            (2, "aliases", json!(["Émeraude Est"])),
            (2, "code", json!("EM")),
            (2, "preprod", json!(true)),
        ] {
            let mut cfg = pair();
            cfg["places"][index][field] = value;
            let old = cfg.clone();
            assert_eq!(resolve(&mut cfg, None), None);
            assert_eq!(old, cfg);
        }
        for linked in ["GX", "EM"] {
            let mut cfg = pair();
            cfg["places"][2]["code"] = json!("XY");
            cfg["places"][2]["linkedCodes"] = json!([linked]);
            assert_eq!(resolve(&mut cfg, None), None);
        }
        let mut cfg = pair();
        assert_eq!(resolve(&mut cfg, Some("XY")), None);
        assert_eq!(cfg, pair());
    }
}
