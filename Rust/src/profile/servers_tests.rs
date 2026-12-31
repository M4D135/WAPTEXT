//! Fichiers fictifs dans un dossier propre à l’essai. Aucun client, registre ni
//! profil du poste de compilation n’est consulté.
use super::super::{
    cause, save, trust, BAD_CERT, MODIFIED, NOT_DIRECT, NOT_SAVED, NOT_VALID, NO_CERT, NO_FOLDER,
    NO_PROFILE, NO_READ, PICK_REQUIRED, SHARE_ERROR, TO_CONFIRM,
};
use super::*;
use crate::string;
use std::fs;

const ALPHA: &str = "https://alpha.exemple.invalid";
const BETA: &str = "https://beta.exemple.invalid";

fn folder_of(test: &str) -> Option<PathBuf> {
    crate::master::dossier_portable(
        &format!("profile::servers::tests::{test}"),
        r#"{"format":"WAPTEXT-Master-2","server":"https://depot.exemple.invalid"}"#,
    )
}
fn ini(path: &Path, server: &str, verify: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(
        path,
        format!("[global]\r\nwapt_server={server}\r\nverify_cert={verify}\r\nuser=NE-PAS-COPIER\r\nclient_private_key=/NE-PAS-COPIER.pem\r\n[depot]\r\nrepo_url=https://NE-PAS-COPIER.invalid\r\n"),
    )
    .unwrap();
}
fn console(profile: &Path) -> PathBuf {
    profile.join("waptconsole").join("waptconsole.ini")
}
/// Tous les fichiers du dossier d’essai, avec leur contenu. Le journal technique
/// note l’étape et le code, ce qui n’est pas un enregistrement de réglage.
fn tree(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = vec![];
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.ends_with("Journaux") {
            continue;
        } else if path.is_dir() {
            out.extend(tree(&path));
        } else {
            out.push((path.clone(), fs::read(path).unwrap()));
        }
    }
    out.sort();
    out
}
fn sources_in(v: &Value) -> Vec<(&str, &str)> {
    v["list"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (string(&c["source"]), string(&c["server"])))
        .collect()
}
fn notes(v: &Value) -> Vec<&str> {
    v["notes"].as_array().unwrap().iter().map(string).collect()
}

#[test]
fn chaque_carte_dit_d_ou_vient_le_reglage() {
    let Some(dir) = folder_of("chaque_carte_dit_d_ou_vient_le_reglage") else {
        return;
    };
    let absent = Err(client::ABSENT);
    // Poste vierge : aucune carte, et l’absence du client est dite.
    let empty = describe(&absent, None);
    assert_eq!(empty["list"], json!([]));
    assert_eq!(empty["notes"], json!([]));
    assert_eq!(empty["client"]["state"], "absent");
    assert!(string(&empty["client"]["text"]).contains("Aucun client WAPT"));

    // Client dans un emplacement personnalisé, console sur un autre serveur.
    let exe = dir.join("Outils divers").join("WAPT").join("wapt-get.exe");
    let agent = exe.with_file_name("wapt-get.ini");
    let ca = dir.join("autorités.pem");
    ini(&console(&dir), ALPHA, ca.to_str().unwrap());
    ini(&agent, BETA, "0");
    let custom = Ok((exe.clone(), "Service Windows"));
    let before = tree(&dir);
    let v = describe(&custom, None);
    assert_eq!(sources_in(&v), [("Console WAPT", ALPHA), ("Agent WAPT", BETA)]);
    let cards = v["list"].as_array().unwrap();
    assert_eq!(cards[0]["certificate"], ca.to_str().unwrap());
    assert!(string(&cards[0]["origin"]).contains("console WAPT dans ce profil Windows"));
    let origin = string(&cards[1]["origin"]);
    assert!(
        origin.contains(exe.parent().unwrap().to_str().unwrap())
            && origin.contains("trouvé par le service Windows"),
        "{origin}"
    );
    // `verify_cert=0` ne désactive rien dans WAPTEXT : autorités de Windows.
    assert_eq!((&cards[1]["certificate"], &cards[1]["note"]), (&json!(""), &json!(NOT_CHECKED)));
    assert!(cards.iter().all(|c| c["used"] == false && c["ready"] == true));
    assert_eq!(notes(&v), [DISAGREE]);
    assert_eq!(v["client"]["state"], "found");
    // Lire ne crée, ne copie et ne modifie rien.
    assert_eq!(tree(&dir), before);
    let text = v.to_string();
    assert!(!text.contains("NE-PAS-COPIER"), "{text}");
    for key in ["personal", "windowsUser", "client_private_key"] {
        assert!(!text.contains(&format!("\"{key}\"")), "{key}");
    }

    // Une fois enregistré, le réglage utilisé passe devant et dit sa parenté.
    ini(&console(&dir), ALPHA, "1");
    save(ALPHA, "").unwrap();
    let v = describe(&custom, None);
    assert_eq!(sources_in(&v), [("Profil WAPTEXT", ALPHA), ("Agent WAPT", BETA)]);
    let used = &v["list"][0];
    assert_eq!(used["used"], true);
    assert_eq!(
        used["origin"],
        "Enregistré par WAPTEXT dans ce profil Windows. Identique au réglage « Console WAPT »."
    );
    // Même serveur avec un autre fichier CA : la carte reste, pour le réimporter.
    ini(&console(&dir), ALPHA, ca.to_str().unwrap());
    let v = describe(&custom, None);
    assert_eq!(
        sources_in(&v),
        [("Profil WAPTEXT", ALPHA), ("Console WAPT", ALPHA), ("Agent WAPT", BETA)]
    );
}

