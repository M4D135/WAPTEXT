//! Le même contrôleur, le même GUID et la même valeur sont exigés entre
//! aperçu et confirmation. Pas de nouvelle tentative après envoi.
use super::super::{
    account_edit::{phones, schema, technical, unit_dn, Plan, STALE, UNVERSIONED},
    active,
    browse::{self, Kind},
    field::{verifiable, Property},
    membership as guards, system, Data, Result,
};
use super::{
    api::{ldap_rename_ext_sW, HSTRING, LDAP_SCOPE_ONELEVEL, LDAP_SCOPE_SUBTREE},
    field::{readable, Definition},
    group_lifecycle::{
        add_fields, can_create, cancelled, exists, invocation, literal, one, ou_denial,
    },
    membership,
    recovery::modify_value,
    Entry, Session, EFFECTIVE,
};
use serde_json::json;

type Check<'a> = dyn Fn() -> Result<()> + 'a;
const DENIED: &str = "Délégation non confirmée pour cette modification dans l’annuaire.";
const SELF: &str =
    "Intervention sur le compte actif, le poste local ou une identité incertaine bloquée.";
const MANAGER: &str =
    "Responsable introuvable, ambigu, inactif ou lié au compte dans sa hiérarchie.";
const EXTRA: &str = "(!(msDS-AllowedToActOnBehalfOfOtherIdentity=*))";

// Les numéros secondaires sont des ensembles, jamais des valeurs scalaires.
// Une réponse trop longue ou non décodable interdit l’édition de ce champ.
impl Entry {
    pub(super) fn contact(&self, attr: &str) -> Result<String> {
        if !phones::multiple(attr) {
            return self.get(attr);
        }
        use super::api::{ldap_count_valuesW, ldap_get_valuesW};
        unsafe {
            let ptr = ldap_get_valuesW(self.0, self.1, &HSTRING::from(attr));
            if ptr.is_null() {
                let _ = self.missing::<()>()?;
                return Ok(String::new());
            }
            let values = super::Values(ptr);
            let count = ldap_count_valuesW(Some(values.0.cast())) as usize;
            if !(1..=phones::MAX).contains(&count) {
                return Err(STALE.into());
            }
            let mut numbers = Vec::with_capacity(count);
            for index in 0..count {
                let value = *values.0.add(index);
                if value.is_null() || value.len() > 64 {
                    return Err(STALE.into());
                }
                numbers.push(value.to_string().map_err(|_| STALE)?);
            }
            phones::ordered(numbers.iter().map(String::as_str).collect())
        }
    }
}

fn usn(e: &Entry) -> Result<u64> {
    e.get("uSNChanged")?
        .parse::<u64>()
        .ok()
        .filter(|n| *n != 0)
        .ok_or_else(|| UNVERSIONED.into())
}

fn parent(session: &Session, p: &Plan<'_>, check: &Check, creating: bool) -> Result<(String, u64)> {
    one(
        session,
        p.dn,
        "(objectClass=organizationalUnit)",
        &[
            "distinguishedName",
            "objectGUID",
            "uSNChanged",
            "allowedChildClassesEffective",
        ],
        check,
        |e| {
            let id = browse::guid(e.guid()?);
            if (!p.id.is_empty() && p.id != id)
                || !e.dn()?.eq_ignore_ascii_case(p.dn)
                || (!p.snapshot.is_null() && p.snapshot["id"] != id)
            {
                return Err(STALE.into());
            }
            if creating && !can_create(e, "organizationalUnit")? {
                return Err(DENIED.into());
            }
            Ok((id, usn(e)?))
        },
    )
}

