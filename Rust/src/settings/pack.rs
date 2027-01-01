//! Projection des seules rubriques transférables. Aucun binaire ni script dans le ZIP.
use super::{compare, decode, identity, portable, rows, Choices, Data};
use crate::{
    master, prefs,
    studio::locations::{self, unassigned_preprod},
};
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

// Une copie peut réutiliser le rattachement du dossier portable actif.
// Ne pas consulter les valeurs communes de la machine ou du profil Windows.
fn portable_sites() -> Option<Value> {
    master::portable_active().then(master::sites).flatten()
}

fn sites_for_export(mut incoming: Value, previous: Option<&Value>, requested: &str) -> Data {
    if !requested.is_empty() {
        return sites_for_save(&empty(), &incoming, requested);
    }
    if let Some(previous) = previous {
        locations::restore_preprod(&mut incoming, previous)?;
        locations::check(&incoming)?;
        locations::unambiguous(&incoming)?;
    }
    Ok(incoming)
}

fn target_field(
    cfg: &Value,
    selected: &str,
    projected: Option<&Value>,
    inferred: bool,
) -> Result<String, String> {
    use crate::studio::escape as e;
    use std::fmt::Write as _;
    let Some(source) = unassigned_preprod(cfg) else {
        return Ok(String::new());
    };
    let links = locations::linked_codes(cfg)?;
    let mut options = String::new();
    for site in rows(cfg, "places") {
        let code = super::text(site, "code");
        if !matches!(code, "" | "-") && code != source && !links.contains_key(code) {
            let _ = write!(
                options,
                r#"<option value="{}">{}</option>"#,
                e(code),
                e(super::text(site, "label"))
            );
        }
    }
    let mut hint = format!("Code de préproduction {}. Sélectionnez un code ou saisissez celui du site de destination, même absent des fichiers.", e(source));
    if let Some(projected) = projected.filter(|_| selected.is_empty()) {
        if let Some(target) = locations::linked_codes(projected)?.get(source) {
            if inferred {
                hint = format!("Rattachement {} → {} au siège. Sans code déclaré, le préfixe unique du nom est utilisé. Vérifiez le résultat ou indiquez un autre code.", e(source), e(target));
            } else {
                hint = format!("Rattachement {} → {} repris du dossier portable. Laissez ce champ vide pour le conserver dans le JSON et le ZIP, ou indiquez une autre destination.", e(source), e(target));
            }
        }
    }
    Ok(format!(
        r#"<label class="field"><span>Rattacher la préproduction au site</span><input name="preprodTarget" list="packPreprodSites" maxlength="8" autocomplete="off" placeholder="Code facultatif" value="{}" aria-describedby="packPreprodHelp"></label><datalist id="packPreprodSites">{options}</datalist><small id="packPreprodHelp">{hint}</small>"#,
        e(selected)
    ))
}

// Lors du remplacement sur place, conserver aussi les autres liens du dossier.
fn sites_for_save(current: &Value, incoming: &Value, requested: &str) -> Data {
    let source = unassigned_preprod(incoming);
    if !requested.is_empty() && source.is_none() {
        return Err("Aucun code de préproduction à rattacher dans cet import.".into());
    }
    // Une liste vide garde la trace d’un retrait. Elle suit la fiche comme les liens.
    let known = rows(current, "places")
        .iter()
        .filter(|site| site["linkedCodes"].is_array())
        .filter(|site| !matches!(super::text(site, "code"), "" | "-"))
        .map(|site| (super::text(site, "code"), site))
        .collect::<std::collections::BTreeMap<_, _>>();
    let mut next = incoming.clone();
    // Un import historique peut ne contenir que la préproduction. Reprendre
    // sa destination connue avec ses coordonnées au lieu de créer un doublon.
    let previous = locations::linked_codes(current)?;
    if let Some(&target) = source.and_then(|code| previous.get(code)) {
        if (requested.is_empty() || requested == target)
            && !rows(&next, "places")
                .iter()
                .any(|site| site["code"] == target)
        {
            let parent = known.get(target).ok_or(STALE)?;
            let record = json!({"format":"WAPTEXT-Sites-1","places":[parent]});
            next = locations::prepare_import(&next, &[&record.to_string()], "complete")?;
        }
    }
    for site in next["places"].as_array_mut().ok_or(ERROR)? {
        if site.get("linkedCodes").is_none() {
            if let Some(old) = known.get(super::text(site, "code")) {
                let mut codes = rows(old, "linkedCodes").to_vec();
                if !requested.is_empty() && site["code"] != requested {
                    codes.retain(|c| c.as_str() != source);
                }
                if !codes.is_empty() || rows(old, "linkedCodes").is_empty() {
                    site["linkedCodes"] = Value::Array(codes);
                }
            }
        }
    }
    if let Some(code) = source {
        if !requested.is_empty() {
            locations::attach(&mut next, code, requested)?;
        }
    }
    // Deux listes valides peuvent se contredire après rapprochement.
    locations::check(&next)?;
    locations::unambiguous(&next)?;
    Ok(next)
}

