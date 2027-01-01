//! Arrivée d’une personne : homonyme, modèle incomplet, compte désactivé, groupes un par un.
use super::*;

const NOM: &str = "Zoé Arrivante";
fn unite() -> String {
    sous("OU=Accueil,OU=Utilisateurs")
}
fn saisie(modele: &str) -> Value {
    json!({"op":"prepareAccountCreate","given":"Zoé","surname":"Arrivante","name":"","account":"zoe.arrivante","model":modele})
}
fn choix(c: &Console, champ: &str) -> String {
    let (avant, _) = c.page.split_once(&format!(": {champ}\"")).expect("champ copié");
    avant.rsplit_once("data-key=\"").unwrap().1.split_once('"').unwrap().0.to_owned()
}

#[test]
fn un_compte_naît_desactive_avec_les_seules_valeurs_montrees() {
    let mut c = Console::ouvrir();
    c.brancher(&unite());
    c.voir(saisie("camille.exemple"));
    let page = c.texte();
    // Le modèle n’a ni bureau ni adresse : la ligne le dit au lieu de disparaître.
    for attendu in ["Aucun homonyme visible", "Fonction Accueil Copiée", "Bureau – Vide ou non lisible, rien n’est copié",
        "Responsable Sacha Démo Copiée", "2 groupes du modèle à ajouter ensuite"] {
        assert!(page.contains(attendu), "{attendu} : {page}");
    }
    assert!(ecritures().is_empty());
    let service = choix(&c, "Service");
    c.voir(json!({"op":"arrivalField","key":service}));
    // Refuser la confirmation ne crée rien.
    let question = c.demander(json!({"op":"accountCreate"})).unwrap();
    assert!(question.to_string().contains("Créer le compte désactivé « Zoé Arrivante »"), "{question}");
    assert_eq!(question["challenge"], "zoe.arrivante");
    let _ = c.repondre(&question, false, "");
    let question = c.demander(json!({"op":"accountCreate"})).unwrap();
    assert!(c.repondre(&question, true, "autre.compte").is_err());
    assert!(ecritures().is_empty());
    let r = c.confirmer("accountCreate").unwrap();
    assert_eq!(r["verified"], true, "{}", r["message"]);
    let dn = accueil(NOM);
    for (attribut, valeur) in [("userAccountControl", "514"), ("sAMAccountName", "zoe.arrivante"), ("userPrincipalName", "zoe.arrivante@wxdemo.local"),
        ("givenName", "Zoé"), ("sn", "Arrivante"), ("displayName", NOM), ("title", "Accueil")] {
        assert_eq!(constat(&dn, attribut), [valeur], "{attribut}");
    }
    for absent in ["department", "memberOf", "employeeID", "info"] {
        assert!(constat(&dn, absent).is_empty(), "{absent}");
    }
    assert_eq!(ecritures().len(), 1);
    // La saisie du mot de passe s’ouvre pour ce compte désactivé, après confirmation.
    let question = c.demander(json!({"op":"passwordReset"})).unwrap();
    assert!(question.to_string().contains("Le compte est désactivé et le restera"), "{question}");
    let _ = c.repondre(&question, false, "");
    // Un autre compte désactivé garde son refus.
    c.fiche(&sous("CN=Jetable Inactif,OU=Essais"));
    assert!(c.demander(json!({"op":"passwordReset"})).is_err());
}

#[test]
fn les_groupes_du_modele_s_ajoutent_un_par_un_et_un_refus_se_voit() {
    let mut c = Console::ouvrir();
    c.brancher(&unite());
    c.voir(saisie("sacha.demo"));
    assert_eq!(c.confirmer("accountCreate").unwrap()["verified"], true);
    c.voir(json!({"op":"arrivalGroups"}));
    let dn = accueil(NOM);
    assert!(constat(&dn, "memberOf").is_empty());
    let mut sorts = Vec::new();
    for tour in 0..2 {
        c.voir(json!({"op":"adLinkReview"}));
        if tour == 1 {
            // Le droit disparaît entre la relecture et l’envoi.
            let reste = if c.bloc("Lien 2", 300).contains("GG Mobile") { application("GG Mobile") } else { application("GG Équipe") };
            refuser(&reste, |qui| crate::directory::banc::droits::Regle::refuse(qui, crate::directory::banc::droits::ECRIRE));
        }
        let r = c.confirmer("groupAdd").unwrap();
        assert!(tour == 1 || r["verified"] == true, "{}", r["message"]);
        sorts.push(r["verified"] == true);
    }
    assert_eq!(sorts, [true, false]);
    assert_eq!(constat(&dn, "memberOf").len(), 1);
    c.voir(json!({"op":"adLinkClose"}));
    let page = c.texte();
    assert!(page.contains("· Vérifié") && page.contains("· Refusé") && page.contains("Reprendre un par un"), "{page}");
    // Le compte reste désactivé d’un bout à l’autre.
    assert_eq!(constat(&dn, "userAccountControl"), ["514"]);
}

