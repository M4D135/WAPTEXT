//! Scénario 3 · Attributs.
use super::*;

fn preparer(c: &mut Console, champ: &str, valeur: &str) -> Result<Value, String> {
    c.geste(json!({"op":"prepareDirectoryEdit","field":champ,"value":valeur}))
}

#[test]
fn une_valeur_fictive_est_ecrite_puis_relue_seule() {
    let mut c = Console::ouvrir();
    let camille = accueil("Camille Exemple");
    c.fiche(&camille);
    let avant = photographie();
    preparer(&mut c, "employeeID", "DEMO-002").unwrap();
    assert!(c.texte().contains("DEMO-001"));
    assert_eq!(photographie(), avant, "un aperçu ne modifie rien");
    let r = c.confirmer("directoryEdit").unwrap();
    assert_eq!(r["verified"], true, "{}", r["message"]);
    assert_eq!(constat(&camille, "employeeID"), ["DEMO-002"]);
    assert_eq!(constat(&camille, "info"), ["Badge fictif"]);
    let recues = ecritures();
    assert_eq!(recues.len(), 1);
    assert_eq!(recues[0]["cible"], par_identite(&camille), "visée par GUID");
}

#[test]
fn la_borne_du_schema_arrete_une_valeur_trop_longue() {
    let mut c = Console::ouvrir();
    let camille = accueil("Camille Exemple");
    // Le schéma de ce domaine est plus strict que la limite de saisie.
    let definition = "CN=info,CN=Schema,CN=Configuration,DC=wxdemo,DC=local";
    annuaire::avec(|a| a.poser(definition, "rangeUpper", &["20"]));
    c.fiche(&camille);
    let avant = photographie();
    preparer(&mut c, "info", "Vingt caractères max").unwrap();
    let erreur = preparer(&mut c, "info", "Vingt-et-un caractère").unwrap_err();
    assert!(erreur.contains("20"), "{erreur}");
    let erreur = preparer(&mut c, "employeeID", "DIX-SEPT-LETTRES-").unwrap_err();
    assert!(erreur.contains("16"), "{erreur}");
    assert_eq!(photographie(), avant);
    assert!(ecritures().is_empty());
}

#[test]
fn une_extension_absente_du_schema_est_refusee_avec_sa_cause() {
    let mut c = Console::ouvrir();
    c.fiche(&accueil("Camille Exemple"));
    let erreur = preparer(&mut c, "extensionAttribute9", "Essai").unwrap_err();
    assert!(erreur.contains("absent du schéma"), "{erreur}");
    c.voir(json!({"op":"adFieldRead","field":"extensionAttribute9"}));
    assert!(c.texte().contains("Champ absent du schéma de cet annuaire."));
    assert!(ecritures().is_empty());
}

#[test]
fn un_changement_concurrent_reste_intact() {
    let camille = accueil("Camille Exemple");
    let ailleurs = |valeur: &'static str| {
        let camille = camille.clone();
        move |a: &mut annuaire::Annuaire| a.poser(&camille, "employeeID", &[valeur])
    };
    // Entre l’aperçu et la confirmation.
    let mut c = Console::ouvrir();
    c.fiche(&camille);
    preparer(&mut c, "employeeID", "DEMO-002").unwrap();
    annuaire::avec(ailleurs("AUTRE-1"));
    let r = c.confirmer("directoryEdit").unwrap();
    assert_eq!(r["verified"], false);
    assert_eq!(constat(&camille, "employeeID"), ["AUTRE-1"]);
    assert!(ecritures().is_empty(), "le contrôle précède l’envoi");
    // Après la dernière relecture, juste avant l’écriture.
    let mut c = Console::ouvrir();
    c.fiche(&camille);
    preparer(&mut c, "employeeID", "DEMO-002").unwrap();
    annuaire::avec(|a| a.pannes.push_back(Panne::Avant(Box::new(ailleurs("AUTRE-2")))));
    let r = c.confirmer("directoryEdit").unwrap();
    assert_eq!(r["verified"], false);
    assert_eq!(constat(&camille, "employeeID"), ["AUTRE-2"]);
    let recues = ecritures();
    assert_eq!(recues.len(), 1, "aucune relance");
    assert_ne!(recues[0]["code"], 0);
}

#[test]
fn une_reponse_perdue_reste_indeterminee_sans_relance() {
    let mut c = Console::ouvrir();
    let camille = accueil("Camille Exemple");
    c.fiche(&camille);
    preparer(&mut c, "employeeID", "DEMO-002").unwrap();
    annuaire::avec(|a| a.pannes.push_back(Panne::ReponsePerdue(81)));
    let r = c.confirmer("directoryEdit").unwrap();
    // La valeur est bien écrite, mais rien ne le prouve à l’opérateur.
    assert_eq!(r["verified"], false);
    let message = crate::string(&r["message"]);
    assert!(message.contains("Réponse interrompue ou inconnue"), "{message}");
    assert_eq!(ecritures().len(), 1);
    assert_eq!(constat(&camille, "employeeID"), ["DEMO-002"]);
    // Le plan est consommé. Une seconde confirmation exige un nouvel aperçu.
    assert!(c.demander(json!({"op":"directoryEdit"})).is_err());
}

