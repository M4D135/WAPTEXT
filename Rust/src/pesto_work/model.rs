//! Projection des noms WAPT, indépendante de l'ordre des pages et du tri de l'écran.
use super::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

pub(super) const MISSING: &str = "Poste non trouvé dans WAPT";
pub(super) const SHARED_NAME: &str = "Nom Windows partagé par plusieurs fiches";
pub(super) const SHARED_UUID: &str = "UUID partagé par plusieurs fiches";
pub(super) const DUPLICATE: &str = "Poste répété dans la liste. Gardez une seule ligne.";
pub(super) const EXISTING: &str =
    "Poste déjà présent dans le lot. Corrigez sa fiche si nécessaire.";
pub(super) const OCCUPIED: &str = "Nom occupé dans WAPT. Vérifiez aussi les alias DNS du parc.";
pub(super) const REPEATED: &str =
    "Même nom demandé sur plusieurs lignes. Choisissez une cible distincte par poste.";
pub(super) const TAKEN: &str =
    "Nom déjà proposé sur une autre fiche du lot. Corrigez l’une des deux cibles.";

#[derive(Clone, Copy)]
pub(super) struct Rules {
    pub(super) domain: &'static str,
    pub(super) lab0: bool,
}
impl Default for Rules {
    fn default() -> Self {
        let p = crate::enterprise::active();
        Self {
            domain: p.domain.as_str(),
            lab0: p.lab0 && !p.domain.is_empty(),
        }
    }
}
impl Rules {
    pub(super) fn wanted(self) -> &'static str {
        if self.lab0 {
            "Indiquez le nouveau nom complet avec un numéro entre 001 et 999."
        } else {
            "Saisissez un nom Windows valide de 1 à 15 caractères."
        }
    }
    pub(super) fn valid_proposal(self, raw: &str) -> bool {
        if self.domain.is_empty() {
            return false;
        }
        if self.lab0 {
            return matches!(split(raw), Some((_, 1..=999)));
        }
        !raw.contains('.') && self.parse(raw, false).as_deref() == Some(raw)
    }
    // Hors domaine, conserver le nom court des fiches WAPT pour les
    // rapprocher sans autoriser une adresse distante dans la saisie.
    pub(super) fn parse(self, s: &str, from_inventory: bool) -> Option<String> {
        let source = s
            .trim()
            .strip_suffix('.')
            .unwrap_or(s.trim())
            .to_ascii_uppercase();
        let pc = match source.split_once('.') {
            Some((pc, domain))
                if !self.domain.is_empty() && domain.eq_ignore_ascii_case(self.domain) =>
            {
                pc
            }
            Some((pc, domain))
                if from_inventory
                    && self.domain.is_empty()
                    && source.len() <= 253
                    && domain.split('.').all(|label| {
                        (1..=63).contains(&label.len())
                            && !label.starts_with('-')
                            && !label.ends_with('-')
                            && label
                                .bytes()
                                .all(|c| c.is_ascii_alphanumeric() || c == b'-')
                    }) =>
            {
                pc
            }
            Some(_) => return None,
            None => source.as_str(),
        };
        let valid = crate::directory::valid_name(pc);
        valid.then(|| pc.to_owned())
    }
}

fn get_id(h: &Value) -> String {
    if h["uuidIssue"].is_string() {
        return String::new();
    }
    let uuid = field(h, "uuid").to_ascii_uppercase();
    let uuid = uuid
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
        .unwrap_or(&uuid);
    if uuid.is_empty()
        || uuid.len() > 128
        || !uuid.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        || uuid.bytes().all(|b| matches!(b, b'0' | b'-'))
    {
        return String::new();
    }
    uuid.to_owned()
}

pub(super) fn split(name: &str) -> Option<(&str, u16)> {
    let bytes = name.as_bytes();
    if bytes.len() != 15
        || !matches!(bytes[0], b'P' | b'S' | b'V')
        || &bytes[1..7] != b"990001"
        || !bytes[7..9].iter().all(u8::is_ascii_uppercase)
        || !bytes[9..12].iter().all(u8::is_ascii_alphanumeric)
        || !bytes[12..].iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    Some((&name[..12], name[12..].parse().ok()?))
}

