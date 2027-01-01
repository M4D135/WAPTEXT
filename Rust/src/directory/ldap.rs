//! WinLDAP v3 signé et chiffré en contexte Windows du technicien. Les
//! diagnostics peuvent vérifier le PDC séparément de la session courante.
use super::*;
mod api;
mod lockouts_reader;
pub(super) use lockouts_reader::{health_root, lockout_target};
pub(super) mod account_edit;
pub(super) mod field;
pub(super) mod arrival;
pub(super) mod group_lifecycle;
pub(super) mod bitlocker;
pub(super) mod membership;
pub(super) mod leaf;
pub(super) mod recycle;
pub(super) mod ou_undo;
#[cfg(windows)]
pub(super) mod password;
pub(super) mod policy;
pub(crate) mod reader;
mod recovery;
mod primary_members;
mod related;
mod review;
use api::*;
use reader::{ok, Entry, Session, Values, INVALID};
use super::field::Property;
use std::ptr::null_mut;
use zeroize::Zeroize;

/// Seul attribut lu de l’ancien LAPS : la date. Il ne donne ni compte ni mot de passe.
const LEGACY: &str = "ms-Mcs-AdmPwdExpirationTime";
const MOVE_UNKNOWN: &str =
    "Déplacement demandé. Vérifiez le résultat dans l’annuaire avant de réessayer.";

#[derive(PartialEq, Eq)]
enum LinkPage {
    End,
    More,
    Omitted,
}

struct Binary(*mut *mut LDAP_BERVAL);
impl Drop for Binary {
    fn drop(&mut self) {
        unsafe {
            ldap_value_free_len(self.0);
        }
    }
}

impl Entry {
    fn delegation(&self) -> Option<browse::Delegation> {
        unsafe {
            // Une tranche nommée « ;range=… » ne prouve pas l'absence d’un attribut.
            let ptr = ldap_get_valuesW(self.0, self.1, &HSTRING::from(EFFECTIVE));
            if ptr.is_null() {
                return None;
            }
            let values = Values(ptr);
            let count = ldap_count_valuesW(Some(values.0.cast())) as usize;
            browse::Delegation::read((0..count).map(|i| {
                let name = *values.0.add(i);
                if name.is_null() || name.len() > 256 {
                    return None;
                }
                name.to_string().ok()
            }))
        }
    }

    fn text(&self, key: &str) -> Result<Option<Zeroizing<String>>> {
        self.with_text(key, |words| {
            let result = String::from_utf16(words)
                .map(Zeroizing::new)
                .map_err(|_| INVALID.to_owned());
            words.zeroize();
            result
        })
    }
    fn get(&self, key: &str) -> Result<String> {
        Ok(self.text(key)?.map(|s| s.to_string()).unwrap_or_default())
    }
    fn bytes(&self, key: &str) -> Result<Option<Zeroizing<Vec<u8>>>> {
        unsafe {
            let values = ldap_get_values_lenW(self.0, self.1, &HSTRING::from(key));
            if values.is_null() {
                return self.missing();
            }
            let data = Binary(values);
            if ldap_count_values_len(data.0) != 1 || (*values).is_null() {
                return Err(INVALID.into());
            }
            let item = &**values;
            if item.bv_len == 0 || item.bv_len > 65552 || item.bv_val.is_null() {
                return Err(INVALID.into());
            }
            let raw = std::slice::from_raw_parts(item.bv_val.0, item.bv_len as usize);
            Ok(Some(Zeroizing::new(raw.to_vec())))
        }
    }
    fn card_groups(&self) -> card::Groups {
        self.first_links("memberOf").0
    }
    /// Au moins une valeur lisible, sans la copier.
    fn present(&self, key: &str) -> bool {
        unsafe {
            let values = ldap_get_values_lenW(self.0, self.1, &HSTRING::from(key));
            if values.is_null() {
                return false;
            }
            let data = Binary(values);
            ldap_count_values_len(data.0) > 0
        }
    }
    // Le booléen ne prouve pas l'absence de liens. Seul un filtre BASE
    // concordant peut confirmer l'omission sur la même révision.
    fn first_links(&self, attr: &str) -> (card::Groups, bool) {
        let (mut groups, page) = self.relation_range(attr, 0);
        groups.partial |= page == LinkPage::More;
        (groups, page == LinkPage::Omitted)
    }
    // Une valeur absente peut aussi provenir des droits de lecture. Ne jamais
    // traiter la projection sans suffixe comme une tranche de continuation.
    fn relation_range(&self, attr: &str, start: usize) -> (card::Groups, LinkPage) {
        let last = format!("{attr};range={start}-*");
        let page = format!("{attr};range={start}-{}", start + card::GROUP_LIMIT - 1);
        let mut groups = card::Groups::default();
        let mut omitted = start == 0;
        let names = [(last.as_str(), false), (page.as_str(), true), (attr, false)];
        for (attr, more) in names.into_iter().take(if start == 0 { 3 } else { 2 }) {
            unsafe {
                let ptr = ldap_get_valuesW(self.0, self.1, &HSTRING::from(attr));
                if ptr.is_null() {
                    omitted &= self.missing::<()>().is_ok();
                    continue;
                }
                let values = Values(ptr);
                let count = ldap_count_valuesW(Some(values.0.cast())) as usize;
                if count == 0 {
                    omitted = false;
                    continue;
                }
                groups.partial = count > card::GROUP_LIMIT || (more && count != card::GROUP_LIMIT);
                for index in 0..count.min(card::GROUP_LIMIT) {
                    let value = *values.0.add(index);
                    if value.is_null() || value.len() > card::GROUP_DN_LIMIT {
                        groups.partial = true;
                        continue;
                    }
                    match value.to_string() {
                        Ok(dn) => groups.push(dn),
                        Err(_) => groups.partial = true,
                    }
                }
                let page = if more && count == card::GROUP_LIMIT {
                    LinkPage::More
                } else {
                    LinkPage::End
                };
                return (groups, page);
            }
        }
        groups.partial = true;
        let page = if omitted {
            LinkPage::Omitted
        } else {
            LinkPage::End
        };
        (groups, page)
    }
    fn guid(&self) -> Result<[u8; 16]> {
        let bytes = self.bytes("objectGUID")?.ok_or(INVALID)?;
        let guid: [u8; 16] = bytes.as_slice().try_into().map_err(|_| INVALID)?;
        if guid == [0; 16] {
            return Err(INVALID.into());
        }
        Ok(guid)
    }
    fn dn(&self) -> Result<String> {
        let dn = self.get("distinguishedName")?;
        if dn.chars().any(char::is_control) || !beneath(&dn, &active().scope) {
            return Err(INVALID.into());
        }
        Ok(dn)
    }
}

