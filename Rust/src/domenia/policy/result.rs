//! Constat externe volontaire, conservé exclusivement sur la fiche courante.
//! Aucune commande, résolution de chemin, lecture de fichier ou requête LDAP.
use super::*;

const BAD: &str="Indiquez le poste de la fiche, la date du relevé et jusqu’à 100 noms ou GUID de stratégie, un par ligne. Ne collez pas le rapport complet.";

fn guid(s: &str) -> Option<&str> {
    let id = s
        .strip_prefix('{')
        .and_then(|v| v.strip_suffix('}'))
        .unwrap_or(s);
    crate::directory::group_lifecycle::guid(id).then_some(id)
}

fn statement(input: &Value, row: &Value) -> Data {
    if input.as_object().map(|m| m.len()) != Some(5)
        || input["op"] != "adPolicyCompare"
        || row["kind"] != "computer"
        || !eligible(row)
        || row["id"] != input["key"]
        || row["policy"]["id"] != row["id"]
        || row["policy"]["source"] != "computer"
    {
        return Err(REREAD.into());
    }
    let short = field(row, "account").strip_suffix('$').ok_or(REREAD)?;
    let machine = field(input, "machine");
    if machine.is_empty()
        || !(machine.eq_ignore_ascii_case(short) || machine.eq_ignore_ascii_case(field(row, "dns")))
    {
        return Err("Le poste du constat ne correspond pas à la fiche ouverte.".into());
    }
    let date = field(input, "date");
    let raw = input["policies"].as_str().ok_or(BAD)?;
    if !date_ok(date) || raw.len() > 16384 {
        return Err(BAD.into());
    }
    let mut list = BTreeMap::new();
    for line in raw.lines().map(str::trim).filter(|s| !s.is_empty()) {
        if line.chars().count() > 160
            || line.chars().any(|c| {
                c.is_control() || matches!(c,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            })
            || (guid(line).is_none() && (line.starts_with('{') || line.ends_with('}')))
        {
            return Err(BAD.into());
        }
        let name = guid(line).unwrap_or(line);
        list.entry(name.to_lowercase()).or_insert(name);
        if list.len() > 100 {
            return Err(BAD.into());
        }
    }
    if list.is_empty() {
        return Err(BAD.into());
    }
    Ok(json!({"machine":machine,"date":date,"items":list.into_values().collect::<Vec<_>>()}))
}

impl State {
    pub(in crate::domenia) fn compare_policy(&mut self, input: &Value) -> Result<(), String> {
        self.recovery_object().ok_or(REREAD)?;
        let row = self.detail.as_mut().ok_or(REREAD)?;
        let report = statement(input, row)?;
        row["policy"]["reported"] = report;
        Ok(())
    }
}

fn table(out: &mut String, links: &Value, reported: &Value) {
    let mut all = Vec::new();
    for (depth, level) in std::iter::once(links)
        .chain(links["parents"].as_array().into_iter().flatten())
        .enumerate()
    {
        for item in level["entries"].as_array().into_iter().flatten() {
            all.push((item, depth, status(item, level, depth)));
        }
    }
    let mut seen = BTreeSet::new();
    out.push_str(r#"<div class="ws-scroll"><table aria-label="Constat du poste et liens observés"><thead><tr><th>Constat déclaré</th><th>Rapprochement AD</th></tr></thead><tbody>"#);
    for value in reported["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        let matches = all
            .iter()
            .filter(|(link, _, _)| match guid(value) {
                Some(id) => field(link, "id").eq_ignore_ascii_case(id),
                None => field(link, "label").to_lowercase() == value.to_lowercase(),
            })
            .collect::<Vec<_>>();
        let _ = write!(out, "<tr><td>{}</td><td>", e(value));
        let ids = matches
            .iter()
            .map(|(item, _, _)| field(item, "id"))
            .collect::<BTreeSet<_>>();
        if matches.is_empty() {
            out.push_str("Aucun lien visible dans ces unités");
        } else if matches.len() > 1 && (ids.len() != 1 || ids.contains("")) {
            out.push_str("Nom ambigu · utilisez le GUID de la stratégie");
        } else {
            for (item, depth, status) in matches {
                let status = status.label();
                seen.insert(field(item, "id"));
                let origin = if *depth == 0 {
                    "Unité de la fiche".to_owned()
                } else {
                    format!("Parent · niveau {depth}")
                };
                let _ = write!(
                    out,
                    "<p>{origin} · {status} · {} <code>{}</code></p>",
                    e(field(item, "label")),
                    e(field(item, "id"))
                );
            }
        }
        out.push_str("</td></tr>");
    }
    out.push_str("</tbody></table></div>");
    let other = all
        .iter()
        .filter(|(item, _, status)| {
            matches!(*status, Status::Direct | Status::Inherited)
                && !seen.contains(field(item, "id"))
        })
        .collect::<Vec<_>>();
    if !other.is_empty() {
        let _ = write!(
            out,
            "<details><summary>Liens candidats sans correspondance certaine · {}</summary><ul>",
            other.len()
        );
        for (item, _, status) in other {
            let status = status.label();
            let _ = write!(
                out,
                "<li>{status} · {} <code>{}</code></li>",
                e(field(item, "label")),
                e(field(item, "id"))
            );
        }
        out.push_str("</ul></details>");
    }
}

pub(super) fn panel(out: &mut String, row: &Value) {
    let reported = &row["policy"]["reported"];
    let unit = crate::directory::split_dn(field(row, "dn"))
        .and_then(|(_, parent)| crate::directory::split_dn(parent))
        .map(|(rdn, _)| rdn)
        .unwrap_or("Unité non disponible");
    let attr = if reported.is_object() { " open" } else { "" };
    let _ = write!(
        out,
        r#"<details{attr}><summary>Comparer avec un constat du poste</summary><p>{} · {} · Lecture AD du {}</p><small>Relevez uniquement les stratégies ordinateur déclarées appliquées dans le rapport du poste. Le constat est déclaratif. Son absence de correspondance ne prouve aucun défaut d’application.</small>"#,
        e(field(row, "name")),
        e(unit),
        crate::formats::cell(field(&row["policy"], "at"))
    );
    if reported.is_object() {
        let _ = write!(
            out,
            "<h4>Constat externe · {} · {}</h4>",
            e(field(reported, "machine")),
            crate::formats::text(field(reported, "date"))
        );
        table(out, &row["policy"]["gpo"], reported);
    }
    let _ = write!(
        out,
        r#"<form class="stack" autocomplete="off"><div class="ws-grid"><label>Poste du rapport<input name="machine" required maxlength="255"></label><label>Date du rapport<input name="date" type="date" required></label></div><label>Noms ou GUID de stratégie · un par ligne<textarea name="policies" rows="4" maxlength="16384" required spellcheck="false"></textarea></label><div class="actions"><button type="submit" class="outline" data-key="{}" data-op="adPolicyCompare">Comparer localement</button><small>100 stratégies au maximum. La relecture ou la fermeture de cette fiche efface le constat.</small></div></form></details>"#,
        e(field(row, "id"))
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    const GUID: &str = "11111111-2222-4333-8444-555555555555";
    fn row() -> Value {
        json!({"id":GUID,"name":"Essai","account":"Essai$","dns":"essai.example.test","kind":"computer",
        "dn":format!("CN=Essai,{}",crate::enterprise::active().parent),"flags":4096,
        "policy":{"id":GUID,"source":"computer","at":"10 h","gpo":{"entries":[
            {"id":GUID,"label":"Lecture","enabled":true},
            {"id":"22222222-2222-4333-8444-555555555555","label":"Lecture","enabled":true}
        ]}}})
    }
    fn request() -> Value {
        json!({"op":"adPolicyCompare","machine":"ESSAI","date":"2024-02-29","key":GUID,
            "policies":format!("Lecture\r\nLECTURE\n{{{GUID}}}\nAutre <texte>")})
    }

    #[test]
    fn statement_checks_machine_day_guid_and_bounds() {
        let mut input = request();
        input["machine"] = json!("essai.example.test");
        assert!(statement(&input, &row()).is_ok());
        for (key, bad) in [
            ("machine", "Inconnu"),
            ("date", "2025-02-29"),
            ("date", "9999-12-30"),
            ("policies", " "),
            ("policies", "{absent}"),
            ("key", "autre"),
            ("cible", "texte"),
        ] {
            let mut input = request();
            input[key] = json!(bad);
            assert!(statement(&input, &row()).is_err(), "{key}");
        }
        input["policies"] = json!((0..101)
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join("\n"));
        assert!(statement(&input, &row()).is_err());
    }

    #[test]
    fn report_comparison_is_local_and_lost_when_the_card_closes() {
        let mut state = State::default();
        let card = row();
        let mut no_read = |_: &Value| -> Data { panic!("Comparaison sans requête") };
        state
            .run(
                &json!({"op":"list","kind":"computer"}),
                &[],
                &[],
                &mut |_| Ok(json!({"op":"list","rows":[card]})),
            )
            .unwrap();
        state
            .run(&json!({"op":"peek","key":"0"}), &[], &[], &mut no_read)
            .unwrap();
        assert!(state.run(&request(), &[], &[], &mut no_read).is_err());
        state
            .run(&json!({"op":"detail"}), &[], &[], &mut |_| {
                Ok(json!({"op":"detail","rows":[card]}))
            })
            .unwrap();
        let result = state.run(&request(), &[], &[], &mut no_read).unwrap();
        let html = field(&result, "html");
        for text in [
            "Constat externe",
            "2024-02-29",
            "Nom ambigu",
            "Lien direct actif",
            "Autre &lt;texte&gt;",
            "sans correspondance certaine · 1",
        ] {
            assert!(html.contains(text), "{text}");
        }
        assert!(!html.contains("<texte>"));
        assert_eq!(
            state.detail.as_ref().unwrap()["policy"]["reported"]["items"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
        assert!(state.current_row(0).unwrap()["policy"]["reported"].is_null());
        state
            .run(&json!({"op":"close"}), &[], &[], &mut no_read)
            .unwrap();
        assert!(state.detail.is_none());
        assert!(state.run(&request(), &[], &[], &mut no_read).is_err());
    }
}
