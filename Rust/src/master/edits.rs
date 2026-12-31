//! Mise à jour en mémoire d'un fichier portable. L'appelant extrait les
//! filtres et widgets transférables tant qu'il connaît le compte actif.
use super::checked;
use crate::settings;
use serde_json::{json, Value};
use std::collections::BTreeSet;

const INVALID: &str =
    "Configuration portable invalide ou trop volumineuse. Aucun changement enregistré.";

fn appearance(master: &mut Value) -> &mut Value {
    if master.get("appearance").is_none() {
        // En-tête du format d'affichage, sans lire les préférences locales.
        master["appearance"] = settings::transfer(&Value::Null, None, false, false, false);
    }
    &mut master["appearance"]
}

// Comparer uniquement la composition sous le verrou du fichier maître.
// Une modification simultanée des sites ou du thème doit être conservée.
pub(super) fn replace_supervision(
    current: &Value,
    previous: &Value,
    next: &Value,
) -> Result<Value, String> {
    if crate::prefs::newer_supervision(&current["supervision"]) {
        return Err(crate::prefs::SUPERVISION_NEWER.into());
    }
    if &current["supervision"] != previous {
        return Err(crate::prefs::SUPERVISION_STALE.into());
    }
    apply(current, &[("supervision", next)])
}

