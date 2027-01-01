//! Lecture seule et écran masqué, vus du contrôleur. Les écritures dans
//! l’annuaire fictif sont essayées dans `directory::banc::recette::garde`.
use super::*;
use crate::garde::{tests as liste, REFUSED};

const COUPEE: &str = "Fonction désactivée dans la configuration.";
const MAITRE: &str = r#"{"format":"WAPTEXT-Master-2","appearance":{"format":"WAPTEXT-affichage","version":1,"display":{"theme":"dark","pane":"none"}}}"#;

fn fenetre() -> Controller<'static> {
    let mut host = Controller::new(Path::new("."), Launch::default());
    host.started = true;
    host
}
/// Une demande et tout ce que la page a reçu avant la réponse.
fn suivre(host: &mut Controller, v: Value) -> (Value, Vec<String>) {
    let (tx, rx) = std::sync::mpsc::channel();
    let texte = crate::answer(v.to_string(), host, &tx, &AtomicU8::new(0)).unwrap();
    drop(tx);
    (serde_json::from_str(&texte).unwrap(), rx.iter().collect())
}
fn dire(host: &mut Controller, v: Value) -> Value {
    suivre(host, v).0
}
fn studio(module: &str, form: Value) -> Value {
    json!({"action":"Studio","module":module,"form":form,"selected":[],"revision":0})
}
fn redemarrer(host: &mut Controller) -> Value {
    let r = dire(host, json!({"action":"Restart","target":"PC-ESSAI"}));
    assert_eq!(r["action"], "Confirmation", "{r}");
    json!({"action":"Decision","token":r["data"]["token"],"approved":true})
}

#[test]
fn chaque_famille_est_refusee_par_l_appel_direct() {
    let mut host = fenetre();
    host.read_only = true;
    for v in liste::refused_requests() {
        let (r, avant) = suivre(&mut host, v.clone());
        assert_eq!(r["ok"], false, "{v}");
        assert_eq!((&r["action"], &r["error"]), (&v["action"], &json!(REFUSED)));
        assert!(avant.is_empty() && host.pending.is_none(), "{v}");
    }
    // Une demande que personne n’a classée est refusée elle aussi.
    for v in [
        json!({"action":"Admin","op":"Nouvelle"}),
        studio("Annuaire", json!({"op":"prepareNouvelle"})),
        studio("Nouveau", json!({"op":"open"})),
    ] {
        assert_eq!(dire(&mut host, v)["error"], REFUSED);
    }
}

#[test]
fn aucune_lecture_permise_n_arme_de_confirmation() {
    for mut v in liste::permitted_requests() {
        let mut host = fenetre();
        let question = host.review(&mut v);
        assert!(!matches!(question, Ok(Some(_))), "{v}");
        assert!(host.pending.is_none(), "{v}");
    }
}

#[test]
fn les_lectures_locales_passent() {
    let mut host = fenetre();
    host.read_only = true;
    for v in [
        json!({"action":"Convert","text":"PC-01 PC-02"}),
        json!({"action":"SupervisionDemo"}),
        json!({"action":"Console","line":"hosts.filter status ERROR"}),
        json!({"action":"ResetLaps"}),
        studio("Annuaire", json!({"op":"open"})),
        studio("Interventions", json!({"op":"open"})),
        studio("Analyse", json!({"op":"apply"})),
        studio("Operations", json!({"op":"open"})),
        studio("Entreprise", json!({"op":"preview"})),
        studio("Lieux", json!({"op":"defaultPlaces"})),
        studio("Terrain", json!({"op":"open"})),
    ] {
        assert_ne!(dire(&mut host, v.clone())["error"], REFUSED, "{v}");
    }
}

#[test]
fn une_question_ouverte_ne_survit_ni_a_la_lecture_seule_ni_au_masquage() {
    for demande in [
        json!({"action":"ReadOnly","on":true}),
        json!({"action":"Mask"}),
    ] {
        let mut host = fenetre();
        let accord = redemarrer(&mut host);
        assert_eq!(dire(&mut host, demande.clone())["ok"], true, "{demande}");
        let r = dire(&mut host, accord);
        let perdue = "Aucune opération en attente de confirmation. Relisez l’état avant de recommencer.";
        assert_eq!(r["error"], perdue, "{demande}");
        // Le masquage laisse reposer la question, la lecture seule non.
        let r = dire(&mut host, json!({"action":"Restart","target":"PC-ESSAI"}));
        assert_eq!(r["ok"], demande["action"] == "Mask", "{demande}");
    }
}

