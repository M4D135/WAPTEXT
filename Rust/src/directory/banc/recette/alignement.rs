//! Alignement des groupes sur un collègue ou sur le modèle d’une unité : écarts,
//! choix ligne à ligne, un lien à la fois, rien sans confirmation.
use super::*;

/// Sacha n’a pas « GG Vide », que Camille a. « GG Équipe » est à Sacha seul.
fn ouvrir() -> (Console, String) {
    let sacha = technique("Sacha Démo");
    let mut c = Console::ouvrir();
    annuaire::avec(|a| a.membre(&application("GG Vide"), &accueil("Camille Exemple"), true));
    c.fiche(&sacha);
    c.voir(json!({"op":"alignOpen"}));
    (c, sacha)
}
/// Nom de la case à cocher d’un groupe, comme la page la porte.
fn case(c: &Console, groupe: &str) -> Option<String> {
    let avant = c.page.split(&format!("<strong>{groupe}</strong>")).next().filter(|a| a.len() < c.page.len())?;
    let (_, ligne) = avant.rsplit_once("<li")?;
    ligne.split_once("name=\"")?.1.split_once('"').map(|(n, _)| n.to_owned())
}
fn preparer(c: &mut Console, groupes: &[&str]) -> Result<Value, String> {
    let mut demande = json!({"op":"alignPrepare"});
    for g in groupes {
        demande[case(c, g).expect(g)] = json!("1");
    }
    c.geste(demande)
}

#[test]
fn chaque_ecart_se_choisit_puis_se_confirme_seul() {
    let (mut c, sacha) = ouvrir();
    let avant = photographie();
    assert!(!c.page.contains("Comparer au modèle"), "aucun modèle défini, aucun modèle proposé");
    c.voir(json!({"op":"alignRead","account":"WXDEMO\\Camille.Exemple"}));
    let page = c.texte();
    for attendu in ["Comparé à Camille Exemple (camille.exemple)", "un groupe direct en commun", "Chez la référence seulement · 2", "Chez ce compte seulement · 1",
        "GG Vide À ajouter", "Appartient à un autre groupe, à ajouter hors de la console", "GG Équipe À retirer", "hérités de la référence ne sont pas tous lisibles"] {
        assert!(page.contains(attendu), "{attendu} : {page}");
    }
    let zone = c.page.split("ad-align-form").nth(1).unwrap().split("</form>").next().unwrap();
    assert!(!zone.contains(" checked") && case(&c, "GG Accueil").is_none());
    // Rien de coché, une case inventée ou dans le mauvais sens : rien ne se prépare.
    assert!(c.geste(json!({"op":"alignPrepare"})).unwrap_err().contains("Cochez au moins un groupe"));
    let ajout = case(&c, "GG Vide").unwrap();
    for faux in [format!("r{}", &ajout[1..]), "a99".into(), "x".into()] {
        assert!(c.geste(json!({"op":"alignPrepare",faux:"1"})).is_err());
    }
    preparer(&mut c, &["GG Vide", "GG Équipe"]).unwrap();
    assert_eq!(photographie(), avant, "préparer n’écrit rien");
    // L’annulation ne change rien, puis chaque lien part seul.
    c.voir(json!({"op":"adLinkReview"}));
    let question = c.demander(json!({"op":"groupAdd"})).unwrap();
    let _ = c.repondre(&question, false, "");
    assert!(ecritures().is_empty());
    let r = c.confirmer("groupAdd").unwrap();
    assert_eq!(r["verified"], true, "{}", r["message"]);
    assert_eq!((ecritures().len(), constat(&sacha, "memberOf").len()), (1, 3));
    c.voir(json!({"op":"adLinkReview"}));
    let r = c.confirmer("groupRemove").unwrap();
    assert_eq!(r["verified"], true, "{}", r["message"]);
    assert_eq!((ecritures().len(), constat(&sacha, "memberOf").len()), (1, 2));
    c.voir(json!({"op":"adLinkClose"}));
    let page = c.texte();
    assert!(page.contains("GG Vide Vérifié") && page.contains("GG Équipe Retiré et vérifié"), "{page}");
    // Une nouvelle comparaison garde les résultats et ne repropose rien.
    c.voir(json!({"op":"alignRead","key":"again"}));
    let page = c.texte();
    assert!(page.contains("GG Équipe Retiré et vérifié") && page.contains("2 groupes directs en commun") && !c.page.contains("alignPrepare"), "{page}");
}

#[test]
fn une_liste_masquee_interdit_les_retraits() {
    let (mut c, _) = ouvrir();
    voiler(&accueil("Camille Exemple"), "user", "memberOf");
    c.voir(json!({"op":"alignRead","account":"camille.exemple"}));
    let page = c.texte();
    assert!(page.contains("GG Équipe Retrait impossible, une liste de groupes est incomplète") && page.contains("Aucun retrait n’est proposé"), "{page}");
    assert!(case(&c, "GG Équipe").is_none());
}

#[test]
fn un_ecart_disparu_depuis_la_comparaison_arrete_tout() {
    let (mut c, sacha) = ouvrir();
    c.voir(json!({"op":"alignRead","account":"camille.exemple"}));
    annuaire::avec(|a| a.membre(&application("GG Équipe"), &accueil("Camille Exemple"), true));
    let r = preparer(&mut c, &["GG Vide", "GG Équipe"]).unwrap();
    assert!(r["message"].as_str().unwrap().contains("Rien n’est parti"), "{r}");
    assert!(c.demander(json!({"op":"groupAdd"})).is_err() && c.geste(json!({"op":"adLinkReview"})).is_err());
    assert!(ecritures().is_empty() && constat(&sacha, "memberOf").len() == 2);
}

