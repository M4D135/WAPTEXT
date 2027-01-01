//! Qui a modifié un compte ou un groupe. Les événements sont fictifs, leur
//! filtre, leur traduction et le choix du contrôleur sont ceux de la livraison.
use super::*;

fn ouvrir(dn: &str) -> Console {
    let mut c = Console::ouvrir();
    c.fiche(dn);
    c
}
fn lire(c: &mut Console, cle: &str) -> String {
    c.voir(json!({"op":"adChanges","key":cle}));
    c.bloc("Période des modifications", 3000)
}

#[test]
fn chaque_geste_se_lit_avec_son_auteur_et_son_controleur() {
    let camille = accueil("Camille Exemple");
    let metier = application("GG Métier");
    let mut c = ouvrir(&camille);
    let (moi, groupe) = (identifiant(&camille), identifiant(&metier));
    let vise = ("TargetSid", moi.as_str());
    for (n, id) in [4720, 4722, 4725, 4724, 4723, 4767].into_iter().enumerate() {
        auditer(0, id, 100 - n as i64 * 10, &[vise]);
    }
    auditer(0, 4781, 30, &[vise, ("OldTargetUserName", "c.exemple"), ("NewTargetUserName", "camille.exemple")]);
    let lien = [("TargetSid", groupe.as_str()), ("TargetUserName", "GG Métier"), ("MemberSid", moi.as_str())];
    auditer(1, 4728, 20, &lien);
    auditer(1, 4729, 10, &lien);
    // Un autre compte, puis un geste trop ancien pour la période.
    auditer(0, 4726, 5, &[("TargetSid", &identifiant(&technique("Sacha Démo")))]);
    auditer(0, 4738, 60 * 24 * 9, &[vise]);
    let bloc = lire(&mut c, "7");
    assert!(bloc.contains("1 contrôleur lu sur 3"), "{bloc}");
    for geste in [
        "Compte créé", "Compte activé", "Compte désactivé", "Mot de passe réinitialisé",
        "Mot de passe changé par la personne", "Compte déverrouillé", "c.exemple → camille.exemple",
    ] {
        assert!(bloc.contains(geste), "{geste} : {bloc}");
    }
    let lignes = c.lignes("ad-modifications");
    assert!(lignes.len() == 7 && lignes.iter().all(|l| l.contains(" WXDEMO\\tech.delegue ") && l.ends_with(" srv-demo1")), "{lignes:?}");
    assert!(!bloc.contains("Compte supprimé") && !bloc.contains("Compte modifié") && !bloc.contains("GG Métier"), "{bloc}");
    let bloc = lire(&mut c, "7/1");
    assert!(bloc.contains("2 contrôleurs lus sur 3") && bloc.contains("srv-demo3.wxdemo.local · Non lu"), "{bloc}");
    let lignes = c.lignes("ad-modifications");
    for geste in ["Ajouté au groupe WXDEMO", "Retiré du groupe WXDEMO"] {
        assert!(lignes.iter().any(|l| l.contains(geste) && l.contains("GG Métier")), "{geste} : {lignes:?}");
    }
    assert!(ecritures().is_empty());
    assert!(lire(&mut c, "30").contains("Compte modifié"));
    // Le même lien se lit depuis le groupe, avec son membre.
    c.fiche(&metier);
    let lien = [("TargetSid", groupe.as_str()), ("MemberSid", moi.as_str()), ("MemberName", camille.as_str())];
    auditer(0, 4732, 2, &lien);
    lire(&mut c, "1");
    let lignes = c.lignes("ad-modifications");
    assert!(lignes.iter().any(|l| l.contains("Membre ajouté WXDEMO") && l.contains("Camille Exemple")), "{lignes:?}");
}

#[test]
fn un_refus_ou_un_journal_efface_ne_vaut_jamais_une_absence() {
    let camille = accueil("Camille Exemple");
    let mut c = ouvrir(&camille);
    let moi = identifiant(&camille);
    auditer(1, 4725, 60, &[("TargetSid", &moi)]);
    auditer(1, 4722, 60 * 40, &[("TargetSid", &moi)]);
    annuaire::avec(|a| {
        a.controleurs[0].journal = None;
        a.controleurs[1].debut = Some(crate::clock::utc() - time::Duration::hours(30));
        a.controleurs[2].debut = None;
    });
    let bloc = lire(&mut c, "7");
    assert!(bloc.contains("0 contrôleur lu sur 3") && bloc.contains("Accès refusé au journal Sécurité"), "{bloc}");
    assert!(!bloc.contains("Aucune modification"), "{bloc}");
    let bloc = lire(&mut c, "7/1");
    assert!(bloc.contains("1 contrôleur lu sur 3") && bloc.contains("Accès refusé"), "{bloc}");
    assert!(bloc.contains("Ce qui précède a été effacé.") && bloc.contains("Compte désactivé"), "{bloc}");
    assert!(!bloc.contains("Compte activé"), "{bloc}");
    let bloc = lire(&mut c, "7/2");
    assert!(bloc.contains("Aucune modification lue. Début du journal non lu."), "{bloc}");
    // Fermer la fiche oublie la lecture.
    c.relire(&camille);
    assert!(!c.texte().contains("Compte désactivé") && !c.texte().contains("contrôleurs lus"));
    // Un contrôleur qui ne répond pas se dit, les autres restent lisibles.
    annuaire::avec(|a| {
        a.controleurs[0].journal = Some(vec![]);
        a.controleurs[2].joignable = false;
    });
    lire(&mut c, "1");
    assert!(lire(&mut c, "1/2").contains("Lecture impossible. Journal Sécurité du contrôleur indisponible."));
    // L’interrupteur ferme aussi l’appel direct.
    c.couper(&["adChanges"]);
    let refus = c.geste(json!({"op":"adChanges","key":"1"})).unwrap_err();
    assert!(refus.contains("désactivée"), "{refus}");
}

#[test]
fn un_long_journal_annonce_sa_limite() {
    let camille = accueil("Camille Exemple");
    let mut c = ouvrir(&camille);
    let moi = identifiant(&camille);
    for n in 0..201 {
        auditer(0, 4724, n + 1, &[("TargetSid", &moi)]);
    }
    let bloc = lire(&mut c, "1");
    assert!(bloc.contains("200 modifications lues Seules les plus récentes sont lues."), "{bloc}");
    assert_eq!(c.lignes("ad-modifications").len(), 200);
}
