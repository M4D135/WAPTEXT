//! Défaire une modification vérifiée. L’inverse part du reçu, relit les objets, passe par
//! l’aperçu et la confirmation ordinaires, et se refuse dès que quelque chose a changé.
use super::{pannes::GESTES, *};
use crate::{coffre::Coffre, directory::undo};

const CHANGE: &str = "La fiche a changé depuis. L’inverse n’est plus sûr.";
const BOUTON: &str = r#"data-op="undoRecord""#;

/// Tout l’annuaire, sans les numéros de version qu’une écriture fait avancer.
fn etat() -> Value {
    let mut v = photographie();
    for f in v.as_object_mut().unwrap().values_mut() {
        f.as_object_mut().unwrap().remove("usn");
    }
    v
}
fn camille() -> String {
    accueil("Camille Exemple")
}
fn corriger(c: &mut Console, champ: &str, valeur: &str) {
    let mut form = json!({"op":"prepareDirectoryEdit","field":champ});
    form[if valeur.is_empty() { "clear" } else { "value" }] = json!(if valeur.is_empty() { "1" } else { valeur });
    c.fiche(&camille());
    c.voir(form);
    assert_eq!(c.confirmer("directoryEdit").unwrap()["verified"], true);
}
/// Ouvrir les reçus puis demander l’inverse du plus récent. Rend le message.
fn defaire(c: &mut Console) -> Result<String, String> {
    c.voir(json!({"op":"records"}));
    ecritures();
    let r = c.geste(json!({"op":"undoRecord","key":"0"}))?;
    assert!(ecritures().is_empty(), "préparer n’envoie rien");
    Ok(crate::string(&r["message"]).to_owned())
}
/// Changement fait ailleurs, après l’écriture vérifiée.
fn ailleurs(op: &str, dn: &str) {
    annuaire::avec(|a| match op {
        "accountDisable" => a.poser(dn, "userAccountControl", &["512"]),
        "accountEnable" => a.poser(dn, "userAccountControl", &["514"]),
        "accountExpiry" => a.poser(dn, "accountExpires", &["0"]),
        "directoryEdit" => a.poser(dn, "title", &["Direction"]),
        "groupAdd" => a.membre(dn, &camille(), false),
        "groupRemove" => a.membre(dn, &camille(), true),
        "userMove" => a.emmener(&technique("Camille Exemple"), &sous("OU=Annexe,OU=Postes")),
        "groupMove" => a.emmener(&archive("GG Mobile"), &sous("OU=Annexe,OU=Postes")),
        autre => panic!("{autre}"),
    });
}
/// Les gestes du banc qui ont un inverse, avec un champ ordinaire de la fiche en plus.
fn jouer(op: &str) -> (Console, String, Value) {
    let mut c = Console::ouvrir();
    let geste = GESTES.iter().find(|g| g.operation == op).unwrap();
    let dn = if op == "directoryEdit" { camille() } else { (geste.preparer)(&mut c) };
    let avant = etat();
    if op == "directoryEdit" {
        corriger(&mut c, "title", "Acheteuse");
    } else {
        assert_eq!(c.confirmer(op).unwrap()["verified"], true, "{op}");
    }
    assert_ne!(etat(), avant, "{op}");
    (c, dn, avant)
}
const REVERSIBLES: [&str; 8] = [
    "accountDisable", "accountEnable", "accountExpiry", "directoryEdit", "groupAdd", "groupRemove", "userMove",
    "groupMove",
];

