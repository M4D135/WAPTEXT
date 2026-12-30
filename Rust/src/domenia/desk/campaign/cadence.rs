//! Complément facultatif pour les profils existants. Toutes les valeurs
//! passent les mêmes contrôles depuis le formulaire et le partage JSON.
use super::*;
use serde::{Deserialize, Serialize};
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(in crate::domenia::desk) struct Cadence {
    user_minutes: Option<u64>,
    computer_minutes: Option<u64>,
    group_minutes: Option<u64>,
    widget_batch: u64,
    widget_start: u64,
    widget_end: u64,
    probe_batch: u64,
    probe_start: u64,
    probe_end: u64,
    slow_ms: u64,
}

impl Cadence {
    pub(in crate::domenia::desk) fn validate(&self) -> Result<(), String> {
        if [self.user_minutes, self.computer_minutes, self.group_minutes]
            .into_iter()
            .flatten()
            .any(|t| !(5..=10080).contains(&t))
        {
            return Err("Indiquez une validité de 5 à 10 080 minutes par type d’objet ou laissez le champ vide.".into());
        }
        if !(100..=60000).contains(&self.slow_ms) {
            return Err("Choisissez un seuil de lenteur de 100 à 60 000 ms.".into());
        }
        for (start, end, batch) in [
            (self.widget_start, self.widget_end, self.widget_batch),
            (self.probe_start, self.probe_end, self.probe_batch),
        ] {
            if start >= end || end > 24 || !(1..=20).contains(&batch) {
                return Err("Chaque plage UTC doit se terminer après son début et chaque lot doit contenir 1 à 20 lectures.".into());
            }
        }
        Ok(())
    }
    pub(in crate::domenia::desk) fn describe(&self) -> String {
        let minutes = |opt: Option<u64>| {
            opt.map(|m| format!("{m} min"))
                .unwrap_or_else(|| "défaut".into())
        };
        format!("Utilisateurs · {} · postes · {} · groupes · {}\nLots de widgets · {} entre {} et {} h UTC\nLots de sondes expirées · {} entre {} et {} h UTC\nSeuil de lenteur · {} ms",
            minutes(self.user_minutes),minutes(self.computer_minutes),minutes(self.group_minutes),self.widget_batch,self.widget_start,self.widget_end,self.probe_batch,self.probe_start,self.probe_end,self.slow_ms)
    }
}
pub(in crate::domenia::desk) fn parse(
    policy: &Value,
    input: &Value,
    batch: u64,
) -> Result<Value, String> {
    let c = &policy["cadence"];
    let opt = |k: &str| -> Result<Option<u64>, String> {
        match input.get(k) {
            None => Ok(c[k].as_u64()),
            Some(Value::String(s)) if s.trim().is_empty() => Ok(None),
            Some(Value::String(s)) => s
                .trim()
                .parse::<u64>()
                .map(Some)
                .map_err(|_| "Paramètre de collecte incorrect.".to_owned()),
            _ => Err(INVALID.into()),
        }
    };
    let n = |k: &str, fallback| -> Result<u64, String> {
        let value = opt(k)?;
        if value.is_none() && input.get(k).is_some() {
            return Err("Complétez la plage, la taille du lot et le seuil.".into());
        }
        Ok(value.unwrap_or(fallback))
    };
    let next = Cadence {
        user_minutes: opt("userMinutes")?,
        computer_minutes: opt("computerMinutes")?,
        group_minutes: opt("groupMinutes")?,
        widget_batch: n("widgetBatch", batch)?,
        widget_start: n("widgetStart", 0)?,
        widget_end: n("widgetEnd", 24)?,
        probe_batch: n("probeBatch", 5)?,
        probe_start: n("probeStart", 0)?,
        probe_end: n("probeEnd", 24)?,
        slow_ms: n("slowMs", 2000)?,
    };
    next.validate()?;
    Ok(json!(next))
}

pub(in crate::domenia::desk) fn ttl_for(policy: &Value, row: &Value) -> i64 {
    let k = match field(row, "kind") {
        "computer" => "computerMinutes",
        "group" => "groupMinutes",
        "user" => "userMinutes",
        _ => return ttl(policy),
    };
    limit(&policy["cadence"], k, ttl(policy) as u64 / 60).clamp(5, 10080) as i64 * 60
}
pub(in crate::domenia::desk) fn slow(policy: &Value) -> u64 {
    limit(&policy["cadence"], "slowMs", 2000).clamp(100, 60000)
}

pub(in crate::domenia::desk) fn bulk(
    policy: &Value,
    widgets: bool,
    hour: u64,
) -> Result<usize, String> {
    let c = &policy["cadence"];
    let (a, b, n, default, what) = if widgets {
        (
            "widgetStart",
            "widgetEnd",
            "widgetBatch",
            limit(policy, "batch", 5),
            "widgets",
        )
    } else {
        ("probeStart", "probeEnd", "probeBatch", 5, "sondes")
    };
    let (start, end) = (limit(c, a, 0), limit(c, b, 24));
    if !(start..end).contains(&hour) {
        return Err(format!("Hors plage des lots de {what} · {start} à {end} h UTC. Une lecture individuelle reste disponible."));
    }
    Ok(limit(c, n, default).clamp(1, 20) as usize)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_defaults_and_families_are_independent() {
        let mut policy = json!({"campaignMinutes":90,"batch":4});
        assert_eq!(bulk(&policy, true, 23).unwrap(), 4);
        let user = json!({"kind":"user"});
        assert_eq!(ttl_for(&policy, &user), 5400);
        let extra=parse(&policy,&json!({"userMinutes":"15","groupMinutes":"180","widgetStart":"8","widgetEnd":"19","probeStart":"14","probeEnd":"23","probeBatch":"2","widgetBatch":"1","slowMs":"750"}),4).unwrap();
        policy["cadence"] = extra;
        assert_eq!(ttl_for(&policy, &user), 900);
        assert_eq!(ttl_for(&policy, &json!({"kind":"computer"})), 5400);
        assert_eq!(ttl_for(&policy, &json!({"kind":"group"})), 10800);
        assert_eq!(bulk(&policy, true, 8).unwrap(), 1);
        assert!(bulk(&policy, true, 19).is_err());
        assert_eq!(bulk(&policy, false, 19).unwrap(), 2);
        assert!(bulk(&policy, false, 8).is_err());
        assert_eq!(slow(&policy), 750);
        let mut reset = policy.clone();
        reset["cadence"] = parse(&policy, &json!({"userMinutes":""}), 4).unwrap();
        assert_eq!(ttl_for(&reset, &user), 5400);
        assert_eq!(bulk(&reset, false, 16).unwrap(), 2);
        for bad in [
            json!({"groupMinutes":"4"}),
            json!({"probeBatch":"21"}),
            json!({"widgetEnd":"8"}),
            json!({"slowMs":"0"}),
            json!({"computerMinutes":-1}),
        ] {
            assert!(parse(&policy, &bad, 4).is_err());
        }
    }
}
