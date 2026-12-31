//! Modèles de campagne et paquets attendus, gardés avec les réglages. Des noms de paquets,
//! des sites et des nombres : aucun poste, aucun résultat, aucune demande.
use crate::deploy::{basket, valid_package};
use crate::string;
use serde_json::Value;
use std::collections::BTreeSet;

const COUNT: usize = 20;

fn line(v: &Value, max: usize) -> bool {
    v.as_str().is_some_and(|s| {
        s.trim() == s && (1..=max).contains(&s.chars().count()) && !s.chars().any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
    })
}
fn only(v: &Value, allowed: &[&str]) -> bool {
    v.as_object().is_some_and(|o| o.keys().all(|k| allowed.contains(&k.as_str())))
}
fn model(v: &Value) -> bool {
    let within = |key: &str, from, to| v[key].as_u64().is_some_and(|n| (from..=to).contains(&n));
    let names = v["packages"].as_array().map(Vec::as_slice).unwrap_or_default();
    only(v, &["name", "packages", "pilot", "size", "mode", "online", "rule"])
        && names.iter().all(Value::is_string)
        && basket(&names.iter().map(string).collect::<Vec<_>>()).is_ok()
        && within("pilot", 0, 50)
        && within("size", 1, 1000)
        && matches!(v["mode"].as_str(), Some("sites" | "group" | "order" | "one"))
        && v["online"].is_boolean()
        && crate::passage::Rule::read(&v["rule"]).is_ok()
}
fn package(v: &Value) -> bool {
    only(v, &["name", "version", "exact"])
        && v["name"].as_str().is_some_and(valid_package)
        && (v["version"].is_null() || v["version"].as_str().is_some_and(|s| s.trim() == s && crate::depot::Version::read(s).is_some()))
        && (v["exact"].is_null() || v["exact"].is_boolean() && v["version"].is_string())
}
fn profile(v: &Value) -> bool {
    let (mut seen, mut sites) = (BTreeSet::new(), BTreeSet::new());
    only(v, &["name", "packages", "except"])
        && v["packages"].as_array().is_some_and(|a| {
            (1..=12).contains(&a.len()) && a.iter().all(|p| package(p) && seen.insert(string(&p["name"]).to_lowercase()))
        })
        && (v["except"].is_null()
            || v["except"].as_array().is_some_and(|a| {
                a.len() <= 200 && a.iter().all(|s| line(s, 64) && sites.insert(string(s).to_lowercase()))
            }))
}
fn list(value: &Value, good: fn(&Value) -> bool) -> bool {
    let mut seen = BTreeSet::new();
    value.as_array().is_some_and(|rows| {
        rows.len() <= COUNT && rows.iter().all(|r| line(&r["name"], 64) && good(r) && seen.insert(string(&r["name"]).to_lowercase()))
    })
}
pub(super) fn check(key: &str, value: &Value) -> Result<(), String> {
    match key {
        "campaignModels" if !list(value, model) => Err("Liste des modèles de campagne invalide.".into()),
        "packageProfiles" if !list(value, profile) => Err("Liste des profils de paquets invalide.".into()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn models() -> Value {
        json!([{"name":"Base","packages":["demo-a","demo-b"],"pilot":5,"size":50,"mode":"sites","online":true,
            "rule":{"audit":true,"limit":10,"window":{"from":"08:00","to":"12:00","days":[1,2]}}},
            {"name":"Atelier","packages":["demo-c"],"pilot":0,"size":1000,"mode":"order","online":false}])
    }
    fn profiles() -> Value {
        json!([{"name":"Base","packages":[{"name":"demo-a","version":"1.2-3"},{"name":"demo-b"},{"name":"demo-c","version":"2","exact":true}],"except":["AA"]}])
    }
    fn refuse(key: &str, good: Value, cases: &[(&str, Value)]) {
        assert!(check(key, &good).is_ok() && check(key, &json!([])).is_ok());
        for (field, bad) in cases {
            let mut v = good.clone();
            v[0][field] = bad.clone();
            assert!(check(key, &v).is_err(), "{field} {bad}");
        }
        let mut twice = good.clone();
        let mut other = good[0].clone();
        other["name"] = json!("BASE");
        twice.as_array_mut().unwrap().push(other);
        assert!(check(key, &twice).is_err(), "Deux fois le même nom");
        let many = |n: usize| json!((0..n).map(|i| { let mut m = good[0].clone(); m["name"] = json!(format!("M{i}")); m }).collect::<Vec<_>>());
        assert!(check(key, &many(20)).is_ok() && check(key, &many(21)).is_err() && check(key, &json!({})).is_err());
    }
    #[test]
    fn un_modele_ne_porte_que_des_reglages_bornes() {
        refuse("campaignModels", models(), &[
            ("name", json!("")), ("name", json!("a\nb")), ("name", json!("x".repeat(65))),
            ("packages", json!([])), ("packages", json!(["a", "A"])), ("packages", json!(["a b"])), ("packages", json!([1])),
            ("packages", json!((0..13).map(|i| format!("p{i}")).collect::<Vec<_>>())),
            ("pilot", json!(51)), ("size", json!(0)), ("size", json!(1001)), ("mode", json!("libre")), ("online", json!(1)),
            ("rule", json!({"audit":true,"limit":90})), ("hosts", json!(["PC-1"])), ("command", json!("x")),
        ]);
    }
    #[test]
    fn un_profil_ne_porte_que_des_paquets_et_des_sites() {
        refuse("packageProfiles", profiles(), &[
            ("packages", json!([])), ("packages", json!([{"name":"a"},{"name":"A"}])), ("packages", json!([{"name":"a","version":"récente"}])),
            ("packages", json!([{"name":"a","exact":true}])), ("packages", json!([{"name":"a","uuid":"x"}])), ("packages", json!(["a"])),
            ("except", json!("AA")), ("except", json!(["AA", "aa"])), ("except", json!([""])), ("uuids", json!(["x"])),
        ]);
    }
    #[test]
    fn les_listes_suivent_les_autres_reglages_et_une_liste_vide_ne_s_ecrit_pas() {
        let base = json!({"theme":"dark","pane":"none"});
        let mut kept = super::super::style(&base, &json!({"campaignModels":models(),"packageProfiles":profiles()})).unwrap();
        super::super::settle(&Value::Null, &mut kept);
        assert_eq!((&kept["campaignModels"], &kept["packageProfiles"]), (&models(), &profiles()));
        let mut empty = super::super::style(&kept, &json!({"campaignModels":[],"packageProfiles":[]})).unwrap();
        super::super::settle(&Value::Null, &mut empty);
        assert_eq!(empty, base, "Une version antérieure relit ces réglages");
        // Une version antérieure garde sans l’appliquer une option qu’elle ne connaît pas.
        assert!(super::super::newer(&kept).is_empty());
        assert_eq!(super::super::newer(&json!({"campaignModels2":[]})), ["campaignModels2"]);
    }
}