// L’identifiant saisi est recherché littéralement sur sAMAccountName.
// Une référence DN ne provient jamais du navigateur.
fn linked_user(session: &Session, p: &Plan<'_>, check: &Check) -> Result<(String, String)> {
    if !p.linked() {
        return Ok((String::new(), String::new()));
    }
    let mut found = None;
    let hierarchy = if p.attribute == "manager" {
        format!("(!(manager:1.2.840.113556.1.4.1941:={}))", literal(p.dn))
    } else {
        String::new()
    };
    let filter = format!(
        "(&{}{}{}{}(!(servicePrincipalName=*))(sAMAccountName={}))",
        Kind::User.filter(),
        membership::ACCOUNT_FILTER,
        EXTRA,
        hierarchy,
        literal(p.value)
    );
    let mut attrs = vec![
        "distinguishedName",
        "objectGUID",
        "sAMAccountName",
        "userAccountControl",
        "primaryGroupID",
    ];
    attrs.extend(membership::GUARDS);
    session.visit(
        &active().scope,
        &filter,
        &attrs,
        LDAP_SCOPE_SUBTREE,
        check,
        |e| {
            let id = browse::guid(e.guid()?);
            let dn = e.dn()?;
            if found.is_some()
                || !browse::in_scope(&dn, true)
                || id == p.id
                || !e.get("sAMAccountName")?.eq_ignore_ascii_case(p.value)
            {
                return Err(MANAGER.into());
            }
            membership::ordinary(e)?;
            guards::ordinary_account(
                Kind::User,
                &e.get("userAccountControl")?,
                &e.get("primaryGroupID")?,
            )?;
            found = Some((dn, id));
            Ok(true)
        },
    )?;
    found.ok_or_else(|| MANAGER.into())
}

pub(super) struct Operator<'a> {
    pub(super) current: &'a str,
    pub(super) delegated: &'a str,
}

impl Operator<'_> {
    pub(super) fn protect(&self, e: &Entry, t: &guards::Target<'_>) -> Result<()> {
        if t.kind == Kind::Computer {
            let local = std::env::var("COMPUTERNAME").map_err(|_| SELF)?;
            if local.is_empty()
                || t.account.trim_end_matches('$').eq_ignore_ascii_case(&local)
                || t.name.eq_ignore_ascii_case(&local)
            {
                return Err(SELF.into());
            }
            return Ok(());
        }
        let delegated = self
            .delegated
            .rsplit_once('\\')
            .map_or(self.delegated, |(_, n)| n);
        if self.current.is_empty()
            || t.account.to_lowercase() == self.current.to_lowercase()
            || t.account.to_lowercase() == delegated.to_lowercase()
        {
            return Err(SELF.into());
        }
        if let Some((short, _)) = delegated.split_once('@') {
            let upn = e.get("userPrincipalName")?;
            if upn.is_empty()
                || upn.to_lowercase() == delegated.to_lowercase()
                || short.to_lowercase() == t.account.to_lowercase()
            {
                return Err(SELF.into());
            }
        }
        Ok(())
    }
}