impl Session {
    fn open() -> Result<Self> {
        permitted(false)?;
        Self::connect(&active().domain)
    }
    fn search<T>(
        &self,
        base: &str,
        filter: &str,
        keys: &[&str],
        only_base: bool,
        mut process: impl FnMut(&Entry) -> Result<T>,
    ) -> Result<Vec<T>> {
        let mut rows = vec![];
        let scope = if only_base {
            LDAP_SCOPE_BASE
        } else {
            LDAP_SCOPE_SUBTREE
        };
        self.visit(base, filter, keys, scope, &|| Ok(()), |entry| {
            rows.push(process(entry)?);
            Ok(true)
        })?;
        Ok(rows)
    }
    fn machine(&self, name: &str) -> Result<Machine> {
        if !valid_name(name) {
            return Err(INVALID_TARGET.into());
        }
        let filter = format!("(&(objectCategory=computer)(sAMAccountName={name}$))");
        let mut entries = self.search(
            &active().scope,
            &filter,
            &[
                "distinguishedName",
                "objectGUID",
                "dNSHostName",
                "sAMAccountName",
            ],
            false,
            |e| {
                if !e
                    .get("sAMAccountName")?
                    .eq_ignore_ascii_case(&format!("{name}$"))
                {
                    return Err(INVALID.into());
                }
                Ok(Machine {
                    dn: e.dn()?,
                    guid: e.guid()?,
                    dns: e.get("dNSHostName")?,
                })
            },
        )?;
        if entries.len() > 1 {
            return Err(INVALID.into());
        }
        entries
            .pop()
            .ok_or_else(|| format!("Poste {name} introuvable dans Active Directory."))
    }
    fn directory_card(&self, target: &str, machine: &Machine) -> Data {
        // La première lecture exacte a fixé le DN, le domaine et le GUID.
        // Limiter la seconde lecture à cet objet et aux propriétés de la fiche.
        let filter = format!("(&(objectCategory=computer)(sAMAccountName={target}$))");
        let mut rows = self.search(
            &machine.dn,
            &filter,
            &[
                "objectGUID",
                "distinguishedName",
                "dNSHostName",
                "name",
                "operatingSystem",
                "userAccountControl",
                "whenChanged",
                // La date seule. Le mot de passe géré ne se demande jamais ici.
                "msLAPS-PasswordExpirationTime",
                LEGACY,
                "memberOf;range=0-499",
            ],
            true,
            |e| {
                Ok(card::Details {
                    machine: Machine {
                        guid: e.guid()?,
                        dn: e.dn()?,
                        dns: e.get("dNSHostName")?,
                    },
                    name: e.get("name")?,
                    os: e.get("operatingSystem")?,
                    flags: e.get("userAccountControl")?,
                    modified: e.get("whenChanged")?,
                    laps: e.get("msLAPS-PasswordExpirationTime")?,
                    legacy: e.get(LEGACY)?,
                    groups: e.card_groups(),
                })
            },
        )?;
        if rows.len() != 1 {
            return Err(INVALID.into());
        }
        rows.pop().ok_or(INVALID)?.present(target, machine)
    }
    fn units(&self) -> Result<Vec<Unit>> {
        permitted(true)?;
        self.search(
            &active().parent,
            "(objectClass=organizationalUnit)",
            &["distinguishedName", "objectGUID", "name"],
            false,
            |e| {
                let name = e.get("name")?;
                if name.is_empty() {
                    return Err(INVALID.into());
                }
                Ok(Unit {
                    name,
                    guid: e.guid()?,
                    dn: e.dn()?,
                })
            },
        )
    }
    fn check_available(&self, proposed: &str) -> Result<()> {
        if !valid_name(proposed) {
            return Err(INVALID_TARGET.into());
        }
        let filter=format!("(&(objectCategory=computer)(|(name={proposed})(sAMAccountName={proposed}$)(dNSHostName={proposed})(dNSHostName={proposed}.*)))");
        if !self
            .search(&active().root, &filter, &["objectGUID"], false, |_| Ok(()))?
            .is_empty()
        {
            return Err(format!(
                "Le nom {proposed} est déjà utilisé dans le domaine."
            ));
        }
        Ok(())
    }
    fn propose(&self, proposal: Proposed) -> Result<String> {
        let name = match proposal {
            Proposed::Exact(name) => name,
            Proposed::Prefix(prefix) => {
                let filter=format!("(&(objectCategory=computer)(|(name={prefix}*)(sAMAccountName={prefix}*)(dNSHostName={prefix}*)))");
                let used = self.search(
                    &active().parent,
                    &filter,
                    &["name", "sAMAccountName", "dNSHostName"],
                    false,
                    |e| {
                        Ok([
                            e.get("name")?,
                            e.get("sAMAccountName")?,
                            e.get("dNSHostName")?,
                        ])
                    },
                )?;
                first_free(&prefix, &used.into_iter().flatten().collect::<Vec<_>>())?
            }
        };
        self.check_available(&name)?;
        Ok(name)
    }
    fn laps(&self, target: &str, machine: &Machine) -> Result<Answer> {
        // Requête BASE sur l’objet déjà identifié. Jamais de champ confidentiel
        // dans une lecture de sous-arbre, même limité à un seul résultat.
        let filter = format!("(&(objectCategory=computer)(sAMAccountName={target}$))");
        let mut rows = self.search(
            &machine.dn,
            &filter,
            &[
                "objectGUID",
                "msLAPS-PasswordExpirationTime",
                "msLAPS-EncryptedPassword",
                "msLAPS-Password",
                LEGACY,
            ],
            true,
            |e| {
                if e.guid()? != machine.guid {
                    return Err(NO_LAPS.into());
                }
                let encrypted = e.bytes("msLAPS-EncryptedPassword")?;
                let plain = if encrypted.is_none() {
                    e.text("msLAPS-Password")?
                } else {
                    None
                };
                let read = laps::read(encrypted, plain, &e.get("msLAPS-PasswordExpirationTime")?);
                Ok((read, card::expiry(&e.get(LEGACY)?)))
            },
        )?;
        if rows.len() != 1 {
            return Err(NO_LAPS.into());
        }
        match rows.pop().ok_or(NO_LAPS)? {
            (Ok(record), legacy) => Ok(Answer::Laps(
                laps::Record {
                    id: browse::guid(machine.guid),
                    dn: machine.dn.clone(),
                    ..record
                },
                legacy,
            )),
            // Windows LAPS ne répond pas, l’ancien a laissé sa date : elle se montre seule.
            (Err(why), Some(legacy)) => Ok(Answer::Data(json!({"legacy":legacy,"missing":format!("Seule la date de l’ancien LAPS est lisible. {why}")}))),
            (Err(why), None) => Err(why),
        }
    }
    // Le DN vient du plan natif obtenu depuis LDAP. Une OU recréée au même
    // emplacement ne doit jamais pouvoir remplacer celle qui a été approuvée.
    fn verify_unit(&self, ou: &Unit) -> Result<()> {
        permitted(true)?;
        if !ou_below(&ou.dn, &active().parent) {
            return Err(RECALC.into());
        }
        if active().lab0 {
            site(ou).ok_or(RECALC)?;
        }
        let fresh = self.search(
            &ou.dn,
            "(objectClass=organizationalUnit)",
            &["objectGUID", "distinguishedName", "name"],
            true,
            |e| {
                Ok(Unit {
                    guid: e.guid()?,
                    dn: e.dn()?,
                    name: e.get("name")?,
                })
            },
        )?;
        if fresh.as_slice() != std::slice::from_ref(ou) {
            return Err(RECALC.into());
        }
        Ok(())
    }
    fn move_to(&self, target: &str, expected: &Machine, ou: &Unit) -> Result<()> {
        self.verify_unit(ou)?;
        let current = self.machine(target)?;
        if &current != expected {
            return Err(RECALC.into());
        }
        current.check(target, false)?;
        let (rdn, parent) = split_dn(&current.dn).ok_or(INVALID)?;
        if parent.eq_ignore_ascii_case(&ou.dn) {
            return Err(RECALC.into());
        }
        crate::effects::sending();
        let code = unsafe {
            ldap_rename_ext_sW(
                self.0,
                &HSTRING::from(&current.dn),
                &HSTRING::from(rdn),
                &HSTRING::from(&ou.dn),
                1,
                null_mut(),
                null_mut(),
            )
        };
        moved(code)?;
        let done = self.machine(target).map_err(|_| MOVE_UNKNOWN)?;
        if done.guid != current.guid
            || !done
                .parent()
                .is_ok_and(|dn| dn.eq_ignore_ascii_case(&ou.dn))
        {
            return Err(
                "Destination non confirmée. Vérifiez la fiche du poste avant de réessayer.".into(),
            );
        }
        Ok(())
    }
    fn apply(&self, plan: Plan, account: Option<&Credential>) -> Result<Answer> {
        match &plan.change {
            Change::Move(ou) => {
                let origin = account_edit::home(self, &plan.machine.dn, &|| Ok(()));
                self.move_to(&plan.target, &plan.machine, ou)?;
                Ok(Answer::Data(
                    json!({"message":"Poste déplacé dans l’unité prévue.","Moved":true,"TargetDN":ou.dn,"originId":origin}),
                ))
            }
            Change::Rename { name: new, .. } => {
                let movement = plan.move_after_rename();
                if let Some(ou) = movement {
                    if site(ou) != Some(site_code(new)?) {
                        return Err(RECALC.into());
                    }
                    self.verify_unit(ou)?;
                }
                self.check_available(new)?;
                let now = self.machine(&plan.target)?;
                plan.validate(&now, &plan.change)?;
                system::rename(&now, &plan.target, new, account.ok_or(CREDENTIAL)?)?;
                // Ne répéter que la lecture. Une réplication différée ou une
                // identité divergente ne justifie jamais un deuxième renommage.
                let mut confirmed = None;
                for delay in [0, 350, 900] {
                    if delay > 0 {
                        std::thread::sleep(Duration::from_millis(delay));
                    }
                    if let Ok(after) = self.machine(new) {
                        if after.guid != now.guid {
                            break;
                        }
                        if now.renamed(&after, new) {
                            confirmed = Some(after);
                            break;
                        }
                    }
                }
                let status = match (&confirmed, movement) {
                    (None, _) => RenameStatus::Pending {
                        movement: movement.is_some(),
                    },
                    (Some(_), None) => RenameStatus::Confirmed,
                    (Some(after), Some(ou)) => match self.move_to(new, after, ou) {
                        Ok(()) => RenameStatus::Moved,
                        Err(reason) => RenameStatus::MoveFailed(reason),
                    },
                };
                Ok(Answer::Data(rename_receipt(new, status)))
            }
        }
    }
}
/// Seul un code de refus prouve que le poste n’a pas bougé. Une coupure ou une
/// réponse incomplète laisse le déplacement à vérifier.
fn moved(code: u32) -> Result<()> {
    match code {
        0 => Ok(()),
        16 | 17 | 19 | 20 | 21 | 32 | 34 | 49 | 50 | 53 | 64..=69 => {
            crate::effects::refused();
            ok(code)
        }
        _ => Err(MOVE_UNKNOWN.into()),
    }
}
/// Consultation uniquement. La base et le type proviennent du protocole
/// fermé de `browse`. Les relations ne sont chargées que pour une fiche.
pub(super) fn browse(request: &browse::Request, stop: &(dyn Fn() -> bool + Sync)) -> Data {
    let session = Session::open()?;
    if request.related.is_some() {
        return related::read(&session, request, stop);
    }
    if let Some(direction) = request.nested {
        let attr = match direction {
            browse::Direction::Groups => "memberOf",
            browse::Direction::Members => "member",
            browse::Direction::Primary => return primary_members::read(&session, request, stop),
        };
        let check = || {
            if stop() {
                Err(browse::CANCELLED.to_owned())
            } else {
                Ok(())
            }
        };
        let mut proofs = 0u64;
        let mut answer = browse::nested::walk(request, |base, kind, start| {
            let range = format!("{attr};range={start}-{}", start + card::GROUP_LIMIT - 1);
            let mut keys = vec![
                "distinguishedName",
                "objectGUID",
                "objectCategory",
                "uSNChanged",
                &range,
            ];
            let upward = start == 0 && direction == browse::Direction::Groups;
            if upward {
                keys.push("objectSid");
                if kind == browse::Kind::Group {
                    keys.push("adminCount");
                }
                if matches!(kind, browse::Kind::User | browse::Kind::Computer) {
                    keys.push("primaryGroupID");
                }
            }
            let mut page = None;
            let mut primary_sid = None;
            session.visit(
                base,
                kind.filter(),
                &keys,
                LDAP_SCOPE_BASE,
                &check,
                |entry| {
                    if page.is_some() {
                        return Err(INVALID.into());
                    }
                    let (kind, _) = browse::category(&entry.get("objectCategory")?)?;
                    let mut privileged = false;
                    let mut sid_read = false;
                    let mut omitted = false;
                    let admin_marker = upward && kind == browse::Kind::Group
                        && entry.get("adminCount").is_ok_and(|v| v == "1");
                    if upward {
                        if let Ok(Some(sid)) = entry.bytes("objectSid") {
                            if kind == browse::Kind::Group {
                                sid_read = browse::identifiers::group_sid(&sid);
                                privileged = browse::identifiers::privileged(&sid);
                            } else if let Ok(rid) = entry.get("primaryGroupID") {
                                primary_sid = browse::identifiers::primary_sid(&sid, &rid);
                            }
                        }
                    }
                    let (groups, more) =
                        if direction == browse::Direction::Members && kind != browse::Kind::Group {
                            (card::Groups::default(), false)
                        } else {
                            let (groups, page) = entry.relation_range(attr, start);
                            omitted = page == LinkPage::Omitted;
                            (groups, page == LinkPage::More)
                        };
                    page = Some(browse::nested::Page {
                        dn: entry.dn()?,
                        guid: entry.guid()?,
                        kind,
                        version: entry.get("uSNChanged")?.parse().ok(),
                        primary: None,
                        primary_read: false,
                        privileged,
                        admin_marker,
                        sid_read,
                        links: groups.rows,
                        partial: groups.partial,
                        more,
                        omitted,
                    });
                    Ok(true)
                },
            )?;
            check()?;
            if let (Some(sid), Some(root)) = (primary_sid, &mut page) {
                if request.id.as_deref() != Some(browse::guid(root.guid).as_str())
                    || !root.dn.eq_ignore_ascii_case(&request.base)
                {
                    return Err(INVALID.into());
                }
                root.primary_read = true;
                let filter = format!(
                    "(&(objectCategory=group)(objectSid={}))",
                    browse::identifiers::escaped(&sid)
                );
                let mut found = None;
                let result = session.visit(
                    &active().scope,
                    &filter,
                    &["distinguishedName", "objectGUID", "objectSid"],
                    LDAP_SCOPE_SUBTREE,
                    &check,
                    |entry| {
                        let dn = entry.dn()?;
                        let seen = entry.bytes("objectSid")?.ok_or(INVALID)?;
                        if found.is_some()
                            || !browse::in_scope(&dn, true)
                            || seen.as_slice() != sid.as_slice()
                        {
                            return Err(INVALID.into());
                        }
                        found = Some((dn, entry.guid()?));
                        Ok(true)
                    },
                );
                check()?;
                if result.is_ok() {
                    root.primary = found;
                }
            }
            Ok(page)
        }, |silent| {
            let property = match direction {
                browse::Direction::Members => Property::MEMBERS,
                _ => Property::GROUPS,
            };
            let clock = std::time::Instant::now();
            let Ok(Some(connection)) = field::Connection::read(&session, &check) else {
                return false;
            };
            proofs = 1;
            silent.iter().all(|o| {
                if clock.elapsed() >= Duration::from_secs(10) {
                    return false;
                }
                proofs += 2;
                let id = browse::guid(o.guid);
                field::Rights::read(&connection, &session, &o.dn, &id, o.kind, &check)
                    .is_ok_and(|r| r.is_some_and(|r| r.readable(&property) == Some(true)))
            })
        })?;
        check()?;
        // Deux lectures BASE au plus, sur la même session signée. Une
        // absence ou un refus n’est jamais une preuve d’absence du lien.
        if let (Some((group, id)), Some(filter)) = (
            &request.explain,
            browse::nested::chain_filter(request, &answer),
        ) {
            let confirm = |dn: &str, guid: &str, filter: &str| {
                group_lifecycle::one(
                    &session,
                    dn,
                    filter,
                    &["distinguishedName", "objectGUID"],
                    &check,
                    |e| {
                        if !e.dn()?.eq_ignore_ascii_case(dn) || browse::guid(e.guid()?) != guid {
                            return Err(INVALID.into());
                        }
                        Ok(())
                    },
                )
                .is_ok()
            };
            let ok = confirm(
                &request.base,
                request.id.as_deref().ok_or(INVALID)?,
                &filter,
            );
            let same = confirm(group, id, browse::Kind::Group.filter());
            check()?;
            answer["chainConfirmed"] = json!(ok && same);
            answer["reads"] = json!(answer["reads"].as_u64().ok_or(INVALID)? + 2);
        }
        answer["reads"] = json!(answer["reads"].as_u64().ok_or(INVALID)? + proofs);
        return Ok(answer);
    }
    let answer = read_object(&session, request, stop, true)?;
    if request.review {
        return review::complete(&session, answer, &|| {
            if stop() { Err(browse::CANCELLED.to_owned()) } else { Ok(()) }
        });
    }
    Ok(answer)
}

