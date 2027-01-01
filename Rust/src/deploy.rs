//! Actions distantes signées par le client WAPT installé.
//!
//! Références Tranquil IT
//! - https://www.wapt.fr/fr/doc-2.6/wapt-changelog.html (2.6.1.17567)
//! - https://www.wapt.fr/fr/doc-2.7/wapt-command-line-interface.html
//!   §4.1.1 (-q UUID), §4.2.1 (list-hosts), §4.3.23 (trigger-action).
//!
//! L’hôte fournit l’inventaire et les deux chemins vérifiés localement. Il vérifie
//! le serveur et son certificat dans le profil avant la confirmation et l’envoi.
//! Le navigateur ne fournit ni binaire, ni destination, ni code à exécuter.

use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant, SystemTime};

const MIN_VERSION: [u32; 4] = [2, 6, 1, 17567];
const MAX_OUTPUT: u64 = 1024 * 1024;
const NO_MATCH: &str = "Le serveur ne confirme pas une seule fiche avec cet UUID et ce nom DNS. Aucune action envoyée à ce poste.";
const AUTH: &str =
    "Vérifiez la session WAPT, les ACL, les certificats et l’accès à la clé de signature.";
const RELAYED: &str = "Transmise à l’agent. Relisez la file du poste pour suivre la tâche.";
const NOT_RELAYED: &str = "Sans confirmation du serveur. Le poste n’est probablement pas relié. Relisez sa file avant de relancer.";
const NO_ACK: &str = "Réponse non concluante. Vérifiez le journal WAPT avant de relancer.";

// Les paramètres sont fixes. Aucune priorité forcée, suppression de trace,
// commande distante libre ou sélection globale n’est acceptée.
struct Action {
    op: &'static str,
    command: &'static str,
    label: &'static str,
    package: bool,
}
const ACTIONS: &[Action] = &[
    Action {
        op: "install",
        command: "trigger_install_packages",
        label: "Installer le paquet",
        package: true,
    },
    Action {
        op: "remove",
        command: "trigger_remove_packages",
        label: "Désinstaller le paquet",
        package: true,
    },
    Action {
        op: "auditPackage",
        command: "trigger_audit_packages",
        label: "Auditer le paquet",
        package: true,
    },
    Action {
        op: "audit",
        command: "trigger_host_audit",
        label: "Lancer un audit WAPT",
        package: false,
    },
    Action {
        op: "update",
        command: "trigger_host_update",
        label: "Actualiser l’index WAPT",
        package: false,
    },
    Action {
        op: "upgrade",
        command: "trigger_host_upgrade",
        label: "Appliquer les mises à niveau WAPT attendues",
        package: false,
    },
];

/// Actions connues, pour que chacune garde sa case dans les réglages.
#[cfg(test)]
pub(crate) fn known() -> impl Iterator<Item = &'static str> {
    ACTIONS.iter().map(|a| a.op)
}
/// Libellé d’une action connue, vide sinon.
pub(crate) fn label(op: &str) -> &'static str {
    ACTIONS.iter().find(|a| a.op == op).map_or("", |a| a.label)
}

struct Target {
    uuid: String,
    name: String,
    fqdn: String,
}

impl Target {
    fn json(&self) -> Value {
        json!({"uuid":self.uuid,"name":self.name,"fqdn":self.fqdn})
    }
}

/// Conserver cet objet côté Rust pendant la confirmation. Il ne se désérialise
/// pas depuis la page et sa consommation empêche de rejouer le même plan.
pub struct Plan {
    action: &'static Action,
    package: String,
    targets: Vec<Target>,
}

pub(crate) fn valid_uuid(s: &str) -> bool {
    let normalized = s.to_ascii_lowercase();
    let uid = normalized.strip_prefix("rnd-").unwrap_or(&normalized);
    uid.len() == 36
        && uid.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
        && uid != "00000000-0000-0000-0000-000000000000"
        && uid != "ffffffff-ffff-ffff-ffff-ffffffffffff"
}

/// Panier d’une campagne : de 1 à 12 noms distincts, sans version ni paramètre.
pub(crate) fn basket(names: &[&str]) -> Result<Vec<String>, String> {
    if !(1..=12).contains(&names.len()) {
        return Err("Choisissez entre 1 et 12 paquets dans le catalogue.".into());
    }
    let mut seen = std::collections::HashSet::new();
    names
        .iter()
        .map(|name| {
            if !valid_package(name) {
                return Err("Un nom de paquet sans version ni paramètre est requis.".into());
            }
            if !seen.insert(name.to_ascii_lowercase()) {
                return Err("Paquet répété dans le panier.".into());
            }
            Ok((*name).to_owned())
        })
        .collect()
}
/// Taille d’une campagne, contrôlée avant de calculer ses vagues.
pub(crate) fn pairs(hosts: usize, packages: usize) -> Result<(), String> {
    if hosts.saturating_mul(packages) > 120_000 {
        return Err("Scindez la simulation en lots de 120 000 couples poste et paquet maximum.".into());
    }
    Ok(())
}
pub(crate) fn valid_package(s: &str) -> bool {
    (1..=255).contains(&s.len())
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.+".contains(&b))
}

