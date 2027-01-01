use super::super::{card, json, Directory};
use super::*;

fn list() -> Value {
    json!({"action":"DirectoryBrowse","op":"list","kind":"all","base":"","query":"","prefix":false,"recursive":false})
}
#[test]
fn exact_identifiers_preserve_the_chosen_branch_and_type() {
    let mut input = list();
    input["kind"] = json!("group");
    input["base"] = json!(format!("OU=Essai,{}", root()));
    input["query"] = json!("GUID: 12345678-9abc-def0-1122-334455667788");
    let q = Request::parse(&input).unwrap();
    assert_eq!(q.base, input["base"]);
    assert!(!q.recursive);
    assert_eq!(
        q.filter(),
        r"(&(objectCategory=group)(objectGUID=\78\56\34\12\bc\9a\f0\de\11\22\33\44\55\66\77\88))"
    );
    input["query"] = json!("sid:S-1-5-32-544");
    assert_eq!(
        Request::parse(&input).unwrap().filter(),
        r"(&(objectCategory=group)(objectSid=\01\02\00\00\00\00\00\05\20\00\00\00\20\02\00\00))"
    );
    input["prefix"] = json!(true);
    assert!(Request::parse(&input).is_err());
    input["prefix"] = json!(false);
    for query in [
        "guid:abc",
        "sid:S-1-5-32-544*",
        "sid:S-1-5-32-4294967296",
        "sid:S-1-5-32-544)(name=*)",
        "sid:S-1-5",
    ] {
        input["query"] = json!(query);
        assert!(Request::parse(&input).is_err());
    }
}
fn detail(kind: &str) -> Value {
    json!({"action":"DirectoryBrowse","op":"detail","kind":kind,
    "dn":format!("CN=Exemple,OU=Test,{}",root()),"id":"01010101-0101-0101-0101-010101010101"})
}
fn sample(category: &str) -> Object {
    Object {
        guid: [1; 16],
        dn: format!("CN=Exemple,OU=Test,{}", root()),
        name: "Exemple".into(),
        category: format!(
            "CN={category},CN=Schema,CN=Configuration,{}",
            super::super::ROOT
        ),
        ..Default::default()
    }
}

#[test]
fn field_rights_reuse_the_editor_allowlist_only_on_the_matching_detail() {
    for (kind, category) in [
        ("user", "Person"),
        ("group", "Group"),
        ("computer", "Computer"),
    ] {
        for full in [false, true] {
            let input = if full { detail(kind) } else { list() };
            let q = Request::parse(&input).unwrap();
            let mut rows = Rows::new(&q);
            let mut obj = sample(category);
            if !full {
                obj.dn = format!("CN=Exemple,{}", root())
            }
            obj.delegation = Delegation::read(
                [
                    "privateAttribute",
                    "displayName",
                    "telephoneNumber",
                    "mEmBeR",
                    "location",
                    "accountExpires",
                ]
                .into_iter()
                .map(|s| Some(s.to_owned())),
            );
            rows.push(obj).unwrap();
            let result = rows.finish().unwrap();
            assert!(!result.to_string().contains("privateAttribute"));
            let row = &result["rows"][0];
            assert_eq!(row.get("fieldRights").is_some(), full);
            if full {
                let hints = &row["fieldRights"];
                assert_eq!(hints["description"], false);
                for (key, target) in [
                    ("phone", "user"),
                    ("display", "user"),
                    ("member", "group"),
                    ("location", "computer"),
                    ("accountExpires", "user"),
                ] {
                    if kind == target {
                        assert_eq!(hints[key], true, "{key}");
                    } else {
                        assert!(hints.get(key).is_none());
                    }
                }
            }
        }
    }
}

