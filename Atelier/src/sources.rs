//! Les chemins restent dans la session native. La vue ne reçoit que des références
//! à des fichiers choisis, dont le contenu est relu sur le fil d’analyse.
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

#[cfg(windows)]
pub fn local_path(path: &Path) -> bool {
    use std::{
        os::windows::fs::MetadataExt,
        path::{Component, Prefix},
    };
    use windows::{
        core::HSTRING,
        Win32::{
            Storage::FileSystem::{GetDriveTypeW, FILE_ATTRIBUTE_REPARSE_POINT},
            System::WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOVABLE},
        },
    };
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return false;
    };
    let Prefix::Disk(letter) = prefix.kind() else {
        return false;
    };
    if parts.next() != Some(Component::RootDir)
        || !parts.all(|part| {
            let Component::Normal(name) = part else {
                return false;
            };
            let Some(name) = name.to_str() else {
                return false;
            };
            !name.ends_with(['.', ' '])
                && !name.chars().any(|c| {
                    c == ':'
                        || c.is_control()
                        || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                })
        })
    {
        return false;
    }
    let root = HSTRING::from(format!("{}:\\", char::from(letter)));
    if !matches!(
        unsafe { GetDriveTypeW(&root) },
        DRIVE_FIXED | DRIVE_REMOVABLE
    ) {
        return false;
    }
    // Ne pas suivre les jonctions ou les liens vers une ressource réseau.
    path.ancestors()
        .skip(1)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .all(|dir| {
            std::fs::symlink_metadata(dir).is_ok_and(|m| {
                m.is_dir() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0
            })
        })
}

pub const MAX_CANDIDATES: usize = 1024;
const MANY: &str =
    "Trop de fichiers proposés. Videz la liste ou choisissez un dossier plus précis.";
const ACCESS: &str =
    "Source inaccessible. Choisissez des fichiers locaux lisibles, hors liens et jonctions.";
const SIZE: &str =
    "Vérifiez les tailles des sources. De 1 octet à 2 Mio par fichier et 6 Mio au total.";
const TEXT: &str = "Lecture impossible. Vérifiez le format UTF-8 ou UTF-16 LE avec marqueur.";
const LIMIT: u64 = 2 * 1024 * 1024;

pub fn pick_command(raw: &str) -> Option<&'static str> {
    match raw {
        r#"{"op":"pickFiles"}"# => Some("pickFiles"),
        r#"{"op":"pickFolder"}"# => Some("pickFolder"),
        r#"{"op":"pickChoices"}"# => Some("pickChoices"),
        _ => None,
    }
}

fn link(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
    }
    #[cfg(not(windows))]
    meta.is_symlink()
}

fn info(path: &Path) -> Result<fs::Metadata, String> {
    #[cfg(windows)]
    if !local_path(path) {
        return Err(ACCESS.into());
    }
    let meta = fs::symlink_metadata(path).map_err(|_| ACCESS)?;
    if link(&meta) {
        return Err(ACCESS.into());
    }
    Ok(meta)
}

fn supported(path: &Path) -> bool {
    path.extension().is_some_and(|s| {
        ["csv", "json", "txt"]
            .iter()
            .any(|e| s.eq_ignore_ascii_case(*e))
    })
}

fn folder(root: &Path) -> Result<Vec<PathBuf>, String> {
    if !info(root)?.is_dir() {
        return Err(ACCESS.into());
    }
    let mut stack = vec![root.to_owned()];
    let mut paths = Vec::new();
    let mut visited = 0;
    while let Some(dir) = stack.pop() {
        if !info(&dir)?.is_dir() {
            return Err(ACCESS.into());
        }
        for entry in fs::read_dir(dir).map_err(|_| ACCESS)? {
            visited += 1;
            if visited > 8192 {
                return Err(MANY.into());
            }
            let entry = entry.map_err(|_| ACCESS)?;
            let meta = entry.metadata().map_err(|_| ACCESS)?;
            if link(&meta) {
                continue;
            }
            if meta.is_dir() {
                stack.push(entry.path())
            } else if meta.is_file() && supported(&entry.path()) {
                if paths.len() >= MAX_CANDIDATES {
                    return Err(MANY.into());
                }
                paths.push(entry.path())
            }
        }
    }
    paths.sort();
    Ok(paths)
}

