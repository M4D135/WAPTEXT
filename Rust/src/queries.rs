//! Lecture des inventaires WAPT. Seuls les chemins ci-dessous peuvent atteindre
//! le transport authentifié. Les réponses et erreurs brutes restent côté Rust.
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

mod causes;
mod equipment;
#[allow(dead_code)] // Branché avec le lot « Connaître le parc ».
mod echecs;
pub(crate) mod extended;
pub(crate) mod hardware;
pub(crate) mod identity;
mod inventory;
pub(crate) mod parc;
pub(crate) mod repo;
mod reports;
mod software;
mod state;
mod tasks;
mod tracking;
mod users;
mod wake;
#[allow(unused_imports)] // Sert aux demandes transmises par le serveur.
pub(crate) use users::moment;

pub const EXPIRED: &str = "Session WAPT expirée. Reconnectez-vous.";
const NETWORK: &str =
    "Connexion au serveur WAPT impossible. Vérifiez le réseau, le VPN et le certificat.";
const DENIED: &str =
    "WAPT a refusé la requête. Vérifiez la version du serveur et les droits de lecture.";
const INVALID: &str = "La réponse WAPT ne contient pas de JSON lisible.";
const COLUMNS: &str = concat!(
    "uuid,computer_name,computer_fqdn,wapt_version,last_seen_on,last_inventory_on,host_info/updated_on,",
    "host_status,reachable,os_name,connected_ips,connected_users,last_logged_on_user,",
    "computer_ad_site,productname,computer_ad_ou,audit_status,mac_addresses,main_ip"
);
const HOSTS: &str = "/api/v1/hosts";
// WAPT 2.6.1, server.py build_fields_list et /api/v1/hosts. Une projection
// serveur évite de récupérer host_info en entier (environnement, licences,
// paramètres privés…). Les données sont celles de WAPT, sans accès à la machine.
const INVENTORY_COLUMNS:&str=concat!(
    "uuid,computer_name,computer_fqdn,last_seen_on,wapt_version,host_status,",
    "manufacturer,productname,serialnr,computer_type,os_name,os_version,os_architecture,",
    "host_info/cpu_name,host_info/windows_version_full,host_info/os_release_name,host_info/installation_date,",
    "host_metrics/physical_memory,host_metrics/local_drives,host_metrics/last_bootup_time,",
    "computer_ad_site,connected_ips,mac_addresses,gateways,dnsdomain,host_networking/dns_servers"
);
const INVENTORY_DETAIL: &str = concat!(
    "host_info/updated_on,host_info/domain_name,host_info/netbios_domain,host_info/windows_version_ubr,",
    "host_info/serial_nr,host_info/system_manufacturer,host_info/system_productname,host_info/os_name,",
    "host_info/profiles_users,host_info/local_administrators,host_info/local_groups,host_info/bios_date,",
    "host_metrics/updated_on,last_inventory_on,reachable,audit_status,",
    "wapt_status/wapt-version-full,wapt_status/wapt-get-version,host_capabilities/wapt_edition,",
    "wapt_status/waptservice_port,wapt_status/waptservice_protocol,wapt_status/updated_on,",
    "last_update_status/date,last_update_status/updated_on,last_update_status/audit_status,",
    "last_update_status/errors,last_update_status/upgrades,last_update_status/running_tasks,",
    "last_update_status/pending/install,last_update_status/pending/additional,",
    "last_update_status/pending/upgrade,last_update_status/pending/remove"
);
const CATALOG: &str = "/api/v3/packages";
const PACKAGE: &str = "/api/v3/hosts_for_package";
/// Seule lecture permise du journal des connexions. Les autres colonnes peuvent porter un secret.
pub(crate) const LOGONS: &str = "/api/v3/get_auth_logs?columns=created_on,user,authenticated&authenticated=0&limit=200";
const LOGONS_MAX: usize = 200;
type Data = Result<Value, String>;

/// Une instance par session. Un UUID répété est conservé comme ambigu.
/// Une lecture en tâche de fond travaille sur sa propre copie.
#[derive(Clone, Default)]
pub struct Queries {
    by_id: HashMap<String, Option<String>>,
    expired: bool,
}

struct Reader<'a> {
    get: &'a mut dyn FnMut(&str) -> Data,
    warnings: Vec<String>,
    /// Effectif annoncé par le serveur avec sa dernière liste. Zéro s’il ne le donne pas.
    declared: usize,
}

fn text(v: &Value) -> String {
    match v {
        Value::Array(values) => values
            .iter()
            .filter(|x| !x.is_null())
            .map(text)
            .collect::<Vec<_>>()
            .join(", "),
        Value::Object(_) | Value::Null => String::new(),
        Value::Bool(v) => {
            if *v {
                "True".into()
            } else {
                "False".into()
            }
        }
        Value::String(s) => s.trim().replace('\0', ""),
        Value::Number(n) => n.to_string(),
    }
}

fn pick(row: &Value, keys: &[&str]) -> String {
    for key in keys {
        let mut v = &row[*key];
        if v.is_null() {
            if let Some((group, field)) = key.split_once('.') {
                v = &row[group][field];
            }
        }
        let s = text(v);
        if !s.is_empty() {
            return s;
        }
    }
    String::new()
}

