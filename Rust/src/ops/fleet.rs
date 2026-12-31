//! Bilan Windows sur une sélection explicite. Validation intégrale avant le
//! premier accès. Les quatre fils gardent au plus une session DCOM chacun.
use super::*;
use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicBool, AtomicU32, Ordering},
    mpsc,
};

fn looks_like_range(pc: &str) -> bool {
    let Some((a, b)) = pc.rsplit_once('-') else {
        return false;
    };
    let prefix = a.trim_end_matches(|c: char| c.is_ascii_digit());
    if prefix == a || prefix.is_empty() {
        return false;
    }
    let end = b.strip_prefix(prefix).unwrap_or(b);
    if !end.is_empty() && end.bytes().all(|v| v.is_ascii_digit()) {
        return true;
    }
    let right = pc.trim_end_matches(|c: char| c.is_ascii_digit());
    if right.len() == pc.len() {
        return false;
    }
    for (pos, _) in right.match_indices('-') {
        let left = &pc[..pos];
        let stem = left.trim_end_matches(|c: char| c.is_ascii_digit());
        if !stem.is_empty() && stem != left && stem == &right[pos + 1..] {
            return true;
        }
    }
    false
}
fn targets(
    text: &str,
    local: &[String],
    stop: Stop<'_>,
    progress: Progress<'_>,
) -> Res<Vec<String>> {
    status(progress, "Validation des noms de postes…", "", true, &[]);
    if stop() {
        return Ok(vec![]);
    }
    let list =
        crate::liste::convert(&json!({"text":text,"detect":true,"upper":true,"dedupe":true}))?;
    if list["invalid"] != 0 {
        return Err("Liste invalide. Saisissez des noms de postes individuels, sans plage ni caractère générique.".into());
    }
    if list["count"] == 0 {
        return Err("Saisissez au moins un nom de poste.".into());
    }
    let names = list["value"].as_str().ok_or(INVALID)?;
    let mut ids = HashMap::<&str, usize>::new();
    let mut out = Vec::<String>::new();
    for (i, s) in names.split('|').enumerate() {
        if stop() {
            return Ok(vec![]);
        }
        if i % 128 == 0 {
            status(
                progress,
                "Validation des noms de postes…",
                &format!("{} / {}", i, list["count"]),
                true,
                &[],
            )
        }
        let (name, _) = checked_target("Fleet", s, local)?;
        let pc = short(s);
        if looks_like_range(pc) {
            return Err("Saisissez chaque nom individuellement, sans plage de postes.".into());
        }
        match ids.get(pc) {
            Some(&j) if name.contains('.') => {
                if out[j].contains('.') && name != out[j] {
                    return Err(format!("Plusieurs domaines pour {pc}. Vérifiez la liste."));
                }
                out[j] = name;
            }
            Some(_) => (),
            None => {
                ids.insert(pc, out.len());
                out.push(name)
            }
        }
    }
    Ok(out)
}

pub(crate) fn only_local(text: &str) -> bool {
    let local = local_names();
    targets(text, &local, &|| false, &mut |_| {})
        .is_ok_and(|names| !names.is_empty() && names.iter().all(|n| local_target(n, &local)))
}

// Les codes proviennent exclusivement du formateur d’erreurs HRESULT du client
// WMI. Un refus de droit DCOM sur un poste n’est pas un rejet du compte.
fn authentication_failure(message: &str) -> bool {
    [
        "(0x8007052E)",
        "(0x8009030C)",
        "(0x80070532)",
        "(0x80070533)",
        "(0x80070775)",
        "(0x80070773)",
        "(0x8007052F)",
        "(0x80070701)",
    ]
    .iter()
    .any(|code| message.ends_with(code))
}

