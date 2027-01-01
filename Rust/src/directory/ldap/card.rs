//! Projection fermée de la fiche de rapprochement. L’identité est relue
//! sous le DN du premier résultat et doit encore désigner le même ordinateur.
use super::{active, beneath, json, split_dn, Data, Machine};
use time::{Date, Month, Time};

pub(super) const GROUP_LIMIT: usize = 500;
pub(super) const GROUP_DN_LIMIT: usize = 4096;

#[derive(Default)]
pub(super) struct Groups {
    pub(super) partial: bool,
    /// Pourquoi une liste vide n’est pas une preuve d’absence.
    pub(super) doubt: Option<&'static str>,
    pub(super) rows: Vec<String>,
    length: usize,
}
impl Groups {
    pub(super) fn push(&mut self, dn: String) {
        if dn.len() > GROUP_DN_LIMIT
            || self.rows.len() >= GROUP_LIMIT
            || self.length + dn.len() > 256 * 1024
            || dn.chars().any(char::is_control)
            || !split_dn(&dn).is_some_and(|(rdn, parent)| {
                rdn.get(..3).is_some_and(|s| s.eq_ignore_ascii_case("CN="))
                    && rdn.len() > 3
                    && beneath(parent, &active().scope)
            })
        {
            self.partial = true;
            return;
        }
        self.length += dn.len();
        self.rows.push(dn);
    }
}

// AD renvoie whenChanged en UTC au format GeneralizedTime, généralement
// suffixé par ".0Z". Ne pas présenter une donnée incohérente comme valide.
pub(super) fn changed(raw: &str) -> Option<(String, time::OffsetDateTime)> {
    let stamp = raw.strip_suffix('Z')?;
    let stamp = match stamp.split_once('.') {
        Some((base, fraction))
            if !fraction.is_empty() && fraction.bytes().all(|b| b.is_ascii_digit()) =>
        {
            base
        }
        None => stamp,
        _ => return None,
    };
    if stamp.len() != 14 || !stamp.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let month = Month::try_from(stamp[4..6].parse::<u8>().ok()?).ok()?;
    let date = Date::from_calendar_date(stamp[..4].parse().ok()?, month, stamp[6..8].parse().ok()?)
        .ok()?;
    let h = stamp[8..10].parse().ok()?;
    let m = stamp[10..12].parse().ok()?;
    let s = stamp[12..14].parse().ok()?;
    let utc = date.with_time(Time::from_hms(h, m, s).ok()?).assume_utc();
    Some((format!("{date}T{h:02}:{m:02}:{s:02}Z"), utc))
}

/// FILETIME en date UTC. Zéro et « jamais » ne sont pas des échéances.
pub(super) fn expiry(raw: &str) -> Option<String> {
    let ticks = raw.parse::<i64>().ok().filter(|n| *n > 0)?;
    let t = time::OffsetDateTime::from_unix_timestamp(ticks / 10_000_000 - 11_644_473_600).ok()?;
    let (h, m, s) = t.to_hms();
    (2020..2200).contains(&t.year()).then(|| format!("{}T{h:02}:{m:02}:{s:02}Z", t.date()))
}

