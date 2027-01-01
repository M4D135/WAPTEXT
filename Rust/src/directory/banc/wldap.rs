//! Façade WinLDAP. Mêmes noms, mêmes signatures et mêmes règles de propriété
//! mémoire que la bibliothèque de Windows : toute valeur rendue doit être
//! libérée une fois, par la bonne fonction. Un oubli fait échouer l’essai.
#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, dead_code)]
use super::annuaire::{self, Demande, Modification, Portee};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::ptr::null_mut;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct HSTRING(Vec<u16>);
impl HSTRING {
    pub(crate) fn as_ptr(&self) -> *const u16 {
        self.0.as_ptr()
    }
}
impl From<&str> for HSTRING {
    fn from(text: &str) -> Self {
        Self(text.encode_utf16().chain([0]).collect())
    }
}
impl From<&String> for HSTRING {
    fn from(text: &String) -> Self {
        Self::from(text.as_str())
    }
}
impl From<String> for HSTRING {
    fn from(text: String) -> Self {
        Self::from(text.as_str())
    }
}

#[repr(transparent)]
#[derive(Clone, Copy)]
pub(crate) struct PCWSTR(pub(crate) *const u16);
impl PCWSTR {
    pub(crate) const fn null() -> Self {
        Self(std::ptr::null())
    }
    pub(crate) const fn as_ptr(&self) -> *const u16 {
        self.0
    }
}
#[repr(transparent)]
#[derive(Clone, Copy)]
pub(crate) struct PWSTR(pub(crate) *mut u16);
impl PWSTR {
    pub(crate) const fn null() -> Self {
        Self(null_mut())
    }
    pub(crate) fn is_null(&self) -> bool {
        self.0.is_null()
    }
    pub(crate) unsafe fn len(&self) -> usize {
        longueur(self.0)
    }
    pub(crate) unsafe fn to_string(self) -> Result<String, std::string::FromUtf16Error> {
        String::from_utf16(std::slice::from_raw_parts(self.0, longueur(self.0)))
    }
}
#[repr(transparent)]
#[derive(Clone, Copy)]
pub(crate) struct PSTR(pub(crate) *mut u8);
impl PSTR {
    pub(crate) fn is_null(&self) -> bool {
        self.0.is_null()
    }
}

unsafe fn longueur(mut text: *const u16) -> usize {
    let mut n = 0;
    while *text != 0 {
        text = text.add(1);
        n += 1;
    }
    n
}
unsafe fn lire(text: *const u16) -> Option<String> {
    (!text.is_null())
        .then(|| String::from_utf16(std::slice::from_raw_parts(text, longueur(text))).ok())
        .flatten()
}

/// Texte accepté par les fonctions de Windows : une chaîne ou un pointeur.
pub(crate) trait Chaine {
    unsafe fn texte(&self) -> Option<String>;
}
impl Chaine for &HSTRING {
    unsafe fn texte(&self) -> Option<String> {
        lire(self.as_ptr())
    }
}
impl Chaine for PCWSTR {
    unsafe fn texte(&self) -> Option<String> {
        lire(self.0)
    }
}

