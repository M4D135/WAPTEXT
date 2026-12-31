//! Lectures réelles de la machine Windows qui compile, par les mêmes chemins que la console.
//! Rien n’est modifié et aucun autre poste n’est contacté. Sans WX_WINDOWS_REEL, ces essais
//! ne font rien : un poste de travail n’est jamais lu par surprise.
use super::*;
use serde_json::json;

fn permis() -> bool {
    std::env::var_os("WX_WINDOWS_REEL").is_some()
}
fn lire(action: &str, kind: &str) -> Res<Value> {
    // Le vrai nom : une lecture par WMI refuse un poste qui en annonce un autre.
    let nom = std::env::var("COMPUTERNAME").unwrap();
    let v = json!({"action":action,"kind":kind,"target":nom});
    let rendu = run(&v, None, &|| false, &mut |_| ());
    let texte = match &rendu {
        Ok(v) => v.to_string(),
        Err(e) => format!("REFUS {e}"),
    };
    println!("reel · {action} {kind} · {}", texte.chars().take(1400).collect::<String>());
    rendu
}
/// Un état connu de la page, et au moins une ligne réellement lue.
fn lignes(v: &Value) {
    let lignes = v["lines"].as_array().or(v["rows"].as_array()).unwrap();
    assert!(!lignes.is_empty());
    let etat = |l: &Value| l["state"].as_str().unwrap_or("").to_owned();
    for l in lignes {
        assert!(matches!(etat(l).as_str(), "ok" | "warn" | "bad" | "unknown" | "info"), "{l}");
    }
    assert!(lignes.iter().any(|l| etat(l) != "unknown"), "{v}");
}

#[test]
fn les_services_de_cette_machine_se_lisent() {
    if permis() {
        let v = lire("Services", "").unwrap();
        let noms = v["services"].as_array().unwrap();
        assert!(noms.iter().any(|s| s["name"] == "Spooler"), "{v}");
    }
}
#[test]
fn la_file_d_impression_se_lit_meme_vide() {
    if permis() {
        assert!(lire("PrintJobs", "").unwrap()["jobs"].is_array());
    }
}
#[test]
fn la_protection_se_lit_en_partie_au_moins() {
    if permis() {
        lignes(&lire("Protection", "").unwrap());
    }
}
#[test]
fn les_profils_comptent_celui_qui_lance_l_essai() {
    if permis() {
        let v = lire("Profiles", "").unwrap();
        assert!(v["total"].as_u64() >= Some(1) && v["loaded"].as_u64() >= Some(1), "{v}");
    }
}
#[test]
fn les_plantages_se_lisent_dans_le_journal_de_windows() {
    if permis() {
        assert!(lire("Crashes", "").unwrap()["rows"].is_array());
    }
}
#[test]
fn le_controle_rapide_rend_toutes_ses_lignes() {
    if permis() {
        lignes(&lire("QuickCheck", "").unwrap());
    }
}
#[test]
fn chaque_diagnostic_rend_un_texte() {
    if permis() {
        let mut muets = vec![];
        for kind in [
            "Disques", "Batterie", "Impression", "Correctifs", "Pilotes", "WindowsUpdate", "Memoire",
            "Materiel", "Horloge", "Profils", "Reseau", "Fiabilite",
        ] {
            let lu = lire("Diagnostic", kind);
            if !lu.is_ok_and(|v| v["text"].as_str().is_some_and(|t| !t.trim().is_empty())) {
                muets.push(kind);
            }
        }
        assert!(muets.is_empty(), "{muets:?}");
    }
}
/// Hors domaine, ces lectures peuvent refuser. Le refus doit rester une phrase, pas un code nu.
#[test]
fn hors_domaine_un_refus_reste_une_phrase() {
    if permis() {
        for action in ["Policies", "Sessions", "Trust", "Admins", "Cache", "Journaux"] {
            if let Err(e) = lire(action, "") {
                assert!(e.contains(' ') && e.ends_with('.'), "{action} : {e}");
            }
        }
    }
}
/// Les gestes ne visent jamais le PC de la console : refusés avant toute connexion.
#[test]
fn aucun_geste_ne_part_vers_cette_machine() {
    if permis() {
        for action in [
            "Restart", "StartService", "RestartService", "ChangeService", "DropPrintJob",
            "RefreshPolicies", "PurgeCache", "PlanRestart", "CloseSession", "SessionMessage",
        ] {
            assert_eq!(lire(action, "").unwrap_err(), LOCAL, "{action}");
        }
    }
}
