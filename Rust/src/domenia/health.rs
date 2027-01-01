//! Instantané de lecture, écarté après ce rendu.
use super::*;
pub(super) mod evidence;
pub(super) mod live;
mod summary;
pub(super) use summary::Series;
use summary::Tone;
use crate::studio::escape as e;

pub(super) fn read(input: &Value, query: &mut Read) -> Data {
    if input != &json!({"op":"adHealth"}) {
        return Err(STALE.into());
    }
    checked(query(&json!({"action":"DirectoryHealth"}))?)
}

fn checked(mut health: Value) -> Data {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let mut identities = BTreeSet::new();
    if !health["pdcKnown"].is_boolean()
        || !health["rows"].as_array().is_some_and(|rows| {
            (1..=16).contains(&rows.len())
                && rows.iter().all(|v| {
                    !field(v, "source").is_empty()
                        && identities.insert(field(v, "source").to_lowercase())
                        && v["ms"].is_u64()
                        && v["available"].is_boolean()
                })
        })
    {
        return Err(INVALID.into());
    }
    // Une ancienne case cochée ne désigne jamais un autre contrôleur après actualisation.
    health["reading"] = json!(NEXT.fetch_add(1, Ordering::Relaxed).to_string());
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

fn skew(row: &Value) -> Option<i64> {
    if row["available"] != true || field(row, "clock").is_empty() {
        return None;
    }
    row["skew"].as_i64()
}

fn diagnosis(out: &mut String, health: &Value, rows: &[Value]) {
    let available = rows
        .iter()
        .filter(|v| v["available"] == true)
        .collect::<Vec<_>>();
    let complete = available
        .iter()
        .filter(|v| v["sync"].is_boolean() && v["catalog"].is_boolean() && skew(v).is_some())
        .count();
    let unsynced = available.iter().filter(|v| v["sync"] == false).count();
    let catalogs = available.iter().filter(|v| v["catalog"] == true).count();
    let pdc = rows
        .iter()
        .find(|r| field(r, "source").eq_ignore_ascii_case(field(health, "pdc")));
    let incomplete = health["locatorComplete"] != true
        || health["pdcKnown"] != true
        || pdc.is_none()
        || complete != rows.len();
    let title = if incomplete {
        "Lecture partielle"
    } else {
        "Indicateurs disponibles pour les sources identifiées"
    };
    let _ = write!(
        out,
        r#"<div role="status"><strong>{title}</strong><p>Réponses · {} sur {} · Indicateurs complets · {complete} · Catalogues déclarés prêts · {catalogs}</p></div>"#,
        available.len(),
        rows.len()
    );
    if health["pdcKnown"] == true && pdc.is_none_or(|v| v["available"] != true) {
        out.push_str(r#"<p class="ws-alert">PDC identifié mais non consulté ou indisponible. Son état est inconnu.</p>"#);
    }
    if unsynced > 0 {
        let _ = write!(
            out,
            r#"<p class="ws-alert">Synchronisation non confirmée par {unsynced} contrôleur(s). Vérifiez leur état avant d’interpréter un écart entre deux lectures.</p>"#
        );
    }
    let offsets = available.iter().filter_map(|v| skew(v)).collect::<Vec<_>>();
    let drift = offsets.iter().filter(|n| n.unsigned_abs() >= 60).count();
    if offsets.len() >= 2 {
        let span = offsets
            .iter()
            .max()
            .unwrap()
            .abs_diff(*offsets.iter().min().unwrap());
        let _=write!(out,"<p>Dispersion des écarts d’horloge · {span} s sur {} réponses horodatées. Les mesures sont successives.</p>",offsets.len());
    }
    if drift > 0 {
        let same_way = offsets.iter().all(|n| *n >= 60) || offsets.iter().all(|n| *n <= -60);
        let advice = if same_way && offsets.len() > 1 {
            "Les écarts vont tous dans le même sens. Vérifiez aussi l’heure de ce poste."
        } else {
            "Vérifiez les sources de temps et l’heure du poste."
        };
        let _ = write!(
            out,
            r#"<p class="ws-alert">Écart d’au moins une minute sur {drift} réponses. {advice}</p>"#
        );
    }
    if catalogs == 0 {
        out.push_str("<p>Aucun catalogue prêt confirmé. Ce relevé ne précise pas quels contrôleurs devraient assurer ce rôle.</p>");
    }
}

fn role(health: &Value, i: usize, row: &Value) -> &'static str {
    let pdc = field(health, "pdc").eq_ignore_ascii_case(field(row, "source"));
    match (i, pdc) {
        (0, true) => "Session et PDC",
        (0, false) => "Session",
        (_, true) => "Émulateur PDC",
        _ => "Domaine",
    }
}

/// Une ligne par contrôleur. Le détail reste replié, les changements depuis le relevé précédent aussi.
fn controllers(out: &mut String, health: &Value, rows: &[Value], series: &Series) {
    let now = crate::clock::utc().unix_timestamp();
    let failing = rows.iter().filter(|r| !series.repeated(field(r, "source")).is_empty()).count();
    let _ = write!(
        out,
        r#"<div class="ad-dcs"><div class="actions"><p role="status">Relevé du {}</p>"#,
        crate::formats::text(field(health, "at"))
    );
    if failing > 0 {
        let _ = write!(
            out,
            r#"<label class="check"><input type="checkbox" class="ad-dc-repeated">Échecs répétés seulement · {}</label>"#,
            plural(failing, "contrôleur", "contrôleurs")
        );
    }
    out.push_str("</div>");
    for (i, row) in rows.iter().enumerate() {
        let source = field(row, "source");
        let line = summary::line(row, now);
        let (class, word) = match line.tone {
            Tone::Ok => (" ok", "Rien à signaler"),
            Tone::Unknown => ("", "Incomplet"),
            Tone::Warn => (" warn", "À vérifier"),
            Tone::Bad => (" bad", "En défaut"),
        };
        let changes = if row["available"] == true { series.changes(source) } else { series.silent(source) };
        let repeated = series.repeated(source);
        let _ = write!(
            out,
            r#"<details class="ad-dc{}"><summary><span class="tag{class}">{word}</span> <strong>{}</strong> <small>{}</small><span class="ad-dc-line">{}</span>{}</summary>"#,
            if repeated.is_empty() { "" } else { " ad-dc-failing" },
            e(source),
            role(health, i, row),
            e(&line.text),
            if changes.is_empty() {
                String::new()
            } else {
                format!(r#" <span class="tag blue">{}</span>"#, plural(changes.len(), "changement", "changements"))
            }
        );
        let kept = series.count(source);
        let _ = write!(
            out,
            "<p>{}</p>",
            match (kept, changes.is_empty()) {
                (0, _) => "Aucun relevé de cette session pour ce contrôleur.".into(),
                (1, _) => "Premier relevé de cette session. Relisez pour voir une évolution.".into(),
                (n, true) => format!("Aucun changement depuis le relevé précédent · {n} relevés gardés, dix au plus"),
                (n, false) => format!("Depuis le relevé précédent · {n} relevés gardés, dix au plus"),
            }
        );
        if !changes.is_empty() || !repeated.is_empty() {
            out.push_str("<ul>");
            for text in &changes {
                let _ = write!(out, "<li>{}</li>", e(text));
            }
            // Sans nouvelle lecture des partenaires, l’échec est celui d’avant.
            let read = row["available"] == true && row["neighbors"].is_array();
            for (partner, n) in &repeated {
                let was = if read { "" } else { " non relue. Elle était" };
                let _ = write!(out, "<li>Réplication depuis {}{was} en échec sur {n} relevés de suite</li>", e(partner));
            }
            out.push_str("</ul>");
        }
        live::detail(out, row);
        out.push_str("</details>");
    }
    out.push_str("</div>");
}

pub(super) fn panel(out: &mut String, health: &Value, series: &Series) {
    let rows = health["rows"].as_array();
    let open = if rows.is_some() { " open" } else { "" };
    let _ = write!(
        out,
        r#"<details class="card ad-health"{open}><summary>État des contrôleurs</summary><div class="actions"><button type="button" class="outline" data-op="adHealth">Lire l’état des contrôleurs</button><small>Lecture RootDSE · jusqu’à 16 contrôleurs du domaine identifiés par Windows.</small></div>"#
    );
    if let Some(rows) = rows {
        diagnosis(out, health, rows);
        controllers(out, health, rows, series);
        let _ = write!(
            out,
            r#"<details class="ad-measures"><summary>Horloges et indicateurs côte à côte</summary><div class="ws-scroll"><table aria-label="Indicateurs des contrôleurs"><thead><tr><th>Source</th><th>Contrôleur</th><th>Synchronisé</th><th>Catalogue global prêt</th><th>Heure déclarée</th><th>Écart avec ce poste</th><th>Durée de lecture</th></tr></thead><tbody>"#
        );
        for (i, row) in rows.iter().enumerate() {
            let role = role(health, i, row);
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
            match skew(row) {
                Some(diff) => {
                    let _ = write!(out, "<td>{diff:+} s</td>");
                }
                None => out.push_str("<td>Inconnu</td>"),
            }
            let _ = write!(out, "<td>{} ms</td></tr>", row["ms"]);
        }
        out.push_str("</tbody></table></div></details>");
        live::panel(out, health);
        if health["pdcKnown"] != true {
            out.push_str("<p>PDC non identifié.</p>");
        }
        if health["locatorComplete"] != true {
            out.push_str("<p>Liste des contrôleurs incomplète.</p>");
        }
        out.push_str("<small>Chaque serveur déclare son propre état. Les durées du tableau incluent la connexion LDAP. Le contrôle des services et des partenaires de réplication nécessite une sélection et une confirmation distinctes.</small>");
        evidence::panel(out, health, rows);
    }
    out.push_str("</details>");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unavailable_sources_do_not_supply_measurements_and_duplicate_names_are_rejected() {
        let mut h = json!({"locatorComplete":false,"pdcKnown":true,"pdc":"inconnu","rows":[
            {"source":"un","available":true,"ms":30,"sync":true,"catalog":true,"skew":62,"clock":"heure"},
            {"source":"deux","available":true,"ms":31,"sync":false,"catalog":false,"skew":64,"clock":"heure"},
            {"source":"trois","available":false,"ms":36,"sync":false,"catalog":true,"clock":"ancienne","skew":-500}
        ]});
        let mut out = String::new();
        panel(&mut out, &h, &Series::default());
        for text in [
            "Lecture partielle",
            "PDC identifié mais",
            "Synchronisation non confirmée par 1",
            "Dispersion des écarts d’horloge · 2 s",
            "même sens",
            "Catalogues déclarés prêts · 1",
        ] {
            assert!(out.contains(text), "{text}");
        }
        assert!(!out.contains("-500") && !out.contains("ancienne"));
        h["rows"][2]["source"] = json!("UN");
        assert!(read(&json!({"op":"adHealth"}), &mut |_| Ok(h.clone())).is_err());
    }

    #[test]
    fn un_echec_ancien_n_est_pas_dit_present() {
        let failing = json!({"at":"r","rows":[{"source":"un","available":true,"ms":1,"services":[],
            "neighbors":[{"partner":"deux","failures":3,"code":5}]}]});
        let mut series = Series::default();
        series.push(&failing);
        series.push(&failing);
        let show = |row: Value, series: &Series| {
            let mut out = String::new();
            controllers(&mut out, &json!({"at":"r"}), &[row], series);
            out
        };
        let now = "depuis deux en échec sur 2 relevés de suite";
        assert!(show(failing["rows"][0].clone(), &series).contains(now));
        for row in [json!({"source":"un","available":true,"ms":1}), json!({"source":"un","available":false,"ms":1})] {
            let out = show(row, &series);
            assert!(!out.contains(now) && out.contains("depuis deux non relue"), "{out}");
        }
    }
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
