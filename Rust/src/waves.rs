//! Découpage d'un instantané WAPT en groupes de revue, sans exécution.
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};

fn field<'a>(host: &'a Value, key: &str) -> &'a str {
    host[key].as_str().unwrap_or_default().trim()
}

fn online(host: &Value) -> bool {
    crate::insights::reach(&host["reachable"]) == "Joignable"
}

fn site(host: &Value) -> String {
    field(host, "businessSite").to_uppercase()
}

// Le nom court peut être saisi comme FQDN dans l'une ou l'autre des colonnes.
// Une fiche incohérente doit, elle aussi, signaler ses homonymes dans le parc.
fn collisions(hosts: &[Value]) -> HashSet<usize> {
    let mut duplicates = HashSet::new();
    let mut seen = HashMap::new();
    for (index, h) in hosts.iter().enumerate() {
        for key in ["name", "fqdn", "uuid"] {
            let uid = key == "uuid";
            let raw = field(h, key);
            let name = if uid {
                raw
            } else {
                raw.split('.').next().unwrap_or("")
            };
            if name.is_empty() {
                continue;
            }
            if let Some(first) = seen.insert((uid, name.to_ascii_lowercase()), index) {
                if first != index {
                    duplicates.insert(first);
                    duplicates.insert(index);
                }
            }
        }
    }
    duplicates
}

fn by_site(indices: Vec<usize>, hosts: &[Value], mode: &str) -> Vec<Vec<usize>> {
    if mode == "order" {
        return vec![indices];
    }
    let mut keys = HashMap::new();
    let mut groups: Vec<Vec<usize>> = vec![];
    for index in indices {
        let n = *keys.entry(site(&hosts[index])).or_insert_with(|| {
            groups.push(vec![]);
            groups.len() - 1
        });
        groups[n].push(index);
    }
    if mode == "group" {
        return groups;
    }
    // Une file des seuls sites non épuisés, y compris si un site est très majoritaire.
    let mut queue: VecDeque<_> = groups.into_iter().map(Vec::into_iter).collect();
    let mut mixed = vec![];
    while let Some(mut rows) = queue.pop_front() {
        if let Some(index) = rows.next() {
            mixed.push(index);
        }
        if rows.len() > 0 {
            queue.push_back(rows);
        }
    }
    vec![mixed]
}

