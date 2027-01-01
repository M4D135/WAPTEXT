//! Assistance Windows LAPS du seul objet AD déjà résolu. Ni historique,
//! ni compte de récupération, ni persistance. Formats [MS-ADA2] 2.64 et 2.66.
use super::*;
pub(super) struct Record {
    pub account: String,
    pub expiry: String,
    pub password: Zeroizing<String>,
    /// Objet ordinateur lu, pour le reçu local.
    pub id: String,
    pub dn: String,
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
        id: String::new(),
        dn: String::new(),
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
    pub(super) fn keep(&mut self, target: String, password: Zeroizing<String>, receipt: Value) {
        self.secret = Some(Temporary {
            target,
            since: Instant::now(),
            password,
            receipt,
        });
    }
    /// Une seule copie par lecture. Le secret est retiré avant même l’essai.
    pub(super) fn copy_secret(&mut self, target: &str, refresh: &str) -> Data {
        let secret = self
            .secret
            .take()
            .filter(|s| s.target == target && s.since.elapsed() < LAPS_LIFE)
            .ok_or(refresh)?;
        // Les essais n’écrivent jamais dans le presse-papiers de la machine.
        #[cfg(any(windows, test))]
        {
            self.clipboard = Some(CopyGuard {
                #[cfg(all(windows, not(test)))]
                sequence: crate::desktop::copy(secret.password.as_str())?,
                #[cfg(all(windows, test))]
                sequence: 0,
                since: Instant::now(),
            });
            Ok(secret.receipt)
        }
        #[cfg(not(any(windows, test)))]
        {
            drop((secret.password, secret.receipt));
            Err(WINDOWS.into())
        }
    }
    /// Reçu local d’une consultation ou d’une copie, puis derniers reçus. Le mot de passe
    /// n’arrive jamais ici. Un reçu manqué se dit, il ne retire pas ce qui a été lu.
    fn laps_receipt(&self, operation: &str, receipt: &Value, reply: &mut Value) {
        let mut item = receipt.clone();
        item["operation"] = json!(operation);
        let kept = self.journal_owner().and_then(|owner| journal::laps_receipt(&owner, item));
        match kept {
            Ok(rows) => reply["receipts"] = rows,
            Err(_) => reply["warning"] = json!("Le reçu local n’a pas pu être écrit dans le profil Windows."),
        }
    }
    pub(super) fn laps_result(&mut self, target: String, record: Record, legacy: Option<String>) -> Value {
        self.reset_laps();
        let receipt = json!({"type":"action","kind":"computer","state":"verified","name":target,
            "id":record.id,"dn":record.dn,"managed":record.account,"expiry":record.expiry});
        let mut reply = json!({"account":record.account,"expiry":record.expiry,"legacy":legacy,"left":LAPS_LIFE.as_secs()});
        self.laps_receipt("lapsRead", &receipt, &mut reply);
        self.keep(target, record.password, receipt);
        reply
    }
    pub(super) fn copy_laps(&mut self, v: &Value) -> Data {
        let name = target(field(v, "target"))?;
        let receipt = self.copy_secret(&name, LAPS_REFRESH)?;
        let mut reply = json!({"left":COPY_LIFE.as_secs(),"message":"Mot de passe copié. Le presse-papiers est vidé après 30 secondes s’il n’a pas changé."});
        self.laps_receipt("lapsCopy", &receipt, &mut reply);
        Ok(reply)
    }
}

/// Mot de passe fictif déjà lu, pour les essais qui couvrent la fenêtre.
#[cfg(test)]
impl Directory {
    pub(crate) fn remember_secret(&mut self, target: &str) {
        let record = from_json(r#"{"n":"CompteA","p":"fictif","t":"123"}"#, "0").unwrap();
        self.laps_result(target.into(), record, None);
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
        let data = dir.laps_result("PC-A".into(), fixture(), None);
        assert_eq!((&data["account"], &data["expiry"], &data["left"]), (&json!("CompteA"), &json!("Non indiquée"), &json!(60)));
        assert!(data["legacy"].is_null() && !data.to_string().contains("fictif"));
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
        dir.laps_result("PC-A".into(), fixture(), None);
        dir.secret.as_mut().unwrap().since = Instant::now() - LAPS_LIFE;
        dir.expire();
        assert!(dir.secret.is_none());
        dir.laps_result("PC-A".into(), fixture(), None);
        dir.run(&json!({"action":"ResetLaps"})).unwrap();
        assert!(dir.secret.is_none());
    }
    #[test]
    fn chaque_consultation_et_chaque_copie_laissent_un_recu_sans_mot_de_passe() {
        let mut dir = Directory::default();
        let ask = |dir: &mut Directory| dir.run(&json!({"action":"CopyLaps","target":"PC-A"}));
        dir.laps_result("PC-A".into(), fixture(), None);
        let copied = ask(&mut dir).unwrap();
        assert_eq!(copied["left"], 30);
        assert!(copied["warning"].is_null());
        // Une seule copie : la seconde demande une nouvelle lecture et n’inscrit rien.
        assert!(ask(&mut dir).is_err());
        let rows = dir.records(&json!({"op":"read"})).unwrap();
        let rows = rows.as_array().unwrap();
        let kinds: Vec<_> = rows.iter().map(|r| field(r, "operation")).collect();
        assert_eq!(kinds, ["lapsCopy", "lapsRead"]);
        for r in rows {
            assert_eq!((field(r, "name"), field(r, "managed"), field(r, "expiry")), ("PC-A", "CompteA", "Non indiquée"));
            assert!(r["time"].is_i64() && !r.to_string().contains("fictif"));
        }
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
