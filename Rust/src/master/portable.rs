//! Lecture locale au démarrage. Seule l'absence d'une source autorise la suivante.
//! Les noms sont fixes et les diagnostics ne contiennent ni chemin ni valeur du pack.
#[path = "write.rs"]
mod write;
#[path = "copies.rs"]
pub(super) mod copies;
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
const MARK: &str = "Marqueur portable invalide.";
const PRIORITY: &[&str] = &[JSON, OLD, ZIP, MARKER];
const SAVED_SUMMARY: &str = "Configuration portable · WAPTEXT-Master.json. Sites et affichage fournis prioritaires. Connexion et droits locaux conservés. Enregistrement automatique dans ce fichier.";
const ZIP_CAP: usize = 3 * CAP;
const BAD_PATH: &str = "Chemin local non vérifiable ou dossier absent.";
const NETWORK: &str =
    "Configuration sur un partage ou un lecteur réseau. Lecture et enregistrement bloqués.";
const DRIVE: &str =
    "Lecteur non pris en charge ou non identifiable. Utilisez un disque local fixe ou amovible.";
const REDIRECTED: &str = "Lien, jonction ou autre point de réanalyse détecté.";
const OFFLINE: &str = "Fichier ou dossier non disponible intégralement sur ce PC.";
const PERMISSION: &str =
    "Accès refusé. Vérifiez les droits de lecture du fichier et de ses dossiers parents.";
#[cfg(windows)]
const BUSY: &str = "Fichier ou dossier verrouillé par une autre application.";
const NOT_FILE: &str = "Un fichier ordinaire est attendu à cet emplacement.";
const MULTIPLE: &str = "Impossible de garantir un lien physique unique pour ce fichier.";
const ACCESS: &str = "Fichier ou dossier inaccessible.";
const LARGE: &str = "Fichier trop volumineux.";
const ARCHIVE: &str = "Archive non valide. Un seul WAPTEXT-Master.json à la racine est requis.";
const FORMAT: &str = "Format ou contenu du fichier maître invalide.";
const NEWER: &str =
    "Fichier créé par une version plus récente. Utilisez la même version de WAPTEXT sur ce poste.";
type Result<T> = std::result::Result<T, &'static str>;

