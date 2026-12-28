//! Instantané de l'agent relayé par le serveur de la session WAPT.
//! Certains agents (notamment 2.6.1) exigent la signature du client.
//! Un refus ne prouve ni l'arrêt du service ni l'absence de tâches.
use super::{decode, encoded, tracking, Data, Reader, DENIED};
use serde_json::{json, Value};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

const LIMIT: usize = 100;
const INCOMPLETE: &str = "File WAPT incomplète ou incohérente. Actualisez le poste.";
const UNAVAILABLE: &str = "File en direct indisponible. L’agent peut être déconnecté, ne pas avoir répondu à temps ou exiger une requête signée.";

fn kind(class: &str) -> &'static str {
    match class {
        "WaptPackageInstall" => "Installation",
        "WaptPackageRemove" => "Désinstallation",
        "WaptPackageForget" => "Oubli de paquet",
        "WaptAuditPackage" => "Audit",
        "WaptDownloadPackage" => "Téléchargement",
        "WaptDownloadUpgrade" => "Téléchargement des mises à jour",
        "WaptUpgrade" => "Mise à niveau",
        "WaptUpdate" => "Actualisation du catalogue",
        "WaptUpdateServerStatus" => "Remontée d’état",
        "WaptClientUpgrade" => "Mise à jour de l’agent",
        "WaptServiceRestart" => "Redémarrage du service",
        "WaptHostReboot" => "Redémarrage du poste",
        "WaptHostShutdown" => "Extinction du poste",
        "WaptCleanup" => "Nettoyage",
        "WaptSyncRepo" => "Synchronisation du dépôt",
        "WaptRunSessionSetup" => "Configuration de session",
        "WaptWUATask" => "Windows Update",
        _ => "Autre tâche",
    }
}

fn date(v: &Value) -> Option<&str> {
    let s = v.as_str()?;
    if !(19..=35).contains(&s.len()) || s.as_bytes()[10] != b'T' {
        return None;
    }
    // datetime.isoformat() peut omettre la zone. La conserver telle quelle.
    OffsetDateTime::parse(s, &Rfc3339)
        .or_else(|_| OffsetDateTime::parse(&format!("{s}Z"), &Rfc3339))
        .ok()?;
    Some(s)
}

// WaptPackageInstall 2.6.1 ne sérialise pas packagenames. À défaut,
// n'accepter que les formes exactes du client FR/EN avec le même ID.
// Jamais de recherche partielle dans la description, le résultat ou le log.
fn package<'a>(task: &'a Value, class: &str, id: u64) -> Option<&'a str> {
    let mut name = None;
    for key in ["package", "package_name", "packagenames"] {
        let Some(field) = task.get(key) else { continue };
        let candidate = match field {
            Value::String(s) => s.as_str(),
            Value::Array(a) if a.len() == 1 => a[0].as_str()?,
            _ => return None,
        };
        if !tracking::valid_name(candidate) || name.is_some_and(|s| s != candidate) {
            return None;
        }
        name = Some(candidate);
    }
    let templates = match class {
        "WaptPackageInstall" => [("Installation de ", "tâche"), ("Installation of ", "task")],
        "WaptPackageRemove" => [("Désinstallation de ", "task"), ("Uninstall of ", "task")],
        "WaptDownloadPackage" => [("Téléchargement de ", "tâche"), ("Download of ", "task")],
        "WaptPackageForget" => [("Oubli de ", "task"), ("Forget ", "task")],
        _ => return name,
    };
    if let Some(description) = task["description"].as_str() {
        for (prefix, label) in templates {
            if let Some(rest) = description.strip_prefix(prefix) {
                let single = rest.strip_suffix(&format!(" ({label} #{id})"))?;
                if !tracking::valid_name(single) || name.is_some_and(|s| s != single) {
                    return None;
                }
                return Some(single);
            }
        }
    }
    name
}

