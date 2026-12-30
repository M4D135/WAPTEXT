//! Atelier autonome. La vue ne donne ni chemin ni contenu à la commande d'export.
pub mod engine;
mod portable;
mod sources;
use serde_json::{json, Value};
#[cfg(windows)]
pub use sources::local_path;
pub use sources::{pick_command, MAX_CANDIDATES};
use std::io::{Cursor, Write};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};
const BAD: &str = "Requête invalide. Vérifiez le choix des fichiers.";
const NO_PREVIEW: &str = "Lancez une analyse et résolvez les conflits avant l’export.";
const ZIP_ERR: &str = "Impossible de préparer le ZIP local.";
const HELP: &str = r#"Configuration privée WAPTEXT

Conservez cette archive en interne. Ne la publiez pas sur Internet, dans Git ou dans les artefacts CI.

Pour WAPTEXT, fermez la console et déposez uniquement WAPTEXT-Master.json à côté de WAPTEXT.exe, dans un dossier local protégé. Sauvegardez tout master existant avant de le remplacer. Rouvrez la console et contrôlez les sites et le thème. Les rubriques fournies par ce fichier portable sont prioritaires. La console y enregistre les modifications validées.
Pour une configuration commune, un administrateur peut aussi placer le master dans %ProgramData%\WAPTEXT avec écriture réservée aux administrateurs. Évitez les configurations concurrentes.

WAPTEXT-Master.json s’ouvre aussi dans l’atelier pour reprendre la préparation. Les correspondances validées y sont matérialisées. Il ne contient pas les documents d’origine.
Pour reprendre vos associations, codes et options sur de nouvelles sources, ouvrez WAPTEXT-Choix.json dans l’atelier avec « Reprendre les choix ». Contrôlez les liens avant de les réutiliser. Gardez ce fichier privé, séparé du master distribué.

Pour un import par rubrique, extrayez le ZIP et importez seulement les fichiers présents.
• WAPTEXT-Sites.json → Sites et lieux → Importer. Contrôlez l’aperçu puis confirmez. Pour un remplacement intégral, exportez d’abord l’ancien référentiel.
• WAPTEXT-Affichage.json → Réglages et transferts → Affichage. Importez et vérifiez le thème. Le volet est initialisé sur « aucun ». Les filtres et les widgets ne sont pas inclus.
"#;

pub const MASTER_NAME: &str = "WAPTEXT-Master.json";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Export {
    Archive,
    Master,
}

impl Export {
    // Une commande d’export n’accepte ni chemin, ni contenu, ni second champ.
    pub fn command(raw: &str) -> Option<Self> {
        if raw.len() > 256 || !engine::unique_keys(raw) {
            return None;
        }
        let request: Value = serde_json::from_str(raw).ok()?;
        if request.as_object()?.len() != 1 {
            return None;
        }
        match request["op"].as_str()? {
            "export" => Some(Self::Archive),
            "master" => Some(Self::Master),
            _ => None,
        }
    }
}

// Rouvrir le nom choisi après fermeture. Une écriture réussie sur le seul
// descripteur initial ne prouve pas que le fichier est accessible à cet endroit.
fn verify_output(path: &std::path::Path, expected: &[u8]) -> Result<u64, String> {
    use std::io::Read;
    const UNREADABLE: &str = "Impossible de relire le fichier après écriture. Vérifiez le dossier de destination avant de réessayer.";
    const MISMATCH: &str = "Le fichier relu est différent de l’export préparé. Ne l’utilisez pas.";
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows::Win32::Storage::FileSystem::{FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ};
        options
            .share_mode(FILE_SHARE_READ.0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0);
    }
    let mut file = options.open(path).map_err(|_| UNREADABLE)?;
    let meta = file.metadata().map_err(|_| UNREADABLE)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
            return Err(UNREADABLE.into());
        }
    }
    if !meta.is_file() || meta.len() != expected.len() as u64 {
        return Err(MISMATCH.into());
    }
    let mut buffer = [0; 8192];
    for part in expected.chunks(buffer.len()) {
        let block = &mut buffer[..part.len()];
        file.read_exact(block).map_err(|_| UNREADABLE)?;
        if block != part {
            return Err(MISMATCH.into());
        }
    }
    if file.read(&mut buffer[..1]).map_err(|_| UNREADABLE)? != 0 {
        return Err(MISMATCH.into());
    }
    Ok(meta.len())
}

