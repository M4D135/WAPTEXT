//! Démonstration en mémoire, dans une nouvelle fenêtre. Le pont est terminal :
//! même un message fabriqué ne rejoint ni le routeur ni une session de travail.
//! Seuls les choix booléens ci-dessous traversent la fermeture de la console.
use super::{Controller, Pending};
use serde_json::{json, Value};
use std::sync::mpsc::Sender;

pub(crate) struct Options {
    vagues: bool,
    telephone: bool,
    mise_a_jour: bool,
    lecture_seule: bool,
}

impl Options {
    pub(super) fn depuis(c: &Controller<'_>) -> Self {
        Self {
            vagues: !c.off("waves"),
            telephone: !c.off("directoryEdit"),
            mise_a_jour: !c.off("deploy.upgrade"),
            lecture_seule: c.read_only,
        }
    }

    pub(crate) fn pont(self, vue: Sender<String>) -> impl FnMut(String) {
        let mut session = Some(Exercice::nouveau(self));
        move |raw| {
            let Some(en_cours) = session.as_mut() else {
                return;
            };
            let demande = serde_json::from_str::<Value>(&raw).unwrap_or_default();
            if raw == crate::END || demande["action"] == "QuitterExercice" {
                // Supprimer immédiatement les fiches et la confirmation, y compris si
                // d’autres messages de cette page attendent déjà dans la file.
                session = None;
                let _ = vue.send(crate::END.to_owned());
            } else {
                let _ = vue.send(en_cours.repondre(&demande).to_string());
            }
        }
    }
}

struct Exercice {
    options: Options,
    ouvert: bool,
    revision: u64,
    postes: Vec<Value>,
    attente: Option<(Pending, Option<u64>, Modification)>,
}

enum Modification {
    Telephone(usize, String),
    MiseAJour(Vec<usize>),
}

const INDISPONIBLE: &str = "Commande indisponible en démonstration. Rien n’a été envoyé.";
const PERIME: &str = "Relisez les données fictives avant de refaire l’aperçu.";

impl Exercice {
    fn nouveau(options: Options) -> Self {
        let mut postes = crate::terminal::demo();
        for (i, p) in postes.iter_mut().enumerate() {
            p["extension"] = json!((5001 + i).to_string());
        }
        Self {
            options,
            ouvert: false,
            revision: 1,
            postes,
            attente: None,
        }
    }

    fn parc(&self) -> Value {
        let aptitudes: Vec<_> = crate::selection::classify(&self.postes)
            .into_iter()
            .map(|a| a.code())
            .collect();
        json!({
            "server":"https://formation.example.invalid","user":"formation",
            "revision":self.revision,"hosts":self.postes,"eligibility":aptitudes
        })
    }

    fn repondre(&mut self, v: &Value) -> Value {
        let action = v["action"].as_str().unwrap_or("Invalid");
        let mut rid = super::numero(v);
        let mut nom = action;
        let resultat = match action {
            "Init" if !self.ouvert => {
                self.ouvert = true;
                Ok(json!({
                    "page":"Postes","api":false,"accounts":[],"active":"","appState":false,
                    "style":{"readOnly":self.options.lecture_seule},
                    "exercice":{"parc":self.parc(),"vagues":self.options.vagues,
                        "telephone":self.options.telephone && !self.options.lecture_seule,
                        "miseAJour":self.options.mise_a_jour && !self.options.lecture_seule},
                    "message":"Démonstration · choisissez des postes ou ouvrez l’annuaire fictif."
                }))
            }
            _ if !self.ouvert => Err(INDISPONIBLE.to_owned()),
            "Decision" => {
                nom = "Exercice";
                match self.attente.take() {
                    Some((question, numero, changement)) => {
                        rid = numero;
                        question
                            .decide(v)
                            .map_err(|(_, message)| message.to_owned())
                            .and_then(|_| self.appliquer(changement))
                    }
                    None => Err(PERIME.to_owned()),
                }
            }
            "Mask" => {
                self.attente = None;
                Ok(json!({}))
            }
            _ if self.attente.is_some() => Err("Terminez la confirmation en cours.".to_owned()),
            "Exercice" if self.options.lecture_seule => Err(crate::garde::REFUSED.to_owned()),
            "Exercice" => self.apercu(v).map(|question| {
                nom = "Confirmation";
                question
            }),
            "RelireExercice" => Ok(self.parc()),
            "Waves" if self.options.vagues => crate::waves::prepare(v, &self.postes, self.revision),
            _ => Err(INDISPONIBLE.to_owned()),
        };
        let mut r = match resultat {
            Ok(data) => json!({"action":nom,"ok":true,"data":data}),
            Err(reason) => json!({"action":nom,"ok":false,"error":reason}),
        };
        if let Some(n) = rid {
            r["rid"] = json!(n);
        }
        r
    }

