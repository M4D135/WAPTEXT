//! Seule la composition est persistée. Les relevés et résultats de widgets
//! sont reconstruits à l'ouverture, les comptes ne quittent jamais le registre.
use super::{identity, storage, valid, Data, Entry, REG_ERROR};
use crate::master;
use serde_json::{json, Value};
use std::collections::BTreeSet;

const INVALID: &str =
    "Composition de supervision invalide. Vérifiez les tableaux et les diapositives.";
pub(crate) const STALE: &str =
    "La supervision a changé dans une autre fenêtre. Rechargez les tableaux avant d’enregistrer.";
const CORRUPT: &str = "Supervision mémorisée illisible. Aucun changement enregistré.";
type Owner<'a> = (&'a str, &'a str);

fn identifier(value: &Value, max: usize) -> Result<&str, String> {
    value
        .as_str()
        .filter(|s| {
            (1..=max).contains(&s.len())
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        })
        .ok_or_else(|| INVALID.into())
}

fn label(value: &Value, max: usize, optional: bool) -> bool {
    value.as_str().is_some_and(|s| {
        (optional || !s.trim().is_empty())
            && valid(s, max)
            && !s
                .chars()
                .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
    })
}

fn fields(v: &Value, count: usize) -> bool {
    v.as_object().is_some_and(|m| m.len() == count)
}

fn list(v: &Value, max: usize) -> Result<&[Value], String> {
    v.as_array()
        .filter(|a| a.len() <= max)
        .map(Vec::as_slice)
        .ok_or_else(|| INVALID.into())
}

fn widget(v: &Value) -> Result<&str, String> {
    if !fields(v, 9)
        || !label(&v["title"], 64, false)
        || !label(&v["section"], 40, true)
        || !matches!(
            v["type"].as_str(),
            Some("number" | "bar" | "column" | "ring" | "line" | "table")
        )
        || !matches!(v["size"].as_str(), Some("compact" | "normal" | "wide"))
        || !matches!(
            v["filter"].as_str(),
            Some(
                "all"
                    | "online"
                    | "offline"
                    | "error"
                    | "upgrade"
                    | "stale"
                    | "anomaly"
                    | "undated"
            )
        )
        || !matches!(v["limit"].as_u64(), Some(1..=20))
        || !v
            .get("threshold")
            .is_some_and(|n| n.is_null() || matches!(n.as_u64(), Some(0..=10_000_000)))
    {
        return Err(INVALID.into());
    }
    identifier(&v["metric"], 48)?;
    identifier(&v["id"], 32)
}

// En dixièmes de pourcent, les bords se comparent sans erreur d'arrondi.
fn tenths(v: &Value) -> Result<u16, String> {
    let n = v
        .as_f64()
        .filter(|n| (0.0..=100.0).contains(n))
        .ok_or(INVALID)?;
    let value = (10.0 * n).round() as u16;
    if f64::from(value) / 10.0 != n {
        return Err(INVALID.into());
    }
    Ok(value)
}

fn slides(value: &Value, widgets: &BTreeSet<&str>) -> Result<(), String> {
    let mut total = 0;
    for slide in list(value, 40)? {
        if !fields(slide, 2) || !label(&slide["title"], 80, false) {
            return Err(INVALID.into());
        }
        let items = list(&slide["items"], 20)?;
        total += items.len();
        if total > 300 {
            return Err("Une présentation accepte au maximum 300 placements.".into());
        }
        let mut used = BTreeSet::new();
        for item in items {
            let id = identifier(&item["id"], 32)?;
            let (w, h) = (tenths(&item["w"])?, tenths(&item["h"])?);
            if !fields(item, 5)
                || !widgets.contains(id)
                || !used.insert(id)
                || w < 50
                || h < 50
                || tenths(&item["x"])? + w > 1000
                || tenths(&item["y"])? + h > 1000
            {
                return Err(INVALID.into());
            }
        }
    }
    Ok(())
}

