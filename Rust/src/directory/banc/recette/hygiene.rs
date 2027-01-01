//! Hygiène et comptes à revoir. La lecture de revue passe par le vrai lecteur,
//! ses preuves de droits et ses groupes imbriqués.
use super::*;

fn poser(dn: &str, cle: &str, valeurs: &[&str]) {
    annuaire::avec(|a| {
        a.poser(dn, cle, valeurs);
        a.ecritures.clear();
    });
}
fn essais(nom: &str) -> String {
    sous(&format!("CN={nom},OU=Essais"))
}
fn revoir(c: &mut Console, vue: &str) -> String {
    c.voir(json!({"op":"adHygiene"}));
    c.voir(json!({"op":"adAccountReview","key":vue}));
    c.texte()
}

#[test]
fn les_comptes_a_privileges_se_lisent_avec_leur_preuve() {
    let (alex, dominique, sacha, morgan) = (technique("Alex Principal"), accueil("Dominique Essai"), technique("Sacha Démo"), technique("Morgan Relais"));
    let mut c = Console::ouvrir();
    poser(&alex, "servicePrincipalName", &["HTTP/relais.wxdemo.local"]);
    poser(&dominique, "userAccountControl", &[&(512 | 0x80 | 0x8_0000).to_string()]);
    // Compte désactivé, resté dans un groupe connu par son identifiant.
    annuaire::avec(|a| {
        a.membre(&archive("Pilotage du domaine"), &essais("Voisin Témoin"), true);
        a.ecritures.clear();
    });
    let texte = revoir(&mut c, "privileged");
    for attendu in [
        "Groupe à privilèges reconnu par SID · Pilotage du domaine, par GG Relais",
        "Protection actuelle ou passée (adminCount = 1) · GG Ancien pilotage, par GG Relais",
        "Nom usuel à vérifier · Admins du domaine, par GG Relais",
        "Délégation Kerberos vers tous les services",
        "Mot de passe stocké de façon réversible",
        "Compte désactivé, toujours membre",
        "Groupe principal inhabituel",
    ] {
        assert!(texte.contains(attendu), "{attendu} : {texte}");
    }
    // Camille dépend d’un groupe hors du périmètre : aucun constat, aucune absence.
    assert!(!texte.contains("Camille Exemple") && !texte.contains("Sacha Démo"), "{texte}");
    assert!(texte.contains("non vérifiable") && ecritures().is_empty());
    // Le responsable absent n’est retenu que prouvé.
    c.voir(json!({"op":"adHygiene","key":"manager"}));
    let texte = c.texte();
    assert!(texte.contains("Sacha Démo") && !texte.contains("Camille Exemple"), "{texte}");
    masquer(&sacha, "manager");
    let texte = revoir(&mut c, "manager");
    assert!(!texte.contains("Sacha Démo") && texte.contains("Morgan Relais"), "{texte}");
    // Une ligne ouvre la fiche relue, avec ses propres actions.
    let cle = format!("user:{}", par_identite(&morgan).trim_start_matches("<GUID=").trim_end_matches('>'));
    c.voir(json!({"op":"openObject","key":cle}));
    assert!(c.texte().contains("Morgan Relais") && ecritures().is_empty());
}

#[test]
fn un_compte_de_service_illisible_reste_inconnu() {
    let mut c = Console::ouvrir();
    let (actif, alex) = (essais("Unité pleine").replace("CN=Unité pleine", "CN=Jetable Actif,OU=Unité pleine"), technique("Alex Principal"));
    poser(&actif, "displayName", &["svc-copie"]);
    poser(&actif, "sAMAccountName", &["svc-copie"]);
    poser(&alex, "servicePrincipalName", &["HTTP/relais.wxdemo.local"]);
    let texte = revoir(&mut c, "service");
    assert!(texte.contains("Probable · nom principal de service enregistré") && texte.contains("À vérifier · seul le nom évoque un service"), "{texte}");
    masquer(&actif, "servicePrincipalName");
    let texte = revoir(&mut c, "service");
    assert!(texte.contains("Inconnu · nom principal de service non lu") && !texte.contains("À vérifier · seul"), "{texte}");
}

#[test]
fn la_revue_se_coupe_et_un_groupe_cache_empeche_de_conclure() {
    let mut c = Console::ouvrir();
    // Le bouton de la liste porte le nombre de comptes non vérifiables.
    let inconnus = |texte: &str| {
        let nombre = |suite: &str| suite.split_whitespace().next()?.parse::<usize>().ok();
        texte.split("Comptes à privilèges").skip(1).find_map(nombre).expect("nombre")
    };
    let avant = inconnus(&revoir(&mut c, "privileged"));
    masquer(&application("GG Relais"), "memberOf");
    let texte = revoir(&mut c, "privileged");
    assert!(!texte.contains("Pilotage du domaine") && !texte.contains("Morgan Relais"), "{texte}");
    assert_eq!(inconnus(&texte), avant + 1, "{texte}");
    c.couper(&["adAccountReview"]);
    assert!(c.geste(json!({"op":"adAccountReview"})).unwrap_err().contains("désactivée"));
    c.voir(json!({"op":"adHygiene"}));
    c.couper(&["adHygiene"]);
    for op in ["adHygiene", "adAccountReview"] {
        assert!(c.geste(json!({ "op": op })).unwrap_err().contains("désactivée"), "{op}");
    }
    c.couper(&["adProbes"]);
    assert!(c.geste(json!({"op":"adHygieneProbe","key":"3"})).unwrap_err().contains("désactivée"));
    c.couper(&["adIndex"]);
    assert!(c.geste(json!({"op":"adHygiene","key":"de:copy"})).unwrap_err().contains("désactivée"));
}
