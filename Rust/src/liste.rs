//! Conversion locale des noms de postes. Aucun accès réseau, disque ou presse-papier.
use serde_json::{json, Value};
use std::collections::HashSet;
use std::net::Ipv4Addr;

const HEADER_NAMES: &[&str] = &[
    "computer_name",
    "computername",
    "nom du poste",
    "nom de la machine",
    "nom ordinateur",
    "hostname",
    "computer_fqdn",
    "fqdn",
];
const BAD_HEADER: &str =
    "Colonne de postes ambiguë ou fichier mal formé. Vérifiez la ligne des en-têtes.";

/// Les adresses strictement numériques ne sont jamais interprétées comme du DNS.
/// Une adresse IPv4 conservée telle quelle ne passe pas par la réduction du FQDN.
fn hostname(raw: &str, short: bool) -> Option<&str> {
    if raw.bytes().all(|c| c.is_ascii_digit() || c == b'.') {
        return raw.parse::<Ipv4Addr>().ok().map(|_| raw);
    }
    let name = raw.strip_suffix('.').unwrap_or(raw);
    if name.len() > 253
        || !name.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
    {
        return None;
    }
    let name = if short { name.split('.').next()? } else { name };
    if !name.contains('.') && (name.len() > 15 || name.bytes().all(|c| c.is_ascii_digit())) {
        return None;
    }
    Some(name)
}

/// Dans un tableau, seul le séparateur choisi sépare deux colonnes.
/// En saisie libre, les espaces font partie du nom et ne le découpent jamais.
fn separator(c: u8, sep: Option<u8>) -> bool {
    matches!(c, b'\r' | b'\n')
        || match sep {
            Some(s) => c == s,
            None => matches!(c, b'\t' | b',' | b';' | b'|'),
        }
}

/// Une cellule reste indivisible, même si elle contient des sauts de ligne
/// ou des guillemets dédoublés. Un guillemet dans un nom le rend invalide.
fn next_cell<'a>(input: &mut &'a str, sep: Option<u8>) -> Result<(&'a str, bool), String> {
    let source = input.trim_start_matches(|c: char| {
        c.is_whitespace() && !(c.is_ascii() && separator(c as u8, sep))
    });
    let bytes = source.as_bytes();
    let mut end = 0;
    let quoted = bytes
        .first()
        .copied()
        .filter(|&b| b == b'"' || (b == b'\'' && sep.is_none()));
    let value = if let Some(q) = quoted {
        end = 1;
        loop {
            let Some(&c) = bytes.get(end) else {
                *input = "";
                return Err(BAD_HEADER.to_owned());
            };
            if c != q {
                end += 1;
            } else if bytes.get(end + 1) == Some(&q) {
                end += 2;
            } else {
                break;
            }
        }
        let name = &source[1..end];
        end += 1;
        let after = end;
        while end < bytes.len() && !separator(bytes[end], sep) {
            end += 1;
        }
        if !source[after..end].trim().is_empty() {
            *input = &source[end..];
            return Err(BAD_HEADER.to_owned());
        }
        name
    } else {
        while end < bytes.len() && !separator(bytes[end], sep) {
            end += 1;
        }
        &source[..end]
    };
    let row_end = matches!(bytes.get(end), None | Some(b'\r' | b'\n'));
    *input = if end == bytes.len() {
        ""
    } else if source[end..].starts_with("\r\n") {
        &source[end + 2..]
    } else {
        &source[end + 1..]
    };
    Ok((value.trim(), row_end))
}

struct Source<'a> {
    text: &'a str,
    column: &'a str,
    index: usize,
    sep: Option<u8>,
}

