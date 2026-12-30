//! Relire un champ technique ne demande ni valeur ni écriture. Le résultat
//! ne vit que le temps du rendu, quel que soit l’état du compte.
use super::*;

// Le mot est absent des textes de la fiche. Sa présence prouve une fuite.
const SECRET: &str = "Zinc <opale>";
const MARK: &str = "opale";

fn ask(field: &str) -> Value {
    json!({"op":"adFieldRead","field":field})
}
fn answer(state: &str, value: Value) -> Value {
    json!({"id":ID,"field":"info","schema":"usable","min":1,"max":256,"declared":1024,
        "state":state,"value":value,"write":true,"revision":true})
}
fn refused(schema: &str) -> Value {
    json!({"id":ID,"field":"info","schema":schema,"min":null,"max":null,"declared":null,
        "state":"unread","value":null,"write":null,"revision":null})
}
/// Lecture depuis une fiche neuve. Rend la page produite.
fn page(reply: Data) -> String {
    let mut s = card();
    let view = s
        .run(&ask("info"), &[], &[], &mut |_| reply.clone())
        .unwrap();
    field(&view, "html").to_owned()
}
fn result(html: &str) -> &str {
    let start = html.find(r#"<div class="ad-read-result"#).unwrap();
    &html[start..start + html[start..].find("</details>").unwrap()]
}

#[test]
fn a_single_field_is_read_without_value_plan_or_write() {
    let mut s = card();
    let before = s.detail.clone();
    let records = s.records.len();
    let mut calls = 0;
    let view = s
        .run(&ask("info"), &[], &[], &mut |q| {
            calls += 1;
            assert_eq!(
                q,
                &json!({"action":"DirectoryField","field":"info","object":target(&row())})
            );
            Ok(answer("value", json!(SECRET)))
        })
        .unwrap();
    assert_eq!(calls, 1);
    let html = field(&view, "html");
    assert!(html.contains("Zinc &lt;opale&gt;") && !html.contains(SECRET));
    for text in [
        "<code>info</code>",
        "Texte Unicode, une seule valeur",
        "1 à 256 unités UTF-16 · limite de la console, 1024 dans le schéma",
        "<strong>Valeur présente</strong>",
        "<dt>Écriture</dt><dd>Signalée</dd>",
        "Aucun blocage relevé",
        "12 unités UTF-16",
    ] {
        assert!(result(html).contains(text), "{text}");
    }
    // Aucun aperçu armé, aucune trace dans la fiche, les relevés ou la réponse.
    assert!(s.edit_plan.is_none());
    assert_eq!(s.detail, before);
    assert_eq!(s.records.len(), records);
    let mut raw = view.clone();
    raw["html"] = Value::Null;
    assert!(!raw.to_string().contains(MARK) && raw.get("fieldRead").is_none());
    assert_eq!(raw["message"], "Champ info relu. Aucune modification.");
}

#[test]
fn only_an_established_state_is_announced_as_a_success() {
    let long = answer("long", Value::Null);
    for (reply, success) in [
        (Ok(answer("value", json!(SECRET))), true),
        (Ok(long), true),
        (Ok(answer("empty", Value::Null)), true),
        (Ok(answer("hidden", Value::Null)), false),
        (Ok(answer("unknown", Value::Null)), false),
        (Ok(refused("missing")), false),
        (Err("Panne".to_owned()), false),
    ] {
        let view = card().run(&ask("info"), &[], &[], &mut |_| reply.clone()).unwrap();
        // Sans cette marque, la page affiche la coche verte du succès.
        assert_eq!(view["verified"] != false, success, "{reply:?}");
        let message = field(&view, "message");
        assert_eq!(message.contains("relu."), success, "{message}");
        assert!(message.contains("info") && !message.contains(MARK));
    }
}

#[test]
fn the_correction_line_follows_the_state_and_the_switches() {
    let read = |enabled: Value, flags: Value| {
        let mut s = card();
        s.detail.as_mut().unwrap()["enabled"] = enabled;
        s.detail.as_mut().unwrap()["flags"] = flags;
        let view = s
            .run(&ask("info"), &[], &[], &mut |_| {
                Ok(answer("value", json!(SECRET)))
            })
            .unwrap();
        result(field(&view, "html")).to_owned()
    };
    // Un état illisible n’est jamais présenté comme un compte désactivé.
    let unread = read(Value::Null, Value::Null);
    assert!(unread.contains("État du compte illisible") && !unread.contains("désactivé"));
    // Un compte approuvé pour la délégation est refusé à tout aperçu.
    let special = read(json!(true), json!(0x80200));
    assert!(special.contains("Compte spécial") && !special.contains("ad-read-ready"));
    for html in [unread, special, read(json!(true), json!(512))] {
        // La ligne disparaît avec le réglage qui retire la correction.
        assert!(html.contains(
            r#"<div class="ad-technical-edit ad-directoryEdit"><dt>Correction ici</dt>"#
        ));
    }
}

#[test]
fn a_leading_empty_line_survives_the_html_parser() {
    let html = page(Ok(answer("value", json!("\r\nDeuxième ligne"))));
    assert!(result(&html).contains("ad-read-value\">\n\nDeuxième ligne"));
}

#[test]
fn the_result_disappears_with_the_next_command() {
    for next in [
        json!({"op":"open"}),
        json!({"op":"search"}),
        json!({"op":"groups","filter":""}),
        json!({"op":"close"}),
        json!({"op":"compareA"}),
        json!({"op":"history"}),
        ask("employeeID"),
    ] {
        let mut s = card();
        s.run(&ask("info"), &[], &[], &mut |_| {
            Ok(answer("value", json!(SECRET)))
        })
        .map(|view| assert!(field(&view, "html").contains(MARK)))
        .unwrap();
        // Même un échec de lecture ne laisse pas l’ancien résultat affiché.
        let later = s
            .run(&next, &[], &[], &mut |q| {
                assert_eq!(q["action"], "DirectoryField");
                Err("Panne".into())
            })
            .unwrap();
        assert!(!later.to_string().contains(MARK), "{next}");
    }
}

#[test]
fn a_read_drops_the_pending_edit_and_never_becomes_one() {
    let mut s = card();
    s.run(&input(), &[], &[], &mut inspect).unwrap();
    let apply = json!({"op":"directoryEdit"});
    assert!(s.recovery_request(&apply).is_ok());
    s.run(&ask("info"), &[], &[], &mut |_| {
        Ok(answer("value", json!(SECRET)))
    })
    .unwrap();
    assert!(s.edit_plan.is_none() && s.recovery_request(&apply).is_err());
    assert!(s.recovery_request(&ask("info")).is_err());
}

#[test]
fn absent_hidden_and_undetermined_values_never_share_a_wording() {
    let empty = page(Ok(answer("empty", Value::Null)));
    let hidden = page(Ok(answer("hidden", Value::Null)));
    let unknown = page(Ok(answer("unknown", Value::Null)));
    let missing = page(Ok(refused("missing")));
    let titles = [
        "Valeur absente",
        "Valeur non accessible",
        "Aucune valeur visible",
        "Valeur non demandée au serveur",
    ];
    for (i, html) in [&empty, &hidden, &unknown, &missing].iter().enumerate() {
        for (j, title) in titles.iter().enumerate() {
            let shown = result(html).contains(&format!("<strong>{title}</strong>"));
            assert_eq!(shown, i == j, "{title}");
        }
        assert!(!result(html).contains("<pre"));
    }
    // Seule l’absence établie laisse la voie libre à une première valeur.
    // Une absence incertaine reste permise, l’aperçu natif la vérifie.
    assert!(result(&empty).contains("Aucun blocage relevé"));
    for (html, ready) in [
        (&empty, true),
        (&unknown, true),
        (&hidden, false),
        (&missing, false),
    ] {
        assert_eq!(result(html).contains("ad-read-ready"), ready);
    }
    assert!(result(&hidden).contains("rien ne serait vérifiable"));
    assert!(result(&hidden).contains("Une valeur peut exister"));
    assert!(result(&unknown).contains("Ne concluez pas à une absence"));
    assert!(result(&missing).contains("Champ absent du schéma de cet annuaire."));
    assert!(result(&missing).contains("Aucune saisie possible"));
}

#[test]
fn every_schema_cause_is_explained_and_blocks_the_correction() {
    for (code, text) in edits::REFUSALS {
        let html = page(Ok(refused(code)));
        let shown = result(&html);
        assert_eq!(shown.matches(e(text).as_str()).count(), 1, "{code}");
        assert!(!shown.contains("Aucun blocage relevé"));
        // Le motif reste lisible quand un réglage retire la correction.
        assert!(!shown.contains("ad-technical-edit"), "{code}");
    }
}

#[test]
fn what_would_stop_a_correction_is_said_before_any_input() {
    let long = "x".repeat(257);
    for (value, cause) in [
        ("Deux\nlignes", "Plusieurs lignes"),
        (long.as_str(), "Valeur plus longue que la limite"),
        (" bord", "Espaces en début ou en fin"),
    ] {
        let html = page(Ok(answer("value", json!(value))));
        assert!(result(&html).contains(cause), "{cause}");
        assert!(result(&html).contains(e(value.trim_end()).as_str()));
    }
    let html = page(Ok(answer("long", Value::Null)));
    assert!(result(&html).contains("Valeur présente, non affichée"));
    for (write, cause) in [
        (json!(false), "Écriture non signalée"),
        (Value::Null, "Délégation d’écriture non confirmée"),
    ] {
        let mut reply = answer("empty", Value::Null);
        reply["write"] = write;
        assert!(result(&page(Ok(reply))).contains(cause));
    }
    let mut short = answer("value", json!("ab"));
    short["min"] = json!(3);
    assert!(result(&page(Ok(short))).contains("plus courte que le minimum"));
}

#[test]
fn control_and_direction_characters_are_shown_not_applied() {
    let html = page(Ok(answer("value", json!("a\r\nb\u{202e}c\u{0}d"))));
    assert!(result(&html).contains("a\nb\u{FFFD}c\u{FFFD}d"));
    assert!(result(&html).contains("caractères non affichables"));
    assert!(!html.contains('\u{202e}') && !html.contains('\u{0}'));
}

#[test]
fn a_disabled_account_can_be_read_but_never_edited() {
    let mut s = card();
    s.detail.as_mut().unwrap()["enabled"] = json!(false);
    s.detail.as_mut().unwrap()["flags"] = json!(514);
    let view = s
        .run(&ask("info"), &[], &[], &mut |_| {
            Ok(answer("value", json!(SECRET)))
        })
        .unwrap();
    let html = field(&view, "html");
    assert!(html.contains(MARK) && html.contains(r#"data-op="adFieldRead""#));
    assert!(result(html).contains("Compte désactivé. Réactivez-le d’abord."));
    assert!(!html.contains("prepareDirectoryEdit") && !html.contains("prepareAccountHarden"));
}

#[test]
fn a_failure_or_an_unexpected_answer_concludes_nothing() {
    for (reason, text) in [
        (crate::directory::field::STALE, "La fiche ou l’objet a changé"),
        ("Serveur privé.exemple", "Vérifiez le profil Annuaire"),
    ] {
        let html = page(Err(reason.into()));
        assert!(result(&html).contains("Aucune conclusion possible"));
        assert!(result(&html).contains(text) && !html.contains("privé.exemple"));
    }
    let mut stopped = String::new();
    crate::domenia::account_edit::reading::panel(
        &mut stopped,
        &row(),
        &json!({"field":"info","failed":"stopped","at":""}),
    );
    assert!(result(&stopped).contains("Lecture interrompue à votre demande."));
    let good = answer("value", json!(SECRET));
    let mut answers = vec![Value::Null, json!([]), json!("texte")];
    for (key, value) in [
        ("id", json!(OTHER)),
        ("field", json!("employeeID")),
        ("schema", json!("autre")),
        ("schema", json!("missing")),
        ("min", json!(0)),
        ("min", json!(257)),
        ("max", json!(257)),
        ("max", json!(-1)),
        ("declared", json!(255)),
        ("declared", json!("256")),
        ("state", json!("autre")),
        ("state", json!("empty")),
        ("state", json!("unread")),
        ("value", Value::Null),
        ("value", json!(["x"])),
        ("write", json!("oui")),
        ("revision", Value::Null),
        ("detail", json!("en trop")),
    ] {
        let mut bad = good.clone();
        bad[key] = value;
        answers.push(bad);
    }
    for key in ["min", "declared", "value", "write", "state", "revision"] {
        let mut bad = good.clone();
        bad.as_object_mut().unwrap().remove(key);
        answers.push(bad);
    }
    let mut leaking = refused("missing");
    leaking["value"] = json!(SECRET);
    answers.push(leaking);
    for bad in answers {
        let html = page(Ok(bad.clone()));
        assert!(result(&html).contains("Lecture sans résultat"), "{bad}");
        assert!(!html.contains(MARK), "{bad}");
    }
}

#[test]
fn only_a_fresh_user_card_and_a_catalogue_name_reach_the_directory() {
    let mut s = card();
    for bad in [
        json!({"op":"adFieldRead"}),
        json!({"op":"adFieldRead","field":"info","value":"x"}),
        json!({"op":"adFieldRead","field":"info","clear":"1"}),
        json!({"op":"adFieldRead","field":"info","dn":"CN=Autre"}),
        json!({"op":"adFieldRead","field":["info"]}),
        ask(""),
        ask("Info"),
        ask("info "),
        ask("title"),
        ask("objectSid"),
        ask("unicodePwd"),
        ask("userAccountControl"),
        ask("info;binary"),
        ask("extensionAttribute16"),
        ask("*"),
    ] {
        assert!(s.run(&bad, &[], &[], &mut no_read).is_err(), "{bad}");
    }
    for kind in ["group", "computer"] {
        let mut s = card();
        s.detail.as_mut().unwrap()["kind"] = json!(kind);
        assert!(s.run(&ask("info"), &[], &[], &mut no_read).is_err());
    }
    let mut s = card();
    s.run(&json!({"op":"close"}), &[], &[], &mut no_read)
        .unwrap();
    assert!(s.run(&ask("info"), &[], &[], &mut no_read).is_err());
}

/// Pages réelles pour Tests/test-lecture-ad.js. Toutes les réponses sont
/// inventées ici, aucune ne vient d’un annuaire.
pub(in crate::domenia) fn fixtures(views: &mut Value) {
    let mut row = row();
    for (key, value) in [
        ("flags", json!(0x220)),
        ("display", json!("Personne Exemple")),
        ("mail", json!("exemple@demo.invalid")),
        ("locked", json!(false)),
        ("mustChange", json!(false)),
        ("pwdNever", json!(false)),
        ("pwdStamp", json!("134000000000000000")),
        ("pwdSetAt", json!("17/08/2025")),
        ("delegation", json!({"enable":true,"unlock":true})),
        (
            "fieldRights",
            json!({"accountExpires":true,"pwdLastSet":false}),
        ),
    ] {
        row[key] = value;
    }
    let mut state = card();
    state.detail = Some(row);
    let mut keep = |name: &str, form: Value, reply: Data| {
        let mut view = state
            .run(&form, &[], &[], &mut |_| reply.clone())
            .unwrap();
        view["module"] = json!("Annuaire");
        view["revision"] = json!(0);
        views[name] = view;
    };
    let reply = |field: &str, mut answer: Value| {
        answer["field"] = json!(field);
        Ok(answer)
    };
    keep("fieldCard", json!({"op":"open"}), Err("Inattendu".into()));
    keep(
        "field:info",
        ask("info"),
        reply("info", answer("value", json!("Zinc <opale>\nDeuxième ligne"))),
    );
    keep(
        "field:employeeID",
        ask("employeeID"),
        reply("employeeID", {
            let mut empty = answer("empty", Value::Null);
            empty["max"] = json!(16);
            empty["declared"] = json!(16);
            empty
        }),
    );
    for (field, answer) in [
        ("employeeType", answer("hidden", Value::Null)),
        ("extensionAttribute1", answer("unknown", Value::Null)),
        ("extensionAttribute2", refused("missing")),
        ("extensionAttribute3", answer("value", json!("Test opale"))),
    ] {
        keep(&format!("field:{field}"), ask(field), reply(field, answer));
    }
    keep("field:extensionAttribute4", ask("extensionAttribute4"), Err("Panne".into()));
    let snapshot = |before: &str| {
        Ok(json!({"id":ID,"stamp":format!("{OTHER}:15"),"before":before,"link":"","linkedId":""}))
    };
    keep(
        "fieldPlan",
        json!({"op":"prepareDirectoryEdit","field":"extensionAttribute3","value":"Nouvelle"}),
        snapshot("Test opale"),
    );
    keep(
        "titlePlan",
        json!({"op":"prepareDirectoryEdit","field":"title","value":"Nouvelle"}),
        snapshot("Avant"),
    );
    keep(
        "optionsPlan",
        json!({"op":"prepareAccountHarden","sensitive":"1","required":"1"}),
        snapshot("544"),
    );
}
