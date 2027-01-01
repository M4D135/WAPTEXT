//! Entrées et sorties natives de la fenêtre. La page n'envoie aucun chemin.
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::Path;
const MAX_INPUT: usize = 4 * 1024 * 1024;
type Res<T> = Result<T, String>;
const CSV_KEYS: [&str; 8] = [
    "name", "status", "os", "boot", "space", "service", "user", "detail",
];
// Une cellule qui commence comme une formule reste du texte dans un tableur.
pub(crate) fn quote(s: &str) -> String {
    let prefix = if s
        .trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
        .starts_with(['=', '+', '-', '@'])
    {
        "'"
    } else {
        ""
    };
    format!("\"{prefix}{}\"", s.replace('"', "\"\""))
}
/// Tableau tel qu’il est affiché : colonnes visibles, lignes filtrées ou cochées.
fn table(v: &Value) -> Res<(String, usize)> {
    const BAD: &str = "Tableau à exporter invalide.";
    let columns = v["columns"]
        .as_array()
        .filter(|c| (1..=48).contains(&c.len()))
        .ok_or(BAD)?;
    let rows = v["rows"].as_array().ok_or(BAD)?;
    if rows.is_empty() {
        return Err("Aucune ligne à exporter.".into());
    }
    if rows.len() > 20_000 {
        return Err("Limite de 20 000 lignes par export. Filtrez le tableau.".into());
    }
    let mut out = String::from('\u{feff}');
    for (n, row) in std::iter::once(columns)
        .chain(rows.iter().map(|r| r.as_array().unwrap_or(const { &Vec::new() })))
        .enumerate()
    {
        if row.len() != columns.len() {
            return Err(BAD.into());
        }
        if n > 0 {
            out.push_str("\r\n")
        }
        for (i, cell) in row.iter().enumerate() {
            let text = cell.as_str().filter(|t| t.len() <= 32_000).ok_or(BAD)?;
            if i > 0 {
                out.push(';')
            }
            out.push_str(&quote(text))
        }
    }
    Ok((out, rows.len()))
}
fn csv(rows: &[Value]) -> Res<String> {
    if rows.is_empty() {
        return Err("Aucun résultat à exporter.".into());
    }
    let mut out = CSV_KEYS.map(quote).join(";");
    for row in rows {
        if !row.is_object() {
            return Err("Ligne de bilan invalide.".into());
        }
        out.push_str("\r\n");
        out.push_str(
            &CSV_KEYS
                .map(|k| match &row[k] {
                    Value::String(s) => quote(s),
                    Value::Null => quote(""),
                    v => quote(&v.to_string()),
                })
                .join(";"),
        );
    }
    Ok(out)
}
pub(crate) fn decode(bytes: &[u8]) -> Res<String> {
    let bad = "Format de liste invalide. Enregistrez en UTF-8 ou UTF-16.";
    if bytes.len() > MAX_INPUT {
        return Err("Limite de 4 Mo par fichier.".into());
    }
    let s = if bytes.starts_with(&[255, 254]) || bytes.starts_with(&[254, 255]) {
        if bytes.len() % 2 != 0 {
            return Err(bad.into());
        }
        let units: Vec<_> = bytes[2..]
            .chunks_exact(2)
            .map(|p| {
                if bytes[0] == 255 {
                    u16::from_le_bytes([p[0], p[1]])
                } else {
                    u16::from_be_bytes([p[0], p[1]])
                }
            })
            .collect();
        String::from_utf16(&units).map_err(|_| bad)?
    } else {
        std::str::from_utf8(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes))
            .map_err(|_| bad)?
            .to_owned()
    };
    if s.contains('\0') {
        return Err(bad.into());
    }
    Ok(s)
}
pub(crate) fn import(p: &Path) -> Res<String> {
    let mut raw = vec![];
    std::fs::File::open(p)
        .and_then(|f| f.take((MAX_INPUT + 1) as u64).read_to_end(&mut raw))
        .map_err(|_| "Impossible de lire la liste.")?;
    decode(&raw)
}
#[cfg(windows)]
pub(crate) fn open_directory(dir: &Path) -> Res<()> {
    use std::path::PathBuf;
    use windows::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;
    const ERROR: &str = "Impossible d’ouvrir le dossier dans l’Explorateur.";
    let mut buffer = [0u16; 32768];
    let len = unsafe { GetSystemWindowsDirectoryW(Some(&mut buffer)) } as usize;
    if len == 0 || len >= buffer.len() {
        return Err(ERROR.into());
    }
    let windows = PathBuf::from(String::from_utf16(&buffer[..len]).map_err(|_| ERROR)?);
    let explorer = windows.join("explorer.exe");
    if !explorer.is_absolute() || !explorer.is_file() {
        return Err(ERROR.into());
    }
    std::process::Command::new(explorer)
        .current_dir(windows)
        .arg(dir)
        .spawn()
        .map_err(|_| ERROR)?;
    Ok(())
}

