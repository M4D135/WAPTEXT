//! L’UUID de ciblage vient uniquement des colonnes d’identité WAPT.
//! La clé normalisée sert au contrôle des collisions, jamais à une requête.
use super::*;

const ZERO: &str = "00000000-0000-0000-0000-000000000000";
const ONES: &str = "ffffffff-ffff-ffff-ffff-ffffffffffff";

pub(crate) fn key(raw: &str) -> String {
    let s = raw.trim();
    s.strip_prefix('{')
        .and_then(|v| v.strip_suffix('}'))
        .unwrap_or(s)
        .trim()
        .to_lowercase()
}

pub(crate) fn issue(raw: &str) -> Option<&'static str> {
    let id = key(raw);
    if id.is_empty() || id == ZERO || id == "00000000000000000000000000000000" {
        return Some("missing");
    }
    if id == ONES
        || raw.chars().count() > 255
        || !raw.chars().any(char::is_alphanumeric)
        || !raw
            .chars()
            .all(|c| c.is_alphanumeric() || "_.:-".contains(c))
    {
        return Some("invalid");
    }
    None
}

pub(super) fn host_text(row: &Value, keys: &[&str]) -> String {
    let exact = pick(row, keys);
    if !exact.is_empty() {
        return exact;
    }
    row.as_object()
        .into_iter()
        .flatten()
        .find(|(k, _)| keys.iter().any(|key| k.trim().eq_ignore_ascii_case(key)))
        .map(|(_, v)| text(v))
        .unwrap_or_default()
}

fn candidates(row: &Value) -> (Vec<&str>, bool) {
    let mut ids = Vec::new();
    let mut malformed = false;
    for v in row
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(k, _)| {
            ["uuid", "host_uuid", "host_id", "host.uuid", "host/uuid"]
                .iter()
                .any(|alias| k.trim().eq_ignore_ascii_case(alias))
        })
        .map(|(_, v)| v)
        .chain(row["host"].get("uuid"))
    {
        match v {
            Value::Null => (),
            Value::String(s) if s.trim().is_empty() => (),
            Value::String(s) if !s.chars().any(char::is_control) && s.len() <= 1024 => {
                let id = s.trim();
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
            _ => malformed = true,
        }
    }
    (ids, malformed)
}

#[derive(Default)]
pub(super) struct Inventory {
    pub(super) hosts: Vec<Value>,
    pub(super) by_id: HashMap<String, Option<String>>,
    counts: [usize; 3],
}

impl Inventory {
    pub(super) fn read(rows: Vec<Value>) -> Self {
        let mut inventory = Inventory {
            hosts: Vec::with_capacity(rows.len()),
            by_id: HashMap::with_capacity(rows.len()),
            ..Default::default()
        };
        for row in rows {
            let mut host = host_row(&row);
            let (values, malformed) = candidates(&row);
            if malformed || values.len() > 1 {
                // Une seconde ligne portant l’un de ces identifiants ne doit
                // pas redevenir ciblable à cause du rejet de la première.
                for raw in values {
                    inventory.by_id.insert(key(raw), None);
                }
                host["uuidIssue"] = json!("invalid");
            } else if let Some(raw) = values.first() {
                host["uuid"] = json!(raw);
                if issue(raw) != Some("missing") {
                    let value = issue(raw).is_none().then(|| text(&host["name"]));
                    inventory
                        .by_id
                        .entry(key(raw))
                        .and_modify(|v| *v = None)
                        .or_insert(value);
                }
            }
            inventory.hosts.push(host);
        }
        let mut frequencies = HashMap::<String, usize>::new();
        for host in &inventory.hosts {
            let raw = host["uuid"].as_str().unwrap_or_default();
            if !raw.is_empty() {
                *frequencies.entry(key(raw)).or_default() += 1;
            }
        }
        for host in &mut inventory.hosts {
            let raw = host["uuid"].as_str().unwrap_or_default();
            let id = key(raw);
            let state = if host["uuidIssue"] == "invalid" {
                Some("invalid")
            } else if issue(raw) == Some("missing") {
                Some("missing")
            } else if frequencies.get(&id).is_some_and(|&n| n > 1)
                || (issue(raw).is_none() && matches!(inventory.by_id.get(&id), Some(None)))
            {
                Some("shared")
            } else {
                issue(raw)
            };
            if let Some(problem) = state {
                host["uuidIssue"] = json!(problem);
                inventory.counts[match problem {
                    "missing" => 0,
                    "shared" => 1,
                    _ => 2,
                }] += 1;
            }
        }
        inventory
    }

