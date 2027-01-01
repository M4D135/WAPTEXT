//! Explorateur AD et rapprochement avec le parc WAPT déjà chargé.
//! Les résultats, filtres et mémoires de navigation sont propres à la fenêtre
//! et à son identité. Une intervention confirmée consomme la fiche détaillée.
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use time::OffsetDateTime;

mod access;
mod align;
mod arrival;
mod account_edit;
mod authors;
mod departure;
pub(crate) mod changes;
pub(crate) mod desk;
mod ecarts;
mod facts;
pub(crate) mod finder;
mod group_lifecycle;
mod groups;
mod health;
mod hygiene;
mod listed;
mod incident;
mod ldap_query;
mod lockouts;
mod management;
mod policy;
mod related;
mod relations;
mod render;
mod retirement;
mod selection;
mod timing;
mod tree;
mod undo;
mod recycle;
mod unit_policy;
mod wanted;
mod workspace;
pub(crate) use policy::gaps;
pub(crate) use relations::account;
use crate::feuille::{self, Sheet};
use relations::{Index, Link};

type Data = Result<Value, String>;
type Read<'a> = dyn FnMut(&Value) -> Data + 'a;
const STALE: &str = "La liste a changé. Sélectionnez de nouveau l’élément.";
const REREAD: &str = "Relisez la fiche du compte et vérifiez son état avant toute intervention.";
const INVALID: &str = "La réponse de l’annuaire ne correspond pas à la demande.";
const GONE: &str = "Objet absent ou identité différente. Aucune opération relancée.";
const SERIES: &str = "Une série est en cours dans l’Explorateur AD. Terminez-la ou quittez-la avant d’ouvrir une autre fiche.";
const SIZE: usize = 40;
const HISTORY: usize = 40;
const HISTORY_BYTES: usize = 12 * 1024 * 1024;

// Une interruption de la session Windows peut survenir après l’écriture. Le
// doute ne tombe que si aucun envoi n’a eu lieu ou si le serveur a refusé.
fn intervention_receipt(result: Data) -> Value {
    use crate::effects::Effect;
    result.unwrap_or_else(|reason| match crate::effects::left() {
        Effect::None | Effect::Refused => {
            json!({"verified":false,"refused":true,"failed":true,"message":reason})
        }
        _ => {
            json!({"verified":false,"message":format!("{reason} Résultat à vérifier dans l’annuaire. Ne relancez pas la commande.")})
        }
    })
}

fn date_ok(s: &str) -> bool {
    if s.len() != 10 || !s.is_ascii() || s.as_bytes()[4] != b'-' || s.as_bytes()[7] != b'-' {
        return false;
    }
    let (Ok(y), Ok(m), Ok(d)) = (
        s[..4].parse::<i32>(),
        s[5..7].parse::<u8>(),
        s[8..].parse::<u8>(),
    ) else {
        return false;
    };
    let Ok(month) = time::Month::try_from(m) else {
        return false;
    };
    let today = OffsetDateTime::now_utc()
        .to_offset(time::UtcOffset::current_local_offset().unwrap_or(time::UtcOffset::UTC))
        .date();
    time::Date::from_calendar_date(y, month, d)
        .is_ok_and(|date| y >= 1900 && date <= today && date.to_string() == s)
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n > 1 { many } else { one })
}
fn field<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("").trim()
}
/// UUID, nom et adresse DNS désignent ce seul poste du relevé. Un diagnostic ou un
/// lien n’en ouvre pas d’autre.
pub(crate) fn sure(hosts: &[Value], i: usize) -> bool {
    Index::new(hosts).eligible(i)
}
fn key(v: &Value) -> Result<usize, String> {
    field(v, "key").parse().map_err(|_| STALE.to_string())
}
fn stamp() -> String {
    let now = crate::clock::utc();
    let t = now.to_offset(time::UtcOffset::current_local_offset().unwrap_or(time::UtcOffset::UTC));
    let zone = if t.offset().is_utc() { " UTC" } else { "" };
    format!(
        "{:02}/{:02} · {:02}:{:02}:{:02}{zone}",
        t.day(),
        u8::from(t.month()),
        t.hour(),
        t.minute(),
        t.second()
    )
}
fn fold(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .map(|c| match c {
            'ê' | 'é' | 'è' | 'ë' => 'e',
            'â' | 'à' | 'ä' => 'a',
            'ç' => 'c',
            'î' | 'ï' => 'i',
            'û' | 'ü' | 'ù' => 'u',
            'ô' | 'ö' => 'o',
            c => c,
        })
        .collect()
}
fn matches_terms(terms: &str, row: &Value, keys: &[&str]) -> bool {
    if terms.is_empty() {
        return true;
    }
    let content = fold(
        &keys
            .iter()
            .map(|k| field(row, k))
            .collect::<Vec<_>>()
            .join(" "),
    );
    terms.split_whitespace().all(|word| content.contains(word))
}

