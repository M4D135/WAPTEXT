//! Lecture locale au démarrage. Seule l'absence d'une source autorise la suivante.
//! Les noms sont fixes et les diagnostics ne contiennent ni chemin ni valeur du pack.
#[path = "write.rs"]
mod write;
use super::{checked, Value, CAP};
use std::{
    fs::{self, File, OpenOptions},
    io::{Cursor, ErrorKind, Read},
    path::{Component, Path},
    sync::Mutex,
};

const JSON: &str = "WAPTEXT-Master.json";
const OLD: &str = "WAPTEXT-Configuration-3.5-2.zip";
const ZIP: &str = "WAPTEXT-Configuration.zip";
const MARKER: &str = "WAPTEXT.portable";
const SIGNAL: &[u8] = b"WAPTEXT-Portable-1\n";
const PRIORITY: &[&str] = &[JSON, OLD, ZIP, MARKER];
const SAVED_SUMMARY: &str = "Configuration portable · WAPTEXT-Master.json. Sites et affichage fournis prioritaires. Connexion et droits locaux conservés. Enregistrement automatique dans ce fichier.";
const ZIP_CAP: usize = 3 * CAP;
const BAD_PATH: &str = "Chemin local requis, sans lien ni jonction.";
const ACCESS: &str = "Fichier ou dossier inaccessible.";
const LARGE: &str = "Fichier trop volumineux.";
const ARCHIVE: &str = "Archive non valide. Un seul WAPTEXT-Master.json à la racine est requis.";
const FORMAT: &str = "Format ou contenu du fichier maître invalide.";
type Result<T> = std::result::Result<T, &'static str>;

pub(super) struct Master {
    source: Option<write::Origin>,
    state: Mutex<(Option<Value>, String)>,
    pub(super) portable: bool,
    pub(super) refused: bool,
}
impl Master {
    fn absent() -> Self {
        Self {
            source: None,
            state: Mutex::new((
                None,
                "Aucune configuration externe. Les préférences du profil restent prioritaires."
                    .into(),
            )),
            portable: false,
            refused: false,
        }
    }
    fn refused(source: &str, message: &str) -> Self {
        Self {
            source: None,
            state: Mutex::new((None, format!("Configuration refusée ({source}). {message}"))),
            portable: false,
            refused: true,
        }
    }
    pub(super) fn value(&self) -> Option<Value> {
        self.state.lock().ok().and_then(|g| g.0.clone())
    }
    pub(super) fn summary(&self) -> String {
        self.state
            .lock()
            .map(|g| g.1.clone())
            .unwrap_or_else(|_| "Configuration portable indisponible.".into())
    }
    pub(super) fn writable(&self) -> bool {
        self.source.is_some()
    }
    pub(super) fn update(
        &self,
        edit: impl FnOnce(&Value) -> std::result::Result<Value, String>,
    ) -> std::result::Result<Value, String> {
        let origin = self
            .source
            .as_ref()
            .ok_or("Enregistrement réservé à une configuration portable valide.")?;
        let mut guard = self
            .state
            .lock()
            .map_err(|_| "Configuration portable indisponible.")?;
        let current = guard.0.clone().unwrap_or(Value::Null);
        let candidate = edit(&current)?;
        let next = checked(&candidate.to_string()).ok_or(FORMAT)?;
        origin.persist(&current, &next).map_err(str::to_owned)?;
        guard.0 = Some(next.clone());
        guard.1 = SAVED_SUMMARY.into();
        Ok(next)
    }
    pub(super) fn widget_source(&self) -> Option<Value> {
        let v = self.value()?;
        let a = v.get("appearance")?;
        (self.portable && a["widgets"].is_array()).then(|| a.clone())
    }
}

#[cfg(test)]
pub(super) fn read() -> Master {
    // Les tests ne consultent jamais les réglages réels du poste de compilation.
    Master::absent()
}

#[cfg(not(test))]
pub(super) fn read() -> Master {
    let Ok(exe) = std::env::current_exe() else {
        return Master::refused("portable", ACCESS);
    };
    #[cfg(windows)]
    let common = std::env::var_os("ProgramData").map(std::path::PathBuf::from);
    #[cfg(not(windows))]
    let common: Option<std::path::PathBuf> = None;
    load(&exe, common.as_deref())
}

