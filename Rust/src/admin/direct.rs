//! Reçus des envois directs, hors campagne. Le reçu est écrit avant la première
//! émission, puis avance d’un poste juste avant chaque envoi. Après une coupure,
//! les postes peut-être atteints sont donc connus et les autres restent libres.
//! Seuls un non-envoi certain ou une relecture conforme lèvent un poste. Rien
//! n’est renvoyé ici. Ni nom de poste, ni UUID, ni serveur, ni compte en clair.
use super::campaign::{field, holder};
use crate::prefs::{sealed, Change, Sealed, Stored, SEALED_MAX};
use crate::queries::{identity, Queries};
use crate::{clock, deploy, string};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use ring::digest::{digest, SHA256};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::time::Duration;

/// Au-delà, le reçu est signalé comme périmé. Il bloque toujours : seule une
/// demande explicite le retire.
const LIFE: u64 = 7 * 24 * 3600 * 1_000_000_000;
const MARK: usize = 12;
const NAMES: usize = 5;
const NOTHING: &str = "Rien n’a été envoyé.";
const ERROR: &str = "Les reçus d’envoi de ce profil Windows sont inaccessibles.";
const UNREADABLE: &str = "Les reçus d’envoi de ce profil Windows sont illisibles. Retirez-les dans Actions à distance avant un nouvel envoi. Rien n’a été envoyé.";
const FULL: &str = "Trop de postes attendent une relecture. Relisez les états ou réduisez la sélection. Rien n’a été envoyé.";
const STOPPED: &str = "Lecture interrompue.";
const CHANGED: &str = "Ces reçus ont changé. Relisez les états avant de les retirer.";

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    /// Heure de l’envoi en nanosecondes. Elle sert aussi d’identifiant.
    t: u64,
    /// Dernière relecture demandée, 0 si aucune.
    r: u64,
    /// Cette relecture est restée sans réponse de WAPT.
    mute: bool,
    owner: String,
    op: String,
    package: String,
    total: usize,
    /// Marques des postes peut-être atteints.
    sent: String,
    /// Marques des postes dont l’envoi n’a pas commencé.
    next: String,
    /// Toutes les réponses de WAPT sont revenues.
    done: bool,
}

fn mark(server: &str, user: &str, uuid: &str, scope: &str) -> String {
    let id = json!([
        server.to_lowercase(),
        user.to_lowercase(),
        identity::key(uuid),
        scope
    ]);
    URL_SAFE_NO_PAD.encode(&digest(&SHA256, id.to_string().as_bytes()).as_ref()[..MARK / 4 * 3])
}
fn marks(list: &str) -> impl Iterator<Item = &str> {
    (0..list.len() / MARK).map(move |i| &list[i * MARK..(i + 1) * MARK])
}
fn owner(server: &str, user: &str) -> String {
    mark(server, user, "", "")
}
/// Installer et désinstaller le même paquet se gênent. Un audit ou une demande
/// sur le poste entier ne bloque que la même demande.
fn scope(op: &str, package: &str) -> String {
    let package = package.to_ascii_lowercase();
    match op {
        "install" | "remove" => package,
        "auditPackage" => format!("*audit/{package}"),
        _ => format!("*{op}"),
    }
}
/// WAPT publie un état à relire pour ces trois demandes. Un audit ou une
/// actualisation acceptés n’en laissent aucun : leur reçu tombe à l’accord.
fn checkable(op: &str) -> bool {
    matches!(op, "install" | "remove" | "upgrade")
}

impl Receipt {
    fn valid(&self) -> bool {
        let list = |s: &str| {
            s.len() % MARK == 0
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        };
        !deploy::label(&self.op).is_empty()
            && (self.package.is_empty() || deploy::valid_package(&self.package))
            && self.owner.len() == MARK
            && list(&self.owner)
            && list(&self.sent)
            && list(&self.next)
    }
    fn live(&self) -> bool {
        !self.done && live::sending(self.t)
    }
    fn expired(&self, now: u64) -> bool {
        now.saturating_sub(self.t) >= LIFE
    }
    /// Une relecture ne dit rien d’un envoi encore en cours ailleurs.
    fn removable(&self, now: u64) -> bool {
        !self.live() && (self.expired(now) || self.r > self.t || !checkable(&self.op))
    }
}

fn open(stored: Stored) -> Result<Vec<Receipt>, String> {
    match stored {
        Stored::Empty => Ok(vec![]),
        Stored::Text(text) => serde_json::from_str::<Vec<Receipt>>(&text)
            .ok()
            .filter(|book| book.iter().all(Receipt::valid))
            .ok_or_else(|| UNREADABLE.into()),
        Stored::Unreadable => Err(UNREADABLE.into()),
    }
}
/// Lecture, décision et écriture sous le même verrou. `false` ne réécrit rien.
fn edit<T>(
    apply: impl FnOnce(&mut Vec<Receipt>, u64) -> Result<(bool, T), String>,
) -> Result<T, String> {
    let mut own = None;
    let result = sealed(Sealed::Sends, |stored| {
        (|| {
            let mut book = open(stored)?;
            let now = clock::utc().unix_timestamp_nanos() as u64;
            // Le programme s’est arrêté avant le premier envoi : non-envoi certain.
            book.retain(|r| r.done || !r.sent.is_empty() || r.live());
            let (changed, result) = apply(&mut book, now)?;
            if !changed {
                return Ok((Change::Keep, result));
            }
            if book.is_empty() {
                return Ok((Change::Erase, result));
            }
            let text = serde_json::to_string(&book).map_err(|_| ERROR)?;
            if text.len() > SEALED_MAX {
                return Err(FULL.into());
            }
            Ok((Change::Write(text), result))
        })()
        .map_err(|e: String| {
            own = Some(e.clone());
            e
        })
    });
    result.map_err(|_| own.unwrap_or_else(|| ERROR.into()))
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}
fn listed(names: &[&str], total: usize) -> String {
    let shown = names.iter().take(NAMES).copied().collect::<Vec<_>>();
    let rest = total.saturating_sub(shown.len());
    if shown.is_empty() {
        String::new()
    } else if rest == 0 {
        format!(" : {}", shown.join(", "))
    } else {
        format!(" : {} et {}", shown.join(", "), plural(rest, "autre", "autres"))
    }
}

