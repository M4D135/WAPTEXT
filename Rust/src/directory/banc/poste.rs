//! Poste fictif, à la place des appels Win32 de `system.rs` : carnet de
//! comptes en mémoire, identité empruntée et verrous. Aucun registre, aucune
//! protection DPAPI, aucune connexion réseau. Sans annuaire installé, chaque
//! service se comporte comme un poste hors domaine.
use super::banc::annuaire::{self, empreinte};
use super::*;
use std::cell::RefCell;

/// Secret des comptes du domaine fictif. Il n’ouvre rien d’autre.
pub(super) const SESAME: &str = "valeur-fictive";
const MARQUE: &str = "enveloppe fictive du poste d’essai · ";
const ERROR: &str = "Profil Windows inaccessible. Aucun compte modifié.";
const BUSY: &str = "Opération déjà en cours. Réessayez.";

#[derive(Default)]
struct Poste {
    carnet: String,
    occupes: BTreeSet<String>,
    numero: u32,
}
thread_local! { static POSTE: RefCell<Poste> = Default::default(); }

/// Simuler une autre fenêtre qui garde un verrou.
pub(super) fn occuper(kind: &str, oui: bool) {
    POSTE.with_borrow_mut(|p| {
        if oui {
            p.occupes.insert(kind.into());
        } else {
            p.occupes.remove(kind);
        }
    });
}
pub(super) struct Guard;
pub(super) fn lock(kind: &str) -> Result<Guard> {
    if !matches!(kind, "Desk" | "Accounts" | "Rename" | "Move") {
        return Err(ERROR.into());
    }
    if POSTE.with_borrow(|p| p.occupes.contains(kind)) {
        return Err(BUSY.into());
    }
    Ok(Guard)
}
pub(super) fn read_book() -> Result<String> {
    Ok(POSTE.with_borrow(|p| p.carnet.clone()))
}
pub(super) fn write_book(entries: &[Value]) -> Result<()> {
    let book = json!({"Version":1,"Entries":entries}).to_string();
    POSTE.with_borrow_mut(|p| p.carnet = book);
    Ok(())
}
pub(super) fn new_id() -> Result<String> {
    let n = POSTE.with_borrow_mut(|p| {
        p.numero += 1;
        p.numero
    });
    Ok(empreinte(&format!("compte {n}"))
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}
pub(super) fn protect(password: &str) -> Result<String> {
    if !annuaire::present() {
        return Err(ERROR.into());
    }
    // Le carnet exige la longueur d’un contenu protégé par Windows.
    Ok(MARQUE
        .bytes()
        .chain(password.bytes())
        .map(|b| format!("{b:02x}"))
        .collect())
}
pub(super) fn unprotect(encoded: &str) -> Result<Zeroizing<String>> {
    let raw = (0..encoded.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(encoded.get(i..i + 2)?, 16).ok())
        .collect::<Option<Vec<_>>>()
        .ok_or(ERROR)?;
    String::from_utf8(raw)
        .ok()
        .and_then(|s| s.strip_prefix(MARQUE).map(str::to_owned))
        .map(Zeroizing::new)
        .ok_or_else(|| ERROR.into())
}
pub(super) fn delegated(_: &[u8]) -> Result<Zeroizing<String>> {
    Err("Windows a refusé la lecture protégée LAPS. Vérifiez la délégation et la connexion au domaine.".into())
}
fn reconnu(c: &Credential) -> bool {
    let court = c.user.rsplit_once('\\').map_or(c.user.as_str(), |(_, n)| n);
    let court = court.split_once('@').map_or(court, |(n, _)| n);
    c.password.as_str() == SESAME && annuaire::avec(|a| a.compte(court).is_some())
}
pub(super) fn check(c: &Credential) -> Result<()> {
    if annuaire::present() && reconnu(c) {
        Ok(())
    } else {
        Err("Connexion Windows refusée (1326). Vérifiez le compte et l’accès au domaine.".into())
    }
}
pub(super) fn windows_user() -> String {
    if annuaire::present() {
        annuaire::avec(|a| a.session.clone())
    } else {
        String::new()
    }
}
/// Comme sur Windows, un mauvais secret n’est découvert qu’au contact de
/// l’annuaire. L’identité empruntée ne survit pas à l’opération.
pub(super) fn with_user<T: Send>(
    credential: Option<&Credential>,
    run: impl FnOnce() -> Result<T> + Send,
) -> Result<T> {
    let Some(c) = credential.filter(|_| annuaire::present()) else {
        return run();
    };
    let nom = if reconnu(c) {
        c.user.clone()
    } else {
        "identité refusée".into()
    };
    annuaire::avec(|a| a.emprunt = Some(nom));
    let result = run();
    annuaire::avec(|a| a.emprunt = None);
    result
}
/// Windows change le nom de l’objet et ses deux noms de machine en un seul geste.
pub(super) fn rename(m: &Machine, _: &str, new: &str, c: &Credential) -> Result<()> {
    let parent = split_dn(&m.dn).ok_or(ERROR)?.1;
    let code = annuaire::avec(|a| {
        let code = a.deplacer(&c.user, &m.dn, &format!("CN={new}"), parent);
        let dn = format!("CN={new},{parent}");
        if a.trouver(&dn) == Some(m.guid) {
            a.poser(&dn, "sAMAccountName", &[&format!("{new}$")]);
            a.poser(&dn, "dNSHostName", &[&format!("{new}.wxdemo.local")]);
        }
        code
    });
    if code == 0 {
        Ok(())
    } else {
        Err("Windows n’a pas confirmé le renommage.".into())
    }
}
