//! Diagnostic explicite. Seul le localisateur Windows fournit les autres contrôleurs.
use super::*;
use crate::directory;
#[cfg(all(windows, not(test)))]
mod live;
#[cfg(test)]
use directory::banc::controleurs as live;

const REFUSED: &str = "Diagnostic limité aux contrôleurs du domaine courant.";
#[cfg(any(windows, test))]
const LOST: &str =
    "Un contrôleur choisi n’est plus dans le relevé de Windows. Relisez l’état des contrôleurs.";
/// Six états lus, aucun service démarré, arrêté ou reconfiguré.
#[cfg(any(windows, test))]
pub(in crate::directory) const SERVICES: [&str; 6] =
    ["NTDS", "Netlogon", "Kdc", "DNS", "DFSR", "W32Time"];

#[cfg(any(test, windows))]
pub(in crate::directory) struct Root {
    pub(in crate::directory) dc: String,
    pub(in crate::directory) sync: String,
    pub(in crate::directory) catalog: String,
    pub(in crate::directory) clock: String,
}

#[cfg(any(test, windows))]
fn flag(value: &str) -> Option<bool> {
    if value.eq_ignore_ascii_case("TRUE") {
        Some(true)
    } else if value.eq_ignore_ascii_case("FALSE") {
        Some(false)
    } else {
        None
    }
}

#[cfg(any(test, windows))]
fn inspect(
    located: (Vec<String>, bool),
    domain: &str,
    lookup: impl FnOnce(&str) -> Option<String>,
    mut read: impl FnMut(Option<&str>) -> Result<Root>,
    check: &dyn Fn() -> Result<()>,
) -> Data {
    let mut rows = Vec::new();
    let mut query = |target: Option<&str>| -> Data {
        check()?;
        let started = Instant::now();
        let result = read(target);
        let ms = started.elapsed().as_millis() as u64;
        check()?;
        match result {
            Ok(root) if controller(&root.dc,domain) && target.is_none_or(|name|name.eq_ignore_ascii_case(&root.dc)) => {
                let observed=directory::card::changed(&root.clock).map(|(_,t)|t);
                let skew=observed.map(|t|t.unix_timestamp()-time::OffsetDateTime::now_utc().unix_timestamp());
                let clock=observed.map(precise_utc);
                Ok(json!({"source":root.dc,"ms":ms,"available":true,
                    "sync":flag(&root.sync),"catalog":flag(&root.catalog),"clock":clock,"skew":skew}))
            }
            Err(_) if target.is_some()=>Ok(json!({"source":target,"ms":ms,"available":false})),
            _=>Err("Contrôleur de session indisponible ou identité de domaine non confirmée. État inconnu.".into())
        }
    };
    let first = query(None)?;
    let pdc = lookup(domain).filter(|name| controller(name, domain));
    check()?;
    let same = pdc.as_deref().is_some_and(|name| {
        first["source"]
            .as_str()
            .is_some_and(|dc| name.eq_ignore_ascii_case(dc))
    });
    rows.push(first);

    let (others, all) = others(
        domain,
        rows[0]["source"].as_str().ok_or(REFUSED)?,
        pdc.as_deref(),
        located.0,
    );
    let mut due = pdc.iter().filter(|_| !same).chain(&others);
    let mut finished = true;
    for dc in &mut due {
        match query(Some(dc)) {
            Ok(row) => rows.push(row),
            Err(why) if why == TIMEOUT => {
                finished = false;
                break;
            }
            Err(why) => return Err(why),
        }
    }
    Ok(
        json!({"rows":rows,"pdcKnown":pdc.is_some(),"pdc":pdc,"locatorComplete":located.1&&all&&finished}),
    )
}
#[cfg(test)]
fn collect(
    domain: &str,
    lookup: impl FnOnce(&str) -> Option<String>,
    read: impl FnMut(Option<&str>) -> Result<Root>,
    check: &dyn Fn() -> Result<()>,
) -> Data {
    inspect((vec![], false), domain, lookup, read, check)
}

#[cfg(any(windows, test))]
fn diagnose(
    snapshot: &mut Value,
    requested: &[Value],
    check: &dyn Fn() -> Result<()>,
) -> Result<()> {
    let available = snapshot["rows"].as_array_mut().ok_or(REFUSED)?;
    for v in requested {
        let name = v.as_str().ok_or(REFUSED)?;
        if !controller(name, &active().domain) {
            return Err(REFUSED.into());
        }
        if !available.iter().any(|r| r["source"] == name) {
            return Err(LOST.into());
        }
    }
    for row in available {
        // Une source devenue injoignable reste annoncée comme telle, sans état.
        if row["available"] != true || !requested.contains(&row["source"]) {
            continue;
        }
        check()?;
        let dc = row["source"].as_str().ok_or(REFUSED)?.to_owned();
        row["services"] = Value::Array(live::services(&dc, check)?);
        check()?;
        row["neighbors"] = live::replication(&dc);
        check()?;
    }
    Ok(())
}

