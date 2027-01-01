//! Relire un champ technique du catalogue, sans valeur proposée ni écriture.
//! LDAP ne distingue pas une valeur absente d’une valeur illisible. Seule la
//! liste de contrôle de la fiche permet, quand elle suffit, de trancher.
use super::{
    account_edit, browse, json,
    membership::{self, Target},
    permitted, Data, Directory, Result, Value,
};

pub(crate) const STALE: &str =
    "La fiche ne correspond plus à cet objet. Relisez-la avant de consulter ce champ.";

/// Motif fermé d’un échec. Le texte d’erreur natif ne rejoint pas la fiche.
pub(crate) fn failure(reason: &str) -> &'static str {
    match reason {
        STALE => "stale",
        browse::CANCELLED => "stopped",
        _ => "unavailable",
    }
}

/// Au-delà, seule la présence d’une valeur est annoncée.
#[cfg(any(windows, test))]
const DISPLAY: usize = 4096;

fn target(req: &Value) -> Result<(Target<'_>, &'static str)> {
    permitted(false)?;
    if req["action"] != "DirectoryField" || req.as_object().map(|m| m.len()) != Some(3) {
        return Err(STALE.into());
    }
    let (name, _) = req["field"]
        .as_str()
        .and_then(account_edit::technical)
        .ok_or(STALE)?;
    let target = membership::target(&req["object"])?;
    if target.kind != browse::Kind::User {
        return Err(STALE.into());
    }
    Ok((target, name))
}

#[cfg(any(windows, test))]
mod access {
    use super::super::{browse, group_lifecycle::protection};

    const EVERYONE: [u8; 12] = [1, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0];
    const AUTHENTICATED: [u8; 12] = [1, 1, 0, 0, 0, 0, 0, 5, 11, 0, 0, 0];
    const PRINCIPAL_SELF: [u8; 12] = [1, 1, 0, 0, 0, 0, 0, 5, 10, 0, 0, 0];
    const OWNER_RIGHTS: [u8; 12] = [1, 1, 0, 0, 0, 0, 0, 3, 4, 0, 0, 0];
    // RIGHT_DS_READ_PROPERTY, puis lecture et contrôle total génériques.
    const READ: u32 = 0x10 | 0x8000_0000 | 0x1000_0000;
    const INHERIT_ONLY: u8 = 8;
    // Classes user, inetOrgPerson, computer et group. MS-ADTS ne décrit pas un
    // refus visant la classe elle-même, ce cas reste donc indéterminé.
    const CLASSES: [&str; 4] = [
        "bf967aba-0de6-11d0-a285-00aa003049e2",
        "4828cc14-1437-45bc-9b07-ad6f015e5f28",
        "bf967a86-0de6-11d0-a285-00aa003049e2",
        "bf967a9c-0de6-11d0-a285-00aa003049e2",
    ];

    /// Identifiants d’un attribut et de son jeu de propriétés éventuel.
    pub(in crate::directory) struct Property {
        pub(in crate::directory) id: [u8; 16],
        pub(in crate::directory) set: Option<[u8; 16]>,
    }
    impl Property {
        /// Jeu de propriétés « Membership » du schéma Active Directory.
        const MEMBERSHIP: [u8; 16] = [
            0x40, 0xc2, 0x0a, 0xbc, 0xa9, 0x79, 0xd0, 0x11, 0x90, 0x20, 0x00, 0xc0, 0x4f, 0xc2,
            0xd4, 0xcf,
        ];
        /// Membres directs d’un groupe, attribut `member`.
        pub(in crate::directory) const MEMBERS: Self = Self {
            id: [
                0xc0, 0x79, 0x96, 0xbf, 0xe6, 0x0d, 0xd0, 0x11, 0xa2, 0x85, 0x00, 0xaa, 0x00, 0x30,
                0x49, 0xe2,
            ],
            set: Some(Self::MEMBERSHIP),
        };
        /// Liens de stratégie d’une unité, `gPLink`, et blocage d’héritage, `gPOptions`.
        pub(in crate::directory) const LINKS: Self = Self {
            id: [0xbe, 0x3b, 0x0e, 0xf3, 0xf0, 0x9f, 0xd1, 0x11, 0xb6, 0x03, 0, 0, 0xf8, 0x03, 0x67, 0xc1],
            set: None,
        };
        pub(in crate::directory) const LINK_OPTIONS: Self = Self {
            id: [0xbf, 0x3b, 0x0e, 0xf3, 0xf0, 0x9f, 0xd1, 0x11, 0xb6, 0x03, 0, 0, 0xf8, 0x03, 0x67, 0xc1],
            set: None,
        };
        /// Groupes directs d’un objet, attribut calculé `memberOf`.
        pub(in crate::directory) const GROUPS: Self = Self {
            id: [
                0x91, 0x79, 0x96, 0xbf, 0xe6, 0x0d, 0xd0, 0x11, 0xa2, 0x85, 0x00, 0xaa, 0x00, 0x30,
                0x49, 0xe2,
            ],
            set: Some(Self::MEMBERSHIP),
        };
    }