fn load(exe: &Path, common: Option<&Path>) -> Master {
    let Some(dir) = exe.parent() else {
        return Master::refused("portable", BAD_PATH);
    };
    if let Some(master) = search(dir, true) {
        return master;
    }
    match common {
        Some(root) => search(&root.join("WAPTEXT"), false).unwrap_or_else(Master::absent),
        None if cfg!(windows) => Master::refused("ProgramData", ACCESS),
        None => Master::absent(),
    }
}

fn search(dir: &Path, portable: bool) -> Option<Master> {
    let origin = if portable { "portable" } else { "ProgramData" };
    let _guards = match directory(dir) {
        Ok(Some(guards)) => guards,
        Ok(None) if !portable => return None,
        Ok(None) => return Some(Master::refused(origin, ACCESS)),
        Err(reason) => return Some(Master::refused(origin, reason)),
    };
    let names: &[&str] = if portable { PRIORITY } else { &[JSON] };
    for &name in names {
        let source = format!("{origin} · {name}");
        match candidate(&dir.join(name), name) {
            Ok(None) => continue,
            Err(reason) => return Some(Master::refused(&source, reason)),
            Ok(Some(value)) => {
                let priority = match (portable, name) {
                    (false, _) => "Les préférences du profil restent prioritaires.",
                    (true, JSON) => "Sites et affichage fournis prioritaires. Connexion et droits locaux conservés. Enregistrement automatique dans ce fichier.",
                    (true, MARKER) => "Le premier enregistrement créera WAPTEXT-Master.json à côté de l’application.",
                    (true, _) => "Le premier enregistrement créera WAPTEXT-Master.json à côté de l’application. Archive conservée.",
                };
                return Some(Master {
                    source: portable.then(|| write::Origin::new(dir, name)),
                    state: Mutex::new((
                        (name != MARKER).then_some(value),
                        format!("Configuration {source}. {priority}"),
                    )),
                    portable,
                    refused: false,
                });
            }
        }
    }
    None
}

fn redirected(m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        m.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    m.is_symlink()
}

// Conserver les parents ouverts sans partage de suppression durant la lecture.
// Seuls leurs attributs sont requis, sans énumération des dossiers.
fn directory(path: &Path) -> Result<Option<Vec<File>>> {
    if !path.is_absolute()
        || path.to_string_lossy().starts_with("//")
        || path
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return Err(BAD_PATH);
    }
    #[cfg(windows)]
    {
        use std::path::Prefix;
        let Some(Component::Prefix(disk)) = path.components().next() else {
            return Err(BAD_PATH);
        };
        let (Prefix::Disk(drive) | Prefix::VerbatimDisk(drive)) = disk.kind() else {
            return Err(BAD_PATH);
        };
        if crate::profile::remote(&format!("{}:\\", drive as char))
            || path
                .components()
                .any(|c| matches!(c, Component::Normal(p) if p.to_string_lossy().contains(':')))
        {
            return Err(BAD_PATH);
        }
    }
    let mut guards = Vec::new();
    for p in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
        let mut op = OpenOptions::new();
        op.read(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            use windows::Win32::Storage::FileSystem::{
                FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
                FILE_SHARE_WRITE,
            };
            op.access_mode(0)
                .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0);
        }
        #[cfg(not(windows))]
        if p.is_symlink() {
            return Err(BAD_PATH);
        }
        let guard = match op.open(p) {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(ACCESS),
        };
        let m = guard.metadata().map_err(|_| ACCESS)?;
        if !m.is_dir() || redirected(&m) {
            return Err(BAD_PATH);
        }
        guards.push(guard)
    }
    Ok(Some(guards))
}

fn limit(name: &str) -> usize {
    match name {
        JSON => CAP,
        MARKER => SIGNAL.len(),
        _ => ZIP_CAP,
    }
}
fn candidate(path: &Path, name: &str) -> Result<Option<Value>> {
    let limit = limit(name);
    match path.symlink_metadata() {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Ok(m) if !m.is_file() || redirected(&m) => return Err(BAD_PATH),
        Ok(m) if m.len() > limit as u64 => return Err(LARGE),
        Err(_) => return Err(ACCESS),
        Ok(_) => (),
    }
    let mut op = OpenOptions::new();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows::Win32::Storage::FileSystem::{FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ};
        op.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
            .share_mode(FILE_SHARE_READ.0);
    }
    let file = op.read(true).open(path).map_err(|_| ACCESS)?;
    from_file(&file, name).map(Some)
}

