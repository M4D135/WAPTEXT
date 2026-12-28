//! Rapprochement local. Une observation WAPT ne prouve ni l’affectation du
//! poste ni la présence actuelle de l’utilisateur. Aucun accès au réseau.
use super::{field, fold, matches_terms};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};

type Buckets = HashMap<String, Vec<usize>>;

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
fn account(value: &str) -> Option<String> {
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
        || login.contains(['\\', '@', '$', '?', '*', '/', '|'])
        || login.chars().any(char::is_control)
        || matches!(
            login,
            "—" | "-" | "n/a" | "unknown" | "system" | "non renseigné"
        )
    {
        None
    } else {
        Some(login.to_owned())
    }
}
fn users(host: &Value) -> BTreeSet<String> {
    field(host, "user")
        .split([',', ';', '|', '\n'])
        .filter_map(account)
        .collect()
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
}
impl Link {
    pub fn status(&self, kind: &str) -> String {
        match (kind, self.indices.len()) {
            ("group", _) => "Groupe".into(),
            (_, 0) if self.ambiguous => "Identité ambiguë".into(),
            (_, 0) => "Aucun lien visible".into(),
            (_, _) if self.mismatch => "Unité à vérifier".into(),
            (_, n) if self.ambiguous => format!("{n} · Liens partiels"),
            (_, 1) => "1 poste".into(),
            (_, n) => format!("{n} postes"),
        }
    }
}
pub(super) struct Index<'a> {
    pub hosts: &'a [Value],
    pub people: Buckets,
    pub accounts: Vec<BTreeSet<String>>,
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
            accounts: Vec::with_capacity(hosts.len()),
            by_dns: HashMap::new(),
            by_name: HashMap::new(),
            safe: Vec::with_capacity(hosts.len()),
        };
        let mut ids = HashMap::new();
        for (i, h) in hosts.iter().enumerate() {
            let name = dns(field(h, "name"));
            let fqdn = dns(field(h, "fqdn"));
            let pc = short(if name.is_empty() { &fqdn } else { &name });
            let gs = users(h);
            for u in &gs {
                index.people.entry(u.clone()).or_default().push(i)
            }
            index.accounts.push(gs);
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
                    ambiguous: false,
                }
            }
            "user" => {
                let Some(login) = account(field(row, "account")) else {
                    return Link::default();
                };
                let Some(found) = self.people.get(&login) else {
                    return Link::default();
                };
                let indices = found
                    .iter()
                    .copied()
                    .filter(|i| self.eligible(*i))
                    .collect::<Vec<_>>();
                Link {
                    ambiguous: indices.len() != found.len(),
                    indices,
                    mismatch: false,
                }
            }
            _ => Link::default(),
        }
    }
    pub fn observations(
        &self,
        selected: &[usize],
        selection_only: bool,
        text: &str,
        status: &str,
    ) -> Vec<usize> {
        let selected = selected.iter().copied().collect::<BTreeSet<_>>();
        let mut result = Vec::new();
        let needle = fold(text);
        for (i, h) in self.hosts.iter().enumerate() {
            if selection_only && !selected.contains(&i) {
                continue;
            }
            let accounts = &self.accounts[i];
            let keep = match status {
                "empty" => field(h, "user").is_empty(),
                "shared" => accounts.len() > 1,
                "multiple" => accounts
                    .iter()
                    .any(|u| self.people.get(u).is_some_and(|v| v.len() > 1)),
                "unsafe" => !self.eligible(i),
                _ => true,
            };
            if keep
                && matches_terms(
                    &needle,
                    h,
                    &["name", "fqdn", "user", "site", "model", "ou", "status"],
                )
            {
                result.push(i)
            }
        }
        result
    }
}
