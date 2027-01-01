//! Favoris et graphiques de WAPTEXT dans le profil Windows courant. Même
//! schéma JSON et même verrou Pins que les éditions précédentes.
//! Une préférence de graphique n’embarque jamais de résultats de rapport.
mod bureau;
mod logiciels;
mod modeles;
mod seuils;
mod supervision;
mod tables;
mod vues;
use serde_json::{json, Value};
pub(crate) use supervision::{
    check_supervision, export_supervision, newer_supervision, save_supervision, supervision,
    NEWER as SUPERVISION_NEWER, STALE as SUPERVISION_STALE,
};

const REG_ERROR: &str = "Préférences WAPTEXT inaccessibles dans ce profil Windows.";
const CORRUPT: &str = "Graphiques mémorisés illisibles. Aucun changement enregistré.";
const TOO_MANY: &str = "Nombre de graphiques invalide. Maximum 40 par profil Windows.";
const INVALID_CONFIG: &str = "Configuration de graphique invalide.";
const INVALID_PROFILE: &str = "Profil de graphique invalide.";
type Data = Result<Value, String>;

#[derive(Clone, Copy)]
enum Entry {
    Pins,
    Views,
    Style,
    Sites,
    Company,
    Campaign,
    Directory,
    #[cfg(any(windows, test))]
    Generator,
    #[cfg(any(windows, test))]
    Keep,
    #[cfg(any(windows, test))]
    Summaries,
    Supervision,
    Sends,
    Interventions,
    News,
    #[cfg(windows)]
    Fenetres,
}

#[cfg(windows)]
pub(crate) fn fenetres(update: Option<&str>) -> Result<Option<String>, String> {
    let entry = Entry::Fenetres;
    let _guard = storage::lock(entry)?;
    if let Some(text) = update {
        storage::write(entry, text)?;
    }
    storage::read(entry)
}

#[cfg(any(windows, test))]
pub(crate) fn disposition(v: &Value) -> bool {
    !v.is_null() && bureau::check(&json!([v,null,null])).is_ok()
}

// Le profil du générateur reste local. L’API ne reçoit que deux réglages
// bornés, jamais une valeur proposée, une identité ou un texte libre.
#[cfg(any(windows, test))]
fn generation_rules(text: &str) -> Result<(usize, bool), String> {
    let rules: (usize, bool) = serde_json::from_str(text).map_err(|_| REG_ERROR)?;
    if !(16..=64).contains(&rules.0) {
        return Err(REG_ERROR.into());
    }
    Ok(rules)
}

#[cfg(windows)]
pub(crate) fn generator_profile(update: Option<(usize, bool)>) -> Result<(usize, bool), String> {
    let entry = Entry::Generator;
    let _guard = storage::lock(entry)?;
    if let Some(pair) = update {
        let text = serde_json::to_string(&pair).map_err(|_| REG_ERROR)?;
        generation_rules(&text)?;
        storage::write(entry, &text)?;
    }
    let rules = storage::read(entry)?
        .as_deref()
        // Effacé dans les données locales : les règles de départ reviennent.
        .filter(|text| !text.is_empty())
        .map(generation_rules)
        .transpose()?;
    if update.is_some() && update != rules {
        return Err(REG_ERROR.into());
    }
    Ok(rules.unwrap_or((24, true)))
}

/// Un seul programme à la fois touche aux relevés gardés et à leur durée.
#[cfg(any(windows, test))]
pub(crate) fn keeping<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    let _guard = storage::lock(Entry::Keep)?;
    work()
}
/// Durées proposées pour garder un relevé du parc. Zéro : ne rien garder.
#[cfg(any(windows, test))]
pub(crate) const KEEP_DAYS: [u8; 4] = [0, 1, 7, 30];
/// Durées proposées pour les résumés par jour, qui ne contiennent que des nombres.
#[cfg(any(windows, test))]
pub(crate) const SUMMARY_DAYS: [u16; 4] = [0, 30, 90, 365];
#[cfg(any(windows, test))]
fn keep_choice<T: std::str::FromStr + ToString + PartialEq>(text: &str, choices: &[T]) -> Result<T, String> {
    let days = text.parse().ok().filter(|n| choices.contains(n));
    days.filter(|n: &T| n.to_string() == text)
        .ok_or_else(|| REG_ERROR.into())
}
/// Jours de conservation d’un relevé sur ce PC. `None` : le technicien n’a pas encore
/// répondu. Ce choix reste dans ce profil Windows. Il ne part ni dans le fichier maître,
/// ni dans un export, car il autorise à garder des noms sur ce PC-là.
#[cfg(any(windows, test))]
pub(crate) fn keep_days(update: Option<u8>) -> Result<Option<u8>, String> {
    kept_choice(Entry::Keep, &KEEP_DAYS, update)
}
/// Jours de conservation des résumés du parc, avec les mêmes règles.
#[cfg(any(windows, test))]
pub(crate) fn summary_days(update: Option<u16>) -> Result<Option<u16>, String> {
    kept_choice(Entry::Summaries, &SUMMARY_DAYS, update)
}
#[cfg(any(windows, test))]
fn kept_choice<T: std::str::FromStr + ToString + PartialEq>(
    entry: Entry,
    choices: &[T],
    update: Option<T>,
) -> Result<Option<T>, String> {
    let _guard = storage::lock(entry)?;
    if let Some(days) = &update {
        let text = days.to_string();
        keep_choice(&text, choices)?;
        storage::write(entry, &text)?;
    }
    let days = storage::read(entry)?
        .as_deref()
        .map(|text| keep_choice(text, choices))
        .transpose()?;
    if update.is_some() && update != days {
        return Err(REG_ERROR.into());
    }
    Ok(days)
}

/// Version dont les nouveautés ont été fermées dans ce profil Windows. Ce repère ne part ni dans
/// le fichier maître ni dans un export : un collègue doit voir la carte à son tour.
pub(crate) fn news_seen(update: Option<&str>) -> Result<Option<String>, String> {
    if let Some(version) = update {
        let _guard = storage::lock(Entry::News)?;
        storage::write(Entry::News, version)?;
    }
    let seen = storage::read(Entry::News)?;
    if update.is_some() && update != seen.as_deref() {
        return Err(REG_ERROR.into());
    }
    Ok(seen)
}

/// Un registre local lu, modifié puis relu sous son verrou. Rien ne s’écrit si rien ne change.
fn book<B: Default + serde::Serialize + serde::de::DeserializeOwned, T>(
    which: Sealed,
    apply: impl FnOnce(&mut B) -> Result<T, String>,
) -> Result<T, String> {
    let write = |b: &B| serde_json::to_string(b).map_err(|_| REG_ERROR.to_owned());
    sealed(which, |stored| {
        let plain = match stored {
            Stored::Empty => write(&B::default())?,
            Stored::Text(text) => text,
            Stored::Unreadable => return Err(REG_ERROR.into()),
        };
        let mut records = serde_json::from_str(&plain).map_err(|_| REG_ERROR)?;
        let result = apply(&mut records)?;
        let next = write(&records)?;
        Ok((if next == plain { Change::Keep } else { Change::Write(next) }, result))
    })
}
#[cfg(any(windows, test))]
pub(crate) fn update_receipts<T>(
    apply: impl FnOnce(&mut std::collections::BTreeMap<String, u64>) -> Result<T, String>,
) -> Result<T, String> {
    book(Sealed::Campaign, apply)
}
// Les relevés d’annuaire ne font partie d’aucun export portable.
pub(crate) fn update_directory<T>(
    apply: impl FnOnce(&mut Vec<Value>) -> Result<T, String>,
) -> Result<T, String> {
    book(Sealed::Directory, apply)
}

/// Reçus, journal des interventions et relevés d’annuaire. Textes chiffrés par
/// Windows pour le seul compte courant, absents des préférences, des exports
/// et du fichier maître.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Sealed {
    Sends,
    Interventions,
    Campaign,
    Directory,
    /// Longueur et symboles du générateur. Aucun secret : ce texte n’est pas chiffré.
    Generator,
}
#[cfg(any(windows, test))]
impl Sealed {
    pub(crate) const ALL: [Self; 5] =
        [Self::Sends, Self::Interventions, Self::Campaign, Self::Directory, Self::Generator];
}
/// Contenu relu sous le verrou. Un texte illisible n’est jamais pris pour un
/// contenu vide : l’appelant décide, et rien n’est écrasé sans demande.
pub(crate) enum Stored {
    Empty,
    Text(String),
    Unreadable,
}
pub(crate) enum Change {
    Keep,
    Write(String),
    Erase,
}
/// Plafond du texte clair accepté par la protection Windows.
pub(crate) const SEALED_MAX: usize = 119_000;

