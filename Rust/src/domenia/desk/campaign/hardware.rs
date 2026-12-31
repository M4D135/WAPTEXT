//! Historique des campagnes, sans sonde. L’empreinte reste dans le dossier
//! privé. Une identité incertaine coupe la comparaison chronologique.
use super::*;
use crate::queries::hardware::{label, stamp};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use ring::digest::{digest, SHA256};

const FIELDS: [(&str, &str); 5] = [
    ("model", "Modèle"),
    ("cpu", "Processeur"),
    ("memory", "Mémoire"),
    ("arch", "Architecture"),
    ("os", "Système"),
];

pub(in crate::domenia::desk) fn capture(index: &Index, item: &Value, link: &Link) -> Value {
    let [i] = link.indices.as_slice() else {
        return Value::Null;
    };
    let ad = field(item, "id").to_ascii_lowercase();
    if item["kind"] != "computer"
        || !crate::directory::group_lifecycle::guid(&ad)
        || link.ambiguous
        || link.mismatch
        || !index.eligible(*i)
    {
        return Value::Null;
    }
    let h = &index.hosts[*i];
    let uid = field(h, "uuid")
        .trim_matches(['{', '}'])
        .to_ascii_lowercase();
    if uid.is_empty() || uid.len() > 255 || uid.chars().any(char::is_control) {
        return Value::Null;
    }
    let mut snapshot = json!({});
    let detail = &h["diagnosticHardware"];
    for (key, _) in FIELDS {
        let text = crate::queries::hardware::projected(h, key);
        if !text.is_empty() && !text.eq_ignore_ascii_case(&ad) {
            snapshot[key] = json!(text);
        }
    }
    if snapshot.as_object().is_none_or(|o| o.is_empty()) {
        return Value::Null;
    }
    let key = json!([ad, uid]).to_string();
    snapshot["tie"] = json!(URL_SAFE_NO_PAD.encode(digest(&SHA256, key.as_bytes())));
    let observed = stamp(if detail.is_object() {
        &detail["stamp"]
    } else {
        &h["inventory"]
    });
    if !observed.is_empty() {
        snapshot["stamp"] = json!(observed);
    }
    snapshot
}

fn valid(record: &Value) -> Option<&Value> {
    let data = &record["hardware"];
    let key = field(data, "tie");
    (record["ok"] == true
        && record["partial"] != true
        && key.len() == 43
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        && FIELDS.iter().any(|(key, _)| !label(&data[*key]).is_empty()))
    .then_some(data)
}

