//! WADS 2.6.1 / 2.7 — préparation locale uniquement.
//! https://www.wapt.fr/fr/doc-2.6/wapt-wads.html §8.4.3
//! https://www.wapt.fr/fr/doc-2.7/wapt-wads.html §9.4.1
//! https://www.wapt.fr/fr/doc-2.6/wapt-server-advanced-configuration.html (wads_folder)
//! Les noms de routes de démarrage présents dans les exemples nginx ne constituent
//! pas un contrat d'administration. Aucun accès HTTP ou lancement de déploiement.
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Component, Path};

fn host(row: &Value) -> Option<String> {
    let s = ["hostname", "name", "computer_name"]
        .iter()
        .find_map(|k| row.get(k)?.as_str().filter(|v| !v.is_empty()))?;
    // Noms Windows courts. Ne jamais tronquer un FQDN pour résoudre une ambiguïté.
    if s.len() > 15
        || s.eq_ignore_ascii_case("localhost")
        || s.starts_with('-')
        || s.ends_with('-')
        || !s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        || !s.bytes().any(|b| b.is_ascii_alphabetic())
    {
        return None;
    }
    Some(s.to_string())
}
fn mac(s: &str) -> Option<String> {
    let mut raw = String::new();
    if s.len() == 12 {
        raw.push_str(s);
    } else {
        let (sep, width) = if s.len() == 14 {
            ('.', 4)
        } else if s.contains(':') {
            (':', 2)
        } else {
            ('-', 2)
        };
        for part in s.split(sep) {
            if part.len() != width {
                return None;
            }
            raw.push_str(part);
        }
    }
    if raw.len() != 12
        || !raw.bytes().all(|b| b.is_ascii_hexdigit())
        || raw == "000000000000"
        || u8::from_str_radix(&raw[..2], 16).ok()? & 1 != 0
    {
        return None;
    }
    Some(
        (0..6)
            .map(|i| raw[i * 2..i * 2 + 2].to_ascii_lowercase())
            .collect::<Vec<_>>()
            .join(":"),
    )
}

fn addresses(row: &Value) -> (HashSet<String>, bool) {
    let mut found = HashSet::new();
    let mut bad = false;
    for key in ["mac_addresses", "mac", "macs"] {
        let Some(v) = row.get(key) else { continue };
        if v.is_null() {
            continue;
        }
        let parts = match v {
            Value::Array(xs) => xs.as_slice(),
            _ => std::slice::from_ref(v),
        };
        for part in parts {
            let Some(s) = part.as_str() else {
                bad = true;
                continue;
            };
            for token in s
                .split([',', ';', '|', ' ', '\t', '\n', '\r'])
                .filter(|v| !v.is_empty())
            {
                if let Some(normalized) = mac(token) {
                    found.insert(normalized);
                } else {
                    bad = true
                }
            }
        }
    }
    (found, bad)
}

/// Prépare une liste minimale en mémoire. Un conflit invalide toutes les lignes
/// concernées et bloque la génération du fichier entier.
pub fn prepare(hosts: &[Value]) -> Result<Value, String> {
    if hosts.is_empty() {
        return Err("Sélectionnez au moins un poste pour WADS.".into());
    }
    let mut names = HashMap::<String, usize>::new();
    let mut macs = HashMap::<String, usize>::new();
    let mut rows = Vec::with_capacity(hosts.len());
    for r in hosts {
        let name = host(r);
        let (set, bad) = addresses(r);
        if let Some(n) = &name {
            *names.entry(n.to_ascii_lowercase()).or_default() += 1
        }
        for m in &set {
            *macs.entry(m.clone()).or_default() += 1
        }
        rows.push((name, set, bad));
    }
    let mut issues = Vec::new();
    let mut csv = String::from("hostname;mac_addresses\r\n");
    for (i, (name, set, bad)) in rows.into_iter().enumerate() {
        let mut reasons = Vec::new();
        if let Some(n) = &name {
            if names[&n.to_ascii_lowercase()] > 1 {
                reasons.push("Nom en double")
            }
        } else {
            reasons.push("Nom Windows court requis (1 à 15 caractères)")
        }
        if bad {
            reasons.push("Adresse MAC invalide, nulle ou multicast")
        }
        if set.is_empty() && !bad {
            reasons.push("Adresse MAC absente")
        }
        if set.len() > 1 {
            reasons.push("Choisissez une seule interface de démarrage")
        }
        if set.iter().any(|m| macs[m] > 1) {
            reasons.push("Adresse MAC partagée par plusieurs lignes")
        }
        if reasons.is_empty() {
            csv.push_str(name.as_deref().unwrap());
            csv.push(';');
            csv.push_str(set.iter().next().unwrap());
            csv.push_str("\r\n");
        } else {
            issues.push(
                json!({"row":i+1,"name":name.unwrap_or_default(),"reason":reasons.join(" · ")}),
            );
        }
    }
    if !issues.is_empty() {
        csv.clear()
    }
    Ok(
        json!({"total":hosts.len(),"valid":hosts.len()-issues.len(),"issues":issues,"csv":csv,
        "warning":"Import minimal dans WADS. Vérifiez l’interface de démarrage et le mode de rapprochement du serveur (en 2.7, UUID du BIOS par défaut). Le fichier ne demande aucune réinstallation."}),
    )
}

