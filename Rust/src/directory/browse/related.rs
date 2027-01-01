//! Lien lu à l’envers depuis une fiche : l’équipe d’un responsable, ou ce qui
//! est confié à un groupe. La valeur cherchée est le chemin de la fiche relue,
//! jamais un texte reçu de la page. Chaque ligne redonne son propre lien.
use super::super::{beneath, split_dn};
use super::{
    category, guid, identifiers, in_scope, text, Kind, Related, Request, Result, STALE,
};
use serde_json::{json, Value};
use std::collections::HashSet;

/// Lignes rendues. Au-delà, la lecture est annoncée partielle.
pub(in super::super) const LIMIT: usize = 500;
pub(in super::super) const KEYS: [&str; 9] = [
    "distinguishedName",
    "objectGUID",
    "objectCategory",
    "name",
    "sAMAccountName",
    "userAccountControl",
    "title",
    "manager",
    "managedBy",
];

/// Fiche de départ, lue avant et après. Un changement annule le résultat.
#[derive(Clone, PartialEq, Eq)]
pub(in super::super) struct Subject {
    pub(in super::super) guid: [u8; 16],
    pub(in super::super) dn: String,
    pub(in super::super) sid: Option<Vec<u8>>,
    pub(in super::super) version: u64,
}

#[derive(Default)]
pub(in super::super) struct Found {
    pub(in super::super) guid: [u8; 16],
    pub(in super::super) dn: String,
    pub(in super::super) category: String,
    pub(in super::super) name: String,
    pub(in super::super) account: String,
    pub(in super::super) flags: String,
    pub(in super::super) title: String,
    /// Responsable ou gestionnaire relu sur la ligne elle-même.
    pub(in super::super) link: String,
}

pub(in super::super) struct Scan<'a> {
    request: &'a Request,
    way: Related,
    subject: Subject,
    seen: HashSet<[u8; 16]>,
    rows: Vec<Value>,
    units: Vec<Value>,
    unknown: usize,
    limited: bool,
}

impl<'a> Scan<'a> {
    pub(in super::super) fn start(request: &'a Request, subject: Subject) -> Result<Self> {
        let way = request.related.ok_or(STALE)?;
        if !in_scope(&subject.dn, true)
            || !subject.dn.eq_ignore_ascii_case(&request.base)
            || Some(guid(subject.guid)) != request.id
            || subject.version == 0
        {
            return Err(STALE.into());
        }
        Ok(Self {
            request,
            way,
            subject,
            seen: HashSet::new(),
            rows: Vec::new(),
            units: Vec::new(),
            unknown: 0,
            limited: false,
        })
    }

    pub(in super::super) fn filter(&self) -> String {
        let dn = identifiers::escaped(self.subject.dn.as_bytes());
        match self.way {
            Related::Team => format!("(&{}(manager={dn}))", Kind::User.filter()),
            Related::Uses => format!(
                "(&(|{}{}{})(managedBy={dn}))",
                Kind::Branch.filter(),
                Kind::Computer.filter(),
                Kind::Group.filter()
            ),
        }
    }

    /// Faux quand la limite est atteinte : la lecture s’arrête là.
    pub(in super::super) fn push(&mut self, found: Found) -> Result<bool> {
        if self.seen.len() >= LIMIT {
            self.limited = true;
            return Ok(false);
        }
        let (_, parent) = split_dn(&found.dn).ok_or(STALE)?;
        let branch = &self.request.branch;
        if found.guid == [0; 16]
            || !in_scope(&found.dn, false)
            || !beneath(parent, branch)
                && !(self.way == Related::Uses && found.dn.eq_ignore_ascii_case(branch))
            || !self.seen.insert(found.guid)
        {
            return Err(STALE.into());
        }
        let kind = match (self.way, category(&found.category)) {
            (Related::Team, Ok((Kind::User, kind))) => Some(kind),
            (Related::Uses, Ok((Kind::Branch | Kind::Computer | Kind::Group, kind))) => Some(kind),
            _ => None,
        };
        // Un homonyme ou un lien changé pendant la lecture ne rejoint pas la liste.
        let kind = kind.filter(|_| {
            found.link.eq_ignore_ascii_case(&self.subject.dn) && text(&found.name, 512)
        });
        let Some(kind) = kind else {
            self.unknown += 1;
            return Ok(true);
        };
        let shown = |s: &str| if text(s, 512) { s.to_owned() } else { String::new() };
        let enabled = matches!(kind, "user" | "computer")
            .then(|| found.flags.parse::<u32>().ok().map(|flags| flags & 2 == 0))
            .flatten();
        self.rows.push(json!({"id":guid(found.guid),"dn":found.dn,"kind":kind,"name":found.name,
            "account":shown(&found.account),"title":shown(&found.title),"enabled":enabled}));
        Ok(true)
    }

