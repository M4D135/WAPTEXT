//! Projection des sites sans recopier la configuration ni les chemins LDAP.
use super::{clean, normalize, pattern::Pattern, valid_code, FMT};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const INVALID: &str = "Correspondances de sites invalides. Vérifiez OUSite, Nom et OU.";
pub(crate) const AMBIGUOUS: &str = "Plusieurs sites de l’annuaire partagent un nom, un alias ou un code. Corrigez les doublons avant l’import.";

// Un code source peut avoir sa propre fiche géographique, mais aucun
// rattachement ne doit traverser une seconde règle.
pub(crate) fn linked_codes(cfg: &Value) -> Result<BTreeMap<&str, &str>, String> {
    let mut links = BTreeMap::new();
    for row in cfg["places"].as_array().ok_or(INVALID)? {
        let Some(raw) = row.get("linkedCodes") else {
            continue;
        };
        let sources = raw
            .as_array()
            .filter(|v| v.len() <= 32)
            .ok_or("Chaque site accepte une liste de 32 codes rattachés au maximum.")?;
        let target = row["code"].as_str().unwrap_or_default();
        if !sources.is_empty() && !valid_code(target) {
            return Err("Indiquez le code WAPT du site qui reçoit les postes.".into());
        }
        for item in sources {
            let code = item
                .as_str()
                .filter(|c| valid_code(c))
                .ok_or("Un code rattaché doit contenir 1 à 8 lettres majuscules ou chiffres.")?;
            if links.insert(code, target).is_some() {
                return Err(
                    "Un code rattaché doit apparaître une seule fois dans le référentiel.".into(),
                );
            }
        }
    }
    if links.values().any(|target| links.contains_key(target)) {
        return Err("Les rattachements doivent être directs. Vérifiez les chaînes et les cycles entre sites.".into());
    }
    Ok(links)
}

pub(crate) fn unassigned_preprod(cfg: &Value) -> Option<&str> {
    let mut staging = cfg["places"]
        .as_array()?
        .iter()
        .filter(|s| s["preprod"] == true || s["siteType"] == "preprod");
    let site = staging.next()?;
    let source = site["code"].as_str().filter(|c| valid_code(c))?;
    let links = linked_codes(cfg).ok()?;
    if staging.next().is_some()
        || links.contains_key(source)
        || links.values().any(|&c| c == source)
    {
        return None;
    }
    Some(source)
}

/// Une copie récupère uniquement le lien de la préproduction importée.
/// Les données du dossier servent à identifier la destination, sans recopier
/// ses coordonnées, ses services, ses autres liens ou les fiches voisines.
pub(crate) fn restore_preprod(
    cfg: &mut Value,
    previous: &Value,
) -> Result<Option<(String, String)>, String> {
    let Some(source) = unassigned_preprod(cfg) else {
        return Ok(None);
    };
    let links = linked_codes(previous)?;
    let Some(&target) = links.get(source) else {
        return Ok(None);
    };
    let places = cfg["places"].as_array().ok_or(INVALID)?;
    let mut index = places.iter().position(|p| p["code"] == target);
    if index.is_none() {
        // Le CSV peut fournir la fiche du parent sans son code.
        let parent = previous["places"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .find(|p| p["code"] == target)
            .ok_or(INVALID)?;
        let names = |row: &Value| {
            std::iter::once(&row["label"])
                .chain(row["aliases"].as_array().into_iter().flatten())
                .filter_map(Value::as_str)
                .map(normalize)
                .collect::<BTreeSet<_>>()
        };
        let mut keys = names(parent);
        keys.insert(normalize(target));
        let mut matches = places
            .iter()
            .enumerate()
            .filter(|(_, row)| !names(row).is_disjoint(&keys));
        if let Some((i, row)) = matches.next() {
            if matches.next().is_some() || !row["code"].as_str().unwrap_or("").is_empty() {
                return Err(AMBIGUOUS.into());
            }
            index = Some(i);
        }
    }
    // Une liste explicitement importée, même vide, est prioritaire.
    if index.is_some_and(|i| places[i].get("linkedCodes").is_some()) {
        return Ok(None);
    }
    let source = source.to_owned();
    let mut next = cfg.clone();
    if let Some(i) = index {
        next["places"][i]["code"] = json!(target);
    }
    attach(&mut next, &source, target)?;
    *cfg = next;
    Ok(Some((source, target.to_owned())))
}

/// Ajout explicite sur une projection de sites. Un même lien réimporté
/// est sans effet. Ne jamais modifier les fiches si la règle est refusée.
pub(crate) fn attach(cfg: &mut Value, source: &str, target: &str) -> Result<(), String> {
    if !valid_code(source) || !valid_code(target) || source == target {
        return Err(
            "Indiquez deux codes de sites différents, de 1 à 8 lettres ou chiffres.".into(),
        );
    }
    let links = linked_codes(cfg)?;
    if let Some(&known) = links.get(source) {
        return if known == target {
            Ok(())
        } else {
            Err("Le code à rattacher a déjà un site de destination différent.".into())
        };
    }
    if links.contains_key(target) || links.values().any(|&v| v == source) {
        return Err("Les rattachements doivent être directs. Vérifiez les chaînes et les cycles entre sites.".into());
    }
    let rows = cfg["places"].as_array_mut().ok_or(INVALID)?;
    let index = if let Some(i) = rows.iter().position(|p| p["code"] == target) {
        i
    } else {
        let mut matches = rows
            .iter()
            .enumerate()
            .filter(|(_, row)| literal(row, target));
        if let Some((i, row)) = matches.next() {
            if matches.next().is_some() || row["code"].as_str().is_some_and(|c| !c.is_empty()) {
                return Err(AMBIGUOUS.into());
            }
            i
        } else {
            if rows.len() >= 250 {
                return Err("Impossible d'ajouter la destination au-delà de 250 sites.".into());
            }
            rows.push(record(target));
            rows.len() - 1
        }
    };
    let site = &mut rows[index];
    if site["linkedCodes"]
        .as_array()
        .is_some_and(|v| v.len() >= 32)
    {
        return Err("Chaque site accepte une liste de 32 codes rattachés au maximum.".into());
    }
    site["code"] = json!(target);
    if site.get("linkedCodes").is_none() {
        site["linkedCodes"] = json!([]);
    }
    site["linkedCodes"]
        .as_array_mut()
        .ok_or(INVALID)?
        .push(json!(source));
    Ok(())
}

fn name(raw: &str) -> Result<&str, String> {
    let s = raw.trim();
    if !clean(s)
        || normalize(s).is_empty()
        || !s
            .chars()
            .all(|c| c.is_alphanumeric() || " -_'’(),&.".contains(c))
    {
        return Err(INVALID.into());
    }
    Ok(s)
}

// Ne projeter que l'OU feuille. La virgule du nom peut être échappée
// sous forme littérale ou hexadécimale. Refuser les autres échappements
// au lieu de découper une portion incertaine du chemin.
fn unit_path(raw: &str) -> Result<(String, Vec<String>), String> {
    if raw.len() > 2048 || raw.contains('+') || raw.chars().any(char::is_control) {
        return Err(INVALID.into());
    }
    let mut result = None;
    let mut domain = false;
    let mut parts = vec![String::new()];
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        let part = parts.last_mut().ok_or(INVALID)?;
        match c {
            ',' => parts.push(String::new()),
            '\\' => match chars.next() {
                Some(',') => part.push(','),
                Some('2') if matches!(chars.next(), Some('c' | 'C')) => part.push(','),
                _ => return Err(INVALID.into()),
            },
            _ => part.push(c),
        }
    }
    let mut key = Vec::new();
    for item in parts {
        let (kind, part) = item.trim().split_once('=').ok_or(INVALID)?;
        key.push(item.trim().to_lowercase());
        if kind.eq_ignore_ascii_case("OU") && !domain && !part.is_empty() {
            if result.is_none() {
                result = Some(name(part)?.to_owned());
            }
        } else if kind.eq_ignore_ascii_case("DC") && !part.is_empty() && result.is_some() {
            domain = true;
        } else {
            return Err(INVALID.into());
        }
    }
    Ok((result.ok_or(INVALID)?, key))
}

