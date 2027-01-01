//! Comparaison locale des lectures. Une absence n'est jamais une suppression.
use super::*;
use crate::directory::{beneath, split_dn};
use crate::domenia::selection::report::{alert_flags, ALERTS};
use crate::domenia::{facts, relations};
use crate::feuille::{self, Sheet};

/// Deux copies, ou deux unités de la copie d’arrivée quand `pair` est choisi.
pub(super) struct View {
    before: usize,
    after: usize,
    pair: Option<[String; 2]>,
    term: String,
    what: String,
    unit: String,
    pub(super) managers: bool,
    manager: String,
}
impl Default for View {
    fn default() -> Self {
        Self {
            before: 1,
            after: 0,
            pair: None,
            term: String::new(),
            what: String::new(),
            unit: String::new(),
            managers: false,
            manager: String::new(),
        }
    }
}
const PAIR: &str = "Choisissez deux unités différentes, dont aucune ne contient l’autre.";

/// Unités présentes dans les chemins des objets, avec leurs parentes.
fn units(copies: &[&Value]) -> Vec<String> {
    let mut found = BTreeMap::new();
    for copy in copies {
        for row in list(copy, "rows") {
            let mut dn = field(row, "dn");
            while let Some((_, parent)) = split_dn(dn) {
                let scope = &crate::enterprise::active().scope;
                if parent.eq_ignore_ascii_case(scope)
                    || !beneath(parent, scope)
                    || found.insert(parent.to_lowercase(), parent.to_owned()).is_some()
                {
                    break;
                }
                dn = parent;
            }
        }
    }
    let mut found = found.into_values().collect::<Vec<_>>();
    // L’arbre se lit de la racine vers les feuilles.
    found.sort_by_cached_key(|dn| fold(&place(dn)));
    found
}
/// Chemin court, sans la racine commune.
fn place(dn: &str) -> String {
    let names = [relations::unit(dn), relations::segment(dn)];
    names.into_iter().filter(|n| !n.is_empty()).collect::<Vec<_>>().join(" › ")
}

/// Seul un responsable lisible dans le périmètre vaut comme filtre.
/// Une ancienne copie ou une valeur masquée ne prouve aucune suppression.
fn manager(row: &Value) -> &str {
    let dn = field(row, "manager");
    if row["kind"] == "user" && relations::target(dn).is_some() { dn } else { "" }
}
fn manager_options(s: &mut String, copies: &[&Value], selected: &str) {
    let mut choices = BTreeMap::new();
    let mut missing = false;
    for row in copies.iter().flat_map(|c| list(c, "rows")).filter(|r| r["kind"] == "user") {
        let dn = field(row, "manager");
        if let Some((name, parent)) = relations::target(dn) {
            // Deux responsables homonymes restent deux choix distincts.
            choices.entry(dn.to_lowercase()).or_insert_with(|| (dn.to_owned(), format!("{name} · {parent}")));
        } else {
            missing = true;
        }
    }
    if !choices.is_empty() {
        let all = (String::new(), "Tous les responsables".to_owned());
        options(s, "manager", "Responsable", selected, std::iter::once(all).chain(choices.into_values()));
    }
    if missing {
        s.push_str("<small>Responsable inconnu pour certains comptes. Le filtre ne retient que les liens lus dans au moins une des copies.</small>");
    }
}

impl View {
    pub(super) fn reset(&mut self, managers: bool) {
        *self = Self { managers, ..Self::default() };
    }
    pub(super) fn select(&mut self, d: &Value, input: &Value) -> Result<(), String> {
        let n = list(d, "snapshots").len();
        let choice = |k| {
            field(input, k)
                .parse::<usize>()
                .ok()
                .filter(|i| *i < n)
                .ok_or(STALE)
        };
        let after = choice("after")?;
        let what = field(input, "what");
        let wanted = field(input, "manager");
        if !wanted.is_empty() && (!self.managers || relations::target(wanted).is_none()) {
            return Err(STALE.into());
        }
        if !what.is_empty() && !(self.managers && what == "manager")
            && !WHATS.iter().any(|(k, _)| *k == what) && !FIELDS.iter().any(|(k, _)| *k == what)
        {
            return Err(STALE.into());
        }
        let known = |copies: &[&Value], dn: &str| units(copies).iter().any(|u| u == dn);
        let copy = &d["snapshots"][after];
        let mut next = Self {
            after,
            term: field(input, "term").chars().take(128).collect(),
            what: what.to_owned(),
            managers: self.managers,
            ..Self::default()
        };
        if input.get("left").is_some() || input.get("right").is_some() {
            let pair = ["left", "right"].map(|k| field(input, k).to_owned());
            if !pair.iter().all(|dn| known(&[copy], dn)) {
                return Err(STALE.into());
            }
            if beneath(&pair[0], &pair[1]) || beneath(&pair[1], &pair[0]) {
                return Err(PAIR.into());
            }
            next.before = self.before;
            next.pair = Some(pair);
        } else {
            next.before = if n < 2 { 1 } else { choice("before")? };
            if next.before == after {
                return Err("Choisissez deux copies différentes.".into());
            }
            next.unit = field(input, "unit").to_owned();
            // Une unité absente du nouveau couple ne garde pas un filtre vide de sens.
            if !next.unit.is_empty() && !known(&[&d["snapshots"][next.before], copy], &next.unit) {
                next.unit.clear();
            }
        }
        if !wanted.is_empty() {
            let from = if next.pair.is_some() { &Value::Null } else { &d["snapshots"][next.before] };
            let old = list(from, "rows");
            // Conserver l’orthographe vraiment lue dans les copies, jamais celle du formulaire.
            let key = wanted.to_lowercase();
            next.manager = old.iter().chain(list(copy, "rows")).map(manager)
                .find(|dn| dn.to_lowercase() == key).ok_or(STALE)?.to_owned();
        }
        *self = next;
        Ok(())
    }
}

