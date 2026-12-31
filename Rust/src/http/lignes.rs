//! Postes déjà reçus pendant une lecture du parc. Chaque fiche porte une clé
//! « uuid » : elle se compte au fil des octets, avant la fin de la réponse.
use std::{
    cell::RefCell,
    io::{self, Read},
    time::{Duration, Instant},
};

const CLE: &[u8] = b"\"uuid\":";
const RYTHME: Duration = Duration::from_millis(250);
type Annonce = Box<dyn FnMut(usize)>;
thread_local! {
    static SUIVI: RefCell<Option<Annonce>> = const { RefCell::new(None) };
}

/// Annoncer les postes reçus par ce fil pendant `travail`.
pub(crate) fn suivre<T>(annonce: impl FnMut(usize) + 'static, travail: impl FnOnce() -> T) -> T {
    // Une panique ne laisse pas l’annonce à la lecture suivante.
    struct Fin;
    impl Drop for Fin {
        fn drop(&mut self) {
            SUIVI.set(None)
        }
    }
    SUIVI.set(Some(Box::new(annonce)));
    let _fin = Fin;
    travail()
}
pub(super) fn suivi() -> bool {
    SUIVI.with_borrow(Option::is_some)
}

pub(super) struct Compte<R> {
    source: R,
    rang: usize,
    lignes: usize,
    rythme: Duration,
    dit: Instant,
}
impl<R: Read> Compte<R> {
    pub(super) fn new(source: R) -> Self {
        Self {
            source,
            rang: 0,
            lignes: 0,
            rythme: RYTHME,
            dit: Instant::now(),
        }
    }
}
impl<R: Read> Read for Compte<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.source.read(buf)?;
        let avant = self.lignes;
        for &octet in &buf[..n] {
            // La clé peut être coupée entre deux morceaux.
            self.rang = if octet == CLE[self.rang] {
                self.rang + 1
            } else {
                usize::from(octet == CLE[0])
            };
            if self.rang == CLE.len() {
                (self.rang, self.lignes) = (0, self.lignes + 1);
            }
        }
        if self.lignes > avant && self.dit.elapsed() >= self.rythme {
            self.dit = Instant::now();
            SUIVI.with_borrow_mut(|s| s.as_mut().map(|dire| dire(self.lignes)));
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{rc::Rc, str};

    /// Une réponse servie par morceaux de quelques octets.
    struct Morceaux<'a>(&'a [u8], usize);
    impl Read for Morceaux<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let n = self.1.min(self.0.len()).min(buf.len());
            buf[..n].copy_from_slice(&self.0[..n]);
            self.0 = &self.0[n..];
            Ok(n)
        }
    }

    #[test]
    fn chaque_fiche_compte_une_fois_meme_coupee() {
        let texte = r#"{"result":[{"uuid":"A","host_uuid":"x"},{"name":"\"uuid","uuid":"B"},{"uuid":null}]}"#;
        for taille in [1, 2, 3, 5, 7, 400] {
            let vus = Rc::new(RefCell::new(vec![]));
            let journal = vus.clone();
            let lu = suivre(
                move |n| journal.borrow_mut().push(n),
                || {
                    assert!(suivi());
                    let mut source = Compte::new(Morceaux(texte.as_bytes(), taille));
                    source.rythme = Duration::ZERO;
                    let mut octets = vec![];
                    source.read_to_end(&mut octets).unwrap();
                    assert_eq!(source.lignes, 3, "morceaux de {taille}");
                    octets
                },
            );
            assert_eq!(str::from_utf8(&lu).unwrap(), texte);
            // Le compte ne recule jamais et finit sur le nombre exact.
            let vus = vus.borrow();
            assert!(vus.is_sorted() && vus.last() == Some(&3), "{vus:?}");
            assert!(!suivi());
        }
    }

    #[test]
    fn une_reponse_rapide_ne_dit_rien_et_une_panique_libere_le_suivi() {
        let dits = Rc::new(RefCell::new(0));
        let journal = dits.clone();
        suivre(
            move |_| *journal.borrow_mut() += 1,
            || {
                Compte::new(&br#"[{"uuid":"A"}]"#[..])
                    .read_to_end(&mut vec![])
                    .unwrap()
            },
        );
        assert_eq!(*dits.borrow(), 0);
        let rate = std::panic::catch_unwind(|| suivre(|_| (), || panic!("lecture perdue")));
        assert!(rate.is_err() && !suivi());
    }
}