fn read_target(
    session: &Session,
    p: &Plan<'_>,
    operator: &Operator<'_>,
    check: &Check,
    after: bool,
) -> Result<(String, u64)> {
    let t = p.object.as_ref().ok_or(STALE)?;
    let moved;
    let path;
    let t = if let Some(dest) = p.destination.as_ref().filter(|_| after) {
        path = dest.path();
        moved = guards::Target {
            dn: &path,
            id: t.id,
            kind: t.kind,
            name: dest.name,
            account: t.account,
        };
        &moved
    } else {
        t
    };
    let mut keys = vec!["uSNChanged", EFFECTIVE];
    let mut filter = EXTRA.to_owned();
    if t.kind == Kind::Group {
        filter.push_str("(!(memberOf=*))");
        keys.extend(["groupType", "memberOf"]);
        if p.destination.is_some() {
            filter.push_str("(!(servicePrincipalName=*))");
            filter.push_str(
                if p.destination.as_ref().is_some_and(|d| d.members.is_empty()) {
                    "(!(member=*))"
                } else {
                    "(member=*)"
                },
            );
            keys.extend(["member", "systemFlags"]);
        }
    } else {
        if t.kind == Kind::User {
            filter.push_str("(!(servicePrincipalName=*))");
            keys.push("userPrincipalName");
        }
        keys.extend(["userAccountControl", "primaryGroupID", "tokenGroups"]);
        if p.normalizing {
            keys.push("pwdLastSet");
        }
    }
    if p.attribute != "name" && !keys.contains(&p.attribute) {
        keys.push(p.attribute)
    }
    if after && p.after()?.is_empty() {
        filter.push_str(&format!("(!({}=*))", p.attribute))
    }
    let mut group_rid = None;
    let values = membership::read(session, t, check, &keys, &filter, |entry, sid| {
        if !after
            && (!membership::delegated(entry, p.attribute)?
                || p.destination.is_some()
                    && !p.value.is_empty()
                    && !membership::delegated(entry, "cn")?)
        {
            return Err(DENIED.into());
        }
        if t.kind == Kind::Group {
            let group_type = guards::ordinary_group(
                &entry.get("groupType")?,
                entry.bytes("memberOf")?.is_some(),
                true,
            )?;
            if let Some(dest) = &p.destination {
                let system_flags = entry.get("systemFlags")?;
                let (mut listed, omitted) = entry.first_links("member");
                listed.rows.sort_unstable_by_key(|s| s.to_lowercase());
                if dest.group_type != Some(group_type as i32)
                    || !after && dest.version.is_some_and(|n| usn(entry).ok() != Some(n))
                    || (listed.partial && !(dest.members.is_empty() && omitted))
                    || listed
                        .rows
                        .iter()
                        .map(String::as_str)
                        .ne(dest.members.iter().copied())
                    || !matches!(system_flags.as_str(), "" | "0")
                {
                    return Err(
                        "Catégorie, protection ou membres modifiés. Relisez le groupe.".into(),
                    );
                }
                group_rid = Some(u32::from_le_bytes(sid[24..].try_into().map_err(|_| STALE)?));
            }
        } else {
            operator.protect(entry, t)?;
            let primary = entry.get("primaryGroupID")?;
            let flags = entry
                .get("userAccountControl")?
                .parse::<u32>()
                .map_err(|_| STALE)?;
            // Après la désactivation seul ce bit peut avoir changé. La comparaison
            // complète de l’attribut reste obligatoire dans verify().
            let mask =
                if after && p.attribute == "userAccountControl" && !p.normalizing && !p.hardening {
                    2
                } else {
                    0
                };
            guards::ordinary_account(t.kind, &(flags & !mask).to_string(), &primary)?;
            membership::check_token(entry, &sid, primary.parse().map_err(|_| STALE)?)?;
            if p.normalizing
                && (super::super::recovery::filetime(&entry.get("pwdLastSet")?).is_none()
                    || !after && !super::super::account_edit::expiry_normalization(flags))
            {
                return Err("La stratégie ou l’état du mot de passe ne permet pas de retirer cette exemption.".into());
            }
            if p.attribute == "pwdLastSet" && flags & (0x10000 | 0x40000 | 0x40) != 0 {
                return Err(
                    "La stratégie de ce compte ne permet pas d’imposer ce changement ici.".into(),
                );
            }
        }
        Ok((entry.contact(p.attribute)?, usn(entry)?))
    })?;
    if !after && t.kind == Kind::Group {
        membership::parents(session, t, check)?;
    }
    if !after
        && values.0.is_empty()
        && (phones::multiple(p.attribute) || technical(p.attribute).is_some())
    {
        // Une réponse par tranches peut sembler vide sous le nom sans
        // suffixe. Ce filtre écarte ce cas et une révision différente, mais
        // il vaut aussi pour une valeur masquée. preflight() vérifie ce droit.
        one(
            session,
            t.dn,
            &format!("(&(objectClass=user)(!({}=*)))", p.attribute),
            &["objectGUID", "distinguishedName", "uSNChanged"],
            check,
            |entry| {
                if browse::guid(entry.guid()?) != t.id
                    || entry.dn()? != t.dn
                    || usn(entry)? != values.1
                {
                    return Err(STALE.into());
                }
                Ok(())
            },
        )?;
    }
    if let Some(rid) = group_rid {
        if exists(
            session,
            &active().scope,
            &format!("(primaryGroupID={rid})"),
            LDAP_SCOPE_SUBTREE,
            check,
        )? {
            return Err("Groupe principal d’un compte. Déplacement refusé.".into());
        }
        // La recherche du groupe principal parcourt le périmètre géré.
        // Ne pas retenir une fiche qui a changé pendant cette lecture.
        one(
            session,
            t.dn,
            "(&(objectCategory=group)(!(memberOf=*)))",
            &["objectGUID", "distinguishedName", "uSNChanged"],
            check,
            |entry| {
                if browse::guid(entry.guid()?) != t.id
                    || entry.dn()? != t.dn
                    || usn(entry)? != values.1
                {
                    return Err(STALE.into());
                }
                Ok(())
            },
        )?;
    }
    Ok(values)
}

