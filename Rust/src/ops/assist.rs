//! Assistance à distance et Bureau à distance : l’outil de Windows s’ouvre avec le nom du poste.
//! WAPTEXT ne transmet aucun identifiant. C’est Windows qui demande l’identité, et la personne qui accepte.
use super::*;

/// Fichier du dossier système et arguments. Le nom a déjà passé `checked_target`.
fn plan(action: &str, name: &str) -> Res<(&'static str, Vec<String>, String)> {
    // Un argument ne doit jamais pouvoir se lire comme une option de l’outil. Les messages disent ce
    // qui est lancé ici : l’outil n’annonce ni l’accord de la personne, ni l’ouverture de la session.
    if name.is_empty() || !name.bytes().all(|c| c.is_ascii_alphanumeric() || b"-.".contains(&c)) || name.starts_with(['-', '.']) {
        return Err(INVALID.into());
    }
    match action {
        "RemoteAssist" => Ok(("msra.exe", vec!["/offerRA".into(), name.into()], format!("Assistance de Windows lancée pour {name}. La personne accepte ou refuse sur son écran."))),
        "RemoteDesktop" => Ok(("mstsc.exe", vec![format!("/v:{name}")], format!("Bureau à distance lancé pour {name}. Windows demande l’identité."))),
        _ => Err("Outil inconnu.".into()),
    }
}
pub(super) fn open(action: &str, name: &str) -> Res<Value> {
    let (file, args, message) = plan(action, name)?;
    launch(file, &args)?;
    Ok(json!({"message":message}))
}
#[cfg(not(windows))]
fn launch(_: &str, _: &[String]) -> Res<()> {
    Err(WINDOWS.into())
}
#[cfg(windows)]
fn launch(file: &str, args: &[String]) -> Res<()> {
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
    std::process::Command::new(path).args(args).current_dir(dir).spawn().map_err(|_| FAILED)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn la_ligne_de_commande_ne_contient_que_le_nom_du_poste() {
        let (file, args, message) = plan("RemoteAssist", "PC-01.wxdemo.local").unwrap();
        assert_eq!((file, args), ("msra.exe", vec!["/offerRA".to_owned(), "PC-01.wxdemo.local".to_owned()]));
        assert!(message.contains("accepte ou refuse"));
        let (file, args, _) = plan("RemoteDesktop", "PC-01.wxdemo.local").unwrap();
        assert_eq!((file, args), ("mstsc.exe", vec!["/v:PC-01.wxdemo.local".to_owned()]));
        for bad in ["", "-x", ".x", "PC 01", "PC-01 /admin", "PC-01\"", "PC-01&calc", r"\\PC-01", "PC-01:3390", "PC-é"] {
            assert!(plan("RemoteDesktop", bad).is_err(), "{bad}");
        }
        assert!(plan("Autre", "PC-01").is_err());
    }
    #[test]
    fn jamais_vers_son_propre_poste_ni_hors_du_domaine() {
        let ask = |action: &str, target: &str| checked_in(action, target, &["PC-T".into()], "example.net", false);
        for action in ["RemoteAssist", "RemoteDesktop"] {
            assert!(ask(action, "PC-R.example.net").is_ok());
            assert_eq!(ask(action, "PC-T"), Err(LOCAL.into()));
            assert!(ask(action, "PC-R.example.org").is_err() && ask(action, "10.0.0.5").is_err());
        }
    }
}
