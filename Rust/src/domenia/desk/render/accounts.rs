//! La copie active reste la seule source du bilan. Une ancienne copie peut
//! décrire une alerte déjà résolue, ou une autre identité sous le même nom.
use super::*;
use crate::directory::group_lifecycle::guid;
use crate::domenia::selection::report::{alert_flags, ALERTS};

fn incomplete(row: &Value) -> bool {
    let known = |key| matches!(field(row, key), "expired" | "soon" | "future" | "never");
    !row["enabled"].is_boolean()
        || row["kind"] == "user"
            && (!row["locked"].is_boolean()
                || !row["pwdExpired"].is_boolean()
                || !row["mustChange"].is_boolean()
                || !known("accountExpiry")
                || !known("pwdExpiry"))
}

pub(super) fn filter(
    s: &mut String,
    rows: &[Value],
    filtered: &mut Vec<(usize, &Value)>,
    selected: &str,
) {
    // Contrôler l'identité sur toute la copie, avant le filtre par nom.
    let mut ids = BTreeMap::<String, usize>::new();
    for row in rows {
        *ids.entry(field(row, "id").to_ascii_lowercase())
            .or_default() += 1;
    }
    let mut totals = [0usize; ALERTS.len()];
    let (mut accounts, mut affected, mut unknown, mut rejected) = (0, 0, 0, 0);
    let category = selected.parse::<usize>().ok().filter(|&n| n < ALERTS.len());
    filtered.retain(|&(_, row)| {
        if !matches!(field(row, "kind"), "user" | "computer") {
            return selected.is_empty();
        }
        let id = field(row, "id");
        if !guid(id) || ids.get(&id.to_ascii_lowercase()) != Some(&1) {
            rejected += 1;
            return selected.is_empty();
        }
        accounts += 1;
        let flags = alert_flags(row);
        let any = flags.contains(&true);
        let missing = incomplete(row);
        affected += usize::from(any);
        unknown += usize::from(missing);
        for (total, flag) in totals.iter_mut().zip(flags) {
            *total += usize::from(flag)
        }
        match selected {
            "any" => any,
            "unknown" => missing,
            _ => category.is_none_or(|i| flags[i]),
        }
    });
    let mark = |key: &str| if selected == key { " selected" } else { "" };
    let _ = write!(
        s,
        r#"<label class="field ad-summary"><span>Comptes à traiter · {affected} sur {accounts}</span><select name="column"><option value="">Tous les objets</option><option value="any"{}>Au moins une alerte · {affected}</option>"#,
        mark("any")
    );
    for (i, (name, count)) in ALERTS.into_iter().zip(totals).enumerate() {
        let _ = write!(
            s,
            r#"<option value="{i}"{}>{name} · {count}</option>"#,
            mark(&i.to_string())
        );
    }
    let _ = write!(
        s,
        r#"<option value="unknown"{}>État incomplet · {unknown}</option></select></label>
        <small class="ad-summary">Alertes cumulables à la date du relevé. Les anciennes copies peuvent manquer d’informations. Ouvrez un objet pour vérifier son identité avant toute décision.</small>"#,
        mark("unknown")
    );
    if rejected > 0 {
        let _ = write!(
            s,
            r#"<small class="ad-summary ws-alert">Lignes exclues du bilan pour GUID absent, invalide ou répété · {rejected}</small>"#
        );
    }
}

pub(super) fn unique<'a>(snapshot: &'a Value, row: &Value) -> Option<&'a Value> {
    let id = field(row, "id");
    if !guid(id) {
        return None;
    }
    let mut matches = list(snapshot, "rows")
        .iter()
        .filter(|v| field(v, "id").eq_ignore_ascii_case(id));
    let one = matches.next()?;
    (one["kind"] == row["kind"] && matches.next().is_none()).then_some(one)
}

pub(super) fn observed(snapshot: &Value, row: &Value) -> String {
    // Les unités d’un recensement peuvent avoir été relues séparément.
    if let Some((_, parent)) = crate::directory::split_dn(field(row, "dn")) {
        if let Some(unit) = list(snapshot, "units")
            .iter()
            .find(|unit| field(unit, "dn").eq_ignore_ascii_case(parent))
        {
            return formats::at(&unit["at"]);
        }
    }
    formats::at(&snapshot["at"])
}

