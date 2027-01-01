//! Comptes, sessions et droits du serveur fictif.
use super::*;

pub(crate) struct Compte {
    pub(crate) nom: String,
    /// Code temporaire exigé, pour un compte à second facteur.
    code: Option<&'static str>,
    /// Droit accordé partout, ou liste des certificats où il s’applique.
    pub(crate) droits: Value,
}
/// Empreintes des deux autorités du parc. Chacune couvre deux sites.
pub(crate) const NORD: &str = "1111111111111111111111111111111111111111111111111111111111111111";
pub(crate) const SUD: &str = "2222222222222222222222222222222222222222222222222222222222222222";

pub(super) fn tous() -> Vec<Compte> {
    let compte = |nom: &str, code, droits| Compte { nom: nom.into(), code, droits };
    vec![
        compte("pilote", None, json!({"admin":true})),
        compte("lecteur", None, json!({"view":true})),
        // Un technicien qui agit partout, sans administrer le serveur.
        compte(
            "technicien",
            None,
            json!({"view":true,"trigger_host_action":true,"trigger_host_upgrade":true,"run_report":true}),
        ),
        // Un site sur deux : le reste du parc n’existe pas pour ce compte.
        compte("nord", None, json!({"view":[NORD],"trigger_host_action":[NORD]})),
        compte("inscription", None, json!({"register_host":true})),
        compte("code", Some("246810"), json!({"admin":true})),
    ]
}

/// Portée d’un droit pour un compte.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Acces {
    Aucun,
    Tout,
    Certificats(Vec<String>),
}
impl Acces {
    pub(crate) fn voit(&self, poste: &Poste) -> bool {
        match self {
            Self::Aucun => false,
            Self::Tout => true,
            Self::Certificats(liste) => {
                let siens = poste.fiche["authorized_certificates_sha256"].as_array();
                let mut siens = siens.into_iter().flatten().filter_map(Value::as_str);
                siens.any(|c| liste.iter().any(|l| l == c))
            }
        }
    }
}
impl Etat {
    /// Un droit entier l’emporte. Sinon, les certificats de tous les droits s’ajoutent.
    pub(super) fn acces(&self, compte: &str, droits: &[&str]) -> Acces {
        let Some(compte) = self.comptes.iter().find(|c| c.nom == compte) else {
            return Acces::Aucun;
        };
        let mut liste = vec![];
        for droit in droits {
            match &compte.droits[*droit] {
                Value::Bool(true) => return Acces::Tout,
                Value::Array(l) => liste.extend(l.iter().filter_map(|c| c.as_str().map(str::to_owned))),
                _ => (),
            }
        }
        if liste.is_empty() {
            Acces::Aucun
        } else {
            Acces::Certificats(liste)
        }
    }
    /// Retrouver la session du cookie. Un cookie plus ancien de la même session vaut encore.
    pub(super) fn reconnaitre(&self, d: &mut Demande) {
        let numero = d
            .cookie
            .strip_prefix("session=banc-")
            .and_then(|s| s.split('-').next())
            .and_then(|s| s.parse::<u32>().ok());
        if let Some((n, compte)) = numero.and_then(|n| self.sessions.get_key_value(&n)) {
            d.session = *n;
            d.compte = compte.clone();
        }
    }
    /// Droits changés par un autre administrateur. Les sessions de ce compte les suivent.
    pub(crate) fn accorder(&mut self, nom: &str, droits: &Value) {
        let compte = self.comptes.iter_mut().find(|c| c.nom == nom).expect("compte");
        compte.droits = droits.clone();
        let ligne = self.droits.iter_mut().find(|l| l["username"] == nom).expect("compte de la table");
        ligne["acls"] = droits.clone();
    }
    pub(crate) fn expirer(&mut self) {
        self.sessions.clear();
    }
    pub(crate) fn sessions(&self) -> usize {
        self.sessions.len()
    }
}
pub(super) fn jeton(session: u32, tour: u32) -> String {
    format!("banc-{session}-{tour}")
}