fn dns(s: &str) -> &str {
    s.strip_suffix('.').unwrap_or(s)
}

// Le nom court peut être saisi comme FQDN dans l'une ou l'autre des colonnes.
// Une fiche incohérente doit, elle aussi, signaler ses homonymes dans le parc.
pub(crate) fn collisions(hosts: &[Value]) -> HashSet<usize> {
    let mut duplicates = HashSet::new();
    let mut seen = HashMap::new();
    for (index, h) in hosts.iter().enumerate() {
        if h["uuidIssue"] == "shared" {
            duplicates.insert(index);
        }
        for key in ["name", "fqdn", "uuid"] {
            let uid = key == "uuid";
            let raw = h[key].as_str().unwrap_or_default().trim();
            let name = if uid {
                raw.trim_matches(['{', '}'])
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

/// Même contrôle pour les vagues et les demandes individuelles. Le nom
/// court ne suffit jamais à fabriquer une adresse de destination.
pub(crate) fn identity(host: &Value) -> Result<(&str, &str, &str), String> {
    let uuid = host["uuid"]
        .as_str()
        .filter(|_| !host["uuidIssue"].is_string())
        .filter(|s| valid_uuid(s))
        .ok_or("UUID WAPT absent ou invalide.")?;
    let fqdn = dns(host["fqdn"].as_str().unwrap_or_default());
    if !fqdn.contains('.') || crate::ops::resolve("", fqdn, "").0 != fqdn {
        return Err("Nom DNS complet absent ou invalide dans l’inventaire WAPT.".into());
    }
    let short = fqdn.split('.').next().unwrap_or("");
    let name = host["name"].as_str().unwrap_or_default();
    if !name.eq_ignore_ascii_case(short) && !name.eq_ignore_ascii_case(fqdn) {
        return Err("Le nom du poste ne correspond pas au nom DNS WAPT.".into());
    }
    Ok((uuid, name, fqdn))
}

pub fn plan(input: &Value, hosts: &[Value]) -> Result<Plan, String> {
    let op = input["op"].as_str().ok_or("Action WAPT absente.")?;
    let action = ACTIONS
        .iter()
        .find(|a| a.op == op)
        .ok_or("Action WAPT non autorisée.")?;
    let package = match input.get("package") {
        None | Some(Value::Null) => "",
        Some(v) => v.as_str().ok_or("Nom du paquet incorrect.")?,
    };
    if action.package && !valid_package(package) {
        return Err(
            "Indiquez un seul nom de paquet WAPT, sans paramètres ni numéro de version.".into(),
        );
    }
    if !action.package && !package.is_empty() {
        return Err("Cette action s’applique au poste entier. Retirez le paquet.".into());
    }
    let uuids = input["uuids"]
        .as_array()
        .filter(|v| !v.is_empty())
        .ok_or("Sélectionnez explicitement au moins un poste WAPT.")?;
    let mut index = HashMap::with_capacity(hosts.len());
    let ambiguous = collisions(hosts);
    for (i, h) in hosts.iter().enumerate() {
        if ambiguous.contains(&i) {
            continue;
        }
        if let Some(uid) = h["uuid"].as_str() {
            index
                .entry(uid.to_ascii_lowercase())
                .and_modify(|v| *v = None)
                .or_insert(Some(h));
        }
    }
    let mut selected = HashSet::new();
    let mut targets = Vec::new();
    for uid in uuids {
        let uid = uid
            .as_str()
            .filter(|s| valid_uuid(s))
            .ok_or("Un UUID WAPT complet est requis pour chaque poste.")?;
        let key = uid.to_ascii_lowercase();
        let host = index
            .get(&key)
            .copied()
            .flatten()
            .ok_or("UUID ou nom de poste absent ou ambigu dans le parc WAPT actuel.")?;
        if !selected.insert(key) {
            return Err("Un poste est sélectionné plusieurs fois.".into());
        }
        let (uuid, name, fqdn) = identity(host)?;
        // Garder la casse de la clé telle qu’enregistrée sur le serveur.
        targets.push(Target {
            uuid: uuid.to_owned(),
            name: name.into(),
            fqdn: fqdn.into(),
        });
    }
    Ok(Plan {
        action,
        package: package.into(),
        targets,
    })
}

fn parse_version(text: &str) -> Option<[u32; 4]> {
    text.split(|c: char| !c.is_ascii_digit() && c != '.')
        .find_map(|token| {
            let mut words = token.trim_matches('.').split('.');
            let parts = [
                words.next()?.parse().ok()?,
                words.next()?.parse().ok()?,
                words.next()?.parse().ok()?,
                words.next()?.parse().ok()?,
            ];
            (words.next().is_none() && parts[0] == 2).then_some(parts)
        })
}

fn describe(version: &str, help: &str) -> Value {
    let parsed = parse_version(version).or_else(|| parse_version(help));
    let version = parsed
        .map(|p| p.map(|x| x.to_string()).join("."))
        .unwrap_or_default();
    let commands = help
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .collect::<HashSet<_>>();
    let reason = if parsed.is_none() {
        "Version exacte de wapt-get non reconnue."
    } else if parsed < Some(MIN_VERSION) {
        "Les actions signées nécessitent wapt-get 2.6.1.17567 ou ultérieur."
    } else if !commands.contains("trigger-action") || !commands.contains("list-hosts") {
        "L’aide de wapt-get ne confirme pas la disponibilité de trigger-action et list-hosts."
    } else {
        ""
    };
    let seen = ["trigger-action", "list-hosts"].map(|c| json!({"name":c,"found":commands.contains(c)}));
    json!({"available":reason.is_empty(),"version":version,"reason":reason,"commands":seen,
        "actions":ACTIONS.iter().map(|a|a.op).collect::<Vec<_>>()})
}

fn stamp(file: &Path, expected: &str) -> Result<(u64, SystemTime), String> {
    if !file.is_absolute()
        || !file
            .file_name()
            .and_then(|x| x.to_str())
            .is_some_and(|x| x.eq_ignore_ascii_case(expected))
    {
        return Err(format!("Chemin local de {expected} incorrect."));
    }
    let metadata = file
        .metadata()
        .map_err(|_| format!("{expected} introuvable."))?;
    if !metadata.is_file() {
        return Err(format!("Fichier {expected} absent."));
    }
    Ok((
        metadata.len(),
        metadata
            .modified()
            .map_err(|_| format!("Impossible de vérifier {expected}."))?,
    ))
}

enum Failure {
    NotStarted,
    Interrupted,
}

/// Seuls les deux programmes statiques de `task_signature` peuvent utiliser cet appel :
/// lire une file, annuler une tâche par son numéro. Aucun paramètre de profil, argument optionnel ou interpréteur de commandes.
#[cfg(windows)]
pub(crate) fn invoke_task_signer(
    exe: &Path,
    program: &'static str,
    uuid: &str,
    task: Option<u64>,
    stop: &impl Fn() -> bool,
) -> Result<zeroize::Zeroizing<String>, String> {
    let refused = "Impossible de signer la lecture avec le client WAPT installé.";
    if stop() || !valid_uuid(uuid) {
        return Err(refused.into());
    }
    let before = stamp(exe, "waptpython.exe")?;
    let mut args = ["-I", "-S", "-B", "-c", program, uuid].map(OsString::from).to_vec();
    args.extend(task.map(|id| OsString::from(id.to_string())));
    let (ok, text) = invoke(exe, &args, Duration::from_secs(10), stop).map_err(|_| refused)?;
    let text = zeroize::Zeroizing::new(text);
    if !ok
        || stop()
        || text.is_empty()
        || text.len() > 128 * 1024
        || stamp(exe, "waptpython.exe").ok() != Some(before)
    {
        return Err(refused.into());
    }
    Ok(text)
}

/// Utiliser directement le client installé, sans interpréteur de commandes.
/// Le flux brut de la CLI et les détails des erreurs ne sont jamais renvoyés au navigateur.
fn invoke(
    exe: &Path,
    args: &[OsString],
    timeout: Duration,
    cancelled: &dyn Fn() -> bool,
) -> Result<(bool, String), Failure> {
    // Pendant un essai, un client fictif joue la commande sur le parc en mémoire.
    #[cfg(test)]
    if let Some(reponse) = crate::http::banc::commande(args, cancelled) {
        return reponse.ok_or(Failure::Interrupted);
    }
    let mut cmd = Command::new(exe);
    cmd.current_dir(exe.parent().ok_or(Failure::NotStarted)?)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    if cancelled() {
        return Err(Failure::NotStarted);
    }
    let mut child = cmd.spawn().map_err(|_| Failure::NotStarted)?;
    let (writer, reader) = mpsc::sync_channel(1);
    let output = child.stdout.take();
    let stream = thread::Builder::new().spawn(move || {
        if let Some(pipe) = output {
            let mut buf = Vec::new();
            if pipe.take(MAX_OUTPUT + 1).read_to_end(&mut buf).is_ok()
                && buf.len() as u64 <= MAX_OUTPUT
            {
                let _ = writer.try_send(buf);
            }
        }
    });
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let bytes = reader
                    .recv_timeout(Duration::from_secs(2))
                    .map_err(|_| Failure::Interrupted)?;
                return Ok((
                    status.success(),
                    String::from_utf8_lossy(&bytes).into_owned(),
                ));
            }
            Ok(None) if stream.is_ok() && started.elapsed() < timeout && !cancelled() => {
                thread::sleep(Duration::from_millis(45));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Failure::Interrupted);
            }
        }
    }
}

