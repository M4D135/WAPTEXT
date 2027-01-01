//! Lecture des objets supprimés et restauration d’un seul, sur le même contrôleur.
//! Les objets supprimés ne se voient qu’avec le contrôle LDAP prévu pour eux.
use super::{
    super::{
        active,
        browse::{self, identifiers::escaped},
        card::changed,
        field, json,
        recycle::{state, Restore, Search, BLOCK, DENIED, GUARDED, KINDS, NAMED, OFF, TAKEN, TWINS},
        split_dn, system, Data, Result, Value,
    },
    api::{
        ldap_modify_ext_sW, LDAPModW, LDAPModW_0, HSTRING, LDAP_MOD_DELETE, LDAP_MOD_REPLACE, LDAP_SCOPE_BASE, LDAP_SCOPE_ONELEVEL,
        LDAP_SCOPE_SUBTREE, PWSTR,
    },
    group_lifecycle::{cancelled, exists, invocation, literal, one},
    reader::{show_deleted, Entry},
    Session,
};
use std::{collections::HashMap, ptr::null_mut};
type Check<'a> = dyn Fn() -> Result<()> + 'a;

/// Objets supprimés examinés, puis affichés du plus récent au plus ancien.
const READ: usize = 2000;
const SHOWN: usize = 200;
/// Anciennes unités relues pour en connaître l’identité.
const PARENTS: usize = 60;
const FEATURE: &str = "CN=Recycle Bin Feature,CN=Optional Features,CN=Directory Service,CN=Windows NT,CN=Services";

fn class(kind: &str) -> &'static str {
    match kind {
        "user" => "(objectClass=user)(!(objectClass=computer))",
        "computer" => "(objectClass=computer)",
        "group" => "(objectClass=group)",
        _ => "(objectClass=organizationalUnit)",
    }
}
fn deleted(more: &str) -> String {
    format!("(&(isDeleted=TRUE)(!(isRecycled=TRUE)){more})")
}

fn bin() -> String {
    format!("CN=Deleted Objects,{}", active().root)
}

/// Vrai si la corbeille est activée pour cette forêt. Un état illisible reste inconnu.
fn enabled(s: &Session, check: &Check) -> Result<bool> {
    let config = one(s, "", "(objectClass=*)", &["configurationNamingContext"], check, |e| e.get("configurationNamingContext"))?;
    if config.is_empty() {
        return Err(OFF.into());
    }
    one(s, &format!("{FEATURE},{config}"), "(objectClass=*)", &["msDS-EnabledFeatureBL"], check, |e| {
        Ok(!e.get("msDS-EnabledFeatureBL")?.is_empty())
    })
}

struct Gone {
    dn: String,
    row: Value,
    parent: String,
}
fn gone(e: &Entry, kind: &str) -> Result<Gone> {
    let get = |key: &str| e.get(key);
    let flags = get("userAccountControl")?.parse::<u32>().ok();
    Ok(Gone {
        dn: get("distinguishedName")?,
        parent: get("lastKnownParent")?,
        row: json!({"id":browse::guid(e.guid()?),"kind":kind,"name":get("msDS-LastKnownRDN")?,"account":get("sAMAccountName")?,
            "enabled":flags.map(|f| f & 2 == 0),"deleted":changed(&get("whenChanged")?).map(|(iso, _)| iso),
            "guarded":get("adminCount")? == "1" || get("isCriticalSystemObject")? == "TRUE"}),
    })
}
const KEYS: [&str; 10] = [
    "objectGUID", "distinguishedName", "lastKnownParent", "msDS-LastKnownRDN",
    "sAMAccountName", "userAccountControl", "whenChanged", "adminCount", "isCriticalSystemObject", "uSNChanged",
];
fn scan(s: &Session, kind: &str, more: &str, check: &Check) -> Result<(Vec<Gone>, bool)> {
    let (mut rows, mut cut) = (Vec::new(), false);
    let filter = deleted(&format!("{}{more}", class(kind)));
    s.visit_deleted(&bin(), &filter, &KEYS, LDAP_SCOPE_ONELEVEL, check, |e| {
        if rows.len() == READ {
            cut = true;
            return Ok(false);
        }
        rows.push(gone(e, kind)?);
        Ok(true)
    })?;
    Ok((rows, cut))
}
/// Un chemin d’objet supprimé porte une marque que le nom d’un objet vivant n’a jamais.
fn marked(dn: &str) -> bool {
    dn.to_uppercase().contains("\\0ADEL:")
}
/// Première unité vivante au-dessus de l’objet, et ce que l’on sait de l’ancienne unité.
fn origin(parent: &str, units: &HashMap<String, (String, String)>) -> Option<(String, Option<String>)> {
    let mut at = parent;
    let mut lost = None;
    for _ in 0..=96 {
        if !marked(at) {
            return browse::in_scope(at, false).then(|| (at.to_owned(), lost));
        }
        let (name, above) = units.get(&at.to_lowercase())?;
        lost.get_or_insert_with(|| name.clone());
        at = above;
    }
    None
}

