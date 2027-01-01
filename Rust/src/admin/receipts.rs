//! Un marqueur opaque par couple poste/paquet avant la première émission.
//! Seule une relecture explicite conforme ou un non-envoi certain le retire.
//! Jamais de cible, de version, de nom de compte ou d'historique en clair.
use super::campaign::State;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use ring::digest::{digest, SHA256};
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

type Book = BTreeMap<String, u64>;
const LIFE: u64 = 7 * 24 * 3600 * 1_000_000_000;
const LIMIT: usize = 1600;
const ERROR:&str="Reçus de campagne indisponibles ou saturés. Relisez les étapes précédentes dans WAPT. Aucune reprise automatique.";

pub(super) fn key(server: &str, user: &str, uuid: &str, name: &str) -> String {
    let identity = serde_json::json!([
        server,
        user,
        uuid.to_ascii_lowercase(),
        name.to_ascii_lowercase()
    ]);
    URL_SAFE_NO_PAD.encode(digest(&SHA256, identity.to_string().as_bytes()))
}

fn edit<T>(f: impl FnOnce(&mut Book, u64) -> Result<T, String>) -> Result<T, String> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| ERROR)?
        .as_nanos() as u64;
    crate::prefs::update_receipts(|book| {
        prune(book, now);
        f(book, now)
    })
    .map_err(|_| ERROR.into())
}
/// Contenu de ces reçus pour les données locales. Chacun attend une relecture :
/// aucun ne s’efface à la main, il part relu dans WAPT ou au bout de sept jours.
#[cfg(any(windows, test))]
pub(crate) fn stock(text: &str) -> Option<crate::local::Stock> {
    let mut book: Book = serde_json::from_str(text).ok()?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_nanos() as u64;
    prune(&mut book, now);
    Some(crate::local::Stock {
        held: book.len(),
        last: book.values().max().map(|t| t / 1_000_000_000),
        rest: serde_json::to_string(&book).ok()?,
        ..Default::default()
    })
}

fn prune(book: &mut Book, now: u64) {
    book.retain(|_, t| now.saturating_sub(*t) < LIFE);
}

fn claim(book: &mut Book, now: u64, ids: &[String], states: &[State]) -> Result<u64, String> {
    let pending = ids
        .iter()
        .zip(states)
        .filter(|(_, s)| s.eligible())
        .map(|(k, _)| k)
        .collect::<Vec<_>>();
    if ids.len() != states.len()
        || pending.is_empty()
        || pending.len() + book.len() > LIMIT
        || pending.iter().any(|k| book.contains_key(*k))
    {
        return Err(ERROR.into());
    }
    for k in pending {
        book.insert(k.clone(), now);
    }
    Ok(now)
}
/// Les envois directs restent indépendants du panier, sans permettre de
/// rejouer une demande de campagne dont le résultat est inconnu.
pub(super) fn unresolved(mut keys: impl Iterator<Item = String>) -> Result<bool, String> {
    edit(|book, _| Ok(!book.is_empty() && keys.any(|key| book.contains_key(&key))))
}

pub(super) fn reserve(ids: &[String], states: &[State]) -> Result<u64, String> {
    edit(|book, now| claim(book, now, ids, states))
}
fn reconcile(book: &mut Book, ids: &[String], states: &mut [State]) {
    for (key, s) in ids.iter().zip(states) {
        if *s == State::Verified {
            book.remove(key);
        } else if book.contains_key(key) && !matches!(*s, State::Accepted | State::Failed) {
            *s = State::Unknown
        }
    }
}
pub(super) fn review(ids: &[String], states: &mut [State]) -> Result<(), String> {
    edit(|book, _| {
        if ids.len() != states.len() {
            return Err(ERROR.into());
        }
        reconcile(book, ids, states);
        Ok(())
    })
}
/// Un échec examiné et repris : son reçu ne retient plus ce poste.
pub(super) fn forget(id: &str) -> Result<(), String> {
    edit(|book, _| {
        book.remove(id);
        Ok(())
    })
}
pub(super) fn release(
    ids: &[String],
    states: &[State],
    stamp: u64,
    not_launched: bool,
) -> Result<(), String> {
    edit(|book, _| {
        for (k, s) in ids.iter().zip(states) {
            if (not_launched || *s == State::Skipped) && book.get(k) == Some(&stamp) {
                book.remove(k);
            }
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crash_recovery_is_scoped_and_never_replays_unknown() {
        let ids = [
            key("one", "reader", "uuid-a", "tool"),
            key("one", "reader", "uuid-b", "tool"),
        ];
        assert_ne!(ids[0], key("two", "reader", "uuid-a", "tool"));
        assert_ne!(ids[0], key("one", "other", "uuid-a", "tool"));
        assert_eq!(ids[0], key("one", "reader", "UUID-A", "TOOL"));
        let mut book = Book::new();
        let mut states = [State::Ready, State::Ready];
        claim(&mut book, 10, &ids, &states).unwrap();
        assert!(claim(&mut book, 11, &ids, &states).is_err());
        let saved = serde_json::to_string(&book).unwrap();
        assert!(!saved.contains("uuid-a") && !saved.contains("reader"));
        book = serde_json::from_str(&saved).unwrap();
        reconcile(&mut book, &ids, &mut states);
        assert_eq!(states, [State::Unknown, State::Unknown]);
        states[0] = State::Verified;
        reconcile(&mut book, &ids, &mut states);
        assert!(!book.contains_key(&ids[0]) && book.contains_key(&ids[1]));
        assert!(claim(&mut book, 12, &ids, &states).is_err());
        prune(&mut book, 9); // Un recul de l'horloge ne lève jamais une réserve.
        assert_eq!(book.len(), 1);
        prune(&mut book, 10 + LIFE);
        assert!(book.is_empty());
    }
    #[test]
    fn bounded_book_never_evicts_an_unresolved_marker() {
        let ids = (0..LIMIT)
            .map(|i| key("one", "reader", &i.to_string(), "tool"))
            .collect::<Vec<_>>();
        let mut book = Book::new();
        claim(&mut book, 1, &ids, &vec![State::Ready; LIMIT]).unwrap();
        assert!(claim(&mut book, 2, &["new".into()], &[State::Ready]).is_err());
        assert_eq!(book.len(), LIMIT);
    }
}
