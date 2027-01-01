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
            "phone" | "mobile" | "fax" => (key, "Téléphone · chiffres et séparateurs"),
            "otherPhone" | "otherMobile" | "otherFax" => (key, "Liste de 16 numéros maximum séparés par des points-virgules. Un ajout, retrait ou remplacement à la fois"),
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
    if kind == "user" {
        for &(name, limit) in edits::TECHNICAL {
            let _ = write!(
                out,
                r#"<div hidden data-attr="{name}" data-limit="{limit}"><code>{name}</code><p>Texte sur une ligne · {limit} caractères maximum</p><small>Valeur absente de la fiche ordinaire. Relisez-la avec « Relire un champ technique ». Hors brouillon multiple.</small></div>"#
            );
        }
    }
    out.push_str("<small>La vérification relit la valeur sur le serveur avant la confirmation. Pour corriger plusieurs attributs, utilisez le brouillon de la fiche.</small></details>");
}

// Indépendant de l’éditeur pour les fiches inactives et les consultations
// sans droit d’écriture. Ne jamais itérer sur les clés brutes de la réponse.
pub(in crate::domenia) fn inventory(out: &mut String, row: &Value) {
    let kind = field(row, "kind");
    out.push_str(
        r#"<details class="ad-technical"><summary>Attributs techniques de la fiche</summary>
        <small>Seuls les attributs autorisés de la fiche sont présentés. Une valeur absente peut être masquée par les droits du compte. Les dates suivent le format de la fiche.</small>
        <div class="ws-scroll"><table><thead><tr><th>Attribut LDAP</th><th>Champ</th><th>Valeur observée</th><th>Limite de saisie</th></tr></thead><tbody>"#,
    );
    for (attribute, source, label) in [
        ("objectGUID", "id", "Identité"),
        ("distinguishedName", "dn", "Chemin"),
        ("sAMAccountName", "account", "Compte"),
        ("userPrincipalName", "upn", "Connexion"),
        ("dNSHostName", "dns", "Nom DNS"),
        ("operatingSystem", "os", "Système"),
        ("whenChanged", "changed", "Dernière modification"),
        (
            "lastLogonTimestamp",
            "lastLogonApprox",
            "Dernière connexion approximative",
        ),
        ("accountExpires", "accountUntil", "Échéance du compte"),
        ("pwdLastSet", "pwdSetAt", "Dernier mot de passe"),
        (
            "msDS-UserPasswordExpiryTimeComputed",
            "pwdUntil",
            "Échéance du mot de passe",
        ),
    ] {
        let value = field(row, source);
        if !value.is_empty() {
            let _ = write!(
                out,
                r#"<tr><th scope="row"><code>{attribute}</code></th><td>{label}</td><td>{}</td><td>Lecture</td></tr>"#,
                if matches!(source, "id" | "dn" | "account" | "upn" | "dns" | "os") {
                    e(value)
                } else {
                    crate::formats::text(value)
                }
            );
        }
    }
    if let Some(hex) = edits::ldap_guid(field(row, "id")) {
        let _ = write!(
            out,
            r#"<tr><th scope="row"><code>objectGUID</code></th><td>Octets LDAP</td><td>{hex}</td><td>Lecture</td></tr>"#
        );
    }
    if let Some(flags) = row["flags"].as_u64().and_then(|n| u32::try_from(n).ok()) {
        let _ = write!(
            out,
            r#"<tr><th scope="row"><code>userAccountControl</code></th><td>Indicateurs</td><td>{flags} · 0x{flags:08X}</td><td>Lecture</td></tr>"#
        );
    }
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
                "–".to_owned()
            } else {
                e(value)
            }
        );
    }
    out.push_str("</tbody></table></div></details>");
}

#[test]
fn binary_guid_uses_directory_order_without_accepting_arbitrary_bytes() {
    assert_eq!(
        edits::ldap_guid("01020304-0506-0708-090a-0b0c0d0e0f10").as_deref(),
        Some(r"\04\03\02\01\06\05\08\07\09\0a\0b\0c\0d\0e\0f\10")
    );
    assert!(edits::ldap_guid("<hex>").is_none());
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
