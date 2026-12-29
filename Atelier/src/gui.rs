//! Vue locale. Le script ne choisit ni la destination, ni les octets à écrire.
#[path = "window.rs"]
mod window;

use serde_json::json;
use std::{
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};
use waptext_config::{Export, Session, MASTER_NAME};
use windows::{
    core::{w, Result as WinResult, HRESULT, HSTRING},
    Win32::{
        Foundation::{ERROR_CANCELLED, HWND},
        Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT,
        System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER},
        UI::Shell::{Common::COMDLG_FILTERSPEC, *},
    },
};

fn dialog_options() -> FILEOPENDIALOGOPTIONS {
    FOS_FORCEFILESYSTEM
        | FOS_NOCHANGEDIR
        | FOS_NODEREFERENCELINKS
        | FOS_PATHMUSTEXIST
        | FOS_DONTADDTORECENT
}

fn path_of(item: IShellItem) -> WinResult<PathBuf> {
    unsafe {
        let chosen = item.GetDisplayName(SIGDN_FILESYSPATH)?;
        let text = chosen.to_string();
        CoTaskMemFree(Some(chosen.0.cast()));
        Ok(PathBuf::from(text?))
    }
}

fn pick(owner: HWND, op: &str) -> WinResult<Vec<PathBuf>> {
    unsafe {
        let dlg: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        let options = dialog_options() | FOS_FILEMUSTEXIST;
        match op {
            "pickFolder" => {
                dlg.SetTitle(w!("Choisir le dossier des sources"))?;
                dlg.SetOptions(options | FOS_PICKFOLDERS)?;
            }
            "pickChoices" => {
                dlg.SetTitle(w!("Reprendre les choix"))?;
                dlg.SetOptions(options)?;
                dlg.SetFileTypes(&[COMDLG_FILTERSPEC {
                    pszName: w!("Fichier de choix JSON"),
                    pszSpec: w!("*.json"),
                }])?;
            }
            _ => {
                dlg.SetTitle(w!("Choisir les fichiers sources"))?;
                dlg.SetOptions(options | FOS_ALLOWMULTISELECT)?;
                dlg.SetFileTypes(&[COMDLG_FILTERSPEC {
                    pszName: w!("Fichiers de configuration (JSON, CSV, TXT)"),
                    pszSpec: w!("*.json;*.csv;*.txt"),
                }])?;
            }
        }
        dlg.Show(Some(owner))?;
        let items = dlg.GetResults()?;
        let count = items.GetCount()?;
        if count as usize > waptext_config::MAX_CANDIDATES {
            return Ok(Vec::new());
        }
        (0..count).map(|i| path_of(items.GetItemAt(i)?)).collect()
    }
}

fn choose(owner: HWND, format: Export) -> WinResult<PathBuf> {
    unsafe {
        // Déjà dans l'appartement STA de la fenêtre.
        let dlg: IFileDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
        dlg.SetOptions(dialog_options() | FOS_NOTESTFILECREATE | FOS_STRICTFILETYPES)?;
        match format {
            Export::Master => {
                dlg.SetTitle(w!(
                    "Enregistrer sous · Conservez le nom WAPTEXT-Master.json"
                ))?;
                dlg.SetFileTypes(&[COMDLG_FILTERSPEC {
                    pszName: w!("Fichier JSON"),
                    pszSpec: w!("*.json"),
                }])?;
                dlg.SetDefaultExtension(w!("json"))?;
                dlg.SetFileName(w!("WAPTEXT-Master.json"))?;
            }
            Export::Archive => {
                dlg.SetTitle(w!("Créer une nouvelle archive locale de configuration"))?;
                dlg.SetFileTypes(&[COMDLG_FILTERSPEC {
                    pszName: w!("Archive ZIP"),
                    pszSpec: w!("*.zip"),
                }])?;
                dlg.SetDefaultExtension(w!("zip"))?;
                dlg.SetFileName(w!("WAPTEXT-configuration.zip"))?;
            }
        };
        dlg.Show(Some(owner))?;
        path_of(dlg.GetResult()?)
    }
}

fn local_destination(path: &Path, format: Export) -> bool {
    let allowed_name = match format {
        Export::Archive => path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("zip")),
        Export::Master => path.file_name().is_some_and(|name| name == MASTER_NAME),
    };
    allowed_name && waptext_config::local_path(path)
}

