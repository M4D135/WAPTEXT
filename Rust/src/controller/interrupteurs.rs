//! Une case de Fonctionnalités vaut la même chose dans la page et dans Rust. Les lignes viennent de
//! `features.js` lui-même : une fonction ajoutée d’un seul côté fait échouer ces essais.
use super::*;
use crate::garde::tests::{REFUSED_ACTIONS, REFUSED_ADMIN, REFUSED_STUDIO};
use std::collections::BTreeMap;

const PAGE: &str = include_str!("../../interface/features.js");
/// Écritures sans case, avec leur raison.
const LIBRES: [(&str, &str); 2] = [
    ("CancelRestart", "Un compte à rebours déjà lancé garde toujours son bouton d’annulation."),
    ("Admin.SetupTLS", "Sans certificat accepté, aucune connexion : ce n’est pas une fonction au choix."),
];
/// Lectures que la page coupe et que Rust refuse plus loin que `review`, ou autrement, avec leur raison.
const AILLEURS: [&str; 6] = [
    // Partagée avec la chronologie : les deux cases doivent être éteintes.
    "Crashes",
    // Refusés au moment de lire ou d’écrire, essayés avec leur propre écran.
    "KeptFleet", "ExportTable", "LastView",
    // Aucun accès au serveur, à l’annuaire ni au poste : un lien copié, l’historique de cette fenêtre.
    "Link", "ConsoleHistory",
];

fn between<'a>(text: &'a str, from: &str, to: &str) -> &'a str {
    let start = text.find(from).unwrap_or_else(|| panic!("{from}")) + from.len();
    &text[start..start + text[start..].find(to).expect("fin de la table")]
}
/// Opération et fonction qui la coupe. Comme dans la page, la dernière ligne gagne.
fn owners() -> BTreeMap<&'static str, &'static str> {
    let mut out = BTreeMap::new();
    let native: Vec<_> = between(PAGE, "const nativePages={", "};").split('\'').collect();
    for pair in native.chunks_exact(2) {
        let key = pair[0].trim_matches(|c: char| !c.is_ascii_alphanumeric());
        out.extend(pair[1].split(' ').map(|op| (op, key)));
    }
    for line in between(PAGE, "const controls=[", "\n ];").lines().filter(|l| l.starts_with("  ['")) {
        let cells: Vec<_> = line.split('\'').collect();
        if let Some(ops) = cells.get(9) {
            out.extend(ops.split(' ').filter(|op| !op.is_empty()).map(|op| (op, cells[3])));
        }
    }
    assert!(out.len() > 150, "{} opérations lues", out.len());
    out
}
/// La fonction et tout ce dont elle dépend.
fn chain(key: &str) -> Vec<&str> {
    let mut out = vec![key];
    let mut i = 0;
    while i < out.len() {
        for (parent, list) in prefs::PARENTS {
            if list.contains(&out[i]) && !out.contains(parent) {
                out.push(parent);
            }
        }
        i += 1;
    }
    out
}
fn refused(off: &[&str], request: &Value) -> bool {
    let mut host = Controller::new(Path::new("."), Launch::default());
    host.started = true;
    host.disabled = json!(off);
    let answer = host.review(&mut request.clone());
    let no = answer.as_ref().is_err_and(|e| e == OFF);
    assert!(!no || host.pending.is_none(), "{request}");
    no
}
fn studio(module: &str, op: &str) -> Value {
    json!({"action":"Studio","module":module,"form":{"op":op},"selected":[],"revision":0})
}

#[test]
fn la_page_et_rust_ont_les_memes_dependances() {
    let page: BTreeMap<String, Vec<String>> = serde_json::from_str(between(PAGE, "/*parents*/", "/*parents*/")).unwrap();
    let here: BTreeMap<String, Vec<String>> =
        prefs::PARENTS.iter().map(|(k, list)| ((*k).to_owned(), list.iter().map(|s| (*s).to_owned()).collect())).collect();
    assert_eq!(page, here);
    // Une fonction qui dépendrait d’elle-même ne finirait jamais de se couper.
    for (key, _) in prefs::PARENTS {
        for (parent, list) in prefs::PARENTS {
            assert!(!(chain(key).contains(parent) && list.contains(parent)), "{parent}");
            assert!(!(parent != key && chain(key).contains(parent) && chain(parent).contains(key)), "{key} {parent}");
        }
    }
    assert!(prefs::cut(&json!(["Annuaire"]), "adShare") && !prefs::cut(&json!(["adShare"]), "Annuaire"));
}

#[test]
fn chaque_ecriture_coupee_dans_les_reglages_est_refusee_par_rust() {
    let owners = owners();
    let mut writes: Vec<(String, Value)> = Vec::new();
    writes.extend(REFUSED_ACTIONS.iter().map(|a| ((*a).to_owned(), json!({"action":a,"target":"PC-1"}))));
    writes.extend(REFUSED_ADMIN.iter().map(|op| (format!("Admin.{op}"), json!({"action":"Admin","op":op,"uuid":"x"}))));
    let mut missing = Vec::new();
    for (name, request) in writes {
        if LIBRES.iter().any(|(free, _)| *free == name) {
            continue;
        }
        let found = match name.as_str() {
            "Admin.WadsSave" => Some("wads"),
            _ => owners.get(name.as_str()).copied(),
        };
        let Some(owner) = found else {
            missing.push(format!("{name} : aucune fonction"));
            continue;
        };
        missing.extend(chain(owner).into_iter().filter(|key| !refused(&[key], &request)).map(|key| format!("{name} sans {key}")));
        if refused(&[], &request) {
            missing.push(format!("{name} refusée sans raison"));
        }
    }
    for (module, ops) in REFUSED_STUDIO {
        for op in *ops {
            let request = studio(module, op);
            let owner = owners.get(format!("Studio.{op}").as_str()).copied().unwrap_or(module);
            let keys = chain(owner).into_iter().chain([*module]);
            missing.extend(keys.filter(|key| !refused(&[key], &request)).map(|key| format!("{op} sans {key}")));
            if refused(&[], &request) {
                missing.push(format!("{op} refusée sans raison"));
            }
        }
    }
    // Le même envoi a une case par action.
    for op in ["install", "remove", "auditPackage", "audit", "update", "upgrade"] {
        let request = json!({"action":"Admin","op":"Deploy","operation":op});
        let own = format!("deploy.{op}");
        missing.extend(chain(&own).into_iter().filter(|key| !refused(&[key], &request)).map(|key| format!("{own} sans {key}")));
        assert!(!refused(&["deploy.autre"], &request));
    }
    assert!(missing.is_empty(), "{missing:#?}");
}