/// Le plan préparé, réduit à ce que le reçu doit connaître.
struct Plan<'a> {
    op: &'a str,
    package: &'a str,
    uuids: Vec<&'a str>,
    names: Vec<&'a str>,
    marks: Vec<String>,
}
impl<'a> Plan<'a> {
    fn new(server: &str, user: &str, preview: &'a Value) -> Result<Self, String> {
        let (op, package) = (string(&preview["op"]), string(&preview["package"]));
        let targets = preview["targets"]
            .as_array()
            .filter(|t| !t.is_empty())
            .ok_or("Cibles manquantes.")?;
        let scope = scope(op, package);
        Ok(Self {
            op,
            package,
            uuids: targets.iter().map(|h| string(&h["uuid"])).collect(),
            names: targets.iter().map(|h| string(&h["name"])).collect(),
            marks: targets
                .iter()
                .map(|h| mark(server, user, string(&h["uuid"]), &scope))
                .collect(),
        })
    }
    /// Postes du plan déjà pris par un envoi du même compte, sans résultat confirmé.
    fn conflict(&self, book: &[Receipt], owner: &str) -> Option<Value> {
        let (mut waiting, mut live) = (HashSet::new(), HashSet::new());
        for r in book.iter().filter(|r| r.owner == owner) {
            if r.live() {
                live.extend(marks(&r.sent).chain(marks(&r.next)));
            } else {
                waiting.extend(marks(&r.sent));
            }
        }
        let hit = |set: &HashSet<&str>| {
            let found = self.marks.iter().enumerate();
            found.filter(|(_, m)| set.contains(m.as_str())).map(|(i, _)| i).collect::<Vec<_>>()
        };
        let running = hit(&live);
        let found = if running.is_empty() { hit(&waiting) } else { running.clone() };
        if found.is_empty() {
            return None;
        }
        let names = found.iter().map(|i| self.names[*i]).collect::<Vec<_>>();
        let what = if self.package.is_empty() {
            "La même demande"
        } else {
            "Un envoi du même paquet"
        };
        let posts = plural(names.len(), "poste", "postes") + &listed(&names, names.len());
        let message = if running.is_empty() {
            format!("{what} attend une relecture sur {posts}. Relisez les états avant de préparer un nouvel envoi. {NOTHING}")
        } else {
            format!("{what} est en cours dans une autre fenêtre WAPTEXT sur {posts}. Attendez la fin de cet envoi. {NOTHING}")
        };
        Some(json!({"blocked":true,"confirmed":false,"live":!running.is_empty(),
            "op":self.op,"package":self.package,"count":names.len(),"message":message,
            "uuids":found.iter().map(|i|self.uuids[*i]).collect::<Vec<_>>()}))
    }
}

/// Refus à présenter avant toute confirmation. `None` laisse préparer l’envoi.
pub(super) fn conflict(server: &str, user: &str, preview: &Value) -> Result<Option<Value>, String> {
    let plan = Plan::new(server, user, preview)?;
    edit(|book, _| Ok((false, plan.conflict(book, &owner(server, user)))))
        .map_err(refused)
}
fn refused(e: String) -> String {
    if e == ERROR {
        format!("{ERROR} {NOTHING}")
    } else {
        e
    }
}

/// Reçu de l’envoi en cours. Tant qu’il existe, les autres fenêtres savent que
/// le programme travaille. Sa disparition sans `finish` laisse le reçu en place.
pub(super) struct Track {
    id: u64,
    uuids: Vec<String>,
    marks: Vec<String>,
    checkable: bool,
    broken: Cell<bool>,
    _live: live::Guard,
}

/// Écrit le reçu ou refuse l’envoi. Aucune émission n’a lieu avant ce retour.
pub(super) fn reserve(server: &str, user: &str, preview: &Value) -> Result<Track, String> {
    let plan = Plan::new(server, user, preview)?;
    let owner = owner(server, user);
    let (id, guard) = edit(|book, now| {
        if let Some(refusal) = plan.conflict(book, &owner) {
            return Err(string(&refusal["message"]).to_owned());
        }
        let mut id = now;
        while book.iter().any(|r| r.t == id) {
            id += 1;
        }
        let guard = live::hold(id).ok_or(ERROR)?;
        book.push(Receipt {
            t: id,
            r: 0,
            mute: false,
            owner,
            op: plan.op.into(),
            package: plan.package.into(),
            total: plan.marks.len(),
            sent: String::new(),
            next: plan.marks.concat(),
            done: false,
        });
        Ok((true, (id, guard)))
    })
    .map_err(refused)?;
    Ok(Track {
        id,
        uuids: plan.uuids.iter().map(|s| s.to_string()).collect(),
        checkable: checkable(plan.op),
        marks: plan.marks,
        broken: Cell::new(false),
        _live: guard,
    })
}

impl Track {
    fn update(&self, apply: impl FnOnce(&mut Receipt) -> Result<(), String>) -> Result<(), String> {
        edit(|book, _| {
            let i = book.iter().position(|r| r.t == self.id).ok_or(ERROR)?;
            apply(&mut book[i])?;
            if book[i].done && book[i].sent.is_empty() {
                book.remove(i);
            }
            Ok((true, ()))
        })
    }
    /// L’envoi s’arrête avant le poste suivant quand son reçu ne peut plus s’écrire.
    pub(super) fn broken(&self) -> bool {
        self.broken.get()
    }
    /// Juste avant la demande signée : ce poste ne pourra plus être rejoué sans relecture.
    pub(super) fn advance(&self, index: Option<u64>) {
        let moved = index
            .and_then(|i| self.marks.get(i as usize))
            .ok_or_else(|| ERROR.to_owned())
            .and_then(|mark| {
                self.update(|r| {
                    let at = marks(&r.next).position(|m| m == mark).ok_or(ERROR)?;
                    r.next.replace_range(at * MARK..(at + 1) * MARK, "");
                    r.sent.push_str(mark);
                    Ok(())
                })
            });
        if moved.is_err() {
            self.broken.set(true);
        }
    }
    /// Les contrôles ont refusé l’envoi avant le premier poste.
    pub(super) fn cancel(self) {
        let _ = self.update(|r| {
            r.next.clear();
            r.done = r.sent.is_empty();
            Ok(())
        });
    }
    /// Garde les demandes parties, lève les non-envois certains.
    pub(super) fn finish(self, result: &mut Value) {
        let rows = result["rows"].as_array().map(Vec::as_slice).unwrap_or_default();
        let aligned = rows.len() == self.uuids.len()
            && rows.iter().zip(&self.uuids).all(|(r, id)| r["uuid"] == **id);
        let kept = rows
            .iter()
            .zip(&self.marks)
            .filter(|(row, _)| {
                row["emitted"] == true
                    && row["status"] != "skipped"
                    && (self.checkable || row["status"] != "sent")
            })
            .map(|(_, mark)| mark.as_str())
            .collect::<String>();
        let saved = self.update(|r| {
            // Un bilan qui ne correspond pas au plan ne lève rien.
            r.sent = if aligned { kept } else { format!("{}{}", r.sent, r.next) };
            r.next.clear();
            r.done = true;
            Ok(())
        });
        if self.broken() {
            result["message"] = json!("Reçu d’envoi impossible à écrire. L’envoi s’est arrêté avant le poste suivant. Contrôlez les demandes déjà parties.");
        } else if saved.is_err() {
            result["message"] =
                json!("Reçu incomplet. Contrôlez les demandes dans WAPT avant de reprendre.");
        }
    }
}

fn date(ns: u64) -> String {
    time::OffsetDateTime::from_unix_timestamp_nanos(ns.into())
        .map_or_else(|_| "–".into(), crate::ops::stamp)
}

/// Postes du parc courant retrouvés par leur marque.
fn index<'a>(
    server: &str,
    user: &str,
    hosts: &'a [Value],
    receipts: &[Receipt],
) -> HashMap<String, &'a Value> {
    let scopes = receipts
        .iter()
        .map(|r| scope(&r.op, &r.package))
        .collect::<HashSet<_>>();
    scopes
        .iter()
        .flat_map(|scope| {
            hosts
                .iter()
                .filter(|h| !h["uuidIssue"].is_string() && !string(&h["uuid"]).is_empty())
                .map(move |h| (mark(server, user, string(&h["uuid"]), scope), h))
        })
        .collect()
}

