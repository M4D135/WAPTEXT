//! Une fiche relue, une opération, une seule valeur. Le navigateur n’envoie
//! ni chemin LDAP ni identité d’objet ni expression de modification.
use super::{
    active,
    browse::{self, Kind},
    field,
    group_lifecycle::{guid, safe, segment},
    json,
    membership::{self, Target},
    permitted,
    recovery::{display_utc, filetime},
    Data, Directory, Result, Value,
};
use time::{Date, Month, OffsetDateTime};

mod options;
pub(super) mod phones;
#[cfg(any(windows, test))]
pub(super) mod schema;
pub(crate) use options::{after as hardened_flags, Standing, OPTIONS};

pub(super) const STALE:&str="Objet, valeur ou contrôleur modifié. Relisez la fiche avant de préparer une nouvelle intervention.";
#[cfg(any(windows, test))]
pub(super) const UNVERSIONED: &str = "Révision de l’objet illisible pour le compte connecté. Un changement concurrent resterait invisible. Aucune modification.";
const INVALID: &str =
    "Modification non autorisée ou incomplète. Reprenez l’aperçu depuis l’annuaire.";
const DATE: &str =
    "Choisissez la dernière date d’accès autorisée, aujourd’hui ou plus tard, en UTC.";
const UNCHANGED: &str = "La valeur demandée est déjà en place. Aucune intervention à effectuer.";
pub(crate) const ACTIONS: [(&str, &str); 10] = [
    ("prepareOuDelete", "ouDelete"),
    ("prepareUserMove", "userMove"),
    ("prepareGroupMove", "groupMove"),
    ("prepareAccountHarden", "accountHarden"),
    ("prepareAccountEnforceExpiry", "accountEnforceExpiry"),
    ("prepareDirectoryEdit", "directoryEdit"),
    ("prepareAccountDisable", "accountDisable"),
    ("prepareAccountExpiry", "accountExpiry"),
    ("prepareAccountForceChange", "accountForceChange"),
    ("prepareOuCreate", "ouCreate"),
];
pub(crate) fn operation(op: &str) -> Option<&'static str> {
    if let Some(own) = ["leafDelete", "recycleRestore"].into_iter().find(|own| *own == op) {
        return Some(own);
    }

    ACTIONS
        .iter()
        .find(|(prep, action)| op == *prep || op == *action)
        .map(|p| p.1)
}

// Liste fermée. Même table pour les choix proposés et la validation native.
pub(crate) const FIELDS: &[(&str, &str, &str, usize, &[&str])] = &[
    (
        "description",
        "Description",
        "description",
        256,
        &["user", "computer", "group"],
    ),
    ("display", "Nom affiché", "displayName", 256, &["user"]),
    ("given", "Prénom", "givenName", 64, &["user"]),
    ("surname", "Nom de famille", "sn", 64, &["user"]),
    ("initials", "Initiales", "initials", 6, &["user"]),
    ("company", "Organisation", "company", 64, &["user"]),
    (
        "street",
        "Adresse professionnelle",
        "streetAddress",
        256,
        &["user"],
    ),
    ("city", "Ville", "l", 128, &["user"]),
    ("region", "Région", "st", 128, &["user"]),
    ("postal", "Code postal", "postalCode", 40, &["user"]),
    ("title", "Fonction", "title", 64, &["user"]),
    ("department", "Service", "department", 64, &["user"]),
    (
        "office",
        "Bureau",
        "physicalDeliveryOfficeName",
        128,
        &["user"],
    ),
    (
        "phone",
        "Téléphone professionnel",
        "telephoneNumber",
        64,
        &["user"],
    ),
    ("mobile", "Mobile professionnel", "mobile", 64, &["user"]),
    (
        "fax",
        "Télécopie professionnelle",
        "facsimileTelephoneNumber",
        64,
        &["user"],
    ),
    (
        "otherPhone",
        "Autres téléphones",
        "otherTelephone",
        phones::LIMIT,
        &["user"],
    ),
    (
        "otherMobile",
        "Autres mobiles",
        "otherMobile",
        phones::LIMIT,
        &["user"],
    ),
    (
        "otherFax",
        "Autres télécopies",
        "otherFacsimileTelephoneNumber",
        phones::LIMIT,
        &["user"],
    ),
    ("mail", "Courriel professionnel", "mail", 254, &["user"]),
    (
        "manager",
        "Responsable · identifiant Windows",
        "manager",
        64,
        &["user"],
    ),
    (
        "managedBy",
        "Gestionnaire · identifiant Windows",
        "managedBy",
        64,
        &["computer", "group"],
    ),
    ("location", "Emplacement", "location", 128, &["computer"]),
];

// Hors FIELDS pour ne jamais charger ces valeurs dans une fiche, un brouillon
// multiple ou une copie locale. Seule la clé choisie est relue à l'aperçu.
pub(crate) const TECHNICAL: &[(&str, usize)] = &[
    ("info", 256),
    ("employeeID", 16),
    ("employeeType", 256),
    ("extensionAttribute1", 256),
    ("extensionAttribute2", 256),
    ("extensionAttribute3", 256),
    ("extensionAttribute4", 256),
    ("extensionAttribute5", 256),
    ("extensionAttribute6", 256),
    ("extensionAttribute7", 256),
    ("extensionAttribute8", 256),
    ("extensionAttribute9", 256),
    ("extensionAttribute10", 256),
    ("extensionAttribute11", 256),
    ("extensionAttribute12", 256),
    ("extensionAttribute13", 256),
    ("extensionAttribute14", 256),
    ("extensionAttribute15", 256),
];

pub(crate) fn technical(key: &str) -> Option<(&'static str, usize)> {
    TECHNICAL.iter().copied().find(|&(name, _)| name == key)
}
/// Nom affiché d’un champ modifiable. Un champ technique porte son nom LDAP.
pub(crate) fn label(key: &str) -> Option<&'static str> {
    FIELDS
        .iter()
        .find(|f| f.0 == key)
        .map(|f| f.1)
        .or_else(|| technical(key).map(|(name, _)| name))
}
/// Libellés des corrections choisies, dans l’ordre du catalogue.
pub(crate) fn corrections(keys: &str) -> Result<Vec<&'static str>> {
    options::labels(keys)
}

/// Les mêmes corrections sous la forme option, avant, après.
pub(crate) fn passages(keys: &str) -> Result<Vec<(&'static str, &'static str, &'static str)>> {
    options::passages(keys)
}

// Le lecteur natif ne transmet que le code. La fiche et les refus d’écriture
// partagent ces textes, sans jamais recopier une réponse du schéma.
pub(crate) const REFUSALS: &[(&str, &str)] = &[
    ("missing", "Champ absent du schéma de cet annuaire."),
    ("retired", "Champ retiré du schéma de cet annuaire."),
    ("restricted", "Champ confidentiel ou filtré par le schéma."),
    (
        "computed",
        "Valeur calculée par l’annuaire, jamais enregistrée.",
    ),
    ("linked", "Lien d’annuaire, hors traitement de texte."),
    ("system", "Champ réservé au système."),
    ("multiple", "Champ à plusieurs valeurs dans ce schéma."),
    (
        "syntax",
        "Type différent d’un texte Unicode dans ce schéma.",
    ),
    ("range", "Bornes du schéma sans valeur possible ici."),
    (
        "unclear",
        "Définition illisible ou incohérente dans le schéma.",
    ),
];
pub(crate) fn refusal(code: &str) -> Option<&'static str> {
    REFUSALS
        .iter()
        .find(|(key, _)| *key == code)
        .map(|(_, text)| *text)
}