const EFFECTIVE: &str = "allowedAttributesEffective";

fn read(session: &Session, request: &browse::Request, stop: &(dyn Fn() -> bool + Sync)) -> Data {
    // Les contrôles avant et après intervention restent indépendants de cet indice.
    read_object(session, request, stop, false)
}

// Une fiche sans valeur memberOf ou member est courante. Une seule relecture
// BASE sur la même session tranche les deux omissions. Toute incertitude
// laisse les relations partielles, y compris si un seul lien reste invisible.
fn confirm_omitted(
    request: &browse::Request,
    object: &mut browse::Object,
    groups: bool,
    members: bool,
    verify: impl FnOnce(&str, &browse::Object) -> bool,
) {
    let Ok(revision) = object.usn_changed.parse::<i64>() else {
        return;
    };
    if (!groups && !members)
        || revision <= 0
        || revision.to_string() != object.usn_changed
        || !request.base.eq_ignore_ascii_case(&object.dn)
        || request.id.as_deref() != Some(browse::guid(object.guid).as_str())
        || object.account.is_empty()
        || (groups && !object.groups.rows.is_empty())
        || (members && (request.kind != browse::Kind::Group || !object.members.rows.is_empty()))
    {
        return;
    }
    let kind = request.kind.filter();
    let guid = browse::identifiers::escaped(&object.guid);
    let parents = if groups { "(!(memberOf=*))" } else { "" };
    let children = if members { "(!(member=*))" } else { "" };
    let filter = format!("(&{kind}(objectGUID={guid})(uSNChanged={revision}){parents}{children})");
    if verify(&filter, object) {
        if groups {
            object.groups.partial = false;
        }
        if members {
            object.members.partial = false;
        }
    }
}

