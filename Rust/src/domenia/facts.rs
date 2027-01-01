//! Ce qu’une fiche dit d’elle-même : où l’objet est rangé, de quand date la
//! lecture, ce qui arrive ensuite et ce qui n’a pas pu être lu.
use super::*;
use crate::studio::escape as e;

/// Rangement lisible. Le chemin complet reste juste en dessous, replié.
pub(super) fn place(dn: &str) -> String {
    let unit = relations::unit(dn);
    // L’objet peut être une unité, pas seulement un compte ou un groupe.
    if !crate::directory::branch_in_scope(dn) {
        "Hors du périmètre".into()
    } else if unit.is_empty() {
        "À la racine du périmètre".into()
    } else {
        unit
    }
}

/// Chemin complet, replié sous un libellé lisible. La page y ajoute la copie.
pub(super) fn path(dn: &str, title: &str) -> String {
    format!(
        r#"<details class="ad-dn"><summary>{}</summary><code class="ad-path">{}</code></details>"#,
        e(title),
        e(dn)
    )
}

/// Objet lié : son nom et son unité d’abord, le chemin replié ensuite. Deux
/// homonymes se distinguent sans rien déplier.
pub(super) fn named(dn: &str) -> String {
    format!(
        r#"<details class="ad-dn"><summary>{} <small>{}</small></summary><code class="ad-path">{}</code></details>"#,
        e(&relations::segment(dn)),
        e(&place(dn)),
        e(dn)
    )
}

/// Étape d’un parcours déjà déplié. Sans commande : la ligne garde son menu au clavier.
pub(super) fn step(dn: &str) -> String {
    format!(
        r#"{} <small>{}</small><br><code class="ad-path">{}</code>"#,
        e(&relations::segment(dn)),
        e(&place(dn)),
        e(dn)
    )
}