const WHATS: &[(&str, &str)] = &[
    ("added", "Nouveaux dans la lecture"),
    ("missing", "Absents à l’arrivée"),
    ("outside", "Hors du périmètre lu d’un côté"),
    ("changed", "Modifiés"),
    ("moved", "Déplacés"),
    ("warning", "Identités à contrôler"),
];
const FIELDS: &[(&str, &str)] = &[
    ("kind", "Type"),
    ("name", "Nom"),
    ("account", "Compte"),
    ("dn", "Chemin"),
    ("dns", "DNS"),
    ("enabled", "Activation"),
    ("locked", "Verrouillage"),
    ("changed", "Modification"),
    ("lastLogon", "Dernière connexion"),
    ("mustChange", "Changement obligatoire"),
    ("pwdExpired", "Mot de passe expiré"),
    ("pwdExpiry", "Échéance du mot de passe"),
    ("accountUntil", "Validité du compte"),
    ("accountExpiry", "Échéance du compte"),
];
/// Valeur telle que la fiche la dit : ni code interne, ni date brute.
fn text(key: &str, v: &Value) -> String {
    match v {
        Value::Bool(true) => "Oui".into(),
        Value::Bool(false) => "Non".into(),
        Value::String(s) => match (key, s.as_str()) {
            ("pwdExpiry" | "accountExpiry", "expired") => "Expiré".into(),
            ("pwdExpiry" | "accountExpiry", "soon") => "Sous 14 jours".into(),
            ("pwdExpiry" | "accountExpiry", "future") => "À venir".into(),
            ("pwdExpiry" | "accountExpiry", "never") => "Sans échéance".into(),
            _ => crate::formats::plain(s),
        },
        Value::Number(n) => n.to_string(),
        _ => "–".into(),
    }
}
pub(super) fn delta(a: &Value, b: &Value) -> String {
    let mut details = String::new();
    for &(k, label) in FIELDS {
        if a[k] != b[k] {
            let _ = writeln!(details, "{label} · {} → {}", text(k, &a[k]), text(k, &b[k]));
        }
    }
    details
}
fn describe(r: &Value) -> String {
    format!(
        "{} · {} · {} · {}",
        field(r, "name"),
        field(r, "account"),
        field(r, "dn"),
        field(r, "id")
    )
}
#[derive(Default)]
pub(super) struct Report {
    pub(super) added: usize,
    pub(super) missing: usize,
    pub(super) changed: usize,
    pub(super) warnings: usize,
    pub(super) entries: Vec<Entry>,
}
/// Un écart. Les objets cités gardent leur GUID pour se relire.
pub(super) struct Entry {
    what: &'static str,
    label: String,
    value: String,
    pub(super) text: String,
    objects: Vec<Object>,
    fields: Vec<&'static str>,
}
struct Object {
    key: String,
    name: String,
    account: String,
    dn: String,
    manager: String,
}
impl Entry {
    fn new(what: &'static str, label: impl Into<String>, value: &str, text: String, rows: &[&Value]) -> Self {
        let objects = rows.iter().map(|r| Object {
            key: format!("{}:{}", field(r, "kind"), field(r, "id")),
            name: field(r, "name").into(),
            account: field(r, "account").into(),
            dn: field(r, "dn").into(),
            manager: manager(r).to_lowercase(),
        });
        Self { what, label: label.into(), value: value.into(), text, objects: objects.collect(), fields: vec![] }
    }
    pub(super) fn title(&self) -> String {
        format!("{} · {}", self.label, self.value)
    }
    fn matches(&self, what: &str) -> bool {
        match what {
            "" => true,
            "changed" => self.what == "changed",
            // Un renommage change aussi le chemin, sans changer d’unité.
            "moved" => self.what == "changed" && self.objects.len() == 2 && {
                let parent = |o: &Object| split_dn(&o.dn).map(|(_, p)| p.to_lowercase());
                parent(&self.objects[0]) != parent(&self.objects[1])
            },
            _ => self.what == what || self.fields.contains(&what),
        }
    }
}
fn groups<'a>(rows: &'a [Value], k: &str) -> BTreeMap<String, Vec<&'a Value>> {
    let mut values = BTreeMap::<_, Vec<_>>::new();
    for r in rows {
        let raw = field(r, k);
        if !raw.is_empty() || k == "id" {
            let key = if k == "name" {
                fold(raw)
            } else {
                raw.to_lowercase()
            };
            values.entry(key).or_default().push(r);
        }
    }
    values
}
pub(super) fn compare(a: &Value, b: &Value) -> Report {
    compare_views(a, b, false)
}
fn compare_views(a: &Value, b: &Value, managers: bool) -> Report {
    let mut report = Report::default();
    let former = list(a, "rows");
    let current = list(b, "rows");
    // Examiner aussi les changements de GUID sous un même compte, DNS ou DN.
    for (key, label) in [
        ("id", "GUID"),
        ("account", "Compte"),
        ("dn", "Chemin"),
        ("dns", "DNS"),
        ("name", "Nom"),
    ] {
        let old = groups(former, key);
        let new = groups(current, key);
        for (value, rows) in &new {
            if rows.len() > 1 || value.is_empty() {
                report.warnings += 1;
                report.entries.push(Entry::new(
                    "warning",
                    format!("{label} absent ou répété"),
                    value,
                    rows.iter().map(|r| describe(r)).collect::<Vec<_>>().join("\n"),
                    rows,
                ));
            }
            if key != "name" && key != "id" && rows.len() == 1 {
                if let Some([prior]) = old.get(value).map(Vec::as_slice) {
                    if !field(prior, "id").eq_ignore_ascii_case(field(rows[0], "id")) {
                        report.warnings += 1;
                        report.entries.push(Entry::new(
                            "warning",
                            format!("{label} réutilisé"),
                            value,
                            format!("{}\n→ {}", describe(prior), describe(rows[0])),
                            &[prior, rows[0]],
                        ));
                    }
                }
            }
        }
        if key != "id" || !a.is_object() {
            continue;
        }
        for (id, rows) in &old {
            if rows.len() != 1 || id.is_empty() {
                report.warnings += 1;
                report.entries.push(Entry::new(
                    "warning",
                    "GUID de départ absent ou répété",
                    id,
                    rows.iter().map(|r| describe(r)).collect::<Vec<_>>().join("\n"),
                    rows,
                ));
                continue;
            }
            let r = rows[0];
            match new.get(id).map(Vec::as_slice) {
                None => {
                    report.missing += 1;
                    report.entries.push(Entry::new(
                        "missing",
                        "Absent à l’arrivée",
                        field(r, "name"),
                        describe(r),
                        &[r],
                    ));
                }
                Some([other]) => {
                    let mut details = delta(r, other);
                    let mut changed_manager = false;
                    if managers {
                        let (old, new) = (manager(r), manager(other));
                        if !old.is_empty() && !new.is_empty() && old.to_lowercase() != new.to_lowercase() {
                            let _ = writeln!(details, "Responsable · {old} → {new}");
                            changed_manager = true;
                        }
                    }
                    if !details.is_empty() {
                        report.changed += 1;
                        let mut entry = Entry::new(
                            "changed",
                            "Modifié",
                            field(other, "name"),
                            format!("{}\n{details}", describe(other)),
                            &[other, r],
                        );
                        entry.fields = FIELDS.iter().map(|(k, _)| *k).filter(|k| r[*k] != other[*k]).collect();
                        if changed_manager {
                            entry.fields.push("manager");
                        }
                        report.entries.push(entry);
                    }
                }
                _ => {}
            }
        }
        for (id, rows) in new {
            if rows.len() == 1 && !id.is_empty() && !old.contains_key(&id) {
                report.added += 1;
                report.entries.push(Entry::new(
                    "added",
                    "Nouveau dans la lecture",
                    field(rows[0], "name"),
                    describe(rows[0]),
                    &rows,
                ));
            }
        }
    }
    report
}

