//! Départ d’une personne : diagnostic entier avant toute action, désactivation seule,
//! puis groupes directs retirés un par un. Le compte n’est jamais supprimé.
use super::*;

const LU: &str = "J’ai lu ce qui manque";

fn poste(uuid: &str, nom: &str, compte: &str) -> Value {
    json!({"uuid":uuid,"name":nom,"fqdn":format!("{nom}.wxdemo.local"),"user":compte})
}
fn etat(dn: &str) -> String {
    constat(dn, "userAccountControl").concat()
}
fn ouvrir(dn: &str) -> Console {
    let mut c = Console::ouvrir();
    c.parc(vec![
        poste("11111111-1111-4111-8111-111111111111", "P990001AA123001", "WXDEMO\\sacha.demo"),
        poste("22222222-2222-4222-8222-222222222222", "P990001AA123002", "camille.exemple"),
    ]);
    c.fiche(dn);
    c
}
fn desactiver(c: &mut Console) {
    c.voir(json!({"op":"departureDisable","checked":"1"}));
    let r = c.confirmer("accountDisable").unwrap();
    assert_eq!(r["verified"], true, "{}", r["message"]);
}

#[test]
fn le_diagnostic_precede_la_desactivation_puis_chaque_retrait() {
    let sacha = technique("Sacha Démo");
    let mut c = ouvrir(&sacha);
    c.voir(json!({"op":"departureRead"}));
    let page = c.texte();
    for attendu in ["Départ en cours · Sacha Démo", "Ce qui manque au diagnostic", "Groupe principal hors du périmètre géré ou non lisible",
        "Groupes directs · 2", "GG Mobile · À retirer", "GG Équipe · À retirer", "Groupes hérités · 0", "Postes observés · 1", "P990001AA123001",
        "Postes déclarés · 0", "Comptes dont elle est responsable · 1", "Camille Exemple (camille.exemple)", "Disponible une fois le compte désactivé"] {
        assert!(page.contains(attendu), "{attendu} : {page}");
    }
    assert!(!page.contains("P990001AA123002"));
    // Ni retrait avant la désactivation, ni désactivation sans avoir lu ce qui manque.
    assert!(c.geste(json!({"op":"departureGroups","checked":"1"})).is_err());
    assert!(page.contains(LU));
    assert!(c.geste(json!({"op":"departureDisable"})).unwrap_err().contains("Cochez la case"));
    assert!(c.demander(json!({"op":"accountDisable"})).is_err());
    // Annuler la confirmation ne change rien.
    c.voir(json!({"op":"departureDisable","checked":"1"}));
    let question = c.demander(json!({"op":"accountDisable"})).unwrap();
    let _ = c.repondre(&question, false, "");
    assert!(ecritures().is_empty());
    assert!(!c.page.contains("adCardBack"), "relire la même fiche n’allonge pas le chemin");
    let r = c.confirmer("accountDisable").unwrap();
    assert_eq!(r["verified"], true, "{}", r["message"]);
    assert_eq!((etat(&sacha).as_str(), ecritures().len()), ("514", 1));
    assert_eq!(constat(&sacha, "memberOf").len(), 2, "aucun retrait en cascade");
    // Chaque lien a sa relecture et sa confirmation. Le second est passé.
    c.voir(json!({"op":"departureGroups","checked":"1"}));
    assert!(ecritures().is_empty());
    c.voir(json!({"op":"adLinkReview"}));
    let r = c.confirmer("groupRemove").unwrap();
    assert_eq!(r["verified"], true, "{}", r["message"]);
    assert_eq!(constat(&sacha, "memberOf").len(), 1);
    c.voir(json!({"op":"adLinkReview"}));
    c.voir(json!({"op":"adLinkSkip"}));
    c.voir(json!({"op":"adLinkClose"}));
    let page = c.texte();
    assert!(page.contains("· Retiré et vérifié") && page.contains("· Ignoré") && page.contains("Reprendre un par un"), "{page}");
    // Un nouveau diagnostic garde ce qui est fait et relit le reste.
    c.voir(json!({"op":"departureRead","key":"again"}));
    let page = c.texte();
    assert!(page.contains("· Retiré et vérifié") && page.contains("· Ignoré") && page.contains("Compte désactivé et relu le"), "{page}");
    assert_eq!((etat(&sacha).as_str(), ecritures().len()), ("514", 1));
}

