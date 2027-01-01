//! L'état d'origine change uniquement après publication du JSON. Une archive ou
//! un marqueur ne sont jamais réécrits, même au premier enregistrement.
use super::{
    checked, directory, from_file, redirected, Result, Value, ACCESS, BAD_PATH, CAP, FORMAT, JSON,
    LARGE, MULTIPLE, PRIORITY,
};
use std::{
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Read, Seek, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};

const BUSY: &str = "Un autre enregistrement est en cours. Réessayez.";
const CHANGED: &str = "La configuration portable a changé. Rouvrez WAPTEXT avant d’enregistrer.";
const DENIED: &str = "Configuration portable en lecture seule ou inaccessible. Vérifiez le support et les droits d’écriture.";
const WRITE: &str =
    "Échec de l’enregistrement de WAPTEXT-Master.json. Vérifiez les droits et l’espace disponible.";

pub(super) struct Origin {
    dir: PathBuf,
    name: Mutex<&'static str>,
}

impl Origin {
    pub(super) fn new(dir: &Path, name: &'static str) -> Self {
        Self {
            dir: dir.to_owned(),
            name: Mutex::new(name),
        }
    }

    pub(super) fn dir(&self) -> &Path {
        &self.dir
    }
    /// `strict` : sans copie de l’état actuel, rien n’est remplacé. Sinon l’échec de la
    /// copie revient à l’appelant, à dire à côté du succès.
    pub(super) fn persist(
        &self,
        expected: &Value,
        next: &Value,
        strict: bool,
    ) -> Result<Option<&'static str>> {
        let mut name = self.name.try_lock().map_err(|_| BUSY)?;
        let _parents = directory(&self.dir)?.ok_or(BAD_PATH)?;
        let current = self.dir.join(*name);
        let target = self.dir.join(JSON);
        let replacing = *name == JSON;
        let mut file = original(&current, replacing)?;
        let id = identity(&file)?;
        // Verrou du fichier source entre processus, y compris au premier
        // enregistrement. Relire par le descripteur verrouillé sous Windows.
        file.try_lock().map_err(|_| BUSY)?;
        let check = |file: &mut File| -> Result<()> {
            for other in PRIORITY.iter().take_while(|&&n| n != *name) {
                absent(&self.dir.join(other))?;
            }
            if replacing
                && file
                    .metadata()
                    .map_err(|_| ACCESS)?
                    .permissions()
                    .readonly()
            {
                return Err(DENIED);
            }
            file.rewind().map_err(|_| ACCESS)?;
            if &from_file(file, *name)? != expected || !same(&current, id) {
                return Err(CHANGED);
            }
            Ok(())
        };
        check(&mut file)?;
        if replacing && next == expected {
            return Ok(None);
        }

        let mut text = serde_json::to_string_pretty(next).map_err(|_| FORMAT)?;
        if text.len() > CAP {
            text = serde_json::to_string(next).map_err(|_| FORMAT)?;
        }
        if text.len() > CAP {
            return Err(LARGE);
        }
        if checked(&text).as_ref() != Some(next) {
            return Err(FORMAT);
        }
        // Une archive ou un marqueur restent en place : seul le JSON a besoin d’une copie.
        let warning = match replacing.then(|| super::copies::keep(&self.dir, &mut file)) {
            Some(Err(reason)) if strict => return Err(reason),
            Some(Err(reason)) => Some(reason),
            _ => None,
        };
        let temp = Temporary::prepare(&self.dir, text.as_bytes())?;
        // Le fichier a pu être renommé pendant la préparation. Contrôler de
        // nouveau les parents, le contenu et l'identité à l'emplacement final.
        let _validated = directory(&self.dir)?.ok_or(BAD_PATH)?;
        check(&mut file)?;
        if !same(&temp.path, temp.id) {
            return Err(CHANGED);
        }
        #[cfg(windows)]
        let _ = file.unlock();
        publish(&temp.path, &target, replacing, id)?;
        *name = JSON;
        Ok(warning)
    }
}

fn absent(path: &Path) -> Result<()> {
    match path.symlink_metadata() {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        _ => Err(CHANGED),
    }
}

type Identity = (u64, u64);
pub(super) fn identity(file: &File) -> Result<Identity> {
    let m = file.metadata().map_err(|_| ACCESS)?;
    if !m.is_file() || redirected(&m) {
        return Err(BAD_PATH);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if m.nlink() != 1 {
            return Err(MULTIPLE);
        }
        Ok((m.dev(), m.ino()))
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::{
            Foundation::HANDLE,
            Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION},
        };
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info) }
            .map_err(|_| ACCESS)?;
        if info.nNumberOfLinks != 1 {
            return Err(MULTIPLE);
        }
        Ok((
            u64::from(info.dwVolumeSerialNumber),
            (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow),
        ))
    }
}

