//! Assemble la WebView livrée à partir des modules du dossier interface.
//! Par défaut, la commande vérifie l'identité du fichier embarqué sans écrire.
use std::{fs, path::Path};

const MODULES: &[&str] = &[
    "messages",
    "formats",
    "tableau",
    "controle",
    "mesures",
    "recherche",
    "seuils",
    "analyses",
    "support",
    "eligibilite",
    "logiciels",
    "correctifs",
    "champs",
    "filtres",
    "impression",
    "source",
    "etendu",
    "bulle",
    "fraicheur",
    "couleurs",
    "barre",
    "coupure",
    "picker",
    "matching",
    "criteres",
    "definitions",
    "dashboard",
    "graphiques",
    "api-catalog",
    "droits",
    "query-builder",
    "requetes",
    "panneau",
    "atelier",
    "catalogue",
    "console",
    "postes",
    "parc",
    "serveur",
    "erreurs",
    "attente",
    "preenvoi",
    "bilan",
    "conformite",
    "pilotage",
    "campagnes",
    "recus",
    "imaging",
    "permissions",
    "roles",
    "panorama",
    "resume",
    "regles",
    "seuils-widgets",
    "indicateurs",
    "versions",
    "avant",
    "mural",
    "anonyme",
    "partage",
    "tableaux",
    "supervision",
    "presentation",
    "gestes",
    "actions",
    "applications",
    "paquet",
    "profils",
    "vues",
    "apercu",
    "bilans",
    "largeur",
    "menus",
    "poste",
    "depart",
    "serie",
    "outils",
    "bitlocker",
    "ping",
    "maintenance",
    "tracking",
    "echecs",
    "listes",
    "deploiement",
    "inventaire",
    "acces",
    "pesto",
    "constats",
    "chronologie",
    "historique",
    "fiche",
    "fiche-resume",
    "note",
    "ticket",
    "carnet",
    "rapprochement",
    "ecarts",
    "garanties",
    "comparer",
    "menu-wapt",
    "lieux",
    "maitre",
    "etat",
    "aide",
    "comparaison",
    "sortie",
    "dossier",
    "remplacer",
    "remplacement",
    "qualite",
    "verbes",
    "comptes",
    "liens",
    "rapide",
    "theme",
    "confort",
    "raccourcis",
    "clavier",
    "nav",
    "prereglages",
    "features",
    "reglage-seuils",
    "garde",
    "conserve",
    "veille",
    "jours",
    "chaleur",
    "comparatif",
    "lundi",
    "retour",
    "reprise",
    "ad-selection",
    "collage",
    "ad-desk",
    "volets",
    "taches",
    "demonstration",
    "seconde",
    "bureau",
];

fn read(p: &Path) -> Result<String, String> {
    let source = fs::read_to_string(p).map_err(|e| format!("{} · {e}", p.display()))?;
    Ok(source.trim_start_matches('\u{feff}').replace("\r\n", "\n"))
}

fn assemble(root: &Path) -> Result<String, String> {
    let template = read(&root.join("index.html"))?;
    if template.matches("</body>").count() != 1 {
        return Err("Modèle de page incorrect.".into());
    }
    let template = template.replace("/* NAVIGATION */", &read(&root.join("nav.css"))?);
    let mut scripts = vec![];
    for (i, m) in MODULES.iter().enumerate() {
        // Un module chargé deux fois pose deux fois ses écouteurs, sans rien signaler à l’écran.
        if MODULES[..i].contains(m) {
            return Err(format!("Module chargé deux fois · {m}"));
        }
        let code = read(&root.join(format!("{m}.js")))?;
        if code.is_empty() || code.to_ascii_lowercase().contains("</script>") {
            return Err(format!("Module invalide · {m}"));
        }
        scripts.push(code);
    }
    Ok(template.replace(
        "</body>",
        &format!("<script>\n{}\n</script>\n</body>", scripts.join("\n")),
    ))
}

fn main() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let target = dir.join("../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html");
    let result = assemble(&dir.join("interface"))?;
    match std::env::args().nth(1).as_deref() {
        Some("--ecrire") => {
            fs::write(&target, result).map_err(|e| e.to_string())?;
            println!("Interface assemblée. Reconstruisez le gestionnaire et le paquet avant la signature.");
        }
        None if result == read(&target)? => {
            println!("Interface conforme aux {} modules.", MODULES.len())
        }
        None => {
            return Err("Écart avec l’interface livrée. Pour actualiser, ajoutez --ecrire.".into())
        }
        _ => return Err("Option inconnue.".into()),
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    #[test]
    fn identity() {
        let dir = super::Path::new(env!("CARGO_MANIFEST_DIR"));
        let target = dir.join("../DEMO00-WaptExternalTools/pack/WAPTEXT/Web/index.html");
        assert!(super::assemble(&dir.join("interface")).unwrap() == super::read(&target).unwrap());
    }
}