/// Ce que la page affiche. Les reçus d’un autre compte ou serveur n’y sont pas.
pub(super) fn view(server: &str, user: &str, hosts: &[Value]) -> Value {
    let mine = owner(server, user);
    let read = edit(|book, now| {
        let foreign = book
            .iter()
            .filter(|r| r.owner != mine && r.expired(now) && !r.live())
            .count();
        let receipts = book.iter().filter(|r| r.owner == mine).cloned();
        Ok((false, (now, foreign, receipts.collect::<Vec<_>>())))
    });
    let (now, foreign, receipts) = match read {
        Ok(v) => v,
        Err(e) => {
            return json!({"items":[],"foreign":0,"unreadable":e==UNREADABLE,"unavailable":e!=UNREADABLE})
        }
    };
    let known = if receipts.is_empty() {
        HashMap::new()
    } else {
        index(server, user, hosts, &receipts)
    };
    let items = receipts
        .iter()
        .rev()
        .map(|r| {
            let live = r.live();
            let left = marks(&r.sent)
                .chain(marks(if live { &r.next } else { "" }))
                .collect::<Vec<_>>();
            let names = left
                .iter()
                .filter_map(|m| known.get(*m).map(|h| string(&h["name"])))
                .collect::<Vec<_>>();
            json!({"id":r.t.to_string(),"op":r.op,"label":deploy::label(&r.op),"package":r.package,
                "date":date(r.t),"total":r.total,"left":left.len(),
                "names":names.iter().take(NAMES).collect::<Vec<_>>(),"missing":left.len()-names.len(),
                "live":live,"interrupted":!r.done&&!live,"expired":r.expired(now),
                "read":(r.r>0).then(||date(r.r)),"mute":r.mute,"checkable":checkable(&r.op),"removable":r.removable(now)})
        })
        .collect::<Vec<_>>();
    json!({"items":items,"foreign":foreign,"unreadable":false,"unavailable":false})
}

/// Lecture demandée à WAPT. `None` en retour : cette liste n’a pas pu être lue.
pub(super) enum Ask<'a> {
    Catalog,
    Package(&'a str),
    Fleet,
}

/// Versions WAPT purement numériques. Le reste ne se compare pas.
fn version(s: &str) -> Option<Vec<u64>> {
    let (main, build) = s.split_once('-').unwrap_or((s, "0"));
    let mut parts = main
        .split('.')
        .map(|p| p.parse().ok())
        .collect::<Option<Vec<u64>>>()?;
    if parts.len() > 16 {
        return None;
    }
    parts.resize(16, 0);
    // La révision du paquet ne départage que deux versions égales.
    parts.push(build.parse().ok()?);
    Some(parts)
}
/// La seule version du catalogue, ou la plus récente quand toutes se comparent.
fn latest<'a>(rows: &'a [Value], package: &str) -> Option<&'a str> {
    let mut found = vec![];
    for row in rows {
        let name = field(row, &["package", "package_name"]).ok()?;
        let name = if name.is_empty() { field(row, &["name"]).ok()? } else { name };
        if name.eq_ignore_ascii_case(package) {
            found.push(field(row, &["version", "package_version"]).ok()?);
        }
    }
    found.sort_unstable();
    found.dedup();
    if let [one] = found[..] {
        return Some(one).filter(|v| !v.is_empty());
    }
    found
        .into_iter()
        .map(|v| Some((version(v)?, v)))
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .max()
        .map(|(_, v)| v)
}
/// Première et dernière heures que ce texte peut désigner. Sans fuseau écrit,
/// c’est l’heure universelle ou l’heure locale.
fn moment(text: &str) -> Option<(i128, i128)> {
    use time::{format_description::well_known::Iso8601, OffsetDateTime, PrimitiveDateTime};
    let text = text.trim().replacen(' ', "T", 1);
    if let Ok(t) = OffsetDateTime::parse(&text, &Iso8601::DEFAULT) {
        return Some((t.unix_timestamp_nanos(), t.unix_timestamp_nanos()));
    }
    let t = PrimitiveDateTime::parse(&text, &Iso8601::DEFAULT).ok()?;
    let local = time::UtcOffset::current_local_offset().unwrap_or(time::UtcOffset::UTC);
    let (a, b) = (t.assume_utc(), t.assume_offset(local));
    Some((a.min(b).unix_timestamp_nanos(), a.max(b).unix_timestamp_nanos()))
}

type Rows<'a> = HashMap<String, Option<&'a Value>>;
/// Une ligne par poste. Un poste répété reste ambigu. `whole` refuse la liste
/// entière à la première ligne douteuse : l’absence d’un poste y sert de preuve.
fn by_host<'a>(
    rows: &'a [Value],
    keys: &[&str],
    package: Option<&str>,
    whole: bool,
) -> Option<Rows<'a>> {
    let mut out = Rows::new();
    for row in rows {
        let id = identity::key(holder(row, keys).unwrap_or(""));
        let same = package.is_none_or(|name| {
            field(row, &["package", "package_name"]).is_ok_and(|s| s.eq_ignore_ascii_case(name))
        });
        if id.is_empty() || !same {
            if whole {
                return None;
            }
            continue;
        }
        out.entry(id).and_modify(|v| *v = None).or_insert(Some(row));
    }
    Some(out)
}
fn same_host(row: &Value, host: &Value) -> bool {
    let Ok((_, name, fqdn)) = deploy::identity(host) else {
        return false;
    };
    let (Ok(pc), Ok(dns)) = (
        field(row, &["host_computer_name", "computer_name"]),
        field(row, &["host_computer_fqdn", "computer_fqdn"]),
    ) else {
        return false;
    };
    (pc.is_empty()
        || pc.eq_ignore_ascii_case(name)
        || pc.eq_ignore_ascii_case(fqdn.split('.').next().unwrap_or("")))
        && (dns.is_empty() || dns.trim_end_matches('.').eq_ignore_ascii_case(fqdn))
}

