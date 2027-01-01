//! Relevé étendu : matériel, disques, démarrage et version exacte de Windows pour tout le parc.
//! Une seule lecture, à la demande. Le relevé habituel ne change pas et aucun poste n’est contacté.
use super::*;

pub(crate) const LIMIT: usize = 10_000;
const DRIVES: usize = 16;
const UNREADABLE: &str = "La réponse du relevé étendu est illisible.";
/// Colonnes déjà lues pour une fiche, donc connues de WAPT 2.6 et 2.7.
const FIELDS: &str = concat!(
    "uuid,computer_name,computer_fqdn,manufacturer,productname,serialnr,computer_type,",
    "os_name,os_version,os_architecture,host_info/cpu_name,host_info/windows_version_full,",
    "host_info/os_release_name,host_metrics/physical_memory,host_metrics/local_drives,",
    "host_metrics/last_bootup_time,last_inventory_on"
);
/// Demandées en plus. Le second essai s’en passe quand le serveur refuse la requête.
const EXTRA: &str = concat!(
    "host_info/bios_date,host_info/installation_date,host_metrics/updated_on,",
    // L’agent 2.7 y écrit pourquoi Windows attend un redémarrage.
    "wapt_status/pending_reboot_reasons,",
    // L’agent y nomme les paquets dont la dernière installation a échoué.
    "last_update_status/errors"
);
const REFUSED: &str = "WAPT a refusé les colonnes détaillées. Dates du BIOS et d’installation, redémarrages attendus et paquets en erreur restent inconnus.";

pub(crate) fn path(simple: bool) -> String {
    let extra = if simple { "" } else { EXTRA };
    let comma = if simple { "" } else { "," };
    format!("{HOSTS}?limit={LIMIT}&no_default_columns=1&columns={FIELDS}{comma}{extra}")
}

fn value(row: &Value, key: &str) -> String {
    let s = displayed(inventory_field(row, key));
    s.chars().take(200).collect::<String>().trim_end().into()
}
fn count(v: &Value) -> Option<u64> {
    displayed(v).parse().ok()
}

/// Un numéro posé en série par un fabricant ne désigne aucune machine.
pub(crate) fn real_serial(raw: &str) -> bool {
    let s: String = raw
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect();
    let same = s.chars().all(|c| s.starts_with(c));
    !same
        && s.len() >= 4
        && ![
            "tobefilledbyoem",
            "defaultstring",
            "systemserialnumber",
            "chassisserialnumber",
            "serialnumber",
            "notspecified",
            "notapplicable",
            "notavailable",
            "none",
            "null",
            "unknown",
            "invalid",
            "empty",
            "123456789",
            "0123456789",
            "1234567890",
            "123456",
            "12345678",
        ]
        .contains(&s.as_str())
}

fn kind(raw: &str) -> &'static str {
    let s = raw.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| s.contains(w));
    if has(&[
        "laptop", "notebook", "portable", "tablet", "hand held", "convertible", "detachable",
    ]) {
        "portable"
    } else if has(&["server", "serveur", "rack", "blade"]) {
        "serveur"
    } else if has(&[
        "desktop", "tower", "workstation", "all in one", "all-in-one", "mini pc", "space-saving",
        "low profile", "pizza box", "stick pc",
    ]) {
        "fixe"
    } else {
        ""
    }
}

fn digits(s: &str, min: usize) -> bool {
    let parts: Vec<_> = s.split('.').collect();
    parts.len() >= min
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.len() <= 9 && p.bytes().all(|b| b.is_ascii_digit()))
}
/// « 10.0.22631.4460 » si WAPT connaît le numéro complet, sinon « 10.0.22631 », sinon rien.
fn version(row: &Value) -> String {
    [("host_info/windows_version_full", 4), ("os_version", 3)]
        .into_iter()
        .map(|(key, min)| (value(row, key), min))
        .find(|(s, min)| digits(s, *min))
        .map(|(s, _)| s)
        .unwrap_or_default()
}

