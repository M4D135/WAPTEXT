//! Les documents de travail restent liés au profil Windows, au compte et au
//! périmètre. Aucun chemin, nom de fichier ou octet de stockage ne vient du DOM.
use super::*;
const INVALID: &str = "Espace local illisible. Le fichier existant est conservé.";
const STALE: &str = "L’espace local a changé. Rouvrez-le avant de modifier les relevés.";
const LIMIT: usize = 4 * 1024 * 1024;

#[cfg(any(test, not(windows)))]
thread_local! {static LOCAL: std::cell::RefCell<std::collections::BTreeMap<String,Value>>=Default::default();}
fn empty() -> Value {
    json!({"revision":0,"data":{}})
}
fn change(current: &Value, req: &Value) -> Data {
    let version = current["revision"].as_u64().ok_or(INVALID)?;
    if !current["data"].is_object() {
        return Err(INVALID.into());
    }
    if req["op"] == "load" {
        return Ok(current.clone());
    }
    if req["op"] != "save" || req["expected"] != version || !req["data"].is_object() {
        return Err(STALE.into());
    }
    if req["data"].to_string().len() > LIMIT {
        return Err(
            "Espace local plein. Retirez des données depuis Entretien, puis recommencez.".into(),
        );
    }
    Ok(json!({"revision":version.checked_add(1).ok_or(INVALID)?,"data":req["data"]}))
}

// Un identifiant aléatoire lie les fragments DPAPI à la même écriture.
// Chaque fragment contient aussi le propriétaire, le nombre et sa position.
#[cfg(any(test, windows))]
fn encode(data: &Value, owner: &str, seal: impl Fn(&str) -> Result<String>) -> Result<String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use ring::rand::{SecureRandom, SystemRandom};
    let mut random = [0u8; 16];
    SystemRandom::new().fill(&mut random).map_err(|_| INVALID)?;
    let id = STANDARD.encode(random);
    let text = STANDARD.encode(data.to_string());
    let chunks = text.as_bytes().chunks(100_000);
    let total = chunks.len();
    let mut result = Vec::new();
    for (i, c) in chunks.enumerate() {
        let body = std::str::from_utf8(c).map_err(|_| INVALID)?;
        result.push(seal(&format!("desk1:{owner}:{id}:{total}:{i}:{body}"))?);
    }
    Ok(result.join("\n"))
}
#[cfg(any(test, windows))]
fn decode(text: &str, owner: &str, open: impl Fn(&str) -> Result<String>) -> Data {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let count = text.lines().count();
    if !(1..=60).contains(&count) {
        return Err(INVALID.into());
    }
    let mut all = String::new();
    let mut id = String::new();
    for (i, line) in text.lines().enumerate() {
        if line.len() > 500_000 {
            return Err(INVALID.into());
        }
        let plain = open(line).map_err(|_| INVALID)?;
        if i == 0 {
            id = plain.split(':').nth(2).ok_or(INVALID)?.to_string()
        }
        let header = format!("desk1:{owner}:{id}:{count}:{i}:");
        all.push_str(plain.strip_prefix(&header).ok_or(INVALID)?);
    }
    let bytes = STANDARD.decode(all).map_err(|_| INVALID)?;
    serde_json::from_slice(&bytes).map_err(|_| INVALID.into())
}
impl Directory {
    pub(crate) fn desk(&mut self, req: &Value) -> Data {
        self.expire();
        let owner = self.journal_owner()?;
        #[cfg(any(test, not(windows)))]
        {
            LOCAL.with(|c| {
                let mut map = c.borrow_mut();
                let data = map.entry(owner).or_insert_with(empty);
                let next = change(data, req)?;
                *data = next.clone();
                Ok(next)
            })
        }
        #[cfg(all(windows, not(test)))]
        {
            use crate::native::{seal_directory, unseal_directory};
            use std::{fs, os::windows::fs::MetadataExt};
            let _guard = system::lock("Desk")?;
            let path = crate::profile::config()?.with_file_name(format!("Annuaire-{owner}.bin"));
            let current = match fs::symlink_metadata(&path) {
                Ok(m)
                    if m.is_file() && m.file_attributes() & 0x400 == 0 && m.len() < 30_000_000 =>
                {
                    decode(
                        &fs::read_to_string(&path).map_err(|_| INVALID)?,
                        &owner,
                        unseal_directory,
                    )?
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => empty(),
                _ => return Err(INVALID.into()),
            };
            let next = change(&current, req)?;
            if req["op"] == "save" {
                let sealed = encode(&next, &owner, seal_directory)?;
                crate::profile::atomic_write(&path, sealed.as_bytes())?;
                if fs::read_to_string(path).map_err(|_| INVALID)? != sealed {
                    return Err(INVALID.into());
                }
            }
            Ok(next)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plain(s: &str) -> Result<String> {
        Ok(s.into())
    }
    #[test]
    fn protected_segments_reject_wrong_owner_mixing_loss_and_reordering() {
        let item = json!({"name":"é".repeat(90_000)});
        let encoded = encode(&item, "one", plain).unwrap();
        let second = encode(&item, "one", plain).unwrap();
        assert_eq!(decode(&encoded, "one", plain).unwrap(), item);
        assert!(decode(&encoded, "two", plain).is_err());
        let mut parts: Vec<_> = encoded.lines().collect();
        assert!(decode(parts[0], "one", plain).is_err());
        parts.swap(0, 1);
        assert!(decode(&parts.join("\n"), "one", plain).is_err());
        parts.swap(0, 1);
        parts[1] = second.lines().nth(1).unwrap();
        assert!(decode(&parts.join("\n"), "one", plain).is_err());
    }
    #[test]
    fn local_document_requires_current_revision() {
        let req = json!({"op":"save","expected":0,"data":{"list":[] }});
        let n = change(&empty(), &req).unwrap();
        assert!(change(&n, &req).is_err());
        assert!(change(&n, &json!({"op":"save","expected":1,"data":[]})).is_err());
    }
}

#[cfg(all(test, windows))]
#[test]
fn protected_windows_chunks_roundtrip_without_writing_a_profile() {
    use crate::native::{seal_directory, unseal_directory};
    let owner = "test";
    let doc = json!({"name":"é".repeat(90_000),"revision":17});
    let sealed = encode(&doc, owner, seal_directory).unwrap();
    assert!(sealed.lines().count() > 1);
    assert_eq!(decode(&sealed, owner, unseal_directory).unwrap(), doc);
    assert!(decode(&sealed, "another", unseal_directory).is_err());
}
