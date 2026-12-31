//! Données gardées sur ce PC, protégées par Windows : relevé du parc, résumés, notes, garanties.
//! Un fichier par usage et par propriétaire. Un autre profil Windows ou un autre PC ne peut pas le lire,
//! et un fichier déplacé vers un autre usage ou un autre propriétaire est refusé.
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use ring::digest::{digest, SHA256};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use zeroize::Zeroizing;

type Res<T> = Result<T, String>;
type Cipher = fn(&[u8]) -> Res<Vec<u8>>;
const HEAD: &str = "WAPTEXT-Donnees-1";
const LIMIT: usize = 64 * 1024 * 1024;
const FOLDER: &str = "Donnees";
const UNREADABLE: &str = "Ce fichier local est illisible. Effacez-le dans Réglages pour repartir.";
const REFUSED: &str = "Écriture locale impossible. Vérifiez le disque et le dossier du profil.";

/// Liste fermée : aucun nom de fichier ne vient de la page.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub(crate) enum Usage {
    /// Dernier relevé complet du parc, avec les noms.
    Parc,
    /// Dernier relevé d’un jour précédent.
    Veille,
    /// Un résumé par jour, sans aucun nom.
    Resumes,
    /// Écran, filtres et tri de la dernière séance.
    Reprise,
    /// Notes, étiquettes et rappels.
    Carnet,
    /// Date d’achat et fin de garantie par numéro de série.
    Garanties,
    /// Dernières commandes de la console.
    Console,
}
impl Usage {
    pub(crate) const ALL: [Self; 7] = [
        Self::Parc,
        Self::Veille,
        Self::Resumes,
        Self::Reprise,
        Self::Carnet,
        Self::Garanties,
        Self::Console,
    ];
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Parc => "parc",
            Self::Veille => "veille",
            Self::Resumes => "resumes",
            Self::Reprise => "reprise",
            Self::Carnet => "carnet",
            Self::Garanties => "garanties",
            Self::Console => "console",
        }
    }
}

pub(crate) struct Kept {
    pub value: Value,
    pub written: Option<SystemTime>,
}
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub usage: Usage,
    pub bytes: u64,
    pub written: Option<SystemTime>,
}

pub(crate) struct Coffre {
    dir: PathBuf,
    seal: Cipher,
    open: Cipher,
}

fn plain_file(path: &Path) -> Res<Option<std::fs::Metadata>> {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(UNREADABLE.into()),
    };
    if !meta.is_file() || redirected(&meta) {
        return Err(UNREADABLE.into());
    }
    Ok(Some(meta))
}
fn redirected(meta: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    meta.is_symlink()
}
// Le propriétaire (serveur et compte) ne se lit pas dans le nom du fichier.
fn mark(owner: &str) -> String {
    let hash = digest(&SHA256, owner.to_lowercase().as_bytes());
    URL_SAFE_NO_PAD.encode(&hash.as_ref()[..18])
}
fn head(usage: Usage, owner: &str) -> String {
    format!("{HEAD}\n{}\n{}\n", usage.name(), mark(owner))
}

impl Coffre {
    #[cfg(all(windows, not(test)))]
    pub(crate) fn profile() -> Res<Self> {
        let dir = crate::profile::config()?
            .parent()
            .ok_or(REFUSED)?
            .join(FOLDER);
        match std::fs::symlink_metadata(&dir) {
            Ok(meta) if meta.is_dir() && !redirected(&meta) => (),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            _ => return Err(REFUSED.into()),
        }
        Ok(Self {
            dir,
            seal: crate::native::seal_bytes,
            open: crate::native::unseal_bytes,
        })
    }
    #[cfg(not(any(windows, test)))]
    pub(crate) fn profile() -> Res<Self> {
        Err("Données locales disponibles sous Windows.".into())
    }
    /// Les essais écrivent dans un dossier propre à leur fil, effacé à la fin, jamais dans le profil.
    #[cfg(test)]
    pub(crate) fn profile() -> Res<Self> {
        Ok(essais::coffre())
    }

