//! Supervision AD actualisable (filtres sauvegardés -> widgets avec validité
//! et périmètre explicites, agrégats sans identifiants, bilan et présentation)
//! et sondes personnalisées réutilisables sur lectures d’inventaire existantes
//! uniquement (métriques sur liste fermée, historique borné, synthèse et widget).
//! Aucune exécution libre, aucun balayage réseau, aucun identifiant dans les agrégats.
use super::*;
use crate::directory::{branch_in_scope, validate_ldap_filter};
use crate::insights::{reach, state as wapt_state, UPGRADE};
use time::{Date, Month};

const MAX_WIDGETS: usize = 20;
const MAX_WIDGET_HISTORY: usize = 24;
const MAX_PROBES: usize = 20;
const MAX_PROBE_HISTORY: usize = 30;
pub(super) const MIN_TTL_MINUTES: u64 = 5;
pub(super) const MAX_TTL_MINUTES: u64 = 10_080;

const AD_ALERT_LABELS: [&str; 6] = [
    "Verrouillés",
    "Désactivés",
    "Comptes expirés",
    "Mots de passe expirés",
    "Échéance sous 14 jours",
    "Changement obligatoire",
];

pub(super) const AD_WIDGET_METRICS: &[(&str, &str, &str)] = &[
    ("total", "Effectif total", "Répartition des objets par type"),
    (
        "alerts",
        "Alertes de comptes",
        "Comptes ayant au moins une alerte AD",
    ),
    (
        "locked",
        "Utilisateurs verrouillés",
        "Verrouillage des comptes utilisateurs",
    ),
    (
        "disabled",
        "Comptes désactivés",
        "Activation des utilisateurs et ordinateurs",
    ),
    (
        "accountExpiry",
        "Échéances de comptes",
        "Comptes expirés ou sous 14 jours",
    ),
    (
        "passwordExpiry",
        "Échéances de mots de passe",
        "Mots de passe expirés ou sous 14 jours",
    ),
    (
        "activity",
        "Inactivité AD ≥ 90 j",
        "Dernière connexion AD estimée",
    ),
    (
        "waptLink",
        "Postes AD sans lien WAPT",
        "Rapprochement avec l’inventaire WAPT chargé",
    ),
];

pub(super) const WIDGET_CHARTS: &[(&str, &str)] = &[
    ("bar", "Barres"),
    ("number", "Chiffre clé"),
    ("column", "Colonnes"),
    ("ring", "Anneau"),
    ("line", "Courbe d’historique"),
    ("table", "Tableau"),
];

pub(super) struct ProbeMetric {
    pub(super) id: &'static str,
    pub(super) label: &'static str,
    pub(super) source: &'static str,
    pub(super) uses_days: bool,
    pub(super) hint: &'static str,
}

pub(super) const PROBE_METRICS: &[ProbeMetric] = &[
    ProbeMetric {
        id: "wapt_errors",
        label: "Postes WAPT en erreur",
        source: "wapt",
        uses_days: false,
        hint: "Inventaire WAPT chargé · état WAPT en erreur",
    },
    ProbeMetric {
        id: "wapt_upgrades",
        label: "Postes WAPT à mettre à jour",
        source: "wapt",
        uses_days: false,
        hint: "Inventaire WAPT chargé · mises à jour attendues",
    },
    ProbeMetric {
        id: "wapt_audit_errors",
        label: "Échecs d’audit WAPT",
        source: "wapt",
        uses_days: false,
        hint: "Inventaire WAPT chargé · dernier audit en erreur",
    },
    ProbeMetric {
        id: "wapt_offline",
        label: "Postes WAPT hors ligne",
        source: "wapt",
        uses_days: false,
        hint: "Inventaire WAPT chargé · état hors ligne",
    },
    ProbeMetric {
        id: "wapt_stale_contact",
        label: "Contacts WAPT anciens",
        source: "wapt",
        uses_days: true,
        hint: "Inventaire WAPT chargé · dernier contact antérieur au seuil",
    },
    ProbeMetric {
        id: "wapt_stale_inventory",
        label: "Inventaires WAPT en retard",
        source: "wapt",
        uses_days: true,
        hint: "Inventaire WAPT chargé · écart contact / inventaire au-delà du seuil",
    },
    ProbeMetric {
        id: "wapt_agent_drift",
        label: "Versions d’agent WAPT divergentes",
        source: "wapt",
        uses_days: false,
        hint: "Inventaire WAPT chargé · version différente de la plus fréquente",
    },
    ProbeMetric {
        id: "wapt_missing_fields",
        label: "Fiches WAPT incomplètes",
        source: "wapt",
        uses_days: false,
        hint: "Inventaire WAPT chargé · nom, UUID, version, état ou contact absent",
    },
    ProbeMetric {
        id: "ad_copy_locked",
        label: "Comptes verrouillés (copie AD)",
        source: "ad_copy",
        uses_days: false,
        hint: "Dernière copie hors connexion AD · utilisateurs verrouillés",
    },
    ProbeMetric {
        id: "ad_copy_disabled",
        label: "Comptes désactivés (copie AD)",
        source: "ad_copy",
        uses_days: false,
        hint: "Dernière copie hors connexion AD · utilisateurs et ordinateurs désactivés",
    },
    ProbeMetric {
        id: "ad_copy_expiring",
        label: "Échéances compte ou mot de passe (copie AD)",
        source: "ad_copy",
        uses_days: false,
        hint: "Dernière copie hors connexion AD · expirés ou sous 14 jours",
    },
    ProbeMetric {
        id: "ad_copy_unlinked",
        label: "Postes AD sans lien WAPT (copie AD + WAPT)",
        source: "ad_copy",
        uses_days: false,
        hint: "Dernière copie AD rapprochée de l’inventaire WAPT chargé",
    },
    ProbeMetric {
        id: "ad_copy_inactive",
        label: "Comptes inactifs (copie AD)",
        source: "ad_copy",
        uses_days: true,
        hint: "Dernière copie hors connexion AD · comptes activés sans connexion depuis le seuil, dates inconnues exclues",
    },
    ProbeMetric {
        id: "ad_copy_never",
        label: "Mots de passe sans expiration (copie AD)",
        source: "ad_copy",
        uses_days: false,
        hint: "Dernière copie hors connexion AD · utilisateurs dont le mot de passe n’expire pas",
    },
];

pub(super) const PROBE_SCOPES: &[(&str, &str)] = &[
    ("all", "Périmètre complet"),
    ("online", "Postes WAPT joignables"),
    ("offline", "Postes WAPT hors ligne"),
    ("site", "Un site métier WAPT"),
];

pub(super) const PROBE_GROUPS: &[(&str, &str, &str)] = &[
    ("none", "Chiffre clé seul", "both"),
    ("status", "Par état WAPT", "wapt"),
    ("reach", "Par joignabilité", "wapt"),
    ("os", "Par système d’exploitation", "wapt"),
    ("agent", "Par version d’agent WAPT", "wapt"),
    ("site", "Par site métier ou AD", "wapt"),
    ("kind", "Par type d’objet AD", "ad_copy"),
    ("state", "Par état de compte AD", "ad_copy"),
];

pub(super) struct ProbePreset {
    pub(super) title: &'static str,
    pub(super) section: &'static str,
    pub(super) metric: &'static str,
    pub(super) scope: &'static str,
    pub(super) group_by: &'static str,
    pub(super) chart: &'static str,
    pub(super) days: u64,
    pub(super) ttl_minutes: u64,
    pub(super) threshold: Option<u64>,
}

pub(super) const PROBE_PRESETS: &[ProbePreset] = &[
    ProbePreset {
        title: "Erreurs WAPT par système",
        section: "Sondes WAPT",
        metric: "wapt_errors",
        scope: "all",
        group_by: "os",
        chart: "bar",
        days: 30,
        ttl_minutes: 60,
        threshold: Some(1),
    },
    ProbePreset {
        title: "Contacts WAPT anciens (> 30 j)",
        section: "Sondes WAPT",
        metric: "wapt_stale_contact",
        scope: "all",
        group_by: "site",
        chart: "bar",
        days: 30,
        ttl_minutes: 120,
        threshold: Some(5),
    },
    ProbePreset {
        title: "Postes AD sans lien WAPT",
        section: "Sondes AD / WAPT",
        metric: "ad_copy_unlinked",
        scope: "all",
        group_by: "state",
        chart: "number",
        days: 30,
        ttl_minutes: 120,
        threshold: Some(1),
    },
    hygiene("Comptes inactifs depuis 90 jours", "ad_copy_inactive", 90),
    hygiene("Échéances proches ou dépassées", "ad_copy_expiring", 30),
    hygiene("Mots de passe sans expiration", "ad_copy_never", 30),
    hygiene("Comptes verrouillés", "ad_copy_locked", 30),
    hygiene("Comptes désactivés", "ad_copy_disabled", 30),
];
const fn hygiene(title: &'static str, metric: &'static str, days: u64) -> ProbePreset {
    ProbePreset {
        title,
        section: "Hygiène de l’annuaire",
        metric,
        scope: "all",
        group_by: "kind",
        chart: "number",
        days,
        ttl_minutes: 1440,
        threshold: Some(1),
    }
}
/// Modèle de sonde qui compte les mêmes comptes qu’une vue d’hygiène.
pub(in crate::domenia) fn preset(metric: &str) -> Option<usize> {
    PROBE_PRESETS.iter().position(|p| p.metric == metric)
}

fn single_line(input: &Value, key: &str, max: usize, required: bool) -> Result<String, String> {
    let s = field(input, key);
    if s.is_empty() {
        if required {
            return Err(format!(
                "Texte manquant ou invalide. Maximum {max} caractères."
            ));
        }
        return Ok(String::new());
    }
    if s.chars().count() > max || s.chars().any(char::is_control) {
        return Err(format!(
            "Texte manquant ou invalide. Maximum {max} caractères."
        ));
    }
    Ok(s.into())
}

fn parse_ttl(input: &Value, default_minutes: u64) -> Result<u64, String> {
    let raw = field(input, "ttl");
    if raw.is_empty() {
        return Ok(default_minutes.clamp(MIN_TTL_MINUTES, MAX_TTL_MINUTES));
    }
    raw.parse::<u64>()
        .ok()
        .filter(|n| (MIN_TTL_MINUTES..=MAX_TTL_MINUTES).contains(n))
        .ok_or_else(|| {
            format!(
                "Durée de validité invalide. Choisissez entre {MIN_TTL_MINUTES} et {MAX_TTL_MINUTES} minutes."
            )
        })
}

fn parse_threshold(input: &Value) -> Result<Option<u64>, String> {
    let raw = field(input, "threshold");
    if raw.is_empty() {
        return Ok(None);
    }
    raw.parse::<u64>()
        .ok()
        .filter(|n| *n <= 10_000_000)
        .map(Some)
        .ok_or_else(|| "Seuil d’alerte invalide (entier entre 0 et 10 000 000).".into())
}

fn parse_days(input: &Value) -> Result<u64, String> {
    let raw = field(input, "days");
    if raw.is_empty() {
        return Ok(30);
    }
    raw.parse::<u64>()
        .ok()
        .filter(|n| (1..=3650).contains(n))
        .ok_or_else(|| "Seuil en jours invalide (entre 1 et 3 650 jours).".into())
}

fn ad_metric_info(code: &str) -> Option<(&'static str, &'static str, &'static str)> {
    AD_WIDGET_METRICS.iter().find(|m| m.0 == code).copied()
}