fn unknown(name: &str, detail: &str) -> Value {
    json!({"name":name,"status":"Inconnu","os":DASH,"boot":DASH,"space":DASH,"service":DASH,"user":DASH,"detail":detail})
}
fn row_for(c: &dyn Cim, name: &str, stop: Stop<'_>) -> Res<Value> {
    let (os, pc) = identity(c, name)?;
    let mut row = unknown(name, "Contrôle terminé.");
    let mut alerts = Vec::new();
    if os.raw("Caption").is_empty() {
        alerts.push("Version Windows indisponible")
    } else {
        row["os"] = json!(format!("{} {}", os.text("Caption"), os.text("BuildNumber")))
    }
    if let Some(t) = os.time("LastBootUpTime") {
        row["boot"] = json!(stamp(t))
    } else {
        alerts.push("Dernier démarrage indisponible")
    }
    row["user"] = if pc.raw("UserName").is_empty() {
        json!("Aucune session")
    } else {
        json!(pc.text("UserName"))
    };
    check(stop)?;
    match support::agent(c) {
        Ok(Some(s)) => {
            row["service"] = json!(format!("{} · {}", s.text("State"), s.text("StartMode")));
            if !s.is("State", "Running") {
                alerts.push("Service WAPT non démarré")
            } else if s.is("StartMode", "Disabled") {
                alerts.push("Service WAPT désactivé")
            }
        }
        Ok(None) => {
            row["service"] = json!("Absent");
            alerts.push("Service WAPT introuvable")
        }
        Err(_) => alerts.push("Service WAPT non consultable"),
    }
    check(stop)?;
    let drive = os.raw("SystemDrive");
    let disk =
        (drive.len() == 2 && drive.as_bytes()[0].is_ascii_alphabetic() && drive.ends_with(':'))
            .then(|| {
                c.query(
                    "SELECT DeviceID,FreeSpace,Size FROM Win32_LogicalDisk WHERE DriveType=3",
                    26,
                )
                .ok()?
                .into_iter()
                .find(|d| d.is("DeviceID", drive))?
                .disk()
            })
            .flatten();
    if let Some((free, _, pct)) = disk {
        row["space"] = json!(format!("{drive} {free:.1} Gio libres ({pct:.1} %)"));
        if diagnostic::scarce(free, pct) {
            alerts.push("Espace libre inférieur à 10 Gio ou 10 %")
        }
    } else {
        alerts.push("Espace du disque système indisponible")
    }
    if alerts.is_empty() {
        row["status"] = json!("OK")
    } else {
        row["status"] = json!("Alerte");
        row["detail"] = json!(alerts.join(" · "))
    }
    Ok(row)
}

#[derive(Default)]
struct Worker {
    cancel: AtomicBool,
    id: AtomicU32,
}
impl Worker {
    fn interrupt(&self) {
        self.cancel.store(true, Ordering::Release);
        #[cfg(windows)]
        super::wmi::cancel(self.id.load(Ordering::Acquire));
    }
}