    /// MS-ADTS 5.1.3.3.3 pour un seul attribut. Les entrées sont lues dans
    /// l’ordre, la première qui concerne la connexion décide et l’absence
    /// d’autorisation vaut refus. None quand la liste ne permet pas de conclure.
    pub(in crate::directory) fn readable(
        sd: &[u8],
        connection: &[Vec<u8>],
        object: Option<&[u8]>,
        property: &Property,
    ) -> Option<bool> {
        let holds = |sid: &[u8]| connection.iter().any(|v| v == sid);
        // Sans ces deux identités, la liste reçue ne décrit pas une connexion
        // complète et une absence de droit ne prouverait rien.
        if !holds(&EVERYONE) || !holds(&AUTHENTICATED) {
            return None;
        }
        let classes = CLASSES.map(|id| browse::object_guid(id).ok());
        let mut verdict = None;
        protection::entries(sd, |rule| {
            if verdict.is_some() || rule.flags & INHERIT_ONLY != 0 || rule.mask & READ == 0 {
                return;
            }
            let class = match rule.object {
                None => false,
                Some(id) if id == property.id || property.set.is_some_and(|s| id == s) => false,
                Some(id) if classes.iter().flatten().any(|c| id == c) => true,
                Some(_) => return,
            };
            let (named, known) = match rule.trustee {
                sid if sid == OWNER_RIGHTS => (true, false),
                sid if sid == PRINCIPAL_SELF => (object.is_none_or(holds), object.is_some()),
                sid => (holds(sid), true),
            };
            if named {
                // Conditions et rappels ne sont pas évalués ici.
                let plain = matches!(rule.kind, 0 | 1 | 5 | 6);
                verdict = Some((known && plain && !class).then_some(matches!(rule.kind, 0 | 5)));
            }
        })?;
        verdict.unwrap_or(Some(false))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        const USER: [u8; 12] = [1, 1, 0, 0, 0, 0, 0, 5, 77, 0, 0, 0];
        const OTHER: [u8; 12] = [1, 1, 0, 0, 0, 0, 0, 5, 78, 0, 0, 0];
        const FIELD: [u8; 16] = [1; 16];
        const SET: [u8; 16] = [2; 16];
        const ELSE: [u8; 16] = [3; 16];

        fn ace(kind: u8, flags: u8, mask: u32, object: Option<[u8; 16]>, sid: &[u8]) -> Vec<u8> {
            let mut raw = vec![kind, flags, 0, 0];
            raw.extend(mask.to_le_bytes());
            if matches!(kind, 5 | 6 | 11 | 12) {
                raw.extend(u32::from(object.is_some()).to_le_bytes());
                raw.extend(object.iter().flatten());
            }
            raw.extend(sid);
            let size = raw.len() as u16;
            raw[2..4].copy_from_slice(&size.to_le_bytes());
            raw
        }
        fn sd(rules: &[Vec<u8>]) -> Vec<u8> {
            let mut raw = vec![0u8; 28];
            raw[0] = 1;
            raw[2..4].copy_from_slice(&0x8004u16.to_le_bytes());
            raw[16] = 20;
            raw[20] = 4;
            let body: Vec<u8> = rules.concat();
            raw[22..24].copy_from_slice(&(8 + body.len() as u16).to_le_bytes());
            raw[24..26].copy_from_slice(&(rules.len() as u16).to_le_bytes());
            raw.extend(body);
            raw
        }
        fn connection() -> Vec<Vec<u8>> {
            [EVERYONE, AUTHENTICATED, USER].map(|v| v.to_vec()).into()
        }
        fn verdict(rules: &[Vec<u8>]) -> Option<bool> {
            let property = Property {
                id: FIELD,
                set: Some(SET),
            };
            readable(&sd(rules), &connection(), Some(&OTHER), &property)
        }

        #[test]
        fn the_first_rule_for_this_connection_and_property_decides() {
            let allow = |object, sid: &[u8]| ace(5, 0, 0x10, object, sid);
            let deny = |object, sid: &[u8]| ace(6, 0, 0x10, object, sid);
            for object in [None, Some(FIELD), Some(SET)] {
                assert_eq!(verdict(&[allow(object, &USER)]), Some(true));
                assert_eq!(verdict(&[deny(object, &USER)]), Some(false));
                assert_eq!(
                    verdict(&[deny(object, &USER), allow(object, &USER)]),
                    Some(false)
                );
                assert_eq!(
                    verdict(&[allow(object, &USER), deny(object, &USER)]),
                    Some(true)
                );
            }
            // Autre attribut, autre bénéficiaire ou autre droit. Aucun effet.
            for ignored in [
                allow(Some(ELSE), &USER),
                allow(None, &OTHER),
                ace(5, 0, 0x20, None, &USER),
                ace(5, INHERIT_ONLY, 0x10, None, &USER),
                ace(0, INHERIT_ONLY | 16, 0x10, None, &AUTHENTICATED),
            ] {
                assert_eq!(verdict(&[ignored.clone()]), Some(false));
                assert_eq!(verdict(&[ignored, allow(None, &EVERYONE)]), Some(true));
            }
            // Une entrée héritée effective compte autant qu’une entrée directe.
            assert_eq!(
                verdict(&[ace(0, 16, 0x94, None, &AUTHENTICATED)]),
                Some(true)
            );
            for mask in [0x8000_0000, 0x1000_0000] {
                assert_eq!(verdict(&[ace(0, 0, mask, None, &USER)]), Some(true));
                assert_eq!(verdict(&[ace(1, 0, mask, None, &USER)]), Some(false));
            }
        }

        #[test]
        fn an_attribute_without_property_set_never_borrows_another_right() {
            let property = Property {
                id: FIELD,
                set: None,
            };
            let raw = sd(&[ace(5, 0, 0x10, Some(SET), &USER)]);
            assert_eq!(
                readable(&raw, &connection(), Some(&OTHER), &property),
                Some(false)
            );
        }

        #[test]
        fn membership_identifiers_match_the_published_schema() {
            let id = |text| browse::object_guid(text).unwrap();
            let set = id("bc0ac240-79a9-11d0-9020-00c04fc2d4cf");
            for (property, text) in [
                (Property::MEMBERS, "bf9679c0-0de6-11d0-a285-00aa003049e2"),
                (Property::GROUPS, "bf967991-0de6-11d0-a285-00aa003049e2"),
            ] {
                assert_eq!((property.id, property.set), (id(text), Some(set)));
            }
        }

        #[test]
        fn undocumented_or_conditional_rules_never_become_a_conclusion() {
            let grant = ace(0, 0, 0x10, None, &USER);
            for unsure in [
                ace(9, 0, 0x10, None, &USER),
                ace(10, 0, 0x10, None, &USER),
                ace(11, 0, 0x10, Some(FIELD), &USER),
                ace(12, 0, 0x10, Some(SET), &USER),
                ace(0, 0, 0x10, None, &OWNER_RIGHTS),
                ace(1, 0, 0x10, None, &OWNER_RIGHTS),
                ace(5, 0, 0x10, browse::object_guid(CLASSES[0]).ok(), &USER),
                ace(6, 0, 0x10, browse::object_guid(CLASSES[1]).ok(), &USER),
                ace(6, 0, 0x10, browse::object_guid(CLASSES[2]).ok(), &USER),
                ace(6, 0, 0x10, browse::object_guid(CLASSES[3]).ok(), &USER),
            ] {
                assert_eq!(verdict(&[unsure.clone()]), None);
                assert_eq!(verdict(&[unsure.clone(), grant.clone()]), None);
                // Une autorisation déjà acquise ne dépend plus de la suite.
                assert_eq!(verdict(&[grant.clone(), unsure]), Some(true));
            }
            // Une condition visant un autre bénéficiaire reste sans effet.
            assert_eq!(
                verdict(&[ace(10, 0, 0x10, None, &OTHER), grant]),
                Some(true)
            );
        }

        #[test]
        fn self_rules_follow_the_object_and_stay_unknown_without_its_identity() {
            let raw = sd(&[ace(0, 0, 0x10, None, &PRINCIPAL_SELF)]);
            let property = Property {
                id: FIELD,
                set: None,
            };
            let read = |object| readable(&raw, &connection(), object, &property);
            assert_eq!(read(Some(&USER[..])), Some(true));
            assert_eq!(read(Some(&OTHER[..])), Some(false));
            assert_eq!(read(None), None);
        }

        #[test]
        fn an_incomplete_connection_or_unreadable_list_is_undetermined() {
            let raw = sd(&[ace(0, 0, 0x10, None, &USER)]);
            let property = Property {
                id: FIELD,
                set: None,
            };
            for missing in [EVERYONE, AUTHENTICATED] {
                let mut partial = connection();
                partial.retain(|v| v != &missing);
                assert_eq!(readable(&raw, &partial, None, &property), None);
            }
            assert_eq!(readable(&raw, &[], None, &property), None);
            for n in 0..raw.len() {
                assert_eq!(readable(&raw[..n], &connection(), None, &property), None);
            }
            // Liste absente ou vide. Le projet ne conclut pas sur ces descripteurs.
            assert_eq!(readable(&sd(&[]), &connection(), None, &property), None);
        }
    }
}
#[cfg(any(windows, test))]
pub(super) use access::{readable, Property};

