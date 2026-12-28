//! Transformation pure d'un contrôle WAPT de poste. La vérification de la
//! provenance du paquet et sa signature appartiennent à l'appelant.
use std::collections::BTreeSet;

const BAD: &str = "Contrôle WAPT incomplet, ambigu ou non pris en charge.";
const TARGET: &str = "Le paquet ne correspond pas à la fiche WAPT du poste.";
const INVALID: &str = "Dépendance WAPT ambiguë, répétée ou non prise en charge.";
const STALE: &str = "La liste ou l’ordre des dépendances a changé. Relisez le paquet du poste.";
const MAX: usize = 256 * 1024;
type Res<T> = Result<T, String>;

fn valid_uuid(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    let id = lower.strip_prefix("rnd-").unwrap_or(&lower);
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
        && !matches!(
            id,
            "00000000-0000-0000-0000-000000000000" | "ffffffff-ffff-ffff-ffff-ffffffffffff"
        )
}

fn increment(version: &str) -> Res<String> {
    let (main, release) = version.split_once('-').unwrap_or((version, "0"));
    let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if version.len() > 100 || !main.split('.').all(number) || !number(release) {
        return Err(BAD.into());
    }
    let next = release
        .parse::<u32>()
        .ok()
        .and_then(|n| n.checked_add(1))
        .ok_or(BAD)?;
    Ok(format!("{main}-{next}"))
}