#[test]
fn effective_attributes_are_two_hints_on_single_account_details_only() {
    let hint = || {
        Delegation::read(
            ["UsErAcCoUnTcOnTrOl", "otherAttribute"]
                .into_iter()
                .map(|name| Some(name.into())),
        )
    };
    for (req, category, expected) in [
        (
            detail("user"),
            "Person",
            json!({"enable":true,"unlock":false}),
        ),
        (detail("computer"), "Computer", json!({"enable":true})),
        (detail("group"), "Group", Value::Null),
        (list(), "Computer", Value::Null),
    ] {
        let request = Request::parse(&req).unwrap();
        let mut rows = Rows::new(&request);
        let mut object = sample(category);
        if request.id.is_none() {
            object.dn = format!("CN=Exemple,{}", root())
        }
        object.delegation = hint();
        rows.push(object).unwrap();
        let row = &rows.finish().unwrap()["rows"][0];
        assert_eq!(row["delegation"], expected);
        assert!(!row.to_string().contains("otherAttribute"));
    }
    for bad in [
        vec![],
        vec![None],
        vec![Some("lockoutTime".into()), None],
        vec![Some("bad name".into())],
    ] {
        assert!(Delegation::read(bad.into_iter()).is_none());
    }
    let request = Request::parse(&detail("user")).unwrap();
    let mut rows = Rows::new(&request);
    let mut user = sample("Person");
    user.delegation = Delegation::read([Some("LOCKOUTTIME".into())].into_iter());
    rows.push(user).unwrap();
    assert_eq!(
        rows.finish().unwrap()["rows"][0]["delegation"],
        json!({"enable":false,"unlock":true})
    );
}

#[test]
fn current_lock_requires_computed_state_and_uses_windows_time() {
    let request = Request::parse(&detail("user")).unwrap();
    for (computed, locked) in [("", Value::Null), ("0", json!(false)), ("16", json!(true))] {
        let mut user = sample("Person");
        user.flags = "512".into();
        user.account = "exemple".into();
        user.computed = computed.into();
        user.lockout = "116444736000000000".into();
        let mut rows = Rows::new(&request);
        rows.push(user).unwrap();
        let row = &rows.finish().unwrap()["rows"][0];
        assert_eq!(row["locked"], locked);
        assert_eq!(
            super::super::recovery::eligible("accountUnlock", row),
            locked == true
        );
        assert_eq!(
            super::super::recovery::locked_since(row).as_deref(),
            (locked == true).then_some("01/01/1970 à 00 h 00 UTC")
        );
    }
}

#[test]
fn commands_are_closed() {
    let v = list();
    let mut directory = Directory::default();
    assert_eq!(directory.browse(&v, &|| true), Err(CANCELLED.into()));
    let q = Request::parse(&v).unwrap();
    assert_eq!(q.base, root());
    assert_eq!(q.kind, Kind::All);
    assert!(!q.recursive);
    let mut tagged = v.clone();
    tagged["target"] = json!("poste");
    assert_eq!(Request::parse(&tagged).unwrap().base, root());
    for (key, bad) in [
        ("filter", json!("*")),
        ("server", json!("test")),
        ("keys", json!([])),
        ("op", json!("modify")),
        ("kind", json!("container")),
        ("kind", json!("*")),
        ("recursive", json!("false")),
        ("base", json!(false)),
        ("query", json!(null)),
        ("query", json!("  ")),
        ("query", json!("n\nom")),
        ("query", json!("é".repeat(129))),
    ] {
        let mut bad_request = v.clone();
        bad_request[key] = bad;
        assert!(directory.run(&bad_request).is_err());
        assert!(Request::parse(&bad_request).is_err());
    }
    let mut extra = detail("user");
    extra["recursive"] = json!(true);
    assert!(Request::parse(&extra).is_err());
    let mut tree = json!({"action":"DirectoryBrowse","op":"tree","base":""});
    tree["query"] = json!("test");
    assert!(Request::parse(&tree).is_err());
}

#[test]
fn bases_check_components_and_escaping() {
    let mut v = list();
    for prefix in [
        r"OU=Test\, Nord,",
        r"OU=Test\2C Nord,",
        r"CN=Groupe\+Tests,OU=Site,",
        "OU=Équipe A,",
    ] {
        v["base"] = json!(format!("{prefix}{}", root().to_ascii_lowercase()));
        assert!(Request::parse(&v).is_ok(), "{prefix}");
    }
    for prefix in [
        r"OU=Hors\,",
        "OU=,",
        "OU=Test+CN=ABC,",
        "OU=t;CN=U,",
        "DC=Autre,",
        "OU=t\0,",
        r"OU=\00,",
        r"OU=\z,",
        r"OU=I,<GUID=AB>,",
        "OU=t,,",
        "CN=,",
        "CN= ,",
        "OU=t, LDAP://",
        " ,",
    ] {
        v["base"] = json!(format!("{prefix}{}", root()));
        assert!(Request::parse(&v).is_err(), "{prefix}");
    }
    for dn in [
        super::super::ROOT.to_string(),
        " ".to_string(),
        format!("OU=Test,{},DC=extra", root()),
        format!("{}{}", "OU=Test,".repeat(97), root()),
    ] {
        v["base"] = json!(dn);
        assert!(Request::parse(&v).is_err());
    }
    let mut d = detail("group");
    d["dn"] = json!(format!("OU=Exemple,{}", root()));
    assert!(Request::parse(&d).is_err());
}

