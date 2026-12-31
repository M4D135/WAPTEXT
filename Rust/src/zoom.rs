//! Taille du texte. WebView2 agrandit toute la page et recalcule sa largeur utile :
//! le menu se replie et les écrans s’adaptent comme dans une fenêtre plus étroite.
//! Windows garde ses propres réglages.
use serde_json::Value;

fn factor(text: &Value) -> Option<f64> {
    crate::prefs::text_size(text).map(|size| size as f64 / 100.0)
}

/// `None` : la demande n’est pas pour la fenêtre et suit son chemin habituel.
/// `Some(None)` : elle l’est, mais elle est mal formée et reste sans effet.
pub(crate) fn read(raw: &str) -> Option<Option<f64>> {
    // Les autres demandes peuvent porter des milliers de postes : elles ne sont
    // pas analysées deux fois.
    if !raw.contains("\"Zoom\"") {
        return None;
    }
    let v: Value = serde_json::from_str(raw).ok()?;
    (v["action"] == "Zoom").then(|| factor(&v["text"]))
}

/// Taille à l’ouverture. Fonction coupée ou choix absent : taille d’origine.
pub(crate) fn opening(style: &Value) -> f64 {
    let off = style["disabled"]
        .as_array()
        .is_some_and(|ids| ids.iter().any(|id| id == "comfort"));
    factor(&style["text"]).filter(|_| !off).unwrap_or(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn seules_les_tailles_proposees_agrandissent_la_page() {
        for (size, wanted) in [(100, 1.0), (115, 1.15), (130, 1.3)] {
            let raw = json!({"action":"Zoom","text":size}).to_string();
            assert_eq!(read(&raw), Some(Some(wanted)));
            assert_eq!(opening(&json!({"text":size})), wanted);
            assert_eq!(opening(&json!({"text":size,"disabled":["mask","comfort"]})), 1.0);
        }
        for wrong in [json!(0), json!(50), json!(131), json!(1.3), json!("130"), json!(null), json!([130])] {
            let raw = json!({"action":"Zoom","text":wrong}).to_string();
            assert_eq!(read(&raw), Some(None), "{raw}");
            assert_eq!(opening(&json!({"text":wrong})), 1.0, "{raw}");
        }
        assert_eq!(opening(&Value::Null), 1.0);
    }

    #[test]
    fn les_autres_demandes_gardent_leur_chemin() {
        for other in [
            r#"{"action":"Api","op":"hosts"}"#,
            r#"{"action":"Copy","text":"\"Zoom\""}"#,
            r#"{"action":"Copy","text":"Zoom","from":"Zoom"}"#,
            r#"{"action":["Zoom"],"text":130}"#,
            r#"["Zoom"]"#,
            r#"{"action":"Zoom""#,
            "",
        ] {
            assert_eq!(read(other), None, "{other}");
        }
    }
}
