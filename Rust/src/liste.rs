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
/// Rejets détaillés. Au-delà, seul leur nombre est donné.
const REJECTS: usize = 200;

/// Les adresses strictement numériques ne sont jamais interprétées comme du DNS.
/// Une adresse IPv4 conservée telle quelle ne passe pas par la réduction du FQDN.
/// Un refus dit pourquoi : la liste se corrige à la source, ligne par ligne.
fn hostname(raw: &str, short: bool) -> Result<&str, String> {
    const NUMBER: &str = "Seulement des chiffres. Un nom de poste contient au moins une lettre.";
    if raw.bytes().all(|c| c.is_ascii_digit()) {
        return Err(NUMBER.into());
    }
    if raw.bytes().all(|c| c.is_ascii_digit() || c == b'.') {
        return match raw.parse::<Ipv4Addr>() {
            Ok(_) => Ok(raw),
            Err(_) => Err("Adresse IPv4 incomplète ou hors limites.".into()),
        };
    }
    let name = raw.strip_suffix('.').unwrap_or(raw);
    if let Some(c) = name
        .chars()
        .find(|c| !c.is_ascii_alphanumeric() && !matches!(c, '-' | '.'))
    {
        return Err(if c.is_whitespace() {
            "Espace dans le nom. Mettez un seul nom par ligne.".into()
        } else if c.is_alphabetic() {
            format!("Lettre « {c} » non admise. Un nom DNS s’écrit sans accent.")
        } else {
            format!("Caractère « {c} » non admis. Lettres, chiffres et tirets seulement.")
        });
    }
    if name.len() > 253 {
        return Err("Nom DNS de plus de 253 caractères.".into());
    }
    for label in name.split('.') {
        if label.is_empty() {
            return Err("Un point de trop dans le nom.".into());
        }
        if label.len() > 63 {
            return Err("Une partie du nom dépasse 63 caractères.".into());
        }
        if label.starts_with('-') || label.ends_with('-') {
            return Err("Un tiret ne peut ni commencer ni finir un nom.".into());
        }
    }
    let name = if short {
        name.split('.').next().unwrap_or(name)
    } else {
        name
    };
    if !name.contains('.') {
        if name.len() > 15 {
            return Err("Nom court de plus de 15 caractères.".into());
        }
        if name.bytes().all(|c| c.is_ascii_digit()) {
            return Err(NUMBER.into());
        }
    }
    Ok(name)
}
/// Sauts de ligne d’un extrait. « \r\n » n’en compte qu’un.
fn breaks(text: &str) -> usize {
    let bytes = text.as_bytes();
    bytes
        .iter()
        .enumerate()
        .filter(|&(i, c)| *c == b'\n' || *c == b'\r' && bytes.get(i + 1) != Some(&b'\n'))
        .count()
}
/// Une entrée refusée, sur une ligne et sans déborder de l’écran.
fn extract(raw: &str) -> String {
    let mut text = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if let Some((at, _)) = text.char_indices().nth(80) {
        text.truncate(at);
        text.push('…');
    }
    text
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
    let origin = m["text"].as_str().unwrap_or("");
    let mut input = source(origin, flag("detect"))?;
    let (short, upper, dedupe) = (flag("short"), flag("upper"), flag("dedupe"));
    let mut seen = HashSet::new();
    let mut names = Vec::new();
    let (mut duplicates, mut invalid, mut col) = (0usize, 0usize, 0usize);
    let mut rejects = Vec::new();
    // La ligne annoncée est celle du texte collé, en-tête et lignes vides compris.
    let (mut line, mut done) = (1usize, 0usize);
    let mut refuse = |line: usize, text: &str, why: String| {
        invalid += 1;
        if rejects.len() < REJECTS {
            rejects.push(json!({"line":line,"text":extract(text),"why":why}));
        }
    };
    while !input.text.is_empty() {
        let start = origin.len() - input.text.len();
        line += breaks(&origin[done..start]);
        done = start;
        let (raw, row_end) = match next_cell(&mut input.text, input.sep) {
            Ok(cell) => cell,
            Err(error) if input.sep.is_some() => return Err(error),
            Err(_) => {
                let end = origin.len() - input.text.len();
                refuse(
                    line,
                    &origin[start..end],
                    "Guillemets mal fermés ou suivis d’un texte.".into(),
                );
                continue;
            }
        };
        let selected = input.sep.is_none() || col == input.index;
        col = if row_end { 0 } else { col + 1 };
        if !selected || raw.is_empty() {
            continue;
        }
        let name = match hostname(raw, short) {
            Ok(name) => name,
            Err(why) => {
                refuse(line, raw, why);
                continue;
            }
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
        "invalid": invalid, "rejects": rejects, "column": input.column, "seq": m["seq"]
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
            "seq":7,"count":7,"duplicates":1,"invalid":0,"rejects":[],"column":""})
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
        assert!(hostname(&long, true).is_err());
        assert!(hostname("123.exemple", true).is_err());
        assert!(hostname("hôte", false).is_err());
    }

    #[test]
    fn chaque_rejet_donne_sa_ligne_et_son_motif() {
        let long = format!("{}.test", "a".repeat(64));
        let text = format!("\u{feff}\r\nPC-01\r\nPC_02;-pc\r\r0123\npc a\nhôte|a..b\n256.1\n{}\n{long}\n\"PC\n9\"\n\"PC9\"X\nPC-01", "b".repeat(16));
        let v = run(&text);
        let rows = v["rejects"].as_array().unwrap();
        let seen = rows
            .iter()
            .map(|r| {
                (
                    r["line"].as_u64().unwrap(),
                    r["text"].as_str().unwrap(),
                    r["why"].as_str().unwrap(),
                )
            })
            .collect::<Vec<_>>();
        for (i, (line, text, why)) in [
            (3, "PC_02", "Caractère « _ »"),
            (3, "-pc", "tiret"),
            (5, "0123", "chiffres"),
            (6, "pc a", "Espace"),
            (7, "hôte", "« ô »"),
            (7, "a..b", "point de trop"),
            (8, "256.1", "IPv4"),
            (9, "bbbbbbbbbbbbbbbb", "15 caractères"),
            (10, "aaaaaaaaaa", "63 caractères"),
            (11, "PC 9", "Espace"),
            (13, "\"PC9\"X", "Guillemets"),
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(seen[i].0, line, "{:?}", seen[i]);
            assert!(
                seen[i].1.starts_with(text) && seen[i].2.contains(why),
                "{:?}",
                seen[i]
            );
        }
        assert_eq!((seen.len(), v["invalid"].as_u64()), (11, Some(11)));
        assert_eq!(
            (v["value"].as_str(), v["duplicates"].as_u64()),
            (Some("PC-01"), Some(1))
        );
        // Dans un tableau, la ligne est celle du fichier et seule la colonne lue est jugée.
        let v = run("nom;hostname\nbureau 1;PC_1\nbureau_2;PC2");
        assert_eq!(
            v["rejects"],
            json!([{"line":2,"text":"PC_1","why":"Caractère « _ » non admis. Lettres, chiffres et tirets seulement."}])
        );
        // Le détail est borné, jamais le compte.
        let v = run(&"PC_1\n".repeat(REJECTS + 9));
        assert_eq!(
            (
                v["rejects"].as_array().unwrap().len(),
                v["invalid"].as_u64()
            ),
            (REJECTS, Some(REJECTS as u64 + 9))
        );
        assert!(
            run(&"é".repeat(300))["rejects"][0]["text"]
                .as_str()
                .unwrap()
                .chars()
                .count()
                == 81
        );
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
