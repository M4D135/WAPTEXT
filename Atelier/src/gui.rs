//! Vue locale. Le script ne choisit ni la destination, ni les octets à écrire.
#[path = "window.rs"]
mod window;

use serde_json::{json, Value};
use std::{
    fs::File,
    io::Write,
    os::windows::fs::MetadataExt,
    path::{Component, Path, PathBuf, Prefix},
};
use windows::{
    core::{w, Result as WinResult, HRESULT, HSTRING},
    Win32::{
        Foundation::{ERROR_CANCELLED, HWND},
        Storage::FileSystem::{GetDriveTypeW, FILE_ATTRIBUTE_REPARSE_POINT},
        System::{
            Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER},
            WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOVABLE},
        },
        UI::Shell::{Common::COMDLG_FILTERSPEC, *},
    },
};

fn choose(owner: HWND) -> WinResult<PathBuf> {
    unsafe {
        // Déjà dans l'appartement STA de la fenêtre.
        let dlg: IFileDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
        dlg.SetOptions(
            FOS_FORCEFILESYSTEM
                | FOS_NOCHANGEDIR
                | FOS_NODEREFERENCELINKS
                | FOS_PATHMUSTEXIST
                | FOS_DONTADDTORECENT
                | FOS_NOTESTFILECREATE
                | FOS_STRICTFILETYPES,
        )?;
        dlg.SetTitle(w!("Créer une nouvelle archive locale de configuration"))?;
        dlg.SetFileTypes(&[COMDLG_FILTERSPEC {
            pszName: w!("Archive ZIP"),
            pszSpec: w!("*.zip"),
        }])?;
        dlg.SetDefaultExtension(w!("zip"))?;
        dlg.SetFileName(w!("WAPTEXT-configuration.zip"))?;
        dlg.Show(Some(owner))?;
        let chosen = dlg.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let text = chosen.to_string();
        CoTaskMemFree(Some(chosen.0.cast()));
        Ok(PathBuf::from(text?))
    }
}

fn local_zip(path: &Path) -> bool {
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return false;
    };
    let Prefix::Disk(letter) = prefix.kind() else {
        return false;
    };
    if parts.next() != Some(Component::RootDir)
        || !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
        || !parts.all(|part| {
            let Component::Normal(name) = part else {
                return false;
            };
            let Some(name) = name.to_str() else {
                return false;
            };
            !name.ends_with(['.', ' '])
                && !name.chars().any(|c| {
                    c == ':'
                        || c.is_control()
                        || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                })
        })
    {
        return false;
    }
    let root = HSTRING::from(format!("{}:\\", char::from(letter)));
    if !matches!(
        unsafe { GetDriveTypeW(&root) },
        DRIVE_FIXED | DRIVE_REMOVABLE
    ) {
        return false;
    }
    // Ne pas suivre les jonctions ou les liens vers une ressource réseau.
    path.ancestors()
        .skip(1)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .all(|dir| {
            std::fs::symlink_metadata(dir).is_ok_and(|m| {
                m.is_dir() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0
            })
        })
}

fn save(owner: HWND, bytes: &[u8]) -> Result<(), String> {
    let path = choose(owner).map_err(|err| {
        if err.code() == HRESULT::from_win32(ERROR_CANCELLED.0) {
            "Export annulé."
        } else {
            "Impossible de choisir une destination."
        }
    })?;
    if !local_zip(&path) {
        return Err(
            "Choisissez un nouveau fichier .zip sur un disque local, hors liens et jonctions."
                .into(),
        );
    }
    let mut file = File::create_new(&path).map_err(|err| {
        if err.kind() == std::io::ErrorKind::AlreadyExists {
            "Ce fichier existe déjà. Choisissez un autre nom."
        } else {
            "Impossible de créer l’archive dans ce dossier."
        }
    })?;
    if file.write_all(bytes).and_then(|_| file.sync_all()).is_err() {
        drop(file);
        let _ = std::fs::remove_file(&path);
        return Err("Écriture incomplète. Vérifiez l’espace disponible.".into());
    }
    Ok(())
}

pub fn run() -> Result<(), String> {
    let mut session = waptext_config::Session::default();
    window::run(move |owner, raw| {
        if raw.len() <= 256
            && serde_json::from_str::<Value>(raw).is_ok_and(|v| v == json!({"op":"export"}))
        {
            match session
                .verified_archive()
                .and_then(|bytes| save(owner, &bytes))
            {
                Ok(()) => json!({"ok":true,"exported":true}),
                Err(error) => json!({"ok":false,"error":error}),
            }
        } else {
            session.handle(raw)
        }
    })
}
