//! Projection des seules rubriques transférables. Aucun binaire ni script dans le ZIP.
use super::{decode, identity, portable, rows, Choices, Data};
use crate::{master, prefs, studio::locations};
use serde_json::{json, Value};
use std::io::{Cursor, Write};
const ERROR: &str = "Impossible de générer un pack valide. Vérifiez les rubriques choisies.";
const STALE: &str = "L’aperçu a expiré ou les réglages ont changé. Vérifiez le contenu du pack.";
const HOW: &str = "WAPTEXT · Configuration portable\r\n\r\nCopiez WAPTEXT-Master.json à côté de WAPTEXT.exe puis lancez WAPTEXT. Conservez les fichiers privés hors de GitHub. Les fichiers d’affichage et de sites séparés permettent un import partiel. Les comptes, mots de passe et certificats restent sur le poste.\r\n";
const FILE: &str = "WAPTEXT-Master.json";

// Le décodage confirme le schéma des widgets sans lire de compte, de profil
// ou de session. La projection renvoyée par check_display retire l’identité.
pub(crate) fn portable_defaults(a: &Value) -> Option<Value> {
    if a["format"] != super::FORMAT {
        return None;
    }
    decode(
        &a.to_string(),
        Some(&json!({"user":"-","server":"https://127.0.0.1"})),
    )
    .ok()
}
pub(crate) fn defaults(a: &Value) -> Option<Value> {
    if a["format"] != super::FORMAT || a.get("widgets").is_some() {
        return None;
    }
    decode(&a.to_string(), None).ok()
}
fn active_server(owner: Option<&Value>) -> Data {
    let url = crate::profile::https(
        owner
            .and_then(|o| o["server"].as_str())
            .ok_or("Connectez-vous pour inclure le serveur.")?,
    )?;
    if url[8..].contains('/') {
        return Err(
            "Le serveur utilise un chemin spécifique. Configurez-le sur le poste destinataire."
                .into(),
        );
    }
    Ok(json!(url))
}