pub const REFERENCES: &str = "Référentiel de codes invalide. Vérifiez la version, les doublons et les noms de sites. Pour les motifs, ajoutez le fichier des lieux.";
pub(crate) const SERVICE: &str = "Code service invalide ou ambigu. Vérifiez les paramètres de préproduction et le catalogue des services.";

pub fn recognizes(v: &Value) -> bool {
    v["kind"] == "pesto.configuration" || is_directory(v)
}

fn is_directory(v: &Value) -> bool {
    v.get("format").is_none()
        && v.get("kind").is_none()
        && (["OUSite", "V2DirectorySites", "OUBase", "TAGS"]
            .iter()
            .any(|k| v.get(*k).is_some())
            || v["CONF"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|row| row.get("PreprodSite").is_some())))
}

fn array<'a>(v: &'a Value, k: &str) -> Result<&'a [Value], String> {
    match v.get(k) {
        None => Ok(&[]),
        Some(value) => value
            .as_array()
            .filter(|v| v.len() <= 4096)
            .map(Vec::as_slice)
            .ok_or_else(|| INVALID.into()),
    }
}
fn code(v: &Value) -> Result<String, String> {
    let s = v.as_str().ok_or(INVALID)?.trim().to_ascii_uppercase();
    valid_code(&s).then_some(s).ok_or_else(|| INVALID.into())
}
fn service(v: &Value) -> Result<String, String> {
    code(v)
        .ok()
        .filter(|s| s.len() <= 6)
        .ok_or_else(|| SERVICE.into())
}
fn record(label: &str) -> Value {
    json!({"label":label,"aliases":[],"town":"","lat":null,"lon":null,"code":""})
}
fn add_service(place: &mut Value, s: String) -> Result<(), String> {
    if place.get("services").is_none() {
        place["services"] = json!([])
    }
    let list = place["services"].as_array_mut().ok_or(SERVICE)?;
    if !list.iter().any(|x| *x == s) {
        if list.len() >= 256 {
            return Err(SERVICE.into());
        }
        list.push(json!(s));
    }
    Ok(())
}
fn literal(place: &Value, token: &str) -> bool {
    std::iter::once(&place["label"])
        .chain(place["aliases"].as_array().into_iter().flatten())
        .any(|name| {
            name.as_str()
                .is_some_and(|s| s.to_lowercase() == token.to_lowercase())
        })
}
fn preprod(place: &mut Value) {
    place["preprod"] = json!(true);
    place["siteType"] = json!("preprod");
}

#[cfg_attr(not(any(test, windows)), allow(dead_code))]
#[path = "site_ous.rs"]
mod site_ous;

// Le périmètre et les règles restent privés pendant la sélection.
#[derive(Clone, Default)]
pub(crate) struct Catalog {
    ad: site_ous::Plan,
    exact: BTreeMap<String, String>,
    // Les mêmes noms, aux accents et à la ponctuation près.
    close: BTreeMap<String, BTreeSet<String>>,
    patterns: Vec<(Pattern, String)>,
    services: BTreeMap<String, BTreeSet<String>>,
}

pub(crate) const CONFLICT: &str = "Plusieurs lieux ou codes correspondent aux mêmes règles. Vérifiez les noms, alias et motifs de sites.";
pub(crate) const NEED_PLACES: &str =
    "Ajoutez les lieux pour appliquer les règles de codes de sites.";

impl Catalog {
    pub(crate) fn has_rules(&self) -> bool {
        !self.exact.is_empty() || !self.patterns.is_empty() || self.ad.has_codes()
    }

