//! Cause probable d’un échec d’installation, lue dans le journal entier.
//! Seule une clé de la liste fermée sort d’ici : ni ligne, ni chemin, ni nom.
//! Libellés et vérifications conseillées : `Rust/interface/erreurs.js`, mêmes clés.
//! Messages de l’agent relevés dans WAPT 2.7 (common.py, waptpackage.py, waptutils.py).
use serde_json::{json, Value};
use std::cmp::Reverse;

/// La fin d’un journal porte l’échec. Le début n’est pas relu au-delà de cette taille.
const TAIL: usize = 128 * 1024;

/// Rang 0 : cause précise. Ensuite les constats généraux, du plus parlant au moins parlant.
/// Une ligne correspond si elle contient tous les fragments séparés par « + ».
#[rustfmt::skip]
const TEXTS: &[(&str, u8, bool, &[&str])] = &[
    ("depends", 0, true, &["missing dependencies:", "unavailable packages:"]),
    ("conflict", 0, true, &["conflicting packages installed:"]),
    ("agent", 0, true, &["requires a newer wapt agent"]),
    ("disk", 0, true, &["this package requires at least+free space", "no space left"]),
    ("disk", 0, false, &["not enough space", "not enough disk space", "disk full", "disque plein", "espace insuffisant", "espace disque insuffisant"]),
    ("target", 0, true, &["incompatible with your host capabilities", "is not relevant for this host"]),
    ("target", 0, false, &["architecture+not supported", "architecture+non prise en charge", "unsupported architecture", "this app can't run on your pc"]),
    ("signature", 0, true, &["does not contain a signature", "check_package_signature failed", "is not signed", "no public key provided for package signature", "unknown issuer", "untrusted issuer"]),
    ("signature", 0, false, &["signature+invalid", "signature+not valid", "signature+non valide", "signature+refus", "certificat+expired", "certificat+expire", "certificat+not trusted", "certificat+untrusted", "certificat+non approuve"]),
    ("corrupt", 0, true, &["files corrupted", "sha not matching"]),
    ("corrupt", 0, false, &["hash+mismatch", "hash+not match", "checksum+mismatch", "checksum+not match", "sha256+mismatch", "sha256+not match", "empreinte+differente", "empreinte+ne correspond", "badzipfile", "not a zip file"]),
    ("download", 0, true, &["not downloaded properly", "max retries exceeded", "connection aborted", "connection reset", "proxyerror", "getaddrinfo failed", "client error: ", "server error: "]),
    ("download", 0, false, &["connection timed out", "connection refused", "read timed out", "connection+refusee", "unable to download"]),
    ("inuse", 0, false, &["being used by another process", "utilise par un autre processus"]),
    ("busy", 0, false, &["another installation is already in progress", "another installation is in progress", "autre installation est deja en cours", "autre installation est en cours"]),
    ("newer", 0, false, &["newer version+already installed", "version plus recente+installee", "version superieure+installee", "another version of this product is already installed", "autre version de ce produit est deja installee"]),
    ("package", 0, false, &["installation package could not be opened", "package d'installation n'a pas pu etre ouvert", "package d'installation ne peut pas etre ouvert"]),
    ("antivirus", 0, false, &["contains a virus", "contient un virus", "virus+detect", "virus+bloque", "virus+blocked"]),
    ("policy", 0, false, &["forbidden by system policy", "blocked by group policy", "interdite par la strategie", "bloque par une strategie"]),
    ("late", 0, true, &["timed out after+seconds"]),
    ("missing", 0, false, &["no such file or directory", "cannot find the file specified", "fichier specifie est introuvable"]),
    ("rights", 0, false, &["access is denied", "access denied", "acces refuse", "acces est refuse", "permission denied", "requires elevation", "necessite une elevation"]),
    ("cancelled", 0, false, &["cancelled by the user", "canceled by the user", "annulee par l'utilisateur", "user cancelled installation"]),
    ("proof", 1, true, &["not been found in system"]),
    ("fatal", 1, false, &["fatal error during installation", "erreur irrecuperable lors de l'installation"]),
    ("reboot", 2, false, &["reboot required", "restart required", "redemarrage necessaire", "redemarrage requis"]),
    ("script", 3, true, &["traceback (most recent call last)"]),
];