fn link(session: &Session, p: &Plan<'_>, check: &Check, after: bool) -> Result<(String, String)> {
    let Some(ref dest) = p.destination else {
        return linked_user(session, p, check);
    };
    if !after {
        if exists(
            session,
            dest.dn,
            &format!("(name={})", literal(dest.name)),
            LDAP_SCOPE_ONELEVEL,
            check,
        )? {
            return Err("Nom déjà présent dans l’unité de destination.".into());
        }
        if exists(session, p.dn, "(objectClass=*)", LDAP_SCOPE_ONELEVEL, check)? {
            return Err("Cet objet contient des enfants. Déplacement bloqué.".into());
        }
        super::group_lifecycle::protection(
            session,
            p.dn,
            p.id,
            p.object.as_ref().ok_or(STALE)?.kind,
            check,
        )
        .map_err(|error| {
            if error == browse::CANCELLED {
                error
            } else {
                "Objet protégé ou autorisations illisibles. Aucun déplacement.".into()
            }
        })?;
    }
    one(
        session,
        dest.dn,
        "(objectClass=organizationalUnit)",
        &[
            "distinguishedName",
            "objectGUID",
            "allowedChildClassesEffective",
        ],
        check,
        |e| {
            if browse::guid(e.guid()?) != dest.id || e.dn()? != dest.dn {
                return Err(STALE.into());
            }
            let class = if dest.group_type.is_some() {
                "group"
            } else {
                "user"
            };
            if !after && !can_create(e, class)? {
                return Err(DENIED.into());
            }
            Ok((dest.dn.to_owned(), dest.id.to_owned()))
        },
    )
}

fn schema_base(session: &Session, check: &Check) -> Result<String> {
    one(
        session,
        "",
        "(objectClass=*)",
        &[
            "defaultNamingContext",
            "rootDomainNamingContext",
            "configurationNamingContext",
            "schemaNamingContext",
        ],
        check,
        |entry| {
            let schema = entry.get("schemaNamingContext")?;
            schema::context(
                &active().root,
                &entry.get("defaultNamingContext")?,
                &entry.get("rootDomainNamingContext")?,
                &entry.get("configurationNamingContext")?,
                &schema,
            )?;
            Ok(schema)
        },
    )
}

/// Identifiants d’un champ courant de la fiche. Un schéma illisible laisse son
/// droit de lecture indéterminé, sans empêcher la correction.
fn common_property(session: &Session, name: &str, check: &Check) -> Result<Option<Property>> {
    let found = schema_base(session, check).and_then(|base| {
        let filter = format!(
            "(&(objectClass=attributeSchema)(lDAPDisplayName={}))",
            literal(name)
        );
        let keys = ["schemaIDGUID", "attributeSecurityGUID"];
        let mut found = Vec::new();
        session.visit(&base, &filter, &keys, LDAP_SCOPE_ONELEVEL, check, |entry| {
            found.push(property(entry));
            Ok(found.len() < 2)
        })?;
        Ok(found)
    });
    check()?;
    Ok(match found.unwrap_or_default().as_mut_slice() {
        [single] => single.take(),
        _ => None,
    })
}