#[cfg(test)]
thread_local! {
    pub(crate) static LAUNCHED: std::cell::RefCell<std::ffi::OsString> = const { std::cell::RefCell::new(std::ffi::OsString::new()) };
}
/// Ouvre une adresse ou un fichier déjà vérifié avec le programme que Windows lui associe.
pub(crate) fn launch(target: &std::ffi::OsStr, failed: &str) -> Res<()> {
    #[cfg(all(windows, not(test)))]
    {
        use windows::core::{w, HSTRING, PCWSTR};
        use windows::Win32::{
            System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED},
            UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
        };
        let target = HSTRING::from(target);
        // Le contrôleur s'exécute en dehors du thread de la fenêtre.
        let result = unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED)
                .ok()
                .map_err(|_| failed)?;
            let result = ShellExecuteW(
                None,
                w!("open"),
                &target,
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
            CoUninitialize();
            result.0 as isize
        };
        if result <= 32 {
            return Err(failed.into());
        }
        Ok(())
    }
    // L’essai s’arrête avant le navigateur et garde la cible.
    #[cfg(test)]
    {
        let _ = failed;
        LAUNCHED.set(target.to_owned());
        Ok(())
    }
    #[cfg(not(any(windows, test)))]
    {
        let _ = (target, failed);
        Err("Ouverture du navigateur indisponible dans cet environnement.".into())
    }
}

pub(crate) fn export_config(kind: &str, bytes: &[u8]) -> Res<Value> {
    export_apres_choix(kind, bytes, || Ok(()))
}
/// Une annulation du sélecteur ou un nom déjà pris ne doit pas créer
/// de correspondance dans le profil. Le contrôle a lieu avant la première écriture.
#[cfg(any(windows, test))]
pub(crate) fn export_apres_choix(kind: &str, bytes: &[u8], accord: impl FnOnce() -> Res<()>) -> Res<Value> {
    #[cfg(test)]
    use crate::directory::banc::fichiers::pick;
    #[cfg(not(test))]
    use crate::native::pick;
    let file = pick(kind)?;
    write_after_choice(&file, bytes, accord)
}
/// Le reçu n’est rendu qu’après relecture du fichier fermé.
pub(crate) fn export_table(v: &Value) -> Res<Value> {
    let (text, rows) = table(v)?;
    let mut receipt = export_config("table", text.as_bytes())?;
    let file = Path::new(receipt["path"].as_str().unwrap_or(""))
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("le fichier choisi")
        .to_owned();
    receipt["rows"] = json!(rows);
    // Le périmètre se lit dans le reçu, pas dans le fichier : une ligne de plus casserait ses colonnes.
    let scope = v["perimeter"].as_str().unwrap_or_default();
    let scope: String = scope.chars().filter(|c| !c.is_control()).take(300).collect();
    let scope = if scope.is_empty() { scope } else { format!(" Périmètre : {scope}.") };
    receipt["message"] = json!(if rows == 1 {
        format!("1 ligne enregistrée dans {file}.{scope}")
    } else {
        format!("{rows} lignes enregistrées dans {file}.{scope}")
    });
    Ok(receipt)
}
#[cfg(not(any(windows, test)))]
pub(crate) fn export_apres_choix(_: &str, _: &[u8], _: impl FnOnce() -> Res<()>) -> Res<Value> {
    Err("Export disponible sous Windows.".into())
}
#[cfg(test)]
fn write_config(path: &Path, bytes: &[u8]) -> Res<Value> {
    write_after_choice(path, bytes, || Ok(()))
}
#[cfg(any(windows, test))]
fn write_after_choice(path: &Path, bytes: &[u8], accord: impl FnOnce() -> Res<()>) -> Res<Value> {
    if bytes.is_empty() {
        return Err("Fichier de configuration vide.".into());
    }
    let mut file = std::fs::File::create_new(path).map_err(|_| {
        "Fichier déjà présent ou dossier inaccessible. Choisissez un autre emplacement."
    })?;
    if let Err(why) = accord() {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(why);
    }
    if file.write_all(bytes).and_then(|_| file.sync_all()).is_err() {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err("Export incomplet. Vérifiez le disque et les droits d’écriture.".into());
    }
    drop(file);
    verify_config(path, bytes)
}
// Seul le sélecteur natif fournit un chemin. Relire le fichier fermé limite
// aussi la taille relue si le fichier a changé entre-temps.
#[cfg(any(windows, test))]
fn verify_config(path: &Path, bytes: &[u8]) -> Res<Value> {
    let mut saved = Vec::new();
    if std::fs::File::open(path)
        .and_then(|f| f.take(bytes.len() as u64 + 1).read_to_end(&mut saved))
        .is_err()
        || saved != bytes
    {
        return Err("Impossible de confirmer l’export. Le fichier est absent, illisible ou différent. Vérifiez le dossier de destination.".into());
    }
    Ok(json!({"path":path.to_str().ok_or("Chemin d’export illisible.")?,"bytes":bytes.len()}))
}

