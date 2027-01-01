//! Rapprochement local. Une observation WAPT ne prouve ni l’affectation du
//! poste ni la présence actuelle de l’utilisateur. Aucun accès au réseau.
use super::{field, fold, Filter};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};

type Buckets = HashMap<String, Vec<usize>>;

// Le DN vient exclusivement de la fiche mémorisée. Décoder le CN en UTF-8
// pour la recherche littérale dans son parent, y compris les octets échappés.
pub(super) fn target(dn: &str) -> Option<(String, &str)> {
    if !crate::directory::relation_in_scope(dn) {
        return None;
    }
    let (rdn, parent) = crate::directory::split_dn(dn)?;
    let (kind, raw) = rdn.split_once('=')?;
    if !kind.eq_ignore_ascii_case("cn") {
        return None;
    }
    Some((decoded(raw)?, parent))
}
fn decoded(raw: &str) -> Option<String> {
    let term = plain(raw)?;
    if term.is_empty()
        || term.trim() != term
        || term.chars().count() > 128
        || term.chars().any(char::is_control)
    {
        return None;
    }
    Some(term)
}

/// Valeur d’un segment de DN, échappements levés.
pub(super) fn plain(raw: &str) -> Option<String> {
    let mut name = Vec::new();
    let mut bytes = raw.bytes();
    while let Some(b) = bytes.next() {
        if b != b'\\' {
            name.push(b);
            continue;
        }
        let next = bytes.next()?;
        if next.is_ascii_hexdigit() {
            let a = char::from(next).to_digit(16)?;
            let b = char::from(bytes.next()?).to_digit(16)?;
            name.push((a * 16 + b) as u8);
        } else {
            name.push(next)
        }
    }
    String::from_utf8(name).ok()
}
/// Rangement lisible d’un objet, de l’unité la plus haute à la plus proche.
pub(super) fn unit(dn: &str) -> String {
    let scope = &crate::enterprise::active().scope;
    let mut names = Vec::new();
    let mut path = crate::directory::split_dn(dn);
    while let Some((_, unit)) = path.filter(|(_, unit)| !unit.eq_ignore_ascii_case(scope)) {
        path = crate::directory::split_dn(unit);
        let name = path.and_then(|(rdn, _)| rdn.split_once('=')).and_then(|(_, raw)| decoded(raw));
        names.extend(name);
    }
    names.reverse();
    names.join(" › ")
}

/// Nom lisible du premier segment d’un chemin.
pub(super) fn segment(dn: &str) -> String {
    let rdn = crate::directory::split_dn(dn).map_or(dn, |(rdn, _)| rdn);
    let name = rdn.split_once('=').and_then(|(_, raw)| decoded(raw));
    name.unwrap_or_else(|| dn.to_owned())
}

