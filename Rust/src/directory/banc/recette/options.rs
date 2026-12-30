//! Scénario 4 · Options de compte.
use super::*;

const DEPART: u32 = 512 | 0x20 | 0x1_0000 | 0x40_0000;
fn ouvrir(c: &mut Console) -> String {
    let dominique = accueil("Dominique Essai");
    c.fiche(&dominique);
    dominique
}
fn preparer(c: &mut Console, choix: &[&str]) -> Result<Value, String> {
    let mut form = json!({"op":"prepareAccountHarden"});
    for cle in choix {
        form[*cle] = json!("1");
    }
    c.geste(form)
}
fn controle(dn: &str) -> u32 {
    constat(dn, "userAccountControl")[0].parse().unwrap()
}

#[test]
fn comparer_puis_annuler_ne_change_aucun_indicateur() {
    let mut c = Console::ouvrir();
    let dominique = ouvrir(&mut c);
    let avant = photographie();
    preparer(&mut c, &["sensitive", "required", "preauth"]).unwrap();
    let page = c.texte();
    for effet in [
        "Compte sensible, non délégable",
        "Mot de passe facultatif",
        "Préauthentification Kerberos facultative",
    ] {
        assert!(page.contains(effet), "{effet}");
    }
    c.voir(json!({"op":"cancelEditPlan"}));
    assert!(c.demander(json!({"op":"accountHarden"})).is_err());
    // Refuser la question finale ne laisse pas non plus de trace.
    c.relire(&dominique);
    preparer(&mut c, &["required"]).unwrap();
    let question = c.demander(json!({"op":"accountHarden"})).unwrap();
    let _ = c.repondre(&question, false, "");
    assert_eq!(photographie(), avant);
    assert!(ecritures().is_empty());
}

#[test]
fn les_choix_partent_ensemble_et_conservent_les_autres_indicateurs() {
    let mut c = Console::ouvrir();
    let dominique = ouvrir(&mut c);
    preparer(&mut c, &["sensitive", "required", "preauth"]).unwrap();
    let r = c.confirmer("accountHarden").unwrap();
    assert_eq!(r["verified"], true, "{}", r["message"]);
    // Le mot de passe sans échéance n’est pas touché par ces choix.
    assert_eq!(controle(&dominique), 512 | 0x1_0000 | 0x10_0000);
    assert_eq!(ecritures().len(), 1);
}

#[test]
fn une_revision_ou_une_delegation_perdue_arrete_l_envoi() {
    // Un autre administrateur change un indicateur après l’aperçu.
    let mut c = Console::ouvrir();
    let dominique = ouvrir(&mut c);
    preparer(&mut c, &["required"]).unwrap();
    let nouveau = (DEPART | 0x4_0000).to_string();
    annuaire::avec(|a| a.poser(&dominique, "userAccountControl", &[&nouveau]));
    let r = c.confirmer("accountHarden").unwrap();
    assert_eq!(r["verified"], false);
    assert_eq!(controle(&dominique), DEPART | 0x4_0000);
    assert!(ecritures().is_empty());
    // La délégation est retirée entre l’aperçu et la confirmation.
    let mut c = Console::ouvrir();
    let dominique = ouvrir(&mut c);
    preparer(&mut c, &["required"]).unwrap();
    retirer_delegation(&dominique);
    let r = c.confirmer("accountHarden").unwrap();
    assert_eq!(r["verified"], false);
    let message = crate::string(&r["message"]);
    assert!(message.starts_with("Délégation non confirmée"), "{message}");
    assert_eq!(controle(&dominique), DEPART);
}

#[test]
fn un_etat_final_different_n_est_jamais_annonce_comme_reussi() {
    let mut c = Console::ouvrir();
    let dominique = ouvrir(&mut c);
    preparer(&mut c, &["required", "preauth"]).unwrap();
    let cible = dominique.clone();
    annuaire::avec(|a| {
        a.pannes.push_back(Panne::Apres(Box::new(move |a| {
            a.poser(&cible, "userAccountControl", &["544"]);
        })))
    });
    let r = c.confirmer("accountHarden").unwrap();
    assert_eq!(r["verified"], false);
    let message = crate::string(&r["message"]);
    assert!(message.contains("relecture non concluante"), "{message}");
    assert_eq!(controle(&dominique), 544);
    assert_eq!(ecritures().len(), 1, "aucune relance");
}

