//! Scénario 9 · Retrait.
use super::*;

fn dossier(c: &mut Console, dn: &str) {
    if dn.starts_with("OU=") {
        c.brancher(dn);
        c.voir(json!({"op":"adRetireUnit"}));
    } else {
        c.fiche(dn);
        c.voir(json!({"op":"adRetireAccount"}));
    }
}
fn apercu(c: &mut Console) -> Result<Value, String> {
    c.geste(json!({"op":"adRetireLeaf","approved":"1","backup":"1","confirm":"SUPPRIMER"}))
}
fn existe(dn: &str) -> bool {
    annuaire::avec(|a| a.trouver(dn).is_some())
}

#[test]
fn une_unite_occupee_et_un_compte_actif_restent_en_place() {
    for dn in [
        "OU=Unité pleine,OU=Essais",
        "CN=Jetable Actif,OU=Unité pleine,OU=Essais",
    ] {
        let mut c = Console::ouvrir();
        let dn = sous(dn);
        let avant = photographie();
        dossier(&mut c, &dn);
        assert!(!c.page.contains("adRetireLeaf"), "bouton proposé pour {dn}");
        assert!(apercu(&mut c).is_err());
        assert!(c.demander(json!({"op":"leafDelete"})).is_err());
        assert_eq!(photographie(), avant);
        assert!(ecritures().is_empty());
    }
}

#[test]
fn un_droit_indetermine_sur_les_groupes_s_annonce_dans_le_dossier() {
    let cible = sous("CN=Jetable Inactif,OU=Essais");
    for doute in [false, true] {
        let mut c = Console::ouvrir();
        if doute {
            voiler(&cible, "user", "memberOf");
        }
        dossier(&mut c, &cible);
        assert_eq!(c.page.contains("sans preuve que le compte connecté"), doute);
        // Un refus de lecture dans la liste de contrôle arrête aussi l’aperçu.
        assert_eq!(apercu(&mut c).is_err(), doute);
        assert!(ecritures().is_empty());
    }
}

#[test]
fn une_confirmation_expiree_ne_supprime_rien() {
    let mut c = Console::ouvrir();
    let cible = sous("CN=Jetable Inactif,OU=Essais");
    dossier(&mut c, &cible);
    apercu(&mut c).unwrap();
    let question = c.demander(json!({"op":"leafDelete"})).unwrap();
    c.patienter(Duration::from_secs(121));
    let saisie = crate::string(&question["challenge"]).to_owned();
    let erreur = c.repondre(&question, true, &saisie).unwrap_err();
    assert_eq!(erreur, "Confirmation expirée. Relancez la demande.");
    assert!(existe(&cible));
    assert!(ecritures().is_empty());
}

#[test]
fn un_seul_objet_jetable_disparait_et_ses_voisins_restent() {
    for (cible, parent) in [
        ("CN=Jetable Inactif,OU=Essais", "OU=Essais"),
        ("OU=Staging,OU=Postes", "OU=Postes"),
    ] {
        let mut c = Console::ouvrir();
        let (cible, parent) = (sous(cible), sous(parent));
        let voisins = |cible: &str| {
            annuaire::avec(|a| {
                let id = a.trouver(&parent).expect("parent");
                let mut noms: Vec<_> = a.enfants(id).into_iter().filter_map(|id| a.dn(id)).collect();
                noms.retain(|dn| dn != cible);
                noms.sort();
                noms
            })
        };
        let avant = voisins(&cible);
        assert!(!avant.is_empty());
        dossier(&mut c, &cible);
        apercu(&mut c).unwrap_or_else(|e| panic!("{cible} : {e}"));
        let r = c.confirmer("leafDelete").unwrap();
        assert_eq!(r["verified"], true, "{}", r["message"]);
        assert!(!existe(&cible));
        assert_eq!(voisins(&cible), avant);
        assert_eq!(ecritures().len(), 1);
    }
}

#[test]
fn un_lien_ajoute_ou_masque_bloque_la_suppression() {
    let cible = sous("CN=Jetable Inactif,OU=Essais");
    // Lien ajouté après l’aperçu.
    let mut c = Console::ouvrir();
    dossier(&mut c, &cible);
    apercu(&mut c).unwrap();
    annuaire::avec(|a| a.membre(&application("GG Vide"), &cible, true));
    let r = c.confirmer("leafDelete").unwrap();
    assert_eq!(r["verified"], false);
    assert!(existe(&cible) && ecritures().is_empty());
    // Lien existant mais illisible, découvert avant tout aperçu.
    let mut c = Console::ouvrir();
    annuaire::avec(|a| a.membre(&application("GG Vide"), &cible, true));
    masquer(&cible, "memberOf");
    dossier(&mut c, &cible);
    assert!(apercu(&mut c).is_err());
    // Lecture retirée après l’aperçu. Le contrôle natif refuse à son tour.
    let mut c = Console::ouvrir();
    dossier(&mut c, &cible);
    apercu(&mut c).unwrap();
    annuaire::avec(|a| a.membre(&application("GG Vide"), &cible, true));
    masquer(&cible, "memberOf");
    let r = c.confirmer("leafDelete").unwrap();
    assert_eq!(r["verified"], false);
    let message = crate::string(&r["message"]);
    assert!(message.contains("Une appartenance peut exister"), "{message}");
    assert!(existe(&cible) && ecritures().is_empty());
}

#[test]
fn un_enfant_invisible_arrete_le_serveur_et_la_cause_est_dite() {
    let mut c = Console::ouvrir();
    let unite = sous("OU=Staging,OU=Postes");
    let enfant = annuaire::avec(|a| {
        let parent = a.trouver(&unite).expect("unité");
        let id = a.creer(parent, "CN", "Compte discret", "user");
        a.dn(id).expect("chemin")
    });
    cacher(&enfant);
    dossier(&mut c, &unite);
    apercu(&mut c).unwrap();
    let r = c.confirmer("leafDelete").unwrap();
    assert_eq!(r["verified"], false);
    let message = crate::string(&r["message"]);
    assert!(message.contains("invisibles pour votre compte"), "{message}");
    assert!(existe(&unite) && existe(&enfant));
    assert_eq!(ecritures().len(), 1, "aucune relance");
}

#[test]
fn un_groupe_aux_membres_illisibles_n_est_pas_supprime_comme_vide() {
    // Un groupe réellement vide reste supprimable.
    let mut c = Console::ouvrir();
    let groupe = sous("CN=GG Jetable,OU=Essais");
    c.fiche(&groupe);
    c.voir(json!({"op":"prepareGroupDelete"}));
    let r = c.confirmer("groupDelete").unwrap();
    assert_eq!(r["verified"], true, "{}", r["message"]);
    assert!(!existe(&groupe));
    // Le même geste sur un groupe dont les membres sont masqués.
    for attribut in ["member", "memberOf"] {
        let mut c = Console::ouvrir();
        let vide = application("GG Vide");
        c.fiche(&vide);
        if attribut == "member" {
            annuaire::avec(|a| a.membre(&vide, &accueil("Camille Exemple"), true));
        } else {
            annuaire::avec(|a| a.membre(&application("GG Métier"), &vide, true));
        }
        masquer(&vide, attribut);
        let r = c
            .geste(json!({"op":"prepareGroupDelete"}))
            .and_then(|_| c.confirmer("groupDelete"));
        let erreur = r.unwrap_err();
        assert!(erreur.contains("n’est peut-être pas vide"), "{erreur}");
        assert!(existe(&vide));
        assert!(ecritures().is_empty());
    }
}
