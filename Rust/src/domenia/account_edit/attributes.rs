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
        let _ = write!(
            out,
            r#"<div hidden data-attr="{key}" data-limit="{max}"><code>{attr}</code><p>{syntax} · Une valeur par correction · {max} caractères maximum</p><small>Valeur à la lecture de la fiche</small><p class="mono">{}</p></div>"#,
            e(value)
        );
    }
    out.push_str("<small>Seuls les attributs de la liste sont modifiables. La vérification relit la valeur sur le serveur avant la confirmation.</small></details>")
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
