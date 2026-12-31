//! Inspection en mémoire et actions interactives du client officiel wapt-get.
//! Les noms de chemins viennent exclusivement des sélecteurs natifs.
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashSet},
    io::{Read, Seek, SeekFrom},
};
type Data = Result<Value, String>;
const BAD: &str = "Archive WAPT illisible, tronquée ou trop volumineuse.";
const CTRL: &str = "Un fichier WAPT/control unique, lisible et de 1 à 65 536 octets est requis.";
const UPLOAD: &str =
    "Publication refusée. Vérifiez le serveur HTTPS unique et verify_cert dans le profil WAPT.";
fn inspect<T: Read + Seek>(mut file: T) -> Data {
    // zip::ZipArchive indexe par nom. Confronter au nombre d'entrées réel pour
    // détecter les doublons stricts qui disparaîtraient dans cet index.
    let len = file.seek(SeekFrom::End(0)).map_err(|_| BAD)?;
    let len = len.min(65557) as usize;
    let mut tail = vec![0u8; len];
    file.seek(SeekFrom::End(-(len as i64)))
        .and_then(|_| file.read_exact(&mut tail))
        .map_err(|_| BAD)?;
    let footer = (0..len.saturating_sub(21))
        .rev()
        .find(|&i| {
            tail[i..].starts_with(b"PK\x05\x06")
                && 22 + i + u16::from_le_bytes([tail[i + 20], tail[i + 21]]) as usize == len
        })
        .ok_or(BAD)?;
    let n = u16::from_le_bytes([tail[footer + 10], tail[footer + 11]]) as usize;
    if n == 0 || n > 50000 {
        return Err(BAD.into());
    }
    file.rewind().map_err(|_| BAD)?;
    let mut zip = zip::ZipArchive::new(file).map_err(|_| BAD)?;
    if zip.len() != n {
        return Err("Entrées ZIP en double ou en-tête ambigu.".into());
    }
    let mut names = HashSet::new();
    let mut problems = std::collections::BTreeSet::new();
    let mut index = None;
    let mut total = 0u64;
    for i in 0..n {
        let f = zip.by_index_raw(i).map_err(|_| BAD)?;
        total = total.checked_add(f.size()).ok_or(BAD)?;
        let name = f.name().replace('\\', "/").to_lowercase();
        if f.is_symlink()
            || f.enclosed_name().is_none()
            || name.starts_with('/')
            || name.contains(':')
            || name.split('/').any(|p| p == "..")
        {
            problems.insert("Chemin hors dossier ou lien détecté.");
        }
        if name == "wapt/control"
            && (index.replace(i).is_some() || !(1..=65536).contains(&f.size()))
        {
            return Err(CTRL.into());
        }
        if !names.insert(name) {
            problems.insert("Entrée dupliquée.");
        }
    }
    let control = zip.by_index(index.ok_or(CTRL)?).map_err(|_| CTRL)?;
    let expected = control.size() as usize;
    let mut raw = Vec::new();
    control
        .take(65537)
        .read_to_end(&mut raw)
        .map_err(|_| CTRL)?;
    if raw.len() != expected {
        return Err(CTRL.into());
    }
    let body = std::str::from_utf8(&raw)
        .map_err(|_| CTRL)?
        .trim_start_matches('\u{feff}');
    let mut fields = BTreeMap::new();
    for line in body.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        if key.starts_with(char::is_whitespace) {
            continue;
        }
        let key = key.trim().to_ascii_lowercase();
        if !key.is_empty()
            && key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
            && fields.insert(key, value.trim()).is_some()
        {
            problems.insert("Plusieurs champs portent le même nom.");
        }
    }
    let get = |key: &str| fields.get(key).copied().unwrap_or("");
    if get("package").is_empty() || get("version").is_empty() {
        problems.insert("Nom ou version manquants.");
    }
    if !names.contains("setup.py") {
        problems.insert("Aucun script setup.py. Vérifier le type de paquet.");
    }
    let signed = !get("signature").is_empty()
        && [
            "wapt/signature.sha256",
            "wapt/certificate.crt",
            "wapt/manifest.sha256",
        ]
        .iter()
        .all(|&s| names.contains(s));
    let mut text=format!("{}    {}\r\nMaturité    {}    ·    Architecture    {}\r\nSection    {}    ·    OS    {}\r\nIdentifiant    {}\r\nDépendances    {}\r\nConflits    {}\r\nContenu    {n} entrées    ·    {:.2} Mio décompressés\r\nSignature    {}\r\n\r\nLecture locale sans extraction ni exécution. Vérifier la signature dans WAPT avant diffusion.",
        get("package"),get("version"),get("maturity"),get("architecture"),get("section"),get("target_os"),get("package_uuid"),get("depends"),get("conflicts"),total as f64/1048576.0,
        if signed{"Éléments SHA-256 présents, validité non vérifiée."}else{"Éléments de signature SHA-256 absents ou incomplets."});
    for p in problems {
        text.push_str("\r\n");
        text.push_str(p);
    }
    Ok(json!({"text":text,"package":get("package"),"version":get("version"),"signed":signed}))
}
fn destination(s: &str) -> Result<String, String> {
    let (mut section, mut server, mut verify, mut seen) = ("", None, None, false);
    for line in s.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if line.is_empty() || line.starts_with(['#', ';']) {
            continue;
        }
        if let Some(next) = line.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
            if next.eq_ignore_ascii_case("global") {
                if seen || next != "global" {
                    return Err(UPLOAD.into());
                }
                seen = true;
            }
            section = next;
            continue;
        }
        let (k, v) = line.split_once(['=', ':']).ok_or(UPLOAD)?;
        let key = k.trim().to_ascii_lowercase();
        let value = v.trim();
        if key.contains("upload") || key == "wapt_server_url" {
            return Err(UPLOAD.into());
        }
        if key == "wapt_server" {
            if section != "global" || server.is_some() {
                return Err(UPLOAD.into());
            }
            server = Some(crate::profile::https(value).map_err(|_| UPLOAD)?);
        }
        if key == "verify_cert" && section == "global" {
            if verify.replace(value).is_some()
                || !(matches!(
                    value.to_ascii_lowercase().as_str(),
                    "true" | "yes" | "on" | "1"
                ) || crate::profile::is_cert_path(value, false))
            {
                return Err(UPLOAD.into());
            }
        }
    }
    if verify.is_none() {
        return Err(UPLOAD.into());
    }
    server.ok_or_else(|| UPLOAD.into())
}
/// Archive et dépôt comparés avant publication. Sans session, la fenêtre le dit.
fn against(archive: &Value, published: &dyn Fn(&str, &str) -> Option<Value>) -> Value {
    let [name, version] = ["package", "version"].map(|k| archive[k].as_str().unwrap_or(""));
    let known = crate::deploy::valid_package(name) && !version.is_empty();
    known.then(|| published(name, version)).flatten().unwrap_or_else(|| {
        json!({"state":"unread","text":"Version publiée non lue. Connectez-vous à WAPT pour la comparer avant de publier."})
    })
}
#[cfg(windows)]
pub fn run(action: &str, published: &dyn Fn(&str, &str) -> Option<Value>) -> Data {
    use crate::{native::pick, profile};
    use std::{
        fs::{File, OpenOptions},
        os::windows::{
            fs::{MetadataExt, OpenOptionsExt},
            process::CommandExt,
        },
        path::Path,
        process::Command,
    };
    use windows::{core::HSTRING, Win32::UI::WindowsAndMessaging::*};
    let bad = "Sélection locale non conforme. Vérifiez le fichier et les droits.";
    let regular = |p: &Path| -> Result<(), String> {
        let name = p.to_str().ok_or(bad)?;
        if !p.is_absolute() || p.parent().is_none() || profile::remote(name) {
            return Err(bad.into());
        }
        for path in p.ancestors() {
            if path.symlink_metadata().map_err(|_| bad)?.file_attributes() & 0x400 != 0 {
                return Err(
                    "Les liens et jonctions ne sont pas autorisés pour cette opération.".into(),
                );
            }
        }
        if !p.is_file() {
            return Err(bad.into());
        }
        Ok(())
    };
    let path = pick(if action == "BuildWapt" {
        "source"
    } else {
        "package"
    })?;
    let (verb, question) = match action {
        "Inspect" => {
            let mut data = inspect(File::open(&path).map_err(|_| bad)?)?;
            data["compare"] = against(&data, published);
            return Ok(data);
        }
        "BuildWapt" => (
            "build-package",
            "Construire et signer ce dossier de sources",
        ),
        "SignWapt" => ("sign-package", "Signer cette archive sur place"),
        "UploadWapt" => ("upload-package", "Publier cette archive sur le dépôt WAPT"),
        _ => return Err("Opération indisponible.".into()),
    };
    let exe = profile::exe()?;
    regular(&exe)?;
    let mut cmd = Command::new(&exe);
    cmd.current_dir(exe.parent().ok_or(bad)?);
    let control = if action == "BuildWapt" {
        regular(&path.join("setup.py"))?;
        path.join("WAPT/control")
    } else {
        path.clone()
    };
    regular(&control)?;
    let stamp = |file: &Path| {
        std::fs::metadata(file)
            .and_then(|m| Ok((m.len(), m.modified()?)))
            .map_err(|_| bad)
    };
    let before = stamp(&control)?;
    let mut held = Vec::new();
    let warning = if action == "UploadWapt" {
        let default = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or(UPLOAD)?)
            .join("waptconsole/waptconsole.ini");
        let config = if default.exists() {
            default
        } else {
            profile::config()?
        };
        regular(&config)?;
        let mut lock = OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&config)
            .map_err(|_| UPLOAD)?;
        if lock.metadata().map_err(|_| UPLOAD)?.len() > 4 * 1024 * 1024 {
            return Err(UPLOAD.into());
        }
        let mut text = zeroize::Zeroizing::new(String::new());
        lock.read_to_string(&mut text).map_err(|_| UPLOAD)?;
        let server = destination(&text)?;
        held.push(lock);
        held.push(
            OpenOptions::new()
                .read(true)
                .share_mode(1)
                .open(&control)
                .map_err(|_| bad)?,
        );
        cmd.arg("-c").arg(&config);
        let archive = inspect(File::open(&control).map_err(|_| bad)?)?;
        let check = against(&archive, published);
        let versions = check["text"].as_str().unwrap_or("");
        format!("{versions}\\n\\nDestination de {}\\n{server}\\n\\nCette destination peut différer de votre session actuelle. Vérifiez la signature et le dépôt. Le paquet pourra être disponible pour le parc.",config.display())
    } else {
        "WAPT utilise le profil de signature local. Vérifiez la source avant de poursuivre. Aucun envoi au dépôt.".to_string()
    };
    let message = format!(
        "{question} ?\n\n{}\n\n{}",
        path.display(),
        warning.replace("\\n", "\n")
    );
    if unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(message),
            &HSTRING::from("Opération WAPT"),
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2 | MB_SETFOREGROUND,
        )
    } != IDYES
    {
        return Err("Opération annulée.".into());
    }
    regular(&control)?;
    if before != stamp(&control)? {
        return Err("La sélection a changé. Recommencez.".into());
    }
    // Le client gère lui-même sa saisie dans sa propre console. Pas de secret en argument.
    let result = cmd
        .arg(verb)
        .arg(path)
        .creation_flags(0x10)
        .status()
        .map_err(|_| "Démarrage du client WAPT impossible.")?;
    drop(held);
    if !result.success() {
        return Err(format!(
            "Le client WAPT a interrompu l’opération (code {}).",
            result.code().unwrap_or(-1)
        ));
    }
    Ok(
        json!({"message":if action=="UploadWapt"{"Publication terminée par le client WAPT. Actualisez le dépôt."}else{"Opération locale terminée par le client WAPT. Aucun envoi au dépôt."}}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};
    fn sample(entries: &[(&str, &str)]) -> Data {
        let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, body) in entries {
            out.start_file(
                *name,
                zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated),
            )
            .unwrap();
            out.write_all(body.as_bytes()).unwrap();
        }
        inspect(out.finish().unwrap())
    }
    #[test]
    fn archive() {
        let v = sample(&[
            ("WAPT/control", "package : essai\nversion : 1-0"),
            ("setup.py", "pass"),
            ("../ailleurs", "x"),
        ])
        .unwrap();
        let s = v["text"].as_str().unwrap();
        assert!(
            (v["package"] == "essai" && v["version"] == "1-0" && v["signed"] == false)
                && s.contains("essai    1-0")
                && s.contains("Chemin hors dossier")
                && s.contains("incomplets")
        );
        assert!(sample(&[("WAPT/control", "A"), ("wapt/CONTROL", "B")]).is_err());
        assert!(sample(&[("WAPT/control", &"c".repeat(65537))]).is_err());
        assert!(sample(&[("readme", "seul")]).is_err());
    }
    #[test]
    fn archive_comparee_ou_non_lue() {
        let read = |n: &str, v: &str| Some(json!({"state":"newer","text":format!("{n} {v}")}));
        assert_eq!(against(&json!({"package":"essai","version":"2"}), &read)["text"], "essai 2");
        for (archive, session) in [(json!({"package":"essai","version":""}), true), (json!({"package":"a b","version":"2"}), true), (json!({"package":"essai","version":"2"}), false)] {
            assert_eq!(against(&archive, &|n, v| session.then(|| read(n, v)).flatten())["state"], "unread");
        }
    }
    #[test]
    fn upload_destination() {
        let valid = "[global]\nwapt_server=https://wapt.example.invalid\nverify_cert=True\n";
        assert_eq!(destination(valid).unwrap(), "https://wapt.example.invalid");
        for bad in [
            "verify_cert=false",
            "upload_url=https://autre.invalid",
            "[Global]",
            "[dep]\nwapt_server=https://autre.invalid",
        ] {
            assert!(destination(&format!("{valid}{bad}")).is_err())
        }
        assert!(destination(&valid.replace("https:", "http:")).is_err());
    }
}