// L’enregistrement direct ne doit pas reconstruire le fichier à partir des
// cases d’export, notamment hors connexion quand les widgets sont cachés.
fn direct_changes<'a>(
    sites: Option<&'a Value>,
    server: Option<&'a Value>,
) -> Result<Vec<(&'static str, &'a Value)>, String> {
    let mut changes = Vec::new();
    if let Some(data) = sites {
        changes.push(("sites", data));
    }
    if let Some(url) = server {
        changes.push(("server", url));
    }
    if changes.is_empty() {
        return Err("Importez un fichier de sites ou cochez le serveur HTTPS actif. Les autres réglages sont enregistrés automatiquement.".into());
    }
    Ok(changes)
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
    fn collect(self, owner: Option<&Value>, imported: Option<&Value>) -> Result<Bundle, String> {
        let profile = if self.display.display || self.display.filters || self.display.widgets {
            prefs::read_display(owner)?
        } else {
            Value::Null
        };
        let sites = if self.sites {
            let value = match imported {
                Some(v) => v.clone(),
                None => locations::current(prefs::site_data()?.as_deref())?,
            };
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
            data["rules"] = master::item("rules")
                .filter(|_| master::portable_active())
                .unwrap_or_else(|| crate::enterprise::active().rules());
        }
        if self.server {
            data["server"] = active_server(owner)?;
        }
        let mut exported = None;
        if self.display.display || self.display.filters || self.display.widgets {
            let a = portable(&profile, owner, self.display);
            decode(&a.to_string(), owner)?;
            if self.display.widgets && rows(&a, "widgets").is_empty() {
                return Err("Aucun widget transférable. Décochez cette rubrique.".into());
            }
            if self.display.widgets {
                data["format"] = json!("WAPTEXT-Master-3");
            }
            data["appearance"] = a.clone();
            exported = Some(a);
        }
        Ok(Bundle {
            master: data,
            exported,
        })
    }
}
#[derive(PartialEq)]
struct Bundle {
    master: Value,
    exported: Option<Value>,
}
impl Bundle {
    fn single(&self) -> Result<Vec<u8>, String> {
        let body = serde_json::to_string_pretty(&self.master).map_err(|_| ERROR)?;
        master::checked(&body).ok_or(ERROR)?;
        Ok(body.into_bytes())
    }
    fn files(&self) -> Result<Vec<(&'static str, Vec<u8>)>, String> {
        let mut files = vec![(FILE, self.single()?)];
        let pretty = |v: &Value| serde_json::to_vec_pretty(v).map_err(|_| ERROR);
        if let Some(s) = self.master.get("sites") {
            let bytes = serde_json::to_vec(s).map_err(|_| ERROR)?;
            if bytes.len() > super::MAX_FILE {
                return Err(ERROR.into());
            }
            files.push(("WAPTEXT-Sites.json", bytes))
        }
        if let Some(value) = &self.exported {
            let bytes = pretty(value)?;
            if bytes.len() > super::MAX_FILE {
                return Err(ERROR.into());
            }
            files.push(("WAPTEXT-Affichage.json", bytes))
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
#[derive(Default, Clone)]
struct Imports {
    map: Option<Value>,
    rules: Option<Value>,
}
fn empty() -> Value {
    json!({"format":"WAPTEXT-Sites-1","places":[]})
}
impl Imports {
    fn with_file(&self, kind: &str, text: &str) -> Result<Self, String> {
        let mut candidate = self.clone();
        let data = locations::prepare_import(&empty(), &[text], "complete")?;
        if rows(&data, "places").is_empty() {
            return Err("Aucun site reconnu dans le fichier.".into());
        }
        match kind {
            "loadMap" => candidate.map = Some(data),
            "loadRules" => candidate.rules = Some(data),
            _ => return Err(ERROR.into()),
        }
        candidate.combined()?;
        Ok(candidate)
    }
    fn combined(&self) -> Result<Option<Value>, String> {
        match (&self.map, &self.rules) {
            (None, None) => Ok(None),
            (Some(one), None) | (None, Some(one)) => Ok(Some(one.clone())),
            (Some(a), Some(b)) => {
                locations::prepare_import(&empty(), &[&a.to_string(), &b.to_string()], "complete")
                    .map(Some)
            }
        }
    }
}

#[derive(Default)]
pub(crate) struct State {
    pending: Option<(Parts, Option<Value>, Bundle)>,
    imports: Imports,
    id: u64,
}

#[cfg(all(windows, not(test)))]
fn save(file: &str, bytes: &[u8]) -> Result<(), String> {
    let folder = crate::native::pick("pack")?;
    crate::schedule::write_new(&folder, file, bytes)
}
#[cfg(any(not(windows), test))]
fn save(_: &str, _: &[u8]) -> Result<(), String> {
    Err("Sélectionnez un dossier dans Windows.".into())
}

#[cfg(test)]
const CSV:&str="Type;Id;VilleId;Nom;Alias;Latitude;Longitude\nVille;1;;Ville test;;;\nSite;2;1;Atelier;Bâtiment A;43.5;5.5";
#[cfg(test)]
const RULES: &str = r#"{"CONF":[{"PreprodSite":"007"}],"OUBase":[{"Nom":"PREPROD","OU":"OU=Essai,DC=example,DC=invalid"}],"OUSite":[{"Nom":"Atelier","OU":"OU=Essai,DC=example,DC=invalid"}],"TAGS":[{"Site":"Atelier","Tag":"AB"}],"NameCatalogue":[{"Site":"AB","Service":"010"}]}"#;
fn choose(_kind: &str) -> Result<String, String> {
    #[cfg(test)]
    return Ok((if _kind == "loadMap" { CSV } else { RULES }).into());
    #[cfg(all(windows, not(test)))]
    return crate::desktop::import(&crate::native::pick("portable")?);
    #[cfg(all(not(windows), not(test)))]
    Err("Import réservé à Windows.".into())
}
impl State {
    pub(crate) fn run(&mut self, f: &Value, owner: Option<&Value>) -> Data {
        let mut note = "";
        let op = super::text(f, "op");
        if op != "save" {
            self.pending = None
        }
        match op {
            "loadMap" | "loadRules" => {
                let text = zeroize::Zeroizing::new(choose(op)?);
                self.imports = self.imports.with_file(op, &text)?;
            }
            "clearMap" => self.imports.map = None,
            "clearRules" => self.imports.rules = None,
            "open" => (),
            "applyPortable" => {
                if !master::portable_for_save()? {
                    return Err("Enregistrement direct réservé au mode portable.".into());
                }
                let imported = self.imports.combined()?;
                let server = (f["server"] == "1")
                    .then(|| active_server(owner))
                    .transpose()?;
                let changes = direct_changes(imported.as_ref(), server.as_ref())?;
                master::save(&changes)?;
                self.imports = Imports::default();
                note = "WAPTEXT-Master.json mis à jour à côté de WAPTEXT.exe.";
                let mut out = self.render(owner, note)?;
                out["prefs"] = prefs::init();
                return Ok(out);
            }
            "exportPortable" | "preview" => {
                let mut parts = Parts::parse(f, owner.is_some())?;
                let imported = self.imports.combined()?;
                if imported.is_some() {
                    parts.sites = true
                }
                let data = parts.collect(owner, imported.as_ref())?;
                if op == "exportPortable" {
                    save(FILE, &data.single()?)?;
                    note="WAPTEXT-Master.json enregistré. Placez-le à côté de WAPTEXT.exe et relancez WAPTEXT.";
                } else {
                    let files = data
                        .files()?
                        .iter()
                        .map(|(name, bytes)| format!("<li>{name} · {} octets</li>", bytes.len()))
                        .collect::<String>();
                    self.id = self.id.wrapping_add(1);
                    self.pending = Some((parts, identity(owner), data));
                    let html = format!(
                        r#"<section class="card"><h2>Archive de configuration</h2><p>Pour la version portable, seul WAPTEXT-Master.json est nécessaire. Le ZIP ajoute les fichiers d’import séparés et les empreintes.</p><ul>{files}</ul><div class="actions"><button class="gradient" data-op="save" data-key="{}">Créer le ZIP…</button><button class="outline" data-op="open">Retour</button></div></section>"#,
                        self.id
                    );
                    return Ok(json!({"html":html}));
                }
            }
            "save" => {
                let (parts, account, data) = self.pending.as_ref().ok_or(STALE)?;
                if f["key"] != self.id.to_string()
                    || identity(owner) != *account
                    || parts.collect(owner, self.imports.combined()?.as_ref())? != *data
                {
                    return Err(STALE.into());
                }
                save("WAPTEXT-Configuration.zip", &data.zip()?)?;
                self.pending = None;
                note = "Archive privée WAPTEXT-Configuration.zip enregistrée."
            }
            _ => return Err(ERROR.into()),
        }
        self.render(owner, note)
    }
    fn render(&self, owner: Option<&Value>, note: &str) -> Data {
        use crate::studio::escape as e;
        use std::fmt::Write as _;
        let combined = self.imports.combined()?;
        let current = if combined.is_none() {
            locations::current(prefs::site_data()?.as_deref())?
        } else {
            empty()
        };
        let value = combined.as_ref().unwrap_or(&current);
        let places = rows(value, "places");
        let n = places.len();
        let staged = combined.is_some();
        let mut html = String::new();
        if !note.is_empty() {
            let _ = write!(html, r#"<div class="ws-alert">{}</div>"#, e(note));
        }
        html.push_str(r#"<section class="card"><h2>Importer les fichiers</h2><div class="ws-pair portable-inputs">"#);
        for (v, key, title, help) in [
            (
                &self.imports.map,
                "Map",
                "Sites et communes",
                "CSV des lieux ou référentiel de sites",
            ),
            (
                &self.imports.rules,
                "Rules",
                "Codes et préproduction",
                "Configuration JSON des sites et services",
            ),
        ] {
            let _ = write!(
                html,
                r#"<div class="portable-source"><strong>{title}</strong><p>{help}</p><div class="actions">"#
            );
            let label = if v.is_some() {
                "Changer le fichier"
            } else {
                "Importer"
            };
            let _ = write!(
                html,
                r#"<button class="outline" data-op="load{key}">{label}…</button>"#
            );
            if let Some(source) = v {
                let size = rows(source, "places").len();
                let plural = if size > 1 { "s" } else { "" };
                let _ = write!(
                    html,
                    r#"<button class="link" data-op="clear{key}">Retirer</button><span class="tag blue">{size} site{plural} lu{plural}</span>"#
                );
            }
            html.push_str("</div></div>")
        }
        html.push_str("</div>");
        if staged {
            let mut list = String::new();
            for row in places {
                let service = e(super::text(row, "preprodService"));
                let stage = if locations::is_preprod(row) {
                    if service.is_empty() {
                        "Oui".to_owned()
                    } else {
                        format!("Service {service}")
                    }
                } else {
                    "—".to_owned()
                };
                let services = rows(row, "services")
                    .iter()
                    .filter_map(Value::as_str)
                    .map(e)
                    .collect::<Vec<_>>()
                    .join(", ");
                let _ = write!(
                    list,
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{stage}</td><td>{services}</td></tr>",
                    e(super::text(row, "label")),
                    e(super::text(row, "town")),
                    e(super::text(row, "code"))
                );
            }
            let plural = if n > 1 { "s" } else { "" };
            let count = places.iter().filter(|v| locations::is_preprod(v)).count();
            let with_coords = places
                .iter()
                .filter(|v| v["lat"].is_number() && v["lon"].is_number())
                .count();
            let help = if master::writable() {
                "L’enregistrement direct remplace la liste des sites par les données ci-dessus. L’export crée une copie séparée."
            } else {
                "Seuls les sites des fichiers choisis seront exportés. Vos réglages actuels restent inchangés."
            };
            let _ = write!(
                html,
                r#"<p><strong>{n} site{plural} à exporter</strong> · Avec coordonnées ({with_coords}) · Préproduction ({count})</p><div class="portable-table"><table><thead><tr><th>Site</th><th>Commune</th><th>Code</th><th>Préproduction</th><th>Services</th></tr></thead><tbody>{list}</tbody></table></div><small>{help}</small>"#
            );
        } else {
            let _ = write!(
                html,
                "<p>Vous pouvez aussi exporter les réglages actuels sans importer de fichier.</p>"
            );
        }
        let current_sites = if staged {
            r#"<input type="hidden" name="sites" value="1">"#.to_owned()
        } else if n > 0 {
            format!(
                r#"<label><input type="checkbox" name="sites" value="1" checked> Sites actuels ({n})</label>"#
            )
        } else {
            String::new()
        };
        let mut online = String::new();
        if owner.is_some() {
            online.push_str(r#"<label><input type="checkbox" name="server" value="1"> Serveur HTTPS actif</label>"#);
            if prefs::read_display(owner).is_ok_and(|v| {
                rows(&v, "pins")
                    .iter()
                    .any(|p| super::portable_pin(p, owner))
            }) {
                online.push_str(r#"<label><input type="checkbox" name="widgets" value="1" checked> Widgets transférables</label>"#);
            }
        }
        let actions = if master::writable() {
            r#"<button class="gradient" data-op="applyPortable">Enregistrer dans ce dossier portable</button><button class="outline" data-op="exportPortable">Exporter une copie ailleurs…</button>"#
        } else {
            r#"<button class="gradient" data-op="exportPortable">Exporter la configuration…</button>"#
        };
        let intro = if master::writable() {
            "Les réglages sont enregistrés automatiquement dans <strong>WAPTEXT-Master.json</strong> à côté de <strong>WAPTEXT.exe</strong>. L’enregistrement direct applique les sites importés et le serveur HTTPS si vous le cochez. Les autres cases concernent uniquement les copies exportées."
        } else {
            "Placez <strong>WAPTEXT-Master.json</strong> à côté de <strong>WAPTEXT.exe</strong>, puis lancez WAPTEXT. Le fichier est lu automatiquement et mis à jour à chaque réglage."
        };
        let _ = write!(
            html,
            r#"</section><section class="card"><h2>Configuration en un seul fichier</h2><p>{intro}</p><form><div class="actions">{actions}</div><details><summary>Autres réglages et export ZIP</summary><div class="ws-pair">{current_sites}<label><input type="checkbox" name="rules" value="1" checked> Lecture des codes de sites</label><label><input type="checkbox" name="display" value="1" checked> Apparence et graphiques</label><label><input type="checkbox" name="filters" value="1" checked> Filtres transférables</label>{online}</div><button class="outline" data-op="preview">Préparer un ZIP avec fichiers séparés</button></details></form><small>Fichier privé, sans compte, mot de passe, certificat, chemin d’annuaire ni script.</small></section><p>{}</p>"#,
            e(&master::summary())
        );
        Ok(json!({"html":html,"message":note}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    #[test]
    fn direct_save_changes_only_staged_sites_and_explicit_server() {
        let sites = Imports::default()
            .with_file("loadMap", CSV)
            .unwrap()
            .combined()
            .unwrap()
            .unwrap();
        let server = active_server(Some(&json!({"server":"https://demo.invalid"}))).unwrap();
        assert_eq!(
            direct_changes(Some(&sites), None).unwrap(),
            vec![("sites", &sites)]
        );
        assert_eq!(
            direct_changes(None, Some(&server)).unwrap(),
            vec![("server", &server)]
        );
        assert_eq!(
            direct_changes(Some(&sites), Some(&server)).unwrap(),
            vec![("sites", &sites), ("server", &server)]
        );
        assert!(direct_changes(None, None).is_err());
        assert!(active_server(None).is_err());
        assert!(active_server(Some(&json!({"server":"https://demo.invalid/path"}))).is_err());
    }
    #[test]
    fn both_orders_export_one_validated_site_without_directory_data() {
        let map = ("loadMap", CSV);
        let rules = ("loadRules", RULES);
        let mut previous = None;
        for [(a, one), (b, two)] in [[map, rules], [rules, map]] {
            let first = Imports::default().with_file(a, one).unwrap();
            let original = first.combined().unwrap();
            assert!(first.with_file(b, "{").is_err());
            assert_eq!(first.combined().unwrap(), original);
            let merged = first
                .with_file(b, two)
                .unwrap()
                .combined()
                .unwrap()
                .unwrap();
            assert_eq!(merged["places"].as_array().unwrap().len(), 1);
            let site = &merged["places"][0];
            assert_eq!(site["town"], "Ville test");
            assert_eq!(site["code"], "AB");
            assert_eq!(site["preprod"], true);
            assert_eq!(site["preprodService"], "007");
            assert_eq!(site["services"], json!(["010"]));
            let parts = Parts::parse(
                &json!({"sites":"1","rules":"1","display":"1","filters":"1"}),
                false,
            )
            .unwrap();
            let file = String::from_utf8(
                parts
                    .collect(None, Some(&merged))
                    .unwrap()
                    .single()
                    .unwrap(),
            )
            .unwrap();
            assert_eq!(master::checked(&file).unwrap()["sites"], merged);
            assert!(!["OU=", "DC=", "CONF", "OUBase", "NameCatalogue", "TAGS"]
                .iter()
                .any(|k| file.contains(k)));
            if let Some(s) = previous {
                assert_eq!(s, file)
            }
            previous = Some(file);
        }
    }
    #[test]
    fn published_examples_match_the_portable_preview() {
        let map = include_str!("../../../Atelier/Exemples/cartographie.csv");
        let rules = include_str!("../../../Atelier/Exemples/parametres.txt");
        let mut screen = State::default();
        screen.imports = screen
            .imports
            .with_file("loadRules", rules)
            .unwrap()
            .with_file("loadMap", map)
            .unwrap();
        let html = screen.render(None, "").unwrap()["html"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(
            html.contains("Service 004") && html.contains("015") && !html.contains("CHAMP_EXCLU")
        );
        let selected = screen.imports.combined().unwrap().unwrap();
        let file = Parts::parse(&json!({"sites":"1"}), false)
            .unwrap()
            .collect(None, Some(&selected))
            .unwrap()
            .single()
            .unwrap();
        let master = master::checked(std::str::from_utf8(&file).unwrap()).unwrap();
        let places = rows(&master["sites"], "places");
        assert_eq!(places.len(), 2);
        let pilot = places.iter().find(|p| locations::is_preprod(p)).unwrap();
        assert_eq!(pilot["label"], "Atelier / Est");
        assert_eq!(pilot["code"], "ZA");
        assert_eq!(pilot["lat"], 46.5);
        assert_eq!(pilot["preprodService"], "004");
        assert_eq!(pilot["services"], json!(["015"]));
    }

    #[test]
    fn roundtrip() {
        let o = json!({"server":"https://example.invalid","user":"never_export","secret":"private_test"});
        let p = Parts::parse(
            &json!({"display":"1","rules":"1","filters":"1","server":"1"}),
            true,
        )
        .unwrap();
        let data = p.collect(Some(&o), None).unwrap();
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
