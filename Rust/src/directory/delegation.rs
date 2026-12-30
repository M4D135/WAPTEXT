//! Lecture d’un objet dans le périmètre de la fiche. Le SID du propriétaire
//! reste tel quel pour éviter une résolution réseau vers un domaine tiers.
use super::{browse, json, permitted, Data, Directory, Result, Value};

pub(super) const UNAVAILABLE: &str =
    "Délégation indisponible. Vérifiez le droit de lecture et relisez la fiche.";

fn target(req: &Value) -> Result<browse::Request> {
    if req["action"] != "DirectoryDelegation" || req.as_object().map(|m| m.len()) != Some(4) {
        return Err(UNAVAILABLE.into());
    }
    browse::Request::parse(
        &json!({"action":"DirectoryBrowse","op":"detail","kind":req["kind"],"dn":req["dn"],"id":req["id"]}),
    )
}

#[cfg(any(test, windows))]
fn owner(sd: &[u8]) -> Option<String> {
    use std::fmt::Write as _;
    let offset = |n: usize| Some(u32::from_le_bytes(sd.get(n..n + 4)?.try_into().ok()?) as usize);
    let at = offset(4)?;
    let acl = offset(16)?;
    if at < 20 || at % 4 != 0 || acl < 20 || acl > sd.len() {
        return None;
    }
    let sid = sd.get(at..)?;
    let count = usize::from(*sid.get(1)?);
    if sid[0] != 1 || !(1..=15).contains(&count) {
        return None;
    }
    let end = 8 + 4 * count;
    let acl_len = usize::from(u16::from_le_bytes(
        sd.get(acl + 2..acl + 4)?.try_into().ok()?,
    ));
    if at < acl + acl_len && at + end > acl {
        return None;
    }
    let parts = sid.get(8..end)?;
    let authority = sid[2..8]
        .iter()
        .fold(0u64, |acc, &v| (acc << 8) | u64::from(v));
    let mut text = format!("S-1-{authority}");
    for part in parts.chunks_exact(4) {
        let _ = write!(text, "-{}", u32::from_le_bytes(part.try_into().ok()?));
    }
    Some(text)
}

#[cfg(any(test, windows))]
pub(super) fn project(id: &str, raw: &[u8]) -> Data {
    let owner = owner(raw).ok_or(UNAVAILABLE)?;
    let mut counts = [[0u32; 2]; 3];
    let mut scoped = 0u32;
    let mut conditional = 0u32;
    let mut properties = [[0u32; 2]; 2];
    super::group_lifecycle::protection::entries(raw, |rule| {
        let (kind, flags, mask) = (rule.kind, rule.flags, rule.mask);
        let origin = if flags & 8 != 0 {
            2
        } else {
            usize::from(flags & 16 != 0)
        };
        let denied = usize::from(matches!(kind, 1 | 6 | 10 | 12));
        counts[origin][denied] += 1;
        scoped += u32::from(matches!(kind, 5 | 6 | 11 | 12));
        conditional += u32::from(matches!(kind, 9..=12));
        if origin != 2 {
            properties[0][denied] += u32::from(mask & 0x10 != 0);
            properties[1][denied] += u32::from(mask & 0x20 != 0);
        }
    })
    .ok_or(UNAVAILABLE)?;
    let protected = u16::from_le_bytes([raw[2], raw[3]]) & 0x1000 != 0;
    Ok(
        json!({"id":id,"owner":owner,"protected":protected,"counts":counts,
        "scoped":scoped,"conditional":conditional,"properties":properties}),
    )
}

impl Directory {
    pub(crate) fn read_delegation(
        &mut self,
        req: &Value,
        stop: &(dyn Fn() -> bool + Sync),
    ) -> Data {
        self.expire();
        permitted(false)?;
        let target = target(req)?;
        if stop() {
            return Err(browse::CANCELLED.into());
        }
        #[cfg(any(windows, test))]
        {
            self.with_account(super::Scope::Directory, |credential| {
                if credential.is_some_and(|c| !c.domain_account()) {
                    return Err(super::CREDENTIAL.into());
                }
                super::system::with_user(credential, || {
                    super::ldap::group_lifecycle::delegation(&target, stop)
                })
            })
        }
        #[cfg(not(any(windows, test)))]
        {
            let _ = target;
            Err(super::WINDOWS.into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_single_scoped_identity_is_accepted() {
        let req = json!({"action":"DirectoryDelegation","kind":"computer","dn":format!("CN=Exemple,{}",super::super::active().parent),"id":"11111111-2222-4333-8444-555555555555"});
        assert!(target(&req).is_ok());
        for (k, v) in [
            ("kind", "all"),
            ("id", ""),
            ("dn", "CN=Test,DC=outside,DC=invalid"),
            ("filter", "*"),
            ("scope", "subtree"),
        ] {
            let mut bad = req.clone();
            bad[k] = json!(v);
            assert!(target(&bad).is_err());
        }
    }
    #[test]
    fn self_relative_owner_and_ace_summary_exclude_private_trustees() {
        let mut sd = vec![0u8; 20];
        sd[0] = 1;
        sd[2..4].copy_from_slice(&0x9004u16.to_le_bytes());
        sd[4] = 20;
        sd[16] = 32;
        sd.extend([1, 1, 0, 0, 0, 0, 0, 5, 18, 0, 0, 0]);
        sd.extend([4, 0, 68, 0, 3, 0, 0, 0]);
        for (kind, flag, mask) in [(0, 0, 16), (1, 16, 32), (0, 8, 32)] {
            sd.extend([
                kind, flag, 20, 0, mask, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 5, 42, 0, 0, 0,
            ]);
        }
        let v = project("id", &sd).unwrap();
        assert_eq!(v["owner"], "S-1-5-18");
        assert_eq!(v["counts"], json!([[1, 0], [0, 1], [1, 0]]));
        assert_eq!(v["properties"], json!([[1, 0], [0, 1]]));
        assert_eq!(v["protected"], true);
        assert!(!v.to_string().contains("S-1-5-42"));
        for n in 0..sd.len() {
            assert!(project("id", &sd[..n]).is_err());
        }
        for (pos, value) in [(4, 32), (4, 24), (4, 0), (21, 16), (40, 99), (16, 4)] {
            let mut raw = sd.clone();
            raw[pos] = value;
            assert!(project("id", &raw).is_err());
        }
    }
}
