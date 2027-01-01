//! Hygiène de l’annuaire, comptes à privilèges et comptes de service. Des listes
//! à relire, sans verdict ni action. Chaque règle dit si une ligne est retenue,
//! écartée ou non vérifiable : une donnée absente ne la fait jamais entrer.
use super::access::Marker;
use super::render::{described, warn};
use super::*;
use crate::{directory::split_dn, formats, studio::escape as e};
use std::cmp::Reverse;

pub(in crate::domenia) enum Verdict {
    /// Constats à lire, le plus parlant d’abord.
    Yes(Vec<String>),
    No,
    Unknown,
}
use Verdict::{No, Unknown, Yes};

#[derive(Clone, Copy, PartialEq)]
enum Need {
    /// Comptes et postes de n’importe quel relevé.
    Accounts,
    /// Unités recensées dans une copie locale.
    Copy,
    /// Lecture de revue seulement.
    Review,
}
struct View {
    id: &'static str,
    title: &'static str,
    help: &'static str,
    need: Need,
    /// Métrique de la sonde qui suit la même liste.
    probe: &'static str,
}
const fn view(id: &'static str, title: &'static str, need: Need, probe: &'static str, help: &'static str) -> View {
    View { id, title, help, need, probe }
}
const VIEWS: &[View] = &[
    view("inactive", "Inactifs", Need::Accounts, "ad_copy_inactive", "Comptes activés dont la dernière connexion répliquée dépasse le seuil. Cette date peut avoir quatorze jours de retard. Sans date, le compte n’est pas classé."),
    view("expiring", "Échéances proches", Need::Accounts, "ad_copy_expiring", "Compte ou mot de passe expiré, ou qui expire sous 14 jours."),
    view("never", "Mot de passe sans expiration", Need::Accounts, "ad_copy_never", "Utilisateurs dont le mot de passe n’expire pas."),
    view("locked", "Verrouillés", Need::Accounts, "ad_copy_locked", "Utilisateurs verrouillés au moment du relevé."),
    view("disabled", "Désactivés", Need::Accounts, "ad_copy_disabled", "Utilisateurs et postes désactivés."),
    view("retire", "Candidats au retrait", Need::Accounts, "", "Comptes désactivés sans connexion depuis le seuil. Ouvrez la fiche, puis « Examiner avant retrait » pour lire les dépendances."),
    view("twins", "Doublons", Need::Accounts, "", "Même nom affiché sur plusieurs utilisateurs, même adresse DNS sur plusieurs postes, ou identité répétée dans le relevé. Un homonyme peut être légitime."),
    view("manager", "Sans responsable", Need::Review, "", "Utilisateurs activés sans responsable, quand vos droits permettent de lire ce champ."),
    view("empty", "Unités vides", Need::Copy, "", "Unités lues en entier, sans objet direct ni sous-unité connue. Un contact ou une imprimante peut s’y trouver : le contrôle de l’unité le dira."),
    view("names", "Unités homonymes", Need::Copy, "", "Unités de même nom rangées à des endroits différents. C’est souvent voulu."),
    view("privileged", "Comptes à privilèges", Need::Review, "", "Comptes placés dans un groupe à privilèges reconnu ou à vérifier, protégés, délégués, ou dont le mot de passe est stocké de façon réversible. Aucun droit effectif n’est calculé."),
    view("service", "Comptes de service", Need::Review, "", "Comptes qui portent un nom principal de service ou un nom usuel de service. L’indice dit ce qui est prouvé. Les comptes de service administrés par Windows (gMSA) n’y figurent pas."),
];

const NARROW: &str = "Lecture limitée par un type d’objet, une recherche, un filtre ou une unité seule. Des objets de la branche peuvent manquer dans ces listes.";

fn find(id: &str) -> Option<&'static View> {
    VIEWS.iter().find(|v| v.id == id)
}
fn text(row: &Value) -> impl Fn(&str) -> String + '_ {
    move |key| field(row, key).to_owned()
}
fn known(state: &str) -> bool {
    matches!(state, "expired" | "soon" | "future" | "never")
}
fn since(row: &Value) -> Option<u64> {
    row["lastLogonDays"].as_u64()
}

