//! Référentiel local. Seules les coordonnées et les règles de correspondance
//! sont portables. Pas de DN, de poste, de résultat de requête ou de profil.
use super::{escape as esc, Data};
use crate::{prefs, string};
pub(crate) use pesto::{attach, linked_codes, restore_preprod, unassigned_preprod};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
mod controle;
mod depot;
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
pub(crate) fn normalize(s: &str) -> String {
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

/// Lieux séparés de moins de 200 mètres, les plus proches d’abord : peut-être le même saisi deux fois.
fn near(places: &[Value]) -> Vec<(usize, usize, f64)> {
    let points = places.iter().map(coords).collect::<Vec<_>>();
    let mut pairs = Vec::new();
    for (i, a) in points.iter().enumerate() {
        for (j, b) in points.iter().enumerate().skip(i + 1) {
            let (Some(a), Some(b)) = (a, b) else { continue };
            let [la, lb] = [a.0.to_radians(), b.0.to_radians()];
            let h = ((lb - la) / 2.).sin().powi(2)
                + la.cos() * lb.cos() * ((b.1 - a.1).to_radians() / 2.).sin().powi(2);
            let meters = 2. * 6_371_000. * h.min(1.).sqrt().asin();
            if meters < 200. {
                pairs.push((i, j, meters));
            }
        }
    }
    pairs.sort_by(|a, b| a.2.total_cmp(&b.2));
    pairs
}
/// Lecture seule : la liste ne propose ni fusion ni suppression.
fn near_list(html: &mut String, places: &[Value], bindings: &[Binding]) {
    const MOST: usize = 200;
    let pairs = near(places);
    html.push_str(r#"<section class="card near-places">"#);
    if pairs.is_empty() {
        html.push_str("<h3>Lieux à moins de 200 mètres</h3><small>Aucun parmi les lieux localisés.</small></section>");
        return;
    }
    let _ = write!(html, "<h3>Lieux à moins de 200 mètres · {}</h3><small>Peut-être le même lieu saisi deux fois. Cette liste ne change rien.{}</small>",
        pairs.len(), if pairs.len() > MOST { " Les 200 couples les plus proches sont affichés." } else { "" });
    let mut sheet = crate::feuille::Sheet::new("lieux-proches", "Lieux à moins de 200 mètres",
        &[("a", "Lieu"), ("ca", "Code site"), ("b", "Lieu voisin"), ("cb", "Code voisin"), ("m", "Distance (m)")]);
    let name = |i: usize| {
        let town = string(&places[i]["town"]);
        let label = string(&places[i]["label"]);
        json!(if town.is_empty() || town == label { label.to_owned() } else { format!("{label} · {town}") })
    };
    for (a, b, m) in pairs.into_iter().take(MOST) {
        let code = |i: usize| json!(bindings[i].code);
        let m = m.floor() as u64;
        sheet.row(format!("{a}-{b}"), Value::Null, false, vec![name(a), code(a), name(b), code(b), json!({"n":m,"t":m.to_string()})]);
    }
    sheet.write(html);
    html.push_str("</section>");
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
            || (coords(r).is_none() && !(r["lat"].is_null() && r["lon"].is_null()))
            || !r["aliases"]
                .as_array()
                .is_some_and(|v| v.len() <= 48 && v.iter().all(|a| clean(string(a))))
        {
            return Err(INVALID.into());
        }
        let label = string(&r["label"]);
        if !names.insert(key) {
            return Err(glpi::twice(label));
        }
        if let Some(value) = r.get("code") {
            let c = value.as_str().ok_or(INVALID)?;
            if !c.is_empty() && c != "-" {
                if !valid_code(c) {
                    return Err(INVALID.into());
                }
                if !codes.insert(c) {
                    return Err(format!("Le code {c} est attribué à deux lieux, dont « {label} ». Gardez-le sur une seule fiche."));
                }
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
            let name = string(name);
            let k = normalize(name);
            if k.is_empty() || keys.insert(k, i).is_some_and(|j| i != j) {
                return Err(format!("Libellé ou alias ambigu · « {name} ». Corrigez la correspondance avant validation."));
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
/// Lieux enregistrés, puis ceux qui n’ont aucun code. La préproduction et les codes désactivés n’en attendent pas.
pub(crate) fn uncoded(hosts: &[Value]) -> Result<(usize, usize), String> {
    let cfg = reference()?;
    let rows = cfg["places"].as_array().ok_or(INVALID)?;
    let missing = rows
        .iter()
        .zip(bindings(&cfg, hosts))
        .filter(|(p, b)| b.code.is_empty() && p["code"] != "-" && !is_preprod(p))
        .count();
    Ok((rows.len(), missing))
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
// La carte lit les codes en majuscules. Un site AD « Nord » rejoint le lieu NORD.
fn routes(cfg: &Value) -> BTreeMap<&str, &str> {
    let mut map = linked_codes(cfg).unwrap_or_default();
    for p in cfg["places"].as_array().into_iter().flatten() {
        let code = string(&p["code"]);
        if valid_code(code) {
            map.entry(code).or_insert(code);
        }
    }
    map
}
fn destination<'a>(h: &'a Value, links: &BTreeMap<&str, &'a str>) -> &'a str {
    let code = source(h);
    links
        .get(code.to_ascii_uppercase().as_str())
        .copied()
        .unwrap_or(code)
}
fn counts<'a>(cfg: &'a Value, hosts: &'a [Value]) -> BTreeMap<&'a str, usize> {
    let links = routes(cfg);
    let mut result = BTreeMap::new();
    for h in hosts {
        *result.entry(destination(h, &links)).or_default() += 1;
    }
    result
}
/// Un lieu ne se ferme pas tant qu’un poste du relevé y est rattaché.
fn kept(label: &str, count: usize) -> String {
    let s = if count > 1 { "s y sont rattachés" } else { " y est rattaché" };
    format!("Suppression refusée : le lieu « {label} » n’est pas vide, {count} poste{s}. Donnez-leur un autre site, puis actualisez le parc.")
}
fn unmapped(cfg: &Value, hosts: &[Value]) -> Vec<usize> {
    let (map, _) = resolve(cfg, hosts);
    let links = routes(cfg);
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
    let links = routes(cfg);
    let site = |v: &Value| {
        let code = string(v).to_ascii_uppercase();
        links.get(code.as_str()).map_or(code.clone(), |t| (*t).to_owned())
    };
    for (i, h) in hosts.iter_mut().enumerate() {
        let code = source(h);
        let target = destination(h, &links);
        let origin = string(h.get("originBeforeLink").unwrap_or(&h["siteOrigin"]));
        let moved = target != code;
        // Un écart entre deux codes réunis par un rattachement n’en est plus un.
        let seen = string(h.get("issueBeforeLink").unwrap_or(&h["siteIssue"])).to_owned();
        let settled = match seen.as_str() {
            "Écart nom / OU" => site(&h["nameSite"]) == site(&h["ouSite"]),
            "Écart nom / AD" => site(&h["nameSite"]) == site(&h["site"]),
            _ => false,
        };
        let issue = if settled { "" } else { seen.as_str() };
        let issue_changed = issue != string(&h["siteIssue"]);
        let new_origin = if moved && !target.eq_ignore_ascii_case(code) {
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
                || issue_changed
            {
                let mut entry = json!([i, target, new_origin, name, town]);
                if issue_changed {
                    entry.as_array_mut().unwrap().push(json!(issue));
                }
                delta.push(entry);
            }
        }
        let base = moved.then(|| (json!(code), json!(origin)));
        let target = json!(target);
        let issue = json!(issue);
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
        if issue_changed {
            row.insert("siteIssue".into(), issue);
        }
        if settled {
            row.insert("issueBeforeLink".into(), json!(seen));
        } else {
            row.remove("issueBeforeLink");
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
    codes: Option<Codes>,
    // Ce que devient `codes` si l’aperçu en cours est confirmé.
    next_codes: Option<Option<Codes>>,
    /// Lieu dont la suppression attend sa confirmation.
    closing: Option<usize>,
    // Origine des codes posés dans cette session. La liste enregistrée ne la garde pas.
    origins: BTreeMap<String, &'static str>,
    next_origins: Option<BTreeMap<String, &'static str>>,
    // Tableau déposé, en attente de sa correspondance de colonnes.
    dropped: Option<depot::Table>,
}
/// Vrai si le fichier a un format connu. Sinon ses colonnes restent à faire valider.
fn structured(text: &str) -> bool {
    let body = text.trim_start_matches('\u{feff}').trim_start();
    if body.starts_with('{') {
        return serde_json::from_str::<Value>(body).is_ok_and(|v| {
            v.get("format").is_some() || v.get("kind").is_some() || pesto::recognizes(&v) || glpi::recognizes(&v)
        });
    }
    let first = body.lines().next().unwrap_or_default();
    first.split(';').any(|head| normalize(head) == "villeid")
}
// Codes importés avant les lieux et liste obtenue avec eux. Les motifs et les
// chemins d’annuaire restent en mémoire, hors du référentiel enregistré.
struct Codes {
    source: Source,
    list: Value,
}
// Le sélecteur Windows, ou le fichier fictif d’un essai.
#[cfg(any(windows, test))]
fn choose() -> Result<String, String> {
    #[cfg(test)]
    return Ok(tests::FILE.with_borrow(Clone::clone));
    #[cfg(not(test))]
    crate::desktop::import(&crate::native::pick("portable")?)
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
        if codes.is_empty() && key == "linkedCodes" && prior.get(key).is_some() {
            // Une liste vide garde la trace d’un retrait, lue par headquarters::resolve.
            p[key] = json!([]);
        } else if codes.is_empty() {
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
    let counts = [("Ajouts", added), ("Modifications", changed), ("Retraits", old.len())]
        .iter()
        .filter(|c| c.1 > 0)
        .map(|(name, n)| format!("{name} {n} · "))
        .collect::<String>();
    let _ = match (counts.is_empty(), unchanged) {
        (true, 0) => write!(html, r#"<div class="ws-alert">Aucun lieu avant, aucun lieu après.</div>"#),
        (true, n) => write!(html, r#"<div class="ws-alert">Aperçu des lieux · Aucun changement · Inchangés {n}</div>"#),
        (false, 0) => write!(html, r#"<div class="ws-alert">Aperçu des lieux · {}</div>"#, counts.trim_end_matches(" · ")),
        (false, n) => write!(html, r#"<div class="ws-alert">Aperçu des lieux · {counts}Inchangés {n}</div>"#),
    };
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
                esc(previous.get(source).copied().unwrap_or("–")),
                esc(next.get(source).copied().unwrap_or("–"))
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
fn with_codes(cfg: &Value, bindings: &[Binding]) -> Data {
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
    Ok(candidate)
}
// Liste complétée par les codes lus sur les OU des postes chargés.
fn observed(cfg: &Value, hosts: &[Value]) -> Result<Option<Value>, String> {
    if hosts.is_empty() {
        return Ok(None);
    }
    with_codes(cfg, &bindings(cfg, hosts)).map(Some)
}
/// Siège proposé pour la préproduction. L’OU des postes chargés donne un code
/// certain. Le préfixe du nom ne sert qu’à défaut.
pub(crate) fn suggest_seat(
    sites: &mut Value,
    previous: Option<&Value>,
    requested: &str,
    hosts: &[Value],
) -> Result<Option<String>, String> {
    let seen = observed(sites, hosts)?;
    headquarters::suggest_from(sites, seen.as_ref(), previous, requested)
}
/// Rattache la préproduction au siège après un import. Rend le code du siège
/// quand il est déduit de son nom, pour l’annoncer dans l’aperçu.
fn join_preprod(
    before: &Value,
    sites: &mut Value,
    hosts: &[Value],
) -> Result<Option<String>, String> {
    let Some(source) = unassigned_preprod(sites).map(str::to_owned) else {
        return Ok(None);
    };
    // Un lien déjà possible avant cet import, et absent, est un retrait ou un
    // choix laissé au bandeau. Ne pas le rétablir sans demande.
    if suggest_seat(&mut before.clone(), None, "", hosts)?.is_some() {
        return Ok(None);
    }
    let view = observed(sites, hosts)?.unwrap_or_else(|| sites.clone());
    let Some(target) = headquarters::suggest_from(sites, Some(&view), None, "")? else {
        return Ok(None);
    };
    attach(sites, &source, &target)?;
    check(sites)?;
    let known = view["places"].as_array().ok_or(INVALID)?;
    let guessed = !known.iter().any(|p| p["code"] == target);
    Ok(guessed.then_some(target))
}
fn preprod_choice(cfg: &Value, bindings: &[Binding], selected: Option<&str>) -> Data {
    let source = unassigned_preprod(cfg).ok_or("Aucune préproduction à rattacher.")?;
    let links = linked_codes(cfg)?;
    let mut candidate = with_codes(cfg, bindings)?;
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
    // Aucun poste lu : l’effectif est inconnu, pas nul.
    let count = if counts.is_empty() {
        "effectif inconnu".to_owned()
    } else {
        format!("{} postes", counts.get(source).copied().unwrap_or_default())
    };
    let _ = write!(
        html,
        r#"<div class="ws-alert"><strong>Préproduction {source} détectée · {count}</strong><p>Aucun site de destination ni coordonnées propres. Le code seul ne permet pas de localiser ces postes.</p>"#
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
    pub(crate) fn waiting(&self) -> bool {
        self.pending.is_some()
    }
    /// Prépare l’aperçu d’un fichier de Sites et lieux. Des codes importés avant
    /// les lieux s’appliquent au premier fichier de lieux de la même session.
    fn import(
        &mut self,
        cfg: &Value,
        text: &str,
        mode: &str,
        hosts: &[Value],
        mut read: impl FnMut(&mut Catalog),
    ) -> Result<String, String> {
        let source = project(text)?;
        let complete = mode == "complete";
        // Les racines d’OU ne donnent leurs codes qu’à la lecture de l’annuaire.
        let rules = complete && (source.catalog.has_rules() || source.catalog.has_roots());
        let known = cfg["places"].as_array().ok_or(INVALID)?;
        let early = rules && known.iter().all(is_preprod);
        if early && source.waiting() && known.is_empty() {
            self.codes = Some(Codes {
                source,
                list: cfg.clone(),
            });
            return Ok("Codes lus. Importez maintenant les lieux. Les deux fichiers seront réunis dans l’aperçu.".into());
        }
        let mut notes = Vec::new();
        let mut status = None;
        let mut directory = |catalog: &mut Catalog| {
            read(catalog);
            status = catalog.directory_status().map(str::to_owned);
        };
        // Une liste modifiée entre-temps garde les choix de l’opérateur. Des
        // règles ambiguës ne bloquent pas non plus l’import des lieux.
        let places = source.labels(self.codes.as_ref().map(|codes| &codes.source));
        let kept = self.codes.as_ref().filter(|_| complete && !places.is_empty());
        let mut joined = None;
        if let Some(codes) = kept {
            let result = if codes.list == *cfg {
                let mut pair = [source.clone(), codes.source.clone()];
                merge::assemble(cfg, &mut pair, mode, &mut directory)
            } else {
                Err("La liste a changé depuis leur import.".into())
            };
            match result {
                Ok(value) => {
                    notes.push("Codes importés plus tôt appliqués à ces lieux.".to_owned());
                    joined = Some(value);
                }
                Err(why) => notes.push(format!("Codes importés plus tôt non appliqués. {why}")),
            }
        }
        let applied = joined.is_some();
        let mut single = [source.clone()];
        let (mut next, offer) = match joined {
            Some(value) => value,
            None => merge::assemble(cfg, &mut single, mode, &mut directory)?,
        };
        let mut guessed = None;
        // Sans les codes attendus, ne rien déduire du nom du siège.
        if offer && (applied || kept.is_none()) {
            if let Some(code) = join_preprod(cfg, &mut next, hosts)? {
                notes.push(format!(
                    "Code {code} déduit du nom du siège. Vérifiez-le avant de confirmer."
                ));
                guessed = Some(code);
            }
        }
        if early {
            notes.push("Importez ensuite les lieux dans cette session. Les règles de ce fichier leur seront appliquées.".into());
        }
        let names = places.iter().map(|s| normalize(s)).collect::<BTreeSet<_>>();
        let missing = next["places"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .zip(bindings(&next, hosts))
            .filter(|(p, b)| {
                b.code.is_empty()
                    && p["code"] != "-"
                    && !is_preprod(p)
                    && merge::tokens(p).any(|s| names.contains(&normalize(s)))
            })
            .count();
        if missing > 0 {
            let plural = if missing > 1 { "x" } else { "" };
            notes.push(format!("{missing} lieu{plural} sans code de site. Importez le fichier de codes après les lieux ou saisissez les codes."));
        }
        if let Some(text) = status {
            notes.insert(0, text);
        }
        let codes = if early {
            Some(Some(Codes {
                source,
                list: next.clone(),
            }))
        } else {
            kept.map(|_| None)
        };
        if next == *cfg {
            notes.push("Le référentiel reste identique avec cette stratégie. Aucun changement à confirmer.".into());
            if let Some(codes) = codes {
                self.codes = codes;
            }
        } else {
            let rules = [Some(&single[0].catalog), kept.map(|codes| &codes.source.catalog)];
            self.next_origins = Some(controle::sources(cfg, &next, &self.origins, |p| {
                if guessed.as_deref() == p["code"].as_str() {
                    return "Préfixe";
                }
                rules.iter().flatten().find_map(|c| c.origin(p)).unwrap_or("Explicite")
            }));
            self.pending = Some((cfg.clone(), next));
            self.next_codes = codes;
        }
        Ok(notes.join(" "))
    }
    /// L’aperçu à confirmer est à refaire.
    pub(crate) fn cancel(&mut self) -> bool {
        self.next_codes = None;
        self.closing = None;
        self.next_origins = None;
        self.pending.take().is_some()
    }
    pub fn run(&mut self, input: &Value, hosts: &[Value]) -> Data {
        let op = string(&input["op"]);
        if op == "googleMaps" {
            maps::search(input["query"].as_str().unwrap_or_default())?;
            return Ok(json!({"mapsOpened":true}));
        }
        // Un échec de lecture ou un second aperçu invalide la confirmation précédente.
        let pending = self.pending.take();
        let next_codes = self.next_codes.take();
        let closing = self.closing.take();
        let next_origins = self.next_origins.take();
        let dropped = self.dropped.take();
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
            "copyPlace" | "deletePlace" | "editPlace" | "linkPreprod" | "mergePlaces"
        ) && self.shown.as_ref().is_some_and(|shown| shown != &cfg)
        {
            return Err(
                "Le référentiel a changé. Rouvrez les lieux avant de modifier cette fiche.".into(),
            );
        }
        let mut copy = None;
        let mut note = String::new();
        let mut result = json!({});
        let mut choice: Option<([Option<usize>; 6], Vec<String>)> = None;
        let mut point = None;
        match op {
            "open" | "cancelPlaces" => self.pending = None,
            "exportPlaces" => {
                result["export"] = json!(serde_json::to_string_pretty(&cfg).map_err(|_| INVALID)?)
            }
            "importPlaces" => {
                #[cfg(any(windows, test))]
                {
                    let mode = input["mode"].as_str().unwrap_or("complete");
                    let text = choose()?;
                    match depot::read("Fichier choisi", &text) {
                        // Un tableau aux colonnes inconnues se règle à l’écran au lieu d’être refusé.
                        // L’ancienne lecture ignore une colonne de codes : elle passe aussi par là.
                        Ok(table)
                            if !structured(&text)
                                && (depot::guess(&table.heads)[2].is_some() || project(&text).is_err()) =>
                        {
                            choice = Some((depot::guess(&table.heads), Vec::new()));
                            self.dropped = Some(table);
                        }
                        _ => note = self.import(&cfg, &text, mode, hosts, read_units)?,
                    }
                }
                #[cfg(not(any(windows, test)))]
                return Err("Import réservé à Windows.".into());
            }
            "dropPlaces" => {
                use base64::{engine::general_purpose::STANDARD, Engine};
                let raw = STANDARD
                    .decode(string(&input["data"]))
                    .map_err(|_| "Fichier déposé illisible.")?;
                let text = crate::desktop::decode(&raw)?;
                if structured(&text) {
                    note = self.import(&cfg, &text, "complete", hosts, read_units)?;
                } else {
                    let table = depot::read(string(&input["name"]), &text)?;
                    choice = Some((depot::guess(&table.heads), Vec::new()));
                    self.dropped = Some(table);
                }
            }
            "mapPlaces" => {
                let table = dropped.ok_or("Déposez de nouveau le fichier.")?;
                let mut cols = [None; 6];
                for (col, (key, _, _)) in cols.iter_mut().zip(depot::FIELDS) {
                    let raw = string(&input[key]);
                    if !raw.is_empty() {
                        *col = Some(raw.parse::<usize>().map_err(|_| "Colonne inconnue.")?);
                    }
                }
                let read = depot::places(&table, &cols).and_then(|places| {
                    self.import(&cfg, &places.to_string(), "complete", hosts, read_units)
                        .map_err(|e| vec![e])
                });
                match read {
                    Ok(text) => note = text,
                    Err(errors) => {
                        choice = Some((cols, errors));
                        self.dropped = Some(table);
                    }
                }
            }
            "mergePlaces" => {
                let rows = cfg["places"].as_array().ok_or(INVALID)?;
                let keep = index(input, rows.len())?;
                let drop = index(&json!({"key":input["other"]}), rows.len())?;
                let next = controle::fuse(&cfg, keep, drop, &bindings(&cfg, hosts))?;
                note = format!(
                    "Fusion de « {} » dans « {} ». Le premier nom devient un alias du second. Aucun poste ni compte n’est modifié.",
                    string(&rows[drop]["label"]), string(&rows[keep]["label"])
                );
                self.pending = Some((cfg.clone(), next));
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
                    if count > 0 {
                        return Err(kept(label, count));
                    }
                    let links = row["linkedCodes"].as_array().map_or(0, Vec::len);
                    // Sans relevé, le nombre de postes est inconnu, pas nul.
                    let count = if hosts.is_empty() { "inconnus, aucun relevé chargé".into() } else { count.to_string() };
                    self.closing = Some(i);
                    note = format!("Supprimer le lieu « {label} » ? Postes associés actuellement · {count}. Codes rattachés à retirer · {links}. Aucun poste ne sera supprimé. Le tableau présente le résultat après suppression.");
                    let mut after = cfg.clone();
                    after["places"].as_array_mut().ok_or(INVALID)?.remove(i);
                    check(&after)?;
                    self.pending = Some((cfg.clone(), after));
                }
            }
            "editPlace" => {
                let next = edited(cfg.clone(), input)?;
                let at = |v: &Value| {
                    let rows = v["places"].as_array()?;
                    let i = string(&input["key"]).parse().unwrap_or(rows.len() - 1);
                    coords(rows.get(i)?)
                };
                let old = if input["key"] == "new" { None } else { at(&cfg) };
                point = at(&next).map(|p| (p, old));
                self.pending = Some((cfg.clone(), next));
            }
            "applyPlaces" => {
                let (before, after) = pending.ok_or("Prévisualisez le changement.")?;
                if before != cfg {
                    return Err(
                        "Le référentiel a changé dans une autre fenêtre. Recommencez.".into(),
                    );
                }
                check(&after)?;
                // Un relevé plus récent a pu ramener des postes sur ce lieu depuis l’aperçu.
                if let Some(i) = closing.filter(|i| cfg["places"].get(i).is_some()) {
                    let code = bindings(&cfg, hosts).swap_remove(i).code;
                    if let Some(count) = counts(&cfg, hosts).get(code.as_str()).copied().filter(|_| !code.is_empty()) {
                        return Err(kept(string(&cfg["places"][i]["label"]), count));
                    }
                }
                let saved = if crate::master::writable() {
                    unambiguous(&after)
                        .and_then(|_| crate::master::save(&[("sites", &after)]).map(|_| ()))
                } else {
                    prefs::save_site_data(raw.as_deref(), &json!({"domain":crate::enterprise::active().domain,"lab0":crate::enterprise::active().lab0,"data":after}).to_string()).map(|_| ())
                };
                if let Err(e) = saved {
                    // Un refus d’écriture passager garde l’aperçu confirmable.
                    self.pending = Some((before, after));
                    self.next_codes = next_codes;
                    self.closing = closing;
                    self.next_origins = next_origins;
                    return Err(e);
                }
                self.previous = Some((after.clone(), before));
                if let Some(codes) = next_codes {
                    self.codes = codes;
                }
                self.origins = next_origins.unwrap_or_default();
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
        if self.next_origins.is_none() {
            let typed = matches!(op, "editPlace" | "mergePlaces" | "linkPreprod");
            self.next_origins = self.pending.as_ref().map(|(before, after)| {
                controle::sources(before, after, &self.origins, |_| if typed { "Manuel" } else { "Explicite" })
            });
        }
        let origins = self.next_origins.as_ref().unwrap_or(&self.origins);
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
            if let Some((at, old)) = point {
                super::terrain::mini(&mut html, at, old);
            }
            let confirm = match op {
                "deletePlace" => "Confirmer la suppression",
                "mergePlaces" => "Confirmer la fusion",
                _ => "Confirmer les changements",
            };
            let _ = write!(
                html,
                r#"<div class="actions"><button class="gradient" data-op="applyPlaces">{confirm}</button><button class="outline" data-op="cancelPlaces">Annuler</button></div>"#
            );
        } else if let (Some(table), Some((cols, errors))) = (&self.dropped, &choice) {
            html.push_str(&depot::screen(table, cols, errors));
        } else {
            preprod_notice(&mut html, shown, &bindings, &counts)?;
            if self.previous.is_some() {
                html.push_str(r#"<div class="actions"><button class="outline" data-op="restorePlaces">Revoir la version précédente</button></div>"#);
            }
            html.push_str(r#"<form class="ws-row"><label class="field"><span>Fusion des sites</span><select name="mode"><option value="complete">Compléter les champs vides et les alias</option><option value="keep">Garder les fiches existantes</option><option value="replace">Remplacer les fiches en conflit</option><option value="all">Remplacer tout le référentiel</option></select></label><button class="outline" data-op="importPlaces">Importer des sites</button><button class="outline" data-op="exportPlaces">Exporter les sites</button><button class="link" data-op="defaultPlaces">Rétablir les lieux d’origine</button></form><details><summary>Formats et règles d’import</summary><small>Choisissez un export WAPTEXT, une configuration JSON de sites et de préproduction, un référentiel de codes ou un CSV de sites et communes. Les noms et les alias se correspondent sans tenir compte de la casse, des accents, des espaces ni de la ponctuation. Un code unique suffit aussi. Les trois premières options ajoutent les nouveaux lieux. Le CSV conserve les codes et les règles des lieux reconnus. Si la préproduction est sans parent, vérifiez le rattachement au siège unique. Son code peut être déduit du début du nom. Les motifs, chemins d’annuaire et contacts ne sont jamais enregistrés.</small></details>"#);
            if let Some(seed) = copy {
                html.push_str(r#"<details open><summary>Dupliquer le lieu</summary>"#);
                editor(&mut html, &seed, "new");
                html.push_str(
                    r#"<button class="outline" data-op="cancelPlaces">Annuler la copie</button>"#,
                );
            } else {
                html.push_str(r#"<details class="lx-new"><summary>Ajouter un lieu</summary>"#);
                editor(&mut html, &Value::Null, "new");
            }
            html.push_str("</details>");
        }
        // Sans relevé chargé, un effectif est inconnu. Il ne vaut pas zéro.
        let unread = hosts.is_empty();
        if preview.is_none() {
            let effective = bindings.iter().map(|b| b.code.clone()).collect::<Vec<_>>();
            let posts = effective
                .iter()
                .map(|c| (!unread).then(|| if c.is_empty() { 0 } else { counts.get(c.as_str()).copied().unwrap_or(0) }))
                .collect::<Vec<_>>();
            result["places"] = places
                .iter()
                .zip(&bindings)
                .zip(&posts)
                .map(|((p, b), n)| {
                    let linked = destinations.contains_key(b.code.as_str())
                        || p["linkedCodes"].as_array().is_some_and(|l| !l.is_empty());
                    let own = destinations.contains_key(b.code.as_str()).then(|| {
                        (!unread).then(|| transferred.get(&b.code).copied().unwrap_or(0))
                    });
                    json!({"code":!b.code.is_empty(),"point":coords(p).is_some(),"linked":linked,
                        "preprod":is_preprod(p),"posts":own.unwrap_or(*n)})
                })
                .collect();
            result["doublons"] = controle::duplicates(shown, &effective, &posts);
            result["controle"] = controle::links(shown, hosts, &bindings)?;
        }
        if places.is_empty() {
            html.push_str("<p>Aucun lieu enregistré. Ajoutez un lieu ou importez un fichier pour relier les codes du parc à la carte.</p>");
        } else if unread {
            html.push_str("<p>Le relevé WAPT n’est pas chargé. Les postes de chaque lieu sont inconnus.</p>");
        }
        html.push_str(r#"</section><section class="card"><div class="ws-scroll"><table data-places><thead><tr><th>Site</th><th>Commune</th><th>Code site</th><th>Origine</th><th>Postes</th><th>Latitude · Longitude</th><th>Rattachements</th><th>Règle</th></tr></thead><tbody>"#);
        for (i, (p, b)) in places.iter().zip(&bindings).enumerate() {
            let n = if unread {
                missing.remove(b.code.as_str());
                "–".to_owned()
            } else if b.code.is_empty() {
                "0".to_owned()
            } else {
                if coords(p).is_some() {
                    missing.remove(b.code.as_str()).unwrap_or(0)
                } else {
                    counts.get(b.code.as_str()).copied().unwrap_or(0)
                }
                .to_string()
            };
            let from = controle::origin(b, origins.get(&normalize(string(&p["label"]))));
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
            // Un lieu rattaché compte ses postes sur sa destination. Le clic droit suit ce code.
            let mut title = vec![b.code.as_str(), string(&p["label"]), string(&p["town"])];
            title.retain(|v| !v.is_empty());
            let object = super::target(&json!({
                "on": "site", "code": target.unwrap_or(&b.code), "name": title.join(" · "),
                "place": preview.is_none().then(|| i.to_string()), "held": n.parse::<usize>().ok(),
            }));
            let _=write!(html,"<tr{object}><td><strong>{}</strong></td><td>{}</td><td>{}</td><td>{}</td><td>{n}</td><td>{display}</td><td>",esc(string(&p["label"])),esc(string(&p["town"])),if b.code.is_empty(){"–"}else{&b.code},from);
            let links = joined(&p["linkedCodes"]);
            if is_preprod(p) {
                html.push_str("<strong>Préproduction</strong>");
            } else if links.is_empty() && target.is_none() {
                html.push_str("–");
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
        html.push_str("</section>");
        if preview.is_none() && !places.is_empty() {
            near_list(&mut html, places, &bindings);
        }
        html.push_str("</div>");
        self.shown = Some(cfg);
        result["html"] = json!(html);
        Ok(result)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    thread_local! {
        // Fichier fictif rendu à la place du sélecteur Windows.
        pub(super) static FILE: RefCell<String> = const { RefCell::new(String::new()) };
    }
    // Exemple de docs/CONFIGURATION.md, « Rattacher la préproduction au siège ».
    const PLACES: &str = "Type;Id;VilleId;Nom;Alias;Latitude;Longitude\nVille;;;Village;;;\nSite;;Village;Lilas;Campus|Siège;46.5;2.5\nSite;;Village;Atelier Ouest;Rivage Bleu;46.7;2.1\nSite;;Village;Montagne;Alpage;46.8;2.2";
    const CODES: &str = r#"{"CONF":[{"PreprodSite":"004"}],
        "TAGS":[{"Site":"004_PREPROD","Tag":"ZX"},{"Site":"Rivage *","Tag":"QZ"}],
        "NameCatalogue":[{"Site":"QZ","Service":"024"}]}"#;

    #[test]
    fn un_code_desactive_ou_une_preproduction_ne_manque_pas() {
        let place = |label: &str, code: &str| json!({"label":label,"town":"Village","code":code,"lat":null,"lon":null,"aliases":[]});
        let mut preprod = place("Labo", "");
        preprod["preprod"] = json!(true);
        let rows = [place("Lilas", ""), place("Rivage", "QZ"), place("Alpage", "-"), preprod];
        let all = rows.len();
        prefs::memory_sites(&json!({"format":FMT,"places":rows}));
        assert_eq!(uncoded(&[]).unwrap(), (all, 1));
        // Le nom de l’unité donne le code manquant.
        let hosts = [json!({"ouSite":"VA","siteLabelOU":"Lilas"})];
        assert_eq!(uncoded(&hosts).unwrap(), (all, 0));
    }

    /// Sites et lieux ouvert sur une liste vide, comme au premier lancement.
    struct Screen {
        state: State,
        hosts: Vec<Value>,
    }
    impl Screen {
        fn open() -> Self {
            prefs::memory_sites(&json!({"format":FMT,"places":[]}));
            Self {
                state: State::default(),
                hosts: vec![],
            }
        }
        fn play(&mut self, op: &str) -> String {
            let input = json!({"op":op,"mode":"complete"});
            let reply = self.state.run(&input, &self.hosts).unwrap();
            string(&reply["html"]).to_owned()
        }
        /// Aperçu du fichier, sans confirmation.
        fn preview(&mut self, text: &str) -> String {
            FILE.set(text.to_owned());
            self.play("importPlaces")
        }
        fn import(&mut self, text: &str) -> String {
            let html = self.preview(text);
            if self.state.pending.is_some() {
                self.play("applyPlaces");
            }
            html
        }
        fn list(&self) -> Value {
            current(prefs::site_data().unwrap().as_deref()).unwrap()
        }
        /// Code, services et codes rattachés de chaque lieu.
        fn codes(&self) -> BTreeMap<String, Value> {
            let list = self.list();
            let rows = list["places"].as_array().unwrap();
            let read = |p: &Value| json!([p["code"], p["services"], p["linkedCodes"]]);
            rows.iter()
                .map(|p| (string(&p["label"]).to_owned(), read(p)))
                .collect()
        }
    }

    #[test]
    fn les_codes_par_motif_survivent_aux_deux_ordres_d_import() {
        let read = |files: [&str; 2]| {
            let mut screen = Screen::open();
            let pages = files.map(|text| screen.import(text));
            (screen.codes(), pages)
        };
        let (expected, _) = read([PLACES, CODES]);
        assert_eq!(expected["Atelier Ouest"], json!(["QZ", ["024"], null]));
        assert_eq!(expected["Lilas"], json!(["LI", null, ["ZX"]]));
        let (codes, [first, second]) = read([CODES, PLACES]);
        assert_eq!(codes, expected);
        assert!(first.contains("Les règles de ce fichier leur seront appliquées."));
        assert!(second.contains("Codes importés plus tôt appliqués à ces lieux."));
        // Un code deviné et un lieu sans code se lisent avant la confirmation.
        assert!(second.contains("Code LI déduit du nom du siège."));
        assert!(second.contains("1 lieu sans code de site."));
    }

    /// Les mêmes lieux, dans un export de la console puis dans un fichier maître.
    fn native_files(sites: &Value) -> [String; 2] {
        let master = json!({"format":"WAPTEXT-Master-2","sites":sites});
        [sites.to_string(), master.to_string()]
    }

    #[test]
    fn les_lieux_d_un_export_ou_d_un_maitre_recoivent_les_codes_importes_avant() {
        let rules = r#"{"TAGS":[{"Site":"Rivage *","Tag":"QZ"}]}"#;
        let mut other = Screen::open();
        other.import(PLACES);
        for text in native_files(&other.list()) {
            for codes in [CODES, rules] {
                let [expected, found] = [[&text, codes], [codes, &text]].map(|files| {
                    let mut screen = Screen::open();
                    let last = files.map(|file| screen.import(file));
                    (screen.codes(), last)
                });
                assert_eq!(found.0["Atelier Ouest"][0], "QZ", "{:?}", found.0);
                assert_eq!(found.0, expected.0);
                assert!(found.1[1].contains("Codes importés plus tôt appliqués à ces lieux."));
            }
        }
    }

    #[test]
    fn un_lien_retire_dans_l_export_ne_revient_pas_avec_les_codes_importes_avant() {
        let sites = json!({"format":FMT,"places":[
            {"label":"Lilas","town":"Village","aliases":["Siège"],"code":"LI","linkedCodes":["JK"]},
            {"label":"Atelier Ouest","town":"Village","aliases":["Rivage Bleu"]},
            {"label":"Préproduction","town":"","aliases":[],"code":"ZX","siteType":"preprod","preprod":true,"preprodService":"004"}
        ]});
        for text in native_files(&sites) {
            for files in [[&text, CODES], [CODES, &text]] {
                let mut screen = Screen::open();
                for file in files {
                    screen.import(file);
                }
                let codes = screen.codes();
                assert_eq!(codes["Lilas"], json!(["LI", null, ["JK"]]));
                assert_eq!(codes["Atelier Ouest"][0], "QZ");
            }
        }
    }

    #[test]
    fn un_code_corrige_a_la_main_survit_au_reimport_des_lieux() {
        for files in [[PLACES, CODES], [CODES, PLACES]] {
            let mut screen = Screen::open();
            for text in files {
                screen.import(text);
            }
            let list = screen.list();
            let mut rows = list["places"].as_array().unwrap().iter();
            let i = rows.position(|p| p["label"] == "Atelier Ouest").unwrap();
            let form = json!({"op":"editPlace","key":i.to_string(),"label":"Atelier Ouest","town":"Village",
                "aliases":"Rivage Bleu","lat":"46.7","lon":"2.1","code":"XX"});
            screen.state.run(&form, &[]).unwrap();
            screen.play("applyPlaces");
            let html = screen.import(PLACES);
            assert!(html.contains("Aucun changement à confirmer."));
            assert_eq!(screen.codes()["Atelier Ouest"], json!(["XX", ["024"], null]));
        }
    }

    #[test]
    fn les_codes_seuls_attendent_les_lieux() {
        let mut screen = Screen::open();
        let html = screen.import(r#"{"TAGS":[{"Site":"Rivage *","Tag":"QZ"}]}"#);
        assert!(html.contains("Importez maintenant les lieux."));
        assert!(!html.contains("applyPlaces"), "rien à confirmer");
        screen.import(PLACES);
        assert_eq!(screen.codes()["Atelier Ouest"][0], "QZ");
        // Le motif désigne aussi ce nouveau lieu. Il garde sa propre fiche.
        let html = screen.import("Site;Alias\nPort;Rivage Vert");
        assert_eq!(screen.codes()["Port"][0], json!(null));
        assert!(html.contains("1 lieu sans code de site."));
    }

    #[test]
    fn un_apercu_abandonne_ou_une_liste_modifiee_oublie_les_codes() {
        // Codes refusés par l’opérateur.
        let mut screen = Screen::open();
        screen.preview(CODES);
        screen.play("cancelPlaces");
        let html = screen.import(PLACES);
        assert!(!html.contains("Codes importés plus tôt"));
        assert!(html.contains("3 lieux sans code de site."));
        assert!(!screen.codes().contains_key("Préproduction"));
        // Fiche corrigée à la main entre les deux fichiers.
        let mut screen = Screen::open();
        screen.import(CODES);
        let form = json!({"op":"editPlace","key":"0","label":"Pilote","code":"ZY","siteType":"preprod"});
        screen.state.run(&form, &[]).unwrap();
        screen.play("applyPlaces");
        let html = screen.import(PLACES);
        assert!(html.contains("non appliqués. La liste a changé depuis leur import."));
        let codes = screen.codes();
        assert_eq!(codes["Pilote"][0], "ZY");
        assert_eq!(codes["Lilas"], json!([null, null, null]), "aucun code deviné");
        // Le même fichier de codes, redonné après les lieux, les complète.
        screen.import(r#"{"TAGS":[{"Site":"Rivage *","Tag":"QZ"}]}"#);
        assert_eq!(screen.codes()["Atelier Ouest"][0], "QZ");
    }

    fn go(screen: &mut Screen, input: Value, hosts: &[Value]) -> Result<Value, String> {
        let r = screen.state.run(&input, hosts);
        if r.is_err() && input["op"] == "dropPlaces" {
            assert!(screen.state.pending.is_none());
        }
        r
    }
    fn dropped(text: &str) -> Value {
        use base64::{engine::general_purpose::STANDARD, Engine};
        json!({"op":"dropPlaces","name":"lieux.tsv","data":STANDARD.encode(text)})
    }
    #[test]
    fn deposer_verifier_confirmer_puis_recalculer() {
        let mut screen = Screen::open();
        let before = screen.list();
        let seen = go(&mut screen, dropped("Endroit\tSigle\nAtelier\tQZ\nDépôt\tZX"), &[]).unwrap();
        assert!(string(&seen["html"]).contains("Rien n’est encore importé"));
        // Une colonne manquante, puis un code refusé : rien n’est importé, la correspondance reste.
        for (cols, why) in [(json!({"op":"mapPlaces"}), "colonne du nom"), (json!({"op":"mapPlaces","label":"0","code":"0"}), "un seul champ")] {
            let html = go(&mut screen, cols, &[]).unwrap();
            assert!(string(&html["html"]).contains(why) && screen.state.pending.is_none());
        }
        assert_eq!(screen.list(), before);
        let html = go(&mut screen, json!({"op":"mapPlaces","label":"0","code":"1"}), &[]).unwrap();
        assert!(string(&html["html"]).contains("Confirmer les changements"));
        assert_eq!(screen.list(), before);
        let hosts = [json!({"businessSite":"QZ"}), json!({"businessSite":"QZ"})];
        let out = go(&mut screen, json!({"op":"applyPlaces"}), &hosts).unwrap();
        assert!(string(&out["html"]).contains("<td>QZ</td><td>Explicite</td><td>2</td>"), "{}", out["html"]);
        assert_eq!(screen.codes()["Atelier"][0], "QZ");
        // Un fichier refusé dit sa cause et laisse la liste en place.
        let before = screen.list();
        for text in ["", "{", "Nom;Code\nUn"] {
            assert!(go(&mut screen, dropped(text), &[]).is_err());
        }
        assert!(go(&mut screen, json!({"op":"mapPlaces","label":"0"}), &[]).is_err());
        assert_eq!(screen.list(), before);
    }
    #[test]
    fn fusion_origine_et_effectifs_inconnus() {
        let mut screen = Screen::open();
        // Le sélecteur propose la même correspondance que le dépôt quand le fichier a des codes.
        assert!(screen.preview("Site;Alias;Code site\nCampus;Fac;AA\nCampus Nord;;BB\nVide;;").contains("Vérifiez la colonne"));
        go(&mut screen, json!({"op":"mapPlaces","label":"0","aliases":"1","code":"2"}), &[]).unwrap();
        go(&mut screen, json!({"op":"applyPlaces"}), &[]).unwrap();
        let hosts = [json!({"businessSite":"AA"}), json!({"businessSite":"BB"})];
        let seen = go(&mut screen, json!({"op":"open"}), &[]).unwrap();
        // Sans relevé, aucun effectif n’est inventé.
        assert!(seen["places"].as_array().unwrap().iter().all(|p| p["posts"].is_null()));
        assert!(!string(&seen["html"]).contains("<td>0</td>"));
        let seen = go(&mut screen, json!({"op":"open"}), &hosts).unwrap();
        let find = |name: &str, seen: &Value| {
            let list = screen.list();
            let i = list["places"].as_array().unwrap().iter().position(|p| p["label"] == name).unwrap();
            (i.to_string(), seen["places"][i].clone())
        };
        let ((a, one), (b, _), (_, none)) = (find("Campus", &seen), find("Campus Nord", &seen), find("Vide", &seen));
        assert_eq!((&one["posts"], &one["code"], &none["posts"], &none["code"]), (&json!(1), &json!(true), &json!(0), &json!(false)));
        let html = go(&mut screen, json!({"op":"mergePlaces","key":a,"other":b}), &hosts).unwrap();
        assert!(string(&html["html"]).contains("Confirmer la fusion") && string(&html["html"]).contains("Fusion de « Campus Nord » dans « Campus »"));
        assert_eq!(screen.codes().len(), 3);
        // Annuler ne change rien. Confirmer garde les postes des deux codes.
        go(&mut screen, json!({"op":"cancelPlaces"}), &hosts).unwrap();
        assert!(go(&mut screen, json!({"op":"applyPlaces"}), &hosts).is_err());
        go(&mut screen, json!({"op":"mergePlaces","key":a,"other":b}), &hosts).unwrap();
        let out = go(&mut screen, json!({"op":"applyPlaces"}), &hosts).unwrap();
        assert_eq!(screen.codes()["Campus"], json!(["AA", null, ["BB"]]));
        assert_eq!(out["controle"][0]["posts"], 1);
        assert!(out["doublons"]["total"] == 0);
    }
    #[test]
    fn un_mauvais_fichier_de_lieux_ne_perd_pas_les_codes() {
        let mut screen = Screen::open();
        screen.import(CODES);
        screen.preview("Site;Alias\nAutre;Essai");
        screen.play("cancelPlaces");
        FILE.set("illisible".into());
        let input = json!({"op":"importPlaces","mode":"complete"});
        assert!(screen.state.run(&input, &[]).is_err());
        screen.import(PLACES);
        assert_eq!(screen.codes()["Atelier Ouest"][0], "QZ");
    }

    #[test]
    fn des_regles_ambigues_ne_bloquent_pas_l_import_des_lieux() {
        let mut screen = Screen::open();
        screen.import(
            r#"{"CONF":[{"PreprodSite":"004"}],"TAGS":[{"Site":"004_PREPROD","Tag":"ZX"},
            {"Site":"Rivage *","Tag":"QZ"},{"Site":"Alpage*","Tag":"QZ"}]}"#,
        );
        let html = screen.import(PLACES);
        assert!(html.contains("non appliqués. Plusieurs lieux ou codes correspondent"));
        let codes = screen.codes();
        assert_eq!(codes.len(), 4);
        assert_eq!(codes["Lilas"], json!([null, null, null]), "aucun code deviné");
    }

    #[test]
    fn les_codes_lus_dans_l_annuaire_ne_dependent_pas_de_l_ordre() {
        let codes = json!({
            "OUSite":[{"Nom":"Groupe","OU":"OU=Groupe,DC=example,DC=invalid"}],
            "TAGS":[{"Site":"PREPROD","Tag":"ZX"}]
        })
        .to_string();
        let read = |files: [&str; 2]| {
            let mut list = json!({"format":FMT,"places":[]});
            let mut state = State::default();
            for text in files {
                state
                    .import(&list, text, "complete", &[], |catalog| {
                        catalog.discover("example.invalid", "", |_, _| {
                            Ok(vec![vec![
                                "Atelier OuestMN".into(),
                                "Lilas-KZ".into(),
                                "MontagneGH".into(),
                            ]])
                        })
                    })
                    .unwrap();
                // Confirmation, sans écrire de fichier.
                list = state.pending.take().unwrap().1;
                if let Some(codes) = state.next_codes.take() {
                    state.codes = codes;
                }
            }
            ["Lilas", "Atelier Ouest", "Montagne"].map(|name| {
                let rows = list["places"].as_array().unwrap();
                let p = rows.iter().find(|p| p["label"] == name).unwrap();
                (string(&p["code"]).to_owned(), p["linkedCodes"].clone())
            })
        };
        let expected = [("KZ", json!(["ZX"])), ("MN", json!(null)), ("GH", json!(null))]
            .map(|(code, links)| (code.to_owned(), links));
        assert_eq!(read([PLACES, &codes]), expected);
        assert_eq!(read([&codes, PLACES]), expected);
        let empty = json!({"format":FMT,"places":[]});
        let sites = prepare_import(&empty, &[PLACES], "complete").unwrap();
        for text in native_files(&sites) {
            assert_eq!(read([&codes, &text]), expected);
        }
    }

    // Avec OUSite, un tag sans fiche passe par une règle au lieu de créer un lieu.
    #[test]
    fn un_tag_code_son_lieu_aux_accents_et_a_la_ponctuation_pres() {
        let read = |tags: Value, places: &str| {
            let codes = json!({"TAGS":tags,"V2DirectorySites":[
                {"Name":"Campus","Code":"CA","OU":"OU=Campus,DC=example,DC=invalid"}]});
            let codes = codes.to_string();
            [[places, &codes], [&codes, places]].map(|files| {
                let mut screen = Screen::open();
                for text in files {
                    screen.import(text);
                }
                screen.codes()["Île Nord"][0].clone()
            })
        };
        let map = "Site;Alias\nÎle Nord;Quai Bleu";
        for name in ["Ile-Nord", "ile nord", "ÎLE NORD", "quai-bleu"] {
            let tags = json!([{"Site":"Île*","Tag":"ZZ"},{"Site":name,"Tag":"IN"}]);
            assert_eq!(read(tags, map), ["IN", "IN"], "{name}");
        }
        // Le nom exact prime. Deux codes rivaux ou un code déjà pris laissent la
        // fiche à vérifier, sans refuser le fichier.
        for (tags, code) in [
            (json!([{"Site":"Ile Nord","Tag":"IX"},{"Site":"Île Nord","Tag":"IN"}]), json!("IN")),
            (json!([{"Site":"Ile Nord","Tag":"IN"},{"Site":"Ile-Nord","Tag":"IN"}]), json!("IN")),
            (json!([{"Site":"Ile Nord","Tag":"IX"},{"Site":"Ile-Nord","Tag":"IN"}]), json!(null)),
            (json!([{"Site":"Ile-Nord","Tag":"CA"}]), json!(null)),
        ] {
            assert_eq!(read(tags, map), [code.clone(), code]);
        }
        // Un nom proche ne fait jamais refuser un fichier accepté sans lui.
        let tags = json!([{"Site":"Ile-Nord","Tag":"IN"},{"Site":"Port*","Tag":"IN"}]);
        let map = "Site;Alias\nÎle Nord;Quai\nPort Vert;Digue";
        assert_eq!(read(tags, map), [json!(null), json!(null)]);
    }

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
            string(&out["html"]).contains("Modifications 1 · Retraits 1 · Inchangés 24")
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
        assert!(html.contains("<td>AA</td><td>Explicite</td><td>3</td>"));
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
    fn un_lieu_qui_garde_un_poste_ne_se_supprime_pas() {
        let mut hosts = vec![json!({"name":"P990001VA001001","ou":"OU=ASTRAL-VA,OU=SITES,OU=WINDOWS 11,OU=Postes,DC=example,DC=invalid"})];
        crate::sites::annotate(&mut hosts[0]);
        enrich(&mut hosts);
        let at = bindings(&defaults(), &hosts).iter().position(|b| b.code == "VA").unwrap().to_string();
        let ask = |state: &mut State, op: &str, hosts: &[Value]| state.run(&json!({"op":op,"key":at}), hosts);
        let mut state = State::default();
        let refus = ask(&mut state, "deletePlace", &hosts).unwrap_err();
        assert!(refus.contains("Suppression refusée") && refus.contains("1 poste y est rattaché"), "{refus}");
        assert!(state.pending.is_none() && ask(&mut state, "applyPlaces", &hosts).is_err());
        // Sans relevé, le nombre est inconnu et l’aperçu le dit. Si le parc arrive ensuite, la confirmation refuse.
        let vue = ask(&mut state, "deletePlace", &[]).unwrap();
        assert!(string(&vue["html"]).contains("inconnus, aucun relevé chargé"));
        assert!(ask(&mut state, "applyPlaces", &hosts).unwrap_err().contains("Suppression refusée"));
        assert!(state.pending.is_none());
        // Le lieu vide se supprime, et l’éditeur connaît le nombre de postes.
        let vue = ask(&mut state, "deletePlace", &[json!({"name":"P990001ZZ001001","businessSite":"ZZ"})]).unwrap();
        assert!(string(&vue["html"]).contains("Postes associés actuellement · 0"));
    }
    #[test]
    fn les_lieux_a_moins_de_200_metres_se_lisent_sans_rien_changer() {
        let at = |label: &str, lat: f64, lon: f64| json!({"label":label,"town":"Village","lat":lat,"lon":lon,"aliases":[]});
        // Un degré de latitude vaut 111,195 km : 0,0017° font 189 m, 0,0019° font 211 m.
        let places = [at("Un", 46.0, 2.0), at("Deux", 46.0017, 2.0), at("Trois", 46.0036, 2.0), at("Un bis", 46.0, 2.0),
            at("Est", 10.0, 179.9995), at("Ouest", 10.0, -179.9995), json!({"label":"Sans point","aliases":[]}), json!({"label":"Sans point 2","aliases":[]})];
        let found = near(&places).into_iter().map(|(a, b, m)| (a, b, m.floor() as u32)).collect::<Vec<_>>();
        assert_eq!(found, [(0, 3, 0), (4, 5, 109), (0, 1, 189), (1, 3, 189)]);
        let mut html = String::new();
        let bindings = super::bindings(&json!({"format":FMT,"places":places}), &[]);
        near_list(&mut html, &places, &bindings);
        assert!(html.contains("Lieux à moins de 200 mètres · 4") && !html.contains("data-op"));
        let sheet = &crate::feuille::sheets(&html)[0];
        assert_eq!(sheet["rows"][2]["c"][4], json!({"n":189,"t":"189"}));
        assert_eq!(sheet["rows"][0]["c"][0], "Un · Village");
        html.clear();
        near_list(&mut html, &places[6..], &bindings);
        assert!(html.contains("Aucun parmi les lieux localisés"));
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
    fn le_siege_importe_garde_le_code_lu_sur_son_ou() {
        let map = "Site;Alias;Commune;Latitude site;Longitude site\nMarbre;Siège;Ville;46,5;3";
        let rules = json!({"TAGS":[{"Site":"PREPROD","Tag":"ZX"}]}).to_string();
        let places =
            prepare_import(&json!({"format":FMT,"places":[]}), &[map], "complete").unwrap();
        let hosts = vec![json!({"businessSite":"KZ","ouSite":"KZ","siteLabelOU":"Marbre"}); 40];
        assert_eq!(unmapped(&places, &hosts).len(), 0);
        let next = merge::combine_with(&places, &[&rules], "complete", &hosts, |_| {}).unwrap();
        assert_eq!(unmapped(&next, &hosts).len(), 0, "{}", next["places"]);
        assert_eq!(linked_codes(&next).unwrap()["ZX"], "KZ");
    }
    #[test]
    fn le_retrait_du_lien_de_preproduction_survit_a_l_import_suivant() {
        let rules = json!({"TAGS":[{"Site":"PREPROD","Tag":"ZX"}]}).to_string();
        let first = prepare_import(
            &json!({"format":FMT,"places":[]}),
            &["Site;Alias\nMarbre;Siège", &rules],
            "complete",
        )
        .unwrap();
        assert_eq!(linked_codes(&first).unwrap()["ZX"], "MA");
        // « Codes rattachés à ce site » vidé : « Laissez vide pour ne rien regrouper ».
        let split = edited(
            first,
            &json!({"key":"0","label":"Marbre","aliases":"Siège","code":"MA","siteType":"","linkedCodes":""}),
        )
        .unwrap();
        let hosts = [json!({"businessSite":"ZX"}), json!({"businessSite":"MA"})];
        assert_eq!(counts(&split, &hosts).get("ZX"), Some(&1));
        // Nouveau fichier d’agences, sans rapport avec la préproduction.
        let next = prepare_import(&split, &["Site;Alias\nAgence;Quai"], "complete").unwrap();
        assert_eq!(counts(&next, &hosts).get("ZX"), Some(&1), "{}", next["places"]);
    }
    #[test]
    fn le_retrait_de_la_preproduction_tient_avec_d_autres_codes_rattaches() {
        let form = |codes: &str| json!({"key":"0","label":"Marbre","aliases":"Siège","code":"MA","siteType":"","linkedCodes":codes});
        let rules = json!({"TAGS":[{"Site":"PREPROD","Tag":"ZX"}]}).to_string();
        let first = prepare_import(
            &json!({"format":FMT,"places":[]}),
            &["Site;Alias\nMarbre;Siège", &rules],
            "complete",
        )
        .unwrap();
        let several = edited(first, &form("BB | ZX")).unwrap();
        let split = edited(several, &form("BB")).unwrap();
        for raw in ["Site;Alias\nAgence;Quai", rules.as_str()] {
            let next = prepare_import(&split, &[raw], "complete").unwrap();
            assert_eq!(next["places"][0]["linkedCodes"], json!(["BB"]), "{raw}");
        }
        // Le bandeau permet toujours de revenir en arrière.
        let mut none = edited(split, &form("")).unwrap();
        assert_eq!(none["places"][0]["linkedCodes"], json!([]));
        none["places"][0]["lat"] = json!(46.5);
        none["places"][0]["lon"] = json!(3.0);
        let options = preprod_choice(&none, &bindings(&none, &[]), None).unwrap();
        assert_eq!(options, r#"<option value="MA">MA · Marbre</option>"#);
        let back = preprod_choice(&none, &bindings(&none, &[]), Some("MA")).unwrap();
        assert_eq!(back["places"][0]["linkedCodes"], json!(["ZX"]));
    }
    #[test]
    fn un_ecart_explique_par_le_rattachement_n_est_plus_signale() {
        let cfg = sample_links(); // BB → AA
        let mut hosts = [
            ("P123456BB123000", "AA"),
            ("P123456AA123000", "BB"),
            ("P123456AA123001", "CC"),
        ]
        .map(|(name, unit)| json!({"name":name,"ou":format!("OU=Lieu-{unit},OU=Sites,DC=test")}));
        for h in &mut hosts {
            crate::sites::annotate(h);
        }
        let issues = |list: &[Value]| {
            list.iter()
                .map(|h| string(&h["siteIssue"]).to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(issues(&hosts), ["Écart nom / OU"; 3]);
        enrich_with(&cfg, &mut hosts);
        assert_eq!(issues(&hosts), ["", "", "Écart nom / OU"]);
        // Le retrait du lien rend l’écart observé.
        let mut without = cfg.clone();
        without["places"][0].as_object_mut().unwrap().remove("linkedCodes");
        refresh(&without, &mut hosts);
        assert_eq!(issues(&hosts), ["Écart nom / OU"; 3]);
    }
    #[test]
    fn un_site_ad_en_minuscules_rejoint_le_meme_lieu_que_la_carte() {
        let cfg = json!({"format":FMT,"places":[
            {"label":"Centre","town":"Ville","aliases":[],"code":"NORD","lat":45.7,"lon":4.8}
        ]});
        let mut hosts = ["Nord", "Nord", "NORD"].map(|site| json!({"name":"PC","site":site}));
        for h in &mut hosts {
            crate::sites::annotate(h);
        }
        enrich_with(&cfg, &mut hosts);
        let (places, _) = resolve(&cfg, &hosts);
        let map = crate::studio::terrain::State::default()
            .update(&json!({"op":"focus","key":"NORD"}), &hosts, &[], &places, "")
            .unwrap();
        assert_eq!(map["focus"], json!([0, 1, 2]));
        assert_eq!(unmapped(&cfg, &hosts), Vec::<usize>::new());
        assert_eq!(counts(&cfg, &hosts)["NORD"], 3);
        assert!(hosts.iter().all(|h| h["siteTown"] == "Ville"));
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
        assert_eq!(
            edited(cfg, &form).unwrap()["places"][0]["linkedCodes"],
            json!([])
        );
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

    #[test]
    fn un_refus_d_ecriture_garde_l_apercu_du_lieu() {
        let Some(dossier) = crate::master::dossier_portable(
            "studio::locations::tests::un_refus_d_ecriture_garde_l_apercu_du_lieu",
            r#"{"format":"WAPTEXT-Master-2","server":"https://demo.invalid"}"#,
        ) else {
            return;
        };
        let mut state = State::default();
        state.run(&json!({"op":"open"}), &[]).unwrap();
        state.run(&json!({"op":"editPlace","key":"new","label":"Antenne Nord","town":"Exemple","code":"ZN","aliases":"Nord|AN","linkedCodes":"","siteType":"site","lat":"46.5","lon":"2.5"}), &[]).unwrap();
        let autre = std::fs::File::open(dossier.join("WAPTEXT-Master.json")).unwrap();
        autre.lock().unwrap();
        let refus = state.run(&json!({"op":"applyPlaces"}), &[]).unwrap_err();
        assert!(refus.contains("Réessayez"));
        autre.unlock().unwrap();
        drop(autre);
        state.run(&json!({"op":"applyPlaces"}), &[]).unwrap();
    }
}