/// Test local uniquement. Aucune requête au serveur ni tentative d’authentification.
pub fn capabilities(exe: &Path) -> Result<Value, String> {
    stamp(exe, "wapt-get.exe")?;
    let inspect = |arg: &str| {
        invoke(exe, &[arg.into()], Duration::from_secs(12), &|| false)
            .map(|(_, data)| data)
            .map_err(|_| "Impossible de lire la version ou l’aide de wapt-get.")
    };
    let version = inspect("--version")?;
    let help = inspect("--help")?;
    Ok(describe(&version, &help))
}

fn parsed(text: &str) -> Option<Value> {
    let data = text.trim().trim_start_matches('\u{feff}').trim_start();
    serde_json::from_str(data).ok()
}

fn failed(obj: &Value) -> bool {
    obj.get("success").is_some_and(|s| s != true)
        || ["error", "errors", "error_code"]
            .iter()
            .any(|k| match obj.get(*k) {
                None | Some(Value::Null | Value::Bool(false)) => false,
                Some(Value::Array(a)) => !a.is_empty(),
                Some(Value::String(s)) => !s.is_empty(),
                Some(v) => v != 0,
            })
}

fn same_identity(target: &Target, uid: &Value, fqdn: &Value) -> bool {
    uid.as_str()
        .is_some_and(|s| s.eq_ignore_ascii_case(&target.uuid))
        && fqdn
            .as_str()
            .is_some_and(|s| dns(s).eq_ignore_ascii_case(&target.fqdn))
}

