//! Scénario 5 · Appartenances.
use super::*;

fn lier(c: &mut Console, groupe: &str, compte: &str, op: &str) -> Result<(), String> {
    c.fiche(groupe);
    c.geste(json!({"op":"groupLookup","targetKind":"user","lookup":compte}))?;
    let r = c.confirmer(op)?;
    assert_eq!(r["verified"], true, "{} · {:?}", r["message"], ecritures());
    Ok(())
}

#[test]
fn le_premier_membre_entre_et_le_dernier_sort() {
    let mut c = Console::ouvrir();
    let (groupe, camille) = (application("GG Vide"), accueil("Camille Exemple"));
    lier(&mut c, &groupe, "camille.exemple", "groupAdd").unwrap();
    assert_eq!(constat(&groupe, "member"), [camille.as_str()]);
    lier(&mut c, &groupe, "camille.exemple", "groupRemove").unwrap();
    assert!(constat(&groupe, "member").is_empty());
    let recues = ecritures();
    assert_eq!(recues.len(), 2);
    assert!(recues.iter().all(|e| e["code"] == 0));
}

#[test]
fn une_liste_de_membres_illisible_n_est_jamais_annoncee_vide() {
    let mut c = Console::ouvrir();
    let groupe = application("GG Accueil");
    c.fiche(&groupe);
    assert!(c.texte().contains("Membres directs · 2"));
    masquer(&groupe, "member");
    c.fiche(&groupe);
    assert!(c.texte().contains(
        "Membres directs · – Liste non accessible au compte actif. Des liens peuvent exister."
    ));
}

#[test]
fn sans_lecture_des_membres_aucun_lien_n_est_modifie() {
    for (groupe, compte) in [("GG Vide", "camille.exemple"), ("GG Accueil", "sacha.demo")] {
        let mut c = Console::ouvrir();
        let groupe = application(groupe);
        masquer(&groupe, "member");
        let avant = photographie();
        let erreur = lier(&mut c, &groupe, compte, "groupAdd").unwrap_err();
        assert!(erreur.contains("membres"), "{erreur}");
        assert_eq!(photographie(), avant);
        assert!(ecritures().is_empty());
    }
}

#[test]
fn le_groupe_principal_se_lit_a_part_des_membres_directs() {
    let mut c = Console::ouvrir();
    // Depuis l’utilisateur : aucun lien direct, un groupe principal.
    c.fiche(&technique("Alex Principal"));
    assert!(c.texte().contains("Groupes directs · 0"));
    c.voir(json!({"op":"nestedGroups","key":"groups"}));
    let page = c.bloc("Groupes imbriqués · 0", 500);
    assert!(page.contains("Groupe principal · GG Équipe Groupes › Applications"), "{page}");
    assert!(!page.contains("Lecture partielle"), "{page}");
    // Retour depuis ce groupe : les deux listes restent séparées.
    c.fiche(&application("GG Équipe"));
    c.voir(json!({"op":"nestedGroups","key":"primary"}));
    let page = c.bloc("Membres directs · 1", 400);
    assert!(page.contains("CN=Sacha Démo") && !page.contains("Alex"), "{page}");
    let page = c.bloc("Membres par groupe principal · 1", 400);
    assert!(!page.contains("Sacha"), "{page}");
    assert_eq!(c.lignes("ad-principal"), ["Alex Principal Utilisateurs › Technique Utilisateur"]);
    assert!(page.contains("ne se retire pas comme un membre direct"));
}

#[test]
fn hors_perimetre_et_lecture_masquee_rendent_le_resultat_partiel() {
    // GG Accueil appartient aussi à un groupe situé hors de la branche.
    let mut c = Console::ouvrir();
    c.fiche(&application("GG Accueil"));
    let page = c.texte();
    assert!(page.contains("Liste partielle ou indisponible dans ce périmètre."));
    assert!(!page.contains("GG Voisin"));
    c.voir(json!({"op":"nestedGroups","key":"groups"}));
    assert!(c.bloc("Groupes imbriqués", 700).contains("Lecture partielle."));
    // Une chaîne lisible jusqu’au bout est complète. Elle redevient partielle
    // dès qu’un seul de ses groupes ne peut plus être lu.
    let mut c = Console::ouvrir();
    for (masque, partielle) in [(false, false), (true, true)] {
        if masque {
            masquer(&archive("Admins du domaine"), "memberOf");
        }
        c.fiche(&application("GG Relais"));
        c.voir(json!({"op":"nestedGroups","key":"groups"}));
        let page = c.bloc("Groupes imbriqués", 1500);
        assert_eq!(page.contains("Lecture partielle."), partielle, "{page}");
    }
}