    /// Règle qui a donné le code de ce lieu, pour la colonne Origine.
    #[allow(dead_code)]
    pub(super) fn origin(&self, row: &Value) -> Option<&'static str> {
        let code = row["code"].as_str().filter(|c| valid_code(c))?;
        let names = std::iter::once(&row["label"])
            .chain(row["aliases"].as_array().into_iter().flatten())
            .filter_map(Value::as_str)
            .collect::<Vec<_>>();
        if names.iter().any(|n| {
            self.exact.get(&n.to_lowercase()).is_some_and(|c| c == code)
                || self.close.get(&normalize(n)).is_some_and(|c| c.contains(code))
        }) {
            return Some("Explicite");
        }
        if names.iter().any(|n| self.ad.lookup(n).into_iter().flatten().any(|(_, c)| c.as_str() == code)) {
            return Some("OU");
        }
        let pattern = |n: &&str| self.patterns.iter().any(|(p, c)| c == code && p.matches(n));
        names.iter().any(pattern).then_some("Motif")
    }

    fn keep_name(&mut self, name: &str, code: String) -> Option<String> {
        let key = normalize(name);
        if !key.is_empty() {
            self.close.entry(key).or_default().insert(code.clone());
        }
        self.exact.insert(name.to_lowercase(), code)
    }

    fn keep_service(&mut self, site: &str, value: &Value) -> Result<(), String> {
        let c = site.trim().to_ascii_uppercase();
        if self.exact.values().any(|v| *v == c) || self.patterns.iter().any(|(_, v)| *v == c) {
            self.services.entry(c).or_default().insert(service(value)?);
        } else if self.has_roots() && valid_code(&c) {
            if let Ok(s) = service(value) {
                self.services.entry(c).or_default().insert(s);
            }
        }
        Ok(())
    }

    // Sur un nom ou un alias donné, le premier motif le plus précis
    // l'emporte. Deux alias de même priorité ne doivent pas se contredire.
    fn find<'a>(
        &'a self,
        row: &Value,
        budget: &mut usize,
    ) -> Result<Option<(usize, &'a str)>, String> {
        let names = std::iter::once(&row["label"])
            .chain(row["aliases"].as_array().into_iter().flatten())
            .filter_map(Value::as_str)
            .collect::<Vec<_>>();
        let mut codes = BTreeSet::new();
        for name in &names {
            if let Some(c) = self.exact.get(&name.to_lowercase()) {
                codes.insert(c.as_str());
            }
        }
        let mut best = (!codes.is_empty()).then_some(usize::MAX);
        if codes.is_empty() {
            for name in &names {
                *budget = budget.checked_sub(self.patterns.len()).ok_or(INVALID)?;
                let mut winner = None;
                for (p, c) in &self.patterns {
                    let score = p.specificity() + 1; // Zéro est réservé aux suffixes.
                    if winner.is_none_or(|(n, _)| score > n) && p.matches(name) {
                        winner = Some((score, c.as_str()));
                    }
                }
                if let Some((score, c)) = winner {
                    if Some(score) > best {
                        codes.clear();
                        best = Some(score);
                    }
                    if best == Some(score) {
                        codes.insert(c);
                    }
                }
            }
        }
        // Comparer les règles sur les noms d’OU et sur les lieux à priorité
        // égale. Un joker sur le lieu ne doit pas masquer le tag exact de l’OU.
        if self.ad.has_codes() {
            for name in names {
                for (score, code) in self.ad.lookup(name).into_iter().flatten() {
                    if Some(*score) > best {
                        codes.clear();
                        best = Some(*score);
                    }
                    if best == Some(*score) {
                        codes.insert(code.as_str());
                    }
                }
            }
        }
        if codes.len() > 1 {
            return Err(CONFLICT.into());
        }
        Ok(codes
            .pop_first()
            .map(|code| (best.unwrap_or(usize::MAX), code)))
    }

    // Un nom rapproché aux accents et à la ponctuation près ne fait jamais
    // refuser un fichier que les autres règles suffisent à lire.
    pub(crate) fn apply(
        catalogs: &[(usize, &Self)],
        rows: &mut [Value],
        labels: &BTreeSet<String>,
    ) -> Result<Vec<(usize, usize)>, String> {
        let before = rows.to_vec();
        Self::assign(catalogs, rows, labels, true).or_else(|_| {
            rows.clone_from_slice(&before);
            Self::assign(catalogs, rows, labels, false)
        })
    }

    // Les lieux doivent venir du fichier géographique. Une unité parente,
    // une fiche de préproduction et un nom de poste ne sont pas des cibles.
    fn assign(
        catalogs: &[(usize, &Self)],
        rows: &mut [Value],
        labels: &BTreeSet<String>,
        near: bool,
    ) -> Result<Vec<(usize, usize)>, String> {
        let mut assigned = Vec::new();
        if labels.is_empty() || !catalogs.iter().any(|(_, c)| c.has_rules()) {
            return Ok(assigned);
        }
        let mut used = BTreeSet::new();
        for r in rows.iter() {
            if let Some(c) = r["code"].as_str().filter(|c| valid_code(c)) {
                used.insert(c.to_owned());
            }
            for c in r["linkedCodes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                used.insert(c.to_owned());
            }
        }
        let mut budget = 1_000_000;
        for (i, r) in rows.iter_mut().enumerate() {
            if !labels.contains(r["label"].as_str().unwrap_or_default())
                || r["preprod"] == true
                || r["siteType"] == "preprod"
                || !r["code"].as_str().unwrap_or_default().is_empty()
            {
                continue;
            }
            // Une règle exacte prime sur les motifs, même si les sources
            // sont choisies en sens inverse. Refuser les égalités ambiguës.
            let mut matches = Vec::new();
            let mut close = BTreeMap::new();
            for &(source, catalog) in catalogs {
                if let Some((score, code)) = catalog.find(r, &mut budget)? {
                    matches.push((score, code, source));
                }
                for name in std::iter::once(&r["label"])
                    .chain(r["aliases"].as_array().into_iter().flatten())
                    .filter_map(Value::as_str)
                {
                    let codes = catalog.close.get(&normalize(name));
                    close.extend(codes.into_iter().flatten().map(|c| (c.as_str(), source)));
                }
            }
            // À défaut de nom exact, un nom proche passe avant un motif. Deux
            // codes rivaux ou un code déjà pris laissent la fiche à vérifier.
            if near && close.len() == 1 && matches.iter().all(|m| m.0 != usize::MAX) {
                matches.extend(
                    close
                        .into_iter()
                        .filter(|(c, _)| !used.contains(*c))
                        .map(|(c, source)| (usize::MAX, c, source)),
                );
            }
            if let Some(&(best, c, source)) = matches.iter().max_by_key(|m| m.0) {
                if matches
                    .iter()
                    .any(|&(score, code, _)| score == best && code != c)
                    || !used.insert(c.to_owned())
                {
                    return Err(CONFLICT.into());
                }
                r["code"] = json!(c);
                let services: BTreeSet<_> = catalogs
                    .iter()
                    .flat_map(|(_, catalog)| catalog.services.get(c).into_iter().flatten())
                    .collect();
                for service in services {
                    add_service(r, service.clone())?;
                }
                assigned.push((source, i));
            }
        }
        Ok(assigned)
    }
}

