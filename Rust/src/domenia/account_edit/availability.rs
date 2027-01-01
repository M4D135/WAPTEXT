//! Disponibilité des actions sur le compte de la fiche. Le bouton, son
//! explication et la préparation d’un aperçu suivent la même décision.
use super::*;
use crate::directory::{beneath, password, recovery, NO_PARENT};
use edits::Standing;

const UNREAD: &str = "État du compte illisible. Relisez la fiche.";
const DISABLED: &str = "Compte désactivé. Réactivez-le d’abord.";
const SPECIAL: &str = "Compte spécial ou état incohérent, hors de ce circuit.";
pub(in crate::domenia) const PENDING: &str = "Un aperçu est en attente. Confirmez-le ou annulez-le.";
const UNSIGNALLED: &str = "Écriture des options non signalée pour le compte connecté.";
const UNCONFIRMED: &str = "Délégation d’écriture non confirmée par l’annuaire.";
const OUTSIDE: &str = "Ce poste est hors de l’unité de gestion configurée.";

// Motifs lus avec la fiche. L’aperçu refuse toujours ces comptes.
const BARRIERS: [(&str, &str); 5] = [
    (
        "service",
        "Compte de service, un nom principal de service y est enregistré. Cette console ne le modifie pas.",
    ),
    (
        "history",
        "Compte repris d’un autre domaine, avec un historique d’identifiants. Cette console ne le modifie pas.",
    ),
    (
        "protected",
        "Compte protégé, privilégié ou réservé au système. Cette console ne le modifie pas.",
    ),
    (
        "primary",
        "Groupe principal différent de celui attendu. Cette console ne modifie pas ce compte.",
    ),
    (
        "unread",
        "Groupe principal illisible. Demandez la délégation de lecture.",
    ),
];
pub(in crate::domenia) fn barrier(row: &Value) -> Option<&'static str> {
    let code = row["barrier"].as_str()?;
    let known = BARRIERS.iter().find(|(key, _)| *key == code);
    Some(known.map_or(SPECIAL, |(_, text)| *text))
}

fn flags(row: &Value) -> Option<u32> {
    row["flags"].as_u64().and_then(|n| u32::try_from(n).ok())
}

/// Sans unité choisie, c’est le réglage qui manque, pas le rangement du poste.
pub(super) fn misplaced(dn: &str, unit: &str) -> Option<&'static str> {
    if unit.is_empty() {
        return Some(NO_PARENT);
    }
    (!beneath(dn, unit)).then_some(OUTSIDE)
}

