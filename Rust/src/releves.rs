//! Relevés du parc gardés sur ce PC : le dernier complet et, à côté, le dernier d’un
//! jour précédent. Rien ne s’écrit sans l’accord du technicien. Windows protège le
//! contenu. Il ne se rouvre que pour le serveur et le compte qui l’ont lu.
use crate::{
    admin::Fiches,
    clock,
    coffre::{Coffre, Usage, UNREADABLE},
    http::principal,
    ops, prefs, string,
};
use serde_json::{json, Value};
use std::cell::RefCell;
use time::{Date, Month, PrimitiveDateTime, Time};

type Res<T> = Result<T, String>;
const RELEVES: [Usage; 2] = [Usage::Parc, Usage::Veille];

/// Un relevé complet, avec ce qui dit d’où il vient et de quand il date.
pub(crate) struct Releve {
    pub(crate) server: String,
    pub(crate) user: String,
    pub(crate) stamp: String,
    pub(crate) hosts: Fiches,
}
impl Releve {
    fn contenu(&self) -> Value {
        json!({"server":self.server,"user":self.user,"stamp":self.stamp,"hosts":*self.hosts})
    }
    /// Un contenu sans heure ou sans poste ne peut rien montrer.
    fn relire(mut contenu: Value) -> Res<Self> {
        let hosts = match contenu.get_mut("hosts").map(Value::take) {
            Some(Value::Array(hosts)) if !hosts.is_empty() => hosts,
            _ => return Err(UNREADABLE.into()),
        };
        let stamp = string(&contenu["stamp"]).to_owned();
        heure(&stamp).ok_or(UNREADABLE)?;
        Ok(Self {
            server: string(&contenu["server"]).into(),
            user: string(&contenu["user"]).into(),
            stamp,
            hosts: hosts.into(),
        })
    }
}
/// Suite d’un relevé reçu.
#[derive(Debug, PartialEq)]
pub(crate) enum Suite {
    Garde,
    /// Le technicien n’a pas encore dit s’il veut en garder un.
    Demander,
    Rien,
}

fn proprietaire(server: &str, user: &str) -> String {
    format!("{server}\n{user}")
}
fn possesseur(contenu: &Value) -> String {
    proprietaire(string(&contenu["server"]), string(&contenu["user"]))
}
/// Heure d’un relevé, telle que la console l’écrit : 30/12/2026 18:24:00.
pub(crate) fn heure(stamp: &str) -> Option<PrimitiveDateTime> {
    let parts: Vec<u16> = stamp
        .split(['/', ' ', ':'])
        .map(|s| s.parse().ok())
        .collect::<Option<_>>()?;
    let [jour, mois, an, h, m, s] = parts[..] else {
        return None;
    };
    let petit = |n: u16| u8::try_from(n).ok();
    let mois = Month::try_from(petit(mois)?).ok()?;
    Some(PrimitiveDateTime::new(
        Date::from_calendar_date(an.into(), mois, petit(jour)?).ok()?,
        Time::from_hms(petit(h)?, petit(m)?, petit(s)?).ok()?,
    ))
}
fn maintenant() -> PrimitiveDateTime {
    let t = ops::local_time(clock::utc());
    PrimitiveDateTime::new(t.date(), t.time())
}
/// Jours de calendrier écoulés depuis. Négatif pour une date à venir.
pub(crate) fn jours_depuis(quand: PrimitiveDateTime) -> i64 {
    (maintenant().date() - quand.date()).whole_days()
}
/// Vrai tant que la durée choisie n’est pas dépassée, en jours de calendrier.
pub(crate) fn valable(quand: Option<PrimitiveDateTime>, jours: u8) -> bool {
    jours > 0
        && quand.is_some_and(|q| jours_depuis(q) <= jours.into())
}
/// Durée en vigueur, si le technicien a accepté d’en garder.
fn duree() -> Res<Option<u8>> {
    Ok(prefs::keep_days(None)?.filter(|jours| *jours > 0))
}

