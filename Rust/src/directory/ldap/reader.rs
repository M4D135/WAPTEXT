//! Connexion WinLDAP et lecture paginée communes à la console et au préparateur.
//! Le demandeur valide le domaine Windows et les bases avant toute connexion.
use super::api::*;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, String>;
pub(super) const INVALID: &str = "Réponse d’annuaire incomplète ou ambiguë.";
const NEGOTIATE: u32 = LDAP_AUTH_OTHERKIND as u32 | 0x0400; // LDAP_AUTH_NEGOTIATE, winldap.h
pub(super) fn ok(code: u32) -> Result<()> {
    match code {
        0 => Ok(()),
        32 => Err("Objet ou unité d’organisation introuvable dans le domaine.".into()),
        49 => Err("Compte Windows refusé par l’annuaire.".into()),
        50 => Err("Active Directory a refusé cette opération au compte actif.".into()),
        68 => Err("Un objet existe déjà sous ce nom.".into()),
        81 | 85 | 91 => {
            Err("Contrôleur de domaine inaccessible. Vérifiez le réseau et le VPN.".into())
        }
        3 | 4 | 11 => Err("Réponse Active Directory incomplète.".into()),
        _ => Err(format!(
            "Échec de l’opération Active Directory (LDAP {code})."
        )),
    }
}
#[allow(dead_code)]
pub(super) fn show_deleted() -> LDAPControlW {
    LDAPControlW {
        ldctl_oid: PWSTR(w!("1.2.840.113556.1.4.417").0.cast_mut()),
        ldctl_iscritical: true,
        ldctl_value: LDAP_BERVAL { bv_len: 0, bv_val: PSTR(null_mut()) },
    }
}
fn timeout() -> LDAP_TIMEVAL {
    LDAP_TIMEVAL {
        tv_sec: 15,
        tv_usec: 0,
    }
}
pub(super) struct Session(pub(super) *mut LDAP);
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
pub(super) struct Values(pub(super) *mut PWSTR);
impl Drop for Values {
    fn drop(&mut self) {
        unsafe {
            ldap_value_freeW(Some(self.0.cast()));
        }
    }
}
pub(super) struct Entry(pub(super) *mut LDAP, pub(super) *mut LDAPMessage);
impl Entry {
    // WinLDAP renvoie aussi NULL quand la lecture échoue. Ne jamais
    // confondre l’erreur avec un attribut facultatif absent.
    pub(super) fn missing<T>(&self) -> Result<Option<T>> {
        let mut status = u32::MAX;
        unsafe {
            ok(ldap_get_optionW(
                self.0,
                LDAP_OPT_ERROR_NUMBER as i32,
                (&mut status as *mut u32).cast(),
            ))?;
        }
        match status {
            0 | 16 => Ok(None), // LDAP_SUCCESS, LDAP_NO_SUCH_ATTRIBUTE
            _ => Err(INVALID.into()),
        }
    }

    pub(super) fn with_text<T>(
        &self,
        key: &str,
        read: impl FnOnce(&mut [u16]) -> Result<T>,
    ) -> Result<Option<T>> {
        unsafe {
            let values = ldap_get_valuesW(self.0, self.1, &HSTRING::from(key));
            if values.is_null() {
                return self.missing();
            }
            let data = Values(values);
            let count = ldap_count_valuesW(Some(data.0.cast()));
            if count == 0 && (*values).is_null() {
                return Ok(None);
            }
            if count != 1 || (*values).is_null() {
                return Err(INVALID.into());
            }
            let first = *values;
            let size = first.len();
            if size > 65536 {
                return Err(INVALID.into());
            }
            let words = std::slice::from_raw_parts_mut(first.0, size);
            read(words).map(Some)
        }
    }
}

impl Session {
    pub(super) fn connect(domain: &str) -> Result<Self> {
        unsafe {
            let ld = ldap_initW(&HSTRING::from(domain), LDAP_PORT);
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
    pub(super) fn visit(
        &self,
        base: &str,
        filter: &str,
        keys: &[&str],
        scope: u32,
        check: &dyn Fn() -> Result<()>,
        process: impl FnMut(&Entry) -> Result<bool>,
    ) -> Result<()> {
        self.visit_with(null_mut(), base, filter, keys, scope, check, process)
    }
    #[allow(dead_code)] // Le préparateur partage ce fichier et ne lit pas la corbeille.
    /// Même lecture, objets supprimés compris. Le contrôle est critique : un serveur
    /// qui ne le connaît pas refuse au lieu de répondre à côté.
    pub(super) fn visit_deleted(
        &self,
        base: &str,
        filter: &str,
        keys: &[&str],
        scope: u32,
        check: &dyn Fn() -> Result<()>,
        process: impl FnMut(&Entry) -> Result<bool>,
    ) -> Result<()> {
        let mut control = show_deleted();
        let mut controls = [&mut control as *mut _, null_mut()];
        self.visit_with(controls.as_mut_ptr(), base, filter, keys, scope, check, process)
    }
    #[allow(clippy::too_many_arguments)]
    fn visit_with(
        &self,
        controls: *mut *mut LDAPControlW,
        base: &str,
        filter: &str,
        keys: &[&str],
        scope: u32,
        check: &dyn Fn() -> Result<()>,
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
                    controls,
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
                check()?;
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
                        (!controls.is_null()).then_some(controls.cast_const().cast()),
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
                    check()?;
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
}

/// Les racines proviennent de la configuration déjà contrôlée côté natif.
/// Une seule connexion Windows pour le lot. Renvoyer les noms des enfants
/// directs dans l’ordre des racines, sans chemin ni résultat partiel.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn children(domain: &str, roots: &[String]) -> Result<Vec<Vec<String>>> {
    if roots.is_empty() {
        return Ok(Vec::new());
    }
    if domain.trim().is_empty()
        || domain.chars().any(char::is_control)
        || roots
            .iter()
            .any(|r| r.trim().is_empty() || r.len() > 4096 || r.chars().any(char::is_control))
    {
        return Err("Domaine ou unité de lecture invalide.".into());
    }
    // Budget global vérifié entre les appels WinLDAP et pendant la pagination.
    let start = Instant::now();
    let check = || -> Result<()> {
        if start.elapsed() >= Duration::from_secs(30) {
            Err("Délai de lecture des unités dépassé. Relancez la consultation.".into())
        } else {
            Ok(())
        }
    };
    let session = Session::connect(domain)?;
    let mut groups = Vec::with_capacity(roots.len());
    let mut count = 0;
    for root in roots {
        check()?;
        let mut names = Vec::new();
        session.visit(
            root,
            "(objectClass=organizationalUnit)",
            &["name"],
            LDAP_SCOPE_ONELEVEL,
            &check,
            |entry| {
                if count >= 4096 {
                    return Err("Plus de 4 096 unités. Limitez les branches à consulter.".into());
                }
                let name = entry
                    .with_text("name", |words| {
                        String::from_utf16(words).map_err(|_| INVALID.to_owned())
                    })?
                    .ok_or(INVALID)?;
                if name.trim().is_empty() || name.len() > 512 || name.chars().any(char::is_control)
                {
                    return Err(INVALID.into());
                }
                names.push(name);
                count += 1;
                Ok(true)
            },
        )?;
        check()?;
        groups.push(names);
    }
    Ok(groups)
}
