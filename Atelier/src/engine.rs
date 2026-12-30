//! Fusion pure. Les documents originaux ne sont ni renvoyés ni inscrits au journal.
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
#[cfg(all(windows, not(test)))]
#[path = "../../Rust/src/directory/domain.rs"]
mod domain;
#[path = "../../Rust/src/studio/locations/glpi.rs"]
mod glpi;
#[path = "../../Rust/src/studio/locations/headquarters.rs"]
mod headquarters;
mod naming;
#[cfg(all(windows, not(test)))]
#[path = "../../Rust/src/directory/ldap/api.rs"]
mod api;
#[cfg(all(windows, not(test)))]
#[path = "../../Rust/src/directory/ldap/reader.rs"]
mod reader;
#[cfg(any(not(windows), test))]
fn read_units(catalog: &mut pesto::Catalog) {
    catalog.unavailable();
}
#[cfg(all(windows, not(test)))]
fn read_units(catalog: &mut pesto::Catalog) {
    let (dns, _) = domain::detected();
    if domain::trusted_dns(&dns) {
        catalog.discover(&dns, "", reader::children);
    } else {
        catalog.unavailable();
    }
}
#[path = "../../Rust/src/studio/locations/pattern.rs"]
mod pattern;
// La console et l’atelier lisent les mêmes règles et exécutent les mêmes tests.
#[path = "../../Rust/src/studio/locations/pesto.rs"]
mod pesto;

type Data = Result<Value, String>;
const FMT: &str = "WAPTEXT-Sites-1";
const MASTER: &str = "WAPTEXT-Master-1";
const CONSOLE: &str = "Fichier enregistré par la console. Dans la console, exportez les sites depuis Configuration → Sites et lieux, puis choisissez ce fichier.";
const BAD: &str = "Format inconnu ou contenu non conforme.";
const BAD_LINKS: &str = "Rattachements invalides. Vérifiez le code de destination, les 32 codes sources maximum par site, les doublons, les chaînes et les cycles.";
const BAD_INPUT: &str = "Paramètres de fusion invalides.";
const LIMIT: usize = 250;
const DIRECTORY_SITES: &str = "Sites et unités d’organisation";
const SITE_CODES: &str = "Codes de sites";
const CSV_PLACES: &str = "Sites et communes";
const PREFERENCES: &str = "Préférences d’affichage";

