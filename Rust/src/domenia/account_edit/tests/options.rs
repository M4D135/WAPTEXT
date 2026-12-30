//! Options du compte. Chaque action annonce sa disponibilité, et toute issue
//! autre que l’état demandé laisse l’opération close et non vérifiée.
use super::super::availability::{gestures_panel, misplaced, obstacle, options_panel};
use super::*;
use crate::directory::{password, recovery};

const APPLY: &str = "accountHarden";
fn apply() -> Value {
    json!({ "op": APPLY })
}
/// Mot de passe facultatif et délégation permise. Deux corrections ouvertes.
fn weak() -> State {
    let mut s = card();
    s.detail.as_mut().unwrap()["flags"] = json!(0x220);
    s
}
fn preflight(q: &Value) -> Data {
    let mut answer = inspect(q)?;
    answer["before"] = json!("544");
    Ok(answer)
}
fn prepared() -> State {
    let mut s = weak();
    s.run(
        &json!({"op":"prepareAccountHarden","sensitive":"1","required":"1"}),
        &[],
        &[],
        &mut preflight,
    )
    .unwrap();
    assert!(s.recovery_request(&apply()).is_ok());
    s
}
fn options(row: &Value, pending: bool) -> String {
    let mut out = String::new();
    options_panel(&mut out, row, pending);
    out
}

#[test]
fn the_preview_lists_the_effect_of_each_chosen_option() {
    let s = prepared();
    let plan = s.recovery_request(&apply()).unwrap();
    let text = edits::question(&plan).unwrap();
    for line in [
        "• Interdire la délégation du compte. Compte sensible, non délégable · Non → Oui.",
        "• Exiger un mot de passe. Mot de passe facultatif · Oui → Non.",
        "Indicateurs avant · 544\nIndicateurs après · 1049088",
    ] {
        assert!(text.contains(line), "{line}");
    }
    assert!(!text.contains("DES") && !text.contains("réversible"));
}