#[test]
fn un_ajout_concurrent_n_est_pas_annonce_comme_incertain() {
    let mut c = Console::ouvrir();
    let (groupe, sacha) = (application("GG Vide"), technique("Sacha Démo"));
    c.fiche(&groupe);
    c.voir(json!({"op":"groupLookup","targetKind":"user","lookup":"sacha.demo"}));
    let (g, s) = (groupe.clone(), sacha.clone());
    annuaire::avec(|a| {
        a.pannes
            .push_back(Panne::Avant(Box::new(move |a| a.membre(&g, &s, true))))
    });
    let r = c.confirmer("groupAdd").unwrap();
    assert_eq!(r["verified"], false);
    assert!(!crate::string(&r["message"]).contains("incertain"));
    assert_eq!(constat(&groupe, "member").iter().filter(|m| **m == sacha).count(), 1);
    assert_eq!(ecritures().len(), 1, "aucune relance");
}

#[test]
fn des_parents_illisibles_ne_valent_pas_absence_d_imbrication() {
    // GG Accueil a un parent ordinaire. GG Relais remonte à un groupe privilégié.
    for (nom, compte, masque) in [
        ("GG Accueil", "sacha.demo", false),
        ("GG Accueil", "sacha.demo", true),
        ("GG Relais", "camille.exemple", false),
        ("GG Relais", "camille.exemple", true),
    ] {
        let groupe = application(nom);
        let mut c = Console::ouvrir();
        if masque {
            masquer(&groupe, "memberOf");
        }
        let avant = photographie();
        c.fiche(&groupe);
        c.voir(json!({"op":"groupLookup","targetKind":"user","lookup":compte}));
        let r = c.confirmer("groupAdd").unwrap();
        assert_eq!(r["verified"], false, "{nom} {masque} : {r}");
        c.fiche(&groupe);
        let form = json!({"op":"prepareDirectoryEdit","field":"description","value":"Essai"});
        let erreur = c.geste(form).unwrap_err();
        if masque {
            let message = crate::string(&r["message"]);
            assert!(message.contains("Groupes parents non accessibles"), "{message}");
            assert!(erreur.contains("Groupes parents non accessibles"), "{erreur}");
        }
        assert_eq!(photographie(), avant, "{nom} {masque}");
        assert!(ecritures().is_empty(), "{nom} {masque}");
    }
}

#[test]
fn un_retrait_incertain_n_est_pas_confirme_par_une_liste_indeterminee() {
    let (groupe, camille) = (application("GG Vide"), accueil("Camille Exemple"));
    let lier = || annuaire::avec(|a| a.membre(&groupe, &camille, true));
    for doute in [false, true] {
        let mut c = Console::ouvrir();
        lier();
        c.fiche(&groupe);
        c.voir(json!({"op":"groupLookup","targetKind":"user","lookup":"camille.exemple"}));
        annuaire::avec(|a| a.pannes.push_back(Panne::ReponsePerdue(81)));
        assert_eq!(c.confirmer("groupRemove").unwrap()["verified"], false);
        if doute {
            // Un collègue remet le lien, puis le droit de lire la liste se brouille.
            lier();
            voiler(&groupe, "group", "member");
        }
        c.voir(json!({"op":"records"}));
        let r = c.voir(json!({"op":"checkRecord","key":"0"}));
        let message = crate::string(&r["message"]);
        assert_eq!(message.contains("État attendu observé"), !doute, "{message}");
        assert_eq!(message.contains("non vérifiable, reçu inchangé"), doute, "{message}");
    }
}

