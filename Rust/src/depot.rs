//! Paquets du dépôt : versions, dépendances et conflits comparés comme le fait l’agent WAPT.
//! Calcul local sur un catalogue déjà lu. Une valeur illisible reste « à vérifier », jamais « prêt ».
use crate::deploy::valid_package;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

const LIMIT: usize = 60_000;
const DEPTH: usize = 400;

/// « 1.2.3.4-5 » : quatre nombres, puis un numéro de préparation entier. Un nombre absent vaut 0.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct Version([u64; 5]);
impl Version {
    pub(crate) fn read(raw: &str) -> Option<Self> {
        let raw = raw.trim();
        let (number, build) = raw.split_once('-').unwrap_or((raw, "0"));
        let int = |s: &str| {
            let plain = (1..=18).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_digit());
            plain.then(|| s.parse::<u64>().ok()).flatten()
        };
        let mut out = [0; 5];
        for (i, part) in number.split('.').enumerate() {
            let n = int(part)?;
            // L’agent ne compare que les quatre premiers nombres.
            if i < 4 {
                out[i] = n;
            }
        }
        out[4] = int(build)?;
        Some(Self(out))
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Test {
    Any,
    Against(&'static str, Version),
    Unread,
}
#[derive(Clone, PartialEq, Debug)]
struct Term {
    text: String,
    name: String,
    test: Test,
    /// L’agent 2.7 garde l’espace placée avant la parenthèse dans le nom cherché.
    spaced: bool,
}
impl Term {
    fn read(raw: &str) -> Self {
        let text = raw.trim();
        let (head, tail) = match text.split_once('(') {
            Some((head, tail)) => (head, Some(tail)),
            None => (text, None),
        };
        let name = head.trim();
        let test = match tail {
            _ if !valid_package(name) => Test::Unread,
            None => Test::Any,
            Some(tail) => Self::condition(tail).unwrap_or(Test::Unread),
        };
        Self { text: text.into(), name: name.to_ascii_lowercase(), test, spaced: tail.is_some() && head.ends_with(' ') }
    }
    fn condition(tail: &str) -> Option<Test> {
        let inside = tail.strip_suffix(')')?.trim();
        // Les opérateurs de deux signes d’abord : « > » lirait sinon « >= ».
        let op = [">=", "<=", "==", ">", "<", "="].into_iter().find(|op| inside.starts_with(op))?;
        Some(Test::Against(op, Version::read(&inside[op.len()..])?))
    }
    fn holds(&self, version: Option<Version>) -> Option<bool> {
        let (op, wanted) = match self.test {
            Test::Any => return Some(true),
            Test::Unread => return None,
            Test::Against(op, wanted) => (op, wanted),
        };
        let v = version?;
        Some(match op {
            ">=" => v >= wanted,
            "<=" => v <= wanted,
            ">" => v > wanted,
            "<" => v < wanted,
            _ => v == wanted,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Level {
    Ready,
    Check,
    Blocked,
}
impl Level {
    fn code(self) -> &'static str {
        ["ready", "check", "blocked"][self as usize]
    }
}
#[derive(Clone, PartialEq, Debug)]
struct Reason {
    level: Level,
    key: &'static str,
    text: String,
}
fn worst(reasons: &[Reason]) -> Level {
    reasons.iter().map(|r| r.level).max().unwrap_or(Level::Ready)
}
fn told(reasons: &[Reason]) -> Value {
    reasons.iter().map(|r| json!({"key":r.key,"level":r.level.code(),"text":r.text})).collect()
}

struct Entry {
    name: String,
    key: String,
    version: String,
    parsed: Option<Version>,
    architecture: Vec<String>,
    locale: Vec<String>,
    maturity: String,
    depends: Vec<Term>,
    conflicts: Vec<Term>,
    signer: String,
    fingerprint: String,
    complete: bool,
}
/// Texte à virgules ou liste, selon la route et la version du serveur.
fn items(v: &Value) -> Option<Vec<String>> {
    let raw: Vec<&str> = match v {
        Value::Null => vec![],
        Value::String(s) => s.split(',').collect(),
        Value::Array(a) => a.iter().map(Value::as_str).collect::<Option<_>>()?,
        _ => return None,
    };
    let list: Vec<_> = raw.into_iter().map(str::trim).filter(|s| !s.is_empty()).collect();
    let clean = |s: &&str| s.len() <= 512 && !s.chars().any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'));
    list.iter().all(clean).then(|| list.into_iter().map(str::to_owned).collect())
}
impl Entry {
    fn read(row: &Value) -> Option<Self> {
        let one = |keys: &[&str]| keys.iter().find_map(|k| items(&row[*k]).filter(|l| !l.is_empty())).map(|l| l.join(","));
        let name = one(&["package", "package_name", "name"]).filter(|n| valid_package(n))?;
        let version = one(&["version", "package_version"]).unwrap_or_default();
        let terms = |k: &str| items(&row[k]).map(|l| l.iter().map(|t| Term::read(t)).collect::<Vec<_>>());
        let (depends, conflicts) = (terms("depends"), terms("conflicts"));
        let kinds = |keys: [&str; 2]| {
            let list = keys.iter().find_map(|k| items(&row[*k]).filter(|l| !l.is_empty())).unwrap_or_default();
            if list.iter().any(|v| v.eq_ignore_ascii_case("all")) { vec![] } else { list }
        };
        Some(Self {
            key: name.to_ascii_lowercase(),
            parsed: Version::read(&version),
            architecture: kinds(["architecture", "arch"]),
            locale: kinds(["locale", "locale"]),
            maturity: one(&["maturity"]).unwrap_or_default().to_ascii_uppercase(),
            signer: one(&["signer"]).unwrap_or_default(),
            fingerprint: one(&["signer_fingerprint"]).unwrap_or_default().to_ascii_lowercase(),
            complete: depends.is_some() && conflicts.is_some(),
            depends: depends.unwrap_or_default(),
            conflicts: conflicts.unwrap_or_default(),
            name,
            version,
        })
    }
    fn fits(&self, other: &Entry) -> bool {
        let meet = |a: &[String], b: &[String]| a.is_empty() || b.is_empty() || a.iter().any(|x| b.iter().any(|y| x.eq_ignore_ascii_case(y)));
        meet(&self.architecture, &other.architecture) && meet(&self.locale, &other.locale)
    }
}

enum Find {
    Got(usize),
    NoPackage,
    NoVersion(usize),
    Unsure,
}
pub(crate) struct Depot {
    entries: Vec<Entry>,
    /// Positions d’un même paquet, de la version la plus récente à la plus ancienne.
    names: HashMap<String, Vec<usize>>,
    /// Qui demande ce paquet, dans sa version la plus récente : fiche et rang de la dépendance.
    needed: HashMap<String, Vec<(usize, usize)>>,
    /// Le serveur peut ne rendre que la dernière version de chaque paquet.
    all_versions: bool,
}
impl Depot {
    pub(crate) fn read(rows: &[Value]) -> Result<Self, String> {
        if rows.len() > LIMIT {
            return Err("Catalogue trop grand pour ce contrôle.".into());
        }
        let entries: Vec<_> = rows.iter().filter(|r| r["section"] != "host").filter_map(Entry::read).collect();
        let mut names: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, e) in entries.iter().enumerate() {
            names.entry(e.key.clone()).or_default().push(i);
        }
        for list in names.values_mut() {
            list.sort_by(|&a, &b| entries[b].parsed.cmp(&entries[a].parsed).then_with(|| entries[b].version.cmp(&entries[a].version)));
        }
        let mut needed: HashMap<String, Vec<(usize, usize)>> = HashMap::new();
        for list in names.values() {
            for (rank, term) in entries[list[0]].depends.iter().enumerate() {
                needed.entry(term.name.clone()).or_default().push((list[0], rank));
            }
        }
        for list in needed.values_mut() {
            list.sort_by(|a, b| (&entries[a.0].key, a.1).cmp(&(&entries[b.0].key, b.1)));
        }
        let all_versions = names.values().any(|l| l.iter().any(|&i| entries[i].version != entries[l[0]].version));
        Ok(Self { entries, names, needed, all_versions })
    }
    /// Le paquet que l’agent retient : le plus récent qui remplit la condition.
    fn find(&self, term: &Term, from: Option<usize>) -> Find {
        let Some(list) = self.names.get(&term.name) else { return Find::NoPackage };
        let mut unsure = false;
        let mut other = None;
        for &i in list {
            match term.holds(self.entries[i].parsed) {
                Some(true) if from.is_none_or(|f| self.entries[f].fits(&self.entries[i])) => return Find::Got(i),
                Some(true) => other = other.or(Some(i)),
                Some(false) => (),
                None => unsure = true,
            }
        }
        if let Some(i) = other {
            return Find::Got(i);
        }
        // Une borne basse non atteinte par la version la plus récente ne l’est par aucune autre.
        let sure = self.all_versions || matches!(term.test, Test::Against(">" | ">=", _));
        if unsure || !sure { Find::Unsure } else { Find::NoVersion(list[0]) }
    }
    fn label(&self, i: usize) -> String {
        format!("{} {}", self.entries[i].name, self.entries[i].version)
    }
    fn own(&self, i: usize, approved: Option<&HashSet<String>>) -> Vec<Reason> {
        let e = &self.entries[i];
        let mut out = vec![];
        let mut add = |level, key, text: String| out.push(Reason { level, key, text });
        if !e.complete {
            add(Level::Check, "unread", "Dépendances ou conflits illisibles.".into());
        }
        if e.parsed.is_none() {
            let shown = if e.version.is_empty() { "absente" } else { &e.version };
            add(Level::Check, "version", format!("Version non comparable : {shown}."));
        }
        if !matches!(e.maturity.as_str(), "" | "PROD") {
            add(Level::Check, "maturity", format!("Maturité {} : seuls les postes qui l’acceptent l’installent.", e.maturity));
        }
        for term in &e.depends {
            match self.find(term, Some(i)) {
                _ if term.test == Test::Unread => add(Level::Check, "condition", format!("Dépendance illisible : {}.", term.text)),
                Find::NoPackage => add(Level::Blocked, "missing", format!("Dépendance absente du dépôt : {}.", term.text)),
                Find::NoVersion(newest) => add(Level::Blocked, "older", format!("Aucune version ne convient pour {}. Au dépôt : {}.", term.text, self.entries[newest].version)),
                Find::Unsure => add(Level::Check, "unsure", format!("Dépendance à vérifier : {}.", term.text)),
                Find::Got(d) if !e.fits(&self.entries[d]) => add(Level::Check, "architecture", format!("{} n’existe pas pour la même architecture ou la même langue.", self.entries[d].name)),
                Find::Got(_) if term.spaced => add(Level::Check, "spaced", format!("Espace avant la condition de {} : l’agent 2.7 peut ne pas trouver ce paquet.", term.name)),
                Find::Got(_) => (),
            }
        }
        if e.fingerprint.is_empty() && e.signer.is_empty() {
            add(Level::Check, "unsigned", "Signataire non indiqué par le serveur.".into());
        } else if approved.is_some_and(|a| !a.contains(&e.fingerprint)) {
            add(Level::Check, "signer", format!("Signataire absent de la liste approuvée : {}.", if e.signer.is_empty() { &e.fingerprint } else { &e.signer }));
        }
        out
    }
    /// Tout ce que l’agent ajouterait, sans répéter un paquet déjà vu ni boucler.
    fn closure(&self, start: &[usize]) -> Vec<usize> {
        let mut out = start.to_vec();
        let mut seen: HashSet<&str> = start.iter().map(|&i| self.entries[i].key.as_str()).collect();
        let mut at = 0;
        while at < out.len() && out.len() < DEPTH {
            for term in &self.entries[out[at]].depends {
                if let Find::Got(d) = self.find(term, Some(out[at])) {
                    if seen.insert(&self.entries[d].key) {
                        out.push(d);
                    }
                }
            }
            at += 1;
        }
        out
    }
    /// Couples du groupe dont l’un déclare un conflit avec l’autre.
    fn clashes(&self, group: &[usize]) -> Vec<(usize, usize)> {
        group.iter().flat_map(|&a| group.iter().map(move |&b| (a, b))).filter(|&(a, b)| {
            a != b && self.entries[a].conflicts.iter().any(|t| t.name == self.entries[b].key && t.holds(self.entries[b].parsed) != Some(false))
        }).collect()
    }
    fn judged(&self, approved: Option<&HashSet<String>>) -> Vec<Vec<Reason>> {
        let mut all: Vec<_> = (0..self.entries.len()).map(|i| {
            let mut out = self.own(i, approved);
            let group = self.closure(&[i]);
            if let Some(&(a, b)) = self.clashes(&group).first() {
                out.push(Reason { level: Level::Blocked, key: "conflict", text: format!("Ses dépendances se contredisent : {} refuse {}.", self.entries[a].name, self.entries[b].name) });
            }
            out
        }).collect();
        // Un paquet dont une dépendance est bloquée l’est aussi. On propage jusqu’à stabilité.
        let links: Vec<Vec<usize>> = (0..self.entries.len()).map(|i| {
            self.entries[i].depends.iter().filter_map(|t| match self.find(t, Some(i)) { Find::Got(d) => Some(d), _ => None }).collect()
        }).collect();
        loop {
            let found: Vec<_> = (0..all.len()).filter(|&i| worst(&all[i]) != Level::Blocked)
                .filter_map(|i| links[i].iter().find(|&&d| worst(&all[d]) == Level::Blocked).map(|&d| (i, d))).collect();
            if found.is_empty() {
                return all;
            }
            for (i, d) in found {
                all[i].push(Reason { level: Level::Blocked, key: "through", text: format!("Dépend de {}, lui-même bloqué.", self.label(d)) });
            }
        }
    }
    fn dependents(&self, key: &str) -> Vec<(usize, &Term)> {
        self.needed.get(key).into_iter().flatten().map(|&(i, rank)| (i, &self.entries[i].depends[rank])).collect()
    }

    /// Vue du dépôt. `installed` : `[{name,version,hosts}]` relevé sur les postes, s’il a été lu.
    pub(crate) fn health(&self, approved: Option<&HashSet<String>>, installed: Option<&[Value]>) -> Value {
        let judged = self.judged(approved);
        let text = |v: &Value| v.as_str().unwrap_or("").trim().to_ascii_lowercase();
        let used: HashMap<(String, String), u64> = installed.unwrap_or_default().iter().fold(HashMap::new(), |mut m, r| {
            *m.entry((text(&r["name"]), text(&r["version"]))).or_default() += r["hosts"].as_u64().unwrap_or(0);
            m
        });
        let mut counts = [0usize; 3];
        let mut packages = BTreeMap::new();
        for (key, list) in &self.names {
            let level = worst(&judged[list[0]]);
            counts[level as usize] += 1;
            let versions: Vec<_> = list.iter().map(|&i| {
                let e = &self.entries[i];
                let hosts = installed.map(|_| used.get(&(key.clone(), e.version.to_ascii_lowercase())).copied().unwrap_or(0));
                json!({"version":e.version,"architecture":e.architecture.join(", "),"locale":e.locale.join(", "),"maturity":e.maturity,"signer":e.signer,
                    "depends":e.depends.iter().map(|t|&t.text).collect::<Vec<_>>(),"conflicts":e.conflicts.iter().map(|t|&t.text).collect::<Vec<_>>(),
                    "level":worst(&judged[i]).code(),"reasons":told(&judged[i]),"hosts":hosts})
            }).collect();
            packages.insert(key, json!({"name":self.entries[list[0]].name,"level":level.code(),"versions":versions,
                "dependents":self.dependents(key).iter().map(|(i, t)|json!({"name":self.entries[*i].name,"needs":t.text})).collect::<Vec<_>>()}));
        }
        // Vu sur des postes, absent du dépôt : plus rien ne pourra le réinstaller ni le corriger.
        let mut gone: BTreeMap<&str, u64> = BTreeMap::new();
        for ((name, _), hosts) in used.iter().filter(|((name, _), _)| !name.is_empty() && !self.names.contains_key(name)) {
            *gone.entry(name).or_default() += hosts;
        }
        json!({"packages":packages.into_values().collect::<Vec<_>>(),"counts":{"ready":counts[0],"check":counts[1],"blocked":counts[2]},"allVersions":self.all_versions,
            "gone":gone.into_iter().map(|(name, hosts)|json!({"name":name,"hosts":hosts})).collect::<Vec<_>>()})
    }

    /// Panier d’un envoi : ce que l’agent ajoutera, et ce qui interdit d’envoyer.
    pub(crate) fn basket(&self, names: &[String], approved: Option<&HashSet<String>>) -> Vec<Value> {
        let picked: Vec<_> = names.iter().map(|n| self.names.get(&n.to_ascii_lowercase()).map(|l| l[0])).collect();
        let start: Vec<_> = picked.iter().flatten().copied().collect();
        let whole = self.closure(&start);
        let clashes = self.clashes(&whole);
        let judged = self.judged(approved);
        names.iter().zip(&picked).map(|(name, found)| {
            let Some(i) = *found else {
                return json!({"name":name,"version":"","level":"blocked","reasons":[{"key":"absent","level":"blocked","text":"Paquet absent du catalogue."}],"adds":[]});
            };
            let own = self.closure(&[i]);
            let mut reasons = judged[i].clone();
            for &(a, b) in clashes.iter().filter(|(a, b)| own.contains(a) != own.contains(b) || a == &i || b == &i) {
                if own.contains(&a) || own.contains(&b) {
                    let text = format!("{} refuse {} dans le même envoi.", self.entries[a].name, self.entries[b].name);
                    if !reasons.iter().any(|r| r.key == "conflict" || r.text == text) {
                        reasons.push(Reason { level: Level::Blocked, key: "basket", text });
                    }
                }
            }
            let adds: Vec<_> = own[1..].iter().filter(|d| !start.contains(d)).map(|&d| json!({"name":self.entries[d].name,"version":self.entries[d].version})).collect();
            json!({"name":name,"version":self.entries[i].version,"level":worst(&reasons).code(),"reasons":told(&reasons),"adds":adds})
        }).collect()
    }

    /// Une version à publier face au dépôt : plus récente, identique ou plus ancienne, et qui elle gênerait.
    pub(crate) fn publish(&self, name: &str, version: &str) -> Value {
        let key = name.trim().to_ascii_lowercase();
        let new = Version::read(version);
        let Some(&newest) = self.names.get(&key).and_then(|l| l.first()) else {
            return json!({"state":"first","published":"","broken":[]});
        };
        let published = &self.entries[newest];
        let state = match (new, published.parsed) {
            (Some(a), Some(b)) if a > b => "newer",
            (Some(a), Some(b)) if a == b => "same",
            (Some(_), Some(_)) => "older",
            _ => "unknown",
        };
        // L’agent prend la plus récente : une borne haute dépassée casse la dépendance.
        let broken: Vec<_> = if state == "newer" {
            self.dependents(&key).into_iter().filter(|(_, t)| t.holds(new) == Some(false) && t.holds(published.parsed) == Some(true))
                .map(|(i, t)| json!({"name":self.entries[i].name,"needs":t.text})).collect()
        } else {
            vec![]
        };
        json!({"state":state,"published":published.version,"broken":broken})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn v(s: &str) -> Option<Version> {
        Version::read(s)
    }
    fn pack(name: &str, version: &str, depends: &str) -> Value {
        json!({"package":name,"version":version,"depends":depends,"conflicts":"","architecture":"all","locale":"all","maturity":"PROD","signer":"Atelier fictif","signer_fingerprint":"AA11","section":"base"})
    }
    fn with(mut row: Value, key: &str, value: Value) -> Value {
        row[key] = value;
        row
    }
    fn level(health: &Value, name: &str) -> (String, Vec<String>) {
        let p = health["packages"].as_array().unwrap().iter().find(|p| p["name"] == name).unwrap();
        (p["level"].as_str().unwrap().into(), p["versions"][0]["reasons"].as_array().unwrap().iter().map(|r| r["key"].as_str().unwrap().into()).collect())
    }
    fn one(rows: &[Value], name: &str) -> (String, Vec<String>) {
        level(&Depot::read(rows).unwrap().health(None, None), name)
    }

    #[test]
    fn versions_comparees_comme_l_agent() {
        for (small, big) in [("1.2-3", "1.2-4"), ("1.2-9", "1.2-10"), ("1.9", "1.10"), ("1.2.3.4-9", "1.2.3.5-0"), ("9.0-1", "10.0-0"), ("1.2", "1.2-1"), ("2.0.0.1", "2.0.1"), ("20231231", "20240101")] {
            assert!(v(small).unwrap() < v(big).unwrap(), "{small} {big}");
        }
        for (a, b) in [("1.2", "1.2.0.0-0"), ("1.2-03", "1.2-3"), (" 1.2 ", "1.2"), ("1.2.3.4.5", "1.2.3.4.9"), ("01.2", "1.2")] {
            assert_eq!(v(a), v(b), "{a} {b}");
            assert!(v(a).is_some());
        }
        for bad in ["", "-1", "1.", "1..2", "v1.2", "1.2-", "1.2-3b", "1.2-3-4", "1.2-1.0", "1,2", "1.2.3.4.x", "1234567890123456789"] {
            assert_eq!(v(bad), None, "{bad}");
        }
    }
    #[test]
    fn conditions_lues_ou_declarees_illisibles() {
        let holds = |term: &str, version: &str| Term::read(term).holds(v(version));
        for (term, version, want) in [
            ("demo", "1.0", true), ("demo(>=1.2)", "1.2-0", true), ("demo(>=1.2)", "1.1-9", false), ("demo( >= 1.2-3 )", "1.2-3", true), ("demo(>1.2)", "1.2", false), ("demo(>1.2)", "1.2-1", true),
            ("demo(<2)", "1.9-9", true), ("demo(<2)", "2", false), ("demo(<=2-1)", "2-1", true), ("demo(<=2-1)", "2-2", false), ("demo(==1.2-3)", "1.2-3", true), ("demo(= 1.2)", "1.2.0-0", true),
            // Sans numéro de préparation, « = 1.2 » ne couvre pas « 1.2-5 ».
            ("demo(=1.2)", "1.2-5", false),
        ] {
            assert_eq!(holds(term, version), Some(want), "{term} {version}");
        }
        for unread in ["demo(1.2)", "demo(>=)", "demo(>=1.2", "demo(~1.2)", "demo(>=1.x)", "dé mo", "", "(>=1)", "demo(=>1)"] {
            assert_eq!(Term::read(unread).test, Test::Unread, "{unread}");
            assert_eq!(holds(unread, "1.0"), None);
        }
        assert_eq!(holds("demo(>=1)", "inconnue"), None);
        assert_eq!(holds("demo", "inconnue"), Some(true));
        assert_eq!((Term::read("Demo (>=1)").spaced, Term::read("demo(>=1)").spaced, Term::read("demo ").spaced), (true, false, false));
        assert_eq!(Term::read("Demo (>=1)").name, "demo");
    }
    #[test]
    fn chaque_cause_donne_son_etat() {
        let base = [pack("base", "2.0-1", ""), pack("base", "1.0-1", "")];
        let look = |row: Value| { let mut rows = base.to_vec(); rows.push(row); one(&rows, "outil") };
        let ready = ("ready".to_string(), vec![]);
        for depends in ["", "base", "base(>=1.5)", "base(<2)", "base(=1.0-1)", "BASE"] {
            assert_eq!(look(pack("outil", "1.0-1", depends)), ready, "{depends}");
        }
        let gives = |row: Value, state: &str, key: &str| assert_eq!(look(row.clone()), (state.to_string(), vec![key.to_string()]), "{row}");
        gives(pack("outil", "1.0-1", "absent"), "blocked", "missing");
        gives(pack("outil", "1.0-1", "base(>=3)"), "blocked", "older");
        gives(pack("outil", "1.0-1", "base(=2.0)"), "blocked", "older");
        gives(pack("outil", "1.0-1", "base(environ 2)"), "check", "condition");
        gives(pack("outil", "1.0-1", "base (>=2)"), "check", "spaced");
        gives(pack("outil", "latest", ""), "check", "version");
        gives(with(pack("outil", "1.0-1", ""), "maturity", json!("dev")), "check", "maturity");
        gives(with(pack("outil", "1.0-1", ""), "depends", json!([1])), "check", "unread");
        gives(with(pack("outil", "1.0-1", ""), "conflicts", json!("a\u{202e}b")), "check", "unread");
        gives(with(pack("outil", "1.0-1", "base"), "conflicts", json!("base")), "blocked", "conflict");
        gives(with(with(pack("outil", "1.0-1", ""), "signer", json!(null)), "signer_fingerprint", json!("")), "check", "unsigned");
        assert_eq!(look(with(pack("outil", "1.0-1", "base"), "conflicts", json!("base(<2)"))), ready);
        assert_eq!(look(with(pack("outil", "1.0-1", ""), "depends", json!(["base(>=2)", "base"]))), ready);
        assert_eq!(look(with(pack("outil", "1.0-1", ""), "maturity", json!(null))), ready);
        // Plusieurs causes restent toutes visibles, la plus grave donne l’état.
        assert_eq!(look(with(pack("outil", "1.0-1", "absent, base(>=3)"), "maturity", json!("BETA"))), ("blocked".into(), vec!["maturity".into(), "missing".into(), "older".into()]));
    }
    #[test]
    fn un_catalogue_reduit_aux_dernieres_versions_ne_bloque_pas_a_tort() {
        // Une seule version par paquet : une ancienne peut exister sans être rendue.
        let rows = [pack("base", "2.0-1", ""), pack("outil", "1.0-1", "base(<2)"), pack("autre", "1.0-1", "base(>=3)")];
        assert_eq!(one(&rows, "outil"), ("check".into(), vec!["unsure".into()]));
        assert_eq!(one(&rows, "autre"), ("blocked".into(), vec!["older".into()]));
        let unread = [pack("base", "bêta", ""), pack("base", "1.0", ""), pack("outil", "1.0-1", "base(>=3)")];
        assert_eq!(one(&unread, "outil"), ("check".into(), vec!["unsure".into()]));
    }
    #[test]
    fn architecture_et_langue_choisissent_la_bonne_variante() {
        let arch = |name: &str, version: &str, depends: &str, a: Value| with(pack(name, version, depends), "architecture", a);
        let rows = [arch("base", "2.0-1", "", json!("x86")), arch("base", "1.0-1", "", json!("x64,arm64")), arch("outil", "1.0-1", "base", json!(["x64"])), arch("vieux", "1.0-1", "base(>=2)", json!("x64"))];
        let depot = Depot::read(&rows).unwrap();
        assert_eq!(depot.basket(&["outil".into()], None)[0]["adds"], json!([{"name":"base","version":"1.0-1"}]));
        assert_eq!(one(&rows, "vieux"), ("check".into(), vec!["architecture".into()]));
        let locale = [with(pack("base", "1.0-1", ""), "locale", json!("fr")), with(pack("outil", "1.0-1", "base"), "locale", json!("en"))];
        assert_eq!(one(&locale, "outil"), ("check".into(), vec!["architecture".into()]));
    }
    #[test]
    fn un_blocage_remonte_la_chaine_et_une_boucle_se_termine() {
        let rows = [pack("a", "1", "b"), pack("b", "1", "c"), pack("c", "1", "absent"), pack("d", "1", "e"), pack("e", "1", "d"), pack("f", "1", "f")];
        let health = Depot::read(&rows).unwrap().health(None, None);
        assert_eq!(["a", "b", "c", "d", "e", "f"].map(|n| level(&health, n)), [
            ("blocked".into(), vec!["through".into()]), ("blocked".into(), vec!["through".into()]), ("blocked".into(), vec!["missing".into()]),
            ("ready".into(), vec![]), ("ready".into(), vec![]), ("ready".into(), vec![])]);
        assert_eq!(health["counts"], json!({"ready":3,"check":0,"blocked":3}));
        // Conflit entre deux dépendances indirectes.
        let rows = [pack("a", "1", "b,c"), with(pack("b", "1", ""), "conflicts", json!("d")), pack("c", "1", "d"), pack("d", "1", "")];
        assert_eq!(one(&rows, "a"), ("blocked".into(), vec!["conflict".into()]));
        assert_eq!(one(&rows, "c").0, "ready");
    }
    #[test]
    fn signataires_postes_et_paquets_disparus() {
        let rows = [pack("a", "2.0", "b"), pack("a", "1.0", ""), with(pack("b", "1.0", ""), "signer_fingerprint", json!("bb22"))];
        let depot = Depot::read(&rows).unwrap();
        let approved = HashSet::from(["aa11".to_string()]);
        let seen = [json!({"name":"A","version":"1.0","hosts":7}), json!({"name":"vieux","version":"1","hosts":2}), json!({"name":"vieux","version":"2","hosts":3})];
        let health = depot.health(Some(&approved), Some(&seen));
        assert_eq!((level(&health, "a").0, level(&health, "b")), ("ready".into(), ("check".into(), vec!["signer".into()])));
        assert_eq!((&health["packages"][0]["versions"][0]["hosts"], &health["packages"][0]["versions"][1]["hosts"]), (&json!(0), &json!(7)));
        assert_eq!(health["gone"], json!([{"name":"vieux","hosts":5}]));
        assert_eq!(health["packages"][1]["dependents"], json!([{"name":"a","needs":"b"}]));
        assert_eq!((&health["allVersions"], &depot.health(None, None)["packages"][0]["versions"][0]["hosts"]), (&json!(true), &json!(null)));
        let empty = Depot::read(&[json!({"section":"host","package":"poste"}), json!({"package":"nom invalide"}), json!(null)]).unwrap().health(None, Some(&[]));
        assert_eq!((&empty["packages"], &empty["gone"]), (&json!([]), &json!([])));
        assert!(Depot::read(&vec![json!(null); LIMIT + 1]).is_err());
    }
    #[test]
    fn panier_annonce_les_ajouts_et_refuse_les_conflits() {
        let rows = [pack("a", "1", "b"), pack("b", "1", "c"), pack("c", "1", ""), with(pack("x", "1", ""), "conflicts", json!("c")), pack("y", "1", "")];
        let depot = Depot::read(&rows).unwrap();
        let ask = |names: &[&str]| depot.basket(&names.iter().map(|s| s.to_string()).collect::<Vec<_>>(), None);
        assert_eq!(ask(&["A"]), [json!({"name":"A","version":"1","level":"ready","reasons":[],"adds":[{"name":"b","version":"1"},{"name":"c","version":"1"}]})]);
        assert_eq!(ask(&["a", "b"])[0]["adds"], json!([{"name":"c","version":"1"}]));
        let both = ask(&["a", "x", "y"]);
        assert_eq!([&both[0]["level"], &both[1]["level"], &both[2]["level"]], ["blocked", "blocked", "ready"]);
        assert_eq!(both[0]["reasons"][0]["text"], "x refuse c dans le même envoi.");
        assert_eq!(ask(&["zz"])[0]["reasons"][0]["key"], "absent");
        assert_eq!(ask(&["x"])[0]["level"], "ready");
    }
    #[test]
    fn publication_comparee_et_dependants_prevenus() {
        let depot = Depot::read(&[pack("a", "2.0-1", ""), pack("a", "1.0-1", ""), pack("b", "1", "a(<3)"), pack("c", "1", "a(>=1)"), pack("d", "1", "a(<2)"), pack("e", "bêta", "")]).unwrap();
        for (version, state) in [("2.0-2", "newer"), ("2.0-1", "same"), ("2.0.0-1", "same"), ("1.5", "older"), ("x", "unknown")] {
            assert_eq!(depot.publish("A", version)["state"], state, "{version}");
        }
        assert_eq!(depot.publish("a", "3.0"), json!({"state":"newer","published":"2.0-1","broken":[{"name":"b","needs":"a(<3)"}]}));
        assert_eq!((depot.publish("a", "2.5")["broken"].clone(), depot.publish("a", "1.0")["broken"].clone()), (json!([]), json!([])));
        assert_eq!((&depot.publish("nouveau", "1")["state"], &depot.publish("e", "1")["state"]), (&json!("first"), &json!("unknown")));
    }
    #[test]
    fn trois_mille_paquets_en_chaine() {
        let rows: Vec<_> = (0..3000).map(|i| pack(&format!("p{i}"), "1.0-1", &if i % 10 == 0 { String::new() } else { format!("p{}", i - 1) })).collect();
        let health = Depot::read(&rows).unwrap().health(None, None);
        assert_eq!(health["counts"], json!({"ready":3000,"check":0,"blocked":0}));
    }
}
