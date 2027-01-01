//! Horloge de la console, celle du système. Pendant les essais, le domaine
//! fictif peut l’avancer pour atteindre une échéance sans attendre.
#[cfg(not(test))]
pub(crate) use std::time::Instant;
#[cfg(not(test))]
pub(crate) fn utc() -> time::OffsetDateTime {
    time::OffsetDateTime::now_utc()
}
/// Instant écrit en UTC, à la seconde.
pub(crate) fn iso(t: time::OffsetDateTime) -> String {
    let t = t.to_offset(time::UtcOffset::UTC);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        t.year(),
        u8::from(t.month()),
        t.day(),
        t.hour(),
        t.minute(),
        t.second()
    )
}
#[cfg(test)]
pub(crate) use essais::{avancer, remettre, utc, Instant};

#[cfg(test)]
mod essais {
    use std::{
        cell::Cell,
        ops::{Add, Sub, SubAssign},
        time::{Duration, Instant as Reel},
    };
    thread_local! { static AVANCE: Cell<Duration> = const { Cell::new(Duration::ZERO) }; }

    /// Chaque essai a son fil, donc sa propre horloge.
    pub(crate) fn avancer(duree: Duration) {
        AVANCE.set(AVANCE.get() + duree);
    }
    pub(crate) fn remettre() {
        AVANCE.set(Duration::ZERO);
    }
    pub(crate) fn utc() -> time::OffsetDateTime {
        time::OffsetDateTime::now_utc() + AVANCE.get()
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub(crate) struct Instant(Reel);
    impl Instant {
        pub(crate) fn now() -> Self {
            Self(Reel::now() + AVANCE.get())
        }
        pub(crate) fn elapsed(&self) -> Duration {
            Self::now().saturating_duration_since(*self)
        }
        pub(crate) fn saturating_duration_since(&self, avant: Self) -> Duration {
            self.0.saturating_duration_since(avant.0)
        }
        pub(crate) fn checked_duration_since(&self, avant: Self) -> Option<Duration> {
            self.0.checked_duration_since(avant.0)
        }
        pub(crate) fn checked_add(&self, duree: Duration) -> Option<Self> {
            self.0.checked_add(duree).map(Self)
        }
        pub(crate) fn checked_sub(&self, duree: Duration) -> Option<Self> {
            self.0.checked_sub(duree).map(Self)
        }
    }
    impl Add<Duration> for Instant {
        type Output = Self;
        fn add(self, duree: Duration) -> Self {
            Self(self.0 + duree)
        }
    }
    impl Sub<Duration> for Instant {
        type Output = Self;
        fn sub(self, duree: Duration) -> Self {
            Self(self.0 - duree)
        }
    }
    impl SubAssign<Duration> for Instant {
        fn sub_assign(&mut self, duree: Duration) {
            self.0 -= duree;
        }
    }
    #[test]
    fn le_temps_avance_sur_un_seul_fil() {
        let depart = Instant::now();
        avancer(Duration::from_secs(3600));
        assert!(depart.elapsed() >= Duration::from_secs(3600));
        std::thread::spawn(move || assert!(depart.elapsed() < Duration::from_secs(3600)))
            .join()
            .unwrap();
        remettre();
        assert!(depart.elapsed() < Duration::from_secs(3600));
    }
}