pub(crate) fn save(p: &Path, text: &str) -> Res<()> {
    if text.is_empty() {
        return Err("Résultat vide.".into());
    }
    let mut f = std::fs::File::create_new(p)
        .map_err(|_| "Choisissez un nouveau nom dans un dossier accessible en écriture.")?;
    if f.write_all(b"\xef\xbb\xbf")
        .and_then(|_| f.write_all(text.as_bytes()))
        .and_then(|_| f.sync_all())
        .is_err()
    {
        drop(f);
        let _ = std::fs::remove_file(p);
        return Err("Écriture incomplète. Vérifiez le disque et les droits.".into());
    }
    Ok(())
}
#[cfg(windows)]
pub use clipboard::{clear, copy};
#[cfg(windows)]
mod clipboard {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;
    use windows::{
        core::w,
        Win32::{
            Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND},
            System::{DataExchange::*, Memory::*},
            UI::WindowsAndMessaging::*,
        },
    };
    use zeroize::Zeroizing;
    const ERR: &str = "Presse-papier temporairement indisponible.";
    const UNICODE: u32 = 13;
    static SENSITIVE: AtomicU32 = AtomicU32::new(0);
    struct Guard(HWND);
    impl Drop for Guard {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseClipboard();
                let _ = DestroyWindow(self.0);
            }
        }
    }
    fn open() -> Res<Guard> {
        unsafe {
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("WAPTEXT"),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
            .map_err(|_| ERR)?;
            for _ in 0..10 {
                if OpenClipboard(Some(hwnd)).is_ok() {
                    return Ok(Guard(hwnd));
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            let _ = DestroyWindow(hwnd);
            Err(ERR.into())
        }
    }
    unsafe fn put(kind: u32, data: &[u8]) -> Res<()> {
        if kind == 0 {
            return Err(ERR.into());
        }
        let mem = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, data.len()).map_err(|_| ERR)?;
        let ptr = GlobalLock(mem);
        if ptr.is_null() {
            let _ = GlobalFree(Some(mem));
            return Err(ERR.into());
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), ptr.cast(), data.len());
        let _ = GlobalUnlock(mem);
        if SetClipboardData(kind, Some(HANDLE(mem.0))).is_err() {
            let ptr = GlobalLock(mem);
            if !ptr.is_null() {
                std::ptr::write_bytes(ptr, 0, data.len());
                let _ = GlobalUnlock(mem);
            }
            let _ = GlobalFree(Some(mem));
            return Err(ERR.into());
        }
        Ok(())
    }
    pub fn write(s: &str, private: bool) -> Res<u32> {
        if s.is_empty() || s.contains('\0') {
            return Err("Aucun texte valide à copier.".into());
        }
        let text = Zeroizing::new(s.encode_utf16().chain([0]).collect::<Vec<_>>());
        let _guard = open()?;
        unsafe {
            EmptyClipboard().map_err(|_| ERR)?;
            if private {
                put(
                    RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory")),
                    &0u32.to_le_bytes(),
                )?;
                put(
                    RegisterClipboardFormatW(w!("CanUploadToCloudClipboard")),
                    &0u32.to_le_bytes(),
                )?;
                put(
                    RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing")),
                    &1u32.to_le_bytes(),
                )?;
            }
            put(
                UNICODE,
                std::slice::from_raw_parts(text.as_ptr().cast(), text.len() * 2),
            )?;
            let seq = GetClipboardSequenceNumber();
            if private && seq == 0 {
                let _ = EmptyClipboard();
                return Err(ERR.into());
            }
            SENSITIVE.store(if private { seq } else { 0 }, Ordering::SeqCst);
            Ok(seq)
        }
    }
    pub fn copy(s: &str) -> Res<u32> {
        let seq = write(s, true)?;
        // Le nettoyage reste actif même pendant un appel WMI bloquant.
        if std::thread::Builder::new()
            .spawn(move || {
                std::thread::sleep(Duration::from_secs(30));
                clear(seq)
            })
            .is_err()
        {
            clear(seq);
            return Err(ERR.into());
        }
        Ok(seq)
    }
    pub fn clear(seq: u32) {
        if seq == 0 || SENSITIVE.load(Ordering::SeqCst) != seq {
            return;
        }
        for _ in 0..4 {
            if let Ok(_guard) = open() {
                unsafe {
                    if GetClipboardSequenceNumber() != seq || EmptyClipboard().is_ok() {
                        let _ =
                            SENSITIVE.compare_exchange(seq, 0, Ordering::SeqCst, Ordering::SeqCst);
                        return;
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(100))
        }
    }
    pub fn paste() -> Res<String> {
        let _guard = open()?;
        unsafe {
            let secret = SENSITIVE.load(Ordering::SeqCst);
            if secret != 0 && GetClipboardSequenceNumber() == secret {
                return Err("La copie temporaire LAPS est encore active.".into());
            }
            let data = GetClipboardData(UNICODE)
                .map_err(|_| "Le presse-papier ne contient aucun texte.")?;
            let block = HGLOBAL(data.0);
            let n = GlobalSize(block);
            if !(2..=32 * 1024 * 1024).contains(&n) {
                return Err("Taille du presse-papier invalide.".into());
            }
            let ptr = GlobalLock(block);
            if ptr.is_null() {
                return Err(ERR.into());
            }
            let units = std::slice::from_raw_parts(ptr.cast::<u16>(), n / 2);
            let result = units
                .iter()
                .position(|u| *u == 0)
                .and_then(|len| String::from_utf16(&units[..len]).ok());
            let _ = GlobalUnlock(block);
            result.ok_or_else(|| ERR.into())
        }
    }
}
#[cfg(windows)]
pub fn run(v: &Value, fleet: &[Value]) -> Res<Value> {
    use crate::{native::pick, string};
    let text = v["text"].as_str().unwrap_or("");
    match string(&v["action"]) {
        "Copy" | "AtelierCopy" => {
            clipboard::write(text, false)?;
            return Ok(json!({"message":"Copié dans le presse-papier."}));
        }
        "Paste" => return Ok(json!({"text":clipboard::paste()?})),
        "ImportList" => return Ok(json!({"text":import(&pick("list")?)?})),
        "ExportFleet" => {
            let data = csv(fleet)?;
            save(&pick("fleet")?, &data)?
        }
        "SaveList" | "AtelierSave" => save(&pick("text")?, text)?,
        _ => return Err("Opération indisponible.".into()),
    }
    Ok(json!({"message":"Fichier enregistré."}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn safe_csv() {
        let data = csv(&[json!({"name":"A\"B","user":"   =2+2","detail":"x;y\nz","status":"+1"})])
            .unwrap();
        assert!(data.contains("\"A\"\"B\";\"'+1\""));
        assert!(data.contains("\"'   =2+2\";\"x;y\nz\""));
        assert!(csv(&[]).is_err());
    }
    #[test]
    fn le_tableau_exporte_garde_ses_colonnes_et_neutralise_les_formules() {
        let v = json!({"columns":["Poste","Note"],"rows":[["PC-1","=1+1"],["PC \"2\"","a;b\nc"],["","-"]]});
        let (text, rows) = table(&v).unwrap();
        assert_eq!(rows, 3);
        assert_eq!(
            text,
            "\u{feff}\"Poste\";\"Note\"\r\n\"PC-1\";\"'=1+1\"\r\n\"PC \"\"2\"\"\";\"a;b\nc\"\r\n\"\";\"'-\""
        );
        for bad in [
            json!({"columns":[],"rows":[[]]}),
            json!({"columns":["A"],"rows":[["1","2"]]}),
            json!({"columns":["A"],"rows":["1"]}),
            json!({"columns":["A"],"rows":[[1]]}),
            json!({"columns":["A"],"rows":[["x".repeat(32_001)]]}),
            json!({"columns":vec!["A";49],"rows":[vec!["";49]]}),
            json!({"rows":[]}),
        ] {
            assert!(table(&bad).is_err());
        }
        assert_eq!(table(&json!({"columns":["A"],"rows":[]})).unwrap_err(), "Aucune ligne à exporter.");
        let long = json!({"columns":["A"],"rows":vec![["x"];20_001]});
        assert!(table(&long).unwrap_err().contains("20 000"));
    }
    #[test]
    fn unicode_lists() {
        assert_eq!(decode(&[255, 254, 233, 0]).unwrap(), "é");
        assert_eq!(decode(&[254, 255, 0, 233]).unwrap(), "é");
        assert!(decode(&[254, 255, 9]).is_err());
        assert!(decode(&vec![0; MAX_INPUT + 1]).is_err());
    }
    #[test]
    fn roundtrip() {
        let p = std::env::temp_dir().join(format!("wx-fichier-{}.txt", std::process::id()));
        save(&p, "Été\r\nA|B").unwrap();
        assert!(save(&p, "Test").is_err());
        assert_eq!(import(&p).unwrap(), "Été\r\nA|B");
        std::fs::remove_file(p).unwrap()
    }
}

#[cfg(test)]
mod export_tests {
    use super::*;
    #[test]
    fn un_tableau_exporte_rend_son_recu_et_refuse_d_ecraser() {
        use crate::directory::banc::fichiers::choisir;
        let path = std::env::temp_dir().join(format!("wx-tableau-{}.csv", std::process::id()));
        let v = json!({"columns":["Poste"],"rows":[["PC-1"],["PC-2"]]});
        assert_eq!(export_table(&v).unwrap_err(), "Sélection annulée.");
        choisir(Some(path.clone()));
        let receipt = export_table(&v).unwrap();
        assert_eq!(receipt["rows"], 2);
        assert_eq!(
            receipt["message"],
            format!("2 lignes enregistrées dans wx-tableau-{}.csv.", std::process::id())
        );
        let written = std::fs::read(&path).unwrap();
        assert!(written.starts_with(b"\xef\xbb\xbf\"Poste\""));
        assert_eq!(receipt["bytes"], written.len());
        choisir(Some(path.clone()));
        assert!(export_table(&v).unwrap_err().contains("déjà présent"));
        assert_eq!(std::fs::read(&path).unwrap(), written);
        std::fs::remove_file(&path).unwrap();
        // Une liste filtrée par son écran dit son périmètre dans le reçu, jamais dans le fichier.
        choisir(Some(path.clone()));
        let scoped = json!({"columns":["Poste"],"rows":[["PC-1"],["PC-2"]],"perimeter":"Tous les sites · 2 sur 9 lignes"});
        let receipt = export_table(&scoped).unwrap();
        assert!(receipt["message"].as_str().unwrap().ends_with(".csv. Périmètre : Tous les sites · 2 sur 9 lignes."));
        assert_eq!(std::fs::read(&path).unwrap(), written);
        std::fs::remove_file(&path).unwrap()
    }
    #[test]
    fn recu_seulement_apres_relecture_exacte() {
        let path =
            std::env::temp_dir().join(format!("wx-fichier vérifié-{}.json", std::process::id()));
        let bytes = b"{}";
        assert!(write_config(&path, b"").is_err());
        let receipt = write_config(&path, bytes).unwrap();
        assert_eq!(receipt, json!({"path":path,"bytes":2}));
        assert!(write_config(&path, b"[]").is_err());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        std::fs::write(&path, b"{}x").unwrap();
        assert!(verify_config(&path, bytes).is_err());
        std::fs::remove_file(&path).unwrap();
        assert!(verify_config(&path, bytes).is_err());
    }
}