/// Le filtre négatif vaut aussi pour des liens que ce compte ne peut pas lire.
/// Seul son droit de lecture sépare une liste vide d’une liste masquée.
fn doubt(links: &mut card::Groups, access: Option<bool>) {
    links.doubt = match access {
        Some(true) => None,
        Some(false) => {
            links.partial = true;
            Some("hidden")
        }
        None => Some("unproven"),
    };
}

fn read_object(
    session: &Session,
    request: &browse::Request,
    stop: &(dyn Fn() -> bool + Sync),
    explorer: bool,
) -> Data {
    let check = || {
        if stop() {
            Err(browse::CANCELLED.to_owned())
        } else {
            Ok(())
        }
    };
    let mut rows = browse::Rows::new(request);
    let branch = request.kind == browse::Kind::Branch;
    let detail = request.id.is_some();
    let users = matches!(request.kind, browse::Kind::User | browse::Kind::All);
    let logons = users || request.kind == browse::Kind::Computer;
    let members = detail && request.kind == browse::Kind::Group;
    // Les coordonnées de contact ne servent ni aux listes ni aux contrôles
    // internes des écritures. Les lire uniquement à l'ouverture de la fiche.
    let card = detail && explorer;
    // Une recherche de personne montre de quoi la reconnaître, rien de plus.
    let person = request.lookup && users;
    let scope = if detail {
        LDAP_SCOPE_BASE
    } else if request.recursive {
        LDAP_SCOPE_SUBTREE
    } else {
        LDAP_SCOPE_ONELEVEL
    };
    if !detail {
        // En particulier, un CN d’objet ne doit pas servir de conteneur.
        let mut valid = false;
        session.visit(
            &request.base,
            browse::Kind::Branch.filter(),
            &["distinguishedName"],
            LDAP_SCOPE_BASE,
            &check,
            |e| {
                valid = e.dn()?.eq_ignore_ascii_case(&request.base);
                Ok(true)
            },
        )?;
        if !valid {
            return Err("Unité ou conteneur introuvable. Relisez son parent.".into());
        }
    }
    let mut keys = vec!["distinguishedName", "objectGUID", "objectCategory", "name"];
    if !branch {
        keys.extend([
            "sAMAccountName",
            "displayName",
            "dNSHostName",
            "userAccountControl",
            "whenChanged",
        ]);
    }
    if logons {
        keys.push("operatingSystem");
    }
    if detail {
        keys.push("memberOf;range=0-499");
    }
    if card {
        keys.extend([
            "uSNChanged",
            "description",
            "department",
            "physicalDeliveryOfficeName",
            EFFECTIVE,
        ]);
        if users {
            keys.extend(super::account_edit::profile_fields().map(|(_, attr)| attr));
            keys.extend(super::account_edit::contact_fields().map(|(_, attr)| attr));
            keys.extend([
                "userPrincipalName",
                "mail",
                "telephoneNumber",
                "title",
                "manager",
            ]);
        } else if members {
            keys.extend(["mail", "managedBy", "groupType"]);
        } else if request.kind == browse::Kind::Computer {
            keys.extend(["managedBy", "location"]);
        }
        if matches!(request.kind, browse::Kind::User | browse::Kind::Computer) {
            keys.extend(membership::GUARDS);
            keys.extend(membership::MARKERS);
        }
    }
    if request.copy_manager {
        keys.push("manager");
    }
    if request.review {
        keys.extend(review::KEYS);
    }
    if person {
        keys.extend(["title", "department", "mail"]);
        keys.extend(browse::lookup::PHONES);
    }
    if members {
        keys.push("member;range=0-499");
    }
    if logons {
        keys.push("lastLogonTimestamp");
    }
    if users {
        keys.extend([
            "msDS-User-Account-Control-Computed",
            "pwdLastSet",
            "accountExpires",
            "msDS-UserPasswordExpiryTimeComputed",
        ]);
        if detail {
            keys.push("lockoutTime");
        }
    }
    let mut pending = None;
    session.visit(
        &request.base,
        &request.filter(),
        &keys,
        scope,
        &check,
        |entry| {
            let mut object = browse::Object {
                guid: entry.guid()?,
                dn: entry.dn()?,
                name: entry.get("name")?,
                category: entry.get("objectCategory")?,
                ..Default::default()
            };
            if !branch {
                object.display = entry.get("displayName")?;
                object.account = entry.get("sAMAccountName")?;
                object.dns = entry.get("dNSHostName")?;
                object.flags = entry.get("userAccountControl")?;
                object.changed = entry.get("whenChanged")?;
            }
            let (mut omitted_groups, mut omitted_members) = (false, false);
            if logons {
                object.os = entry.get("operatingSystem").unwrap_or_default();
            }
            if detail {
                (object.groups, omitted_groups) = entry.first_links("memberOf");
            }
            if card {
                // Un texte facultatif absent, multivalué ou mal formé ne
                // doit ni bloquer la fiche ni fournir une identité de secours.
                let optional = |key| entry.get(key).unwrap_or_default();
                object.usn_changed = optional("uSNChanged");
                object.description = optional("description");
                object.department = optional("department");
                object.office = optional("physicalDeliveryOfficeName");
                if users {
                    object.profile_text = super::account_edit::profile_fields()
                        .map(|(key, attr)| (key, optional(attr)))
                        .collect();
                    object.profile_text.extend(super::account_edit::contact_fields().filter_map(|(key, attr)| {
                        entry.contact(attr).ok().map(|value| (key, value))
                    }));
                    object.upn = optional("userPrincipalName");
                    object.mail = optional("mail");
                    object.phone = optional("telephoneNumber");
                    object.title = optional("title");
                    object.manager = optional("manager");
                } else if members {
                    object.mail = optional("mail");
                    object.manager = optional("managedBy");
                    object.group_type = optional("groupType");
                } else if request.kind == browse::Kind::Computer {
                    object.manager = optional("managedBy");
                    object.location = optional("location");
                }
                object.delegation = entry.delegation();
                object.barrier = membership::barrier(entry, request.kind);
            }
            if request.copy_manager {
                object.manager = entry.get("manager").unwrap_or_default();
            }
            object.review = request.review.then(|| review::signals(entry));
            if person {
                let optional = |key| entry.get(key).unwrap_or_default();
                object.title = optional("title");
                object.department = optional("department");
                object.mail = optional("mail");
                object.phone = optional("telephoneNumber");
                object.profile_text = super::account_edit::contact_fields()
                    .filter(|(_, attr)| browse::lookup::PHONES.contains(attr))
                    .filter_map(|(key, attr)| entry.contact(attr).ok().map(|value| (key, value)))
                    .collect();
            }
            if members {
                (object.members, omitted_members) = entry.first_links("member");
            }
            if logons {
                object.last_logon = entry.get("lastLogonTimestamp")?;
            }
            if users {
                object.computed = entry.get("msDS-User-Account-Control-Computed")?;
                object.pwd_set = entry.get("pwdLastSet")?;
                object.expires = entry.get("accountExpires")?;
                object.pwd_expires = entry.get("msDS-UserPasswordExpiryTimeComputed")?;
                if detail {
                    object.lockout = entry.get("lockoutTime")?;
                }
            }
            if card {
                if pending
                    .replace((object, omitted_groups, omitted_members))
                    .is_some()
                {
                    return Err(INVALID.into());
                }
                Ok(true)
            } else {
                rows.push(object)
            }
        },
    )?;
    check()?;
    if let Some((mut object, groups, members)) = pending {
        confirm_omitted(request, &mut object, groups, members, |filter, expected| {
            let keys = [
                "objectGUID",
                "distinguishedName",
                "sAMAccountName",
                "uSNChanged",
            ];
            group_lifecycle::one(session, &request.base, filter, &keys, &check, |e| {
                Ok(e.guid()? == expected.guid
                    && e.dn()? == expected.dn
                    && e.get("sAMAccountName")? == expected.account
                    && e.get("uSNChanged")? == expected.usn_changed)
            }) == Ok(true)
        });
        check()?;
        let groups = groups && !object.groups.partial;
        let members = members && !object.members.partial;
        if groups || members {
            let id = browse::guid(object.guid);
            let connection = field::Connection::read(session, &check)?;
            let rights = match &connection {
                Some(c) => field::Rights::read(c, session, &object.dn, &id, request.kind, &check)?,
                None => None,
            };
            let access = |property| rights.as_ref().and_then(|r| r.readable(property));
            if groups {
                doubt(&mut object.groups, access(&Property::GROUPS));
            }
            if members {
                doubt(&mut object.members, access(&Property::MEMBERS));
            }
        }
        rows.push(object)?;
    }
    rows.finish()
}