pub(super) fn observed_site(h: &Value) -> Option<&str> {
    // Une OU directe ou ancêtre est nécessaire. Le site AD de réplication
    // n'est pas assimilé à un site métier. Un DN échappé ou inconnu reste indéterminé.
    let dn = field(h, "ou");
    if dn.contains('\\') {
        return None;
    }
    let mut parts = dn.split(',').map(str::trim).peekable();
    while let Some(rdn) = parts.next() {
        let next = parts.peek().copied().unwrap_or("");
        let Some((kind, name)) = rdn.split_once('=') else {
            continue;
        };
        if !kind.eq_ignore_ascii_case("OU") {
            continue;
        }
        if name.eq_ignore_ascii_case("Staging") && next.eq_ignore_ascii_case("OU=Postes") {
            return Some("PR");
        }
        if !(next.eq_ignore_ascii_case("OU=SITES") || next.eq_ignore_ascii_case("OU=WINDOWS 11")) {
            continue;
        }
        if ["PREPROD", "990_PREPROD", "808", "990_PROD_A_NOMMER"]
            .iter()
            .any(|k| k.eq_ignore_ascii_case(name))
        {
            return Some("PR");
        }
        if name.len() == 2
            || name
                .as_bytes()
                .iter()
                .rev()
                .nth(2)
                .is_some_and(|c| matches!(c, b'-' | b'_' | b' '))
        {
            let code = name.get(name.len().checked_sub(2)?..)?;
            if code.bytes().all(|b| b.is_ascii_alphabetic()) {
                return Some(code);
            }
        }
    }
    None
}

#[derive(Default)]
pub(super) struct Pool {
    pub(super) occupied: usize,
    pub(super) planned: usize,
    taken: HashSet<u16>,
}
impl Pool {
    pub(super) fn available(&self) -> impl Iterator<Item = u16> + '_ {
        (1..=999).filter(|n| !self.taken.contains(n))
    }
    pub(super) fn free(&self) -> usize {
        999usize.saturating_sub(self.occupied + self.planned)
    }
    pub(super) fn level(&self) -> &'static str {
        match self.free() {
            0 => "Épuisé",
            1..=10 => "Critique",
            11..=50 => "À anticiper",
            _ => "Disponible",
        }
    }
}

pub(super) struct Machine {
    pub(super) name: String,
    pub(super) uuid: String,
    pub(super) blocked: Option<&'static str>,
    /// Nom court et nom DNS. Un seul des deux suffit à occuper un nom.
    aliases: Vec<String>,
}

