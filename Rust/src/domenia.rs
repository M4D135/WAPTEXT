//! Explorateur AD et rapprochement avec le parc WAPT déjà chargé.
//! Les résultats, filtres et mémoires de navigation sont propres à la fenêtre
//! et à son identité. Une intervention confirmée consomme la fiche détaillée.
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use time::OffsetDateTime;

mod relations;
mod render;
mod tree;
pub(crate) use relations::account;
use relations::{Index, Link};

type Data = Result<Value, String>;
type Read<'a> = dyn FnMut(&Value) -> Data + 'a;
const STALE: &str = "La liste a changé. Sélectionnez de nouveau l’élément.";
const REREAD: &str = "Relisez la fiche du compte et vérifiez son état avant toute intervention.";
const INVALID: &str = "La réponse de l’annuaire ne correspond pas à la demande.";
const SIZE: usize = 40;
const HISTORY: usize = 40;
const HISTORY_BYTES: usize = 12 * 1024 * 1024;

fn field<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("").trim()
}
fn key(v: &Value) -> Result<usize, String> {
    field(v, "key").parse().map_err(|_| STALE.to_string())
}
fn stamp() -> String {
    let now = OffsetDateTime::now_utc();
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
}
#[derive(Default, Clone)]
struct Filter {
    text: String,
    facet: String,
    page: usize,
    selected: bool,
    sort: String,
}
impl Filter {
    fn read(v: &Value) -> Self {
        Self {
            text: field(v, "filter").chars().take(200).collect(),
            facet: field(v, "facet").to_owned(),
            selected: field(v, "selection") == "1",
            sort: field(v, "sort").to_owned(),
            page: 0,
        }
    }
}
struct Reading {
    request: Value,
    relation: Option<String>,
    when: String,
    branch: usize,
    rows: Vec<Value>,
    warning: String,
    filter: Filter,
    bytes: usize,
    delta: String,
    changed: BTreeSet<usize>,
    past: bool,
}
impl Reading {
    fn filtered(&self, index: &Index) -> Vec<(usize, Link)> {
        let needle = fold(&self.filter.text);
        let mut items = Vec::new();
        for (i, row) in self.rows.iter().enumerate() {
            if !matches_terms(&needle, row, &["name", "display", "account", "dns", "dn"]) {
                continue;
            }
            let link = index.link(row);
            let visible = match self.filter.facet.as_str() {
                "linked" => !link.indices.is_empty(),
                "missing" => {
                    field(row, "kind") == "computer" && link.indices.is_empty() && !link.ambiguous
                }
                "review" => link.mismatch || link.ambiguous,
                "disabled" => row["enabled"] == false,
                "locked" => row["kind"] == "user" && row["locked"] == true,
                "pwdExpired" => row["kind"] == "user" && row["pwdExpired"] == true,
                "mustChange" => row["kind"] == "user" && row["mustChange"] == true,
                "expired" | "soon" => {
                    row["kind"] == "user" && row["accountExpiry"] == self.filter.facet
                }
                "changed" => self.changed.contains(&i),
                "user" | "group" | "computer" => self.filter.facet == field(row, "kind"),
                _ => true,
            };
            if visible {
                items.push((i, link))
            }
        }
        let k = match self.filter.sort.as_str() {
            "account" => "account",
            "kind" => "kind",
            _ => "name",
        };
        if self.filter.sort == "count" {
            items.sort_by_key(|(_, l)| std::cmp::Reverse(l.indices.len()))
        } else {
            items.sort_by_cached_key(|(i, _)| fold(field(&self.rows[*i], k)))
        }
        items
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
                Some(before) if before != row => {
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

#[derive(Default)]
pub struct State {
    tab: &'static str,
    branches: Vec<Branch>,
    tree_page: usize,
    tree_filter: String,
    pins: BTreeSet<usize>,
    branch: usize,
    history: Vec<Reading>,
    position: Option<usize>,
    preview: Option<usize>,
    detail: Option<Value>,
    pair: [Option<Value>; 2],
    groups: String,
    observations: Filter,
    observed_login: Option<String>,
    archive: Filter,
    directory_form: Value,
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
        self.detail = None;
        self.preview = None;
        self.groups.clear()
    }
    fn position(&mut self, i: usize, past: bool) -> Result<(), String> {
        let row = self.history.get_mut(i).ok_or(STALE)?;
        row.past = past;
        self.branch = row.branch;
        self.directory_form = row.request.clone();
        self.position = Some(i);
        self.tab = "search";
        self.close();
        if past {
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
        let raw = read(&req)?;
        let (mut rows, warning) = rows(raw, "list", field(&req, "base"))?;
        if let Some(target) = &relation {
            // Une recherche exacte peut aussi trouver un nom affiché homonyme.
            rows.retain(|row| field(row, "dn").eq_ignore_ascii_case(target));
            if rows.len() != 1 || req["kind"] == "group" && rows[0]["kind"] != "group" {
                return Err("Relation absente ou ambiguë. Relisez la fiche d’origine.".into());
            }
        }
        let bytes = rows.iter().map(|r| r.to_string().len()).sum();
        let mut list = Reading {
            when: stamp(),
            branch,
            request: req,
            relation,
            rows,
            warning,
            filter: Filter::default(),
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
        self.history.push(list);
        while self.history.len() > 1
            && (self.history.len() > HISTORY
                || self.history.iter().map(|r| r.bytes).sum::<usize>() > HISTORY_BYTES)
        {
            self.history.remove(0);
        }
        self.position(self.history.len() - 1, false)?;
        self.preview = preview;
        Ok(())
    }
    fn details(&mut self, read: &mut Read) -> Result<(), String> {
        self.detail = None;
        self.groups.clear();
        let current = self.current_row(self.preview.ok_or(STALE)?)?;
        let req = json!({"action":"DirectoryBrowse","op":"detail","kind":current["kind"],"dn":current["dn"],"id":current["id"]});
        let (mut values, warning) = rows(read(&req)?, "detail", "")?;
        if values.len() != 1
            || ["kind", "dn", "id"]
                .iter()
                .any(|k| !field(&values[0], k).eq_ignore_ascii_case(field(current, k)))
        {
            return Err(INVALID.into());
        }
        let mut value = values.remove(0);
        value["localDate"] = json!(stamp());
        value["localWarning"] = json!(warning);
        self.detail = Some(value);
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
        let form = input.as_object().filter(|v| v.len() == 1).ok_or(REREAD)?;
        let op = form.get("op").and_then(Value::as_str).ok_or(REREAD)?;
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
        // Consommer l’état confirmé même en cas d’erreur de transport. Les
        // lignes de la liste gardent leur date et leurs filtres d’origine.
        self.detail = None;
        self.groups.clear();
        self.current_mut()?.past = true;
        // Une erreur d’appel et une modification sans relecture concluante
        // méritent deux constats distincts, sans analyser le texte de l’erreur.
        let result = query(&request);
        let failed = result.is_err();
        let receipt = result.unwrap_or_else(|e| json!({"message":e,"verified":false}));
        let mut verified = receipt["verified"].as_bool() == Some(true);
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
            } else if !self.detail.as_ref().is_some_and(|row| {
                row[key] == expected
                    && field(row, "account")
                        .eq_ignore_ascii_case(field(&request["object"], "account"))
            }) {
                verified = false;
                message = "La nouvelle fiche ne permet pas de confirmer le résultat. Actualisez la liste et vérifiez le compte.".into();
            }
        }
        if !verified {
            self.close();
        }
        Ok(json!({"message":message,"verified":verified,"failed":failed}))
    }

    pub fn run(
        &mut self,
        input: &Value,
        hosts: &[Value],
        selected: &[usize],
        query: &mut Read,
    ) -> Data {
        if self.branches.is_empty() {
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
        match op {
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
                return self.run(&json!({"op":"open"}), hosts, selected, query);
            }
            "tree" | "treeToggle" | "treePage" | "treeFilter" | "treeFold" | "treeReveal"
            | "branch" => self.navigate_tree(op, input, query)?,
            "pin" => {
                self.live_branch(self.branch)?;
                if !self.pins.remove(&self.branch) {
                    self.pins.insert(self.branch);
                }
            }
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
            "findGroup" | "findMember" => {
                let detail = self
                    .detail
                    .as_ref()
                    .filter(|_| self.tab == "search")
                    .ok_or(STALE)?;
                let (attribute, kind) = if op == "findGroup" {
                    ("groups", "group")
                } else if detail["kind"] == "group" {
                    ("members", "all")
                } else {
                    return Err(STALE.into());
                };
                let dn = detail[attribute]
                    .get(key(input)?)
                    .and_then(Value::as_str)
                    .ok_or(STALE)?;
                let (name, parent) = relations::target(dn).ok_or(STALE)?;
                let req = json!({"action":"DirectoryBrowse","op":"list","base":parent,"kind":kind,
                    "query":name,"prefix":false,"recursive":false});
                self.search(req, query, false, Some(dn.to_owned()))?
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
            "archivePage" => self.archive.page = key(input)?,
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
            "page" => {
                self.current_mut()?.filter.page = key(input)?;
                self.close()
            }
            "peek" => {
                let i = key(input)?;
                self.current_row(i)?;
                self.close();
                self.preview = Some(i)
            }
            "detail" => self.details(query)?,
            "accountEnable" | "accountUnlock" => response = self.recover(input, query)?,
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
                    "localDate":row["localDate"]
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
                        .current()
                        .ok_or(STALE)?
                        .filtered(&index)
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
            "saveList" => {
                let reading = self.current().ok_or(STALE)?;
                let filtered = reading.filtered(&index);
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
        response["html"] = json!(self.render(&index, selected, &response));
        Ok(response)
    }
    fn visible_observations(&self, index: &Index, selected: &[usize]) -> Vec<usize> {
        index.observations(selected, &self.observations, self.observed_login.as_deref())
    }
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
        None => "—",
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