#[test]
fn prefix_only_adds_one_wildcard_per_field() {
    let mut v = list();
    v["query"] = json!(r"xx\*)(c");
    let filter = Request::parse(&v).unwrap().filter();
    assert!(filter.contains(r"(name=xx\5c\2a\29\28c)"));
    assert!(!filter.contains('*'));
    v["prefix"] = json!(true);
    let filter = Request::parse(&v).unwrap().filter();
    assert_eq!(filter.matches('*').count(), 5);
    assert!(filter.contains(r"(sAMAccountName=xx\5c\2a\29\28c*)"));
    v["query"] = json!("é");
    assert!(Request::parse(&v).is_err());
    v["query"] = json!("éq");
    assert!(Request::parse(&v).is_ok());
}

#[test]
fn list_checks_scope_type_and_identifiers() {
    let q = Request::parse(&list()).unwrap();
    assert!(Rows::new(&q).push(sample("Person")).is_err());
    let mut v = list();
    v["base"] = json!(format!("OU=Test,{}", root()));
    let q = Request::parse(&v).unwrap();
    let mut rows = Rows::new(&q);
    let mut o = sample("Computer");
    o.guid = [
        0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f,
        0x10,
    ];
    o.flags = "4098".into();
    assert_eq!(rows.push(o), Ok(true));
    let result = rows.finish().unwrap();
    let r = &result["rows"][0];
    assert_eq!(r["kind"], "computer");
    assert_eq!(r["id"], "04030201-0605-0807-090a-0b0c0d0e0f10");
    assert_eq!(r["enabled"], false);
    assert!(r.get("groups").is_none());
    assert!(r.get("members").is_none());
    assert!(Rows::new(&q).push(sample("Container")).is_err());
    let mut bad = sample("Person");
    bad.guid = [0; 16];
    assert!(Rows::new(&q).push(bad).is_err());
    let mut rows = Rows::new(&q);
    rows.push(sample("Person")).unwrap();
    assert!(rows.push(sample("Person")).is_err());
    v["kind"] = json!("computer");
    let q = Request::parse(&v).unwrap();
    assert!(Rows::new(&q).push(sample("Group")).is_err());
}

fn identity(kind: &str) -> Value {
    json!({"action":"DirectoryBrowse","op":"identity","kind":kind,
        "id":"04030201-0605-0807-090A-0B0C0D0E0F10"})
}

#[test]
fn identity_uses_only_the_binary_guid_type_and_authorized_root() {
    let request = identity("computer");
    let q = Request::parse(&request).unwrap();
    assert_eq!(q.base, root());
    assert!(q.recursive && q.id.is_none() && q.nested.is_none());
    assert_eq!(
        q.filter(),
        r"(&(objectCategory=computer)(objectGUID=\01\02\03\04\05\06\07\08\09\0a\0b\0c\0d\0e\0f\10))"
    );
    let mut metacharacters = identity("user");
    metacharacters["id"] = json!("2928002a-005c-0000-0000-000000000000");
    assert_eq!(
        Request::parse(&metacharacters).unwrap().filter(),
        r"(&(&(objectCategory=person)(objectClass=user))(objectGUID=\2a\00\28\29\5c\00\00\00\00\00\00\00\00\00\00\00))"
    );
    for key in [
        "target",
        "base",
        "dn",
        "filter",
        "query",
        "recursive",
        "prefix",
        "key",
    ] {
        let mut bad = request.clone();
        bad[key] = json!("");
        assert!(Request::parse(&bad).is_err(), "{key}");
    }
    for kind in ["", "all", "ou", "container", "*"] {
        assert!(Request::parse(&identity(kind)).is_err());
    }
    for id in [
        "",
        "00000000-0000-0000-0000-000000000000",
        "04030201-0605-0807-090A-0B0C0D0E0F1*",
        "04030201-0605-0807-090A-0B0C0D0E0Fé",
        "0403020106050807090A0B0C0D0E0F10",
    ] {
        let mut bad = request.clone();
        bad["id"] = json!(id);
        assert!(Request::parse(&bad).is_err(), "{id}");
    }
}