fn check_host(row: &Value, uid: &str) -> Result<(), String> {
    for key in ["uuid", "host_uuid", "host_id"] {
        if row
            .get(key)
            .is_some_and(|v| !v.as_str().is_some_and(|s| s.eq_ignore_ascii_case(uid)))
        {
            return Err(INCOMPLETE.into());
        }
    }
    Ok(())
}

fn project(task: &Value, uid: &str, budget: &mut usize) -> Data {
    check_host(task, uid)?;
    let id = task["id"]
        .as_u64()
        .filter(|&n| n <= 9_007_199_254_740_991)
        .ok_or(INCOMPLETE)?;
    let class = task["classname"].as_str().unwrap_or_default();
    let name = package(task, class, id);
    let version = task["version"]
        .as_str()
        .filter(|v| name.is_some() && tracking::version(v))
        .unwrap_or_default();
    let journal = task["logs"]
        .as_str()
        .and_then(|raw| tracking::output(raw, name.unwrap_or_default(), version, budget));
    let progress = task["progress"]
        .as_f64()
        .filter(|n| (0.0..=100.0).contains(n));
    Ok(json!({
        "id":id, "kind":kind(class), "package":name, "progress":progress,
        "created":date(&task["create_date"]), "started":date(&task["start_date"]),
        "finished":date(&task["finish_date"]), "journal":journal
    }))
}

