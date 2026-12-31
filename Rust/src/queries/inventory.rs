//! Inventaire conservé par WAPT. L'identité et le périmètre viennent de la
//! session active. Seules des propriétés connues sont exposées à la WebView.
use super::{
    addresses, decode, displayed, encoded,
    equipment::{date, plain},
    inventory_field as field, inventory_text, sensitive, table, tracking, Data, Reader, HOSTS,
    INVENTORY_COLUMNS, INVENTORY_DETAIL,
};
use serde_json::{json, Value};
use std::borrow::Cow;

pub(super) fn stamp(row: &Value) -> String {
    // updated_on à la racine concerne la fiche et peut avancer sans inventaire.
    [
        "last_inventory_on",
        "last_inventory_date",
        "last_inventory",
        "host_info/last_inventory_on",
        "host_info/updated_on",
    ]
    .iter()
    .map(|k| date(field(row, k)))
    .find(|s| !s.is_empty())
    .unwrap_or_default()
}

// Certains serveurs intermédiaires renvoient les sous-objets JSON sous forme
// de texte. On ne décode qu'un niveau, dans les propriétés structurées prévues.
fn structured(v: &Value) -> Cow<'_, Value> {
    if let Some(s) = v.as_str().map(str::trim) {
        if s.len() <= 512 * 1024 && s.starts_with(['[', '{']) {
            if let Ok(value) = serde_json::from_str::<Value>(s) {
                return Cow::Owned(value);
            }
        }
    }
    Cow::Borrowed(v)
}

pub(super) fn account_name(raw: &str, group: bool) -> bool {
    !raw.is_empty()
        && raw.len() <= 256
        && !matches!(raw, "__proto__" | "constructor" | "prototype")
        && !sensitive(raw)
        && raw.split('\\').count() <= if group { 1 } else { 2 }
        && raw.split('\\').all(|part| !part.trim().is_empty())
        && raw
            .chars()
            .all(|c| c.is_alphanumeric() || " ._@-$'’()&\\".contains(c))
}

#[derive(Default)]
struct Limits {
    members: usize,
    truncated: bool,
}

impl Limits {
    fn names(&mut self, v: &Value) -> Option<Value> {
        let v = structured(v);
        let entries = match v.as_ref() {
            Value::Array(values) => values.as_slice(),
            Value::String(_) => std::slice::from_ref(v.as_ref()),
            _ => return None,
        };
        let mut names = Vec::new();
        for entry in entries {
            if self.members >= 2048 {
                self.truncated = true;
                break;
            }
            let name = entry
                .as_str()
                .or_else(|| entry["name"].as_str())
                .unwrap_or("")
                .trim();
            if account_name(name, false) {
                self.members += 1;
                names.push(Value::String(name.into()))
            }
        }
        // Une réponse entièrement inexploitable ne prouve pas qu'un groupe est vide.
        (entries.is_empty() || !names.is_empty()).then_some(Value::Array(names))
    }

    fn groups(&mut self, v: &Value) -> Option<Value> {
        let v = structured(v);
        let entries = v.as_object()?;
        let mut groups = serde_json::Map::new();
        for (i, (group, list)) in entries.iter().enumerate() {
            if i >= 256 || self.members >= 2048 {
                self.truncated = true;
                break;
            }
            if !account_name(group, true) {
                continue;
            }
            // Un groupe est une liste de membres. Une propriété texte libre
            // ou un sous-objet inconnu à cette profondeur n'est pas un groupe.
            let members = list.get("members").unwrap_or(list);
            if !members.is_array() {
                continue;
            }
            if let Some(names) = self.names(members) {
                groups.insert(group.clone(), names);
            }
        }
        (entries.is_empty() || !groups.is_empty()).then_some(Value::Object(groups))
    }
}

fn bytes(v: &Value) -> Option<u64> {
    displayed(v)
        .parse::<u64>()
        .ok()
        .filter(|n| *n <= 9_007_199_254_740_991)
}

