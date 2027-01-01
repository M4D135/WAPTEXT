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

// Un seuil en part ou en variation porte sa règle. Sans elle, c’est un nombre, comme avant.
fn rule(v: &Value) -> bool {
    let Some(rule) = v.get("rule") else { return true };
    let limit = v["threshold"].as_u64();
    fields(rule, 2)
        && matches!(rule["by"].as_str(), Some("all" | "site" | "service"))
        && match rule["kind"].as_str() {
            Some("count") => rule["by"] != "all" && limit.is_some(),
            Some("percent") => matches!(limit, Some(1..=100)),
            Some("delta") => matches!(limit, Some(1..)),
            Some("growth") => matches!(limit, Some(1..=1000)),
            _ => false,
        }
}
/// Champs, opérateurs et valeurs de l’assistant « Nouvelle règle », les mêmes que dans regles.js.
const CHOICES: &[(&str, &[&str])] = &[
    ("status", &["error", "upgrade", "ok"]),
    ("audit", &["error", "warning", "ok"]),
    ("reach", &["ok", "off"]),
];
const AGES: &[&str] = &["contact", "inventory"];
const TEXTS: &[&str] = &["os", "model", "ou", "site"];

fn condition(c: &Value) -> bool {
    let (Some(field), Some(op)) = (c["field"].as_str(), c["op"].as_str()) else { return false };
    let value = &c["value"];
    if let Some((_, known)) = CHOICES.iter().find(|(key, _)| *key == field) {
        return fields(c, 3) && matches!(op, "is" | "isNot") && value.as_str().is_some_and(|v| known.contains(&v));
    }
    let (age, version) = (AGES.contains(&field), field == "version");
    if !age && !version && !TEXTS.contains(&field) {
        return false;
    }
    if op == "missing" {
        return fields(c, 2);
    }
    fields(c, 3)
        && if age {
            matches!(op, "older" | "newer") && matches!(value.as_u64(), Some(1..=3650))
        } else if version {
            matches!(op, "is" | "below" | "above") && label(value, 60, false)
        } else {
            matches!(op, "is" | "contains") && label(value, 120, false)
        }
}
/// Un indicateur composé porte ses conditions, un paquet attendu son nom. Rien d’autre ne les porte.
fn own(v: &Value) -> bool {
    let (when, package) = (v.get("when"), v.get("package"));
    when.is_some() == (v["metric"] == "rule")
        && package.is_some() == (v["metric"] == "conf-package")
        && when.is_none_or(|w| {
            fields(w, 2)
                && w["all"].as_array().is_some_and(|a| (1..=5).contains(&a.len()) && a.iter().all(condition))
                && w["split"].as_str().is_some_and(|s| {
                    s.is_empty() || s == "version" || TEXTS.contains(&s) || CHOICES.iter().any(|(k, _)| *k == s)
                })
        })
        && package.is_none_or(|p| {
            fields(p, 3)
                && p["name"].as_str().is_some_and(|n| {
                    (1..=255).contains(&n.len())
                        && n.as_bytes()[0].is_ascii_alphanumeric()
                        && n.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.+-".contains(&b))
                })
                && p["version"].as_str().is_some_and(|s| {
                    s.len() <= 80 && s.bytes().all(|b| b.is_ascii_digit() || b".-".contains(&b))
                })
                && p["exact"].as_bool().is_some_and(|exact| !exact || p["version"] != "")
        })
}
const ADDED: [&str; 4] = ["rule", "when", "package", "note"];
fn added(v: &Value) -> usize {
    ADDED.iter().filter(|key| v.get(**key).is_some()).count()
}
fn widget(v: &Value) -> Result<&str, String> {
    if !fields(v, 9 + added(v))
        || !rule(v)
        || !own(v)
        || !label(&v["title"], 64, false)
        || !label(&v["section"], 40, true)
        || v.get("note").is_some_and(|note| !label(note, 160, false))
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

/// Texte du technicien sur une page. Les retours à la ligne sont permis.
fn prose(v: &Value, max: usize) -> bool {
    v.as_str().is_some_and(|s| {
        s.chars().count() <= max && !s.chars().any(|c| c != '\n' && c.is_control())
    })
}
/// Texte ou carte posé sur une page. `auto` se réécrit depuis chaque relevé et ne garde aucun chiffre.
fn block(v: &Value) -> bool {
    match v["kind"].as_str() {
        Some("map") => fields(v, 6),
        Some("text") if v.get("auto").is_some() => fields(v, 7) && matches!(v["auto"].as_str(), Some("cover" | "end")),
        Some("text") => {
            fields(v, 8 + usize::from(v.get("stamp").is_some()))
                && prose(&v["title"], 80)
                && prose(&v["text"], 1200)
                && v.get("stamp").is_none_or(|s| label(s, 96, false))
        }
        _ => false,
    }
}
/// Rend vrai si une page porte un champ que les versions précédentes ne connaissent pas.
fn slides(value: &Value, widgets: &BTreeSet<&str>) -> Result<bool, String> {
    let (mut total, mut rich) = (0, false);
    for slide in list(value, 40)? {
        let noted = slide.get("notes").is_some();
        if !fields(slide, 2 + usize::from(noted))
            || !label(&slide["title"], 80, false)
            || noted && (!prose(&slide["notes"], 2000) || slide["notes"] == "")
        {
            return Err(INVALID.into());
        }
        rich |= noted;
        let items = list(&slide["items"], 20)?;
        total += items.len();
        if total > 300 {
            return Err("Une présentation accepte au maximum 300 placements.".into());
        }
        let mut used = BTreeSet::new();
        for item in items {
            let id = identifier(&item["id"], 32)?;
            let (w, h) = (tenths(&item["w"])?, tenths(&item["h"])?);
            let placed = if item.get("kind").is_some() {
                rich = true;
                block(item) && !widgets.contains(id)
            } else {
                fields(item, 5) && widgets.contains(id)
            };
            if !placed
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
    Ok(rich)
}

/// Refus d’ouvrir ou de remplacer des tableaux que cette version ne sait pas lire en entier.
pub(crate) const NEWER: &str = "Ces tableaux viennent d’une version plus récente de WAPTEXT. Ils restent dans le fichier. Mettez cette version à jour pour les ouvrir.";
/// Une mesure ou un champ de widget ajouté depuis la 3.5-31, un texte, une carte ou des notes donnent la version 2 au document.
/// Une version qui ajoute un champ le numérote au-delà. Le fichier maître garde un document illisible ici et reste ouvert :
/// les lieux, les règles et l’affichage servent toujours.
pub(crate) fn newer_supervision(value: &Value) -> bool {
    value["version"]
        .as_u64()
        .is_some_and(|v| v > 2 || v == 2 && check_supervision(value).is_err())
}
pub(crate) fn check_supervision(value: &Value) -> Result<(), String> {
    let (mut ids, mut rich) = (BTreeSet::new(), false);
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
            rich |= added(item) > 0 || matches!(
                item["metric"].as_str(),
                Some("conf-errors" | "conf-quality" | "conf-windows" | "conf-site" | "conf-inventory"
                    | "conf-users" | "adw-locked" | "adw-passwordExpiry" | "adw-accountExpiry" | "adw-activity")
            );
        }
        rich |= slides(&board["slides"], &widgets)?;
    }
    // Le numéro 2 dit aux versions précédentes de garder ces tableaux sans les ouvrir. Il n’apparaît
    // qu’avec un champ nouveau : les autres documents restent lisibles partout.
    if rich != (value.get("version") == Some(&json!(2)))
        || !fields(value, 2 + usize::from(rich)) || !ids.contains(identifier(&value["active"], 32)?) {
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
    fn une_regle_de_seuil_numerote_les_tableaux() {
        let doc = |rule: Value, limit: Value, version: Value| {
            let mut d = document();
            let w = &mut d["boards"][0]["widgets"][0];
            w["threshold"] = limit;
            if !rule.is_null() {
                w["rule"] = rule;
            }
            if !version.is_null() {
                d["version"] = version;
            }
            check_supervision(&d).is_ok()
        };
        let regle = |kind: &str, by: &str| json!({"kind":kind,"by":by});
        for (kind, by, limit) in [("percent", "site", 10), ("delta", "all", 5), ("growth", "service", 1000), ("count", "site", 0)] {
            assert!(doc(regle(kind, by), json!(limit), json!(2)), "{kind}");
            // Sans numéro, une version antérieure refuserait tout le fichier.
            assert!(!doc(regle(kind, by), json!(limit), Value::Null), "{kind}");
            assert!(!doc(regle(kind, by), Value::Null, json!(2)), "{kind}");
        }
        for (kind, by, limit) in [("percent", "all", 101), ("percent", "all", 0), ("delta", "all", 0), ("growth", "all", 1001), ("count", "all", 4), ("autre", "all", 4), ("delta", "ou", 4)] {
            assert!(!doc(regle(kind, by), json!(limit), json!(2)), "{kind} {by} {limit}");
        }
        // Sans règle, le document reste celui des versions antérieures, sans numéro.
        assert!(doc(Value::Null, json!(4), Value::Null) && !doc(Value::Null, json!(4), json!(2)));
        assert!(!doc(json!({"kind":"delta","by":"all","de":"trop"}), json!(4), json!(2)));
        // Un numéro 2 illisible ici vient peut-être d’une version plus récente : gardé, jamais remplacé.
        assert!(newer_supervision(&json!({"version":3})) && newer_supervision(&json!({"version":2})));
    }

    #[test]
    fn une_note_courte_accompagne_un_widget() {
        let with = |note: Value, version: Value| {
            let mut d = document();
            d["boards"][0]["widgets"][0]["note"] = note;
            if !version.is_null() {
                d["version"] = version;
            }
            check_supervision(&d).is_ok()
        };
        assert!(with(json!("Chiffre relu le lundi."), json!(2)) && with(json!("é".repeat(80)), json!(2)));
        // Sans la version 2, une console antérieure refuserait tout le document sans le dire.
        assert!(!with(json!("Chiffre relu le lundi."), Value::Null));
        for bad in [json!(""), json!("  "), json!("deux\nlignes"), json!("x".repeat(161)), json!(7), Value::Null] {
            assert!(!with(bad.clone(), json!(2)), "{bad}");
        }
    }
    #[test]
    fn un_indicateur_compose_et_un_paquet_attendu_restent_bornes() {
        let doc = |metric: &str, key: &str, more: Value, version: Value| {
            let mut d = document();
            let w = &mut d["boards"][0]["widgets"][0];
            w["metric"] = json!(metric);
            if !key.is_empty() {
                w[key] = more;
            }
            if !version.is_null() {
                d["version"] = version;
            }
            check_supervision(&d).is_ok()
        };
        let when = |c: Value| json!({"all":[c],"split":""});
        let rule = |c: Value| doc("rule", "when", when(c), json!(2));
        for c in [
            json!({"field":"status","op":"is","value":"error"}), json!({"field":"reach","op":"isNot","value":"ok"}),
            json!({"field":"contact","op":"older","value":30}), json!({"field":"inventory","op":"missing"}),
            json!({"field":"version","op":"below","value":"2.6.1"}), json!({"field":"site","op":"contains","value":"Nord"}),
        ] {
            assert!(rule(c.clone()), "{c}");
            // Sans numéro, une version antérieure refuserait tout le fichier.
            assert!(!doc("rule", "when", when(c), Value::Null));
        }
        for c in [
            json!({"field":"uuid","op":"is","value":"x"}), json!({"field":"status","op":"is","value":"autre"}),
            json!({"field":"status","op":"missing"}), json!({"field":"contact","op":"older","value":0}),
            json!({"field":"contact","op":"older","value":3651}), json!({"field":"contact","op":"is","value":"30"}),
            json!({"field":"os","op":"contains","value":""}), json!({"field":"os","op":"missing","value":"x"}),
            json!({"field":"os","op":"below","value":"10"}), json!({"field":"os","op":"is","value":"x","de":"trop"}), json!("status"),
        ] {
            assert!(!rule(c.clone()), "{c}");
        }
        let ok = json!({"field":"status","op":"is","value":"ok"});
        for (w, good) in [
            (json!({"all":[ok],"split":"site"}), true), (json!({"all":[ok],"split":"contact"}), false), (json!({"all":[ok],"split":"uuid"}), false),
            (json!({"all":[],"split":""}), false), (json!({"all":vec![ok.clone(); 6],"split":""}), false), (json!({"all":[ok]}), false),
        ] {
            assert_eq!(doc("rule", "when", w.clone(), json!(2)), good, "{w}");
        }
        assert!(!doc("rule", "", Value::Null, Value::Null) && !doc("total", "when", when(ok), json!(2)));
        let package = |name: &str, version: &str, exact: Value| doc("conf-package", "package", json!({"name":name,"version":version,"exact":exact}), json!(2));
        assert!(package("demo-outil", "", json!(false)) && package("demo-outil", "2.0-1", json!(true)));
        for (name, version, exact) in [("", "", json!(false)), ("-x", "", json!(false)), ("demo outil", "", json!(false)), ("demo", "2.0;", json!(false)), ("demo", "", json!(true)), ("demo", "", json!(null))] {
            assert!(!package(name, version, exact.clone()), "{name} {version} {exact}");
        }
        assert!(!doc("conf-package", "", Value::Null, Value::Null));
        // Ces nouvelles mesures n’ont aucun champ supplémentaire. Une ancienne console
        // ne pourrait pourtant pas les calculer. Le document complet est protégé.
        for metric in [
            "conf-errors", "conf-quality", "conf-windows", "conf-site", "conf-inventory",
            "conf-users", "adw-locked", "adw-passwordExpiry", "adw-accountExpiry", "adw-activity",
        ] {
            assert!(doc(metric, "", Value::Null, json!(2)), "{metric}");
            assert!(!doc(metric, "", Value::Null, Value::Null), "{metric}");
        }
        // Un widget AD classique, identifié par sa clé, reste compatible.
        assert!(doc("adw-1", "", Value::Null, Value::Null));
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

    #[test]
    fn textes_carte_et_notes_portent_la_version_deux() {
        let mut doc = document();
        assert!(check_supervision(&doc).is_ok());
        doc["version"] = json!(2);
        assert!(check_supervision(&doc).is_err(), "numéro sans champ nouveau");
        let page = |items: Value| {
            let mut d = document();
            d["version"] = json!(2);
            d["boards"][0]["slides"] = json!([{"title":"Page","items":items}]);
            d
        };
        let text = |over: Value| {
            let mut item = json!({"id":"t1","kind":"text","title":"","text":"Ligne\nautre","x":0,"y":0,"w":50,"h":50});
            for (k, v) in over.as_object().unwrap() {
                item[k] = v.clone();
            }
            page(json!([item]))
        };
        let auto = |v: &str| page(json!([{"id":"t1","kind":"text","auto":v,"x":0,"y":0,"w":50,"h":50}]));
        let map = page(json!([{"id":"m1","kind":"map","x":0,"y":0,"w":50,"h":50}]));
        let mut noted = document();
        noted["version"] = json!(2);
        noted["boards"][0]["slides"][0]["notes"] = json!("Dire\nceci");
        for good in [&text(json!({})), &text(json!({"stamp":"01/06/2026 10:30"})), &auto("cover"), &auto("end"), &map, &noted] {
            assert!(check_supervision(good).is_ok(), "{good}");
            assert!(!newer_supervision(good));
            // La 3.5-28 garde intact tout document au-dessus de 1. Le même sans numéro serait refusé.
            assert!(good["version"].as_u64().is_some_and(|v| v > 1));
            let mut bare = good.clone();
            bare.as_object_mut().unwrap().remove("version");
            assert!(check_supervision(&bare).is_err());
        }
        for bad in [text(json!({"text":"a\tb"})), text(json!({"text":"x".repeat(1201)})), text(json!({"id":"w1"})), text(json!({"script":"x"})), auto("rows")] {
            assert!(check_supervision(&bad).is_err(), "{bad}");
            // Un champ inconnu vient peut-être d’une version plus récente : rien n’est remplacé.
            assert!(newer_supervision(&bad));
        }
        noted["boards"][0]["slides"][0]["notes"] = json!("");
        assert!(check_supervision(&noted).is_err());
    }
}
