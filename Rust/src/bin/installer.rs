#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(any(test, windows))]
#[path = "../install.rs"]
mod install;
#[cfg(windows)]
include!(concat!(env!("OUT_DIR"), "/payload.rs"));
#[cfg(all(windows, not(debug_assertions), not(test)))]
const _: () = assert!(
    !PAYLOAD.is_empty(),
    "WAPTEXT_PAYLOAD obligatoire pour livrer l'installeur."
);
#[cfg(not(windows))]
fn main() {
    eprintln!("Installeur disponible sous Windows x64 uniquement.");
    std::process::exit(1)
}
#[cfg(windows)]
fn main() {
    std::process::exit(native::main())
}

#[cfg(windows)]
mod native {
    use super::{install::*, PAYLOAD};
    use std::{
        env, fs, io,
        path::{Path, PathBuf},
        process::Command,
    };
    use windows::core::{w, Interface, GUID, HSTRING, PCWSTR};
    use windows::Win32::{
        Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND},
        System::{Com::*, Registry::*, Threading::CreateMutexW},
        UI::{Shell::*, WindowsAndMessaging::*},
    };
    const KEY: PCWSTR =
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\DEMO00-WAPTEXT-User");
    const LABEL: &str = "WAPTEXT personnel";
    type Result<T> = io::Result<T>;
    fn err(t: &str) -> io::Error {
        io::Error::other(t)
    }
    unsafe fn folder(id: &GUID) -> Result<PathBuf> {
        let p = SHGetKnownFolderPath(id, KF_FLAG_CREATE, None).map_err(io::Error::other)?;
        let s = p.to_string();
        CoTaskMemFree(Some(p.0.cast()));
        Ok(PathBuf::from(s.map_err(io::Error::other)?))
    }
    unsafe fn dialog(text: &str, mode: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            &HSTRING::from(LABEL),
            mode | MB_SETFOREGROUND,
        )
    }
    struct Key(HKEY);
    impl Drop for Key {
        fn drop(&mut self) {
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }
    unsafe fn owned_key(root: &Path) -> Result<bool> {
        let mut h = HKEY::default();
        let code = RegOpenKeyExW(HKEY_CURRENT_USER, KEY, None, KEY_READ, &mut h);
        if code == ERROR_FILE_NOT_FOUND {
            return Ok(false);
        }
        code.ok().map_err(io::Error::other)?;
        let h = Key(h);
        let mut value = [0u16; 32768];
        let mut n = (value.len() * 2) as u32;
        RegGetValueW(
            h.0,
            None,
            w!("InstallLocation"),
            RRF_RT_REG_SZ,
            None,
            Some(value.as_mut_ptr().cast()),
            Some(&mut n),
        )
        .ok()
        .map_err(io::Error::other)?;
        let location = String::from_utf16_lossy(
            &value[..value.iter().position(|v| *v == 0).unwrap_or(value.len())],
        );
        if Path::new(&location) != root {
            return Err(err("Une entrée de désinstallation étrangère existe déjà."));
        }
        Ok(true)
    }
    unsafe fn register(root: &Path) -> Result<()> {
        let mut h = HKEY::default();
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            KEY,
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut h,
            None,
        )
        .ok()
        .map_err(io::Error::other)?;
        let h = Key(h);
        let cmd = format!("\"{}\" --uninstall", root.join(UNINSTALL).display());
        for (name, value) in [
            ("InstallLocation", root.display().to_string()),
            ("DisplayName", LABEL.to_owned()),
            ("UninstallString", cmd.clone()),
            ("QuietUninstallString", format!("{cmd} --silent")),
            ("DisplayIcon", format!("\"{}\",0", root.join(APP).display())),
            ("DisplayVersion", VERSION.to_owned()),
        ] {
            let bytes: Vec<_> = value
                .encode_utf16()
                .chain([0])
                .flat_map(u16::to_le_bytes)
                .collect();
            RegSetValueExW(h.0, &HSTRING::from(name), None, REG_SZ, Some(&bytes))
                .ok()
                .map_err(io::Error::other)?
        }
        Ok(())
    }
    unsafe fn shortcut(path: &Path, app: &Path, verify: bool) -> windows::core::Result<bool> {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let file: IPersistFile = link.cast()?;
        if verify {
            file.Load(&HSTRING::from(path.as_os_str()), STGM_READ)?;
            let mut out = [0u16; 32768];
            link.GetPath(&mut out, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)?;
            let target = String::from_utf16_lossy(
                &out[..out.iter().position(|v| *v == 0).unwrap_or(out.len())],
            );
            return Ok(Path::new(&target) == app);
        }
        link.SetPath(&HSTRING::from(app.as_os_str()))?;
        link.SetWorkingDirectory(&HSTRING::from(app.parent().unwrap().as_os_str()))?;
        file.Save(&HSTRING::from(path.as_os_str()), true)?;
        Ok(true)
    }
    unsafe fn integrate(root: &Path, path: &Path, remove: bool) -> Result<()> {
        let had_key = owned_key(root)?;
        let app = root.join(APP);
        let had_link = exists(path)?;
        if had_link && !shortcut(path, &app, true).unwrap_or(false) {
            if !remove {
                return Err(err(
                    "Raccourci personnel déjà utilisé par une autre application.",
                ));
            }
        } else if remove {
            if had_link {
                fs::remove_file(path)?;
            }
            if had_key {
                if let Err(e) = RegDeleteKeyW(HKEY_CURRENT_USER, KEY).ok() {
                    if had_link {
                        let _ = shortcut(path, &app, false);
                    }
                    return Err(io::Error::other(e));
                }
            }
            return Ok(());
        } else if !had_link {
            shortcut(path, &app, false).map_err(io::Error::other)?;
        }
        if remove {
            if had_key {
                RegDeleteKeyW(HKEY_CURRENT_USER, KEY)
                    .ok()
                    .map_err(io::Error::other)?;
            }
        } else if let Err(e) = register(root) {
            if !had_key {
                let _ = RegDeleteKeyW(HKEY_CURRENT_USER, KEY);
            }
            if !had_link {
                let _ = fs::remove_file(path);
            }
            return Err(e);
        }
        Ok(())
    }

    unsafe fn run(silent: bool) -> Result<i32> {
        let args: Vec<_> = env::args()
            .skip(1)
            .map(|s| s.to_ascii_lowercase())
            .collect();
        if args.iter().any(|a| {
            !matches!(
                a.as_str(),
                "/s" | "--silent" | "--uninstall" | "--retrait-confirme"
            )
        }) {
            return Err(err("Options acceptées : --silent, /S ou --uninstall."));
        }
        if PAYLOAD.is_empty() {
            return Err(err("Distribution WAPTEXT absente de cet installeur."));
        }
        let base = folder(&FOLDERID_LocalAppData)?.join("Programs");
        let programs = folder(&FOLDERID_Programs)?;
        check_parent(&programs)?;
        check_parent(&base)?;
        let root = base.join("WAPTEXT");
        let exe = env::current_exe()?;
        let worker = args.iter().any(|a| a == "--retrait-confirme");
        let installed = exe == root.join(UNINSTALL);
        let remove = installed || worker || args.iter().any(|a| a == "--uninstall");
        let verb = if remove {
            "Désinstaller"
        } else {
            "Installer ou mettre à jour"
        };
        let question=format!("{verb} WAPTEXT personnel {VERSION} pour ce profil Windows ?\n\n{}\n\nFermez WAPTEXT avant de poursuivre. Les préférences et la version gérée par WAPT seront conservées.",root.display());
        if !silent
            && !worker
            && dialog(&question, MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) != IDYES
        {
            return Ok(1602);
        }
        let bytes = fs::read(&exe)?;
        env::set_current_dir(folder(&FOLDERID_LocalAppData)?)?;
        if installed {
            // Windows verrouille son image exécutable. Le relais temporaire
            // n'accepte aucun chemin et utilise les mêmes dossiers connus.
            let temp = env::temp_dir();
            check_parent(&temp)?;
            let relay = temp.join(format!("{}.exe", unique("retrait")));
            create(&relay, &bytes)?;
            let mut child = Command::new(&relay);
            child.arg("--retrait-confirme");
            if silent {
                child.arg("--silent");
            }
            if let Err(e) = child.spawn() {
                let _ = fs::remove_file(&relay);
                return Err(e);
            }
            return Ok(0);
        }
        if worker {
            std::thread::sleep(std::time::Duration::from_millis(750));
        }
        let mutex = CreateMutexW(None, false, w!("Local\\DEMO00-WAPTEXT-User-Setup"))
            .map_err(io::Error::other)?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(mutex);
            return Err(err("Une autre installation est en cours."));
        }
        let shortcut = programs.join(format!("{LABEL}.lnk"));
        let result = apply(&base, PAYLOAD, &bytes, remove, || {
            integrate(&root, &shortcut, remove)
        });
        let _ = CloseHandle(mutex);
        let backup = result?;
        if !silent {
            let mut text = if remove {
                "WAPTEXT personnel a été désinstallé.".to_string()
            } else {
                format!("WAPTEXT personnel {VERSION} est installé.\nOuvrez WAPTEXT personnel dans le menu Démarrer. Le moteur WebView2 est requis. Pour les actions signées, vérifiez l’installation du client WAPT.")
            };
            if let Some(dir) = backup {
                text.push_str(&format!(
                    "\n\nLes fichiers différents ou ajoutés sont conservés dans\n{}",
                    dir.display()
                ));
            }
            dialog(&text, MB_OK | MB_ICONINFORMATION);
        }
        Ok(0)
    }
    pub fn main() -> i32 {
        unsafe {
            let silent = env::args()
                .skip(1)
                .any(|s| s.eq_ignore_ascii_case("--silent") || s.eq_ignore_ascii_case("/S"));
            let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok();
            let result = match init {
                Ok(()) => {
                    let done = run(silent);
                    CoUninitialize();
                    done
                }
                Err(e) => Err(io::Error::other(e)),
            };
            match result {
                Ok(n) => n,
                Err(e) => {
                    if !silent {
                        dialog(&format!("Opération interrompue.\n{e}\n\nFermez les fenêtres WAPTEXT puis réessayez."),MB_OK|MB_ICONERROR);
                    }
                    1
                }
            }
        }
    }
}
