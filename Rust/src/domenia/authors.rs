//! Qui a modifié la fiche ouverte. Un contrôleur ne garde que les gestes faits
//! chez lui : ils se lisent un par un, à la demande. Fermer ou relire la fiche
//! oublie tout.
use super::*;
use crate::{formats, studio::escape as e};

const NEED_CARD: &str = "Relisez la fiche avant de consulter le journal Sécurité.";

impl State {
    pub(super) fn authors(&mut self, input: &Value, read: &mut Read) -> Result<(), String> {
        // « 7 » lit le premier contrôleur sur sept jours, « 7/2 » le troisième de la liste.
        let key = field(input, "key");
        let (days, position) = key.split_once('/').map_or((key, None), |(d, i)| (d, Some(i)));
        let days = days.parse::<u64>().ok().filter(|d| lockouts::period(*d).is_some()).ok_or(NEED_CARD)?;
        let object = self.recovery_object().filter(|o| !field(o, "account").is_empty()).ok_or(NEED_CARD)?;
        let detail = self.detail.as_mut().ok_or(NEED_CARD)?;
        let mut query = json!({"action":"DirectoryChanges","days":days});
        for key in ["id", "dn", "kind", "account"] {
            query[key] = object[key].clone();
        }
        let mut reads = vec![];
        if let Some(i) = position {
            let before = &detail["authors"];
            let name = i.parse::<usize>().ok().and_then(|i| before["controllers"].get(i));
            query["controller"] = name.filter(|_| before["days"] == days).ok_or(STALE)?.clone();
            reads = before["reads"].as_array().cloned().unwrap_or_default();
        }
        detail["authors"] = Value::Null;
        // Un refus sur la fiche elle-même ne laisse aucun ancien résultat.
        let mut raw = match read(&query) {
            Err(reason) if reason == INVALID => return Err(reason),
            Err(reason) => {
                detail["authors"] = json!({"days":days,"error":reason});
                return Ok(());
            }
            Ok(raw) => raw,
        };
        let known = |list: &Vec<Value>| list.iter().any(|n| *n == raw["source"]);
        if raw["id"] != object["id"]
            || !raw["complete"].is_boolean()
            || !raw["controllers"].as_array().is_some_and(known)
            || query.get("controller").is_some_and(|c| !field(&raw, "source").eq_ignore_ascii_case(c.as_str().unwrap_or("")))
            || !raw["error"].is_string() && !raw["rows"].is_array()
        {
            return Err(INVALID.into());
        }
        let (controllers, complete) = (raw["controllers"].take(), raw["complete"].take());
        raw["readAt"] = json!(stamp());
        reads.retain(|r| r["source"] != raw["source"]);
        reads.push(raw);
        detail["authors"] = json!({"days":days,"controllers":controllers,"complete":complete,"reads":reads});
        Ok(())
    }