fn allowed(v: &Value, keys: &[&str]) -> bool {
    v.as_object()
        .is_some_and(|obj| obj.keys().all(|k| keys.contains(&k.as_str())))
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn exact(s: &str) -> String {
    s.trim().to_lowercase()
}
fn clean(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && !normalize(s).is_empty()
        && !s.starts_with(['-', '+', '@', '=', '/', '.'])
        && !s.contains("//")
        && !s.contains("..")
        && s.chars()
            .all(|c| c.is_alphanumeric() || " &_'’()-;,–./".contains(c))
}
fn theme(t: &str) -> bool {
    matches!(t, "dark" | "light" | "system")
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

// serde_json a déjà contrôlé la syntaxe. Repérer également les clés dupliquées,
// y compris celles dont l'orthographe utilise les échappements Unicode.
pub(super) fn unique_keys(s: &str) -> bool {
    let b = s.as_bytes();
    let mut objects = Vec::<BTreeSet<String>>::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'{' => objects.push(BTreeSet::new()),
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

fn label(v: &Value) -> Result<&str, String> {
    v.as_str()
        .map(str::trim)
        .filter(|s| clean(s))
        .ok_or_else(|| BAD.to_owned())
}
fn place(v: &Value) -> Data {
    if !allowed(
        v,
        &[
            "label",
            "aliases",
            "code",
            "linkedCodes",
            "town",
            "lat",
            "lon",
            "siteType",
            "preprod",
            "preprodService",
            "services",
        ],
    ) {
        return Err(BAD.into());
    }
    let name = label(&v["label"])?;
    let town = match v.get("town") {
        None => "",
        Some(t) if t == "" => "",
        Some(t) => label(t)?,
    };
    let code = match v.get("code") {
        None => "",
        Some(c) => c.as_str().ok_or(BAD)?,
    }
    .to_ascii_uppercase();
    if !code.is_empty() && code != "-" && !valid_code(&code) {
        return Err(BAD.into());
    }
    let mut aliases = vec![];
    let mut seen = BTreeSet::from([normalize(name)]);
    if let Some(list) = v.get("aliases") {
        for a in list.as_array().filter(|v| v.len() <= 48).ok_or(BAD)? {
            // Dans une liste encodée, la barre verticale fait partie de
            // l’alias. Conserver les mêmes contrôles sur chaque composant.
            let value = a
                .as_str()
                .map(str::trim)
                .filter(|s| s.len() <= 128 && s.split('|').all(|part| clean(part.trim())))
                .ok_or(BAD)?;
            if seen.insert(normalize(value)) {
                aliases.push(value);
            }
        }
    }
    let coords = match (&v["lat"], &v["lon"]) {
        (Value::Null, Value::Null) => (None, None),
        (lat, lon) => {
            let (lat, lon) = (
                lat.as_f64().filter(|n| n.abs() <= 90.).ok_or(BAD)?,
                lon.as_f64().filter(|n| n.abs() <= 180.).ok_or(BAD)?,
            );
            if lat == 0. && lon == 0. {
                (None, None)
            } else {
                (Some(lat), Some(lon))
            }
        }
    };
    let mut row = json!({"label":name,"town":town,"aliases":aliases,"code":code,"lat":coords.0,"lon":coords.1});
    naming::read(v, &mut row)?;
    Ok(row)
}
struct Source {
    catalog: pesto::Catalog,
    kind: &'static str,
    rows: Vec<Value>,
    theme: Option<String>,
}
fn source(raw: &str) -> Result<Source, String> {
    if raw.len() > 2 * 1024 * 1024 || raw.contains('\0') {
        return Err(BAD.into());
    }
    let s = raw.trim().trim_start_matches('\u{feff}').trim_start();
    let mut catalog = pesto::Catalog::default();
    let (kind, sites, style) = if !s.starts_with('{') {
        (CSV_PLACES, glpi::csv(s)?, None)
    } else {
        let v: Value = serde_json::from_str(s).map_err(|_| BAD)?;
        if !unique_keys(s) {
            return Err(BAD.into());
        }
        match v.get("format").and_then(Value::as_str) {
            Some(MASTER) if allowed(&v, &["format", "sites", "theme"]) => {
                let t = match &v["theme"] {
                    Value::Null => None,
                    Value::String(t) if theme(t) => Some(t.clone()),
                    _ => return Err(BAD.into()),
                };
                ("WAPTEXT Master", v["sites"].clone(), t)
            }
            Some(FMT) => ("WAPTEXT Sites", v, None),
            Some("WAPTEXT-Master-2" | "WAPTEXT-Master-3") => return Err(CONSOLE.into()),
            Some("domenia.preferencesExport") => {
                let t = text(&v["interface"]["theme"]);
                if !allowed(
                    &v,
                    &[
                        "format",
                        "version",
                        "exportedAt",
                        "mode",
                        "values",
                        "interface",
                    ],
                ) || v["version"] != 1
                    || text(&v["mode"]).trim().is_empty()
                    || text(&v["exportedAt"]).trim().is_empty()
                    || !v["values"].as_object().is_some_and(|o| {
                        o.len() <= 512 && o.values().all(|x| x.to_string().len() <= 65536)
                    })
                    || !allowed(
                        &v["interface"],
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
                    || !theme(t)
                {
                    return Err(BAD.into());
                }
                return Ok(Source {
                    catalog,
                    kind: PREFERENCES,
                    rows: vec![],
                    theme: Some(t.to_owned()),
                });
            }
            None if v["kind"] == "pesto.references" => {
                (SITE_CODES, pesto::references(&v, &mut catalog)?, None)
            }
            None if pesto::recognizes(&v) => {
                (DIRECTORY_SITES, pesto::directory(&v, &mut catalog)?, None)
            }
            None if glpi::recognizes(&v) => (CSV_PLACES, glpi::parse(&v)?, None),
            _ => return Err(BAD.into()),
        }
    };
    if !allowed(&sites, &["format", "places"]) || sites["format"] != FMT {
        return Err(BAD.into());
    }
    // Vérifier chaque source avant fusion, même si le mode choisi en
    // écarte certaines lignes. Le même contrôle s’applique au résultat.
    pesto::linked_codes(&sites).map_err(|_| BAD_LINKS)?;
    let rows = sites["places"]
        .as_array()
        .filter(|v| v.len() <= LIMIT)
        .ok_or(BAD)?
        .iter()
        .map(place)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Source {
        catalog,
        kind,
        rows,
        theme: style,
    })
}

// Seule la section sites du dossier portable sert à retrouver une destination.
// Les préférences et identités du profil ne font jamais partie des sources.
pub(super) fn portable_sites(raw: &str) -> Result<Option<Value>, String> {
    let raw = raw.trim_start_matches('\u{feff}');
    let v: Value = serde_json::from_str(raw).map_err(|_| BAD)?;
    if !unique_keys(raw) {
        return Err(BAD.into());
    }
    match text(&v["format"]) {
        MASTER
            if allowed(&v, &["format", "theme", "sites"])
                && v.get("theme")
                    .is_some_and(|t| t.is_null() || theme(text(t))) => {}
        "WAPTEXT-Master-2" | "WAPTEXT-Master-3"
            if (v["format"] == "WAPTEXT-Master-3" || v.get("supervision").is_none())
                && allowed(
                    &v,
                    &[
                        "format",
                        "sites",
                        "rules",
                        "appearance",
                        "server",
                        "supervision",
                    ],
                ) =>
        {
            if v.get("sites").is_none() {
                return Ok(None);
            }
        }
        _ => return Err(BAD.into()),
    }
    if v["sites"]["format"] != FMT {
        return Err(BAD.into());
    }
    let rows = source(&v["sites"].to_string())?.rows;
    let mut seen = BTreeSet::new();
    let mut labels = BTreeMap::new();
    let mut stage = false;
    for (i, row) in rows.iter().enumerate() {
        let code = text(&row["code"]);
        if (valid_code(code) && !seen.insert(code))
            || (naming::status(row) == Some(true) && std::mem::replace(&mut stage, true))
            || names(row).any(|s| labels.insert(normalize(s), i).is_some_and(|j| i != j))
        {
            return Err(BAD.into());
        }
    }
    Ok(Some(json!({"format":FMT,"places":rows})))
}

fn options(v: Option<&Value>, codes: bool) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    if let Some(v) = v {
        for (k, v) in v
            .as_object()
            .filter(|o| o.len() <= LIMIT)
            .ok_or(BAD_INPUT)?
        {
            let mut s = v.as_str().ok_or(BAD_INPUT)?.to_owned();
            if codes {
                s = s.trim().to_ascii_uppercase();
                if s.is_empty() {
                    continue;
                }
            }
            if !clean(k)
                || if codes {
                    !valid_code(&s) && s != "-"
                } else {
                    !clean(&s)
                }
            {
                return Err(BAD_INPUT.into());
            }
            out.insert(k.clone(), s);
        }
    }
    Ok(out)
}

// Les décisions sont portables séparément du master. On reconstruit uniquement
// les champs reconnus, sans chemin source, fichier d'origine ou contenu de rapport.
pub(super) fn choices(input: &Value) -> Data {
    let policy = input.get("policy").map(text).unwrap_or("complete");
    let requested = input.get("theme").map(text).unwrap_or("auto");
    if !matches!(policy, "complete" | "replace" | "keep")
        || !(requested == "auto" || theme(requested))
    {
        return Err(BAD_INPUT.into());
    }
    let mut result = json!({
        "format":"WAPTEXT-Choix-1", "theme":requested, "policy":policy,
        "links":options(input.get("links"), false)?,
        "codes":options(input.get("codes"), true)?
    });
    if let Some(link) = input.get("preprodLink") {
        let source = text(&link["source"]);
        let target = text(&link["target"]).trim().to_ascii_uppercase();
        if !allowed(link, &["source", "target"]) || !valid_code(source) || !valid_code(&target) {
            return Err("Indiquez les codes de site de préproduction et de destination, de 1 à 8 lettres ou chiffres.".into());
        }
        result["preprodLink"] = json!({"source":source,"target":target});
    }
    Ok(result)
}

pub(super) fn restore(raw: &str) -> Data {
    if raw.len() > 2 * 1024 * 1024 {
        return Err(BAD_INPUT.into());
    }
    let input: Value = serde_json::from_str(raw).map_err(|_| BAD_INPUT)?;
    if !unique_keys(raw)
        || !allowed(
            &input,
            &["format", "theme", "policy", "links", "codes", "preprodLink"],
        )
        || input["format"] != "WAPTEXT-Choix-1"
        || ["theme", "policy", "links", "codes"]
            .iter()
            .any(|key| input.get(*key).is_none())
    {
        return Err(BAD_INPUT.into());
    }
    choices(&input)
}

fn names(row: &Value) -> impl Iterator<Item = &str> {
    std::iter::once(text(&row["label"]))
        .chain(row["aliases"].as_array().into_iter().flatten().map(text))
}

fn alias(row: &mut Value, value: &str) {
    // Au-delà du seuil, garder une ligne témoin qui bloque l’export.
    if row["aliases"].as_array().is_some_and(|v| v.len() > 48) {
        return;
    }
    if !names(row).any(|n| normalize(n) == normalize(value)) {
        if let Some(a) = row["aliases"].as_array_mut() {
            a.push(json!(value))
        }
    }
}

fn combine(dest: &mut Value, row: &Value, policy: &str, chosen: bool) -> bool {
    if policy == "keep" {
        return true;
    }
    let mut good = naming::merge(dest, row, policy == "replace");
    for key in ["town", "code", "lat", "lon"] {
        if row[key].is_null() || row[key] == "" {
            continue;
        }
        if dest[key].is_null() || dest[key] == "" || policy == "replace" {
            dest[key] = row[key].clone()
        } else if dest[key] != row[key] && !(key == "code" && chosen) {
            good = false
        }
    }
    for value in names(row) {
        alias(dest, value)
    }
    good
}

// Le service de préproduction ne désigne jamais un site de rattachement.
// Le choix manuel est lié au code d’origine, y compris après restauration.
fn attachable(sites: &Value) -> Option<String> {
    let source = pesto::unassigned_preprod(sites)?;
    let places = sites["places"].as_array()?;
    if places.iter().filter(|p| p["code"] == source).count() != 1 {
        return None;
    }
    Some(source.to_owned())
}

pub fn preview(input: &Value) -> Data {
    preview_with(input, None, |_| {})
}

pub(super) fn preview_in(input: &Value, config_dir: Option<&std::path::Path>) -> Data {
    preview_with(input, config_dir, read_units)
}

fn preview_with(
    input: &Value,
    config_dir: Option<&std::path::Path>,
    mut read: impl FnMut(&mut pesto::Catalog),
) -> Data {
    if !allowed(
        input,
        &[
            "op",
            "files",
            "policy",
            "theme",
            "links",
            "codes",
            "preprodLink",
            "filesOnly",
        ],
    ) || input.get("op").is_some_and(|op| op != "preview")
    {
        return Err(BAD_INPUT.into());
    }
    if input.get("filesOnly").is_some_and(|v| !v.is_boolean()) {
        return Err(BAD_INPUT.into());
    }
    let decisions = choices(input)?;
    let policy = text(&decisions["policy"]);
    let requested = text(&decisions["theme"]);
    let links = decisions["links"].as_object().ok_or(BAD_INPUT)?;
    let codes = decisions["codes"].as_object().ok_or(BAD_INPUT)?;
    let files = input["files"]
        .as_array()
        .filter(|v| !v.is_empty() && v.len() <= 32)
        .ok_or("Choisissez entre 1 et 32 fichiers.")?;
    let mut total = 0usize;
    let mut docs = vec![];
    let mut sources = vec![];
    let mut glpi = BTreeSet::<String>::new();
    let mut pesto = BTreeSet::<String>::new();
    let mut themes = BTreeSet::new();
    let mut targets = BTreeMap::<String, BTreeSet<String>>::new();
    let mut close = BTreeMap::<String, BTreeSet<String>>::new();
    let mut warnings = BTreeSet::<String>::new();
    let mut blocked = false;
    for (i, file) in files.iter().enumerate() {
        let n = i + 1;
        total = total.saturating_add(text(file).len());
        if total > 6 * 1024 * 1024 {
            return Err(format!("Fichier {n} · Taille totale dépassée."));
        }
        let doc = source(text(file)).map_err(|error| {
            let reason = match error.as_str() {
                known @ (pesto::REFERENCES
                | pesto::SERVICE
                | pesto::AMBIGUOUS
                | pesto::INVALID
                | BAD_LINKS
                | CONSOLE) => known,
                // Un doublon se corrige dans la source. Nommer le lieu à y chercher.
                twice if twice.ends_with(glpi::TWICE) && twice.len() < 512 => twice,
                _ => BAD,
            };
            format!("Fichier {n} · {reason}")
        })?;
        if let Some(t) = &doc.theme {
            themes.insert(t.clone());
        }
        let mut keys = BTreeSet::new();
        for row in &doc.rows {
            let name = text(&row["label"]);
            if !keys.insert(normalize(name)) {
                warnings.insert(format!("Fichier {n} · {}", glpi::twice(name)));
                blocked = true;
            }
            if matches!(doc.kind, DIRECTORY_SITES | SITE_CODES) {
                pesto.insert(name.to_owned());
            }
            if doc.kind == CSV_PLACES {
                glpi.insert(name.to_owned());
                for s in names(row) {
                    targets.entry(exact(s)).or_default().insert(name.to_owned());
                    close.entry(normalize(s)).or_default().insert(name.to_owned());
                }
            }
        }
        let count = if doc.kind == PREFERENCES {
            1
        } else {
            doc.rows.len()
        };
        let projection = match doc.kind {
            SITE_CODES => {
                "Noms et motifs des lieux, codes de sites et de services · libellés de services ignorés"
            }
            PREFERENCES => "Thème seul · comptes, widgets et autres préférences ignorés",
            CSV_PLACES => "Lieux, communes, alias et coordonnées · contacts et adresses ignorés",
            DIRECTORY_SITES => {
                "Sites, première OU, codes de services et préproduction · chemins et comptes ignorés"
            }
            _ => "Sites, règles de nommage et thème si présents",
        };
        let linked = doc
            .rows
            .iter()
            .map(|row| row["linkedCodes"].as_array().map_or(0, Vec::len))
            .sum::<usize>();
        sources
            .push(json!({"kind":doc.kind,"count":count, "projection":projection,"linked":linked}));
        docs.push(doc);
    }
    let chosen_theme = if theme(requested) {
        Some(requested.to_owned())
    } else if themes.len() > 1 {
        warnings
            .insert("Plusieurs thèmes importés. Choisissez un thème pour les départager.".into());
        blocked = true;
        None
    } else {
        themes.into_iter().next()
    };
    let mut catalogs = Vec::new();
    let mut directory = BTreeSet::new();
    if !blocked && !glpi.is_empty() && input["filesOnly"] != true {
        let count = docs.iter().filter(|d| d.catalog.has_roots()).count();
        if count == 1 {
            let places = docs
                .iter()
                .filter(|d| d.kind == CSV_PLACES)
                .flat_map(|d| d.rows.iter().flat_map(names))
                .map(str::to_owned)
                .collect::<Vec<_>>();
            if let Some(doc) = docs.iter_mut().find(|d| d.catalog.has_roots()) {
                read(&mut doc.catalog);
                doc.catalog
                    .align_declared(&mut doc.rows, places.iter().map(String::as_str))?;
                if let Some(status) = doc.catalog.directory_status() {
                    directory.insert(status.to_owned());
                }
            }
        } else if count > 1 {
            directory.insert("Plusieurs configurations de branches. Sélectionnez-en une seule pour consulter l’annuaire.".to_owned());
        }
    }
    let mut assigned = BTreeMap::<String, String>::new();
    let mut links_used = BTreeSet::new();
    let mut labels = BTreeMap::<String, usize>::new();
    let mut originals = BTreeMap::<String, BTreeSet<String>>::new();
    let mut rows: Vec<Value> = vec![];
    let mut origins: Vec<Vec<Value>> = vec![];
    for (i, doc) in docs.into_iter().enumerate() {
        let n = i + 1;
        if doc.catalog.has_rules() {
            if glpi.is_empty() && doc.kind == SITE_CODES {
                return Err(format!("Fichier {n} · {}", pesto::REFERENCES));
            }
            if glpi.is_empty() && doc.rows.is_empty() {
                return Err(pesto::NEED_PLACES.into());
            }
            catalogs.push((n, doc.catalog));
        }
        for mut row in doc.rows {
            let mut matching = "Nom";

            if matches!(doc.kind, DIRECTORY_SITES | SITE_CODES) {
                let original = text(&row["label"]).to_owned();
                let mut candidates: BTreeSet<_> = names(&row)
                    .filter_map(|s| targets.get(&exact(s)))
                    .flatten()
                    .cloned()
                    .collect();
                // À défaut de nom exact, un seul lieu aux accents et à la ponctuation près.
                let mut found = "Nom ou alias exact";
                if candidates.is_empty() {
                    let near: BTreeSet<_> = names(&row)
                        .filter_map(|s| close.get(&normalize(s)))
                        .flatten()
                        .cloned()
                        .collect();
                    if near.len() == 1 {
                        found = "Nom ou alias proche";
                        candidates = near;
                    }
                }
                let dest = if let Some(to) = links
                    .get(&original)
                    .and_then(Value::as_str)
                    .filter(|to| glpi.contains(*to))
                {
                    matching = "Lien manuel";
                    links_used.insert(original.clone());
                    Some(to.to_owned())
                } else if candidates.len() > 1 {
                    warnings.insert(format!("Fichier {n} · Plusieurs lieux du CSV correspondent à ce site. Choisissez le lien."));
                    blocked = true;
                    None
                } else {
                    matching = if candidates.is_empty() {
                        "Site distinct"
                    } else {
                        found
                    };
                    candidates.into_iter().next()
                };
                if let Some(name) = dest {
                    if assigned
                        .insert(name.clone(), original.clone())
                        .is_some_and(|prev| prev != original)
                    {
                        warnings.insert(format!("Fichier {n} · Plusieurs sites ciblent le même lieu du CSV. Revoyez les liens."));
                        blocked = true;
                    }
                    row["label"] = json!(name);
                    alias(&mut row, &original);
                } else if !glpi.is_empty()
                    && row["preprod"] != true
                    && row["siteType"] != "preprod"
                    && valid_code(text(&row["code"]))
                {
                    // Les unités de gestion et la préproduction peuvent rester
                    // séparées. Le rattachement se vérifie dans son propre champ.
                    warnings.insert(format!("Fichier {n} · Des sites codés restent sans lieu. Vérifiez leurs noms ou ouvrez les associations manuelles."));
                }
            }
            let key = exact(text(&row["label"]));
            if !codes.is_empty() && valid_code(text(&row["code"])) {
                originals
                    .entry(key.clone())
                    .or_default()
                    .insert(text(&row["code"]).to_owned());
            }
            if let Some(&j) = labels.get(&key) {
                let chosen = codes.contains_key(text(&rows[j]["label"]));
                let before = rows[j].clone();
                let ok = combine(&mut rows[j], &row, policy, chosen);
                let action = if !ok {
                    "Conflit"
                } else if before == rows[j] {
                    if policy == "keep" && before != row {
                        "Ignoré"
                    } else {
                        "Inchangé"
                    }
                } else if policy == "replace" {
                    "Remplacé"
                } else {
                    "Complété"
                };
                origins[j].push(json!({"source":n,"action":action,"via":matching}));
                if !ok {
                    warnings.insert(format!("Fichier {n} · Valeurs incompatibles. Précisez le code final ou choisissez de conserver ou de remplacer les données."));
                    blocked = true;
                }
            } else {
                if rows.len() >= LIMIT {
                    return Err(format!("Fichier {n} · Plus de 250 sites après fusion."));
                }
                labels.insert(key, rows.len());
                origins.push(vec![json!({"source":n,"action":"Ajouté","via":matching})]);
                rows.push(row);
            }
        }
    }
    // Les règles ne quittent jamais le lecteur. Les codes résolus suivent
    // le même traitement que les autres correspondances avant une correction.
    let rules: Vec<_> = catalogs.iter().map(|(n, c)| (*n, c)).collect();
    for (n, index) in pesto::Catalog::apply(&rules, &mut rows, &glpi)? {
        let row = &rows[index];
        originals
            .entry(exact(text(&row["label"])))
            .or_default()
            .insert(text(&row["code"]).to_owned());
        origins[index]
            .push(json!({"source":n,"action":"Code trouvé","via":"Nom ou alias du lieu"}));
    }
    if links_used.len() != links.len() {
        warnings.insert(
            "Un lien ne correspond plus aux fichiers chargés. Retirez-le ou corrigez-le.".into(),
        );
        blocked = true;
    }
    // Un rattachement peut désigner un code sans fiche. Une correction
    // ne doit ni libérer un tel code ni l'attribuer à un autre site.
    let linked_sources: BTreeSet<_> = rows
        .iter()
        .flat_map(|row| row["linkedCodes"].as_array().into_iter().flatten())
        .map(|code| text(code).to_owned())
        .collect();
    let mut index = BTreeMap::new();
    let mut by_code = BTreeSet::new();
    let mut codes_used = 0;
    for (i, row) in rows.iter_mut().enumerate() {
        if let Some(code) = codes.get(text(&row["label"])) {
            let old = originals.get(&exact(text(&row["label"])));
            let new = text(code);
            let moved = old
                .into_iter()
                .flatten()
                .map(String::as_str)
                .find(|src| *src != new && linked_sources.contains(*src))
                .or_else(|| {
                    (linked_sources.contains(new) && !old.is_some_and(|s| s.contains(new)))
                        .then_some(new)
                });
            if let Some(reserved) = moved {
                warnings.insert(format!("Le code {reserved} est déjà rattaché dans les fichiers importés. Retirez la correction manuelle ou modifiez le rattachement dans la source."));
                blocked = true;
            } else {
                row["code"] = json!(code);
            }
            codes_used += 1;
        }
        let code = text(&row["code"]);
        if !matches!(code, "" | "-") && !by_code.insert(code.to_owned()) {
            warnings.insert(
                "Un code désigne plusieurs sites. Attribuez un code distinct à chaque lieu.".into(),
            );
            blocked = true;
        }
        if row["aliases"].as_array().is_some_and(|v| v.len() > 48) {
            warnings.insert("Un site dépasse 48 alias. Réduisez la liste dans la source.".into());
            blocked = true;
        }
        for name in names(row) {
            if index.insert(normalize(name), i).is_some_and(|j| j != i) {
                warnings.insert("Un nom ou un alias correspond à plusieurs sites. Vérifiez les liens et les libellés.".into());
                blocked = true;
            }
        }
    }
    if rows
        .iter()
        .filter(|row| naming::status(row) == Some(true))
        .count()
        > 1
    {
        warnings.insert("Plusieurs sites de préproduction. Vérifiez les correspondances ou retirez la source en conflit.".into());
        blocked = true;
    }
    if codes_used != codes.len() {
        warnings.insert(
            "Un code manuel cible un libellé absent du résultat. Actualisez les codes.".into(),
        );
        blocked = true;
    }
    if rows.is_empty() && chosen_theme.is_none() {
        warnings.insert("Aucun site ni thème exploitable.".into());
        blocked = true;
    }
    let mut sites = json!({"format":FMT,"places":rows});
    let source = attachable(&sites);
    let mut portable_target = None;
    let mut seat_target = None;
    let previous = if source.is_some() && decisions.get("preprodLink").is_none() {
        config_dir
            .map(super::portable::sites)
            .transpose()?
            .flatten()
    } else {
        None
    };
    if let Some(code) = source
        .as_deref()
        .filter(|_| !blocked && !glpi.is_empty() && !pesto.is_empty())
    {
        seat_target = headquarters::suggest(
            &mut sites,
            previous.as_ref(),
            text(&decisions["preprodLink"]["target"]),
        )?;
        if let Some(target) = &seat_target {
            pesto::attach(&mut sites, code, target)?;
        }
    }
    if let Some(choice) = decisions.get("preprodLink") {
        if source.as_deref() != choice["source"].as_str() {
            warnings.insert("Le rattachement manuel ne correspond plus à la préproduction. Retirez le choix puis vérifiez les sources.".into());
            blocked = true;
        } else {
            // Un refus ne doit laisser aucune destination partiellement créée
            // dans l’aperçu. Une fiche synthétique n’a pas de fichier source.
            let mut candidate = sites.clone();
            match pesto::attach(
                &mut candidate,
                text(&choice["source"]),
                text(&choice["target"]),
            ) {
                Err(message) => {
                    warnings.insert(message);
                    blocked = true;
                }
                Ok(()) => {
                    let places = candidate["places"].as_array().ok_or(BAD)?;
                    if places
                        .iter()
                        .skip(origins.len())
                        .flat_map(names)
                        .any(|n| index.contains_key(&normalize(n)))
                    {
                        warnings.insert("La nouvelle destination porte le nom ou l’alias d’un autre lieu. Précisez le code de ce lieu.".into());
                        blocked = true;
                    } else {
                        origins.resize_with(places.len(), Vec::new);
                        sites = candidate;
                    }
                }
            }
        }
    } else if let Some(previous) = previous {
        match pesto::restore_preprod(&mut sites, &previous) {
            Ok(Some((_, target))) => {
                let places = sites["places"].as_array().ok_or(BAD)?;
                origins.resize_with(places.len(), Vec::new);
                portable_target = Some(target);
            }
            Ok(None) => {}
            Err(message) => {
                warnings.insert(message);
                blocked = true;
            }
        }
    }
    // Des sources valides séparément peuvent former une chaîne après
    // association, ou partager un code source après une correction manuelle.
    if let Err(message) = pesto::linked_codes(&sites) {
        warnings.insert(message);
        blocked = true;
    }
    if serde_json::to_vec_pretty(&sites).map_err(|_| BAD)?.len() >= 510 * 1024 {
        warnings.insert("Le fichier des sites atteint 510 Kio. Réduisez les alias ou les services avant l’export.".into());
        blocked = true;
    }
    let coverage = pesto::coverage(sites["places"].as_array().ok_or(BAD)?, &glpi)
        .map(|(coded, total)| json!({"coded":coded,"total":total}));
    Ok(json!({
        "coverage":coverage, "directory":directory,
        "preprodSource":source, "portableTarget":portable_target, "seatTarget":seat_target, "origins":origins,
        "sources":sources,"warnings":warnings,"blocked":blocked,"pesto":pesto,"glpi":glpi,
        "master":{"format":MASTER,"sites":sites,"theme":chosen_theme}
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    const CSV:&str="\u{feff}Type;Id;VilleId;Nom;Alias;Latitude;Longitude;Contact;Adresse\r\nSite;a;b;\"Île; Ouest\";Ouest | Îlot;43,123;5.25;\"exclu\nprivé\";Rue\r\nVille;b;;Test;;;;;\r\n";
    fn prefs(t: &str) -> String {
        json!({"format":"domenia.preferencesExport","version":1,"mode":"directory","exportedAt":"2026-01-01","values":{"secret":"exclu"},"interface":{"theme":t}}).to_string()
    }
    fn site(label: &str, code: &str) -> String {
        json!({"format":FMT,"places":[{"label":label,"code":code}]}).to_string()
    }
    #[test]
    fn la_supervision_ne_modifie_pas_la_reprise_des_sites() {
        let mut master = json!({
            "format":"WAPTEXT-Master-3",
            "supervision":{"active":"b1","boards":[{"id":"b1","title":"Synthèse","widgets":[],"slides":[]}]}
        });
        assert!(portable_sites(&master.to_string()).unwrap().is_none());
        master["sites"] = json!({"format":FMT,"places":[
            {"label":"Atelier","code":"AA","aliases":[],"town":"","linkedCodes":["BB"]},
            {"label":"Pilote","code":"BB","aliases":[],"town":"","preprod":true}
        ]});
        let sites = portable_sites(&master.to_string()).unwrap().unwrap();
        assert_eq!(sites["places"][0]["linkedCodes"], json!(["BB"]));
        assert!(sites.get("supervision").is_none());
        master["format"] = json!("WAPTEXT-Master-2");
        assert!(portable_sites(&master.to_string()).is_err());
    }
    #[test]
    fn une_seule_fiche_quand_le_nom_declare_differe_du_lieu() {
        let map = "Site;Alias\nAtelier;Rivage";
        let cfg = json!({"OUSite":[{"Nom":"Groupe","OU":"OU=Groupe,DC=example,DC=invalid"}],
            "V2DirectorySites":[{"Name":"Agence","OU":"OU=Rivage-BB,OU=Groupe,DC=example,DC=invalid","Code":"XY"}]})
            .to_string();
        for pair in [json!([map, cfg]), json!([cfg, map])] {
            let result = preview_with(&json!({"files":pair}), None, |c| {
                c.discover("example.invalid", "", |_, _| {
                    Ok(vec![vec!["Rivage-BB".into()]])
                })
            })
            .unwrap();
            assert_eq!(result["blocked"], false);
            let rows = result["master"]["sites"]["places"].as_array().unwrap();
            assert_eq!(rows.len(), 2);
            assert!(rows
                .iter()
                .any(|r| r["label"] == "Atelier" && r["code"] == "XY"));
        }
    }

    #[test]
    fn portabilite_des_codes_des_ou_apres_decouverte() {
        let map = "Site;Alias\nAtelier;Agence\nLilas;Siège\nSommet;Mont";
        let cfg = json!({"OUSite":[{"Nom":"Groupe","OU":"OU=Exemple,DC=example,DC=invalid"}],
            "CONF":[{"PreprodSite":"007"}],"TAGS":[{"Site":"PREPROD","Tag":"ZX"}],
            "NameCatalogue":[{"Site":"MN","Service":"032"}]})
        .to_string();
        for pair in [json!([map, cfg]), json!([cfg, map])] {
            let input = json!({"files":pair});
            let result = preview_with(&input, None, |c| {
                c.discover("example.invalid", "", |_, _| {
                    Ok(vec![vec!["AgenceMN".into(), "Lilas-KZ".into()]])
                })
            })
            .unwrap();
            assert_eq!(result["blocked"], false);
            assert_eq!(result["coverage"], json!({"coded":2,"total":3}));
            let rows = result["master"]["sites"]["places"].as_array().unwrap();
            let at = |s: &str| rows.iter().find(|r| r["label"] == s).unwrap();
            assert_eq!(at("Atelier")["code"], "MN");
            assert_eq!(at("Atelier")["services"], json!(["032"]));
            assert_eq!(at("Lilas")["linkedCodes"], json!(["ZX"]));
            assert_eq!(at("Lilas")["code"], "KZ");
            assert_eq!(at("Sommet")["code"], "");
            for excluded in ["AgenceMN", "Lilas-KZ", "OU=", "DC="] {
                assert!(!result.to_string().contains(excluded));
            }
            let copy = preview_with(
                &json!({"files":[result["master"].to_string()]}),
                None,
                |_| panic!("Relecture autonome"),
            )
            .unwrap();
            assert_eq!(copy["master"], result["master"]);
            let offline = preview_with(&json!({"files":pair,"filesOnly":true}), None, |_| {
                panic!("Hors ligne")
            })
            .unwrap();
            assert_eq!(offline["coverage"], json!({"coded":1,"total":3}));
        }
    }

    #[test]
    fn codes_des_lieux_dans_les_deux_ordres_et_sans_invention() {
        let map = "Site;Alias\nAtelier Ouest;Rivage Bleu\nCampus;École Nord\nMontagne;Alpage";
        let cfg = json!({"OUSite":[{"Nom":"Organisme","OU":"OU=Org,DC=example"}],
            "TAGS":[{"Site":"Rivage *","Tag":"QZ"},{"Site":"Rivage Bleu","Tag":"KY"},{"Site":"école [ns]*","Tag":"JW"}],
            "NameCatalogue":[{"Site":"KY","Service":"012"}],
            "ReferenceData":{"ServiceLabels":[{"Site":"JW","Service":"027","Name":"EXCLU"}]}});
        let wrapped =
            json!({"kind":"pesto.configuration","schema":1,"version":"test","configuration":cfg});
        for source in [cfg, wrapped] {
            for files in [
                json!([map, source.to_string()]),
                json!([source.to_string(), map]),
            ] {
                let result = preview(&json!({"files":files})).unwrap();
                assert_eq!(result["blocked"], false);
                assert_eq!(result["coverage"], json!({"coded":2,"total":3}));
                let rows = result["master"]["sites"]["places"].as_array().unwrap();
                let at = |s: &str| rows.iter().find(|r| r["label"] == s).unwrap();
                assert_eq!(at("Atelier Ouest")["code"], "KY");
                assert_eq!(at("Atelier Ouest")["services"], json!(["012"]));
                assert_eq!(at("Campus")["code"], "JW");
                assert_eq!(at("Campus")["services"], json!(["027"]));
                assert_eq!(at("Montagne")["code"], "");
                assert_eq!(at("Organisme")["code"], "");
                for key in ["EXCLU", "DC=", "Rivage *", "TAGS"] {
                    assert!(!result.to_string().contains(key));
                }
            }
        }
    }
    #[test]
    fn plusieurs_catalogues_dans_les_deux_ordres() {
        let map = "Site;Alias\nAtelier;Lilas";
        let cfg = |label: &str, code: &str| {
            json!({"OUSite":[], "TAGS":[{"Site":label,"Tag":code}]}).to_string()
        };
        let large = cfg("Lil*", "YY");
        let precise = cfg("Lilas", "ZZ");
        for files in [json!([map, large, precise]), json!([precise, large, map])] {
            let result = preview(&json!({"files":files})).unwrap();
            assert_eq!(result["master"]["sites"]["places"][0]["code"], "ZZ");
        }
        let other = cfg("Lilas", "WW");
        assert!(preview(&json!({"files":[map,precise,other]})).is_err());
    }

    #[test]
    fn code_explicite_prioritaire_et_conflits_entre_alias() {
        let map = "Site;Alias\nAtelier Ouest;Rivage Bleu|École";
        let cfg = json!({"V2DirectorySites":[{"Name":"Atelier Ouest","Code":"JZ","OU":"OU=Ouest,DC=example"}],
            "TAGS":[{"Site":"Rivage Bleu","Tag":"RT"},{"Site":"École","Tag":"GH"}]});
        let result = preview(&json!({"files":[map,cfg.to_string()]})).unwrap();
        assert_eq!(result["master"]["sites"]["places"][0]["code"], "JZ");
        let bad = json!({"OUSite":[],"TAGS":cfg["TAGS"]});
        assert!(preview(&json!({"files":[map,bad.to_string()]})).is_err());
        let refs = json!({"kind":"pesto.references","schema":1,"version":"test","sites":[{"pattern":"Rivage *","code":"QZ"}],"services":[]});
        let result = preview(&json!({"files":[refs.to_string(),map]})).unwrap();
        assert_eq!(result["master"]["sites"]["places"][0]["code"], "QZ");
    }

    #[test]
    fn un_nom_se_rapproche_aux_accents_et_a_la_ponctuation_pres() {
        let map = "Site;Alias\nPort Est;Île Bleue";
        for name in ["Port-Est", "portest", "Ile-Bleue"] {
            let tags = json!([{"Site":name,"Tag":"IN"}]);
            let refs = json!({"kind":"pesto.references","schema":1,"version":"test",
                "sites":[{"pattern":name,"code":"IN"}],"services":[]});
            for codes in [
                json!({"TAGS":tags}),
                json!({"TAGS":tags,"OUSite":[{"Nom":"Campus","OU":"OU=Campus,DC=example,DC=invalid"}]}),
                refs,
            ] {
                let codes = codes.to_string();
                for files in [[map, &codes], [&codes, map]] {
                    let result = preview(&json!({"files":files})).unwrap();
                    assert_eq!(result["blocked"], false, "{name} {}", result["warnings"]);
                    assert_eq!(result["coverage"], json!({"coded":1,"total":1}), "{name}");
                }
            }
        }
    }

    #[test]
    fn un_lieu_cite_deux_fois_est_nomme() {
        let table = "Type;Id;VilleId;Nom;Alias;Latitude;Longitude\nVille;1;;Ville;;;\n\
            Site;2;1;Port Est;Quai;;\nSite;3;1;Port-Est;Digue;;";
        let cities = json!({"Settings":{"Cities":{"Sites":[
            {"Id":"1","Name":"Port Est"},{"Id":"2","Name":"Port-Est"}]}}});
        let simple = "Site;Alias\nPort Est;Quai\nPort-Est;Digue";
        for raw in [simple, table, &cities.to_string()] {
            let message = match preview(&json!({"files":[raw]})) {
                Ok(result) => {
                    assert_eq!(result["blocked"], true);
                    result["warnings"].to_string()
                }
                Err(message) => message,
            };
            let cause = "Fichier 1 · Le lieu « Port-Est » figure deux fois";
            assert!(message.contains(cause), "{message}");
        }
        // Le texte d’un fichier refusé pour une autre raison n’est pas répété.
        let long = format!("Site;Alias\n{0};Quai\n{0};Digue", "x".repeat(4096));
        let error = preview(&json!({"files":[long]})).unwrap_err();
        assert!(error.ends_with(BAD), "{error}");
    }

    #[test]
    fn references_litterales_et_reprise_des_liens() {
        let value = json!({"schema":1,"kind":"pesto.references","version":"demo",
          "sites":[{"pattern":"Ouest","code":"az"}],
          "services":[{"site":"AZ","code":"045","name":"EXCLU"}]});
        let mut req = json!({"files":[CSV,value.to_string()]});
        let result = preview(&req).unwrap();
        assert_eq!(result["blocked"], false);
        assert_eq!(result["sources"][1]["kind"], "Codes de sites");
        assert_eq!(
            result["master"]["sites"]["places"][0]["services"],
            json!(["045"])
        );
        assert_eq!(result["origins"][0][1]["via"], "Nom ou alias exact");
        assert_eq!(result["master"]["sites"]["places"][0]["code"], "AZ");
        assert!(!result.to_string().contains("EXCLU"));
        let mut renamed = value.clone();
        renamed["sites"][0]["pattern"] = json!("Antenne");
        req["files"][1] = json!(renamed.to_string());
        req["links"] = json!({"Antenne":"Île; Ouest"});
        let resumed = restore(&choices(&req).unwrap().to_string()).unwrap();
        let result = preview(&json!({"files":req["files"],"links":resumed["links"]})).unwrap();
        assert_eq!(result["blocked"], false);
        assert_eq!(result["origins"][0][1]["via"], "Lien manuel");
        assert_eq!(result["master"]["sites"]["places"][0]["code"], "AZ");
        for (ptr, invalid) in [
            ("/schema", json!(2)),
            ("/version", json!("")),
            ("/sites/0/pattern", json!("Ouest*")),
            ("/sites/0/pattern", json!("OU=Ouest,DC=exclu")),
            ("/sites/0/code", json!("-")),
            (
                "/sites",
                json!([{"pattern":"A","code":"AA"},{"pattern":"a","code":"BB"}]),
            ),
            (
                "/sites",
                json!([{"pattern":"A","code":"AA"},{"pattern":"B","code":"aa"}]),
            ),
            ("/services", json!([{"site":"AZ","code":"045"}])),
        ] {
            let mut bad = value.clone();
            *bad.pointer_mut(ptr).unwrap() = invalid;
            let error = preview(&json!({"files":[bad.to_string()]})).unwrap_err();
            assert_eq!(error, format!("Fichier 1 · {}", pesto::REFERENCES));
        }
        let mut mixed = value;
        mixed["POLICY"] = json!({});
        assert!(preview(&json!({"files":[mixed.to_string()]})).is_err());
    }
    #[test]
    fn preproduction_et_services_sans_domaine() {
        let doc = json!({
            "OUSite":[{"Nom":"Ouest","OU":"OU=Campus,OU=Parent,DC=example,DC=invalid"}],
            "OUBase":[{"Nom":"PREPROD","OU":"OU=Campus,OU=Parent,DC=example,DC=invalid"}],
            "V2DirectorySites":[{"Name":"Antenne","Code":"AZ","OU":"OU=Campus,OU=Parent,DC=example,DC=invalid"}],
            "CONF":[{"PreprodSite":"007","Password":"EXCLU"}],
            "NameCatalogue":[{"Site":"AZ","Service":"042","Name":"EXCLU"},{"Site":"*","Service":"999"}]
        }).to_string();
        for files in [vec![CSV, &doc], vec![&doc, CSV]] {
            let v = preview(&json!({"files":files})).unwrap();
            assert_eq!(v["blocked"], false);
            let m = &v["master"];
            let row = &m["sites"]["places"][0];
            assert_eq!(m["sites"]["places"].as_array().unwrap().len(), 1);
            assert_eq!(row["preprod"], true);
            assert_eq!(row["siteType"], "preprod");
            assert_eq!(row["preprodService"], "007");
            assert_eq!(row["services"], json!(["042"]));
            assert_eq!(row["code"], "AZ");
            assert_eq!(row["lat"], 43.123);
            assert_eq!(
                preview(&json!({"files":[m.to_string()]})).unwrap()["master"],
                *m
            );
            for forbidden in ["EXCLU", "OU=", "DC=", "Parent", "999"] {
                assert!(!v.to_string().contains(forbidden));
            }
        }
        let standalone = json!({"CONF":[{"PreprodSite":"004"}]}).to_string();
        let data = preview(&json!({"files":[standalone]})).unwrap();
        let row = &data["master"]["sites"]["places"][0];
        assert_eq!(row["preprodService"], "004");
        assert_eq!(row["code"], "");
        assert!(row["lat"].is_null() && row["lon"].is_null());
        let invalid = json!({"CONF":[{"PreprodSite":"CHAMP_EXCLU"}]}).to_string();
        let error = preview(&json!({"files":[invalid]})).unwrap_err();
        assert_eq!(error, format!("Fichier 1 · {}", pesto::SERVICE));
    }

    #[test]
    fn conflits_de_nommage() {
        let site = |mut fields: Value| {
            if fields.get("label").is_none() {
                fields["label"] = json!("Campus");
            }
            json!({"format":FMT,"places":[fields]}).to_string()
        };
        let first = site(json!({"preprod":true,"preprodService":"001","services":["001","002"]}));
        let second = site(json!({"siteType":"preprod","services":["003","002"]}));
        let merged = preview(&json!({"files":[first,second]})).unwrap();
        assert_eq!(merged["blocked"], false);
        assert_eq!(
            merged["master"]["sites"]["places"][0]["services"],
            json!(["001", "002", "003"])
        );
        for other in [
            site(json!({"siteType":"site"})),
            site(json!({"label":"Est","preprod":true})),
            site(json!({"siteType":"preprod","preprodService":"002"})),
        ] {
            assert_eq!(
                preview(&json!({"files":[first,other]})).unwrap()["blocked"],
                true
            );
        }
        let other = site(json!({"siteType":"site"}));
        let changed = preview(&json!({"files":[first,other],"policy":"replace"})).unwrap();
        let row = &changed["master"]["sites"]["places"][0];
        assert_eq!(row["siteType"], "site");
        assert!(row.get("preprodService").is_none() && row.get("preprod").is_none());
        for fields in [
            json!({"preprod":"true"}),
            json!({"siteType":"prod"}),
            json!({"preprod":false,"siteType":"preprod"}),
            json!({"preprodService":"007"}),
            json!({"preprod":true,"preprodService":7}),
            json!({"services":["AAA","aaa"]}),
            json!({"services":["1234567"]}),
            json!({"services":["OU=Centre"]}),
            json!({"services":(0..257).map(|k|k.to_string()).collect::<Vec<_>>()}),
        ] {
            assert!(preview(&json!({"files":[site(fields)]})).is_err());
        }
    }

    #[test]
    fn rapprochement_et_relecture() {
        let p=json!({"OUSite":[{"Nom":"Atelier","OU":"OU=Nord,OU=Parent,DC=exclu"}],"TAGS":[{"Site":"Nord","Tag":"AB"}],"CONF":[{"password":"exclu"}]}).to_string();
        for files in [
            vec![CSV.to_owned(), p.clone(), prefs("dark")],
            vec![p.clone(), prefs("dark"), CSV.to_owned()],
        ] {
            let v =
                preview(&json!({"op":"preview","files":files,"links":{"Atelier":"Île; Ouest"}}))
                    .unwrap();
            assert_eq!(v["blocked"], false);
            assert!(
                !v.to_string().contains("exclu")
                    && !v.to_string().contains("Rue")
                    && !v.to_string().contains("OU=")
            );
            let m = &v["master"];
            let item = &m["sites"]["places"][0];
            assert_eq!(item["town"], "Test");
            assert_eq!(item["lat"], 43.123);
            assert_eq!(item["code"], "AB");
            assert!(names(item).any(|s| s == "Atelier"));
            assert_eq!(m["theme"], "dark");
            assert_eq!(
                preview(&json!({"files":[m.to_string()]})).unwrap()["master"],
                *m
            );
        }
    }
    #[test]
    fn alias_et_valeurs_manquantes() {
        let p = json!({"OUSite":[{"Nom":"Atelier","OU":"OU=Ouest,DC=example"}]}).to_string();
        let out = preview(&json!({"files":[p,CSV]})).unwrap();
        assert_eq!(out["blocked"], false);
        assert_eq!(
            out["master"]["sites"]["places"].as_array().unwrap().len(),
            1
        );
        assert_eq!(
            preview(&json!({"files":[prefs("system")]})).unwrap()["blocked"],
            false
        );
        assert_eq!(
            preview(&json!({"files":[site("Nord","")]})).unwrap()["master"]["theme"],
            Value::Null
        );
    }
    #[test]
    fn decisions() {
        let mut v = json!({"files":[site("Nord","AA"),site("Nord","BB")]});
        assert_eq!(preview(&v).unwrap()["blocked"], true);
        for (policy, result) in [("keep", "AA"), ("replace", "BB")] {
            v["policy"] = json!(policy);
            assert_eq!(
                preview(&v).unwrap()["master"]["sites"]["places"][0]["code"],
                result
            );
        }
        v = json!({"files":[site("Nord","AA"),site("Sud","AA"),prefs("dark"),prefs("light")]});
        assert_eq!(preview(&v).unwrap()["blocked"], true);
        v["codes"] = json!({"Sud":"bb"});
        v["theme"] = json!("system");
        let done = preview(&v).unwrap();
        assert_eq!(done["blocked"], false);
        assert_eq!(done["master"]["theme"], "system");
    }
    #[test]
    fn association_obsolete_et_codes_vides() {
        let empty =
            preview(&json!({"files":[site("Atelier","ZZ")],"codes":{"Atelier":""}})).unwrap();
        assert_eq!(empty["master"]["sites"]["places"][0]["code"], "ZZ");
        let bad = preview(&json!({"files":[CSV],"links":{"Inconnu":"Île; Ouest"}})).unwrap();
        assert_eq!(bad["blocked"], true);
        assert!(!bad.to_string().contains("Inconnu"));
        let repeated =
            preview(&json!({"files":[CSV.to_owned()+"Site;z;b;Île Ouest;X;43;5;;\n"]})).unwrap();
        assert_eq!(repeated["blocked"], true);
    }

    #[test]
    fn entrees_non_fiables() {
        for raw in [
            CSV.replace(";a;b;", ";a;c;"),
            CSV.replace("43,123", "95"),
            CSV.replace("43,123", "NaN"),
            site("OU=exclu", "ZZ"),
            site("a@example.invalid", "ZZ"),
            r#"{"format":"exclu","fo\u0072mat":"WAPTEXT-Sites-1","places":[]}"#.to_owned(),
            prefs("contrast"),
            r#"{"unknown":"exclu"}"#.to_owned(),
        ] {
            let error = preview(&json!({"files":[CSV,raw]})).unwrap_err();
            assert!(error.contains("Fichier 2") && !error.contains("exclu"));
        }
    }

    fn attached(label: &str, code: &str, links: Value) -> String {
        json!({"format":FMT,"places":[{"label":label,"code":code,"linkedCodes":links}]}).to_string()
    }
    #[test]
    fn linked_codes_round_trip_and_merge_policies() {
        let first = attached("Alpha", "AA", json!(["BB"]));
        let next = attached("Alpha", "AA", json!(["CC", "BB"]));
        let linked_site = site("Beta", "BB");
        for files in [
            vec![&first, &next, &linked_site],
            vec![&next, &first, &linked_site],
        ] {
            let result = preview(&json!({"files":files})).unwrap();
            assert_eq!(result["blocked"], false);
            let master = &result["master"];
            assert_eq!(
                master["sites"]["places"][0]["linkedCodes"],
                json!(["BB", "CC"])
            );
            assert_eq!(master["sites"]["places"][1]["code"], "BB");
            for source in [master, &master["sites"]] {
                assert_eq!(
                    preview(&json!({"files":[source.to_string()]})).unwrap()["master"],
                    *master
                );
            }
        }
        let other = attached("Alpha", "AA", json!(["CC"]));
        for (policy, expected) in [("keep", "BB"), ("replace", "CC")] {
            let result = preview(&json!({"files":[first,other],"policy":policy})).unwrap();
            assert_eq!(result["blocked"], false);
            assert_eq!(
                result["master"]["sites"]["places"][0]["linkedCodes"],
                json!([expected])
            );
        }
        let max = attached(
            "Alpha",
            "AA",
            json!((0..32).map(|k| k.to_string()).collect::<Vec<_>>()),
        );
        assert_eq!(preview(&json!({"files":[max]})).unwrap()["blocked"], false);
        assert_eq!(
            preview(&json!({"files":[max,first]})).unwrap()["blocked"],
            true
        );
    }
    #[test]
    fn linked_codes_conflicts_across_sources_and_manual_edits() {
        let first = attached("Alpha", "AA", json!(["BB"]));
        for other in [
            attached("Gamma", "CC", json!(["BB"])),
            attached("Beta", "BB", json!(["AA"])),
            attached("Beta", "BB", json!(["CC"])),
        ] {
            for pair in [[&first, &other], [&other, &first]] {
                let v = preview(&json!({"files":pair})).unwrap();
                assert_eq!(v["blocked"], true);
                assert!(!v["warnings"].as_array().unwrap().is_empty());
            }
        }
        for destination in ["BB", "-"] {
            let result = preview(&json!({"files":[first],"codes":{"Alpha":destination}})).unwrap();
            assert_eq!(result["blocked"], true);
        }
        for invalid in [
            json!("BB"),
            json!(["BB", "BB"]),
            json!(["AA"]),
            json!(["OU=EXCLU"]),
            json!([""]),
            json!([123]),
        ] {
            let bad = attached("Alpha", "AA", invalid);
            let error = preview(&json!({"files":[bad]})).unwrap_err();
            assert!(!error.contains("EXCLU"));
        }
    }

    #[test]
    fn manual_codes_cannot_move_linked_sources_or_claim_missing_ones() {
        let imported = json!({"format":FMT,"places":[
            {"label":"Alpha","code":"AA","linkedCodes":["BB","DD"]},
            {"label":"Pilote","code":"BB","preprod":true},
            {"label":"Gamma","code":"CC"}
        ]})
        .to_string();
        for edits in [
            json!({"Pilote":"ZZ"}),
            json!({"Pilote":"-"}),
            json!({"Pilote":"ZZ","Gamma":"BB"}),
            json!({"Gamma":"DD"}),
        ] {
            let result = preview(&json!({"files":[imported],"codes":edits})).unwrap();
            assert_eq!(result["blocked"], true);
            assert!(result["warnings"].to_string().contains("déjà rattaché"));
            assert_eq!(result["master"]["sites"]["places"][1]["code"], "BB");
            assert_eq!(result["master"]["sites"]["places"][2]["code"], "CC");
        }
        let good =
            preview(&json!({"files":[imported],"codes":{"Pilote":"bb","Gamma":"XY"}})).unwrap();
        assert_eq!(good["blocked"], false);
        assert_eq!(good["master"]["sites"]["places"][2]["code"], "XY");
        let other = site("Pilote", "ZZ");
        for files in [[&other, &imported], [&imported, &other]] {
            let changed = preview(&json!({"files":files,"codes":{"Pilote":"ZZ"}})).unwrap();
            assert_eq!(changed["blocked"], true);
            assert!(changed["warnings"].to_string().contains("déjà rattaché"));
        }
    }

    #[test]
    fn preprod_choice_requires_a_single_unlinked_source() {
        let config = |code: &str| {
            json!({"format":FMT,"places":[
                {"label":"Préproduction","code":code,"preprod":true,"preprodService":"001"},
                {"label":"Alpha","code":"AA","lat":47.1,"lon":3.5}
            ]})
        };
        let mut original = config("BB");
        let mut request = json!({"files":[original.to_string()]});
        let view = preview(&request).unwrap();
        assert_eq!(view["preprodSource"], "BB");
        assert!(view["master"]["sites"]["places"][1]
            .get("linkedCodes")
            .is_none());
        request["preprodLink"] = json!({"source":"BB","target":"aa"});
        let chosen = preview(&request).unwrap();
        assert_eq!(chosen["blocked"], false);
        assert_eq!(chosen["preprodSource"], "BB");
        let target = &chosen["master"]["sites"]["places"][1];
        assert_eq!(target["label"], "Alpha");
        assert_eq!(target["lat"], 47.1);
        assert_eq!(target["linkedCodes"], json!(["BB"]));
        let saved = restore(&choices(&request).unwrap().to_string()).unwrap();
        assert_eq!(saved["preprodLink"], json!({"source":"BB","target":"AA"}));
        request["files"] = json!([config("CC").to_string()]);
        assert_eq!(preview(&request).unwrap()["blocked"], true);
        original["places"][1]["linkedCodes"] = json!(["BB"]);
        for source in [original, config(""), config("-")] {
            request["files"] = json!([source.to_string()]);
            let v = preview(&request).unwrap();
            assert!(v["preprodSource"].is_null());
            assert_eq!(v["blocked"], true);
            let fresh = preview(&json!({"files":[source.to_string()]})).unwrap();
            assert!(fresh["preprodSource"].is_null());
            assert_eq!(fresh["blocked"], false);
        }
        request["files"] = json!([config("BB").to_string()]);
        request["preprodLink"]["target"] = json!("BB");
        assert_eq!(preview(&request).unwrap()["blocked"], true);
        for invalid in [
            json!({"source":"BB","target":"OU=EXCLU"}),
            json!({"source":"BB","target":"AA","extra":1}),
            json!(true),
        ] {
            request["preprodLink"] = invalid;
            assert!(preview(&request).is_err());
        }
    }
}
