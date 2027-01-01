//! Compte suspect : ce que la fiche ouverte sait déjà, et ce qui reste à lire.
//! Rien ne part d’ici. Chaque geste garde son aperçu, ses contrôles et sa
//! confirmation. Son état vient de la même décision que son propre bouton.
use super::*;
use crate::{directory::account_edit::OPTIONS, formats, studio::escape as e};

/// Un constat, son origine et le bouton qui le lit ou le relit.
struct Line {
    title: &'static str,
    text: String,
    source: &'static str,
    alert: bool,
    read: Option<(&'static str, &'static str, &'static str)>,
}
fn joined(parts: &[String], none: &str) -> String {
    if parts.is_empty() { none.into() } else { parts.join("<br>") }
}
fn items<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v[key].as_array().map_or(&[], Vec::as_slice)
}
/// Une lecture absente n’est jamais un résultat vide.
fn unread(v: &Value) -> Option<String> {
    match v["error"].as_str() {
        Some(reason) => Some(format!("Lecture impossible. {}", e(reason))),
        None => (!v.is_object()).then(|| "Non lu".into()),
    }
}

fn state(row: &Value) -> Line {
    let (enabled, locked) = (row["enabled"].as_bool(), row["locked"].as_bool());
    let word = |v: Option<bool>, yes: &str, no: &str, none: &str| match v { Some(true) => yes.to_owned(), Some(false) => no.to_owned(), None => none.to_owned() };
    let mut parts = vec![format!(
        "{} · {}",
        word(enabled, "Actif", "Désactivé", "Activation inconnue"),
        word(locked, "Verrouillé", "Non verrouillé", "Verrouillage inconnu")
    )];
    match field(row, "accountExpiry") {
        "expired" => parts.push("Compte expiré".into()),
        "soon" => parts.push("Compte qui expire sous 14 jours".into()),
        _ => (),
    }
    Line { title: "État du compte", text: joined(&parts, "–"), source: "Fiche", alert: enabled != Some(true) || locked != Some(false), read: None }
}
fn logon(row: &Value) -> Line {
    let v = &row["logonSources"];
    let replicated = match field(row, "lastLogonApprox") {
        "" => "Date répliquée absente ou illisible".to_owned(),
        date => format!("{} · date répliquée, jusqu’à quatorze jours de retard", formats::text(date)),
    };
    let text = match unread(v) {
        Some(missing) => format!("{replicated}<br>Par contrôleur · {missing}"),
        None => {
            let rows = items(v, "rows");
            let heard = rows.iter().filter(|r| r["unavailable"] != true).count();
            let latest = match field(v, "latest") { "" => "Aucune date".to_owned(), date => format!("{}, la plus récente", formats::text(date)) };
            let many = if heard > 1 { "s" } else { "" };
            format!("{latest} · {heard} contrôleur{many} lu{many} sur {}<br>{replicated}", rows.len())
        }
    };
    Line { title: "Dernière connexion", text, source: "Fiche et contrôleurs", alert: false, read: Some(("lastLogons", "", "Lire chaque contrôleur")) }
}
fn password(row: &Value) -> Line {
    let mut parts = vec![match field(row, "pwdSetAt") { "" => "–".to_owned(), date => formats::text(date) }];
    for (key, label) in [("pwdExpired", "Mot de passe expiré"), ("mustChange", "Changement exigé à la prochaine connexion"), ("pwdNever", "Mot de passe sans expiration")] {
        if row[key] == true {
            parts.push(label.into());
        }
    }
    Line { title: "Dernier changement de mot de passe", text: joined(&parts, "–"), source: "Fiche", alert: row["pwdNever"] == true, read: None }
}
fn locks(row: &Value) -> Line {
    let v = &row["recentLockouts"];
    let rows = items(v, "rows");
    let text = unread(v).unwrap_or_else(|| {
        let period = lockouts::period(v["days"].as_u64().unwrap_or(1)).unwrap_or_default();
        let mut text = match rows.len() {
            0 => format!("Aucun verrouillage visible sur {period}"),
            n => format!("{}{n} verrouillage{} sur {period}, dernier le {}", if v["limited"] == true { "Au moins " } else { "" }, if n > 1 { "s" } else { "" }, formats::text(field(&rows[0], "when"))),
        };
        let mut callers = rows.iter().map(|r| field(r, "caller")).filter(|c| !c.is_empty()).collect::<Vec<_>>();
        callers.sort_unstable();
        callers.dedup();
        if !callers.is_empty() {
            let _ = write!(text, "<br>Postes nommés · {}", e(&callers.join(", ")));
        }
        for note in lockouts::notes(v) {
            let _ = write!(text, "<br>{note}");
        }
        text
    });
    Line { title: "Verrouillages récents", text, source: "Journal Sécurité d’un contrôleur", alert: !rows.is_empty(), read: Some(("lockouts", "", "Lire les verrouillages")) }
}
fn groups(row: &Value) -> Line {
    let read = row["nested"]["key"] == "groups";
    let (known, whole) = access::recognized(row);
    let mut text = if read { String::new() } else { "Non lu".to_owned() };
    if read {
        if !whole {
            text.push_str("Partiel · ");
        }
        let names = known.iter().map(|(dn, role)| format!("{} ({role})", e(&relations::target(dn).map_or_else(|| (*dn).to_owned(), |(name, _)| name)))).collect::<Vec<_>>();
        text += &match (names.is_empty(), whole) {
            (false, _) => names.join("<br>"),
            (true, true) => "aucun groupe reconnu par SID".into(),
            (true, false) => "aucun groupe reconnu par SID dans ce qui est lu".into(),
        };
    }
    Line { title: "Groupes à privilèges reconnus par SID", text, source: "Groupes imbriqués", alert: !known.is_empty(), read: Some(("nestedGroups", "groups", "Lire les groupes imbriqués")) }
}
/// Deux familles d’options : celles qui affaiblissent la connexion, puis la délégation.
fn options(row: &Value, delegation: bool) -> Line {
    let flags = row["flags"].as_u64().and_then(|n| u32::try_from(n).ok());
    let found = OPTIONS.iter().filter(|o| match o.mask {
        0x8_0000 | 0x100_0000 => delegation,
        0x20 | 0x80 | 0x40_0000 | 0x20_0000 => !delegation,
        _ => false,
    }).filter(|o| flags.is_some_and(|f| o.enabled(f))).map(|o| o.title.to_owned()).collect::<Vec<_>>();
    let mut text = match flags {
        None => "Options illisibles. Relisez la fiche.".to_owned(),
        Some(_) => joined(&found, if delegation { "Aucune délégation approuvée par les options" } else { "Aucune option affaiblissante" }),
    };
    if delegation && flags.is_some_and(|f| f & 0x10_0000 != 0) {
        text.push_str("<br>Compte sensible, non délégable");
    }
    Line { title: if delegation { "Délégation Kerberos" } else { "Options qui affaiblissent la connexion" }, text, source: "Fiche", alert: !found.is_empty(), read: None }
}
fn control(row: &Value, acl: &Value) -> Line {
    let text = if acl["unavailable"] == true {
        "Lecture impossible. Vérifiez vos droits sur cette fiche.".to_owned()
    } else if acl.is_object() {
        // Une valeur absente reste un tiret. Les refus se lisent dans la fiche.
        let n = |v: &Value| v.as_u64().map_or_else(|| "–".to_owned(), |n| n.to_string());
        format!("Propriétaire {}<br>Autorisations · directes {}, héritées {}", e(field(acl, "owner")), n(&acl["counts"][0][0]), n(&acl["counts"][1][0]))
    } else if row["aclAt"].is_string() {
        // Le détail ne dure que le temps d’un affichage. Il a pourtant été lu.
        format!("Lu à {}. Le détail n’est pas conservé, relisez-le au besoin.", formats::text(field(row, "aclAt")))
    } else {
        "Non lu".into()
    };
    Line { title: "Propriétaire et autorisations", text, source: "Liste de contrôle de la fiche", alert: false, read: Some(("adDelegation", "", "Lire les autorisations")) }
}
fn changes(row: &Value) -> Line {
    let v = &row["authors"];
    let reads = items(v, "reads");
    let good = reads.iter().filter(|r| r["error"].is_null()).count();
    let count = reads.iter().map(|r| items(r, "rows").len()).sum::<usize>();
    let text = unread(v).unwrap_or_else(|| {
        let total = items(v, "controllers").len();
        // Un journal refusé n’a rien compté.
        if good == 0 {
            return match items(v, "reads") {
                [one] => format!("Lecture impossible. {}", e(field(one, "error"))),
                all => format!("Lecture impossible sur {} contrôleurs", all.len()),
            };
        }
        let short = |r: &Value| r["error"].is_null() && (r["covered"] != true || r["limited"] == true);
        let many = |n: usize| if n > 1 { "s" } else { "" };
        let least = if reads.iter().any(|r| r["limited"] == true) { "Au moins " } else { "" };
        let mut text = format!("{least}{count} modification{} sur {} · {good} contrôleur{} lu{} sur {total}", many(count),
            lockouts::period(v["days"].as_u64().unwrap_or(7)).unwrap_or_default(), many(good), many(good));
        if reads.iter().any(short) {
            text.push_str("<br>Partiel · un journal ne couvre pas toute la période");
        }
        text
    });
    Line { title: "Modifications récentes", text, source: "Journal Sécurité", alert: count > 0, read: Some(("adChanges", "7", "Lire qui l’a modifié")) }
}

