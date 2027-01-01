//! LAPS, ancien LAPS et clés BitLocker d’un seul poste. Le secret reste dans Rust.
use super::*;

const POSTE: &str = "P990001AA123001";
const VOISIN: &str = "P990001AA123002";

fn console() -> Console {
    let mut c = Console::ouvrir();
    secrets();
    let poste = |nom: &str, n: u8| json!({"name":nom,"fqdn":format!("{nom}.wxdemo.local"),"uuid":format!("11111111-2222-4333-8444-55555555555{n}")});
    c.parc(vec![poste(POSTE, 1), poste(VOISIN, 2)]);
    c
}
fn demander(c: &mut Console, action: &str, poste: &str, id: Option<&Value>) -> Value {
    let mut v = json!({"action":action,"target":poste});
    if let Some(id) = id {
        v["id"] = id.clone();
    }
    let r = c.dire(v);
    let texte = r.to_string();
    assert!(!texte.contains(MOT) && !texte.contains(CLE) && !texte.contains("pas-une-clef"), "secret rendu à la page");
    r
}

#[test]
fn laps_laisse_un_recu_a_la_consultation_et_a_la_copie() {
    let mut c = console();
    let lu = demander(&mut c, "Laps", POSTE, None);
    assert_eq!((&lu["data"]["account"], &lu["data"]["left"]), (&json!("admin-fictif"), &json!(60)), "{lu}");
    assert_eq!(demander(&mut c, "CopyLaps", POSTE, None)["data"]["left"], 30);
    assert_eq!(demander(&mut c, "CopyLaps", POSTE, None)["ok"], false, "une seule copie");
    c.voir(json!({"op":"records"}));
    let page = c.bloc("Relevés et interventions", 3000);
    for attendu in ["Consultation LAPS", "Copie du mot de passe LAPS", POSTE, "Compte géré · admin-fictif", "Rien n’a été modifié"] {
        assert!(page.contains(attendu), "{attendu} dans {page}");
    }
    assert!(!c.page.contains(MOT));
    // Passé le délai, la copie est refusée et n’inscrit rien.
    demander(&mut c, "Laps", POSTE, None);
    c.patienter(Duration::from_secs(61));
    assert_eq!(demander(&mut c, "CopyLaps", POSTE, None)["ok"], false);
    assert!(ecritures().is_empty());
}

#[test]
fn l_ancien_laps_ne_donne_que_sa_date() {
    let mut c = console();
    let lu = demander(&mut c, "Laps", VOISIN, None);
    assert!(lu["data"]["legacy"].is_string() && lu["data"]["account"].is_null() && lu["data"]["missing"].is_string(), "{lu}");
    assert_eq!(demander(&mut c, "CopyLaps", VOISIN, None)["ok"], false, "rien à copier");
    let fiche = demander(&mut c, "DirectoryCard", VOISIN, None);
    assert!(fiche["data"]["LegacyLapsExpires"].is_string() && fiche["data"]["LapsExpires"].is_null(), "{fiche}");
    let fiche = demander(&mut c, "DirectoryCard", POSTE, None);
    assert!(fiche["data"]["LegacyLapsExpires"].is_null() && fiche["data"]["LapsExpires"].is_string(), "{fiche}");
}

#[test]
fn une_cle_bitlocker_se_copie_une_fois_et_ne_laisse_rien() {
    let mut c = console();
    let lu = demander(&mut c, "BitLocker", POSTE, None);
    let cles = lu["data"]["keys"].as_array().expect("clés").clone();
    let noms: Vec<_> = cles.iter().map(|k| k["label"].clone()).collect();
    assert_eq!(noms, ["A0000002", "A0000001"], "la plus récente d’abord : {lu}");
    let (etrange, bonne) = (&cles[0]["id"], &cles[1]["id"]);
    // Rien ne se copie sans lecture, et une clé au format inattendu ne se garde pas.
    assert_eq!(demander(&mut c, "CopyBitLocker", POSTE, Some(bonne))["ok"], false);
    assert!(crate::string(&demander(&mut c, "BitLockerKey", POSTE, Some(etrange))["error"]).contains("format attendu"));
    assert_eq!(demander(&mut c, "CopyBitLocker", POSTE, Some(etrange))["ok"], false);
    let lue = demander(&mut c, "BitLockerKey", POSTE, Some(bonne));
    assert_eq!(lue["data"], json!({"id":bonne,"left":60}));
    assert_eq!(demander(&mut c, "CopyBitLocker", POSTE, Some(etrange))["ok"], false, "autre clé");
    demander(&mut c, "BitLockerKey", POSTE, Some(bonne));
    assert_eq!(demander(&mut c, "CopyBitLocker", POSTE, Some(bonne))["data"]["left"], 30);
    assert_eq!(demander(&mut c, "CopyBitLocker", POSTE, Some(bonne))["ok"], false, "seconde copie");
    // Relire la liste ne retire pas la clé déjà prête : la page la propose encore.
    demander(&mut c, "BitLockerKey", POSTE, Some(bonne));
    demander(&mut c, "BitLocker", POSTE, None);
    assert_eq!(demander(&mut c, "CopyBitLocker", POSTE, Some(bonne))["ok"], true);
    // Délai, masquage et fermeture de session effacent la clé.
    for perte in 0..3 {
        assert_eq!(demander(&mut c, "BitLockerKey", POSTE, Some(bonne))["ok"], true);
        match perte {
            0 => c.patienter(Duration::from_secs(61)),
            1 => assert_eq!(c.dire(json!({"action":"Mask"}))["ok"], true),
            _ => drop(c.dire(json!({"action":"ResetLaps"}))),
        }
        assert_eq!(demander(&mut c, "CopyBitLocker", POSTE, Some(bonne))["ok"], false, "{perte}");
    }
    // Ni reçu ni écriture.
    c.voir(json!({"op":"records"}));
    assert!(!c.texte().contains("BitLocker") || !c.bloc("Relevés et interventions", 3000).contains("BitLocker"));
    assert!(ecritures().is_empty());
}

#[test]
fn bitlocker_exige_un_poste_sur_et_ne_confond_pas_vide_et_refus() {
    let mut c = console();
    let vide = demander(&mut c, "BitLocker", VOISIN, None);
    assert_eq!(vide["data"], json!({"keys":[],"more":false}));
    // La clé d’un autre poste ne se lit pas depuis celui-ci.
    let cle = demander(&mut c, "BitLocker", POSTE, None)["data"]["keys"][1]["id"].clone();
    assert_eq!(demander(&mut c, "BitLockerKey", VOISIN, Some(&cle))["ok"], false);
    // Objet visible, clé masquée : un refus, jamais une clé vide.
    masquer(&sous(&format!("CN=2026-12-01T08:00:00-00:00{{1}},CN={POSTE},OU=990_AA,OU=SITES,OU=WINDOWS 11,OU=Postes")), "msFVE-RecoveryPassword");
    assert!(crate::string(&demander(&mut c, "BitLockerKey", POSTE, Some(&cle))["error"]).contains("droit de lecture"));
    // Deux fiches pour ce nom, ou aucune : rien n’est lu.
    c.parc(vec![]);
    assert!(crate::string(&demander(&mut c, "BitLocker", POSTE, None)["error"]).contains("certitude"));
}
