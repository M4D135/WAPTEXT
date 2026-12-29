//! Les règles de nommage restent attachées au lieu identifié, sans contexte d’annuaire.
use super::{text, BAD};
use serde_json::{json, Value};
use std::collections::BTreeSet;

const LIMIT: usize = 256;

fn code(value: &Value) -> Result<String, String> {
    let code = text(value).to_ascii_uppercase();
    if !(1..=6).contains(&code.len()) || !code.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(BAD.into());
    }
    Ok(code)
}

pub(super) fn status(row: &Value) -> Option<bool> {
    row["preprod"]
        .as_bool()
        .or_else(|| row["siteType"].as_str().map(|t| t == "preprod"))
}

pub(super) fn read(source: &Value, row: &mut Value) -> Result<(), String> {
    if let Some(flag) = source.get("preprod") {
        row["preprod"] = json!(flag.as_bool().ok_or(BAD)?);
    }
    if let Some(kind) = source.get("siteType") {
        if !matches!(text(kind), "site" | "preprod")
            || row["preprod"]
                .as_bool()
                .is_some_and(|v| v != (kind == "preprod"))
        {
            return Err(BAD.into());
        }
        row["siteType"] = kind.clone();
    }
    if let Some(service) = source.get("preprodService") {
        if status(row) != Some(true) {
            return Err(BAD.into());
        }
        row["preprodService"] = json!(code(service)?);
    }
    if let Some(codes) = source.get("linkedCodes") {
        // La validation du référentiel précède la projection des fiches.
        row["linkedCodes"] = codes.clone();
    }
    if let Some(values) = source.get("services") {
        let list = values.as_array().filter(|v| v.len() <= LIMIT).ok_or(BAD)?;
        let mut codes = BTreeSet::new();
        for v in list {
            if !codes.insert(code(v)?) {
                return Err(BAD.into());
            }
        }
        row["services"] = json!(codes);
    }
    Ok(())
}

pub(super) fn merge(dest: &mut Value, row: &Value, replace: bool) -> bool {
    if let (Some(a), Some(b)) = (status(dest), status(row)) {
        if a != b {
            if !replace {
                return false;
            }
            let Some(values) = dest.as_object_mut() else {
                return false;
            };
            for key in ["siteType", "preprod", "preprodService"] {
                values.remove(key);
            }
        }
    }
    for key in ["siteType", "preprod", "preprodService"] {
        if let Some(value) = row.get(key) {
            if !replace && dest.get(key).is_some_and(|old| old != value) {
                return false;
            }
            dest[key] = value.clone();
        }
    }
    for key in ["services", "linkedCodes"] {
        let Some(new) = row[key].as_array() else {
            continue;
        };
        let mut codes: BTreeSet<_> = new.iter().map(text).collect();
        if !replace {
            if let Some(old) = dest[key].as_array() {
                codes.extend(old.iter().map(text));
            }
        }
        if key == "services" && codes.len() > LIMIT {
            return false;
        }
        // La limite des rattachements est contrôlée sur le résultat final.
        dest[key] = json!(codes);
    }
    true
}
