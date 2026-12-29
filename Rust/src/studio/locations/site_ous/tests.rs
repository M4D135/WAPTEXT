use super::*;

const DOMAIN: &str = "example.invalid";
const SCOPE_DN: &str = "OU=District,DC=example,DC=invalid";
const ROOT: &str = "OU=Agences,OU=District,DC=example,DC=invalid";
const OTHER: &str = "OU=Annexes,OU=District,DC=example,DC=invalid";

fn catalog(mut cfg: Value) -> Catalog {
    if cfg.get("OUSite").is_none() {
        cfg["OUSite"] = json!([{"Nom":"Agences","OU":ROOT}]);
    }
    let mut catalog = Catalog::default();
    let projected = directory(&cfg, &mut catalog).unwrap();
    assert!(!projected.to_string().contains("DC="));
    catalog
}

fn apply(catalog: &Catalog, rows: &mut [Value]) -> Result<(), String> {
    let labels = rows
        .iter()
        .map(|r| r["label"].as_str().unwrap().to_owned())
        .collect();
    Catalog::apply(&[(1, catalog)], rows, &labels).map(|_| ())
}

#[test]
fn suffixes_des_ou_et_services_retrouves_par_alias() {
    let mut c = catalog(json!({
        "CONF":[{"Domaine":"EXAMPLE.INVALID"}],
        "DEBUG":{"GUI":" false ","HorsDomaine":false,"Simulation":"FALSE"},
        "NameCatalogue":[{"Site":"QZ","Service":"007"}],
        "ReferenceData":{"ServiceLabels":[{"Site":"QZ","Service":"012","Name":"EXCLU"}]}
    }));
    let mut rows = [
        record("Campus"),
        record("Écluse"),
        record("Tilleul"),
        record("Passage"),
    ];
    rows[0]["aliases"] = json!(["Îlots"]);
    apply(&c, &mut rows).unwrap();
    assert!(rows.iter().all(|r| r["code"] == ""));
    c.discover(DOMAIN, SCOPE_DN, |domain, roots| {
        assert_eq!(domain, DOMAIN);
        assert_eq!(roots, &[ROOT]);
        Ok(vec![vec![
            "001 - ilotsqZ".into(),
            "ÉCLUSE_kY".into(),
            "Passage-2M".into(),
        ]])
    });
    apply(&c, &mut rows).unwrap();
    assert_eq!(rows[0]["code"], "QZ");
    assert_eq!(rows[0]["services"], json!(["007", "012"]));
    assert_eq!(rows[1]["code"], "KY");
    assert_eq!(rows[2]["code"], "");
    assert_eq!(rows[3]["code"], "");
    let data = json!([rows, c.directory_status()]).to_string();
    for excluded in ["EXCLU", "DC=", "001 - ilots", "ÉCLUSE_kY"] {
        assert!(!data.contains(excluded));
    }
}

#[test]
fn largeur_de_la_convention_et_absence_de_repli_sur_le_nom_du_lieu() {
    for code in ["X", "KY", "QZG", "BZLX"] {
        let mut c = catalog(json!({"NamingConvention":{"Widths":{"Site":code.len()}}}));
        c.discover(DOMAIN, "", |_, _| {
            Ok(vec![vec![format!("Jardin{}", code.to_lowercase())]])
        });
        let mut rows = [record("Jardin"), record("Rivage")];
        apply(&c, &mut rows).unwrap();
        assert_eq!(rows[0]["code"], code);
        assert_eq!(rows[1]["code"], "");
    }
}

#[test]
fn tags_sur_les_noms_complets_et_preproduction_exclue_par_chemin() {
    let mut c = catalog(json!({
        "OUBase":[{"Nom":"PREPROD","OU":format!(r"OU=Pilote\2C Azur-YZ,{ROOT}")}],
        "CONF":[{"PreprodSite":"004"}],
        "TAGS":[
            {"Site":"PREPROD","Tag":"ZX"},
            {"Site":"091-*","Tag":"HH"},
            {"Site":"091-Quai-*","Tag":"JZ"},
            {"Site":"091-Jardin-bb","Tag":"QW"}
        ]
    }));
    c.discover(DOMAIN, SCOPE_DN, |_, _| {
        Ok(vec![vec![
            "091-Quai-AA".into(),
            "091-Jardin-BB".into(),
            "Pilote, Azur-YZ".into(),
            "Autre-ZX".into(),
            "004_PREPROD".into(),
        ]])
    });
    let mut rows = [
        record("Quai"),
        record("Jardin"),
        record("Pilote, Azur"),
        record("Autre"),
        record("004_PREPROD"),
    ];
    apply(&c, &mut rows).unwrap();
    assert_eq!(rows[0]["code"], "JZ");
    assert_eq!(rows[1]["code"], "QW");
    assert!(rows[2..].iter().all(|r| r["code"] == ""));
}

