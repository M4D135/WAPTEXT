//! Assistance Windows LAPS du seul objet AD déjà résolu. Ni historique,
//! ni compte de récupération, ni persistance. Formats [MS-ADA2] 2.64 et 2.66.
use super::*;
pub(super) struct Record {
    pub account: String,
    pub expiry: String,
    pub password: Zeroizing<String>,
}
fn display_time(text: &str) -> String {
    let Some(ticks) = text.parse::<i64>().ok().filter(|n| *n > 0) else {
        return "Non indiquée".into();
    };
    let Ok(t) = time::OffsetDateTime::from_unix_timestamp(ticks / 10_000_000 - 11_644_473_600)
    else {
        return "Non indiquée".into();
    };
    let (t, suffix) = match time::UtcOffset::local_offset_at(t) {
        Ok(offset) => (t.to_offset(offset), ""),
        Err(_) => (t, " UTC"),
    };
    format!(
        "{:02}/{:02}/{:04} {:02}:{:02}{suffix}",
        t.day(),
        t.month() as u8,
        t.year(),
        t.hour(),
        t.minute()
    )
}
fn protected_body(data: &[u8]) -> Result<&[u8]> {
    let header = data.get(..16).ok_or(NO_LAPS)?;
    let len = u32::from_le_bytes(header[8..12].try_into().map_err(|_| NO_LAPS)?) as usize;
    if len == 0 || len > 65536 || data.len() != 16 + len || header[12..] != [0; 4] {
        return Err(NO_LAPS.into());
    }
    Ok(&data[16..])
}
fn from_json(s: &str, expiry: &str) -> Result<Record> {
    let mut value: Value = serde_json::from_str(s).map_err(|_| NO_LAPS)?;
    if !value.is_object() {
        return Err(NO_LAPS.into());
    }
    let Value::String(pw) = value["p"].take() else {
        return Err(NO_LAPS.into());
    };
    let password = Zeroizing::new(pw);
    if password.is_empty() || password.len() > 4096 || password.contains('\0') {
        return Err(NO_LAPS.into());
    }
    let account = field(&value, "n");
    if account.is_empty()
        || account.len() > 256
        || account.chars().any(char::is_control)
        || account == password.as_str()
    {
        return Err(NO_LAPS.into());
    }
    Ok(Record {
        account: account.to_owned(),
        password,
        expiry: display_time(expiry),
    })
}

#[cfg(any(windows, test))]
pub(super) fn read(
    encrypted: Option<Zeroizing<Vec<u8>>>,
    plain: Option<Zeroizing<String>>,
    expiry: &str,
) -> Result<Record> {
    // Ne jamais réessayer avec une autre source si le service de protection
    // de Windows refuse l’accès au secret chiffré.
    if let Some(data) = encrypted {
        let json = system::delegated(protected_body(&data)?)?;
        from_json(&json, expiry)
    } else {
        from_json(&plain.ok_or(NO_LAPS)?, expiry)
    }
}
impl Directory {
    pub(super) fn laps_result(&mut self, target: String, record: Record) -> Value {
        self.reset_laps();
        self.secret = Some(Temporary {
            target,
            since: Instant::now(),
            password: record.password,
        });
        json!({"account":record.account,"expiry":record.expiry})
    }
    pub(super) fn copy_laps(&mut self, v: &Value) -> Data {
        let name = target(field(v, "target"))?;
        let secret = self
            .secret
            .take()
            .filter(|s| s.target == name && s.since.elapsed() < LAPS_LIFE)
            .ok_or(LAPS_REFRESH)?;
        #[cfg(windows)]
        {
            let sequence = crate::desktop::copy(secret.password.as_str())?;
            self.clipboard = Some(CopyGuard {
                sequence,
                since: Instant::now(),
            });
            Ok(json!({"message":"Copie temporaire pendant 30 secondes."}))
        }
        #[cfg(not(windows))]
        {
            drop(secret.password);
            Err(WINDOWS.into())
        }
    }
}

/// Mot de passe fictif déjà lu, pour les essais qui couvrent la fenêtre.
#[cfg(test)]
impl Directory {
    pub(crate) fn remember_secret(&mut self, target: &str) {
        let record = from_json(r#"{"n":"CompteA","p":"fictif","t":"123"}"#, "0").unwrap();
        self.laps_result(target.into(), record);
        self.clipboard = Some(CopyGuard {
            #[cfg(windows)]
            sequence: 0,
            since: Instant::now(),
        });
    }
    pub(crate) fn remembers_secret(&self) -> bool {
        self.secret.is_some() || self.clipboard.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Record {
        from_json(r#"{"n":"CompteA","p":"fictif","t":"123"}"#, "0").unwrap()
    }
    #[test]
    fn sortie_laps_limitee_au_compte_et_a_la_date() {
        let mut dir = Directory::default();
        let data = dir.laps_result("PC-A".into(), fixture());
        assert_eq!(data, json!({"account":"CompteA","expiry":"Non indiquée"}));
        assert!(dir
            .run(&json!({"action":"CopyLaps","target":"PC-B"}))
            .is_err());
        assert!(dir.secret.is_none());
        for v in [
            r#"{"n":"Compte","p":null}"#,
            "fictif",
            r#"{"n":"fictif","p":"fictif"}"#,
        ] {
            let err = from_json(v, "0").err().unwrap();
            assert!(!err.contains("fictif"));
        }
    }
    #[test]
    fn laps_expire_et_effacement_explicite() {
        let mut dir = Directory::default();
        dir.laps_result("PC-A".into(), fixture());
        dir.secret.as_mut().unwrap().since = Instant::now() - LAPS_LIFE;
        dir.expire();
        assert!(dir.secret.is_none());
        dir.laps_result("PC-A".into(), fixture());
        dir.run(&json!({"action":"ResetLaps"})).unwrap();
        assert!(dir.secret.is_none());
    }
    #[test]
    fn enveloppes_incompletes_et_taille_incoherente_refusees() {
        for raw in [vec![], vec![0; 16], vec![0; 32], vec![255; 17]] {
            assert!(protected_body(&raw).is_err());
        }
        let mut fake = vec![0; 19];
        fake[8] = 3;
        assert_eq!(protected_body(&fake).unwrap(), &[0, 0, 0]);
        fake[12] = 1;
        assert!(protected_body(&fake).is_err());
    }
}
