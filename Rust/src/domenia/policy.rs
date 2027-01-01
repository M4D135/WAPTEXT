//! Lecture explicite sur une fiche de compte active. Les références AD
//! brutes ne quittent pas le pilote. Aucun ajout aux relevés enregistrés.
mod result;
use super::*;
use crate::studio::escape as e;

impl State {
    pub(super) fn account_policy(&mut self, input: &Value, read: &mut Read) -> Result<(), String> {
        if input.as_object().map(|m| m.len()) != Some(1) || input["op"] != "adPolicy" {
            return Err(STALE.into());
        }
        let row = self.recovery_object().filter(eligible).ok_or(REREAD)?;
        let object = json!({"id":row["id"],"kind":row["kind"],"name":row["name"],"dn":row["dn"],"account":row["account"]});
        self.detail.as_mut().ok_or(REREAD)?["policy"] = Value::Null;
        let mut policy = read(&json!({"action":"DirectoryPolicy","object":object}))?;
        if policy["id"] != row["id"]
            || !matches!(
                (field(&row, "kind"), field(&policy, "source")),
                ("user", "pso" | "domain" | "reference" | "unknown") | ("computer", "computer")
            )
            || policy["gpo"]["entries"]
                .as_array()
                .is_some_and(|v| v.len() > crate::directory::policy::LIMIT)
            || policy["gpo"]["parents"].as_array().is_some_and(|levels| {
                levels.len() >= crate::directory::policy::LEVELS
                    || levels.iter().any(|v| {
                        v["entries"]
                            .as_array()
                            .is_some_and(|entries| entries.len() > crate::directory::policy::LIMIT)
                    })
            })
        {
            return Err(INVALID.into());
        }
        policy["at"] = json!(stamp());
        self.detail.as_mut().ok_or(REREAD)?["policy"] = policy;
        Ok(())
    }
}

fn eligible(row: &Value) -> bool {
    match field(row, "kind") {
        "user" => true,
        "computer" => {
            field(row, "account").ends_with('$')
                && row["flags"]
                    .as_u64()
                    .and_then(|v| u32::try_from(v).ok())
                    .is_some_and(|n| {
                        crate::directory::policy::computer_in_scope(field(row, "dn"), n)
                    })
        }
        _ => false,
    }
}

fn display(value: &Value) -> String {
    match value {
        Value::Bool(v) => if *v { "Oui" } else { "Non" }.into(),
        Value::String(s) if !s.is_empty() => crate::formats::text(s),
        Value::Number(n) if n.is_u64() => n.to_string(),
        _ => "Indéterminé".into(),
    }
}