#[test]
fn la_lecture_ciblee_distingue_valeur_absente_masquee_et_champ_manquant() {
    let mut c = Console::ouvrir();
    let camille = accueil("Camille Exemple");
    masquer(&camille, "employeeType");
    c.fiche(&camille);
    let avant = photographie();
    let mut lire = |champ: &str| {
        c.voir(json!({"op":"adFieldRead","field":champ}));
        c.bloc("Relire la valeur", 700)
    };
    for (champ, attendu) in [
        ("employeeID", "DEMO-001"),
        ("extensionAttribute1", "Aucune valeur"),
        ("employeeType", "Valeur non accessible"),
        ("extensionAttribute15", "Champ absent du schéma"),
    ] {
        let bloc = lire(champ);
        assert!(bloc.contains(attendu), "{champ} : {bloc}");
    }
    // La valeur ne reste ni dans la page suivante, ni dans l’historique.
    c.voir(json!({"op":"detail"}));
    assert!(!c.page.contains("DEMO-001"));
    assert_eq!(photographie(), avant);
    assert!(ecritures().is_empty());
}

#[test]
fn une_revision_illisible_n_est_pas_un_changement() {
    let camille = accueil("Camille Exemple");
    let mut c = Console::ouvrir();
    // Le profil restreint lit les informations publiques, pas la révision.
    c.compte(RESTREINT);
    c.fiche(&camille);
    let mut lire = |champ: &str| {
        c.voir(json!({"op":"adFieldRead","field":champ}));
        c.bloc("Relire la valeur", 900)
    };
    let present = lire("info");
    assert!(present.contains("Badge fictif"), "{present}");
    let masque = lire("employeeID");
    assert!(masque.contains("Valeur non accessible"), "{masque}");
    for champ in ["info", "employeeID", "employeeType", "extensionAttribute1"] {
        let bloc = lire(champ);
        assert!(!bloc.contains("a changé"), "{champ} : {bloc}");
        // Sans révision, une absence reste une hypothèse.
        assert!(!bloc.contains("Valeur absente"), "{champ} : {bloc}");
    }
    // Le profil délégué écrit ce champ. Seule la révision lui manque.
    let mut c = Console::ouvrir();
    masquer(&camille, "uSNChanged");
    c.fiche(&camille);
    c.voir(json!({"op":"adFieldRead","field":"employeeID"}));
    let bloc = c.bloc("Relire la valeur", 900);
    assert!(bloc.contains("DEMO-001"), "{bloc}");
    assert!(bloc.contains("Révision de la fiche illisible"), "{bloc}");
    assert!(!c.page.contains("ad-read-ready"));
    let refus = preparer(&mut c, "employeeID", "DEMO-002").unwrap_err();
    assert!(refus.contains("Révision de l’objet illisible"), "{refus}");
    assert!(ecritures().is_empty());
}

/// La liste des groupes est masquée, ou contient un groupe d’une autre branche.
fn relations_partielles(dn: &str, masquees: bool) {
    if masquees {
        return masquer(dn, "memberOf");
    }
    let voisin = "CN=GG Voisin,OU=Groupes voisins,OU=Administration,DC=wxdemo,DC=local";
    annuaire::avec(|a| a.membre(voisin, dn, true));
}

#[test]
fn des_groupes_partiels_n_arretent_pas_un_brouillon() {
    let sacha = technique("Sacha Démo");
    for masquees in [true, false] {
        let mut c = Console::ouvrir();
        relations_partielles(&sacha, masquees);
        c.fiche(&sacha);
        c.voir(json!({"op":"adPrepareDraft","set_title":"Accueil","set_department":"Service A"}));
        assert_eq!(c.confirmer("directoryEdit").unwrap()["verified"], true);
        c.voir(json!({"op":"adDraftNext"}));
        assert_eq!(c.confirmer("directoryEdit").unwrap()["verified"], true);
        assert_eq!(constat(&sacha, "department"), ["Service A"]);
        assert_eq!(ecritures().len(), 2);
    }
}

#[test]
fn des_groupes_partiels_n_arretent_pas_une_serie() {
    let sacha = technique("Sacha Démo");
    for masquees in [true, false] {
        let mut c = Console::ouvrir();
        relations_partielles(&sacha, masquees);
        c.brancher(&sous("OU=Technique,OU=Utilisateurs"));
        c.voir(json!({"op":"list","kind":"user"}));
        let cle = c.bouton("peek", &sacha).expect("ligne");
        c.voir(json!({"op":"adPick","key":cle}));
        let fin = (crate::clock::utc() + time::Duration::days(180)).date();
        c.voir(json!({"op":"adPlanExpiry","value":fin.to_string()}));
        let r = c.voir(json!({"op":"adReviewNext"}));
        let message = crate::string(&r["message"]);
        assert!(!message.contains("non exécuté"), "{masquees} : {message}");
        assert_eq!(c.confirmer("accountExpiry").unwrap()["verified"], true);
        assert_eq!(ecritures().len(), 1);
    }
}

#[test]
fn une_valeur_masquee_n_est_ni_dite_vide_ni_completee() {
    let camille = accueil("Camille Exemple");
    let mut c = Console::ouvrir();
    annuaire::avec(|a| a.poser(&camille, "otherTelephone", &["+33 1 00 00 00 01"]));
    for attribut in ["otherTelephone", "title", "manager"] {
        masquer(&camille, attribut);
    }
    c.fiche(&camille);
    let avant = photographie();
    for (champ, valeur) in [
        ("otherPhone", "+33 1 00 00 00 02"),
        ("title", "Standard"),
        ("manager", "morgan.relais"),
    ] {
        let erreur = preparer(&mut c, champ, valeur).unwrap_err();
        assert!(erreur.contains("non accessible"), "{champ} : {erreur}");
    }
    assert_eq!(photographie(), avant);
    // Une vraie absence reste modifiable. L’aperçu ne la dit pas prouvée.
    preparer(&mut c, "company", "Entreprise fictive").unwrap();
    assert!(c.texte().contains("Avant · Aucune valeur visible"));
    assert_eq!(c.confirmer("directoryEdit").unwrap()["verified"], true);
    assert_eq!(ecritures().len(), 1);
}