pub(crate) fn printable(c: char) -> bool {
    safe(c.encode_utf8(&mut [0; 4]), 2)
}
/// Pourquoi une valeur sort du domaine modifiable. Même règle pour la fiche
/// relue et pour les deux valeurs contrôlées avant l’écriture.
pub(crate) fn value_issue(value: &str, min: usize, max: usize) -> Option<&'static str> {
    let units = value.encode_utf16().count();
    if !safe(value, usize::MAX) {
        Some("Plusieurs lignes ou caractères de contrôle, non pris en charge ici.")
    } else if units > max {
        Some("Valeur plus longue que la limite de saisie.")
    } else if value != value.trim() {
        Some("Espaces en début ou en fin de valeur.")
    } else if units < min {
        Some("Valeur plus courte que le minimum du schéma.")
    } else {
        None
    }
}

pub(crate) fn ldap_guid(id: &str) -> Option<String> {
    browse::object_guid(id)
        .ok()
        .map(|bytes| browse::identifiers::escaped(&bytes))
}

pub(super) fn profile_fields() -> impl Iterator<Item = (&'static str, &'static str)> {
    FIELDS
        .iter()
        .filter(|f| {
            matches!(
                f.0,
                "given"
                    | "surname"
                    | "initials"
                    | "company"
                    | "street"
                    | "city"
                    | "region"
                    | "postal"
            )
        })
        .map(|f| (f.0, f.2))
}
pub(super) fn contact_fields() -> impl Iterator<Item = (&'static str, &'static str)> {
    FIELDS
        .iter()
        .filter(|f| matches!(f.0, "mobile" | "fax") || phones::multiple(f.2))
        .map(|f| (f.0, f.2))
}
/// Adresse d’une unité. La classe organizationalUnit porte `street`, tandis
/// que `streetAddress` appartient aux personnes et serait refusé.
pub(crate) fn address_fields(
) -> impl Iterator<Item = (&'static str, &'static str, &'static str, usize)> {
    FIELDS
        .iter()
        .filter(|f| matches!(f.0, "office" | "street" | "city" | "region" | "postal"))
        .map(|f| (f.0, f.1, if f.0 == "street" { "street" } else { f.2 }, f.3))
}

fn validate_profile(key: &str, value: &str) -> Result<()> {
    if matches!(key, "given" | "surname" | "initials") && !value.chars().any(char::is_alphabetic) {
        return Err("Indiquez un nom, un prénom ou des initiales comportant des lettres.".into());
    }
    if key == "postal"
        && (!value.chars().any(char::is_alphanumeric)
            || !value
                .chars()
                .all(|c| c.is_alphanumeric() || " -".contains(c)))
    {
        return Err(
            "Utilisez des lettres, chiffres, espaces ou tirets pour le code postal.".into(),
        );
    }
    Ok(())
}

fn ordinary_type(value: &Value) -> Option<i32> {
    value["groupType"]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .filter(|n| super::group_lifecycle::group_label(*n).is_some())
}
fn visible_members(v: &Value) -> Option<Vec<&str>> {
    let rows = v["members"].as_array().filter(|a| a.len() <= 500)?;
    let names: Vec<&str> = rows
        .iter()
        .map(|n| n.as_str().filter(|s| browse::in_scope(s, true)))
        .collect::<Option<_>>()?;
    names
        .windows(2)
        .all(|w| w[0].to_lowercase() < w[1].to_lowercase())
        .then_some(names)
}
pub(crate) fn movable_group(row: &Value) -> bool {
    row["kind"] == "group"
        && field(row, "localWarning").is_empty()
        && ordinary_type(row).is_some()
        && row["groupsPartial"] == false
        && row["membersPartial"] == false
        && row["groups"].as_array().is_some_and(Vec::is_empty)
        && visible_members(row).is_some_and(|members| {
            (ordinary_type(row).is_some_and(|ty| ty > 0) && members.is_empty())
                || field(row, "usnChanged").parse::<u64>().is_ok_and(|n| n > 0)
        })
}
pub(crate) fn same_group(row: &Value, dest: &Value) -> bool {
    movable_group(row)
        && row["groupType"] == dest["groupType"]
        && if dest.get("members").is_some() {
            row["members"] == dest["members"]
        } else {
            row["members"].as_array().is_some_and(Vec::is_empty)
                && dest["groupType"].as_i64().is_some_and(|t| t > 0)
        }
}

// AD reçoit un nom littéral et un chemin échappé séparément. La même
// construction sert à vérifier la création, conserver le reçu et annuler.
pub(super) fn unit_name(name: &str) -> bool {
    safe(name, 64)
        && name == name.trim()
        && !name.starts_with('#')
        && !name.ends_with('.')
        && name.chars().any(char::is_alphanumeric)
        && !name.contains(['=', '\\'])
}
pub(crate) fn unit_dn(name: &str, parent: &str) -> String {
    let mut dn = String::from("OU=");
    for c in name.chars() {
        if matches!(c, ',' | '+' | ';' | '<' | '>' | '"') {
            dn.push('\\')
        }
        dn.push(c);
    }
    format!("{dn},{parent}")
}

/// Compte actif ordinaire, d’après la règle du lecteur natif. Le groupe
/// principal n’est pas connu ici, il reste contrôlé avant tout aperçu.
pub(crate) fn ordinary(kind: &str, flags: u32) -> bool {
    let (kind, primary) = match kind {
        "user" => (Kind::User, "513"),
        "computer" => (Kind::Computer, "515"),
        _ => return false,
    };
    membership::ordinary_account(kind, &flags.to_string(), primary).is_ok()
}

pub(crate) fn expiry_normalization(flags: u32) -> bool {
    // Utilisateur ordinaire, avec éventuellement le refus de délégation.
    // Aucun autre indicateur n’est accepté sur cette intervention.
    flags & !0x0010_0000 == 0x0001_0200
}
pub(crate) fn fields(kind: &str) -> impl Iterator<Item = (&'static str, &'static str)> + '_ {
    FIELDS
        .iter()
        .filter(move |f| f.4.contains(&kind))
        .map(|f| (f.0, f.1))
}

pub(super) struct Destination<'a> {
    pub(super) id: &'a str,
    pub(super) dn: &'a str,
    pub(super) rdn: String,
    pub(super) name: &'a str,
    pub(super) group_type: Option<i32>,
    pub(super) members: Vec<&'a str>,
    pub(super) version: Option<u64>,
}
impl Destination<'_> {
    pub(super) fn path(&self) -> String {
        format!("{},{}", self.rdn, self.dn)
    }
}

pub(super) struct Plan<'a> {
    pub(super) object: Option<Target<'a>>,
    pub(super) require_parent_denial: bool,
    pub(super) address: Vec<(&'static str, &'static str, &'a str)>,
    pub(super) normalizing: bool,
    pub(super) hardening: bool,
    pub(super) destination: Option<Destination<'a>>,
    pub(super) dn: &'a str,
    pub(super) id: &'a str,
    pub(super) name: &'a str,
    pub(super) attribute: &'static str,
    pub(super) value: &'a str,
    pub(super) snapshot: &'a Value,
    label: &'static str,
    clear: bool,
}

pub(crate) fn expiry(day: &str, now: OffsetDateTime) -> Result<String> {
    if day.len() != 10
        || !day.bytes().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
    {
        return Err(DATE.into());
    }
    let month = Month::try_from(day[5..7].parse::<u8>().map_err(|_| DATE)?).map_err(|_| DATE)?;
    let date = Date::from_calendar_date(
        day[..4].parse().map_err(|_| DATE)?,
        month,
        day[8..].parse().map_err(|_| DATE)?,
    )
    .map_err(|_| DATE)?;
    let until = date.next_day().ok_or(DATE)?.midnight().assume_utc();
    if until <= now {
        return Err(DATE.into());
    }
    Ok(((until.unix_timestamp() + 11_644_473_600) * 10_000_000).to_string())
}