fn link(md: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        md.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        md.file_type().is_symlink()
    }
}

fn check_path(path: &Path) -> Result<(), String> {
    let err = "Choisissez un dossier local ou monté, sans lien, jonction ni chemin relatif.";
    if !path.is_absolute() || path.to_string_lossy().starts_with("//") {
        return Err(err.into());
    }
    for c in path.components() {
        if matches!(c, Component::ParentDir | Component::CurDir) {
            return Err(err.into());
        }
        #[cfg(windows)]
        if let Component::Prefix(prefix) = c {
            use std::path::Prefix;
            if !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)) {
                return Err(err.into());
            }
        }
        if let Component::Normal(s) = c {
            let s = s.to_str().ok_or(err)?;
            if s.contains(':')
                || s.chars().any(|c| {
                    c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                })
            {
                return Err(err.into());
            }
        }
    }
    Ok(())
}
fn check_directory(path: &Path) -> Result<(), String> {
    check_path(path)?;
    for dir in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
        let m = fs::symlink_metadata(dir).map_err(|_| "Dossier inaccessible.")?;
        if link(&m) || !m.is_dir() {
            return Err("Dossier attendu, sans lien ni jonction.".into());
        }
    }
    Ok(())
}

/// Le chemin provient du dialogue natif Enregistrer sous. Aucune option libre,
/// aucune donnée d'authentification, aucun remplacement de fichier.
pub fn save_new(path: &Path, hosts: &[Value]) -> Result<Value, String> {
    let data = prepare(hosts)?;
    let csv = data["csv"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or("Corrigez les lignes signalées avant de créer le fichier WADS.")?;
    check_path(path)?;
    check_directory(path.parent().ok_or("Dossier de sortie absent.")?)?;
    if !path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("csv"))
    {
        return Err("Choisissez un nom de fichier .csv.".into());
    }
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => "Fichier déjà présent. Choisissez un autre nom.",
            _ => "Impossible de créer le fichier WADS.",
        })?;
    if f.write_all(csv.as_bytes())
        .and_then(|_| f.sync_all())
        .is_err()
    {
        return Err("Écriture interrompue. Ne pas importer le fichier incomplet.".into());
    }
    Ok(
        json!({"total":hosts.len(),"valid":hosts.len(),"bytes":csv.len(),"message":"Fichier créé. Vérifiez les cibles avant l’import dans WADS."}),
    )
}

fn category(name: &str) -> Option<&'static str> {
    if name == "bcd" {
        return Some("boot");
    }
    match name.rsplit_once('.')?.1 {
        "iso" => Some("iso"),
        "wim" | "esd" => Some("wim"),
        "xml" | "cfg" | "yaml" | "yml" => Some("answer"),
        "cab" | "inf" => Some("drivers"),
        "efi" | "kpxe" | "ipxe" | "sdi" => Some("boot"),
        "zip" | "7z" => Some("archive"),
        _ => None,
    }
}

