//! Relevé périmé. Une session expirée, une relecture ratée ou un relevé gardé sur
//! ce PC laissent les fiches à l’écran, datées. Rien ne s’écrit d’après elles
//! avant une relecture réussie. Seul ce module pose et lève cet état.
use super::*;
use crate::{clock, http::cause::Cause};

/// Refus de toute écriture et de toute préparation qui partent du relevé.
pub(crate) const PERIME: &str = "Relevé périmé. Relisez le parc avant d’agir.";

pub(super) struct Perime {
    cause: Cause,
    motif: String,
    /// Rang de la lecture qui a échoué. Un relevé lu avant elle ne la dément pas.
    rang: u64,
}

impl Session {
    /// Un relevé est affiché, à jour ou non.
    pub(super) fn releve(&self) -> bool {
        self.revision != 0 && !self.user.is_empty()
    }
    pub(crate) fn perime(&self) -> bool {
        self.perime.is_some()
    }
    /// Relevé sans session. Seule une connexion peut le remplacer.
    pub(crate) fn suspendue(&self) -> bool {
        self.perime() && self.transport.is_none()
    }
    /// La session est perdue, pas ce qu’elle a lu. Seul ce qui sert à consulter est
    /// repris : ni client, ni droits, ni préparation. Sans relevé, ou si la fonction
    /// est coupée, il ne reste rien, comme après une déconnexion.
    pub(crate) fn suspendre(&mut self, cause: Cause, motif: &str) {
        let avant = std::mem::take(self);
        let garde = avant.releve() && !avant.ecran_off;
        (self.sends_off, self.ecran_off) = (avant.sends_off, avant.ecran_off);
        if garde {
            *self = Self {
                seal: avant.seal,
                server: avant.server,
                user: avant.user,
                windows_user: avant.windows_user,
                hosts: avant.hosts,
                revision: avant.revision,
                stamp: avant.stamp,
                inventory: avant.inventory,
                ordre: avant.ordre,
                recent: avant.recent,
                attente: avant.attente,
                sends_off: avant.sends_off,
                perime: Some(Perime { cause, motif: motif.into(), rang: 0 }),
                ..Self::default()
            };
        }
    }
    /// La session reste ouverte, mais le parc n’a pas pu être relu. Ce qui était
    /// préparé d’après l’ancien relevé n’est plus envoyable.
    pub(crate) fn vieillir(&mut self, cause: Cause, motif: &str, rang: u64) {
        // Une lecture plus récente a réussi : celle-ci ne dit plus rien.
        if !self.releve() || self.ecran_off || rang < self.recent {
            return;
        }
        self.invalidate_deployment();
        self.cancel_plans();
        self.purge = None;
        self.perime = Some(Perime { cause, motif: motif.into(), rang });
    }
    /// Relevé d’un autre moment, affiché tel quel : il est périmé dès l’ouverture.
    pub(super) fn dater(&mut self, cause: Cause, motif: &str) {
        self.perime = Some(Perime { cause, motif: motif.into(), rang: 0 });
    }
    /// Un relevé accepté lève l’état, sauf s’il a été lu avant l’échec.
    pub(super) fn rajeunir(&mut self, rang: u64) {
        if self.perime.as_ref().is_some_and(|p| p.rang <= rang) {
            (self.perime, self.attente) = (None, None);
        }
    }
    /// Relecture du parc interrompue sans réponse du serveur ni du technicien.
    pub(crate) fn interrompre(&mut self, motif: &str) -> Value {
        self.vieillir(Cause::default(), motif, self.ordre);
        let mut refus = json!({"error":motif,"closed":false});
        self.marquer(&mut refus);
        refus
    }
    /// Suite d’une demande refusée en entier, quand le serveur n’a rien fermé.
    /// `ouverte` dit si une session existait avant elle.
    pub(super) fn retomber(&mut self, ouverte: bool, op: &str, motif: &str, arret: bool) {
        if ouverte && self.transport.is_some() {
            if op == "hosts" && !arret {
                self.vieillir(Cause::default(), motif, self.ordre);
            }
        } else if let Some(p) = self.perime.take().filter(|_| self.releve()) {
            // Connexion ratée. Le relevé reste, avec sa première cause.
            self.suspendre(p.cause, &p.motif);
        } else {
            *self = Self::default();
        }
    }
    /// Relire le profil avant une connexion. Le relevé périmé reste si le serveur et
    /// le profil sont les mêmes. Un profil illisible un instant ne prouve rien.
    pub(super) fn decouvrir(&mut self) -> Result<Value, String> {
        let avant = std::mem::take(self);
        (self.sends_off, self.ecran_off) = (avant.sends_off, avant.ecran_off);
        let lu = self.lire_profil();
        let change = avant.check().is_err_and(|e| e == PROFILE_CHANGED);
        if avant.suspendue() && !change && (lu.is_err() || self.server == avant.server) {
            *self = avant;
        }
        lu
    }
    fn lire_profil(&mut self) -> Result<Value, String> {
        let config = profile::init()?;
        self.server = string(&config["server"]).trim_end_matches('/').to_owned();
        if self.server.is_empty() {
            return Err(NO_SERVER.into());
        }
        self.windows_user = user();
        self.seal = profile::snapshot()?;
        Ok(config)
    }
    /// Le relevé d’un autre compte disparaît avant toute lecture du nouveau.
    pub(super) fn changer_de_compte(&mut self, compte: &str) {
        if self.user.to_lowercase() != compte.to_lowercase() {
            (self.hosts, self.revision) = (Fiches::default(), 0);
            (self.inventory, self.perime) = (Inventory::default(), None);
            self.stamp.clear();
            self.attente = None;
            self.aside.clear();
        }
        self.user = compte.into();
    }

