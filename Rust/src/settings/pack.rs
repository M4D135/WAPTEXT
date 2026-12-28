//! Projection des seules rubriques transférables. Aucun binaire ni script dans le ZIP.
use super::{decode, identity, portable, rows, Choices, Data};
use crate::{master, prefs, studio::locations};
use serde_json::{json, Value};
use std::io::{Cursor, Write};
const ERROR: &str = "Impossible de générer un pack valide. Vérifiez les rubriques choisies.";
const STALE: &str = "L’aperçu a expiré ou les réglages ont changé. Vérifiez le contenu du pack.";
const HOW:&str="WAPTEXT 3.5-2 et versions compatibles\r\n\r\nCe pack est privé. Vérifiez sa provenance et les empreintes avant diffusion.\r\nAprès contrôle, un administrateur peut placer WAPTEXT-Master.json dans %ProgramData%\\WAPTEXT avec écriture réservée aux administrateurs et lecture pour les utilisateurs. Sauvegardez tout fichier précédent. Fermez puis rouvrez WAPTEXT.\r\nLes préférences du profil sont prioritaires. Le serveur éventuel ne sert qu’en l’absence de profil et de configuration WAPT locale. Vérifiez le serveur avant connexion.\r\nSi présents, les fichiers de sites et d’affichage s’importent séparément dans Configuration, avec aperçu. Pour les widgets, connectez-vous d’abord à WAPT.\r\nPour revenir aux valeurs précédentes, rétablissez le fichier initial puis rouvrez WAPTEXT. Les préférences déjà enregistrées ne sont pas modifiées.\r\n";
pub(crate) fn defaults(a: &Value) -> Option<Value> {
    if a["format"] != super::FORMAT || a.get("widgets").is_some() {
        return None;
    }
    decode(&a.to_string(), None).ok()
}
#[derive(Clone, Copy, Default)]
struct Parts {
    display: Choices,
    sites: bool,
    rules: bool,
    server: bool,
}
impl Parts {
    fn parse(f: &Value, online: bool) -> Result<Self, String> {
        let yes = |k: &str| f[k] == "1";
        let d = Choices {
            display: yes("display"),
            filters: yes("filters"),
            widgets: yes("widgets"),
        };
        let p = Self {
            display: d,
            sites: yes("sites"),
            rules: yes("rules"),
            server: yes("server"),
        };
        if !online && (p.server || d.widgets) {
            return Err("Connectez-vous pour inclure le serveur ou les widgets.".into());
        }
        if !(p.sites || p.rules || p.server || d.display || d.filters || d.widgets) {
            return Err("Choisissez au moins une rubrique.".into());
        }
        Ok(p)
    }
    fn collect(self, owner: Option<&Value>) -> Result<Bundle, String> {
        let profile = if self.display.display || self.display.filters || self.display.widgets {
            prefs::read_display(owner)?
        } else {
            Value::Null
        };
        let sites = if self.sites {
            let value = locations::current(prefs::site_data()?.as_deref())?;
            if rows(&value, "places").is_empty() {
                return Err("Configurez vos sites ou décochez cette rubrique.".into());
            }
            Some(value)
        } else {
            None
        };
        let mut data = json!({"format":"WAPTEXT-Master-2"});
        if let Some(value) = sites {
            data["sites"] = value
        }
        if self.rules {
            let p = crate::enterprise::active();
            data["rules"] = json!({"siteMode":p.site_mode,"offset":p.offset,"width":p.width})
        }
        if self.server {
            let url =
                crate::profile::https(owner.and_then(|o| o["server"].as_str()).ok_or(STALE)?)?;
            if url[8..].contains('/') {
                return Err("Le serveur utilise un chemin spécifique. Configurez-le sur le poste destinataire.".into());
            }
            data["server"] = json!(url)
        }
        let mut exported = None;
        if self.display.display || self.display.filters || self.display.widgets {
            let a = portable(&profile, owner, self.display);
            decode(&a.to_string(), owner)?;
            if self.display.widgets && rows(&a, "widgets").is_empty() {
                return Err("Aucun widget transférable. Décochez cette rubrique.".into());
            }
            if self.display.display || self.display.filters {
                data["appearance"] = portable(
                    &profile,
                    owner,
                    Choices {
                        widgets: false,
                        ..self.display
                    },
                )
            }
            exported = Some(a);
        }
        Ok(Bundle {
            master: (data.as_object().unwrap().len() > 1).then_some(data),
            exported,
        })
    }
}
#[derive(PartialEq)]
struct Bundle {
    master: Option<Value>,
    exported: Option<Value>,
}
impl Bundle {
    fn files(&self) -> Result<Vec<(&'static str, Vec<u8>)>, String> {
        let mut files = vec![];
        let pretty = |v: &Value| serde_json::to_vec_pretty(v).map_err(|_| ERROR);
        if let Some(data) = &self.master {
            let body = pretty(data)?;
            master::checked(std::str::from_utf8(&body).map_err(|_| ERROR)?).ok_or(ERROR)?;
            files.push(("WAPTEXT-Master.json", body));
            if let Some(s) = data.get("sites") {
                let bytes = serde_json::to_vec(s).map_err(|_| ERROR)?;
                if bytes.len() > super::MAX_FILE {
                    return Err(ERROR.into());
                }
                files.push(("WAPTEXT-Sites.json", bytes))
            }
        }
        if let Some(value) = &self.exported {
            let bytes = pretty(value)?;
            if bytes.len() > super::MAX_FILE {
                return Err(ERROR.into());
            }
            files.push(("WAPTEXT-Affichage.json", bytes))
        }
        if files.is_empty() {
            return Err(ERROR.into());
        }
        files.push(("LISEZ-MOI.txt", HOW.as_bytes().to_vec()));
        let mut hashes = String::new();
        for (name, bytes) in &files {
            for byte in ring::digest::digest(&ring::digest::SHA256, bytes).as_ref() {
                hashes.push_str(&format!("{byte:02x}"))
            }
            hashes.push_str(&format!("  {name}\r\n"))
        }
        files.push(("SHA256.txt", hashes.into_bytes()));
        Ok(files)
    }
    fn zip(&self) -> Result<Vec<u8>, String> {
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opt = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (name, bytes) in self.files()? {
            z.start_file(name, opt).map_err(|_| ERROR)?;
            z.write_all(&bytes).map_err(|_| ERROR)?
        }
        Ok(z.finish().map_err(|_| ERROR)?.into_inner())
    }
}
#[derive(Default)]
pub(crate) struct State {
    pending: Option<(Parts, Option<Value>, Bundle)>,
    id: u64,
}
#[cfg(all(windows, not(test)))]
fn save(bytes: &[u8]) -> Result<(), String> {
    let folder = crate::native::pick("pack")?;
    crate::schedule::write_new(&folder, "WAPTEXT-Configuration-3.5-2.zip", bytes)
}
#[cfg(any(not(windows), test))]
fn save(_: &[u8]) -> Result<(), String> {
    Err("Sélectionnez un dossier dans Windows.".into())
}

