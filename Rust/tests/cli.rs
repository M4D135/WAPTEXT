//! Exécute le même client que celui livré. Pas d’accès au domaine ni au profil.
use serde_json::Value;
use std::io::Write;
use std::process::{Command, Stdio};
fn call(args: &[&str], input: &str, expected: i32) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_waptext-cli"))
        .arg("--json")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let result = child.wait_with_output().unwrap();
    assert_eq!(result.status.code(), Some(expected));
    assert!(result.stderr.is_empty());
    let json: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(json["ok"], expected == 0);
    json
}
#[test]
fn help_for_every_command() {
    let result = call(&["commands"], "", 0);
    let list = result["data"]["commands"].as_array().unwrap();
    assert!(list.len() >= 17);
    for cmd in list {
        let name = cmd["name"].as_str().unwrap();
        let reply = call(&["help", name], "", 0);
        let text = reply["data"]["outputs"][0]["text"].as_str().unwrap();
        assert!(text.contains(cmd["example"].as_str().unwrap()) && text.contains(name))
    }
}
#[test]
fn demo_direct_and_stdin() {
    let demo = call(&["--demo", "hosts.stats", "site"], "", 0);
    let row = &demo["data"]["outputs"][0];
    assert_eq!(row["count"], 2844);
    assert_eq!(row["totalGroups"], 4);
    assert!(row["groups"]
        .as_array()
        .unwrap()
        .iter()
        .all(|v| v["count"] == 711));
    let stdin = call(
        &["--demo", "--stdin"],
        r#"let s="VA"; hosts.count("site",s); hosts.stats("status","site",s);"#,
        0,
    );
    let rows = &stdin["data"]["outputs"];
    assert_eq!(rows[0]["count"], 711);
    assert_eq!(rows[1]["count"], 711);
    assert_eq!(
        call(
            &["--demo", "hosts.count", "site", "VA", "status", "ERROR"],
            "",
            0
        )["data"]["outputs"][0]["count"],
        42
    );
    assert_eq!(
        call(&["--demo", "hosts.find", "P*"], "", 0)["data"]["outputs"][0]["rows"]
            .as_array()
            .unwrap()
            .len(),
        50
    );
}
#[test]
fn fail_closed() {
    for (args, code) in [
        (vec!["hosts.count"], 4),
        // Seule, la commande « open » ouvrirait la fenêtre sous Windows.
        (vec!["--eval", "version(); open(\"Postes\");"], 4),
        (vec!["--demo", "--sso"], 2),
        (vec!["--eval", "version(); bad("], 2),
        (vec!["--eval", "version(); unknown(\"PRIVATE_MARKER\");"], 4),
        (
            vec!["--demo", "hosts.count", "password", "PRIVATE_MARKER"],
            4,
        ),
    ] {
        let r = call(&args, "", code);
        assert!(r["data"].is_null());
        assert!(!r.to_string().contains("PRIVATE_MARKER"));
    }
}

#[test]
fn pilot_and_waves() {
    let r = call(&["--demo", "waves.plan", "5", "50", "sites"], "", 0);
    let d = &r["data"]["outputs"][0];
    assert_eq!(d["count"], 2844);
    assert_eq!(d["offline"], 948);
    assert_eq!(d["excluded"], 0);
    let w = d["waves"].as_array().unwrap();
    assert_eq!(w.len(), 39);
    assert_eq!(w[0]["size"], 5);
    assert_eq!(
        w.iter().map(|g| g["size"].as_u64().unwrap()).sum::<u64>(),
        1896
    );
    assert_eq!(
        call(&["--demo", "waves.plan", "5", "0", "sites"], "", 4)["ok"],
        false
    );
}

#[test]
fn audit_et_simulation_concordent() {
    let v = call(
        &["--demo", "--stdin"],
        "// inventaire fictif\nselection.audit();",
        0,
    );
    let summary = &v["data"]["outputs"][0];
    assert_eq!(summary["count"], 2844);
    assert_eq!(
        summary["eligibility"],
        serde_json::json!({
            "ready":1896, "offline":948, "unknown":0, "invalid":0, "ambiguous":0
        })
    );
}
