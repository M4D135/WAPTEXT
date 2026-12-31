//! Contrôle rapide : six lectures, toujours dans le même ordre, sans rien écrire.
//! Une lecture refusée reste inconnue et n’arrête pas les autres. La comparaison se fait dans la page.
use super::*;

const TITLES: [(&str, &str); 6] = [
    ("ping", "Réponse au ping"),
    ("service", "Service WAPT"),
    ("disks", "Disques"),
    ("memory", "Mémoire"),
    ("clock", "Horloge"),
    ("boot", "Dernier démarrage"),
];
/// Au-delà, Kerberos refuse d’habitude les connexions.
const DRIFT: f64 = 300.;
const OLD: i64 = 30;

/// `values` : nombres comparables d’une lecture à l’autre, par nom.
fn line(key: &str, state: &str, text: String, values: Value) -> Value {
    let title = TITLES.iter().find(|t| t.0 == key).map_or("", |t| t.1);
    let at = OffsetDateTime::now_utc().unix_timestamp() * 1000;
    json!({"key":key,"title":title,"state":state,"text":text,"values":values,"at":at})
}
fn lost(key: &str, reason: &str) -> Value {
    line(key, "unknown", safe(reason), json!({}))
}
fn answer(found: Option<(String, Option<u32>)>) -> Value {
    match found {
        // Un pare-feu qui ignore le ping n’est pas une panne.
        Some((ip, None)) => line("ping", "warn", format!("{ip} · sans réponse au ping"), json!({})),
        Some((ip, Some(ms))) => line("ping", "ok", format!("{ip} · {ms} ms"), json!({"ms":ms})),
        None => line("ping", "bad", "Nom introuvable dans le DNS".into(), json!({})),
    }
}
pub(super) fn ping(name: &str, local: bool) -> Value {
    if cfg!(windows) {
        answer(network::once(name, local))
    } else {
        lost("ping", WINDOWS)
    }
}

fn service(c: &dyn Cim) -> Res<Value> {
    let Some(s) = support::agent(c)? else {
        return Ok(line("service", "bad", "Service introuvable sur ce poste".into(), json!({})));
    };
    let mode = match s.raw("StartMode") {
        "Auto" => "automatique",
        "Manual" => "à la demande",
        "Disabled" => "désactivé",
        _ => "mode inconnu",
    };
    let (state, text) = match s.raw("State") {
        "Running" if mode == "désactivé" => ("warn", "En cours"),
        "Running" => ("ok", "En cours"),
        "Stopped" => ("bad", "Arrêté"),
        "" => ("unknown", "État non fourni"),
        _ => ("warn", "En transition ou suspendu"),
    };
    Ok(line("service", state, format!("{text} · {mode}"), json!({})))
}
fn disks(c: &dyn Cim, system: &str) -> Res<Value> {
    let mut rows = c.query("SELECT DeviceID,Size,FreeSpace FROM Win32_LogicalDisk WHERE DriveType=3", 26)?;
    rows.sort_by_cached_key(|r| (!r.is("DeviceID", system), r.text("DeviceID")));
    if rows.is_empty() {
        return Ok(lost("disks", "Aucun volume fixe rendu par Windows."));
    }
    let (mut state, mut text, mut values) = ("ok", vec![], serde_json::Map::new());
    for r in rows {
        let id = r.text("DeviceID");
        let Some((free, size, pct)) = r.disk() else {
            text.push(format!("{id} espace non fourni"));
            if state == "ok" {
                state = "unknown";
            }
            continue;
        };
        if diagnostic::scarce(free, pct) {
            // Le disque système plein bloque Windows et les installations.
            state = if state == "bad" || r.is("DeviceID", system) { "bad" } else { "warn" };
        }
        text.push(format!("{id} {} Gio libres sur {}", tenth(free), tenth(size)));
        values.insert(id, json!((free * 10.).round() / 10.));
    }
    Ok(line("disks", state, text.join(" · "), values.into()))
}
fn tenth(v: f64) -> String {
    format!("{v:.1}").replace('.', ",")
}
fn memory(os: &Row) -> Value {
    match (os.num("TotalVisibleMemorySize"), os.num("FreePhysicalMemory")) {
        (Some(total), Some(free)) if total > 0 && free <= total => {
            let gib = |n: u64| n as f64 / 1048576.;
            let pct = 100. * free as f64 / total as f64;
            line(
                "memory",
                if pct < 10. { "warn" } else { "ok" },
                format!("{} Gio libres sur {} ({pct:.0} %)", tenth(gib(free)), tenth(gib(total))),
                json!({"libre":(gib(free) * 10.).round() / 10.}),
            )
        }
        _ => lost("memory", "Mémoire non fournie par Windows."),
    }
}
fn clock(c: &dyn Cim) -> Res<Value> {
    let (_, offset, elapsed) = diagnostic::clock(c)?;
    let (gap, sure) = (offset.abs(), elapsed <= 2.);
    let state = match gap {
        g if g > DRIFT => "bad",
        g if g > 60. => "warn",
        _ => "ok",
    };
    let side = if offset < 0. { "de retard" } else { "d’avance" };
    let text = if gap < 2. + elapsed {
        "À l’heure de ce PC".into()
    } else if gap < 120. {
        format!("{gap:.0} s {side} sur ce PC")
    } else {
        format!("{:.0} min {side} sur ce PC", gap / 60.)
    };
    let note = if sure { "" } else { " · réponse lente, mesure approchée" };
    Ok(line("clock", state, format!("{text}{note}"), json!({"écart":offset.round()})))
}
fn boot(os: &Row) -> Value {
    let Some(t) = os.time("LastBootUpTime") else {
        return lost("boot", "Date de démarrage non fournie par Windows.");
    };
    let days = (OffsetDateTime::now_utc() - t).whole_days();
    // Une date dans le futur vient d’une horloge fausse : elle ne prouve rien.
    if days < -1 {
        return lost("boot", "Date de démarrage dans le futur. Vérifiez l’horloge.");
    }
    let age = match days {
        ..=0 => "aujourd’hui ou hier".into(),
        1 => "il y a 1 jour".into(),
        n => format!("il y a {n} jours"),
    };
    let state = if days >= OLD { "warn" } else { "ok" };
    line("boot", state, format!("{} · {age}", stamp(t)), json!({"démarrage":t.unix_timestamp()}))
}

