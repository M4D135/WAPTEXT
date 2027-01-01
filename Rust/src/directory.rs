//! Annuaire et profils du technicien. Les actions d’écriture reçoivent uniquement
//! le poste. Le nom proposé, l’OU et l’identité de l’objet restent côté natif.
mod accounts;
mod changes;
mod delegation;
pub(crate) mod domain;
#[cfg(all(windows, not(test)))]
pub(crate) use ldap::reader;
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub(crate) mod bitlocker;
mod browse;
pub(crate) use browse::lookup::{digits, numbers, parts as name_parts};
pub(crate) use browse::{literal, rdn_valid, validate_ldap_filter, LDAP_ATTRIBUTES, UNITS};
pub(crate) mod account_edit;
pub(crate) mod field;
pub(crate) mod arrival;
pub(crate) mod group_lifecycle;
mod leaf;
pub(crate) mod recycle;
pub(crate) mod membership;
pub(crate) mod ou_undo;
pub(crate) mod password;
#[cfg(windows)]
mod password_prompt;
pub(crate) mod policy;
mod unit;

/// Prévalider une ligne sans ouvrir de session. Un défaut de saisie n’est pas un échec de lecture.
pub(crate) fn validate_browse(v: &Value) -> Result<()> {
    browse::Request::parse(v).map(drop)
}

pub(crate) fn relation_in_scope(dn: &str) -> bool {
    browse::in_scope(dn, true)
}
pub(crate) fn branch_in_scope(dn: &str) -> bool {
    browse::in_scope(dn, false)
}
#[cfg(any(windows, test))]
#[path = "directory/ldap/card.rs"]
mod card;
pub(crate) mod desk;
pub(crate) mod journal;
mod laps;
#[cfg(any(windows, test))]
mod ldap;
mod lockouts;
pub(crate) mod recovery;
#[cfg(all(windows, not(test)))]
mod system;
#[cfg(test)]
#[path = "directory/banc/poste.rs"]
mod system;
#[cfg(test)]
pub(crate) mod banc;
pub(crate) mod undo;

use crate::enterprise::active;
use accounts::Scope;
use serde_json::{json, Value};
use std::cell::Cell;
use std::collections::{BTreeSet, HashSet};
use crate::clock::Instant;
use std::time::Duration;
use zeroize::Zeroizing;
type Result<T> = std::result::Result<T, String>;
type Data = Result<Value>;
#[cfg(test)]
const DOMAIN: &str = "wxdemo.local";
#[cfg(test)]
const ROOT: &str = "DC=wxdemo,DC=local";
#[cfg(test)]
const PARENT: &str = "OU=Postes,OU=990001-DEMO Exempleville,OU=Entreprise Test,DC=wxdemo,DC=local";
#[cfg(test)]
const SITES:&str="OU=SITES,OU=WINDOWS 11,OU=Postes,OU=990001-DEMO Exempleville,OU=Entreprise Test,DC=wxdemo,DC=local";
#[cfg(test)]
const ANNEXE:&str="OU=WINDOWS 11,OU=Annexe,OU=Postes,OU=990001-DEMO Exempleville,OU=Entreprise Test,DC=wxdemo,DC=local";
#[cfg(test)]
const STAGING: &str =
    "OU=Staging,OU=Postes,OU=990001-DEMO Exempleville,OU=Entreprise Test,DC=wxdemo,DC=local";
const PROD: &str = "990_PROD_A_NOMMER";
pub(crate) const RECALC: &str =
    "La proposition a changé ou a expiré. Relancez la recherche avant de confirmer.";
pub(crate) const CREDENTIAL: &str = "Choisissez un compte de domaine explicite dans Comptes.";
#[cfg(not(windows))]
const WINDOWS: &str = "Cette opération nécessite un poste Windows du domaine.";
const INVALID_TARGET: &str =
    "Saisissez un nom de poste distant de 1 à 15 caractères du domaine actif.";
const NO_SCOPE:&str="Annuaire indisponible. Vérifiez le domaine Windows et configurez une unité de consultation dans ce domaine.";
pub(crate) const NO_PARENT:&str="Configurez une unité de gestion des postes dans le périmètre de consultation avant de modifier un poste.";
const MANUAL:&str="Ce profil utilise le renommage manuel. Choisissez le nouveau nom et vérifiez le déplacement séparément.";

