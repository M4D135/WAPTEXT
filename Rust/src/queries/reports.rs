//! WAPT Entreprise 2.6.1, waptserver/enterprise.py reporting_list,
//! model.py ReportingQueries. GET unique, liste triée côté serveur et sans
//! pagination. Le pont WebView reçoit le numéro, le titre et, si nécessaire,
//! la raison de son remplacement.
//! Les requêtes SQL, paramètres et instantanés ne sont ni lus ni exécutés ici.
use super::{decode, equipment::plain, present, sensitive, table, Data, Reader};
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

// Les titres peuvent comparer un indicateur à un seuil. Ne jamais admettre
// de balise, d'affectation clé=valeur ou de comparaison à du texte libre.
fn comparisons(title: &str) -> bool {
    for (i, op) in title.match_indices(['<', '>', '=']) {
        let left = &title[..i];
        let right = &title[i + 1..];
        let rhs = if op == "=" {
            if left.ends_with(['<', '>']) {
                continue;
            }
            if !left.ends_with(' ') || !right.starts_with(' ') {
                return false;
            }
            right
        } else {
            right.strip_prefix('=').unwrap_or(right)
        };
        if !rhs.trim_start().starts_with(|c: char| c.is_ascii_digit()) {
            return false;
        }
    }
    true
}

fn label(value: &Value) -> Option<String> {
    let raw = value.as_str()?;
    if raw.len() > 512 || !comparisons(raw) {
        return None;
    }
    // Garder tous les contrôles de plain, y compris les caractères de
    // contrôle et les URL. Seuls les opérateurs validés sont neutralisés.
    let title = raw.trim();
    if plain(&json!(raw.replace(['<', '>'], " "))).is_empty()
        || sensitive(title)
        || title.contains(['@', ';', '`'])
        || title.contains("//")
        || title.contains("--")
    {
        return None;
    }
    let lower = title.to_lowercase();
    if lower.starts_with("select ") || lower.contains(" from ") || lower.contains(" where ") {
        return None;
    }
    Some(title.to_owned())
}

fn title(row: &Value) -> Result<String, &'static str> {
    // Ne jamais compléter avec une description libre, un instantané ou
    // une définition de requête, même en cas d'absence de tous les titres.
    let mut reason = "missing";
    for key in ["name", "title", "label", "report_name", "report_title"] {
        let value = &row[key];
        if value.is_null() || value.as_str().is_some_and(|s| s.trim().is_empty()) {
            continue;
        }
        if let Some(name) = label(value) {
            return Ok(name);
        }
        reason = "masked";
    }
    Err(reason)
}

fn catalog(data: Value) -> Result<Vec<Value>, String> {
    // Le lecteur tabulaire commun accepte aussi des inventaires. Exiger
    // une seule collection de rapports et refuser les enveloppes en erreur.
    if data.is_object() {
        let mut arrays = ["reports", "rows", "records", "items", "data"]
            .into_iter()
            .filter_map(|key| data[key].as_array());
        let rows = arrays.next().ok_or(INCOMPLETE)?;
        let headings = ["columns", "headers", "fields"]
            .into_iter()
            .filter(|key| present(&data[*key]))
            .count();
        if arrays.next().is_some()
            || headings > 1
            || (rows.is_empty() && !data["reports"].is_array())
            || present(&data["error"])
            || data.get("success").is_some_and(|s| s != true)
        {
            return Err(INCOMPLETE.into());
        }
    }
    let records = table(data, Some("reports")).map_err(|_| INCOMPLETE)?;
    if !records.headers.is_empty() && !records.headers.iter().any(|h| h == "id") {
        return Err(INCOMPLETE.into());
    }
    Ok(records.rows)
}