/// Codes Windows et Windows Installer, sous forme HRESULT ou « WinError ».
fn windows(code: u32) -> Option<(&'static str, u8)> {
    Some(match code {
        5 | 740 => ("rights", 0),
        2 | 3 => ("missing", 0),
        32 | 33 => ("inuse", 0),
        39 | 112 => ("disk", 0),
        225 | 226 => ("antivirus", 0),
        1260 => ("policy", 0),
        12002 | 12007 | 12029 | 12030 => ("download", 0),
        _ => return installer(code),
    })
}
/// Les seuls codes assez particuliers pour être reconnus derrière « erreur » ou « code ».
fn installer(code: u32) -> Option<(&'static str, u8)> {
    Some(match code {
        1602 => ("cancelled", 0),
        1612 | 1619 | 1620 => ("package", 0),
        1618 => ("busy", 0),
        1625 => ("policy", 0),
        1633 => ("target", 0),
        1638 => ("newer", 0),
        1603 => ("fatal", 1),
        1641 | 3010 => ("reboot", 2),
        _ => return None,
    })
}
const BEFORE_CODE: [&str; 17] = [
    "code",
    "codes",
    "status",
    "statut",
    "etat",
    "error",
    "erreur",
    "exit",
    "exitcode",
    "retour",
    "rc",
    "result",
    "resultat",
    "returncode",
    "returned",
    "returning",
    "with",
];

fn fold(line: &str) -> String {
    line.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            '’' => '\'',
            '\u{a0}' | '\u{202f}' => ' ',
            c => c,
        })
        .collect()
}
/// Un nombre isolé, jamais un morceau de version, de date, d’heure, d’identifiant ou de chemin.
fn number(line: &str, mut each: impl FnMut(u32, &str)) {
    let bytes = line.as_bytes();
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || !b.is_ascii();
    let joint = |b: u8| b".,:/\\-".contains(&b);
    let mut end = 0;
    while let Some(start) = (end..bytes.len()).find(|&i| bytes[i].is_ascii_digit()) {
        end = start + bytes[start..].iter().take_while(|b| word(**b)).count();
        let inside = start > 0 && word(bytes[start - 1])
            || start > 1
                && joint(bytes[start - 1])
                && word(bytes[start - 2])
                && bytes[start - 1] != b':'
            || end + 1 < bytes.len() && joint(bytes[end]) && word(bytes[end + 1]);
        if inside {
            continue;
        }
        let token = &line[start..end];
        let negative = start > 0 && bytes[start - 1] == b'-';
        let value = match token.strip_prefix("0x") {
            Some(hex) => i64::from_str_radix(hex, 16).ok(),
            None => token
                .parse::<i64>()
                .ok()
                .map(|n| if negative { (1 << 32) - n } else { n }),
        };
        let before = line[..start]
            .trim_end_matches([' ', '\t', ':', '=', '(', '[', '{', '<', '\'', '"', '#', '-']);
        let before = &before[before
            .rfind(|c: char| !c.is_alphanumeric())
            .map_or(0, |i| i + 1)..];
        if let Some(value) = value.and_then(|n| u32::try_from(n).ok()) {
            each(value, before);
        }
    }
}