/// Rend « AAAA-MM-JJ ». Les cartes mères écrivent MM/JJ/AAAA, WMI AAAAMMJJ, WAPT l’une ou l’autre.
pub(super) fn bios(raw: &str) -> String {
    let b = raw.as_bytes();
    let part = |r: std::ops::Range<usize>| raw.get(r).filter(|s| s.bytes().all(|b| b.is_ascii_digit()));
    let sep = |at: [usize; 2], c: u8| at.iter().all(|i| b.get(*i) == Some(&c));
    let found = if sep([4, 7], b'-') {
        (part(0..4), part(5..7), part(8..10))
    } else if sep([2, 5], b'/') && raw.len() == 10 {
        (part(6..10), part(0..2), part(3..5))
    } else if raw.len() == 8 || b.get(14) == Some(&b'.') {
        (part(0..4), part(4..6), part(6..8))
    } else {
        return String::new();
    };
    let (Some(y), Some(m), Some(d)) = found else {
        return String::new();
    };
    let day = time::Month::try_from(m.parse::<u8>().unwrap_or(0))
        .ok()
        .and_then(|m| time::Date::from_calendar_date(y.parse().ok()?, m, d.parse().ok()?).ok());
    // 1980 et les dates d’usine à zéro ne disent rien de l’âge de la machine.
    if day.is_some_and(|d| d.year() >= 1995) {
        format!("{y}-{m}-{d}")
    } else {
        String::new()
    }
}

/// Disques fixes seulement : un lecteur réseau plein ne concerne pas le poste.
fn volumes(v: &Value) -> Vec<Value> {
    let mut out: Vec<Value> = v
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(name, row)| {
            let letter = name.trim_end_matches(':');
            if letter.len() != 1 || !letter.as_bytes()[0].is_ascii_alphabetic() || !row.is_object() {
                return None;
            }
            if !matches!(displayed(&row["DriveType"]).as_str(), "" | "3") {
                return None;
            }
            let size = count(&row["Size"]).filter(|n| *n > 0);
            let free = count(&row["FreeSpace"]).filter(|n| size.is_some_and(|s| *n <= s));
            Some(json!({"name":format!("{}:",letter.to_ascii_uppercase()),"size":size,"free":free}))
        })
        .collect();
    out.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    out.truncate(DRIVES);
    out
}

/// Pourquoi Windows attend un redémarrage. L’agent joint à ses raisons des chemins de ce poste :
/// seule la famille sort. Rien reçu reste inconnu, une liste vide dit qu’il n’attend rien.
fn pending(v: &Value) -> Option<Vec<&'static str>> {
    let mut found = Vec::new();
    for reason in v.as_array()? {
        let s = displayed(reason).to_lowercase();
        let family = if s.trim().is_empty() {
            continue;
        } else if s.contains("windows update") || s.contains("windowsupdate") {
            "Windows Update"
        } else if s.starts_with("cbs") || s.contains("component based") {
            "Composants Windows"
        } else if s.contains("rename") {
            "Fichiers à remplacer"
        } else {
            "Autre raison"
        };
        if !found.contains(&family) {
            found.push(family)
        }
    }
    Some(found)
}

/// Paquets en erreur annoncés par l’agent, « nom (=version) ». Seuls les noms sortent. Rien reçu ou
/// une ligne illisible reste inconnu : une liste vide dit qu’aucun paquet n’est en erreur.
fn failing(v: &Value) -> Option<Vec<String>> {
    let mut found: Vec<String> = Vec::new();
    for item in v.as_array()? {
        let raw = item.as_str()?.trim();
        let name = raw.split(|c: char| c.is_whitespace() || c == '(').next()?;
        if !(1..=255).contains(&name.len()) || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.+-".contains(&b)) {
            return None;
        }
        if !found.iter().any(|n| n.eq_ignore_ascii_case(name)) {
            found.push(name.to_owned())
        }
    }
    Some(found)
}