pub(crate) fn apply(current: &Value, changes: &[(&str, &Value)]) -> Result<Value, String> {
    let mut next = if current.is_null() {
        json!({"format":"WAPTEXT-Master-2"})
    } else {
        checked(&current.to_string()).ok_or(INVALID)?
    };
    if !changes.is_empty() && next["format"] == "WAPTEXT-Master-1" {
        let theme = next
            .as_object_mut()
            .ok_or(INVALID)?
            .remove("theme")
            .ok_or(INVALID)?;
        next["format"] = json!("WAPTEXT-Master-2");
        if !theme.is_null() {
            appearance(&mut next)["display"] = json!({"theme":theme,"pane":"none"});
        }
    }
    let mut seen = BTreeSet::new();
    for &(key, value) in changes {
        if !seen.insert(key) {
            return Err(INVALID.into());
        }
        match key {
            // Le serveur ne change que sur sélection explicite à l'export.
            "sites" | "rules" | "server" => next[key] = value.clone(),
            // Un changement ne pose que des options connues. Celles d’une version plus récente restent.
            "style" if crate::prefs::newer(value).is_empty() => {
                let display = &mut appearance(&mut next)["display"];
                let mut updated = value.clone();
                settings::preserve_switches(display, &mut updated);
                crate::prefs::settle(&Value::Null, &mut updated);
                for key in crate::prefs::newer(display) {
                    updated[&key] = display[&key].clone();
                }
                *display = updated;
            }
            "views" => appearance(&mut next)["filters"] = value.clone(),
            "supervision" => {
                next["format"] = json!("WAPTEXT-Master-3");
                next[key] = value.clone();
            }
            "pins" => {
                // Même vide, la liste remplace les widgets précédents.
                next["format"] = json!("WAPTEXT-Master-3");
                appearance(&mut next)["widgets"] = value.clone();
            }
            _ => return Err(INVALID.into()),
        }
    }
    checked(&next.to_string()).ok_or_else(|| INVALID.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::master::normalized_display;

    fn sites() -> Value {
        json!({"format":"WAPTEXT-Sites-1","places":[{
            "code":"AB","label":"Atelier","aliases":["Essai"],"town":"","lat":null,"lon":null,
            "preprod":true,"preprodService":"007","services":["010"]
        }]})
    }
    fn rules() -> Value {
        json!({"siteMode":"auto","offset":3,"width":2})
    }
    fn export() -> Value {
        let owner = json!({"server":"https://demo.invalid","user":"local"});
        let profile = json!({
            "style":{"theme":"dark","pane":"charts","disabled":["tool.a","view-b"],"charts":[{"id":"status","type":"ring"}]},
            "views":[
                {"title":"privé","scope":"error","days":30,"status":"ERROR","version":""},
                {"title":"privé","scope":"all","days":30,"query":"privé","status":"","version":""}
            ],
            "pins":[
                {"id":"24","section":"privé","title":"privé","size":"wide","config":{
                    "type":"bar","metric":"count","period":"value","value":"","group":"last_seen_on","limit":12}},
                {"id":"host-1","title":"privé","param":"local","config":{
                    "type":"bar","metric":"count","period":"value","value":"","group":"Paquet","limit":12}}
            ]
        });
        settings::transfer(&profile, Some(&owner), true, true, true)
    }
    #[test]
    fn migration_conserve_le_theme_et_les_sites_sans_creer_de_serveur() {
        let mut v1 = json!({"format":"WAPTEXT-Master-1","theme":"light","sites":sites()});
        assert_eq!(apply(&v1, &[]).unwrap(), v1);
        let result = apply(&v1, &[("rules", &rules())]).unwrap();
        assert_eq!(result["format"], "WAPTEXT-Master-2");
        assert_eq!(result["sites"], sites());
        assert_eq!(result["rules"], rules());
        assert!(result.get("theme").is_none() && result.get("server").is_none());
        assert_eq!(
            normalized_display(&result).unwrap()["style"],
            json!({"theme":"light","pane":"none"})
        );
        let direct = apply(&v1, &[("pins", &export()["widgets"])]).unwrap();
        assert_eq!(direct["format"], "WAPTEXT-Master-3");
        assert_eq!(
            direct["appearance"]["display"],
            result["appearance"]["display"]
        );
        assert_eq!(direct["sites"], sites());
        v1["theme"] = Value::Null;
        let blank = apply(&v1, &[("rules", &rules())]).unwrap();
        assert!(blank.get("appearance").is_none());
    }
    #[test]
    fn premier_enregistrement_puis_modifications_et_suppressions_isolees() {
        let data = export();
        let v2 = apply(
            &Value::Null,
            &[
                ("style", &data["display"]),
                ("views", &data["filters"]),
                ("sites", &sites()),
                ("rules", &rules()),
                ("server", &json!("https://example.invalid")),
            ],
        )
        .unwrap();
        assert_eq!(v2["format"], "WAPTEXT-Master-2");
        let v3 = apply(&v2, &[("pins", &data["widgets"])]).unwrap();
        assert_eq!(v3["format"], "WAPTEXT-Master-3");
        assert_eq!(v3["appearance"], data);
        for field in ["server", "sites", "rules"] {
            assert_eq!(v3[field], v2[field]);
        }
        let text = v3.to_string();
        for token in [
            "local",
            "demo.invalid",
            "privé",
            "host-1",
            "query",
            "title",
            "user",
        ] {
            assert!(!text.contains(token));
        }
        let loaded = checked(&text).unwrap();
        let profile = normalized_display(&loaded).unwrap();
        assert_eq!(settings::transfer(&profile, None, true, true, true), data);
        assert_eq!(profile["pins"][0]["section"], "Groupe 1");
        let changed = apply(
            &loaded,
            &[("style", &json!({"theme":"light","pane":"none"}))],
        )
        .unwrap();
        assert_eq!(changed["appearance"]["widgets"], data["widgets"]);
        assert_eq!(changed["appearance"]["filters"], data["filters"]);
        assert_eq!(
            changed["appearance"]["display"]["disabled"],
            data["display"]["disabled"]
        );
        let empty = apply(&changed, &[("pins", &json!([])), ("views", &json!([]))]).unwrap();
        let profile = normalized_display(&empty).unwrap();
        assert_eq!(profile["pins"], json!([]));
        assert_eq!(profile["views"], json!([]));
        assert_eq!(profile["style"]["theme"], "light");
        assert_eq!(empty["server"], v2["server"]);
        assert_eq!(empty, apply(&empty, &[("pins", &json!([]))]).unwrap());
        assert!(apply(&Value::Null, &[("pins", &json!([]))]).is_ok());
        let server = json!("https://other.invalid");
        let explicit = apply(&empty, &[("server", &server)]).unwrap();
        let mut expected = empty;
        expected["server"] = server;
        assert_eq!(explicit, expected);
    }
    #[test]
    fn une_option_plus_recente_reste_dans_le_fichier_sans_le_faire_refuser() {
        let mut master = apply(
            &Value::Null,
            &[
                ("sites", &sites()),
                ("style", &json!({"theme":"dark","pane":"none"})),
            ],
        )
        .unwrap();
        master["appearance"]["display"]["futureOption"] = json!({"columns":3});
        let read = checked(&master.to_string()).expect("fichier d’une version plus récente");
        assert_eq!(read, master);
        assert_eq!(
            normalized_display(&read).unwrap()["style"],
            json!({"theme":"dark","pane":"none"})
        );
        let changed = apply(&read, &[("style", &json!({"theme":"light","pane":"none"}))]).unwrap();
        assert_eq!(
            changed["appearance"]["display"],
            json!({"theme":"light","pane":"none","futureOption":{"columns":3}})
        );
        assert_eq!(changed["sites"], sites());
        // Une option connue reste contrôlée, et un nom qui n’en est pas un ferme toujours le fichier.
        for (key, value) in [
            ("theme", json!("futur")),
            ("text", json!(400)),
            ("LAB\\jean", json!(1)),
            ("", json!(1)),
        ] {
            let mut bad = master.clone();
            bad["appearance"]["display"][key] = value;
            assert!(checked(&bad.to_string()).is_none(), "{key}");
        }
        let mut crowded = master;
        for n in 0..32 {
            crowded["appearance"]["display"][format!("option{n}")] = json!(n);
        }
        assert!(checked(&crowded.to_string()).is_none());
    }
    #[test]
    fn refus_atomique_des_doublons_et_des_valeurs_hors_projection() {
        let master = apply(&Value::Null, &[("sites", &sites())]).unwrap();
        let original = master.clone();
        for (key, value) in [
            ("rules", rules()),
            ("server", json!("https://example.invalid/privé")),
            ("user", json!("privé")),
            (
                "style",
                json!({"theme":"light","pane":"none","token":"privé"}),
            ),
            (
                "views",
                json!([{"scope":"all","days":1,"status":"","version":"","query":"privé"}]),
            ),
            ("pins", json!([{"id":"host-1","param":"privé"}])),
            (
                "sites",
                json!({"format":"WAPTEXT-Sites-1","places":[],"domain":"privé"}),
            ),
        ] {
            let err = apply(&master, &[("rules", &rules()), (key, &value)]).unwrap_err();
            assert_eq!(err, INVALID);
            assert_eq!(master, original);
        }
        assert!(apply(&Value::Null, &[]).is_err());
        let bad = json!({"format":"WAPTEXT-Master-2","rules":{"domain":"privé"}});
        assert!(apply(&bad, &[("rules", &rules())]).is_err());
    }
}
