//! Scénario 8 · Déplacement d’un groupe.
use super::*;

fn preparer(c: &mut Console, groupe: &str, vers: &str) -> Result<Value, String> {
    c.fiche(groupe);
    let n = c.choix("destination", vers).ok_or("destination absente")?;
    c.geste(json!({"op":"prepareGroupMove","destination":n}))
}

#[test]
fn un_membre_ajoute_apres_l_apercu_impose_une_fiche_fraiche() {
    let mut c = Console::ouvrir();
    let (groupe, archives) = (application("GG Mobile"), sous("OU=Archives,OU=Groupes"));
    let id = annuaire::avec(|a| a.trouver(&groupe)).unwrap();
    preparer(&mut c, &groupe, &archives).unwrap();
    annuaire::avec(|a| a.membre(&groupe, &technique("Morgan Relais"), true));
    let r = c.confirmer("groupMove").unwrap();
    assert_eq!(r["verified"], false);
    assert!(ecritures().is_empty());
    assert_eq!(constat(&groupe, "member").len(), 3);
    // Reprise sur une fiche relue.
    let membres = constat(&groupe, "member");
    preparer(&mut c, &groupe, &archives).unwrap();
    let r = c.confirmer("groupMove").unwrap();
    assert_eq!(r["verified"], true, "{}", r["message"]);
    let nouveau = archive("GG Mobile");
    assert_eq!(annuaire::avec(|a| a.trouver(&nouveau)), Some(id), "même GUID");
    assert_eq!(annuaire::avec(|a| a.trouver(&groupe)), None);
    assert_eq!(constat(&nouveau, "member"), membres);
    assert_eq!(ecritures().len(), 1);
}

#[test]
fn un_groupe_imbrique_ou_illisible_n_est_pas_deplace() {
    let archives = sous("OU=Archives,OU=Groupes");
    // GG Accueil appartient à GG Métier. Les listes de GG Mobile sont masquées.
    for (nom, masque) in [
        ("GG Accueil", None),
        ("GG Mobile", Some("member")),
        ("GG Mobile", Some("memberOf")),
    ] {
        let mut c = Console::ouvrir();
        c.fiche(&application("GG Vide"));
        let n = c.choix("destination", &archives).expect("groupe déplaçable");
        let groupe = application(nom);
        if let Some(attribut) = masque {
            masquer(&groupe, attribut);
        }
        let avant = photographie();
        c.relire(&groupe);
        assert!(c.choix("destination", &archives).is_none(), "{nom} {masque:?}");
        // La commande arrivée sans son formulaire reçoit le même refus.
        let erreur = c
            .geste(json!({"op":"prepareGroupMove","destination":n}))
            .unwrap_err();
        assert!(erreur.starts_with("Relisez la fiche"), "{nom} : {erreur}");
        assert_eq!(photographie(), avant);
        assert!(ecritures().is_empty());
    }
}

#[test]
fn une_lecture_retiree_apres_l_apercu_arrete_le_deplacement() {
    let archives = sous("OU=Archives,OU=Groupes");
    for attribut in ["member", "memberOf"] {
        let mut c = Console::ouvrir();
        let groupe = application("GG Mobile");
        preparer(&mut c, &groupe, &archives).unwrap();
        masquer(&groupe, attribut);
        let r = c.confirmer("groupMove").unwrap();
        assert_eq!(r["verified"], false);
        let message = crate::string(&r["message"]);
        assert!(message.ends_with("Aucun déplacement."), "{attribut} : {message}");
        assert!(annuaire::avec(|a| a.trouver(&groupe)).is_some());
        assert!(ecritures().is_empty());
    }
}

#[test]
fn un_nom_deja_pris_a_destination_arrete_le_deplacement() {
    let mut c = Console::ouvrir();
    let (groupe, archives) = (application("GG Mobile"), sous("OU=Archives,OU=Groupes"));
    preparer(&mut c, &groupe, &archives).unwrap();
    annuaire::avec(|a| {
        let parent = a.trouver(&archives).unwrap();
        a.creer(parent, "CN", "GG Mobile", "group");
    });
    let r = c.confirmer("groupMove").unwrap();
    assert_eq!(r["verified"], false);
    assert_eq!(constat(&groupe, "member").len(), 2);
    assert!(ecritures().iter().all(|e| e["code"] != 0));
}