/// Les cinq lectures Windows. Un arrêt demandé interrompt tout, un refus ne coûte que sa ligne.
pub(super) fn read(c: &dyn Cim, os: &Row, pc: &Row, stop: Stop<'_>) -> Res<Value> {
    let kept = |key: &str, r: Res<Value>| match r {
        Err(e) if e == STOPPED => Err(e),
        r => Ok(r.unwrap_or_else(|e| lost(key, &e))),
    };
    let mut rows = vec![kept("service", service(c))?];
    check(stop)?;
    rows.push(kept("disks", disks(c, os.raw("SystemDrive")))?);
    rows.push(memory(os));
    check(stop)?;
    rows.push(kept("clock", clock(c))?);
    rows.push(boot(os));
    Ok(json!({"rows":rows,"model":pc.raw("Model").trim(),"maker":pc.raw("Manufacturer").trim()}))
}
/// Un poste qui refuse WMI garde sa ligne de ping et cinq lignes inconnues, avec la raison.
pub(super) fn result(ping: Value, read: Res<Value>) -> Res<Value> {
    let mut out = match read {
        Ok(v) => v,
        // Le nom relu désigne une autre machine : rien ne doit s’afficher sous celui demandé.
        Err(e) if e == MISMATCH || e == STOPPED => return Err(e),
        Err(e) => json!({"rows":TITLES[1..].iter().map(|t| lost(t.0, &e)).collect::<Vec<_>>(),"model":"","maker":"","warning":e}),
    };
    if let Some(rows) = out["rows"].as_array_mut() {
        rows.insert(0, ping);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fake {
        service: Res<Vec<Row>>,
        disks: Res<Vec<Row>>,
        shift: Option<i64>,
    }
    impl Fake {
        fn usual() -> Self {
            Self {
                service: Ok(vec![agent("Running", "Auto")]),
                disks: Ok(vec![disk("D:", 500, 400), disk("C:", 256, 100)]),
                shift: Some(0),
            }
        }
    }
    impl Cim for Fake {
        fn query(&self, q: &str, _: usize) -> Res<Vec<Row>> {
            let same = |r: &Res<Vec<Row>>| r.as_ref().map(|l| l.iter().map(|r| Row(r.0.clone())).collect()).map_err(Clone::clone);
            if q.contains("Win32_Service") {
                same(&self.service)
            } else if q.contains("Win32_LogicalDisk") {
                same(&self.disks)
            } else if q.contains("Win32_UTCTime") {
                let t = OffsetDateTime::now_utc() + time::Duration::seconds(self.shift.ok_or("Classe WMI absente.")?);
                let part = |n: i64| n.to_string();
                let list = [("Year", part(t.year().into())), ("Month", part((t.month() as u8).into())), ("Day", part(t.day().into())), ("Hour", part(t.hour().into())), ("Minute", part(t.minute().into())), ("Second", part(t.second().into()))];
                Ok(vec![Row(list.into_iter().map(|(k, v)| (k.into(), v)).collect())])
            } else {
                panic!("lecture imprévue : {q}")
            }
        }
        fn invoke(&self, _: Method<'_>) -> Res<u32> {
            panic!("lecture seule")
        }
    }
    fn agent(state: &str, mode: &str) -> Row {
        row(&[("Name", "waptservice"), ("State", state), ("StartMode", mode)])
    }
    fn disk(id: &str, size: u64, free: u64) -> Row {
        let gib = |n: u64| (n << 30).to_string();
        row(&[("DeviceID", id), ("Size", &gib(size)), ("FreeSpace", &gib(free))])
    }
    fn dated(t: OffsetDateTime) -> String {
        format!("{:04}{:02}{:02}{:02}{:02}{:02}.000000+000", t.year(), t.month() as u8, t.day(), t.hour(), t.minute(), t.second())
    }
    fn os(days: i64, free: &str) -> Row {
        let t = dated(OffsetDateTime::now_utc() - time::Duration::days(days));
        row(&[("SystemDrive", "C:"), ("TotalVisibleMemorySize", "16777216"), ("FreePhysicalMemory", free), ("LastBootUpTime", &t)])
    }
    fn states(v: &Value) -> Vec<(&str, &str)> {
        v["rows"].as_array().unwrap().iter().map(|r| (r["key"].as_str().unwrap(), r["state"].as_str().unwrap())).collect()
    }
    fn full(c: &Fake, os: &Row) -> Value {
        let pc = row(&[("Model", " Modèle X "), ("Manufacturer", "Exemple")]);
        result(answer(Some(("10.0.0.5".into(), Some(3)))), read(c, os, &pc, &|| false)).unwrap()
    }

    #[test]
    fn six_lignes_dans_un_ordre_fixe_avec_leur_heure() {
        let v = full(&Fake::usual(), &os(3, "8388608"));
        assert_eq!(states(&v), [("ping", "ok"), ("service", "ok"), ("disks", "ok"), ("memory", "ok"), ("clock", "ok"), ("boot", "ok")]);
        assert_eq!((v["model"].as_str(), v["maker"].as_str()), (Some("Modèle X"), Some("Exemple")));
        let text = |i: usize| v["rows"][i]["text"].as_str().unwrap();
        assert_eq!((text(0), text(1)), ("10.0.0.5 · 3 ms", "En cours · automatique"));
        // Le disque système passe devant, quel que soit l’ordre rendu.
        assert_eq!(text(2), "C: 100,0 Gio libres sur 256,0 · D: 400,0 Gio libres sur 500,0");
        assert_eq!(text(3), "8,0 Gio libres sur 16,0 (50 %)");
        assert_eq!(text(4), "À l’heure de ce PC");
        assert!(text(5).ends_with("il y a 3 jours"));
        assert_eq!(v["rows"][2]["values"], json!({"C:":100.0,"D:":400.0}));
        assert!(v["rows"].as_array().unwrap().iter().all(|r| r["at"].as_i64().unwrap() > 1_700_000_000_000 && r["title"] != ""));
    }
    #[test]
    fn chaque_seuil_donne_son_etat() {
        let state = |c: &Fake, os: &Row, key: &str| states(&full(c, os)).into_iter().find(|s| s.0 == key).unwrap().1.to_owned();
        for (a, b, want) in [("Stopped", "Auto", "bad"), ("Running", "Disabled", "warn"), ("Start Pending", "Auto", "warn"), ("", "Auto", "unknown")] {
            let c = Fake { service: Ok(vec![agent(a, b)]), ..Fake::usual() };
            assert_eq!(state(&c, &os(1, "8388608"), "service"), want, "{a} {b}");
        }
        assert_eq!(state(&Fake { service: Ok(vec![]), ..Fake::usual() }, &os(1, "1"), "service"), "bad");
        let raw = |id: &str| row(&[("DeviceID", id), ("Size", ""), ("FreeSpace", "5")]);
        for (list, want) in [
            (vec![disk("C:", 256, 5)], "bad"), (vec![disk("C:", 256, 100), disk("D:", 256, 5)], "warn"), (vec![disk("C:", 256, 5), disk("D:", 256, 5)], "bad"),
            (vec![disk("C:", 256, 100), raw("D:")], "unknown"), (vec![raw("C:"), disk("D:", 256, 5)], "warn"), (vec![], "unknown"),
        ] {
            assert_eq!(state(&Fake { disks: Ok(list), ..Fake::usual() }, &os(1, "8388608"), "disks"), want);
        }
        for (free, want) in [("1677722", "ok"), ("1677000", "warn"), ("", "unknown"), ("99999999", "unknown")] {
            assert_eq!(state(&Fake::usual(), &os(1, free), "memory"), want, "{free}");
        }
        for (shift, want) in [(0, "ok"), (-50, "ok"), (90, "warn"), (-90, "warn"), (400, "bad"), (-400, "bad")] {
            assert_eq!(state(&Fake { shift: Some(shift), ..Fake::usual() }, &os(1, "8388608"), "clock"), want, "{shift}");
        }
        for (days, want) in [(0, "ok"), (29, "ok"), (30, "warn"), (-3, "unknown")] {
            assert_eq!(state(&Fake::usual(), &os(days, "8388608"), "boot"), want, "{days}");
        }
        assert_eq!(state(&Fake::usual(), &row(&[]), "boot"), "unknown");
        let v = full(&Fake { shift: Some(-600), ..Fake::usual() }, &os(1, "8388608"));
        assert_eq!(v["rows"][4]["text"], "10 min de retard sur ce PC");
    }
    #[test]
    fn un_refus_ne_coute_que_sa_ligne() {
        let c = Fake { service: Err("Accès WMI refusé.".into()), shift: None, ..Fake::usual() };
        let v = full(&c, &os(1, "8388608"));
        assert_eq!(states(&v), [("ping", "ok"), ("service", "unknown"), ("disks", "ok"), ("memory", "ok"), ("clock", "unknown"), ("boot", "ok")]);
        assert_eq!(v["rows"][1]["text"], "Accès WMI refusé.");
        // Poste fermé à WMI : le ping reste, le reste est inconnu avec la raison.
        let v = result(answer(Some(("10.0.0.5".into(), None))), Err("Service RPC indisponible.".into())).unwrap();
        assert_eq!(states(&v)[0], ("ping", "warn"));
        assert!(states(&v)[1..].iter().all(|s| s.1 == "unknown") && v["rows"].as_array().unwrap().len() == 6);
        assert_eq!((v["warning"].as_str(), v["rows"][5]["text"].as_str()), (Some("Service RPC indisponible."), Some("Service RPC indisponible.")));
        assert_eq!(answer(None)["state"], "bad");
    }
    #[test]
    fn une_autre_machine_ou_un_arret_ne_rend_rien() {
        for e in [MISMATCH, STOPPED] {
            assert_eq!(result(answer(None), Err(e.into())).unwrap_err(), e);
        }
        let pc = row(&[]);
        assert_eq!(read(&Fake::usual(), &os(1, "1"), &pc, &|| true).unwrap_err(), STOPPED);
        let c = Fake { disks: Err(STOPPED.into()), ..Fake::usual() };
        assert_eq!(read(&c, &os(1, "1"), &pc, &|| false).unwrap_err(), STOPPED);
    }
}