#[test]
fn chaque_lecture_coupee_dans_les_reglages_est_refusee_par_rust() {
    let mut missing = Vec::new();
    for (name, key) in owners() {
        if AILLEURS.contains(&name) || name == "Studio.background" {
            continue;
        }
        let request = match name.split_once('.') {
            Some(("Studio", op)) => {
                let module = chain(key).into_iter().find(|k| matches!(*k, "Annuaire" | "Lieux" | "Pack" | "Operations"));
                let module = match key {
                    "certDates" => "ClientWapt",
                    "print" | "slidePages" | "siteCauses" | "siteTouches" | "signalLot" => "Terrain",
                    "Traiter" => "Annuaire",
                    "Interventions" => key,
                    _ => module.unwrap_or_else(|| panic!("{name} · {key}")),
                };
                studio(module, op)
            }
            Some((action, op)) => json!({"action":action,"op":op,"arg":"x"}),
            None => json!({"action":name,"target":"PC-1"}),
        };
        missing.extend(chain(key).into_iter().filter(|k| !refused(&[k], &request)).map(|k| format!("{name} sans {k}")));
    }
    assert!(missing.is_empty(), "{missing:#?}");
    let mut background = studio("Terrain", "");
    background["form"]["background"] = json!("plan");
    for key in chain("mapOnline") {
        assert!(refused(&[key], &background), "{key}");
    }
}

/// Le réglage enregistré garde les seules cases décochées. Rust en déduit le reste.
#[test]
fn couper_une_fonction_coupe_celles_qui_en_dependent() {
    let mut host = Controller::new(Path::new("."), Launch::default());
    host.suivre(&mut json!({}));
    assert_eq!(host.disabled, json!(prefs::OPTIONAL));
    let mut style = json!({"disabled":["send"]});
    host.suivre(&mut style);
    assert!(host.off("send") && host.off("deploy.install") && !host.off("deploiement"));
    assert!(style["origin"]["disabled"].is_string() && style["readOnly"] == false);
}

/// Un préréglage appliqué s’écrit dans le fichier maître et vaut pour la fenêtre suivante.
#[test]
fn les_cases_et_les_seuils_s_ecrivent_dans_le_fichier_maitre() {
    let Some(dossier) = crate::master::dossier_portable(
        "controller::interrupteurs::les_cases_et_les_seuils_s_ecrivent_dans_le_fichier_maitre",
        r#"{"format":"WAPTEXT-Master-2","server":"https://demo.invalid"}"#,
    ) else {
        return;
    };
    let (tx, _rx) = std::sync::mpsc::channel();
    let flag = AtomicU8::new(0);
    let ask = |host: &mut Controller, v: Value| serde_json::from_str::<Value>(&host.handle(v, &tx, &flag)).unwrap();
    let mut host = Controller::new(Path::new("."), Launch::default());
    ask(&mut host, json!({"action":"Init"}));
    let save = |style: Value| json!({"action":"SaveStyle","style":style});
    // Un seuil hors bornes ne touche à rien.
    let before = std::fs::read_to_string(dossier.join("WAPTEXT-Master.json")).unwrap();
    assert_eq!(ask(&mut host, save(json!({"thresholds":{"contact":0}})))["ok"], false);
    assert_eq!(std::fs::read_to_string(dossier.join("WAPTEXT-Master.json")).unwrap(), before);
    assert_eq!(ask(&mut host, save(json!({"disabled":["Toolbox","send"]})))["ok"], true);
    assert_eq!(ask(&mut host, save(json!({"thresholds":{"contact":45}})))["ok"], true);
    let file: Value = serde_json::from_str(&std::fs::read_to_string(dossier.join("WAPTEXT-Master.json")).unwrap()).unwrap();
    assert_eq!(file["appearance"]["display"]["disabled"], json!(["Toolbox", "send"]), "{file}");
    assert_eq!(file["appearance"]["display"]["thresholds"], json!({"contact":45}));
    // L’origine se dit à l’écran, elle ne s’écrit pas.
    assert!(!file.to_string().contains("origin"));
    let mut next = Controller::new(Path::new("."), Launch::default());
    let style = ask(&mut next, json!({"action":"Init"}))["data"]["style"].clone();
    assert_eq!((&style["thresholds"], &style["origin"]["disabled"]), (&json!({"contact":45}), &json!("portable")));
    let no = ask(&mut next, json!({"action":"Admin","op":"Deploy","operation":"install"}));
    assert_eq!((&no["ok"], &no["error"]), (&json!(false), &json!(OFF)));
}