#[derive(Default)]
struct Branch {
    name: String,
    dn: String,
    parent: usize,
    children: Option<Vec<usize>>,
    warning: String,
    guid: String,
    container: bool,
    expanded: bool,
    live: bool,
    /// Date de lecture des sous-unités. Vide tant qu’elles n’ont pas été lues.
    read: String,
}
#[derive(Default, Clone)]
struct Filter {
    text: String,
    facet: String,
    page: usize,
    selected: bool,
    sort: String,
    column: String,
    rules: BTreeMap<&'static str, &'static str>,
}
impl Filter {
    // Une entrée par critère. Les anciennes facettes de résultats retrouvent
    // le bon sélecteur. Les facettes des autres onglets restent indépendantes.
    const OPTIONS: &'static [(
        &'static str,
        &'static str,
        &'static [(&'static str, &'static str)],
    )] = &[
        (
            "state",
            "Compte AD",
            &[
                ("", "Tous les états"),
                ("enabled", "Comptes activés"),
                ("disabled", "Comptes désactivés"),
                ("stateUnknown", "État inconnu"),
            ],
        ),
        (
            "lock",
            "Verrouillage utilisateur",
            &[
                ("", "Tous"),
                ("locked", "Utilisateurs verrouillés"),
                ("unlocked", "Non verrouillés"),
                ("lockUnknown", "Verrouillage inconnu"),
            ],
        ),
        (
            "expiry",
            "Échéance utilisateur",
            &[
                ("", "Toutes"),
                ("expired", "Comptes expirés"),
                ("soon", "Comptes expirant sous 14 jours"),
                ("future", "Échéance au-delà de 14 jours"),
                ("never", "Compte sans échéance"),
                ("expiryUnknown", "Échéance inconnue"),
            ],
        ),
        (
            "passwordState",
            "Mot de passe utilisateur",
            &[
                ("", "Tous"),
                ("pwdExpired", "Mot de passe expiré"),
                ("pwdSoon", "Expiration sous 14 jours"),
                ("pwdFuture", "Expiration au-delà de 14 jours"),
                ("mustChange", "Changement de mot de passe requis"),
                ("pwdNever", "Mot de passe sans expiration"),
                ("pwdUnknown", "Expiration inconnue"),
            ],
        ),
        (
            "activity",
            "Dernière connexion AD du poste",
            &[
                ("", "Toutes"),
                ("recent", "Moins de 30 jours"),
                ("inactive30", "Au moins 30 jours"),
                ("inactive90", "Au moins 90 jours"),
                ("inactive180", "Au moins 180 jours"),
                ("undated", "Date inconnue"),
            ],
        ),
        (
            "userActivity",
            "Dernière connexion AD de l’utilisateur",
            &[
                ("", "Toutes"),
                ("userRecent", "Moins de 30 jours"),
                ("userInactive30", "Au moins 30 jours"),
                ("userInactive90", "Au moins 90 jours"),
                ("userInactive180", "Au moins 180 jours"),
                ("userUndated", "Date inconnue"),
            ],
        ),
        (
            "presence",
            "Rapprochement WAPT",
            &[
                ("", "Tous"),
                ("linked", "Avec lien WAPT"),
                ("missing", "Postes sans lien WAPT"),
                ("review", "Identité ou unité à vérifier"),
                ("ambiguous", "Identité ambiguë"),
                ("mismatch", "Unité différente"),
            ],
        ),
        (
            "modified",
            "Dernière modification AD",
            &[
                ("", "Toutes"),
                ("today", "Moins de 24 heures"),
                ("week", "Moins de 7 jours"),
                ("month", "Moins de 30 jours"),
                ("old", "Au moins 90 jours"),
                ("changeUnknown", "Date inconnue"),
            ],
        ),
        (
            "changes",
            "Depuis le relevé précédent",
            &[
                ("", "Tous"),
                ("changed", "Nouveaux ou modifiés"),
                ("unchanged", "Inchangés"),
            ],
        ),
    ];

    fn read(v: &Value) -> Self {
        let mut facet = field(v, "facet");
        let mut rules = BTreeMap::new();
        for &(key, _, options) in Self::OPTIONS {
            let input = field(v, key);
            let legacy = options
                .iter()
                .any(|&(code, _)| code == facet && !code.is_empty());
            let wanted = if legacy && input.is_empty() {
                facet
            } else {
                input
            };
            if let Some(&(code, _)) = options
                .iter()
                .find(|&&(code, _)| !code.is_empty() && code == wanted)
            {
                rules.insert(key, code);
            }
            if legacy {
                facet = "";
            }
        }
        Self {
            text: field(v, "filter").chars().take(200).collect(),
            facet: facet.to_owned(),
            selected: field(v, "selection") == "1",
            sort: field(v, "sort").to_owned(),
            column: field(v, "column").to_owned(),
            rules,
            page: 0,
        }
    }

    fn criteria(&self) -> Value {
        let mut fields = json!(self.rules);
        for (key, value) in [
            ("filter", self.text.as_str()),
            ("facet", &self.facet),
            ("column", &self.column),
            ("sort", &self.sort),
        ] {
            if !value.is_empty() {
                fields[key] = json!(value);
            }
        }
        fields
    }

    fn matches_text(&self, needle: &str, row: &Value) -> bool {
        if needle.is_empty() {
            return true;
        }
        let keys: &[&str] = match self.column.as_str() {
            "name" => &["name", "display"],
            "account" => &["account"],
            "dns" => &["dns"],
            "unit" => {
                let Some((_, parent)) = crate::directory::split_dn(field(row, "dn")) else {
                    return false;
                };
                let path = fold(parent);
                return needle.split_whitespace().all(|word| path.contains(word));
            }
            _ => &["name", "display", "account", "dns", "dn"],
        };
        matches_terms(needle, row, keys)
    }
}
struct Reading {
    request: Value,
    relation: Option<String>,
    when: String,
    at: i64,
    branch: usize,
    rows: Vec<Value>,
    warning: String,
    filter: Filter,
    bytes: usize,
    delta: String,
    changed: BTreeSet<usize>,
    past: bool,
    /// Numéro du relevé dans la session. Les positions changent quand les plus anciens partent.
    seq: u64,
}
impl Reading {
    fn filtered(&self, index: &Index) -> Vec<(usize, Link)> {
        let filter = &self.filter;
        let needle = fold(&filter.text);
        let mut items = Vec::new();
        for (i, row) in self.rows.iter().enumerate() {
            let kind = field(row, "kind");
            let user = kind == "user";
            let computer = kind == "computer";
            if !filter.matches_text(&needle, row) {
                continue;
            }
            let link = index.link(row);
            let age = row["lastLogonDays"].as_u64();
            let modified = row["changedDays"].as_u64();
            let visible = |criterion: &str| match criterion {
                "" => true,
                "user" | "group" | "computer" => kind == criterion,
                "enabled" | "disabled" => {
                    (user || computer) && row["enabled"].as_bool() == Some(criterion == "enabled")
                }
                "stateUnknown" => (user || computer) && !row["enabled"].is_boolean(),
                "locked" | "unlocked" => {
                    user && row["locked"].as_bool() == Some(criterion == "locked")
                }
                "lockUnknown" => user && !row["locked"].is_boolean(),
                "pwdExpired" => {
                    user && (row["pwdExpired"] == true || row["pwdExpiry"] == "expired")
                }
                "mustChange" => user && row["mustChange"] == true,
                "pwdNever" => user && (row["pwdNever"] == true || row["pwdExpiry"] == "never"),
                "pwdSoon" => user && row["pwdExpiry"] == "soon",
                "pwdFuture" => user && row["pwdExpiry"] == "future",
                "pwdUnknown" => {
                    user && matches!(field(row, "pwdExpiry"), "" | "unknown")
                        && row["pwdExpired"] != true
                        && row["pwdNever"] != true
                }
                "userRecent" => user && age.is_some_and(|days| days < 30),
                "userInactive30" => user && age.is_some_and(|days| days >= 30),
                "userInactive90" => user && age.is_some_and(|days| days >= 90),
                "userInactive180" => user && age.is_some_and(|days| days >= 180),
                "userUndated" => user && age.is_none(),
                "expired" | "soon" | "future" | "never" => {
                    user && row["accountExpiry"] == criterion
                }
                "expiryUnknown" => {
                    user && !matches!(
                        field(row, "accountExpiry"),
                        "expired" | "soon" | "future" | "never"
                    )
                }
                "recent" => computer && age.is_some_and(|days| days < 30),
                "inactive30" => computer && age.is_some_and(|days| days >= 30),
                "inactive90" => computer && age.is_some_and(|days| days >= 90),
                "inactive180" => computer && age.is_some_and(|days| days >= 180),
                "undated" => computer && age.is_none(),
                "linked" => !link.indices.is_empty(),
                "missing" => {
                    computer
                        && !index.hosts.is_empty()
                        && link.indices.is_empty()
                        && !link.ambiguous
                }
                "review" => link.mismatch || link.ambiguous,
                "ambiguous" => link.ambiguous,
                "mismatch" => link.mismatch,
                "today" => modified == Some(0),
                "week" => modified.is_some_and(|days| days < 7),
                "month" => modified.is_some_and(|days| days < 30),
                "old" => modified.is_some_and(|days| days >= 90),
                "changeUnknown" => modified.is_none(),
                "changed" | "unchanged" => {
                    !self.delta.is_empty() && self.changed.contains(&i) == (criterion == "changed")
                }
                _ => false,
            };
            if visible(&filter.facet) && filter.rules.values().all(|v| visible(v)) {
                items.push((i, link))
            }
        }
        use std::cmp::Reverse;
        match filter.sort.as_str() {
            "count" => items.sort_by_key(|(_, link)| Reverse(link.indices.len())),
            "modified" => items.sort_by_key(|(i, _)| Reverse(field(&self.rows[*i], "changed"))),
            "activity" => {
                items.sort_by_key(|(i, _)| Reverse(self.rows[*i]["lastLogonDays"].as_u64()))
            }
            key => {
                let key = if matches!(key, "account" | "kind") {
                    key
                } else {
                    "name"
                };
                items.sort_by_cached_key(|(i, _)| fold(field(&self.rows[*i], key)))
            }
        }
        items
    }
    // Les durées changent à minuit ou au fil des heures, sans modification AD.
    // Conserver les dates sources, y compris celle de la dernière modification.
    fn stable(row: &Value) -> Value {
        let mut value = row.clone();
        if let Some(fields) = value.as_object_mut() {
            // Le responsable facultatif sert aux copies privées. Changer de réglage
            // ou de droits ne doit pas modifier l’empreinte d’une recherche.
            fields.remove("copyManager");
            fields.remove("lastLogonDays");
            fields.remove("changedDays");
            fields.remove("pwdExpiry");
            fields.remove("accountExpiry");
        }
        value
    }