fn read(path: &Path, remaining: &mut u64) -> Result<String, String> {
    if !info(path)?.is_file() {
        return Err(ACCESS.into());
    }
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0);
    }
    let file = options.open(path).map_err(|_| ACCESS)?;
    let meta = file.metadata().map_err(|_| ACCESS)?;
    if link(&meta) || !meta.is_file() {
        return Err(ACCESS.into());
    }
    let len = meta.len();
    if len == 0 || len > LIMIT || len > *remaining {
        return Err(SIZE.into());
    }
    let mut bytes = Vec::with_capacity(len as usize);
    file.take(len + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ACCESS)?;
    if bytes.len() as u64 != len {
        return Err("La taille du fichier a changé pendant la lecture. Réessayez.".into());
    }
    *remaining -= len;
    let text = if let Some(le) = bytes.strip_prefix(&[255, 254]) {
        if le.len() % 2 != 0 {
            return Err(TEXT.into());
        }
        char::decode_utf16(le.chunks_exact(2).map(|p| u16::from_le_bytes([p[0], p[1]])))
            .collect::<Result<String, _>>()
            .map_err(|_| TEXT)?
    } else {
        let text = std::str::from_utf8(&bytes).map_err(|_| TEXT)?;
        text.strip_prefix('\u{feff}').unwrap_or(text).to_owned()
    };
    if text.contains('\0') {
        return Err(TEXT.into());
    }
    if text.is_empty() || text.len() > LIMIT as usize {
        return Err(SIZE.into());
    }
    Ok(text)
}

#[derive(Default)]
pub(super) struct Sources {
    pending: Vec<PathBuf>,
    paths: BTreeMap<u32, PathBuf>,
    next: u32,
}

impl super::Session {
    // Réservé au résultat de IFileOpenDialog, hors des messages de la vue.
    pub fn selected_paths(&mut self, paths: Vec<PathBuf>) {
        self.sources.pending = paths;
    }
}

impl Sources {
    pub(super) fn clear(&mut self) {
        self.paths.clear();
        self.pending.clear()
    }

    pub(super) fn pick(&mut self, op: &str) -> Result<Value, String> {
        let mut paths = std::mem::take(&mut self.pending);
        if paths.is_empty() || paths.len() > MAX_CANDIDATES {
            return Err(MANY.into());
        }
        let mut base = None;
        match op {
            "pickChoices"
                if paths.len() == 1
                    && paths[0]
                        .extension()
                        .is_some_and(|s| s.eq_ignore_ascii_case("json")) =>
            {
                let mut remaining = LIMIT;
                let choices = super::engine::restore(&read(&paths[0], &mut remaining)?)?;
                return Ok(json!({"ok":true,"choices":choices}));
            }
            "pickFolder" if paths.len() == 1 => {
                base = paths[0].parent().map(Path::to_owned);
                paths = folder(&paths[0])?;
            }
            "pickFiles" => (),
            _ => return Err(super::BAD.into()),
        }
        if paths.is_empty() {
            return Err("Aucun fichier JSON, CSV ou TXT dans ce dossier.".into());
        }
        if self.paths.len() + paths.len() > MAX_CANDIDATES {
            return Err(MANY.into());
        }
        let mut entries = Vec::new();
        let mut staged = BTreeMap::new();
        for path in paths {
            if !supported(&path) {
                return Err("Sélectionnez des fichiers JSON, CSV ou TXT.".into());
            }
            let meta = info(&path)?;
            if !meta.is_file() {
                return Err(ACCESS.into());
            }
            let name = path.file_name().and_then(|n| n.to_str()).ok_or(ACCESS)?;
            let relative = base
                .as_ref()
                .and_then(|dir| path.strip_prefix(dir).ok())
                .and_then(Path::to_str)
                .unwrap_or("");
            self.next = self.next.checked_add(1).ok_or(MANY)?;
            entries.push(json!({"source":self.next,"name":name,"size":meta.len(),"webkitRelativePath":relative}));
            staged.insert(self.next, path);
        }
        self.paths.append(&mut staged);
        Ok(json!({"ok":true,"files":entries}))
    }