fn volumes(v: &Value) -> Option<Value> {
    let source = structured(v);
    let mut result = serde_json::Map::new();
    for (name, row) in source.as_object()? {
        let drive = name.strip_suffix(':').unwrap_or(name);
        if drive.len() != 1 || !drive.as_bytes()[0].is_ascii_alphabetic() {
            continue;
        }
        let Some(size) = bytes(&row["Size"]).filter(|n| *n > 0) else {
            continue;
        };
        let mut item = json!({"Size":size});
        if let Some(free) = bytes(&row["FreeSpace"]).filter(|n| *n <= size) {
            item["FreeSpace"] = json!(free)
        }
        if let Some(kind) = bytes(&row["DriveType"]).filter(|n| *n <= 6) {
            item["DriveType"] = json!(kind)
        }
        let fs = displayed(&row["FileSystem"]).to_ascii_uppercase();
        if matches!(
            fs.as_str(),
            "NTFS" | "REFS" | "FAT" | "FAT32" | "EXFAT" | "UDF" | "CDFS"
        ) {
            item["FileSystem"] = Value::String(fs);
        }
        result.insert(drive.to_ascii_uppercase(), item);
    }
    (!result.is_empty()).then_some(Value::Object(result))
}

// common.py, store_upgrade_status et list_upgrade, waptpackage.py,
// asrequirement. Une chaîne libre ou un nom isolé n'identifie pas un paquet.
pub(super) fn requirement(value: &Value, running: bool) -> Option<&str> {
    let raw = value.as_str().filter(|s| s.len() <= 360)?.trim();
    let entry = if running {
        let (entry, state) = raw.rsplit_once(':')?;
        if !matches!(state.trim(), "INIT" | "DOWNLOAD" | "RUNNING") {
            return None;
        }
        entry.trim()
    } else {
        raw
    };
    let (name, version) = entry.strip_suffix(')')?.split_once("(=")?;
    let name = name.trim_end();
    (tracking::valid_name(name) && tracking::version(version.trim())).then_some(name)
}

// Les compteurs complets déterminent l'activité. Les noms reconnus servent
// seulement à rapprocher un paquet du dernier relevé, jamais à autoriser
// une intervention ou à conclure qu'une tâche a réussi.
fn activity(row: &Value, tree: &mut Value) -> Option<Value> {
    for (key, name) in [
        ("wapt_status/wapt-version-full", "wapt_version_full"),
        ("wapt_status/wapt-get-version", "wapt_get_version"),
    ] {
        let version = plain(field(row, key));
        if super::version_ok(&version) {
            tree["wapt"][name] = json!(version)
        }
    }
    for (key, name) in [
        ("wapt_status/updated_on", "agent_updated_on"),
        ("last_update_status/updated_on", "status_updated_on"),
        ("last_update_status/date", "last_operation_on"),
    ] {
        let timestamp = date(field(row, key));
        if !timestamp.is_empty() {
            tree["wapt"][name] = json!(timestamp)
        }
    }
    let reachable = plain(&row["reachable"]).to_ascii_uppercase();
    if matches!(reachable.as_str(), "OK" | "DISCONNECTED") {
        tree["wapt"]["reachable"] = json!(reachable)
    }
    let protocol = plain(field(row, "wapt_status/waptservice_protocol")).to_ascii_lowercase();
    if matches!(protocol.as_str(), "http" | "https") {
        tree["wapt"]["waptservice_protocol"] = json!(protocol)
    }
    if let Ok(port) = displayed(field(row, "wapt_status/waptservice_port")).parse::<u16>() {
        if port > 0 {
            tree["wapt"]["waptservice_port"] = json!(port)
        }
    }
    let edition = plain(field(row, "host_capabilities/wapt_edition")).to_ascii_lowercase();
    if matches!(edition.as_str(), "enterprise" | "discovery") {
        tree["wapt"]["wapt_edition"] = json!(edition)
    }
    for key in ["audit_status", "last_update_status/audit_status"] {
        let audit = plain(field(row, key)).to_ascii_uppercase();
        if matches!(audit.as_str(), "OK" | "WARNING" | "ERROR" | "UNKNOWN") {
            tree["wapt"]["audit_status"] = json!(audit);
            break;
        }
    }
    let mut names = json!({"running":[],"install":[],"upgrade":[],"remove":[],"errors":[]});
    let mut truncated = false;
    let mut recognized = false;
    let mut count = |key: &str, section: &str| {
        let data = structured(field(row, &format!("last_update_status/{key}")));
        let rows = data.as_array()?;
        if let Some(list) = names.get_mut(section).and_then(Value::as_array_mut) {
            truncated |= rows.len() > 256;
            for entry in rows.iter().take(256) {
                let Some(name) = requirement(entry, section == "running") else {
                    truncated = true;
                    continue;
                };
                if list
                    .iter()
                    .any(|v| v.as_str().is_some_and(|s| s.eq_ignore_ascii_case(name)))
                {
                    continue;
                }
                if list.len() >= 64 {
                    truncated = true;
                    break;
                }
                list.push(Value::from(name));
                recognized = true;
            }
        }
        Some(rows.len())
    };
    for (key, name, section) in [
        ("errors", "errors_count", "errors"),
        // upgrades agrège plusieurs catégories déjà lues dans pending.
        ("upgrades", "upgrades_count", ""),
        ("running_tasks", "running_tasks_count", "running"),
        ("pending/upgrade", "pending_upgrade_count", "upgrade"),
        ("pending/remove", "pending_remove_count", "remove"),
    ] {
        if let Some(n) = count(key, section) {
            tree["wapt"][name] = json!(n)
        }
    }
    // model.py inclut les dépendances additionnelles dans les installations.
    let install = count("pending/install", "install");
    let additional = count("pending/additional", "install");
    if install.is_some() || additional.is_some() {
        tree["wapt"]["pending_install_complete"] = json!(install.is_some() && additional.is_some());
        tree["wapt"]["pending_install_count"] =
            json!(install.unwrap_or_default() + additional.unwrap_or_default())
    }
    names["truncated"] = json!(truncated);
    recognized.then_some(names)
}

