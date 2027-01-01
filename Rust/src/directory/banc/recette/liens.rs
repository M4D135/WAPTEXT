//! Navigation d’une fiche à l’autre : équipe d’un responsable, usages d’un
//! groupe, homonymes et retour à la liste. Aucune écriture dans l’annuaire.
use super::*;
use crate::directory::banc::droits::{self, Regle};

fn confier(dn: &str, attribut: &str, valeur: &str) {
    annuaire::avec(|a| a.poser(dn, attribut, &[valeur]));
}
fn equipe(c: &mut Console, etendue: &str) -> String {
    c.voir(json!({"op":"adTeam","key":"read","extent":etendue}));
    let page = c.texte();
    let debut = page.find("compte direct ·").or_else(|| page.find("comptes directs ·")).expect("équipe lue");
    page[debut - 2..].chars().take(700).collect::<String>() + &c.lignes("ad-equipe").join("\n")
}
fn titre(c: &Console) -> String {
    let page = &c.page;
    let (_, reste) = page.split_once("ad-card").expect("fiche");
    let (_, reste) = reste.split_once("<h2>").expect("titre");
    reste.split_once("</h2>").unwrap().0.to_owned()
}

#[test]
fn une_chaine_de_responsables_se_parcourt_sans_confondre_les_homonymes() {
    let mut c = Console::ouvrir();
    let (sacha, morgan) = (technique("Sacha Démo"), technique("Morgan Relais"));
    confier(&sacha, "manager", &morgan);
    // Un homonyme, rangé ailleurs, dirige une autre personne.
    let homonyme = ajouter(&sous("OU=Accueil,OU=Utilisateurs"), "Sacha Démo", "user", "sacha.demo2");
    confier(&accueil("Dominique Essai"), "manager", &homonyme);
    let avant = photographie();

    c.fiche(&morgan);
    assert!(equipe(&mut c, "all").starts_with("1 "), "{}", c.texte());
    c.voir(json!({"op":"adTeam","key":"open/0"}));
    assert_eq!(titre(&c), "Sacha Démo");
    // L’unité choisie reste celle du technicien. Camille est rangée ailleurs.
    let page = equipe(&mut c, "branch");
    assert!(page.contains("Technique et ses sous-unités"), "{page}");
    assert!(page.contains("Aucun compte visible dans cette lecture."), "{page}");
    assert!(page.contains("responsable n’est pas lisible n’apparaît pas ici"), "{page}");
    let page = equipe(&mut c, "all");
    assert!(page.contains("Camille Exemple") && !page.contains("Dominique"), "{page}");
    c.voir(json!({"op":"adTeam","key":"open/0"}));
    assert_eq!(titre(&c), "Camille Exemple");
    assert!(c.texte().contains("Revenir à Sacha Démo"));

    // Le retour retrouve la fiche et la liste déjà lue, puis la fiche d’avant.
    c.voir(json!({"op":"adCardBack"}));
    assert_eq!(titre(&c), "Sacha Démo");
    assert!(c.texte().contains("1 compte direct"));
    c.voir(json!({"op":"adCardBack"}));
    assert_eq!(titre(&c), "Morgan Relais");
    assert!(c.geste(json!({"op":"adCardBack"})).is_err());

    // Le même nom ailleurs garde sa propre équipe.
    c.fiche(&homonyme);
    let page = equipe(&mut c, "all");
    assert!(page.contains("Dominique Essai") && !page.contains("Camille"), "{page}");
    assert_eq!(photographie(), avant);
    assert!(ecritures().is_empty());
}

#[test]
fn un_membre_deplace_apres_la_lecture_se_retrouve_par_son_identifiant() {
    let mut c = Console::ouvrir();
    c.fiche(&technique("Sacha Démo"));
    equipe(&mut c, "all");
    let ancien = accueil("Camille Exemple");
    annuaire::avec(|a| a.emmener(&ancien, &sous("OU=Essais")));
    // Un homonyme prend sa place. Il n’est jamais ouvert à sa place.
    ajouter(&sous("OU=Accueil,OU=Utilisateurs"), "Camille Exemple", "user", "camille.autre");
    c.voir(json!({"op":"adTeam","key":"open/0"}));
    let page = c.texte();
    assert!(page.contains("camille.exemple") && !page.contains("camille.autre"), "{page}");
    assert!(page.contains(&format!("CN=Camille Exemple,{}", sous("OU=Essais"))));
}