#[test]
fn changer_de_fiche_abandonne_le_plan() {
    let mut c = Console::ouvrir();
    let dominique = ouvrir(&mut c);
    preparer(&mut c, &["required"]).unwrap();
    c.relire(&accueil("Camille Exemple"));
    assert!(c.demander(json!({"op":"accountHarden"})).is_err());
    assert_eq!(controle(&dominique), DEPART);
    assert!(ecritures().is_empty());
}

/// État affiché pour une action dans « Actions possibles sur ce compte ».
fn annonce(page: &str, classe: &str) -> String {
    let (_, bloc) = page.split_once("ad-gestures").expect("actions du compte");
    let debut = format!(r#"<div class="{classe}">"#);
    let (_, ligne) = bloc.split_once(&debut).expect("action");
    let (_, etat) = ligne.split_once("<strong>").expect("état");
    etat.split_once("</strong>").expect("état").0.to_owned()
}

/// Ce que la fiche annonce, le bouton présent et la réponse de l’aperçu
/// natif doivent concorder pour chaque geste.
fn confronter(titre: &str, modifier: fn(&str), attendus: [bool; 4]) {
    let mut c = Console::ouvrir();
    let camille = accueil("Camille Exemple");
    // Un seul écart corrigeable, pour proposer aussi une option.
    annuaire::avec(|a| a.poser(&camille, "userAccountControl", &["544"]));
    modifier(&camille);
    c.fiche(&camille);
    let fiche = c.page.clone();
    let gestes = [
        json!({"op":"prepareAccountDisable"}),
        json!({"op":"prepareAccountExpiry","value":"2030-06-30"}),
        json!({"op":"prepareAccountForceChange"}),
        json!({"op":"prepareAccountHarden","required":"1"}),
    ];
    for (form, attendu) in gestes.into_iter().zip(attendus) {
        let op = crate::string(&form["op"]).to_owned();
        let present = fiche.contains(&format!("data-op=\"{op}\""));
        assert_eq!(present, attendu, "{titre} · bouton {op}");
        if let Some(classe) = op.strip_prefix("prepare").filter(|c| *c != "AccountHarden") {
            let classe = classe.replacen("Account", "ad-account", 1);
            let etat = annonce(&fiche, &classe);
            assert_eq!(etat == "Possible", attendu, "{titre} · {op} : {etat}");
        }
        let accepte = c.geste(form).is_ok();
        assert_eq!(accepte, attendu, "{titre} · aperçu {op}");
        if accepte {
            c.voir(json!({"op":"cancelEditPlan"}));
        }
    }
    assert!(ecritures().is_empty(), "{titre}");
}
fn marquer(dn: &str, cle: &str, valeurs: &[&str]) {
    annuaire::avec(|a| a.poser(dn, cle, valeurs));
}

#[test]
fn un_compte_toujours_refuse_n_est_jamais_annonce_possible() {
    use crate::directory::banc::droits::du_domaine;
    const NON: [bool; 4] = [false; 4];
    confronter("ordinaire", |_| (), [true; 4]);
    let noms = |dn: &str| marquer(dn, "servicePrincipalName", &["HTTP/demo", "HTTP/demo.wxdemo.local"]);
    confronter("compte de service", noms, NON);
    let ancien = |dn: &str| annuaire::avec(|a| a.poser_octets(dn, "sIDHistory", vec![du_domaine(4242)]));
    confronter("historique d’identifiants", ancien, NON);
    confronter("protégé", |dn| marquer(dn, "adminCount", &["1"]), NON);
}
#[test]
fn un_marqueur_moins_courant_ferme_aussi_la_fiche() {
    const NON: [bool; 4] = [false; 4];
    let critique = |dn: &str| marquer(dn, "isCriticalSystemObject", &["TRUE"]);
    confronter("critique", critique, NON);
    let delegue = |dn: &str| marquer(dn, "msDS-AllowedToDelegateTo", &["HTTP/demo"]);
    confronter("délégation contrainte", delegue, NON);
    let ressource = |dn: &str| {
        let autorises = vec![vec![1, 0, 4, 128]];
        annuaire::avec(|a| a.poser_octets(dn, "msDS-AllowedToActOnBehalfOfOtherIdentity", autorises))
    };
    confronter("délégation basée sur la ressource", ressource, NON);
    let principal = |dn: &str| marquer(dn, "primaryGroupID", &["1900"]);
    confronter("autre groupe principal", principal, NON);
    confronter("groupe principal masqué", |dn| masquer(dn, "primaryGroupID"), NON);
}
#[test]
fn une_valeur_illisible_ne_ferme_que_son_geste() {
    let passe = |dn: &str| masquer(dn, "pwdLastSet");
    confronter("mot de passe masqué", passe, [true, true, false, true]);
    let fin = |dn: &str| masquer(dn, "accountExpires");
    confronter("échéance masquée", fin, [true, false, true, true]);
    let options = |dn: &str| masquer(dn, "userAccountControl");
    confronter("options masquées", options, [false; 4]);
}

/// Réactiver n’ouvre aucune correction sur un compte que la console refuse
/// toujours, et elle ne saurait plus le désactiver. Le conseil serait un piège.
#[test]
fn un_compte_desactive_et_toujours_refuse_n_invite_pas_a_le_reactiver() {
    use crate::directory::banc::droits::du_domaine;
    const CONSEIL: &str = "Réactivez-le d’abord";
    let ancien = |dn: &str| annuaire::avec(|a| a.poser_octets(dn, "sIDHistory", vec![du_domaine(4242)]));
    let cas: [(fn(&str), Option<&str>); 6] = [
        (|_| (), None),
        (|dn| marquer(dn, "servicePrincipalName", &["HTTP/demo"]), Some("Compte de service")),
        (ancien, Some("Compte repris d’un autre domaine")),
        (|dn| marquer(dn, "adminCount", &["1"]), Some("Compte protégé, privilégié")),
        (|dn| marquer(dn, "primaryGroupID", &["1900"]), Some("Groupe principal différent")),
        // Délégation non contrainte, lue dans les indicateurs.
        (|dn| marquer(dn, "userAccountControl", &["524802"]), Some("Compte spécial")),
    ];
    for (modifier, motif) in cas {
        let mut c = Console::ouvrir();
        let camille = accueil("Camille Exemple");
        marquer(&camille, "userAccountControl", &["514"]);
        modifier(&camille);
        c.fiche(&camille);
        let page = c.texte();
        assert_eq!(page.contains(CONSEIL), motif.is_none(), "{motif:?}");
        assert!(page.contains(motif.unwrap_or(CONSEIL)), "{motif:?}");
        // Ces deux lignes suivent toujours l’état relu.
        assert!(page.contains("Désactiver le compte Indisponible Compte déjà désactivé."));
        assert_eq!(annonce(&c.page, "ad-can-enable"), "Possible", "{motif:?}");
    }
}

#[test]
fn sans_aucun_droit_d_ecriture_aucun_apercu_n_est_annonce_possible() {
    let mut c = Console::ouvrir();
    let camille = accueil("Camille Exemple");
    retirer_delegation(&camille);
    c.fiche(&camille);
    let fiche = c.page.clone();
    for (classe, form) in [
        ("ad-accountDisable", json!({"op":"prepareAccountDisable"})),
        ("ad-accountExpiry", json!({"op":"prepareAccountExpiry","value":"2030-06-30"})),
        ("ad-accountForceChange", json!({"op":"prepareAccountForceChange"})),
    ] {
        assert_eq!(annonce(&fiche, classe), "Refus probable", "{classe}");
        // Le bouton reste offert. L’aperçu tranche avec la même cause.
        assert!(fiche.contains(&format!("data-op=\"{}\"", crate::string(&form["op"]))));
        let erreur = c.geste(form).unwrap_err();
        assert!(erreur.starts_with("Délégation non confirmée"), "{classe} : {erreur}");
        c.fiche(&camille);
    }
    let page = c.texte();
    assert!(page.contains("Délégation d’écriture non confirmée par l’annuaire."));
    assert!(!page.contains("Renforcement possible"));
    // La réactivation tente l’écriture sans ce contrôle. Elle reste possible.
    marquer(&camille, "userAccountControl", &["514"]);
    c.fiche(&camille);
    assert_eq!(annonce(&c.page, "ad-can-enable"), "Possible");
    assert!(c.texte().contains("Droit d’écriture inconnu sur la fiche."));
    assert!(ecritures().is_empty());
}