pub(super) fn panel(out: &mut String, row: &Value) {
    if !eligible(row) {
        return;
    }
    let p = &row["policy"];
    let ready = p["id"].is_string() && p["id"] == row["id"];
    let _ = write!(
        out,
        r#"<details class="ad-policy stack"{}><summary>Stratégie du compte</summary>
      <div class="actions"><button class="outline" data-op="adPolicy">{}</button><small>Lecture seule · compte et unités parentes du périmètre</small></div>"#,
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
    if row["kind"] == "computer" {
        let _=write!(out,"<p>Poste · {} · Les liens des unités sont lus dans l’annuaire. Cette lecture ne contacte pas le poste.</p>",crate::formats::text(field(p,"at")));
    } else {
        password_rules(out, p);
    }
    out.push_str("<h3>Stratégies de groupe liées à l’unité</h3>");
    let links = &p["gpo"];
    coverage(out, links);
    show_links(out, links, false);
    if let Some(parents) = links["parents"].as_array().filter(|v| !v.is_empty()) {
        let _ = write!(
            out,
            "<details><summary>Héritage · {} unités parentes</summary>",
            parents.len()
        );
        for (i, parent) in parents.iter().enumerate() {
            let _ = write!(out, "<h4>Unité parente · niveau {}</h4>", i + 1);
            show_links(out, parent, true);
        }
        out.push_str("</details>");
    }
    if row["kind"] == "computer" {
        result::panel(out, row);
    }
    out.push_str("<small>Lecture limitée aux unités du périmètre. Les filtres de sécurité, le poste, le site et le résultat effectif des stratégies ne sont pas évalués.</small></details>");
}

fn password_rules(out: &mut String, p: &Value) {
    let title = match field(p, "source") {
        "pso" => "Stratégie affinée résultante (PSO)",
        "domain" => "Stratégie du domaine",
        "reference" => "Application indéterminée · valeurs de référence du domaine",
        _ => "Stratégie résultante indéterminée",
    };
    let _ = write!(out, "<h3>{title}</h3><small>{}</small>", crate::formats::text(field(p, "at")));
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
    out.push_str("</dl>");
    if ["minimum", "history", "complexity", "age", "maximum"]
        .iter()
        .any(|k| rules[*k].is_null())
    {
        out.push_str(r#"<p class="ws-alert">Règles de mot de passe incomplètes. Une valeur inconnue ne vaut pas zéro.</p>"#);
    }
}

#[derive(Clone, Copy)]
enum Status {
    Direct,
    Inherited,
    Blocked,
    Disabled,
    Unknown,
}
impl Status {
    fn label(self) -> &'static str {
        match self {
            Self::Direct => "Lien direct actif",
            Self::Inherited => "Héritage possible",
            Self::Blocked => "Héritage bloqué",
            Self::Disabled => "Lien désactivé",
            Self::Unknown => "État indéterminé",
        }
    }
}

fn status(item: &Value, level: &Value, depth: usize) -> Status {
    match (
        item["enabled"].as_bool(),
        item["enforced"].as_bool(),
        level["passes"].as_bool(),
    ) {
        (Some(false), _, _) => Status::Disabled,
        (Some(true), _, _) if depth == 0 => Status::Direct,
        (Some(true), Some(true), _) | (Some(true), _, Some(true)) => Status::Inherited,
        (Some(true), Some(false), Some(false)) => Status::Blocked,
        _ => Status::Unknown,
    }
}

/// Stratégies traitées par un poste, face aux liens lus pour ses unités. Un écart reste à vérifier :
/// le domaine, le site et les filtres de sécurité ne sont pas lus ici.
pub(crate) fn gaps(read: &Value, links: &Value) -> Value {
    let rows = |key: &str| read[key].as_array().map_or(&[][..], Vec::as_slice);
    if read["processed"].is_null() && rows("applied").is_empty() && rows("skipped").is_empty() {
        return json!({"unavailable":"Le poste ne garde la trace d’aucun traitement. Il n’y a rien à comparer."});
    }
    let mut partial = !links.is_object() || links["limited"] == true || read["truncated"] == true;
    let mut found: Vec<(&Value, Status)> = Vec::new();
    for (depth, level) in std::iter::once(links).chain(links["parents"].as_array().into_iter().flatten()).enumerate() {
        partial |= level["unavailable"] == true || level["partial"] == true || !level["entries"].is_array();
        found.extend(level["entries"].as_array().into_iter().flatten().map(|item| (item, status(item, level, depth))));
    }
    // Un héritage non confirmé reste possible : seul un lien bloqué ou désactivé n’est pas attendu.
    let expected = |s: Status| !matches!(s, Status::Blocked | Status::Disabled);
    let link = |id: &str| {
        let own = || found.iter().filter(|(x, _)| field(x, "id").eq_ignore_ascii_case(id)).map(|(_, s)| *s);
        own().find(|s| expected(*s)).or_else(|| own().next())
    };
    let (mut out, mut known) = (Vec::new(), BTreeSet::new());
    for (list, applied) in [("applied", true), ("skipped", false)] {
        for p in rows(list) {
            // La stratégie locale du poste n’a pas de lien dans l’annuaire.
            let Some(id) = p["guid"].as_str() else { continue };
            known.insert(id.to_lowercase());
            let seen = link(id);
            let note = match (applied, seen.map(expected)) {
                (true, Some(true)) => "",
                (true, Some(false)) => "Appliquée, alors que ce lien n’est pas actif.",
                (true, None) => "Aucun lien dans les unités lues. Elle peut venir du domaine ou du site.",
                (false, Some(true)) => "Liée, mais écartée par le poste.",
                (false, _) => continue,
            };
            out.push(json!({"name":p["name"],"applied":applied,"link":seen.map(Status::label),"gap":!note.is_empty(),"note":note}));
        }
    }
    // Une lecture coupée ne prouve pas l’absence d’une stratégie.
    for (item, s) in found.iter().filter(|_| read["truncated"] != true) {
        if expected(*s) && known.insert(field(item, "id").to_lowercase()) {
            let note = if matches!(s, Status::Unknown) {
                "Liée plus haut, héritage non confirmé. Absente du dernier traitement."
            } else {
                "Liée, mais absente du dernier traitement."
            };
            out.push(json!({"name":item["label"].as_str().unwrap_or("Nom non lu"),"applied":false,"link":s.label(),"gap":true,"note":note}));
        }
    }
    json!({"partial":partial,"rows":out})
}

fn coverage(out: &mut String, links: &Value) {
    if !links.is_object() {
        return;
    }
    let levels = std::iter::once(links).chain(links["parents"].as_array().into_iter().flatten());
    let (mut direct, mut inherited, mut blocked, mut disabled, mut unknown) = (0, 0, 0, 0, 0);
    let mut gaps = 0;
    for (i, level) in levels.enumerate() {
        if level["unavailable"] == true || !level["entries"].is_array() {
            gaps += 1;
            continue;
        }
        if level["partial"] == true || !level["inherit"].is_boolean() {
            gaps += 1;
        }
        for item in level["entries"].as_array().into_iter().flatten() {
            match status(item, level, i) {
                Status::Direct => direct += 1,
                Status::Inherited => inherited += 1,
                Status::Blocked => blocked += 1,
                Status::Disabled => disabled += 1,
                Status::Unknown => unknown += 1,
            }
        }
    }
    let _=write!(out,"<p>Liens directs actifs · {direct} · Héritage possible · {inherited} · Bloqués · {blocked} · Désactivés · {disabled} · Indéterminés · {unknown}</p>");
    if gaps > 0 || unknown > 0 || links["limited"] == true {
        let _ = write!(
            out,
            r#"<p class="ws-alert">Lecture partielle · {gaps} unités incomplètes ou indisponibles. Vérifiez le périmètre et les droits de lecture.</p>"#
        );
    }
    if links["limited"] == true {
        out.push_str("<p>Lecture limitée aux six unités les plus proches.</p>");
    }
}

fn show_links(out: &mut String, links: &Value, ancestor: bool) {
    if !links.is_object() || links["unavailable"] == true {
        out.push_str("<p>Lecture de cette unité indisponible.</p>");
        return;
    }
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
                "<li>{} · {}{}{}</li>",
                if label.is_empty() {
                    "Nom indisponible".to_string()
                } else {
                    e(label)
                },
                match item["enabled"].as_bool() {
                    Some(true) => "Lien actif",
                    Some(false) => "Lien désactivé",
                    None => "État inconnu",
                },
                if item["enforced"] == true {
                    " · Imposé"
                } else {
                    ""
                },
                if ancestor && item["enabled"] == true {
                    match (item["enforced"].as_bool(), links["passes"].as_bool()) {
                        (Some(true), Some(false)) => " · Non bloqué par l’unité inférieure",
                        (Some(false), Some(false)) => " · Héritage bloqué en aval",
                        (Some(true), None) => " · Imposé malgré un héritage indéterminé",
                        (_, Some(true)) => " · Héritage possible",
                        _ => " · Héritage indéterminé",
                    }
                } else {
                    ""
                }
            );
        }
        out.push_str("</ul>");
        if links["partial"] == true {
            let _ = write!(out, "<p>Liste incomplète. Au plus {} liens par unité, les plus forts.</p>", crate::directory::policy::LIMIT);
        }
    } else {
        out.push_str("<p>Aucun lien direct visible ou lecture indisponible.</p>");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn un_ecart_entre_le_poste_et_l_annuaire_reste_a_verifier() {
        let link = |id: &str, enabled: bool, enforced: bool| json!({"id":id,"label":format!("Lien {id}"),"enabled":enabled,"enforced":enforced});
        let links = json!({"entries":[link("a1", true, false), link("a2", false, false)],"partial":false,"inherit":null,"limited":false,"parents":[
            {"passes":null,"entries":[link("b1", true, false), link("b2", true, true), link("b3", true, false)]},
            {"passes":false,"entries":[link("c1", true, false), link("c2", true, false)]}]});
        let read = json!({"processed":"30/12/2026 08:00","truncated":false,
            "applied":[{"guid":"A1","name":"Une"},{"guid":"a2","name":"Deux"},{"guid":"b1","name":"Trois"},{"guid":"zz","name":"Domaine"},{"guid":null,"name":"Stratégie locale du poste"}],
            "skipped":[{"guid":"b2","name":"Quatre","why":"filtre"},{"guid":"c1","name":"Cinq","why":"?"}]});
        let out = gaps(&read, &links);
        let rows: Vec<_> = out["rows"].as_array().unwrap().iter().map(|r| (r["name"].as_str().unwrap(), r["gap"] == true, r["note"].as_str().unwrap())).collect();
        assert_eq!(rows, [
            ("Une", false, ""),
            ("Deux", true, "Appliquée, alors que ce lien n’est pas actif."),
            // Le poste prouve l’héritage que l’annuaire n’a pas confirmé.
            ("Trois", false, ""),
            ("Domaine", true, "Aucun lien dans les unités lues. Elle peut venir du domaine ou du site."),
            ("Quatre", true, "Liée, mais écartée par le poste."),
            ("Lien b3", true, "Liée plus haut, héritage non confirmé. Absente du dernier traitement."),
        ]);
        assert_eq!(out["partial"], false);
        // Une unité refusée ou une liste coupée rend la comparaison partielle, sans annoncer d’absence.
        let mut cut = read.clone();
        cut["truncated"] = json!(true);
        let out = gaps(&cut, &links);
        assert_eq!((&out["partial"], out["rows"].as_array().unwrap().len()), (&json!(true), 5));
        assert_eq!(gaps(&read, &json!({"entries":[],"partial":false,"limited":false,"parents":[{"unavailable":true}]}))["partial"], true);
        // Sans aucune trace de traitement, rien ne se compare : tout paraîtrait en écart.
        assert!(gaps(&json!({"processed":null,"applied":[],"skipped":[]}), &links)["unavailable"].is_string());
    }
    #[test]
    fn computer_shows_only_group_policy_with_partial_and_unreadable_levels() {
        let mut row = json!({"id":"poste","kind":"computer","account":"Poste$","flags":4096,
            "dn":format!("CN=Poste,{}",crate::enterprise::active().parent),
            "policy":{"id":"poste","source":"computer","password":"NE PAS AFFICHER",
            "gpo":{"entries":[{"enabled":true,"label":"Direct"}],"inherit":false,"limited":true,
                "parents":[{"unavailable":true},{"passes":false,"inherit":true,"entries":[
                    {"enabled":true,"enforced":false,"label":"Bloqué"},
                    {"enabled":true,"enforced":true,"label":"Imposé"},
                    {"enabled":false,"enforced":false,"label":"Désactivé"}]}]}}});
        let mut out = String::new();
        panel(&mut out, &row);
        for text in [
            "ne contacte pas le poste",
            "Liens directs actifs · 1",
            "Héritage possible · 1",
            "Bloqués · 1",
            "Désactivés · 1",
            "Lecture partielle",
            "six unités",
        ] {
            assert!(out.contains(text), "{text}");
        }
        assert!(!out.contains("NE PAS AFFICHER") && !out.contains("Longueur minimale"));
        row["flags"] = json!(8192);
        out.clear();
        panel(&mut out, &row);
        assert!(out.is_empty());
    }

    #[test]
    fn blocked_enforced_and_disabled_links_do_not_claim_effective_rights() {
        let mut html = String::new();
        show_links(
            &mut html,
            &json!({"passes":false,"entries":[
            {"label":"Courant","enabled":true,"enforced":false},
            {"label":"Imposé","enabled":true,"enforced":true},
            {"label":"Désactivé","enabled":false,"enforced":false}]}),
            true,
        );
        assert_eq!(html.matches("Héritage bloqué en aval").count(), 1);
        assert_eq!(html.matches("Non bloqué").count(), 1);
        assert!(html.contains("Lien désactivé"));
        assert!(!html.contains("Héritage possible"));
    }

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
