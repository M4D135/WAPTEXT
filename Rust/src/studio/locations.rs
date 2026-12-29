//! Référentiel local. Seules les coordonnées et les règles de correspondance
//! sont portables. Pas de DN, de poste, de résultat de requête ou de profil.
use super::{escape as esc, Data};
use crate::{prefs, string};
pub(crate) use pesto::{attach, linked_codes, restore_preprod, unassigned_preprod};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
mod glpi;
mod maps;
#[cfg(any(not(windows), test))]
pub(crate) fn read_units(catalog: &mut pesto::Catalog) {
    catalog.unavailable();
}
#[cfg(all(windows, not(test)))]
pub(crate) fn read_units(catalog: &mut pesto::Catalog) {
    let profile = crate::enterprise::active();
    catalog.discover(
        &profile.domain,
        &profile.scope,
        crate::directory::reader::children,
    );
}
pub(crate) mod headquarters;
mod merge;
mod pattern;
mod pesto;
pub(crate) use merge::{project, Source};
pub(crate) use pesto::{coverage, Catalog, NEED_PLACES};

type Places = BTreeMap<String, Place>;
const INVALID: &str =
    "Référentiel non valide. Vérifiez le format des sites, les codes uniques et les coordonnées.";
const FMT: &str = "WAPTEXT-Sites-1";
#[derive(Clone, Debug)]
pub struct Place {
    pub label: String,
    pub town: String,
    pub coords: Option<(f64, f64)>,
}
fn normalize(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .filter(|c| c.is_alphanumeric())
        .map(|c| match c {
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'à' | 'â' | 'ä' => 'a',
            'û' | 'ü' | 'ù' => 'u',
            'ï' | 'î' => 'i',
            'ô' | 'ö' => 'o',
            'ç' => 'c',
            c => c,
        })
        .collect()
}
fn valid_code(s: &str) -> bool {
    (1..=8).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}
