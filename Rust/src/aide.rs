//! Guides livrés dans le dossier Aide et nouveautés de la version. La page nomme un guide de cette
//! liste, jamais un fichier. `distribution` fabrique les mêmes fichiers à partir des mêmes sources.
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Version et date écrites au pied de chaque guide. À changer avec les nouveautés, à chaque livraison.
pub const VERSION: &str = crate::menu::VERSION;
pub const DATE: &str = "01/01/2027";
pub const FOLDER: &str = "Aide";
/// Première page du dossier Aide : la liste des guides.
pub const CONTENTS: &str = "index";
/// Trois à cinq lignes, chacune avec l’endroit où regarder.
const NEWS: &[&str] = &[
    "Dans Serveur WAPT, contrôlez les droits du compte et consultez les sept cartes du serveur.",
    "Dans Comptes, choisissez « Relire mes droits déclarés » pour vérifier les changements sans vous reconnecter.",
    "Dans Droits et ACL, les rôles WAPT 2.7 se consultent en lecture seule. Les écritures de droits et de WADS restent bloquées sur cette version.",
    "Dans Écarts, filtrez les copies privées de l’annuaire par responsable après activation dans Fonctionnalités et nouvelle lecture.",
    "Activez « Deuxième fenêtre » dans les fonctionnalités pour détacher une fiche, la liste des postes ou le journal en lecture seule.",
];
const MISSING: &str =
    "Guide absent du dossier Aide. Extrayez de nouveau tout le ZIP portable, sans déplacer WAPTEXT.exe seul.";
const MAX: u64 = 4 * 1024 * 1024;

pub struct Guide {
    /// Nom du fichier produit, sans son extension.
    pub id: &'static str,
    pub source: &'static str,
    pub title: &'static str,
    pub about: &'static str,
    pub group: &'static str,
    /// Écrans pour lesquels ce guide est proposé en premier.
    pub pages: &'static str,
}
const fn guide(
    group: &'static str,
    id: &'static str,
    source: &'static str,
    title: &'static str,
    about: &'static str,
    pages: &'static str,
) -> Guide {
    Guide { id, source, title, about, group, pages }
}
pub const GUIDES: &[Guide] = &[
    guide("Pour commencer", "GUIDE", "GUIDE.txt", "Guide du technicien", "Démarrage, connexion et tour des écrans.", ""),
    guide("Pour commencer", "CONSOLE", "docs/CONSOLE.md", "Travailler dans la console", "Lectures, coupures, confirmations et lecture seule.", ""),
    guide("Pour commencer", "RECHERCHE-ET-LIENS", "docs/RECHERCHE-ET-LIENS.md", "Ctrl + K et liens", "Trouver une cible et la transmettre à un collègue.", ""),
    guide("Parc", "TABLEAU-DE-BORD", "docs/TABLEAU-DE-BORD.md", "Tableau de bord", "Lire les nombres, leur âge et leur source.", "Parc"),
    guide("Parc", "SUPERVISION", "docs/SUPERVISION.md", "Supervision et présentations", "Tableaux personnalisés, indicateurs et diapositives.", "Supervision"),
    guide("Parc", "SUIVRE-ET-PRESENTER", "docs/SUIVRE-ET-PRESENTER.md", "Suivre le parc et préparer une réunion", "Tendances, sites, alertes et préparation de la projection.", ""),
    guide("Parc", "POSTES", "docs/POSTES.md", "Postes", "Tableau, recherche, vues et aperçu.", "Postes"),
    guide("Parc", "FICHE-DU-POSTE", "docs/FICHE-DU-POSTE.md", "Fiche du poste", "Résumé, notes et remplacement d’un poste.", "Accueil Inventaire Traiter Remplacement"),
    guide("Parc", "AGIR-SUR-LE-POSTE", "docs/AGIR-SUR-LE-POSTE.md", "Agir sur un poste", "Diagnostics et gestes sur le poste choisi.", "Toolbox Ping Partage Reboot Service Cache Journaux"),
    guide("Parc", "CONNAITRE-LE-PARC", "docs/CONNAITRE-LE-PARC.md", "Connaître le parc", "Logiciels, correctifs, matériel, écarts et garanties.", "Analyse Applications Garanties"),
    guide("Parc", "CARTE", "docs/CARTE.md", "Sites et carte", "Classement des sites et carte.", "Terrain"),
    guide("Déploiement", "CAMPAGNES", "docs/CAMPAGNES.md", "Campagnes", "Panier d’installation, pilote et vagues.", "Lots deploiement Operations"),
    guide("Déploiement", "DEPLOYER", "docs/DEPLOYER.md", "Déployer sans surprise", "Dépôt privé, contrôle des cibles, campagnes et réinstallation.", "Depot wads"),
    guide("Déploiement", "SUIVI-REQUETES", "docs/SUIVI-REQUETES.md", "Suivi et requêtes", "Suivre un paquet et construire une requête WAPT.", "Requetes"),
    guide("Annuaire", "ANNUAIRE", "docs/ANNUAIRE.md", "Annuaire", "Unités, comptes, groupes, contrôleurs et supervision.", "Annuaire"),
    guide("Annuaire", "ANNUAIRE-AU-QUOTIDIEN", "docs/ANNUAIRE-AU-QUOTIDIEN.md", "L’annuaire au quotidien", "Comptes, groupes, rangement des postes, LAPS et corbeille.", "Renommer Interventions Ou Laps"),
    guide("Annuaire", "COMPTES-AD", "docs/COMPTES-AD.md", "Comptes de l’annuaire", "Priorités, corrections et options d’un compte.", ""),
    guide("Annuaire", "APPARTENANCES-AD", "docs/APPARTENANCES-AD.md", "Appartenances et retrait", "Groupes, liens et suppression contrôlée.", ""),
    guide("Annuaire", "COPIES-AD", "docs/COPIES-AD.md", "Copies et affectations", "Espace local, sauvegardes et comparaisons.", ""),
    guide("Annuaire", "MIGRATION-HORS-LIGNE", "docs/MIGRATION-HORS-LIGNE.md", "Importer un index hors ligne", "Reprendre un index déjà constitué.", ""),
    guide("Configuration", "CONFIGURATION", "docs/CONFIGURATION.md", "Serveur et configuration portable", "Connexion, comptes, sites et codes, fichier maître et réglages.", "Serveur acl ClientWapt Pack Entreprise Lieux Reglages Compte Menu"),
    guide("Configuration", "LIGNE-DE-COMMANDE", "docs/LIGNE-DE-COMMANDE.md", "Ligne de commande", "Console intégrée et waptext-cli.exe.", "Console"),
];