/// Filet de sécurité. L’accord ne contourne pas le refus, même si la question
/// avait survécu au changement d’état.
#[test]
fn une_demande_confirmee_repasse_par_le_refus_central() {
    let mut host = fenetre();
    let accord = redemarrer(&mut host);
    host.read_only = true;
    let (r, avant) = suivre(&mut host, accord);
    assert_eq!((&r["action"], &r["error"]), (&json!("Restart"), &json!(REFUSED)));
    assert!(avant.is_empty());
}

#[test]
fn un_enregistrement_refuse_ne_bloque_ni_la_protection_ni_l_urgence() {
    // Le registre des essais refuse toute écriture.
    let mut host = fenetre();
    for on in [true, false, true] {
        let r = dire(&mut host, json!({"action":"ReadOnly","on":on}));
        assert_eq!((&r["ok"], &r["data"]["on"]), (&json!(true), &json!(on)));
        let avis = string(&r["data"]["warning"]);
        assert!(avis.starts_with("Choix valable jusqu’à la fermeture"), "{avis}");
        let r = dire(&mut host, json!({"action":"Restart","target":"PC-ESSAI"}));
        assert_eq!(r["error"] == REFUSED, on);
        host.pending = None;
    }
    for v in [json!({"action":"ReadOnly"}), json!({"action":"ReadOnly","on":"1"})] {
        assert_eq!(dire(&mut host, v)["ok"], false);
        assert!(host.read_only);
    }
}

#[test]
fn les_deux_cases_valent_dans_rust_sans_lever_une_protection_active() {
    let mut host = fenetre();
    host.disabled = json!(["readOnly", "mask", "comfort"]);
    for v in [
        json!({"action":"ReadOnly","on":true}),
        json!({"action":"Mask"}),
        json!({"action":"SaveStyle","style":{"mask":10}}),
        json!({"action":"SaveStyle","style":{"theme":"dark","density":"dense"}}),
        json!({"action":"SaveStyle","style":{"text":130}}),
        json!({"action":"SaveStyle","style":{"contrast":"high"}}),
    ] {
        assert_eq!(dire(&mut host, v.clone())["error"], COUPEE, "{v}");
    }
    assert!(!host.read_only);
    // Couper la case pendant la lecture seule ne rend pas les écritures.
    host.read_only = true;
    let r = dire(&mut host, json!({"action":"Restart","target":"PC-ESSAI"}));
    assert_eq!(r["error"], REFUSED);
    // La sortie reste toujours ouverte.
    assert_eq!(dire(&mut host, json!({"action":"ReadOnly","on":false}))["ok"], true);
    assert!(!host.read_only);
}

#[test]
fn masquer_efface_les_secrets_et_garde_le_travail() {
    let mut host = fenetre();
    host.fleet.push(json!({"post":"PC-ESSAI"}));
    host.directory.remember_secret("PC-ESSAI");
    let suivi = host.studio.book.begin(&json!({"action":"Rename"})).unwrap();
    host.studio.book.finish(suivi, None);
    // La lecture seule n’efface pas un secret affiché. Le masquage, si.
    dire(&mut host, json!({"action":"ReadOnly","on":true}));
    assert!(host.directory.remembers_secret());
    let r = dire(&mut host, json!({"action":"Mask"}));
    assert_eq!(r, json!({"action":"Mask","ok":true,"data":{"refresh":[]}}));
    assert!(!host.directory.remembers_secret());
    assert_eq!(host.fleet.len(), 1);
    let suivi = host.studio.book.run(&json!({"op":"pending"})).unwrap();
    assert!(string(&suivi["html"]).contains("Renommage"));
}

/// Un aperçu de lieux, d’organisation ou de réglages est à refaire.
#[test]
fn un_apercu_de_configuration_masque_ne_s_enregistre_plus() {
    if crate::master::dossier_portable(
        "controller::garde::un_apercu_de_configuration_masque_ne_s_enregistre_plus",
        MAITRE,
    )
    .is_none()
    {
        return;
    }
    for (module, apercu, suite) in [
        ("Lieux", json!({"op":"defaultPlaces"}), json!({"op":"applyPlaces"})),
        ("Entreprise", json!({"op":"auto"}), json!({"op":"confirm"})),
        (
            "Reglages",
            json!({"op":"preset","preset":"fleet","pane":"charts","theme":"light"}),
            json!({"op":"apply","key":"1","confirm":"1"}),
        ),
    ] {
        for masque in [true, false] {
            let mut host = Controller::new(Path::new("."), Launch::default());
            dire(&mut host, json!({"action":"Init"}));
            assert_eq!(dire(&mut host, studio(module, apercu.clone()))["ok"], true);
            if masque {
                let r = dire(&mut host, json!({"action":"Mask"}));
                assert_eq!(r["data"]["refresh"], json!([module]));
            }
            let r = dire(&mut host, studio(module, suite.clone()));
            assert_eq!(r["ok"], !masque, "{module} {masque} {r}");
        }
    }
}