/// Retirer les relevés trop anciens, pour tous les comptes. Un fichier illisible suit
/// sa date d’écriture. Rend l’usage, l’heure et l’effectif de ce qui reste.
fn purger(coffre: &Coffre, jours: u8) -> Res<Vec<(Usage, String, usize)>> {
    let restes = RefCell::new(vec![]);
    let garder = |usage, contenu: Option<&Value>, ecrit: Option<std::time::SystemTime>| {
        if !RELEVES.contains(&usage) {
            return true;
        }
        let quand = contenu.map_or_else(
            || {
                let t = ops::local_time(ecrit?.into());
                Some(PrimitiveDateTime::new(t.date(), t.time()))
            },
            |v| heure(string(&v["stamp"])),
        );
        let reste = valable(quand, jours);
        if let Some(v) = contenu.filter(|_| reste) {
            let effectif = v["hosts"].as_array().map_or(0, Vec::len);
            restes
                .borrow_mut()
                .push((usage, string(&v["stamp"]).to_owned(), effectif));
        }
        reste
    };
    coffre.retain(|e, contenu| garder(e.usage, contenu, e.written), &RELEVES)?;
    Ok(restes.into_inner())
}

/// Garder ce relevé. Celui d’un jour précédent passe à côté au lieu d’être remplacé.
pub(crate) fn garder(releve: &Releve) -> Res<Suite> {
    prefs::keeping(|| {
        let jours = match prefs::keep_days(None)? {
            None => return Ok(Suite::Demander),
            Some(0) => return Ok(Suite::Rien),
            Some(jours) => jours,
        };
        let lu = heure(&releve.stamp).ok_or("Relevé sans heure de lecture. Rien n’a été gardé.")?;
        let coffre = Coffre::profile()?;
        let qui = proprietaire(&releve.server, &releve.user);
        // Un ancien fichier illisible ne sert plus à rien : il est remplacé.
        if let Ok(Some(ancien)) = coffre.read(Usage::Parc, &qui) {
            let quand = heure(string(&ancien.value["stamp"]));
            // Une autre fenêtre a déjà gardé plus récent. Une date à venir ne compte pas.
            if quand.is_some_and(|q| q > lu && q <= maintenant()) {
                return Ok(Suite::Rien);
            }
            if quand.is_some_and(|q| q.date() < lu.date()) {
                coffre.write(Usage::Veille, &qui, &ancien.value)?;
            }
        }
        coffre.write(Usage::Parc, &qui, &releve.contenu())?;
        purger(&coffre, jours)?;
        Ok(Suite::Garde)
    })
}
/// Dernier relevé gardé pour ce serveur et ce compte, comparé comme à la connexion.
pub(crate) fn chercher(server: &str, user: &str) -> Res<Option<Releve>> {
    prefs::keeping(|| {
        let Some(jours) = duree()? else {
            return Ok(None);
        };
        let coffre = Coffre::profile()?;
        // Sans serveur, aucun relevé neuf n’efface les anciens. Un fichier retenu par une
        // autre fenêtre attend la fois suivante, et sa date l’écarte déjà.
        let _ = purger(&coffre, jours);
        let (gardes, illisible) = coffre.every(Usage::Parc, possesseur)?;
        let trouve = gardes.into_iter().map(|k| k.value).find(|v| {
            string(&v["server"]) == server
                && !user.is_empty()
                && principal(string(&v["user"])) == principal(user)
                && valable(heure(string(&v["stamp"])), jours)
        });
        match trouve {
            Some(v) => Releve::relire(v).map(Some),
            None if illisible => Err(UNREADABLE.into()),
            None => Ok(None),
        }
    })
}
/// Relevé le plus récent d’un jour antérieur à celui-ci, pour comparer le parc à la
/// veille. Son absence n’est pas une erreur, un fichier illisible en est une.
pub(crate) fn precedent(server: &str, user: &str, stamp: &str) -> Res<Option<Releve>> {
    prefs::keeping(|| {
        let Some(jours) = duree()? else {
            return Ok(None);
        };
        let avant = heure(stamp).ok_or(UNREADABLE)?.date();
        let (coffre, qui) = (Coffre::profile()?, proprietaire(server, user));
        let (mut trouve, mut refus) = (None, None);
        for usage in RELEVES {
            match coffre.read(usage, &qui) {
                Ok(Some(k)) => {
                    let quand = heure(string(&k.value["stamp"])).filter(|q| q.date() < avant);
                    if valable(quand, jours) && trouve.as_ref().is_none_or(|(q, _)| *q < quand) {
                        trouve = Some((quand, k.value));
                    }
                }
                Ok(None) => (),
                Err(e) => refus = Some(e),
            }
        }
        match (trouve, refus) {
            (Some((_, v)), _) => Releve::relire(v).map(Some),
            (None, Some(e)) => Err(e),
            _ => Ok(None),
        }
    })
}