impl State {
    pub(crate) fn run(&mut self, f: &Value, owner: Option<&Value>) -> Data {
        let mut note = "";
        match f["op"].as_str() {
            Some("preview") => {
                self.pending = None;
                let parts = Parts::parse(f, owner.is_some())?;
                let data = parts.collect(owner)?;
                let files = data
                    .files()?
                    .iter()
                    .map(|(name, bytes)| format!("<li>{name} · {} octets</li>", bytes.len()))
                    .collect::<String>();
                let master = data.master.as_ref().unwrap_or(&Value::Null);
                let a = data.exported.as_ref().unwrap_or(&Value::Null);
                let mut summary = vec![];
                if parts.display.display {
                    summary.push("Apparence".to_owned())
                }
                if parts.display.filters {
                    summary.push(format!(
                        "{} filtres transférables",
                        rows(a, "filters").len()
                    ))
                }
                if parts.display.widgets {
                    summary.push(format!(
                        "{} widgets à importer après connexion",
                        rows(a, "widgets").len()
                    ))
                }
                if parts.sites {
                    summary.push(format!(
                        "{} sites avec leurs alias et coordonnées",
                        rows(&master["sites"], "places").len()
                    ))
                }
                if parts.rules {
                    summary.push("Règle de lecture des codes de sites".into())
                }
                if parts.server {
                    summary.push("Adresse HTTPS du serveur actif".into())
                }
                self.id = self.id.wrapping_add(1);
                self.pending = Some((parts, identity(owner), data));
                let html = format!(
                    r#"<section class="card"><h2>Vérifier le contenu</h2><p>{}</p><ul>{files}</ul><p>Ce ZIP peut contenir des informations internes. Conservez-le dans un dossier privé. Aucun fichier existant ne sera remplacé.</p><div class="actions"><button class="gradient" data-op="save" data-key="{}">Créer le ZIP…</button><button class="outline" data-op="open">Annuler</button></div></section>"#,
                    summary.join(" · "),
                    self.id
                );
                return Ok(json!({"html":html}));
            }
            Some("save") => {
                let (parts, account, data) = self.pending.as_ref().ok_or(STALE)?;
                if f["key"] != self.id.to_string()
                    || identity(owner) != *account
                    || parts.collect(owner)? != *data
                {
                    return Err(STALE.into());
                }
                save(&data.zip()?)?;
                note="Pack WAPTEXT-Configuration-3.5-2.zip créé. Vérifiez les empreintes et le contenu avant diffusion."
            }
            Some("open") => (),
            _ => return Err(ERROR.into()),
        }
        self.pending = None;
        let online = if owner.is_some() {
            r#"<label><input type="checkbox" name="widgets" value="1"> Widgets transférables du compte actif</label><label><input type="checkbox" name="server" value="1"> Adresse HTTPS du serveur actif</label>"#
        } else {
            "<p>Connectez-vous à WAPT pour inclure le serveur ou les widgets transférables.</p>"
        };
        let html = format!(
            r#"<section class="card"><h2>Préparer un pack privé</h2><p>Choisissez les valeurs par défaut à distribuer. Les préférences existantes des destinataires restent prioritaires.</p><form data-op="preview"><div class="ws-pair"><label><input type="checkbox" name="display" value="1" checked> Apparence et graphiques</label><label><input type="checkbox" name="filters" value="1" checked> Filtres enregistrés transférables</label><label><input type="checkbox" name="sites" value="1"> Sites, alias et coordonnées</label><label><input type="checkbox" name="rules" value="1"> Lecture des codes de sites</label>{online}</div><div class="actions"><button class="gradient" data-op="preview">Vérifier le contenu</button></div></form></section>
        <section class="card"><h2>Diffusion et confidentialité</h2><p>Le ZIP contient un guide et les empreintes SHA-256. Un administrateur peut placer le fichier de configuration dans le dossier commun de WAPTEXT. Les widgets se reprennent après connexion, dans Réglages et transferts.</p><p>Comptes, mots de passe, clés, certificats, jetons, chemins privés, unités d’organisation, postes et historiques sont exclus. Les libellés de sites et adresses sélectionnés restent confidentiels.</p></section>"#
        );
        Ok(json!({"html":html,"message":note}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    #[test]
    fn roundtrip() {
        let o = json!({"server":"https://example.invalid","user":"never_export","secret":"private_test"});
        let p = Parts::parse(
            &json!({"display":"1","rules":"1","filters":"1","server":"1"}),
            true,
        )
        .unwrap();
        let data = p.collect(Some(&o)).unwrap();
        let mut zip = zip::ZipArchive::new(Cursor::new(data.zip().unwrap())).unwrap();
        assert_eq!(zip.len(), 4);
        for i in 0..zip.len() {
            let mut file = zip.by_index(i).unwrap();
            let mut s = String::new();
            file.read_to_string(&mut s).unwrap();
            assert!(!s.contains("never_export") && !s.contains("private_test"));
            if file.name() == "WAPTEXT-Master.json" {
                assert_eq!(
                    master::checked(&s).unwrap()["server"],
                    "https://example.invalid"
                )
            }
            if file.name() == "WAPTEXT-Affichage.json" {
                assert!(decode(&s, None).is_ok())
            }
        }
    }
    #[test]
    fn reject_unsafe_defaults_and_stale_preview() {
        for value in [
            json!({"domain":"invalid"}),
            json!({"server":"http://example.invalid"}),
            json!({"server":"https://example.invalid/key"}),
            json!({"rules":{"siteMode":"unit","offset":63,"width":2}}),
            json!({"appearance":{"format":"WAPTEXT-affichage","version":1,"widgets":[]}}),
        ] {
            let mut v = value;
            v["format"] = json!("WAPTEXT-Master-2");
            assert!(master::checked(&v.to_string()).is_none())
        }
        let mut state = State::default();
        for v in [
            json!({"op":"save","key":"1"}),
            json!({"op":"preview","server":"1"}),
            json!({"op":"preview"}),
        ] {
            assert!(state.run(&v, None).is_err())
        }
        state
            .run(&json!({"op":"preview","display":"1"}), None)
            .unwrap();
        assert_eq!(
            state
                .run(&json!({"op":"save","key":"0"}), None)
                .unwrap_err(),
            STALE
        );
        state.run(&json!({"op":"open"}), None).unwrap();
        assert_eq!(
            state
                .run(&json!({"op":"save","key":"1"}), None)
                .unwrap_err(),
            STALE
        )
    }
}