fn identity_matches(target: &Target, text: &str) -> bool {
    let Some(data) = parsed(text) else {
        return false;
    };
    let mut v = &data;
    let mut headers = None;
    // Refuser une recherche tronquée même si la première ligne est correcte.
    while let Some(obj) = v.as_object() {
        if failed(v)
            || ["total", "total_count", "recordsTotal", "total_records"]
                .iter()
                .any(|k| obj.get(*k).is_some_and(|val| val != 1 && val != "1"))
            || obj.get("has_more").is_some_and(|x| x != false)
            || obj.get("next").is_some_and(|x| !x.is_null() && x != "")
        {
            return false;
        }
        headers = obj
            .get("columns")
            .or_else(|| obj.get("headers"))
            .or(headers);
        let mut nested = ["result", "records", "rows", "data", "hosts", "items"]
            .iter()
            .filter_map(|k| obj.get(*k));
        let Some(next) = nested.next() else {
            return false;
        };
        if nested.next().is_some() {
            return false;
        }
        v = next;
    }
    let Some(rows) = v.as_array() else {
        return false;
    };
    let (keys, values) = match rows.as_slice() {
        [one] if one.is_object() => {
            return !failed(one) && same_identity(target, &one["uuid"], &one["computer_fqdn"])
        }
        [one] if headers.is_some() => (headers, one.as_array()),
        [head, one] if headers.is_none() => (Some(head), one.as_array()),
        _ => return false,
    };
    let (Some(keys), Some(values)) = (keys.and_then(Value::as_array), values) else {
        return false;
    };
    if keys.len() != values.len() || keys.iter().any(|k| !k.is_string()) {
        return false;
    }
    let col = |field: &str| {
        let mut positions = keys.iter().enumerate().filter(|(_, key)| *key == field);
        let (index, _) = positions.next()?;
        positions.next().is_none().then_some(&values[index])
    };
    match (col("uuid"), col("computer_fqdn")) {
        (Some(uid), Some(fqdn)) => same_identity(target, uid, fqdn),
        _ => false,
    }
}

fn receipt(target: &Target, ok: bool, body: &str) -> (&'static str, &'static str) {
    let Some(data) = parsed(body) else {
        return ("unknown", NO_ACK);
    };
    if failed(&data) {
        return ("failed", AUTH);
    }
    let result = &data["result"];
    if result == false {
        return ("failed", AUTH);
    }
    // WAPT 2.7 ne relit plus la réponse de l’agent : la liste est vide et seul `msg` dit
    // si la demande a été transmise à ce poste.
    if ok && data["success"] == true && result.as_array().is_some_and(Vec::is_empty) {
        match data["msg"].as_str().map(str::trim) {
            Some("Actions launched: 1") => return ("sent", RELAYED),
            Some("") => return ("unknown", NOT_RELAYED),
            _ => (),
        }
    }
    let result = match result.as_array() {
        Some(rows) if rows.len() == 1 => &rows[0],
        Some(_) => return ("unknown", NO_ACK),
        None => result,
    };
    if failed(result) || result == false {
        return ("failed", AUTH);
    }
    for row in [&data, result] {
        if row.get("skipped").is_some_and(|v| v != false && v != 0)
            || row.get("uuids").is_some_and(|v| {
                !v.as_array().is_some_and(|list| {
                    list.len() == 1
                        && list[0]
                            .as_str()
                            .is_some_and(|uid| uid.eq_ignore_ascii_case(&target.uuid))
                })
            })
        {
            return ("unknown", NO_ACK);
        }
        if row.get("uuid").is_some_and(|v| {
            !v.as_str()
                .is_some_and(|u| u.eq_ignore_ascii_case(&target.uuid))
        }) {
            return ("unknown", NO_ACK);
        }
    }
    if ok && data["success"] == true {
        (
            "sent",
            "Demande acceptée par WAPT. Vérifiez le résultat dans l’inventaire du poste.",
        )
    } else {
        ("unknown", NO_ACK)
    }
}