    pub(super) fn render_authors(&self, out: &mut String, row: &Value) {
        if self.recovery_object().is_none_or(|o| o["id"] != row["id"] || field(&o, "account").is_empty()) {
            return;
        }
        let view = &row["authors"];
        let days = view["days"].as_u64().unwrap_or(7);
        out.push_str(r#"<div class="ad-changes"><form class="actions"><label class="field"><span>Période des modifications</span><select name="key">"#);
        for d in [1, 3, 7, 30] {
            let selected = if d == days { " selected" } else { "" };
            let _ = write!(out, r#"<option value="{d}"{selected}>{}</option>"#, lockouts::period(d).unwrap_or_default());
        }
        out.push_str(r#"</select></label><button type="submit" class="outline" data-op="adChanges">Lire qui a modifié cet objet</button><small>Journal Sécurité · un contrôleur à la fois</small></form>"#);
        if let Some(reason) = view["error"].as_str() {
            let _ = write!(out, r#"<p class="ws-alert" role="status">Lecture impossible. {}</p>"#, e(reason));
        } else if view.is_object() {
            results(out, view, days, field(row, "id"));
        }
        out.push_str("</div>");
    }
}

fn list<'a>(view: &'a Value, key: &str) -> &'a [Value] {
    view[key].as_array().map_or(&[], Vec::as_slice)
}

fn results(out: &mut String, view: &Value, days: u64, id: &str) {
    let (names, reads) = (list(view, "controllers"), list(view, "reads"));
    let read = |name: &Value| reads.iter().find(|r| r["source"] == *name);
    let good = reads.iter().filter(|r| r["error"].is_null()).count();
    let _ = write!(
        out,
        r#"<div role="status"><strong>{good} contrôleur{} lu{} sur {}{}</strong>"#,
        if good > 1 { "s" } else { "" },
        if good > 1 { "s" } else { "" },
        names.len(),
        if view["complete"] == true { "" } else { " au moins. Liste des contrôleurs incomplète." }
    );
    let mut rows = reads
        .iter()
        .flat_map(|r| list(r, "rows").iter().map(move |row| (row, field(r, "source"))))
        .collect::<Vec<_>>();
    rows.sort_by_key(|(row, _)| std::cmp::Reverse(row["at"].as_i64()));
    let period = lockouts::period(days).unwrap_or_default();
    if good > 0 && rows.is_empty() {
        let rest = if good < names.len() { " Les autres contrôleurs n’ont pas répondu ou restent à lire." } else { "" };
        let _ = write!(out, "<p>Aucune modification visible sur {period}.{rest}</p>");
    }
    out.push_str("</div><ul class=\"ad-changes-sources\">");
    for (i, name) in names.iter().enumerate() {
        let shown = e(name.as_str().unwrap_or("–"));
        let state = match read(name) {
            None => "Non lu".to_owned(),
            Some(r) if r["error"].is_string() => format!("Lecture impossible. {}", e(field(r, "error"))),
            Some(r) => {
                let oldest = formats::text(field(r, "oldest"));
                let mut text = match list(r, "rows").len() {
                    0 => "Aucune modification lue".to_owned(),
                    1 => "1 modification lue".to_owned(),
                    n => format!("{n} modifications lues"),
                };
                // Une période que le journal ne couvre plus ne vaut pas une absence.
                match r["covered"].as_bool() {
                    Some(true) => (),
                    Some(false) => { let _ = write!(text, ". Le journal ne remonte qu’au {oldest}. Ce qui précède a été effacé."); }
                    None => text.push_str(". Début du journal non lu. Des modifications plus anciennes peuvent manquer."),
                }
                if r["limited"] == true {
                    text.push_str(" Seules les plus récentes sont lues.");
                }
                text
            }
        };
        let verb = if read(name).is_some() { "Relire" } else { "Lire" };
        let _ = write!(
            out,
            r#"<li><span class="mono">{shown}</span> · {state} <button type="button" class="link" data-op="adChanges" data-key="{days}/{i}" aria-label="{verb} {shown}">{verb}</button></li>"#
        );
    }
    out.push_str("</ul>");
    if !rows.is_empty() {
        let titles = [("at", "Date"), ("label", "Modification"), ("author", "Auteur"), ("detail", "Détail"), ("source", "Contrôleur")];
        // Un autre objet ou une autre période repart sans filtre. Un contrôleur de plus garde ceux en place.
        let mut sheet = Sheet::new("ad-modifications", "Modifications de cet objet", &titles).scope(format!("{id}/{days}")).wrap();
        for (n, (row, source)) in rows.into_iter().enumerate() {
            let cells = vec![
                feuille::date(field(row, "when")),
                json!(field(row, "label")),
                json!(field(row, "author")),
                json!(field(row, "detail")),
                json!(source.split('.').next().unwrap_or(source)),
            ];
            sheet.row(n, Value::Null, false, cells);
        }
        sheet.write(out);
    }
    out.push_str("<small>Chaque contrôleur ne garde que les modifications faites chez lui, si l’audit Windows est actif. L’absence d’une ligne ne prouve rien. Cette lecture disparaît avec la fiche.</small>");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(kind: &str) -> State {
        let row = json!({"id":"o-1","dn":"CN=Exemple,OU=Test,DC=example,DC=test","account":"exemple","name":"Exemple","kind":kind});
        let mut s = State::default();
        for op in [json!({"op":"list","kind":"all"}), json!({"op":"peek","key":"0"}), json!({"op":"detail"})] {
            s.run(&op, &[], &[], &mut |q| Ok(json!({"op":q["op"],"rows":[row]}))).unwrap();
        }
        s
    }
    fn answer(source: &str, rows: Value) -> Value {
        json!({"id":"o-1","source":source,"controllers":["dc1.example.test","dc2.example.test"],"complete":true,
            "rows":rows,"limited":false,"covered":true,"oldest":"01/12/2026 · 08:00:00 UTC"})
    }
    fn ask(s: &mut State, key: &str, reply: Data) -> Result<String, String> {
        s.run(&json!({"op":"adChanges","key":key}), &[], &[], &mut |q| {
            assert_eq!(q["action"], "DirectoryChanges");
            reply.clone()
        })
        .map(|r| field(&r, "html").to_owned())
    }

    /// Un second contrôleur s’ajoute au premier. Une autre période repart de zéro.
    #[test]
    fn les_controleurs_s_ajoutent_puis_s_oublient() {
        for kind in ["user", "computer", "group"] {
            let mut s = state(kind);
            let row = |at: i64, label: &str| json!([{"at":at,"when":"30/12/2026 · 10:00:00 UTC","label":label,"detail":null,"author":"EXEMPLE\\t.un"}]);
            let html = ask(&mut s, "7", Ok(answer("dc1.example.test", row(10, "Compte activé")))).unwrap();
            assert!(html.contains("1 contrôleur lu sur 2") && html.contains("Compte activé") && html.contains("Non lu"));
            let html = ask(&mut s, "7/1", Ok(answer("dc2.example.test", row(20, "Compte désactivé")))).unwrap();
            assert!(html.contains("2 contrôleurs lus sur 2"));
            assert!(html.find("Compte désactivé") < html.find("Compte activé"), "le plus récent d’abord");
            // Le rang appartient à la liste lue pour cette période.
            assert!(ask(&mut s, "30/1", Ok(answer("dc2.example.test", json!([])))).is_err());
            let html = ask(&mut s, "30", Ok(answer("dc1.example.test", json!([])))).unwrap();
            assert!(html.contains("Aucune modification visible sur 30 jours. Les autres contrôleurs") && !html.contains("Compte désactivé"));
            s.run(&json!({"op":"compareA"}), &[], &[], &mut |_| panic!()).unwrap();
            assert!(s.pair[0].as_ref().unwrap().get("authors").is_none());
        }
    }
    #[test]
    fn une_reponse_etrangere_est_ecartee() {
        let mut s = state("user");
        for key in ["", "2", "7/9", "7/0", "x", "7/-1"] {
            assert!(ask(&mut s, key, Ok(answer("dc1.example.test", json!([])))).is_err(), "{key}");
        }
        for (key, value) in [("id", json!("o-2")), ("source", json!("dc9.example.test")), ("rows", Value::Null), ("complete", Value::Null)] {
            let mut bad = answer("dc1.example.test", json!([]));
            bad[key] = value;
            assert!(ask(&mut s, "7", Ok(bad)).is_err(), "{key}");
        }
        ask(&mut s, "7", Ok(answer("dc1.example.test", json!([])))).unwrap();
        assert!(ask(&mut s, "7/1", Ok(answer("dc1.example.test", json!([])))).is_err(), "un autre contrôleur a répondu");
        let html = ask(&mut s, "7", Err("Compte absent.".into())).unwrap();
        assert!(html.contains("Lecture impossible. Compte absent.") && !html.contains("contrôleur lu") && !html.contains("Aucune modification"));
    }
}
