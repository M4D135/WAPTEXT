//! Scénario 1 · Index hors connexion.
use super::*;
use crate::directory::banc::fichiers;
use std::path::{Path, PathBuf};

const INCOMPATIBLE: &str = "Relevé précédent incompatible.";

fn commencer(c: &mut Console, unite: &str) {
    c.brancher(unite);
    c.voir(json!({"op":"deskScopeCensus"}));
    c.voir(json!({"op":"deskCensusStart"}));
}
fn complet(c: &Console) -> bool {
    c.page.contains("data-op=\"deskCensusSave\"")
}
fn classer(c: &mut Console) {
    assert!(complet(c), "recensement inachevé");
    c.voir(json!({"op":"deskCensusSave"}));
    c.voir(json!({"op":"deskCensusSaveApply"}));
}
pub(super) fn recenser(c: &mut Console, unite: &str) {
    commencer(c, unite);
    for _ in 0..20 {
        if !complet(c) {
            c.voir(json!({"op":"deskCensusResume"}));
        }
    }
    classer(c);
}
/// Dossier temporaire propre à un essai, retiré à la fin.
struct Dossier(PathBuf);
impl Dossier {
    fn nouveau(nom: &str) -> Self {
        let id = format!("waptext-recette-{nom}-{}", std::process::id());
        let dossier = std::env::temp_dir().join(id);
        std::fs::create_dir(&dossier).expect("dossier d’essai");
        Self(dossier)
    }
    fn fichier(&self, nom: &str) -> PathBuf {
        self.0.join(nom)
    }
}
impl Drop for Dossier {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn exporter(c: &mut Console, clef: &str, vers: &Path) -> Result<Value, String> {
    c.geste(json!({"op":"deskCensusExport","key":clef}))?;
    fichiers::choisir(Some(vers.to_owned()));
    c.geste(json!({"op":"deskCensusExportSave"}))?;
    let corps = std::fs::read_to_string(vers).expect("fichier créé");
    Ok(serde_json::from_str(&corps).expect("relevé"))
}
fn unites(releve: &Value) -> usize {
    releve["units"].as_array().expect("unités").len()
}

#[test]
fn un_ecart_designe_son_unite_puis_une_structure_changee_interdit_la_fusion() {
    let dossier = Dossier::nouveau("index");
    let postes = sous("OU=Postes");
    let mut c = Console::ouvrir();
    recenser(&mut c, &postes);
    // Un second compte recense la même branche après la modification d’un poste.
    let poste = sous("CN=P990001AA123001,OU=990_AA,OU=SITES,OU=WINDOWS 11,OU=Postes");
    annuaire::avec(|a| a.poser(&poste, "description", &["Guichet fictif"]));
    crate::clock::avancer(Duration::from_secs(600));
    c.compte(DELEGUE);
    recenser(&mut c, &postes);
    let partage = dossier.fichier("second-compte.json");
    let recu = exporter(&mut c, "survey", &partage).unwrap();
    assert_eq!(unites(&recu), 8);
    for prive in ["P990001", "990_AA", "Guichet", "wxdemo"] {
        assert!(!recu.to_string().contains(prive), "{prive}");
    }
    // Le premier compte ouvre ce relevé. Une seule unité diffère.
    c.utiliser("");
    c.voir(json!({"op":"deskIndex"}));
    fichiers::choisir(Some(partage.clone()));
    c.voir(json!({"op":"deskCensusOpen","key":"survey"}));
    let apercu = c.bloc("Fusionner le relevé privé de 8 unités", 900);
    assert!(apercu.contains("1 unités à relire avec votre compte"));
    assert!(apercu.contains("OU=990_AA") && !apercu.contains("OU=990_BB"));
    c.voir(json!({"op":"deskCensusPlanApply"}));
    c.voir(json!({"op":"deskCensusPlan","key":"survey"}));
    c.voir(json!({"op":"deskCensusPlanApply"}));
    c.voir(json!({"op":"deskCensusNext"}));
    c.voir(json!({"op":"deskCensusSyncApply"}));
    c.voir(json!({"op":"deskAudit"}));
    let ecarts = c.bloc("Rechercher un écart", 3000);
    assert!(ecarts.contains("0 nouveaux · 0 absents · 1 modifiés"), "{ecarts}");
    assert!(c.lignes("ad-copies").iter().any(|l| l.starts_with("P990001AA123001 Modifié ")), "{ecarts}");
    // La structure de la branche change ensuite.
    annuaire::avec(|a| {
        let sites = a.trouver(&sous("OU=SITES,OU=WINDOWS 11,OU=Postes")).unwrap();
        a.creer(sites, "OU", "990_CC", "organizationalUnit");
    });
    recenser(&mut c, &postes);
    assert!(c.texte().contains(INCOMPATIBLE));
    assert!(!c.page.contains(r#"data-op="deskCensusExport" data-key="survey""#));
    let fusion = dossier.fichier("fusion.json");
    let erreur = exporter(&mut c, "survey", &fusion).unwrap_err();
    assert!(erreur.starts_with(INCOMPATIBLE), "{erreur}");
    assert!(!fusion.exists());
    // Seule la copie locale reste exportable, avec la structure relue.
    let local = exporter(&mut c, "localSurvey", &dossier.fichier("local.json")).unwrap();
    assert_eq!(unites(&local), 9);
    fichiers::choisir(Some(partage));
    assert!(c.geste(json!({"op":"deskCensusOpen","key":"survey"})).is_err());
    assert!(ecritures().is_empty(), "aucune écriture dans l’annuaire");
}

#[test]
fn une_unite_ignoree_rend_le_releve_partiel_et_non_exportable() {
    let dossier = Dossier::nouveau("partiel");
    let mut c = Console::ouvrir();
    commencer(&mut c, &sous("OU=Postes"));
    for _ in 0..20 {
        if !complet(&c) {
            let ignorer = c.texte().contains("Prochaine unité · 990_BB");
            let op = if ignorer { "deskCensusSkip" } else { "deskCensusResume" };
            c.voir(json!({"op":op}));
        }
    }
    assert!(c.texte().contains("Une absence ne prouve aucune suppression."));
    classer(&mut c);
    let fichier = dossier.fichier("partiel.json");
    for clef in ["survey", "localSurvey"] {
        assert!(exporter(&mut c, clef, &fichier).is_err(), "{clef}");
    }
    assert!(!fichier.exists());
}

#[test]
fn une_coupure_conserve_les_etapes_deja_lues() {
    let mut c = Console::ouvrir();
    commencer(&mut c, &sous("OU=Postes"));
    c.voir(json!({"op":"deskCensusResume"}));
    let avant = c.bloc("Recensement en cours", 400);
    let relier = |oui| {
        annuaire::avec(|a| a.controleurs.iter_mut().for_each(|dc| dc.joignable = oui));
    };
    relier(false);
    assert!(c.geste(json!({"op":"deskCensusResume"})).is_err());
    relier(true);
    c.voir(json!({"op":"deskIndex"}));
    assert_eq!(c.bloc("Recensement en cours", 400), avant);
    c.voir(json!({"op":"deskCensusResume"}));
}