pub(super) fn cause(raw: &str) -> Option<Value> {
    let mut start = raw.len().saturating_sub(TAIL);
    while !raw.is_char_boundary(start) {
        start += 1;
    }
    // (rang, incertain, dernière ligne d’abord) : la plus petite clé l’emporte.
    let mut best: Option<((u8, bool, Reverse<usize>), &'static str)> = None;
    for (at, line) in raw[start..].lines().enumerate() {
        let line = fold(line);
        let mut keep = |key: &'static str, rank: u8, certain: bool| {
            let order = (rank, !certain, Reverse(at));
            if best.as_ref().is_none_or(|(o, _)| order < *o) {
                best = Some((order, key));
            }
        };
        for (key, rank, certain, any) in TEXTS {
            if any
                .iter()
                .any(|all| all.split('+').all(|part| line.contains(part)))
            {
                keep(key, *rank, *certain);
            }
        }
        number(&line, |value, before| {
            let found = if value >> 16 == 0x8007 {
                windows(value & 0xffff)
            } else if before == "winerror" {
                windows(value)
            } else if before == "errno" {
                match value {
                    2 => Some(("missing", 0)),
                    13 => Some(("rights", 0)),
                    28 => Some(("disk", 0)),
                    _ => None,
                }
            } else if BEFORE_CODE.contains(&before) {
                installer(value)
            } else {
                None
            };
            if let Some((key, rank)) = found {
                keep(key, rank, true);
            }
        });
    }
    best.map(|((_, doubt, _), key)| json!({"key":key,"certain":!doubt}))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key(raw: &str) -> String {
        cause(raw).map_or("–".into(), |c| {
            format!(
                "{}{}",
                c["key"].as_str().unwrap(),
                if c["certain"] == true { "" } else { "?" }
            )
        })
    }
    #[test]
    fn messages_de_l_agent_et_de_windows() {
        for (raw, expected) in [
            ("Missing dependencies: outil-b(>=2)", "depends"),
            ("Conflicting packages installed: outil-c", "conflict"),
            ("This package requires a newer Wapt agent. Minimum version: 2.7", "agent"),
            ("This package requires at least 4 GB free space. Your drive where WAPT is installed has only 1 GB free space", "disk"),
            ("OSError: [Errno 28] No space left on device", "disk"),
            ("Espace insuffisant sur le disque", "disk?"),
            ("Il n’y a pas assez… erreur 0x80070070", "disk"),
            ("The package a (=1) in C:\\x does not contain a signature", "signature"),
            ("Check_package_signature failed for a", "signature"),
            ("Le certificat a expiré", "signature?"),
            ("Error in package a, files corrupted, SHA not matching for x", "corrupt"),
            ("Package file a.wapt not downloaded properly.", "download"),
            ("404 Client Error: Not Found for url: https://exemple.test/a", "download"),
            ("PermissionError: [WinError 32] fichier occupé", "inuse"),
            ("Le fichier est utilisé par un autre processus", "inuse?"),
            ("Command 'msiexec /i x.msi' returned non-zero exit status 1618.", "busy"),
            ("returned non-zero exit status 1638.", "newer"),
            ("MSI Error : 1619", "package"),
            ("[WinError 225] Opération non terminée, le fichier contient un virus", "antivirus"),
            ("Command 'setup.exe' timed out after 600 seconds with output ''", "late"),
            ("PermissionError: [Errno 13] Permission denied", "rights"),
            ("ExitCode: -2147024891", "rights"),
            ("exit status 2147942405", "rights"),
            ("Accès refusé.", "rights?"),
            ("The uninstall key: {X} has not been found in system registry after software installation.", "proof"),
            ("Erreur=1603", "fatal"),
            ("Code de retour : 3010", "reboot"),
            ("0x80070BC2", "reboot"),
            ("Installation annulée par l'utilisateur", "cancelled?"),
            ("Traceback (most recent call last):\n  File \"setup.py\", line 12", "script"),
            ("0x800704EC", "policy"),
            ("0x80072EE7", "download"),
        ] {
            assert_eq!(key(raw), expected, "{raw}");
        }
    }
    #[test]
    fn un_nombre_quelconque_n_est_pas_un_code() {
        for raw in [
            "",
            "ok",
            "Installing 7-Zip 9.38.0-1",
            "File \"setup.py\", line 1603, in install",
            "KB1618",
            "error 16180",
            "error 1.1618",
            "error 1618.5",
            "16:18 status 16:18",
            "1618 fichiers copiés",
            "Version 1603",
            "code 1618-2",
            "x1618",
            "error 5",
            "exit status 32",
            "exit status 0",
            "error A1603",
            "0x80040005",
            "0x180070005",
            "code 99999999999999999999",
            "Verifying signature: OK",
            "sha256: abcdef",
            "architecture: x64",
            "timeout=600",
            "Installing antivirus",
            "Aucun virus",
            "-1618",
            "code é1618",
            "erreurs/1603/x",
        ] {
            assert_eq!(key(raw), "–", "{raw}");
        }
        // Une fin de phrase ou une parenthèse ne cache pas le code.
        for raw in [
            "(erreur 1618)",
            "status 1618, arrêt",
            "code:1618",
            "returned 1618: busy",
            "code <1618>",
        ] {
            assert_eq!(key(raw), "busy", "{raw}");
        }
    }
    #[test]
    fn la_cause_precise_puis_la_derniere_ligne() {
        let trace = "Traceback (most recent call last):\n";
        assert_eq!(
            key(&format!(
                "{trace}error 1603\nPermissionError: [WinError 32]"
            )),
            "inuse"
        );
        assert_eq!(key(&format!("{trace}exit status 3010")), "reboot");
        assert_eq!(key("code 3010\nerror 1603"), "fatal");
        assert_eq!(key("error 1603\ncode 3010"), "fatal");
        assert_eq!(key("Access denied\nerror 1618"), "busy");
        assert_eq!(key("error 1618\nAccess denied"), "busy");
        assert_eq!(key("Accès refusé\nerror 1603"), "rights?");
        assert_eq!(key("error 1618\nerror 1638"), "newer");
        assert_eq!(key("disk full\naccess denied"), "rights?");
        // Seule la fin d’un très long journal est relue, sans couper un caractère.
        let long = format!("error 1618\n{}", "é".repeat(TAIL));
        assert_eq!(key(&long), "–");
        assert_eq!(key(&format!("{long}\nerror 1618")), "busy");
    }
    #[test]
    fn rien_du_journal_ne_sort_et_la_page_connait_chaque_cle() {
        let out = cause("C:\\Users\\prenom.nom\\x : error 1618 jeton-fictif").unwrap();
        assert_eq!(out, json!({"key":"busy","certain":true}));
        let page = include_str!("../../interface/erreurs.js");
        let codes = (0..=0xffff).filter_map(windows).map(|(k, _)| k);
        for key in TEXTS.iter().map(|t| t.0).chain(codes) {
            assert!(page.contains(&format!("\n  {key}:[")), "{key}");
        }
    }
}