fn clean(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && !s.chars().any(|c| {
            c.is_control()
                || matches!(c,'<'|'>'|'\\'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
}
fn defaults() -> Value {
    if let Some(sites) = crate::master::sites() {
        return sites;
    }
    if !crate::enterprise::active().lab0 {
        return json!({"format":FMT,"places":[]});
    }
    json!({"format":FMT,"places":serde_json::from_str::<Value>(include_str!("lieux.json")).expect("Référentiel intégré")})
}
fn coords(r: &Value) -> Option<(f64, f64)> {
    let (lat, lon) = (r["lat"].as_f64()?, r["lon"].as_f64()?);
    (lat.abs() <= 90. && lon.abs() <= 180. && (lat != 0. || lon != 0.)).then_some((lat, lon))
}
pub(crate) fn prepare_import(base: &Value, texts: &[&str], mode: &str) -> Data {
    merge::combine(base, texts, mode)
}

pub(crate) fn is_preprod(row: &Value) -> bool {
    row["preprod"] == true || row["siteType"] == "preprod"
}

fn valid_rules(row: &Value) -> bool {
    let service = |v: &Value| v.as_str().is_some_and(|s| s.len() <= 6 && valid_code(s));
    if let Some(flag) = row.get("preprod") {
        if !flag.is_boolean()
            || row
                .get("siteType")
                .is_some_and(|kind| (kind == "preprod") != (flag == true))
        {
            return false;
        }
    }
    if row
        .get("siteType")
        .is_some_and(|kind| kind != "site" && kind != "preprod")
        || row
            .get("preprodService")
            .is_some_and(|v| !is_preprod(row) || !service(v))
    {
        return false;
    }
    if let Some(v) = row.get("services") {
        let mut seen = BTreeSet::new();
        return v.as_array().is_some_and(|list| {
            list.len() <= 256 && list.iter().all(|s| service(s) && seen.insert(string(s)))
        });
    }
    true
}
pub(crate) fn check(cfg: &Value) -> Result<(), String> {
    if cfg["format"] != FMT || cfg.as_object().map(|o| o.len()) != Some(2) {
        return Err(INVALID.into());
    }
    let mut codes = BTreeSet::new();
    let mut names = BTreeSet::new();
    let mut preprod = false;
    for r in cfg["places"]
        .as_array()
        .filter(|v| v.len() <= 250)
        .ok_or(INVALID)?
    {
        let valid = r.as_object().is_some_and(|o| {
            o.keys().all(|k| {
                matches!(
                    k.as_str(),
                    "label"
                        | "town"
                        | "aliases"
                        | "lat"
                        | "lon"
                        | "code"
                        | "preprod"
                        | "siteType"
                        | "services"
                        | "preprodService"
                        | "linkedCodes"
                )
            })
        });
        let key = normalize(string(&r["label"]));
        if is_preprod(r) && std::mem::replace(&mut preprod, true) {
            return Err("Plusieurs sites de préproduction. Vérifiez les correspondances.".into());
        }
        if !valid
            || !valid_rules(r)
            || !clean(string(&r["label"]))
            || !r["town"].as_str().is_some_and(|s| s.is_empty() || clean(s))
            || key.is_empty()
            || !names.insert(key)
            || (coords(r).is_none() && !(r["lat"].is_null() && r["lon"].is_null()))
            || !r["aliases"]
                .as_array()
                .is_some_and(|v| v.len() <= 48 && v.iter().all(|a| clean(string(a))))
        {
            return Err(INVALID.into());
        }
        if let Some(value) = r.get("code") {
            let c = value.as_str().ok_or(INVALID)?;
            if !c.is_empty() && c != "-" && (!valid_code(c) || !codes.insert(c)) {
                return Err(INVALID.into());
            }
        }
    }
    linked_codes(cfg)?;
    Ok(())
}
// Garder les anciennes données lisibles, avec leur indication de conflit.
// Refuser de nouvelles associations ambiguës lors d’un import ou d’une édition.
pub(crate) fn unambiguous(cfg: &Value) -> Result<(), String> {
    let mut keys = BTreeMap::new();
    for (i, row) in cfg["places"].as_array().ok_or(INVALID)?.iter().enumerate() {
        for name in row["aliases"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .chain([&row["label"]])
        {
            let k = normalize(string(name));
            if k.is_empty() || keys.insert(k, i).is_some_and(|j| i != j) {
                return Err(
                    "Libellé ou alias ambigu. Corrigez la correspondance avant validation.".into(),
                );
            }
        }
    }
    Ok(())
}
pub(crate) fn current(raw: Option<&str>) -> Data {
    if let Some(s) = raw {
        let stored: Value = serde_json::from_str(s).map_err(|_| INVALID)?;
        if stored["domain"] != crate::enterprise::active().domain
            || stored["lab0"] != crate::enterprise::active().lab0
        {
            return Ok(defaults());
        }
        let cfg = stored["data"].clone();
        check(&cfg)?;
        Ok(cfg)
    } else {
        Ok(defaults())
    }
}
const AMBIGUOUS_BINDING: &str = "Conflit à résoudre";
struct Binding {
    code: String,
    why: &'static str,
}
fn bindings(cfg: &Value, hosts: &[Value]) -> Vec<Binding> {
    let places = cfg["places"].as_array().unwrap();
    let mut labels: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    let mut manual = BTreeSet::new();
    for (i, p) in places.iter().enumerate() {
        if valid_code(string(&p["code"])) {
            manual.insert(string(&p["code"]));
        }
        if is_preprod(p) && string(&p["code"]).is_empty() {
            continue;
        }
        for l in p["aliases"].as_array().unwrap().iter().chain([&p["label"]]) {
            let n = normalize(string(l));
            if n.len() >= 3 {
                labels.entry(n).or_default().insert(i);
            }
        }
    }
    let mut choices = vec![BTreeSet::new(); places.len()];
    let mut matches: BTreeMap<&str, BTreeSet<usize>> = BTreeMap::new();
    for h in hosts {
        let c = string(&h["ouSite"]);
        if !valid_code(c) || manual.contains(c) {
            continue;
        }
        let Some(candidates) = labels.get(&normalize(string(&h["siteLabelOU"]))) else {
            continue;
        };
        for &i in candidates {
            choices[i].insert(c);
            matches.entry(c).or_default().insert(i);
        }
    }
    places
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let explicit = string(&p["code"]);
            let (code, why) = if explicit == "-" {
                ("", "Désactivé")
            } else if !explicit.is_empty() {
                (explicit, "Manuel")
            } else if is_preprod(p) {
                ("", "Préproduction · code à préciser")
            } else if choices[i].is_empty() {
                ("", "Sans correspondance")
            } else {
                let c = *choices[i].first().unwrap();
                if choices[i].len() == 1 && matches[c].len() == 1 {
                    (c, "Libellé de l’OU")
                } else {
                    ("", AMBIGUOUS_BINDING)
                }
            };
            Binding {
                code: code.into(),
                why,
            }
        })
        .collect()
}
fn resolve(cfg: &Value, hosts: &[Value]) -> (Places, String) {
    let mut map = Places::new();
    let mut mapped = 0;
    for (i, (r, b)) in cfg["places"]
        .as_array()
        .unwrap()
        .iter()
        .zip(bindings(cfg, hosts))
        .enumerate()
    {
        let key = if b.code.is_empty() {
            format!("@{:03}", i + 1)
        } else {
            mapped += 1;
            b.code
        };
        map.insert(
            key,
            Place {
                label: string(&r["label"]).into(),
                town: string(&r["town"]).into(),
                coords: coords(r),
            },
        );
    }
    let msg=format!("{mapped} lieux associés sur {} · Référentiel local. Les codes sans correspondance restent dans la liste.",map.len());
    (map, msg)
}
fn reference() -> Data {
    prefs::site_data().and_then(|v| current(v.as_deref()))
}
pub fn load(hosts: &[Value]) -> (Places, String) {
    match reference() {
        Ok(ref cfg) => resolve(cfg, hosts),
        Err(_) => {
            let (map, _) = resolve(&defaults(), hosts);
            (
                map,
                "Préférences de sites illisibles. Référentiel intégré utilisé temporairement."
                    .into(),
            )
        }
    }
}
pub fn enrich(hosts: &mut [Value]) {
    let cfg = reference().unwrap_or_else(|_| defaults());
    enrich_with(&cfg, hosts);
}
// Le profil a choisi le code source sur le relevé initial. Ne pas repartir
// du site cible lors d'un deuxième changement (déplacement ou retrait du lien).
fn source(h: &Value) -> &str {
    string(h.get("siteBeforeLink").unwrap_or(&h["businessSite"]))
}
fn destination<'a>(h: &'a Value, links: &BTreeMap<&str, &'a str>) -> &'a str {
    let code = source(h);
    if links.is_empty() {
        return code;
    }
    links
        .get(code.to_ascii_uppercase().as_str())
        .copied()
        .unwrap_or(code)
}
fn counts<'a>(cfg: &'a Value, hosts: &'a [Value]) -> BTreeMap<&'a str, usize> {
    let links = linked_codes(cfg).unwrap_or_default();
    let mut result = BTreeMap::new();
    for h in hosts {
        *result.entry(destination(h, &links)).or_default() += 1;
    }
    result
}
fn unmapped(cfg: &Value, hosts: &[Value]) -> Vec<usize> {
    let (map, _) = resolve(cfg, hosts);
    let links = linked_codes(cfg).unwrap_or_default();
    hosts
        .iter()
        .enumerate()
        .filter(|(_, h)| {
            map.get(destination(h, &links))
                .and_then(|p| p.coords)
                .is_none()
        })
        .map(|(i, _)| i)
        .collect()
}
fn enrich_with(cfg: &Value, hosts: &mut [Value]) {
    update(cfg, hosts, None);
}
pub(crate) fn refresh(cfg: &Value, hosts: &mut [Value]) -> Value {
    let mut changed = Vec::new();
    update(cfg, hosts, Some(&mut changed));
    Value::Array(changed)
}
fn update(cfg: &Value, hosts: &mut [Value], mut changed: Option<&mut Vec<Value>>) {
    let (places, _) = resolve(cfg, hosts);
    let links = linked_codes(cfg).unwrap_or_default();
    for (i, h) in hosts.iter_mut().enumerate() {
        let code = source(h);
        let target = destination(h, &links);
        let origin = string(h.get("originBeforeLink").unwrap_or(&h["siteOrigin"]));
        let linked = target != code;
        let new_origin = if linked {
            format!(
                "{origin} · Rattachement {} → {target}",
                code.to_ascii_uppercase()
            )
        } else {
            origin.to_owned()
        };
        let p = places.get(target);
        let name = p.map_or("", |v| v.label.as_str());
        let town = p.map_or("", |v| v.town.as_str());
        if let Some(delta) = changed.as_mut() {
            if target != string(&h["businessSite"])
                || new_origin != string(&h["siteOrigin"])
                || name != string(&h["siteName"])
                || town != string(&h["siteTown"])
            {
                delta.push(json!([i, target, new_origin, name, town]));
            }
        }
        let base = linked.then(|| (json!(code), json!(origin)));
        let target = json!(target);
        let Some(row) = h.as_object_mut() else {
            continue;
        };
        if let Some((code, origin)) = base {
            row.insert("siteBeforeLink".into(), code);
            row.insert("originBeforeLink".into(), origin);
        } else {
            row.remove("siteBeforeLink");
            row.remove("originBeforeLink");
        }
        row.insert("businessSite".into(), target);
        row.insert("siteOrigin".into(), json!(new_origin));
        if p.is_some() {
            row.insert("siteName".into(), json!(name));
            row.insert("siteTown".into(), json!(town));
        } else {
            row.remove("siteName");
            row.remove("siteTown");
        }
    }
}
#[derive(Default)]
pub struct State {
    shown: Option<Value>,
    pending: Option<(Value, Value)>,
    previous: Option<(Value, Value)>,
}
fn index(input: &Value, n: usize) -> Result<usize, String> {
    string(&input["key"])
        .parse::<usize>()
        .ok()
        .filter(|&i| i < n)
        .ok_or_else(|| "Sélectionnez un site.".to_owned())
}
fn edited(mut cfg: Value, input: &Value) -> Data {
    let n = cfg["places"].as_array().ok_or(INVALID)?.len();
    let i = if string(&input["key"]) == "new" {
        n
    } else {
        index(input, n)?
    };
    let list = cfg["places"].as_array_mut().ok_or(INVALID)?;
    let code = string(&input["code"]).to_ascii_uppercase();
    if valid_code(&code)
        && list
            .iter()
            .enumerate()
            .any(|(j, r)| j != i && r["code"] == code)
    {
        return Err(
            "Ce code est déjà attribué. Modifiez le lieu concerné avant de le réaffecter.".into(),
        );
    }
    let number = |k: &str| -> Result<Option<f64>, &str> {
        if string(&input[k]).is_empty() {
            return Ok(None);
        }
        string(&input[k])
            .replace(',', ".")
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite())
            .map(Some)
            .ok_or("Latitude ou longitude invalide.")
    };
    let aliases: Vec<_> = string(&input["aliases"])
        .split('|')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let mut p = json!({"label":string(&input["label"]),"town":string(&input["town"]),"aliases":aliases,"lat":number("lat")?,"lon":number("lon")?,"code":code});
    // L’édition géographique ne transmet pas les services importés. Les
    // anciens formulaires peuvent encore les renseigner explicitement.
    let prior = list.get(i).unwrap_or(&Value::Null);
    // Une liste encodée peut contenir une barre littérale. Ne pas scinder
    // un alias importé lorsque seule une autre colonne est modifiée.
    if prior["aliases"].is_array() && string(&input["aliases"]) == joined(&prior["aliases"]) {
        p["aliases"] = prior["aliases"].clone();
    }
    for k in merge::RULES {
        if let Some(value) = prior.get(k) {
            p[k] = value.clone();
        }
    }
    if let Some(kind) = input.get("siteType") {
        if !matches!(kind.as_str(), Some("" | "site" | "preprod")) {
            return Err(INVALID.into());
        }
        if kind != category(prior) {
            if kind == "" {
                p.as_object_mut().unwrap().remove("preprod");
                p.as_object_mut().unwrap().remove("siteType");
            } else {
                p["siteType"] = kind.clone();
                p["preprod"] = json!(kind == "preprod");
            }
        }
    }
    for key in ["services", "linkedCodes"] {
        let Some(raw) = input.get(key) else {
            continue;
        };
        let codes = raw
            .as_str()
            .ok_or(INVALID)?
            .split(|c: char| {
                matches!(c, '|' | ',' | ';') || (key == "linkedCodes" && c.is_whitespace())
            })
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_ascii_uppercase)
            .collect::<Vec<_>>();
        if codes.is_empty() {
            p.as_object_mut().unwrap().remove(key);
        } else {
            p[key] = json!(codes);
        }
    }
    // Le service de préproduction appartient au type du lieu. Lors d’un
    // changement de type, un ancien formulaire peut renvoyer sa valeur initiale.
    let leaving_preprod = is_preprod(prior) && !is_preprod(&p);
    if leaving_preprod {
        p.as_object_mut().unwrap().remove("preprodService");
    }
    if let Some(raw) = input.get("preprodService") {
        let service = raw.as_str().ok_or(INVALID)?.trim().to_ascii_uppercase();
        if service.is_empty() {
            p.as_object_mut().unwrap().remove("preprodService");
        } else if is_preprod(&p) {
            p["preprodService"] = json!(service);
        } else if !leaving_preprod || prior["preprodService"] != service {
            return Err(INVALID.into());
        }
    }
    if i == n {
        list.push(p)
    } else {
        list[i] = p
    }
    check(&cfg)?;
    unambiguous(&cfg)?;
    Ok(cfg)
}
fn category(p: &Value) -> &'static str {
    if is_preprod(p) {
        "preprod"
    } else if p["siteType"] == "site" || p["preprod"] == false {
        "site"
    } else {
        ""
    }
}
fn joined(values: &Value) -> String {
    values
        .as_array()
        .into_iter()
        .flatten()
        .map(string)
        .collect::<Vec<_>>()
        .join(" | ")
}
fn editor(html: &mut String, p: &Value, i: &str) {
    let val = |k: &str| p[k].as_f64().map(|v| v.to_string()).unwrap_or_default();
    let _ = write!(html, r#"<form class="stack"><div class="ws-grid">"#);
    for (key, label, v) in [
        ("code", "Code site", string(&p["code"])),
        ("label", "Site", string(&p["label"])),
        ("town", "Commune", string(&p["town"])),
        ("lat", "Latitude", &val("lat")),
        ("lon", "Longitude", &val("lon")),
        ("aliases", "Alias séparés par |", &joined(&p["aliases"])),
        (
            "linkedCodes",
            "Codes rattachés à ce site",
            &joined(&p["linkedCodes"]),
        ),
    ] {
        let _ = write!(
            html,
            r#"<label class="field"><span>{label}</span><input autocomplete="off" name="{key}" value="{}" maxlength="{}"></label>"#,
            esc(v),
            if key == "code" {
                8
            } else if key == "linkedCodes" {
                352
            } else if key == "aliases" {
                6400
            } else {
                128
            }
        );
    }
    html.push_str(r#"<label class="field"><span>Type de site</span><select name="siteType">"#);
    for (key, label) in [
        ("", "Non précisé"),
        ("site", "Site standard"),
        ("preprod", "Préproduction"),
    ] {
        let _ = write!(
            html,
            r#"<option value="{key}"{}>{label}</option>"#,
            if category(p) == key { " selected" } else { "" }
        );
    }
    html.push_str("</select></label>");
    let _ = write!(
        html,
        r#"</div><small>Les postes des codes rattachés rejoignent ce site dans les vues et les lots. Indiquez le code du site et jusqu’à 32 codes sources séparés par un espace, une virgule, un point-virgule ou |. Laissez vide pour ne rien regrouper.</small><small>Code de 1 à 8 lettres ou chiffres. Laissez vide pour la détection par OU. Un tiret exclut ce lieu de la détection. Les deux coordonnées peuvent rester vides.</small><div class="actions"><button class="gradient" data-op="editPlace" data-key="{i}">Vérifier les changements</button></div></form>"#
    );
}
// Une permutation des lignes n’est pas une suppression. Le nom normalisé
// sert d'identité de lieu, indépendamment de la position de la ligne.
pub(crate) fn changes(html: &mut String, before: &Value, after: &Value) {
    let mut old = BTreeMap::new();
    for row in before["places"].as_array().unwrap() {
        old.insert(normalize(string(&row["label"])), row);
    }
    let mut details = String::new();
    let (mut added, mut changed, mut unchanged) = (0, 0, 0);
    for row in after["places"].as_array().unwrap() {
        let name = string(&row["label"]);
        match old.remove(&normalize(name)) {
            None => {
                added += 1;
                let _ = write!(details, "<li>Ajout · {}</li>", esc(name));
            }
            Some(prev) if prev == row => unchanged += 1,
            Some(prev) => {
                let has_services =
                    |r: &Value| r["services"].as_array().is_some_and(|v| !v.is_empty());
                let fields = [
                    ("label", "nom"),
                    ("town", "commune"),
                    ("code", "code"),
                    ("linkedCodes", "codes rattachés"),
                    ("aliases", "alias"),
                    ("siteType", "type de site"),
                    ("preprod", "préproduction"),
                    ("preprodService", "service de préproduction"),
                    ("services", "codes service"),
                    ("lat", "latitude"),
                    ("lon", "longitude"),
                ]
                .into_iter()
                .filter(|(k, _)| *k != "services" || has_services(prev) || has_services(row))
                .filter_map(|(k, label)| (prev[k] != row[k]).then_some(label))
                .collect::<Vec<_>>()
                .join(", ");
                if fields.is_empty() {
                    unchanged += 1;
                } else {
                    changed += 1;
                    let _ = write!(details, "<li>Modification · {} · {fields}</li>", esc(name));
                }
            }
        }
    }
    for row in old.values() {
        let _ = write!(details, "<li>Retrait · {}</li>", esc(string(&row["label"])));
    }
    let _ = write!(
        html,
        r#"<div class="ws-alert">Aperçu des lieux · Ajouts {added} · Modifications {changed} · Retraits {} · Inchangés {unchanged}</div>"#,
        old.len()
    );
    // Afficher le sens de chaque rattachement, y compris si un code change
    // de destination ou si une fiche disparaît du nouveau référentiel.
    if let (Ok(previous), Ok(next)) = (linked_codes(before), linked_codes(after)) {
        let sources = previous
            .keys()
            .chain(next.keys())
            .copied()
            .collect::<BTreeSet<_>>();
        let mut rows = String::new();
        let mut count = 0;
        for source in sources {
            if previous.get(source) == next.get(source) {
                continue;
            }
            count += 1;
            let _ = write!(
                rows,
                r#"<tr><th scope="row">{}</th><td>{}</td><td>{}</td></tr>"#,
                esc(source),
                esc(previous.get(source).copied().unwrap_or("—")),
                esc(next.get(source).copied().unwrap_or("—"))
            );
        }
        if count > 0 {
            let _ = write!(
                html,
                r#"<details><summary>Rattachements modifiés ({count})</summary><div class="ws-scroll"><table><thead><tr><th>Code source</th><th>Site avant</th><th>Site après</th></tr></thead><tbody>{rows}</tbody></table></div></details>"#
            );
        }
    }
    fn staging(v: &Value) -> Option<&Value> {
        v["places"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|r| is_preprod(r))
    }
    let (a, b) = (staging(before), staging(after));
    if a.is_some() || b.is_some() {
        let service_changed =
            a.and_then(|r| r.get("preprodService")) != b.and_then(|r| r.get("preprodService"));
        let summary = |place: Option<&Value>| {
            let Some(row) = place else {
                return "Aucune".to_owned();
            };
            let code = match string(&row["code"]) {
                "" | "-" => "à préciser",
                code => code,
            };
            let mut text = format!("{} · site {code}", string(&row["label"]));
            let service = string(&row["preprodService"]);
            if service_changed && !service.is_empty() {
                let _ = write!(text, " · service {service}");
            }
            text
        };
        let _ = write!(
            html,
            r#"<div class="ws-alert"><strong>Préproduction</strong><p>Avant · {}</p><p>Après · {}</p><small>Ces indications ne déclenchent aucune opération sur un poste ou dans l’annuaire.</small></div>"#,
            esc(&summary(a)),
            esc(&summary(b))
        );
    }
    if !details.is_empty() {
        let _ = write!(
            html,
            r#"<details><summary>Détail des différences</summary><div class="ws-scroll"><ul>{details}</ul></div></details>"#
        );
    }
}

// Une ancienne configuration peut avoir identifié la préproduction sans
// fournir sa destination. Réutiliser les correspondances déjà calculées et
// le même choix du siège qu’à l’import. Ne jamais écrire à l’ouverture.
fn preprod_choice(cfg: &Value, bindings: &[Binding], selected: Option<&str>) -> Data {
    let source = unassigned_preprod(cfg).ok_or("Aucune préproduction à rattacher.")?;
    let links = linked_codes(cfg)?;
    let mut candidate = cfg.clone();
    for (row, b) in candidate["places"]
        .as_array_mut()
        .ok_or(INVALID)?
        .iter_mut()
        .zip(bindings)
    {
        if !b.code.is_empty() {
            row["code"] = json!(b.code);
        } else if b.why == AMBIGUOUS_BINDING {
            row["code"] = json!("-");
        }
    }
    let suggested = headquarters::suggest(&mut candidate, None, "")?;
    let mut options = String::new();
    for (i, p) in candidate["places"]
        .as_array()
        .ok_or(INVALID)?
        .iter()
        .enumerate()
    {
        let code = string(&p["code"]);
        if !valid_code(code)
            || code == source
            || links.contains_key(code)
            || coords(p).is_none()
            || p["linkedCodes"].as_array().is_some_and(|c| c.len() >= 32)
        {
            continue;
        }
        if selected == Some(code) {
            // Seul le code choisi devient explicite. Les autres lieux
            // continuent à suivre les OU et les règles de leur profil.
            let mut next = cfg.clone();
            next["places"][i]["code"] = json!(code);
            attach(&mut next, source, code)?;
            check(&next)?;
            unambiguous(&next)?;
            return Ok(next);
        }
        let auto = if suggested.as_deref() == Some(code) {
            " selected"
        } else {
            ""
        };
        let _ = write!(
            options,
            r#"<option value="{code}"{auto}>{code} · {}</option>"#,
            esc(string(&p["label"]))
        );
    }
    if selected.is_some() {
        return Err("Choisissez une destination avec un code et des coordonnées valides.".into());
    }
    Ok(json!(options))
}

fn preprod_notice(
    html: &mut String,
    cfg: &Value,
    bindings: &[Binding],
    counts: &BTreeMap<&str, usize>,
) -> Result<(), String> {
    let Some(source) = unassigned_preprod(cfg) else {
        return Ok(());
    };
    if cfg["places"]
        .as_array()
        .ok_or(INVALID)?
        .iter()
        .any(|r| is_preprod(r) && coords(r).is_some())
    {
        return Ok(());
    }
    let options = preprod_choice(cfg, bindings, None)?;
    let count = counts.get(source).copied().unwrap_or_default();
    let _ = write!(
        html,
        r#"<div class="ws-alert"><strong>Préproduction {source} détectée · {count} postes</strong><p>Aucun site de destination ni coordonnées propres. Le code seul ne permet pas de localiser ces postes.</p>"#
    );
    if let Some(list) = options.as_str().filter(|v| !v.is_empty()) {
        let _ = write!(
            html,
            r#"<form class="ws-row"><label class="field"><span>Site de destination</span><select name="target"><option value="">Choisir un lieu</option>{list}</select></label><button class="outline" data-op="linkPreprod">Vérifier le rattachement</button></form>"#
        );
    } else {
        html.push_str("<p>Vérifiez le code site et les coordonnées du lieu de destination.</p>");
    }
    html.push_str("</div>");
    Ok(())
}

impl State {
    pub fn run(&mut self, input: &Value, hosts: &[Value]) -> Data {
        let op = string(&input["op"]);
        if op == "googleMaps" {
            maps::search(input["query"].as_str().unwrap_or_default())?;
            return Ok(json!({"mapsOpened":true}));
        }
        // Un échec de lecture ou un second aperçu invalide la confirmation précédente.
        let pending = self.pending.take();
        let raw = prefs::site_data()?;
        let mut cfg = current(raw.as_deref())?;
        if self
            .previous
            .as_ref()
            .is_some_and(|(saved, _)| saved != &cfg)
        {
            self.previous = None;
        }
        if matches!(
            op,
            "copyPlace" | "deletePlace" | "editPlace" | "linkPreprod"
        ) && self.shown.as_ref().is_some_and(|shown| shown != &cfg)
        {
            return Err(
                "Le référentiel a changé. Rouvrez les lieux avant de modifier cette fiche.".into(),
            );
        }
        let mut copy = None;
        let mut note = String::new();
        let mut result = json!({});
        match op {
            "open" | "cancelPlaces" => self.pending = None,
            "exportPlaces" => {
                result["export"] = json!(serde_json::to_string_pretty(&cfg).map_err(|_| INVALID)?)
            }
            "importPlaces" => {
                self.pending = None;
                #[cfg(windows)]
                {
                    let path = crate::native::pick("portable")?;
                    let text = crate::desktop::import(&path)?;
                    let mode = input["mode"].as_str().unwrap_or("complete");
                    let value = merge::combine_with(&cfg, &[&text], mode, |catalog| {
                        read_units(catalog);
                        if let Some(status) = catalog.directory_status() {
                            note.push_str(status);
                        }
                    })?;
                    if value == cfg {
                        if !note.is_empty() {
                            note.push(' ');
                        }
                        note.push_str("Le référentiel reste identique avec cette stratégie. Aucun changement à confirmer.")
                    } else {
                        self.pending = Some((cfg.clone(), value))
                    }
                }
                #[cfg(not(windows))]
                return Err("Import réservé à Windows.".into());
            }
            "restorePlaces" => {
                self.pending = Some(
                    self.previous
                        .clone()
                        .ok_or("Aucune version précédente dans cette session.")?,
                );
            }
            "defaultPlaces" => self.pending = Some((cfg.clone(), defaults())),
            "linkPreprod" => {
                let next =
                    preprod_choice(&cfg, &bindings(&cfg, hosts), Some(string(&input["target"])))?;
                self.pending = Some((cfg.clone(), next));
            }
            "copyPlace" | "deletePlace" => {
                let rows = cfg["places"].as_array().ok_or(INVALID)?;
                let i = index(input, rows.len())?;
                let row = &rows[i];
                let label = string(&row["label"]);
                if op == "copyPlace" {
                    // Les identifiants, les alias et les liaisons restent au lieu d'origine.
                    copy = Some(json!({"town":row["town"],"lat":row["lat"],"lon":row["lon"]}));
                    note = format!("Copie de « {label} ». Choisissez un autre nom et vérifiez le code site. Les alias et les rattachements restent sur la fiche d’origine.");
                } else {
                    let code = &bindings(&cfg, hosts)[i].code;
                    let count = if code.is_empty() {
                        0
                    } else {
                        counts(&cfg, hosts).get(code.as_str()).copied().unwrap_or(0)
                    };
                    let links = row["linkedCodes"].as_array().map_or(0, Vec::len);
                    note = format!("Supprimer le lieu « {label} » ? Postes associés actuellement · {count}. Codes rattachés à retirer · {links}. Aucun poste ne sera supprimé. Le tableau présente le résultat après suppression.");
                    let mut after = cfg.clone();
                    after["places"].as_array_mut().ok_or(INVALID)?.remove(i);
                    check(&after)?;
                    self.pending = Some((cfg.clone(), after));
                }
            }
            "editPlace" => self.pending = Some((cfg.clone(), edited(cfg.clone(), input)?)),
            "applyPlaces" => {
                let (before, after) = pending.ok_or("Prévisualisez le changement.")?;
                if before != cfg {
                    return Err(
                        "Le référentiel a changé dans une autre fenêtre. Recommencez.".into(),
                    );
                }
                check(&after)?;
                if crate::master::writable() {
                    unambiguous(&after)?;
                    crate::master::save(&[("sites", &after)])?;
                } else {
                    prefs::save_site_data(raw.as_deref(), &json!({"domain":crate::enterprise::active().domain,"lab0":crate::enterprise::active().lab0,"data":after}).to_string())?;
                }
                self.previous = Some((after.clone(), before));
                cfg = after;
                result["savedSites"] = cfg.clone();
                note = if crate::master::writable() {
                    "Référentiel enregistré dans WAPTEXT-Master.json. Rattachements et noms des lieux mis à jour sur le relevé courant.".into()
                } else {
                    "Référentiel mis à jour. Rattachements et noms des lieux mis à jour sur le relevé courant.".into()
                };
            }
            "unmapped" => {
                let ids = unmapped(&cfg, hosts);
                if ids.is_empty() {
                    return Err("Tous les postes sont localisés.".into());
                }
                result["focus"] = json!(ids);
                result["label"] = json!("Postes hors carte");
            }
            _ => return Err("Action sites inconnue.".into()),
        }
        let preview = self.pending.as_ref().map(|(_, after)| after);
        let shown = preview.unwrap_or(&cfg);
        let places = shown["places"].as_array().ok_or(INVALID)?;
        let bindings = bindings(shown, hosts);
        let counts = counts(shown, hosts);
        let destinations = linked_codes(shown)?;
        let mut transferred = BTreeMap::new();
        if !destinations.is_empty() {
            for h in hosts {
                *transferred
                    .entry(source(h).to_ascii_uppercase())
                    .or_insert(0usize) += 1;
            }
        }
        let points = places
            .iter()
            .filter_map(|p| coords(p).map(|xy| (string(&p["code"]), xy)))
            .collect::<BTreeMap<_, _>>();
        let mut missing = counts.clone();
        let mut html = String::from(
            r#"<div class="stack"><section class="card tint"><div class="between"><h2>Correspondances entre WAPT et les lieux</h2><button class="soft" data-view="Terrain">Sites et carte</button></div><p>Le profil d’entreprise détermine le code métier. Chaque OU de site relie son code au nom ou à un alias du référentiel. En cas d’ambiguïté, attribuez un code manuellement. Aucun changement dans Active Directory.</p>"#,
        );
        if !note.is_empty() {
            let _ = write!(html, "<p>{}</p>", esc(&note));
        }
        if preview.is_some() {
            changes(&mut html, &cfg, shown);
            let confirm = if op == "deletePlace" {
                "Confirmer la suppression"
            } else {
                "Confirmer les changements"
            };
            let _ = write!(
                html,
                r#"<div class="actions"><button class="gradient" data-op="applyPlaces">{confirm}</button><button class="outline" data-op="cancelPlaces">Annuler</button></div>"#
            );
        } else {
            preprod_notice(&mut html, shown, &bindings, &counts)?;
            if self.previous.is_some() {
                html.push_str(r#"<div class="actions"><button class="outline" data-op="restorePlaces">Revoir la version précédente</button></div>"#);
            }
            html.push_str(r#"<form class="ws-row"><label class="field"><span>Fusion des sites</span><select name="mode"><option value="complete">Compléter les champs vides et les alias</option><option value="keep">Garder les fiches existantes</option><option value="replace">Remplacer les fiches en conflit</option><option value="all">Remplacer tout le référentiel</option></select></label><button class="outline" data-op="importPlaces">Importer des sites</button><button class="outline" data-op="exportPlaces">Exporter les sites</button><button class="link" data-op="defaultPlaces">Rétablir les lieux d’origine</button></form><details><summary>Formats et règles d’import</summary><small>Choisissez un export WAPTEXT, une configuration JSON de sites et de préproduction, un référentiel de codes ou un CSV de sites et communes. Les noms et les alias doivent correspondre littéralement ou partager un code unique. Les trois premières options ajoutent les nouveaux lieux. Le CSV conserve les codes et les règles des lieux reconnus. Si la préproduction est sans parent, vérifiez le rattachement au siège unique. Son code peut être déduit du début du nom. Les motifs, chemins d’annuaire et contacts sont exclus.</small></details>"#);
            if let Some(seed) = copy {
                html.push_str(r#"<details open><summary>Dupliquer le lieu</summary>"#);
                editor(&mut html, &seed, "new");
                html.push_str(
                    r#"<button class="outline" data-op="cancelPlaces">Annuler la copie</button>"#,
                );
            } else {
                html.push_str("<details><summary>Ajouter un lieu</summary>");
                editor(&mut html, &Value::Null, "new");
            }
            html.push_str("</details>");
        }
        html.push_str(r#"</section><section class="card"><div class="ws-scroll"><table data-places><thead><tr><th>Site</th><th>Commune</th><th>Code site</th><th>Origine</th><th>Postes</th><th>Latitude · Longitude</th><th>Rattachements</th><th>Règle</th></tr></thead><tbody>"#);
        for (i, (p, b)) in places.iter().zip(bindings).enumerate() {
            let n = if b.code.is_empty() {
                0
            } else {
                if coords(p).is_some() {
                    missing.remove(b.code.as_str()).unwrap_or(0)
                } else {
                    counts.get(b.code.as_str()).copied().unwrap_or(0)
                }
            };
            let target = destinations.get(b.code.as_str()).copied();
            let point = match target {
                Some(to) => points.get(to).copied(),
                None => coords(p),
            };
            let display = match (point, target) {
                (Some((x, y)), _) => format!("{x:.6} · {y:.6}"),
                (None, Some(to)) => format!("À localiser sur {to}"),
                (None, None) => "À localiser".to_owned(),
            };
            let _=write!(html,"<tr><td><strong>{}</strong></td><td>{}</td><td>{}</td><td>{}</td><td>{n}</td><td>{display}</td><td>",esc(string(&p["label"])),esc(string(&p["town"])),if b.code.is_empty(){"—"}else{&b.code},b.why);
            let links = joined(&p["linkedCodes"]);
            if is_preprod(p) {
                html.push_str("<strong>Préproduction</strong>");
            } else if links.is_empty() && target.is_none() {
                html.push_str("—");
            }
            if let Some(to) = target {
                let total = transferred.get(&b.code).copied().unwrap_or_default();
                let _ = write!(
                    html,
                    "<p>{} → {to} · {total} postes comptés sur {to}</p>",
                    b.code
                );
            } else if !links.is_empty() {
                let _ = write!(html, "<p>{}</p>", esc(&links));
            }
            let _ = write!(
                html,
                r#"</td><td data-sort-value="{}">"#,
                esc(&joined(&p["aliases"]))
            );
            if preview.is_none() {
                html.push_str("<details><summary>Modifier</summary>");
                editor(&mut html, p, &i.to_string());
                let _ = write!(
                    html,
                    r#"<div class="actions"><button class="outline" data-op="copyPlace" data-key="{i}">Dupliquer</button><button class="outline" data-op="deletePlace" data-key="{i}">Supprimer</button></div></details>"#
                );
            } else {
                let _ = write!(html, "{}", esc(&joined(&p["aliases"])));
            }
            html.push_str("</td></tr>");
        }
        html.push_str("</tbody></table></div>");
        if !missing.is_empty() {
            let list = missing
                .iter()
                .map(|(code, n)| {
                    format!(
                        "{} · {n}",
                        if code.is_empty() {
                            "Indéterminé".into()
                        } else {
                            esc(code)
                        }
                    )
                })
                .collect::<Vec<_>>()
                .join("   /   ");
            let _ = write!(
                html,
                r#"<div class="ws-alert"><strong>{} postes sans coordonnées associées</strong><p>{list}</p></div>"#,
                missing.values().sum::<usize>()
            );
            if preview.is_none() {
                html.push_str(r#"<div class="actions"><button class="soft" data-op="unmapped">Afficher dans Postes</button></div>"#);
            }
        }
        html.push_str("</section></div>");
        self.shown = Some(cfg);
        result["html"] = json!(html);
        Ok(result)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn differences_independantes_de_l_ordre_et_reprise() {
        let mut state = State::default();
        let mut earlier = defaults();
        let list = earlier["places"].as_array_mut().unwrap();
        list.reverse();
        list.pop();
        list[0]["town"] = json!("Centre");
        state.previous = Some((defaults(), earlier));
        let out = state.run(&json!({"op":"restorePlaces"}), &[]).unwrap();
        assert!(
            string(&out["html"]).contains("Ajouts 0 · Modifications 1 · Retraits 1 · Inchangés 24")
        );
        assert!(state
            .run(
                &json!({"op":"editPlace","key":"0","label":"Test","lat":"NaN","lon":"NaN"}),
                &[]
            )
            .is_err());
        assert!(state.pending.is_none());
        state.previous = Some((json!({}), defaults()));
        assert!(state.run(&json!({"op":"restorePlaces"}), &[]).is_err());
    }
    #[test]
    fn defauts_et_alias() {
        let cfg = defaults();
        check(&cfg).unwrap();
        let mut h = vec![
            json!({"ou":"OU=ASTRAL-VA,OU=SITES,OU=Postes","name":"p990001va808010","site":"Default-First-Site-Name"}),
            json!({"name":"p990001va808011"}),
        ];
        for r in &mut h {
            crate::sites::annotate(r);
        }
        let (places, _) = resolve(&cfg, &h);
        assert_eq!(places.len(), 26);
        assert_eq!(places["VA"].label, "Véga Atelier");
        assert_eq!(places["VA"].town, "Démo Albéa");
        enrich(&mut h);
        assert_eq!(h[1]["siteName"], "Véga Atelier");
    }
    #[test]
    fn pas_de_raccord_sur_simples_initiales_ou_conflit() {
        let mut h = vec![
            json!({"ouSite":"VA","siteLabelOU":"Astral"}),
            json!({"ouSite":"VA","siteLabelOU":"Pavillon Azur"}),
        ];
        let cfg = defaults();
        assert!(!resolve(&cfg, &h).0.contains_key("VA"));
        h[1] = json!({"ouSite":"XX","siteLabelOU":"Astral"});
        assert!(!resolve(&cfg, &h).0.contains_key("XX"));
        let next=edited(cfg.clone(),&json!({"key":"0","label":"Véga Atelier","aliases":"Astral","town":"Démo Albéa","lat":"43,56","lon":"5.13","code":"va"})).unwrap();
        assert_eq!(resolve(&next, &h).0["VA"].label, "Véga Atelier");
        assert!(edited(
            cfg,
            &json!({"key":"0","label":"Test","town":"Ville","lat":"99","lon":"5","code":"XX"})
        )
        .is_err());
    }
    #[test]
    fn configuration_sans_donnees_de_parc() {
        let mut state = State::default();
        let hosts = vec![json!({"name":"PERSONNEL","uuid":"abcdef"})];
        let v = state.run(&json!({"op":"exportPlaces"}), &hosts).unwrap();
        let t = string(&v["export"]);
        assert!(!t.contains("PERSONNEL") && !t.contains("abcdef"));
        check(&serde_json::from_str(t).unwrap()).unwrap();
        assert!(state.run(&json!({"op":"applyPlaces"}), &hosts).is_err());
    }

    fn sample_links() -> Value {
        json!({"format":FMT,"places":[
            {"label":"Alpha","town":"Ville","aliases":[],"code":"AA","linkedCodes":["BB"]},
            {"label":"Beta","town":"","aliases":[],"code":"BB"},
            {"label":"Gamma","town":"","aliases":[],"code":"CC"}
        ]})
    }
    #[test]
    fn preproduction_detectee_sans_destination_puis_reparee_sans_ressaisie() {
        let mut cfg = sample_links();
        cfg["places"][0]["lat"] = json!(46.5);
        cfg["places"][0]["lon"] = json!(3.0);
        cfg["places"][0]["aliases"] = json!(["Siège"]);
        cfg["places"][2]["preprod"] = json!(true);
        let hosts = vec![json!({"businessSite":"CC","siteOrigin":"Nom"}); 3];
        let b = bindings(&cfg, &hosts);
        let mut html = String::new();
        preprod_notice(&mut html, &cfg, &b, &counts(&cfg, &hosts)).unwrap();
        assert!(html.contains("Préproduction CC détectée · 3 postes"));
        assert!(html.contains(r#"value="AA" selected"#));
        assert!(unassigned_preprod(&cfg).is_some());
        for invalid in ["", "CC", "BB", "XX"] {
            assert!(preprod_choice(&cfg, &b, Some(invalid)).is_err());
        }
        let next = preprod_choice(&cfg, &b, Some("AA")).unwrap();
        assert_eq!(next["places"][0]["linkedCodes"], json!(["BB", "CC"]));
        assert!(unmapped(&next, &hosts).is_empty());
        let mut screen = State {
            previous: Some((defaults(), next)),
            ..Default::default()
        };
        let preview = screen.run(&json!({"op":"restorePlaces"}), &hosts).unwrap();
        let html = string(&preview["html"]);
        assert!(html.contains("CC → AA · 3 postes comptés sur AA"));
        assert!(!html.contains("postes sans coordonnées associées"));
        assert!(html.contains("<td>0</td><td>46.500000 · 3.000000</td><td><strong>Préproduction"));
    }
    #[test]
    fn proposition_du_siege_prefere_le_code_de_l_ou_et_ne_fige_pas_les_autres_lieux() {
        let mut cfg = sample_links();
        let parent = &mut cfg["places"][0];
        parent.as_object_mut().unwrap().remove("linkedCodes");
        parent["aliases"] = json!(["Siège"]);
        parent["lat"] = json!(48.);
        parent["lon"] = json!(2.);
        parent["code"] = json!("");
        cfg["places"][1]["code"] = json!("");
        cfg["places"][2]["preprod"] = json!(true);
        let hosts = [
            json!({"ouSite":"ZX","siteLabelOU":"Alpha"}),
            json!({"ouSite":"QZ","siteLabelOU":"Beta"}),
        ];
        let b = bindings(&cfg, &hosts);
        let options = preprod_choice(&cfg, &b, None).unwrap();
        assert!(string(&options).contains(r#"value="ZX" selected"#));
        let next = preprod_choice(&cfg, &b, Some("ZX")).unwrap();
        assert_eq!(next["places"][0]["code"], "ZX");
        assert_eq!(next["places"][1]["code"], "");
        assert_eq!(linked_codes(&next).unwrap()["CC"], "ZX");
    }
    #[test]
    fn le_bandeau_et_les_fiches_suivent_les_liens_sans_relire_le_parc() {
        let mut cfg = sample_links();
        cfg["places"][0]["lat"] = json!(46.0);
        cfg["places"][0]["lon"] = json!(2.5);
        let mut hosts = vec![
            json!({"businessSite":"AA","siteOrigin":"Nom"}),
            json!({"businessSite":"BB","siteOrigin":"OU","ouSite":"BB"}),
            json!({"businessSite":"BB","siteOrigin":"Nom"}),
            json!({"businessSite":"CC","siteOrigin":"Nom"}),
            json!({"businessSite":"","siteOrigin":"Indéterminé"}),
        ];
        let mut original = cfg.clone();
        original["places"][0]
            .as_object_mut()
            .unwrap()
            .remove("linkedCodes");
        enrich_with(&original, &mut hosts);
        let initial = hosts.clone();
        assert_eq!(unmapped(&original, &hosts), [1, 2, 3, 4]);
        let mut state = State::default();
        state.previous = Some((defaults(), cfg.clone()));
        let preview = state.run(&json!({"op":"restorePlaces"}), &hosts).unwrap();
        let html = string(&preview["html"]);
        assert!(html.contains("2 postes sans coordonnées associées"));
        assert!(html.contains("<td>AA</td><td>Manuel</td><td>3</td>"));
        assert!(!html.contains("BB · 2"));
        assert_eq!(hosts, initial);
        assert_eq!(unmapped(&cfg, &hosts), [3, 4]);
        let delta = refresh(&cfg, &mut hosts);
        assert_eq!(
            delta,
            json!([
                [1, "AA", "OU · Rattachement BB → AA", "Alpha", "Ville"],
                [2, "AA", "Nom · Rattachement BB → AA", "Alpha", "Ville"]
            ])
        );
        assert_eq!(refresh(&cfg, &mut hosts), json!([]));
        assert_eq!(unmapped(&cfg, &hosts), [3, 4]);
        let mut moved = original.clone();
        moved["places"][2]["linkedCodes"] = json!(["BB"]);
        assert_eq!(counts(&moved, &hosts)["CC"], 3);
        assert_eq!(unmapped(&moved, &hosts), [1, 2, 3, 4]);
        refresh(&moved, &mut hosts);
        assert_eq!(hosts[1]["siteOrigin"], "OU · Rattachement BB → CC");
        assert_eq!(hosts[1]["siteName"], "Gamma");
        refresh(&original, &mut hosts);
        assert_eq!(hosts, initial);
        let delta = refresh(&json!({"format":FMT,"places":[]}), &mut hosts);
        assert_eq!(delta[0], json!([0, "AA", "Nom", "", ""]));
        assert!(hosts[0].get("siteName").is_none() && hosts[0].get("siteTown").is_none());
    }
    #[test]
    fn dupliquer_et_supprimer_ne_modifient_rien_sans_confirmation() {
        let mut state = State::default();
        let initial = defaults();
        let row = &initial["places"][0];
        let first = state.run(&json!({"op":"open"}), &[]).unwrap();
        let html = string(&first["html"]);
        assert!(html.contains("<table data-places>"));
        for op in ["copyPlace", "deletePlace"] {
            assert!(html.contains(&format!(r#"data-op="{op}" data-key="0""#)));
            assert!(state.run(&json!({"op":op,"key":"9999"}), &[]).is_err());
        }
        let copy = state
            .run(&json!({"op":"copyPlace","key":"0"}), &[])
            .unwrap();
        let form = string(&copy["html"])
            .split("<details open>")
            .nth(1)
            .unwrap()
            .split("</form>")
            .next()
            .unwrap();
        assert!(form.contains(string(&row["town"])));
        assert!(form.contains(&row["lat"].to_string()));
        assert!(form.contains(r#"data-key="new""#));
        for key in ["code", "label", "aliases", "linkedCodes"] {
            assert!(form.contains(&format!(r#"name="{key}" value="""#)));
        }
        assert!(state.pending.is_none());
        let preview = state
            .run(&json!({"op":"deletePlace","key":"0"}), &[])
            .unwrap();
        assert!(string(&preview["html"]).contains("Confirmer la suppression"));
        assert!(string(&preview["html"]).contains(string(&row["label"])));
        let (before, after) = state.pending.as_ref().unwrap();
        assert_eq!(before, &initial);
        assert_eq!(
            after["places"].as_array().unwrap(),
            &initial["places"].as_array().unwrap()[1..]
        );
        let restored = state.run(&json!({"op":"cancelPlaces"}), &[]).unwrap();
        assert_eq!(restored, first);
        assert!(state.run(&json!({"op":"applyPlaces"}), &[]).is_err());
        state.shown = Some(sample_links());
        assert!(state
            .run(&json!({"op":"deletePlace","key":"0"}), &[])
            .is_err());
    }
    #[test]
    fn links_follow_business_code_without_rewriting_observations() {
        let cfg = sample_links();
        check(&cfg).unwrap();
        let mut hosts = [
            json!({"businessSite":"BB","nameSite":"BB","siteOrigin":"Nom du poste","ouSite":"CC","siteIssue":"Écart nom / OU"}),
            json!({"businessSite":"CC","nameSite":"BB","siteOrigin":"Site AD seul"}),
            json!({"businessSite":"AA","nameSite":"AA","siteOrigin":"Nom du poste"}),
        ];
        enrich_with(&cfg, &mut hosts);
        assert_eq!(hosts[0]["businessSite"], "AA");
        assert_eq!(hosts[0]["nameSite"], "BB");
        assert_eq!(hosts[0]["ouSite"], "CC");
        assert_eq!(hosts[0]["siteIssue"], "Écart nom / OU");
        assert_eq!(
            hosts[0]["siteOrigin"],
            "Nom du poste · Rattachement BB → AA"
        );
        assert_eq!(hosts[0]["siteName"], "Alpha");
        assert_eq!(hosts[0]["siteTown"], "Ville");
        assert_eq!(hosts[1]["businessSite"], "CC");
        assert_eq!(hosts[1]["siteName"], "Gamma");
        assert_eq!(hosts[2]["siteOrigin"], "Nom du poste");
    }
    #[test]
    fn reject_ambiguous_chained_or_invalid_links() {
        let cfg = sample_links();
        for (index, bad) in [
            (0, json!(["AA"])),
            (1, json!(["AA"])),
            (1, json!(["CC"])),
            (2, json!(["BB"])),
            (0, json!(["BB", "BB"])),
            (0, json!(["bb"])),
            (0, json!("BB")),
            (0, json!([""])),
            (0, json!(vec!["CC"; 33])),
        ] {
            let mut candidate = cfg.clone();
            candidate["places"][index]["linkedCodes"] = bad;
            assert!(check(&candidate).is_err());
        }
        let mut no_target = cfg;
        no_target["places"][0]["code"] = json!("");
        assert!(check(&no_target).is_err());
    }
    #[test]
    fn editor_handles_links_and_legacy_forms() {
        let cfg = sample_links();
        let mut form = json!({"key":"0","label":"Alpha","town":"Ville","code":"AA"});
        assert_eq!(
            edited(cfg.clone(), &form).unwrap()["places"][0]["linkedCodes"],
            json!(["BB"])
        );
        for separator in ["|", ",", ";", " "] {
            form["linkedCodes"] = json!(format!("bb{separator}cc"));
            let result = edited(cfg.clone(), &form).unwrap();
            assert_eq!(result["places"][0]["linkedCodes"], json!(["BB", "CC"]));
            let mut html = String::new();
            editor(&mut html, &result["places"][0], "0");
            assert!(html.contains(r#"name="linkedCodes" value="BB | CC""#));
        }
        form["linkedCodes"] = json!("");
        assert!(edited(cfg, &form).unwrap()["places"][0]
            .get("linkedCodes")
            .is_none());
    }

    #[test]
    fn edition_geographique_conserve_les_services_importes_sans_les_exposer() {
        let empty = json!({"format":FMT,"places":[]});
        let source = json!({"format":FMT,"places":[{
            "code":"AA","label":"Pilote","aliases":[],"town":"","preprod":true,
            "preprodService":"007","services":["001","P2"]
        }]});
        let cfg = prepare_import(&empty, &[&source.to_string()], "all").unwrap();
        let mut html = String::new();
        editor(&mut html, &cfg["places"][0], "0");
        assert!(html.contains(">Code site<") && html.contains(r#"name="siteType""#));
        for absent in ["Code WAPT", "service", "Service", "007", "001", "P2"] {
            assert!(!html.contains(absent), "{absent}");
        }
        let form = json!({"key":"0","label":"Pilote","town":"Village","code":"AA",
            "lat":"45,5","lon":"1,5","siteType":"preprod"});
        let updated = edited(cfg.clone(), &form).unwrap();
        let site = &updated["places"][0];
        assert_eq!(site["town"], "Village");
        assert_eq!(site["services"], source["places"][0]["services"]);
        assert_eq!(site["preprodService"], "007");
        assert_eq!(
            prepare_import(&empty, &[&updated.to_string()], "all").unwrap(),
            updated
        );
        html.clear();
        changes(&mut html, &cfg, &updated);
        assert!(html.contains("commune") && !html.contains("service"));
    }

    #[test]
    fn sortie_de_preproduction_et_anciens_formulaires() {
        let old = json!({"key":"new","label":"Pilote","town":"","code":"AA",
            "siteType":"preprod","preprodService":"007","services":"001 | p2"});
        let cfg = edited(json!({"format":FMT,"places":[]}), &old).unwrap();
        for kind in ["site", ""] {
            let mut form =
                json!({"key":"0","label":"Pilote","town":"","code":"AA","siteType":kind});
            let updated = edited(cfg.clone(), &form).unwrap();
            let site = &updated["places"][0];
            assert_eq!(category(site), kind);
            assert!(site.get("preprodService").is_none());
            assert_eq!(site["services"], json!(["001", "P2"]));
            form["preprodService"] = json!("007");
            assert_eq!(edited(cfg.clone(), &form).unwrap(), updated);
            form["preprodService"] = json!("008");
            assert!(edited(cfg.clone(), &form).is_err());
        }
    }

    #[test]
    fn apercu_affiche_uniquement_les_services_renseignes_et_modifies() {
        let initial = json!({"format":FMT,"places":[{
            "code":"AA","label":"Pilote","aliases":[],"town":"","siteType":"preprod"
        }]});
        let mut next = initial.clone();
        next["places"][0]["services"] = json!([]);
        let mut html = String::new();
        changes(&mut html, &initial, &next);
        assert!(html.contains("Inchangés 1") && !html.contains("service"));
        next["places"][0]["preprodService"] = json!("007");
        next["places"][0]["services"] = json!(["001"]);
        html.clear();
        changes(&mut html, &initial, &next);
        assert!(html.contains("site AA · service 007") && html.contains("codes service"));
        assert!(!html.contains("service à préciser"));
        let mut changed = next.clone();
        changed["places"][0]["preprodService"] = json!("008");
        html.clear();
        changes(&mut html, &next, &changed);
        assert!(html.contains("service 007") && html.contains("service 008"));
        html.clear();
        changes(&mut html, &changed, &initial);
        assert!(html.contains("service 008") && !html.contains("service à préciser"));
    }
}