fn pool(
    names: &[String],
    stop: Stop<'_>,
    progress: Progress<'_>,
    timeout: Duration,
    read: impl Fn(&str, Stop<'_>) -> Res<Value> + Sync,
) -> Res<Value> {
    let total = names.len();
    let mut rows = names
        .iter()
        .map(|name| unknown(name, "Contrôle interrompu avant lecture."))
        .collect::<Vec<_>>();
    let (mut done, mut ok, mut alerts, mut stopped) = (0usize, 0usize, 0usize, false);
    let mut failure = None;
    let count = total.min(4);
    let workers = (0..count).map(|_| Worker::default()).collect::<Vec<_>>();
    status(
        progress,
        "Lecture des informations Windows…",
        &format!("0 / {total}"),
        true,
        &[],
    );
    std::thread::scope(|scope| -> Res<()> {
        let (tx, rx) = mpsc::channel();
        let mut queues = Vec::new();
        let read = &read;
        for (index, worker) in workers.iter().enumerate() {
            let tx = tx.clone();
            let (send, recv) = mpsc::sync_channel::<usize>(1);
            queues.push(send);
            std::thread::Builder::new()
                .name("Bilan Windows".into())
                .spawn_scoped(scope, move || {
                    while let Ok(i) = recv.recv() {
                        #[cfg(windows)]
                        worker.id.store(
                            unsafe { windows::Win32::System::Threading::GetCurrentThreadId() },
                            Ordering::Release,
                        );
                        let cancel = || worker.cancel.load(Ordering::Acquire);
                        let res = check(&cancel).and_then(|_| read(&names[i], &cancel));
                        worker.id.store(0, Ordering::Release);
                        if tx.send((index, i, res)).is_err() {
                            break;
                        }
                    }
                })
                .map_err(|_| "Impossible de créer les fils d’inventaire.")?;
        }
        drop(tx);
        let mut next = 0;
        let mut active = vec![None::<Instant>; count];
        let mut last = Instant::now();
        loop {
            if !stopped && stop() {
                stopped = true;
                status(
                    progress,
                    "Arrêt des lectures en cours…",
                    &format!("{done} / {total}"),
                    false,
                    &[],
                );
            }
            for (j, slot) in active.iter_mut().enumerate() {
                if let Some(start) = slot {
                    if stopped || start.elapsed() >= timeout {
                        workers[j].interrupt()
                    }
                } else if !stopped && next < total {
                    workers[j].cancel.store(false, Ordering::Release);
                    queues[j]
                        .send(next)
                        .map_err(|_| "Fil de lecture indisponible.")?;
                    *slot = Some(Instant::now());
                    next += 1;
                }
            }
            if active.iter().all(Option::is_none) {
                break;
            }
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok((j, i, result)) => {
                    let elapsed = active[j].take().ok_or(STOPPED)?.elapsed();
                    if stopped && workers[j].cancel.load(Ordering::Acquire) {
                        rows[i] = unknown(&names[i], STOPPED);
                        continue;
                    }
                    if let Err(msg) = &result {
                        if !stopped && authentication_failure(msg) {
                            failure = Some(format!(
                                "Bilan suspendu après un refus d’authentification. {msg}"
                            ));
                            stopped = true;
                        }
                    }
                    rows[i] = if elapsed >= timeout {
                        unknown(&names[i], "Délai de contrôle dépassé.")
                    } else {
                        match result {
                            Ok(v) if v["name"] == names[i] => v,
                            Ok(_) => unknown(&names[i], "Réponse non conforme."),
                            Err(msg) => unknown(&names[i], &msg),
                        }
                    };
                    done += 1;
                    match rows[i]["status"].as_str() {
                        Some("OK") => ok += 1,
                        Some("Alerte") => alerts += 1,
                        _ => {}
                    }
                    if done == total || last.elapsed() >= Duration::from_millis(100) {
                        status(
                            progress,
                            "Inventaire Windows en lecture seule",
                            &format!(
                                "{done} / {total} · {} % · {alerts} en alerte · {} inconnus",
                                100 * done / total,
                                done - ok - alerts
                            ),
                            !stopped,
                            &[],
                        );
                        last = Instant::now();
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => (),
                Err(_) => return Err("Lecture Windows interrompue.".into()),
            }
        }
        Ok(())
    })?;
    if let Some(reason) = failure {
        status(progress, &reason, &format!("{done} / {total}"), false, &[]);
        return Ok(json!({"rows":rows,"message":reason,"warning":reason}));
    }
    let label = if stopped {
        "Inventaire interrompu"
    } else {
        "Inventaire terminé"
    };
    let message = format!(
        "{label} · {done} / {total} · {ok} OK · {alerts} en alerte · {} inconnus",
        total - ok - alerts
    );
    status(progress, &message, &format!("{done} / {total}"), false, &[]);
    Ok(json!({"rows":rows,"message":message}))
}

// La destination WMI locale et les identifiants sont indissociables. Garder
// le nom demandé pour les contrôles CSName, Name et Domain de row_for.
fn endpoint<'a>(name: &'a str, local: &[String], cred: Cred<'a>) -> (&'a str, Cred<'a>) {
    if local_target(name, local) {
        (".", None)
    } else {
        (name, cred)
    }
}

pub(super) fn run(
    text: &str,
    cred: Cred<'_>,
    stop: Stop<'_>,
    progress: Progress<'_>,
) -> Res<Value> {
    let local = local_names();
    let names = targets(text, &local, stop, progress)?;
    if names.is_empty() || stop() {
        return Ok(
            json!({"rows":[],"message":"Inventaire interrompu avant toute lecture réseau."}),
        );
    }
    if cfg!(not(windows)) {
        return Err(WINDOWS.into());
    }
    #[cfg(windows)]
    if let Some((user, password)) = cred {
        if names.iter().any(|n| !local_target(n, &local)) {
            status(
                progress,
                "Vérification du compte avant le bilan…",
                "",
                false,
                &[],
            );
            crate::directory::check_remote(user, password)?;
            check(stop)?;
        }
    }
    pool(
        &names,
        stop,
        progress,
        Duration::from_secs(24),
        |name, cancel| {
            let (destination, account) = endpoint(name, &local, cred);
            with_session(destination, account, cancel, true, |c| {
                if destination == "." && crate::enterprise::active().domain.is_empty() {
                    let mut row = row_for(c, ".", cancel)?;
                    row["name"] = json!(name);
                    Ok(row)
                } else {
                    row_for(c, name, cancel)
                }
            })
        },
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    struct TestCim<'a> {
        name: &'a str,
        free: &'a str,
    }
    impl Cim for TestCim<'_> {
        fn query(&self, wql: &str, _: usize) -> Res<Vec<Row>> {
            assert!(!wql.contains("PathName"));
            let data = if wql.contains("Win32_OperatingSystem") {
                row(&[
                    ("CSName", self.name),
                    ("Caption", "Windows 11"),
                    ("BuildNumber", "26100"),
                    ("SystemDrive", "C:"),
                    ("LastBootUpTime", "20260101120000.000000+000"),
                ])
            } else if wql.contains("Win32_ComputerSystem") {
                row(&[
                    ("Name", self.name),
                    ("PartOfDomain", "true"),
                    (
                        "Domain",
                        if self.name == "P990001ZZ808010" {
                            "wxdemo.local"
                        } else {
                            "site.wxdemo.local"
                        },
                    ),
                    ("UserName", r"TEST\Technicien"),
                ])
            } else if wql.contains("Win32_Service") {
                row(&[
                    ("Name", "waptservice"),
                    ("State", "Running"),
                    ("StartMode", "Auto"),
                ])
            } else if wql.contains("Win32_LogicalDisk") {
                row(&[
                    ("DeviceID", "C:"),
                    ("Size", "107374182400"),
                    ("FreeSpace", self.free),
                ])
            } else {
                panic!("Requête inattendue")
            };
            Ok(vec![data])
        }
        fn invoke(&self, _: Method<'_>) -> Res<u32> {
            panic!("Le bilan doit rester en lecture seule.")
        }
    }
    #[test]
    fn row_identity_and_capacity() {
        let fake = TestCim {
            name: "PC012",
            free: "10737418240",
        };
        let row = row_for(&fake, "pc012.site.wxdemo.local", &|| false).unwrap();
        assert_eq!(row["status"], "OK");
        assert!(row["space"].as_str().unwrap().contains("10.0 Gio"));
        assert!(row_for(&fake, "pc013", &|| false).is_err());
        assert!(row_for(&fake, "PC012.other.wxdemo.local", &|| false).is_err());
        let low = TestCim {
            name: "PC012",
            free: "0",
        };
        assert_eq!(
            row_for(&low, "PC012", &|| false).unwrap()["status"],
            "Alerte"
        );
        assert!(identity(&fake, ".").is_ok());
    }
    #[test]
    fn mixed_fleet_local_named_only() {
        let local = ["P990001ZZ808010".to_owned()];
        let list = targets(
            "p990001zz808010|SERVEUR1|p990001zz808010.wxdemo.local",
            &local,
            &|| false,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(list, ["P990001ZZ808010.WXDEMO.LOCAL", "SERVEUR1"]);
        let supplied = Some(("utilisateur-fictif", "test"));
        assert_eq!(endpoint(&list[0], &local, supplied), (".", None));
        assert_eq!(endpoint(&local[0], &local, supplied), (".", None));
        assert_eq!(endpoint(&list[1], &local, supplied), ("SERVEUR1", supplied));
        let c = TestCim {
            name: &local[0],
            free: "21474836480",
        };
        assert_eq!(row_for(&c, &list[0], &|| false).unwrap()["name"], list[0]);
        assert!(row_for(&c, "P990001ZZ808010.site.wxdemo.local", &|| false).is_err());
        assert!(row_for(&c, "P990001ZZ808011.wxdemo.local", &|| false).is_err());
        for alias in [
            "localhost",
            "localhost.wxdemo.local",
            "loopback",
            "ip6-loopback",
            "127.1",
            "127.0.0.1",
            "0x7f000001",
            "::1",
        ] {
            assert!(
                targets(&format!("SERVEUR1|{alias}"), &local, &|| false, &mut |_| {}).is_err(),
                "{alias}"
            );
        }
    }
    #[test]
    fn validated_selection() {
        let parse = |s| targets(s, &local_names(), &|| false, &mut |_| {});
        assert_eq!(
            parse("pc1,PC2,PC1.wxdemo.local").unwrap(),
            ["PC1.WXDEMO.LOCAL", "PC2"]
        );
        for v in [
            "PC01-03",
            "PC01-PC03",
            "PC1|PC2|*",
            "PC1|127.0.0.1",
            "pc.a.wxdemo.local|pc.b.wxdemo.local",
            "pc1|localhost",
            "PC01|PC02.domain.invalid",
        ] {
            assert!(parse(v).is_err(), "{v}")
        }
    }
    #[test]
    fn stop_on_expired_profile_but_continue_on_access_denied() {
        let names = (0..100).map(|i| format!("PC{i}")).collect::<Vec<_>>();
        for (error, stop) in [
            ("Refus DCOM (0x80070005)", false),
            ("Identité (0x8007052E)", true),
            ("Expiré (0x80070532)", true),
        ] {
            let count = AtomicUsize::new(0);
            let result = pool(
                &names,
                &|| false,
                &mut |_| {},
                Duration::from_secs(5),
                |_, _| {
                    count.fetch_add(1, Ordering::SeqCst);
                    Err(error.into())
                },
            )
            .unwrap();
            assert_eq!(result["rows"].as_array().unwrap().len(), names.len());
            assert_eq!(result["warning"].is_string(), stop);
            if stop {
                assert!(count.load(Ordering::SeqCst) <= 4);
            } else {
                assert_eq!(count.load(Ordering::SeqCst), 100);
            }
        }
    }
    #[test]
    fn thousands_only_four_workers() {
        let n = 2317;
        let text = (0..n)
            .map(|i| format!("PC{i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let names = targets(&text, &local_names(), &|| false, &mut |_| {}).unwrap();
        let active = AtomicUsize::new(0);
        let max = AtomicUsize::new(0);
        let result = pool(
            &names,
            &|| false,
            &mut |_| {},
            Duration::from_secs(5),
            |name, cancel| {
                max.fetch_max(active.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                std::thread::yield_now();
                active.fetch_sub(1, Ordering::SeqCst);
                row_for(
                    &TestCim {
                        name,
                        free: "21474836480",
                    },
                    name,
                    cancel,
                )
            },
        )
        .unwrap();
        assert_eq!(result["rows"].as_array().unwrap().len(), n);
        assert!(max.load(Ordering::SeqCst) <= 4);
        for i in 0..n {
            assert_eq!(result["rows"][i]["name"], format!("PC{i}"));
            assert_eq!(result["rows"][i]["status"], "OK")
        }
    }
    #[test]
    fn cancel_stops_scheduling() {
        let names = (0..2000).map(|i| format!("PC{i}")).collect::<Vec<_>>();
        let count = AtomicUsize::new(0);
        let out = pool(
            &names,
            &|| count.load(Ordering::SeqCst) > 4,
            &mut |_| {},
            Duration::from_secs(5),
            |name, _| {
                count.fetch_add(1, Ordering::SeqCst);
                Ok(json!({"name":name,"status":"OK"}))
            },
        )
        .unwrap();
        assert!(count.load(Ordering::SeqCst) <= 8);
        assert_eq!(out["rows"].as_array().unwrap().len(), 2000);
        assert!(out["message"].as_str().unwrap().contains("interrompu"));
    }
}
