//! Résolution, ICMP et contrôle du retour Windows après redémarrage.
use super::*;
use std::net::{SocketAddr, ToSocketAddrs};
use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    mpsc,
};

fn addresses(name: &str, local: bool) -> Vec<SocketAddr> {
    // Hors domaine, la vérification locale ne doit jamais provoquer de
    // résolution du nom sur le réseau ni de mesure vers un homonyme.
    if local && crate::enterprise::active().domain.is_empty() {
        return vec![SocketAddr::from(([127, 0, 0, 1], 0))];
    }
    // Pendant une recette au clic, aucun nom ne part vers le résolveur de cette machine.
    #[cfg(test)]
    if crate::http::banc::isole() {
        return vec![];
    }
    let mut list = Vec::new();
    if let Ok(resolved) = (name, 0).to_socket_addrs() {
        for address in resolved {
            let ip = address.ip().to_canonical();
            if (local || !ip.is_loopback())
                && !ip.is_multicast()
                && !ip.is_unspecified()
                && !list.contains(&address)
            {
                list.push(address)
            }
        }
        list.sort_by_key(SocketAddr::is_ipv6);
    }
    list
}
#[cfg(not(windows))]
fn echo(_: SocketAddr) -> Option<u32> {
    None
}
#[cfg(windows)]
fn echo(address: SocketAddr) -> Option<u32> {
    use windows::Win32::{NetworkManagement::IpHelper::*, Networking::WinSock::*};
    let packet = b"WAPTEXT";
    // Le tampon, aligné sur 64 bits, contient l’en-tête et la réponse ICMP.
    let mut buf = [0u64; 128];
    let len = std::mem::size_of_val(&buf) as u32;
    unsafe {
        match address {
            SocketAddr::V4(v4) => {
                let h = IcmpCreateFile().ok()?;
                let dest = u32::from_ne_bytes(v4.ip().octets());
                let n = IcmpSendEcho(
                    h,
                    dest,
                    packet.as_ptr().cast(),
                    packet.len() as u16,
                    None,
                    buf.as_mut_ptr().cast(),
                    len,
                    1000,
                );
                let _ = IcmpCloseHandle(h);
                if n == 0 {
                    return None;
                }
                let reply = buf.as_ptr().cast::<ICMP_ECHO_REPLY>().read_unaligned();
                (reply.Status == 0 && reply.Address == dest).then_some(reply.RoundTripTime)
            }
            SocketAddr::V6(v6) => {
                let h = Icmp6CreateFile().ok()?;
                let source = SOCKADDR_IN6 {
                    sin6_family: AF_INET6,
                    ..Default::default()
                };
                let dest = SOCKADDR_IN6 {
                    sin6_family: AF_INET6,
                    sin6_addr: IN6_ADDR {
                        u: IN6_ADDR_0 {
                            Byte: v6.ip().octets(),
                        },
                    },
                    Anonymous: SOCKADDR_IN6_0 {
                        sin6_scope_id: v6.scope_id(),
                    },
                    ..Default::default()
                };
                let n = Icmp6SendEcho2(
                    h,
                    None,
                    None,
                    None,
                    &source,
                    &dest,
                    packet.as_ptr().cast(),
                    packet.len() as u16,
                    None,
                    buf.as_mut_ptr().cast(),
                    len,
                    1000,
                );
                let _ = IcmpCloseHandle(h);
                if n == 0 {
                    return None;
                }
                let reply = buf.as_ptr().cast::<ICMPV6_ECHO_REPLY_LH>().read_unaligned();
                let host = reply.Address.sin6_addr;
                (reply.Status == 0 && host.map(u16::from_be) == v6.ip().segments())
                    .then_some(reply.RoundTripTime)
            }
        }
    }
}

