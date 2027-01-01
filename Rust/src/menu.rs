//! Menu de la console WAPT, sans interpréteur de commandes. Les tâches,
//! l'attente de fermeture et le cache de désinstallation relèvent du lanceur.
//! Ce module ne traite qu'un profil par invocation et n'exécute aucun plugin.
mod commands;
mod ini;
mod io;
#[cfg(test)]
mod tests;
use commands::Pack;
use ini::Ini;
use ring::digest::{digest, SHA256};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
type Result<T> = std::result::Result<T, String>;
const LIMIT: usize = 16 * 1024 * 1024;
const INVALID: &str = "Sauvegarde invalide ou destinée à un autre fichier INI.";
const CLOSED: &str = "Fermez la console WAPT avant la mise à jour du menu.";
const MISSING: &str = "Fichier INI introuvable. Ouvrez puis fermez la console WAPT.";
const MOVED: &str =
    "Le menu a changé depuis la comparaison. Comparez de nouveau avant de le remplacer.";
pub(crate) const VERSION: &str = "3.5-33";
static SERIAL: Mutex<()> = Mutex::new(());

fn same_path(value: &Value, p: &Path) -> bool {
    let (Some(a), Some(b)) = (value.as_str(), p.to_str()) else {
        return false;
    };
    if cfg!(windows) {
        a.to_lowercase() == b.to_lowercase()
    } else {
        a == b
    }
}
fn backup(path: &Path, ini: &Path, doc: &Ini) -> Result<Value> {
    let bytes = io::read(path, LIMIT * 3).map_err(|_| INVALID)?;
    let v: Value = serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes))
        .map_err(|_| INVALID)?;
    if !matches!(
        v["Format"].as_str(),
        Some("WAPTEXT-menu-v1" | "WAPTEXT-menu-v2")
    ) || !same_path(&v["IniPath"], ini)
        || !v["Apres"].is_string()
        || !v["Avant"]
            .as_str()
            .is_some_and(|s| s.len() <= LIMIT && !s.contains(['\0', '\r', '\n']))
        || !matches!(
            v["Mode"].as_str(),
            None | Some("key" | "section" | "existing")
        )
    {
        return Err(INVALID.into());
    }
    if v["Apres"] != doc.value() {
        return Err("Le menu a changé depuis cette sauvegarde. Restauration annulée.".into());
    }
    Ok(v)
}
fn prefix(ini: &Path) -> Result<String> {
    Ok(format!(
        "{}.menu-",
        ini.file_name().and_then(|n| n.to_str()).ok_or(INVALID)?
    ))
}
fn undo(ini: &Path, doc: &Ini, root: &Path) -> Option<Value> {
    // Seule la création d'une clé ou d'une section est annulée implicitement.
    // Les anciens outils nécessitent une restauration explicite.
    let prefix = prefix(ini).ok()?;
    let mut copies = std::fs::read_dir(ini.parent()?)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(&prefix) && n.ends_with(".json"))
        })
        .collect::<Vec<_>>();
    copies.sort_unstable();
    for file in copies.into_iter().rev() {
        let Ok(b) = backup(&file, ini, doc) else {
            continue;
        };
        if b["Operation"] == "Replace" && same_path(&b["PackRoot"], root) {
            return (matches!(b["Mode"].as_str(), Some("key" | "section")) && b["Avant"] == "")
                .then_some(b);
        }
    }
    None
}
fn restore(doc: &Ini, b: &Value) -> Result<Vec<u8>> {
    if let Some(mode @ ("key" | "section")) = b["Mode"].as_str() {
        if b["Avant"] != "" {
            return Err(INVALID.into());
        }
        return doc.undo_creation(mode, b["Padded"] == true);
    }
    doc.set(b["Avant"].as_str().ok_or(INVALID)?)
}