#[test]
fn identity_tracks_one_moved_or_renamed_object_without_accepting_replacements() {
    for (kind, category) in [
        ("user", "Person"),
        ("computer", "Computer"),
        ("group", "Group"),
    ] {
        let q = Request::parse(&identity(kind)).unwrap();
        let matching = || {
            let mut item = sample(category);
            item.guid = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
            item.dn = format!("CN=Nouveau,OU=Destination,OU=Essai,{}", root());
            item.name = "Nouveau".into();
            item
        };
        let mut rows = Rows::new(&q);
        rows.push(matching()).unwrap();
        let reply = rows.finish().unwrap();
        assert_eq!(reply["op"], "list");
        assert_eq!(reply["base"], root());
        assert_eq!(reply["partial"], false);
        assert_eq!(reply["rows"].as_array().unwrap().len(), 1);
        let row = &reply["rows"][0];
        assert_eq!(row["id"], "04030201-0605-0807-090a-0b0c0d0e0f10");
        assert_eq!(row["dn"], matching().dn);
        assert_eq!(row["kind"], kind);
        assert!(row.get("groups").is_none());
        assert!(Rows::new(&q).finish().is_err());
        let mut outside = matching();
        outside.dn = "CN=Nouveau,OU=Autre,DC=ailleurs,DC=invalid".into();
        assert!(Rows::new(&q).push(outside).is_err());
        let mut recreated = matching();
        recreated.guid[0] = 77;
        assert!(Rows::new(&q).push(recreated).is_err());
        let mut wrong = matching();
        wrong.category = if kind == "group" {
            "CN=Person"
        } else {
            "CN=Group"
        }
        .into();
        assert!(Rows::new(&q).push(wrong).is_err());
        let mut rows = Rows::new(&q);
        rows.push(matching()).unwrap();
        assert!(rows.push(matching()).is_err());
    }
}
#[test]
fn tree_uses_direct_branches_only() {
    let v = json!({"action":"DirectoryBrowse","op":"tree","base":""});
    let q = Request::parse(&v).unwrap();
    assert!(Rows::new(&q).push(sample("Organizational-Unit")).is_err());
    assert!(Rows::new(&q).push(sample("Group")).is_err());
    let mut rows = Rows::new(&q);
    let mut ou = sample("Organizational-Unit");
    ou.dn = format!("OU=Exemple,{}", root());
    rows.push(ou).unwrap();
    let mut c = sample("Container");
    c.guid = [2; 16];
    c.dn = format!("CN=Test,{}", root());
    c.name = "Test".into();
    rows.push(c).unwrap();
    let result = rows.finish().unwrap();
    assert_eq!(result["op"], "tree");
    assert_eq!(result["rows"][0]["kind"], "ou");
    assert_eq!(result["rows"][1]["kind"], "container");
    assert_eq!(result["partial"], false);
}
#[test]
fn detail_must_still_match_the_requested_identity() {
    for id in [
        "",
        "bb",
        "00000000-0000-0000-0000-000000000000",
        "01010101-0101-0101-0101-01010101010s",
    ] {
        let mut v = detail("user");
        v["id"] = json!(id);
        assert!(Request::parse(&v).is_err());
    }
    assert!(Request::parse(&detail("all")).is_err());
    let q = Request::parse(&detail("user")).unwrap();
    assert!(Rows::new(&q).finish().is_err());
    let mut moved = sample("Person");
    moved.dn = format!("CN=Exemple,OU=Autre,{}", root());
    assert!(Rows::new(&q).push(moved).is_err());
    let mut replaced = sample("Person");
    replaced.guid = [2; 16];
    assert!(Rows::new(&q).push(replaced).is_err());
    assert!(Rows::new(&q).push(sample("Computer")).is_err());
    let mut rows = Rows::new(&q);
    let mut user = sample("Person");
    user.changed = "20261231131500.0Z".into();
    user.department = "Test".into();
    rows.push(user).unwrap();
    let result = rows.finish().unwrap();
    let r = &result["rows"][0];
    assert_eq!(r["kind"], "user");
    assert_eq!(r["department"], "Test");
    assert_eq!(r["changed"], "2026-12-31T13:15:00Z");
    assert!(r["enabled"].is_null());
    assert!(r.get("members").is_none());
}
#[test]
fn professional_profile_fields_stay_on_the_user_card() {
    let mut list = list();
    list["recursive"] = json!(true);
    for (input, category, visible) in [
        (list, "Person", false),
        (detail("user"), "Person", true),
        (detail("group"), "Group", false),
    ] {
        let q = Request::parse(&input).unwrap();
        let mut rows = Rows::new(&q);
        let mut obj = sample(category);
        obj.profile_text = vec![
            ("given", "Exemple".into()),
            ("city", "Ville".into()),
            ("mobile", "+33 0 00".into()),
            ("otherPhone", "01 ; 02".into()),
            ("otherMobile", "02 ; 01".into()),
            ("otherFax", "abc".into()),
            ("fax", "0\n1".into()),
            ("street", "Ligne\ninvalide".into()),
            ("unexpected", "exclu".into()),
        ];
        rows.push(obj).unwrap();
        let result = rows.finish().unwrap();
        let row = &result["rows"][0];
        assert!(row.get("unexpected").is_none());
        for omitted in ["otherMobile", "otherFax", "fax"] {
            assert!(row.get(omitted).is_none());
        }
        if visible {
            assert_eq!(row["given"], "Exemple");
            assert_eq!(row["city"], "Ville");
            assert_eq!(row["mobile"], "+33 0 00");
            assert_eq!(row["otherPhone"], "01 ; 02");
            assert_eq!(row["street"], "");
        } else {
            assert!(row.get("mobile").is_none() && row.get("otherPhone").is_none());
            assert!(row.get("given").is_none() && row.get("city").is_none());
        }
    }
}
#[test]
fn le_responsable_pour_copie_est_reserve_aux_utilisateurs_du_perimetre() {
    let manager = format!("CN=Responsable,OU=Test,{}", root());
    let mut demande = list();
    demande["copyManager"] = json!(true);
    assert!(Request::parse(&demande).is_err());
    for (category, dn, enabled, expected) in [
        ("Person", manager.as_str(), false, false),
        ("Person", manager.as_str(), true, true),
        ("Computer", manager.as_str(), true, false),
        ("Group", manager.as_str(), true, false),
        ("Person", "CN=Hors,DC=ailleurs,DC=invalid", true, false),
        ("Person", "", true, false),
    ] {
        let mut request = Request::parse(&list()).unwrap();
        request.copy_manager = enabled;
        let mut rows = Rows::new(&request);
        let mut obj = sample(category);
        obj.dn = format!("CN=Exemple,{}", root());
        obj.manager = dn.into();
        obj.mail = "secret@example.invalid".into();
        rows.push(obj).unwrap();
        let row = &rows.finish().unwrap()["rows"][0];
        assert_eq!(row.get("copyManager").is_some(), expected);
        if expected {
            assert_eq!(row["copyManager"], manager);
        }
        assert!(row.get("manager").is_none() && row.get("mail").is_none());
    }
}