/// Relit les états WAPT des envois en attente et lève les postes conformes.
/// `read` reçoit la liste demandée, le rang et le total. Une erreur arrête tout
/// sans rien changer.
pub(super) fn check(
    server: &str,
    user: &str,
    hosts: &[Value],
    mut read: impl FnMut(Ask, usize, usize) -> Result<Option<Vec<Value>>, String>,
) -> Result<Value, String> {
    let mine = owner(server, user);
    let receipts = edit(|book, _| {
        Ok((
            false,
            book.iter()
                .filter(|r| r.owner == mine && !r.live())
                .cloned()
                .collect::<Vec<_>>(),
        ))
    })?;
    let mut packages = receipts
        .iter()
        .filter(|r| matches!(r.op.as_str(), "install" | "remove"))
        .map(|r| r.package.to_ascii_lowercase())
        .collect::<Vec<_>>();
    packages.sort();
    packages.dedup();
    let install = receipts.iter().any(|r| r.op == "install");
    let upgrade = receipts.iter().any(|r| r.op == "upgrade");
    let total = packages.len() + usize::from(install) + usize::from(upgrade);
    let mut step = 0;
    let mut ask = |what: Ask| {
        step += 1;
        read(what, step, total)
    };
    let catalog = if install { ask(Ask::Catalog)? } else { None };
    let mut lists = HashMap::new();
    for name in &packages {
        // Le nom d’origine garde la casse attendue par le serveur.
        let exact = receipts
            .iter()
            .find(|r| r.package.eq_ignore_ascii_case(name))
            .map_or(name.as_str(), |r| r.package.as_str());
        lists.insert(name.as_str(), ask(Ask::Package(exact))?);
    }
    let fleet = if upgrade { ask(Ask::Fleet)? } else { None };
    let known = index(server, user, hosts, &receipts);
    let (mut lifted, mut failed, mut unread) = (HashMap::new(), 0, 0);
    // Seule une installation relue sur un poste compte. Un reçu coupé avant tout envoi disparaît sans rien prouver.
    let mut verified = std::collections::BTreeSet::new();
    for r in receipts.iter().filter(|r| checkable(&r.op)) {
        let name = r.package.to_ascii_lowercase();
        let (rows, keys, package) = if r.op == "upgrade" {
            (fleet.as_deref(), &["uuid"][..], None)
        } else {
            (
                lists.get(name.as_str()).and_then(|l| l.as_deref()),
                &["host_id", "host_uuid"][..],
                Some(name.as_str()),
            )
        };
        let Some(rows) = rows.and_then(|rows| by_host(rows, keys, package, r.op == "remove")) else {
            unread += 1;
            continue;
        };
        let newest = catalog.as_deref().and_then(|c| latest(c, &name));
        let mut done = HashSet::new();
        for mark in marks(&r.sent) {
            let Some(host) = known.get(mark) else { continue };
            let row = rows.get(&identity::key(string(&host["uuid"])));
            if let Some(Some(row)) = row {
                failed += usize::from(row["install_status"] == "ERROR" || row["host_status"] == "ERROR");
            }
            let settled = match (r.op.as_str(), row) {
                // Une ligne absente d’une liste complète : le paquet n’est plus là.
                ("remove", None) => true,
                ("install", Some(Some(row))) if same_host(row, host) => {
                    let installed =
                        field(row, &["version", "package_version", "installed_version"]).ok();
                    row["install_status"] == "OK"
                        && field(row, &["install_status", "package_status", "status"])
                            .is_ok_and(|s| s == "OK")
                        && (newest.is_some() && installed == newest
                            || field(row, &["install_date", "install_date_on"])
                                .ok()
                                .and_then(moment)
                                .is_some_and(|(first, _)| first > r.t.into()))
                }
                ("upgrade", Some(Some(row))) if same_host(row, host) => {
                    // Un état sans date, ou d’avant l’envoi, ne parle pas de cette demande.
                    row["host_status"] == "OK"
                        && field(row, &["last_seen_on"])
                            .ok()
                            .and_then(moment)
                            .is_some_and(|(_, last)| last > r.t.into())
                }
                _ => false,
            };
            if settled {
                done.insert(mark.to_owned());
            }
        }
        if r.op == "install" && !done.is_empty() {
            verified.insert(r.package.clone());
        }
        lifted.insert(r.t, done);
    }
    let asked = receipts.iter().map(|r| r.t).collect::<HashSet<_>>();
    let (count, left) = edit(|book, now| {
        let (mut count, mut left) = (0, 0);
        for r in book.iter_mut().filter(|r| r.owner == mine && !r.live()) {
            // Aucun programme ne poursuit cet envoi : le reste n’est jamais parti.
            r.next.clear();
            r.done = true;
            if checkable(&r.op) && asked.contains(&r.t) {
                r.r = now;
                r.mute = !lifted.contains_key(&r.t);
            }
            if let Some(done) = lifted.get(&r.t) {
                let kept = marks(&r.sent).filter(|m| !done.contains(*m)).collect::<String>();
                count += (r.sent.len() - kept.len()) / MARK;
                r.sent = kept;
            }
            left += r.sent.len() / MARK;
        }
        book.retain(|r| !r.sent.is_empty() || r.live());
        Ok((true, (count, left)))
    })?;
    let mut message = if count + left == 0 {
        "Aucun envoi à relire.".to_owned()
    } else {
        format!(
            "{} · {} à vérifier.",
            plural(count, "poste confirmé", "postes confirmés"),
            plural(left, "poste encore", "postes encore")
        )
    };
    if failed > 0 {
        message += &format!(
            " WAPT signale {}.",
            plural(failed, "poste en erreur", "postes en erreur")
        );
    }
    if unread > 0 {
        message += &format!(
            " {} sans réponse de WAPT.",
            plural(unread, "envoi reste", "envois restent")
        );
    }
    // Un doute s’affiche en avertissement dans le pied de page.
    Ok(json!({"lifted":count,"left":left,"failed":failed,"unread":unread,"verified":verified,"message":message,
        "confirmed":left==0&&unread==0}))
}

/// Relit ces états par les routes de consultation de la session. `get` rend le
/// texte de l’échec et dit si la session vient de se fermer.
pub(super) fn reread(
    (server, user): (&str, &str),
    hosts: &[Value],
    queries: &mut Queries,
    mut get: impl FnMut(&str) -> Result<Value, (String, bool)>,
    stop: &dyn Fn() -> bool,
    mut progress: impl FnMut(Value),
) -> Result<Value, String> {
    let mut report = check(server, user, hosts, |ask, step, total| {
        progress(json!({"phase":"read","status":"Relecture des états WAPT",
            "stats":format!("Lecture {step} / {total}"),"done":step-1,"total":total,"canStop":true,"lines":[]}));
        let mut closed = None;
        let read = |uri: &str| {
            if stop() {
                return Err(STOPPED.into());
            }
            get(uri).map_err(|(e, lost)| {
                closed = lost.then(|| e.clone());
                e
            })
        };
        let rows = match ask {
            Ask::Catalog => queries.campaign_rows(None, read),
            Ask::Package(name) => queries.campaign_rows(Some(name), read),
            Ask::Fleet => queries.fleet_rows(read),
        };
        match rows {
            _ if stop() => Err(STOPPED.into()),
            Ok(rows) => Ok(Some(rows)),
            // La cause exacte, au lieu d’une panne de réseau.
            Err(e) if closed.is_some() || queries.expired() => Err(closed.unwrap_or(e)),
            // Les autres envois restent lisibles. Celui-ci garde son reçu.
            Err(_) => Ok(None),
        }
    })?;
    report["sends"] = view(server, user, hosts);
    Ok(report)
}