/// Le verrou couvre la lecture, la décision, l’écriture et sa relecture. Deux
/// fenêtres ne peuvent ni réserver le même envoi ni perdre une ligne.
#[cfg(all(windows, not(test)))]
pub(crate) fn sealed<T>(
    which: Sealed,
    apply: impl FnOnce(Stored) -> Result<(Change, T), String>,
) -> Result<T, String> {
    let (entry, label) = match which {
        Sealed::Sends => (Entry::Sends, "Sends"),
        Sealed::Interventions => (Entry::Interventions, "Interventions"),
        Sealed::Campaign => (Entry::Campaign, "Campaign"),
        Sealed::Directory => (Entry::Directory, "Directory"),
        Sealed::Generator => (Entry::Generator, ""),
    };
    let plain = which == Sealed::Generator;
    let _guard = storage::lock(entry)?;
    let before = match storage::read(entry)? {
        Some(raw) if plain && !raw.is_empty() => Stored::Text(raw),
        Some(raw) if !raw.is_empty() => {
            crate::native::unseal_text(label, &raw).map_or(Stored::Unreadable, Stored::Text)
        }
        _ => Stored::Empty,
    };
    let (change, result) = apply(before)?;
    let next = match change {
        Change::Keep => return Ok(result),
        Change::Write(text) if plain => text,
        Change::Write(text) => crate::native::seal_text(label, &text)?,
        Change::Erase => String::new(),
    };
    storage::write(entry, &next)?;
    if storage::read(entry)?.unwrap_or_default() != next {
        return Err(REG_ERROR.into());
    }
    if which == Sealed::Sends {
        // Un reçu doit survivre à une coupure de courant, pas seulement à la
        // fermeture du programme.
        storage::flush();
    }
    Ok(result)
}

/// Les essais gardent ces textes en mémoire, un jeu par fil. Jamais d’accès
/// aux reçus ni au journal du technicien.
#[cfg(any(test, not(windows)))]
pub(crate) fn sealed<T>(
    which: Sealed,
    apply: impl FnOnce(Stored) -> Result<(Change, T), String>,
) -> Result<T, String> {
    let slot = which as usize;
    let (refused, held) = memory::SEALED.with_borrow(|m| {
        let stored = match &m[slot].text {
            None => Stored::Empty,
            Some(None) => Stored::Unreadable,
            Some(Some(text)) => Stored::Text(text.clone()),
        };
        (m[slot].refused, stored)
    });
    if refused == memory::Refusal::All {
        return Err(REG_ERROR.into());
    }
    let (change, result) = apply(held)?;
    let next = match change {
        Change::Keep => return Ok(result),
        Change::Write(text) if text.len() <= SEALED_MAX => Some(Some(text)),
        Change::Write(_) => return Err(REG_ERROR.into()),
        Change::Erase => None,
    };
    if refused == memory::Refusal::Writes {
        return Err(REG_ERROR.into());
    }
    memory::SEALED.with_borrow_mut(|m| m[slot].text = next);
    Ok(result)
}
#[cfg(any(test, not(windows)))]
pub(crate) mod memory {
    //! Registre simulé de ces textes.
    use super::Sealed;
    #[derive(Clone, Copy, PartialEq, Eq, Default)]
    pub(crate) enum Refusal {
        #[default]
        None,
        Writes,
        All,
    }
    #[derive(Default)]
    pub(crate) struct Slot {
        pub(super) text: Option<Option<String>>,
        pub(super) refused: Refusal,
    }
    thread_local! {
        pub(super) static SEALED: std::cell::RefCell<[Slot; 5]> =
            const { std::cell::RefCell::new([
                const { Slot { text: None, refused: Refusal::None } }; 5
            ]) };
    }
    /// Texte présent dans le registre simulé. `None` : rien. `Some(None)` : illisible.
    pub(crate) fn text(which: Sealed) -> Option<Option<String>> {
        SEALED.with_borrow(|m| m[which as usize].text.clone())
    }
    pub(crate) fn put(which: Sealed, text: Option<Option<&str>>) {
        SEALED.with_borrow_mut(|m| m[which as usize].text = text.map(|t| t.map(str::to_owned)));
    }
    pub(crate) fn refuse(which: Sealed, how: Refusal) {
        SEALED.with_borrow_mut(|m| m[which as usize].refused = how);
    }
}

pub fn site_data() -> Result<Option<String>, String> {
    if crate::master::writable() {
        return Ok(None);
    }
    #[cfg(all(windows, not(test)))]
    let _guard = storage::lock(Entry::Sites)?;
    storage::read(Entry::Sites)
}

pub fn save_site_data(expected: Option<&str>, data: &str) -> Result<(), String> {
    if crate::master::portable_for_save()? {
        return Err(
            "En mode portable, les sites sont enregistrés dans WAPTEXT-Master.json.".into(),
        );
    }
    if data.contains('\0') || data.encode_utf16().count() >= 512 * 1024 {
        return Err("Configuration des sites invalide ou trop volumineuse.".into());
    }
    let _guard = storage::lock(Entry::Sites)?;
    if storage::read(Entry::Sites)?.as_deref() != expected {
        return Err("Les lieux ont changé pendant la confirmation. Actualisez l’aperçu.".into());
    }
    storage::write(Entry::Sites, data)
}

pub fn company_data() -> Result<Option<String>, String> {
    #[cfg(all(windows, not(test)))]
    let _guard = storage::lock(Entry::Company)?;
    storage::read(Entry::Company)
}

// Les OU et la connexion restent locales. Les règles portables ne doivent
// jamais remplacer celles du même utilisateur dans la version installée.
fn local_company(draft: &Value, previous: Option<&str>) -> Data {
    let old: Value = match previous {
        Some(text) => serde_json::from_str(text).map_err(|_| "Profil Windows illisible.")?,
        None => Value::Null,
    };
    let mut local = draft.clone();
    let defaults = json!({"siteMode":"auto","offset":1,"width":2});
    for field in ["siteMode", "offset", "width"] {
        local[field] = old
            .get(field)
            .filter(|_| old["domain"] == draft["domain"])
            .unwrap_or(&defaults[field])
            .clone();
    }
    Ok(local)
}

#[cfg(test)]
#[test]
fn portable_rules_cannot_override_the_installed_profile() {
    let updated = json!({"domain":"example.invalid","mode":"auto","siteMode":"name","offset":4,"width":3,"ask":true});
    let existing =
        json!({"domain":"example.invalid","mode":"generic","siteMode":"unit","offset":2,"width":5});
    let local = local_company(&updated, Some(&existing.to_string())).unwrap();
    assert_eq!(
        local,
        json!({"domain":"example.invalid","mode":"auto","siteMode":"unit","offset":2,"width":5,"ask":true})
    );
    let fresh = local_company(&updated, None).unwrap();
    assert_eq!(fresh["siteMode"], "auto");
    assert_eq!(fresh["width"], 2);
    assert_eq!(fresh["offset"], 1);
    assert!(local_company(&updated, Some("{")).is_err());
}

pub fn save_company_data(draft: &Value, rules: &Value) -> Result<(), String> {
    let portable = crate::master::portable_for_save()?;
    if portable && !cfg!(all(windows, not(test))) {
        crate::master::save(&[("rules", rules)])?;
        return Ok(());
    }
    let _guard = storage::lock(Entry::Company)?;
    let data = if portable {
        local_company(draft, storage::read(Entry::Company)?.as_deref())?.to_string()
    } else {
        draft.to_string()
    };
    if data.contains('\0') || data.encode_utf16().count() >= 512 * 1024 {
        return Err("Profil d’organisation invalide ou trop volumineux.".into());
    }
    if portable {
        crate::master::save(&[("rules", rules)])?;
    }
    storage::write(Entry::Company, &data).map_err(|error| {
        if portable {
            format!("Règles de site enregistrées dans WAPTEXT-Master.json. Échec de l’enregistrement du profil Windows. {error}")
        } else {
            error
        }
    })
}

fn valid(text: &str, max: usize) -> bool {
    text.encode_utf16().count() <= max && !text.chars().any(|c| c < ' ')
}

fn view_list(v: &Value) -> Result<Vec<Value>, String> {
    let list = v
        .as_array()
        .filter(|v| v.len() <= 20)
        .ok_or("Nombre de favoris invalide.")?;
    list.iter()
        .map(|view| {
            let mut out = json!({});
            for k in ["title", "query", "site", "version", "status", "scope"] {
                let item = match &view[k] {
                    Value::Null => "",
                    Value::String(s) if valid(s, 256) => s,
                    _ => return Err("Critère de vue invalide.".into()),
                };
                out[k] = Value::from(item);
            }
            let days = view["days"]
                .as_u64()
                .or_else(|| view["days"].as_str()?.parse().ok())
                .filter(|n| (1..=3650).contains(n))
                .ok_or("Vue invalide.")?;
            if out["title"].as_str().unwrap_or("").trim().is_empty() {
                return Err("Vue invalide.".into());
            }
            out["days"] = Value::from(days);
            Ok(out)
        })
        .collect()
}

fn identity(owner: &Value) -> Result<(&str, &str), String> {
    let user = owner["user"]
        .as_str()
        .filter(|s| valid(s, 255) && !s.trim().is_empty())
        .ok_or(INVALID_PROFILE)?;
    let server = owner["server"]
        .as_str()
        .filter(|s| valid(s, 2048) && !s.contains(['@', '?', '#', '\\', ' ']))
        .ok_or(INVALID_PROFILE)?;
    let uri = server
        .parse::<ureq::http::Uri>()
        .map_err(|_| INVALID_PROFILE)?;
    if uri.scheme_str() != Some("https") || !uri.host().is_some_and(|s| !s.is_empty()) {
        return Err(INVALID_PROFILE.into());
    }
    Ok((server, user))
}