// Les réponses peuvent contenir des secrets. Ne jamais les ouvrir. Pour les
// images, seuls quelques octets d'en-tête sont contrôlés, sans montage.
fn header(path: &Path, kind: &str, len: u64) -> std::io::Result<(&'static str, &'static str)> {
    if len == 0 {
        return Ok(("ERROR", "Fichier vide"));
    }
    if kind != "iso" && kind != "wim" {
        return Ok(("OK", "Fichier non vide, contenu non lu"));
    }
    let mut f = File::open(path)?;
    if kind == "wim" {
        let mut buf = [0u8; 12];
        f.read_exact(&mut buf)?;
        let size = u32::from_le_bytes(buf[8..].try_into().unwrap());
        if &buf[..8] == b"MSWIM\0\0\0" && size >= 48 && len >= size as u64 {
            return Ok(("OK", "En-tête WIM détecté"));
        }
        return Ok(("WARN", "En-tête WIM non reconnu ou tronqué"));
    }
    // Zone de reconnaissance ECMA-119 / ECMA-167 à partir de 32 Kio.
    let mut block = [0u8; 2048];
    f.seek(SeekFrom::Start(32768))?;
    for _ in 0..16 {
        f.read_exact(&mut block)?;
        match &block[1..6] {
            b"CD001" => return Ok(("OK", "Descripteur ISO 9660 détecté")),
            b"NSR02" | b"NSR03" => return Ok(("OK", "Descripteur UDF détecté")),
            _ => {}
        }
    }
    Ok(("WARN", "Descripteur ISO ou UDF non reconnu"))
}

