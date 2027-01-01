//! Réglages d’affichage transférables. Le navigateur ne fournit ni chemin
//! ni contenu de fichier. Le modèle proposé reste en mémoire jusqu’au choix
//! explicite de l’opérateur, puis le registre est relu sous verrou.
mod compare;
pub(crate) mod pack;
use crate::{prefs, studio::escape as e};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

const FORMAT: &str = "WAPTEXT-affichage";
const DOMENIA: &str = "domenia.preferencesExport";
const BAD:&str="Profil d’affichage invalide ou version non prise en charge. Utilisez un export WAPTEXT ou un fichier de préférences v1 avec thème.";
const STALE: &str = "Aperçu expiré. Vérifiez le compte actif puis recommencez.";
const REOPEN:&str="Fermez puis rouvrez toutes les fenêtres WAPTEXT pour charger les nouveaux réglages. Évitez de modifier l’affichage avant la réouverture.";
const MAX_FILE: usize = 512 * 1024;
type Data = Result<Value, String>;

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn rows<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v[k].as_array().map(Vec::as_slice).unwrap_or_default()
}
fn allowed(v: &Value, keys: &[&str]) -> bool {
    v.as_object()
        .is_some_and(|obj| obj.keys().all(|k| keys.contains(&k.as_str())))
}
fn identity(owner: Option<&Value>) -> Option<Value> {
    owner.map(|o| json!({"server":o["server"],"user":o["user"]}))
}
fn view_title(v: &Value) -> String {
    let scope = match text(v, "scope") {
        "online" => "Joignables",
        "offline" => "Hors ligne",
        "error" => "En erreur",
        "upgrade" => "À mettre à jour",
        "stale" => "Contact ancien",
        "undated" => "Sans date",
        "anomaly" => "Anomalies",
        _ => "Tous",
    };
    let mut name = scope.to_owned();
    if text(v, "scope") == "stale" {
        let _ = write!(name, " · {} jours", v["days"]);
    }
    for k in ["status", "version"] {
        if !text(v, k).is_empty() {
            let _ = write!(name, " · {}", text(v, k));
        }
    }
    name
}
fn view_portable(v: &Value) -> bool {
    let version = text(v, "version");
    text(v, "site").is_empty()
        && text(v, "query").is_empty()
        && matches!(
            text(v, "scope"),
            "online" | "offline" | "error" | "upgrade" | "stale" | "undated" | "anomaly" | "all"
        )
        && matches!(
            text(v, "status"),
            "" | "OK"
                | "ERROR"
                | "WARNING"
                | "TO-UPGRADE"
                | "UPGRADE"
                | "UNKNOWN"
                | "RUNNING"
                | "UP-TO-DATE"
        )
        && (version.is_empty()
            || (version.len() <= 24
                && version.split('.').all(|s| {
                    !s.is_empty() && s.len() <= 6 && s.bytes().all(|b| b.is_ascii_digit())
                })))
}

// La liste est fermée. Les titres, sections libres, noms de postes et
// colonnes personnalisées d’un rapport ne font pas partie du format.
fn known_column(name: &str) -> bool {
    matches!(
        name.to_lowercase().as_str(),
        "" | "lignes"
            | "poste"
            | "dernier contact"
            | "état"
            | "agent"
            | "système"
            | "ip"
            | "inventaire"
            | "domaine complet"
            | "uuid"
            | "site ad"
            | "unité d’organisation"
            | "modèle"
            | "audit"
            | "connexion"
            | "paquet"
            | "version"
            | "uuid du poste"
            | "host_id"
            | "computer_name"
            | "computer_fqdn"
            | "host_status"
            | "install_date"
            | "last_seen_on"
            | "last_update_status"
            | "name"
            | "computer_ad_site"
            | "computer_ad_ou"
            | "audit_status"
            | "connected_ips"
            | "connected_users"
            | "os_name"
            | "os_version"
            | "productname"
            | "wapt_version"
            | "agent_version"
            | "reachable"
            | "package"
            | "package_name"
            | "package_version"
            | "status"
            | "site"
            | "ou"
            | "model"
            | "date"
            | "year"
            | "month"
            | "count"
            | "total"
            | "nombre"
            | "jour"
            | "mois"
            | "année"
            | "agence"
            | "âge"
            | "statut"
            | "service"
            | "éditeur"
            | "logiciel"
    )
}
fn package_name(name: &str, owner: Option<&Value>) -> bool {
    let name = name.to_ascii_lowercase();
    let no_identity = owner.is_none_or(|o| {
        let user = text(o, "user")
            .rsplit('\\')
            .next()
            .unwrap_or_default()
            .split('@')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let server = text(o, "server")
            .split("://")
            .nth(1)
            .unwrap_or_default()
            .split(['.', ':', '/'])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        name != user
            && name != server
            && (user.len() < 4 || !name.contains(&user))
            && (server.len() < 4 || server == "wapt" || !name.contains(&server))
    });
    no_identity
        && name.len() <= 192
        && name.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_+-.".contains(&b))
        && name
            .split('.')
            .skip(1)
            .all(|s| s.as_bytes().first().is_some_and(u8::is_ascii_digit))
}
fn portable_pin(p: &Value, owner: Option<&Value>) -> bool {
    let id = text(p, "id");
    !id.starts_with("host-")
        && (!id.starts_with("package-") || package_name(text(p, "param"), owner))
        && known_column(text(&p["config"], "group"))
        && known_column(text(&p["config"], "value"))
}
fn pin_title(p: &Value) -> String {
    let id = text(p, "id");
    let source = if id.starts_with("hosts-") {
        "Inventaire".into()
    } else if id.starts_with("catalog-") {
        "Catalogue".into()
    } else if id.starts_with("package-") {
        format!("Paquet {}", text(p, "param"))
    } else {
        format!("Rapport {id}")
    };
    if p["summary"] == true {
        source
    } else {
        format!("{source} · {}", text(&p["config"], "group"))
    }
}
fn pin_label(p: &Value) -> String {
    let style = if p["summary"] == true {
        "Compteur"
    } else {
        match text(&p["config"], "type") {
            "bar" => "Histogramme",
            "line" => "Courbe",
            _ => "Camembert",
        }
    };
    let size = match text(p, "size") {
        "compact" => "compact",
        "wide" => "large",
        _ => "normal",
    };
    format!("{} · {style} · {size}", pin_title(p))
}

