//! Les mots de passe n’entrent jamais dans le protocole JSON de la console.
//! Seul le contrôleur, après confirmation d’une fiche relue, ouvre le dialogue.
use super::*;

#[cfg(any(windows, test))]
pub(super) mod generator;

const INVALID: &str =
    "Compte utilisateur ou état du mot de passe non vérifiable. Relisez la fiche.";

pub(crate) fn eligible(o: &Value) -> bool {
    let account = field(o, "account");
    let clean = |s: &str| {
        !s.is_empty()
            && s.len() <= 512
            && !s.chars().any(|c| {
                c.is_control() || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
            })
    };
    let stamp = field(o, "pwdStamp");
    o["kind"] == "user"
        && clean(account)
        && clean(field(o, "name"))
        && clean(field(o, "dn"))
        && account.encode_utf16().count() <= 64
        && !account.ends_with('$')
        && (stamp == "0" || recovery::filetime(stamp).is_some())
        && o["flags"]
            .as_u64()
            .and_then(|v| u32::try_from(v).ok())
            .is_some_and(|flags| {
                flags & 0x40000 == 0
                    && membership::ordinary_account(browse::Kind::User, &flags.to_string(), "513")
                        .is_ok()
            })
}

/// Un compte désactivé, tout juste créé, reçoit son mot de passe avant sa réactivation.
/// L’état désactivé fait partie de la demande et l’annuaire doit encore le confirmer à l’envoi.
pub(crate) fn arriving(o: &Value) -> bool {
    let mut active = o.clone();
    o["flags"].as_u64().is_some_and(|flags| {
        active["flags"] = json!(flags & !2);
        flags & 2 != 0 && eligible(&active)
    })
}

pub(crate) fn question(req: &Value) -> Result<String> {
    let o = &req["object"];
    let disabled = req["operation"] == "passwordReset" && arriving(o);
    if req["action"] != "DirectoryPassword"
        || req.as_object().map(|m| m.len()) != Some(3)
        || o.as_object().map(|m| m.len()) != Some(7)
        || !(disabled || eligible(o))
    {
        return Err(INVALID.into());
    }
    let (verb, note) = match req["operation"].as_str() {
        Some("passwordChange") => ("Changer", "Le mot de passe actuel est requis. Une erreur de saisie peut contribuer au verrouillage du compte."),
        Some("passwordReset") if disabled => ("Définir", "Cette opération exige une délégation de réinitialisation. Le compte est désactivé et le restera. Le changement à la prochaine ouverture de session est proposé par défaut."),
        Some("passwordReset") => ("Réinitialiser", "Cette opération exige une délégation de réinitialisation. Elle peut rendre des données chiffrées inaccessibles. Le changement à la prochaine ouverture de session est proposé par défaut."),
        _ => return Err(INVALID.into())
    };
    permitted(false)?;
    browse::Request::parse(
        &json!({"action":"DirectoryBrowse","op":"detail","kind":"user","id":o["id"],"dn":o["dn"]}),
    )?;
    let old = if disabled { "" } else { " Après validation, l’ancien mot de passe ne sera plus utilisable." };
    Ok(format!("{verb} le mot de passe AD de « {} » ({}) ?\n{}\n\n{note}\nLa saisie se fera dans une fenêtre Windows.{old}",field(o,"name"),field(o,"account"),field(o,"dn")))
}

impl Directory {
    pub(super) fn password(
        &mut self,
        req: &Value,
        item: Value,
        stop: &(dyn Fn() -> bool + Sync),
    ) -> Data {
        self.clear_plans();
        question(req)?;
        if stop() {
            return Err(browse::CANCELLED.into());
        }
        #[cfg(windows)]
        {
            let start = Instant::now();
            let change = req["operation"] == "passwordChange";
            let Some(secrets) = password_prompt::ask(
                crate::window::owner(),
                field(&req["object"], "account"),
                change,
            )?
            else {
                return Ok(
                    json!({"cancelled":true,"message":"Saisie annulée. Aucune modification envoyée."}),
                );
            };
            if stop() || start.elapsed() > Duration::from_secs(120) {
                return Err("Saisie interrompue ou expirée. Aucune modification envoyée.".into());
            }
            let mut receipt = self.recorded(item, |directory| {
                directory.with_account(Scope::Directory, |credential| {
                    if credential.is_some_and(|c| !c.domain_account()) {
                        return Err(CREDENTIAL.into());
                    }
                    system::with_user(credential, || {
                        journal::classify_change(ldap::password::run(req, &secrets, stop))
                    })
                })
            })?;
            // Indication de relecture interne, ajoutée après journalisation.
            // La vue ne reçoit ni la saisie ni ce critère de vérification.
            if receipt["verified"] == true {
                receipt["mustChange"] = json!(secrets.must_change);
            }
            Ok(receipt)
        }
        #[cfg(not(windows))]
        {
            let _ = item;
            Err(WINDOWS.into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn un_compte_desactive_recoit_un_mot_de_passe_mais_n_en_change_pas() {
        let o = |flags: u32| json!({"id":"12345678-1234-1234-1234-123456789abc","name":"Exemple","account":"exemple","dn":format!("CN=Exemple,{}",active().scope),"kind":"user","flags":flags,"pwdStamp":"0"});
        let ask = |op: &str, flags: u32| question(&json!({"action":"DirectoryPassword","operation":op,"object":o(flags)}));
        assert!(ask("passwordReset", 514).unwrap().contains("Le compte est désactivé et le restera"));
        assert!(!ask("passwordReset", 514).unwrap().contains("l’ancien mot de passe"));
        assert!(!ask("passwordReset", 512).unwrap().contains("restera"));
        assert!(ask("passwordChange", 514).is_err());
        // Carte à puce obligatoire, contrôleur de domaine : le refus ordinaire demeure.
        for flags in [514 | 0x40000, 514 | 0x2000] {
            assert!(ask("passwordReset", flags).is_err(), "{flags}");
        }
        assert!(!arriving(&o(512)) && !eligible(&o(514)));
    }
    #[test]
    fn only_a_current_individual_user_with_a_password_stamp_can_open_the_prompt() {
        let o = json!({"id":"12345678-1234-1234-1234-123456789abc","name":"Exemple","account":"exemple","dn":format!("CN=Exemple,{}",active().scope),"kind":"user","flags":512,"pwdStamp":"0"});
        assert!(eligible(&o));
        for (k, v) in [
            ("flags", json!(514)),
            ("flags", json!(4096)),
            ("flags", json!(262656)),
            ("flags", json!(524800)),
            ("flags", json!(u64::MAX)),
            ("kind", json!("group")),
            ("pwdStamp", json!("inconnu")),
            ("account", json!("abc$")),
            ("name", json!("a\nb")),
        ] {
            let mut bad = o.clone();
            bad[k] = v;
            assert!(!eligible(&bad), "{k}");
        }
        for op in ["passwordChange", "passwordReset"] {
            let mut r = json!({"action":"DirectoryPassword","operation":op,"object":o});
            assert!(question(&r).unwrap().contains("exemple"));
            r["value"] = Value::Null;
            assert!(question(&r).is_err());
            r.as_object_mut().unwrap().remove("value");
            r["object"]["target"] = Value::Null;
            assert!(question(&r).is_err());
        }
    }
}
