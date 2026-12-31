//! Présentation des tableaux et confort de lecture. Des colonnes, des largeurs et un tri, jamais une donnée affichée.
use serde_json::Value;
use std::collections::BTreeSet;

const BAD: &str = "Présentation de tableau invalide.";
const TABLES: usize = 32;
const COLUMNS: usize = 48;
const BYTES: usize = 64 * 1024;

fn name(text: &str) -> bool {
    (1..=40).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}
fn columns(value: &Value) -> bool {
    let mut seen = BTreeSet::new();
    value.as_array().is_some_and(|list| {
        list.len() <= COLUMNS
            && list
                .iter()
                .all(|k| k.as_str().is_some_and(|k| name(k) && seen.insert(k)))
    })
}
pub(super) fn layout(value: &Value) -> bool {
    value.as_object().is_some_and(|fields| {
        fields.iter().all(|(key, v)| match key.as_str() {
            "order" | "hidden" => columns(v),
            "widths" => v.as_object().is_some_and(|w| {
                w.len() <= COLUMNS
                    && w.iter().all(|(k, n)| {
                        name(k) && n.as_u64().is_some_and(|n| (48..=1600).contains(&n))
                    })
            }),
            "sort" => {
                v.as_object().is_some_and(|s| s.len() == 2)
                    && v["key"].as_str().is_some_and(name)
                    && matches!(v["order"].as_i64(), Some(-1 | 1))
            }
            "group" => v.as_str().is_some_and(|g| g.is_empty() || name(g)),
            "size" => matches!(v.as_u64(), Some(0 | 25 | 50 | 100 | 250)),
            // Le volet d’aperçu : sa largeur reste retenue quand il est fermé.
            "aside" => {
                v.as_object().is_some_and(|a| a.len() == 2)
                    && v["open"].is_boolean()
                    && matches!(v["width"].as_u64(), Some(240..=900))
            }
            _ => false,
        })
    })
}
pub(super) fn check(value: &Value) -> Result<(), String> {
    let valid = value.as_object().is_some_and(|tables| {
        tables.len() <= TABLES && tables.iter().all(|(id, v)| name(id) && layout(v))
    });
    if !valid || value.to_string().len() > BYTES {
        return Err(BAD.into());
    }
    Ok(())
}
/// Densité, taille du texte, contraste et palette. Une valeur absente garde l’affichage d’origine.
pub(super) fn comfort(key: &str, value: &Value) -> bool {
    match key {
        "density" => matches!(value.as_str(), Some("comfort" | "compact" | "dense")),
        "text" => matches!(value.as_u64(), Some(100 | 115 | 130)),
        "contrast" => matches!(value.as_str(), Some("normal" | "high")),
        "palette" => matches!(value.as_str(), Some("standard" | "distinct")),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn une_presentation_ne_porte_que_colonnes_largeurs_tri_groupe_et_pages() {
        let full = json!({"machine":{"order":["name","site"],"hidden":["mac_addresses"],"widths":{"name":180},
            "sort":{"key":"contact","order":-1},"group":"site","size":0,"aside":{"width":320,"open":true}},"ad.user":{}});
        assert!(check(&full).is_ok());
        assert!(check(&json!({})).is_ok());
        for bad in [
            json!(null),
            json!([]),
            json!({"machine":[]}),
            json!({"":{}}),
            json!({"PC é":{}}),
            json!({"machine":{"rows":["PC-1"]}}),
            json!({"machine":{"order":["name","name"]}}),
            json!({"machine":{"order":["nom du poste"]}}),
            json!({"machine":{"hidden":"name"}}),
            json!({"machine":{"widths":{"name":47}}}),
            json!({"machine":{"widths":{"name":1601}}}),
            json!({"machine":{"widths":{"name":"180"}}}),
            json!({"machine":{"sort":{"key":"name"}}}),
            json!({"machine":{"sort":{"key":"name","order":0}}}),
            json!({"machine":{"sort":{"key":"name","order":1,"value":"PC"}}}),
            json!({"machine":{"group":"par site"}}),
            json!({"machine":{"size":33}}),
            json!({"machine":{"aside":{"width":239,"open":true}}}),
            json!({"machine":{"aside":{"width":901,"open":true}}}),
            json!({"machine":{"aside":{"width":300}}}),
            json!({"machine":{"aside":{"width":300,"open":true,"host":"PC-1"}}}),
        ] {
            assert_eq!(check(&bad).unwrap_err(), BAD, "{bad}");
        }
        let many = |n: usize| (0..n).map(|i| format!("c{i}")).collect::<Vec<_>>();
        assert!(check(&json!({"t":{"order":many(48)}})).is_ok());
        assert!(check(&json!({"t":{"order":many(49)}})).is_err());
        let tables = |n: usize| {
            Value::Object(many(n).into_iter().map(|k| (k, json!({"size":25}))).collect())
        };
        assert!(check(&tables(32)).is_ok());
        assert!(check(&tables(33)).is_err());
        let heavy = (0..32)
            .map(|t| {
                let list = (0..48).map(|i| format!("{:0>38}{t}", i)).collect::<Vec<_>>();
                (format!("t{t}"), json!({"order":list,"hidden":list}))
            })
            .collect();
        assert!(check(&Value::Object(heavy)).is_err(), "Taille totale bornée");
    }
    #[test]
    fn le_confort_de_lecture_vient_d_une_liste_fermee() {
        for (key, good) in [
            ("density", json!("dense")),
            ("text", json!(115)),
            ("contrast", json!("high")),
            ("palette", json!("distinct")),
        ] {
            assert!(comfort(key, &good));
            for bad in [json!(null), json!(""), json!(200), json!("115"), json!([])] {
                assert!(!comfort(key, &bad), "{key} {bad}");
            }
        }
        assert!(!comfort("zoom", &json!(115)));
    }
}