fn chart_label(v: &Value) -> String {
    let title = match text(v, "id") {
        "status" => "État WAPT",
        "reach" => "Connexion",
        "agent" => "Versions WAPT",
        "os" => "Systèmes",
        "site" => "Sites",
        "age" => "Ancienneté du contact",
        "audit" => "Audits",
        "history" => "Évolution",
        "rawSite" => "Site déclaré",
        "serviceCode" => "Code service",
        "siteOrigin" => "Origine du site",
        "siteIssue" => "Écarts de site",
        "model" => "Modèles",
        "ou" => "Unités",
        _ => "Indicateur",
    };
    let format = match text(v, "type") {
        "ring" => "anneau",
        "column" => "colonnes",
        "bar" => "barres",
        _ => "courbe",
    };
    format!("{title} ({format})")
}

#[derive(Clone, Copy, Default)]
struct Choices {
    display: bool,
    filters: bool,
    widgets: bool,
}
impl Choices {
    fn parse(input: &Value, online: bool) -> Result<Self, String> {
        let value = Self {
            display: input["display"] == "1",
            filters: input["filters"] == "1",
            widgets: input["widgets"] == "1",
        };
        if !value.display && !value.filters && !value.widgets {
            return Err("Choisissez au moins une rubrique.".into());
        }
        if value.widgets && !online {
            return Err("Connectez-vous à WAPT pour traiter les widgets.".into());
        }
        Ok(value)
    }
}
pub(crate) fn transfer(
    profile: &Value,
    owner: Option<&Value>,
    display: bool,
    filters: bool,
    widgets: bool,
) -> Value {
    portable(
        profile,
        owner,
        Choices {
            display,
            filters,
            widgets,
        },
    )
}
pub(crate) fn is_portable_view(v: &Value) -> bool {
    view_portable(v)
}
pub(crate) fn is_portable_pin(p: &Value, owner: Option<&Value>) -> bool {
    portable_pin(p, owner)
}
fn portable(profile: &Value, owner: Option<&Value>, parts: Choices) -> Value {
    let mut out = json!({"format":FORMAT,"version":1});
    if parts.display {
        out["display"] = without_read_only(profile["style"].clone())
    }
    if parts.filters {
        out["filters"]=Value::Array(rows(profile,"views").iter().filter(|v|view_portable(v)).map(|v|{
            json!({"scope":v["scope"],"version":v["version"],"status":v["status"],"days":v["days"]})
        }).collect())
    }
    if parts.widgets {
        let mut sections = BTreeMap::<&str, usize>::new();
        let mut widgets = vec![];
        for p in rows(profile, "pins")
            .iter()
            .filter(|p| portable_pin(p, owner))
        {
            let mut item = json!({"id":p["id"],"config":p["config"]});
            for k in ["summary", "size", "param"] {
                if let Some(value) = p.get(k) {
                    item[k] = value.clone()
                }
            }
            let section = text(p, "section");
            if !section.is_empty() {
                let next = sections.len() + 1;
                item["section"] = json!(*sections.entry(section).or_insert(next))
            }
            widgets.push(item)
        }
        out["widgets"] = Value::Array(widgets)
    }
    out
}

// Ne pas laisser un deuxième champ « format », « interface » ou « theme »
// masquer le premier. Les valeurs métier restent opaques.
fn distinct(source: &str) -> Result<BTreeMap<String, &serde_json::value::RawValue>, String> {
    use serde::de::{Deserializer, MapAccess, Visitor};
    use serde_json::value::RawValue;
    struct Object;
    impl<'de> Visitor<'de> for Object {
        type Value = BTreeMap<String, &'de RawValue>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("un objet à clés distinctes")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut fields = BTreeMap::new();
            while let Some((key, raw)) = map.next_entry::<String, &'de RawValue>()? {
                if fields.insert(key, raw).is_some() {
                    return Err(serde::de::Error::custom("clé répétée"));
                }
            }
            Ok(fields)
        }
    }
    let mut de = serde_json::Deserializer::from_str(source);
    let fields = (&mut de).deserialize_map(Object).map_err(|_| BAD)?;
    de.end().map_err(|_| BAD)?;
    Ok(fields)
}

