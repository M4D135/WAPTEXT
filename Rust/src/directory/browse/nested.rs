//! Parcours en largeur à partir d’une fiche relue. Les seuls DN candidats
//! sont les liens directs renvoyés par l’annuaire dans le périmètre actif.
//! La file conserve un chemin court par objet, sans déduire de droits.
use super::super::card::GROUP_LIMIT;
use super::{in_scope, result::guid, Direction, Kind, Request, Result, BAD, STALE};
use serde_json::{json, Value};
use std::collections::{HashSet, VecDeque};
use std::time::{Duration, Instant};

const READS: usize = 128;
const DEPTH: usize = 6;
const NODES: usize = 2048;
const PATHS: usize = 512;
const BYTES: usize = 512 * 1024;

pub(in super::super) struct Page {
    pub(in super::super) dn: String,
    pub(in super::super) guid: [u8; 16],
    pub(in super::super) kind: Kind,
    pub(in super::super) version: Option<u64>,
    pub(in super::super) primary: Option<(String, [u8; 16])>,
    pub(in super::super) primary_read: bool,
    pub(in super::super) privileged: bool,
    pub(in super::super) admin_marker: bool,
    pub(in super::super) sid_read: bool,
    pub(in super::super) links: Vec<String>,
    pub(in super::super) partial: bool,
    pub(in super::super) more: bool,
    /// Attribut de lien absent de la réponse, sans autre indice.
    pub(in super::super) omitted: bool,
}
/// Objet sans aucun lien reçu. Une liste vide et une liste illisible donnent
/// la même réponse LDAP.
pub(in super::super) struct Silent {
    pub(in super::super) dn: String,
    pub(in super::super) guid: [u8; 16],
    pub(in super::super) kind: Kind,
}

// Vérifier seulement une relation déjà observée dans la branche. La règle
// transitive ne couvre pas le groupe principal, qui est lié par SID.
pub(in super::super) fn chain_filter(req: &Request, observed: &Value) -> Option<String> {
    let (dn, id) = req.explain.as_ref()?;
    if observed["reads"].as_u64()? > (READS - 2) as u64
        || !observed["verified"]
            .as_array()?
            .iter()
            .any(|g| g["id"] == *id && g["dn"] == *dn)
    {
        return None;
    }
    let direct = observed["direct"].as_array()?.iter().any(|v| v == dn);
    let indirect = observed["paths"].as_array()?.iter().any(|v| {
        v.as_array().is_some_and(|path| {
            path.last().is_some_and(|v| v == dn) && path.first() != Some(&observed["primary"])
        })
    });
    if !direct && !indirect {
        return None;
    }
    Some(format!(
        "(&{}(memberOf:1.2.840.113556.1.4.1941:={}))",
        req.kind.filter(),
        super::identifiers::escaped(dn.as_bytes())
    ))
}