#[test]
fn un_groupe_imbrique_est_refuse_a_la_relecture_avant_toute_confirmation() {
    let mut c = Console::ouvrir();
    c.brancher(&unite());
    c.voir(saisie("camille.exemple"));
    assert_eq!(c.confirmer("accountCreate").unwrap()["verified"], true);
    c.voir(json!({"op":"arrivalGroups"}));
    let mut refus = 0;
    for _ in 0..2 {
        match c.geste(json!({"op":"adLinkReview"})) {
            Ok(_) => assert_eq!(c.confirmer("groupAdd").unwrap()["verified"], true),
            Err(raison) => {
                assert!(raison.contains("appartient lui-même"), "{raison}");
                refus += 1;
                c.voir(json!({"op":"adLinkSkip"}));
            }
        }
    }
    assert_eq!(refus, 1);
    assert_eq!(constat(&accueil(NOM), "memberOf"), [application("GG Mobile")]);
}

#[test]
fn un_homonyme_remplace_a_nombre_constant_arrete_la_creation() {
    let mut c = Console::ouvrir();
    let branche = sous("OU=Technique,OU=Utilisateurs");
    let ancien = ajouter(&branche, NOM, "user", "zoe.a");
    c.brancher(&unite());
    c.voir(saisie(""));
    let question = c.demander(json!({"op":"accountCreate"})).unwrap();
    // Même nom, même emplacement et même identifiant saisi. Le GUID, lui, a changé.
    annuaire::avec(|a| {
        let id = a.trouver(&ancien).unwrap();
        a.effacer(id);
        ajouter_dans(a, &branche, NOM, "user", "zoe.a");
    });
    let r = c.repondre(&question, true, "zoe.arrivante").unwrap();
    assert!(r["verified"] == false && r["message"].as_str().unwrap_or_default().contains("homonymes ont changé"), "{r}");
    assert!(ecritures().is_empty());
}

