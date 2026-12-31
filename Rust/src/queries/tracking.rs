//! WAPT 2.6.1, server.py host_data → model.py HostPackagesStatus.
//! Les sorties d'installation et d'audit sont des textes libres de scripts.
//! La fiche ordinaire les ignore. Sur demande, ne garder que les formes reconnues,
//! sans commande, paramètres, chemin, URL, nom d'utilisateur ou texte arbitraire.
use super::{decode, encoded, equipment::date, sensitive, table, Data, Reader};
use serde_json::{json, Value};

const PACKAGES: usize = 2048;
const OUTPUT_BYTES: usize = 64 * 1024;
const MAX_INPUT: usize = 128 * 1024;
const MAX_LINES: usize = 40;
const MAX_LINE: usize = 220;

pub(super) fn valid_name(s: &str) -> bool {
    crate::deploy::valid_package(s) && !sensitive(s)
}

pub(super) fn version(s: &str) -> bool {
    s.len() <= 64
        && s.as_bytes().first().is_some_and(u8::is_ascii_digit)
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".-+_".contains(&c))
        && !sensitive(s)
}

fn state(s: &str) -> String {
    let v = s.to_ascii_uppercase();
    match v.as_str() {
        "INIT" | "DOWNLOAD" | "PENDING" | "RUNNING" | "INSTALLING" | "UPGRADING" | "REMOVING"
        | "OK" | "WARNING" | "ERROR" | "UNKNOWN" | "RETRY" | "CANCELED" | "CANCELLED" => v,
        _ => String::new(),
    }
}

// Les libellés lisibles peuvent omettre le préfixe du paquet et les tirets
// (par exemple « 7-Zip » pour « tis-7zip »). Le nom reste un témoin obligatoire.
fn product(text: &str, name: &str) -> bool {
    if name.is_empty()
        || text.is_empty()
        || !text
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b" ._-+".contains(&c))
    {
        return false;
    }
    let compact = |s: &str| s.replace([' ', '-'], "").to_ascii_lowercase();
    let label = compact(text);
    !label.is_empty()
        && (label == compact(name)
            || name
                .split_once('-')
                .is_some_and(|(_, suffix)| label == compact(suffix)))
}

fn known(line: &str, name: &str, release: &str, audit: bool) -> bool {
    if line.len() > MAX_LINE || line.chars().any(char::is_control) || sensitive(line) {
        return false;
    }
    let lower = line.to_lowercase();
    let msg = lower.trim_end_matches('.').trim_end();
    let msg = ["info: ", "error: ", "warning: ", "erreur : ", "erreur: "]
        .into_iter()
        .find_map(|s| msg.strip_prefix(s))
        .unwrap_or(msg);
    if audit {
        let verdict = msg
            .strip_prefix("audit: ")
            .or_else(|| msg.strip_prefix("audit : "))
            .or_else(|| msg.strip_prefix("audit "))
            .unwrap_or(msg);
        if matches!(
            verdict,
            "ok" | "warning"
                | "error"
                | "failed"
                | "success"
                | "passed"
                | "succeeded"
                | "successful"
                | "erreur"
                | "avertissement"
                | "réussi"
                | "échec"
                | "conforme"
                | "non conforme"
                | "not installed"
                | "non installé"
                | "version mismatch"
        ) {
            return true;
        }
        for prefix in ["auditing package ", "auditing ", "audit de ", "checking "] {
            if let Some(label) = msg.strip_prefix(prefix) {
                return product(label, name);
            }
        }
        for suffix in [
            " not installed",
            " is installed",
            " is not installed",
            " non installé",
        ] {
            if msg
                .strip_suffix(suffix)
                .is_some_and(|label| product(label, name))
            {
                return true;
            }
        }
    }
    if matches!(
        msg,
        "ok" | "error"
            | "warning"
            | "success"
            | "failed"
            | "done"
            | "cancelled"
            | "installation successful"
            | "installation succeeded"
            | "installation complete"
            | "installation completed"
            | "installation failed"
            | "install failed"
            | "installation réussie"
            | "installation terminée"
            | "échec de l'installation"
            | "access denied"
            | "access is denied"
            | "accès refusé"
            | "file not found"
            | "reboot required"
            | "restart required"
            | "redémarrage nécessaire"
            | "already installed"
            | "déjà installé"
            | "timeout"
            | "disk full"
            | "disque plein"
    ) {
        return true;
    }
    for prefix in [
        "return code",
        "exit code",
        "code retour",
        "code de retour",
        "msi error",
        "error",
        "erreur",
    ] {
        if let Some(code) = msg
            .strip_prefix(prefix)
            .and_then(|s| s.strip_prefix([' ', ':']))
        {
            let code = code.trim().trim_start_matches(':').trim_start();
            if code.len() <= 5
                && code.bytes().all(|c| c.is_ascii_digit())
                && code.parse::<u16>().is_ok()
            {
                return true;
            }
        }
    }
    for prefix in [
        "installing package ",
        "installing ",
        "upgrading ",
        "uninstalling ",
        "downloading ",
        "installation de ",
    ] {
        if let Some(rest) = msg.strip_prefix(prefix) {
            let label = if release.is_empty() {
                rest
            } else {
                rest.strip_suffix(&release.to_ascii_lowercase())
                    .and_then(|s| s.strip_suffix(' '))
                    .map(|s| s.strip_suffix(" version").unwrap_or(s))
                    .unwrap_or(rest)
            };
            return product(label, name);
        }
    }
    [
        " already installed",
        " already installed, skipping msi install",
        " already installed, skipping exe install",
        " installé",
        " installé avec succès",
    ]
    .into_iter()
    .any(|suffix| msg.strip_suffix(suffix).is_some_and(|s| product(s, name)))
}

