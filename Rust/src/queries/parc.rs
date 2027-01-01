//! Un logiciel, un correctif Windows ou une valeur d’audit dans tout le parc. Lecture seule, à la
//! demande, sur le serveur WAPT. Une réponse coupée ou refusée ne vaut jamais « absent » : elle le dit.
//! Routes lues dans WAPT 2.7.0. Aucun poste n’est contacté.
use super::*;

const NAMES: &str = "/api/v3/normalization_filter";
const OWNERS: &str = "/api/v3/hosts_for_normalization";
const UPDATES: &str = "/api/v3/windows_updates";
const PATCHED: &str = "/api/v3/hosts_for_wua";
const AUDIT: &str = "/api/v3/audit_data";
/// Noms demandés à WAPT, puis noms dont les postes sont lus.
const FOUND: usize = 1_000;
const KEPT: usize = 200;
const ROWS: usize = 20_000;
const HOSTS_MAX: usize = 100_000;
/// Un lot de postes, et ce qu’il peut rendre.
pub(crate) const LOT: usize = 20;
const VALUES: usize = 400;
const KEYS: usize = 5_000;
const IDS: usize = 100;
pub(crate) const SHORT: &str = "Nom trop court. Tapez un mot d’au moins trois caractères.";
const UNREADABLE: &str = "La réponse de WAPT est illisible. Rien n’en est déduit.";
pub(super) const NO_ROUTE: &str = "Cette lecture n’existe pas sur ce serveur WAPT (404).";

pub(super) struct Read {
    pub(super) rows: Vec<Value>,
    /// Le serveur a pu en retenir.
    pub(super) cut: bool,
}
pub(super) fn read(reader: &mut Reader<'_>, uri: &str, limit: usize, denied: &str) -> Result<Read, String> {
    let (status, content) = reader.fetch(uri)?;
    match status {
        403 => return Err(format!("WAPT a refusé cette lecture (403). {denied}")),
        404 => return Err(NO_ROUTE.into()),
        _ => (),
    }
    let Reply { data, total, more } = decode(status, content)?;
    let rows = table(data, None).map_err(|_| UNREADABLE)?.rows;
    let cut = more || rows.len() >= limit || total > rows.len();
    Ok(Read { rows, cut })
}
fn words(text: &str) -> Vec<String> {
    text.to_lowercase().split_whitespace().map(str::to_owned).collect()
}
/// Le mot le plus long part au serveur, les autres trient sa réponse : leur ordre ne compte pas.
fn lead(words: &[String]) -> Option<&String> {
    let long = |ascii: bool| {
        let fit = move |w: &&String| w.chars().count() >= 3 && (!ascii || w.is_ascii());
        words.iter().filter(fit).max_by_key(|w| w.chars().count())
    };
    long(true).or_else(|| long(false))
}
fn short_text(v: &Value, max: usize) -> String {
    displayed(v).chars().take(max).collect()
}
fn kb(text: &str) -> Option<String> {
    let s = text.trim();
    let s = s.get(..2).filter(|p| p.eq_ignore_ascii_case("kb")).map_or(s, |_| &s[2..]);
    let digits = s.trim_start_matches([' ', '-']).trim_start_matches('0');
    ((1..=12).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit())).then(|| format!("KB{digits}"))
}
fn kbs(row: &Value) -> Vec<String> {
    let raw = pick(row, &["kbids", "kb_ids", "kb"]);
    let mut out: Vec<String> = Vec::new();
    for one in raw.split([',', ' ']).filter_map(kb) {
        if !out.contains(&one) {
            out.push(one)
        }
    }
    out
}