pub(super) struct Master {
    source: Option<write::Origin>,
    state: Mutex<(Option<Value>, String)>,
    /// Dernier enregistrement de la session : état d’avant, puis état obtenu.
    last: Mutex<Option<(Value, Value)>>,
    pub(super) portable: bool,
    pub(super) refused: bool,
    pub(super) place: Option<std::path::PathBuf>,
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
            last: Mutex::default(),
            portable: false,
            refused: false,
            place: None,
        }
    }
    fn refused(source: &str, message: &str) -> Self {
        let advice = if source.starts_with("portable")
            && matches!(
                message,
                NETWORK | DRIVE | REDIRECTED | OFFLINE | MULTIPLE | BAD_PATH
            ) {
            "Fermez WAPTEXT, copiez le dossier complet sur un disque local accessible en écriture, puis lancez WAPTEXT.exe depuis cette copie."
        } else if matches!(message, FORMAT | ARCHIVE | LARGE | NOT_FILE | MARK) {
            "Corrigez, remplacez ou retirez ce fichier, puis relancez WAPTEXT."
        } else {
            // Un fichier verrouillé, illisible ou plus récent peut être valide.
            "Conservez ce fichier et relancez WAPTEXT une fois la cause levée."
        };
        Self {
            source: None,
            state: Mutex::new((
                None,
                format!("Configuration refusée ({source}). {message} {advice} D’ici là, ses réglages, ses lieux et ses restrictions ne s’appliquent pas."),
            )),
            last: Mutex::default(),
            portable: false,
            refused: true,
            place: None,
        }
    }
    fn at(mut self, dir: &Path) -> Self {
        self.place = Some(dir.to_owned());
        self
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
        let warning = origin.persist(&current, &next, false).map_err(str::to_owned)?;
        if let Ok(mut last) = self.last.lock() {
            if current.is_null() {
                *last = None;
            } else if next != current {
                *last = Some((current, next.clone()));
            }
        }
        guard.0 = Some(next.clone());
        guard.1 = match warning {
            Some(reason) => format!("{SAVED_SUMMARY} {reason} : l’ancien état n’a pas été gardé."),
            None => SAVED_SUMMARY.into(),
        };
        Ok(next)
    }
    /// Remplace tout le fichier par un état déjà montré, après une copie obligatoire.
    pub(super) fn replace(&self, expected: &Value, next: &Value) -> std::result::Result<(), String> {
        let origin = self.source.as_ref().ok_or("Enregistrement réservé à une configuration portable valide.")?;
        let mut guard = self.state.lock().map_err(|_| "Configuration portable indisponible.")?;
        if guard.0.as_ref().unwrap_or(&Value::Null) != expected {
            return Err("Les réglages ont changé depuis l’aperçu. Comparez de nouveau.".into());
        }
        let next = checked(&next.to_string()).ok_or(FORMAT)?;
        origin.persist(expected, &next, true).map_err(|reason| format!("{reason}. Rien n’a été remplacé.").replace("..", "."))?;
        if let Ok(mut last) = self.last.lock() {
            *last = None;
        }
        guard.0 = Some(next);
        guard.1 = SAVED_SUMMARY.into();
        Ok(())
    }
    pub(super) fn copies(&self) -> std::result::Result<Vec<copies::Copy>, String> {
        let Some(origin) = &self.source else { return Ok(Vec::new()) };
        directory(origin.dir())?.ok_or(BAD_PATH)?;
        Ok(copies::list(origin.dir())?)
    }
    /// État d’avant le dernier enregistrement, tant que rien d’autre n’a changé.
    pub(super) fn before_last(&self) -> Option<Value> {
        let now = self.value()?;
        self.last.lock().ok()?.as_ref().filter(|(_, after)| *after == now).map(|(before, _)| before.clone())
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
    std::env::var_os("WX_TEST_PORTABLE").map_or_else(Master::absent, |dir| {
        load(&Path::new(&dir).join("WAPTEXT.exe"), None)
    })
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

pub(super) fn folder() -> (std::path::PathBuf, Result<()>) {
    match std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_owned)) {
        Some(dir) => {
            let found = directory(&dir).and_then(|guards| guards.map(drop).ok_or(ACCESS));
            (dir, found)
        }
        None => (Default::default(), Err(BAD_PATH)),
    }
}

fn search(dir: &Path, portable: bool) -> Option<Master> {
    let origin = if portable { "portable" } else { "ProgramData" };
    let _guards = match directory(dir) {
        Ok(Some(guards)) => guards,
        Ok(None) if !portable => return None,
        Ok(None) => return Some(Master::refused(origin, ACCESS).at(dir)),
        Err(reason) => return Some(Master::refused(origin, reason).at(dir)),
    };
    let names: &[&str] = if portable { PRIORITY } else { &[JSON] };
    for &name in names {
        let source = format!("{origin} · {name}");
        match candidate(&dir.join(name), name) {
            Ok(None) => continue,
            Err(reason) => return Some(Master::refused(&source, reason).at(dir)),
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
                    last: Mutex::default(),
                    portable,
                    refused: false,
                    place: None,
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

// Le classement ne sert qu'au diagnostic après refus. Un point de
// réanalyse reste interdit quel que soit son type ou son état de cache.
fn redirect_reason(_m: &fs::Metadata) -> &'static str {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows::Win32::Storage::FileSystem::{
            FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS,
        };
        if _m.file_attributes()
            & (FILE_ATTRIBUTE_OFFLINE.0 | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0)
            != 0
        {
            return OFFLINE;
        }
    }
    REDIRECTED
}

fn access_reason(error: &std::io::Error) -> &'static str {
    #[cfg(windows)]
    if matches!(error.raw_os_error(), Some(32 | 33)) {
        return BUSY;
    }
    if error.kind() == ErrorKind::PermissionDenied {
        PERMISSION
    } else {
        ACCESS
    }
}

#[cfg(windows)]
fn local_drive(
    path: &Path,
    remote: impl FnOnce(&str) -> bool,
    drive_type: impl FnOnce(&str) -> u32,
) -> Result<()> {
    use std::path::Prefix;
    use windows::Win32::System::WindowsProgramming::DRIVE_REMOTE;
    let Some(Component::Prefix(disk)) = path.components().next() else {
        return Err(BAD_PATH);
    };
    let drive = match disk.kind() {
        Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => letter,
        Prefix::UNC(_, _) | Prefix::VerbatimUNC(_, _) => return Err(NETWORK),
        _ => return Err(DRIVE),
    };
    let root = format!("{}:\\", drive as char);
    if remote(&root) {
        return Err(if drive_type(&root) == DRIVE_REMOTE {
            NETWORK
        } else {
            DRIVE
        });
    }
    if path
        .components()
        .any(|c| matches!(c, Component::Normal(p) if p.to_string_lossy().contains(':')))
    {
        return Err(BAD_PATH);
    }
    Ok(())
}