/// Le budget est partagé entre tous les paquets (ou tâches) d'un même relevé.
/// On lit la fin du journal pour préserver l'erreur finale. Une ligne coupée
/// à la limite du tampon n'est jamais présentée comme une ligne complète.
pub(super) fn output(raw: &str, name: &str, release: &str, budget: &mut usize) -> Option<Value> {
    extract(raw, name, release, budget, false)
}

fn extract(raw: &str, name: &str, release: &str, budget: &mut usize, audit: bool) -> Option<Value> {
    if *budget == 0 || raw.is_empty() {
        return None;
    }
    let mut truncated = raw.len() > MAX_INPUT;
    let input = if truncated {
        let start = raw.len() - MAX_INPUT;
        let offset = raw.as_bytes()[start..].iter().position(|&b| b == b'\n')?;
        &raw[start + offset + 1..]
    } else {
        raw
    };
    let mut lines = Vec::new();
    let mut omitted = 0;
    for line in input.lines().rev() {
        let line = line.trim_matches([' ', '\t']);
        if line.is_empty() {
            continue;
        }
        if lines.len() == MAX_LINES {
            truncated = true;
            break;
        }
        if !known(line, name, release, audit) {
            omitted += 1;
            continue;
        }
        if *budget < line.len() {
            truncated = true;
            break;
        }
        *budget -= line.len();
        lines.push(line);
    }
    lines.reverse();
    (!lines.is_empty()).then(|| json!({"lines":lines,"omitted":omitted,"truncated":truncated}))
}

fn field<'a>(row: &'a Value, keys: &[&str]) -> &'a str {
    keys.iter()
        .find_map(|&k| {
            row[k]
                .as_str()
                .filter(|s| s.len() <= 255)
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
        .unwrap_or("")
}

fn check_host(row: &Value, uid: &str) -> Result<(), String> {
    let host = &row["host"];
    for witness in [
        &row["host_id"],
        &row["host_uuid"],
        if host.is_object() {
            &host["uuid"]
        } else {
            host
        },
        &row["host.uuid"],
    ] {
        if !witness.is_null()
            && !witness
                .as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case(uid))
        {
            return Err("Journal WAPT d’un autre poste. Actualisez le parc.".into());
        }
    }
    Ok(())
}