fn stamp(root: &Path, required: bool) -> Result<String> {
    let marker = root.join(".waptext-managed.json");
    let bytes = if io::exists(&marker)? {
        io::read(&marker, 4 * 1024 * 1024)?
    } else if required {
        return Err("Marqueur du pack installé absent. Réinstallez WAPTEXT.".into());
    } else {
        io::read(&root.join("wapt_tools.json"), 128 * 1024)?
    };
    let hash = digest(&SHA256, &bytes)
        .as_ref()
        .iter()
        .map(|x| format!("{x:02X}"))
        .collect::<String>();
    Ok(format!("{VERSION} {hash}"))
}
fn idle(message: &str, pending: bool) -> Value {
    json!({"message":message,"changed":false,"applied":false,"pending":pending,
        "added":0,"removed":0,"updated":0,"preserved":0,"conflicts":0,"backup":null})
}
fn operation(
    root: &Path,
    ini: &Path,
    mode: &str,
    copy: Option<&Path>,
    dir: &Path,
    live: bool,
    seen: Option<&str>,
) -> Result<Value> {
    if !matches!(mode, "sync" | "replace" | "remove" | "restore" | "audit")
        || copy.is_some() != (mode == "restore")
    {
        return Err("Opération ou choix de sauvegarde incorrect.".into());
    }
    let _guard = SERIAL.lock().map_err(|_| "Verrou du menu indisponible.")?;
    let deferred = matches!(mode, "sync" | "remove");
    let read_only = mode == "audit";
    if !root.is_absolute() || root.to_str().is_none() {
        return Err("Chemin du pack invalide.".into());
    }
    let mut busy = false;
    if live && !read_only {
        busy = io::busy()?
    }
    let _lock = if live && !read_only {
        io::folder(dir)?;
        Some(io::lock(&dir.join("menu.lock"))?)
    } else {
        None
    };
    let done = if live {
        dir.join("menu-version.txt")
    } else {
        dir.join(format!("{}version.txt", prefix(ini)?))
    };
    if mode == "remove" && io::exists(&done)? {
        io::read(&done, 4096)?;
        std::fs::remove_file(&done).map_err(|_| "Impossible de retirer le marqueur du profil.")?;
    }
    if !io::exists(ini)? {
        return match mode {
            "remove" => Ok(idle("Aucun menu à retirer.", false)),
            "sync" => Ok(idle(MISSING, true)),
            _ => Err(MISSING.into()),
        };
    }
    let managed = live
        && root
            .to_str()
            .is_some_and(|s| s.eq_ignore_ascii_case(r"C:\WXDEMOAPP\WAPTEXT"));
    let expected = if mode == "sync" {
        let token = stamp(root, managed)?;
        if io::exists(&done)? && io::read(&done, 4096)? == token.as_bytes() {
            return Ok(idle("Version déjà synchronisée dans ce profil.", false));
        }
        Some(token)
    } else {
        None
    };
    if busy {
        if deferred {
            return Ok(idle(CLOSED, true));
        }
        return Err(CLOSED.into());
    }
    let doc = Ini::parse(io::read(ini, LIMIT)?)?;
    if seen.is_some_and(|s| s != stamp_of(&doc.bytes)) {
        return Err(MOVED.into());
    }
    let mut result = idle("Menu déjà à jour.", false);
    let mut operation = "Replace";
    let next;
    let goal;
    if let Some(path) = copy {
        let b = backup(path, ini, &doc)?;
        operation = "Restore";
        next = restore(&doc, &b)?;
        goal = b["Avant"].as_str().ok_or(INVALID)?.to_string();
    } else {
        let pack = Pack::load(root, mode != "remove")?;
        if live
            && mode != "remove"
            && (!io::exists(&root.join("WAPTEXT.exe"))? || !root.join("WAPTEXT.exe").is_file())
        {
            return Err("WAPTEXT.exe est absent du dossier du pack.".into());
        }
        let current = pack.encoded();
        let stats = pack.filtered(doc.value());
        if read_only {
            let (_, matched, kept) = stats?;
            let active = current == doc.value();
            result["current"] = json!(active);
            result["installed"] = json!(matched);
            result["preserved"] = json!(kept);
            result["count"] = json!(matched + kept);
            result["message"] = json!(if active {
                "Menu WAPTEXT à jour.".into()
            } else {
                format!("{matched} commande(s) du pack et {kept} autre(s) entrée(s).")
            });
            return Ok(result);
        }
        if mode == "remove" {
            operation = "Remove";
            let (filtered, removed, kept) = stats?;
            result["removed"] = json!(removed);
            result["preserved"] = json!(kept);
            if removed == 0 {
                result["message"] = json!("Aucune commande WAPTEXT à retirer.");
                return Ok(result);
            }
            if let Some(b) = undo(ini, &doc, root) {
                next = restore(&doc, &b)?;
                goal = String::new();
            } else {
                goal = filtered;
                next = doc.set(&goal)?;
            }
        } else {
            goal = current;
            next = doc.set(&goal)?;
            if goal != doc.value() {
                result["added"] = json!(18);
                result["removed"] = stats.map_or(json!(-1), |(_, n, m)| json!(n + m));
            } else {
                result["preserved"] = json!(18)
            }
        }
    }
    if next != doc.bytes {
        let name = format!("{}{}.json", prefix(ini)?, io::suffix());
        let target = ini.with_file_name(name);
        let b = json!({"Format":"WAPTEXT-menu-v2","IniPath":ini,"Operation":operation,
            "PackRoot":root,"Avant":doc.value(),"Apres":goal,"Mode":doc.mode,"Padded":doc.padded});
        let data = serde_json::to_vec(&b).map_err(|_| INVALID)?;
        io::atomic(ini, &doc.bytes, &next, |tmp| {
            let checked = Ini::parse(io::read(tmp, LIMIT)?)?;
            if checked.value() != goal {
                return Err("Contrôle du fichier temporaire en échec.".into());
            }
            if let Some(token) = &expected {
                if &stamp(root, managed)? != token {
                    return Err("Le pack a changé pendant la préparation.".into());
                }
            }
            if live && io::busy()? {
                return Err(CLOSED.into());
            }
            io::create(&target, &data)
        })?;
        result["changed"] = json!(true);
        result["applied"] = json!(true);
        result["backup"] = json!(target);
        result["message"] = json!(format!(
            "Menu mis à jour. Sauvegarde enregistrée dans {}",
            target.display()
        ));
    }
    if let Some(token) = expected {
        io::save(&done, token.as_bytes())?
    }
    Ok(result)
}