#[test]
fn chaque_inverse_rend_l_annuaire_d_avant_en_un_seul_envoi() {
    for op in REVERSIBLES {
        let (mut c, _, mut avant) = jouer(op);
        c.voir(json!({"op":"records"}));
        let recus = c.page.matches(BOUTON).count();
        let message = defaire(&mut c).unwrap();
        assert!(message.starts_with("Action inverse prête"), "{op} : {message}");
        assert!(c.texte().contains("Action inverse du reçu du"), "{op}");
        let retour = undo::inverse(op).unwrap().unwrap();
        let geste = format!(r#"data-op="{retour}""#);
        assert!(c.page.matches(&geste).count() == 1 || op == "accountDisable", "{op}");
        // Le geste à confirmer suit le bandeau, avant la fiche. L’heure est celle de la liste.
        let bandeau = c.page.find("ad-undo\"").unwrap();
        let place = c.page[bandeau..].find(&geste).unwrap();
        assert!(place < c.page[bandeau..].find(r#"data-op="detail""#).unwrap(), "{op}");
        let titre = c.page[bandeau..].split("</strong>").next().unwrap();
        assert!(!titre.contains("UTC"), "{op} : {titre}");
        // Annuler laisse tout en place, puis la confirmation nominative part une seule fois.
        let question = c.demander(json!({"op":retour})).unwrap();
        assert!(c.repondre(&question, false, "").is_err());
        assert!(ecritures().is_empty(), "{op}");
        defaire(&mut c).unwrap();
        let question = c.demander(json!({"op":retour})).unwrap();
        assert!(!question["changes"].as_array().unwrap().is_empty(), "{op} : {question}");
        let saisie = crate::string(&question["challenge"]).to_owned();
        assert_eq!(c.repondre(&question, true, &saisie).unwrap()["verified"], true, "{op}");
        assert!(c.repondre(&question, true, &saisie).is_err(), "{op} : double clic");
        assert_eq!(ecritures().len(), 1, "{op}");
        // Sans échéance s’écrit 0, quelle qu’ait été l’ancienne écriture du même état.
        if op == "accountExpiry" {
            assert_eq!(constat(&camille(), "accountExpires"), ["0"]);
            annuaire::avec(|a| a.poser(&camille(), "accountExpires", &[&i64::MAX.to_string()]));
        }
        let apres = etat();
        for (dn, fiche) in avant.as_object_mut().unwrap() {
            assert_eq!(&apres[dn], fiche, "{op} : {dn}");
        }
        // Ce retour a son propre reçu. Il se défait à son tour.
        c.voir(json!({"op":"records"}));
        assert_eq!(c.page.matches(BOUTON).count(), recus + 1, "{op}");
    }
}

#[test]
fn un_etat_change_depuis_refuse_l_inverse() {
    for op in REVERSIBLES {
        let (mut c, dn, _) = jouer(op);
        ailleurs(op, &dn);
        let fige = etat();
        let refus = defaire(&mut c).unwrap_or_else(|e| e);
        assert_eq!(refus, CHANGE, "{op}");
        let retour = undo::inverse(op).unwrap().unwrap();
        assert!(!c.texte().contains("Action inverse du reçu"), "{op}");
        if !matches!(op, "accountDisable" | "accountEnable") {
            assert!(c.demander(json!({"op":retour})).is_err(), "{op}");
        }
        assert_eq!(etat(), fige, "{op}");
        assert!(ecritures().is_empty(), "{op}");
    }
}

#[test]
fn une_unite_d_origine_disparue_ou_remplacee_arrete_le_retour() {
    for remplacee in [false, true] {
        let (mut c, _, _) = jouer("userMove");
        annuaire::avec(|a| {
            let parent = a.trouver(&sous("OU=Utilisateurs")).unwrap();
            a.emmener(&sous("OU=Accueil,OU=Utilisateurs"), &sous("OU=Annexe,OU=Postes"));
            if remplacee {
                a.creer(parent, "OU", "Accueil", "organizationalUnit");
            }
        });
        let e = defaire(&mut c).unwrap_err();
        assert!(e.starts_with("L’unité d’origine n’est plus à sa place"), "{e}");
        // Les reçus restent à l’écran, l’action peut être redemandée.
        c.voir(json!({"op":"open"}));
        assert!(c.page.contains(BOUTON));
        assert!(ecritures().is_empty());
    }
}

#[test]
fn un_objet_modifie_apres_l_apercu_de_l_inverse_ne_recoit_rien() {
    for op in ["accountExpiry", "directoryEdit", "userMove", "accountEnable"] {
        let (mut c, dn, _) = jouer(op);
        assert!(defaire(&mut c).unwrap().starts_with("Action inverse prête"));
        ailleurs(op, &dn);
        let fige = etat();
        let r = c.confirmer(undo::inverse(op).unwrap().unwrap()).unwrap();
        assert_eq!(r["verified"], false, "{op}");
        assert_eq!(etat(), fige, "{op}");
        assert!(ecritures().iter().all(|e| e["code"] != 0), "{op}");
    }
}

#[test]
fn un_retour_dont_la_reponse_se_perd_n_est_ni_relance_ni_defait() {
    let (mut c, _, _) = jouer("directoryEdit");
    defaire(&mut c).unwrap();
    annuaire::avec(|a| a.pannes.push_back(Panne::ReponsePerdue(81)));
    assert_eq!(c.confirmer("directoryEdit").unwrap()["verified"], false);
    assert_eq!(c.effet, "uncertain");
    assert_eq!(ecritures().len(), 1);
    assert!(c.confirmer("directoryEdit").is_err());
    c.voir(json!({"op":"records"}));
    // Le reçu incertain dit pourquoi, l’ancien garde son bouton mais ne correspond plus.
    assert!(c.texte().contains("Pas d’action inverse. Résultat non vérifié"));
    assert_eq!(c.page.matches(BOUTON).count(), 1);
    let r = c.voir(json!({"op":"undoRecord","key":"1"}));
    assert_eq!(r["message"], CHANGE);
}

#[test]
fn chaque_geste_sans_inverse_ecrit_sa_raison() {
    for geste in GESTES {
        let op = geste.operation;
        // Le banc corrige ici un champ technique, dont la valeur n’est jamais gardée.
        if REVERSIBLES.contains(&op) && op != "directoryEdit" {
            continue;
        }
        let mut c = Console::ouvrir();
        (geste.preparer)(&mut c);
        assert_eq!(c.confirmer(op).unwrap()["verified"], true, "{op}");
        c.voir(json!({"op":"records"}));
        assert!(!c.page.contains(BOUTON), "{op}");
        assert!(c.texte().contains("Pas d’action inverse. "), "{op}");
        assert!(c.geste(json!({"op":"undoRecord","key":"0"})).is_err(), "{op}");
        assert!(Coffre::profile().unwrap().entries().unwrap().is_empty(), "{op}");
    }
}

#[test]
fn un_recu_ancien_une_fonction_coupee_ou_un_autre_compte_ne_defont_rien() {
    // Reçu d’avant cette version : la valeur n’a pas été gardée.
    let (mut c, _, _) = jouer("directoryEdit");
    c.voir(json!({"op":"records"}));
    crate::releves::effacer().unwrap();
    let e = c.geste(json!({"op":"undoRecord","key":"0"})).unwrap_err();
    assert!(!e.is_empty());
    c.voir(json!({"op":"records"}));
    assert!(!c.page.contains(BOUTON));
    assert!(c.texte().contains("État d’avant non gardé pour ce reçu"));

    // Lecture seule : l’inverse est une préparation d’écriture.
    let (mut c, _, _) = jouer("directoryEdit");
    c.voir(json!({"op":"records"}));
    c.dire(json!({"action":"ReadOnly","on":true}));
    assert_eq!(c.geste(json!({"op":"undoRecord","key":"0"})).unwrap_err(), crate::garde::REFUSED);
    c.dire(json!({"action":"ReadOnly","on":false}));

    // Activer la lecture seule retire aussi un inverse déjà prêt, bandeau compris.
    let (mut c, _, _) = jouer("accountDisable");
    defaire(&mut c).unwrap();
    assert!(c.texte().contains("Action inverse du reçu"));
    c.dire(json!({"action":"ReadOnly","on":true}));
    c.dire(json!({"action":"ReadOnly","on":false}));
    c.voir(json!({"op":"open"}));
    assert!(!c.texte().contains("Action inverse du reçu"));

    let (mut c, _, _) = jouer("directoryEdit");
    // Un autre compte ne voit ni ce reçu ni cette valeur.
    c.compte(DELEGUE);
    c.voir(json!({"op":"records"}));
    assert!(!c.page.contains(BOUTON));
}

#[test]
fn un_responsable_une_echeance_et_un_nom_reviennent_a_l_identique() {
    // Responsable : la fiche garde un chemin, la demande veut un identifiant Windows.
    let sacha = technique("Sacha Démo");
    let mut c = Console::ouvrir();
    corriger(&mut c, "manager", "morgan.relais");
    assert!(defaire(&mut c).unwrap().starts_with("Action inverse prête"));
    assert_eq!(c.confirmer("directoryEdit").unwrap()["verified"], true);
    assert_eq!(constat(&camille(), "manager"), [sacha.clone()]);
    // L’ancien responsable a changé d’unité : rien n’est deviné.
    corriger(&mut c, "manager", "morgan.relais");
    annuaire::avec(|a| a.emmener(&sacha, &sous("OU=Annexe,OU=Postes")));
    assert!(defaire(&mut c).unwrap().starts_with("Le responsable d’avant"));

    // Une échéance précise, la même date revient. Avec une heure, elle est refusée.
    for (minutes, attendu) in [(0, "Action inverse prête"), (90, "L’échéance d’avant portait une heure")] {
        let mut c = Console::ouvrir();
        let avant = time::Date::from_calendar_date(2090, time::Month::July, 1).unwrap().midnight().assume_utc();
        let brut = annuaire::filetime(avant + time::Duration::minutes(minutes)).to_string();
        annuaire::avec(|a| a.poser(&camille(), "accountExpires", &[&brut]));
        c.fiche(&camille());
        c.voir(json!({"op":"prepareAccountExpiry","value":"2095-01-31"}));
        c.confirmer("accountExpiry").unwrap();
        let message = defaire(&mut c).unwrap();
        assert!(message.starts_with(attendu), "{message}");
        if minutes == 0 {
            assert_eq!(c.confirmer("accountExpiry").unwrap()["verified"], true);
            assert_eq!(constat(&camille(), "accountExpires"), [brut]);
        }
    }
    // Une échéance d’avant déjà passée couperait l’accès.
    let mut c = Console::ouvrir();
    let hier = annuaire::filetime(crate::clock::utc().date().midnight().assume_utc()).to_string();
    annuaire::avec(|a| a.poser(&camille(), "accountExpires", &[&hier]));
    c.fiche(&camille());
    c.voir(json!({"op":"prepareAccountExpiry","clear":"1"}));
    c.confirmer("accountExpiry").unwrap();
    assert!(defaire(&mut c).unwrap().starts_with("L’échéance d’avant est déjà passée"));

    // Déplacé et renommé en une fois, le compte retrouve les deux.
    let mut c = Console::ouvrir();
    let id = annuaire::avec(|a| a.trouver(&camille()));
    c.fiche(&camille());
    let vers = c.choix("destination", &sous("OU=Technique,OU=Utilisateurs")).unwrap();
    c.voir(json!({"op":"prepareUserMove","destination":vers,"value":"Camille Essai"}));
    assert_eq!(c.confirmer("userMove").unwrap()["verified"], true);
    defaire(&mut c).unwrap();
    assert_eq!(c.confirmer("userMove").unwrap()["verified"], true);
    assert_eq!(annuaire::avec(|a| a.trouver(&camille())), id);
}

const POSTE: &str = "P990001AA123001";
fn site(nom: &str, unite: &str) -> String {
    sous(&format!("CN={nom},OU={unite},OU=SITES,OU=WINDOWS 11,OU=Postes"))
}
fn poste(c: &mut Console, plan: Value) -> Value {
    let action = if plan["action"] == "FindOU" { "Move" } else { "Rename" };
    let cible = plan["target"].clone();
    let vu = c.dire(plan);
    assert_eq!(vu["ok"], true, "{vu}");
    let q = c.dire(json!({"action":action,"target":cible}));
    assert_eq!(q["action"], "Confirmation", "{q}");
    let r = c.dire(json!({"action":"Decision","token":q["data"]["token"],"approved":true}));
    assert_eq!(r["ok"], true, "{r}");
    vu["data"].clone()
}

#[test]
fn le_nom_puis_l_unite_gardent_chacun_leur_confirmation() {
    let mut c = Console::ouvrir();
    c.compte(DELEGUE);
    let neuf = "S990001BB851777";
    let id = annuaire::avec(|a| a.trouver(&site(POSTE, "990_AA")));
    let lu = c.dire(json!({"action":"FindOU","target":POSTE,"site":"BB"}))["data"].clone();
    let nom = poste(&mut c, json!({"action":"FindName","target":POSTE,"manual":true,"newName":neuf,"moveOnRename":false}));
    let parts = nom["Parts"].as_array().unwrap();
    let ligne = |n: &str| parts.iter().find(|p| p["label"] == n).unwrap().clone();
    assert_eq!(ligne("Type"), json!({"label":"Type","before":"P · Portable","after":"S · Fixe"}));
    assert_eq!(ligne("Site"), json!({"label":"Site","before":"AA","after":"BB"}));
    assert_eq!((&ligne("Service")["after"], &ligne("Série")["after"]), (&json!("851"), &json!("777")));
    // Le nom est fait, l’unité n’a pas bougé. Le rangement relit le poste sous son nouveau nom.
    assert_eq!(annuaire::avec(|a| a.trouver(&site(neuf, "990_AA"))), id);
    let suite = json!({"action":"FindOU","target":neuf,"site":"BB","siteDN":lu["TargetDN"]});
    let vu = poste(&mut c, suite.clone());
    assert!(lu["TargetId"].is_string());
    assert_eq!((&vu["TargetId"], &vu["TargetDN"]), (&lu["TargetId"], &lu["TargetDN"]));
    assert_eq!(annuaire::avec(|a| a.trouver(&site(neuf, "990_BB"))), id);
    // Le reçu du nom attend que le rangement, plus récent, soit défait.
    c.voir(json!({"op":"records"}));
    let r = c.voir(json!({"op":"undoRecord","key":"1"}));
    assert_eq!((&r["message"], &r["machineUndo"]), (&json!(CHANGE), &Value::Null));
    for (cle, unite, attendu) in [("0", "990_AA", neuf), ("2", "990_AA", POSTE)] {
        c.voir(json!({"op":"records"}));
        let mut retour = c.voir(json!({"op":"undoRecord","key":cle}))["machineUndo"].clone();
        if retour["action"] == "FindName" {
            retour["manual"] = json!(true);
            retour["moveOnRename"] = json!(false);
        }
        poste(&mut c, retour);
        assert_eq!(annuaire::avec(|a| a.trouver(&site(attendu, unite))), id);
    }
}

#[test]
fn un_nom_deja_pris_ou_une_reponse_perdue_n_ouvre_pas_le_rangement() {
    let mut c = Console::ouvrir();
    c.compte(DELEGUE);
    let demande = |n: &str| json!({"action":"FindName","target":POSTE,"manual":true,"newName":n,"moveOnRename":false});
    annuaire::avec(|a| {
        let ou = a.trouver(&sous("OU=990_BB,OU=SITES,OU=WINDOWS 11,OU=Postes")).unwrap();
        a.creer(ou, "CN", "S990001BB851001", "computer");
        a.poser(&site("S990001BB851001", "990_BB"), "sAMAccountName", &["S990001BB851001$"]);
    });
    assert_eq!(c.dire(demande("S990001BB851001"))["ok"], false);
    assert_eq!(c.dire(demande("S990001BB851002"))["ok"], true);
    let q = c.dire(json!({"action":"Rename","target":POSTE}));
    ecritures();
    annuaire::avec(|a| a.pannes.push_back(Panne::ReponsePerdue(81)));
    let r = c.dire(json!({"action":"Decision","token":q["data"]["token"],"approved":true}));
    assert_ne!(r["data"]["Confirmed"], true, "{r}");
    assert_eq!(ecritures().len(), 1);
    c.voir(json!({"op":"records"}));
    let e = c.geste(json!({"op":"undoRecord","key":"0"})).unwrap_err();
    assert!(!e.is_empty());
}

#[test]
fn un_poste_range_retrouve_son_unite_par_l_ecran_ordinaire() {
    let mut c = Console::ouvrir();
    poste(&mut c, json!({"action":"FindOU","target":POSTE,"site":"BB"}));
    let la = annuaire::avec(|a| a.trouver(&site(POSTE, "990_BB")));
    assert!(la.is_some());
    c.voir(json!({"op":"records"}));
    ecritures();
    let suite = c.voir(json!({"op":"undoRecord","key":"0"}))["machineUndo"].clone();
    assert!(ecritures().is_empty());
    assert_eq!(suite["site"], "AA");
    let vu = poste(&mut c, suite.clone());
    assert_eq!(vu["Parts"], json!([]));
    assert_eq!(annuaire::avec(|a| a.trouver(&site(POSTE, "990_AA"))), la);
    // Le même reçu ne correspond plus au poste. L’unité remplacée l’arrête aussi.
    c.voir(json!({"op":"records"}));
    let r = c.voir(json!({"op":"undoRecord","key":"1"}));
    assert_eq!((&r["message"], &r["machineUndo"]), (&json!(CHANGE), &Value::Null));
    c.voir(json!({"op":"records"}));
    annuaire::avec(|a| {
        let sites = a.trouver(&sous("OU=SITES,OU=WINDOWS 11,OU=Postes")).unwrap();
        a.emmener(&sous("OU=990_BB,OU=SITES,OU=WINDOWS 11,OU=Postes"), &sous("OU=Annexe,OU=Postes"));
        a.creer(sites, "OU", "990_BB", "organizationalUnit");
    });
    let e = c.geste(json!({"op":"undoRecord","key":"0"})).unwrap_err();
    assert!(e.starts_with("L’unité d’origine"), "{e}");
}
