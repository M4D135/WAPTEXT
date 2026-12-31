//! Redémarrage annoncé à la personne, avec un délai tenu par le poste lui-même.
//! Fermer la console n’arrête pas le compte à rebours. L’annulation passe par le même canal.
use super::*;

const NONE_PENDING: u32 = 1116;
/// Durées proposées, en minutes. Zéro n’existe pas : Windows ne pourrait plus annuler.
const DELAYS: [u32; 5] = [5, 10, 15, 30, 60];

pub(super) fn delay(v: &Value) -> Res<u32> {
    v.as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .filter(|n| DELAYS.contains(n))
        .ok_or_else(|| "Délai hors de la liste. Rien n’a été envoyé.".into())
}
pub(super) fn notice(minutes: u32, force: bool) -> String {
    format!(
        "Le service informatique redémarre ce poste dans {minutes} minutes. Enregistrez votre travail et fermez vos applications.{}",
        if force { " Les applications encore ouvertes seront fermées." } else { "" }
    )
}
/// Question posée avant l’envoi, avec le texte exact que Windows affichera.
pub(super) fn order(v: &Value, name: &str, request: &mut Value) -> Res<String> {
    let (minutes, force) = (delay(&v["delay"])?, v["force"] == true);
    request["delay"] = json!(minutes);
    request["force"] = json!(force);
    Ok(format!("Prévenir puis redémarrer {name} dans {minutes} minutes ? Message affiché : « {} »", notice(minutes, force)))
}
fn refusal(code: u32, cancel: bool) -> String {
    // Seuls ces codes disent que rien n’a changé.
    // https://learn.microsoft.com/windows/win32/api/winreg/nf-winreg-initiatesystemshutdownexw
    let known = match code {
        5 => "Accès refusé. Le compte n’a pas le droit d’arrêter ce poste à distance.",
        53 | 1722 => "Poste injoignable pour cette demande. Vérifiez le réseau et le pare-feu.",
        1115 if cancel => "L’arrêt du poste a déjà commencé. Il ne s’annule plus.",
        1115 | 1190 => "Un arrêt ou un redémarrage est déjà prévu sur ce poste. Rien n’a été ajouté.",
        NONE_PENDING => "Aucun redémarrage n’est en attente sur ce poste.",
        1326 => "Authentification Windows refusée. Vérifiez le compte dans Comptes.",
        1 | 21 | 87 | 1191 | 1210 | 1271 | 1314 | 1723 => "Demande refusée par Windows.",
        _ => "",
    };
    let text = if !known.is_empty() {
        crate::effects::refused();
        known
    } else if cancel {
        "Annulation non confirmée. Vérifiez le poste."
    } else {
        // Réponse perdue ou code inattendu : la demande a pu être reçue, elle reste annulable.
        UNCERTAIN
    };
    format!("{text} ({code})")
}

