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

pub(super) const STALE:&str="Objet, valeur ou contrôleur modifié. Relisez la fiche avant de préparer une nouvelle intervention.";
const INVALID: &str =
    "Modification non autorisée ou incomplète. Reprenez l’aperçu depuis l’annuaire.";
const DATE: &str =
    "Choisissez la dernière date d’accès autorisée, aujourd’hui ou plus tard, en UTC.";
const UNCHANGED: &str = "La valeur demandée est déjà en place. Aucune intervention à effectuer.";
pub(crate) const ACTIONS: [(&str, &str); 7] = [
    ("prepareOuDelete", "ouDelete"),
    ("prepareUserMove", "userMove"),
    ("prepareDirectoryEdit", "directoryEdit"),
    ("prepareAccountDisable", "accountDisable"),
    ("prepareAccountExpiry", "accountExpiry"),
    ("prepareAccountForceChange", "accountForceChange"),
    ("prepareOuCreate", "ouCreate"),
];
pub(crate) fn operation(op: &str) -> Option<&'static str> {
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
}
impl Destination<'_> {
    pub(super) fn path(&self) -> String {
        format!("{},{}", self.rdn, self.dn)
    }
}

pub(super) struct Plan<'a> {
    pub(super) object: Option<Target<'a>>,
    pub(super) require_parent_denial: bool,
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

fn display_expiry(value: &str) -> Result<String> {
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
        let fields = if op == "userMove" || require_parent_denial {
            8
        } else {
            7
        };
        if req.as_object().map(|m| m.len()) != Some(fields)
            || req["action"]
                != if inspect {
                    "DirectoryEditInspect"
                } else {
                    "DirectoryEdit"
                }
            || o.as_object().map(|m| m.len()) != Some(5)
            || !safe(value, 256)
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
                || !segment(name, true)
                || name.trim() != name
                || !dn.get(..3).is_some_and(|s| s.eq_ignore_ascii_case("OU="))
                || !(guid(id) || id.is_empty() && dn.eq_ignore_ascii_case(&active().scope))
                || !browse::in_scope(&format!("OU={name},{dn}"), false)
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
        let destination = if op == "userMove" {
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
            if dest.as_object().map(|m| m.len()) != Some(2)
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
            })
        } else {
            None
        };
        let empty = value.is_empty();
        let (attribute, label) = match op {
            "directoryEdit" if empty == clear => {
                let (_, label, attribute, max, _) = FIELDS
                    .iter()
                    .find(|f| f.0 == key && f.4.contains(&kind))
                    .ok_or(INVALID)?;
                if !safe(value, *max) {
                    return Err(format!(
                        "Limite du champ {label} dépassée ({max} caractères)."
                    ));
                }
                if !clear {
                    match key {
                        "manager" | "managedBy" if !segment(value, false) => {
                            return Err(
                                "Saisissez uniquement l’identifiant Windows du responsable.".into(),
                            )
                        }
                        "mail" if !valid_mail(value) => {
                            return Err("Adresse de messagerie professionnelle incorrecte.".into())
                        }
                        "phone"
                            if !value.chars().any(|c| c.is_ascii_digit())
                                || !value
                                    .chars()
                                    .all(|c| c.is_ascii_digit() || " +.-()".contains(c)) =>
                        {
                            return Err("Numéro professionnel incorrect.".into())
                        }
                        _ => (),
                    }
                }
                (*attribute, *label)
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
            "userMove" if kind == "user" && !clear => ("name", "Déplacer l’utilisateur"),
            "ouCreate" => ("ou", "Créer une unité d’organisation"),
            _ => return Err(INVALID.into()),
        };
        let plan = Self {
            require_parent_denial,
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
                || !safe(link, 4096)
                || !get(snapshot, "stamp")?
                    .split_once(':')
                    .is_some_and(|(controller, n)| {
                        guid(controller)
                            && n.bytes().all(|b| b.is_ascii_digit())
                            && n.parse::<u64>().is_ok_and(|v| v > 0)
                    })
                || if let Some(ref dest) = plan.destination {
                    linked != dest.id || link != dest.dn || before != name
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
                Ok((flags | 2).to_string())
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
            _ if self.linked() => Ok(field(self.snapshot, "link").to_string()),
            _ => Ok(self.value.into()),
        }
    }
}