/// Un test de cent postes : le nom, puis un seul ping, huit postes à la fois.
struct Target {
    key: String,
    name: String,
    ip: String,
    local: bool,
}
const BATCH: usize = 100;
fn batch(v: &Value, check: impl Fn(&str) -> Res<(String, bool)>) -> Res<(Vec<Target>, Vec<Value>)> {
    let list = v["targets"].as_array().map_or(&[][..], Vec::as_slice);
    if !(1..=BATCH).contains(&list.len()) {
        return Err(format!("Choisissez de 1 à {BATCH} postes."));
    }
    let (mut ready, mut refused) = (vec![], vec![]);
    for item in list {
        let text = |k: &str| item[k].as_str().unwrap_or("");
        let key = text("key").to_owned();
        if key.is_empty() || key.len() > 256 {
            return Err("Sélection illisible. Refaites-la dans Postes.".into());
        }
        match check(text("name")) {
            Ok((name, local)) => ready.push(Target { key, name, ip: ip_hint(text("ip")), local }),
            // Un nom refusé n’empêche pas les autres postes d’être testés.
            Err(e) => refused.push(json!({"key":key,"state":"error","address":"","ms":null,"detail":e})),
        }
    }
    Ok((ready, refused))
}
fn measure(t: &Target) -> Value {
    let (state, address, ms) = match addresses(&t.name, t.local).first() {
        None => ("name", String::new(), None),
        Some(a) => {
            let ms = echo(*a);
            (if ms.is_some() { "ok" } else { "silent" }, a.ip().to_string(), ms)
        }
    };
    let detail = if state == "name" && !t.ip.is_empty() { format!("Adresse connue de WAPT : {}", t.ip) } else { String::new() };
    json!({"key":t.key,"state":state,"address":address,"ms":ms,"detail":detail})
}
fn pool(list: &[Target], first: Vec<Value>, stop: Stop<'_>, progress: Progress<'_>, measure: impl Fn(&Target) -> Value + Sync) -> Value {
    let total = list.len() + first.len();
    let (next, halt) = (AtomicUsize::new(0), AtomicBool::new(false));
    let (mut fresh, mut done) = (first, 0);
    let mut send = |rows: &mut Vec<Value>, done: &mut usize, on: bool| {
        *done += rows.len();
        progress(json!({"status":"Test de connexion en cours…","stats":format!("{done} / {total}"),"canStop":on,"lines":[],"results":std::mem::take(rows)}));
    };
    std::thread::scope(|scope| {
        let (tx, rx) = mpsc::channel();
        for _ in 0..list.len().min(8) {
            let (tx, next, halt, measure) = (tx.clone(), &next, &halt, &measure);
            scope.spawn(move || {
                while let Some(t) = list.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if halt.load(Ordering::Relaxed) || tx.send(measure(t)).is_err() {
                        break;
                    }
                }
            });
        }
        drop(tx);
        let mut last = Instant::now();
        loop {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(row) => fresh.push(row),
                Err(mpsc::RecvTimeoutError::Timeout) => (),
                Err(_) => break,
            }
            if stop() {
                halt.store(true, Ordering::Relaxed);
            }
            if !fresh.is_empty() && last.elapsed() >= Duration::from_millis(150) {
                send(&mut fresh, &mut done, true);
                last = Instant::now();
            }
        }
    });
    if !fresh.is_empty() {
        send(&mut fresh, &mut done, false);
    }
    let stopped = done < total;
    let s = |n: usize| if n > 1 { "s" } else { "" };
    json!({"done":done,"total":total,"stopped":stopped,"message":if stopped {format!("Test interrompu · {done} poste{0} testé{0} sur {total}.", s(done))} else {format!("Test terminé · {total} poste{0} testé{0}.", s(total))}})
}
pub(super) fn sweep(v: &Value, stop: Stop<'_>, progress: Progress<'_>) -> Res<Value> {
    let local = local_names();
    let (list, refused) = batch(v, |name| checked_target("Ping", name, &local))?;
    if cfg!(not(windows)) {
        return Err(WINDOWS.into());
    }
    Ok(pool(&list, refused, stop, progress, measure))
}

