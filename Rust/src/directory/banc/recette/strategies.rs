//! Liens des unités d’un poste retrouvé par son nom, tels que la comparaison des
//! stratégies les demande. Même lecture que la fiche de l’ordinateur.
use super::*;
use crate::directory::Directory;

const POSTE: &str = "P990001AA123001";
#[test]
fn les_liens_d_un_poste_se_lisent_depuis_son_nom() {
    installer();
    strategies();
    let libre = || false;
    let lu = Directory::default().machine_policy(POSTE, &libre).unwrap();
    assert_eq!(lu["source"], "computer");
    let direct = &lu["gpo"]["entries"][0];
    assert_eq!((&direct["id"], &direct["label"], &direct["enabled"]), (&json!(A), &json!("Demo Impression"), &json!(true)));
    let hauts: Vec<_> = lu["gpo"]["parents"].as_array().unwrap().iter().filter(|p| p["entries"][0]["id"] == B).collect();
    assert_eq!((hauts.len(), &hauts[0]["entries"][0]["enforced"]), (1, &json!(true)));
    // Le poste a traité la première et ignore la seconde.
    let poste = json!({"processed":"30/12/2026 08:00","truncated":false,"applied":[{"guid":A,"name":"Demo Impression"}],"skipped":[]});
    let ecarts: Vec<_> = crate::domenia::gaps(&poste, &lu["gpo"])["rows"].as_array().unwrap().iter().filter(|r| r["gap"] == true).map(|r| r["name"].clone()).collect();
    assert_eq!(ecarts, ["Demo Énergie"]);
}

#[test]
fn un_poste_absent_ou_une_lecture_arretee_ne_rend_aucun_lien() {
    installer();
    strategies();
    let libre = || false;
    let annuaire = Directory::default();
    assert!(annuaire.machine_policy("P990001ZZ999999", &libre).is_err());
    assert!(annuaire.machine_policy("P990001AA123001.ailleurs.test", &libre).is_err());
    assert!(annuaire.machine_policy(POSTE, &|| true).is_err());
}

#[test]
fn une_unite_dit_ses_liens_leur_origine_et_l_ordre() {
    let mut c = Console::ouvrir();
    strategies();
    c.brancher(&sous("OU=990_AA,OU=SITES,OU=WINDOWS 11,OU=Postes"));
    c.voir(json!({"op":"adUnitPolicy"}));
    let page = c.bloc("Stratégies de l’unité", 1500);
    for attendu in ["1 Demo Énergie Imposé par Postes Postes", "2 Demo Impression Lien direct 990_AA",
        "Un lien lu n’est pas une stratégie appliquée."] {
        assert!(page.contains(attendu), "{attendu} dans {page}");
    }
    // L’origine d’un lien hérité ouvre son unité dans l’arbre.
    let (_, reste) = c.page.split_once("title=\"Ouvrir cette unité dans l’arbre\"").expect("origine");
    assert!(reste.starts_with(">Postes<"));
    let (avant, _) = c.page.split_once("\" title=\"Ouvrir cette unité").unwrap();
    let cle = avant.rsplit('"').next().unwrap().to_owned();
    c.voir(json!({"op":"branch","key":cle}));
    c.voir(json!({"op":"adUnitPolicy"}));
    assert!(c.bloc("Stratégies de l’unité · Postes", 900).contains("Demo Énergie Lien direct, imposé"));
    assert!(ecritures().is_empty());
}

#[test]
fn une_unite_sans_lien_n_est_vide_que_si_le_compte_peut_le_voir() {
    let mut c = Console::ouvrir();
    strategies();
    c.brancher(&sous("OU=Accueil,OU=Utilisateurs"));
    c.voir(json!({"op":"adUnitPolicy"}));
    let page = c.bloc("Stratégies de l’unité", 900);
    assert!(page.contains("Aucun lien sur cette unité ni sur ses parentes du périmètre."), "{page}");
    // Le même vide, sans le droit de voir l’attribut, n’est plus une preuve.
    masquer(&sous("OU=Accueil,OU=Utilisateurs"), "gPLink");
    c.voir(json!({"op":"adUnitPolicy"}));
    let page = c.bloc("Stratégies de l’unité", 900);
    assert!(page.contains("Lecture partielle") && page.contains("Aucun lien visible."), "{page}");
    assert!(!page.contains("Aucun lien sur cette unité"), "{page}");
}

#[test]
fn deux_unites_se_relisent_ensemble_et_montrent_leurs_ecarts() {
    let mut c = Console::ouvrir();
    strategies();
    c.brancher(&sous("OU=990_AA,OU=SITES,OU=WINDOWS 11,OU=Postes"));
    let autre = c.choix("other", "Utilisateurs").expect("unité chargée");
    let demande = json!({"op":"adUnitCompare","other":autre});
    c.voir(demande.clone());
    let page = c.bloc("Stratégies de l’unité", 1500);
    assert!(page.contains("2 écarts · 0 stratégie commune"), "{page}");
    assert!(page.contains("Demo Impression Lien direct Absente"), "{page}");
    // La comparaison relit : un lien ajouté entre-temps change l’écart.
    annuaire::avec(|a| {
        let lien = a.constat(&sous("OU=990_AA,OU=SITES,OU=WINDOWS 11,OU=Postes"), "gPLink");
        a.poser(&sous("OU=Utilisateurs"), "gPLink", &[&lien[0]]);
    });
    c.voir(demande);
    let page = c.bloc("Stratégies de l’unité", 1500);
    assert!(page.contains("1 écart · 1 stratégie commune"), "{page}");
    // Ni soi-même, ni une unité hors de l’arbre.
    let moi = c.bouton("branch", &sous("OU=990_AA,OU=SITES,OU=WINDOWS 11,OU=Postes")).expect("unité courante");
    for bad in [moi, "9999".into(), "0".into(), "x".into()] {
        assert!(c.geste(json!({"op":"adUnitCompare","other":bad})).is_err());
    }
}
