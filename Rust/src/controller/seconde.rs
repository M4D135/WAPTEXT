//! Une projection du relevé de la console, sans client, session, HTML ni commande.
//! La fenêtre secondaire est un contrôle liste Windows, sans pont de retour.
//! Le contrôleur livre uniquement le dernier état à montrer sur le fil graphique.
use super::{Controller, Data, OFF};
use crate::{formats, insights, string};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Clone, Debug, PartialEq, Eq)]
enum Choix {
    Fiche(String),
    Tableau,
    Journal,
}

pub(crate) struct Vue {
    pub titre: String,
    pub colonnes: Vec<(&'static str, i32)>,
    pub lignes: Vec<Vec<String>>,
}

pub(crate) enum Ordre {
    Afficher(Vue),
    Actualiser(Vue),
    Fermer,
}
#[derive(Default)]
struct Etat {
    generation: u64,
    masque: bool,
    placement: bool,
    onglets: Vec<&'static str>,
    suivi: Option<(Choix, u64)>,
    ordre: Option<Ordre>,
}
#[derive(Default, Clone)]
pub(crate) struct Lien(Arc<Mutex<Etat>>);

const PERIME: &str = "Cette vue n’est plus disponible. Relisez-la dans la fenêtre principale.";
const ABSENT: &str = "–";

fn texte(s: &str) -> String {
    let v: String = s
        .trim()
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(*c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .take(240)
        .collect();
    if v.is_empty() {
        ABSENT.into()
    } else {
        v
    }
}
fn resume(h: &Value) -> Vec<String> {
    vec![
        texte(string(&h["name"])),
        texte(string(&h["site"])),
        texte(insights::reach(&h["reachable"])),
        texte(&insights::state(&h["status"], false)),
        texte(string(&h["version"])),
        texte(&formats::plain(string(&h["contact"]))),
    ]
}
impl Choix {
    fn depuis(v: &Value) -> Result<Self, String> {
        if v["action"] != "Detacher"
            || !v.as_object().is_some_and(|obj| {
                obj.keys().all(|k| {
                    matches!(
                        k.as_str(),
                        "action" | "kind" | "revision" | "uuid" | "generation" | "target" | "rid"
                    )
                })
            })
        {
            return Err(PERIME.into());
        }
        match v["kind"].as_str() {
            Some("fiche") if crate::deploy::valid_uuid(string(&v["uuid"])) => {
                Ok(Self::Fiche(string(&v["uuid"]).to_owned()))
            }
            Some("tableau") => Ok(Self::Tableau),
            Some("journal") => Ok(Self::Journal),
            _ => Err(
                "Choisissez une fiche avec UUID unique, le tableau des postes ou le journal."
                    .into(),
            ),
        }
    }
    fn version(&self, c: &Controller<'_>) -> Result<u64, String> {
        let vue = match self {
            Self::Fiche(_) => "Accueil",
            Self::Tableau => "Postes",
            Self::Journal => "operationJournal",
        };
        if c.off("secondWindow") || c.off(vue) {
            return Err(OFF.into());
        }
        let numero = match self {
            Self::Journal => c.studio.book.journal.detache.as_ref().map_or(0, |p| p.0),
            _ if c.session.perime() => 0,
            _ => c.session.revision,
        };
        if numero == 0 {
            Err(PERIME.into())
        } else {
            Ok(numero)
        }
    }
    fn vue(&self, c: &Controller<'_>, revision: u64) -> Result<Vue, String> {
        let postes = &c.session.hosts;
        let colonnes = vec![
            ("Poste", 175),
            ("Site", 108),
            ("Disponibilité", 122),
            ("État WAPT", 145),
            ("Agent", 80),
            ("Dernier contact", 175),
        ];
        match self {
            Self::Fiche(uuid) => {
                let mut candidats = postes
                    .iter()
                    .filter(|h| string(&h["uuid"]).eq_ignore_ascii_case(uuid));
                let h = candidats.next().ok_or(PERIME)?;
                if candidats.next().is_some() || crate::deploy::identity(h).is_err() {
                    return Err(PERIME.into());
                }
                let mut lignes: Vec<_> = colonnes
                    .into_iter()
                    .zip(resume(h))
                    .map(|((nom, _), valeur)| vec![nom.to_owned(), valeur])
                    .collect();
                for (cle, libelle) in [
                    ("model", "Modèle"),
                    ("os", "Système"),
                    ("inventory", "Inventaire"),
                ] {
                    lignes.push(vec![
                        libelle.into(),
                        texte(&formats::plain(string(&h[cle]))),
                    ]);
                }
                Ok(Vue {
                    titre: format!("Fiche du poste · relevé {revision}"),
                    colonnes: vec![("Champ", 200), ("Valeur", 545)],
                    lignes,
                })
            }
            Self::Tableau => {
                if postes.len() > 20_000 {
                    return Err(
                        "La deuxième fenêtre affiche au plus 20 000 postes. Détachez une fiche."
                            .into(),
                    );
                }
                let mut lignes: Vec<_> = postes.iter().map(resume).collect();
                lignes.sort_by(|a, b| a[0].cmp(&b[0]));
                Ok(Vue {
                    titre: format!("Parc complet · {} postes · relevé {revision}", lignes.len()),
                    colonnes,
                    lignes,
                })
            }
            Self::Journal => {
                let (_, lignes) = c.studio.book.journal.detache.as_ref().ok_or(PERIME)?;
                Ok(Vue {
                    titre: format!("Journal des interventions · {} lignes", lignes.len()),
                    colonnes: vec![
                        ("Heure", 160),
                        ("Famille", 90),
                        ("Opération", 210),
                        ("Postes", 70),
                        ("Décision", 120),
                        ("Résultat", 130),
                        ("Motif", 230),
                    ],
                    lignes: lignes.clone(),
                })
            }
        }
    }
}

impl Etat {
    fn fermer(&mut self) {
        self.onglets.clear();
        self.generation = self.generation.wrapping_add(1);
        self.suivi = None;
        self.ordre = Some(Ordre::Fermer);
    }
}
impl Lien {
    fn etat(&self) -> MutexGuard<'_, Etat> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
    #[cfg(any(windows, test))]
    pub(crate) fn placement(&self) -> bool {
        let etat = self.etat();
        etat.placement && !etat.masque
    }
    // Fenêtres de l’espace local, indépendantes du consentement de l’assistant.
    // Le numéro empêche la réouverture d’une demande COM de l’ancienne session.
    #[cfg(any(windows, test))]
    pub(crate) fn onglet(&self, nom: &str) -> Option<u64> {
        let id = nom.strip_prefix("WAPTEXT_")?;
        let e = self.etat();
        (!e.masque && e.placement && e.onglets.contains(&id)).then_some(e.generation)
    }
    pub(crate) fn prendre(&self) -> Option<Ordre> {
        self.etat().ordre.take()
    }
    pub(crate) fn fermer(&self) {
        self.etat().fermer()
    }
    /// Le numéro est posé par la fenêtre principale, jamais repris de la page.
    /// Masquer, fermer ou changer de compte invalide même une demande en vol.
    pub(crate) fn observer(&self, raw: &mut String) -> bool {
        if raw.len() > 4096 && !raw.contains("\"Detacher\"") {
            return false;
        }
        // Ne pas reconstruire une demande de connexion ni ses secrets.
        #[derive(serde::Deserialize)]
        struct Entete<'a> {
            action: &'a str,
            op: Option<&'a str>,
            preview: Option<bool>,
        }
        let Ok(h) = serde_json::from_str::<Entete<'_>>(raw) else {
            return false;
        };
        match h.action {
            "Mask" => {
                let mut e = self.etat();
                e.masque = true;
                e.fermer();
            }
            "ReveilSeconde" => {
                self.etat().masque = false;
                return true;
            }
            "Detacher" => {
                let Ok(mut v) = serde_json::from_str::<Value>(raw) else {
                    return false;
                };
                v["generation"] = json!(self.etat().generation);
                *raw = v.to_string();
            }
            "Demonstration" => self.fermer(),
            _ if super::moteur::rupture(
                &json!({"action":h.action,"op":h.op,"preview":h.preview}),
            ) =>
            {
                self.fermer()
            }
            _ => (),
        }
        false
    }
    pub(super) fn ouvrir(&self, c: &Controller<'_>, v: &Value) -> Data {
        let choix = Choix::depuis(v)?;
        let version = choix.version(c)?;
        if choix != Choix::Journal && v["revision"].as_u64() != Some(version) {
            return Err(PERIME.into());
        }
        let vue = choix.vue(c, version)?;
        let mut e = self.etat();
        if e.masque || v["generation"].as_u64() != Some(e.generation) {
            return Err(PERIME.into());
        }
        e.suivi = Some((choix, version));
        e.ordre = Some(Ordre::Afficher(vue));
        Ok(
            json!({"message":"Deuxième fenêtre en lecture seule. Agissez dans la fenêtre principale."}),
        )
    }
    /// Construire la projection hors du verrou : le masquage passe immédiatement.
    pub(super) fn actualiser(&self, c: &Controller<'_>) {
        let (generation, choix, ancienne) = {
            let mut e = self.etat();
            e.placement = !c.off("tiling");
            e.onglets.clear();
            if c.off("secondWindow") {
                e.masque = false;
                if e.suivi.is_some() {
                    e.fermer();
                }
                return;
            }
            if e.placement && !e.masque && c.started && !c.perime {
                e.onglets.extend(crate::lectures::PAGES.iter().copied().filter(|id| !c.off(id)));
            }
            let Some((choix, version)) = &e.suivi else {
                return;
            };
            (e.generation, choix.clone(), *version)
        };
        let version = choix.version(c);
        if version.as_ref().ok() == Some(&ancienne) {
            return;
        }
        let nouvelle = version.and_then(|n| choix.vue(c, n).map(|vue| (n, vue)));
        let mut e = self.etat();
        if e.generation != generation {
            return;
        }
        if let Ok((n, vue)) = nouvelle {
            e.suivi = Some((choix, n));
            e.ordre = Some(if matches!(e.ordre, Some(Ordre::Afficher(_))) {
                Ordre::Afficher(vue)
            } else {
                Ordre::Actualiser(vue)
            });
        } else {
            e.fermer();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        garde::tests::{permitted_requests, refused_requests},
        Launch,
    };
    use std::{
        path::Path,
        sync::{atomic::AtomicU8, mpsc},
    };

    fn console() -> Controller<'static> {
        let mut c = Controller::new(Path::new("."), Launch::default());
        c.started = true;
        c.read_only = true;
        c.disabled = crate::prefs::switched_off(&json!({"enabled":["secondWindow"]}));
        c.session.hosts = crate::terminal::demo().into();
        c.session.revision = 1;
        c
    }
    fn marquer(c: &Controller<'_>, v: Value) -> Value {
        let mut raw = v.to_string();
        assert!(!c.seconde.observer(&mut raw));
        serde_json::from_str(&raw).unwrap()
    }
    fn fiche(c: &Controller<'_>) -> Value {
        marquer(
            c,
            json!({"action":"Detacher","kind":"fiche","uuid":c.session.hosts[0]["uuid"],"revision":c.session.revision,"generation":899}),
        )
    }
    fn envoyer(c: &mut Controller<'_>, demande: &Value) -> Value {
        let (tx, rx) = mpsc::channel();
        let reponse = crate::answer(demande.to_string(), c, &tx, &AtomicU8::new(0)).unwrap();
        assert!(rx.try_recv().is_err());
        serde_json::from_str(&reponse).unwrap()
    }

