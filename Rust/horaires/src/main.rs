//! Moteur autonome. Aucune adresse, commande ou identité paramétrable.
#[cfg(windows)]
mod native;
mod policy;

use serde::{
    de::{self, MapAccess, SeqAccess, Visitor},
    Deserialize,
};
use serde_json::{json, Value};
use std::{
    fmt,
    fs::{File, OpenOptions},
    io::Read,
    path::Path,
    process::ExitCode,
};

const MAX: u64 = 64 * 1024;
// Un JSON contenant deux fois "running" ou "mode" n'a pas d'interprétation sûre.
struct Unique(Value);
impl<'de> Deserialize<'de> for Unique {
    fn deserialize<D: de::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Strict;
        impl<'de> Visitor<'de> for Strict {
            type Value = Unique;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("JSON")
            }
            fn visit_bool<E: de::Error>(self, b: bool) -> Result<Unique, E> {
                Ok(Unique(json!(b)))
            }
            fn visit_u64<E: de::Error>(self, n: u64) -> Result<Unique, E> {
                Ok(Unique(json!(n)))
            }
            fn visit_i64<E: de::Error>(self, n: i64) -> Result<Unique, E> {
                Ok(Unique(json!(n)))
            }
            fn visit_f64<E: de::Error>(self, n: f64) -> Result<Unique, E> {
                Ok(Unique(json!(n)))
            }
            fn visit_unit<E: de::Error>(self) -> Result<Unique, E> {
                Ok(Unique(Value::Null))
            }
            fn visit_str<E: de::Error>(self, s: &str) -> Result<Unique, E> {
                Ok(Unique(json!(s)))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Unique, A::Error> {
                let mut out = vec![];
                while let Some(Unique(v)) = items.next_element()? {
                    out.push(v);
                }
                Ok(Unique(Value::Array(out)))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut items: A) -> Result<Unique, A::Error> {
                let mut out = serde_json::Map::new();
                while let Some((k, Unique(v))) = items.next_entry::<String, Unique>()? {
                    if out.insert(k, v).is_some() {
                        return Err(de::Error::custom("clé répétée"));
                    }
                }
                Ok(Unique(Value::Object(out)))
            }
        }
        d.deserialize_any(Strict)
    }
}

fn parse(bytes: &[u8]) -> Option<Value> {
    serde_json::from_slice::<Unique>(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes))
        .ok()
        .map(|u| u.0)
}

fn open(path: &Path) -> Result<File, String> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_SHARE_READ et FILE_FLAG_OPEN_REPARSE_POINT.
        options.share_mode(1).custom_flags(0x00200000);
    }
    let file = options.open(path).map_err(|_| "Stratégie inaccessible.")?;
    let info = file
        .metadata()
        .map_err(|_| "Fichier de stratégie inaccessible.")?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if info.file_attributes() & 0x400 != 0 {
            return Err("Lien de stratégie interdit.".into());
        }
    }
    if !info.is_file() || info.len() > MAX {
        return Err("Fichier de stratégie invalide ou trop volumineux.".into());
    }
    Ok(file)
}

fn read(file: &File) -> Result<Value, String> {
    let mut data = vec![];
    file.take(MAX + 1)
        .read_to_end(&mut data)
        .map_err(|_| "Lecture impossible.")?;
    if data.len() > MAX as usize {
        return Err("Stratégie trop volumineuse.".into());
    }
    let v = parse(&data).ok_or("JSON de stratégie invalide ou clés en double.")?;
    policy::validate(&v)?;
    Ok(v)
}

#[cfg(any(test, windows))]
#[derive(Debug, PartialEq, Eq)]
enum Activity {
    Idle,
    Busy,
    Unknown,
}

#[cfg(any(test, windows))]
fn activity(bytes: &[u8]) -> Activity {
    use Activity::*;
    let Some(tasks) = parse(bytes) else {
        return Unknown;
    };
    if tasks.get("error").is_some() || tasks.get("success").is_some_and(|s| s != true) {
        return Unknown;
    }
    match (tasks.get("running"), tasks.get("pending")) {
        (Some(Value::Null), Some(Value::Array(queue))) if queue.is_empty() => Idle,
        (Some(Value::Object(_)) | Some(Value::Null), Some(Value::Array(_))) => Busy,
        _ => Unknown,
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [cmd, path] if cmd == "--check" => match open(Path::new(path)).and_then(|f| read(&f)) {
            Ok(_) => {
                println!("Stratégie horaire valide.");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::from(2)
            }
        },
        [cmd, path, day, clock] if cmd == "--preview" => {
            let result = open(Path::new(path)).and_then(|f| read(&f)).and_then(|v| {
                let day = day.to_str().and_then(|n| n.parse().ok()).unwrap_or(0);
                policy::preview(&v, day, clock.to_str().unwrap_or(""))
            });
            match result {
                Ok(data) => {
                    println!("{data}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::from(2)
                }
            }
        }
        [cmd] if cmd == "--tick" => {
            #[cfg(windows)]
            {
                native::tick()
            }
            #[cfg(not(windows))]
            {
                eprintln!("Le pilotage local nécessite Windows.");
                ExitCode::from(3)
            }
        }
        _ => {
            eprintln!("Usage : Waptext-Horaires --check <fichier> ou --preview <fichier> <jour ISO> <HH:MM> ou --tick");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_guess() {
        assert_eq!(
            activity(br#"{"running":null,"pending":[],"done":[{}]}"#),
            Activity::Idle
        );
        for b in [
            r#"{"running":{},"pending":[]}"#,
            r#"{"running":null,"pending":[{}]}"#,
        ] {
            assert_eq!(activity(b.as_bytes()), Activity::Busy);
        }
        for b in [
            "",
            "{}",
            r#"{"pending":[]}"#,
            r#"{"running":null}"#,
            r#"{"running":false,"pending":[]}"#,
            r#"{"running":null,"pending":[],"success":false}"#,
            r#"{"running":{},"running":null,"pending":[]}"#,
            r#"{"running":null,"pending":[]}{}"#,
        ] {
            assert_eq!(activity(b.as_bytes()), Activity::Unknown);
        }
    }
    #[test]
    fn json_strict() {
        assert!(parse(b"\xef\xbb\xbf{}").is_some());
        assert!(parse(br#"{"a":[{"x":true,"\u0078":false}]}"#).is_none());
    }
}