pub(crate) fn preview(mut req: Value, read: &mut dyn FnMut(&Value) -> Data) -> Data {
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
    if req["operation"] == "ouDelete" {
        return super::ou_undo::question(req);
    }
    let p = Plan::parse(req, false)?;
    let Some(ref target) = p.object else {
        let note = if p.value.is_empty() {
            String::new()
        } else {
            format!("\nDescription · {}", p.value)
        };
        let check = if p.require_parent_denial {
            "La création exige un refus explicite de supprimer les enfants sur le parent. Ce contrôle seul ne garantit pas la protection de la nouvelle unité."
        } else {
            "La création reste possible sans protection du parent."
        };
        return Ok(format!("Créer l’unité « {} » ?\nDans {}{note}\n\nL’unité sera vide. Les droits et stratégies hérités peuvent s’appliquer aux futurs objets. {check} Aucune permission ne sera modifiée. Les protections seront vérifiées après création.",p.name,p.dn));
    };
    if let Some(ref dest) = p.destination {
        let effect = if p.value.is_empty() {
            "Le nom sera conservé.".into()
        } else {
            format!("Renommer le nom commun en « {} » pendant le déplacement. L’identifiant de connexion est conservé. Les liens utilisant l’ancien chemin peuvent cesser de fonctionner.",dest.name)
        };
        return Ok(format!("Déplacer l’utilisateur « {} » ({}) ?\nDepuis {}\nVers {}\n\n{effect} Les stratégies de groupe et les droits hérités peuvent changer. Vérifiez la destination avant de continuer.",p.name,target.account,p.dn,dest.path()));
    }
    let next = p.after()?;
    let diff=match p.attribute{
        "userAccountControl"=>"Compte actif → désactivé. Les nouvelles connexions peuvent être bloquées et les services interrompus. Les sessions existantes peuvent rester ouvertes.".into(),
        "pwdLastSet"=>"Le changement de mot de passe sera obligatoire à la prochaine connexion. Vérifiez que l’utilisateur peut le changer. Les accès distants et services peuvent être bloqués.".into(),
        "accountExpires"=>format!("Avant · {}\nAprès · {}\nUne échéance repoussée ou retirée peut rendre l’accès à un compte expiré.",display_expiry(p.before())?,display_expiry(&next)?),
        _=>format!("Avant · {}\nAprès · {}\nSeul ce champ sera modifié.",if p.before().is_empty(){"Non renseigné"}else{p.before()},if p.clear{"Champ effacé"}else{&next}),
    };
    Ok(format!(
        "{} · {} ({})\n{}\n\n{diff}",
        p.label, p.name, target.account, p.dn
    ))
}

impl Directory {
    pub(crate) fn inspect_edit(&self, req: &Value, stop: &(dyn Fn() -> bool + Sync)) -> Data {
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
        if req["operation"] == "ouDelete" {
            return self.undo_ou(req, item, stop);
        }
        let plan = Plan::parse(req, false)?;
        if plan.object.is_none() {
            item["id"] = json!("");
            item["parentId"] = plan.snapshot["id"].clone();
            item["dn"] = json!(format!("OU={},{}", plan.name, plan.dn));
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
        #[cfg(windows)]
        {
            use super::{journal, ldap::account_edit, system, Scope};
            self.with_account(Scope::Directory, |credential| {
                if credential.is_some_and(|c| !c.domain_account()) {
                    return Err(super::CREDENTIAL.into());
                }
                let current = crate::native::windows_user();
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
        #[cfg(not(windows))]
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
        return row["dn"] == dest.path() && row["name"] == dest.name;
    }
    if row["dn"] != p.dn || row["name"] != p.name {
        return false;
    }
    match p.attribute {
        "userAccountControl" => {
            row["enabled"] == false
                && row["flags"]
                    .as_u64()
                    .is_some_and(|n| n.to_string() == value)
        }
        "pwdLastSet" => row["mustChange"] == true,
        "accountExpires" if p.clear => row["accountExpiry"] == "never",
        "accountExpires" => filetime(&value).is_some_and(|v| row["accountUntil"] == display_utc(v)),
        "manager" | "managedBy" => row["manager"] == value,
        _ => row[field(req, "field")] == value,
    }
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
        assert!(question(&req).unwrap().contains("effacé"));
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
        assert!(question(&req).unwrap().contains("CN=Responsable"));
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
