//! Observations de comptes remontées par l’agent. Aucune sonde sur le poste.
use super::{equipment, inventory, short, Data, Reader};
use serde_json::{json, Value};
use std::collections::HashSet;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

const AMBIGUOUS: &str = "Relevé de session incomplet ou ambigu. Aucun compte associé.";

/// Date écrite par WAPT, en secondes depuis 1970. L’agent peut omettre la zone : l’heure est alors lue en UTC.
pub(crate) fn moment(s: &str) -> Option<i64> {
    if !s.is_ascii() {
        return None;
    }
    let normalized = match s.len() {
        10 => format!("{s}T00:00:00Z"),
        19..=35 => s.replacen(' ', "T", 1),
        _ => return None,
    };
    OffsetDateTime::parse(&normalized, &Rfc3339)
        .or_else(|_| OffsetDateTime::parse(&format!("{normalized}Z"), &Rfc3339))
        .ok()
        .map(OffsetDateTime::unix_timestamp)
}
// La date reste affichée telle qu'elle a été lue.
fn valid_stamp(s: &str) -> bool {
    moment(s).is_some()
}

fn entry(account: &str, source: &str, stamp: &str) -> Option<Value> {
    if !inventory::account_name(account, false) || account.contains('$') {
        return None;
    }
    let mut row = json!({"account":account,"source":source,"stamp":stamp});
    if let Some(login) = crate::domenia::account(account) {
        row["login"] = Value::String(login);
    }
    Some(row)
}

pub(super) fn project(row: &Value, stamp: &str) -> Vec<Value> {
    let stamp = if valid_stamp(stamp) { stamp } else { "" };
    let mut result = Vec::new();
    for (field, source) in [
        ("connected_users", "connected"),
        ("last_logged_on_user", "last"),
    ] {
        let value = &row[field];
        let values = value
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_else(|| std::slice::from_ref(value));
        let mut seen = HashSet::new();
        for account in values
            .iter()
            .take(64)
            .filter_map(Value::as_str)
            .flat_map(|s| s.split([',', ';', '|', '\n']))
            .take(64)
            .map(str::trim)
        {
            if let Some(item) = entry(account, source, stamp) {
                if seen.insert(account.to_lowercase()) {
                    result.push(item);
                }
            }
        }
    }
    result
}

// Refuser notamment deux variantes de casse de la même propriété.
fn property<'a>(item: &'a Value, key: &str) -> Result<Option<&'a Value>, &'static str> {
    let fields = item
        .as_object()
        .filter(|o| o.len() <= 512)
        .ok_or(AMBIGUOUS)?;
    let mut matching = fields.iter().filter(|(k, _)| k.eq_ignore_ascii_case(key));
    let value = matching.next().map(|(_, v)| v);
    if matching.next().is_some() {
        return Err(AMBIGUOUS);
    }
    Ok(value)
}

pub(super) fn load(reader: &mut Reader<'_>, uid: &str, name: &str) -> Data {
    if name.is_empty() || uid == "00000000-0000-0000-0000-000000000000" {
        return Err(AMBIGUOUS.into());
    }
    let (records, truncated) = equipment::audits(reader, uid)?;
    if truncated {
        return Err(AMBIGUOUS.into());
    }
    let mut observation = None;
    for record in records {
        let section = record["value_section"].as_str().unwrap_or("").trim();
        let key = record["value_key"].as_str().unwrap_or("").trim();
        if !matches!(
            section.to_ascii_lowercase().as_str(),
            "host_inventory" | "wmi"
        ) {
            continue;
        }
        let direct = key.eq_ignore_ascii_case("Win32_ComputerSystem");
        if !direct && !key.eq_ignore_ascii_case("wmi") && !key.eq_ignore_ascii_case("wmi_info") {
            continue;
        }
        let payload = equipment::payload(&record["value"])?;
        let system = if direct {
            payload.as_ref()
        } else if let Some(v) = property(&payload, "Win32_ComputerSystem")? {
            v
        } else {
            continue;
        };
        let item = match system.as_array().map(Vec::as_slice) {
            Some([item]) => item,
            Some([]) => continue,
            Some(_) => return Err(AMBIGUOUS.into()),
            None => system,
        };
        for key in ["Name", "DNSHostName"] {
            if let Some(v) = property(item, key)? {
                if !v
                    .as_str()
                    .is_some_and(|s| s.eq_ignore_ascii_case(short(name)))
                {
                    return Err(AMBIGUOUS.into());
                }
            }
        }
        let Some(user) = property(item, "UserName")? else {
            continue;
        };
        let stamp = record["value_date"]
            .as_str()
            .filter(|s| valid_stamp(s))
            .ok_or(AMBIGUOUS)?;
        let account = if user.is_null() || user == "" {
            None
        } else {
            Some(entry(user.as_str().ok_or(AMBIGUOUS)?.trim(), "wmi", stamp).ok_or(AMBIGUOUS)?)
        };
        // latest_only peut fournir à la fois un audit global et un audit de classe.
        // En cas de divergence, ne jamais choisir le premier par hasard.
        if observation
            .as_ref()
            .is_some_and(|previous| previous != &account)
        {
            return Err(AMBIGUOUS.into());
        }
        observation = Some(account);
    }
    let users = observation.flatten().into_iter().collect::<Vec<_>>();
    if users.is_empty() {
        reader.warnings.push(
            "Aucune session de console indiquée dans le dernier relevé WMI de l’agent.".into(),
        );
    }
    Ok(json!({"uuid":uid,"relationUsers":users}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observations_preserve_sources_and_distinguish_the_inventory_from_last_contact() {
        let row = super::super::host_row(&json!({
            "connected_users":["Ana", "ana", "Béa"],"last_logged_on_user":"Ana",
            "last_seen_on":"2026-12-10","last_inventory_on":"2026-12-01T09:00:00"
        }));
        assert_eq!(row["user"], "Ana, ana, Béa");
        let users = row["relationUsers"].as_array().unwrap();
        assert_eq!(users.len(), 3);
        assert_eq!(users[0]["account"], "Ana");
        assert_eq!(users[1]["login"], "béa");
        assert_eq!(users[2]["login"], "ana");
        assert_eq!(users[2]["source"], "last");
        assert!(users.iter().all(|u| u["stamp"] == "2026-12-01T09:00:00"));
        let fallback = super::super::host_row(
            &json!({"last_logged_on_user":"Ana","last_seen_on":"2026-12-10"}),
        );
        assert_eq!(fallback["user"], "Ana");
        assert_eq!(fallback["relationUsers"][0]["stamp"], "");
        let foreign = project(
            &json!({"connected_users":["OTHERS\\Ana","PC1$","token=bad",{"name":"inattendu"}]}),
            "2026-02-30",
        );
        assert_eq!(
            foreign,
            json!([{"source":"connected","account":"OTHERS\\Ana","stamp":""}])
                .as_array()
                .unwrap()
                .clone()
        );
    }
}
