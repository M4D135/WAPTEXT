//! Lecture inverse du groupe principal. Le RID est fourni par la fiche AD
//! du groupe. Seul un SID reconstruit identique, domaine inclus, est retenu.
use super::{category, guid, identifiers, in_scope, Direction, Kind, Request, Result, STALE};
use serde_json::{json, Value};
use std::collections::HashSet;

const MAX_ROWS: usize = 20_000;
const MAX_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone, PartialEq, Eq)]
pub(in super::super) struct Group {
    pub(in super::super) guid: [u8; 16],
    pub(in super::super) dn: String,
    pub(in super::super) sid: [u8; 28],
    pub(in super::super) version: u64,
}

pub(in super::super) struct Scan {
    group: Group,
    ids: HashSet<[u8; 16]>,
    names: HashSet<String>,
    rows: Vec<Value>,
    bytes: usize,
    unknown: usize,
    limited: bool,
}

impl Scan {
    pub(in super::super) fn start(req: &Request, group: Group) -> Result<Self> {
        if req.nested != Some(Direction::Primary)
            || req.kind != Kind::Group
            || !in_scope(&group.dn, true)
            || !group.dn.eq_ignore_ascii_case(&req.base)
            || group.guid == [0; 16]
            || Some(guid(group.guid)) != req.id
            || group.version == 0
            || identifiers::domain_rid(&group.sid).unwrap_or_default() == 0
        {
            return Err(STALE.into());
        }
        Ok(Self {
            group,
            ids: HashSet::new(),
            names: HashSet::new(),
            rows: Vec::new(),
            bytes: 0,
            unknown: 0,
            limited: false,
        })
    }

    pub(in super::super) fn filter(&self) -> String {
        let rid = identifiers::domain_rid(&self.group.sid).expect("SID de groupe vérifié");
        format!(
            "(&(|{}{})(primaryGroupID={rid}))",
            Kind::User.filter(),
            Kind::Computer.filter()
        )
    }

    pub(in super::super) fn push(
        &mut self,
        dn: String,
        id: [u8; 16],
        class: &str,
        sid: Option<&[u8]>,
        rid: &str,
    ) -> Result<bool> {
        if self.ids.len() >= MAX_ROWS || self.bytes.saturating_add(dn.len()) > MAX_BYTES {
            self.limited = true;
            return Ok(false);
        }
        if !in_scope(&dn, true)
            || id == [0; 16]
            || id == self.group.guid
            || dn.eq_ignore_ascii_case(&self.group.dn)
            || !self.ids.insert(id)
            || !self.names.insert(dn.to_lowercase())
        {
            return Err(STALE.into());
        }
        self.bytes += dn.len();
        if sid.and_then(|s| identifiers::primary_sid(s, rid)) != Some(self.group.sid) {
            self.unknown += 1;
            return Ok(true);
        }
        let (kind, tag) = category(class)?;
        if !matches!(kind, Kind::Computer | Kind::User) {
            return Err(STALE.into());
        }
        self.rows.push(json!({"dn":dn,"id":guid(id),"kind":tag}));
        Ok(true)
    }

    pub(in super::super) fn finish(self, check: Group) -> Result<Value> {
        if self.group != check {
            return Err(STALE.into());
        }
        Ok(
            json!({"op":"nestedGroups","key":"primary","id":guid(check.guid),"dn":check.dn,
            "rows":self.rows,"unknown":self.unknown,"limited":self.limited}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dn(n: u16) -> String {
        format!("CN=Lecture-{n},OU=Essai,{}", super::super::root())
    }
    fn sid(n: u16) -> [u8; 28] {
        let mut bytes = [0; 28];
        bytes[..12].copy_from_slice(&[1, 5, 0, 0, 0, 0, 0, 5, 21, 0, 0, 0]);
        bytes[12] = 64;
        bytes[24..26].copy_from_slice(&n.to_le_bytes());
        bytes
    }
    fn query() -> Value {
        json!({"action":"DirectoryBrowse","op":"nestedGroups","key":"primary",
            "dn":dn(0),"kind":"group","id":guid([1;16])})
    }
    fn group() -> Group {
        Group {
            guid: [1; 16],
            dn: dn(0),
            sid: sid(513),
            version: 24,
        }
    }
    fn start() -> Scan {
        Scan::start(&Request::parse(&query()).unwrap(), group()).unwrap()
    }
    #[test]
    fn primary_lookup_has_no_caller_selected_rid_or_search_base() {
        for (k, v) in [
            ("kind", "user"),
            ("kind", "computer"),
            ("base", ""),
            ("rid", "513"),
            ("query", "*"),
            ("ldap", "(name=*)"),
        ] {
            let mut q = query();
            q[k] = json!(v);
            assert!(Request::parse(&q).is_err());
        }
        let mut q = query();
        q["explain"] = json!({"dn":dn(2),"id":guid([2;16])});
        assert!(Request::parse(&q).is_err());
        assert_eq!(start().filter(),"(&(|(&(objectCategory=person)(objectClass=user))(objectCategory=computer))(primaryGroupID=513))");
    }
    #[test]
    fn only_a_complete_matching_sid_is_enough_across_pages() {
        let mut scan = start();
        for n in 1u16..=750 {
            let mut id = [0; 16];
            id[..2].copy_from_slice(&n.to_le_bytes());
            assert!(scan
                .push(dn(n), id, "CN=Person", Some(&sid(1000 + n)), "513")
                .unwrap());
        }
        let mut other = sid(1800);
        other[12] += 1;
        for (n, raw, rid) in [
            (1, Some(&other[..]), "513"),
            (2, None, "513"),
            (3, Some(&other), "999"),
        ] {
            scan.push(dn(800 + n), [10 + n as u8; 16], "CN=Computer", raw, rid)
                .unwrap();
        }
        scan.push(dn(888), [33; 16], "CN=Computer", Some(&sid(1888)), "513")
            .unwrap();
        let reply = scan.finish(group()).unwrap();
        assert_eq!(reply["rows"].as_array().unwrap().len(), 751);
        assert_eq!(reply["rows"][750]["kind"], "computer");
        assert_eq!(reply["limited"], false);
        assert_eq!(reply["unknown"], 3);
        assert!(reply["rows"][0].get("sid").is_none());
    }
    #[test]
    fn duplicate_foreign_or_replaced_identities_drop_the_scan() {
        for change in 0..4 {
            let mut g = group();
            match change {
                0 => g.dn = dn(999),
                1 => g.sid = sid(544),
                2 => g.version += 1,
                _ => g.guid = [3; 16],
            }
            assert!(start().finish(g).is_err());
        }
        let mut scan = start();
        for (name, id) in [
            (dn(1), [1; 16]),
            (dn(0), [2; 16]),
            ("CN=Hors,DC=invalid".into(), [3; 16]),
        ] {
            assert!(scan
                .push(name, id, "CN=Person", Some(&sid(1888)), "513")
                .is_err());
        }
        scan.push(dn(4), [4; 16], "CN=Person", Some(&sid(1888)), "513")
            .unwrap();
        assert!(scan
            .push(dn(5), [4; 16], "CN=Person", Some(&sid(1888)), "513")
            .is_err());
        let mut scan = start();
        scan.bytes = MAX_BYTES;
        assert!(!scan
            .push(dn(4), [4; 16], "CN=Person", Some(&sid(1888)), "513")
            .unwrap());
        assert_eq!(scan.finish(group()).unwrap()["limited"], true);
    }
}
