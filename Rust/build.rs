use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::Command,
};

// Seuls les chemins du paquet et des guides énumérés ici peuvent apparaître dans les include_bytes! du setup.
// Contrôler les entrées avant canonicalize, qui suivrait les liens et jonctions.
pub(crate) const FILES: [&str; 32] = [
    "Licences-Rust.txt",
    "WAPTEXT-Gestion.exe",
    "WAPTEXT.exe",
    "Web/index.html",
    "WebView2/LICENSE.txt",
    "WebView2/NOTICE.txt",
    "WebView2Loader.dll",
    "waptext-cli.exe",
    "wapt_tools.json",
    "Aide/index.html",
    "Aide/GUIDE.html",
    "Aide/CONSOLE.html",
    "Aide/RECHERCHE-ET-LIENS.html",
    "Aide/TABLEAU-DE-BORD.html",
    "Aide/SUPERVISION.html",
    "Aide/SUIVRE-ET-PRESENTER.html",
    "Aide/POSTES.html",
    "Aide/FICHE-DU-POSTE.html",
    "Aide/AGIR-SUR-LE-POSTE.html",
    "Aide/CONNAITRE-LE-PARC.html",
    "Aide/CARTE.html",
    "Aide/CAMPAGNES.html",
    "Aide/DEPLOYER.html",
    "Aide/SUIVI-REQUETES.html",
    "Aide/ANNUAIRE.html",
    "Aide/ANNUAIRE-AU-QUOTIDIEN.html",
    "Aide/COMPTES-AD.html",
    "Aide/APPARTENANCES-AD.html",
    "Aide/COPIES-AD.html",
    "Aide/MIGRATION-HORS-LIGNE.html",
    "Aide/CONFIGURATION.html",
    "Aide/LIGNE-DE-COMMANDE.html",
];

fn invalid() -> io::Error {
    io::Error::other("Distribution incomplète ou inattendue. Vérifiez les fichiers du paquet et du dossier Aide, sans liens ni jonctions.")
}

fn plain(path: &Path) -> io::Result<fs::Metadata> {
    let meta = fs::symlink_metadata(path)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err(invalid());
        }
    }
    if meta.is_symlink() {
        return Err(invalid());
    }
    Ok(meta)
}

pub(crate) fn checked_payload(base: &Path) -> io::Result<PathBuf> {
    if base.as_os_str().is_empty() {
        return Err(invalid());
    }
    let base = env::current_dir()?.join(base);
    for ancestor in base.ancestors().collect::<Vec<_>>().into_iter().rev() {
        if !plain(ancestor)?.is_dir() {
            return Err(invalid());
        }
    }
    let mut remaining = FILES
        .map(PathBuf::from)
        .into_iter()
        .collect::<std::collections::BTreeSet<_>>();
    for dir in ["", "Web", "WebView2", "Aide"] {
        let folder = base.join(dir);
        if !plain(&folder)?.is_dir() {
            return Err(invalid());
        }
        for item in folder.read_dir()? {
            let item = item?;
            let relative = Path::new(dir).join(item.file_name());
            let meta = plain(&item.path())?;
            if meta.is_dir()
                && ["Web", "WebView2", "Aide"]
                    .iter()
                    .any(|name| relative == Path::new(name))
            {
                continue;
            }
            if !meta.is_file() || meta.len() == 0 || !remaining.remove(&relative) {
                return Err(invalid());
            }
        }
    }
    if !remaining.is_empty() {
        return Err(invalid());
    }
    base.canonicalize()
}

fn main() {
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-env-changed=WAPTEXT_PAYLOAD");
    let mut payload = String::from("const PAYLOAD:&[(&str,&[u8])]=&[\n");
    if let Some(base) = env::var_os("WAPTEXT_PAYLOAD") {
        let base = checked_payload(Path::new(&base)).expect("WAPTEXT_PAYLOAD refusé");
        println!("cargo:rerun-if-changed={}", base.display());
        for rel in FILES {
            let p = base.join(rel);
            payload += &format!("({:?},include_bytes!({:?})),\n", rel, p.to_str().unwrap());
        }
    }
    payload += "];\n";
    std::fs::write(dir.join("payload.rs"), payload).unwrap();
    println!("cargo:rerun-if-changed=waptext.ico");
    println!("cargo:rerun-if-changed=waptext.rc");
    println!("cargo:rerun-if-changed=waptext-cli.rc");
    let target = env::var("TARGET").unwrap();
    if !target.contains("windows") {
        return;
    }
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let gnu = target.ends_with("gnu");
    println!("cargo:rerun-if-changed=installer.rc");
    println!("cargo:rerun-if-changed=installer.manifest");
    println!("cargo:rerun-if-changed=manager.rc");
    for bin in ["waptext", "installer", "manager", "waptext-cli"] {
        let rc = format!("{bin}.rc");
        let out = dir.join(format!("{bin}.{}", if gnu { "o" } else { "res" }));
        let status = if gnu {
            let tool = env::var("WINDRES").unwrap_or_else(|_| {
                if cfg!(windows) {
                    "windres".into()
                } else {
                    "x86_64-w64-mingw32-windres".into()
                }
            });
            Command::new(tool)
                .args(["-i", &rc, "-O", "coff", "-o"])
                .arg(&out)
                .status()
        } else {
            Command::new("rc.exe")
                .args(["/nologo", "/fo"])
                .arg(&out)
                .arg(&rc)
                .status()
        };
        assert!(status
            .expect("Compilateur de ressources Windows absent")
            .success());
        println!("cargo:rustc-link-arg-bin={bin}={}", out.display());
        if !gnu && bin == "installer" {
            println!("cargo:rustc-link-arg-bin=installer=/MANIFEST:NO");
        }
    }
}