#[test]
fn une_liste_directe_masquee_bloque_toute_la_suite() {
    let camille = accueil("Camille Exemple");
    for voile in [false, true] {
        let mut c = ouvrir(&camille);
        if voile {
            // La liste paraît vide, et rien ne prouve qu’elle l’est.
            annuaire::avec(|a| {
                a.membre(&application("GG Mobile"), &camille, false);
                a.membre(&application("GG Accueil"), &camille, false);
            });
            voiler(&camille, "user", "memberOf");
        } else {
            masquer(&camille, "memberOf");
        }
        let avant = photographie();
        c.voir(json!({"op":"departureRead"}));
        let page = c.texte();
        assert!(page.contains("Suite bloquée.") && page.contains("Bloqué tant que la liste n’est pas prouvée"), "{page}");
        assert!(page.contains("Groupes directs · –") && !page.contains("Aucun groupe direct."), "{page}");
        assert!(!c.page.contains("departureDisable") && !c.page.contains("\"departureGroups"));
        for op in ["departureDisable", "departureGroups"] {
            assert!(c.geste(json!({"op":op,"checked":"1"})).is_err(), "{op}");
        }
        assert_eq!(photographie(), avant);
    }
}

#[test]
fn un_changement_apres_le_diagnostic_arrete_la_suite() {
    let sacha = technique("Sacha Démo");
    let mut c = ouvrir(&sacha);
    c.voir(json!({"op":"departureRead"}));
    annuaire::avec(|a| a.membre(&application("GG Vide"), &sacha, true));
    let r = c.voir(json!({"op":"departureDisable","checked":"1"}));
    assert!(r["message"].as_str().unwrap().contains("La situation a changé"), "{r}");
    assert!(c.texte().contains("GG Vide · À retirer"));
    assert!(c.demander(json!({"op":"accountDisable"})).is_err());
    desactiver(&mut c);
    // Un groupe ajouté depuis n’a pas été lu : rien ne se prépare.
    annuaire::avec(|a| a.membre(&application("GG Métier"), &sacha, true));
    assert!(c.geste(json!({"op":"departureGroups","checked":"1"})).unwrap_err().contains("ont changé"));
    // Un compte réactivé entre-temps non plus.
    annuaire::avec(|a| {
        a.membre(&application("GG Métier"), &sacha, false);
        a.poser(&sacha, "userAccountControl", &["512"]);
    });
    assert!(c.geste(json!({"op":"departureGroups","checked":"1"})).unwrap_err().contains("ont changé"));
    assert_eq!(ecritures().len(), 1);
}

#[test]
fn un_groupe_imbrique_ou_protege_s_annonce_et_ne_se_propose_pas() {
    let camille = accueil("Camille Exemple");
    let mut c = ouvrir(&camille);
    c.voir(json!({"op":"departureRead"}));
    let page = c.texte();
    for attendu in ["Responsable Sacha Démo", "GG Accueil · Appartient à un autre groupe, à retirer hors de la console", "GG Mobile · À retirer",
        "GG Métier · donné par GG Accueil", "certains liens sont hors du périmètre géré", "Groupes hérités · 1, liste incomplète", "1 à traiter hors de ce suivi"] {
        assert!(page.contains(attendu), "{attendu} : {page}");
    }
    desactiver(&mut c);
    c.voir(json!({"op":"departureGroups","checked":"1"}));
    assert!(c.texte().contains("Lien 1 sur 1"));
    c.voir(json!({"op":"adLinkReview"}));
    // Réactivé après la relecture : l’envoi natif refuse le retrait.
    annuaire::avec(|a| a.poser(&camille, "userAccountControl", &["512"]));
    assert_eq!(c.confirmer("groupRemove").unwrap()["verified"], false);
    assert_eq!(constat(&camille, "memberOf").len(), 2);
    // Un groupe d’administration se dit protégé.
    let actif = sous("CN=Jetable Actif,OU=Unité pleine,OU=Essais");
    let mut c = ouvrir(&actif);
    annuaire::avec(|a| a.membre(&sous("CN=Pilotage du domaine,OU=Archives,OU=Groupes"), &actif, true));
    c.voir(json!({"op":"departureRead"}));
    let page = c.texte();
    assert!(page.contains("Pilotage du domaine · Groupe protégé, à retirer hors de la console"), "{page}");
    assert!(!c.page.contains("\"departureGroups"));
}

#[test]
fn une_affectation_declaree_se_lit_a_cote_des_observations() {
    let sacha = technique("Sacha Démo");
    let mut c = ouvrir(&sacha);
    for unite in ["OU=Technique,OU=Utilisateurs", "OU=Postes"] {
        super::index::recenser(&mut c, &sous(unite));
    }
    c.voir(json!({"op":"desk"}));
    c.voir(json!({"op":"deskAssign","person":"sacha.demo","pc":"P990001BB123001"}));
    c.voir(json!({"op":"deskImportApply"}));
    c.fiche(&sacha);
    c.voir(json!({"op":"departureRead"}));
    let page = c.texte();
    assert!(page.contains("Postes observés · 1 P990001AA123001"), "{page}");
    assert!(page.contains("Postes déclarés · 1 P990001BB123001"), "{page}");
}

