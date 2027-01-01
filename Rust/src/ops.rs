//! Outils de support Windows. Les seules commandes distantes sont les trois
//! méthodes WMI prédéfinies ci-dessous. Le contrôleur confirme toute mutation.
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};
use time::{Date, OffsetDateTime, UtcOffset};

mod cache;
pub(crate) use cache::question as purge_question;
mod checkup;
mod crashes;
mod diagnostic;
mod fleet;
pub(crate) use fleet::only_local;
mod hardware;
pub(crate) use hardware::{hardware_request, record_dns};
mod network;
mod orders;
pub(crate) use orders::{features, order};
mod policies;
mod profiles;
mod protection;
#[cfg(all(test, windows))]
mod reel;
mod remote;
mod scm;
mod series;
mod services;
mod sessions;
pub(crate) use sessions::reminder;
mod shutdown;
#[cfg(windows)]
pub(crate) fn local_wapt_binary() -> Option<String> {
    scm::local_binary()
}
mod support;
mod trust;

pub(crate) fn service_status(remote: Option<&str>) -> Res<Value> {
    let remote = remote.map(validate).transpose()?;
    scm::read(remote.as_deref())
}
#[cfg(windows)]
mod wmi;

type Res<T> = Result<T, String>;
type Cred<'a> = Option<(&'a str, &'a str)>;
type Stop<'a> = &'a dyn Fn() -> bool;
type Progress<'a> = &'a mut dyn FnMut(Value);
const INVALID: &str =
    "Nom de poste invalide. Saisissez un seul nom Windows ou DNS, sans adresse IP.";
const LOCAL: &str =
    "Cette action est réservée à un poste distant. Le poste sélectionné est celui du technicien.";
const EMPTY: &str = "Aucun poste sélectionné. Saisissez un nom de poste.";
const DOMAIN: &str = "Le nom DNS ne correspond pas au domaine géré. Vérifiez la cible.";
const MISMATCH: &str = "Nom ou domaine Windows différent de la sélection. Vérifiez le DNS.";
const STOPPED: &str = "Contrôle interrompu.";
const WINDOWS: &str = "Cette fonction nécessite Windows.";
const UNCERTAIN: &str =
    "Windows n’a pas confirmé le résultat. Vérifiez le poste avant toute nouvelle demande.";
const NO_SPACE: &str = "Espace de noms WMI indisponible sur ce poste.";
const DASH: &str = "–";
const GIB: f64 = 1073741824.;