#[test]
fn contact_and_group_metadata_are_only_available_on_the_corresponding_detail() {
    let manager = format!("CN=Responsable,OU=Test,{}", root());
    for (category, kind) in [
        ("Person", "user"),
        ("Computer", "computer"),
        ("Group", "group"),
    ] {
        for full in [false, true] {
            let request = Request::parse(&if full { detail(kind) } else { list() }).unwrap();
            let mut rows = Rows::new(&request);
            let mut obj = sample(category);
            if !full {
                obj.dn = format!("CN=Exemple,{}", root());
            }
            obj.upn = "exemple@example.test".into();
            obj.mail = "contact@example.test".into();
            obj.manager = manager.clone();
            obj.location = "Salle de test".into();
            obj.title = "Technicien".into();
            obj.phone = "000".into();
            obj.description = "Exemple".into();
            obj.group_type = "-2147483646".into();
            obj.usn_changed = "9007199254740993".into();
            rows.push(obj).unwrap();
            let row = &rows.finish().unwrap()["rows"][0];
            assert_eq!(row.get("description").is_some(), full);
            assert_eq!(row.get("mail").is_some(), full && kind != "computer");
            assert_eq!(row.get("manager").is_some(), full);
            assert_eq!(row.get("location").is_some(), full && kind == "computer");
            if full && kind == "computer" {
                assert_eq!(row["manager"], manager);
                assert_eq!(row["location"], "Salle de test");
            }
            for key in ["upn", "phone", "title"] {
                assert_eq!(row.get(key).is_some(), full && kind == "user");
            }
            for key in ["groupType", "usnChanged"] {
                assert_eq!(row.get(key).is_some(), full && kind == "group");
            }
            if full && kind == "group" {
                assert_eq!(row["manager"], manager);
                assert_eq!(row["groupType"], -2147483646i32);
                assert_eq!(row["usnChanged"], "9007199254740993");
            }
        }
    }
}

