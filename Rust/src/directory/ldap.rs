//! WinLDAP v3 signé et chiffré. Connexion unique par opération en contexte
//! Windows du technicien. Les bases, projections et filtres sont définis ici.
use super::*;
use std::ptr::{null, null_mut};
use windows::core::{HSTRING, PCWSTR, PWSTR};
use windows::Win32::Networking::Ldap::*;
use zeroize::Zeroize;
const INVALID: &str = "Réponse d’annuaire incomplète ou ambiguë.";
const NEGOTIATE: u32 = LDAP_AUTH_OTHERKIND as u32 | 0x0400; // LDAP_AUTH_NEGOTIATE, winldap.h
fn ok(code: u32) -> Result<()> {
    match code {
        0 => Ok(()),
        32 => Err("Objet ou unité d’organisation introuvable dans le domaine.".into()),
        49 => Err("Compte Windows refusé par l’annuaire.".into()),
        50 => Err("Active Directory a refusé cette opération au compte actif.".into()),
        68 => Err("Un objet existe déjà sous ce nom.".into()),
        81 | 85 | 91 => {
            Err("Contrôleur de domaine inaccessible. Vérifiez le réseau et le VPN.".into())
        }
        3 | 4 | 11 => {
            Err("Réponse Active Directory incomplète. Aucune modification effectuée.".into())
        }
        _ => Err(format!(
            "Échec de l’opération Active Directory (LDAP {code})."
        )),
    }
}
fn timeout() -> LDAP_TIMEVAL {
    LDAP_TIMEVAL {
        tv_sec: 15,
        tv_usec: 0,
    }
}
struct Session(*mut LDAP);
impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            ldap_unbind(self.0);
        }
    }
}
struct Pages(*mut LDAP, PLDAPSearch);
impl Drop for Pages {
    fn drop(&mut self) {
        unsafe {
            ldap_search_abandon_page(self.0, self.1);
        }
    }
}
struct Messages(*mut LDAPMessage);
impl Drop for Messages {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                ldap_msgfree(self.0);
            }
        }
    }
}
struct Values(*mut PWSTR);
impl Drop for Values {
    fn drop(&mut self) {
        unsafe {
            ldap_value_freeW(Some(self.0.cast()));
        }
    }
}
struct Binary(*mut *mut LDAP_BERVAL);
impl Drop for Binary {
    fn drop(&mut self) {
        unsafe {
            ldap_value_free_len(self.0);
        }
    }
}