pub(super) fn panel(out: &mut String, row: &Value, acl: &Value, pending: bool) {
    out.push_str(r#"<details class="ad-incident"><summary>Incident de sécurité</summary><p>Ce que la fiche sait de ce compte. Un clic lit une seule source. Rien n’est modifié et aucun droit effectif n’est calculé.</p><dl class="ws-grid">"#);
    for line in [state(row), logon(row), password(row), locks(row), groups(row), options(row, false), options(row, true), control(row, acl), changes(row)] {
        let _ = write!(
            out,
            r#"<div{}><dt>{}</dt><dd>{}<br><small>{}</small>"#,
            if line.alert { r#" class="ad-incident-alert""# } else { "" },
            line.title, line.text, line.source
        );
        if let Some((op, key, label)) = line.read {
            let key = if key.is_empty() { String::new() } else { format!(r#" data-key="{key}""#) };
            let _ = write!(out, r#"<br><button type="button" class="link" data-op="{op}"{key}>{label}</button>"#);
        }
        out.push_str("</dd></div>");
    }
    out.push_str("</dl><h4>Agir</h4>");
    // Un compte protégé reste hors de ce circuit, comme à l’aperçu.
    if let Some(reason) = account_edit::barrier(row) {
        let _ = write!(out, "<p>{reason}</p></details>");
        return;
    }
    if let Some((dn, _)) = access::recognized(row).0.first() {
        let name = relations::target(dn).map_or_else(|| (*dn).to_owned(), |(name, _)| name);
        let _ = write!(out, "<p>Membre de {}, un groupe à privilèges reconnu par SID. Cette console ne modifie pas ce compte. À traiter par l’administration du domaine.</p></details>", e(&name));
        return;
    }
    out.push_str(r#"<ul class="ad-incident-steps">"#);
    let line = |out: &mut String, class: &str, title: &str, reason: Option<&str>, button: &str| {
        let reason = reason.or(pending.then_some(account_edit::PENDING));
        let _ = match reason {
            Some(reason) => write!(out, r#"<li class="{class}">{title}<br><small>{reason}</small></li>"#),
            None => write!(out, r#"<li class="{class}">{button}</li>"#),
        };
    };
    line(out, "ad-accountDisable", "Désactiver le compte", account_edit::obstacle("accountDisable", row),
        r#"<button type="button" class="outline" data-op="prepareAccountDisable">Désactiver le compte…</button><br><small>Ouvre un aperçu.</small>"#);
    line(out, "ad-accountHarden", "Renforcer les options", account_edit::obstacle("accountHarden", row),
        r#"<button type="button" class="outline ad-show-options">Renforcer les options…</button><br><small>Montre le choix des options. L’aperçu vient ensuite.</small>"#);
    let direct = items(row, "groups");
    line(out, "ad-groupRemove", "Retirer d’un groupe", direct.is_empty().then_some("Aucun groupe direct visible."),
        r#"<button type="button" class="outline ad-show-groups">Retirer d’un groupe…</button><br><small>Montre les groupes directs. L’aperçu vient ensuite.</small>"#);
    out.push_str("</ul></details>");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vue(more: Value) -> String {
        let mut row = json!({"id":"00000000-0000-4000-8000-000000000001","kind":"user","name":"Camille","dn":format!("CN=Camille,OU=Essai,{}",crate::enterprise::active().scope),
            "account":"camille","enabled":true,"locked":false,"flags":512,"delegation":{"enable":true},"groups":[],"accountExpiry":"never"});
        for (k, v) in more.as_object().unwrap() {
            row[k] = v.clone();
        }
        let mut out = String::new();
        panel(&mut out, &row, &Value::Null, false);
        out
    }

    /// Ce qui n’a pas été lu, ou pas entièrement, n’est jamais donné pour vide.
    #[test]
    fn une_source_non_lue_ou_partielle_se_dit() {
        let html = vue(json!({}));
        assert_eq!(html.matches("Non lu<br>").count(), 5, "{html}");
        assert!(html.contains("Date répliquée absente ou illisible") && html.contains("Par contrôleur · Non lu"));
        for op in ["lastLogons", "lockouts", "nestedGroups", "adDelegation", "adChanges"] {
            assert!(html.contains(&format!(r#"data-op="{op}""#)), "{op}");
        }
        let html = vue(json!({"recentLockouts":{"error":"Accès <refusé>"},"flags":null,"enabled":null}));
        assert!(html.contains("Lecture impossible. Accès &lt;refusé&gt;") && html.contains("Options illisibles") && html.contains("Activation inconnue"));
        assert!(!html.contains("Aucun verrouillage") && !html.contains("prepareAccountDisable"));
        let html = vue(json!({"nested":{"key":"groups","partial":true,"direct":[],"paths":[],"verified":[],"primary":""}}));
        assert!(html.contains("Partiel · aucun groupe reconnu par SID dans ce qui est lu"));
        let html = vue(json!({"recentLockouts":{"days":7,"rows":[],"failureUnavailable":true}}));
        assert!(html.contains("Aucun verrouillage visible sur 7 jours<br>Lecture complémentaire indisponible"));
    }

    /// Un journal refusé ou trop court n’est pas « 0 modification ».
    #[test]
    fn les_modifications_disent_ce_qui_n_a_pas_ete_lu() {
        let lue = |reads: Value| vue(json!({"authors":{"days":7,"controllers":["a","b"],"complete":true,"reads":reads}}));
        let refus = json!({"source":"a","error":"Accès refusé au journal."});
        let bonne = |covered: Value, limited: bool| json!({"source":"b","rows":[{}],"covered":covered,"limited":limited});
        let html = lue(json!([refus]));
        assert!(html.contains("Lecture impossible. Accès refusé au journal.") && !html.contains("0 modification"), "{html}");
        let html = lue(json!([refus, bonne(json!(true), false)]));
        assert!(html.contains("<dd>1 modification sur 7 jours · 1 contrôleur lu sur 2") && !html.contains("Partiel"), "{html}");
        for (covered, limited) in [(json!(false), false), (Value::Null, false), (json!(true), true)] {
            let html = lue(json!([bonne(covered, limited)]));
            assert!(html.contains("Partiel · un journal ne couvre pas toute la période"), "{html}");
            assert_eq!(html.contains("Au moins 1 modification"), limited);
        }
    }

    /// Lire une autre source n’efface pas le fait que celle-ci a été lue.
    #[test]
    fn les_autorisations_lues_ne_redeviennent_pas_non_lues() {
        let html = vue(json!({"aclAt":"31/12/2026 · 10:00:00 UTC"}));
        assert_eq!(html.matches("Non lu<br>").count(), 4, "{html}");
        assert!(html.contains("Le détail n’est pas conservé"));
    }

    #[test]
    fn un_compte_protege_n_a_aucun_geste() {
        assert!(vue(json!({})).contains(r#"data-op="prepareAccountDisable""#));
        let nested = json!({"key":"groups","partial":false,"direct":["CN=Pilotage,OU=Essai,DC=x"],"paths":[],"primary":"",
            "verified":[{"id":"g1","dn":"CN=Pilotage,OU=Essai,DC=x","privileged":true}]});
        for closed in [json!({"barrier":"protected"}), json!({"barrier":"service"}), json!({"nested":nested})] {
            let html = vue(closed);
            assert!(!html.contains("prepareAccountDisable") && !html.contains("ad-show-") && html.contains("ne modifie pas") || html.contains("ne le modifie pas"), "{html}");
            assert!(!html.contains("prepareAccountDisable"));
        }
        // Un compte désactivé garde ses faits et donne la raison de chaque geste.
        let html = vue(json!({"enabled":false,"flags":514}));
        assert!(html.contains("Compte déjà désactivé.") && !html.contains("prepareAccountDisable"));
    }
}