fn decode(source: &str, owner: Option<&Value>) -> Data {
    if source.len() > 1024 * 1024 {
        return Err(BAD.into());
    }
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let file: Value = serde_json::from_str(source).map_err(|_| BAD)?;
    let fields = distinct(source)?;
    if file["format"] == DOMENIA {
        if !allowed(
            &file,
            &[
                "format",
                "version",
                "exportedAt",
                "mode",
                "values",
                "interface",
            ],
        ) || file["version"] != 1
            || text(&file, "mode").is_empty()
            || text(&file, "exportedAt").is_empty()
            || !allowed(
                &file["interface"],
                &[
                    "theme",
                    "motion",
                    "navCollapsed",
                    "profile",
                    "density",
                    "helpTips",
                    "logWrap",
                    "logSize",
                ],
            )
        {
            return Err(BAD.into());
        }
        distinct(fields.get("interface").ok_or(BAD)?.get())?;
        let values = distinct(fields.get("values").ok_or(BAD)?.get())?;
        if values.len() > 512 || values.values().any(|v| v.get().len() > 64 * 1024) {
            return Err(BAD.into());
        }
        return match text(&file["interface"], "theme") {
            theme @ ("light" | "dark" | "system") => Ok(json!({"themeOnly":theme})),
            "contrast" => {
                Err("Le thème à contraste élevé n’est pas pris en charge. Aucun changement.".into())
            }
            _ => Err(BAD.into()),
        };
    }
    if source.len() > MAX_FILE
        || !allowed(
            &file,
            &["format", "version", "display", "filters", "widgets"],
        )
        || file["version"] != 1
        || file["format"] != FORMAT
        || !["display", "filters", "widgets"]
            .iter()
            .any(|k| file.get(k).is_some())
    {
        return Err(BAD.into());
    }
    let mut next = json!({"style":{},"views":[],"pins":[]});
    if let Some(style) = file.get("display") {
        distinct(fields.get("display").ok_or(BAD)?.get())?;
        if !style["theme"].is_string() || !style["pane"].is_string() {
            return Err(BAD.into());
        }
        next["style"] = style.clone()
    }
    if let Some(filters) = file.get("filters") {
        let mut views = vec![];
        for v in filters.as_array().filter(|a| a.len() <= 20).ok_or(BAD)? {
            if !allowed(v, &["scope", "days", "status", "version"])
                || !v["version"].is_string()
                || !v["status"].is_string()
                || !v["days"].is_u64()
                || !view_portable(v)
            {
                return Err(BAD.into());
            }
            let mut item = v.clone();
            item["title"] = json!(view_title(v));
            views.push(item)
        }
        next["views"] = Value::Array(views)
    }
    if let Some(widgets) = file.get("widgets") {
        let mut pins = vec![];
        let mut ids = BTreeSet::new();
        for p in widgets.as_array().filter(|a| a.len() <= 40).ok_or(BAD)? {
            if !allowed(p, &["id", "config", "summary", "size", "param", "section"])
                || !portable_pin(p, owner)
                || !ids.insert(text(p, "id"))
            {
                return Err(BAD.into());
            }
            let mut item = p.clone();
            if let Some(n) = p.get("section") {
                let code = n.as_u64().filter(|i| (1..=40).contains(i)).ok_or(BAD)?;
                item["section"] = json!(format!("Groupe {code}"))
            }
            item["title"] = json!(pin_title(p));
            pins.push(item)
        }
        if owner.is_none() && !pins.is_empty() {
            return Err("Ce fichier contient des widgets. Connectez-vous d’abord à WAPT.".into());
        }
        next["pins"] = Value::Array(pins)
    }
    let mut checked = prefs::check_display(owner, &next)?;
    for (src, key) in [
        ("display", "style"),
        ("filters", "views"),
        ("widgets", "pins"),
    ] {
        if file.get(src).is_none() {
            checked[key] = Value::Null
        }
    }
    Ok(checked)
}

// Un profil antérieur aux interrupteurs ne se prononce pas sur leur état.
// Une liste vide explicite, en revanche, réactive toutes les fonctions.
// Un modèle ou un fichier ancien ne parle ni des interrupteurs, ni des colonnes, ni du confort de lecture :
// ce qu’il ne cite pas reste en place.
pub(crate) fn preserve_switches(current: &Value, next: &mut Value) {
    if !next.is_object() {
        return;
    }
    for key in [
        "disabled", "enabled", "readOnly", "mask", "tables", "density", "text", "contrast",
        "palette", "cacheLimit", "software", "thresholds",
    ] {
        if next.get(key).is_none() {
            if let Some(value) = current.get(key) {
                next[key] = value.clone();
            }
        }
    }
}
// La lecture seule est un état de ce poste. Un fichier ne la pose ni ne la lève.
fn without_read_only(mut style: Value) -> Value {
    if let Some(map) = style.as_object_mut() {
        map.remove("readOnly");
    }
    style
}

fn combine(current: &Value, imported: &Value, owner: Option<&Value>, choices: Choices) -> Data {
    let mut next = current.clone();
    if let Some(theme) = imported.get("themeOnly") {
        if !choices.display {
            return Err(
                "Cochez Affichage pour reprendre le thème du fichier de préférences.".into(),
            );
        }
        next["style"]["theme"] = theme.clone();
        return prefs::check_display(owner, &next);
    }
    let mut used = false;
    if choices.display && !imported["style"].is_null() {
        next["style"] = without_read_only(imported["style"].clone());
        preserve_switches(&current["style"], &mut next["style"]);
        used = true
    }
    if choices.filters && !imported["views"].is_null() {
        let mut views = rows(current, "views")
            .iter()
            .filter(|v| !view_portable(v))
            .cloned()
            .collect::<Vec<_>>();
        views.extend_from_slice(rows(imported, "views"));
        next["views"] = Value::Array(views);
        used = true
    }
    if choices.widgets && !imported["pins"].is_null() {
        let mut pins = rows(current, "pins")
            .iter()
            .filter(|p| !portable_pin(p, owner))
            .cloned()
            .collect::<Vec<_>>();
        pins.extend_from_slice(rows(imported, "pins"));
        let mut ids = BTreeSet::new();
        if pins.iter().any(|p| !ids.insert(text(p, "id"))) {
            return Err("Un widget à conserver utilise déjà ce numéro. Importez les autres rubriques sans les widgets.".into());
        }
        next["pins"] = Value::Array(pins);
        used = true
    }
    if !used {
        return Err("Le fichier ne contient aucune rubrique sélectionnée.".into());
    }
    prefs::check_display(owner, &next)
}

fn preset(input: &Value, current: &Value, owner: Option<&Value>) -> Data {
    let mut next = current.clone();
    let theme = text(input, "theme");
    let pane = text(input, "pane");
    let mut display = json!({"theme":theme,"pane":pane});
    match text(input, "preset") {
        "current" => {
            if let Some(charts) = current["style"].get("charts") {
                display["charts"] = charts.clone()
            }
        }
        "system" => (),
        "fleet" => {
            display["charts"] = json!([{"id":"status","type":"ring"},{"id":"reach","type":"bar"},{"id":"agent","type":"column"},{"id":"audit","type":"ring"},{"id":"history","type":"line"}])
        }
        "sites" => {
            display["charts"] = json!([{"id":"site","type":"bar"},{"id":"model","type":"column"},{"id":"os","type":"ring"},{"id":"age","type":"bar"},{"id":"ou","type":"bar"}])
        }
        _ => return Err(BAD.into()),
    }
    preserve_switches(&current["style"], &mut display);
    next["style"] = display;
    prefs::check_display(owner, &next)
}
fn defaults(current: &Value, owner: Option<&Value>, choices: Choices) -> Data {
    let mut next = current.clone();
    if choices.display {
        let mut style = json!({"theme":"system","pane":"none","disabled":[]});
        if current["style"]["readOnly"] == true {
            style["readOnly"] = json!(true)
        }
        // Un délai réglé revient à zéro, et l’aperçu le montre. Une fonction livrée
        // éteinte s’éteint de nouveau.
        for (key, rest) in [("mask", json!(0)), ("enabled", json!([]))] {
            if current["style"].get(key).is_some() {
                style[key] = rest
            }
        }
        next["style"] = style
    }
    if choices.filters {
        next["views"] = json!([])
    }
    if choices.widgets {
        next["pins"] = json!([])
    }
    prefs::check_display(owner, &next)
}

