use super::*;

#[test]
fn campaigns_survive_switch_reopen_and_pending_removal_across_revisions() {
    let rows=(0..60).map(|i|json!({"kind":"user","id":format!("{i:08x}-3333-4444-8555-666666666666"),"name":format!("Exemple{i}")})).collect::<Vec<_>>();
    let mut store = json!({"revision":0,"data":{"campaign":{"title":"B","rows":rows,"paused":[{"title":"A","rows":rows,"results":[{"skipped":true,"ok":false}]}]}}});
    let mut run = |s: &mut State, input: Value| {
        s.run(&input, &[], &[], &mut |q| {
            assert_eq!(q["action"], "DirectoryDesk");
            if q["op"] == "save" {
                assert_eq!(q["expected"], store["revision"]);
                store = json!({"revision":store["revision"].as_u64().unwrap()+1,"data":q["data"]});
            }
            Ok(store.clone())
        })
    };
    let mut a = State::default();
    let mut b = State::default();
    let html = run(&mut a, json!({"op":"deskCampaign"})).unwrap();
    assert!(field(&html, "html").contains("deskCampaignSwitch"));
    assert!(!field(&html, "html").contains("Exemple59"));
    let html = run(&mut a, json!({"op":"deskCampaignPage","key":"1"})).unwrap();
    assert!(field(&html, "html").contains("Exemple59"));
    run(&mut a, json!({"op":"deskCampaignSwitch","key":"1"})).unwrap();
    assert_eq!(a.desk.doc["campaign"]["results"][0]["skipped"], true);
    run(&mut a, json!({"op":"deskCampaignRemove","key":"0"})).unwrap();
    run(&mut b, json!({"op":"deskCampaign"})).unwrap();
    run(&mut b, json!({"op":"deskCampaignName","title":"<Test>"})).unwrap();
    assert!(run(&mut a, json!({"op":"deskCampaignRemoveApply"})).is_err());
    let html = run(&mut a, json!({"op":"deskCampaign"})).unwrap();
    assert!(field(&html, "html").contains("&lt;Test&gt;"));
    run(&mut a, json!({"op":"deskCampaignRemove","key":"0"})).unwrap();
    run(&mut a, json!({"op":"deskCampaignRemoveApply"})).unwrap();
    assert_eq!(a.desk.doc["campaign"]["title"], "B");
    assert!(a.desk.doc["campaign"]["paused"].is_null());
}

#[test]
fn portable_library_retains_family_policy_and_rejects_bad_limits() {
    let old = json!({"policy":{"hours":12,"batch":4,"campaignMinutes":90,"probeMinutes":10,"widgetMinutes":15,"start":6,"end":20}});
    let mut doc = old.clone();
    doc["policy"]["cadence"] = cadence::parse(
        &doc["policy"],
        &json!({"userMinutes":"15","probeStart":"14","probeEnd":"19","slowMs":"1200"}),
        4,
    )
    .unwrap();
    let raw = bundle::export(&doc).unwrap();
    let next = bundle::prepare(&json!({}), &raw).unwrap();
    assert_eq!(next["next"]["policy"], doc["policy"]);
    assert!(field(&next, "preview").contains("1200 ms"));
    let mut bad: Value = serde_json::from_str(&raw).unwrap();
    bad["policy"]["cadence"]["probeEnd"] = json!(12);
    assert!(bundle::prepare(&doc, &bad.to_string()).is_err());
    let legacy = bundle::export(&old).unwrap();
    let next = bundle::prepare(&doc, &legacy).unwrap();
    assert_eq!(next["next"]["policy"]["cadence"], doc["policy"]["cadence"]);
}

#[test]
fn expired_only_probes_respect_size_and_direct_read_remains_available() {
    let hosts = [json!({"uuid":"sample","name":"pc-sample","status":"OK"})];
    let index = Index::new(&hosts);
    let p = json!({"metric":"wapt_errors","scope":"all","groupBy":"none","source":"wapt","ttlMinutes":30});
    let mut d = json!({"probes":[p,p,p],"policy":{"cadence":{"probeBatch":1}}});
    let mut state = State::default();
    let mut run = |doc: &mut Value, input: Value| {
        state.supervision_action(
            doc,
            &input,
            None,
            &mut |_| panic!("La sonde utilise uniquement l’inventaire en mémoire"),
            &index,
        )
    };
    let due = json!({"op":"deskProbeRunAll","key":"due"});
    let (modified, _, _) = run(&mut d, due.clone()).unwrap();
    assert!(modified);
    assert_eq!(d["measurements"][0]["operation"], "probeDue");
    assert_eq!(list(&d["probes"][0], "history").len(), 1);
    assert!(d["probes"][1]["latest"].is_null());
    run(&mut d, due.clone()).unwrap();
    assert_eq!(list(&d["probes"][1], "history").len(), 1);
    assert_eq!(list(&d["probes"][0], "history").len(), 1);
    run(&mut d, due.clone()).unwrap();
    let (modified, _, _) = run(&mut d, due).unwrap();
    assert!(!modified);
    run(&mut d, json!({"op":"deskProbeRunAll"})).unwrap();
    assert!(list(&d, "probes")
        .iter()
        .all(|probe| list(probe, "history").len() == 2));
    assert_eq!(d["measurements"][0]["operation"], "deskProbeRunAll");
}
#[test]
fn only_type_specific_expired_results_are_read() {
    let a = json!({"kind":"user","id":"a","dn":"CN=A,DC=test"});
    let b = json!({"kind":"computer","id":"b","dn":"CN=B,DC=test"});
    let mut d = json!({"campaign":{"rows":[a,b],"results":[{"at":now()-600,"ok":true},{"at":now()-600,"ok":true}]},"policy":{"campaignMinutes":30,"cadence":{"userMinutes":5}}});
    let mut calls = 0;
    collect(
        &mut d,
        &mut |q| {
            calls += 1;
            assert_eq!(q["id"], "a");
            Ok(json!({"op":"list","rows":[a]}))
        },
        "deskRefreshStale",
        &Index::new(&[]),
    )
    .unwrap();
    assert_eq!(calls, 1);
    assert_eq!(d["measurements"][0]["operation"], "deskRefreshStale");
}
