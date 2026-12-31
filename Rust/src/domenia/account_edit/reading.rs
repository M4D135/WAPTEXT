//! Relire un champ technique avant toute correction. Aucune valeur saisie,
//! aucun aperçu armé. Le résultat ne dure que le temps du rendu.
use super::*;
use crate::directory::{field as reader, relation_in_scope};

const STATES: [(&str, &str, &str); 5] = [
    ("value", "Valeur présente", ""),
    (
        "long",
        "Valeur présente, non affichée",
        "La valeur dépasse la longueur affichable ici. Consultez-la avec les outils de l’annuaire.",
    ),
    (
        "empty",
        "Valeur absente",
        "Les autorisations de la fiche accordent la lecture de cet attribut au compte connecté. Aucune valeur n’est enregistrée sur ce contrôleur.",
    ),
    (
        "hidden",
        "Valeur non accessible",
        "Les autorisations de la fiche n’accordent pas la lecture de cet attribut au compte connecté. Une valeur peut exister. Demandez la délégation de lecture avant toute correction.",
    ),
    (
        "unknown",
        "Aucune valeur visible",
        "Les autorisations relues ne permettent pas de distinguer une valeur absente d’une valeur masquée. Ne concluez pas à une absence.",
    ),
];

fn state(code: &str) -> Option<(&'static str, &'static str)> {
    STATES
        .iter()
        .find(|(key, _, _)| *key == code)
        .map(|(_, title, text)| (*title, *text))
}

// La réponse native est relue intégralement. Toute clé, borne ou identité
// inattendue rend la lecture indisponible, sans afficher de valeur.
fn valid(answer: &Value, row: &Value, name: &str, limit: usize) -> bool {
    let known = answer["id"] == row["id"]
        && answer["field"] == name
        && answer.as_object().is_some_and(|m| m.len() == 10);
    if !known {
        return false;
    }
    if answer["schema"] != "usable" {
        return edits::refusal(field(answer, "schema")).is_some()
            && answer["state"] == "unread"
            && ["min", "max", "declared", "value", "write", "revision"]
                .iter()
                .all(|key| answer.get(key).is_some_and(Value::is_null));
    }
    let bound = |key: &str| answer[key].as_u64().and_then(|n| usize::try_from(n).ok());
    let (Some(min), Some(max)) = (bound("min"), bound("max")) else {
        return false;
    };
    (1..=max).contains(&min)
        && max <= limit
        && answer.get("declared").is_some_and(|v| {
            v.is_null()
                || v.as_u64()
                    .is_some_and(|n| n >= max as u64 && n <= u32::MAX.into())
        })
        && state(field(answer, "state")).is_some()
        && answer["value"].is_string() == (answer["state"] == "value")
        && (answer["value"].is_string() || answer["value"].is_null())
        && (answer["write"].is_boolean() || answer["write"].is_null())
        && answer["revision"].is_boolean()
}

impl State {
    pub(in crate::domenia) fn read_field(&self, input: &Value, read: &mut Read) -> Data {
        let name = field(input, "field");
        let (_, limit) = edits::technical(name)
            .filter(|_| {
                input["field"] == name && input.as_object().is_some_and(|form| form.len() == 2)
            })
            .ok_or(STALE)?;
        let row = self
            .recovery_object()
            .filter(|v| v["kind"] == "user" && relation_in_scope(field(v, "dn")))
            .ok_or(REREAD)?;
        let request = json!({"action":"DirectoryField","field":name,"object":target(&row)});
        // Un échec produit aussi un rendu. Le résultat précédent disparaît.
        let failure = match read(&request) {
            Ok(mut answer) if valid(&answer, &row, name, limit) => {
                answer["at"] = json!(stamp());
                return Ok(answer);
            }
            Ok(_) => "unavailable",
            Err(reason) => reader::failure(&reason),
        };
        Ok(json!({"field":name,"failed":failure,"at":stamp()}))
    }
}

/// Annonce du bandeau d’état, qui survit à la fiche. Ni valeur, ni état du
/// champ. Le booléen réserve la coche verte à une valeur ou à une absence établie.
pub(in crate::domenia) fn notice(reading: &Value) -> (String, bool) {
    let name = field(reading, "field");
    if reading.get("failed").is_some() {
        let text = format!("Champ {name} non lu. Aucune conclusion possible.");
        return (text, false);
    }
    if matches!(field(reading, "state"), "value" | "long" | "empty") {
        return (format!("Champ {name} relu. Aucune modification."), true);
    }
    let text = format!("Champ {name} sans valeur établie. Le motif est sur la fiche.");
    (text, false)
}

// Retours à la ligne normalisés. Tout autre caractère de contrôle ou de
// sens d’écriture devient visible au lieu d’agir sur l’affichage.
fn visible(text: &str) -> (String, bool) {
    let mut altered = false;
    let shown = text
        .replace("\r\n", "\n")
        .chars()
        .map(|c| match c {
            '\r' => '\n',
            '\n' | '\t' => c,
            c if edits::printable(c) => c,
            _ => {
                altered = true;
                '\u{FFFD}'
            }
        })
        .collect();
    (shown, altered)
}