pub(super) struct Inventory {
    rules: Rules,
    pub(super) machines: Vec<Machine>,
    pub(super) names: HashMap<String, Option<usize>>,
    pub(super) by_uuid: HashMap<String, Option<usize>>,
}
fn register(map: &mut HashMap<String, Option<usize>>, key: &str, idx: usize) {
    if !key.is_empty() {
        map.entry(key.to_string())
            .and_modify(|e| {
                if *e != Some(idx) {
                    *e = None
                }
            })
            .or_insert(Some(idx));
    }
}
impl Inventory {
    pub(super) fn new(hosts: &[Value], rules: Rules) -> Self {
        let (mut names, mut by_uuid) = (HashMap::new(), HashMap::new());
        let local = std::env::var("COMPUTERNAME")
            .ok()
            .and_then(|s| rules.parse(&s, false));
        let mut machines = Vec::with_capacity(hosts.len());
        for (index, h) in hosts.iter().enumerate() {
            let raw_name = field(h, "name");
            let raw_dns = field(h, "fqdn");
            // Conserver les deux alias, y compris si un FQDN est mal formé.
            // Une identité douteuse rend le nom indisponible à la proposition.
            let mut aliases = Vec::with_capacity(2);
            for raw in [raw_name, raw_dns] {
                if let Some(alias) = raw.split('.').next().and_then(|s| rules.parse(s, false)) {
                    register(&mut names, &alias, index);
                    if !aliases.contains(&alias) {
                        aliases.push(alias)
                    }
                }
            }
            let name = rules
                .parse(
                    if raw_name.is_empty() {
                        raw_dns
                    } else {
                        raw_name
                    },
                    true,
                )
                .unwrap_or_default();
            let uuid = get_id(h);
            register(&mut by_uuid, &uuid, index);
            let blocked = if name.is_empty() {
                Some("Nom Windows absent ou invalide")
            } else if !raw_dns.is_empty() && rules.parse(raw_dns, true).as_ref() != Some(&name) {
                Some("Nom DNS incohérent ou hors domaine")
            } else if uuid.is_empty() {
                Some("UUID absent ou invalide")
            } else if !rules.domain.is_empty() && local.as_ref() == Some(&name) {
                Some("Poste local, lecture seulement")
            } else {
                None
            };
            machines.push(Machine {
                name,
                uuid,
                blocked,
                aliases,
            });
        }
        for m in &mut machines {
            if m.blocked.is_none() {
                if matches!(names.get(&m.name), Some(None)) {
                    m.blocked = Some(SHARED_NAME)
                } else if matches!(by_uuid.get(&m.uuid), Some(None)) {
                    m.blocked = Some(SHARED_UUID)
                }
            }
        }
        Self {
            rules,
            machines,
            names,
            by_uuid,
        }
    }
    /// Fiches qui portent ce nom, en nom court ou en nom DNS.
    pub(super) fn holders(&self, name: &str) -> impl Iterator<Item = usize> + '_ {
        let name = name.to_owned();
        self.machines
            .iter()
            .enumerate()
            .filter(move |(_, m)| m.aliases.contains(&name))
            .map(|(i, _)| i)
    }
    pub(super) fn pools(&self, queue: &[Row]) -> BTreeMap<String, Pool> {
        let mut pool = BTreeMap::<String, Pool>::new();
        for n in self.names.keys() {
            if let Some((prefix, suffix @ 1..=999)) = split(n) {
                let bucket = pool.entry(prefix.to_string()).or_default();
                if bucket.taken.insert(suffix) {
                    bucket.occupied += 1;
                }
            }
        }
        for r in queue {
            if let Intent::Rename(name) = &r.intent {
                if let Some((prefix, suffix @ 1..=999)) = split(name) {
                    let bucket = pool.entry(prefix.to_string()).or_default();
                    if bucket.taken.insert(suffix) {
                        bucket.planned += 1;
                    }
                }
            }
        }
        pool
    }
    pub(super) fn audit(&self, id: usize, h: &Value) -> (&'static str, &'static str) {
        let m = &self.machines[id];
        if let Some(blocked) = m.blocked {
            return ("blocked", blocked);
        }
        let Some((prefix, suffix)) = split(&m.name) else {
            return ("outside", "Nom hors convention");
        };
        if suffix == 0 {
            return ("legacy", "Numéro historique 000");
        }
        match observed_site(h) {
            Some(code) if code.eq_ignore_ascii_case(&prefix[7..9]) => ("ok", "Site concordant"),
            Some(_) => ("site", "Site et unité à comparer"),
            None => ("unknown", "Unité non comparable"),
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct Settings {
    pub(super) kind: String,
    pub(super) site: String,
    pub(super) service: String,
    pub(super) start: u16,
    pub(super) exclude: String,
    pub(super) renumber: bool,
    pub(super) mode: String,
}

fn number(f: &str) -> Result<u16, String> {
    let f = f.trim();
    if f.bytes().all(|c| c.is_ascii_digit()) && f.len() <= 3 {
        if let Ok(n @ 1..=999) = f.parse::<u16>() {
            return Ok(n);
        }
    }
    Err("Indiquez un numéro de 001 à 999.".into())
}
impl Settings {
    pub(super) fn parse(v: &Value) -> Result<Self, String> {
        let kind = field(v, "kind").to_ascii_uppercase();
        let site = field(v, "site").to_ascii_uppercase();
        let service = field(v, "service").to_ascii_uppercase();
        let mode = field(v, "mode");
        if !matches!(mode, "" | "rename" | "both" | "move") {
            return Err("Choix d’intervention invalide.".into());
        }
        if !matches!(kind.as_str(), "" | "P" | "S" | "V") {
            return Err("Type attendu P, S ou V.".into());
        }
        if !site.is_empty() && (site.len() != 2 || !site.bytes().all(|b| b.is_ascii_uppercase())) {
            return Err("Le site comporte deux lettres.".into());
        }
        if !service.is_empty()
            && (service.len() != 3 || !service.bytes().all(|b| b.is_ascii_alphanumeric()))
        {
            return Err("Le service comporte trois lettres ou chiffres.".into());
        }
        let start = match field(v, "start") {
            "" => 1,
            s => number(s)?,
        };
        let exclude = field(v, "exclude").to_ascii_uppercase();
        if exclude.len() > 2000 {
            return Err("La liste des exclusions dépasse 2 000 caractères.".into());
        }
        let result = Self {
            kind,
            site,
            service,
            start,
            exclude,
            renumber: field(v, "renumber") == "1",
            mode: mode.into(),
        };
        result.exclusions()?;
        Ok(result)
    }
    fn exclusions(&self) -> Result<HashSet<u16>, String> {
        let mut excluded = HashSet::new();
        for value in self
            .exclude
            .split([' ', ',', ';', '\t', '\n', '\r'])
            .filter(|s| !s.is_empty())
        {
            if let Some((lo, hi)) = value.split_once('-') {
                let (lo, hi) = (number(lo)?, number(hi)?);
                if lo > hi {
                    return Err("Plage d’exclusion inversée. Essayez 015-020.".into());
                }
                excluded.extend(lo..=hi)
            } else {
                excluded.insert(number(value)?);
            }
        }
        Ok(excluded)
    }
    fn prefix(&self, name: &str) -> Option<String> {
        let known = split(name).map(|p| p.0);
        let kind = if self.kind.is_empty() {
            &known?[..1]
        } else {
            &self.kind
        };
        let site = if self.site.is_empty() {
            &known?[7..9]
        } else {
            &self.site
        };
        let service = if self.service.is_empty() {
            &known?[9..]
        } else {
            &self.service
        };
        Some(format!("{kind}990001{site}{service}"))
    }
}
#[derive(Clone)]
pub(super) enum Intent {
    Rename(String),
    Move(String),
    Same,
    Issue(&'static str),
}
#[derive(Clone)]
pub(super) struct Row {
    pub(super) original: String,
    pub(super) uuid: String,
    pub(super) intent: Intent,
    pub(super) rejected: Option<String>,
    // Partager les exclusions entre toutes les fiches de la même préparation.
    pub(super) exclude: Arc<str>,
}
#[derive(PartialEq, Eq, Clone, Copy)]
pub(super) enum Status {
    Review,
    Blocked,
    Match,
    Same,
}
pub(super) struct Observation {
    pub(super) status: Status,
    pub(super) index: Option<usize>,
    pub(super) detail: &'static str,
}

impl Row {
    fn issue(name: &str, reason: &'static str) -> Self {
        Self {
            original: name.to_owned(),
            uuid: String::new(),
            intent: Intent::Issue(reason),
            rejected: None,
            exclude: Arc::default(),
        }
    }
    pub(super) fn label(&self) -> String {
        match &self.intent {
            Intent::Rename(n) => n.clone(),
            Intent::Move(s) => format!("Site {s}"),
            Intent::Issue(_) => self.rejected.clone().unwrap_or_else(|| "—".into()),
            Intent::Same => "—".into(),
        }
    }
    pub(super) fn observe(&self, inventory: &Inventory, hosts: &[Value]) -> Observation {
        let blocked = |detail| Observation {
            status: Status::Blocked,
            detail,
            index: None,
        };
        if let Intent::Issue(reason) = &self.intent {
            return blocked(reason);
        }
        let Some(Some(&idx)) = inventory.by_uuid.get(&self.uuid).map(Option::as_ref) else {
            return blocked("UUID absent ou désormais partagé");
        };
        let m = &inventory.machines[idx];
        if let Some(reason) = m.blocked {
            return blocked(reason);
        }
        let status = |status, detail| Observation {
            status,
            detail,
            index: Some(idx),
        };
        if m.name != self.original {
            return if matches!(&self.intent, Intent::Rename(n) if *n==m.name) {
                status(Status::Match, "Nouveau nom vu dans WAPT, relire l’AD")
            } else {
                blocked("Identité modifiée depuis la préparation")
            };
        }
        match &self.intent {
            Intent::Rename(next) if inventory.names.contains_key(next) => {
                blocked("Nom proposé désormais occupé dans WAPT. Vérifiez le nom court et le DNS.")
            }
            Intent::Rename(_) => status(Status::Review, "Disponibilité à vérifier dans l’annuaire"),
            Intent::Move(site)
                if observed_site(&hosts[idx]).is_some_and(|s| s.eq_ignore_ascii_case(site)) =>
            {
                status(
                    Status::Match,
                    "Site déjà visible dans WAPT, vérifier l’unité",
                )
            }
            Intent::Move(_) => status(Status::Review, "Unité exacte à vérifier dans l’annuaire"),
            Intent::Same if !inventory.rules.lab0 => {
                status(Status::Same, "Correspondance unique dans WAPT")
            }
            _ => status(Status::Same, "Convention déjà respectée"),
        }
    }
}

/// Une ligne demandée. Elle garde son numéro et le nom choisi à la main.
#[derive(Clone)]
pub(super) struct Source {
    pub(super) line: usize,
    pub(super) old: String,
    pub(super) uuid: String,
    pub(super) fixed: Option<String>,
    pub(super) invalid: bool,
}
fn source_list(
    v: &Value,
    inventory: &Inventory,
    selected: &[usize],
) -> Result<Vec<Source>, String> {
    let mut out = vec![];
    match field(v, "source") {
        "" | "selection" => {
            for (n, &i) in selected.iter().enumerate() {
                let m = inventory
                    .machines
                    .get(i)
                    .ok_or("Sélection périmée. Revenez dans Postes.")?;
                out.push(Source {
                    line: n + 1,
                    uuid: m.uuid.clone(),
                    old: m.name.clone(),
                    fixed: None,
                    invalid: false,
                })
            }
        }
        "paste" => {
            let src = v["names"].as_str().unwrap_or_default();
            if src.len() > 524288 {
                return Err("Liste trop longue. Reprenez la sélection dans Postes.".into());
            }
            for (i, s) in src.trim_start_matches('\u{feff}').lines().enumerate() {
                if s.trim().is_empty() {
                    continue;
                }
                if out.len() >= 100_000 {
                    return Err("La liste dépasse 100 000 lignes.".into());
                }
                let mut values = s.split(['\t', ';']);
                let old = inventory
                    .rules
                    .parse(values.next().unwrap_or_default(), false);
                let fixed = values
                    .next()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_ascii_uppercase);
                let invalid = old.is_none()
                    || values.next().is_some()
                    || fixed
                        .as_ref()
                        .is_some_and(|n| !inventory.rules.valid_proposal(n));
                out.push(Source {
                    line: i + 1,
                    uuid: String::new(),
                    old: old.unwrap_or_default(),
                    fixed: if invalid { None } else { fixed },
                    invalid,
                })
            }
        }
        _ => return Err("Source du lot inconnue.".into()),
    }
    if out.is_empty() {
        return Err("Cochez des postes dans le parc WAPT ou collez une liste de noms.".into());
    }
    Ok(out)
}

/// Réglages et lignes demandées, avant tout contrôle des conflits.
pub(super) fn request(
    v: &Value,
    inventory: &Inventory,
    selected: &[usize],
) -> Result<(Settings, Vec<Source>), String> {
    let cfg = if inventory.rules.lab0 {
        Settings::parse(v)?
    } else {
        if [
            "mode", "kind", "site", "service", "start", "renumber", "exclude",
        ]
        .iter()
        .any(|k| !field(v, k).is_empty())
        {
            return Err("Le profil actif accepte uniquement le rapprochement et les propositions manuelles.".into());
        }
        Settings::default()
    };
    let source = source_list(v, inventory, selected)?;
    if cfg.mode == "move" && source.iter().any(|r| r.fixed.is_some()) {
        return Err("Le rangement seul attend une colonne de noms sans nouveau nom.".into());
    }
    Ok((cfg, source))
}

/// Une fiche par ligne, prête ou en conflit, au regard du parc et du lot déjà préparé.
pub(super) fn prepare(
    cfg: &Settings,
    source: &[Source],
    inventory: &Inventory,
    existing: &[Row],
) -> Result<Vec<Row>, String> {
    let exclusions = cfg.exclusions()?;
    let exclude: Arc<str> = Arc::from(cfg.exclude.as_str());
    if existing.len() + source.len() > 100_000 {
        return Err("La file dépasse 100 000 lignes. Préparez des lots distincts.".into());
    }
    let mut result = Vec::with_capacity(source.len());
    let mut taken = HashSet::new();
    let mut old_names = HashSet::new();
    let mut old_ids = HashSet::new();
    for row in existing {
        old_names.insert(row.original.clone());
        old_ids.insert(row.uuid.clone());
        if let Intent::Rename(n) = &row.intent {
            taken.insert(n.clone());
        }
    }
    // Ne jamais consommer le nom demandé explicitement par une ligne ultérieure.
    let mut counts = HashMap::<&str, usize>::new();
    let mut manual = HashMap::<&str, usize>::new();
    for row in source {
        *counts.entry(&row.old).or_default() += 1;
        if let Some(n) = &row.fixed {
            *manual.entry(n).or_default() += 1
        }
    }
    let mut cursor = HashMap::<String, u16>::new();
    let mut next_name = |machine: &Machine, proposed: &Option<String>| -> Intent {
        let old = &machine.name;
        if old_names.contains(old) || old_ids.contains(&machine.uuid) {
            return Intent::Issue(EXISTING);
        }
        if counts.get(old.as_str()) != Some(&1) {
            return Intent::Issue(DUPLICATE);
        }
        if cfg.mode == "move" {
            let site = if cfg.site.is_empty() {
                let Some((prefix, _)) = split(old) else {
                    return Intent::Issue("Choisir un site de destination");
                };
                &prefix[7..9]
            } else {
                &cfg.site
            };
            return Intent::Move(site.into());
        }
        if let Some(n) = proposed {
            if manual.get(n.as_str()) != Some(&1) {
                return Intent::Issue(REPEATED);
            }
            if inventory.rules.lab0
                && !matches!(split(n),Some((_,value)) if !exclusions.contains(&value))
            {
                return Intent::Issue("Numéro exclu pour cette série. Choisissez un autre numéro.");
            }
            if n == old {
                return Intent::Same;
            }
            if inventory.names.contains_key(n) {
                return Intent::Issue(OCCUPIED);
            }
            if !taken.insert(n.clone()) {
                return Intent::Issue(TAKEN);
            }
            return Intent::Rename(n.clone());
        }
        if !inventory.rules.lab0 {
            return Intent::Same;
        }
        let Some(prefix) = cfg.prefix(old) else {
            return Intent::Issue("Préciser le type, le site et le service");
        };
        if !cfg.renumber && matches!(split(old),Some((p,1..=999)) if p==prefix) {
            return Intent::Same;
        }
        let pos = cursor.entry(prefix.clone()).or_insert(cfg.start);
        while *pos <= 999 {
            let suffix = *pos;
            *pos += 1;
            if exclusions.contains(&suffix) {
                continue;
            }
            let new = format!("{prefix}{suffix:03}");
            if inventory.names.contains_key(&new)
                || manual.contains_key(new.as_str())
                || !taken.insert(new.clone())
            {
                continue;
            }
            return Intent::Rename(new);
        }
        Intent::Issue(
            "Série épuisée dans la plage demandée. Vérifiez le premier numéro et les exclusions.",
        )
    };
    for row in source {
        if row.invalid {
            result.push(Row::issue(
                &row.old,
                "Vérifiez le nom du poste et l’éventuel nom proposé en seconde colonne.",
            ));
            continue;
        }
        let Some(id) = inventory.names.get(&row.old) else {
            result.push(Row::issue(
                &row.old,
                if row.old.is_empty() {
                    "Nom de poste invalide"
                } else {
                    MISSING
                },
            ));
            continue;
        };
        let Some(i) = *id else {
            result.push(Row::issue(&row.old, SHARED_NAME));
            continue;
        };
        let machine = &inventory.machines[i];
        if let Some(reason) = machine.blocked {
            result.push(Row::issue(&row.old, reason));
            continue;
        }
        let intent = next_name(machine, &row.fixed);
        result.push(Row {
            original: machine.name.clone(),
            uuid: machine.uuid.clone(),
            rejected: if matches!(intent, Intent::Issue(_)) {
                row.fixed.clone()
            } else {
                None
            },
            intent,
            exclude: exclude.clone(),
        })
    }
    Ok(result)
}
