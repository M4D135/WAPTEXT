//! La prise d’appel sur le domaine fictif : trouver une personne, sa fiche, ses
//! postes, puis le geste confirmé. Rien ne s’ouvre sur une réponse incertaine.
use super::*;

fn demande(c: &mut Console, mut v: Value) -> Result<Value, String> {
    v["action"] = json!("DirectoryAccount");
    let r = c.dire(v);
    if r["ok"] != true {
        return Err(crate::string(&r["error"]).to_owned());
    }
    // Aucun chemin LDAP ne repart vers la page.
    assert!(!r.to_string().contains("DC="), "{r}");
    Ok(r["data"].clone())
}
fn trouver(c: &mut Console, texte: &str) -> Value {
    demande(c, json!({"op":"find","kind":"user","text":texte}))
        .unwrap_or_else(|e| panic!("{texte} : {e}"))
}
fn noms(r: &Value) -> Vec<&str> {
    let lignes = r["rows"].as_array().expect("lignes");
    lignes.iter().map(|l| crate::string(&l["name"])).collect()
}
fn numeros(dn: &str) {
    annuaire::avec(|a| {
        a.poser(dn, "telephoneNumber", &["+33 (0)1 99 00 45 12"]);
        a.poser(dn, "mobile", &["06 39 98 45 13"]);
        a.poser(dn, "otherTelephone", &["7713", "01.99.00.45.14"]);
        a.poser(dn, "facsimileTelephoneNumber", &["01 99 00 88 88"]);
        a.poser(dn, "mail", &["c.exemple@exemple.test"]);
    });
}

#[test]
fn une_personne_se_trouve_par_ce_qui_se_dit_au_telephone() {
    let mut c = Console::ouvrir();
    let camille = accueil("Camille Exemple");
    numeros(&camille);
    for texte in [
        "camille",
        "Exemple Camille",
        "camille.exemple",
        "WXDEMO\\camille.exemple",
        "camille.exemple@wxdemo.local",
        "c.exemple@exemple.test",
        "01 99 00 45 12",
        "+33 1 99 00 45 12",
        "4512",
        "06.39.98.45.13",
        "7713",
        "0199004514",
        "+33 0 1 99 00 45 12",
    ] {
        let r = trouver(&mut c, texte);
        assert_eq!(
            (noms(&r), &r["near"]),
            (vec!["Camille Exemple"], &json!(false)),
            "{texte}"
        );
    }
    let r = trouver(&mut c, "4512");
    let ligne = &r["rows"][0];
    assert_eq!(ligne["login"], "camille.exemple");
    assert_eq!(ligne["unit"], "Utilisateurs › Accueil");
    assert_eq!(
        ligne["phones"],
        json!([
            "+33 (0)1 99 00 45 12",
            "06 39 98 45 13",
            "01.99.00.45.14",
            "7713"
        ])
    );
    // Un poste interne écrit à la suite ne cache pas le numéro complet.
    annuaire::avec(|a| {
        a.poser(&camille, "telephoneNumber", &["01 99 00 45 16 poste 3"]);
    });
    let r = trouver(&mut c, "+33 1 99 00 45 16");
    assert_eq!(
        (noms(&r), &r["near"]),
        (vec!["Camille Exemple"], &json!(false))
    );
    // Une télécopie, un autre domaine et des chiffres au milieu d’un numéro ne comptent pas.
    for texte in ["01 99 00 88 88", "9845", "99 00 45", "**"] {
        assert!(noms(&trouver(&mut c, texte)).is_empty(), "{texte}");
    }
    for texte in ["*", "AUTRE\\camille.exemple"] {
        assert!(demande(&mut c, json!({"op":"find","kind":"user","text":texte})).is_err());
    }
    let r = demande(&mut c, json!({"op":"find","kind":"group","text":"accueil"})).unwrap();
    assert_eq!(noms(&r), ["GG Accueil"]);
    assert_eq!(r["rows"][0]["unit"], "Groupes › Applications");
}