pub fn file(id: &str) -> String {
    format!("{FOLDER}/{id}.html")
}
/// Tous les fichiers du dossier Aide, dans l’ordre de la liste.
pub fn files() -> Vec<String> {
    std::iter::once(CONTENTS).chain(GUIDES.iter().map(|g| g.id)).map(file).collect()
}
/// Repère inscrit dans chaque page : il dit de quelle version vient le dossier Aide.
pub fn stamp() -> String {
    format!("<meta name=\"waptext\" content=\"{VERSION}\">")
}
/// Ce que la page montre. `news` manque quand cette version a déjà été vue.
pub(crate) fn init() -> Value {
    let guides: Vec<Value> = GUIDES
        .iter()
        .map(|g| json!({"id":g.id,"title":g.title,"about":g.about,"group":g.group,"pages":g.pages}))
        .collect();
    // Une préférence illisible ne ramène pas la carte à chaque ouverture.
    let fresh = crate::prefs::news_seen(None).is_ok_and(|seen| seen.as_deref() != Some(VERSION));
    json!({"version":VERSION,"date":DATE,"guides":guides,"news":NEWS,"fresh":fresh})
}
/// La carte est fermée : la version vue est celle du programme, jamais un texte de la page.
pub(crate) fn seen() -> Result<Value, String> {
    crate::prefs::news_seen(Some(VERSION))?;
    Ok(json!({"version":VERSION}))
}
fn locate(root: &Path, id: &str) -> Result<(PathBuf, bool), String> {
    if id != CONTENTS && !GUIDES.iter().any(|g| g.id == id) {
        return Err("Guide inconnu.".into());
    }
    let folder = root.join(FOLDER);
    let path = folder.join(format!("{id}.html"));
    // Un lien ou une jonction mènerait hors du dossier de WAPTEXT.
    let kind = |p: &Path| {
        let meta = std::fs::symlink_metadata(p).map_err(|_| MISSING)?;
        if crate::diagnostics::reparse(&meta) {
            return Err(MISSING);
        }
        Ok(meta)
    };
    if !kind(&folder)?.is_dir() || !kind(&path).is_ok_and(|m| m.is_file() && m.len() <= MAX) {
        return Err(MISSING.into());
    }
    let text = std::fs::read_to_string(&path).map_err(|_| MISSING)?;
    Ok((path, text.contains(&stamp())))
}
pub(crate) fn open(root: &Path, id: &str) -> Result<Value, String> {
    let (path, current) = locate(root, id)?;
    crate::desktop::launch(path.as_os_str(), "Impossible d’ouvrir le guide dans le navigateur par défaut.")?;
    Ok(json!({"current":current,"message":if current {
        "Guide ouvert dans le navigateur.".to_owned()
    } else {
        format!("Guide ouvert, mais il ne vient pas de la version {VERSION}. Extrayez de nouveau tout le ZIP portable.")
    }}))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn repository(name: &str) -> String {
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(name)).unwrap()
    }

    /// Une version publiée sans ses nouveautés afficherait celles d’avant.
    #[test]
    fn nouveautes_et_version_du_programme() {
        let (number, release) = env!("CARGO_PKG_VERSION").rsplit_once('.').unwrap();
        assert_eq!(VERSION, format!("{number}-{release}"));
        assert!((3..=5).contains(&NEWS.len()));
        assert!(NEWS.iter().all(|line| line.ends_with('.') && line.chars().count() <= 170));
        let date: Vec<_> = DATE.split('/').map(str::len).collect();
        assert_eq!(date, [2, 2, 4]);
    }

    #[test]
    fn chaque_guide_a_sa_source_et_chaque_ecran_un_seul_guide() {
        let page = repository("Rust/interface/index.html");
        let (mut ids, mut pages) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
        for g in GUIDES {
            assert!(!repository(g.source).is_empty() && ids.insert(g.id), "{}", g.id);
            assert!(g.id.bytes().all(|b| b.is_ascii_uppercase() || b == b'-'), "{}", g.id);
            for key in g.pages.split_whitespace() {
                assert!(pages.insert(key), "{key} a deux guides");
                assert!(page.contains(&format!("\n {key}:['")), "{key} n’est pas un écran");
            }
        }
        let catalogue = page.split_once("const pages={").unwrap().1.split_once("\n};").unwrap().0;
        let attendues: std::collections::BTreeSet<_> = catalogue
            .lines()
            .filter_map(|line| line.trim().split_once(":['").map(|(key, _)| key))
            .collect();
        assert!(!attendues.is_empty());
        assert_eq!(pages, attendues, "Chaque écran doit proposer son guide.");
    }

    /// Le ZIP a une liste fermée. Un guide ajouté ici s’ajoute aussi à la main dans ses deux contrôles.
    #[test]
    fn listes_du_zip_et_du_workflow() {
        for name in ["Tests/verifier-portable.py", ".github/workflows/windows.yml"] {
            let text = repository(name);
            for id in std::iter::once(CONTENTS).chain(GUIDES.iter().map(|g| g.id)) {
                assert!(text.contains(&format!("\"{id}\"")), "{id} absent de {name}");
            }
        }
    }

    #[test]
    fn seul_un_guide_de_la_liste_s_ouvre() {
        let dir = std::env::temp_dir().join(format!("wx-aide-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let root = dir.as_path();
        let folder = root.join(FOLDER);
        assert_eq!(open(root, "POSTES").unwrap_err(), MISSING);
        std::fs::create_dir_all(&folder).unwrap();
        assert_eq!(open(root, "POSTES").unwrap_err(), MISSING);
        std::fs::write(folder.join("POSTES.html"), stamp()).unwrap();
        assert_eq!(open(root, "POSTES").unwrap()["current"], true);
        let opened = || crate::desktop::LAUNCHED.take();
        assert_eq!(PathBuf::from(opened()), folder.join("POSTES.html"));
        std::fs::write(folder.join("POSTES.html"), stamp().replace(VERSION, "3.5-1")).unwrap();
        let old = open(root, "POSTES").unwrap();
        assert!(old["current"] == false && old["message"].as_str().unwrap().contains(VERSION));
        opened();
        // Un fichier présent mais hors liste, un chemin ou une adresse ne s’ouvrent jamais.
        std::fs::write(folder.join("AUTRE.html"), stamp()).unwrap();
        for id in ["AUTRE", "", "postes", "POSTES.html", "../Aide/POSTES", "Aide/POSTES", "https://example.invalid", "C:\\Windows\\x"] {
            assert_eq!(open(root, id).unwrap_err(), "Guide inconnu.", "{id}");
        }
        std::fs::create_dir(folder.join("CARTE.html")).unwrap();
        assert_eq!(open(root, "CARTE").unwrap_err(), MISSING);
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(folder.join("AUTRE.html"), folder.join("CONSOLE.html")).unwrap();
            assert_eq!(open(root, "CONSOLE").unwrap_err(), MISSING);
        }
        assert!(opened().is_empty(), "Un refus n’ouvre rien");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn la_carte_revient_a_chaque_version_puis_se_tait() {
        assert_eq!(init()["fresh"], true, "Aucune version vue");
        crate::prefs::news_seen(Some("3.5-28")).unwrap();
        assert_eq!(init()["fresh"], true, "Version vue différente");
        assert_eq!(seen().unwrap()["version"], VERSION);
        assert_eq!(init()["fresh"], false);
        // Les nouveautés restent consultables depuis Réglages.
        assert_eq!(init()["news"].as_array().unwrap().len(), NEWS.len());
    }
}