/// Motif lu sur la fiche seule. Un droit d’écriture non signalé n’est
/// qu’un indice. Il est contrôlé de nouveau au moment de l’aperçu.
pub(in crate::domenia) fn obstacle(op: &str, row: &Value) -> Option<&'static str> {
    if row["kind"] == "computer" {
        let cause = misplaced(field(row, "dn"), &crate::enterprise::active().parent);
        if cause.is_some() {
            return cause;
        }
    }
    let enabled = row["enabled"].as_bool();
    match op {
        "accountEnable" => {
            return match enabled {
                Some(true) => Some("Compte déjà actif."),
                None => Some(UNREAD),
                Some(false) => (!recovery::eligible(op, row)).then_some(SPECIAL),
            }
        }
        "accountUnlock" => {
            return match row["locked"].as_bool() {
                Some(false) => Some("Compte non verrouillé."),
                None => Some("Verrouillage indéterminé. Relisez la fiche."),
                Some(true) => (!recovery::eligible(op, row)).then_some(SPECIAL),
            }
        }
        _ => (),
    }
    match enabled {
        None => return Some(UNREAD),
        Some(false) if op == "accountDisable" => return Some("Compte déjà désactivé."),
        Some(_) => (),
    }
    // Un motif définitif passe avant le conseil de réactiver. Le compte
    // resterait actif sans que la console puisse le corriger ni le désactiver.
    if let Some(reason) = barrier(row) {
        return Some(reason);
    }
    let known = flags(row);
    let off = if enabled == Some(false) { 2 } else { 0 };
    // Sans indicateurs lisibles, seul l’aperçu natif peut trancher.
    if known.is_some_and(|n| !edits::ordinary(field(row, "kind"), n & !off)) {
        return Some(SPECIAL);
    }
    if enabled == Some(false) {
        return Some(DISABLED);
    }
    let has = |mask: u32| known.is_some_and(|n| n & mask != 0);
    match op {
        "accountForceChange" => {
            if row["mustChange"] == true {
                Some("Changement déjà obligatoire à la prochaine connexion.")
            } else if row["pwdNever"] == true || has(0x10000) {
                Some("Incompatible avec un mot de passe sans expiration.")
            } else if has(0x40000) {
                Some("Incompatible avec « Carte à puce obligatoire ».")
            } else if has(0x40) {
                Some("L’utilisateur ne peut pas changer son mot de passe.")
            } else if row["mustChange"].is_null() {
                Some("Date du dernier changement illisible. Relisez la fiche.")
            } else {
                None
            }
        }
        "accountExpiry" if matches!(field(row, "accountExpiry"), "" | "unknown") => {
            Some("Échéance actuelle illisible. Relisez la fiche.")
        }
        "accountEnforceExpiry" => match row["pwdNever"].as_bool() {
            None => Some("Expiration du mot de passe illisible. Relisez la fiche."),
            Some(false) => Some("Aucune exemption. L’expiration suit la stratégie du domaine."),
            Some(true) if !known.is_some_and(edits::expiry_normalization) => {
                Some("D’autres options du compte empêchent ce retrait. Traitez-les d’abord.")
            }
            Some(true) if field(row, "pwdSetAt").is_empty() => {
                Some("Date du dernier changement illisible. Relisez la fiche.")
            }
            Some(true) if row["delegation"]["enable"] == false => Some(UNSIGNALLED),
            Some(true) => None,
        },
        "passwordReset" => (!password::eligible(row))
            .then_some("Carte à puce obligatoire, compte spécial ou date du mot de passe illisible."),
        _ => None,
    }
}

// Opération, classe masquée avec sa fonctionnalité, libellé.
const GESTURES: &[(&str, &str, &str)] = &[
    ("accountEnable", "ad-can-enable", "Réactiver le compte"),
    (
        "accountDisable",
        "ad-accountDisable",
        "Désactiver le compte",
    ),
    ("accountUnlock", "ad-can-unlock", "Déverrouiller le compte"),
    (
        "accountExpiry",
        "ad-accountExpiry",
        "Modifier l’échéance du compte",
    ),
    (
        "accountForceChange",
        "ad-accountForceChange",
        "Exiger un nouveau mot de passe",
    ),
    (
        "accountEnforceExpiry",
        "ad-accountEnforceExpiry",
        "Rétablir l’expiration du mot de passe",
    ),
    (
        "passwordReset",
        "ad-can-reset",
        "Réinitialiser le mot de passe",
    ),
];