// Le témoin est demandé dans la même recherche. Il distingue un champ absent
// du schéma d’un schéma illisible pour ce compte.
pub(super) fn technical_schema(
    session: &Session,
    key: &str,
    check: &Check,
) -> Result<std::result::Result<Definition, schema::Refusal>> {
    let (name, _) = technical(key).ok_or(schema::INVALID)?;
    let base = schema_base(session, check)?;
    let filter = format!(
        "(&(objectClass=attributeSchema)(|(lDAPDisplayName={})(lDAPDisplayName={})))",
        literal(name),
        schema::WITNESS
    );
    let mut found = None;
    let mut witness = false;
    session.visit(
        &base,
        &filter,
        &[
            "distinguishedName",
            "lDAPDisplayName",
            "attributeSyntax",
            "oMSyntax",
            "isSingleValued",
            "isDefunct",
            "systemOnly",
            "systemFlags",
            "linkID",
            "searchFlags",
            "rangeLower",
            "rangeUpper",
            "schemaIDGUID",
            "attributeSecurityGUID",
        ],
        LDAP_SCOPE_ONELEVEL,
        check,
        |entry| {
            if entry
                .get("lDAPDisplayName")?
                .eq_ignore_ascii_case(schema::WITNESS)
            {
                witness = true;
            } else if found.is_some() {
                found = Some(Err(schema::Refusal::Unclear));
            } else {
                found = Some(schema::Bounds::read(&base, name, |key| entry.get(key)).map(
                    |bounds| Definition {
                        bounds,
                        property: property(entry),
                    },
                ));
            }
            Ok(true)
        },
    )?;
    check()?;
    Ok(schema::conclude(found, witness))
}

/// Identifiants de plusieurs attributs, en une recherche. Un attribut absent du
/// résultat ne permet aucune preuve d’absence.
pub(super) fn properties(
    session: &Session,
    names: &[&'static str],
    check: &Check,
) -> Result<std::collections::HashMap<&'static str, Property>> {
    let base = schema_base(session, check)?;
    let any = names.iter().map(|name| format!("(lDAPDisplayName={})", literal(name))).collect::<String>();
    let keys = ["lDAPDisplayName", "schemaIDGUID", "attributeSecurityGUID"];
    let mut found = std::collections::HashMap::new();
    session.visit(&base, &format!("(&(objectClass=attributeSchema)(|{any}))"), &keys, LDAP_SCOPE_ONELEVEL, check, |entry| {
        let name = entry.get("lDAPDisplayName")?;
        if let Some(name) = names.iter().find(|n| n.eq_ignore_ascii_case(&name)) {
            if let Some(property) = property(entry) {
                found.insert(*name, property);
            }
        }
        Ok(true)
    })?;
    Ok(found)
}

fn property(entry: &Entry) -> Option<Property> {
    let guid = |raw: &[u8]| <[u8; 16]>::try_from(raw).ok().filter(|v| *v != [0; 16]);
    let id = guid(&entry.bytes("schemaIDGUID").ok()??)?;
    let set = match entry.bytes("attributeSecurityGUID").ok()? {
        Some(raw) => Some(guid(&raw)?),
        None => None,
    };
    Some(Property { id, set })
}

fn preflight(session: &Session, p: &Plan<'_>, operator: &Operator<'_>, check: &Check) -> Data {
    let invocation = invocation(session, check)?;
    let (link, linked_id) = link(session, p, check, false)?;
    let (id, previous, version) = if let Some(ref target) = p.object {
        // Même chemin à l'aperçu et juste avant l'envoi. Aucune valeur
        // technique n'est lue sans validation du schéma sur cette session.
        let definition = if technical(p.attribute).is_some() {
            let definition = technical_schema(session, p.attribute, check)??;
            definition.bounds.check(p.value)?;
            Some(definition)
        } else {
            None
        };
        let (before, version) = read_target(session, p, operator, check, false)?;
        // Une valeur masquée ressemble à une absence. La compléter ou la
        // remplacer se ferait sans connaître ce qui existe déjà.
        let property = match definition {
            Some(definition) => {
                definition
                    .bounds
                    .check(&before)
                    .map_err(|issue| format!("Valeur actuelle non modifiable ici. {issue}"))?;
                definition.property
            }
            None if before.is_empty() && p.destination.is_none() => {
                common_property(session, p.attribute, check)?
            }
            None => None,
        };
        verifiable(&before, || {
            readable(session, target, property.as_ref(), check)
        })?;
        (target.id.to_owned(), before, version)
    } else {
        if exists(
            session,
            p.dn,
            &format!("(name={})", literal(p.name)),
            LDAP_SCOPE_ONELEVEL,
            check,
        )? {
            return Err("Ce nom est déjà utilisé dans cette unité.".into());
        }
        let (id, version) = parent(session, p, check, true)?;
        if p.require_parent_denial {
            let denied = ou_denial(session, p.dn, &id, true, check);
            check()?;
            if !matches!(denied, Ok(true)) {
                return Err("Création bloquée. Refus explicite de supprimer les enfants absent ou invérifiable sur le parent. Aucune permission modifiée.".into());
            }
        }
        (id, String::new(), version)
    };
    let snapshot = json!({"id":id,"stamp":format!("{invocation}:{version}"),"before":previous,"link":link,"linkedId":linked_id});
    if !p.snapshot.is_null() && &snapshot != p.snapshot {
        return Err(STALE.into());
    }
    Ok(snapshot)
}