#[test]
fn deux_profils_windows_ne_melangent_pas_leurs_reglages() {
    let Some(dir) = folder_of("deux_profils_windows_ne_melangent_pas_leurs_reglages") else {
        return;
    };
    let absent = Err(client::ABSENT);
    let (first, second) = (dir.join("Pilote"), dir.join("Assistance"));
    let open = |profile: &Path| std::env::set_var("LOCALAPPDATA", profile);
    open(&first);
    ini(&console(&first), ALPHA, "1");
    save(ALPHA, "").unwrap();
    assert_eq!(sources_in(&describe(&absent, None)), [("Profil WAPTEXT", ALPHA)]);
    // Second compte Windows sur le même PC : ni profil ni console à lui.
    open(&second);
    assert_eq!(describe(&absent, None)["list"], json!([]));
    ini(&console(&second), BETA, "1");
    let v = describe(&absent, None);
    assert_eq!(sources_in(&v), [("Console WAPT", BETA)]);
    assert_eq!(v["list"][0]["used"], false);
    open(&first);
    assert_eq!(sources_in(&describe(&absent, None)), [("Profil WAPTEXT", ALPHA)]);
}

#[test]
fn un_reglage_inutilisable_est_signale_sans_etre_propose() {
    let Some(dir) = folder_of("un_reglage_inutilisable_est_signale_sans_etre_propose") else {
        return;
    };
    let exe = dir.join("WAPT").join("wapt-get.exe");
    fs::create_dir(exe.parent().unwrap()).unwrap();
    // Client trouvé sans fichier de réglage, console en HTTP simple.
    ini(&console(&dir), "http://alpha.exemple.invalid", "1");
    let found = Ok((exe.clone(), "Registre Windows"));
    let v = describe(&found, None);
    assert_eq!(v["list"], json!([]));
    assert_eq!(notes(&v), [BAD_CONSOLE, BAD_AGENT]);
    // Le fichier CA d’un partage nommé par l’agent n’est jamais lu ni proposé tel quel.
    fs::remove_file(console(&dir)).unwrap();
    ini(&exe.with_file_name("wapt-get.ini"), BETA, r"\\partage.exemple.invalid\ca\racine.pem");
    let v = describe(&found, None);
    assert_eq!(sources_in(&v), [("Agent WAPT", BETA)]);
    assert_eq!((&v["list"][0]["ready"], &v["list"][0]["note"]), (&json!(false), &json!(NO_FILE)));
    // Profil modifié à la main : signalé, et aucune carte ne se dit utilisée.
    save(ALPHA, "").unwrap();
    fs::write(config().unwrap(), "[global]\r\nwapt_server=https://alpha.exemple.invalid\r\nverify_cert=0\r\n").unwrap();
    let v = describe(&found, None);
    assert_eq!(notes(&v), [BAD_PROFILE]);
    assert!(v["list"].as_array().unwrap().iter().all(|c| c["used"] == false));
    // Client présent mais refusé : la raison est donnée, une seule ponctuation finale.
    let refused = describe(&Err("Accès refusé"), None);
    assert_eq!(refused["client"]["state"], "refused");
    assert_eq!(refused["client"]["text"], "Client WAPT non retenu. Accès refusé.");
}