fn chart_label(code: &str) -> Option<&'static str> {
    WIDGET_CHARTS.iter().find(|c| c.0 == code).map(|c| c.1)
}

fn probe_metric_info(code: &str) -> Option<&'static ProbeMetric> {
    PROBE_METRICS.iter().find(|m| m.id == code)
}

fn probe_scope_label(code: &str) -> Option<&'static str> {
    PROBE_SCOPES.iter().find(|s| s.0 == code).map(|s| s.1)
}

fn probe_group_info(code: &str) -> Option<(&'static str, &'static str, &'static str)> {
    PROBE_GROUPS.iter().find(|g| g.0 == code).copied()
}

fn kind_label(code: &str) -> &'static str {
    match code {
        "user" => "Utilisateurs",
        "computer" => "Ordinateurs",
        "group" => "Groupes",
        _ => "Tous les objets",
    }
}

fn duration_label(secs: i64) -> String {
    let s = secs.max(0);
    if s < 60 {
        "moins d’une minute".into()
    } else if s < 3600 {
        format!("{} min", s / 60)
    } else if s < 86_400 {
        format!("{} h {:02} min", s / 3600, (s % 3600) / 60)
    } else {
        format!("{} j {} h", s / 86_400, (s % 86_400) / 3600)
    }
}

fn freshness(expires_at: i64, current: i64) -> (bool, String) {
    if current >= expires_at {
        (
            true,
            format!("Expiré depuis {}", duration_label(current - expires_at)),
        )
    } else {
        (
            false,
            format!(
                "Valide · expire dans {}",
                duration_label(expires_at - current)
            ),
        )
    }
}

fn is_expired(reading: &Value, current: i64) -> bool {
    reading["expiresAt"]
        .as_i64()
        .is_none_or(|exp| current >= exp)
}

fn threshold_hit(item: &Value, value: Option<u64>) -> bool {
    value
        .zip(item["threshold"].as_u64())
        .is_some_and(|(v, th)| v >= th)
}

fn parse_calendar_date(s: &str) -> Option<Date> {
    let s = s.trim().split(['T', ' ']).next()?;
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

fn clean_host_text<'a>(host: &'a Value, key: &str) -> &'a str {
    let s = field(host, key);
    if s.len() > 256
        || s.chars().any(char::is_control)
        || matches!(s, "" | "?" | "—" | "-" | "–" | "N/A" | "n/a")
        || matches!(
            s.to_lowercase().as_str(),
            "non renseigné" | "non renseignée" | "inconnu" | "unknown"
        )
    {
        ""
    } else {
        s
    }
}

fn safe_bucket_label(raw: &str, fallback: &str) -> String {
    let clean = raw
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect::<String>();
    if clean.is_empty() {
        fallback.into()
    } else {
        clean
    }
}

fn bucket_rows(counts: BTreeMap<String, u64>, max_entries: usize) -> Vec<Value> {
    let mut entries: Vec<(String, u64)> = counts.into_iter().collect();
    entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    if entries.len() > max_entries {
        let rest_count = entries.len() - max_entries;
        let rest_sum: u64 = entries.drain(max_entries..).map(|(_, v)| v).sum();
        entries.push((format!("Autres ({rest_count})"), rest_sum));
    }
    entries
        .into_iter()
        .map(|(label, value)| json!({"label": label, "value": value}))
        .collect()
}

fn alert_flags(row: &Value) -> [bool; 6] {
    let user = row["kind"] == "user";
    [
        user && row["locked"] == true,
        matches!(field(row, "kind"), "user" | "computer") && row["enabled"] == false,
        user && row["accountExpiry"] == "expired",
        user && (row["pwdExpired"] == true || row["pwdExpiry"] == "expired"),
        user && (row["accountExpiry"] == "soon" || row["pwdExpiry"] == "soon"),
        user && row["mustChange"] == true,
    ]
}

fn expiry_bucket(state: &str) -> usize {
    match state {
        "expired" => 0,
        "soon" => 1,
        "future" => 2,
        "never" => 3,
        _ => 4,
    }
}