fn project(row: &Value, uid: &str, limits: &mut Limits) -> Data {
    let inventory = stamp(row);
    let contact = date(&row["last_seen_on"]);
    let mut tree = json!({});
    // La synthèse copiable est préparée à partir des mêmes champs validés.
    // Les listes nominatives restent dans les branches consultables.
    let mut summary = json!({"last_inventory_on":inventory,"last_seen_on":contact});
    for (key, section, name) in [
        ("computer_name", "host_info", "computer_name"),
        ("computer_fqdn", "host_info", "computer_fqdn"),
        ("computer_ad_site", "host_info", "computer_ad_site"),
        ("computer_type", "host_info", "computer_type"),
        ("serialnr", "host_info", "serial_nr"),
        ("manufacturer", "host_info", "system_manufacturer"),
        ("productname", "host_info", "system_productname"),
        ("dnsdomain", "host_info", "dnsdomain"),
        ("os_name", "host_info", "os_name"),
        ("os_version", "host_info", "os_version"),
        ("os_architecture", "host_info", "os_architecture"),
        ("host_info/netbios_domain", "host_info", "netbios_domain"),
        ("host_info/domain_name", "host_info", "domain_name"),
        ("host_info/cpu_name", "host_info", "cpu_name"),
        (
            "host_info/windows_version_full",
            "host_info",
            "windows_version_full",
        ),
        (
            "host_info/windows_version_ubr",
            "host_info",
            "windows_version_ubr",
        ),
        ("host_info/os_release_name", "host_info", "os_release_name"),
        (
            "host_info/installation_date",
            "host_info",
            "installation_date",
        ),
        ("host_info/updated_on", "host_info", "updated_on"),
        ("host_metrics/updated_on", "host_metrics", "updated_on"),
        (
            "host_metrics/last_bootup_time",
            "host_metrics",
            "last_bootup_time",
        ),
        ("wapt_version", "wapt", "wapt_version"),
        ("host_status", "wapt", "host_status"),
    ] {
        let normalize = if name == "updated_on" { date } else { plain };
        let mut s = normalize(field(row, key));
        if s.is_empty() && !key.contains('/') {
            s = normalize(field(row, &format!("{section}/{name}")));
        }
        if !s.is_empty() {
            summary[key] = json!(s);
            tree[section][name] = Value::String(s);
        }
    }
    // Une date impossible ou d’usine reste absente. Elle seule donne l’âge estimé du poste.
    let made = super::extended::bios(&plain(field(row, "host_info/bios_date")));
    if !made.is_empty() {
        tree["host_info"]["bios_date"] = json!(made);
    }
    let packages = activity(row, &mut tree);
    if !contact.is_empty() {
        tree["wapt"]["last_seen_on"] = json!(contact)
    }
    if !inventory.is_empty() {
        tree["wapt"]["last_inventory_on"] = json!(inventory)
    }
    for (key, name) in [
        ("connected_ips", "connected_ips"),
        ("mac_addresses", "mac_addresses"),
        ("gateways", "gateways"),
        ("host_networking/dns_servers", "dns_servers"),
    ] {
        let list = addresses(field(row, key), key == "mac_addresses");
        if !list.is_empty() {
            summary[key] = json!(list);
            tree["host_networking"][name] = json!(list.split(", ").collect::<Vec<_>>());
        }
    }
    let mem = "host_metrics/physical_memory";
    if let Some(size) = bytes(field(row, mem)).filter(|n| *n > 0) {
        tree["host_metrics"]["physical_memory"] = json!(size);
        summary[mem] = json!(size);
    }
    let disks = "host_metrics/local_drives";
    if let Some(drives) = volumes(field(row, disks)) {
        summary[disks] = drives.clone();
        tree["host_metrics"]["local_drives"] = drives;
    }
    for key in ["profiles_users", "local_administrators"] {
        if let Some(list) = limits.names(field(row, &format!("host_info/{key}"))) {
            tree["host_info"][key] = list;
        }
    }
    if let Some(groups) = limits.groups(field(row, "host_info/local_groups")) {
        tree["host_info"]["local_groups"] = groups;
    }
    if tree.as_object().is_none_or(|obj| obj.is_empty()) {
        return Err("Aucun inventaire matériel disponible pour ce poste dans WAPT.".into());
    }
    let mut text = inventory_text(&summary);
    if !text.contains('\n') {
        text.push_str("\nRelevé partiel. Consultez les propriétés disponibles dans WAPT.");
    }
    let mut queue = crate::repair::queue(&tree["wapt"], time::OffsetDateTime::now_utc());
    if let Some(packages) = packages {
        queue["packages"] = packages;
    }
    Ok(
        json!({"uuid":uid,"text":text,"tree":tree,"inventory":inventory,"contact":contact,"queue":queue}),
    )
}