/// Retrait à la main, en deux temps. La question vient de Rust.
pub(super) struct Purge {
    token: String,
    question: String,
    what: What,
    created: clock::Instant,
}
enum What {
    Unreadable,
    Foreign,
    Mine(Vec<u64>),
}
impl Purge {
    pub(super) fn prepare(
        server: &str,
        user: &str,
        request: &Value,
        token: String,
    ) -> Result<Self, String> {
        let mine = owner(server, user);
        let (what, question) = if request["unreadable"] == true {
            if edit(|_, _| Ok((false, ()))) != Err(UNREADABLE.into()) {
                return Err(CHANGED.into());
            }
            (What::Unreadable, "Retirer tous les reçus illisibles de ce profil Windows ? Leur contenu est perdu. Contrôlez d’abord les dernières demandes dans WAPT. Rien ne sera envoyé.".to_owned())
        } else if request["foreign"] == true {
            let n = edit(|book, now| {
                Ok((
                    false,
                    book.iter()
                        .filter(|r| r.owner != mine && r.expired(now) && !r.live())
                        .count(),
                ))
            })?;
            if n == 0 {
                return Err(CHANGED.into());
            }
            (What::Foreign, format!("Retirer {} d’un autre compte ou d’un autre serveur ? Leur résultat n’a pas été confirmé. Rien ne sera envoyé.", plural(n, "reçu périmé", "reçus périmés")))
        } else {
            let ids = request["ids"]
                .as_array()
                .filter(|a| !a.is_empty())
                .and_then(|a| a.iter().map(|v| v.as_str()?.parse().ok()).collect::<Option<Vec<u64>>>())
                .ok_or("Choisissez un reçu à retirer.")?;
            let posts = edit(|book, now| {
                let mut posts = 0;
                for id in &ids {
                    let r = book
                        .iter()
                        .find(|r| r.t == *id && r.owner == mine)
                        .ok_or(CHANGED)?;
                    if r.live() {
                        return Err("Cet envoi est encore en cours dans une autre fenêtre.".into());
                    }
                    if !r.removable(now) {
                        return Err("Relisez d’abord les états de cet envoi.".into());
                    }
                    posts += r.sent.len() / MARK;
                }
                Ok((false, posts))
            })?;
            let question = format!("Retirer {} sans résultat confirmé sur {} ? Un nouvel envoi du même paquet redeviendra possible sur ces postes. Rien ne sera envoyé.",
                plural(ids.len(), "reçu", "reçus"), plural(posts, "poste", "postes"));
            (What::Mine(ids), question)
        };
        Ok(Self { token, question, what, created: clock::Instant::now() })
    }
    pub(super) fn view(&self) -> Value {
        json!({"token":self.token,"question":self.question,"message":"Vérifiez avant de retirer."})
    }
    pub(super) fn confirm(self, server: &str, user: &str, request: &Value) -> Result<(), String> {
        if self.created.elapsed() > Duration::from_secs(180)
            || request["token"] != *self.token
            || request["answer"] != *self.question
        {
            return Err("Confirmation incorrecte ou expirée. Aucun reçu retiré.".into());
        }
        let mine = owner(server, user);
        match self.what {
            What::Unreadable => sealed(Sealed::Sends, |stored| match open(stored) {
                Err(_) => Ok((Change::Erase, ())),
                Ok(_) => Err(CHANGED.into()),
            }),
            What::Foreign => edit(|book, now| {
                book.retain(|r| r.owner == mine || !r.expired(now) || r.live());
                Ok((true, ()))
            }),
            What::Mine(ids) => edit(|book, now| {
                let removable = |r: &Receipt| r.owner == mine && r.removable(now);
                if !ids.iter().all(|id| book.iter().any(|r| r.t == *id && removable(r))) {
                    return Err(CHANGED.into());
                }
                book.retain(|r| !ids.contains(&r.t));
                Ok((true, ()))
            }),
        }
    }
}

