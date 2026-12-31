//! Files de tâches des agents. Une demande acceptée attend, s’exécute, puis finit
//! et change le poste. Rien n’avance sans un ordre ou l’horloge de la console :
//! un essai lent ne voit donc jamais une tâche finir toute seule.
use super::{
    parc::{date, derniere, pose},
    *,
};
use time::{Duration, OffsetDateTime};

const ATTENTE: Duration = Duration::seconds(20);
const DUREE: Duration = Duration::seconds(40);

#[derive(Clone)]
pub(crate) struct Tache {
    pub(crate) id: u64,
    /// Action reçue, par exemple `trigger_install_packages`.
    action: String,
    paquet: String,
    version: String,
    cree: OffsetDateTime,
    debut: Option<OffsetDateTime>,
    fin: Option<OffsetDateTime>,
    progres: i64,
    journal: String,
}
impl Tache {
    fn classe(&self) -> &'static str {
        match self.action.as_str() {
            "trigger_install_packages" => "WaptPackageInstall",
            "trigger_remove_packages" => "WaptPackageRemove",
            "trigger_audit_packages" | "trigger_host_audit" => "WaptAuditPackage",
            "trigger_host_upgrade" => "WaptUpgrade",
            "trigger_host_update" => "WaptUpdate",
            _ => "WaptWUATask",
        }
    }
    pub(crate) fn titre(&self) -> String {
        format!("{} (={}) : RUNNING", self.paquet, self.version)
    }
    /// Une tâche telle que l’agent la décrit, avec ses champs que la console ne montre pas.
    fn json(&self) -> Value {
        let (id, p) = (self.id, &self.paquet);
        let description = match self.classe() {
            "WaptPackageInstall" => format!("Installation de {p} (tâche #{id})"),
            "WaptPackageRemove" => format!("Désinstallation de {p} (task #{id})"),
            "WaptAuditPackage" => format!("Audit de {p}"),
            "WaptUpgrade" => "Mise à jour des paquets installés sur la machine".into(),
            _ => "Mise à jour des paquets disponibles".into(),
        };
        let quand = |t: Option<OffsetDateTime>| t.map(date);
        json!({"id":id,"classname":self.classe(),"priority":10,"order":id,"progress":self.progres,
            "create_date":date(self.cree),"start_date":quand(self.debut),"finish_date":quand(self.fin),
            "description":description,"summary":"","runstatus":"","logs":self.journal,"result":null,
            "created_by":"pilote","force":false,"notify_user":false,"notify_server_on_finish":true})
    }
}

#[derive(Clone, Default)]
pub(crate) struct File {
    pub(crate) en_cours: Option<Tache>,
    pub(crate) attente: Vec<Tache>,
    pub(crate) finies: Vec<Tache>,
    pub(crate) erreurs: Vec<Tache>,
    pub(crate) annulees: Vec<Tache>,
}
impl File {
    pub(crate) fn json(&self) -> Value {
        let liste = |l: &[Tache]| l.iter().map(Tache::json).collect::<Vec<_>>();
        json!({"running":self.en_cours.as_ref().map(Tache::json),"pending":liste(&self.attente),
            "done":liste(&self.finies),"errors":liste(&self.erreurs),"cancelled":liste(&self.annulees),
            "upgrading":[],"last_event_id":0})
    }
}