pub(super) trait Clock {
    fn start(&self, message: &str, seconds: u32, force: bool) -> Result<(), u32>;
    fn cancel(&self) -> Result<(), u32>;
}
pub(super) fn announce(c: &dyn Clock, name: &str, v: &Value, stop: Stop<'_>) -> Res<Value> {
    let minutes = delay(&v["delay"])?;
    let force = v["force"] == true;
    check(stop)?;
    c.start(&notice(minutes, force), minutes * 60, force)
        .map_err(|code| refusal(code, false))?;
    Ok(json!({"minutes":minutes,"message":format!(
        "Redémarrage de {name} prévu dans {minutes} minutes, message affiché par Windows. Le compte à rebours continue même si WAPTEXT est fermé.")}))
}
/// Le poste dit depuis quand il tourne, la console sait depuis quand l’annonce est partie. Chaque
/// durée vient d’une seule horloge : un poste mal à l’heure ne trompe pas la comparaison.
pub(super) fn last(os: &Row, since: &Value) -> Value {
    let boot = os.time("LastBootUpTime");
    let since = since.as_i64().and_then(|ms| OffsetDateTime::from_unix_timestamp(ms / 1000).ok());
    let up = os.time("LocalDateTime").zip(boot).map(|(now, boot)| now - boot).filter(|up| !up.is_negative());
    let restarted = up.zip(since).map(|(up, since)| up < OffsetDateTime::now_utc() - since);
    let message = match (boot.map(stamp), restarted) {
        (None, _) => "Windows n’a pas donné la date de démarrage. Rien n’est confirmé.".into(),
        (Some(at), Some(true)) => format!("Redémarrage confirmé par Windows. Dernier démarrage le {at}."),
        (Some(at), Some(false)) => format!("Aucun redémarrage depuis l’annonce. Dernier démarrage le {at}."),
        (Some(at), None) => format!("Dernier démarrage le {at}, selon l’horloge du poste."),
    };
    json!({"boot":boot.map(stamp),"restarted":restarted,"message":message})
}
pub(super) fn cancel(c: &dyn Clock, name: &str) -> Res<Value> {
    if let Err(code) = c.cancel() {
        let said = refusal(code, true);
        // Rien à annuler n’est pas un échec : aucun redémarrage n’attend plus sur le poste.
        return if code == NONE_PENDING { Ok(json!({"message":said})) } else { Err(said) };
    }
    Ok(json!({"message":format!("Redémarrage de {name} annulé. Windows l’annonce à la personne connectée.")}))
}