fn pin(item: &Value, owner: Option<(&str, &str)>) -> Data {
    let keys = item.as_object().ok_or("Graphique invalide.")?;
    if !keys.keys().all(|k| {
        matches!(
            k.as_str(),
            "id" | "title"
                | "server"
                | "user"
                | "config"
                | "section"
                | "size"
                | "summary"
                | "param"
        )
    }) {
        return Err("Champ de graphique inattendu.".into());
    }
    let id = item["id"]
        .as_str()
        .ok_or("Identifiant de widget manquant.")?;
    // Les identifiants historiques numériques restent exclusivement réservés à Reporting.
    // Les autres sources ont chacune 40 emplacements dans le profil.
    let mut param = None;
    let invalid = "Source ou référence du graphique invalide.";
    if let Some((kind, slot)) = id.split_once('-') {
        if !matches!(kind, "hosts" | "catalog" | "package" | "host")
            || slot.starts_with('0')
            || !slot.bytes().all(|b| b.is_ascii_digit())
            || !matches!(slot.parse::<u8>(), Ok(1..=40))
        {
            return Err(invalid.into());
        }
        if matches!(kind, "package" | "host") {
            let value = item["param"].as_str().ok_or(invalid)?;
            let symbols = if kind == "package" { "_.+-" } else { "._:-" };
            if value.len() > 192
                || !value
                    .as_bytes()
                    .first()
                    .is_some_and(u8::is_ascii_alphanumeric)
                || !value
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || symbols.contains(c))
            {
                return Err(invalid.into());
            }
            param = Some(value);
        }
    } else if !(1..=9).contains(&id.len())
        || id.starts_with('0')
        || !id.bytes().all(|b| b.is_ascii_digit())
    {
        return Err("Numéro de rapport invalide.".into());
    }
    if param.is_none() && item.get("param").is_some() {
        return Err(invalid.into());
    }
    let title = item["title"]
        .as_str()
        .filter(|s| valid(s, 256) && !s.trim().is_empty())
        .ok_or("Titre de graphique invalide.")?
        .trim();
    let (server, user) = match owner {
        Some(pair) => pair,
        None => identity(item)?,
    };
    if item.get("server").is_some_and(|s| s != server)
        || item.get("user").is_some_and(|s| s != user)
    {
        return Err("Ce graphique appartient à un autre profil WAPT.".into());
    }
    let config = &item["config"];
    if config.as_object().map(|m| m.len()) != Some(6) {
        return Err(INVALID_CONFIG.into());
    }
    let option = |key: &str| {
        config[key]
            .as_str()
            .filter(|s| valid(s, 256))
            .ok_or("Option de graphique invalide.")
    };
    let kind = option("type")?;
    let group = option("group")?;
    let period = option("period")?;
    let metric = option("metric")?;
    let value = option("value")?;
    let limit = config["limit"]
        .as_u64()
        .filter(|n| (1..=10_000).contains(n))
        .ok_or(INVALID_CONFIG)?;
    if !matches!(kind, "pie" | "bar" | "line")
        || !matches!(period, "value" | "day" | "month" | "year")
        || !matches!(metric, "count" | "sum" | "avg")
        || group.trim().is_empty()
        || (metric != "count" && value.trim().is_empty())
    {
        return Err(INVALID_CONFIG.into());
    }
    let mut entry = json!({"server":server,"user":user,"id":id,"title":title,"config":{
        "type":kind,"group":group,"period":period,"metric":metric,"value":value,"limit":limit
    }});
    if let Some(value) = param {
        entry["param"] = json!(value);
    }
    // Une ancienne fiche, sans disposition, reste lisible et inchangée.
    if let Some(size) = item.get("size") {
        if !matches!(size.as_str(), Some("compact" | "normal" | "wide")) {
            return Err("Largeur du widget invalide.".into());
        }
        entry["size"] = size.clone();
    }
    if let Some(section) = item.get("section") {
        let name = section
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty() && valid(s, 160))
            .ok_or("Section de widget invalide.")?;
        entry["section"] = json!(name);
    }
    if let Some(summary) = item.get("summary") {
        entry["summary"] = json!(summary.as_bool().ok_or("Mode de widget invalide.")?);
    }
    Ok(entry)
}

fn pin_list(v: &Value, owner: Option<(&str, &str)>) -> Result<Vec<Value>, String> {
    let list = v
        .as_array()
        .filter(|items| items.len() <= 40)
        .ok_or(TOO_MANY)?;
    list.iter().map(|p| pin(p, owner)).collect()
}

fn decode(entry: Entry, text: Option<String>) -> Result<Vec<Value>, String> {
    let Some(text) = text.filter(|s| !s.is_empty()) else {
        if matches!(entry, Entry::Views) {
            return Ok(crate::master::views());
        }
        return Ok(Vec::new());
    };
    let value: Value = serde_json::from_str(&text).map_err(|_| CORRUPT)?;
    match entry {
        Entry::Pins => pin_list(&value["pins"], None).map_err(|_| CORRUPT.into()),
        Entry::Views if vues::inherited(&value) => Ok(crate::master::views()),
        Entry::Views => view_list(&value["views"]),
        #[cfg(any(windows, test))]
        Entry::Generator | Entry::Keep | Entry::Summaries => Err(CORRUPT.into()),
        #[cfg(windows)]
        Entry::Fenetres => Err(CORRUPT.into()),
        Entry::Style
        | Entry::Sites
        | Entry::Company
        | Entry::Campaign
        | Entry::Directory
        | Entry::Sends
        | Entry::Interventions
        | Entry::News
        | Entry::Supervision => Err(CORRUPT.into()),
    }
}

fn merge(mut previous: Vec<Value>, requested: Vec<Value>, (server, user): (&str, &str)) -> Data {
    previous.retain(|p| p["server"] != server || p["user"] != user);
    if previous.len() + requested.len() > 40 {
        return Err(TOO_MANY.into());
    }
    previous.extend(requested);
    Ok(json!({"pins":previous}))
}

/// Fonctions livrées éteintes, dont la vue sur un deuxième écran.
/// Le technicien les allume lui-même. `features.js` porte la même liste.
pub(crate) const OPTIONAL: [&str; 5] = ["cachePurge", "removeHost", "cancelTask", "secondWindow", "adCopyManagers"];
/// Fonctions coupées : celles que le technicien a éteintes, et celles livrées éteintes
/// qu’il n’a pas allumées.
pub(crate) fn switched_off(style: &Value) -> Value {
    let on = |id: &str| style["enabled"].as_array().is_some_and(|ids| ids.iter().any(|k| k == id));
    let mut off = style["disabled"].as_array().cloned().unwrap_or_default();
    off.extend(OPTIONAL.iter().filter(|id| !on(id)).map(|id| json!(id)));
    json!(off)
}
/// Ce qu’une fonction coupée emporte avec elle. `features.js` porte la même table, un essai les compare.
#[rustfmt::skip]
pub(crate) const PARENTS: &[(&str, &[&str])] = &[
    ("workspace", &["tiling"]),
    ("quick", &["quickAccounts", "quickVerbs", "quickRecent"]),
    ("Parc", &["steps", "moves", "chartCheck", "chartPicks", "chartCopy"]),
    ("Supervision", &["editBoard", "inspect", "slides", "taskThresholds", "summaries", "boardFiles", "boardVersions", "slideAnon", "sinceYesterday"]),
    ("Postes", &["tableLayout", "tableCopy", "hostViews", "hostFollow", "hostFavorites", "hostTree", "hostPreview", "hostPrivacy", "recheck"]),
    ("Terrain", &["map", "siteCauses", "siteTouches"]),
    ("map", &["mapOnline"]),
    ("Ping", &["pingBatch"]),
    ("Lots", &["waves", "signalLot"]),
    ("deploiement", &["send", "campaign"]),
    ("send", &["deploy.install", "deploy.remove", "deploy.auditPackage", "deploy.audit", "deploy.update", "deploy.upgrade"]),
    ("Operations", &["operationJournal"]),
    ("wads", &["imageWrite"]),
    ("Analyse", &["analyses"]),
    ("Applications", &["fleetSoftware", "softwareRules", "fleetUpdate", "fleetAudit"]),
    ("Requetes", &["charts"]),
    ("Console", &["consoleHistory"]),
    ("Accueil", &["relations", "agentUsers"]),
    ("updates", &["wuaScan"]),
    ("wakeInfo", &["wake"]),
    ("Reboot", &["restart", "planRestart"]),
    ("Service", &["startService", "restartService", "queueCheck", "schedule"]),
    ("Cache", &["openCache", "cachePurge"]),
    ("Journaux", &["openLogs"]),
    ("Laps", &["copyLaps"]),
    ("Ou", &["move"]),
    ("Renommer", &["rename"]),
    ("Toolbox", &["services", "sessionActions", "series", "trust", "localAdmins", "appliedPolicies", "quickCheck", "protection", "oldProfiles", "bitlocker", "crashes", "remoteDesktop", "wake", "wuaScan", "removeHost"]),
    ("services", &["serviceChange"]),
    ("sessions", &["sessionActions"]),
    ("appliedPolicies", &["policyRefresh"]),
    ("Annuaire", &["quickAccounts", "ldapSearch", "adSelection", "adRetire", "adMembershipBatch", "adSelectionSummary", "adSeries", "adColumns", "adSummary", "lastLogons", "adDesk", "adBuilder", "adRights", "directoryEdit", "adFieldRead", "adGestures", "accountDisable", "accountExpiry", "accountForceChange", "ouCreate", "ouDelete", "adDelegation", "adHealth", "adAttributes", "adGaps", "adReport", "groupMove", "accountHarden", "accountEnforceExpiry", "userMove", "adPolicy", "groupCreate", "groupDelete", "groupAdd", "groupRemove", "passwordChange", "passwordReset", "nestedGroups", "lockouts", "objectHistory", "adPerformance", "records", "enableAccount", "unlockAccount", "adRecycle", "adUnitPolicy", "adTeam", "adChanges", "adHygiene", "accountCreate"]),
    ("adRecycle", &["recycleRestore"]),
    ("adDelegation", &["adGroupUse"]),
    ("adHygiene", &["adAccountReview"]),
    ("slides", &["slidePages"]),
    ("adSelection", &["adSeries", "adPaste"]),
    ("nestedGroups", &["groupAlign", "accountDeparture"]),
    ("adTeam", &["accountDeparture", "adCopyManagers"]),
    ("adRetire", &["leafDelete"]),
    ("adHealth", &["adHealthLive"]),
    ("records", &["adReview", "adUndo"]),
    ("directoryEdit", &["technicalEdit"]),
    ("adReport", &["adSelectionSummary"]),
    ("privileges", &["adDelegation"]),
    ("adDesk", &["adIndex", "adCensus", "adMigration", "adShare", "adCollect", "adAssignments", "adTicket", "adProcedures", "adLibrary", "adSupervision", "adProbes", "adMaintenance", "adDefault"]),
    ("adTicket", &["adSelectionSummary"]),
    ("adProbes", &["adSelectionSummary"]),
    ("adIndex", &["adCensus", "adMigration", "adCopyManagers"]),
    ("adLibrary", &["adShare"]),
    ("ldapSearch", &["adLibrary", "adSupervision"]),
    ("Serveur", &["serverCards"]),
    ("acl", &["aclWrite", "waptRoles"]),
    ("Depot", &["build", "upload"]),
    ("Compte", &["profiles"]),
    ("Pack", &["masterCompare", "masterCopies"]),
    ("Lieux", &["siteImport", "placeFilters", "placeChecks", "siteExport", "removeSite", "geo"]),
    ("Menu", &["menuWrite", "menuRestore"]),
];
/// Une fonction est coupée par sa propre case ou par une fonction dont elle dépend.
pub(crate) fn cut(off: &Value, id: &str) -> bool {
    off.as_array().is_some_and(|ids| ids.iter().any(|k| k == id))
        || PARENTS.iter().any(|(parent, list)| list.contains(&id) && cut(off, parent))
}
fn check_switches(value: &Value) -> Result<(), String> {
    const BAD: &str = "Liste des fonctionnalités désactivées invalide.";
    let ids = value.as_array().filter(|v| v.len() <= 512).ok_or(BAD)?;
    let mut seen = std::collections::BTreeSet::new();
    for id in ids {
        let id = id.as_str().ok_or(BAD)?;
        if !(1..=80).contains(&id.len())
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            || !seen.insert(id)
        {
            return Err(BAD.into());
        }
    }
    Ok(())
}