/// Une seule mesure : première adresse du nom et délai, ou l’absence de réponse.
pub(super) fn once(name: &str, local: bool) -> Option<(String, Option<u32>)> {
    let first = *addresses(name, local).first()?;
    Some((first.ip().to_string(), echo(first)))
}
pub(super) fn run(
    action: &str,
    name: &str,
    ip: &str,
    local: bool,
    stop: Stop<'_>,
    progress: Progress<'_>,
) -> Res<Value> {
    if cfg!(not(windows)) {
        return Err(WINDOWS.into());
    }
    if action == "Network" {
        let list = addresses(name, local);
        let Some(&first) = list.first() else {
            return Ok(
                json!({"DNS":"Non résolu","Ping":"Non testé","Warning":"Nom non résolu. Vérifiez le nom du poste, le réseau ou le VPN."}),
            );
        };
        let hosts = list.iter().map(|a| a.ip().to_string()).collect::<Vec<_>>();
        let ping =
            echo(first).map_or_else(|| "Sans réponse ICMP".to_owned(), |ms| format!("{ms} ms"));
        let warning = if !ip.is_empty() && !hosts.iter().any(|a| a == ip) {
            "L’adresse WAPT diffère du DNS. Vérifiez le poste avant toute action."
        } else {
            ""
        };
        return Ok(json!({"DNS":hosts.join("  ·  "),"Ping":ping,"Warning":warning}));
    }
    let explicit = ip
        .parse()
        .ok()
        .filter(|_| !local)
        .map(|ip| SocketAddr::new(ip, 0));
    let (mut sent, mut ok, mut total) = (0u64, 0u64, 0u64);
    while !stop() {
        let addr = explicit.or_else(|| addresses(name, local).first().copied());
        sent += 1;
        let answer = addr.and_then(echo);
        let result = match (addr, answer) {
            (Some(a), Some(ms)) => {
                ok += 1;
                total += ms as u64;
                format!("{}    {ms} ms", a.ip())
            }
            (Some(a), None) => format!("{}    Sans réponse ICMP", a.ip()),
            (None, _) => "Nom non résolu".into(),
        };
        let avg = if ok == 0 {
            DASH.into()
        } else {
            format!("{:.1} ms", total as f64 / ok as f64)
        };
        let stats = format!(
            "{sent} envois    ·    {ok} réponses    ·    {} pertes    ·    Moyenne {avg}",
            sent - ok
        );
        let instant = OffsetDateTime::now_utc();
        let now = local_time(instant);
        let line = format!("{:02}:{:02}:{:02}    {result}", now.hour(), now.minute(), now.second());
        // `samples` alimente la courbe. La ligne de texte reste celle des versions précédentes.
        progress(json!({"status":"Mesures ICMP en cours…","stats":stats,"canStop":true,"lines":[line],
            "samples":[{"at":instant.unix_timestamp() * 1000 + i64::from(instant.millisecond()),"address":addr.map_or_else(String::new, |a| a.ip().to_string()),"ms":answer}]}));
        if !sleep(Duration::from_millis(900), stop) {
            break;
        }
    }
    Ok(json!({"message":"Mesures arrêtées."}))
}

// Seule la clé d’instance locale retournée par la classe Windows est admise.
pub(super) fn os_path(s: &str) -> bool {
    if s.eq_ignore_ascii_case("Win32_OperatingSystem=@") {
        return true;
    }
    instance(s, "Win32_OperatingSystem.Name").is_some()
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Down,
    Up,
    Done,
}
fn transition(phase: Phase, count: u8, online: bool) -> (Phase, u8) {
    if phase == Phase::Done || online != (phase == Phase::Up) {
        return (phase, 0);
    }
    if count == 0 {
        return (phase, 1);
    }
    (
        if phase == Phase::Down {
            Phase::Up
        } else {
            Phase::Done
        },
        0,
    )
}