fn dns(value: &str) -> String {
    value.trim().trim_end_matches('.').to_ascii_lowercase()
}
fn short(name: &str) -> &str {
    name.split('.').next().unwrap_or("")
}
fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 253
        && !name.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && name.split('.').all(|segment| {
            !segment.is_empty()
                && segment.len() <= 63
                && !segment.starts_with('-')
                && !segment.ends_with('-')
                && segment
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        })
}
pub(crate) fn account(value: &str) -> Option<String> {
    let v = value.trim().to_lowercase();
    let p = crate::enterprise::active();
    let login = if let Some((domain, user)) = v.split_once('\\') {
        if domain.is_empty()
            || p.domain.is_empty()
            || (!domain.eq_ignore_ascii_case(&p.netbios) && !domain.eq_ignore_ascii_case(&p.domain))
        {
            return None;
        }
        user
    } else if let Some((user, domain)) = v.split_once('@') {
        if domain.is_empty() || !domain.eq_ignore_ascii_case(&p.domain) {
            return None;
        }
        user
    } else {
        v.as_str()
    };
    if login.is_empty()
        || login.len() > 255
        || login.contains(['\\', '@', '$', '?', '*', '/', '|', ',', ';'])
        || login.chars().any(char::is_control)
        || matches!(
            login,
            "—" | "–" | "-" | "n/a" | "unknown" | "system" | "non renseigné"
        )
    {
        None
    } else {
        Some(login.to_owned())
    }
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Source {
    Connected,
    Wmi,
    Last,
    Legacy,
}
impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Self::Connected => "Connexion relevée par WAPT",
            Self::Wmi => "Inventaire WMI de l’agent",
            Self::Last => "Historique · dernière connexion",
            Self::Legacy => "Relevé WAPT · source non précisée",
        }
    }
}
pub(super) struct Observation<'a> {
    pub source: Source,
    pub reported: &'a str,
    pub login: Option<String>,
    pub stamp: &'a str,
}
#[derive(Default)]
pub(super) struct Evidence<'a> {
    pub rows: Vec<Observation<'a>>,
    pub shared: bool,
    pub conflict: bool,
    pub wmi_read: bool,
}
impl<'a> Evidence<'a> {
    fn new(host: &'a Value) -> Self {
        let mut rows = Vec::new();
        let mut seen = BTreeSet::new();
        let mut add = |source: Source, reported: &'a str, stamp: &'a str| {
            let reported = reported.trim();
            let login = account(reported);
            if !reported.is_empty()
                && seen.insert((
                    source,
                    login.as_deref().unwrap_or(reported).to_owned(),
                    stamp,
                ))
            {
                rows.push(Observation {
                    source,
                    reported,
                    login,
                    stamp,
                });
            }
        };
        if let Some(items) = host.get("relationUsers") {
            // Une projection vide a déjà exclu les valeurs inexploitables.
            for item in items.as_array().into_iter().flatten() {
                let source = match field(item, "source") {
                    "connected" => Source::Connected,
                    "last" => Source::Last,
                    "wmi" => Source::Wmi,
                    _ => continue,
                };
                // Ne jamais accepter un login précalculé à la place du compte d’origine.
                add(source, field(item, "account"), field(item, "stamp"));
            }
        } else {
            for value in field(host, "user").split([',', ';', '|', '\n']) {
                add(Source::Legacy, value, "");
            }
        }
        let members = |source| {
            rows.iter()
                .filter(|o| o.source == source)
                .filter_map(|o| o.login.as_deref())
                .collect::<BTreeSet<_>>()
        };
        let connected = members(Source::Connected);
        let wmi = members(Source::Wmi);
        let conflict = rows.iter().any(|o| o.source == Source::Connected)
            && rows.iter().any(|o| o.source == Source::Wmi)
            && (connected != wmi
                || rows
                    .iter()
                    .any(|o| o.source != Source::Last && o.login.is_none()));
        let shared = connected.len() > 1 || wmi.len() > 1 || members(Source::Legacy).len() > 1;
        let wmi_read =
            host["agentUsersRead"] == true || rows.iter().any(|o| o.source == Source::Wmi);
        rows.sort_by_key(|r| r.source);
        Self {
            rows,
            shared,
            conflict,
            wmi_read,
        }
    }
    pub fn has(&self, source: Source) -> bool {
        self.rows.iter().any(|o| o.source == source)
    }
    fn associated(&self, login: Option<&str>) -> bool {
        self.rows.iter().any(|o| {
            o.source != Source::Last
                && o.login
                    .as_deref()
                    .is_some_and(|s| login.is_none_or(|key| s == key))
        })
    }
    fn matches(&self, host: &Value, text: &str, with_history: bool) -> bool {
        if text.is_empty() {
            return true;
        }
        let mut values = [
            "name",
            "fqdn",
            "site",
            "businessSite",
            "siteName",
            "siteTown",
            "model",
            "ou",
            "status",
            "contact",
        ]
        .map(|k| field(host, k))
        .to_vec();
        for row in &self.rows {
            if !with_history && (row.source == Source::Last || row.login.is_none()) {
                continue;
            }
            values.extend([row.reported, row.source.label(), row.stamp]);
        }
        let content = fold(&values.join(" "));
        text.split_whitespace().all(|word| content.contains(word))
    }
}
fn uuid(host: &Value) -> String {
    let raw = field(host, "uuid").to_ascii_lowercase();
    raw.strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
        .unwrap_or(&raw)
        .to_owned()
}

#[derive(Default, Debug)]
pub(super) struct Link {
    pub indices: Vec<usize>,
    pub ambiguous: bool,
    pub mismatch: bool,
    history: bool,
}
impl Link {
    pub fn status(&self, kind: &str) -> String {
        match (kind, self.indices.len()) {
            ("group", _) => "Groupe".into(),
            ("user", 0) if self.ambiguous => "Lien à vérifier".into(),
            ("user", 0) if self.history => "Historique uniquement".into(),
            (_, 0) if self.ambiguous => "Identité ambiguë".into(),
            (_, 0) => "Aucun lien visible".into(),
            (_, _) if self.mismatch => "Unité à vérifier".into(),
            (_, n) if self.ambiguous => format!("{n} · Liens partiels"),
            (_, 1) => "1 poste".into(),
            (_, n) => format!("{n} postes"),
        }
    }
}
/// Poste désigné par un journal Windows. Seul `Host` s’ouvre : un nom partagé ou
/// une identité douteuse se dit, sans choisir à la place du technicien.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Origin {
    Unknown,
    Shared(usize),
    Doubtful(usize),
    Host(usize),
}
/// Un journal Windows ne garde que quinze caractères du nom d’un poste.
const SHORTENED: usize = 15;