fn name_part(s: &str) -> Res<&str> {
    let s = s.trim();
    let w = if s.starts_with('{') && s.ends_with('}') {
        let w = s.trim_start_matches('{').trim_end_matches('}');
        if w.eq_ignore_ascii_case("computer_name") || w.eq_ignore_ascii_case("computer_fqdn") {
            return Ok("");
        }
        if w.is_empty() {
            return Err(INVALID.into());
        }
        w
    } else {
        s
    };
    if w.is_empty() {
        return Ok("");
    }
    let w = w.strip_suffix('.').unwrap_or(w);
    if w.len() > 253
        || !w.split('.').all(|p| {
            (1..=63).contains(&p.len())
                && !p.starts_with('-')
                && !p.ends_with('-')
                && p.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
    {
        return Err(INVALID.into());
    }
    // Les formes IPv4 numériques alternatives acceptées par Winsock ne doivent
    // pas pouvoir désigner loopback ou une adresse à la place du poste choisi.
    if w.split('.').all(|p| {
        p.bytes().all(|c| c.is_ascii_digit())
            || p.strip_prefix("0x")
                .or_else(|| p.strip_prefix("0X"))
                .is_some_and(|v| !v.is_empty() && v.bytes().all(|c| c.is_ascii_hexdigit()))
    }) {
        return Err(INVALID.into());
    }
    Ok(w)
}
fn short(s: &str) -> &str {
    s.split('.').next().unwrap_or("")
}
fn ip_hint(s: &str) -> String {
    s.trim()
        .parse::<std::net::Ipv4Addr>()
        .ok()
        .filter(|v| {
            !v.is_loopback() && !v.is_multicast() && !v.is_unspecified() && !v.is_broadcast()
        })
        .map(|v| v.to_string())
        .unwrap_or_default()
}
pub fn resolve(computer: &str, dns: &str, ip: &str) -> (String, String) {
    let (Ok(a), Ok(b)) = (name_part(computer), name_part(dns)) else {
        return Default::default();
    };
    if !a.is_empty()
        && !b.is_empty()
        && (!short(a).eq_ignore_ascii_case(short(b))
            || a.contains('.') && b.contains('.') && !a.eq_ignore_ascii_case(b))
    {
        return Default::default();
    }
    let name = if a.is_empty() || b.contains('.') {
        b
    } else {
        a
    };
    if name.is_empty() {
        return Default::default();
    }
    (name.to_owned(), ip_hint(ip))
}
const LOOPBACK_NAMES: &[&str] = &[
    "localhost",
    "localhost4",
    "localhost6",
    "ip6-localhost",
    "ip6-loopback",
    "loopback",
];
fn local_names() -> Vec<String> {
    let mut names = LOOPBACK_NAMES
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>();
    if let Ok(name) = std::env::var("COMPUTERNAME") {
        names.push(name)
    }
    #[cfg(windows)]
    {
        use windows::{core::PWSTR, Win32::System::SystemInformation::*};
        for kind in [
            ComputerNameNetBIOS,
            ComputerNameDnsHostname,
            ComputerNamePhysicalNetBIOS,
            ComputerNamePhysicalDnsHostname,
        ] {
            let mut buffer = [0u16; 256];
            let mut len = buffer.len() as u32;
            if unsafe { GetComputerNameExW(kind, Some(PWSTR(buffer.as_mut_ptr())), &mut len) }
                .is_ok()
                && len as usize <= buffer.len()
            {
                names.push(String::from_utf16_lossy(&buffer[..len as usize]));
            }
        }
    }
    names
}
fn domain_ok(domain: &str) -> bool {
    let profile = crate::enterprise::active();
    domain_in_scope(domain, &profile.domain, profile.lab0)
}
fn domain_in_scope(domain: &str, managed: &str, children: bool) -> bool {
    !managed.is_empty()
        && (domain.eq_ignore_ascii_case(managed)
            || children
                && domain
                    .to_ascii_lowercase()
                    .strip_suffix(&managed.to_ascii_lowercase())
                    .is_some_and(|p| p.len() > 1 && p.ends_with('.') && !p.contains("..")))
}
fn local_target(name: &str, local: &[String]) -> bool {
    local
        .iter()
        .any(|entry| short(name).eq_ignore_ascii_case(short(entry)))
}
fn allow_local(action: &str) -> bool {
    matches!(
        action,
        "Fleet"
            | "Diagnostic"
            | "Service"
            | "Network"
            | "Ping"
            | "Cache"
            | "OpenCache"
            | "Journaux"
            | "OpenLogs"
            | "Share"
            | "Services"
            | "Protection"
            | "Policies"
            | "QuickCheck"
            | "Profiles"
            | "Crashes"
            | "LastStart"
            | "Sessions"
            | "Trust"
            | "Admins"
    )
}
/// Interfaces Windows appelées sous l’identité du compte choisi, sans connexion WMI.
/// `Directory::support` ouvre ce contexte pour cette seule liste.
pub(crate) const DIRECT: [&str; 7] = [
    "Sessions",
    "SessionMessage",
    "CloseSession",
    "Trust",
    "Admins",
    "PlanRestart",
    "CancelRestart",
];
/// Demandes sans poste unique : le bilan du parc et les séries.
pub(crate) fn many(action: &str) -> bool {
    action == "Fleet" || series::ACTIONS.contains(&action)
}
/// Ces demandes tournent dans un fil qui porte l’identité du compte choisi.
pub(crate) fn impersonated(action: &str) -> bool {
    DIRECT.contains(&action) || action == "SeriesSessions"
}
#[cfg(windows)]
fn direct(action: &str, v: &Value, name: &str, local: bool, stop: Stop<'_>) -> Res<Value> {
    // Nom, domaine et nature du poste relus avant toute lecture et avant tout geste.
    let domain = scm::joined(name)?;
    check(stop)?;
    let desk = || sessions::native::Remote::open(if local { "" } else { name });
    match action {
        "Sessions" => sessions::read(&desk()),
        "SessionMessage" => sessions::tell(&desk(), &v["key"], v["text"].as_str().unwrap_or(""), stop),
        "CloseSession" => sessions::close(&desk(), &v["key"], stop, Duration::from_millis(500)),
        "Trust" => Ok(trust::native::trust(name, &domain)),
        "Admins" => trust::native::admins(name),
        "PlanRestart" => shutdown::announce(&shutdown::native::Remote::new(name), name, v, stop),
        "CancelRestart" => shutdown::cancel(&shutdown::native::Remote::new(name), name),
        _ => Err("Outil inconnu.".into()),
    }
}
#[cfg(not(windows))]
fn direct(_: &str, _: &Value, _: &str, _: bool, _: Stop<'_>) -> Res<Value> {
    Err(WINDOWS.into())
}
fn checked_target(action: &str, name: &str, local: &[String]) -> Res<(String, bool)> {
    let profile = crate::enterprise::active();
    checked_in(action, name, local, &profile.domain, profile.lab0)
}
fn checked_in(
    action: &str,
    name: &str,
    local: &[String],
    managed: &str,
    children: bool,
) -> Res<(String, bool)> {
    let name = name_part(name)?;
    let pc = short(name);
    if pc.is_empty() {
        return Err(EMPTY.into());
    }
    if pc.bytes().all(|v| v.is_ascii_digit()) {
        return Err(INVALID.into());
    }
    if action == "Fleet"
        && LOOPBACK_NAMES
            .iter()
            .any(|alias| pc.eq_ignore_ascii_case(alias))
    {
        return Err(
            "Indiquez le nom Windows du poste dans le bilan, sans alias de bouclage.".into(),
        );
    }
    let here = local_target(name, local);
    if here && !allow_local(action) {
        return Err(LOCAL.into());
    }
    if managed.is_empty() && !here {
        return Err("Aucun domaine Windows vérifié. Les outils locaux et les relevés WAPT restent accessibles.".into());
    }
    // Sans domaine vérifié, seul ce PC arrive ici : son nom complet n’a rien à prouver.
    if !managed.is_empty()
        && name
            .split_once('.')
            .is_some_and(|(_, d)| !domain_in_scope(d, managed, children))
    {
        return Err(DOMAIN.into());
    }
    Ok((name.into(), here))
}
fn validated(name: &str, local: &[String]) -> Res<String> {
    Ok(checked_target("", name, local)?.0)
}
pub fn validate(name: &str) -> Res<String> {
    validated(name, &local_names())
}
pub fn support_target(action: &str, name: &str) -> Res<(String, bool)> {
    checked_target(action, name, &local_names())
}
#[cfg(test)]
pub fn validate_for(action: &str, name: &str) -> Res<String> {
    Ok(checked_target(action, name, &local_names())?.0)
}

fn status(progress: Progress<'_>, message: &str, stats: &str, stop: bool, lines: &[String]) {
    progress(json!({"status":message,"stats":stats,"canStop":stop,"lines":lines}))
}
fn sleep(duration: Duration, stop: Stop<'_>) -> bool {
    let now = Instant::now();
    loop {
        if stop() {
            return false;
        }
        let left = duration.saturating_sub(now.elapsed());
        if left.is_zero() {
            return true;
        }
        std::thread::sleep(left.min(Duration::from_millis(100)));
    }
}
fn check(stop: Stop<'_>) -> Res<()> {
    if stop() {
        Err(STOPPED.into())
    } else {
        Ok(())
    }
}
fn safe(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|c| !c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        .take(320)
        .collect()
}
pub(crate) fn local_time(dt: OffsetDateTime) -> OffsetDateTime {
    UtcOffset::local_offset_at(dt)
        .ok()
        .and_then(|offset| dt.checked_to_offset(offset))
        .unwrap_or(dt)
}
fn date(d: Date) -> String {
    format!("{:02}/{:02}/{:04}", d.day(), d.month() as u8, d.year())
}
pub(crate) fn stamp(dt: OffsetDateTime) -> String {
    let t = local_time(dt);
    format!("{} {:02}:{:02}", date(t.date()), t.hour(), t.minute())
}
fn dmtf(s: &str) -> Option<OffsetDateTime> {
    if s.len() != 25 || !s.is_ascii() || &s[14..15] != "." || !matches!(&s[21..22], "+" | "-") {
        return None;
    }
    let d = Date::from_calendar_date(
        s[0..4].parse().ok()?,
        s[4..6].parse::<u8>().ok()?.try_into().ok()?,
        s[6..8].parse().ok()?,
    )
    .ok()?;
    let t = d
        .with_hms_micro(
            s[8..10].parse().ok()?,
            s[10..12].parse().ok()?,
            s[12..14].parse().ok()?,
            s[15..21].parse().ok()?,
        )
        .ok()?;
    let offset = UtcOffset::from_whole_seconds(s[21..25].parse::<i32>().ok()? * 60).ok()?;
    Some(t.assume_offset(offset))
}

/// Valeur de clé d’un chemin d’objet WMI, « Classe.Clé="valeur" », sans rien d’autre autour.
fn instance(path: &str, key: &str) -> Option<String> {
    let (found, value) = path.split_once('=')?;
    if !found.eq_ignore_ascii_case(key) || path.len() > 2048 {
        return None;
    }
    let value = value.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::new();
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        out.push(match c {
            '\\' => chars.next().filter(|c| matches!(c, '\\' | '"'))?,
            '"' => return None,
            c if c.is_control() => return None,
            c => c,
        });
    }
    (!out.is_empty()).then_some(out)
}

#[derive(Default, Debug)]
struct Row(BTreeMap<String, String>);
impl Row {
    fn raw(&self, key: &str) -> &str {
        self.0.get(key).map(|s| s.as_str()).unwrap_or("")
    }
    fn text(&self, key: &str) -> String {
        let t = safe(self.raw(key));
        if t.is_empty() {
            DASH.into()
        } else {
            t
        }
    }
    fn is(&self, key: &str, value: &str) -> bool {
        self.raw(key).eq_ignore_ascii_case(value)
    }
    fn yes(&self, key: &str) -> bool {
        self.is(key, "true") || self.is(key, "1") || self.is(key, "-1")
    }
    fn num(&self, key: &str) -> Option<u64> {
        self.raw(key).parse().ok()
    }
    fn time(&self, key: &str) -> Option<OffsetDateTime> {
        dmtf(self.raw(key))
    }
    fn disk(&self) -> Option<(f64, f64, f64)> {
        let (size, free) = (self.num("Size")?, self.num("FreeSpace")?);
        if size == 0 || size < free {
            return None;
        }
        Some((
            free as f64 / GIB,
            size as f64 / GIB,
            100. * free as f64 / size as f64,
        ))
    }
}
/// Espaces de noms WMI lus par les outils. Liste fermée : la page n’en fournit jamais.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Space {
    Base,
    Defender,
    Encryption,
    Firewall,
    Terminal,
    Policies,
}
impl Space {
    #[cfg_attr(not(windows), allow(dead_code))]
    const fn path(self) -> &'static str {
        match self {
            Self::Base => r"root\cimv2",
            Self::Defender => r"root\Microsoft\Windows\Defender",
            Self::Encryption => r"root\cimv2\Security\MicrosoftVolumeEncryption",
            Self::Firewall => r"root\StandardCimv2",
            Self::Terminal => r"root\cimv2\TerminalServices",
            Self::Policies => r"root\rsop\computer",
        }
    }
}
/// Services Windows que la console sait relancer, en plus de celui de WAPT.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Service {
    Spooler,
    Update,
    Transfer,
    Orchestrator,
    Clock,
}
impl Service {
    const ALL: [Self; 5] = [
        Self::Spooler,
        Self::Update,
        Self::Transfer,
        Self::Orchestrator,
        Self::Clock,
    ];
    const fn name(self) -> &'static str {
        match self {
            Self::Spooler => "Spooler",
            Self::Update => "wuauserv",
            Self::Transfer => "BITS",
            Self::Orchestrator => "UsoSvc",
            Self::Clock => "W32Time",
        }
    }
    const fn title(self) -> &'static str {
        match self {
            Self::Spooler => "Impression",
            Self::Update => "Windows Update",
            Self::Transfer => "Transfert en arrière-plan",
            Self::Orchestrator => "Orchestrateur de mises à jour",
            Self::Clock => "Horloge Windows",
        }
    }
    fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.name() == name)
    }
}
#[derive(Copy, Clone, PartialEq, Debug)]
enum Method<'a> {
    Start,
    Stop,
    Restart(&'a str),
    StartService(Service),
    StopService(Service),
    /// « gpupdate /target:computer », sans /force : la commande est écrite dans le code.
    RefreshPolicies,
}
trait Cim {
    fn query(&self, wql: &str, limit: usize) -> Res<Vec<Row>>;
    fn query_in(&self, space: Space, wql: &str, limit: usize) -> Res<Vec<Row>> {
        match space {
            Space::Base => self.query(wql, limit),
            _ => Err(NO_SPACE.into()),
        }
    }
    fn invoke(&self, method: Method<'_>) -> Res<u32>;
    fn one(&self, wql: &str) -> Res<Row> {
        let mut rows = self.query(wql, 2)?;
        if rows.len() != 1 {
            return Err("Réponse WMI absente ou ambiguë.".into());
        }
        Ok(rows.remove(0))
    }
}
fn identity(c: &dyn Cim, name: &str) -> Res<(Row, Row)> {
    machine_identity(c, name, false)
}
fn machine_identity(c: &dyn Cim, name: &str, hardware_only: bool) -> Res<(Row, Row)> {
    let os=c.one("SELECT CSName,Caption,BuildNumber,LastBootUpTime,LocalDateTime,SystemDrive,TotalVisibleMemorySize,FreePhysicalMemory FROM Win32_OperatingSystem")?;
    let pc_name = short(name);
    if name != "." && !os.is("CSName", pc_name) {
        return Err(MISMATCH.into());
    }
    let pc = c.one(if hardware_only {
        "SELECT Name,PartOfDomain,Domain,Manufacturer,Model,TotalPhysicalMemory FROM Win32_ComputerSystem"
    } else {
        "SELECT Name,UserName,PartOfDomain,Domain,Manufacturer,Model FROM Win32_ComputerSystem"
    })?;
    if name == "." {
        if os.raw("CSName").is_empty() || !pc.is("Name", os.raw("CSName")) {
            return Err(MISMATCH.into());
        }
        return Ok((os, pc));
    }
    if !pc.is("Name", pc_name)
        || !pc.yes("PartOfDomain")
        || !domain_ok(pc.raw("Domain"))
        || name
            .split_once('.')
            .is_some_and(|(_, d)| !pc.is("Domain", d))
    {
        return Err(MISMATCH.into());
    }
    Ok((os, pc))
}
// Sur le fil de la démonstration, l’essai doit échouer avant tout accès réel,
// y compris lorsque la machine d’essai n’a pas WMI.
#[cfg(test)]
thread_local! {
    pub(crate) static SANS_POSTE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
#[cfg(windows)]
fn with_session<T>(
    name: &str,
    cred: Cred<'_>,
    stop: Stop<'_>,
    fleet: bool,
    f: impl FnOnce(&dyn Cim) -> Res<T>,
) -> Res<T> {
    #[cfg(test)]
    assert!(!SANS_POSTE.get(), "accès WMI interdit pendant la démonstration");
    let session = wmi::Session::connect(name, cred, stop, fleet)?;
    f(&session)
}
#[cfg(not(windows))]
fn with_session<T>(
    _: &str,
    _: Cred<'_>,
    _: Stop<'_>,
    _: bool,
    _: impl FnOnce(&dyn Cim) -> Res<T>,
) -> Res<T> {
    #[cfg(test)]
    assert!(!SANS_POSTE.get(), "accès WMI interdit pendant la démonstration");
    Err(WINDOWS.into())
}

pub fn run(v: &Value, cred: Cred<'_>, stop: Stop<'_>, progress: Progress<'_>) -> Res<Value> {
    #[cfg(test)]
    assert!(!SANS_POSTE.get(), "outil Windows interdit pendant la démonstration");
    let field = |k: &str| v[k].as_str().unwrap_or("");
    let action = field("action");
    let many = many(action) || action == "PingBatch";
    let (name, local) = if many {
        (String::new(), false)
    } else {
        checked_target(action, field("target"), &local_names())?
    };
    let cred = if local { None } else { cred };
    if cred
        .is_some_and(|(u, p)| u.is_empty() || p.is_empty() || u.contains('\0') || p.contains('\0'))
    {
        return Err("Compte Windows invalide.".into());
    }
    if action == "Fleet" {
        return fleet::run(field("text"), cred, stop, progress);
    }
    if series::ACTIONS.contains(&action) {
        return series::run(action, v, cred, stop, progress);
    }
    if action == "PingBatch" {
        return network::sweep(v, stop, progress);
    }
    check(stop)?;
    match action {
        "Ping" | "Network" => {
            network::run(action, &name, &ip_hint(field("ip")), local, stop, progress)
        }
        "Share" | "Cache" | "OpenCache" | "Journaux" | "OpenLogs" if local => {
            support::local(action, v["wxq"] == true, stop)
        }
        "Share" => support::share(&name, cred),
        "Cache" | "OpenCache" | "Journaux" | "OpenLogs" => {
            support::remote_files(&name, cred, action, v["wxq"] == true, stop)
        }
        "PurgeCache" => support::purge(&name, cred, &v["seen"], stop),
        "RemoteDesktop" => remote::open(&name),
        "QuickCheck" => {
            let first = checkup::ping(&name, local);
            check(stop)?;
            let target = if local { "." } else { &name };
            let read = with_session(target, cred, stop, false, |c| {
                let (os, pc) = identity(c, target)?;
                checkup::read(c, &os, &pc, stop)
            });
            checkup::result(first, read)
        }
        "Restart" => network::restart(&name, cred, v["follow"] == true, stop, progress),
        "LiveHardware" if !local && name.contains('.') => {
            status(progress, "Lecture WMI du poste sélectionné…", "", true, &[]);
            with_session(&name, cred, stop, false, |c| {
                hardware::read(c, &name, v, stop)
            })
        }
        _ if DIRECT.contains(&action) => direct(action, v, &name, local, stop),
        "Diagnostic" if !diagnostic::known(field("kind")) => {
            Err("Type de diagnostic inconnu.".into())
        }
        "Diagnostic" | "StartService" | "RestartService" | "Services" | "ChangeService"
        | "Protection" | "Policies" | "RefreshPolicies"
        | "Profiles" | "Crashes" | "LastStart" => {
            with_session(if local { "." } else { &name }, cred, stop, false, |c| {
                let (os, pc) = identity(c, if local { "." } else { &name })?;
                check(stop)?;
                match action {
                    "Diagnostic" => diagnostic::run(c, &os, &pc, field("kind")),
                    "Services" => services::read(c),
                    "ChangeService" => services::act(c, v, stop),
                    "Protection" => protection::read(c, &os, stop),
                    "Profiles" => profiles::read(c),
                    "Crashes" => crashes::read(c),
                    "LastStart" => Ok(shutdown::last(&os, &v["since"])),
                    "Policies" => policies::read(c, stop),
                    "RefreshPolicies" => policies::refresh(c, stop, Duration::from_secs(5)),
                    _ => support::modify(c, action, stop),
                }
            })
        }
        _ => Err("Outil inconnu.".into()),
    }
}

#[cfg(test)]
fn row(pairs: &[(&str, &str)]) -> Row {
    Row(pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn domain_is_required_before_any_remote_operation() {
        let local = ["PC-T".into()];
        for action in [
            "Service",
            "Share",
            "Network",
            "Ping",
            "Fleet",
            "Diagnostic",
            "Cache",
            "Journaux",
        ] {
            assert!(checked_in(action, "PC-R", &local, "", false).is_err());
            assert!(checked_in(action, "PC-R.example.net", &local, "", false).is_err());
            assert_eq!(
                checked_in(action, "PC-T", &local, "", false).unwrap(),
                ("PC-T".into(), true)
            );
            // Un PC hors domaine garde ses outils, même quand WAPT donne son nom complet.
            assert!(checked_in(action, "PC-T.lan", &local, "", false).unwrap().1);
        }
        for target in ["PC-R", "PC-R.example.net", "PC-R.Example.NET."] {
            assert!(checked_in("Service", target, &local, "example.net", false).is_ok());
        }
        for foreign in [
            "PC-R.fakeexample.net",
            "PC-R.branch.example.net",
            "PC-R.example.net.example.org",
        ] {
            assert!(checked_in("Service", foreign, &local, "example.net", false).is_err());
        }
        assert!(domain_in_scope("foo.EXAMPLE.net", "EXAMPLE.NET", true));
        assert!(!domain_in_scope("fooexample.net", "example.net", true));
        assert!(!domain_in_scope("", "", true));
    }
    #[test]
    fn les_gestes_directs_gardent_le_controle_de_la_cible() {
        let local = ["PC-T".into()];
        let ask = |action: &str, target: &str| checked_in(action, target, &local, "example.net", false);
        for action in DIRECT {
            assert_eq!(ask(action, "PC-R.example.net"), Ok(("PC-R.example.net".into(), false)), "{action}");
            for foreign in ["PC-R.example.org", "PC-R.branch.example.net", "", "10.0.0.5", "PC-R\\x"] {
                assert!(ask(action, foreign).is_err(), "{action} {foreign}");
            }
            assert!(checked_in(action, "PC-R", &local, "", false).is_err(), "{action}");
        }
        // Lire son propre poste est permis. Le redémarrer, y fermer une session ou lui écrire, non.
        for action in ["Sessions", "Trust", "Admins", "Services", "Protection", "Policies"] {
            assert_eq!(ask(action, "PC-T"), Ok(("PC-T".into(), true)), "{action}");
        }
        for action in ["SessionMessage", "CloseSession", "PlanRestart", "CancelRestart", "ChangeService", "RefreshPolicies"] {
            assert_eq!(ask(action, "PC-T"), Err(LOCAL.into()), "{action}");
        }
    }
    #[test]
    fn target() {
        assert_eq!(
            resolve("{{PC-A}}", "pc-a.site.wxdemo.local.", "10.2.3.4"),
            ("pc-a.site.wxdemo.local".into(), "10.2.3.4".into())
        );
        assert_eq!(resolve("pc-a", "PC-B", "10.2.3.4"), Default::default());
        assert_eq!(
            resolve("{computer_name}", "{computer_fqdn}", "10.0.0.1"),
            Default::default()
        );
        assert!(validated("pc.wxdemo.local", &["PC".into()]).is_err());
        for v in [
            "localhost",
            "PC.remote",
            "127.0.0.1",
            "0x7f000001",
            "pc*",
            "PC|ADMIN",
            "PC \r\nBAD",
            "pc\\admin$",
            "pc..wxdemo.local",
        ] {
            assert!(validate(v).is_err(), "{v}")
        }
        assert!(validate("PCTEST.site.wxdemo.local").is_ok())
    }
    #[test]
    fn local_fifteen_characters() {
        let local = ["P990001AB123456".to_owned()];
        assert_eq!(local[0].len(), 15);
        for name in ["P990001AB123456", "p990001ab123456.wxdemo.local"] {
            for action in [
                "Cache",
                "Journaux",
                "OpenCache",
                "OpenLogs",
                "Share",
                "Service",
                "Diagnostic",
                "Network",
                "Ping",
                "Fleet",
            ] {
                assert_eq!(
                    checked_target(action, name, &local).unwrap(),
                    (name.into(), true)
                )
            }
            for action in [
                "Restart",
                "RestartService",
                "StartService",
                "Rename",
                "Move",
                "System",
                "Inventaire",
                "Other",
            ] {
                assert_eq!(checked_target(action, name, &local).unwrap_err(), LOCAL)
            }
        }
        for alias in LOOPBACK_NAMES {
            assert!(validate_for("Fleet", alias).is_err());
            assert!(validate_for("Fleet", &format!("{alias}.wxdemo.local")).is_err());
            assert!(validate_for("Restart", alias).is_err());
        }
        assert_eq!(validate_for("Service", "").unwrap_err(), EMPTY);
        assert!(validate_for("Cache", "localhost").is_ok());
        assert_eq!(validate_for("Restart", "localhost").unwrap_err(), LOCAL);
    }
    #[test]
    fn times() {
        assert_eq!(
            dmtf("20250228093000.123400+060"),
            dmtf("20250228083000.123400+000")
        );
        assert!(dmtf("20250230093000.123400+060").is_none());
        assert!(dmtf("20250228093000.123400+060").is_some());
    }
    #[test]
    fn no_command() {
        for v in [
            json!({"action":"Exec","target":"ABC"}),
            json!({"action":"Diagnostic","kind":"SELECT * FROM Win32_OS","target":"ABC"}),
            json!({"action":"Restart","target":"localhost"}),
        ] {
            assert!(run(&v, None, &|| false, &mut |_| {}).is_err())
        }
    }
}