pub(super) fn signals(row: &Value) -> String {
    if !matches!(field(row, "kind"), "user" | "computer") {
        return String::new();
    }
    let mut labels = Vec::new();
    for (flag, label) in alert_flags(row).into_iter().zip([
        "Verrouillé",
        "Désactivé",
        "Compte expiré",
        "Mot de passe expiré",
        "Échéance sous 14 jours",
        "Changement obligatoire",
    ]) {
        if flag && label != status(row) {
            labels.push(label)
        }
    }
    if incomplete(row) {
        labels.push("État incomplet")
    }
    if labels.is_empty() {
        String::new()
    } else {
        format!(
            r#"<small class="ad-summary"> · {}</small>"#,
            labels.join(" · ")
        )
    }
}

pub(super) fn detail(s: &mut String, row: &Value) {
    if !matches!(field(row, "kind"), "user" | "computer") {
        return;
    }
    let until = field(row, "accountUntil");
    if !until.is_empty() {
        let _ = write!(
            s,
            r#"<small class="ad-summary">Échéance du compte · {}</small>"#,
            formats::text(until)
        );
    }
    if let Some(days) = row["lastLogonDays"].as_u64() {
        let _ = write!(
            s,
            r#"<small class="ad-summary">Dernière connexion approximative · {days} j avant le relevé</small>"#
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(desk: &Desk) -> String {
        let mut html = String::new();
        desk.index(&mut html, &Index::new(&[]));
        html
    }

    #[test]
    fn copy_alerts_combine_with_text_and_keep_original_identity_and_unit_date() {
        let row = json!({
            "id":"a1111111-2222-4333-8444-555555555555", "name":"Compté", "kind":"user",
            "account":"exemple", "dn":"CN=Exemple,OU=Test", "enabled":true, "locked":true,
            "accountExpiry":"soon", "pwdExpired":false, "pwdExpiry":"never", "mustChange":true,
            "accountUntil":"<date>", "lastLogonDays":12
        });
        let desk = Desk {
            doc: json!({"snapshots":[
                {"at":1, "partial":true, "units":[{"dn":"OU=Test","at":86400}], "rows":[
                    {"id":"21111111-2222-4333-8444-555555555555","name":"Autre","kind":"computer","enabled":false},
                    row
                ]},
                {"at":0, "rows":[{"id":"31111111-2222-4333-8444-555555555555","kind":"user","name":"Compte ancien","locked":true}]}
            ]}),
            text: "compte".into(),
            alerts: "5".into(),
            detail: Some(1),
            ..Default::default()
        };
        let html = render(&desk);
        for expected in [
            "Comptes à traiter · 1 sur 1",
            "Verrouillés · 1",
            "Désactivés · 0",
            "Échéance sous 14 jours · 1",
            r#"value="5" selected>Changement obligatoire · 1"#,
            "État incomplet · 0",
            "Lecture partielle",
            "Copie à actualiser",
            "02/01/1970",
            "&lt;date&gt;",
            "12 j avant le relevé",
            r#"data-op="deskItem" data-key="1""#,
            r#"data-op="deskLive" data-key="1""#,
        ] {
            assert!(html.contains(expected), "{expected}");
        }
        assert!(!html.contains("Compte ancien"));
        assert!(!html.contains("Autre"));
    }

    #[test]
    fn ambiguous_guid_is_excluded_before_search_and_old_rows_remain_unknown() {
        let mut desk = Desk {
            doc: json!({"snapshots":[{"at":1,"rows":[
                {"id":"a1111111-2222-4333-8444-555555555555","kind":"user","name":"Compte X","locked":true},
                {"id":"A1111111-2222-4333-8444-555555555555","kind":"user","name":"Autre"},
                {"id":"21111111-2222-4333-8444-555555555555","kind":"user","name":"Compte Y","enabled":true},
                {"id":"31111111-2222-4333-8444-555555555555","kind":"group","name":"Compte Z"}
            ]}]}),
            text: "compte".into(),
            alerts: "unknown".into(),
            ..Default::default()
        };
        let html = render(&desk);
        assert!(html.contains("Comptes à traiter · 0 sur 1"));
        assert!(html.contains("État incomplet · 1"));
        assert!(html.contains("GUID absent, invalide ou répété · 1"));
        assert!(html.contains("Compte Y"));
        assert!(!html.contains("Compte X"));
        assert!(!html.contains("Compte Z"));
        desk.detail = Some(0);
        desk.alerts.clear();
        assert!(!render(&desk).contains(r#"data-op="deskLive""#));
    }
}