// Le lecteur et le rédacteur appliquent le même plafond et le même schéma.
fn from_file(file: &File, name: &str) -> Result<Value> {
    let m = file.metadata().map_err(|_| ACCESS)?;
    write::identity(file)?;
    let limit = limit(name);
    if m.len() > limit as u64 {
        return Err(LARGE);
    }
    let mut raw = Vec::new();
    file.take((limit + 1) as u64)
        .read_to_end(&mut raw)
        .map_err(|_| ACCESS)?;
    if raw.len() > limit {
        return Err(LARGE);
    }
    if raw.len() as u64 != m.len() {
        return Err(ACCESS);
    }
    if name == MARKER {
        return (raw == SIGNAL)
            .then_some(Value::Null)
            .ok_or("Marqueur portable invalide.");
    }
    let body = if name == JSON {
        raw
    } else {
        unpack(&raw).ok_or(ARCHIVE)?
    };
    checked(std::str::from_utf8(&body).map_err(|_| FORMAT)?).ok_or(FORMAT)
}

// Les packs 3.5-2 sont de petits ZIP classiques, sans répertoires, commentaires
// ni extensions. L'index de zip est dédoublonné par nom. Vérifier également le
// nombre annoncé, puis les noms locaux pour écarter toute lecture équivoque.
fn unpack(raw: &[u8]) -> Option<Vec<u8>> {
    let end = raw.len().checked_sub(22)?;
    let footer = &raw[end..];
    let count = u16::from_le_bytes(footer[10..12].try_into().ok()?) as usize;
    let size = u32::from_le_bytes(footer[12..16].try_into().ok()?) as usize;
    let start = u32::from_le_bytes(footer[16..20].try_into().ok()?) as usize;
    if &footer[..8] != b"PK\x05\x06\0\0\0\0"
        || !(1..=5).contains(&count)
        || size > count * (46 + "WAPTEXT-Affichage.json".len())
        || start.checked_add(size)? != end
        || footer[8..10] != footer[10..12]
        || footer[20..] != [0, 0]
    {
        return None;
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(raw)).ok()?;
    if zip.len() != count || zip.offset() != 0 || zip.central_directory_start() != start as u64 {
        return None;
    }
    let mut master = None;
    let mut local = 0;
    let mut central = start;
    let mut total = 0;
    for i in 0..count {
        let entry = zip.by_index(i).ok()?;
        let name = entry.name();
        if !matches!(
            name,
            JSON | "WAPTEXT-Affichage.json" | "WAPTEXT-Sites.json" | "LISEZ-MOI.txt" | "SHA256.txt"
        ) || entry.name_raw() != name.as_bytes()
            || !entry.is_file()
            || entry
                .unix_mode()
                .is_some_and(|mode| !matches!(mode & 0o170000, 0 | 0o100000))
            || entry.encrypted()
            || entry.size() > CAP as u64
            || entry.compressed_size() > ZIP_CAP as u64
            || entry.header_start() != local as u64
            || entry.central_header_start() != central as u64
        {
            return None;
        }
        let head = raw.get(local..)?.get(..30)?;
        let index = raw.get(central..)?.get(..46)?;
        let attr = u32::from_le_bytes(index[38..42].try_into().ok()?);
        if head[6..30] != index[8..32]
            || index[30..36] != [0; 6]
            || attr & 0x410 != 0 // attribut de répertoire ou point de réanalyse Windows
            || raw.get(local + 30..local + 30 + name.len())? != name.as_bytes()
            || entry.data_start() != (local + 30 + name.len()) as u64
        {
            return None;
        }
        local += 30 + name.len() + entry.compressed_size() as usize;
        central += 46 + name.len();
        let wanted = name == JSON;
        let len = entry.size() as usize;
        total += len;
        if total > ZIP_CAP {
            return None;
        }
        // Lire jusqu'au contrôle CRC, avec une borne même si la taille déclarée ment.
        let mut bytes = Vec::new();
        entry.take((len + 1) as u64).read_to_end(&mut bytes).ok()?;
        if bytes.len() != len {
            return None;
        }
        if wanted {
            master = Some(bytes)
        }
    }
    if local != start || central != end {
        return None;
    }
    master
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::{
        io::Write,
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };

    struct Lab(PathBuf);
    impl Lab {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let dir = std::env::temp_dir().canonicalize().unwrap().join(format!(
                "wx-master-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&dir).unwrap();
            fs::create_dir(dir.join("app")).unwrap();
            fs::create_dir_all(dir.join("common").join("WAPTEXT")).unwrap();
            Self(dir)
        }
        fn side(&self, name: &str) -> PathBuf {
            self.0.join("app").join(name)
        }
        fn common(&self) -> PathBuf {
            self.0.join("common").join("WAPTEXT").join(JSON)
        }
        fn read(&self) -> Master {
            load(&self.side("WAPTEXT.exe"), Some(&self.0.join("common")))
        }
    }
    impl Drop for Lab {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap()
        }
    }

    fn zip(entries: &[(&str, &str)]) -> Vec<u8> {
        let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opt = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for &(name, data) in entries {
            out.start_file(name, opt).unwrap();
            out.write_all(data.as_bytes()).unwrap();
        }
        out.finish().unwrap().into_inner()
    }
    const V1: &str = r#"{"format":"WAPTEXT-Master-1","theme":"light","sites":{"format":"WAPTEXT-Sites-1","places":[]}}"#;
    const V2: &str = r#"{"format":"WAPTEXT-Master-2","server":"https://demo.invalid"}"#;

    #[test]
    fn absence_then_common_then_portable_in_order() {
        let lab = Lab::new();
        fs::write(lab.0.join(JSON), V2).unwrap();
        let m = lab.read();
        assert!(!m.refused && !m.portable && m.value().is_none() && m.summary().contains("Aucune"));
        fs::write(lab.common(), V1).unwrap();
        let m = lab.read();
        assert!(!m.portable && m.summary().contains("ProgramData") && m.summary().contains(JSON));
        assert!(m.summary().contains("préférences du profil"));
        assert_eq!(m.value().unwrap()["theme"], "light");

        fs::write(lab.side(ZIP), zip(&[(JSON, V1)])).unwrap();
        let m = lab.read();
        assert!(m.portable && m.summary().contains(ZIP));
        fs::write(
            lab.side(OLD),
            zip(&[
                (JSON, V2),
                ("WAPTEXT-Sites.json", "{}"),
                ("WAPTEXT-Affichage.json", "{}"),
                ("LISEZ-MOI.txt", "Exemple"),
                ("SHA256.txt", "Exemple"),
            ]),
        )
        .unwrap();
        let m = lab.read();
        assert!(m.portable && m.summary().contains(OLD));
        assert_eq!(m.value().unwrap()["server"], "https://demo.invalid");
        assert!(!lab.side(JSON).exists());
        assert!(!lab.side("SHA256.txt").exists());
        fs::write(lab.side(JSON), format!("\u{feff}{V1}")).unwrap();
        let m = lab.read();
        assert!(m.portable && m.summary().contains(JSON));
        assert!(m
            .summary()
            .contains("Sites et affichage fournis prioritaires"));
        assert!(m.summary().contains("Connexion et droits locaux conservés"));
        assert!(!m.summary().contains("préférences du profil"));
        assert_eq!(m.value().unwrap()["theme"], "light");
    }

    #[test]
    fn invalid_source_stops_search_without_leaking_its_contents() {
        let lab = Lab::new();
        fs::write(lab.common(), V1).unwrap();
        fs::write(lab.side(ZIP), zip(&[(JSON, V2)])).unwrap();
        fs::write(lab.side(OLD), b"invalid").unwrap();
        let m = lab.read();
        assert!(m.refused && m.value().is_none() && !m.portable && m.summary().contains(OLD));
        for body in [b"private_marker".to_vec(), vec![255], vec![32; CAP + 1]] {
            fs::write(lab.side(JSON), body).unwrap();
            let m = lab.read();
            assert!(m.refused && m.value().is_none() && !m.portable && m.summary().contains(JSON));
            assert!(!m.summary().contains("private_marker"));
        }
        fs::remove_file(lab.side(JSON)).unwrap();
        fs::create_dir(lab.side(JSON)).unwrap();
        assert!(lab.read().value().is_none());
        assert!(directory(Path::new("relative")).is_err());
        assert!(directory(Path::new("//remote.invalid/share")).is_err());
        assert!(directory(Path::new("C:/tmp/../other")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn refuse_links_in_file_and_parent() {
        use std::os::unix::fs::symlink;
        let lab = Lab::new();
        fs::write(lab.common(), V1).unwrap();
        symlink(lab.common(), lab.side(JSON)).unwrap();
        assert!(lab.read().value().is_none());
        let alias = lab.0.join("alias");
        symlink(lab.0.join("common"), &alias).unwrap();
        assert!(directory(&alias.join("WAPTEXT")).is_err());
    }

    #[test]
    fn reject_ambiguous_names_duplicate_headers_crc_and_overflows() {
        assert!(unpack(&zip(&[("SHA256.txt", "no master")])).is_none());
        for name in [
            "../WAPTEXT-Master.json",
            "x/WAPTEXT-Master.json",
            "x\\WAPTEXT-Master.json",
            "waptext-master.json",
            "WAPTEXT-Master.json.",
            "other.txt",
        ] {
            assert!(unpack(&zip(&[(JSON, V2), (name, V1)])).is_none());
        }
        let mut twice = zip(&[(JSON, V2), ("WAPTEXT-Master.jsOn", V1)]);
        // Les deux occurrences locales et centrales deviennent strictement identiques.
        for i in 0..twice.len() - JSON.len() {
            if &twice[i..i + JSON.len()] == b"WAPTEXT-Master.jsOn" {
                twice[i..i + JSON.len()].copy_from_slice(JSON.as_bytes());
            }
        }
        assert!(unpack(&twice).is_none());
        let mut mismatch = zip(&[(JSON, V2)]);
        mismatch[30] = b'X';
        assert!(unpack(&mismatch).is_none());
        let mut crc = zip(&[(JSON, V2)]);
        let central = crc.len() - 22 - 46 - JSON.len();
        let mut reparse = crc.clone();
        reparse[central + 39] |= 4;
        assert!(unpack(&reparse).is_none());
        crc[14] ^= 1;
        crc[central + 16] ^= 1;
        assert!(unpack(&crc).is_none());
        assert!(unpack(&zip(&[(JSON, &" ".repeat(CAP + 1))])).is_none());
        let lab = Lab::new();
        fs::write(lab.side(ZIP), vec![0; ZIP_CAP + 1]).unwrap();
        assert!(lab.read().summary().contains(LARGE));
    }

    #[test]
    fn v3_only_exposes_unowned_widgets_in_portable_mode() {
        let lab = Lab::new();
        let mut source = json!({"format":"WAPTEXT-Master-3","appearance":{
            "format":"WAPTEXT-affichage","version":1,"display":{"theme":"dark","pane":"charts"},
            "widgets":[{"id":"24","summary":false,"size":"wide","config":{
                "type":"bar","metric":"count","period":"value","value":"","group":"last_seen_on","limit":12
            }}]
        }});
        fs::write(lab.common(), source.to_string()).unwrap();
        let m = lab.read();
        assert!(m.value().is_some() && m.widget_source().is_none() && !m.writable());
        fs::write(lab.side(JSON), source.to_string()).unwrap();
        let m = lab.read();
        assert!(m.portable && m.writable());
        assert_eq!(m.widget_source().as_ref(), source.get("appearance"));
        assert_eq!(
            super::super::normalized_display(m.value().as_ref().unwrap()).unwrap()["style"]
                ["theme"],
            "dark"
        );
        let mut owner = source.clone();
        owner["appearance"]["widgets"][0]["user"] = json!("demo");
        assert!(checked(&owner.to_string()).is_none());
        source["format"] = json!("WAPTEXT-Master-2");
        assert!(checked(&source.to_string()).is_none());
        source["appearance"]
            .as_object_mut()
            .unwrap()
            .remove("widgets");
        assert!(checked(&source.to_string()).is_some());
        source["format"] = json!("WAPTEXT-Master-3");
        fs::write(lab.side(JSON), source.to_string()).unwrap();
        let m = lab.read();
        assert!(m.portable && m.widget_source().is_none());
    }

    #[test]
    fn supervision_portable_persiste_et_detecte_un_editeur_perime() {
        use super::super::edits;
        let lab = Lab::new();
        let first = json!({"active":"b1","boards":[{"id":"b1","title":"Synthèse","widgets":[],"slides":[]}]});
        let mut next = first.clone();
        next["boards"][0]["slides"] = json!([{"title":"Activité","items":[]}]);
        let original = json!({"format":"WAPTEXT-Master-1","theme":"dark","sites":{"format":"WAPTEXT-Sites-1","places":[]}});
        fs::write(lab.side(JSON), original.to_string()).unwrap();
        let master = lab.read();
        let stored = master
            .update(|current| edits::replace_supervision(current, &Value::Null, &first))
            .unwrap();
        assert_eq!(stored["format"], "WAPTEXT-Master-3");
        assert_eq!(stored["appearance"]["display"]["theme"], "dark");
        assert_eq!(stored["sites"], original["sites"]);
        assert!(stored.get("server").is_none());
        let reopened = lab.read();
        assert_eq!(reopened.value().unwrap(), stored);
        let style =
            json!({"theme":"light","pane":"charts","disabled":["module.sample","widget-1"]});
        reopened
            .update(|current| edits::apply(current, &[("style", &style)]))
            .unwrap();
        reopened
            .update(|current| edits::replace_supervision(current, &first, &next))
            .unwrap();
        assert!(reopened
            .update(|current| edits::replace_supervision(current, &first, &first))
            .is_err());
        assert!(master
            .update(|current| edits::replace_supervision(current, &first, &first))
            .is_err());
        let mut bad = first.clone();
        bad["results"] = json!([]);
        assert!(reopened
            .update(|current| edits::replace_supervision(current, &next, &bad))
            .is_err());
        let final_doc = lab.read().value().unwrap();
        assert_eq!(final_doc["supervision"], next);
        assert_eq!(final_doc["appearance"]["display"], style);
    }

    #[test]
    fn marker_and_archive_persist_into_json_and_preserve_previous_on_error() {
        use super::super::edits;
        let lab = Lab::new();
        fs::write(lab.side(MARKER), b"invalide").unwrap();
        let bad = lab.read();
        assert!(bad.refused && !bad.writable());

        fs::write(lab.side(MARKER), SIGNAL).unwrap();
        let m = lab.read();
        assert!(m.portable && m.writable() && m.value().is_none());
        assert!(m.summary().contains(MARKER));
        let dark = json!({"theme":"dark","pane":"none"});
        let saved = m
            .update(|cur| edits::apply(cur, &[("style", &dark)]))
            .unwrap();
        assert_eq!(saved["appearance"]["display"], dark);
        assert!(lab.side(JSON).is_file());
        assert_eq!(fs::read(lab.side(MARKER)).unwrap(), SIGNAL);
        assert!(m.summary().contains(JSON));

        let rules = json!({"siteMode":"name","offset":3,"width":2});
        let second = m
            .update(|cur| edits::apply(cur, &[("rules", &rules)]))
            .unwrap();
        assert_eq!(second["rules"], rules);
        assert_eq!(second["appearance"]["display"], dark);

        let reopened = lab.read();
        assert_eq!(reopened.value().unwrap(), second);

        // Un changement externe concurrent ou un passage en lecture seule conserve le fichier disque.
        let external = json!({"format":"WAPTEXT-Master-2","server":"https://ext.invalid"});
        fs::write(lab.side(JSON), external.to_string()).unwrap();
        let light = json!({"theme":"light","pane":"none"});
        assert!(m
            .update(|cur| edits::apply(cur, &[("style", &light)]))
            .is_err());
        assert_eq!(m.value().unwrap(), second);
        assert_eq!(
            checked(&fs::read_to_string(lab.side(JSON)).unwrap()).unwrap(),
            external
        );

        let current_session = lab.read();
        let mut perms = fs::metadata(lab.side(JSON)).unwrap().permissions();
        perms.set_readonly(true);
        fs::set_permissions(lab.side(JSON), perms.clone()).unwrap();
        let ro_err = current_session.update(|cur| edits::apply(cur, &[("style", &light)]));
        perms.set_readonly(false);
        fs::set_permissions(lab.side(JSON), perms).unwrap();
        assert!(ro_err.is_err());
        assert_eq!(current_session.value().unwrap(), external);
        assert_eq!(
            checked(&fs::read_to_string(lab.side(JSON)).unwrap()).unwrap(),
            external
        );

        // Départ depuis une archive ZIP existante : l'archive reste intacte et le JSON est créé.
        fs::remove_file(lab.side(JSON)).unwrap();
        let archive_bytes = zip(&[(JSON, V2)]);
        fs::write(lab.side(ZIP), &archive_bytes).unwrap();
        let from_zip = lab.read();
        assert!(from_zip.portable && from_zip.writable());
        let migrated = from_zip
            .update(|cur| edits::apply(cur, &[("style", &light)]))
            .unwrap();
        assert_eq!(migrated["server"], "https://demo.invalid");
        assert_eq!(migrated["appearance"]["display"], light);
        assert_eq!(fs::read(lab.side(ZIP)).unwrap(), archive_bytes);
        assert_eq!(lab.read().value().unwrap(), migrated);
    }
}