/// Présence du programme qui envoie. Windows ferme un verrou nommé avec le
/// programme qui le tient, même après un arrêt brutal.
#[cfg(all(windows, not(test)))]
mod live {
    pub(super) use crate::native::Presence as Guard;
    fn name(id: u64) -> String {
        format!("Global\\DEMO00-WAPTEXT-Send-{id}")
    }
    pub(super) fn hold(id: u64) -> Option<Guard> {
        Guard::hold(&name(id))
    }
    pub(super) fn sending(id: u64) -> bool {
        Guard::exists(&name(id))
    }
}
#[cfg(any(test, not(windows)))]
mod live {
    thread_local! {
        static IDS: std::cell::RefCell<std::collections::BTreeSet<u64>> =
            const { std::cell::RefCell::new(std::collections::BTreeSet::new()) };
    }
    pub(super) struct Guard(u64);
    impl Drop for Guard {
        fn drop(&mut self) {
            IDS.with_borrow_mut(|ids| ids.remove(&self.0));
        }
    }
    pub(super) fn hold(id: u64) -> Option<Guard> {
        IDS.with_borrow_mut(|ids| ids.insert(id));
        Some(Guard(id))
    }
    pub(super) fn sending(id: u64) -> bool {
        IDS.with_borrow(|ids| ids.contains(&id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prefs::memory::{put, refuse, text, Refusal};
    const SERVER: &str = "https://essai.exemple.invalid";
    const USER: &str = "Pilote";
    const DAY: Duration = Duration::from_secs(24 * 3600);

    fn uuid(i: usize) -> String {
        format!("11111111-2222-4333-a111-{i:012}")
    }
    fn hosts() -> Vec<Value> {
        (1..=5)
            .map(|i| json!({"uuid":uuid(i),"name":format!("pc-{i}"),"fqdn":format!("pc-{i}.exemple.invalid")}))
            .collect()
    }
    fn preview(op: &str, package: &str, posts: &[usize]) -> Value {
        let uuids = posts.iter().map(|i| uuid(*i)).collect::<Vec<_>>();
        deploy::plan(&json!({"op":op,"package":package,"uuids":uuids}), &hosts())
            .unwrap()
            .preview()
    }
    fn refusal(op: &str, package: &str, posts: &[usize]) -> Option<String> {
        conflict(SERVER, USER, &preview(op, package, posts))
            .unwrap()
            .map(|v| string(&v["message"]).to_owned())
    }
    fn reports() -> Value {
        view(SERVER, USER, &hosts())
    }
    /// Un envoi mené jusqu’au bout, avec un statut par poste.
    fn sent(op: &str, package: &str, posts: &[usize], outcome: &[(&str, bool)]) -> Value {
        let plan = preview(op, package, posts);
        let track = reserve(SERVER, USER, &plan).unwrap();
        let mut rows = vec![];
        for (i, (status, emitted)) in outcome.iter().enumerate() {
            if *emitted {
                track.advance(Some(i as u64));
            }
            rows.push(json!({"uuid":uuid(posts[i]),"status":status,"emitted":emitted}));
        }
        let mut result = json!({"rows":rows,"message":"fin"});
        track.finish(&mut result);
        result
    }
    fn package_row(i: usize, name: &str, version: &str, status: &str) -> Value {
        json!({"host_id":uuid(i),"package":name,"version":version,"install_status":status,
            "computer_name":format!("PC-{i}"),"computer_fqdn":format!("pc-{i}.exemple.invalid")})
    }
    /// Relit avec des listes fictives. `None` : liste sans réponse.
    fn read(
        catalog: Option<Value>,
        package: Option<Value>,
        fleet: Option<Value>,
    ) -> Result<(Value, Vec<String>), String> {
        let mut asked = vec![];
        let report = check(SERVER, USER, &hosts(), |ask, step, total| {
            assert!(step >= 1 && step <= total);
            let (name, rows) = match ask {
                Ask::Catalog => ("catalogue".to_owned(), &catalog),
                Ask::Package(name) => (name.to_owned(), &package),
                Ask::Fleet => ("parc".to_owned(), &fleet),
            };
            asked.push(name);
            Ok(rows.as_ref().map(|r| r.as_array().unwrap().clone()))
        })?;
        Ok((report, asked))
    }

    #[test]
    fn le_recu_precede_l_envoi_et_ne_nomme_personne() {
        let track = reserve(SERVER, USER, &preview("install", "outil", &[1, 2])).unwrap();
        let held = text(Sealed::Sends).unwrap().unwrap().to_lowercase();
        for secret in ["pc-1", "exemple", "pilote", "11111111", "000000000001"] {
            assert!(!held.contains(secret), "{secret} dans {held}");
        }
        // Pendant l’envoi, une autre fenêtre ne prépare pas les mêmes postes.
        let message = refusal("install", "OUTIL", &[2, 3]).unwrap();
        let blocked = conflict(SERVER, USER, &preview("install", "outil", &[2, 3])).unwrap().unwrap();
        assert_eq!((&blocked["uuids"], &blocked["live"]), (&json!([uuid(2)]), &json!(true)));
        assert!(message.contains("en cours dans une autre fenêtre WAPTEXT sur 1 poste : pc-2."), "{message}");
        assert!(reserve(SERVER, USER, &preview("install", "outil", &[2])).is_err());
        assert!(refusal("remove", "outil", &[1]).is_some());
        assert_eq!(refusal("install", "outil", &[3]), None);
        assert_eq!(refusal("install", "autre", &[1]), None);
        assert_eq!(refusal("audit", "", &[1]), None);
        let item = &reports()["items"][0];
        assert_eq!((&item["live"], &item["interrupted"], &item["left"]), (&json!(true), &json!(false), &json!(2)));
        assert_eq!(item["removable"], false);
        drop(track);
    }
    #[test]
    fn une_coupure_garde_le_poste_atteint_et_libere_les_autres() {
        // Arrêt brutal entre l’écriture du reçu et la demande signée au second poste.
        let track = reserve(SERVER, USER, &preview("install", "outil", &[1, 2, 3])).unwrap();
        track.advance(Some(0));
        track.advance(Some(1));
        drop(track);
        let message = refusal("install", "outil", &[1, 2, 3]).unwrap();
        assert!(message.contains("attend une relecture sur 2 postes : pc-1, pc-2."), "{message}");
        assert!(message.ends_with("Rien n’a été envoyé."));
        assert_eq!(refusal("install", "outil", &[3]), None);
        let item = &reports()["items"][0];
        assert_eq!((&item["interrupted"], &item["left"], &item["total"]), (&json!(true), &json!(2), &json!(3)));
        assert_eq!(item["names"], json!(["pc-1", "pc-2"]));
        // Un poste sorti du parc reste compté.
        assert_eq!(view(SERVER, USER, &hosts()[1..])["items"][0]["missing"], 1);
    }
    #[test]
    fn une_coupure_avant_le_premier_poste_ne_laisse_rien() {
        let track = reserve(SERVER, USER, &preview("install", "outil", &[1, 2])).unwrap();
        drop(track);
        assert_eq!(refusal("install", "outil", &[1, 2]), None);
        assert_eq!(reports()["items"], json!([]));
        // Contrôles refusés avant l’envoi : le reçu disparaît du profil.
        reserve(SERVER, USER, &preview("install", "outil", &[1])).unwrap().cancel();
        assert_eq!(text(Sealed::Sends), None);
    }
    #[test]
    fn seul_un_non_envoi_certain_leve_un_poste_a_la_fin() {
        let outcome = [("sent", true), ("failed", true), ("unknown", true), ("failed", false), ("skipped", true)];
        let result = sent("install", "outil", &[1, 2, 3, 4, 5], &outcome);
        assert_eq!(result["message"], "fin");
        assert!(refusal("install", "outil", &[4, 5]).is_none());
        for post in 1..=3 {
            assert!(refusal("install", "outil", &[post]).is_some(), "poste {post}");
        }
        let item = &reports()["items"][0];
        assert_eq!((&item["interrupted"], &item["left"]), (&json!(false), &json!(3)));
        // Un bilan qui ne correspond pas au plan ne lève rien.
        let track = reserve(SERVER, USER, &preview("install", "autre", &[1, 2])).unwrap();
        track.advance(Some(0));
        track.finish(&mut json!({"rows":[{"uuid":uuid(2),"status":"skipped","emitted":false}]}));
        assert!(refusal("install", "autre", &[1]).is_some() && refusal("install", "autre", &[2]).is_some());
    }
    #[test]
    fn un_audit_accepte_ne_laisse_pas_de_recu() {
        for (op, package) in [("audit", ""), ("update", ""), ("auditPackage", "outil")] {
            sent(op, package, &[1], &[("sent", true)]);
            assert_eq!(text(Sealed::Sends), None, "{op}");
            // Sans réponse claire, rien ne se relit : le retrait à la main reste possible.
            sent(op, package, &[1], &[("unknown", true)]);
            assert!(refusal(op, package, &[1]).is_some());
            let item = &reports()["items"][0];
            assert_eq!((&item["checkable"], &item["removable"]), (&json!(false), &json!(true)));
            put(Sealed::Sends, None);
        }
    }
    #[test]
    fn une_installation_conforme_leve_son_poste() {
        let accepted = [("sent", true); 5];
        sent("install", "outil", &[1, 2, 3, 4, 5], &accepted);
        let day = |days: i64| {
            let t = clock::utc() + time::Duration::days(days);
            format!("{:04}-{:02}-{:02}T10:00:00", t.year(), t.month() as u8, t.day())
        };
        let mut recent = package_row(2, "outil", "1.0-1", "OK");
        recent["install_date"] = json!(day(2));
        let mut old = package_row(3, "outil", "1.0-1", "OK");
        old["install_date"] = json!(day(-2));
        let mut other = package_row(5, "outil", "2.0-1", "OK");
        other["computer_fqdn"] = json!("pc-9.exemple.invalid");
        let catalog = json!([{"package":"outil","version":"2.0-1"},{"package":"outil","version":"1.10-3"},{"package":"zz","version":"9-1"}]);
        let rows = json!([package_row(1, "outil", "2.0-1", "OK"), recent, old, package_row(4, "outil", "2.0-1", "ERROR"), other]);
        let (report, asked) = read(Some(catalog.clone()), Some(rows), None).unwrap();
        assert_eq!(asked, ["catalogue", "outil"]);
        assert_eq!((&report["lifted"], &report["left"], &report["failed"]), (&json!(2), &json!(3), &json!(1)));
        assert_eq!(report["verified"], json!(["outil"]));
        assert!(refusal("install", "outil", &[1, 2]).is_none());
        for post in 3..=5 {
            assert!(refusal("install", "outil", &[post]).is_some(), "poste {post}");
        }
        assert!(reports()["items"][0]["read"].is_string());
        // Deux lignes pour le même poste ne prouvent rien.
        let twice = json!([package_row(3, "outil", "2.0-1", "OK"), package_row(3, "outil", "2.0-1", "OK")]);
        let twice = read(Some(catalog.clone()), Some(twice), None).unwrap().0;
        assert_eq!((&twice["lifted"], &twice["verified"]), (&json!(0), &json!([])));
        let all = (3..=5).map(|i| package_row(i, "outil", "2.0-1", "OK")).collect::<Vec<_>>();
        assert_eq!(read(Some(catalog), Some(json!(all)), None).unwrap().0["left"], 0);
        assert_eq!(text(Sealed::Sends), None);
    }
    #[test]
    fn un_retrait_ou_une_mise_a_niveau_se_relisent_aussi() {
        sent("remove", "outil", &[1, 2], &[("sent", true); 2]);
        // Une ligne sans poste rend l’absence des autres incertaine.
        let doubtful = json!([{"package":"outil"}]);
        let (report, _) = read(None, Some(doubtful), None).unwrap();
        assert_eq!((&report["lifted"], &report["unread"]), (&json!(0), &json!(1)));
        let (report, asked) = read(None, Some(json!([package_row(2, "outil", "1", "OK")])), None).unwrap();
        assert_eq!(asked, ["outil"]);
        assert_eq!((&report["lifted"], &report["left"]), (&json!(1), &json!(1)));
        assert!(refusal("remove", "outil", &[1]).is_none() && refusal("remove", "outil", &[2]).is_some());
        put(Sealed::Sends, None);
        sent("upgrade", "", &[1, 2, 3, 4, 5], &[("sent", true); 5]);
        let host = |i: usize, status: &str, seen: &str| json!({"uuid":uuid(i),"computer_name":format!("pc-{i}"),"host_status":status,"last_seen_on":seen});
        let tomorrow = clock::utc() + time::Duration::days(1);
        let tomorrow = format!("{}T10:00:00", tomorrow.date());
        let fleet = json!([{"computer_name":"sans-uuid"}, host(1, "OK", &tomorrow), host(2, "TO-UPGRADE", &tomorrow),
            host(3, "OK", "2020-01-01T00:00:00+00:00"), host(4, "OK", "2020-01-01 00:00:00"), host(5, "OK", "")]);
        let (report, asked) = read(None, None, Some(fleet)).unwrap();
        assert_eq!(asked, ["parc"]);
        assert_eq!((&report["lifted"], &report["left"]), (&json!(1), &json!(4)));
        // Un dernier contact absent ou daté d’avant l’envoi ne confirme rien.
        assert!(refusal("upgrade", "", &[1]).is_none());
        for post in 2..=5 {
            assert!(refusal("upgrade", "", &[post]).is_some(), "poste {post}");
        }
    }
    #[test]
    fn les_colonnes_de_wapt_2_7_se_relisent_aussi() {
        let row = |host: &str, i: usize| json!({"host":host,"package":"outil","version":"2.0-1","install_status":"OK",
            "host_computer_name":format!("PC-{i}"),"host_computer_fqdn":format!("pc-{i}.exemple.invalid")});
        sent("remove", "outil", &[1, 2], &[("sent", true); 2]);
        // Un nom à la place de l’UUID : l’absence des autres ne prouve plus rien.
        let (report, _) = read(None, Some(json!([row("pc-2", 2)])), None).unwrap();
        assert_eq!((&report["lifted"], &report["unread"]), (&json!(0), &json!(1)));
        let (report, _) = read(None, Some(json!([row(&uuid(2), 2)])), None).unwrap();
        assert_eq!((&report["lifted"], &report["left"]), (&json!(1), &json!(1)));
        put(Sealed::Sends, None);
        sent("install", "outil", &[1, 2], &[("sent", true); 2]);
        let mut torn = row(&uuid(1), 1);
        torn["host_id"] = json!(uuid(4));
        torn["host_uuid"] = json!(uuid(5));
        let catalog = json!([{"package":"outil","version":"2.0-1"}]);
        let (report, _) = read(Some(catalog), Some(json!([torn, row(&uuid(2), 2)])), None).unwrap();
        // Deux UUID en désaccord ne se départagent pas avec le troisième.
        assert_eq!((&report["lifted"], &report["left"]), (&json!(1), &json!(1)));
        assert!(refusal("install", "outil", &[1]).is_some());
    }
    #[test]
    fn la_relecture_interroge_wapt_et_dit_pourquoi_elle_s_arrete() {
        sent("install", "outil", &[1, 2], &[("sent", true); 2]);
        sent("remove", "ancien", &[3], &[("sent", true)]);
        sent("upgrade", "", &[4], &[("sent", true)]);
        let before = text(Sealed::Sends);
        type Reply = Result<Value, (String, bool)>;
        let go = |get: &mut dyn FnMut(&str) -> Reply, stop: &dyn Fn() -> bool| {
            let mut steps = vec![];
            let report = reread((SERVER, USER), &hosts(), &mut Queries::default(), get, stop, |p| {
                steps.push(string(&p["stats"]).to_owned())
            });
            (report, steps)
        };
        // Session fermée par le serveur : sa cause, et plus aucune lecture.
        let lost = "Session WAPT expirée (HTTP 401). Reconnectez-vous.";
        let mut calls = 0;
        let (report, steps) = go(&mut |_| { calls += 1; Err((lost.into(), true)) }, &|| false);
        assert_eq!((report.unwrap_err().as_str(), calls, steps.len()), (lost, 1, 1));
        // Arrêt demandé pendant une lecture : sa réponse ne sert pas.
        let halt = Cell::new(false);
        let (report, _) = go(&mut |_| { halt.set(true); Ok(json!({"http_status":200,"content":[]})) }, &|| halt.get());
        assert_eq!(report.unwrap_err(), STOPPED);
        assert_eq!(text(Sealed::Sends), before);
        // Une liste en échec garde son reçu. Les autres se relisent.
        let mut asked = vec![];
        let (report, steps) = go(&mut |uri| {
            asked.push(uri.split("&no_default").next().unwrap().to_owned());
            let rows = match uri {
                _ if uri.contains("package=ancien") => return Err(("Le serveur WAPT a répondu HTTP 500.".into(), false)),
                _ if uri.contains("package=outil") => json!([package_row(1, "outil", "2.0-1", "OK")]),
                _ if uri.starts_with("/api/v3/packages") => json!([{"package":"outil","version":"2.0-1"}]),
                _ => json!([]),
            };
            Ok(json!({"http_status":200,"content":{"success":true,"result":rows}}))
        }, &|| false);
        let report = report.unwrap();
        assert_eq!(asked, ["/api/v3/packages?sections=base,wsus,group,restricted,selfservice,waptupgrade,config,profile,unit&limit=10000", "/api/v3/hosts_for_package?limit=10000&package=ancien",
            "/api/v3/hosts_for_package?limit=10000&package=outil", "/api/v1/hosts?limit=10000"]);
        assert_eq!(steps, ["Lecture 1 / 4", "Lecture 2 / 4", "Lecture 3 / 4", "Lecture 4 / 4"]);
        assert_eq!((&report["lifted"], &report["left"], &report["unread"]), (&json!(1), &json!(3), &json!(1)));
        let mute = report["sends"]["items"].as_array().unwrap().iter().filter(|i| i["mute"] == true).count();
        assert_eq!((mute, refusal("remove", "ancien", &[3]).is_some()), (1, true));
    }
    #[test]
    fn une_lecture_ratee_ne_leve_rien() {
        sent("install", "outil", &[1], &[("sent", true)]);
        let before = text(Sealed::Sends);
        assert!(check(SERVER, USER, &hosts(), |_, _, _| Err("Lecture interrompue.".into())).is_err());
        assert_eq!(text(Sealed::Sends), before);
        assert_eq!(reports()["items"][0]["removable"], false);
        let (report, _) = read(None, None, None).unwrap();
        assert_eq!((&report["lifted"], &report["unread"]), (&json!(0), &json!(1)));
        let item = &reports()["items"][0];
        assert_eq!((&item["mute"], &item["left"], &item["removable"]), (&json!(true), &json!(1), &json!(true)));
        assert!(refusal("install", "outil", &[1]).is_some());
    }
    #[test]
    fn les_recus_d_un_autre_compte_ou_serveur_sont_ignores() {
        sent("install", "outil", &[1], &[("sent", true)]);
        let plan = preview("install", "outil", &[1]);
        // La casse du compte change selon la méthode de connexion.
        assert!(conflict(SERVER, "PILOTE", &plan).unwrap().is_some());
        for (server, user) in [(SERVER, "autre"), ("https://banc.exemple.invalid", USER)] {
            assert!(conflict(server, user, &plan).unwrap().is_none());
            let other = view(server, user, &hosts());
            assert_eq!((&other["items"], &other["foreign"]), (&json!([]), &json!(0)));
            // Relire depuis un autre compte ne touche pas ce reçu.
            check(server, user, &hosts(), |_, _, _| panic!("lecture inattendue")).unwrap();
            assert!(Purge::prepare(server, user, &json!({"ids":[reports()["items"][0]["id"]]}), "T".into()).is_err());
        }
        assert!(refusal("install", "outil", &[1]).is_some());
        // Périmé, il se signale sans détail et se retire sur demande.
        clock::avancer(DAY * 7);
        let other = view(SERVER, "autre", &hosts());
        assert_eq!((&other["items"], &other["foreign"]), (&json!([]), &json!(1)));
        purge(SERVER, "autre", json!({"foreign":true})).unwrap();
        assert_eq!(text(Sealed::Sends), None);
        clock::remettre();
    }
    fn purge(server: &str, user: &str, request: Value) -> Result<(), String> {
        let purge = Purge::prepare(server, user, &request, "T".into())?;
        let answer = purge.view();
        purge.confirm(server, user, &json!({"token":answer["token"],"answer":answer["question"]}))
    }
    #[test]
    fn un_recu_se_retire_a_la_main_apres_relecture_ou_peremption() {
        sent("install", "outil", &[1], &[("sent", true)]);
        let ids = json!({"ids":[reports()["items"][0]["id"]]});
        assert_eq!(purge(SERVER, USER, ids.clone()).unwrap_err(), "Relisez d’abord les états de cet envoi.");
        clock::avancer(DAY * 7);
        let item = &reports()["items"][0];
        assert_eq!((&item["expired"], &item["removable"]), (&json!(true), &json!(true)));
        assert!(refusal("install", "outil", &[1]).is_some(), "un reçu périmé bloque toujours");
        // Ni un autre jeton, ni une autre réponse, ni un accord tardif ne retirent.
        for wrong in [json!({"token":"X"}), json!({"token":"T","answer":"oui"})] {
            let p = Purge::prepare(SERVER, USER, &ids, "T".into()).unwrap();
            assert!(p.confirm(SERVER, USER, &wrong).is_err());
        }
        let late = Purge::prepare(SERVER, USER, &ids, "T".into()).unwrap();
        let answer = late.view();
        clock::avancer(Duration::from_secs(181));
        let answer = json!({"token":answer["token"],"answer":answer["question"]});
        assert!(late.confirm(SERVER, USER, &answer).is_err());
        assert!(text(Sealed::Sends).is_some());
        purge(SERVER, USER, ids.clone()).unwrap();
        assert_eq!(text(Sealed::Sends), None);
        assert!(purge(SERVER, USER, ids).is_err());
        clock::remettre();
        // Après une relecture sans résultat conforme.
        sent("install", "outil", &[1], &[("sent", true)]);
        read(Some(json!([])), Some(json!([])), None).unwrap();
        purge(SERVER, USER, json!({"ids":[reports()["items"][0]["id"]]})).unwrap();
        assert_eq!(refusal("install", "outil", &[1]), None);
    }
    #[test]
    fn des_recus_illisibles_bloquent_et_se_retirent_a_la_main() {
        let owner = owner(SERVER, USER);
        let altered = format!(r#"[{{"t":1,"r":0,"mute":false,"owner":"{owner}","op":"format","package":"","total":1,"sent":"","next":"","done":true}}]"#);
        for unreadable in [None, Some("{"), Some(altered.as_str())] {
            put(Sealed::Sends, Some(unreadable));
            assert!(conflict(SERVER, USER, &preview("install", "outil", &[1])).unwrap_err().contains("illisibles"));
            assert!(reserve(SERVER, USER, &preview("install", "outil", &[1])).is_err());
            let v = view(SERVER, USER, &hosts());
            assert_eq!((&v["unreadable"], &v["items"]), (&json!(true), &json!([])));
            assert!(text(Sealed::Sends).is_some(), "rien ne s’efface sans demande");
            purge(SERVER, USER, json!({"unreadable":true})).unwrap();
            assert_eq!(refusal("install", "outil", &[1]), None);
            assert!(purge(SERVER, USER, json!({"unreadable":true})).is_err());
        }
    }
    #[test]
    fn sans_recu_ecrit_aucun_envoi_ne_commence_ni_ne_continue() {
        let plan = preview("install", "outil", &[1, 2]);
        for refusal in [Refusal::Writes, Refusal::All] {
            refuse(Sealed::Sends, refusal);
            let e = reserve(SERVER, USER, &plan).err().unwrap();
            assert_eq!(e, "Les reçus d’envoi de ce profil Windows sont inaccessibles. Rien n’a été envoyé.");
        }
        assert_eq!(view(SERVER, USER, &hosts())["unavailable"], true);
        refuse(Sealed::Sends, Refusal::None);
        let track = reserve(SERVER, USER, &plan).unwrap();
        track.advance(Some(0));
        refuse(Sealed::Sends, Refusal::Writes);
        assert!(!track.broken());
        track.advance(Some(1));
        assert!(track.broken());
        let mut result = json!({"message":"fin","rows":[
            {"uuid":uuid(1),"status":"sent","emitted":true},{"uuid":uuid(2),"status":"skipped","emitted":false}]});
        track.finish(&mut result);
        assert!(string(&result["message"]).starts_with("Reçu d’envoi impossible à écrire."));
        refuse(Sealed::Sends, Refusal::None);
        assert!(refusal("install", "outil", &[1]).is_some() && refusal("install", "outil", &[2]).is_none());
        // Un rang inconnu arrête aussi l’envoi.
        let track = reserve(SERVER, USER, &preview("install", "autre", &[1])).unwrap();
        track.advance(Some(7));
        assert!(track.broken());
    }
    #[test]
    fn un_profil_plein_refuse_l_envoi_sans_perdre_de_recu() {
        let many = |op: &str, n: usize| {
            let targets = (0..n).map(|i| json!({"uuid":uuid(i),"name":format!("pc-{i}")})).collect::<Vec<_>>();
            json!({"op":op,"package":"outil","targets":targets})
        };
        let track = reserve(SERVER, USER, &many("install", 5000)).unwrap();
        track.advance(Some(0));
        drop(track);
        let before = text(Sealed::Sends);
        let e = reserve(SERVER, USER, &json!({"op":"install","package":"autre","targets":many("install", 5200)["targets"]})).err().unwrap();
        assert!(e.starts_with("Trop de postes"), "{e}");
        assert_eq!(text(Sealed::Sends), before);
    }
    #[test]
    fn versions_et_dates_douteuses_ne_prouvent_rien() {
        let rows = |v: &[&str]| v.iter().map(|v| json!({"package":"outil","version":v})).collect::<Vec<_>>();
        assert_eq!(latest(&rows(&["1.9-2", "1.10-1", "1.10-1"]), "OUTIL"), Some("1.10-1"));
        assert_eq!(latest(&rows(&["1.10-2", "1.10-10"]), "outil"), Some("1.10-10"));
        assert_eq!(latest(&rows(&["v3"]), "outil"), Some("v3"));
        assert_eq!(latest(&rows(&["v3", "1.0-1"]), "outil"), None);
        assert_eq!(latest(&rows(&[""]), "outil"), None);
        assert_eq!(latest(&[], "outil"), None);
        let exact = moment("2026-03-01T05:05:06.5+01:00").unwrap();
        assert_eq!(exact.0, exact.1);
        assert_eq!(exact, moment("2026-03-01T04:05:06.5Z").unwrap());
        for naive in ["2026-03-01T04:05:06", "2026-03-01 04:05:06.123456"] {
            let (first, last) = moment(naive).unwrap();
            assert!(first <= last && first <= exact.0, "{naive}");
        }
        for bad in ["", "2026", "hier", "2026-13-01T00:00:00"] {
            assert_eq!(moment(bad), None, "{bad}");
        }
    }
}