/// Choix d’audit, liste fermée. La page n’envoie qu’un nom de choix. (section, clés, colonnes)
/// Une colonne nomme ses sources : la première valeur reconnue l’emporte.
type Column = (&'static str, &'static [(&'static str, &'static str, &'static str)]);
#[rustfmt::skip]
const FIRMWARE: &[Column] = &[
    ("UEFI", &[("dmi", "BIOS_Information", "Characteristics")]),
    ("Constructeur du BIOS", &[("dmi", "BIOS_Information", "Vendor"), ("wmi", "Win32_BIOS", "Manufacturer")]),
    ("Version du BIOS", &[("dmi", "BIOS_Information", "Version"), ("wmi", "Win32_BIOS", "SMBIOSBIOSVersion")]),
    ("Date du BIOS", &[("dmi", "BIOS_Information", "Release_Date"), ("wmi", "Win32_BIOS", "ReleaseDate")]),
    ("Modèle", &[("dmi", "System_Information", "Product_Name"), ("wmi", "Win32_ComputerSystem", "Model")]),
];
#[rustfmt::skip]
const SYSTEM: &[Column] = &[
    ("Système", &[("wmi", "Win32_OperatingSystem", "Caption")]),
    ("Version", &[("wmi", "Win32_OperatingSystem", "Version")]),
    ("Installation", &[("wmi", "Win32_OperatingSystem", "InstallDate")]),
    ("Dernier démarrage", &[("wmi", "Win32_OperatingSystem", "LastBootUpTime")]),
];
#[rustfmt::skip]
const BATTERY: &[Column] = &[
    ("Batterie", &[("wmi", "Win32_Battery", "Name"), ("dmi", "Portable_Battery", "Name")]),
    ("Capacité nominale (mWh)", &[("wmi", "Win32_Battery", "DesignCapacity")]),
    ("Capacité à pleine charge (mWh)", &[("wmi", "Win32_Battery", "FullChargeCapacity")]),
    ("Charge restante (%)", &[("wmi", "Win32_Battery", "EstimatedChargeRemaining")]),
];
const PRESETS: &[(&str, &[Column])] = &[("secureBoot", FIRMWARE), ("system", SYSTEM), ("battery", BATTERY)];
/// Choix à part : les noms de section et de clé vus sur ces postes, jamais leur valeur.
const SURVEY: &str = "keys";

/// Une valeur reconnue, ou rien. Les données de l’agent restent bornées et sans secret.
fn known(row: Option<&Value>, class: &str, field: &str) -> String {
    let Some(item) = row.map(|v| &v[class]) else {
        return String::new();
    };
    // Plusieurs instances : la première qui répond.
    let list = item.as_array().map_or_else(|| std::slice::from_ref(item), Vec::as_slice);
    list.iter()
        .take(16)
        .map(|one| match field {
            "Characteristics" => uefi(&one[field]),
            "Release_Date" | "ReleaseDate" | "InstallDate" | "LastBootUpTime" => extended::bios(&displayed(&one[field])),
            _ => equipment::plain(&one[field]).chars().take(160).collect(),
        })
        .find(|s| !s.is_empty())
        .unwrap_or_default()
}
/// Le BIOS énumère ce qu’il sait faire. Une liste sans UEFI ne prouve pas son absence.
fn uefi(v: &Value) -> String {
    let said = |v: &Value| v.as_str().is_some_and(|s| s.to_lowercase().contains("uefi is supported"));
    if said(v) || v.as_array().is_some_and(|a| a.iter().any(said)) {
        "Pris en charge".into()
    } else {
        String::new()
    }
}

impl Queries {
    /// Identité sûre d’une ligne, si elle désigne un seul poste du relevé.
    pub(super) fn owner(&self, raw: &str) -> Option<String> {
        let key = identity::key(raw);
        (identity::issue(&key).is_none() && self.by_id.get(&key).is_some_and(Option::is_some)).then_some(key)
    }

    /// Un lot de postes choisi par la page : chacun est dans le relevé, une seule fois.
    pub(super) fn asked(&self, task: &Value, most: usize) -> Result<Vec<String>, String> {
        let asked = task["uuids"].as_array().filter(|a| (1..=most).contains(&a.len()));
        let mut seen = HashSet::new();
        let mut uids = Vec::new();
        for raw in asked.ok_or_else(|| format!("{most} postes au plus par lecture."))? {
            let raw = raw.as_str().unwrap_or("").trim();
            let key = self.owner(raw).ok_or("Poste hors périmètre ou UUID ambigu. Actualisez le parc.")?;
            if !seen.insert(key) {
                return Err("Le même poste est demandé deux fois.".into());
            }
            uids.push(raw.to_owned())
        }
        Ok(uids)
    }

    /// Quels postes ont envoyé leurs logiciels et leur relevé Windows Update, leurs groupes WAPT, et
    /// ceux qui attendent un redémarrage.
    /// `null` : WAPT ne le dit pas.
    pub(super) fn fleet_read(&self, reader: &mut Reader<'_>) -> Data {
        const FIELDS: [&str; 2] = ["status_hashes/installed_softwares", "status_hashes/waptwua_updates_localstatus"];
        const SCAN: &str = "waptwua_status/last_scan_date";
        const REBOOT: &str = "wapt_status/pending_reboot_reasons";
        let uri = format!("{HOSTS}?limit={HOSTS_MAX}&no_default_columns=1&columns=uuid,{},{},{SCAN},{REBOOT},depends", FIELDS[0], FIELDS[1]);
        let Read { rows, cut } = read(reader, &uri, HOSTS_MAX, "Vérifiez les droits de lecture de votre compte.")?;
        let mut sent = [Vec::new(), Vec::new()];
        let (mut dates, mut groups, mut reboot) = (json!({}), json!({}), json!({}));
        for row in &rows {
            let Some(uid) = self.owner(&text(&row["uuid"])) else { continue };
            for (field, list) in FIELDS.iter().zip(&mut sent) {
                if present(inventory_field(row, field)) {
                    list.push(uid.clone())
                }
            }
            let date = equipment::date(inventory_field(row, SCAN));
            if !date.is_empty() {
                dates[&uid] = json!(date)
            }
            // Une liste de raisons vide dit « aucun redémarrage ». Un champ absent ne dit rien.
            let reasons = inventory_field(row, REBOOT);
            if reasons.is_array() {
                reboot[&uid] = json!(present(reasons))
            }
            let named: Vec<String> = text(&row["depends"])
                .split(',')
                .map(|s| s.trim().to_owned())
                .filter(|s| crate::deploy::valid_package(s))
                .take(64)
                .collect();
            if !named.is_empty() {
                groups[&uid] = json!(named)
            }
        }
        // Aucun poste ne cite le champ : le serveur ne le donne pas, le parc n’est pas « jamais lu ».
        let [software, updates] = sent.map(|l| if l.is_empty() { Value::Null } else { json!(l) });
        for given in [&mut groups, &mut reboot] {
            if given.as_object().is_some_and(serde_json::Map::is_empty) {
                *given = Value::Null
            }
        }
        Ok(json!({"software":software,"updates":updates,"dates":dates,"groups":groups,"reboot":reboot,"truncated":cut}))
    }

    pub(super) fn fleet_software(&self, reader: &mut Reader<'_>, name: &str) -> Data {
        const DENIED: &str = "Il faut le droit de lecture et une licence WAPT Enterprise.";
        if name.chars().count() > 200 || name.chars().any(char::is_control) {
            return Err("Nom de logiciel invalide.".into());
        }
        let wanted = words(name);
        let first = lead(&wanted).ok_or(SHORT)?;
        let uri = format!("{NAMES}?limit={FOUND}&filter_string={}", encoded(first));
        let Read { rows, mut cut } = read(reader, &uri, FOUND, DENIED)?;
        let mut names: Vec<String> = Vec::new();
        for row in &rows {
            let one = text(&row["original_name"]);
            let hay = format!("{one} {} {}", text(&row["normalized_name"]), text(&row["key"])).to_lowercase();
            let fit = (1..=300).contains(&one.chars().count()) && !one.chars().any(char::is_control);
            if fit && wanted.iter().all(|w| hay.contains(w.as_str())) && !names.contains(&one) {
                names.push(one)
            }
        }
        let total = names.len();
        cut |= total > KEPT;
        names.truncate(KEPT);
        let mut out = json!({"name":name,"names":total,"rows":[],"stray":0,"truncated":cut});
        if names.is_empty() {
            return Ok(out);
        }
        let mut seen = HashSet::new();
        let (mut list, mut stray) = (Vec::new(), 0);
        // Un chemin reste borné : les noms partent par paquets.
        let mut parts: Vec<String> = vec![String::new()];
        for name in &names {
            let one = format!("&name={}", encoded(name));
            if parts.last().is_some_and(|p| p.len() + one.len() > 6_000) {
                parts.push(String::new())
            }
            if let Some(last) = parts.last_mut() {
                last.push_str(&one)
            }
        }
        for asked in parts {
            let Read { rows, cut: more } = read(reader, &format!("{OWNERS}?limit={ROWS}{asked}"), ROWS, DENIED)?;
            cut |= more;
            for row in rows {
                let label = [&row["normalized_name"], &row["name"], &row["original_name"]].map(|v| short_text(v, 200));
                let Some(label) = label.into_iter().find(|s| !s.is_empty()) else { continue };
                let Some(uid) = self.owner(&text(&row["uuid"])) else {
                    stray += 1;
                    continue;
                };
                let version = short_text(&row["version"], 80);
                if seen.insert((uid.clone(), label.clone(), version.clone())) {
                    list.push(json!({"uuid":uid,"name":label,"version":version}))
                }
            }
            if list.len() >= ROWS {
                cut = true;
                break;
            }
        }
        out["rows"] = json!(list);
        out["stray"] = json!(stray);
        out["truncated"] = json!(cut);
        Ok(out)
    }

    fn updates_known(reader: &mut Reader<'_>) -> Result<Read, String> {
        let uri = format!("{UPDATES}?columns=update_id,title,severity,product,kbids");
        read(reader, &uri, usize::MAX, "Soit WAPT Windows Update est arrêté sur ce serveur, soit votre compte ou la licence ne le permet pas.")
    }
    /// Les correctifs que WAPT Windows Update connaît, un par numéro.
    pub(super) fn fleet_updates(&self, reader: &mut Reader<'_>) -> Data {
        let Read { rows, cut } = Self::updates_known(reader)?;
        let mut found: Vec<Value> = Vec::new();
        // Pilotes et définitions n’ont souvent aucun numéro : ils ne se cherchent pas ici.
        let unnumbered = rows.iter().filter(|r| kbs(r).is_empty()).count();
        let mut at: HashMap<String, usize> = HashMap::new();
        for row in &rows {
            let title = short_text(&row["title"], 240);
            for kb in kbs(row) {
                let i = *at.entry(kb.clone()).or_insert_with(|| {
                    found.push(json!({"kb":kb,"ids":[],"titles":[],"severity":short_text(&row["severity"], 40),"product":short_text(&row["product"], 120)}));
                    found.len() - 1
                });
                let id = text(&row["update_id"]);
                if let Some(ids) = found[i]["ids"].as_array_mut().filter(|a| a.len() < 12) {
                    if (8..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') && !ids.iter().any(|v| *v == id) {
                        ids.push(json!(id))
                    }
                }
                let Some(titles) = found[i]["titles"].as_array_mut() else { continue };
                if !title.is_empty() && titles.len() < 12 && !titles.iter().any(|t| *t == title) {
                    titles.push(json!(title))
                }
            }
        }
        Ok(json!({"updates":found,"unnumbered":unnumbered,"truncated":cut}))
    }
    pub(super) fn fleet_update(&self, reader: &mut Reader<'_>, number: &str) -> Data {
        let wanted = kb(number).ok_or("Numéro de correctif invalide. Exemple : KB5062553.")?;
        let Read { rows, mut cut } = Self::updates_known(reader)?;
        let mut titles: HashMap<String, String> = HashMap::new();
        for row in rows.iter().filter(|r| kbs(r).contains(&wanted)) {
            let id = text(&row["update_id"]);
            if (8..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
                titles.insert(id, short_text(&row["title"], 240));
            }
        }
        let mut ids: Vec<&String> = titles.keys().collect();
        ids.sort();
        let (mut list, mut stray) = (Vec::new(), 0);
        for part in ids.chunks(IDS) {
            let part = part.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(",");
            let uri = format!("{PATCHED}?limit={HOSTS_MAX}&wua_uuids={part}&columns=host,update_id,status,installed,install_date");
            let Read { rows, cut: more } = read(reader, &uri, HOSTS_MAX, "Vérifiez les droits de lecture de votre compte.")?;
            cut |= more;
            for row in rows {
                let Some(uid) = self.owner(&pick(&row, &["host", "host_id"])) else {
                    stray += 1;
                    continue;
                };
                let seen = update_row(&row);
                let title = titles.get(&text(&row["update_id"])).map_or("", String::as_str);
                list.push(json!({"uuid":uid,"kb":wanted,"title":title,"status":seen["status"],"date":equipment::date(&seen["date"])}))
            }
        }
        Ok(json!({"kb":wanted,"known":!titles.is_empty(),"rows":list,"stray":stray,"truncated":cut}))
    }

    /// Un lot de vingt postes au plus. La page enchaîne les lots et peut s’arrêter entre deux.
    pub(super) fn fleet_audit(&self, reader: &mut Reader<'_>, task: &Value) -> Data {
        const DENIED: &str = "Vérifiez le droit de lecture des audits de votre compte.";
        let preset = task["preset"].as_str().unwrap_or("");
        let columns = PRESETS.iter().find(|(id, _)| *id == preset).map(|(_, c)| *c);
        if columns.is_none() && preset != SURVEY {
            return Err("Choix d’audit inconnu.".into());
        }
        let uids = self.asked(task, LOT)?;
        let hosts = uids.iter().map(|u| encoded(u)).collect::<Vec<_>>().join(",");
        let (limit, scope) = if columns.is_some() {
            (VALUES, "&section=host_inventory&keys=dmi,wmi&columns=host,value_date,value_section,value_key,value")
        } else {
            (KEYS, "&columns=host,value_date,value_section,value_key")
        };
        let uri = format!("{AUDIT}?limit={limit}&latest_only=1&host_uuids={hosts}{scope}");
        let Read { rows, cut } = read(reader, &uri, limit, DENIED)?;
        let mut by: HashMap<String, Vec<&Value>> = HashMap::new();
        for row in &rows {
            if let Some(uid) = self.owner(&pick(row, &["host", "host_id"])) {
                by.entry(uid).or_default().push(row)
            }
        }
        let mut list = Vec::new();
        for uid in uids.iter().map(|u| identity::key(u)) {
            let mine = by.remove(&uid).unwrap_or_default();
            let Some(columns) = columns else {
                for row in mine {
                    let [section, key] = ["value_section", "value_key"].map(|k| equipment::plain(&row[k]));
                    if !section.is_empty() && !key.is_empty() {
                        list.push(json!({"uuid":uid,"section":section,"key":key,"date":equipment::date(&row["value_date"])}))
                    }
                }
                continue;
            };
            let part = |key: &str| {
                let row = mine.iter().find(|r| r["value_section"] == "host_inventory" && r["value_key"] == key)?;
                equipment::payload(&row["value"]).ok()
            };
            let (dmi, wmi) = (part("dmi"), part("wmi"));
            let values: Vec<String> = columns
                .iter()
                .map(|(_, from)| {
                    let one = |(key, class, field): &(&str, &str, &str)| known(if *key == "dmi" { dmi.as_deref() } else { wmi.as_deref() }, class, field);
                    from.iter().map(one).find(|s| !s.is_empty()).unwrap_or_default()
                })
                .collect();
            let date = mine.iter().map(|r| equipment::date(&r["value_date"])).max().unwrap_or_default();
            list.push(json!({"uuid":uid,"read":dmi.is_some()||wmi.is_some(),"values":values,"date":date}))
        }
        let titles = columns.map(|c| c.iter().map(|(t, _)| *t).collect::<Vec<_>>());
        Ok(json!({"preset":preset,"columns":titles,"rows":list,"truncated":cut}))
    }
}

#[cfg(test)]
#[path = "parc_tests.rs"]
mod tests;