/// `complete` tranche les objets muets, seulement si rien d’autre ne manque.
pub(in super::super) fn walk(
    req: &Request,
    mut read: impl FnMut(&str, Kind, usize) -> Result<Option<Page>>,
    complete: impl FnOnce(&[Silent]) -> bool,
) -> Result<Value> {
    let dir = req.nested.ok_or(BAD)?;
    let id = req.id.as_deref().ok_or(BAD)?;
    let (key, child) = match dir {
        Direction::Groups => ("groups", Kind::Group),
        Direction::Members if req.kind == Kind::Group => ("members", Kind::All),
        _ => return Err(BAD.into()),
    };
    let clock = Instant::now();
    let mut queue = VecDeque::from([Vec::<String>::new()]);
    let mut known = HashSet::from([req.base.to_lowercase()]);
    let mut ids = HashSet::new();
    let mut direct = Vec::new();
    let mut paths = Vec::new();
    let mut verified = Vec::new();
    let mut own_group = Value::Null;
    let mut silent = Vec::new();
    let mut primary: Option<(String, [u8; 16])> = None;
    let (mut partial, mut limited) = (false, false);
    let (mut reads, mut cycles, mut bytes) = (0usize, 0usize, 0usize);

    'walk: while let Some(path) = queue.pop_front() {
        let dn = path.last().unwrap_or(&req.base);
        let kind = if path.is_empty() { req.kind } else { child };
        if !in_scope(dn, true) {
            return Err(STALE.into());
        }
        let mut start = 0;
        let mut original = None;
        let mut links = HashSet::new();
        loop {
            if reads >= READS || clock.elapsed() >= Duration::from_secs(20) {
                limited = true;
                break 'walk;
            }
            reads += 1;
            let Some(page) = read(dn, kind, start)? else {
                if path.is_empty() || start != 0 {
                    return Err(STALE.into());
                }
                // Le DN est attesté par le lien, mais ses propres relations
                // sont inconnues. Ne jamais rechercher un homonyme ailleurs.
                partial = true;
                break;
            };
            if !page.dn.eq_ignore_ascii_case(dn)
                || page.guid == [0; 16]
                || !matches!(page.kind, Kind::User | Kind::Computer | Kind::Group)
                || (kind != Kind::All && kind != page.kind)
                || (path.is_empty() && guid(page.guid) != id)
                || (dir == Direction::Members
                    && page.kind != Kind::Group
                    && (page.more || !page.links.is_empty()))
                || page.links.len() > GROUP_LIMIT
                || (page.more && !page.partial && page.links.len() != GROUP_LIMIT)
            {
                return Err(STALE.into());
            }
            // Les intervalles ne sont assemblés que sur une même version,
            // dans la même session signée et sur le même contrôleur.
            let identity = (page.guid, page.kind, page.version);
            if start == 0 {
                if !ids.insert(page.guid) {
                    return Err(STALE.into());
                }
                original = Some(identity);
                if dir == Direction::Groups {
                    if path.is_empty() && matches!(page.kind, Kind::User | Kind::Computer) {
                        reads += usize::from(page.primary_read);
                        primary = page
                            .primary
                            .filter(|(dn, id)| in_scope(dn, true) && *id != [0; 16]);
                    } else if page.kind == Kind::Group {
                        if primary.as_ref().is_some_and(|(name, id)| {
                            name.eq_ignore_ascii_case(dn) && page.guid != *id
                        }) {
                            return Err(STALE.into());
                        }
                        let group = json!({"dn":dn,"id":guid(page.guid),"privileged":page.privileged,
                            "adminMarker":page.admin_marker,"sidRead":page.sid_read});
                        if path.is_empty() {
                            own_group = group;
                        } else {
                            verified.push(group);
                        }
                    }
                }
            } else if original != Some(identity) {
                return Err(STALE.into());
            }
            if page.omitted && start == 0 && page.links.is_empty() {
                silent.push(Silent {
                    dn: dn.clone(),
                    guid: page.guid,
                    kind: page.kind,
                });
            } else {
                partial |= page.partial;
            }
            for next in page.links {
                if !in_scope(&next, true) {
                    partial = true;
                    continue;
                }
                let normalized = next.to_lowercase();
                if !links.insert(normalized.clone()) {
                    return Err(STALE.into());
                }
                if !known.insert(normalized.clone()) {
                    if req.base.to_lowercase() == normalized
                        || path.iter().any(|v| v.to_lowercase() == normalized)
                    {
                        cycles += 1;
                    }
                    continue;
                }
                bytes += next.len() + path.iter().map(String::len).sum::<usize>();
                if known.len() > NODES + 1 || paths.len() >= PATHS || bytes > BYTES {
                    limited = true;
                    break 'walk;
                }
                let mut next_path = path.clone();
                next_path.push(next);
                if path.is_empty() {
                    direct.push(next_path[0].clone());
                } else {
                    paths.push(next_path.clone());
                }
                if next_path.len() < DEPTH {
                    queue.push_back(next_path);
                } else {
                    limited = true;
                }
            }
            if !page.more {
                break;
            }
            if page.version.is_none() {
                partial = true;
                break;
            }
            start += GROUP_LIMIT;
        }
        // Le groupe principal est porté par le SID et primaryGroupID.
        // Il est exploré au même niveau que les liens directs, sans être
        // ajouté à memberOf ni proposé comme cible de retrait.
        if path.is_empty() {
            if let Some((name, _)) = &primary {
                if known.insert(name.to_lowercase()) {
                    bytes += name.len();
                    if known.len() > NODES + 1 || bytes > BYTES {
                        limited = true;
                        break;
                    }
                    queue.push_back(vec![name.clone()]);
                }
            }
        }
    }
    // Sans groupe principal, une comparaison reste indéterminée. Relire les
    // droits de chaque objet muet triplerait ses lectures sans rien changer.
    let settled = req.compare && primary.is_none();
    partial = partial || limited || !silent.is_empty() && (settled || !complete(&silent));
    Ok(json!({
        "op":"nestedGroups","id":id,"dn":req.base,"key":key,
        "paths":paths,"direct":direct,"partial":partial,
        "primary":primary.map(|(dn,_)|dn),"verified":verified,"ownGroup":own_group,
        "limited":limited,"cycles":cycles,"reads":reads
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Aucun objet muet attendu dans la plupart des essais.
    fn never(_: &[Silent]) -> bool {
        panic!("preuve non sollicitée")
    }

    fn dn(n: usize) -> String {
        format!("CN=Essai-{n},OU=Essais,{}", super::super::root())
    }
    fn request(kind: &str, key: &str) -> Value {
        json!({"action":"DirectoryBrowse","op":"nestedGroups","key":key,
            "dn":dn(1),"id":guid([1;16]),"kind":kind})
    }
    fn page(n: u8, children: &[usize]) -> Page {
        Page {
            dn: dn(n.into()),
            guid: [n; 16],
            kind: Kind::Group,
            version: Some(12),
            primary: None,
            primary_read: false,
            privileged: false,
            admin_marker: false,
            sid_read: true,
            links: children.iter().map(|n| dn(*n)).collect(),
            partial: false,
            more: false,
            omitted: false,
        }
    }

    #[test]
    fn chain_confirmation_targets_only_a_verified_non_primary_group() {
        let mut raw = request("user", "groups");
        let target = format!("CN=Lecture (*),OU=Essai,{}", super::super::root());
        raw["explain"] = json!({"id":guid([2;16]),"dn":target});
        let req = Request::parse(&raw).unwrap();
        let mut observed =
            json!({"verified":[raw["explain"]],"reads":2,"direct":[target],"paths":[]});
        let filter = chain_filter(&req, &observed).unwrap();
        assert!(
            filter.contains("1.2.840.113556.1.4.1941")
                && !filter.contains("(*)")
                && !filter.contains("Lecture")
        );
        observed["direct"] = json!([]);
        observed["primary"] = json!(target);
        assert!(chain_filter(&req, &observed).is_none());
        observed["paths"] = json!([[dn(3), target]]);
        assert!(chain_filter(&req, &observed).is_some());
        observed["verified"][0]["id"] = json!(guid([3; 16]));
        assert!(chain_filter(&req, &observed).is_none());
        for fail in [
            json!({"dn":target,"id":guid([1;16])}),
            json!({"dn":"CN=Autre,DC=ailleurs,DC=invalid","id":guid([2;16])}),
            json!({"dn":target,"id":guid([2;16]),"filter":"*"}),
        ] {
            raw["explain"] = fail;
            assert!(Request::parse(&raw).is_err());
        }
    }

    #[test]
    fn primary_group_has_its_own_path_and_requires_a_stable_identity() {
        let request = Request::parse(&request("user", "groups")).unwrap();
        for stale in [false, true] {
            let result = walk(&request, |name, _, _| {
                let mut p = if name == dn(1) {
                    let mut user = page(1, &[]);
                    user.kind = Kind::User;
                    user.primary = Some((dn(2), [2; 16]));
                    user.primary_read = true;
                    user
                } else if name == dn(2) {
                    let mut group = page(2, &[3]);
                    if stale {
                        group.guid = [4; 16];
                    }
                    group
                } else {
                    page(3, &[])
                };
                p.privileged = name == dn(3);
                Ok(Some(p))
            }, never);
            if stale {
                assert_eq!(result.unwrap_err(), STALE);
            } else {
                let answer = result.unwrap();
                assert_eq!(answer["primary"], dn(2));
                assert_eq!(answer["direct"], json!([]));
                assert_eq!(answer["paths"], json!([[dn(2), dn(3)]]));
                assert_eq!(answer["verified"][1]["privileged"], true);
                assert_eq!(answer["reads"], 4);
            }
        }
    }
    #[test]
    fn exact_object_and_direction_only() {
        for kind in ["user", "computer", "group"] {
            assert!(Request::parse(&request(kind, "groups")).is_ok());
            assert_eq!(
                Request::parse(&request(kind, "members")).is_ok(),
                kind == "group"
            );
        }
        let mut v = request("group", "groups");
        for key in ["filter", "base", "recursive", "start", "attributes"] {
            v[key] = json!("anything");
            assert!(Request::parse(&v).is_err());
            v.as_object_mut().unwrap().remove(key);
        }
        assert!(Request::parse(&request("all", "groups")).is_err());
        assert!(Request::parse(&request("user", "groups ")).is_err());
        v["dn"] = json!("CN=Externe,DC=autre,DC=invalid");
        assert!(Request::parse(&v).is_err());
        // Une comparaison ne porte que sur les groupes de deux comptes.
        for (kind, key) in [("user", "groups"), ("group", "groups"), ("group", "members")] {
            let mut v = request(kind, key);
            v["compare"] = json!(true);
            assert_eq!(Request::parse(&v).is_ok(), kind == "user");
            v["compare"] = json!("true");
            assert!(Request::parse(&v).is_err());
        }
    }

    #[test]
    fn upward_paths_skip_cycles_repeats_and_external_dns() {
        let q = Request::parse(&request("user", "groups")).unwrap();
        let mut seen = Vec::new();
        let result = walk(&q, |base, kind, start| {
            assert_eq!(start, 0);
            seen.push(base.to_owned());
            let mut item = if base == dn(1) {
                assert_eq!(kind, Kind::User);
                let mut root = page(1, &[2, 3]);
                root.kind = Kind::User;
                root
            } else if base == dn(2) {
                assert_eq!(kind, Kind::Group);
                page(2, &[4])
            } else if base == dn(3) {
                page(3, &[4])
            } else {
                assert_eq!(base, dn(4));
                page(4, &[2])
            };
            item.links.push("CN=Externe,DC=autre,DC=invalid".into());
            Ok(Some(item))
        }, never)
        .unwrap();
        assert_eq!(seen, [dn(1), dn(2), dn(3), dn(4)]);
        assert_eq!(result["paths"], json!([[dn(2), dn(4)]]));
        assert_eq!(result["cycles"], 1);
        assert_eq!(result["partial"], true);
        assert_eq!(result["limited"], false);
        assert!(!result.to_string().contains("Externe"));
    }

    #[test]
    fn downward_members_do_not_follow_user_memberships() {
        let q = Request::parse(&request("group", "members")).unwrap();
        let result = walk(&q, |base, kind, _| {
            if base == dn(1) {
                assert_eq!(kind, Kind::Group);
                return Ok(Some(page(1, &[2])));
            }
            assert_eq!(kind, Kind::All);
            if base == dn(2) {
                return Ok(Some(page(2, &[3, 4])));
            }
            let mut leaf = if base == dn(3) {
                page(3, &[])
            } else {
                page(4, &[])
            };
            leaf.kind = if base == dn(3) {
                Kind::User
            } else {
                Kind::Computer
            };
            Ok(Some(leaf))
        }, never)
        .unwrap();
        assert_eq!(result["paths"], json!([[dn(2), dn(3)], [dn(2), dn(4)]]));
        assert_eq!(result["partial"], false);
        assert_eq!(result["reads"], 4);
    }

    #[test]
    fn ranges_resume_only_on_the_same_observed_version() {
        let q = Request::parse(&request("group", "members")).unwrap();
        for change in [false, true] {
            let result = walk(&q, |base, _, start| {
                if base != dn(1) {
                    return Ok(None);
                }
                let mut p = page(1, &[]);
                if start == 0 {
                    p.links = (2..2 + GROUP_LIMIT).map(dn).collect();
                    p.more = true;
                } else {
                    assert_eq!(start, GROUP_LIMIT);
                    p.links.push(dn(2 + GROUP_LIMIT));
                    if change {
                        p.version = Some(13);
                    }
                }
                Ok(Some(p))
            }, never);
            if change {
                assert_eq!(result.unwrap_err(), STALE);
            } else {
                let v = result.unwrap();
                assert_eq!(v["direct"].as_array().unwrap().len(), GROUP_LIMIT + 1);
                assert_eq!(v["reads"], READS);
                assert_eq!(v["partial"], true);
                assert_eq!(v["limited"], true);
            }
        }
        let result = walk(&q, |_, _, start| {
            assert_eq!(start, 0);
            let mut p = page(1, &[]);
            p.more = true;
            p.partial = true;
            p.version = None;
            Ok(Some(p))
        }, never)
        .unwrap();
        assert_eq!(result["partial"], true);
        assert_eq!(result["reads"], 1);
    }

    #[test]
    fn stale_missing_ambiguous_and_cancelled_reads_fail_closed() {
        let q = Request::parse(&request("group", "groups")).unwrap();
        assert!(walk(&q, |_, _, _| Ok(None), never).is_err());
        assert!(walk(&q, |_, _, _| Ok(Some(page(2, &[]))), never).is_err());
        assert!(walk(&q, |_, _, _| Ok(Some(page(1, &[2, 2]))), never).is_err());
        assert!(walk(&q, |base, _, _| {
            let mut p = page(1, &[2]);
            p.dn = base.to_owned();
            Ok(Some(p))
        }, never)
        .is_err());
        let err = walk(&q, |base, _, _| {
            if base == dn(1) {
                Ok(Some(page(1, &[2])))
            } else {
                Err("Interrompu".into())
            }
        }, never);
        assert_eq!(err.unwrap_err(), "Interrompu");
        let mut level = 0u8;
        let result = walk(&q, |_, _, _| {
            level += 1;
            Ok(Some(page(level, &[level as usize + 1])))
        }, never)
        .unwrap();
        assert_eq!(result["reads"], DEPTH);
        assert_eq!(result["limited"], true);
        assert_eq!(result["partial"], true);
    }

    #[test]
    fn a_silent_object_is_complete_only_with_a_proof() {
        let q = Request::parse(&request("group", "members")).unwrap();
        let silent = |n, broken: bool| {
            let mut p = page(n, &[]);
            p.omitted = !broken;
            p.partial = true;
            p
        };
        for proven in [true, false] {
            let result = walk(
                &q,
                |name, _, _| {
                    Ok(Some(if name == dn(1) {
                        page(1, &[2, 3])
                    } else if name == dn(2) {
                        silent(2, false)
                    } else {
                        silent(3, false)
                    }))
                },
                |rows| {
                    let names: Vec<_> = rows.iter().map(|v| v.dn.clone()).collect();
                    assert_eq!(names, [dn(2), dn(3)]);
                    proven
                },
            )
            .unwrap();
            assert_eq!(result["partial"], !proven);
        }
        // Une autre lacune suffit. Aucune lecture supplémentaire n’est lancée.
        let result = walk(
            &q,
            |name, _, _| {
                Ok(Some(if name == dn(1) {
                    page(1, &[2, 3])
                } else if name == dn(2) {
                    silent(2, false)
                } else {
                    silent(3, true)
                }))
            },
            never,
        )
        .unwrap();
        assert_eq!(result["partial"], true);
    }
}