pub fn prepare(input: &Value, hosts: &[Value], revision: u64) -> Result<Value, String> {
    if revision == 0 || input["revision"].as_u64() != Some(revision) {
        return Err(
            "L’inventaire a changé. Actualisez la sélection puis préparez les vagues.".into(),
        );
    }
    let raw = input["indices"]
        .as_array()
        .filter(|v| !v.is_empty() && v.len() <= hosts.len())
        .ok_or("Sélection vide ou périmée.")?;
    let pilot = input["pilot"]
        .as_u64()
        .filter(|&n| n <= 50)
        .ok_or("Choisissez entre 0 et 50 postes pilotes.")? as usize;
    let size = input["size"]
        .as_u64()
        .filter(|&n| (1..=1000).contains(&n))
        .ok_or("Prévoyez de 1 à 1 000 postes par vague.")? as usize;
    let mode = input["mode"]
        .as_str()
        .filter(|s| matches!(*s, "sites" | "group" | "order"))
        .ok_or("Répartition des vagues inconnue.")?;
    let only_online = input["online"]
        .as_bool()
        .ok_or("Précisez le filtre de disponibilité.")?;
    let mut seen = HashSet::new();
    let mut ready = vec![];
    let mut excluded = vec![];
    let mut offline = vec![];
    let duplicates = collisions(hosts);
    for value in raw {
        let index = value
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .filter(|&i| i < hosts.len())
            .ok_or("Sélection hors de l’inventaire.")?;
        if !seen.insert(index) {
            return Err("Poste sélectionné plusieurs fois.".into());
        }
        let h = &hosts[index];
        // Réutiliser la validation pure de l'identité faite par le planificateur WAPT.
        // Un seul élément par appel évite une réindexation du parc pour chaque cible.
        if duplicates.contains(&index)
            || field(h, "name").is_empty()
            || crate::deploy::plan(
                &json!({"op":"audit","uuids":[h["uuid"]]}),
                std::slice::from_ref(h),
            )
            .is_err()
        {
            excluded.push(index);
        } else if only_online && !online(h) {
            offline.push(index);
        } else {
            ready.push(index);
        }
    }
    let mut waves = vec![];
    let mut number = 0;
    for group in by_site(ready, hosts, mode) {
        let mut rest = group.as_slice();
        while !rest.is_empty() {
            let first = pilot > 0 && waves.is_empty();
            let limit = if first { pilot } else { size };
            let (batch, tail) = rest.split_at(limit.min(rest.len()));
            rest = tail;
            let mut title = if first {
                String::from("Pilote")
            } else {
                number += 1;
                format!("Vague {number}")
            };
            let sites: HashSet<_> = batch.iter().map(|&i| site(&hosts[i])).collect();
            if mode == "group" {
                let key = site(&hosts[batch[0]]);
                if key.is_empty() {
                    title.push_str(" · Site inconnu");
                } else if key.len() <= 16 && key.chars().all(|c| c.is_alphanumeric() || c == '-') {
                    title.push_str(&format!(" · {key}"));
                }
            }
            let count = batch.iter().filter(|&&i| online(&hosts[i])).count();
            waves.push(json!({"title":title,"indices":batch,"sites":sites.len(),"online":count}));
        }
    }
    Ok(
        json!({"revision":revision,"excluded":excluded,"offline":offline,"waves":waves,"total":raw.len()}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hosts(n: usize) -> Vec<Value> {
        (0..n).map(|i|json!({"uuid":format!("A0000000-0000-4000-8000-{i:012}"),"name":format!("PC-{i}"),"fqdn":format!("pc-{i}.example.invalid"),"businessSite":if i%2==0 {"A"} else {"B"},"reachable":i%3!=0})).collect()
    }
    fn request(n: usize) -> Value {
        json!({"revision":5,"indices":(0..n).collect::<Vec<_>>(),"mode":"sites","online":false,"pilot":5,"size":400})
    }
    #[test]
    fn parc_entier() {
        let result = prepare(&request(2844), &hosts(2844), 5).unwrap();
        let waves = result["waves"].as_array().unwrap();
        assert_eq!(waves.len(), 9);
        assert_eq!(waves[0]["indices"], json!([0, 1, 2, 3, 4]));
        assert_eq!(waves[0]["online"], 3);
        let all: Vec<_> = waves
            .iter()
            .flat_map(|w| w["indices"].as_array().unwrap().iter().cloned())
            .collect();
        assert_eq!(json!(all), request(2844)["indices"]);
    }
    #[test]
    fn ambiguite_hors_selection() {
        let mut h = hosts(8);
        h[7]["uuid"] = json!(field(&h[1], "uuid").to_lowercase());
        h[6]["fqdn"] = json!("PC-2.example.invalid.");
        h[5]["name"] = Value::Null;
        h[4]["reachable"] = Value::Null;
        let mut req = request(6);
        req["online"] = json!(true);
        let out = prepare(&req, &h, 5).unwrap();
        assert_eq!(out["excluded"], json!([1, 2, 5]));
        assert_eq!(out["offline"], json!([0, 3, 4]));
        assert_eq!(out["waves"], json!([]));
    }
    #[test]
    fn mode_et_controles() {
        let h = hosts(6);
        let mut req = request(6);
        req["indices"] = json!([1, 3, 5, 0, 4, 2]);
        req["pilot"] = json!(2);
        let plan = |v: &Value| prepare(v, &h, 5).unwrap()["waves"].clone();
        assert_eq!(plan(&req)[0]["indices"], json!([1, 0]));
        req["mode"] = json!("group");
        assert_eq!(plan(&req)[1]["indices"], json!([5]));
        assert_eq!(plan(&req)[2]["indices"], json!([0, 4, 2]));
        req["mode"] = json!("order");
        assert_eq!(plan(&req)[1]["indices"], json!([5, 0, 4, 2]));
        assert!(prepare(&req, &h, 4).is_err());
        for (k, v) in [
            ("indices", json!([1, 1])),
            ("indices", json!([6])),
            ("size", json!(0)),
            ("pilot", json!(51)),
            ("mode", json!("?")),
            ("online", json!(1)),
        ] {
            let mut bad = req.clone();
            bad[k] = v;
            assert!(prepare(&bad, &h, 5).is_err());
        }
        req["revision"] = json!(0);
        assert!(prepare(&req, &h, 0).is_err());
    }
}