/// Une seule question au serveur, deux s’il refuse les colonnes détaillées.
pub(super) fn load(reader: &mut Reader<'_>) -> Data {
    let (mut status, mut content) = reader.fetch(&path(false))?;
    if matches!(status, 400 | 422) {
        (status, content) = reader.fetch(&path(true))?;
        reader.warnings.push(REFUSED.into());
    }
    let Reply { data, total, more } = decode(status, content)?;
    let rows = table(data, None)?.rows;
    if rows.len() < LIMIT && (rows.len() < total || more) {
        reader.warnings.push(format!(
            "Réponse partielle du serveur WAPT ({} lignes reçues). Les autres postes restent inconnus.",
            grouped(rows.len())
        ));
    }
    Ok(json!({"rows":rows}))
}

/// Les lignes brutes laissent la place à celles du parc affiché.
pub(crate) fn finish(hosts: &[Value], data: &mut Value) -> Result<(), String> {
    let found = attach(hosts, &data["rows"].take())?;
    let mut said = vec![displayed(&data["warning"])];
    let ambiguous = found["ambiguous"].as_u64().unwrap_or(0) as usize;
    if ambiguous > 0 {
        let s = if ambiguous > 1 { "s" } else { "" };
        said.push(format!(
            "{} fiche{s} sans UUID sûr, non rattachée{s}.",
            grouped(ambiguous)
        ));
    }
    if found["truncated"] == true {
        said.push(format!(
            "Relevé limité à {} fiches. Les autres postes restent inconnus.",
            grouped(LIMIT)
        ));
    }
    said.retain(|s| !s.is_empty());
    data["warning"] = json!(said.join(" "));
    data["extended"] = found;
    if let Some(o) = data.as_object_mut() {
        o.remove("rows");
    }
    Ok(())
}

/// Les paquets en erreur rejoignent les fiches du parc affiché, pour la cause d’un site. Ils partent
/// avec elles : `annoter` les retire de tout nouveau relevé.
pub(crate) fn remember(hosts: &mut [Value], rows: &Value) {
    let known: std::collections::HashMap<_, _> =
        rows.as_array().into_iter().flatten().filter_map(|r| Some((r["uuid"].as_str()?.to_lowercase(), &r["failing"]))).collect();
    for h in hosts {
        let list = h["uuid"].as_str().and_then(|id| known.get(&id.trim().to_lowercase())).filter(|v| v.is_array() && h["uuidIssue"].is_null());
        let list = list.map(|v| (*v).clone());
        let Some(row) = h.as_object_mut() else { continue };
        match list {
            Some(v) => row.insert("failing".into(), v),
            None => row.remove("failing"),
        };
    }
}

/// Une date d’usine, 1601 ou 1970, ne dit ni l’âge ni le dernier démarrage d’un poste.
fn plausible(s: String) -> String {
    let epoch = matches!(s.len(), 10 | 13) && s.bytes().all(|b| b.is_ascii_digit());
    let year = |r| s.get(r).and_then(|y: &str| y.parse::<u16>().ok());
    if epoch || year(0..4).or_else(|| year(6..10)).is_some_and(|y| y >= 1995) {
        s
    } else {
        String::new()
    }
}

fn line(row: &Value) -> Value {
    let name = value(row, "computer_name");
    let serial = value(row, "serialnr");
    let release = value(row, "host_info/os_release_name");
    let date = |key: &str| plausible(equipment::date(inventory_field(row, key)));
    let measured = [
        "host_metrics/updated_on",
        "last_inventory_on",
    ]
    .into_iter()
    .map(date)
    .find(|s| !s.is_empty())
    .unwrap_or_default();
    json!({
        "uuid":value(row,"uuid"),
        "name":if name.is_empty(){short(&value(row,"computer_fqdn")).to_owned()}else{name},
        "manufacturer":value(row,"manufacturer"),"model":value(row,"productname"),
        "serial":if real_serial(&serial){serial}else{String::new()},
        "kind":kind(&value(row,"computer_type")),
        "cpu":value(row,"host_info/cpu_name"),"arch":value(row,"os_architecture"),
        "memory":count(inventory_field(row,"host_metrics/physical_memory")).filter(|n|*n>0),
        "drives":volumes(inventory_field(row,"host_metrics/local_drives")),
        "boot":date("host_metrics/last_bootup_time"),
        "os":value(row,"os_name"),"osVersion":version(row),
        "osRelease":if release.len()<=12&&release.bytes().all(|b|b.is_ascii_alphanumeric()){release}else{String::new()},
        "osInstalled":date("host_info/installation_date"),"bios":bios(&value(row,"host_info/bios_date")),
        "pending":pending(inventory_field(row,"wapt_status/pending_reboot_reasons")),
        "failing":failing(inventory_field(row,"last_update_status/errors")),
        "measured":measured
    })
}

