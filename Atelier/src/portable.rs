//! Lecture seule du lien de préproduction de la distribution portable.
use crate::{engine, MASTER_NAME};
use serde_json::Value;
use std::{
    fs::{File, OpenOptions},
    io::{ErrorKind, Read},
    path::Path,
};

const MARKER: &[u8] = b"WAPTEXT-Portable-1\n";
const INVALID: &str = "Impossible de vérifier le rattachement du dossier portable. Contrôlez WAPTEXT.portable et WAPTEXT-Master.json à côté de la console, puis relancez l’analyse.";

#[cfg(windows)]
fn local(dir: &Path) -> bool {
    use std::path::{Component, Prefix};
    use windows::{
        core::HSTRING,
        Win32::{
            Storage::FileSystem::GetDriveTypeW,
            System::WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOVABLE},
        },
    };
    let Some(Component::Prefix(prefix)) = dir.components().next() else {
        return false;
    };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else {
        return false;
    };
    let drive = HSTRING::from(format!("{}:\\", char::from(letter)));
    matches!(
        unsafe { GetDriveTypeW(&drive) },
        DRIVE_FIXED | DRIVE_REMOVABLE
    )
}

// Ouvrir les parents de haut en bas et les conserver pendant la lecture.
// Sous Windows, interdire les jonctions et le renommage concurrent des parents.
fn open(path: &Path, directory: bool) -> Result<Option<File>, String> {
    let mut op = OpenOptions::new();
    op.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows::Win32::Storage::FileSystem::{
            FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
            FILE_SHARE_WRITE,
        };
        op.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
            .share_mode(FILE_SHARE_READ.0);
        if directory {
            op.access_mode(0)
                .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0);
        }
    }
    #[cfg(unix)]
    if path.is_symlink() || (!directory && path.exists() && !path.is_file()) {
        return Err(INVALID.into());
    }
    let file = match op.open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(INVALID.into()),
    };
    let meta = file.metadata().map_err(|_| INVALID)?;
    if (directory && !meta.is_dir()) || (!directory && !meta.is_file()) {
        return Err(INVALID.into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::{
            Foundation::HANDLE,
            Storage::FileSystem::{
                GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
                FILE_ATTRIBUTE_REPARSE_POINT,
            },
        };
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info) }
            .map_err(|_| INVALID)?;
        if info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
            || (!directory && info.nNumberOfLinks != 1)
        {
            return Err(INVALID.into());
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if !directory && meta.nlink() != 1 {
            return Err(INVALID.into());
        }
    }
    Ok(Some(file))
}

fn read(path: &Path, cap: usize) -> Result<Option<Vec<u8>>, String> {
    let Some(file) = open(path, false)? else {
        return Ok(None);
    };
    let mut buf = Vec::new();
    file.take(cap as u64 + 1)
        .read_to_end(&mut buf)
        .map_err(|_| INVALID)?;
    if buf.len() > cap {
        return Err(INVALID.into());
    }
    Ok(Some(buf))
}

