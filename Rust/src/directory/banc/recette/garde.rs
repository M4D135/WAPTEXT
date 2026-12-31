//! Lecture seule et écran masqué. Mêmes gestes que les pannes, avec le vrai
//! contrôleur. L’annuaire est relu hors de la console.
use super::pannes::GESTES;
use super::*;

fn lecture_seule(c: &mut Console, on: bool) -> Value {
    let r = c.dire(json!({"action":"ReadOnly","on":on}));
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["data"]["on"], on);
    r["data"].clone()
}
fn masquer_ecran(c: &mut Console) -> Value {
    let r = c.dire(json!({"action":"Mask"}));
    assert_eq!(r["ok"], true, "{r}");
    r["data"]["refresh"].clone()
}
/// La fiche suffit pour ces deux gestes. Ils reposent leur question.
fn sans_apercu(op: &str) -> bool {
    ["accountEnable", "accountUnlock"].contains(&op)
}

#[test]
fn la_lecture_seule_ferme_la_question_et_refuse_toute_suite() {
    for geste in GESTES {
        let op = geste.operation;
        let mut c = Console::ouvrir();
        (geste.preparer)(&mut c);
        ecritures();
        let avant = photographie();
        let question = c.demander(json!({"op":op})).unwrap();
        let saisie = crate::string(&question["challenge"]).to_owned();
        lecture_seule(&mut c, true);
        let e = c.repondre(&question, true, &saisie).unwrap_err();
        assert!(e.contains("Aucune opération en attente"), "{op} : {e}");
        let e = c.demander(json!({"op":op})).unwrap_err();
        assert_eq!(e, crate::garde::REFUSED, "{op}");
        c.voir(json!({"op":"open"}));
        assert_eq!(photographie(), avant, "{op}");
        assert!(ecritures().is_empty(), "{op}");
        // La main revient en un message. L’ancien aperçu n’a pas survécu.
        lecture_seule(&mut c, false);
        assert_eq!(c.demander(json!({"op":op})).is_ok(), sans_apercu(op), "{op}");
        assert!(ecritures().is_empty(), "{op}");
    }
}

#[test]
fn toutes_les_ecritures_sont_refusees_avant_tout_controle() {
    let mut c = Console::ouvrir();
    c.fiche(&accueil("Camille Exemple"));
    lecture_seule(&mut c, true);
    let avant = photographie();
    for v in crate::garde::tests::refused_requests() {
        let r = c.dire(v.clone());
        assert_eq!(r["error"], crate::garde::REFUSED, "{v}");
        assert_eq!(r["action"], v["action"]);
    }
    assert_eq!(photographie(), avant);
    assert!(ecritures().is_empty());
}

#[test]
fn les_lectures_restent_possibles_en_lecture_seule() {
    let mut c = Console::ouvrir();
    lecture_seule(&mut c, true);
    let camille = accueil("Camille Exemple");
    c.fiche(&camille);
    assert!(c.texte().contains("Camille Exemple"));
    for form in [
        json!({"op":"nestedGroups","key":"groups"}),
        json!({"op":"adFieldRead","field":"employeeID"}),
        json!({"op":"adPolicy"}),
        json!({"op":"adRetireAccount"}),
        json!({"op":"adHealth"}),
        json!({"op":"desk"}),
        json!({"op":"history"}),
        json!({"op":"search"}),
    ] {
        c.voir(form);
    }
    for line in ["version", "help hosts.find", "list.convert(\"PC-01 PC-02\")"] {
        let r = c.dire(json!({"action":"Console","line":line}));
        assert_eq!(r["ok"], true, "{line} : {r}");
    }
    assert!(ecritures().is_empty());
}

#[test]
fn masquer_annule_la_question_et_l_apercu_sans_perdre_la_fiche() {
    for geste in GESTES {
        for question_ouverte in [true, false] {
            let op = geste.operation;
            let mut c = Console::ouvrir();
            let dn = (geste.preparer)(&mut c);
            ecritures();
            let avant = photographie();
            let question = question_ouverte.then(|| c.demander(json!({"op":op})).unwrap());
            let refresh = masquer_ecran(&mut c);
            assert_eq!(
                refresh,
                if sans_apercu(op) { json!([]) } else { json!(["Annuaire"]) },
                "{op}"
            );
            if let Some(question) = question {
                let saisie = crate::string(&question["challenge"]).to_owned();
                assert!(c.repondre(&question, true, &saisie).is_err(), "{op}");
            }
            // À la reprise, l’écran se redessine avec les lectures déjà faites.
            c.voir(json!({"op":"open"}));
            let nom = crate::directory::split_dn(&dn).unwrap().0;
            assert!(c.page.contains(&crate::studio::escape(nom)), "{op} {nom}");
            assert_eq!(c.demander(json!({"op":op})).is_ok(), sans_apercu(op), "{op}");
            assert_eq!(photographie(), avant, "{op}");
            assert!(ecritures().is_empty(), "{op}");
        }
    }
}

