//! Scénario 10 · Droits.
use super::*;

const TITRE: &str = "Droits sur les champs de la fiche";

#[test]
fn la_meme_fiche_change_d_indications_selon_le_profil() {
    let mut c = Console::ouvrir();
    let camille = accueil("Camille Exemple");
    c.compte(DELEGUE);
    c.fiche(&camille);
    assert!(c.bloc(TITRE, 90).contains("23 sur 23 signalés modifiables"));
    // Un droit précis est retiré à ce profil. Lui seul change d’indication.
    refuser_ecriture(&camille, "title");
    let avant = photographie();
    c.fiche(&camille);
    let page = c.bloc(TITRE, 1200);
    assert!(page.contains("22 sur 23 signalés modifiables"), "{page}");
    assert!(page.contains("Fonction Non signalée"), "{page}");
    assert!(page.contains("Service Signalée"));
    // Sans aucun droit d’écriture, le serveur n’envoie aucune liste. L’état
    // reste inconnu, jamais présenté comme une autorisation ou un refus.
    c.compte(RESTREINT);
    c.fiche(&camille);
    let page = c.bloc(TITRE, 500);
    assert!(page.contains("inconnus"), "{page}");
    assert!(page.contains("Réactivation (userAccountControl) · écriture inconnue"));
    assert!(!c.bloc(TITRE, 5000).contains("signalés modifiables"));
    assert_eq!(photographie(), avant);
}

#[test]
fn un_profil_restreint_est_refuse_par_le_controle_natif() {
    let mut c = Console::ouvrir();
    let camille = accueil("Camille Exemple");
    c.compte(RESTREINT);
    c.fiche(&camille);
    let avant = photographie();
    let essais = [("title", "Essai"), ("employeeID", "DEMO-009")];
    let preparer = |c: &mut Console, champ: &str, valeur: &str| {
        c.geste(json!({"op":"prepareDirectoryEdit","field":champ,"value":valeur}))
            .unwrap_err()
    };
    // Ce profil ne lit pas l’état du compte. La fiche arrête déjà l’aperçu.
    for (champ, valeur) in essais {
        let erreur = preparer(&mut c, champ, valeur);
        assert!(erreur.contains("illisible"), "{champ} : {erreur}");
        c.fiche(&camille);
    }
    assert_eq!(photographie(), avant);
    // Avec un état lisible, seul le contrôle natif connaît le droit retiré.
    c.compte(DELEGUE);
    for (champ, _) in essais {
        refuser_ecriture(&camille, champ);
    }
    let avant = photographie();
    for (champ, valeur) in essais {
        c.fiche(&camille);
        let erreur = preparer(&mut c, champ, valeur);
        assert!(erreur.starts_with("Délégation non confirmée"), "{champ} : {erreur}");
    }
    assert_eq!(photographie(), avant);
    assert!(ecritures().is_empty());
}

#[test]
fn la_delegation_lue_disparait_au_changement_de_fiche() {
    let mut c = Console::ouvrir();
    c.fiche(&accueil("Camille Exemple"));
    c.voir(json!({"op":"adDelegation"}));
    let page = c.bloc("Propriétaire et autorisations de la fiche", 1600);
    // Un refus direct ajouté sur la fiche se compte à la lecture suivante.
    assert!(page.contains("Directes 0 0") && page.contains("Héritées 11 0"), "{page}");
    assert!(page.contains("ne permettent pas de déduire un droit effectif"));
    masquer(&accueil("Camille Exemple"), "info");
    c.voir(json!({"op":"adDelegation"}));
    let page = c.bloc("Propriétaire et autorisations de la fiche", 1600);
    assert!(page.contains("Directes 0 1"), "{page}");
    c.relire(&accueil("Dominique Essai"));
    assert!(!c.texte().contains("Entrées de la liste de contrôle"));
}