pub(super) fn load(reader: &mut Reader<'_>) -> Data {
    let (status, content) = reader.fetch(LIST)?;
    let reply = decode(status, content)?;
    let rows = catalog(reply.data)?;
    if reply.more || reply.total > rows.len() {
        return Err(INCOMPLETE.into());
    }

    let mut ids = HashSet::new();
    let mut reports = Vec::new();
    let (mut missing, mut masked) = (0, 0);
    for row in rows {
        // Le catalogue inclut aussi les numéros personnalisés. La validation
        // d'une demande d'exécution individuelle reste indépendante.
        let id = identifier(&row["id"])
            .filter(|id| ids.insert(*id))
            .ok_or(INCOMPLETE)?;
        reports.push(match title(&row) {
            Ok(name) => json!({"id":id.to_string(),"name":name}),
            Err(reason) => {
                if reason == "missing" {
                    missing += 1;
                } else {
                    masked += 1;
                }
                json!({"id":id.to_string(),"name":format!("Rapport {id}"),"titleStatus":reason})
            }
        });
    }
    if missing + masked > 0 {
        reader.warnings.push(format!(
            "Titres absents ({missing}) · Titres masqués ({masked}). Les numéros restent disponibles."
        ));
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
            json!(format!("<img src=4>{PRIVATE}")),
            json!(format!("https://example.invalid/{PRIVATE}")),
            json!(format!("{PRIVATE} = 4;")),
            json!(format!("mot de passe = 4 {PRIVATE}")),
            json!(format!("valeur=4{PRIVATE}")),
            json!(format!("Test < 4\n{PRIVATE}")),
            json!(format!("{}{}", "x".repeat(513), PRIVATE)),
        ] {
            let reason = if name.is_null() { "missing" } else { "masked" };
            let result = q
                .run(&json!({"op":"reports"}), |_| {
                    Ok(json!({
                        "http_status":200,"content":{"result":[{"id":81,"name":name}]}
                    }))
                })
                .unwrap();
            assert_eq!(
                result["reports"],
                json!([{"id":"81","name":"Rapport 81","titleStatus":reason}])
            );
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
    fn numeric_thresholds_and_explicit_titles_are_preserved() {
        let rows = json!([
            {"id":1,"name":" Espace libre < 10 Go ","title":"Autre titre"},
            {"id":2,"name":null,"title":"Retard >= 7 jours"},
            {"id":3,"name":"  ","label":"Mémoire <=8 Go"},
            {"id":4,"report_name":"Correctifs >0"},
            {"id":5,"report_title":"Erreurs = 0"},
            {"id":6,"name":format!("token={PRIVATE}"),"title":"Synthèse"}
        ]);
        let report = Queries::default()
            .run(&json!({"op":"reports"}), |_| {
                Ok(json!({"http_status":200,"content":rows}))
            })
            .unwrap();
        assert_eq!(
            report,
            json!({"warning":"","reports":[
                {"id":"1","name":"Espace libre < 10 Go"},
                {"id":"2","name":"Retard >= 7 jours"},
                {"id":"3","name":"Mémoire <=8 Go"},
                {"id":"4","name":"Correctifs >0"},
                {"id":"5","name":"Erreurs = 0"},
                {"id":"6","name":"Synthèse"}
            ]})
        );
    }

    #[test]
    fn tables_keep_titles_and_distinguish_missing_and_masked_without_definitions() {
        let headings = json!(["id", "name", "description", "snapshot_name", "query"]);
        let rows = json!([
            [2, "Appareils", PRIVATE, PRIVATE, PRIVATE],
            [3, "", PRIVATE, PRIVATE, PRIVATE],
            [4, null, PRIVATE, PRIVATE, PRIVATE],
            [
                5,
                format!("SELECT {PRIVATE} FROM t"),
                PRIVATE,
                PRIVATE,
                PRIVATE
            ]
        ]);
        let mut matrix = rows.clone();
        matrix.as_array_mut().unwrap().insert(0, headings.clone());
        for data in [
            matrix,
            json!({"columns":headings,"rows":rows}),
            json!({"fields":headings,"reports":rows}),
            json!({"headers":headings,"data":rows,"total":4}),
        ] {
            let report = Queries::default()
                .run(&json!({"op":"reports"}), |_| {
                    Ok(json!({"http_status":200,"content":{"result":data}}))
                })
                .unwrap();
            assert_eq!(
                report["reports"],
                json!([
                    {"id":"2","name":"Appareils"},
                    {"id":"3","name":"Rapport 3","titleStatus":"missing"},
                    {"id":"4","name":"Rapport 4","titleStatus":"missing"},
                    {"id":"5","name":"Rapport 5","titleStatus":"masked"}
                ])
            );
            let warning = report["warning"].as_str().unwrap();
            assert!(warning.contains("absents (2)") && warning.contains("masqués (1)"));
            assert!(!report.to_string().contains(PRIVATE));
        }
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
            json!({"result":{"hosts":[{"id":1,"name":PRIVATE}]}}),
            json!({"result":{"rows":[{"id":1}],"data":[{"id":2}]}}),
            json!({"result":{"reports":[{"id":1}],"success":false}}),
            json!({"result":{"reports":[{"id":1}],"error":PRIVATE}}),
            json!({"result":{"reports":[{"id":1}],"total_count":2}}),
            json!({"result":{"columns":["id","name"],"rows":[[1]]}}),
            json!({"result":{"columns":["id","name"],"headers":["id","query"],"rows":[[1,PRIVATE]]}}),
            json!({"result":[["id","name","name"],[1,PRIVATE,PRIVATE]]}),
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