#[cfg(all(windows, not(test)))]
fn import() -> Result<String, String> {
    crate::desktop::import(&crate::native::pick("portable")?)
}
#[cfg(not(any(windows, test)))]
fn import() -> Result<String, String> {
    Err("Import disponible sous Windows.".into())
}
/// Fichier choisi par un essai isolé, voir `master::dossier_portable`. Un essai qui
/// ouvrirait la boîte de Windows attendrait un clic sans fin.
#[cfg(test)]
fn import() -> Result<String, String> {
    let dir = std::env::var_os("WX_TEST_PORTABLE").ok_or("Import disponible sous Windows.")?;
    std::fs::read_to_string(std::path::Path::new(&dir).join("import.json"))
        .map_err(|e| e.to_string())
}
struct Preview {
    key: String,
    owner: Option<Value>,
    title: &'static str,
    before: Value,
    next: Value,
}
#[derive(Default)]
pub struct State {
    pending: Option<Preview>,
    serial: u64,
    changed: bool,
}
impl State {
    pub(crate) fn waiting(&self) -> bool {
        self.pending.is_some()
    }
    /// L’aperçu à confirmer est à refaire.
    pub(crate) fn cancel(&mut self) -> bool {
        self.pending.take().is_some()
    }
    pub fn run(&mut self, input: &Value, owner: Option<&Value>) -> Data {
        let op = text(input, "op");
        let account = identity(owner);
        if self.pending.as_ref().is_some_and(|p| p.owner != account) {
            self.pending = None
        }
        let mut note = "";
        if op == "apply" {
            if self
                .pending
                .as_ref()
                .is_none_or(|p| text(input, "key") != p.key)
            {
                return Err(STALE.into());
            }
            if input["confirm"] != "1" {
                return Err(
                    "Cochez la confirmation sur le dernier aperçu, puis appliquez les réglages."
                        .into(),
                );
            }
            // Un refus d’écriture passager garde l’aperçu confirmable.
            let preview = self.pending.as_ref().ok_or(STALE)?;
            prefs::replace_display(owner, &preview.before, &preview.next)?;
            self.pending = None;
            self.changed = true;
            note = if crate::master::writable() {
                "Réglages enregistrés dans WAPTEXT-Master.json."
            } else {
                "Réglages enregistrés."
            }
        } else if matches!(
            op,
            "open" | "cancel" | "export" | "import" | "defaults" | "preset"
        ) {
            self.pending = None
        } else {
            return Err("Commande de réglage inconnue.".into());
        }
        let current = prefs::read_display(owner)?;
        if matches!(op, "import" | "export" | "defaults" | "preset") {
            let choices = if op == "preset" {
                Choices::default()
            } else {
                Choices::parse(input, owner.is_some())?
            };
            if op == "export" {
                let profile = portable(&current, owner, choices);
                let body = serde_json::to_string_pretty(&profile).map_err(|_| BAD)?;
                decode(&body, owner)?;
                let receipt = crate::desktop::export_config("displayJson", body.as_bytes())?;
                return Ok(json!({"html":self.render(&current,owner,""),"exportReceipt":receipt}));
            } else {
                let (title, next) = match op {
                    "preset" => ("Modèle de démarrage", preset(input, &current, owner)?),
                    "defaults" => (
                        "Retour aux valeurs par défaut",
                        defaults(&current, owner, choices)?,
                    ),
                    _ => {
                        let source = decode(&import()?, owner)?;
                        let title = if source.get("themeOnly").is_some() {
                            "Préférences · Thème uniquement"
                        } else {
                            "Import d’un profil"
                        };
                        (title, combine(&current, &source, owner, choices)?)
                    }
                };
                if current == next {
                    note = "Les réglages actuels correspondent déjà à ce choix."
                } else {
                    self.serial = self.serial.wrapping_add(1);
                    self.pending = Some(Preview {
                        key: self.serial.to_string(),
                        owner: account,
                        title,
                        before: current.clone(),
                        next,
                    })
                }
            }
        }
        let html = self.render(&current, owner, note);
        let mut out = json!({"html":html});
        if op == "apply" {
            out["prefs"] = prefs::init();
            out["message"] = json!(note);
        }
        Ok(out)
    }
}