pub(crate) const fn taille(text: &str) -> usize {
    let raw = text.as_bytes();
    let mut i = 0;
    while i < raw.len() {
        assert!(raw[i] < 128);
        i += 1;
    }
    i + 1
}
pub(crate) const fn large<const N: usize>(text: &str) -> [u16; N] {
    let raw = text.as_bytes();
    let mut out = [0u16; N];
    let mut i = 0;
    while i < raw.len() {
        out[i] = raw[i] as u16;
        i += 1;
    }
    out
}
macro_rules! w {
    ($text:literal) => {{
        const TEXTE: &[u16; $crate::directory::banc::wldap::taille($text)] =
            &$crate::directory::banc::wldap::large($text);
        $crate::directory::banc::wldap::PCWSTR(TEXTE.as_ptr())
    }};
}
pub(crate) use w;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct LDAP_RETCODE(pub(crate) i32);
pub(crate) const LDAP_COMPARE_FALSE: LDAP_RETCODE = LDAP_RETCODE(5);
pub(crate) const LDAP_COMPARE_TRUE: LDAP_RETCODE = LDAP_RETCODE(6);
pub(crate) const LDAP_NO_SUCH_ATTRIBUTE: LDAP_RETCODE = LDAP_RETCODE(16);
pub(crate) const LDAP_NO_RESULTS_RETURNED: LDAP_RETCODE = LDAP_RETCODE(94);
pub(crate) const LDAP_AUTH_OTHERKIND: i32 = 134;
pub(crate) const LDAP_PORT: u32 = 389;
pub(crate) const LDAP_VERSION3: u32 = 3;
pub(crate) const LDAP_SCOPE_BASE: u32 = 0;
pub(crate) const LDAP_SCOPE_ONELEVEL: u32 = 1;
pub(crate) const LDAP_SCOPE_SUBTREE: u32 = 2;
pub(crate) const LDAP_MOD_ADD: u32 = 0;
pub(crate) const LDAP_MOD_DELETE: u32 = 1;
pub(crate) const LDAP_MOD_REPLACE: u32 = 2;
pub(crate) const LDAP_MOD_BVALUES: u32 = 128;
pub(crate) const LDAP_OPT_REFERRALS: u32 = 8;
pub(crate) const LDAP_OPT_PROTOCOL_VERSION: u32 = 17;
pub(crate) const LDAP_OPT_ERROR_NUMBER: u32 = 49;
pub(crate) const LDAP_OPT_AUTO_RECONNECT: u32 = 145;
pub(crate) const LDAP_OPT_SIGN: u32 = 149;
pub(crate) const LDAP_OPT_ENCRYPT: u32 = 150;
pub(crate) const LDAP_SERVER_SD_FLAGS_OID_W: PCWSTR = w!("1.2.840.113556.1.4.801");

