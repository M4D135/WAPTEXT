//! Valeurs par défaut locales, facultatives et sans capacité d'administration.
//! V1 pour les sites et le thème, V2 pour les packs, V3 pour les widgets et tableaux sans identité.
mod edits;
mod portable;
use serde_json::{json, Value};
use std::sync::OnceLock;
const CAP: usize = 1024 * 1024;
pub(crate) fn checked(s: &str) -> Option<Value> {
    if s.len() > CAP {
        return None;
    }
    let s = s.trim_start_matches('\u{feff}');
    let v: Value = serde_json::from_str(s).ok()?;
    if matches!(
        v["format"].as_str(),
        Some("WAPTEXT-Master-2" | "WAPTEXT-Master-3")
    ) {
        if !unique_keys(s)
            || v.as_object()?.len() < 2
            || !v.as_object()?.keys().all(|k| {
                matches!(
                    k.as_str(),
                    "format" | "sites" | "rules" | "appearance" | "server" | "supervision"
                )
            })
        {
            return None;
        }
        if let Some(sites) = v.get("sites") {
            crate::studio::locations::check(sites).ok()?;
            crate::studio::locations::unambiguous(sites).ok()?;
        }
        if let Some(r) = v.get("rules") {
            let (offset, width) = (r["offset"].as_u64()?, r["width"].as_u64()?);
            if r.as_object()?.len() != 3
                || !matches!(r["siteMode"].as_str()?, "name" | "auto" | "ad" | "unit")
                || !(1..=63).contains(&offset)
                || !(1..=8).contains(&width)
                || offset + width > 64
            {
                return None;
            }
        }
        if let Some(url) = v.get("server") {
            let value = url.as_str()?;
            if crate::profile::https(value).ok()? != value || value[8..].contains('/') {
                return None;
            }
        }
        if v.get("appearance").is_some() {
            normalized_display(&v)?;
        }
        if let Some(boards) = v.get("supervision") {
            if v["format"] != "WAPTEXT-Master-3" {
                return None;
            }
            if !crate::prefs::newer_supervision(boards) {
                crate::prefs::check_supervision(boards).ok()?;
            }
        }
        return Some(v);
    }
    if v["format"] != "WAPTEXT-Master-1"
        || v.as_object()?.len() != 3
        || !v
            .get("theme")
            .is_some_and(|t| t.is_null() || matches!(t.as_str(), Some("light" | "dark" | "system")))
        || !unique_keys(s)
    {
        return None;
    }
    crate::studio::locations::check(&v["sites"]).ok()?;
    crate::studio::locations::unambiguous(&v["sites"]).ok()?;
    Some(v)
}
fn normalized_display(master: &Value) -> Option<Value> {
    let mut a = master.get("appearance")?.clone();
    if let Some(Value::Object(display)) = a.get_mut("display") {
        let options = Value::Object(display.clone());
        crate::prefs::newer(&options).iter().for_each(|key| {
            display.remove(key);
        });
    }
    if master["format"] == "WAPTEXT-Master-3" {
        crate::settings::pack::portable_defaults(&a)
    } else {
        crate::settings::pack::defaults(&a)
    }
}
fn state() -> &'static portable::Master {
    static DATA: OnceLock<portable::Master> = OnceLock::new();
    DATA.get_or_init(portable::read)
}
pub(crate) fn summary() -> String {
    state().summary()
}
pub(crate) fn portable_active() -> bool {
    state().portable
}
pub(crate) fn writable() -> bool {
    state().writable()
}
pub(crate) fn refused() -> bool {
    state().refused
}
/// Un fichier refusé ne doit jamais rediriger une écriture vers le profil Windows.
/// Dossier du programme, et la raison de s’en méfier.
pub(crate) fn folder() -> (std::path::PathBuf, Result<(), &'static str>) {
    portable::folder()
}
/// Dossier du fichier refusé, retenu à la lecture. La page n’en fournit jamais.
pub(crate) fn refused_folder() -> Option<&'static std::path::Path> {
    state().place.as_deref()
}
pub(crate) fn portable_for_save() -> Result<bool, String> {
    if refused() {
        return Err(format!("{} Le profil Windows reste inchangé.", summary()));
    }
    Ok(writable())
}
pub(crate) fn widget_source() -> Option<Value> {
    state().widget_source()
}
pub(crate) fn save(changes: &[(&str, &Value)]) -> Result<Value, String> {
    state().update(|current| edits::apply(current, changes))
}
pub(crate) fn save_supervision(previous: &Value, next: &Value) -> Result<(), String> {
    state().update(|current| edits::replace_supervision(current, previous, next))?;
    Ok(())
}
/// Fichier maître tel qu’il s’applique, rubriques absentes comprises.
pub(crate) fn current() -> Option<Value> {
    state().value()
}
pub(crate) use portable::copies::Copy;
pub(crate) fn copies() -> Result<Vec<Copy>, String> {
    state().copies()
}
pub(crate) fn copy_warning() -> Option<String> {
    let text = state().summary();
    text.find("Copie de sécurité impossible").map(|i| format!("Réglage enregistré. {}", &text[i..]))
}
pub(crate) fn before_last() -> Option<Value> {
    state().before_last()
}
pub(crate) fn replace(expected: &Value, next: &Value) -> Result<(), String> {
    state().replace(expected, next)
}
/// État obtenu en reprenant ces rubriques, sans rien écrire.
pub(crate) fn merged(current: &Value, changes: &[(&str, &Value)]) -> Result<Value, String> {
    edits::apply(current, changes)
}
/// Lecture d’un fichier choisi, avec la cause exacte du refus.
pub(crate) fn proposed(text: &str) -> Result<Value, String> {
    checked(text).ok_or_else(|| portable::why(text).to_owned())
}
pub fn sites() -> Option<Value> {
    item("sites")
        .filter(|v| portable_active() || v["places"].as_array().is_some_and(|r| !r.is_empty()))
}
pub(crate) fn item(key: &str) -> Option<Value> {
    state().value()?.get(key).cloned()
}
pub(crate) fn server() -> Option<String> {
    Some(item("server")?.as_str()?.into())
}
pub(crate) fn rules(domain: &str) -> Option<Value> {
    let mut r = item("rules")?;
    r["domain"] = json!(domain);
    r["mode"] = json!("auto");
    Some(r)
}
fn display() -> Option<Value> {
    normalized_display(state().value().as_ref()?)
}
pub(crate) fn views() -> Vec<Value> {
    display()
        .and_then(|d| d["views"].as_array().cloned())
        .unwrap_or_default()
}
pub fn appearance() -> Value {
    if let Some(v) = display().filter(|v| v["style"].is_object()) {
        return v["style"].clone();
    }
    let raw_theme = item("theme");
    let theme = raw_theme
        .as_ref()
        .and_then(Value::as_str)
        .unwrap_or("system");
    json!({"theme":theme,"pane":"none"})
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn projection() {
        let mut v = json!({"format":"WAPTEXT-Master-1","theme":"dark","sites":{"format":"WAPTEXT-Sites-1","places":[{"label":"Campus","town":"Exemple","code":"AA","aliases":[],"lat":null,"lon":null}]}});
        assert_eq!(checked(&v.to_string()).unwrap(), v);
        let twice = v
            .to_string()
            .replace("\"theme\":", r#""the\u006de":"system","theme":"#);
        assert!(checked(&twice).is_none());
        let mut duplicate = v.clone();
        duplicate["sites"]["places"]
            .as_array_mut()
            .unwrap()
            .push(json!({"label":"Ouest","aliases":["Câmpus"],"town":"","code":"BB"}));
        assert!(checked(&duplicate.to_string()).is_none());
        assert!(checked("invalid").is_none());
        assert!(checked(&" ".repeat(CAP + 1)).is_none());
        v["sites"]["places"][0]["code"] = json!("!!");
        assert!(checked(&v.to_string()).is_none());
        v["sites"]["places"] = json!([]);
        v["domain"] = json!("example.invalid");
        assert!(checked(&v.to_string()).is_none());
        assert_eq!(appearance()["theme"], "system");
    }
    #[test]
    fn master_du_preparateur() {
        if let Some(p) = std::env::var_os("WX_TEST_MASTER") {
            let text = std::fs::read_to_string(p).unwrap();
            assert!(checked(&text).is_some());
        }
    }
}

pub(crate) fn unique_keys(s: &str) -> bool {
    let b = s.as_bytes();
    let mut objects = Vec::<std::collections::BTreeSet<String>>::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'{' => objects.push(std::collections::BTreeSet::new()),
            b'}' => {
                objects.pop();
            }
            b'"' => {
                let p = i;
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
                if i >= b.len() {
                    return false;
                }
                let mut j = i + 1;
                while j < b.len() && b[j].is_ascii_whitespace() {
                    j += 1
                }
                if b.get(j) == Some(&b':') {
                    let Ok(k) = serde_json::from_slice::<String>(&b[p..=i]) else {
                        return false;
                    };
                    if !objects.last_mut().is_some_and(|obj| obj.insert(k)) {
                        return false;
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
    objects.is_empty()
}

/// Essai lancé par `dossier_portable`, avec un dossier et un profil à lui.
#[cfg(test)]
pub(crate) fn isolated() -> bool {
    std::env::var_os("WX_TEST_PORTABLE").is_some()
}
/// Rejouer un test dans son propre processus, à côté d’un fichier maître fictif.
#[cfg(test)]
pub(crate) fn dossier_portable(test: &str, maitre: &str) -> Option<std::path::PathBuf> {
    if let Some(dir) = std::env::var_os("WX_TEST_PORTABLE") {
        return Some(dir.into());
    }
    let temp = std::env::temp_dir().canonicalize().unwrap();
    // Windows rend « \\?\C:\… », une forme refusée pour un profil.
    let temp = temp.to_str().unwrap().trim_start_matches(r"\\?\");
    let dir = std::path::Path::new(temp).join(format!(
        "wx-portable-{}-{}",
        std::process::id(),
        test.replace(':', "-")
    ));
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("WAPTEXT-Master.json"), maitre).unwrap();
    let r = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", test, "--nocapture"])
        .env("WX_TEST_PORTABLE", &dir)
        .env("LOCALAPPDATA", &dir)
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let texte = String::from_utf8_lossy(&[r.stdout, r.stderr].concat()).into_owned();
    assert!(r.status.success() && texte.contains("1 passed"), "{texte}");
    None
}