/// Décision d’une vue de comptes sur une seule ligne. Les sondes la partagent.
pub(in crate::domenia) fn verdict(view: &str, row: &Value, days: u64) -> Verdict {
    let user = row["kind"] == "user";
    let account = user || row["kind"] == "computer";
    let enabled = row["enabled"].as_bool();
    let yes = |text: String| Yes(vec![text]);
    let state = |wanted: bool, value: Option<bool>, label: &str| match value {
        Some(v) if v == wanted => yes(label.into()),
        Some(_) => No,
        None => Unknown,
    };
    let quiet = |label: &str| match since(row) {
        Some(n) if n >= days => yes(format!("{label} · dernière connexion {n} j avant le relevé")),
        Some(_) => No,
        None => Unknown,
    };
    match view {
        "inactive" if account => match enabled {
            Some(true) => quiet("Activé"),
            Some(false) => No,
            None => Unknown,
        },
        "retire" if account => match enabled {
            Some(false) => quiet("Désactivé"),
            Some(true) => No,
            None => Unknown,
        },
        "disabled" if account => state(false, enabled, "Désactivé"),
        "locked" if user => state(true, row["locked"].as_bool(), "Verrouillé"),
        "never" if user => {
            let expiry = field(row, "pwdExpiry");
            let never = row["pwdNever"].as_bool().or(known(expiry).then_some(false));
            state(true, if expiry == "never" { Some(true) } else { never }, "Mot de passe sans expiration")
        }
        "expiring" if user => {
            let (own, password) = (field(row, "accountExpiry"), field(row, "pwdExpiry"));
            let mut facts = vec![];
            for (state, dead, soon) in [
                (own, "Compte expiré", "Compte qui expire sous 14 jours"),
                (password, "Mot de passe expiré", "Mot de passe qui expire sous 14 jours"),
            ] {
                match state {
                    "expired" => facts.push(dead.to_owned()),
                    "soon" => facts.push(soon.to_owned()),
                    _ => (),
                }
            }
            if row["pwdExpired"] == true && password != "expired" {
                facts.push("Mot de passe expiré".into());
            }
            match facts.is_empty() {
                false => Yes(facts),
                true if known(own) && known(password) => No,
                true => Unknown,
            }
        }
        "manager" if user => match (enabled, row["review"]["manager"].as_bool()) {
            (Some(false), _) | (_, Some(true)) => No,
            (Some(true), Some(false)) => yes("Aucun responsable".into()),
            _ => Unknown,
        },
        "privileged" if user => privileged(row),
        "service" if user => service(row),
        _ => No,
    }
}

fn sensitive(row: &Value) -> Vec<String> {
    let groups = row["review"]["sensitive"].as_array();
    groups.into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect()
}
/// Ce qui n’a pas pu être lu sur ce compte.
fn gaps(row: &Value) -> Vec<&'static str> {
    let r = &row["review"];
    [
        (r["groupsRead"] != true, "certains groupes"),
        (r["admin"].is_null(), "protection"),
        (r["flags"].is_null(), "options du compte"),
        (r["constrained"].is_null(), "délégation"),
        (r["primary"].is_null(), "groupe principal"),
    ]
    .into_iter()
    .filter_map(|(missing, label)| missing.then_some(label))
    .collect()
}

fn privileged(row: &Value) -> Verdict {
    let r = &row["review"];
    let bit = |mask: u64| r["flags"].as_u64().is_some_and(|v| v & mask != 0);
    let mut facts = sensitive(row);
    if r["primaryPrivileged"] == true {
        facts.insert(0, "Groupe principal à privilèges reconnu par SID".into());
    }
    if row["enabled"] == false && !facts.is_empty() {
        facts.push("Compte désactivé, toujours membre".into());
    }
    for (found, label) in [
        (r["admin"] == true, "Protection actuelle ou passée (adminCount = 1)"),
        (bit(0x8_0000), "Délégation Kerberos vers tous les services"),
        (bit(0x100_0000), "Délégation avec changement de protocole"),
        (r["constrained"] == true, "Délégation Kerberos vers des services choisis"),
        (bit(0x80), "Mot de passe stocké de façon réversible"),
        (r["primary"] == "unusual" && r["primaryPrivileged"] != true, "Groupe principal inhabituel"),
    ] {
        if found {
            facts.push(label.into());
        }
    }
    let gaps = gaps(row);
    if facts.is_empty() {
        return if gaps.is_empty() { No } else { Unknown };
    }
    // Trop courant pour faire entrer un compte à lui seul.
    if row["pwdNever"] == true {
        facts.push("Mot de passe sans expiration".into());
    }
    if !gaps.is_empty() {
        facts.push(format!("Non lu : {}", gaps.join(", ")));
    }
    Yes(facts)
}

