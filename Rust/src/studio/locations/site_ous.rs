//! Lecture des seules OU directement sous les branches importées.
//! Les DN et les noms observés ne sont jamais des champs du modèle portable.
use super::*;

const OFFLINE: &str = "Annuaire indisponible. Codes issus des fichiers uniquement. Vérifiez le réseau et les droits de lecture avant de réessayer.";
const SCOPE: &str = "Annuaire non consulté. Vérifiez le domaine Windows et les branches de lecture. Codes issus des fichiers uniquement.";
const INVALID_RULE: &str = "Annuaire non consulté. Vérifiez la convention de nommage et les paramètres de la configuration.";
type Path = Vec<String>;

#[derive(Clone, Default)]
pub(super) struct Plan {
    roots: Vec<String>,
    domain: String,
    width: usize,
    declared: BTreeMap<Path, String>,
    stage: Option<Path>,
    reserved: BTreeSet<String>,
    special: Vec<String>,
    // Une même OU peut être visible sous deux racines avec le même code.
    index: BTreeMap<String, BTreeSet<(usize, String)>>,
    status: Option<String>,
}

impl Plan {
    pub(super) fn from_config(
        value: &Value,
        special: Vec<String>,
        stage: Option<Path>,
        sites: &[Value],
        units: &BTreeMap<Path, usize>,
    ) -> Result<Self, String> {
        let mut plan = Self::default();
        for row in array(value, "OUSite")? {
            plan.roots
                .push(row["OU"].as_str().ok_or(INVALID)?.trim().to_owned());
        }
        if plan.roots.is_empty() {
            return Ok(plan);
        }
        plan.width = if value["NamingConvention"].is_null() {
            2
        } else {
            value["NamingConvention"]["Widths"]["Site"]
                .as_u64()
                .filter(|n| (1..=4).contains(n))
                .unwrap_or_default() as usize
        };
        let conf = array(value, "CONF")?;
        // Les anciennes configurations acceptent les booléens au format texte.
        // Un indicateur illisible ne doit jamais activer une lecture réelle.
        let debug = &value["DEBUG"];
        if conf.len() > 1
            || value.get("Configured").is_some_and(|v| v != true)
            || (!debug.is_null() && !debug.is_object())
            || ["HorsDomaine", "Simulation", "GUI", "MauvaiseOU"]
                .iter()
                .filter_map(|k| debug.get(*k))
                .any(|v| {
                    v != false
                        && !v
                            .as_str()
                            .is_some_and(|s| s.trim().eq_ignore_ascii_case("false"))
                })
        {
            plan.width = 0;
        }
        if let Some(domain) = conf.first().and_then(|v| v.get("Domaine")) {
            plan.domain = domain.as_str().unwrap_or("?").trim().to_owned();
        }
        plan.special = special;
        plan.stage = stage;
        for (path, i) in units {
            if let Some(c) = sites[*i]["code"].as_str().filter(|s| valid_code(s)) {
                plan.declared.insert(path.clone(), c.to_owned());
            }
        }
        for r in sites.iter().filter(|s| s["preprod"] == true) {
            if let Some(c) = r["code"].as_str() {
                plan.reserved.insert(c.to_owned());
            }
            for c in r["linkedCodes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                plan.reserved.insert(c.to_owned());
            }
        }
        Ok(plan)
    }

    pub(super) fn enabled(&self) -> bool {
        !self.roots.is_empty()
    }
    pub(super) fn has_codes(&self) -> bool {
        !self.index.is_empty()
    }
    pub(super) fn lookup(&self, name: &str) -> Option<&BTreeSet<(usize, String)>> {
        self.index.get(&normalize(name))
    }

    fn validated(&self, domain: &str, scope: &str) -> Result<Vec<Path>, String> {
        if self.width == 0 {
            return Err(INVALID_RULE.into());
        }
        if domain.is_empty()
            || (!self.domain.is_empty() && !domain.eq_ignore_ascii_case(&self.domain))
            || domain.split('.').any(|s| {
                s.is_empty()
                    || s.len() > 63
                    || s.starts_with('-')
                    || s.ends_with('-')
                    || !s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
            })
        {
            return Err(SCOPE.into());
        }
        let suffix: Path = domain
            .to_ascii_lowercase()
            .split('.')
            .map(|s| format!("dc={s}"))
            .collect();
        let limit = if scope.is_empty() {
            suffix.clone()
        } else {
            unit_path(scope).map_err(|_| SCOPE)?.1
        };
        self.roots
            .iter()
            .map(|dn| {
                let (_, path) = unit_path(dn).map_err(|_| SCOPE)?;
                let depth = path.iter().take_while(|p| p.starts_with("ou=")).count();
                if depth == 0 || path[depth..] != suffix || !path.ends_with(&limit) {
                    return Err(SCOPE.into());
                }
                Ok(path)
            })
            .collect()
    }
}

// Le suffixe n'est lu que sur une OU effectivement retournée par l'annuaire.
fn suffix(name: &str, width: usize) -> Option<(&str, &str)> {
    let suffix = name.get(name.len().checked_sub(width)?..)?;
    suffix
        .bytes()
        .all(|c| c.is_ascii_alphabetic())
        .then(|| (&name[..name.len() - width], suffix))
}