#[test]
fn l_equipe_ne_part_que_d_une_fiche_relue_et_du_choix_propose() {
    let mut c = Console::ouvrir();
    c.fiche(&technique("Sacha Démo"));
    for refus in [
        json!({"op":"adTeam","key":"open/0"}),
        json!({"op":"adTeam","key":"read","extent":"OU=Administration"}),
        json!({"op":"adTeam","key":"read","dn":"CN=Autre","extent":"all"}),
        json!({"op":"adGroupUse","key":"read","extent":"all"}),
    ] {
        assert!(c.geste(refus.clone()).is_err(), "{refus}");
    }
    equipe(&mut c, "all");
    assert!(c.geste(json!({"op":"adTeam","key":"open/7"})).is_err());
    assert!(c.geste(json!({"op":"adTeam","key":"unit/0"})).is_err());
    c.voir(json!({"op":"adTeam","key":"close"}));
    assert!(!c.texte().contains("compte direct"));
}

#[test]
fn un_groupe_montre_ses_usages_visibles_et_ce_qui_n_a_pas_ete_regarde() {
    let mut c = Console::ouvrir();
    let groupe = application("GG Accueil");
    let (essais, technique) = (sous("OU=Essais"), sous("OU=Technique,OU=Utilisateurs"));
    let poste = sous("CN=P990001AA123001,OU=990_AA,OU=SITES,OU=WINDOWS 11,OU=Postes");
    confier(&essais, "managedBy", &groupe);
    confier(&poste, "managedBy", &groupe);
    confier(&sous("OU=Archives,OU=Groupes"), "managedBy", &groupe);
    masquer(&sous("OU=Archives,OU=Groupes"), "managedBy");
    let sid = annuaire::avec(|a| a.fiche(a.trouver(&groupe).unwrap()).and_then(|f| f.sid())).unwrap();
    annuaire::avec(|a| a.regle(&technique, Regle::permet(sid.clone(), droits::ECRIRE).transmise()));
    // Un refus nomme aussi le groupe.
    annuaire::avec(|a| a.regle(&essais, Regle::refuse(sid, droits::ECRIRE)));
    let avant = photographie();
    // L’arbre chargé dit quelles unités relire.
    c.brancher(&technique);
    c.fiche(&groupe);
    let page = c.texte();
    let usage = &page[page.rfind("À quoi sert ce groupe").unwrap()..];
    assert!(usage.contains("GG Métier") && usage.contains("Partages de fichiers et droits sur les dossiers · non examiné"), "{usage}");
    c.voir(json!({"op":"adGroupUse","key":"read","extent":"all"}));
    let page = c.texte();
    let usage = page[page.rfind("À quoi sert ce groupe").unwrap()..].to_owned();
    assert!(usage.contains("2 objets dont ce groupe est le gestionnaire"), "{usage}");
    let mut confies = c.lignes("ad-usages");
    confies.sort();
    assert_eq!(
        confies,
        ["Essais À la racine du périmètre Unité", "P990001AA123001 Postes › WINDOWS 11 › SITES › 990_AA Poste"]
    );
    assert!(usage.contains("Unités dont les droits nomment ce groupe · 2"), "{usage}");
    assert!(usage.contains("Technique Autorisation posée sur cette unité"), "{usage}");
    assert!(usage.contains("Essais Refus qui nomme ce groupe"), "{usage}");
    assert!(usage.contains("Une liste vide ne prouve pas que le groupe ne sert plus."));
    assert!(!page.to_lowercase().contains("inutilisé"));
    assert_eq!(photographie(), avant);
    assert!(ecritures().is_empty());

    // Chaque ligne ouvre son objet : ici l’unité, dans l’arbre.
    let cle = c.bouton("adGroupUse", &essais).expect("ligne de l’unité");
    c.voir(json!({"op":"adGroupUse","key":cle}));
    let page = c.texte();
    assert!(page.contains("Rechercher dans Essais") && page.contains("Revenir à GG Accueil"), "{page}");
    c.voir(json!({"op":"adCardBack"}));
    assert_eq!(titre(&c), "GG Accueil");
    assert!(c.texte().contains("2 objets dont ce groupe est le gestionnaire"));
}