// Préférences visuelles uniquement. Aucune valeur d'inventaire dans le registre.
/// Options d’affichage de cette version. Une option absente d’ici est toujours refusée par `style`.
const OPTIONS: [&str; 18] = [
    "theme", "pane", "charts", "disabled", "readOnly", "mask", "tables", "density", "text", "contrast",
    "palette", "enabled", "cacheLimit", "software", "thresholds",
    "campaignModels", "packageProfiles", "desk",
];
/// Options qu’une version plus récente a laissées dans le fichier maître. Il les garde, cette version
/// les ignore : un réglage nouveau ne doit pas faire refuser les lieux, les règles et les tableaux.
pub(crate) fn newer(style: &Value) -> Vec<String> {
    let option = |k: &&String| {
        !OPTIONS.contains(&k.as_str())
            && (1..=40).contains(&k.len())
            && k.bytes().all(|b| b.is_ascii_alphanumeric())
    };
    let keys = style.as_object().map(|o| o.keys().filter(option).take(32).cloned());
    keys.map(Iterator::collect).unwrap_or_default()
}
fn style(current: &Value, patch: &Value) -> Data {
    let obj = patch.as_object().ok_or("Options d’affichage invalides.")?;
    let mut out = current.clone();
    for (key, value) in obj {
        match key.as_str() {
            key if !OPTIONS.contains(&key) => return Err("Options d’affichage invalides.".into()),
            "theme" if matches!(value.as_str(), Some("system" | "light" | "dark")) => {}
            "pane"
                if matches!(
                    value.as_str(),
                    Some("none" | "charts" | "priority" | "changes")
                ) => {}
            "readOnly" if value.is_boolean() => {}
            // Minutes sans activité avant de couvrir l’écran. 0 coupe le délai.
            "mask" if matches!(value.as_u64(), Some(0 | 5 | 10 | 15 | 30)) => {}
            // Une version antérieure ne connaît pas `enabled`. Un nom inconnu n’allume rien.
            "disabled" | "enabled" => check_switches(value)?,
            // Volume du cache WAPT au-delà duquel il est « à vérifier », en Gio.
            "cacheLimit" if matches!(value.as_u64(), Some(1 | 2 | 5 | 10 | 20)) => {}
            "charts" => {
                let rows = value
                    .as_array()
                    .filter(|v| !v.is_empty() && v.len() <= 14)
                    .ok_or("Sélectionnez un à quatorze indicateurs.")?;
                let mut keys = std::collections::BTreeSet::new();
                for row in rows {
                    let Some(id) = row["id"].as_str() else {
                        return Err(INVALID_PROFILE.into());
                    };
                    let kind = row["type"].as_str();
                    if !keys.insert(id)
                        || row.as_object().map(|o| o.len()) != Some(2)
                        || !(match id {
                            "history" => kind == Some("line"),
                            "status" | "reach" | "agent" | "os" | "site" | "age" | "audit"
                            | "rawSite" | "serviceCode" | "siteOrigin" | "siteIssue" | "model"
                            | "ou" => matches!(kind, Some("bar" | "ring" | "column")),
                            _ => false,
                        })
                    {
                        return Err(INVALID_PROFILE.into());
                    }
                }
            }
            "tables" => tables::check(value)?,
            "desk" => bureau::check(value)?,
            // Logiciels attendus et interdits : une liste à relire, jamais une demande.
            "software" => logiciels::check(value)?,
            // Ils préremplissent un écran. Rien ne part de leur enregistrement.
            "campaignModels" | "packageProfiles" => modeles::check(key, value)?,
            "thresholds" => seuils::check(value)?,
            key if tables::comfort(key, value) => {}
            _ => return Err("Options d’affichage invalides.".into()),
        }
        out[key] = value.clone();
    }
    Ok(out)
}
/// Taille du texte en pour cent, si elle fait partie des choix proposés.
#[cfg(any(windows, test))]
pub(crate) fn text_size(value: &Value) -> Option<u64> {
    value.as_u64().filter(|_| tables::comfort("text", value))
}
pub(crate) fn appearance() -> Value {
    let default = crate::master::appearance();
    if crate::master::writable() {
        return default;
    }
    storage::read(Entry::Style)
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| style(&default, &v).ok())
        .unwrap_or(default)
}
/// D’où viennent les cases et les seuils affichés, pour le dire dans Réglages.
pub(crate) fn origin(key: &str) -> &'static str {
    let stored = || storage::read(Entry::Style).ok().flatten().and_then(|s| serde_json::from_str::<Value>(&s).ok());
    if crate::master::refused() {
        "refused"
    } else if crate::master::writable() {
        "portable"
    } else if stored().is_some_and(|v| v.get(key).is_some()) {
        "profile"
    } else if crate::master::appearance().get(key).is_some() {
        "model"
    } else {
        "default"
    }
}
/// La 3.5-24 refuse toute option inconnue. Au repos, la lecture seule, le masquage, la palette, le confort
/// de lecture et les options des outils ne s’écrivent donc pas, sauf pour contredire le modèle.
pub(crate) fn settle(model: &Value, style: &mut Value) {
    let Some(map) = style.as_object_mut() else {
        return;
    };
    for (key, rest) in [
        ("readOnly", json!(false)),
        ("mask", json!(0)),
        ("density", json!("comfort")),
        ("text", json!(100)),
        ("contrast", json!("normal")),
        ("enabled", json!([])),
        ("cacheLimit", json!(5)),
        ("palette", json!("standard")),
        ("software", json!([])),
        ("campaignModels", json!([])),
        ("packageProfiles", json!([])),
        ("desk", json!([null, null, null])),
        ("thresholds", json!({})),
    ] {
        if map.get(key) == Some(&rest) && model.get(key).is_none_or(|v| *v == rest) {
            map.remove(key);
        }
    }
}
pub fn save_style(request: &Value) -> Data {
    if request["style"].get("desk").is_some() && cut(&switched_off(&appearance()), "workspace") {
        return Err("Le bureau est désactivé dans ce profil.".into());
    }
    // La lecture seule a sa propre demande. Un réglage d’affichage ne la lève pas.
    if request["style"].get("readOnly").is_some() {
        return Err("Options d’affichage invalides.".into());
    }
    store_style(&request["style"])
}
pub fn save_read_only(on: bool) -> Data {
    store_style(&json!({"readOnly":on}))
}
fn store_style(patch: &Value) -> Data {
    let model = crate::master::appearance();
    if crate::master::portable_for_save()? {
        let value = style(&model, patch)?;
        crate::master::save(&[("style", &value)])?;
        let mut out = json!({"style":value});
        // Une copie manquée n’arrête pas l’enregistrement. Elle se dit à côté.
        if let Some(note) = crate::master::copy_warning() {
            out["message"] = json!(note);
        }
        return Ok(out);
    }
    let _guard = storage::lock(Entry::Style)?;
    let value = style(&appearance(), patch)?;
    let mut kept = value.clone();
    settle(&model, &mut kept);
    storage::write(Entry::Style, &kept.to_string())?;
    Ok(json!({"style":value}))
}
#[cfg(test)]
#[test]
fn preferences_strictes_et_independantes() {
    let empty = json!({});
    let settings=style(&empty,&json!({"theme":"dark","pane":"charts","charts":[{"id":"status","type":"ring"},{"id":"history","type":"line"}]})).unwrap();
    let new = style(&settings, &json!({"theme":"light"})).unwrap();
    assert_eq!(new["pane"], "charts");
    assert_eq!(new["charts"], settings["charts"]);
    for invalid in [
        json!({"login":"x"}),
        json!({"theme":"none"}),
        json!({"charts":[]}),
        json!({"charts":[{"id":"age","type":"bar","secret":1}]}),
        json!({"charts":[{"id":"history","type":"ring"}]}),
        json!({"charts":[{"id":"os","type":"ring"},{"id":"os","type":"bar"}]}),
    ] {
        assert!(style(&settings, &invalid).is_err())
    }
    // Changer de thème garde les colonnes, et enregistrer des colonnes garde le thème.
    let columns = json!({"machine":{"hidden":["model"],"size":0}});
    let next = style(&new, &json!({"tables":columns,"density":"compact","text":130})).unwrap();
    assert_eq!((&next["theme"], &next["text"]), (&json!("light"), &json!(130)));
    assert_eq!(style(&next, &json!({"theme":"dark"})).unwrap()["tables"], columns);
    assert!(style(&next, &json!({"tables":{"machine":{"rows":[]}}})).is_err());
    assert!(style(&next, &json!({"density":"petite"})).is_err());
}