pub(in crate::directory) fn list(search: &Search<'_>, stop: &(dyn Fn() -> bool + Sync)) -> Data {
    let check = || cancelled(stop);
    check()?;
    let s = Session::open()?;
    // Une corbeille éteinte garde des restes sans attributs : ils ne sont pas présentés.
    let bin = match enabled(&s, &check) {
        Ok(true) => "on",
        Ok(false) => "off",
        Err(e) if e == browse::CANCELLED => return Err(e),
        Err(_) => "unknown",
    };
    if bin != "on" {
        return Ok(json!({"state":bin,"rows":[],"outside":0,"partial":false}));
    }
    let (units, lost) = scan(&s, "ou", "", &check)?;
    let units: HashMap<_, _> = units
        .into_iter()
        .map(|u| (u.dn.to_lowercase(), (field(&u.row, "name").to_owned(), u.parent)))
        .collect();
    let more = match literal(search.text) {
        text if text.is_empty() => text,
        text => format!("(|(msDS-LastKnownRDN=*{text}*)(sAMAccountName=*{text}*))"),
    };
    let (mut found, mut cut) = (Vec::new(), false);
    for kind in KINDS.iter().filter(|k| matches!(search.kind, "all") || search.kind == **k) {
        let (rows, limited) = scan(&s, kind, &more, &check)?;
        found.extend(rows);
        cut |= limited;
    }
    let mut twins = HashMap::<String, u64>::new();
    let mut outside = 0;
    let mut rows = Vec::new();
    for g in found {
        let account = field(&g.row, "account").to_lowercase();
        if !account.is_empty() {
            *twins.entry(account).or_default() += 1;
        }
        let Some((live, gone)) = origin(&g.parent, &units) else {
            outside += 1;
            continue;
        };
        let mut row = g.row;
        row["lost"] = json!(gone);
        row["parent"] = json!(live);
        rows.push(row);
    }
    rows.sort_by(|a, b| b["deleted"].as_str().cmp(&a["deleted"].as_str()));
    let partial = lost || cut || rows.len() > SHOWN;
    rows.truncate(SHOWN);
    // L’identité de l’unité vivante est lue maintenant : la destination proposée est exacte.
    let mut parents = HashMap::<String, Option<String>>::new();
    for row in &mut rows {
        let dn = field(row, "parent").to_owned();
        let room = parents.len() < PARENTS;
        let id = parents.entry(dn.to_lowercase()).or_insert_with(|| if room { unit(&s, &dn, &check).ok() } else { None });
        row["parentId"] = json!(id);
        row["twins"] = json!(twins.get(&field(row, "account").to_lowercase()).copied().unwrap_or(0));
    }
    check()?;
    Ok(json!({"state":bin,"rows":rows,"outside":outside,"partial":partial}))
}

fn unit(s: &Session, dn: &str, check: &Check) -> Result<String> {
    one(s, dn, "(objectClass=organizationalUnit)", &["objectGUID", "distinguishedName"], check, |e| {
        if !e.dn()?.eq_ignore_ascii_case(dn) {
            return Err(BLOCK.into());
        }
        Ok(browse::guid(e.guid()?))
    })
}
fn inspect(s: &Session, r: &Restore<'_>, check: &Check) -> Data {
    let (o, dest) = (r.object, field(r.destination, "dn"));
    let (id, kind, name, account) = (field(o, "id"), field(o, "kind"), field(o, "name"), field(o, "account"));
    if !matches!(enabled(s, check), Ok(true)) {
        check()?;
        return Err(OFF.into());
    }
    let controller = invocation(s, check)?;
    let parent = unit(s, dest, check)?;
    if parent != field(r.destination, "id") {
        return Err(BLOCK.into());
    }
    let mut found = None;
    s.visit_deleted(&format!("<GUID={id}>"), &deleted(class(kind)), &[&KEYS[..], &["userPrincipalName"]].concat(), LDAP_SCOPE_BASE, check, |e| {
        let g = gone(e, kind)?;
        let same = ["id", "kind", "name", "account"].iter().all(|k| g.row[*k] == o[*k]);
        let revision = e.get("uSNChanged")?.parse::<u64>().ok().filter(|n| *n > 0);
        found = Some((same, g.row["guarded"] == true, state(kind, g.row["enabled"].as_bool()), revision.ok_or(BLOCK)?, e.get("userPrincipalName")?));
        Ok(true)
    })?;
    let (same, guarded, shown, revision, principal) = found.ok_or(BLOCK)?;
    if guarded {
        return Err(GUARDED.into());
    }
    if !same || shown != field(o, "state") {
        return Err(BLOCK.into());
    }
    // Un nom de connexion repris depuis la suppression rendrait la restauration ambiguë.
    for (key, value) in [("sAMAccountName", account), ("userPrincipalName", principal.as_str())] {
        if !value.is_empty() && exists(s, &active().root, &format!("({key}={})", literal(value)), LDAP_SCOPE_SUBTREE, check)? {
            return Err(TAKEN.into());
        }
    }
    // La liste a pu être filtrée : le doublon se cherche dans toute la corbeille.
    if !account.is_empty() {
        let mut twins = 0;
        let filter = deleted(&format!("(sAMAccountName={})", literal(account)));
        s.visit_deleted(&bin(), &filter, &["objectGUID"], LDAP_SCOPE_ONELEVEL, check, |_| {
            twins += 1;
            Ok(twins < 2)
        })?;
        if twins > 1 {
            return Err(TWINS.into());
        }
    }
    if exists(s, dest, &format!("(name={})", literal(name)), LDAP_SCOPE_ONELEVEL, check)? {
        return Err(NAMED.into());
    }
    Ok(json!({"id":id,"parentId":parent,"controller":controller,"revision":revision}))
}