fn choose(out: &mut String, label: &str, key: &str, current: &str, options: &[(&str, &str)]) {
    let _ = write!(
        out,
        r#"<label class="field grow"><span>{label}</span><select name="{key}">"#
    );
    for &(k, name) in options {
        let selected = if k == current { " selected" } else { "" };
        let _ = write!(out, r#"<option value="{k}"{selected}>{name}</option>"#);
    }
    out.push_str("</select></label>");
}
const THEMES: &[(&str, &str)] = &[
    ("system", "Système"),
    ("light", "Clair"),
    ("dark", "Sombre"),
];
const PANES: &[(&str, &str)] = &[
    ("none", "Aucun"),
    ("charts", "Graphiques"),
    ("priority", "Priorités"),
    ("changes", "Évolutions"),
];
const DENSITIES: &[(&str, &str)] = &[
    ("comfort", "Densité confort"),
    ("compact", "Densité compacte"),
    ("dense", "Densité très compacte"),
];
const CONTRASTS: &[(&str, &str)] = &[
    ("normal", "Contraste normal"),
    ("high", "Contraste renforcé"),
];
const PALETTES: &[(&str, &str)] = &[
    ("standard", "Palette standard"),
    ("distinct", "Palette accessible"),
];
fn name<'a>(v: &str, options: &[(&str, &'a str)]) -> &'a str {
    options
        .iter()
        .find_map(|&(id, label)| (id == v).then_some(label))
        .unwrap_or("Aucun")
}
fn summary(v: &Value) -> String {
    let s = &v["style"];
    let mut out = format!(
        "{} · {}",
        name(text(s, "theme"), THEMES),
        name(text(s, "pane"), PANES)
    );
    if let Some(a) = s["charts"].as_array() {
        let _ = write!(out, " · {} graphiques", a.len());
    } else {
        out.push_str(" · Graphiques par défaut")
    }
    if let Some(ids) = s["disabled"].as_array() {
        match ids.len() {
            0 => out.push_str(" · Toutes les fonctions activées"),
            1 => out.push_str(" · 1 fonction désactivée"),
            count => {
                let _ = write!(out, " · {count} fonctions désactivées");
            }
        }
    }
    match s["enabled"].as_array().map_or(0, Vec::len) {
        0 => (),
        1 => out.push_str(" · 1 fonction facultative allumée"),
        count => {
            let _ = write!(out, " · {count} fonctions facultatives allumées");
        }
    }
    if let Some(limit) = s["cacheLimit"].as_u64() {
        let _ = write!(out, " · Cache WAPT à vérifier au-delà de {limit} Gio");
    }
    match s["thresholds"].as_object().map_or(0, |t| t.len()) {
        0 => (),
        1 => out.push_str(" · 1 seuil du parc changé"),
        count => {
            let _ = write!(out, " · {count} seuils du parc changés");
        }
    }
    match s["mask"].as_u64() {
        Some(0) => out.push_str(" · Sans masquage automatique"),
        Some(minutes) => {
            let _ = write!(out, " · Masquage après {minutes} minutes");
        }
        None => (),
    }
    for (key, options) in [("density", DENSITIES), ("contrast", CONTRASTS), ("palette", PALETTES)] {
        if let Some(value) = s[key].as_str() {
            let _ = write!(out, " · {}", name(value, options));
        }
    }
    if let Some(size) = s["text"].as_u64().filter(|n| *n != 100) {
        let _ = write!(out, " · Texte à {size} %");
    }
    match s["tables"].as_object().map_or(0, |t| t.len()) {
        0 => (),
        1 => out.push_str(" · 1 tableau réglé"),
        count => {
            let _ = write!(out, " · {count} tableaux réglés");
        }
    }
    out
}
fn parts_html(out: &mut String, online: bool, checked: bool) {
    let selected = if checked { " checked" } else { "" };
    let widget = if !online { " disabled" } else { selected };
    let _ = write!(
        out,
        r#"<div class="ws-row"><label class="check"><input type="checkbox" name="display" value="1" checked>Affichage</label>
        <label class="check"><input type="checkbox" name="filters" value="1"{selected}>Filtres</label>
        <label class="check"><input type="checkbox" name="widgets" value="1"{widget}>Widgets</label></div>"#
    );
}
impl State {
    fn render(&self, profile: &Value, owner: Option<&Value>, note: &str) -> String {
        let mut out = String::from(r#"<div class="stack">"#);
        if !note.is_empty() {
            let _ = write!(out, r#"<p class="note">{}</p>"#, e(note));
        }
        let advice = if crate::master::writable() {
            "Enregistrement direct dans WAPTEXT-Master.json à côté de l’application."
        } else {
            REOPEN
        };
        if self.changed || crate::master::writable() {
            let _ = write!(out, r#"<p class="ws-alert">{advice}</p>"#);
        }
        if let Some(p) = &self.pending {
            let _ = write!(
                out,
                r#"<form class="card tint"><h2>{}</h2><p>Vérifiez les changements proposés avant de les appliquer.</p>
              <div class="ws-scroll"><table><thead><tr><th>Rubrique</th><th>Actuel</th><th>Proposé</th></tr></thead><tbody>"#,
                p.title
            );
            if p.before["style"] != p.next["style"] {
                let _ = write!(
                    out,
                    "<tr><td>Affichage</td><td>{}</td><td>{}</td></tr>",
                    summary(&p.before),
                    summary(&p.next)
                );
            }
            for (key, label) in [("views", "Filtres"), ("pins", "Widgets du compte actif")] {
                if p.before[key] == p.next[key] {
                    continue;
                }
                let a = rows(&p.before, key).len();
                let b = rows(&p.next, key).len();
                let _=write!(out,"<tr><td>{label}</td><td>{a} enregistrés</td><td>{b} après remplacement</td></tr>");
            }
            out.push_str("</tbody></table></div>");
            if p.before["style"] != p.next["style"] && !rows(&p.next["style"], "charts").is_empty()
            {
                let ids = rows(&p.next["style"], "charts")
                    .iter()
                    .map(chart_label)
                    .collect::<Vec<_>>()
                    .join(", ");
                let _ = write!(out, "<p>Indicateurs retenus · {ids}</p>");
            }
            if p.before["pins"] != p.next["pins"] || p.before["views"] != p.next["views"] {
                if p.title == "Import d’un profil" {
                    out.push_str("<p>Les filtres et widgets transférables des rubriques importées seront remplacés. Les éléments locaux exclus de l’export seront conservés.</p>");
                    for (key, label) in
                        [("views", "Filtres importés"), ("pins", "Widgets importés")]
                    {
                        if p.before[key] == p.next[key] {
                            continue;
                        }
                        let names = rows(&p.next, key)
                            .iter()
                            .filter(|v| {
                                if key == "views" {
                                    view_portable(v)
                                } else {
                                    portable_pin(v, owner)
                                }
                            })
                            .map(|v| {
                                if key == "pins" {
                                    e(&pin_label(v))
                                } else {
                                    e(&view_title(v))
                                }
                            })
                            .collect::<Vec<_>>();
                        let _ = write!(
                            out,
                            "<p>{label} · {}</p>",
                            if names.is_empty() {
                                "Aucun".into()
                            } else {
                                names.join(", ")
                            }
                        );
                    }
                } else {
                    out.push_str(r#"<p class="ws-alert">Les rubriques réinitialisées seront vidées, y compris les éléments locaux exclus de l’export. Les autres comptes WAPT conservent leurs widgets.</p>"#)
                }
            }
            let _ = write!(
                out,
                r#"<p>{advice}</p><label class="check"><input type="checkbox" name="confirm" value="1">Je confirme les changements affichés</label>
                <div class="actions"><button class="gradient" data-op="apply" data-key="{}">Appliquer</button>
                <button class="outline" data-op="cancel">Annuler</button></div></form></div>"#,
                p.key
            );
            return out;
        }
        let online = owner.is_some();
        let filter_count = rows(profile, "views").len();
        let accepted = rows(profile, "views")
            .iter()
            .filter(|v| view_portable(v))
            .count();
        let widgets = rows(profile, "pins").len();
        let available = rows(profile, "pins")
            .iter()
            .filter(|v| portable_pin(v, owner))
            .count();
        let _ = write!(
            out,
            r#"<section class="card tint"><div class="between"><div><h2>Profil de démarrage</h2><p>{}</p></div><span class="tag">Profil Windows actuel</span></div>
          <div class="ws-grid"><div class="ws-metric"><strong>{accepted} / {filter_count}</strong><span>Filtres transférables</span></div>
          <div class="ws-metric"><strong>{available} / {widgets}</strong><span>Widgets transférables du compte actif</span></div></div></section>
          <form class="card"><h3>Apparence par défaut</h3><div class="ws-row">"#,
            summary(profile)
        );
        choose(
            &mut out,
            "Thème",
            "theme",
            text(&profile["style"], "theme"),
            THEMES,
        );
        choose(
            &mut out,
            "Volet du tableau",
            "pane",
            text(&profile["style"], "pane"),
            PANES,
        );
        choose(
            &mut out,
            "Indicateurs",
            "preset",
            "current",
            &[
                ("current", "Conserver les graphiques actuels"),
                ("system", "Graphiques par défaut"),
                ("fleet", "Suivi du parc"),
                ("sites", "Sites et matériel"),
            ],
        );
        out.push_str(r#"</div><div class="actions"><button class="gradient" data-op="preset">Voir les changements</button></div></form>
              <div class="ws-pair"><form class="card"><h3>Transférer un profil</h3><p>Fichier texte au format JSON. Cochez les rubriques à transférer. L’export exclut les réglages de connexion.</p>
              <p>Pour un export de préférences v1, cochez Affichage. Seul le thème clair, sombre ou système est repris. Les autres réglages sont conservés.</p>"#);
        parts_html(&mut out, online, true);
        if accepted + available > 0 {
            out.push_str(r#"<details><summary>Vérifier les références transférables</summary><div class="ws-scroll"><table><thead><tr><th>Rubrique</th><th>Libellé à l’import</th></tr></thead><tbody>"#);
            for v in rows(profile, "views").iter().filter(|v| view_portable(v)) {
                let _ = write!(
                    out,
                    "<tr><td>Filtre</td><td>{}</td></tr>",
                    e(&view_title(v))
                );
            }
            for p in rows(profile, "pins")
                .iter()
                .filter(|p| portable_pin(p, owner))
            {
                let _ = write!(out, "<tr><td>Widget</td><td>{}</td></tr>", e(&pin_label(p)));
            }
            out.push_str("</tbody></table></div></details>");
        }
        out.push_str(r#"<div class="actions"><button class="soft" data-op="export">Exporter…</button>
              <button class="outline" data-op="import">Importer et vérifier…</button></div>
              <p>L’import remplace les éléments transférables des rubriques cochées présentes dans le fichier, même si leur liste est vide. Les autres éléments sont conservés.</p></form>
              <form class="card"><h3>Rétablir les réglages d’origine</h3><p>Retrouvez le thème système, le tableau replié et les graphiques standard. Cochez une autre rubrique pour la vider entièrement.</p>"#);
        parts_html(&mut out, online, false);
        out.push_str(r#"<div class="actions"><button class="outline" data-op="defaults">Prévisualiser la réinitialisation</button></div>
              <p>Les profils de connexion et la configuration des sites restent inchangés.</p></form></div>"#);
        if !online {
            out.push_str(r#"<p class="note">Connectez-vous à WAPT pour transférer les widgets du compte actif.</p>"#)
        }
        out.push_str(r#"<section class="card"><h3>Contenu du fichier</h3>
            <p>Les filtres compatibles utilisent la sélection rapide, le délai, l’état et la version numérique. Les recherches libres et les filtres par site restent sur ce PC.</p>
            <p>Les widgets du compte actif conservent leur ordre, leur taille, leur présentation, leurs sections numérotées et les colonnes reconnues. Les sources admises sont les rapports par numéro, l’inventaire, le catalogue et les paquets par nom compatible. Vérifiez ces références sur le serveur de destination.</p>
            <p>Les titres sont recréés à l’import. Les widgets visant un poste précis et les colonnes personnalisées restent locaux. Aucun résultat, compte, chemin ou certificat n’est inclus. La configuration géographique se transfère séparément.</p></section></div>"#);
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn account() -> Value {
        json!({"user":"LAB\\operateur","server":"https://demo-serv.example.invalid"})
    }
    fn all() -> Choices {
        Choices {
            display: true,
            filters: true,
            widgets: true,
        }
    }
    fn pin(id: &str, col: &str) -> Value {
        json!({"id":id,"section":"Dossier confidentiel","title":"LAB\\operateur",
            "size":"wide","summary":false,
            "config":{"type":"bar","metric":"count","period":"value","value":"","group":col,"limit":12}})
    }
    fn profile() -> Value {
        let mut package = pin("package-3", "Version");
        package["param"] = json!("demo-suite-2.6.1");
        let mut host = pin("host-7", "Paquet");
        host["param"] = json!("poste-confidentiel");
        prefs::check_display(Some(&account()),&json!({
            "style":{"theme":"dark","pane":"charts","charts":[{"id":"status","type":"bar"},{"id":"history","type":"line"}]},
            "views":[{"title":"LAB\\operateur","days":30,"scope":"error","status":"ERROR","version":"2.6.1"},
                {"title":"Recherche privée","days":30,"query":"demo-serv.example.invalid","scope":"all"},
                {"title":"Par site","days":30,"site":"Site sensible","scope":"all"}],
            "pins":[pin("24","last_seen_on"),pin("hosts-1","État"),pin("catalog-1","Paquet"),package,host,pin("12","Colonne privée")]
        })).unwrap()
    }
    fn seed() -> Value {
        json!({"format":DOMENIA,"version":1,"exportedAt":"2026-01-03T00:00:00Z","mode":"directory",
            "values":{"workingScope":"OU=Prive","ignored":{"login":"ne-pas-importer"}},
            "interface":{"theme":"light","motion":"full","navCollapsed":false,"profile":"expert",
                "density":"normal","helpTips":false,"logWrap":true,"logSize":11}})
    }
    #[test]
    fn domenia_changes_only_theme_with_explicit_display_choice() {
        let current = profile();
        let owner = account();
        for theme in ["light", "dark", "system"] {
            let mut input = seed();
            input["interface"]["theme"] = json!(theme);
            let source = format!("\u{feff}{input}");
            let decoded = decode(&source, None).unwrap();
            assert_eq!(decoded, json!({"themeOnly":theme}));
            let mut expected = current.clone();
            expected["style"]["theme"] = json!(theme);
            assert_eq!(
                combine(&current, &decoded, Some(&owner), all()).unwrap(),
                expected
            );
            assert!(combine(
                &current,
                &decoded,
                Some(&owner),
                Choices {
                    display: false,
                    ..all()
                }
            )
            .is_err());
        }
    }
    #[test]
    fn domenia_rejects_ambiguous_or_incompatible_seeds() {
        for (path, value) in [
            ("/format", json!("Domenia.config")),
            ("/version", json!(2)),
            ("/interface", Value::Null),
            ("/interface/theme", json!("contrast")),
            ("/interface/theme", json!(123)),
            ("/values", json!([])),
        ] {
            let mut input = seed();
            *input.pointer_mut(path).unwrap() = value;
            assert!(decode(&input.to_string(), None).is_err());
        }
        let source = seed().to_string();
        for injected in [
            source.replacen('{', r#"{"version":2,"#, 1),
            source.replace(r#""theme":"light""#, r#""theme":"dark","theme":"light""#),
            source.replacen('{', r#"{"user":"intrus","#, 1),
        ] {
            assert!(decode(&injected, None).is_err());
        }
    }
    #[test]
    fn portable_profile_keeps_graphs_without_identity_or_free_text() {
        let current = profile();
        let data = portable(&current, Some(&account()), all());
        assert_eq!(rows(&data, "widgets").len(), 4);
        assert_eq!(rows(&data, "filters").len(), 1);
        let source = data.to_string();
        for word in [
            "LAB",
            "confidentiel",
            "sensible",
            "Colonne privée",
            "operateur",
            "demo-serv",
            "example.invalid",
            "host-7",
            "user",
            "server",
            "query",
            "title",
            "password",
        ] {
            assert!(
                !source.contains(word),
                "Champ local retrouvé dans le profil"
            )
        }
        let profile = decode(&source, Some(&account())).unwrap();
        assert_eq!(profile["style"], current["style"]);
        assert_eq!(profile["pins"][0]["id"], "24");
        assert_eq!(profile["pins"][3]["param"], "demo-suite-2.6.1");
        assert_eq!(profile["pins"][0]["section"], "Groupe 1");
        assert_eq!(profile["pins"][0]["size"], "wide");
        assert_eq!(profile["pins"][2]["config"], current["pins"][2]["config"]);
        assert_eq!(profile["views"][0]["query"], "");
        assert!(decode(&source, None).is_err());
    }
    #[test]
    fn import_keeps_nontransferable_items_and_untouched_sections() {
        let current = profile();
        let owner = account();
        let source = json!({"format":FORMAT,"version":1,"filters":[],"widgets":[]});
        let decoded = decode(&source.to_string(), Some(&owner)).unwrap();
        let result = combine(&current, &decoded, Some(&owner), all()).unwrap();
        assert_eq!(result["style"], current["style"]);
        assert_eq!(
            result["views"],
            json!([current["views"][1], current["views"][2]])
        );
        assert_eq!(
            result["pins"],
            json!([current["pins"][4], current["pins"][5]])
        );
        let filters = Choices {
            filters: true,
            ..Default::default()
        };
        let result = combine(&current, &decoded, Some(&owner), filters).unwrap();
        assert_eq!(result["pins"], current["pins"]);
        let mut conflict = portable(&current, Some(&owner), all());
        conflict["widgets"][0]["id"] = json!("12");
        let decoded = decode(&conflict.to_string(), Some(&owner)).unwrap();
        assert!(combine(&current, &decoded, Some(&owner), all()).is_err())
    }
    #[test]
    fn unknown_fields_unsafe_values_and_invalid_domains_rejected() {
        let owner = account();
        let base = portable(&profile(), Some(&owner), all());
        for (path, value) in [
            ("/version", json!(2)),
            ("/display/theme", json!("custom")),
            ("/widgets/0/id", json!("host-1")),
            ("/widgets/0/config/group", json!("\\\\dossier\\prive")),
            ("/widgets/0/config/type", json!("script")),
            ("/widgets/0/section", json!("Titre")),
            ("/widgets/3/param", json!("operateur")),
            ("/filters/0/version", json!("chemin")),
            ("/filters/0/scope", json!("query")),
            ("/filters/0/status", json!("login")),
        ] {
            let mut input = base.clone();
            *input.pointer_mut(path).unwrap() = value;
            assert!(decode(&input.to_string(), Some(&owner)).is_err(), "{path}")
        }
        for path in [
            "",
            "/filters/0",
            "/display",
            "/widgets/0",
            "/widgets/0/config",
        ] {
            let mut extra = base.clone();
            extra.pointer_mut(path).unwrap()["user"] = json!("intrus");
            assert!(decode(&extra.to_string(), Some(&owner)).is_err())
        }
        for source in [
            "",
            "null",
            "[]",
            "{\"format\":\"WAPTEXT-affichage\",\"version\":1}",
        ] {
            assert!(decode(source, Some(&owner)).is_err())
        }
        assert!(decode(&" ".repeat(MAX_FILE + 1), Some(&owner)).is_err());
        assert!(Choices::parse(&json!({"widgets":"1"}), false).is_err());
    }
    #[test]
    fn feature_switches_survive_legacy_imports_and_only_clear_explicitly() {
        let legacy = json!({"style":{"theme":"system","pane":"none"},"pins":[],"views":[]});
        let mut current = legacy.clone();
        current["style"]["disabled"] = json!(["tool.alpha", "module-B"]);
        let export = |v: &Value| transfer(v, None, true, false, false);
        let import = |v: &Value| decode(&export(v).to_string(), None).unwrap();
        assert!(export(&legacy)["display"].get("disabled").is_none());
        assert_eq!(
            combine(&current, &import(&legacy), None, all()).unwrap(),
            current
        );
        assert_eq!(
            combine(&legacy, &import(&current), None, all()).unwrap(),
            current
        );
        let mut empty = legacy.clone();
        empty["style"]["disabled"] = json!([]);
        assert_eq!(
            combine(&current, &import(&empty), None, all()).unwrap(),
            empty
        );
        assert!(decode(r#"{"format":"WAPTEXT-affichage","version":1,"display":{"theme":"dark","pane":"none","disabled":[],"disabled":["x"]}}"#,None).is_err());
    }

    #[test]
    fn presets_and_reset_are_independent() {
        let owner = account();
        let mut initial = profile();
        initial["style"]["disabled"] = json!(["feature.one", "feature.two"]);
        for mode in ["fleet", "sites", "system", "current"] {
            let next = preset(
                &json!({"theme":"light","pane":"priority","preset":mode}),
                &initial,
                Some(&owner),
            )
            .unwrap();
            assert_eq!(next["views"], initial["views"]);
            assert_eq!(next["pins"], initial["pins"]);
            assert_eq!(next["style"]["theme"], "light");
            assert_eq!(next["style"]["disabled"], initial["style"]["disabled"]);
        }
        let reset = defaults(
            &initial,
            Some(&owner),
            Choices {
                display: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            reset["style"],
            json!({"theme":"system","pane":"none","disabled":[]})
        );
        assert_eq!(reset["views"], initial["views"]);
        // Une fonction livrée éteinte survit à un modèle, puis s’éteint avec les valeurs de départ.
        initial["style"]["enabled"] = json!(["cachePurge"]);
        let model = json!({"theme":"light","pane":"none","preset":"system"});
        let next = preset(&model, &initial, Some(&owner)).unwrap();
        assert_eq!(next["style"]["enabled"], json!(["cachePurge"]));
        assert!(summary(&next).contains("1 fonction facultative allumée"));
        let reset = defaults(&initial, Some(&owner), Choices { display: true, ..Default::default() }).unwrap();
        assert_eq!(reset["style"]["enabled"], json!([]));
        assert!(!summary(&reset).contains("facultative"));
        let cleared = defaults(&initial, Some(&owner), all()).unwrap();
        assert_eq!(cleared["pins"], json!([]));
        assert_eq!(cleared["views"], json!([]));
    }
    #[cfg(not(windows))]
    #[test]
    fn preview_without_windows_never_commits_or_leaks_owner() {
        let mut state = State::default();
        let account = account();
        let user = Some(&account);
        let open = state.run(&json!({"op":"open"}), None).unwrap();
        assert!(text(&open, "html").contains("Connectez-vous"));
        let action = json!({"op":"preset","preset":"fleet","pane":"charts","theme":"dark"});
        let preview = state.run(&action, user).unwrap();
        assert!(text(&preview, "html").contains("Je confirme"));
        assert!(!preview.to_string().contains("operateur"));
        let key = state.pending.as_ref().unwrap().key.clone();
        assert!(state.run(&json!({"op":"apply","key":key}), user).is_err());
        assert!(state.pending.is_some());
        state.run(&json!({"op":"cancel"}), user).unwrap();
        assert!(state.pending.is_none());
        let stale = json!({"op":"apply","key":key,"confirm":"1"});
        assert!(state.run(&stale, user).is_err());
        state.run(&action, user).unwrap();
        assert!(state.run(&stale, user).is_err());
        assert!(state
            .run(&json!({"op":"apply","key":"2","confirm":"1"}), None)
            .is_err());
        assert!(!state.changed);
        assert!(state.pending.is_none());
        assert!(state
            .run(&json!({"op":"import","display":"1"}), None)
            .is_err());
        assert!(state
            .run(&json!({"op":"export","display":"1"}), None)
            .is_err());
    }

    #[test]
    fn un_export_emporte_le_delai_mais_pas_la_lecture_seule() {
        let mut current = profile();
        current["style"]["readOnly"] = json!(true);
        current["style"]["mask"] = json!(15);
        let file = portable(&current, Some(&account()), all());
        assert!(file["display"].get("readOnly").is_none());
        assert_eq!(file["display"]["mask"], 15);
        assert!(summary(&current).contains("Masquage après 15 minutes"));
        // L’import ne pose pas la lecture seule sur l’autre poste.
        let owner = account();
        let read = decode(&file.to_string(), Some(&owner)).unwrap();
        let next = combine(&profile(), &read, Some(&owner), all()).unwrap();
        assert!(next["style"].get("readOnly").is_none());
        assert_eq!(next["style"]["mask"], 15);
    }
    #[test]
    fn un_refus_d_ecriture_garde_l_apercu_des_reglages() {
        let Some(dossier) = crate::master::dossier_portable(
            "settings::tests::un_refus_d_ecriture_garde_l_apercu_des_reglages",
            r#"{"format":"WAPTEXT-Master-2","server":"https://demo.invalid"}"#,
        ) else {
            return;
        };
        let mut state = State::default();
        state
            .run(&json!({"op":"preset","preset":"fleet","pane":"charts","theme":"dark"}), None)
            .unwrap();
        let appliquer = json!({"op":"apply","key":"1","confirm":"1"});
        // Une autre fenêtre, l’antivirus ou une sauvegarde tient le fichier un instant.
        let autre = std::fs::File::open(dossier.join("WAPTEXT-Master.json")).unwrap();
        autre.lock().unwrap();
        assert!(state.run(&appliquer, None).unwrap_err().contains("Réessayez"));
        autre.unlock().unwrap();
        drop(autre);
        state.run(&appliquer, None).unwrap();
    }
}