    pub(super) fn resolve(&self, files: &mut [Value]) -> Result<(), String> {
        if files.iter().all(Value::is_string) {
            return Ok(());
        }
        let mut remaining = 3 * LIMIT;
        let mut seen = std::collections::BTreeSet::new();
        for item in files {
            let id = item
                .as_u64()
                .and_then(|v| u32::try_from(v).ok())
                .ok_or(super::BAD)?;
            let path = self.paths.get(&id).ok_or(super::BAD)?;
            if !seen.insert(id) {
                return Err(super::BAD.into());
            }
            *item = Value::String(read(path, &mut remaining)?);
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Export, Session};

    const PICK: &str = r#"{"op":"pickFiles"}"#;
    const CSV: &str = include_str!("../Exemples/cartographie.csv");
    const PREVIEW: &str = r#"{"op":"preview","files":[1],"filesOnly":true}"#;
    const VERIFY: &str = r#"{"op":"verify","files":[1],"filesOnly":true}"#;

    struct Directory(PathBuf);
    impl Directory {
        fn new(tag: &str) -> Self {
            let path = std::env::temp_dir().join(format!("wx-pick-{tag}-{}", std::process::id()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Directory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn native_paths_are_private_scoped_and_read_again_before_export() {
        let dir = Directory::new("source");
        let csv = dir.0.join("lieux été.CSV");
        let second = dir.0.join("autre.txt");
        fs::write(&csv, format!("\u{feff}{CSV}")).unwrap();
        fs::write(&second, [0xff, 0xfe, 1]).unwrap();
        let mut s = Session::default();
        for bad in [
            r#"{"op":"pickFiles","path":"lieux.csv"}"#,
            r#"{"op":"pickFiles","op":"pickFolder"}"#,
        ] {
            assert!(pick_command(bad).is_none());
            assert_eq!(s.handle(bad)["ok"], false)
        }
        s.selected_paths(vec![csv.clone(), second]);
        let selection = s.handle(PICK);
        assert_eq!(selection["files"][0]["name"], "lieux été.CSV");
        assert_eq!(selection["files"][1]["source"], 2);
        assert!(!selection.to_string().contains("wx-pick-"));
        assert!(!selection.to_string().contains("Campus"));
        for bad in ["[2]", "[3]", "[1,1]", "[1,{}]", "[4294967297]"] {
            assert_eq!(s.handle(&PREVIEW.replace("[1]", bad))["ok"], false)
        }
        assert_eq!(s.handle(PREVIEW)["data"]["blocked"], false);
        fs::write(&csv, CSV.replace("46.5", "45.1")).unwrap();
        assert_eq!(s.handle(VERIFY)["ok"], false);
        assert!(s.verified_export(Export::Master).is_err());
        assert_eq!(s.handle(PREVIEW)["ok"], true);
        assert_eq!(s.handle(VERIFY)["verified"], true);
        assert!(s.verified_export(Export::Master).is_ok());
        fs::remove_file(&csv).unwrap();
        assert_eq!(s.handle(VERIFY)["ok"], false);
        assert!(s.verified_export(Export::Archive).is_err());
    }

    #[test]
    fn native_directory_is_listed_without_reading_unchecked_files() {
        let dir = Directory::new("folder");
        let sub = dir.0.join("sous-dossier");
        fs::create_dir(&sub).unwrap();
        let csv = sub.join("lieux.csv");
        let bytes = format!("\u{feff}{CSV}")
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>();
        fs::write(&csv, bytes).unwrap();
        fs::write(sub.join("autre.bin"), "ignore").unwrap();
        let large = sub.join("vide.txt");
        fs::File::create(&large)
            .unwrap()
            .set_len(LIMIT + 1)
            .unwrap();
        let mut s = Session::default();
        s.selected_paths(vec![dir.0.clone()]);
        let selection = s.handle(r#"{"op":"pickFolder"}"#);
        assert_eq!(selection["files"].as_array().unwrap().len(), 2);
        assert_eq!(selection["files"][1]["size"], LIMIT + 1);
        assert!(selection["files"][0]["webkitRelativePath"]
            .as_str()
            .unwrap()
            .contains("sous-dossier"));
        assert_eq!(s.handle(PREVIEW)["ok"], true);
        assert_eq!(s.handle(&PREVIEW.replace("[1]", "[2]"))["error"], SIZE);
        s.handle(r#"{"op":"reset"}"#);
        s.selected_paths(vec![csv]);
        assert_eq!(s.handle(PICK)["files"][0]["source"], 3);
        assert_eq!(s.handle(PREVIEW)["ok"], false);
        let choices = dir.0.join("choix.json");
        fs::write(
            &choices,
            r#"{"format":"WAPTEXT-Choix-1","policy":"keep","theme":"dark","links":{},"codes":{}}"#,
        )
        .unwrap();
        s.selected_paths(vec![choices]);
        assert_eq!(
            s.handle(r#"{"op":"pickChoices"}"#)["choices"]["theme"],
            "dark"
        );
    }
}
