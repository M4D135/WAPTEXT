//! Atelier autonome. La vue ne donne ni chemin ni contenu à la commande d'export.
pub mod engine;
use serde_json::{json, Value};
use std::io::{Cursor, Write};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};
const BAD: &str = "Requête invalide. Vérifiez le choix des fichiers.";
const NO_PREVIEW: &str = "Lancez une analyse et résolvez les conflits avant l’export.";
const ZIP_ERR: &str = "Impossible de préparer le ZIP local.";
const HELP:&str="Configuration privée WAPTEXT\n\nConservez cette archive en interne. Ne la publiez pas sur Internet, dans Git ou dans les artefacts CI.\n\nWAPTEXT-Master.json s’ouvre dans WAPTEXT Config pour reprendre la préparation. Les correspondances validées y sont matérialisées. Il ne contient pas les documents d’origine.\nPour reprendre vos associations, codes et options sur de nouvelles sources, ouvrez WAPTEXT-Choix.json dans l’atelier avec « Reprendre les choix ». Contrôlez les liens avant de les réutiliser. Gardez ce fichier privé, séparé du master distribué.\n\nDans WAPTEXT, extrayez le ZIP et importez seulement les fichiers présents.\n• WAPTEXT-Sites.json → Sites et lieux → Importer. Contrôlez l’aperçu puis confirmez. Pour un remplacement intégral, exportez d’abord l’ancien référentiel.\n• WAPTEXT-Affichage.json → Réglages et transferts → Affichage. Importez et vérifiez le thème. Le volet est initialisé sur « aucun ». Les filtres et les widgets ne sont pas inclus.\n\nPour la distribution générique dotée du lecteur de master, un administrateur peut déposer WAPTEXT-Master.json sous %ProgramData%\\WAPTEXT avant ouverture. Le thème et les sites sont des valeurs par défaut. Les choix enregistrés du profil utilisateur restent prioritaires. Les anciennes distributions nécessitent les imports séparés. Aucun compte, mot de passe, certificat ni périmètre d’administration n’est nécessaire à cette opération.\n";

#[derive(Default)]
pub struct Session {
    ready: Option<Value>,
    verified: bool,
}

impl Session {
    pub fn handle(&mut self, raw: &str) -> Value {
        let previous = self.ready.take();
        self.verified = false;
        let result = (|| -> Result<Value, String> {
            if raw.len() > 16 * 1024 * 1024 {
                return Err(BAD.into());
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
                return Ok(json!({"ok":true,"reset":true}));
            }
            let verify = input["op"] == "verify";
            if verify {
                input["op"] = json!("preview");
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
    // Le harnais hors Windows peut aussi produire une archive en mémoire.
    pub fn verified_archive(&mut self) -> Result<Vec<u8>, String> {
        if !std::mem::take(&mut self.verified) {
            return Err(NO_PREVIEW.into());
        }
        self.archive()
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
        add("WAPTEXT-Master.json", &pretty(master)?)?;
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
    fn archive_de_codes_sans_source_ni_services() {
        let mut session = Session::default();
        let data = json!({"schema":1,"kind":"pesto.references","version":"VERSION_EXCLUE",
           "sites":[{"pattern":"Antenne","code":"AZ"}],
           "services":[{"site":"AZ","code":"045","name":"SERVICE_EXCLU"}]});
        let mut req = json!({"op":"preview","files":[data.to_string()]});
        assert_eq!(session.handle(&req.to_string())["data"]["blocked"], false);
        req["op"] = json!("verify");
        assert_eq!(session.handle(&req.to_string())["verified"], true);
        let zip = session.verified_archive().unwrap();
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
        assert!(session.verified_archive().is_err());
        assert_eq!(session.handle(&verify.to_string())["verified"], true);
        assert!(session.verified_archive().is_ok());
        assert!(session.verified_archive().is_err());
        verify["files"] = json!([csv.replace("46.5", "45.1")]);
        assert_eq!(session.handle(&verify.to_string())["ok"], false);
        assert!(session.archive().is_err());
        session.handle(&preview.to_string());
        verify["files"] = json!([csv]);
        verify["policy"] = json!("replace");
        assert_eq!(session.handle(&verify.to_string())["ok"], false);
        assert!(session.verified_archive().is_err());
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
}
