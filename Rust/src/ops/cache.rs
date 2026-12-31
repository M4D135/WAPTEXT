//! Paquets gardés par l’agent WAPT dans son dossier de cache : volume lu, puis vidage après un aperçu.
//! Seuls les fichiers .wapt de ce dossier sont visés, un par un, sans jamais suivre un lien.
#![cfg_attr(not(any(windows, test)), allow(dead_code))]
use super::*;
use std::{fs, io, path::Path, time::SystemTime};

const CHANGED: &str = "Le cache a changé depuis l’aperçu. Relisez-le. Rien n’a été supprimé.";

#[derive(PartialEq)]
struct Package {
    name: String,
    size: u64,
    at: Option<SystemTime>,
}
pub(super) fn redirected(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    meta.is_symlink()
}
pub(super) fn ms(at: Option<SystemTime>) -> Option<u64> {
    at?.duration_since(SystemTime::UNIX_EPOCH).ok().and_then(|d| u64::try_from(d.as_millis()).ok())
}
/// Un nom rendu par le poste reste un simple nom : ni séparateur, ni chemin, ni flux caché.
pub(super) fn package(name: &str) -> bool {
    name.len() > 5 && name.to_ascii_lowercase().ends_with(".wapt") && !name.contains(['/', '\\', ':']) && !name.chars().any(char::is_control)
}
fn inspect(path: &Path, name: &str) -> io::Result<Option<Package>> {
    let meta = fs::symlink_metadata(path)?;
    Ok((meta.is_file() && !redirected(&meta)).then(|| Package { name: name.into(), size: meta.len(), at: meta.modified().ok() }))
}
fn list(dir: &Path, stop: Stop<'_>) -> Res<Vec<Package>> {
    let fail = |_| "Lecture du cache impossible. Vérifiez le réseau et vos droits.".to_owned();
    let mut out = vec![];
    for entry in fs::read_dir(dir).map_err(fail)? {
        check(stop)?;
        let entry = entry.map_err(fail)?;
        // Un nom illisible n’est ni compté ni supprimé.
        let Ok(name) = entry.file_name().into_string() else { continue };
        if package(&name) {
            out.extend(inspect(&entry.path(), &name).map_err(fail)?);
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}
fn sum(list: &[Package]) -> Value {
    json!({"count":list.len(),"bytes":list.iter().map(|p| p.size).sum::<u64>(),"oldest":ms(list.iter().filter_map(|p| p.at).min())})
}
fn volume(bytes: u64) -> String {
    let mib = bytes as f64 / 1048576.;
    let (n, unit) = if mib < 1024. { (mib, "Mio") } else { (mib / 1024., "Gio") };
    format!("{n:.1} {unit}").replace('.', ",")
}
fn packages(n: u64) -> String {
    format!("{n} paquet{}", if n > 1 { "s" } else { "" })
}
/// Question de confirmation, d’après l’inventaire affiché. Le dossier doit être celui de ce poste.
pub(crate) fn question(name: &str, seen: &Value) -> Res<String> {
    const UNREAD: &str = "Lisez le cache de ce poste avant de le vider. Rien n’a été supprimé.";
    let path = seen["path"].as_str().filter(|p| p.len() <= 1024 && !p.chars().any(char::is_control)).ok_or(UNREAD)?;
    let root = format!(r"\\{name}\c$\");
    if !path.get(..root.len()).is_some_and(|p| p.eq_ignore_ascii_case(&root)) {
        return Err(UNREAD.into());
    }
    match (seen["count"].as_u64(), seen["bytes"].as_u64()) {
        (Some(0), Some(_)) => Err("Ce cache est déjà vide. Rien n’a été supprimé.".into()),
        (Some(count), Some(bytes)) => Ok(format!("Vider le cache WAPT de {name} ? {}, {} dans {path}.", packages(count), volume(bytes))),
        _ => Err(UNREAD.into()),
    }
}
/// `seen` : chemin, nombre et volume affichés dans l’aperçu. Un écart, et rien n’est supprimé.
pub(super) fn purge(dir: &Path, seen: &Value, stop: Stop<'_>) -> Res<Value> {
    let before = list(dir, stop)?;
    let now = sum(&before);
    if seen["path"].as_str() != dir.to_str() || seen["count"] != now["count"] || seen["bytes"] != now["bytes"] {
        return Err(CHANGED.into());
    }
    if before.is_empty() {
        return Err("Ce cache est déjà vide. Rien n’a été supprimé.".into());
    }
    let (mut removed, mut freed, mut problem) = (0u64, 0u64, None);
    for p in &before {
        if stop() {
            problem = Some("Vidage interrompu.".into());
            break;
        }
        let path = dir.join(&p.name);
        let result = match inspect(&path, &p.name) {
            Ok(Some(now)) if &now == p => {
                crate::effects::sending();
                let erased = fs::remove_file(&path);
                if erased.is_ok() {
                    crate::effects::confirmed();
                } else {
                    crate::effects::refused();
                }
                erased.map_err(|_| "suppression refusée, fichier peut-être utilisé par l’agent")
            }
            // Téléchargement en cours ou fichier remplacé depuis la lecture.
            _ => Err("fichier modifié pendant le vidage"),
        };
        if let Err(why) = result {
            problem = Some(format!("Arrêt sur {} : {why}.", safe(&p.name)));
            break;
        }
        removed += 1;
        freed += p.size;
    }
    let mut message = format!("{} sur {} supprimé{}, {} libérés.", packages(removed), before.len(), if removed > 1 { "s" } else { "" }, volume(freed));
    if let Some(p) = &problem {
        if removed == 0 {
            return Err(format!("{p} Rien n’a été supprimé."));
        }
        message = format!("{p} {message}");
    }
    // Un vidage arrêté en route a déjà supprimé des paquets : il n’est ni réussi ni sans effet.
    let mut out = json!({"removed":removed,"freed":freed,"complete":problem.is_none(),"message":message,"Confirmed":true,"Partial":problem.is_some()});
    // Le volume final est relu, jamais déduit.
    match list(dir, &|| false) {
        Ok(left) => out["left"] = sum(&left),
        Err(e) => out["warning"] = json!(format!("Volume restant non relu. {e}")),
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Dossier(std::path::PathBuf);
    impl Drop for Dossier {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    impl Dossier {
        fn new(name: &str, files: &[(&str, usize)]) -> Self {
            let dir = std::env::temp_dir().join(format!("wx-cache-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(dir.join("sous.wapt")).unwrap();
            for (n, size) in files {
                fs::write(dir.join(n), vec![0; *size]).unwrap();
            }
            Self(dir)
        }
        fn seen(&self) -> Value {
            let mut v = sum(&list(&self.0, &|| false).unwrap());
            v["path"] = json!(self.0.to_str().unwrap());
            v
        }
        fn names(&self) -> Vec<String> {
            let mut l: Vec<_> = fs::read_dir(&self.0).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
            l.sort();
            l
        }
    }
    const FILES: &[(&str, usize)] = &[("a.wapt", 1048576), ("B.WAPT", 1048576), ("notes.txt", 10), (".wapt", 5), ("c.wapt.part", 5)];

    #[test]
    fn seuls_les_paquets_du_dossier_sont_supprimes() {
        let d = Dossier::new("simple", FILES);
        assert_eq!((d.seen()["count"].clone(), d.seen()["bytes"].clone()), (json!(2), json!(2097152)));
        assert!(d.seen()["oldest"].as_u64().unwrap() > 1_600_000_000_000);
        let out = purge(&d.0, &d.seen(), &|| false).unwrap();
        assert_eq!((out["removed"].clone(), out["freed"].clone(), out["complete"].clone(), out["left"]["count"].clone()), (json!(2), json!(2097152), json!(true), json!(0)));
        assert_eq!(out["message"], "2 paquets sur 2 supprimés, 2,0 Mio libérés.");
        assert_eq!(d.names(), [".wapt", "c.wapt.part", "notes.txt", "sous.wapt"]);
        assert!(purge(&d.0, &d.seen(), &|| false).unwrap_err().contains("déjà vide"));
    }
    #[test]
    fn un_cache_change_depuis_l_apercu_reste_intact() {
        let d = Dossier::new("change", FILES);
        let seen = d.seen();
        let with = |k: &str, v: Value| { let mut s = seen.clone(); s[k] = v; s };
        for bad in [with("count", json!(3)), with("bytes", json!(1)), with("path", json!("C:\\ailleurs")), json!(null), json!({})] {
            assert_eq!(purge(&d.0, &bad, &|| false).unwrap_err(), CHANGED);
        }
        fs::write(d.0.join("nouveau.wapt"), b"x").unwrap();
        assert_eq!(purge(&d.0, &seen, &|| false).unwrap_err(), CHANGED);
        assert_eq!(d.names().len(), 7);
    }
    #[test]
    fn une_interruption_garde_le_reste_et_le_dit() {
        let d = Dossier::new("stop", &[("a.wapt", 10), ("b.wapt", 10), ("c.wapt", 10)]);
        let seen = d.seen();
        let asked = std::cell::Cell::new(0);
        // Trois lectures du dossier, puis la première suppression, puis l’arrêt demandé.
        let out = purge(&d.0, &seen, &|| { asked.set(asked.get() + 1); asked.get() > 5 }).unwrap();
        assert_eq!((out["removed"].clone(), out["complete"].clone(), out["left"]["count"].clone()), (json!(1), json!(false), json!(2)));
        assert!(out["message"].as_str().unwrap().starts_with("Vidage interrompu. 1 paquet sur 3 supprimé, "));
        assert_eq!(out["Partial"], true);
    }
    /// Un premier fichier refusé n’a rien changé. Un refus plus loin garde la partie faite et s’arrête là.
    #[cfg(unix)]
    #[test]
    fn un_fichier_refuse_arrete_le_vidage() {
        use std::os::unix::fs::PermissionsExt;
        let d = Dossier::new("refus", &[("a.wapt", 10), ("b.wapt", 10)]);
        let seen = d.seen();
        let lock = |mode| fs::set_permissions(&d.0, fs::Permissions::from_mode(mode)).unwrap();
        lock(0o555);
        let e = purge(&d.0, &seen, &|| false).unwrap_err();
        lock(0o755);
        assert!(e.starts_with("Arrêt sur a.wapt : suppression refusée") && e.ends_with("Rien n’a été supprimé."), "{e}");
        assert_eq!(d.seen()["count"], 2);
        // Refus au deuxième : le dossier se ferme entre les deux suppressions.
        let asked = std::cell::Cell::new(0);
        let out = purge(&d.0, &seen, &|| {
            asked.set(asked.get() + 1);
            if asked.get() == 5 {
                lock(0o555);
            }
            false
        });
        lock(0o755);
        let out = out.unwrap();
        assert_eq!((out["removed"].clone(), out["Partial"].clone(), out["left"]["count"].clone()), (json!(1), json!(true), json!(1)));
        assert!(out["message"].as_str().unwrap().starts_with("Arrêt sur b.wapt"), "{out}");
    }
    #[test]
    fn la_question_decrit_l_inventaire_de_ce_poste() {
        let seen = |path: &str| json!({"path":path,"count":12,"bytes":3_650_722_201u64});
        let good = seen(r"\\PC-01\C$\Program Files\wapt\cache");
        assert_eq!(question("PC-01", &good).unwrap(), r"Vider le cache WAPT de PC-01 ? 12 paquets, 3,4 Gio dans \\PC-01\C$\Program Files\wapt\cache.");
        assert!(question("PC-02", &good).is_err());
        let with = |k: &str, v: Value| { let mut s = good.clone(); s[k] = v; s };
        for bad in [with("count", json!(null)), with("bytes", json!("5")), with("path", json!(r"C:\wapt\cache")), with("path", json!("\\\\PC-01\\c$\\x\ny")), json!(null)] {
            assert!(question("PC-01", &bad).unwrap_err().contains("Lisez le cache"), "{bad}");
        }
        assert!(question("PC-01", &with("count", json!(0))).unwrap_err().contains("déjà vide"));
        assert!(question("PC-01", &with("count", json!(1))).unwrap().contains(" ? 1 paquet, "));
    }
    #[cfg(unix)]
    #[test]
    fn un_lien_n_est_jamais_suivi() {
        let (d, other) = (Dossier::new("lien", &[("a.wapt", 10)]), Dossier::new("cible", &[("precieux.wapt", 10)]));
        std::os::unix::fs::symlink(other.0.join("precieux.wapt"), d.0.join("lien.wapt")).unwrap();
        assert_eq!(d.seen()["count"], 1);
        purge(&d.0, &d.seen(), &|| false).unwrap();
        assert!(d.names().contains(&"lien.wapt".to_owned()) && other.names().contains(&"precieux.wapt".to_owned()));
    }
}