    /// Fiche ouverte par un lien ou un identifiant, et non une liste cherchée.
    fn single(&self) -> bool {
        self.relation.is_some() || self.request["op"] == "identity"
    }

    fn compare(&mut self, old: &Self) {
        if self.request != old.request || !old.warning.is_empty() || !self.warning.is_empty() {
            return;
        }
        let mut prior = old
            .rows
            .iter()
            .map(|r| (field(r, "id"), r))
            .collect::<BTreeMap<_, _>>();
        let mut added = 0;
        for (i, row) in self.rows.iter().enumerate() {
            match prior.remove(field(row, "id")) {
                None => {
                    added += 1;
                    self.changed.insert(i);
                }
                Some(before) if before != row && Self::stable(before) != Self::stable(row) => {
                    self.changed.insert(i);
                }
                _ => (),
            }
        }
        self.delta = format!(
            "Depuis le relevé du {} · Ajouts {} · Modifications {} · Absences dans cette recherche {}",
            old.when, added, self.changed.len() - added, prior.len()
        );
    }
}

fn rows(mut data: Value, op: &str, base: &str) -> Result<(Vec<Value>, String), String> {
    let branch = field(&data, "base");
    if field(&data, "op") != op || (!base.is_empty() && !branch.eq_ignore_ascii_case(base)) {
        return Err(INVALID.into());
    }
    let Value::Array(values) = data["rows"].take() else {
        return Err(INVALID.into());
    };
    let mut ids = BTreeSet::new();
    for row in &values {
        let valid_kind = match op {
            "tree" => matches!(field(row, "kind"), "ou" | "container"),
            _ => matches!(field(row, "kind"), "computer" | "user" | "group"),
        };
        if !valid_kind
            || field(row, "dn").is_empty()
            || field(row, "id").is_empty()
            || !ids.insert(field(row, "id").to_ascii_lowercase())
        {
            return Err(INVALID.into());
        }
    }
    let mut warning = field(&data, "warning").to_string();
    if data["partial"] == true && warning.is_empty() {
        warning = "Lecture partielle. Affinez la recherche avant de conclure à une absence.".into()
    }
    Ok((values, warning))
}

/// Fiche complète d’une ligne. L’objet rendu doit être celui qui a été demandé.
fn reread(row: &Value, read: &mut Read) -> Data {
    let req = json!({"action":"DirectoryBrowse","op":"detail","kind":row["kind"],"dn":row["dn"],"id":row["id"]});
    let (mut values, warning) = rows(read(&req)?, "detail", "")?;
    if values.len() != 1
        || ["kind", "dn", "id"]
            .iter()
            .any(|k| !field(&values[0], k).eq_ignore_ascii_case(field(row, k)))
    {
        return Err(INVALID.into());
    }
    let mut value = values.remove(0);
    value["localDate"] = json!(stamp());
    value["localWarning"] = json!(warning);
    Ok(value)
}