pub(super) fn restart(
    name: &str,
    cred: Cred<'_>,
    follow: bool,
    stop: Stop<'_>,
    progress: Progress<'_>,
) -> Res<Value> {
    if cfg!(not(windows)) {
        return Err(WINDOWS.into());
    }
    let address = if follow {
        status(progress, "Vérification du ping initial…", "", false, &[]);
        Some(
            addresses(name, false)
                .first()
                .copied()
                .filter(|a| echo(*a).is_some())
                .ok_or("Pas de réponse ICMP initiale. Aucun redémarrage demandé.")?,
        )
    } else {
        None
    };
    status(
        progress,
        "Contrôle du nom et du domaine Windows…",
        "",
        false,
        &[],
    );
    let (previous, confirmed) = with_session(name, cred, stop, false, |c| {
        let (os, _) = identity(c, name)?;
        let boot = os
            .time("LastBootUpTime")
            .ok_or("Date de démarrage indisponible. Aucun redémarrage demandé.")?;
        check(stop)?;
        status(progress, "Envoi de la demande…", "", false, &[]);
        // Win32Shutdown forcé peut couper RPC avant que l’accusé de réception
        // ne parvienne au client. Suivre le retour sans jamais répéter la commande.
        match c.invoke(Method::Restart(os.raw("__RELPATH"))) {
            Ok(0) => Ok((boot, true)),
            Ok(code) => Err(format!(
                "Demande non confirmée par Windows (code {code}). Vérifiez le poste."
            )),
            Err(e) if e == UNCERTAIN && follow => Ok((boot, false)),
            Err(e) => Err(e),
        }
    })?;
    let Some(address) = address else {
        return Ok(unproven(
            "Demande de redémarrage envoyée. Retour du poste non vérifié.",
        ));
    };
    let mut flow = (Phase::Down, 0);
    let mut watch = Instant::now();
    status(
        progress,
        &format!(
            "{} Attente de la coupure sur {} (120 s max).",
            if confirmed {
                "Demande envoyée."
            } else {
                "Réponse RPC absente. La commande ne sera pas répétée."
            },
            address.ip()
        ),
        "",
        true,
        &[],
    );
    loop {
        let down = flow.0 == Phase::Down;
        if watch.elapsed() >= Duration::from_secs(if down { 120 } else { 420 }) {
            return Err(if down {
                "Aucune coupure stable observée. Redémarrage non confirmé. Vérifiez le poste."
            } else {
                "Coupure observée. Retour ICMP à vérifier. Aucune nouvelle commande envoyée."
            }
            .into());
        }
        if !sleep(Duration::from_secs(1), stop) {
            return Ok(unproven(
                "Suivi interrompu après la demande de redémarrage. Vérifiez le poste.",
            ));
        }
        flow = transition(flow.0, flow.1, echo(address).is_some());
        if flow.0 == Phase::Done {
            break;
        }
        if down && flow.0 == Phase::Up {
            watch = Instant::now();
            status(
                progress,
                &format!(
                    "Coupure observée. Attente du retour sur {} (420 s max).",
                    address.ip()
                ),
                "",
                true,
                &[],
            );
        }
    }
    // Le retour du réseau et le démarrage de Windows sont deux constats. L’un ne prouve pas l’autre.
    let back = crate::clock::utc().unix_timestamp() * 1000;
    let returned = |message: &str| json!({"verified":false,"message":message,"back":back});
    status(
        progress,
        "Retour réseau observé. Vérification du démarrage Windows…",
        "",
        true,
        &[],
    );
    for i in 0..3 {
        if stop() || i > 0 && !sleep(Duration::from_secs(4), stop) {
            return Ok(returned("Suivi interrompu après le retour réseau. Démarrage Windows à vérifier."));
        }
        if let Ok(Some(now)) = with_session(name, cred, stop, false, |c| {
            Ok(identity(c, name)?.0.time("LastBootUpTime"))
        }) {
            if now > previous {
                return Ok(
                    json!({"message":format!("Retour réseau et redémarrage Windows confirmés. Dernier démarrage le {}.",stamp(now)),"back":back}),
                );
            }
        }
    }
    Ok(returned("Retour réseau observé. Nouveau démarrage Windows non confirmé. Vérifiez la fiche du poste."))
}
/// Demande acceptée dont le redémarrage n’est pas constaté.
fn unproven(message: &str) -> Value {
    json!({"verified":false,"message":message})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn steps() {
        let mut f = (Phase::Down, 0);
        for b in [false, true, false, false, true, false, true] {
            f = transition(f.0, f.1, b);
        }
        assert_eq!(f, (Phase::Up, 1));
        assert_eq!(transition(f.0, f.1, true).0, Phase::Done);
    }
    fn some(n: usize) -> Vec<Target> {
        (0..n).map(|i| Target { key: format!("k{i}"), name: format!("PC-{i}"), ip: String::new(), local: false }).collect()
    }
    #[test]
    fn cent_postes_au_plus_et_un_nom_refuse_n_arrete_pas_les_autres() {
        let list = |n: usize| json!({"targets":(0..n).map(|i| json!({"key":format!("k{i}"),"name":format!("PC-{i}"),"ip":"10.0.0.5"})).collect::<Vec<_>>()});
        let check = |name: &str| if name == "PC-1" { Err("Refusé.".to_owned()) } else { Ok((name.to_owned(), false)) };
        let (ready, refused) = batch(&list(100), check).unwrap();
        assert_eq!((ready.len(), refused.len(), refused[0]["key"].clone(), refused[0]["detail"].clone()), (99, 1, json!("k1"), json!("Refusé.")));
        assert_eq!(ready[0].ip, "10.0.0.5");
        for bad in [list(0), list(101), json!({}), json!({"targets":[{"name":"PC-1"}]})] {
            assert!(batch(&bad, check).is_err());
        }
    }
    #[test]
    fn chaque_poste_rend_une_reponse_et_l_arret_laisse_le_reste() {
        let mut got = vec![];
        let first = vec![json!({"key":"refus"})];
        let out = pool(&some(60), first, &|| false, &mut |v| got.extend(v["results"].as_array().unwrap().clone()), |t| json!({"key":t.key}));
        let mut keys: Vec<_> = got.iter().map(|r| r["key"].as_str().unwrap().to_owned()).collect();
        keys.sort();
        keys.dedup();
        assert_eq!((keys.len(), out["done"].clone(), out["stopped"].clone()), (61, json!(61), json!(false)));
        let begun = AtomicUsize::new(0);
        let out = pool(&some(100), vec![], &|| begun.load(Ordering::Relaxed) >= 8, &mut |_| {}, |t| {
            begun.fetch_add(1, Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(20));
            json!({"key":t.key})
        });
        assert!(out["stopped"] == true && out["done"].as_u64().unwrap() < 100, "{out}");
        assert!(out["message"].as_str().unwrap().starts_with("Test interrompu"));
    }
    #[test]
    fn un_redemarrage_non_constate_reste_a_verifier() {
        let _run = crate::effects::watch();
        crate::effects::sending();
        assert_eq!(
            crate::effects::outcome(&Ok(unproven("Suivi interrompu."))),
            Some(crate::effects::Effect::Uncertain)
        );
    }
    #[test]
    fn relative_only() {
        assert!(os_path(
            r#"Win32_OperatingSystem.Name="Microsoft Windows|C:\\Windows|Device""#
        ));
        assert!(os_path("Win32_OperatingSystem=@"));
        for bad in [
            r#"\\other\root\cimv2:Win32_OperatingSystem=@"#,
            "Win32_ComputerSystem=@",
            r#"Win32_OperatingSystem.Name="a","b""#,
        ] {
            assert!(!os_path(bad))
        }
    }
}