/// Rattache la réponse au parc chargé. Un UUID absent, invalide ou partagé ne désigne personne :
/// la ligne est comptée, jamais attribuée au premier poste venu.
pub(crate) fn attach(hosts: &[Value], data: &Value) -> Data {
    let rows = data.as_array().ok_or(UNREADABLE)?;
    if rows.iter().any(|r| !r.is_object()) {
        return Err(UNREADABLE.into());
    }
    let id = |v: &Value| {
        let raw = v["uuid"].as_str().unwrap_or("").trim();
        identity::issue(raw).is_none().then(|| identity::key(raw))
    };
    let tally = |list: &[Value]| {
        let mut seen: HashMap<String, usize> = HashMap::new();
        for key in list.iter().filter_map(id) {
            *seen.entry(key).or_default() += 1
        }
        seen
    };
    let (fleet, answer) = (tally(hosts), tally(rows));
    let once = |seen: &HashMap<String, usize>, key: &str| seen.get(key) == Some(&1);
    let mut kept = Vec::new();
    let mut ambiguous = 0;
    for row in rows.iter().take(LIMIT) {
        match id(row) {
            Some(key) if once(&fleet, &key) && once(&answer, &key) => {
                let mut row = line(row);
                row["uuid"] = json!(key);
                kept.push(row)
            }
            // Un poste apparu depuis le relevé n’est pas une ambiguïté.
            Some(key) if !fleet.contains_key(&key) => (),
            _ => ambiguous += 1,
        }
    }
    Ok(json!({"matched":kept.len(),"missing":hosts.len()-kept.len(),"ambiguous":ambiguous,
        "truncated":rows.len()>=LIMIT,"rows":kept}))
}

#[cfg(test)]
mod tests {
    use super::*;
    const A: &str = "11111111-2222-3333-4444-555555555555";
    const B: &str = "AAAAAAAA-2222-3333-4444-555555555555";

    fn one(extra: Value) -> Value {
        let mut row = json!({"uuid":A});
        row.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        attach(&[json!({"uuid":A})], &json!([row])).unwrap()["rows"][0].take()
    }