#[test]
fn le_modele_d_une_unite_n_apparait_que_s_il_est_defini() {
    let (mut c, _) = ouvrir();
    assert!(c.geste(json!({"op":"alignRead","key":"model"})).is_err());
    assert!(c.geste(json!({"op":"alignRead","account":"sacha.demo"})).unwrap_err().contains("autre compte"));
    assert!(c.geste(json!({"op":"alignRead","account":"inconnu"})).unwrap_err().contains("introuvable"));
    c.voir(json!({"op":"alignRead","account":"camille.exemple"}));
    let r = c.voir(json!({"op":"alignModelKeep"}));
    assert!(r["message"].as_str().unwrap().contains("Technique"), "{r}");
    c.voir(json!({"op":"alignClose"}));
    // Un autre compte de la même unité le retrouve, un compte d’ailleurs non.
    c.fiche(&technique("Morgan Relais"));
    c.voir(json!({"op":"alignOpen"}));
    assert!(c.texte().contains("Modèle de l’unité « Utilisateurs › Technique » Camille Exemple (camille.exemple)"), "{}", c.texte());
    c.voir(json!({"op":"alignRead","key":"model"}));
    assert!(c.texte().contains("Comparé à Camille Exemple"));
    c.voir(json!({"op":"alignModelDrop"}));
    assert!(!c.page.contains("Comparer au modèle"));
    c.voir(json!({"op":"alignClose"}));
    c.fiche(&accueil("Dominique Essai"));
    c.voir(json!({"op":"alignOpen"}));
    assert!(!c.page.contains("Comparer au modèle"));
    assert!(ecritures().is_empty());
}

#[test]
fn deux_fiches_comparees_s_alignent_dans_le_sens_annonce() {
    let mut c = Console::ouvrir();
    for (nom, op) in [(technique("Sacha Démo"), "compareA"), (accueil("Camille Exemple"), "compareB")] {
        c.fiche(&nom);
        c.voir(json!({"op":op}));
    }
    c.voir(json!({"op":"comparison"}));
    assert!(c.texte().contains("Aligner A sur B"));
    c.voir(json!({"op":"alignPair"}));
    let page = c.texte();
    assert!(page.contains("Aligner les groupes · Sacha Démo") && page.contains("Comparé à Camille Exemple") && page.contains("GG Équipe À retirer"), "{page}");
    // Un autre compte ne remplace pas une comparaison ouverte.
    c.fiche(&technique("Alex Principal"));
    assert!(c.geste(json!({"op":"alignOpen"})).unwrap_err().contains("Un autre alignement"));
    assert!(ecritures().is_empty());
}

#[test]
fn les_reglages_coupent_chaque_sens() {
    let (mut c, _) = ouvrir();
    c.voir(json!({"op":"alignRead","account":"camille.exemple"}));
    c.couper(&["groupRemove"]);
    assert!(preparer(&mut c, &["GG Équipe"]).is_err());
    c.couper(&["groupAdd"]);
    assert!(preparer(&mut c, &["GG Vide"]).is_err());
    c.couper(&["groupAlign"]);
    assert!(c.geste(json!({"op":"alignRead","key":"again"})).is_err());
    assert!(ecritures().is_empty());
}

#[test]
fn un_ecart_ignore_disparu_ne_redevient_pas_une_proposition() {
    let (mut c, _) = ouvrir();
    c.voir(json!({"op":"alignRead","account":"camille.exemple"}));
    preparer(&mut c, &["GG Équipe"]).unwrap();
    c.voir(json!({"op":"adLinkSkip"}));
    c.voir(json!({"op":"adLinkClose"}));
    // Le groupe est désormais commun. Le souvenir du lien passé n’autorise plus un retrait.
    annuaire::avec(|a| a.membre(&application("GG Équipe"), &accueil("Camille Exemple"), true));
    let r = preparer(&mut c, &["GG Équipe"]).unwrap();
    assert!(r["message"].as_str().unwrap_or_default().contains("Rien n’est parti"), "{r}");
    assert!(case(&c, "GG Équipe").is_none());
    assert!(c.geste(json!({"op":"adLinkReview"})).is_err());
    assert!(ecritures().is_empty());
}

#[test]
fn un_alignement_coupe_garde_son_origine_dans_la_serie() {
    let (mut c, _) = ouvrir();
    c.voir(json!({"op":"alignRead","account":"camille.exemple"}));
    preparer(&mut c, &["GG Vide"]).unwrap();
    c.voir(json!({"op":"adLinkReview"}));
    for cle in ["groupAlign", "nestedGroups", "groupAdd", "adMembershipBatch"] {
        c.couper(&[cle]);
        assert!(c.demander(json!({"op":"groupAdd"})).unwrap_err().contains("désactivée"), "{cle}");
    }
    c.voir(json!({"op":"adLinkClose"}));
    assert!(ecritures().is_empty());
}

#[test]
fn un_groupe_recree_sous_le_meme_nom_perd_sa_selection() {
    let (mut c, _) = ouvrir();
    c.voir(json!({"op":"alignRead","account":"camille.exemple"}));
    annuaire::avec(|a| {
        let ancien = a.trouver(&application("GG Vide")).unwrap();
        a.effacer(ancien);
        let nouveau = ajouter_dans(a, &sous("OU=Applications,OU=Groupes"), "GG Vide", "group", "GG_Vide");
        a.membre(&nouveau, &accueil("Camille Exemple"), true);
    });
    let r = preparer(&mut c, &["GG Vide"]).unwrap();
    assert!(r["message"].as_str().unwrap_or_default().contains("Rien n’est parti"), "{r}");
    assert!(c.geste(json!({"op":"adLinkReview"})).is_err());
    assert!(ecritures().is_empty());
}