fn source(text: &str, detect: bool) -> Result<Source<'_>, String> {
    let text = text
        .trim_start_matches('\u{feff}')
        .trim_start_matches(['\r', '\n']);
    let raw = Source {
        text,
        column: "",
        index: 0,
        sep: None,
    };
    if !detect {
        return Ok(raw);
    }
    let Some((first, rest)) = text.split_once(['\r', '\n']) else {
        return Ok(raw);
    };
    let rest = rest.strip_prefix('\n').unwrap_or(rest);
    if !first.contains(['\t', ';', ',']) {
        let header = first.trim().trim_matches('"').trim();
        if HEADER_NAMES
            .iter()
            .any(|key| header.eq_ignore_ascii_case(key))
        {
            return Ok(Source {
                text: rest,
                column: header,
                index: 0,
                sep: None,
            });
        }
        return Ok(raw);
    }
    // Une colonne de noms explicite est prioritaire sur le FQDN.
    for sep in [b'\t', b';', b','] {
        if !first.contains(sep as char) {
            continue;
        }
        let mut line = first;
        let mut columns = Vec::new();
        while !line.is_empty() {
            match next_cell(&mut line, Some(sep)) {
                Ok((name, _)) => columns.push(name),
                Err(_) => {
                    if first.split(sep as char).any(|s| {
                        HEADER_NAMES
                            .iter()
                            .any(|k| s.trim().trim_matches('"').trim().eq_ignore_ascii_case(k))
                    }) {
                        return Err(BAD_HEADER.to_owned());
                    }
                    columns.clear();
                    break;
                }
            }
        }
        for key in HEADER_NAMES {
            let mut ids = columns
                .iter()
                .enumerate()
                .filter(|(_, s)| s.eq_ignore_ascii_case(key));
            if let Some((index, column)) = ids.next() {
                if ids.next().is_some() {
                    return Err(BAD_HEADER.to_owned());
                }
                return Ok(Source {
                    text: rest,
                    column,
                    index,
                    sep: Some(sep),
                });
            }
        }
    }
    Ok(raw)
}