/// État d’une liste de liens : son nom et ce que la page en fait.
pub(super) fn coverage(row: &Value, key: &str) -> (&'static str, &'static str) {
    let doubt = field(row, &format!("{key}Doubt"));
    if doubt == "hidden" {
        ("masked", "Liste masquée")
    } else if row[format!("{key}Partial")] != false || !row[key].is_array() {
        ("partial", "Liste partielle")
    } else if doubt == "unproven" {
        ("unproven", "Droit de lecture non établi")
    } else {
        ("full", "Liste complète")
    }
}
pub(super) fn cover((class, text): (&str, &str)) -> String {
    format!(r#"<span class="tag ad-cover ad-cover-{class}">{text}</span>"#)
}

/// Échéances établies : celle du compte, puis celle du mot de passe.
fn deadlines(row: &Value) -> [bool; 2] {
    let known = |key: &str| matches!(field(row, key), "expired" | "soon" | "future" | "never");
    [
        known("accountExpiry"),
        known("pwdExpiry") || row["mustChange"] == true || row["pwdNever"] == true,
    ]
}
fn password_age(row: &Value) -> Option<i64> {
    crate::directory::recovery::age(field(row, "pwdStamp"))
}

/// Informations clés de la fiche restées illisibles, et leur nombre total.
fn unread(row: &Value) -> (Vec<&'static str>, usize) {
    let mut facts = match field(row, "kind") {
        "group" => vec![("membres directs", !uncertain(row, "members"))],
        _ => vec![("état du compte", row["enabled"].is_boolean())],
    };
    if row["kind"] == "user" {
        let [account, password] = deadlines(row);
        // Un âge absent est affiché « Non lu » : la fiche n’est alors pas complète.
        let password = password && (row["mustChange"] == true || password_age(row).is_some());
        facts.extend([
            ("verrouillage", row["locked"].is_boolean()),
            ("échéance du compte", account),
            ("mot de passe", password),
        ]);
    }
    facts.push(("groupes directs", !uncertain(row, "groups")));
    let total = facts.len();
    let missing = facts.into_iter().filter(|(_, read)| !read);
    (missing.map(|(name, _)| name).collect(), total)
}

/// Plus de la moitié de la fiche est illisible. Un autre compte peut la lire.
pub(super) fn blind(out: &mut String, row: &Value) {
    let (missing, total) = unread(row);
    if missing.len() * 2 > total {
        let _ = write!(
            out,
            r#"<div class="ws-alert ad-blind"><strong>Fiche peu lisible avec ce compte</strong><span>Non lu : {}. Relisez cette fiche avec un compte Windows autorisé à la consulter.</span><button class="outline" data-op="openObject" data-key="{}:{}">Relire cette fiche</button></div>"#,
            missing.join(", "),
            e(field(row, "kind")),
            e(field(row, "id"))
        );
    }
}

/// Une date affichée « 31/12/2026 à 09 h 05 UTC », rangée dans l’ordre du temps.
fn order(shown: &str) -> Option<(&str, &str, &str, &str)> {
    Some((shown.get(6..10)?, shown.get(3..5)?, shown.get(..2)?, shown.get(10..)?))
}

/// Âge du mot de passe, prochaine échéance et complétude de la fiche relue.
pub(super) fn summary(out: &mut String, row: &Value) {
    let mut line = |title: &str, value: &str| {
        let _ = write!(out, "<div><dt>{title}</dt><dd>{value}</dd></div>");
    };
    if row["kind"] == "user" {
        let age = match (row["mustChange"] == true, password_age(row)) {
            (true, _) => "À changer à la prochaine connexion".into(),
            (_, Some(0)) => "Moins d’un jour".into(),
            (_, Some(1)) => "1 jour".into(),
            (_, Some(n)) => format!("{n} jours"),
            _ => "Non lu".to_owned(),
        };
        line("Âge du mot de passe", &age);
        let mut next: Vec<_> = [("accountExpiry", "accountUntil", "Fin du compte"), ("pwdExpiry", "pwdUntil", "Fin du mot de passe")]
            .into_iter()
            .filter(|(state, ..)| matches!(field(row, state), "soon" | "future"))
            .filter_map(|(_, date, what)| Some((order(field(row, date))?, what, field(row, date))))
            .collect();
        next.sort();
        let mut text = match next.first() {
            Some((_, what, date)) => format!("{what} · {}", crate::formats::text(date)),
            None => "Aucune échéance à venir".into(),
        };
        let doubt: Vec<_> = ["échéance du compte", "mot de passe"]
            .into_iter()
            .zip(deadlines(row))
            .filter_map(|(name, read)| (!read).then_some(name))
            .collect();
        if !doubt.is_empty() {
            if next.is_empty() {
                text = "Non établie".into();
            }
            let _ = write!(text, " <small>Non lu : {}</small>", doubt.join(", "));
        }
        line("Prochaine échéance", &text);
    }
    let (missing, total) = unread(row);
    let text = if missing.is_empty() {
        "Complète".into()
    } else {
        format!("{} sur {total} informations clés lues <small>Non lu : {}</small>", total - missing.len(), missing.join(", "))
    };
    line("Lecture de la fiche", &text);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn user() -> Value {
        json!({"kind":"user","enabled":true,"locked":false,"accountExpiry":"future","accountUntil":"03/02/2027 à 10 h 00 UTC",
            "pwdExpiry":"soon","pwdUntil":"04/01/2027 à 08 h 30 UTC","pwdStamp":"1","mustChange":false,
            "groups":[],"groupsPartial":false})
    }
    fn page(row: &Value) -> String {
        let mut out = String::new();
        summary(&mut out, row);
        out
    }

    #[test]
    fn the_nearest_deadline_wins_across_years_and_unknown_dates_are_named() {
        let mut row = user();
        assert!(page(&row).contains("Fin du mot de passe"));
        row["accountUntil"] = json!("31/12/2026 à 23 h 00 UTC");
        assert!(page(&row).contains("Fin du compte"));
        row["accountExpiry"] = json!("unknown");
        let html = page(&row);
        assert!(html.contains("Fin du mot de passe") && html.contains("Non lu : échéance du compte"));
        row["pwdExpiry"] = json!("never");
        assert!(page(&row).contains("Non établie"));
        row["accountExpiry"] = json!("never");
        assert!(page(&row).contains("Aucune échéance à venir"));
        // L’option du compte suffit, même quand la date calculée manque.
        row["pwdExpiry"] = json!("unknown");
        assert!(page(&row).contains("Non établie"));
        row["pwdNever"] = json!(true);
        assert!(page(&row).contains("Aucune échéance à venir"));
    }

    #[test]
    fn an_absent_value_is_never_an_age_or_a_complete_card() {
        let mut row = user();
        row["pwdStamp"] = json!("");
        let html = page(&row);
        assert!(html.contains("<dt>Âge du mot de passe</dt><dd>Non lu</dd>"));
        assert!(html.contains("4 sur 5 informations clés lues <small>Non lu : mot de passe</small>"), "{html}");
        // L’échéance, elle, a bien été lue.
        assert!(html.contains("Fin du mot de passe") && !html.contains("</time> <small>Non lu"), "{html}");
        row["pwdStamp"] = json!("1");
        assert!(page(&row).contains("<dt>Lecture de la fiche</dt><dd>Complète</dd>"));
        let seen = |row: &Value| {
            let mut out = String::new();
            blind(&mut out, row);
            out
        };
        row["groupsDoubt"] = json!("hidden");
        row["locked"] = Value::Null;
        assert!(page(&row).contains("3 sur 5 informations clés lues"));
        assert_eq!(seen(&row), "");
        row["enabled"] = Value::Null;
        assert!(seen(&row).contains("Non lu : état du compte, verrouillage, groupes directs."));
        assert_eq!(coverage(&row, "groups").0, "masked");
    }

    #[test]
    fn a_linked_object_shows_its_name_and_unit_before_its_path() {
        let scope = &crate::enterprise::active().scope;
        let html = named(&format!(r"CN=Équipe\, Nord,OU=Accueil,OU=Utilisateurs,{scope}"));
        assert!(html.contains("<summary>Équipe, Nord <small>Utilisateurs › Accueil</small></summary>"), "{html}");
        assert!(named(&format!("CN=Seul,{scope}")).contains("À la racine du périmètre"));
        assert_eq!(place(&format!("OU=Essais,{scope}")), "À la racine du périmètre");
        assert_eq!(place(&format!("OU=Accueil,OU=Utilisateurs,{scope}")), "Utilisateurs");
        assert_eq!(place("OU=Essais,DC=ailleurs,DC=invalid"), "Hors du périmètre");
        assert!(named("CN=Voisin,OU=Ailleurs,DC=ailleurs,DC=invalid").contains("<summary>Voisin <small>Hors du périmètre</small>"));
    }
}