struct Entry(*mut LDAP, *mut LDAPMessage);
impl Entry {
    fn text(&self, key: &str) -> Result<Option<Zeroizing<String>>> {
        unsafe {
            let values = ldap_get_valuesW(self.0, self.1, &HSTRING::from(key));
            if values.is_null() {
                return Ok(None);
            }
            let data = Values(values);
            if ldap_count_valuesW(Some(data.0.cast())) != 1 || (*values).is_null() {
                return Err(INVALID.into());
            }
            let first = *values;
            let size = first.len();
            if size > 65536 {
                return Err(INVALID.into());
            }
            let words = std::slice::from_raw_parts_mut(first.0, size);
            let result = String::from_utf16(words)
                .map(Zeroizing::new)
                .map_err(|_| INVALID);
            words.zeroize();
            result.map(Some).map_err(Into::into)
        }
    }
    fn get(&self, key: &str) -> Result<String> {
        Ok(self.text(key)?.map(|s| s.to_string()).unwrap_or_default())
    }
    fn bytes(&self, key: &str) -> Result<Option<Zeroizing<Vec<u8>>>> {
        unsafe {
            let values = ldap_get_values_lenW(self.0, self.1, &HSTRING::from(key));
            if values.is_null() {
                return Ok(None);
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
        self.relations("memberOf")
    }
    // Une seule tranche de memberOf ou member. L’AD peut suffixer la projection
    // retournée par 0-* (dernière tranche) ou par 0-499 (suite possible).
    // Une valeur absente peut aussi provenir des droits de lecture du compte.
    fn relations(&self, attr: &str) -> card::Groups {
        let last = format!("{attr};range=0-*");
        let page = format!("{attr};range=0-499");
        let mut groups = card::Groups::default();
        for (attr, more) in [(last.as_str(), false), (page.as_str(), true), (attr, false)] {
            unsafe {
                let ptr = ldap_get_valuesW(self.0, self.1, &HSTRING::from(attr));
                if ptr.is_null() {
                    continue;
                }
                let values = Values(ptr);
                let count = ldap_count_valuesW(Some(values.0.cast())) as usize;
                if count == 0 {
                    continue;
                }
                groups.partial = more || count > card::GROUP_LIMIT;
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
                return groups;
            }
        }
        groups.partial = true;
        groups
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
        unsafe {
            let ld = ldap_initW(&HSTRING::from(active().domain.as_str()), LDAP_PORT);
            if ld.is_null() {
                return Err("Service LDAP Windows indisponible.".into());
            }
            let session = Self(ld);
            let version = LDAP_VERSION3;
            ok(ldap_set_optionW(
                ld,
                LDAP_OPT_PROTOCOL_VERSION as i32,
                (&version as *const u32).cast(),
            ))?;
            ok(ldap_set_optionW(ld, LDAP_OPT_REFERRALS as i32, null()))?;
            ok(ldap_set_optionW(ld, LDAP_OPT_AUTO_RECONNECT as i32, null()))?;
            for opt in [LDAP_OPT_SIGN, LDAP_OPT_ENCRYPT] {
                ok(ldap_set_optionW(ld, opt as i32, 1usize as *const _))?;
            }
            ok(ldap_connect(ld, &mut timeout()))?;
            ok(ldap_bind_sW(ld, PCWSTR::null(), PCWSTR::null(), NEGOTIATE))?;
            for opt in [LDAP_OPT_SIGN, LDAP_OPT_ENCRYPT] {
                let mut enabled = 0u32;
                ok(ldap_get_optionW(
                    ld,
                    opt as i32,
                    (&mut enabled as *mut u32).cast(),
                ))?;
                if enabled == 0 {
                    return Err(
                        "L’annuaire n’a pas confirmé le chiffrement et la signature de la session."
                            .into(),
                    );
                }
            }
            Ok(session)
        }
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
        self.visit(base, filter, keys, scope, &|| false, |entry| {
            rows.push(process(entry)?);
            Ok(true)
        })?;
        Ok(rows)
    }
    fn visit(
        &self,
        base: &str,
        filter: &str,
        keys: &[&str],
        scope: u32,
        stop: &dyn Fn() -> bool,
        mut process: impl FnMut(&Entry) -> Result<bool>,
    ) -> Result<()> {
        let only_base = scope == LDAP_SCOPE_BASE;
        let dn = HSTRING::from(base);
        let expr = HSTRING::from(filter);
        let attributes: Vec<_> = keys.iter().copied().map(HSTRING::from).collect();
        let pointers: Vec<_> = attributes
            .iter()
            .map(|s| s.as_ptr())
            .chain([null()])
            .collect();
        let mut empty_pages = 0;
        unsafe {
            let pages = if only_base {
                None
            } else {
                let handle = ldap_search_init_pageW(
                    self.0,
                    &dn,
                    scope,
                    &expr,
                    pointers.as_ptr(),
                    0,
                    null_mut(),
                    null_mut(),
                    15,
                    0,
                    null_mut(),
                );
                if handle.0 == 0 {
                    return Err("Recherche paginée Active Directory indisponible.".into());
                }
                Some(Pages(self.0, handle))
            };
            loop {
                if stop() {
                    return Err(browse::CANCELLED.into());
                }
                let mut results = Messages(null_mut());
                let code = if let Some(page) = &pages {
                    let mut count = 0u32;
                    ldap_get_next_page_s(
                        self.0,
                        page.1,
                        &mut timeout(),
                        500,
                        &mut count,
                        &mut results.0,
                    )
                } else {
                    ldap_search_ext_sW(
                        self.0,
                        &dn,
                        LDAP_SCOPE_BASE,
                        &expr,
                        pointers.as_ptr(),
                        0,
                        None,
                        None,
                        &mut timeout(),
                        1,
                        &mut results.0,
                    )
                };
                if code != LDAP_NO_RESULTS_RETURNED.0 as u32 {
                    ok(code)?;
                }
                if results.0.is_null() {
                    if code == LDAP_NO_RESULTS_RETURNED.0 as u32 {
                        break;
                    }
                    return Err(INVALID.into());
                }
                let mut ptr = ldap_first_entry(self.0, results.0);
                // Une page vide peut être intermédiaire. Ne pas prendre une
                // absence temporaire de résultats pour une fin de lecture.
                if ptr.is_null() {
                    empty_pages += 1;
                } else {
                    empty_pages = 0;
                }
                while !ptr.is_null() {
                    if stop() {
                        return Err(browse::CANCELLED.into());
                    }
                    if !process(&Entry(self.0, ptr))? {
                        return Ok(());
                    }
                    ptr = ldap_next_entry(self.0, ptr);
                }
                if only_base || code == LDAP_NO_RESULTS_RETURNED.0 as u32 {
                    break;
                }
                if empty_pages >= 3 {
                    return Err(
                        "Lecture de l’annuaire incomplète. Précisez l’unité ou la recherche."
                            .into(),
                    );
                }
            }
        }
        Ok(())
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
    fn laps(&self, target: &str, machine: &Machine) -> Result<laps::Record> {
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
                laps::read(encrypted, plain, &e.get("msLAPS-PasswordExpirationTime")?)
            },
        )?;
        if rows.len() != 1 {
            return Err(NO_LAPS.into());
        }
        rows.pop().ok_or_else(|| NO_LAPS.into())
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
        unsafe {
            ok(ldap_rename_ext_sW(
                self.0,
                &HSTRING::from(&current.dn),
                &HSTRING::from(rdn),
                &HSTRING::from(&ou.dn),
                1,
                null_mut(),
                null_mut(),
            ))?;
        }
        let done = self.machine(target).map_err(|_| {
            "Déplacement demandé. Vérifiez le résultat dans l’annuaire avant de réessayer."
        })?;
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
                self.move_to(&plan.target, &plan.machine, ou)?;
                Ok(Answer::Data(
                    json!({"message":"Poste déplacé dans l’unité prévue.","Moved":true,"TargetDN":ou.dn}),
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
/// Consultation uniquement. La base et le type proviennent du protocole
/// fermé de `browse`. Les relations ne sont chargées que pour une fiche.
pub(super) fn browse(request: &browse::Request, stop: &(dyn Fn() -> bool + Sync)) -> Data {
    let session = Session::open()?;
    let mut rows = browse::Rows::new(request);
    let branch = request.kind == browse::Kind::Branch;
    let detail = request.id.is_some();
    let members = detail && request.kind == browse::Kind::Group;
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
            stop,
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
        ]);
    }
    if detail {
        keys.extend([
            "whenChanged",
            "operatingSystem",
            "department",
            "physicalDeliveryOfficeName",
            "memberOf;range=0-499",
        ]);
    }
    if members {
        keys.push("member;range=0-499");
    }
    session.visit(
        &request.base,
        &request.filter(),
        &keys,
        scope,
        stop,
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
            }
            if detail {
                object.changed = entry.get("whenChanged")?;
                object.os = entry.get("operatingSystem")?;
                object.department = entry.get("department")?;
                object.office = entry.get("physicalDeliveryOfficeName")?;
                object.groups = entry.card_groups();
            }
            if members {
                object.members = entry.relations("member");
            }
            rows.push(object)
        },
    )?;
    if stop() {
        return Err(browse::CANCELLED.into());
    }
    rows.finish()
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
        return Ok(Answer::Laps(ad.laps(target, &machine)?));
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