#[test]
fn contact_detail_drops_foreign_manager_and_malformed_group_metadata() {
    let request = Request::parse(&detail("group")).unwrap();
    let mut rows = Rows::new(&request);
    let mut obj = sample("Group");
    obj.manager = "CN=Responsable,DC=example,DC=test".into();
    obj.description = "x".repeat(513);
    obj.mail = "contact\n@example.test".into();
    obj.group_type = "2147483648".into();
    obj.usn_changed = "-1".into();
    rows.push(obj).unwrap();
    let row = &rows.finish().unwrap()["rows"][0];
    for key in ["manager", "description", "mail", "usnChanged"] {
        assert_eq!(row[key], "", "{key}");
    }
    assert!(row["groupType"].is_null());
}

#[test]
fn group_relations_are_direct_bounded_and_in_scope() {
    let q = Request::parse(&detail("group")).unwrap();
    let mut rows = Rows::new(&q);
    let mut g = sample("Group");
    let dn = format!(r"CN=Parc\, Nord,OU=Groupes,{}", root());
    g.groups.push(dn.clone());
    g.groups.push(dn.clone());
    g.groups.push(format!("CN=Externe,{}", super::super::ROOT));
    for n in 0..602 {
        g.members.push(format!("CN=Membre {n},OU=Test,{}", root()));
    }
    rows.push(g).unwrap();
    let result = rows.finish().unwrap();
    assert_eq!(result["op"], "detail");
    let r = &result["rows"][0];
    assert_eq!(r["groups"], json!([dn]));
    assert_eq!(r["members"].as_array().unwrap().len(), card::GROUP_LIMIT);
    assert_eq!(r["groupsPartial"], true);
    assert_eq!(r["membersPartial"], true);
    assert_eq!(result["partial"], true);
    assert!(!result["warning"].as_str().unwrap().is_empty());
}
#[test]
fn no_hundred_or_thousand_machine_ceiling() {
    let mut v = list();
    v["recursive"] = json!(true);
    let q = Request::parse(&v).unwrap();
    let mut rows = Rows::new(&q);
    for n in (1u128..=2843).rev() {
        let mut c = sample("Computer");
        c.guid = n.to_le_bytes();
        c.flags = "4096".into();
        c.name = format!("PC-{n:04}");
        c.dn = format!("CN={},OU=Site,OU=Test,{}", c.name, root());
        assert_eq!(rows.push(c), Ok(true));
    }
    let result = rows.finish().unwrap();
    assert_eq!(result["rows"].as_array().unwrap().len(), 2843);
    assert_eq!(result["rows"][0]["name"], "PC-0001");
    assert_eq!(result["rows"][2842]["name"], "PC-2843");
    assert_eq!(result["rows"][2842]["enabled"], true);
    assert_eq!(result["partial"], false);
}

fn ldap_request(expr: &str) -> Value {
    json!({"action":"DirectoryBrowse","op":"list","base":format!("OU=Test,{}",root()),
        "kind":"computer","recursive":false,"ldap":expr})
}

#[test]
fn ldap_filter_normalizes_utf8_and_escapes_inside_fixed_type_and_scope() {
    let v = ldap_request("  (&\n (NAME=PC-*) (| (department=Équipe A)(department=\\c3\\89quipe B))\n (!(dNSHostName=*)) ) ");
    let q = Request::parse(&v).unwrap();
    assert_eq!(q.base, format!("OU=Test,{}", root()));
    assert!(!q.recursive && q.id.is_none() && q.identity.is_none() && q.nested.is_none());
    assert_eq!(q.filter(), "(&(objectCategory=computer)(&(name=PC-*)(|(department=Équipe A)(department=Équipe B))(!(dNSHostName=*))))");
    let mut rows = Rows::new(&q);
    assert!(rows.push(sample("Computer")).unwrap());
    assert_eq!(rows.finish().unwrap()["op"], "list");
    assert!(Rows::new(&q).push(sample("Person")).is_err());
    let mut outside = sample("Computer");
    outside.dn = format!("CN=Exemple,OU=Voisine,{}", root());
    assert!(Rows::new(&q).push(outside).is_err());
    let mut descendant = sample("Computer");
    descendant.dn = format!("CN=Exemple,OU=Deux,OU=Test,{}", root());
    assert!(Rows::new(&q).push(descendant).is_err());
    let mut v = ldap_request(r"(cn=Anne\28test\29\2A\5C/É*)");
    v["recursive"] = json!(true);
    let q = Request::parse(&v).unwrap();
    assert!(q.recursive);
    let mut descendant = sample("Computer");
    descendant.dn = format!("CN=Exemple,OU=Deux,OU=Test,{}", root());
    assert!(Rows::new(&q).push(descendant).unwrap());
    assert_eq!(
        q.filter(),
        r"(&(objectCategory=computer)(cn=Anne\28test\29\2a\5c\2fÉ*))"
    );
    let stored = q.ldap.as_deref().unwrap();
    assert_eq!(validate_ldap_filter(stored).unwrap(), stored);
    for attr in LDAP_ATTRIBUTES {
        let expr = format!("({attr}=*)");
        assert_eq!(validate_ldap_filter(&expr).unwrap(), expr);
    }
}

