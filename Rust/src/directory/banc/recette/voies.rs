//! Lectures en tâche de fond. Une lecture retenue joue le contrôleur de domaine
//! lent, pendant que l’opérateur continue de travailler.
use super::*;

#[test]
fn une_ecriture_demandee_pendant_une_lecture_attend_puis_vise_sa_fiche() {
    let mut c = Console::ouvrir();
    let camille = accueil("Camille Exemple");
    c.fiche(&camille);
    c.voir(json!({"op":"prepareDirectoryEdit","field":"info","value":"Badge neuf"}));
    ecritures();
    c.retenir();
    let lecture = c.envoyer(Console::studio(json!({"op":"open"})));
    let ecriture = c.envoyer(Console::studio(json!({"op":"directoryEdit"})));
    let recus = c.relever();
    assert_eq!(recus.len(), 1, "{recus:?}");
    assert_eq!((&recus[0]["rid"], &recus[0]["data"]["waiting"]), (&json!(ecriture), &json!(true)));
    c.reprendre();
    let recus = c.relever();
    let rangs = recus.iter().map(|r| r["rid"].as_u64().unwrap()).collect::<Vec<_>>();
    assert_eq!(rangs, [lecture, ecriture], "{recus:?}");
    // La question porte sur l’aperçu préparé avant la lecture. Rien n’est parti.
    assert_eq!((&recus[0]["ok"], &recus[1]["action"]), (&json!(true), &json!("Confirmation")));
    assert!(ecritures().is_empty());
    let question = recus[1]["data"].clone();
    let saisie = crate::string(&question["challenge"]).to_owned();
    assert_eq!(c.repondre(&question, true, &saisie).unwrap()["verified"], true);
    assert_eq!(constat(&camille, "info"), ["Badge neuf"]);
    assert_eq!(ecritures().len(), 1);
}

/// La décision native manque à une lecture. Même une commande d’écriture oubliée
/// dans la liste des voies, avec un aperçu prêt, ne modifie rien dans l’annuaire.
#[test]
fn aucune_ecriture_ne_passe_par_une_lecture_en_tache_de_fond() {
    let camille = accueil("Camille Exemple");
    for op in crate::voies::CONFIRMATIONS {
        let mut c = Console::ouvrir();
        c.fiche(&camille);
        c.voir(json!({"op":"prepareDirectoryEdit","field":"info","value":"Badge neuf"}));
        ecritures();
        let avant = photographie();
        // Le refus arrive en erreur, ou écrit dans la fiche. Jamais en réussite.
        let r = c.forcer(json!({"op":op}));
        assert!(r["ok"] == false || r["data"]["verified"] == false, "{op} : {r}");
        assert_eq!(photographie(), avant, "{op}");
        assert!(ecritures().is_empty(), "{op}");
    }
    // Le même aperçu part bien par le chemin normal, avec sa confirmation.
    let mut c = Console::ouvrir();
    c.fiche(&camille);
    c.voir(json!({"op":"prepareDirectoryEdit","field":"info","value":"Badge neuf"}));
    assert_eq!(c.confirmer("directoryEdit").unwrap()["verified"], true);
    assert_eq!(constat(&camille, "info"), ["Badge neuf"]);
}