    #[test]
    fn onglets_limites_aux_sections_actives_et_a_la_session() {
        let mut c = console();
        let id = "WAPTEXT_Postes";
        assert_eq!(c.seconde.onglet(id), None);
        c.seconde.actualiser(&c);
        let avant = c.seconde.onglet(id).unwrap();
        assert_eq!(crate::lectures::PAGES.len(),39);
        for &page in crate::lectures::PAGES {
            assert_eq!(c.seconde.onglet(&format!("WAPTEXT_{page}")),Some(avant));
        }
        for interdit in ["Postes", "WAPTEXT_", "WAPTEXT_Compte2", "WAPTEXT_Postes/"] {
            assert_eq!(c.seconde.onglet(interdit), None);
        }
        c.seconde.observer(&mut r#"{"action":"Mask"}"#.into());
        assert_eq!(c.seconde.onglet(id), None);
        c.seconde.observer(&mut r#"{"action":"ReveilSeconde"}"#.into());
        c.seconde.actualiser(&c);
        assert_ne!(avant, c.seconde.onglet(id).unwrap());
        for coupure in ["workspace", "tiling", "secondWindow", "Postes"] {
            c.disabled = json!([coupure]);
            c.seconde.actualiser(&c);
            assert_eq!(c.seconde.onglet(id), None);
        }
        c.disabled = json!([]);
        c.perime = true;
        c.seconde.actualiser(&c);
        assert_eq!(c.seconde.onglet(id), None);
    }

    #[test]
    fn placement_coupe_par_son_parent_ou_son_interrupteur() {
        let mut c = console();
        for (off, autorise) in [(json!([]), true), (json!(["workspace"]), false), (json!(["tiling"]), false)] {
            c.disabled = off;
            c.seconde.actualiser(&c);
            assert_eq!(c.seconde.placement(), autorise);
        }
    }

    #[test]
    fn meme_fiche_meme_selection_nouvelle_revision_sans_lecture() {
        let mut c = console();
        let serveur = crate::http::banc::installer(3);
        let demande = fiche(&c);
        c.session.hosts[0]["user"] = json!("NE-PAS-MONTRER");
        c.session.hosts[0]["ip"] = json!("192.0.2.10");
        let reponse = envoyer(&mut c, &demande);
        assert_eq!(reponse["ok"], true, "{reponse}");
        assert!(reponse["data"]["hosts"].is_null());
        let Some(Ordre::Afficher(a)) = c.seconde.prendre() else {
            panic!()
        };
        assert_eq!(a.lignes[0][1].as_str(), string(&c.session.hosts[0]["name"]));
        assert!(!a
            .lignes
            .iter()
            .flatten()
            .any(|t| t.contains("NE-PAS") || t.contains("192.0.2.")));
        assert_eq!(c.session.hosts.len(), 2844);
        c.seconde.actualiser(&c);
        assert!(c.seconde.prendre().is_none());
        c.session.hosts.swap(0, 4);
        c.session.hosts[4]["version"] = json!("9.0.1");
        c.session.revision = 2;
        c.seconde.actualiser(&c);
        let Some(Ordre::Actualiser(b)) = c.seconde.prendre() else {
            panic!()
        };
        assert_eq!(a.lignes[0], b.lignes[0]);
        assert_eq!(b.lignes[4][1], "9.0.1");
        assert!(c.seconde.ouvrir(&c, &demande).is_err());
        let double = c.session.hosts[4].clone();
        c.session.hosts.push(double);
        c.session.revision += 1;
        c.seconde.actualiser(&c);
        assert!(matches!(c.seconde.prendre(), Some(Ordre::Fermer)));
        assert!(serveur.etat().demandes.is_empty());
        assert!(c.pending.is_none());
    }

    #[test]
    fn aucun_accord_ni_commande_de_la_console_depuis_la_deuxieme_fenetre() {
        let mut c = console();
        for mut v in permitted_requests().into_iter().chain(refused_requests()) {
            if v["action"] != "Detacher" {
                v["kind"] = json!("tableau");
                assert!(Choix::depuis(&v).is_err(), "{v}");
            }
        }
        let mut v = fiche(&c);
        v["op"] = json!("Confirm");
        assert!(c.seconde.ouvrir(&c, &v).is_err());
        assert!(c.seconde.prendre().is_none());
        let v = fiche(&c);
        c.disabled = crate::prefs::switched_off(&Value::Null);
        assert_eq!(envoyer(&mut c, &v)["error"], OFF);
        c.disabled = json!(["Accueil"]);
        assert_eq!(envoyer(&mut c, &v)["error"], OFF);
        assert!(c.seconde.prendre().is_none());
        assert!(c.pending.is_none());
    }

    #[test]
    fn masquage_et_ruptures_ecartent_aussi_les_reponses_en_vol() {
        let mut c = console();
        for rupture in [
            json!({"action":"Mask"}),
            json!({"action":"ApiLogout"}),
            json!({"action":"UseAccount"}),
            json!({"action":"Api","op":"connect"}),
            json!({"action":"Demonstration"}),
        ] {
            let v = fiche(&c);
            assert!(c.seconde.ouvrir(&c, &v).is_ok());
            c.seconde.observer(&mut rupture.to_string());
            assert!(matches!(c.seconde.prendre(), Some(Ordre::Fermer)));
            assert!(c.seconde.ouvrir(&c, &v).is_err());
            if rupture["action"] == "Mask" {
                assert!(c.seconde.ouvrir(&c, &fiche(&c)).is_err());
                assert!(c
                    .seconde
                    .observer(&mut json!({"action":"ReveilSeconde"}).to_string()));
            }
            c.seconde.actualiser(&c);
            assert!(c.seconde.prendre().is_none());
        }
        c.seconde.ouvrir(&c, &fiche(&c)).unwrap();
        c.disabled = json!(["secondWindow"]);
        c.seconde.actualiser(&c);
        assert!(matches!(c.seconde.prendre(), Some(Ordre::Fermer)));
    }

    #[test]
    fn un_seul_emplacement_pour_le_tableau_et_le_journal_deja_affiche() {
        let mut c = console();
        let table = marquer(
            &c,
            json!({"action":"Detacher","kind":"tableau","revision":1}),
        );
        let journal = marquer(&c, json!({"action":"Detacher","kind":"journal"}));
        assert!(c.seconde.ouvrir(&c, &journal).is_err());
        c.seconde.ouvrir(&c, &table).unwrap();
        let Some(Ordre::Afficher(a)) = c.seconde.prendre() else {
            panic!()
        };
        assert_eq!(a.lignes.len(), 2844);
        c.studio.book.journal.detache = Some((1, vec![vec!["Simulé".into(); 7]]));
        c.seconde.ouvrir(&c, &journal).unwrap();
        let Some(Ordre::Afficher(b)) = c.seconde.prendre() else {
            panic!()
        };
        assert_eq!(b.lignes.len(), 1);
        c.studio.book.journal.detache = Some((2, vec![]));
        c.seconde.actualiser(&c);
        assert!(matches!(c.seconde.prendre(),Some(Ordre::Actualiser(v)) if v.lignes.is_empty()));
        c.disabled = json!(["operationJournal"]);
        c.seconde.actualiser(&c);
        assert!(matches!(c.seconde.prendre(), Some(Ordre::Fermer)));
    }
}
