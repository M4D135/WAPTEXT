//! Lecture explicite sur une fiche utilisateur active. Les références AD
//! brutes ne quittent pas le pilote. Aucun ajout aux relevés enregistrés.
use super::*;
use crate::studio::escape as e;

impl State {
    pub(super) fn account_policy(&mut self, input: &Value, read: &mut Read) -> Result<(), String> {
        if input.as_object().map(|m| m.len()) != Some(1) || input["op"] != "adPolicy" {
            return Err(STALE.into());
        }
        let row = self
            .recovery_object()
            .filter(|v| v["kind"] == "user")
            .ok_or(REREAD)?;
        let object = json!({"id":row["id"],"kind":"user","name":row["name"],"dn":row["dn"],"account":row["account"]});
        let mut policy = read(&json!({"action":"DirectoryPolicy","object":object}))?;
        if policy["id"] != row["id"]
            || !matches!(
                field(&policy, "source"),
                "pso" | "domain" | "reference" | "unknown"
            )
            || policy["gpo"]["entries"]
                .as_array()
                .is_some_and(|v| v.len() > crate::directory::policy::LIMIT)
        {
            return Err(INVALID.into());
        }
        policy["at"] = json!(stamp());
        self.detail.as_mut().ok_or(REREAD)?["policy"] = policy;
        Ok(())
    }
}

fn display(value: &Value) -> String {
    match value {
        Value::Bool(v) => if *v { "Oui" } else { "Non" }.into(),
        Value::String(s) if !s.is_empty() => e(s),
        Value::Number(n) if n.is_u64() => n.to_string(),
        _ => "Indéterminé".into(),
    }
}

pub(super) fn panel(out: &mut String, row: &Value) {
    if row["kind"] != "user" {
        return;
    }
    let p = &row["policy"];
    let ready = p["id"].is_string() && p["id"] == row["id"];
    let _ = write!(
        out,
        r#"<details class="ad-policy stack"{}><summary>Stratégie du compte</summary>
      <div class="actions"><button class="outline" data-op="adPolicy">{}</button><small>Lecture seule · utilisateur et liens directs de son unité</small></div>"#,
        if ready { " open" } else { "" },
        if ready {
            "Actualiser la stratégie"
        } else {
            "Lire la stratégie"
        }
    );
    if !ready {
        out.push_str("</details>");
        return;
    }
    let title = match field(p, "source") {
        "pso" => "Stratégie affinée résultante (PSO)",
        "domain" => "Stratégie du domaine",
        "reference" => "Application indéterminée · valeurs de référence du domaine",
        _ => "Stratégie résultante indéterminée",
    };
    let _ = write!(out, "<h3>{title}</h3><small>{}</small>", e(field(p, "at")));
    if p["source"] == "reference" {
        out.push_str("<p>Aucune stratégie affinée visible. Les droits de lecture peuvent masquer le résultat.</p>")
    }
    let rules = &p["rules"];
    out.push_str("<dl>");
    for (label, v) in [
        ("Échéance du mot de passe", &p["password"]),
        ("Expiration du compte", &p["account"]),
        ("Longueur minimale", &rules["minimum"]),
        ("Complexité exigée", &rules["complexity"]),
        ("Historique des mots de passe", &rules["history"]),
        ("Durée minimale", &rules["age"]),
        ("Durée maximale", &rules["maximum"]),
    ] {
        let _ = write!(out, "<div><dt>{label}</dt><dd>{}</dd></div>", display(v));
    }
    out.push_str("</dl><h3>Stratégies de groupe liées à l’unité</h3>");
    let links = &p["gpo"];
    if let Some(inherit) = links["inherit"].as_bool() {
        out.push_str(if inherit {
            "<small>Héritage autorisé</small>"
        } else {
            "<small>Héritage bloqué pour les liens non imposés</small>"
        });
    }
    if let Some(entries) = links["entries"].as_array().filter(|a| !a.is_empty()) {
        out.push_str("<ul>");
        for item in entries.iter().take(crate::directory::policy::LIMIT) {
            let label = field(item, "label");
            let _ = write!(
                out,
                "<li>{} · {}{}</li>",
                if label.is_empty() {
                    "Nom indisponible".to_string()
                } else {
                    e(label)
                },
                if item["enabled"] == true {
                    "Lien actif"
                } else {
                    "Lien désactivé"
                },
                if item["enforced"] == true {
                    " · Imposé"
                } else {
                    ""
                }
            );
        }
        out.push_str("</ul>");
        if links["partial"] == true {
            out.push_str("<p>Liste partielle limitée aux six premiers liens.</p>")
        }
    } else {
        out.push_str("<p>Aucun lien direct visible ou lecture indisponible.</p>");
    }
    out.push_str("<small>Les liens directs ne prouvent pas l’application effective des stratégies de groupe.</small></details>");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn policy_only_on_a_fresh_user_card_and_no_paths_in_html() {
        let mut s = State::default();
        let row = json!({"kind":"user","id":"11111111-2222-4333-8444-555555555555","name":"Exemple","account":"exemple",
            "dn":format!("CN=Exemple,{}",crate::enterprise::active().scope),"enabled":true});
        let request = json!({"op":"adPolicy"});
        let mut none = |_: &Value| -> Data { panic!("Lecture inattendue") };
        for form in [
            json!({"op":"list","kind":"user"}),
            json!({"op":"peek","key":"0"}),
        ] {
            let result = s
                .run(&form, &[], &[], &mut |q| {
                    Ok(json!({"op":q["op"],"base":q["base"],"rows":[row]}))
                })
                .unwrap();
            assert!(!field(&result, "html").contains("data-op=\"adPolicy\""));
            assert!(s.run(&request, &[], &[], &mut none).is_err());
        }
        s.run(&json!({"op":"detail"}), &[], &[], &mut |_| {
            Ok(json!({"op":"detail","rows":[row]}))
        })
        .unwrap();
        assert!(s
            .run(&json!({"op":"adPolicy","filter":"*"}), &[], &[], &mut none)
            .is_err());
        assert!(s
            .run(&request, &[], &[], &mut |_| Ok(
                json!({"id":"autre","source":"pso"})
            ))
            .is_err());
        let reply=s.run(&request,&[],&[],&mut |q|{
            assert_eq!(q["action"],"DirectoryPolicy");
            assert_eq!(q["object"]["id"],row["id"]);
            assert_eq!(q["object"].as_object().unwrap().len(),5);
            Ok(json!({"id":row["id"],"source":"reference","rules":{"minimum":12},"internal":"INVISIBLE",
                    "gpo":{"entries":[{"label":"Démo <test>","enabled":true,"enforced":false}]}}))
        }).unwrap();
        let html = field(&reply, "html");
        assert!(
            html.contains("Application indéterminée")
                && html.contains("Démo &lt;test&gt;")
                && !html.contains("INVISIBLE")
        );
        s.run(&json!({"op":"saveCard"}), &[], &[], &mut |q| {
            assert_eq!(q["action"], "DirectoryRecords");
            assert!(!q.to_string().contains("INVISIBLE"));
            Ok(json!([]))
        })
        .unwrap();
    }
}