#[derive(Default)]
pub struct State {
    timings: timing::Session,
    health_sources: Option<health::live::Selection>,
    /// Dix relevés au plus par contrôleur. Ils partent avec la session et le compte.
    health_series: health::Series,
    unit_policy: Option<unit_policy::View>,
    recycle: recycle::Bin,
    tab: &'static str,
    branches: Vec<Branch>,
    tree_page: usize,
    tree_filter: String,
    pins: BTreeSet<usize>,
    branch: usize,
    history: Vec<Reading>,
    position: Option<usize>,
    selection: selection::Selection,
    columns: Value,
    preview: Option<usize>,
    detail: Option<Value>,
    membership: Option<Value>,
    link_batch: groups::LinkBatch,
    primary_observations: groups::PrimaryObservations,
    retirement: Option<retirement::Report>,
    edit_plan: Option<account_edit::Draft>,
    recent_ous: BTreeMap<String, crate::clock::Instant>,
    group_plan: Option<group_lifecycle::Draft>,
    arrival: Option<arrival::Arrival>,
    departure: Option<departure::Departure>,
    align: Option<align::Align>,
    listed: Option<listed::Listed>,
    /// Saisie gardée après un aperçu refusé, expiré ou à corriger.
    arrival_form: Value,
    pair: [Option<Value>; 2],
    groups: String,
    observations: Filter,
    observed_login: Option<String>,
    archive: Filter,
    pub(crate) allow_default: bool,
    ldap_comparison: Option<String>,
    directory_form: Value,
    records: Vec<Value>,
    /// Reçu dont l’action inverse est prête à être confirmée sur la fiche ouverte.
    undoing: Option<undo::Undoing>,
    desk: desk::Desk,
    hygiene: hygiene::Hygiene,
    gaps: ecarts::View,
    readings: u64,
    trail: related::Trail,
}
impl State {
    fn current(&self) -> Option<&Reading> {
        self.position.and_then(|i| self.history.get(i))
    }
    fn current_mut(&mut self) -> Result<&mut Reading, String> {
        self.position
            .and_then(|i| self.history.get_mut(i))
            .ok_or_else(|| STALE.into())
    }
    fn current_row(&self, i: usize) -> Result<&Value, String> {
        self.current()
            .and_then(|r| r.rows.get(i))
            .ok_or_else(|| STALE.into())
    }
    // Dernière observation par GUID parmi les recherches encore en mémoire.
    // Une ligne absente d’un relevé ultérieur n’est pas réputée supprimée.
    fn archived(&self) -> Vec<(usize, usize)> {
        let mut seen = BTreeSet::new();
        let mut matches = Vec::new();
        let terms = fold(&self.archive.text);
        for (i, reading) in self.history.iter().enumerate().rev() {
            for (j, row) in reading.rows.iter().enumerate() {
                if !seen.insert(field(row, "id").to_ascii_lowercase()) {
                    continue;
                }
                if !self.archive.facet.is_empty() && field(row, "kind") != self.archive.facet {
                    continue;
                }
                if matches_terms(&terms, row, &["dn", "account", "name", "display", "dns"]) {
                    matches.push((i, j));
                }
            }
        }
        matches
    }
    fn close(&mut self) {
        self.edit_plan = None;
        self.group_plan = None;
        self.membership = None;
        self.undoing = None;
        self.detail = None;
        self.preview = None;
        self.groups.clear()
    }
    /// Ce que `cancel_plans` abandonnerait, par type.
    pub(crate) fn waiting(&self) -> Vec<&'static str> {
        [
            (self.edit_plan.is_some(), "Modification d’un compte"),
            (self.group_plan.is_some(), "Création, déplacement ou suppression de groupe"),
            (self.membership.is_some(), "Changement d’appartenance"),
            (self.desk.pending.is_some(), "Entretien des données d’annuaire"),
            (self.retirement.as_ref().is_some_and(|r| r.armed()), "Retrait d’un compte ou d’une unité"),
            (self.selection.ready() || self.link_batch.ready(), "Série de modifications d’annuaire"),
        ]
        .into_iter()
        .filter_map(|(on, name)| on.then_some(name))
        .collect()
    }
    /// Tout ce qui était prêt à confirmer est à préparer de nouveau. Les
    /// fiches lues, la sélection, les relevés et le suivi des séries restent.
    pub(crate) fn cancel_plans(&mut self) -> bool {
        let mut dropped = self.edit_plan.take().is_some();
        dropped |= self.group_plan.take().is_some();
        dropped |= self.arrival_unready();
        dropped |= self.membership.take().is_some();
        dropped |= self.undoing.take().is_some();
        dropped |= self.desk.pending.take().is_some();
        dropped |= self.retirement.as_mut().is_some_and(|r| r.disarm());
        dropped |= self.selection.unready();
        dropped |= self.link_batch.unready();
        dropped
    }
    fn position(&mut self, i: usize, past: bool) -> Result<(), String> {
        let row = self.history.get_mut(i).ok_or(STALE)?;
        row.past = past;
        self.branch = row.branch;
        self.directory_form = row.request.clone();
        self.position = Some(i);
        self.selection = selection::Selection::default();
        self.tab = "search";
        self.close();
        if past {
            self.trail = related::Trail::default();
            self.reveal(self.branch);
        }
        Ok(())
    }
    fn search(
        &mut self,
        req: Value,
        read: &mut Read,
        reload: bool,
        relation: Option<String>,
    ) -> Result<(), String> {
        let branch = if relation.is_some() {
            self.branches
                .iter()
                .position(|b| b.live && b.dn.eq_ignore_ascii_case(field(&req, "base")))
                .unwrap_or(0)
        } else {
            self.branch
        };
        self.live_branch(branch)?;
        // Une liste collée se relit objet par objet, par GUID.
        let raw = if req["op"] == "ids" { listed::gather(&req, read)? } else { read(&req)? };
        let (mut rows, warning) = rows(raw, "list", field(&req, "base"))?;
        if req["op"] == "identity"
            && (rows.len() != 1
                || !warning.is_empty()
                || rows[0]["kind"] != req["kind"]
                || !field(&rows[0], "id").eq_ignore_ascii_case(field(&req, "id")))
        {
            return Err(GONE.into());
        }
        if let Some(target) = &relation {
            // Une recherche exacte peut aussi trouver un nom affiché homonyme.
            rows.retain(|row| field(row, "dn").eq_ignore_ascii_case(target));
            if rows.len() != 1 || req["kind"] == "group" && rows[0]["kind"] != "group" {
                return Err("Relation absente ou ambiguë. Relisez la fiche d’origine.".into());
            }
        }
        let bytes = rows.iter().map(|r| r.to_string().len()).sum();
        self.readings += 1;
        let mut list = Reading {
            when: stamp(),
            at: desk::now(),
            branch,
            request: req,
            relation,
            rows,
            warning,
            filter: Filter::default(),
            seq: self.readings,
            bytes,
            delta: String::new(),
            changed: BTreeSet::new(),
            past: false,
        };
        if let Some(old) = self
            .history
            .iter()
            .rev()
            .find(|r| r.request == list.request && r.relation == list.relation)
        {
            list.compare(old)
        }
        let mut preview = (list.relation.is_some() && !reload).then_some(0);
        if reload {
            let current = self.current().ok_or(STALE)?;
            list.filter = current.filter.clone();
            // Après un rechargement, l’index de ligne a pu changer. Ne garder
            // l’aperçu que si l’identité et le chemin sont toujours les mêmes.
            if let Some(selected) = self.preview.and_then(|i| current.rows.get(i)) {
                preview = list.rows.iter().position(|row| {
                    ["id", "kind", "dn"]
                        .iter()
                        .all(|k| field(row, k).eq_ignore_ascii_case(field(selected, k)))
                });
            }
        }
        let kept = reload.then(|| self.selection.reloaded(&list));
        if !reload {
            self.leave(list.single());
        }
        self.history.push(list);
        while self.history.len() > 1
            && (self.history.len() > HISTORY
                || self.history.iter().map(|r| r.bytes).sum::<usize>() > HISTORY_BYTES)
        {
            self.history.remove(0);
        }
        self.position(self.history.len() - 1, false)?;
        if let Some(kept) = kept {
            self.selection = kept;
        }
        self.preview = preview;
        Ok(())
    }
    /// Fiche d’une note : son type et son GUID. L’annuaire relu dit si elle existe encore.
    fn open_noted(&mut self, key: &str, read: &mut Read) -> Result<(), String> {
        let (kind, id) = key
            .split_once(':')
            .filter(|(kind, _)| matches!(*kind, "user" | "computer"))
            .ok_or(STALE)?;
        // Une note se rouvre depuis tout l’annuaire. Un refus laisse l’écran tel qu’il était.
        let branch = std::mem::replace(&mut self.branch, 0);
        let request = json!({"action":"DirectoryBrowse","op":"identity","id":id,"kind":kind});
        if let Err(reason) = self.search(request, read, false, None) {
            self.branch = branch;
            return Err(if reason == GONE {
                "Fiche absente de l’annuaire ou non lisible avec ce compte. La note est conservée."
                    .into()
            } else {
                reason
            });
        }
        self.preview = Some(0);
        self.details(read)
    }
    fn details(&mut self, read: &mut Read) -> Result<(), String> {
        self.membership = None;
        self.detail = None;
        self.groups.clear();
        let detail = reread(self.current_row(self.preview.ok_or(STALE)?)?, read)?;
        self.detail = Some(detail);
        Ok(())
    }
    /// Retrouve un objet par son identifiant AD, où qu’il soit rangé. Un nom ne
    /// suffit jamais.
    fn identify(&mut self, kind: &str, id: &Value, read: &mut Read) -> Result<(), String> {
        let request = json!({"action":"DirectoryBrowse","op":"identity","id":id,"kind":kind});
        let old = std::mem::replace(&mut self.branch, 0);
        if let Err(reason) = self.search(request, read, false, None) {
            self.branch = old;
            return Err(reason);
        }
        self.preview = Some(0);
        Ok(())
    }

    // La page ne désigne ni le compte ni son état. Seule la fiche relue
    // pour l’objet actuellement affiché peut alimenter la confirmation.
    fn recovery_object(&self) -> Option<Value> {
        let detail = self.detail.as_ref()?;
        let row = self.current_row(self.preview?).ok()?;
        if self.tab != "search"
            || self.live_branch(self.branch).is_err()
            || ["id", "kind", "dn"]
                .iter()
                .any(|k| !field(detail, k).eq_ignore_ascii_case(field(row, k)))
        {
            return None;
        }
        let mut object = json!({});
        for key in [
            "id", "dn", "kind", "account", "name", "enabled", "locked", "flags", "lockout",
        ] {
            object[key] = detail[key].clone();
        }
        Some(object)
    }

    pub(crate) fn recovery_request(&self, input: &Value) -> Result<Value, String> {
        let form = input
            .as_object()
            .filter(|v| v.len() == 1 || v.len() == 2 && v.contains_key("id"))
            .ok_or(REREAD)?;
        // Demandée d’un autre écran, une action nomme le compte qu’elle vise. Si une
        // autre fiche s’est ouverte entre-temps, rien ne part.
        if form
            .get("id")
            .is_some_and(|id| self.detail.as_ref().is_none_or(|d| d["id"] != *id))
        {
            return Err(REREAD.into());
        }
        let op = form.get("op").and_then(Value::as_str).ok_or(REREAD)?;
        if self.reviewing_links() {
            return self.link_request(op);
        }
        self.check_series_target(op)?;
        if crate::directory::account_edit::operation(op) == Some(op) {
            return self.edit_request(op);
        }
        if matches!(op, "groupCreate" | "groupDelete") {
            return self.group_request(op);
        }
        if op == "accountCreate" {
            return self.arrival_request();
        }
        if matches!(
            op,
            "groupAdd" | "groupRemove" | "passwordChange" | "passwordReset"
        ) {
            return self.management_request(op);
        }
        if !matches!(op, "accountEnable" | "accountUnlock") {
            return Err(REREAD.into());
        }
        let object = self
            .recovery_object()
            .filter(|o| crate::directory::recovery::eligible(op, o))
            .ok_or(REREAD)?;
        Ok(json!({"action":"DirectoryRecover","operation":op,"object":object}))
    }

    fn recover(&mut self, input: &Value, query: &mut Read) -> Data {
        let request = self.recovery_request(input)?;
        let result = query(&request);
        if result.as_ref().is_ok_and(|v| v["cancelled"] == true) {
            return result;
        }
        self.membership = None;
        // Consommer l’état confirmé même en cas d’erreur de transport. Les
        // lignes de la liste gardent leur date et leurs filtres d’origine.
        self.detail = None;
        self.groups.clear();
        self.current_mut()?.past = true;
        let receipt = intervention_receipt(result);
        let failed = receipt["refused"] == true;
        let mut verified = !failed && receipt["verified"] == true;
        let mut message = field(&receipt, "message").to_owned();
        if message.is_empty() || !receipt["verified"].is_boolean() {
            verified = false;
            message =
                "Résultat non confirmé. Vérifiez le compte dans l’annuaire avant de réessayer."
                    .into();
        }
        if verified {
            let (key, expected) = if request["operation"] == "accountEnable" {
                ("enabled", true)
            } else {
                ("locked", false)
            };
            if let Err(reason) = self.details(query) {
                verified = false;
                message = format!(
                    "Relecture du compte impossible. {reason} Vérifiez son état dans l’annuaire."
                );
            } else if request["action"] == "DirectoryPassword" {
                verified = self.after_password(&request, &receipt, &mut message);
            } else if request["action"] == "DirectoryMembership" {
                let row = self.detail.as_ref().ok_or(REREAD)?;
                let (list, target) = if row["kind"] == "group" {
                    ("members", &request["object"])
                } else {
                    ("groups", &request["group"])
                };
                if management::contains(row, list, field(target, "dn"))
                    .is_some_and(|present| present != (request["operation"] == "groupAdd"))
                {
                    verified = false;
                    self.close();
                    message.push_str(" La nouvelle fiche contredit le contrôleur d’écriture. Actualisez après réplication, sans relancer la modification.");
                }
            } else if request["action"] == "DirectoryRecover"
                && !self.detail.as_ref().is_some_and(|row| {
                    row[key] == expected
                        && field(row, "account")
                            .eq_ignore_ascii_case(field(&request["object"], "account"))
                })
            {
                verified = false;
                message = "La nouvelle fiche ne permet pas de confirmer le résultat. Actualisez la liste et vérifiez le compte.".into();
            }
        }
        if request["action"] == "DirectoryPassword" && !failed {
            self.arrival_password(&request, verified);
        }
        if !verified {
            self.close();
        }
        Ok(json!({"message":message,"verified":verified,"failed":failed}))
    }

    fn run_inner(
        &mut self,
        input: &Value,
        hosts: &[Value],
        selected: &[usize],
        query: &mut Read,
    ) -> Data {
        let first = self.branches.is_empty();
        if first {
            self.branches.push(Branch {
                name: crate::enterprise::active().label.clone(),
                live: true,
                ..Default::default()
            });
            self.tab = "search";
        }
        let index = Index::new(hosts);
        let mut response = json!({});
        let op = field(input, "op");
        let health_sources = self.health_sources.take();
        if op != "open" {
            self.ldap_comparison = None;
        }
        if first && op == "open" && self.allow_default {
            self.allow_default = false;
            if let Some(message) = self.resume_default(query) {
                response["message"] = json!(message);
            }
        }
        if !matches!(
            op,
            "open" | "adRetireExport" | "adRetireDisable" | "adRetireUndo" | "adRetireLeaf"
        ) {
            self.retirement = None;
        }
        if !desk::handles(op) && op != "open" {
            self.desk.pending = None;
        }
        let edit = crate::directory::account_edit::operation(op);
        if edit != Some(op) && !matches!(op, "open" | "adDraftNext") && !self.selection.in_series()
        {
            self.edit_plan = None;
        }
        if !matches!(op, "groupCreate" | "groupDelete" | "open") {
            self.group_plan = None;
        }
        if op != "open" && !arrival::handles(op) {
            self.arrival_unready();
        }
        if op != "open" {
            self.undoing = None;
        }
        match op {
            "openObject" if self.selection.in_series() || self.reviewing_links() => {
                return Err(SERIES.into());
            }
            _ if self.reviewing_links() && !matches!(op, "open" | "clear") => {
                response = self.links_action(input, query)?;
                self.sync_arrival();
                self.sync_departure();
                self.sync_align();
            }
            _ if self.selection.in_series() && !matches!(op, "open" | "clear") => {
                response = self.series_action(input, query)?;
            }
            "adCheckpointReview" | "adCheckpointRecall" | "adCheckpointForget" => {
                response = self.checkpoint_control(input, query)?
            }
            "adPick" | "adOnly" | "adUnpick" | "adPlanEnable"
            | "adPlanUnlock" | "adPlanExpiry" | "adPlanDisable" | "adPlanForceChange" => {
                self.selection_action(input, &index)?
            }
            "adColumnsSave" | "adColumnsLoad" | "adColumnsUse" | "adColumnsDelete"
            | "adColumnsRestore" => response = self.columns_action(input, query)?,
            "adTimingsClear" | "adTimingsExport" if self.tab == "history" => {
                if op == "adTimingsClear" {
                    self.timings.clear();
                } else {
                    response["export"] = json!(self.timings.report(false));
                }
            }
            "adGaps" | "adGapsShow" | "adGapsSource" | "adGapsRead" | "adGapsHosts" => {
                response = self.gaps_action(op, input, hosts, selected, query)?
            }
            "adTimeline" => response = self.timeline(&desk::fetch(query)?.1)?,
            "adReport" => response = self.export_report(input, &index)?,
            "cancelEditPlan" => self.edit_plan = None,
            "adPrepareDraft" => self.prepare_draft(input, query)?,
            "adDraftNext" => self.draft_next(input, query)?,
            "recycleRestore" => response = self.execute_restore(input, query)?,
            "adRecycle" | "adRecycleRead" | "prepareRecycleRestore" => {
                self.recycle_action(op, input, query)?;
                if op == "adRecycleRead" {
                    response["message"] = json!(self.recycle_said());
                }
            }
            _ if edit == Some(op) => response = self.execute_edit(input, query)?,
            _ if edit.is_some() => self.prepare_edit(input, query)?,
            _ if desk::handles(op) => response = self.desk_action(op, input, query, &index)?,
            "prepareGroupCreate" | "prepareGroupDelete" => self.prepare_group(input, query)?,
            _ if arrival::handles(op) => response = self.arrival_action(op, input, query)?,
            _ if align::handles(op) => response = self.align_action(op, input, query)?,
            _ if listed::handles(op) => response = self.list_action(op, input, query)?,
            _ if departure::handles(op) => response = self.departure_action(op, input, &index, query)?,
            "cancelGroupPlan" => self.group_plan = None,
            "groupCreate" | "groupDelete" => response = self.execute_group(input, query)?,
            "open" => (),
            "search" | "observations" | "comparison" | "history" | "archive" => {
                self.tab = match op {
                    "archive" => "archive",
                    "observations" => "observations",
                    "comparison" => "comparison",
                    "history" => "history",
                    _ => "search",
                };
            }
            "clear" => {
                *self = Self::default();
                return self.run_inner(&json!({"op":"open"}), hosts, selected, query);
            }
            "tree" | "treeToggle" | "treePage" | "treeFilter" | "treeFold" | "treeReveal"
            | "branch" => self.navigate_tree(op, input, query)?,
            "pin" => {
                self.live_branch(self.branch)?;
                if !self.pins.remove(&self.branch) {
                    self.pins.insert(self.branch);
                }
            }
            "ldapSearch" | "ldapPreview" => self.ldap_search(input, query)?,
            "adRetireUnit" | "adRetireAccount" | "adRetireExport" | "adRetireDisable"
            | "adRetireUndo" | "adRetireLeaf" => {
                response = self.retirement_action(input, &index, query)?;
            }
            "adLinkQueue" | "adLinkBoard" => response = self.links_action(input, query)?,
            "groupLookup" | "manageRelation" => self.lookup_member(input, query)?,
            "cancelGroup" => self.membership = None,
            "list" | "find" => {
                let kind = field(input, "kind");
                if !matches!(kind, "all" | "computer" | "user" | "group") {
                    return Err("Choisissez un type d’objet.".into());
                }
                let text = if op == "list" {
                    ""
                } else {
                    field(input, "query")
                };
                let prefix = op == "find" && field(input, "match") == "prefix";
                if op == "find" && (text.is_empty() || prefix && text.chars().count() < 2) {
                    return Err("Saisissez un compte ou un nom, avec au moins deux caractères en mode préfixe.".into());
                }
                let request = json!({"action":"DirectoryBrowse","op":"list","base":self.branches[self.branch].dn,"kind":kind,
                    "query":text,"prefix":prefix,"recursive":field(input,"recursive")=="1"});
                self.search(request, query, false, None)?
            }
            "adTeam" | "adGroupUse" => self.related_action(op, input, query)?,
            "adCardBack" => self.card_back(query)?,
            "adCardList" => self.card_list()?,
            "findGroup" | "findMember" | "findManager" => {
                let detail = self
                    .detail
                    .as_ref()
                    .filter(|_| self.tab == "search")
                    .ok_or(STALE)?;
                let (dn, kind) = if op == "findManager" {
                    (field(detail, "manager"), "all")
                } else {
                    let (attribute, kind) = if op == "findGroup" {
                        ("groups", "group")
                    } else if detail["kind"] == "group" {
                        ("members", "all")
                    } else {
                        return Err(STALE.into());
                    };
                    (
                        groups::named(detail, attribute, field(input, "key")).ok_or(STALE)?,
                        kind,
                    )
                };
                let (name, parent) = relations::target(dn).ok_or(STALE)?;
                let req = json!({"action":"DirectoryBrowse","op":"list","base":parent,"kind":kind,
                    "query":name,"prefix":false,"recursive":false});
                self.search(req, query, false, Some(dn.to_owned()))?
            }
            // Ctrl + K et un lien arrivent ici avec un identifiant.
            "openObject" => {
                let (kind, id) = field(input, "key")
                    .split_once(':')
                    .filter(|(kind, _)| matches!(*kind, "computer" | "user" | "group"))
                    .ok_or(STALE)?;
                self.identify(kind, &json!(id), query)?;
                self.details(query)?
            }
            "refresh" => {
                let reading = self.current().ok_or(STALE)?;
                self.search(
                    reading.request.clone(),
                    query,
                    true,
                    reading.relation.clone(),
                )?
            }
            "historyItem" => self.position(key(input)?, true)?,
            "archiveFilter" => self.archive = Filter::read(input),
            "archiveRow" => {
                let (record, item) = field(input, "key").split_once('/').ok_or(STALE)?;
                let i = record.parse::<usize>().map_err(|_| STALE)?;
                let j = item.parse::<usize>().map_err(|_| STALE)?;
                self.history
                    .get(i)
                    .and_then(|r| r.rows.get(j))
                    .ok_or(STALE)?;
                self.position(i, true)?;
                self.preview = Some(j)
            }
            "filter" => {
                self.current_mut()?.filter = Filter::read(input);
                self.close()
            }
            "peek" => {
                let i = key(input)?;
                self.current_row(i)?;
                self.close();
                self.preview = Some(i)
            }
            "detail" => self.details(query)?,
            "adPolicy" => self.account_policy(input, query)?,
            "adPolicyCompare" => self.compare_policy(input)?,
            "adDelegation" => {
                let acl = self.read_delegation(input, query)?;
                if let Some(detail) = self.detail.as_mut().filter(|_| acl["at"].is_string()) {
                    detail["aclAt"] = acl["at"].clone();
                }
                response["acl"] = acl
            }
            "adUnitPolicy" | "adUnitCompare" => self.unit_policy(op, input, query)?,
            "adFieldRead" => {
                let reading = self.read_field(input, query)?;
                let (message, established) = account_edit::reading::notice(&reading);
                response["message"] = json!(message);
                if !established {
                    response["verified"] = json!(false);
                }
                response["fieldRead"] = reading;
            }
            "adHealthLive" => {
                response["health"] = health_sources.ok_or(STALE)?.run(input, query)?
            }
            "adHealthCompare" => response["health"] = health::evidence::compare(input, query)?,
            "adHealth" => response["health"] = health::read(input, query)?,
            "nestedGroups" => self.nested_groups(input, query)?,
            "compareNested" => self.compare_nested(input, query)?,
            "explainGroup" => self.explain_group(input, query)?,
            "lockouts" => self.lockouts(input, query)?,
            "lastLogons" => self.last_logons(input, query)?,
            "adChanges" => self.authors(input, query)?,
            "adHygiene" | "adHygieneUnit" | "adHygieneProbe" | "adAccountReview" => {
                response = self.hygiene_action(input, query, &index)?
            }
            "saveCard" | "saveSearch" | "records" | "reviewRecord" | "forgetRecord" | "recordA"
            | "recordB" | "reopenSearch" | "checkRecord" | "undoRecord" => {
                response = self.workspace_action(op, input, query)?;
            }
            "accountEnable" | "accountUnlock" | "groupAdd" | "groupRemove" | "passwordChange"
            | "passwordReset" => response = self.recover(input, query)?,
            "groups" => self.groups = field(input, "filter").chars().take(175).collect(),
            "close" => self.close(),
            "compareA" | "compareB" => {
                if self.tab != "search" || input.as_object().map(|o| o.len()) != Some(1) {
                    return Err(STALE.into());
                }
                let row = self.detail.as_ref().ok_or(STALE)?;
                // Ne conserver que les éléments de comparaison de la fiche relue.
                // Les membres, états de compte et données de dépannage restent hors de A et B.
                self.pair[usize::from(op == "compareB")] = Some(json!({
                    "id":row["id"], "name":row["name"], "kind":row["kind"], "dn":row["dn"],
                    "groups":row["groups"], "groupsPartial":row["groupsPartial"],
                    "groupsDoubt":row["groupsDoubt"], "localDate":row["localDate"]
                }));
                if self.pair.iter().all(Option::is_some) {
                    self.tab = "comparison"
                }
            }
            "forgetA" | "forgetB" => self.pair[usize::from(op == "forgetB")] = None,
            "observeFilter" => {
                if field(input, "exact") != "1" {
                    self.observed_login = None;
                }
                self.observations = Filter::read(input);
            }
            "observePage" => self.observations.page = key(input)?,
            "observeDetach" => {
                if self.tab != "observations" || self.observed_login.is_none() {
                    return Err(STALE.into());
                }
                self.observations.selected = false;
                self.observations.page = 0;
            }
            "noteOpen" => self.open_noted(field(input, "key"), query)?,
            "prefillUser" | "prefillComputer" => {
                let (name, kind) = if op == "prefillComputer" {
                    let i = key(input)?;
                    if !index.eligible(i) {
                        return Err(STALE.into());
                    }
                    let host = &hosts[i];
                    let name = field(host, "name");
                    (
                        if name.is_empty() {
                            field(host, "fqdn")
                        } else {
                            name
                        }
                        .to_owned(),
                        "computer",
                    )
                } else {
                    let login = if input.get("key").is_some() {
                        account(field(input, "key"))
                    } else {
                        self.observed_login.clone()
                    }
                    .ok_or(STALE)?;
                    if !index.people.contains_key(&login) {
                        return Err(STALE.into());
                    }
                    (login, "user")
                };
                if name.is_empty() || name.chars().count() > 128 {
                    return Err(
                        "Indiquez un nom de 128 caractères au maximum dans l’annuaire.".into(),
                    );
                }
                self.directory_form =
                    json!({"kind":kind,"query":name,"recursive":true,"prefix":false});
                self.branch = 0;
                self.tab = "search";
                self.position = None;
                self.trail = related::Trail::default();
                self.close();
            }
            "observed" => {
                let name = account(field(input, "key")).ok_or(STALE)?;
                if !index.people.contains_key(&name) {
                    return Err(STALE.into());
                }
                self.observed_login = Some(name);
                self.observations = Filter {
                    selected: self.observations.selected,
                    ..Filter::default()
                };
                self.tab = "observations";
            }
            "focus" | "focusRow" | "focusObservations" => {
                let positions = match op {
                    "focusObservations" => self
                        .visible_observations(&index, selected)
                        .into_iter()
                        .filter(|i| {
                            index.transferable(
                                *i,
                                &self.observations,
                                self.observed_login.as_deref(),
                            )
                        })
                        .collect::<BTreeSet<_>>(),
                    "focusRow" => index
                        .link(
                            self.detail
                                .as_ref()
                                .unwrap_or(self.current_row(self.preview.ok_or(STALE)?)?),
                        )
                        .indices
                        .into_iter()
                        .collect(),
                    _ => self
                        .selection
                        .visible(self.current().ok_or(STALE)?, &index)
                        .into_iter()
                        .flat_map(|(_, link)| link.indices)
                        .collect(),
                };
                if positions.is_empty() {
                    return Err("Aucune correspondance WAPT sûre pour ce filtre.".into());
                }
                response["focus"] = json!(positions);
                response["label"] = json!(if op == "focusObservations" {
                    "Observations WAPT"
                } else {
                    "Annuaire · Correspondances WAPT"
                });
            }
            "saveList" | "adSaveSelection" => {
                let reading = self.current().ok_or(STALE)?;
                let filtered = if op == "adSaveSelection" {
                    self.selection.chosen(reading, &index)
                } else {
                    self.selection.visible(reading, &index)
                };
                if filtered.is_empty() {
                    return Err("Aucun résultat à enregistrer.".into());
                }
                let mut out = String::from("Consultation Active Directory · ");
                out.push_str(&reading.when);
                out.push_str("\r\n");
                if !reading.warning.is_empty() {
                    out.push_str("Résultat partiel\r\n")
                }
                out.push_str("Type\tNom\tCompte\tÉtat\tPostes WAPT\r\n");
                for (i, link) in filtered {
                    let r = &reading.rows[i];
                    let _ = write!(
                        out,
                        "{}\t{}\t{}\t{}\t{}\r\n",
                        kind(r),
                        cell(field(r, "name")),
                        cell(field(r, "account")),
                        status(r),
                        link.indices.len()
                    );
                }
                response["export"] = json!(out)
            }
            _ => return Err("Commande de consultation inconnue.".into()),
        }
        // Un constat importé garde ses propres dates : il ne compte pas comme un relevé de la session.
        if response["health"].is_object() && response["health"]["reportDate"].is_null() {
            self.health_series.push(&response["health"]);
        }
        response["html"] = json!(self.render(&index, selected, &response));
        self.desk.timeline = None;
        if self.desk.loaded() {
            response["supervisionBridge"] = self.desk.supervision_bridge();
        }
        if let Some(values) = response.as_object_mut() {
            self.health_sources = values
                .get("health")
                .and_then(health::live::Selection::capture);
            // Lectures ponctuelles. Seul le rendu les a reçues.
            values.remove("health");
            values.remove("acl");
            values.remove("fieldRead");
        }
        Ok(response)
    }
    fn visible_observations(&self, index: &Index, selected: &[usize]) -> Vec<usize> {
        index.observations(selected, &self.observations, self.observed_login.as_deref())
    }
}
/// Relevé de liens où une absence ne prouve rien, parce que la liste est
/// incomplète, masquée ou que son droit de lecture reste indéterminé.
fn uncertain(row: &Value, key: &str) -> bool {
    row[format!("{key}Partial")] != false
        || !row[key].is_array()
        || row[format!("{key}Doubt")].is_string()
}
fn kind(v: &Value) -> &'static str {
    match field(v, "kind") {
        "computer" => "Poste",
        "user" => "Utilisateur",
        "group" => "Groupe",
        _ => "Unité",
    }
}
fn status(v: &Value) -> &'static str {
    match v["enabled"].as_bool() {
        Some(true) => "Activé",
        Some(false) => "Désactivé",
        None => "–",
    }
}
fn cell(v: &str) -> String {
    let sanitized = v.replace(['\r', '\n', '\t'], " ");
    if sanitized.trim_start().starts_with(['=', '+', '-', '@']) {
        format!("'{sanitized}")
    } else {
        sanitized
    }
}
#[cfg(test)]
mod tests;