#[test]
fn une_unite_dont_les_droits_sont_illisibles_reste_non_examinee() {
    let mut c = Console::ouvrir();
    let technique = sous("OU=Technique,OU=Utilisateurs");
    let support = annuaire::avec(|a| a.fiche(a.trouver(SUPPORT).unwrap()).and_then(|f| f.sid())).unwrap();
    annuaire::avec(|a| a.regle(&technique, Regle::refuse(support, droits::LIRE_DROITS)));
    c.brancher(&technique);
    c.fiche(&application("GG Vide"));
    c.voir(json!({"op":"adGroupUse","key":"read","extent":"branch"}));
    let page = c.texte();
    assert!(page.contains("Droits illisibles sur une unité, non examinée."), "{page}");
    assert!(page.contains("Aucun objet visible dans cette lecture."), "{page}");
}

#[test]
fn deux_groupes_du_meme_nom_sont_refuses_avant_tout_apercu() {
    let mut c = Console::ouvrir();
    ajouter(&sous("OU=Archives,OU=Groupes"), "GG Vide", "group", "GG Vide 2");
    let avant = photographie();
    c.fiche(&technique("Sacha Démo"));
    let erreur = c.geste(json!({"op":"groupLookup","lookup":"GG Vide"})).unwrap_err();
    assert!(erreur.contains("Aucun résultat unique"), "{erreur}");
    assert!(c.demander(json!({"op":"groupAdd"})).is_err());
    assert_eq!(photographie(), avant);
}

#[test]
fn une_fiche_liee_rend_la_liste_avec_son_filtre_et_sa_selection() {
    let mut c = Console::ouvrir();
    c.brancher(&sous("OU=Utilisateurs"));
    c.voir(json!({"op":"list","kind":"user","recursive":"1"}));
    c.voir(json!({"op":"filter","filter":"e","sort":"name"}));
    let cle = c.bouton("peek", &accueil("Camille Exemple")).unwrap();
    c.voir(json!({"op":"adPick","key":cle}));
    c.relire(&accueil("Camille Exemple"));
    c.voir(json!({"op":"findManager"}));
    assert_eq!(titre(&c), "Sacha Démo");
    c.voir(json!({"op":"adCardList"}));
    let page = c.texte();
    assert!(page.contains("1 / 100 sélectionnés"), "{page}");
    assert!(c.page.contains(r#"name="filter" value="e""#));
    assert!(!page.contains("Fermer la fiche"));
    assert!(c.geste(json!({"op":"adCardList"})).is_err());
}

#[test]
fn la_creation_d_unite_nomme_son_parent_et_dit_ce_qui_en_a_ete_lu() {
    let mut c = Console::ouvrir();
    let essais = sous("OU=Essais");
    c.brancher(&essais);
    let page = c.texte();
    let creation = page[page.rfind("Créer une sous-unité").unwrap()..].to_owned();
    assert!(creation.contains(&format!("Unité parente {essais} Sous-unités lues le")), "{creation}");
    assert!(creation.contains("1, liste complète"), "{creation}");
    c.voir(json!({"op":"prepareOuCreate","name":"Unité neuve","description":""}));
    let page = c.texte();
    let apercu = &page[page.find("Vérifier avant confirmation").unwrap()..];
    assert!(apercu.contains(&format!("Unité parente {essais}")), "{apercu}");
}

#[test]
fn un_compte_peu_lisible_propose_une_relecture_sans_inventer_d_etat() {
    let mut c = Console::ouvrir();
    let camille = accueil("Camille Exemple");
    c.compte(DELEGUE);
    c.fiche(&camille);
    let page = c.texte();
    assert!(page.contains("Âge du mot de passe 30 jours"), "{page}");
    assert!(page.contains("Lecture de la fiche Complète"), "{page}");
    assert!(!page.contains("Fiche peu lisible"));
    for attribut in ["userAccountControl", "pwdLastSet", "accountExpires", "memberOf", "msDS-User-Account-Control-Computed", "msDS-UserPasswordExpiryTimeComputed"] {
        masquer(&camille, attribut);
    }
    c.fiche(&camille);
    let page = c.texte();
    assert!(page.contains("Fiche peu lisible avec ce compte"), "{page}");
    assert!(page.contains("Âge du mot de passe Non lu"), "{page}");
    assert!(page.contains("Prochaine échéance Non établie"), "{page}");
}