#[cfg(test)]
#[test]
fn lecture_seule_et_delai_ont_des_valeurs_fermees() {
    let base = json!({"theme":"light","pane":"none"});
    for (key, valid, invalid) in [
        (
            "readOnly",
            vec![json!(true), json!(false)],
            vec![json!(1), json!("true"), json!(null)],
        ),
        (
            "mask",
            vec![json!(0), json!(5), json!(10), json!(15), json!(30)],
            vec![json!(1), json!(60), json!(-5), json!(5.5), json!("5"), json!(null)],
        ),
    ] {
        for value in valid {
            assert_eq!(style(&base, &json!({key:value})).unwrap()[key], value);
        }
        for value in invalid {
            assert!(style(&base, &json!({key:value})).is_err(), "{key} {value}");
        }
    }
    // Au repos, rien ne s’écrit. Un modèle qui dit le contraire est contredit.
    let rest = json!({"theme":"light","pane":"none","readOnly":false,"mask":0,"palette":"standard"});
    for (model, kept) in [
        (Value::Null, base.clone()),
        (json!({"readOnly":false,"mask":0}), base.clone()),
        (json!({"readOnly":true,"mask":10,"palette":"distinct"}), rest.clone()),
    ] {
        let mut value = rest.clone();
        settle(&model, &mut value);
        assert_eq!(value, kept, "{model}");
    }
    let mut comfort = json!({"pane":"none","density":"comfort","text":100,"contrast":"normal"});
    let origin = comfort.clone();
    settle(&json!({"density":"dense","text":130,"contrast":"high"}), &mut comfort);
    assert_eq!(comfort, origin);
    settle(&json!({"text":100}), &mut comfort);
    assert_eq!(comfort, json!({"pane":"none"}));
    let active = json!({"theme":"light","pane":"none","readOnly":true,"mask":5,"palette":"distinct","density":"dense","text":115,"contrast":"high"});
    let mut value = active.clone();
    settle(&Value::Null, &mut value);
    assert_eq!(value, active);
    assert!(save_style(&json!({"style":{"readOnly":false}}))
        .unwrap_err()
        .contains("invalides"));
}

#[cfg(test)]
#[test]
fn feature_ids_are_optional_bounded_and_preserved_by_style_patches() {
    let legacy = json!({"theme":"light","pane":"none"});
    assert_eq!(style(&legacy, &json!({})).unwrap(), legacy);
    let mut ids = (0..511)
        .map(|i| format!("Group.{i}_page-A"))
        .collect::<Vec<_>>();
    ids.push("x".repeat(80));
    let disabled = json!({"disabled":ids});
    let current = style(&legacy, &disabled).unwrap();
    let update = style(&current, &json!({"theme":"dark","pane":"changes"})).unwrap();
    assert_eq!(update["disabled"], disabled["disabled"]);
    assert_eq!(
        style(&update, &json!({"disabled":[]})).unwrap()["disabled"],
        json!([])
    );
    ids.push("extra".into());
    for invalid in [
        json!(ids),
        json!(null),
        json!("feature"),
        json!({}),
        json!([false]),
        json!([null]),
        json!([0]),
        json!([{}]),
        json!([[]]),
        json!([""]),
        json!(["x".repeat(81)]),
        json!(["a", "a"]),
        json!([" espace"]),
        json!(["é"]),
        json!(["a/b"]),
        json!(["a\nb"]),
    ] {
        assert!(style(&legacy, &json!({"disabled":invalid})).is_err());
        assert!(style(&legacy, &json!({"enabled":invalid})).is_err());
    }
}
#[cfg(test)]
#[test]
fn une_fonction_qui_efface_reste_eteinte_tant_qu_elle_n_est_pas_allumee() {
    let off = |style: Value| {
        let list = switched_off(&style);
        list.as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_owned()).collect::<Vec<_>>()
    };
    // Réglage absent, vide, ancien ou illisible : rien ne s’allume.
    for style in [json!(null), json!({}), json!({"disabled":[]}), json!({"enabled":"removeHost"}), json!({"enabled":[]}), json!({"enabled":["RemoveHost", "autre"]})] {
        assert_eq!(off(style.clone()), OPTIONAL, "{style}");
    }
    assert_eq!(off(json!({"disabled":["Ping"],"enabled":["cachePurge"]})), ["Ping", "removeHost", "cancelTask", "secondWindow", "adCopyManagers"]);
    assert!(off(json!({"enabled":OPTIONAL})).is_empty());
    // Éteindre l’emporte sur allumer.
    assert_eq!(off(json!({"disabled":["removeHost"],"enabled":OPTIONAL})), ["removeHost"]);
    // Au repos, rien ne s’écrit : une version antérieure relit encore ces préférences.
    let mut rest = json!({"theme":"dark","enabled":[],"cacheLimit":5});
    settle(&Value::Null, &mut rest);
    assert_eq!(rest, json!({"theme":"dark"}));
    let mut kept = json!({"theme":"dark","enabled":["cachePurge"],"cacheLimit":10});
    settle(&Value::Null, &mut kept);
    assert_eq!(kept, json!({"theme":"dark","enabled":["cachePurge"],"cacheLimit":10}));
    for bad in [json!(0), json!(3), json!("5"), json!(5.5), json!(null)] {
        assert!(style(&json!({}), &json!({"cacheLimit":bad})).is_err(), "{bad}");
    }
}

fn portable_pins() -> Option<Value> {
    let source = crate::master::widget_source()?;
    crate::settings::pack::portable_defaults(&source).map(|p| p["pins"].clone())
}

pub fn init() -> Value {
    if crate::master::writable() {
        return json!({
            "pins": [],
            "portablePins": portable_pins(),
            "views": crate::master::views(),
            "hostViews": vues::load(),
            "style": crate::master::appearance(),
            "portableSave": true,
        });
    }
    let read = |entry| {
        storage::read(entry)
            .and_then(|s| decode(entry, s))
            .unwrap_or_default()
    };
    json!({"pins":read(Entry::Pins),"portablePins":portable_pins(),"views":read(Entry::Views),"hostViews":vues::load(),"style":appearance(),"portableSave":false})
}

pub fn save_pins(v: &Value, identity_value: &Value) -> Data {
    let owner = identity(identity_value).map_err(|_| "Session WAPT non ouverte.")?;
    let requested = pin_list(&v["pins"], Some(owner))?;
    if crate::master::portable_for_save()? {
        if !requested
            .iter()
            .all(|p| crate::settings::is_portable_pin(p, Some(identity_value)))
        {
            return Err("En mode portable, les widgets liés à un poste précis ou à une colonne locale ne peuvent pas être enregistrés dans WAPTEXT-Master.json.".into());
        }
        let projected = crate::settings::transfer(
            &json!({"pins":requested}),
            Some(identity_value),
            false,
            false,
            true,
        );
        crate::master::save(&[("pins", &projected["widgets"])])?;
        let portable = portable_pins()
            .and_then(|p| p.as_array().cloned())
            .unwrap_or_default();
        let mut pins = portable.clone();
        for item in &mut pins {
            item["server"] = json!(owner.0);
            item["user"] = json!(owner.1);
        }
        return Ok(json!({
            "pins": pins,
            "portablePins": portable,
            "message": "Widgets enregistrés dans WAPTEXT-Master.json."
        }));
    }
    let _guard = storage::lock(Entry::Pins)?;
    // Relire sous verrou avant la fusion pour préserver les graphes des
    // autres comptes, même s’ils ont été modifiés dans une seconde fenêtre.
    let previous = decode(Entry::Pins, storage::read(Entry::Pins)?)?;
    let mut result = merge(previous, requested, owner)?;
    storage::write(Entry::Pins, &result.to_string())?;
    result["message"] = Value::from("Graphiques enregistrés dans le profil Windows.");
    Ok(result)
}