/// Ce qu’un ordre du banc fait d’une tâche.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Etape {
    Demarrer,
    Finir,
    Echouer,
    Annuler,
}
impl Etat {
    /// Remettre une demande à l’agent. Un poste sans liaison ne la reçoit jamais.
    pub(super) fn demander(&mut self, rang: usize, action: &str, paquet: &str) -> Option<u64> {
        if !self.postes[rang].connecte {
            return None;
        }
        let id = self.numero();
        let version = derniere(&self.depot, paquet).map_or("", |p| p["version"].as_str().unwrap_or(""));
        self.postes[rang].file.attente.push(Tache {
            id,
            action: action.into(),
            paquet: paquet.into(),
            version: version.into(),
            cree: crate::clock::utc(),
            debut: None,
            fin: None,
            progres: 0,
            journal: String::new(),
        });
        Some(id)
    }
    /// Faire vivre toutes les files jusqu’à l’heure de la console.
    pub(crate) fn avancer(&mut self) {
        let maintenant = crate::clock::utc();
        for rang in 0..self.postes.len() {
            while self.postes[rang].connecte && self.echeance(rang, maintenant) {}
        }
    }
    fn echeance(&mut self, rang: usize, maintenant: OffsetDateTime) -> bool {
        let file = &mut self.postes[rang].file;
        if let Some(t) = &mut file.en_cours {
            let debut = t.debut.expect("début");
            if debut + DUREE > maintenant {
                t.progres = (maintenant - debut).whole_seconds() * 100 / DUREE.whole_seconds();
                return false;
            }
            self.etape(rang, Etape::Finir, debut + DUREE);
            return true;
        }
        let libre = file.finies.iter().chain(&file.erreurs).filter_map(|t| t.fin).max();
        let Some(t) = file.attente.first() else {
            return false;
        };
        let debut = libre.map_or(t.cree + ATTENTE, |f| f.max(t.cree + ATTENTE));
        if debut > maintenant {
            return false;
        }
        self.etape(rang, Etape::Demarrer, debut);
        true
    }
    /// Passer la première tâche du poste à l’étape voulue. Faux s’il n’y en a pas.
    pub(crate) fn etape(&mut self, rang: usize, etape: Etape, quand: OffsetDateTime) -> bool {
        let poste = &mut self.postes[rang];
        if etape == Etape::Demarrer || (etape != Etape::Annuler && poste.file.en_cours.is_none()) {
            if poste.file.en_cours.is_some() || poste.file.attente.is_empty() {
                return false;
            }
            let mut t = poste.file.attente.remove(0);
            t.debut = Some(quand);
            t.progres = 5;
            t.journal = format!("Installing {} {}", t.paquet, t.version);
            poste.file.en_cours = Some(t);
            poste.publier(quand);
            if etape == Etape::Demarrer {
                return true;
            }
        }
        let tache = poste.file.en_cours.take();
        let tache = match (tache, etape) {
            // Une annulation vise d’abord ce qui n’a pas commencé.
            (en_cours, Etape::Annuler) if !poste.file.attente.is_empty() => {
                poste.file.en_cours = en_cours;
                Some(poste.file.attente.remove(0))
            }
            (tache, _) => tache,
        };
        let Some(mut t) = tache else {
            return false;
        };
        t.fin = Some(quand);
        if etape == Etape::Annuler {
            poste.file.annulees.push(t);
            poste.publier(quand);
            return true;
        }
        let prevu = poste.echecs.iter().position(|p| *p == t.paquet);
        let echec = etape == Etape::Echouer || prevu.is_some();
        if let Some(i) = prevu {
            poste.echecs.remove(i);
        }
        t.progres = 100;
        t.journal.push_str(if echec { "\nexit code: 1603" } else { "\nexit code: 0" });
        self.appliquer(rang, &t, echec, quand);
        let file = &mut self.postes[rang].file;
        if echec { &mut file.erreurs } else { &mut file.finies }.push(t);
        self.postes[rang].publier(quand);
        true
    }
    /// Annuler une tâche par son numéro, en cours ou en attente.
    pub(super) fn annuler(&mut self, rang: usize, id: u64) {
        let quand = crate::clock::utc();
        let file = &mut self.postes[rang].file;
        let tache = if file.en_cours.as_ref().is_some_and(|t| t.id == id) {
            file.en_cours.take()
        } else {
            file.attente.iter().position(|t| t.id == id).map(|i| file.attente.remove(i))
        };
        if let Some(mut t) = tache {
            t.fin = Some(quand);
            file.annulees.push(t);
            self.postes[rang].publier(quand);
        }
    }
    /// L’effet sur le poste : paquets, mises à jour en attente, audits.
    fn appliquer(&mut self, rang: usize, t: &Tache, echec: bool, quand: OffsetDateTime) {
        let poste = &mut self.postes[rang];
        let uuid = poste.uuid().to_owned();
        let etat = if echec { "ERROR" } else { "OK" };
        let installer = |poste: &mut Poste, nom: &str| {
            let Some(modele) = derniere(&self.depot, nom) else {
                return;
            };
            poste.paquets.retain(|p| p["package"] != nom);
            poste.paquets.push(pose(&uuid, modele, etat, quand));
            let suite = format!("{nom} (");
            for chemin in ["/upgrades", "/pending/upgrade"] {
                let liste = poste.fiche["last_update_status"].pointer_mut(chemin);
                if let Some(liste) = liste.and_then(Value::as_array_mut) {
                    liste.retain(|v| !v.as_str().is_some_and(|s| s.starts_with(&suite)));
                }
            }
        };
        match t.action.as_str() {
            "trigger_install_packages" => installer(poste, &t.paquet),
            "trigger_host_upgrade" => {
                let retards = poste.fiche["last_update_status"]["upgrades"].as_array().cloned();
                for nom in retards.iter().flatten().filter_map(|v| v.as_str()?.split(' ').next()) {
                    installer(poste, nom);
                }
            }
            "trigger_remove_packages" if !echec => poste.paquets.retain(|p| p["package"] != t.paquet),
            "trigger_audit_packages" | "trigger_host_audit" => {
                let visee = |p: &&mut Value| t.paquet.is_empty() || p["package"] == t.paquet;
                for p in poste.paquets.iter_mut().filter(visee) {
                    p["last_audit_status"] = json!(etat);
                    p["last_audit_on"] = json!(date(quand));
                    p["last_audit_output"] = json!(format!("Audit: {etat}"));
                }
            }
            _ => (),
        }
    }
}
