//! Scénario 2 · Sauvegardes. Le banc garde les copies en mémoire. L’écriture
//! chiffrée sur disque est contrôlée par les essais Windows de `desk.rs`.
use super::*;

const MINUTE: Duration = Duration::from_secs(60);

/// Une donnée locale, puis une copie par heure et `max` copies conservées.
fn regler(c: &mut Console, max: &str) {
    c.brancher(&sous("OU=Postes"));
    c.voir(json!({"op":"deskBase"}));
    c.voir(json!({"op":"deskSettings"}));
    c.voir(json!({"op":"deskBackupSettings","backupEnabled":"true","backupMax":max,
        "backupHours":"1"}));
    c.voir(json!({"op":"deskBackupSettingsApply"}));
}
/// Natures et heures des copies, de la plus récente à la plus ancienne.
fn copies(c: &mut Console) -> Vec<(String, String)> {
    c.voir(json!({"op":"deskBackupList"}));
    let texte = c.bloc("Sauvegardes locales", 6000);
    let (_, liste) = texte.split_once("illisible(s)").expect("liste");
    let mut trouvees = Vec::new();
    for nature in ["Périodique", "Manuelle", "Protection avant restauration ou purge"] {
        for suite in liste.split(&format!("{nature} · ")).skip(1) {
            trouvees.push((nature.to_owned(), suite.chars().take(22).collect()));
        }
    }
    trouvees
}
fn nombre(copies: &[(String, String)], nature: &str) -> usize {
    copies.iter().filter(|c| c.0.starts_with(nature)).count()
}

#[test]
fn l_echeance_passe_dans_une_autre_vue_sans_retirer_une_protection() {
    let mut c = Console::ouvrir();
    regler(&mut c, "1");
    // Une copie manuelle garde le réglage. Sa restauration crée une protection.
    c.voir(json!({"op":"deskBackupCreate"}));
    c.voir(json!({"op":"deskBackupCreateApply"}));
    c.voir(json!({"op":"deskBackupRestore","key":"0"}));
    c.voir(json!({"op":"deskBackupRestoreApply"}));
    let depart = copies(&mut c);
    assert_eq!(nombre(&depart, "Protection"), 1);
    c.fiche(&accueil("Camille Exemple"));
    // Une minute avant l’échéance, rien ne bouge.
    for _ in 0..58 {
        c.patienter(MINUTE);
    }
    assert_eq!(copies(&mut c), depart);
    c.fiche(&accueil("Camille Exemple"));
    for _ in 0..3 {
        c.patienter(MINUTE);
    }
    // La fiche ouverte n’a pas été refermée par la copie.
    c.voir(json!({"op":"adFieldRead","field":"info"}));
    let une_heure = copies(&mut c);
    assert_eq!(nombre(&une_heure, "Périodique"), 1);
    assert_eq!(nombre(&une_heure, "Protection"), 1);
    // À l’échéance suivante, la copie périodique tourne, la protection reste.
    for _ in 0..62 {
        c.patienter(MINUTE);
    }
    let deux_heures = copies(&mut c);
    assert_eq!(nombre(&deux_heures, "Périodique"), 1);
    assert_eq!(nombre(&deux_heures, "Protection"), 1);
    assert_ne!(une_heure[0], deux_heures[0], "nouvelle copie");
}

#[test]
fn la_reouverture_rattrape_une_seule_copie() {
    let mut c = Console::ouvrir();
    // Sans rotation possible, chaque copie créée reste visible.
    regler(&mut c, "8");
    let avant = copies(&mut c);
    drop(c);
    crate::clock::avancer(Duration::from_secs(5 * 3600));
    let mut c = Console::rouvrir();
    let apres = copies(&mut c);
    assert_eq!(nombre(&apres, "Périodique"), nombre(&avant, "Périodique") + 1);
    // Une nouvelle ouverture dans la même heure n’ajoute rien.
    drop(c);
    crate::clock::avancer(10 * MINUTE);
    let mut c = Console::rouvrir();
    assert_eq!(copies(&mut c), apres);
}

#[test]
fn une_question_en_attente_repousse_la_copie_automatique() {
    let mut c = Console::ouvrir();
    regler(&mut c, "1");
    c.patienter(MINUTE);
    crate::clock::avancer(57 * MINUTE);
    let camille = accueil("Camille Exemple");
    c.fiche(&camille);
    c.voir(json!({"op":"prepareDirectoryEdit","field":"info","value":"Essai"}));
    let avant = crate::directory::desk::copies_locales();
    let question = c.demander(json!({"op":"directoryEdit"})).unwrap();
    // L’échéance tombe pendant que la question est affichée.
    for _ in 0..5 {
        c.patienter(MINUTE);
    }
    assert_eq!(crate::directory::desk::copies_locales(), avant);
    let _ = c.repondre(&question, false, "");
    c.patienter(MINUTE);
    assert_ne!(crate::directory::desk::copies_locales(), avant, "repoussée, pas perdue");
    assert_eq!(nombre(&copies(&mut c), "Périodique"), 1);
    assert_eq!(constat(&camille, "info"), ["Badge fictif"]);
}

#[test]
fn une_lecture_en_cours_repousse_la_copie_automatique() {
    let mut c = Console::ouvrir();
    regler(&mut c, "1");
    c.patienter(MINUTE);
    crate::clock::avancer(57 * MINUTE);
    let avant = crate::directory::desk::copies_locales();
    // Une lecture lente tient l’écran Annuaire quand l’échéance tombe.
    c.retenir();
    c.envoyer(Console::studio(json!({"op":"open"})));
    for _ in 0..5 {
        c.patienter(MINUTE);
    }
    assert!(c.relever().is_empty());
    assert_eq!(crate::directory::desk::copies_locales(), avant);
    c.reprendre();
    assert_eq!(c.relever()[0]["ok"], true);
    c.patienter(MINUTE);
    assert_ne!(crate::directory::desk::copies_locales(), avant, "repoussée, pas perdue");
}