pub(in crate::directory) fn inspect(
    p: &Plan<'_>,
    stop: &(dyn Fn() -> bool + Sync),
    current: &str,
    delegated: &str,
) -> Data {
    cancelled(stop)?;
    let session = Session::open()?;
    preflight(&session, p, &Operator { current, delegated }, &|| {
        cancelled(stop)
    })
}

fn verify(
    session: &Session,
    p: &Plan<'_>,
    operator: &Operator<'_>,
    next: &str,
) -> Result<(String, Option<String>)> {
    let check = || Ok(());
    if let Some(ref target) = p.object {
        let (link, linked_id) = link(session, p, &check, true)?;
        let (value, version) = read_target(session, p, operator, &check, true)?;
        let old_version = p.snapshot["stamp"]
            .as_str()
            .and_then(|s| s.split_once(':'))
            .and_then(|(_, s)| s.parse::<u64>().ok())
            .ok_or(STALE)?;
        if value != next
            || version <= old_version
            || p.snapshot["link"] != link
            || p.snapshot["linkedId"] != linked_id
        {
            return Err(STALE.into());
        }
        return Ok((target.id.into(), None));
    }
    parent(session, p, &check, false)?;
    let dn = unit_dn(p.name, p.dn);
    let mut keys = vec![
        "objectGUID",
        "distinguishedName",
        "ou",
        "description",
        "uSNCreated",
        "uSNChanged",
    ];
    keys.extend(p.address.iter().map(|(_, attr, _)| *attr));
    one(
        session,
        &dn,
        "(objectClass=organizationalUnit)",
        &keys,
        &check,
        |e| {
            let id = browse::guid(e.guid()?);
            if p.snapshot["id"] == id
                || !e.dn()?.eq_ignore_ascii_case(&dn)
                || e.get("ou")? != p.name
                || e.get("description")? != p.value
            {
                return Err(STALE.into());
            }
            for &(_, attr, text) in &p.address {
                if e.get(attr)? != text {
                    return Err(STALE.into());
                }
            }
            let created_stamp = e
                .get("uSNCreated")
                .ok()
                .and_then(|s| s.parse::<u64>().ok())
                .filter(|n| *n > 0 && usn(e).ok() == Some(*n))
                .and_then(|n| {
                    p.snapshot["stamp"]
                        .as_str()?
                        .split_once(':')
                        .map(|(dc, _)| format!("{dc}:{n}"))
                });
            Ok((id, created_stamp))
        },
    )
}

/// Identité de l’unité quittée, pour pouvoir y revenir. Illisible, elle n’empêche pas le
/// déplacement : seule l’action inverse manquera.
fn origin(session: &Session, p: &Plan<'_>, check: &Check) -> Option<String> {
    p.destination.as_ref()?;
    home(session, p.dn, check)
}
/// Identité de l’unité qui contient cet objet.
pub(super) fn home(session: &Session, dn: &str, check: &Check) -> Option<String> {
    let (_, from) = super::super::split_dn(dn)?;
    let keys = ["distinguishedName", "objectGUID"];
    one(session, from, "(objectClass=organizationalUnit)", &keys, check, |e| {
        if !e.dn()?.eq_ignore_ascii_case(from) {
            return Err(STALE.into());
        }
        Ok(browse::guid(e.guid()?))
    })
    .ok()
}

