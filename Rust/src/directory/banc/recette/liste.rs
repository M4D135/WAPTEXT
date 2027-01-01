//! Liste collée : chaque ligne a sa réponse, seuls les objets uniques se cochent.
//! Une sélection gardée ne revient qu’après relecture de chaque GUID.
use super::*;

fn id(dn: &str) -> String {
    par_identite(dn).trim_start_matches("<GUID=").trim_end_matches('>').to_owned()
}
fn coller(c: &mut Console, attendu: &str, lignes: &[(&str, &str)]) -> Value {
    let lignes: Vec<_> = lignes.iter().enumerate().map(|(i, (k, v))| json!([i + 1, k, v])).collect();
    c.voir(json!({"op":"adListRead","expected":attendu,"lines":json!(lignes).to_string()}))
}

#[test]
fn chaque_ligne_a_sa_reponse_et_seuls_les_uniques_se_cochent() {
    let (camille, sacha) = (accueil("Camille Exemple"), technique("Sacha Démo"));
    let mut c = Console::ouvrir();
    annuaire::avec(|a| {
        a.poser(&accueil("Dominique Essai"), "displayName", &["Homonyme Essai"]);
        a.poser(&technique("Morgan Relais"), "displayName", &["Homonyme Essai"]);
    });
    let avant = photographie();
    let guid = id(&technique("Alex Principal"));
    coller(&mut c, "user", &[
        ("text", "camille.exemple"),
        ("account", "WXDEMO\\Sacha.Demo"),
        ("text", "Exemple, Camille"),
        ("text", "Homonyme Essai"),
        ("text", "personne.inconnue"),
        ("text", "GG Vide"),
        ("account", "AUTRE\\camille.exemple"),
        ("guid", &format!("{{{}}}", guid.to_uppercase())),
        ("guid", "11111111-1111-4111-8111-111111111111"),
        ("", "***"),
        ("dn", &sacha),
    ]);
    let lignes = c.lignes("ad-listed");
    for (i, attendu) in ["Trouvé Camille Exemple", "Trouvé Sacha Démo", "En double, même objet que la ligne 1", "2 réponses, à préciser", "Absent", "Type inattendu GG Vide",
        "Autre domaine ou hors du périmètre géré", "Trouvé Alex Principal", "Absent", "Non reconnu", "En double, même objet que la ligne 2"].iter().enumerate() {
        assert!(lignes[i].contains(attendu), "{attendu} : {}", lignes[i]);
    }
    let page = c.texte();
    assert!(page.contains("Liste collée · 3 sélectionnés · 2 absents · 2 en double · 1 à préciser · 1 d’un autre type · 2 hors recherche"), "{page}");
    assert!(page.contains("3 / 100 sélectionnés") && page.contains("Objets d’une liste"), "{page}");
    // Relire garde les objets et leurs coches. Un objet disparu s’annonce.
    c.voir(json!({"op":"refresh"}));
    assert!(c.texte().contains("3 / 100 sélectionnés"));
    // Sans aucun trouvé, la sélection en cours ne bouge pas.
    let r = coller(&mut c, "computer", &[("text", "camille.exemple")]);
    assert!(r["message"].as_str().unwrap().contains("inchangée") && c.texte().contains("3 / 100 sélectionnés"));
    assert_eq!(photographie(), avant);
    assert!(constat(&camille, "memberOf").len() == 2);
}

#[test]
fn une_selection_gardee_se_verifie_guid_par_guid() {
    let mut c = Console::ouvrir();
    coller(&mut c, "all", &[("text", "camille.exemple"), ("text", "jetable.inactif"), ("text", "sacha.demo")]);
    assert!(c.geste(json!({"op":"adListSave","name":"  "})).is_err());
    c.voir(json!({"op":"adListSave","name":" Revue  du mois "}));
    assert!(c.geste(json!({"op":"adListSave","name":"revue du MOIS"})).unwrap_err().contains("déjà pris"));
    c.voir(json!({"op":"adUnpick"}));
    // Un compte recréé sous le même nom n’est pas l’ancien.
    annuaire::avec(|a| {
        let parti = a.trouver(&sous("CN=Jetable Inactif,OU=Essais")).unwrap();
        a.effacer(parti);
        a.poser(&technique("Sacha Démo"), "sAMAccountName", &["sacha.nouveau"]);
    });
    c.voir(json!({"op":"adListRecall","key":"Revue du mois"}));
    let lignes = c.lignes("ad-listed");
    assert!(lignes[0].contains("Trouvé") && lignes[1].contains("Absent, ce GUID n’existe plus") && lignes[2].contains("renommé depuis"), "{lignes:?}");
    assert!(c.texte().contains("2 / 100 sélectionnés"), "{}", c.texte());
    c.voir(json!({"op":"adListForget","key":"Revue du mois"}));
    assert!(c.geste(json!({"op":"adListRecall","key":"Revue du mois"})).is_err());
    assert!(ecritures().is_empty());
}

#[test]
fn les_bornes_et_les_reglages_tiennent() {
    let mut c = Console::ouvrir();
    let lignes: Vec<_> = (0..201).map(|i| json!([i, "text", format!("x{i}")])).collect();
    assert!(c.geste(json!({"op":"adListRead","expected":"all","lines":json!(lignes).to_string()})).unwrap_err().contains("200 lignes au plus"));
    assert!(c.geste(json!({"op":"adListRead","expected":"tout","lines":"[]"})).is_err());
    c.couper(&["adPaste"]);
    assert!(c.geste(json!({"op":"adListRead","expected":"all","lines":"[[1,\"text\",\"camille.exemple\"]]"})).is_err());
    c.couper(&["adDesk"]);
    assert!(c.geste(json!({"op":"adListBook"})).is_err());
}

#[test]
fn une_saisie_trop_longue_n_annule_pas_les_autres_lignes() {
    let mut c = Console::ouvrir();
    let long = "x".repeat(150);
    let inverse = format!("{} Recherche", "y".repeat(62));
    coller(&mut c, "user", &[("text", &long), ("text", &inverse), ("text", "camille.exemple")]);
    let lignes = c.lignes("ad-listed");
    assert!(lignes[0].contains("128 caractères"), "{lignes:?}");
    assert!(lignes[1].contains("64 caractères"), "{lignes:?}");
    assert!(lignes[2].contains("Trouvé Camille Exemple"), "{lignes:?}");
    assert!(c.texte().contains("1 sélectionné · 2 hors recherche"), "{}", c.texte());
    assert!(ecritures().is_empty());
}
