//! Valeurs par défaut locales, facultatives et sans capacité d'administration.
//! V1 pour les sites et le thème. V2 pour les packs sans comptes ni habilitations.
use serde_json::{json, Value};
use std::sync::OnceLock;
const CAP: usize = 1024 * 1024;
pub(crate) fn checked(s: &str) -> Option<Value> {
    if s.len() > CAP {
        return None;
    }
    let s = s.trim_start_matches('\u{feff}');
    let v: Value = serde_json::from_str(s).ok()?;
    if v["format"] == "WAPTEXT-Master-2" {
        if !unique_keys(s)
            || v.as_object()?.len() < 2
            || !v.as_object()?.keys().all(|k| {
                matches!(
                    k.as_str(),
                    "format" | "sites" | "rules" | "appearance" | "server"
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
        if let Some(a) = v.get("appearance") {
            crate::settings::pack::defaults(a)?;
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
#[cfg(all(windows, not(test)))]
fn read() -> Result<Option<Value>, ()> {
    use std::{fs, io::Read, os::windows::fs::MetadataExt, path::PathBuf};
    let root = PathBuf::from(std::env::var_os("ProgramData").ok_or(())?);
    if !root.is_absolute()
        || root
            .to_str()
            .is_none_or(|s| s.starts_with(['/', '\\']) || crate::profile::remote(s))
    {
        return Err(());
    }
    let dir = root.join("WAPTEXT");
    let file = dir.join("WAPTEXT-Master.json");
    for path in [&root, &dir, &file] {
        let info = match fs::symlink_metadata(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(()),
            Ok(m) => m,
        };
        if info.file_attributes() & 0x400 != 0
            || (path == &file && (!info.is_file() || info.len() > CAP as u64))
        {
            return Err(());
        }
    }
    let mut text = String::new();
    fs::File::open(file)
        .map_err(|_| ())?
        .take((CAP + 1) as u64)
        .read_to_string(&mut text)
        .map_err(|_| ())?;
    checked(&text).map(Some).ok_or(())
}
#[cfg(any(not(windows), test))]
fn read() -> Result<Option<Value>, ()> {
    Ok(None)
}
fn state() -> &'static Result<Option<Value>, ()> {
    static DATA: OnceLock<Result<Option<Value>, ()>> = OnceLock::new();
    DATA.get_or_init(read)
}
pub fn summary() -> &'static str {
    match state(){
        Ok(Some(_))=>"Configuration externe valide. Les préférences du profil restent prioritaires.",
        Ok(None)=>"Aucune configuration externe. Les préférences du profil restent prioritaires.",
        Err(())=>"Configuration externe refusée. Vérifiez le format du fichier WAPTEXT-Master.json puis rouvrez WAPTEXT."
    }
}
pub fn sites() -> Option<Value> {
    state()
        .as_ref()
        .ok()?
        .as_ref()
        .map(|m| m["sites"].clone())
        .filter(|v| v["places"].as_array().is_some_and(|r| !r.is_empty()))
}
fn item(key: &str) -> Option<&'static Value> {
    state().as_ref().ok()?.as_ref()?.get(key)
}
pub(crate) fn server() -> Option<String> {
    Some(item("server")?.as_str()?.into())
}
pub(crate) fn rules(domain: &str) -> Option<Value> {
    let mut r = item("rules")?.clone();
    r["domain"] = json!(domain);
    r["mode"] = json!("auto");
    Some(r)
}
fn display() -> Option<Value> {
    crate::settings::pack::defaults(item("appearance")?)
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
    let theme = state()
        .as_ref()
        .ok()
        .and_then(|v| v.as_ref())
        .and_then(|m| m["theme"].as_str())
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