#[test]
fn un_droit_indetermine_reste_annonce_hors_de_la_fiche() {
    let (sacha, camille) = (technique("Sacha Démo"), accueil("Camille Exemple"));
    let mut c = Console::ouvrir();
    for dn in [&sacha, &camille] {
        voiler(dn, "user", "memberOf");
    }
    c.fiche(&sacha);
    assert!(c.texte().contains("n’a pas pu être établi"));
    c.voir(json!({"op":"compareA"}));
    c.fiche(&camille);
    c.voir(json!({"op":"compareB"}));
    let page = c.texte();
    assert!(!page.contains("Aucun écart entre les groupes directs"), "{page}");
    assert!(page.contains("Groupes partiels ou indisponibles pour A et B"));
    // Mémorisé puis rappelé, le relevé reste incertain.
    c.fiche(&camille);
    c.voir(json!({"op":"saveCard"}));
    c.voir(json!({"op":"records"}));
    assert!(c.texte().contains("Groupes visibles · 0 · relevé incomplet"));
    // Un premier ajout reste permis. La relecture ne crie pas à la contradiction.
    c.fiche(&camille);
    c.voir(json!({"op":"groupLookup","lookup":"GG Vide"}));
    let r = c.confirmer("groupAdd").unwrap();
    assert_eq!(r["verified"], true, "{}", r["message"]);
    assert_eq!(ecritures().len(), 1);
}

#[test]
fn un_lien_vu_au_droit_indetermine_n_est_pas_declare_incoherent() {
    // Dominique est réellement membre et sa fiche le montre. Seule la liste
    // du groupe échappe au technicien, sans que la console puisse le prouver.
    let (groupe, dominique) = (application("GG Accueil"), accueil("Dominique Essai"));
    let mut c = Console::ouvrir();
    voiler(&groupe, "group", "member");
    let par_nom = json!({"op":"groupLookup","lookup":"GG Accueil"});
    let par_ligne = json!({"op":"manageRelation","key":"0"});
    let membre = |compte| json!({"op":"groupLookup","targetKind":"user","lookup":compte});
    for (fiche, geste) in [
        (&dominique, par_nom),
        (&dominique, par_ligne),
        (&groupe, membre("dominique.essai")),
    ] {
        c.fiche(fiche);
        let erreur = c.geste(geste).unwrap_err();
        assert!(!erreur.contains("incohérente"), "{erreur}");
        assert!(erreur.contains("n’a pas pu être établi"), "{erreur}");
    }
    // Un premier ajout reste proposé, sans affirmer l’absence du lien.
    c.voir(membre("sacha.demo"));
    assert!(c.texte().contains("Aucune appartenance directe visible"));
    assert!(ecritures().is_empty());
}

#[test]
fn une_comparaison_ne_relit_aucun_droit_sans_groupe_principal() {
    // Morgan, puis Alex dont le groupe principal est lisible dans le périmètre.
    for (compte, principal, attendues) in [
        // Hors périmètre, le résultat reste indéterminé quoi qu’on prouve.
        // Sacha : fiche, recherche du principal, deux groupes.
        ("Morgan Relais", false, 4 + 6),
        ("Alex Principal", true, 4 + 3 + 1 + 2 * 2),
    ] {
        let mut c = Console::ouvrir();
        c.fiche(&technique("Sacha Démo"));
        c.voir(json!({"op":"compareA"}));
        c.fiche(&technique(compte));
        c.voir(json!({"op":"compareB"}));
        let avant = annuaire::avec(|a| a.recherches);
        c.voir(json!({"op":"compareNested"}));
        let page = c.bloc("Groupes directs, principaux et indirects", 900);
        let lectures = annuaire::avec(|a| a.recherches) - avant;
        assert_eq!(lectures, attendues, "{page}");
        let completes = page.matches("Lecture dans le périmètre").count();
        assert_eq!(completes, usize::from(principal), "{page}");
        let partielles = page.matches("Lecture partielle").count();
        assert_eq!(partielles, 2 - usize::from(principal), "{page}");
    }
}
