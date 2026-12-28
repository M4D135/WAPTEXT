//! Génération locale d'un paquet non signé. Aucun chemin, script ni binaire fourni par la page.
#[path = "../horaires/src/policy.rs"]
mod policy;
use serde_json::{json, Value};
use std::io::{Cursor, Write};
use std::path::Path;
const PROGRAM: &[u8] = include_bytes!("../horaires/paquet/Waptext-Horaires.exe");
const HOOK: &str = include_str!("../horaires/paquet/setup.py");
const CONTROL: &str = include_str!("../horaires/paquet/WAPT/control");
const IO_ERROR: &str =
    "Création du paquet impossible. Vérifiez le disque et les droits d’écriture.";

fn archive(input: &Value) -> Result<(String, Vec<u8>), String> {
    let policy = &input["policy"];
    policy::validate(policy)?;
    let revision = input["release"]
        .as_u64()
        .filter(|n| (1..=999999).contains(n))
        .ok_or("Choisissez une révision entre 1 et 999999.")?;
    let version = format!("1.1-{revision}");
    let file = format!("local-waptext-horaires_{version}_x64_windows_10.0_DEV.wapt");
    if !PROGRAM.starts_with(b"MZ")
        || PROGRAM.len() < 16384
        || HOOK.matches("ENGINE_SHA256_HERE").count() != 1
        || CONTROL.matches("version           : 1.1-1").count() != 1
    {
        return Err("Modèle horaire incomplet. Vérifiez la distribution WAPTEXT.".into());
    }
    let digest = ring::digest::digest(&ring::digest::SHA256, PROGRAM);
    let hash = digest
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let hook = HOOK.replace("ENGINE_SHA256_HERE", &hash);
    let control = CONTROL.replace(
        "version           : 1.1-1",
        &format!("version           : {version}"),
    );
    let hours = serde_json::to_vec_pretty(policy).map_err(|_| IO_ERROR)?;
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, data) in [
        ("WAPT/control", control.as_bytes()),
        ("setup.py", hook.as_bytes()),
        ("Waptext-Horaires.exe", PROGRAM),
        ("horaires.json", &hours[..]),
    ] {
        z.start_file(name, opt).map_err(|_| IO_ERROR)?;
        z.write_all(data).map_err(|_| IO_ERROR)?;
    }
    Ok((file, z.finish().map_err(|_| IO_ERROR)?.into_inner()))
}
pub(crate) fn write_new(folder: &Path, file: &str, bytes: &[u8]) -> Result<(), String> {
    let path = folder.join(file);
    let mut f = std::fs::File::create_new(&path).map_err(|_| {
        "Un fichier du même nom existe déjà ou le dossier est inaccessible. Choisissez un autre dossier."
    })?;
    if f.write_all(bytes).and_then(|_| f.sync_all()).is_err() {
        drop(f);
        let _ = std::fs::remove_file(path);
        return Err(IO_ERROR.into());
    }
    Ok(())
}
#[cfg(windows)]
pub fn save(v: &Value) -> Result<Value, String> {
    let (name, bytes) = archive(v)?;
    let folder = crate::native::pick("hours")?;
    write_new(&folder, &name, &bytes)?;
    Ok(
        json!({"message": format!("{name} créé. À signer et publier dans le dépôt de recette. Aucun poste modifié."),"filename":name}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    fn demo() -> Value {
        json!({"release":1,"policy":{"schema":1,"mode":"windows","windows":[{"days":[1,2,3,4,5,6,7],"start":"07:00","end":"09:00"}]}})
    }
    #[test]
    fn contenu() {
        let input = demo();
        let (file, bytes) = archive(&input).unwrap();
        let mut z = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
        assert_eq!(z.len(), 4);
        for (k, expected) in [
            ("WAPT/control", CONTROL.as_bytes()),
            ("Waptext-Horaires.exe", PROGRAM),
        ] {
            let mut payload = Vec::new();
            z.by_name(k).unwrap().read_to_end(&mut payload).unwrap();
            assert_eq!(payload.as_slice(), expected)
        }
        let policy: Value = serde_json::from_reader(z.by_name("horaires.json").unwrap()).unwrap();
        assert_eq!(policy, input["policy"]);
        let mut hook = String::new();
        z.by_name("setup.py")
            .unwrap()
            .read_to_string(&mut hook)
            .unwrap();
        assert!(!hook.contains("ENGINE_SHA256_HERE"));
        if let Some(dir) = std::env::var_os("WX_PACKAGE_DEMO") {
            write_new(Path::new(&dir), &file, &bytes).unwrap();
            assert!(write_new(Path::new(&dir), &file, &bytes).is_err());
        }
    }
    #[test]
    fn refuse() {
        let mut bad = demo();
        bad["policy"]["command"] = json!("refus");
        assert!(archive(&bad).is_err());
        bad = demo();
        bad["release"] = json!(0);
        assert!(archive(&bad).is_err());
        bad["release"] = json!("../../");
        assert!(archive(&bad).is_err());
        bad = demo();
        bad["policy"]["windows"][0]["days"] = json!([]);
        assert!(archive(&bad).is_err());
        let (f, bytes) =
            archive(&json!({"release":42,"policy":{"schema":1,"mode":"always","windows":[]}}))
                .unwrap();
        assert!(f.contains("1.1-42_"));
        let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut c = String::new();
        z.by_name("WAPT/control")
            .unwrap()
            .read_to_string(&mut c)
            .unwrap();
        assert!(c.contains("version           : 1.1-42"));
    }
}
