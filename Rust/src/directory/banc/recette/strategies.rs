//! Liens des unités d’un poste retrouvé par son nom, tels que la comparaison des
//! stratégies les demande. Même lecture que la fiche de l’ordinateur.
use super::*;
use crate::directory::Directory;

const POSTE: &str = "P990001AA123001";
const A: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const B: &str = "bbbbbbbb-0000-4000-8000-000000000002";

fn installer_strategies() {
    installer();
    annuaire::avec(|a| {
        let racine = a.trouver(RACINE).unwrap();
        let systeme = a.creer(racine, "CN", "System", "container");
        let dossier = a.creer(systeme, "CN", "Policies", "container");
        for (id, titre) in [(A, "Demo Impression"), (B, "Demo Énergie")] {
            let fiche = a.creer(dossier, "CN", &format!("{{{id}}}"), "groupPolicyContainer");
            let dn = a.dn(fiche).unwrap();
            a.poser(&dn, "displayName", &[titre]);
        }
        let lien = |id: &str, options: u8| format!("[LDAP://CN={{{id}}},CN=Policies,CN=System,{RACINE};{options}]");
        a.poser(&sous("OU=990_AA,OU=SITES,OU=WINDOWS 11,OU=Postes"), "gPLink", &[&lien(A, 0)]);
        a.poser(&sous("OU=Postes"), "gPLink", &[&lien(B, 2)]);
    });
}

#[test]
fn les_liens_d_un_poste_se_lisent_depuis_son_nom() {
    installer_strategies();
    let libre = || false;
    let lu = Directory::default().machine_policy(POSTE, &libre).unwrap();
    assert_eq!(lu["source"], "computer");
    let direct = &lu["gpo"]["entries"][0];
    assert_eq!((&direct["id"], &direct["label"], &direct["enabled"]), (&json!(A), &json!("Demo Impression"), &json!(true)));
    let hauts: Vec<_> = lu["gpo"]["parents"].as_array().unwrap().iter().filter(|p| p["entries"][0]["id"] == B).collect();
    assert_eq!((hauts.len(), &hauts[0]["entries"][0]["enforced"]), (1, &json!(true)));
    // Le poste a traité la première et ignore la seconde.
    let poste = json!({"processed":"30/12/2026 08:00","truncated":false,"applied":[{"guid":A,"name":"Demo Impression"}],"skipped":[]});
    let ecarts: Vec<_> = crate::domenia::gaps(&poste, &lu["gpo"])["rows"].as_array().unwrap().iter().filter(|r| r["gap"] == true).map(|r| r["name"].clone()).collect();
    assert_eq!(ecarts, ["Demo Énergie"]);
}

#[test]
fn un_poste_absent_ou_une_lecture_arretee_ne_rend_aucun_lien() {
    installer_strategies();
    let libre = || false;
    let annuaire = Directory::default();
    assert!(annuaire.machine_policy("P990001ZZ999999", &libre).is_err());
    assert!(annuaire.machine_policy("P990001AA123001.ailleurs.test", &libre).is_err());
    assert!(annuaire.machine_policy(POSTE, &|| true).is_err());
}