    fn path(&self, usage: Usage, owner: &str) -> PathBuf {
        self.dir.join(format!("{}-{}.bin", usage.name(), mark(owner)))
    }
    fn load(&self, path: &Path, usage: Usage, owner: &str) -> Res<Option<Kept>> {
        let Some(meta) = plain_file(path)? else {
            return Ok(None);
        };
        if meta.len() as usize > LIMIT + 4096 {
            return Err(UNREADABLE.into());
        }
        let raw = std::fs::read(path).map_err(|_| UNREADABLE)?;
        let text = Zeroizing::new((self.open)(&raw).map_err(|_| UNREADABLE)?);
        let body = text
            .strip_prefix(head(usage, owner).as_bytes())
            .ok_or(UNREADABLE)?;
        Ok(Some(Kept {
            value: serde_json::from_slice(body).map_err(|_| UNREADABLE)?,
            written: meta.modified().ok(),
        }))
    }
    /// `None` : rien n’a été gardé. Un fichier illisible est une erreur, jamais une absence.
    pub(crate) fn read(&self, usage: Usage, owner: &str) -> Res<Option<Kept>> {
        self.load(&self.path(usage, owner), usage, owner)
    }
    /// Remplace le contenu d’un seul coup, puis relit le fichier avant d’annoncer un succès.
    pub(crate) fn write(&self, usage: Usage, owner: &str, value: &Value) -> Res<u64> {
        let mut text = Zeroizing::new(head(usage, owner).into_bytes());
        serde_json::to_writer(&mut *text, value).map_err(|_| REFUSED)?;
        if text.len() > LIMIT {
            return Err("Données locales trop volumineuses. Rien n’a été écrit.".into());
        }
        let path = self.path(usage, owner);
        // Un lien posé à la place du fichier ne doit pas rediriger l’écriture.
        let previous = plain_file(&path)?.is_some();
        let sealed = (self.seal)(&text).map_err(|_| REFUSED)?;
        let copy = path.with_extension("avant");
        let _ = std::fs::remove_file(&copy);
        if previous {
            std::fs::copy(&path, &copy).map_err(|_| REFUSED)?;
        }
        let kept = crate::profile::atomic_write(&path, &sealed)
            .map_err(|_| REFUSED.to_owned())
            .and_then(|_| self.load(&path, usage, owner))
            .is_ok_and(|kept| kept.is_some_and(|k| &k.value == value));
        if !kept {
            // La version précédente vaut mieux qu’un fichier dont la relecture échoue.
            if previous {
                let _ = std::fs::rename(&copy, &path);
            } else {
                let _ = std::fs::remove_file(&path);
            }
            return Err(REFUSED.into());
        }
        let _ = std::fs::remove_file(&copy);
        Ok(sealed.len() as u64)
    }
    pub(crate) fn erase(&self, usage: Usage, owner: &str) -> Res<()> {
        remove(&self.path(usage, owner))
    }
    /// Tous les propriétaires d’un usage : ce que ce PC garde, quel que soit le compte WAPT.
    pub(crate) fn erase_all(&self, usages: &[Usage]) -> Res<usize> {
        let mut count = 0;
        for (path, entry) in self.files()? {
            if usages.contains(&entry.usage) {
                remove(&path)?;
                count += 1
            }
        }
        Ok(count)
    }
    pub(crate) fn entries(&self) -> Res<Vec<Entry>> {
        let mut list: Vec<_> = self.files()?.into_iter().map(|(_, e)| e).collect();
        list.sort_by(|a, b| a.usage.cmp(&b.usage).then(b.written.cmp(&a.written)));
        Ok(list)
    }
    fn files(&self) -> Res<Vec<(PathBuf, Entry)>> {
        let list = match std::fs::read_dir(&self.dir) {
            Ok(list) => list,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(_) => return Err(UNREADABLE.into()),
        };
        let mut out = vec![];
        for item in list {
            let item = item.map_err(|_| UNREADABLE)?;
            let name = item.file_name();
            // Un fichier qui n’est pas à nous n’est ni compté ni effacé.
            let Some(usage) = name.to_str().and_then(owned) else {
                continue;
            };
            let Ok(meta) = std::fs::symlink_metadata(item.path()) else {
                continue;
            };
            if meta.is_file() && !redirected(&meta) {
                let entry = Entry {
                    usage,
                    bytes: meta.len(),
                    written: meta.modified().ok(),
                };
                out.push((item.path(), entry))
            }
        }
        Ok(out)
    }
}
fn owned(name: &str) -> Option<Usage> {
    let (usage, mark) = name.strip_suffix(".bin")?.split_once('-')?;
    let valid = mark.len() == 24
        && mark
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b));
    Usage::ALL.into_iter().find(|u| valid && u.name() == usage)
}
fn remove(path: &Path) -> Res<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err("Effacement impossible. Fermez les autres fenêtres WAPTEXT.".into()),
    }
}