#[test]
fn apres_un_masquage_le_geste_se_prepare_et_aboutit_une_fois() {
    for geste in GESTES {
        let op = geste.operation;
        let mut c = Console::ouvrir();
        (geste.preparer)(&mut c);
        masquer_ecran(&mut c);
        (geste.preparer)(&mut c);
        ecritures();
        assert_eq!(c.confirmer(op).unwrap()["verified"], true, "{op}");
        // Masquer après l’envoi ne le rejoue ni ne le défait.
        let apres = photographie();
        masquer_ecran(&mut c);
        assert_eq!(photographie(), apres, "{op}");
        assert_eq!(ecritures().len(), 1, "{op}");
    }
}

#[test]
fn une_serie_reprend_au_compte_a_relire() {
    let sacha = technique("Sacha Démo");
    let mut c = Console::ouvrir();
    c.brancher(&sous("OU=Technique,OU=Utilisateurs"));
    c.voir(json!({"op":"list","kind":"user"}));
    let cle = c.bouton("peek", &sacha).expect("ligne");
    c.voir(json!({"op":"adPick","key":cle}));
    let fin = (crate::clock::utc() + time::Duration::days(180)).date();
    c.voir(json!({"op":"adPlanExpiry","value":fin.to_string()}));
    c.voir(json!({"op":"adReviewNext"}));
    assert!(c.page.contains(r#"data-op="accountExpiry""#));
    assert_eq!(masquer_ecran(&mut c), json!(["Annuaire"]));
    c.voir(json!({"op":"open"}));
    assert!(c.page.contains(r#"data-op="adReviewNext""#));
    assert!(!c.page.contains(r#"data-op="accountExpiry""#));
    assert!(c.demander(json!({"op":"accountExpiry"})).is_err());
    // En lecture seule, la série se quitte mais ne se poursuit pas.
    lecture_seule(&mut c, true);
    let e = c.geste(json!({"op":"adReviewNext"})).unwrap_err();
    assert_eq!(e, crate::garde::REFUSED);
    lecture_seule(&mut c, false);
    c.voir(json!({"op":"adReviewNext"}));
    assert_eq!(c.confirmer("accountExpiry").unwrap()["verified"], true);
    assert_eq!(ecritures().len(), 1);
    lecture_seule(&mut c, true);
    c.voir(json!({"op":"adDismiss"}));
    assert!(!crate::feuille::sheets(&c.page)[0]["rows"].as_array().unwrap().is_empty());
}

#[test]
fn un_lot_de_liens_reprend_au_lien_a_relire() {
    let mut c = Console::ouvrir();
    let groupe = application("GG Vide");
    c.fiche(&groupe);
    c.voir(json!({"op":"groupLookup","targetKind":"user","lookup":"camille.exemple"}));
    c.voir(json!({"op":"adLinkQueue"}));
    c.voir(json!({"op":"adLinkBoard"}));
    c.voir(json!({"op":"adLinkReview"}));
    assert!(c.page.contains(r#"data-op="groupAdd""#));
    assert_eq!(masquer_ecran(&mut c), json!(["Annuaire"]));
    assert!(c.demander(json!({"op":"groupAdd"})).is_err());
    c.voir(json!({"op":"open"}));
    assert!(!c.page.contains(r#"data-op="groupAdd""#));
    c.voir(json!({"op":"adLinkReview"}));
    assert_eq!(c.confirmer("groupAdd").unwrap()["verified"], true);
    assert_eq!(ecritures().len(), 1);
}

#[test]
fn un_dossier_de_retrait_reste_lisible_mais_ne_prepare_plus_rien() {
    let dn = sous("CN=Jetable Inactif,OU=Essais");
    let mut c = Console::ouvrir();
    c.fiche(&dn);
    c.voir(json!({"op":"adRetireAccount"}));
    assert!(c.page.contains(r#"data-op="adRetireLeaf""#));
    assert_eq!(masquer_ecran(&mut c), json!(["Annuaire"]));
    c.voir(json!({"op":"open"}));
    assert!(c.page.contains(r#"data-op="adRetireExport""#));
    assert!(!c.page.contains(r#"data-op="adRetireLeaf""#));
    let form = json!({"op":"adRetireLeaf","approved":"1","backup":"1","confirm":"SUPPRIMER"});
    assert!(c.geste(form).is_err());
    assert!(ecritures().is_empty());
}
