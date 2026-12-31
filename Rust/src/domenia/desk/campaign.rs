//! Chronologie bornée des rapprochements. L'inventaire est celui déjà chargé
//! dans la console, sans lancer de connexion ou de sonde sur une machine.
use super::*;
pub(super) mod cadence;
pub(super) mod hardware;
pub(super) mod queue;
#[cfg(test)]
mod workflows;

pub(super) fn ttl(policy: &Value) -> i64 {
    limit(policy, "campaignMinutes", 60).clamp(5, 10080) as i64 * 60
}
pub(super) fn stale(result: &Value, at: i64, ttl: i64) -> bool {
    result["ok"] == true
        && result["at"]
            .as_i64()
            .is_none_or(|t| t > at || at.saturating_sub(t) >= ttl)
}
pub(super) fn retry(result: &Value) -> bool {
    result["ok"] != true || result["failedAt"].is_number()
}
pub(super) fn inventory(index: &Index, ids: &[usize], uncertain: bool) -> String {
    let [i] = ids else { return String::new() };
    if uncertain || !index.eligible(*i) {
        return String::new();
    }
    let h = &index.hosts[*i];
    [
        ("model", "Modèle"),
        ("os", "Système"),
        ("version", "Agent"),
        ("status", "État"),
        ("contact", "Contact"),
        ("inventory", "Inventaire"),
    ]
    .iter()
    .filter_map(|(k, label)| {
        let value = crate::queries::hardware::projected(h, k);
        (!value.is_empty())
            .then(|| format!("{label} · {}", value.chars().take(80).collect::<String>()))
    })
    .collect::<Vec<_>>()
    .join("\n")
}
pub(super) fn details(s: &mut String, item: &Value, result: &Value, history: &[Value]) {
    let summary = field(result, "inventory");
    let changes = field(result, "delta");
    let id = field(item, "id");
    let events = history
        .iter()
        .filter(|v| field(v, "id") == id && !id.is_empty())
        .take(10)
        .collect::<Vec<_>>();
    if summary.is_empty() && changes.is_empty() && events.is_empty() {
        return;
    }
    s.push_str("<details><summary>Détails et historique</summary>");
    if !changes.is_empty() {
        let _ = write!(s, "<pre>{}</pre>", e(changes));
    }
    if !summary.is_empty() {
        let _ = write!(s, "<pre>{}</pre>", e(summary));
    }
    if item["kind"] == "computer" {
        hardware::panel(s, id, history);
    }
    for v in events {
        let _ = write!(
            s,
            "<p>{} · {} · {} ms</p>",
            formats::at(&v["at"]),
            if v["ok"] != true {
                "À vérifier"
            } else if v["changed"] == true {
                "Écart AD"
            } else {
                "Fiche AD identique"
            },
            v["ms"].as_u64().unwrap_or_default()
        );
        if !field(v, "inventory").is_empty() {
            let _ = write!(s, "<pre>{}</pre>", e(field(v, "inventory")));
        }
    }
    s.push_str("</details>");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_expired_results_refreshed_and_last_good_kept_on_partial() {
        let a = json!({"name":"A","kind":"user","id":"a","dn":"CN=A,DC=test"});
        let b = json!({"name":"B","kind":"user","id":"b","dn":"CN=B,DC=test"});
        let mut d = json!({"policy":{"campaignMinutes":5},"campaign":{"rows":[a,b],"results":[{"at":now(),"ok":true},{"at":now()-301,"ok":true,"links":2}]}});
        let index = Index::new(&[]);
        collect(
            &mut d,
            &mut |q| {
                assert_eq!(q["id"], "b");
                Ok(json!({"op":"list","rows":[b],"partial":true}))
            },
            "deskRefreshStale",
            &index,
        )
        .unwrap();
        let r = &d["campaign"]["results"][1];
        assert!(retry(r));
        assert_eq!(r["links"], 2);
        collect(
            &mut d,
            &mut |q| {
                assert_eq!(q["id"], "b");
                Ok(json!({"op":"list","rows":[b]}))
            },
            "deskRetry",
            &index,
        )
        .unwrap();
        assert!(!retry(&d["campaign"]["results"][1]));
        assert!(collect(
            &mut d,
            &mut |_| panic!("Aucune lecture requise"),
            "deskRefreshStale",
            &index
        )
        .is_err());
        assert_eq!(list(&d, "measurements").len(), 2);
    }
    #[test]
    fn inventory_requires_unambiguous_identity_and_only_projected_values() {
        let hosts = [
            json!({"uuid":"a","name":"pc-test","fqdn":"pc-test.demo.invalid","os":"Démo","custom":"omit"}),
        ];
        let index = Index::new(&hosts);
        assert!(inventory(&index, &[0], true).is_empty());
        assert!(inventory(&index, &[0, 0], false).is_empty());
        assert_eq!(inventory(&index, &[0], false), "Système · Démo");
    }
}