pub(in crate::directory) fn run(
    p: &Plan<'_>,
    stop: &(dyn Fn() -> bool + Sync),
    current: &str,
    delegated: &str,
) -> Data {
    cancelled(stop)?;
    if p.snapshot.is_null() {
        return Err(STALE.into());
    }
    let _guard = system::lock("Move")?;
    let session = Session::open()?;
    let operator = Operator { current, delegated };
    preflight(&session, p, &operator, &|| cancelled(stop))?;
    let next = p.after()?;
    let origin = origin(&session, p, &|| cancelled(stop));
    cancelled(stop)?;
    let status = if let Some(ref dest) = p.destination {
        // Les deux identités sont immuables. Pas de repli sur le DN si
        // le serveur refuse une des formes GUID de ModifyDN.
        let source = HSTRING::from(format!("<GUID={}>", p.id).as_str());
        let parent = HSTRING::from(format!("<GUID={}>", dest.id).as_str());
        crate::effects::sending();
        unsafe {
            ldap_rename_ext_sW(
                session.0,
                &source,
                &HSTRING::from(dest.rdn.as_str()),
                &parent,
                1,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        }
    } else if let Some(ref target) = p.object {
        let (remove, add) = if phones::multiple(p.attribute) {
            phones::delta(p.before(), &next)?
        } else {
            (p.before(), next.as_str())
        };
        modify_value(&session, target.id, p.attribute, remove, add)
    } else {
        let mut attrs = vec![("objectClass", "organizationalUnit"), ("ou", p.name)];
        if !p.value.is_empty() {
            attrs.push(("description", p.value))
        }
        attrs.extend(p.address.iter().map(|&(_, attr, text)| (attr, text)));
        add_fields(&session, &unit_dn(p.name, p.dn), &attrs)
    };
    match status{
        0=>(),
        16|20|32|68=>return Err(STALE.into()),
        49|50=>return Err(DENIED.into()),
        17|19|21|34|53|64|65|67|69=>return Err("Opération refusée par Active Directory. Vérifiez la valeur et la stratégie du domaine.".into()),
        _=>return Ok(json!({"verified":false,"message":"Réponse interrompue ou inconnue. Vérifiez dans l’annuaire avant toute nouvelle intervention."})),
    }
    match verify(&session, p, &operator, &next) {
        Ok((id, created_stamp)) => {
            let message = if p.object.is_none() {
                let check = || cancelled(stop);
                let child = unit_dn(p.name, p.dn);
                let parent_id = p.snapshot["id"].as_str().unwrap_or_default();
                let parent = ou_denial(&session, p.dn, parent_id, true, &check);
                let unit = ou_denial(&session, &child, &id, false, &check);
                match (parent,unit) {
                    (Ok(true),Ok(true))=>"Unité créée et identité vérifiée. Refus de suppression explicites détectés sur le parent et la nouvelle unité.",
                    (Ok(false),Ok(true))=>"Unité créée. Attention, refus de suppression non confirmé sur le parent. Vérifiez la protection avant utilisation.",
                    (Ok(true),Ok(false))=>"Unité créée. Attention, refus de suppression non confirmé sur la nouvelle unité. Vérifiez la protection avant utilisation.",
                    _=>"Unité créée. Attention, protection contre la suppression incomplète ou invérifiable. Vérifiez les permissions du parent et de l’unité avant utilisation.",
                }
            } else {
                "Modification vérifiée sur le contrôleur d’écriture."
            };
            Ok(json!({"verified":true,"id":id,"createdStamp":created_stamp,"originId":origin,"message":message}))
        }
        Err(_) => Ok(
            json!({"verified":false,"message":"Opération acceptée, relecture non concluante. Contrôlez l’annuaire sans relancer la demande."}),
        ),
    }
}