/// Ce type d’objet a-t-il été demandé pour cette copie ?
fn asked(copy: &Value, kind: &str) -> bool {
    let criteria = &copy["criteria"];
    if criteria["accounts"].is_string() {
        return kind != "group";
    }
    criteria["search"]["kind"].as_str().is_none_or(|k| k == "all" || k == kind)
}
/// Une recherche, un filtre ou une sélection a laissé des objets de côté.
fn filtered(copy: &Value) -> bool {
    let criteria = &copy["criteria"];
    let filled = |v: &Value| v.as_str().is_some_and(|s| !s.is_empty());
    criteria["limitedToSelection"] == true
        || criteria["linked"] == true
        // Une liste collée ne montre que ses objets : son silence ne dit rien des autres.
        || criteria["search"]["ids"].is_array()
        || ["query", "ldap"].iter().any(|k| filled(&criteria["search"][*k]))
        || criteria["filter"].as_object().is_some_and(|f| f.iter().any(|(k, v)| !matches!(k.as_str(), "column" | "sort") && filled(v)))
}
/// La copie ne contient pas tout ce que porte sa branche.
pub(in crate::domenia) fn narrowed(copy: &Value) -> bool {
    filtered(copy) || copy["criteria"]["search"]["recursive"] == false || ["user", "computer", "group"].iter().any(|k| !asked(copy, k))
}
/// La copie a-t-elle pu voir cet objet ? Hors de sa branche, de son type ou de
/// son filtre, ou dans une unité non lue d’un recensement, son silence ne dit rien.
fn covers(copy: &Value, other: &Value, kind: &str, dn: &str) -> bool {
    let base = field(copy, "base");
    let parent = split_dn(dn).map_or("", |(_, parent)| parent);
    let search = &copy["criteria"]["search"];
    // La même question posée deux fois a la même portée.
    let same = copy["criteria"] == other["criteria"] && copy["criteria"]["limitedToSelection"] != true && copy["criteria"]["linked"] != true;
    if !base.is_empty() && !beneath(dn, base)
        || !asked(copy, kind)
        || !same && filtered(copy)
        || search["recursive"] == false && !base.is_empty() && !parent.eq_ignore_ascii_case(base)
    {
        return false;
    }
    let Some(units) = copy["units"].as_array() else {
        return true;
    };
    units.iter().any(|u| field(u, "dn").eq_ignore_ascii_case(parent) && !u["at"].is_null() && field(u, "warning").is_empty())
}
fn within(copy: &Value, unit: &str) -> Value {
    json!({"rows":list(copy, "rows").iter().filter(|r| beneath(field(r, "dn"), unit)).collect::<Vec<_>>()})
}
fn options(s: &mut String, name: &str, label: &str, selected: &str, values: impl Iterator<Item = (String, String)>) {
    let _ = write!(s, r#"<label class="field">{label}<select name="{name}">"#);
    for (value, text) in values {
        let mark = if value == selected { " selected" } else { "" };
        let _ = write!(s, r#"<option value="{}"{mark}>{}</option>"#, e(&value), e(&text));
    }
    s.push_str("</select></label>");
}
fn pairs(all: &str, list: &[(&str, &str)]) -> Vec<(String, String)> {
    std::iter::once((String::new(), all.to_owned())).chain(list.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))).collect()
}