// Une colonne aplatie ne doit jamais cacher une activité différente dans
// le document imbriqué. L'inventaire reste utile sans autoriser une action.
fn consistent_identity(row: &Value) -> bool {
    ["computer_name", "computer_fqdn"].iter().all(|&key| {
        let direct = &row[key];
        let nested = &row["host_info"][key];
        let flat = &row[format!("host_info/{key}")];
        let dotted = &row[format!("host_info.{key}")];
        let mut names = [direct, nested, flat, dotted]
            .into_iter()
            .filter(|v| !v.is_null());
        let Some(first) = names.next() else {
            return true;
        };
        names.all(|name| name == first)
    })
}
fn consistent_queue(row: &Value) -> bool {
    [
        "updated_on",
        "running_tasks",
        "pending/install",
        "pending/additional",
        "pending/upgrade",
        "pending/remove",
    ]
    .iter()
    .all(|key| {
        let path = format!("last_update_status/{key}");
        let actual = field(row, &path);
        let nested = path.split('/').fold(row, |item, k| &item[k]);
        let dotted = &row[path.replace('/', ".")];
        [nested, dotted]
            .into_iter()
            .all(|item| item.is_null() || item == actual)
    })
}

pub(super) fn load(reader: &mut Reader<'_>, uid: &str) -> Data {
    let uri = format!(
        "{HOSTS}?uuid={}&limit=2&no_default_columns=1&columns={INVENTORY_COLUMNS}",
        encoded(uid)
    );
    let (status, content) = reader.fetch(&format!("{uri},{INVENTORY_DETAIL}"))?;
    let limited = matches!(status, 400 | 422);
    let response = if limited {
        // Repli sur la projection minimale de la version précédente, jamais
        // sur les colonnes par défaut, un autre UUID ou une lecture Windows.
        reader.warnings.push(
            "WAPT a refusé les propriétés étendues. Relevé limité à la fiche technique.".into(),
        );
        let (status, content) = reader.fetch(&uri)?;
        decode(status, content)?
    } else {
        decode(status, content)?
    };
    if response.more || response.total > 1 {
        return Err("Fiche WAPT incomplète ou ambiguë. Actualisez le parc.".into());
    }
    let result = table(response.data, None)?;
    let [row] = result.rows.as_slice() else {
        return Err("Poste absent ou ambigu dans WAPT. Actualisez le parc.".into());
    };
    if row["uuid"].as_str() != Some(uid) {
        return Err("UUID différent de la sélection. Actualisez le parc.".into());
    }
    let mut limits = Limits::default();
    let mut data = project(row, uid, &mut limits)?;
    let conflict = !consistent_identity(row);
    if conflict {
        data["inventoryConflict"] = json!(true);
    }
    if limited || conflict || !consistent_queue(row) {
        data["queue"] = json!({"state":"incomplete",
            "message":"Projection WAPT limitée ou contradictoire. Contrôlez la file sur le poste."});
    }
    if limits.truncated {
        reader.warnings.push("Liste partielle des profils ou des groupes locaux. Limite de 256 groupes et 2 048 membres atteinte.".into())
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contradictory_names_cannot_feed_hardware_observations() {
        let mut row = json!({"computer_name":"pc","host_info/computer_name":"pc","host_info":{"computer_name":"pc"}});
        assert!(consistent_identity(&row));
        row["host_info.computer_name"] = json!("other");
        assert!(!consistent_identity(&row));
        assert!(consistent_queue(&row));
    }
    #[test]
    fn package_names_are_witnesses_only_and_counters_include_all_entries() {
        let rows: Vec<_> = (0..100).map(|i| format!("test-{i}(=1.2-3)")).collect();
        let row = json!({"uuid":"abc","computer_name":"pc-test","last_update_status":{
            "running_tasks":["demo(=1.2-3) : RUNNING","opaque", "ignored(=1) : opaque"],
            "errors":["demo(=1.2-3)",{"install_output":"opaque"}],
            "pending":{"install":["tool (= 4.1-9)"],"additional":["TOOL(=4.1-9)","extra(=1)"],
                "remove":"[\"other(=2.1-1)\"]","upgrade":rows}
        }});
        let mut reader = Reader {
            warnings: vec![],
            declared: 0,
            get: &mut |_| Ok(json!({"http_status":200,"content":[row]})),
        };
        let result = load(&mut reader, "abc").unwrap();
        assert_eq!(result["queue"]["state"], "busy");
        let packages = &result["queue"]["packages"];
        assert_eq!(packages["running"], json!(["demo"]));
        assert_eq!(packages["errors"], json!(["demo"]));
        assert_eq!(packages["install"], json!(["tool", "extra"]));
        assert_eq!(packages["remove"], json!(["other"]));
        assert_eq!(packages["upgrade"].as_array().unwrap().len(), 64);
        assert_eq!(packages["truncated"], true);
        assert_eq!(result["tree"]["wapt"]["pending_upgrade_count"], 100);
        assert_eq!(result["tree"]["wapt"]["running_tasks_count"], 3);
        assert!(!result.to_string().contains("opaque"));
    }

    #[test]
    fn truncated_inventory_or_conflicting_activity_never_allows_restart() {
        let row = json!({"uuid":"abc","computer_name":"pc-test","last_update_status/running_tasks":[],
            "last_update_status":{"running_tasks":["activité masquée"]}});
        for envelope in [
            json!({"result":[row],"total":2}),
            json!({"result":{"rows":[row],"has_more":true}}),
        ] {
            for fallback in [false, true] {
                let mut initial = fallback;
                let mut reader = Reader {
                    warnings: vec![],
                    declared: 0,
                    get: &mut |_| {
                        if std::mem::take(&mut initial) {
                            return Ok(json!({"http_status":422}));
                        }
                        Ok(json!({"http_status":200,"content":envelope}))
                    },
                };
                assert!(load(&mut reader, "abc").is_err());
            }
        }
        let mut reader = Reader {
            warnings: vec![],
            declared: 0,
            get: &mut |_| Ok(json!({"http_status":200,"content":[row]})),
        };
        let result = load(&mut reader, "abc").unwrap();
        assert_eq!(result["queue"]["state"], "incomplete");
        assert!(!result.to_string().contains("activité masquée"));
    }
}
