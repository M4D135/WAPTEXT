//! Constat externe facultatif et éphémère. Le relevé fourni ne sert jamais à
//! choisir une cible. Seul Windows désigne les contrôleurs de la relecture.
use super::*;
use serde::Deserialize;

const INVALID_REPORT:&str="Vérifiez la date et le tableau JSON du constat. Conservez uniquement les colonnes indiquées, sans doublons.";
#[derive(Deserialize)]
#[serde(untagged)]
enum Record {
    Partner(Partner),
    Service(Service),
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Partner {
    server: String,
    partner: String,
    partition: String,
    last_replication_result: u32,
    consecutive_replication_failures: u32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Service {
    machine_name: String,
    name: String,
    status: String,
}
#[derive(Default)]
struct Evidence {
    pairs: BTreeSet<(String, String)>,
    failures: usize,
    services: BTreeMap<&'static str, bool>,
}

fn parse(input: &Value) -> Result<BTreeMap<String, Evidence>, String> {
    let body = input["evidence"].as_str().ok_or(INVALID_REPORT)?;
    if input.as_object().map(|m| m.len()) != Some(3)
        || input["op"] != "adHealthCompare"
        || !date_ok(field(input, "date"))
        || body.len() > 65_536
    {
        return Err(INVALID_REPORT.into());
    }
    let records = serde_json::from_str::<Vec<Record>>(body).map_err(|_| INVALID_REPORT)?;
    if records.is_empty() || records.len() > 256 {
        return Err(INVALID_REPORT.into());
    }
    let mut map = BTreeMap::<String, Evidence>::new();
    for record in records {
        let source = match &record {
            Record::Partner(p) => &p.server,
            Record::Service(s) => &s.machine_name,
        };
        if source.is_empty()
            || source.len() > 255
            || !source
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_'))
        {
            return Err(INVALID_REPORT.into());
        }
        let row = map.entry(source.to_ascii_lowercase()).or_default();
        match record {
            Record::Partner(p) => {
                if [&p.partner, &p.partition].iter().any(|v| {
                    v.trim().is_empty()
                        || v.trim() != *v
                        || v.len() > 2048
                        || v.chars().any(char::is_control)
                }) || !row
                    .pairs
                    .insert((p.partner.to_lowercase(), p.partition.to_lowercase()))
                {
                    return Err(INVALID_REPORT.into());
                }
                if p.last_replication_result != 0 || p.consecutive_replication_failures > 0 {
                    row.failures += 1;
                }
            }
            Record::Service(s) => {
                let service = ["NTDS", "Netlogon", "KDC", "DFSR", "DNS", "W32Time"]
                    .into_iter()
                    .find(|name| name.eq_ignore_ascii_case(&s.name))
                    .ok_or(INVALID_REPORT)?;
                let running = match s.status.as_str() {
                    "Running" => true,
                    "Stopped" | "Paused" | "StartPending" | "StopPending" | "ContinuePending"
                    | "PausePending" => false,
                    _ => return Err(INVALID_REPORT.into()),
                };
                if row.services.insert(service, running).is_some() {
                    return Err(INVALID_REPORT.into());
                }
            }
        }
        if map.len() > 16 {
            return Err(INVALID_REPORT.into());
        }
    }
    Ok(map)
}

pub(in crate::domenia) fn compare(input: &Value, query: &mut Read) -> Data {
    let mut records = parse(input)?;
    let mut snapshot = read(&json!({"op":"adHealth"}), query)?;
    for item in snapshot["rows"].as_array_mut().ok_or(INVALID)? {
        if let Some(record) = records.remove(&field(item, "source").to_ascii_lowercase()) {
            item["evidence"] = json!({"links":record.pairs.len(),"failures":record.failures,"services":record.services});
        }
    }
    if !records.is_empty() {
        return Err("Un contrôleur du constat ne figure pas dans le relevé Windows. Vérifiez le périmètre et les noms DNS complets. Aucun résultat fusionné.".into());
    }
    snapshot["reportDate"] = input["date"].clone();
    Ok(snapshot)
}

pub(super) fn panel(out: &mut String, health: &Value, rows: &[Value]) {
    if let Some(date) = health["reportDate"].as_str() {
        let _ = write!(
            out,
            r#"<h3>Constat fourni du {} · hors lecture directe</h3><div class="ws-scroll"><table><thead><tr><th>Contrôleur</th><th>Réplication par partenaire et partition</th><th>Services constatés</th></tr></thead><tbody>"#,
            crate::formats::text(date)
        );
        for row in rows {
            let report = &row["evidence"];
            let _ = write!(out, "<tr><th>{}</th><td>", e(field(row, "source")));
            if report["links"].as_u64().unwrap_or(0) > 0 {
                let _ = write!(
                    out,
                    "{} en échec sur {} liens fournis",
                    report["failures"], report["links"]
                );
                if report["failures"] != 0 {
                    out.push_str(r#"<strong class="ws-alert"> · À vérifier</strong>"#);
                }
            } else {
                out.push_str("Non renseignée");
            }
            out.push_str("</td><td>");
            if let Some(list) = report["services"].as_object().filter(|m| !m.is_empty()) {
                for (name, on) in list {
                    let state = if on == true {
                        "en marche"
                    } else {
                        "à vérifier"
                    };
                    let _ = write!(out, "<div>{} · {state}</div>", e(name));
                }
            } else {
                out.push_str("Non renseignés");
            }
            out.push_str("</td></tr>");
        }
        out.push_str("</tbody></table></div><p>Un service absent du constat reste inconnu. Vérifiez le rôle attendu avant de conclure à une panne. Ce constat ne change pas l’état déclaré par les contrôleurs.</p>");
    }
    out.push_str(r#"<details><summary>Comparer un constat de réplication ou de services</summary><form class="stack" autocomplete="off"><p>Collez un tableau JSON local avec les noms DNS complets. Le constat reste dans cette vue. La relecture interroge uniquement les contrôleurs identifiés par Windows.</p><small>Réplication · Server, Partner, Partition, LastReplicationResult, ConsecutiveReplicationFailures. Services · MachineName, Name et Status en texte. NTDS, Netlogon, KDC, DFSR, DNS et W32Time acceptés.</small><label>Date du constat<input type="date" name="date" required></label><label>Constat JSON · 256 lignes au maximum<textarea name="evidence" required rows="4" maxlength="65536" spellcheck="false"></textarea></label><button type="submit" class="outline" data-op="adHealthCompare">Relire les contrôleurs et comparer</button></form></details>"#);
}
#[cfg(test)]
mod tests {
    use super::*;
    fn report() -> Value {
        let data = json!([{"Server":"DC.EXAMPLE.TEST","Partner":"partenaire privé","Partition":"domaine","LastReplicationResult":0,"ConsecutiveReplicationFailures":1},{"MachineName":"dc.example.test","Name":"KDC","Status":"Stopped"}]);
        json!({"op":"adHealthCompare","date":"2020-03-01","evidence":data.to_string()})
    }
    #[test]
    fn only_locator_sources_are_compared_and_external_evidence_is_ephemeral() {
        let mut state = State::default();
        let reply=state.run(&report(),&[],&[],&mut |req|{
            assert_eq!(req,&json!({"action":"DirectoryHealth"}));
            Ok(json!({"pdcKnown":false,"rows":[{"source":"dc.example.test","available":false,"ms":3}]}))
        }).unwrap();
        let html = field(&reply, "html");
        assert!(
            html.contains("1 en échec sur 1")
                && html.contains("KDC · à vérifier")
                && html.contains("Lecture indisponible")
        );
        assert!(!reply.to_string().contains("privé") && reply.get("health").is_none());
        let next = state
            .run(&json!({"op":"open"}), &[], &[], &mut |_| panic!())
            .unwrap();
        assert!(!field(&next, "html").contains("KDC · à vérifier"));
        assert!(compare(&report(),&mut |_|Ok(json!({"pdcKnown":false,"rows":[{"source":"other.example.test","available":true,"ms":1}]}))).is_err());
    }
    #[test]
    fn invalid_or_duplicate_evidence_never_starts_a_read() {
        let valid = report();
        let mut rows: Value = serde_json::from_str(field(&valid, "evidence")).unwrap();
        for value in [
            json!([rows[1], rows[1]]),
            json!([rows[0], rows[0]]),
            json!([]),
            json!([{"Server":"x"}]),
        ] {
            let mut input = valid.clone();
            input["evidence"] = json!(value.to_string());
            assert!(compare(&input, &mut |_| panic!()).is_err());
        }
        rows[1]["other"] = json!("extra");
        let mut input = valid;
        input["evidence"] = json!(rows.to_string());
        assert!(compare(&input, &mut |_| panic!()).is_err());
    }
}