pub fn convert(m: &Value) -> Result<Value, String> {
    let flag = |name: &str| m[name].as_bool().unwrap_or(false);
    let mut input = source(m["text"].as_str().unwrap_or(""), flag("detect"))?;
    let (short, upper, dedupe) = (flag("short"), flag("upper"), flag("dedupe"));
    let mut seen = HashSet::new();
    let mut names = Vec::new();
    let (mut duplicates, mut invalid, mut col) = (0usize, 0usize, 0usize);
    while !input.text.is_empty() {
        let (raw, row_end) = match next_cell(&mut input.text, input.sep) {
            Ok(cell) => cell,
            Err(error) if input.sep.is_some() => return Err(error),
            Err(_) => {
                invalid += 1;
                continue;
            }
        };
        let selected = input.sep.is_none() || col == input.index;
        col = if row_end { 0 } else { col + 1 };
        if !selected || raw.is_empty() {
            continue;
        }
        let Some(name) = hostname(raw, short) else {
            invalid += 1;
            continue;
        };
        let key = name.to_ascii_uppercase();
        if !seen.insert(key.clone()) {
            duplicates += 1;
            if dedupe {
                continue;
            }
        }
        names.push(if upper { key } else { name.to_owned() });
    }
    if flag("sort") {
        names.sort_by_cached_key(|s| s.to_ascii_uppercase());
    }
    Ok(json!({
        "value": names.join("|"), "count": names.len(), "duplicates": duplicates,
        "invalid": invalid, "column": input.column, "seq": m["seq"]
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str) -> Value {
        convert(&json!({"action":"Convert", "text":text, "seq":7, "detect":true, "dedupe":true}))
            .unwrap()
    }

    #[test]
    fn mixed_clipboard() {
        let v =
            run("\u{feff} pc-01\r\nPC-02\t Pc-01 \rPC-03\n\"pc-04\"|'PC-05'; PC-06,\" PC-07 \"");
        assert_eq!(
            v,
            json!({"value":"pc-01|PC-02|PC-03|pc-04|PC-05|PC-06|PC-07",
            "seq":7,"count":7,"duplicates":1,"invalid":0,"column":""})
        );
        assert_eq!(run("\r\n\t | ; , \" \" ")["count"], 0);
        assert_eq!(run("pc1.test.|PC1.TEST")["value"], "pc1.test");
    }

    #[test]
    fn names_short_sort_and_duplicates() {
        let v = convert(
            &json!({"text":"PcZ.site.test|b2|pcz.other.test.|A1|10.2.3.4",
            "short":true,"upper":true,"sort":true,"dedupe":true}),
        )
        .unwrap();
        assert_eq!(v["value"], "10.2.3.4|A1|B2|PCZ");
        assert_eq!(v["duplicates"], 1);
        let v = convert(&json!({"text":"PcZ|pcz|PCZ|A1","dedupe":false})).unwrap();
        assert_eq!(v["value"], "PcZ|pcz|PCZ|A1");
        assert_eq!(v["duplicates"], 2);
    }

    #[test]
    fn validates_ipv4_and_dns_limits() {
        let v = run("pc-|-pc|a..b|bad_name|a.b..|0123|A&B|x`$|192.168.01.1|256.0.0.1|127.1|1.2.3.4.5|0.0.0.0|255.255.255.255");
        assert_eq!(v["value"], "0.0.0.0|255.255.255.255");
        assert_eq!(v["invalid"], 12);
        let long = format!("{}.test", "a".repeat(63));
        let v = run(&format!(
            "{}|{}|{long}|a{long}",
            "a".repeat(15),
            "a".repeat(16)
        ));
        assert_eq!(v["invalid"], 2);
        assert!(hostname(&long, true).is_none());
        assert!(hostname("123.exemple", true).is_none());
        assert!(hostname("hôte", false).is_none());
    }

    #[test]
    fn keeps_quoted_cells_whole() {
        let v = run("PC 1|PC2\t\"PC3,PC4\";\"PC5\nPC6\"|P\"C7|PC8");
        assert_eq!(v["value"], "PC2|PC8");
        assert_eq!(v["invalid"], 4);
        assert_eq!(run("PC1;\"PC2|PC3")["value"], "PC1");
        assert_eq!(run("PC1;\"PC2\"X;PC3")["value"], "PC1|PC3");
    }

    #[test]
    fn excel_columns() {
        let v = run("\u{feff}\r\nip;computer_fqdn;computer_name;status\r\n192.0.2.1;p01.t;P01;\"note;sur\ndeux lignes\"\r\n;p02.t;P02;OK\r\n;;\"P03|PCX\";OK");
        assert_eq!(v["column"], "computer_name");
        assert_eq!(v["value"], "P01|P02");
        assert_eq!(v["invalid"], 1);
        assert_eq!(run("\"HOSTNAME\"\tIP\nWX02\t192.0.2.3")["value"], "WX02");
        assert_eq!(run("ComputerName\nPC01\nPC02")["value"], "PC01|PC02");
        assert_eq!(run("pc01,pc02\npc03,pc04")["value"], "pc01|pc02|pc03|pc04");
        assert_eq!(
            convert(&json!({"text":"hostname\nPC1","detect":false})).unwrap()["value"],
            "hostname|PC1"
        );
        assert!(convert(&json!({"text":"hostname,HostName\nA,B","detect":true})).is_err());
        assert!(convert(&json!({"text":"hostname;comment\nA;\"absent","detect":true})).is_err());
    }

    #[test]
    fn complete_fleet() {
        let names = (1..=2137)
            .map(|i| format!("Poste{i:04}"))
            .collect::<Vec<_>>();
        let source = names.join("\r\n");
        let v = run(&format!("{source}\n{source}"));
        assert_eq!(v["value"], names.join("|"));
        assert_eq!(v["count"], 2137);
        assert_eq!(v["duplicates"], 2137);
    }
}