    /// Refus d’une lecture, session ouverte. Une relecture du parc ratée rend le
    /// relevé affiché périmé. Les autres ne disent rien de lui.
    pub(super) fn refuser(&mut self, op: &str, rang: u64, motif: String, cause: Cause) -> Value {
        if let Some(secondes) = cause.wait.filter(|_| !self.ecran_off) {
            self.attente = Some(clock::Instant::now() + Duration::from_secs(secondes.into()));
        }
        let mut refus = json!({"error":motif,"closed":false});
        decrire(&mut refus, cause);
        if op == "hosts" {
            self.vieillir(cause, &motif, rang);
            self.marquer(&mut refus);
        }
        refus
    }
    /// Secondes encore demandées par le serveur avant une nouvelle lecture.
    fn reste(&self) -> Option<u64> {
        let reste = self.attente?.checked_duration_since(clock::Instant::now())?;
        Some(reste.as_secs() + u64::from(reste.subsec_nanos() > 0)).filter(|n| *n > 0)
    }
    /// Réponse d’attente. Rien ne part vers le serveur avant le délai qu’il a fixé,
    /// ni d’un raccourci, ni d’une actualisation automatique.
    pub(super) fn patienter(&self) -> Option<Value> {
        let n = self.reste()?;
        let duree = if n < 60 {
            format!("{n} s")
        } else {
            format!("{} min {:02} s", n / 60, n % 60)
        };
        Some(json!({"error":format!("Le serveur WAPT demande d’attendre encore {duree}."),
            "closed":false,"cause":"limited","retryAfter":n}))
    }
    /// Dire à la page que ses fiches sont périmées : leur heure, la cause, le délai
    /// demandé et si la session est encore ouverte.
    pub(crate) fn marquer(&self, reponse: &mut Value) {
        if let Some(p) = &self.perime {
            let mut etat = json!({"stamp":self.stamp,"reason":p.motif,"open":self.transport.is_some()});
            decrire(&mut etat, Cause { wait: None, ..p.cause });
            if let Some(n) = self.reste() {
                etat["retryAfter"] = json!(n);
            }
            reponse["stale"] = etat;
        }
    }
}
#[cfg(all(test, not(windows)))]
mod tests;