#[cfg(any(windows, test))]
const HIDDEN: &str =
    "Valeur actuelle non accessible au compte connecté. Une valeur peut exister. Aucune modification.";

/// Contrôle commun à l’aperçu et à l’envoi. Sans droit de lecture, ni
/// l’ancienne valeur ni le résultat ne seraient vérifiables. Un droit
/// indéterminé ne bloque pas, l’aperçu annonce alors une absence non établie.
#[cfg(any(windows, test))]
pub(super) fn verifiable(
    before: &str,
    access: impl FnOnce() -> Result<Option<bool>>,
) -> Result<()> {
    if before.is_empty() && access()? == Some(false) {
        return Err(HIDDEN.into());
    }
    Ok(())
}

/// Le schéma écarte le champ. Sa valeur n’est pas demandée au serveur.
#[cfg(any(windows, test))]
pub(super) fn refused(id: &str, name: &str, cause: account_edit::schema::Refusal) -> Value {
    json!({"id":id,"field":name,"schema":cause.code(),"min":null,"max":null,"declared":null,
        "state":"unread","value":null,"write":null,"revision":null})
}

#[cfg(any(windows, test))]
pub(super) fn project(
    id: &str,
    name: &str,
    bounds: &account_edit::schema::Bounds,
    value: Option<&str>,
    access: Option<bool>,
    write: Option<bool>,
    revision: bool,
) -> Value {
    let (min, max, declared) = bounds.limits();
    let state = match value {
        Some(text) if text.encode_utf16().count() > DISPLAY => "long",
        Some(_) => "value",
        None => match access {
            Some(true) => "empty",
            Some(false) => "hidden",
            None => "unknown",
        },
    };
    json!({"id":id,"field":name,"schema":"usable","min":min,"max":max,"declared":declared,
        "state":state,"value":value.filter(|_| state == "value"),"write":write,
        "revision":revision})
}