pub(super) struct Details {
    pub(super) machine: Machine,
    pub(super) name: String,
    pub(super) os: String,
    pub(super) flags: String,
    pub(super) modified: String,
    /// Échéance du mot de passe LAPS. Vide : aucun, ou droits insuffisants. Rien ne permet de trancher.
    pub(super) laps: String,
    /// Même échéance, écrite par l’ancien LAPS. Son mot de passe n’est jamais demandé.
    pub(super) legacy: String,
    pub(super) groups: Groups,
}
impl Details {
    pub(super) fn present(mut self, target: &str, first: &Machine) -> Data {
        self.machine.check_read(target)?;
        if self.machine != *first || !self.name.eq_ignore_ascii_case(target) {
            return Err("L’identité du poste a changé. Relancez la lecture de l’annuaire.".into());
        }
        if self.os.len() > 256 || self.os.chars().any(char::is_control) {
            self.os.clear();
        }
        let enabled = self
            .flags
            .parse::<u32>()
            .ok()
            .map(|value| value & 0x02 == 0);
        let date = changed(&self.modified).map(|(iso, _)| iso);
        self.groups.rows.sort_unstable();
        self.groups.rows.dedup();
        let partial = enabled.is_none()
            || date.is_none()
            || self.os.trim().is_empty()
            || self.machine.dns.is_empty()
            || self.groups.partial;
        Ok(json!({
            "Name":self.name, "DN":self.machine.dn, "DNS":self.machine.dns,
            "OS":self.os.trim(), "Enabled":enabled, "Changed":date.unwrap_or_default(),
            "LapsExpires":expiry(&self.laps), "LegacyLapsExpires":expiry(&self.legacy), "Groups":self.groups.rows, "GroupsPartial":self.groups.partial, "Partial":partial
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::directory::{Directory, DOMAIN, SITES};
    const ROOT: &str = "OU=990001-DEMO Exempleville,OU=Entreprise Test,DC=wxdemo,DC=local";
    const PC: &str = "PC-DEMO";
    fn details() -> Details {
        let mut groups = Groups::default();
        groups.push(format!("CN=Parc\\, Nord,OU=Groupes,{ROOT}"));
        Details {
            machine: Machine {
                guid: [42; 16],
                dn: format!("CN={PC},{SITES}"),
                dns: format!("{PC}.{DOMAIN}"),
            },
            name: PC.into(),
            os: "Windows 11".into(),
            flags: "4096".into(),
            modified: "20261228130051.0Z".into(),
            laps: "134272188510000000".into(),
            legacy: String::new(),
            groups,
        }
    }

    #[test]
    fn exact_card_has_no_sensitive_or_binary_fields() {
        let source = details().machine;
        let result = details().present(PC, &source).unwrap();
        assert_eq!(
            result,
            json!({
              "Name":PC,"DN":source.dn,"DNS":source.dns,"OS":"Windows 11",
              "Enabled":true,"Changed":"2026-12-28T13:00:51Z","LapsExpires":"2026-06-29T15:00:51Z","LegacyLapsExpires":null,
              "Groups":[format!("CN=Parc\\, Nord,OU=Groupes,{ROOT}")],
              "GroupsPartial":false,"Partial":false
            })
        );
        let mut item = details();
        item.flags = "4098".into();
        item.legacy = "134272188510000000".into();
        let result = item.present(PC, &source).unwrap();
        assert_eq!((&result["Enabled"], &result["LegacyLapsExpires"]), (&json!(false), &json!("2026-06-29T15:00:51Z")));
    }
    #[test]
    fn card_refuses_replaced_object_wrong_dns_or_outside_ou() {
        let source = details().machine;
        let mut item = details();
        item.machine.guid[0] = 1;
        assert!(item.present(PC, &source).is_err());
        let mut item = details();
        item.name = "AUTRE".into();
        assert!(item.present(PC, &source).is_err());
        for outside in [false, true] {
            let mut item = details();
            if outside {
                item.machine.dn = format!("CN={PC},OU=Autre,{ROOT}")
            } else {
                item.machine.dns = "autre.invalid".into()
            }
            let first = item.machine.clone();
            assert!(item.present(PC, &first).is_err());
        }
    }
    #[test]
    fn inaccessible_fields_are_unknown_and_groups_bounded() {
        let source = details().machine;
        let mut item = details();
        item.flags.clear();
        item.modified = "20260230120000Z".into();
        item.os = "invalid\n".into();
        item.laps.clear();
        item.groups.push("CN=Groupe,DC=autre".into());
        for n in 0..=GROUP_LIMIT {
            item.groups.push(format!("CN=Groupe-{n},{ROOT}"))
        }
        let result = item.present(PC, &source).unwrap();
        assert_eq!(result["Partial"], true);
        assert_eq!(result["GroupsPartial"], true);
        assert!(result["Enabled"].is_null());
        assert_eq!(result["Changed"], "");
        assert_eq!(result["OS"], "");
        assert!(result["LapsExpires"].is_null(), "Une date absente ne prouve pas l’absence de LAPS");
        for raw in ["0", "-1", "9223372036854775807", "demain", "1"] {
            assert_eq!(expiry(raw), None, "{raw}");
        }
        assert_eq!(result["Groups"].as_array().unwrap().len(), GROUP_LIMIT);
        assert!(!result.to_string().contains("DC=autre"));
    }
    #[test]
    fn no_batch_projection_filter_or_scope_allowed() {
        let mut directory = Directory::default();
        for other in [
            "filter",
            "attributes",
            "scope",
            "targets",
            "base",
            "action2",
        ] {
            let mut input = json!({"action":"DirectoryCard","target":PC});
            input[other] = json!("*");
            assert!(directory.run(&input).unwrap_err().contains("uniquement"));
        }
        for target in [
            "",
            "*.example",
            "PC-A,PC-B",
            "10.0.0.1",
            "PC-DEMO.invalid",
            "PC*)(name=*",
        ] {
            assert!(directory
                .run(&json!({"action":"DirectoryCard","target":target}))
                .is_err());
        }
    }
}