fn present(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

fn encoded(s: &str) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"_.-~,".contains(&b) {
            out.push(b as char)
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

fn short(name: &str) -> &str {
    name.split('.').next().unwrap_or("")
}

fn host_row(h: &Value) -> Value {
    let dns = identity::host_text(
        h,
        &[
            "computer_fqdn",
            "host_computer_fqdn",
            "fqdn",
            "host_info.computer_fqdn",
            "host_info/computer_fqdn",
        ],
    );
    let dns = dns.trim_end_matches('.');
    let name = identity::host_text(
        h,
        &[
            "computer_name",
            "host_computer_name",
            "hostname",
            "host_info.computer_name",
            "host_info/computer_name",
        ],
    );
    let inventory = inventory::stamp(h);
    let observations = users::project(h, &inventory);
    json!({
        "name": if name.is_empty(){short(dns)}else{&name},
        "fqdn": dns,
        "uuid":"",
        "version":pick(h,&["wapt_version","wapt_status.wapt_version","agent_version"]),
        "contact":pick(h,&["last_seen_on","last_seen","last_contact"]),
        "inventory":inventory,
        "status":pick(h,&["host_status","last_update_status.status","status"]),
        "reachable":pick(h,&["reachable"]),
        "os":pick(h,&["os_name","host_info.os_name"]),
        "mac_addresses":pick(h,&["mac_addresses","host_info.mac_addresses"]),
        // WAPT 2.6.1 utilise listening_address pour un identifiant WebSocket, pas une IP.
        "ip":pick(h,&["connected_ips","ip","main_ip"]),
        "user":pick(h,&["connected_users","last_logged_on_user"]),
        "relationUsers":observations,
        "site":pick(h,&["computer_ad_site","ad_site"]),
        "model":pick(h,&["productname","model"]),
        "ou":pick(h,&["computer_ad_ou"]),
        "audit":pick(h,&["audit_status"]),
    })
}

fn package_row(r: &Value) -> Value {
    json!({
        "name":pick(r,&["package","package_name","name"]),
        "version":pick(r,&["version","package_version","installed_version"]),
        "status":pick(r,&["install_status","package_status","status"]),
        "audit":pick(r,&["last_audit_status","audit_status"]),
        "date":pick(r,&["install_date","install_date_on"])
    })
}

fn inventory_field<'a>(row: &'a Value, key: &str) -> &'a Value {
    if let Some(val) = row.get(key).filter(|v| !v.is_null()) {
        return val;
    }
    if key.contains('/') {
        return row
            .get(key.replace('/', "."))
            .unwrap_or_else(|| key.split('/').fold(row, |parent, name| &parent[name]));
    }
    &Value::Null
}
fn displayed(v: &Value) -> String {
    match v {
        Value::String(s)
            if s.len() <= 512
                && !s.chars().any(|c| {
                    c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                }) =>
        {
            s.trim().into()
        }
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}
fn addresses(v: &Value, mac: bool) -> String {
    let rows = v
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_else(|| std::slice::from_ref(v));
    rows.iter()
        .filter_map(Value::as_str)
        .flat_map(|s| s.split(','))
        .map(str::trim)
        .filter(|s| {
            if mac {
                s.len() <= 23
                    && s.bytes()
                        .all(|n| n.is_ascii_hexdigit() || n == b':' || n == b'-')
                    && matches!(s.bytes().filter(u8::is_ascii_hexdigit).count(), 12 | 16)
            } else {
                s.parse::<std::net::IpAddr>().is_ok()
            }
        })
        .take(48)
        .collect::<Vec<_>>()
        .join(", ")
}
fn gib(bytes: u64) -> String {
    format!("{:.1} Gio", bytes as f64 / 1_073_741_824.).replace('.', ",")
}
fn drives(v: &Value) -> Vec<String> {
    let mut list = Vec::new();
    if let Some(items) = v.as_object() {
        for (drive, row) in items {
            let letter = drive.trim_end_matches(':');
            if letter.len() != 1 || !letter.as_bytes()[0].is_ascii_alphabetic() {
                continue;
            }
            let Some(size) = displayed(&row["Size"])
                .parse::<u64>()
                .ok()
                .filter(|n| *n > 0)
            else {
                continue;
            };
            let mut item = format!("{}:  {}", letter.to_ascii_uppercase(), gib(size));
            if let Ok(free) = displayed(&row["FreeSpace"]).parse::<u64>() {
                if free <= size {
                    item.push_str(&format!(
                        "  ·  {} disponibles ({:.0} %)",
                        gib(free),
                        100. * free as f64 / size as f64
                    ));
                }
            }
            let fs = displayed(&row["FileSystem"]);
            if matches!(
                fs.to_ascii_uppercase().as_str(),
                "NTFS" | "REFS" | "FAT" | "FAT32" | "EXFAT" | "UDF" | "CDFS"
            ) {
                item.push_str(&format!("  ·  {fs}"));
            }
            if displayed(&row["DriveType"]) == "4" {
                item.push_str("  ·  Réseau");
            }
            list.push(item)
        }
    }
    list.sort();
    list
}
fn inventory_text(row: &Value) -> String {
    fn block(out: &mut Vec<String>, heading: &str, items: Vec<String>) {
        if !items.is_empty() {
            out.push(String::new());
            out.push(heading.into());
            out.extend(items);
        }
    }
    let mut lines = vec![format!(
        "Dernier inventaire WAPT  ·  {}",
        displayed(&row["computer_name"])
    )];
    let section = |fields: &[(&str, &str)]| {
        fields
            .iter()
            .filter_map(|(label, key)| {
                let value = inventory_field(row, key);
                let s = match *key {
                    "connected_ips" | "gateways" | "host_networking/dns_servers" => {
                        addresses(value, false)
                    }
                    "mac_addresses" => addresses(value, true),
                    "host_metrics/physical_memory" => displayed(value)
                        .parse()
                        .ok()
                        .filter(|n| *n > 0)
                        .map(gib)
                        .unwrap_or_default(),
                    _ => displayed(value),
                };
                (!s.is_empty()).then(|| format!("{label}  ·  {s}"))
            })
            .collect()
    };
    block(
        &mut lines,
        "Poste",
        section(&[
            ("Nom DNS", "computer_fqdn"),
            ("Site AD", "computer_ad_site"),
            ("Dernier inventaire", "last_inventory_on"),
            ("Dernier contact", "last_seen_on"),
            ("Agent WAPT", "wapt_version"),
            ("État WAPT", "host_status"),
        ]),
    );
    block(
        &mut lines,
        "Matériel",
        section(&[
            ("Constructeur", "manufacturer"),
            ("Modèle", "productname"),
            ("Type", "computer_type"),
            ("N° de série", "serialnr"),
            ("Processeur", "host_info/cpu_name"),
            ("Mémoire vive", "host_metrics/physical_memory"),
        ]),
    );
    block(
        &mut lines,
        "Système",
        section(&[
            ("Système", "os_name"),
            ("Architecture", "os_architecture"),
            ("Version", "os_version"),
            ("Édition", "host_info/os_release_name"),
            ("Version complète", "host_info/windows_version_full"),
            ("Révision Windows", "host_info/windows_version_ubr"),
            ("Installation", "host_info/installation_date"),
            ("Dernier démarrage", "host_metrics/last_bootup_time"),
        ]),
    );
    block(
        &mut lines,
        "Volumes",
        drives(inventory_field(row, "host_metrics/local_drives")),
    );
    block(
        &mut lines,
        "Réseau",
        section(&[
            ("Domaine DNS", "dnsdomain"),
            ("Adresses IP", "connected_ips"),
            ("Adresses MAC", "mac_addresses"),
            ("Passerelles", "gateways"),
            ("Serveurs DNS", "host_networking/dns_servers"),
        ]),
    );
    lines.join("\n")
}

fn update_row(r: &Value) -> Value {
    let ids = pick(
        r,
        &[
            "kbids",
            "kb_ids",
            "kb",
            "KB",
            "kb_article_ids",
            "KBArticleIDs",
            "kbarticleids",
        ],
    );
    let kb = ids
        .split(", ")
        .map(|s| {
            if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) {
                format!("KB{s}")
            } else {
                s.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    let mut status = pick(
        r,
        &[
            "install_status",
            "installation_status",
            "local_status_status",
            "status",
        ],
    );
    if status.is_empty() {
        status = match pick(
            r,
            &[
                "local_status_installed",
                "installed",
                "is_installed",
                "IsInstalled",
                "isinstalled",
            ],
        )
        .to_ascii_lowercase()
        .as_str()
        {
            "1" | "true" | "yes" => "Installée",
            "0" | "false" | "no" => "Non installée",
            _ => "",
        }
        .into();
    }
    let title = pick(r, &["title", "Title", "name", "update_title"]);
    let date = pick(r, &["local_status_install_date", "install_date"]);
    json!({"name":if title.is_empty(){&kb}else{&title},"version":kb,"status":status,"date":date})
}

pub(crate) fn grouped(n: usize) -> String {
    let mut s = n.to_string();
    let mut i = s.len();
    while i > 3 {
        i -= 3;
        s.insert(i, ' ');
    }
    s
}

struct Table {
    headers: Vec<String>,
    rows: Vec<Value>,
}

/// Les versions du serveur peuvent envoyer une liste d’objets, une matrice
/// dont la première ligne contient les noms ou un objet avec des en-têtes.
fn table(mut data: Value, field: Option<&str>) -> Result<Table, String> {
    const BAD_HEADER: &str = "En-têtes WAPT ambigus.";
    let mut columns = Value::Null;
    if let Some(obj) = data.as_object_mut() {
        if let Some(key) = ["columns", "headers", "fields"]
            .into_iter()
            .find(|k| obj.get(*k).is_some_and(present))
        {
            columns = obj.remove(key).unwrap_or_default();
        }
        let key = field
            .into_iter()
            .chain([
                "rows",
                "records",
                "data",
                "items",
                "hosts",
                "packages",
                "installed_packages",
            ])
            .find(|key| obj.get(*key).is_some_and(Value::is_array));
        if let Some(key) = key {
            data = obj.remove(key).unwrap_or_default();
        }
    }
    let Value::Array(rows) = data else {
        return Err("Format de réponse WAPT non reconnu.".into());
    };
    if !rows.first().is_some_and(Value::is_array) {
        if !rows.iter().all(Value::is_object) {
            return Err("Enregistrements WAPT incorrects.".into());
        }
        return Ok(Table {
            headers: Vec::new(),
            rows,
        });
    }
    let mut rows = rows.into_iter();
    if !present(&columns) {
        columns = rows.next().ok_or(BAD_HEADER)?;
    }
    let Value::Array(keys) = columns else {
        return Err(BAD_HEADER.into());
    };
    let mut seen = HashSet::new();
    let mut headers = Vec::with_capacity(keys.len());
    for key in keys {
        let Value::String(key) = key else {
            return Err(BAD_HEADER.into());
        };
        if key.trim().is_empty() || !seen.insert(key.clone()) {
            return Err(BAD_HEADER.into());
        }
        headers.push(key);
    }
    let mut records = Vec::with_capacity(rows.len());
    for row in rows {
        let Value::Array(values) = row else {
            return Err("Lignes WAPT incomplètes.".into());
        };
        if values.len() != headers.len() {
            return Err("Lignes WAPT incomplètes.".into());
        }
        records.push(Value::Object(headers.iter().cloned().zip(values).collect()));
    }
    Ok(Table {
        headers,
        rows: records,
    })
}

struct Reply {
    data: Value,
    total: usize,
    more: bool,
}

fn decode(status: u16, content: Value) -> Result<Reply, String> {
    match status {
        200 => (),
        401 => return Err(EXPIRED.into()),
        403 => {
            return Err(
                "Accès refusé par WAPT (403). Vérifiez les droits sur cette requête.".into(),
            )
        }
        404 => return Err("Requête ou ressource indisponible sur ce serveur WAPT (404).".into()),
        429 => return Err("Le serveur limite les demandes. Réessayez plus tard (429).".into()),
        _ => return Err(format!("La requête WAPT a échoué (HTTP {status}).")),
    }
    let mut body = match content {
        Value::String(raw) => {
            serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|_| INVALID)?
        }
        value if value.is_array() || value.is_object() => value,
        _ => return Err(INVALID.into()),
    };
    if body.is_array() {
        return Ok(Reply {
            data: body,
            total: 0,
            more: false,
        });
    }
    if body.get("result").is_none()
        || matches!(
            text(&body["success"]).to_ascii_lowercase().as_str(),
            "0" | "false" | "no"
        )
        || present(&body["error"])
    {
        return Err(DENIED.into());
    }
    let mut total = 0;
    let mut more = false;
    for obj in [&body, &body["result"]] {
        for key in ["total", "total_count", "recordsTotal", "total_records"] {
            if let Ok(n) = text(&obj[key]).parse::<usize>() {
                total = total.max(n);
            }
        }
        more |= present(&obj["has_more"]) || present(&obj["next"]);
    }
    Ok(Reply {
        data: body["result"].take(),
        total,
        more,
    })
}

impl<'a> Reader<'a> {
    fn new(get: &'a mut dyn FnMut(&str) -> Data) -> Self {
        Self { get, warnings: Vec::new(), declared: 0 }
    }
    fn fetch(&mut self, uri: &str) -> Result<(u16, Value), String> {
        // Une exception SDK peut inclure des en-têtes, des jetons ou le corps de la requête.
        let mut raw = (self.get)(uri).map_err(|_| NETWORK)?;
        let status = text(&raw["http_status"])
            .parse::<u16>()
            .ok()
            .filter(|n| (100..=599).contains(n))
            .ok_or(NETWORK)?;
        let content = raw
            .as_object_mut()
            .and_then(|o| o.remove("content"))
            .unwrap_or_default();
        Ok((status, content))
    }

    fn request(&mut self, uri: &str) -> Data {
        let (status, content) = self.fetch(uri)?;
        Ok(decode(status, content)?.data)
    }

    fn batch(&mut self, path: &str, package: Option<&str>) -> Result<Vec<Value>, String> {
        self.entire(path, package).map(|(rows, _)| rows)
    }
    /// Lignes reçues, et vrai si rien n’indique que le serveur en a retenu.
    fn entire(
        &mut self,
        path: &str,
        package: Option<&str>,
    ) -> Result<(Vec<Value>, bool), String> {
        let mut limit = 10_000usize;
        let mut previous = None;
        let mut explicit = path == HOSTS;
        loop {
            let mut uri = format!("{path}{}limit={limit}", if path.contains('?') { '&' } else { '?' });
            if explicit {
                // Éviter les documents JSON de diagnostic imposés par défaut.
                uri.push_str("&no_default_columns=1&columns=");
                uri.push_str(COLUMNS);
            }
            if let Some(name) = package {
                uri.push_str("&package=");
                uri.push_str(&encoded(name));
            }
            let (status, content) = self.fetch(&uri)?;
            if explicit && matches!(status, 400 | 422) {
                explicit = false;
                self.warnings.push("WAPT a refusé les colonnes demandées. Les colonnes par défaut peuvent omettre certaines informations.".into());
                continue;
            }
            let Reply { data, total, more } = decode(status, content)?;
            self.declared = total;
            let records = table(data, None)?.rows;
            let n = records.len();
            if n < limit {
                let mut entire = false;
                if n < total || more {
                    self.warnings.push(format!("Réponse partielle du serveur WAPT ({n} lignes reçues). Vérifiez le périmètre et les limites du serveur."));
                } else if total == 0 && (n == 1000 || previous == Some(n)) {
                    self.warnings.push(format!("Exactement {} lignes renvoyées. Vérifiez qu’aucune limite du serveur ne restreint la réponse.",grouped(n)));
                } else {
                    entire = true;
                }
                return Ok((records, entire));
            }
            // WAPT documente limit. Un offset ignoré redonnerait les mêmes lignes.
            // Chaque nouvelle lecture remplace la précédente, sans concaténation.
            if limit >= i32::MAX as usize {
                return Err("Le serveur n’a pas confirmé la fin de la liste.".into());
            }
            previous = Some(n);
            limit = (limit * 2)
                .max(total.saturating_add(1))
                .min(i32::MAX as usize);
        }
    }

    fn catalog(&mut self) -> Data {
        let rows = self.batch(CATALOG, None)?;
        let mut seen = HashSet::new();
        let mut items = Vec::new();
        for row in rows {
            let name = pick(&row, &["package", "package_name", "name"]);
            let version = pick(&row, &["version", "package_version", "installed_version"]);
            if !name.is_empty() && seen.insert((name.clone(), version.clone())) {
                let mut item = json!({"name":name,"version":version});
                for (field, keys) in [
                    ("description", &["description_fr", "description"][..]),
                    ("architecture", &["architecture", "arch"][..]),
                    ("maturity", &["maturity"][..]),
                ] {
                    if let Some(value) = keys
                        .iter()
                        .map(|k| displayed(&row[*k]))
                        .find(|s| !s.is_empty())
                    {
                        item[field] = json!(value);
                    }
                }
                items.push(item);
            }
        }
        Ok(json!({"packages":items}))
    }

    fn report(&mut self, id: &Value) -> Data {
        let id = match id {
            Value::String(s) => s.trim().to_owned(),
            n if n.is_u64() => n.to_string(),
            _ => String::new(),
        };
        if !(1..=9).contains(&id.len())
            || id.starts_with('0')
            || !id.bytes().all(|c| c.is_ascii_digit())
        {
            return Err("Indiquez le numéro d’un rapport WAPT existant.".into());
        }
        let result = self.request(&format!("/api/v3/reporting_exec?id={id}"))?;
        let Table {
            headers: mut columns,
            rows,
        } = table(result, None)?;
        if columns.is_empty() {
            let mut seen = HashSet::new();
            for row in &rows {
                if let Some(fields) = row.as_object() {
                    for k in fields.keys() {
                        if seen.insert(k) {
                            columns.push(k.clone());
                        }
                    }
                }
            }
        }
        if columns.iter().any(|label| sensitive(label)) {
            return Err("Ce rapport comporte des colonnes sensibles. Choisissez un rapport d’inventaire sans secrets.".into());
        }
        let mut values = Vec::with_capacity(rows.len());
        for row in rows {
            let cells = columns
                .iter()
                .map(|k| {
                    let cell = &row[k];
                    if cell.is_array() || cell.is_object() {
                        Value::from("[donnée structurée]")
                    } else {
                        Value::String(text(cell))
                    }
                })
                .collect();
            values.push(Value::Array(cells));
        }
        Ok(json!({"columns":columns,"values":values}))
    }

    fn server(&mut self) -> Data {
        let mut data =
            json!({"health":{"version":"","agent":"","date":""},"sites":[],"ous":[],"checks":[]});
        let mut checks = Vec::new();
        for (field, title, uri) in [
            ("version", "Serveur", "/api/v3/ping?with_version=1"),
            ("agent", "Agent publié", "/api/v2/waptagent_version"),
            ("sites", "Sites AD", "/api/v3/get_ad_sites"),
            ("ous", "Unités d’organisation", "/api/v3/get_ad_ou"),
        ] {
            let status = match self.request(uri) {
                Err(e) if e == EXPIRED => return Err(e),
                Err(e) => e,
                Ok(result) => health_field(&mut data, field, result).to_owned(),
            };
            checks.push(json!({"name":title,"status":status}));
        }
        if checks.iter().any(|r| r["status"] != "OK") {
            self.warnings.push(
                "Certaines informations sont indisponibles. Consultez le détail des lectures."
                    .into(),
            );
        }
        data["checks"] = Value::Array(checks);
        Ok(data)
    }
}

fn sensitive(label: &str) -> bool {
    let compact = label
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .map(|c| match c {
            'é' | 'è' | 'ê' | 'ë' => 'e',
            c => c,
        })
        .collect::<String>();
    matches!(compact.as_str(), "mdp" | "pwd")
        || [
            "password",
            "passwd",
            "secret",
            "privatekey",
            "token",
            "authorization",
            "cookie",
            "motdepasse",
            "installoutput",
            "installparams",
            "lastauditoutput",
            "apikey",
            "cleprivee",
        ]
        .iter()
        .any(|word| compact.contains(word))
}

fn version_ok(version: &str) -> bool {
    let mut rest = version;
    for index in 0..7 {
        let end = rest.bytes().take_while(u8::is_ascii_digit).count();
        if end == 0 {
            return false;
        }
        rest = &rest[end..];
        if index > 0
            && (rest.is_empty()
                || ((2..=21).contains(&rest.len())
                    && rest.starts_with(['-', '+', '_', '.'])
                    && rest[1..]
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))))
        {
            return true;
        }
        let Some(next) = rest.strip_prefix('.') else {
            return false;
        };
        rest = next;
    }
    false
}