#[test]
fn la_lecture_seule_portable_vaut_des_l_ouverture() {
    let Some(dossier) = crate::master::dossier_portable(
        "controller::garde::la_lecture_seule_portable_vaut_des_l_ouverture",
        MAITRE,
    ) else {
        return;
    };
    let fichier = || std::fs::read_to_string(dossier.join("WAPTEXT-Master.json")).unwrap();
    let ouvrir = || {
        let mut host = Controller::new(Path::new("."), Launch::default());
        let style = dire(&mut host, json!({"action":"Init"}))["data"]["style"].clone();
        (host, style)
    };
    let (mut host, style) = ouvrir();
    let origin = json!({"disabled":"portable","thresholds":"portable"});
    assert_eq!(style, json!({"theme":"dark","pane":"none","readOnly":false,"origin":origin}));
    let r = dire(&mut host, json!({"action":"ReadOnly","on":true}));
    assert_eq!(r["data"], json!({"on":true,"refresh":[]}));
    assert!(fichier().contains(r#""readOnly": true"#));
    // Une fenêtre lancée ensuite refuse dès sa première demande.
    let (mut host, style) = ouvrir();
    assert_eq!(style["readOnly"], true);
    let r = dire(&mut host, json!({"action":"Restart","target":"PC-ESSAI"}));
    assert_eq!(r["error"], REFUSED);
    let r = dire(&mut host, studio("Lieux", json!({"op":"applyPlaces"})));
    assert_eq!(r["error"], REFUSED);
    // L’affichage reste réglable, sans toucher à la protection.
    let r = dire(&mut host, json!({"action":"SaveStyle","style":{"theme":"light","mask":10}}));
    let attendu = json!({"theme":"light","pane":"none","readOnly":true,"mask":10,"origin":{"disabled":"portable","thresholds":"portable"}});
    assert_eq!(r["data"]["style"], attendu);
    let r = dire(&mut host, json!({"action":"SaveStyle","style":{"readOnly":false}}));
    assert_eq!(r["ok"], false);
    assert!(ouvrir().1["readOnly"] == true);
    // Au repos, le fichier redevient lisible par une version antérieure.
    dire(&mut host, json!({"action":"SaveStyle","style":{"mask":0}}));
    let r = dire(&mut host, json!({"action":"ReadOnly","on":false}));
    assert_eq!(r["data"], json!({"on":false,"refresh":[]}));
    assert!(!fichier().contains("readOnly") && !fichier().contains("mask"));
    assert_eq!(ouvrir().1["readOnly"], false);
}

#[test]
fn un_profil_importe_ou_reinitialise_ne_leve_ni_ne_pose_la_lecture_seule() {
    let Some(dossier) = crate::master::dossier_portable(
        "controller::garde::un_profil_importe_ou_reinitialise_ne_leve_ni_ne_pose_la_lecture_seule",
        MAITRE,
    ) else {
        return;
    };
    for actif in [true, false] {
        // Le fichier importé dit l’inverse de l’état en place.
        let fichier = json!({"format":"WAPTEXT-affichage","version":1,
            "display":{"theme":"light","pane":"none","readOnly":!actif,"mask":15}});
        std::fs::write(dossier.join("import.json"), fichier.to_string()).unwrap();
        for (form, delai) in [
            (json!({"op":"import","display":"1"}), json!(15)),
            (
                json!({"op":"preset","preset":"system","pane":"charts","theme":"light"}),
                json!(10),
            ),
            (json!({"op":"defaults","display":"1"}), Value::Null),
        ] {
            let mut host = Controller::new(Path::new("."), Launch::default());
            dire(&mut host, json!({"action":"Init"}));
            let depart = json!({"theme":"dark","pane":"none","mask":10});
            dire(&mut host, json!({"action":"SaveStyle","style":depart}));
            dire(&mut host, json!({"action":"ReadOnly","on":actif}));
            let r = dire(&mut host, studio("Reglages", form.clone()));
            assert_eq!(r["ok"], true, "{form} {r}");
            let r = dire(
                &mut host,
                studio("Reglages", json!({"op":"apply","key":"1","confirm":"1"})),
            );
            let style = &r["data"]["prefs"]["style"];
            assert_eq!(style["readOnly"], actif, "{form} {r}");
            assert_eq!(style["mask"], delai, "{form} {r}");
            assert_eq!(host.read_only, actif);
            assert_eq!(crate::master::appearance()["readOnly"] == true, actif, "{form}");
        }
    }
}