/// Aperçu du remplacement et sauvegardes présentes. Rien n'est écrit ni verrouillé.
fn preview(root: &Path, ini: &Path) -> Result<Value> {
    if !io::exists(ini)? {
        return Err(MISSING.into());
    }
    let doc = Ini::parse(io::read(ini, LIMIT)?)?;
    let pack = Pack::load(root, true)?;
    let mut result = match pack.compare(doc.value()) {
        Ok(v) => v,
        // Un menu que la console ne sait pas lire est remplacé en entier.
        Err(reason) => json!({"unreadable":reason,"proposed":18}),
    };
    result["ini"] = json!(ini);
    result["target"] = json!(ini.with_file_name(format!("{}<date>.json", prefix(ini)?)));
    result["revision"] = json!(stamp_of(&doc.bytes));
    result["copies"] = copies(ini, &doc)?;
    Ok(result)
}
/// Une sauvegarde est restaurable si elle vise ce fichier et si le menu est
/// encore celui qu'elle a laissé. La raison contraire est donnée telle quelle.
fn copies(ini: &Path, doc: &Ini) -> Result<Value> {
    let prefix = prefix(ini)?;
    let mut files = std::fs::read_dir(ini.parent().ok_or(MISSING)?)
        .map_err(|_| "Dossier des sauvegardes illisible.")?
        .flatten()
        .filter_map(|e| Some((e.file_name().into_string().ok()?, e.path())))
        .filter(|(n, _)| n.starts_with(&prefix) && n.ends_with(".json"))
        .collect::<Vec<_>>();
    files.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    let total = files.len();
    files.truncate(20);
    let rows = files
        .into_iter()
        .map(|(name, path)| {
            let date = name.strip_prefix(&prefix).unwrap_or_default().get(..15);
            let mut row = json!({"name":name,"size":path.metadata().map(|m| m.len()).ok(),
                "date":date.unwrap_or_default()});
            match backup(&path, ini, doc) {
                Ok(b) => {
                    row["commands"] = json!(commands::count(b["Avant"].as_str().unwrap_or("?")));
                    row["usable"] = json!(true);
                }
                Err(reason) => row["reason"] = json!(reason),
            }
            row
        })
        .collect::<Vec<_>>();
    Ok(json!({"rows":rows,"total":total}))
}
fn stamp_of(bytes: &[u8]) -> String {
    let hash = digest(&SHA256, bytes);
    hash.as_ref().iter().map(|x| format!("{x:02x}")).collect()
}

/// Dossier des journaux et INI du profil Windows en cours.
fn profile() -> Result<(PathBuf, PathBuf)> {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or("Profil utilisateur manquant.")?;
    Ok((
        base.join("DEMO00-WaptExternalTools"),
        base.join("waptconsole").join("waptconsole.ini"),
    ))
}
/// Comparaison affichée avant le remplacement. Lecture seule.
#[allow(dead_code)]
pub fn preview_profile(root: &Path) -> Result<Value> {
    preview(root, &profile()?.1)
}
/// Remplacement confirmé après comparaison. Il ne vaut que pour le fichier comparé.
#[allow(dead_code)]
pub fn replace(root: &Path, revision: &str) -> Result<Value> {
    if revision.len() != 64 {
        return Err("Comparez les deux menus avant le remplacement.".into());
    }
    launch(root, "replace", None, Some(revision))
}
/// Point d'entrée de production. Le profil cible est toujours celui du
/// processus utilisateur. Les chemins de l'INI et des journaux restent locaux.
pub fn apply(root: &Path, mode: &str, backup: Option<&Path>) -> Result<Value> {
    launch(root, mode, backup, None)
}
fn launch(root: &Path, mode: &str, backup: Option<&Path>, seen: Option<&str>) -> Result<Value> {
    let (dir, ini) = profile()?;
    let outcome = operation(root, &ini, mode, backup, &dir, true, seen);
    if mode != "audit" && io::exists(&dir).unwrap_or(false) {
        let status = match &outcome {
            Ok(data) if data["pending"] == true => {
                "Menu différé. Attente du profil ou de la fermeture de WAPT.".to_string()
            }
            Ok(data) => format!(
                "Menu · {mode} OK. Ajouts {}, retraits {}, conservés {}.",
                data["added"], data["removed"], data["preserved"]
            ),
            Err(_) => "Opération de menu refusée. Vérifiez le profil et l’état de la console WAPT."
                .to_string(),
        };
        let _ = io::log(&dir, &status);
    }
    outcome
}
/// Entrée de recette sans consultation du profil Windows ni des processus.
/// Le marqueur de version de test est écrit à côté de la copie de l'INI.
#[cfg_attr(not(test), allow(dead_code))]
pub fn apply_at(root: &Path, ini: &Path, mode: &str, backup: Option<&Path>) -> Result<Value> {
    operation(root, ini, mode, backup, ini.parent().ok_or(MISSING)?, false, None)
}