impl Directory {
    pub(crate) fn read_field(&mut self, req: &Value, stop: &(dyn Fn() -> bool + Sync)) -> Data {
        self.expire();
        let (target, name) = target(req)?;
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
                    super::ldap::field::read(&target, name, stop)
                })
            })
        }
        #[cfg(not(any(windows, test)))]
        {
            let _ = (target, name);
            Err(super::WINDOWS.into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use account_edit::schema::{Bounds, Refusal};
    const ID: &str = "11111111-2222-4333-8444-555555555555";

    fn request() -> Value {
        json!({"action":"DirectoryField","field":"info","object":{"id":ID,"kind":"user",
            "dn":format!("CN=Exemple,{}",super::super::active().scope),"name":"Exemple","account":"exemple"}})
    }
    fn bounds() -> Bounds {
        let base = "CN=Schema,CN=Configuration,DC=demo,DC=invalid";
        Bounds::read(base, "info", |attr| {
            Ok(match attr {
                "distinguishedName" => format!("CN=Comment,{base}"),
                "lDAPDisplayName" => "info".into(),
                "attributeSyntax" => "2.5.5.12".into(),
                "oMSyntax" => "64".into(),
                "isSingleValued" => "TRUE".into(),
                "rangeUpper" => "1024".into(),
                _ => String::new(),
            })
        })
        .unwrap()
    }

    #[test]
    fn only_one_catalogue_field_on_one_scoped_user_is_accepted() {
        assert!(target(&request()).is_ok());
        for (key, value) in [
            ("action", json!("DirectoryBrowse")),
            ("field", json!("info ")),
            ("field", json!("Info")),
            ("field", json!("title")),
            ("field", json!("objectSid")),
            ("field", json!("*")),
            ("field", json!(["info"])),
            ("value", json!("x")),
            ("filter", json!("(objectClass=*)")),
            ("object", Value::Null),
        ] {
            let mut bad = request();
            bad[key] = value;
            assert!(target(&bad).is_err(), "{key}");
        }
        for (key, value) in [
            ("kind", json!("group")),
            ("kind", json!("computer")),
            ("id", json!("")),
            ("dn", json!("CN=Exemple,DC=outside,DC=invalid")),
            ("account", json!("")),
            ("extra", json!("x")),
        ] {
            let mut bad = request();
            bad["object"][key] = value;
            assert!(target(&bad).is_err(), "{key}");
        }
        let mut never = Directory::default();
        assert!(never.read_field(&request(), &|| true).is_err());
    }

    #[test]
    fn a_failure_leaves_only_a_closed_code() {
        for (reason, code) in [
            (STALE, "stale"),
            (browse::CANCELLED, "stopped"),
            (super::super::CREDENTIAL, "unavailable"),
            ("CN=Exemple,DC=demo,DC=invalid", "unavailable"),
        ] {
            assert_eq!(failure(reason), code);
        }
    }

    #[test]
    fn five_states_never_merge_an_absence_with_a_missing_right() {
        let bounds = bounds();
        let read = |value, access| project(ID, "info", &bounds, value, access, Some(true), true);
        for (access, state) in [
            (Some(true), "empty"),
            (Some(false), "hidden"),
            (None, "unknown"),
        ] {
            let answer = read(None, access);
            assert_eq!(answer["state"], state);
            assert_eq!(answer["value"], Value::Null);
            // Une valeur visible suffit, quel que soit le calcul des droits.
            assert_eq!(read(Some("Visible"), access)["state"], "value");
        }
        let exact = "é".repeat(DISPLAY);
        assert_eq!(read(Some(&exact), None)["value"], json!(exact));
        let long = read(Some(&"é".repeat(DISPLAY + 1)), None);
        assert_eq!(long["state"], "long");
        assert_eq!(long["value"], Value::Null);
        assert_eq!(
            (&long["min"], &long["max"], &long["declared"]),
            (&json!(1), &json!(256), &json!(1024))
        );
    }

    #[test]
    fn a_hidden_current_value_stops_the_edit_before_any_write() {
        assert_eq!(verifiable("", || Ok(Some(false))).unwrap_err(), HIDDEN);
        for access in [Some(true), None] {
            assert!(verifiable("", || Ok(access)).is_ok());
        }
        // Une valeur lue suffit. Les droits ne sont pas demandés une fois de plus.
        assert!(verifiable("Avant", || panic!("lecture inutile")).is_ok());
        assert!(verifiable("", || Err(browse::CANCELLED.into())).is_err());
    }

    #[test]
    fn a_schema_refusal_never_carries_a_value() {
        let answer = refused(ID, "info", Refusal::Missing);
        assert_eq!(answer["schema"], "missing");
        assert_eq!(answer["state"], "unread");
        for key in ["value", "write", "min", "max", "declared", "revision"] {
            assert_eq!(answer[key], Value::Null);
        }
        assert_eq!(
            answer.as_object().map(|m| m.len()),
            project(ID, "info", &bounds(), None, None, None, true)
                .as_object()
                .map(|m| m.len())
        );
    }
}