#[cfg(windows)]
pub(super) mod native {
    use super::*;
    use windows::{
        core::{Error, HSTRING},
        Win32::System::Shutdown::{
            AbortSystemShutdownW, InitiateSystemShutdownExW, SHTDN_REASON_FLAG_PLANNED,
            SHTDN_REASON_MAJOR_OPERATINGSYSTEM, SHTDN_REASON_MINOR_RECONFIG,
        },
    };
    pub(in super::super) struct Remote(HSTRING);
    impl Remote {
        pub(in super::super) fn new(name: &str) -> Self {
            Self(HSTRING::from(format!(r"\\{name}")))
        }
    }
    fn code(e: Error) -> u32 {
        e.code().0 as u32 & 0xffff
    }
    impl Clock for Remote {
        fn start(&self, message: &str, seconds: u32, force: bool) -> Result<(), u32> {
            let reason = SHTDN_REASON_MAJOR_OPERATINGSYSTEM | SHTDN_REASON_MINOR_RECONFIG | SHTDN_REASON_FLAG_PLANNED;
            crate::effects::sending();
            unsafe { InitiateSystemShutdownExW(&self.0, &HSTRING::from(message), seconds, force, true, reason) }.map_err(code)
        }
        fn cancel(&self) -> Result<(), u32> {
            crate::effects::sending();
            unsafe { AbortSystemShutdownW(&self.0) }.map_err(code)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    #[derive(Default)]
    struct Fake {
        sent: RefCell<Vec<String>>,
        code: u32,
    }
    impl Fake {
        fn reply(&self, line: String) -> Result<(), u32> {
            crate::effects::sending();
            self.sent.borrow_mut().push(line);
            if self.code == 0 { Ok(()) } else { Err(self.code) }
        }
    }
    impl Clock for Fake {
        fn start(&self, message: &str, seconds: u32, force: bool) -> Result<(), u32> {
            self.reply(format!("{seconds} {force} {message}"))
        }
        fn cancel(&self) -> Result<(), u32> {
            self.reply("annuler".into())
        }
    }
    #[test]
    fn le_delai_vient_de_la_liste_et_n_est_jamais_nul() {
        let c = Fake::default();
        for bad in [json!(0), json!(1), json!(7), json!(-5), json!("5"), json!(5.5), json!(4294967301u64), json!(null)] {
            assert!(announce(&c, "PC-01", &json!({"delay":bad}), &|| false).unwrap_err().contains("Rien n’a été envoyé"));
        }
        assert_eq!(announce(&c, "PC-01", &json!({"delay":5}), &|| true).unwrap_err(), STOPPED);
        assert!(c.sent.borrow().is_empty());
        let out = announce(&c, "PC-01", &json!({"delay":15,"force":"oui"}), &|| false).unwrap();
        assert_eq!(out["minutes"], 15);
        announce(&c, "PC-01", &json!({"delay":60,"force":true}), &|| false).unwrap();
        let sent = c.sent.borrow();
        assert!(sent[0].starts_with("900 false ") && !sent[0].contains("seront fermées"));
        assert!(sent[1].starts_with("3600 true ") && sent[1].contains("60 minutes") && sent[1].contains("seront fermées"));
    }
    #[test]
    fn un_refus_dit_ce_qui_est_certain() {
        for (code, part) in [(5, "Accès refusé"), (1190, "déjà prévu"), (1115, "déjà prévu"), (1726, "n’a pas confirmé"), (87, "Demande refusée"), (1460, "n’a pas confirmé"), (99, "n’a pas confirmé")] {
            let c = Fake { code, ..Fake::default() };
            let _run = crate::effects::watch();
            let e = announce(&c, "PC-01", &json!({"delay":5}), &|| false).unwrap_err();
            // Un doute garde le bouton Annuler. Un refus certain n’affiche aucun compte à rebours.
            assert_eq!(crate::effects::left().key(), if part == "n’a pas confirmé" { "uncertain" } else { "refused" }, "{code}");
            assert!(e.contains(part) && e.ends_with(&format!("({code})")), "{e}");
            assert_eq!(c.sent.borrow().len(), 1);
        }
        let c = Fake { code: 1116, ..Fake::default() };
        assert!(cancel(&c, "PC-01").unwrap()["message"].as_str().unwrap().starts_with("Aucun redémarrage n’est en attente"));
        for (code, part) in [(5, "Accès refusé"), (1115, "ne s’annule plus"), (1722, "injoignable"), (99, "Annulation non confirmée")] {
            assert!(cancel(&Fake { code, ..Fake::default() }, "PC-01").unwrap_err().contains(part), "{code}");
        }
        assert!(cancel(&Fake::default(), "PC-01").unwrap()["message"].as_str().unwrap().contains("annulé"));
    }
    #[test]
    fn le_dernier_demarrage_se_compare_a_l_annonce() {
        let ago = |minutes: i64| json!((OffsetDateTime::now_utc().unix_timestamp() - minutes * 60) * 1000);
        // Le poste tourne depuis une heure, qu’il soit à l’heure ou resté des années en arrière.
        for (now, boot) in [("20261230100000.000000+060", "20261230090000.000000+060"), ("20010101010000.000000+000", "20010101000000.000000+000")] {
            let os = row(&[("LocalDateTime", now), ("LastBootUpTime", boot)]);
            for (since, expected) in [(ago(65), json!(true)), (ago(55), json!(false)), (ago(0), json!(false)), (json!(null), json!(null)), (json!("hier"), json!(null))] {
                let out = last(&os, &since);
                assert_eq!(out["restarted"], expected, "{now} {since}");
                assert!(out["message"].as_str().unwrap().contains("Dernier démarrage le "));
            }
        }
        // Une date absente ou incohérente ne conclut rien.
        for now in ["", "20261230080000.000000+060"] {
            let out = last(&row(&[("LocalDateTime", now), ("LastBootUpTime", "20261230090000.000000+060")]), &ago(65));
            assert!(out["restarted"].is_null() && !out["message"].as_str().unwrap().contains("confirmé"), "{now}");
        }
        let out = last(&row(&[]), &ago(65));
        assert!(out["boot"].is_null() && out["restarted"].is_null() && out["message"].as_str().unwrap().contains("Rien n’est confirmé"));
    }
}