#[derive(Clone, Copy, Default)]
pub(crate) struct LDAP_TIMEVAL {
    pub(crate) tv_sec: i32,
    pub(crate) tv_usec: i32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct LDAP_BERVAL {
    pub(crate) bv_len: u32,
    pub(crate) bv_val: PSTR,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct LDAPControlW {
    pub(crate) ldctl_oid: PWSTR,
    pub(crate) ldctl_value: LDAP_BERVAL,
    pub(crate) ldctl_iscritical: bool,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) union LDAPModW_0 {
    pub(crate) modv_strvals: *mut PWSTR,
    pub(crate) modv_bvals: *mut *mut LDAP_BERVAL,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct LDAPModW {
    pub(crate) mod_op: u32,
    pub(crate) mod_type: PWSTR,
    pub(crate) mod_vals: LDAPModW_0,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct PLDAPSearch(pub(crate) isize);
pub(crate) struct LDAPSortKeyW;

/// Connexion ouverte. Elle garde l’identité présente au moment du bind.
pub(crate) struct LDAP {
    hote: String,
    version: u32,
    signe: bool,
    chiffre: bool,
    jointe: bool,
    operateur: Option<String>,
    erreur: u32,
}
pub(crate) struct LDAPMessage {
    enfants: Vec<Box<LDAPMessage>>,
    suivant: *mut LDAPMessage,
    valeurs: Vec<(String, Vec<Vec<u8>>)>,
}
struct Recherche {
    lignes: Vec<annuaire::Ligne>,
    code: u32,
    rang: usize,
}

enum Memoire {
    Textes(Vec<Vec<u16>>, Vec<PWSTR>),
    Octets(Vec<Vec<u8>>, Vec<LDAP_BERVAL>, Vec<*mut LDAP_BERVAL>),
}
#[derive(Default)]
struct Registre {
    valeurs: BTreeMap<usize, Memoire>,
    ouverts: BTreeMap<usize, &'static str>,
}
thread_local! { static REGISTRE: RefCell<Registre> = Default::default(); }

fn retenir(ptr: usize, genre: &'static str) {
    REGISTRE.with_borrow_mut(|r| assert!(r.ouverts.insert(ptr, genre).is_none()));
}
fn rendre(ptr: usize, genre: &'static str) {
    REGISTRE.with_borrow_mut(|r| {
        assert_eq!(r.ouverts.remove(&ptr), Some(genre), "libération incorrecte")
    });
}
/// Tout ce que le code natif a reçu doit avoir été rendu.
pub(crate) fn fuites() -> usize {
    REGISTRE.with_borrow(|r| r.valeurs.len() + r.ouverts.len())
}

pub(crate) unsafe fn ldap_initW(host: impl Chaine, port: u32) -> *mut LDAP {
    let hote = host.texte().unwrap_or_default();
    if port != LDAP_PORT || !annuaire::present() {
        return null_mut();
    }
    let ld = Box::into_raw(Box::new(LDAP {
        hote,
        version: 2,
        signe: false,
        chiffre: false,
        jointe: false,
        operateur: None,
        erreur: 0,
    }));
    retenir(ld as usize, "connexion");
    ld
}
pub(crate) unsafe fn ldap_unbind(ld: *mut LDAP) -> u32 {
    rendre(ld as usize, "connexion");
    drop(Box::from_raw(ld));
    0
}
pub(crate) unsafe fn ldap_set_optionW(ld: *mut LDAP, option: i32, value: *const c_void) -> u32 {
    match option as u32 {
        LDAP_OPT_PROTOCOL_VERSION => (*ld).version = *value.cast::<u32>(),
        // Ces options portent leur valeur dans le pointeur lui-même.
        LDAP_OPT_SIGN => (*ld).signe = !value.is_null(),
        LDAP_OPT_ENCRYPT => (*ld).chiffre = !value.is_null(),
        LDAP_OPT_REFERRALS | LDAP_OPT_AUTO_RECONNECT => assert!(value.is_null()),
        _ => return 89,
    }
    0
}
pub(crate) unsafe fn ldap_get_optionW(ld: *mut LDAP, option: i32, value: *mut c_void) -> u32 {
    let clair = annuaire::avec(|a| a.canal_clair);
    *value.cast::<u32>() = match option as u32 {
        LDAP_OPT_ERROR_NUMBER => (*ld).erreur,
        LDAP_OPT_SIGN => u32::from((*ld).signe && !clair),
        LDAP_OPT_ENCRYPT => u32::from((*ld).chiffre && !clair),
        _ => return 89,
    };
    0
}
pub(crate) unsafe fn ldap_connect(ld: *mut LDAP, timeout: *mut LDAP_TIMEVAL) -> u32 {
    assert!((1..=30).contains(&(*timeout).tv_sec));
    (*ld).jointe = annuaire::avec(|a| a.joignable(&(*ld).hote));
    if (*ld).jointe {
        0
    } else {
        81
    }
}
pub(crate) unsafe fn ldap_bind_sW(
    ld: *mut LDAP,
    dn: impl Chaine,
    credential: impl Chaine,
    method: u32,
) -> u32 {
    // Contexte Windows courant, jamais une identité transmise en clair.
    assert!(dn.texte().is_none() && credential.texte().is_none());
    assert_eq!(method, LDAP_AUTH_OTHERKIND as u32 | 0x0400);
    if !(*ld).jointe {
        return 81;
    }
    if (*ld).version != LDAP_VERSION3 || !(*ld).signe || !(*ld).chiffre {
        return 8;
    }
    (*ld).operateur = annuaire::avec(|a| a.identite());
    if (*ld).operateur.is_some() {
        0
    } else {
        49
    }
}

unsafe fn clefs(attributes: *const *const u16) -> Vec<String> {
    let mut out = Vec::new();
    let mut at = attributes;
    while !(*at).is_null() {
        out.push(lire(*at).expect("nom d’attribut"));
        at = at.add(1);
    }
    out
}
unsafe fn chercher(
    ld: *mut LDAP,
    base: impl Chaine,
    scope: u32,
    filter: impl Chaine,
    attributes: *const *const u16,
    descripteur: u8,
    supprimes: bool,
) -> (Vec<annuaire::Ligne>, u32) {
    let Some(operateur) = (*ld).operateur.clone() else {
        return (vec![], 1);
    };
    let demande = Demande {
        hote: &(*ld).hote,
        operateur: &operateur,
        base: &base.texte().unwrap_or_default(),
        portee: match scope {
            LDAP_SCOPE_BASE => Portee::Base,
            LDAP_SCOPE_ONELEVEL => Portee::Enfants,
            LDAP_SCOPE_SUBTREE => Portee::Branche,
            _ => return (vec![], 2),
        },
        filtre: &filter.texte().unwrap_or_default(),
        clefs: &clefs(attributes),
        descripteur,
        supprimes,
    };
    match annuaire::avec(|a| a.chercher(&demande)) {
        Ok(rows) => (rows, 0),
        Err(code) => (vec![], code),
    }
}
/// Vrai si l’unique contrôle joint, critique, demande les objets supprimés.
unsafe fn montre_supprimes(list: *const *const LDAPControlW) -> bool {
    if list.is_null() {
        return false;
    }
    let control = &**list;
    assert!((*list.add(1)).is_null() && control.ldctl_iscritical);
    lire(control.ldctl_oid.0).as_deref() == Some("1.2.840.113556.1.4.417") && control.ldctl_value.bv_len == 0
}
unsafe fn message(rows: Vec<annuaire::Ligne>) -> *mut LDAPMessage {
    let mut enfants: Vec<Box<LDAPMessage>> = rows
        .into_iter()
        .map(|valeurs| {
            Box::new(LDAPMessage {
                enfants: vec![],
                suivant: null_mut(),
                valeurs,
            })
        })
        .collect();
    for i in 1..enfants.len() {
        let next: *mut LDAPMessage = &mut *enfants[i];
        enfants[i - 1].suivant = next;
    }
    let head = Box::into_raw(Box::new(LDAPMessage {
        enfants,
        suivant: null_mut(),
        valeurs: vec![],
    }));
    retenir(head as usize, "résultat");
    head
}

#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn ldap_search_init_pageW(
    ld: *mut LDAP,
    base: impl Chaine,
    scope: u32,
    filter: impl Chaine,
    attributes: *const *const u16,
    only: u32,
    server: *mut *mut LDAPControlW,
    client: *mut *mut LDAPControlW,
    _seconds: u32,
    limit: u32,
    sort: *mut *mut LDAPSortKeyW,
) -> PLDAPSearch {
    assert!(only == 0 && client.is_null() && limit == 0 && sort.is_null());
    let supprimes = montre_supprimes(server.cast_const().cast());
    assert!(supprimes || server.is_null());
    let (lignes, code) = chercher(ld, base, scope, filter, attributes, 0, supprimes);
    let page = Box::into_raw(Box::new(Recherche {
        lignes,
        code,
        rang: 0,
    }));
    retenir(page as usize, "recherche");
    PLDAPSearch(page as isize)
}
pub(crate) unsafe fn ldap_get_next_page_s(
    _ld: *mut LDAP,
    search: PLDAPSearch,
    timeout: *mut LDAP_TIMEVAL,
    size: u32,
    count: *mut u32,
    results: *mut *mut LDAPMessage,
) -> u32 {
    assert!((*timeout).tv_sec > 0 && size > 0);
    let page = &mut *(search.0 as *mut Recherche);
    *count = 0;
    *results = null_mut();
    if page.code != 0 {
        return page.code;
    }
    if page.rang > page.lignes.len() {
        return LDAP_NO_RESULTS_RETURNED.0 as u32;
    }
    let end = page.lignes.len().min(page.rang + size as usize);
    let rows = page.lignes[page.rang..end].to_vec();
    // Une dernière page vide est rendue avant la fin, comme sur un serveur.
    page.rang = if end == page.lignes.len() { end + 1 } else { end };
    *results = message(rows);
    0
}
pub(crate) unsafe fn ldap_search_abandon_page(_ld: *mut LDAP, search: PLDAPSearch) -> u32 {
    rendre(search.0 as usize, "recherche");
    drop(Box::from_raw(search.0 as *mut Recherche));
    0
}
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn ldap_search_ext_sW(
    ld: *mut LDAP,
    base: impl Chaine,
    scope: u32,
    filter: impl Chaine,
    attributes: *const *const u16,
    only: u32,
    server: Option<*const *const LDAPControlW>,
    client: Option<*const *const LDAPControlW>,
    timeout: *mut LDAP_TIMEVAL,
    limit: u32,
    results: *mut *mut LDAPMessage,
) -> u32 {
    assert!(only == 0 && client.is_none() && (*timeout).tv_sec > 0);
    let mut descripteur = 0;
    let supprimes = server.is_some_and(|list| montre_supprimes(list));
    if let Some(list) = server.filter(|_| !supprimes) {
        let control = &**list;
        assert!((*list.add(1)).is_null() && control.ldctl_iscritical);
        assert_eq!(
            lire(control.ldctl_oid.0).as_deref(),
            Some("1.2.840.113556.1.4.801")
        );
        let ber = std::slice::from_raw_parts(
            control.ldctl_value.bv_val.0,
            control.ldctl_value.bv_len as usize,
        );
        assert_eq!(ber[..4], [0x30, 3, 2, 1]);
        descripteur = ber[4];
        assert_eq!(descripteur & 8, 0, "la SACL n’est jamais demandée");
    }
    let (mut rows, mut code) = chercher(ld, base, scope, filter, attributes, descripteur, supprimes);
    if limit > 0 && rows.len() > limit as usize {
        rows.truncate(limit as usize);
        code = 4;
    }
    // Un accusé d’erreur est aussi un message, à libérer comme les autres.
    *results = message(rows);
    code
}
pub(crate) unsafe fn ldap_first_entry(_ld: *mut LDAP, results: *mut LDAPMessage) -> *mut LDAPMessage {
    match (*results).enfants.first_mut() {
        Some(entry) => &mut **entry,
        None => null_mut(),
    }
}
pub(crate) unsafe fn ldap_next_entry(_ld: *mut LDAP, entry: *mut LDAPMessage) -> *mut LDAPMessage {
    (*entry).suivant
}
pub(crate) unsafe fn ldap_count_entries(_ld: *mut LDAP, results: *mut LDAPMessage) -> u32 {
    (*results).enfants.len() as u32
}
pub(crate) unsafe fn ldap_msgfree(results: *mut LDAPMessage) -> u32 {
    rendre(results as usize, "résultat");
    drop(Box::from_raw(results));
    0
}

unsafe fn valeurs(ld: *mut LDAP, entry: *mut LDAPMessage, key: impl Chaine) -> Option<Vec<Vec<u8>>> {
    let key = key.texte().expect("nom d’attribut");
    let found = (*entry)
        .valeurs
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(&key))
        .map(|(_, values)| values.clone());
    (*ld).erreur = if found.is_some() { 0 } else { 16 };
    found
}
pub(crate) unsafe fn ldap_get_valuesW(
    ld: *mut LDAP,
    entry: *mut LDAPMessage,
    key: impl Chaine,
) -> *mut PWSTR {
    let Some(rows) = valeurs(ld, entry, key) else {
        return null_mut();
    };
    let mut texts: Vec<Vec<u16>> = rows
        .iter()
        .map(|raw| {
            String::from_utf8_lossy(raw)
                .encode_utf16()
                .chain([0])
                .collect()
        })
        .collect();
    let mut pointers: Vec<PWSTR> = texts
        .iter_mut()
        .map(|t| PWSTR(t.as_mut_ptr()))
        .chain([PWSTR::null()])
        .collect();
    let ptr = pointers.as_mut_ptr();
    REGISTRE.with_borrow_mut(|r| {
        r.valeurs
            .insert(ptr as usize, Memoire::Textes(texts, pointers))
    });
    ptr
}
pub(crate) unsafe fn ldap_count_valuesW(values: Option<*const PCWSTR>) -> u32 {
    let mut n = 0;
    let mut at = values.expect("valeurs");
    while !(*at).0.is_null() {
        at = at.add(1);
        n += 1;
    }
    n
}
pub(crate) unsafe fn ldap_value_freeW(values: Option<*const PCWSTR>) -> u32 {
    let ptr = values.expect("valeurs") as usize;
    REGISTRE.with_borrow_mut(|r| {
        assert!(
            matches!(r.valeurs.remove(&ptr), Some(Memoire::Textes(..))),
            "valeurs texte déjà libérées ou d’un autre type"
        )
    });
    0
}
pub(crate) unsafe fn ldap_get_values_lenW(
    ld: *mut LDAP,
    entry: *mut LDAPMessage,
    key: impl Chaine,
) -> *mut *mut LDAP_BERVAL {
    let Some(mut rows) = valeurs(ld, entry, key) else {
        return null_mut();
    };
    let mut items: Vec<LDAP_BERVAL> = rows
        .iter_mut()
        .map(|raw| LDAP_BERVAL {
            bv_len: raw.len() as u32,
            bv_val: PSTR(raw.as_mut_ptr()),
        })
        .collect();
    let mut pointers: Vec<*mut LDAP_BERVAL> = items
        .iter_mut()
        .map(|item| item as *mut _)
        .chain([null_mut()])
        .collect();
    let ptr = pointers.as_mut_ptr();
    REGISTRE.with_borrow_mut(|r| {
        r.valeurs
            .insert(ptr as usize, Memoire::Octets(rows, items, pointers))
    });
    ptr
}
pub(crate) unsafe fn ldap_count_values_len(values: *mut *mut LDAP_BERVAL) -> u32 {
    let mut n = 0;
    while !(*values.add(n)).is_null() {
        n += 1;
    }
    n as u32
}
pub(crate) unsafe fn ldap_value_free_len(values: *mut *mut LDAP_BERVAL) -> u32 {
    REGISTRE.with_borrow_mut(|r| {
        assert!(
            matches!(
                r.valeurs.remove(&(values as usize)),
                Some(Memoire::Octets(..))
            ),
            "valeurs binaires déjà libérées ou d’un autre type"
        )
    });
    0
}

pub(crate) unsafe fn ldap_compare_sW(
    ld: *mut LDAP,
    dn: impl Chaine,
    attribute: impl Chaine,
    value: impl Chaine,
) -> u32 {
    let operateur = (*ld).operateur.clone().expect("session liée");
    annuaire::avec(|a| {
        a.comparer(
            &operateur,
            &dn.texte().unwrap_or_default(),
            &attribute.texte().unwrap_or_default(),
            &value.texte().unwrap_or_default(),
        )
    })
}

unsafe fn modifications(list: *mut *mut LDAPModW, ajout: bool) -> Vec<Modification> {
    let mut out = Vec::new();
    let mut at = list;
    while !(*at).is_null() {
        let item = &**at;
        let binaire = item.mod_op & LDAP_MOD_BVALUES != 0;
        let operation = item.mod_op & !LDAP_MOD_BVALUES;
        assert!(!ajout || operation == LDAP_MOD_ADD);
        let mut valeurs = Vec::new();
        if binaire {
            let mut v = item.mod_vals.modv_bvals;
            while !v.is_null() && !(*v).is_null() {
                let raw = &**v;
                valeurs.push(
                    std::slice::from_raw_parts(raw.bv_val.0, raw.bv_len as usize).to_vec(),
                );
                v = v.add(1);
            }
        } else {
            let mut v = item.mod_vals.modv_strvals;
            while !v.is_null() && !(*v).is_null() {
                valeurs.push(lire((*v).0).expect("valeur").into_bytes());
                v = v.add(1);
            }
        }
        out.push(Modification {
            operation,
            attribut: lire(item.mod_type.0).expect("nom d’attribut"),
            valeurs,
        });
        at = at.add(1);
    }
    out
}
pub(crate) unsafe fn ldap_add_sW(
    ld: *mut LDAP,
    dn: impl Chaine,
    attributes: *mut *mut LDAPModW,
) -> u32 {
    let operateur = (*ld).operateur.clone().expect("session liée");
    let mods = modifications(attributes, true);
    annuaire::avec(|a| a.ajouter(&operateur, &dn.texte().unwrap_or_default(), &mods))
}
pub(crate) unsafe fn ldap_modify_sW(
    ld: *mut LDAP,
    dn: impl Chaine,
    changes: *mut *mut LDAPModW,
) -> u32 {
    let operateur = (*ld).operateur.clone().expect("session liée");
    let mods = modifications(changes, false);
    annuaire::avec(|a| a.modifier(&operateur, &dn.texte().unwrap_or_default(), &mods))
}
pub(crate) unsafe fn ldap_modify_ext_sW(
    ld: *mut LDAP,
    dn: impl Chaine,
    changes: *mut *mut LDAPModW,
    server: *mut *mut LDAPControlW,
    client: *mut *mut LDAPControlW,
) -> u32 {
    assert!(client.is_null() && montre_supprimes(server.cast_const().cast()));
    let operateur = (*ld).operateur.clone().expect("session liée");
    let mods = modifications(changes, false);
    annuaire::avec(|a| a.restaurer(&operateur, &dn.texte().unwrap_or_default(), &mods))
}
pub(crate) unsafe fn ldap_delete_sW(ld: *mut LDAP, dn: impl Chaine) -> u32 {
    let operateur = (*ld).operateur.clone().expect("session liée");
    annuaire::avec(|a| a.supprimer(&operateur, &dn.texte().unwrap_or_default()))
}
pub(crate) unsafe fn ldap_rename_ext_sW(
    ld: *mut LDAP,
    dn: impl Chaine,
    rdn: impl Chaine,
    parent: impl Chaine,
    delete_old: i32,
    server: *mut *mut LDAPControlW,
    client: *mut *mut LDAPControlW,
) -> u32 {
    assert!(delete_old == 1 && server.is_null() && client.is_null());
    let operateur = (*ld).operateur.clone().expect("session liée");
    annuaire::avec(|a| {
        a.deplacer(
            &operateur,
            &dn.texte().unwrap_or_default(),
            &rdn.texte().unwrap_or_default(),
            &parent.texte().unwrap_or_default(),
        )
    })
}