pub fn save_views(v: &Value) -> Data {
    if let Some(change) = v.get("postes") {
        return vues::save(change);
    }
    let views = view_list(&v["views"])?;
    if crate::master::portable_for_save()? {
        if !views.iter().all(crate::settings::is_portable_view) {
            return Err("En mode portable, seuls les filtres par état, portée, délai et version numérique sont enregistrés dans WAPTEXT-Master.json.".into());
        }
        let projected =
            crate::settings::transfer(&json!({"views":views}), None, false, true, false);
        crate::master::save(&[("views", &projected["filters"])])?;
        return Ok(json!({
            "views": crate::master::views(),
            "message": "Filtres enregistrés dans WAPTEXT-Master.json."
        }));
    }
    let _guard = storage::lock(Entry::Views)?;
    let text = vues::beside(storage::read(Entry::Views)?.as_deref(), &json!(views));
    storage::write(Entry::Views, &text.to_string())?;
    Ok(json!({"views":views,"message":"Filtres enregistrés dans le profil Windows."}))
}

// Accès groupé aux trois préférences d’affichage. Le sélecteur de fichiers
// et la phase d’aperçu ne détiennent jamais les verrous du registre.
const STALE_SETTINGS: &str =
    "Les réglages ont changé dans une autre fenêtre. Recommencez depuis un nouvel aperçu.";
const PROFILE_ENTRIES: [Entry; 3] = [Entry::Style, Entry::Views, Entry::Pins];

pub(crate) fn check_display(owner: Option<&Value>, value: &Value) -> Data {
    let style = style(&json!({"theme":"system","pane":"none"}), &value["style"])?;
    let views = view_list(&value["views"])?;
    let pins = if let Some(owner) = owner {
        let pair = identity(owner)?;
        let mut pins = pin_list(&value["pins"], Some(pair))?;
        for item in &mut pins {
            if let Some(map) = item.as_object_mut() {
                map.remove("user");
                map.remove("server");
            }
        }
        pins
    } else if value["pins"] == json!([]) {
        vec![]
    } else {
        return Err("Connectez-vous à WAPT pour traiter les widgets.".into());
    };
    Ok(json!({"style":style,"views":views,"pins":pins}))
}

fn read_locked(owner: Option<&Value>) -> Result<(Value, Vec<Value>, Vec<String>), String> {
    let mut previous = Vec::new();
    for (i, key) in PROFILE_ENTRIES.iter().enumerate() {
        previous.push(if i == 2 && owner.is_none() {
            String::new()
        } else {
            storage::read(*key)?.unwrap_or_default()
        });
    }
    let mut style = crate::master::appearance();
    if !previous[0].is_empty() {
        let mut stored = serde_json::from_str(&previous[0]).map_err(|_| REG_ERROR)?;
        crate::settings::preserve_switches(&style, &mut stored);
        style = stored;
    }
    let views = decode(Entry::Views, Some(previous[1].clone()))?;
    let all = decode(Entry::Pins, Some(previous[2].clone()))?;
    let selected = if let Some(owner) = owner {
        let (server, user) = identity(owner)?;
        all.iter()
            .filter(|p| p["server"] == server && p["user"] == user)
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let mut profile = check_display(owner, &json!({"style":style,"views":views,"pins":selected}))?;
    if owner.is_some() && previous[2].is_empty() {
        if let Some(pins) = portable_pins() {
            profile["pins"] = pins
        }
    }
    Ok((profile, all, previous))
}

pub(crate) fn read_display(owner: Option<&Value>) -> Data {
    if crate::master::writable() {
        let pins = if owner.is_some() {
            portable_pins().unwrap_or_else(|| json!([]))
        } else {
            json!([])
        };
        return check_display(
            owner,
            &json!({
                "style": crate::master::appearance(),
                "views": crate::master::views(),
                "pins": pins,
            }),
        );
    }
    #[cfg(all(windows, not(test)))]
    let _locks = profile_locks()?;
    read_locked(owner).map(|(data, _, _)| data)
}

#[cfg(all(windows, not(test)))]
fn profile_locks() -> Result<Vec<storage::Guard>, String> {
    PROFILE_ENTRIES.into_iter().map(storage::lock).collect()
}

fn write_with_rollback(
    old: &[String],
    changes: &[(usize, String)],
    mut write: impl FnMut(Entry, &str) -> Result<(), String>,
) -> Result<(), String> {
    for (i, (index, next)) in changes.iter().enumerate() {
        if let Err(error) = write(PROFILE_ENTRIES[*index], next) {
            let mut failed = false;
            for (k, _) in changes[..i].iter().rev() {
                failed |= write(PROFILE_ENTRIES[*k], &old[*k]).is_err();
            }
            if failed {
                return Err("Restauration incomplète après une erreur du registre. Contrôlez les réglages avant de continuer.".into());
            }
            return Err(error);
        }
    }
    Ok(())
}

pub(crate) fn replace_display(
    owner: Option<&Value>,
    before: &Value,
    next: &Value,
) -> Result<(), String> {
    let checked = check_display(owner, next)?;
    if crate::master::portable_for_save()? {
        let fresh = read_display(owner)?;
        if &fresh != before {
            return Err(STALE_SETTINGS.into());
        }
        if !checked["views"]
            .as_array()
            .is_some_and(|v| v.iter().all(crate::settings::is_portable_view))
        {
            return Err("Filtres non transférables en mode portable.".into());
        }
        if owner.is_some()
            && !checked["pins"]
                .as_array()
                .is_some_and(|p| p.iter().all(|x| crate::settings::is_portable_pin(x, owner)))
        {
            return Err("Widgets non transférables en mode portable.".into());
        }
        let projected = crate::settings::transfer(&checked, owner, true, true, owner.is_some());
        let mut changes = Vec::new();
        if fresh["style"] != checked["style"] {
            changes.push(("style", &projected["display"]));
        }
        if fresh["views"] != checked["views"] {
            changes.push(("views", &projected["filters"]));
        }
        if owner.is_some() && fresh["pins"] != checked["pins"] {
            changes.push(("pins", &projected["widgets"]));
        }
        if !changes.is_empty() {
            crate::master::save(&changes)?;
        }
        return Ok(());
    }
    #[cfg(all(windows, not(test)))]
    let _locks = profile_locks()?;
    let (fresh, all, old) = read_locked(owner)?;
    if &fresh != before {
        return Err(STALE_SETTINGS.into());
    }
    let mut changes = Vec::new();
    if fresh["style"] != checked["style"] {
        changes.push((0, checked["style"].to_string()))
    }
    if fresh["views"] != checked["views"] {
        changes.push((1, vues::beside(Some(&old[1]), &checked["views"]).to_string()))
    }
    if fresh["pins"] != checked["pins"] {
        let pair = identity(owner.ok_or(INVALID_PROFILE)?)?;
        let requested = pin_list(&checked["pins"], Some(pair))?;
        changes.push((2, merge(all, requested, pair)?.to_string()))
    }
    write_with_rollback(&old, &changes, storage::write)
}

#[cfg(test)]
#[test]
fn retour_arriere_apres_refus_registre() {
    let mut calls = Vec::new();
    let previous = [
        "ancien thème".into(),
        "anciens filtres".into(),
        "anciens widgets".into(),
    ];
    let writes = [
        (0, "thème".into()),
        (1, "filtres".into()),
        (2, "widgets".into()),
    ];
    let result = write_with_rollback(&previous, &writes, |_, s| {
        calls.push(s.to_string());
        if s == "widgets" {
            Err("refus".into())
        } else {
            Ok(())
        }
    });
    assert_eq!(result.unwrap_err(), "refus");
    assert_eq!(
        calls,
        [
            "thème",
            "filtres",
            "widgets",
            "anciens filtres",
            "ancien thème"
        ]
    );
}

#[cfg(all(windows, not(test)))]
mod storage {
    use super::*;
    use windows::core::{w, PCWSTR};
    use windows::Win32::{
        Foundation::{
            CloseHandle, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, HANDLE, WAIT_ABANDONED,
            WAIT_OBJECT_0,
        },
        System::{
            Registry::*,
            Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject},
        },
    };
    const BASE: PCWSTR = w!("Software\\DEMO00\\WaptExternalTools");
    const MAX_BYTES: usize = 1024 * 1024;
    fn name(e: Entry) -> PCWSTR {
        match e {
            Entry::Pins => w!("Pins"),
            Entry::Views => w!("Views"),
            Entry::Style => w!("Display"),
            Entry::Sites => w!("Sites"),
            Entry::Company => w!("Company"),
            Entry::Campaign => w!("CampaignReceipts"),
            Entry::Directory => w!("DirectoryHistory"),
            Entry::Generator => w!("GeneratorProfile"),
            Entry::Keep => w!("KeptFleet"),
            Entry::Summaries => w!("KeptSummaries"),
            Entry::Supervision => w!("Supervision"),
            Entry::Sends => w!("DirectSends"),
            Entry::Interventions => w!("OperationJournal"),
            Entry::News => w!("NewsSeen"),
            Entry::Fenetres => w!("WindowLayout"),
        }
    }
    struct Key(HKEY);
    impl Drop for Key {
        fn drop(&mut self) {
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }
    pub(super) struct Guard(HANDLE);
    impl Drop for Guard {
        fn drop(&mut self) {
            unsafe {
                let _ = ReleaseMutex(self.0);
                let _ = CloseHandle(self.0);
            }
        }
    }

    pub(super) fn lock(e: Entry) -> Result<Guard, String> {
        let id = match e {
            Entry::Pins => w!("Local\\DEMO00-WAPTEXT-Pins"),
            Entry::Views => w!("Local\\DEMO00-WAPTEXT-Views"),
            Entry::Style => w!("Local\\DEMO00-WAPTEXT-Display"),
            Entry::Sites => w!("Local\\DEMO00-WAPTEXT-Sites"),
            Entry::Company => w!("Local\\DEMO00-WAPTEXT-Company"),
            Entry::Campaign => w!("Global\\DEMO00-WAPTEXT-Campaign"),
            Entry::Directory => w!("Global\\DEMO00-WAPTEXT-Directory"),
            Entry::Generator => w!("Local\\DEMO00-WAPTEXT-Generator"),
            Entry::Keep => w!("Local\\DEMO00-WAPTEXT-KeptFleet"),
            Entry::Summaries => w!("Local\\DEMO00-WAPTEXT-KeptSummaries"),
            Entry::Supervision => w!("Local\\DEMO00-WAPTEXT-Supervision"),
            Entry::Sends => w!("Global\\DEMO00-WAPTEXT-DirectSends"),
            Entry::Interventions => w!("Global\\DEMO00-WAPTEXT-OperationJournal"),
            Entry::News => w!("Local\\DEMO00-WAPTEXT-News"),
            Entry::Fenetres => w!("Local\\DEMO00-WAPTEXT-WindowLayout"),
        };
        unsafe {
            let handle = CreateMutexW(None, false, id).map_err(|_| REG_ERROR)?;
            match WaitForSingleObject(handle, 2000) {
                WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Guard(handle)),
                _ => {
                    let _ = CloseHandle(handle);
                    Err("Préférences en cours de modification. Réessayez.".into())
                }
            }
        }
    }
    pub(super) fn read(e: Entry) -> Result<Option<String>, String> {
        unsafe {
            let mut size = 0u32;
            let status = RegGetValueW(
                HKEY_CURRENT_USER,
                BASE,
                name(e),
                RRF_RT_REG_SZ,
                None,
                None,
                Some(&mut size),
            );
            if status == ERROR_FILE_NOT_FOUND || status == ERROR_PATH_NOT_FOUND {
                return Ok(None);
            }
            status.ok().map_err(|_| REG_ERROR)?;
            if size < 2 || size % 2 != 0 || size as usize > MAX_BYTES {
                return Err(REG_ERROR.into());
            }
            let mut data = vec![0u16; size as usize / 2];
            RegGetValueW(
                HKEY_CURRENT_USER,
                BASE,
                name(e),
                RRF_RT_REG_SZ,
                None,
                Some(data.as_mut_ptr().cast()),
                Some(&mut size),
            )
            .ok()
            .map_err(|_| REG_ERROR)?;
            if size < 2 || size % 2 != 0 || size as usize > data.len() * 2 {
                return Err(REG_ERROR.into());
            }
            data.truncate(size as usize / 2);
            if data.pop() != Some(0) || data.contains(&0) {
                return Err(REG_ERROR.into());
            }
            Ok(Some(String::from_utf16(&data).map_err(|_| REG_ERROR)?))
        }
    }
    pub(super) fn write(e: Entry, text: &str) -> Result<(), String> {
        let data: Vec<_> = text
            .encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect();
        if data.len() > MAX_BYTES {
            return Err(REG_ERROR.into());
        }
        unsafe {
            let mut h = HKEY::default();
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                BASE,
                None,
                None,
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut h,
                None,
            )
            .ok()
            .map_err(|_| REG_ERROR)?;
            let key = Key(h);
            RegSetValueExW(key.0, name(e), None, REG_SZ, Some(&data))
                .ok()
                .map_err(|_| REG_ERROR.into())
        }
    }
    /// Demande à Windows d’écrire la ruche sur le disque sans attendre. Un refus
    /// ne change rien au contenu déjà relu.
    pub(super) fn flush() {
        unsafe {
            let mut h = HKEY::default();
            if RegOpenKeyExW(HKEY_CURRENT_USER, BASE, None, KEY_QUERY_VALUE, &mut h).is_ok() {
                let key = Key(h);
                let _ = RegFlushKey(key.0);
            }
        }
    }
}

