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
        Storage::FileSystem::MoveFileW,
        System::{Com::*, Registry::*, Threading::CreateMutexW},
        UI::{Shell::*, WindowsAndMessaging::*},
    };
    const KEY: PCWSTR =
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\DEMO00-WAPTEXT-User");
    const LABEL: &str = "WAPTEXT";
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
            // Seuls les raccourcis produits sans personnalisation par
            // l’installeur peuvent être déplacés ou retirés.
            let mut out = vec![0u16; 32768];
            let equals = |buf: &[u16], path: &Path| {
                buf.iter().position(|v| *v == 0).is_some_and(|end| {
                    String::from_utf16(&buf[..end]).is_ok_and(|s| Path::new(&s) == path)
                })
            };
            link.GetPath(&mut out, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)?;
            if !equals(&out, app) {
                return Ok(false);
            }
            out.fill(0);
            link.GetWorkingDirectory(&mut out)?;
            if app.parent().is_none_or(|dir| !equals(&out, dir)) {
                return Ok(false);
            }
            out.fill(0);
            link.GetArguments(&mut out)?;
            if out[0] != 0 {
                return Ok(false);
            }
            link.GetDescription(&mut out)?;
            if out[0] != 0 || link.GetHotkey()? != 0 || link.GetShowCmd()? != SW_SHOWNORMAL {
                return Ok(false);
            }
            let mut icon = 0;
            link.GetIconLocation(&mut out, &mut icon)?;
            return Ok(icon == 0 && (out[0] == 0 || equals(&out, app)));
        }
        link.SetPath(&HSTRING::from(app.as_os_str()))?;
        link.SetWorkingDirectory(&HSTRING::from(app.parent().unwrap().as_os_str()))?;
        file.Save(&HSTRING::from(path.as_os_str()), true)?;
        Ok(true)
    }
    // MoveFileW refuse une destination existante. Ne jamais écraser
    // un raccourci apparu entre la vérification et la publication.
    unsafe fn move_link(from: &Path, to: &Path) -> Result<()> {
        MoveFileW(
            &HSTRING::from(from.as_os_str()),
            &HSTRING::from(to.as_os_str()),
        )
        .map_err(io::Error::other)
    }

    unsafe fn integrate(root: &Path, path: &Path, remove: bool) -> Result<()> {
        let had_key = owned_key(root)?;
        if remove && !had_key {
            return Ok(());
        }
        let app = root.join(APP);
        let legacy = path.with_file_name("WAPTEXT personnel.lnk");
        let our_link = |p: &Path| {
            had_key
                && p.metadata()
                    .is_ok_and(|m| m.is_file() && m.len() <= 256 * 1024)
                && shortcut(p, &app, true).unwrap_or(false)
        };
        let present = exists(path)?;
        let current = present && our_link(path);
        if !remove && present && !current {
            return Err(err(
                "Raccourci WAPTEXT déjà utilisé ou personnalisé. Il est conservé.",
            ));
        }
        let old = had_key && exists(&legacy)? && our_link(&legacy);
        // Une migration simple conserve le contenu et les métadonnées du
        // fichier original. Le conflit de nom a été écarté avant toute écriture.
        let migrate = !remove && old && !present;
        let new = !remove && !present && !old;
        if migrate {
            move_link(&legacy, path)?;
        } else if new {
            let tmp = path.with_file_name(format!("{}.lnk", unique("menu")));
            if exists(&tmp)? {
                return Err(err("Raccourci temporaire déjà présent."));
            }
            let publish = shortcut(&tmp, &app, false)
                .map_err(io::Error::other)
                .and_then(|_| move_link(&tmp, path));
            if let Err(e) = publish {
                let _ = fs::remove_file(&tmp);
                return Err(e);
            }
        }
        // En cas d'échec du retrait ou d'un doublon lors d'une mise à jour,
        // restituer les octets d'origine, sans fabriquer un nouveau raccourci.
        let mut saved = Vec::new();
        let result = (|| -> Result<()> {
            for (file, retire) in [
                (path, remove && current),
                (legacy.as_path(), old && !migrate),
            ] {
                if retire {
                    let bytes = fs::read(file)?;
                    fs::remove_file(file)?;
                    saved.push((file, bytes));
                }
            }
            if remove {
                RegDeleteKeyW(HKEY_CURRENT_USER, KEY)
                    .ok()
                    .map_err(io::Error::other)
            } else {
                register(root)
            }
        })();
        if let Err(e) = result {
            if !had_key {
                let _ = RegDeleteKeyW(HKEY_CURRENT_USER, KEY);
            }
            if migrate {
                move_link(path, &legacy)?;
            } else if new {
                fs::remove_file(path)?;
            }
            for (file, bytes) in saved {
                create(file, &bytes)?;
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
        let question=format!("{verb} WAPTEXT {VERSION} pour ce profil Windows ?\n\n{}\n\nFermez WAPTEXT avant de poursuivre. Les préférences et la version gérée par WAPT seront conservées.",root.display());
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
                "WAPTEXT a été désinstallé.".to_string()
            } else {
                format!("WAPTEXT {VERSION} est installé.\nOuvrez WAPTEXT dans le menu Démarrer. Le moteur WebView2 est requis. Pour les actions signées, vérifiez l’installation du client WAPT.")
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
