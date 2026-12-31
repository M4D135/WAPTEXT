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
/// Empreinte entière, sans séparateur ni casse.
pub(crate) fn print(raw: &str) -> String {
    raw.trim().replace([':', ' '], "").to_ascii_lowercase()
}
fn prod(e: &Entry) -> bool {
    matches!(e.maturity.as_str(), "" | "PROD")
}
/// Dépendances écrites en texte ou en liste, réduites aux noms. `None` : illisibles.
pub(crate) fn needs(v: &Value) -> Option<Vec<String>> {
    items(v).map(|l| l.iter().map(|t| Term::read(t).name).collect())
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
            fingerprint: print(&one(&["signer_fingerprint"]).unwrap_or_default()),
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

    fn shown(&self, i: usize, judged: &[Reason], hosts: Option<u64>) -> Value {
        let e = &self.entries[i];
        json!({"version":e.version,"architecture":e.architecture.join(", "),"locale":e.locale.join(", "),"maturity":e.maturity,"signer":e.signer,
            "fingerprint":e.fingerprint,"depends":e.depends.iter().map(|t|&t.text).collect::<Vec<_>>(),"conflicts":e.conflicts.iter().map(|t|&t.text).collect::<Vec<_>>(),
            "level":worst(judged).code(),"reasons":told(judged),"hosts":hosts})
    }
    /// Versions de référence : la plus récente en production pour chaque architecture. Sans
    /// version de production, la plus récente tout court.
    fn goals(&self, list: &[usize]) -> Vec<Version> {
        let only = list.iter().any(|&i| prod(&self.entries[i]));
        let mut best: HashMap<&[String], Version> = HashMap::new();
        for e in list.iter().map(|&i| &self.entries[i]).filter(|e| !only || prod(e)) {
            if let Some(v) = e.parsed {
                best.entry(&e.architecture).and_modify(|b| *b = v.max(*b)).or_insert(v);
            }
        }
        let mut out: Vec<_> = best.into_values().collect();
        out.sort_unstable();
        out
    }
    /// Fiche d’un paquet. `rows` : `[{uuid,version,status}]` lu sur les postes. `before` : ce que
    /// ce PC a vu avant ses propres envois. `whole` : la liste des postes est complète.
    pub(crate) fn card(&self, name: &str, approved: Option<&HashSet<String>>, rows: &[Value], whole: bool) -> Value {
        let key = name.to_ascii_lowercase();
        let judged = self.judged(approved);
        let list = self.names.get(&key).map(Vec::as_slice).unwrap_or_default();
        let goals = self.goals(list);
        let text = |v: &Value| v.as_str().unwrap_or("").trim().to_owned();
        let (mut used, mut stray) = (HashMap::<String, u64>::new(), BTreeMap::<String, u64>::new());
        let mut counts = BTreeMap::from([("current", 0u64), ("late", 0), ("error", 0), ("newer", 0), ("unknown", 0)]);
        let told_rows: Vec<_> = rows.iter().map(|row| {
            let version = text(&row["version"]);
            let state = match standing(&text(&row["status"])) {
                Standing::Error => "error",
                Standing::Moving => "unknown",
                Standing::Set => match (Version::read(&version), goals.last()) {
                    (Some(v), Some(&top)) if v > top => "newer",
                    (Some(v), Some(&top)) if v == top => "current",
                    // Plus récente pour une architecture, dépassée pour une autre : on ne tranche pas.
                    (Some(v), Some(_)) if goals.contains(&v) => "unknown",
                    (Some(_), Some(_)) => "late",
                    _ => "unknown",
                },
            };
            *counts.entry(state).or_default() += 1;
            let known = list.iter().any(|&i| self.entries[i].version.eq_ignore_ascii_case(&version));
            *if known { used.entry(version.to_ascii_lowercase()).or_default() } else { stray.entry(version.clone()).or_default() } += 1;
            json!({"uuid":row["uuid"],"name":row["name"],"version":version,"status":row["status"],"state":state})
        }).collect();
        let versions: Vec<_> = list.iter().map(|&i| {
            // Une liste incomplète ne permet pas d’écrire zéro.
            let seen = used.get(&self.entries[i].version.to_ascii_lowercase()).copied();
            self.shown(i, &judged[i], if whole { Some(seen.unwrap_or(0)) } else { seen })
        }).collect();
        let dependents = self.dependents(&key);
        let depends: Vec<_> = list.first().map(|&i| self.entries[i].depends.iter().map(|t| {
            let (state, version) = match self.find(t, Some(i)) {
                Find::Got(d) => ("ready", self.entries[d].version.as_str()),
                Find::NoPackage => ("missing", ""),
                Find::NoVersion(d) => ("older", self.entries[d].version.as_str()),
                Find::Unsure => ("check", ""),
            };
            json!({"name":t.name,"needs":t.text,"state":state,"version":version})
        }).collect()).unwrap_or_default();
        let newest = list.iter().find(|&&i| prod(&self.entries[i])).or(list.first()).map(|&i| self.entries[i].version.as_str()).unwrap_or("");
        let other = list.first().map(|&i| &self.entries[i]).filter(|e| e.version != newest && !prod(e));
        let names = |l: &[(usize, &Term)]| l.iter().map(|(i, _)| self.entries[*i].name.as_str()).collect::<Vec<_>>().join(", ");
        // Une borne haute casse dès qu’une version plus récente paraît.
        let top = goals.last().copied();
        let capped: Vec<_> = dependents.iter().filter(|(_, t)| matches!(t.test, Test::Against("<" | "<=" | "=" | "==", v) if top.is_some_and(|top| v >= top && (t.test != Test::Against("<", v) || v > top)))).copied().collect();
        let (late, held) = (counts["late"], rows.len() as u64);
        let mut update = vec![];
        if !newest.is_empty() {
            update.push(if late > 0 { format!("{} en retard {} la version {newest} à la prochaine mise à niveau.", hosts(late), if late < 2 { "recevrait" } else { "recevraient" }) }
                else if whole {
                    // Un poste en erreur ou sans version lue n’est pas « à jour ».
                    let doubt: Vec<_> = [("error", "en erreur"), ("unknown", "d’état inconnu")].iter().filter(|(k, _)| counts[k] > 0).map(|(k, t)| format!("{} {t}", hosts(counts[k]))).collect();
                    if doubt.is_empty() { "Aucun poste en retard sur la version de référence.".into() }
                    else { format!("Aucun poste vu en retard, mais {} : leur besoin reste à vérifier.", doubt.join(" et ")) }
                } else { "Nombre de postes en retard inconnu : la liste des postes est incomplète.".into() });
            update.push(if capped.is_empty() { "Aucune dépendance déclarée ne limite une version plus récente.".into() }
                else { format!("Une version plus récente que {newest} peut sortir des limites de : {}.", capped.iter().map(|(i, t)| format!("{} ({})", self.entries[*i].name, t.text)).collect::<Vec<_>>().join(", ")) });
        }
        let mut removal = vec![];
        if dependents.is_empty() {
            removal.push("Aucun paquet du dépôt ne déclare en dépendre.".into());
        } else {
            removal.push(format!("Retiré du dépôt, il bloquerait : {}.", names(&dependents)));
            removal.push("Désinstallé d’un poste, il entraîne les paquets installés qui en dépendent : l’agent WAPT les retire aussi.".into());
        }
        if held > 0 {
            removal.push(format!("Retiré du dépôt, il resterait sur {}{} sans pouvoir y être réinstallé.", if whole { "" } else { "au moins " }, hosts(held)));
        } else if !whole {
            removal.push("Nombre de postes concernés inconnu : la liste des postes est incomplète.".into());
        }
        json!({"name":list.first().map_or(name, |&i| self.entries[i].name.as_str()),"known":!list.is_empty(),"newest":newest,
            "other":other.map(|e| json!({"version":e.version,"maturity":e.maturity})),"versions":versions,"whole":whole,"rows":told_rows,"counts":counts,
            "stray":stray.into_iter().map(|(v, n)| json!({"version":v,"hosts":n})).collect::<Vec<_>>(),"depends":depends,
            "dependents":dependents.iter().map(|(i, t)| json!({"name":self.entries[*i].name,"needs":t.text})).collect::<Vec<_>>(),
            "level":list.first().map(|&i| worst(&judged[i]).code()),"update":update,"removal":removal})
    }

    /// Le pas qui ramène un poste à la version vue avant l’envoi, ou la raison de ne rien proposer.
    /// `before` : `None` si rien n’a été vu, vide si le paquet était absent.
    pub(crate) fn back(&self, name: &str, before: Option<&str>, now: &Now) -> (Step, String) {
        let refuse = |why: String| (Step::Refused, why);
        let Some(before) = before else { return refuse("La version d’avant l’envoi n’a pas été vue.".into()) };
        let current = match now {
            Now::Unknown(why) => return refuse((*why).into()),
            Now::Absent => None,
            Now::At(v) => Some(*v),
        };
        if before.is_empty() {
            return match current {
                None => (Step::Nothing, "Absent, comme avant l’envoi.".into()),
                Some(_) => (Step::Remove, "Le paquet était absent avant l’envoi.".into()),
            };
        }
        if current.is_some_and(|v| v.eq_ignore_ascii_case(before)) {
            return (Step::Nothing, "La version d’avant est en place.".into());
        }
        let Some(old) = Version::read(before) else { return refuse(format!("Version d’avant non comparable : {before}.")) };
        if let Some(v) = current {
            match Version::read(v) {
                None => return refuse(format!("Version actuelle non comparable : {v}.")),
                Some(v) if v < old => return refuse(format!("La version d’avant, {before}, est plus récente que l’actuelle.")),
                _ => (),
            }
        }
        let list = self.names.get(&name.to_ascii_lowercase()).map(Vec::as_slice).unwrap_or_default();
        let same: Vec<_> = list.iter().copied().filter(|&i| self.entries[i].parsed == Some(old)).collect();
        if same.is_empty() {
            return refuse(format!("La version {before} n’est plus au dépôt."));
        }
        // L’agent prend toujours la plus récente : tant qu’elle est au dépôt, le retour ne tient pas.
        let (above, beside) = self.above(list, &same, old);
        if let Some(i) = above {
            return refuse(format!("La version {} est encore au dépôt. WAPT installe toujours la plus récente : retirez-la du dépôt, puis relisez cette fiche.", self.entries[i].version));
        }
        if let Some(why) = same.iter().flat_map(|&i| self.own(i, None)).find(|r| r.level == Level::Blocked) {
            return refuse(format!("La version {before} ne pourrait pas s’installer. {}", why.text));
        }
        let note = beside.map_or(String::new(), |i| {
            let e = &self.entries[i];
            format!(" La version {}, de maturité {}, est aussi au dépôt : un poste réglé pour cette maturité la recevrait.", e.version, e.maturity)
        });
        match current {
            Some(_) => (Step::Remove, format!("Désinstaller, puis réinstaller la version {before}.{note}")),
            None => (Step::Install, format!("Réinstaller la version {before}, la plus récente au dépôt.{note}")),
        }
    }
    /// Une version plus récente que tout poste recevrait, puis une autre réservée à certaines maturités.
    /// La maturité de la version d’avant était acceptée par le poste : elle compte comme la production.
    fn above(&self, list: &[usize], same: &[usize], old: Version) -> (Option<usize>, Option<usize>) {
        let newer: Vec<_> = list.iter().copied()
            .filter(|&i| self.entries[i].parsed.is_none_or(|v| v > old) && same.iter().any(|&s| self.entries[s].fits(&self.entries[i])))
            .collect();
        let taken = |i: &usize| prod(&self.entries[*i]) || same.iter().any(|&s| self.entries[s].maturity.eq_ignore_ascii_case(&self.entries[*i].maturity));
        (newer.iter().copied().find(taken), newer.iter().copied().find(|i| !taken(i)))
    }
    /// Ce que demande cette version d’un paquet, d’après le dépôt. `None` : il ne la connaît pas.
    pub(crate) fn demands(&self, name: &str, version: &str) -> Option<Vec<String>> {
        let list = self.names.get(&name.to_ascii_lowercase())?;
        let e = list.iter().map(|&i| &self.entries[i]).find(|e| e.version.eq_ignore_ascii_case(version))?;
        e.complete.then(|| e.depends.iter().map(|t| t.name.clone()).collect())
    }

    /// Vue du dépôt. `installed` : `[{name,version,hosts}]` relevé sur les postes, s’il a été lu.
    pub(crate) fn health(&self, approved: Option<&HashSet<String>>, installed: Option<&[Value]>) -> Value {
        let judged = self.judged(approved);
        let text = |v: &Value| v.as_str().unwrap_or("").trim().to_ascii_lowercase();
        let used: HashMap<(String, String), u64> = installed.unwrap_or_default().iter().fold(HashMap::new(), |mut m, r| {
            *m.entry((text(&r["name"]), text(&r["version"]))).or_default() += r["hosts"].as_u64().unwrap_or(0);
            m
        });
        // Un signataire se reconnaît à son empreinte. Sans elle, son nom ne prouve rien.
        let mut signers: BTreeMap<(&str, &str), HashSet<&str>> = BTreeMap::new();
        for e in self.entries.iter().filter(|e| !e.signer.is_empty() || !e.fingerprint.is_empty()) {
            signers.entry((&e.signer, &e.fingerprint)).or_default().insert(&e.key);
        }
        let mut counts = [0usize; 3];
        let mut packages = BTreeMap::new();
        for (key, list) in &self.names {
            let level = worst(&judged[list[0]]);
            counts[level as usize] += 1;
            let versions: Vec<_> = list.iter().map(|&i| {
                let hosts = installed.map(|_| used.get(&(key.clone(), self.entries[i].version.to_ascii_lowercase())).copied().unwrap_or(0));
                self.shown(i, &judged[i], hosts)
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
            "signers":signers.into_iter().map(|((name, print), packages)|json!({"signer":name,"fingerprint":print,"packages":packages.len(),
                "approved":approved.filter(|_|!print.is_empty()).map(|a|a.contains(print))})).collect::<Vec<_>>(),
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

fn hosts(n: u64) -> String {
    format!("{} poste{}", crate::queries::grouped(n as usize), if n < 2 { "" } else { "s" })
}
#[derive(PartialEq)]
pub(crate) enum Standing {
    Set,
    Error,
    /// En cours, en attente, ou état absent : la version affichée ne prouve rien.
    Moving,
}
pub(crate) fn standing(status: &str) -> Standing {
    match status.trim().to_ascii_uppercase().as_str() {
        "OK" | "WARNING" => Standing::Set,
        "ERROR" => Standing::Error,
        _ => Standing::Moving,
    }
}
/// Ce que WAPT dit du paquet sur un poste.
pub(crate) enum Now<'a> {
    Unknown(&'static str),
    Absent,
    At(&'a str),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Step {
    Nothing,
    Remove,
    Install,
    Refused,
}
impl Step {
    pub(crate) fn code(self) -> &'static str {
        ["none", "remove", "install", "refused"][self as usize]
    }
}
/// Phrase de comparaison avant publication, pour la fenêtre Windows et pour l’atelier.
pub(crate) fn compared(check: &Value, name: &str, version: &str) -> String {
    let published = check["published"].as_str().unwrap_or("");
    let broken = check["broken"].as_array().map(Vec::as_slice).unwrap_or_default();
    let mut text = match check["state"].as_str().unwrap_or("") {
        "first" => format!("{name} n’est pas encore au dépôt. Version de l’archive : {version}."),
        "newer" => format!("Version supérieure : {version} dans l’archive, {published} au dépôt."),
        "same" => format!("Version égale : {version} est déjà au dépôt. Augmentez le numéro si le contenu a changé."),
        "older" => format!("Version inférieure : {version} dans l’archive, {published} au dépôt. Les postes garderont {published}."),
        _ => format!("Versions non comparables : {version} dans l’archive, {published} au dépôt."),
    };
    if !broken.is_empty() {
        let list = broken.iter().map(|b| format!("{} ({})", b["name"].as_str().unwrap_or(""), b["needs"].as_str().unwrap_or(""))).collect::<Vec<_>>();
        text += &format!(" Elle sort des limites de : {}.", list.join(", "));
    }
    text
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

    fn row(n: usize, version: &str, status: &str) -> Value {
        json!({"uuid":format!("00000000-0000-4000-8000-{n:012}"),"name":format!("P{n}"),"version":version,"status":status})
    }
    #[test]
    fn la_fiche_compte_les_postes_par_etat_et_par_version() {
        let rows = [pack("outil", "1.0", ""), pack("outil", "2.0", "socle(>=1)"), with(pack("outil", "3.0", ""), "maturity", json!("DEV")),
            pack("socle", "1.0", ""), pack("suite", "1.0", "outil(<=2.0)"), pack("autre", "1.0", "outil")];
        let depot = Depot::read(&rows).unwrap();
        let held = [row(1, "2.0", "OK"), row(2, "1.0", "WARNING"), row(3, "1.0", "ERROR"), row(4, "3.0", "OK"), row(5, "", "OK"), row(6, "2.0", "RUNNING"), row(7, "0.9", "OK")];
        let c = depot.card("OUTIL", None, &held, true);
        assert_eq!(c["counts"], json!({"current":1,"late":2,"error":1,"newer":1,"unknown":2}));
        assert_eq!(c["newest"], "2.0");
        assert_eq!(c["other"], json!({"version":"3.0","maturity":"DEV"}));
        let per: Vec<_> = c["versions"].as_array().unwrap().iter().map(|v| (v["version"].as_str().unwrap(), v["hosts"].as_u64().unwrap())).collect();
        assert_eq!(per, [("3.0", 1), ("2.0", 2), ("1.0", 2)]);
        // Une version absente n’est pas zéro : elle reste à part, comme celle qui a quitté le dépôt.
        assert_eq!(c["stray"], json!([{"version":"","hosts":1},{"version":"0.9","hosts":1}]));
        assert_eq!(c["dependents"].as_array().unwrap().len(), 2);
        let text = c.to_string();
        assert!(text.contains("2 postes en retard recevraient la version 2.0") && text.contains("limites de : suite (outil(<=2.0))"), "{text}");
        assert!(text.contains("il bloquerait : autre, suite") && text.contains("resterait sur 7 postes"), "{text}");
        // Une liste incomplète n’écrit aucun zéro.
        let c = depot.card("outil", None, &held[..1], false);
        assert_eq!(c["versions"][2]["hosts"], Value::Null);
        assert!(c["update"][0].as_str().unwrap().contains("inconnu"));
        assert!(c["removal"].to_string().contains("au moins 1 poste"));
        assert!(depot.card("outil", None, &[], false)["removal"].to_string().contains("concernés inconnu"));
        // Aucun retard vu, mais une erreur et un état inconnu : rien ne dit que tout va bien.
        let c = depot.card("outil", None, &[row(1, "2.0", "OK"), row(3, "1.0", "ERROR"), row(5, "", "OK")], true);
        assert!(c["update"][0].as_str().unwrap().contains("1 poste en erreur et 1 poste d’état inconnu"));
        let c = depot.card("inconnu", None, &[], true);
        assert_eq!((&c["known"], &c["level"]), (&json!(false), &Value::Null));
    }
    #[test]
    fn deux_architectures_ne_font_pas_un_faux_retard() {
        let old = with(pack("outil", "2.0", ""), "architecture", json!("x86"));
        let new = with(pack("outil", "3.0", ""), "architecture", json!("x64"));
        let c = Depot::read(&[old, new]).unwrap().card("outil", None, &[row(1, "2.0", "OK"), row(2, "3.0", "OK"), row(3, "1.0", "OK")], true);
        assert_eq!(c["counts"], json!({"current":1,"late":1,"error":0,"newer":0,"unknown":1}));
    }
    #[test]
    fn la_fiche_compte_deux_mille_huit_cent_quarante_quatre_postes() {
        let repo = Depot::read(&["1.0", "2.0", "3.0"].map(|v| pack("outil", v, ""))).unwrap();
        let rows: Vec<_> = (0..2844).map(|i| match i {
            0..1500 => row(i, "3.0", "OK"),
            1500..2500 => row(i, "2.0", "OK"),
            2500..2780 => row(i, "1.0", "OK"),
            _ => row(i, "1.0", "ERROR"),
        }).collect();
        let c = repo.card("outil", None, &rows, true);
        assert_eq!(c["counts"], json!({"current":1500,"late":1280,"error":64,"newer":0,"unknown":0}));
        assert_eq!([0, 1, 2].map(|i| c["versions"][i]["hosts"].clone()), [json!(1500), json!(1000), json!(344)]);
        // Une version sans poste dans une liste incomplète reste inconnue.
        assert!(repo.card("outil", None, &[], false)["versions"][0]["hosts"].is_null());
    }
    #[test]
    fn le_retour_n_est_propose_que_s_il_tient() {
        let one = Depot::read(&[pack("outil", "1.0", "")]).unwrap();
        let two = Depot::read(&[pack("outil", "1.0", ""), pack("outil", "2.0", "")]).unwrap();
        let step = |d: &Depot, before, now| d.back("outil", before, &now).0;
        assert_eq!(step(&one, Some("1.0"), Now::At("2.0")), Step::Remove);
        assert_eq!(step(&one, Some("1.0"), Now::Absent), Step::Install);
        assert_eq!(step(&one, Some("1.0"), Now::At("1.0")), Step::Nothing);
        assert_eq!(step(&one, Some(""), Now::At("1.0")), Step::Remove);
        assert_eq!(step(&one, Some(""), Now::Absent), Step::Nothing);
        for (before, now, why) in [(None, Now::At("2.0"), "pas été vue"), (Some("1.0"), Now::Unknown("Motif."), "Motif."), (Some("0.5"), Now::At("2.0"), "plus au dépôt"),
            (Some("1.0"), Now::At("0.9"), "plus récente que l’actuelle"), (Some("a"), Now::At("2.0"), "non comparable"), (Some("1.0"), Now::At("?"), "non comparable")] {
            let (step, text) = one.back("outil", before, &now);
            assert!(step == Step::Refused && text.contains(why), "{text}");
        }
        // Tant que la version récente est au dépôt, WAPT la remettrait.
        let (step, text) = two.back("outil", Some("1.0"), &Now::At("2.0"));
        assert!(step == Step::Refused && text.contains("2.0 est encore au dépôt"), "{text}");
        // Une préproduction plus récente se dit sans bloquer, sauf si la version d’avant avait cette maturité.
        let mixed = |old: &str| {
            let rows = [with(pack("outil", "1.0", ""), "maturity", json!(old)), with(pack("outil", "2.0", ""), "maturity", json!("PREPROD"))];
            Depot::read(&rows).unwrap().back("outil", Some("1.0"), &Now::Absent)
        };
        let (step, text) = mixed("PROD");
        assert!(step == Step::Install && text.contains("2.0, de maturité PREPROD, est aussi au dépôt"), "{text}");
        assert_eq!(mixed("PREPROD").0, Step::Refused);
        let broken = Depot::read(&[pack("outil", "1.0", "absent")]).unwrap();
        assert!(broken.back("outil", Some("1.0"), &Now::Absent).1.contains("ne pourrait pas s’installer"));
    }
    #[test]
    fn signataires_compares_par_empreinte_entiere() {
        let print = "AB".repeat(32);
        let signed = |n: &str, p: &str| with(with(pack(n, "1.0", ""), "signer", json!("Atelier")), "signer_fingerprint", json!(p));
        let depot = Depot::read(&[signed("a", &print), signed("b", &"cd".repeat(32)), signed("c", "")]).unwrap();
        let approved = HashSet::from([super::print(&print)]);
        let list = depot.health(Some(&approved), None)["signers"].clone();
        assert_eq!(list.as_array().unwrap().iter().map(|s| s["approved"].clone()).collect::<Vec<_>>(), [Value::Null, json!(true), json!(false)]);
        // Liste non lue : aucun jugement.
        assert!(depot.health(None, None)["signers"].as_array().unwrap().iter().all(|s| s["approved"].is_null()));
    }
    #[test]
    fn la_comparaison_avant_publication_se_lit_en_une_phrase() {
        let depot = Depot::read(&[pack("outil", "1.5", ""), pack("suite", "1.0", "outil(<2)")]).unwrap();
        for (version, word) in [("2.0", "supérieure"), ("1.5", "égale"), ("1.0", "inférieure"), ("x", "non comparables")] {
            assert!(compared(&depot.publish("outil", version), "outil", version).contains(word));
        }
        assert!(compared(&depot.publish("outil", "2.0"), "outil", "2.0").contains("limites de : suite"));
        assert!(compared(&depot.publish("neuf", "1.0"), "neuf", "1.0").contains("pas encore au dépôt"));
    }
}