pub(super) struct Index<'a> {
    pub hosts: &'a [Value],
    pub people: Buckets,
    pub evidence: Vec<Evidence<'a>>,
    by_dns: Buckets,
    by_name: Buckets,
    safe: Vec<bool>,
}

fn normalized_unit(ou: &str) -> Option<String> {
    // Pas de rapprochement hasardeux sur des DN tronqués ou échappés.
    if ou.contains('\\') {
        return None;
    }
    let path = ou
        .split(',')
        .map(|s| s.trim().to_lowercase())
        .collect::<Vec<_>>()
        .join(",");
    (path.contains(",dc=") && (path.starts_with("ou=") || path.starts_with("cn="))).then_some(path)
}

impl<'a> Index<'a> {
    pub fn new(hosts: &'a [Value]) -> Self {
        let mut index = Self {
            hosts,
            people: HashMap::new(),
            evidence: Vec::with_capacity(hosts.len()),
            by_dns: HashMap::new(),
            by_name: HashMap::new(),
            safe: Vec::with_capacity(hosts.len()),
        };
        let mut ids = HashMap::new();
        for (i, h) in hosts.iter().enumerate() {
            let name = dns(field(h, "name"));
            let fqdn = dns(field(h, "fqdn"));
            let pc = short(if name.is_empty() { &fqdn } else { &name });
            let evidence = Evidence::new(h);
            let users = evidence
                .rows
                .iter()
                .filter_map(|o| o.login.as_ref())
                .collect::<BTreeSet<_>>();
            for login in users {
                index.people.entry(login.clone()).or_default().push(i)
            }
            index.evidence.push(evidence);
            *ids.entry(uuid(h)).or_insert(0usize) += 1;
            if !pc.is_empty() {
                index.by_name.entry(pc.into()).or_default().push(i)
            }
            if fqdn.contains('.') {
                index.by_dns.entry(fqdn).or_default().push(i)
            }
        }
        for h in hosts {
            let uid = uuid(h);
            let name = dns(field(h, "name"));
            let fqdn = dns(field(h, "fqdn"));
            let pc = short(if name.is_empty() { &fqdn } else { &name });
            let target = if fqdn.is_empty() { &name } else { &fqdn };
            let unique = if fqdn.contains('.') {
                index.by_dns.get(&fqdn)
            } else {
                index.by_name.get(pc)
            };
            index.safe.push(
                !uid.is_empty()
                    && !h["uuidIssue"].is_string()
                    && uid != "00000000-0000-0000-0000-000000000000"
                    && ids.get(&uid) == Some(&1)
                    && valid_name(target)
                    && unique.is_some_and(|v| v.len() == 1)
                    && short(target) == pc
                    && (!name.contains('.') || target == &name),
            );
        }
        index
    }
    pub fn eligible(&self, i: usize) -> bool {
        self.safe.get(i) == Some(&true)
    }
    pub fn origin(&self, caller: &str) -> Origin {
        let name = dns(caller);
        if !valid_name(&name) {
            return Origin::Unknown;
        }
        let bucket = if name.contains('.') { &self.by_dns } else { &self.by_name };
        let mut found = bucket.get(&name).cloned().unwrap_or_default();
        if name.len() == SHORTENED && !name.contains('.') {
            let longer = |k: &&String| k.len() > SHORTENED && k.starts_with(&name);
            found.extend(self.by_name.keys().filter(longer).flat_map(|k| &self.by_name[k]));
        }
        match found.as_slice() {
            [] => Origin::Unknown,
            [i] if self.eligible(*i) => Origin::Host(*i),
            [i] => Origin::Doubtful(*i),
            several => Origin::Shared(several.len()),
        }
    }
    /// Postes où WAPT a relevé une session ouverte de ce compte, avec sa date.
    /// `None` : ce relevé ne communique aucune session, pour aucun poste.
    pub fn sessions(&self, login: &str) -> Option<Vec<(usize, &str)>> {
        if !self.evidence.iter().any(|e| e.has(Source::Connected)) {
            return None;
        }
        let seen = |i: usize| {
            let rows = &self.evidence[i].rows;
            rows.iter()
                .find(|o| o.source == Source::Connected && o.login.as_deref() == Some(login))
                .map(|o| (i, o.stamp))
        };
        let hosts = self.people.get(login).into_iter().flatten();
        Some(hosts.filter_map(|&i| seen(i)).collect())
    }
    pub fn link(&self, row: &Value) -> Link {
        let conflict = || Link {
            ambiguous: true,
            ..Link::default()
        };
        match field(row, "kind") {
            "computer" => {
                let address = dns(field(row, "dns"));
                let acct = field(row, "account").trim_end_matches('$');
                let account_name = dns(if acct.is_empty() {
                    field(row, "name")
                } else {
                    acct
                });
                let pc = short(&account_name);
                if !valid_name(pc)
                    || (!address.is_empty() && (!valid_name(&address) || short(&address) != pc))
                {
                    return conflict();
                }
                let candidates = self.by_dns.get(&address).or_else(|| self.by_name.get(pc));
                let Some(candidates) = candidates else {
                    return Link::default();
                };
                let [i] = candidates.as_slice() else {
                    return conflict();
                };
                if !self.eligible(*i) {
                    return conflict();
                }
                let h = &self.hosts[*i];
                let address_wapt = dns(if field(h, "fqdn").is_empty() {
                    field(h, "name")
                } else {
                    field(h, "fqdn")
                });
                if !address.is_empty() && address_wapt.contains('.') && address_wapt != address {
                    return conflict();
                }
                let parent = field(row, "dn")
                    .split_once(',')
                    .and_then(|(_, p)| normalized_unit(p));
                let mismatch = parent
                    .zip(normalized_unit(field(h, "ou")))
                    .is_some_and(|(a, b)| a != b);
                Link {
                    indices: vec![*i],
                    mismatch,
                    ..Link::default()
                }
            }
            "user" => {
                let Some(login) = account(field(row, "account")) else {
                    return Link::default();
                };
                let Some(found) = self.people.get(&login) else {
                    return Link::default();
                };
                let mut link = Link::default();
                for &i in found {
                    if !self.eligible(i) || self.evidence[i].conflict {
                        link.ambiguous = true;
                    } else if self.evidence[i].associated(Some(&login)) {
                        link.indices.push(i);
                    } else {
                        link.history = true;
                    }
                }
                link
            }
            _ => Link::default(),
        }
    }
    pub fn transferable(&self, i: usize, filter: &Filter, login: Option<&str>) -> bool {
        if !self.eligible(i) || matches!(filter.facet.as_str(), "last" | "unmatched") {
            return false;
        }
        let evidence = &self.evidence[i];
        if filter.facet == "multiple"
            && !evidence.rows.iter().any(|o| {
                o.source != Source::Last
                    && o.login.as_deref().is_some_and(|id| {
                        login.is_none_or(|key| key == id) && self.people[id].len() > 1
                    })
            })
        {
            return false;
        }
        !evidence.conflict
            && (evidence.associated(login) || login.is_none() && evidence.rows.is_empty())
            && evidence.matches(&self.hosts[i], &fold(&filter.text), false)
    }
    pub fn observations(
        &self,
        selected: &[usize],
        filter: &Filter,
        login: Option<&str>,
    ) -> Vec<usize> {
        let selected = selected.iter().copied().collect::<BTreeSet<_>>();
        let mut result = Vec::new();
        let needle = fold(&filter.text);
        for (i, h) in self.hosts.iter().enumerate() {
            if filter.selected && !selected.contains(&i) {
                continue;
            }
            let evidence = &self.evidence[i];
            let applies = |o: &Observation| login.is_none_or(|key| o.login.as_deref() == Some(key));
            if login.is_some() && !evidence.rows.iter().any(applies) {
                continue;
            }
            let source = |kind| evidence.rows.iter().any(|o| applies(o) && o.source == kind);
            let keep = match filter.facet.as_str() {
                "empty" => evidence.rows.is_empty(),
                "connected" => source(Source::Connected),
                "last" => source(Source::Last),
                "wmi" => source(Source::Wmi),
                "wmiEmpty" => evidence.wmi_read && !evidence.has(Source::Wmi),
                "legacy" => source(Source::Legacy),
                "conflict" => evidence.conflict,
                "shared" => evidence.shared,
                "multiple" => evidence
                    .rows
                    .iter()
                    .filter(|o| applies(o))
                    .filter_map(|o| o.login.as_deref())
                    .any(|u| self.people[u].len() > 1),
                "unsafe" => !self.eligible(i),
                "unmatched" => evidence.rows.iter().any(|o| o.login.is_none()),
                "" => true,
                _ => false,
            };
            if keep && evidence.matches(h, &needle, true) {
                result.push(i)
            }
        }
        result
    }
}