#[test]
fn refus_avant_lecture_si_domaine_perimetre_ou_convention_invalides() {
    for (cfg, domain, scope) in [
        (json!({}), "", SCOPE_DN),
        (json!({}), "other.invalid", ""),
        (json!({"CONF":[{"Domaine":"other.invalid"}]}), DOMAIN, ""),
        (json!({}), DOMAIN, "OU=Autre,DC=example,DC=invalid"),
        (
            json!({"NamingConvention":{"Widths":{"Site":5}}}),
            DOMAIN,
            SCOPE_DN,
        ),
        (json!({"Configured":false}), DOMAIN, SCOPE_DN),
        (json!({"DEBUG":{"HorsDomaine":true}}), DOMAIN, SCOPE_DN),
        (json!({"DEBUG":{"Simulation":" TrUe "}}), DOMAIN, ""),
        (json!({"DEBUG":{"GUI":"True"}}), DOMAIN, ""),
        (json!({"DEBUG":{"MauvaiseOU":true}}), DOMAIN, ""),
        (json!({"DEBUG":{"Simulation":0}}), DOMAIN, ""),
    ] {
        let mut c = catalog(cfg);
        c.discover(domain, scope, |_, _| panic!("Lecture interdite"));
        assert!(c.directory_status().is_some());
        let mut rows = [record("Lilas")];
        apply(&c, &mut rows).unwrap();
        assert_eq!(rows[0]["code"], "");
    }
}

#[test]
fn une_relecture_incomplete_ou_refusee_ecarte_tous_les_resultats_ad() {
    let mut c = catalog(json!({
        "OUSite":[{"Nom":"Agences","OU":ROOT},{"Nom":"Annexes","OU":OTHER}],
        "TAGS":[{"Site":"Campus","Tag":"RR"}]
    }));
    for failure in [
        Err("ERREUR_INTERNE".into()),
        Ok(vec![vec!["Lilas-KY".into()]]),
        Ok(vec![vec!["Lilas-KY".into()], vec!["\0".into()]]),
        Ok(vec![vec!["Lilas-KY".into()], vec!["Lieu-RS".into(); 4096]]),
    ] {
        c.discover(DOMAIN, SCOPE_DN, |_, roots| {
            assert_eq!(roots, &[ROOT, OTHER]);
            Ok(vec![vec!["Lilas-KY".into()], vec!["Lilas-KY".into()]])
        });
        let mut before = [record("Lilas")];
        apply(&c, &mut before).unwrap();
        assert_eq!(before[0]["code"], "KY");
        c.discover(DOMAIN, SCOPE_DN, |_, _| failure);
        assert_eq!(c.directory_status(), Some(OFFLINE));
        let mut after = [record("Lilas"), record("Campus")];
        apply(&c, &mut after).unwrap();
        assert_eq!(after[0]["code"], "");
        assert_eq!(after[1]["code"], "RR");
    }
}

#[test]
fn deux_codes_de_meme_lieu_sont_ambigus_et_le_code_explicite_reste_prioritaire() {
    let mut c = catalog(json!({}));
    c.discover(DOMAIN, SCOPE_DN, |_, _| {
        Ok(vec![vec!["Rivage-AB".into(), "Rivage-CD".into()]])
    });
    let mut rows = [record("Rivage")];
    assert_eq!(apply(&c, &mut rows).unwrap_err(), CONFLICT);
    assert_eq!(rows[0]["code"], "");
    rows[0]["code"] = json!("EF");
    apply(&c, &mut rows).unwrap();
    assert_eq!(rows[0]["code"], "EF");
}