pub fn write_new(path: &std::path::Path, bytes: &[u8]) -> Result<u64, String> {
    if bytes.is_empty() {
        return Err("Aucun contenu à exporter.".into());
    }
    let mut options = std::fs::OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // Interdire la lecture d’un master incomplet par une console ouverte en parallèle.
        options.share_mode(0);
    }
    let mut file = options.open(path).map_err(|err| {
        if err.kind() == std::io::ErrorKind::AlreadyExists {
            "Ce fichier existe déjà. Choisissez une autre destination."
        } else {
            "Impossible de créer le fichier. Vérifiez vos droits dans ce dossier."
        }
    })?;
    if file.write_all(bytes).and_then(|_| file.sync_all()).is_err() {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err("Écriture incomplète. Vérifiez l’espace disponible.".into());
    }
    drop(file);
    verify_output(path, bytes)
}

#[derive(Default)]
pub struct Session {
    config_dir: Option<std::path::PathBuf>,
    sources: sources::Sources,
    ready: Option<Value>,
    verified: bool,
}

impl Session {
    // Le chemin est fixé par le processus, jamais transmis par la WebView.
    pub fn installed() -> Self {
        Self {
            config_dir: std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(std::path::Path::to_owned)),
            ..Self::default()
        }
    }

    pub fn handle(&mut self, raw: &str) -> Value {
        let previous = self.ready.take();
        self.verified = false;
        let result = (|| -> Result<Value, String> {
            if raw.len() > 16 * 1024 * 1024 {
                return Err(BAD.into());
            }
            if let Some(op) = pick_command(raw) {
                return self.sources.pick(op);
            }
            let mut input: Value = serde_json::from_str(raw).map_err(|_| BAD)?;
            if !engine::unique_keys(raw) {
                return Err(BAD.into());
            }
            if input["op"] == "choices" {
                if input.as_object().map(|o| o.len()) != Some(2) {
                    return Err(BAD.into());
                }
                let choices = engine::restore(input["content"].as_str().ok_or(BAD)?)?;
                return Ok(json!({"ok":true, "choices":choices}));
            }
            if input["op"] == "reset" {
                self.sources.clear();
                return Ok(json!({"ok":true,"reset":true}));
            }
            let verify = input["op"] == "verify";
            if verify {
                input["op"] = json!("preview");
            }
            if input["op"] != "preview" {
                return Err(BAD.into());
            }
            let files = input["files"].as_array_mut().ok_or(BAD)?;
            if files.len() > 32 || files.is_empty() {
                return Err(BAD.into());
            }
            self.sources.resolve(files)?;
            let mut size = 0;
            for item in files {
                let s = item.as_str().ok_or(BAD)?;
                if s.is_empty() || s.len() > 2 * 1024 * 1024 || s.contains('\0') {
                    return Err(BAD.into());
                }
                size += s.len();
            }
            if size > 6 * 1024 * 1024 {
                return Err(BAD.into());
            }
            let data = engine::preview_in(&input, self.config_dir.as_deref())?;
            if data["blocked"] == false && data["master"]["format"] == "WAPTEXT-Master-1" {
                self.ready =
                    Some(json!({"master":data["master"],"choices":engine::choices(&input)?}))
            }
            if verify {
                if self.ready.is_none() || previous != self.ready {
                    self.ready = None;
                    return Err("Les données ou les choix ont changé. Relancez l’analyse.".into());
                }
                self.verified = true;
                return Ok(json!({"ok":true,"verified":true}));
            }
            Ok(json!({"ok":true,"data":data}))
        })();
        result.unwrap_or_else(|e| json!({"ok":false,"error":e}))
    }
    // L’interface native consomme la vérification une seule fois.
    pub fn verified_export(&mut self, format: Export) -> Result<Vec<u8>, String> {
        if !std::mem::take(&mut self.verified) {
            return Err(NO_PREVIEW.into());
        }
        match format {
            Export::Archive => self.archive(),
            Export::Master => self.master(),
        }
    }
    // Le harnais hors Windows peut aussi produire les fichiers en mémoire.
    pub fn master(&self) -> Result<Vec<u8>, String> {
        let data = &self.ready.as_ref().ok_or(NO_PREVIEW)?["master"];
        let bytes = serde_json::to_vec_pretty(data).map_err(|_| NO_PREVIEW)?;
        if bytes.len() > 1024 * 1024 {
            return Err("Le master dépasse 1 Mio. Réduisez le nombre d’alias.".into());
        }
        Ok(bytes)
    }
    pub fn archive(&self) -> Result<Vec<u8>, String> {
        let ready = self.ready.as_ref().ok_or(NO_PREVIEW)?;
        let master = &ready["master"];
        let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
        let mut add = |name: &str, bytes: &[u8]| -> Result<(), String> {
            let opt = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
            archive.start_file(name, opt).map_err(|_| ZIP_ERR)?;
            archive.write_all(bytes).map_err(|_| ZIP_ERR.into())
        };
        let pretty = |v: &Value| serde_json::to_vec_pretty(v).map_err(|_| ZIP_ERR);
        add(MASTER_NAME, &self.master()?)?;
        add("WAPTEXT-Choix.json", &pretty(&ready["choices"])?)?;
        let sites = master["sites"]["places"]
            .as_array()
            .is_some_and(|p| !p.is_empty());
        if sites {
            let bytes = pretty(&master["sites"])?;
            if bytes.len() >= 510 * 1024 {
                return Err(
                    "Référentiel trop volumineux pour WAPTEXT. Réduisez le nombre d’alias.".into(),
                );
            }
            add("WAPTEXT-Sites.json", &bytes)?;
        }
        if let Some(theme @ ("dark" | "light" | "system")) = master["theme"].as_str() {
            let display = json!({"format":"WAPTEXT-affichage","version":1,"display":{"theme":theme,"pane":"none"}});
            add("WAPTEXT-Affichage.json", &pretty(&display)?)?;
        } else if !sites {
            return Err(NO_PREVIEW.into());
        }
        add("LISEZ-MOI.txt", HELP.as_bytes())?;
        archive
            .finish()
            .map(|v| v.into_inner())
            .map_err(|_| ZIP_ERR.to_string())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn commandes_sans_chemin_ni_contenu() {
        assert_eq!(Export::command(r#"{"op":"export"}"#), Some(Export::Archive));
        assert_eq!(Export::command(r#"{"op":"master"}"#), Some(Export::Master));
        for invalid in [
            r#"{"op":"master","path":"INTERDIT"}"#,
            r#"{"op":"export","data":"INTERDIT"}"#,
            r#"{"op":"export","op":"master"}"#,
            r#"{"op":"master","o\u0070":"master"}"#,
            r#"{"op":"other"}"#,
        ] {
            assert_eq!(Export::command(invalid), None);
        }
    }

    #[test]
    fn master_identique_reverifie_et_sans_ecrasement() {
        use std::{fs, io::Read};
        let mut session = Session::default();
        let mut req = json!({"op":"preview","files":[
            include_str!("../Exemples/cartographie.csv"),
            include_str!("../Exemples/parametres.txt"),
            include_str!("../Exemples/preferences.txt")
        ]});
        let data = session.handle(&req.to_string());
        assert_eq!(data["data"]["blocked"], false);
        let campus = &data["data"]["master"]["sites"]["places"][0];
        assert_eq!(campus["code"], "ZA");
        assert_eq!(campus["preprodService"], "004");
        assert_eq!(campus["services"], json!(["015"]));
        assert!(session.verified_export(Export::Master).is_err());
        req["op"] = json!("verify");
        assert_eq!(session.handle(&req.to_string())["verified"], true);
        let bytes = session.verified_export(Export::Master).unwrap();
        assert!(session.verified_export(Export::Archive).is_err());
        assert_eq!(
            serde_json::from_slice::<Value>(&bytes).unwrap(),
            data["data"]["master"]
        );
        assert_eq!(session.handle(&req.to_string())["verified"], true);
        let zip = session.verified_export(Export::Archive).unwrap();
        let mut zipped = vec![];
        zip::ZipArchive::new(Cursor::new(zip))
            .unwrap()
            .by_name(MASTER_NAME)
            .unwrap()
            .read_to_end(&mut zipped)
            .unwrap();
        assert_eq!(zipped, bytes);
        assert!(session.verified_export(Export::Master).is_err());
        let folder = std::env::temp_dir().join(format!("wx-master-{}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        let path = folder.join(MASTER_NAME);
        assert_eq!(write_new(&path, &bytes).unwrap(), bytes.len() as u64);
        assert!(write_new(&path, b"INTERDIT").is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
        fs::remove_file(&path).unwrap();
        fs::remove_dir(&folder).unwrap();
        req["files"][1] = json!(include_str!("../Exemples/parametres.txt").replace("004", "005"));
        assert_eq!(session.handle(&req.to_string())["ok"], false);
        assert!(session.verified_export(Export::Master).is_err());
    }

    #[test]
    fn verification_de_la_destination_sans_divulguer_le_chemin() {
        let folder = std::env::temp_dir().join(format!("wx-read-back-{}", std::process::id()));
        std::fs::create_dir(&folder).unwrap();
        let path = folder.join("exemple-prive.zip");
        let mut bytes = vec![42; 8201];
        assert!(write_new(&path, &[]).is_err());
        assert!(!path.exists());
        assert_eq!(write_new(&path, &bytes).unwrap(), 8201);
        bytes[8200] = 0;
        assert!(verify_output(&path, &bytes).is_err());
        assert!(verify_output(&path, &bytes[..8192]).is_err());
        std::fs::remove_file(&path).unwrap();
        assert!(!verify_output(&path, &bytes)
            .unwrap_err()
            .contains("exemple-prive"));
        std::fs::remove_dir(&folder).unwrap();
    }

    #[test]
    fn archive_de_codes_sans_source_ni_libelles_des_services() {
        let mut session = Session::default();
        let data = json!({"schema":1,"kind":"pesto.references","version":"VERSION_EXCLUE",
           "sites":[{"pattern":"Antenne","code":"AZ"}],
           "services":[{"site":"AZ","code":"045","name":"SERVICE_EXCLU"}]});
        let mut req = json!({"op":"preview","files":[data.to_string()]});
        assert_eq!(session.handle(&req.to_string())["data"]["blocked"], false);
        req["op"] = json!("verify");
        assert_eq!(session.handle(&req.to_string())["verified"], true);
        let zip = session.verified_export(Export::Archive).unwrap();
        let archive = zip::ZipArchive::new(Cursor::new(&zip)).unwrap();
        assert_eq!(
            archive
                .file_names()
                .collect::<std::collections::BTreeSet<_>>(),
            std::collections::BTreeSet::from([
                "WAPTEXT-Master.json",
                "WAPTEXT-Choix.json",
                "WAPTEXT-Sites.json",
                "LISEZ-MOI.txt"
            ])
        );
        let result = String::from_utf8_lossy(&zip);
        assert!(result.contains("Antenne"));
        for excluded in ["VERSION_EXCLUE", "SERVICE_EXCLU", "pesto.references"] {
            assert!(!result.contains(excluded));
        }
    }
    #[test]
    fn relecture_avant_export() {
        let mut session = Session::default();
        let csv = include_str!("../Exemples/cartographie.csv");
        let preview = json!({"op":"preview","files":[csv]});
        let mut verify = json!({"op":"verify","files":[csv]});
        assert_eq!(session.handle(&verify.to_string())["ok"], false);
        assert_eq!(session.handle(&preview.to_string())["ok"], true);
        assert!(session.verified_export(Export::Archive).is_err());
        assert_eq!(session.handle(&verify.to_string())["verified"], true);
        assert!(session.verified_export(Export::Archive).is_ok());
        assert!(session.verified_export(Export::Archive).is_err());
        verify["files"] = json!([csv.replace("46.5", "45.1")]);
        assert_eq!(session.handle(&verify.to_string())["ok"], false);
        assert!(session.archive().is_err());
        session.handle(&preview.to_string());
        verify["files"] = json!([csv]);
        verify["policy"] = json!("replace");
        assert_eq!(session.handle(&verify.to_string())["ok"], false);
        assert!(session.verified_export(Export::Archive).is_err());
    }

    #[test]
    fn choix_portables_revalides_sur_nouvelles_sources() {
        let mut session = Session::default();
        let csv = include_str!("../Exemples/cartographie.csv");
        let pesto = include_str!("../Exemples/parametres.txt");
        let mut request = json!({
            "op":"preview","files":[csv,pesto],"policy":"complete","theme":"light",
            "links":{"Campus":"Atelier / Est"},"codes":{"Atelier Ouest":"bb"}
        });
        let result = session.handle(&request.to_string());
        assert_eq!(result["data"]["blocked"], false);
        assert_eq!(result["data"]["origins"][0][1]["via"], "Lien manuel");
        assert_eq!(result["data"]["origins"][0][1]["action"], "Complété");
        let zip = session.archive().unwrap();
        let content = String::from_utf8_lossy(&zip);
        for excluded in ["CHAMP_EXCLU", "OU=Campus", "parametres.txt"] {
            assert!(!content.contains(excluded));
        }
        let mut z = zip::ZipArchive::new(Cursor::new(zip)).unwrap();
        let choices: Value =
            serde_json::from_reader(z.by_name("WAPTEXT-Choix.json").unwrap()).unwrap();
        let master: Value =
            serde_json::from_reader(z.by_name("WAPTEXT-Master.json").unwrap()).unwrap();
        assert!(master.get("links").is_none());
        let reply =
            session.handle(&json!({"op":"choices","content":choices.to_string()}).to_string());
        assert_eq!(reply["choices"]["codes"]["Atelier Ouest"], "BB");
        assert!(session.archive().is_err());
        let mut restored = reply["choices"].clone();
        restored.as_object_mut().unwrap().remove("format");
        restored["op"] = json!("preview");
        restored["files"] = json!([csv.replace("46.5", "46.2"), pesto]);
        let updated = session.handle(&restored.to_string());
        assert_eq!(updated["data"]["blocked"], false);
        assert_eq!(updated["data"]["master"]["sites"]["places"][0]["lat"], 46.2);
        request["files"] = json!([csv.replace("Atelier / Est", "Autre"), pesto]);
        assert_eq!(
            session.handle(&request.to_string())["data"]["blocked"],
            true
        );
        assert!(session.archive().is_err());
    }

    #[test]
    fn choix_incompatibles_ou_ambigus() {
        let choices = json!({"format":"WAPTEXT-Choix-1","policy":"keep","theme":"auto","links":{},"codes":{}});
        for (field, invalid) in [
            ("path", json!("INTERDIT")),
            ("policy", json!("erase")),
            ("links", json!({"Nord":"OU=INTERDIT"})),
            ("codes", json!({"Nord":"---"})),
            ("format", json!("WAPTEXT-Choix-2")),
        ] {
            let mut item = choices.clone();
            item[field] = invalid;
            assert!(engine::restore(&item.to_string()).is_err());
        }
        let duplicate = choices
            .to_string()
            .replace(r#""links":"#, r#""li\u006eks":{},"links":"#);
        assert!(engine::restore(&duplicate).is_err());
        assert_eq!(
            Session::default().handle(r#"{"op":"invalid","op":"reset"}"#)["ok"],
            false
        );
    }

    #[test]
    fn invalidation_et_sortie() {
        let mut s = Session::default();
        assert!(s.archive().is_err());
        let source = json!({"format":"domenia.preferencesExport","version":1,"exportedAt":"2026-01-03T00:00:00Z","mode":"directory","values":{"login":"TEST_EXCLU"},"interface":{"theme":"dark"}});
        let p = json!({"op":"preview","files":[source.to_string()],"theme":"auto","policy":"complete","links":{},"codes":{}});
        let response = s.handle(&p.to_string());
        assert_eq!(response["ok"], true, "{response}");
        let bytes = s.archive().unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("TEST_EXCLU"));
        let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let style: Value =
            serde_json::from_reader(z.by_name("WAPTEXT-Affichage.json").unwrap()).unwrap();
        assert_eq!(style["display"]["theme"], "dark");
        assert!(z.by_name("WAPTEXT-Sites.json").is_err());
        assert_eq!(s.handle("invalide")["ok"], false);
        assert!(s.archive().is_err());
        s.handle(&p.to_string());
        s.handle(r#"{"op":"reset"}"#);
        assert!(s.archive().is_err())
    }

    #[test]
    fn linked_codes_are_verified_and_exported_in_both_json_files() {
        let mut session = Session::default();
        let data = json!({"format":"WAPTEXT-Sites-1","places":[
            {"label":"Alpha","town":"Ville","aliases":[],"code":"AA","linkedCodes":["BB"],"services":["001"]}
        ]});
        let mut req = json!({"op":"preview","files":[data.to_string()]});
        assert_eq!(session.handle(&req.to_string())["data"]["blocked"], false);
        req["op"] = json!("verify");
        assert_eq!(session.handle(&req.to_string())["verified"], true);
        let direct: Value =
            serde_json::from_slice(&session.verified_export(Export::Master).unwrap()).unwrap();
        assert_eq!(direct["sites"]["places"][0]["linkedCodes"], json!(["BB"]));
        assert_eq!(session.handle(&req.to_string())["verified"], true);
        let mut archive = zip::ZipArchive::new(Cursor::new(
            session.verified_export(Export::Archive).unwrap(),
        ))
        .unwrap();
        let master: Value = serde_json::from_reader(archive.by_name(MASTER_NAME).unwrap()).unwrap();
        let sites: Value =
            serde_json::from_reader(archive.by_name("WAPTEXT-Sites.json").unwrap()).unwrap();
        assert_eq!(master, direct);
        assert_eq!(sites, direct["sites"]);
        let mut changed = data;
        changed["places"][0]["linkedCodes"] = json!(["CC"]);
        req["files"] = json!([changed.to_string()]);
        assert_eq!(session.handle(&req.to_string())["ok"], false);
        assert!(session.master().is_err());
    }

    #[test]
    fn manual_preprod_creates_target_and_rechecks_choice_before_export() {
        let config = json!({"format":"WAPTEXT-Sites-1","places":[
            {"label":"Préproduction","town":"","aliases":[],"code":"BB","preprod":true,"preprodService":"001"}
        ]});
        let mut req = json!({"op":"preview","files":[config.to_string()],"preprodLink":{"source":"BB","target":"AA"}});
        let mut session = Session::default();
        let data = session.handle(&req.to_string());
        assert_eq!(data["data"]["blocked"], false);
        assert_eq!(data["data"]["origins"].as_array().unwrap().len(), 2);
        req["op"] = json!("verify");
        assert_eq!(session.handle(&req.to_string())["verified"], true);
        let direct: Value =
            serde_json::from_slice(&session.verified_export(Export::Master).unwrap()).unwrap();
        let created = &direct["sites"]["places"][1];
        assert_eq!(created["code"], "AA");
        assert_eq!(created["linkedCodes"], json!(["BB"]));
        assert!(created["lat"].is_null() && created["lon"].is_null());
        assert_eq!(session.handle(&req.to_string())["verified"], true);
        let mut archive = zip::ZipArchive::new(Cursor::new(
            session.verified_export(Export::Archive).unwrap(),
        ))
        .unwrap();
        let sites: Value =
            serde_json::from_reader(archive.by_name("WAPTEXT-Sites.json").unwrap()).unwrap();
        assert_eq!(sites, direct["sites"]);
        let saved: Value =
            serde_json::from_reader(archive.by_name("WAPTEXT-Choix.json").unwrap()).unwrap();
        assert_eq!(saved["preprodLink"], req["preprodLink"]);
        let reloaded = engine::preview(&json!({"files":[direct.to_string()]})).unwrap();
        assert_eq!(reloaded["master"], direct);
        assert!(reloaded["preprodSource"].is_null());
        req["preprodLink"]["target"] = json!("CC");
        assert_eq!(session.handle(&req.to_string())["ok"], false);
        assert!(session.verified_export(Export::Archive).is_err());
    }

    #[test]
    fn un_maitre_enregistre_par_la_console_est_repris_ou_explique() {
        for format in ["WAPTEXT-Master-1", "WAPTEXT-Master-2", "WAPTEXT-Master-3"] {
            let maitre = json!({"format":format,"sites":{"format":"WAPTEXT-Sites-1","places":[
                {"label":"Atelier","town":"","aliases":[],"code":"AB"}]}})
            .to_string();
            let r = Session::default().handle(&json!({"op":"preview","files":[maitre]}).to_string());
            assert!(
                r["ok"] == true || r["error"].as_str().unwrap().contains("Sites et lieux"),
                "{format} · {}",
                r["error"]
            );
        }
    }
}