impl Plan {
    pub fn question(&self) -> String {
        let package = if self.package.is_empty() {
            String::new()
        } else {
            format!(" {}", self.package)
        };
        let total = self.targets.len();
        let sample = self
            .targets
            .iter()
            .take(5)
            .map(|h| h.fqdn.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let extra = if total > 5 {
            format!(" et {} autres", total - 5)
        } else {
            String::new()
        };
        format!("{}{package} sur {total} poste(s) ?\n{sample}{extra}\nLe client WAPT utilisera l’identité et le certificat de son profil local. L’arrêt du lot ne retire pas les demandes déjà envoyées.",self.action.label)
    }

    pub fn preview(&self) -> Value {
        json!({"op":self.action.op,"package":self.package,"count":self.targets.len(),
          "targets":self.targets.iter().map(Target::json).collect::<Vec<_>>(),"question":self.question()})
    }

    fn args(&self, config: &Path, target: &Target, write: bool) -> Vec<OsString> {
        let mut args: Vec<OsString> = if write {
            vec!["trigger-action".into(), self.action.command.into()]
        } else {
            vec![
                "list-hosts".into(),
                "--columns=uuid,computer_fqdn".into(),
                "--limit=2".into(),
            ]
        };
        if write && self.action.package {
            args.push(format!("packages={}", self.package).into())
        }
        // Même sélecteur UUID complet pour le contrôle puis la demande signée.
        // Aucun repli sur le nom de poste, les machines joignables ou un groupe.
        args.extend([
            OsString::from("--login_method=auto"),
            "--json".into(),
            "-c".into(),
            config.as_os_str().to_owned(),
            "-q".into(),
            target.uuid.clone().into(),
        ]);
        args
    }

    /// Appeler uniquement pour le plan confirmé par l’utilisateur depuis l’hôte.
    pub fn execute(
        self,
        exe: &Path,
        config: &Path,
        cancelled: impl Fn() -> bool,
        progress: impl FnMut(Value),
    ) -> Result<Value, String> {
        let client = stamp(exe, "wapt-get.exe")?;
        let profile = stamp(config, "waptconsole.ini")?;
        let cap = capabilities(exe)?;
        if cap["available"] != true {
            return Err(cap["reason"].as_str().unwrap_or(AUTH).into());
        }
        let run = |args: &[OsString]| {
            if stamp(exe, "wapt-get.exe").ok() != Some(client)
                || stamp(config, "waptconsole.ini").ok() != Some(profile)
            {
                return Err(Failure::NotStarted);
            }
            invoke(exe, args, Duration::from_secs(90), &cancelled)
        };
        Ok(self.dispatch(config, &cancelled, progress, run))
    }

    fn dispatch(
        &self,
        config: &Path,
        cancelled: &dyn Fn() -> bool,
        mut progress: impl FnMut(Value),
        mut run: impl FnMut(&[OsString]) -> Result<(bool, String), Failure>,
    ) -> Value {
        let total = self.targets.len();
        let mut rows = Vec::with_capacity(total);
        let (mut sent, mut errors, mut unknown) = (0, 0, 0);
        let mut stopped = false;
        for (i, target) in self.targets.iter().enumerate() {
            let mut row = target.json();
            let mut emitted = false;
            let (status, detail) = if stopped || cancelled() {
                ("skipped", "Aucune demande envoyée à ce poste.")
            } else {
                progress(
                    json!({"phase":"verify","status":format!("Vérification de {}",target.name),"done":i,"total":total,
                    "stats":format!("{i} / {total}"),"canStop":true,"lines":[]}),
                );
                match run(&self.args(config, target, false)) {
                    Ok((true, out)) if identity_matches(target, &out) => {
                        // Annoncer la tentative, sans présumer du démarrage
                        // du client, de l'acceptation ou de l'installation.
                        if !cancelled() {
                            progress(json!({"phase":"dispatch",
                                "status":format!("Tentative d’envoi via le client WAPT · {}",target.name),
                                "stats":format!("Poste {} / {total} · {sent} demande(s) acceptée(s)",i+1),
                                "done":i,"total":total,"canStop":true,"lines":[]}));
                        }
                        if cancelled() {
                            ("skipped", "Arrêt avant l’envoi.")
                        } else {
                            emitted = true;
                            crate::effects::sending();
                            match run(&self.args(config, target, true)) {
                                Ok((ok, body)) => receipt(target, ok, &body),
                                Err(Failure::NotStarted) => (
                                    "skipped",
                                    "Commande non lancée. Vérifiez le profil et l’agent.",
                                ),
                                Err(Failure::Interrupted) => ("unknown", NO_ACK),
                            }
                        }
                    }
                    _ if cancelled() => ("skipped", "Contrôle interrompu avant l’envoi."),
                    Ok((true, _)) => ("failed", NO_MATCH),
                    _ => ("failed", AUTH),
                }
            };
            row["emitted"] = json!(emitted);
            row["status"] = json!(status);
            row["detail"] = json!(detail);
            rows.push(row);
            match status {
                "sent" => sent += 1,
                "failed" => errors += 1,
                "unknown" => unknown += 1,
                _ => (),
            }
            stopped = status != "sent";
        }
        let skipped = total - sent - errors - unknown;
        let cancelled = cancelled();
        progress(
            json!({"phase":"summary","status":"Fin du traitement des demandes WAPT","done":total,
            "total":total,"stats":format!("{sent} acceptée(s) sur {total}"),"canStop":false,"lines":[]}),
        );
        json!({"op":self.action.op,"label":self.action.label,"package":self.package,"count":total,
            "sent":sent,"failed":errors,"unknown":unknown,"skipped":skipped,"cancelled":cancelled,"rows":rows,
            "message":format!("Demandes acceptées par WAPT · {sent}/{total}. Échecs · {errors}. Sans confirmation · {unknown}. Non envoyées · {skipped}. Contrôlez les résultats sur les postes.")})
    }
}

#[cfg(test)]
mod tests {
    //! Aucune invocation de wapt-get, même pour l’aide. La closure injectée est
    //! le seul transport employé. Adresses et identifiants sont fictifs.
    use super::*;
    use std::cell::Cell;

