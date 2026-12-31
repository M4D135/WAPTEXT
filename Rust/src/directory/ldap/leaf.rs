//! Comparer les contrôles du même serveur et exiger une feuille sans liens.
use super::{
    super::{
        active,
        browse::{self, Kind},
        field,
        field::Property,
        json,
        leaf::{Leaf, BLOCK, DENIED, HIDDEN, OCCUPIED},
        membership as guards, system, Data, Result,
    },
    account_edit::Operator,
    api::{ldap_delete_sW, HSTRING, LDAP_SCOPE_ONELEVEL, LDAP_SCOPE_SUBTREE},
    group_lifecycle::{cancelled, exists, invocation, literal, one, parent_protection, protection},
    membership, Session,
};
type Check<'a> = dyn Fn() -> Result<()> + 'a;
fn parent(s: &Session, t: &Leaf<'_>, check: &Check) -> Result<String> {
    one(
        s,
        t.parent,
        "(objectClass=organizationalUnit)",
        &["objectGUID", "distinguishedName"],
        check,
        |e| {
            if e.dn()? != t.parent {
                return Err(BLOCK.into());
            }
            Ok(browse::guid(e.guid()?))
        },
    )
}
fn inspect(s: &Session, t: &Leaf<'_>, op: &Operator<'_>, check: &Check) -> Data {
    let o = t.object;
    let dn = field(o, "dn");
    let id = field(o, "id");
    let controller = invocation(s, check)?;
    let parent_id = parent(s, t, check)?;
    if exists(s, dn, "(objectClass=*)", LDAP_SCOPE_ONELEVEL, check)? {
        return Err(BLOCK.into());
    }
    parent_protection(s, t.parent, &parent_id, check)?;
    let label = field(o, "name");
    let is_ou = o["kind"] == "ou";
    let account = if is_ou {
        None
    } else {
        Some(guards::target(o)?)
    };
    if let Some(a) = &account {
        if super::field::hidden(s, a.dn, a.id, a.kind, &[Property::GROUPS], check)? {
            return Err(HIDDEN.into());
        }
    }
    protection(
        s,
        dn,
        id,
        account.as_ref().map_or(Kind::Branch, |a| a.kind),
        check,
    )?;
    let constraints="(!(memberOf=*))(!(managedBy=*))(!(isCriticalSystemObject=TRUE))(!(isDeleted=TRUE))(!(adminCount=1))(!(msDS-AllowedToActOnBehalfOfOtherIdentity=*))";
    let refs = literal(dn);
    if exists(
        s,
        &active().scope,
        &format!("(|(manager={refs})(managedBy={refs})(member={refs}))"),
        LDAP_SCOPE_SUBTREE,
        check,
    )? {
        return Err(BLOCK.into());
    }
    let revision = if let Some(a) = account {
        let mut filter = constraints.to_owned();
        if a.kind == Kind::User {
            filter.push_str("(!(servicePrincipalName=*))")
        }
        membership::read(
            s,
            &a,
            check,
            &[
                "userAccountControl",
                "primaryGroupID",
                "userPrincipalName",
                "tokenGroups",
                "uSNChanged",
                "systemFlags",
            ],
            &filter,
            |e, sid| {
                op.protect(e, &a)?;
                let flags = e
                    .get("userAccountControl")?
                    .parse::<u32>()
                    .map_err(|_| BLOCK)?;
                let primary = e.get("primaryGroupID")?;
                if flags & 2 == 0 || !matches!(e.get("systemFlags")?.as_str(), "" | "0") {
                    return Err(BLOCK.into());
                }
                guards::ordinary_account(a.kind, &(flags & !2).to_string(), &primary)?;
                membership::check_token(e, &sid, primary.parse().map_err(|_| BLOCK)?)?;
                e.get("uSNChanged")?
                    .parse::<u64>()
                    .map_err(|_| BLOCK.into())
            },
        )?
    } else {
        one(
            s,
            dn,
            &format!("(&(objectClass=organizationalUnit){constraints}(!(gPLink=*)))"),
            &[
                "objectGUID",
                "distinguishedName",
                "ou",
                "gPOptions",
                "uSNChanged",
                "systemFlags",
            ],
            check,
            |e| {
                if e.dn()? != dn
                    || browse::guid(e.guid()?) != id
                    || e.get("ou")? != label
                    || !matches!(e.get("gPOptions")?.as_str(), "" | "0")
                    || !matches!(e.get("systemFlags")?.as_str(), "" | "0")
                {
                    return Err(BLOCK.into());
                }
                e.get("uSNChanged")?
                    .parse::<u64>()
                    .map_err(|_| BLOCK.into())
            },
        )?
    };
    Ok(json!({"controller":controller,"parentId":parent_id,"id":id,"revision":revision}))
}
fn absent(s: &Session, t: &Leaf<'_>, check: &Check) -> Result<bool> {
    let id = browse::identifiers::escaped(&browse::object_guid(field(t.object, "id"))?);
    let name = literal(field(t.object, "name"));
    Ok(parent(s, t, check)? == field(t.expected, "parentId")
        && !exists(
            s,
            &active().scope,
            &format!("(objectGUID={id})"),
            LDAP_SCOPE_SUBTREE,
            check,
        )?
        && !exists(
            s,
            t.parent,
            &format!("(name={name})"),
            LDAP_SCOPE_ONELEVEL,
            check,
        )?)
}
pub(in crate::directory) fn run(
    t: &Leaf<'_>,
    preview: bool,
    stop: &(dyn Fn() -> bool + Sync),
    current: &str,
    delegated: &str,
) -> Data {
    cancelled(stop)?;
    let _lock = if preview {
        None
    } else {
        Some(system::lock("Move")?)
    };
    let s = Session::open()?;
    let proof = inspect(&s, t, &Operator { current, delegated }, &|| cancelled(stop))?;
    if preview {
        return Ok(proof);
    }
    if &proof != t.expected {
        return Err(BLOCK.into());
    }
    cancelled(stop)?;
    let id = field(t.object, "id");
    let target = HSTRING::from(format!("<GUID={id}>").as_str());
    crate::effects::sending();
    match unsafe { ldap_delete_sW(s.0, &target) } {
        0 if matches!(absent(&s, t, &|| Ok(())), Ok(true)) => Ok(
            json!({"verified":true,"id":id,"message":"Suppression vérifiée sur le contrôleur. Les copies locales restent historiques."}),
        ),
        49 | 50 => Err(DENIED.into()),
        66 => Err(OCCUPIED.into()),
        16 | 17 | 19 | 20 | 21 | 32 | 34 | 53 | 64 | 65 | 67 | 68 | 69 => Err(BLOCK.into()),
        _ => Ok(
            json!({"verified":false,"message":"Résultat incertain. Relisez le parent et le journal sans renvoyer la suppression."}),
        ),
    }
}