fn domain_matches(name: &str) -> bool {
    let p = active();
    !name.is_empty()
        && !p.domain.is_empty()
        && (name.eq_ignore_ascii_case(&p.domain) || name.eq_ignore_ascii_case(&p.netbios))
}
// Valider les limites une seconde fois à la frontière LDAP. Une valeur
// absente n'est jamais interprétée comme RootDSE ni comme la racine du DC.
fn validate_scope(
    domain: &str,
    root: &str,
    scope: &str,
    parent: &str,
    management: bool,
) -> Result<()> {
    let suffix = domain
        .split('.')
        .map(|s| format!("DC={s}"))
        .collect::<Vec<_>>()
        .join(",");
    if domain.is_empty()
        || domain.split('.').any(|s| {
            s.is_empty()
                || s.len() > 63
                || !s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
        || !root.eq_ignore_ascii_case(&suffix)
        || !ou_below(scope, root)
    {
        return Err(NO_SCOPE.into());
    }
    if management && !parent.eq_ignore_ascii_case(scope) && !ou_below(parent, scope) {
        return Err(NO_PARENT.into());
    }
    Ok(())
}
pub(crate) fn ou_below(dn: &str, base: &str) -> bool {
    if base.is_empty() || dn.is_empty() || dn.len() > 4096 || dn.chars().any(char::is_control) {
        return false;
    }
    let mut cursor = dn;
    for _ in 0..96 {
        let Some((rdn, up)) = split_dn(cursor) else {
            return false;
        };
        if !rdn.get(..3).is_some_and(|x| x.eq_ignore_ascii_case("OU="))
            || !browse::rdn_valid(rdn, false)
        {
            return false;
        }
        if up.eq_ignore_ascii_case(base) {
            return true;
        }
        cursor = up;
    }
    false
}
fn permitted(management: bool) -> Result<()> {
    let p = active();
    validate_scope(&p.domain, &p.root, &p.scope, &p.parent, management)
}
const LAPS_REFRESH: &str = "Relancez la consultation LAPS pour le poste choisi.";
const NO_LAPS: &str =
    "Aucun mot de passe accessible. Vérifiez le poste et les droits LAPS du compte actif.";
const PLAN_LIFE: Duration = Duration::from_secs(120);
const LAPS_LIFE: Duration = Duration::from_secs(60);
const COPY_LIFE: Duration = Duration::from_secs(30);

fn field<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("").trim()
}

#[derive(Clone)]
struct Credential {
    user: String,
    password: Zeroizing<String>,
}
#[cfg(windows)]
pub(crate) fn check_remote(user: &str, password: &str) -> Result<()> {
    if user.is_empty() || password.is_empty() || user.contains('\0') || password.contains('\0') {
        return Err("Compte Windows invalide.".into());
    }
    system::check(&Credential {
        user: user.to_owned(),
        password: Zeroizing::new(password.to_owned()),
    })
}
impl Credential {
    fn domain_account(&self) -> bool {
        self.user
            .split_once('\\')
            .is_some_and(|(dom, _)| domain_matches(dom))
            || self.user.split_once('@').is_some_and(|(name, dom)| {
                !name.is_empty() && !dom.is_empty() && dom.eq_ignore_ascii_case(&active().domain)
            })
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Machine {
    guid: [u8; 16],
    dn: String,
    dns: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Unit {
    guid: [u8; 16],
    dn: String,
    name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Change {
    Move(Unit),
    Rename { name: String, follow: Option<Unit> },
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Plan {
    target: String,
    machine: Machine,
    change: Change,
}
impl Machine {
    fn parent(&self) -> Result<&str> {
        let (rdn, parent) = split_dn(&self.dn).ok_or(RECALC)?;
        if !rdn.to_ascii_uppercase().starts_with("CN=") || !beneath(parent, &active().parent) {
            return Err(
                "Poste en dehors de l’arborescence Postes gérée. Opération annulée.".into(),
            );
        }
        Ok(parent)
    }
    fn check(&self, name: &str, rename: bool) -> Result<()> {
        self.parent()?;
        self.check_identity(name, rename)
    }
    fn check_read(&self, name: &str) -> Result<()> {
        if active().lab0 {
            return self.check(name, false);
        }
        let (rdn, parent) = split_dn(&self.dn).ok_or(RECALC)?;
        if !browse::rdn_valid(rdn, true) || !beneath(parent, &active().scope) {
            return Err(NO_SCOPE.into());
        }
        self.check_identity(name, false)
    }
    fn check_identity(&self, name: &str, rename: bool) -> Result<()> {
        if (rename || !self.dns.is_empty())
            && !self
                .dns
                .eq_ignore_ascii_case(&format!("{name}.{}", active().domain))
        {
            return Err("Le nom DNS du poste ne correspond pas à l’identité demandée.".into());
        }
        Ok(())
    }
    fn renamed(&self, current: &Machine, new: &str) -> bool {
        current.guid == self.guid
            && current.check(new, true).is_ok()
            && split_dn(&current.dn).is_some_and(|(rdn, parent)| {
                rdn.eq_ignore_ascii_case(&format!("CN={new}"))
                    && self
                        .parent()
                        .is_ok_and(|before| parent.eq_ignore_ascii_case(before))
            })
    }
}
impl Plan {
    fn move_after_rename(&self) -> Option<&Unit> {
        match &self.change {
            Change::Rename {
                follow: Some(ou), ..
            } if self
                .machine
                .parent()
                .is_ok_and(|dn| !dn.eq_ignore_ascii_case(&ou.dn)) =>
            {
                Some(ou)
            }
            _ => None,
        }
    }
    fn preview(&self) -> Value {
        let parent = self.machine.parent().unwrap_or("");
        let source = source_site(&self.target, parent);
        let (new, ou, dest) = match &self.change {
            Change::Move(ou) => ("", Some(ou), site(ou)),
            Change::Rename { name, follow } => {
                (name.as_str(), follow.as_ref(), site_code(name).ok())
            }
        };
        let changed = matches!((&source, &dest), (Some(a), Some(b)) if a != b)
            || matches!(
                &self.change,
                Change::Rename {
                    follow: Some(_),
                    ..
                }
            );
        let there = ou.is_some_and(|u| parent.eq_ignore_ascii_case(&u.dn));
        let follow = self.move_after_rename().is_some();
        let reason = if there {
            "Le poste se trouve déjà dans l’unité cible."
        } else if new.is_empty() {
            "Déplacement vers l’unité vérifiée dans Active Directory."
        } else if follow {
            "Changement de site. Déplacement après vérification du nouveau nom."
        } else if source.is_some() && source == dest {
            "Site inchangé. L’unité actuelle est conservée."
        } else {
            "Renommage seul. L’unité actuelle est conservée."
        };
        let parts = if new.is_empty() { vec![] } else { passage(&self.target, new) };
        json!({"Parts":parts,"TargetId":ou.map(|o|journal::guid_value(o.guid)),"CurrentDN":self.machine.dn,"TargetDN":ou.map_or(parent,|o|o.dn.as_str()),
            "AlreadyThere":there,"NewName":new,"SourceSite":source.unwrap_or_default(),
            "TargetSite":dest.unwrap_or_default(),"SiteChanged":changed,"MoveAfterRename":follow,"Reason":reason})
    }
    fn validate(&self, current: &Machine, change: &Change) -> Result<()> {
        if current != &self.machine || change != &self.change {
            return Err(RECALC.into());
        }
        current.check(&self.target, matches!(change, Change::Rename { .. }))
    }
}
struct Pending {
    plan: Plan,
    resumed_from: Option<String>,
    since: Instant,
    armed: Cell<bool>,
}
struct Temporary {
    target: String,
    since: Instant,
    password: Zeroizing<String>,
    /// Ce que la copie inscrira. Nul pour une clé BitLocker, qui ne laisse aucune trace.
    receipt: Value,
}
struct CopyGuard {
    #[cfg(windows)]
    sequence: u32,
    since: Instant,
}
impl Drop for CopyGuard {
    fn drop(&mut self) {
        #[cfg(windows)]
        crate::desktop::clear(self.sequence);
    }
}
#[derive(Default)]
pub struct Directory {
    active: String,
    account: Option<Credential>,
    bindings: accounts::Bindings,
    pending: Option<Pending>,
    secret: Option<Temporary>,
    clipboard: Option<CopyGuard>,
    /// Fonction « Défaire une modification » coupée : rien n’est gardé ni proposé.
    pub(crate) undo_off: bool,
}

pub(crate) fn valid_name(s: &str) -> bool {
    if s.len() > 15 {
        return false;
    }
    let pc = s.to_ascii_uppercase();
    (1..=15).contains(&pc.len())
        && pc.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        && !pc.starts_with('-')
        && !pc.ends_with('-')
        && !pc.bytes().all(|b| b.is_ascii_digit())
        && !matches!(
            pc.as_str(),
            "LOCALHOST"
                | "LOCALHOST4"
                | "LOCALHOST6"
                | "IP6-LOCALHOST"
                | "IP6-LOOPBACK"
                | "LOOPBACK"
                | "CON"
                | "PRN"
                | "AUX"
                | "NUL"
        )
        && !pc
            .strip_prefix("0X")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_hexdigit()))
        && !matches!(
            pc.as_bytes(),
            [b'C', b'O', b'M', b'1'..=b'9'] | [b'L', b'P', b'T', b'1'..=b'9']
        )
}

#[cfg(test)]
#[test]
fn noms_directs_identiques_aux_lots() {
    for s in [
        "aux",
        "LPT1",
        "prn",
        "COM9",
        "CON",
        "NuL",
        "IP6-LOCALHOST",
        "LoOpBaCK",
        "127.0.0.1",
        "0x7f000001",
        "pc.domain",
        "12345",
        "-pc",
    ] {
        assert!(!valid_name(s));
        assert!(candidate("PC-01", &json!({"manual":true,"newName":s})).is_err());
    }
    for s in ["PC-01", "P990001VA808123", "COMPTA", "LPT10"] {
        assert!(valid_name(s));
    }
}
fn target(s: &str) -> Result<String> {
    let s = s.strip_suffix('.').unwrap_or(s);
    let name = if let Some((short, domain)) = s.split_once('.') {
        if domain.is_empty() || !domain.eq_ignore_ascii_case(&active().domain) {
            return Err(INVALID_TARGET.into());
        }
        short
    } else {
        s
    };
    if !valid_name(name)
        || std::env::var("COMPUTERNAME").is_ok_and(|local| name.eq_ignore_ascii_case(&local))
    {
        return Err(INVALID_TARGET.into());
    }
    Ok(name.to_ascii_uppercase())
}
pub(crate) fn codes(name: &str) -> Option<(&str, &str)> {
    // Fonction pure également utilisée durant la détection du profil,
    // avant que enterprise::active() ait été initialisé.
    read_codes(name).filter(|_| &name[1..7] == "990001")
}

/// Nomenclature générale pour l'inventaire. Ne valide aucune opération AD.
pub(crate) fn read_codes(name: &str) -> Option<(&str, &str)> {
    if name.len() != 15 || !name.is_ascii() {
        return None;
    }
    let n = name.as_bytes();
    if !matches!(n[0].to_ascii_uppercase(), b'P' | b'S' | b'V')
        || !n[1..7].iter().all(u8::is_ascii_digit)
        || !n[7..9].iter().all(u8::is_ascii_alphabetic)
        || !n[9..12].iter().all(u8::is_ascii_alphanumeric)
        || !n[12..].iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    Some((&name[7..9], &name[9..12]))
}
/// Les parties d’un nom de poste du parc, dans l’ordre. Rien pour un autre nom, ni dans un
/// profil dont les noms sont libres.
pub(crate) fn structure(name: &str) -> Option<[(&'static str, String); 5]> {
    let name = name.to_ascii_uppercase();
    codes(&name).filter(|_| active().lab0)?;
    let kind = match name.as_bytes()[0] {
        b'P' => "Portable",
        b'S' => "Fixe",
        _ => "Virtuel",
    };
    Some([
        ("Type", format!("{} · {kind}", &name[..1])),
        ("Numéro", name[1..7].to_owned()),
        ("Site", name[7..9].to_owned()),
        ("Service", name[9..12].to_owned()),
        ("Série", name[12..].to_owned()),
    ])
}
/// Nom d’avant et nom d’après, partie par partie. Une partie inconnue reste un tiret.
pub(crate) fn passage(from: &str, to: &str) -> Vec<Value> {
    let mut rows = vec![json!({"label":"Nom du poste","before":from,"after":to})];
    let (old, new) = (structure(from), structure(to));
    if old.is_some() || new.is_some() {
        for (i, label) in ["Type", "Numéro", "Site", "Service", "Série"].into_iter().enumerate() {
            let part = |parts: &Option<[(&str, String); 5]>| parts.as_ref().map_or("–".into(), |p| p[i].1.clone());
            rows.push(json!({"label":label,"before":part(&old),"after":part(&new)}));
        }
    }
    rows
}
/// Code du site d’une unité proposée par le rangement. Vide dans un profil aux noms libres.
pub(crate) fn unit_site(dn: &str) -> Option<String> {
    if !active().lab0 {
        return ou_below(dn, &active().parent).then(String::new);
    }
    site_tag(dn, split_dn(dn)?.0.get(3..)?)
}
fn site_code(name: &str) -> Result<String> {
    if !active().lab0 {
        return Err(MANUAL.into());
    }
    codes(name).map(|p|p.0.to_ascii_uppercase())
        .ok_or_else(||"Classement impossible. Format attendu P, S ou V + 990001 + site (2 lettres) + service (3 lettres ou chiffres) + numéro (3 chiffres).".into())
}
// Comparer des composants entiers. Un nom d’OU peut contenir une virgule échappée.
fn ancestors(dn: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(dn), |dn| split_dn(dn).map(|p| p.1))
}
pub(crate) fn beneath(dn: &str, base: &str) -> bool {
    !base.is_empty() && ancestors(dn).any(|p| p.eq_ignore_ascii_case(base))
}
fn area(dn: &str) -> Option<&'static str> {
    if !active().lab0 {
        return None;
    }
    if dn.eq_ignore_ascii_case(&active().staging) {
        return Some("Préproduction");
    }
    let (rdn, parent) = split_dn(dn)?;
    if !rdn.to_ascii_uppercase().starts_with("OU=") {
        return None;
    }
    if parent.eq_ignore_ascii_case(&active().sites) {
        Some("DEMO")
    } else if parent.eq_ignore_ascii_case(&active().annexe) {
        Some("Annexe")
    } else {
        None
    }
}
fn site_tag(dn: &str, name: &str) -> Option<String> {
    area(dn)?;
    if dn.eq_ignore_ascii_case(&active().staging)
        || [PROD, "PREPROD", "990_PREPROD", "808"]
            .iter()
            .any(|a| name.eq_ignore_ascii_case(a))
    {
        return Some("PR".into());
    }
    let code = name.get(name.len().checked_sub(2)?..)?.to_ascii_uppercase();
    (code != "PR" && code.bytes().all(|b| b.is_ascii_alphabetic())).then_some(code)
}
fn site(unit: &Unit) -> Option<String> {
    site_tag(&unit.dn, &unit.name)
}
fn source_site(name: &str, parent: &str) -> Option<String> {
    site_code(name)
        .ok()
        .or_else(|| ancestors(parent).find_map(|dn| site_tag(dn, split_dn(dn)?.0.get(3..)?)))
}
fn requested_site(name: &str, req: &Value) -> Result<String> {
    if !active().lab0 {
        if !ou_below(field(req, "siteDN"), &active().parent) {
            return Err("Choisissez une unité autorisée dans la liste de l’annuaire.".into());
        }
        return Ok(String::new());
    }
    let code = field(req, "site").to_ascii_uppercase();
    if code.is_empty() {
        return site_code(name);
    }
    if code.len() != 2 || !code.bytes().all(|c| c.is_ascii_alphabetic()) {
        return Err("Le code site comporte deux lettres.".into());
    }
    Ok(code)
}
// Le DN fourni sert seulement au choix parmi les unités effectivement relues.
// Ni base de recherche ni filtre LDAP ne proviennent de la saisie.
fn destination(code: &str, units: Vec<Unit>, chosen: &str) -> Result<Unit> {
    if !active().lab0 {
        return manual_destination(&active().parent, units, chosen);
    }
    if code == "PR" && chosen.is_empty() {
        if let Some(unit) = units
            .iter()
            .find(|ou| ou.dn.eq_ignore_ascii_case(&active().staging))
        {
            return Ok(unit.clone());
        }
    }
    let mut found = units.into_iter().filter(|ou| {
        site(ou).as_deref() == Some(code)
            && (chosen.is_empty() || ou.dn.eq_ignore_ascii_case(chosen))
    });
    let one = found.next().ok_or_else(|| {
        format!("Aucune unité autorisée pour le site {code}. Actualisez la liste des sites.")
    })?;
    if found.next().is_some() {
        return Err(format!(
            "Plusieurs unités correspondent au site {code}. Choisissez l’unité exacte."
        ));
    }
    Ok(one)
}
fn manual_destination(parent: &str, units: Vec<Unit>, chosen: &str) -> Result<Unit> {
    if !ou_below(chosen, parent) {
        return Err(NO_PARENT.into());
    }
    let mut exact = units
        .into_iter()
        .filter(|u| u.dn.eq_ignore_ascii_case(chosen) && u.guid != [0; 16]);
    let one = exact.next().ok_or(RECALC)?;
    if exact.next().is_some() {
        return Err(RECALC.into());
    }
    Ok(one)
}
fn naming(mut units: Vec<Unit>, names: Vec<(String, String)>) -> Value {
    if !active().lab0 {
        units.retain(|u| ou_below(&u.dn, &active().parent));
        units.sort_by_cached_key(|u| (u.name.to_lowercase(), u.dn.to_lowercase()));
        let details = units
            .iter()
            .map(|u| json!({"Code":"","DN":u.dn,"Name":u.name,"Area":"Unité","Services":[]}))
            .collect::<Vec<_>>();
        return json!({"Generic":true,"Sites":[],"SiteDetails":details,"Services":[]});
    }
    let mut services = BTreeSet::new();
    let mut by_code = std::collections::BTreeMap::<String, BTreeSet<String>>::new();
    let mut by_dn = std::collections::BTreeMap::<String, BTreeSet<String>>::new();
    for (name, dn) in names {
        let Some((code, service)) = codes(&name) else {
            continue;
        };
        let service = service.to_ascii_uppercase();
        services.insert(service.clone());
        by_code
            .entry(code.to_ascii_uppercase())
            .or_default()
            .insert(service.clone());
        if let Some(site_dn) = ancestors(&dn).find(|u| area(u).is_some()) {
            by_dn
                .entry(site_dn.to_ascii_uppercase())
                .or_default()
                .insert(service);
        }
    }
    let mut sites = BTreeSet::new();
    units.sort_by_cached_key(|u| {
        (
            site(u),
            !u.dn.eq_ignore_ascii_case(&active().staging),
            u.name.to_ascii_uppercase(),
            u.dn.to_ascii_uppercase(),
        )
    });
    let details: Vec<_> = units
        .iter()
        .filter_map(|u| {
            let code = site(u)?;
            let mut local = by_code.get(&code).cloned().unwrap_or_default();
            if let Some(scoped) = by_dn.get(&u.dn.to_ascii_uppercase()) {
                local.extend(scoped.iter().cloned());
            }
            sites.insert(code.clone());
            Some(json!({"Code":code,"Name":u.name,"DN":u.dn,"Area":area(&u.dn)?,"Services":local}))
        })
        .collect();
    json!({"Sites":sites,"Services":services,"SiteDetails":details, "PreprodService":"808",
        "Types":[{"Code":"P","Name":"Portable"},{"Code":"S","Name":"Fixe"},{"Code":"V","Name":"Virtuel"}]})
}
pub(crate) fn split_dn(dn: &str) -> Option<(&str, &str)> {
    let mut escaped = false;
    for (i, c) in dn.char_indices() {
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == ',' && i > 0 && i + 1 < dn.len() {
            return Some((&dn[..i], &dn[i + 1..]));
        }
    }
    None
}
enum Proposed {
    Exact(String),
    Prefix(String),
}
fn candidate(name: &str, req: &Value) -> Result<Proposed> {
    if !active().lab0 && (req["manual"] != true || req["moveOnRename"] == true) {
        return Err(MANUAL.into());
    }
    if req["manual"] == true {
        let exact = field(req, "newName").to_ascii_uppercase();
        if !valid_name(&exact) {
            return Err(
                "Nouveau nom invalide. Saisissez un nom court de 1 à 15 caractères.".into(),
            );
        }
        if name.eq_ignore_ascii_case(&exact) {
            return Err("Le poste porte déjà ce nom.".into());
        }
        if active().lab0 && codes(&exact).is_some() && exact.ends_with("000") {
            return Err(
                "Le numéro 000 est réservé aux anciens noms. Choisissez de 001 à 999.".into(),
            );
        }
        if req["moveOnRename"] == true {
            site_code(&exact)?;
        }
        return Ok(Proposed::Exact(exact));
    }
    let kind = match field(req, "kind") {
        "" => name.get(..1).unwrap_or(""),
        value => value,
    }
    .to_ascii_uppercase();
    if !matches!(kind.as_str(), "P" | "S" | "V") {
        return Err(
            "Nom automatique réservé aux postes P, S et V. Utilisez la saisie manuelle.".into(),
        );
    }
    let code = requested_site(name, req)?;
    let service = field(req, "service").to_ascii_uppercase();
    if service.len() != 3 || !service.bytes().all(|n| n.is_ascii_alphanumeric()) {
        return Err("Le code service comporte trois lettres ou chiffres.".into());
    }
    Ok(Proposed::Prefix(format!("{kind}990001{code}{service}")))
}
fn rename_change(
    target: &str,
    machine: &Machine,
    name: String,
    request: &Value,
    units: Vec<Unit>,
) -> Result<Change> {
    let parent = machine.parent()?;
    if !valid_name(&name) || target.eq_ignore_ascii_case(&name) {
        return Err("Nouveau nom incorrect ou identique au nom actuel.".into());
    }
    let follow = if request["moveOnRename"] == true {
        let code = site_code(&name)?;
        let ou = destination(&code, units, field(request, "siteDN"))?;
        // Règle Pesto. La convention prime. Si l’ancien nom n’a pas de site,
        // comparer les conteneurs exacts, y compris en présence d’homonymes.
        let changed = if let Ok(from) = site_code(target) {
            code != from
        } else {
            let from = ancestors(parent).find(|u| area(u).is_some()).ok_or(
                "Site actuel inconnu. Faites le renommage puis le déplacement séparément.",
            )?;
            !from.eq_ignore_ascii_case(&ou.dn)
        };
        changed.then_some(ou)
    } else {
        // Si un site a été choisi en mode automatique, vérifier son association
        // au code avant de proposer le nom, même sans déplacement.
        if request["manual"] != true && !field(request, "siteDN").is_empty() {
            destination(&site_code(&name)?, units, field(request, "siteDN"))?;
        }
        None
    };
    Ok(Change::Rename { name, follow })
}
enum RenameStatus {
    Pending { movement: bool },
    Confirmed,
    Moved,
    MoveFailed(String),
}
fn rename_receipt(new: &str, status: RenameStatus) -> Value {
    let confirmed = !matches!(status, RenameStatus::Pending { .. });
    let moved = matches!(status, RenameStatus::Moved);
    let partial = !confirmed || matches!(status, RenameStatus::MoveFailed(_));
    let mut message = format!("Renommage en {new} accepté par Windows.");
    match status {
        RenameStatus::Pending { movement } => {
            message.push_str(" Nouvelle identité non confirmée dans l’annuaire. Vérifiez la réplication avant toute autre action.");
            if movement {
                message.push_str(" Déplacement non lancé.");
            }
        }
        RenameStatus::Moved => {
            message.push_str(" Nouvelle identité et déplacement confirmés dans l’annuaire.")
        }
        RenameStatus::MoveFailed(reason) => {
            message.push_str(" Nouvelle identité confirmée. Déplacement non confirmé. ");
            message.push_str(&reason);
            message.push_str(
                " Vérifiez l’unité du poste et relancez uniquement le rangement si nécessaire.",
            );
        }
        RenameStatus::Confirmed => {
            message.push_str(" Nouvelle identité confirmée dans l’annuaire.")
        }
    }
    message.push_str(" Redémarrage à prévoir séparément.");
    json!({"NewName":new,"Moved":moved,"Partial":partial,"Confirmed":confirmed,"message":message})
}
fn first_free(prefix: &str, used: &[String]) -> Result<String> {
    let taken: HashSet<_> = used
        .iter()
        .map(|s| {
            s.split('.')
                .next()
                .unwrap_or("")
                .trim_end_matches('$')
                .to_ascii_uppercase()
        })
        .collect();
    (1..=999)
        .map(|i| format!("{prefix}{i:03}"))
        .find(|s| !taken.contains(s))
        .ok_or_else(|| format!("Aucun numéro libre de 001 à 999 pour {prefix}."))
}

impl Directory {
    /// Compte actif et affectations, pour une lecture en tâche de fond. Le plan
    /// de rangement, le secret LAPS et leurs échéances restent au contrôleur.
    pub(crate) fn lecture(&self) -> Self {
        Self {
            active: self.active.clone(),
            account: self.account.clone(),
            bindings: self.bindings.clone(),
            ..Self::default()
        }
    }
    pub(crate) fn service_status(&self, remote: Option<&str>) -> Data {
        #[cfg(windows)]
        if let Some(target) = remote {
            return self.with_account(Scope::Remote, |credential| {
                system::with_user(credential, || crate::ops::service_status(Some(target)))
            });
        }
        crate::ops::service_status(remote)
    }
    pub(crate) fn support(
        &self,
        v: &Value,
        local: bool,
        stop: &(dyn Fn() -> bool + Sync),
        progress: &mut dyn FnMut(Value),
    ) -> Data {
        let action = field(v, "action");
        // Aucun de ces outils n’ouvre de session : ping, et Bureau à distance, qui demande lui-même l’identité.
        if local || matches!(action, "Network" | "Ping" | "PingBatch" | "RemoteDesktop") {
            return crate::ops::run(v, None, stop, progress);
        }
        self.with_account(Scope::Remote, |credential| {
            // Les lectures SMB ne nécessitent ni ouverture Explorer ni connexion
            // persistante. Le contexte isolé expire à la fin de la lecture.
            #[cfg(windows)]
            if matches!(action, "Cache" | "Journaux" | "PurgeCache") || crate::ops::impersonated(action) {
                // Ce fil porte le compte choisi, pas l’affichage : l’avancement revient par un canal.
                let (tell, told) = std::sync::mpsc::channel();
                return std::thread::scope(|scope| {
                    let work = scope.spawn(move || {
                        system::with_user(credential, || {
                            crate::ops::run(v, None, stop, &mut |p| drop(tell.send(p)))
                        })
                    });
                    told.iter().for_each(progress);
                    work.join().map_err(|_| "Opération interrompue.")?
                });
            }
            crate::ops::run(
                v,
                credential.map(|c| (c.user.as_str(), c.password.as_str())),
                stop,
                progress,
            )
        })
    }
    #[cfg(test)]
    fn credentials(&self) -> Option<(&str, &str)> {
        self.account
            .as_ref()
            .map(|a| (a.user.as_str(), a.password.as_str()))
    }
    /// Secret lu et copie en cours : tout part, presse-papiers compris.
    pub(crate) fn reset_laps(&mut self) {
        self.secret = None;
        self.clipboard = None;
    }
    /// Déplacement ou renommage prêt à confirmer. Le secret LAPS garde son délai.
    pub fn cancel_plan(&mut self) {
        self.pending = None;
    }
    pub fn clear_plans(&mut self) {
        self.cancel_plan();
        self.reset_laps();
    }
    pub fn expire(&mut self) {
        if self
            .pending
            .as_ref()
            .is_some_and(|p| p.since.elapsed() >= PLAN_LIFE)
        {
            self.pending = None;
        }
        if self
            .secret
            .as_ref()
            .is_some_and(|s| s.since.elapsed() >= LAPS_LIFE)
        {
            self.secret = None;
        }
        if self
            .clipboard
            .as_ref()
            .is_some_and(|c| c.since.elapsed() >= COPY_LIFE)
        {
            self.clipboard = None;
        }
    }
    pub fn question(&self, v: &Value) -> Result<String> {
        permitted(true)?;
        let p = self.pending.as_ref().ok_or(RECALC)?;
        let name = target(field(v, "target"))?;
        if p.since.elapsed() >= PLAN_LIFE || name != p.plan.target {
            return Err(RECALC.into());
        }
        let question = match (&p.plan.change, field(v, "action")) {
            (Change::Move(ou), "Move") if p.plan.preview()["AlreadyThere"] == false => {
                format!("Déplacer {name} dans {} ?", ou.dn)
            }
            (Change::Rename { name: new, .. }, "Rename") => {
                if !self.with_account(Scope::Directory, |c| {
                    Ok(c.is_some_and(Credential::domain_account))
                })? {
                    return Err(CREDENTIAL.into());
                }
                let movement = match p.plan.move_after_rename() {
                    Some(ou) => format!(
                        " puis, après vérification, déplacer le poste dans {} ",
                        ou.dn
                    ),
                    _ => " sans déplacement ".into(),
                };
                format!(
                    "Renommer {name} en {new}{movement}? Le redémarrage reste une action séparée."
                )
            }
            _ => return Err(RECALC.into()),
        };
        p.armed.set(true);
        Ok(question)
    }
    /// Temps restant du plan proposé et déplacement prévu après un renommage.
    pub(crate) fn planned(&self) -> Option<(Duration, bool)> {
        self.pending.as_ref().map(|p| {
            (
                PLAN_LIFE.saturating_sub(p.since.elapsed()),
                p.plan.move_after_rename().is_some(),
            )
        })
    }
    /// Plan proposé, tel que la page l’affiche.
    pub(crate) fn proposed(&self) -> Option<Value> {
        self.pending.as_ref().map(|p| p.plan.preview())
    }
    fn take_plan(&mut self, v: &Value) -> Result<Plan> {
        let p = self.pending.take().ok_or(RECALC)?;
        if !p.armed.get()
            || p.since.elapsed() >= PLAN_LIFE
            || p.plan.target != target(field(v, "target"))?
            || !matches!(
                (&p.plan.change, field(v, "action")),
                (Change::Move(_), "Move") | (Change::Rename { .. }, "Rename")
            )
        {
            return Err(RECALC.into());
        }
        Ok(p.plan)
    }
    fn present(&mut self, plan: Plan) -> Value {
        let data = plan.preview();
        self.pending = Some(Pending {
            plan,
            resumed_from: None,
            since: Instant::now(),
            armed: Cell::new(false),
        });
        data
    }
    /// Consultation bornée à la branche de l’établissement. Aucun plan
    /// de modification ni aucune donnée LAPS ne transite par ce chemin.
    pub(crate) fn browse(&mut self, v: &Value, stop: &(dyn Fn() -> bool + Sync)) -> Data {
        self.browse_for_copy(v, stop, false)
    }
    pub(crate) fn browse_for_copy(
        &mut self,
        v: &Value,
        stop: &(dyn Fn() -> bool + Sync),
        managers: bool,
    ) -> Data {
        self.expire();
        permitted(false)?;
        let mut request = browse::Request::parse(v)?;
        request.copy_manager = managers && v["op"] == "list"
            && matches!(request.kind, browse::Kind::User | browse::Kind::All);
        if stop() {
            return Err(browse::CANCELLED.into());
        }
        #[cfg(any(windows, test))]
        {
            self.with_account(Scope::Directory, |credential| {
                if credential.is_some_and(|c| !c.domain_account()) {
                    return Err(CREDENTIAL.into());
                }
                system::with_user(credential, || ldap::browse(&request, stop))
            })
        }
        #[cfg(not(any(windows, test)))]
        {
            let _ = request;
            Err(WINDOWS.into())
        }
    }
    pub fn run(&mut self, v: &Value) -> Data {
        self.expire();
        let action = field(v, "action");
        match action {
            "UseAccount" | "DeleteAccount" | "TestAccount" | "SaveAccount" | "SessionAccount" => {
                return self.accounts(v)
            }
            "ResetLaps" => {
                self.reset_laps();
                return Ok(json!({}));
            }
            "CopyLaps" => return self.copy_laps(v),
            "BitLocker" | "BitLockerKey" | "CopyBitLocker" => return self.bitlocker(v),
            "FindOU" | "FindName" => self.pending = None,
            "Laps" => self.reset_laps(),
            "DirectoryBrowse" => return self.browse(v, &|| false),
            "DirectoryCard" => {
                if !v
                    .as_object()
                    .is_some_and(|o| o.len() == 2 && o.contains_key("target"))
                {
                    return Err("Indiquez uniquement le nom du poste à consulter.".into());
                }
            }
            "Names" | "Move" | "Rename" => (),
            _ => return Err("Action d’annuaire inconnue.".into()),
        }
        permitted(!matches!(action, "DirectoryCard" | "Laps"))?;
        let name = if action == "Names" {
            String::new()
        } else {
            target(field(v, "target"))?
        };
        let plan = if matches!(action, "Move" | "Rename") {
            let planned = self.take_plan(v)?;
            self.clear_plans();
            Some(planned)
        } else {
            None
        };
        let proposal = if action == "FindName" {
            Some(candidate(&name, v)?)
        } else {
            None
        };
        if action == "FindOU" {
            requested_site(&name, v)?;
        }
        #[cfg(any(windows, test))]
        {
            let scope = if action == "Laps" {
                Scope::Laps
            } else {
                Scope::Directory
            };
            let result = self.with_account(scope, |credential| {
                if credential.is_some_and(|c| !c.domain_account()) {
                    return Err(CREDENTIAL.into());
                }
                system::with_user(credential, || {
                    ldap::dispatch(action, &name, proposal, plan, credential, v)
                })
            })?;
            match result {
                Answer::Data(data) => Ok(data),
                Answer::Plan(plan) => Ok(self.present(plan)),
                Answer::Laps(record, legacy) => Ok(self.laps_result(name, record, legacy)),
            }
        }
        #[cfg(not(any(windows, test)))]
        {
            let _ = (plan, proposal);
            Err(WINDOWS.into())
        }
    }
}
#[cfg(any(windows, test))]
enum Answer {
    Data(Value),
    Plan(Plan),
    /// Le compte géré par Windows LAPS et, à part, l’échéance laissée par l’ancien LAPS.
    Laps(laps::Record, Option<String>),
}

#[cfg(test)]
mod tests {
    use super::*;
    const PC: &str = "P990001AB123001";
    #[test]
    fn parc_generique_limites_d_annuaire() {
        let dns = "exemple.invalid";
        let root = "DC=exemple,DC=invalid";
        let scope = format!("OU=Entreprise,{root}");
        let parent = format!("OU=Ordinateurs,{scope}");
        assert!(validate_scope(dns, root, &scope, "", false).is_ok());
        assert!(validate_scope(dns, root, &scope, &scope, true).is_ok());
        assert!(validate_scope(dns, root, &scope, &parent, true).is_ok());
        assert!(validate_scope(dns, root, &scope, "", true).is_err());
        assert!(validate_scope(dns, root, &scope, root, true).is_err());
        for bad in [
            "".into(),
            root.into(),
            format!("CN=Site,{root}"),
            format!("OU=Site\\,{root}"),
            format!("OU=Site,DC=autre,{root}"),
        ] {
            assert!(validate_scope(dns, root, &bad, &parent, false).is_err())
        }
        assert!(validate_scope("autre.invalid", root, &scope, &parent, true).is_err());
        assert!(validate_scope(dns, root, &scope, &format!("OU=Autre,{root}"), true).is_err());
        assert!(validate_scope(dns, root, &scope, &format!("OU=Autre\\,{scope}"), true).is_err());
        assert!(validate_scope("", root, &scope, &parent, false).is_err());
        assert!(!beneath("", ""));
    }
    #[test]
    fn parc_generique_destination_exacte_obligatoire() {
        let parent = "OU=Parc,DC=exemple,DC=invalid";
        let one = Unit {
            dn: format!("OU=Site\\, Nord,{parent}"),
            guid: [2; 16],
            name: "Site, Nord".into(),
        };
        let other = Unit {
            dn: format!("OU=Site\\, Nord,OU=A,{parent}"),
            guid: [3; 16],
            ..one.clone()
        };
        let units = vec![other.clone(), one.clone()];
        assert_eq!(
            manual_destination(parent, units.clone(), &one.dn).unwrap(),
            one
        );
        assert_eq!(
            manual_destination(parent, units.clone(), &other.dn).unwrap(),
            other
        );
        for bad in [
            "",
            parent,
            "OU=Site,DC=exemple,DC=invalid",
            "OU=Inconnue,OU=Parc,DC=exemple,DC=invalid",
        ] {
            assert!(manual_destination(parent, units.clone(), bad).is_err())
        }
        assert!(manual_destination(parent, vec![one.clone(), one.clone()], &one.dn).is_err());
        assert!(manual_destination(
            parent,
            vec![Unit {
                guid: [0; 16],
                ..one.clone()
            }],
            &one.dn
        )
        .is_err());
    }
    fn unit(name: &str) -> Unit {
        Unit {
            guid: [1; 16],
            name: name.into(),
            dn: format!("OU={name},{SITES}"),
        }
    }
    fn machine() -> Machine {
        Machine {
            guid: [2; 16],
            dn: format!("CN={PC},OU=TRANSIT,{PARENT}"),
            dns: format!("{PC}.{DOMAIN}"),
        }
    }
    fn move_plan() -> Plan {
        Plan {
            target: PC.into(),
            machine: machine(),
            change: Change::Move(unit("990_AB")),
        }
    }
    #[test]
    fn cible_unique_et_domaine() {
        assert_eq!(target("p990001ab123001.WXDEMO.LOCAL.").unwrap(), PC);
        for bad in [
            "",
            "localhost",
            "0000",
            "pc.autre.invalid",
            "pc*.wxdemo.local",
            "pc)",
            "pc,pc2",
            "-pc",
            "a\\b",
            "192.0.2.1",
            "P990001AB1230001",
            "école",
        ] {
            assert!(target(bad).is_err());
        }
        assert!(site_code("P990001ABabcd01").is_err());
        assert_eq!(codes(PC), Some(("AB", "123")));
    }
    #[test]
    fn site_production_et_ambiguite() {
        let data = vec![
            unit(PROD),
            unit("990_PR"),
            unit("990_AB"),
            unit("Secteur_ER"),
        ];
        assert_eq!(destination("PR", data.clone(), "").unwrap().name, PROD);
        assert_eq!(
            destination("ER", data.clone(), "").unwrap().name,
            "Secteur_ER"
        );
        assert!(destination("AB", vec![unit("site_AB"), unit("autre_ab")], "").is_err());
        assert!(destination("XY", data.clone(), "").is_err());
        let names = naming(
            data,
            vec![
                (PC.into(), machine().dn),
                ("S990001ER012003".into(), machine().dn),
                (PC.into(), machine().dn),
                ("hors-norme".into(), machine().dn),
            ],
        );
        assert_eq!(names["Sites"], json!(["AB", "ER", "PR"]));
        assert_eq!(names["Services"], json!(["012", "123"]));
    }
    #[test]
    fn proposition_automatique_et_conflits() {
        let Proposed::Exact(exact) =
            candidate(PC, &json!({"manual":true,"newName":"pc-b"})).unwrap()
        else {
            panic!()
        };
        assert_eq!(exact, "PC-B");
        let req = json!({"site":"ab","service":"123"});
        let Proposed::Prefix(prefix) = candidate("PC-A", &req).unwrap() else {
            panic!()
        };
        assert_eq!(prefix, "P990001AB123");
        let taken = vec![
            PC.into(),
            format!("{prefix}002$"),
            format!("{prefix}003.example"),
        ];
        assert_eq!(first_free(&prefix, &taken).unwrap(), format!("{prefix}004"));
        let full = (1..=999)
            .map(|i| format!("{prefix}{i:03}"))
            .collect::<Vec<_>>();
        assert!(first_free(&prefix, &full).is_err());
        assert!(candidate("X-A", &req).is_err());
        assert!(candidate(PC, &json!({"site":"*)","service":"123"})).is_err());
        assert!(candidate(PC, &json!({"manual":true,"newName":PC})).is_err());
        assert!(candidate(PC, &json!({"manual":true,"newName":"x*"})).is_err());
    }
    #[test]
    fn confirmation_unique_avec_plan_natif_et_expiration() {
        let mut d = Directory::default();
        let req = json!({"action":"Move","target":PC,"TargetDN":"altéré"});
        let data = d.present(move_plan());
        assert_eq!(data["AlreadyThere"], false);
        assert!(d.take_plan(&req).is_err());
        d.present(move_plan());
        assert!(d
            .question(&json!({"action":"Move","target":"autre"}))
            .is_err());
        assert!(d.question(&json!({"action":"Rename","target":PC})).is_err());
        let q = d.question(&req).unwrap();
        assert!(q.contains("990_AB") && !q.contains("altéré"));
        assert_eq!(d.take_plan(&req).unwrap(), move_plan());
        assert!(d.take_plan(&req).is_err());
        d.present(move_plan());
        d.question(&req).unwrap();
        d.pending.as_mut().unwrap().since = Instant::now() - PLAN_LIFE;
        assert!(d.take_plan(&req).is_err());
    }
    #[test]
    fn guid_ou_parent_changes_et_virgules_echappees() {
        let mut p = move_plan();
        let mut changed = machine();
        changed.guid = [9; 16];
        assert!(p.validate(&changed, &p.change).is_err());
        changed = machine();
        changed.dn.push_str(",OU=Autre");
        assert!(p.validate(&changed, &p.change).is_err());
        let mut ou = unit("990_AB");
        ou.guid = [9; 16];
        assert!(p.validate(&machine(), &Change::Move(ou.clone())).is_err());
        p.machine.dn = format!(r"CN=Poste\, A,{}", ou.dn);
        assert_eq!(p.preview()["AlreadyThere"], true);
        let mut d = Directory::default();
        d.present(p);
        assert!(d.question(&json!({"action":"Move","target":PC})).is_err());
    }
    #[test]
    fn renommage_exige_un_compte_de_domaine() {
        let mut d = Directory::default();
        let mut plan = move_plan();
        plan.change = Change::Rename {
            name: "PC-NEW".into(),
            follow: None,
        };
        let req = json!({"action":"Rename","target":PC,"newName":"FORGE"});
        d.present(plan);
        assert!(d.question(&req).is_err());
        d.account = Some(Credential {
            user: "WXDEMO\\tech".into(),
            password: Zeroizing::new("fictif".into()),
        });
        let q = d.question(&req).unwrap();
        assert!(q.contains("PC-NEW") && !q.contains("FORGE"));
        d.clear_plans();
        assert!(d.take_plan(&req).is_err());
    }

    #[test]
    fn pesto_racines_alias_perimetre_et_ambiguite() {
        let lab0 = unit("Exempleville_AB");
        let annexe = Unit {
            dn: format!("OU=Centre_AB,{ANNEXE}"),
            ..unit("Centre_AB")
        };
        let staging = Unit {
            dn: STAGING.into(),
            ..unit("Staging")
        };
        let mut units = vec![lab0.clone(), annexe.clone(), unit(PROD), staging.clone()];
        let nested = Unit {
            dn: format!("OU=Interne_ER,{}", lab0.dn),
            ..unit("Interne_ER")
        };
        units.push(nested.clone());
        assert_eq!(site(&nested), None);
        assert!(destination("AB", units.clone(), "").is_err());
        assert_eq!(
            destination("AB", units.clone(), &annexe.dn).unwrap(),
            annexe
        );
        assert!(destination("PR", units.clone(), &lab0.dn).is_err());
        assert_eq!(destination("PR", units.clone(), "").unwrap(), staging);
        assert!(destination(
            "PR",
            units.clone(),
            &format!("OU=Staging,OU=Autre,{PARENT}")
        )
        .is_err());
        assert!(destination("AB", units.clone(), "*)(objectClass=*)").is_err());
        let data = naming(
            units,
            vec![
                (PC.into(), machine().dn),
                ("S990001ERa5b000".into(), format!("CN=poste,{}", nested.dn)),
            ],
        );
        assert_eq!(data["Sites"], json!(["AB", "PR"]));
        assert_eq!(data["Services"], json!(["123", "A5B"]));
        let details = data["SiteDetails"].as_array().unwrap();
        assert_eq!(
            details
                .iter()
                .find(|r| r["Area"] == "DEMO" && r["Code"] == "AB")
                .unwrap()["Services"],
            json!(["123", "A5B"])
        );
        assert_eq!(
            details.iter().find(|r| r["Area"] == "Annexe").unwrap()["Services"],
            json!(["123"])
        );
        assert_eq!(data["PreprodService"], "808");
        assert_eq!(data["Types"].as_array().unwrap().len(), 3);
    }
    #[test]
    fn pesto_noms_inedits_et_anciens_numeros() {
        let req = json!({"kind":"v","site":"ab","service":"7Zx"});
        let Proposed::Prefix(prefix) = candidate("PC-OLD", &req).unwrap() else {
            panic!()
        };
        assert_eq!(prefix, "V990001AB7ZX");
        assert_eq!(first_free(&prefix, &[]).unwrap(), "V990001AB7ZX001");
        for bad in [
            json!({"kind":"P1","site":"ab","service":"Z12"}),
            json!({"kind":"X","site":"ab","service":"Z12"}),
            json!({"kind":"P","site":"a2","service":"Z12"}),
            json!({"kind":"P","site":"ab","service":"Z*2"}),
            json!({"manual":true,"newName":"V990001AB7ZX000"}),
            json!({"manual":true,"newName":"PC-NEW","moveOnRename":true}),
        ] {
            assert!(candidate(PC, &bad).is_err());
        }
        assert_eq!(codes("V990001AB7ZX000"), Some(("AB", "7ZX")));
        assert_eq!(
            requested_site("LEGACY", &json!({"site":"er"})).unwrap(),
            "ER"
        );
    }
    #[test]
    fn pesto_meme_site_conserve_sous_ou_et_accord_explicite() {
        let from = unit("Centre_AB");
        let to = unit("Centre_ER");
        let mut m = machine();
        m.dn = format!("CN={PC},OU=Equipe,{}", from.dn);
        let req = json!({"moveOnRename":true});
        let unchanged =
            rename_change(PC, &m, "S990001AB987004".into(), &req, vec![from.clone()]).unwrap();
        assert!(matches!(unchanged, Change::Rename { follow: None, .. }));
        let new = "V990001ER1AB006";
        let alone = rename_change(PC, &m, new.into(), &json!({}), vec![to.clone()]).unwrap();
        assert!(matches!(alone, Change::Rename { follow: None, .. }));
        let change = rename_change(PC, &m, new.into(), &req, vec![to.clone()]).unwrap();
        let plan = Plan {
            target: PC.into(),
            machine: m.clone(),
            change,
        };
        let preview = plan.preview();
        assert_eq!(preview["SourceSite"], "AB");
        assert_eq!(preview["TargetSite"], "ER");
        assert_eq!(preview["MoveAfterRename"], true);
        assert_eq!(preview["TargetDN"], to.dn);
        let mut d = Directory::default();
        d.account = Some(Credential {
            user: "WXDEMO\\tech".into(),
            password: Zeroizing::new("fictif".into()),
        });
        d.present(plan.clone());
        let req2 = json!({"action":"Rename","target":PC,"siteDN":"modifié","newName":"inattendu"});
        let q = d.question(&req2).unwrap();
        assert!(q.contains(new) && q.contains(&to.dn) && !q.contains("modifié"));
        assert_eq!(d.take_plan(&req2).unwrap(), plan);
        let same = rename_change("LEGACY", &m, "S990001AB987004".into(), &req, vec![from]).unwrap();
        assert!(matches!(same, Change::Rename { follow: None, .. }));
        assert!(rename_change("LEGACY", &machine(), new.into(), &req, vec![to.clone()]).is_err());
        m.dn = format!("CN={PC},{}", to.dn);
        let changed = rename_change(PC, &m, new.into(), &req, vec![to]).unwrap();
        let already = Plan {
            machine: m,
            change: changed,
            ..plan
        };
        assert_eq!(already.preview()["AlreadyThere"], true);
        assert!(already.move_after_rename().is_none());
    }
    #[test]
    fn pesto_controle_identite_et_issue_partielle() {
        let m = machine();
        let mut outside = m.clone();
        outside.dn = format!(r"CN={PC},OU=Autre\,{PARENT}");
        assert!(outside.check(PC, false).is_err());
        outside.dn = format!("CN={PC},OU=Autre,DC=wxdemo,DC=local");
        assert!(outside.check(PC, true).is_err());
        let new = "V990001ER1AB006";
        let mut after = Machine {
            dn: format!("CN={new},{}", m.parent().unwrap()),
            dns: format!("{new}.{DOMAIN}"),
            ..m.clone()
        };
        assert!(m.renamed(&after, new));
        after.guid = [5; 16];
        assert!(!m.renamed(&after, new));
        after.guid = m.guid;
        after.dns = m.dns.clone();
        assert!(!m.renamed(&after, new));
        after.dns = format!("{new}.{DOMAIN}");
        after.dn = format!("CN={new},{STAGING}");
        assert!(!m.renamed(&after, new));
        assert_eq!(
            rename_receipt(new, RenameStatus::Pending { movement: true })["Partial"],
            true
        );
        let receipt = rename_receipt(new, RenameStatus::MoveFailed("Accès refusé.".into()));
        assert_eq!(receipt["Partial"], true);
        assert_eq!(receipt["Confirmed"], true);
        assert_eq!(receipt["Moved"], false);
        assert!(field(&receipt, "message").contains("Accès refusé."));
        assert_eq!(
            rename_receipt(new, RenameStatus::Confirmed)["Partial"],
            false
        );
        assert_eq!(rename_receipt(new, RenameStatus::Moved)["Moved"], true);
    }
}