// Même préproduction libre et liste de rattachements déjà saisie sur ce siège :
// son absence de cette liste est un retrait, comme dans Sites et lieux.
fn withdrawn(previous: Option<&Value>, incoming: &Value, seat: &str) -> bool {
    previous.is_some_and(|old| {
        unassigned_preprod(old) == unassigned_preprod(incoming)
            && rows(old, "places")
                .iter()
                .any(|site| site["code"] == seat && site["linkedCodes"].is_array())
    })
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
    supervision: bool,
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
            supervision: yes("supervision"),
        };
        if !online && (p.server || d.widgets) {
            return Err("Connectez-vous pour inclure le serveur ou les widgets.".into());
        }
        if !(p.sites || p.rules || p.server || p.supervision || d.display || d.filters || d.widgets)
        {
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
        if self.supervision {
            let boards = prefs::export_supervision(owner)?;
            if boards.is_null() {
                return Err("Aucun tableau enregistré. Décochez la supervision ou enregistrez une composition.".into());
            }
            data["format"] = json!("WAPTEXT-Master-3");
            data["supervision"] = boards;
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
    map: Option<locations::Source>,
    rules: Option<locations::Source>,
}
fn empty() -> Value {
    json!({"format":"WAPTEXT-Sites-1","places":[]})
}
impl Imports {
    fn with_file(&self, kind: &str, text: &str) -> Result<Self, String> {
        let mut candidate = self.clone();
        for file in [&mut candidate.map, &mut candidate.rules]
            .into_iter()
            .flatten()
        {
            file.catalog.clear_directory();
        }
        let data = locations::project(text)?;
        if rows(&data.data, "places").is_empty() && !data.waiting() {
            return Err("Aucun site reconnu dans le fichier.".into());
        }
        match kind {
            "loadMap" => candidate.map = Some(data),
            "loadRules" => candidate.rules = Some(data),
            _ => return Err(ERROR.into()),
        }
        // Les noms complets des OU peuvent départager un motif commun
        // aux lieux. Dans ce cas, valider la paire seulement après refresh.
        if ![&candidate.map, &candidate.rules]
            .into_iter()
            .flatten()
            .any(|f| f.catalog.has_roots())
        {
            candidate.combined()?;
        }
        Ok(candidate)
    }
    // Seulement lors d'une nouvelle sélection ou d'une relecture demandée.
    // Les copies et l'enregistrement réutilisent exactement l’aperçu.
    fn refresh(
        &mut self,
        offline: bool,
        read: impl FnOnce(&mut locations::Catalog),
    ) -> Result<(), String> {
        for file in [&mut self.map, &mut self.rules].into_iter().flatten() {
            file.catalog.clear_directory();
        }
        if offline {
            return self.combined().map(|_| ());
        }
        if let (Some(a), Some(b)) = (&mut self.map, &mut self.rules) {
            if a.catalog.has_roots() && !b.labels(Some(a)).is_empty() {
                read(&mut a.catalog);
            } else if b.catalog.has_roots() && !a.labels(Some(b)).is_empty() {
                read(&mut b.catalog);
            }
        }
        self.combined().map(|_| ())
    }
    fn directory_status(&self) -> Option<&str> {
        [&self.map, &self.rules]
            .into_iter()
            .flatten()
            .find_map(|file| file.catalog.directory_status())
    }
    fn combined(&self) -> Result<Option<Value>, String> {
        match (&self.map, &self.rules) {
            (None, None) => Ok(None),
            (Some(one), None) | (None, Some(one)) => Ok(Some(one.data.clone())),
            (Some(a), Some(b)) => a.pair(b).map(Some),
        }
    }
    fn waiting(&self) -> bool {
        match (&self.map, &self.rules) {
            (Some(one), None) | (None, Some(one)) => one.waiting(),
            _ => false,
        }
    }
    fn resolve(
        &self,
        previous: Option<&Value>,
        requested: &str,
        hosts: &[Value],
    ) -> Result<(Option<Value>, Option<String>), String> {
        if self.waiting() {
            return Err(locations::NEED_PLACES.into());
        }
        let mut data = self.combined()?;
        let mut suggestion = None;
        if let Some(sites) = data
            .as_mut()
            .filter(|_| self.map.is_some() && self.rules.is_some())
        {
            // Le siège garde le code trouvé. Seul le lien retiré n’est pas proposé.
            suggestion = locations::suggest_seat(sites, previous, requested, hosts)?
                .filter(|seat| !withdrawn(previous, sites, seat));
        }
        Ok((data, suggestion))
    }
    fn for_export(&self, target: &str, hosts: &[Value]) -> Result<Option<Value>, String> {
        let previous = portable_sites();
        let (data, suggestion) = self.resolve(previous.as_ref(), target, hosts)?;
        let target = suggestion.as_deref().unwrap_or(target);
        match data {
            Some(data) => sites_for_export(data, previous.as_ref(), target).map(Some),
            None if target.is_empty() => Ok(None),
            None => Err(STALE.into()),
        }
    }
    fn prepared(
        &self,
        current: &Value,
        target: &str,
        hosts: &[Value],
    ) -> Result<Option<Value>, String> {
        let (data, suggestion) = self.resolve(Some(current), target, hosts)?;
        let target = suggestion.as_deref().unwrap_or(target);
        match data {
            Some(data) => sites_for_save(current, &data, target).map(Some),
            None if target.is_empty() => Ok(None),
            None => Err(STALE.into()),
        }
    }
}

/// État proposé, gardé ici jusqu’à la confirmation. La page n’en reçoit que des nombres.
struct Proposal {
    before: Value,
    next: Value,
    reopen: bool,
}
/// Réglages actuels au format du fichier maître, avec ou sans dossier portable.
fn current(owner: Option<&Value>) -> Data {
    if master::portable_active() {
        return Ok(master::current().unwrap_or(Value::Null));
    }
    let display = |filters: bool, widgets: bool| Choices { display: filters, filters, widgets };
    let mut out = Value::Null;
    for part in [
        Parts { sites: true, ..Default::default() },
        Parts { rules: true, ..Default::default() },
        Parts { server: true, ..Default::default() },
        Parts { supervision: true, ..Default::default() },
        Parts { display: display(true, false), ..Default::default() },
        Parts { display: display(false, true), ..Default::default() },
    ] {
        // Une rubrique vide ou réservée à une session ouverte manque simplement.
        if let Ok(found) = part.collect(owner, None) {
            let list = compare::sections(&found.master);
            out = master::merged(&out, &list.iter().map(|(k, v)| (*k, v)).collect::<Vec<_>>())?;
        }
    }
    Ok(out)
}
#[derive(Default)]
pub(crate) struct State {
    pending: Option<(Parts, Option<Value>, Bundle, bool)>,
    proposal: Option<Proposal>,
    imports: Imports,
    /// Dernière lecture de chaque zone : date, et cause du refus s’il y en a une.
    read: [Option<(String, Option<String>)>; 2],
    preprod_target: String,
    offline: bool,
    id: u64,
}

#[cfg(test)]
const CSV:&str="Type;Id;VilleId;Nom;Alias;Latitude;Longitude\nVille;1;;Ville test;;;\nSite;2;1;Atelier;Bâtiment A;43.5;5.5";
#[cfg(test)]
const RULES: &str = r#"{"CONF":[{"PreprodSite":"007"}],"OUBase":[{"Nom":"PREPROD","OU":"OU=Essai,DC=example,DC=invalid"}],"OUSite":[{"Nom":"Atelier","OU":"OU=Essai,DC=example,DC=invalid"}],"TAGS":[{"Site":"Atelier","Tag":"AB"}],"NameCatalogue":[{"Site":"AB","Service":"010"}]}"#;
#[cfg(test)]
thread_local! { static CHOSEN: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) }; }
#[cfg(test)]
pub(crate) fn choisir(text: &str) {
    CHOSEN.set(text.into())
}
fn choose(_kind: &str) -> Result<String, String> {
    #[cfg(test)]
    if _kind == "compareMaster" || CHOSEN.with_borrow(|t| !t.is_empty()) {
        return Ok(CHOSEN.with_borrow(String::clone));
    }
    #[cfg(test)]
    return Ok((if _kind == "loadMap" { CSV } else { RULES }).into());
    #[cfg(all(windows, not(test)))]
    return crate::desktop::import(&crate::native::pick("portable")?);
    #[cfg(all(not(windows), not(test)))]
    Err("Import réservé à Windows.".into())
}
impl State {
    pub(crate) fn waiting(&self) -> bool {
        self.pending.is_some()
    }
    pub(crate) fn run(&mut self, f: &Value, owner: Option<&Value>, hosts: &[Value]) -> Data {
        let mut note = "";
        let mut receipt = None;
        let op = super::text(f, "op");
        if op != "save" {
            self.pending = None
        }
        let proposal = self.proposal.take();
        let target = super::text(f, "preprodTarget").trim().to_ascii_uppercase();
        if target.len() > 8 || !target.bytes().all(|c| c.is_ascii_alphanumeric()) {
            return Err("Le code de destination accepte de 1 à 8 lettres ou chiffres.".into());
        }
        match op {
            "loadMap" | "loadRules" | "clearMap" | "clearRules" | "readUnits" | "filesOnly" => {
                let zone = usize::from(op.ends_with("Rules"));
                let now = || crate::ops::stamp(time::OffsetDateTime::now_utc());
                let mut next = match op {
                    "readUnits" | "filesOnly" => self.imports.clone(),
                    "clearMap" => Imports {
                        rules: self.imports.rules.clone(),
                        ..Default::default()
                    },
                    "clearRules" => Imports {
                        map: self.imports.map.clone(),
                        ..Default::default()
                    },
                    _ => {
                        let text = zeroize::Zeroizing::new(choose(op)?);
                        match self.imports.with_file(op, &text) {
                            Ok(next) => next,
                            // Le fichier précédent reste en place. Le refus s’affiche dans sa zone.
                            Err(reason) => {
                                let mut out = {
                                    self.read[zone] = Some((now(), Some(reason.clone())));
                                    self.preprod_target = target;
                                    self.render(owner, "", hosts)?
                                };
                                out["message"] = json!(reason);
                                out["verified"] = json!(false);
                                return Ok(out);
                            }
                        }
                    }
                };
                let offline = match op {
                    "filesOnly" => true,
                    "readUnits" => false,
                    _ => self.offline,
                };
                next.refresh(offline, locations::read_units)?;
                // Le deuxième fichier peut apporter des coordonnées ou
                // résoudre le rattachement. Ne jamais reporter la saisie
                // d’un autre site sur une nouvelle préproduction.
                let source = |data: &Imports| -> Result<Option<String>, String> {
                    Ok(data
                        .combined()?
                        .as_ref()
                        .and_then(unassigned_preprod)
                        .map(str::to_owned))
                };
                let before = if target.is_empty() {
                    None
                } else {
                    source(&self.imports)?
                };
                self.preprod_target = if before.is_some() && before == source(&next)? {
                    target
                } else {
                    String::new()
                };
                self.offline = offline;
                self.imports = next;
                match op {
                    "loadMap" | "loadRules" => self.read[zone] = Some((now(), None)),
                    "clearMap" | "clearRules" => self.read[zone] = None,
                    _ => (),
                }
            }
            "open" => (),
            "compareMaster" | "copyMaster" | "undoMaster" => {
                let before = current(owner)?;
                let (title, next, file) = match op {
                    "compareMaster" => {
                        let text = zeroize::Zeroizing::new(choose(op)?);
                        let file = master::proposed(&text)?;
                        let list = compare::sections(&file);
                        let next = master::merged(&before, &list.iter().map(|(k, v)| (*k, v)).collect::<Vec<_>>())?;
                        ("Fichier choisi".to_owned(), next, Some(file))
                    }
                    "copyMaster" => {
                        let list = master::copies()?;
                        let copy = list.iter().find(|c| c.name == super::text(f, "key")).ok_or("Cette copie n’est plus dans le dossier.")?;
                        (format!("Copie du {}", copy.date), copy.value.clone()?, None)
                    }
                    _ => ("Avant le dernier réglage".to_owned(), master::before_last().ok_or("Aucun réglage de cette session à annuler.")?, None),
                };
                let rows = compare::table(&before, &next, file.as_ref());
                self.id = self.id.wrapping_add(1);
                let reopen = ["rules", "server", "supervision"].iter().any(|k| before.get(k) != next.get(k));
                let locks = next["appearance"]["display"]["readOnly"] == true && before["appearance"]["display"]["readOnly"] != true;
                let out = json!({
                    "html":r#"<section class="card pk-proposal"><h2>Comparer avant de remplacer</h2></section>"#,
                    "proposal":{"title":title,"rows":rows,"id":self.id.to_string(),"same":before == next,
                        "write":master::writable(),"whole":file.is_none(),"reopen":reopen,"locks":locks}
                });
                if before != next && master::writable() {
                    self.proposal = Some(Proposal { before, next, reopen });
                }
                return Ok(out);
            }
            "applyMaster" => {
                let p = proposal.filter(|_| f["key"] == self.id.to_string()).ok_or(STALE)?;
                master::replace(&p.before, &p.next)?;
                self.imports = Imports::default();
                self.read = Default::default();
                self.preprod_target.clear();
                let note = if p.reopen {
                    "WAPTEXT-Master.json remplacé. L’ancien état est gardé dans les copies. Rouvrez WAPTEXT pour appliquer le serveur, les codes de sites et la supervision."
                } else {
                    "WAPTEXT-Master.json remplacé. L’ancien état est gardé dans les copies."
                };
                let mut out = self.render(owner, note, hosts)?;
                out["savedSites"] = master::sites().unwrap_or_else(empty);
                out["prefs"] = prefs::init();
                return Ok(out);
            }
            "applyPortable" => {
                if !master::portable_for_save()? {
                    return Err("Enregistrement direct réservé au mode portable.".into());
                }
                let imported = self
                    .imports
                    .prepared(&master::sites().unwrap_or_else(empty), &target, hosts)?;
                let server = (f["server"] == "1")
                    .then(|| active_server(owner))
                    .transpose()?;
                let changes = direct_changes(imported.as_ref(), server.as_ref())?;
                master::save(&changes)?;
                self.imports = Imports::default();
                self.preprod_target.clear();
                note = if imported.is_some() {
                    "WAPTEXT-Master.json mis à jour. Les sites et les rattachements sont à jour sur le relevé courant."
                } else {
                    "WAPTEXT-Master.json mis à jour à côté de WAPTEXT.exe."
                };
                let mut out = self.render(owner, note, hosts)?;
                if let Some(sites) = imported {
                    out["savedSites"] = sites;
                }
                out["prefs"] = prefs::init();
                return Ok(out);
            }
            "exportPortable" | "preview" => {
                let mut parts = Parts::parse(f, owner.is_some())?;
                let imported = self.imports.for_export(&target, hosts)?;
                if imported.is_some() {
                    parts.sites = true
                }
                let data = parts.collect(owner, imported.as_ref())?;
                self.preprod_target = target;
                {
                    // Rien ne s’écrit ici : le contenu exact est montré, puis confirmé.
                    let archive = op == "preview";
                    let list = if archive { data.files()? } else { vec![(FILE, data.single()?)] };
                    let files = list
                        .iter()
                        .map(|(name, bytes)| format!("<li>{name} · <span class=\"pk-size\">{} octets</span></li>", bytes.len()))
                        .collect::<String>();
                    let mut summary = String::new();
                    if let Some(sites) = imported.as_ref() {
                        if let Some(pilot) = rows(sites, "places")
                            .iter()
                            .find(|row| locations::is_preprod(row))
                        {
                            let code = super::text(pilot, "code");
                            if let Some(target) = locations::linked_codes(sites)?.get(code) {
                                summary = format!(
                                    "<p>Préproduction · rattachement {} → {}</p>",
                                    crate::studio::escape(code),
                                    crate::studio::escape(target)
                                );
                            }
                        }
                    }
                    self.id = self.id.wrapping_add(1);
                    let recap = compare::recap(&data.master);
                    self.pending = Some((parts, identity(owner), data, archive));
                    let (title, about, act) = if archive {
                        ("Archive de configuration", "Pour la version portable, seul WAPTEXT-Master.json est nécessaire. Le ZIP ajoute les fichiers d’import séparés et les empreintes.", "Créer le ZIP…")
                    } else {
                        ("Contenu du fichier à exporter", "Vérifiez ce qui part avant de choisir le dossier. Un fichier déjà présent n’est jamais remplacé.", "Créer le fichier…")
                    };
                    let html = format!(
                        r#"<section class="card pk-recap"><h2>{title}</h2><p>{about}</p>{summary}<ul>{files}</ul><p>Aucun fichier n’est encore écrit. Aucun compte, mot de passe ni certificat n’est inclus.</p><div class="actions"><button class="gradient" data-op="save" data-key="{}">{act}</button><button class="outline" data-op="open">Annuler</button></div></section>"#,
                        self.id
                    );
                    return Ok(json!({"html":html,"recap":recap}));
                }
            }
            "save" => {
                let (parts, account, data, archive) = self.pending.as_ref().ok_or(STALE)?;
                if f["key"] != self.id.to_string()
                    || identity(owner) != *account
                    || parts.collect(
                        owner,
                        self.imports
                            .for_export(&self.preprod_target, hosts)?
                            .as_ref(),
                    )? != *data
                {
                    return Err(STALE.into());
                }
                receipt = Some(if *archive {
                    crate::desktop::export_config("masterZip", &data.zip()?)?
                } else {
                    crate::desktop::export_config("masterJson", &data.single()?)?
                });
                self.pending = None;
            }
            _ => return Err(ERROR.into()),
        }
        let mut out = self.render(owner, note, hosts)?;
        if let Some(value) = receipt {
            out["exportReceipt"] = value
        }
        Ok(out)
    }
    fn render(&self, owner: Option<&Value>, note: &str, hosts: &[Value]) -> Data {
        use crate::studio::escape as e;
        use std::fmt::Write as _;
        let staged = self.imports.map.is_some() || self.imports.rules.is_some();
        let previous = staged.then(portable_sites).flatten();
        let waiting = self.imports.waiting();
        let (combined, suggestion) = if waiting {
            (None, None)
        } else {
            self.imports
                .resolve(previous.as_ref(), &self.preprod_target, hosts)?
        };
        let effective = suggestion.as_deref().unwrap_or(&self.preprod_target);
        let mut warning = None;
        let projected = if let Some(raw) = &combined {
            match sites_for_export(raw.clone(), previous.as_ref(), effective) {
                Ok(data) => data,
                Err(reason) => {
                    // Laisser le choix de destination accessible en cas de conflit.
                    warning = Some(reason);
                    raw.clone()
                }
            }
        } else {
            locations::current(prefs::site_data()?.as_deref())?
        };
        let places = rows(&projected, "places");
        let n = places.len();
        let mut html = String::new();
        if !note.is_empty() {
            let _ = write!(html, r#"<div class="ws-alert">{}</div>"#, e(note));
        }
        html.push_str(r#"<section class="card"><h2>Importer les fichiers</h2><div class="ws-pair portable-inputs">"#);
        for (i, (v, key, title, help)) in [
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
                "Configuration JSON des sites, rattachements et services",
            ),
        ]
        .into_iter()
        .enumerate()
        {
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
                let size = rows(&source.data, "places").len();
                let plural = if size > 1 { "s" } else { "" };
                let _ = write!(
                    html,
                    r#"<button class="link" data-op="clear{key}">Retirer</button><span class="tag blue">{size} site{plural} lu{plural}</span>"#
                );
            }
            html.push_str("</div>");
            let _ = match &self.read[i] {
                None => write!(html, "<small>Aucun fichier lu dans cette session.</small>"),
                Some((date, None)) => write!(
                    html,
                    "<small>Lu le {} · aucune erreur</small>",
                    crate::formats::text(date)
                ),
                Some((date, Some(reason))) => write!(
                    html,
                    r#"<div class="ws-alert">Lu le {} · 1 erreur · fichier refusé, rien n’a été repris. {}</div>"#,
                    crate::formats::text(date),
                    e(reason)
                ),
            };
            html.push_str("</div>")
        }
        html.push_str("</div>");
        if self.offline {
            html.push_str(r#"<div class="actions"><small>Fichiers seuls</small><button class="link" data-op="readUnits">Lire les OU du domaine</button></div>"#);
        } else {
            let status = self.imports.directory_status();
            let text = status.unwrap_or(
                "Avec les deux fichiers, les OU de sites sont lues dans le domaine Windows.",
            );
            let _ = write!(html, r#"<div class="actions"><small>{}</small>"#, e(text));
            if status.is_some() {
                html.push_str(r#"<button class="link" data-op="readUnits">Relire les OU</button>"#);
            }
            html.push_str(
                r#"<button class="link" data-op="filesOnly">Fichiers seuls</button></div>"#,
            );
        }
        if waiting {
            let _ = write!(html, "<p>{}</p></section>", locations::NEED_PLACES);
            return Ok(json!({"html":html,"message":note}));
        }
        let mut allow_direct = master::writable();
        let mut target = String::new();
        if let Some(value) = &combined {
            if let Some(reason) = warning {
                let _ = write!(
                    html,
                    r#"<div class="ws-alert">Export à vérifier. {} Corrigez la destination ou les fichiers importés.</div>"#,
                    e(&reason)
                );
            }
            let (map, rules) = (self.imports.map.as_ref(), self.imports.rules.as_ref());
            for (file, other) in [(map, rules), (rules, map)] {
                let labels = file.map(|file| file.labels(other)).unwrap_or_default();
                if let Some((coded, total)) = locations::coverage(places, &labels) {
                    let rest = match total - coded {
                        0 => "tous ont un code".to_owned(),
                        n => format!("{n} sans code"),
                    };
                    let _ = write!(html,"<p><strong>Codes des lieux · {coded} sur {total}</strong> · {rest}</p>");
                }
            }
            let mut list = String::new();
            let mut attached = 0;
            for row in places {
                let service = e(super::text(row, "preprodService"));
                let stage = if locations::is_preprod(row) {
                    if service.is_empty() {
                        "Oui".to_owned()
                    } else {
                        format!("Service {service}")
                    }
                } else {
                    "–".to_owned()
                };
                let codes = |key| {
                    rows(row, key)
                        .iter()
                        .filter_map(Value::as_str)
                        .map(e)
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                let services = codes("services");
                let links = codes("linkedCodes");
                attached += rows(row, "linkedCodes").len();
                let _ = write!(
                    list,
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{links}</td><td>{stage}</td><td>{services}</td></tr>",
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
            // Un nombre nul devient une phrase.
            let facts = [
                (with_coords, "Avec coordonnées", "Aucun point sur la carte"),
                (count, "Préproduction", "Sans préproduction"),
                (attached, "Rattachements", "Aucun code rattaché"),
            ]
            .map(|(n, some, none)| if n > 0 { format!(" · {some} ({n})") } else { format!(" · {none}") })
            .concat();
            let help = if allow_direct {
                "Ce tableau présente la copie à exporter. L’enregistrement direct remplace la liste des sites et conserve les autres rattachements du dossier pour les mêmes codes."
            } else {
                "L’export crée une copie et laisse vos réglages actuels inchangés."
            };
            let _ = write!(
                html,
                r#"<p><strong>{n} site{plural} à exporter</strong>{facts}</p><div class="portable-table"><table><thead><tr><th>Site</th><th>Commune</th><th>Code</th><th>Codes rattachés</th><th>Préproduction</th><th>Services</th></tr></thead><tbody>{list}</tbody></table></div><small>{help}</small>"#
            );
            target = target_field(
                value,
                &self.preprod_target,
                Some(&projected),
                suggestion.is_some(),
            )?;
            if let Some(before) = previous.filter(|_| allow_direct) {
                match sites_for_save(&before, value, effective) {
                    Ok(after) => {
                        locations::changes(&mut html, &before, &after);
                    }
                    Err(reason) => {
                        allow_direct = false;
                        let _ = write!(
                            html,
                            r#"<div class="ws-alert">Enregistrement direct indisponible. {} Vérifiez les rattachements dans les lieux.</div>"#,
                            e(&reason)
                        );
                    }
                }
            }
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
        if prefs::export_supervision(owner).is_ok_and(|v| !v.is_null()) {
            online.push_str(r#"<label><input type="checkbox" name="supervision" value="1" checked> Supervision et présentations, titres inclus, sans relevés</label>"#);
        }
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
        let actions = if allow_direct {
            r#"<button class="gradient" type="button" data-op="applyPortable">Enregistrer dans ce dossier portable</button><button class="outline" type="button" data-op="exportPortable">Exporter une copie ailleurs</button>"#
        } else {
            r#"<button class="gradient" type="button" data-op="exportPortable">Exporter la configuration</button>"#
        };
        let intro = if master::writable() {
            "Les réglages sont enregistrés automatiquement dans <strong>WAPTEXT-Master.json</strong> à côté de <strong>WAPTEXT.exe</strong>. L’enregistrement direct applique les sites importés et le serveur HTTPS si vous le cochez. Les autres cases concernent uniquement les copies exportées."
        } else {
            "Placez <strong>WAPTEXT-Master.json</strong> à côté de <strong>WAPTEXT.exe</strong>, puis lancez WAPTEXT. Le fichier est lu automatiquement et mis à jour à chaque réglage."
        };
        let _ = write!(
            html,
            r#"</section><section class="card"><h2>Configuration en un seul fichier</h2><p>{intro}</p><form>{target}<div class="actions">{actions}</div><details><summary>Autres réglages et export ZIP</summary><div class="ws-pair">{current_sites}<label><input type="checkbox" name="rules" value="1" checked> Lecture des codes de sites</label><label><input type="checkbox" name="display" value="1" checked> Apparence et graphiques</label><label><input type="checkbox" name="filters" value="1" checked> Filtres transférables</label>{online}</div><button class="outline" type="button" data-op="preview">Préparer un ZIP avec fichiers séparés</button></details></form><small>Fichier privé, sans compte, mot de passe, certificat, chemin d’annuaire ni script.</small></section><p>{}</p>"#,
            e(&master::summary())
        );
        let mut out = json!({"html":html,"message":note,"compare":true,"undo":master::before_last().is_some()});
        if master::writable() {
            out["copies"] = compare::copies();
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn pilot_sites() -> Value {
        json!({"format":"WAPTEXT-Sites-1","places":[
            {"label":"Essai","town":"","aliases":[],"code":"AA","preprod":true,"preprodService":"007"},
            {"label":"Centre","town":"","aliases":[],"code":"BC"}
        ]})
    }

    #[test]
    fn ajouter_le_csv_ne_perd_pas_le_choix_en_cours() {
        let mut screen = State::default();
        screen.run(&json!({"op":"loadRules"}), None, &[]).unwrap();
        let reply = screen
            .run(&json!({"op":"loadMap","preprodTarget":"xy"}), None, &[])
            .unwrap();
        assert_eq!(screen.preprod_target, "XY");
        assert!(reply["html"].as_str().unwrap().contains(r#"value="XY""#));
        screen
            .run(&json!({"op":"clearRules","preprodTarget":"xy"}), None, &[])
            .unwrap();
        assert!(screen.preprod_target.is_empty());
    }

    #[test]
    fn un_fichier_refuse_se_dit_dans_sa_zone_et_garde_le_precedent() {
        let mut screen = State::default();
        let run = |s: &mut State, op: &str| s.run(&json!({"op":op}), None, &[]).unwrap();
        let html = |v: &Value| v["html"].as_str().unwrap().to_owned();
        assert_eq!(html(&run(&mut screen, "open")).matches("Aucun fichier lu dans cette session").count(), 2);
        assert!(html(&run(&mut screen, "loadMap")).contains("</time> · aucune erreur"));
        let kept = screen.imports.map.as_ref().unwrap().data.clone();
        choisir("illisible");
        let refused = run(&mut screen, "loadMap");
        assert!(html(&refused).contains("1 erreur · fichier refusé") && refused["verified"] == false);
        assert!(!crate::string(&refused["message"]).is_empty());
        assert_eq!(screen.imports.map.as_ref().unwrap().data, kept);
        assert!(!html(&run(&mut screen, "clearMap")).contains("1 erreur"));
    }

    #[test]
    fn le_code_du_siege_suit_l_ou_des_postes_charges() {
        let mut screen = State::default();
        for (kind, text) in [
            ("loadMap", "Site;Alias\nMarbre;Siège"),
            ("loadRules", r#"{"TAGS":[{"Site":"PREPROD","Tag":"ZX"}]}"#),
        ] {
            screen.imports = screen.imports.with_file(kind, text).unwrap();
        }
        let hosts = [json!({"businessSite":"KZ","ouSite":"KZ","siteLabelOU":"Marbre"})];
        for (hosts, code) in [(&hosts[..], "KZ"), (&[], "MA")] {
            let export = screen.imports.for_export("", hosts).unwrap().unwrap();
            assert_eq!(export["places"][0]["code"], code);
            assert_eq!(export["places"][0]["linkedCodes"], json!(["ZX"]));
            // L’aperçu affiche exactement ce qui sera exporté.
            let view = screen.render(None, "", hosts).unwrap();
            let html = view["html"].as_str().unwrap();
            assert!(html.contains(&format!("<td>{code}</td><td>ZX</td>")), "{code}");
        }
    }

    #[test]
    fn optional_preprod_target_is_explicit_and_saved_in_the_archive() {
        let sites = pilot_sites();
        let field = target_field(&sites, "", None, false).unwrap();
        assert!(field.contains("Rattacher la préproduction au site"));
        assert!(field.contains(r#"<option value="BC">Centre</option>"#));
        assert!(!field.contains(r#"<option value="AA">"#));
        let mut no_code = sites.clone();
        no_code["places"][0]["code"] = json!("");
        assert!(target_field(&no_code, "", None, false).unwrap().is_empty());
        assert!(sites_for_save(&empty(), &no_code, "BC").is_err());
        let linked = sites_for_save(&empty(), &sites, "BC").unwrap();
        assert_eq!(linked["places"][1]["linkedCodes"], json!(["AA"]));
        assert!(target_field(&linked, "", None, false).unwrap().is_empty());
        assert!(sites_for_save(&empty(), &linked, "XX").is_err());
        assert!(sites_for_save(&empty(), &sites, "AA").is_err());
        let mut screen = State::default();
        screen.imports.rules = Some(locations::project(&sites.to_string()).unwrap());
        let reply = screen
            .run(
                &json!({"op":"preview","sites":"1","preprodTarget":" xy "}),
                None,
                &[],
            )
            .unwrap();
        assert!(reply["html"].as_str().unwrap().contains("AA → XY"));
        let (parts, _, bundle, _) = screen.pending.as_ref().unwrap();
        let replay = screen.imports.for_export(&screen.preprod_target, &[]).unwrap();
        assert!(parts.collect(None, replay.as_ref()).unwrap() == *bundle);
        let mut zip = zip::ZipArchive::new(Cursor::new(bundle.zip().unwrap())).unwrap();
        let mut body = String::new();
        zip.by_name(FILE)
            .unwrap()
            .read_to_string(&mut body)
            .unwrap();
        let doc = master::checked(&body).unwrap();
        assert_eq!(doc["sites"]["places"][2]["code"], "XY");
        assert_eq!(doc["sites"]["places"][2]["linkedCodes"], json!(["AA"]));
        let back = screen.run(&json!({"op":"open"}), None, &[]).unwrap();
        assert!(back["html"].as_str().unwrap().contains(r#"value="XY""#));
        screen.run(&json!({"op":"clearRules"}), None, &[]).unwrap();
        assert!(screen.preprod_target.is_empty());
    }

    #[test]
    fn lecture_des_branches_a_la_selection_et_conservation_dans_les_copies() {
        let map = "Site;Alias\nAtelier;Agence\nLilas;Siège\nTilleul;Bois";
        let cfg = json!({"OUSite":[{"Nom":"Groupe","OU":"OU=Groupe,DC=example,DC=invalid"}],
        "CONF":[{"PreprodSite":"007"}],"TAGS":[{"Site":"PREPROD","Tag":"ZX"}],
        "NameCatalogue":[{"Site":"MN","Service":"032"}]});
        for source in [
            cfg.clone(),
            json!({"kind":"pesto.configuration","schema":1,"version":"test","configuration":cfg}),
        ] {
            let raw = source.to_string();
            let a = ("loadMap", map);
            let b = ("loadRules", raw.as_str());
            for [first, last] in [[a, b], [b, a]] {
                let mut imports = Imports::default().with_file(first.0, first.1).unwrap();
                imports.refresh(false, |_| panic!("Fichier isolé")).unwrap();
                imports = imports.with_file(last.0, last.1).unwrap();
                imports
                    .refresh(false, |catalog| {
                        catalog.discover("example.invalid", "", |_, _| {
                            Ok(vec![vec![
                                "AgenceMN".into(),
                                "Lilas-KZ".into(),
                                "Autre-GH".into(),
                            ]])
                        })
                    })
                    .unwrap();
                let export = imports.for_export("", &[]).unwrap().unwrap();
                assert_eq!(imports.prepared(&empty(), "", &[]).unwrap().unwrap(), export);
                assert_eq!(export["places"][0]["code"], "MN");
                assert_eq!(export["places"][0]["services"], json!(["032"]));
                assert_eq!(export["places"][1]["code"], "KZ");
                assert_eq!(export["places"][1]["linkedCodes"], json!(["ZX"]));
                assert!(export["places"][2].get("code").is_none());
                assert_eq!(
                    locations::project(&export.to_string()).unwrap().data,
                    export
                );
                let ui = State {
                    imports: imports.clone(),
                    ..State::default()
                };
                let html = ui.render(None, "", &[]).unwrap()["html"]
                    .as_str()
                    .unwrap()
                    .to_string();
                assert!(html.contains("Codes des lieux · 2 sur 3") && html.contains("3 OU lues"));
                for excluded in [
                    "OU=Groupe",
                    "AgenceMN",
                    "Autre-GH",
                    "Lilas-KZ",
                    "example.invalid",
                ] {
                    assert!(!export.to_string().contains(excluded) && !html.contains(excluded));
                }
                let mut next = imports.with_file("loadMap", map).unwrap();
                assert!(next.combined().unwrap().unwrap()["places"][0]
                    .get("code")
                    .is_none());
                next.refresh(false, |catalog| {
                    catalog.discover("example.invalid", "", |_, _| {
                        Ok(vec![vec!["AgenceJL".into()]])
                    })
                })
                .unwrap();
                assert_eq!(next.combined().unwrap().unwrap()["places"][0]["code"], "JL");
                next.refresh(true, |_| panic!("Mode hors ligne")).unwrap();
                assert!(next.combined().unwrap().unwrap()["places"][0]
                    .get("code")
                    .is_none());
            }
        }
    }

    #[test]
    fn fusion_du_site_declare_avec_le_lieu_reconnu_par_son_ou() {
        let map = "Site;Alias\nRivage;Nord";
        let cfg = json!({"OUSite":[{"Nom":"Groupe","OU":"OU=Groupe,DC=example,DC=invalid"}],
            "V2DirectorySites":[{"Name":"Agence","OU":"OU=Rivage-BB,OU=Groupe,DC=example,DC=invalid","Code":"XY"}]});
        let mut imports = Imports::default()
            .with_file("loadMap", map)
            .unwrap()
            .with_file("loadRules", &cfg.to_string())
            .unwrap();
        imports
            .refresh(false, |catalog| {
                catalog.discover("example.invalid", "", |_, _| {
                    Ok(vec![vec!["Rivage-BB".into()]])
                })
            })
            .unwrap();
        let data = imports.for_export("", &[]).unwrap().unwrap();
        assert_eq!(data["places"].as_array().unwrap().len(), 2);
        assert_eq!(data["places"][0]["label"], "Rivage");
        assert_eq!(data["places"][0]["code"], "XY");
    }

    #[test]
    fn deux_tags_sur_les_ou_priment_sur_un_motif_commun_aux_lieux() {
        let map = "Site;Alias\nRivage;Nord\nRivage Sud;Sud";
        let cfg = json!({
            "OUSite":[{"Nom":"Groupe","OU":"OU=Groupe,DC=example,DC=invalid"}],
            "TAGS":[{"Site":"Rivage*","Tag":"AA"},{"Site":"Rivage-BB","Tag":"XY"},
                    {"Site":"Rivage Sud-*","Tag":"CD"}]
        });
        let mut imports = Imports::default()
            .with_file("loadMap", map)
            .unwrap()
            .with_file("loadRules", &cfg.to_string())
            .unwrap();
        imports
            .refresh(false, |catalog| {
                catalog.discover("example.invalid", "", |_, _| {
                    Ok(vec![vec!["Rivage-BB".into(), "Rivage Sud-EF".into()]])
                })
            })
            .unwrap();
        let data = imports.for_export("", &[]).unwrap().unwrap();
        assert_eq!(data["places"][0]["code"], "XY");
        assert_eq!(data["places"][1]["code"], "CD");
        assert!(imports
            .refresh(true, |_| panic!("Mode hors ligne"))
            .is_err());
    }

    #[test]
    fn codes_des_lieux_depuis_les_tags_et_non_depuis_les_initiales() {
        let map = "Site;Alias\nJardin;École Sud\nMontagne;Prairie\nPort;Quai\nTilleul;Route";
        let cfg = json!({
            "OUSite":[{"Nom":"Organisme","OU":"OU=Groupe,DC=example"}],
            "TAGS":[{"Site":"Éc*","Tag":"RR"},{"Site":"école S?d","Tag":"KZ"},
                    {"Site":"Pra*","Tag":"TT"},{"Site":"Prairie","Tag":"JB"},
                    {"Site":"Quai","Tag":"BC"},{"Site":"P*","Tag":"YY"}],
            "NameCatalogue":[{"Site":"KZ","Service":"005"}],
            "ReferenceData":{"ServiceLabels":[{"Site":"JB","Service":"018","Name":"CHAMP_EXCLU"}]}
        });
        let wrapped =
            json!({"kind":"pesto.configuration","schema":1,"version":"test","configuration":cfg});
        let mut initial = None;
        for data in [cfg, wrapped] {
            let raw = data.to_string();
            let a = ("loadMap", map);
            let b = ("loadRules", raw.as_str());
            for [(k, first), (l, last)] in [[a, b], [b, a]] {
                let imports = Imports::default()
                    .with_file(k, first)
                    .unwrap()
                    .with_file(l, last)
                    .unwrap();
                let export = imports.for_export("", &[]).unwrap().unwrap();
                assert_eq!(imports.prepared(&empty(), "", &[]).unwrap().unwrap(), export);
                assert_eq!(export["places"][0]["code"], "KZ");
                assert_eq!(export["places"][0]["services"], json!(["005"]));
                assert_eq!(export["places"][1]["code"], "JB");
                assert_eq!(export["places"][1]["services"], json!(["018"]));
                assert_eq!(export["places"][2]["code"], "BC");
                assert_eq!(export["places"][3]["code"].as_str().unwrap_or_default(), "");
                assert_eq!(export["places"][4]["code"], "");
                assert_eq!(rows(&export, "places").len(), 5);
                let parts = Parts::parse(&json!({"sites":"1"}), false).unwrap();
                let pack = parts.collect(None, Some(&export)).unwrap();
                let file = String::from_utf8(pack.single().unwrap()).unwrap();
                assert_eq!(master::checked(&file).unwrap()["sites"], export);
                for k in ["CHAMP_EXCLU", "Éc*", "OU=", "DC=", "TAGS", "NameCatalogue"] {
                    assert!(!file.contains(k));
                }
                if let Some(ref previous) = initial {
                    assert_eq!(previous, &file);
                }
                initial = Some(file);
                let ui = State {
                    imports,
                    ..Default::default()
                };
                assert!(ui.render(None, "", &[]).unwrap()["html"]
                    .as_str()
                    .unwrap()
                    .contains("Codes des lieux · 3 sur 4"));
            }
        }
    }

    #[test]
    fn motifs_seuls_attendent_les_lieux_et_leur_remplacement_recalcule_les_codes() {
        let rules = json!({"TAGS":[{"Site":"Rivage *","Tag":"QZ"}],"NameCatalogue":[{"Site":"QZ","Service":"024"}]});
        let refs = json!({"kind":"pesto.references","schema":1,"version":"test","sites":[{"pattern":"Rivage *","code":"QZ"}],"services":[{"site":"QZ","code":"024","name":"EXCLU"}]});
        for doc in [rules, refs] {
            let first = Imports::default()
                .with_file("loadRules", &doc.to_string())
                .unwrap();
            assert!(first.waiting());
            assert!(first.for_export("", &[]).is_err());
            assert!(first.prepared(&empty(), "", &[]).is_err());
            let map = "Site;Alias\nAtelier Ouest;Rivage Bleu";
            let ready = first.with_file("loadMap", map).unwrap();
            let data = ready.for_export("", &[]).unwrap().unwrap();
            assert_eq!(data["places"][0]["code"], "QZ");
            assert_eq!(data["places"][0]["services"], json!(["024"]));
            let bad = format!("{map}\nPlage;Rivage Nord");
            assert!(ready.with_file("loadMap", &bad).is_err());
            assert_eq!(ready.for_export("", &[]).unwrap().unwrap(), data);
            let changed = ready
                .with_file("loadMap", "Site;Alias\nAtelier Ouest;Campagne")
                .unwrap();
            let data = changed.for_export("", &[]).unwrap().unwrap();
            assert!(data["places"][0]["code"]
                .as_str()
                .unwrap_or_default()
                .is_empty());
            assert!(data["places"][0].get("services").is_none());
        }
    }

    #[test]
    fn dossier_vierge_et_fichiers_historiques_sans_identifiants() {
        let csv = "Type;Id;VilleId;Nom;Alias;Latitude;Longitude\nVille;;;Mon bourg;;;\nSite;;Mon bourg;Lilas;Central|Siège;43.5;5.5";
        let cfg = json!({"OUBase":[{"Nom":"PREPROD","OU":"OU=Pilote,DC=example"}],"CONF":[{"PreprodSite":"008"}],"TAGS":[{"Site":"008_PROD_A_NOMMER","Tag":"ZX"}]});
        let wrapped =
            json!({"kind":"pesto.configuration","schema":1,"version":"test","configuration":cfg});
        for raw in [cfg, wrapped] {
            let rules = raw.to_string();
            let a = ("loadMap", csv);
            let b = ("loadRules", rules.as_str());
            for [(k, first), (l, last)] in [[a, b], [b, a]] {
                let imports = Imports::default()
                    .with_file(k, first)
                    .unwrap()
                    .with_file(l, last)
                    .unwrap();
                let direct = imports.prepared(&empty(), "", &[]).unwrap().unwrap();
                let copy = imports.for_export("", &[]).unwrap().unwrap();
                assert_eq!(direct, copy);
                assert_eq!(copy["places"][0]["linkedCodes"], json!(["ZX"]));
                assert_eq!(copy["places"][0]["code"], "LI");
                assert_eq!(copy["places"][0]["town"], "Mon bourg");
                assert_eq!(imports.prepared(&copy, "", &[]).unwrap().unwrap(), copy);
                let changed = imports.prepared(&copy, "XX", &[]).unwrap().unwrap();
                assert_eq!(locations::linked_codes(&changed).unwrap()["ZX"], "XX");
                assert_eq!(
                    locations::linked_codes(&imports.prepared(&changed, "", &[]).unwrap().unwrap())
                        .unwrap()["ZX"],
                    "XX"
                );
                let ui = State {
                    imports,
                    ..Default::default()
                };
                assert!(ui.render(None, "", &[]).unwrap()["html"]
                    .as_str()
                    .unwrap()
                    .contains("Rattachement ZX → LI au siège"));
            }
        }
    }

    #[test]
    fn direct_save_recovers_parent_details_but_exports_only_the_matching_link() {
        let mut sites = pilot_sites();
        let current = json!({"format":"WAPTEXT-Sites-1","places":[
            {"label":"Nord","town":"Ville","aliases":[],"code":"XY","lat":45.0,"lon":3.0,"linkedCodes":["AA","ZZ"]}
        ]});
        let direct = sites_for_save(&current, &sites, "").unwrap();
        assert_eq!(direct["places"][2], current["places"][0]);
        assert_eq!(sites_for_save(&empty(), &sites, "").unwrap(), sites);
        let export = sites_for_export(sites.clone(), Some(&current), "").unwrap();
        assert_eq!(export["places"][2]["code"], "XY");
        assert_eq!(export["places"][2]["linkedCodes"], json!(["AA"]));
        assert!(export["places"][2]["lat"].is_null());
        let hint = target_field(&sites, "", Some(&export), false).unwrap();
        assert!(hint.contains("AA → XY") && hint.contains("JSON et le ZIP"));
        sites["places"]
            .as_array_mut()
            .unwrap()
            .push(json!({"label":"Nord","town":"","aliases":[]}));
        let matched = sites_for_save(&current, &sites, "").unwrap();
        assert_eq!(rows(&matched, "places").len(), 3);
        assert_eq!(matched["places"][2]["code"], "XY");
        sites["places"][2]["code"] = json!("XY");
        let changed = sites_for_save(&current, &sites, "BC").unwrap();
        assert_eq!(changed["places"][1]["linkedCodes"], json!(["AA"]));
        assert_eq!(changed["places"][2]["linkedCodes"], json!(["ZZ"]));
    }

    #[test]
    fn reimport_du_csv_et_des_codes_restitue_le_lien_dans_les_deux_copies() {
        let old = json!({"format":"WAPTEXT-Sites-1","places":[
            {"label":"Site source","town":"Ancienne","aliases":["Bâtiment A"],"code":"XY","services":["999"],"linkedCodes":["BB","ZZ"]},
            {"label":"Autre","town":"","aliases":[],"code":"ZZ"}
        ]});
        let cfg = json!({"CONF":[{"PreprodSite":"008"}],"TAGS":[{"Site":"PREPROD","Tag":"BB"}]});
        let wrapped =
            json!({"kind":"pesto.configuration","schema":1,"version":"test","configuration":cfg});
        let mut reference = None;
        for data in [cfg, wrapped] {
            let rules = data.to_string();
            let a = ("loadMap", CSV);
            let b = ("loadRules", rules.as_str());
            for [(k, first), (l, last)] in [[a, b], [b, a]] {
                let imports = Imports::default()
                    .with_file(k, first)
                    .unwrap()
                    .with_file(l, last)
                    .unwrap();
                let raw = imports.combined().unwrap().unwrap();
                let result = sites_for_export(raw.clone(), Some(&old), "").unwrap();
                assert_eq!(rows(&result, "places").len(), 2);
                let parent = &result["places"][0];
                assert_eq!(parent["label"], "Atelier");
                assert_eq!(parent["code"], "XY");
                assert_eq!(parent["lat"], 43.5);
                assert_eq!(parent["linkedCodes"], json!(["BB"]));
                assert_eq!(result["places"][1]["preprodService"], "008");
                assert_eq!(imports.combined().unwrap().unwrap(), raw);
                assert_eq!(sites_for_export(raw.clone(), None, "").unwrap(), raw);
                let bundle = Parts::parse(&json!({"sites":"1"}), false)
                    .unwrap()
                    .collect(None, Some(&result))
                    .unwrap();
                let single = bundle.single().unwrap();
                let body = std::str::from_utf8(&single).unwrap();
                for forbidden in ["Ancienne", "999", "ZZ", "Site source", "Autre"] {
                    assert!(!body.contains(forbidden));
                }
                assert_eq!(master::checked(body).unwrap()["sites"], result);
                let mut zip = zip::ZipArchive::new(Cursor::new(bundle.zip().unwrap())).unwrap();
                let mut entry = Vec::new();
                zip.by_name(FILE).unwrap().read_to_end(&mut entry).unwrap();
                assert_eq!(entry, single);
                let section: Value =
                    serde_json::from_reader(zip.by_name("WAPTEXT-Sites.json").unwrap()).unwrap();
                assert_eq!(section, result);
                if let Some(expected) = reference.as_ref() {
                    assert_eq!(expected, &single);
                }
                reference = Some(single);
            }
        }
    }

    #[test]
    fn la_destination_explicite_et_la_suppression_priment_sur_le_lien_portable() {
        let old = json!({"format":"WAPTEXT-Sites-1","places":[
            {"label":"Centre","town":"","aliases":[],"code":"BC","linkedCodes":["AA","ZZ"]}
        ]});
        let mut data = pilot_sites();
        let exported = sites_for_export(data.clone(), Some(&old), "").unwrap();
        assert_eq!(exported["places"][1]["linkedCodes"], json!(["AA"]));
        let other = sites_for_export(data.clone(), Some(&old), "DE").unwrap();
        assert_eq!(locations::linked_codes(&other).unwrap()["AA"], "DE");
        assert_eq!(
            sites_for_export(other.clone(), Some(&old), "").unwrap(),
            other
        );
        data["places"][1]["linkedCodes"] = json!([]);
        assert_eq!(
            sites_for_export(data.clone(), Some(&old), "").unwrap(),
            data
        );
        data["places"][1]["linkedCodes"] = json!(["GH"]);
        assert_eq!(
            sites_for_export(data.clone(), Some(&old), "").unwrap(),
            data
        );
        let mut different = pilot_sites();
        different["places"][0]["code"] = json!("DD");
        assert_eq!(
            sites_for_export(different.clone(), Some(&old), "").unwrap(),
            different
        );
    }

    #[test]
    fn le_lien_recupere_ne_cree_pas_de_chaine_ni_de_doublon() {
        let old = json!({"format":"WAPTEXT-Sites-1","places":[
            {"label":"Centre","town":"","aliases":["Ouest"],"code":"XY","linkedCodes":["AA"]}
        ]});
        let mut data = pilot_sites();
        data["places"][1]["linkedCodes"] = json!(["XY"]);
        assert!(sites_for_export(data.clone(), Some(&old), "").is_err());
        data["places"][1] = json!({"label":"Centre","town":"","aliases":[]});
        data["places"]
            .as_array_mut()
            .unwrap()
            .push(json!({"label":"Ouest","town":"","aliases":[]}));
        assert!(sites_for_export(data.clone(), Some(&old), "").is_err());
        assert_eq!(sites_for_export(data.clone(), None, "").unwrap(), data);
    }

    #[test]
    fn csv_and_normalized_site_links_survive_both_orders_and_the_master() {
        let source = json!({"format":"WAPTEXT-Sites-1","places":[
            {"label":"Antenne","town":"","aliases":["Bâtiment A"],"code":"AB",
             "linkedCodes":["CD","EF"],"services":["007"]}
        ]})
        .to_string();
        let map = ("loadMap", CSV);
        let rules = ("loadRules", source.as_str());
        let mut previous = None;
        for [(first, a), (second, b)] in [[map, rules], [rules, map]] {
            let imports = Imports::default()
                .with_file(first, a)
                .unwrap()
                .with_file(second, b)
                .unwrap();
            let combined = imports.combined().unwrap().unwrap();
            assert_eq!(rows(&combined, "places").len(), 1);
            let site = &combined["places"][0];
            assert_eq!(site["label"], "Atelier");
            assert_eq!(site["lat"], 43.5);
            assert_eq!(site["code"], "AB");
            assert_eq!(site["linkedCodes"], json!(["CD", "EF"]));
            let direct = sites_for_save(&empty(), &combined, "").unwrap();
            assert_eq!(
                direct_changes(Some(&direct), None).unwrap(),
                vec![("sites", &combined)]
            );
            let file = Parts::parse(&json!({"sites":"1"}), false)
                .unwrap()
                .collect(None, Some(&combined))
                .unwrap()
                .single()
                .unwrap();
            assert_eq!(
                master::checked(std::str::from_utf8(&file).unwrap()).unwrap()["sites"],
                direct
            );
            if let Some(old) = previous {
                assert_eq!(file, old);
            }
            previous = Some(file);
            let screen = State {
                imports,
                ..Default::default()
            };
            let result = screen.render(None, "", &[]).unwrap();
            let html = result["html"].as_str().unwrap();
            assert!(html.contains("Codes rattachés") && html.contains("Rattachements (2)"));
            assert!(html.contains("<td>AB</td><td>CD, EF</td>") && html.contains("<td>007</td>"));
        }
    }

    #[test]
    fn direct_save_retains_missing_links_for_the_same_code_only() {
        let current = json!({"format":"WAPTEXT-Sites-1","places":[
            {"label":"Alpha","town":"","aliases":[],"code":"AA","linkedCodes":["BB"]},
            {"label":"Gamma","town":"","aliases":[],"code":"CC","linkedCodes":["DD"]}
        ]});
        let mut incoming = json!({"format":"WAPTEXT-Sites-1","places":[
            {"label":"Autre","town":"","aliases":[],"code":"AA"},
            {"label":"Gamma","town":"","aliases":[],"code":"EE"}
        ]});
        let merged = sites_for_save(&current, &incoming, "").unwrap();
        assert_eq!(merged["places"][0]["linkedCodes"], json!(["BB"]));
        assert!(merged["places"][1].get("linkedCodes").is_none());
        assert!(incoming["places"][0].get("linkedCodes").is_none());
        incoming["places"][1]["linkedCodes"] = json!(["BB"]);
        assert!(sites_for_save(&current, &incoming, "").is_err());
        incoming["places"][1]["linkedCodes"] = json!(["AA"]);
        assert!(sites_for_save(&current, &incoming, "").is_err());
        incoming["places"][0]["linkedCodes"] = json!([]);
        assert_eq!(sites_for_save(&current, &incoming, "").unwrap(), incoming);
    }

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
        let html = screen.render(None, "", &[]).unwrap()["html"]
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
    fn supervision_dans_le_maitre_uniquement() {
        let parts = Parts::parse(&json!({"supervision":"1"}), true).unwrap();
        assert!(parts.supervision);
        assert!(parts.collect(None, None).is_err());
        let doc = json!({"active":"b1","boards":[{"id":"b1","title":"Synthèse","widgets":[],"slides":[{"title":"Bilan","items":[]}]}]});
        let data = Bundle {
            master: json!({"format":"WAPTEXT-Master-3","supervision":doc}),
            exported: None,
        };
        let single = data.single().unwrap();
        let saved = master::checked(std::str::from_utf8(&single).unwrap()).unwrap();
        assert_eq!(saved["supervision"], doc);
        let mut zip = zip::ZipArchive::new(Cursor::new(data.zip().unwrap())).unwrap();
        let mut zipped = Vec::new();
        zip.by_name(FILE).unwrap().read_to_end(&mut zipped).unwrap();
        assert_eq!(zipped, single);
        assert_eq!(zip.len(), 3);
    }
    #[test]
    fn feature_switches_roundtrip_through_both_zip_entries_and_master_versions() {
        let style = json!({"theme":"light","pane":"none","disabled":["module.a","tool-B_1"]});
        let appearance = super::super::transfer(&json!({"style":style}), None, true, false, false);
        for version in [2, 3] {
            let bundle = Bundle {
                master: json!({"format":format!("WAPTEXT-Master-{version}"),"appearance":appearance}),
                exported: Some(appearance.clone()),
            };
            let single = bundle.single().unwrap();
            let mut archive = zip::ZipArchive::new(Cursor::new(bundle.zip().unwrap())).unwrap();
            let mut master_text = String::new();
            archive
                .by_name(FILE)
                .unwrap()
                .read_to_string(&mut master_text)
                .unwrap();
            assert_eq!(master_text.as_bytes(), single.as_slice());
            let mut doc = master::checked(&master_text).unwrap();
            assert_eq!(doc["appearance"]["display"], style);
            let mut display_text = String::new();
            archive
                .by_name("WAPTEXT-Affichage.json")
                .unwrap()
                .read_to_string(&mut display_text)
                .unwrap();
            assert_eq!(decode(&display_text, None).unwrap()["style"], style);
            doc["appearance"]["display"]["disabled"] = json!(["duplicate", "duplicate"]);
            assert!(master::checked(&doc.to_string()).is_none());
        }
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
            assert!(state.run(&v, None, &[]).is_err())
        }
        state
            .run(&json!({"op":"preview","display":"1"}), None, &[])
            .unwrap();
        assert_eq!(
            state
                .run(&json!({"op":"save","key":"0"}), None, &[])
                .unwrap_err(),
            STALE
        );
        state.run(&json!({"op":"open"}), None, &[]).unwrap();
        assert_eq!(
            state
                .run(&json!({"op":"save","key":"1"}), None, &[])
                .unwrap_err(),
            STALE
        )
    }

    #[test]
    fn un_fichier_maitre_choisi_a_l_import_est_reconnu() {
        let sites = r#""sites":{"format":"WAPTEXT-Sites-1","places":[{"label":"Atelier","town":"","aliases":[],"code":"AB"}]}"#;
        for maitre in [
            format!(r#"{{"format":"WAPTEXT-Master-1","theme":null,{sites}}}"#),
            format!(r#"{{"format":"WAPTEXT-Master-2",{sites}}}"#),
        ] {
            assert!(master::checked(&maitre).is_some());
            let lu = Imports::default().with_file("loadMap", &maitre);
            assert!(lu.is_ok(), "{:?} · {maitre}", lu.err());
        }
    }

    // Exemple de docs/CONFIGURATION.md, « Rattacher la préproduction au siège ».
    const PLACES: &str = "Type;Id;VilleId;Nom;Alias;Latitude;Longitude\nVille;;;Village;;;\nSite;;Village;Lilas;Campus|Siège;46.5;2.5\nSite;;Village;Atelier Ouest;Rivage Bleu;46.7;2.1\nSite;;Village;Montagne;Alpage;46.8;2.2";
    const CODES: &str = r#"{"CONF":[{"PreprodSite":"004"}],
        "TAGS":[{"Site":"004_PREPROD","Tag":"ZX"},{"Site":"Rivage *","Tag":"QZ"}],
        "NameCatalogue":[{"Site":"QZ","Service":"024"}]}"#;

    fn staged(files: &[(&str, &str)]) -> Result<State, String> {
        let mut screen = State::default();
        for (kind, text) in files {
            screen.imports = screen.imports.with_file(kind, text)?;
        }
        screen.imports.refresh(false, |catalog| {
            catalog.discover("example.invalid", "", |_, _| {
                Ok(vec![vec!["Atelier OuestMN".into(), "Lilas-KZ".into()]])
            })
        })?;
        Ok(screen)
    }

    #[test]
    fn les_lieux_d_un_maitre_ou_d_un_export_recoivent_les_codes_comme_un_csv() {
        let rules = r#"{"TAGS":[{"Site":"Rivage *","Tag":"QZ"}]}"#;
        let units = r#"{"OUSite":[{"Nom":"Groupe","OU":"OU=Groupe,DC=example,DC=invalid"}],
            "TAGS":[{"Site":"PREPROD","Tag":"ZX"}]}"#;
        let sites = locations::prepare_import(&empty(), &[PLACES], "complete").unwrap();
        // Des lieux sans commune ni coordonnées restent des lieux.
        let mut bare = sites.clone();
        for place in bare["places"].as_array_mut().unwrap() {
            place["town"] = json!("");
            place["lat"] = Value::Null;
            place["lon"] = Value::Null;
        }
        for codes in [CODES, rules, units] {
            let csv = staged(&[("loadMap", PLACES), ("loadRules", codes)]).unwrap();
            let summary = |screen: &State| {
                let view = screen.render(None, "", &[]).unwrap();
                let html = view["html"].as_str().unwrap().to_owned();
                let count = html.matches("Codes des lieux").count();
                let text = html.split("Codes des lieux").nth(1).unwrap_or_default();
                (count, text.split("</p>").next().unwrap().to_owned())
            };
            let read = |screen: &State| {
                let data = screen.imports.prepared(&empty(), "", &[]).unwrap().unwrap();
                rows(&data, "places")
                    .iter()
                    .map(|p| json!([p["label"], p["code"], p["services"], p["linkedCodes"]]))
                    .collect::<Vec<_>>()
            };
            for data in [&sites, &bare] {
                for text in [
                    data.to_string(),
                    json!({"format":"WAPTEXT-Master-2","sites":data}).to_string(),
                ] {
                    let (places, codes) = (("loadMap", text.as_str()), ("loadRules", codes));
                    for files in [[places, codes], [codes, places]] {
                        let screen = staged(&files).unwrap();
                        assert_eq!(read(&screen), read(&csv));
                        assert_eq!(summary(&screen), summary(&csv));
                    }
                    // Les deux emplacements inversés donnent aussi les mêmes codes.
                    let swapped =
                        staged(&[("loadMap", codes.1), ("loadRules", places.1)]).unwrap();
                    assert_eq!(read(&swapped), read(&csv));
                }
            }
        }
    }

    #[test]
    fn un_rattachement_retire_ne_revient_pas_au_reimport_portable() {
        let Some(folder) = master::dossier_portable(
            "settings::pack::tests::un_rattachement_retire_ne_revient_pas_au_reimport_portable",
            r#"{"format":"WAPTEXT-Master-2","server":"https://demo.invalid"}"#,
        ) else {
            return;
        };
        let links = || {
            let text = std::fs::read_to_string(folder.join(FILE)).unwrap();
            let sites = master::checked(&text).unwrap()["sites"].clone();
            let place = rows(&sites, "places").iter().find(|p| p["label"] == "Lilas");
            let place = place.unwrap();
            assert_eq!(place["code"], "LI");
            place.get("linkedCodes").cloned()
        };
        let import = |target: &str| {
            let mut screen = staged(&[("loadMap", PLACES), ("loadRules", CODES)]).unwrap();
            let view = screen.run(&json!({"op":"open"}), None, &[]).unwrap();
            let copy = screen.imports.for_export(target, &[]).unwrap().unwrap();
            let save = json!({"op":"applyPortable","preprodTarget":target});
            screen.run(&save, None, &[]).unwrap();
            // La copie exportée et le dossier suivent la même règle.
            let joined = locations::linked_codes(&copy).unwrap().contains_key("ZX");
            let html = view["html"].as_str().unwrap().to_owned();
            (html.contains("Rattachements modifiés"), joined)
        };
        // Même parcours que la fiche du lieu dans Sites et lieux.
        let edit = |codes: &str| {
            let mut places = locations::State::default();
            for form in [
                json!({"op":"open"}),
                json!({"op":"editPlace","key":"0","label":"Lilas","town":"Village","code":"LI",
                    "aliases":"Campus | Siège","lat":"46.5","lon":"2.5","siteType":"","linkedCodes":codes}),
                json!({"op":"applyPlaces"}),
            ] {
                places.run(&form, &[]).unwrap();
            }
        };
        // Premier import : le siège reçoit la préproduction.
        assert!(import("").1);
        assert_eq!(links(), Some(json!(["ZX"])));
        // Retrait total, puis partiel. La trace survit à plusieurs imports.
        for (before, after, kept) in [("ZX", "", json!([])), ("JK | ZX", "JK", json!(["JK"]))] {
            edit(before);
            edit(after);
            for _ in 0..2 {
                assert_eq!(import(""), (false, false));
                assert_eq!(links(), Some(kept.clone()));
            }
        }
        // Le choix explicite rétablit le lien et garde les autres codes.
        import("LI");
        assert_eq!(links(), Some(json!(["JK", "ZX"])));
    }
}