pub(super) fn sites(config_dir: &Path) -> Result<Option<Value>, String> {
    if !config_dir.is_absolute()
        || !config_dir
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("Config"))
    {
        return Ok(None);
    }
    #[cfg(windows)]
    if !local(config_dir) {
        return Ok(None);
    }
    let root = config_dir.parent().ok_or(INVALID)?;
    let _guards = config_dir
        .ancestors()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(|p| open(p, true)?.ok_or_else(|| INVALID.to_owned()))
        .collect::<Result<Vec<_>, String>>()?;
    let Some(marker) = read(&root.join("WAPTEXT.portable"), MARKER.len())? else {
        return Ok(None);
    };
    if marker != MARKER {
        return Err(INVALID.into());
    }
    let Some(raw) = read(&root.join(MASTER_NAME), 1024 * 1024)? else {
        return Ok(None);
    };
    engine::portable_sites(std::str::from_utf8(&raw).map_err(|_| INVALID)?)
        .map_err(|_| INVALID.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Export, Session};
    use serde_json::json;
    use std::{fs, io::Cursor};

    #[test]
    fn reimport_des_deux_sources_et_export_portable_sans_saisie() {
        let root = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("wx-reprise-{}", std::process::id()));
        let config = root.join("Config");
        fs::create_dir(&root).unwrap();
        fs::create_dir(&config).unwrap();
        let marker = root.join("WAPTEXT.portable");
        let file = root.join(MASTER_NAME);
        let previous = json!({"format":"WAPTEXT-Sites-1","places":[
            {"label":"Campus","code":"AA","aliases":[],"town":"Ancienne","services":["999"],"linkedCodes":["BB","ZZ"]},
            {"label":"Hors import","code":"ZZ","town":"","aliases":[]}
        ]});
        let mut session = Session {
            config_dir: Some(config.clone()),
            ..Session::default()
        };
        let raw = json!({"CONF":[{"PreprodSite":"008"}],"TAGS":[{"Site":"PREPROD","Tag":"BB"}]});
        let mut req = json!({"op":"preview","files":[
            include_str!("../Exemples/cartographie.csv"),raw.to_string()
        ]});
        let original = json!({"format":"WAPTEXT-Master-1","sites":previous,"theme":"dark"});
        fs::write(&file, original.to_string()).unwrap();
        assert!(sites(&config).unwrap().is_none());
        fs::write(&marker, MARKER).unwrap();
        assert!(sites(&root).unwrap().is_none());
        for v in [1, 2, 3] {
            let profile = if v == 1 {
                original.clone()
            } else {
                json!({"format":format!("WAPTEXT-Master-{v}"),"sites":previous,"server":"https://example.invalid"})
            };
            fs::write(&file, profile.to_string()).unwrap();
            for _ in 0..2 {
                req["files"].as_array_mut().unwrap().reverse();
                req["op"] = json!("preview");
                let report = session.handle(&req.to_string());
                assert_eq!(report["data"]["portableTarget"], "AA");
                req["op"] = json!("verify");
                assert_eq!(session.handle(&req.to_string())["verified"], true);
                let bytes = session.verified_export(Export::Master).unwrap();
                let doc: Value = serde_json::from_slice(&bytes).unwrap();
                let rows = doc["sites"]["places"].as_array().unwrap();
                assert_eq!(rows.len(), 3);
                let parent = rows.iter().find(|row| row["code"] == "AA").unwrap();
                assert_eq!(parent["linkedCodes"], json!(["BB"]));
                assert_eq!(parent["lat"], 46.5);
                assert!(parent.get("services").is_none());
                assert!(doc.get("server").is_none() && doc["theme"].is_null());
                assert_eq!(session.handle(&req.to_string())["verified"], true);
                let mut zip = zip::ZipArchive::new(Cursor::new(
                    session.verified_export(Export::Archive).unwrap(),
                ))
                .unwrap();
                let mut zipped = Vec::new();
                zip.by_name(MASTER_NAME)
                    .unwrap()
                    .read_to_end(&mut zipped)
                    .unwrap();
                assert_eq!(bytes, zipped);
                let sites: Value =
                    serde_json::from_reader(zip.by_name("WAPTEXT-Sites.json").unwrap()).unwrap();
                assert_eq!(sites, doc["sites"]);
                assert_eq!(fs::read_to_string(&file).unwrap(), profile.to_string());
            }
        }
        // Un profil modifié entre l'aperçu et l'export impose une nouvelle analyse.
        fs::remove_file(&file).unwrap();
        assert_eq!(session.handle(&req.to_string())["ok"], false);
        assert!(session.verified_export(Export::Master).is_err());
        fs::write(&file, original.to_string()).unwrap();
        req["op"] = json!("preview");
        req["preprodLink"] = json!({"source":"BB","target":"CC"});
        let data = session.handle(&req.to_string());
        assert!(data["data"]["portableTarget"].is_null());
        let rows = data["data"]["master"]["sites"]["places"]
            .as_array()
            .unwrap();
        assert!(rows
            .iter()
            .any(|r| r["code"] == "CC" && r["linkedCodes"] == json!(["BB"])));
        assert!(!rows.iter().any(|r| r["code"] == "AA"));
        fs::write(
            &file,
            r#"{"format":"WAPTEXT-Master-1","format":"WAPTEXT-Master-2"}"#,
        )
        .unwrap();
        assert!(sites(&config).is_err());
        fs::write(&file, vec![0; 1024 * 1024 + 1]).unwrap();
        assert!(sites(&config).is_err());
        fs::remove_file(&file).unwrap();
        fs::hard_link(&marker, &file).unwrap();
        assert!(sites(&config).is_err());
        fs::remove_dir_all(&root).unwrap();
    }
}