#[cfg(test)]
mod omitted_tests {
    use super::*;

    fn sample() -> (browse::Request, browse::Object) {
        let mut object = browse::Object {
            guid: [1; 16],
            dn: format!("CN=Essai,OU=Test,{}", active().scope),
            account: "Essai".into(),
            usn_changed: "12".into(),
            ..Default::default()
        };
        object.groups.partial = true;
        object.members.partial = true;
        let request = browse::Request::parse(&json!({
            "action":"DirectoryBrowse","op":"detail","kind":"group",
            "id":browse::guid(object.guid),"dn":object.dn
        }))
        .unwrap();
        (request, object)
    }

    #[test]
    fn omitted_links_need_one_matching_revision_and_explicit_negative_filters() {
        let (q, mut object) = sample();
        confirm_omitted(&q, &mut object, true, true, |filter, _| {
            assert!(filter.contains("(objectCategory=group)(objectGUID="));
            assert!(filter.ends_with("(uSNChanged=12)(!(memberOf=*))(!(member=*)))"));
            false
        });
        assert!(object.groups.partial && object.members.partial);
        confirm_omitted(&q, &mut object, true, false, |filter, _| {
            assert!(filter.contains("(!(memberOf=*))") && !filter.contains("(!(member=*))"));
            true
        });
        assert!(!object.groups.partial && object.members.partial);
        confirm_omitted(&q, &mut object, false, true, |filter, _| {
            assert!(!filter.contains("(!(memberOf=*))") && filter.contains("(!(member=*))"));
            true
        });
        assert!(!object.groups.partial && !object.members.partial);
    }

