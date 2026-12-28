//! Lecture des seules frontières du menu. Aucune réécriture des autres options.
use super::Result;
use std::ops::Range;

const KEY: &str = "grid_hosts_plugins";
const DUP: &str =
    "Il faut une seule clé grid_hosts_plugins et une seule section globale. Fichier ambigu.";
const FORMAT: &str = "Structure INI non reconnue. Aucun changement.";
const ENCODING: &str = "Encodage INI non reconnu.";
pub struct Ini {
    pub bytes: Vec<u8>,
    text: String,
    offset: usize,
    wide: bool,
    big: bool,
    eol: String,
    pub mode: &'static str,
    pub padded: bool,
    value: Range<usize>,
    line: Range<usize>,
}
impl Ini {
    pub fn parse(bytes: Vec<u8>) -> Result<Self> {
        if bytes.is_empty() {
            return Err("Fichier INI vide ou en cours de création.".into());
        }
        if bytes.starts_with(&[255, 254, 0, 0]) || bytes.starts_with(&[0, 0, 254, 255]) {
            return Err("Encodage UTF-32 non pris en charge.".into());
        }
        let big = bytes.starts_with(&[254, 255]);
        let wide = big || bytes.starts_with(&[255, 254]);
        let offset = if wide {
            2
        } else if bytes.starts_with(&[239, 187, 191]) {
            3
        } else {
            0
        };
        let body = &bytes[offset..];
        let text: String = if wide {
            if body.len() % 2 != 0 {
                return Err(ENCODING.into());
            }
            let words: Vec<u16> = body
                .chunks_exact(2)
                .map(|p| {
                    if big {
                        u16::from_be_bytes([p[0], p[1]])
                    } else {
                        u16::from_le_bytes([p[0], p[1]])
                    }
                })
                .collect();
            String::from_utf16(&words).map_err(|_| ENCODING)?
        } else {
            // Les séparateurs et le Base64 sont ASCII. L'association octet
            // pour caractère conserve à l'identique UTF-8, les pages ANSI et
            // les commentaires dans un autre encodage local mono-octet.
            body.iter().map(|b| char::from(*b)).collect()
        };
        if text.contains('\0') {
            return Err(ENCODING.into());
        }
        let mut header = false;
        let mut global = None;
        let mut inside = true;
        let mut entry = None;
        let mut pos = 0;
        let mut eol = String::new();
        while pos < text.len() {
            let end = text[pos..]
                .find(['\r', '\n'])
                .map_or(text.len(), |i| i + pos);
            let next = if text[end..].starts_with("\r\n") {
                end + 2
            } else if end < text.len() {
                end + 1
            } else {
                end
            };
            if eol.is_empty() && end != next {
                eol = text[end..next].to_string()
            }
            let line = text[pos..end].trim_start_matches([' ', '\t']);
            if let Some(after) = line.strip_prefix('[') {
                let (name, tail) = after.split_once(']').ok_or(FORMAT)?;
                let rest = tail.trim_start_matches([' ', '\t']);
                if name.trim().is_empty() || !(rest.is_empty() || rest.starts_with([';', '#'])) {
                    return Err(FORMAT.into());
                }
                header = true;
                inside = name.trim().eq_ignore_ascii_case("global");
                if inside && global.replace(next).is_some() {
                    return Err(DUP.into());
                }
            } else if line
                .get(..KEY.len())
                .is_some_and(|s| s.eq_ignore_ascii_case(KEY))
            {
                let tail = &line[KEY.len()..];
                if !tail.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_') {
                    if entry.is_some() {
                        return Err(DUP.into());
                    }
                    if !inside {
                        return Err("Clé de menu hors de [global]. Vérifiez le profil.".into());
                    }
                    let rhs = tail
                        .trim_start_matches([' ', '\t'])
                        .strip_prefix('=')
                        .ok_or(FORMAT)?
                        .trim_start_matches([' ', '\t']);
                    let start = end - rhs.len();
                    entry = Some((
                        pos..next,
                        start..start + rhs.trim_end_matches([' ', '\t']).len(),
                    ))
                }
            }
            pos = next;
        }
        if eol.is_empty() {
            eol = "\r\n".into()
        }
        let (mode, line, value) = if let Some((line, val)) = entry {
            ("existing", line, val)
        } else if let Some(at) = global {
            ("key", at..at, at..at)
        } else if header {
            ("section", pos..pos, pos..pos)
        } else {
            return Err(FORMAT.into());
        };
        let padded =
            mode != "existing" && value.start > 0 && !text[..value.start].ends_with(['\r', '\n']);
        Ok(Self {
            bytes,
            text,
            offset,
            wide,
            big,
            eol,
            mode,
            padded,
            value,
            line,
        })
    }
    pub fn value(&self) -> &str {
        &self.text[self.value.clone()]
    }
    fn encode(&self, text: String) -> Result<Vec<u8>> {
        let mut out = self.bytes[..self.offset].to_vec();
        if self.wide {
            for ch in text.encode_utf16() {
                let pair = if self.big {
                    ch.to_be_bytes()
                } else {
                    ch.to_le_bytes()
                };
                out.extend(pair)
            }
        } else {
            for c in text.chars() {
                out.push(u8::try_from(u32::from(c)).map_err(|_| ENCODING)?)
            }
        }
        Ok(out)
    }
    pub fn set(&self, value: &str) -> Result<Vec<u8>> {
        let mut s = self.text.clone();
        let mut replacement = String::new();
        if self.mode != "existing" {
            if self.padded {
                replacement.push_str(&self.eol)
            }
            if self.mode == "section" {
                replacement.push_str("[global]");
                replacement.push_str(&self.eol)
            }
            replacement.push_str(KEY);
            replacement.push('=');
        }
        replacement.push_str(value);
        if self.mode != "existing" {
            replacement.push_str(&self.eol)
        }
        s.replace_range(self.value.clone(), &replacement);
        self.encode(s)
    }
    pub fn undo_creation(&self, mode: &str, padded: bool) -> Result<Vec<u8>> {
        if self.mode != "existing" {
            return Err("La clé à restaurer est absente.".into());
        }
        let mut before = &self.text[..self.line.start];
        let after = &self.text[self.line.end..];
        if after.is_empty() {
            if mode == "section" {
                let Some(head) = before.strip_suffix(&format!("[global]{}", self.eol)) else {
                    return self.encode(before.to_owned());
                };
                before = head;
            }
            if padded {
                before = before.strip_suffix(&self.eol).unwrap_or(before)
            }
        }
        self.encode(format!("{before}{after}"))
    }
}