    /// Droits d’une unité. `None` : sa liste de contrôle n’a pas pu être lue.
    pub(in super::super) fn unit(&mut self, dn: &str, id: &str, acl: Option<&[u8]>) {
        let state = acl
            .zip(self.subject.sid.as_deref())
            .and_then(|(acl, sid)| named(acl, sid))
            .unwrap_or("unreadable");
        self.units.push(json!({"dn":dn,"id":id,"state":state}));
    }

    pub(in super::super) fn finish(mut self, check: Subject) -> Result<Value> {
        if self.subject != check {
            return Err(STALE.into());
        }
        self.rows.sort_by_cached_key(|r| {
            let part = |key: &str| r[key].as_str().unwrap_or_default().to_lowercase();
            (part("name"), part("dn"))
        });
        Ok(json!({"op":"related","id":guid(check.guid),"dn":check.dn,"base":self.request.branch,
            "key":match self.way { Related::Team => "team", Related::Uses => "uses" },
            "rows":self.rows,"units":self.units,"unknown":self.unknown,"limited":self.limited}))
    }
}

/// Règle qui nomme ce groupe : autorisation posée sur l’unité ou reçue de plus haut.
/// Aucun autre bénéficiaire ne sort d’ici.
fn named(acl: &[u8], sid: &[u8]) -> Option<&'static str> {
    let (mut here, mut above, mut denied) = (false, false, false);
    super::super::group_lifecycle::protection::entries(acl, |rule| {
        if rule.trustee != sid {
            return;
        }
        // Un refus nomme aussi le groupe : l’unité n’est pas « sans mention ».
        if !matches!(rule.kind, 0 | 5 | 9 | 11) {
            denied = true
        } else if rule.flags & 16 == 0 {
            here = true
        } else {
            above = true
        }
    })?;
    Some(match (here, above, denied) {
        (true, ..) => "direct",
        (_, true, _) => "inherited",
        (.., true) => "denied",
        _ => "none",
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dn(name: &str) -> String {
        format!("CN={name},OU=Essai,{}", super::super::root())
    }
    fn query(key: &str) -> Value {
        json!({"action":"DirectoryBrowse","op":"related","key":key,"dn":dn("Départ"),
            "kind":if key == "team" { "user" } else { "group" },"id":guid([1;16])})
    }
    fn subject() -> Subject {
        Subject { guid: [1; 16], dn: dn("Départ"), sid: Some(vec![1, 1, 0, 0, 0, 0, 0, 5, 9, 0, 0, 0]), version: 7 }
    }
    fn found(n: u16, link: &str) -> Found {
        let mut id = [0; 16];
        id[..2].copy_from_slice(&n.to_le_bytes());
        id[15] = 9;
        Found {
            guid: id,
            dn: dn(&format!("Compte {n}")),
            category: "CN=Person,CN=Schema".into(),
            name: format!("Compte {n}"),
            account: format!("compte.{n}"),
            flags: "512".into(),
            link: link.into(),
            ..Found::default()
        }
    }

    #[test]
    fn only_the_reread_card_names_the_link_that_is_followed() {
        let refused = |q: &Value| assert!(Request::parse(q).is_err(), "{q}");
        for (key, value) in [
            ("key", json!("manager")),
            ("kind", json!("computer")),
            ("kind", json!("group")),
            ("query", json!("*")),
            ("ldap", json!("(name=*)")),
            ("attribute", json!("managedBy")),
            ("dn", json!("CN=Départ,DC=ailleurs,DC=invalid")),
            ("base", json!("OU=Voisine,DC=ailleurs,DC=invalid")),
            ("id", json!("")),
            ("units", json!([])),
        ] {
            let mut q = query("team");
            q[key] = value;
            refused(&q);
        }
        let mut q = query("uses");
        let unit = json!({"dn":format!("OU=Essai,{}", super::super::root()),"id":guid([4;16])});
        q["units"] = json!(vec![unit.clone(); super::super::UNITS]);
        assert_eq!(Request::parse(&q).unwrap().units.len(), super::super::UNITS);
        q["units"] = json!(vec![unit.clone(); super::super::UNITS + 1]);
        refused(&q);
        for (key, value) in [("dn", json!("OU=Voisine,DC=invalid")), ("id", json!("x")), ("mask", json!(1))] {
            let mut wrong = unit.clone();
            wrong[key] = value;
            q["units"] = json!([wrong]);
            refused(&q);
        }
        let request = Request::parse(&query("team")).unwrap();
        assert_eq!(request.branch, super::super::root());
        let filter = Scan::start(&request, subject()).unwrap().filter();
        assert!(filter.starts_with(r"(&(&(objectCategory=person)(objectClass=user))(manager=\43\4e\3d"), "{filter}");
    }

    #[test]
    fn a_line_that_does_not_name_the_subject_is_counted_but_never_shown() {
        let request = Request::parse(&query("team")).unwrap();
        let mut scan = Scan::start(&request, subject()).unwrap();
        assert!(scan.push(found(1, &dn("DÉPART").replace('É', "é"))).unwrap());
        assert!(scan.push(found(2, &dn("Départ").replace("Essai", "Autre"))).unwrap());
        assert!(scan.push(found(3, "")).unwrap());
        assert!(scan.push(found(1, &dn("Départ"))).is_err(), "identité en double");
        let reply = scan.finish(subject()).unwrap();
        assert_eq!((reply["rows"].as_array().unwrap().len(), &reply["unknown"]), (1, &json!(2)));
        assert_eq!(reply["rows"][0]["enabled"], true);
        assert_eq!(reply["limited"], false);
    }

    #[test]
    fn a_full_list_says_so_and_a_changed_subject_drops_everything() {
        let request = Request::parse(&query("team")).unwrap();
        let mut scan = Scan::start(&request, subject()).unwrap();
        for n in 0..LIMIT as u16 {
            assert!(scan.push(found(n, &dn("Départ"))).unwrap());
        }
        assert!(!scan.push(found(9999, &dn("Départ"))).unwrap());
        let reply = scan.finish(subject()).unwrap();
        assert_eq!(reply["limited"], true);
        assert_eq!(reply["rows"].as_array().unwrap().len(), LIMIT);
        for change in 0..3 {
            let mut after = subject();
            match change {
                0 => after.version += 1,
                1 => after.guid = [2; 16],
                _ => after.dn = dn("Autre"),
            }
            assert!(Scan::start(&request, subject()).unwrap().finish(after).is_err());
        }
        let mut narrow = query("team");
        narrow["base"] = json!(format!("OU=Voisine,{}", super::super::root()));
        let narrow = Request::parse(&narrow).unwrap();
        let mut scan = Scan::start(&narrow, subject()).unwrap();
        assert!(scan.push(found(1, &dn("Départ"))).is_err(), "ligne hors de la branche");
    }

    #[test]
    fn unit_rights_only_tell_whether_this_group_is_named() {
        let sid = subject().sid.unwrap();
        let acl = |entries: &[(u8, u8, &[u8])]| {
            let mut sd = vec![0u8; 20];
            sd[0] = 1;
            sd[2..4].copy_from_slice(&0x8004u16.to_le_bytes());
            sd[16] = 20;
            let size = 8 + entries.iter().map(|(_, _, s)| 8 + s.len()).sum::<usize>();
            sd.extend([4, 0, size as u8, 0, entries.len() as u8, 0, 0, 0]);
            for (kind, flags, sid) in entries {
                sd.extend([*kind, *flags, (8 + sid.len()) as u8, 0, 32, 0, 0, 0]);
                sd.extend(*sid);
            }
            sd
        };
        let other = [1u8, 1, 0, 0, 0, 0, 0, 5, 11, 0, 0, 0];
        for (entries, state) in [
            (vec![(0, 0, &sid[..])], "direct"),
            (vec![(0, 16, &sid[..])], "inherited"),
            (vec![(0, 16, &sid[..]), (0, 0, &sid[..])], "direct"),
            (vec![(1, 0, &sid[..])], "denied"),
            (vec![(1, 0, &sid[..]), (0, 16, &sid[..])], "inherited"),
            (vec![(1, 0, &other[..])], "none"),
            (vec![(0, 0, &other[..])], "none"),
        ] {
            assert_eq!(named(&acl(&entries), &sid), Some(state));
        }
        assert_eq!(named(&[1, 0, 0], &sid), None);
        let request = Request::parse(&query("uses")).unwrap();
        let mut scan = Scan::start(&request, Subject { sid: None, ..subject() }).unwrap();
        scan.unit("OU=X", "id", Some(&acl(&[(0, 0, &sid[..])])));
        assert_eq!(scan.units[0]["state"], "unreadable");
    }
}