    fn apercu(&mut self, v: &Value) -> Result<Value, String> {
        if v["revision"] != self.revision {
            return Err(PERIME.into());
        }
        let (changement, challenge, texte, lignes) = match v["op"].as_str() {
            Some("telephone") if self.options.telephone => {
                let i = self
                    .postes
                    .iter()
                    .position(|p| p["user"] == v["compte"])
                    .ok_or(PERIME)?;
                let p = &self.postes[i];
                let numero = v["extension"].as_str().unwrap_or("");
                if numero.len() != 4 || !numero.bytes().all(|b| b.is_ascii_digit()) {
                    return Err("Indiquez les quatre chiffres d’un numéro interne fictif.".into());
                }
                if p["extension"] == numero {
                    return Err("Ce compte a déjà ce numéro interne.".into());
                }
                let compte = crate::string(&p["user"]);
                (
                    Modification::Telephone(i, numero.into()),
                    compte.to_owned(),
                    format!("Modifier le numéro interne du compte fictif « {compte} » ?"),
                    json!([{"label":"Téléphone","before":p["extension"],"after":numero}]),
                )
            }
            Some("miseAJour") if self.options.mise_a_jour => {
                let indices = v["indices"]
                    .as_array()
                    .filter(|l| (1..=50).contains(&l.len()))
                    .ok_or("Choisissez entre 1 et 50 postes fictifs, tous visibles.")?;
                let mut cibles = vec![];
                let mut lignes = vec![];
                let eligibles = crate::selection::classify(&self.postes);
                for index in indices {
                    let i = index
                        .as_u64()
                        .and_then(|n| usize::try_from(n).ok())
                        .filter(|&n| n < self.postes.len())
                        .ok_or(PERIME)?;
                    let poste = &self.postes[i];
                    if cibles.contains(&i)
                        || poste["status"] != "TO-UPGRADE"
                        || eligibles[i] != crate::selection::Eligibility::Ready
                    {
                        return Err(
                            "Choisissez des postes distincts, joignables et à mettre à jour."
                                .into(),
                        );
                    }
                    cibles.push(i);
                    lignes.push(
                        json!({"label":poste["name"],"before":"À mettre à jour","after":"À jour"}),
                    );
                }
                (
                    Modification::MiseAJour(cibles),
                    indices.len().to_string(),
                    "Simuler la mise à jour des postes fictifs ci-dessous ?".into(),
                    Value::Array(lignes),
                )
            }
            _ => return Err(INDISPONIBLE.into()),
        };
        // Même jeton à usage unique et même expiration que pour une vraie question.
        let mut attente = Pending::new(&json!({"action":"Exercice"}))?;
        attente.challenge = Some(challenge.clone());
        let question = json!({
            "operation":"Exercice","token":attente.token,"challenge":challenge,
            "question":texte,"label":"Confirmer la simulation","expires":super::LIFE.as_secs(),
            "changes":lignes,"effects":["Seule la copie en mémoire est modifiée."],
            "untouched":["Aucun appel à WAPT, à Windows ou à un domaine réel."]
        });
        self.attente = Some((attente, super::numero(v), changement));
        Ok(question)
    }