/// Tout ce que ce PC garde, une ligne par usage. Les relevés périmés partent d’abord.
pub(crate) fn etat() -> Res<Value> {
    prefs::keeping(|| {
        let coffre = Coffre::profile()?;
        let jours = prefs::keep_days(None);
        // Une durée illisible n’autorise aucun effacement. Un fichier retenu par une
        // autre fenêtre reste dans la liste.
        let restes = match &jours {
            Ok(n) => purger(&coffre, n.unwrap_or(0)).unwrap_or_default(),
            Err(_) => vec![],
        };
        // Les résumés ont leur propre durée. Illisible, elle n’autorise aucun effacement.
        if let Ok(n) = prefs::summary_days(None) {
            let _ = crate::resumes::purger(&coffre, n.unwrap_or(0));
        }
        let entrees = coffre.entries()?;
        let mut lignes = vec![];
        for usage in Usage::ALL {
            let siens = || entrees.iter().filter(|e| e.usage == usage);
            // Le plus récent est en tête.
            let Some(dernier) = siens().next() else {
                continue;
            };
            let mut ligne = json!({"usage":usage.name(),"label":usage.label(),
                "bytes":siens().map(|e| e.bytes).sum::<u64>(),"files":siens().count(),
                "written":dernier.written.map(|t| ops::stamp(t.into()))});
            let lu = restes
                .iter()
                .filter(|(u, ..)| *u == usage)
                .max_by_key(|(_, s, _)| heure(s));
            if let Some((_, stamp, effectif)) = lu {
                ligne["written"] = json!(stamp);
                ligne["hosts"] = json!(effectif);
            } else if RELEVES.contains(&usage) {
                ligne["problem"] = json!("Illisible");
            }
            lignes.push(ligne);
        }
        for ligne in &mut lignes {
            crate::local::detail(&coffre, ligne);
        }
        let mut etat = json!({"choices":prefs::KEEP_DAYS,"entries":lignes,"stores":crate::local::stores()});
        match jours {
            Ok(n) => etat["days"] = json!(n),
            Err(e) => etat["error"] = json!(e),
        }
        Ok(etat)
    })
}
/// Choisir la durée. Ce qui la dépasse déjà est effacé tout de suite.
pub(crate) fn regler(jours: u8) -> Res<()> {
    prefs::keeping(|| {
        prefs::keep_days(Some(jours))?;
        purger(&Coffre::profile()?, jours).map(drop)
    })
}
/// Effacer tout ce que ce PC garde, tous usages et tous comptes. La durée reste.
pub(crate) fn effacer() -> Res<usize> {
    prefs::keeping(|| Coffre::profile()?.erase_all(&Usage::ALL))
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::coffre::essais::{abimer, bloquer};
    use std::time::Duration;
    const SERVEUR: &str = "https://wapt.exemple.invalid";
    const COMPTE: &str = "technicien";

    /// Heure d’un relevé lu ce nombre de jours plus tôt.
    fn il_y_a(jours: i64, heure: &str) -> String {
        let d = maintenant().date() - time::Duration::days(jours);
        format!("{:02}/{:02}/{} {heure}", d.day(), d.month() as u8, d.year())
    }
    fn lu(stamp: &str, nom: &str) -> Releve {
        Releve {
            server: SERVEUR.into(),
            user: COMPTE.into(),
            stamp: stamp.into(),
            hosts: vec![json!({"uuid":"u-1","name":nom})].into(),
        }
    }
    fn nom(r: Res<Option<Releve>>) -> String {
        r.unwrap()
            .map_or_else(String::new, |r| string(&r.hosts[0]["name"]).into())
    }
    fn gardes() -> Vec<String> {
        let etat = etat().unwrap();
        let lignes = etat["entries"].as_array().unwrap().iter();
        lignes.map(|l| string(&l["usage"]).to_owned()).collect()
    }

    #[test]
    fn rien_ne_se_garde_sans_accord() {
        let releve = lu(&il_y_a(0, "00:00:01"), "PC-1");
        assert_eq!(garder(&releve).unwrap(), Suite::Demander);
        assert_eq!(etat().unwrap()["days"], Value::Null);
        regler(0).unwrap();
        assert_eq!(garder(&releve).unwrap(), Suite::Rien);
        assert!(gardes().is_empty() && nom(chercher(SERVEUR, COMPTE)).is_empty());
        regler(7).unwrap();
        assert_eq!(garder(&releve).unwrap(), Suite::Garde);
        assert_eq!(nom(chercher(SERVEUR, COMPTE)), "PC-1");
        assert!(regler(8).is_err());
        let etat = etat().unwrap();
        assert_eq!(
            (&etat["days"], &etat["choices"]),
            (&json!(7), &json!([0, 1, 7, 30]))
        );
        let ligne = &etat["entries"][0];
        assert_eq!(
            (&ligne["hosts"], &ligne["written"]),
            (&json!(1), &json!(releve.stamp))
        );
        assert!(ligne["bytes"].as_u64().unwrap() > 50 && ligne["problem"].is_null());
    }

    #[test]
    fn le_dernier_releve_d_un_jour_precedent_reste_a_cote() {
        regler(7).unwrap();
        let hier = || nom(precedent(SERVEUR, COMPTE, &il_y_a(0, "23:59:59")));
        for (jour, heure, pc) in [
            (3, "08:00:00", "A"),
            (1, "08:00:00", "B"),
            (1, "17:42:00", "C"),
        ] {
            garder(&lu(&il_y_a(jour, heure), pc)).unwrap();
        }
        // Le premier chargement du jour n’est pas encore gardé : la veille est lisible.
        assert_eq!(hier(), "C");
        assert_eq!(nom(precedent(SERVEUR, COMPTE, &il_y_a(1, "18:00:00"))), "A");
        for (heure, pc) in [("00:00:01", "D"), ("00:00:02", "E")] {
            garder(&lu(&il_y_a(0, heure), pc)).unwrap();
            assert_eq!(
                (nom(chercher(SERVEUR, COMPTE)), hier()),
                (pc.into(), "C".into())
            );
        }
        assert_eq!(gardes(), ["parc", "veille"]);
        // Aucun relevé antérieur n’est une absence, pas une erreur.
        assert!(precedent(SERVEUR, COMPTE, &il_y_a(1, "09:00:00"))
            .unwrap()
            .is_none());
    }

    #[test]
    fn une_autre_fenetre_ne_fait_pas_revenir_un_releve_plus_ancien() {
        regler(30).unwrap();
        garder(&lu(&il_y_a(0, "00:00:02"), "recent")).unwrap();
        assert_eq!(
            garder(&lu(&il_y_a(0, "00:00:01"), "lent")).unwrap(),
            Suite::Rien
        );
        assert_eq!(nom(chercher(SERVEUR, COMPTE)), "recent");
        // L’horloge du PC avançait. Le relevé d’un jour à venir ne bloque pas la suite.
        garder(&lu(&il_y_a(-40, "08:00:00"), "futur")).unwrap();
        garder(&lu(&il_y_a(0, "00:00:03"), "juste")).unwrap();
        assert_eq!(nom(chercher(SERVEUR, COMPTE)), "juste");
        // Celui de tout à l’heure ne passe pas pour celui de la veille.
        let veille = precedent(SERVEUR, COMPTE, &il_y_a(0, "00:00:03"));
        assert!(veille.unwrap().is_none());
    }

    #[test]
    fn la_duree_choisie_efface_ce_qui_la_depasse() {
        regler(7).unwrap();
        garder(&lu(&il_y_a(7, "00:00:01"), "limite")).unwrap();
        assert_eq!(nom(chercher(SERVEUR, COMPTE)), "limite");
        garder(&lu(&il_y_a(6, "00:00:01"), "apres")).unwrap();
        assert_eq!(gardes(), ["parc", "veille"]);
        clock::avancer(Duration::from_secs(86_400));
        // Le plus ancien ne se lit déjà plus, puis disparaît à la première occasion.
        assert!(precedent(SERVEUR, COMPTE, &il_y_a(0, "00:00:01"))
            .unwrap()
            .is_some());
        assert_eq!(gardes(), ["parc"]);
        clock::avancer(Duration::from_secs(86_400));
        // Une connexion sans réponse suffit : rien ne reste au-delà de la durée choisie.
        assert!(chercher(SERVEUR, COMPTE).unwrap().is_none());
        assert!(Coffre::profile().unwrap().entries().unwrap().is_empty());
        assert!(precedent(SERVEUR, COMPTE, &il_y_a(0, "00:00:01"))
            .unwrap()
            .is_none());
        assert!(gardes().is_empty());
        clock::remettre();
        // Réduire la durée agit tout de suite. Zéro retire tout, même l’illisible.
        garder(&lu(&il_y_a(3, "08:00:00"), "A")).unwrap();
        regler(1).unwrap();
        assert!(gardes().is_empty());
        garder(&lu(&il_y_a(0, "00:00:01"), "B")).unwrap();
        abimer(Usage::Veille, &proprietaire(SERVEUR, COMPTE));
        assert_eq!(gardes(), ["parc", "veille"]);
        regler(0).unwrap();
        assert!(gardes().is_empty());
    }

    #[test]
    fn seuls_le_meme_serveur_et_le_meme_compte_retrouvent_leur_releve() {
        regler(7).unwrap();
        garder(&lu(&il_y_a(0, "00:00:01"), "PC-1")).unwrap();
        for compte in [
            "technicien",
            "TECHNICIEN",
            r"EXEMPLE\Technicien",
            "technicien@exemple.invalid",
        ] {
            assert_eq!(nom(chercher(SERVEUR, compte)), "PC-1", "{compte}");
        }
        for (serveur, compte) in [
            (SERVEUR, "autre"),
            (SERVEUR, ""),
            (SERVEUR, r"technicien\autre"),
            ("https://autre.exemple.invalid", COMPTE),
            ("", COMPTE),
        ] {
            assert!(
                chercher(serveur, compte).unwrap().is_none(),
                "{serveur} {compte}"
            );
        }
    }

    #[test]
    fn un_fichier_illisible_se_dit_et_ne_bloque_pas_le_suivant() {
        regler(7).unwrap();
        let qui = proprietaire(SERVEUR, COMPTE);
        abimer(Usage::Parc, &qui);
        assert_eq!(chercher(SERVEUR, COMPTE).err().unwrap(), UNREADABLE);
        assert_eq!(
            precedent(SERVEUR, COMPTE, &il_y_a(0, "00:00:01"))
                .err()
                .unwrap(),
            UNREADABLE
        );
        assert_eq!(etat().unwrap()["entries"][0]["problem"], "Illisible");
        garder(&lu(&il_y_a(0, "00:00:01"), "PC-1")).unwrap();
        assert_eq!(nom(chercher(SERVEUR, COMPTE)), "PC-1");
        assert_eq!(gardes(), ["parc"]);
        // Un contenu sans poste ou sans heure ne peut rien montrer non plus.
        for faux in [
            json!({"stamp":il_y_a(0,"00:00:01"),"hosts":[]}),
            json!({"hosts":[1]}),
            json!(1),
        ] {
            assert!(Releve::relire(faux).is_err());
        }
    }

    #[test]
    fn effacer_ote_tout_et_garde_la_duree() {
        regler(7).unwrap();
        garder(&lu(&il_y_a(1, "08:00:00"), "A")).unwrap();
        garder(&lu(&il_y_a(0, "00:00:01"), "B")).unwrap();
        let coffre = Coffre::profile().unwrap();
        for usage in [Usage::Reprise, Usage::Carnet] {
            coffre
                .write(usage, "https://autre.exemple.invalid", &json!(1))
                .unwrap();
        }
        assert_eq!(gardes(), ["parc", "veille", "reprise", "carnet"]);
        assert_eq!(effacer().unwrap(), 4);
        assert!(gardes().is_empty());
        assert_eq!(etat().unwrap()["days"], 7);
    }

    #[test]
    fn un_echec_d_ecriture_garde_ce_qui_existait() {
        regler(7).unwrap();
        bloquer(true);
        assert!(garder(&lu(&il_y_a(0, "00:00:01"), "PC-1")).is_err());
        bloquer(false);
        assert_eq!(
            garder(&lu(&il_y_a(0, "00:00:01"), "PC-1")).unwrap(),
            Suite::Garde
        );
    }

    #[test]
    fn une_heure_illisible_ne_vaut_aucune_date() {
        assert!(heure("30/12/2026 18:24:00").is_some());
        for faux in [
            "",
            "30/12/2026",
            "31/02/2026 10:00:00",
            "2026-12-30 10:00:00",
            "30/12/2026 25:00:00",
            "x",
        ] {
            assert!(heure(faux).is_none(), "{faux}");
        }
    }
}