pub(in crate::domenia::desk) fn panel(out: &mut String, id: &str, measurements: &[Value]) {
    if !crate::directory::group_lifecycle::guid(id) {
        return;
    }
    let mut events = measurements
        .iter()
        .filter(|v| {
            v["family"] == "collect"
                && field(v, "id").eq_ignore_ascii_case(id)
                && v["at"].as_i64().is_some_and(|t| t > 0)
        })
        .collect::<Vec<_>>();
    events.sort_by_key(|v| std::cmp::Reverse(v["at"].as_i64()));
    events.truncate(10);
    if !events.iter().any(|v| valid(v).is_some()) {
        return;
    }
    let _ = write!(
        out,
        r#"<details><summary>Historique matériel et système · {} collectes</summary><p>Du plus ancien au plus récent. La date de collecte peut différer de celle de l’inventaire WAPT. Une case vide ne prouve aucun retrait.</p><div class="ws-scroll"><table aria-label="Historique du poste"><thead><tr><th>Collecte</th>"#,
        events.len()
    );
    for (_, name) in FIELDS {
        let _ = write!(out, "<th>{name}</th>");
    }
    out.push_str("<th>Écarts observés</th></tr></thead><tbody>");
    let mut previous: Option<&Value> = None;
    for event in events.into_iter().rev() {
        let _ = write!(out, "<tr><td>{}", formats::at(&event["at"]));
        let Some(current) = valid(event) else {
            out.push_str(r#"</td><td colspan="6">Relevé indisponible ou identité incertaine. Comparaison interrompue.</td></tr>"#);
            previous = None;
            continue;
        };
        let observed = stamp(&current["stamp"]);
        if !observed.is_empty() {
            let _ = write!(out, "<br><small>Inventaire · {}</small>", formats::wapt(&observed));
        }
        out.push_str("</td>");
        let same = previous.filter(|p| p["tie"] == current["tie"]);
        let mut changes = Vec::new();
        let mut compared = 0;
        for (k, name) in FIELDS {
            let value = label(&current[k]);
            let old = same.map(|v| label(&v[k])).unwrap_or_default();
            if value.is_empty() {
                out.push_str("<td>–</td>");
                continue;
            }
            if !old.is_empty() {
                compared += 1;
                if value.to_lowercase() != old.to_lowercase() {
                    changes.push(name);
                    let _ = write!(
                        out,
                        "<td><small>{}</small> → <strong>{}</strong></td>",
                        e(&old),
                        e(&value)
                    );
                    continue;
                }
            }
            let _ = write!(out, "<td>{}</td>", e(&value));
        }
        let note = if previous.is_none() {
            "Point de départ".into()
        } else if same.is_none() {
            "Identité WAPT différente. Nouvelle série.".into()
        } else if compared == 0 {
            "Aucune valeur comparable".into()
        } else if changes.is_empty() {
            format!("Aucun écart sur {compared} champs comparables")
        } else {
            format!("{} · {compared} champs comparables", changes.join(", "))
        };
        let _ = write!(out, "<td>{note}</td></tr>");
        previous = Some(current);
    }
    out.push_str("</tbody></table></div><small>Les dix dernières collectes de cette fiche sont comparées à identité AD et WAPT identique. Pour compléter les valeurs, ouvrez la fiche Inventaire WAPT avant la collecte. Une évolution déclarée ne confirme pas un remplacement physique.</small></details>");
}

#[cfg(test)]
mod tests {
    use super::*;
    const GUID: &str = "11111111-2222-4333-8444-555555555555";
    fn item() -> Value {
        json!({"kind":"computer","id":GUID,"name":"pc-test","account":"pc-test$","dns":"pc-test.example.test","dn":"CN=pc-test,OU=Test,DC=example,DC=test"})
    }
    fn host(uuid: &str, cpu: &str) -> Value {
        json!({"name":"pc-test","fqdn":"pc-test.example.test","uuid":uuid,"model":"Tour","os":"Système",
            "serialnr":"CONFIDENTIEL","diagnosticHardware":{"cpu":cpu,"memory":"8,0 Gio","arch":"x64","unknown":"CONFIDENTIEL","stamp":"2024-06-10"}})
    }
    fn event(at: i64, uuid: &str, cpu: &str) -> Value {
        let hosts = [host(uuid, cpu)];
        let index = Index::new(&hosts);
        let hw = capture(&index, &item(), &index.link(&item()));
        assert!(
            hw.is_object()
                && !hw.to_string().contains("CONFIDENTIEL")
                && !hw.to_string().contains(uuid)
        );
        json!({"at":at,"family":"collect","ok":true,"id":GUID,"hardware":hw})
    }

    #[test]
    fn chronological_differences_require_both_identities_and_compare_only_present_fields() {
        let a = event(10, "private-id", "Premier");
        let mut b = event(20, "PRIVATE-ID", "Deuxième");
        b["hardware"]["memory"] = Value::Null;
        let c = event(30, "other-id", "Troisième");
        let mut d = event(40, "other-id", "MASQUE");
        d["id"] = json!("22222222-2222-2222-2222-222222222222");
        let mut output = String::new();
        panel(&mut output, GUID, &[c, b, a, d]);
        assert!(output.contains("Premier</small> → <strong>Deuxième"));
        assert!(output.contains("Processeur · 4 champs comparables"));
        assert!(output.contains("Nouvelle série") && !output.contains("MASQUE"));
        assert_eq!(output.matches(" → ").count(), 1);
        assert!(
            !output.contains(GUID)
                && !output.contains("private-id")
                && !output.contains("other-id")
        );
    }
    #[test]
    fn conflicting_or_unreadable_observations_cannot_produce_a_delta() {
        let h = host("private-id", "CPU");
        let hosts = [h.clone(), h.clone()];
        let index = Index::new(&hosts);
        assert!(capture(&index, &item(), &index.link(&item())).is_null());
        let hosts = [h];
        let index = Index::new(&hosts);
        let mut link = index.link(&item());
        link.mismatch = true;
        assert!(capture(&index, &item(), &link).is_null());
        let mut between = event(2, "private-id", "Invisible");
        between["partial"] = json!(true);
        let mut output = String::new();
        panel(
            &mut output,
            GUID,
            &[
                event(3, "private-id", "Suivant"),
                between,
                event(1, "private-id", "Initial"),
            ],
        );
        assert!(output.contains("Comparaison interrompue"));
        assert!(!output.contains(" → ") && !output.contains("Invisible"));
    }

    #[test]
    fn short_serial_rejected_on_detail_cannot_reappear_through_fleet_model() {
        let mut hosts = [
            json!({"name":"pc-test","fqdn":"pc-test.example.test","uuid":"X42","model":"ZX91","os":"Système"}),
        ];
        let mut data = json!({"uuid":"X42","tree":{"host_info":{"computer_name":"pc-test","serial_nr":"zx91","system_productname":"ZX91"}}});
        crate::queries::hardware::remember(&mut hosts, &data);
        for attempt in 0..4 {
            if attempt == 1 {
                data["tree"]["host_info"]["computer_name"] = json!("autre");
                crate::queries::hardware::remember(&mut hosts, &data);
            } else if attempt == 2 {
                data["tree"]["host_info"]["computer_name"] = json!("pc-test");
                data["tree"]["host_info"]["serial_nr"] = Value::Null;
                data["tree"]["host_info"]["system_productname"] = Value::Null;
                crate::queries::hardware::remember(&mut hosts, &data);
            } else if attempt == 3 {
                data["tree"]["host_info"]["system_productname"] = json!("ZX91");
                crate::queries::hardware::remember(&mut hosts, &data);
                assert!(hosts[0]["diagnosticHardware"]["model"].is_null());
            }
            let index = Index::new(&hosts);
            let link = index.link(&item());
            if attempt == 1 {
                assert!(inventory(&index, &link.indices, false).is_empty());
                assert!(capture(&index, &item(), &link).is_null());
                continue;
            }
            assert_eq!(inventory(&index, &link.indices, false), "Système · Système");
            let hw = capture(&index, &item(), &link);
            assert!(hw["model"].is_null());
            assert_eq!(hw["os"], "Système");
        }
    }

    #[test]
    fn short_uuid_is_not_a_model_even_without_a_detailed_inventory() {
        let hosts = [
            json!({"name":"pc-test","fqdn":"pc-test.example.test","uuid":"X42","model":"x42","os":"Système"}),
        ];
        let index = Index::new(&hosts);
        let link = index.link(&item());
        assert_eq!(inventory(&index, &link.indices, false), "Système · Système");
        assert!(capture(&index, &item(), &link)["model"].is_null());
    }

    #[test]
    fn campaign_keeps_projection_only_in_measurements_without_extra_queries() {
        let mut doc = json!({"campaign":{"rows":[item()],"results":[]}});
        let hosts = [host("private-id", "CPU")];
        let mut calls = 0;
        collect(
            &mut doc,
            &mut |q| {
                calls += 1;
                assert_eq!(q["op"], "identity");
                Ok(json!({"op":"list","rows":[item()]}))
            },
            "deskCollect",
            &Index::new(&hosts),
        )
        .unwrap();
        assert_eq!(calls, 1);
        assert_eq!(doc["measurements"][0]["hardware"]["cpu"], "CPU");
        assert!(doc["campaign"]["results"][0]["hardware"].is_null());
        let text = doc.to_string();
        assert!(!text.contains("private-id") && !text.contains("CONFIDENTIEL"));
    }
}