// Conserver les parents ouverts sans partage de suppression durant la lecture.
// Seuls leurs attributs sont requis, sans énumération des dossiers.
fn directory(path: &Path) -> Result<Option<Vec<File>>> {
    if path.to_string_lossy().starts_with("//") {
        return Err(NETWORK);
    }
    if !path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return Err(BAD_PATH);
    }
    #[cfg(windows)]
    {
        use windows::{core::HSTRING, Win32::Storage::FileSystem::GetDriveTypeW};
        local_drive(path, crate::profile::remote, |root| unsafe {
            GetDriveTypeW(&HSTRING::from(root))
        })?;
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
            return Err(REDIRECTED);
        }
        let guard = match op.open(p) {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(access_reason(&error)),
        };
        let m = guard.metadata().map_err(|error| access_reason(&error))?;
        if redirected(&m) {
            return Err(redirect_reason(&m));
        }
        if !m.is_dir() {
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
        Ok(m) if redirected(&m) => return Err(redirect_reason(&m)),
        Ok(m) if !m.is_file() => return Err(NOT_FILE),
        Ok(m) if m.len() > limit as u64 => return Err(LARGE),
        Err(error) => return Err(access_reason(&error)),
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
    let file = op
        .read(true)
        .open(path)
        .map_err(|error| access_reason(&error))?;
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
        return (raw == SIGNAL).then_some(Value::Null).ok_or(MARK);
    }
    let body = if name == JSON {
        raw
    } else {
        unpack(&raw).ok_or(ARCHIVE)?
    };
    let text = std::str::from_utf8(&body).map_err(|_| FORMAT)?;
    checked(text).ok_or_else(|| why(text))
}
pub(super) fn why(text: &str) -> &'static str {
    if newer(text) {
        NEWER
    } else {
        FORMAT
    }
}

