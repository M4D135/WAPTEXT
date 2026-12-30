//! Le détail technique partage le sélecteur et la préparation de la fiche.
//! Les noms LDAP, formats et limites proviennent exclusivement du modèle natif.
use super::*;

pub(super) fn panel(out: &mut String, row: &Value) {
    let kind = field(row, "kind");
    out.push_str(r#"<details class="ad-attributes"><summary>Attribut sélectionné</summary>"#);
    for &(key, _, attr, max, kinds) in edits::FIELDS {
        if !kinds.contains(&kind) {
            continue;
        }
        let (source, syntax) = match key {
            "manager" | "managedBy" => {
                ("manager", "Lien d’annuaire · saisir l’identifiant Windows")
            }
            "mail" => (key, "Courriel professionnel"),
            "phone" => (key, "Téléphone · chiffres et séparateurs"),
            _ => (key, "Texte Unicode"),
        };
        let observed = field(row, source);
        let value = if observed.is_empty() {
            "Valeur absente ou non lisible"
        } else {
            observed
        };
        let delegation = match row["fieldRights"][key].as_bool() {
            Some(true) => "Écriture signalée",
            Some(false) => "Écriture non signalée",
            None => "Délégation inconnue",
        };
        let _ = write!(
            out,
            r#"<div hidden data-attr="{key}" data-limit="{max}"><code>{attr}</code><p>{syntax} · {max} caractères maximum</p><p class="ad-field-rights ad-delegation">{delegation}</p><small>Valeur à la lecture de la fiche</small><p class="mono">{}</p></div>"#,
            e(value)
        );
    }
    out.push_str("<small>La vérification relit la valeur sur le serveur avant la confirmation. Pour corriger plusieurs attributs, utilisez le brouillon de la fiche.</small></details>");
}

// Indépendant de l’éditeur pour les fiches inactives et les consultations
// sans droit d’écriture. Ne jamais itérer sur les clés brutes de la réponse.
pub(super) fn inventory(out: &mut String, row: &Value) {
    let kind = field(row, "kind");
    out.push_str(
        r#"<details class="ad-technical"><summary>Attributs techniques de la fiche</summary>
        <small>Lecture seule. Une valeur absente peut être masquée par les droits du compte. Les dates suivent le format de la fiche.</small>
        <dl class="ws-grid">"#,
    );
    for (attribute, source) in [
        ("objectGUID", "id"),
        ("distinguishedName", "dn"),
        ("sAMAccountName", "account"),
        ("userPrincipalName", "upn"),
        ("dNSHostName", "dns"),
        ("whenChanged", "changed"),
        ("accountExpires", "accountUntil"),
        ("pwdLastSet", "pwdSetAt"),
    ] {
        let value = field(row, source);
        if !value.is_empty() {
            let _ = write!(
                out,
                "<div><dt><code>{attribute}</code></dt><dd>{}</dd></div>",
                e(value)
            );
        }
    }
    out.push_str(r#"</dl><div class="ws-scroll"><table><thead><tr><th>Attribut LDAP</th><th>Champ</th><th>Valeur observée</th><th>Limite de saisie</th></tr></thead><tbody>"#);
    for &(key, label, attr, max, kinds) in edits::FIELDS {
        if !kinds.contains(&kind) {
            continue;
        }
        let value = field(row, if key == "managedBy" { "manager" } else { key });
        let label = label.split(" · ").next().unwrap_or(label);
        let limit = if matches!(key, "manager" | "managedBy") {
            format!("{max} · identifiant Windows")
        } else {
            max.to_string()
        };
        let _ = write!(
            out,
            r#"<tr><th scope="row"><code>{attr}</code></th><td>{label}</td><td>{}</td><td>{limit}</td></tr>"#,
            if value.is_empty() {
                "—".to_owned()
            } else {
                e(value)
            }
        );
    }
    out.push_str("</tbody></table></div></details>");
}

#[test]
fn metadata_only_exposes_configured_fields_of_this_kind() {
    let mut html = String::new();
    panel(
        &mut html,
        &json!({"kind":"computer","location":"<local>","mail":"ignored","unexpected":"unrelated"}),
    );
    assert!(html.contains("&lt;local&gt;") && html.contains("managedBy"));
    assert!(!html.contains("<local>") && !html.contains("ignored") && !html.contains("unrelated"));
    assert_eq!(
        html.matches("data-attr=").count(),
        edits::fields("computer").count()
    );
}

#[test]
fn technical_metadata_uses_known_projections_and_keeps_raw_stamps_out_of_the_page() {
    let mut html = String::new();
    let row = json!({
        "kind":"user","id":"<exemple>","pwdStamp":"invisible","lockout":"privé",
        "pwdSetAt":"date lisible","fieldRights":{"title":true,"office":false}
    });
    inventory(&mut html, &row);
    panel(&mut html, &row);
    assert!(html.contains("objectGUID") && html.contains("&lt;exemple&gt;"));
    assert!(html.contains("pwdLastSet") && html.contains("date lisible"));
    assert!(html.contains("Écriture signalée") && html.contains("Écriture non signalée"));
    for token in ["<exemple>", "invisible", "privé"] {
        assert!(!html.contains(token));
    }
}