fn lines<const N: usize>(labels: [&'static str; N], counts: [u64; N]) -> Vec<Value> {
    labels
        .into_iter()
        .zip(counts)
        .map(|(label, value)| json!({"label": label, "value": value}))
        .collect()
}

// Calcule exclusivement des effectifs anonymes (étiquettes fermées + entiers).
// Aucun nom, compte, DN, GUID, SID ou message brut ne quitte cette fonction.
pub(in crate::domenia) fn compute_ad_aggregate(
    found: &[Value],
    metric: &str,
    index: &Index,
) -> (u64, Vec<Value>) {
    let mut kinds = [0u64; 3];
    let mut alerts = [0u64; 6];
    let mut alert_objects = 0u64;
    let mut lock = [0u64; 3];
    let mut state = [0u64; 3];
    let mut acct_exp = [0u64; 5];
    let mut pwd_exp = [0u64; 5];
    let mut activity = [0u64; 4];
    let mut wapt = [0u64; 3]; // 0=Rapprochés, 1=Sans lien WAPT, 2=À vérifier

    let bucket = |flag: &Value| match flag.as_bool() {
        Some(true) => 0,
        Some(false) => 1,
        None => 2,
    };

    for row in found {
        let flags = alert_flags(row);
        if flags.iter().any(|&f| f) {
            alert_objects += 1;
        }
        for (dst, present) in alerts.iter_mut().zip(flags) {
            *dst += u64::from(present);
        }
        match field(row, "kind") {
            "user" => {
                kinds[0] += 1;
                lock[bucket(&row["locked"])] += 1;
                acct_exp[expiry_bucket(field(row, "accountExpiry"))] += 1;
                let pwd = if row["pwdExpired"] == true {
                    0
                } else if row["pwdNever"] == true {
                    3
                } else {
                    expiry_bucket(field(row, "pwdExpiry"))
                };
                pwd_exp[pwd] += 1;
            }
            "computer" => {
                kinds[1] += 1;
                let link = index.link(row);
                if link.ambiguous || link.mismatch {
                    wapt[2] += 1;
                } else if !link.indices.is_empty() {
                    wapt[0] += 1;
                } else {
                    wapt[1] += 1;
                }
            }
            "group" => {
                kinds[2] += 1;
                continue;
            }
            _ => continue,
        }
        state[bucket(&row["enabled"])] += 1;
        let age = match row["lastLogonDays"].as_u64() {
            Some(0..=29) => 0,
            Some(30..=89) => 1,
            Some(_) => 2,
            None => 3,
        };
        activity[age] += 1;
    }

    let dates = [
        "Expiré",
        "Sous 14 jours",
        "Plus tard",
        "Sans échéance",
        "Inconnu",
    ];
    match metric {
        "alerts" => (alert_objects, lines(AD_ALERT_LABELS, alerts)),
        "locked" => (
            lock[0],
            lines(["Verrouillés", "Non verrouillés", "Inconnu"], lock),
        ),
        "disabled" => (state[1], lines(["Activés", "Désactivés", "Inconnu"], state)),
        "accountExpiry" => (acct_exp[0] + acct_exp[1], lines(dates, acct_exp)),
        "passwordExpiry" => (pwd_exp[0] + pwd_exp[1], lines(dates, pwd_exp)),
        "activity" => (
            activity[2],
            lines(
                [
                    "Moins de 30 jours",
                    "30 à 89 jours",
                    "90 jours ou plus",
                    "Date inconnue",
                ],
                activity,
            ),
        ),
        "waptLink" => (
            wapt[1],
            lines(["Rapprochés WAPT", "Sans lien WAPT", "À vérifier"], wapt),
        ),
        _ => (
            found.len() as u64,
            lines(["Utilisateurs", "Ordinateurs", "Groupes"], kinds),
        ),
    }
}

fn ad_scope_anonymous(w: &Value) -> String {
    let base = if field(w, "base").is_empty() {
        "Racine du profil"
    } else {
        "Unité ciblée"
    };
    let rec = if w["recursive"] == true {
        "Sous-unités incluses"
    } else {
        "Unité seule"
    };
    format!("{base} · {rec} · {}", kind_label(field(w, "kind")))
}

fn probe_scope_summary(p: &Value) -> String {
    let scope = field(p, "scope");
    let base = if scope == "site" {
        format!("Site {}", field(p, "siteFilter"))
    } else {
        probe_scope_label(scope)
            .unwrap_or("Périmètre complet")
            .to_owned()
    };
    if probe_metric_info(field(p, "metric")).is_some_and(|m| m.uses_days) {
        let days = p["days"].as_u64().unwrap_or(30);
        format!("{base} · seuil > {days} j")
    } else {
        base
    }
}

// ============================================================================
// Actions de supervision AD (widgets actualisables sur filtres sauvegardés)
// ============================================================================

// La composition portable peut être chargée sous un autre profil. Une nouvelle
// mesure locale ne doit jamais prendre la place d’un ancien indicateur.
fn metric_id(prefix: &str) -> Result<String, String> {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
    use ring::rand::{SecureRandom, SystemRandom};
    let mut random = [0u8; 16];
    SystemRandom::new().fill(&mut random).map_err(|_| INVALID)?;
    Ok(format!("{prefix}-{}", URL_SAFE_NO_PAD.encode(random)))
}

impl State {
    pub(super) fn supervision_action(
        &mut self,
        doc: &mut Value,
        input: &Value,
        prior: Pending,
        read: &mut Read,
        index: &Index,
    ) -> Result<(bool, String, Pending), String> {
        let op = field(input, "op");
        let mut pending = None;
        let mut message = String::new();
        let mut modified = false;
        match op {
            "deskWidgetCreate" => {
                if list(doc, "adWidgets").len() >= MAX_WIDGETS {
                    return Err(format!(
                        "Limite de {MAX_WIDGETS} widgets AD atteinte. Retirez un widget avant d’en créer un nouveau."
                    ));
                }
                let tpl_idx = field(input, "template").parse::<usize>().map_err(|_| {
                    "Choisissez un filtre LDAP enregistré dans la bibliothèque.".to_string()
                })?;
                let tpl = list(doc, "templates").get(tpl_idx).ok_or(
                    "Filtre LDAP introuvable. Enregistrez d’abord un filtre dans Filtres LDAP.",
                )?;
                let ldap = validate_ldap_filter(field(tpl, "ldap"))?;
                let tpl_name = field(tpl, "name").to_owned();
                let tpl_version = tpl["v"].as_u64().unwrap_or(1);

                let (base, base_label) = match field(input, "scope") {
                    "" | "root" => (String::new(), "Racine du profil".to_owned()),
                    "branch" => {
                        let b = self.live_branch(self.branch)?;
                        if self.branch == 0 || b.dn.is_empty() {
                            (String::new(), "Racine du profil".to_owned())
                        } else {
                            if !branch_in_scope(&b.dn) {
                                return Err("Cette unité est hors du périmètre configuré.".into());
                            }
                            (b.dn.clone(), b.name.clone())
                        }
                    }
                    _ => return Err("Périmètre AD invalide.".into()),
                };

                let kind = field(input, "kind");
                if !matches!(kind, "all" | "user" | "computer" | "group") {
                    return Err("Type d’objet AD invalide.".into());
                }
                let recursive = field(input, "recursive") == "1";

                let metric = ad_metric_info(field(input, "metric"))
                    .ok_or("Métrique de supervision AD invalide.")?;
                let chart = field(input, "chart");
                let chart_name = chart_label(chart).ok_or("Représentation invalide.")?;
                let default_ttl = limit(&doc["policy"], "widgetMinutes", 60);
                let ttl_minutes = parse_ttl(input, default_ttl)?;
                let threshold = parse_threshold(input)?;

                let raw_title = single_line(input, "title", 64, false)?;
                let title = if raw_title.is_empty() {
                    format!("{tpl_name} · {}", metric.1)
                        .chars()
                        .take(64)
                        .collect::<String>()
                } else {
                    raw_title
                };
                if list(doc, "adWidgets")
                    .iter()
                    .any(|w| fold(field(w, "title")) == fold(&title))
                {
                    return Err("Un widget AD porte déjà ce titre.".into());
                }
                let raw_section = single_line(input, "section", 40, false)?;
                let section = if raw_section.is_empty() {
                    "Supervision AD".to_owned()
                } else {
                    raw_section
                };

                let threshold_text = threshold
                    .map(|n| format!("≥ {n}"))
                    .unwrap_or_else(|| "sans alerte".into());
                let scope_text = if base.is_empty() {
                    "Racine du profil".to_owned()
                } else {
                    format!("{base_label} ({base})")
                };
                let preview = format!(
                    "Widget AD · {title}\nSection · {section}\nFiltre lié · {tpl_name} (v{tpl_version}) · {ldap}\nPérimètre · {scope_text} · {} · {}\nIndicateur · {} ({chart_name})\nValidité · {ttl_minutes} min · Seuil · {threshold_text}\nAucune lecture AD n’est lancée avant votre clic sur Actualiser. Seuls des effectifs anonymes sont conservés.",
                    kind_label(kind),
                    if recursive {
                        "Sous-unités incluses"
                    } else {
                        "Unité seule"
                    },
                    metric.1
                );
                let item = json!({
                    "title": title,
                    "section": section,
                    "template": tpl_name,
                    "templateVersion": tpl_version,
                    "ldap": ldap,
                    "base": base,
                    "baseLabel": base_label,
                    "kind": kind,
                    "recursive": recursive,
                    "metric": metric.0,
                    "chart": chart,
                    "ttlMinutes": ttl_minutes,
                    "threshold": threshold,
                    "createdAt": now(),
                    "reading": null,
                    "history": []
                });
                pending = Some(("deskWidgetApply", json!({"item": item, "preview": preview})));
            }
            "deskWidgetApply" => {
                let mut data = consume(prior, op)?;
                if list(doc, "adWidgets").len() >= MAX_WIDGETS {
                    return Err(format!("Limite de {MAX_WIDGETS} widgets AD atteinte."));
                }
                let mut item = data["item"].take();
                item["id"] = json!(metric_id("adw")?);
                if doc["adWidgets"].is_null() {
                    doc["adWidgets"] = json!([]);
                }
                doc["adWidgets"].as_array_mut().ok_or(INVALID)?.push(item);
                modified = true;
                message =
                    "Widget AD enregistré. Cliquez sur Actualiser pour lancer sa lecture.".into();
            }
            "deskWidgetRefresh" => {
                let idx = key(input)?;
                let target = list(doc, "adWidgets").get(idx).ok_or(STALE)?.clone();
                let (reading, point, measure) = refresh_single_widget(&target, read, index)?;
                prepend(doc, "measurements", measure, 500)?;
                let widgets = doc["adWidgets"].as_array_mut().ok_or(STALE)?;
                let w = widgets.get_mut(idx).ok_or(STALE)?;
                apply_widget_reading(w, reading, point)?;
                modified = true;
                message =
                    "Widget AD actualisé. Seuls les agrégats sans identifiant sont conservés."
                        .into();
            }
            "deskWidgetRefreshAll" => {
                let current = now();
                let due: Vec<usize> = list(doc, "adWidgets")
                    .iter()
                    .enumerate()
                    .filter(|(_, w)| w["reading"].is_null() || is_expired(&w["reading"], current))
                    .map(|(i, _)| i)
                    .collect();
                if due.is_empty() {
                    message = "Tous les widgets AD sont encore dans leur durée de validité.".into();
                } else {
                    let batch = campaign::cadence::bulk(
                        &doc["policy"],
                        true,
                        OffsetDateTime::now_utc().hour() as u64,
                    )?;
                    let mut refreshed = 0usize;
                    let mut stopped = false;
                    for &idx in due.iter().take(batch) {
                        let target = list(doc, "adWidgets").get(idx).ok_or(STALE)?.clone();
                        let started = std::time::Instant::now();
                        match refresh_single_widget(&target, read, index) {
                            Ok((reading, point, mut measure)) => {
                                measure["operation"] = json!("deskWidgetRefreshAll");
                                prepend(doc, "measurements", measure, 500)?;
                                if let Some(w) =
                                    doc["adWidgets"].as_array_mut().and_then(|v| v.get_mut(idx))
                                {
                                    apply_widget_reading(w, reading, point)?;
                                }
                                refreshed += 1;
                            }
                            Err(_) => {
                                prepend(
                                    doc,
                                    "measurements",
                                    json!({"ms": started.elapsed().as_millis() as u64, "ok": false, "at": now(), "family": "widget","operation":"deskWidgetRefreshAll"}),
                                    500,
                                )?;
                                stopped = true;
                                break;
                            }
                        }
                    }
                    if refreshed == 0 {
                        return Err(
                            "Actualisation interrompue. Vérifiez l’accès à l’annuaire avant de reprendre."
                                .into(),
                        );
                    }
                    modified = true;
                    let remaining_due = due.len().saturating_sub(refreshed);
                    message = if stopped {
                        format!(
                            "{refreshed} widget(s) actualisé(s) avant interruption. {remaining_due} restent à actualiser."
                        )
                    } else if remaining_due > 0 {
                        format!(
                            "{refreshed} widget(s) actualisé(s) (lot de {batch}). {remaining_due} restent expirés."
                        )
                    } else {
                        format!("{refreshed} widget(s) AD actualisé(s).")
                    };
                }
            }
            "deskWidgetDelete" => {
                let idx = key(input)?;
                let w = list(doc, "adWidgets").get(idx).ok_or(STALE)?;
                let title = field(w, "title");
                let hist = list(w, "history").len();
                pending = Some((
                    "deskWidgetDeleteApply",
                    json!({
                        "index": idx,
                        "id": w["id"],
                        "preview": format!(
                            "Retirer le widget AD « {title} » et ses {hist} mesure(s) agrégée(s) ? Le filtre LDAP enregistré dans la bibliothèque est conservé."
                        )
                    }),
                ));
            }
            "deskWidgetDeleteApply" => {
                let item = consume(prior, op)?;
                let id = field(&item, "id");
                let widgets = doc["adWidgets"].as_array_mut().ok_or(STALE)?;
                let pos = widgets
                    .iter()
                    .position(|w| field(w, "id") == id)
                    .ok_or(STALE)?;
                widgets.remove(pos);
                modified = true;
                message = "Widget AD retiré. Le filtre LDAP d’origine est conservé.".into();
            }
            "deskProbeCreate" => {
                let plan = build_probe_plan(doc, input)?;
                pending = Some(("deskProbeApply", plan));
            }
            "deskProbePreset" => {
                let idx = key(input)?;
                let preset = PROBE_PRESETS.get(idx).ok_or(STALE)?;
                let synthetic = json!({
                    "title": preset.title,
                    "section": preset.section,
                    "metric": preset.metric,
                    "scope": preset.scope,
                    "siteFilter": "",
                    "groupBy": preset.group_by,
                    "chart": preset.chart,
                    "days": preset.days.to_string(),
                    "ttl": preset.ttl_minutes.to_string(),
                    "threshold": preset.threshold.map(|n| n.to_string()).unwrap_or_default()
                });
                let plan = build_probe_plan(doc, &synthetic)?;
                pending = Some(("deskProbeApply", plan));
            }
            "deskProbeApply" => {
                let mut data = consume(prior, op)?;
                if list(doc, "probes").len() >= MAX_PROBES {
                    return Err(format!("Limite de {MAX_PROBES} sondes atteinte."));
                }
                let mut item = data["item"].take();
                item["id"] = json!(metric_id("probe")?);
                if doc["probes"].is_null() {
                    doc["probes"] = json!([]);
                }
                doc["probes"].as_array_mut().ok_or(INVALID)?.push(item);
                modified = true;
                message = "Sonde d’inventaire enregistrée. Cliquez sur Relever pour calculer sa mesure en mémoire."
                    .into();
            }
            "deskProbeRun" => {
                let idx = key(input)?;
                let target = list(doc, "probes").get(idx).ok_or(STALE)?.clone();
                let (latest, point) = measured_probe(&target, doc, index, "deskProbeRun")?;
                let probes = doc["probes"].as_array_mut().ok_or(STALE)?;
                let p = probes.get_mut(idx).ok_or(STALE)?;
                apply_probe_reading(p, latest, point)?;
                modified = true;
                message =
                    "Sonde relevée à partir de l’inventaire en mémoire, sans appel réseau.".into();
            }
            "deskProbeRunAll" => {
                let count = list(doc, "probes").len();
                if count == 0 {
                    return Err("Aucune sonde configurée.".into());
                }
                let expired = match field(input, "key") {
                    "" => false,
                    "due" => true,
                    _ => return Err(STALE.into()),
                };
                let current = now();
                let mut targets: Vec<_> = list(doc, "probes")
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| !expired || is_expired(&p["latest"], current))
                    .map(|(i, _)| i)
                    .collect();
                if targets.is_empty() {
                    return Ok((false, "Toutes les sondes sont encore valides.".into(), None));
                }
                let mut deferred = 0;
                if expired {
                    let batch = campaign::cadence::bulk(
                        &doc["policy"],
                        false,
                        OffsetDateTime::now_utc().hour() as u64,
                    )?;
                    // Éviter qu’une source indisponible monopolise le premier lot.
                    targets.sort_by_key(|i| {
                        let probe = &doc["probes"][*i];
                        let missing = if field(probe, "source") == "wapt" {
                            index.hosts.is_empty()
                        } else {
                            list(&doc["snapshots"][0], "rows").is_empty()
                                || field(probe, "metric") == "ad_copy_unlinked"
                                    && index.hosts.is_empty()
                        };
                        (missing, probe["latest"]["at"].as_i64().unwrap_or_default())
                    });
                    deferred = targets.len().saturating_sub(batch);
                    targets.truncate(batch);
                }
                let mut done = 0usize;
                let mut skipped = 0usize;
                for idx in targets {
                    let target = list(doc, "probes")[idx].clone();
                    let operation = if expired {
                        "probeDue"
                    } else {
                        "deskProbeRunAll"
                    };
                    match measured_probe(&target, doc, index, operation) {
                        Ok((latest, point)) => {
                            apply_probe_reading(&mut doc["probes"][idx], latest, point)?;
                            done += 1;
                        }
                        Err(_) => skipped += 1,
                    }
                }
                if done == 0 {
                    return Err("Aucune sonde n’a pu être relevée. Chargez le parc WAPT ou enregistrez une copie AD locale.".into());
                }
                modified = true;
                message=format!("{done} sonde(s) relevée(s) en mémoire · {skipped} sans source disponible · {deferred} à reprendre au prochain lot.");
            }
            "deskProbeDelete" => {
                let idx = key(input)?;
                let p = list(doc, "probes").get(idx).ok_or(STALE)?;
                let title = field(p, "title");
                let hist = list(p, "history").len();
                pending = Some((
                    "deskProbeDeleteApply",
                    json!({
                        "id": p["id"],
                        "preview": format!(
                            "Retirer la sonde « {title} » et ses {hist} point(s) d’historique ?"
                        )
                    }),
                ));
            }
            "deskProbeDeleteApply" => {
                let item = consume(prior, op)?;
                let id = field(&item, "id");
                let probes = doc["probes"].as_array_mut().ok_or(STALE)?;
                let pos = probes
                    .iter()
                    .position(|p| field(p, "id") == id)
                    .ok_or(STALE)?;
                probes.remove(pos);
                modified = true;
                message = "Sonde retirée.".into();
            }
            _ => return Err(STALE.into()),
        }
        Ok((modified, message, pending))
    }

    pub(super) fn widget_open(&mut self, doc: &Value, input: &Value) -> Data {
        let w = list(doc, "adWidgets").get(key(input)?).ok_or(STALE)?;
        let ldap = validate_ldap_filter(field(w, "ldap"))?;
        let kind = field(w, "kind");
        let kind = if matches!(kind, "all" | "user" | "computer" | "group") {
            kind
        } else {
            "all"
        };
        let recursive = w["recursive"] == true;
        let base = field(w, "base");
        if base.is_empty() {
            if self.branch != 0 {
                self.branch = 0;
                self.position = None;
            }
        } else if let Some(pos) = self
            .branches
            .iter()
            .position(|b| b.live && b.dn.eq_ignore_ascii_case(base))
        {
            if self.branch != pos {
                self.branch = pos;
                self.position = None;
            }
            self.reveal(pos);
        }
        self.directory_form = json!({
            "ldap": ldap,
            "kind": kind,
            "recursive": recursive
        });
        self.tab = "search";
        self.close();
        Ok(
            json!({"message": "Filtre du widget chargé. Vérifiez l’unité et le type avant la lecture."}),
        )
    }
}

