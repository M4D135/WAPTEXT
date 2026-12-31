//! Bureau à distance : l’outil de Windows s’ouvre avec le nom du poste.
//! WAPTEXT ne transmet aucun identifiant. C’est Windows qui demande l’identité.
use super::*;

/// Arguments de `mstsc.exe`. Le nom a déjà passé `checked_target`.
fn plan(name: &str) -> Res<(String, String)> {
    // Un argument ne doit jamais pouvoir se lire comme une option de l’outil. Le message dit ce
    // qui est lancé ici : l’outil n’annonce pas l’ouverture de la session.
    if name.is_empty() || !name.bytes().all(|c| c.is_ascii_alphanumeric() || b"-.".contains(&c)) || name.starts_with(['-', '.']) {
        return Err(INVALID.into());
    }
    Ok((format!("/v:{name}"), format!("Bureau à distance lancé pour {name}. Windows demande l’identité.")))
}
pub(super) fn open(name: &str) -> Res<Value> {
    let (arg, message) = plan(name)?;
    launch("mstsc.exe", &arg)?;
    Ok(json!({"message":message}))
}
#[cfg(not(windows))]
fn launch(_: &str, _: &str) -> Res<()> {
    Err(WINDOWS.into())
}
#[cfg(windows)]
fn launch(file: &str, arg: &str) -> Res<()> {
    use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
    const FAILED: &str = "Ouverture de l’outil Windows impossible.";
    let mut buf = [0u16; 1024];
    let len = unsafe { GetSystemDirectoryW(Some(&mut buf)) } as usize;
    if len == 0 || len >= buf.len() {
        return Err(FAILED.into());
    }
    // Chemin complet du dossier système : jamais un programme du même nom trouvé ailleurs.
    let dir = std::path::PathBuf::from(String::from_utf16(&buf[..len]).map_err(|_| FAILED)?);
    let path = dir.join(file);
    if !dir.is_absolute() || !path.is_file() {
        return Err(format!("{file} est absent de ce PC. Installez l’outil Windows correspondant."));
    }
    std::process::Command::new(path).arg(arg).current_dir(dir).spawn().map_err(|_| FAILED)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn la_ligne_de_commande_ne_contient_que_le_nom_du_poste() {
        let (arg, message) = plan("PC-01.wxdemo.local").unwrap();
        assert_eq!(arg, "/v:PC-01.wxdemo.local");
        assert!(message.ends_with("Windows demande l’identité."));
        for bad in ["", "-x", ".x", "PC 01", "PC-01 /admin", "PC-01\"", "PC-01&calc", r"\\PC-01", "PC-01:3390", "PC-é"] {
            assert!(plan(bad).is_err(), "{bad}");
        }
    }
    #[test]
    fn jamais_vers_son_propre_poste_ni_hors_du_domaine() {
        let ask = |target: &str| checked_in("RemoteDesktop", target, &["PC-T".into()], "example.net", false);
        assert!(ask("PC-R.example.net").is_ok());
        assert_eq!(ask("PC-T"), Err(LOCAL.into()));
        assert!(ask("PC-R.example.org").is_err() && ask("10.0.0.5").is_err());
    }
}