pub(super) fn load(reader: &mut Reader<'_>, uid: &str) -> Data {
    let (status, content) = reader.fetch(&format!(
        "/api/v3/host_tasks_status?uuid={}&client_tasks_timeout=5",
        encoded(uid)
    ))?;
    let reply = decode(status, content).map_err(|e| {
        if e == DENIED {
            UNAVAILABLE.to_owned()
        } else {
            e
        }
    })?;
    let raw = reply.data;
    check_host(&raw, uid)?;
    if reply.more {
        return Err(INCOMPLETE.into());
    }
    let mut budget = 64 * 1024;
    let running = match raw.get("running").ok_or(INCOMPLETE)? {
        Value::Null => Value::Null,
        task => project(task, uid, &mut budget)?,
    };
    let mut out = json!({"uuid":uid, "running":running, "counts":{}, "truncated":false});
    for field in ["pending", "errors", "done", "cancelled"] {
        let rows = raw[field].as_array().ok_or(INCOMPLETE)?;
        out["counts"][field] = json!(rows.len());
        if rows.len() > LIMIT {
            out["truncated"] = json!(true);
        }
        // Garder le début de la file et la fin des historiques dans l'ordre reçu.
        let start = if field == "pending" {
            0
        } else {
            rows.len().saturating_sub(LIMIT)
        };
        let tasks = rows[start..]
            .iter()
            .take(LIMIT)
            .map(|task| project(task, uid, &mut budget))
            .collect::<Result<Vec<_>, _>>()?;
        out[field] = Value::Array(tasks);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::super::{Queries, EXPIRED};
    use super::*;

    fn empty() -> Value {
        json!({"running":null, "pending":[], "done":[], "errors":[], "cancelled":[]})
    }

    fn query(result: Value) -> Data {
        let mut queries = Queries::default();
        queries
            .by_id
            .insert("h:1".to_string(), Some("poste".to_string()));
        queries.run(&json!({"op":"tasks","uuid":"H:1"}), |uri| {
            assert_eq!(
                uri,
                "/api/v3/host_tasks_status?uuid=H%3A1&client_tasks_timeout=5"
            );
            Ok(json!({"http_status":200,"content":{"success":true,"result":result}}))
        })
    }

    #[test]
    fn live_projection_keeps_only_safe_evidence() {
        let mut raw = empty();
        raw["running"] = json!({
            "id":7,"classname":"WaptPackageInstall","progress":42.5,
            "create_date":"2026-01-02T03:04:05.123456","start_date":"2026-01-02T03:05:00+01:00",
            "finish_date":"2026-02-31T12:00:00","description":"Installation de demo-zip (tâche #7)",
            "result":{"password":"PRIVE"},"runstatus":"PRIVE","summary":"PRIVE","created_by":"PRIVE",
            "logs":"Installation de demo-zip\nPRIVE\nexit code: 0"
        });
        raw["pending"] = json!([{"id":8, "classname":"PRIVE","progress":101,
            "packagenames":["demo-app"],"logs":"PRIVE"}]);
        let out = query(raw).unwrap();
        assert!(!out.to_string().contains("PRIVE"));
        let run = &out["running"];
        assert_eq!(run["kind"], "Installation");
        assert_eq!(run["package"], "demo-zip");
        assert_eq!(run["progress"], 42.5);
        assert_eq!(run["created"], "2026-01-02T03:04:05.123456");
        assert_eq!(run["started"], "2026-01-02T03:05:00+01:00");
        assert!(run["finished"].is_null());
        assert_eq!(
            run["journal"]["lines"],
            json!(["Installation de demo-zip", "exit code: 0"])
        );
        assert_eq!(run["journal"]["omitted"], 1);
        assert_eq!(out["pending"][0]["package"], "demo-app");
        assert_eq!(out["pending"][0]["kind"], "Autre tâche");
        assert!(out["pending"][0]["journal"].is_null());
        assert!(out["pending"][0]["progress"].is_null());
    }

    #[test]
    fn no_package_guess_on_conflict_or_free_text() {
        for row in [
            json!({"description":"Installation de demo (tâche #8)"}),
            json!({"description":"Installation of a,b (task #7)"}),
            json!({"description":"Installation de demo (tâche #7) suite"}),
            json!({"package":"a","packagenames":["b"]}),
            json!({"packagenames":["demo","extra"], "description":"Installation of demo (task #7)"}),
            json!({"package":"demo","description":"Installation of autre (task #7)"}),
            json!({"package":"password-demo"}),
            json!({"package":"a/../demo"}),
            json!({"summary":"demo","logs":"Installing demo"}),
        ] {
            assert_eq!(package(&row, "WaptPackageInstall", 7), None);
        }
    }

    #[test]
    fn missing_or_cross_host_data_never_means_empty() {
        assert!(query(empty()).unwrap()["running"].is_null());
        assert!(query(json!({"last_event_id":1})).is_err());
        for (key, value) in [
            ("uuid", json!("autre")),
            ("running", json!({"id":4,"host_uuid":"autre"})),
            ("running", json!({"id":"texte"})),
            ("pending", json!([null])),
            ("cancelled", Value::Null),
        ] {
            let mut raw = empty();
            raw[key] = value;
            assert!(query(raw).is_err());
        }
        for status in [200, 401, 403, 404, 429, 500] {
            let mut get = |_: &str| {
                Ok(
                    json!({"http_status":status,"content":{"success":false,"msg":"PRIVE","result":empty()}}),
                )
            };
            let err = load(
                &mut Reader {
                    get: &mut get,
                    warnings: vec![],
                },
                "H",
            )
            .unwrap_err();
            assert!(!err.contains("PRIVE"));
            if status == 401 {
                assert_eq!(err, EXPIRED);
            }
            if status == 200 {
                assert_eq!(err, UNAVAILABLE);
            }
        }
    }

    #[test]
    fn queue_order_and_recent_history_are_bounded() {
        let mut raw = empty();
        let rows: Vec<_> = (0..LIMIT + 3).map(|id| json!({"id":id})).collect();
        raw["pending"] = json!(rows);
        raw["done"] = json!(rows);
        let out = query(raw).unwrap();
        assert_eq!(out["truncated"], true);
        assert_eq!(out["counts"]["pending"], LIMIT + 3);
        assert_eq!(out["pending"].as_array().unwrap().len(), LIMIT);
        assert_eq!(out["pending"][0]["id"], 0);
        assert_eq!(out["done"][0]["id"], 3);
        assert_eq!(out["done"][LIMIT - 1]["id"], LIMIT + 2);
    }
}
