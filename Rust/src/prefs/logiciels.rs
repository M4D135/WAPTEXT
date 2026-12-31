//! Logiciels attendus et interdits, gardés avec les réglages. Une liste à comparer à un relevé :
//! elle ne lance aucune lecture et aucune installation.
use serde_json::Value;
use std::collections::BTreeSet;

const BAD: &str = "Liste des logiciels attendus et interdits invalide.";
const RULES: usize = 40;

fn line(v: &Value, max: usize) -> bool {
    v.as_str().is_some_and(|s| {
        s.trim() == s && (1..=max).contains(&s.chars().count()) && !s.chars().any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
    })
}
/// « 24.8.1 » : ce que la comparaison sait ranger. Un texte libre ne donnerait jamais d’écart.
fn version(v: &Value) -> bool {
    v.as_str().is_some_and(|s| {
        let parts: Vec<_> = s.split('.').collect();
        parts.len() <= 7 && parts.iter().all(|p| (1..=9).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()))
    })
}
fn names(v: &Value, max: usize, good: impl Fn(&Value) -> bool) -> bool {
    let mut seen = BTreeSet::new();
    v.as_array().is_some_and(|a| {
        (1..=max).contains(&a.len()) && a.iter().all(|x| good(x) && seen.insert(x.as_str().unwrap_or("").to_lowercase()))
    })
}
fn rule(v: &Value) -> bool {
    let Some(fields) = v.as_object() else {
        return false;
    };
    ["name", "kind", "software"].iter().all(|k| fields.contains_key(*k))
        && fields.iter().all(|(key, x)| match key.as_str() {
            "name" => line(x, 80),
            "kind" => matches!(x.as_str(), Some("expected" | "forbidden")),
            "software" => line(x, 200),
            // Un logiciel interdit l’est dans toutes ses versions.
            "minimum" => fields["kind"] == "expected" && version(x),
            "sites" => names(x, 40, |s| line(s, 64)),
            "groups" => names(x, 20, |s| s.as_str().is_some_and(crate::deploy::valid_package)),
            _ => false,
        })
}
pub(super) fn check(value: &Value) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    let good = value.as_array().is_some_and(|rules| {
        rules.len() <= RULES && rules.iter().all(|r| rule(r) && seen.insert(r["name"].as_str().unwrap_or("").to_lowercase()))
    });
    good.then_some(()).ok_or_else(|| BAD.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn une_regle_ne_porte_que_des_champs_connus_et_bornes() {
        let good = json!([
            {"name":"Archivage","kind":"expected","software":"7-Zip","minimum":"24.8","sites":["Atelier Nord"],"groups":["wxdemo-bureau"]},
            {"name":"Ancien lecteur","kind":"forbidden","software":"Lecteur Demo"}
        ]);
        assert!(check(&good).is_ok() && check(&json!([])).is_ok());
        for (key, bad) in [
            ("name", json!("")),
            ("name", json!(" x")),
            ("name", json!("a\nb")),
            ("name", json!("x".repeat(81))),
            ("kind", json!("libre")),
            ("software", json!(null)),
            ("minimum", json!("récente")),
            ("minimum", json!("")),
            ("minimum", json!("1.2.3.4.5.6.7.8")),
            ("sites", json!([])),
            ("sites", json!(["A", "a"])),
            ("sites", json!("A")),
            ("groups", json!(["avec espace"])),
            ("command", json!("x")),
        ] {
            let mut rules = good.clone();
            rules[0][key] = bad.clone();
            assert_eq!(check(&rules).unwrap_err(), BAD, "{key} {bad}");
        }
        for key in ["name", "kind", "software"] {
            let mut rules = good.clone();
            rules[1].as_object_mut().unwrap().remove(key);
            assert!(check(&rules).is_err(), "{key}");
        }
        let mut rules = good.clone();
        rules[1]["minimum"] = json!("1");
        assert!(check(&rules).is_err(), "Un interdit sans version");
        rules = good.clone();
        rules[1]["name"] = json!("ARCHIVAGE");
        assert!(check(&rules).is_err(), "Deux règles de même nom");
        let many = |n: usize| json!((0..n).map(|i| json!({"name":format!("R{i}"),"kind":"forbidden","software":"X"})).collect::<Vec<_>>());
        assert!(check(&many(40)).is_ok() && check(&many(41)).is_err() && check(&json!({})).is_err());
    }
    #[test]
    fn la_liste_suit_les_autres_reglages_et_une_liste_vide_ne_s_ecrit_pas() {
        let rules = json!([{"name":"Archivage","kind":"expected","software":"7-Zip"}]);
        let base = json!({"theme":"dark","pane":"none"});
        let mut kept = super::super::style(&base, &json!({"software":rules})).unwrap();
        assert_eq!((&kept["software"], &kept["theme"]), (&rules, &json!("dark")));
        assert_eq!(super::super::style(&kept, &json!({"theme":"light"})).unwrap()["software"], rules);
        super::super::settle(&Value::Null, &mut kept);
        assert_eq!(kept["software"], rules);
        let mut empty = super::super::style(&kept, &json!({"software":[]})).unwrap();
        super::super::settle(&Value::Null, &mut empty);
        assert_eq!(empty, base, "Une version antérieure relit ces réglages");
    }
}