/// Ce qui bloquerait une correction, dans l’ordre où l’aperçu le vérifie.
fn blocked(row: &Value, reading: &Value) -> Option<&'static str> {
    if let Some(cause) = edits::refusal(field(reading, "schema")) {
        return Some(cause);
    }
    if let Some(cause) = obstacle("directoryEdit", row) {
        return Some(cause);
    }
    if reading["revision"] != true {
        return Some("Révision de la fiche illisible. Un changement concurrent resterait invisible.");
    }
    match field(reading, "state") {
        "hidden" => return Some("Valeur actuelle non accessible, rien ne serait vérifiable."),
        "long" => return Some("Valeur actuelle plus longue que la limite de saisie."),
        _ => (),
    }
    let bound = |key: &str| reading[key].as_u64().unwrap_or_default() as usize;
    if let Some(issue) = reading["value"]
        .as_str()
        .and_then(|text| edits::value_issue(text, bound("min"), bound("max")))
    {
        return Some(issue);
    }
    match reading["write"].as_bool() {
        Some(true) => None,
        Some(false) => Some("Écriture non signalée par l’annuaire pour le compte connecté."),
        None => Some("Délégation d’écriture non confirmée par l’annuaire."),
    }
}

fn bounds(reading: &Value) -> String {
    let (Some(min), Some(max)) = (reading["min"].as_u64(), reading["max"].as_u64()) else {
        return "Aucune saisie possible".into();
    };
    let origin = match reading["declared"].as_u64() {
        Some(n) if n == max => "limite du schéma".to_owned(),
        Some(n) => format!("limite de la console, {n} dans le schéma"),
        None => "limite de la console, sans maximum dans le schéma".to_owned(),
    };
    format!("{min} à {max} unités UTF-16 · {origin}")
}

pub(in crate::domenia) fn panel(out: &mut String, row: &Value, reading: &Value) {
    if row["kind"] != "user" {
        return;
    }
    let chosen = field(reading, "field");
    let _ = write!(
        out,
        r#"<details class="ad-edit ad-field-read"{}><summary>Relire un champ technique</summary>
        <form><label class="field"><span>Champ LDAP</span><select name="field">"#,
        if reading.is_object() { " open" } else { "" }
    );
    for &(name, _) in edits::TECHNICAL {
        let _ = write!(
            out,
            r#"<option value="{name}"{}>{name}</option>"#,
            if name == chosen { " selected" } else { "" }
        );
    }
    out.push_str(r#"</select></label>
        <button class="outline" data-op="adFieldRead">Relire la valeur</button>
        <small>Lecture seule, sans valeur à saisir. Le résultat disparaît à la commande suivante. Il n’est ni copié, ni conservé.</small></form>"#);
    if reading.is_object() {
        result(out, row, reading);
    }
    out.push_str("</details>");
}

fn result(out: &mut String, row: &Value, reading: &Value) {
    let name = e(field(reading, "field"));
    if let Some(cause) = reading["failed"].as_str() {
        let text = match cause {
            "stale" => "La fiche ou l’objet a changé. Relisez la fiche, puis ce champ.",
            "stopped" => "Lecture interrompue à votre demande.",
            _ => "Vérifiez le profil Annuaire et le réseau, puis relisez la fiche.",
        };
        let _ = write!(
            out,
            r#"<div class="ad-read-result"><p class="ws-alert"><code>{name}</code> · Lecture sans résultat. {text} Aucune conclusion possible sur la valeur.</p></div>"#
        );
        return;
    }
    let refused = edits::refusal(field(reading, "schema"));
    let (title, text) = refused
        .map(|cause| ("Valeur non demandée au serveur", cause))
        .or_else(|| state(field(reading, "state")))
        .unwrap_or_default();
    let write = match reading["write"].as_bool() {
        Some(true) => "Signalée",
        Some(false) => "Non signalée",
        None => "Inconnue",
    };
    let edit = blocked(row, reading);
    let _ = write!(
        out,
        r#"<div class="ad-read-result{}"><dl class="ws-grid">"#,
        if edit.is_none() { " ad-read-ready" } else { "" }
    );
    for (label, value) in [
        ("Champ LDAP", format!("<code>{name}</code>")),
        ("Lecture", crate::formats::text(field(reading, "at"))),
        (
            "Type",
            if refused.is_some() {
                "Non retenu ici".to_owned()
            } else {
                "Texte Unicode, une seule valeur".to_owned()
            },
        ),
        ("Borne effective", bounds(reading)),
        ("Résultat", format!("<strong>{title}</strong>")),
        ("Écriture", write.to_owned()),
    ] {
        let _ = write!(out, "<div><dt>{label}</dt><dd>{value}</dd></div>");
    }
    // Cette ligne suit les réglages qui retirent la correction elle-même. Un
    // refus du schéma explique aussi la lecture, son motif s’affiche dessous.
    if refused.is_none() {
        let _ = write!(
            out,
            r#"<div class="ad-technical-edit ad-directoryEdit"><dt>Correction ici</dt><dd>{}</dd></div>"#,
            edit.unwrap_or("Aucun blocage relevé. L’aperçu contrôle encore le compte.")
        );
    }
    out.push_str("</dl>");
    if !text.is_empty() {
        let _ = write!(out, "<p>{text}</p>");
    }
    if let Some(raw) = reading["value"].as_str() {
        let (shown, altered) = visible(raw);
        // Le HTML retire un retour à la ligne placé juste après la balise. Celui-ci
        // protège une première ligne vide de la valeur.
        let _ = write!(
            out,
            "<pre class=\"mono ad-read-value\">\n{}</pre><small>{} unités UTF-16{}</small>",
            e(&shown),
            raw.encode_utf16().count(),
            if altered {
                " · Des caractères non affichables sont remplacés par �"
            } else {
                ""
            }
        );
    }
    out.push_str("</div>");
}