#[cfg(test)]
pub(crate) mod essais {
    use super::*;
    struct Dossier(PathBuf);
    impl Drop for Dossier {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn neuf() -> Dossier {
        use std::sync::atomic::{AtomicU32, Ordering};
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        Dossier(std::env::temp_dir().join(format!("wx-coffre-{}-{n}", std::process::id())))
    }
    thread_local!(static ICI: Dossier = neuf());
    // Un masque suffit à prouver qu’aucun nom ne reste en clair et qu’un fichier abîmé est refusé.
    fn seal(data: &[u8]) -> Res<Vec<u8>> {
        let sum = digest(&SHA256, data);
        Ok([sum.as_ref(), &data.iter().map(|b| b ^ 0x5a).collect::<Vec<_>>()].concat())
    }
    fn open(data: &[u8]) -> Res<Vec<u8>> {
        let (sum, body) = data.split_at_checked(32).ok_or("court")?;
        let text: Vec<_> = body.iter().map(|b| b ^ 0x5a).collect();
        (digest(&SHA256, &text).as_ref() == sum)
            .then_some(text)
            .ok_or_else(|| "abîmé".into())
    }
    pub(crate) fn coffre() -> Coffre {
        ICI.with(|d| Coffre {
            dir: d.0.join(FOLDER),
            seal,
            open,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const OWNER: &str = "https://wapt.exemple.test\nEXEMPLE\\technicien";

    #[test]
    fn un_contenu_garde_se_relit_a_l_identique_et_rien_n_est_en_clair() {
        let c = Coffre::profile().unwrap();
        assert!(c.read(Usage::Carnet, OWNER).unwrap().is_none());
        let value = json!({"notes":[{"uuid":"A-1","text":"Écran à changer"}]});
        let bytes = c.write(Usage::Carnet, OWNER, &value).unwrap();
        let kept = c.read(Usage::Carnet, OWNER).unwrap().unwrap();
        assert_eq!(kept.value, value);
        assert!(kept.written.is_some());
        let path = c.path(Usage::Carnet, OWNER);
        let raw = std::fs::read(&path).unwrap();
        assert_eq!(raw.len() as u64, bytes);
        for word in ["changer", "WAPTEXT", "technicien"] {
            assert!(!String::from_utf8_lossy(&raw).contains(word));
        }
        let name = path.file_name().unwrap().to_str().unwrap();
        assert!(!name.contains("exemple") && !name.contains("technicien"));
        assert_eq!(owned(name), Some(Usage::Carnet));
        // Le compte s’écrit parfois avec une autre casse : c’est le même propriétaire.
        assert!(c.read(Usage::Carnet, &OWNER.to_uppercase()).unwrap().is_some());
        assert!(c.read(Usage::Carnet, "autre").unwrap().is_none());
        assert!(c.read(Usage::Garanties, OWNER).unwrap().is_none());
    }
    #[test]
    fn un_fichier_abime_ou_deplace_est_une_erreur_pas_une_absence() {
        let c = Coffre::profile().unwrap();
        c.write(Usage::Parc, OWNER, &json!({"hosts":[1,2]})).unwrap();
        let parc = c.path(Usage::Parc, OWNER);
        for cible in [c.path(Usage::Veille, OWNER), c.path(Usage::Parc, "autre")] {
            std::fs::copy(&parc, cible).unwrap();
        }
        assert_eq!(c.read(Usage::Veille, OWNER).err().unwrap(), UNREADABLE);
        assert_eq!(c.read(Usage::Parc, "autre").err().unwrap(), UNREADABLE);
        let mut raw = std::fs::read(&parc).unwrap();
        raw[40] ^= 1;
        std::fs::write(&parc, raw).unwrap();
        assert_eq!(c.read(Usage::Parc, OWNER).err().unwrap(), UNREADABLE);
        std::fs::write(&parc, b"").unwrap();
        assert_eq!(c.read(Usage::Parc, OWNER).err().unwrap(), UNREADABLE);
        // Réécrire répare, sans rien demander d’autre.
        c.write(Usage::Parc, OWNER, &json!([])).unwrap();
        assert_eq!(c.read(Usage::Parc, OWNER).unwrap().unwrap().value, json!([]));
    }
    #[test]
    fn un_echec_d_ecriture_garde_la_version_precedente() {
        let mut c = Coffre::profile().unwrap();
        c.write(Usage::Garanties, OWNER, &json!({"v":1})).unwrap();
        let honnete = c.seal;
        c.seal = |_| Err("refus".into());
        assert_eq!(c.write(Usage::Garanties, OWNER, &json!({"v":2})).unwrap_err(), REFUSED);
        // Le disque accepte l’écriture mais rend autre chose à la relecture.
        c.seal = |_| Ok(vec![0; 64]);
        assert_eq!(c.write(Usage::Garanties, OWNER, &json!({"v":2})).unwrap_err(), REFUSED);
        c.seal = honnete;
        assert_eq!(c.read(Usage::Garanties, OWNER).unwrap().unwrap().value, json!({"v":1}));
        assert!(!c.path(Usage::Garanties, OWNER).with_extension("avant").exists());
        // Sans version précédente, un échec ne laisse aucun fichier.
        c.seal = |_| Ok(vec![0; 64]);
        assert!(c.write(Usage::Resumes, OWNER, &json!({})).is_err());
        assert!(c.read(Usage::Resumes, OWNER).unwrap().is_none());
    }
    #[test]
    fn effacer_ne_touche_que_les_usages_choisis_et_jamais_un_fichier_etranger() {
        let c = Coffre::profile().unwrap();
        for usage in [Usage::Parc, Usage::Veille, Usage::Carnet] {
            c.write(usage, OWNER, &json!(usage.name())).unwrap();
        }
        c.write(Usage::Parc, "autre compte", &json!(1)).unwrap();
        let etranger = c.dir.join("parc-notes.bin");
        std::fs::write(&etranger, b"a moi").unwrap();
        let usages: Vec<_> = c.entries().unwrap().iter().map(|e| e.usage).collect();
        assert_eq!(usages, [Usage::Parc, Usage::Parc, Usage::Veille, Usage::Carnet]);
        assert_eq!(c.erase_all(&[Usage::Parc, Usage::Veille]).unwrap(), 3);
        assert!(c.read(Usage::Parc, OWNER).unwrap().is_none());
        assert_eq!(c.read(Usage::Carnet, OWNER).unwrap().unwrap().value, json!("carnet"));
        c.erase(Usage::Carnet, OWNER).unwrap();
        c.erase(Usage::Carnet, OWNER).unwrap();
        assert!(c.entries().unwrap().is_empty());
        assert_eq!(std::fs::read(&etranger).unwrap(), b"a moi");
    }
    #[cfg(unix)]
    #[test]
    fn un_lien_pose_a_la_place_du_fichier_est_refuse() {
        let c = Coffre::profile().unwrap();
        c.write(Usage::Parc, OWNER, &json!(1)).unwrap();
        let cible = c.dir.join("cible");
        std::fs::write(&cible, b"intact").unwrap();
        let path = c.path(Usage::Reprise, OWNER);
        std::os::unix::fs::symlink(&cible, &path).unwrap();
        assert!(c.read(Usage::Reprise, OWNER).is_err());
        assert!(c.write(Usage::Reprise, OWNER, &json!(2)).is_err());
        assert_eq!(c.erase_all(&[Usage::Reprise]).unwrap(), 0);
        assert_eq!(std::fs::read(&cible).unwrap(), b"intact");
    }
    #[test]
    fn dix_mille_fiches_tiennent_et_se_relisent_vite() {
        let c = Coffre::profile().unwrap();
        let hosts: Vec<_> = (0..10_000)
            .map(|i| json!({"name":format!("PC-{i}"),"fqdn":format!("pc-{i}.exemple.test"),"note":"x".repeat(500)}))
            .collect();
        let value = json!({"hosts":hosts});
        let start = std::time::Instant::now();
        c.write(Usage::Parc, OWNER, &value).unwrap();
        assert_eq!(c.read(Usage::Parc, OWNER).unwrap().unwrap().value, value);
        assert!(start.elapsed().as_secs() < 20);
        let trop = json!("x".repeat(LIMIT));
        assert!(c.write(Usage::Veille, OWNER, &trop).unwrap_err().contains("volumineuses"));
        assert!(c.read(Usage::Veille, OWNER).unwrap().is_none());
    }
    #[cfg(windows)]
    #[test]
    fn la_protection_de_windows_fait_l_aller_retour() {
        let mut c = Coffre::profile().unwrap();
        c.seal = crate::native::seal_bytes;
        c.open = crate::native::unseal_bytes;
        let value = json!({"hosts":vec!["PC-1";4000]});
        c.write(Usage::Parc, OWNER, &value).unwrap();
        assert_eq!(c.read(Usage::Parc, OWNER).unwrap().unwrap().value, value);
        let path = c.path(Usage::Parc, OWNER);
        assert!(!String::from_utf8_lossy(&std::fs::read(&path).unwrap()).contains("PC-1"));
        std::fs::write(&path, b"PC-1").unwrap();
        assert_eq!(c.read(Usage::Parc, OWNER).err().unwrap(), UNREADABLE);
    }
}
