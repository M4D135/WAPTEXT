//! Scénario 7 · Création d’unité.
use super::*;

const NOM: &str = "Accueil, étage 2";

#[test]
fn un_nom_avec_virgule_garde_son_chemin_et_ses_proprietes() {
    let mut c = Console::ouvrir();
    let essais = sous("OU=Essais");
    c.brancher(&essais);
    c.voir(json!({"op":"prepareOuCreate","name":NOM,"description":"Unité fictive",
        "street":"1 rue de l’Essai","city":"Exempleville","region":"","postal":"99001","office":"B2"}));
    let r = c.confirmer("ouCreate").unwrap();
    assert_eq!(r["verified"], true, "{}", r["message"]);
    let dn = format!("OU=Accueil\\, étage 2,{essais}");
    for (attribut, valeur) in [
        ("ou", NOM),
        ("description", "Unité fictive"),
        ("street", "1 rue de l’Essai"),
        ("l", "Exempleville"),
        ("postalCode", "99001"),
    ] {
        assert_eq!(constat(&dn, attribut), [valeur], "{attribut}");
    }
    assert_eq!(ecritures().len(), 1);
    // L’unité se rouvre depuis l’arbre, sans couper son nom à la virgule.
    c.brancher(&dn);
    c.voir(json!({"op":"list","kind":"all"}));
    assert!(c.texte().contains("Accueil, étage 2"));
}

#[test]
fn sans_refus_explicite_sur_le_parent_la_creation_est_arretee() {
    for (parent, protege) in [("OU=Essais", false), ("OU=Groupes", true)] {
        let mut c = Console::ouvrir();
        let avant = photographie();
        c.brancher(&sous(parent));
        let r = c
            .geste(json!({"op":"prepareOuCreate","name":"Unité protégée","description":"",
                "requireParentDenial":"1"}))
            .and_then(|_| c.confirmer("ouCreate"));
        if protege {
            let r = r.unwrap();
            assert_eq!(r["verified"], true, "{}", r["message"]);
            continue;
        }
        let erreur = r.unwrap_err();
        assert!(erreur.contains("Refus explicite de supprimer les enfants"), "{erreur}");
        assert_eq!(photographie(), avant);
        assert!(ecritures().is_empty());
    }
}

#[test]
fn un_homonyme_cree_entre_temps_n_est_ni_remplace_ni_repris() {
    let mut c = Console::ouvrir();
    let essais = sous("OU=Essais");
    c.brancher(&essais);
    c.voir(json!({"op":"prepareOuCreate","name":NOM,"description":"Demande"}));
    let parent = essais.clone();
    let ailleurs = annuaire::avec(|a| {
        let id = a.trouver(&parent).unwrap();
        let id = a.creer(id, "OU", NOM, "organizationalUnit");
        let dn = a.dn(id).unwrap();
        a.poser(&dn, "description", &["Autre administrateur"]);
        dn
    });
    let r = c.confirmer("ouCreate").unwrap();
    assert_eq!(r["verified"], false);
    assert_eq!(r["message"], "Ce nom est déjà utilisé dans cette unité.");
    assert_eq!(constat(&ailleurs, "description"), ["Autre administrateur"]);
    assert!(ecritures().iter().all(|e| e["code"] != 0));
}