#[cfg(any(not(windows), test))]
mod storage {
    use super::*;
    #[cfg(test)]
    thread_local! {
        /// Lieux en mémoire, pour les essais qui en demandent.
        pub(super) static SITES: std::cell::RefCell<Option<Option<String>>> =
            const { std::cell::RefCell::new(None) };
        /// Durée de conservation du relevé, absente au départ de chaque essai.
        pub(super) static KEEP: std::cell::RefCell<Option<String>> =
            const { std::cell::RefCell::new(None) };
        pub(super) static SUMMARIES: std::cell::RefCell<Option<String>> =
            const { std::cell::RefCell::new(None) };
        /// Version dont les nouveautés ont été vues.
        static NEWS: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    }
    #[cfg(test)]
    fn memory(e: &Entry) -> bool {
        matches!(e, Entry::Keep | Entry::Summaries | Entry::News) || matches!(e, Entry::Sites) && SITES.with_borrow(Option::is_some)
    }
    pub(super) fn read(_e: Entry) -> Result<Option<String>, String> {
        #[cfg(test)]
        if matches!(_e, Entry::Keep) {
            return Ok(KEEP.with_borrow(Clone::clone));
        }
        #[cfg(test)]
        if matches!(_e, Entry::Summaries) {
            return Ok(SUMMARIES.with_borrow(Clone::clone));
        }
        #[cfg(test)]
        if matches!(_e, Entry::News) {
            return Ok(NEWS.with_borrow(Clone::clone));
        }
        #[cfg(test)]
        if memory(&_e) {
            return Ok(SITES.with_borrow(Clone::clone).flatten());
        }
        Ok(None)
    }
    pub(super) fn lock(_e: Entry) -> Result<(), String> {
        #[cfg(test)]
        if memory(&_e) {
            return Ok(());
        }
        Err(REG_ERROR.into())
    }
    pub(super) fn write(_e: Entry, _data: &str) -> Result<(), String> {
        #[cfg(test)]
        if matches!(_e, Entry::Keep) {
            KEEP.set(Some(_data.to_owned()));
            return Ok(());
        }
        #[cfg(test)]
        if matches!(_e, Entry::Summaries) {
            SUMMARIES.set(Some(_data.to_owned()));
            return Ok(());
        }
        #[cfg(test)]
        if matches!(_e, Entry::News) {
            NEWS.set(Some(_data.to_owned()));
            return Ok(());
        }
        #[cfg(test)]
        if memory(&_e) {
            SITES.set(Some(Some(_data.to_owned())));
            return Ok(());
        }
        Err(REG_ERROR.into())
    }
}
/// Liste de lieux gardée en mémoire par le fil de l’essai.
#[cfg(test)]
pub(crate) fn memory_sites(data: &Value) {
    let profile = crate::enterprise::active();
    let raw = json!({"domain":profile.domain,"lab0":profile.lab0,"data":data});
    storage::SITES.set(Some(Some(raw.to_string())));
}

#[cfg(test)]
mod tests {
    use super::*;
    const SERVER: &str = "https://wapt.example.invalid:8443";
    const USER: &str = r"DOM\tech";
    const OWNER: (&str, &str) = (SERVER, USER);
    fn chart() -> Value {
        json!({"title":"  Sites  ","id":"42","config":{
            "type":"bar","metric":"count","period":"value","group":"Agence","value":"","limit":10
        }})
    }

    #[test]
    fn generator_accepts_only_the_two_bounded_rules() {
        for raw in ["[15,true]", "[65,false]", "[20,1]", "[32,false,0]", "{}"] {
            assert!(generation_rules(raw).is_err());
        }
        assert_eq!(generation_rules("[16,false]").unwrap(), (16, false));
        assert_eq!(generation_rules("[64,true]").unwrap(), (64, true));
        assert!(decode(Entry::Generator, Some("[24,true]".into())).is_err());
    }

    #[test]
    fn la_duree_de_conservation_vient_d_une_liste_fermee() {
        assert_eq!(keep_days(None).unwrap(), None);
        for days in KEEP_DAYS {
            assert_eq!(keep_days(Some(days)).unwrap(), Some(days));
            assert_eq!(keep_days(None).unwrap(), Some(days));
        }
        assert!(keep_days(Some(8)).is_err());
        assert_eq!(keep_days(None).unwrap(), Some(30));
        // Un texte inconnu n’autorise rien.
        for raw in ["", "07", "+7", "365", "-1", "7 ", "toujours"] {
            storage::KEEP.set(Some(raw.into()));
            assert!(keep_days(None).is_err(), "{raw}");
        }
        assert!(decode(Entry::Keep, Some("7".into())).is_err());
    }