/// Refus d’ouvrir ou de remplacer des tableaux que cette version ne sait pas lire en entier.
pub(crate) const NEWER: &str = "Ces tableaux viennent d’une version plus récente de WAPTEXT. Ils restent dans le fichier. Mettez cette version à jour pour les ouvrir.";
/// Une version qui ajoute un champ aux tableaux les numérote 2 ou plus. Le fichier maître les garde
/// et reste ouvert : les lieux, les règles et l’affichage servent toujours.
pub(crate) fn newer_supervision(value: &Value) -> bool {
    value["version"].as_u64().is_some_and(|v| v > 1)
}
pub(crate) fn check_supervision(value: &Value) -> Result<(), String> {
    let mut ids = BTreeSet::new();
    for board in list(&value["boards"], 8)? {
        if !fields(board, 4)
            || !ids.insert(identifier(&board["id"], 32)?)
            || !label(&board["title"], 48, false)
        {
            return Err(INVALID.into());
        }
        let mut widgets = BTreeSet::new();
        for item in list(&board["widgets"], 40)? {
            if !widgets.insert(widget(item)?) {
                return Err(INVALID.into());
            }
        }
        slides(&board["slides"], &widgets)?;
    }
    if !fields(value, 2) || !ids.contains(identifier(&value["active"], 32)?) {
        return Err(INVALID.into());
    }
    Ok(())
}

fn profiles(text: Option<&str>) -> Result<Vec<Value>, String> {
    let Some(text) = text else {
        return Ok(Vec::new());
    };
    let mut data: Value = serde_json::from_str(text).map_err(|_| CORRUPT)?;
    if !fields(&data, 1) || !master::unique_keys(text) {
        return Err(CORRUPT.into());
    }
    let profiles = data["profiles"].as_array_mut().ok_or(CORRUPT)?;
    let mut seen = BTreeSet::new();
    for item in profiles.iter() {
        if !fields(item, 3)
            || !seen.insert(identity(item).map_err(|_| CORRUPT)?)
            || check_supervision(&item["supervision"]).is_err()
        {
            return Err(CORRUPT.into());
        }
    }
    Ok(std::mem::take(profiles))
}

fn belongs(v: &Value, owner: Owner<'_>) -> bool {
    v["server"] == owner.0 && v["user"] == owner.1
}

fn replace(mut entries: Vec<Value>, owner: Owner<'_>, previous: &Value, next: &Value) -> Data {
    if let Some(current) = entries.iter_mut().find(|e| belongs(e, owner)) {
        if &current["supervision"] != previous {
            return Err(STALE.into());
        }
        current["supervision"] = next.clone();
    } else {
        if !previous.is_null() {
            return Err(STALE.into());
        }
        entries.push(json!({"server":owner.0,"user":owner.1,"supervision":next}));
    }
    Ok(json!({"profiles":entries}))
}

pub(crate) fn export_supervision(owner: Option<&Value>) -> Data {
    if master::writable() {
        let boards = master::item("supervision").unwrap_or(Value::Null);
        return if newer_supervision(&boards) { Err(NEWER.into()) } else { Ok(boards) };
    }
    let Some(owner) = owner else {
        return Ok(Value::Null);
    };
    let pair = identity(owner)?;
    #[cfg(all(windows, not(test)))]
    let _guard = storage::lock(Entry::Supervision)?;
    let mut entries = profiles(storage::read(Entry::Supervision)?.as_deref())?;
    Ok(entries
        .iter_mut()
        .find(|e| belongs(e, pair))
        .map(|e| e["supervision"].take())
        .unwrap_or_default())
}

pub(crate) fn supervision(identity_value: &Value) -> Data {
    if identity(identity_value).is_err() {
        return Ok(Value::Null);
    }
    export_supervision(Some(identity_value))
}

pub(crate) fn save_supervision(v: &Value, identity_value: &Value) -> Data {
    let owner = identity(identity_value).map_err(|_| "Session WAPT non ouverte.")?;
    let next = &v["supervision"];
    check_supervision(next)?;
    let previous = v.get("previous").ok_or(STALE)?;
    let saved = if master::portable_for_save()? {
        master::save_supervision(previous, next)
    } else {
        store(owner, previous, next)
    };
    settle(saved, next, || export_supervision(Some(identity_value)))
}

fn store(owner: Owner<'_>, previous: &Value, next: &Value) -> Result<(), String> {
    let _guard = storage::lock(Entry::Supervision)?;
    let entries = profiles(storage::read(Entry::Supervision)?.as_deref())?;
    let text = replace(entries, owner, previous, next)?.to_string();
    storage::write(Entry::Supervision, &text)?;
    if storage::read(Entry::Supervision)?.as_ref() != Some(&text) {
        return Err(REG_ERROR.into());
    }
    Ok(())
}

