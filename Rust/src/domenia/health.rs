//! Instantané de lecture, écarté après ce rendu.
use super::*;
use crate::studio::escape as e;

pub(super) fn read(input: &Value, query: &mut Read) -> Data {
    if input != &json!({"op":"adHealth"}) {
        return Err(STALE.into());
    }
    let mut health = query(&json!({"action":"DirectoryHealth"}))?;
    if !health["pdcKnown"].is_boolean()
        || !health["rows"].as_array().is_some_and(|rows| {
            (1..=16).contains(&rows.len())
                && rows.iter().all(|v| {
                    !field(v, "source").is_empty()
                        && v["ms"].is_u64()
                        && v["available"].is_boolean()
                })
        })
    {
        return Err(INVALID.into());
    }
    health["at"] = json!(stamp());
    Ok(health)
}

fn state(value: &Value) -> &'static str {
    match value.as_bool() {
        Some(true) => "Oui",
        Some(false) => "Non",
        None => "Inconnu",
    }
}

pub(super) fn panel(out: &mut String, health: &Value) {
    let rows = health["rows"].as_array();
    let open = if rows.is_some() { " open" } else { "" };
    let _ = write!(
        out,
        r#"<details class="card ad-health"{open}><summary>État des contrôleurs</summary><div class="actions"><button type="button" class="outline" data-op="adHealth">Lire l’état des contrôleurs</button><small>Lecture RootDSE · jusqu’à 16 contrôleurs du domaine identifiés par Windows.</small></div>"#
    );
    if let Some(rows) = rows {
        let _ = write!(
            out,
            r#"<p role="status">Relevé du {}</p><div class="ws-scroll"><table><thead><tr><th>Source</th><th>Contrôleur</th><th>Synchronisé</th><th>Catalogue global prêt</th><th>Heure déclarée</th><th>Écart avec ce poste</th><th>Durée de lecture</th></tr></thead><tbody>"#,
            e(field(health, "at"))
        );
        for (i, row) in rows.iter().enumerate() {
            let pdc = health["pdc"]
                .as_str()
                .is_some_and(|p| p.eq_ignore_ascii_case(field(row, "source")));
            let role = match (i, pdc) {
                (0, true) => "Session et PDC",
                (0, false) => "Session",
                (_, true) => "Émulateur PDC",
                _ => "Domaine",
            };
            let _ = write!(
                out,
                r#"<tr><th scope="row">{role}</th><td>{}</td>"#,
                e(field(row, "source"))
            );
            if row["available"] == true {
                let clock = match field(row, "clock") {
                    "" => "Inconnue",
                    value => value,
                };
                let _ = write!(
                    out,
                    "<td>{}</td><td>{}</td><td>{}</td>",
                    state(&row["sync"]),
                    state(&row["catalog"]),
                    e(clock)
                );
            } else {
                out.push_str(r#"<td colspan="3">Lecture indisponible · état inconnu</td>"#);
            }
            match row["skew"].as_i64() {
                Some(diff) => {
                    let _ = write!(out, "<td>{diff:+} s</td>");
                }
                None => out.push_str("<td>Inconnu</td>"),
            }
            let _ = write!(out, "<td>{} ms</td></tr>", row["ms"]);
        }
        out.push_str("</tbody></table></div>");
        if health["pdcKnown"] != true {
            out.push_str("<p>PDC non identifié.</p>");
        }
        if health["locatorComplete"] != true {
            out.push_str("<p>Liste des contrôleurs incomplète.</p>");
        }
        let unavailable = rows.iter().filter(|v| v["available"] != true).count();
        let unsynced = rows.iter().filter(|v| v["sync"] == false).count();
        let drift = rows
            .iter()
            .filter(|v| v["skew"].as_i64().is_some_and(|s| s.unsigned_abs() >= 60))
            .count();
        let _=write!(out,"<p>{unavailable} indisponibles · {unsynced} non synchronisés · {drift} écarts d’au moins une minute avec ce poste.</p>");
        out.push_str("<small>Chaque serveur déclare son propre état. La durée inclut la connexion LDAP. Ce relevé ne vérifie ni les partenaires de réplication ni les services Windows.</small>");
    }
    out.push_str("</details>");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn health_snapshot_is_manual_ephemeral_and_has_no_target_input() {
        let mut state = State::default();
        let no_read = &mut |_: &Value| -> Data { panic!("Lecture automatique") };
        let open = json!({"op":"open"});
        let start = state.run(&open, &[], &[], no_read).unwrap();
        assert!(field(&start, "html").contains(r#"<details class="card ad-health">"#));
        assert!(state
            .run(&json!({"op":"adHealth","server":"x"}), &[], &[], no_read)
            .is_err());
        let data=state.run(&json!({"op":"adHealth"}),&[],&[],&mut |req|{
            assert_eq!(req,&json!({"action":"DirectoryHealth"}));
            Ok(json!({"rows":[{"source":"dc.example.test","ms":42,"available":true,"sync":true,"catalog":null,"clock":null}],"pdcKnown":false}))
        }).unwrap();
        let html = field(&data, "html");
        for expected in [
            "dc.example.test",
            "42 ms",
            "PDC non identifié",
            "Inconnu",
            "<td>Oui</td>",
        ] {
            assert!(html.contains(expected), "{expected}");
        }
        assert!(data.get("health").is_none());
        assert!(!state
            .run(&open, &[], &[], no_read)
            .unwrap()
            .to_string()
            .contains("dc.example.test"));
    }
}