fn same(path: &Path, id: Identity) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        path.symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.nlink() == 1 && (m.dev(), m.ino()) == id)
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
        OpenOptions::new()
            .read(true)
            .access_mode(0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
            .open(path)
            .is_ok_and(|f| identity(&f) == Ok(id))
    }
}

fn original(path: &Path, replacing: bool) -> Result<File> {
    let m = path.symlink_metadata().map_err(|_| CHANGED)?;
    if !m.is_file() || redirected(&m) {
        return Err(BAD_PATH);
    }
    if replacing && m.permissions().readonly() {
        return Err(DENIED);
    }
    let mut op = OpenOptions::new();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows::Win32::Storage::FileSystem::{
            FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_DELETE, FILE_SHARE_READ,
        };
        op.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
            .share_mode(FILE_SHARE_READ.0 | if replacing { FILE_SHARE_DELETE.0 } else { 0 });
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        #[cfg(target_os = "linux")]
        op.custom_flags(0o400000); // O_NOFOLLOW
        #[cfg(target_os = "macos")]
        op.custom_flags(0x100); // O_NOFOLLOW
    }
    op.read(true).write(replacing).open(path).map_err(|e| {
        #[cfg(windows)]
        if e.raw_os_error() == Some(32) {
            return BUSY;
        }
        let _ = e;
        DENIED
    })
}

pub(super) struct Temporary {
    pub(super) path: PathBuf,
    pub(super) id: Identity,
}
impl Temporary {
    pub(super) fn prepare(dir: &Path, bytes: &[u8]) -> Result<Self> {
        use ring::rand::{SecureRandom, SystemRandom};
        let mut nonce = [0; 16];
        SystemRandom::new().fill(&mut nonce).map_err(|_| WRITE)?;
        let path = dir.join(format!(".waptext-{:032x}.tmp", u128::from_le_bytes(nonce)));
        let mut op = OpenOptions::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            op.mode(0o600);
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            op.share_mode(0);
        }
        let mut file = op
            .create_new(true)
            .read(true)
            .write(true)
            .open(&path)
            .map_err(|_| DENIED)?;
        let written = (|| {
            let id = identity(&file)?;
            file.write_all(bytes)
                .and_then(|_| file.sync_all())
                .and_then(|_| file.rewind())
                .map_err(|_| WRITE)?;
            let mut proof = Vec::new();
            (&file)
                .take((CAP + 1) as u64)
                .read_to_end(&mut proof)
                .map_err(|_| WRITE)?;
            if proof != bytes {
                return Err(WRITE);
            }
            Ok(id)
        })();
        drop(file);
        match written {
            Ok(id) => Ok(Self { path, id }),
            Err(reason) => {
                let _ = fs::remove_file(path);
                Err(reason)
            }
        }
    }
}
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

#[cfg(unix)]
pub(super) fn publish(temp: &Path, target: &Path, replacing: bool, _: Identity) -> Result<()> {
    if replacing {
        fs::rename(temp, target)
    } else {
        // Le nom final est créé en une seule opération, sans écrasement.
        // Le destructeur du temporaire retire le deuxième nom.
        fs::hard_link(temp, target)
    }
    .map_err(|e| {
        if e.kind() == ErrorKind::AlreadyExists {
            CHANGED
        } else {
            WRITE
        }
    })
}

#[cfg(windows)]
pub(super) fn publish(temp: &Path, target: &Path, replacing: bool, id: Identity) -> Result<()> {
    use windows::{
        core::HSTRING,
        Win32::Storage::FileSystem::{MoveFileW, ReplaceFileW, REPLACE_FILE_FLAGS},
    };
    let src = HSTRING::from(temp.as_os_str());
    let dest = HSTRING::from(target.as_os_str());
    if !replacing {
        return unsafe { MoveFileW(&src, &dest) }.map_err(|_| {
            if target.symlink_metadata().is_ok() {
                CHANGED
            } else {
                WRITE
            }
        });
    }
    // Sans sauvegarde ReplaceFileW peut supprimer la cible en cas d'erreur
    // 1176. Préserver les ACL, conserver l'original jusqu'au succès et, en
    // cas d'erreur 1177, le rétablir sans écraser un fichier apparu entre-temps.
    let backup = temp.with_extension("bak");
    absent(&backup)?;
    let old = HSTRING::from(backup.as_os_str());
    if unsafe { ReplaceFileW(&dest, &src, &old, REPLACE_FILE_FLAGS(0), None, None) }.is_err() {
        if same(&backup, id) && unsafe { MoveFileW(&old, &dest) }.is_err() {
            return Err("Restauration impossible. La copie de secours .bak est conservée à côté de l’application.");
        }
        return Err(WRITE);
    }
    if same(&backup, id) {
        let _ = fs::remove_file(backup);
    }
    Ok(())
}