fn health_field(data: &mut Value, field: &str, result: Value) -> &'static str {
    if matches!(field, "sites" | "ous") {
        let Some(entries) = result.as_array() else {
            return "Format inconnu";
        };
        let keys = if field == "sites" {
            ["computer_ad_site", "ad_site", "site"]
        } else {
            ["computer_ad_ou", "ad_ou", "ou"]
        };
        let mut names = BTreeMap::new();
        let mut status = "OK";
        for row in entries {
            let name = if row.is_object() {
                keys.iter().find_map(|k| row[*k].as_str()).unwrap_or("")
            } else if let Some(value) = row.as_str() {
                value
            } else if row.is_null() {
                continue;
            } else {
                status = "Données partielles";
                continue;
            };
            if name.is_empty() {
                continue;
            }
            if name.trim().is_empty() || name.chars().any(|c| c < ' ') {
                status = "Données partielles";
                continue;
            }
            let key = name.trim().to_lowercase();
            names.entry(key).or_insert_with(|| Value::from(name.trim()));
        }
        if !entries.is_empty() && names.is_empty() {
            status = "Format inconnu";
        }
        data[field] = Value::Array(names.into_values().collect());
        return status;
    }
    if field == "version" {
        let date = text(&result["date"]);
        if (8..=40).contains(&date.len())
            && date
                .bytes()
                .all(|b| b.is_ascii_digit() || b"T: +Z./-".contains(&b))
        {
            data["health"]["date"] = Value::String(date);
        }
    }
    let key = if field == "version" {
        "version"
    } else {
        "waptagent_version"
    };
    let version = text(&result[key]);
    if !version_ok(&version) {
        return "Version non fournie";
    }
    data["health"][field] = Value::String(version);
    "OK"
}

