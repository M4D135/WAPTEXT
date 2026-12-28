//! Atelier autonome. La vue ne donne ni chemin ni contenu à la commande d'export.
pub mod engine;
use serde_json::{json, Value};
use std::io::{Cursor, Write};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};
const BAD: &str = "Requête invalide. Vérifiez le choix des fichiers.";
const NO_PREVIEW: &str = "Lancez une analyse et résolvez les conflits avant l’export.";
const ZIP_ERR: &str = "Impossible de préparer le ZIP local.";
const HELP:&str="Configuration privée WAPTEXT\n\nConservez cette archive en interne. Ne la publiez pas sur Internet, dans Git ou dans les artefacts CI.\n\nWAPTEXT-Master.json s’ouvre dans WAPTEXT Config pour reprendre la préparation. Les correspondances validées y sont matérialisées. Il ne contient pas les documents d’origine.\n\nDans WAPTEXT 3.4-1, extrayez le ZIP et importez seulement les fichiers présents.\n• WAPTEXT-Sites.json → Sites et lieux → Importer. Contrôlez l’aperçu puis confirmez. Pour un remplacement intégral, exportez d’abord l’ancien référentiel.\n• WAPTEXT-Affichage.json → Réglages et transferts → Affichage. Importez et vérifiez le thème. Le volet est initialisé sur « aucun ». Les filtres et les widgets ne sont pas inclus.\n\nPour la distribution générique dotée du lecteur de master, un administrateur peut déposer WAPTEXT-Master.json sous %ProgramData%\\WAPTEXT avant ouverture. Le thème et les sites sont des valeurs par défaut. Les choix enregistrés du profil utilisateur restent prioritaires. Les anciennes distributions nécessitent les imports séparés. Aucun compte, mot de passe, certificat ni périmètre d’administration n’est nécessaire à cette opération.\n";

#[derive(Default)]
pub struct Session {
    ready: Option<Value>,
}

impl Session {
    pub fn handle(&mut self, raw: &str) -> Value {
        self.ready = None;
        let result = (|| -> Result<Value, String> {
            if raw.len() > 16 * 1024 * 1024 {
                return Err(BAD.into());
            }
            let input: Value = serde_json::from_str(raw).map_err(|_| BAD)?;
            if input["op"] == "reset" {
                return Ok(json!({"ok":true,"reset":true}));
            }
            if input["op"] != "preview" {
                return Err(BAD.into());
            }
            let files = input["files"].as_array().ok_or(BAD)?;
            if files.len() > 32 || files.is_empty() {
                return Err(BAD.into());
            }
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
            let data = engine::preview(&input)?;
            if data["blocked"] == false && data["master"]["format"] == "WAPTEXT-Master-1" {
                self.ready = Some(data["master"].clone())
            }
            Ok(json!({"ok":true,"data":data}))
        })();
        result.unwrap_or_else(|e| json!({"ok":false,"error":e}))
    }
    pub fn archive(&self) -> Result<Vec<u8>, String> {
        let master = self.ready.as_ref().ok_or(NO_PREVIEW)?;
        let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
        let mut add = |name: &str, bytes: &[u8]| -> Result<(), String> {
            let opt = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
            archive.start_file(name, opt).map_err(|_| ZIP_ERR)?;
            archive.write_all(bytes).map_err(|_| ZIP_ERR.into())
        };
        let pretty = |v: &Value| serde_json::to_vec_pretty(v).map_err(|_| ZIP_ERR);
        add("WAPTEXT-Master.json", &pretty(master)?)?;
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
}