fn service(row: &Value) -> Verdict {
    let login = fold(field(row, "account"));
    if login == "krbtgt" {
        return No;
    }
    let named = [login, fold(field(row, "name"))].iter().any(|name| {
        name.starts_with("svc") || name.split(|c: char| !c.is_alphanumeric()).any(|word| matches!(word, "svc" | "srv" | "service"))
    });
    let mut facts = vec![match (row["review"]["spn"].as_bool(), named) {
        (Some(true), _) => "Probable · nom principal de service enregistré",
        (Some(false), true) => "À vérifier · seul le nom évoque un service",
        (None, true) => "Inconnu · nom principal de service non lu",
        (Some(false), false) => return No,
        (None, false) => return Unknown,
    }
    .to_owned()];
    facts.extend(sensitive(row));
    if row["review"]["groupsRead"] != true {
        facts.push("Non lu : certains groupes".into());
    }
    Yes(facts)
}

/// Groupes à privilèges ou à vérifier au-dessus de chaque compte, dans le
/// périmètre lu. Le premier groupe du chemin est nommé quand le lien est indirect.
fn mark(rows: &mut [Value], groups: &[Value]) {
    let markers = groups.iter().map(Marker::read).collect::<Vec<_>>();
    let links = |v: &Value| v.as_array().into_iter().flatten().filter_map(Value::as_u64).map(|i| i as usize).filter(|i| *i < groups.len()).collect::<Vec<_>>();
    let parents = groups.iter().map(|g| links(&g["parents"])).collect::<Vec<_>>();
    let name = |i: usize| relations::target(field(&groups[i], "dn")).map_or_else(|| field(&groups[i], "dn").to_owned(), |(name, _)| name);
    for row in rows {
        let mut direct = links(&row["review"]["links"]);
        direct.sort_unstable();
        let mut seen = direct.iter().copied().collect::<BTreeSet<_>>();
        let mut queue = direct.iter().map(|i| (*i, *i)).collect::<std::collections::VecDeque<_>>();
        let mut found = vec![];
        while let Some((group, first)) = queue.pop_front() {
            if markers[group].flagged() {
                let path = if group == first { String::new() } else { format!(", par {}", name(first)) };
                found.push((markers[group], format!("{} · {}{path}", markers[group].label(), name(group))));
            }
            queue.extend(parents[group].iter().filter(|g| seen.insert(**g)).map(|g| (*g, first)));
        }
        found.sort();
        let whole = seen.iter().all(|i| groups[*i]["whole"] == true);
        row["review"]["groupsRead"] = json!(whole && row["review"]["groupsRead"] == true);
        row["review"]["sensitive"] = json!(found.into_iter().map(|(_, text)| text).collect::<Vec<_>>());
        if let Some(fields) = row["review"].as_object_mut() {
            fields.remove("links");
        }
    }
}

struct Survey {
    name: String,
    dn: String,
    when: String,
    rows: Vec<Value>,
    warning: String,
}
#[derive(Default)]
pub(super) struct Hygiene {
    view: &'static str,
    source: &'static str,
    days: u64,
    copy: Option<Value>,
    review: Option<Survey>,
}
/// Une ligne retenue. `row` manque pour une unité, qui garde son rang dans la copie.
struct Hit<'a> {
    row: &'a Value,
    unit: Option<usize>,
    facts: Vec<String>,
}
#[derive(Default)]
struct Found<'a> {
    hits: Vec<Hit<'a>>,
    unknown: usize,
}

fn items<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v[key].as_array().map_or(&[], Vec::as_slice)
}

