//! Atelier de diagnostic sur les fiches WAPT déjà autorisées. Les indices ne
//! sont jamais conservés d’une requête à la suivante. Seuls les choix de
//! lecture et les recherches de la session restent en mémoire.
use crate::insights::{reach, state, UPGRADE};
use crate::{formats, studio::escape};
use serde_json::{json, Value};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use time::{Date, Month, OffsetDateTime};

type Result<T> = std::result::Result<T, String>;
const INVALID: &str = "Critères d’analyse invalides. Relisez le formulaire.";
const EMPTY: &str = "Aucun poste ne correspond au périmètre et aux critères actuels.";
const PAGE: usize = 25;
const VALUES: usize = 12;

// Identifiant local, libellé et origine WAPT. Même périmètre que la
// projection des fiches de queries.rs, sans parcours libre du JSON.
type Field = (&'static str, &'static str, &'static str);
const FIELDS: &[Field] = &[
    ("name", "Poste", "computer_name"),
    ("fqdn", "Nom DNS", "computer_fqdn"),
    ("uuid", "Identifiant WAPT", "uuid"),
    ("version", "Version de l’agent", "wapt_version"),
    ("status", "État WAPT", "host_status"),
    ("audit", "Audit", "audit_status"),
    ("reachable", "Connexion", "reachable"),
    ("contact", "Dernier contact", "last_seen_on"),
    (
        "inventory",
        "Inventaire",
        "last_inventory_on · host_info/updated_on",
    ),
    ("site", "Site AD", "computer_ad_site"),
    ("ou", "Unité d’organisation", "computer_ad_ou"),
    ("os", "Système", "os_name"),
    ("model", "Modèle", "productname"),
    (
        "user",
        "Utilisateur",
        "connected_users · last_logged_on_user",
    ),
    ("ip", "Adresses IP", "connected_ips · main_ip"),
    ("mac_addresses", "Adresses MAC", "mac_addresses"),
    ("businessSite","Site métier","Nom du poste, unité puis site AD spécifique"),
    ("siteOrigin","Origine du site","Critère retenu par WAPTEXT"),
    ("ouSite","Code de l’OU","computer_ad_ou"),
    ("siteIssue","Écart de site","Comparaison du nom et de l’unité"),
    ("serviceCode","Service","Code de service du nom de poste"),
    ("siteName","Lieu","Référentiel des sites"),
];
fn field(key: &str) -> Result<Field> {
    FIELDS
        .iter()
        .find(|f| f.0 == key)
        .copied()
        .ok_or_else(|| INVALID.into())
}
fn raw<'a>(input: &'a Value, key: &str) -> &'a str {
    input[key].as_str().unwrap_or_default().trim()
}
fn value<'a>(host: &'a Value, key: &str) -> Cow<'a, str> {
    if key == "reachable" {
        return Cow::Borrowed(reach(&host[key]));
    }
    let s = raw(host, key);
    if s.len() > 4096
        || s.chars().any(char::is_control)
        || matches!(s, "" | "?" | "—" | "-" | "–" | "N/A" | "n/a")
        || matches!(
            s.to_lowercase().as_str(),
            "non renseigné" | "non renseignée" | "inconnu" | "unknown"
        )
        || (key == "uuid" && s.trim_matches(['{', '}']) == "00000000-0000-0000-0000-000000000000")
    {
        return Cow::Borrowed("");
    }
    if matches!(key, "status" | "audit") {
        return Cow::Owned(state(&host[key], key == "audit"));
    }
    Cow::Borrowed(s)
}
pub(super) fn fold(s: &str) -> String {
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
// La comparaison porte sur les jours calendaires affichés par le serveur,
// sans supposer de fuseau pour les horodatages naïfs.
pub(crate) fn date(s: &str) -> Option<Date> {
    let s = s.split(['T', ' ']).next()?;
    if !s.is_ascii() {
        return None;
    }
    let (year, month, day) = match s.len() {
        10 if s.as_bytes()[4] == b'-' && s.as_bytes()[7] == b'-' => (&s[..4], &s[5..7], &s[8..]),
        10 if s.as_bytes()[2] == b'/' && s.as_bytes()[5] == b'/' => (&s[6..], &s[3..5], &s[..2]),
        8 => (&s[..4], &s[4..6], &s[6..]),
        _ => return None,
    };
    if !year
        .bytes()
        .chain(month.bytes())
        .chain(day.bytes())
        .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    Date::from_calendar_date(
        year.parse().ok()?,
        Month::try_from(month.parse::<u8>().ok()?).ok()?,
        day.parse().ok()?,
    )
    .ok()
}
fn version(s: &str) -> Option<Vec<u32>> {
    let mut parts = s
        .split('.')
        .map(|part| {
            if part.bytes().all(|b| b.is_ascii_digit()) {
                part.parse::<u32>().ok()
            } else {
                None
            }
        })
        .collect::<Option<Vec<_>>>()?;
    while parts.last() == Some(&0) {
        parts.pop();
    }
    Some(parts)
}
fn number(s: &str, max: usize) -> Result<usize> {
    s.parse::<usize>()
        .ok()
        .filter(|n| *n <= max)
        .ok_or_else(|| INVALID.into())
}

const TESTS: &[(&str, &str)] = &[
    ("contains", "Contient"),
    ("equal", "Est égal à"),
    ("start", "Commence par"),
    ("end", "Se termine par"),
    ("exclude", "Ne contient pas"),
    ("missing", "Est vide"),
    ("present", "Est renseigné"),
    ("older", "Date de plus de … jours"),
    ("before", "Version inférieure à"),
    ("after", "Version supérieure à"),
];
/// Textes à chercher dans une valeur affichée. Un code WAPT retrouve aussi son mot.
fn needles(key: &str, text: &str) -> Vec<String> {
    let mut all = vec![fold(text)];
    if matches!(key, "status" | "audit") {
        let word = fold(&state(&json!(text), key == "audit"));
        if !word.is_empty() && word != all[0] {
            all.push(word);
        }
    }
    all
}
#[derive(Clone, Debug)]
struct Rule {
    field: Field,
    op: &'static str,
    text: String,
    needles: Vec<String>,
}
impl Rule {
    fn parse(f: &str, op: &str, text: &str) -> Result<Self> {
        let field = field(f)?;
        let op = TESTS.iter().find(|t| t.0 == op).ok_or(INVALID)?.0;
        let text = if matches!(op, "missing" | "present") {
            ""
        } else {
            if text.is_empty() || text.chars().any(char::is_control) || text.chars().count() > 256 {
                return Err(
                    "Indiquez une valeur de 1 à 256 caractères pour chaque critère utilisé.".into(),
                );
            }
            text
        };
        if op == "older" && (!matches!(f, "contact" | "inventory") || number(text, 36500).is_err())
        {
            return Err("Pour le critère de date, choisissez Dernier contact ou Inventaire et indiquez un nombre de jours.".into());
        }
        if matches!(op, "before" | "after") && (f != "version" || version(text).is_none()) {
            return Err("Pour comparer des versions, choisissez Version de l’agent et indiquez un numéro tel que 2.6.1.".into());
        }
        Ok(Self {
            field,
            op,
            text: text.into(),
            needles: needles(f, text),
        })
    }
    fn hit(&self, h: &Value, today: Date) -> bool {
        let s = value(h, self.field.0);
        if s.is_empty() {
            return self.op == "missing";
        }
        let found = |test: fn(&str, &str) -> bool| {
            let shown = fold(&s);
            self.needles.iter().any(|n| test(&shown, n))
        };
        match self.op {
            "present" => true,
            "contains" => found(|s, n| s.contains(n)),
            "equal" => found(|s, n| s == n),
            "start" => found(|s, n| s.starts_with(n)),
            "end" => found(|s, n| s.ends_with(n)),
            "exclude" => !found(|s, n| s.contains(n)),
            "older" => date(&s)
                .zip(self.text.parse::<i64>().ok())
                .is_some_and(|(d, days)| (today - d).whole_days() > days),
            "before" | "after" => version(&s).zip(version(&self.text)).is_some_and(|(a, b)| {
                if self.op == "before" {
                    a < b
                } else {
                    a > b
                }
            }),
            _ => false,
        }
    }
}
#[derive(Clone, Debug, Default)]
struct Query {
    rules: Vec<Rule>,
    any: bool,
}
impl Query {
    fn parse(input: &Value) -> Result<Self> {
        let any = match raw(input, "match") {
            "all" => false,
            "any" => true,
            _ => return Err(INVALID.into()),
        };
        let mut rules = Vec::new();
        for i in 0..3 {
            let f = raw(input, &format!("field{i}"));
            let t = raw(input, &format!("text{i}"));
            if f.is_empty() {
                if !t.is_empty() {
                    return Err("Choisissez le champ correspondant à chaque valeur.".into());
                }
                continue;
            }
            rules.push(Rule::parse(f, raw(input, &format!("test{i}")), t)?);
        }
        if rules.is_empty() {
            return Err("Ajoutez au moins un critère à votre recherche.".into());
        }
        Ok(Self { rules, any })
    }
    fn hit(&self, h: &Value, today: Date) -> bool {
        if self.any {
            self.rules.iter().any(|r| r.hit(h, today))
        } else {
            self.rules.iter().all(|r| r.hit(h, today))
        }
    }
    fn summary(&self) -> String {
        self.rules
            .iter()
            .map(|r| {
                let op = TESTS
                    .iter()
                    .find(|t| t.0 == r.op)
                    .map(|t| t.1)
                    .unwrap_or_default();
                if r.op == "older" {
                    format!("{} · plus de {} jours", r.field.1, r.text)
                } else {
                    format!("{} · {} {}", r.field.1, op.to_lowercase(), r.text)
                        .trim()
                        .to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join(if self.any { " OU " } else { " ET " })
    }
}

struct Recipe {
    label: &'static str,
    rule: &'static str,
    next: &'static str,
    detail: &'static str,
}
const RECIPES:&[Recipe]=&[
    Recipe{label:"Erreurs en ligne",rule:"Postes joignables en erreur WAPT.",next:"Ouvrez une fiche et vérifiez les paquets en erreur avant toute relance.",detail:"status"},
    Recipe{label:"Mises à jour en ligne",rule:"Mise à jour attendue sur un poste joignable.",next:"Regroupez les postes par site puis vérifiez les versions concernées.",detail:"version"},
    Recipe{label:"Interventions différées",rule:"Erreur ou mise à jour sur un poste hors ligne.",next:"Consultez les dates de dernier contact avant de planifier une intervention.",detail:"contact"},
    Recipe{label:"Échecs d’audit",rule:"Le dernier audit WAPT remonte une erreur.",next:"Vérifiez le détail de l’audit dans la fiche de chaque poste.",detail:"audit"},
    Recipe{label:"Contacts anciens",rule:"Dernier contact antérieur au seuil en jours.",next:"Distinguez les postes en réserve des machines qui ne remontent plus dans WAPT.",detail:"contact"},
    Recipe{label:"Inventaires en retard",rule:"Écart supérieur au seuil entre contact et inventaire.",next:"Comparez les dates signalées. La fiche de l’agent peut être plus récente que l’inventaire.",detail:"inventory"},
    Recipe{label:"Agents divergents",rule:"Version différente de la version la plus fréquente.",next:"Comparez les numéros avant de décider. Une version différente peut être plus récente.",detail:"version"},
    Recipe{label:"Noms incohérents",rule:"Nom court différent du premier segment DNS.",next:"Vérifiez le DNS et la fiche annuaire avant de corriger un nom.",detail:"fqdn"},
    Recipe{label:"Données manquantes",rule:"UUID, nom, version, état ou date de contact indisponibles.",next:"Ouvrez le dictionnaire pour identifier les champs absents ou consulter les dates brutes.",detail:"uuid"},
];
struct Audit {
    total: usize,
    hits: [Vec<usize>; RECIPES.len()],
    reference: Option<String>,
    affected: usize,
}
impl Audit {
    fn new(hosts: &[Value], scope: &[usize], today: Date, days: i64) -> Self {
        let mut versions = BTreeMap::new();
        for &i in scope {
            let v = value(&hosts[i], "version");
            if !v.is_empty() {
                *versions.entry(v).or_insert(0usize) += 1;
            }
        }
        let max = versions.values().max().copied().unwrap_or_default();
        let mut top = versions.into_iter().filter(|(_, count)| *count == max);
        let reference = top
            .next()
            .filter(|_| top.next().is_none())
            .map(|(v, _)| v.into_owned());
        let mut audit = Self {
            total: scope.len(),
            hits: Default::default(),
            reference,
            affected: 0,
        };
        for &i in scope {
            let h = &hosts[i];
            let status = value(h, "status");
            let link = reach(&h["reachable"]);
            let contact = date(&value(h, "contact"));
            let inventory = date(&value(h, "inventory"));
            let agent = value(h, "version");
            let name = value(h, "name");
            let dns = value(h, "fqdn");
            let names = name.split('.').next().zip(dns.split('.').next());
            let flags = [
                link == "Joignable" && status == "Erreur",
                link == "Joignable" && status == UPGRADE,
                link == "Hors ligne" && matches!(status.as_ref(), "Erreur" | UPGRADE),
                value(h, "audit") == "Erreur",
                contact.is_some_and(|d| (today - d).whole_days() > days),
                contact
                    .zip(inventory)
                    .is_some_and(|(c, d)| (c - d).whole_days() > days),
                audit
                    .reference
                    .as_ref()
                    .is_some_and(|refv| !agent.is_empty() && !refv.eq_ignore_ascii_case(&agent)),
                names.is_some_and(|(name, dns)| {
                    !name.is_empty() && !dns.is_empty() && !name.eq_ignore_ascii_case(dns)
                }),
                name.is_empty()
                    || value(h, "uuid").is_empty()
                    || agent.is_empty()
                    || status.is_empty()
                    || contact.is_none(),
            ];
            audit.affected += usize::from(flags.contains(&true));
            for (bucket, flag) in audit.hits.iter_mut().zip(flags) {
                if flag {
                    bucket.push(i);
                }
            }
        }
        audit
    }
}

#[derive(Default, Copy, Clone, PartialEq, Eq)]
enum Tab {
    #[default]
    Diagnose,
    Dictionary,
    Custom,
}

pub struct State {
    tab: Tab,
    selection: bool,
    days: i64,
    recipe: usize,
    column: Field,
    chosen: Option<String>,
    facet_page: usize,
    needle: String,
    query: Query,
    saved: Vec<Query>,
    page: usize,
}
impl Default for State {
    fn default() -> Self {
        Self {
            tab: Tab::Diagnose,
            selection: false,
            days: 30,
            recipe: 0,
            column: FIELDS[3],
            chosen: None,
            facet_page: 0,
            needle: String::new(),
            query: Query::default(),
            saved: Vec::new(),
            page: 0,
        }
    }
}

fn button(out: &mut String, op: &str, key: &str, label: &str, class: &str) {
    let _ = write!(
        out,
        r#"<button type="button" class="{class}" data-op="{op}" data-key="{}">{}</button>"#,
        escape(key),
        escape(label)
    );
}
fn option(out: &mut String, key: &str, label: &str, active: bool) {
    let _ = write!(
        out,
        r#"<option value="{}"{}>{}</option>"#,
        escape(key),
        if active { " selected" } else { "" },
        escape(label)
    );
}
fn pager(out: &mut String, op: &str, page: usize, pages: usize) {
    if pages <= 1 {
        return;
    }
    out.push_str(r#"<div class="ws-row">"#);
    if page > 0 {
        button(out, op, &(page - 1).to_string(), "Précédent", "outline")
    }
    let _ = write!(out, "<span>Page {} sur {pages}</span>", page + 1);
    if page + 1 < pages {
        button(out, op, &(page + 1).to_string(), "Suivant", "outline")
    }
    out.push_str("</div>");
}
/// Site ou unité que désigne une valeur du champ, pour son clic droit.
fn object(field: &str, v: &str) -> String {
    super::target(&match field {
        _ if v.is_empty() => return String::new(),
        "businessSite" => json!({"on":"site","name":v,"code":v}),
        "site" => json!({"on":"site","name":v,"ad":v}),
        "ou" => json!({"on":"ou","dn":v}),
        _ => return String::new(),
    })
}
fn percent(n: usize, total: usize) -> String {
    if total == 0 {
        return "–".into();
    }
    format!("{:.1} %", 100.0 * n as f64 / total as f64).replace('.', ",")
}
fn visible(s: &str) -> String {
    if s.is_empty() {
        "–".into()
    } else if s.chars().count() > 90 {
        format!("{}…", s.chars().take(89).collect::<String>())
    } else {
        s.into()
    }
}
fn cell(s: &str) -> String {
    let s = s.trim().replace(['\t', '\n', '\r'], " ");
    if s.starts_with(['=', '+', '-', '@']) {
        format!("'{s}")
    } else {
        s
    }
}
fn export(
    hosts: &[Value],
    positions: &[usize],
    columns: &[Field],
    summary: &str,
) -> Result<String> {
    let mut out = format!("Analyse WAPT\t{}\r\n", cell(summary));
    out.push_str(&columns.iter().map(|f| f.1).collect::<Vec<_>>().join("\t"));
    out.push_str("\r\n");
    for &i in positions {
        for (j, f) in columns.iter().enumerate() {
            if j > 0 {
                out.push('\t');
            }
            out.push_str(&cell(&value(&hosts[i], f.0)));
        }
        out.push_str("\r\n");
        if out.len() > 8 * 1024 * 1024 {
            return Err("Bilan volumineux. Réduisez le périmètre avant d’enregistrer.".into());
        }
    }
    Ok(out)
}

impl State {
    fn update(&mut self, input: &Value) -> Result<()> {
        let op = raw(input, "op");
        let key = raw(input, "key");
        match op {
            "open" | "focus" | "export" | "summary" => return Ok(()),
            "scope" => {
                let days = number(raw(input, "days"), 36500)? as i64;
                let selection = match raw(input, "source") {
                    "all" => false,
                    "selected" => true,
                    _ => return Err(INVALID.into()),
                };
                self.selection = selection;
                self.days = days;
                self.facet_page = 0;
            }
            "tab" => {
                self.tab = match key {
                    "diagnose" => Tab::Diagnose,
                    "fields" => Tab::Dictionary,
                    "custom" => Tab::Custom,
                    _ => return Err(INVALID.into()),
                }
            }
            "recipe" => {
                self.tab = Tab::Diagnose;
                self.recipe = number(key, RECIPES.len() - 1)?;
            }
            "field" | "absent" => {
                self.column = field(key)?;
                self.chosen = (op == "absent").then(String::new);
                self.tab = Tab::Dictionary;
                self.facet_page = 0;
                self.needle.clear();
            }
            "resetValue" => self.chosen = None,
            "value" if self.tab == Tab::Dictionary => {
                if key.len() > 4096 || key.chars().any(char::is_control) {
                    return Err(INVALID.into());
                }
                self.chosen = Some(key.into());
            }
            "findValue" => {
                self.needle = raw(input, "needle").chars().take(120).collect();
                self.facet_page = 0;
            }
            "another" => {
                self.facet_page = number(key, usize::MAX)?;
                return Ok(());
            }
            "apply" => {
                self.query = Query::parse(input)?;
                self.tab = Tab::Custom;
            }
            "clear" => self.query = Query::default(),
            "pin" if !self.query.rules.is_empty() => {
                let name = self.query.summary();
                if self.saved.iter().any(|q| q.summary() == name) {
                    return Err("Cette recherche est déjà mémorisée.".into());
                }
                if self.saved.len() >= 12 {
                    return Err("Retirez une recherche avant d’en mémoriser une nouvelle.".into());
                }
                self.saved.push(self.query.clone());
            }
            "forget" | "reuse" => {
                let i = number(key, usize::MAX)?;
                let q = self.saved.get(i).ok_or(INVALID)?;
                if op == "reuse" {
                    self.query = q.clone();
                    self.tab = Tab::Custom;
                } else {
                    self.saved.remove(i);
                }
            }
            "page" => {
                self.page = number(key, usize::MAX)?;
                return Ok(());
            }
            _ => return Err("Commande d’analyse inconnue.".into()),
        }
        self.page = 0;
        Ok(())
    }
    fn header(&self, out: &mut String, total: usize, selected: usize, scope: usize) {
        out.push_str(r#"<div class="stack"><section class="card tint"><div class="between"><div class="ws-row">"#);
        for (tab, key, label) in [
            (Tab::Diagnose, "diagnose", "Diagnostic"),
            (Tab::Dictionary, "fields", "Dictionnaire des champs"),
            (Tab::Custom, "custom", "Recherche multicritère"),
        ] {
            button(
                out,
                "tab",
                key,
                label,
                if self.tab == tab {
                    "gradient"
                } else {
                    "outline"
                },
            );
        }
        let _ = write!(
            out,
            r#"</div><span class="tag">{scope} fiches dans le périmètre</span></div>
        <form class="ws-row" data-op="scope"><label class="field fill"><span>Périmètre WAPT</span><select name="source">"#
        );
        option(
            out,
            "all",
            &format!("Parc chargé · {total}"),
            !self.selection,
        );
        option(
            out,
            "selected",
            &format!("Sélection de Postes · {selected}"),
            self.selection,
        );
        let _ = write!(
            out,
            r#"</select></label><label class="field"><span>Seuil du diagnostic en jours</span>
        <input type="number" name="days" min="0" max="36500" required value="{}"></label>
        <button class="soft" type="submit" data-op="scope">Appliquer le périmètre</button>
        <button class="link" type="button" data-view="Postes">Ouvrir Postes</button>
        <button class="link" type="button" data-view="Requetes">Requêtes serveur</button>
        </form></section>"#,
            self.days
        );
        if scope == 0 {
            let message = if total == 0 {
                "Chargez un inventaire depuis Postes pour démarrer l’analyse."
            } else {
                "La sélection est vide. Cochez des postes ou choisissez le parc chargé."
            };
            let _ = write!(out, r#"<div class="ws-alert">{message}</div>"#);
        }
    }
    fn diagnostics(&self, out: &mut String, audit: &Audit) {
        let _ = write!(
            out,
            r#"<section class="card"><div class="between"><h3>Points à examiner</h3><span>{} fiches distinctes sur {} · Les catégories peuvent se recouper.</span></div><div class="ws-grid">"#,
            audit.affected, audit.total
        );
        for (i, (recipe, ids)) in RECIPES.iter().zip(&audit.hits).enumerate() {
            let _ = write!(
                out,
                r#"<div class="ws-metric"><strong>{}</strong><span>{} · {}</span>"#,
                ids.len(),
                recipe.label,
                percent(ids.len(), audit.total)
            );
            button(
                out,
                "recipe",
                &i.to_string(),
                if i == self.recipe {
                    "Filtre actif"
                } else {
                    "Voir les postes"
                },
                if i == self.recipe { "gradient" } else { "soft" },
            );
            out.push_str("</div>")
        }
        let _ = write!(
            out,
            r#"</div><p>Version la plus fréquente dans ce périmètre · {}. Seuil de {} jours calendaires, d’après les dates WAPT. Une date absente ne compte pas comme un contact ancien.</p></section>"#,
            audit
                .reference
                .as_deref()
                .map(|v| escape(&visible(v)))
                .unwrap_or_else(|| "indéterminée (données absentes ou ex æquo)".into()),
            self.days
        );
    }
    fn custom(&self, out: &mut String) {
        out.push_str(r#"<section class="card"><div class="between"><h3>Composer une recherche</h3><span>Trois critères maximum</span></div>
        <form class="stack" data-op="apply">"#);
        for i in 0..3 {
            let rule = self.query.rules.get(i);
            let _ = write!(
                out,
                r#"<div class="ws-row"><label class="field fill"><span>Champ {}</span><select name="field{i}">"#,
                i + 1
            );
            option(out, "", "Choisir un champ", rule.is_none());
            for f in FIELDS {
                option(out, f.0, f.1, rule.is_some_and(|r| r.field == *f))
            }
            let _ = write!(
                out,
                r#"</select></label><label class="field fill"><span>Condition</span><select name="test{i}">"#
            );
            for (op, label) in TESTS {
                option(out, op, label, rule.is_some_and(|r| r.op == *op))
            }
            let _ = write!(
                out,
                r#"</select></label><label class="field fill"><span>Valeur</span><input name="text{i}" maxlength="256" placeholder="Nom, version ou jours" value="{}"></label></div>"#,
                escape(rule.map(|r| r.text.as_str()).unwrap_or(""))
            );
        }
        out.push_str(r#"<div class="ws-row"><label class="field"><span>Combinaison</span><select name="match">"#);
        option(out, "all", "Tous les critères (ET)", !self.query.any);
        option(out, "any", "Au moins un critère (OU)", self.query.any);
        out.push_str(r#"</select></label><button class="gradient" type="submit" data-op="apply">Rechercher</button>"#);
        button(out, "clear", "", "Effacer", "link");
        out.push_str(r#"</div></form><p>Les textes ignorent la casse et les accents. Une valeur absente répond uniquement à « Est vide ». Les versions numériques se comparent composant par composant, par exemple 2.10 après 2.9.</p></section>"#);
        if !self.saved.is_empty() {
            out.push_str(r#"<section class="card"><h3>Recherches de cette session</h3>"#);
            for (i, q) in self.saved.iter().enumerate() {
                out.push_str(r#"<div class="between">"#);
                button(out, "reuse", &i.to_string(), &q.summary(), "link");
                button(out, "forget", &i.to_string(), "Retirer", "outline");
                out.push_str("</div>");
            }
            out.push_str("</section>");
        }
    }
    fn dictionary(&self, out: &mut String, hosts: &[Value], scope: &[usize]) {
        let mut distribution = Vec::new();
        out.push_str(r#"<div class="ws-pair"><section class="card"><h3>Qualité des champs</h3>
        <div class="ws-scroll"><table><thead><tr><th>Champ et source WAPT</th><th>Rempli</th><th>Valeurs distinctes</th><th>Absents</th></tr></thead><tbody>"#);
        for &f in FIELDS {
            let mut counts = BTreeMap::new();
            for &i in scope {
                *counts.entry(value(&hosts[i], f.0)).or_insert(0usize) += 1;
            }
            let missing = counts.get("").copied().unwrap_or_default();
            let distinct = counts.len() - usize::from(missing > 0);
            out.push_str("<tr><td>");
            button(
                out,
                "field",
                f.0,
                f.1,
                if self.column == f { "soft" } else { "link" },
            );
            let _ = write!(
                out,
                "<br><small>{}</small></td><td>{}</td><td>{distinct}</td><td>",
                f.2,
                percent(scope.len() - missing, scope.len())
            );
            if missing > 0 {
                button(out, "absent", f.0, &missing.to_string(), "outline")
            } else {
                out.push('0')
            }
            out.push_str("</td></tr>");
            if self.column == f {
                distribution = counts.into_iter().collect();
            }
        }
        let current = self.column;
        let _ = write!(
            out,
            r#"</tbody></table></div><p>Les absences incluent les valeurs inconnues ou non communiquées par WAPT. Les comptes portent sur les fiches du périmètre.</p></section>
        <section class="card"><h3>{} · Répartition</h3><p>Champ local <code>{}</code> · {}. Sélectionnez une valeur pour filtrer les fiches ci-dessous.</p>
        <form class="ws-row" data-op="findValue"><label class="field fill"><span>Rechercher une valeur</span><input type="search" name="needle" maxlength="120" value="{}"></label>
        <button class="outline" type="submit" data-op="findValue">Chercher</button></form>"#,
            current.1,
            current.0,
            current.2,
            escape(&self.needle)
        );
        let wanted = needles(current.0, &self.needle);
        distribution.retain(|(v, _)| wanted.iter().any(|n| fold(v).contains(n)));
        distribution.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        let pages = distribution.len().div_ceil(VALUES);
        let page = self.facet_page.min(pages.saturating_sub(1));
        if distribution.is_empty() {
            out.push_str("<p>Aucune valeur trouvée.</p>")
        } else {
            out.push_str(r#"<div class="ws-scroll"><table><thead><tr><th>Valeur</th><th>Fiches</th><th>Part du périmètre</th></tr></thead><tbody>"#);
            for (v, n) in distribution.iter().skip(VALUES * page).take(VALUES) {
                let coded = matches!(current.0, "status" | "audit");
                let hint = if coded {
                    // Un même mot regroupe plusieurs codes. L’infobulle les donne tous.
                    let codes = scope.iter().filter(|&&i| value(&hosts[i], current.0) == *v);
                    let codes = codes.map(|&i| raw(&hosts[i], current.0)).filter(|c| !c.is_empty());
                    let codes = Vec::from_iter(codes.collect::<BTreeSet<_>>()).join(", ");
                    if codes.is_empty() {
                        "Aucun code reçu de WAPT".into()
                    } else {
                        format!("Code WAPT · {codes}")
                    }
                } else {
                    v.to_string()
                };
                let shown = match current.0 {
                    _ if v.is_empty() && coded => "Inconnu ou absent".into(),
                    _ if v.is_empty() => "(vide)".into(),
                    "contact" | "inventory" => formats::wapt(v),
                    _ => escape(v),
                };
                let _ = write!(
                    out,
                    r#"<tr{}><td title="{}"><button type="button" class="{}" data-op="value" data-key="{}">{shown}</button></td><td>{n}</td><td><meter min="0" max="{}" value="{n}"></meter> {}</td></tr>"#,
                    object(current.0, v),
                    escape(&hint),
                    if self.chosen.as_deref() == Some(v) { "soft" } else { "link" },
                    escape(v),
                    scope.len(),
                    percent(*n, scope.len())
                );
            }
            out.push_str("</tbody></table></div>");
            pager(out, "another", page, pages);
        }
        if self.chosen.is_some() {
            button(out, "resetValue", "", "Toutes les valeurs", "outline")
        }
        out.push_str("</section></div>");
    }

    fn columns(&self) -> Vec<Field> {
        let mut columns = vec![FIELDS[0]];
        let mut add = |f: Field| {
            if !columns.contains(&f) {
                columns.push(f)
            }
        };
        match self.tab {
            Tab::Diagnose => {
                if let Ok(f) = field(RECIPES[self.recipe].detail) {
                    add(f)
                }
            }
            Tab::Dictionary => add(self.column),
            Tab::Custom => {
                for r in &self.query.rules {
                    add(r.field)
                }
            }
        }
        // État, connexion, version, site et date restent lisibles même
        // lorsque la sélection porte sur un autre attribut.
        for i in [4, 6, 3, 9, 7] {
            add(FIELDS[i]);
        }
        columns
    }
    fn results(
        &self,
        out: &mut String,
        hosts: &[Value],
        positions: &[usize],
        columns: &[Field],
        summary: &str,
    ) {
        let _ = write!(
            out,
            r#"<section class="card"><div class="between"><h3>Fiches correspondantes · {}</h3><div class="ws-row">"#,
            positions.len()
        );
        if !positions.is_empty() {
            button(out, "focus", "", "Afficher dans Postes", "gradient");
            button(out, "export", "", "Enregistrer le bilan", "outline");
        }
        if !summary.is_empty() {
            button(out, "summary", "", "Copier le résumé", "outline");
        }
        if self.tab == Tab::Custom {
            button(out, "pin", "", "Mémoriser la recherche", "soft")
        }
        let _ = write!(out, r#"</div></div><p>{}</p>"#, escape(summary));
        if self.tab == Tab::Diagnose {
            let recipe = &RECIPES[self.recipe];
            let _ = write!(out, "<p>{} {}</p>", recipe.rule, recipe.next);
        }
        if !positions.is_empty() {
            let pages = positions.len().div_ceil(PAGE);
            let page = self.page.min(pages.saturating_sub(1));
            pager(out, "page", page, pages);
            out.push_str(r#"<div class="ws-scroll"><table><thead><tr>"#);
            for f in columns {
                let _ = write!(out, "<th>{}</th>", f.1);
            }
            out.push_str("</tr></thead><tbody>");
            for &i in positions.iter().skip(page * PAGE).take(PAGE) {
                out.push_str("<tr>");
                for f in columns {
                    let text = value(&hosts[i], f.0);
                    let shown = match f.0 {
                        "contact" | "inventory" => formats::wapt(&text),
                        "status" => formats::state(&hosts[i][f.0], "host"),
                        "audit" => formats::state(&hosts[i][f.0], "audit"),
                        "reachable" => formats::state(&hosts[i][f.0], "reach"),
                        _ => String::new(),
                    };
                    if !shown.is_empty() {
                        let _ = write!(out, "<td>{shown}</td>");
                        continue;
                    }
                    let _ = write!(out, r#"<td title="{}">"#, escape(&text));
                    if f.0 == "name" && !text.is_empty() {
                        let _ = write!(
                            out,
                            r#"<button type="button" class="link" data-host="{i}" data-view="Accueil">{}</button>"#,
                            escape(&visible(&text))
                        );
                    } else {
                        out.push_str(&escape(&visible(&text)))
                    }
                    out.push_str("</td>");
                }
                out.push_str("</tr>");
            }
            out.push_str("</tbody></table></div><p>Le filtre et le bilan couvrent toutes les pages. Aucune action distante n’est déclenchée.</p>");
        } else {
            out.push_str("<p>Aucune fiche à afficher pour cette recherche.</p>")
        }
        out.push_str("</section>");
    }
    pub fn run(&mut self, input: &Value, hosts: &[Value], selected: &[usize]) -> Result<Value> {
        let unique = selected.iter().copied().collect::<BTreeSet<_>>();
        if unique.len() != selected.len() || unique.last().is_some_and(|&i| i >= hosts.len()) {
            return Err("Sélection périmée. Actualisez Postes.".into());
        }
        self.update(input)?;
        let scope = if self.selection {
            unique.into_iter().collect::<Vec<_>>()
        } else {
            (0..hosts.len()).collect()
        };
        let mut out = String::new();
        self.header(&mut out, hosts.len(), selected.len(), scope.len());
        let today = OffsetDateTime::now_utc().date();
        let mut response = json!({});
        let total = scope.len();
        let mut points = String::new();
        let (mut positions, summary) = match self.tab {
            Tab::Diagnose => {
                let mut audit = Audit::new(hosts, &scope, today, self.days);
                self.diagnostics(&mut out, &audit);
                for (recipe, ids) in RECIPES.iter().zip(&audit.hits) {
                    let _ = write!(points, "\n{} : {}", recipe.label, ids.len());
                }
                let mut title = RECIPES[self.recipe].label.to_owned();
                match self.recipe {
                    4 | 5 => title.push_str(&format!(" · seuil de {} jours", self.days)),
                    6 => title.push_str(&format!(
                        " · référence {}",
                        audit.reference.as_deref().unwrap_or("indéterminée")
                    )),
                    _ => {}
                }
                (std::mem::take(&mut audit.hits[self.recipe]), title)
            }
            Tab::Dictionary => {
                self.dictionary(&mut out, hosts, &scope);
                let title = if let Some(v) = &self.chosen {
                    format!(
                        "{} · {}",
                        self.column.1,
                        if v.is_empty() { "(vide)" } else { v }
                    )
                } else {
                    format!("{} · toutes les valeurs", self.column.1)
                };
                let ids = scope
                    .into_iter()
                    .filter(|&i| {
                        self.chosen
                            .as_deref()
                            .is_none_or(|v| value(&hosts[i], self.column.0) == v)
                    })
                    .collect();
                (ids, title)
            }
            Tab::Custom => {
                self.custom(&mut out);
                if self.query.rules.is_empty() {
                    (Vec::new(), String::new())
                } else {
                    (
                        scope
                            .into_iter()
                            .filter(|&i| self.query.hit(&hosts[i], today))
                            .collect(),
                        self.query.summary(),
                    )
                }
            }
        };
        positions.sort_by_cached_key(|&i| raw(&hosts[i], "name").to_lowercase());
        let columns = self.columns();
        let op = raw(input, "op");
        if matches!(op, "focus" | "export") {
            if positions.is_empty() {
                return Err(EMPTY.into());
            }
            if op == "focus" {
                response["focus"] = json!(positions);
                response["label"] = json!(match self.tab {
                    Tab::Diagnose => RECIPES[self.recipe].label,
                    Tab::Dictionary => self.column.1,
                    Tab::Custom => "Recherche multicritère",
                });
            } else {
                response["export"] = json!(export(hosts, &positions, &columns, &summary)?);
            }
        }
        if op == "summary" {
            if summary.is_empty() {
                return Err(EMPTY.into());
            }
            let scope = if self.selection { "Sélection de Postes" } else { "Parc chargé" };
            response["copy"] = json!(format!(
                "Analyse du parc · {summary}\nEffectif : {} sur {total}\nPérimètre : {scope}{points}",
                positions.len()
            ));
        }
        if !summary.is_empty() {
            self.results(&mut out, hosts, &positions, &columns, &summary)
        }
        out.push_str("</div>");
        response["html"] = json!(out);
        Ok(response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Vec<Value> {
        vec![
            json!({"uuid":"a","name":"PC-A","fqdn":"pc-a.test","version":"2.10.0","status":"ERROR","reachable":true,"site":"Nord","contact":"2026-03-30","inventory":"2026-03-01","audit":"OK"}),
            json!({"uuid":"b","name":"PC-B","fqdn":"pc-b.test","version":"2.9","status":"TO-UPGRADE","reachable":"CONNECTED","site":"Est","contact":"2026-02-20T14:00:00","inventory":"2026-02-20","audit":"ERROR"}),
            json!({"uuid":"c","name":"PC-C","fqdn":"autre.test","version":"2.10.0","status":"ERROR","reachable":"DISCONNECTED","site":"Est","contact":"30/03/2026","inventory":"2026-01-11","audit":"OK"}),
            json!({"uuid":"d","name":"PC-D","status":"ERROR","reachable":"UNKNOWN","site":"—","contact":"31/02/2026","audit":"OK"}),
        ]
    }
    fn focus(s: &mut State, hosts: &[Value], selected: &[usize]) -> Value {
        s.run(&json!({"op":"focus"}), hosts, selected).unwrap()["focus"].clone()
    }
    #[test]
    fn diagnostic_partage_les_etats_du_tableau_de_bord() {
        let hosts = sample();
        let today = date("2026-03-31").unwrap();
        let audit = Audit::new(&hosts, &[0, 1, 2, 3], today, 30);
        assert_eq!(
            audit.hits,
            [
                vec![0],
                vec![1],
                vec![2],
                vec![1],
                vec![1],
                vec![2],
                vec![1],
                vec![2],
                vec![3]
            ]
        );
        assert_eq!(audit.affected, 4);
        let tie = Audit::new(&hosts, &[0, 1], today, 30);
        assert!(tie.reference.is_none());
        assert!(tie.hits[6].is_empty());
        assert!(date("2026-02-29").is_none());
        assert_eq!(date("29/02/2024 12:00"), date("20240229"));
    }
    #[test]
    fn resume_copie_et_dernier_champ_garde() {
        let hosts = sample();
        let n = hosts.len();
        let mut s = State::default();
        let ask = |s: &mut State, form: Value, ids: &[usize]| s.run(&form, &hosts, ids);
        let v = ask(&mut s, json!({"op":"summary"}), &[]).unwrap();
        let text = v["copy"].as_str().unwrap();
        assert!(text.contains(&format!("sur {n}\nPérimètre : Parc chargé")) && text.contains(RECIPES[1].label), "{text}");
        ask(&mut s, json!({"op":"field","key":"businessSite"}), &[]).unwrap();
        // Quitter l’écran et revenir garde le champ, et le résumé le nomme.
        let back = ask(&mut s, json!({"op":"open"}), &[]).unwrap();
        assert!(back["copy"].is_null());
        assert!(s.tab == Tab::Dictionary && s.column.0 == "businessSite");
        ask(&mut s, json!({"op":"scope","source":"selected","days":"30"}), &[0]).unwrap();
        let v = ask(&mut s, json!({"op":"summary"}), &[0]).unwrap();
        assert!(v["copy"].as_str().unwrap().ends_with("Effectif : 1 sur 1\nPérimètre : Sélection de Postes"));
        ask(&mut s, json!({"op":"clear"}), &[]).unwrap();
        ask(&mut s, json!({"op":"tab","key":"custom"}), &[]).unwrap();
        assert!(ask(&mut s, json!({"op":"summary"}), &[]).is_err());
    }
    #[test]
    fn selection_vide_n_elargit_pas_le_perimetre() {
        let hosts = sample();
        let mut s = State::default();
        for selection in [&[0, 0][..], &[4][..]] {
            assert!(s.run(&json!({"op":"open"}), &hosts, selection).is_err());
        }
        s.run(
            &json!({"op":"scope","source":"selected","days":"0"}),
            &hosts,
            &[0],
        )
        .unwrap();
        assert_eq!(focus(&mut s, &hosts, &[0]), json!([0]));
        for selection in [&[1][..], &[][..]] {
            assert!(s.run(&json!({"op":"focus"}), &hosts, selection).is_err());
            assert!(s.run(&json!({"op":"export"}), &hosts, selection).is_err());
        }
        let page = s.run(&json!({"op":"open"}), &[], &[]).unwrap();
        assert!(page["html"]
            .as_str()
            .unwrap()
            .contains("Chargez un inventaire"));
    }
    #[test]
    fn un_etat_garde_son_code_et_une_date_son_instant() {
        let hosts = [
            json!({"uuid":"a","name":"PC-A","status":"TO-UPGRADE","contact":"2026-12-30T17:24:00Z"}),
            json!({"uuid":"b","name":"PC-B","status":"UPGRADE-NEEDED","audit":"NEUF"}),
            json!({"uuid":"c","name":"PC-C","status":"UNKNOWN"}),
        ];
        let mut state = State::default();
        let mut page = |column: &str| {
            let out = state.run(&json!({"op":"field","key":column}), &hosts, &[]).unwrap();
            out["html"].as_str().unwrap().to_owned()
        };
        let html = page("status");
        assert!(html.contains(r#"title="Code WAPT · TO-UPGRADE, UPGRADE-NEEDED""#), "{html}");
        assert!(html.contains(">À mettre à jour</button></td><td>2</td>"));
        assert!(html.contains(">Inconnu ou absent</button>"));
        assert!(html.contains(r#"title="Code WAPT · UNKNOWN""#));
        assert!(html.contains(r#"<data class="host" value="UPGRADE-NEEDED">"#));
        // Un audit jamais lancé n’a pas de code : l’infobulle le dit au lieu de s’arrêter court.
        assert!(page("audit").contains(r#"title="Aucun code reçu de WAPT""#));
        let html = page("contact");
        assert!(html.contains(r#"<time datetime="2026-12-30T17:24:00Z">"#));
        assert!(html.contains("<td>–</td>"));
    }
    #[test]
    fn un_etat_se_cherche_par_son_mot_ou_par_son_code() {
        let hosts = [
            json!({"uuid":"a","name":"PC-A","status":"TO-UPGRADE","audit":"WARNING"}),
            json!({"uuid":"b","name":"PC-B","status":"RUNNING","audit":"OK"}),
            json!({"uuid":"c","name":"PC-C","status":"NEUF"}),
        ];
        let today = OffsetDateTime::now_utc().date();
        for (field, op, text, wanted) in [
            ("status", "equal", "À mettre à jour", 1),
            ("status", "equal", "TO-UPGRADE", 1),
            ("status", "equal", "running", 1),
            ("status", "exclude", "RUNNING", 2),
            ("audit", "equal", "WARNING", 1),
            ("audit", "contains", "avert", 1),
            ("status", "contains", "NEUF", 1),
            ("status", "contains", "mettre", 1),
        ] {
            let rule = Rule::parse(field, op, text).unwrap();
            let hits = hosts.iter().filter(|h| rule.hit(h, today)).count();
            assert_eq!(hits, wanted, "{field} {op} {text}");
        }
        // Le dictionnaire des champs cherche de la même façon.
        let mut state = State::default();
        let mut page = |form: Value| {
            let out = state.run(&form, &hosts, &[]).unwrap();
            out["html"].as_str().unwrap().to_owned()
        };
        page(json!({"op":"field","key":"status"}));
        let html = page(json!({"op":"findValue","needle":"to-upgrade"}));
        assert!(html.contains(">À mettre à jour</button>") && !html.contains(">En cours</button>"));
    }
    #[test]
    fn dictionnaire_filtre_sans_propriete_arbitraire() {
        let hosts = sample();
        let mut s = State::default();
        let page = s
            .run(&json!({"op":"absent","key":"site"}), &hosts, &[])
            .unwrap();
        assert!(page["html"].as_str().unwrap().contains("computer_ad_site"));
        assert_eq!(focus(&mut s, &hosts, &[]), json!([3]));
        s.run(&json!({"op":"value","key":"Est"}), &hosts, &[])
            .unwrap();
        assert_eq!(focus(&mut s, &hosts, &[]), json!([1, 2]));
        s.run(&json!({"op":"resetValue"}), &hosts, &[]).unwrap();
        assert_eq!(focus(&mut s, &hosts, &[]), json!([0, 1, 2, 3]));
        assert!(s
            .run(&json!({"op":"field","key":"host_info"}), &hosts, &[])
            .is_err());
        assert!(s
            .run(&json!({"op":"recipe","key":"999"}), &hosts, &[])
            .is_err());
    }
    #[test]
    fn clic_droit_sur_un_site_ou_une_unite() {
        let mut hosts = sample();
        hosts[0]["businessSite"] = json!("NO");
        hosts[0]["ou"] = json!("OU=Nord,DC=wxdemo,DC=local");
        let mut s = State::default();
        let mut objects = |key: &str| {
            let page = s.run(&json!({"op":"field","key":key}), &hosts, &[]).unwrap();
            crate::studio::targets(page["html"].as_str().unwrap())
        };
        assert_eq!(objects("businessSite"), [json!({"on":"site","name":"NO","code":"NO"})]);
        assert_eq!(objects("ou"), [json!({"on":"ou","dn":"OU=Nord,DC=wxdemo,DC=local"})]);
        // Un poste sans site ne donne pas un site vide.
        let sites = ["Est", "Nord"].map(|v| json!({"on":"site","name":v,"ad":v}));
        assert_eq!(objects("site"), sites);
        assert!(objects("status").is_empty());
    }
    #[test]
    fn recherche_et_ou_favoris_et_versions() {
        let hosts = sample();
        let mut s = State::default();
        let mut q = json!({"op":"apply","field0":"site","test0":"equal","text0":"Ést","field1":"version","test1":"before","text1":"2.10","field2":"audit","test2":"equal","text2":"Erreur","match":"all"});
        s.run(&q, &hosts, &[]).unwrap();
        assert_eq!(focus(&mut s, &hosts, &[]), json!([1]));
        s.run(&json!({"op":"pin"}), &hosts, &[]).unwrap();
        q["match"] = json!("any");
        s.run(&q, &hosts, &[]).unwrap();
        assert_eq!(focus(&mut s, &hosts, &[]), json!([1, 2]));
        s.run(&json!({"op":"reuse","key":"0"}), &hosts, &[])
            .unwrap();
        assert_eq!(focus(&mut s, &hosts, &[]), json!([1]));
        s.run(&json!({"op":"forget","key":"0"}), &hosts, &[])
            .unwrap();
        assert!(s.saved.is_empty());
        q["test1"] = json!("older");
        assert!(s.run(&q, &hosts, &[]).is_err());
        assert!(Rule::parse("version", "after", "2.7-beta").is_err());
        assert_eq!(version("2.7.0"), version("2.7"));
        assert!(Rule::parse("contact", "older", "15")
            .unwrap()
            .hit(&hosts[1], date("2026-03-31").unwrap()));
    }
    #[test]
    fn html_et_export_inertes() {
        let hosts = vec![
            json!({"uuid":"a","name":"=1+1","site":"<img src=x onerror=alert(1)>","extra":"HORS_PROJECTION"}),
        ];
        let mut s = State::default();
        let page = s
            .run(&json!({"op":"field","key":"site"}), &hosts, &[])
            .unwrap();
        let html = page["html"].as_str().unwrap();
        assert!(html.contains("&lt;img"));
        assert!(!html.contains("<img") && !html.contains("HORS_PROJECTION"));
        let response = s.run(&json!({"op":"export"}), &hosts, &[]).unwrap();
        let export = response["export"].as_str().unwrap();
        assert!(export.contains("'=1+1"));
        assert!(!export.contains("HORS_PROJECTION"));
    }
    #[test]
    fn toutes_les_pages_y_compris_apres_un_changement_du_parc() {
        let mut hosts=(0..2843).map(|i|json!({"uuid":i.to_string(),"name":format!("PC-{i:04}"),"status":"ERROR","reachable":true})).collect::<Vec<_>>();
        let mut s = State::default();
        let page = s
            .run(&json!({"op":"page","key":"113"}), &hosts, &[])
            .unwrap();
        assert!(page["html"].as_str().unwrap().contains("PC-2842"));
        assert_eq!(focus(&mut s, &hosts, &[]).as_array().unwrap().len(), 2843);
        let bilan = s.run(&json!({"op":"export"}), &hosts, &[]).unwrap();
        assert_eq!(bilan["export"].as_str().unwrap().lines().count(), 2845);
        hosts.truncate(2);
        assert_eq!(focus(&mut s, &hosts, &[]), json!([0, 1]));
    }
}