#[test]
fn la_configuration_deposee_est_distinguee_de_la_portable() {
    let Some(_dir) = folder_of("la_configuration_deposee_est_distinguee_de_la_portable") else {
        return;
    };
    let absent = Err(client::ABSENT);
    let server = "https://depot.exemple.invalid".to_owned();
    let portable = describe(&absent, Some((server.clone(), true)));
    let machine = describe(&absent, Some((server.clone(), false)));
    assert_eq!(sources_in(&portable), [("Configuration portable", server.as_str())]);
    assert_eq!(sources_in(&machine), [("Configuration du poste", server.as_str())]);
    assert!(string(&portable["list"][0]["origin"]).contains("à côté du programme"));
    assert!(string(&machine["list"][0]["origin"]).contains("tous les comptes"));
    // Lecture réelle du fichier maître de l’essai, à côté du programme.
    assert_eq!(sources_in(&servers()), [("Configuration portable", server.as_str())]);
    assert_eq!(cause(&super::super::init().unwrap_err()), "missing");
}

#[test]
fn le_test_ne_lit_que_les_certificats_autorises_et_n_ecrit_rien() {
    let Some(dir) = folder_of("le_test_ne_lit_que_les_certificats_autorises_et_n_ecrit_rien")
    else {
        return;
    };
    let ca = dir.join("racine.pem");
    ini(&console(&dir), ALPHA, ca.to_str().unwrap());
    let before = tree(&dir);
    assert!(trust("alpha.exemple.invalid", "").is_err());
    assert_eq!(trust(" HTTPS://Beta.exemple.invalid/ ", "").unwrap(), (BETA.into(), vec![]));
    // Chemin inconnu, puis chemin connu pour un autre serveur : refus sans lecture.
    let other = dir.join("secret.pem");
    fs::write(&other, "NE-PAS-LIRE").unwrap();
    for (server, path) in [(ALPHA, &other), (BETA, &ca)] {
        assert_eq!(trust(server, path.to_str().unwrap()).unwrap_err(), PICK_REQUIRED);
    }
    // Chemin nommé par la console pour ce serveur : autorisé, puis lu.
    assert_eq!(trust(ALPHA, ca.to_str().unwrap()).unwrap_err(), NO_CERT);
    fs::remove_file(other).unwrap();
    assert_eq!(tree(&dir), before);
    let log = crate::diagnostics::read().unwrap();
    assert!(string(&log["text"]).contains("  ca  missing  "), "{log}");
    assert!(!string(&log["text"]).contains("racine"), "{log}");
}

#[test]
fn la_cause_locale_vient_de_nos_seuls_messages() {
    for error in [BAD_CERT, SHARE_ERROR, PICK_REQUIRED, NO_CERT, NOT_DIRECT, NOT_VALID] {
        assert_eq!(cause(error), "ca", "{error}");
    }
    for error in [MODIFIED, NO_PROFILE, NO_FOLDER, NO_READ, NOT_SAVED] {
        assert_eq!(cause(error), "profile", "{error}");
    }
    assert_eq!(cause(TO_CONFIRM), "missing");
    for error in ["", "Certificat", "Opération arrêtée.", "Mot de passe refusé"] {
        assert_eq!(cause(error), "", "{error}");
    }
}