    const PROFILE: &str = r"C:\Profil Test\waptconsole.ini";
    const UID: &str = "A0000000-0000-4000-8000-000000000001";
    const HELP: &str = "Commands: list-hosts [options]\ntrigger-action <action> [args]";
    const PRIVATE: &str = "CHAMP-PRIVE-FICTIF";

    fn machine(n: usize) -> Value {
        json!({"uuid":format!("A0000000-0000-4000-8000-{n:012}"),
              "fqdn":format!("pc-{n}.example.invalid"),"name":format!("PC-{n}"),"notes":PRIVATE})
    }

    fn fixture(total: usize) -> Plan {
        let hosts = (1..=total).map(machine).collect::<Vec<_>>();
        let ids = hosts.iter().map(|h| h["uuid"].clone()).collect::<Vec<_>>();
        plan(
            &json!({"op":"install","uuids":ids,"package":"tis-7zip"}),
            &hosts,
        )
        .unwrap()
    }

    fn identity(i: usize) -> String {
        let h = machine(i);
        json!({"success":true,"result":[{"uuid":h["uuid"],"computer_fqdn":h["fqdn"],"note":PRIVATE}]}).to_string()
    }

    fn answer(i: usize) -> String {
        json!({"success":true,"result":{"uuid":machine(i)["uuid"]},"message":PRIVATE}).to_string()
    }

    #[test]
    fn version_and_both_cli_actions_required() {
        assert_eq!(describe("wapt-get 2.6.1.17567", HELP)["available"], true);
        assert_eq!(describe("2.7.0.19665", HELP)["available"], true);
        assert_eq!(
            describe("", "Version 2.6.1.17901 list-hosts trigger-action")["version"],
            "2.6.1.17901"
        );
        for (ver, help) in [
            ("2.6.1.17566", HELP),
            ("2.6.0.19999", HELP),
            ("2.6.1", HELP),
            ("", HELP),
            ("2.7.0.19665", "trigger-action"),
            ("2.7.0.19665", "trigger-action-help list-hosts"),
        ] {
            let cap = describe(ver, help);
            assert_eq!(cap["available"], false);
            assert!(!cap["reason"].as_str().unwrap().is_empty())
        }
    }

    #[test]
    fn exact_uuid_only() {
        for id in [
            "",
            "*",
            "PC-1",
            "localhost",
            "00000000-0000-0000-0000-000000000000",
            "ffffffff-ffff-ffff-ffff-ffffffffffff",
            "{A0000000-0000-4000-8000-000000000001}",
            "A0000000-0000-4000-8000-000000000001 --reachable",
            "--uuid=*",
            "A0000000-0000-4000-8000-00000000000?",
        ] {
            let mut h = machine(1);
            h["uuid"] = json!(id);
            assert!(plan(&json!({"op":"audit","uuids":[id]}), &[h]).is_err());
        }
        let mut h = machine(1);
        h["uuid"] = json!(format!("RND-{UID}"));
        let p = plan(
            &json!({"op":"audit","uuids":[format!("rnd-{}",UID.to_lowercase())]}),
            &[h],
        )
        .unwrap();
        assert_eq!(p.preview()["targets"][0]["uuid"], format!("RND-{UID}"));
    }

    #[test]
    fn refusal_of_ambiguous_or_mixed_scope_is_atomic() {
        for ids in [
            json!([]),
            json!(null),
            json!([UID, UID.to_lowercase()]),
            json!([UID, machine(2)["uuid"]]),
        ] {
            assert!(plan(&json!({"op":"update","uuids":ids}), &[machine(1)]).is_err())
        }
        let request = json!({"op":"update","uuids":[UID]});
        assert!(plan(&request, &[machine(1), machine(1)]).is_err());
        for v in [
            json!(null),
            json!("pc-2.example.invalid"),
            json!("pc-1.bad\nname"),
            json!("pc-1.*"),
        ] {
            let mut h = machine(1);
            h["fqdn"] = v;
            assert!(plan(&request, &[h]).is_err());
        }
    }

