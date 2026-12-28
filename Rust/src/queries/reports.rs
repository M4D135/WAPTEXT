//! WAPT Entreprise 2.6.1, waptserver/enterprise.py reporting_list,
//! model.py ReportingQueries. GET unique, liste triée côté serveur et sans
//! pagination. Seuls les identifiants et libellés traversent le pont WebView.
//! Les requêtes SQL, paramètres et instantanés ne sont ni lus ni exécutés ici.
use super::{decode, equipment::plain, sensitive, Data, Reader};
use serde_json::{json, Value};
use std::collections::HashSet;

const LIST: &str = "/api/v3/reporting_list";
const INCOMPLETE: &str = "Catalogue de rapports WAPT incomplet ou ambigu. Actualisez la liste.";

fn identifier(value: &Value) -> Option<u64> {
    if let Some(raw) = value.as_str() {
        let n = raw.parse::<u64>().ok()?;
        return (n.to_string() == raw).then_some(n);
    }
    value.as_u64()
}

fn label(value: &Value) -> Option<String> {
    let title = plain(value);
    if !value.is_string()
        || title.is_empty()
        || title.len() > 512
        || sensitive(&title)
        || title.contains(['=', '@', ';', '`'])
        || title.contains("//")
        || title.contains("--")
    {
        return None;
    }
    let lower = title.to_lowercase();
    if lower.starts_with("select ") || lower.contains(" from ") || lower.contains(" where ") {
        return None;
    }
    Some(title)
}

pub(super) fn load(reader: &mut Reader<'_>) -> Data {
    let (status, content) = reader.fetch(LIST)?;
    let reply = decode(status, content)?;
    let Value::Array(rows) = reply.data else {
        return Err(INCOMPLETE.into());
    };
    if reply.more || reply.total > rows.len() {
        return Err(INCOMPLETE.into());
    }

    let mut ids = HashSet::new();
    let mut reports = Vec::new();
    let mut hidden = false;
    for row in rows {
        // Le catalogue inclut aussi les numéros personnalisés. La validation
        // d'une demande d'exécution individuelle reste indépendante.
        let id = identifier(&row["id"])
            .filter(|id| ids.insert(*id))
            .ok_or(INCOMPLETE)?;
        let name = label(&row["name"]).unwrap_or_else(|| {
            hidden = true;
            format!("Rapport {id}")
        });
        reports.push(json!({"id":id.to_string(),"name":name}));
    }
    if hidden {
        reader.warnings.push(
            "Certains libellés sont absents ou masqués. Leurs numéros restent disponibles.".into(),
        );
    }
    Ok(json!({"reports":reports}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::queries::{Queries, EXPIRED};

    const PRIVATE: &str = "Ne-doit-pas-sortir";

    #[test]
    fn one_fixed_read_preserves_custom_ids_and_drops_definitions() {
        let mut calls = 0;
        let result = Queries::default().run(&json!({"op":"reports","report":"12&x=3"}), |uri| {
            calls += 1;
            assert_eq!(uri,"/api/v3/reporting_list");
            Ok(json!({"http_status":200,"content":{"success":true,"msg":PRIVATE,
                "result":[
                    {"id":42,"name":"État du parc","query":PRIVATE,"settings":{"sql":PRIVATE},"as_host_uuid":PRIVATE},
                    {"id":"1234567890","name":"État du parc","snapshot_name":PRIVATE},
                    {"id":0,"name":"Machines hors ligne"}
                ]}}))
        }).unwrap();
        assert_eq!(calls, 1);
        assert_eq!(
            result,
            json!({"warning":"","reports":[
                {"id":"42","name":"État du parc"},
                {"id":"1234567890","name":"État du parc"},
                {"id":"0","name":"Machines hors ligne"}
            ]})
        );
        assert!(!result.to_string().contains(PRIVATE));
    }

    #[test]
    fn masks_unsafe_names_without_losing_numbers_or_inventing_reports() {
        let mut q = Queries::default();
        for name in [
            json!(null),
            json!({"token":PRIVATE}),
            json!(format!("SELECT {PRIVATE} FROM t")),
            json!(format!("token={PRIVATE}")),
            json!(format!("<script>{PRIVATE}")),
        ] {
            let result = q
                .run(&json!({"op":"reports"}), |_| {
                    Ok(json!({
                        "http_status":200,"content":{"result":[{"id":81,"name":name}]}
                    }))
                })
                .unwrap();
            assert_eq!(result["reports"], json!([{"id":"81","name":"Rapport 81"}]));
            assert_ne!(result["warning"], "");
            assert!(!result.to_string().contains(PRIVATE));
        }
        let empty = q
            .run(&json!({"op":"reports"}), |_| {
                Ok(json!({"http_status":200,"content":{"result":[]}}))
            })
            .unwrap();
        assert_eq!(empty, json!({"reports":[],"warning":""}));
    }

    #[test]
    fn rejects_incomplete_duplicate_or_unauthorized_lists_without_retry() {
        let task = json!({"op":"reports"});
        for content in [
            json!({"result":[{"id":1}],"total_count":2}),
            json!({"result":[{"id":1}],"has_more":true}),
            json!({"result":[{"id":1},{"id":"1"}]}),
            json!({"result":[{"id":"1&query=test"}]}),
            json!({"result":[{"id":"01"}]}),
            json!({"result":[{"name":PRIVATE}]}),
            json!({"result":{"rows":[]}}),
            json!({"success":false,"result":[],"error":PRIVATE}),
        ] {
            let error = Queries::default()
                .run(&task, |_| Ok(json!({"http_status":200,"content":content})))
                .unwrap_err();
            assert!(!error.contains(PRIVATE));
        }
        for code in [401, 403, 404] {
            let mut q = Queries::default();
            let mut calls = 0;
            let error = q
                .run(&task, |_| {
                    calls += 1;
                    Ok(json!({"http_status":code,"content":PRIVATE}))
                })
                .unwrap_err();
            assert_eq!(calls, 1);
            assert!(!error.contains(PRIVATE));
            if code == 401 {
                assert_eq!(q.run(&task, |_| panic!()).unwrap_err(), EXPIRED);
            }
        }
    }
}