pub(super) fn load(reader: &mut Reader<'_>, uid: &str) -> Data {
    let uri = format!(
        "/api/v1/host_data?uuid={}&field=installed_packages",
        encoded(uid)
    );
    let (status, content) = reader.fetch(&uri)?;
    let reply = decode(status, content)?;
    check_host(&reply.data, uid)?;
    let rows = table(reply.data, Some("installed_packages"))?.rows;
    let mut partial = reply.more || reply.total > rows.len() || rows.len() > PACKAGES;
    let mut packages = Vec::new();
    let mut audits = Vec::new();
    let mut budget = OUTPUT_BYTES;
    for mut row in rows.into_iter().take(PACKAGES) {
        check_host(&row, uid)?;
        let name = field(&row, &["package", "package_name", "name"]);
        if !valid_name(name) {
            partial = true;
            continue;
        }
        let release = field(&row, &["version", "package_version", "installed_version"]);
        let release = if version(release) { release } else { "" };
        let status = state(field(&row, &["install_status", "package_status", "status"]));
        let audit = state(field(&row, &["last_audit_status", "audit_status"]));
        let installed = date(&Value::from(field(
            &row,
            &["install_date", "install_date_on"],
        )));
        let mut item =
            json!({"name":name,"version":release,"status":status,"date":installed,"audit":audit});
        if let Some(raw) = row["install_output"].as_str() {
            // La cause se lit dans le journal entier, avant filtrage. Seule sa clé sort.
            if status == "ERROR" {
                item["cause"] = super::causes::cause(raw).unwrap_or(Value::Null);
            }
            if let Some(out) = output(raw, name, release, &mut budget) {
                item["installOutput"] = out;
            } else if !raw.is_empty() && (budget < MAX_LINE || raw.len() > MAX_INPUT) {
                partial = true;
            }
        }
        let audited = date(&Value::from(field(&row, &["last_audit_on"])));
        if !audited.is_empty() {
            item["auditDate"] = json!(audited);
        }
        if row["last_audit_output"].is_string() {
            audits.push((packages.len(), row["last_audit_output"].take()));
        }
        packages.push(item);
    }
    // Servir les journaux d’installation en premier. L’audit utilise le
    // solde du même budget, sans nouvelle lecture ni jointure par le nom.
    for (index, value) in audits {
        let item = &mut packages[index];
        let raw = value.as_str().unwrap_or_default();
        let name = item["name"].as_str().unwrap_or_default();
        let release = item["version"].as_str().unwrap_or_default();
        if let Some(out) = extract(raw, name, release, &mut budget, true) {
            item["auditOutput"] = out;
        } else if !raw.is_empty() && (budget < MAX_LINE || raw.len() > MAX_INPUT) {
            partial = true;
        }
    }
    if partial {
        reader.warnings.push(
            "Relevé de déploiement partiel. Certains paquets ou extraits sont absents.".into(),
        );
    }
    Ok(json!({"uuid":uid,"packages":packages}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::queries::{Queries, EXPIRED};

    const PRIVATE: &str = "Ne-doit-pas-sortir";

    fn response(rows: Value) -> Data {
        Ok(json!({"http_status":200,"content":{"result":rows,"msg":PRIVATE}}))
    }

    fn session() -> Queries {
        let mut q = Queries::default();
        q.run(&json!({"op":"connect"}), |_| {
            response(json!([
                {"uuid":"pc:1","computer_name":"PC1"},
                {"uuid":"aaa","computer_name":"PC2"},
                {"uuid":"AAA","computer_name":"PC3"}
            ]))
        })
        .unwrap();
        q
    }

    #[test]
    fn tracking_requires_known_unambiguous_host_and_expires() {
        let mut q = session();
        for uid in ["aaa", "unknown", "pc:1&field=host_info", ""] {
            for op in ["tracking", "tasks"] {
                assert!(q.run(&json!({"op":op,"uuid":uid}), |_| panic!()).is_err());
            }
        }
        let task = json!({"op":"tracking","uuid":"pc:1"});
        for fixture in [
            json!([{"host":"other","package":"p","install_output":"OK"}]),
            json!([{"host_id":"other","package":"p","install_output":"OK"}]),
            json!({"host_uuid":"other","installed_packages":[]}),
            json!([{"host":{"uuid":"other"},"package":"p"}]),
        ] {
            assert!(q.run(&task, |_| response(fixture.clone())).is_err());
        }
        assert!(!q
            .run(&task, |_| Err(PRIVATE.into()))
            .unwrap_err()
            .contains(PRIVATE));
        assert_eq!(
            q.run(&task, |_| Ok(json!({"http_status":401,"content":PRIVATE})))
                .unwrap_err(),
            EXPIRED
        );
        assert_eq!(q.run(&task, |_| panic!()).unwrap_err(), EXPIRED);
    }

    #[test]
    fn only_tracking_exposes_recognized_lines() {
        let mut q = session();
        let package = json!({
            "host_uuid":"pc:1", "package":"tis-7zip", "version":"9.38.0-1",
            "install_status":"OK","last_audit_status":"WARNING","install_date":"2026-03-01T04:05:06",
            "install_params":PRIVATE,"last_audit_on":"2026-03-02T10:20:30","command":PRIVATE,
            "last_audit_output":format!("Auditing 7-Zip\nAudit: WARNING\n{PRIVATE}\nAudit: {PRIVATE}\nhttps://invalid.example/path\ndisk full"),
            "install_output":format!("Installing 7-Zip 9.38.0-1\r\n7-Zip already installed, skipping msi install\n{PRIVATE}\npassword={PRIVATE}\nhttps://invalid.example/path\nuser@example.invalid\n<script>\ncmd /c echo OK\nExit code: 3010\n")
        });
        let mut query = |op| {
            q.run(&json!({"op":op,"uuid":"PC:1"}), |uri| {
                assert_eq!(
                    uri,
                    "/api/v1/host_data?uuid=PC%3A1&field=installed_packages"
                );
                response(json!({"installed_packages":[package]}))
            })
            .unwrap()
        };
        let plain = query("host");
        let mut tracked = query("tracking");
        assert!(!tracked.to_string().contains(PRIVATE));
        let item = tracked["packages"][0].as_object_mut().unwrap();
        assert_eq!(item.remove("auditDate").unwrap(), "2026-03-02T10:20:30");
        assert_eq!(
            item.remove("auditOutput").unwrap(),
            json!({"lines":["Auditing 7-Zip","Audit: WARNING","disk full"],"omitted":3,"truncated":false})
        );
        assert_eq!(
            tracked["packages"][0]
                .as_object_mut()
                .unwrap()
                .remove("installOutput")
                .unwrap(),
            json!({"lines":["Installing 7-Zip 9.38.0-1","7-Zip already installed, skipping msi install","Exit code: 3010"],"omitted":6,"truncated":false})
        );
        assert_eq!(tracked, plain);
        assert!(
            !plain.to_string().contains("installOutput")
                && !plain.to_string().contains("auditOutput")
        );
    }

    #[test]
    fn audit_uses_its_own_row_and_remaining_budget() {
        let mut queries = session();
        let mut calls = 0;
        let tracked = queries.run(&json!({"op":"tracking","uuid":"pc:1"}), |_| {
            calls += 1;
            response(json!([
                {"package":"demo-app","version":"1","last_audit_output":"Audit OK\nchecking unrelated\ncmd /c echo ok"},
                {"package":"demo-app","version":"2","last_audit_output":"Audit de app\nNon conforme"},
                {"package":"demo-app","version":"3","last_audit_on":PRIVATE,"last_audit_output":["Audit OK"]},
                {"package":"demo-app","version":"4","last_audit_output":format!("Audit: {PRIVATE}\nChecking {PRIVATE}")}
            ]))
        }).unwrap();
        assert_eq!(calls, 1);
        assert_eq!(
            tracked["packages"][0]["auditOutput"]["lines"],
            json!(["Audit OK"])
        );
        assert_eq!(
            tracked["packages"][1]["auditOutput"]["lines"],
            json!(["Audit de app", "Non conforme"])
        );
        for i in [2, 3] {
            assert!(tracked["packages"][i].get("auditOutput").is_none());
            assert!(tracked["packages"][i].get("auditDate").is_none());
        }
        assert!(!tracked.to_string().contains(PRIVATE));
        let mut budget = 10;
        assert!(output("Audit OK", "", "", &mut budget).is_none());
        assert!(output("OK", "", "", &mut budget).is_some());
        assert_eq!(
            extract("Audit OK\nAudit OK", "", "", &mut budget, true).unwrap()["truncated"],
            true
        );
        assert_eq!(budget, 0);
    }

    #[test]
    fn rejects_unrecognized_text_and_malformed_fields() {
        let mut q = session();
        let response = q.run(&json!({"op":"tracking","uuid":"pc:1"}), |_| response(json!({
            "has_more":true,
            "rows":[
                {"package_name":"demo","package_version":"1","install_date_on":"2026-10-12","install_status":"ERROR",
                 "install_output":format!("Installing {PRIVATE}\nerror: {PRIVATE}\nexit code: 123456\nAuthorization: Bearer {PRIVATE}\nOK\u{202e}")},
                {"package":"b","version":PRIVATE,"install_status":PRIVATE,"audit_status":PRIVATE,"install_date":PRIVATE,"install_output":["OK"]},
                {"package":"invalid/name","install_output":"OK"}
            ]
        }))).unwrap();
        assert_eq!(
            response["packages"],
            json!([
                {"name":"demo","version":"1","date":"2026-10-12","status":"ERROR","audit":"","cause":null},
                {"name":"b","version":"","date":"","status":"","audit":""}
            ])
        );
        assert_ne!(response["warning"], "");
        assert!(!response.to_string().contains(PRIVATE));
    }

    #[test]
    fn keeps_tail_whole_lines_only_with_shared_limits() {
        let mut budget = OUTPUT_BYTES;
        let raw = format!(
            "{}\n{}Installation failed",
            "é".repeat(MAX_INPUT),
            "OK\n".repeat(55)
        );
        let out = output(&raw, "", "", &mut budget).unwrap();
        assert_eq!(out["lines"].as_array().unwrap().len(), MAX_LINES);
        assert_eq!(out["lines"][MAX_LINES - 1], "Installation failed");
        assert_eq!(out["truncated"], true);
        let mut budget = 4;
        assert_eq!(
            output("OK", "", "", &mut budget).unwrap()["lines"],
            json!(["OK"])
        );
        assert_eq!(
            output("Done\nOK", "", "", &mut budget).unwrap()["truncated"],
            true
        );
        assert!(output("OK", "", "", &mut budget).is_none());
    }
}