#[test]
fn les_reglages_et_un_autre_depart_arretent_le_suivi() {
    let sacha = technique("Sacha Démo");
    let mut c = ouvrir(&sacha);
    for cle in ["accountDeparture", "nestedGroups", "adTeam"] {
        c.couper(&[cle]);
        assert!(c.geste(json!({"op":"departureRead"})).unwrap_err().contains("désactivée"), "{cle}");
    }
    // Sans espace local, les affectations restent inconnues et non à zéro.
    c.couper(&["adDesk"]);
    c.voir(json!({"op":"departureRead"}));
    assert!(c.texte().contains("Postes déclarés · –"));
    c.couper(&["accountDisable"]);
    assert!(c.geste(json!({"op":"departureDisable","checked":"1"})).unwrap_err().contains("désactivée"));
    c.couper(&[]);
    // Sans parc chargé, les postes ne valent pas zéro.
    c.parc(vec![]);
    c.voir(json!({"op":"departureRead","key":"again"}));
    assert!(c.texte().contains("Postes observés · –"));
    c.fiche(&accueil("Camille Exemple"));
    assert!(c.geste(json!({"op":"departureRead"})).unwrap_err().contains("Un autre départ est en cours : Sacha Démo"));
    c.voir(json!({"op":"departureClose"}));
    c.voir(json!({"op":"departureRead"}));
    assert!(c.texte().contains("Départ en cours · Camille Exemple"));
    assert!(ecritures().is_empty());
}

#[test]
fn une_desactivation_sans_reponse_impose_de_relire_le_diagnostic() {
    let sacha = technique("Sacha Démo");
    let mut c = ouvrir(&sacha);
    c.voir(json!({"op":"departureRead"}));
    c.voir(json!({"op":"departureDisable","checked":"1"}));
    annuaire::avec(|a| a.pannes.push_back(Panne::ReponsePerdue(81)));
    assert_eq!(c.confirmer("accountDisable").unwrap()["verified"], false);
    assert!(c.texte().contains("sans relancer la désactivation"));
    for op in ["departureDisable", "departureGroups"] {
        assert!(c.geste(json!({"op":op,"checked":"1"})).is_err());
    }
    c.voir(json!({"op":"departureRead","key":"again"}));
    assert!(c.texte().contains("Déjà désactivé à la lecture"));
    assert_eq!(etat(&sacha), "514");
    assert_eq!(constat(&sacha, "memberOf").len(), 2);
    assert_eq!(ecritures().len(), 1);
}

#[test]
fn un_depart_coupe_bloque_son_apercu_et_ses_liens_sans_condamner_la_fiche() {
    let sacha = technique("Sacha Démo");
    let mut c = ouvrir(&sacha);
    c.voir(json!({"op":"departureRead"}));
    c.voir(json!({"op":"departureDisable","checked":"1"}));
    c.couper(&["accountDeparture"]);
    assert!(c.demander(json!({"op":"accountDisable"})).unwrap_err().contains("désactivée"));
    assert!(ecritures().is_empty());
    c.voir(json!({"op":"cancelEditPlan"}));
    // Le geste indépendant de la fiche reste disponible.
    c.voir(json!({"op":"prepareAccountDisable"}));
    assert_eq!(c.confirmer("accountDisable").unwrap()["verified"], true);
    c.couper(&[]);
    c.voir(json!({"op":"departureGroups","checked":"1"}));
    c.couper(&["accountDeparture"]);
    assert!(c.geste(json!({"op":"adLinkReview"})).unwrap_err().contains("désactivée"));
    c.couper(&[]);
    c.voir(json!({"op":"adLinkReview"}));
    c.couper(&["adTeam"]);
    assert!(c.demander(json!({"op":"groupRemove"})).unwrap_err().contains("désactivée"));
    c.voir(json!({"op":"adLinkClose"}));
    assert_eq!(constat(&sacha, "memberOf").len(), 2);
    assert_eq!(ecritures().len(), 1);
}

#[test]
fn un_groupe_recree_au_meme_endroit_impose_un_nouveau_diagnostic() {
    let sacha = technique("Sacha Démo");
    let mut c = ouvrir(&sacha);
    c.voir(json!({"op":"departureRead"}));
    let remplacer = || annuaire::avec(|a| {
        let ancien = a.trouver(&application("GG Équipe")).unwrap();
        a.effacer(ancien);
        let nouveau = ajouter_dans(a, &sous("OU=Applications,OU=Groupes"), "GG Équipe", "group", "GG_Equipe");
        a.membre(&nouveau, &sacha, true);
    });
    remplacer();
    let r = c.voir(json!({"op":"departureDisable","checked":"1"}));
    assert!(r["message"].as_str().unwrap_or_default().contains("La situation a changé"), "{r}");
    assert!(c.demander(json!({"op":"accountDisable"})).is_err());
    desactiver(&mut c);
    remplacer();
    assert!(c.geste(json!({"op":"departureGroups","checked":"1"})).unwrap_err().contains("groupe"));
    assert!(c.geste(json!({"op":"adLinkReview"})).is_err());
    assert_eq!(ecritures().len(), 1);
}