impl State {
    pub(super) fn hygiene_action(&mut self, input: &Value, read: &mut Read, index: &Index) -> Data {
        let op = field(input, "op");
        let value = field(input, "key");
        match op {
            "adHygiene" => {
                if let Some(source) = value.strip_prefix("de:") {
                    self.hygiene.source = ["list", "copy", "review"].into_iter().find(|s| *s == source).ok_or(STALE)?;
                } else if !value.is_empty() {
                    self.hygiene.view = find(value).ok_or(STALE)?.id;
                }
                // Fichier local, aucune question posée à l’annuaire. Revenir sur l’onglet le relit :
                // une copie remplacée ou effacée entre-temps ne reste pas affichée.
                if self.hygiene.source == "copy" && (value.is_empty() || value == "de:copy") {
                    self.hygiene.copy = None;
                    // Un dossier neuf n’a aucune copie, ni même leur liste.
                    let mut doc = desk::fetch(read)?.1;
                    let copy = doc.get_mut("snapshots").and_then(|list| list.get_mut(0)).map(Value::take);
                    self.hygiene.copy = copy.filter(Value::is_object);
                }
                if input.get("days").is_some() {
                    let days = field(input, "days").parse::<u64>().ok();
                    self.hygiene.days = days.filter(|d| matches!(d, 30 | 90 | 180 | 365)).ok_or(STALE)?;
                }
            }
            // Le modèle s’ouvre dans l’Espace local, qui demande son accord.
            "adHygieneProbe" => {
                let plan = json!({"op":"deskProbePreset","key":key(input)?.to_string()});
                self.desk_action("deskProbes", &json!({"op":"deskProbes"}), read, index)?;
                return self.desk_action("deskProbePreset", &plan, read, index);
            }
            "adHygieneUnit" => {
                let units = self.hygiene.copy.as_ref().map_or(&[][..], |c| items(c, "units"));
                let unit = units.get(key(input)?).ok_or(STALE)?;
                let entry = json!({"request":{"base":unit["dn"]},"baseId":unit["id"]});
                let branch = self.saved_branch(&entry, read)?;
                self.close();
                self.position = None;
                self.branch = branch;
                self.reveal(branch);
                self.tab = "search";
                return Ok(json!({}));
            }
            "adAccountReview" => {
                let base = self.live_branch(self.branch)?;
                let (name, dn) = (base.name.clone(), base.dn.clone());
                let mut raw = read(&json!({"action":"DirectoryBrowse","op":"review","base":dn}))?;
                let groups = raw["groups"].take();
                let unproven = raw["unproven"].as_u64().ok_or(INVALID)?;
                let (mut list, mut warning) = rows(raw, "review", &dn)?;
                if !groups.is_array() || list.iter().any(|r| r["kind"] != "user" || !r["review"].is_object()) {
                    return Err(INVALID.into());
                }
                mark(&mut list, groups.as_array().map_or(&[], Vec::as_slice));
                if unproven > 0 {
                    let _ = write!(warning, "{}{unproven} compte{} sans preuve de vos droits de lecture. Les champs vides restent non vérifiables.", if warning.is_empty() { "" } else { " " }, if unproven > 1 { "s" } else { "" });
                }
                self.hygiene.review = Some(Survey { name, dn, when: stamp(), rows: list, warning });
                self.hygiene.source = "review";
                if find(value).is_some() {
                    self.hygiene.view = find(value).map_or("", |v| v.id);
                }
            }
            _ => return Err(STALE.into()),
        }
        self.tab = "adHygiene";
        Ok(json!({}))
    }

    /// Lignes de la source choisie, avec son nom, sa date et ses réserves.
    fn survey(&self) -> Option<(&[Value], String, String)> {
        let h = &self.hygiene;
        match h.source {
            "copy" => h.copy.as_ref().map(|c| {
                let partial = if c["partial"] == true {
                    "Copie partielle. Une absence n’y prouve rien."
                } else if desk::audit::narrowed(c) {
                    NARROW
                } else {
                    ""
                };
                (items(c, "rows"), format!("Copie locale du {}", formats::at(c.get("latest").unwrap_or(&c["at"]))), partial.to_owned())
            }),
            "review" => h.review.as_ref().map(|r| (r.rows.as_slice(), format!("Lecture de revue, utilisateurs seulement · {} · {}", e(&r.name), formats::text(&r.when)), r.warning.clone())),
            _ => self.current().map(|r| {
                let narrow = desk::audit::narrowed(&json!({"criteria":{"search":r.request}}));
                let warning = if r.warning.is_empty() && narrow { NARROW.to_owned() } else { r.warning.clone() };
                (r.rows.as_slice(), format!("Résultats lus le {}", formats::text(&r.when)), warning)
            }),
        }
    }

