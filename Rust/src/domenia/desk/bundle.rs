//! Fusion volontaire par fichier. Les conflits conservent la version locale.
use super::*;
use serde::{Deserialize, Serialize};
const FORMAT: &str = "waptext-ad-library";
const KINDS: [&str; 4] = ["all", "computer", "group", "user"];
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Policy {
    hours: u64,
    batch: u64,
    start: u64,
    end: u64,
    campaign_minutes: u64,
    widget_minutes: u64,
    probe_minutes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    cadence: Option<campaign::cadence::Cadence>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Template {
    name: String,
    v: u64,
    ldap: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Bundle {
    format: String,
    version: u8,
    policy: Option<Policy>,
    views: BTreeMap<String, Vec<selection::ColumnView>>,
    templates: Vec<Template>,
}
#[cfg(any(windows, test))]
pub(super) fn pick_path() -> Result<std::path::PathBuf, String> {
    #[cfg(test)]
    use crate::directory::banc::fichiers::pick;
    #[cfg(not(test))]
    use crate::native::pick;
    let path = pick("portable")?;
    if path
        .extension()
        .and_then(|v| v.to_str())
        .is_none_or(|x| !x.eq_ignore_ascii_case("json"))
    {
        return Err(INVALID.into());
    }
    Ok(path)
}
#[cfg(not(any(windows, test)))]
pub(super) fn pick_path() -> Result<std::path::PathBuf, String> {
    Err("Ouvrez la bibliothèque sous Windows.".into())
}

pub(super) fn export(doc: &Value) -> Result<String, String> {
    let mut views = BTreeMap::new();
    for k in KINDS {
        let c = &doc["columns"];
        let items = selection::Columns::for_kind(k, c).views(c)?.items;
        if !items.is_empty() {
            views.insert(k.to_owned(), items);
        }
    }
    let mut seen = BTreeSet::new();
    let mut templates = vec![];
    for t in list(doc, "templates") {
        if seen.insert(field(t, "name")) {
            share::export(t)?;
            templates.push(Template {
                name: field(t, "name").into(),
                v: t["v"].as_u64().ok_or(INVALID)?,
                ldap: field(t, "ldap").into(),
            });
        }
    }
    let mut raw = doc["policy"].clone();
    if let Some(p) = raw.as_object_mut() {
        p.entry("campaignMinutes").or_insert(json!(60));
        p.entry("widgetMinutes").or_insert(json!(60));
        p.entry("probeMinutes").or_insert(json!(60));
    }
    let policy = serde_json::from_value(raw).map_err(|_| INVALID)?;
    let bundle = Bundle {
        format: FORMAT.into(),
        version: 1,
        policy,
        views,
        templates,
    };
    let text = serde_json::to_string_pretty(&bundle).map_err(|_| INVALID)?;
    prepare(&json!({}), &text)?;
    Ok(text)
}
pub(super) fn prepare(doc: &Value, body: &str) -> Data {
    if body.len() > 256 * 1024 {
        return Err(INVALID.into());
    }
    let b: Bundle =
        serde_json::from_str(body).map_err(|_| "Fichier de bibliothèque non reconnu.")?;
    if b.version != 1
        || b.format != FORMAT
        || b.templates.len() > 40
        || b.views.keys().any(|k| !KINDS.contains(&k.as_str()))
    {
        return Err(INVALID.into());
    }
    let mut next = doc.clone();
    let mut preview = String::new();
    if let Some(p) = b.policy {
        if !(1..=720).contains(&p.hours)
            || !(1..=20).contains(&p.batch)
            || p.start >= p.end
            || p.end > 24
            || [p.campaign_minutes, p.widget_minutes, p.probe_minutes]
                .iter()
                .any(|v| !(supervision::MIN_TTL_MINUTES..=supervision::MAX_TTL_MINUTES).contains(v))
        {
            return Err(INVALID.into());
        }
        let _=writeln!(preview,"Collecte · {}–{} h UTC · lots de {} · copies {} h · campagnes {} min · widgets {} min · sondes {} min",p.start,p.end,p.batch,p.hours,p.campaign_minutes,p.widget_minutes,p.probe_minutes);
        if let Some(extra) = &p.cadence {
            extra.validate()?;
            let _ = writeln!(preview, "{}", extra.describe());
        }
        next["policy"] = json!(p);
        if next["policy"]["cadence"].is_null() && doc["policy"]["cadence"].is_object() {
            next["policy"]["cadence"] = doc["policy"]["cadence"].clone();
            let _ = writeln!(preview, "Cadences avancées locales conservées.");
        }
    }
    for k in KINDS {
        let Some(items) = b.views.get(k) else {
            continue;
        };
        let columns = selection::Columns::for_kind(k, &doc["columns"]);
        let incoming = columns.views(&json!({"views":{(k):{"items":items}}}))?;
        let mut local = columns.views(&doc["columns"])?;
        for v in incoming.items {
            if local
                .items
                .iter()
                .any(|u| fold(u.title.trim()) == fold(v.title.trim()))
            {
                let _ = writeln!(preview, "Vue locale conservée · {k} · {}", v.title);
            } else {
                if local.items.len() >= 20 {
                    return Err(
                        "Limite de 20 vues par type. Libérez de la place avant la fusion.".into(),
                    );
                }
                let _ = writeln!(preview, "Nouvelle vue · {k} · {}", v.title);
                local.items.push(v);
            }
        }
        next["columns"]["views"][k] = json!(local);
    }
    let mut seen = BTreeSet::new();
    for t in b.templates.into_iter().rev() {
        if !seen.insert(t.name.clone()) {
            return Err(INVALID.into());
        }
        let item = json!({"name":t.name,"v":t.v,"ldap":t.ldap,"at":now()});
        share::export(&item)?;
        if let Some(old) = list(doc, "templates").iter().find(|x| x["name"] == t.name) {
            let ver = old["v"].as_u64().ok_or(INVALID)?;
            if ver >= t.v {
                let status = if old["ldap"] == t.ldap {
                    "Identique"
                } else {
                    "Conflit · filtre local conservé"
                };
                let _ = writeln!(preview, "{status} · {} · v{ver} / v{} reçue", t.name, t.v);
                continue;
            }
            let _ = writeln!(preview, "Avant · {}", field(old, "ldap"));
        }
        if list(&next, "templates").len() >= 40 {
            return Err("La fusion dépasserait 40 versions. Aucun historique supprimé.".into());
        }
        let _ = writeln!(preview, "Importer · {} · v{}\n{}", t.name, t.v, t.ldap);
        prepend(&mut next, "templates", item, 40)?;
    }
    if preview.is_empty() {
        return Err("Aucun filtre, aucune vue ni cadence à partager.".into());
    }
    Ok(json!({"preview":preview,"next":next}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_fields_never_leave_the_desk_and_overlap_keeps_local() {
        let d = json!({"snapshots":[{"id":"private"}],"columns":{"views":{"user":{"items":[{"title":"Activité","mask":64}],"removed":{"title":"private","mask":2}}}},
          "templates":[{"name":"Liste","v":2,"ldap":"(name=Test*)","owner":"private"},{"name":"Liste","v":1,"ldap":"(name=private)"}],
          "policy":{"hours":4,"batch":2,"start":1,"end":10}});
        let raw = export(&d).unwrap();
        let mut current = d.clone();
        current["policy"]["campaignMinutes"] = json!(30);
        assert!(export(&current)
            .unwrap()
            .contains("\"campaignMinutes\": 30"));
        assert!(!raw.contains("private"));
        let dest = json!({"templates":[{"name":"Liste","v":2,"ldap":"(name=Autre)"}]});
        let p = prepare(&dest, &raw).unwrap();
        assert!(field(&p, "preview").contains("Conflit"));
        assert_eq!(p["next"]["templates"], dest["templates"]);
        assert_eq!(
            p["next"]["columns"]["views"]["user"]["items"][0]["mask"],
            64
        );
        let equiv = json!({"columns":{"views":{"user":{"items":[{"title":"Activite","mask":1}]}}}});
        assert_eq!(
            prepare(&equiv, &raw).unwrap()["next"]["columns"]["views"]["user"]["items"],
            equiv["columns"]["views"]["user"]["items"]
        );
        let fresh = prepare(&json!({}), &raw).unwrap();
        assert_eq!(fresh["next"]["templates"][0]["v"], 2);
        for bad in [
            raw.replace("Test*", "dc=exemple"),
            raw.replace("\"batch\": 2", "\"batch\": 24"),
            raw.replacen('{', "{\"owner\":0,", 1),
        ] {
            assert!(prepare(&dest, &bad).is_err());
        }
    }
}