fn keys(name: &str, width: usize, code: &str) -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    let separator =
        |c: char| c.is_whitespace() || matches!(c, '-' | '_' | '–' | '(' | ')' | '[' | ']');
    let mut add = |s: &str| {
        let s = s.trim_matches(separator);
        let label = normalize(s);
        if !label.is_empty() {
            keys.insert(label);
        }
        let short = s.trim_start_matches(|c: char| c.is_ascii_digit());
        if short.len() < s.len() && short.starts_with(separator) {
            let label = normalize(short);
            if !label.is_empty() {
                keys.insert(label);
            }
        }
    };
    add(name);
    if let Some((head, tail)) = suffix(name, width) {
        if code.eq_ignore_ascii_case(tail) || head.ends_with(separator) {
            add(head)
        }
    }
    keys
}

impl Catalog {
    // Une OU explicitement codée possède déjà une fiche dans la projection.
    // Utiliser les libellés des lieux qui lui correspondent pour la fusion,
    // avant d’attribuer les codes restants. Ne recopier aucun nom lu dans AD.
    pub(crate) fn align_declared<'a>(
        &self,
        rows: &mut [Value],
        labels: impl Iterator<Item = &'a str>,
    ) -> Result<(), String> {
        if self.ad.declared.is_empty() || !self.ad.has_codes() {
            return Ok(());
        }
        let by_code: BTreeMap<_, _> = rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| Some((r["code"].as_str()?.to_owned(), i)))
            .collect();
        for label in labels {
            let Some(found) = self.ad.lookup(label) else {
                continue;
            };
            if found.len() != 1 {
                continue;
            }
            let (score, code) = found.first().unwrap();
            if *score == usize::MAX {
                if let Some(&i) = by_code.get(code) {
                    alias(&mut rows[i], label)?;
                }
            }
        }
        Ok(())
    }

    pub(crate) fn directory_status(&self) -> Option<&str> {
        self.ad.status.as_deref()
    }
    pub(crate) fn has_roots(&self) -> bool {
        self.ad.enabled()
    }
    pub(crate) fn clear_directory(&mut self) {
        self.ad.index.clear();
        self.ad.status = None;
    }
    pub(crate) fn unavailable(&mut self) {
        self.clear_directory();
        if self.has_roots() {
            self.ad.status = Some(OFFLINE.into());
        }
    }
    pub(crate) fn discover(
        &mut self,
        domain: &str,
        scope: &str,
        read: impl FnOnce(&str, &[String]) -> Result<Vec<Vec<String>>, String>,
    ) {
        self.clear_directory();
        if !self.has_roots() {
            return;
        }
        let paths = match self.ad.validated(domain, scope) {
            Ok(paths) => paths,
            Err(status) => {
                self.ad.status = Some(status);
                return;
            }
        };
        // Le domaine remis au pilote provient uniquement de Windows.
        let groups = match read(domain, &self.ad.roots) {
            Ok(groups)
                if groups.len() == paths.len()
                    && groups.iter().map(Vec::len).sum::<usize>() <= 4096 =>
            {
                groups
            }
            _ => {
                self.unavailable();
                return;
            }
        };
        let mut index: BTreeMap<String, BTreeSet<(usize, String)>> = BTreeMap::new();
        let mut budget = 1_000_000;
        let mut count = 0usize;
        for (parent, children) in paths.into_iter().zip(groups) {
            for name in children {
                count += 1;
                let name = name.trim();
                if name.is_empty() || name.len() > 512 || name.chars().any(char::is_control) {
                    self.unavailable();
                    return;
                }
                let path = std::iter::once(format!("ou={}", name.to_lowercase()))
                    .chain(parent.iter().cloned())
                    .collect::<Path>();
                if self.ad.stage.as_ref() == Some(&path)
                    || self.ad.special.iter().any(|s| s.eq_ignore_ascii_case(name))
                {
                    continue;
                }
                let (score, code) = if let Some(c) = self.ad.declared.get(&path) {
                    (usize::MAX, c.clone())
                } else {
                    match self.find(&json!({"label":name}), &mut budget) {
                        Ok(Some((score, tag))) => (score, tag.to_owned()),
                        Ok(None) => match suffix(name, self.ad.width) {
                            Some((_, c)) => (0, c.to_ascii_uppercase()),
                            None => continue,
                        },
                        Err(_) => {
                            self.unavailable();
                            return;
                        }
                    }
                };
                if self.ad.reserved.contains(&code) {
                    continue;
                }
                for key in keys(name, self.ad.width, &code) {
                    index.entry(key).or_default().insert((score, code.clone()));
                }
            }
        }
        self.ad.index = index;
        let branches = self.ad.roots.len();
        let plural = if branches > 1 { "s" } else { "" };
        self.ad.status = Some(format!(
            "Active Directory · {count} OU lues dans {branches} branche{plural}."
        ));
    }
}

#[cfg(test)]
#[path = "site_ous/tests.rs"]
mod tests;