    #[test]
    fn never_clear_ambiguous_malformed_or_populated_links() {
        let (q, mut object) = sample();
        let never = |_: &str, _: &browse::Object| -> bool { panic!("relecture inattendue") };
        confirm_omitted(&q, &mut object, false, false, never);
        for revision in ["", "0", "12)(cn=*)", "-1"] {
            object.usn_changed = revision.into();
            confirm_omitted(&q, &mut object, true, true, never);
        }
        object.usn_changed = "12".into();
        object.guid = [2; 16];
        confirm_omitted(&q, &mut object, true, true, never);
        object.guid = [1; 16];
        object.dn.push('X');
        confirm_omitted(&q, &mut object, true, true, never);
        object.dn.pop();
        object.members.rows.push(q.base.clone());
        confirm_omitted(&q, &mut object, true, true, never);
        assert!(object.groups.partial && object.members.partial);
    }
}

pub(super) fn recover(
    request: &browse::Request,
    expected: &super::recovery::Expected,
    stop: &(dyn Fn() -> bool + Sync),
) -> Data {
    recovery::run(request, expected, stop)
}

pub(super) fn dispatch(
    action: &str,
    target: &str,
    proposal: Option<Proposed>,
    plan: Option<Plan>,
    account: Option<&Credential>,
    request: &Value,
) -> Result<Answer> {
    permitted(!matches!(action, "Laps" | "DirectoryCard"))?;
    // Les deux chemins peuvent déplacer un poste. Toujours prendre les
    // verrous dans le même ordre, y compris face aux versions précédentes.
    let _guard = if matches!(action, "Move" | "Rename") {
        Some(system::lock("Move")?)
    } else {
        None
    };
    let _rename_guard = if action == "Rename" {
        Some(system::lock("Rename")?)
    } else {
        None
    };
    let ad = Session::open()?;
    if let Some(plan) = plan {
        return ad.apply(plan, account);
    }
    if action == "Names" {
        if !active().lab0 {
            return Ok(Answer::Data(naming(ad.units()?, vec![])));
        }
        let names = ad.search(
            &active().parent,
            "(&(objectCategory=computer)(|(name=P990001*)(name=S990001*)(name=V990001*)))",
            &["name", "distinguishedName"],
            false,
            |e| Ok((e.get("name")?, e.dn()?)),
        )?;
        return Ok(Answer::Data(naming(ad.units()?, names)));
    }
    let machine = ad.machine(target)?;
    if action == "Laps" {
        if !active().lab0 {
            machine.check_read(target)?;
        }
        return ad.laps(target, &machine);
    }
    if action == "DirectoryCard" {
        machine.check_read(target)?;
        return ad.directory_card(target, &machine).map(Answer::Data);
    }
    machine.check(target, action == "FindName")?;
    let change = match action {
        "FindOU" => Change::Move(destination(
            &requested_site(target, request)?,
            ad.units()?,
            field(request, "siteDN"),
        )?),
        "FindName" => {
            let new = ad.propose(proposal.ok_or(RECALC)?)?;
            let units = if request["moveOnRename"] == true
                || (request["manual"] != true && !field(request, "siteDN").is_empty())
            {
                ad.units()?
            } else {
                Vec::new()
            };
            rename_change(target, &machine, new, request, units)?
        }
        _ => return Err(RECALC.into()),
    };
    Ok(Answer::Plan(Plan {
        target: target.into(),
        machine,
        change,
    }))
}