#[test]
fn une_faute_donne_des_noms_voisins_et_un_homonyme_les_deux() {
    let mut c = Console::ouvrir();
    let r = trouver(&mut c, "Camile Exenple");
    assert_eq!((&r["near"], noms(&r)[0]), (&json!(true), "Camille Exemple"));
    let r = trouver(&mut c, "zorglub");
    assert_eq!(
        (&r["near"], &r["total"], &r["warning"]),
        (&json!(true), &json!(0), &json!(""))
    );
    annuaire::avec(|a| {
        a.poser(
            &technique("Sacha Démo"),
            "displayName",
            &["Camille Exemple"],
        )
    });
    let r = trouver(&mut c, "Camille Exemple");
    assert_eq!((&r["near"], &r["total"]), (&json!(false), &json!(2)));
}

/// Un identifiant de trois lettres se trouve aussi dans des centaines de noms. Personne ne peut
/// le préciser : il passe devant, même quand l’annuaire coupe sa réponse avant lui.
#[test]
fn un_identifiant_exact_ne_se_perd_pas_dans_une_longue_liste() {
    let mut c = Console::ouvrir();
    let planter = |noms: Vec<(String, String)>| {
        annuaire::avec(|a| {
            let unite = sous("OU=Accueil,OU=Utilisateurs");
            let unite = a.trouver(&unite).expect("unité");
            for (nom, compte) in noms {
                let id = a.creer(unite, "CN", &nom, "user");
                let dn = a.dn(id).expect("chemin");
                a.poser(&dn, "sAMAccountName", &[&compte]);
                a.poser(&dn, "userAccountControl", &["512"]);
            }
        });
    };
    let foule = |n: std::ops::Range<usize>| {
        planter(n.map(|i| (format!("Zabel {i:03}"), format!("zabel{i:03}"))).collect());
    };
    for (n, total, coupee) in [(0..60, 61, false), (60..260, 201, true)] {
        foule(n);
        if !coupee {
            planter(vec![("Zoé Témoin".into(), "zab".into())]);
        } else {
            // Le même compte, lu cette fois après tous les autres.
            annuaire::avec(|a| a.poser(&accueil("Zoé Témoin"), "sAMAccountName", &["autre"]));
            planter(vec![("Zoé Dernière".into(), "zab".into())]);
        }
        let r = trouver(&mut c, "zab");
        assert_eq!((&r["rows"][0]["login"], &r["total"]), (&json!("zab"), &json!(total)));
        assert_eq!(noms(&r).len(), 50);
        let dit = crate::string(&r["warning"]);
        assert_eq!(dit.contains("s’arrête à 200 réponses"), coupee, "{dit}");
    }
}