fn refresh_single_widget(
    w: &Value,
    read: &mut Read,
    index: &Index,
) -> Result<(Value, Value, Value), String> {
    let ldap = validate_ldap_filter(field(w, "ldap"))?;
    let base = field(w, "base");
    if !base.is_empty() && !branch_in_scope(base) {
        return Err("Le périmètre AD de ce widget est hors du périmètre actif.".into());
    }
    let kind = field(w, "kind");
    if !matches!(kind, "all" | "user" | "computer" | "group") {
        return Err(INVALID.into());
    }
    let recursive = w["recursive"] == true;
    let metric = field(w, "metric");
    if ad_metric_info(metric).is_none() {
        return Err(INVALID.into());
    }
    let ttl_minutes = w["ttlMinutes"]
        .as_u64()
        .unwrap_or(60)
        .clamp(MIN_TTL_MINUTES, MAX_TTL_MINUTES);

    let req = json!({
        "action": "DirectoryBrowse",
        "op": "list",
        "base": base,
        "kind": kind,
        "recursive": recursive,
        "ldap": ldap
    });
    let timer = std::time::Instant::now();
    let data = read(&req)?;
    let duration = timer.elapsed().as_millis() as u64;
    let (found, warning) = rows(data, "list", base)?;
    let (value, agg_rows) = compute_ad_aggregate(&found, metric, index);
    let ts = now();
    let expires_at = ts.saturating_add((ttl_minutes as i64).saturating_mul(60));
    let partial = !warning.is_empty();
    let reading = json!({
        "at": ts,
        "expiresAt": expires_at,
        "durationMs": duration,
        "partial": partial,
        "total": found.len(),
        "value": value,
        "rows": agg_rows
    });
    let point = json!({
        "at": ts,
        "value": value,
        "total": found.len(),
        "partial": partial
    });
    let measure = json!({
        "ms": duration,
        "ok": true,
        "at": ts,
        "family": "widget",
        "operation":"deskWidgetRefresh",
        "partial": partial
    });
    Ok((reading, point, measure))
}

fn apply_widget_reading(w: &mut Value, reading: Value, point: Value) -> Result<(), String> {
    w["reading"] = reading;
    if w["history"].is_null() {
        w["history"] = json!([]);
    }
    let hist = w["history"].as_array_mut().ok_or(INVALID)?;
    hist.push(point);
    if hist.len() > MAX_WIDGET_HISTORY {
        let excess = hist.len() - MAX_WIDGET_HISTORY;
        hist.drain(..excess);
    }
    Ok(())
}

// ============================================================================
// Sondes personnalisées réutilisables (lectures d’inventaire existantes uniquement)
// ============================================================================

fn build_probe_plan(doc: &Value, input: &Value) -> Data {
    if list(doc, "probes").len() >= MAX_PROBES {
        return Err(format!(
            "Limite de {MAX_PROBES} sondes atteinte. Retirez une sonde avant d’en créer une nouvelle."
        ));
    }
    let metric = probe_metric_info(field(input, "metric"))
        .ok_or("Métrique absente de la liste fermée autorisée.")?;
    let scope = field(input, "scope");
    let scope = if scope.is_empty() { "all" } else { scope };
    let scope_name = probe_scope_label(scope).ok_or("Périmètre de sonde invalide.")?;
    if metric.source != "wapt" && scope != "all" {
        return Err(
            "Les filtres WAPT (joignable, hors ligne, site) s’appliquent uniquement aux sondes d’inventaire WAPT."
                .into(),
        );
    }
    let site_filter = if scope == "site" {
        let s = single_line(input, "siteFilter", 24, true)?;
        if !s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        {
            return Err(
                "Code de site invalide (lettres, chiffres, tiret ou souligné uniquement).".into(),
            );
        }
        s.to_ascii_uppercase()
    } else {
        String::new()
    };

    let group_code = field(input, "groupBy");
    let group_code = if group_code.is_empty() {
        "none"
    } else {
        group_code
    };
    let (_, group_label, group_compat) =
        probe_group_info(group_code).ok_or("Regroupement non autorisé.")?;
    if group_compat != "both" && group_compat != metric.source {
        return Err("Ce regroupement ne correspond pas à la source de la métrique choisie.".into());
    }

    let chart = field(input, "chart");
    let chart = if chart.is_empty() { "bar" } else { chart };
    let chart_name = chart_label(chart).ok_or("Représentation invalide.")?;
    let days = parse_days(input)?;
    let default_ttl = limit(&doc["policy"], "probeMinutes", 60);
    let ttl_minutes = parse_ttl(input, default_ttl)?;
    let threshold = parse_threshold(input)?;

    let raw_title = single_line(input, "title", 64, false)?;
    let title = if raw_title.is_empty() {
        metric.label.to_owned()
    } else {
        raw_title
    };
    if list(doc, "probes")
        .iter()
        .any(|p| fold(field(p, "title")) == fold(&title))
    {
        return Err("Une sonde porte déjà ce titre.".into());
    }
    let raw_section = single_line(input, "section", 40, false)?;
    let section = if raw_section.is_empty() {
        "Sondes d’inventaire".to_owned()
    } else {
        raw_section
    };

    let source_label = if metric.source == "wapt" {
        "Inventaire WAPT déjà chargé en mémoire"
    } else {
        "Dernière copie locale hors connexion AD (et inventaire WAPT chargé)"
    };
    let scope_desc = if scope == "site" {
        format!("{scope_name} ({site_filter})")
    } else {
        scope_name.to_owned()
    };
    let days_line = if metric.uses_days {
        format!(" · Seuil ancienneté · {days} j")
    } else {
        String::new()
    };
    let threshold_text = threshold
        .map(|n| format!("≥ {n}"))
        .unwrap_or_else(|| "sans alerte".into());
    let preview = format!(
        "Sonde · {title}\nSection · {section}\nSource · {source_label}\nMétrique (liste fermée) · {}\nPérimètre · {scope_desc}{days_line}\nRegroupement · {group_label} ({chart_name})\nValidité · {ttl_minutes} min · Historique borné · {MAX_PROBE_HISTORY} relevés · Seuil · {threshold_text}\nÉvaluation exclusivement sur l’inventaire déjà lu, sans balayage réseau ni commande.",
        metric.label
    );

    let item = json!({
        "title": title,
        "section": section,
        "metric": metric.id,
        "source": metric.source,
        "scope": scope,
        "siteFilter": site_filter,
        "groupBy": group_code,
        "chart": chart,
        "days": days,
        "ttlMinutes": ttl_minutes,
        "threshold": threshold,
        "createdAt": now(),
        "latest": null,
        "history": []
    });
    Ok(json!({"item": item, "preview": preview}))
}

fn measured_probe(
    target: &Value,
    doc: &mut Value,
    index: &Index,
    operation: &str,
) -> Result<(Value, Value), String> {
    let start = std::time::Instant::now();
    let result = evaluate_probe(target, doc, index);
    let elapsed = start.elapsed().as_millis() as u64;
    let partial = result
        .as_ref()
        .is_ok_and(|(latest, _)| latest["partial"] == true);
    prepend(
        doc,
        "measurements",
        json!({"ms":elapsed,"at":now(),"ok":result.is_ok(),"partial":partial,"family":"probe","operation":operation}),
        500,
    )?;
    result
}

fn evaluate_probe(probe: &Value, doc: &Value, index: &Index) -> Result<(Value, Value), String> {
    let metric = probe_metric_info(field(probe, "metric")).ok_or(INVALID)?;
    let scope = field(probe, "scope");
    let site_filter = field(probe, "siteFilter");
    let group_by = field(probe, "groupBy");
    let days = probe["days"].as_u64().unwrap_or(30).clamp(1, 3650) as i64;
    let ttl_minutes = probe["ttlMinutes"]
        .as_u64()
        .unwrap_or(60)
        .clamp(MIN_TTL_MINUTES, MAX_TTL_MINUTES);

    let (value, total, partial, rows) = if metric.source == "wapt" {
        if index.hosts.is_empty() {
            return Err("Chargez le parc WAPT dans Postes avant de relever cette sonde.".into());
        }
        evaluate_wapt_probe(index.hosts, metric.id, scope, site_filter, group_by, days)
    } else {
        let snaps = list(doc, "snapshots");
        let snap = snaps
            .first()
            .filter(|s| !list(s, "rows").is_empty())
            .ok_or("Enregistrez une copie hors connexion dans Explorateur AD avant de relever cette sonde.")?;
        if metric.id == "ad_copy_unlinked" && index.hosts.is_empty() {
            return Err(
                "Chargez le parc WAPT dans Postes pour rapprocher la copie AD locale.".into(),
            );
        }
        evaluate_ad_copy_probe(snap, metric.id, group_by, index, days as u64)
    };

    let ts = now();
    let expires_at = ts.saturating_add((ttl_minutes as i64).saturating_mul(60));
    let latest = json!({
        "at": ts,
        "expiresAt": expires_at,
        "value": value,
        "total": total,
        "partial": partial,
        "rows": rows
    });
    let point = json!({
        "at": ts,
        "value": value,
        "total": total,
        "partial": partial
    });
    Ok((latest, point))
}