pub(crate) fn coverage(places: &[Value], labels: &BTreeSet<String>) -> Option<(usize, usize)> {
    if labels.is_empty() {
        return None;
    }
    let coded = places
        .iter()
        .filter(|r| {
            labels.contains(r["label"].as_str().unwrap_or_default())
                && r["code"].as_str().is_some_and(valid_code)
        })
        .count();
    Some((coded, labels.len()))
}

#[cfg(test)]
fn matches_stage(pattern: &str, alias: &str) -> Result<bool, String> {
    Ok(Pattern::new(pattern)?.matches(alias))
}

fn alias(place: &mut Value, token: &str) -> Result<(), String> {
    if normalize(token) != normalize(place["label"].as_str().ok_or(INVALID)?)
        && !place["aliases"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .any(|v| v.as_str().is_some_and(|s| normalize(s) == normalize(token)))
    {
        let aliases = place["aliases"].as_array_mut().ok_or(INVALID)?;
        if aliases.len() >= 48 {
            return Err(INVALID.into());
        }
        aliases.push(json!(token));
    }
    Ok(())
}

pub fn references(value: &Value, catalog: &mut Catalog) -> Result<Value, String> {
    fn only(row: &Value, keys: &[&str]) -> bool {
        row.as_object()
            .is_some_and(|obj| obj.keys().all(|k| keys.contains(&k.as_str())))
    }
    if !only(value, &["schema", "kind", "version", "sites", "services"])
        || value["kind"] != "pesto.references"
        || value["schema"] != 1
        || !value["version"]
            .as_str()
            .is_some_and(|s| !s.trim().is_empty() && !s.chars().any(char::is_control))
    {
        return Err(REFERENCES.into());
    }
    let mut places = vec![];
    let mut labels = BTreeSet::new();
    let mut codes = BTreeMap::new();
    for row in value["sites"]
        .as_array()
        .filter(|v| (1..=250).contains(&v.len()))
        .ok_or(REFERENCES)?
    {
        let raw = row["pattern"].as_str().ok_or(REFERENCES)?.trim();
        let pattern = Pattern::new(raw).map_err(|_| REFERENCES)?;
        if pattern.is_wildcard() {
            if !only(row, &["pattern", "code"]) || !labels.insert(raw.to_lowercase()) {
                return Err(REFERENCES.into());
            }
            catalog
                .patterns
                .push((pattern, code(&row["code"]).map_err(|_| REFERENCES)?));
            continue;
        }
        let label = name(raw).map_err(|_| REFERENCES)?;
        let c = code(&row["code"]).map_err(|_| REFERENCES)?;
        if !only(row, &["pattern", "code"])
            || !labels.insert(normalize(label))
            || codes.insert(c.clone(), places.len()).is_some()
        {
            return Err(REFERENCES.into());
        }
        let mut item = record(label);
        item["code"] = json!(c);
        places.push(item)
    }
    let mut seen = BTreeSet::new();
    for row in value["services"]
        .as_array()
        .filter(|v| v.len() <= 4096)
        .ok_or(REFERENCES)?
    {
        let site = code(&row["site"]).map_err(|_| REFERENCES)?;
        let s = service(&row["code"]).map_err(|_| REFERENCES)?;
        if !only(row, &["name", "site", "code"])
            || !row["name"].as_str().is_some_and(|s| !s.trim().is_empty())
            || !seen.insert((site.clone(), s.clone()))
        {
            return Err(REFERENCES.into());
        }
        if let Some(i) = codes.get(&site) {
            add_service(&mut places[*i], s)?;
        } else {
            catalog.keep_service(&site, &row["code"])?;
        }
    }
    Ok(json!({"format":FMT,"places":places}))
}

#[cfg(test)]
fn parse(value: &Value) -> Result<Value, String> {
    directory(value, &mut Catalog::default())
}

pub fn directory(value: &Value, catalog: &mut Catalog) -> Result<Value, String> {
    // L'enveloppe d'export n'est pas réimportée comme profil. Son empreinte
    // et sa version ne font pas autorité pour la projection des seuls sites.
    let value = if value["kind"] == "pesto.configuration" {
        if value["schema"] != 1
            || value.get("format").is_some()
            || !value["version"]
                .as_str()
                .is_some_and(|s| !s.trim().is_empty() && !s.chars().any(char::is_control))
        {
            return Err(INVALID.into());
        }
        &value["configuration"]
    } else {
        value
    };
    if !is_directory(value) {
        return Err(INVALID.into());
    }
    // La valeur historique PreprodSite est une facette SERVICE. Le site
    // se déduit uniquement d'une entrée explicite, jamais de ce numéro.
    let mut pre_service = None;
    for row in array(value, "CONF")? {
        if let Some(v) = row.get("PreprodSite").filter(|v| !v.is_null() && **v != "") {
            let s = service(v)?;
            if pre_service.as_ref().is_some_and(|old| old != &s) {
                return Err(SERVICE.into());
            }
            pre_service = Some(s)
        }
    }
    let mut pre_unit = None;
    for row in array(value, "OUBase")? {
        if row["Nom"]
            .as_str()
            .is_some_and(|s| s.trim().eq_ignore_ascii_case("PREPROD"))
        {
            let dn = row["OU"].as_str().ok_or(INVALID)?.trim();
            if pre_unit.replace(unit_path(dn)?).is_some() {
                return Err(AMBIGUOUS.into());
            }
        }
    }
    let mut places: Vec<Value> = vec![];
    let mut units = BTreeMap::new();
    let mut explicit = BTreeSet::new();
    for key in ["OUSite", "V2DirectorySites"] {
        let v2 = key == "V2DirectorySites";
        for row in array(value, key)? {
            let label = name(
                row[if v2 { "Name" } else { "Nom" }]
                    .as_str()
                    .ok_or(INVALID)?,
            )?;
            let dn = row["OU"].as_str().ok_or(INVALID)?.trim();
            let (unit, id) = unit_path(dn)?;
            let known = units.get(&id).copied();
            let index = known.unwrap_or(places.len());
            if (v2 && !explicit.insert(index)) || (!v2 && known.is_some()) {
                return Err(AMBIGUOUS.into());
            }
            if known.is_none() {
                if places.len() >= 250 {
                    return Err(INVALID.into());
                }
                units.insert(id.clone(), index);
                places.push(record(label));
            }
            let item = &mut places[index];
            alias(item, label)?;
            alias(item, &unit)?;
            if v2 {
                item["code"] = json!(code(&row["Code"])?);
            }
        }
    }

    // Les anciens exports décrivent souvent la préproduction par un libellé
    // de TAGS distinct du nom de son OU. Aucun numéro de service ne constitue
    // à lui seul un code de site ou un lien entre deux sites.
    let mut special = vec![String::from("PREPROD")];
    if let Some(service) = &pre_service {
        special.extend([
            service.clone(),
            format!("{service}_PREPROD"),
            format!("{service}_PROD_A_NOMMER"),
        ]);
    }
    let mut stage_codes = BTreeSet::new();
    let mut patterns = Vec::new();
    let mut literal_tags = Vec::new();
    let mut tag_names = BTreeSet::new();
    for row in array(value, "TAGS")? {
        let raw = row["Site"].as_str().unwrap_or_default().trim();
        let Ok(site) = name(raw) else {
            if raw.contains(['*', '?', '[', '`']) {
                if !tag_names.insert(raw.to_lowercase()) {
                    return Err(AMBIGUOUS.into());
                }
                patterns.push((Pattern::new(raw)?, code(&row["Tag"])?));
            } else if clean(raw) && !raw.contains(['=', '@', ':']) {
                // Un libellé de lieu peut, par exemple, contenir une barre.
                // L’accepter pour la comparaison, sans en créer une fiche.
                if catalog.keep_name(raw, code(&row["Tag"])?).is_some() {
                    return Err(AMBIGUOUS.into());
                }
            }
            continue;
        };
        let key = site.to_lowercase();
        let c = code(&row["Tag"])?;
        if special.iter().any(|a| a.eq_ignore_ascii_case(site)) {
            stage_codes.insert(c);
        } else if tag_names.insert(key) {
            literal_tags.push((site, c));
        } else {
            return Err(AMBIGUOUS.into());
        }
    }
    // Un joker ne déclare pas de préproduction à lui seul. Un code explicite
    // sur son OU ou un alias littéral l'emporte sur les motifs généraux.
    let explicit_stage = pre_unit
        .as_ref()
        .and_then(|(_, path)| units.get(path))
        .is_some_and(|index| explicit.contains(index));
    let seek_stage =
        stage_codes.is_empty() && !explicit_stage && (pre_service.is_some() || pre_unit.is_some());
    for (pattern, tag) in patterns {
        if seek_stage && special.iter().any(|alias| pattern.matches(alias)) {
            stage_codes.insert(tag);
        } else {
            catalog.patterns.push((pattern, tag));
        }
    }
    if stage_codes.len() > 1 {
        return Err("Les libellés de préproduction indiquent plusieurs codes de site.".into());
    }
    let mut extras = BTreeMap::<usize, BTreeSet<String>>::new();
    let mut stage = None;
    if pre_unit.is_some() || pre_service.is_some() || !stage_codes.is_empty() {
        let declared = if let Some((_, id)) = &pre_unit {
            units.get(id).copied()
        } else {
            // Les exports sans OUBase peuvent déjà déclarer la fiche pilote.
            // Ne pas créer de second site pour un alias ou un code existant.
            let mut candidates = places.iter().enumerate().filter(|(_, row)| {
                special.iter().any(|a| literal(row, a))
                    || literal(row, "Préproduction")
                    || row["code"]
                        .as_str()
                        .is_some_and(|c| stage_codes.contains(c))
            });
            let first = candidates.next().map(|(i, _)| i);
            if candidates.next().is_some() {
                return Err(AMBIGUOUS.into());
            }
            first
        };
        let index = if let Some(i) = declared {
            i
        } else {
            let label = pre_unit
                .as_ref()
                .map(|(label, _)| label.as_str())
                .unwrap_or("Préproduction");
            places.push(record(label));
            places.len() - 1
        };
        stage = Some(index);
        preprod(&mut places[index]);
        if let Some(s) = pre_service {
            places[index]["preprodService"] = json!(s)
        }
    }

    // Un site déclaré avec Code fournit la destination des tags littéraux
    // de ses alias. Sans ce repère, deux codes rivaux restent ambigus.
    for (site, c) in literal_tags {
        let index = match places.iter().position(|row| literal(row, site)) {
            Some(i) => i,
            None if value.get("OUSite").is_none() && value.get("V2DirectorySites").is_none() => {
                if places.len() >= 250 {
                    return Err(INVALID.into());
                }
                if let Some(same) = places
                    .iter_mut()
                    .find(|row| row["code"] == c && row["preprod"] != true)
                {
                    alias(same, site)?;
                    continue;
                }
                places.push(record(site));
                places.len() - 1
            }
            None => {
                catalog.keep_name(site, c);
                continue;
            }
        };
        if places[index]["code"] == "" {
            places[index]["code"] = json!(c);
        } else if places[index]["code"] != c {
            if !explicit.contains(&index) {
                return Err(AMBIGUOUS.into());
            }
            extras.entry(index).or_default().insert(c);
        }
    }
    if let (Some(i), Some(c)) = (stage, stage_codes.pop_first()) {
        if places[i]["code"] == "" {
            places[i]["code"] = json!(c);
        } else if places[i]["code"] != c {
            extras.entry(i).or_default().insert(c);
        }
    }
    // Filtrer après résolution de l’OU et des alias, quel que soit l’ordre
    // des motifs. Un code de préproduction ne désigne pas un autre lieu.
    if let Some(i) = stage {
        catalog.patterns.retain(|(_, c)| {
            places[i]["code"] != c.as_str() && !extras.get(&i).is_some_and(|s| s.contains(c))
        });
    }

    // Seule l'OU de préproduction est regroupée sous le site déclaré le
    // plus proche. La comparaison porte sur des composants entiers du DN.
    // Les OU de gestion non codées et les fiches sœurs ne sont pas des liens.
    if let (Some(i), Some((_, path))) = (stage, &pre_unit) {
        let parent = (1..path.len()).find_map(|skip| {
            let &index = units.get(&path[skip..])?;
            (places[index]["code"] != "").then_some(index)
        });
        if let Some(parent) = parent {
            if let Some(code) = places[i]["code"].as_str().filter(|s| !s.is_empty()) {
                extras.entry(parent).or_default().insert(code.to_owned());
                if let Some(secondary) = extras.remove(&i) {
                    extras.entry(parent).or_default().extend(secondary);
                }
            }
        }
    }
    for (i, sources) in extras {
        places[i]["linkedCodes"] = json!(sources);
    }
    if (places.is_empty() && !catalog.has_rules()) || places.len() > 250 {
        return Err(INVALID.into());
    }
    let mut names = BTreeMap::new();
    let mut codes = BTreeMap::new();
    for (i, p) in places.iter().enumerate() {
        for n in p["aliases"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .chain([&p["label"]])
        {
            if names
                .insert(normalize(n.as_str().ok_or(INVALID)?), i)
                .is_some()
            {
                return Err(AMBIGUOUS.into());
            }
        }
        if let Some(c) = p["code"].as_str().filter(|s| !s.is_empty()) {
            if codes.insert(c.to_owned(), i).is_some() {
                return Err(AMBIGUOUS.into());
            }
        }
    }
    catalog.ad = site_ous::Plan::from_config(
        value,
        special,
        pre_unit.map(|(_, path)| path),
        &places,
        &units,
    )?;
    for row in array(value, "NameCatalogue")? {
        let Some(site) = row["Site"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let by_code = codes.get(&site.to_ascii_uppercase()).copied();
        let by_name = names
            .get(&normalize(site))
            .copied()
            .filter(|i| literal(&places[*i], site));
        if by_code.is_some() && by_name.is_some() && by_code != by_name {
            return Err(AMBIGUOUS.into());
        }
        if let Some(index) = by_code.or(by_name) {
            add_service(&mut places[index], service(&row["Service"])?)?;
        } else {
            catalog.keep_service(site, &row["Service"])?;
        }
    }
    // Le référentiel V2 porte des couples de codes. Les libellés de service
    // restent privés et un service commun ne rattache jamais deux sites.
    for row in array(&value["ReferenceData"], "ServiceLabels")? {
        let Some(site) = row["Site"].as_str() else {
            continue;
        };
        if let Some(&index) = codes.get(&site.trim().to_ascii_uppercase()) {
            add_service(&mut places[index], service(&row["Service"])?)?;
        } else {
            catalog.keep_service(site, &row["Service"])?;
        }
    }
    let projected = json!({"format":FMT,"places":places});
    linked_codes(&projected)?;
    Ok(projected)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn motifs_reserves_aux_alias_de_preproduction() {
        let mut cfg = json!({
            "CONF":[{"PreprodSite":"007"}],
            "OUSite":[{"Nom":"Atelier","OU":"OU=Atelier,DC=example"}],
            "TAGS":[{"Site":"*Atelier*","Tag":"XY"},{"Tag":"ab"}]
        });
        for pattern in [
            "*_preprod",
            "PRE?ROD",
            "0[0-5]7",
            "00[67]_PROD_A_NOMMER",
            "P`RE*",
        ] {
            cfg["TAGS"][1]["Site"] = json!(pattern);
            let result = parse(&cfg).unwrap();
            assert_eq!(result["places"][0]["code"], "");
            assert_eq!(result["places"][1]["code"], "AB");
            assert_eq!(result["places"][1]["preprodService"], "007");
            assert!(!result.to_string().contains(pattern));
        }
        for pattern in ["0[1-9]7", "0[3`-9]7", "00"] {
            assert!(!matches_stage(pattern, "007").unwrap());
        }
        assert!(!matches_stage("`*PREPROD", "PREPROD").unwrap());
        assert!(!matches_stage("PREPROD?", "PREPROD").unwrap());
        for pattern in ["0[7-3]7", "0[07"] {
            cfg["TAGS"][1]["Site"] = json!(pattern);
            assert!(parse(&cfg).is_err());
        }
        cfg["TAGS"][1]["Site"] = json!("*");
        cfg.as_object_mut().unwrap().remove("CONF");
        let sites = parse(&cfg).unwrap();
        assert_eq!(sites["places"].as_array().unwrap().len(), 1);
        assert_eq!(sites["places"][0]["code"], "");
        assert!(sites["places"][0].get("preprod").is_none());
    }

    #[test]
    fn les_motifs_doivent_converger_sauf_code_explicite() {
        let mut cfg = json!({
            "CONF":[{"PreprodSite":"007"}],
            "OUBase":[{"Nom":"PREPROD","OU":"OU=Pilote,DC=example"}],
            "TAGS":[{"Site":"PRE*","Tag":"AA"},{"Site":"00?","Tag":"aa"}]
        });
        assert_eq!(parse(&cfg).unwrap()["places"][0]["code"], "AA");
        cfg["TAGS"][1]["Tag"] = json!("BB");
        assert!(parse(&cfg).is_err());
        cfg["TAGS"]
            .as_array_mut()
            .unwrap()
            .push(json!({"Site":"PREPROD","Tag":"CC"}));
        assert_eq!(parse(&cfg).unwrap()["places"][0]["code"], "CC");
        cfg["TAGS"].as_array_mut().unwrap().pop();
        cfg["V2DirectorySites"] = json!([{"Name":"Essai","Code":"DD","OU":"OU=Pilote,DC=example"}]);
        let result = parse(&cfg).unwrap();
        assert_eq!(result["places"][0]["code"], "DD");
        assert!(linked_codes(&result).unwrap().is_empty());
    }

    #[test]
    fn les_motifs_du_code_de_preproduction_ne_ciblent_pas_les_lieux() {
        let mut cfg = json!({
            "OUBase":[{"Nom":"PREPROD","OU":"OU=Pilote,DC=example"}],
            "V2DirectorySites":[{"Name":"Pilote","Code":"XX","OU":"OU=Pilote,DC=example"}],
            "TAGS":[{"Site":"Su*","Tag":"XX"},{"Site":"*","Tag":"XX"},{"Site":"Jardin*","Tag":"QW"}]
        });
        for _ in 0..2 {
            let mut catalog = Catalog::default();
            let mut sites = directory(&cfg, &mut catalog).unwrap();
            let rows = sites["places"].as_array_mut().unwrap();
            rows.extend([record("Jardin"), record("Sud")]);
            let labels = BTreeSet::from(["Jardin".to_owned(), "Sud".to_owned()]);
            Catalog::apply(&[(1, &catalog)], rows, &labels).unwrap();
            assert_eq!(rows[0]["code"], "XX");
            assert_eq!(rows[1]["code"], "QW");
            assert_eq!(rows[2]["code"], "");
            cfg.as_object_mut().unwrap().remove("V2DirectorySites");
        }
    }

    #[test]
    fn les_services_de_reference_ne_creent_pas_de_rattachement() {
        let cfg = json!({
            "CONF":[{"PreprodSite":"007"}],
            "TAGS":[{"Site":"Nord","Tag":"AA"},{"Site":"PREPROD","Tag":"BB"}],
            "NameCatalogue":[{"Site":"AA","Service":"001"}],
            "ReferenceData":{"ServiceLabels":[
                {"Site":"AA","Service":"001","Name":"exclu"},
                {"Site":"aa","Service":"007","Name":"exclu"},
                {"Site":"BB","Service":"007","Name":"exclu"},
                {"Site":"ZZ","Service":"999","Name":"exclu"}
            ]}
        });
        let result = parse(&cfg).unwrap();
        assert_eq!(result["places"][0]["services"], json!(["007"]));
        assert_eq!(result["places"][1]["services"], json!(["001", "007"]));
        assert!(linked_codes(&result).unwrap().is_empty());
        assert!(!result.to_string().contains("exclu"));
        assert!(!result.to_string().contains("999"));
    }

    #[test]
    fn preproduction_sans_base_reutilise_une_declaration_unique() {
        for cfg in [
            json!({"V2DirectorySites":[{"Name":"PREPROD","Code":"BB","OU":"OU=Pilote,DC=example"}],"TAGS":[{"Site":"PREPROD","Tag":"BB"}]}),
            json!({"OUSite":[{"Nom":"Essai","OU":"OU=PREPROD,DC=example"}],"TAGS":[{"Site":"PREPROD","Tag":"BB"}]}),
            json!({"V2DirectorySites":[{"Name":"Pilote","Code":"BB","OU":"OU=Zone,DC=example"}],"TAGS":[{"Site":"PREPROD","Tag":"BB"}]}),
        ] {
            let places = parse(&cfg).unwrap();
            assert_eq!(places["places"].as_array().unwrap().len(), 1);
            assert_eq!(places["places"][0]["preprod"], true);
            assert_eq!(places["places"][0]["code"], "BB");
            assert!(linked_codes(&places).unwrap().is_empty());
        }
        let ambiguous = json!({"V2DirectorySites":[{"Name":"PREPROD","Code":"AA","OU":"OU=Pilote"},{"Name":"Essai","Code":"BB","OU":"OU=Test"}],"TAGS":[{"Site":"PREPROD","Tag":"BB"}]});
        assert!(parse(&ambiguous).is_err());
    }

    #[test]
    fn preproduction_rattachee_au_site_code_le_plus_proche() {
        let config = json!({
            "V2DirectorySites":[
                {"Name":"Centre","Code":"aa","OU":r"OU=Centre\, Est,OU=Racine,DC=example"},
                {"Name":"Parent","Code":"ZZ","OU":"OU=Racine,DC=example"},
                {"Name":"Antenne","Code":"CC","OU":"OU=Antenne,OU=Racine,DC=example"}
            ],
            "OUBase":[{"Nom":"PREPROD","OU":r"OU=Pilote,OU=Etage,ou=Centre\2C Est, OU=Racine,DC=example"}],
            "CONF":[{"PreprodSite":"007","Domaine":"exclu"}],
            "TAGS":[{"Site":"PREPROD","Tag":"bb"},{"Site":"007_PROD_A_NOMMER","Tag":"BB"},{"Site":"007_PREPROD","Tag":"bb"}],
            "NameCatalogue":[{"Site":"CC","Service":"007"},{"Site":"BB","Service":"001"}]
        });
        let result = parse(&config).unwrap();
        let wrapped = json!({"kind":"pesto.configuration","schema":1,"version":"test","configuration":config});
        assert_eq!(parse(&wrapped).unwrap(), result);
        assert_eq!(
            linked_codes(&result).unwrap(),
            BTreeMap::from([("BB", "AA")])
        );
        let stage = &result["places"][3];
        assert_eq!(stage["code"], "BB");
        assert_eq!(stage["preprodService"], "007");
        assert_eq!(stage["services"], json!(["001"]));
        for forbidden in ["DC=", "OU=", "Etage", "exclu", "PROD_A_NOMMER"] {
            assert!(!result.to_string().contains(forbidden));
        }
    }

    #[test]
    fn racines_distinctes_et_service_commun_ne_creent_pas_de_lien() {
        for alias in ["PREPROD", "009", "009_preprod", "009_PROD_A_NOMMER"] {
            let config = json!({
                "OUSite":[{"Nom":"Nord","OU":"OU=Nord,DC=example"}],
                "OUBase":[{"Nom":"PREPROD","OU":"OU=Essai,OU=Nord,DC=other"}],
                "CONF":[{"PreprodSite":"009"}],
                "TAGS":[{"Site":"Nord","Tag":"AA"},{"Site":alias,"Tag":"BB"}],
                "NameCatalogue":[{"Site":"AA","Service":"009"}]
            });
            let sites = parse(&config).unwrap();
            assert!(linked_codes(&sites).unwrap().is_empty());
            assert_eq!(sites["places"][1]["code"], "BB");
        }
    }

    #[test]
    fn code_explicite_et_alias_et_conflits_de_preproduction() {
        let mut cfg = json!({
            "V2DirectorySites":[{"Name":"Centre","Code":"AA","OU":"OU=Atelier,DC=example"}],
            "TAGS":[{"Site":"Atelier","Tag":"bb"},{"Site":"Centre","Tag":"AA"}]
        });
        assert_eq!(
            parse(&cfg).unwrap()["places"][0]["linkedCodes"],
            json!(["BB"])
        );
        cfg["CONF"] = json!([{"PreprodSite":"005"}]);
        cfg["TAGS"] = json!([{"Site":"PREPROD","Tag":"CC"},{"Site":"005_PREPROD","Tag":"DD"}]);
        assert!(parse(&cfg).is_err());
        cfg["TAGS"] = json!([{"Site":"Atelier","Tag":"BB"},{"Site":"Atelier","Tag":"XX"}]);
        assert!(parse(&cfg).is_err());
    }

    #[test]
    fn choix_rejouable_sans_chaine_ni_ecrasement() {
        let mut sites = json!({"format":FMT,"places":[record("Centre")]});
        sites["places"][0]["code"] = json!("AA");
        attach(&mut sites, "BB", "AA").unwrap();
        let original = sites.clone();
        attach(&mut sites, "BB", "AA").unwrap();
        for (src, dst) in [
            ("AA", "BB"),
            ("CC", "BB"),
            ("BB", "CC"),
            ("AA", "CC"),
            ("AA", "AA"),
            ("", "XX"),
        ] {
            assert!(attach(&mut sites, src, dst).is_err());
        }
        assert_eq!(sites, original);
    }

    #[test]
    fn enveloppe_de_configuration_et_configuration_directe_equivalentes() {
        let cfg = json!({"OUBase":[{"Nom":"PREPROD","OU":"OU=Pilote,DC=example"}],"CONF":[{"PreprodSite":"007","Domaine":"exclu"}]});
        let mut export = json!({"kind":"pesto.configuration","schema":1,"version":"test","fingerprint":"exclu","configuration":cfg});
        assert!(recognizes(&export));
        let result = parse(&export).unwrap();
        assert_eq!(result, parse(&cfg).unwrap());
        assert_eq!(result["places"][0]["preprodService"], "007");
        assert!(!result.to_string().contains("exclu"));
        export["schema"] = json!(2);
        assert!(parse(&export).is_err());
        export["schema"] = json!(1);
        export["configuration"] = json!({"kind":"pesto.configuration","configuration":cfg});
        assert!(parse(&export).is_err());
    }
    #[test]
    fn projection_stricte() {
        let cfg = json!({"OUSite":[{"Nom":"Atelier","OU":"OU=Nord,OU=Parent,DC=example,DC=invalid","Compte":"exclu"}],"TAGS":[{"Site":"Nord","Tag":"ab"}],"CONF":[{"Domaine":"exclu","Password":"exclu"}]});
        assert_eq!(
            parse(&cfg).unwrap(),
            json!({"format":FMT,"places":[{"label":"Atelier","aliases":["Nord"],"town":"","lat":null,"lon":null,"code":"AB"}]})
        );
    }
    #[test]
    fn virgules_echappees_sans_fuite_du_chemin() {
        for unit in [
            r"OU=École\, Centre,OU=Parent,DC=example",
            r"OU=École\2C Centre,OU=Parent,DC=example",
        ] {
            let places = parse(&json!({"OUSite":[{"Nom":"Campus","OU":unit}],"TAGS":[{"Site":"École, Centre","Tag":"AB"}]})).unwrap();
            assert_eq!(places["places"][0]["aliases"], json!(["École, Centre"]));
            assert_eq!(places["places"][0]["code"], "AB");
            assert!(!places.to_string().contains("Parent"));
        }
        for unit in [
            r"OU=Nord\,OU=Faux,DC=example",
            r"OU=Nord\2Z,DC=example",
            r"OU=Nord\,DC=example",
        ] {
            assert!(unit_path(unit).is_err());
        }
    }
    #[test]
    fn sans_code_implicite() {
        let mut cfg =
            json!({"OUSite":[{"Nom":"Est","OU":"OU=Est"}],"TAGS":[{"Site":"*Est*","Tag":"AB"}]});
        assert_eq!(parse(&cfg).unwrap()["places"][0]["code"], "");
        cfg["TAGS"] = json!([{"Site":"Est","Tag":"AB"},{"Site":"Est","Tag":"XX"}]);
        assert!(parse(&cfg).is_err());
    }
    #[test]
    fn refuse_les_collisions_et_les_chemins() {
        for ou in [
            "OU=Nord",
            "CN=Compte,DC=invalid",
            "OU=abc+CN=def",
            "OU=user@example.invalid",
        ] {
            assert!(parse(
                &json!({"OUSite":[{"Nom":"Nord","OU":"OU=Site"},{"Nom":"Sud","OU":ou}]})
            )
            .is_err());
        }
    }
}