// Une autre fenêtre a enregistré entre-temps. Rien n’est écrit. Sa version revient avec le
// refus : la page peut la reprendre ou garder la sienne, sans relire le parc.
fn settle(saved: Result<(), String>, next: &Value, current: impl FnOnce() -> Data) -> Data {
    match saved {
        Ok(()) => Ok(json!({"supervision":next})),
        Err(e) if e == STALE => Ok(json!({"conflict":true,"supervision":current()?})),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const OWNER: Owner<'_> = ("https://wapt.example.invalid", "atelier");

    fn document() -> Value {
        json!({"active":"b1","boards":[{"id":"b1","title":"Synthèse","widgets":[
            {"id":"w1","metric":"pin-hosts-1","title":"Effectif","section":"Parc","type":"number",
             "size":"normal","filter":"all","limit":6,"threshold":null}
        ],"slides":[{"title":"Activité","items":[{"id":"w1","x":0.1,"y":95,"w":99.9,"h":5}]}]}]})
    }

    #[test]
    fn un_conflit_rend_la_version_de_l_autre_fenetre() {
        let (mine, other) = (document(), json!({"active":"b2","boards":[]}));
        let kept = settle(Ok(()), &mine, || panic!("rien à relire")).unwrap();
        assert_eq!(kept, json!({"supervision":mine}));
        let refused = settle(Err(STALE.into()), &mine, || Ok(other.clone())).unwrap();
        assert_eq!(refused, json!({"conflict":true,"supervision":other}));
        // Un support refusé reste un échec. Il n’est pas présenté comme un conflit.
        assert_eq!(settle(Err(REG_ERROR.into()), &mine, || Ok(Value::Null)).unwrap_err(), REG_ERROR);
    }

    #[test]
    fn comptes_et_serveurs_isoles_et_conflit_de_fenetre() {
        let doc = document();
        let mut state = profiles(None).unwrap();
        for owner in [
            OWNER,
            (OWNER.0, "autre"),
            ("https://autre.invalid", OWNER.1),
        ] {
            let data = replace(state, owner, &Value::Null, &doc).unwrap();
            state = profiles(Some(&data.to_string())).unwrap();
        }
        let mut new = doc.clone();
        new["boards"][0]["slides"] = json!([]);
        let updated = replace(state, OWNER, &doc, &new).unwrap();
        let rows = profiles(Some(&updated.to_string())).unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0]["supervision"], new);
        assert_eq!(rows[1]["supervision"], doc);
        assert_eq!(rows[2]["supervision"], doc);
        for previous in [Value::Null, doc.clone()] {
            assert_eq!(
                replace(rows.clone(), OWNER, &previous, &new).unwrap_err(),
                STALE
            );
        }
        assert_eq!(replace(vec![], OWNER, &doc, &new).unwrap_err(), STALE);
        assert!(save_supervision(
            &json!({"supervision":doc}),
            &json!({"user":OWNER.1,"server":OWNER.0})
        )
        .is_err());
        assert!(save_supervision(&json!({"supervision":doc,"previous":null}), &json!({})).is_err());
        assert_eq!(supervision(&json!({})), Ok(Value::Null));
        let same = &rows[0];
        let double = json!({"profiles":[same,same]});
        assert!(profiles(Some(&double.to_string())).is_err());
        for text in [
            "",
            "{",
            "{}",
            r#"{"profiles":[],"profiles":[]}"#,
            r#"{"profiles":[{}]}"#,
        ] {
            assert!(profiles(Some(text)).is_err());
        }
    }

    #[test]
    fn aucune_donnee_ni_identite_a_aucun_niveau() {
        let doc = document();
        check_supervision(&doc).unwrap();
        for path in [
            "",
            "/boards/0",
            "/boards/0/widgets/0",
            "/boards/0/slides/0",
            "/boards/0/slides/0/items/0",
        ] {
            for key in [
                "user", "server", "token", "results", "rows", "snapshot", "script", "password",
            ] {
                let mut copy = doc.clone();
                copy.pointer_mut(path).unwrap()[key] = json!("EXCLU");
                let err = check_supervision(&copy).unwrap_err();
                assert!(!err.contains("EXCLU"));
                let master = json!({"format":"WAPTEXT-Master-3","supervision":copy});
                assert!(master::checked(&master.to_string()).is_none());
            }
        }
        let mut replaced = doc.clone();
        let widget = &mut replaced["boards"][0]["widgets"][0];
        widget.as_object_mut().unwrap().remove("threshold");
        widget["rows"] = json!([]);
        assert!(check_supervision(&replaced).is_err());
    }

    #[test]
    fn titres_types_identifiants_et_dimensions_bornes() {
        let mut doc = document();
        for (path, value) in [
            ("/active", json!("absent")),
            ("/boards", json!([])),
            ("/boards/0/title", json!("a".repeat(49))),
            ("/boards/0/widgets/0/title", json!("a".repeat(65))),
            ("/boards/0/widgets/0/id", json!("w!".repeat(3))),
            ("/boards/0/widgets/0/section", json!("Parc\n")),
            ("/boards/0/widgets/0/metric", json!("a".repeat(49))),
            ("/boards/0/widgets/0/type", json!("html")),
            ("/boards/0/widgets/0/size", json!("huge")),
            ("/boards/0/widgets/0/filter", json!("custom")),
            ("/boards/0/widgets/0/limit", json!(21)),
            ("/boards/0/widgets/0/threshold", json!(10_000_001)),
            ("/boards/0/slides/0/title", json!("  ")),
            ("/boards/0/slides/0/items/0/id", json!("absent")),
            ("/boards/0/slides/0/items/0/x", json!(0.11)),
            ("/boards/0/slides/0/items/0/y", json!(-1)),
            ("/boards/0/slides/0/items/0/w", json!(100)),
            ("/boards/0/slides/0/items/0/h", json!(4.9)),
            ("/boards/0/slides/0/items/0/h", json!("5")),
        ] {
            let mut copy = doc.clone();
            *copy.pointer_mut(path).unwrap() = value;
            assert!(check_supervision(&copy).is_err(), "{path}");
        }
        for path in ["/boards", "/boards/0/widgets", "/boards/0/slides/0/items"] {
            let mut copy = doc.clone();
            let array = copy.pointer_mut(path).unwrap().as_array_mut().unwrap();
            array.push(array[0].clone());
            assert!(check_supervision(&copy).is_err(), "{path}");
        }
        let board = &mut doc["boards"][0];
        board["widgets"] = json!([]);
        board["slides"][0]["items"] = json!([]);
        check_supervision(&doc).unwrap();
    }

    #[test]
    fn limites_par_tableau_et_par_page() {
        let mut doc = document();
        let make = |template: &Value, n| {
            Value::Array(
                (0..n)
                    .map(|i| {
                        let mut item = template.clone();
                        item["id"] = json!(format!("w{i}"));
                        item
                    })
                    .collect(),
            )
        };
        let w = doc["boards"][0]["widgets"][0].clone();
        let cell = doc["boards"][0]["slides"][0]["items"][0].clone();
        doc["boards"][0]["widgets"] = make(&w, 40);
        let page = json!({"title":"Bilan","items":make(&cell,20)});
        let mut pages = vec![page; 15];
        pages.resize(40, json!({"title":"Suite","items":[]}));
        doc["boards"][0]["slides"] = Value::Array(pages);
        check_supervision(&doc).unwrap();
        let mut eight = doc.clone();
        eight["boards"] = make(&doc["boards"][0], 8);
        eight["active"] = json!("w0");
        check_supervision(&eight).unwrap();
        eight["boards"]
            .as_array_mut()
            .unwrap()
            .push(doc["boards"][0].clone());
        assert!(check_supervision(&eight).is_err());
        for (path, value) in [
            ("/boards/0/widgets", make(&w, 41)),
            ("/boards/0/slides/0/items", make(&cell, 21)),
            ("/boards/0/slides/15/items", make(&cell, 1)),
            (
                "/boards/0/slides",
                Value::Array(vec![json!({"title":"Suite","items":[]}); 41]),
            ),
        ] {
            let mut copy = doc.clone();
            *copy.pointer_mut(path).unwrap() = value;
            assert!(check_supervision(&copy).is_err(), "{path}");
        }
    }
}