impl Directory {
    pub(crate) fn read_health(&self, req: &Value, stop: &(dyn Fn() -> bool + Sync)) -> Data {
        let selected = match req.get("approved") {
            Some(list)
                if req.as_object().map(|m| m.len()) == Some(2)
                    && req["action"] == "DirectoryHealth" =>
            {
                let items = list
                    .as_array()
                    .filter(|v| (1..=10).contains(&v.len()))
                    .ok_or(REFUSED)?;
                for (i, v) in items.iter().enumerate() {
                    let name = v.as_str().ok_or(REFUSED)?;
                    if !controller(name, &active().domain)
                        || items[..i]
                            .iter()
                            .any(|r| r.as_str().is_some_and(|s| s.eq_ignore_ascii_case(name)))
                    {
                        return Err(REFUSED.into());
                    }
                }
                Some(items)
            }
            None if req == &json!({"action":"DirectoryHealth"}) => None,
            _ => return Err(REFUSED.into()),
        };
        #[cfg(not(any(windows, test)))]
        let _ = selected;
        permitted(false)?;
        if stop() {
            return Err(browse::CANCELLED.into());
        }
        #[cfg(not(any(windows, test)))]
        {
            Err(directory::WINDOWS.into())
        }
        #[cfg(any(windows, test))]
        self.with_account(directory::Scope::Directory, |credential| {
            if credential.is_some_and(|c| !c.domain_account()) {
                return Err(directory::CREDENTIAL.into());
            }
            directory::system::with_user(credential, || {
                let start = Instant::now();
                let check = || {
                    if stop() {
                        Err(browse::CANCELLED.into())
                    } else if start.elapsed() >= Duration::from_secs(30) {
                        Err(TIMEOUT.into())
                    } else {
                        Ok(())
                    }
                };
                let mut snapshot = inspect(
                    locate(&active().domain, &check)?,
                    &active().domain,
                    pdc,
                    |dc| directory::ldap::health_root(dc, &check),
                    &check,
                )?;
                if let Some(selected) = selected {
                    diagnose(&mut snapshot, selected, &check)?;
                }
                Ok(snapshot)
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Root {
        Root {
            dc: "dc.example.test".into(),
            sync: "TRUE".into(),
            catalog: "false".into(),
            clock: "20260622145634.0Z".into(),
        }
    }
    #[test]
    fn no_external_targets_and_no_duplicate_reads() {
        let directory = Directory::default();
        assert_eq!(
            directory.read_health(
                &json!({"action":"DirectoryHealth","server":"dc.example.test"}),
                &|| false
            ),
            Err(REFUSED.into())
        );
        for candidate in ["DC.example.test", "dc.invalid", "other.dc.example.test"] {
            let data = collect(
                "example.test",
                |_| Some(candidate.into()),
                |target| {
                    assert!(target.is_none());
                    Ok(sample())
                },
                &|| Ok(()),
            )
            .unwrap();
            assert_eq!(data["rows"].as_array().unwrap().len(), 1);
            assert_eq!(data["rows"][0]["sync"], true);
            assert_eq!(data["rows"][0]["catalog"], false);
            assert_eq!(data["rows"][0]["clock"], "22/06/2026 · 14:56:34 UTC");
            assert_eq!(data["pdcKnown"], candidate == "DC.example.test");
        }
    }
    #[test]
    fn unavailable_or_incomplete_readings_are_never_reported_as_healthy() {
        let data = collect(
            "example.test",
            |_| Some("pdc.example.test".into()),
            |target| {
                if target.is_some() {
                    Err("PRIVATE".into())
                } else {
                    Ok(Root {
                        sync: "1".into(),
                        catalog: String::new(),
                        clock: "broken".into(),
                        ..sample()
                    })
                }
            },
            &|| Ok(()),
        )
        .unwrap();
        for key in ["clock", "sync", "catalog"] {
            assert!(data["rows"][0][key].is_null())
        }
        assert_eq!(data["rows"][1]["available"], false);
        assert!(!data.to_string().contains("PRIVATE"));
        assert!(collect("example.test", |_| None, |_| panic!(), &|| Err(
            "Annulé".into()
        ))
        .is_err());
    }
}