pub(super) fn ouvrir(e: &mut Etat, d: &Demande) -> Reponse {
    let refus = |msg: &str| Reponse::json(401, json!({"success":false,"msg":msg}));
    let identite = "You have to login with proper credentials";
    let nom = principal(d.corps["user"].as_str().unwrap_or(""));
    let Some(compte) = e.comptes.iter().find(|c| c.nom == nom) else {
        return refus(identite);
    };
    if d.corps["password"] != SESAME {
        return refus(identite);
    }
    match (compte.code, d.corps["otp_code"].as_str().unwrap_or("")) {
        (Some(_), "") => return refus("Missing TOTP code"),
        (Some(code), donne) if code != donne => return refus(identite),
        _ => (),
    }
    // La table fait foi à la connexion : un droit enregistré vaut pour la session suivante.
    let ligne = e.droits.iter().find(|l| l["username"] == nom.as_str());
    let acls = ligne.map_or(json!({}), |l| l["acls"].clone());
    e.comptes.iter_mut().find(|c| c.nom == nom).expect("compte").droits = acls.clone();
    e.tours += 1;
    let session = e.tours;
    e.sessions.insert(session, nom.clone());
    let auth = json!({"user":nom,"auth_method":"passwd","auth_date":parc::date(crate::clock::utc()),
        "roles":if e.recente(){roles(&nom)}else{&[]}});
    let mut r = Reponse::ok(json!({
        "auth_result":auth,"server_uuid":"00000000-0000-4000-9000-000000000001",
        "version":e.version,"edition":"enterprise","server_domain":parc::DOMAINE,
        "hosts_count":e.postes.len(),"user_acls":acls,"token":null,
        "client_certificate":d.corps["client_csr"].is_string().then_some(&e.certificat)
    }));
    r.cookie = Some(jeton(session, session));
    r
}
/// Rôles portés par un compte de la 2.7. Le second n’existe plus sur le serveur.
pub(super) fn roles(compte: &str) -> &'static [&'static str] {
    match compte {
        "technicien" => &["equipe-nord", "role-retire"],
        "nord" => &["equipe-nord"],
        _ => &[],
    }
}
/// Rôles définis sur une 2.7, au même format que les comptes.
pub(super) fn definitions() -> Vec<Value> {
    let role = |id: u32, nom: &str, droits: Value, fin: Option<&str>| {
        json!({"id":id,"name":nom,"acls":droits,"auth_method":null,"managed_by":null,"is_role":true,"roles":null,
            "description":null,"created_on":"2026-03-02 12:22:00","created_by":"pilote","updated_on":null,"updated_by":null,
            "expiration_date":fin,"last_login_timestamp":null,"user_certificate":null,"user_fingerprint":null,
            "user_fingerprint_sha1":null,"signature":null,"signer":null,"_has_otp":false,"_is_local_user":false})
    };
    vec![
        role(41, "equipe-nord", json!({"view":[NORD],"trigger_host_action":[NORD]}), None),
        role(42, "equipe-parc", json!({"admin":true,"view":true,"droit_futur":true}), None),
        role(43, "renfort-ete", json!({"view":true}), Some("2026-09-01T00:00:00")),
    ]
}
pub(super) fn fermer(e: &mut Etat, d: &Demande) -> Reponse {
    e.sessions.remove(&d.session);
    Reponse::ok(Value::Null)
}

/// Table des droits au format 2.6.1, lue et modifiée par `users_acls`.
pub(super) fn table() -> Vec<Value> {
    tous()
        .iter()
        .zip(1..)
        .map(|(c, id)| {
            json!({"id":id,"username":c.nom,"acls":c.droits,
            "created_on":"2026-03-02 12:22:00","created_by":"pilote","updated_on":null,"updated_by":null,
            "expiration_date":null,"signature":null,"signer":null,"signer_fingerprint":null,
            "_waptusers_id":id+100,"_waptusers_name":c.nom,"_waptusers_user_certificate":null,
            "_waptusers_user_fingerprint":if id==1{"admin"}else{""},"_waptusers_user_fingerprint_sha1":null,
            "_waptusers_last_login_timestamp":null,"_has_otp":c.code.is_some(),"_is_local_user":true})
        })
        .collect()
}