pub(crate) fn display_expiry(value: &str) -> Result<String> {
    match value {
        "0" | "9223372036854775807" => Ok("Sans échéance".into()),
        _ => filetime(value).map(display_utc).ok_or_else(|| STALE.into()),
    }
}
fn valid_mail(value: &str) -> bool {
    let Some((user, domain)) = value.split_once('@') else {
        return false;
    };
    !user.is_empty()
        && user.len() <= 64
        && !user.starts_with('.')
        && !user.ends_with('.')
        && !user.contains("..")
        && user
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-+_'".contains(&b))
        && domain.contains('.')
        && domain.split('.').all(|s| {
            !s.is_empty()
                && s.len() <= 63
                && !s.starts_with('-')
                && !s.ends_with('-')
                && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

impl<'a> Plan<'a> {
    fn parse(req: &'a Value, inspect: bool) -> Result<Self> {
        let o = &req["object"];
        let get = |v: &'a Value, key: &str| v[key].as_str().ok_or(INVALID);
        let op = get(req, "operation")?;
        let key = get(req, "field")?;
        let value = get(req, "value")?;
        let clear = req["clear"].as_bool().ok_or(INVALID)?;
        let snapshot = &req["snapshot"];
        let require_parent_denial = match req.get("requireParentDenial") {
            None => false,
            Some(Value::Bool(true)) if op == "ouCreate" => true,
            _ => return Err(INVALID.into()),
        };
        let moving = matches!(op, "userMove" | "groupMove");
        let mut address = Vec::new();
        if let Some(extra) = req.get("address") {
            let entries = extra
                .as_object()
                .filter(|m| op == "ouCreate" && !m.is_empty())
                .ok_or(INVALID)?;
            for (key, label, attr, max) in address_fields() {
                if let Some(raw) = entries.get(key) {
                    let text = raw
                        .as_str()
                        .filter(|v| !v.is_empty() && *v == v.trim() && safe(v, max))
                        .ok_or(INVALID)?;
                    validate_profile(key, text)?;
                    address.push((label, attr, text));
                }
            }
            if address.len() != entries.len() {
                return Err(INVALID.into());
            }
        }
        let fields = 7
            + usize::from(moving)
            + usize::from(require_parent_denial)
            + usize::from(!address.is_empty());
        if req.as_object().map(|m| m.len()) != Some(fields)
            || req.get("snapshot").is_none()
            || req["action"]
                != if inspect {
                    "DirectoryEditInspect"
                } else {
                    "DirectoryEdit"
                }
            || o.as_object().map(|m| m.len()) != Some(5)
            || !safe(
                value,
                if op == "directoryEdit" {
                    phones::LIMIT
                } else {
                    256
                },
            )
            || value != value.trim()
            || !safe(get(o, "name")?, 256)
            || !safe(get(o, "account")?, 256)
            || !safe(get(o, "dn")?, 4096)
            || op != "directoryEdit" && !key.is_empty()
            || (inspect && !snapshot.is_null())
        {
            return Err(INVALID.into());
        }
        let kind = get(o, "kind")?;
        let dn = get(o, "dn")?;
        let id = get(o, "id")?;
        let name = get(o, "name")?;
        permitted(kind == "computer")?;
        let object = if op == "ouCreate" {
            if kind != "ou"
                || o["account"] != ""
                || clear
                || !unit_name(name)
                || name.trim() != name
                || !dn.get(..3).is_some_and(|s| s.eq_ignore_ascii_case("OU="))
                || !(guid(id) || id.is_empty() && dn.eq_ignore_ascii_case(&active().scope))
                || !browse::in_scope(&unit_dn(name, dn), false)
            {
                return Err(
                    "Choisissez une unité gérée et un nom simple de 1 à 64 caractères.".into(),
                );
            }
            None
        } else {
            let target = membership::target(o)?;
            if !matches!(target.kind, Kind::User | Kind::Computer | Kind::Group)
                || target.account != target.account.trim()
            {
                return Err(INVALID.into());
            }
            Some(target)
        };
        let destination = if moving {
            let dest = &req["destination"];
            let dest_dn = get(dest, "dn")?;
            let dest_id = get(dest, "id")?;
            let (source_rdn, source) = super::split_dn(dn).ok_or(STALE)?;
            let (rdn, next_name) = if value.is_empty() {
                (source_rdn.to_owned(), name)
            } else {
                if !source_rdn
                    .get(..3)
                    .is_some_and(|s| s.eq_ignore_ascii_case("CN="))
                    || !segment(value, true)
                    || value.eq_ignore_ascii_case(name)
                {
                    return Err("Indiquez un autre nom commun simple de 1 à 64 caractères ou laissez le champ vide pour le conserver.".into());
                }
                (format!("CN={value}"), value)
            };
            let ou = |s: &str| s.get(..3).is_some_and(|s| s.eq_ignore_ascii_case("OU="));
            let mut members = Vec::new();
            let mut version = None;
            let group_type = if op == "groupMove" {
                let ty = ordinary_type(dest).ok_or(INVALID)?;
                if ty < 0 || dest.get("members").is_some() {
                    members = visible_members(dest).ok_or(INVALID)?;
                    version = Some(dest["version"].as_u64().filter(|n| *n > 0).ok_or(INVALID)?);
                }
                Some(ty)
            } else {
                None
            };
            if dest.as_object().map(|m| m.len())
                != Some(2 + usize::from(group_type.is_some()) + 2 * usize::from(version.is_some()))
                || !guid(dest_id)
                || dest_id.eq_ignore_ascii_case(id)
                || !ou(source)
                || !ou(dest_dn)
                || !safe(dest_dn, 4096)
                || !browse::in_scope(dest_dn, false)
                || !browse::in_scope(&format!("{rdn},{dest_dn}"), true)
                || dest_dn.eq_ignore_ascii_case(source)
                || dest_dn.eq_ignore_ascii_case(&active().scope)
            {
                return Err("Choisissez une autre sous-unité chargée dans l’arbre.".into());
            }
            Some(Destination {
                id: dest_id,
                dn: dest_dn,
                rdn,
                name: next_name,
                group_type,
                members,
                version,
            })
        } else {
            None
        };
        let empty = value.is_empty();
        let (attribute, label) = match op {
            "directoryEdit" if empty == clear => {
                let (label, attribute, max) = FIELDS
                    .iter()
                    .find(|f| f.0 == key && f.4.contains(&kind))
                    .map(|&(_, label, name, max, _)| (label, name, max))
                    .or_else(|| {
                        technical(key)
                            .filter(|_| kind == "user")
                            .map(|(name, max)| (name, name, max))
                    })
                    .ok_or(INVALID)?;
                if !safe(value, max) {
                    return Err(format!(
                        "Limite du champ {label} dépassée ({max} caractères)."
                    ));
                }
                if !clear {
                    validate_profile(key, value)?;
                    if phones::multiple(attribute) {
                        phones::canonical(value)?;
                    }
                    match key {
                        "manager" | "managedBy" if !segment(value, false) => {
                            return Err(
                                "Saisissez uniquement l’identifiant Windows du responsable.".into(),
                            )
                        }
                        "mail" if !valid_mail(value) => {
                            return Err("Adresse de messagerie professionnelle incorrecte.".into())
                        }
                        "phone" | "mobile" | "fax" if !phones::number(value) => {
                            return Err("Numéro professionnel incorrect.".into())
                        }
                        _ => (),
                    }
                }
                (attribute, label)
            }
            "accountDisable" if matches!(kind, "user" | "computer") && empty && !clear => {
                ("userAccountControl", "Désactiver le compte")
            }
            "accountExpiry" if kind == "user" && empty == clear => {
                if !clear {
                    expiry(value, OffsetDateTime::now_utc())?;
                }
                ("accountExpires", "Expiration du compte")
            }
            "accountForceChange" if kind == "user" && empty && !clear => {
                ("pwdLastSet", "Exiger un nouveau mot de passe")
            }
            "accountHarden" if kind == "user" && !clear => {
                ("userAccountControl", options::describe(value)?.0)
            }
            "accountEnforceExpiry" if kind == "user" && empty && !clear => (
                "userAccountControl",
                "Rétablir l’expiration normale du mot de passe",
            ),
            "userMove" if kind == "user" && !clear => ("name", "Déplacer l’utilisateur"),
            "groupMove" if kind == "group" && !clear && empty => ("name", "Déplacer le groupe"),
            "ouCreate" => ("ou", "Créer une unité d’organisation"),
            _ => return Err(INVALID.into()),
        };
        let plan = Self {
            require_parent_denial,
            address,
            normalizing: op == "accountEnforceExpiry",
            hardening: op == "accountHarden",
            destination,
            object,
            dn,
            id,
            name,
            attribute,
            label,
            clear,
            value,
            snapshot,
        };
        if !inspect {
            let before = get(snapshot, "before")?;
            let link = get(snapshot, "link")?;
            let linked = get(snapshot, "linkedId")?;
            if snapshot.as_object().map(|m| m.len()) != Some(5)
                || !guid(get(snapshot, "id")?)
                || !id.is_empty() && snapshot["id"] != id
                || !safe(before, 4096)
                || technical(attribute)
                    .is_some_and(|(_, max)| !safe(before, max) || before != before.trim())
                || !safe(link, 4096)
                || !get(snapshot, "stamp")?
                    .split_once(':')
                    .is_some_and(|(controller, n)| {
                        guid(controller)
                            && n.bytes().all(|b| b.is_ascii_digit())
                            && n.parse::<u64>().is_ok_and(|v| v > 0)
                    })
                || if let Some(ref dest) = plan.destination {
                    linked != dest.id
                        || link != dest.dn
                        || before != name
                        || dest.version.is_some_and(|ver| {
                            !field(snapshot, "stamp").ends_with(&format!(":{ver}"))
                        })
                } else if plan.linked() {
                    !guid(linked)
                        || linked.eq_ignore_ascii_case(id)
                        || !browse::in_scope(link, true)
                        || link.eq_ignore_ascii_case(dn)
                } else {
                    !link.is_empty() || !linked.is_empty()
                }
            {
                return Err(STALE.into());
            }
            if attribute == "ou" {
                if !before.is_empty() || id.is_empty() && dn != active().scope {
                    return Err(STALE.into());
                }
            } else if plan.destination.is_none() {
                let after = plan.after()?;
                if before == after
                    || attribute == "accountExpires"
                        && display_expiry(before)? == "Sans échéance"
                        && clear
                {
                    return Err(UNCHANGED.into());
                }
                if phones::multiple(attribute) {
                    if phones::canonical(before)? != before {
                        return Err(STALE.into());
                    }
                    phones::delta(before, &after)?;
                }
                if attribute == "pwdLastSet" && filetime(before).is_none() {
                    return Err(STALE.into());
                }
                if matches!(attribute, "manager" | "managedBy")
                    && !before.is_empty()
                    && !browse::in_scope(before, true)
                {
                    return Err("Le responsable précédent est hors du périmètre géré.".into());
                }
            }
        }
        Ok(plan)
    }
    pub(super) fn linked(&self) -> bool {
        matches!(self.attribute, "manager" | "managedBy") && !self.clear
    }
    pub(super) fn before(&self) -> &str {
        self.snapshot["before"].as_str().unwrap_or_default()
    }
    pub(super) fn after(&self) -> Result<String> {
        match self.attribute {
            "userAccountControl" => {
                let flags = self.before().parse::<u32>().map_err(|_| STALE)?;
                let kind = self.object.as_ref().ok_or(STALE)?.kind;
                membership::ordinary_account(
                    kind,
                    self.before(),
                    if kind == Kind::Computer { "515" } else { "513" },
                )?;
                if self.hardening {
                    options::after(self.value, flags)
                } else if self.normalizing {
                    if kind != Kind::User || !expiry_normalization(flags) {
                        return Err("Compte spécial ou mot de passe déjà soumis à une échéance. Relisez la fiche.".into());
                    }
                    Ok((flags & !0x0001_0000).to_string())
                } else {
                    Ok((flags | 2).to_string())
                }
            }
            "name" if self.destination.is_some() => {
                Ok(self.destination.as_ref().ok_or(STALE)?.name.into())
            }
            "pwdLastSet" => Ok("0".into()),
            "accountExpires" => {
                if self.clear {
                    Ok("0".into())
                } else {
                    expiry(self.value, OffsetDateTime::now_utc())
                }
            }
            attr if phones::multiple(attr) => phones::canonical(self.value),
            _ if self.linked() => Ok(field(self.snapshot, "link").to_string()),
            _ => Ok(self.value.into()),
        }
    }
}

pub(crate) fn preview(mut req: Value, read: &mut dyn FnMut(&Value) -> Data) -> Data {
    if req["operation"] == "leafDelete" {
        return super::leaf::preview(req, read);
    }
    if req["operation"] == "recycleRestore" {
        return super::recycle::preview(req, read);
    }
    if req["operation"] == "ouDelete" {
        return super::ou_undo::preview(req, read);
    }
    Plan::parse(&req, true)?;
    let snapshot = read(&req)?;
    req["snapshot"] = snapshot;
    req["action"] = json!("DirectoryEdit");
    Plan::parse(&req, false)?;
    Ok(req)
}

pub(crate) fn question(req: &Value) -> Result<String> {
    if req["operation"] == "leafDelete" {
        return super::leaf::question(req);
    }
    if req["operation"] == "recycleRestore" {
        return super::recycle::question(req);
    }
    if req["operation"] == "ouDelete" {
        return super::ou_undo::question(req);
    }
    let p = Plan::parse(req, false)?;
    let Some(ref target) = p.object else {
        let mut note = if p.value.is_empty() {
            String::new()
        } else {
            format!("\nDescription · {}", p.value)
        };
        for (label, _, text) in &p.address {
            note.push_str(&format!("\n{label} · {text}"));
        }
        let check = if p.require_parent_denial {
            "La création exige un refus explicite de supprimer les enfants sur le parent. Ce contrôle seul ne garantit pas la protection de la nouvelle unité."
        } else {
            "La création reste possible sans protection du parent."
        };
        return Ok(format!("Créer l’unité « {} » ?\nDans {}{note}\n\nL’unité sera vide. Les droits et stratégies hérités peuvent s’appliquer aux futurs objets. {check} Aucune permission ne sera modifiée. Les protections seront vérifiées après création.",p.name,p.dn));
    };
    if let Some(ref dest) = p.destination {
        if let Some(ty) = dest.group_type {
            let category = if ty < 0 { "sécurité" } else { "distribution" };
            let summary = if dest.members.is_empty() {
                "vide".into()
            } else {
                format!("avec {} membre(s)", dest.members.len())
            };
            return Ok(format!("Déplacer le groupe de {category} {summary} « {} » ({}) ?\nDepuis {}\nVers {}\n\nNom, type et identifiant conservés. Les permissions héritées et les références à l’ancien chemin peuvent changer. Vérifiez la destination.",p.name,target.account,p.dn,dest.path()));
        }
        let effect = if p.value.is_empty() {
            "Le nom sera conservé.".into()
        } else {
            format!("Renommer le nom commun en « {} » pendant le déplacement. L’identifiant de connexion est conservé. Les liens utilisant l’ancien chemin peuvent cesser de fonctionner.",dest.name)
        };
        return Ok(format!("Déplacer l’utilisateur « {} » ({}) ?\nDepuis {}\nVers {}\n\n{effect} Les stratégies de groupe et les droits hérités peuvent changer. Vérifiez la destination avant de continuer.",p.name,target.account,p.dn,dest.path()));
    }
    let next = p.after()?;
    let diff=match p.attribute{
        "userAccountControl" if p.hardening => format!("Modifications de sécurité proposées\n{}\nIndicateurs avant · {}\nIndicateurs après · {}", options::describe(p.value)?.1, p.before(), next),
        "userAccountControl" if p.normalizing=>"Exemption d’expiration active → retrait de cette seule exemption. La stratégie du domaine s’appliquera. Si le mot de passe est ancien, le changement peut être exigé immédiatement et des accès interrompus. Vérifiez la disponibilité de l’utilisateur.".into(),
        "userAccountControl"=>"Compte actif → désactivé. Les nouvelles connexions peuvent être bloquées et les services interrompus. Les sessions existantes peuvent rester ouvertes.".into(),
        "pwdLastSet"=>"Le changement de mot de passe sera obligatoire à la prochaine connexion. Vérifiez que l’utilisateur peut le changer. Les accès distants et services peuvent être bloqués.".into(),
        "accountExpires"=>"Une échéance repoussée ou retirée peut rendre l’accès à un compte expiré.".into(),
        attr if technical(attr).is_some()=>"Vérifiez les synchronisations et les règles qui utilisent cet attribut. Une seule valeur sera modifiée.".into(),
        _=>"Seul ce champ sera modifié.".into(),
    };
    Ok(format!(
        "{} · {} ({})\n{}\n\n{diff}",
        p.label, p.name, target.account, p.dn
    ))
}

impl Directory {
    pub(crate) fn inspect_edit(&self, req: &Value, stop: &(dyn Fn() -> bool + Sync)) -> Data {
        if req["operation"] == "leafDelete" {
            return self.leaf_operation(req, true, stop);
        }
        if req["operation"] == "recycleRestore" {
            return self.recycle_operation(req, true, stop);
        }
        if req["operation"] == "ouDelete" {
            return self.inspect_undo(req, stop);
        }
        let plan = Plan::parse(req, true)?;
        self.edit_operation(&plan, true, stop)
    }
    pub(super) fn change_edit(
        &mut self,
        req: &Value,
        mut item: Value,
        stop: &(dyn Fn() -> bool + Sync),
    ) -> Data {
        self.clear_plans();

        if req["operation"] == "leafDelete" {
            return self.recorded(item, |dir| dir.leaf_operation(req, false, stop));
        }
        if req["operation"] == "ouDelete" {
            return self.undo_ou(req, item, stop);
        }
        if req["operation"] == "recycleRestore" {
            let (object, place) = (&req["object"], &req["destination"]);
            item["dn"] = json!(super::recycle::path(field(object, "kind"), field(object, "name"), field(place, "dn")));
            item["destination"] = place["dn"].clone();
            item["destinationId"] = place["id"].clone();
            return self.recorded(item, |dir| dir.recycle_operation(req, false, stop));
        }
        let plan = Plan::parse(req, false)?;
        if plan.object.is_none() {
            item["id"] = json!("");
            item["parentId"] = plan.snapshot["id"].clone();
            item["dn"] = json!(unit_dn(plan.name, plan.dn));
        }
        if let Some(ref dest) = plan.destination {
            item["destination"] = json!(dest.dn);
            item["destinationId"] = json!(dest.id);
        } else {
            item["attribute"] = json!(plan.attribute);
        }
        self.recorded(item, |directory| {
            directory.edit_operation(&plan, false, stop)
        })
    }
    fn edit_operation(
        &self,
        plan: &Plan<'_>,
        inspect: bool,
        stop: &(dyn Fn() -> bool + Sync),
    ) -> Data {
        if stop() {
            return Err(browse::CANCELLED.into());
        }
        #[cfg(any(windows, test))]
        {
            use super::{journal, ldap::account_edit, system, Scope};
            self.with_account(Scope::Directory, |credential| {
                if credential.is_some_and(|c| !c.domain_account()) {
                    return Err(super::CREDENTIAL.into());
                }
                let current = system::windows_user();
                let operator = credential.map(|c| c.user.as_str()).unwrap_or("");
                system::with_user(credential, || {
                    if inspect {
                        account_edit::inspect(plan, stop, &current, operator)
                    } else {
                        journal::classify_change(account_edit::run(plan, stop, &current, operator))
                    }
                })
            })
        }
        #[cfg(not(any(windows, test)))]
        {
            let _ = (inspect, plan.id);
            Err(super::WINDOWS.into())
        }
    }
}

// La fiche rafraîchie peut provenir d’un autre contrôleur. Ne jamais présenter
// une ancienne valeur comme l’état actuel après une opération vérifiée.
pub(crate) fn matches_detail(req: &Value, row: &Value) -> bool {
    let Ok(p) = Plan::parse(req, false) else {
        return false;
    };
    let Ok(value) = p.after() else { return false };
    if ["kind", "id", "account"]
        .iter()
        .any(|k| req["object"][*k] != row[*k])
    {
        return false;
    }
    if let Some(ref dest) = p.destination {
        return row["dn"] == dest.path()
            && row["name"] == dest.name
            && dest
                .group_type
                .is_none_or(|_| same_group(row, &req["destination"]));
    }
    if row["dn"] != p.dn || row["name"] != p.name {
        return false;
    }
    match p.attribute {
        "userAccountControl" => {
            row["enabled"] == (p.normalizing || p.hardening)
                && (!p.normalizing || row["pwdNever"] == false)
                && row["flags"]
                    .as_u64()
                    .is_some_and(|n| n.to_string() == value)
        }
        "pwdLastSet" => row["mustChange"] == true,
        "accountExpires" if p.clear => row["accountExpiry"] == "never",
        "accountExpires" => filetime(&value).is_some_and(|v| row["accountUntil"] == display_utc(v)),
        "manager" | "managedBy" => row["manager"] == value,
        // La relecture de cette valeur appartient à verify() sur le contrôleur
        // d'écriture. La fiche ordinaire ne doit pas la réclamer ni la stocker.
        attr if technical(attr).is_some() => row.get(attr).is_none_or(|v| v == &value),
        _ => row[field(req, "field")] == value,
    }
}

/// Valeur brute laissée par une écriture vérifiée. Rien pour un déplacement. L’échéance se
/// calcule sans regarder l’heure : un compte expiré depuis porte toujours cette valeur.
pub(crate) fn left(req: &Value) -> Option<String> {
    if req["operation"] == "accountExpiry" {
        return if req["clear"] == true {
            Some("0".into())
        } else {
            expiry(field(req, "value"), OffsetDateTime::UNIX_EPOCH).ok()
        };
    }
    let p = Plan::parse(req, false).ok()?;
    p.destination.is_none().then(|| p.after().ok())?
}
/// La fiche relue porte-t-elle encore ce que cette écriture a laissé ?
pub(crate) fn still(req: &Value, row: &Value) -> bool {
    if req["operation"] != "accountExpiry" {
        return matches_detail(req, row);
    }
    let Some(until) = left(req) else { return false };
    ["kind", "id", "account", "dn", "name"].iter().all(|k| req["object"][*k] == row[*k])
        && match filetime(&until) {
            None => row["accountExpiry"] == "never",
            Some(t) => row["accountUntil"] == display_utc(t),
        }
}
/// Dernier jour d’accès d’une échéance brute, tel que le formulaire le saisit. Rien si elle
/// porte une heure : la rétablir ici la déplacerait.
pub(crate) fn last_day(raw: &str) -> Option<String> {
    let until = filetime(raw)?;
    let day = until.date().previous_day()?;
    (until == until.date().midnight().assume_utc())
        .then(|| format!("{:04}-{:02}-{:02}", day.year(), u8::from(day.month()), day.day()))
}

#[cfg(test)]
mod tests {
    use super::*;
    const GUID: &str = "11111111-2222-4333-8444-555555555555";
    const SECOND: &str = "aaaaaaab-1234-4555-8666-777777777777";
    fn change(operation: &str, key: &str, before: &str, value: &str) -> Value {
        let dn = format!("CN=Exemple,{}", active().scope);
        json!({"action":"DirectoryEdit","operation":operation,"object":{"id":GUID,"name":"Exemple","dn":dn,"kind":"user","account":"exemple"},
         "snapshot":{"id":GUID,"stamp":format!("{SECOND}:100"),"before":before,"link":"","linkedId":""},
         "field":key,"value":value,"clear":false})
    }

    /// Valeur annoncée après l’écriture, pour une demande que la question accepte.
    fn proposed(req: &Value) -> String {
        question(req).unwrap();
        let rows = crate::domenia::changes::account(req).unwrap();
        rows.last().unwrap()["after"].as_str().unwrap().to_owned()
    }
    #[test]
    fn technical_attributes_are_exact_user_only_and_excluded_from_bulk_reads() {
        assert_eq!(TECHNICAL.len(), 18);
        for i in 1..=15 {
            assert!(technical(&format!("extensionAttribute{i}")).is_some());
        }
        for &(name, limit) in TECHNICAL {
            let req = change("directoryEdit", name, "", "Essai");
            let plan = Plan::parse(&req, false).unwrap();
            assert_eq!(plan.attribute, name);
            assert!(question(&req).unwrap().contains(name));
            assert!(!profile_fields()
                .chain(contact_fields())
                .any(|(_, k)| k == name));
            assert!(!fields("user").any(|(k, _)| k == name));
            for kind in ["group", "computer"] {
                let mut wrong = req.clone();
                wrong["object"]["kind"] = json!(kind);
                assert!(question(&wrong).is_err());
            }
            let too_long = "x".repeat(limit + 1);
            for v in [too_long.as_str(), "a\nb", "a\u{202e}b", " avant"] {
                assert!(question(&change("directoryEdit", name, "", v)).is_err());
                assert!(question(&change("directoryEdit", name, v, "ok")).is_err());
            }
            let mut clear = change("directoryEdit", name, "Essai", "");
            clear["clear"] = json!(true);
            assert_eq!(proposed(&clear), "Champ effacé");
            clear["snapshot"]["before"] = json!(["a", "b"]);
            assert!(question(&clear).is_err());
        }
        for name in [
            "extensionAttribute0",
            "extensionAttribute16",
            "extensionAttribute01",
            "employeeId",
            "info;binary",
            "info;range=0-*",
            "info ",
            "objectSid",
            "unicodePwd",
            "sAMAccountName",
            "userPrincipalName",
            "scriptPath",
            "homeDirectory",
            "userAccountControl",
            "info)(name=*",
        ] {
            let mut req = change("directoryEdit", name, "", "Essai");
            req["action"] = json!("DirectoryEditInspect");
            req["snapshot"] = Value::Null;
            assert!(preview(req, &mut |_| panic!("lecture imprévue")).is_err());
        }
    }

    #[test]
    fn phone_lists_preserve_other_values_and_never_clear_a_whole_collection() {
        for (key, attr) in [
            ("otherPhone", "otherTelephone"),
            ("otherMobile", "otherMobile"),
            ("otherFax", "otherFacsimileTelephoneNumber"),
        ] {
            let req = change("directoryEdit", key, "01 ; 02", "03; 02");
            let mut hidden = req.clone();
            hidden["snapshot"]["before"] = json!("02 ; 01");
            assert!(question(&hidden).is_err());
            let mut invalid_kind = req.clone();
            invalid_kind["object"]["kind"] = json!("group");
            assert!(question(&invalid_kind).is_err());
            let plan = Plan::parse(&req, false).unwrap();
            assert_eq!(plan.attribute, attr);
            let next = plan.after().unwrap();
            assert_eq!(next, "02 ; 03");
            assert_eq!(phones::delta(plan.before(), &next).unwrap(), ("01", "03"));
            let mut row = req["object"].clone();
            row[key] = json!("02 ; 03");
            assert!(matches_detail(&req, &row));
            row[key] = json!("03");
            assert!(!matches_detail(&req, &row));
            for value in [
                "04 ; 05",
                "01 ; 01",
                ";",
                "02; 01",
                "a",
                "01 ; ; 02",
                "03\n",
            ] {
                assert!(question(&change("directoryEdit", key, "01 ; 02", value)).is_err());
            }
            let mut clear = change("directoryEdit", key, "01 ; 02", "");
            clear["clear"] = json!(true);
            assert!(question(&clear).is_err());
            clear["snapshot"]["before"] = json!("01");
            assert!(question(&clear).is_ok());
        }
        assert_eq!(phones::delta("01 ; 02", "02").unwrap(), ("01", ""));
        assert_eq!(phones::delta("02", "01 ; 02").unwrap(), ("", "01"));
        assert!(phones::ordered((0..17).map(|_| "00").collect()).is_err());
        assert!(phones::ordered(vec!["01", "06;07"]).is_err());
    }

    #[test]
    fn option_verification_requires_exactly_the_proposed_flags() {
        let req = change("accountHarden", "", "512", "sensitive");
        let question_text = question(&req).unwrap();
        assert!(question_text.contains("Interdire la délégation"));
        assert!(question_text.contains("perdre leurs accès"));
        let mut row = req["object"].clone();
        row["flags"] = json!(0x100200);
        row["enabled"] = json!(true);
        assert!(matches_detail(&req, &row));
        for other in [512, 0x110200, 0x100202] {
            row["flags"] = json!(other);
            assert!(!matches_detail(&req, &row));
        }
        for (field, value) in [
            ("field", json!("userAccountControl")),
            ("value", json!("512")),
            ("clear", json!(true)),
            ("flags", json!(512)),
        ] {
            let mut invalid = req.clone();
            invalid[field] = value;
            assert!(question(&invalid).is_err());
        }
        let mut computer = req;
        computer["object"]["kind"] = json!("computer");
        assert!(question(&computer).is_err());
    }

    #[test]
    fn profile_corrections_are_typed_and_confirmed_on_the_same_card() {
        for (field, attr) in profile_fields() {
            let value = if field == "postal" {
                "A1 2B"
            } else {
                "Équipe"
            };
            let req = change("directoryEdit", field, "", value);
            assert_eq!(Plan::parse(&req, false).unwrap().attribute, attr);
            let mut row = req["object"].clone();
            assert!(!matches_detail(&req, &row));
            row[field] = json!(value);
            assert!(matches_detail(&req, &row));
            let mut wrong = req.clone();
            wrong["object"]["kind"] = json!("group");
            assert!(question(&wrong).is_err());
        }
        for (field, value) in [
            ("initials", "123"),
            ("given", "----"),
            ("initials", "123456A"),
            ("postal", "**"),
            ("company", "\n"),
            ("objectSid", "A"),
        ] {
            assert!(
                question(&change("directoryEdit", field, "", value)).is_err(),
                "{field}"
            );
        }
    }

    #[test]
    fn expiry_normalization_removes_only_the_existing_exemption() {
        for flags in [0x10200u32, 0x110200] {
            let req = change("accountEnforceExpiry", "", &flags.to_string(), "");
            let p = Plan::parse(&req, false).unwrap();
            let expected = flags & !0x10000;
            assert_eq!(p.after().unwrap(), expected.to_string());
            assert!(question(&req).unwrap().contains("immédiatement"));
            let mut row = req["object"].clone();
            row["enabled"] = json!(true);
            row["flags"] = json!(expected);
            row["pwdNever"] = json!(false);
            assert!(matches_detail(&req, &row));
            row["flags"] = json!(expected | 0x40);
            assert!(!matches_detail(&req, &row));
        }
        for flags in [
            0, 512, 514, 66050, 0x50200, 0x90200, 0x10220, 0x11000, 0x410200,
        ] {
            assert!(question(&change("accountEnforceExpiry", "", &flags.to_string(), "")).is_err());
        }
        for (key, value) in [
            ("clear", json!(true)),
            ("value", json!("512")),
            ("field", json!("flags")),
        ] {
            let mut req = change("accountEnforceExpiry", "", "66048", "");
            req[key] = value;
            assert!(question(&req).is_err());
        }
    }

    #[test]
    fn move_preserves_each_member_and_rejects_foreign_or_duplicate_names() {
        let mut req = change("groupMove", "", "Exemple", "");
        let scope = &active().scope;
        let dest = format!("OU=Cible,{scope}");
        let member = format!("CN=Lecture,{scope}");
        req["object"]["kind"] = json!("group");
        req["destination"] = json!({"dn":dest,"id":SECOND,"groupType":-2147483646i32,"members":[member],"version":100});
        req["snapshot"]["link"] = json!(dest);
        req["snapshot"]["linkedId"] = json!(SECOND);
        let text = question(&req).unwrap();
        assert!(
            text.contains("sécurité") && text.contains("1 membre") && !text.contains("CN=Lecture")
        );
        let mut row = req["object"].clone();
        row["dn"] = json!(format!("CN=Exemple,{dest}"));
        row["groups"] = json!([]);
        row["members"] = json!([member]);
        row["membersPartial"] = json!(false);
        row["groupsPartial"] = json!(false);
        row["groupType"] = json!(-2147483646i32);
        row["usnChanged"] = json!("101");
        assert!(matches_detail(&req, &row));
        row["members"] = json!([]);
        assert!(!matches_detail(&req, &row));
        for v in [
            json!([member, member]),
            json!(["CN=Objet,DC=invalid"]),
            json!([0]),
            Value::Null,
        ] {
            req["destination"]["members"] = v;
            assert!(question(&req).is_err())
        }
    }
    #[test]
    fn literal_unit_names_keep_the_parent_and_are_escaped_once() {
        let base = &active().scope;
        let name = "Accueil, étage + 1";
        assert!(unit_name(name));
        let dn = unit_dn(name, base);
        assert!(browse::in_scope(&dn, false));
        assert_eq!(super::super::split_dn(&dn).unwrap().1, base);
        assert!(dn.starts_with(r"OU=Accueil\, étage \+ 1,"));
        for bad in ["#code", "Autre,OU=Test", "..", "A\\,B", "Fin "] {
            assert!(!unit_name(bad))
        }
    }
    #[test]
    fn moving_distribution_groups_requires_empty_direct_relations_and_the_same_type() {
        let mut req = change("groupMove", "", "Exemple", "");
        let dest = format!("OU=Cible,{}", active().scope);
        req["object"]["kind"] = json!("group");
        req["destination"] = json!({"dn":dest,"id":SECOND,"groupType":8});
        req["snapshot"]["link"] = json!(dest);
        req["snapshot"]["linkedId"] = json!(SECOND);
        assert!(question(&req).unwrap().contains("distribution vide"));
        let mut row = req["object"].clone();
        row["dn"] = json!(format!("CN=Exemple,{dest}"));
        row["members"] = json!([]);
        row["groups"] = json!([]);
        row["groupsPartial"] = json!(false);
        row["membersPartial"] = json!(false);
        row["groupType"] = json!(8);
        assert!(matches_detail(&req, &row));
        for (key, value) in [
            ("groupType", json!(4)),
            ("groups", json!(["Autre"])),
            ("members", json!(["Exemple"])),
            ("membersPartial", json!(true)),
            ("groupsPartial", Value::Null),
        ] {
            let mut bad = row.clone();
            bad[key] = value;
            assert!(!matches_detail(&req, &bad));
        }
        for value in [
            json!(-2147483640),
            json!(2147483656u32),
            json!(3),
            Value::Null,
        ] {
            let mut bad = req.clone();
            bad["destination"]["groupType"] = value;
            assert!(question(&bad).is_err());
        }
        req["value"] = json!("Autre");
        assert!(question(&req).is_err());
    }

    #[test]
    fn address_on_creation_has_a_closed_vocabulary_even_with_deletion_checks() {
        let mut req = change("ouCreate", "", "", "Bureau");
        req["object"] = json!({"id":GUID,"dn":format!("OU=Division,{}",active().scope),"kind":"ou","name":"Salle 1","account":""});
        req["address"] = json!({"office":"Bureau 2","street":"Adresse","city":"Ville","region":"Région","postal":"ABC 1"});
        req["requireParentDenial"] = json!(true);
        let plan = Plan::parse(&req, false).unwrap();
        assert_eq!(plan.address.len(), 5);
        let description = question(&req).unwrap();
        assert!(description.contains("Bureau 2") && description.contains("ABC 1"));
        for value in [
            json!({}),
            json!({"city":" "}),
            json!({"city":"x\ny"}),
            json!({"street":"x".repeat(257)}),
            json!({"postal":"A?B"}),
            json!({"member":"Autre"}),
            json!({"region":true}),
        ] {
            req["address"] = value;
            assert!(question(&req).is_err());
        }
        let mut bad = change("directoryEdit", "title", "", "Titre");
        bad["address"] = json!({"city":"Ville"});
        assert!(question(&bad).is_err());
        let mut malformed = change("accountEnforceExpiry", "", "66048", "");
        malformed["action"] = json!("DirectoryEditInspect");
        malformed.as_object_mut().unwrap().remove("snapshot");
        malformed["other"] = Value::Null;
        assert!(Plan::parse(&malformed, true).is_err());
    }

    #[test]
    fn exact_field_and_value_required() {
        let mut req = change("directoryEdit", "phone", "", "01 02 03 04 05");
        assert_eq!(
            Plan::parse(&req, false).unwrap().attribute,
            "telephoneNumber"
        );
        for (key, value) in [
            ("member", "g"),
            ("unicodePwd", "x"),
            ("userAccountControl", "512"),
            ("location", "x"),
            ("phone", "*"),
            ("mail", "x@exemple"),
            ("manager", "CN=Responsable"),
            ("department", "Interne\u{202e}"),
            ("title", ""),
        ] {
            assert!(
                question(&change("directoryEdit", key, "", value)).is_err(),
                "{key}"
            );
        }
        assert!(question(&change("directoryEdit", "description", "Ancien", "Ancien")).is_err());
        req["value"] = json!("");
        req["snapshot"]["before"] = json!("01 02 03 04 05");
        assert!(question(&req).is_err());
        req["clear"] = json!(true);
        assert_eq!(proposed(&req), "Champ effacé");
        req["object"]["dn"] = json!("CN=Exemple,OU=Autre,DC=example,DC=test");
        assert!(question(&req).is_err());
    }
    #[test]
    fn manager_identity_must_be_distinct_and_in_scope() {
        let mut req = change("directoryEdit", "manager", "", "responsable");
        assert!(question(&req).is_err());
        req["snapshot"]["link"] = json!(format!("CN=Responsable,{}", active().scope));
        req["snapshot"]["linkedId"] = json!(GUID);
        assert!(question(&req).is_err());
        req["snapshot"]["linkedId"] = json!(SECOND);
        assert!(proposed(&req).ends_with(&format!("\nCN=Responsable,{}", active().scope)));
        req["snapshot"]["link"] = json!("CN=Autre,DC=example,DC=test");
        assert!(question(&req).is_err());
    }
    #[test]
    fn expiry_is_exclusive_midnight_utc_and_no_unintended_clear() {
        let now = OffsetDateTime::UNIX_EPOCH;
        assert_eq!(expiry("1970-01-01", now).unwrap(), "116445600000000000");
        assert_eq!(
            display_expiry(&expiry("2028-02-29", now).unwrap()).unwrap(),
            "01/03/2028 à 00 h 00 UTC"
        );
        for s in [
            "1969-12-31",
            "2027-02-29",
            "2027-13-01",
            "2027-1-1",
            "2027-02-xx",
            "２０２７-01-01",
        ] {
            assert!(expiry(s, now).is_err())
        }
        let mut req = change("accountExpiry", "", "9223372036854775807", "");
        req["clear"] = json!(true);
        assert!(question(&req).is_err());
        req["snapshot"]["before"] = json!("134000000000000000");
        assert_eq!(Plan::parse(&req, false).unwrap().after().unwrap(), "0");
        req["snapshot"]["before"] = json!("");
        assert!(question(&req).is_err());
    }
    #[test]
    fn account_options_keep_other_flags_and_deny_ambiguous_evidence() {
        let req = change("accountDisable", "", "66048", "");
        assert_eq!(Plan::parse(&req, false).unwrap().after().unwrap(), "66050");
        for n in ["", "0", "514", "4096", "8192", "4294967296"] {
            assert!(question(&change("accountDisable", "", n, "")).is_err())
        }
        for (key, value) in [
            ("id", SECOND),
            ("stamp", "10"),
            ("stamp", "x:10"),
            ("stamp", ""),
            ("before", "invalid"),
            ("link", "abc"),
            ("more", ""),
        ] {
            let mut bad = req.clone();
            bad["snapshot"][key] = json!(value);
            assert!(question(&bad).is_err(), "{key}");
        }
        let req = change("accountForceChange", "", "134000000000000000", "");
        assert_eq!(Plan::parse(&req, false).unwrap().after().unwrap(), "0");
        assert!(question(&change("accountForceChange", "", "0", "")).is_err());
        assert!(question(&change(
            "accountForceChange",
            "",
            "134000000000000000",
            "-1"
        ))
        .is_err());
    }
    #[test]
    fn moving_preserves_rdn_and_binds_the_exact_ou() {
        let mut req = change("userMove", "", "Exemple", "");
        let destination = format!("OU=Destination,{}", active().scope);
        req["destination"] = json!({"id":SECOND,"dn":destination});
        req["snapshot"]["link"] = json!(destination);
        req["snapshot"]["linkedId"] = json!(SECOND);
        assert!(question(&req)
            .unwrap()
            .contains(&format!("CN=Exemple,{destination}")));
        for (key, value) in [
            ("kind", "group"),
            ("kind", "computer"),
            ("dn", "CN=Exemple,DC=example,DC=test"),
        ] {
            let mut bad = req.clone();
            bad["object"][key] = json!(value);
            assert!(question(&bad).is_err())
        }
        for (key, value) in [
            ("id", GUID),
            ("id", ""),
            ("dn", "OU=Externe,DC=example,DC=test"),
            ("dn", &active().scope),
            ("dn", &format!("OU=Autre,{}", active().scope)),
        ] {
            let mut bad = req.clone();
            bad["destination"][key] = json!(value);
            assert!(question(&bad).is_err())
        }
        req["snapshot"]["before"] = json!("Autre");
        assert!(question(&req).is_err());
    }
    #[test]
    fn moving_and_renaming_changes_only_the_rdn_inside_the_selected_ou() {
        let mut req = change("userMove", "", "Exemple", "Exemple Déplacé");
        let destination = format!("OU=Destination,{}", active().scope);
        req["destination"] = json!({"id":SECOND,"dn":destination});
        req["snapshot"]["link"] = json!(destination);
        req["snapshot"]["linkedId"] = json!(SECOND);
        let path = format!("CN=Exemple Déplacé,{destination}");
        assert!(question(&req).unwrap().contains(&path));
        let p = Plan::parse(&req, false).unwrap();
        assert_eq!(p.after().unwrap(), "Exemple Déplacé");
        let mut row = req["object"].clone();
        row["dn"] = json!(path);
        assert!(!matches_detail(&req, &row));
        row["name"] = json!("Exemple Déplacé");
        assert!(matches_detail(&req, &row));
        for (field, raw) in [
            ("id", SECOND),
            ("account", "autre"),
            ("kind", "group"),
            ("dn", &format!("CN=Exemple,{destination}")),
        ] {
            let mut other = row.clone();
            other[field] = json!(raw);
            assert!(!matches_detail(&req, &other));
        }
        for raw in [
            "Exemple",
            "exemple",
            "Nom,OU=Ailleurs",
            "CN=Nom",
            "Nom+UID=1",
            "Nom.",
            "Nom ",
            "#Nom",
            "Nom\n",
            &"X".repeat(65),
        ] {
            let mut bad = req.clone();
            bad["value"] = json!(raw);
            assert!(question(&bad).is_err());
        }
        req["clear"] = json!(true);
        assert!(question(&req).is_err());
    }
    #[test]
    fn ou_creation_requires_a_managed_parent_and_simple_name() {
        let mut req = change("ouCreate", "", "", "Salle");
        req["object"] = json!({"id":GUID,"dn":format!("OU=Division,{}",active().scope),"kind":"ou","name":"Salle 1","account":""});
        assert!(question(&req).unwrap().contains("Salle 1"));
        req["requireParentDenial"] = json!(true);
        assert!(question(&req).unwrap().contains("refus explicite"));
        for invalid in [json!(false), json!("1"), Value::Null] {
            let mut bad = req.clone();
            bad["requireParentDenial"] = invalid;
            assert!(question(&bad).is_err());
        }
        let mut bad = change("directoryEdit", "office", "Ancien", "Nouveau");
        bad["requireParentDenial"] = json!(true);
        assert!(question(&bad).is_err());
        for (key, value) in [
            ("kind", "user"),
            ("name", "Test,OU=Autre"),
            ("name", ".."),
            ("dn", "DC=example,DC=test"),
            ("id", SECOND),
        ] {
            let mut bad = req.clone();
            bad["object"][key] = json!(value);
            assert!(question(&bad).is_err());
        }
    }
}