    #[test]
    fn require_fqdn_and_refuse_names_shared_outside_the_selection() {
        let request = json!({"op":"audit","uuids":[UID]});
        for (fqdn, name) in [
            ("pc-1", "pc-1"),
            ("192.0.2.1", "192"),
            ("0x7f.0.0.1", "0x7f"),
            ("192.0.2.1.", "192.0.2.1"),
        ] {
            let host = json!({"uuid":UID,"name":name,"fqdn":fqdn});
            assert!(plan(&request, &[host]).is_err());
        }
        let mut other = machine(2);
        other["fqdn"] = json!("PC-1.other.invalid");
        assert!(plan(&request, &[machine(1), other]).is_err());
    }

    #[test]
    fn no_arbitrary_arguments_or_package_lists() {
        for v in [
            "",
            "a,b",
            "p=1",
            "--force",
            "p;cmd",
            "p /i",
            "p\nq",
            "*",
            "../file",
            "https://example.invalid",
            "p(=1)",
        ] {
            assert!(plan(
                &json!({"op":"install","package":v,"uuids":[UID]}),
                &[machine(1)]
            )
            .is_err());
        }
        for op in [
            "trigger_host_shutdown",
            "upload",
            "shell",
            "upgrade",
            "audit",
            "update",
        ] {
            assert!(plan(
                &json!({"op":op,"package":"tis-7zip","uuids":[UID]}),
                &[machine(1)]
            )
            .is_err());
        }
    }

    #[test]
    fn six_documented_actions_with_exact_arguments() {
        for (op, action, package) in [
            ("install", "trigger_install_packages", "tis-7zip"),
            ("remove", "trigger_remove_packages", "tis-7zip"),
            ("auditPackage", "trigger_audit_packages", "tis-7zip"),
            ("audit", "trigger_host_audit", ""),
            ("update", "trigger_host_update", ""),
            ("upgrade", "trigger_host_upgrade", ""),
        ] {
            let request = json!({"op":op,"package":package,"uuids":[UID],"force":true,
                "password":PRIVATE,"args":"--reachable","target":"some-other-name"});
            let p = plan(&request, &[machine(1)]).unwrap();
            let args = p.args(Path::new(PROFILE), &p.targets[0], true);
            let actual = args.iter().map(|s| s.to_str().unwrap()).collect::<Vec<_>>();
            let mut expected = vec!["trigger-action", action];
            if !package.is_empty() {
                expected.push("packages=tis-7zip");
            }
            expected.extend(["--login_method=auto", "--json", "-c", PROFILE, "-q", UID]);
            assert_eq!(actual, expected);
            assert!(p.question().contains("pc-1.example.invalid"));
            assert!(!p.preview().to_string().contains(PRIVATE));
        }
    }

    #[test]
    fn single_record_or_unambiguous_table() {
        let p = fixture(1);
        let t = &p.targets[0];
        let uid = UID.to_lowercase();
        let name = "PC-1.EXAMPLE.INVALID.";
        for v in [
            json!([{"uuid":uid,"computer_fqdn":name}]),
            json!({"success":true,"result":{"total":1,"records":[{"uuid":uid,"computer_fqdn":name}]}}),
            json!({"data":[["uuid","computer_fqdn"],[uid,name]]}),
            json!({"columns":["computer_fqdn","uuid"],"rows":[[name,uid]]}),
        ] {
            assert!(identity_matches(t, &format!("\u{feff}{v}\r\n")));
        }
    }

    #[test]
    fn malformed_partial_or_inexact_search_never_triggers() {
        let p = fixture(2);
        let one = json!({"uuid":UID,"computer_fqdn":"pc-1.example.invalid"});
        for v in [
            json!({"success":false,"result":[one]}),
            json!({"success":true,"result":[one],"total":2}),
            json!({"result":[one],"has_more":true}),
            json!({"result":[one],"next":"2"}),
            json!({"result":[one],"data":[one]}),
            json!([one, one]),
            json!([]),
            json!([{"uuid":UID}]),
            json!([{"uuid":UID,"computer_fqdn":"pc-1.other.invalid"}]),
            json!([{"uuid":machine(2)["uuid"],"computer_fqdn":"pc-1.example.invalid"}]),
            json!([
                ["uuid", "uuid", "computer_fqdn"],
                [UID, UID, one["computer_fqdn"]]
            ]),
            json!([["uuid", "computer_fqdn"], [UID]]),
        ] {
            let mut calls = 0;
            let report = p.dispatch(
                Path::new(PROFILE),
                &|| false,
                |_| {},
                |args| {
                    calls += 1;
                    assert_eq!(args[0], "list-hosts");
                    Ok((true, v.to_string()))
                },
            );
            assert_eq!(calls, 1);
            assert_eq!(report["sent"], 0);
            assert_eq!(report["failed"], 1);
            assert_eq!(report["skipped"], 1);
        }
    }

