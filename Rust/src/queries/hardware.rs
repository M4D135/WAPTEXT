//! Projection locale de l’inventaire technique déjà demandé. La liste
//! générale recharge le parc et écarte les données de l’ancienne lecture.
use super::{equipment::plain, gib, sensitive};
use serde_json::{json, Value};

pub(crate) fn label(value: &Value) -> String {
    let value = plain(value);
    let lower = value.to_lowercase();
    if value.chars().count() > 128
        || sensitive(&value)
        || [
            "serial",
            "n°",
            "numéro",
            "uuid",
            "guid",
            "service tag",
            "licence",
            "license",
            "s/n",
            "clé produit",
        ]
        .iter()
        .any(|k| lower.contains(k))
        || value.contains(['=', ';', '|', '/'])
        || value.split_whitespace().any(|word| {
            let compact = word.replace('-', "");
            (compact.len() >= 24 && compact.bytes().all(|c| c.is_ascii_alphanumeric()))
                || word.bytes().filter(u8::is_ascii_digit).count() >= 16
        })
    {
        return String::new();
    }
    value
}

pub(crate) fn stamp(value: &Value) -> String {
    super::equipment::date(value)
}

fn contains_id(value: &str, id: &str) -> bool {
    let id = id.trim().trim_matches(['{', '}']);
    !id.is_empty()
        && (value.trim().eq_ignore_ascii_case(id)
            || (id.len() >= 4 && value.to_lowercase().contains(&id.to_lowercase())))
}

fn identifying(host: &Value, value: &str) -> bool {
    ["serialnr", "serial_nr", "uuid", "name", "fqdn"]
        .iter()
        .filter_map(|k| host[*k].as_str())
        .any(|id| contains_id(value, id))
}

// Règle commune au résumé de collecte et aux valeurs historisées. Le masque
// ne contient ni le numéro de série ni son empreinte. Il reste attaché à la
// ligne de parc tant que celle-ci pourrait restituer une valeur déjà écartée.
pub(crate) fn projected(host: &Value, key: &str) -> String {
    if host["diagnosticConflict"] == true || host["diagnosticMasked"][key] == true {
        return String::new();
    }
    let detail = &host["diagnosticHardware"][key];
    let value = if detail.is_string() {
        detail
    } else {
        &host[key]
    };
    let text = if matches!(key, "contact" | "inventory") {
        stamp(value)
    } else {
        label(value)
    };
    if identifying(host, &text) {
        String::new()
    } else {
        text
    }
}

fn name(v: &Value) -> String {
    v.as_str()
        .unwrap_or_default()
        .trim()
        .trim_end_matches('.')
        .to_lowercase()
}

pub(crate) fn remember(hosts: &mut [Value], data: &Value) {
    let Some(uid) = data["uuid"].as_str().filter(|s| !s.is_empty()) else {
        return;
    };
    let mut candidates = hosts.iter_mut().filter(|v| {
        v["uuid"]
            .as_str()
            .is_some_and(|s| s.trim_matches(['{', '}']).eq_ignore_ascii_case(uid))
    });
    let Some(host) = candidates.next() else {
        return;
    };
    if candidates.next().is_some() || host["uuidIssue"].is_string() || host["uuid"] != data["uuid"] {
        return;
    }
    if let Some(fields) = host.as_object_mut() {
        fields.remove("diagnosticHardware");
    }
    host["diagnosticConflict"] = json!(true);
    let tree = &data["tree"];
    let info = &tree["host_info"];
    let short = name(&info["computer_name"]);
    let fqdn = name(&info["computer_fqdn"]);
    let expected = name(&host["name"]);
    let expected = expected.split('.').next().unwrap_or_default();
    if data["inventoryConflict"] == true
        || expected.is_empty()
        || (short.is_empty() && fqdn.is_empty())
        || (!short.is_empty() && short != expected)
        || (!fqdn.is_empty()
            && (fqdn != name(&host["fqdn"]) || fqdn.split('.').next() != Some(expected)))
    {
        return;
    }
    if let Some(fields) = host.as_object_mut() {
        fields.remove("diagnosticConflict");
    }
    let serial = info["serial_nr"].as_str().unwrap_or_default();
    for key in [
        "model",
        "cpu",
        "os",
        "arch",
        "memory",
        "version",
        "status",
        "contact",
        "inventory",
    ] {
        if host[key].as_str().is_some_and(|s| contains_id(s, serial)) {
            host["diagnosticMasked"][key] = json!(true);
        }
    }
    let mut fields = json!({});
    for (key, source) in [
        ("cpu", "cpu_name"),
        ("arch", "os_architecture"),
        ("model", "system_productname"),
        ("os", "os_name"),
    ] {
        let text = label(&info[source]);
        if contains_id(&text, serial) {
            host["diagnosticMasked"][key] = json!(true);
        }
        if host["diagnosticMasked"][key] != true
            && !text.is_empty()
            && !identifying(host, &text)
            && !contains_id(&text, expected)
            && !contains_id(&text, &fqdn)
        {
            fields[key] = json!(text);
        }
    }
    if let Some(bytes) = tree["host_metrics"]["physical_memory"]
        .as_u64()
        .filter(|n| *n >= 1024 * 1024 && *n <= 9_007_199_254_740_991)
    {
        fields["memory"] = json!(gib(bytes));
    }
    if fields.as_object().is_some_and(|o| !o.is_empty()) {
        fields["stamp"] = json!(stamp(&data["inventory"]));
        host["diagnosticHardware"] = fields;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_inventory_projection_rejects_mismatch_and_keeps_only_hardware() {
        let mut hosts = [json!({"uuid":"one","name":"pc","fqdn":"pc.example.test"})];
        let mut data = json!({"uuid":"one","tree":{"host_info":{"computer_name":"PC","computer_fqdn":"PC.example.test","cpu_name":"CPU X","os_architecture":"x64","serial_nr":"PRIVATE","system_productname":"secret=PRIVATE"},"host_metrics":{"physical_memory":8589934592u64,"unknown":"PRIVATE"}}});
        data["queue"] = json!({"state":"incomplete"});
        remember(&mut hosts, &data);
        let hw = &hosts[0]["diagnosticHardware"];
        assert_eq!(hw["cpu"], "CPU X");
        assert_eq!(hw["arch"], "x64");
        assert_eq!(hw["memory"], "8,0 Gio");
        assert!(!hw.to_string().contains("PRIVATE"));
        data["tree"]["host_info"]["computer_name"] = json!("autre");
        remember(&mut hosts, &data);
        assert!(hosts[0].get("diagnosticHardware").is_none());
        data["tree"]["host_info"]["computer_name"] = json!("pc");
        data["inventoryConflict"] = json!(true);
        remember(&mut hosts, &data);
        assert!(hosts[0].get("diagnosticHardware").is_none());
        data["inventoryConflict"] = json!(false);
        let mut duplicate = [hosts[0].clone(), hosts[0].clone()];
        remember(&mut duplicate, &data);
        assert!(duplicate
            .iter()
            .all(|h| h.get("diagnosticHardware").is_none()));
    }
}
