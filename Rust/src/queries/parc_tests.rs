use super::*;
const A: &str = "4C4C4544-0042-3010-8051-B4C04F4A3132";
const B: &str = "4C4C4544-0042-3010-8051-B4C04F4A3133";
const C: &str = "4C4C4544-0042-3010-8051-B4C04F4A3134";
fn key(uid: &str) -> String {
    identity::key(uid)
}
/// Parc fictif de trois identités, dont une partagée par deux fiches.
fn ask(task: Value, answer: impl Fn(&str) -> (u16, Value)) -> (Data, Vec<String>, bool) {
    let mut q = Queries::default();
    for (uuid, name) in [(A, Some("PC-A")), (B, Some("PC-B")), (C, None)] {
        q.by_id.insert(key(uuid), name.map(str::to_owned));
    }
    let mut seen = vec![];
    let out = q.run(&task, |path| {
        seen.push(path.to_owned());
        let (code, body) = answer(path);
        Ok(json!({"http_status":code,"content":body}))
    });
    (out, seen, q.expired())
}
fn good(rows: Value) -> (u16, Value) {
    (200, json!({"success":true,"result":rows}))
}

#[test]
fn un_logiciel_se_lit_par_ses_noms_puis_par_ses_postes() {
    let answer = |path: &str| {
        if path.starts_with(NAMES) {
            good(json!([
                {"key":"a","original_name":"Archiveur Demo 24.08 (x64)","normalized_name":""},
                {"key":"b","original_name":"Archiveur Demo, édition B","normalized_name":"Archiveur Demo"},
                {"key":"c","original_name":"Autre archiveur","normalized_name":""}
            ]))
        } else {
            good(json!([
                {"uuid":A,"original_name":"Archiveur Demo 24.08 (x64)","normalized_name":"","name":"Archiveur Demo 24.08 (x64)","version":"24.08","host_capabilities":{"secret":"NON"}},
                {"uuid":A,"original_name":"Archiveur Demo 24.08 (x64)","normalized_name":"","name":"Archiveur Demo 24.08 (x64)","version":"24.08"},
                {"uuid":format!("{{{B}}}"),"normalized_name":"Archiveur Demo","name":"Archiveur Demo, édition B","version":null},
                {"uuid":C,"name":"Archiveur Demo","version":"1"},
                {"uuid":"4C4C4544-0042-3010-8051-B4C04F4A3139","name":"Archiveur Demo","version":"1"}
            ]))
        }
    };
    let (out, seen, _) = ask(json!({"op":"fleetSoftware","name":"demo ARCHIVEUR"}), answer);
    let out = out.unwrap();
    assert_eq!(seen[0], format!("{NAMES}?limit=1000&filter_string=archiveur"), "Le mot le plus long part seul");
    // Une virgule dans un nom ne le coupe pas.
    assert_eq!(seen[1], format!("{OWNERS}?limit=20000&name=Archiveur%20Demo%2024.08%20%28x64%29&name=Archiveur%20Demo,%20%C3%A9dition%20B"));
    assert_eq!((seen.len(), &out["names"], &out["truncated"], &out["stray"]), (2, &json!(2), &json!(false), &json!(2)));
    assert_eq!(out["rows"], json!([
        {"uuid":key(A),"name":"Archiveur Demo 24.08 (x64)","version":"24.08"},
        {"uuid":key(B),"name":"Archiveur Demo","version":""}
    ]));
    assert!(!out.to_string().contains("NON"));
}
#[test]
fn un_nom_trop_court_ou_une_reponse_coupee_se_disent() {
    for short in ["", "R", "go", "a b c"] {
        let (out, seen, _) = ask(json!({"op":"fleetSoftware","name":short}), |_| panic!("aucune lecture"));
        assert!(out.unwrap_err() == SHORT && seen.is_empty(), "{short}");
    }
    let names: Vec<Value> = (0..FOUND).map(|i| json!({"original_name":format!("Outil demo {i}")})).collect();
    let (out, seen, _) = ask(json!({"op":"fleetSoftware","name":"outil"}), |path| {
        good(if path.starts_with(NAMES) { json!(names) } else { json!([]) })
    });
    let out = out.unwrap();
    assert_eq!((&out["truncated"], &out["names"]), (&json!(true), &json!(FOUND)));
    assert_eq!(seen[1..].iter().map(|p| p.matches("&name=").count()).sum::<usize>(), KEPT);
    assert!(seen.iter().all(|p| p.len() < 8_192), "Chaque chemin reste borné");
    // Aucun nom connu : aucune seconde lecture, et rien n’est coupé.
    let (out, seen, _) = ask(json!({"op":"fleetSoftware","name":"introuvable"}), |_| good(json!([])));
    assert_eq!((&out.unwrap()["truncated"], seen.len()), (&json!(false), 1));
}
#[test]
fn un_refus_dit_sa_cause_et_une_forme_inattendue_n_est_pas_une_liste_vide() {
    let audit = json!({"op":"fleetAudit","preset":"secureBoot","uuids":[A]});
    let asks = [json!({"op":"fleetRead"}), json!({"op":"fleetSoftware","name":"demo"}), json!({"op":"fleetUpdates"}), json!({"op":"fleetUpdate","kb":"KB1"}), audit];
    for task in asks {
        for code in [403, 404] {
            let (out, seen, _) = ask(task.clone(), |_| (code, Value::Null));
            assert!(out.unwrap_err().contains(&format!("({code})")) && seen.len() == 1, "{task}");
        }
        assert_eq!(ask(task.clone(), |_| good(json!("rien"))).0.unwrap_err(), UNREADABLE, "{task}");
        assert!(ask(task.clone(), |_| (200, json!({"success":false,"msg":"x"}))).0.is_err());
        let (out, _, expired) = ask(task, |_| (401, Value::Null));
        assert!(out.unwrap_err() == EXPIRED && expired);
    }
    let (out, ..) = ask(json!({"op":"fleetUpdates"}), |_| (403, Value::Null));
    assert!(out.unwrap_err().contains("Windows Update est arrêté"));
}
#[test]
fn les_releves_recus_distinguent_non_et_inconnu() {
    let (out, seen, _) = ask(json!({"op":"fleetRead"}), |_| {
        good(json!([
            {"uuid":A,"status_hashes/installed_softwares":"abc","status_hashes/waptwua_updates_localstatus":null,"depends":"wxdemo-bureau, avec espace,wxdemo-nord","wapt_status/pending_reboot_reasons":["Windows Update"]},
            {"uuid":B,"status_hashes":{"installed_softwares":"","waptwua_updates_localstatus":"x"},"waptwua_status":{"last_scan_date":"2026-12-30T08:00:00"},"wapt_status":{"pending_reboot_reasons":[]}},
            {"uuid":C,"status_hashes/installed_softwares":"abc","wapt_status/pending_reboot_reasons":["x"]}
        ]))
    });
    let out = out.unwrap();
    assert!(seen[0].starts_with("/api/v1/hosts?limit=100000&no_default_columns=1&columns=uuid,status_hashes/installed_softwares"));
    assert_eq!((&out["software"], &out["updates"]), (&json!([key(A)]), &json!([key(B)])));
    assert_eq!(out["groups"], json!({key(A):["wxdemo-bureau","wxdemo-nord"]}));
    assert_eq!(out["dates"], json!({key(B):"2026-12-30T08:00:00"}));
    // Une liste vide dit « aucun redémarrage ». Un poste muet reste absent de la réponse.
    assert_eq!(out["reboot"], json!({key(A):true,key(B):false}));
    // Un serveur qui ne donne pas ces champs ne dit pas que rien n’a été reçu.
    let out = ask(json!({"op":"fleetRead"}), |_| good(json!([{"uuid":A,"wapt_status":{"pending_reboot_reasons":null}},{"uuid":B}]))).0.unwrap();
    assert!(out["software"].is_null() && out["updates"].is_null() && out["groups"].is_null() && out["reboot"].is_null());
}
#[test]
fn un_correctif_se_lit_par_numero_sans_accepter_d_identifiant() {
    let known = json!([
        {"update_id":"aaaaaaaa-1","title":"Mise à jour cumulative x64","kbids":["5062553"],"severity":"Critical","product":"Windows 11"},
        {"update_id":"aaaaaaaa-2","title":"Mise à jour cumulative ARM64","kbids":"KB5062553"},
        {"update_id":"aaaaaaaa-3","title":"Autre","kbids":["5000001"]},
        {"update_id":"mauvais id&x=1","title":"Piège","kbids":["5062553"]},
        {"update_id":"aaaaaaaa-4","title":"Pilote Demo","kbids":[]}
    ]);
    let list = ask(json!({"op":"fleetUpdates"}), |_| good(known.clone())).0.unwrap();
    assert_eq!(list["updates"][0]["kb"], "KB5062553");
    assert_eq!(list["updates"][0]["titles"].as_array().unwrap().len(), 3);
    assert_eq!((list["updates"].as_array().unwrap().len(), &list["unnumbered"]), (2, &json!(1)), "Un pilote sans numéro est compté à part");
    let (out, seen, _) = ask(json!({"op":"fleetUpdate","kb":" kb05062553 "}), |path| {
        if path.starts_with(UPDATES) {
            return good(known.clone());
        }
        good(json!([
            {"host":A,"update_id":"aaaaaaaa-1","status":"OK","install_date":"2026-12-10T09:00:00"},
            {"host_id":B,"update_id":"aaaaaaaa-2","status":"","installed":false},
            {"host":C,"update_id":"aaaaaaaa-2","status":"MISSING"}
        ]))
    });
    let out = out.unwrap();
    assert!(seen[1].contains("&wua_uuids=aaaaaaaa-1,aaaaaaaa-2&columns=") && !seen[1].contains("mauvais"));
    assert_eq!((&out["kb"], &out["known"], &out["stray"]), (&json!("KB5062553"), &json!(true), &json!(1)));
    assert_eq!(out["rows"][0], json!({"uuid":key(A),"kb":"KB5062553","title":"Mise à jour cumulative x64","status":"OK","date":"2026-12-10T09:00:00"}));
    assert_eq!(out["rows"][1]["status"], "Non installée");
    // Inconnu de WAPT : aucune lecture de poste, et ce n’est pas « manquant ».
    let (out, seen, _) = ask(json!({"op":"fleetUpdate","kb":"KB7"}), |_| good(known.clone()));
    assert!(out.unwrap()["known"] == false && seen.len() == 1);
    for bad in ["", "KB", "KB12x", "0", "KB1234567890123", "é1"] {
        assert!(ask(json!({"op":"fleetUpdate","kb":bad}), |_| panic!("aucune lecture")).0.is_err(), "{bad}");
    }
}
#[test]
fn un_audit_lit_vingt_postes_au_plus_et_des_cles_de_la_liste() {
    let uids: Vec<String> = (0..21).map(|i| format!("4C4C4544-0042-3010-8051-B4C04F4A{:04}", i + 5000)).collect();
    let run = |uuids: Value, preset: &str| {
        let mut q = Queries::default();
        uids.iter().for_each(|u| drop(q.by_id.insert(key(u), Some("PC".into()))));
        let mut seen = vec![];
        let out = q.run(&json!({"op":"fleetAudit","preset":preset,"uuids":uuids}), |path| {
            seen.push(path.to_owned());
            Ok(json!({"http_status":200,"content":{"success":true,"result":[]}}))
        });
        (out, seen)
    };
    let (out, seen) = run(json!(uids[..20]), "secureBoot");
    assert_eq!(out.unwrap()["rows"].as_array().unwrap().len(), 20, "Un poste sans audit garde sa ligne");
    assert!(seen.len() == 1 && seen[0].contains("&latest_only=1&") && seen[0].contains("&section=host_inventory&keys=dmi,wmi&") && seen[0].len() < 8_192);
    for (uuids, preset) in [
        (json!(uids), "secureBoot"),
        (json!([]), "secureBoot"),
        (json!([uids[0], uids[0].to_lowercase()]), "secureBoot"),
        (json!(["inconnu"]), "secureBoot"),
        (json!([uids[0]]), "host_inventory/wmi"),
        (json!([uids[0]]), ""),
    ] {
        let (out, seen) = run(uuids.clone(), preset);
        assert!(out.is_err() && seen.is_empty(), "{uuids} {preset}");
    }
}
#[test]
fn une_valeur_d_audit_est_reconnue_ou_absente() {
    let dmi = json!({"BIOS_Information":{"Vendor":"Fabricant Demo","Version":"1.7","Release_Date":"03/21/2024","Characteristics":["PCI is supported","UEFI is supported"]}});
    let wmi = json!({"Win32_BIOS":{"SMBIOSBIOSVersion":"9.9","Manufacturer":"password=NON"},"Win32_ComputerSystem":[{"Model":"Poste Demo"}]});
    let (out, ..) = ask(json!({"op":"fleetAudit","preset":"secureBoot","uuids":[A,B]}), |_| {
        good(json!([
            {"host":A,"value_section":"host_inventory","value_key":"dmi","value":dmi.to_string(),"value_date":"2026-12-29T07:00:00"},
            {"host":A,"value_section":"host_inventory","value_key":"wmi","value":wmi,"value_date":"2026-12-30T07:00:00"},
            {"host":B,"value_section":"host_inventory","value_key":"wmi","value":wmi},
            {"host":B,"value_section":"autre","value_key":"dmi","value":dmi}
        ]))
    });
    let out = out.unwrap();
    assert_eq!(out["columns"], json!(["UEFI","Constructeur du BIOS","Version du BIOS","Date du BIOS","Modèle"]));
    assert_eq!(out["rows"][0], json!({"uuid":key(A),"read":true,"values":["Pris en charge","Fabricant Demo","1.7","2024-03-21","Poste Demo"],"date":"2026-12-30T07:00:00"}));
    // Rien de secret, rien d’une autre section, et une valeur absente reste vide.
    assert_eq!(out["rows"][1]["values"], json!(["","","9.9","","Poste Demo"]));
    // Les noms des clés, sans aucune valeur.
    let (out, seen, _) = ask(json!({"op":"fleetAudit","preset":"keys","uuids":[A]}), |_| {
        good(json!([{"host":A,"value_section":"demo","value_key":"etat","value":"NON","value_date":"2026-12-30T07:00:00"}]))
    });
    let out = out.unwrap();
    assert!(!seen[0].contains("value&") && !seen[0].ends_with(",value") && !out.to_string().contains("NON"));
    assert_eq!(out["rows"], json!([{"uuid":key(A),"section":"demo","key":"etat","date":"2026-12-30T07:00:00"}]));
    let many: Vec<Value> = (0..VALUES).map(|_| json!({"host":A,"value_section":"x","value_key":"y"})).collect();
    let (out, ..) = ask(json!({"op":"fleetAudit","preset":"battery","uuids":[A]}), |_| good(json!(many)));
    assert_eq!(out.unwrap()["truncated"], true);
}
/// La page propose les mêmes choix d’audit que cette liste.
#[test]
fn la_page_propose_les_choix_de_la_liste_fermee() {
    let page = include_str!("../../interface/applications.js");
    let list = page.split("/*audits*/").nth(1).expect("liste de la page");
    let ids: Vec<&str> = list.split("id:'").skip(1).filter_map(|s| s.split('\'').next()).collect();
    let mut wanted: Vec<&str> = PRESETS.iter().map(|(id, _)| *id).collect();
    wanted.push(SURVEY);
    assert_eq!(ids, wanted);
    assert!(page.contains(&format!("LOT={LOT}")));
}