fn newer(text: &str) -> bool {
    let known = |v: &Value| {
        let version = v["format"].as_str()?.strip_prefix("WAPTEXT-Master-")?;
        version.parse::<u32>().ok()
    };
    serde_json::from_str(text)
        .ok()
        .and_then(|v| known(&v))
        .is_some_and(|n| n > 3)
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
    fn network_launch_explains_local_recovery_without_falling_back_or_disclosing_names() {
        let lab = Lab::new();
        fs::write(lab.common(), V1).unwrap();
        let m = load(
            Path::new("//private.invalid/hidden/tool/WAPTEXT.exe"),
            Some(&lab.0.join("common")),
        );
        let summary = m.summary();
        assert!(m.refused && !m.writable() && m.value().is_none());
        assert!(summary.contains(NETWORK) && summary.contains("copiez le dossier complet"));
        assert!(!summary.contains("private") && !summary.contains("hidden"));
        assert_eq!(
            access_reason(&std::io::Error::from(ErrorKind::PermissionDenied)),
            PERMISSION
        );
        assert_eq!(
            access_reason(&std::io::Error::from(ErrorKind::InvalidData)),
            ACCESS
        );
    }

    #[cfg(windows)]
    #[test]
    fn classify_windows_roots_without_contacting_the_network() {
        use windows::Win32::System::WindowsProgramming::{DRIVE_REMOTE, DRIVE_UNKNOWN};
        for path in [
            r"\\private.invalid\share\app",
            r"\\?\UNC\private.invalid\share\app",
        ] {
            assert_eq!(
                local_drive(Path::new(path), |_| panic!(), |_| panic!()),
                Err(NETWORK)
            );
        }
        for path in [r"Z:\app", r"\\?\Z:\app"] {
            let path = Path::new(path);
            assert_eq!(
                local_drive(
                    path,
                    |root| {
                        assert_eq!(root, r"Z:\");
                        true
                    },
                    |_| DRIVE_REMOTE
                ),
                Err(NETWORK)
            );
            assert_eq!(local_drive(path, |_| true, |_| DRIVE_UNKNOWN), Err(DRIVE));
            assert!(local_drive(path, |_| false, |_| panic!()).is_ok());
        }
        assert_eq!(access_reason(&std::io::Error::from_raw_os_error(32)), BUSY);
        assert_eq!(
            local_drive(Path::new(r"C:\app:stream"), |_| false, |_| panic!()),
            Err(BAD_PATH)
        );
    }

    #[test]
    fn marker_with_an_extra_physical_link_still_blocks_saving() {
        let lab = Lab::new();
        fs::write(lab.side(MARKER), SIGNAL).unwrap();
        fs::hard_link(lab.side(MARKER), lab.0.join("second")).unwrap();
        let m = lab.read();
        assert!(m.refused && !m.writable() && m.summary().contains(MULTIPLE));
        assert_eq!(m.place.as_deref(), lab.side(MARKER).parent());
        assert!(!lab.side(JSON).exists());
    }

    #[test]
    fn absence_then_common_then_portable_in_order() {
        let lab = Lab::new();
        fs::write(lab.0.join(JSON), V2).unwrap();
        let m = lab.read();
        assert!(!m.refused && !m.portable && m.value().is_none() && m.summary().contains("Aucune"));
        fs::write(lab.common(), V1).unwrap();
        let m = lab.read();
        assert!(!m.portable && m.summary().contains("ProgramData") && m.summary().contains(JSON) && m.place.is_none());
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
        assert_eq!(directory(&alias.join("WAPTEXT")).unwrap_err(), REDIRECTED);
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
        let late = reopened.update(|current| edits::replace_supervision(current, &first, &first));
        assert_eq!(late.unwrap_err(), crate::prefs::SUPERVISION_STALE);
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
        // Des tableaux d’une version plus récente restent intacts, et le reste du fichier sert encore.
        let mut newer = final_doc;
        newer["supervision"]["version"] = json!(3);
        newer["supervision"]["boards"][0]["wall"] = json!({"seconds":20});
        fs::write(lab.side(JSON), newer.to_string()).unwrap();
        let later = lab.read();
        assert_eq!(later.value().unwrap(), newer);
        for previous in [&Value::Null, &newer["supervision"]] {
            let refused =
                later.update(|current| edits::replace_supervision(current, previous, &first));
            assert_eq!(refused.unwrap_err(), crate::prefs::SUPERVISION_NEWER);
        }
        let dark = json!({"theme":"dark","pane":"none"});
        later
            .update(|current| edits::apply(current, &[("style", &dark)]))
            .unwrap();
        assert_eq!(
            lab.read().value().unwrap()["supervision"],
            newer["supervision"]
        );
        newer["supervision"]["version"] = json!(1);
        fs::write(lab.side(JSON), newer.to_string()).unwrap();
        assert!(lab.read().refused);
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

    #[test]
    fn ecrire_puis_revenir_retrouve_l_ancien_fichier() {
        use super::super::edits;
        let lab = Lab::new();
        fs::write(lab.side(JSON), V2).unwrap();
        fs::write(lab.side("WAPTEXT-Master-ancien.json"), "à moi").unwrap();
        let m = lab.read();
        let first = m.value().unwrap();
        assert!(m.copies().unwrap().is_empty() && m.before_last().is_none());
        let style = |t: &str| json!({"theme":t,"pane":"none"});
        for theme in ["dark", "light"] {
            m.update(|c| edits::apply(c, &[("style", &style(theme))])).unwrap();
        }
        // Deux enregistrements dans la même seconde donnent deux copies.
        let copies = m.copies().unwrap();
        assert_eq!(copies.len(), 2);
        assert_eq!(copies[1].value.as_ref().unwrap(), &first);
        assert_eq!(copies[1].size, V2.len() as u64);
        assert_eq!(fs::read(lab.side(&copies[1].name)).unwrap(), V2.as_bytes());
        // Un enregistrement sans changement ne prend ni copie ni retour.
        m.update(|c| edits::apply(c, &[("style", &style("light"))])).unwrap();
        assert_eq!(m.copies().unwrap().len(), 2);
        assert_eq!(m.before_last().unwrap()["appearance"]["display"], style("dark"));
        let now = m.value().unwrap();
        assert!(m.replace(&first, &first).unwrap_err().contains("ont changé"));
        assert!(m.replace(&now, &json!({"format":"WAPTEXT-Master-9","server":"x"})).is_err());
        assert_eq!(lab.read().value().unwrap(), now);
        m.replace(&now, &first).unwrap();
        assert_eq!(lab.read().value().unwrap(), first);
        assert_eq!(m.copies().unwrap()[0].value.as_ref().unwrap(), &now);
        assert!(m.before_last().is_none());
        // Une copie abîmée est listée sans pouvoir revenir. La limite tient, l’autre fichier reste.
        fs::write(lab.side("WAPTEXT-Master-20200101-000000.json"), "{").unwrap();
        fs::write(lab.side("WAPTEXT-Master-20200102-000000.json"), r#"{"format":"WAPTEXT-Master-9"}"#).unwrap();
        let old = m.copies().unwrap();
        assert_eq!(old.iter().rev().take(2).map(|c| c.value.clone().unwrap_err()).collect::<Vec<_>>(), [FORMAT, NEWER]);
        for i in 0..14 {
            m.update(|c| edits::apply(c, &[("style", &style(if i % 2 == 0 { "dark" } else { "light" }))])).unwrap();
        }
        assert_eq!(m.copies().unwrap().len(), 10);
        assert_eq!(fs::read_to_string(lab.side("WAPTEXT-Master-ancien.json")).unwrap(), "à moi");
        assert!(!fs::read_dir(&lab.0).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().ends_with(".tmp")));
    }
    /// Dossier plein de copies de la même seconde : l’enregistrement passe et le dit.
    #[test]
    fn une_copie_impossible_se_dit_sans_bloquer_sauf_pour_un_retour() {
        use super::super::edits;
        let lab = Lab::new();
        fs::write(lab.side(JSON), V2).unwrap();
        let m = lab.read();
        let first = m.value().unwrap();
        copies::FAIL.set(true);
        let dark = json!({"theme":"dark","pane":"none"});
        let now = m.update(|c| edits::apply(c, &[("style", &dark)])).unwrap();
        assert!(m.summary().contains("Copie de sécurité impossible : l’ancien état"));
        assert!(m.replace(&now, &first).unwrap_err().contains("Rien n’a été remplacé"));
        copies::FAIL.set(false);
        assert_eq!(lab.read().value().unwrap(), now);
    }

    /// Un fichier valide mais illisible ne doit pas être retiré sur un mauvais conseil.
    #[cfg(unix)]
    #[test]
    fn un_fichier_seulement_illisible_est_a_conserver() {
        use std::os::unix::fs::PermissionsExt;
        let lab = Lab::new();
        fs::write(lab.side(JSON), V2).unwrap();
        let droits = |m| fs::set_permissions(lab.side(JSON), fs::Permissions::from_mode(m)).unwrap();
        droits(0);
        let m = lab.read();
        assert!(m.refused && m.summary().contains("Conservez ce fichier"), "{}", m.summary());
        assert!(!m.summary().contains("retirez"));
        droits(0o600);
        assert!(!lab.read().refused);
    }

    #[test]
    fn chaque_refus_dit_ce_qui_manque_et_comment_repartir() {
        let lab = Lab::new();
        let vus = [V2[..V2.len() - 9].to_owned(), V2.replace("Master-2", "Master-4")].map(|corps| {
            fs::write(lab.side(JSON), corps).unwrap();
            let m = lab.read();
            assert!(m.refused);
            m.summary()
        });
        assert_ne!(vus[0], vus[1]);
        assert!(vus.iter().all(|s| s.contains("relancez")), "{vus:?}");
        assert!(vus.iter().all(|s| s.contains("ses restrictions ne s’appliquent pas")));
    }

    #[test]
    fn un_marqueur_au_contenu_invalide_est_a_corriger_et_non_a_conserver() {
        let lab = Lab::new();
        // Marqueur recréé avec un éditeur de texte.
        for body in ["", "WAPTEXT-Portable-1", "WAPTEXT-Portable-1\r\n"] {
            fs::write(lab.side(MARKER), body).unwrap();
            let m = lab.read();
            assert!(m.refused);
            assert!(m.summary().contains("Corrigez, remplacez ou retirez"), "{}", m.summary());
            assert!(!m.summary().contains("Conservez"));
        }
    }
}