    pub(super) fn warning(&self) -> Option<String> {
        let affected = self.counts.iter().sum::<usize>();
        if affected == 0 {
            return None;
        }
        let count = |n| {
            if n == 1 {
                "1 fiche".into()
            } else {
                format!("{n} fiches")
            }
        };
        let causes = ["absents", "partagés", "invalides"]
            .into_iter()
            .zip(self.counts)
            .filter(|(_, n)| *n > 0)
            .map(|(name, n)| format!("{name} · {}", count(n)))
            .collect::<Vec<_>>()
            .join(", ");
        Some(format!("UUID à vérifier sur {} ({causes}). Détails bloqués pour ces fiches et écarts potentiellement incomplets.",count(affected)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(q: &mut Queries, rows: Value) -> Value {
        q.run(&json!({"op":"hosts"}), |_| {
            Ok(json!({"http_status":200,"content":{"success":true,"result":rows}}))
        })
        .unwrap()
    }

    fn denied(q: &mut Queries, ids: &[&str]) {
        for id in ids {
            assert!(q
                .run(&json!({"op":"host","uuid":id}), |_| panic!(
                    "La fiche ambiguë ne doit déclencher aucune lecture"
                ))
                .is_err());
        }
    }

    #[test]
    fn four_affected_records_are_visible_without_becoming_targets() {
        let mut q = Queries::default();
        let mut rows = vec![
            json!({"uuid":"","computer_name":"---","computer_fqdn":"pc.example.invalid"}),
            json!({"uuid":ZERO,"computer_name":"P2"}),
            json!({"uuid":"a1","computer_name":"P3"}),
            json!({"uuid":"{A1}","computer_name":"P4"}),
        ];
        rows.extend(
            (5..=3000).map(|i| json!({"uuid":format!("h:{i}"),"computer_name":format!("P{i}")})),
        );
        let mut data = read(&mut q, Value::Array(rows));
        let hosts = data["hosts"].as_array().unwrap();
        assert_eq!(hosts.len(), 3000);
        assert_eq!(hosts[0]["uuid"], "");
        assert_eq!(hosts[0]["fqdn"], "pc.example.invalid");
        assert_eq!(hosts[3]["uuid"], "{A1}");
        let issues = hosts
            .iter()
            .filter_map(|h| h.get("uuidIssue").and_then(Value::as_str))
            .collect::<Vec<_>>();
        assert_eq!(issues, ["missing", "missing", "shared", "shared"]);
        assert!(hosts[4..].iter().all(|h| h.get("uuidIssue").is_none()));
        denied(
            &mut q,
            &["", ZERO, "a1", "A1", "{A1}", "P3", "pc.example.invalid"],
        );
        crate::Inventory::default().process(&mut data);
        assert_eq!(data["delta"]["duplicate"], 1);
        assert_eq!(data["delta"]["missing"], 2);
        let warning = data["warning"].as_str().unwrap();
        assert_eq!(warning.matches("UUID").count(), 1);
        assert!(warning.contains("4 fiches"));
        assert_eq!(data["warningWithoutUuid"], "");
    }

    #[test]
    fn ambiguous_aliases_and_non_text_identity_are_never_inferred() {
        let mut q = Queries::default();
        let data = read(
            &mut q,
            json!([
                {"uuid":"x","host_uuid":"y","computer_name":"A"},
                {"uuid":"X","computer_name":"B"},
                {"uuid":["z"],"computer_name":"C"},
                {"uuid":true,"computer_name":"D"},
                {"uuid":123,"computer_name":"E"},
                {"uuid":"q\u{0}","computer_name":"F"},
                {"uuid":"---","computer_name":"G"},
                {"uuid":"a".repeat(256),"computer_name":"H"},
                {"uuid":"p&field","computer_name":"I"},
                {"uuid":null,"computer_name":"J","serialnr":"serial-test"},
            ]),
        );
        let hosts = data["hosts"].as_array().unwrap();
        for (i, h) in hosts.iter().enumerate() {
            assert_eq!(
                h["uuidIssue"],
                match i {
                    1 => "shared",
                    9 => "missing",
                    _ => "invalid",
                }
            );
        }
        assert_eq!(hosts[0]["uuid"], "");
        assert_eq!(hosts[9]["uuid"], "");
        denied(
            &mut q,
            &[
                "x",
                "X",
                "y",
                "z",
                "true",
                "123",
                "q",
                "---",
                "p&field",
                "serial-test",
            ],
        );
    }

    #[test]
    fn unambiguous_identity_survives_column_variants() {
        let mut q = Queries::default();
        let data = read(
            &mut q,
            json!({"fields":["UUID","host_info/computer_name"],"hosts":[["h:1","PC1"]]}),
        );
        assert_eq!(data["hosts"][0]["uuid"], "h:1");
        assert_eq!(data["hosts"][0]["name"], "PC1");
        assert_eq!(q.by_id["h:1"].as_deref(), Some("PC1"));
        assert_eq!(data["warning"], "");
        assert!(data.get("warningWithoutUuid").is_none());
    }

    #[test]
    fn repeated_identity_cannot_supply_a_reference_for_following_snapshot() {
        let mut q = Queries::default();
        let mut inventory = crate::Inventory::default();
        let single = json!([{"uuid":"a","computer_name":"P1","host_status":"OK"}]);
        let shared = json!([{"uuid":"a","computer_name":"P1","host_status":"ERROR"},{"uuid":"{A}","computer_name":"P2","host_status":"TO-UPGRADE"}]);
        for rows in [single.clone(), shared, single] {
            let mut data = read(&mut q, rows);
            inventory.process(&mut data);
            for count in ["added", "removed", "changed"] {
                assert_eq!(data["delta"][count], 0);
            }
            assert_eq!(data["insights"]["changes"], json!([]));
        }
    }

    #[test]
    fn other_server_and_scope_warnings_remain_when_uuid_warning_is_separate() {
        let mut q = Queries::default();
        let mut inventory = crate::Inventory::default();
        let mut initial = read(
            &mut q,
            Value::Array(
                (1..=12)
                    .map(|i| json!({"uuid":format!("h:{i}"),"computer_name":"PC"}))
                    .collect(),
            ),
        );
        inventory.process(&mut initial);
        let mut data=q.run(&json!({"op":"hosts"}),|uri| {
            if uri.contains("&columns=") {
                return Ok(json!({"http_status":400,"content":{}}));
            }
            Ok(json!({"http_status":200,"content":{"success":true,"result":[{"computer_name":"PC"}]}}))
        }).unwrap();
        inventory.process(&mut data);
        for key in ["warning", "warningWithoutUuid"] {
            let warning = data[key].as_str().unwrap();
            assert!(warning.contains("colonnes"));
            assert!(warning.contains("Périmètre réduit"));
            assert_eq!(warning.contains("UUID"), key == "warning");
        }
    }
}
