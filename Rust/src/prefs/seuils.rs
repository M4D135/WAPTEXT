//! Seuils du parc : ce qui rend un contact ou un inventaire ancien, un disque presque plein, un
//! agent en retard. Seuls les seuils changés s’écrivent. Un seuil absent garde sa valeur d’origine.
use serde_json::Value;

const BAD: &str = "Seuils du parc hors des valeurs admises.";
/// Clé, plus petite valeur, plus grande, valeur d’origine. `seuils.js` porte la même table.
const BOUNDS: [(&str, u64, u64, u64); 5] = [
    ("contact", 1, 3650, 30),
    ("inventory", 1, 3650, 30),
    ("diskPercent", 1, 50, 10),
    ("diskGib", 1, 500, 10),
    // Nombre de parties du numéro de version comparées. Quatre : tout écart compte.
    ("agentParts", 2, 4, 4),
];

pub(super) fn check(value: &Value) -> Result<(), String> {
    let known = |key: &str, v: &Value| {
        let bound = BOUNDS.iter().find(|(name, ..)| *name == key);
        bound.is_some_and(|(_, low, high, _)| v.as_u64().is_some_and(|n| (*low..=*high).contains(&n)))
    };
    let good = value.as_object().is_some_and(|o| o.iter().all(|(k, v)| known(k, v)));
    good.then_some(()).ok_or_else(|| BAD.into())
}

#[cfg(test)]
mod tests {
    use super::super::{newer, settle, style};
    use super::*;
    use serde_json::json;

    #[test]
    fn chaque_seuil_a_ses_bornes_et_la_page_les_memes() {
        for (key, low, high, usual) in BOUNDS {
            assert!((low..=high).contains(&usual), "{key}");
            for (n, good) in [(low, true), (high, true), (low - 1, false), (high + 1, false)] {
                assert_eq!(check(&json!({ key: n })).is_ok(), good, "{key} {n}");
            }
        }
        for bad in [json!(null), json!([]), json!({"contact":"30"}), json!({"contact":30.5}), json!({"contact":-1}), json!({"autre":30})] {
            assert!(check(&bad).is_err(), "{bad}");
        }
        let page = include_str!("../../interface/seuils.js");
        let table: Value = serde_json::from_str(page.split("/*seuils*/").nth(1).expect("table de la page")).unwrap();
        let same = BOUNDS.map(|(key, low, high, usual)| (key.to_owned(), json!([low, high, usual])));
        assert_eq!(table, Value::Object(same.into_iter().collect()));
    }
    #[test]
    fn un_seuil_change_suit_les_autres_reglages_et_celui_d_origine_ne_s_ecrit_pas() {
        let base = json!({"theme":"dark","pane":"none"});
        let mut kept = style(&base, &json!({"thresholds":{"contact":45}})).unwrap();
        assert_eq!(style(&kept, &json!({"theme":"light"})).unwrap()["thresholds"], json!({"contact":45}));
        settle(&Value::Null, &mut kept);
        assert_eq!(kept["thresholds"], json!({"contact":45}));
        let mut usual = style(&kept, &json!({"thresholds":{}})).unwrap();
        settle(&Value::Null, &mut usual);
        assert_eq!(usual, base, "Une version antérieure relit ces réglages");
        // Revenir aux valeurs d’origine contredit un modèle qui en fixe d’autres : ce choix s’écrit.
        let mut back = style(&kept, &json!({"thresholds":{}})).unwrap();
        settle(&json!({"thresholds":{"contact":60}}), &mut back);
        assert_eq!(back["thresholds"], json!({}));
        assert!(style(&base, &json!({"thresholds":{"contact":0}})).is_err());
        assert!(newer(&kept).is_empty());
    }
    /// Un fichier exporté avant ces réglages ne se prononce pas sur eux : l’importer les garde.
    #[test]
    fn un_ancien_fichier_garde_les_seuils_et_les_logiciels_suivis() {
        let current = json!({"theme":"dark","thresholds":{"diskGib":25},"software":[{"name":"A","kind":"expected","software":"7-Zip"}]});
        let mut next = json!({"theme":"light"});
        crate::settings::preserve_switches(&current, &mut next);
        assert_eq!((&next["thresholds"], &next["software"], &next["theme"]), (&current["thresholds"], &current["software"], &json!("light")));
        let mut explicit = json!({"thresholds":{}});
        crate::settings::preserve_switches(&current, &mut explicit);
        assert_eq!(explicit["thresholds"], json!({}));
    }
}