fn evaluate_wapt_probe(
    hosts: &[Value],
    metric_id: &str,
    scope: &str,
    site_filter: &str,
    group_by: &str,
    days: i64,
) -> (u64, u64, bool, Vec<Value>) {
    let scoped: Vec<&Value> = hosts
        .iter()
        .filter(|h| match scope {
            "online" => reach(&h["reachable"]) == "Joignable",
            "offline" => reach(&h["reachable"]) == "Hors ligne",
            "site" => {
                let b = clean_host_text(h, "businessSite");
                let s = clean_host_text(h, "site");
                (!b.is_empty() && b.eq_ignore_ascii_case(site_filter))
                    || (!s.is_empty() && s.eq_ignore_ascii_case(site_filter))
            }
            _ => true,
        })
        .collect();

    let dominant_version = if metric_id == "wapt_agent_drift" {
        let mut counts = BTreeMap::<String, usize>::new();
        for h in &scoped {
            let v = clean_host_text(h, "version");
            if !v.is_empty() {
                *counts.entry(v.to_owned()).or_insert(0) += 1;
            }
        }
        let max = counts.values().max().copied().unwrap_or_default();
        let mut top = counts.into_iter().filter(|(_, n)| *n == max);
        top.next().filter(|_| top.next().is_none()).map(|(v, _)| v)
    } else {
        None
    };

    let today = OffsetDateTime::now_utc().date();
    let mut hits = 0u64;
    let mut buckets = BTreeMap::<String, u64>::new();

    for h in &scoped {
        let st = wapt_state(&h["status"], false);
        let au = wapt_state(&h["audit"], true);
        let net = reach(&h["reachable"]);
        let contact = parse_calendar_date(clean_host_text(h, "contact"));
        let inventory = parse_calendar_date(clean_host_text(h, "inventory"));
        let ver = clean_host_text(h, "version");
        let matched = match metric_id {
            "wapt_errors" => st == "Erreur",
            "wapt_upgrades" => st == UPGRADE,
            "wapt_audit_errors" => au == "Erreur",
            "wapt_offline" => net == "Hors ligne",
            "wapt_stale_contact" => contact.is_some_and(|d| (today - d).whole_days() > days),
            "wapt_stale_inventory" => contact
                .zip(inventory)
                .is_some_and(|(c, d)| (c - d).whole_days() > days),
            "wapt_agent_drift" => dominant_version
                .as_deref()
                .is_some_and(|refv| !ver.is_empty() && !ver.eq_ignore_ascii_case(refv)),
            "wapt_missing_fields" => {
                clean_host_text(h, "name").is_empty()
                    || clean_host_text(h, "uuid").is_empty()
                    || ver.is_empty()
                    || st.is_empty()
                    || contact.is_none()
            }
            _ => false,
        };
        if !matched {
            continue;
        }
        hits += 1;
        if group_by != "none" {
            let label = match group_by {
                "status" => safe_bucket_label(&st, "Non renseigné"),
                "reach" => safe_bucket_label(net, "Inconnu"),
                "os" => safe_bucket_label(clean_host_text(h, "os"), "Système non renseigné"),
                "agent" => safe_bucket_label(ver, "Version inconnue"),
                "site" => {
                    let s = clean_host_text(h, "businessSite");
                    let s = if s.is_empty() {
                        clean_host_text(h, "site")
                    } else {
                        s
                    };
                    safe_bucket_label(s, "Sans site")
                }
                _ => "Autres".into(),
            };
            *buckets.entry(label).or_insert(0) += 1;
        }
    }

    let rows = if group_by == "none" {
        Vec::new()
    } else {
        bucket_rows(buckets, 12)
    };
    (hits, scoped.len() as u64, false, rows)
}

fn evaluate_ad_copy_probe(
    snap: &Value,
    metric_id: &str,
    group_by: &str,
    index: &Index,
    days: u64,
) -> (u64, u64, bool, Vec<Value>) {
    use crate::domenia::hygiene::{verdict, Verdict};
    let rows = list(snap, "rows");
    let mut partial = snap["partial"] == true;
    let mut hits = 0u64;
    let mut buckets = BTreeMap::<String, u64>::new();

    for row in rows {
        let k = field(row, "kind");
        let matched = match metric_id {
            "ad_copy_locked" => k == "user" && row["locked"] == true,
            "ad_copy_disabled" => matches!(k, "user" | "computer") && row["enabled"] == false,
            "ad_copy_expiring" => {
                k == "user"
                    && (matches!(field(row, "accountExpiry"), "expired" | "soon")
                        || row["pwdExpired"] == true
                        || matches!(field(row, "pwdExpiry"), "expired" | "soon"))
            }
            "ad_copy_inactive" | "ad_copy_never" => {
                let view = if metric_id == "ad_copy_never" { "never" } else { "inactive" };
                let verdict = verdict(view, row, days);
                partial |= matches!(verdict, Verdict::Unknown);
                matches!(verdict, Verdict::Yes(_))
            }
            "ad_copy_unlinked" => {
                if k != "computer" {
                    false
                } else {
                    let link = index.link(row);
                    link.indices.is_empty() && !link.ambiguous
                }
            }
            _ => false,
        };
        if !matched {
            continue;
        }
        hits += 1;
        if group_by != "none" {
            let label = match group_by {
                "kind" => kind_label(k).to_owned(),
                "state" => {
                    if row["locked"] == true {
                        "Verrouillé".into()
                    } else if row["enabled"] == false {
                        "Désactivé".into()
                    } else if row["pwdExpired"] == true {
                        "Mot de passe expiré".into()
                    } else if row["enabled"] == true {
                        "Activé".into()
                    } else {
                        "État inconnu".into()
                    }
                }
                _ => "Autres".into(),
            };
            *buckets.entry(label).or_insert(0) += 1;
        }
    }

    let grouped = if group_by == "none" {
        Vec::new()
    } else {
        bucket_rows(buckets, 12)
    };
    (hits, rows.len() as u64, partial, grouped)
}

fn apply_probe_reading(probe: &mut Value, latest: Value, point: Value) -> Result<(), String> {
    probe["latest"] = latest;
    if probe["history"].is_null() {
        probe["history"] = json!([]);
    }
    let hist = probe["history"].as_array_mut().ok_or(INVALID)?;
    hist.push(point);
    if hist.len() > MAX_PROBE_HISTORY {
        let excess = hist.len() - MAX_PROBE_HISTORY;
        hist.drain(..excess);
    }
    Ok(())
}

struct ProbeStats {
    latest: Option<u64>,
    total: u64,
    delta: Option<i64>,
    min: Option<u64>,
    max: Option<u64>,
    avg: Option<f64>,
    samples: usize,
}

fn probe_stats(probe: &Value) -> ProbeStats {
    let hist = list(probe, "history");
    let values: Vec<u64> = hist.iter().filter_map(|p| p["value"].as_u64()).collect();
    let latest = probe["latest"]["value"].as_u64();
    let total = probe["latest"]["total"].as_u64().unwrap_or_default();
    let delta = if values.len() >= 2 {
        Some(values[values.len() - 1] as i64 - values[values.len() - 2] as i64)
    } else {
        None
    };
    let min = values.iter().copied().min();
    let max = values.iter().copied().max();
    let avg = if values.is_empty() {
        None
    } else {
        Some(values.iter().sum::<u64>() as f64 / values.len() as f64)
    };
    ProbeStats {
        latest,
        total,
        delta,
        min,
        max,
        avg,
        samples: values.len(),
    }
}

// ============================================================================
// Pont sans identifiants vers Parc -> Supervision et présentations exportables
// ============================================================================

pub(super) fn bridge(doc: &Value) -> Value {
    let ad_widgets: Vec<Value> = list(doc, "adWidgets")
        .iter()
        .map(|w| {
            let r = &w["reading"];
            let hist: Vec<Value> = list(w, "history")
                .iter()
                .filter_map(|p| {
                    Some(json!({
                        "label": formats::at_plain(&p["at"]),
                        "value": p["value"].as_u64()?
                    }))
                })
                .collect();
            json!({
                "id": w["id"],
                "title": w["title"],
                "section": w["section"],
                "type": w["chart"],
                "metric": w["metric"],
                "metricLabel": ad_metric_info(field(w, "metric")).map(|m| m.1).unwrap_or("Supervision AD"),
                "scope": ad_scope_anonymous(w),
                "ttlMinutes": w["ttlMinutes"],
                "threshold": w["threshold"],
                "at": r["at"],
                "expiresAt": r["expiresAt"],
                "partial": r["partial"] == true,
                "total": r["total"],
                "value": r["value"],
                "rows": if r["rows"].is_array() { r["rows"].clone() } else { json!([]) },
                "history": hist
            })
        })
        .collect();

    let probes: Vec<Value> = list(doc, "probes")
        .iter()
        .map(|p| {
            let latest = &p["latest"];
            let st = probe_stats(p);
            let hist: Vec<Value> = list(p, "history")
                .iter()
                .filter_map(|h| {
                    Some(json!({
                        "label": formats::at_plain(&h["at"]),
                        "value": h["value"].as_u64()?
                    }))
                })
                .collect();
            let metric = probe_metric_info(field(p, "metric"));
            let source_label = if metric.is_some_and(|m| m.source == "ad_copy") {
                "Copie AD locale"
            } else {
                "Inventaire WAPT chargé"
            };
            json!({
                "id": p["id"],
                "title": p["title"],
                "section": p["section"],
                "type": p["chart"],
                "metricLabel": metric.map(|m| m.label).unwrap_or("Sonde"),
                "sourceLabel": source_label,
                "scope": probe_scope_summary(p),
                "ttlMinutes": p["ttlMinutes"],
                "threshold": p["threshold"],
                "at": latest["at"],
                "expiresAt": latest["expiresAt"],
                "partial": latest["partial"] == true,
                "total": latest["total"],
                "value": latest["value"],
                "delta": st.delta,
                "min": st.min,
                "max": st.max,
                "samples": st.samples,
                "rows": if latest["rows"].is_array() { latest["rows"].clone() } else { json!([]) },
                "history": hist
            })
        })
        .collect();

    json!({
        "adWidgets": ad_widgets,
        "probes": probes
    })
}

fn pack_slides(section_prefix: &str, ids: &[u64]) -> Vec<Value> {
    let mut slides = Vec::new();
    for (page, chunk) in ids.chunks(4).take(40).enumerate() {
        let coords: &[[u64; 4]] = match chunk.len() {
            1 => &[[0, 0, 100, 100]],
            2 => &[[0, 0, 49, 100], [51, 0, 49, 100]],
            3 => &[[0, 0, 49, 49], [51, 0, 49, 49], [0, 51, 100, 49]],
            _ => &[
                [0, 0, 49, 49],
                [51, 0, 49, 49],
                [0, 51, 49, 49],
                [51, 51, 49, 49],
            ],
        };
        let items: Vec<Value> = chunk
            .iter()
            .zip(coords)
            .map(|(id, [x, y, w, h])| json!({"id": id, "x": x, "y": y, "w": w, "h": h}))
            .collect();
        let title = if page == 0 {
            format!("{section_prefix} · Synthèse")
        } else {
            format!("{section_prefix} · Page {}", page + 1)
        };
        slides.push(json!({"title": title, "items": items}));
    }
    slides
}