/// Alertes que la ligne ne permet pas de juger, dans l’ordre d’`ALERTS`.
fn unread(row: &Value) -> [bool; 6] {
    let user = row["kind"] == "user";
    let known = |k: &str| matches!(field(row, k), "expired" | "soon" | "future" | "never");
    let password = known("pwdExpiry") || row["pwdExpired"].is_boolean();
    [
        user && !row["locked"].is_boolean(),
        matches!(field(row, "kind"), "user" | "computer") && !row["enabled"].is_boolean(),
        user && !known("accountExpiry"),
        user && !password,
        user && !(known("accountExpiry") && password),
        user && !row["mustChange"].is_boolean(),
    ]
}
/// Un nombre et ce qui manque pour le croire complet.
#[derive(Clone, Copy, Default)]
struct Count {
    sure: usize,
    unread: usize,
    absent: bool,
}
impl Count {
    fn cell(self) -> String {
        match self {
            c if c.absent => "–".into(),
            Count { sure, unread: 0, .. } => sure.to_string(),
            // Rien n’a pu être lu : le total est inconnu, pas nul.
            Count { sure, unread, .. } => format!(
                "{}<br><small>{unread} non lu{}</small>",
                if sure == 0 { "–".into() } else { sure.to_string() },
                if unread > 1 { "s" } else { "" }
            ),
        }
    }
}
/// Nombre d’objets par type et comptes en alerte, côte à côte. `sources` : les
/// copies d’où viennent les lignes, pour savoir ce qui y a été demandé.
fn totals(s: &mut String, names: [&str; 2], a: &Value, b: &Value, sources: [&Value; 2]) {
    let count = |v: &Value, source: &Value| {
        let mut n = [Count::default(); 10];
        for (count, kind) in n.iter_mut().zip(["user", "computer", "group"]) {
            count.absent = !asked(source, kind);
        }
        for row in list(v, "rows") {
            if let Some(i) = ["user", "computer", "group"].iter().position(|k| row["kind"] == **k) {
                n[i].sure += 1;
            }
            let (flags, gaps) = (alert_flags(row), unread(row));
            n[3].sure += usize::from(flags.contains(&true));
            n[3].unread += usize::from(!flags.contains(&true) && gaps.contains(&true));
            for (total, (flag, gap)) in n[4..].iter_mut().zip(flags.into_iter().zip(gaps)) {
                total.sure += usize::from(flag);
                total.unread += usize::from(gap && !flag);
            }
        }
        n
    };
    let (left, right) = (count(a, sources[0]), count(b, sources[1]));
    let _ = write!(s, r#"<div class="ws-scroll"><table class="ad-audit-totals"><thead><tr><th>Objets</th><th>{}</th><th>{}</th><th>Écart</th></tr></thead><tbody>"#, e(names[0]), e(names[1]));
    let labels = ["Utilisateurs", "Postes", "Groupes", "Comptes avec au moins une alerte"].into_iter().chain(ALERTS);
    for ((i, label), (left, right)) in labels.enumerate().zip(left.into_iter().zip(right)) {
        if i > 3 && left.sure + right.sure + left.unread + right.unread == 0 {
            continue;
        }
        let gap = right.sure as i64 - left.sure as i64;
        let gap = match gap {
            // Un nombre incomplet ne donne pas un écart sûr.
            _ if left.absent || right.absent || left.unread + right.unread > 0 => "–".to_owned(),
            1.. => format!("+{gap}"),
            _ => gap.to_string(),
        };
        let _ = write!(s, r#"<tr><th scope="row">{label}</th><td>{}</td><td>{}</td><td>{gap}</td></tr>"#, left.cell(), right.cell());
    }
    s.push_str("</tbody></table></div>");
}

pub(super) fn render(s: &mut String, d: &Value, view: &View) {
    let copies = list(d, "snapshots");
    if copies.is_empty() {
        s.push_str("<p>Enregistrez une copie hors connexion pour comparer les identités.</p>");
        return;
    }
    if view.managers {
        // Si le réglage change, la page masque aussi les résultats déjà produits.
        s.push_str(r#"<div class="ad-copy-managers stack">"#);
    }
    render_report(s, d, view);
    if view.managers {
        s.push_str("</div>");
    }
}
fn render_report(s: &mut String, d: &Value, view: &View) {
    let copies = list(d, "snapshots");
    let b = &d["snapshots"][view.after];
    let a = &d["snapshots"][view.before];
    s.push_str(r#"<form class="actions">"#);
    for (k, label, selected) in [
        ("before", "Départ", view.before),
        ("after", "Arrivée", view.after),
    ] {
        if k == "before" && copies.len() == 1 {
            continue;
        }
        let names = copies.iter().enumerate().map(|(i, c)| {
            let partial = if c["partial"] == true { " · partielle" } else { "" };
            let at = formats::at_plain(c.get("latest").unwrap_or(&c["at"]));
            (i.to_string(), format!("N°{} · {at} · {} objets{partial}", i + 1, list(c, "rows").len()))
        });
        options(s, k, label, &selected.to_string(), names);
    }
    let short = |dn: String| {
        let name = place(&dn);
        (dn, name)
    };
    if copies.len() > 1 {
        let what = pairs("Tous les écarts", WHATS).into_iter().chain(FIELDS.iter().map(|(k, label)| ((*k).to_owned(), format!("Champ · {label}"))));
        let extra = view.managers.then(|| ("manager".to_owned(), "Champ · Responsable".to_owned()));
        options(s, "what", "Type d’écart", if view.pair.is_some() { "" } else { &view.what }, what.chain(extra));
        options(s, "unit", "Unité", &view.unit, std::iter::once((String::new(), "Toutes les unités".to_owned())).chain(units(&[a, b]).into_iter().map(short)));
    }
    if view.managers {
        manager_options(s, &[a, b], if view.pair.is_some() { "" } else { &view.manager });
    }
    let _ = write!(
        s,
        r#"<label class="field">Rechercher un écart<input name="term" maxlength="128" value="{}"></label><button class="soft" data-op="deskAuditCompare">Comparer</button></form>"#,
        e(&view.term)
    );
    let places = units(&[b]);
    if places.len() > 1 {
        let _ = write!(
            s,
            r#"<details{}><summary>Comparer deux unités de la copie N°{}</summary><form class="actions"><input type="hidden" name="after" value="{}">"#,
            if view.pair.is_some() { " open" } else { "" },
            view.after + 1,
            view.after
        );
        for (i, (name, label)) in [("left", "Première unité"), ("right", "Seconde unité")].into_iter().enumerate() {
            let selected = view.pair.as_ref().map_or("", |p| p[i].as_str());
            options(s, name, label, selected, places.iter().cloned().map(short));
        }
        if view.managers {
            manager_options(s, &[b], if view.pair.is_some() { &view.manager } else { "" });
        }
        s.push_str(r#"<button class="soft" data-op="deskAuditCompare">Comparer les unités</button></form></details>"#);
    }
    let (mut report, names);
    if let Some([left, right]) = &view.pair {
        let (one, two) = (within(b, left), within(b, right));
        names = [place(left), place(right)];
        report = compare(&one, &two);
        // Deux unités n’ont aucun objet commun. Seuls les noms se rapprochent.
        for entry in &mut report.entries {
            let side = match entry.what {
                "missing" => &names[0],
                "added" => &names[1],
                _ => continue,
            };
            entry.label = format!("Seulement dans {side}");
        }
        let known = groups(list(&one, "rows"), "name");
        for row in list(&two, "rows") {
            for twin in known.get(&fold(field(row, "name"))).into_iter().flatten().filter(|t| t["kind"] == row["kind"]) {
                report.warnings += 1;
                report.entries.insert(0, Entry::new("warning", "Même nom des deux côtés", field(row, "name"), format!("{}\n→ {}", describe(twin), describe(row)), &[twin, row]));
            }
        }
        let _ = write!(s, "<p>{} et {} dans la même copie. Le contenu de leurs sous-unités est compris.</p>", e(&names[0]), e(&names[1]));
        if b["partial"] == true {
            s.push_str(r#"<p class="ws-alert">Copie partielle. Des objets peuvent manquer dans chaque unité.</p>"#);
        }
        totals(s, [&names[0], &names[1]], &one, &two, [b, b]);
    } else {
        names = ["Départ".into(), "Arrivée".into()];
        report = compare_views(a, b, view.managers);
        if copies.len() == 1 {
            s.push_str("<p>Contrôle des noms et identités de cette copie. Enregistrez une deuxième lecture pour voir les écarts.</p>");
        } else {
            let _=write!(s,"<p>{} → {} · Une absence peut provenir des filtres, des droits ou du périmètre. Relisez l’identité avant toute intervention.</p>",e(field(a,"base")),e(field(b,"base")));
            // Un recensement lit tous les types, sans filtre.
            let unknown = |c: &Value| c["criteria"].is_null() && !c["units"].is_array();
            if unknown(a) || unknown(b) {
                s.push_str("<p>Les critères de recherche d’au moins une copie sont inconnus.</p>");
            } else if a["criteria"] != b["criteria"]
                || a["criteria"]["limitedToSelection"] == true
                || a["criteria"]["linked"] == true
            {
                s.push_str(r#"<p class="ws-alert">Filtres différents ou sélection limitée. Comparez les recherches avant d’interpréter les absences.</p>"#);
            }
            if a["partial"] == true || b["partial"] == true || a["base"] != b["base"] {
                s.push_str(r#"<p class="ws-alert">Lecture partielle ou périmètres différents. Les résultats ne prouvent aucun ajout ni suppression dans l’annuaire.</p>"#);
            }
            for entry in &mut report.entries {
                let (silent, other, label) = match entry.what {
                    "missing" => (b, a, "Hors du périmètre lu à l’arrivée"),
                    "added" => (a, b, "Hors du périmètre lu au départ"),
                    _ => continue,
                };
                let kind = entry.objects[0].key.split(':').next().unwrap_or_default();
                if !covers(silent, other, kind, &entry.objects[0].dn) {
                    if entry.what == "missing" { report.missing -= 1 } else { report.added -= 1 }
                    entry.what = "outside";
                    entry.label = label.into();
                }
            }
            totals(s, [&names[0], &names[1]], a, b, [a, b]);
        }
    }
    let search = fold(&view.term);
    let wanted = view.manager.to_lowercase();
    let matches_object = |o: &Object| {
        (view.unit.is_empty() || beneath(&o.dn, &view.unit))
            && (wanted.is_empty() || o.manager == wanted)
    };
    let entries = report
        .entries
        .iter()
        .filter(|entry| {
            entry.matches(if view.pair.is_some() { "" } else { &view.what })
                && entry.objects.iter().any(&matches_object)
                && (search.is_empty() || fold(&entry.title()).contains(&search) || fold(&entry.text).contains(&search))
        })
        .collect::<Vec<_>>();
    if !wanted.is_empty() {
        s.push_str("<p>Les totaux portent sur toute la comparaison. La liste montre les écarts du responsable choisi au départ ou à l’arrivée.</p>");
    }
    let outside = report.entries.iter().filter(|entry| entry.what == "outside").count();
    if view.pair.is_some() {
        let _ = write!(s, "<h3>{} dans la première unité seulement · {} dans la seconde seulement · {} noms ou identités à contrôler</h3>", report.missing, report.added, report.warnings);
    } else {
        let _=write!(s,"<h3>{} nouveaux · {} absents · {} modifiés · {} identités à contrôler</h3>",report.added,report.missing,report.changed,report.warnings);
        if outside > 0 {
            let _ = write!(s, "<p>{outside} hors du périmètre lu d’un côté. Ce n’est ni une arrivée ni un départ.</p>");
        }
    }
    let _ = write!(s, "<p><small>{} écart{}. Un nom commun peut être légitime.</small></p>", entries.len(), if entries.len() > 1 { "s" } else { "" });
    if entries.is_empty() {
        return;
    }
    let scope = match &view.pair {
        Some([left, right]) => format!("{left}|{right}"),
        None => format!("{}|{}", field(a, "base"), field(b, "base")),
    };
    let titles = [("name", "Objet"), ("what", "Écart"), ("detail", "Détail"), ("account", "Compte"), ("unit", "Unité"), ("guid", "GUID")];
    let mut sheet = Sheet::new("ad-copies", "Écarts entre les copies", &titles).scope(scope).wrap();
    for (n, entry) in entries.into_iter().enumerate() {
        // Les deux lectures d’un même objet prennent une ligne. Des identités confondues en prennent une chacune.
        let objects = if entry.what == "changed" { &entry.objects[..1] } else { &entry.objects[..] };
        for (i, object) in objects.iter().enumerate() {
            if entry.what == "warning" && !wanted.is_empty() && !matches_object(object) {
                continue;
            }
            let detail = match entry.what {
                "changed" => entry.text.lines().skip(1).map(str::to_owned).collect(),
                "warning" if entry.label.ends_with("réutilisé") => vec![format!("{}, {}", entry.value, ["au départ", "à l’arrivée"][i])],
                "warning" => vec![entry.value.clone()],
                _ => vec![],
            };
            let (kind, id) = object.key.split_once(':').unwrap_or_default();
            let name = if object.name.is_empty() { "Sans nom" } else { &object.name };
            // Sans identité sûre, la ligne se lit mais n’ouvre rien.
            let open = matches!(kind, "user" | "computer" | "group") && crate::directory::group_lifecycle::guid(id);
            let name = if open { feuille::command("openObject", &object.key, name, &object.dn) } else { json!(name) };
            let place = if object.dn.is_empty() { String::new() } else { facts::place(&object.dn) };
            sheet.row(format!("{n}/{i}"), Value::Null, false, vec![name, json!(entry.label), feuille::lines(&detail), json!(object.account), json!(place), json!(id)]);
        }
    }
    sheet.write(s);
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Lignes de la liste, sous la forme « écart · objet ».
    fn lignes(html: &str) -> Vec<String> {
        let sheets = feuille::sheets(html);
        let rows = sheets.first().map_or(&[][..], |s| list(s, "rows"));
        let said = |v: &Value| v["t"].as_str().or(v.as_str()).unwrap_or_default().to_owned();
        rows.iter().map(|r| format!("{} · {}", said(&r["c"][1]), said(&r["c"][0]))).collect()
    }
    fn montre(html: &str, ligne: &str) -> bool {
        lignes(html).iter().any(|l| l == ligne)
    }
    #[test]
    fn aging_a_day_does_not_change_the_account() {
        assert_eq!(
            delta(&json!({"lastLogonDays":6}), &json!({"lastLogonDays":7})),
            ""
        );
        assert!(!delta(&json!({"mustChange":false}), &json!({"mustChange":true})).is_empty());
        // Un code et une date se lisent comme dans la fiche.
        let ecart = delta(&json!({"pwdExpiry":"soon","changed":"2026-06-14T18:43:57Z"}), &json!({"pwdExpiry":"expired","changed":"2026-12-31T18:44:16Z"}));
        assert!(ecart.contains("Sous 14 jours → Expiré") && ecart.contains("14/06/2026") && !ecart.contains("2026-06"), "{ecart}");
    }
    #[test]
    fn identity_change_does_not_merge_equal_names() {
        let a = json!({"rows":[{"id":"a","account":"xx","name":"<test>"},{"id":"B","name":"z","locked":false}]});
        let b = json!({"rows":[{"id":"c","account":"XX","name":"<test>"},{"id":"b","name":"z","locked":true}],"partial":true});
        let r = compare(&a, &b);
        assert_eq!((r.added, r.missing, r.changed, r.warnings), (1, 1, 1, 1));
        let mut html = String::new();
        render(&mut html, &json!({"snapshots":[b,a]}), &View::default());
        assert!(
            html.contains("Compte réutilisé")
                && html.contains("Non → Oui")
                && html.contains("Lecture partielle")
        );
        assert!(!html.contains("<test>"));
    }
    #[test]
    fn duplicate_guids_are_not_compared_as_unique() {
        let a = json!({"rows":[{"id":"a"},{"id":"A"}]});
        let b = json!({"rows":[{"id":"a","name":"x"}]});
        let r = compare(&a, &b);
        assert_eq!((r.added, r.missing, r.changed, r.warnings), (0, 0, 0, 1));
    }
    #[test]
    fn selectable_pair_and_every_row() {
        let rows = (0..135)
            .map(|i| json!({"name":format!("Nom{i}"),"id":format!("{i:04}")}))
            .collect::<Vec<_>>();
        let d = json!({"snapshots":[{"rows":[]},{"rows":rows},{"rows":[]}]});
        let mut v = View::default();
        assert!(v.select(&d, &json!({"before":"0","after":"0"})).is_err());
        assert!(v.select(&d, &json!({"before":"8","after":"0"})).is_err());
        v.select(&d, &json!({"before":"2","after":"1"})).unwrap();
        let mut html = String::new();
        render(&mut html, &d, &v);
        assert!(html.contains("135 nouveaux") && montre(&html, "Nouveau dans la lecture · Nom134"));
        assert_eq!(lignes(&html).len(), 135);
    }

    fn guid(n: usize) -> String {
        format!("00000000-0000-4000-8000-{n:012x}")
    }
    fn objet(n: usize, kind: &str, name: &str, unit: &str, more: Value) -> Value {
        let scope = &crate::enterprise::active().scope;
        let mut row = json!({"id":guid(n),"kind":kind,"name":name,"dn":format!("CN={name},OU={unit},{scope}")});
        if kind == "user" {
            for (k, v) in [("enabled", json!(true)), ("locked", json!(false)), ("mustChange", json!(false)), ("pwdExpired", json!(false)), ("accountExpiry", json!("never")), ("pwdExpiry", json!("future"))] {
                row[k] = v;
            }
        }
        for (k, v) in more.as_object().unwrap() {
            row[k] = v.clone();
        }
        row
    }
    fn vue(d: &Value, form: Value) -> String {
        let mut view = View::default();
        view.select(d, &form).unwrap();
        let mut html = String::new();
        render(&mut html, d, &view);
        html
    }

    #[test]
    fn responsables_homonymes_deplacement_et_anciennes_copies() {
        let scope = &crate::enterprise::active().scope;
        let old = format!("CN=Pilote,OU=Nord,{scope}");
        let new = format!("CN=Pilote,OU=Sud,{scope}");
        let left = format!("OU=Atelier,{scope}");
        let right = format!("OU=Bureau,{scope}");
        let a = json!({"rows":[
            objet(1, "user", "A", "Atelier", json!({"manager":old})),
            objet(2, "user", "B", "Bureau", json!({"manager":new})),
            objet(3, "user", "C", "Atelier", json!({})),
            objet(4, "user", "D", "Bureau", json!({"manager":old}))
        ]});
        let b = json!({"rows":[
            objet(1, "user", "A", "Bureau", json!({"manager":new})),
            objet(2, "user", "B", "Bureau", json!({"manager":new,"locked":true})),
            objet(3, "user", "C", "Atelier", json!({"manager":old})),
            objet(4, "user", "D", "Bureau", json!({"manager":new}))
        ]});
        let d = json!({"snapshots":[b,a]});
        let mut v = View::default();
        let form = |dn: &str, unit: &str, what: &str| {
            json!({"before":"1","after":"0","manager":dn,"unit":unit,"what":what})
        };
        assert!(v.select(&d, &form(&old, "", "")).is_err());
        assert!(v.select(&d, &form("", "", "manager")).is_err());
        let ordinary = vue(&d, form("", "", ""));
        assert!(ordinary.contains("2 modifiés") && !ordinary.contains("Pilote"));
        v.reset(true);
        assert!(v.select(&d, &form(&format!("CN=Autre,{scope}"), "", "")).is_err());
        assert!(v.select(&d, &form("CN=A,DC=ailleurs,DC=invalid", "", "")).is_err());
        let mut render_form = |input: Value| {
            v.select(&d, &input).unwrap();
            let mut s = String::new();
            render(&mut s, &d, &v);
            s
        };
        let html = render_form(form(&old, "", "manager"));
        assert!(html.contains("Responsable inconnu") && html.contains("3 modifiés"), "{html}");
        assert!(html.contains(&format!(r#"value="{old}" selected"#)));
        assert!(html.contains(&format!(r#"value="{new}""#)));
        assert_eq!(lignes(&html), ["Modifié · A", "Modifié · D"]);
        // Le même côté de la comparaison doit répondre aux deux filtres.
        assert_eq!(lignes(&render_form(form(&old, &left, "moved"))), ["Modifié · A"]);
        assert!(lignes(&render_form(form(&old, &right, "moved"))).is_empty());
        assert_eq!(lignes(&render_form(form(&new, &right, "locked"))), ["Modifié · B"]);
        let pair = render_form(json!({"after":"0","left":left,"right":right,"manager":old}));
        let shown = lignes(&pair);
        assert_eq!(shown.len(), 1);
        assert!(shown[0].ends_with(" · C"), "{pair}");
    }

    /// Le silence d’une copie qui n’a pas lu l’unité n’est pas un départ.
    #[test]
    fn hors_du_perimetre_lu_rien_ne_part_ni_n_arrive() {
        let scope = crate::enterprise::active().scope.clone();
        let depart = json!({"base":scope,"rows":[
            objet(1, "user", "Camille", "Accueil", json!({"enabled":true})),
            objet(2, "user", "Sacha", "Technique", json!({"enabled":true})),
            objet(3, "user", "Alex", "Accueil", json!({"locked":false})),
            objet(4, "group", "GG Essai", "Accueil", json!({}))]});
        let arrivee = json!({"base":format!("OU=Accueil,{scope}"),"rows":[
            objet(3, "user", "Alex", "Accueil", json!({"locked":true})),
            objet(4, "group", "GG Neuf", "Accueil", json!({}))]});
        let d = json!({"snapshots":[arrivee, depart]});
        let form = |what: &str, unit: &str| json!({"before":"1","after":"0","what":what,"unit":unit});
        let html = vue(&d, form("", ""));
        assert!(html.contains("0 nouveaux · 1 absents · 2 modifiés"), "{html}");
        assert!(montre(&html, "Hors du périmètre lu à l’arrivée · Sacha") && montre(&html, "Absent à l’arrivée · Camille"));
        assert!(html.contains(r#"<th scope="row">Utilisateurs</th><td>3</td><td>1</td><td>-2</td>"#), "{html}");
        assert!(html.contains(r#"<th scope="row">Comptes avec au moins une alerte</th><td>0</td><td>1</td><td>+1</td>"#));
        let ouvre = |r: &Value| r["c"][0]["o"] == "openObject" && r["c"][0]["k"] == format!("user:{}", guid(2));
        assert!(list(&feuille::sheets(&html)[0], "rows").iter().any(ouvre));
        // Filtres : type d’écart, champ, unité.
        let html = vue(&d, form("locked", ""));
        assert!(montre(&html, "Modifié · Alex") && !montre(&html, "Modifié · GG Neuf") && !montre(&html, "Absent à l’arrivée · Camille"));
        let html = vue(&d, form("moved", ""));
        assert!(html.contains("0 écart.") && lignes(&html).is_empty(), "{html}");
        let html = vue(&d, form("", &format!("OU=Technique,{scope}")));
        assert!(html.contains("1 écart.") && lignes(&html) == ["Hors du périmètre lu à l’arrivée · Sacha"]);
        assert!(View::default().select(&d, &form("autre", "")).is_err());
        // Un recensement ne répond que des unités qu’il a lues.
        let unite = |name: &str, at: Value, warning: &str| json!({"dn":format!("OU={name},{scope}"),"at":at,"warning":warning});
        let copie = json!({"base":scope,"units":[unite("Accueil", json!(1), ""), unite("Technique", json!(1), "Partielle"), unite("Essais", json!(null), "")]});
        let vu = |unit: &str| covers(&copie, &Value::Null, "user", &format!("CN=X,OU={unit},{scope}"));
        assert_eq!([vu("Accueil"), vu("Technique"), vu("Essais"), vu("Autre")], [true, false, false, false]);
    }

    /// Un type non demandé ou un filtre ne donne ni zéro, ni départ.
    #[test]
    fn ce_qui_n_a_pas_ete_demande_n_est_ni_zero_ni_parti() {
        let scope = crate::enterprise::active().scope.clone();
        let depart = json!({"base":scope,"units":[{"dn":format!("OU=Accueil,{scope}"),"at":1,"warning":""}],"rows":[
            objet(1, "user", "Camille", "Accueil", json!({"enabled":true,"locked":false})),
            objet(4, "group", "GG Essai", "Accueil", json!({}))]});
        let copie = |search: Value, filter: Value| json!({"base":scope,"criteria":{"search":search,"filter":filter},"rows":[
            objet(5, "user", "Alex", "Accueil", json!({"enabled":true,"locked":null}))]});
        let html = |arrivee: Value| vue(&json!({"snapshots":[arrivee, depart]}), json!({"before":"1","after":"0"}));
        let utilisateurs = html(copie(json!({"kind":"user","query":"","recursive":true}), json!({})));
        assert!(montre(&utilisateurs, "Hors du périmètre lu à l’arrivée · GG Essai") && montre(&utilisateurs, "Absent à l’arrivée · Camille"), "{utilisateurs}");
        assert!(utilisateurs.contains(r#"<th scope="row">Groupes</th><td>1</td><td>–</td><td>–</td>"#), "{utilisateurs}");
        // Un état non lu n’est pas « non verrouillé ».
        assert!(utilisateurs.contains(r#"<th scope="row">Verrouillés</th><td>0</td><td>–<br><small>1 non lu</small></td><td>–</td>"#), "{utilisateurs}");
        assert!(!utilisateurs.contains("sont inconnus"), "{utilisateurs}");
        for (search, filter) in [
            (json!({"kind":"all","query":"alex","recursive":true}), json!({})),
            (json!({"kind":"all","ldap":"(name=a*)","recursive":true}), json!({})),
            (json!({"kind":"all","query":"","recursive":true}), json!({"filter":"alex"})),
            (json!({"kind":"all","query":"","recursive":false}), json!({})),
        ] {
            let html = html(copie(search.clone(), filter));
            assert!(montre(&html, "Hors du périmètre lu à l’arrivée · Camille") && html.contains("0 absents"), "{search} {html}");
        }
        // La même recherche deux fois garde sa portée.
        let mut avant = copie(json!({"kind":"user","query":"a","recursive":true}), json!({}));
        let apres = avant.clone();
        avant["rows"] = json!([objet(9, "user", "Ancien", "Accueil", json!({}))]);
        assert!(vue(&json!({"snapshots":[apres, avant]}), json!({"before":"1","after":"0"})).contains("1 absents"));
        assert!(narrowed(&copie(json!({"kind":"user","query":"","recursive":true}), json!({}))) && !narrowed(&depart));
    }

    #[test]
    fn deux_unites_d_une_copie_se_comparent_sans_se_confondre() {
        let scope = crate::enterprise::active().scope.clone();
        let d = json!({"snapshots":[{"base":scope,"rows":[
            objet(1, "user", "Camille", "Accueil", json!({"enabled":false})),
            objet(2, "user", "camille", "Technique", json!({"enabled":true})),
            objet(3, "computer", "P1", "Technique", json!({"enabled":true})),
            objet(4, "user", "Alex", "Sous,OU=Technique", json!({"enabled":true}))]}]});
        let [accueil, technique] = ["Accueil", "Technique"].map(|n| format!("OU={n},{scope}"));
        let html = vue(&d, json!({"after":"0","left":accueil,"right":technique}));
        assert!(html.contains("1 dans la première unité seulement · 3 dans la seconde seulement · 1 noms"), "{html}");
        assert!(montre(&html, "Même nom des deux côtés · camille") && !html.contains("Absent à l’arrivée"));
        assert!(html.contains(r#"<th scope="row">Désactivés</th><td>1</td><td>0</td><td>-1</td>"#));
        for right in [accueil.clone(), format!("OU=Sous,{technique}"), format!("OU=Inconnue,{scope}")] {
            assert!(View::default().select(&d, &json!({"after":"0","left":technique,"right":if right == accueil { &technique } else { &right }})).is_err());
        }
    }
}