fn save(owner: HWND, format: Export, bytes: &[u8]) -> Result<(PathBuf, u64), String> {
    let path = choose(owner, format).map_err(|err| {
        if err.code() == HRESULT::from_win32(ERROR_CANCELLED.0) {
            "Export annulé."
        } else {
            "Impossible de choisir une destination."
        }
    })?;
    if !local_destination(&path, format) {
        return Err(match format {
            Export::Master => "Conservez le nom WAPTEXT-Master.json et choisissez un dossier sur un disque local, hors liens et jonctions.",
            Export::Archive => {
                "Choisissez un nouveau fichier .zip sur un disque local, hors liens et jonctions."
            }
        }
        .into());
    }
    let size = waptext_config::write_new(&path, bytes)?;
    Ok((path, size))
}

fn open_folder(path: &Path, format: Export) -> Result<(), String> {
    if !local_destination(path, format)
        || !std::fs::symlink_metadata(path)
            .is_ok_and(|m| m.is_file() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0)
    {
        return Err("Le fichier exporté n’est plus disponible à cet emplacement.".into());
    }
    // Sélectionner le fichier dans l’Explorateur sans l’exécuter ni construire de commande.
    let name = HSTRING::from(path.to_str().ok_or("Chemin de destination illisible.")?);
    unsafe {
        let item = ILCreateFromPathW(&name);
        if item.is_null() {
            return Err("Impossible de retrouver ce fichier dans l’Explorateur.".into());
        }
        let result = SHOpenFolderAndSelectItems(item, None, 0);
        CoTaskMemFree(Some(item.cast()));
        result.map_err(|_| "Impossible d’ouvrir l’Explorateur. Copiez le chemin affiché.".into())
    }
}

pub fn run() -> Result<(), String> {
    let mut recent: Option<(PathBuf, Export)> = None;
    window::run(
        Session::installed(),
        Session::handle,
        move |owner, session, raw| {
            // Le dialogue a pour propriétaire la fenêtre native. Énumération,
            // lectures et contrôles sont délégués au fil d’analyse.
            if let Some(op) = waptext_config::pick_command(raw) {
                return match pick(owner, op) {
                    Ok(paths) => {
                        recent = None;
                        session.selected_paths(paths);
                        None
                    }
                    Err(err) if err.code() == HRESULT::from_win32(ERROR_CANCELLED.0) => {
                        Some(json!({"ok":true,"cancelled":true}))
                    }
                    Err(_) => Some(
                        json!({"ok":false,"error":"Impossible d’ouvrir la sélection Windows. Réessayez depuis un dossier local."}),
                    ),
                };
            }
            // Seule cette commande fixe peut réutiliser la destination du sélecteur natif.
            if raw == r#"{"op":"openFolder"}"# {
                return Some(match recent.as_ref() {
                    Some((path, format)) => match open_folder(path, *format) {
                        Ok(()) => json!({"ok":true,"opened":true}),
                        Err(error) => json!({"ok":false,"error":error}),
                    },
                    None => json!({"ok":false,"error":"Aucun export à afficher."}),
                });
            }
            recent = None;
            // Les autres demandes passent à Session::handle sur le fil de travail.
            let format = Export::command(raw)?;
            Some(
                match session
                    .verified_export(format)
                    .and_then(|bytes| save(owner, format, &bytes))
                {
                    Ok((path, size)) => {
                        let receipt = json!({"ok":true,"exported":true,"path":path,"bytes":size});
                        recent = Some((path, format));
                        receipt
                    }
                    Err(error) => json!({"ok":false,"error":error}),
                },
            )
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn destination_locale_et_nom_impose() {
        let local = std::env::temp_dir();
        assert!(local_destination(&local.join(MASTER_NAME), Export::Master));
        assert!(local_destination(
            &local.join("atelier.zip"),
            Export::Archive
        ));
        assert!(!local_destination(
            &local.join("autre.json"),
            Export::Master
        ));
        assert!(!local_destination(
            &local.join(MASTER_NAME),
            Export::Archive
        ));
        for forbidden in [
            r"\\exemple.invalid\dossier\WAPTEXT-Master.json",
            r"Dossier\WAPTEXT-Master.json",
            r"C:\..\WAPTEXT-Master.json",
            r"C:\test:flux\WAPTEXT-Master.json",
        ] {
            assert!(!local_destination(Path::new(forbidden), Export::Master));
        }
    }
}
