use super::*;

fn draft() -> Value {
    json!({"op":"adPrepareDraft","set_title":"Après <&>","set_department":"","clear_department":"1"})
}

fn commit(s: &mut State, title_only: bool) -> Value {
    let action = json!({"op":"directoryEdit"});
    let frozen = s.recovery_request(&action).unwrap();
    assert_eq!(
        frozen["field"],
        if title_only { "title" } else { "department" }
    );
    let mut calls = 0;
    let result = s
        .run(&action, &[], &[], &mut |q| {
            calls += 1;
            if calls == 1 {
                assert_eq!(q, &frozen);
                return Ok(json!({"id":ID,"message":"Contrôle","verified":true}));
            }
            let mut updated = row();
            updated["title"] = json!("Après <&>");
            updated["department"] = json!(if title_only { "Avant" } else { "" });
            assert_eq!(q["op"], "detail");
            Ok(json!({"op":"detail","rows":[updated]}))
        })
        .unwrap();
    assert_eq!(calls, 2);
    assert_eq!(result["verified"], true);
    assert!(s.recovery_request(&action).is_err());
    result
}

#[test]
fn multi_preview_never_arms_a_partial_or_incoherent_draft() {
    let mut s = card();
    for input in [
        json!({"op":"adPrepareDraft","set_description":""}),
        json!({"op":"adPrepareDraft","set_title":"Après","clear_title":"1"}),
        json!({"op":"adPrepareDraft","set_title":"Avant","account":"autre"}),
        json!({"op":"adPrepareDraft","set_location":"Exemple"}),
        json!({"op":"adPrepareDraft","set_userAccountControl":"512"}),
        json!({"op":"adPrepareDraft","clear_phone":"0"}),
    ] {
        assert!(s.run(&input, &[], &[], &mut no_read).is_err());
        assert!(s.edit_plan.is_none());
    }
    assert!(s
        .run(&draft(), &[], &[], &mut |q| {
            let mut snapshot = inspect(q)?;
            if q["field"] == "department" {
                snapshot["stamp"] = json!(format!("{OTHER}:16"));
            }
            Ok(snapshot)
        })
        .is_err());
    assert!(s.edit_plan.is_none());
}

#[test]
fn one_confirmation_per_field_after_rechecking_previous_receipts_and_current_value() {
    for mode in [
        "success",
        "changed",
        "stale",
        "overwritten",
        "controller",
        "cancel",
        "expired",
    ] {
        let mut s = card();
        let first = s.run(&draft(), &[], &[], &mut inspect).unwrap();
        let html = field(&first, "html");
        assert!(html.contains("Après &lt;&amp;&gt;") && html.contains("Champ effacé"));
        assert!(!html.contains("Après <&>"));
        let result = commit(&mut s, true);
        assert!(field(&result, "html").contains("adDraftNext"));
        let cmd = json!({"op":"directoryEdit"});
        let next = json!({"op":"adDraftNext"});
        assert!(s
            .run(
                &json!({"op":"adDraftNext","field":"department"}),
                &[],
                &[],
                &mut no_read
            )
            .is_err());
        if mode == "cancel" {
            s.run(&json!({"op":"cancelEditPlan"}), &[], &[], &mut no_read)
                .unwrap();
        } else if mode == "expired" {
            s.edit_plan.as_mut().unwrap().created = Instant::now() - Duration::from_secs(121);
        }
        let result = s.run(&next, &[], &[], &mut |q| {
            assert!(!matches!(mode, "cancel" | "expired"));
            if q["op"] == "detail" {
                let mut after = row();
                if mode != "overwritten" {
                    after["title"] = json!("Après <&>");
                }
                return Ok(json!({"op":"detail","rows":[after]}));
            }
            assert_ne!(mode, "overwritten");
            assert_eq!(q["field"], "department");
            let mut snapshot = inspect(q)?;
            if mode == "changed" {
                snapshot["before"] = json!("Valeur concurrente");
            }
            if mode != "stale" {
                snapshot["stamp"] = json!(format!(
                    "{}:16",
                    if mode == "controller" { ID } else { OTHER }
                ));
            }
            Ok(snapshot)
        });
        if mode == "success" {
            assert!(result.is_ok());
            let request = s.recovery_request(&cmd).unwrap();
            assert_eq!(request["clear"], true);
            assert_eq!(request["snapshot"]["stamp"], format!("{OTHER}:16"));
            let second = commit(&mut s, false);
            assert!(field(&second, "message").contains("2 sur 2"));
        } else {
            assert!(result.is_err(), "{mode}");
        }
        assert!(s.edit_plan.is_none());
        assert!(s.recovery_request(&cmd).is_err());
    }
}

#[test]
fn password_reset_proposes_only_a_separately_confirmed_unlock_on_the_reread_identity() {
    for mode in [
        "locked",
        "updated",
        "zero_after_normal",
        "updated_after_forced",
        "missing",
        "unlocked",
        "renamed",
        "old",
        "uncertain",
        "refused",
    ] {
        let mut s = card();
        let mut before = row();
        before["pwdStamp"] = json!("134000000000000000");
        before["locked"] = json!(true);
        before["lockout"] = json!("134000000000000010");
        s.detail = Some(before.clone());
        let mut calls = 0;
        let response = s
            .run(&json!({"op":"passwordReset"}), &[], &[], &mut |q| {
                calls += 1;
                if calls == 1 {
                    assert_eq!(q["action"], "DirectoryPassword");
                    return match mode {
                        "uncertain" => Err("Interruption".into()),
                        "refused" => Ok(json!({"verified":false,"refused":true,"message":"Refus"})),
                        "missing" => Ok(json!({"verified":true,"message":"Contrôle"})),
                        _ => Ok(json!({"verified":true,"message":"Contrôle","mustChange": !matches!(mode,"updated"|"zero_after_normal")})),
                    };
                }
                assert_eq!(q["op"], "detail");
                let mut after = before.clone();
                if matches!(mode,"updated"|"updated_after_forced") {
                    after["pwdStamp"] = json!("134000000000000100");
                } else if mode != "old" {
                    after["pwdStamp"] = json!("0");
                }
                if mode == "unlocked" {
                    after["locked"] = json!(false);
                }
                if mode == "renamed" {
                    after["account"] = json!("autre");
                }
                Ok(json!({"op":"detail","rows":[after]}))
            })
            .unwrap();
        assert_eq!(
            calls,
            if matches!(mode, "uncertain" | "refused") {
                1
            } else {
                2
            }
        );
        let offer = matches!(mode, "locked" | "updated");
        assert_eq!(response["verified"], offer || mode == "unlocked");
        assert!(response.get("mustChange").is_none());
        assert_eq!(
            field(&response, "html").contains("Après réinitialisation"),
            offer
        );
        let unlock = s.recovery_request(&json!({"op":"accountUnlock"}));
        assert_eq!(unlock.is_ok(), offer);
        if let Ok(request) = unlock {
            assert_eq!(request["action"], "DirectoryRecover");
            assert_eq!(request["object"]["id"], ID);
            assert!(request["object"].get("pwdStamp").is_none());
        }
    }
}
