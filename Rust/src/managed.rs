//! Installation machine. L'appelant détient le verrou de déploiement pendant
//! toute l'opération. Aucun changement de menu, de profil ou de raccourci ici.
use ring::{
    digest::{Context, SHA256},
    rand::{SecureRandom, SystemRandom},
};
#[cfg(test)]
use serde_json::Value;
use serde_json::{json, value::RawValue};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};

type Result<T> = std::result::Result<T, String>;
type Manifest = BTreeMap<String, String>;
type Names = BTreeSet<String>;
const MARK: &str = ".waptext-managed.json";
const OWNER: &str = "DEMO00-WaptExternalTools/1";
const BAD_MARK: &str = "Marqueur WAPTEXT absent, étranger ou invalide.";
const BAD_VERSION: &str = "Version du pack différente ou non marquée. Retrait annulé.";
const BAD_PATH: &str = "Chemin interdit ou en conflit dans la distribution WAPTEXT.";
const BAD_LINK: &str = "Lien, jonction ou fichier spécial dans le chemin WAPTEXT.";
const LIMIT: u64 = 4 * 1024 * 1024;
const LEGACY: &[&str] = &["ccr.psm1", "c.ps1", "ll.ps1", "re.ps1"];

fn err(e: io::Error) -> String {
    e.to_string()
}
fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}
fn nonce() -> Result<String> {
    let mut bytes = [0u8; 16];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| "Identifiant de transaction indisponible.")?;
    Ok(hex(&bytes))
}
fn sibling(root: &Path, role: &str) -> Result<PathBuf> {
    let t = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    Ok(root.with_file_name(format!(
        "WAPTEXT.{role}-{:04}{:02}{:02}-{:02}{:02}{:02}-{}",
        t.year(),
        t.month() as u8,
        t.day(),
        t.hour(),
        t.minute(),
        t.second(),
        &nonce()?[..12]
    )))
}
fn component(s: &str) -> Result<()> {
    let name = s
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let reserved = matches!(
        name.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].iter().any(|prefix| {
        name.strip_prefix(prefix).is_some_and(|suffix| {
            suffix.chars().count() == 1
                && suffix.contains(|c: char| c.is_ascii_digit() || "¹²³".contains(c))
        })
    });
    if reserved
        || s.is_empty()
        || s.ends_with(['.', ' '])
        || s.chars()
            .any(|c| c.is_control() || r#"\/:*?"<>|"#.contains(c))
    {
        return Err(BAD_PATH.into());
    }
    Ok(())
}
fn dirs(files: &Manifest) -> Result<Names> {
    if files.is_empty() {
        return Err("Manifeste WAPTEXT vide.".into());
    }
    let mut dirs = Names::new();
    let mut entries = BTreeMap::from([(MARK.to_owned(), (MARK.to_owned(), true))]);
    for (name, hash) in files {
        if hash.len() != 64
            || !hash
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        {
            return Err("Empreinte SHA-256 de manifeste invalide.".into());
        }
        let mut path = String::new();
        for part in name.split('/') {
            component(part)?;
            if !path.is_empty() {
                path.push('/')
            }
            path.push_str(part);
            let file = path == *name;
            let key = path.to_uppercase().to_lowercase();
            // Cas distinct, fichier et dossier de même nom ou marqueur réservé.
            if let Some((old, is_file)) = entries.insert(key, (path.clone(), file)) {
                if old != path || file || is_file {
                    return Err(BAD_PATH.into());
                }
            }
            if !file {
                dirs.insert(path.clone());
            }
        }
    }
    Ok(dirs)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    File,
    Dir,
}
fn metadata(m: &fs::Metadata) -> Result<Kind> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return Err(BAD_LINK.into());
        }
    }
    if m.is_dir() {
        return Ok(Kind::Dir);
    }
    if !m.is_file() {
        return Err(BAD_LINK.into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if m.nlink() != 1 {
            return Err(BAD_LINK.into());
        }
    }
    Ok(Kind::File)
}
fn kind(path: &Path) -> Result<Option<Kind>> {
    match path.symlink_metadata() {
        Ok(meta) => metadata(&meta).map(Some),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(err(e)),
    }
}
/// L'enfant n'est consulté qu'après validation de tous ses parents.
fn exists(p: &Path, expected: Kind) -> Result<bool> {
    for node in p.ancestors().collect::<Vec<_>>().into_iter().rev() {
        match kind(node)? {
            None => return Ok(false),
            Some(k) if k != if node == p { expected } else { Kind::Dir } => {
                return Err(BAD_PATH.into())
            }
            _ => {}
        }
    }
    Ok(true)
}
fn valid_root(path: &Path, target: bool) -> Result<()> {
    if !path.is_absolute()
        || path.to_str().is_none()
        || path.components().any(|c| matches!(c, Component::ParentDir))
    {
        return Err(BAD_PATH.into());
    }
    #[cfg(windows)]
    {
        use std::path::Prefix;
        if !matches!(path.components().next(),Some(Component::Prefix(d)) if matches!(d.kind(),Prefix::Disk(_)))
        {
            return Err(BAD_PATH.into());
        }
    }
    for c in path.components() {
        if let Component::Normal(name) = c {
            component(name.to_str().ok_or(BAD_PATH)?)?
        }
    }
    if target
        && !path
            .file_name()
            .is_some_and(|s| s.eq_ignore_ascii_case("WAPTEXT"))
    {
        return Err("Le dossier cible doit être nommé WAPTEXT.".into());
    }
    if !exists(path.parent().ok_or(BAD_PATH)?, Kind::Dir)? {
        return Err("Dossier parent de WAPTEXT absent.".into());
    }
    Ok(())
}
fn open(p: &Path) -> Result<File> {
    if !exists(p, Kind::File)? {
        return Err(format!("Fichier attendu absent, {}", p.display()));
    }
    let mut options = OpenOptions::new();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows::Win32::Storage::FileSystem::{FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ};
        options
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
            .share_mode(FILE_SHARE_READ.0);
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(0o400000); // O_NOFOLLOW
    }
    let file = options.read(true).open(p).map_err(err)?;
    if metadata(&file.metadata().map_err(err)?)? != Kind::File {
        return Err(BAD_LINK.into());
    }
    #[cfg(windows)]
    unsafe {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::{
            Foundation::HANDLE,
            Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION},
        };
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info)
            .map_err(|_| BAD_LINK)?;
        if info.nNumberOfLinks != 1 {
            return Err(BAD_LINK.into());
        }
    }
    Ok(file)
}
fn hash(p: &Path) -> Result<String> {
    let mut file = open(p)?;
    let mut buffer = vec![0u8; 128 * 1024];
    let mut ctx = Context::new(&SHA256);
    loop {
        let n = file.read(&mut buffer).map_err(err)?;
        if n == 0 {
            break;
        }
        ctx.update(&buffer[..n]);
    }
    Ok(hex(ctx.finish().as_ref()))
}
#[derive(Default, Debug, PartialEq)]
struct Tree {
    files: Names,
    dirs: Names,
}
fn inventory(root: &Path) -> Result<Tree> {
    let mut result = Tree::default();
    let mut todo = vec![root.to_path_buf()];
    while let Some(dir) = todo.pop() {
        if !exists(&dir, Kind::Dir)? {
            return Err("Dossier WAPTEXT absent ou déplacé.".into());
        }
        for entry in fs::read_dir(&dir).map_err(err)? {
            let entry = entry.map_err(err)?;
            let path = entry.path();
            component(entry.file_name().to_str().ok_or(BAD_PATH)?)?;
            let relative = path
                .strip_prefix(root)
                .map_err(|_| BAD_PATH)?
                .to_str()
                .ok_or(BAD_PATH)?
                .replace('\\', "/");
            match kind(&path)?.ok_or(BAD_PATH)? {
                Kind::Dir => {
                    result.dirs.insert(relative);
                    todo.push(path)
                }
                Kind::File => {
                    #[cfg(windows)]
                    drop(open(&path)?);
                    result.files.insert(relative);
                }
            }
        }
    }
    Ok(result)
}
struct Marker {
    raw: Vec<u8>,
    files: Manifest,
    dirs: Names,
}
// Lors de la validation, une clé répétée ne peut pas remplacer en silence
// le propriétaire du dossier ni l'empreinte d'un fichier.
fn members(data: &[u8]) -> Result<BTreeMap<String, &RawValue>> {
    use serde::de::{Deserializer, MapAccess, Visitor};
    struct Distinct;
    impl<'de> Visitor<'de> for Distinct {
        type Value = BTreeMap<String, &'de RawValue>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("un objet sans doublon")
        }
        fn visit_map<A: MapAccess<'de>>(
            self,
            mut map: A,
        ) -> std::result::Result<Self::Value, A::Error> {
            use serde::de::Error;
            let mut rows = BTreeMap::new();
            while let Some((name, data)) = map.next_entry::<String, &'de RawValue>()? {
                if rows.insert(name, data).is_some() {
                    return Err(A::Error::custom("clé répétée"));
                }
            }
            Ok(rows)
        }
    }
    let mut de = serde_json::Deserializer::from_slice(data);
    let obj = (&mut de).deserialize_map(Distinct).map_err(|_| BAD_MARK)?;
    de.end().map_err(|_| BAD_MARK)?;
    Ok(obj)
}
fn previous(root: &Path, tree: &Tree) -> Result<Option<Marker>> {
    if tree.files.is_empty() && tree.dirs.is_empty() {
        return Ok(None);
    }
    if !tree.files.contains(MARK) {
        if LEGACY
            .iter()
            .all(|name| tree.files.iter().any(|f| f.eq_ignore_ascii_case(name)))
        {
            return Ok(None);
        }
        return Err(BAD_MARK.into());
    }
    let mut raw = Vec::new();
    open(&root.join(MARK))?
        .take(LIMIT + 1)
        .read_to_end(&mut raw)
        .map_err(err)?;
    if raw.len() as u64 > LIMIT {
        return Err(BAD_MARK.into());
    }
    let info = members(&raw)?;
    let owner = info.get("owner").ok_or(BAD_MARK)?.get();
    if serde_json::from_str::<String>(owner).map_err(|_| BAD_MARK)? != OWNER {
        return Err(BAD_MARK.into());
    }
    let mut files = Manifest::new();
    for (name, value) in members(info.get("files").ok_or(BAD_MARK)?.get().as_bytes())? {
        files.insert(
            name,
            serde_json::from_str(value.get()).map_err(|_| BAD_MARK)?,
        );
    }
    let claimed: Vec<String> =
        serde_json::from_str(info.get("dirs").ok_or(BAD_MARK)?.get()).map_err(|_| BAD_MARK)?;
    let listed: Names = claimed.iter().cloned().collect();
    if listed.len() != claimed.len() || !listed.is_subset(&dirs(&files)?) {
        return Err(BAD_MARK.into());
    }
    Ok(Some(Marker {
        raw,
        files,
        dirs: listed,
    }))
}
fn check(root: &Path, files: &Manifest, installed: bool) -> Result<()> {
    let expected = dirs(files)?;
    let mut tree = inventory(root)?;
    if installed {
        let marker = previous(root, &tree)?.ok_or(BAD_MARK)?;
        if marker.files != *files || marker.dirs != expected {
            return Err("Le manifeste installé ne correspond pas à cette version.".into());
        }
        tree.files.remove(MARK);
    }
    let names = files.keys().cloned().collect::<Names>();
    for (reason, found, needed) in [
        ("Dossier inattendu", &tree.dirs, &expected),
        ("Dossier absent", &expected, &tree.dirs),
        ("Fichier inattendu", &tree.files, &names),
        ("Fichier absent", &names, &tree.files),
    ] {
        if let Some(first) = found.difference(needed).next() {
            return Err(format!("{reason} — {first}"));
        }
    }
    for (name, expected) in files {
        if hash(&root.join(name))? != *expected {
            return Err(format!("Fichier modifié — {name}"));
        }
    }
    Ok(())
}
pub fn audit(target: &Path, manifest: &Manifest) -> Result<()> {
    valid_root(target, true)?;
    check(target, manifest, true)
}
fn ownership(root: &Path, manifest: &Manifest) -> Result<Vec<u8>> {
    dirs(manifest)?;
    let tree = inventory(root)?;
    let marker = previous(root, &tree)?.ok_or(BAD_VERSION)?;
    if marker.files != *manifest {
        return Err(BAD_VERSION.into());
    }
    Ok(marker.raw)
}
pub fn owned(target: &Path, manifest: &Manifest) -> Result<()> {
    valid_root(target, true)?;
    ownership(target, manifest).map(|_| ())
}
fn make(path: &Path) -> Result<()> {
    if !exists(path.parent().ok_or(BAD_PATH)?, Kind::Dir)? {
        return Err(BAD_PATH.into());
    }
    fs::create_dir(path).map_err(err)?;
    if !exists(path, Kind::Dir)? {
        return Err(BAD_PATH.into());
    }
    Ok(())
}
fn create(path: &Path) -> Result<File> {
    if !exists(path.parent().ok_or(BAD_PATH)?, Kind::Dir)? {
        return Err(BAD_PATH.into());
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(err)
}
fn clean(root: &Path) -> Result<()> {
    clean_known(root, inventory(root)?)
}
fn clean_known(root: &Path, tree: Tree) -> Result<()> {
    // Nettoyer uniquement les chemins validés. Si un autre fichier apparaît
    // entre le contrôle et le retrait, remove_dir le laisse en place.
    for item in tree.files {
        let p = root.join(item);
        if exists(&p, Kind::File)? {
            fs::remove_file(p).map_err(err)?
        }
    }
    for item in tree.dirs.into_iter().rev() {
        let p = root.join(item);
        if exists(&p, Kind::Dir)? {
            fs::remove_dir(p).map_err(err)?
        }
    }
    fs::remove_dir(root).map_err(err)
}
#[cfg(test)]
thread_local! {static FAULT:std::cell::Cell<Option<(&'static str,usize)>>=const{std::cell::Cell::new(None)};}
#[cfg(test)]
fn checkpoint(operation: &str) -> Result<()> {
    FAULT.with(|slot| {
        if let Some((op, n)) = slot.get().filter(|(op, _)| *op == operation) {
            if n == 1 {
                slot.set(None);
                return Err("Échec simulé".into());
            }
            slot.set(Some((op, n - 1)))
        }
        Ok(())
    })
}
/// Le renommage refuse toute destination occupée, même en cas d'apparition
/// du dossier entre le contrôle de l'arborescence et la publication.
fn move_to(src: &Path, dst: &Path, ty: Kind) -> Result<()> {
    if !exists(src, ty)?
        || !exists(dst.parent().ok_or(BAD_PATH)?, Kind::Dir)?
        || kind(dst)?.is_some()
    {
        return Err("Renommage impossible ou destination occupée.".into());
    }
    #[cfg(test)]
    checkpoint("move")?;
    #[cfg(windows)]
    unsafe {
        use windows::{core::HSTRING, Win32::Storage::FileSystem::MoveFileW};
        MoveFileW(
            &HSTRING::from(src.as_os_str()),
            &HSTRING::from(dst.as_os_str()),
        )
        .map_err(|e| e.to_string())
    }
    #[cfg(target_os = "linux")]
    unsafe {
        use std::{ffi::CString, os::unix::ffi::OsStrExt};
        extern "C" {
            fn renameat2(
                oldfd: i32,
                old: *const std::ffi::c_char,
                newfd: i32,
                new: *const std::ffi::c_char,
                flags: u32,
            ) -> i32;
        }
        let old = CString::new(src.as_os_str().as_bytes()).map_err(|_| BAD_PATH)?;
        let new = CString::new(dst.as_os_str().as_bytes()).map_err(|_| BAD_PATH)?;
        if renameat2(-100, old.as_ptr(), -100, new.as_ptr(), 1) == 0 {
            Ok(())
        } else {
            Err(err(io::Error::last_os_error()))
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    fs::rename(src, dst).map_err(err)
}
fn stage(source: &Path, dir: &Path, manifest: &Manifest) -> Result<()> {
    crate::protect(dir)?;
    let paths = dirs(manifest)?;
    for name in &paths {
        make(&dir.join(name))?
    }
    for name in manifest.keys() {
        // Seuls les octets du contenu sont copiés. Le fichier neuf hérite de
        // la protection du dossier de préparation, jamais de celle de la source.
        let mut input = open(&source.join(name))?;
        let mut output = create(&dir.join(name))?;
        io::copy(&mut input, &mut output).map_err(err)?;
        output.sync_all().map_err(err)?;
    }
    let marker = json!({"owner":OWNER,"instance":nonce()?,"files":manifest,"dirs":paths});
    let mut f = create(&dir.join(MARK))?;
    f.write_all(marker.to_string().as_bytes()).map_err(err)?;
    f.sync_all().map_err(err)?;
    drop(f);
    #[cfg(test)]
    checkpoint("audit")?;
    check(dir, manifest, true)
}
fn related(source: &Path, target: &Path) -> bool {
    let norm = |p: &Path| {
        p.components()
            .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
            .collect::<Vec<_>>()
    };
    let a = norm(source);
    let b = norm(target);
    a.starts_with(&b) || b.starts_with(&a)
}
/// Retourne false si l'installation est déjà exactement conforme.
pub fn deploy(source: &Path, target: &Path, manifest: &Manifest) -> Result<bool> {
    valid_root(target, true)?;
    valid_root(source, false)?;
    if related(source, target) {
        return Err("Source et cible WAPTEXT imbriquées.".into());
    }
    check(source, manifest, false).map_err(|e| format!("Source WAPTEXT non conforme. {e}"))?;
    let present = exists(target, Kind::Dir)?;
    let before = if present {
        let old = previous(target, &inventory(target)?)?;
        if old.is_some() && check(target, manifest, true).is_ok() {
            return Ok(false);
        }
        old.map(|m| m.raw)
    } else {
        None
    };
    let temp = sibling(target, "preparation")?;
    let backup = sibling(target, "sauvegarde")?;
    let mut displaced = false;
    let mut published = false;
    make(&temp)?;
    let publish = (|| -> Result<()> {
        stage(source, &temp, manifest)?;
        if present {
            if previous(target, &inventory(target)?)?.map(|m| m.raw) != before {
                return Err("Marqueur modifié pendant la préparation.".into());
            }
            move_to(target, &backup, Kind::Dir)?;
            displaced = true;
        }
        move_to(&temp, target, Kind::Dir)?;
        published = true;
        #[cfg(test)]
        checkpoint("audit")?;
        check(target, manifest, true)
    })();
    if let Err(failure) = publish {
        if (published && move_to(target, &temp, Kind::Dir).is_err())
            || (displaced && move_to(&backup, target, Kind::Dir).is_err())
        {
            return Err(format!(
                "Restauration incomplète. Conserver {}, {} et {}. {failure}",
                backup.display(),
                temp.display(),
                target.display()
            ));
        }
        clean(&temp).map_err(|e| {
            format!(
                "{failure} Préparation conservée dans {}. {e}",
                temp.display()
            )
        })?;
        return Err(failure);
    }
    Ok(true)
}
/// Le dossier d'une version antérieure n'est jamais réactivé lors du retrait.
/// Un fichier absent n'a rien à récupérer. Tout ajout ou contenu différent est
/// conservé dans une sauvegarde voisine, avec ses sous-dossiers vides.
pub fn remove(target: &Path, manifest: &Manifest) -> Result<usize> {
    valid_root(target, true)?;
    let expected = dirs(manifest)?;
    if !exists(target, Kind::Dir)? {
        return Ok(0);
    }
    let tree = inventory(target)?;
    if tree == Tree::default() {
        return Ok(0);
    }
    let raw = ownership(target, manifest)?;
    let retired = sibling(target, "retrait")?;
    let backup = sibling(target, "sauvegarde")?;
    let mut created = false;
    let mut saved = Vec::<(String, Kind)>::new();
    move_to(target, &retired, Kind::Dir)?;
    let isolate = (|| -> Result<(usize, Tree)> {
        if ownership(&retired, manifest)? != raw {
            return Err("Marqueur différent après déplacement.".into());
        }
        let tree = inventory(&retired)?;
        let extra = tree.dirs.difference(&expected).cloned().collect::<Names>();
        let mut count = 0;
        for name in tree.files.union(&extra) {
            if name == MARK {
                continue;
            }
            let directory = extra.contains(name);
            if name
                .rsplit_once('/')
                .is_some_and(|(p, _)| extra.contains(p))
            {
                if !directory {
                    count += 1
                }
                continue;
            }
            let p = retired.join(name);
            if !directory {
                if let Some(h) = manifest.get(name) {
                    if hash(&p)? == *h {
                        continue;
                    }
                }
                count += 1;
            }
            if !created {
                make(&backup)?;
                created = true;
                crate::protect(&backup)?;
            }
            let mut parent = backup.clone();
            for component in Path::new(name).parent().ok_or(BAD_PATH)?.components() {
                parent.push(component);
                if !exists(&parent, Kind::Dir)? {
                    make(&parent)?
                }
            }
            let ty = if directory { Kind::Dir } else { Kind::File };
            move_to(&p, &backup.join(name), ty)?;
            saved.push((name.clone(), ty))
        }
        // Contrôler à nouveau avant de détruire le moindre octet.
        let left = inventory(&retired)?;
        if !left.dirs.is_subset(&expected) || ownership(&retired, manifest)? != raw {
            return Err("Retrait interrompu. Contenu modifié pendant la préparation.".into());
        }
        for name in &left.files {
            if name != MARK && Some(&hash(&retired.join(name))?) != manifest.get(name) {
                return Err("Fichier modifié pendant la préparation du retrait.".into());
            }
        }
        Ok((count, left))
    })();
    let (count, left) =
        match isolate {
            Ok(count) => count,
            Err(failure) => {
                if saved.iter().rev().any(|(name, ty)| {
                    move_to(&backup.join(name), &retired.join(name), *ty).is_err()
                }) || move_to(&retired, target, Kind::Dir).is_err()
                {
                    return Err(format!(
                        "Restauration incomplète. Conserver {} et {}. {failure}",
                        retired.display(),
                        backup.display()
                    ));
                }
                if created {
                    clean(&backup)?
                }
                return Err(failure);
            }
        };
    clean_known(&retired, left).map_err(|e| {
        format!(
            "Nettoyage incomplet. Vérifiez le dossier {}. {e}",
            retired.display()
        )
    })?;
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn write(base: &Path, name: &str, data: &[u8]) -> PathBuf {
        let path = base.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, data).unwrap();
        path
    }
    fn pack(base: &Path, entries: &[(&str, &[u8])]) -> Manifest {
        entries
            .iter()
            .map(|(name, data)| (name.to_string(), hash(&write(base, name, data)).unwrap()))
            .collect()
    }
    fn snapshot(base: &Path) -> BTreeMap<String, Option<Vec<u8>>> {
        let tree = inventory(base).unwrap();
        tree.files
            .into_iter()
            .map(|n| {
                let data = fs::read(base.join(&n)).unwrap();
                (n, Some(data))
            })
            .chain(tree.dirs.into_iter().map(|n| (n, None)))
            .collect()
    }
    struct Fixture {
        base: PathBuf,
        src: PathBuf,
        target: PathBuf,
        files: Manifest,
    }
    impl Fixture {
        fn new() -> Self {
            let base =
                std::env::temp_dir().join(format!("waptext paquet été {}", nonce().unwrap()));
            let target = base.join("WXDEMOAPP/WAPTEXT");
            let src = base.join("Paquet/pack/WAPTEXT");
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            let files = pack(
                &src,
                &[
                    ("WAPTEXT.exe", b"exe de test"),
                    ("mod/x.dll", b"x1"),
                    ("Web/guide été.txt", b"aide"),
                ],
            );
            Self {
                base,
                src,
                target,
                files,
            }
        }
        fn deploy(&self) -> Result<bool> {
            deploy(&self.src, &self.target, &self.files)
        }
        fn remove(&self) -> Result<usize> {
            remove(&self.target, &self.files)
        }
        fn audit(&self) -> Result<()> {
            audit(&self.target, &self.files)
        }
        fn siblings(&self) -> Vec<PathBuf> {
            fs::read_dir(self.target.parent().unwrap())
                .unwrap()
                .flatten()
                .map(|e| e.path())
                .filter(|p| p != &self.target)
                .collect()
        }
        fn legacy(&self) {
            for n in LEGACY.iter().copied().chain(["mod/0-12.dll", "personnel"]) {
                write(&self.target, n, b"ancien");
            }
            fs::create_dir(self.target.join("vide")).unwrap();
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.base);
        }
    }
    #[test]
    fn install_audit_reinstall_remove() {
        let f = Fixture::new();
        assert!(f.audit().is_err());
        assert!(owned(&f.target, &f.files).is_err());
        assert!(f.deploy().unwrap());
        f.audit().unwrap();
        owned(&f.target, &f.files).unwrap();
        let marker = fs::read(f.target.join(MARK)).unwrap();
        let j: Value = serde_json::from_slice(&marker).unwrap();
        assert_eq!(j["instance"].as_str().unwrap().len(), 32);
        assert_eq!(j["owner"], OWNER);
        assert!(!f.deploy().unwrap());
        assert_eq!(fs::read(f.target.join(MARK)).unwrap(), marker);
        assert!(f.siblings().is_empty());
        assert_eq!(f.remove().unwrap(), 0);
        assert!(!f.target.exists());
        assert_eq!(f.remove().unwrap(), 0);
        assert!(f.siblings().is_empty());
    }
    #[test]
    fn migrate_0_12_preserve_everything_never_reactivate() {
        let f = Fixture::new();
        f.legacy();
        let before = snapshot(&f.target);
        assert!(f.remove().is_err());
        assert!(f.deploy().unwrap());
        assert_eq!(f.siblings().len(), 1);
        let backup = &f.siblings()[0];
        assert!(backup
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("WAPTEXT.sauvegarde-"));
        assert_eq!(snapshot(backup), before);
        assert!(!f.target.join("ll.ps1").exists());
        assert!(!f.target.join("personnel").exists());
        assert!(!f.deploy().unwrap());
        f.remove().unwrap();
        assert!(!f.target.exists());
        assert_eq!(snapshot(backup), before);
    }
    #[test]
    fn upgrade_from_python_3_1_marker_and_reject_wrong_removal() {
        let f = Fixture::new();
        let old = pack(
            &f.target,
            &[
                ("WAPTEXT.exe", b"3.1"),
                ("Web/index.html", b"ancien"),
                ("legacy.ps1", b"ancien"),
            ],
        );
        let raw=r#"{ "dirs": ["Web"], "files": FILES, "instance": "f83a0e978a964a5b88bb277177009456", "owner": "DEMO00-WaptExternalTools/1" }"#.replace("FILES",&json!(old).to_string());
        write(&f.target, MARK, raw.as_bytes());
        let before = snapshot(&f.target);
        audit(&f.target, &old).unwrap();
        assert!(f.remove().is_err());
        assert!(f.deploy().unwrap());
        assert_eq!(snapshot(&f.siblings()[0]), before);
        f.audit().unwrap();
        assert!(!f.target.join("legacy.ps1").exists());
        assert!(remove(&f.target, &old).is_err());
        assert!(owned(&f.target, &old).is_err());
        f.remove().unwrap();
        assert_eq!(snapshot(&f.siblings()[0]), before);
    }
    #[test]
    fn backups_only_modified_and_unexpected_files_and_empty_folders() {
        let f = Fixture::new();
        f.deploy().unwrap();
        write(&f.target, "mod/ajout.txt", b"perso");
        write(&f.target, "mes outils/100/trace", b"local");
        write(&f.target, "mes outils/100/bis", b"bis");
        write(&f.target, "WAPTEXT.exe", b"edition");
        fs::create_dir(f.target.join("vide")).unwrap();
        assert!(f.audit().is_err());
        owned(&f.target, &f.files).unwrap();
        assert_eq!(f.remove().unwrap(), 4);
        assert!(!f.target.exists());
        let saved = snapshot(&f.siblings()[0]);
        for (name, data) in [
            ("mod/ajout.txt", "perso"),
            ("WAPTEXT.exe", "edition"),
            ("mes outils/100/trace", "local"),
            ("mes outils/100/bis", "bis"),
        ] {
            assert_eq!(saved[name], Some(data.as_bytes().to_vec()));
        }
        assert_eq!(saved["vide"], None);
        assert!(!saved.contains_key("mod/x.dll"));
        assert!(!saved.contains_key(MARK));
    }
    #[test]
    fn full_repair_saves_old_folder() {
        let f = Fixture::new();
        f.deploy().unwrap();
        write(&f.target, "WAPTEXT.exe", b"local");
        assert!(f.audit().is_err());
        fs::remove_file(f.target.join("mod/x.dll")).unwrap();
        write(&f.target, "perso", b"local");
        fs::create_dir(f.target.join("vide")).unwrap();
        let before = snapshot(&f.target);
        assert!(f.audit().is_err());
        assert_eq!(snapshot(&f.target), before);
        assert!(f.deploy().unwrap());
        f.audit().unwrap();
        assert!(!f.deploy().unwrap());
        assert_eq!(snapshot(&f.siblings()[0]), before);
    }
    #[test]
    fn invalid_manifests_and_paths() {
        for n in [
            "",
            "/abs",
            "../ailleurs",
            "dir/../x",
            "D:/data",
            "a:b",
            "a//b",
            "con.txt",
            "a\\b",
            "foo./x",
            MARK,
            ".WAPTEXT-MANAGED.json",
            "DIR/NUL",
            "dir/.",
            "bad\0x",
            "LPT9",
            "Com³.txt",
            "file ",
            "a/*",
            "aux .txt",
        ] {
            assert!(
                dirs(&Manifest::from([(n.into(), "a".repeat(64))])).is_err(),
                "{n:?}"
            )
        }
        for (a, b) in [
            ("abc", "ABC"),
            ("sub", "sub/fichier"),
            ("Test/1", "test/2"),
            ("Été", "été"),
            ("ß", "SS"),
        ] {
            assert!(dirs(&Manifest::from([
                (a.into(), "a".repeat(64)),
                (b.into(), "b".repeat(64))
            ]))
            .is_err())
        }
        for h in ["a".repeat(63), "A".repeat(64), "g".repeat(64)] {
            assert!(dirs(&Manifest::from([("nom".into(), h)])).is_err())
        }
        let f = Fixture::new();
        assert!(deploy(&f.src, &f.base.join("Autre"), &f.files).is_err());
        assert!(deploy(&f.src, &f.src, &f.files).is_err());
        assert!(deploy(&f.src, &f.src.join("WAPTEXT"), &f.files).is_err());
        assert!(deploy(&f.src, &f.target, &Manifest::new()).is_err());
        assert!(!f.target.exists());
    }
    #[test]
    fn partial_legacy_bad_marker_and_traversal() {
        let f = Fixture::new();
        for n in &LEGACY[..3] {
            write(&f.target, n, b"test");
        }
        assert!(f.deploy().is_err());
        for v in [
            "{",
            "{}",
            "null",
            r#"{"owner":"third-party","files":{},"dirs":[]}"#,
        ] {
            write(&f.target, MARK, v.as_bytes());
            let before = snapshot(&f.target);
            assert!(f.deploy().is_err());
            assert!(f.remove().is_err());
            assert_eq!(snapshot(&f.target), before)
        }
        for v in [
            json!({"owner":OWNER,"files":{"../inconnu":"a".repeat(64)},"dirs":[]}),
            json!({"owner":OWNER,"files":f.files,"dirs":["Autre"]}),
            json!({"owner":OWNER,"files":f.files,"dirs":["Web","Web"]}),
        ] {
            write(&f.target, MARK, v.to_string().as_bytes());
            assert!(f.deploy().is_err());
            assert!(f.remove().is_err())
        }
        assert!(f.siblings().is_empty());
    }
    #[test]
    fn ambiguous_marker_and_late_files() {
        let f = Fixture::new();
        f.deploy().unwrap();
        let marker = fs::read_to_string(f.target.join(MARK)).unwrap();
        for dup in [
            format!(r#"{{"owner":"tiers",{}"#, &marker[1..]),
            marker.replace(r#""files":{"#, r#""files":{"WAPTEXT.exe":"autre","#),
        ] {
            write(&f.target, MARK, dup.as_bytes());
            assert!(f.deploy().is_err());
            assert!(f.remove().is_err())
        }
        let root = f.base.join("late");
        write(&root, "test", b"essai");
        let before = inventory(&root).unwrap();
        let new = write(&root, "inattendu", b"intact");
        assert!(clean_known(&root, before).is_err());
        assert_eq!(fs::read(new).unwrap(), b"intact");
    }
    #[test]
    fn source_mismatch_precedes_any_change() {
        let f = Fixture::new();
        f.legacy();
        let before = snapshot(&f.target);
        write(&f.src, "WAPTEXT.exe", b"corrompu");
        assert!(f.deploy().is_err());
        fs::remove_file(f.src.join("WAPTEXT.exe")).unwrap();
        assert!(f.deploy().is_err());
        write(&f.src, "WAPTEXT.exe", b"exe de test");
        write(&f.src, "extra", b"inconnu");
        assert!(f.deploy().is_err());
        assert_eq!(snapshot(&f.target), before);
        assert!(f.siblings().is_empty());
    }
    #[test]
    fn failed_audit_and_locked_directories_roll_back() {
        let f = Fixture::new();
        f.legacy();
        let before = snapshot(&f.target);
        for name in ["move", "audit"] {
            for point in 1..=2 {
                FAULT.with(|slot| slot.set(Some((name, point))));
                assert_eq!(f.deploy().unwrap_err(), "Échec simulé");
                assert_eq!(snapshot(&f.target), before);
                assert!(f.siblings().is_empty());
            }
        }
        f.deploy().unwrap();
        write(&f.target, "mod/nouveau", b"ajout");
        write(&f.target, "autre", b"perso");
        let before = snapshot(&f.target);
        let siblings = f.siblings();
        FAULT.with(|slot| slot.set(Some(("move", 3))));
        assert_eq!(f.remove().unwrap_err(), "Échec simulé");
        assert_eq!(snapshot(&f.target), before);
        assert_eq!(f.siblings(), siblings);
    }
    #[cfg(unix)]
    #[test]
    fn links_in_source_target_and_ancestors_refused() {
        use std::os::unix::fs::symlink;
        let f = Fixture::new();
        let outside = f.base.join("externe");
        let untouched = write(&outside, "secret", b"intact");
        symlink(&outside, &f.target).unwrap();
        assert!(f.deploy().is_err());
        fs::remove_file(&f.target).unwrap();
        symlink(&outside, f.base.join("lien")).unwrap();
        assert!(deploy(&f.src, &f.base.join("lien/WAPTEXT"), &f.files).is_err());
        let file = f.src.join("WAPTEXT.exe");
        fs::remove_file(&file).unwrap();
        symlink(&untouched, &file).unwrap();
        assert!(f.deploy().is_err());
        fs::remove_file(&file).unwrap();
        fs::hard_link(&untouched, &file).unwrap();
        assert!(f.deploy().is_err());
        fs::remove_file(&file).unwrap();
        write(&f.src, "WAPTEXT.exe", b"exe de test");
        f.deploy().unwrap();
        symlink(&outside, f.target.join("externe")).unwrap();
        assert!(f.audit().is_err());
        assert!(f.deploy().is_err());
        assert!(f.remove().is_err());
        assert_eq!(fs::read(untouched).unwrap(), b"intact");
    }
}
