//! Relevé gardé sur ce PC : la session le confie au coffre, puis le rouvre quand le
//! serveur ne répond pas. Il s’affiche alors comme un relevé périmé, sans client ni
//! droits. Rien ne s’écrit d’après lui.
use super::*;
use crate::{
    http::cause::Cause,
    releves::{self, Releve},
};

/// Refus où le serveur n’a pas répondu. Un compte refusé n’ouvre jamais un relevé.
const MUET: &[&str] = &["network", "timeout", "dns", "tls", "server", "unreadable"];
const ABSENT: &str = "Aucun relevé gardé sur ce PC pour ce serveur et ce compte.";

/// Ce qu’une connexion sans réponse propose à la place du serveur. Hors du réseau du
/// domaine, Windows peut refuser le ticket avant toute demande au serveur.
pub(super) fn offrir(server: &str, user: &str, cause: &str, sans_demande: bool) -> Option<Value> {
    if !MUET.contains(&cause) && !(sans_demande && cause == "kerberos") {
        return None;
    }
    match releves::chercher(server, user) {
        Ok(r) => {
            r.map(|r| json!({"stamp":r.stamp,"count":r.hosts.len(),"server":r.server,"user":r.user}))
        }
        Err(e) => Some(json!({"error":e})),
    }
}
impl Session {
    /// Relevé affiché, s’il peut être gardé : lu en entier, à jour et non vide.
    pub(crate) fn a_garder(&self) -> Option<Releve> {
        let bon = self.complet && self.transport.is_some() && self.releve() && !self.perime();
        (bon && !self.hosts.is_empty()).then(|| Releve {
            server: self.server.clone(),
            user: self.user.clone(),
            stamp: self.stamp.clone(),
            hosts: self.sans_mise_de_cote(),
        })
    }
    /// Afficher le relevé gardé pour ce serveur et ce compte, sans rien lire ailleurs.
    pub(super) fn ouvrir_conserve(&mut self, input: &Value) -> Result<Value, String> {
        if self.releve() {
            return Err("Un relevé est déjà affiché. Fermez-le d’abord.".into());
        }
        self.decouvrir()?;
        if input["server"] != self.server {
            return Err(ABSENT.into());
        }
        let garde = releves::chercher(&self.server, string(&input["user"]))?.ok_or(ABSENT)?;
        self.user = garde.user;
        let mut data = json!({"hosts":*garde.hosts,"server":self.server,"user":self.user,
            "stamp":garde.stamp,"warning":""});
        self.installer(&mut data)?;
        self.dater(Cause::of("kept"), "");
        self.completer(&mut data);
        // L’évolution de la session date un relevé de son affichage. Celui-ci vient d’un
        // autre jour : il n’y entre pas, et la première lecture ne se compare pas à lui.
        self.inventory = Inventory::default();
        data["insights"]["history"] = json!([]);
        Ok(data)
    }
    /// Relevé d’un jour précédent, à comparer à celui qui est affiché.
    pub(crate) fn veille(&self) -> Result<Value, String> {
        self.identity()?;
        if !self.releve() {
            return Err("Aucun relevé affiché.".into());
        }
        Ok(
            match releves::precedent(&self.server, &self.user, &self.stamp)? {
                Some(r) => {
                    let mut hosts = r.hosts.to_vec();
                    annoter(&mut hosts);
                    json!({"stamp":r.stamp,"count":hosts.len(),"hosts":hosts})
                }
                None => json!({"hosts":null,"days":crate::prefs::keep_days(None)?}),
            },
        )
    }
    /// Résumés par jour. La copie en lecture porte ce que vaut le relevé affiché.
    pub(crate) fn resumes(&self, v: &Value) -> Result<Value, String> {
        crate::resumes::run(
            v,
            &crate::resumes::Affiche {
                server: &self.server,
                user: &self.user,
                stamp: &self.stamp,
                hosts: &self.hosts,
                complet: self.complet && v["revision"] == self.revision,
            },
        )
    }
    /// Choisir la durée, puis garder tout de suite le relevé affiché.
    pub(super) fn regler_conservation(&self, v: &Value) -> Result<Value, String> {
        let jours = (v["days"].as_u64().and_then(|n| u8::try_from(n).ok()))
            .ok_or("Choisissez une durée de conservation.")?;
        releves::regler(jours)?;
        let garde = self
            .a_garder()
            .filter(|_| jours > 0)
            .map(|r| releves::garder(&r));
        let mut etat = releves::etat()?;
        match garde {
            Some(Err(e)) => etat["warning"] = json!(e),
            Some(Ok(_)) => etat["kept"] = json!(true),
            None => (),
        }
        Ok(etat)
    }
}