pub(super) fn widgets_deck(doc: &Value) -> Data {
    let all = list(doc, "adWidgets");
    let refreshed: Vec<&Value> = all.iter().filter(|w| w["reading"].is_object()).collect();
    if refreshed.is_empty() {
        return Err("Actualisez au moins un widget AD avant d’exporter la présentation.".into());
    }
    let current = now();
    let valid_count = refreshed
        .iter()
        .filter(|w| !is_expired(&w["reading"], current))
        .count();
    let expired_count = refreshed.len() - valid_count;
    let alert_count = refreshed
        .iter()
        .filter(|w| threshold_hit(w, w["reading"]["value"].as_u64()))
        .count();
    let partial_count = refreshed
        .iter()
        .filter(|w| w["reading"]["partial"] == true)
        .count();

    let mut widgets = Vec::new();
    let mut ids = Vec::new();
    widgets.push(json!({
        "id": 1u64,
        "section": "Synthèse",
        "title": "Bilan de supervision AD",
        "caption": "Agrégats issus des filtres AD sauvegardés · sans identifiant ni DN",
        "type": "table",
        "color": "#315AB8",
        "value": refreshed.len(),
        "rows": [
            {"label": "Widgets configurés", "value": all.len()},
            {"label": "Widgets actualisés", "value": refreshed.len()},
            {"label": "Dans la durée de validité", "value": valid_count},
            {"label": "Expirés à actualiser", "value": expired_count},
            {"label": "Seuils d’alerte atteints", "value": alert_count},
            {"label": "Lectures partielles", "value": partial_count}
        ]
    }));
    ids.push(1u64);

    for (i, w) in refreshed.iter().enumerate() {
        let id = (i + 2) as u64;
        let r = &w["reading"];
        let value = r["value"].as_u64().unwrap_or_default();
        let total = r["total"].as_u64().unwrap_or_default();
        let ttl = w["ttlMinutes"].as_u64().unwrap_or(60);
        let expired = is_expired(r, current);
        let alert = threshold_hit(w, Some(value));
        let hist: Vec<Value> = list(w, "history")
            .iter()
            .filter_map(|p| Some(json!({"label": date(&p["at"]), "value": p["value"].as_u64()?})))
            .collect();
        let requested_chart = field(w, "chart");
        let (chart_type, rows, raw) = if requested_chart == "line" && hist.len() >= 2 {
            ("line", hist, true)
        } else if requested_chart == "number" {
            ("number", Vec::new(), false)
        } else {
            let agg = r["rows"].as_array().cloned().unwrap_or_default();
            let chosen = if requested_chart == "line" {
                "bar"
            } else {
                requested_chart
            };
            (chosen, agg, false)
        };
        let mut caption = format!(
            "{} · Validité {} min · {} · {} objets lus",
            ad_scope_anonymous(w),
            ttl,
            if expired { "Expiré" } else { "Valide" },
            total
        );
        if r["partial"] == true {
            caption.push_str(" · Lecture partielle");
        }
        if let Some(th) = w["threshold"].as_u64() {
            let _ = write!(
                caption,
                " · Seuil ≥ {th}{}",
                if alert { " atteint" } else { "" }
            );
        }
        widgets.push(json!({
            "id": id,
            "section": field(w, "section"),
            "title": field(w, "title"),
            "caption": caption,
            "type": chart_type,
            "color": if alert { "#B64C50" } else { "#315AB8" },
            "value": value,
            "rows": rows,
            "raw": raw
        }));
        ids.push(id);
    }

    let mut context = format!(
        "Agrégats sans identifiant issus de {} widget(s) AD actualisé(s). Aucun nom, compte, DN, GUID ou filtre brut n’est exporté.",
        refreshed.len()
    );
    if expired_count > 0 {
        let _ = write!(
            context,
            " Attention : {expired_count} widget(s) ont dépassé leur durée de validité."
        );
    }
    if partial_count > 0 {
        let _ = write!(
            context,
            " {partial_count} lecture(s) partielle(s) : une absence ne prouve aucune suppression."
        );
    }

    Ok(json!({
        "title": "Supervision Active Directory",
        "source": "Widgets AD · Filtres sauvegardés",
        "date": format!("Export du {}", stamp()),
        "context": context,
        "widgets": widgets,
        "slides": pack_slides("Supervision AD", &ids)
    }))
}

pub(super) fn probes_deck(doc: &Value) -> Data {
    let all = list(doc, "probes");
    let measured: Vec<&Value> = all.iter().filter(|p| p["latest"].is_object()).collect();
    if measured.is_empty() {
        return Err("Relevez au moins une sonde avant d’exporter la synthèse.".into());
    }
    let current = now();
    let valid_count = measured
        .iter()
        .filter(|p| !is_expired(&p["latest"], current))
        .count();
    let expired_count = measured.len() - valid_count;
    let alert_count = measured
        .iter()
        .filter(|p| threshold_hit(p, p["latest"]["value"].as_u64()))
        .count();
    let total_points: usize = measured.iter().map(|p| list(p, "history").len()).sum();

    let mut widgets = Vec::new();
    let mut ids = Vec::new();
    let mut next_id = 1u64;
    widgets.push(json!({
        "id": next_id,
        "section": "Synthèse",
        "title": "Bilan des sondes d’inventaire",
        "caption": "Lectures d’inventaire existantes uniquement · sans balayage réseau",
        "type": "table",
        "color": "#087C81",
        "value": measured.len(),
        "rows": [
            {"label": "Sondes configurées", "value": all.len()},
            {"label": "Sondes relevées", "value": measured.len()},
            {"label": "Dans la durée de validité", "value": valid_count},
            {"label": "Expirées à relever", "value": expired_count},
            {"label": "Seuils d’alerte atteints", "value": alert_count},
            {"label": "Mesures conservées (historique borné)", "value": total_points}
        ]
    }));
    ids.push(next_id);
    next_id += 1;

    for p in &measured {
        let latest = &p["latest"];
        let st = probe_stats(p);
        let value = st.latest.unwrap_or_default();
        let ttl = p["ttlMinutes"].as_u64().unwrap_or(60);
        let expired = is_expired(latest, current);
        let alert = threshold_hit(p, Some(value));
        let hist: Vec<Value> = list(p, "history")
            .iter()
            .filter_map(|h| Some(json!({"label": date(&h["at"]), "value": h["value"].as_u64()?})))
            .collect();
        let requested_chart = field(p, "chart");
        let latest_rows = latest["rows"].as_array().cloned().unwrap_or_default();
        let (chart_type, rows, raw) = if requested_chart == "line" && hist.len() >= 2 {
            ("line", hist.clone(), true)
        } else if requested_chart == "number" || latest_rows.is_empty() {
            ("number", Vec::new(), false)
        } else {
            let chosen = if requested_chart == "line" {
                "bar"
            } else {
                requested_chart
            };
            (chosen, latest_rows, false)
        };
        let mut caption = format!(
            "{} · {} / {} · Validité {} min · {}",
            probe_scope_summary(p),
            value,
            st.total,
            ttl,
            if expired { "Expirée" } else { "Valide" }
        );
        if let Some(d) = st.delta {
            let sign = if d > 0 { "+" } else { "" };
            let _ = write!(caption, " · Variation {sign}{d}");
        }
        if let (Some(lo), Some(hi)) = (st.min, st.max) {
            let _ = write!(caption, " · Min {lo} / Max {hi} ({} mesures)", st.samples);
        }
        if latest["partial"] == true {
            caption.push_str(" · Copie partielle");
        }
        widgets.push(json!({
            "id": next_id,
            "section": field(p, "section"),
            "title": field(p, "title"),
            "caption": caption,
            "type": chart_type,
            "color": if alert { "#B64C50" } else { "#087C81" },
            "value": value,
            "rows": rows,
            "raw": raw
        }));
        ids.push(next_id);
        next_id += 1;

        if chart_type != "line" && hist.len() >= 2 {
            let trend_title: String = format!("Évolution · {}", field(p, "title"))
                .chars()
                .take(80)
                .collect();
            widgets.push(json!({
                "id": next_id,
                "section": field(p, "section"),
                "title": trend_title,
                "caption": format!("Historique borné · {} mesures", hist.len()),
                "type": "line",
                "color": if alert { "#B64C50" } else { "#4862B9" },
                "value": value,
                "rows": hist,
                "raw": true
            }));
            ids.push(next_id);
            next_id += 1;
        }
    }

    Ok(json!({
        "title": "Sondes personnalisées d’inventaire",
        "source": "Lectures d’inventaire existantes · liste fermée",
        "date": format!("Export du {}", stamp()),
        "context": format!(
            "Synthèse et historique borné de {} sonde(s) calculée(s) en mémoire locale sans balayage réseau ni commande. Aucun identifiant de poste ou de compte n’est exporté.",
            measured.len()
        ),
        "widgets": widgets,
        "slides": pack_slides("Sondes d’inventaire", &ids)
    }))
}

fn export_deck(format: &str, deck: &Value) -> Data {
    if !matches!(format, "html" | "pdf" | "pptx" | "xlsx" | "csv") {
        return Err("Format d’export inconnu.".into());
    }
    #[cfg(any(windows, test))]
    {
        let bytes = crate::presentation_export::build(format, deck)?;
        let receipt = crate::desktop::export_config(format, &bytes)?;
        Ok(json!({"exportReceipt": receipt}))
    }
    #[cfg(not(any(windows, test)))]
    {
        let _ = deck;
        Err("Export disponible sous Windows.".into())
    }
}

pub(super) fn export_widgets(doc: &Value, input: &Value) -> Data {
    let format = match field(input, "format") {
        "" => "html",
        s => s,
    };
    let deck = widgets_deck(doc)?;
    export_deck(format, &deck)
}

pub(super) fn export_probes(doc: &Value, input: &Value) -> Data {
    let format = match field(input, "format") {
        "" => "html",
        s => s,
    };
    let deck = probes_deck(doc)?;
    export_deck(format, &deck)
}

// ============================================================================
// Rendu HTML (balises et attributs strictement dans la liste blanche studioView)
// ============================================================================

fn render_sparkline(s: &mut String, points: &[Value], color: &str) {
    let vals: Vec<(String, u64)> = points
        .iter()
        .filter_map(|p| Some((formats::at_plain(&p["at"]), p["value"].as_u64()?)))
        .collect();
    if vals.len() < 2 {
        return;
    }
    let max_v = vals.iter().map(|(_, v)| *v).max().unwrap_or(1).max(1) as f64;
    let step = 300.0 / (vals.len() - 1) as f64;
    let mut poly = String::new();
    let mut circles = String::new();
    for (i, (stamp, v)) in vals.iter().enumerate() {
        let x = 10.0 + i as f64 * step;
        let y = 58.0 - (*v as f64 / max_v) * 46.0;
        if i > 0 {
            poly.push(' ');
        }
        let _ = write!(poly, "{x:.1},{y:.1}");
        let _ = write!(
            circles,
            r#"<circle cx="{x:.1}" cy="{y:.1}" r="3" fill="{color}"><title>{} · {v}</title></circle>"#,
            e(stamp)
        );
    }
    let _ = write!(
        s,
        r#"<svg class="ad-spark" viewBox="0 0 320 68" role="img" aria-label="Historique des {} dernières mesures"><polyline points="{poly}" fill="none" stroke="{color}" stroke-width="2.5"></polyline>{circles}</svg>"#,
        vals.len()
    );
}