impl Queries {
    pub fn expired(&self) -> bool {
        self.expired
    }

    /// Relecture native de campagne sur les deux routes de consultation
    /// existantes. Conserver les variantes et les témoins bruts pour repérer les
    /// contradictions avant projection. Ces lignes ne sortent jamais du moteur.
    pub(crate) fn campaign_rows(
        &mut self,
        package: Option<&str>,
        get: impl FnMut(&str) -> Data,
    ) -> Result<Vec<Value>, String> {
        let path = match package {
            _ if self.expired => return Err(EXPIRED.into()),
            // Le paquet demandé par un autre peut être un groupe : toutes les sections comptent.
            None => repo::WHOLE,
            Some(name) if crate::deploy::valid_package(name) => PACKAGE,
            _ => return Err("Nom de paquet invalide.".into()),
        };
        self.whole(path, package, get)
    }

    /// États des postes pour relire une demande de mise à niveau. Mêmes règles :
    /// aucune ligne ne sort du moteur et une réponse partielle est refusée.
    pub(crate) fn fleet_rows(
        &mut self,
        get: impl FnMut(&str) -> Data,
    ) -> Result<Vec<Value>, String> {
        if self.expired {
            return Err(EXPIRED.into());
        }
        self.whole(HOSTS, None, get)
    }

    /// Relire une seule fiche. Une liste vide dit que WAPT ne la rend plus à ce compte.
    /// Un échec ou une réponse incomplète ne dit rien.
    pub(crate) fn present(
        &mut self,
        uid: &str,
        mut get: impl FnMut(&str) -> Data,
    ) -> Result<Vec<Value>, String> {
        let mut reader = Reader {
            get: &mut get,
            warnings: Vec::new(),
            declared: 0,
        };
        let uri = format!(
            "{HOSTS}?uuid={}&limit=2&no_default_columns=1&columns=uuid,computer_name",
            encoded(uid)
        );
        let rows = reader.request(&uri).and_then(|v| Ok(table(v, None)?.rows));
        if rows.as_ref().is_err_and(|e| e == EXPIRED) {
            self.expired = true;
            self.by_id.clear();
        }
        rows
    }

    fn whole(
        &mut self,
        path: &str,
        package: Option<&str>,
        mut get: impl FnMut(&str) -> Data,
    ) -> Result<Vec<Value>, String> {
        let mut reader = Reader::new(&mut get);
        let rows = reader.batch(path, package);
        if rows.as_ref().is_err_and(|e| e == EXPIRED) {
            self.expired = true;
            self.by_id.clear();
        }
        if !reader.warnings.is_empty() {
            return Err(
                "Lecture de campagne partielle. Vérifiez le périmètre avant de continuer.".into(),
            );
        }
        rows
    }

    pub fn run(
        &mut self,
        task: &Value,
        mut get: impl FnMut(&str) -> Result<Value, String>,
    ) -> Result<Value, String> {
        let op = task["op"].as_str().unwrap_or("");
        if op == "connect" {
            *self = Self::default();
        }
        if self.expired {
            return Err(EXPIRED.into());
        }
        let mut reader = Reader::new(&mut get);
        let result = match op {
            "connect" | "hosts" => self.hosts(&mut reader),
            "package" => self.package(&mut reader, task["package"].as_str().unwrap_or("").trim()),
            "catalog" => reader.catalog(),
            "depot" => self.repo(&mut reader, task),
            "packageCard" => self.repo_card(&mut reader, task),
            "extended" => extended::load(&mut reader),
            "host" | "software" | "updates" | "inventory" | "equipment" | "agentUsers"
            | "tasks" | "tracking" | "wakeInfo" => {
                self.details(&mut reader, op, task["uuid"].as_str().unwrap_or("").trim())
            }
            "reports" => reports::load(&mut reader),
            "report" => reader.report(&task["report"]),
            "server" => reader.server(),
            "serverCard" => state::load(&mut reader, task["card"].as_str().unwrap_or("")),
            "myRights" => state::rights(&mut reader),
            "roles" => state::roles(&mut reader, task),
            "fleetRead" => self.fleet_read(&mut reader),
            "fleetSoftware" => self.fleet_software(&mut reader, task["name"].as_str().unwrap_or("").trim()),
            "fleetUpdates" => self.fleet_updates(&mut reader),
            "fleetUpdate" => self.fleet_update(&mut reader, task["kb"].as_str().unwrap_or("")),
            "fleetAudit" => self.fleet_audit(&mut reader, task),
            "fleetErrors" => self.fleet_errors(&mut reader, task),
            "fleetCauses" => self.fleet_causes(&mut reader, task),
            _ => Err("Requête non prise en charge.".into()),
        };
        if result.as_ref().is_err_and(|e| e == EXPIRED) {
            self.expired = true;
            self.by_id.clear();
        }
        let mut data = result?;
        data["warning"] = Value::String(reader.warnings.join(" "));
        Ok(data)
    }

    fn hosts(&mut self, reader: &mut Reader<'_>) -> Data {
        let (rows, entire) = reader.entire(HOSTS, None)?;
        let inventory = identity::Inventory::read(rows);
        let mut out = json!({});
        if !entire {
            out["partial"] = json!(true);
        }
        if !inventory.hosts.is_empty() && !inventory.hosts.iter().any(|r| r["name"] != "") {
            return Err("La réponse WAPT ne contient aucun nom de poste exploitable.".into());
        }
        if inventory.hosts.is_empty() {
            reader
                .warnings
                .push("Aucun poste visible avec les autorisations de ce compte.".into());
        }
        if let Some(warning) = inventory.warning() {
            out["warningWithoutUuid"] = json!(reader.warnings.join(" "));
            reader.warnings.push(warning);
        }
        self.by_id = inventory.by_id;
        // Un effectif non communiqué reste absent. Zéro serait faux.
        if reader.declared > 0 {
            out["declared"] = json!(reader.declared);
        }
        out["hosts"] = Value::Array(inventory.hosts);
        Ok(out)
    }

    fn package(&self, reader: &mut Reader<'_>, name: &str) -> Data {
        if !(1..=255).contains(&name.len())
            || !name.as_bytes()[0].is_ascii_alphanumeric()
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_.+-".contains(&b))
        {
            return Err("Saisissez un seul nom de paquet WAPT.".into());
        }
        let rows = reader.batch(PACKAGE, Some(name))?;
        let mut ignored = 0;
        let mut filtered = Vec::new();
        for row in rows {
            let pkg = package_row(&row);
            let uid = pick(&row, &["host_id", "host_uuid", "host.uuid", "host", "uuid"]);
            let mut pc = pick(
                &row,
                &["host_computer_name", "computer_name", "host.computer_name"],
            );
            if pc.is_empty() {
                pc = short(&pick(&row, &["host_computer_fqdn", "computer_fqdn"])).to_owned();
            }
            let known = self.by_id.get(&identity::key(&uid));
            let actual = pkg["name"].as_str().unwrap_or("");
            if matches!(known, Some(None))
                || (!actual.is_empty() && !name.eq_ignore_ascii_case(actual))
            {
                ignored += 1;
                continue;
            }
            if let Some(Some(expected)) = known {
                if !pc.is_empty() && !short(expected).eq_ignore_ascii_case(short(&pc)) {
                    ignored += 1;
                    continue;
                }
                pc = expected.clone();
            }
            if pc.is_empty() {
                ignored += 1;
                continue;
            }
            filtered.push(json!({"name":pc,"package":name,"version":pkg["version"],"status":pkg["status"],"uuid":uid}));
        }
        if ignored > 0 {
            reader.warnings.push(format!(
                "{ignored} lignes ambiguës, incohérentes ou inexploitables exclues."
            ));
        }
        if !filtered.is_empty() && filtered.iter().all(|row| row["status"] == "") {
            reader.warnings.push(
                "Le serveur ne fournit pas les états individuels. Installation indéterminée."
                    .into(),
            );
        }
        let mut result = json!({"package":name});
        result["rows"] = Value::Array(filtered);
        Ok(result)
    }