#[test]
fn ldap_filter_refuses_extensions_unlisted_fields_and_ambiguous_scope() {
    for expr in [
        "",
        " ",
        "name=Exemple",
        "(&)",
        "(|)",
        "(!)",
        "(!(cn=abc)(cn=def))",
        "(department=)",
        "(name= )",
        "(name=A)(name=B)",
        "(&(cn=ab)",
        "(cn=ab))",
        "(cn=ab(cd))",
        "(cn=\\)",
        "(cn=\\GG)",
        "(cn=\\c3)",
        "(cn=\\00)",
        "(cn=\\0a)",
        "(cn=\n)",
        "(cn=\\ff)",
        "(cn=ldap://example.test)",
        "(cn~=abc)",
        "(cn>=abc)",
        "(cn<=abc)",
        "(cn;binary=abc)",
        "(cn:dn:=abc)",
        "(member=*)",
        "(memberOf=*)",
        "(distinguishedName=*)",
        "(objectSid=*)",
        "(objectGUID=*)",
        "(unicodePwd=*)",
        "(msLAPS-Password=*)",
        "(nTSecurityDescriptor=*)",
        "(objectClass=other)",
        "(objectCategory=pe*)",
        "(objectCategory=contact)",
        "(cn=**)",
        "(cn=*x*)",
        "(cn=ab**cd)",
        "(cn=*aa*bb*cc*)",
    ] {
        assert!(Request::parse(&ldap_request(expr)).is_err(), "{expr:?}");
    }
    for key in [
        "target",
        "dn",
        "filter",
        "query",
        "prefix",
        "server",
        "attributes",
        "id",
        "key",
    ] {
        let mut v = ldap_request("(name=Exemple)");
        v[key] = json!("");
        assert!(Request::parse(&v).is_err(), "{key}");
    }
    for key in ["base", "kind", "recursive"] {
        let mut v = ldap_request("(name=Exemple)");
        v.as_object_mut().unwrap().remove(key);
        assert!(Request::parse(&v).is_err(), "{key}");
    }
    let mut v = ldap_request("(name=Exemple)");
    v["base"] = json!("OU=Extérieure,DC=ailleurs,DC=invalid");
    assert!(Request::parse(&v).is_err());
    for mut bad in [
        detail("user"),
        identity("computer"),
        json!({"action":"DirectoryBrowse","op":"tree","base":""}),
    ] {
        bad["ldap"] = json!("(name=Exemple)");
        assert!(Request::parse(&bad).is_err());
    }
}

#[test]
fn ldap_escaped_octets_cannot_add_a_wildcard_or_parenthesis() {
    for octet in 0u8..=255 {
        let result = validate_ldap_filter(&format!(r"(name=\{octet:02x}a)"));
        if !octet.is_ascii() || octet.is_ascii_control() {
            assert!(result.is_err());
            continue;
        }
        let value = result.unwrap();
        assert_eq!(validate_ldap_filter(&value).unwrap(), value);
        assert_eq!(value.chars().filter(|c| matches!(c, '(' | ')')).count(), 2);
        assert!(!value.contains('*'));
    }
}