/// Inventaire du seul dossier wads_folder sélectionné. Les catégories sont
/// indicatives. Aucune interprétation des configurations ou des signatures.
pub fn inspect(root: &Path) -> Result<Value, String> {
    check_directory(root)?;
    if root.parent().is_none() {
        return Err("Sélectionnez le sous-dossier WADS du volume.".into());
    }
    let mut folders = vec![root.to_path_buf()];
    let mut counts = BTreeMap::from([
        ("iso", 0usize),
        ("wim", 0),
        ("answer", 0),
        ("drivers", 0),
        ("boot", 0),
        ("archive", 0),
    ]);
    let mut files = Vec::new();
    let mut skipped = 0usize;
    let mut bytes = 0u64;
    let mut usable = HashSet::new();
    let mut anomalies = 0usize;
    while let Some(dir) = folders.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            if dir == root {
                return Err("Lecture du dossier WADS refusée.".into());
            }
            skipped += 1;
            continue;
        };
        for entry in entries {
            let Ok(entry) = entry else {
                skipped += 1;
                continue;
            };
            let path = entry.path();
            let Ok(md) = path.symlink_metadata() else {
                skipped += 1;
                continue;
            };
            if link(&md) || check_path(&path).is_err() {
                skipped += 1;
                continue;
            }
            if md.is_dir() {
                folders.push(path);
                continue;
            }
            if !md.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            let Some(kind) = category(&name) else {
                continue;
            };
            let rel = path
                .strip_prefix(root)
                .map_err(|_| "Chemin hors du dossier sélectionné.")?
                .to_string_lossy()
                .replace('\\', "/");
            let (status, detail) = header(&path, kind, md.len())
                .unwrap_or(("ERROR", "Lecture impossible ou fichier tronqué"));
            if status == "OK" {
                usable.insert(kind);
                if kind == "wim" && (name.contains("winpe") || name == "boot.wim") {
                    usable.insert("winpe");
                }
            } else {
                anomalies += 1
            }
            *counts.get_mut(kind).unwrap() += 1;
            bytes = bytes.saturating_add(md.len());
            files.push(
                json!({"path":rel,"kind":kind,"bytes":md.len(),"status":status,"detail":detail}),
            );
        }
    }
    files.sort_unstable_by(|a, b| a["path"].as_str().cmp(&b["path"].as_str()));
    let mut checks = Vec::new();
    for (kind,label,yes,no) in [
        ("iso","Support d’installation","Une image ISO ou UDF est détectée.","Aucun descripteur reconnu. Vérifiez la présence de l’ISO dans WADS."),
        ("winpe","WinPE pour Windows","Une image WinPE ou boot.wim est possible. Vérifiez sa version et sa signature.","Aucune image WinPE identifiée par son nom. Vérifiez la console Windows et le contenu des archives."),
        ("answer","Réponses","Configuration possible. Vérifiez l’association à l’ISO, à son édition et à l’architecture.","Aucune réponse identifiée par son extension. Contrôlez les configurations dans WADS."),
        ("drivers","Pilotes","Fichiers CAB ou INF présents. Vérifiez leur compatibilité avec les modèles ciblés.","Aucun CAB ou INF repéré. Vérifiez les besoins réseau et stockage."),
    ]{
        let hit=usable.contains(kind);
        checks.push(json!({"name":label,"status":if hit{"OK"}else{"WARN"},"detail":if hit{yes}else{no}}))
    }
    checks.push(json!({"name":"Lecture des supports","status":if anomalies+skipped==0{"OK"}else{"WARN"},
        "detail":format!("{anomalies} fichier(s) à vérifier, {skipped} élément(s) inaccessible(s) ou ignoré(s).")}));
    Ok(
        json!({"total":files.len(),"bytes":bytes,"counts":counts,"files":files,"checks":checks,"skipped":skipped,
        "warning":"Inventaire indicatif par extension et en-tête. Les signatures, associations et droits doivent être vérifiés dans WADS. Après une migration vers WAPT 2.6, recréez WinPE depuis la console Windows."}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scratch() -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!(
            "wx-wads-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&d).unwrap();
        d
    }
    #[test]
    fn fleet() {
        let hosts:Vec<_>=(0..2057).map(|i|json!({"name":format!("PC-{i}"),"mac_addresses":[format!("02-11-22-33-{:02x}-{:02x}",i/256,i%256)],"djoin":"PRIVE","product_key":"PRIVE"})).collect();
        let data = prepare(&hosts).unwrap();
        let csv = data["csv"].as_str().unwrap();
        assert_eq!(data["valid"], 2057);
        assert!(csv.starts_with("hostname;mac_addresses\r\nPC-0;02:11:22:33:00:00\r\n"));
        assert!(!csv.contains("PRIVE"));
        assert_eq!(csv.lines().count(), 2058);
    }
    #[test]
    fn reject_ambiguous_rows() {
        let data = prepare(&[
            json!({"name":"PC","mac":"021122334455"}),
            json!({"name":"pC","mac":"0211.2233.4456"}),
            json!({"name":"PC3","mac":"02:11:22:33:44:55"}),
            json!({"name":"PC4","macs":["000000000000","FFFFFFFFFFFF"]}),
            json!({"name":"PC5","mac":"021122334457,021122334458"}),
            json!({"name":"=cmd","mac":"021122334459"}),
            json!({"name":"PC6","mac":"02112233445a"}),
            json!({"name":"PC7"}),
        ])
        .unwrap();
        assert_eq!(data["valid"], 1);
        assert_eq!(data["issues"].as_array().unwrap().len(), 7);
        assert_eq!(data["csv"], "");
        assert!(prepare(&[]).is_err());
    }
    #[test]
    fn never_replace() {
        let d = scratch();
        let file = d.join("liste.csv");
        let row = [json!({"hostname":"PC","mac":"021122334455"})];
        save_new(&file, &row).unwrap();
        assert!(save_new(&file, &row).is_err());
        assert!(save_new(&d.join("bad.txt"), &row).is_err());
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "hostname;mac_addresses\r\nPC;02:11:22:33:44:55\r\n"
        );
        fs::remove_dir_all(d).unwrap()
    }
    #[test]
    fn media() {
        let d = scratch();
        fs::create_dir(d.join("images")).unwrap();
        let mut iso = vec![0; 32768 + 2048];
        iso[32769..32774].copy_from_slice(b"CD001");
        fs::write(d.join("images/OS.ISO"), iso).unwrap();
        let mut wim = vec![0; 208];
        wim[..5].copy_from_slice(b"MSWIM");
        wim[8] = 208;
        fs::write(d.join("winPE.wim"), wim).unwrap();
        fs::write(d.join("bad.iso"), b"").unwrap();
        fs::write(d.join("reponse.xml"), b"PRIVE").unwrap();
        fs::write(d.join("PRIVE.key"), b"PRIVE").unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&d, d.join("boucle")).unwrap();
            assert!(inspect(&d.join("boucle")).is_err());
        }
        let data = inspect(&d).unwrap();
        assert_eq!(data["total"], 4);
        assert_eq!(data["checks"][0]["status"], "OK");
        assert_eq!(data["checks"][1]["status"], "OK");
        assert_eq!(data["files"][0]["status"], "ERROR");
        assert!(!data.to_string().contains("PRIVE"));
        fs::remove_dir_all(d).unwrap()
    }
}
