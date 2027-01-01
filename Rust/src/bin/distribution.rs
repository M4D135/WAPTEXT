//! Maintenance du manifeste de distribution. N’exécute aucun fichier du paquet.
//! Fabrique aussi le dossier Aide, à partir des guides du dépôt.
#[path = "distribution/guides.rs"]
mod guides;
use ring::digest::{digest, SHA256};
use std::{collections::BTreeMap, env, fs, path::Path};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const FILES: &[&str] = &[
    "Licences-Rust.txt",
    "WAPTEXT.exe",
    "waptext-cli.exe",
    "Web/index.html",
    "WebView2/LICENSE.txt",
    "WebView2/NOTICE.txt",
    "WebView2Loader.dll",
    "wapt_tools.json",
];
const MANAGER: &str = "WAPTEXT-Gestion.exe";
fn sha(p: &Path) -> Result<String> {
    let data = fs::read(p)?;
    if data.is_empty() {
        return Err(format!("Fichier vide · {}", p.display()).into());
    }
    Ok(digest(&SHA256, &data)
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}
fn field(path: &Path, key: &str, value: &str, write: bool) -> Result<()> {
    let text = fs::read_to_string(path)?;
    let line = text
        .lines()
        .filter(|s| s.starts_with(key))
        .collect::<Vec<_>>();
    if line.len() != 1 {
        return Err(format!("Champ absent ou dupliqué · {key}").into());
    }
    let new = format!("{key}{value}");
    if line[0] != new {
        if !write {
            return Err(format!("Champ à actualiser · {key}").into());
        }
        fs::write(path, text.replacen(line[0], &new, 1))?
    }
    Ok(())
}
/// Le dossier Aide se refait en entier. Une page retirée de la liste n’y reste pas.
fn help(root: &Path, base: &Path, write: bool) -> Result<()> {
    let pages = guides::build(root)?;
    let folder = base.join(waptext::aide::FOLDER);
    if write {
        if folder.exists() {
            fs::remove_dir_all(&folder)?;
        }
        fs::create_dir_all(&folder)?;
        for (name, html) in &pages {
            fs::write(base.join(name), html)?;
        }
    }
    for (name, html) in &pages {
        if fs::read_to_string(base.join(name)).ok().as_ref() != Some(html) {
            return Err(format!("Guide à refaire avec --aide · {name}").into());
        }
    }
    if fs::read_dir(&folder)?.count() != pages.len() {
        return Err("Fichier inattendu dans le dossier Aide.".into());
    }
    Ok(())
}
fn check(mode: &str) -> Result<()> {
    if !matches!(mode, "--aide" | "--manifest" | "--finaliser" | "--verifier") {
        return Err("Choix attendu parmi --aide, --manifest, --finaliser et --verifier.".into());
    }
    let project = Path::new(env!("CARGO_MANIFEST_DIR"));
    let package = project.parent().unwrap().join("DEMO00-WaptExternalTools");
    let base = package.join("pack/WAPTEXT");
    help(project.parent().unwrap(), &base, matches!(mode, "--aide" | "--manifest"))?;
    if mode == "--aide" {
        println!("Dossier Aide refait. {} pages.", waptext::aide::files().len());
        return Ok(());
    }
    let files: Vec<String> = FILES.iter().map(|s| s.to_string()).chain(waptext::aide::files()).collect();
    let mut table = BTreeMap::new();
    for name in &files {
        table.insert(name.as_str(), sha(&base.join(name))?);
    }
    let file = project.join("dist-manifest.json");
    if mode == "--manifest" {
        fs::write(file, format!("{}\n", serde_json::to_string_pretty(&table)?))?;
        println!("Manifeste actualisé. Recompilez ensuite le gestionnaire.");
        return Ok(());
    }
    let old = fs::read_to_string(&file)?;
    if table != serde_json::from_str::<BTreeMap<&str, String>>(&old)? {
        return Err("Écart avec dist-manifest.json. Reprenez à l’étape --manifest.".into());
    }
    let manager = base.join(MANAGER);
    let binary = fs::read(&manager)?;
    if !binary.windows(old.len()).any(|x| x == old.as_bytes()) {
        return Err("Le gestionnaire doit être recompilé avec le manifeste courant.".into());
    }
    let update = mode == "--finaliser";
    let mut size = fs::metadata(&manager)?.len();
    for f in &files {
        size += fs::metadata(base.join(f))?.len()
    }
    field(
        &package.join("setup.py"),
        "WX_SHA256 = ",
        &format!("'{}'", sha(&manager)?),
        update,
    )?;
    field(
        &package.join("WAPT/control"),
        "installed_size    : ",
        &size.to_string(),
        update,
    )?;
    println!("Distribution vérifiée. {} fichiers, {size} octets.", files.len() + 1);
    Ok(())
}
fn main() -> Result<()> {
    check(&env::args().nth(1).unwrap_or("--verifier".into()))
}
#[cfg(test)]
mod tests {
    #[test]
    fn coherent() {
        if std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../DEMO00-WaptExternalTools")
            .is_dir()
        {
            super::check("--verifier").unwrap()
        }
    }
}