    #[test]
    fn no_retry_on_timeout_or_refusal() {
        let p = fixture(3);
        for case in 0..5 {
            let mut calls = 0;
            let report = p.dispatch(
                Path::new(PROFILE),
                &|| false,
                |_| {},
                |args| {
                    calls += 1;
                    match calls {
                        1 => Ok((true, identity(1))),
                        2 => {
                            assert_eq!(args[0], "trigger-action");
                            match case {
                                0 => Err(Failure::Interrupted),
                                1 => Ok((
                                    false,
                                    json!({"success":false,"error":PRIVATE}).to_string(),
                                )),
                                2 => Ok((true, PRIVATE.into())),
                                3 => Ok((true, answer(2))),
                                _ => Ok((true, json!({"success":true,"result":[]}).to_string())),
                            }
                        }
                        _ => panic!("Exécution répétée"),
                    }
                },
            );
            assert_eq!(calls, 2);
            assert_eq!(
                report["rows"][0]["status"],
                if case == 1 { "failed" } else { "unknown" }
            );
            assert_eq!(report["skipped"], 2);
            assert!(!report.to_string().contains(PRIVATE));
        }
    }

    /// WAPT 2.7 rend toujours une liste vide. Le message seul distingue transmis et non relié.
    #[test]
    fn un_accuse_sans_ligne_se_lit_dans_le_message() {
        let p = fixture(1);
        let read = |body: Value| receipt(&p.targets[0], true, &body.to_string());
        assert_eq!(read(json!({"success":true,"result":[],"msg":"Actions launched: 1 "})), ("sent", RELAYED));
        assert_eq!(read(json!({"success":true,"result":[],"msg":""})), ("unknown", NOT_RELAYED));
        for body in [
            json!({"success":true,"result":[]}),
            json!({"success":true,"result":[],"msg":"Actions launched: 2"}),
            json!({"success":true,"result":[],"msg":"Skipped: 1"}),
        ] {
            assert_eq!(read(body.clone()), ("unknown", NO_ACK), "{body}");
        }
        assert_eq!(read(json!({"success":false,"result":[],"msg":"Actions launched: 1"})).0, "failed");
    }

    #[test]
    fn dispatch_progress_does_not_claim_acceptance_or_ignore_stop() {
        let p = fixture(2);
        let stop = Cell::new(false);
        let mut phases = Vec::new();
        let report = p.dispatch(
            Path::new(PROFILE),
            &|| stop.get(),
            |event| {
                phases.push(event["phase"].clone());
                if event["phase"] == "dispatch" {
                    assert_eq!(event["done"], 0);
                    assert!(event["status"].as_str().unwrap().contains("PC-1"));
                    assert!(event["stats"].as_str().unwrap().contains("0 demande"));
                    stop.set(true);
                }
            },
            |args| {
                assert_eq!(args[0], "list-hosts");
                Ok((true, identity(1)))
            },
        );
        assert_eq!(json!(phases), json!(["verify", "dispatch", "summary"]));
        assert_eq!(report["sent"], 0);
        assert_eq!(report["skipped"], 2);
    }

    #[test]
    fn cancellation_before_first_action() {
        let p = fixture(2);
        let report = p.dispatch(
            Path::new(PROFILE),
            &|| true,
            |_| {},
            |_| panic!("Commande malgré annulation"),
        );
        assert_eq!(report["cancelled"], true);
        assert_eq!(report["skipped"], 2);
    }

    #[test]
    fn cancellation_between_check_and_dispatch() {
        let p = fixture(2);
        let stop = Cell::new(false);
        let report = p.dispatch(
            Path::new(PROFILE),
            &|| stop.get(),
            |_| {},
            |args| {
                assert_eq!(args[0], "list-hosts");
                stop.set(true);
                Ok((true, identity(1)))
            },
        );
        assert_eq!(report["cancelled"], true);
        assert_eq!(report["skipped"], 2);
    }

    #[test]
    fn full_offline_fleet_2000() {
        let p = fixture(2000);
        let preview = p.preview();
        assert_eq!(preview["count"], 2000);
        assert_eq!(preview["targets"].as_array().unwrap().len(), 2000);
        let mut calls = 0usize;
        let mut updates = vec![];
        let report = p.dispatch(
            Path::new(PROFILE),
            &|| false,
            |v| updates.push(v),
            |args| {
                calls += 1;
                let id = calls.div_ceil(2);
                assert_eq!(
                    args.last().unwrap().to_str().unwrap(),
                    machine(id)["uuid"].as_str().unwrap()
                );
                if calls % 2 == 1 {
                    assert_eq!(args[0], "list-hosts");
                    assert_eq!(args[1], "--columns=uuid,computer_fqdn");
                    assert_eq!(args[2], "--limit=2");
                    Ok((true, identity(id)))
                } else {
                    assert_eq!(args[0], "trigger-action");
                    Ok((true, answer(id)))
                }
            },
        );
        assert_eq!(calls, 4000);
        assert_eq!(report["sent"], 2000);
        assert_eq!(report["skipped"], 0);
        assert_eq!(report["rows"][1999]["name"], "PC-2000");
        assert_eq!(updates.last().unwrap()["done"], 2000);
        assert!(!report.to_string().contains(PRIVATE));
        assert!(!json!(updates).to_string().contains(PRIVATE));
    }
}