    fn details(&self, reader: &mut Reader<'_>, op: &str, uid: &str) -> Data {
        let name = self
            .by_id
            .get(&identity::key(uid))
            .and_then(Option::as_deref);
        if name.is_none() || identity::issue(uid).is_some() {
            return Err("Poste hors périmètre ou UUID ambigu. Actualisez le parc.".into());
        }
        if op == "agentUsers" {
            return users::load(reader, uid, name.unwrap_or_default());
        }
        if op == "equipment" {
            return equipment::load(reader, uid);
        }
        if op == "inventory" {
            return inventory::load(reader, uid);
        }
        if op == "tracking" {
            return tracking::load(reader, uid);
        }
        if op == "tasks" {
            return tasks::load(reader, uid);
        }
        if op == "wakeInfo" {
            return self.wake(reader, uid);
        }
        let (field, normalize): (&str, fn(&Value) -> Value) = match op {
            "host" => ("installed_packages", package_row),
            "software" => return software::load(reader, uid),
            "updates" => ("wsusupdates", update_row),
            _ => return Err("Requête non prise en charge.".into()),
        };
        let (status, body) = reader.fetch(&format!(
            "/api/v1/host_data?uuid={}&field={field}",
            encoded(uid)
        ))?;
        let reply = decode(status, body)?;
        let rows = table(reply.data, Some(field))?.rows;
        if reply.more || reply.total > rows.len() {
            reader.warnings.push(format!("Réponse partielle du serveur WAPT ({} lignes reçues).", rows.len()));
        }
        let mut out = json!({"uuid":uid});
        out["packages"] = Value::Array(rows.into_iter().map(|v| normalize(&v)).collect());
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SECRET: &str = "Ne-doit-pas-sortir";
    fn response(code: u16, body: Value) -> Data {
        let mut reply = json!({"http_status":code,"headers":{"Authorization":SECRET}});
        reply["content"] = body;
        Ok(reply)
    }
    fn reply(rows: Value) -> Data {
        let mut envelope = json!({"success":true,"msg":SECRET});
        envelope["result"] = rows;
        response(200, envelope)
    }
    fn no_network(_: &str) -> Data {
        panic!("Appel inattendu du transport")
    }

    #[test]
    fn inventaire_conserve_par_wapt_hors_ligne_et_sans_donnees_de_session() {
        let mut q = Queries::default();
        q.run(&json!({"op":"connect"}), |_| {
            reply(json!([{"uuid":"W:1","computer_name":"PC1","reachable":"DISCONNECTED"}]))
        })
        .unwrap();
        let mut calls = 0;
        let data=q.run(&json!({"op":"inventory","uuid":"W:1"}),|uri|{
            calls+=1;
            assert!(uri.starts_with("/api/v1/hosts?uuid=W%3A1&limit=2&no_default_columns=1&columns="));
            assert!(uri.contains("host_metrics/local_drives"));
            for key in ["host_info,","host_info/environ","windows_product_infos","connected_users","password"]{
                assert!(!uri.contains(key));
            }
            reply(json!([{
                "uuid":"W:1","computer_name":"PC1","productname":"Modèle A","host_info/cpu_name":"Processeur XYZ",
                "os_name":"Windows 11","host_metrics/physical_memory":17179869184u64,
                "host_metrics/local_drives":{"C":{"Size":"107374182400","FreeSpace":26843545600u64,"FileSystem":"NTFS","VolumeName":SECRET},(SECRET):{"Size":42}},
                "connected_ips":["192.0.2.100","2001:db8::1",SECRET],"host_networking":{"dns_servers":["192.0.2.53"]},
                "connected_users":[SECRET],"host_info":{"windows_product_infos":SECRET,"environ":{"secret":SECRET}},
                "mac_addresses":["00:11:22:33:44:55"],"description":SECRET
            }]))
        }).unwrap();
        assert_eq!(calls, 1);
        assert_eq!(data["warning"], "");
        let report = data["text"].as_str().unwrap();
        for expected in [
            "PC1",
            "Windows 11",
            "Processeur XYZ",
            "16,0 Gio",
            "25,0 Gio",
            "25 %",
            "NTFS",
            "192.0.2.53",
            "2001:db8::1",
            "00:11:22:33:44:55",
        ] {
            assert!(report.contains(expected), "{expected}");
        }
        assert!(!data.to_string().contains(SECRET));
    }

    #[test]
    fn inventaire_proprietes_autorisees_du_releve_heberge() {
        let mut q = Queries::default();
        let instant = "2026-12-28T11:59:06.429011";
        let contact = "2026-12-28T12:06:01";
        let snapshot = q
            .run(&json!({"op":"connect"}), |uri| {
                assert!(uri.contains("host_info/updated_on"));
                assert!(!uri.contains("profiles_users"));
                reply(
                    json!([{"uuid":"W1","computer_name":"PC1","host_info/updated_on":instant,
                "last_seen_on":contact,"reachable":false}]),
                )
            })
            .unwrap();
        assert_eq!(snapshot["hosts"][0]["inventory"], instant);
        let data = q.run(&json!({"op":"inventory","uuid":"W1"}),|uri| {
            assert!(uri.contains("host_info/local_groups"));
            assert!(uri.contains("host_info/profiles_users"));
            assert!(uri.contains("host_info/local_administrators"));
            reply(json!([{
                "uuid":"W1","computer_name":"PC1","last_seen_on":contact,
                "host_info/updated_on":instant,"host_info/windows_version_ubr":1234,
                "host_info.profiles_users":[r"AUTORITÉ NT\Système",r"EXEMPLE\tech",{"name":"PC1$","password":SECRET}],
                "host_info/local_administrators":["AdminLocal"],
                "host_info/local_groups":{"Administrateurs":["AdminLocal",r"EXEMPLE\Support"],
                  "Invités":[], "Utilisateurs":{"members":[r"AUTORITÉ NT\INTERACTIF"]},
                  "password":[SECRET],"__proto__":[SECRET],"Inconnue":SECRET},
                "host_info":{"domain_name":"exemple.invalid","netbios_domain":"EXEMPLE",
                    "serial_nr":"SN001","system_productname":"Modèle A","os_name":"Windows 11 Pro",
                    "system_manufacturer":"Fabricant", "bios_date":"05/21/2023", "password":SECRET,"local_users":[SECRET],"environ":SECRET},
                "host_metrics":{"physical_memory":"17179869184","local_drives":{"C:":{"Size":128,
                    "FreeSpace":32,"DriveType":"3","FileSystem":"ntfs","VolumeSerialNumber":SECRET}}}
            }]))
        }).unwrap();
        assert_eq!(data["uuid"], "W1");
        assert_eq!(data["contact"], contact);
        assert_eq!(data["inventory"], instant);
        let h = &data["tree"]["host_info"];
        assert_eq!(
            h["profiles_users"],
            json!([r"AUTORITÉ NT\Système", r"EXEMPLE\tech", "PC1$"])
        );
        assert_eq!(h["local_administrators"], json!(["AdminLocal"]));
        assert_eq!(h["local_groups"]["Administrateurs"][1], r"EXEMPLE\Support");
        assert_eq!(h["local_groups"]["Invités"], json!([]));
        assert_eq!(
            h["local_groups"]["Utilisateurs"][0],
            r"AUTORITÉ NT\INTERACTIF"
        );
        assert_eq!(h["netbios_domain"], "EXEMPLE");
        assert_eq!(h["serial_nr"], "SN001");
        assert_eq!(h["windows_version_ubr"], "1234");
        assert_eq!(h["bios_date"], "2023-05-21");
        assert_eq!(
            data["tree"]["host_metrics"]["physical_memory"],
            17179869184u64
        );
        assert_eq!(
            data["tree"]["host_metrics"]["local_drives"]["C"]["FileSystem"],
            "NTFS"
        );
        let text = data["text"].as_str().unwrap();
        assert!(
            text.contains("SN001") && text.contains("Modèle A") && text.contains("Windows 11 Pro")
        );
        assert!(!text.contains("AdminLocal") && !text.contains("Support"));
        assert!(!data.to_string().contains(SECRET));
    }

    #[test]
    fn inventaire_colonnes_reduites_uniquement_si_projection_refusee() {
        for code in [400, 401, 403, 422, 503] {
            let mut q = Queries::default();
            q.run(&json!({"op":"connect"}), |_| fleet(1)).unwrap();
            let mut n = 0;
            let data=q.run(&json!({"op":"inventory","uuid":"u-0"}),|uri| {
                n+=1;
                assert!(uri.starts_with("/api/v1/hosts?uuid=u-0&limit=2&no_default_columns=1&columns="));
                if n==1{return response(code,json!({"message":SECRET}))}
                assert!(!uri.contains("host_info/profiles_users"));
                reply(json!([{"uuid":"u-0","os_name":"Linux","last_seen_on":"2026-11-02","updated_on":"2026-11-03"}]))
            });
            if matches!(code, 400 | 422) {
                let data = data.unwrap();
                assert_eq!(n, 2);
                assert_eq!(data["inventory"], "");
                assert_eq!(data["contact"], "2026-11-02");
                assert_eq!(data["tree"]["host_info"]["os_name"], "Linux");
                assert!(!data["warning"].as_str().unwrap().is_empty());
                assert!(!data.to_string().contains(SECRET));
            } else {
                assert_eq!(n, 1);
                assert!(!data.unwrap_err().contains(SECRET));
            }
        }
    }

    #[test]
    fn inventaire_listes_limitees_et_json_imbrique() {
        let mut q = Queries::default();
        q.run(&json!({"op":"connect"}), |_| fleet(1)).unwrap();
        let names = vec!["Utilisateur"; 2049];
        let data=q.run(&json!({"op":"inventory","uuid":"u-0"}), |_| {
            reply(json!([{"uuid":"u-0","host_info/local_groups":json!({"Utilisateurs":names}).to_string(),
                "host_info/cpu_name":"password=masqué","host_info/updated_on":"date invalide"}]))
        }).unwrap();
        assert_eq!(
            data["tree"]["host_info"]["local_groups"]["Utilisateurs"]
                .as_array()
                .unwrap()
                .len(),
            2048
        );
        assert_eq!(data["inventory"], "");
        assert!(!data.to_string().contains("masqué"));
        assert!(data["warning"].as_str().unwrap().contains("partielle"));
    }
    #[test]
    fn inventaire_agent_et_activite_sans_journaux_ni_configuration() {
        let mut q = Queries::default();
        q.run(&json!({"op":"connect"}), |_| fleet(1)).unwrap();
        let data=q.run(&json!({"op":"inventory","uuid":"u-0"}), |uri| {
            assert!(uri.contains("wapt_status/waptservice_port"));
            assert!(uri.contains("last_update_status/pending/install"));
            for forbidden in ["runstatus","configurations","install_output","listening_address","repositories","command"]{
                assert!(!uri.contains(forbidden));
            }
            reply(json!([{"uuid":"u-0","computer_name":"PC-01","reachable":"DISCONNECTED","listening_address":SECRET,
                "wapt_status/wapt-version-full":"2.6.1.17765","wapt_status/wapt-get-version":"2.6.1.17567",
                "wapt_status":{"waptservice_port":"8088","waptservice_protocol":"http","updated_on":"2026-01-03","waptserver":SECRET},
                "host_capabilities/wapt_edition":"enterprise","last_update_status/date":"2026-02-01",
                "last_update_status":{"runstatus":SECRET,"updated_on":"2026-02-02","audit_status":"WARNING",
                    "errors":[SECRET],"upgrades":[SECRET,SECRET,SECRET],"running_tasks":[],
                    "pending":{"install":[SECRET],"additional":[SECRET],"upgrade":[SECRET],"remove":[]}}}]))
        }).unwrap();
        let a = &data["tree"]["wapt"];
        assert_eq!(a["waptservice_port"], 8088);
        assert_eq!(a["waptservice_protocol"], "http");
        assert_eq!(a["reachable"], "DISCONNECTED");
        assert_eq!(a["wapt_edition"], "enterprise");
        assert_eq!(a["wapt_version_full"], "2.6.1.17765");
        assert_eq!(a["wapt_get_version"], "2.6.1.17567");
        assert_eq!(a["last_operation_on"], "2026-02-01");
        assert_eq!(a["status_updated_on"], "2026-02-02");
        assert_eq!(a["agent_updated_on"], "2026-01-03");
        assert_eq!(a["errors_count"], 1);
        assert_eq!(a["upgrades_count"], 3);
        assert_eq!(a["running_tasks_count"], 0);
        assert_eq!(a["pending_install_count"], 2);
        assert_eq!(a["pending_upgrade_count"], 1);
        assert_eq!(a["pending_remove_count"], 0);
        assert_eq!(a["audit_status"], "WARNING");
        assert!(a.get("service_state").is_none());
        assert!(!data.to_string().contains(SECRET));
        let invalid=q.run(&json!({"op":"inventory","uuid":"u-0"}), |_| {
            reply(json!([{"uuid":"u-0","computer_name":"PC-01","wapt_status/waptservice_port":65536,
             "last_update_status/errors":SECRET,"wapt_status/waptservice_protocol":"file","reachable":"unknown"}]))
        }).unwrap();
        assert!(invalid["tree"].get("wapt").is_none());
    }
    #[test]
    fn inventaire_refuse_uuid_absent_ambigu_ou_incoherent() {
        let mut q = Queries::default();
        q.run(&json!({"op":"hosts"}),|_|reply(json!([
            {"uuid":"A","computer_name":"PC1"},{"uuid":"a","computer_name":"PC2"},{"uuid":"B","computer_name":"PC3"}
        ]))).unwrap();
        for uid in ["A", "a", "C", "B&field=host_info", "B,C", ""] {
            assert!(q
                .run(&json!({"op":"inventory","uuid":uid}), no_network)
                .is_err());
        }
        for rows in [
            json!([]),
            json!([{"uuid":"A"}]),
            json!([{"uuid":"B"},{"uuid":"B"}]),
            json!([{"uuid":"B","host_info":{"environ":SECRET}}]),
        ] {
            let err = q
                .run(&json!({"op":"inventory","uuid":"B"}), |_| {
                    reply(rows.clone())
                })
                .unwrap_err();
            assert!(!err.contains(SECRET));
        }
    }
    fn fleet(n: usize) -> Data {
        reply(Value::Array(
            (0..n)
                .map(|i| {
                    json!({
                        "uuid":format!("u-{i}"), "computer_name":format!("PC{i}"),
                        "host_certificate":SECRET
                    })
                })
                .collect(),
        ))
    }

    #[test]
    fn deux_mille_postes_et_etats_en_deux_lectures() {
        let mut q = Queries::default();
        let mut n = 0;
        let result = q
            .run(&json!({"op":"connect"}), |uri| {
                assert_eq!(
                    uri,
                    format!("/api/v1/hosts?limit=10000&no_default_columns=1&columns={COLUMNS}")
                );
                n += 1;
                fleet(2000)
            })
            .unwrap();
        assert_eq!(result["hosts"].as_array().unwrap().len(), 2000);
        assert_eq!(result["hosts"][1999]["name"], "PC1999");
        assert_eq!(result["warning"], "");
        assert!(result.get("server").is_none());
        assert!(!result.to_string().contains(SECRET));
        let result = q
            .run(&json!({"op":"package","package":"outils+c"}), |uri| {
                assert_eq!(
                    uri,
                    "/api/v3/hosts_for_package?limit=10000&package=outils%2Bc"
                );
                n += 1;
                reply(Value::Array(
                    (0..2000)
                        .map(|i| {
                            json!({
                                "host_id":format!("U-{i}"), "package":"OUTILS+C","version":"2.2",
                                "install_status":"OK","install_output":SECRET
                            })
                        })
                        .collect(),
                ))
            })
            .unwrap();
        assert_eq!(result["rows"].as_array().unwrap().len(), 2000);
        assert_eq!(
            result["rows"][1999],
            json!({
                "name":"PC1999","uuid":"U-1999","package":"outils+c","version":"2.2","status":"OK"
            })
        );
        assert_eq!(result["warning"], "");
        assert!(!result.to_string().contains(SECRET));
        assert_eq!(n, 2);
    }

    #[test]
    fn page_pleine_relue_sans_doublons_ni_offset() {
        let mut limits = vec![];
        let result = Queries::default()
            .run(&json!({"op":"hosts"}), |uri| {
                assert!(!uri.contains("offset="));
                limits.push(
                    uri.split_once("limit=")
                        .unwrap()
                        .1
                        .split('&')
                        .next()
                        .unwrap()
                        .to_string(),
                );
                match limits.len() {
                    1 => fleet(10_000),
                    2 => fleet(10_003),
                    _ => panic!("Boucle de pagination"),
                }
            })
            .unwrap();
        assert_eq!(limits, ["10000", "20000"]);
        assert_eq!(result["hosts"].as_array().unwrap().len(), 10003);
        assert_eq!(result["hosts"][10000]["name"], "PC10000");
        assert_eq!(result["warning"], "");
    }

    #[test]
    fn plafond_impose_et_indices_de_resultat_partiel() {
        let mut q = Queries::default();
        let mut n = 0;
        let capped = q
            .run(&json!({"op":"catalog"}), |uri| {
                n += 1;
                assert!(n <= 2);
                if n == 2 {
                    assert_eq!(uri, "/api/v3/packages?limit=25001");
                }
                let mut r = reply(Value::Array(vec![json!({"package":"test"}); 10000]))?;
                if n == 1 {
                    r["content"]["total"] = json!("25000")
                }
                Ok(r)
            })
            .unwrap();
        assert_eq!(n, 2);
        assert!(text(&capped["warning"]).contains("10 000"));
        let one_k = q.run(&json!({"op":"hosts"}), |_| fleet(1000)).unwrap();
        assert!(text(&one_k["warning"]).contains("1 000"));
        for body in [
            json!({"total_count":"2000","result":[{}]}),
            json!({"result":{"rows":[{}],"recordsTotal":2000}}),
            json!({"result":{"items":[{}],"has_more":true}}),
            json!({"result":[{}],"next":SECRET}),
        ] {
            let partial = q
                .run(&json!({"op":"catalog"}), |_| response(200, body.clone()))
                .unwrap();
            assert!(text(&partial["warning"]).contains("partielle"));
            assert!(!partial.to_string().contains(SECRET));
        }
    }

    #[test]
    fn effectif_declare_seulement_si_le_serveur_le_donne() {
        let lire = |corps: Value| {
            Queries::default().run(&json!({"op":"hosts"}), |_| response(200, corps.clone())).unwrap()
        };
        let postes = json!([{"uuid":"A1","computer_name":"PC-A"},{"uuid":"B2","computer_name":"PC-B"}]);
        let partiel = lire(json!({"success":true,"result":postes,"total":"5"}));
        assert_eq!(partiel["declared"], 5);
        assert_eq!(partiel["hosts"].as_array().unwrap().len(), 2);
        assert!(text(&partiel["warning"]).contains("partielle"));
        assert_eq!(lire(json!({"success":true,"result":postes,"total":2}))["declared"], 2);
        for corps in [json!({"success":true,"result":postes}), json!({"success":true,"result":postes,"total":0})] {
            assert!(lire(corps).get("declared").is_none());
        }
    }

    #[test]
    fn refus_projection_seulement_sur_400_ou_422() {
        for code in [400, 422, 403, 429, 500] {
            let mut n = 0;
            let response = Queries::default().run(&json!({"op":"hosts"}), |uri| {
                n += 1;
                if n == 1 {
                    assert!(uri.contains("&columns="));
                    response(code, json!(SECRET))
                } else {
                    assert_eq!(uri, "/api/v1/hosts?limit=10000");
                    fleet(1)
                }
            });
            if matches!(code, 400 | 422) {
                assert_eq!(n, 2);
                assert!(text(&response.unwrap()["warning"]).contains("colonnes"));
            } else {
                assert_eq!(n, 1);
                assert!(response.unwrap_err().contains(&code.to_string()));
            }
        }
    }

    #[test]
    fn projection_alias_et_tableaux_imbriques() {
        let result=Queries::default().run(&json!({"op":"connect"}), |_| reply(json!([{
            "host_id":"A","host_info":{"computer_fqdn":"PC1.exemple.","os_name":"Windows 11",
                "last_inventory_on":"2025-11-03","mac_addresses":["aa","bb"]},
            "last_seen":"2025-11-04","wapt_status.wapt_version":"2.6.1","reachable":false,
            "last_update_status":{"status":"OK"},"connected_ips":["10.0.0.1",null,"10.0.0.2"],
            "connected_users":["Zoé","Axel"],"computer_ad_site":"Nord","model":"X",
            "computer_ad_ou":"OU=Paris","audit_status":"WARNING","password":SECRET
        }]))).unwrap();
        assert_eq!(
            result["hosts"][0],
            json!({
                "name":"PC1","fqdn":"PC1.exemple","uuid":"A","version":"2.6.1","contact":"2025-11-04",
                "inventory":"2025-11-03","status":"OK","reachable":"False","os":"Windows 11",
                "mac_addresses":"aa, bb","ip":"10.0.0.1, 10.0.0.2","user":"Zoé, Axel","site":"Nord",
                "relationUsers":[
                    {"account":"Zoé","login":"zoé","source":"connected","stamp":"2025-11-03"},
                    {"account":"Axel","login":"axel","source":"connected","stamp":"2025-11-03"}
                ],
                "model":"X","ou":"OU=Paris","audit":"WARNING"
            })
        );
    }

    #[test]
    fn doublons_conflits_et_perimetre_recharge() {
        let mut q = Queries::default();
        let result = q.run(&json!({"op":"hosts"}), |_|reply(json!({
            "fields":["uuid","computer_name"],"hosts":[["a","PC1"],["A","PC2"],["b","PC3"],["c&field","PC4"]]
        }))).unwrap();
        assert!(text(&result["warning"]).contains("UUID"));
        let mut sample = result;
        crate::Inventory::default().process(&mut sample);
        assert!(text(&sample["warning"]).contains("2 fiches"));
        assert_eq!(text(&sample["warning"]).matches("UUID").count(), 1);
        assert_eq!(sample["delta"]["duplicate"], 1);
        for uid in ["a", "A", "inconnu", "c&field", ""] {
            assert!(q.run(&json!({"op":"host","uuid":uid}), no_network).is_err());
        }
        let status = q
            .run(&json!({"op":"package","package":"test"}), |_| {
                reply(json!([
                    {"host_uuid":"a","computer_name":"PC1"},
                    {"host_id":"b","host_computer_fqdn":"PC4.exemple"},
                    {"host":"b","package":"autre"},
                    {"host":{"uuid":"B","computer_name":"pc3.exemple"},"installed_version":"2"}
                ]))
            })
            .unwrap();
        assert_eq!(
            status["rows"],
            json!([{"name":"PC3","uuid":"B","package":"test","version":"2","status":""}])
        );
        assert!(text(&status["warning"]).contains("3 lignes"));
        assert!(text(&status["warning"]).contains("indéterminée"));
        let empty = q.run(&json!({"op":"hosts"}), |_| fleet(0)).unwrap();
        assert!(text(&empty["warning"]).contains("Aucun poste"));
        assert!(q.run(&json!({"op":"host","uuid":"b"}), no_network).is_err());
    }

    /// Les définitions lues au survol des colonnes de Postes disent d’où vient chaque valeur.
    /// Changer une source ici demande de relire `interface/definitions.js`.
    #[test]
    fn colonnes_de_postes_selon_leur_definition() {
        let mut raw = json!({"computer_name":"PC-0001","computer_fqdn":"autre.test.invalid.",
            "wapt_version":"2.6.1","last_seen_on":"2026-12-01T08:00:00",
            "last_inventory_on":"2026-11-01T08:00:00","updated_on":"2026-12-30T08:00:00",
            "host_status":"ERROR","last_update_status":{"status":"OK"},"reachable":"OK",
            "connected_ips":"192.0.2.7","ip":"192.0.2.8","main_ip":"192.0.2.9",
            "connected_users":"TEST\\ouvert","last_logged_on_user":"TEST\\dernier",
            "computer_ad_site":"Site-A","computer_ad_ou":"OU=Postes,DC=test","audit_status":"WARNING",
            "productname":"Modèle fictif","os_name":"Windows 11"});
        let h = host_row(&raw);
        for (key, value) in [
            ("name", "PC-0001"),
            ("fqdn", "autre.test.invalid"),
            ("version", "2.6.1"),
            ("contact", "2026-12-01T08:00:00"),
            ("status", "ERROR"),
            ("reachable", "OK"),
            ("ip", "192.0.2.7"),
            ("user", "TEST\\ouvert"),
            ("site", "Site-A"),
            ("ou", "OU=Postes,DC=test"),
            ("audit", "WARNING"),
            ("model", "Modèle fictif"),
            ("os", "Windows 11"),
        ] {
            assert_eq!(h[key], value, "{key}");
        }
        // Une mise à jour de la fiche n’est pas un inventaire.
        assert!(text(&h["inventory"]).contains("2026-11-01"), "{}", h["inventory"]);
        // À défaut : début du nom DNS, adresses de l’inventaire, dernier compte connu.
        for key in ["computer_name", "connected_ips", "connected_users", "last_inventory_on"] {
            raw.as_object_mut().unwrap().remove(key);
        }
        let h = host_row(&raw);
        assert_eq!(h["name"], "autre");
        assert_eq!(h["ip"], "192.0.2.8");
        assert_eq!(h["user"], "TEST\\dernier");
        assert_eq!(h["inventory"], "");
    }

    #[test]
    fn noms_des_champs_wapt_261() {
        let h = host_row(
            &json!({"computer_name":"PC1","listening_address":SECRET,"main_ip":"192.0.2.1"}),
        );
        assert_eq!(h["ip"], "192.0.2.1");
        assert!(!h.to_string().contains(SECRET));
        let update = update_row(
            &json!({"kbids":["123"],"local_status_status":"OK","local_status_install_date":"2026-11-12T03:12:00","local_status_history":SECRET}),
        );
        assert_eq!(
            update,
            json!({"name":"KB123","version":"KB123","status":"OK","date":"2026-11-12T03:12:00"})
        );
        let update = update_row(&json!({"kbids":["345"],"local_status_installed":false}));
        assert_eq!(update["status"], "Non installée");
    }

    #[test]
    fn catalogue_dedoublonne_par_nom_et_version() {
        let result=Queries::default().run(&json!({"op":"catalog"}), |uri| {
            assert_eq!(uri,"/api/v3/packages?limit=10000");
            response(200, json!("\u{feff}[[\"package_name\",\"package_version\"],[\"a\",\"1\"],[\"a\",\"2\"],[\"a\",\"2\"],[\"\",\"3\"]]"))
        }).unwrap();
        assert_eq!(
            result["packages"],
            json!([{"name":"a","version":"1"},{"name":"a","version":"2"}])
        );
    }

    #[test]
    fn fiche_poste_paquets_logiciels_et_correctifs() {
        let mut q = Queries::default();
        q.run(&json!({"op":"hosts"}), |_| {
            reply(json!([{"computer_name":"PC","uuid":"h:1"}]))
        })
        .unwrap();
        for (op, field, rows, expected) in [
            (
                "host",
                "installed_packages",
                json!([{"package":"test","version":"1","install_status":"OK","install_date_on":"2026","last_audit_status":"WARNING","install_output":SECRET}]),
                json!([{"name":"test","version":"1","status":"OK","date":"2026","audit":"WARNING"}]),
            ),
            (
                "software",
                "installed_softwares",
                json!([{"DisplayName":"Prog","DisplayVersion":"2","Publisher":"Éditeur","UninstallString":SECRET}]),
                json!([{"name":"Prog","version":"2","status":"Éditeur"}]),
            ),
            (
                "updates",
                "wsusupdates",
                json!([{"KBArticleIDs":[1,"KB2"],"IsInstalled":true},{"Title":"Correctif","kb":3,"installed":false},{"kb":"4"}]),
                json!([{"name":"KB1, KB2","version":"KB1, KB2","status":"Installée","date":""},{"name":"Correctif","version":"KB3","status":"Non installée","date":""},{"name":"KB4","version":"KB4","status":"","date":""}]),
            ),
        ] {
            let output = q
                .run(&json!({"op":op,"uuid":"H:1"}), |uri| {
                    let cols = if op == "software" {
                        format!("&columns={}", software::COLUMNS)
                    } else {
                        String::new()
                    };
                    assert_eq!(
                        uri,
                        format!("/api/v1/host_data?uuid=H%3A1&field={field}{cols}")
                    );
                    reply(json!({(field):rows,"other":SECRET}))
                })
                .unwrap();
            assert_eq!(
                output,
                json!({"uuid":"H:1","packages":expected,"warning":""})
            );
        }
    }

    #[test]
    fn rapports_matrices_et_objets() {
        let task = json!({"op":"report","report":"42"});
        let mut q = Queries::default();
        for body in [
            json!([["Poste", "Mémoire"], ["PC1", 1024], ["PC2", null]]),
            json!({"headers":["Poste","Mémoire"],"data":[["PC1",1024],["PC2",null]]}),
        ] {
            let r = q
                .run(&task, |uri| {
                    assert_eq!(uri, "/api/v3/reporting_exec?id=42");
                    reply(body.clone())
                })
                .unwrap();
            assert_eq!(r["columns"], json!(["Poste", "Mémoire"]));
            assert_eq!(r["values"], json!([["PC1", "1024"], ["PC2", ""]]));
        }
        let r = q
            .run(&task, |_| {
                reply(json!([{"PC":"A"},{"site":"Nord","plus":{"token":SECRET}}]))
            })
            .unwrap();
        let columns = r["columns"].as_array().unwrap();
        let key = |s: &str| columns.iter().position(|k| k == s).unwrap();
        assert_eq!(r["values"][0][key("PC")], "A");
        assert_eq!(r["values"][1][key("PC")], "");
        assert_eq!(r["values"][1][key("site")], "Nord");
        assert_eq!(r["values"][1][key("plus")], "[donnée structurée]");
        assert!(!r.to_string().contains(SECRET));
    }

    #[test]
    fn rapports_sensibles_ou_malformes_refuses() {
        let task = json!({"op":"report","report":42});
        let mut q = Queries::default();
        for name in [
            "mot de passe",
            "Clé privée",
            "install_output",
            "private-key",
            "passwd",
            "accessToken",
            "Authorization",
            "cookie",
            "secret",
            "API key",
            "last_audit_output",
            "install_params",
            "mdp",
        ] {
            let error = q
                .run(&task, |_| reply(json!([{"ok":1},{(name):SECRET}])))
                .unwrap_err();
            assert!(error.contains("sensibles"), "{name}");
            assert!(!error.contains(SECRET));
        }
        for body in [
            json!([["PC", "PC"], ["m", "n"]]),
            json!([["PC"], ["m", "n"]]),
            json!({"columns":"PC","items":[["m"]]}),
            json!([{}, 1]),
            json!([[""]]),
        ] {
            assert!(q.run(&task, |_| reply(body.clone())).is_err());
        }
    }

    #[test]
    fn parametrage_arbitraire_refuse_avant_envoi() {
        let mut q = Queries::default();
        for id in ["0", "042", "42&x=y", "1234567890", "-1", "a", ""] {
            assert!(q
                .run(&json!({"op":"report","report":id}), no_network)
                .is_err());
        }
        for package in [
            "x,y",
            "../x",
            "x&limit=1",
            "-option",
            "%00",
            "",
            "a b",
            &"x".repeat(256),
        ] {
            assert!(q
                .run(&json!({"op":"package","package":package}), no_network)
                .is_err());
        }
        assert!(q
            .run(&json!({"op":"/api/v3/anything"}), no_network)
            .is_err());
    }

    #[test]
    fn serveur_champs_autorises_et_echecs_partiels() {
        let result = Queries::default()
            .run(&json!({"op":"server"}), |uri| match uri {
                "/api/v3/ping?with_version=1" => reply(
                    json!({"version":"2.6.1-9","date":"2026-03-28T15:43:09Z","secret":SECRET}),
                ),
                "/api/v2/waptagent_version" => reply(json!({"waptagent_version":"2.6.0.1"})),
                "/api/v3/get_ad_sites" => {
                    reply(json!(["Sud",{"ad_site":"Nord"},"SUD","\nprivé",null]))
                }
                "/api/v3/get_ad_ou" => response(403, json!(SECRET)),
                _ => panic!(),
            })
            .unwrap();
        assert_eq!(
            result["health"],
            json!({"version":"2.6.1-9","agent":"2.6.0.1","date":"2026-03-28T15:43:09Z"})
        );
        assert_eq!(result["sites"], json!(["Nord", "Sud"]));
        assert_eq!(result["ous"], json!([]));
        assert_eq!(result["checks"][2]["status"], "Données partielles");
        assert!(text(&result["checks"][3]["status"]).contains("403"));
        assert_ne!(result["warning"], "");
        assert!(!result.to_string().contains(SECRET));
    }

    #[test]
    fn erreur_de_session_efface_index_et_arrete_la_lecture() {
        let mut q = Queries::default();
        q.run(&json!({"op":"connect"}), |_| fleet(1)).unwrap();
        let e = q
            .run(&json!({"op":"server"}), |uri| {
                assert_eq!(uri, "/api/v3/ping?with_version=1");
                response(401, json!(SECRET))
            })
            .unwrap_err();
        assert_eq!(e, EXPIRED);
        assert!(q.expired());
        assert!(q.by_id.is_empty());
        assert_eq!(
            q.run(&json!({"op":"hosts"}), no_network).unwrap_err(),
            EXPIRED
        );
        q.run(&json!({"op":"connect"}), |_| fleet(1)).unwrap();
        assert!(!q.expired());
    }

    #[test]
    fn redaction_des_erreurs_transport_et_metier() {
        for (result, expected) in [
            (Err(SECRET.to_string()), NETWORK),
            (Ok(json!({"http_status":SECRET})), NETWORK),
            (response(200, json!(SECRET)), INVALID),
            (
                response(200, json!({"result":[],"success":false,"msg":SECRET})),
                DENIED,
            ),
            (response(200, json!({"result":[],"error":SECRET})), DENIED),
        ] {
            let err = Queries::default()
                .run(&json!({"op":"catalog"}), |_| result.clone())
                .unwrap_err();
            assert_eq!(err, expected);
            assert!(!err.contains(SECRET));
        }
    }
}

/// Identifiant déjà observable dans la projection WAPT de la session.
pub(crate) fn compte_observe(compte: &str) -> bool {
    inventory::account_name(compte, false)
}
