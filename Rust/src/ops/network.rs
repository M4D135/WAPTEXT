//! Résolution, ICMP et contrôle du retour Windows après redémarrage.
use super::*;
use std::net::{SocketAddr, ToSocketAddrs};

fn addresses(name: &str, local: bool) -> Vec<SocketAddr> {
    // Hors domaine, la vérification locale ne doit jamais provoquer de
    // résolution du nom sur le réseau ni de mesure vers un homonyme.
    if local && crate::enterprise::active().domain.is_empty() {
        return vec![SocketAddr::from(([127, 0, 0, 1], 0))];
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
        let result = match addr {
            Some(a) => match echo(a) {
                Some(ms) => {
                    ok += 1;
                    total += ms as u64;
                    format!("{}    {ms} ms", a.ip())
                }
                None => format!("{}    Sans réponse ICMP", a.ip()),
            },
            None => "Nom non résolu".into(),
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
        let now = local_time(OffsetDateTime::now_utc());
        status(
            progress,
            "Mesures ICMP en cours…",
            &stats,
            true,
            &[format!(
                "{:02}:{:02}:{:02}    {result}",
                now.hour(),
                now.minute(),
                now.second()
            )],
        );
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
    let Some((key, value)) = s.split_once('=') else {
        return false;
    };
    if !key.eq_ignore_ascii_case("Win32_OperatingSystem.Name") || s.len() > 2048 {
        return false;
    }
    let Some(value) = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')) else {
        return false;
    };
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if !matches!(chars.next(), Some('\\' | '"')) {
                return false;
            }
        } else if c == '"' || c.is_control() {
            return false;
        }
    }
    !value.is_empty()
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
    status(
        progress,
        "Retour réseau observé. Vérification du démarrage Windows…",
        "",
        true,
        &[],
    );
    for i in 0..3 {
        if stop() || i > 0 && !sleep(Duration::from_secs(4), stop) {
            return Ok(unproven(
                "Suivi interrompu après le retour réseau. Démarrage Windows à vérifier.",
            ));
        }
        if let Ok(Some(now)) = with_session(name, cred, stop, false, |c| {
            Ok(identity(c, name)?.0.time("LastBootUpTime"))
        }) {
            if now > previous {
                return Ok(
                    json!({"message":format!("Retour réseau et redémarrage Windows confirmés. Dernier démarrage le {}.",stamp(now))}),
                );
            }
        }
    }
    Ok(unproven(
        "Retour réseau observé. Nouveau démarrage Windows non confirmé. Vérifiez la fiche du poste.",
    ))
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