#[test]
fn ldap_filter_limits_depth_length_conditions_and_substring_cost() {
    let nested = |n| format!("{}(name=Exemple){}", "(!".repeat(n), ")".repeat(n));
    assert!(validate_ldap_filter(&nested(5)).is_ok());
    assert!(validate_ldap_filter(&nested(6)).is_err());
    let group = |n, clause: &str| format!("(|{})", clause.repeat(n));
    assert!(validate_ldap_filter(&group(16, "(cn=Test)")).is_ok());
    assert!(validate_ldap_filter(&group(17, "(cn=Test)")).is_err());
    assert!(validate_ldap_filter(&group(16, "(!(cn=Test))")).is_err());
    assert!(validate_ldap_filter(&group(12, "(cn=PC-*)")).is_ok());
    assert!(validate_ldap_filter(&group(13, "(cn=PC-*)")).is_err());
    assert!(validate_ldap_filter(&group(4, "(cn=*est*)")).is_ok());
    assert!(validate_ldap_filter(&group(5, "(cn=*est*)")).is_err());
    assert!(validate_ldap_filter(&format!("(cn={})", "a".repeat(129))).is_err());
    assert!(validate_ldap_filter(&format!("(cn=Exemple){}", " ".repeat(1024))).is_err());
    assert!(validate_ldap_filter(&group(3, &format!("(cn={})", "/".repeat(128)))).is_err());
}

#[test]
fn exact_dn_is_a_literal_scoped_equality_and_keeps_the_requested_type() {
    let base = format!("OU=Essai,{}", root());
    let dn = format!(r"CN=Nom\, Test*)(test,{}", base);
    let mut input = list();
    input["base"] = json!(base);
    input["kind"] = json!("group");
    for term in [dn.clone(), format!("DN: {dn}")] {
        input["query"] = json!(term);
        let q = Request::parse(&input).unwrap();
        assert_eq!(q.base, base);
        assert!(!q.recursive);
        assert!(q.id.is_none() && q.ldap.is_none());
        let filter = q.filter();
        assert_eq!(
            filter,
            format!(
                "(&(objectCategory=group)(distinguishedName={}))",
                identifiers::escaped(dn.as_bytes())
            )
        );
        assert!(!filter.contains('*'));
        assert!(filter.contains(r"\5c\2c"));
        assert!(filter.contains(r"\2a\29\28"));
    }
    input["prefix"] = json!(true);
    assert!(Request::parse(&input).is_err());
    input["query"] = json!("cn=Nom");
    assert!(Request::parse(&input)
        .unwrap()
        .filter()
        .contains("(name=cn=Nom*)"));
}

#[test]
fn exact_dn_respects_branch_boundaries_and_recursive_opt_in() {
    let mut input = list();
    let base = format!("OU=Exemple,{}", root());
    input["base"] = json!(base);
    let dn = format!("CN=Personne,{}{base}", "OU=Unite,".repeat(18));
    assert!(dn.len() > 128);
    input["query"] = json!(dn);
    let err = Request::parse(&input).unwrap_err();
    assert!(err.contains("Inclure les sous-unités"));
    input["recursive"] = json!(true);
    assert_eq!(
        Request::parse(&input).unwrap().exact_dn.as_deref(),
        Some(dn.as_str())
    );
    for term in [
        "dn:".into(),
        format!("dn: OU=Equipe,{base}"),
        format!("dn: LDAP://CN=Personne,{base}"),
        format!("CN=Personne,OU=Voisins,{}", root()),
        format!(r"CN=Personne,OU=Autre\,{base}"),
        format!("CN=Personne,{base},DC=ailleurs"),
        format!(r"CN=Personne\00,{base}"),
        format!("CN=Personne\n,{base}"),
        format!("CN=Personne+UID=1,{base}"),
        format!("CN=,{}", base),
        format!("CN={},{base}", "x".repeat(MAX_DN)),
    ] {
        input["query"] = json!(term);
        assert!(Request::parse(&input).is_err(), "{term}");
    }
}

#[test]
fn exact_dn_rejects_another_or_repeated_object_but_allows_empty_results() {
    let mut input = list();
    input["recursive"] = json!(true);
    input["query"] = json!(sample("Person").dn);
    let q = Request::parse(&input).unwrap();
    assert_eq!(Rows::new(&q).finish().unwrap()["rows"], json!([]));
    let mut rows = Rows::new(&q);
    let mut other = sample("Person");
    other.dn = format!("CN=Autre,OU=Test,{}", root());
    assert!(rows.push(other).is_err());
    rows.push(sample("Person")).unwrap();
    let mut recreated = sample("Person");
    recreated.guid = [9; 16];
    assert!(rows.push(recreated).is_err());
    let result = rows.finish().unwrap();
    assert_eq!(result["op"], "list");
    assert_eq!(result["rows"][0]["dn"], input["query"]);
}