    #[test]
    fn les_recus_ne_sont_pas_des_preferences_portables() {
        assert!(decode(Entry::Campaign, Some(r#"{"pins":[],"views":[]}"#.into())).is_err());
        for entry in [Entry::Sends, Entry::Interventions] {
            assert!(decode(entry, Some(r#"{"pins":[],"views":[]}"#.into())).is_err());
        }
    }

    #[test]
    fn un_texte_chiffre_illisible_n_est_jamais_pris_pour_un_texte_vide() {
        use memory::{put, refuse, text, Refusal};
        let which = Sealed::Sends;
        let kind = || {
            sealed(which, |stored| {
                Ok((
                    Change::Keep,
                    match stored {
                        Stored::Empty => "vide".to_owned(),
                        Stored::Text(t) => t,
                        Stored::Unreadable => "illisible".to_owned(),
                    },
                ))
            })
        };
        assert_eq!(kind().unwrap(), "vide");
        sealed(which, |_| Ok((Change::Write("[1]".into()), ()))).unwrap();
        assert_eq!(kind().unwrap(), "[1]");
        // L’autre texte chiffré reste indépendant.
        assert_eq!(text(Sealed::Interventions), None);
        // Un refus de l’appelant ou du registre ne modifie rien.
        assert!(sealed(which, |_| Err::<(Change, ()), _>("non".into())).is_err());
        refuse(which, Refusal::Writes);
        assert!(sealed(which, |_| Ok((Change::Erase, ()))).is_err());
        refuse(which, Refusal::None);
        let long = "x".repeat(SEALED_MAX + 1);
        assert!(sealed(which, |_| Ok((Change::Write(long), ()))).is_err());
        assert_eq!(kind().unwrap(), "[1]");
        put(which, Some(None));
        assert_eq!(kind().unwrap(), "illisible");
        assert_eq!(text(which), Some(None));
        sealed(which, |_| Ok((Change::Erase, ()))).unwrap();
        assert_eq!(kind().unwrap(), "vide");
    }

    #[test]
    fn widgets_sources_validees_et_anciens_rapports() {
        let mut batch = vec![chart()];
        for (src, param) in [
            ("hosts-1", ""),
            ("hosts-2", ""),
            ("catalog-1", ""),
            ("package-40", "appli-1"),
            ("host-3", "abc-123"),
        ] {
            let mut item = chart();
            item["id"] = json!(src);
            if !param.is_empty() {
                item["param"] = json!(param)
            }
            batch.push(item);
        }
        let pins = pin_list(&json!(batch), Some(OWNER)).unwrap();
        assert_eq!(
            decode(Entry::Pins, Some(json!({"pins":pins}).to_string())).unwrap(),
            pins
        );
        for id in [
            "hosts-0",
            "hosts-01",
            "hosts-41",
            "catalog-1-2",
            "host-1",
            "package-1",
            "script-1",
            "-1",
            "report-1",
        ] {
            let mut p = chart();
            p["id"] = json!(id);
            assert!(pin(&p, Some(OWNER)).is_err(), "{id}");
        }
        for (id, arg) in [
            ("hosts-1", "abc"),
            ("42", "abc"),
            ("host-1", "../path"),
            ("package-2", "bad|name"),
        ] {
            let mut p = chart();
            p["id"] = json!(id);
            p["param"] = json!(arg);
            assert!(pin(&p, Some(OWNER)).is_err());
        }
    }

    #[test]
    fn organisation_des_widgets_sans_donnees_de_session() {
        let mut item = chart();
        item["size"] = json!("compact");
        item["section"] = json!("  Logiciels  ");
        item["summary"] = json!(true);
        let saved = pin(&item, Some(OWNER)).unwrap();
        assert_eq!(saved["section"], "Logiciels");
        assert_eq!(saved["size"], "compact");
        assert_eq!(saved["summary"], true);
        assert_eq!(pin(&saved, None).unwrap(), saved);
        for (key, value) in [
            ("size", json!("extra")),
            ("section", json!("   ")),
            ("section", json!("a".repeat(200))),
            ("summary", json!(1)),
            ("checked", json!(true)),
            ("hosts", json!([])),
        ] {
            let mut bad = item.clone();
            bad[key] = value;
            assert!(pin(&bad, Some(OWNER)).is_err());
        }
    }

    #[test]
    fn graphiques_sans_resultats_ni_champs_supplementaires() {
        let saved = pin(&chart(), Some(OWNER)).unwrap();
        assert_eq!(saved["user"], USER);
        assert_eq!(saved["server"], SERVER);
        assert_eq!(saved["title"], "Sites");
        let text = json!({"pins":[saved]}).to_string();
        assert_eq!(decode(Entry::Pins, Some(text)).unwrap(), vec![saved]);
        for key in [
            "rows", "results", "secret", "password", "auth", "script", "USER",
        ] {
            let mut item = chart();
            item[key] = json!("confidentiel");
            let err = pin(&item, Some(OWNER)).unwrap_err();
            assert!(!err.contains("confidentiel"));
            let mut item = chart();
            item["config"][key] = json!("confidentiel");
            assert!(pin(&item, Some(OWNER)).is_err());
        }
    }

    #[test]
    fn identite_de_la_session_fait_foi() {
        let mut item = chart();
        item["user"] = json!("autre");
        assert!(pin(&item, Some(OWNER)).is_err());
        item["user"] = json!(USER);
        item["server"] = json!("https://autre.invalid");
        assert!(pin(&item, Some(OWNER)).is_err());
        for url in [
            "http://wapt",
            "https://",
            "https://user@wapt",
            "https://w apt",
            "https://wapt?token=x",
            "https://wapt#page",
            "https://wapt\n",
        ] {
            item["server"] = json!(url);
            assert!(pin(&item, None).is_err());
        }
        assert!(save_pins(&json!({"pins":[]}), &json!({})).is_err());
    }

    #[test]
    fn fusion_conserve_les_autres_comptes_et_serveurs() {
        let one = pin(&chart(), Some(OWNER)).unwrap();
        let other_user = pin(&chart(), Some((SERVER, "autre"))).unwrap();
        let other_server = pin(&chart(), Some(("https://autre.invalid", USER))).unwrap();
        let old = vec![other_user.clone(), one, other_server.clone()];
        let deleted = merge(old, vec![], OWNER).unwrap();
        assert_eq!(deleted, json!({"pins":[other_user,other_server]}));
        let requested = pin_list(&json!([chart()]), Some(OWNER)).unwrap();
        let full = vec![other_user.clone(); 40];
        assert_eq!(merge(full, requested, OWNER).unwrap_err(), TOO_MANY);
        assert!(pin_list(&Value::Array(vec![chart(); 41]), Some(OWNER)).is_err());
        assert_eq!(
            pin_list(&Value::Array(vec![chart(); 40]), Some(OWNER))
                .unwrap()
                .len(),
            40
        );
    }

    #[test]
    fn registre_illisible_ne_doit_pas_etre_ecrase() {
        assert_eq!(decode(Entry::Pins, None).unwrap(), Vec::<Value>::new());
        for invalid in [
            "{",
            "{}",
            "{\"pins\":{}}",
            "{\"pins\":[{}]}",
            "{\"pins\":null}",
        ] {
            assert_eq!(
                decode(Entry::Pins, Some(invalid.into())).unwrap_err(),
                CORRUPT
            );
        }
    }

    #[test]
    fn bornes_et_types_des_graphiques() {
        for value in [
            json!("0"),
            json!("01"),
            json!(""),
            json!("-1"),
            json!(42),
            json!("1234567890"),
        ] {
            let mut item = chart();
            item["id"] = value;
            assert!(pin(&item, Some(OWNER)).is_err());
        }
        for (key, value) in [
            ("metric", json!("sum")),
            ("metric", json!("foo")),
            ("period", json!("week")),
            ("group", json!("  ")),
            ("group", json!("a\nb")),
            ("limit", json!(0)),
            ("limit", json!(10001)),
            ("limit", json!(1.5)),
            ("limit", json!("12")),
            ("type", json!("table")),
            ("value", json!(null)),
        ] {
            let mut item = chart();
            item["config"][key] = value;
            assert!(pin(&item, Some(OWNER)).is_err());
        }
        let mut item = chart();
        item["config"] = json!({"type":"line","metric":"avg","period":"month","group":"Mois","value":"Âge","limit":10000});
        assert!(pin(&item, Some(OWNER)).is_ok());
    }

    #[test]
    fn vues_normalisees_et_bornees() {
        let view = json!({"title":"Mon filtre","query":"PC","site":"Paris","scope":"all","days":"90","rows":["secret"]});
        let text = json!({"views":[view]}).to_string();
        let output = decode(Entry::Views, Some(text)).unwrap();
        assert_eq!(
            output,
            vec![
                json!({"title":"Mon filtre","query":"PC","site":"Paris","scope":"all","days":90,"status":"","version":""})
            ]
        );
        for days in [0, 3651, -1] {
            assert!(view_list(&json!([{"title":"Test","days":days}])).is_err());
        }
        for title in ["", "a\nb", &"x".repeat(257), &"🚀".repeat(129)] {
            assert!(view_list(&json!([{"title":title,"days":1}])).is_err());
        }
        assert!(view_list(&Value::Array(vec![view.clone(); 20])).is_ok());
        assert!(view_list(&Value::Array(vec![view; 21])).is_err());
    }
}
