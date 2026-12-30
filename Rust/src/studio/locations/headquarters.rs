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
/// `seen` ajoute les codes lus sur les OU. Seul le siège en reçoit un explicite.
fn resolve(sites: &mut Value, seen: Option<&Value>, preferred: Option<&str>) -> Option<String> {
    let view = match seen {
        Some(list) => list,
        None => &*sites,
    };
    let source = pesto::unassigned_preprod(view)?;
    let rows = view["places"].as_array()?;
    let mut candidates = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| names(row).any(marker));
    let (index, parent) = candidates.next()?;
    if candidates.next().is_some() || parent["preprod"] == true || parent["siteType"] == "preprod" {
        return None;
    }
    let declared = parent["code"].as_str().unwrap_or_default();
    // Une liste vide exprime un retrait. On complète seulement une liste
    // existante sur un siège déjà codé, avec une place pour la préproduction.
    let existing = parent.get("linkedCodes");
    if let Some(value) = existing {
        let links = value.as_array()?;
        if !valid_code(declared) || links.is_empty() || links.len() >= 32 {
            return None;
        }
    }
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
        || pesto::linked_codes(view)
            .ok()?
            .contains_key(target.as_str())
    {
        return None;
    }
    // La restauration du profil laisse intacte toute liste importée.
    // Si ce même siège reçoit d'autres codes, ajouter aussi la préproduction.
    let suggest = preferred.is_none() || existing.is_some();
    sites["places"][index]["code"] = json!(target);
    suggest.then_some(target)
}

// En présence d’un choix antérieur de même code, identifier aussi la bonne
// fiche pour éviter de créer un second siège sans coordonnées. Le choix
// manuel reste toujours appliqué par l'appelant.
pub(crate) fn suggest(
    sites: &mut Value,
    previous: Option<&Value>,
    requested: &str,
) -> Result<Option<String>, String> {
    suggest_from(sites, None, previous, requested)
}

// `seen` vient du relevé des postes, que l’atelier de configuration ne lit pas.
pub(super) fn suggest_from(
    sites: &mut Value,
    seen: Option<&Value>,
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
    Ok(resolve(sites, seen, preferred).filter(|_| requested.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::*;
    // Mêmes règles sans poste chargé.
    fn resolve(sites: &mut Value, preferred: Option<&str>) -> Option<String> {
        super::resolve(sites, None, preferred)
    }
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
    fn le_siege_code_conserve_ses_autres_rattachements_meme_au_reimport() {
        let mut incoming = pair();
        incoming["places"][1]["code"] = json!("R3");
        incoming["places"][1]["linkedCodes"] = json!(["JK", "BL"]);
        let mut previous = None;
        for _ in 0..2 {
            let mut sites = incoming.clone();
            let target = suggest(&mut sites, previous.as_ref(), "").unwrap().unwrap();
            assert_eq!(target, "R3");
            pesto::attach(&mut sites, "GX", &target).unwrap();
            assert_eq!(sites["places"][1]["linkedCodes"], json!(["JK", "BL", "GX"]));
            assert_eq!(suggest(&mut sites, None, "").unwrap(), None);
            previous = Some(sites);
        }
        let mut other = pair();
        other["places"][2]["code"] = json!("XY");
        other["places"][2]["linkedCodes"] = json!(["GX"]);
        assert_eq!(suggest(&mut incoming, Some(&other), "").unwrap(), None);
        assert_eq!(
            suggest(&mut incoming, previous.as_ref(), "XY").unwrap(),
            None
        );
        incoming["places"][1]["linkedCodes"] = json!([]);
        assert_eq!(suggest(&mut incoming, previous.as_ref(), "").unwrap(), None);
    }

    #[test]
    fn une_liste_vide_ou_pleine_ne_recoit_aucun_code() {
        let mut sites = pair();
        sites["places"][1]["code"] = json!("R3");
        sites["places"][1]["linkedCodes"] = json!([]);
        assert_eq!(suggest(&mut sites, None, "").unwrap(), None);
        let links: Vec<_> = (0..31).map(|i| format!("K{i}")).collect();
        sites["places"][1]["linkedCodes"] = json!(links);
        let target = suggest(&mut sites, None, "").unwrap().unwrap();
        pesto::attach(&mut sites, "GX", &target).unwrap();
        assert_eq!(sites["places"][1]["linkedCodes"][31], "GX");
        sites["places"][0]["code"] = json!("ZYX");
        let full = sites.clone();
        assert_eq!(suggest(&mut sites, None, "").unwrap(), None);
        assert_eq!(full, sites);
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