#[test]
fn an_abandoned_preview_sends_nothing() {
    let mut s = prepared();
    let before = s.detail.clone();
    s.run(&json!({"op":"cancelEditPlan"}), &[], &[], &mut no_read)
        .unwrap();
    assert!(s.recovery_request(&apply()).is_err());
    assert!(s.run(&apply(), &[], &[], &mut no_read).is_err());
    assert_eq!(s.detail, before);
    // Les choix sont de nouveau proposés, sans case déjà cochée.
    let html = options(s.detail.as_ref().unwrap(), false);
    assert!(html.contains(r#"name="required""#) && !html.contains("checked"));
}

#[test]
fn a_stale_revision_never_reaches_the_directory() {
    // L’annuaire a changé entre la fiche et l’aperçu.
    let mut s = weak();
    let form = json!({"op":"prepareAccountHarden","required":"1"});
    for (key, value) in [("before", "546"), ("before", "512"), ("stamp", "")] {
        let refused = s.run(&form, &[], &[], &mut |q| {
            let mut answer = preflight(q)?;
            answer[key] = json!(value);
            Ok(answer)
        });
        assert!(refused.is_err() && s.edit_plan.is_none(), "{key} {value}");
    }
    // La fiche a changé après l’aperçu.
    let mut s = prepared();
    s.detail.as_mut().unwrap()["flags"] = json!(0x10220);
    assert!(s.run(&apply(), &[], &[], &mut no_read).is_err());
    // L’aperçu a dépassé deux minutes.
    let mut s = prepared();
    if let Some(old) = Instant::now().checked_sub(Duration::from_secs(121)) {
        s.edit_plan.as_mut().unwrap().created = old;
        assert!(s.run(&apply(), &[], &[], &mut no_read).is_err());
    }
}

#[test]
fn losing_the_delegation_closes_the_choices_and_the_pending_plan() {
    let mut s = prepared();
    s.detail.as_mut().unwrap()["delegation"] = json!({"enable":false});
    assert!(s.run(&apply(), &[], &[], &mut no_read).is_err());
    let html = options(s.detail.as_ref().unwrap(), false);
    assert!(!html.contains("<form") && !html.contains("checkbox"));
    assert!(html.contains("Écriture des options non signalée pour le compte connecté."));
    let form = json!({"op":"prepareAccountHarden","required":"1"});
    assert!(s.run(&form, &[], &[], &mut no_read).is_err());
}

#[test]
fn another_target_never_inherits_the_plan() {
    for (key, value) in [
        ("id", json!(OTHER)),
        ("dn", json!("CN=Autre,DC=demo,DC=invalid")),
        ("account", json!("autre")),
        ("name", json!("Autre")),
        ("kind", json!("computer")),
    ] {
        let mut s = prepared();
        s.detail.as_mut().unwrap()[key] = value;
        assert!(s.run(&apply(), &[], &[], &mut no_read).is_err(), "{key}");
    }
    // Ouvrir une autre fiche ou la relire ferme aussi l’aperçu.
    for next in [json!({"op":"peek","key":"0"}), json!({"op":"detail"})] {
        let mut s = prepared();
        s.run(&next, &[], &[], &mut |q| {
            assert_eq!(q["op"], "detail");
            Ok(json!({"op":"detail","rows":[row()]}))
        })
        .unwrap();
        assert!(s.edit_plan.is_none(), "{next}");
        assert!(s.run(&apply(), &[], &[], &mut no_read).is_err());
    }
}

#[test]
fn an_ambiguous_answer_is_reported_once_and_never_replayed() {
    let answers: [Data; 5] = [
        Err("Connexion interrompue.".into()),
        Ok(json!({"id":ID,"verified":false,"message":"Résultat à vérifier."})),
        Ok(json!({"id":ID,"message":"Réponse incomplète."})),
        Ok(json!({"id":OTHER,"verified":true,"message":"Autre objet."})),
        Ok(json!({"id":ID,"verified":true,"message":""})),
    ];
    for answer in answers {
        let mut s = prepared();
        let sent = s.recovery_request(&apply()).unwrap();
        let mut calls = 0;
        let view = s
            .run(&apply(), &[], &[], &mut |q| {
                calls += 1;
                assert_eq!(q, &sent);
                answer.clone()
            })
            .unwrap();
        assert_eq!((calls, &view["verified"]), (1, &json!(false)));
        assert_ne!(view["failed"], true);
        assert!(s.detail.is_none() && s.edit_plan.is_none());
        assert!(s.run(&apply(), &[], &[], &mut no_read).is_err());
    }
}

#[test]
fn a_final_state_other_than_requested_is_never_a_success() {
    // 0x100200 est demandé. Tout autre état relu reste à vérifier.
    for (flags, enabled, verified) in [
        (0x100200, true, true),
        (0x220, true, false),
        (0x200, true, false),
        (0x100220, true, false),
        (0x140200, true, false),
        (0x100202, false, false),
    ] {
        let mut s = prepared();
        let mut calls = 0;
        let view = s
            .run(&apply(), &[], &[], &mut |q| {
                calls += 1;
                if calls == 1 {
                    return Ok(json!({"id":ID,"verified":true,"message":"Contrôle."}));
                }
                let mut row = row();
                row["flags"] = json!(flags);
                row["enabled"] = json!(enabled);
                assert_eq!(q["op"], "detail");
                Ok(json!({"op":"detail","rows":[row]}))
            })
            .unwrap();
        assert_eq!(calls, 2);
        assert_eq!(view["verified"], verified, "{flags:#x}");
        assert_eq!(s.detail.is_some(), verified);
        let differs = field(&view, "message").contains("un état différent de celui demandé");
        assert_eq!(differs, !verified, "{flags:#x}");
    }
    let mut s = prepared();
    let view = s
        .run(&apply(), &[], &[], &mut |q| {
            if q["action"] == "DirectoryEdit" {
                return Ok(json!({"id":ID,"verified":true,"message":"Contrôle."}));
            }
            Err("Panne".into())
        })
        .unwrap();
    assert_eq!(view["verified"], false);
    assert!(field(&view, "message").contains("La fiche reste indisponible"));
    assert!(!field(&view, "message").contains("état différent"));
}

#[test]
fn every_option_says_why_it_can_or_cannot_change() {
    let mut base = card().detail.unwrap();
    let unknown = options(&base, false);
    assert!(unknown.contains("refus probable. Délégation d’écriture non confirmée"));
    assert!(unknown.contains("checkbox") && !unknown.contains("Renforcement possible"));
    base["delegation"] = json!({"enable":true});
    let with = |changes: &[(&str, Value)], pending| {
        let mut row = base.clone();
        for (key, value) in changes {
            row[*key] = value.clone();
        }
        options(&row, pending)
    };
    let open = with(&[("flags", json!(0x7002a0))], false);
    assert_eq!(open.matches("<dt>").count(), 9);
    // Sensible déjà appliqué. Les quatre affaiblissements se corrigent.
    assert_eq!(open.matches(r#"type="checkbox""#).count(), 4);
    assert_eq!(open.matches("Renforcement possible").count(), 4);
    assert_eq!(open.matches("Protection en place").count(), 1);
    assert_eq!(open.matches("Lecture seule.").count(), 4);
    for impact in [
        "Mot de passe facultatif · Oui → Non. Vérifiez que l’utilisateur dispose",
        "Chiffrement DES uniquement · Oui → Non. Contrôlez la compatibilité",
    ] {
        assert!(open.contains(impact), "{impact}");
    }
    for (changes, pending, reason) in [
        (vec![("flags", json!(0x220))], true, "Un aperçu est en attente"),
        (
            vec![("flags", json!(0x222)), ("enabled", json!(false))],
            false,
            "Compte désactivé. Réactivez-le",
        ),
        (
            vec![("flags", json!(0x220)), ("enabled", Value::Null)],
            false,
            "État du compte illisible",
        ),
        (
            vec![("flags", json!(0x40220))],
            false,
            "Incompatible avec « Carte à puce obligatoire »",
        ),
        (
            vec![("flags", json!(0x8220))],
            false,
            "Type de compte ou indicateur non pris en charge",
        ),
        (vec![("flags", json!("544"))], false, "Options illisibles"),
    ] {
        let html = with(&changes, pending);
        assert!(html.contains(reason), "{reason}");
        assert!(!html.contains("<form") && !html.contains("data-op="));
    }
}

/// Comptes de tous les états utiles, réels ou incohérents.
fn accounts() -> Vec<Value> {
    let mut rows = Vec::new();
    for flags in [
        0x200, 0x202, 0x220, 0x240, 0x10200, 0x10202, 0x110200, 0x10220, 0x40200, 0x80200,
        0x1000200, 0x1000, 0x1002, 0x4000200,
    ] {
        for enabled in [json!(true), json!(false), Value::Null] {
            for bit in [json!(true), json!(false), Value::Null] {
                let mut row = row();
                row["flags"] = json!(flags);
                row["enabled"] = enabled.clone();
                for key in ["locked", "mustChange", "pwdNever"] {
                    row[key] = bit.clone();
                }
                row["lockout"] = json!("134000000000000000");
                row["pwdStamp"] = json!("134000000000000000");
                row["pwdSetAt"] = json!("date");
                rows.push(row);
            }
        }
    }
    rows
}

#[test]
fn the_button_and_its_explanation_follow_the_same_decision() {
    for row in accounts() {
        let mut html = String::new();
        State::default().edit_fields(&mut html, &row);
        for (op, button) in [
            ("accountDisable", "prepareAccountDisable"),
            ("accountForceChange", "prepareAccountForceChange"),
            ("accountEnforceExpiry", "prepareAccountEnforceExpiry"),
            ("accountExpiry", "prepareAccountExpiry"),
        ] {
            let shown = html.contains(&format!(r#"data-op="{button}""#));
            assert_eq!(shown, obstacle(op, &row).is_none(), "{op} {row}");
        }
        for op in ["accountEnable", "accountUnlock"] {
            assert_eq!(
                recovery::eligible(op, &row),
                obstacle(op, &row).is_none(),
                "{op} {row}"
            );
        }
        if row["enabled"] == true {
            assert_eq!(
                password::eligible(&row),
                obstacle("passwordReset", &row).is_none(),
                "{row}"
            );
        }
        let mut panel = String::new();
        gestures_panel(&mut panel, &row, false);
        assert_eq!(panel.matches("<dt>").count(), 7);
        assert!(!panel.contains("<button") && !panel.contains("data-op="));
    }
}

#[test]
fn a_computer_outside_the_managed_unit_gets_the_real_reason() {
    let mut pc = row();
    pc["kind"] = json!("computer");
    pc["account"] = json!("PC01$");
    pc["dn"] = json!(format!("CN=PC01,OU=Serveurs,{}", crate::enterprise::active().scope));
    for (enabled, flags) in [(true, 0x1000), (false, 0x1002)] {
        pc["enabled"] = json!(enabled);
        pc["flags"] = json!(flags);
        for op in ["accountDisable", "accountEnable"] {
            let reason = obstacle(op, &pc).unwrap();
            assert_eq!(reason, "Ce poste est hors de l’unité de gestion configurée.");
        }
        let mut html = String::new();
        State::default().edit_fields(&mut html, &pc);
        assert!(!html.contains("prepareAccountDisable"));
    }
}

#[test]
fn a_missing_managed_unit_is_not_a_misplaced_computer() {
    let unit = &crate::enterprise::active().parent;
    let dn = format!("CN=PC01,{unit}");
    assert_eq!(misplaced(&dn, unit), None);
    let elsewhere = misplaced(&dn, "OU=Autre,DC=demo,DC=invalid").unwrap();
    assert!(elsewhere.contains("hors de l’unité"), "{elsewhere}");
    // L’unité des postes est facultative. Tous les postes auraient ce motif.
    let unset = misplaced(&dn, "").unwrap();
    assert!(unset.starts_with("Configurez une unité de gestion"), "{unset}");
}

#[test]
fn a_direct_form_receives_the_reason_of_the_missing_button() {
    for (key, value, form, reason) in [
        (
            "mustChange",
            json!(true),
            "prepareAccountForceChange",
            "Changement déjà obligatoire",
        ),
        (
            "pwdNever",
            json!(true),
            "prepareAccountForceChange",
            "sans expiration",
        ),
        (
            "flags",
            json!(0x240),
            "prepareAccountForceChange",
            "ne peut pas changer",
        ),
        (
            "enabled",
            json!(false),
            "prepareAccountDisable",
            "Compte déjà désactivé",
        ),
        (
            "flags",
            json!(0x80200),
            "prepareAccountDisable",
            "Compte spécial",
        ),
        (
            "pwdNever",
            json!(false),
            "prepareAccountEnforceExpiry",
            "Aucune exemption",
        ),
    ] {
        let mut s = card();
        s.detail.as_mut().unwrap()[key] = value;
        let error = s
            .run(&json!({ "op": form }), &[], &[], &mut no_read)
            .unwrap_err();
        assert!(error.contains(reason), "{form} {error}");
    }
}

#[test]
fn signalled_rights_stay_hints_beside_the_state() {
    let mut row = row();
    row["locked"] = json!(true);
    row["lockout"] = json!("134000000000000000");
    row["delegation"] = json!({"enable":false,"unlock":true});
    row["fieldRights"] = json!({"accountExpires":true});
    let mut html = String::new();
    gestures_panel(&mut html, &row, false);
    let line = |class: &str| {
        let start = html.find(&format!(r#"<div class="{class}">"#)).unwrap();
        &html[start..start + html[start..].find("</div>").unwrap()]
    };
    assert!(line("ad-accountDisable").contains("Refus probable"));
    assert!(line("ad-can-unlock").contains("Écriture signalée"));
    assert!(line("ad-accountExpiry").contains("Écriture signalée"));
    // Sans indication, l’aperçu refuse. Seule une action directe est tentée.
    assert!(line("ad-accountForceChange").contains("Délégation d’écriture non confirmée"));
    assert!(line("ad-can-enable").contains("Compte déjà actif"));
    let mut waiting = String::new();
    gestures_panel(&mut waiting, &row, true);
    assert_eq!(waiting.matches("Suspendue").count(), 3);
    let mut group = String::new();
    gestures_panel(&mut group, &json!({"kind":"group"}), false);
    assert!(group.is_empty());
}