    fn appliquer(&mut self, changement: Modification) -> Result<Value, String> {
        if self.options.lecture_seule {
            return Err(crate::garde::REFUSED.into());
        }
        let message = match changement {
            Modification::Telephone(i, numero) if self.options.telephone => {
                let p = &mut self.postes[i];
                p["extension"] = json!(numero);
                format!(
                    "Compte fictif « {} » relu · téléphone {}.",
                    crate::string(&p["user"]),
                    crate::string(&p["extension"])
                )
            }
            Modification::MiseAJour(indices) if self.options.mise_a_jour => {
                for &i in &indices {
                    self.postes[i]["status"] = json!("OK");
                }
                let n = indices
                    .iter()
                    .filter(|&&i| self.postes[i]["status"] == "OK")
                    .count();
                format!("Simulation vérifiée · {n} sur {} à jour.", indices.len())
            }
            _ => return Err(INDISPONIBLE.into()),
        };
        self.revision += 1;
        Ok(json!({"message":message,"revision":self.revision}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::garde::tests::{permitted_requests, refused_requests};
    use std::sync::mpsc::channel;

    fn toutes() -> Options {
        Options {
            vagues: true,
            telephone: true,
            mise_a_jour: true,
            lecture_seule: false,
        }
    }
    fn telephone() -> Value {
        json!({"action":"Exercice","op":"telephone","compte":"demo-0001","extension":"4242","revision":1,"rid":7})
    }
    fn accepter(r: &Value) -> Value {
        assert_eq!(r["action"], "Confirmation", "{r}");
        json!({"action":"Decision","approved":true,"token":r["data"]["token"],"challenge":r["data"]["challenge"]})
    }
    fn debut() -> Exercice {
        let mut e = Exercice::nouveau(toutes());
        e.ouvert = true;
        e
    }

    #[test]
    fn le_pont_refuse_le_catalogue_reel_et_tout_message_apres_la_sortie() {
        // Des sentinelles indépendantes du résultat du pont. Même un appel
        // suivi d’un message de refus ferait échouer cet essai.
        use crate::directory::banc::{annuaire, domaine};
        let serveur = crate::http::banc::installer(3);
        domaine::installer();
        let traces = || annuaire::avec(|a| (a.recherches, a.ecritures.len()));
        let avant = traces();
        crate::ops::SANS_POSTE.set(true);
        let (tx, rx) = channel();
        let mut pont = toutes().pont(tx);
        let mut dire = |v: Value| {
            pont(v.to_string());
            serde_json::from_str::<Value>(&rx.try_recv().unwrap()).unwrap()
        };
        assert_eq!(dire(telephone())["ok"], false);
        let init = dire(json!({"action":"Init","rid":1}));
        assert_eq!(init["rid"], 1);
        assert_eq!(init["data"]["api"], false);
        assert_eq!(
            init["data"]["exercice"]["parc"]["hosts"]
                .as_array()
                .unwrap()
                .len(),
            2844
        );
        for v in permitted_requests()
            .into_iter()
            .chain(refused_requests())
            .chain([
                json!({"action":"Api","op":"connect","server":"https://formation.example.invalid"}),
                json!({"action":"Api","op":"probe"}),
                json!({"action":"Api","op":"report","arg":"1"}),
                json!({"action":"Studio","module":"Annuaire","form":{"op":"ldapSearch"}}),
                json!({"action":"Studio","module":"Annuaire","form":{"op":"directoryEdit"}}),
                json!({"action":"DirectoryCard"}),
                json!({"action":"LiveHardware"}),
                json!({"action":"Fleet"}),
                json!({"action":"NouvelleCommande"}),
            ])
        {
            let r = dire(v.clone());
            if v["action"] != "Mask" {
                assert_eq!(r["ok"], false, "{v}");
            }
        }
        for exercice in [
            telephone(),
            json!({"action":"Exercice","op":"miseAJour","indices":[6],"revision":2}),
        ] {
            let question = dire(exercice);
            assert_eq!(dire(accepter(&question))["ok"], true);
        }
        let parc = dire(json!({"action":"RelireExercice"}));
        assert_eq!(parc["data"]["hosts"][0]["extension"], "4242");
        assert_eq!(parc["data"]["hosts"][6]["status"], "OK");
        let mut correction = telephone();
        correction["revision"] = json!(3);
        correction["extension"] = json!("5050");
        let question = dire(correction);
        let oui = accepter(&question);
        pont(json!({"action":"QuitterExercice"}).to_string());
        assert_eq!(rx.try_recv().unwrap(), crate::END);
        pont(oui.to_string());
        pont(json!({"action":"Init"}).to_string());
        assert!(rx.try_recv().is_err());
        assert_eq!(traces(), avant, "lecture ou écriture LDAP");
        assert!(serveur.etat().demandes.is_empty(), "demande HTTP");
        assert!(serveur.etat().journal.is_empty(), "écriture WAPT");
        crate::ops::SANS_POSTE.set(false);
    }

    #[test]
    fn compte_fictif_annulation_changement_de_cible_delai_et_relecture() {
        let mut e = debut();
        let mut v = telephone();
        v["compte"] = json!("inconnu");
        assert_eq!(e.repondre(&v)["ok"], false);
        for cas in ["annuler", "modifier", "expirer", "masquer"] {
            let mut accord = accepter(&e.repondre(&telephone()));
            match cas {
                "annuler" => accord["approved"] = json!(false),
                "modifier" => accord["challenge"] = json!("demo-0002"),
                "expirer" => {
                    e.attente.as_mut().unwrap().0.created -=
                        super::super::LIFE + std::time::Duration::from_secs(1)
                }
                _ => {
                    e.repondre(&json!({"action":"Mask"}));
                }
            }
            assert_eq!(e.repondre(&accord)["ok"], false);
            assert_eq!(e.postes[0]["extension"], "5001");
        }
        let accord = accepter(&e.repondre(&telephone()));
        let r = e.repondre(&accord);
        assert_eq!(r["ok"], true);
        assert_eq!(r["rid"], 7);
        assert_eq!(e.repondre(&accord)["ok"], false);
        assert_eq!(e.repondre(&telephone())["ok"], false);
        let parc = e.repondre(&json!({"action":"RelireExercice"}));
        assert_eq!(parc["data"]["revision"], 2);
        assert_eq!(parc["data"]["hosts"][0]["extension"], "4242");
        assert_eq!(debut().postes[0]["extension"], "5001");
    }

    #[test]
    fn vagues_et_mise_a_jour_ne_touchent_que_les_postes_eligibles() {
        let mut e = debut();
        let vagues = json!({"action":"Waves","revision":1,"indices":[6,20],"size":5,"pilot":0,"online":true,"mode":"order"});
        let r = e.repondre(&vagues);
        assert_eq!(r["data"]["waves"][0]["indices"], json!([6]), "{r}");
        assert_eq!(r["data"]["offline"], json!([20]));
        let mut v = json!({"action":"Exercice","op":"miseAJour","revision":1});
        for indices in [
            json!([6, 20]),
            json!([6, 6]),
            json!([2844]),
            json!([0]),
            json!([]),
        ] {
            v["indices"] = indices;
            assert_eq!(e.repondre(&v)["ok"], false);
        }
        v["indices"] = json!([6]);
        let oui = accepter(&e.repondre(&v));
        assert_eq!(e.postes[6]["status"], "TO-UPGRADE");
        assert_eq!(e.repondre(&oui)["ok"], true);
        assert_eq!(e.postes[6]["status"], "OK");
        assert_eq!(e.postes[20]["status"], "TO-UPGRADE");
        assert_eq!(e.repondre(&vagues)["ok"], false);
        e.options.vagues = false;
        assert_eq!(e.repondre(&vagues)["error"], INDISPONIBLE);
    }

    #[test]
    fn les_interrupteurs_natifs_survivent_a_la_bascule() {
        let mut e = debut();
        e.options.lecture_seule = true;
        let maj = json!({"action":"Exercice","op":"miseAJour","indices":[6],"revision":1});
        for v in [telephone(), maj.clone()] {
            assert_eq!(e.repondre(&v)["error"], crate::garde::REFUSED);
        }
        e.options.lecture_seule = false;
        e.options.mise_a_jour = false;
        e.options.telephone = false;
        for v in [telephone(), maj] {
            assert_eq!(e.repondre(&v)["error"], INDISPONIBLE);
        }
        assert!(e.attente.is_none());
    }
}