#[test]
fn la_fiche_dit_l_etat_les_postes_et_ce_qui_manque() {
    let mut c = Console::ouvrir();
    let camille = accueil("Camille Exemple");
    numeros(&camille);
    verrouiller(
        &camille,
        &[
            (2, Some("P990001AA123001")),
            (3, None),
            (400, Some("INCONNU")),
        ],
    );
    let id = trouver(&mut c, "camille")["rows"][0]["id"].clone();
    // Sans relevé, l’absence de poste ne dit rien.
    let r = demande(&mut c, json!({"op":"card","id":id})).unwrap();
    assert!(r["hosts"].is_null() && r["hostsTotal"].is_null());
    assert_eq!(
        (&r["enabled"], &r["locked"], &r["pwdDays"]),
        (&json!(true), &json!(true), &json!(30))
    );
    assert_eq!(
        (&r["groups"], &r["title"]),
        (&json!(["GG Accueil", "GG Mobile"]), &json!("Accueil"))
    );
    assert_eq!(r["reasons"]["accountUnlock"], Value::Null);
    assert_eq!(r["reasons"]["accountEnable"], "Compte déjà actif.");
    for date in ["lockedAt", "pwdSetAt", "lastLogonApprox"] {
        let date = crate::string(&r[date]);
        assert!(date.len() == 20 && date.ends_with('Z'), "{date}");
    }
    let poste = |uuid: &str, nom: &str, source: &str| {
        json!({"uuid":uuid,"name":nom,"fqdn":format!("{nom}.wxdemo.local"),
            "relationUsers":[{"source":source,"account":"camille.exemple","stamp":"2026-12-30"}]})
    };
    c.parc(vec![
        poste("u-3", "ANCIEN", "last"),
        poste("u-1", "P990001AA123001", "connected"),
        poste("u-2", "JUMEAU", "wmi"),
        poste("u-2", "JUMEAU2", "wmi"),
    ]);
    let r = demande(
        &mut c,
        json!({"op":"card","login":"WXDEMO\\Camille.Exemple"}),
    )
    .unwrap();
    assert_eq!((&r["id"], &r["hostsTotal"]), (&id, &json!(4)));
    let postes = r["hosts"].as_array().unwrap();
    assert_eq!(
        (&postes[0]["name"], &postes[0]["uuid"]),
        (&json!("P990001AA123001"), &json!("u-1"))
    );
    // Une identité en double se nomme sans pouvoir s’ouvrir. L’historique vient après.
    assert!(postes[1]["uuid"].is_null() && postes[2]["uuid"].is_null());
    assert_eq!(
        (&postes[3]["past"], &postes[3]["name"]),
        (&json!(true), &json!("ANCIEN"))
    );

    let r = demande(&mut c, json!({"op":"lockouts","id":id})).unwrap();
    assert_eq!(
        (&r["seen"]["count"], &r["seen"]["before"]),
        (&json!("2"), &json!("1"))
    );
    assert_eq!(
        r["seen"]["host"],
        json!({"name":"P990001AA123001","uuid":"u-1"})
    );
    assert!(crate::string(&r["source"]).contains("srv-demo1.wxdemo.local"));
    annuaire::avec(|a| a.controleurs[0].journal = None);
    let e = demande(&mut c, json!({"op":"lockouts","id":id})).unwrap_err();
    assert!(e.contains("srv-demo1.wxdemo.local"), "{e}");
    // Une liste de groupes masquée ne vaut pas une absence de groupe.
    masquer(&camille, "memberOf");
    let r = demande(&mut c, json!({"op":"card","id":id})).unwrap();
    assert_eq!(
        (&r["groups"], &r["groupsPartial"]),
        (&json!([]), &json!(true))
    );
    cacher(&camille);
    assert!(demande(&mut c, json!({"op":"card","id":id}))
        .unwrap_err()
        .contains("Identité absente"));
    assert!(ecritures().is_empty());
}

#[test]
fn l_ecran_annuaire_ne_bouge_pas_puis_s_ouvre_sur_un_identifiant() {
    let mut c = Console::ouvrir();
    let camille = accueil("Camille Exemple");
    verrouiller(&camille, &[(2, None)]);
    c.fiche(&accueil("Dominique Essai"));
    c.voir(json!({"op":"open"}));
    let avant = c.texte();
    let id = trouver(&mut c, "camille")["rows"][0]["id"].clone();
    let id = crate::string(&id);
    demande(&mut c, json!({"op":"card","id":id})).unwrap();
    c.voir(json!({"op":"open"}));
    assert_eq!(c.texte(), avant);
    // Un identifiant inconnu ou du mauvais type laisse la fiche en place.
    let inconnu = "11111111-2222-3333-4444-555555555555";
    for cle in [
        format!("user:{inconnu}"),
        format!("group:{id}"),
        format!("ou:{id}"),
        id.to_owned(),
        "user:camille.exemple".into(),
        String::new(),
    ] {
        assert!(
            c.geste(json!({"op":"openObject","key":cle})).is_err(),
            "{cle}"
        );
        c.voir(json!({"op":"open"}));
        assert_eq!(c.texte(), avant, "{cle}");
    }
    c.voir(json!({"op":"openObject","key":format!("user:{id}")}));
    // Une demande qui vise un autre compte que la fiche ouverte ne pose aucune question.
    assert!(c
        .demander(json!({"op":"accountUnlock","id":inconnu}))
        .is_err());
    assert!(c
        .demander(json!({"op":"accountUnlock","dn":camille}))
        .is_err());
    let question = c.demander(json!({"op":"accountUnlock","id":id})).unwrap();
    assert!(crate::string(&question["question"]).contains("camille.exemple"));
    let _ = c.repondre(&question, true, "");
    assert_eq!(constat(&camille, "lockoutTime"), ["0"]);
}