    #[test]
    fn paquets_en_erreur_gardes_avec_les_fiches() {
        let id = |n: u8| format!("00000000-0000-4000-8000-00000000000{n}");
        let mut hosts = vec![json!({"uuid":id(1).to_uppercase()}), json!({"uuid":id(2),"failing":["ancien"]}), json!({"uuid":id(3),"uuidIssue":"partagé"}), json!({})];
        remember(&mut hosts, &json!([{"uuid":id(1),"failing":["exemple-kit"]},{"uuid":id(2),"failing":null},{"uuid":id(3),"failing":["exemple-kit"]}]));
        assert_eq!(hosts[0]["failing"], json!(["exemple-kit"]));
        // Ni une liste ancienne, ni celle d’une identité douteuse.
        assert!(hosts[1..].iter().all(|h| h.get("failing").is_none()));
    }
    #[test]
    fn une_fiche_complete_se_lit_a_plat_ou_imbriquee() {
        let flat = json!({"computer_name":"PC-01","manufacturer":"Exemple","productname":"Modèle X","serialnr":"SN-12345",
            "computer_type":"Notebook","os_name":"Windows 11 Pro","os_version":"10.0.22631","os_architecture":"x64",
            "host_info/cpu_name":"Processeur 8 cœurs","host_info/windows_version_full":"10.0.22631.4460",
            "host_info/os_release_name":"23H2","host_info/installation_date":"2024-01-02T10:00:00",
            "host_info/bios_date":"05/21/2023","host_metrics/physical_memory":"8432123904",
            "host_metrics/local_drives":{"D:":{"Size":50,"FreeSpace":60},"C":{"Size":"107374182400","FreeSpace":10737418240u64,"DriveType":"3"},"Z:":{"Size":9,"FreeSpace":1,"DriveType":4}},
            "host_metrics/last_bootup_time":"2026-12-01T08:00:00","host_metrics/updated_on":"2026-12-30T09:00:00","last_inventory_on":"2026-12-29T09:00:00",
            "wapt_status/pending_reboot_reasons":["Windows Update: 1","File renames: C:\\Temp\\essai.tmp"]});
        let mut nested = json!({"host_info":{},"host_metrics":{},"wapt_status":{}});
        for (key, v) in flat.as_object().unwrap() {
            match key.split_once('/') {
                Some((group, field)) => nested[group][field] = v.clone(),
                None => nested[key] = v.clone(),
            }
        }
        for row in [flat, nested] {
            assert_eq!(one(row), json!({"uuid":A,"name":"PC-01","manufacturer":"Exemple","model":"Modèle X","serial":"SN-12345",
                "kind":"portable","cpu":"Processeur 8 cœurs","arch":"x64","memory":8432123904u64,
                "drives":[{"name":"C:","size":107374182400u64,"free":10737418240u64},{"name":"D:","size":50,"free":null}],
                "boot":"2026-12-01T08:00:00","os":"Windows 11 Pro","osVersion":"10.0.22631.4460","osRelease":"23H2",
                "osInstalled":"2024-01-02T10:00:00","bios":"2023-05-21",
                "pending":["Windows Update","Fichiers à remplacer"],"failing":null,"measured":"2026-12-30T09:00:00"}));
        }
        let vide = one(json!({}));
        for (key, v) in vide.as_object().unwrap() {
            assert!(key == "uuid" || v == "" || v.is_null() || v == &json!([]), "{key}");
        }
    }
    #[test]
    fn une_valeur_douteuse_reste_absente() {
        for serial in ["", "0000000", "To Be Filled By O.E.M.", "Default string", "System Serial Number", "None", "N/A", "Not Specified", "0123456789", "XXXXXXXX", "....", "-", "Unknown"] {
            assert_eq!(one(json!({"serialnr":serial}))["serial"], "", "{serial}");
        }
        for serial in ["5CG1234XYZ", "VMware-56 4d 12", "PF0ABCDE", "1234"] {
            assert_eq!(one(json!({"serialnr":serial}))["serial"], serial);
        }
        for (raw, expected) in [
            ("2023-05-21", "2023-05-21"), ("2023-05-21T00:00:00", "2023-05-21"), ("20230521000000.000000+000", "2023-05-21"),
            ("20230521", "2023-05-21"), ("12/31/2019", "2019-12-31"), ("31/12/2019", ""), ("2023-02-30", ""), ("2023-13-01", ""),
            ("01/01/1980", ""), ("", ""), ("inconnue", ""), ("2023", ""), ("é/é/2023", ""), ("99999999", ""),
        ] {
            assert_eq!(bios(raw), expected, "{raw}");
        }
        // Une date d’usine rendrait un poste neuf « ancien » et « jamais redémarré ».
        for (raw, kept) in [
            ("2026-12-01T08:00:00", true), ("20261201080000.500000+060", true), ("01/12/2026 08:00", true), ("1700000000", true),
            ("1601-01-01T00:00:00", false), ("1970-01-01T01:00:00", false), ("19700101000000.000000+000", false), ("01/01/1970 01:00", false),
        ] {
            let r = one(json!({"host_metrics/last_bootup_time":raw,"host_info/installation_date":raw}));
            let expected = if kept { raw } else { "" };
            assert_eq!((&r["boot"], &r["osInstalled"]), (&json!(expected), &json!(expected)), "{raw}");
        }
        for (full, short, expected) in [
            ("10.0.22631.4460", "10.0.1", "10.0.22631.4460"), ("10.0.22631", "10.0.19045", "10.0.19045"), ("", "10.0.19045", "10.0.19045"),
            ("10.0.x.1", "", ""), ("", "10", ""), ("", "10..1", ""),
        ] {
            let row = json!({"host_info/windows_version_full":full,"os_version":short});
            assert_eq!(one(row)["osVersion"], expected, "{full} {short}");
        }
        assert_eq!(one(json!({"host_info/os_release_name":"23H2 <b>"}))["osRelease"], "");
        for memory in [json!(-1), json!("abc"), json!(0), json!(null), json!([1])] {
            assert!(one(json!({"host_metrics/physical_memory":memory}))["memory"].is_null());
        }
        for (raw, expected) in [("Laptop", "portable"), ("Mini Tower", "fixe"), ("Rack Mount Chassis", "serveur"), ("Other", "")] {
            assert_eq!(one(json!({"computer_type":raw}))["kind"], expected);
        }
        assert_eq!(one(json!({"computer_name":"a\u{202e}b","computer_fqdn":"pc-9.exemple.test"}))["name"], "pc-9");
        assert_eq!(one(json!({"productname":"x".repeat(400)}))["model"].as_str().unwrap().len(), 200);
        let many: serde_json::Map<_, _> = (b'A'..=b'Z').map(|l| ((l as char).to_string(), json!({"Size":10}))).collect();
        assert_eq!(one(json!({"host_metrics/local_drives":many}))["drives"].as_array().unwrap().len(), DRIVES);
        for bad in [json!([1]), json!("C:"), json!({"C:":1,"CD":{"Size":1},"1":{"Size":1}})] {
            assert_eq!(one(json!({"host_metrics/local_drives":bad}))["drives"], json!([]));
        }
    }
    #[test]
    fn une_identite_partagee_n_est_attribuee_a_personne() {
        let hosts = [json!({"uuid":A}), json!({"uuid":B}), json!({"uuid":B.to_lowercase()}), json!({"uuid":""}), json!({"uuid":"cc-1"}), json!({"uuid":"dd-1"})];
        let answer = json!([{"uuid":format!(" {A} ")},{"uuid":B},{"uuid":"CC-1","productname":"X"},{"uuid":"dd-1"},{"uuid":"DD-1"},{"uuid":"nouveau"},{"uuid":null}]);
        let out = attach(&hosts, &answer).unwrap();
        let ids: Vec<_> = out["rows"].as_array().unwrap().iter().map(|r| r["uuid"].as_str().unwrap()).collect();
        assert_eq!(ids, [A, "cc-1"]);
        assert_eq!((&out["matched"], &out["missing"], &out["ambiguous"], &out["truncated"]), (&json!(2), &json!(4), &json!(4), &json!(false)));
        for bad in [json!({"error":"refus"}), json!([1]), json!(null)] {
            assert_eq!(attach(&hosts, &bad).unwrap_err(), UNREADABLE);
        }
    }
    #[test]
    fn les_deux_routes_ne_demandent_que_des_colonnes_connues() {
        let (full, simple) = (path(false), path(true));
        assert!(full.starts_with("/api/v1/hosts?limit=10000&no_default_columns=1&columns=uuid,"));
        assert_eq!(full.strip_prefix(simple.as_str()).unwrap(), format!(",{EXTRA}"));
        let known = format!(
            "{INVENTORY_COLUMNS},{INVENTORY_DETAIL},wapt_status/pending_reboot_reasons,last_update_status/errors"
        );
        let known: HashSet<_> = known.split(',').collect();
        let asked = full.split("columns=").last().unwrap();
        assert!(asked.split(',').all(|c| known.contains(c)), "{asked}");
        assert!(!asked.contains("user") && !asked.contains("profiles"));
    }
    #[test]
    fn un_paquet_en_erreur_garde_son_seul_nom() {
        for (raw, expected) in [
            (json!(null), json!(null)), (json!("demo-outil"), json!(null)), (json!({}), json!(null)), (json!([]), json!([])),
            (json!(["demo-outil (=2.0-1)", "demo-socle", "DEMO-outil(=1)"]), json!(["demo-outil", "demo-socle"])),
            // Une ligne illisible : la liste entière est inconnue, elle ne raccourcit pas en silence.
            (json!(["demo-outil", "C:\\secret"]), json!(null)), (json!([""]), json!(null)), (json!([3]), json!(null)),
        ] {
            assert_eq!(one(json!({"last_update_status/errors":raw}))["failing"], expected, "{raw}");
            assert_eq!(one(json!({"last_update_status":{"errors":raw}}))["failing"], expected, "{raw}");
        }
    }
    #[test]
    fn un_redemarrage_attendu_ne_montre_aucun_chemin() {
        for (raw, expected) in [
            (json!(null), json!(null)), (json!("Windows Update"), json!(null)), (json!({}), json!(null)), (json!(false), json!(null)),
            (json!([]), json!([])), (json!(["", null]), json!([])),
            (json!(["CBS Updates: RebootPending", "Windows Update: 2", "windows update: 3"]), json!(["Composants Windows", "Windows Update"])),
            (json!(["File renames: \\??\\C:\\Users\\demo\\x"]), json!(["Fichiers à remplacer"])), (json!(["C:\\secret"]), json!(["Autre raison"])),
        ] {
            assert_eq!(one(json!({"wapt_status/pending_reboot_reasons":raw}))["pending"], expected, "{raw}");
        }
    }
    /// Serveur simulé : chaque adresse demandée est notée.
    fn read(answers: &[(u16, Value)], hosts: &[Value]) -> (Data, Vec<String>) {
        let mut asked = Vec::new();
        let mut answers = answers.iter();
        let mut out = Queries::default().run(&json!({"op":"extended"}), |uri| {
            asked.push(uri.to_owned());
            let (status, body) = answers.next().expect("question de trop");
            Ok(json!({"http_status":status,"content":body}))
        });
        if let Ok(data) = &mut out {
            finish(hosts, data).unwrap()
        }
        (out, asked)
    }
    #[test]
    fn une_seule_question_et_un_repli_annonce() {
        let hosts = [json!({"uuid":A}), json!({"uuid":B})];
        let rows = json!({"success":true,"result":[{"uuid":A,"productname":"Modèle X"}]});
        let (out, asked) = read(&[(200, rows.clone())], &hosts);
        let out = out.unwrap();
        assert_eq!(asked, [path(false)]);
        assert_eq!((&out["warning"], &out["rows"], &out["extended"]["matched"], &out["extended"]["missing"]), (&json!(""), &json!(null), &json!(1), &json!(1)));
        for refus in [400, 422] {
            let (out, asked) = read(&[(refus, json!({"success":false})), (200, rows.clone())], &hosts);
            let out = out.unwrap();
            assert_eq!(asked, [path(false), path(true)]);
            assert_eq!(out["warning"], REFUSED);
            assert_eq!(out["extended"]["rows"][0]["model"], "Modèle X");
        }
        // Un droit refusé, une panne ou un second refus ne deviennent jamais un parc vide.
        for answers in [vec![(403, json!({}))], vec![(500, json!({}))], vec![(200, json!({"success":false,"error":"non"}))], vec![(400, json!({})), (400, json!({}))]] {
            let (out, asked) = read(&answers, &hosts);
            assert!(out.is_err(), "{answers:?}");
            assert_eq!(asked.len(), answers.len());
        }
        let partial = json!({"success":true,"total":9,"result":[{"uuid":A},{"uuid":""}]});
        let warning = displayed(&read(&[(200, partial)], &hosts).0.unwrap()["warning"]);
        assert!(warning.contains("Réponse partielle") && warning.contains("1 fiche sans UUID sûr"), "{warning}");
    }
    #[test]
    fn dix_mille_fiches_se_rattachent_toutes() {
        let hosts: Vec<_> = (0..LIMIT).map(|i| json!({"uuid":format!("poste-{i}")})).collect();
        let answer = json!(hosts.iter().map(|h| json!({"uuid":h["uuid"],"serialnr":"AB12","host_metrics/local_drives":{"C:":{"Size":100,"FreeSpace":5}}})).collect::<Vec<_>>());
        let out = attach(&hosts, &answer).unwrap();
        assert_eq!((&out["matched"], &out["truncated"]), (&json!(LIMIT), &json!(true)));
    }
}