fn token(s: &str) -> bool {
    (1..=255).contains(&s.len())
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && !s.ends_with('.')
        && !s.contains("..")
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.+".contains(&b))
}
fn package(term: &str) -> Res<&str> {
    if term.trim() != term || term.chars().any(char::is_control) {
        return Err(INVALID.into());
    }
    let name = if let Some((name, tail)) = term.split_once('(') {
        let spec = tail.strip_suffix(')').ok_or(INVALID)?.trim_matches(' ');
        let version = [">=", "<=", "==", "=", ">", "<"]
            .into_iter()
            .find_map(|op| spec.strip_prefix(op))
            .ok_or(INVALID)?
            .trim_start_matches(' ');
        if !token(version) || !version.as_bytes()[0].is_ascii_digit() {
            return Err(INVALID.into());
        }
        name.trim_end_matches(' ')
    } else {
        term
    };
    if !token(name) {
        return Err(INVALID.into());
    }
    let base = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    if matches!(base.as_str(), "CON" | "PRN" | "NUL" | "AUX")
        || (base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && base.as_bytes()[3].is_ascii_digit())
    {
        return Err(INVALID.into());
    }
    Ok(name)
}
fn verify(terms: &[String], uuid: &str) -> Res<()> {
    let mut names = BTreeSet::new();
    for term in terms {
        let name = package(term)?;
        if name.eq_ignore_ascii_case(uuid) || !names.insert(name.to_ascii_lowercase()) {
            return Err(INVALID.into());
        }
    }
    Ok(())
}
fn signed(key: &str) -> bool {
    matches!(
        key,
        "signature"
            | "signer"
            | "signer_fingerprint"
            | "signature_date"
            | "signed_attributes"
            | "signer_certificate"
    )
}
struct Control<'a> {
    lines: Vec<(&'a str, String)>,
    terms: Vec<String>,
    next: String,
    bom: &'a str,
    eol: &'static str,
    final_eol: bool,
    has_depends: bool,
}
fn parse<'a>(raw: &'a str, uuid: &str) -> Res<Control<'a>> {
    if !valid_uuid(uuid) {
        return Err(TARGET.into());
    }
    if raw.len() > MAX {
        return Err(BAD.into());
    }
    let body = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let eol = if body.contains("\r\n") { "\r\n" } else { "\n" };
    let final_eol = body.ends_with(eol);
    let mut keys = BTreeSet::new();
    let mut ctrl = Control {
        lines: vec![],
        terms: vec![],
        next: String::new(),
        bom: &raw[..raw.len() - body.len()],
        eol,
        final_eol,
        has_depends: false,
    };
    let mut deps = String::new();
    let mut previous = String::new();
    let mut ended = false;
    for line in body.strip_suffix(eol).unwrap_or(body).split(eol) {
        if line.chars().any(|c| {
            (c.is_control() && c != '\t')
                || matches!(c,'\u{feff}'|'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        }) {
            return Err(BAD.into());
        }
        if line.trim().is_empty() {
            ended = true;
            ctrl.lines.push((line, String::new()));
            continue;
        }
        if ended {
            return Err(BAD.into());
        }
        if line.starts_with([' ', '\t']) {
            if previous.is_empty()
                || matches!(
                    previous.as_str(),
                    "section" | "package" | "version" | "package_uuid" | "filename" | "localpath"
                )
                || line
                    .trim_start()
                    .split_once(':')
                    .is_some_and(|(k, _)| token(k.trim()))
            {
                return Err(BAD.into());
            }
            if previous == "depends" {
                if !deps.ends_with(',') {
                    return Err(INVALID.into());
                }
                deps.push_str(line.trim());
            } else if !signed(&previous) {
                ctrl.lines.push((line, String::new()))
            }
            continue;
        }
        let (key, value) = line.split_once(':').ok_or(BAD)?;
        let key = key.trim_end_matches([' ', '\t']).to_ascii_lowercase();
        if key.is_empty()
            || !key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
            || !keys.insert(key.clone())
        {
            return Err(BAD.into());
        }
        let value = value.trim_matches([' ', '\t']);
        match key.as_str() {
            "package" if !value.eq_ignore_ascii_case(uuid) => return Err(TARGET.into()),
            "section" if !value.eq_ignore_ascii_case("host") => return Err(TARGET.into()),
            "version" => ctrl.next = increment(value)?,
            "filename" | "localpath" if !value.is_empty() && !token(value) => {
                return Err(BAD.into())
            }
            "depends" => {
                ctrl.has_depends = true;
                deps.push_str(value)
            }
            _ => (),
        }
        previous = key.clone();
        if !signed(&key) {
            ctrl.lines.push((line, key))
        }
    }
    if !["section", "package", "version"]
        .iter()
        .all(|k| keys.contains(*k))
    {
        return Err(BAD.into());
    }
    if !deps.is_empty() {
        ctrl.terms = deps
            .split(',')
            .map(|s| s.trim_matches([' ', '\t']).to_owned())
            .collect();
        verify(&ctrl.terms, uuid)?;
    }
    Ok(ctrl)
}

pub fn dependencies(control: &str, uuid: &str) -> Result<Vec<String>, String> {
    Ok(parse(control, uuid)?.terms)
}

pub fn change(
    control: &str,
    uuid: &str,
    term: &str,
    restore: bool,
    original: &[String],
) -> Result<String, String> {
    let parsed = parse(control, uuid)?;
    verify(original, uuid)?;
    let index = original.iter().position(|v| v == term).ok_or(INVALID)?;
    let mut reduced = original.to_vec();
    reduced.remove(index);
    let (expected, wanted) = if restore {
        (reduced.as_slice(), original)
    } else {
        (original, reduced.as_slice())
    };
    if parsed.terms != expected {
        return Err(STALE.into());
    }
    let deps = wanted.join(", ");
    let mut out = String::from(parsed.bom);
    for (i, (line, key)) in parsed.lines.iter().enumerate() {
        if i > 0 {
            out.push_str(parsed.eol)
        }
        let value = match key.as_str() {
            "version" => &parsed.next,
            "depends" => &deps,
            _ => {
                out.push_str(line);
                continue;
            }
        };
        let prefix = line.split_once(':').ok_or(BAD)?.0;
        out.push_str(prefix);
        out.push_str(": ");
        out.push_str(value);
        if key == "version" && !parsed.has_depends {
            out.push_str(parsed.eol);
            out.push_str("depends           : ");
            out.push_str(&deps)
        }
    }
    if parsed.final_eol {
        out.push_str(parsed.eol)
    }
    if out.len() > MAX {
        return Err(BAD.into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "A0000000-0000-4000-8000-000000000001";
    fn body(dep: &str) -> String {
        format!("\u{feff}package : {}\r\nsection : host\r\nversion : 1.0-1\r\ndepends : {dep}\r\nconflicts : autre\r\npackage_uuid : 123\r\ndescription_fr : Été\r\nsignature : old\r\n more\r\nsigner : abc\r\nsignature_date : d\r\nsigned_attributes : x\r\nsigner_fingerprint : z\r\n",ID.to_lowercase())
    }
    #[test]
    fn exact_roundtrip() {
        let src = body("suite, Suite-extra (>= 1.9-3),\r\n  util (=2)");
        let d = dependencies(&src, ID).unwrap();
        assert_eq!(d, ["suite", "Suite-extra (>= 1.9-3)", "util (=2)"]);
        let removed = change(&src, ID, &d[1], false, &d).unwrap();
        assert_eq!(
            removed,
            body("suite, util (=2)")
                .split("signature :")
                .next()
                .unwrap()
                .replace("1.0-1", "1.0-2")
        );
        let restored = change(&removed, ID, &d[1], true, &d).unwrap();
        assert!(restored.contains("version : 1.0-3\r\n"));
        assert_eq!(dependencies(&restored, ID).unwrap(), d);
        assert!(change(&src, ID, "suite-extra", false, &d).is_err());
    }
    #[test]
    fn block_stale_or_ambiguous_edits() {
        let d = dependencies(&body("a,b,c"), ID).unwrap();
        for other in ["a,b,c", "a,c,x", "c,a", "a,c (>=1)", "A,c", "a,a", "a,"] {
            assert!(change(&body(other), ID, "b", true, &d).is_err());
        }
        for bad in [
            "../path",
            "C:\\bad",
            "--x",
            "a,b,a (=3)",
            "x, X",
            "a;b",
            "a, b|c",
            "a (>1) (<=3)",
            "x (=)",
            "NUL",
            "a (>=../x)",
            "a,,b",
            "x\nversion:1",
            "x\r\n package : y",
        ] {
            assert!(dependencies(&body(bad), ID).is_err(), "{bad}");
        }
        for bad in [
            body("x").replace("host", "base"),
            body("x").replace("1.0-1", "1.0-x"),
            body("x") + "Depends: a\r\n",
            body("x") + "package : x\r\n",
            body("x").replace("000001", "000002"),
        ] {
            assert!(dependencies(&bad, ID).is_err());
        }
    }
    #[test]
    fn one_and_none() {
        for (start, second) in [("0", "0-1"), ("0-5", "0-6")] {
            let s = format!("package:RND-{ID}\nversion:{start}\nsection:host\ndepends: a");
            let id = format!("rnd-{ID}");
            let d = dependencies(&s, &id).unwrap();
            let next = change(&s, &id, "a", false, &d).unwrap();
            assert!(next.contains(&format!("version: {second}\n")));
            assert_eq!(dependencies(&next, &id).unwrap().len(), 0);
            let restored =
                change(next.split("\ndepends").next().unwrap(), &id, "a", true, &d).unwrap();
            assert_eq!(dependencies(&restored, &id).unwrap(), d);
        }
    }

    #[test]
    fn no_hidden_fields_or_foreign_paths() {
        for field in [
            "filename : ../package.wapt",
            "localpath : C:\\paquet",
            "description : notice\u{2028}depends : extra",
            "version : 0-4294967295",
        ] {
            assert!(dependencies(&(body("suite") + field), ID).is_err());
        }
        assert!(increment("0-4294967295").is_err());
    }
}
