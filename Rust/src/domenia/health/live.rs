//! La vue ne reçoit que des numéros de sélection. Une navigation ou une
//! tentative consomme le choix. Le pilote requalifie toutes les sources.
use super::*;
use crate::clock::Instant;
use std::time::Duration;
pub(in crate::domenia) struct Selection {
    names: Vec<String>,
    reading: String,
    when: Instant,
}
impl Selection {
    pub(in crate::domenia) fn capture(v: &Value) -> Option<Self> {
        let names = names(v);
        let reading = v["reading"].as_str()?.to_owned();
        (!names.is_empty() && !reading.is_empty()).then(|| Self {
            names,
            reading,
            when: Instant::now(),
        })
    }
    pub(in crate::domenia) fn run(self, input: &Value, read: &mut Read) -> Data {
        self.run_at(input, read, Instant::now())
    }
    fn run_at(self, input: &Value, read: &mut Read, now: Instant) -> Data {
        let fields = input.as_object().ok_or(STALE)?;
        if now
            .checked_duration_since(self.when)
            .is_none_or(|d| d >= Duration::from_secs(120))
            || input["reading"] != self.reading
            || input["confirmed"] != "1"
            || input["op"] != "adHealthLive"
        {
            return Err(STALE.into());
        }
        let chosen = self
            .names
            .iter()
            .enumerate()
            .filter(|(i, _)| input[format!("dc{i}")] == "1")
            .map(|(_, n)| n)
            .collect::<Vec<_>>();
        if !(1..=10).contains(&chosen.len()) || fields.len() != chosen.len() + 3 {
            return Err("Choisissez entre un et dix contrôleurs et confirmez la lecture.".into());
        }
        let snapshot = checked(read(
            &json!({"action":"DirectoryHealth","approved":chosen}),
        )?)?;
        let rows = snapshot["rows"].as_array().ok_or(STALE)?;
        for dc in &chosen {
            if rows
                .iter()
                .filter(|r| {
                    // Sans réponse, la source ne porte aucun état de service.
                    field(r, "source") == *dc
                        && r["services"].is_array() == (r["available"] == true)
                })
                .count()
                != 1
            {
                return Err(STALE.into());
            }
        }
        if rows.iter().any(|r| {
            (r.get("services").is_some() || r.get("neighbors").is_some())
                && !chosen.iter().any(|c| field(r, "source") == *c)
        }) {
            return Err(STALE.into());
        }
        Ok(snapshot)
    }
}
fn names(v: &Value) -> Vec<String> {
    v["rows"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["available"] == true)
        .map(|r| field(r, "source").to_owned())
        .collect()
}
pub(super) fn panel(out: &mut String, health: &Value) {
    let choices = names(health);
    if choices.is_empty() {
        return;
    }
    out.push_str(r#"<details class="ad-health-live" open><summary>Services et réplication entrante</summary><form class="stack"><div class="actions">"#);
    let _ = write!(
        out,
        r#"<input type="hidden" name="reading" value="{}">"#,
        e(field(health, "reading"))
    );
    for (i, name) in choices.iter().enumerate() {
        let _ = write!(
            out,
            r#"<label><input type="checkbox" name="dc{i}" value="1"> {}</label>"#,
            e(name)
        );
    }
    out.push_str(r#"</div><small>Sélection valable deux minutes. Jusqu’à dix contrôleurs. La lecture peut nécessiter des droits supplémentaires.</small><label><input name="confirmed" value="1" type="checkbox" required> J’autorise la lecture des services et des partenaires de réplication des contrôleurs choisis avec le compte Annuaire.</label><button type="submit" class="outline" data-op="adHealthLive">Contrôler la sélection</button></form>"#);
    for r in health["rows"].as_array().into_iter().flatten() {
        let Some(services) = r["services"].as_array() else {
            continue;
        };
        let _ = write!(out, r#"<h4>{}</h4><dl class="ws-grid">"#, e(field(r, "source")));
        for s in services {
            let _ = write!(
                out,
                "<div><dt>{}</dt><dd>{}</dd></div>",
                e(field(s, "name")),
                e(field(s, "status"))
            );
        }
        out.push_str("</dl>");
        let Some(rows) = r["neighbors"].as_array() else {
            out.push_str(
                "<p>Réplication inconnue. Vérifiez les droits et l’accès au contrôleur.</p>",
            );
            continue;
        };
        if rows.is_empty() {
            out.push_str("<p>Aucun partenaire entrant déclaré pour la partition du domaine.</p>");
            continue;
        }
        out.push_str(r#"<div class="ws-scroll"><table><thead><tr><th>Partenaire du domaine</th><th>Dernier succès</th><th>Dernier essai</th><th>Échecs consécutifs</th><th>Code Windows</th></tr></thead><tbody>"#);
        for n in rows {
            let text = |key: &str| e(n[key].as_str().unwrap_or("Inconnu"));
            let _ = write!(
                out,
                "<tr><th>{}</th><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                text("partner"),
                text("success"),
                text("attempt"),
                e(&n["failures"].to_string()),
                e(&n["code"].to_string())
            );
        }
        out.push_str("</tbody></table></div>");
    }
    out.push_str("</details>");
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_free_target_or_implicit_consent() {
        let rows = json!({"reading":"1","rows":[{"source":"a.example.test","available":false},{"source":"b.example.test","available":true}]});
        let pick = || Selection::capture(&rows).unwrap();
        let mut v = json!({"op":"adHealthLive","reading":"1","dc0":"1","confirmed":"1"});
        for (k, val) in [
            ("dc1", "1"),
            ("server", "x"),
            ("confirmed", ""),
            ("dc0", "0"),
        ] {
            let mut bad = v.clone();
            bad[k] = json!(val);
            assert!(pick().run(&bad, &mut |_| panic!()).is_err())
        }
        let expired = pick();
        let limit = expired.when + Duration::from_secs(120);
        assert!(expired.run_at(&v, &mut |_| panic!(), limit).is_err());
        let fresh = pick();
        let before = fresh.when + Duration::from_millis(119999);
        let result=fresh.run_at(&v,&mut |q|{
 assert_eq!(q["approved"],json!(["b.example.test"]));
 Ok(json!({"pdcKnown":false,"rows":[{"ms":2,"available":true,"source":"b.example.test","services":[{"name":"Kdc","status":"En cours"}],"neighbors":[{"partner":"<n>","code":0,"failures":0}]}]}))
 },before).unwrap();
        let mut html = String::new();
        panel(&mut html, &result);
        assert!(html.contains("Kdc") && html.contains("&lt;n&gt;"));
        v["dc0"] = json!("a.example.test");
        assert!(pick().run(&v, &mut |_| panic!()).is_err())
    }

    #[test]
    fn live_form_uses_only_visible_choices_and_cannot_replay_after_a_new_reading() {
        let mut s = State::default();
        let no_read = &mut |_: &Value| -> Data { panic!("Lecture non attendue") };
        let read = json!({"op":"adHealth"});
        let sample = || {
            json!({"pdcKnown":false,"rows":[
                {"ms":3,"available":true,"source":"a.example.test"},
                {"ms":2,"available":false,"source":"b.example.test"},
                {"ms":1,"available":true,"source":"c.example.test"}
            ]})
        };
        let source = &mut |q: &Value| -> Data {
            assert_eq!(q, &json!({"action":"DirectoryHealth"}));
            Ok(sample())
        };
        let form = |result: &Value| {
            let html = field(result, "html");
            let choices = html
                .split_once(r#"<details class="ad-health-live""#)
                .unwrap()
                .1
                .split_once("</form>")
                .unwrap()
                .0;
            assert!(choices.contains(r#"<input type="checkbox" name="dc0" value="1">"#));
            assert!(choices.contains(r#"<input type="checkbox" name="dc1" value="1">"#));
            assert!(!choices.contains("dc2") && !choices.contains("b.example.test"));
            assert!(choices.contains(r#"name="confirmed" value="1" type="checkbox" required"#));
            assert!(choices.contains(r#"type="submit" class="outline" data-op="adHealthLive""#));
            let reading = choices
                .split_once(r#"name="reading" value=""#)
                .unwrap()
                .1
                .split_once('"')
                .unwrap()
                .0;
            assert!(!reading.is_empty());
            json!({"op":"adHealthLive","reading":reading,"dc1":"1","confirmed":"1"})
        };
        let run = |s: &mut State, input: &Value, read: &mut Read| s.run(input, &[], &[], read);
        let request = form(&run(&mut s, &read, source).unwrap());
        let result = run(&mut s, &request, &mut |q| {
            assert_eq!(
                q,
                &json!({"action":"DirectoryHealth","approved":["c.example.test"]})
            );
            let mut v = sample();
            v["rows"][2]["services"] = json!([{"name":"Netlogon","status":"En cours"}]);
            v["rows"][2]["neighbors"] = json!([]);
            v["rows"].as_array_mut().unwrap().reverse();
            Ok(v)
        })
        .unwrap();
        let renewed = form(&result);
        assert_ne!(request["reading"], renewed["reading"]);
        assert!(field(&result, "html").contains("Netlogon"));
        assert!(result.get("health").is_none());
        assert!(run(&mut s, &request, no_read).is_err());
        // Même une tentative invalide consomme la sélection.
        assert!(run(&mut s, &renewed, no_read).is_err());
        let request = form(&run(&mut s, &read, source).unwrap());
        run(&mut s, &json!({"op":"open"}), no_read).unwrap();
        assert!(run(&mut s, &request, no_read).is_err());
    }
}