    /// D’où vient le relevé, sans sa date : le relire garde les filtres posés.
    fn surveyed(&self) -> String {
        let h = &self.hygiene;
        match h.source {
            "copy" => h.copy.as_ref().map_or_else(String::new, |c| field(c, "base").to_owned()),
            "review" => h.review.as_ref().map_or_else(String::new, |r| r.dn.clone()),
            _ => self.current().map_or_else(String::new, |r| r.request.to_string()),
        }
    }

    pub(super) fn hygiene_panel(&self, out: &mut String, index: &Index) {
        let h = &self.hygiene;
        let days = if h.days == 0 { 90 } else { h.days };
        let source = if h.source.is_empty() { "list" } else { h.source };
        out.push_str(r#"<div class="ad-hygiene stack"><section class="card"><h2>Hygiène de l’annuaire</h2><p>Des listes à relire, sur ce qui est déjà lu. Rien n’est modifié et rien ne part sans un clic.</p><div class="actions">"#);
        for (id, title, class) in [
            ("list", "Résultats lus", ""),
            ("copy", "Copie locale", " ad-copy ad-section-index"),
            ("review", "Lecture de revue", " ad-account-review"),
        ] {
            if id == "review" && h.review.is_none() {
                continue;
            }
            let _ = write!(
                out,
                r#"<button class="{}{class}" data-op="adHygiene" data-key="de:{id}" aria-pressed="{}">{title}</button>"#,
                if id == source { "soft" } else { "outline" },
                id == source
            );
        }
        out.push_str("</div>");
        if self.live_branch(self.branch).is_ok() {
            let _ = write!(
                out,
                r#"<div class="actions ad-account-review"><button class="outline" data-op="adAccountReview">Lire les comptes à revoir</button><small>{} et ses sous-unités · responsable, nom principal de service, protection, délégation et groupes. Les droits de lecture sont contrôlés compte par compte.</small></div>"#,
                e(&self.branches[self.branch].name)
            );
        }
        let survey = self.survey();
        match &survey {
            Some((rows, title, warning)) => {
                let _ = write!(out, r#"<p role="status">{title} · {} objets</p>"#, rows.len());
                warn(out, warning);
            }
            None => out.push_str(match source {
                "copy" => "<p>Aucune copie locale. Enregistrez-en une depuis l’Explorateur AD ou l’Espace local.</p>",
                _ => "<p>Aucun relevé. Affichez une unité dans l’Explorateur AD, ouvrez la copie locale ou lisez les comptes à revoir.</p>",
            }),
        }
        let Some((rows, ..)) = survey else {
            out.push_str("</section></div>");
            return;
        };
        let units = h.copy.as_ref().filter(|_| source == "copy").map_or(&[][..], |c| items(c, "units"));
        let offered = VIEWS.iter().filter(|v| match v.need {
            Need::Accounts => true,
            Need::Copy => source == "copy",
            Need::Review => source == "review",
        });
        let shown = offered.collect::<Vec<_>>();
        let current = shown.iter().copied().find(|v| v.id == h.view).unwrap_or(shown[0]);
        let mut kept = Found::default();
        out.push_str(r#"<div class="ws-grid ad-hygiene-views">"#);
        for view in shown {
            let found = search(view, rows, units, days);
            let _ = write!(
                out,
                r#"<button class="{}" data-op="adHygiene" data-key="{}" aria-pressed="{}"><strong>{}</strong> {}<small>{}</small></button>"#,
                if view.id == current.id { "soft" } else { "outline" },
                view.id,
                view.id == current.id,
                found.hits.len(),
                view.title,
                match found.unknown {
                    0 => String::new(),
                    n => format!("{n} non vérifiable{}", if n > 1 { "s" } else { "" }),
                }
            );
            if view.id == current.id {
                kept = found;
            }
        }
        let _ = write!(out, "</div></section><section class=\"card\"><h3>{}</h3><p>{}</p><div class=\"actions\">", current.title, current.help);
        if matches!(current.id, "inactive" | "retire") {
            let _ = write!(out, r#"<form class="actions"><input type="hidden" name="key" value="{}"><label class="field"><span>Sans connexion depuis</span><select name="days">"#, current.id);
            for d in [30, 90, 180, 365] {
                let _ = write!(out, r#"<option value="{d}"{}>{d} jours</option>"#, if d == days { " selected" } else { "" });
            }
            out.push_str(r#"</select></label><button class="outline" data-op="adHygiene">Appliquer</button></form>"#);
        }
        if let Some(i) = desk::supervision::preset(current.probe) {
            let _ = write!(out, r#"<button class="link ad-copy ad-section-probes" data-op="adHygieneProbe" data-key="{i}">Suivre avec une sonde…</button>"#);
        }
        out.push_str("</div>");
        table(out, index, &kept, current.title, format!("{source}/{}/{}", current.id, self.surveyed()));
        if kept.unknown > 0 {
            let _ = write!(out, "<p><small>{} non vérifiable{}. Une donnée manque ou vos droits ne permettent pas de la lire. Ces objets ne sont pas dans la liste.</small></p>", kept.unknown, if kept.unknown > 1 { "s" } else { "" });
        }
        out.push_str("</section></div>");
    }
}

fn table(out: &mut String, index: &Index, found: &Found, title: &str, scope: String) {
    if found.hits.is_empty() {
        out.push_str("<p>Aucun objet retenu dans ce relevé.</p>");
        return;
    }
    let place = |row: &Value| json!(facts::place(field(row, "dn")));
    let units = found.hits[0].unit.is_some();
    let (id, titles): (_, &[(&str, &str)]) = if units {
        ("ad-hygiene-unites", &[("name", "Unité"), ("facts", "Constat"), ("place", "Emplacement"), ("read", "Lecture")])
    } else {
        ("ad-hygiene", &[("name", "Objet"), ("facts", "Constat"), ("place", "Unité"), ("seen", "Dernière connexion"), ("own", "Fin du compte"),
            ("password", "Fin du mot de passe"), ("account", "Compte"), ("kind", "Type")])
    };
    let mut sheet = Sheet::new(id, title, titles).scope(scope).wrap();
    for (n, hit) in found.hits.iter().enumerate() {
        let row = hit.row;
        let said = |key: &str| json!(field(row, key));
        if let Some(i) = hit.unit {
            let cells = vec![feuille::command("adHygieneUnit", i, field(row, "name"), field(row, "dn")), feuille::lines(&hit.facts), place(row), row["at"].as_i64().map_or(Value::Null, feuille::at)];
            sheet.row(i, Value::Null, false, cells);
            continue;
        }
        let open = format!("{}:{}", field(row, "kind"), field(row, "id"));
        let expiry = |key: &str| match field(row, key) {
            _ if row["kind"] != "user" => Value::Null,
            "expired" => feuille::tag("Expiré", "bad"),
            "soon" => feuille::tag("Sous 14 jours", "warn"),
            "future" => json!("À venir"),
            "never" => json!("Sans échéance"),
            _ => Value::Null,
        };
        let cells = vec![
            feuille::command("openObject", &open, field(row, "name"), field(row, "dn")),
            feuille::lines(&hit.facts),
            place(row),
            since(row).map_or(Value::Null, |n| json!({"t":format!("{n} j"),"n":n})),
            expiry("accountExpiry"),
            expiry("pwdExpiry"),
            said("account"),
            json!(kind(row)),
        ];
        // Le relevé peut contenir deux fois la même identité : le rang garde les lignes distinctes.
        sheet.row(n, described(row, index, &index.link(row), Some(("openObject", open.clone()))), false, cells);
    }
    sheet.write(out);
}

fn search<'a>(view: &View, rows: &'a [Value], units: &'a [Value], days: u64) -> Found<'a> {
    let mut found = Found::default();
    match view.id {
        "empty" => empty(units, &mut found),
        "names" => names(units, &mut found),
        "twins" => twins(rows, &mut found),
        _ => {
            let mut ids = BTreeMap::<String, usize>::new();
            for row in rows {
                *ids.entry(field(row, "id").to_ascii_lowercase()).or_default() += 1;
            }
            for row in rows.iter().filter(|r| matches!(field(r, "kind"), "user" | "computer")) {
                let id = field(row, "id");
                // Une identité absente ou répétée n’ouvrirait pas une fiche sûre.
                let sure = crate::directory::group_lifecycle::guid(id) && ids.get(&id.to_ascii_lowercase()) == Some(&1);
                match verdict(view.id, row, days) {
                    Yes(facts) if sure => found.hits.push(Hit { row, unit: None, facts }),
                    No => (),
                    _ => found.unknown += 1,
                }
            }
        }
    }
    match view.id {
        "inactive" | "retire" => found.hits.sort_by_key(|h| Reverse(since(h.row))),
        // Un SID reconnu passe avant un nom ou une option.
        "privileged" => found.hits.sort_by_key(|h| {
            let known = |text: &str| h.facts.iter().any(|f| f.contains(text));
            (!known("par SID"), !known("à vérifier"), fold(field(h.row, "name")))
        }),
        "service" => found.hits.sort_by_key(|h| {
            (["Probable", "À vérifier"].iter().position(|p| h.facts[0].starts_with(p)).unwrap_or(2), fold(field(h.row, "name")))
        }),
        _ => found.hits.sort_by_key(|h| fold(field(h.row, "name"))),
    }
    found
}

fn twins<'a>(rows: &'a [Value], found: &mut Found<'a>) {
    let mut seen = BTreeMap::<(u8, String), Vec<usize>>::new();
    for (i, row) in rows.iter().enumerate() {
        let id = field(row, "id");
        if !crate::directory::group_lifecycle::guid(id) {
            found.unknown += 1;
            continue;
        }
        seen.entry((0, id.to_ascii_lowercase())).or_default().push(i);
        let display = [field(row, "display"), field(row, "name")].into_iter().find(|s| !s.is_empty()).unwrap_or_default();
        match field(row, "kind") {
            "user" if !display.is_empty() => seen.entry((1, fold(display))).or_default().push(i),
            "computer" if !field(row, "dns").is_empty() => seen.entry((2, field(row, "dns").to_lowercase())).or_default().push(i),
            _ => (),
        }
    }
    let mut facts = BTreeMap::<usize, Vec<String>>::new();
    for ((family, _), same) in seen.into_iter().filter(|(_, same)| same.len() > 1) {
        let label = ["Identité présente", "Nom affiché porté", "Adresse DNS portée"][family as usize];
        for i in &same {
            facts.entry(*i).or_default().push(format!("{label} {} fois", same.len()));
        }
    }
    found.hits.extend(facts.into_iter().map(|(i, facts)| Hit { row: &rows[i], unit: None, facts }));
}
fn empty<'a>(units: &'a [Value], found: &mut Found<'a>) {
    let parents = units.iter().filter_map(|u| split_dn(field(u, "dn"))).map(|(_, p)| p.to_lowercase()).collect::<BTreeSet<_>>();
    for (i, unit) in units.iter().enumerate() {
        if parents.contains(&field(unit, "dn").to_lowercase()) || unit["count"].as_u64().is_some_and(|n| n > 0) {
            continue;
        }
        if unit["at"].is_null() || !field(unit, "warning").is_empty() || unit["count"].as_u64() != Some(0) {
            found.unknown += 1;
            continue;
        }
        found.hits.push(Hit { row: unit, unit: Some(i), facts: vec!["Aucun compte, poste, groupe ni sous-unité connue".into()] });
    }
}
fn names<'a>(units: &'a [Value], found: &mut Found<'a>) {
    let mut same = BTreeMap::<String, usize>::new();
    for unit in units {
        *same.entry(fold(field(unit, "name"))).or_default() += 1;
    }
    for (i, unit) in units.iter().enumerate() {
        match same.get(&fold(field(unit, "name"))) {
            _ if field(unit, "name").is_empty() => found.unknown += 1,
            Some(n) if *n > 1 => found.hits.push(Hit { row: unit, unit: Some(i), facts: vec![format!("Nom porté par {n} unités")] }),
            _ => (),
        }
    }
}

#[cfg(test)]
#[path = "hygiene_tests.rs"]
mod tests;