fn restore(s: &Session, id: &str, dn: &str) -> u32 {
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let target = HSTRING::from(format!("<GUID={id}>").as_str());
    let (mut flag, mut place, mut value) = (wide("isDeleted"), wide("distinguishedName"), wide(dn));
    let mut values = [PWSTR(value.as_mut_ptr()), PWSTR::null()];
    let mut revive = LDAPModW {
        mod_op: LDAP_MOD_DELETE,
        mod_type: PWSTR(flag.as_mut_ptr()),
        mod_vals: LDAPModW_0 { modv_strvals: null_mut() },
    };
    let mut put = LDAPModW {
        mod_op: LDAP_MOD_REPLACE,
        mod_type: PWSTR(place.as_mut_ptr()),
        mod_vals: LDAPModW_0 { modv_strvals: values.as_mut_ptr() },
    };
    let mut changes = [&mut revive as *mut _, &mut put as *mut _, null_mut()];
    let mut control = show_deleted();
    let mut controls = [&mut control as *mut _, null_mut()];
    crate::effects::sending();
    // Les deux changements partent ensemble : l’annuaire fait tout ou rien.
    unsafe { ldap_modify_ext_sW(s.0, &target, changes.as_mut_ptr(), controls.as_mut_ptr(), null_mut()) }
}
/// Le même objet est vivant, à la place demandée et nulle part ailleurs.
fn back(s: &Session, r: &Restore<'_>, check: &Check) -> Result<bool> {
    let id = field(r.object, "id");
    let filter = format!("(&(objectGUID={}){})", escaped(&browse::object_guid(id)?), class(field(r.object, "kind")));
    let mut seen = Vec::new();
    s.visit(&active().root, &filter, &["objectGUID", "distinguishedName", "sAMAccountName", "isDeleted"], LDAP_SCOPE_SUBTREE, check, |e| {
        seen.push((e.get("distinguishedName")?, e.get("sAMAccountName")?, e.get("isDeleted")?));
        Ok(true)
    })?;
    let [(dn, account, gone)] = &seen[..] else {
        return Ok(false);
    };
    let place = |dn: &str| split_dn(dn).map(|(rdn, parent)| (rdn.to_lowercase(), parent.to_lowercase()));
    Ok(place(dn) == place(&r.path()) && account == field(r.object, "account") && gone != "TRUE")
}

pub(in crate::directory) fn run(r: &Restore<'_>, preview: bool, stop: &(dyn Fn() -> bool + Sync)) -> Data {
    cancelled(stop)?;
    let _lock = if preview { None } else { Some(system::lock("Move")?) };
    let s = Session::open()?;
    let proof = inspect(&s, r, &|| cancelled(stop))?;
    if preview {
        return Ok(proof);
    }
    if &proof != r.expected {
        return Err(BLOCK.into());
    }
    cancelled(stop)?;
    let id = field(r.object, "id");
    match restore(&s, id, &r.path()) {
        0 if matches!(back(&s, r, &|| Ok(())), Ok(true)) => Ok(
            json!({"verified":true,"id":id,"message":"Restauration vérifiée sur le contrôleur. Relisez la fiche avant toute autre intervention."}),
        ),
        49 | 50 => Err(DENIED.into()),
        68 => Err(NAMED.into()),
        12 | 16 | 17 | 19 | 20 | 21 | 32 | 34 | 53 | 64 | 65 | 67 | 69 => Err(BLOCK.into()),
        _ => Ok(
            json!({"verified":false,"message":"Résultat incertain. Relisez la corbeille et l’unité de destination sans renvoyer la restauration."}),
        ),
    }
}
