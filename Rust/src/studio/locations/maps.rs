//! Recherche demandée depuis la fiche d’un lieu. Seule la valeur du paramètre
//! query varie. L’adresse du service et la commande d’ouverture sont fixes.
use std::fmt::Write;

const BASE: &str = "https://www.google.com/maps/search/?api=1&query=";
const MAX_BYTES: usize = 512;
const INVALID: &str = "Indiquez un lieu ou une adresse courte, sans lien ni chemin de fichier.";

fn search_url(raw: &str) -> Result<String, String> {
    let query = raw.trim();
    if raw.len() > MAX_BYTES
        || !query.chars().any(char::is_alphanumeric)
        || raw.chars().any(|c| {
            c.is_control() || matches!(c, '\\' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        || query.starts_with('/')
        || query.starts_with("./")
        || query.starts_with("~/")
        || query.contains("../")
        || query.contains("://")
        || query
            .get(..5)
            .is_some_and(|s| s.eq_ignore_ascii_case("file:"))
        || query.as_bytes().get(1) == Some(&b':')
    {
        return Err(INVALID.into());
    }

    // Au plus trois caractères par octet. Même les caractères réservés des
    // paramètres et des fragments restent dans la valeur de query.
    let mut url = String::from(BASE);
    for b in query.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            url.push(b as char);
        } else {
            let _ = write!(url, "%{b:02X}");
        }
    }
    Ok(url)
}

pub(super) fn search(query: &str) -> Result<(), String> {
    let url = search_url(query)?;
    #[cfg(all(windows, not(test)))]
    {
        use windows::core::{w, HSTRING, PCWSTR};
        use windows::Win32::{
            System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED},
            UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
        };
        const FAILED: &str = "Impossible d’ouvrir la recherche dans le navigateur par défaut.";
        let target = HSTRING::from(url.as_str());
        // Le contrôleur s'exécute en dehors du thread de la fenêtre.
        let result = unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED)
                .ok()
                .map_err(|_| FAILED)?;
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
            return Err(FAILED.into());
        }
        Ok(())
    }
    #[cfg(any(not(windows), test))]
    {
        let _ = url;
        Err("Ouverture du navigateur indisponible dans cet environnement.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lieu_utf8_et_coordonnees_encodes_dans_un_seul_parametre() {
        for (query, encoded) in [
            (
                "  Îlot d'Été / Est  ",
                "%C3%8Elot%20d%27%C3%89t%C3%A9%20%2F%20Est",
            ),
            (
                "Atelier + nord&api=2?x#z%20",
                "Atelier%20%2B%20nord%26api%3D2%3Fx%23z%2520",
            ),
            ("-12.345, 67.89", "-12.345%2C%2067.89"),
            ("A-b_C.3~", "A-b_C.3~"),
        ] {
            let url = search_url(query).unwrap();
            assert_eq!(url, format!("{BASE}{encoded}"));
            assert_eq!(url.matches('&').count(), 1);
            assert_eq!(url.matches('?').count(), 1);
            assert!(!url.contains('#'));
        }
        // Même sous Windows, un test n'ouvre jamais de navigateur.
        assert!(search("Atelier").is_err());
    }

    #[test]
    fn recherche_bornee_sans_chemins_ni_controles() {
        let full = "é".repeat(MAX_BYTES / 2);
        assert_eq!(search_url(&full).unwrap().len(), BASE.len() + 3 * MAX_BYTES);
        assert!(search_url(&(full + "a")).is_err());
        for invalid in [
            "",
            "  ",
            "&&",
            "A\0B",
            "A\n",
            "\tA",
            "A\u{202e}B",
            "A\u{2066}B",
            r"C:\lieu",
            "C:/lieu",
            r"\\essai\lieu",
            "../lieu",
            "/lieu",
            "./lieu",
            "FiLe:lieu",
            "https://example.invalid",
        ] {
            assert_eq!(search(invalid).unwrap_err(), INVALID);
        }
    }
}
