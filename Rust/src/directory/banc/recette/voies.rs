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

/// Masquer l’écran ou passer en lecture seule annule aussi l’aperçu qu’une lecture
/// détient à ce moment-là.
#[test]
fn proteger_la_fenetre_annule_l_apercu_prete_a_une_lecture() {
    for demande in [json!({"action":"Mask"}), json!({"action":"ReadOnly","on":true})] {
        let mut c = Console::ouvrir();
        c.fiche(&accueil("Camille Exemple"));
        c.voir(json!({"op":"prepareDirectoryEdit","field":"info","value":"Badge neuf"}));
        c.retenir();
        c.envoyer(Console::studio(json!({"op":"open"})));
        let protection = c.envoyer(demande);
        let recus = c.relever();
        // La réponse n’attend pas la fin de la lecture.
        assert_eq!(recus.len(), 1, "{recus:?}");
        assert_eq!(recus[0]["rid"], protection);
        assert_eq!(recus[0]["ok"], true, "{recus:?}");
        c.reprendre();
        let recus = c.relever();
        // La lecture montre encore cet aperçu. La page apprend qu’il ne vaut plus rien.
        assert_eq!(recus.len(), 2, "{recus:?}");
        assert_eq!(recus[1], json!({"action":"Mask","ok":true,"data":{"refresh":["Annuaire"]}}));
        c.dire(json!({"action":"ReadOnly","on":false}));
        ecritures();
        assert!(c.demander(json!({"op":"directoryEdit"})).is_err());
        assert!(ecritures().is_empty());
        // Sans aperçu à annuler, la lecture rend seulement son résultat.
        c.retenir();
        c.envoyer(Console::studio(json!({"op":"open"})));
        c.envoyer(json!({"action":"Mask"}));
        c.relever();
        c.reprendre();
        assert_eq!(c.relever().len(), 1);
    }
}