#[test]
fn un_homonyme_se_montre_et_un_nouveau_arrete_la_creation() {
    let mut c = Console::ouvrir();
    ajouter(&sous("OU=Technique,OU=Utilisateurs"), NOM, "user", "zoe.a");
    ajouter("OU=Hors périmètre,OU=Entreprise Test,DC=wxdemo,DC=local", NOM, "user", "zoe.cachee");
    c.brancher(&unite());
    c.voir(saisie(""));
    let page = c.texte();
    assert!(page.contains("2 personnes portent déjà ce nom") && page.contains("zoe.a "), "{page}");
    assert!(page.contains("Un compte hors du périmètre géré") && !page.contains("zoe.cachee"), "{page}");
    ajouter(&sous("OU=Essais"), NOM, "user", "zoe.b");
    let r = c.confirmer("accountCreate").unwrap();
    assert!(r["verified"] == false && r["message"].as_str().unwrap().contains("homonymes ont changé"), "{r}");
    assert!(ecritures().is_empty());
    // La saisie revient dans le formulaire.
    assert!(c.page.contains(r#"name="account" maxlength="20" autocomplete="off" value="zoe.arrivante""#));
}

#[test]
fn identifiant_pris_modele_inconnu_et_apercu_perime_ne_creent_rien() {
    let mut c = Console::ouvrir();
    let avant = photographie();
    c.brancher(&unite());
    let mut pris = saisie("");
    pris["account"] = json!("tech.session");
    // Pris hors du périmètre géré : l’identifiant est unique dans tout le domaine.
    assert!(c.geste(pris).unwrap_err().contains("Cet identifiant est déjà pris"));
    assert!(c.geste(saisie("inconnu")).unwrap_err().contains("Modèle introuvable"));
    c.voir(saisie(""));
    c.patienter(Duration::from_secs(121));
    assert!(c.demander(json!({"op":"accountCreate"})).is_err());
    // Un aperçu ne suit pas une navigation.
    c.brancher(&unite());
    c.voir(saisie(""));
    c.brancher(&sous("OU=Essais"));
    assert!(c.demander(json!({"op":"accountCreate"})).is_err());
    c.couper(&["accountCreate"]);
    assert!(c.geste(saisie("")).unwrap_err().contains("désactivée"));
    assert_eq!(photographie(), avant);
}

#[test]
fn un_compte_reactive_entre_temps_arrete_l_ajout_prepare() {
    let mut c = Console::ouvrir();
    c.brancher(&unite());
    c.voir(saisie("sacha.demo"));
    assert_eq!(c.confirmer("accountCreate").unwrap()["verified"], true);
    let dn = accueil(NOM);
    let etat = |v: &str| annuaire::avec(|a| a.poser(&dn, "userAccountControl", &[v]));
    c.voir(json!({"op":"arrivalGroups"}));
    // Réactivé avant la relecture : la relecture s’arrête.
    etat("512");
    assert!(c.geste(json!({"op":"adLinkReview"})).unwrap_err().contains("n’est plus désactivé"));
    etat("514");
    c.voir(json!({"op":"adLinkReview"}));
    // Réactivé après la relecture : l’envoi est refusé par la relecture native.
    etat("512");
    let r = c.confirmer("groupAdd").unwrap();
    assert!(r["verified"] == false && r["message"].as_str().unwrap().contains("état non confirmé"), "{r}");
    assert!(constat(&dn, "memberOf").is_empty());
}

#[test]
fn la_creation_sans_reponse_ne_repart_pas() {
    let mut c = Console::ouvrir();
    c.brancher(&unite());
    assert!(c.geste(saisie(r"AUTRE\camille.exemple")).is_err());
    c.voir(saisie(r"WXDEMO\Camille.Exemple"));
    assert!(c.texte().contains("Valeurs reprises de Camille Exemple"));
    annuaire::avec(|a| a.pannes.push_back(Panne::ReponsePerdue(81)));
    assert_eq!(c.confirmer("accountCreate").unwrap()["verified"], false);
    assert!(c.texte().contains("Ne relancez pas la création"));
    assert!(c.demander(json!({"op":"accountCreate"})).is_err());
    assert!(c.geste(saisie("")).is_err());
    assert!(c.geste(json!({"op":"arrivalGroups"})).is_err());
    assert_eq!(constat(&accueil(NOM), "userAccountControl"), ["514"]);
    assert_eq!(ecritures().len(), 1);
}

#[test]
fn une_arrivee_coupee_ou_un_compte_reactive_ne_prepare_pas_de_suite() {
    let mut c = Console::ouvrir();
    c.brancher(&unite());
    c.voir(saisie("sacha.demo"));
    c.couper(&["accountCreate"]);
    assert!(c.geste(json!({"op":"arrivalField","key":"0"})).unwrap_err().contains("désactivée"));
    c.couper(&[]);
    assert_eq!(c.confirmer("accountCreate").unwrap()["verified"], true);
    c.couper(&["accountCreate"]);
    for op in ["arrivalOpen", "arrivalGroups", "arrivalReport"] {
        assert!(c.geste(json!({"op":op})).unwrap_err().contains("désactivée"), "{op}");
    }
    assert!(c.demander(json!({"op":"passwordReset"})).unwrap_err().contains("désactivée"));
    c.couper(&[]);
    annuaire::avec(|a| a.poser(&accueil(NOM), "userAccountControl", &["512"]));
    assert!(c.geste(json!({"op":"arrivalGroups"})).unwrap_err().contains("désactivé"));
    assert!(c.geste(json!({"op":"adLinkReview"})).is_err());
    assert_eq!(ecritures().len(), 1);
}

#[test]
fn la_coupure_entre_la_question_et_l_accord_arrete_la_creation() {
    let mut c = Console::ouvrir();
    c.brancher(&unite());
    c.voir(saisie(""));
    let question = c.demander(json!({"op":"accountCreate"})).unwrap();
    c.couper(&["accountCreate"]);
    assert!(c.repondre(&question, true, "zoe.arrivante").unwrap_err().contains("désactivée"));
    c.couper(&[]);
    assert!(c.demander(json!({"op":"accountCreate"})).is_err());
    assert!(ecritures().is_empty());
}
