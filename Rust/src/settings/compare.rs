//! Comparaison de deux fichiers maîtres et récapitulatif d’un export. Seuls sortent d’ici
//! des noms de rubriques, des nombres et dix noms de lieux ou de widgets au plus.
use super::{rows, text};
use crate::{
    master, prefs,
    studio::locations::is_preprod,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const NAMES: usize = 10;
type Entries = BTreeMap<String, (String, Value)>;

fn style(v: &Value) -> &Value {
    &v["appearance"]["display"]
}
fn ids(style: &Value) -> BTreeSet<&str> {
    rows(style, "disabled").iter().filter_map(Value::as_str).collect()
}
/// Nom normalisé, nom affiché et contenu de chaque élément. Un doublon garde un rang.
fn entries(list: &[Value], name: impl Fn(&Value) -> String) -> Entries {
    let mut out = Entries::new();
    for v in list {
        let shown = name(v);
        let mut key = crate::studio::locations::normalize(&shown);
        while out.contains_key(&key) {
            key.push('+');
        }
        out.insert(key, (shown, v.clone()));
    }
    out
}
fn row(key: &str, title: &str, before: Entries, after: Option<Entries>, named: bool) -> Value {
    let Some(after) = after else {
        return json!({"key":key,"title":title,"now":before.len(),"next":null,"kept":true,"names":[]});
    };
    let mut names = Vec::new();
    let (mut added, mut changed, mut removed) = (0, 0, 0);
    for (k, (name, v)) in &after {
        match before.get(k) {
            None => { added += 1; names.push(format!("{name} · ajouté")); }
            Some((_, old)) if old != v => { changed += 1; names.push(format!("{name} · modifié")); }
            _ => (),
        }
    }
    for (k, (name, _)) in &before {
        if !after.contains_key(k) {
            removed += 1;
            names.push(format!("{name} · retiré"));
        }
    }
    let more = names.len().saturating_sub(NAMES);
    names.truncate(if named { NAMES } else { 0 });
    json!({"key":key,"title":title,"now":before.len(),"next":after.len(),"added":added,"changed":changed,
        "removed":removed,"names":names,"more":if named { more } else { 0 }})
}
fn one(v: Option<&Value>) -> Entries {
    v.filter(|v| !v.is_null()).map(|v| Entries::from([("v".into(), (String::new(), v.clone()))])).unwrap_or_default()
}
fn options(style: &Value) -> Entries {
    style.as_object().into_iter().flatten()
        .filter(|(k, _)| !matches!(k.as_str(), "disabled" | "readOnly"))
        .map(|(k, v)| (k.clone(), (String::new(), v.clone()))).collect()
}
/// Une ligne par rubrique. `next` est l’état obtenu. Une rubrique que `file` ne contient pas
/// reste inchangée ; sans `file`, tout le fichier est remplacé.
pub(super) fn table(now: &Value, next: &Value, file: Option<&Value>) -> Value {
    let place = |p: &Value| text(p, "label").to_owned();
    let count = |list: &[Value], what: &str| {
        list.iter().enumerate().map(|(i, v)| (format!("{i:04}"), (what.to_owned(), v.clone()))).collect::<Entries>()
    };
    // Un widget transférable n’a pas toujours de titre : son numéro de requête le désigne.
    let widget = |p: &Value| match text(p, "title") {
        "" => format!("Widget {}", text(p, "id")),
        title => title.to_owned(),
    };
    let board = |p: &Value| text(p, "title").to_owned();
    let has = |key: &str| file.is_none_or(|f| f.get(key).is_some());
    let shows = |key: &str| file.is_none_or(|f| f["appearance"].get(key).is_some());
    let after = |present: bool, make: &dyn Fn() -> Entries| present.then(make);
    let (a, b) = (&now["appearance"], &next["appearance"]);
    let themed = file.is_some_and(|f| f["theme"].is_string());
    let switched = file.is_none_or(|f| style(f).get("disabled").is_some());
    let off = |v: &Value| ids(style(v)).into_iter().map(|id| (id.to_owned(), (String::new(), json!(1)))).collect::<Entries>();
    let mut out = vec![
        row("server", "Serveur WAPT", one(now.get("server")), after(has("server"), &|| one(next.get("server"))), false),
        row("sites", "Lieux", entries(rows(&now["sites"], "places"), place), after(has("sites"), &|| entries(rows(&next["sites"], "places"), place)), true),
        row("rules", "Lecture des codes de sites", one(now.get("rules")), after(has("rules"), &|| one(next.get("rules"))), false),
        row("display", "Apparence et graphiques", options(&a["display"]), after(shows("display") || themed, &|| options(&b["display"])), false),
        row("disabled", "Fonctions désactivées", off(now), after(switched, &|| off(next)), false),
        row("filters", "Filtres enregistrés", count(rows(a, "filters"), ""), after(shows("filters"), &|| count(rows(b, "filters"), "")), false),
        row("widgets", "Widgets", entries(rows(a, "widgets"), widget), after(shows("widgets"), &|| entries(rows(b, "widgets"), widget)), true),
        row("supervision", "Tableaux de supervision", entries(rows(&now["supervision"], "boards"), board),
            after(has("supervision"), &|| entries(rows(&next["supervision"], "boards"), board)), false),
    ];
    // La page traduit ces clés avec les libellés des réglages. Une clé inconnue n’est que comptée.
    let (old, new) = (ids(style(now)), ids(style(next)));
    if out[4]["kept"] != true {
        out[4]["off"] = json!(new.difference(&old).collect::<Vec<_>>());
        out[4]["on"] = json!(old.difference(&new).collect::<Vec<_>>());
    }
    json!(out)
}
/// Rubriques d’un fichier importé, prêtes à être reprises. La lecture seule n’en fait jamais
/// partie, et une option plus récente que ce programme est laissée de côté.
pub(super) fn sections(v: &Value) -> Vec<(&'static str, Value)> {
    let mut out = Vec::new();
    for key in ["sites", "rules", "server", "supervision"] {
        if let Some(value) = v.get(key) {
            out.push((key, value.clone()));
        }
    }
    let a = &v["appearance"];
    if a["display"].is_object() {
        let mut display = super::without_read_only(a["display"].clone());
        if let Some(map) = display.as_object_mut() {
            for key in prefs::newer(&Value::Object(map.clone())) {
                map.remove(&key);
            }
        }
        out.push(("style", display));
    } else if v["theme"].is_string() {
        out.push(("style", json!({"theme":v["theme"],"pane":"none"})));
    }
    for (from, to) in [("filters", "views"), ("widgets", "pins")] {
        if a[from].is_array() {
            out.push((to, a[from].clone()));
        }
    }
    out
}
/// Contenu exact de ce qui va être écrit.
pub(super) fn recap(v: &Value) -> Value {
    let places = rows(&v["sites"], "places");
    let has = |key: &str| v.get(key).is_some();
    let a = &v["appearance"];
    json!({
        "server":has("server"),"rules":has("rules"),"supervision":v.get("supervision").map(|s| rows(s, "boards").len()),
        "places":has("sites").then_some(places.len()),"coded":places.iter().filter(|p| !matches!(text(p, "code"), "" | "-")).count(),
        "located":places.iter().filter(|p| p["lat"].is_number() && p["lon"].is_number()).count(),
        "preprod":places.iter().filter(|p| is_preprod(p)).count(),
        "names":places.iter().take(NAMES).map(|p| text(p, "label")).collect::<Vec<_>>(),
        "display":a["display"].is_object(),"filters":a.get("filters").map(|f| f.as_array().map_or(0, Vec::len)),
        "widgets":a.get("widgets").map(|w| w.as_array().map_or(0, Vec::len)),
        "off":a["display"].is_object().then(|| ids(style(v)).into_iter().collect::<Vec<_>>()),
    })
}
/// Copies du dossier, avec les nombres qui aident à choisir.
pub(super) fn copies() -> Value {
    match master::copies() {
        Err(reason) => json!({"error":reason,"rows":[]}),
        Ok(list) => json!({"rows":list.iter().map(|c| {
            let read = c.value.as_ref().ok();
            json!({"name":c.name,"date":c.date,"size":c.size,"reason":c.value.as_ref().err(),
                "places":read.map(|v| rows(&v["sites"], "places").len()),
                "widgets":read.map(|v| rows(&v["appearance"], "widgets").len())})
        }).collect::<Vec<_>>()}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn file(places: &[(&str, &str)], off: &[&str]) -> Value {
        json!({"format":"WAPTEXT-Master-3","server":"https://secret.invalid",
            "sites":{"format":"WAPTEXT-Sites-1","places":places.iter().map(|(l, c)| json!({"label":l,"town":"","aliases":[],"code":c})).collect::<Vec<_>>()},
            "appearance":{"format":"WAPTEXT-affichage","version":1,"display":{"theme":"dark","pane":"none","disabled":off},"widgets":[]}})
    }
    fn counts(t: &Value, key: &str) -> [Option<u64>; 5] {
        let r = t.as_array().unwrap().iter().find(|r| r["key"] == key).unwrap();
        ["now", "next", "added", "changed", "removed"].map(|k| r[k].as_u64())
    }
    #[test]
    fn les_compteurs_et_rien_de_sensible() {
        let now = file(&[("Un", "AA"), ("Deux", "BB"), ("Trois", "CC")], &["tool.a"]);
        let next = file(&[("Un", "AA"), ("DEUX", "ZZ"), ("Quatre", "DD")], &["view.b", "tool.c"]);
        let t = table(&now, &next, Some(&next));
        assert_eq!(counts(&t, "sites"), [Some(3), Some(3), Some(1), Some(1), Some(1)]);
        assert_eq!(counts(&t, "disabled"), [Some(1), Some(2), Some(2), Some(0), Some(1)]);
        assert_eq!(counts(&t, "server"), [Some(1), Some(1), Some(0), Some(0), Some(0)]);
        assert!(!t.to_string().contains("secret") && !recap(&next).to_string().contains("secret"));
        // Une rubrique absente reste inchangée à l’import, et part lors d’un retour en arrière.
        let small = json!({"format":"WAPTEXT-Master-2","rules":{"siteMode":"name","offset":3,"width":2}});
        assert_eq!(counts(&table(&now, &now, Some(&small)), "sites"), [Some(3), None, None, None, None]);
        assert_eq!(counts(&table(&now, &small, None), "sites"), [Some(3), Some(0), Some(0), Some(0), Some(3)]);
        let many = file(&(0..14).map(|_| ("Lieu", "A")).collect::<Vec<_>>(), &[]);
        let t = table(&json!({}), &many, None);
        assert_eq!((t[1]["names"].as_array().unwrap().len(), &t[1]["more"]), (10, &json!(4)));
    }
    #[test]
    fn la_lecture_seule_ne_s_importe_pas() {
        let mut v = file(&[("Un", "AA")], &[]);
        v["appearance"]["display"]["readOnly"] = json!(true);
        v["appearance"]["display"]["optionDemain"] = json!(1);
        let list = sections(&v);
        let style = &list.iter().find(|s| s.0 == "style").unwrap().1;
        assert_eq!(style, &json!({"theme":"dark","pane":"none","disabled":[]}));
        assert_eq!(list.iter().map(|s| s.0).collect::<Vec<_>>(), ["sites", "server", "style", "pins"]);
    }
}