fn render_rows(s: &mut String, rows: &[Value]) {
    if rows.is_empty() {
        return;
    }
    let max_v = rows
        .iter()
        .filter_map(|r| r["value"].as_u64())
        .max()
        .unwrap_or(1)
        .max(1);
    s.push_str(r#"<div class="ws-scroll"><table class="ad-agg-table"><thead><tr><th>Catégorie</th><th>Effectif</th><th>Part</th></tr></thead><tbody>"#);
    for r in rows {
        let v = r["value"].as_u64().unwrap_or_default();
        let _ = write!(
            s,
            r#"<tr><td>{}</td><td><strong>{v}</strong></td><td><meter min="0" max="{max_v}" value="{v}"></meter></td></tr>"#,
            e(field(r, "label"))
        );
    }
    s.push_str("</tbody></table></div>");
}

pub(super) fn render_supervision(
    s: &mut String,
    d: &Value,
    current_branch_name: &str,
    has_branch: bool,
) {
    let widgets = list(d, "adWidgets");
    let templates = list(d, "templates");
    let current = now();
    let refreshed = widgets.iter().filter(|w| w["reading"].is_object()).count();
    let expired = widgets
        .iter()
        .filter(|w| w["reading"].is_null() || is_expired(&w["reading"], current))
        .count();
    let alerts = widgets
        .iter()
        .filter(|w| threshold_hit(w, w["reading"]["value"].as_u64()))
        .count();

    s.push_str(r#"<h3>Supervision Active Directory · Widgets sur filtres sauvegardés</h3><p>Reliez vos filtres LDAP enregistrés à des widgets actualisables à la demande, avec durée de validité et périmètre explicites. Seuls des agrégats numériques sans identifiant sont conservés et exportés ; les widgets actualisés sont également réutilisables dans <strong>Parc → Supervision</strong> et en présentation 16:9.</p>"#);

    let _ = write!(
        s,
        r#"<div class="ws-grid ad-kpi-strip"><div class="ws-metric"><strong>{} / {MAX_WIDGETS}</strong><span>Widgets AD</span></div><div class="ws-metric"><strong>{refreshed}</strong><span>Actualisés</span></div><div class="ws-metric"><strong>{expired}</strong><span>À actualiser</span></div><div class="ws-metric"><strong>{alerts}</strong><span>Seuils atteints</span></div></div>"#,
        widgets.len()
    );

    if !widgets.is_empty() {
        s.push_str(r#"<div class="actions">"#);
        let refresh_disabled = if expired == 0 { " disabled" } else { "" };
        let _ = write!(
            s,
            r#"<button class="gradient" data-op="deskWidgetRefreshAll"{refresh_disabled}>Actualiser les expirés ({expired})</button>"#
        );
        s.push_str(r#"<button class="outline" type="button" data-view="Supervision">Ouvrir Parc → Supervision</button></div>"#);
        if refreshed > 0 {
            s.push_str(r#"<details class="ad-supervision-export"><summary>Bilan et présentation de la supervision AD</summary><small>Export anonyme multi-diapositives de tous les widgets actualisés. Aucun nom, compte, DN, GUID ou expression LDAP n’est inclus.</small><form class="actions"><label class="field"><span>Format</span><select name="format"><option value="html">HTML autonome</option><option value="pdf">PDF</option><option value="pptx">PowerPoint</option><option value="xlsx">Excel (XLSX)</option><option value="csv">CSV</option></select></label><button type="submit" class="soft" data-op="deskWidgetExport">Exporter la présentation AD</button></form></details>"#);
        }
    }

    if widgets.is_empty() {
        s.push_str(r#"<p class="note">Aucun widget AD configuré. Enregistrez un filtre dans Filtres LDAP puis créez votre premier widget ci-dessous.</p>"#);
    } else {
        s.push_str(r#"<div class="ad-widget-grid">"#);
        for (i, w) in widgets.iter().enumerate() {
            let r = &w["reading"];
            let has_reading = r.is_object();
            let val = r["value"].as_u64();
            let alert = threshold_hit(w, val);
            let (is_exp, fresh_text) = if has_reading {
                freshness(r["expiresAt"].as_i64().unwrap_or_default(), current)
            } else {
                (true, "Jamais actualisé".into())
            };
            let card_cls = if alert {
                "card stack ad-widget-card ad-alert-hit"
            } else {
                "card stack ad-widget-card"
            };
            let badge_cls = if is_exp {
                "tag ad-expired"
            } else {
                "tag ad-fresh"
            };
            let _ = write!(
                s,
                r#"<section class="{card_cls}"><div class="between"><div><h4>{}</h4><small>{} · {}</small></div><span class="{badge_cls}">{}</span></div>"#,
                e(field(w, "title")),
                e(field(w, "section")),
                e(ad_metric_info(field(w, "metric"))
                    .map(|m| m.1)
                    .unwrap_or("Indicateur")),
                e(&fresh_text)
            );
            if alert {
                let _ = write!(
                    s,
                    r#"<p class="ws-alert">Seuil d’alerte atteint · {} ≥ {}</p>"#,
                    val.unwrap_or_default(),
                    w["threshold"].as_u64().unwrap_or_default()
                );
            }
            if has_reading {
                let total = r["total"].as_u64().unwrap_or_default();
                let _ = write!(
                    s,
                    r#"<div class="between"><strong class="ad-big-num">{}</strong><small>{total} objets analysés · {} · {} ms · Validité {} min</small></div>"#,
                    val.unwrap_or_default(),
                    formats::at(&r["at"]),
                    r["durationMs"].as_u64().unwrap_or_default(),
                    w["ttlMinutes"].as_u64().unwrap_or(60)
                );
                if r["partial"] == true {
                    s.push_str(r#"<small class="ad-warn-text">Lecture partielle · une absence ne prouve aucune suppression.</small>"#);
                }
                let hist = list(w, "history");
                if field(w, "chart") == "line" && hist.len() >= 2 {
                    render_sparkline(s, hist, if alert { "#B64C50" } else { "#315AB8" });
                } else if field(w, "chart") != "number" {
                    render_rows(s, list(r, "rows"));
                }
                if hist.len() >= 2 {
                    if field(w, "chart") != "line" {
                        render_sparkline(s, hist, if alert { "#B64C50" } else { "#4862B9" });
                    }
                    let _ = write!(
                        s,
                        r#"<details><summary>Historique agrégé · {} / {MAX_WIDGET_HISTORY} mesures</summary><div class="ws-scroll"><table><thead><tr><th>Date</th><th>Valeur</th><th>Objets lus</th><th>Statut</th></tr></thead><tbody>"#,
                        hist.len()
                    );
                    for p in hist.iter().rev() {
                        let _ = write!(
                            s,
                            "<tr><td>{}</td><td><strong>{}</strong></td><td>{}</td><td>{}</td></tr>",
                            formats::at(&p["at"]),
                            p["value"].as_u64().unwrap_or_default(),
                            p["total"].as_u64().unwrap_or_default(),
                            if p["partial"] == true { "Partiel" } else { "Complet" }
                        );
                    }
                    s.push_str("</tbody></table></div></details>");
                }
            } else {
                let _ = write!(
                    s,
                    r#"<p class="note">En attente de première lecture · Validité {} min.</p>"#,
                    w["ttlMinutes"].as_u64().unwrap_or(60)
                );
            }
            let _ = write!(
                s,
                r#"<details><summary>Périmètre et filtre lié · {}</summary><dl class="ws-grid"><div><dt>Filtre</dt><dd>{} · v{}</dd></div><div><dt>Type</dt><dd>{}</dd></div><div><dt>Portée</dt><dd>{}</dd></div><div><dt>Représentation</dt><dd>{}</dd></div></dl><code class="mono">{}</code><code class="mono">{}</code></details>"#,
                e(field(w, "baseLabel")),
                e(field(w, "template")),
                w["templateVersion"].as_u64().unwrap_or(1),
                kind_label(field(w, "kind")),
                if w["recursive"] == true {
                    "Sous-unités incluses"
                } else {
                    "Unité seule"
                },
                chart_label(field(w, "chart")).unwrap_or("Barres"),
                e(if field(w, "base").is_empty() {
                    "Racine du profil"
                } else {
                    field(w, "base")
                }),
                e(field(w, "ldap"))
            );
            let _ = write!(
                s,
                r#"<div class="actions"><button class="soft" data-op="deskWidgetRefresh" data-key="{i}">Actualiser</button><button class="outline" data-op="deskWidgetOpen" data-key="{i}">Ouvrir le filtre</button><button class="link" data-op="deskWidgetDelete" data-key="{i}">Retirer</button></div></section>"#
            );
        }
        s.push_str("</div>");
    }

    let form_open = if widgets.is_empty() { " open" } else { "" };
    let _ = write!(
        s,
        r#"<details class="ad-widget-editor"{form_open}><summary>Créer un widget depuis un filtre LDAP sauvegardé</summary>"#
    );
    if templates.is_empty() {
        s.push_str(r#"<p class="note">Aucun filtre enregistré dans la bibliothèque. Enregistrez d’abord une expression LDAP validée dans <strong>Filtres LDAP</strong>.</p><div class="actions"><button class="outline" data-op="deskLibrary">Ouvrir Filtres LDAP</button></div>"#);
    } else {
        let default_ttl = limit(&d["policy"], "widgetMinutes", 60);
        s.push_str(r#"<form class="stack"><div class="actions"><label class="field grow"><span>Filtre LDAP enregistré</span><select name="template">"#);
        let mut seen = BTreeSet::new();
        for (i, t) in templates.iter().enumerate() {
            let active_mark = if seen.insert(field(t, "name")) {
                " · Actif"
            } else {
                ""
            };
            let _ = write!(
                s,
                r#"<option value="{i}">{} · v{}{active_mark}</option>"#,
                e(field(t, "name")),
                t["v"].as_u64().unwrap_or(1)
            );
        }
        s.push_str(r#"</select></label><label class="field grow"><span>Périmètre AD explicite</span><select name="scope"><option value="root">Racine du profil AD</option>"#);
        if has_branch {
            let _ = write!(
                s,
                r#"<option value="branch" selected>Unité sélectionnée · {}</option>"#,
                e(current_branch_name)
            );
        }
        s.push_str(r#"</select></label></div><div class="actions"><label class="field grow"><span>Titre du widget</span><input name="title" maxlength="64" placeholder="Ex. Comptes verrouillés du secteur"></label><label class="field"><span>Section</span><input name="section" maxlength="40" value="Supervision AD"></label></div><div class="actions"><label class="field grow"><span>Indicateur agrégé (liste fermée)</span><select name="metric">"#);
        for (code, label, hint) in AD_WIDGET_METRICS {
            let _ = write!(s, r#"<option value="{code}">{label} · {hint}</option>"#);
        }
        s.push_str(r#"</select></label><label class="field"><span>Type d’objet</span><select name="kind"><option value="all">Tous les objets</option><option value="user">Utilisateurs</option><option value="computer">Ordinateurs</option><option value="group">Groupes</option></select></label><label class="field"><span>Représentation</span><select name="chart">"#);
        for (code, label) in WIDGET_CHARTS {
            let _ = write!(s, r#"<option value="{code}">{label}</option>"#);
        }
        let _ = write!(
            s,
            r#"</select></label></div><div class="actions"><label class="field"><span>Validité (minutes)</span><input type="number" name="ttl" min="{MIN_TTL_MINUTES}" max="{MAX_TTL_MINUTES}" value="{default_ttl}" required></label><label class="field"><span>Seuil d’alerte · facultatif</span><input type="number" name="threshold" min="0" max="10000000" placeholder="Sans alerte"></label><label class="check"><input type="checkbox" name="recursive" value="1" checked>Inclure les sous-unités</label></div><div class="actions"><button class="soft" data-op="deskWidgetCreate">Vérifier et créer le widget</button></div></form>"#
        );
    }
    s.push_str("</details>");
}

pub(super) fn render_probes(s: &mut String, d: &Value, hosts_count: usize) {
    let probes = list(d, "probes");
    let ad_copy_count = list(&d["snapshots"][0], "rows").len();
    let current = now();
    let measured = probes.iter().filter(|p| p["latest"].is_object()).count();
    let alerts = probes
        .iter()
        .filter(|p| threshold_hit(p, p["latest"]["value"].as_u64()))
        .count();
    let history_points: usize = probes.iter().map(|p| list(p, "history").len()).sum();

    s.push_str(r#"<h3>Sondes personnalisées d’inventaire</h3><p>Créez des sondes réutilisables calculées uniquement à partir des lectures d’inventaire déjà présentes en mémoire (parc WAPT chargé et dernière copie locale AD). Métriques choisies sur liste fermée, historique borné à 30 mesures par sonde, synthèse et widget réutilisable dans <strong>Parc → Supervision</strong>. Aucune exécution libre ni balayage réseau.</p>"#);

    let _ = write!(
        s,
        r#"<div class="ws-grid ad-kpi-strip"><div class="ws-metric"><strong>{} / {MAX_PROBES}</strong><span>Sondes</span></div><div class="ws-metric"><strong>{measured}</strong><span>Relevées</span></div><div class="ws-metric"><strong>{alerts}</strong><span>Alertes actives</span></div><div class="ws-metric"><strong>{history_points}</strong><span>Points d’historique</span></div></div><small>Sources disponibles en mémoire · Inventaire WAPT : {hosts_count} postes · Dernière copie AD locale : {ad_copy_count} objets.</small>"#,
        probes.len()
    );

    if !probes.is_empty() {
        let due = probes
            .iter()
            .filter(|p| is_expired(&p["latest"], current))
            .count();
        let _ = write!(
            s,
            r#"<div class="actions"><button class="gradient" data-op="deskProbeRunAll">Relever toutes les sondes (en mémoire)</button><button class="outline" data-op="deskProbeRunAll" data-key="due"{}>Relever les expirées par lot ({due})</button><button class="outline" type="button" data-view="Supervision">Ouvrir Parc → Supervision</button></div>"#,
            if due == 0 { " disabled" } else { "" }
        );
        if measured > 0 {
            s.push_str(r#"<details class="ad-probes-export"><summary>Synthèse et présentation des sondes</summary><small>Export anonyme multi-diapositives des sondes relevées et de leur historique borné. Aucun nom de poste, UUID, IP ou compte n’est exporté.</small><form class="actions"><label class="field"><span>Format</span><select name="format"><option value="html">HTML autonome</option><option value="pdf">PDF</option><option value="pptx">PowerPoint</option><option value="xlsx">Excel (XLSX)</option><option value="csv">CSV</option></select></label><button type="submit" class="soft" data-op="deskProbeExport">Exporter la synthèse des sondes</button></form></details>"#);
        }
    }

    if probes.is_empty() {
        s.push_str(r#"<p class="note">Aucune sonde personnalisée. Démarrez avec un modèle prêt à l’emploi ou composez votre sonde sur la liste fermée de métriques ci-dessous.</p>"#);
    } else {
        s.push_str(r#"<div class="ad-widget-grid">"#);
        for (i, p) in probes.iter().enumerate() {
            let latest = &p["latest"];
            let has_reading = latest.is_object();
            let st = probe_stats(p);
            let alert = threshold_hit(p, st.latest);
            let (is_exp, fresh_text) = if has_reading {
                freshness(latest["expiresAt"].as_i64().unwrap_or_default(), current)
            } else {
                (true, "Jamais relevée".into())
            };
            let metric = probe_metric_info(field(p, "metric"));
            let card_cls = if alert {
                "card stack ad-widget-card ad-alert-hit"
            } else {
                "card stack ad-widget-card"
            };
            let badge_cls = if is_exp {
                "tag ad-expired"
            } else {
                "tag ad-fresh"
            };
            let _ = write!(
                s,
                r#"<section class="{card_cls}"><div class="between"><div><h4>{}</h4><small>{} · {}</small></div><span class="{badge_cls}">{}</span></div>"#,
                e(field(p, "title")),
                e(field(p, "section")),
                e(metric.map(|m| m.label).unwrap_or("Sonde")),
                e(&fresh_text)
            );
            if alert {
                let _ = write!(
                    s,
                    r#"<p class="ws-alert">Seuil d’alerte atteint · {} ≥ {}</p>"#,
                    st.latest.unwrap_or_default(),
                    p["threshold"].as_u64().unwrap_or_default()
                );
            }
            if has_reading {
                let val = st.latest.unwrap_or_default();
                let pct = if st.total > 0 {
                    format!("{:.1} %", 100.0 * val as f64 / st.total as f64).replace('.', ",")
                } else {
                    "–".into()
                };
                let delta_txt = match st.delta {
                    Some(d) if d > 0 => format!("+{d}"),
                    Some(d) if d < 0 => format!("{d}"),
                    Some(_) => "0 (stable)".into(),
                    None => "1re mesure".into(),
                };
                let _ = write!(
                    s,
                    r#"<div class="between"><strong class="ad-big-num">{val}</strong><small>sur {} ({pct}) · {} · Validité {} min</small></div><dl class="ws-grid ad-probe-stats"><div><dt>Variation</dt><dd>{delta_txt}</dd></div><div><dt>Min / Max</dt><dd>{} / {}</dd></div><div><dt>Moyenne</dt><dd>{}</dd></div><div><dt>Historique</dt><dd>{} / {MAX_PROBE_HISTORY}</dd></div></dl>"#,
                    st.total,
                    formats::at(&latest["at"]),
                    p["ttlMinutes"].as_u64().unwrap_or(60),
                    st.min.unwrap_or_default(),
                    st.max.unwrap_or_default(),
                    st.avg
                        .map(|a| format!("{a:.1}").replace('.', ","))
                        .unwrap_or_else(|| "–".into()),
                    st.samples
                );
                if latest["partial"] == true {
                    s.push_str(r#"<small class="ad-warn-text">Copie AD partielle · interprétez avec réserve.</small>"#);
                }
                let hist = list(p, "history");
                if field(p, "chart") == "line" && hist.len() >= 2 {
                    render_sparkline(s, hist, if alert { "#B64C50" } else { "#087C81" });
                } else if field(p, "chart") != "number" {
                    render_rows(s, list(latest, "rows"));
                }
                if hist.len() >= 2 {
                    if field(p, "chart") != "line" {
                        render_sparkline(s, hist, if alert { "#B64C50" } else { "#4862B9" });
                    }
                    let _ = write!(
                        s,
                        r#"<details><summary>Historique borné · {} / {MAX_PROBE_HISTORY} relevés</summary><div class="ws-scroll"><table><thead><tr><th>Date</th><th>Valeur</th><th>Périmètre</th><th>Part</th></tr></thead><tbody>"#,
                        hist.len()
                    );
                    for pt in hist.iter().rev() {
                        let pv = pt["value"].as_u64().unwrap_or_default();
                        let ptot = pt["total"].as_u64().unwrap_or_default();
                        let share = if ptot > 0 {
                            format!("{:.1} %", 100.0 * pv as f64 / ptot as f64).replace('.', ",")
                        } else {
                            "–".into()
                        };
                        let _ = write!(
                            s,
                            "<tr><td>{}</td><td><strong>{pv}</strong></td><td>{ptot}</td><td>{share}</td></tr>",
                            formats::at(&pt["at"])
                        );
                    }
                    s.push_str("</tbody></table></div></details>");
                }
            } else {
                let _ = write!(
                    s,
                    r#"<p class="note">Jamais relevée · {} · Validité {} min.</p>"#,
                    e(&probe_scope_summary(p)),
                    p["ttlMinutes"].as_u64().unwrap_or(60)
                );
            }
            let _ = write!(
                s,
                r#"<small>Périmètre · {} · Regroupement · {}</small><div class="actions"><button class="soft" data-op="deskProbeRun" data-key="{i}">Relever maintenant</button><button class="link" data-op="deskProbeDelete" data-key="{i}">Retirer</button></div></section>"#,
                e(&probe_scope_summary(p)),
                e(probe_group_info(field(p, "groupBy"))
                    .map(|g| g.1)
                    .unwrap_or("Chiffre clé seul"))
            );
        }
        s.push_str("</div>");
    }

    let presets_open = if probes.is_empty() { " open" } else { "" };
    let _ = write!(
        s,
        r#"<details class="ad-probe-presets"{presets_open}><summary>Sondes prêtes à l’emploi · {} modèles</summary><div class="actions">"#,
        PROBE_PRESETS.len()
    );
    for (pi, preset) in PROBE_PRESETS.iter().enumerate() {
        let _ = write!(
            s,
            r#"<button class="outline" data-op="deskProbePreset" data-key="{pi}">Ajouter · {}</button>"#,
            e(preset.title)
        );
    }
    s.push_str("</div></details>");

    let default_ttl = limit(&d["policy"], "probeMinutes", 60);
    s.push_str(r#"<details class="ad-probe-editor"><summary>Créer une sonde personnalisée (liste fermée)</summary><form class="stack"><div class="actions"><label class="field grow"><span>Titre de la sonde</span><input name="title" maxlength="64" required placeholder="Ex. Postes hors ligne du site Nord"></label><label class="field"><span>Section</span><input name="section" maxlength="40" value="Sondes d’inventaire"></label></div><div class="actions"><label class="field grow"><span>Métrique d’inventaire (liste fermée)</span><select name="metric">"#);
    for m in PROBE_METRICS {
        let _ = write!(
            s,
            r#"<option value="{}">{} · {}</option>"#,
            m.id, m.label, m.hint
        );
    }
    s.push_str(
        r#"</select></label><label class="field"><span>Périmètre</span><select name="scope">"#,
    );
    for (code, label) in PROBE_SCOPES {
        let _ = write!(s, r#"<option value="{code}">{label}</option>"#);
    }
    s.push_str(r#"</select></label><label class="field"><span>Code site (si périmètre = site)</span><input name="siteFilter" maxlength="24" placeholder="Ex. NORD"></label></div><div class="actions"><label class="field grow"><span>Regroupement anonyme</span><select name="groupBy">"#);
    for (code, label, _) in PROBE_GROUPS {
        let _ = write!(s, r#"<option value="{code}">{label}</option>"#);
    }
    s.push_str(
        r#"</select></label><label class="field"><span>Représentation</span><select name="chart">"#,
    );
    for (code, label) in WIDGET_CHARTS {
        let _ = write!(s, r#"<option value="{code}">{label}</option>"#);
    }
    let _ = write!(
        s,
        r#"</select></label></div><div class="actions"><label class="field"><span>Seuil ancienneté (jours)</span><input type="number" name="days" min="1" max="3650" value="30"></label><label class="field"><span>Validité (minutes)</span><input type="number" name="ttl" min="{MIN_TTL_MINUTES}" max="{MAX_TTL_MINUTES}" value="{default_ttl}" required></label><label class="field"><span>Seuil d’alerte · facultatif</span><input type="number" name="threshold" min="0" max="10000000" placeholder="Sans alerte"></label></div><small>Aucune commande système, requête libre ou balayage réseau. Les sondes lisent uniquement l’inventaire déjà chargé et les copies AD locales.</small><div class="actions"><button class="soft" data-op="deskProbeCreate">Vérifier et créer la sonde</button></div></form></details>"#
    );
}