pub(super) fn gestures_panel(out: &mut String, row: &Value, pending: bool) {
    let user = row["kind"] == "user";
    if !user && row["kind"] != "computer" {
        return;
    }
    out.push_str(r#"<details class="ad-edit ad-gestures"><summary>Actions possibles sur ce compte</summary><dl class="ws-grid">"#);
    for &(op, class, title) in GESTURES {
        if !user && !matches!(op, "accountEnable" | "accountDisable") {
            continue;
        }
        // Ces trois actions ne passent pas par l’aperçu en attente.
        let direct = matches!(op, "accountEnable" | "accountUnlock" | "passwordReset");
        let hint = match op {
            "accountUnlock" => &row["delegation"]["unlock"],
            "accountExpiry" => &row["fieldRights"]["accountExpires"],
            "accountForceChange" => &row["fieldRights"]["pwdLastSet"],
            _ => &row["delegation"]["enable"],
        };
        let (state, text) = match obstacle(op, row) {
            Some(reason) => ("Indisponible", reason),
            None if pending && !direct => ("Suspendue", PENDING),
            None if op == "passwordReset" => (
                "Possible",
                "Le droit de réinitialisation n’est pas vérifiable sur la fiche.",
            ),
            None => match hint.as_bool() {
                Some(true) => ("Possible", "Écriture signalée par l’annuaire."),
                Some(false) => (
                    "Refus probable",
                    "Écriture non signalée pour le compte connecté.",
                ),
                // L’aperçu exige un droit signalé. Les actions directes s’en passent.
                None if !direct => ("Refus probable", UNCONFIRMED),
                None => ("Possible", "Droit d’écriture inconnu sur la fiche."),
            },
        };
        let _ = write!(
            out,
            r#"<div class="{class}"><dt>{title}</dt><dd><strong>{state}</strong><br><small>{text}</small></dd></div>"#
        );
    }
    out.push_str("</dl><small>État lu avec la fiche. L’appartenance à un groupe privilégié n’est vérifiée qu’à l’aperçu. Chaque action contrôle de nouveau le compte et les droits avant son envoi.</small></details>");
}

/// Ce qui ferme toutes les corrections de la fiche, avant l’examen des options.
fn closed(row: &Value, pending: bool) -> Option<&'static str> {
    obstacle("accountHarden", row)
        .or(pending.then_some(PENDING))
        .or((row["delegation"]["enable"] == false).then_some(UNSIGNALLED))
}

pub(super) fn hardening_enabled(row: &Value, key: &str, request: Option<&Value>) -> bool {
    row["kind"] == "user"
        && closed(row, false).is_none()
        && flags(row).is_some_and(|flags| {
            request.is_none_or(|req| req["snapshot"]["before"] == flags.to_string())
                && edits::hardened_flags(key, flags).is_ok()
        })
}

pub(super) fn options_panel(out: &mut String, row: &Value, pending: bool) {
    if row["kind"] != "user" {
        return;
    }
    out.push_str(r#"<details class="ad-edit ad-accountHarden"><summary>Options de sécurité du compte</summary>"#);
    let Some(flags) = flags(row) else {
        out.push_str("<p>Options illisibles. Relisez la fiche.</p></details>");
        return;
    };
    out.push_str(r#"<dl class="ws-grid">"#);
    let closed = closed(row, pending);
    let mut choices = String::new();
    for option in edits::OPTIONS {
        // Un compte désactivé garde l’explication propre à chaque option.
        let text = match (option.standing(flags & !2), option.correction) {
            (Standing::Reserved(reason), _) => format!("Lecture seule. {reason}"),
            (Standing::Applied, _) => "Protection en place, rien à corriger.".into(),
            (Standing::Blocked(reason), _) => reason,
            (Standing::Open, Ok((id, label, impact))) => match closed {
                Some(reason) => reason.into(),
                None => {
                    let _ = write!(
                        choices,
                        r#"<div class="ad-choice"><label><input type="checkbox" name="{id}" value="1"> {label}</label><small>{}. {impact}</small></div>"#,
                        option.transition()
                    );
                    // Le choix reste offert. Sans droit signalé, l’aperçu le refusera.
                    if row["delegation"]["enable"] == true {
                        "Renforcement possible ci-dessous.".into()
                    } else {
                        format!("Renforcement ci-dessous, refus probable. {UNCONFIRMED}")
                    }
                }
            },
            (Standing::Open, Err(reason)) => reason.into(),
        };
        let _ = write!(
            out,
            "<div><dt>{}</dt><dd><strong>{}</strong><br><small>{text}</small></dd></div>",
            option.title,
            if option.enabled(flags) { "Oui" } else { "Non" }
        );
    }
    out.push_str("</dl><small>Les neuf options sont affichées avec leur état relu. La console peut uniquement renforcer un compte ordinaire.</small>");
    if !choices.is_empty() {
        let _ = write!(
            out,
            r#"<form class="stack"><strong>Renforcer la protection</strong>{choices}<small>Les choix cochés partent en une seule modification. Leurs effets s’ajoutent. L’aperçu les reprend un par un.</small>
            <button class="outline" data-op="prepareAccountHarden">Vérifier les options</button></form>"#
        );
    }
    out.push_str("</details>");
}
